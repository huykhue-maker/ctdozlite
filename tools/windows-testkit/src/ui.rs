//! DPI-aware desktop controls. All benchmark and report I/O runs off the window thread.

use crate::{
    automation::wide,
    orchestrator::{Event, Preset, Stage},
};
use std::{
    cell::RefCell,
    io,
    os::windows::ffi::OsStrExt,
    path::PathBuf,
    ptr::{null, null_mut},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    time::Instant,
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::Gdi::{CreateFontW, DeleteObject, COLOR_WINDOW, HFONT},
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Controls::{InitCommonControlsEx, ICC_PROGRESS_CLASS, INITCOMMONCONTROLSEX, PBM_SETPOS},
        HiDpi::{
            GetDpiForWindow, SetProcessDpiAwarenessContext,
            DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
        },
        Input::KeyboardAndMouse::EnableWindow,
        Shell::ShellExecuteW,
        WindowsAndMessaging::*,
    },
};

const START: usize = 1;
const CANCEL: usize = 2;
const OPEN: usize = 3;
const ADVANCED: usize = 4;
const TIMER: usize = 1;

struct State {
    root: PathBuf,
    title: HWND,
    intro: HWND,
    preset: HWND,
    start: HWND,
    cancel_button: HWND,
    open: HWND,
    advanced: HWND,
    bar: HWND,
    status: HWND,
    time: HWND,
    metrics: HWND,
    completed_list: HWND,
    fonts: [HFONT; 2],
    dpi: u32,
    receiver: Option<mpsc::Receiver<Event>>,
    cancelled: Arc<AtomicBool>,
    started: Instant,
    current: Option<(Stage, Instant)>,
    completed: usize,
    budget: Preset,
    latest: Option<PathBuf>,
}

thread_local! { static STATE: RefCell<Option<State>> = const { RefCell::new(None) }; }

fn set(control: HWND, message: &str) {
    // SAFETY: The owned control and temporary UTF-16 buffer are live.
    unsafe { SetWindowTextW(control, wide(message).as_ptr()) };
}

fn set_running(state: &State, running: bool) {
    // SAFETY: These controls belong to this event loop.
    unsafe {
        EnableWindow(state.start, (!running).into());
        EnableWindow(state.cancel_button, running.into());
        EnableWindow(state.preset, (!running).into());
        EnableWindow(state.advanced, (!running).into());
    }
}

fn start(hwnd: HWND, state: &mut State) {
    // SAFETY: This timer belongs to the current window and is removed when the run ends.
    if unsafe { SetTimer(hwnd, TIMER, 200, None) } == 0 {
        set(state.status, "FAIL · không thể theo dõi tiến độ benchmark");
        return;
    }
    let index = unsafe { SendMessageW(state.preset, CB_GETCURSEL, 0, 0) };
    let preset = Preset::ALL
        .get(index as usize)
        .copied()
        .unwrap_or(Preset::Standard);
    let root = state.root.clone();
    let (tx, rx) = mpsc::channel();
    state.cancelled = Arc::new(AtomicBool::new(false));
    let cancel = Arc::clone(&state.cancelled);
    state.started = Instant::now();
    state.current = None;
    state.completed = 0;
    state.budget = preset;
    state.receiver = Some(rx);
    set_running(state, true);
    set(state.status, "Đang chuẩn bị benchmark");
    set(state.metrics, "CPU —    RAM riêng —");
    unsafe {
        SendMessageW(state.bar, PBM_SETPOS, 0, 0);
        SendMessageW(state.completed_list, LB_RESETCONTENT, 0, 0);
    }
    std::thread::spawn(move || {
        let result = crate::scenario::automatic(
            &root,
            preset,
            &cancel,
            &|event| {
                let _ = tx.send(event);
            },
            false,
        )
        .map_err(|_| ());
        let _ = tx.send(Event::Finished(result));
    });
}

