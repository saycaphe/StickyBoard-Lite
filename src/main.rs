#![windows_subsystem = "windows"]

mod win_util;

use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::sync::{Arc, Mutex};
use stickyboard_core::color::{border_rgb, header_rgb, is_dark, muted_text_rgb, text_rgb, to_colorref, PRESETS};
use stickyboard_core::model::{compute_grid_layout, now_unix_ms, BoardData, GridMode, NoteFilterScope, SyncRole};
use stickyboard_core::sync::{spawn_sync_server, sync_with_servers};
use win_util::{
    create_app_icon, create_ui_font, enable_dpi_awareness, get_window_text_string, hiword,
    hiword_w, is_autostart_enabled, loword, loword_w, open_shell_path, pick_custom_color,
    rect_contains, set_autostart, set_window_text_str, show_confirm_box, show_info_box, to_wide,
    BrushCache,
};
use windows_sys::Win32::Foundation::{GetLastError, COLORREF, ERROR_ALREADY_EXISTS, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CreatePen, DeleteObject, DrawTextW, EndPaint, FillRect, InvalidateRect, Rectangle,
    SelectObject, SetBkColor, SetBkMode, SetTextColor, UpdateWindow, DT_CENTER, DT_END_ELLIPSIS,
    DT_SINGLELINE, DT_VCENTER, HFONT, PAINTSTRUCT, PS_SOLID, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::Controls::SetScrollInfo;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, RegisterHotKey, SetFocus, UnregisterHotKey, MOD_ALT, MOD_NOREPEAT, MOD_WIN,
    VK_CONTROL, VK_ESCAPE, VK_F, VK_N, VK_S,
};
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu,
    DestroyWindow, DispatchMessageW, GetClientRect, GetCursorPos, GetMessageW, GetScrollInfo,
    GetWindowRect, IsIconic, IsWindow, IsWindowVisible, KillTimer, MoveWindow, PostMessageW,
    PostQuitMessage, RegisterClassExW, RegisterWindowMessageW, SendMessageW, SetForegroundWindow,
    SetTimer, SetWindowLongPtrW, SetWindowPos, ShowWindow, TrackPopupMenu,
    TranslateMessage, CS_DBLCLKS, CS_HREDRAW, CS_VREDRAW, EN_CHANGE, GWLP_USERDATA, HICON,
    HTCAPTION, HTCLIENT, HWND_NOTOPMOST, HWND_TOPMOST, MF_CHECKED, MF_GRAYED, MF_SEPARATOR,
    MF_STRING, MSG, SB_LINEDOWN, SB_LINEUP, SB_PAGEDOWN, SB_PAGEUP, SB_THUMBTRACK, SB_VERT,
    SCROLLINFO, SIF_PAGE, SIF_POS, SIF_RANGE, SIF_TRACKPOS, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SW_HIDE, SW_RESTORE, SW_SHOW, TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_APP, WM_CLOSE,
    WM_COMMAND, WM_CTLCOLOREDIT, WM_DESTROY, WM_ERASEBKGND, WM_EXITSIZEMOVE, WM_GETMINMAXINFO,
    WM_HOTKEY, WM_KEYDOWN, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_MOUSEWHEEL, WM_NCHITTEST, WM_NULL,
    WM_PAINT, WM_RBUTTONUP, WM_SETFONT, WM_SIZE, WM_TIMER, WM_VSCROLL, WNDCLASSEXW, WS_BORDER,
    WS_CHILD, WS_CLIPCHILDREN, WS_EX_TOOLWINDOW, WS_OVERLAPPEDWINDOW, WS_POPUP, WS_TABSTOP,
    WS_THICKFRAME, WS_VISIBLE, WS_VSCROLL,
};

// Win32 Edit control styles & messages
const ES_LEFT: u32 = 0x0000;
const ES_MULTILINE: u32 = 0x0004;
const ES_AUTOVSCROLL: u32 = 0x0040;
const ES_AUTOHSCROLL: u32 = 0x0080;
const ES_WANTRETURN: u32 = 0x1000;
const EM_SETSEL: u32 = 0x00B1;
const EM_SETMARGINS: u32 = 0x00D3;
const EC_LEFTMARGIN: usize = 0x0001;
const EC_RIGHTMARGIN: usize = 0x0002;
const VK_A: u16 = 0x41;

const WM_TRAYICON: u32 = WM_APP + 1;
const WM_SYNC_UPDATED: u32 = WM_APP + 2;
const WM_SYNC_STATUS: u32 = WM_APP + 3;

const HK_TOGGLE_BOARD: i32 = 301;
const TIMER_AUTOSAVE: usize = 1;
const TIMER_CLIENT_POLL: usize = 2;

const TOOLBAR_H: i32 = 44;
const CARD_HEADER_H: i32 = 34;
const CARD_COLLAPSED_H: i32 = 78; // 34px title bar + ~2 preview lines (44px)
const CARD_PAD: i32 = 12;
const CARD_GAP: i32 = 10;
const POPOUT_HEADER_H: i32 = 34;
const POPOUT_COLLAPSED_H: i32 = 84; // title bar + ~2 preview lines + frame border

const ID_SEARCH_EDIT: isize = 1001;
const IDM_TRAY_SHOW: usize = 5001;
const IDM_TRAY_NEW: usize = 5002;
const IDM_TRAY_SYNC: usize = 5003;
const IDM_TRAY_OPEN_DIR: usize = 5004;
const IDM_TRAY_AUTOSTART: usize = 5005;
const IDM_TRAY_HELP: usize = 5006;
const IDM_TRAY_EXIT: usize = 5009;
const IDM_TRAY_GRID_BASE: usize = 5100;

const IDM_COLOR_BASE: usize = 6000;
const IDM_COLOR_CUSTOM: usize = 6099;
const IDM_SYNC_NOW_CMD: usize = 7001;
const IDM_SYNC_INFO_CMD: usize = 7002;
const IDM_SYNC_ALL_ON: usize = 7003;
const IDM_SYNC_ALL_OFF: usize = 7004;
const IDM_SYNC_NOTE_BASE: usize = 7100;

#[derive(Copy, Clone, PartialEq, Eq)]
enum ToolbarAction {
    NewNote,
    Grid(GridMode),
    CycleScope,
    PinBoard,
    CollapseAll,
    SyncMenu,
    Help,
}

#[derive(Clone)]
struct ToolbarBtn {
    rect: RECT,
    label: String,
    action: ToolbarAction,
    active: bool,
    accent: bool,
}

#[derive(Copy, Clone, PartialEq, Eq)]
enum CardAction {
    Pin,
    ToggleSync,
    Collapse,
    Color,
    Popout,
    Delete,
}

struct CardWidgets {
    title_hwnd: HWND,
    body_hwnd: HWND,
}

struct CardHitRects {
    note_id: String,
    card_rect: RECT,
    header_rect: RECT,
    buttons: [(RECT, CardAction); 6],
}

struct PopoutWindow {
    hwnd: HWND,
    title_hwnd: HWND,
    body_hwnd: HWND,
    note_id: String,
    buttons: [(RECT, PopoutAction); 4],
}

#[derive(Copy, Clone, PartialEq, Eq)]
enum PopoutAction {
    Pin,
    Collapse,
    Color,
    Dock,
}

struct AppUi {
    hinst: *mut c_void,
    main_hwnd: HWND,
    viewport_hwnd: HWND,
    search_hwnd: HWND,
    tray_icon: HICON,
    wm_taskbar_created: u32,
    font_ui: HFONT,
    font_bold: HFONT,
    font_body: HFONT,
    font_small: HFONT,
    brushes: BrushCache,
    data: Arc<Mutex<BoardData>>,
    save_path: PathBuf,
    search_query: String,
    filter_scope: NoteFilterScope,
    scroll_y: i32,
    content_h: i32,
    toolbar_btns: Vec<ToolbarBtn>,
    card_widgets: HashMap<String, CardWidgets>,
    edit_lookup: HashMap<isize, (String, bool)>, // hwnd -> (note_id, is_title)
    card_hits: Vec<CardHitRects>,
    popouts: HashMap<String, PopoutWindow>,
    popout_edit_lookup: HashMap<isize, (String, bool)>,
    suppress_edit_events: bool,
    in_layout: bool,
    dirty: bool,
    sync_status_text: Arc<Mutex<String>>,
    sync_in_flight: Arc<Mutex<bool>>,
    last_color_idx: usize,
    quitting: bool,
}

static mut APP_PTR: *mut AppUi = null_mut();

unsafe fn with_app<R>(f: impl FnOnce(&mut AppUi) -> R) -> Option<R> {
    if APP_PTR.is_null() {
        None
    } else {
        Some(f(&mut *APP_PTR))
    }
}

struct CliArgs {
    data_dir: Option<PathBuf>,
    start_hidden: bool,
    init_server: bool,
    init_client: bool,
    port: u16,
    urls: Vec<String>,
    token: Option<String>,
}

fn parse_cli() -> CliArgs {
    let mut args = CliArgs {
        data_dir: None,
        start_hidden: false,
        init_server: false,
        init_client: false,
        port: 18420,
        urls: Vec::new(),
        token: None,
    };
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--data-dir" => {
                if let Some(p) = it.next() {
                    args.data_dir = Some(PathBuf::from(p));
                }
            }
            "--start-hidden" => args.start_hidden = true,
            "--init-server" => args.init_server = true,
            "--init-client" => args.init_client = true,
            "--port" => {
                if let Some(p) = it.next() {
                    if let Ok(v) = p.parse::<u16>() {
                        args.port = v;
                    }
                }
            }
            "--urls" => {
                if let Some(u) = it.next() {
                    args.urls = u.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
                }
            }
            "--token" => {
                args.token = it.next();
            }
            _ => {}
        }
    }
    args
}

fn resolve_save_path(cli_dir: Option<PathBuf>) -> PathBuf {
    if let Some(d) = cli_dir {
        return d.join("notes.json");
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let portable = dir.join("notes.json");
            if portable.exists() {
                return portable;
            }
        }
    }
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        return PathBuf::from(local).join("StickyBoard-Lite").join("notes.json");
    }
    PathBuf::from("notes.json")
}

