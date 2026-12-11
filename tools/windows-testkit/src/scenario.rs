//! Application adapter and the Quick Test lifecycle.

use crate::{
    collector::{Collector, Job},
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

pub(crate) struct App {
    binary: PathBuf,
    lite: bool,
}

impl App {
    fn new(root: &Path) -> Self {
        Self {
            binary: root.join(package::APP),
            lite: true,
        }
    }
    fn official() -> Option<Self> {
        [
            ("LOCALAPPDATA", "Programs/Zalo/Zalo.exe"),
            ("ProgramFiles", "Zalo/Zalo.exe"),
            ("ProgramFiles(x86)", "Zalo/Zalo.exe"),
        ]
        .into_iter()
        .filter_map(|(env, name)| std::env::var_os(env).map(|base| PathBuf::from(base).join(name)))
        .find(|binary| binary.is_file())
        .map(|binary| Self {
            binary,
            lite: false,
        })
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
        if self.lite {
            command
                .args(["--gui", "--testkit-control", "--data-dir"])
                .arg(profile)
                .stdin(Stdio::piped());
        }
        let mut child = command.spawn()?;
        let job = Job::own(&mut child)?;
        Ok((child, job))
    }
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
            self.rows.push(self.collector.sample(job, name));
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

    fn launch(&mut self, app: &App, profile: &Path, warm: bool) {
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
            self.phase(&mut child, &job, "idle_warmup", 15);
            (self.progress)("Đo idle ổn định. Giữ cửa sổ mở và để ứng dụng chạy yên.");
            self.phase(&mut child, &job, "idle", 60);
            if window(child.id()).is_some() {
                self.steps.push(step("idle", "pass", "window_available"));
            }
            if let Some(hwnd) = window(child.id()).filter(|_| !self.cancel.load(Ordering::Relaxed))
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
            if let Some(hwnd) = window(child.id()).filter(|_| !self.cancel.load(Ordering::Relaxed))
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
            self.phase(&mut child, &job, "first_startup", 20);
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
        let Ok(mut child) = Command::new(exe)
            .current_dir(&scratch)
            .arg(&scratch)
            .arg(if verify_only { "0" } else { "1200" })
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
        let time_limit = Duration::from_secs(if verify_only { 90 } else { 1280 });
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
                self.rows.push(self.collector.sample(&job, phase));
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
        let Some(official) = App::official() else {
            self.steps
                .push(step("comparison", "skip", "official_executable_not_found"));
            return (json!([]), json!([]));
        };
        let mut records = Vec::new();
        let settings_before = hardware::power_and_display();
        for (app, key, startup, exit, name) in [
            (
                lite,
                "comparison_lite_idle",
                "comparison_lite_start",
                "comparison_lite_exit",
                "Lite",
            ),
            (
                &official,
                "comparison_official_idle",
                "comparison_official_start",
                "comparison_official_exit",
                "Zalo chính thức",
            ),
        ] {
            if !self.await_start(markers, &format!("Đóng cả hai ứng dụng. Xác nhận {name} sẽ mở ở trạng thái chưa đăng nhập, rồi nhấn Đánh dấu.")) {
                self.steps.push(step(startup,"skip","comparable_state_not_confirmed"));
                continue;
            }
            let began = Instant::now();
            let Ok((mut child, job)) = app.open(profile) else {
                self.steps
                    .push(step(startup, "fail", "launch_or_job_assignment_failed"));
                continue;
            };
            let launched = wait_window(&mut child, began, startup, self.cancel);
            let startup_ms = launched.milliseconds;
            self.steps.push(launched);
            if startup_ms.is_none() {
                drop(job);
                let _ = child.wait();
                continue;
            }
            (self.progress)(&format!(
                "Đo {name} trong 60 giây. Giữ nguyên nguồn điện và màn hình."
            ));
            let begin = self.rows.len();
            self.phase(&mut child, &job, key, 60);
            let samples = &self.rows[begin..];
            let peak = samples.iter().filter_map(|s| s.private_bytes).max();
            let mean_cpu = samples
                .iter()
                .filter_map(|s| s.cpu_seconds_delta.map(|cpu| (cpu, s.interval_ms)))
                .fold((0.0, 0u64), |(total, ms), (cpu, delta)| {
                    (total + cpu, ms + delta)
                });
            records.push(json!({"client":if app.lite {"lite"} else {"official"},"phase":"logged_out_idle",
                "startup_ms":startup_ms,"sample_count":samples.len(),"peak_private_bytes":peak,
                "executable_bytes":app.binary.metadata().ok().map(|m|m.len()),
                "cpu_percent_core":(mean_cpu.1>0).then(|| mean_cpu.0 * 100_000.0 / mean_cpu.1 as f64),
                "condition_matches":settings_before.is_some() && settings_before==hardware::power_and_display(),
                "completed":samples.len()>=24 && matches!(child.try_wait(),Ok(None))}));
            if !app.lite {
                (self.progress)("Thoát Zalo chính thức từ khay. Dùng Hủy lượt đo nếu cần.");
            }
            self.finish(&mut child, job, exit);
        }
        let mut paired = Vec::new();
        if self.await_start(markers, "So sánh tương tác là tùy chọn. Chỉ dùng tài khoản thử nghiệm và lặp cùng thao tác trên hai app. Chọn Đánh dấu để tiếp tục hoặc Bỏ qua.") {
            let environment = hardware::power_and_display();
            (self.progress)("Chuẩn bị lượt thao tác trên Lite.");
            let lite_events = self.guided_usage(lite, profile, markers);
            if self.await_start(markers, "Đóng Lite. Chuẩn bị lặp cùng thao tác bằng tài khoản thử nghiệm trên Zalo chính thức rồi chọn Đánh dấu.") {
                let official_events = self.guided_usage(&official, profile, markers);
                if environment.is_some() && environment == hardware::power_and_display() {
                    for left in lite_events.as_array().into_iter().flatten().filter(|event| event["user_completed"] == true) {
                        let right = official_events.as_array().into_iter().flatten().find(|event|
                            event["phase"] == left["phase"] && event["user_completed"] == true);
                        if let Some(right) = right {
                            let (Some(l),Some(r)) = (left["duration_ms"].as_u64(),right["duration_ms"].as_u64()) else {continue};
                            // Keep short or materially different workloads visible in the raw samples only.
                            if l.min(r) >= 4000 && l.abs_diff(r) <= l.max(r)/5 {
                                paired.push(json!({"phase":left["phase"],"lite":left,"official":right}));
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
        let official = App::official();
        let mut records = Vec::new();
        let baseline = hardware::power_and_display();
        for (app, name) in [
            (None, "baseline"),
            (Some(lite), "lite"),
            (official.as_ref(), "official"),
        ] {
            if name == "official" && app.is_none() {
                self.steps.push(step(
                    "battery_official",
                    "skip",
                    "official_executable_not_found",
                ));
                continue;
            }
            if !hardware::on_battery() {
                self.steps
                    .push(step("battery", "skip", "discharging_not_observed"));
                break;
            }
            if !self.await_start(markers, &format!("Pin · {name}. Đóng các ứng dụng Zalo đang mở và giữ nguyên màn hình. Chọn Đánh dấu để đo 15 phút hoặc Bỏ qua.")) {
                self.steps.push(step("battery","skip","user_skipped"));
                continue;
            }
            let mut process = None;
            if let Some(app) = app {
                match app.open(profile) {
                    Ok(owned) => process = Some(owned),
                    Err(_) => {
                        self.steps
                            .push(step("battery", "fail", "launch_or_job_assignment_failed"));
                        continue;
                    }
                }
            }
            let start = Instant::now();
            let conn = wmi::WMIConnection::with_namespace_path(r"ROOT\WMI").ok();
            let mut rates = Vec::new();
            let mut cpu = sysinfo::System::new();
            let mut cpu_samples = Vec::new();
            cpu.refresh_cpu_usage();
            let mut start_percent = None;
            let mut last_percent = None;
            let mut stable = true;
            while start.elapsed() < Duration::from_secs(900) && !self.cancel.load(Ordering::Relaxed)
            {
                if !hardware::on_battery()
                    || process
                        .as_mut()
                        .is_some_and(|p| !matches!(p.0.try_wait(), Ok(None)))
                {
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
                    "Pin · {name}, {} / 900 giây. Giá trị là mức xả toàn hệ thống.",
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
            if let Some((mut child, job)) = process {
                let exit = if name == "official" {
                    "comparison_official_exit"
                } else {
                    "battery_lite_exit"
                };
                self.finish(&mut child, job, exit);
            }
        }
        json!(records)
    }

    fn guided_usage(&mut self, app: &App, profile: &Path, markers: &Markers) -> serde_json::Value {
        use serde_json::json;
        let start = Instant::now();
        let Ok((mut child, job)) = app.open(profile) else {
            self.steps.push(step(
                "usage_launch",
                "fail",
                "launch_or_job_assignment_failed",
            ));
            return json!([]);
        };
        let launched = wait_window(&mut child, start, "usage_launch", self.cancel);
        let good = launched.status == "pass";
        self.steps.push(launched);
        if !good {
            drop(job);
            let _ = child.wait();
            return json!([]);
        }
        let mut events = Vec::new();
        let client = if app.lite { "lite" } else { "official" };
        for (key, action) in [
            ("qr_login", "Đăng nhập QR bằng tài khoản thử nghiệm nếu có."),
            ("direct_chat", "Nhắn tin cá nhân theo kịch bản thử nghiệm."),
            ("group_chat", "Nhắn tin nhóm theo kịch bản thử nghiệm."),
            ("scroll", "Cuộn lịch sử hội thoại của tài khoản thử nghiệm."),
            ("image_transfer", "Gửi và nhận một ảnh dùng cho kiểm thử."),
            ("file_transfer", "Gửi và nhận một tệp dùng cho kiểm thử."),
            ("voice_call", "Thực hiện cuộc gọi thoại thử nghiệm."),
            ("video_call", "Thực hiện cuộc gọi video thử nghiệm."),
            ("minimize_in_use", "Thu nhỏ ứng dụng trong khi đang dùng."),
            ("restore_in_use", "Khôi phục cửa sổ ứng dụng."),
            (
                "end_call",
                "Kết thúc cuộc gọi thử nghiệm nếu đang có cuộc gọi.",
            ),
        ] {
            let (advance, skip) = (
                markers.advance.load(Ordering::Relaxed),
                markers.skip.load(Ordering::Relaxed),
            );
            (self.progress)(&format!(
                "{action} Chọn Đánh dấu để bắt đầu đo hoặc Bỏ qua."
            ));
            let deadline = Instant::now() + Duration::from_secs(120);
            while Instant::now() < deadline
                && !self.cancel.load(Ordering::Relaxed)
                && markers.advance.load(Ordering::Relaxed) == advance
                && markers.skip.load(Ordering::Relaxed) == skip
                && matches!(child.try_wait(), Ok(None))
            {
                std::thread::sleep(Duration::from_millis(100));
            }
            if self.cancel.load(Ordering::Relaxed) || !matches!(child.try_wait(), Ok(None)) {
                break;
            }
            if markers.advance.load(Ordering::Relaxed) == advance
                || markers.skip.load(Ordering::Relaxed) != skip
            {
                self.steps
                    .push(step(key, "skip", "user_skipped_or_start_timed_out"));
                continue;
            }
            let start_utc = epoch_ms();
            let before_phase = Instant::now();
            let row_start = self.rows.len();
            let advance = markers.advance.load(Ordering::Relaxed);
            let deadline = Instant::now() + Duration::from_secs(180);
            (self.progress)(&format!(
                "{action} Đang đo. Chọn Đánh dấu lần nữa khi xong."
            ));
            let mut next = Instant::now();
            while Instant::now() < deadline
                && !self.cancel.load(Ordering::Relaxed)
                && markers.advance.load(Ordering::Relaxed) == advance
                && markers.skip.load(Ordering::Relaxed) == skip
                && matches!(child.try_wait(), Ok(None))
            {
                if Instant::now() >= next {
                    let mut row = self.collector.sample(&job, key);
                    row.client = client;
                    self.rows.push(row);
                    next += Duration::from_secs(2);
                    if next <= Instant::now() {
                        next = Instant::now() + Duration::from_secs(2);
                    }
                }
                std::thread::sleep(Duration::from_millis(80));
            }
            let end_utc = epoch_ms();
            let completed = markers.advance.load(Ordering::Relaxed) != advance
                && markers.skip.load(Ordering::Relaxed) == skip
                && !self.cancel.load(Ordering::Relaxed)
                && matches!(child.try_wait(), Ok(None));
            self.steps.push(if completed {
                step(key, "pass", "user_marked_complete")
            } else {
                step(key, "skip", "user_skipped_or_interrupted")
            });
            let measured = &self.rows[row_start..];
            let cpu = measured
                .iter()
                .filter_map(|s| s.cpu_seconds_delta.map(|cpu| (cpu, s.interval_ms)))
                .fold((0.0, 0u64), |(total, ms), (cpu, delta)| {
                    (total + cpu, ms + delta)
                });
            events.push(
                json!({"phase":key,"client":client,"start_unix_ms":start_utc,"end_unix_ms":end_utc,
                "duration_ms":before_phase.elapsed().as_millis() as u64,"user_completed":completed,
                "peak_private_bytes":measured.iter().filter_map(|s|s.private_bytes).max(),
                "cpu_percent_core":(cpu.1>0).then(|| cpu.0*100_000.0/cpu.1 as f64),
                "sample_count":measured.len()}),
            );
        }
        self.finish(
            &mut child,
            job,
            if app.lite {
                "usage_exit"
            } else {
                "comparison_official_exit"
            },
        );
        json!(events)
    }
}

pub(crate) fn run(
    root: &Path,
    mode: &str,
    cancel: &AtomicBool,
    progress: &dyn Fn(&str),
    markers: Option<&Markers>,
) -> std::io::Result<(PathBuf, bool)> {
    let path = report::create(root, &hardware::stamp())?;
    progress("Đang đọc cấu hình máy và đo I/O bằng tệp tạm.");
    let mut inventory = hardware::inventory(&path);
    let mut run = Runs {
        collector: Collector::new(),
        steps: Vec::new(),
        rows: Vec::new(),
        cancel,
        progress,
        exit_failed: false,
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
                    inventory["usage_markers"] = run.guided_usage(&app, &profile, markers)
                }
                "comparison" => {
                    let (baseline, paired) = run.comparison(&app, &profile, markers);
                    inventory["official_comparison"] = baseline;
                    inventory["official_workload_comparison"] = paired;
                }
                _ => inventory["battery_test"] = run.battery(&app, &profile, markers),
            }
        } else {
            run.launch(&app, &profile, false);
            if run
                .steps
                .iter()
                .any(|s| s.name == "first_launch" && s.status == "pass")
                && (mode != "offline" || hardware::offline_observed())
            {
                run.launch(&app, &profile, true);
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
