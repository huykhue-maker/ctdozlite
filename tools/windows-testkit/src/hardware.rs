//! Read-only Windows device and capability inventory.

use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::{Read, Seek, Write};
use std::path::Path;
use std::time::Instant;
use windows_sys::Win32::Foundation::{POINT, SYSTEMTIME};
use windows_sys::Win32::Graphics::Gdi::{
    EnumDisplaySettingsW, MonitorFromPoint, DEVMODEW, ENUM_CURRENT_SETTINGS,
    MONITOR_DEFAULTTOPRIMARY,
};
use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows_sys::Win32::System::ProcessStatus::{K32GetPerformanceInfo, PERFORMANCE_INFORMATION};
use windows_sys::Win32::System::SystemInformation::{
    CpuSetInformation, GetSystemCpuSetInformation, GetSystemTime, SYSTEM_CPU_SET_INFORMATION,
};
use windows_sys::Win32::UI::Shell::GetScaleFactorForMonitor;
use wmi::{Variant, WMIConnection};

pub(crate) type Row = HashMap<String, Variant>;

pub(crate) fn number(row: &Row, key: &str) -> Option<u64> {
    match row.get(key)? {
        Variant::UI8(n) => Some(*n),
        Variant::UI4(n) => Some((*n).into()),
        Variant::UI2(n) => Some((*n).into()),
        Variant::UI1(n) => Some((*n).into()),
        Variant::I4(n) => (*n).try_into().ok(),
        Variant::I8(n) => (*n).try_into().ok(),
        Variant::String(n) => n.parse().ok(),
        _ => None,
    }
}

pub(crate) fn query(conn: &WMIConnection, q: &str) -> Option<Vec<Row>> {
    conn.raw_query(q).ok()
}

pub(crate) fn stamp() -> String {
    // SAFETY: SYSTEMTIME is a writable output buffer.
    let mut t = SYSTEMTIME::default();
    unsafe { GetSystemTime(&mut t) };
    format!(
        "{:04}{:02}{:02}T{:02}{:02}{:02}Z",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
    )
}

pub(crate) fn memory() -> Option<PERFORMANCE_INFORMATION> {
    let mut info = PERFORMANCE_INFORMATION::default();
    // SAFETY: buf matches the size passed to the API.
    (unsafe { K32GetPerformanceInfo(&mut info, size_of::<PERFORMANCE_INFORMATION>() as u32) } != 0)
        .then_some(info)
}

fn reading(source: &str, value: Option<Value>, reason: &str) -> Value {
    json!({"source":source, "reason":if value.is_some() { None } else {Some(reason)}, "value":value})
}

fn public_device_label(raw: &str) -> Option<String> {
    let raw = raw.trim();
    if raw.is_empty()
        || raw.len() > 128
        || raw.contains(['/', '\\', ':', '@'])
        || raw.chars().any(char::is_control)
    {
        return None;
    }
    Some(raw.to_owned())
}

fn record(conn: Option<&WMIConnection>, class: &str, numeric: &[&str], text: &[&str]) -> Value {
    let props = [numeric, text].concat().join(",");
    let q = format!("SELECT {props} FROM {class}");
    let rows = conn
        .and_then(|c| query(c, &q))
        .filter(|r| !r.is_empty())
        .map(|rows| {
            Value::Array(
                rows.into_iter()
                    .map(|row| {
                        let mut out = Map::new();
                        for key in numeric {
                            out.insert((*key).into(), json!(number(&row, key)));
                        }
                        for key in text {
                            let value = match row.get(*key) {
                                Some(Variant::String(s)) => public_device_label(s),
                                _ => None,
                            };
                            out.insert((*key).into(), json!(value));
                        }
                        Value::Object(out)
                    })
                    .collect(),
            )
        });
    reading(class, rows, "provider_missing_or_inaccessible")
}