fn main() {
    unsafe {
        enable_dpi_awareness();

        let cli = parse_cli();
        let mname = to_wide("Local\\StickyBoardLite_SingleInstance");
        let mutex = CreateMutexW(null(), 1, mname.as_ptr());
        if mutex.is_null() || GetLastError() == ERROR_ALREADY_EXISTS {
            // Focus existing window if user launches exe again
            let cls = to_wide("StickyBoardLite_Main");
            let existing = windows_sys::Win32::UI::WindowsAndMessaging::FindWindowW(cls.as_ptr(), null());
            if !existing.is_null() {
                ShowWindow(existing, SW_RESTORE);
                ShowWindow(existing, SW_SHOW);
                SetForegroundWindow(existing);
            }
            return;
        }

        let save_path = resolve_save_path(cli.data_dir);
        let existed = save_path.exists();
        let mut board_data = BoardData::load_or_default(&save_path);

        if cli.init_server {
            board_data.sync.role = SyncRole::Server;
            board_data.sync.listen_port = cli.port;
            if let Some(tok) = cli.token {
                board_data.sync.token = tok;
            }
            let _ = board_data.save_atomic(&save_path);
        } else if cli.init_client {
            board_data.sync.role = SyncRole::Client;
            if !existed {
                // Fresh sync client starts empty and pulls server notes cleanly (no duplicate samples)
                board_data.notes.clear();
            }
            if !cli.urls.is_empty() {
                board_data.sync.server_urls = cli.urls;
            }
            if let Some(tok) = cli.token {
                board_data.sync.token = tok;
            }
            let _ = board_data.save_atomic(&save_path);
        } else if !existed {
            let _ = board_data.save_atomic(&save_path);
        }

        let initial_bounds = board_data.board_bounds.clone();
        let initial_pinned = board_data.board_pinned;
        let sync_cfg = board_data.sync.clone();

        let shared_data = Arc::new(Mutex::new(board_data));
        let sync_status = Arc::new(Mutex::new(match sync_cfg.role {
            SyncRole::Off => "Local".to_string(),
            SyncRole::Server => format!("Srv :{}", sync_cfg.listen_port),
            SyncRole::Client => "Sync...".to_string(),
        }));

        let hinst = GetModuleHandleW(null());
        let app_icon = create_app_icon();

        // Register Main, Viewport, and Pop-out window classes
        register_class(hinst, "StickyBoardLite_Main", Some(main_wnd_proc), app_icon);
        register_class(hinst, "StickyBoardLite_Viewport", Some(viewport_wnd_proc), null_mut());
        register_class(hinst, "StickyBoardLite_Popout", Some(popout_wnd_proc), app_icon);

        let main_cls = to_wide("StickyBoardLite_Main");
        let main_title = to_wide("StickyBoard-Lite");
        let main_hwnd = CreateWindowExW(
            0,
            main_cls.as_ptr(),
            main_title.as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            initial_bounds.x,
            initial_bounds.y,
            initial_bounds.w.max(540),
            initial_bounds.h.max(400),
            null_mut(),
            null_mut(),
            hinst,
            null_mut(),
        );

        let vp_cls = to_wide("StickyBoardLite_Viewport");
        let viewport_hwnd = CreateWindowExW(
            0,
            vp_cls.as_ptr(),
            null(),
            WS_CHILD | WS_VISIBLE | WS_CLIPCHILDREN | WS_VSCROLL,
            0,
            TOOLBAR_H,
            900,
            600,
            main_hwnd,
            null_mut(),
            hinst,
            null_mut(),
        );

        let edit_cls = to_wide("EDIT");
        let search_hwnd = CreateWindowExW(
            0,
            edit_cls.as_ptr(),
            null(),
            WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP | ES_LEFT | ES_AUTOHSCROLL,
            340,
            9,
            190,
            26,
            main_hwnd,
            ID_SEARCH_EDIT as _,
            hinst,
            null_mut(),
        );

        let font_ui = create_ui_font(14, false);
        let font_bold = create_ui_font(14, true);
        let font_body = create_ui_font(15, false);
        let font_small = create_ui_font(12, true);
        SendMessageW(search_hwnd, WM_SETFONT, font_ui as WPARAM, 1);
        SendMessageW(search_hwnd, EM_SETMARGINS, EC_LEFTMARGIN | EC_RIGHTMARGIN, ((6i32 << 16) | 6) as LPARAM);

        let tb_msg = to_wide("TaskbarCreated");
        let wm_tb = RegisterWindowMessageW(tb_msg.as_ptr());

        let app = AppUi {
            hinst,
            main_hwnd,
            viewport_hwnd,
            search_hwnd,
            tray_icon: app_icon,
            wm_taskbar_created: wm_tb,
            font_ui,
            font_bold,
            font_body,
            font_small,
            brushes: BrushCache::new(),
            data: Arc::clone(&shared_data),
            save_path: save_path.clone(),
            search_query: String::new(),
            filter_scope: NoteFilterScope::All,
            scroll_y: 0,
            content_h: 0,
            toolbar_btns: Vec::new(),
            card_widgets: HashMap::new(),
            edit_lookup: HashMap::new(),
            card_hits: Vec::new(),
            popouts: HashMap::new(),
            popout_edit_lookup: HashMap::new(),
            suppress_edit_events: false,
            in_layout: false,
            dirty: false,
            sync_status_text: Arc::clone(&sync_status),
            sync_in_flight: Arc::new(Mutex::new(false)),
            last_color_idx: 0,
            quitting: false,
        };

        APP_PTR = Box::into_raw(Box::new(app));

        // Start embedded HTTP sync server if Server role
        if sync_cfg.role == SyncRole::Server {
            let main_raw = main_hwnd as usize;
            let status_c = Arc::clone(&sync_status);
            match spawn_sync_server(
                sync_cfg.listen_port,
                sync_cfg.token.clone(),
                Arc::clone(&shared_data),
                save_path.clone(),
                move || {
                    if let Ok(mut s) = status_c.lock() {
                        *s = format!("Srv :{} ✓", sync_cfg.listen_port);
                    }
                    PostMessageW(main_raw as HWND, WM_SYNC_UPDATED, 0, 0);
                },
            ) {
                Ok(addr) => {
                    if let Ok(mut s) = sync_status.lock() {
                        *s = format!("Srv :{}", addr.port());
                    }
                }
                Err(_) => {
                    if let Ok(mut s) = sync_status.lock() {
                        *s = "Srv Err".to_string();
                    }
                }
            }
        }

        with_app(|a| {
            add_tray_icon(a);
            apply_board_topmost(a, initial_pinned);
            update_window_title(a);
            rebuild_cards_and_layout(a);
            reopen_saved_popouts(a);
            if sync_cfg.role == SyncRole::Client {
                trigger_client_sync(a);
                let poll_ms = (sync_cfg.poll_interval_secs.max(5) * 1000) as u32;
                SetTimer(a.main_hwnd, TIMER_CLIENT_POLL, poll_ms, None);
            }
        });

        RegisterHotKey(main_hwnd, HK_TOGGLE_BOARD, MOD_WIN | MOD_ALT | MOD_NOREPEAT, VK_N as u32);

        if !cli.start_hidden {
            ShowWindow(main_hwnd, SW_SHOW);
            UpdateWindow(main_hwnd);
        }

        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if !handle_global_shortcuts(&msg) {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        UnregisterHotKey(main_hwnd, HK_TOGGLE_BOARD);
        if !APP_PTR.is_null() {
            let mut app = Box::from_raw(APP_PTR);
            APP_PTR = null_mut();
            app.brushes.clear();
            DeleteObject(app.font_ui as _);
            DeleteObject(app.font_bold as _);
            DeleteObject(app.font_body as _);
            DeleteObject(app.font_small as _);
            if !app.tray_icon.is_null() {
                DestroyIcon(app.tray_icon);
            }
        }
    }
}

unsafe fn register_class(
    hinst: *mut c_void,
    name: &str,
    proc: Option<unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT>,
    icon: HICON,
) {
    let wname = to_wide(name);
    let mut wc: WNDCLASSEXW = zeroed();
    wc.cbSize = size_of::<WNDCLASSEXW>() as u32;
    wc.style = CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS;
    wc.lpfnWndProc = proc;
    wc.hInstance = hinst;
    wc.hIcon = icon;
    wc.hIconSm = icon;
    wc.hCursor = windows_sys::Win32::UI::WindowsAndMessaging::LoadCursorW(null_mut(), 32512 as *const u16);
    wc.lpszClassName = wname.as_ptr();
    RegisterClassExW(&wc);
}

unsafe fn handle_global_shortcuts(msg: &MSG) -> bool {
    if msg.message != WM_KEYDOWN {
        return false;
    }
    let ctrl = (GetKeyState(VK_CONTROL as i32) as u16 & 0x8000) != 0;
    let vk = msg.wParam as u16;

    if ctrl && vk == VK_A {
        // Select all inside any EDIT control (Win32 multiline EDIT doesn't do Ctrl+A by default)
        let mut cls = [0u16; 32];
        let n = windows_sys::Win32::UI::WindowsAndMessaging::GetClassNameW(msg.hwnd, cls.as_mut_ptr(), 32);
        if n > 0 && String::from_utf16_lossy(&cls[..n as usize]).eq_ignore_ascii_case("Edit") {
            SendMessageW(msg.hwnd, EM_SETSEL, 0, -1);
            return true;
        }
    } else if ctrl && vk == VK_N {
        with_app(|a| create_new_note(a));
        return true;
    } else if ctrl && vk == VK_F {
        with_app(|a| {
            SetFocus(a.search_hwnd);
            SendMessageW(a.search_hwnd, EM_SETSEL, 0, -1);
        });
        return true;
    } else if ctrl && vk == VK_S {
        with_app(|a| {
            flush_save_now(a);
            trigger_client_sync(a);
        });
        return true;
    } else if vk == VK_ESCAPE {
        let mut handled = false;
        with_app(|a| {
            if msg.hwnd == a.search_hwnd && !a.search_query.is_empty() {
                a.search_query.clear();
                set_window_text_str(a.search_hwnd, "");
                rebuild_cards_and_layout(a);
                handled = true;
            }
        });
        return handled;
    }
    false
}

unsafe fn apply_board_topmost(app: &AppUi, pinned: bool) {
    SetWindowPos(
        app.main_hwnd,
        if pinned { HWND_TOPMOST } else { HWND_NOTOPMOST },
        0,
        0,
        0,
        0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
    );
}

unsafe fn update_window_title(app: &AppUi) {
    let (mode_lbl, count, pinned) = {
        let d = app.data.lock().unwrap();
        (d.grid_mode.short_label(), d.active_notes().len(), d.board_pinned)
    };
    let status = app.sync_status_text.lock().map(|s| s.clone()).unwrap_or_default();
    let pin_str = if pinned { " [PIN]" } else { "" };
    let title = format!("StickyBoard-Lite ({} • {} notes • {}){}", mode_lbl, count, status, pin_str);
    set_window_text_str(app.main_hwnd, &title);
    update_tray_tip(app, &title);
}

unsafe fn add_tray_icon(app: &AppUi) {
    let mut nid: NOTIFYICONDATAW = zeroed();
    nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = app.main_hwnd;
    nid.uID = 1;
    nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    nid.uCallbackMessage = WM_TRAYICON;
    nid.hIcon = app.tray_icon;
    let tip = to_wide("StickyBoard-Lite (Win+Alt+N)");
    for (i, &c) in tip.iter().take(127).enumerate() {
        nid.szTip[i] = c;
    }
    Shell_NotifyIconW(NIM_ADD, &mut nid);
}

unsafe fn update_tray_tip(app: &AppUi, tip_text: &str) {
    let mut nid: NOTIFYICONDATAW = zeroed();
    nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = app.main_hwnd;
    nid.uID = 1;
    nid.uFlags = NIF_TIP | NIF_ICON;
    nid.hIcon = app.tray_icon;
    let tip = to_wide(tip_text);
    for (i, &c) in tip.iter().take(127).enumerate() {
        nid.szTip[i] = c;
    }
    Shell_NotifyIconW(NIM_MODIFY, &mut nid);
}

unsafe fn schedule_autosave(app: &mut AppUi) {
    app.dirty = true;
    SetTimer(app.main_hwnd, TIMER_AUTOSAVE, 400, None);
}

unsafe fn flush_save_now(app: &mut AppUi) {
    KillTimer(app.main_hwnd, TIMER_AUTOSAVE);
    app.dirty = false;
    let mut rc: RECT = zeroed();
    if IsWindowVisible(app.main_hwnd) != 0 && IsIconic(app.main_hwnd) == 0 && GetWindowRect(app.main_hwnd, &mut rc) != 0 {
        let mut d = app.data.lock().unwrap();
        d.board_bounds.x = rc.left;
        d.board_bounds.y = rc.top;
        d.board_bounds.w = (rc.right - rc.left).max(540);
        d.board_bounds.h = (rc.bottom - rc.top).max(400);
    }
    let snapshot = app.data.lock().unwrap().clone();
    let _ = snapshot.save_atomic(&app.save_path);
}

unsafe fn trigger_client_sync(app: &AppUi) {
    let cfg = {
        let d = app.data.lock().unwrap();
        if d.sync.role != SyncRole::Client || d.sync.server_urls.is_empty() {
            return;
        }
        d.sync.clone()
    };
    {
        let mut inflight = app.sync_in_flight.lock().unwrap();
        if *inflight {
            return;
        }
        *inflight = true;
    }

    let data_arc = Arc::clone(&app.data);
    let path_c = app.save_path.clone();
    let status_arc = Arc::clone(&app.sync_status_text);
    let inflight_arc = Arc::clone(&app.sync_in_flight);
    let main_raw = app.main_hwnd as usize;

    std::thread::spawn(move || {
        let local_notes = {
            let d = data_arc.lock().unwrap();
            d.notes.clone()
        };
        let res = sync_with_servers(&cfg.server_urls, &cfg.token, &cfg.device_id, &local_notes);
        let mut changed = false;
        let status_label = match res {
            Ok((ep, resp)) => {
                let mut d = data_arc.lock().unwrap();
                changed = d.merge_remote_notes(&resp.notes);
                if changed {
                    let _ = d.save_atomic(&path_c);
                }
                if ep.contains("100.") {
                    "Tailscale ✓".to_string()
                } else {
                    "LAN ✓".to_string()
                }
            }
            Err(_) => "Offline".to_string(),
        };
        if let Ok(mut s) = status_arc.lock() {
            *s = status_label;
        }
        if let Ok(mut f) = inflight_arc.lock() {
            *f = false;
        }
        if changed {
            PostMessageW(main_raw as HWND, WM_SYNC_UPDATED, 0, 0);
        } else {
            PostMessageW(main_raw as HWND, WM_SYNC_STATUS, 0, 0);
        }
    });
}

unsafe fn compute_toolbar_layout(app: &mut AppUi, client_w: i32) {
    let (grid_mode, board_pinned, all_col) = {
        let d = app.data.lock().unwrap();
        (d.grid_mode, d.board_pinned, d.all_collapsed())
    };
    let sync_lbl = app.sync_status_text.lock().map(|s| s.clone()).unwrap_or_else(|_| "Local".into());

    app.toolbar_btns.clear();
    let y1 = 8;
    let y2 = TOOLBAR_H - 8;
    let mut x = 10;

    // + New Note
    app.toolbar_btns.push(ToolbarBtn {
        rect: RECT { left: x, top: y1, right: x + 68, bottom: y2 },
        label: "+ Mới".to_string(),
        action: ToolbarAction::NewNote,
        active: false,
        accent: true,
    });
    x += 76;

    // Grid mode pills: 2x2 | 3x2 | 2x3 | 3x3 | 1xN
    for mode in GridMode::ALL {
        let w = 38;
        app.toolbar_btns.push(ToolbarBtn {
            rect: RECT { left: x, top: y1, right: x + w, bottom: y2 },
            label: mode.short_label().to_string(),
            action: ToolbarAction::Grid(mode),
            active: mode == grid_mode,
            accent: false,
        });
        x += w + 3;
    }

    // Scope filter toggle: Tất cả -> ⇄ Sync -> Riêng
    x += 4;
    let scope_w = 58;
    app.toolbar_btns.push(ToolbarBtn {
        rect: RECT { left: x, top: y1, right: x + scope_w, bottom: y2 },
        label: app.filter_scope.label().to_string(),
        action: ToolbarAction::CycleScope,
        active: app.filter_scope != NoteFilterScope::All,
        accent: false,
    });
    x += scope_w + 4;

    // Right-side controls laid out from right to left
    let mut rx = client_w - 10;
    let help_w = 28;
    app.toolbar_btns.push(ToolbarBtn {
        rect: RECT { left: rx - help_w, top: y1, right: rx, bottom: y2 },
        label: "?".to_string(),
        action: ToolbarAction::Help,
        active: false,
        accent: false,
    });
    rx -= help_w + 5;

    let sync_w = 92;
    app.toolbar_btns.push(ToolbarBtn {
        rect: RECT { left: rx - sync_w, top: y1, right: rx, bottom: y2 },
        label: sync_lbl,
        action: ToolbarAction::SyncMenu,
        active: false,
        accent: false,
    });
    rx -= sync_w + 5;

    let col_w = 70;
    app.toolbar_btns.push(ToolbarBtn {
        rect: RECT { left: rx - col_w, top: y1, right: rx, bottom: y2 },
        label: if all_col { "Mở hết".into() } else { "Thu gọn".into() },
        action: ToolbarAction::CollapseAll,
        active: all_col,
        accent: false,
    });
    rx -= col_w + 5;

    let pin_w = 54;
    app.toolbar_btns.push(ToolbarBtn {
        rect: RECT { left: rx - pin_w, top: y1, right: rx, bottom: y2 },
        label: if board_pinned { "★ Pin".into() } else { "Pin".into() },
        action: ToolbarAction::PinBoard,
        active: board_pinned,
        accent: false,
    });
    rx -= pin_w + 8;

    // Search box fills remaining middle space
    let search_x = x + 4;
    let search_w = (rx - search_x).max(76);
    MoveWindow(app.search_hwnd, search_x, y1 + 1, search_w, y2 - y1 - 2, 1);
}

unsafe fn rebuild_cards_and_layout(app: &mut AppUi) {
    if app.in_layout {
        return;
    }
    app.in_layout = true;
    let mut main_rc: RECT = zeroed();
    GetClientRect(app.main_hwnd, &mut main_rc);
    let cw = (main_rc.right - main_rc.left).max(400);
    let ch = (main_rc.bottom - main_rc.top).max(240);

    compute_toolbar_layout(app, cw);
    let vp_h = (ch - TOOLBAR_H).max(100);
    MoveWindow(app.viewport_hwnd, 0, TOOLBAR_H, cw, vp_h, 1);

    // Gather visible note snapshots filtered by search query + Local/Sync scope
    let (mode, visible_notes) = {
        let d = app.data.lock().unwrap();
        let ids = d.filtered_note_ids_with_scope(&app.search_query, app.filter_scope);
        let mut list = Vec::with_capacity(ids.len());
        for id in ids {
            if let Some(n) = d.find_note(&id) {
                list.push(n.clone());
            }
        }
        (d.grid_mode, list)
    };

    // Account for vertical scrollbar width cleanly
    let mut vp_rc: RECT = zeroed();
    GetClientRect(app.viewport_hwnd, &mut vp_rc);
    let vp_w = (vp_rc.right - vp_rc.left).max(240);

    let pairs: Vec<(&stickyboard_core::model::Note, bool)> = visible_notes.iter().map(|n| (n, false)).collect();
    let grid = compute_grid_layout(&pairs, mode, vp_w, vp_h, CARD_PAD, CARD_GAP, CARD_COLLAPSED_H);

    app.content_h = grid.content_height;
    let max_scroll = (app.content_h - vp_h).max(0);
    if app.scroll_y > max_scroll {
        app.scroll_y = max_scroll;
    }
    if app.scroll_y < 0 {
        app.scroll_y = 0;
    }

    let si = SCROLLINFO {
        cbSize: size_of::<SCROLLINFO>() as u32,
        fMask: SIF_RANGE | SIF_PAGE | SIF_POS,
        nMin: 0,
        nMax: app.content_h.max(vp_h),
        nPage: vp_h as u32,
        nPos: app.scroll_y,
        nTrackPos: 0,
    };
    SetScrollInfo(app.viewport_hwnd, SB_VERT, &si, 1);

    let visible_set: HashSet<String> = visible_notes.iter().map(|n| n.id.clone()).collect();

    // Destroy widgets for notes no longer visible / deleted
    let stale_ids: Vec<String> = app
        .card_widgets
        .keys()
        .filter(|id| !visible_set.contains(*id))
        .cloned()
        .collect();
    for id in stale_ids {
        if let Some(w) = app.card_widgets.remove(&id) {
            app.edit_lookup.remove(&(w.title_hwnd as isize));
            app.edit_lookup.remove(&(w.body_hwnd as isize));
            DestroyWindow(w.title_hwnd);
            DestroyWindow(w.body_hwnd);
        }
    }

    let edit_cls = to_wide("EDIT");
    app.card_hits.clear();
    app.suppress_edit_events = true;

    for (note, layout) in visible_notes.iter().zip(grid.cards.iter()) {
        let entry = app.card_widgets.entry(note.id.clone()).or_insert_with(|| {
            let t_hwnd = CreateWindowExW(
                0,
                edit_cls.as_ptr(),
                null(),
                WS_CHILD | WS_VISIBLE | ES_LEFT | ES_AUTOHSCROLL,
                0,
                0,
                100,
                22,
                app.viewport_hwnd,
                null_mut(),
                app.hinst,
                null_mut(),
            );
            let b_hwnd = CreateWindowExW(
                0,
                edit_cls.as_ptr(),
                null(),
                WS_CHILD | WS_VISIBLE | WS_VSCROLL | ES_LEFT | ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN,
                0,
                0,
                100,
                100,
                app.viewport_hwnd,
                null_mut(),
                app.hinst,
                null_mut(),
            );
            SendMessageW(t_hwnd, WM_SETFONT, app.font_bold as WPARAM, 0);
            SendMessageW(b_hwnd, WM_SETFONT, app.font_body as WPARAM, 0);
            SendMessageW(b_hwnd, EM_SETMARGINS, EC_LEFTMARGIN | EC_RIGHTMARGIN, ((8i32 << 16) | 8) as LPARAM);
            app.edit_lookup.insert(t_hwnd as isize, (note.id.clone(), true));
            app.edit_lookup.insert(b_hwnd as isize, (note.id.clone(), false));
            CardWidgets { title_hwnd: t_hwnd, body_hwnd: b_hwnd }
        });

        // Sync text into EDIT controls only if text differs (avoids resetting caret while typing!)
        if get_window_text_string(entry.title_hwnd) != note.title {
            set_window_text_str(entry.title_hwnd, &note.title);
        }
        if get_window_text_string(entry.body_hwnd) != note.body {
            set_window_text_str(entry.body_hwnd, &note.body);
        }

        let cy = layout.y - app.scroll_y;
        let card_rect = RECT { left: layout.x, top: cy, right: layout.x + layout.w, bottom: cy + layout.h };
        let header_rect = RECT { left: layout.x, top: cy, right: layout.x + layout.w, bottom: cy + CARD_HEADER_H };

        // 6 header action buttons right-aligned inside header: Pin, Sync/Local, Collapse, Color, Popout, Delete
        let btn_w = 22;
        let btn_h = 22;
        let btn_y = cy + (CARD_HEADER_H - btn_h) / 2;
        let actions = [
            CardAction::Pin,
            CardAction::ToggleSync,
            CardAction::Collapse,
            CardAction::Color,
            CardAction::Popout,
            CardAction::Delete,
        ];
        let mut btns_rects: [(RECT, CardAction); 6] = [(RECT { left: 0, top: 0, right: 0, bottom: 0 }, CardAction::Pin); 6];
        let mut bx = card_rect.right - 5;
        for idx in (0..6).rev() {
            let r = RECT { left: bx - btn_w, top: btn_y, right: bx, bottom: btn_y + btn_h };
            btns_rects[idx] = (r, actions[idx]);
            bx -= btn_w + 2;
        }

        let title_x = card_rect.left + 8;
        let title_w = (bx - title_x - 4).max(40);
        MoveWindow(entry.title_hwnd, title_x, cy + 7, title_w, 20, 1);
        ShowWindow(entry.title_hwnd, SW_SHOW);

        if layout.collapsed {
            // Compact collapsed view: keep Title + 1-2 preview lines visible cleanly
            let preview_h = (layout.h - CARD_HEADER_H - 4).max(34);
            MoveWindow(
                entry.body_hwnd,
                card_rect.left + 2,
                cy + CARD_HEADER_H + 2,
                (layout.w - 4).max(40),
                preview_h,
                1,
            );
            ShowWindow(entry.body_hwnd, SW_SHOW);
        } else {
            let body_h = (layout.h - CARD_HEADER_H - 6).max(20);
            MoveWindow(
                entry.body_hwnd,
                card_rect.left + 2,
                cy + CARD_HEADER_H + 3,
                (layout.w - 4).max(40),
                body_h,
                1,
            );
            ShowWindow(entry.body_hwnd, SW_SHOW);
        }

        app.card_hits.push(CardHitRects {
            note_id: note.id.clone(),
            card_rect,
            header_rect,
            buttons: btns_rects,
        });
    }

    app.suppress_edit_events = false;
    app.in_layout = false;
    update_window_title(app);
    InvalidateRect(app.main_hwnd, null(), 0);
    InvalidateRect(app.viewport_hwnd, null(), 0);
}

unsafe fn create_new_note(app: &mut AppUi) {
    app.last_color_idx = (app.last_color_idx + 1) % 6; // rotate light pastels by default
    let sync_default = app.filter_scope != NoteFilterScope::LocalOnly;
    let new_id = {
        let mut d = app.data.lock().unwrap();
        d.add_note(app.last_color_idx, sync_default)
    };
    app.scroll_y = 0;
    rebuild_cards_and_layout(app);
    if let Some(w) = app.card_widgets.get(&new_id) {
        SetFocus(w.title_hwnd);
        SendMessageW(w.title_hwnd, EM_SETSEL, 0, -1);
    }
    schedule_autosave(app);
}

unsafe fn toggle_note_sync(app: &mut AppUi, note_id: &str) {
    {
        let mut d = app.data.lock().unwrap();
        if let Some(n) = d.find_note_mut(note_id) {
            n.sync_enabled = !n.sync_enabled;
            n.updated_at_ms = now_unix_ms().max(n.updated_at_ms + 1);
        }
    }
    rebuild_cards_and_layout(app);
    schedule_autosave(app);
}

/// Interactive popup checklist allowing user to tick/untick exactly which notes sync across PC / Laptop / 13R!
unsafe fn show_sync_selector_menu(app: &mut AppUi) {
    let menu = CreatePopupMenu();
    if menu.is_null() {
        return;
    }
    let (role, active_notes) = {
        let d = app.data.lock().unwrap();
        let list: Vec<(String, String, bool)> = d
            .notes
            .iter()
            .filter(|n| !n.deleted)
            .take(30)
            .map(|n| (n.id.clone(), n.title.clone(), n.sync_enabled))
            .collect();
        (d.sync.role, list)
    };
    let add = |flags: u32, id: usize, text: &str| {
        let w = to_wide(text);
        AppendMenuW(menu, flags, id, w.as_ptr());
    };

    add(MF_STRING | MF_GRAYED, 0, "Chọn Notes để đồng bộ (✓ = Đồng bộ, bỏ chọn = Riêng máy này)");
    add(MF_SEPARATOR, 0, "");
    for (idx, (_id, title, synced)) in active_notes.iter().enumerate() {
        let short_t: String = if title.chars().count() > 36 {
            format!("{}...", title.chars().take(36).collect::<String>())
        } else if title.is_empty() {
            "(Không tiêu đề)".to_string()
        } else {
            title.clone()
        };
        let suffix = if *synced { "  [⇄ Sync]" } else { "  [Riêng]" };
        let flags = MF_STRING | if *synced { MF_CHECKED } else { 0 };
        add(flags, IDM_SYNC_NOTE_BASE + idx, &format!("{}{}", short_t, suffix));
    }
    add(MF_SEPARATOR, 0, "");
    add(MF_STRING, IDM_SYNC_ALL_ON, "Bật đồng bộ TẤT CẢ notes");
    add(MF_STRING, IDM_SYNC_ALL_OFF, "Chuyển TẤT CẢ sang Riêng máy này");
    add(MF_SEPARATOR, 0, "");
    if role == SyncRole::Client {
        add(MF_STRING, IDM_SYNC_NOW_CMD, "↻ Đồng bộ ngay (LAN / Tailscale)");
    }
    add(MF_STRING, IDM_SYNC_INFO_CMD, "Xem thông tin Sync Server / Client");

    let mut pt: POINT = zeroed();
    GetCursorPos(&mut pt);
    SetForegroundWindow(app.main_hwnd);
    let cmd = TrackPopupMenu(menu, TPM_RIGHTBUTTON | TPM_RETURNCMD, pt.x, pt.y, 0, app.main_hwnd, null()) as usize;
    PostMessageW(app.main_hwnd, WM_NULL, 0, 0);
    DestroyMenu(menu);

    match cmd {
        IDM_SYNC_NOW_CMD => trigger_client_sync(app),
        IDM_SYNC_INFO_CMD => show_help_dialog(app),
        IDM_SYNC_ALL_ON | IDM_SYNC_ALL_OFF => {
            let target = cmd == IDM_SYNC_ALL_ON;
            let now = now_unix_ms();
            {
                let mut d = app.data.lock().unwrap();
                for n in &mut d.notes {
                    if !n.deleted && n.sync_enabled != target {
                        n.sync_enabled = target;
                        n.updated_at_ms = now.max(n.updated_at_ms + 1);
                    }
                }
            }
            rebuild_cards_and_layout(app);
            schedule_autosave(app);
        }
        x if x >= IDM_SYNC_NOTE_BASE && x < IDM_SYNC_NOTE_BASE + active_notes.len() => {
            let note_id = &active_notes[x - IDM_SYNC_NOTE_BASE].0;
            toggle_note_sync(app, note_id);
        }
        _ => {}
    }
}

unsafe fn show_color_menu_for_note(app: &mut AppUi, owner: HWND, note_id: &str) {
    let cur_rgb = {
        let d = app.data.lock().unwrap();
        d.find_note(note_id).map(|n| n.color_rgb).unwrap_or(PRESETS[0].rgb)
    };
    let menu = CreatePopupMenu();
    if menu.is_null() {
        return;
    }
    for (i, p) in PRESETS.iter().enumerate() {
        let flags = MF_STRING | if p.rgb == cur_rgb { MF_CHECKED } else { 0 };
        let lbl = to_wide(&format!("{} ({})", p.name_vi, p.name_en));
        AppendMenuW(menu, flags, IDM_COLOR_BASE + i, lbl.as_ptr());
    }
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    let custom_lbl = to_wide("Chọn màu tùy chỉnh (RGB)...");
    AppendMenuW(menu, MF_STRING, IDM_COLOR_CUSTOM, custom_lbl.as_ptr());

    let mut pt: POINT = zeroed();
    GetCursorPos(&mut pt);
    let cmd = TrackPopupMenu(menu, TPM_RIGHTBUTTON | TPM_RETURNCMD, pt.x, pt.y, 0, owner, null()) as usize;
    DestroyMenu(menu);

    let chosen = if cmd >= IDM_COLOR_BASE && cmd < IDM_COLOR_BASE + PRESETS.len() {
        Some(PRESETS[cmd - IDM_COLOR_BASE].rgb)
    } else if cmd == IDM_COLOR_CUSTOM {
        pick_custom_color(owner, cur_rgb)
    } else {
        None
    };

    if let Some(rgb) = chosen {
        {
            let mut d = app.data.lock().unwrap();
            if let Some(n) = d.find_note_mut(note_id) {
                n.color_rgb = rgb;
                n.updated_at_ms = now_unix_ms().max(n.updated_at_ms + 1);
            }
        }
        refresh_popout_if_open(app, note_id);
        rebuild_cards_and_layout(app);
        schedule_autosave(app);
    }
}

unsafe fn reopen_saved_popouts(app: &mut AppUi) {
    let ids: Vec<String> = {
        let d = app.data.lock().unwrap();
        d.notes.iter().filter(|n| !n.deleted && n.popped_out).map(|n| n.id.clone()).collect()
    };
    for id in ids {
        open_popout_for_note(app, &id);
    }
}

unsafe fn open_popout_for_note(app: &mut AppUi, note_id: &str) {
    if let Some(pw) = app.popouts.get(note_id) {
        if IsWindow(pw.hwnd) != 0 {
            ShowWindow(pw.hwnd, SW_SHOW);
            SetForegroundWindow(pw.hwnd);
            return;
        }
    }
    let note = {
        let mut d = app.data.lock().unwrap();
        if let Some(n) = d.find_note_mut(note_id) {
            n.popped_out = true;
            n.clone()
        } else {
            return;
        }
    };

    let cls = to_wide("StickyBoardLite_Popout");
    let title = to_wide(&note.title);
    let h = if note.collapsed { POPOUT_COLLAPSED_H } else { note.popout.h.max(160) };
    let hwnd = CreateWindowExW(
        WS_EX_TOOLWINDOW,
        cls.as_ptr(),
        title.as_ptr(),
        WS_POPUP | WS_THICKFRAME | WS_CLIPCHILDREN,
        note.popout.x,
        note.popout.y,
        note.popout.w.max(220),
        h,
        null_mut(),
        null_mut(),
        app.hinst,
        null_mut(),
    );
    if hwnd.is_null() {
        return;
    }

    let edit_cls = to_wide("EDIT");
    let t_hwnd = CreateWindowExW(
        0,
        edit_cls.as_ptr(),
        null(),
        WS_CHILD | WS_VISIBLE | ES_LEFT | ES_AUTOHSCROLL,
        8,
        7,
        140,
        20,
        hwnd,
        null_mut(),
        app.hinst,
        null_mut(),
    );
    let b_hwnd = CreateWindowExW(
        0,
        edit_cls.as_ptr(),
        null(),
        WS_CHILD | WS_VISIBLE | WS_VSCROLL | ES_LEFT | ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN,
        4,
        POPOUT_HEADER_H + 2,
        200,
        140,
        hwnd,
        null_mut(),
        app.hinst,
        null_mut(),
    );
    SendMessageW(t_hwnd, WM_SETFONT, app.font_bold as WPARAM, 0);
    SendMessageW(b_hwnd, WM_SETFONT, app.font_body as WPARAM, 0);
    SendMessageW(b_hwnd, EM_SETMARGINS, EC_LEFTMARGIN | EC_RIGHTMARGIN, ((8i32 << 16) | 8) as LPARAM);

    app.suppress_edit_events = true;
    set_window_text_str(t_hwnd, &note.title);
    set_window_text_str(b_hwnd, &note.body);
    app.suppress_edit_events = false;

    app.popout_edit_lookup.insert(t_hwnd as isize, (note_id.to_string(), true));
    app.popout_edit_lookup.insert(b_hwnd as isize, (note_id.to_string(), false));

    let pw = PopoutWindow {
        hwnd,
        title_hwnd: t_hwnd,
        body_hwnd: b_hwnd,
        note_id: note_id.to_string(),
        buttons: [(RECT { left: 0, top: 0, right: 0, bottom: 0 }, PopoutAction::Pin); 4],
    };
    app.popouts.insert(note_id.to_string(), pw);
    SetWindowLongPtrW(hwnd, GWLP_USERDATA, 1);

    layout_popout(app, note_id);
    SetWindowPos(
        hwnd,
        if note.pinned { HWND_TOPMOST } else { HWND_NOTOPMOST },
        0,
        0,
        0,
        0,
        SWP_NOMOVE | SWP_NOSIZE,
    );
    ShowWindow(hwnd, SW_SHOW);
    UpdateWindow(hwnd);
    schedule_autosave(app);
}

unsafe fn layout_popout(app: &mut AppUi, note_id: &str) {
    let collapsed = {
        let d = app.data.lock().unwrap();
        d.find_note(note_id).map(|n| n.collapsed).unwrap_or(false)
    };
    if let Some(pw) = app.popouts.get_mut(note_id) {
        let mut rc: RECT = zeroed();
        GetClientRect(pw.hwnd, &mut rc);
        let cw = (rc.right - rc.left).max(180);
        let ch = (rc.bottom - rc.top).max(POPOUT_HEADER_H);

        let btn_w = 24;
        let btn_h = 22;
        let btn_y = (POPOUT_HEADER_H - btn_h) / 2;
        let acts = [PopoutAction::Pin, PopoutAction::Collapse, PopoutAction::Color, PopoutAction::Dock];
        let mut bx = cw - 6;
        for idx in (0..4).rev() {
            pw.buttons[idx] = (RECT { left: bx - btn_w, top: btn_y, right: bx, bottom: btn_y + btn_h }, acts[idx]);
            bx -= btn_w + 3;
        }
        MoveWindow(pw.title_hwnd, 8, 7, (bx - 12).max(40), 20, 1);
        let body_h = if collapsed {
            (ch - POPOUT_HEADER_H - 4).max(34)
        } else {
            (ch - POPOUT_HEADER_H - 5).max(20)
        };
        MoveWindow(pw.body_hwnd, 2, POPOUT_HEADER_H + 3, (cw - 4).max(40), body_h, 1);
        ShowWindow(pw.body_hwnd, SW_SHOW);
        InvalidateRect(pw.hwnd, null(), 0);
    }
}

unsafe fn refresh_popout_if_open(app: &mut AppUi, note_id: &str) {
    let note_opt = {
        let d = app.data.lock().unwrap();
        d.find_note(note_id).cloned()
    };
    let Some(note) = note_opt else {
        if let Some(pw) = app.popouts.remove(note_id) {
            app.popout_edit_lookup.remove(&(pw.title_hwnd as isize));
            app.popout_edit_lookup.remove(&(pw.body_hwnd as isize));
            DestroyWindow(pw.hwnd);
        }
        return;
    };
    if let Some(pw) = app.popouts.get(note_id) {
        let hwnd = pw.hwnd;
        let t_hwnd = pw.title_hwnd;
        let b_hwnd = pw.body_hwnd;
        app.suppress_edit_events = true;
        if get_window_text_string(t_hwnd) != note.title {
            set_window_text_str(t_hwnd, &note.title);
        }
        if get_window_text_string(b_hwnd) != note.body {
            set_window_text_str(b_hwnd, &note.body);
        }
        app.suppress_edit_events = false;

        let mut wr: RECT = zeroed();
        GetWindowRect(hwnd, &mut wr);
        let cur_w = (wr.right - wr.left).max(220);
        let target_h = if note.collapsed { POPOUT_COLLAPSED_H } else { note.popout.h.max(160) };
        SetWindowPos(
            hwnd,
            if note.pinned { HWND_TOPMOST } else { HWND_NOTOPMOST },
            wr.left,
            wr.top,
            cur_w,
            target_h,
            SWP_NOACTIVATE,
        );
        layout_popout(app, note_id);
        InvalidateRect(t_hwnd, null(), 1);
        InvalidateRect(b_hwnd, null(), 1);
    }
}

unsafe fn toggle_note_pin(app: &mut AppUi, note_id: &str) {
    {
        let mut d = app.data.lock().unwrap();
        if let Some(n) = d.find_note_mut(note_id) {
            n.pinned = !n.pinned;
            n.updated_at_ms = now_unix_ms().max(n.updated_at_ms + 1);
        }
        d.sort_notes();
    }
    refresh_popout_if_open(app, note_id);
    rebuild_cards_and_layout(app);
    schedule_autosave(app);
}

unsafe fn toggle_note_collapse(app: &mut AppUi, note_id: &str) {
    // Save current expanded height before collapsing popout
    if let Some(pw) = app.popouts.get(note_id) {
        let mut wr: RECT = zeroed();
        if GetWindowRect(pw.hwnd, &mut wr) != 0 {
            let mut d = app.data.lock().unwrap();
            if let Some(n) = d.find_note_mut(note_id) {
                if !n.collapsed && (wr.bottom - wr.top) > POPOUT_HEADER_H + 40 {
                    n.popout.h = wr.bottom - wr.top;
                }
            }
        }
    }
    {
        let mut d = app.data.lock().unwrap();
        if let Some(n) = d.find_note_mut(note_id) {
            n.collapsed = !n.collapsed;
            n.updated_at_ms = now_unix_ms().max(n.updated_at_ms + 1);
        }
    }
    refresh_popout_if_open(app, note_id);
    rebuild_cards_and_layout(app);
    schedule_autosave(app);
}

unsafe fn show_help_dialog(app: &AppUi) {
    let (role, port, urls, path_str) = {
        let d = app.data.lock().unwrap();
        (
            d.sync.role,
            d.sync.listen_port,
            d.sync.server_urls.join(", "),
            app.save_path.display().to_string(),
        )
    };
    let sync_info = match role {
        SyncRole::Off => "Chế độ Sync: Local Offline".to_string(),
        SyncRole::Server => format!("Chế độ Sync: SERVER cổng {} (LAN + Tailscale)", port),
        SyncRole::Client => format!("Chế độ Sync: CLIENT -> {}", urls),
    };
    let text = format!(
        "StickyBoard-Lite v0.1.0 — Sticky Notes linh hoạt (Rust Win32)\r\n\
        {}\r\nDữ liệu: {}\r\n\r\n\
        • Đổi lưới nhanh: 2x2 | 3x2 (màn ngang) | 2x3 (màn dọc) | 3x3 | 1xN\r\n\
        • [P] / ★: Ghim note lên đầu bảng + nổi trên cùng (Always on Top)\r\n\
        • [-] / [+]: Thu gọn note còn tiêu đề + 1-2 dòng xem trước (hoặc click đúp tiêu đề)\r\n\
        • [C]: Đổi 10 màu có sẵn hoặc chọn màu RGB tùy ý\r\n\
        • [^]: Tách nổi note thành cửa sổ dính riêng trên Desktop\r\n\
        • Phím tắt:\r\n\
          - Win + Alt + N : Ẩn / Hiện bảng StickyBoard-Lite từ mọi nơi\r\n\
          - Ctrl + N      : Tạo note mới\r\n\
          - Ctrl + F      : Tìm kiếm nhanh ghi chú\r\n\
          - Ctrl + S      : Lưu & đồng bộ ngay\r\n\
          - Ctrl + A      : Chọn toàn bộ nội dung đang sửa\r\n\r\n\
        Bấm nút X ở góc trên sẽ ẩn xuống System Tray (chạy nền ~3-5 MB RAM).",
        sync_info, path_str
    );
    show_info_box(app.main_hwnd, "StickyBoard-Lite — Hướng dẫn sử dụng", &text);
}

unsafe fn show_tray_menu(app: &mut AppUi) {
    let menu = CreatePopupMenu();
    if menu.is_null() {
        return;
    }
    let (cur_mode, sync_role) = {
        let d = app.data.lock().unwrap();
        (d.grid_mode, d.sync.role)
    };
    let add = |flags: u32, id: usize, text: &str| {
        let w = to_wide(text);
        AppendMenuW(menu, flags, id, w.as_ptr());
    };
    add(MF_STRING | MF_GRAYED, 0, "StickyBoard-Lite v0.1.0");
    add(MF_SEPARATOR, 0, "");
    add(MF_STRING, IDM_TRAY_SHOW, "Mở / Ẩn bảng (Win+Alt+N)");
    add(MF_STRING, IDM_TRAY_NEW, "+ Tạo ghi chú mới");
    if sync_role == SyncRole::Client {
        add(MF_STRING, IDM_TRAY_SYNC, "Đồng bộ ngay (LAN / Tailscale)");
    }
    add(MF_SEPARATOR, 0, "");
    for (i, m) in GridMode::ALL.iter().enumerate() {
        let f = MF_STRING | if *m == cur_mode { MF_CHECKED } else { 0 };
        add(f, IDM_TRAY_GRID_BASE + i, m.menu_label());
    }
    add(MF_SEPARATOR, 0, "");
    add(MF_STRING, IDM_TRAY_OPEN_DIR, "Mở thư mục dữ liệu (notes.json)");
    let auto_f = MF_STRING | if is_autostart_enabled() { MF_CHECKED } else { 0 };
    add(auto_f, IDM_TRAY_AUTOSTART, "Khởi động cùng Windows");
    add(MF_STRING, IDM_TRAY_HELP, "Hướng dẫn & Trạng thái Sync");
    add(MF_SEPARATOR, 0, "");
    add(MF_STRING, IDM_TRAY_EXIT, "Thoát hẳn StickyBoard-Lite");

    let mut pt: POINT = zeroed();
    GetCursorPos(&mut pt);
    SetForegroundWindow(app.main_hwnd);
    let cmd = TrackPopupMenu(menu, TPM_RIGHTBUTTON | TPM_RETURNCMD, pt.x, pt.y, 0, app.main_hwnd, null()) as usize;
    PostMessageW(app.main_hwnd, WM_NULL, 0, 0);
    DestroyMenu(menu);

    match cmd {
        IDM_TRAY_SHOW => {
            if IsWindowVisible(app.main_hwnd) != 0 {
                ShowWindow(app.main_hwnd, SW_HIDE);
            } else {
                ShowWindow(app.main_hwnd, SW_RESTORE);
                ShowWindow(app.main_hwnd, SW_SHOW);
                SetForegroundWindow(app.main_hwnd);
            }
        }
        IDM_TRAY_NEW => {
            ShowWindow(app.main_hwnd, SW_SHOW);
            SetForegroundWindow(app.main_hwnd);
            create_new_note(app);
        }
        IDM_TRAY_SYNC => trigger_client_sync(app),
        IDM_TRAY_OPEN_DIR => {
            if let Some(dir) = app.save_path.parent() {
                open_shell_path(&dir.display().to_string());
            }
        }
        IDM_TRAY_AUTOSTART => {
            let cur = is_autostart_enabled();
            set_autostart(!cur);
        }
        IDM_TRAY_HELP => show_help_dialog(app),
        IDM_TRAY_EXIT => {
            app.quitting = true;
            flush_save_now(app);
            let p_hwnds: Vec<HWND> = app.popouts.values().map(|p| p.hwnd).collect();
            for h in p_hwnds {
                DestroyWindow(h);
            }
            DestroyWindow(app.main_hwnd);
        }
        x if x >= IDM_TRAY_GRID_BASE && x < IDM_TRAY_GRID_BASE + GridMode::ALL.len() => {
            let m = GridMode::ALL[x - IDM_TRAY_GRID_BASE];
            app.data.lock().unwrap().grid_mode = m;
            rebuild_cards_and_layout(app);
            schedule_autosave(app);
        }
        _ => {}
    }
}

unsafe extern "system" fn main_wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let mut handled_tb = false;
    with_app(|a| {
        if a.wm_taskbar_created != 0 && msg == a.wm_taskbar_created {
            add_tray_icon(a);
            handled_tb = true;
        }
    });
    if handled_tb {
        return 0;
    }

    match msg {
        WM_GETMINMAXINFO => {
            let mmi = lparam as *mut windows_sys::Win32::UI::WindowsAndMessaging::MINMAXINFO;
            if !mmi.is_null() {
                (*mmi).ptMinTrackSize.x = 540;
                (*mmi).ptMinTrackSize.y = 380;
            }
            return 0;
        }
        WM_ERASEBKGND => return 1,
        WM_SIZE => {
            with_app(|a| rebuild_cards_and_layout(a));
            return 0;
        }
        WM_EXITSIZEMOVE => {
            with_app(|a| schedule_autosave(a));
            return 0;
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            with_app(|a| {
                let mut rc: RECT = zeroed();
                GetClientRect(hwnd, &mut rc);
                let tb_rc = RECT { left: 0, top: 0, right: rc.right, bottom: TOOLBAR_H };
                let bg = a.brushes.get_rgb(0x1E293B);
                FillRect(hdc, &tb_rc, bg);

                let sep_rc = RECT { left: 0, top: TOOLBAR_H - 1, right: rc.right, bottom: TOOLBAR_H };
                FillRect(hdc, &sep_rc, a.brushes.get_rgb(0x334155));

                let old_font = SelectObject(hdc, a.font_small as _);
                SetBkMode(hdc, TRANSPARENT as i32);

                for btn in &a.toolbar_btns {
                    let fill_rgb = if btn.accent {
                        0x0078D4
                    } else if btn.active {
                        if matches!(btn.action, ToolbarAction::PinBoard) { 0xD97706 } else { 0x0284C7 }
                    } else {
                        0x334155
                    };
                    let br = a.brushes.get_rgb(fill_rgb);
                    let pen = CreatePen(PS_SOLID, 1, to_colorref(if btn.active || btn.accent { 0x38BDF8 } else { 0x475569 }));
                    let ob = SelectObject(hdc, br as _);
                    let op = SelectObject(hdc, pen as _);
                    Rectangle(hdc, btn.rect.left, btn.rect.top, btn.rect.right, btn.rect.bottom);
                    SelectObject(hdc, ob);
                    SelectObject(hdc, op);
                    DeleteObject(pen as _);

                    SetTextColor(hdc, to_colorref(0xF8FAFC));
                    let mut tr = btn.rect;
                    let wlbl = to_wide(&btn.label);
                    DrawTextW(hdc, wlbl.as_ptr(), (wlbl.len() - 1) as i32, &mut tr, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
                }
                SelectObject(hdc, old_font);
            });
            EndPaint(hwnd, &ps);
            return 0;
        }
        WM_LBUTTONUP => {
            let x = loword(lparam) as i32;
            let y = hiword(lparam) as i32;
            let mut clicked: Option<ToolbarAction> = None;
            with_app(|a| {
                for btn in &a.toolbar_btns {
                    if rect_contains(&btn.rect, x, y) {
                        clicked = Some(btn.action);
                        break;
                    }
                }
            });
            if let Some(act) = clicked {
                with_app(|a| match act {
                    ToolbarAction::NewNote => create_new_note(a),
                    ToolbarAction::Grid(m) => {
                        a.data.lock().unwrap().grid_mode = m;
                        rebuild_cards_and_layout(a);
                        schedule_autosave(a);
                    }
                    ToolbarAction::CycleScope => {
                        a.filter_scope = a.filter_scope.next();
                        a.scroll_y = 0;
                        rebuild_cards_and_layout(a);
                    }
                    ToolbarAction::PinBoard => {
                        let new_pin = {
                            let mut d = a.data.lock().unwrap();
                            d.board_pinned = !d.board_pinned;
                            d.board_pinned
                        };
                        apply_board_topmost(a, new_pin);
                        rebuild_cards_and_layout(a);
                        schedule_autosave(a);
                    }
                    ToolbarAction::CollapseAll => {
                        {
                            let mut d = a.data.lock().unwrap();
                            let target = !d.all_collapsed();
                            d.set_all_collapsed(target);
                        }
                        let pop_ids: Vec<String> = a.popouts.keys().cloned().collect();
                        for pid in pop_ids {
                            refresh_popout_if_open(a, &pid);
                        }
                        rebuild_cards_and_layout(a);
                        schedule_autosave(a);
                    }
                    ToolbarAction::SyncMenu => show_sync_selector_menu(a),
                    ToolbarAction::Help => show_help_dialog(a),
                });
            }
            return 0;
        }
        WM_COMMAND => {
            let code = hiword_w(wparam) as u32;
            let id = loword_w(wparam) as isize;
            if id == ID_SEARCH_EDIT && code == EN_CHANGE {
                with_app(|a| {
                    a.search_query = get_window_text_string(a.search_hwnd);
                    a.scroll_y = 0;
                    rebuild_cards_and_layout(a);
                });
                return 0;
            }
        }
        WM_CTLCOLOREDIT => {
            if lparam as HWND == with_app(|a| a.search_hwnd).unwrap_or(null_mut()) {
                let hdc = wparam as *mut c_void;
                SetBkColor(hdc, to_colorref(0x0F172A));
                SetTextColor(hdc, to_colorref(0xF8FAFC));
                if let Some(br) = with_app(|a| a.brushes.get_rgb(0x0F172A)) {
                    return br as LRESULT;
                }
            }
        }
        WM_TIMER => {
            if wparam == TIMER_AUTOSAVE {
                with_app(|a| {
                    flush_save_now(a);
                    trigger_client_sync(a);
                });
                return 0;
            } else if wparam == TIMER_CLIENT_POLL {
                with_app(|a| trigger_client_sync(a));
                return 0;
            }
        }
        WM_SYNC_UPDATED => {
            with_app(|a| {
                let pop_ids: Vec<String> = a.popouts.keys().cloned().collect();
                for pid in pop_ids {
                    refresh_popout_if_open(a, &pid);
                }
                rebuild_cards_and_layout(a);
            });
            return 0;
        }
        WM_SYNC_STATUS => {
            with_app(|a| {
                let mut rc: RECT = zeroed();
                GetClientRect(a.main_hwnd, &mut rc);
                compute_toolbar_layout(a, rc.right - rc.left);
                update_window_title(a);
                InvalidateRect(a.main_hwnd, null(), 0);
            });
            return 0;
        }
        WM_HOTKEY => {
            if wparam as i32 == HK_TOGGLE_BOARD {
                with_app(|a| {
                    if IsWindowVisible(a.main_hwnd) != 0 && IsIconic(a.main_hwnd) == 0 {
                        ShowWindow(a.main_hwnd, SW_HIDE);
                    } else {
                        ShowWindow(a.main_hwnd, SW_RESTORE);
                        ShowWindow(a.main_hwnd, SW_SHOW);
                        SetForegroundWindow(a.main_hwnd);
                    }
                });
                return 0;
            }
        }
        WM_TRAYICON => {
            let ev = (lparam & 0xFFFF) as u32;
            if ev == WM_LBUTTONUP {
                with_app(|a| {
                    ShowWindow(a.main_hwnd, SW_RESTORE);
                    ShowWindow(a.main_hwnd, SW_SHOW);
                    SetForegroundWindow(a.main_hwnd);
                });
            } else if ev == WM_RBUTTONUP {
                with_app(|a| show_tray_menu(a));
            }
            return 0;
        }
        WM_CLOSE => {
            let mut should_destroy = false;
            with_app(|a| {
                flush_save_now(a);
                if a.quitting {
                    should_destroy = true;
                } else {
                    ShowWindow(a.main_hwnd, SW_HIDE);
                }
            });
            if !should_destroy {
                return 0;
            }
        }
        WM_DESTROY => {
            let mut nid: NOTIFYICONDATAW = zeroed();
            nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = hwnd;
            nid.uID = 1;
            Shell_NotifyIconW(NIM_DELETE, &mut nid);
            PostQuitMessage(0);
            return 0;
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

unsafe extern "system" fn viewport_wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            with_app(|a| {
                let mut rc: RECT = zeroed();
                GetClientRect(hwnd, &mut rc);
                FillRect(hdc, &rc, a.brushes.get_rgb(0x0F172A));

                let old_font = SelectObject(hdc, a.font_small as _);
                SetBkMode(hdc, TRANSPARENT as i32);

                let d = a.data.lock().unwrap().clone();
                if a.card_hits.is_empty() {
                    SetTextColor(hdc, to_colorref(0x94A3B8));
                    let mut tr = rc;
                    let empty_msg = to_wide("Chưa có ghi chú phù hợp — bấm [+ Mới] hoặc Ctrl+N để tạo");
                    DrawTextW(hdc, empty_msg.as_ptr(), (empty_msg.len() - 1) as i32, &mut tr, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                }

                for hit in &a.card_hits {
                    let Some(note) = d.find_note(&hit.note_id) else { continue };
                    let bg = note.color_rgb;
                    let hdr = header_rgb(bg);
                    let brd = border_rgb(bg, note.pinned);
                    let txt = text_rgb(bg);
                    let muted = muted_text_rgb(bg);

                    // Card body & border
                    let body_br = a.brushes.get_rgb(bg);
                    let pen = CreatePen(PS_SOLID, if note.pinned { 2 } else { 1 }, to_colorref(brd));
                    let ob = SelectObject(hdc, body_br as _);
                    let op = SelectObject(hdc, pen as _);
                    Rectangle(hdc, hit.card_rect.left, hit.card_rect.top, hit.card_rect.right, hit.card_rect.bottom);
                    SelectObject(hdc, ob);
                    SelectObject(hdc, op);
                    DeleteObject(pen as _);

                    // Header strip
                    let hdr_inner = RECT {
                        left: hit.header_rect.left + 1,
                        top: hit.header_rect.top + 1,
                        right: hit.header_rect.right - 1,
                        bottom: hit.header_rect.bottom,
                    };
                    FillRect(hdc, &hdr_inner, a.brushes.get_rgb(hdr));

                    // Draw 6 mini action buttons
                    for (br_rc, act) in &hit.buttons {
                        let (lbl, pill_bg, lbl_col) = match act {
                            CardAction::Pin => {
                                if note.pinned {
                                    ("★", Some(0xD97706u32), 0xFFFFFFu32)
                                } else {
                                    ("P", None, muted)
                                }
                            }
                            CardAction::ToggleSync => {
                                if note.sync_enabled {
                                    ("⇄", Some(0x0284C7u32), 0xFFFFFFu32)
                                } else {
                                    ("L", None, muted)
                                }
                            }
                            CardAction::Collapse => (if note.collapsed { "+" } else { "–" }, None, txt),
                            CardAction::Color => ("C", None, txt),
                            CardAction::Popout => (if note.popped_out { "■" } else { "↗" }, None, txt),
                            CardAction::Delete => ("×", None, muted),
                        };
                        if let Some(p_rgb) = pill_bg {
                            FillRect(hdc, br_rc, a.brushes.get_rgb(p_rgb));
                        } else {
                            let subtle = if is_dark(bg) { 0x334155 } else { border_rgb(bg, false) };
                            let bp = CreatePen(PS_SOLID, 1, to_colorref(subtle));
                            let ob2 = SelectObject(hdc, a.brushes.get_rgb(hdr) as _);
                            let op2 = SelectObject(hdc, bp as _);
                            Rectangle(hdc, br_rc.left, br_rc.top, br_rc.right, br_rc.bottom);
                            SelectObject(hdc, ob2);
                            SelectObject(hdc, op2);
                            DeleteObject(bp as _);
                        }
                        SetTextColor(hdc, to_colorref(lbl_col));
                        let mut tr = *br_rc;
                        let w = to_wide(lbl);
                        DrawTextW(hdc, w.as_ptr(), (w.len() - 1) as i32, &mut tr, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                    }
                }
                SelectObject(hdc, old_font);
            });
            EndPaint(hwnd, &ps);
            return 0;
        }
        WM_CTLCOLOREDIT => {
            let edit_hwnd = lparam as HWND;
            let hdc = wparam as *mut c_void;
            let mut result_br: Option<LRESULT> = None;
            with_app(|a| {
                if let Some((note_id, is_title)) = a.edit_lookup.get(&(edit_hwnd as isize)).cloned() {
                    let color_rgb = a.data.lock().unwrap().find_note(&note_id).map(|n| n.color_rgb).unwrap_or(PRESETS[0].rgb);
                    let bg = if is_title { header_rgb(color_rgb) } else { color_rgb };
                    let fg = text_rgb(color_rgb);
                    SetBkColor(hdc, to_colorref(bg) as COLORREF);
                    SetTextColor(hdc, to_colorref(fg) as COLORREF);
                    result_br = Some(a.brushes.get_rgb(bg) as LRESULT);
                }
            });
            if let Some(r) = result_br {
                return r;
            }
        }
        WM_COMMAND => {
            let code = hiword_w(wparam) as u32;
            if code == EN_CHANGE {
                let edit_hwnd = lparam as HWND;
                with_app(|a| {
                    if a.suppress_edit_events {
                        return;
                    }
                    if let Some((note_id, is_title)) = a.edit_lookup.get(&(edit_hwnd as isize)).cloned() {
                        let txt = get_window_text_string(edit_hwnd);
                        {
                            let mut d = a.data.lock().unwrap();
                            if let Some(n) = d.find_note_mut(&note_id) {
                                if is_title {
                                    n.title = txt;
                                } else {
                                    n.body = txt;
                                }
                                n.updated_at_ms = now_unix_ms().max(n.updated_at_ms + 1);
                            }
                        }
                        refresh_popout_if_open(a, &note_id);
                        schedule_autosave(a);
                    }
                });
                return 0;
            }
        }
        WM_LBUTTONUP => {
            let x = loword(lparam) as i32;
            let y = hiword(lparam) as i32;
            let mut found: Option<(String, CardAction)> = None;
            with_app(|a| {
                for hit in &a.card_hits {
                    for (r, act) in &hit.buttons {
                        if rect_contains(r, x, y) {
                            found = Some((hit.note_id.clone(), *act));
                            break;
                        }
                    }
                    if found.is_some() {
                        break;
                    }
                }
            });
            if let Some((note_id, act)) = found {
                with_app(|a| match act {
                    CardAction::Pin => toggle_note_pin(a, &note_id),
                    CardAction::ToggleSync => toggle_note_sync(a, &note_id),
                    CardAction::Collapse => toggle_note_collapse(a, &note_id),
                    CardAction::Color => {
                        let owner = a.main_hwnd;
                        show_color_menu_for_note(a, owner, &note_id);
                    }
                    CardAction::Popout => open_popout_for_note(a, &note_id),
                    CardAction::Delete => {
                        let needs_confirm = {
                            let d = a.data.lock().unwrap();
                            d.find_note(&note_id).map(|n| !n.body.trim().is_empty()).unwrap_or(false)
                        };
                        if !needs_confirm || show_confirm_box(a.main_hwnd, "Xóa ghi chú", "Bạn có chắc muốn xóa ghi chú này (sẽ đồng bộ xóa sang các máy khác)?") {
                            a.data.lock().unwrap().soft_delete_note(&note_id);
                            refresh_popout_if_open(a, &note_id);
                            rebuild_cards_and_layout(a);
                            schedule_autosave(a);
                        }
                    }
                });
            }
            return 0;
        }
        WM_LBUTTONDBLCLK => {
            let x = loword(lparam) as i32;
            let y = hiword(lparam) as i32;
            let mut hit_id: Option<String> = None;
            with_app(|a| {
                for hit in &a.card_hits {
                    if rect_contains(&hit.header_rect, x, y) {
                        hit_id = Some(hit.note_id.clone());
                        break;
                    }
                }
            });
            if let Some(id) = hit_id {
                with_app(|a| toggle_note_collapse(a, &id));
            }
            return 0;
        }
        WM_MOUSEWHEEL => {
            let delta = hiword_w(wparam) as i16 as i32;
            with_app(|a| {
                let mut rc: RECT = zeroed();
                GetClientRect(hwnd, &mut rc);
                let vp_h = rc.bottom - rc.top;
                let max_s = (a.content_h - vp_h).max(0);
                a.scroll_y = (a.scroll_y - (delta / 120) * 64).clamp(0, max_s);
                rebuild_cards_and_layout(a);
            });
            return 0;
        }
        WM_VSCROLL => {
            let req = loword_w(wparam) as i32;
            with_app(|a| {
                let mut si: SCROLLINFO = zeroed();
                si.cbSize = size_of::<SCROLLINFO>() as u32;
                si.fMask = SIF_POS | SIF_TRACKPOS | SIF_PAGE | SIF_RANGE;
                GetScrollInfo(hwnd, SB_VERT, &mut si);
                let mut pos = a.scroll_y;
                match req {
                    SB_LINEUP => pos -= 40,
                    SB_LINEDOWN => pos += 40,
                    SB_PAGEUP => pos -= si.nPage as i32,
                    SB_PAGEDOWN => pos += si.nPage as i32,
                    SB_THUMBTRACK => pos = si.nTrackPos,
                    _ => {}
                }
                let max_s = (a.content_h - si.nPage as i32).max(0);
                a.scroll_y = pos.clamp(0, max_s);
                rebuild_cards_and_layout(a);
            });
            return 0;
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

unsafe fn find_popout_note_id(app: &AppUi, hwnd: HWND) -> Option<String> {
    app.popouts.values().find(|p| p.hwnd == hwnd).map(|p| p.note_id.clone())
}

unsafe extern "system" fn popout_wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => return 1,
        WM_NCHITTEST => {
            let def = DefWindowProcW(hwnd, msg, wparam, lparam);
            if def == HTCLIENT as LRESULT {
                let mut pt = POINT { x: loword(lparam) as i32, y: hiword(lparam) as i32 };
                windows_sys::Win32::Graphics::Gdi::ScreenToClient(hwnd, &mut pt);
                if pt.y >= 0 && pt.y < POPOUT_HEADER_H {
                    let mut on_btn = false;
                    with_app(|a| {
                        if let Some(id) = find_popout_note_id(a, hwnd) {
                            if let Some(pw) = a.popouts.get(&id) {
                                for (r, _) in &pw.buttons {
                                    if rect_contains(r, pt.x, pt.y) {
                                        on_btn = true;
                                        break;
                                    }
                                }
                            }
                        }
                    });
                    if !on_btn {
                        return HTCAPTION as LRESULT;
                    }
                }
            }
            return def;
        }
        WM_SIZE => {
            with_app(|a| {
                if let Some(id) = find_popout_note_id(a, hwnd) {
                    layout_popout(a, &id);
                }
            });
            return 0;
        }
        WM_EXITSIZEMOVE => {
            with_app(|a| {
                if let Some(id) = find_popout_note_id(a, hwnd) {
                    let mut wr: RECT = zeroed();
                    if GetWindowRect(hwnd, &mut wr) != 0 {
                        let mut d = a.data.lock().unwrap();
                        if let Some(n) = d.find_note_mut(&id) {
                            n.popout.x = wr.left;
                            n.popout.y = wr.top;
                            n.popout.w = (wr.right - wr.left).max(200);
                            if !n.collapsed {
                                n.popout.h = (wr.bottom - wr.top).max(140);
                            }
                        }
                    }
                    schedule_autosave(a);
                }
            });
            return 0;
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            with_app(|a| {
                let Some(id) = find_popout_note_id(a, hwnd) else { return };
                let Some(note) = a.data.lock().unwrap().find_note(&id).cloned() else { return };
                let mut rc: RECT = zeroed();
                GetClientRect(hwnd, &mut rc);

                let bg = note.color_rgb;
                let hdr = header_rgb(bg);
                let txt = text_rgb(bg);
                let muted = muted_text_rgb(bg);

                FillRect(hdc, &rc, a.brushes.get_rgb(bg));
                let hdr_rc = RECT { left: 0, top: 0, right: rc.right, bottom: POPOUT_HEADER_H };
                FillRect(hdc, &hdr_rc, a.brushes.get_rgb(hdr));

                let old_font = SelectObject(hdc, a.font_small as _);
                SetBkMode(hdc, TRANSPARENT as i32);

                if let Some(pw) = a.popouts.get(&id) {
                    let btns = pw.buttons;
                    for (br_rc, act) in &btns {
                        let (lbl, pill, col) = match act {
                            PopoutAction::Pin => {
                                if note.pinned { ("★", Some(0xD97706u32), 0xFFFFFFu32) } else { ("P", None, muted) }
                            }
                            PopoutAction::Collapse => (if note.collapsed { "+" } else { "–" }, None, txt),
                            PopoutAction::Color => ("C", None, txt),
                            PopoutAction::Dock => ("v", None, muted),
                        };
                        if let Some(p_rgb) = pill {
                            FillRect(hdc, br_rc, a.brushes.get_rgb(p_rgb));
                        }
                        SetTextColor(hdc, to_colorref(col));
                        let mut tr = *br_rc;
                        let w = to_wide(lbl);
                        DrawTextW(hdc, w.as_ptr(), (w.len() - 1) as i32, &mut tr, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                    }
                }
                SelectObject(hdc, old_font);
            });
            EndPaint(hwnd, &ps);
            return 0;
        }
        WM_CTLCOLOREDIT => {
            let edit_hwnd = lparam as HWND;
            let hdc = wparam as *mut c_void;
            let mut result_br: Option<LRESULT> = None;
            with_app(|a| {
                if let Some((note_id, is_title)) = a.popout_edit_lookup.get(&(edit_hwnd as isize)).cloned() {
                    let color_rgb = a.data.lock().unwrap().find_note(&note_id).map(|n| n.color_rgb).unwrap_or(PRESETS[0].rgb);
                    let bg = if is_title { header_rgb(color_rgb) } else { color_rgb };
                    let fg = text_rgb(color_rgb);
                    SetBkColor(hdc, to_colorref(bg) as COLORREF);
                    SetTextColor(hdc, to_colorref(fg) as COLORREF);
                    result_br = Some(a.brushes.get_rgb(bg) as LRESULT);
                }
            });
            if let Some(r) = result_br {
                return r;
            }
        }
        WM_COMMAND => {
            let code = hiword_w(wparam) as u32;
            if code == EN_CHANGE {
                let edit_hwnd = lparam as HWND;
                with_app(|a| {
                    if a.suppress_edit_events {
                        return;
                    }
                    if let Some((note_id, is_title)) = a.popout_edit_lookup.get(&(edit_hwnd as isize)).cloned() {
                        let txt = get_window_text_string(edit_hwnd);
                        {
                            let mut d = a.data.lock().unwrap();
                            if let Some(n) = d.find_note_mut(&note_id) {
                                if is_title { n.title = txt; } else { n.body = txt; }
                                n.updated_at_ms = now_unix_ms().max(n.updated_at_ms + 1);
                            }
                        }
                        rebuild_cards_and_layout(a);
                        schedule_autosave(a);
                    }
                });
                return 0;
            }
        }
        WM_LBUTTONUP => {
            let x = loword(lparam) as i32;
            let y = hiword(lparam) as i32;
            let mut clicked: Option<(String, PopoutAction)> = None;
            with_app(|a| {
                if let Some(id) = find_popout_note_id(a, hwnd) {
                    if let Some(pw) = a.popouts.get(&id) {
                        for (r, act) in &pw.buttons {
                            if rect_contains(r, x, y) {
                                clicked = Some((id, *act));
                                break;
                            }
                        }
                    }
                }
            });
            if let Some((id, act)) = clicked {
                with_app(|a| match act {
                    PopoutAction::Pin => toggle_note_pin(a, &id),
                    PopoutAction::Collapse => toggle_note_collapse(a, &id),
                    PopoutAction::Color => show_color_menu_for_note(a, hwnd, &id),
                    PopoutAction::Dock => {
                        if let Some(n) = a.data.lock().unwrap().find_note_mut(&id) {
                            n.popped_out = false;
                        }
                        if let Some(pw) = a.popouts.remove(&id) {
                            a.popout_edit_lookup.remove(&(pw.title_hwnd as isize));
                            a.popout_edit_lookup.remove(&(pw.body_hwnd as isize));
                            DestroyWindow(pw.hwnd);
                        }
                        rebuild_cards_and_layout(a);
                        schedule_autosave(a);
                    }
                });
            }
            return 0;
        }
        WM_LBUTTONDBLCLK => {
            let y = hiword(lparam) as i32;
            if y < POPOUT_HEADER_H {
                let mut target: Option<String> = None;
                with_app(|a| target = find_popout_note_id(a, hwnd));
                if let Some(id) = target {
                    with_app(|a| toggle_note_collapse(a, &id));
                }
            }
            return 0;
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}