fn refresh(hwnd: HWND, state: &mut State) {
    let Some(receiver) = state.receiver.as_ref() else {
        return;
    };
    let mut terminal = None;
    loop {
        let event = match receiver.try_recv() {
            Ok(event) => event,
            Err(mpsc::TryRecvError::Empty) => break,
            Err(mpsc::TryRecvError::Disconnected) => {
                terminal = Some(Err(()));
                break;
            }
        };
        match event {
            Event::Started(stage) => {
                state.current = Some((stage, Instant::now()));
                if stage == Stage::Export {
                    // SAFETY: Export publishes the report as one operation.
                    unsafe { EnableWindow(state.cancel_button, 0) };
                }
                set(state.status, stage.label());
                set(state.metrics, "CPU —    RAM riêng —");
            }
            Event::Detail(detail) => {
                if let Some((stage, _)) = state.current {
                    set(state.status, &format!("{} · {detail}", stage.label()));
                }
            }
            Event::Sample { cpu, private } => {
                let cpu = cpu.map_or("—".into(), |v| format!("{v:.1}%"));
                let ram =
                    private.map_or("—".into(), |v| format!("{:.0} MiB", v as f64 / 1048576.0));
                set(
                    state.metrics,
                    &format!("CPU {cpu} năng lực máy    RAM riêng {ram}"),
                );
            }
            Event::Completed(stage, steps) => {
                state.current = None;
                state.completed += 1;
                let status = if steps.iter().any(|step| step.status == "fail") {
                    "FAIL"
                } else if steps.iter().all(|step| step.status == "skip") {
                    "SKIP"
                } else {
                    "PASS"
                };
                let summary = wide(&format!("{status}  ·  {}", stage.label()));
                unsafe {
                    SendMessageW(
                        state.completed_list,
                        LB_ADDSTRING,
                        0,
                        summary.as_ptr() as LPARAM,
                    );
                    for step in steps.iter().filter(|step| step.status != "pass") {
                        let entry = wide(&format!(
                            "    {}  ·  {} ({})",
                            step.status.to_uppercase(),
                            step.name,
                            step.reason
                        ));
                        SendMessageW(
                            state.completed_list,
                            LB_ADDSTRING,
                            0,
                            entry.as_ptr() as LPARAM,
                        );
                    }
                    SendMessageW(
                        state.bar,
                        PBM_SETPOS,
                        state.completed * 100 / Stage::ALL.len(),
                        0,
                    );
                }
            }
            Event::Finished(result) => {
                terminal = Some(result);
                break;
            }
        }
    }
    if let Some(result) = terminal {
        let elapsed = state.started.elapsed().as_secs();
        let outcome = match result {
            Ok((path, passed)) => {
                state.latest = Some(path);
                if state.cancelled.load(Ordering::Relaxed) {
                    "Đã hủy · đã lưu báo cáo phần đã đo"
                } else if passed {
                    "PASS · đã xuất AI_HANDOFF_ALL.zip"
                } else {
                    "FAIL · đã xuất báo cáo chẩn đoán"
                }
            }
            Err(()) => "FAIL · không thể hoàn tất báo cáo",
        };
        set(state.status, outcome);
        set(state.time, &format!("Tổng thời gian {}", clock(elapsed)));
        state.current = None;
        state.receiver = None;
        // SAFETY: This is the timer installed on this window by start.
        unsafe { KillTimer(hwnd, TIMER) };
        set_running(state, false);
        return;
    }
    let remaining = Stage::ALL
        .iter()
        .skip(state.completed)
        .map(|s| s.estimate(state.budget))
        .sum::<u64>();
    let remaining = remaining.saturating_sub(
        state
            .current
            .map_or(0, |(_, start)| start.elapsed().as_secs()),
    );
    let eta = if remaining == 0 {
        "đang hoàn tất".into()
    } else {
        format!("còn khoảng {}", clock(remaining))
    };
    set(
        state.time,
        &format!(
            "{}/{} chặng  ·  đã chạy {}  ·  {eta}",
            state.completed,
            Stage::ALL.len(),
            clock(state.started.elapsed().as_secs())
        ),
    );
}

