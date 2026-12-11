//! Application adapter and the Quick Test lifecycle.

use crate::{
    collector::{Collector, Job},
    hardware, package,
    report::{self, Sample, Step},
};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{HWND, LPARAM};
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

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
        let mut child = self
            .command()
            .creation_flags(CREATE_NO_WINDOW)
            .arg("--gui")
            .arg("--data-dir")
            .arg(profile)
            .spawn()?;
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
        (self.progress)("Thoát Zalo Lite bằng Ctrl+Q hoặc menu Thoát ở khay hệ thống.");
        let end = Instant::now() + Duration::from_secs(25);
        let mut code = None;
        while Instant::now() < end && !self.cancel.load(Ordering::Relaxed) {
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
        let settle = Instant::now() + Duration::from_secs(2);
        while job.active().is_some_and(|count| count > 0)
            && Instant::now() < settle
            && code.is_some()
        {
            std::thread::sleep(Duration::from_millis(100));
        }
        self.steps.push(match job.active() {
            Some(0) => step("owned_process_cleanup", "pass", "job_empty"),
            Some(_) => step(
                "owned_process_cleanup",
                "fail",
                "job_members_remaining_before_cleanup",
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
        if warm {
            (self.progress)("Đo idle 60 giây. Giữ cửa sổ mở và để ứng dụng chạy yên.");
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
                while window(child.id()).is_some()
                    && start.elapsed() < Duration::from_secs(4)
                    && !self.cancel.load(Ordering::Relaxed)
                {
                    std::thread::sleep(Duration::from_millis(100));
                }
                let hidden = window(child.id()).is_none() && matches!(child.try_wait(), Ok(None));
                self.steps.push(if hidden {
                    step("tray", "pass", "window_hidden_process_alive")
                } else {
                    step("tray", "skip", "tray_transition_not_observed")
                });
                if hidden {
                    self.phase(&mut child, &job, "tray", 35);
                }
                (self.progress)(
                    "Nhấp biểu tượng Zalo Lite trong khay hệ thống để khôi phục cửa sổ.",
                );
                let start = Instant::now();
                while window(child.id()).is_none()
                    && start.elapsed() < Duration::from_secs(25)
                    && !self.cancel.load(Ordering::Relaxed)
                    && matches!(child.try_wait(), Ok(None))
                {
                    std::thread::sleep(Duration::from_millis(100));
                }
                let restored =
                    window(child.id()).is_some_and(|hwnd| unsafe { IsIconic(hwnd) } == 0);
                self.steps.push(if restored {
                    step("restore", "pass", "window_visible")
                } else {
                    step("restore", "skip", "restore_not_observed")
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

pub(crate) fn run(
    root: &Path,
    mode: &str,
    cancel: &AtomicBool,
    progress: &dyn Fn(&str),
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
    if matches!(mode, "media" | "ci_media") && ready && !cancel.load(Ordering::Relaxed) {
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
    } else if mode == "ci_preflight"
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
        run.launch(&app, &profile, false);
        if run
            .steps
            .iter()
            .any(|s| s.name == "first_launch" && s.status == "pass")
            && (mode != "offline" || hardware::offline_observed())
        {
            run.launch(&app, &profile, true);
        }
        if std::fs::remove_dir_all(&profile).is_err() {
            run.steps.push(step(
                "profile_cleanup",
                "fail",
                "temporary_profile_remains_excluded_from_export",
            ));
        }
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
        ready && (mode != "ci_media" || inventory["media_benchmark"]["status"] == "pass"),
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
