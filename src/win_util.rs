use stickyboard_core::color::{from_colorref, to_colorref, PRESETS};
use std::collections::HashMap;
use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CreateBitmap, CreateDIBSection, CreateFontW, CreateSolidBrush, DeleteObject, HBITMAP, HBRUSH,
    HFONT, BITMAPINFO, BITMAPINFOHEADER, CLEARTYPE_QUALITY, DEFAULT_CHARSET, DEFAULT_PITCH,
    DIB_RGB_COLORS, FF_SWISS, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS,
};
use windows_sys::Win32::System::LibraryLoader::{GetModuleFileNameW, GetModuleHandleW, GetProcAddress};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_SZ,
};
use windows_sys::Win32::UI::Controls::Dialogs::{ChooseColorW, CC_FULLOPEN, CC_RGBINIT, CHOOSECOLORW};
use windows_sys::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2;
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateIconIndirect, GetWindowTextLengthW, GetWindowTextW, MessageBoxW, SetProcessDPIAware,
    SetWindowTextW, HICON, ICONINFO, IDYES, MB_ICONINFORMATION, MB_ICONQUESTION, MB_OK,
    MB_SETFOREGROUND, MB_YESNO, SW_SHOWNORMAL,
};

pub fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub unsafe fn get_window_text_string(hwnd: HWND) -> String {
    let len = GetWindowTextLengthW(hwnd);
    if len <= 0 {
        return String::new();
    }
    let mut buf = vec![0u16; (len + 1) as usize];
    let got = GetWindowTextW(hwnd, buf.as_mut_ptr(), len + 1);
    if got <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..got as usize])
}

pub unsafe fn set_window_text_str(hwnd: HWND, text: &str) {
    let w = to_wide(text);
    SetWindowTextW(hwnd, w.as_ptr());
}

pub unsafe fn enable_dpi_awareness() {
    let u32_w = to_wide("user32.dll");
    let hmod = GetModuleHandleW(u32_w.as_ptr());
    if !hmod.is_null() {
        let proc = GetProcAddress(hmod, b"SetProcessDpiAwarenessContext\0".as_ptr());
        if let Some(f) = proc {
            let set_ctx: unsafe extern "system" fn(isize) -> BOOL = std::mem::transmute(f);
            if set_ctx(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2 as isize) != 0 {
                return;
            }
        }
    }
    SetProcessDPIAware();
}

pub unsafe fn create_ui_font(height_px: i32, bold: bool) -> HFONT {
    let face = to_wide("Segoe UI");
    CreateFontW(
        -height_px,
        0,
        0,
        0,
        if bold { 700 } else { 400 },
        0,
        0,
        0,
        DEFAULT_CHARSET as u32,
        OUT_DEFAULT_PRECIS as u32,
        CLIP_DEFAULT_PRECIS as u32,
        CLEARTYPE_QUALITY as u32,
        (DEFAULT_PITCH | FF_SWISS) as u32,
        face.as_ptr(),
    )
}

