#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod adapter;
#[cfg(windows)]
mod advanced;
#[cfg(any(windows, test))]
mod advisor;
#[cfg(windows)]
mod automation;
#[cfg(windows)]
mod collector;
#[cfg(windows)]
mod hardware;
#[cfg(windows)]
mod media;
#[cfg(windows)]
mod orchestrator;
#[cfg(any(windows, test))]
mod package;
#[cfg(any(windows, test))]
mod report;
#[cfg(windows)]
mod scenario;
#[cfg(windows)]
mod ui;

#[cfg(windows)]
fn main() {
    let result = (|| -> std::io::Result<i32> {
        let exe = std::env::current_exe()?;
        let root = exe
            .parent()
            .and_then(std::path::Path::parent)
            .ok_or_else(|| std::io::Error::other("package directory missing"))?;
        if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--advanced")) {
            advanced::show(root.to_path_buf())?;
            return Ok(0);
        }
        if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--probe-hardware")) {
            let path = std::env::args_os()
                .nth(2)
                .map(std::path::PathBuf::from)
                .filter(|path| {
                    path.parent() == Some(root.join("Reports").as_path()) && path.is_dir()
                })
                .ok_or_else(|| std::io::Error::other("invalid probe directory"))?;
            let inventory = hardware::inventory(&path);
            serde_json::to_writer(
                std::fs::File::create_new(path.join(".hardware-probe.json"))?,
                &inventory,
            )
            .map_err(std::io::Error::other)?;
            return Ok(0);
        }
        let mode = match std::env::args_os().nth(1).as_deref() {
            Some(flag)
                if flag == "--ci-automatic"
                    || flag == "--ci-automatic-cancelled"
                    || flag == "--ci-automatic-cancel-after-package" =>
            {
                use std::sync::atomic::{AtomicBool, Ordering};
                let cancel_after_package = flag == "--ci-automatic-cancel-after-package";
                let cancel = AtomicBool::new(flag == "--ci-automatic-cancelled");
                let (_, passed) = scenario::automatic(
                    root,
                    orchestrator::Preset::Deep,
                    &cancel,
                    &|event| {
                        if cancel_after_package
                            && matches!(
                                event,
                                orchestrator::Event::Completed(orchestrator::Stage::Package, _)
                            )
                        {
                            cancel.store(true, Ordering::Relaxed);
                        }
                    },
                    true,
                )?;
                return Ok(if passed == (flag == "--ci-automatic") {
                    0
                } else {
                    1
                });
            }
            Some(flag) if flag == "--ci-preflight" => Some("ci_preflight"),
            Some(flag) if flag == "--ci-media" => Some("ci_media"),
            Some(flag) if flag == "--ci-full-data" => Some("ci_full_data"),
            _ => None,
        };
        if let Some(mode) = mode {
            let (_, passed) = scenario::run(
                root,
                mode,
                &std::sync::atomic::AtomicBool::new(false),
                &|_| {},
                None,
                scenario::Options::default(),
            )?;
            return Ok(if passed { 0 } else { 1 });
        }
        ui::show(root.to_path_buf())?;
        Ok(0)
    })();
    std::process::exit(result.unwrap_or(1));
}

#[cfg(not(windows))]
fn main() {
    eprintln!("TestKit runs on Windows x64.");
}
