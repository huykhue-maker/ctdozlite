#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(any(windows, test))]
mod advisor;
#[cfg(windows)]
mod collector;
#[cfg(windows)]
mod hardware;
#[cfg(windows)]
mod media;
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
        let mode = match std::env::args_os().nth(1).as_deref() {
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
