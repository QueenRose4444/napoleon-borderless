//! user32 hooks on the game's import table. Each one changes the answer only for the game's own
//! window, and the focus-related ones only at the one call site they are about (see sites.rs).

use crate::ffi::*;
use crate::sites;
use crate::state::{borderless_fullscreen, cfg, converted, game_hwnd, keep_running_minimised, GAME_HWND};
use crate::window;
use core::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering};

static O_IS_ICONIC: AtomicUsize = AtomicUsize::new(0);
static O_GET_ACTIVE: AtomicUsize = AtomicUsize::new(0);
static O_GET_FOCUS: AtomicUsize = AtomicUsize::new(0);
static O_SHOW_WINDOW: AtomicUsize = AtomicUsize::new(0);
static O_CHANGE_DISPLAY: AtomicUsize = AtomicUsize::new(0);
static O_CREATE_WINDOW: AtomicUsize = AtomicUsize::new(0);
static O_SET_WINDOW_POS: AtomicUsize = AtomicUsize::new(0);
static LOGGED_NOTOPMOST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

macro_rules! orig {
    ($slot:ident, $ty:ty) => {
        core::mem::transmute::<usize, $ty>($slot.load(Ordering::Relaxed))
    };
}

/// A stdcall entry point with `$n` arguments that calls `$imp(return_address, args...)`.
/// Each `push [esp + 4n]` copies one stack word (return address last, so it lands first);
/// `$imp` (stdcall, n + 1 arguments) pops its copies, and `ret 4n` pops the caller's arguments.
/// Written in asm because a compiled function may set up its frame after an early branch.
macro_rules! ret_thunk {
    ($thunk:ident, $imp:ident, $n:literal) => {
        #[unsafe(naked)]
        unsafe extern "system" fn $thunk() {
            core::arch::naked_asm!(
                ".rept {count}",
                "push dword ptr [esp + {off}]",
                ".endr",
                "call {imp}",
                "ret {off}",
                count = const $n + 1,
                off = const 4 * $n,
                imp = sym $imp,
            )
        }
    };
}

ret_thunk!(is_iconic, is_iconic_impl, 1);
ret_thunk!(get_active_window, get_active_window_impl, 0);
ret_thunk!(get_focus, get_focus_impl, 0);
ret_thunk!(show_window, show_window_impl, 2);
ret_thunk!(change_display_settings, change_display_settings_impl, 2);

/// The frame gate skips the whole game update while minimised; tell it the window is not.
unsafe extern "system" fn is_iconic_impl(ret: usize, h: HWND) -> BOOL {
    if sites::FRAME_GATE_ICONIC.is(ret) {
        crate::d3d::keep_hooks();
        window::tick();
    }
    if sites::PRESENT_ICONIC.is(ret) && cfg().debug_stats {
        crate::stats::count_frame();
    }
    if h == game_hwnd() && keep_running_minimised() && sites::FRAME_GATE_ICONIC.is(ret) {
        return 0;
    }
    orig!(O_IS_ICONIC, unsafe extern "system" fn(HWND) -> BOOL)(h)
}

/// The fullscreen device check calls the device lost when the game is not the active window.
/// With a borderless device nothing is lost, so answer "the game" there.
unsafe extern "system" fn get_active_window_impl(ret: usize) -> HWND {
    let g = game_hwnd();
    if g != 0 && converted() && sites::DEVICE_CHECK_ACTIVE.is(ret) {
        return g;
    }
    orig!(O_GET_ACTIVE, unsafe extern "system" fn() -> HWND)()
}

unsafe extern "system" fn get_focus_impl(ret: usize) -> HWND {
    let g = game_hwnd();
    if g != 0 && converted() && sites::DEVICE_CHECK_FOCUS.is(ret) {
        return g;
    }
    orig!(O_GET_FOCUS, unsafe extern "system" fn() -> HWND)()
}

/// In fullscreen the game minimises itself when it loses focus. Borderless: stay put.
unsafe extern "system" fn show_window_impl(ret: usize, h: HWND, cmd: i32) -> BOOL {
    if h == game_hwnd() && cmd == SW_MINIMIZE && converted() && sites::MINIMISE_ON_FOCUS_LOSS.is(ret) {
        window::release_clip();
        return 1;
    }
    orig!(O_SHOW_WINDOW, unsafe extern "system" fn(HWND, i32) -> BOOL)(h, cmd)
}

/// ...and then resets the desktop's display mode, which borderless never changed.
unsafe extern "system" fn change_display_settings_impl(ret: usize, mode: *mut c_void, flags: u32) -> i32 {
    if converted() && sites::RESET_DISPLAY_ON_FOCUS_LOSS.is(ret) {
        return DISP_CHANGE_SUCCESSFUL;
    }
    orig!(O_CHANGE_DISPLAY, unsafe extern "system" fn(*mut c_void, u32) -> i32)(mode, flags)
}

