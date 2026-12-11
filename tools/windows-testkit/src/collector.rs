//! Sample one owned Windows job and keep identity across process snapshots.

use crate::{hardware, report::Sample};
use std::collections::{HashMap, HashSet};
use std::io;
use std::os::windows::io::AsRawHandle;
use std::process::Child;
use std::ptr::{null, null_mut};
use std::time::Instant;
use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::System::{
    Diagnostics::ToolHelp::*,
    JobObjects::*,
    ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX},
    Threading::*,
};

struct Handle(HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: Only successfully opened handles are wrapped.
        unsafe { CloseHandle(self.0) };
    }
}
fn ticks(t: FILETIME) -> u64 {
    (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime)
}

pub(crate) struct Job(Handle);
impl Job {
    pub fn own(child: &mut Child) -> io::Result<Self> {
        let result = (|| {
            // SAFETY: Creates an unnamed job owned by this process.
            let raw = unsafe { CreateJobObjectW(null(), null()) };
            if raw.is_null() {
                return Err(io::Error::last_os_error());
            }
            let job = Handle(raw);
            let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            // SAFETY: Correct initialized struct/size and a process handle owned by Child.
            if unsafe {
                SetInformationJobObject(
                    job.0,
                    JobObjectExtendedLimitInformation,
                    (&mut limits as *mut JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                    size_of_val(&limits) as u32,
                ) != 0
                    && AssignProcessToJobObject(job.0, child.as_raw_handle().cast()) != 0
            } {
                Ok(Self(job))
            } else {
                Err(io::Error::last_os_error())
            }
        })();
        if result.is_err() {
            let _ = child.kill();
            let _ = child.wait();
        }
        result
    }

    fn accounting(&self) -> Option<JOBOBJECT_BASIC_ACCOUNTING_INFORMATION> {
        let mut info = JOBOBJECT_BASIC_ACCOUNTING_INFORMATION::default();
        // SAFETY: Correct initialized struct and size, queried against the owned job.
        (unsafe {
            QueryInformationJobObject(
                self.0 .0,
                JobObjectBasicAccountingInformation,
                (&mut info as *mut JOBOBJECT_BASIC_ACCOUNTING_INFORMATION).cast(),
                size_of_val(&info) as u32,
                null_mut(),
            )
        } != 0)
            .then_some(info)
    }

    pub fn active(&self) -> Option<u32> {
        self.accounting().map(|info| info.ActiveProcesses)
    }

    pub fn cpu_seconds(&self) -> Option<f64> {
        self.accounting()
            .map(|info| (info.TotalUserTime + info.TotalKernelTime) as f64 / 10_000_000.0)
    }

    pub fn peak_commit(&self) -> Option<u64> {
        let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        // SAFETY: Correct initialized struct and size, queried against the owned job.
        (unsafe {
            QueryInformationJobObject(
                self.0 .0,
                JobObjectExtendedLimitInformation,
                (&mut info as *mut JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                size_of_val(&info) as u32,
                null_mut(),
            )
        } != 0)
            .then_some(info.PeakJobMemoryUsed as u64)
    }
}

#[derive(Hash, Eq, PartialEq, Clone, Copy)]
struct Identity {
    pid: u32,
    creation: u64,
}

#[derive(Clone, Copy)]
struct Totals {
    cpu: u64,
    io: Option<(u64, u64)>,
}

fn cpu_time(process: HANDLE) -> Option<(u64, u64)> {
    let (mut start, mut exit, mut kernel, mut user) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    // SAFETY: The caller borrows a process handle and all four outputs are valid.
    (unsafe { GetProcessTimes(process, &mut start, &mut exit, &mut kernel, &mut user) } != 0)
        .then(|| (ticks(start), ticks(kernel) + ticks(user)))
}

pub(crate) fn exited_wall_ms(process: &Child) -> Option<u64> {
    let (mut start, mut end, mut kernel, mut user) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    // SAFETY: The child owns the queried handle and all four outputs are live.
    if unsafe {
        GetProcessTimes(
            process.as_raw_handle().cast(),
            &mut start,
            &mut end,
            &mut kernel,
            &mut user,
        )
    } == 0
    {
        return None;
    }
    ticks(end)
        .checked_sub(ticks(start))
        .map(|value| value / 10_000)
}

pub(crate) struct Collector {
    clock: Instant,
    previous: HashMap<Identity, Totals>,
    previous_time: Option<u64>,
    previous_phase: &'static str,
    logical: u32,
    wmi: Option<wmi::WMIConnection>,
}

impl Collector {
    pub fn new() -> Self {
        Self {
            clock: Instant::now(),
            previous: HashMap::new(),
            previous_time: None,
            previous_phase: "",
            logical: unsafe { GetActiveProcessorCount(ALL_PROCESSOR_GROUPS) }.max(1),
            wmi: wmi::WMIConnection::new().ok(),
        }
    }

    pub fn sample(&mut self, job: &Job, phase: &'static str) -> Sample {
        let query_start = Instant::now();
        // SAFETY: Pseudo handle is borrowed without closing it.
        let own_cpu = || cpu_time(unsafe { GetCurrentProcess() }).map(|p| p.1);
        let before = own_cpu();
        let mut sample = Sample {
            elapsed_ms: self.clock.elapsed().as_millis() as u64,
            phase,
            ..Sample::default()
        };
        sample.interval_ms = self
            .previous_time
            .map_or(0, |previous| sample.elapsed_ms - previous);
        let comparable = sample.interval_ms > 0 && self.previous_phase == phase;
        let mut this = HashMap::new();
        let mut ids = HashSet::new();
        // SAFETY: Toolhelp returns an independent snapshot. Every entry records its struct size.
        let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
        if snapshot != INVALID_HANDLE_VALUE {
            let snap = Handle(snapshot);
            let mut entry = PROCESSENTRY32W {
                dwSize: size_of::<PROCESSENTRY32W>() as u32,
                ..PROCESSENTRY32W::default()
            };
            let mut has_entry = unsafe { Process32FirstW(snap.0, &mut entry) } != 0;
            while has_entry {
                let pid = entry.th32ProcessID;
                let threads = entry.cntThreads;
                has_entry = unsafe { Process32NextW(snap.0, &mut entry) } != 0;
                let raw = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
                if raw.is_null() {
                    continue;
                }
                let process = Handle(raw);
                let mut belongs = 0;
                if unsafe { IsProcessInJob(process.0, job.0 .0, &mut belongs) } == 0 || belongs == 0
                {
                    continue;
                }
                let Some((creation, cpu)) = cpu_time(process.0) else {
                    continue;
                };
                let id = Identity { pid, creation };
                ids.insert(pid);
                let mut mem = PROCESS_MEMORY_COUNTERS_EX::default();
                let mut handles = 0;
                let mut io = IO_COUNTERS::default();
                let has_io = unsafe { GetProcessIoCounters(process.0, &mut io) } != 0;
                let totals = Totals {
                    cpu,
                    io: has_io.then_some((io.ReadTransferCount, io.WriteTransferCount)),
                };
                if unsafe {
                    K32GetProcessMemoryInfo(
                        process.0,
                        (&mut mem as *mut PROCESS_MEMORY_COUNTERS_EX).cast(),
                        size_of_val(&mem) as u32,
                    )
                } != 0
                {
                    *sample.working_set_bytes.get_or_insert(0) += mem.WorkingSetSize as u64;
                    sample.memory_processes += 1;
                    *sample.private_bytes.get_or_insert(0) += mem.PrivateUsage as u64;
                }
                sample.threads = Some(sample.threads.unwrap_or_default() + u64::from(threads));
                if unsafe { GetProcessHandleCount(process.0, &mut handles) } != 0 {
                    sample.handles = Some(sample.handles.unwrap_or_default() + u64::from(handles));
                }
                if let Some(old) = self.previous.get(&id).filter(|_| comparable) {
                    if let Some(delta) = cpu.checked_sub(old.cpu) {
                        sample.cpu_processes += 1;
                        *sample.cpu_seconds_delta.get_or_insert(0.0) += delta as f64 / 10_000_000.0;
                    }
                    if let (Some((read, write)), Some((old_read, old_write))) = (totals.io, old.io)
                    {
                        if let (Some(read), Some(write)) =
                            (read.checked_sub(old_read), write.checked_sub(old_write))
                        {
                            *sample.transfer_read_bytes_delta.get_or_insert(0) += read;
                            *sample.transfer_write_bytes_delta.get_or_insert(0) += write;
                        }
                    }
                }
                this.insert(id, totals);
            }
        }
        if let Some(conn) = self.wmi.as_ref().filter(|_| !ids.is_empty()) {
            if let Some(rows) = hardware::query(
                conn,
                "SELECT IDProcess,WorkingSetPrivate FROM Win32_PerfFormattedData_PerfProc_Process",
            ) {
                let values: Vec<_> = rows
                    .iter()
                    .filter_map(|row| {
                        let pid = hardware::number(row, "IDProcess")?.try_into().ok()?;
                        ids.contains(&pid)
                            .then(|| hardware::number(row, "WorkingSetPrivate"))
                            .flatten()
                    })
                    .collect();
                if values.len() == ids.len() {
                    sample.private_working_set_bytes = Some(values.iter().sum());
                }
            }
            if let Some(rows) = hardware::query(conn, "SELECT Name,UtilizationPercentage FROM Win32_PerfFormattedData_GPUPerformanceCounters_GPUEngine") {
                sample.gpu_max_engine_percent = rows.iter().filter_map(|row| {
                    let wmi::Variant::String(name) = row.get("Name")? else { return None };
                    let pid = name.strip_prefix("pid_")?.split('_').next()?.parse().ok()?;
                    ids.contains(&pid).then(|| hardware::number(row, "UtilizationPercentage")).flatten()
                }).max();
            }
        }
        if let Some(conn) = self.wmi.as_ref() {
            if let Some(rows) = hardware::query(conn, "SELECT DiskReadBytesPersec,DiskWriteBytesPersec FROM Win32_PerfFormattedData_PerfDisk_PhysicalDisk WHERE Name = '_Total'") {
                if let Some(row) = rows.first() {
                    sample.system_disk_read_bytes_per_second = hardware::number(row, "DiskReadBytesPersec");
                    sample.system_disk_write_bytes_per_second = hardware::number(row, "DiskWriteBytesPersec");
                }
            }
            if let Some(rows) = hardware::query(
                conn,
                "SELECT PageReadsPersec FROM Win32_PerfFormattedData_PerfOS_Memory",
            ) {
                sample.system_hard_fault_read_ops_per_second = rows
                    .first()
                    .and_then(|row| hardware::number(row, "PageReadsPersec"));
            }
        }
        sample.processes = this.len();
        sample.system_commit_bytes =
            hardware::memory().map(|m| (m.CommitTotal * m.PageSize) as u64);
        sample.cpu_percent_core = sample
            .cpu_seconds_delta
            .map(|s| 100_000.0 * s / sample.interval_ms as f64);
        sample.cpu_percent_machine = sample
            .cpu_percent_core
            .map(|cpu| cpu / f64::from(self.logical));
        sample.collector_ms = query_start.elapsed().as_millis() as u64;
        sample.collector_cpu_ms = own_cpu()
            .zip(before)
            .map(|(after, before)| after.saturating_sub(before) as f64 / 10_000.0);
        self.previous = this;
        self.previous_phase = phase;
        self.previous_time = Some(sample.elapsed_ms);
        sample
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn observes_job_children() {
        use std::process::{Command, Stdio};
        let exe = std::env::current_exe().unwrap();
        let mut root = Command::new(exe)
            .args(["--exact", "collector::tests::fixture_parent", "--ignored"])
            .env("TESTKIT_COLLECTOR_FIXTURE", "1")
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let job = Job::own(&mut root).unwrap();
        let deadline = Instant::now() + std::time::Duration::from_secs(8);
        let mut collector = Collector::new();
        loop {
            if collector.sample(&job, "fixture").processes >= 2 {
                break;
            }
            assert!(Instant::now() < deadline, "child process was not sampled");
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        drop(job);
        let _ = root.wait();
    }
    #[test]
    #[ignore]
    fn fixture_parent() {
        if std::env::var("TESTKIT_COLLECTOR_FIXTURE").as_deref() != Ok("1") {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "collector::tests::fixture_leaf", "--ignored"])
            .spawn()
            .unwrap();
        child.wait().unwrap();
    }
    #[test]
    #[ignore]
    fn fixture_leaf() {
        std::thread::sleep(std::time::Duration::from_secs(12));
    }
}
