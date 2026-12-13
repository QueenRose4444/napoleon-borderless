//! The game window, subclassed:
//! - a fullscreen (popup) window always covers its monitor and is never always-on-top, however
//!   the game or D3D moves it (WM_WINDOWPOSCHANGING sees SetWindowPos, MoveWindow and D3D alike);
//! - Windowed mode at the monitor's size loses its frame;
//! - a minimise is hidden from the game so it keeps running;
//! - the mouse is kept inside a borderless game while it is the front window.

use crate::ffi::*;
use crate::hooks::is_fullscreen_style;
use crate::state::{borderless_fullscreen, cfg, keep_running_minimised, GAME_HWND};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};

static ORIG_PROC: AtomicIsize = AtomicIsize::new(0);
static CLIPPED: AtomicBool = AtomicBool::new(false);
/// Set by window messages, done once per frame on the game's thread (window::tick). A message
/// posted to the window does not work: the game's loop does not deliver it (seen 2026-12-13).
static NEED_ENFORCE: AtomicBool = AtomicBool::new(true);
static LOGGED_BORDERLESS: AtomicBool = AtomicBool::new(false);
static LOGGED_UNTOPMOST: AtomicBool = AtomicBool::new(false);
/// A minimise the game was not told about; its matching restore is hidden too.
static HID_MINIMISE: AtomicBool = AtomicBool::new(false);
/// The client size (WM_SIZE lParam) of the last WM_SIZE the game was shown.
static LAST_SIZE: AtomicU32 = AtomicU32::new(0);

const SIZE_RESTORED: usize = 0;
const SIZE_MINIMIZED: usize = 1;


const FRAME_STYLE: u32 = WS_CAPTION | WS_THICKFRAME | WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX;
const FRAME_EXSTYLE: u32 = WS_EX_DLGMODALFRAME | WS_EX_WINDOWEDGE | WS_EX_CLIENTEDGE | WS_EX_STATICEDGE;

pub unsafe fn attach(h: HWND) {
    let prev = SetWindowLongW(h, GWL_WNDPROC, subclass_proc as *const () as usize as i32);
    if prev == 0 {
        crate::log!("window: subclass FAILED: borderless windowed and mouse confine are off");
        return;
    }
    ORIG_PROC.store(prev as isize, Ordering::Relaxed);
    post_enforce(h);
}

unsafe fn post_enforce(_h: HWND) {
    NEED_ENFORCE.store(true, Ordering::Relaxed);
}

/// Once per game frame, on the game's thread (from the frame gate): apply a pending check, after
/// the game's own window changes of the last frame have finished.
pub fn tick() {
    if NEED_ENFORCE.swap(false, Ordering::Relaxed) {
        let h = crate::state::game_hwnd();
        if h != 0 {
            unsafe { enforce(h) };
        }
    }
}

fn window_rect(h: HWND) -> RECT {
    let mut r = RECT::default();
    unsafe { GetWindowRect(h, &mut r) };
    r
}

fn client_rect(h: HWND) -> RECT {
    let mut r = RECT::default();
    unsafe { GetClientRect(h, &mut r) };
    r
}

/// A fullscreen popup about to move or resize: keep it on its whole monitor, not topmost.
unsafe fn fix_fullscreen_pos(h: HWND, wp: &mut WINDOWPOS) {
    if !borderless_fullscreen() || wp.flags & SWP_STATECHANGED != 0 || IsIconic(h) != 0 {
        return;
    }
    if !is_fullscreen_style(GetWindowLongW(h, GWL_STYLE) as u32) {
        return;
    }
    if wp.flags & SWP_NOZORDER == 0 && wp.insert_after == HWND_TOPMOST {
        wp.insert_after = HWND_NOTOPMOST;
    }
    if !cfg().stretch_to_monitor {
        return;
    }
    let m = if wp.flags & SWP_NOMOVE == 0 {
        let (w, hh) = if wp.flags & SWP_NOSIZE == 0 { (wp.cx, wp.cy) } else { (0, 0) };
        monitor_rect_at(wp.x + w / 2, wp.y + hh / 2)
    } else {
        monitor_rect(h)
    };
    if wp.flags & SWP_NOMOVE == 0 {
        (wp.x, wp.y) = (m.left, m.top);
    }
    if wp.flags & SWP_NOSIZE == 0 {
        (wp.cx, wp.cy) = (m.w(), m.h());
    }
}

