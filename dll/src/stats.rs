//! debug_stats = true: count the frames the game presents and log them every 2 s with whether
//! the game is in front and whether it is minimised. Shows from the outside whether the game
//! keeps running while tabbed out or minimised (a stalled game presents nothing).

use crate::ffi::{GetForegroundWindow, IsIconic};
use crate::state::{converted, game_hwnd};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

static PRESENTS: AtomicU32 = AtomicU32::new(0);
/// Windowed only: frames that reached the game's Present step (updated), drawn or skipped.
static FRAMES: AtomicU32 = AtomicU32::new(0);

pub fn count_frame() {
    FRAMES.fetch_add(1, Ordering::Relaxed);
}
static STARTED: AtomicBool = AtomicBool::new(false);

pub fn count_present() {
    PRESENTS.fetch_add(1, Ordering::Relaxed);
}

/// Starts the logging thread once (called after the device exists, never from DllMain).
pub fn start() {
    if STARTED.swap(true, Ordering::Relaxed) {
        return;
    }
    crate::log!("stats: on (frames presented every 2 s)");
    std::thread::spawn(|| loop {
        std::thread::sleep(std::time::Duration::from_secs(2));
        let n = PRESENTS.swap(0, Ordering::Relaxed);
        let f = FRAMES.swap(0, Ordering::Relaxed);
        let h = game_hwnd();
        let (front, minimised) = unsafe { (h != 0 && GetForegroundWindow() == h, h != 0 && IsIconic(h) != 0) };
        crate::log!(
            "stats: {:>4} frames/2s  updated(windowed)={:>4}  front={}  minimised={}  borderless={}",
            n, f, front as u8, minimised as u8, converted() as u8
        );
    });
}