fn volume(path: &Path) -> Option<Value> {
    let disks = sysinfo::Disks::new_with_refreshed_list();
    let path = path.canonicalize().ok()?;
    let normal = path
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .to_ascii_lowercase();
    let disk = disks
        .iter()
        .filter(|d| normal.starts_with(&d.mount_point().to_string_lossy().to_ascii_lowercase()))
        .max_by_key(|d| d.mount_point().as_os_str().len())?;
    Some(
        json!({"type":format!("{:?}", disk.kind()), "file_system": public_device_label(&disk.file_system().to_string_lossy()),
        "total_bytes":disk.total_space(), "free_bytes":disk.available_space()}),
    )
}

fn io_probe(path: &Path) -> Option<Value> {
    let path = path.join(".testkit-io.tmp");
    let mut file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .open(&path)
        .ok()?;
    let result = (|| {
        let input = vec![0x38u8; 1024 * 1024];
        let mut output = vec![0u8; input.len()];
        let start = Instant::now();
        file.write_all(&input).ok()?;
        file.sync_data().ok()?;
        let write_ms = start.elapsed().as_secs_f64() * 1000.0;
        file.rewind().ok()?;
        let start = Instant::now();
        file.read_exact(&mut output).ok()?;
        let read_ms = start.elapsed().as_secs_f64() * 1000.0;
        (output == input).then(|| {
            json!({
                "bytes":input.len(), "write_and_flush_ms":write_ms, "cached_read_ms":read_ms,
                "write_mib_s":(write_ms > 0.0).then(|| 1000.0/write_ms),
                "cached_read_mib_s":(read_ms > 0.0).then(|| 1000.0/read_ms),
            })
        })
    })();
    drop(file);
    let _ = std::fs::remove_file(path);
    result
}

fn cpu_sets() -> Option<Value> {
    let mut bytes = 0;
    // SAFETY: A null buffer requests the required byte count for all system CPU sets.
    unsafe {
        GetSystemCpuSetInformation(std::ptr::null_mut(), 0, &mut bytes, std::ptr::null_mut(), 0)
    };
    if bytes == 0 || bytes > 1024 * 1024 {
        return None;
    }
    let mut aligned = vec![0u64; (bytes as usize).div_ceil(8)];
    let mut returned = 0;
    // SAFETY: The aligned buffer has at least bytes bytes and remains alive for the call.
    if unsafe {
        GetSystemCpuSetInformation(
            aligned.as_mut_ptr().cast(),
            bytes,
            &mut returned,
            std::ptr::null_mut(),
            0,
        )
    } == 0
        || returned > bytes
    {
        return None;
    }
    let mut classes = BTreeMap::<u8, (usize, BTreeSet<(u16, u8)>)>::new();
    let mut offset = 0usize;
    while offset + size_of::<SYSTEM_CPU_SET_INFORMATION>() <= returned as usize {
        // SAFETY: Bounds are checked above. Records can have a different alignment.
        let entry = unsafe {
            aligned
                .as_ptr()
                .cast::<u8>()
                .add(offset)
                .cast::<SYSTEM_CPU_SET_INFORMATION>()
                .read_unaligned()
        };
        if (entry.Size as usize) < size_of::<SYSTEM_CPU_SET_INFORMATION>()
            || entry.Size as usize > returned as usize - offset
        {
            return None;
        }
        if entry.Type == CpuSetInformation {
            // SAFETY: Type identifies the active union member.
            let cpu = unsafe { entry.Anonymous.CpuSet };
            let stats = classes.entry(cpu.EfficiencyClass).or_default();
            stats.0 += 1;
            stats.1.insert((cpu.Group, cpu.CoreIndex));
        }
        offset += entry.Size as usize;
    }
    if classes.is_empty() {
        return None;
    }
    let hybrid = classes.len() > 1;
    let groups = classes.into_iter().map(|(class, (threads, cores))|
        json!({"efficiency_class":class,"logical_processors":threads,"physical_cores":cores.len()}))
        .collect::<Vec<_>>();
    Some(json!({"multiple_efficiency_classes":hybrid,"classes":groups,"p_e_lp_labels":null}))
}

