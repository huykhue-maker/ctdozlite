//! Application adapter and the Quick Test lifecycle.

use crate::{
    collector::{Attached, Collector, Job},
    hardware, package,
    report::{self, Sample, Step},
};
use std::io::Write;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{HWND, LPARAM};
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub(crate) const DURATIONS_MINUTES: [u64; 6] = [1, 3, 5, 10, 20, 60];

#[derive(Clone, Copy, Default)]
pub(crate) struct Options {
    pub minutes: Option<u64>,
    pub official_pid: Option<u32>,
}

impl Options {
    fn seconds(self, default: u64) -> u64 {
        self.minutes
            .filter(|minutes| DURATIONS_MINUTES.contains(minutes))
            .map_or(default, |minutes| minutes * 60)
    }

    pub fn estimated_seconds(self, mode: &str) -> Option<u64> {
        match mode {
            "express" => Some(75),
            "quick_online" | "offline" => Some(self.seconds(60) + 125),
            "full" => Some(self.seconds(1200) + 185),
            "hardware" => Some(15),
            "comparison" | "real_usage" | "battery" | "media" => None,
            _ => None,
        }
    }
}

pub(crate) struct App {
    binary: PathBuf,
}

impl App {
    fn new(root: &Path) -> Self {
        Self {
            binary: root.join(package::APP),
        }
    }
    fn command(&self) -> Command {
        let mut command = Command::new(&self.binary);
        command
            .current_dir(self.binary.parent().unwrap())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        command
    }
    fn open(&self, profile: &Path) -> std::io::Result<(Child, Job)> {
        let mut command = self.command();
        command.creation_flags(CREATE_NO_WINDOW);
        command
            .args(["--gui", "--testkit-control", "--data-dir"])
            .arg(profile)
            .stdin(Stdio::piped());
        let mut child = command.spawn()?;
        let job = Job::own(&mut child)?;
        Ok((child, job))
    }
}

enum ClientProcess {
    Owned(Child, Job),
    Attached(Attached),
}

impl ClientProcess {
    fn alive(&mut self) -> bool {
        match self {
            Self::Owned(child, _) => matches!(child.try_wait(), Ok(None)),
            Self::Attached(process) => process.alive(),
        }
    }

    fn sample(&self, collector: &mut Collector, phase: &'static str) -> Sample {
        let (mut row, client) = match self {
            Self::Owned(_, job) => (collector.sample(job, phase), "lite"),
            Self::Attached(process) => (collector.sample_attached(process, phase), "official"),
        };
        row.client = client;
        row
    }
}

fn official_image(process: &Attached) -> Option<PathBuf> {
    let image = process.image()?;
    image
        .file_name()?
        .to_str()?
        .eq_ignore_ascii_case("Zalo.exe")
        .then_some(image)
}

pub(crate) fn official_windows() -> Vec<u32> {
    unsafe extern "system" fn visit(hwnd: HWND, parameter: LPARAM) -> i32 {
        // SAFETY: EnumWindows calls this synchronously with the live vector pointer.
        let candidates = unsafe { &mut *(parameter as *mut Vec<u32>) };
        if unsafe { IsWindowVisible(hwnd) } != 0 && unsafe { GetWindow(hwnd, GW_OWNER) }.is_null() {
            let mut pid = 0;
            unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
            if pid != 0 {
                candidates.push(pid);
            }
        }
        1
    }
    let mut candidates = Vec::new();
    unsafe { EnumWindows(Some(visit), (&mut candidates as *mut Vec<u32>) as LPARAM) };
    candidates.sort_unstable();
    candidates.dedup();
    candidates.retain(|pid| {
        Attached::open(*pid).is_some_and(|process| official_image(&process).is_some())
    });
    candidates
}

fn attach_official(selected: Option<u32>) -> Option<Attached> {
    let candidates = official_windows();
    let pid = match selected {
        Some(pid) => candidates.contains(&pid).then_some(pid)?,
        None => (candidates.len() == 1).then(|| candidates[0])?,
    };
    let process = Attached::open(pid)?;
    official_image(&process)?;
    Some(process)
}

fn step(name: &'static str, status: &'static str, reason: &'static str) -> Step {
    Step {
        name,
        status,
        reason,
        milliseconds: None,
        exit_code: None,
    }
}

pub(crate) fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain([0]).collect()
}

fn window(pid: u32) -> Option<HWND> {
    struct Search {
        pid: u32,
        found: HWND,
    }
    unsafe extern "system" fn visit(hwnd: HWND, param: LPARAM) -> i32 {
        // SAFETY: EnumWindows invokes this synchronously with the live Search pointer.
        let search = unsafe { &mut *(param as *mut Search) };
        let mut owner = 0;
        unsafe { GetWindowThreadProcessId(hwnd, &mut owner) };
        if owner == search.pid
            && unsafe { IsWindowVisible(hwnd) } != 0
            && unsafe { GetWindow(hwnd, GW_OWNER) }.is_null()
        {
            search.found = hwnd;
            return 0;
        }
        1
    }
    let mut search = Search {
        pid,
        found: std::ptr::null_mut(),
    };
    unsafe { EnumWindows(Some(visit), (&mut search as *mut Search) as LPARAM) };
    (!search.found.is_null()).then_some(search.found)
}

#[derive(Debug, PartialEq, Eq)]
enum WindowState {
    Gone,
    Hidden,
    Minimized,
    Tray,
    Visible,
}

fn classify_window(visible: bool, minimized: bool, tool_window: bool) -> WindowState {
    match (visible, minimized, tool_window) {
        (_, true, true) => WindowState::Tray,
        (false, _, _) => WindowState::Hidden,
        (true, true, false) => WindowState::Minimized,
        (true, false, false) => WindowState::Visible,
        (true, false, true) => WindowState::Hidden,
    }
}

