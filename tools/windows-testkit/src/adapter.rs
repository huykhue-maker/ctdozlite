//! Launch and own the portable Lite process.

use crate::{collector::Job, package};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

pub(crate) struct App {
    binary: PathBuf,
}

impl App {
    pub(crate) fn new(root: &Path) -> Self {
        Self {
            binary: root.join(package::APP),
        }
    }
    pub(crate) fn executable_bytes(&self) -> Option<u64> {
        self.binary.metadata().ok().map(|file| file.len())
    }

    pub(crate) fn command(&self) -> Command {
        let mut command = Command::new(&self.binary);
        command
            .current_dir(self.binary.parent().unwrap())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        command
    }
    pub(crate) fn open(&self, profile: &Path) -> std::io::Result<(Child, Job)> {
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
