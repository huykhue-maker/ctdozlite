//! Native desktop entry point. The window thread owns controls and the worker owns the test.

use crate::{automation::wide, report, scenario};
use std::cell::RefCell;
use std::io;
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc, Arc,
};
use std::time::Instant;
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    Graphics::Gdi::{GetStockObject, COLOR_WINDOW, DEFAULT_GUI_FONT},
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Controls::{InitCommonControlsEx, ICC_PROGRESS_CLASS, INITCOMMONCONTROLSEX, PBM_SETPOS},
        Shell::ShellExecuteW,
        WindowsAndMessaging::*,
    },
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
const EXPRESS: usize = 13;
const BATCH: usize = 14;
const REPEAT: usize = 15;
const SEQUENCE: usize = 16;
const FIND_ZALO: usize = 17;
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
    duration: HWND,
    official: HWND,
    official_pids: Vec<u32>,
    reports: HWND,
    report_names: Vec<String>,
    clock: HWND,
    bar: HWND,
    started: Option<Instant>,
    estimate: Option<u64>,
}
thread_local! { static STATE: RefCell<Option<State>> = const { RefCell::new(None) }; }

fn set_status(state: &State, message: &str) {
    // SAFETY: The control was created on this window thread and the string lives through the call.
    unsafe { SetWindowTextW(state.status, wide(message).as_ptr()) };
}

fn refresh_reports(state: &mut State) {
    state.report_names = report::completed_names(&state.root);
    // SAFETY: The list control belongs to this thread and copies each string.
    unsafe {
        SendMessageW(state.reports, LB_RESETCONTENT, 0, 0);
        for name in &state.report_names {
            SendMessageW(
                state.reports,
                LB_ADDSTRING,
                0,
                wide(name).as_ptr() as LPARAM,
            );
        }
        SendMessageW(state.reports, LB_SETSEL, 1, -1);
    }
}

fn refresh_official(state: &mut State) {
    state.official_pids = scenario::official_windows();
    // SAFETY: The combo box belongs to this thread and copies each string.
    unsafe {
        SendMessageW(state.official, CB_RESETCONTENT, 0, 0);
        SendMessageW(
            state.official,
            CB_ADDSTRING,
            0,
            wide("Tự nhận diện một cửa sổ Zalo.exe").as_ptr() as LPARAM,
        );
        for pid in &state.official_pids {
            let label = wide(&format!("Cửa sổ Zalo.exe · PID {pid}"));
            SendMessageW(state.official, CB_ADDSTRING, 0, label.as_ptr() as LPARAM);
        }
        SendMessageW(state.official, CB_SETCURSEL, 0, 0);
    }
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
    // SAFETY: These two native controls belong to this event loop.
    let selection = |hwnd| {
        usize::try_from(unsafe { SendMessageW(hwnd, CB_GETCURSEL, 0, 0) })
            .ok()
            .and_then(|position| position.checked_sub(1))
    };
    let options = scenario::Options {
        minutes: selection(state.duration)
            .and_then(|i| scenario::DURATIONS_MINUTES.get(i).copied()),
        official_pid: selection(state.official).and_then(|i| state.official_pids.get(i).copied()),
    };
    state.started = Some(Instant::now());
    state.estimate = options.estimated_seconds(mode);
    // SAFETY: The progress control lives on this thread.
    unsafe { SendMessageW(state.bar, PBM_SETPOS, 0, 0) };
    std::thread::spawn(move || {
        let modes: &[&'static str] = if mode == "sequence" {
            &["express", "hardware", "media"]
        } else {
            std::slice::from_ref(&mode)
        };
        let result = (|| {
            let mut latest = None;
            for (index, current) in modes.iter().enumerate() {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                let reporter = |msg: &str| {
                    let label = if modes.len() > 1 {
                        format!("{}/{} · {msg}", index + 1, modes.len())
                    } else {
                        msg.to_owned()
                    };
                    let _ = tx.send(Event::Progress(label));
                };
                let (path, _) = scenario::run(
                    &root,
                    current,
                    &cancel,
                    &reporter,
                    markers.as_deref(),
                    options,
                )
                .map_err(|_| ())?;
                latest = Some(path);
            }
            latest.ok_or(())
        })();
        let _ = tx.send(Event::Finished(result));
    });
    set_status(state, "Đang chuẩn bị lượt kiểm tra…");
}