fn dxgi_adapters() -> Option<Value> {
    use windows::Win32::Graphics::{
        Direct3D::{
            D3D_DRIVER_TYPE_UNKNOWN, D3D_FEATURE_LEVEL, D3D_FEATURE_LEVEL_11_0,
            D3D_FEATURE_LEVEL_11_1,
        },
        Direct3D11::{D3D11CreateDevice, D3D11_CREATE_DEVICE_FLAG, D3D11_SDK_VERSION},
        Dxgi::{CreateDXGIFactory1, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE},
    };
    // SAFETY: DXGI returns owned COM references and all queried outputs remain valid.
    let factory = unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }.ok()?;
    let mut result = Vec::new();
    for index in 0..32 {
        let Ok(adapter) = (unsafe { factory.EnumAdapters1(index) }) else {
            break;
        };
        let Ok(desc) = (unsafe { adapter.GetDesc1() }) else {
            continue;
        };
        let count = desc
            .Description
            .iter()
            .position(|c| *c == 0)
            .unwrap_or(desc.Description.len());
        let mut level = D3D_FEATURE_LEVEL::default();
        let software = desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0;
        // A feature-level query does not create any resources on the selected adapter.
        let has_d3d11 = !software
            && unsafe {
                D3D11CreateDevice(
                    &adapter,
                    D3D_DRIVER_TYPE_UNKNOWN,
                    windows::Win32::Foundation::HMODULE::default(),
                    D3D11_CREATE_DEVICE_FLAG(0),
                    Some(&[D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0]),
                    D3D11_SDK_VERSION,
                    None,
                    Some(&mut level),
                    None,
                )
            }
            .is_ok();
        result.push(json!({
            "description":public_device_label(&String::from_utf16_lossy(&desc.Description[..count])),
            "vendor_id":desc.VendorId, "device_id":desc.DeviceId, "software":software,
            "dedicated_video_bytes":desc.DedicatedVideoMemory,"shared_system_bytes":desc.SharedSystemMemory,
            "d3d11_feature_level":has_d3d11.then(||format!("{:x}",level.0)),
        }));
    }
    (!result.is_empty()).then(|| json!(result))
}

fn display_scale() -> Option<i32> {
    let mut scale = 0;
    // SAFETY: Query is limited to the primary monitor and writes to one valid output.
    let primary = unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) };
    (!primary.is_null() && unsafe { GetScaleFactorForMonitor(primary, &mut scale) } == 0)
        .then_some(scale)
}

