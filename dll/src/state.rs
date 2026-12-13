//! Shared state: the settings, the game window, and whether a device was turned borderless.

use crate::config::Config;
use crate::ffi::HWND;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::OnceLock;

pub static CFG: OnceLock<Config> = OnceLock::new();
/// The game's main window (the one CreateWindowExW made for it).
pub static GAME_HWND: AtomicIsize = AtomicIsize::new(0);
/// The game asked for exclusive fullscreen and got a borderless window instead.
pub static CONVERTED: AtomicBool = AtomicBool::new(false);
/// A borderless device could not be made, so the game runs its own exclusive fullscreen:
/// the borderless window fixes stand down.
pub static CONVERT_FAILED: AtomicBool = AtomicBool::new(false);
/// The current D3D device is windowed (borderless counts). True until a device says otherwise.
pub static DEVICE_WINDOWED: AtomicBool = AtomicBool::new(true);

pub fn cfg() -> Config {
    CFG.get().copied().unwrap_or_default()
}

pub fn game_hwnd() -> HWND {
    GAME_HWND.load(Ordering::Relaxed)
}

pub fn converted() -> bool {
    CONVERTED.load(Ordering::Relaxed)
}

/// Fullscreen is (or will be) shown borderless: the setting is on and no device refused it.
pub fn borderless_fullscreen() -> bool {
    cfg().fullscreen_as_borderless && !CONVERT_FAILED.load(Ordering::Relaxed)
}

/// Keeping the game running while minimised only makes sense with a windowed device; an
/// exclusive device is lost while minimised anyway.
pub fn keep_running_minimised() -> bool {
    cfg().keep_running_minimised && DEVICE_WINDOWED.load(Ordering::Relaxed)
}