fn clock(seconds: u64) -> String {
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

fn layout(hwnd: HWND, state: &mut State) {
    // SAFETY: Child windows are on this thread; fonts stay alive until replaced or destroyed.
    unsafe {
        let dpi = GetDpiForWindow(hwnd).max(96);
        let dip = |v: i32| v * dpi as i32 / 96;
        let mut rect = RECT::default();
        GetClientRect(hwnd, &mut rect);
        let width = rect.right - rect.left;
        let height = rect.bottom - rect.top;
        let left = dip(24);
        let content = (width - 2 * left).max(dip(20));
        let place = |control, x, y, w, h| {
            MoveWindow(
                control,
                left + dip(x),
                dip(y),
                if w == 0 { content } else { dip(w) },
                dip(h),
                1,
            );
        };
        place(state.title, 0, 18, 0, 36);
        place(state.intro, 0, 56, 0, 24);
        place(state.preset, 0, 93, 248, 170);
        place(state.start, 260, 92, 112, 32);
        place(state.cancel_button, 382, 92, 90, 32);
        place(state.bar, 0, 149, 0, 12);
        place(state.status, 0, 172, 0, 49);
        place(state.time, 0, 222, 0, 23);
        place(state.metrics, 0, 249, 0, 24);
        MoveWindow(
            state.completed_list,
            left,
            dip(286),
            content,
            (height - dip(348)).max(dip(30)),
            1,
        );
        MoveWindow(state.open, left, height - dip(48), dip(155), dip(30), 1);
        MoveWindow(
            state.advanced,
            width - left - dip(124),
            height - dip(48),
            dip(124),
            dip(30),
            1,
        );
        if dpi != state.dpi {
            state.dpi = dpi;
            let face = wide("Segoe UI");
            let new = [16, 28].map(|size| {
                CreateFontW(
                    -dip(size),
                    0,
                    0,
                    0,
                    if size == 28 { 600 } else { 400 },
                    0,
                    0,
                    0,
                    1,
                    0,
                    0,
                    0,
                    0,
                    face.as_ptr(),
                )
            });
            for control in [
                state.intro,
                state.preset,
                state.start,
                state.cancel_button,
                state.open,
                state.advanced,
                state.status,
                state.time,
                state.metrics,
                state.completed_list,
            ] {
                SendMessageW(control, WM_SETFONT, new[0] as WPARAM, 1);
            }
            SendMessageW(state.title, WM_SETFONT, new[1] as WPARAM, 1);
            for old in std::mem::replace(&mut state.fonts, new) {
                if !old.is_null() {
                    DeleteObject(old as _);
                }
            }
        }
    }
}

unsafe extern "system" fn event(hwnd: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match message {
        WM_COMMAND => STATE.with_borrow_mut(|state| {
            if let Some(state) = state {
                match wp & 0xffff {
                    START if state.receiver.is_none() => start(hwnd, state),
                    CANCEL
                        if state.receiver.is_some()
                            && !matches!(state.current, Some((Stage::Export, _))) =>
                    {
                        state.cancelled.store(true, Ordering::Relaxed);
                        set(state.status, "Đang hủy và dọn cây tiến trình thử nghiệm…");
                    }
                    OPEN => {
                        let latest = state.latest.clone();
                        let root = state.root.clone();
                        std::thread::spawn(move || {
                            if let Some(path) =
                                latest.or_else(|| crate::scenario::latest_other(&root, None))
                            {
                                let path: Vec<_> = path
                                    .join("REPORT.html")
                                    .as_os_str()
                                    .encode_wide()
                                    .chain([0])
                                    .collect();
                                unsafe {
                                    ShellExecuteW(
                                        null_mut(),
                                        wide("open").as_ptr(),
                                        path.as_ptr(),
                                        null(),
                                        null(),
                                        SW_SHOWNORMAL,
                                    )
                                };
                            }
                        });
                    }
                    ADVANCED if state.receiver.is_none() => {
                        std::thread::spawn(|| {
                            if let Ok(exe) = std::env::current_exe() {
                                let _ = std::process::Command::new(exe).arg("--advanced").spawn();
                            }
                        });
                    }
                    _ => {}
                }
            }
            0
        }),
        WM_TIMER => {
            STATE.with_borrow_mut(|state| {
                if let Some(state) = state {
                    refresh(hwnd, state)
                }
            });
            0
        }
        WM_SIZE => {
            STATE.with_borrow_mut(|state| {
                if let Some(state) = state {
                    layout(hwnd, state)
                }
            });
            0
        }
        WM_DPICHANGED => {
            let bounds = unsafe { &*(lp as *const RECT) };
            unsafe {
                SetWindowPos(
                    hwnd,
                    null_mut(),
                    bounds.left,
                    bounds.top,
                    bounds.right - bounds.left,
                    bounds.bottom - bounds.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                )
            };
            0
        }
        WM_CLOSE => {
            let running = STATE.with_borrow(|state| {
                state.as_ref().is_some_and(|state| {
                    if state.receiver.is_none() {
                        return false;
                    }
                    if matches!(state.current, Some((Stage::Export, _))) {
                        return true;
                    }
                    state.cancelled.store(true, Ordering::Relaxed);
                    set(state.status, "Đang dừng benchmark và lưu báo cáo…");
                    true
                })
            });
            if !running {
                unsafe { DestroyWindow(hwnd) };
            }
            0
        }
        WM_DESTROY => {
            if let Some(state) = STATE.take() {
                for font in state.fonts {
                    if !font.is_null() {
                        unsafe { DeleteObject(font as _) };
                    }
                }
            }
            unsafe { PostQuitMessage(0) };
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, message, wp, lp) },
    }
}