fn storage_bus(root: &Path) -> Option<Value> {
    let root = root.canonicalize().ok()?;
    let root = root
        .to_str()?
        .strip_prefix(r"\\?\")
        .unwrap_or(root.to_str()?);
    let drive = root.as_bytes().get(..2)?;
    if !drive[0].is_ascii_alphabetic() || drive[1] != b':' {
        return None;
    }
    let letter = char::from(drive[0]);
    let provider = WMIConnection::with_namespace_path(r"ROOT\Microsoft\Windows\Storage").ok()?;
    let partitions = query(
        &provider,
        &format!("SELECT DiskNumber FROM MSFT_Partition WHERE DriveLetter = '{letter}'"),
    )?;
    let disk_index = number(partitions.first()?, "DiskNumber")?;
    let disks = query(
        &provider,
        &format!("SELECT BusType FROM MSFT_Disk WHERE Number = {disk_index}"),
    )?;
    let bus = number(disks.first()?, "BusType")?;
    let label = match bus {
        1 => "SCSI",
        3 => "ATA",
        7 => "USB",
        8 => "RAID",
        10 => "SAS",
        11 => "SATA",
        12 => "SD",
        13 => "MMC",
        14 => "Virtual",
        17 => "NVMe",
        19 => "UFS",
        _ => return None,
    };
    Some(json!({"type":label}))
}

fn active_power_plan() -> Option<Value> {
    let provider = WMIConnection::with_namespace_path(r"ROOT\CIMV2\power").ok()?;
    let plans = query(
        &provider,
        "SELECT ElementName FROM Win32_PowerPlan WHERE IsActive = TRUE",
    )?;
    let Variant::String(name) = plans.first()?.get("ElementName")? else {
        return None;
    };
    // A user can rename a plan. Export only recognized built-in names.
    [
        "Balanced",
        "High performance",
        "Power saver",
        "Ultimate Performance",
    ]
    .iter()
    .find(|label| label.eq_ignore_ascii_case(name))
    .map(|label| json!(label))
}

pub(crate) fn inventory(root: &Path) -> Value {
    let conn = WMIConnection::new().ok();
    let conn = conn.as_ref();
    let mut display = DEVMODEW {
        dmSize: size_of::<DEVMODEW>() as u16,
        ..DEVMODEW::default()
    };
    let mut power = SYSTEM_POWER_STATUS::default();
    // SAFETY: Both pointers refer to initialized Windows output structs.
    let display_valid =
        unsafe { EnumDisplaySettingsW(std::ptr::null(), ENUM_CURRENT_SETTINGS, &mut display) } != 0;
    let power_valid = unsafe { GetSystemPowerStatus(&mut power) } != 0;
    let battery_ns = WMIConnection::with_namespace_path(r"ROOT\WMI").ok();
    json!({
        "cpu":record(conn, "Win32_Processor", &["Architecture","NumberOfCores","NumberOfLogicalProcessors","L2CacheSize","L3CacheSize","CurrentClockSpeed","MaxClockSpeed"], &["Name"]),
        "cpu_caches":record(conn, "Win32_CacheMemory", &["Level", "InstalledSize"], &[]),
        "simd":reading("Rust runtime CPUID / OS support", Some(json!({"sse":std::is_x86_feature_detected!("sse"),"sse2":std::is_x86_feature_detected!("sse2"),"sse4_2":std::is_x86_feature_detected!("sse4.2"),"avx":std::is_x86_feature_detected!("avx"),"avx2":std::is_x86_feature_detected!("avx2"),"aes":std::is_x86_feature_detected!("aes"),"fma":std::is_x86_feature_detected!("fma")})), ""),
        "hybrid_classes":reading("GetSystemCpuSetInformation", cpu_sets(), "cpu_sets_unavailable"),
        "gpu":record(conn, "Win32_VideoController", &[], &["Name","DriverVersion"]),
        "gpu_memory_and_d3d":reading("DXGI / D3D11 feature query", dxgi_adapters(), "dxgi_unavailable"),
        "gpu_video":reading("WDDM / Media Foundation", None, "wddm_and_codec_capabilities_not_verified"),
        "ram":reading("GetPerformanceInfo", memory().map(|m| json!({"total_bytes":m.PhysicalTotal*m.PageSize,"available_bytes":m.PhysicalAvailable*m.PageSize,"commit_bytes":m.CommitTotal*m.PageSize,"commit_limit_bytes":m.CommitLimit*m.PageSize})), "counter_unavailable"),
        "ram_modules":record(conn, "Win32_PhysicalMemory", &["ConfiguredClockSpeed","Capacity"], &[]),
        "pagefile":record(conn, "Win32_PageFileUsage", &["AllocatedBaseSize","CurrentUsage","PeakUsage"], &[]),
        "computer_model":record(conn, "Win32_ComputerSystem", &[], &["Manufacturer","Model"]),
        "system":record(conn, "Win32_OperatingSystem", &[], &["Version","BuildNumber","OSArchitecture","Caption"]),
        "display":reading("EnumDisplaySettingsW / GetScaleFactorForMonitor", display_valid.then(|| json!({"width":display.dmPelsWidth,"height":display.dmPelsHeight,"refresh_hz":(display.dmDisplayFrequency>1).then_some(display.dmDisplayFrequency),"primary_scale_percent":display_scale()})), "primary_display_unavailable"),
        "power_plan":reading("Win32_PowerPlan", active_power_plan(), "provider_unavailable_or_custom_plan"),
        "power":reading("GetSystemPowerStatus", power_valid.then(||json!({"ACLineStatus":(power.ACLineStatus!=255).then_some(power.ACLineStatus),"battery_percent":(power.BatteryLifePercent<=100).then_some(power.BatteryLifePercent),"battery_flags":(power.BatteryFlag!=255).then_some(power.BatteryFlag)})), "power_status_unavailable"),
        "battery_design":record(battery_ns.as_ref(), "BatteryStaticData", &["DesignedCapacity"], &[]),
        "battery_full":record(battery_ns.as_ref(), "BatteryFullChargedCapacity", &["FullChargedCapacity"], &[]),
        "battery_discharge":record(battery_ns.as_ref(), "BatteryStatus", &["DischargeRate"], &[]),
        "temperature":reading("hardware telemetry", None, "no_verified_cpu_or_gpu_temperature_provider"),
        "storage":reading("Windows volumes (package volume)", volume(root), "volume_not_found"),
        "storage_probe":reading("1 MiB write+flush / cached read", io_probe(root), "probe_unavailable"),
        "storage_bus":reading("MSFT_Partition / MSFT_Disk", storage_bus(root), "package_volume_to_physical_bus_not_verified")
    })
}

pub(crate) fn offline_observed() -> bool {
    // The WMI network enumeration is read-only and does not probe an external host.
    let probe = || {
        let conn = WMIConnection::new().ok()?;
        let rows = query(
            &conn,
            "SELECT NetConnectionStatus FROM Win32_NetworkAdapter",
        )?;
        Some(
            !rows.is_empty()
                && rows
                    .iter()
                    .all(|row| number(row, "NetConnectionStatus") != Some(2)),
        )
    };
    probe() == Some(true)
}

fn power_status() -> Option<SYSTEM_POWER_STATUS> {
    let mut value = SYSTEM_POWER_STATUS::default();
    (unsafe { GetSystemPowerStatus(&mut value) } != 0).then_some(value)
}

pub(crate) fn on_battery() -> bool {
    power_status().is_some_and(|status| status.ACLineStatus == 0 && status.BatteryFlag & 0x80 == 0)
}

pub(crate) fn battery_percent() -> Option<u8> {
    power_status()
        .map(|status| status.BatteryLifePercent)
        .filter(|value| *value <= 100)
}

pub(crate) fn battery_rate_mw(conn: &WMIConnection) -> Option<u64> {
    let rows = query(
        conn,
        "SELECT DischargeRate FROM BatteryStatus WHERE Discharging = TRUE",
    )?;
    let rates: Vec<_> = rows
        .iter()
        .filter_map(|row| number(row, "DischargeRate"))
        .filter(|rate| *rate > 0 && *rate < u64::from(u32::MAX))
        .collect();
    (!rates.is_empty() && rates.len() == rows.len()).then(|| rates.iter().sum())
}

pub(crate) fn power_and_display() -> Option<Value> {
    let status = power_status()?;
    let mut display = DEVMODEW {
        dmSize: size_of::<DEVMODEW>() as u16,
        ..DEVMODEW::default()
    };
    // SAFETY: The display settings query writes to the initialized DEVMODEW.
    (status.ACLineStatus != 255 && unsafe { EnumDisplaySettingsW(std::ptr::null(), ENUM_CURRENT_SETTINGS, &mut display) } != 0)
        .then(||json!({"ac":status.ACLineStatus,"width":display.dmPelsWidth,
            "height":display.dmPelsHeight,"refresh":display.dmDisplayFrequency,"scale":display_scale(),"plan":active_power_plan()}))
}
