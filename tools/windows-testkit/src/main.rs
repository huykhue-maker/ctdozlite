#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod collector;
#[cfg(windows)]
mod hardware;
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
        if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--ci-preflight")) {
            let (_, passed) = scenario::run(
                root,
                "ci_preflight",
                &std::sync::atomic::AtomicBool::new(false),
                &|_| {},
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
