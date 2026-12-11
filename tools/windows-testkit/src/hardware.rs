//! Read-only Windows device and capability inventory.

use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::io::{Read, Seek, Write};
use std::path::Path;
use std::time::Instant;
use windows_sys::Win32::Foundation::SYSTEMTIME;
use windows_sys::Win32::Graphics::Gdi::{EnumDisplaySettingsW, DEVMODEW, ENUM_CURRENT_SETTINGS};
use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows_sys::Win32::System::ProcessStatus::{K32GetPerformanceInfo, PERFORMANCE_INFORMATION};
use windows_sys::Win32::System::SystemInformation::GetSystemTime;
use windows_sys::Win32::UI::HiDpi::GetDpiForSystem;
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
    let plans = conn
        .and_then(|c| {
            query(
                c,
                "SELECT ElementName FROM Win32_PowerPlan WHERE IsActive = TRUE",
            )
        })
        .and_then(|rows| rows.into_iter().next())
        .and_then(|row| match row.get("ElementName") {
            Some(Variant::String(name)) => {
                // Report only recognized built-in names. A user can rename a power plan.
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
            _ => None,
        });
    let active_plan = if plans.is_some() {
        plans
    } else {
        let provider = WMIConnection::with_namespace_path(r"ROOT\CIMV2\power").ok();
        provider
            .as_ref()
            .and_then(|c| {
                query(
                    c,
                    "SELECT ElementName FROM Win32_PowerPlan WHERE IsActive = TRUE",
                )
            })
            .and_then(|rows| rows.into_iter().next())
            .and_then(|row| match row.get("ElementName") {
                Some(Variant::String(name)) => [
                    "Balanced",
                    "High performance",
                    "Power saver",
                    "Ultimate Performance",
                ]
                .iter()
                .find(|label| label.eq_ignore_ascii_case(name))
                .map(|label| json!(label)),
                _ => None,
            })
    };
    json!({
        "cpu":record(conn, "Win32_Processor", &["Architecture","NumberOfCores","NumberOfLogicalProcessors","L2CacheSize","L3CacheSize","CurrentClockSpeed","MaxClockSpeed"], &["Name"]),
        "cpu_caches":record(conn, "Win32_CacheMemory", &["Level", "InstalledSize"], &[]),
        "simd":reading("Rust runtime CPUID / OS support", Some(json!({"sse":std::is_x86_feature_detected!("sse"),"sse2":std::is_x86_feature_detected!("sse2"),"sse4_2":std::is_x86_feature_detected!("sse4.2"),"avx":std::is_x86_feature_detected!("avx"),"avx2":std::is_x86_feature_detected!("avx2"),"aes":std::is_x86_feature_detected!("aes"),"fma":std::is_x86_feature_detected!("fma")})), ""),
        "hybrid_classes":reading("Windows CPU Sets", None, "physical_core_classes_not_verified"),
        "gpu":record(conn, "Win32_VideoController", &[], &["Name","DriverVersion"]),
        "gpu_details":reading("DXGI / Media Foundation", None, "vram_wddm_codec_capabilities_not_verified"),
        "ram":reading("GetPerformanceInfo", memory().map(|m| json!({"total_bytes":m.PhysicalTotal*m.PageSize,"available_bytes":m.PhysicalAvailable*m.PageSize,"commit_bytes":m.CommitTotal*m.PageSize,"commit_limit_bytes":m.CommitLimit*m.PageSize})), "counter_unavailable"),
        "ram_modules":record(conn, "Win32_PhysicalMemory", &["ConfiguredClockSpeed","Capacity"], &[]),
        "pagefile":record(conn, "Win32_PageFileUsage", &["AllocatedBaseSize","CurrentUsage","PeakUsage"], &[]),
        "system":record(conn, "Win32_OperatingSystem", &[], &["Version","BuildNumber","OSArchitecture","Caption"]),
        "display":reading("EnumDisplaySettingsW / GetDpiForSystem", display_valid.then(|| json!({"width":display.dmPelsWidth,"height":display.dmPelsHeight,"refresh_hz":(display.dmDisplayFrequency>1).then_some(display.dmDisplayFrequency),"system_dpi":unsafe{GetDpiForSystem()}})), "primary_display_unavailable"),
        "power_plan":reading("Win32_PowerPlan", active_plan, "provider_unavailable_or_custom_plan"),
        "power":reading("GetSystemPowerStatus", power_valid.then(||json!({"ACLineStatus":(power.ACLineStatus!=255).then_some(power.ACLineStatus),"battery_percent":(power.BatteryLifePercent<=100).then_some(power.BatteryLifePercent),"battery_flags":(power.BatteryFlag!=255).then_some(power.BatteryFlag)})), "power_status_unavailable"),
        "battery_design":record(battery_ns.as_ref(), "BatteryStaticData", &["DesignedCapacity"], &[]),
        "battery_full":record(battery_ns.as_ref(), "BatteryFullChargedCapacity", &["FullChargedCapacity"], &[]),
        "battery_discharge":record(battery_ns.as_ref(), "BatteryStatus", &["DischargeRate"], &[]),
        "temperature":reading("hardware telemetry", None, "no_verified_cpu_or_gpu_temperature_provider"),
        "storage":reading("Windows volumes (package volume)", volume(root), "volume_not_found"),
        "storage_probe":reading("1 MiB write+flush / cached read", io_probe(root), "probe_unavailable"),
        "storage_bus":reading("storage topology", None, "package_volume_to_physical_bus_not_verified")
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