fn window_state(hwnd: HWND, pid: u32) -> WindowState {
    let mut actual = 0;
    // SAFETY: Window APIs accept stale handles and return failure; validate the owner before reuse.
    unsafe {
        if GetWindowThreadProcessId(hwnd, &mut actual) == 0 || actual != pid {
            return WindowState::Gone;
        }
        classify_window(
            IsWindowVisible(hwnd) != 0,
            IsIconic(hwnd) != 0,
            GetWindowLongPtrW(hwnd, GWL_EXSTYLE) & WS_EX_TOOLWINDOW as isize != 0,
        )
    }
}

fn readiness(child: &Child, started: Instant, warm: bool, cancel: &AtomicBool) -> Step {
    let name = if warm {
        "warm_window_responsive"
    } else {
        "first_window_responsive"
    };
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline && !cancel.load(Ordering::Relaxed) {
        if let Some(hwnd) = window(child.id()) {
            // SAFETY: Sends a bounded no-op to the discovered window. Null discards the result.
            if unsafe {
                SendMessageTimeoutW(
                    hwnd,
                    WM_NULL,
                    0,
                    0,
                    SMTO_ABORTIFHUNG,
                    200,
                    std::ptr::null_mut(),
                )
            } != 0
            {
                return Step {
                    milliseconds: Some(started.elapsed().as_millis() as u64),
                    ..step(name, "pass", "window_message_pump_responded")
                };
            }
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    step(name, "skip", "message_pump_response_not_observed")
}

fn wait_exit(child: &mut Child, duration: Duration) -> Option<i32> {
    let end = Instant::now() + duration;
    loop {
        if let Some(status) = child.try_wait().ok()? {
            return status.code();
        }
        if Instant::now() >= end {
            return None;
        }
        std::thread::sleep(Duration::from_millis(30));
    }
}

fn version(app: &App) -> Step {
    let Ok(mut child) = app
        .command()
        .arg("--version")
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
    else {
        return step("version_runtime", "fail", "launch_failed");
    };
    let start = Instant::now();
    let Ok(_job) = Job::own(&mut child) else {
        return step("version_runtime", "fail", "job_assignment_failed");
    };
    let code = wait_exit(&mut child, Duration::from_secs(15));
    if code.is_none() {
        let _ = child.kill();
        let _ = child.wait();
    }
    Step {
        exit_code: code,
        milliseconds: Some(start.elapsed().as_millis() as u64),
        ..match code {
            Some(0) => step("version_runtime", "pass", "exit_zero"),
            Some(_) => step("version_runtime", "fail", "nonzero_exit"),
            None => step("version_runtime", "fail", "timeout"),
        }
    }
}

fn wait_window(child: &mut Child, start: Instant, name: &'static str, cancel: &AtomicBool) -> Step {
    while start.elapsed() < Duration::from_secs(30) && !cancel.load(Ordering::Relaxed) {
        if let Ok(Some(status)) = child.try_wait() {
            return Step {
                exit_code: status.code(),
                ..step(name, "fail", "exit_before_window")
            };
        }
        if window(child.id()).is_some() {
            return Step {
                milliseconds: Some(start.elapsed().as_millis() as u64),
                ..step(name, "pass", "first_visible_window")
            };
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    if cancel.load(Ordering::Relaxed) {
        step(name, "skip", "cancelled")
    } else {
        step(name, "fail", "window_timeout")
    }
}

struct Runs<'a> {
    collector: Collector,
    rows: Vec<Sample>,
    steps: Vec<Step>,
    cancel: &'a AtomicBool,
    progress: &'a dyn Fn(&str),
    exit_failed: bool,
    options: Options,
}

impl Runs<'_> {
    fn phase(&mut self, child: &mut Child, job: &Job, name: &'static str, seconds: u64) {
        let end = Instant::now() + Duration::from_secs(seconds);
        loop {
            if self.cancel.load(Ordering::Relaxed) {
                break;
            }
            if let Ok(Some(status)) = child.try_wait() {
                self.steps.push(Step {
                    exit_code: status.code(),
                    ..step(name, "fail", "unexpected_exit")
                });
                return;
            }
            let start = Instant::now();
            let mut row = self.collector.sample(job, name);
            row.client = "lite";
            self.rows.push(row);
            let delay = Duration::from_secs(2).saturating_sub(start.elapsed());
            let pause = (Instant::now() + delay).min(end);
            while Instant::now() < pause && !self.cancel.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(80));
            }
            if Instant::now() >= end {
                break;
            }
        }
    }

    fn finish(&mut self, child: &mut Child, job: Job, name: &'static str) {
        let sent = child
            .stdin
            .take()
            .is_some_and(|mut input| input.write_all(b"Q").is_ok());
        (self.progress)(if sent {
            "Đang yêu cầu Lite thoát, lưu cấu hình và dọn tiến trình."
        } else {
            "Chọn Thoát từ khay hoặc dùng Ctrl+Q khi cửa sổ Lite đang có tiêu điểm."
        });
        let end = Instant::now() + Duration::from_secs(25);
        let mut code = None;
        while Instant::now() < end && (sent || !self.cancel.load(Ordering::Relaxed)) {
            if let Ok(Some(status)) = child.try_wait() {
                code = status.code();
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        self.steps.push(Step {
            exit_code: code,
            ..match code {
                Some(0) => step(name, "pass", "exit_zero"),
                Some(_) => step(name, "fail", "nonzero_exit"),
                None if self.cancel.load(Ordering::Relaxed) => step(name, "skip", "cancelled"),
                None => step(name, "fail", "graceful_exit_timeout"),
            }
        });
        self.exit_failed |= code != Some(0);
        let settle = Instant::now() + Duration::from_secs(2);
        while job.active().is_some_and(|count| count > 0)
            && Instant::now() < settle
            && code.is_some()
        {
            std::thread::sleep(Duration::from_millis(100));
        }
        self.steps.push(match job.active() {
            Some(0) => step("owned_process_cleanup", "pass", "job_empty"),
            Some(_) if code.is_none() => {
                step("owned_process_cleanup", "skip", "root_alive_at_cleanup")
            }
            Some(_) => step(
                "owned_process_cleanup",
                "fail",
                "child_processes_remaining_after_root_exit",
            ),
            None => step("owned_process_cleanup", "skip", "job_counter_unavailable"),
        });
        drop(job);
        let _ = child.wait();
    }

    fn launch(&mut self, app: &App, profile: &Path, warm: bool, express: bool, idle_secs: u64) {
        if self.cancel.load(Ordering::Relaxed) {
            return;
        }
        let name = if warm { "warm_launch" } else { "first_launch" };
        (self.progress)(if warm {
            "Đo mở lại cùng hồ sơ tạm."
        } else {
            "Đo lần mở đầu với hồ sơ tạm mới. Không đăng nhập."
        });
        let start = Instant::now();
        let Ok((mut child, job)) = app.open(profile) else {
            self.steps
                .push(step(name, "fail", "launch_or_job_assignment_failed"));
            return;
        };
        let started = wait_window(&mut child, start, name, self.cancel);
        let good = started.status == "pass";
        self.steps.push(started);
        if !good {
            drop(job);
            let _ = child.wait();
            return;
        }
        self.steps.push(readiness(&child, start, warm, self.cancel));
        if warm {
            (self.progress)("Làm ấm phiên mở lại trước khi đo idle.");
            self.phase(
                &mut child,
                &job,
                "idle_warmup",
                if express { 8 } else { 15 },
            );
            (self.progress)("Đo idle ổn định. Giữ cửa sổ mở và để ứng dụng chạy yên.");
            self.phase(
                &mut child,
                &job,
                "idle",
                if express { 45 } else { idle_secs },
            );
            if window(child.id()).is_some() {
                self.steps.push(step("idle", "pass", "window_available"));
            }
            if let Some(hwnd) =
                window(child.id()).filter(|_| !express && !self.cancel.load(Ordering::Relaxed))
            {
                (self.progress)("Đo cửa sổ thu nhỏ trong 25 giây.");
                unsafe { ShowWindowAsync(hwnd, SW_MINIMIZE) };
                std::thread::sleep(Duration::from_millis(250));
                let minimized = unsafe { IsIconic(hwnd) } != 0;
                self.steps.push(if minimized {
                    step("minimize", "pass", "window_minimized")
                } else {
                    step("minimize", "fail", "window_not_minimized")
                });
                if minimized {
                    self.phase(&mut child, &job, "minimized", 25);
                }
                if window(child.id()) == Some(hwnd) {
                    unsafe { ShowWindowAsync(hwnd, SW_RESTORE) };
                    std::thread::sleep(Duration::from_millis(300));
                }
            }
            if let Some(hwnd) =
                window(child.id()).filter(|_| !express && !self.cancel.load(Ordering::Relaxed))
            {
                (self.progress)("Kiểm tra chuyển ra khay. Giữ ứng dụng trong khay khoảng 35 giây.");
                unsafe { PostMessageW(hwnd, WM_CLOSE, 0, 0) };
                let start = Instant::now();
                while window_state(hwnd, child.id()) != WindowState::Tray
                    && matches!(child.try_wait(), Ok(None))
                    && start.elapsed() < Duration::from_secs(4)
                    && !self.cancel.load(Ordering::Relaxed)
                {
                    std::thread::sleep(Duration::from_millis(100));
                }
                let hidden = window_state(hwnd, child.id()) == WindowState::Tray
                    && matches!(child.try_wait(), Ok(None));
                self.steps.push(if hidden {
                    step("tray", "pass", "iconic_tray_toolwindow_process_alive")
                } else {
                    step("tray", "skip", "tray_transition_not_observed")
                });
                if hidden {
                    self.phase(&mut child, &job, "tray", 35);
                }
                if hidden {
                    (self.progress)(
                        "Nhấp biểu tượng Zalo Lite trong khay hệ thống để khôi phục cửa sổ.",
                    );
                    let start = Instant::now();
                    while window_state(hwnd, child.id()) != WindowState::Visible
                        && start.elapsed() < Duration::from_secs(25)
                        && !self.cancel.load(Ordering::Relaxed)
                        && matches!(child.try_wait(), Ok(None))
                    {
                        std::thread::sleep(Duration::from_millis(100));
                    }
                }
                let restored = hidden && window_state(hwnd, child.id()) == WindowState::Visible;
                self.steps.push(if restored {
                    step("restore", "pass", "window_visible")
                } else {
                    step(
                        "restore",
                        "skip",
                        if hidden {
                            "restore_not_observed"
                        } else {
                            "tray_prerequisite_missing"
                        },
                    )
                });
                if restored {
                    self.phase(&mut child, &job, "restored", 10);
                }
            }
        } else {
            self.phase(
                &mut child,
                &job,
                "first_startup",
                if express { 10 } else { 20 },
            );
        }
        self.finish(
            &mut child,
            job,
            if warm { "warm_exit" } else { "first_exit" },
        );
    }
}

impl Runs<'_> {
    fn full_fixture(
        &mut self,
        root: &Path,
        report_dir: &Path,
        verify_only: bool,
    ) -> std::io::Result<()> {
        let scratch = report_dir.join(".full-fixture");
        std::fs::create_dir(&scratch)?;
        let _cleanup = Scratch(scratch.clone());
        let exe = root.join("TestKit/TestKitFixture.exe");
        (self.progress)("Full · chuẩn bị SQLite, bộ ảnh và luồng reconnect tổng hợp cục bộ.");
        let started = Instant::now();
        let fixture_seconds = if verify_only {
            0
        } else {
            self.options.seconds(1200)
        };
        let Ok(mut child) = Command::new(exe)
            .current_dir(&scratch)
            .arg(&scratch)
            .arg(fixture_seconds.to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
        else {
            self.steps
                .push(step("full_fixture", "fail", "fixture_launcher_unavailable"));
            return Ok(());
        };
        let Ok(job) = Job::own(&mut child) else {
            self.steps
                .push(step("full_fixture", "fail", "fixture_job_unavailable"));
            return Ok(());
        };
        let time_limit = Duration::from_secs(if verify_only {
            90
        } else {
            fixture_seconds + 80
        });
        let mut next = Instant::now();
        let mut last_phase = "";
        let code;
        loop {
            if let Ok(Some(exit)) = child.try_wait() {
                code = exit.code();
                break;
            }
            if started.elapsed() >= time_limit || self.cancel.load(Ordering::Relaxed) {
                code = None;
                break;
            }
            if !verify_only && Instant::now() >= next {
                let phase = match std::fs::read_to_string(scratch.join("status")).as_deref() {
                    Ok("0") => "synthetic_scroll",
                    Ok("1") => "synthetic_media",
                    Ok("2") => "synthetic_after_media",
                    Ok("3") => "synthetic_idle",
                    _ => "synthetic_sqlite_setup",
                };
                if phase != last_phase {
                    (self.progress)(&format!("Full · {phase}. Đây là harness offline riêng."));
                    last_phase = phase;
                }
                let mut row = self.collector.sample(&job, phase);
                row.client = "synthetic_harness";
                self.rows.push(row);
                next += Duration::from_secs(2);
                if next <= Instant::now() {
                    next = Instant::now() + Duration::from_secs(2);
                }
            }
            std::thread::sleep(Duration::from_millis(80));
        }
        let expected = if verify_only {
            "data_verified"
        } else {
            "complete"
        };
        let completed = code == Some(0)
            && std::fs::read_to_string(scratch.join("status"))
                .as_deref()
                .ok()
                == Some(expected);
        let mut result = if completed {
            step("full_fixture", "pass", "synthetic_fixture_completed")
        } else if self.cancel.load(Ordering::Relaxed) {
            step("full_fixture", "skip", "cancelled")
        } else {
            step("full_fixture", "fail", "synthetic_fixture_incomplete")
        };
        result.exit_code = code;
        result.milliseconds = Some(started.elapsed().as_millis() as u64);
        self.steps.push(result);
        drop(job);
        let _ = child.wait();
        Ok(())
    }
}

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[derive(Default)]
pub(crate) struct Markers {
    pub advance: AtomicU64,
    pub skip: AtomicU64,
    pub repeat: AtomicU64,
}

fn epoch_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

impl Runs<'_> {
    fn await_start(&self, markers: &Markers, instruction: &str) -> bool {
        let (advance, skip) = (
            markers.advance.load(Ordering::Relaxed),
            markers.skip.load(Ordering::Relaxed),
        );
        (self.progress)(instruction);
        let end = Instant::now() + Duration::from_secs(120);
        while Instant::now() < end
            && !self.cancel.load(Ordering::Relaxed)
            && markers.skip.load(Ordering::Relaxed) == skip
        {
            if markers.advance.load(Ordering::Relaxed) != advance {
                return true;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        false
    }

    fn comparison(
        &mut self,
        lite: &App,
        profile: &Path,
        markers: &Markers,
    ) -> (serde_json::Value, serde_json::Value) {
        use serde_json::json;
        let seconds = self.options.seconds(60);
        let mut records = Vec::new();
        let settings_before = hardware::power_and_display();
        let mut official = None;
        for (client, phase) in [
            ("lite", "comparison_lite_idle"),
            ("official", "comparison_official_idle"),
        ] {
            let prompt = if client == "lite" {
                "Đóng Zalo chính thức. Khi sẵn sàng đo Lite chưa đăng nhập, chọn Đánh dấu."
            } else {
                "Mở cửa sổ Zalo chính thức. Xác nhận đang ở màn hình chưa đăng nhập, rồi chọn Đánh dấu."
            };
            if !self.await_start(markers, prompt) {
                self.steps
                    .push(step(phase, "skip", "comparable_state_not_confirmed"));
                continue;
            }
            let startup_ms;
            let executable_bytes;
            let (mut process, scope) = if client == "lite" {
                let began = Instant::now();
                let Ok((mut child, job)) = lite.open(profile) else {
                    self.steps.push(step(
                        "comparison_lite_start",
                        "fail",
                        "launch_or_job_assignment_failed",
                    ));
                    continue;
                };
                let launched = wait_window(&mut child, began, "comparison_lite_start", self.cancel);
                startup_ms = launched.milliseconds;
                self.steps.push(launched);
                if startup_ms.is_none() {
                    drop(job);
                    let _ = child.wait();
                    continue;
                }
                executable_bytes = lite.binary.metadata().ok().map(|file| file.len());
                (ClientProcess::Owned(child, job), "owned_job")
            } else {
                let Some(attached) = attach_official(self.options.official_pid) else {
                    self.steps
                        .push(step(phase, "skip", "official_window_missing_or_ambiguous"));
                    continue;
                };
                startup_ms = None;
                executable_bytes = official_image(&attached)
                    .and_then(|file| file.metadata().ok())
                    .map(|file| file.len());
                (
                    ClientProcess::Attached(attached),
                    "read_only_window_process_tree",
                )
            };
            self.collector.reset_period();
            let warmup = Instant::now() + Duration::from_secs(15);
            (self.progress)("Làm ấm 15 giây. Giữ cửa sổ và nguồn điện ở trạng thái ban đầu.");
            while Instant::now() < warmup && process.alive() && !self.cancel.load(Ordering::Relaxed)
            {
                std::thread::sleep(Duration::from_millis(100));
            }
            let begin = self.rows.len();
            let start = Instant::now();
            let end = start + Duration::from_secs(seconds);
            let mut next = start;
            while Instant::now() < end && process.alive() && !self.cancel.load(Ordering::Relaxed) {
                if Instant::now() >= next {
                    (self.progress)(&format!(
                        "So sánh · {client}, {} / {seconds} giây.",
                        start.elapsed().as_secs()
                    ));
                    self.rows.push(process.sample(&mut self.collector, phase));
                    next += Duration::from_secs(2);
                    if next <= Instant::now() {
                        next = Instant::now() + Duration::from_secs(2);
                    }
                }
                std::thread::sleep(Duration::from_millis(80));
            }
            let samples = &self.rows[begin..];
            let mean_cpu = samples
                .iter()
                .filter_map(|s| s.cpu_seconds_delta.map(|cpu| (cpu, s.interval_ms)))
                .fold((0.0, 0u64), |(total, ms), (cpu, delta)| {
                    (total + cpu, ms + delta)
                });
            let complete = !self.cancel.load(Ordering::Relaxed)
                && process.alive()
                && start.elapsed().as_secs() >= seconds
                && samples.len() as u64 >= seconds / 3;
            records.push(json!({
                "client":client,"phase":"logged_out_idle","scope":scope,
                "startup_ms":startup_ms,"sample_count":samples.len(),"duration_ms":start.elapsed().as_millis() as u64,
                "peak_private_bytes":samples.iter().filter_map(|sample| sample.private_bytes).max(),
                "executable_bytes":executable_bytes,
                "cpu_percent_core":(mean_cpu.1>0).then(|| mean_cpu.0 * 100_000.0 / mean_cpu.1 as f64),
                "condition_matches":settings_before.is_some() && settings_before==hardware::power_and_display(),
                "completed":complete
            }));
            self.steps.push(if complete {
                step(phase, "observed", "logged_out_state_user_confirmed")
            } else {
                step(phase, "skip", "incomplete_or_process_ended")
            });
            match process {
                ClientProcess::Owned(mut child, job) => {
                    self.finish(&mut child, job, "comparison_lite_exit")
                }
                ClientProcess::Attached(process) => official = Some(process),
            }
        }
        let mut paired = Vec::new();
        if let Some(official) = official {
            if self.await_start(markers, "So sánh tương tác là tùy chọn. Bạn tự đóng Zalo chính thức trong lượt Lite hoặc giữ tải nền tương đương. Dùng tài khoản thử nghiệm và chọn Đánh dấu để tiếp tục.") {
                let environment = hardware::power_and_display();
                let lite_events = self.guided_usage(lite, profile, markers);
                if self.await_start(markers, "Mở lại Zalo chính thức nếu cần. Lặp lại cùng thao tác trên tài khoản thử nghiệm, rồi chọn Đánh dấu.") {
                    let process = if official.alive() {
                        official
                    } else if let Some(restarted) = attach_official(None) {
                        restarted
                    } else {
                        self.steps.push(step("comparison_official_usage", "skip", "official_window_missing_or_ambiguous"));
                        return (json!(records), json!(paired));
                    };
                    let official_events = self.observe_usage(ClientProcess::Attached(process), markers, "official");
                    if environment.is_some() && environment == hardware::power_and_display() {
                        for left in lite_events.iter().filter(|event| event["user_completed"] == true) {
                            let right = official_events.iter().find(|event|
                                event["phase"] == left["phase"] && event["user_completed"] == true);
                            if let Some(right) = right {
                                let (Some(l),Some(r)) = (left["duration_ms"].as_u64(),right["duration_ms"].as_u64()) else {continue};
                                if l.min(r) >= 4000 && l.abs_diff(r) <= l.max(r)/5 {
                                    paired.push(json!({"phase":left["phase"],"lite":left,"official":right}));
                                }
                            }
                        }
                    }
                }
            }
        }
        (json!(records), json!(paired))
    }

    fn battery(&mut self, lite: &App, profile: &Path, markers: &Markers) -> serde_json::Value {
        use serde_json::json;
        let mut records = Vec::new();
        let baseline = hardware::power_and_display();
        let seconds = self.options.seconds(900);
        for name in ["baseline", "lite", "official"] {
            if !hardware::on_battery() {
                self.steps
                    .push(step("battery", "skip", "discharging_not_observed"));
                break;
            }
            let preparation = if name == "official" {
                "Tự mở Zalo chính thức và giữ nguyên màn hình."
            } else {
                "Đóng các ứng dụng Zalo đang mở và giữ nguyên màn hình."
            };
            if !self.await_start(
                markers,
                &format!(
                    "Pin · {name}. {preparation} Chọn Đánh dấu để đo {seconds} giây hoặc Bỏ qua."
                ),
            ) {
                self.steps.push(step("battery", "skip", "user_skipped"));
                continue;
            }
            let mut process = match name {
                "lite" => match lite.open(profile) {
                    Ok((child, job)) => Some(ClientProcess::Owned(child, job)),
                    Err(_) => {
                        self.steps
                            .push(step("battery", "fail", "launch_or_job_assignment_failed"));
                        continue;
                    }
                },
                "official" => match attach_official(self.options.official_pid) {
                    Some(process) => Some(ClientProcess::Attached(process)),
                    None => {
                        self.steps.push(step(
                            "battery_official",
                            "skip",
                            "official_window_missing_or_ambiguous",
                        ));
                        continue;
                    }
                },
                _ => None,
            };
            let start = Instant::now();
            let conn = wmi::WMIConnection::with_namespace_path(r"ROOT\WMI").ok();
            let mut rates = Vec::new();
            let mut cpu = sysinfo::System::new();
            let mut cpu_samples = Vec::new();
            cpu.refresh_cpu_usage();
            let mut start_percent = None;
            let mut last_percent = None;
            let mut stable = true;
            while start.elapsed() < Duration::from_secs(seconds)
                && !self.cancel.load(Ordering::Relaxed)
            {
                if !hardware::on_battery() || process.as_mut().is_some_and(|p| !p.alive()) {
                    stable = false;
                    break;
                }
                if let Some(pct) = hardware::battery_percent() {
                    start_percent.get_or_insert(pct);
                    last_percent = Some(pct);
                }
                if start.elapsed() >= Duration::from_secs(5) {
                    cpu.refresh_cpu_usage();
                    cpu_samples.push(f64::from(cpu.global_cpu_usage()));
                }
                if let Some(rate) = conn.as_ref().and_then(hardware::battery_rate_mw) {
                    rates.push(rate);
                }
                (self.progress)(&format!(
                    "Pin · {name}, {} / {seconds} giây. Giá trị là mức xả toàn hệ thống.",
                    start.elapsed().as_secs()
                ));
                let end = Instant::now() + Duration::from_secs(5);
                while Instant::now() < end && !self.cancel.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
            let duration = start.elapsed().as_secs();
            stable &= baseline.is_some() && baseline == hardware::power_and_display();
            let sufficient = stable && duration >= 900 && rates.len() >= 120;
            let rate =
                (!rates.is_empty()).then(|| rates.iter().sum::<u64>() as f64 / rates.len() as f64);
            records.push(json!({"client":name,"wall_seconds":duration,"samples_with_rate":rates.len(),
                "scope":"system_battery","mean_discharge_mw":rate,"start_percent":start_percent,
                "end_percent":last_percent,"system_average_cpu_percent":(!cpu_samples.is_empty()).then(||cpu_samples.iter().sum::<f64>()/cpu_samples.len() as f64),"reliability":if sufficient {"measurement_qualified"} else {"insufficient"}}));
            self.steps.push(if sufficient {
                step("battery", "pass", "system_discharge_observed")
            } else {
                step("battery", "skip", "insufficient_or_conditions_changed")
            });
            if let Some(ClientProcess::Owned(mut child, job)) = process {
                self.finish(&mut child, job, "battery_lite_exit");
            }
        }
        json!(records)
    }

    fn guided_usage(
        &mut self,
        app: &App,
        profile: &Path,
        markers: &Markers,
    ) -> Vec<serde_json::Value> {
        let start = Instant::now();
        let Ok((mut child, job)) = app.open(profile) else {
            self.steps.push(step(
                "usage_launch",
                "fail",
                "launch_or_job_assignment_failed",
            ));
            return Vec::new();
        };
        let launched = wait_window(&mut child, start, "usage_launch", self.cancel);
        let good = launched.status == "pass";
        self.steps.push(launched);
        if !good {
            drop(job);
            let _ = child.wait();
            return Vec::new();
        }
        self.observe_usage(ClientProcess::Owned(child, job), markers, "lite")
    }

    fn observe_usage(
        &mut self,
        mut process: ClientProcess,
        markers: &Markers,
        client: &'static str,
    ) -> Vec<serde_json::Value> {
        use serde_json::json;
        let mut events = Vec::new();
        'scenarios: for (key, action, timed_secs) in [
            (
                "qr_login",
                "Đăng nhập QR bằng tài khoản thử nghiệm nếu có.",
                None,
            ),
            (
                "logged_in_warmup",
                "Giữ cửa sổ mở sau khi đăng nhập để đồng bộ ban đầu.",
                Some(60),
            ),
            (
                "logged_in_steady",
                "Đã đăng nhập và đồng bộ xong. Không thao tác.",
                Some(180),
            ),
            (
                "direct_chat",
                "Nhắn tin cá nhân theo kịch bản thử nghiệm.",
                None,
            ),
            (
                "group_chat",
                "Nhắn tin nhóm theo kịch bản thử nghiệm.",
                None,
            ),
            (
                "scroll",
                "Cuộn lịch sử hội thoại của tài khoản thử nghiệm.",
                None,
            ),
            (
                "minimized_chat",
                "Thu nhỏ cửa sổ khi chat và chưa có cuộc gọi.",
                None,
            ),
            (
                "image_transfer",
                "Gửi và nhận một ảnh dùng cho kiểm thử.",
                None,
            ),
            (
                "file_transfer",
                "Gửi và nhận một tệp dùng cho kiểm thử.",
                None,
            ),
            (
                "post_media_idle",
                "Đóng khung xem ảnh/tệp, khôi phục cửa sổ và để yên.",
                Some(180),
            ),
            ("voice_call", "Thực hiện cuộc gọi thoại thử nghiệm.", None),
            ("video_call", "Thực hiện cuộc gọi video thử nghiệm.", None),
            (
                "minimized_active_call",
                "Thu nhỏ cửa sổ trong khi cuộc gọi đang diễn ra. Bỏ qua nếu đã gác máy.",
                None,
            ),
            (
                "end_call",
                "Khôi phục cửa sổ và kết thúc cuộc gọi thử nghiệm.",
                None,
            ),
            (
                "minimized_after_call",
                "Xác nhận đã gác máy, rồi thu nhỏ cửa sổ.",
                None,
            ),
            ("restore_in_use", "Khôi phục cửa sổ ứng dụng.", None),
            (
                "post_call_idle",
                "Đã gác máy. Để cửa sổ mở và không thao tác.",
                Some(180),
            ),
            (
                "tray_idle",
                "Đóng cửa sổ vào khay khi không có cuộc gọi.",
                Some(60),
            ),
            (
                "background_sync",
                "Chỉ đo nếu đang đồng bộ nền. Bỏ qua nếu không quan sát được.",
                None,
            ),
        ] {
            let mut attempt = 0_u32;
            loop {
                let instruction = format!("{action} Chọn Đánh dấu để bắt đầu, hoặc Bỏ qua bước.");
                if !self.await_start(markers, &instruction) {
                    self.steps
                        .push(step(key, "skip", "user_skipped_or_start_timed_out"));
                    if self.cancel.load(Ordering::Relaxed) || !process.alive() {
                        break 'scenarios;
                    }
                    break;
                }
                if !process.alive() {
                    break 'scenarios;
                }
                attempt = attempt.saturating_add(1);
                let row_start = self.rows.len();
                let start_utc = epoch_ms();
                let before_phase = Instant::now();
                let advance = markers.advance.load(Ordering::Relaxed);
                let skip = markers.skip.load(Ordering::Relaxed);
                let repeat = markers.repeat.load(Ordering::Relaxed);
                let deadline = before_phase + Duration::from_secs(timed_secs.unwrap_or(180));
                self.collector.reset_period();
                let mut next = before_phase;
                let mut last_second = None;
                while Instant::now() < deadline
                    && !self.cancel.load(Ordering::Relaxed)
                    && (timed_secs.is_some() || markers.advance.load(Ordering::Relaxed) == advance)
                    && markers.skip.load(Ordering::Relaxed) == skip
                    && markers.repeat.load(Ordering::Relaxed) == repeat
                    && process.alive()
                {
                    let seconds = before_phase.elapsed().as_secs();
                    if last_second != Some(seconds) {
                        let help = if let Some(total) = timed_secs {
                            format!("Đang đo {seconds}/{total} giây. Bỏ qua hoặc Đo lại nếu điều kiện thay đổi.")
                        } else {
                            format!(
                                "Đang đo {seconds} giây. Nhấn Đánh dấu khi xong, hoặc Đo lại bước."
                            )
                        };
                        (self.progress)(&format!("{action} {help}"));
                        last_second = Some(seconds);
                    }
                    if Instant::now() >= next {
                        let mut row = process.sample(&mut self.collector, key);
                        row.attempt = Some(attempt);
                        self.rows.push(row);
                        next = Instant::now() + Duration::from_secs(2);
                    }
                    std::thread::sleep(Duration::from_millis(80));
                }
                let repeated = markers.repeat.load(Ordering::Relaxed) != repeat;
                let marked =
                    timed_secs.is_none() && markers.advance.load(Ordering::Relaxed) != advance;
                let complete = !repeated
                    && markers.skip.load(Ordering::Relaxed) == skip
                    && !self.cancel.load(Ordering::Relaxed)
                    && process.alive()
                    && (marked || timed_secs.is_some() && Instant::now() >= deadline);
                let reason = if repeated {
                    "user_requested_repeat"
                } else if complete && marked {
                    "user_marked_complete"
                } else if complete {
                    "timed_observation_after_user_confirmation"
                } else {
                    "user_skipped_or_interrupted"
                };
                self.steps.push(step(
                    key,
                    if complete { "observed" } else { "skip" },
                    reason,
                ));
                let measured = &self.rows[row_start..];
                let cpu = measured
                    .iter()
                    .filter_map(|s| s.cpu_seconds_delta.map(|cpu| (cpu, s.interval_ms)))
                    .fold((0.0, 0u64), |(total, ms), (cpu, delta)| {
                        (total + cpu, ms + delta)
                    });
                events.push(json!({
                    "phase":key, "client":client, "attempt":attempt,
                    "start_unix_ms":start_utc, "end_unix_ms":epoch_ms(),
                    "duration_ms":before_phase.elapsed().as_millis() as u64,
                    "user_completed":complete, "functional_verified":false, "outcome":reason,
                    "peak_private_bytes":measured.iter().filter_map(|s|s.private_bytes).max(),
                    "cpu_percent_core":(cpu.1>0).then(|| cpu.0*100_000.0/cpu.1 as f64),
                    "sample_count":measured.len()
                }));
                if !repeated {
                    break;
                }
            }
        }
        if let ClientProcess::Owned(mut child, job) = process {
            self.finish(&mut child, job, "usage_exit");
        }
        events
    }
}

pub(crate) fn run(
    root: &Path,
    mode: &str,
    cancel: &AtomicBool,
    progress: &dyn Fn(&str),
    markers: Option<&Markers>,
    options: Options,
) -> std::io::Result<(PathBuf, bool)> {
    let path = report::create(root, &hardware::stamp())?;
    progress("Đang đọc cấu hình máy và đo I/O bằng tệp tạm.");
    let mut inventory = hardware::inventory(&path);
    inventory["test_options"] = serde_json::json!({
        "requested_duration_minutes": options.minutes,
        "express": mode == "express"
    });
    let mut run = Runs {
        collector: Collector::new(),
        steps: Vec::new(),
        rows: Vec::new(),
        cancel,
        progress,
        exit_failed: false,
        options,
    };
    progress("Đang kiểm tra SHA-256, PE x64 và runtime.");
    let verified = package::verify(root);
    let app = App::new(root);
    match verified {
        Ok(_) => {
            run.steps
                .push(step("package", "pass", "checksums_and_amd64_verified"));
            run.steps.push(version(&app));
        }
        Err(reason) => run.steps.push(step("package", "fail", reason)),
    }
    let ready = run.steps.iter().all(|entry| entry.status == "pass");
    if mode == "ci_full_data" && ready {
        run.full_fixture(root, &path, true)?;
    } else if matches!(mode, "media" | "ci_media") && ready && !cancel.load(Ordering::Relaxed) {
        let scratch = path.join(".media-fixture");
        std::fs::create_dir(&scratch)?;
        let result = crate::media::run(
            root,
            &scratch,
            cancel,
            progress,
            &mut run.collector,
            &mut run.rows,
            mode == "ci_media",
        );
        let step_result = match result["status"].as_str() {
            Some("pass") => step("media_software_fixture", "pass", "h264_roundtrip_completed"),
            Some("skip") => step("media_software_fixture", "skip", "install_app_local_ffmpeg"),
            _ => step(
                "media_software_fixture",
                "fail",
                "ffmpeg_or_software_fixture_failed",
            ),
        };
        run.steps.push(step_result);
        inventory["media_benchmark"] = result;
        if std::fs::remove_dir_all(&scratch).is_err() {
            run.steps.push(step(
                "media_cleanup",
                "fail",
                "fixture_remains_excluded_from_export",
            ));
        }
    } else if matches!(mode, "ci_preflight" | "ci_full_data")
        || mode == "hardware"
        || !ready
        || cancel.load(Ordering::Relaxed)
    {
        run.steps
            .push(step("gui", "skip", "preflight_only_or_not_ready"));
    } else if mode == "offline" && !hardware::offline_observed() {
        run.steps.push(step("gui", "skip", "offline_not_observed"));
    } else {
        let profile = path.join(".temporary-profile");
        std::fs::create_dir(&profile)?;
        if let Some(markers) =
            markers.filter(|_| matches!(mode, "real_usage" | "comparison" | "battery"))
        {
            match mode {
                "real_usage" => {
                    inventory["usage_markers"] =
                        serde_json::json!(run.guided_usage(&app, &profile, markers))
                }
                "comparison" => {
                    let (baseline, paired) = run.comparison(&app, &profile, markers);
                    inventory["official_comparison"] = baseline;
                    inventory["official_workload_comparison"] = paired;
                }
                _ => inventory["battery_test"] = run.battery(&app, &profile, markers),
            }
        } else {
            let express = mode == "express";
            let idle_secs = if mode == "full" {
                60
            } else {
                options.seconds(60)
            };
            run.launch(&app, &profile, false, express, idle_secs);
            if run
                .steps
                .iter()
                .any(|s| s.name == "first_launch" && s.status == "pass")
                && (mode != "offline" || hardware::offline_observed())
            {
                run.launch(&app, &profile, true, express, idle_secs);
            }
        }
        if run.exit_failed && matches!(mode, "real_usage" | "comparison") {
            run.steps.push(step(
                "profile_cleanup",
                "skip",
                "profile_preserved_after_failed_exit_excluded_from_export",
            ));
        } else if std::fs::remove_dir_all(&profile).is_err() {
            run.steps.push(step(
                "profile_cleanup",
                "fail",
                "temporary_profile_remains_excluded_from_export",
            ));
        }
    }
    if mode == "full" && ready && !cancel.load(Ordering::Relaxed) {
        run.full_fixture(root, &path, false)?;
    }
    let previous = latest_other(root, Some(&path));
    progress("Đang tạo dashboard offline và AI_HANDOFF.zip.");
    report::write(
        &path,
        mode,
        verified.ok().as_deref(),
        &inventory,
        &run.steps,
        &run.rows,
        previous.as_deref(),
    )?;
    Ok((
        path,
        ready
            && (mode != "ci_media" || inventory["media_benchmark"]["status"] == "pass")
            && (mode != "ci_full_data"
                || run
                    .steps
                    .iter()
                    .any(|s| s.name == "full_fixture" && s.status == "pass")),
    ))
}

pub(crate) fn latest_other(root: &Path, exclude: Option<&Path>) -> Option<PathBuf> {
    std::fs::read_dir(root.join("Reports"))
        .ok()?
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .map(|entry| entry.path())
        .filter(|p| {
            Some(p.as_path()) != exclude
                && p.join("REPORT.html").is_file()
                && p.join("AI_HANDOFF.zip").is_file()
        })
        .max()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn distinguishes_minimized_tray_and_restored_states() {
        assert_eq!(classify_window(true, true, false), WindowState::Minimized);
        assert_eq!(classify_window(true, true, true), WindowState::Tray);
        assert_eq!(classify_window(true, false, false), WindowState::Visible);
        assert_eq!(classify_window(false, false, false), WindowState::Hidden);
    }

    #[test]
    fn distinguishes_exit_status_and_deadline() {
        let mut failed = Command::new("cmd.exe")
            .args(["/d", "/c", "exit 42"])
            .spawn()
            .unwrap();
        assert_eq!(wait_exit(&mut failed, Duration::from_secs(5)), Some(42));
        let mut running = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "collector::tests::fixture_leaf", "--ignored"])
            .spawn()
            .unwrap();
        let job = Job::own(&mut running).unwrap();
        assert_eq!(wait_exit(&mut running, Duration::from_millis(30)), None);
        drop(job);
        running.wait().unwrap();
    }
}
