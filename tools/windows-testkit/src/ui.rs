//! Native desktop entry point. The window thread owns controls and the worker owns the test.

use crate::{scenario, scenario::wide};
use std::cell::RefCell;
use std::io;
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc, Arc,
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    Graphics::Gdi::{GetStockObject, COLOR_WINDOW, DEFAULT_GUI_FONT},
    System::LibraryLoader::GetModuleHandleW,
    UI::{Shell::ShellExecuteW, WindowsAndMessaging::*},
};

const QUICK: usize = 1;
const OFFLINE: usize = 2;
const HARDWARE: usize = 3;
const OPEN: usize = 4;
const CANCEL: usize = 5;
const MEDIA: usize = 6;
const USAGE: usize = 7;
const ADVANCE: usize = 8;
const SKIP: usize = 9;
const COMPARE: usize = 10;
const BATTERY: usize = 11;
const FULL: usize = 12;
const TIMER: usize = 1;

enum Event {
    Progress(String),
    Finished(Result<PathBuf, ()>),
}
struct State {
    root: PathBuf,
    status: HWND,
    receiver: Option<mpsc::Receiver<Event>>,
    cancelled: Arc<AtomicBool>,
    latest: Option<PathBuf>,
    markers: Option<Arc<scenario::Markers>>,
}
thread_local! { static STATE: RefCell<Option<State>> = const { RefCell::new(None) }; }

fn set_status(state: &State, message: &str) {
    // SAFETY: The control was created on this window thread and the string lives through the call.
    unsafe { SetWindowTextW(state.status, wide(message).as_ptr()) };
}

fn start(state: &mut State, mode: &'static str) {
    let root = state.root.clone();
    let (tx, rx) = mpsc::channel();
    state.receiver = Some(rx);
    state.cancelled = Arc::new(AtomicBool::new(false));
    let cancel = Arc::clone(&state.cancelled);
    state.markers = matches!(mode, "real_usage" | "comparison" | "battery")
        .then(|| Arc::new(scenario::Markers::default()));
    let markers = state.markers.clone();
    std::thread::spawn(move || {
        let reporter = |msg: &str| {
            let _ = tx.send(Event::Progress(msg.to_owned()));
        };
        let result = scenario::run(&root, mode, &cancel, &reporter, markers.as_deref())
            .map(|r| r.0)
            .map_err(|_| ());
        let _ = tx.send(Event::Finished(result));
    });
    set_status(state, "Đang chuẩn bị lượt kiểm tra…");
}

unsafe extern "system" fn event(hwnd: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match message {
        WM_COMMAND => {
            let action = wp & 0xffff;
            if action == OFFLINE && STATE.with_borrow(|state| state.as_ref().is_some_and(|s| s.receiver.is_none())) {
                // Do not hold a RefCell borrow across this modal message loop.
                if unsafe { MessageBoxW(hwnd, wide("Chế độ này chỉ chạy GUI sau khi bạn ngắt mạng. Bạn đã ngắt mạng chưa?").as_ptr(),
                    wide("Xác nhận Offline Test").as_ptr(), MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION) } != IDYES {
                    return 0;
                }
            }
            STATE.with_borrow_mut(|state| {
            let Some(state) = state.as_mut() else { return 0 };
            match wp & 0xffff {
                CANCEL if state.receiver.is_some() => {
                    state.cancelled.store(true, Ordering::Relaxed);
                    set_status(state, "Đang hủy và ghi dữ liệu đã đo…");
                }
                OPEN => {
                    if let Some(path) = state.latest.as_ref().cloned().or_else(|| scenario::latest_other(&state.root, None)) {
                        use std::os::windows::ffi::OsStrExt;
                        let file: Vec<u16> = path.join("REPORT.html").as_os_str().encode_wide().chain([0]).collect();
                        // SAFETY: Shell opens a known local report in the user's default viewer.
                        unsafe { ShellExecuteW(hwnd, wide("open").as_ptr(), file.as_ptr(), null(), null(), SW_SHOWNORMAL) };
                    } else { set_status(state, "Chưa có báo cáo hoàn chỉnh."); }
                }
                ADVANCE | SKIP => {
                    if let Some(markers) = &state.markers {
                        let marker = if action == ADVANCE { &markers.advance } else { &markers.skip };
                        marker.fetch_add(1, Ordering::Relaxed);
                    }
                }
                QUICK | OFFLINE | HARDWARE | MEDIA | USAGE | COMPARE | BATTERY | FULL if state.receiver.is_none() => {
                    let mode = match wp & 0xffff {
                        OFFLINE => "offline",
                        HARDWARE => "hardware",
                        MEDIA => "media",
                        USAGE => "real_usage",
                        COMPARE => "comparison",
                        BATTERY => "battery",
                        FULL => "full",
                        _ => "quick_online",
                    };
                    start(state, mode);
                }
                _ => {}
            }
            0
            })
        },
        WM_TIMER => STATE.with_borrow_mut(|state| {
            let Some(state) = state.as_mut() else { return 0 };
            let mut finished = false;
            if let Some(receiver) = &state.receiver {
                loop {
                    match receiver.try_recv() {
                        Ok(Event::Progress(msg)) => set_status(state, &msg),
                        Ok(Event::Finished(result)) => {
                            finished = true;
                            match result {
                                Ok(path) => {
                                    state.latest = Some(path);
                                    set_status(state, "Đã lưu báo cáo và AI_HANDOFF.zip trong Reports. Chọn Mở báo cáo.");
                                }
                                Err(()) => set_status(state, "Không thể hoàn tất báo cáo. Kiểm tra quyền ghi thư mục giải nén."),
                            }
                            break;
                        }
                        Err(mpsc::TryRecvError::Disconnected) => {
                            finished = true;
                            set_status(state, "Lượt đo đã dừng bất ngờ.");
                            break;
                        }
                        Err(mpsc::TryRecvError::Empty) => break,
                    }
                }
            }
            if finished { state.receiver = None; state.markers = None; }
            0
        }),
        WM_CLOSE => {
            let running = STATE.with_borrow(|state| state.as_ref().is_some_and(|s|s.receiver.is_some()));
            if running {
                STATE.with_borrow(|state| {
                    if let Some(state) = state {
                        state.cancelled.store(true, Ordering::Relaxed);
                        set_status(state, "Đang hủy và ghi báo cáo. Đóng cửa sổ sau khi hoàn tất.");
                    }
                });
            } else { unsafe { DestroyWindow(hwnd) }; }
            0
        }
        WM_DESTROY => { unsafe { PostQuitMessage(0) }; 0 }
        _ => unsafe { DefWindowProcW(hwnd, message, wp, lp) },
    }
}