fn export_selected(state: &mut State) {
    let names: Vec<_> = state
        .report_names
        .iter()
        .enumerate()
        .filter(|(index, _)| {
            // SAFETY: Reads selection without mutating report content.
            unsafe { SendMessageW(state.reports, LB_GETSEL, *index, 0) > 0 }
        })
        .map(|(_, name)| name.clone())
        .collect();
    let message = if report::export_batch(&state.root, &names).is_ok() {
        "Đã lưu Reports/AI_HANDOFF_ALL.zip. Bạn có thể gửi tệp này cho Codex."
    } else {
        "Không thể gộp. Hãy chọn ít nhất một báo cáo hoàn chỉnh và kiểm tra quyền ghi."
    };
    set_status(state, message);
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
                BATCH if state.receiver.is_none() => export_selected(state),
                FIND_ZALO if state.receiver.is_none() => refresh_official(state),
                ADVANCE | SKIP | REPEAT => {
                    if let Some(markers) = &state.markers {
                        let marker = match action {
                            ADVANCE => &markers.advance,
                            REPEAT => &markers.repeat,
                            _ => &markers.skip,
                        };
                        marker.fetch_add(1, Ordering::Relaxed);
                    }
                }
                QUICK | OFFLINE | HARDWARE | MEDIA | USAGE | COMPARE | BATTERY | FULL | EXPRESS | SEQUENCE if state.receiver.is_none() => {
                    let mode = match wp & 0xffff {
                        OFFLINE => "offline",
                        HARDWARE => "hardware",
                        MEDIA => "media",
                        USAGE => "real_usage",
                        COMPARE => "comparison",
                        BATTERY => "battery",
                        FULL => "full",
                        EXPRESS => "express",
                        SEQUENCE => "sequence",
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
            if let Some(started) = state.started {
                let elapsed = started.elapsed().as_secs();
                let label = state.estimate.map_or_else(
                    || format!("Đã chạy {elapsed} giây · Thời gian còn lại tùy kịch bản"),
                    |total| format!("Đã chạy {elapsed} giây · Còn khoảng {} giây", total.saturating_sub(elapsed)),
                );
                let position = state.estimate.map_or(0, |total| (elapsed * 100 / total).min(95));
                // SAFETY: Both controls and the string are valid for these synchronous calls.
                unsafe {
                    SetWindowTextW(state.clock, wide(&label).as_ptr());
                    SendMessageW(state.bar, PBM_SETPOS, position as usize, 0);
                }
            }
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
            if finished {
                state.receiver = None;
                state.markers = None;
                state.started = None;
                refresh_reports(state);
                unsafe { SendMessageW(state.bar, PBM_SETPOS, 100, 0) };
            }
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
            680,
            null_mut(),
            null_mut(),
            module,
            null(),
        );
        if hwnd.is_null() {
            return Err(io::Error::last_os_error());
        }
        let control = |class: &str, text: &str, style, x, y, width, height| {
            CreateWindowExW(
                0,
                wide(class).as_ptr(),
                wide(text).as_ptr(),
                WS_CHILD | WS_VISIBLE | style,
                x,
                y,
                width,
                height,
                hwnd,
                null_mut(),
                module,
                null(),
            )
        };
        let instructions = control(
            "STATIC",
            "Thời lượng theo chặng đo · Chọn cửa sổ Zalo nếu có nhiều bản đang mở",
            0,
            20,
            248,
            550,
            20,
        );
        let duration = control(
            "COMBOBOX",
            "",
            CBS_DROPDOWNLIST as u32 | WS_TABSTOP,
            20,
            271,
            170,
            180,
        );
        let official = control(
            "COMBOBOX",
            "",
            CBS_DROPDOWNLIST as u32 | WS_TABSTOP,
            205,
            271,
            355,
            180,
        );
        let clock = control("STATIC", "", 0, 20, 316, 550, 20);
        let _ = InitCommonControlsEx(&INITCOMMONCONTROLSEX {
            dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_PROGRESS_CLASS,
        });
        let bar = control("msctls_progress32", "", 0, 20, 338, 540, 12);
        let status = control(
            "STATIC",
            "Chọn Express Test để kiểm tra nhanh. Báo cáo ở lại máy.",
            0,
            20,
            361,
            540,
            64,
        );
        let note = control(
            "STATIC",
            "Chọn các báo cáo cần gộp. Giữ Ctrl để đổi nhiều mục.",
            0,
            20,
            431,
            540,
            20,
        );
        let reports = control(
            "LISTBOX",
            "",
            WS_BORDER | WS_TABSTOP | WS_VSCROLL | LBS_EXTENDEDSEL as u32,
            20,
            455,
            540,
            103,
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
            button(hwnd, "Express Test", EXPRESS, 20, 200),
            button(hwnd, "Đo lại bước", REPEAT, 205, 200),
            button(hwnd, "Tìm cửa sổ Zalo", FIND_ZALO, 390, 200),
            button(hwnd, "Gộp báo cáo đã chọn", BATCH, 20, 571),
            button(hwnd, "Chạy bộ tự động", SEQUENCE, 205, 571),
        ];
        let controls = [
            status,
            note,
            duration,
            official,
            clock,
            bar,
            reports,
            instructions,
        ];
        if controls
            .iter()
            .chain(&buttons)
            .any(|handle| handle.is_null())
        {
            return Err(io::Error::last_os_error());
        }
        let font = GetStockObject(DEFAULT_GUI_FONT);
        for handle in buttons.into_iter().chain(controls) {
            SendMessageW(handle, WM_SETFONT, font as WPARAM, 1);
        }
        SendMessageW(
            duration,
            CB_ADDSTRING,
            0,
            wide("Thời lượng mặc định").as_ptr() as LPARAM,
        );
        for minutes in scenario::DURATIONS_MINUTES {
            SendMessageW(
                duration,
                CB_ADDSTRING,
                0,
                wide(&format!("{minutes} phút")).as_ptr() as LPARAM,
            );
        }
        SendMessageW(duration, CB_SETCURSEL, 0, 0);
        let mut state = State {
            root,
            status,
            receiver: None,
            cancelled: Arc::new(AtomicBool::new(false)),
            latest: None,
            markers: None,
            duration,
            official,
            official_pids: Vec::new(),
            clock,
            bar,
            reports,
            report_names: Vec::new(),
            started: None,
            estimate: None,
        };
        refresh_reports(&mut state);
        refresh_official(&mut state);
        STATE.replace(Some(state));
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