pub fn is_fullscreen_style(style: u32) -> bool {
    style & WS_POPUP != 0 && style & WS_CAPTION == 0
}

/// The game makes exactly one window. Remember it, and size a fullscreen one to its monitor.
/// Later moves and resizes (SetWindowPos, MoveWindow, D3D) are handled in the window's
/// WM_WINDOWPOSCHANGING (window.rs), which sees all of them.
#[inline(never)]
unsafe extern "system" fn create_window_ex(
    ex: u32, class: *const u16, name: *const u16, style: u32, mut x: i32, mut y: i32, mut w: i32,
    mut h: i32, parent: HWND, menu: isize, inst: isize, param: *mut c_void,
) -> HWND {
    let c = cfg();
    if game_hwnd() == 0 && borderless_fullscreen() && c.stretch_to_monitor && is_fullscreen_style(style) {
        let m = monitor_rect_at(x + w / 2, y + h / 2);
        crate::log!("window: fullscreen {}x{} at {},{} -> monitor {}x{} at {},{}", w, h, x, y, m.w(), m.h(), m.left, m.top);
        (x, y, w, h) = (m.left, m.top, m.w(), m.h());
    }
    let hwnd = orig!(
        O_CREATE_WINDOW,
        unsafe extern "system" fn(u32, *const u16, *const u16, u32, i32, i32, i32, i32, HWND, isize, isize, *mut c_void) -> HWND
    )(ex, class, name, style, x, y, w, h, parent, menu, inst, param);
    if hwnd != 0 && parent == 0 && GAME_HWND.compare_exchange(0, hwnd, Ordering::Relaxed, Ordering::Relaxed).is_ok() {
        crate::log!("window: game window {:#x}, style {:#x}", hwnd, style);
        window::attach(hwnd);
    }
    hwnd
}

/// The game's window only. Switching to windowed in the options: see window::before_set_window_pos.
/// Switching to fullscreen in the game's options ends in SetWindowPos(HWND_TOPMOST). Changing
/// that in WM_WINDOWPOSCHANGING is not enough (measured: the window came out topmost), so a
/// borderless fullscreen game window is never made always-on-top here, at the call.
unsafe extern "system" fn set_window_pos(h: HWND, mut after: HWND, x: i32, y: i32, cx: i32, cy: i32, f: u32) -> BOOL {
    if h != game_hwnd() || h == 0 {
        return orig!(O_SET_WINDOW_POS, unsafe extern "system" fn(HWND, HWND, i32, i32, i32, i32, u32) -> BOOL)(h, after, x, y, cx, cy, f);
    }
    let (x, y, cx, cy, f) = window::before_set_window_pos(h, x, y, cx, cy, f);
    if after == HWND_TOPMOST && borderless_fullscreen() {
        after = HWND_NOTOPMOST;
        if !LOGGED_NOTOPMOST.swap(true, Ordering::Relaxed) {
            crate::log!("window: game asked for always-on-top: kept a normal window");
        }
    }
    orig!(O_SET_WINDOW_POS, unsafe extern "system" fn(HWND, HWND, i32, i32, i32, i32, u32) -> BOOL)(h, after, x, y, cx, cy, f)
}

/// Installs every user32 hook on the game's import table. Failures are logged and skipped.
pub unsafe fn install(exe: HMODULE) {
    let list: [(&str, usize, &AtomicUsize); 7] = [
        ("IsIconic", is_iconic as *const () as usize, &O_IS_ICONIC),
        ("GetActiveWindow", get_active_window as *const () as usize, &O_GET_ACTIVE),
        ("GetFocus", get_focus as *const () as usize, &O_GET_FOCUS),
        ("ShowWindow", show_window as *const () as usize, &O_SHOW_WINDOW),
        ("ChangeDisplaySettingsW", change_display_settings as *const () as usize, &O_CHANGE_DISPLAY),
        ("CreateWindowExW", create_window_ex as *const () as usize, &O_CREATE_WINDOW),
        ("SetWindowPos", set_window_pos as *const () as usize, &O_SET_WINDOW_POS),
    ];
    for (name, f, slot) in list {
        // Store the original first: the game may call through the slot the moment it changes.
        match crate::iat::find_slot(exe, "user32.dll", name) {
            Some(p) => slot.store(core::ptr::read_volatile(p), Ordering::Relaxed),
            None => {
                crate::log!("hook {name}: not imported");
                continue;
            }
        }
        match crate::iat::hook(exe, "user32.dll", name, f) {
            Ok(_) => crate::log!("hook {name}: ok"),
            Err(e) => crate::log!("hook {name}: FAILED: {e}"),
        }
    }
}