fn button(hwnd: HWND, label: &str, id: usize, x: i32, y: i32) -> HWND {
    // SAFETY: Class, title, parent and integer control ID are valid for a child button.
    unsafe {
        CreateWindowExW(
            0,
            wide("BUTTON").as_ptr(),
            wide(label).as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP,
            x,
            y,
            170,
            34,
            hwnd,
            id as _,
            null_mut(),
            null(),
        )
    }
}

pub(crate) fn show(root: PathBuf) -> io::Result<()> {
    // SAFETY: Win32 GUI creation and message dispatch happen on this thread.
    unsafe {
        let module = GetModuleHandleW(null());
        let class = wide("ZaloLiteTestKitWindow");
        let spec = WNDCLASSW {
            lpfnWndProc: Some(event),
            hInstance: module,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: (COLOR_WINDOW + 1) as _,
            lpszClassName: class.as_ptr(),
            ..WNDCLASSW::default()
        };
        if RegisterClassW(&spec) == 0 {
            return Err(io::Error::last_os_error());
        }
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            wide("Zalo Lite TestKit").as_ptr(),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            600,
            420,
            null_mut(),
            null_mut(),
            module,
            null(),
        );
        if hwnd.is_null() {
            return Err(io::Error::last_os_error());
        }
        let status = CreateWindowExW(0, wide("STATIC").as_ptr(), wide("Chọn Quick Test để kiểm tra Zalo Lite online bằng hồ sơ tạm. Không đăng nhập trong lượt Quick.").as_ptr(),
            WS_CHILD | WS_VISIBLE, 20, 205, 550, 68, hwnd, null_mut(), module, null());
        let note = CreateWindowExW(
            0,
            wide("STATIC").as_ptr(),
            wide("Báo cáo lưu cục bộ. Full chạy Quick rồi thêm khoảng 20 phút harness offline.")
                .as_ptr(),
            WS_CHILD | WS_VISIBLE,
            20,
            242,
            550,
            65,
            hwnd,
            null_mut(),
            module,
            null(),
        );
        let buttons = [
            button(hwnd, "Quick Test online", QUICK, 20, 20),
            button(hwnd, "Offline Test", OFFLINE, 205, 20),
            button(hwnd, "Cấu hình máy", HARDWARE, 390, 20),
            button(hwnd, "Mở báo cáo", OPEN, 20, 65),
            button(hwnd, "Hủy lượt đo", CANCEL, 205, 65),
            button(hwnd, "Media H.264", MEDIA, 390, 65),
            button(hwnd, "Real Usage", USAGE, 20, 110),
            button(hwnd, "Đánh dấu", ADVANCE, 205, 110),
            button(hwnd, "Bỏ qua bước", SKIP, 390, 110),
            button(hwnd, "So sánh Zalo", COMPARE, 20, 155),
            button(hwnd, "Đo pin", BATTERY, 205, 155),
            button(hwnd, "Full synthetic", FULL, 390, 155),
        ];
        if status.is_null() || note.is_null() || buttons.iter().any(|handle| handle.is_null()) {
            return Err(io::Error::last_os_error());
        }
        let font = GetStockObject(DEFAULT_GUI_FONT);
        for handle in buttons.into_iter().chain([status, note]) {
            SendMessageW(handle, WM_SETFONT, font as WPARAM, 1);
        }
        STATE.replace(Some(State {
            root,
            status,
            receiver: None,
            cancelled: Arc::new(AtomicBool::new(false)),
            latest: None,
            markers: None,
        }));
        let _ = SetTimer(hwnd, TIMER, 180, None);
        ShowWindow(hwnd, SW_SHOW);
        let mut msg = MSG::default();
        loop {
            match GetMessageW(&mut msg, null_mut(), 0, 0) {
                -1 => return Err(io::Error::last_os_error()),
                0 => return Ok(()),
                _ => {
                    if IsDialogMessageW(hwnd, &msg) == 0 {
                        TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                }
            }
        }
    }
}
