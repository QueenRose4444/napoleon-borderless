//! The few Win32 declarations this DLL needs, declared by hand to keep it dependency-free.
#![allow(non_snake_case, clippy::upper_case_acronyms, dead_code)]

use core::ffi::c_void;

pub type HWND = isize;
pub type HMODULE = isize;
pub type HMONITOR = isize;
pub type BOOL = i32;
pub type LRESULT = isize;
pub type WPARAM = usize;
pub type LPARAM = isize;
pub type WNDPROC = unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT;

#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct RECT {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}
impl RECT {
    pub fn w(&self) -> i32 {
        self.right - self.left
    }
    pub fn h(&self) -> i32 {
        self.bottom - self.top
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct POINT {
    pub x: i32,
    pub y: i32,
}

/// WM_WINDOWPOSCHANGING's lParam.
#[repr(C)]
pub struct WINDOWPOS {
    pub hwnd: HWND,
    pub insert_after: HWND,
    pub x: i32,
    pub y: i32,
    pub cx: i32,
    pub cy: i32,
    pub flags: u32,
}

#[repr(C)]
pub struct MONITORINFO {
    pub cb_size: u32,
    pub rc_monitor: RECT,
    pub rc_work: RECT,
    pub flags: u32,
}

pub const GWL_STYLE: i32 = -16;
pub const GWL_EXSTYLE: i32 = -20;
pub const GWL_WNDPROC: i32 = -4;

pub const WS_POPUP: u32 = 0x8000_0000;
pub const WS_VISIBLE: u32 = 0x1000_0000;
pub const WS_MAXIMIZE: u32 = 0x0100_0000;
pub const WS_CAPTION: u32 = 0x00C0_0000;
pub const WS_THICKFRAME: u32 = 0x0004_0000;
pub const WS_SYSMENU: u32 = 0x0008_0000;
pub const WS_MINIMIZEBOX: u32 = 0x0002_0000;
pub const WS_MAXIMIZEBOX: u32 = 0x0001_0000;
pub const WS_EX_DLGMODALFRAME: u32 = 0x0000_0001;
pub const WS_EX_WINDOWEDGE: u32 = 0x0000_0100;
pub const WS_EX_CLIENTEDGE: u32 = 0x0000_0200;
pub const WS_EX_STATICEDGE: u32 = 0x0002_0000;
pub const WS_EX_TOPMOST: u32 = 0x0000_0008;

pub const HWND_TOP: HWND = 0;
pub const HWND_TOPMOST: HWND = -1;
pub const HWND_NOTOPMOST: HWND = -2;

pub const SWP_NOSIZE: u32 = 0x0001;
pub const SWP_NOMOVE: u32 = 0x0002;
pub const SWP_NOZORDER: u32 = 0x0004;
pub const SWP_NOACTIVATE: u32 = 0x0010;
pub const SWP_FRAMECHANGED: u32 = 0x0020;
pub const SWP_NOOWNERZORDER: u32 = 0x0200;
pub const SWP_STATECHANGED: u32 = 0x8000;

pub const SW_MINIMIZE: i32 = 6;

pub const WM_ACTIVATE: u32 = 0x0006;
pub const WM_ACTIVATEAPP: u32 = 0x001C;
pub const WM_WINDOWPOSCHANGING: u32 = 0x0046;
pub const WM_WINDOWPOSCHANGED: u32 = 0x0047;
pub const WM_SIZE: u32 = 0x0005;
pub const WM_STYLECHANGED: u32 = 0x007D;
pub const WM_DISPLAYCHANGE: u32 = 0x007E;
pub const WM_MOUSEMOVE: u32 = 0x0200;
pub const WM_NCDESTROY: u32 = 0x0082;
pub const WM_APP: u32 = 0x8000;

pub const MONITOR_DEFAULTTOPRIMARY: u32 = 1;
pub const MONITOR_DEFAULTTONEAREST: u32 = 2;
pub const DISP_CHANGE_SUCCESSFUL: i32 = 0;
pub const PAGE_READWRITE: u32 = 0x04;

#[link(name = "user32")]
extern "system" {
    pub fn IsIconic(h: HWND) -> BOOL;
    pub fn GetActiveWindow() -> HWND;
    pub fn GetFocus() -> HWND;
    pub fn GetForegroundWindow() -> HWND;
    pub fn ShowWindow(h: HWND, cmd: i32) -> BOOL;
    pub fn ChangeDisplaySettingsW(mode: *mut c_void, flags: u32) -> i32;
    pub fn CreateWindowExW(
        ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32,
        parent: HWND, menu: isize, inst: isize, param: *mut c_void,
    ) -> HWND;
    pub fn SetWindowLongW(h: HWND, i: i32, v: i32) -> i32;
    pub fn GetWindowLongW(h: HWND, i: i32) -> i32;
    pub fn SetWindowPos(h: HWND, after: HWND, x: i32, y: i32, cx: i32, cy: i32, f: u32) -> BOOL;
    pub fn MoveWindow(h: HWND, x: i32, y: i32, w: i32, hgt: i32, repaint: BOOL) -> BOOL;
    pub fn GetWindowRect(h: HWND, r: *mut RECT) -> BOOL;
    pub fn GetClientRect(h: HWND, r: *mut RECT) -> BOOL;
    pub fn GetClipCursor(r: *mut RECT) -> BOOL;
    pub fn ClipCursor(r: *const RECT) -> BOOL;
    pub fn IsWindow(h: HWND) -> BOOL;
    pub fn MonitorFromWindow(h: HWND, f: u32) -> HMONITOR;
    pub fn MonitorFromPoint(pt: POINT, f: u32) -> HMONITOR;
    pub fn GetMonitorInfoW(m: HMONITOR, mi: *mut MONITORINFO) -> BOOL;
    pub fn CallWindowProcW(prev: isize, h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT;
    pub fn PostMessageW(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> BOOL;
}

#[link(name = "kernel32")]
extern "system" {
    pub fn GetModuleHandleW(name: *const u16) -> HMODULE;
    pub fn GetModuleFileNameW(m: HMODULE, buf: *mut u16, n: u32) -> u32;
    pub fn LoadLibraryW(name: *const u16) -> HMODULE;
    pub fn GetProcAddress(m: HMODULE, name: *const u8) -> *mut c_void;
    pub fn GetSystemDirectoryW(buf: *mut u16, n: u32) -> u32;
    pub fn VirtualProtect(addr: *mut c_void, size: usize, new: u32, old: *mut u32) -> BOOL;
    pub fn DisableThreadLibraryCalls(m: HMODULE) -> BOOL;
    pub fn GetModuleHandleExW(flags: u32, addr: *const u16, out: *mut HMODULE) -> BOOL;
}

/// NUL-terminated UTF-16 for a Win32 call.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(core::iter::once(0)).collect()
}

/// Writes one pointer-sized value into memory that may be read-only (an IAT slot, a vtable).
pub unsafe fn write_ptr(slot: *mut usize, value: usize) -> bool {
    let mut old = 0u32;
    if VirtualProtect(slot as *mut c_void, 4, PAGE_READWRITE, &mut old) == 0 {
        return false;
    }
    core::ptr::write_volatile(slot, value);
    let mut tmp = 0u32;
    VirtualProtect(slot as *mut c_void, 4, old, &mut tmp);
    true
}

/// The file name of the module an address is in ("?" if none).
pub fn module_of(addr: usize) -> String {
    unsafe {
        let mut m: HMODULE = 0;
        // FROM_ADDRESS | UNCHANGED_REFCOUNT
        if GetModuleHandleExW(0x4 | 0x2, addr as *const u16, &mut m) == 0 {
            return "?".into();
        }
        let mut buf = [0u16; 260];
        let n = GetModuleFileNameW(m, buf.as_mut_ptr(), buf.len() as u32) as usize;
        let full = String::from_utf16_lossy(&buf[..n]);
        full.rsplit('\\').next().unwrap_or("?").to_string()
    }
}

/// The rectangle of the monitor a window is on (the main monitor if there is no window yet).
pub fn monitor_rect(h: HWND) -> RECT {
    unsafe {
        let mon = if h != 0 && IsWindow(h) != 0 {
            MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST)
        } else {
            MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY)
        };
        let mut mi = MONITORINFO { cb_size: core::mem::size_of::<MONITORINFO>() as u32, rc_monitor: RECT::default(), rc_work: RECT::default(), flags: 0 };
        GetMonitorInfoW(mon, &mut mi);
        mi.rc_monitor
    }
}

/// The monitor containing a point (nearest one if the point is off-screen).
pub fn monitor_rect_at(x: i32, y: i32) -> RECT {
    unsafe {
        let mon = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO { cb_size: core::mem::size_of::<MONITORINFO>() as u32, rc_monitor: RECT::default(), rc_work: RECT::default(), flags: 0 };
        GetMonitorInfoW(mon, &mut mi);
        mi.rc_monitor
    }
}