pub(crate) fn show(root: PathBuf) -> io::Result<()> {
    // SAFETY: Window creation and dispatch stay on the desktop thread.
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let module = GetModuleHandleW(null());
        let class = wide("ZaloLiteBenchmark");
        if RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(event),
            hInstance: module,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: (COLOR_WINDOW + 1) as _,
            lpszClassName: class.as_ptr(),
            ..WNDCLASSW::default()
        }) == 0
        {
            return Err(io::Error::last_os_error());
        }
        let title = wide("Zalo Lite · TestKit 2.0");
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            650,
            542,
            null_mut(),
            null_mut(),
            module,
            null(),
        );
        if hwnd.is_null() {
            return Err(io::Error::last_os_error());
        }
        InitCommonControlsEx(&INITCOMMONCONTROLSEX {
            dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_PROGRESS_CLASS,
        });
        let control = |class: &str, label: &str, style, id: usize| {
            CreateWindowExW(
                0,
                wide(class).as_ptr(),
                wide(label).as_ptr(),
                WS_CHILD | WS_VISIBLE | style,
                0,
                0,
                1,
                1,
                hwnd,
                id as _,
                module,
                null(),
            )
        };
        let mut state = State {
            root,
            title: control("STATIC", "Benchmark Zalo Lite", 0, 0),
            intro: control(
                "STATIC",
                "Chọn chế độ. Báo cáo AI_HANDOFF_ALL.zip được lưu trong Reports.",
                0,
                0,
            ),
            preset: control("COMBOBOX", "", CBS_DROPDOWNLIST as u32 | WS_TABSTOP, 0),
            start: control(
                "BUTTON",
                "Bắt đầu",
                WS_TABSTOP | BS_DEFPUSHBUTTON as u32,
                START,
            ),
            cancel_button: control("BUTTON", "Hủy", WS_TABSTOP, CANCEL),
            open: control("BUTTON", "Mở báo cáo", WS_TABSTOP, OPEN),
            advanced: control("BUTTON", "Nâng cao…", WS_TABSTOP, ADVANCED),
            bar: control("msctls_progress32", "", 0, 0),
            status: control("STATIC", "Sẵn sàng", 0, 0),
            time: control("STATIC", "", 0, 0),
            metrics: control("STATIC", "CPU —    RAM riêng —", 0, 0),
            completed_list: control(
                "LISTBOX",
                "",
                WS_BORDER | WS_TABSTOP | WS_VSCROLL | LBS_NOINTEGRALHEIGHT as u32,
                0,
            ),
            fonts: [null_mut(); 2],
            dpi: 0,
            receiver: None,
            cancelled: Arc::new(AtomicBool::new(false)),
            started: Instant::now(),
            current: None,
            completed: 0,
            budget: Preset::Standard,
            latest: None,
        };
        for mode in [
            "Express  ·  2–3 phút",
            "Standard  ·  5–10 phút",
            "Deep  ·  20–30 phút",
        ] {
            SendMessageW(state.preset, CB_ADDSTRING, 0, wide(mode).as_ptr() as LPARAM);
        }
        SendMessageW(state.preset, CB_SETCURSEL, 1, 0);
        set_running(&state, false);
        let dpi = GetDpiForWindow(hwnd).max(96);
        SetWindowPos(
            hwnd,
            null_mut(),
            0,
            0,
            (650 * dpi / 96) as i32,
            (542 * dpi / 96) as i32,
            SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
        layout(hwnd, &mut state);
        STATE.replace(Some(state));
        ShowWindow(hwnd, SW_SHOW);
        let mut msg = MSG::default();
        loop {
            match GetMessageW(&mut msg, null_mut(), 0, 0) {
                -1 => return Err(io::Error::last_os_error()),
                0 => return Ok(()),
                _ if IsDialogMessageW(hwnd, &msg) == 0 => {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                _ => {}
            }
        }
    }
}
