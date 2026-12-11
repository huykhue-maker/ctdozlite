//! Sample one owned Windows job and keep identity across process snapshots.

use crate::{hardware, report::Sample};
use std::collections::{HashMap, HashSet};
use std::io;
use std::os::windows::io::AsRawHandle;
use std::process::Child;
use std::ptr::{null, null_mut};
use std::sync::mpsc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_MORE_DATA, FILETIME, HANDLE, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::System::{
    Diagnostics::ToolHelp::*,
    JobObjects::*,
    Performance::*,
    ProcessStatus::{
        K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX, PROCESS_MEMORY_COUNTERS_EX2,
    },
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

    fn process_ids(&self) -> Option<HashSet<u32>> {
        // The two DWORD header fields occupy one pointer-sized slot on Windows x64.
        let mut buffer = vec![0usize; 33];
        loop {
            // SAFETY: The buffer is aligned for the variable-length array of ULONG_PTR.
            let result = unsafe {
                QueryInformationJobObject(
                    self.0 .0,
                    JobObjectBasicProcessIdList,
                    buffer.as_mut_ptr().cast(),
                    (buffer.len() * size_of::<usize>()) as u32,
                    null_mut(),
                )
            };
            if result != 0 {
                let count = (buffer[0] >> 32) as usize;
                return Some(
                    buffer
                        .get(1..1 + count)?
                        .iter()
                        .map(|pid| *pid as u32)
                        .collect(),
                );
            }
            if io::Error::last_os_error().raw_os_error() != Some(ERROR_MORE_DATA as i32)
                || buffer.len() >= 4096
            {
                return None;
            }
            buffer.resize(buffer.len() * 2, 0);
        }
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

pub(crate) struct Attached {
    root: Identity,
    process: Handle,
}

impl Attached {
    pub fn open(pid: u32) -> Option<Self> {
        // SAFETY: Query-only handle. An attachment never owns the process or its job.
        let raw = unsafe {
            OpenProcess(
                PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
                0,
                pid,
            )
        };
        if raw.is_null() {
            return None;
        }
        let process = Handle(raw);
        let (creation, _) = cpu_time(process.0)?;
        Some(Self {
            root: Identity { pid, creation },
            process,
        })
    }

    pub fn image(&self) -> Option<std::path::PathBuf> {
        use std::os::windows::ffi::OsStringExt;
        let mut name = vec![0; 32768];
        let mut length = name.len() as u32;
        // SAFETY: Windows writes at most length UTF-16 units to the live buffer.
        if unsafe {
            QueryFullProcessImageNameW(
                self.process.0,
                PROCESS_NAME_WIN32,
                name.as_mut_ptr(),
                &mut length,
            )
        } == 0
        {
            return None;
        }
        Some(std::ffi::OsString::from_wide(&name[..length as usize]).into())
    }

    pub fn alive(&self) -> bool {
        // SAFETY: Zero wait is a status read on the original, retained process handle.
        unsafe {
            WaitForSingleObject(self.process.0, 0) == windows_sys::Win32::Foundation::WAIT_TIMEOUT
        }
    }

    fn tree(&self, entries: &[PROCESSENTRY32W]) -> Option<HashMap<u32, u64>> {
        if !self.alive() {
            return None;
        }
        let mut by_parent = HashMap::<u32, Vec<u32>>::new();
        for entry in entries {
            by_parent
                .entry(entry.th32ParentProcessID)
                .or_default()
                .push(entry.th32ProcessID);
        }
        let mut queue = vec![self.root];
        let mut members = HashMap::from([(self.root.pid, self.root.creation)]);
        while let Some(parent) = queue.pop() {
            for &pid in by_parent.get(&parent.pid).into_iter().flatten() {
                if members.contains_key(&pid) {
                    continue;
                }
                // SAFETY: This handle has no write, suspend, or terminate access.
                let raw = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
                if raw.is_null() {
                    // Mark this observed child unreadable. It contributes to expected coverage.
                    members.insert(pid, 0);
                    continue;
                }
                let handle = Handle(raw);
                if let Some((creation, _)) = cpu_time(handle.0) {
                    if creation >= parent.creation {
                        members.insert(pid, creation);
                        queue.push(Identity { pid, creation });
                    }
                } else {
                    members.insert(pid, 0);
                }
            }
        }
        Some(members)
    }
}

fn process_snapshot() -> Vec<PROCESSENTRY32W> {
    // SAFETY: Toolhelp returns an independent snapshot and the entry includes its full size.
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snapshot == INVALID_HANDLE_VALUE {
        return Vec::new();
    }
    let snapshot = Handle(snapshot);
    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..PROCESSENTRY32W::default()
    };
    let mut present = unsafe { Process32FirstW(snapshot.0, &mut entry) } != 0;
    let mut processes = Vec::new();
    while present {
        processes.push(entry);
        present = unsafe { Process32NextW(snapshot.0, &mut entry) } != 0;
    }
    processes
}

enum Scope<'a> {
    Owned(&'a Job),
    External(&'a Attached),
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
    slow: Option<SlowWorker>,
    counters_pending: bool,
}

impl Collector {
    pub fn new() -> Self {
        Self {
            clock: Instant::now(),
            previous: HashMap::new(),
            previous_time: None,
            previous_phase: "",
            logical: unsafe { GetActiveProcessorCount(ALL_PROCESSOR_GROUPS) }.max(1),
            slow: SlowWorker::spawn(),
            counters_pending: false,
        }
    }

    pub fn reset_period(&mut self) {
        self.previous.clear();
        self.previous_phase = "";
        self.previous_time = None;
    }

    pub fn sample(&mut self, job: &Job, phase: &'static str) -> Sample {
        self.collect(Scope::Owned(job), phase)
    }

    pub fn sample_attached(&mut self, attached: &Attached, phase: &'static str) -> Sample {
        self.collect(Scope::External(attached), phase)
    }

    fn collect(&mut self, scope: Scope<'_>, phase: &'static str) -> Sample {
        let query_start = Instant::now();
        let before = thread_cpu();
        let mut sample = Sample {
            elapsed_ms: self.clock.elapsed().as_millis() as u64,
            phase,
            unix_ms: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as u64,
            ..Sample::default()
        };
        sample.interval_ms = self
            .previous_time
            .filter(|_| self.previous_phase == phase)
            .map_or(0, |previous| sample.elapsed_ms - previous);
        let comparable = sample.interval_ms > 0;
        let mut this = HashMap::new();
        let entries = process_snapshot();
        let (owned, members, attached) = match scope {
            Scope::Owned(job) => (Some(job), job.process_ids(), None),
            Scope::External(process) => (None, None, process.tree(&entries)),
        };
        sample.expected_processes = members
            .as_ref()
            .map(HashSet::len)
            .or_else(|| attached.as_ref().map(HashMap::len));
        for entry in entries {
            let pid = entry.th32ProcessID;
            let threads = entry.cntThreads;
            if members.as_ref().is_some_and(|ids| !ids.contains(&pid))
                || (owned.is_none() && attached.as_ref().is_none_or(|ids| !ids.contains_key(&pid)))
            {
                continue;
            }
            let raw = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
            if raw.is_null() {
                continue;
            }
            let process = Handle(raw);
            if let Some(job) = owned {
                let mut belongs = 0;
                // SAFETY: Both handles remain open during the membership check.
                if unsafe { IsProcessInJob(process.0, job.0 .0, &mut belongs) } == 0 || belongs == 0
                {
                    continue;
                }
            }
            let Some((creation, cpu)) = cpu_time(process.0) else {
                continue;
            };
            if attached
                .as_ref()
                .is_some_and(|ids| ids.get(&pid) != Some(&creation))
            {
                continue;
            }
            let id = Identity { pid, creation };

            let mut handles = 0;
            let mut io = IO_COUNTERS::default();
            let has_io = unsafe { GetProcessIoCounters(process.0, &mut io) } != 0;
            let totals = Totals {
                cpu,
                io: has_io.then_some((io.ReadTransferCount, io.WriteTransferCount)),
            };
            if let Some((working_set, private, private_working_set)) = memory(process.0) {
                *sample.working_set_bytes.get_or_insert(0) += working_set;
                sample.memory_processes += 1;
                *sample.private_bytes.get_or_insert(0) += private;
                if let Some(bytes) = private_working_set {
                    *sample.private_working_set_bytes.get_or_insert(0) += bytes;
                    sample.private_working_set_processes += 1;
                }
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
                if let (Some((read, write)), Some((old_read, old_write))) = (totals.io, old.io) {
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
        if sample.private_working_set_processes != this.len()
            || sample.expected_processes.is_some_and(|n| n != this.len())
        {
            sample.private_working_set_bytes = None;
        }
        if let Some(worker) = &self.slow {
            if let Ok(reading) = worker.results.try_recv() {
                self.counters_pending = false;
                sample.counter_worker_ms = Some(reading.wall_ms);
                sample.counter_worker_cpu_ms = reading.cpu_ms;
                let age = reading.observed.elapsed();
                sample.counter_age_ms = Some(age.as_millis() as u64);
                sample.system_disk_read_bytes_per_second = reading.system[0];
                sample.system_disk_write_bytes_per_second = reading.system[1];
                sample.system_hard_fault_read_ops_per_second = reading.system[2];
                if age <= Duration::from_secs(6) {
                    sample.gpu_max_engine_percent = reading
                        .engines
                        .into_iter()
                        .filter(|(id, _)| this.contains_key(id))
                        .map(|(_, value)| value)
                        .max();
                }
            }
            if !self.counters_pending
                && worker
                    .requests
                    .try_send(this.keys().copied().collect())
                    .is_ok()
            {
                self.counters_pending = true;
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
        sample.collector_cpu_ms = thread_cpu()
            .zip(before)
            .map(|(after, before)| after.saturating_sub(before) as f64 / 10_000.0);
        self.previous = this;
        self.previous_phase = phase;
        self.previous_time = Some(sample.elapsed_ms);
        sample
    }
}

fn memory(process: HANDLE) -> Option<(u64, u64, Option<u64>)> {
    let mut extended = PROCESS_MEMORY_COUNTERS_EX2 {
        cb: size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32,
        ..Default::default()
    };
    let mut legacy = PROCESS_MEMORY_COUNTERS_EX {
        cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
        ..Default::default()
    };
    // SAFETY: Both structs have the documented PSAPI layout and are writable during the call.
    unsafe {
        if K32GetProcessMemoryInfo(
            process,
            (&mut extended as *mut PROCESS_MEMORY_COUNTERS_EX2).cast(),
            size_of_val(&extended) as u32,
        ) != 0
        {
            let working_set = extended.WorkingSetSize as u64;
            let private_set = extended.PrivateWorkingSetSize as u64;
            return Some((
                working_set,
                extended.PrivateUsage as u64,
                (private_set <= working_set).then_some(private_set),
            ));
        }
        (K32GetProcessMemoryInfo(
            process,
            (&mut legacy as *mut PROCESS_MEMORY_COUNTERS_EX).cast(),
            size_of_val(&legacy) as u32,
        ) != 0)
            .then_some((
                legacy.WorkingSetSize as u64,
                legacy.PrivateUsage as u64,
                None,
            ))
    }
}

struct SystemCounters {
    query: PDH_HQUERY,
    counters: [PDH_HCOUNTER; 3],
}

impl SystemCounters {
    fn new() -> Option<Self> {
        let mut query = null_mut();
        // SAFETY: A null source selects live counters; Windows initializes the output handle.
        if unsafe { PdhOpenQueryW(null(), 0, &mut query) } != 0 {
            return None;
        }
        let mut counters = [null_mut(); 3];
        for (counter, path) in counters.iter_mut().zip([
            r"\PhysicalDisk(_Total)\Disk Read Bytes/sec",
            r"\PhysicalDisk(_Total)\Disk Write Bytes/sec",
            r"\Memory\Page Reads/sec",
        ]) {
            let path = crate::automation::wide(path);
            // SAFETY: The path lives through the call and counter is a writable handle slot.
            unsafe { PdhAddEnglishCounterW(query, path.as_ptr(), 0, counter) };
        }
        Some(Self { query, counters })
    }

    fn read(&self) -> [Option<u64>; 3] {
        // SAFETY: This query and its counters are confined to the worker thread.
        if unsafe { PdhCollectQueryData(self.query) } != 0 {
            return [None; 3];
        }
        self.counters.map(|counter| {
            let mut value = PDH_FMT_COUNTERVALUE::default();
            // SAFETY: PDH_FMT_LARGE selects the largeValue union member. Status 0/1 is valid data.
            if !counter.is_null()
                && unsafe {
                    PdhGetFormattedCounterValue(counter, PDH_FMT_LARGE, null_mut(), &mut value)
                } == 0
                && value.CStatus <= 1
            {
                u64::try_from(unsafe { value.Anonymous.largeValue }).ok()
            } else {
                None
            }
        })
    }
}

impl Drop for SystemCounters {
    fn drop(&mut self) {
        // SAFETY: Closing the query releases all the counter handles associated with it.
        unsafe { PdhCloseQuery(self.query) };
    }
}

struct GpuReading {
    observed: Instant,
    wall_ms: u64,
    cpu_ms: Option<f64>,
    system: [Option<u64>; 3],
    engines: Vec<(Identity, u64)>,
}

fn thread_cpu() -> Option<u64> {
    let mut start = FILETIME::default();
    let mut end = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    // SAFETY: The pseudo-handle is borrowed, and each output has its own storage.
    (unsafe {
        GetThreadTimes(
            GetCurrentThread(),
            &mut start,
            &mut end,
            &mut kernel,
            &mut user,
        )
    } != 0)
        .then(|| ticks(kernel) + ticks(user))
}

struct SlowWorker {
    requests: mpsc::SyncSender<Vec<Identity>>,
    results: mpsc::Receiver<GpuReading>,
}

impl SlowWorker {
    fn spawn() -> Option<Self> {
        let (requests, input) = mpsc::sync_channel::<Vec<Identity>>(1);
        let (output, results) = mpsc::sync_channel(1);
        std::thread::Builder::new().name("benchmark-counters".into()).spawn(move || {
            let conn = wmi::WMIConnection::new().ok();
            let counters = SystemCounters::new();
            while let Ok(ids) = input.recv() {
                let observed = Instant::now();
                let before = thread_cpu();
                let system = counters.as_ref().map_or([None; 3], SystemCounters::read);
                let mut engines = Vec::new();
                if let Some(conn) = conn.as_ref().filter(|_| !ids.is_empty()) {
                    let identities: HashMap<_, _> = ids.into_iter().map(|id| (id.pid, id)).collect();
                    if let Some(rows) = hardware::query(conn, "SELECT Name,UtilizationPercentage FROM Win32_PerfFormattedData_GPUPerformanceCounters_GPUEngine") {
                        engines.extend(rows.iter().filter_map(|row| {
                            let wmi::Variant::String(name) = row.get("Name")? else { return None };
                            let pid = name.strip_prefix("pid_")?.split('_').next()?.parse().ok()?;
                            Some((*identities.get(&pid)?, hardware::number(row, "UtilizationPercentage")?))
                        }));
                    }
                }
                let cpu_ms = thread_cpu().zip(before)
                    .map(|(after, before)| after.saturating_sub(before) as f64 / 10_000.0);
                if output.send(GpuReading {
                    observed, system, engines, cpu_ms, wall_ms: observed.elapsed().as_millis() as u64
                }).is_err() {
                    break;
                }
            }
        }).ok()?;
        Some(Self { requests, results })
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
        let attached = Attached::open(root.id()).unwrap();
        let mut largest_ms = 0;
        loop {
            let sample = collector.sample(&job, "fixture");
            largest_ms = largest_ms.max(sample.collector_ms);
            if let Some((private, total)) = sample
                .private_working_set_bytes
                .zip(sample.working_set_bytes)
            {
                assert!(private <= total);
            }
            if sample.processes >= 2 {
                assert_eq!(sample.expected_processes, Some(sample.processes));
                break;
            }
            assert!(Instant::now() < deadline, "child process was not sampled");
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        let external = collector.sample_attached(&attached, "attached_fixture");
        assert!(external.processes >= 2, "attach did not observe the child");
        drop(attached);
        assert!(
            root.try_wait().unwrap().is_none(),
            "attach drop stopped the root"
        );
        eprintln!("\ncollector fast path: largest observed {largest_ms} ms");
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
