//! Inspect windows by PID and validate transitions with bounded Win32 probes.

use crate::{report::Step, scenario::step};
use std::process::Child;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{HWND, LPARAM};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub(crate) fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain([0]).collect()
}

pub(crate) fn window(pid: u32) -> Option<HWND> {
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
pub(crate) enum WindowState {
    Gone,
    Hidden,
    Minimized,
    Tray,
    Visible,
}

pub(crate) fn classify_window(visible: bool, minimized: bool, tool_window: bool) -> WindowState {
    match (visible, minimized, tool_window) {
        (_, true, true) => WindowState::Tray,
        (false, _, _) => WindowState::Hidden,
        (true, true, false) => WindowState::Minimized,
        (true, false, false) => WindowState::Visible,
        (true, false, true) => WindowState::Hidden,
    }
}

pub(crate) fn window_state(hwnd: HWND, pid: u32) -> WindowState {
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

pub(crate) fn readiness(child: &Child, started: Instant, warm: bool, cancel: &AtomicBool) -> Step {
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

#[derive(Clone, Copy)]
pub(crate) enum Command {
    Minimize,
    RestoreWindow,
    Park,
    RestoreTray,
}

impl Command {
    pub(crate) fn run(self, child: &mut Child, hwnd: HWND, cancel: &AtomicBool) -> bool {
        use std::io::Write;
        let pid = child.id();
        let (wanted, attempts) = match self {
            Self::Minimize => (WindowState::Minimized, 2),
            Self::RestoreWindow | Self::RestoreTray => (WindowState::Visible, 2),
            Self::Park => (WindowState::Tray, 1),
        };
        for _ in 0..attempts {
            let state = window_state(hwnd, pid);
            if state == wanted {
                return true;
            }
            if state == WindowState::Gone
                || cancel.load(Ordering::Relaxed)
                || !matches!(child.try_wait(), Ok(None))
            {
                return false;
            }
            // SAFETY: The live root and HWND ownership were checked for this attempt.
            let sent = match self {
                Self::Minimize => unsafe { ShowWindowAsync(hwnd, SW_MINIMIZE) != 0 },
                Self::RestoreWindow => unsafe { ShowWindowAsync(hwnd, SW_RESTORE) != 0 },
                Self::Park => unsafe { PostMessageW(hwnd, WM_CLOSE, 0, 0) != 0 },
                Self::RestoreTray => child
                    .stdin
                    .as_mut()
                    .is_some_and(|input| input.write_all(b"R").is_ok()),
            };
            if !sent {
                continue;
            }
            let deadline = Instant::now() + Duration::from_secs(3);
            while Instant::now() < deadline
                && !cancel.load(Ordering::Relaxed)
                && matches!(child.try_wait(), Ok(None))
            {
                if window_state(hwnd, pid) == wanted {
                    return true;
                }
                std::thread::sleep(Duration::from_millis(75));
            }
        }
        false
    }
}