/// Draw a crisp 32x32 sticky-note 2x2 board icon in memory (zero external `.ico` file needed).
pub unsafe fn create_app_icon() -> HICON {
    let size = 32i32;
    let mut bmi: BITMAPINFO = zeroed();
    bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    bmi.bmiHeader.biWidth = size;
    bmi.bmiHeader.biHeight = -size;
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;

    let mut bits: *mut c_void = null_mut();
    let hbm_color: HBITMAP = CreateDIBSection(null_mut(), &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    if !hbm_color.is_null() && !bits.is_null() {
        let pixels = std::slice::from_raw_parts_mut(bits as *mut u32, (size * size) as usize);
        for y in 0..size {
            for x in 0..size {
                let border = x < 2 || x >= size - 2 || y < 2 || y >= size - 2;
                let gap = x == 15 || x == 16 || y == 15 || y == 16;
                let color = if border || gap {
                    0xFF_1E_29_3B // slate dark grid frame
                } else if x < 15 && y < 15 {
                    0xFF_FF_E0_66 // yellow note
                } else if x > 16 && y < 15 {
                    0xFF_74_E3_9A // mint note
                } else if x < 15 && y > 16 {
                    0xFF_6E_C1_FF // sky blue note
                } else {
                    0xFF_FF_9E_C4 // rose note
                };
                pixels[(y * size + x) as usize] = color;
            }
        }
    }
    let hbm_mask: HBITMAP = CreateBitmap(size, size, 1, 1, null());
    let ii = ICONINFO {
        fIcon: 1,
        xHotspot: 0,
        yHotspot: 0,
        hbmMask: hbm_mask,
        hbmColor: hbm_color,
    };
    let icon = CreateIconIndirect(&ii);
    if !hbm_color.is_null() {
        DeleteObject(hbm_color as _);
    }
    if !hbm_mask.is_null() {
        DeleteObject(hbm_mask as _);
    }
    icon
}

/// Native Windows RGB Color Picker (`ChooseColorW`) pre-filled with our 10 curated sticky note presets.
pub unsafe fn pick_custom_color(owner: HWND, current_rgb: u32) -> Option<u32> {
    let mut custom = [0x00FFFFFFu32; 16];
    for (i, p) in PRESETS.iter().enumerate() {
        custom[i] = to_colorref(p.rgb);
    }
    let mut cc: CHOOSECOLORW = zeroed();
    cc.lStructSize = size_of::<CHOOSECOLORW>() as u32;
    cc.hwndOwner = owner;
    cc.rgbResult = to_colorref(current_rgb);
    cc.lpCustColors = custom.as_mut_ptr();
    cc.Flags = CC_FULLOPEN | CC_RGBINIT;
    if ChooseColorW(&mut cc) != 0 {
        Some(from_colorref(cc.rgbResult))
    } else {
        None
    }
}

pub unsafe fn show_info_box(owner: HWND, title: &str, text: &str) {
    let t = to_wide(title);
    let b = to_wide(text);
    MessageBoxW(owner, b.as_ptr(), t.as_ptr(), MB_OK | MB_ICONINFORMATION | MB_SETFOREGROUND);
}

pub unsafe fn show_confirm_box(owner: HWND, title: &str, text: &str) -> bool {
    let t = to_wide(title);
    let b = to_wide(text);
    MessageBoxW(owner, b.as_ptr(), t.as_ptr(), MB_YESNO | MB_ICONQUESTION | MB_SETFOREGROUND) == IDYES
}

pub unsafe fn open_shell_path(path: &str) {
    let verb = to_wide("open");
    let p = to_wide(path);
    ShellExecuteW(null_mut(), verb.as_ptr(), p.as_ptr(), null(), null(), SW_SHOWNORMAL);
}

pub unsafe fn is_autostart_enabled() -> bool {
    let sub = to_wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    let val = to_wide("StickyBoardLite");
    let mut hkey: HKEY = null_mut();
    if RegOpenKeyExW(HKEY_CURRENT_USER, sub.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
        return false;
    }
    let mut cb: u32 = 0;
    let ok = RegQueryValueExW(hkey, val.as_ptr(), null_mut(), null_mut(), null_mut(), &mut cb);
    RegCloseKey(hkey);
    ok == 0 && cb > 0
}

pub unsafe fn set_autostart(enable: bool) {
    let sub = to_wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    let val = to_wide("StickyBoardLite");
    let mut hkey: HKEY = null_mut();
    if RegOpenKeyExW(HKEY_CURRENT_USER, sub.as_ptr(), 0, KEY_WRITE, &mut hkey) != 0 {
        return;
    }
    if enable {
        let mut raw = [0u16; 520];
        let len = GetModuleFileNameW(null_mut(), raw.as_mut_ptr(), 512) as usize;
        if len > 0 && len < 512 {
            let exe = String::from_utf16_lossy(&raw[..len]);
            let cmd = format!("\"{}\" --start-hidden", exe);
            let w = to_wide(&cmd);
            RegSetValueExW(
                hkey,
                val.as_ptr(),
                0,
                REG_SZ,
                w.as_ptr() as *const u8,
                (w.len() * 2) as u32,
            );
        }
    } else {
        RegDeleteValueW(hkey, val.as_ptr());
    }
    RegCloseKey(hkey);
}

/// Reusable cache of Win32 solid GDI brushes keyed by `COLORREF` to prevent handle leaks.
pub struct BrushCache {
    map: HashMap<u32, HBRUSH>,
}

impl BrushCache {
    pub fn new() -> Self {
        Self { map: HashMap::new() }
    }

    pub unsafe fn get_rgb(&mut self, rgb: u32) -> HBRUSH {
        let cref = to_colorref(rgb);
        if let Some(&br) = self.map.get(&cref) {
            return br;
        }
        let br = CreateSolidBrush(cref);
        self.map.insert(cref, br);
        br
    }

    pub unsafe fn clear(&mut self) {
        for (_, br) in self.map.drain() {
            if !br.is_null() {
                DeleteObject(br as _);
            }
        }
    }
}

pub fn rect_contains(r: &RECT, x: i32, y: i32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

pub fn hiword(l: LPARAM) -> i16 {
    ((l >> 16) & 0xFFFF) as i16
}

pub fn loword(l: LPARAM) -> i16 {
    (l & 0xFFFF) as i16
}

pub fn hiword_w(w: WPARAM) -> u16 {
    ((w >> 16) & 0xFFFF) as u16
}

pub fn loword_w(w: WPARAM) -> u16 {
    (w & 0xFFFF) as u16
}