/// Windowed mode with a window at least as big as its monitor: strip the frame and cover the monitor.
unsafe fn enforce(h: HWND) {
    let c = cfg();
    if c.borderless_windowed && IsIconic(h) == 0 {
        let style = GetWindowLongW(h, GWL_STYLE) as u32;
        if style & WS_CAPTION != 0 && style & WS_MAXIMIZE == 0 {
            let r = window_rect(h);
            let cl = client_rect(h);
            let m = monitor_rect(h);
            // Client area the monitor's size (the game sized the frame around it), or the whole
            // window exactly the monitor's size (switching to windowed in the options sizes the
            // window, frame included, and can put it at an offset such as 8,19: measured). Not
            // "at least": a smaller resolution whose frame makes it bigger stays a framed window.
            if (cl.w() >= m.w() && cl.h() >= m.h()) || (r.w() == m.w() && r.h() == m.h()) {
                SetWindowLongW(h, GWL_STYLE, (style & !FRAME_STYLE) as i32);
                let ex = GetWindowLongW(h, GWL_EXSTYLE) as u32;
                SetWindowLongW(h, GWL_EXSTYLE, (ex & !FRAME_EXSTYLE) as i32);
                SetWindowPos(h, 0, m.left, m.top, m.w(), m.h(), SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_NOOWNERZORDER);
                if !LOGGED_BORDERLESS.swap(true, Ordering::Relaxed) {
                    crate::log!("window: windowed {}x{} covers the monitor {}x{}: made borderless", r.w(), r.h(), m.w(), m.h());
                }
            }
        }
    }
    // Safety net: a borderless fullscreen window must not stay always-on-top (it would cover
    // the monitor while the game is in the background).
    if borderless_fullscreen() && is_fullscreen_style(GetWindowLongW(h, GWL_STYLE) as u32)
        && GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST != 0
    {
        SetWindowPos(h, HWND_NOTOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
        if !LOGGED_UNTOPMOST.swap(true, Ordering::Relaxed) {
            crate::log!("window: was always-on-top: made a normal window");
        }
    }
    update_clip(h);
}

/// The game's own SetWindowPos for its window (hooks.rs). Switching to windowed in the options
/// sets the framed style, sizes the whole window to the chosen resolution with this call, then
/// sizes the new device from the client area (measured: 1904x1041 for 1920x1080). When that
/// window would cover its monitor, take the frame off here, before the game reads the client
/// area, so the device gets the monitor's full size. Returns the (possibly changed) position,
/// size and flags.
pub unsafe fn before_set_window_pos(h: HWND, x: i32, y: i32, cx: i32, cy: i32, f: u32) -> (i32, i32, i32, i32, u32) {
    if !cfg().borderless_windowed || IsIconic(h) != 0 {
        return (x, y, cx, cy, f);
    }
    let style = GetWindowLongW(h, GWL_STYLE) as u32;
    if f & SWP_NOSIZE != 0 {
        // The game follows its resize with a move-only call to the position it worked out for
        // the framed window. A window we made borderless (no caption, not a popup, covering its
        // monitor) stays on its monitor.
        let r = window_rect(h);
        let m = monitor_rect(h);
        if f & SWP_NOMOVE == 0 && style & (WS_CAPTION | WS_POPUP) == 0 && r.w() == m.w() && r.h() == m.h() {
            return (m.left, m.top, cx, cy, f);
        }
        return (x, y, cx, cy, f);
    }
    if style & WS_CAPTION == 0 || style & WS_MAXIMIZE != 0 {
        return (x, y, cx, cy, f);
    }
    let m = if f & SWP_NOMOVE == 0 { monitor_rect_at(x + cx / 2, y + cy / 2) } else { monitor_rect(h) };
    if cx < m.w() || cy < m.h() {
        return (x, y, cx, cy, f);
    }
    SetWindowLongW(h, GWL_STYLE, (style & !FRAME_STYLE) as i32);
    let ex = GetWindowLongW(h, GWL_EXSTYLE) as u32;
    SetWindowLongW(h, GWL_EXSTYLE, (ex & !FRAME_EXSTYLE) as i32);
    if !LOGGED_BORDERLESS.swap(true, Ordering::Relaxed) {
        crate::log!("window: windowed {}x{} covers the monitor {}x{}: made borderless", cx, cy, m.w(), m.h());
    }
    (m.left, m.top, m.w(), m.h(), (f & !SWP_NOMOVE) | SWP_FRAMECHANGED)
}

/// Borderless (no caption), covering its monitor, in front, not minimised.
unsafe fn clip_wanted(h: HWND) -> bool {
    if !cfg().confine_cursor || GetForegroundWindow() != h || IsIconic(h) != 0 {
        return false;
    }
    if GetWindowLongW(h, GWL_STYLE) as u32 & WS_CAPTION != 0 {
        return false;
    }
    let r = window_rect(h);
    let m = monitor_rect(h);
    r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom
}

pub unsafe fn update_clip(h: HWND) {
    if clip_wanted(h) {
        let r = window_rect(h);
        let mut cur = RECT::default();
        GetClipCursor(&mut cur);
        if cur != r {
            ClipCursor(&r);
        }
        CLIPPED.store(true, Ordering::Relaxed);
    } else {
        release_clip();
    }
}

pub fn release_clip() {
    if CLIPPED.swap(false, Ordering::Relaxed) {
        unsafe { ClipCursor(core::ptr::null()) };
    }
}

unsafe extern "system" fn subclass_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_WINDOWPOSCHANGING if lp != 0 => fix_fullscreen_pos(h, &mut *(lp as *mut WINDOWPOS)),
        WM_ACTIVATE => {
            if wp & 0xFFFF == 0 {
                release_clip();
            } else {
                post_enforce(h);
            }
        }
        WM_ACTIVATEAPP if wp == 0 => release_clip(),
        // The engine (sub_1189500) sets its "skip updates" flag on WM_SIZE/SIZE_MINIMIZED and
        // clears it on the restore. To keep running, it never hears of either.
        WM_SIZE if wp == SIZE_MINIMIZED && keep_running_minimised() => {
            release_clip();
            if !HID_MINIMISE.swap(true, Ordering::Relaxed) {
                crate::log!("window: minimised: game keeps running");
            }
            return 0;
        }
        // Restored at the size the game already has: it never knew, so it needs no news.
        WM_SIZE if wp == SIZE_RESTORED && HID_MINIMISE.swap(false, Ordering::Relaxed) && lp as u32 == LAST_SIZE.load(Ordering::Relaxed) => {
            post_enforce(h);
            return 0;
        }
        WM_SIZE => {
            HID_MINIMISE.store(false, Ordering::Relaxed);
            LAST_SIZE.store(lp as u32, Ordering::Relaxed);
        }
        WM_WINDOWPOSCHANGED | WM_STYLECHANGED | WM_DISPLAYCHANGE => post_enforce(h),
        WM_MOUSEMOVE => {
            if cfg().confine_cursor {
                update_clip(h);
            }
        }
        WM_NCDESTROY => {
            release_clip();
            let _ = GAME_HWND.compare_exchange(h, 0, Ordering::Relaxed, Ordering::Relaxed);
        }
        _ => {}
    }
    CallWindowProcW(ORIG_PROC.load(Ordering::Relaxed), h, msg, wp, lp)
}
