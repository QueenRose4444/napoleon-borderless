//! The game's own call sites that some fixes answer differently. A hook compares its return address
//! with these, so only that one call in the game changes. Each site is checked at startup against
//! the exact instruction (CALL dword ptr [IAT slot]); after a game update that moves it, the fix is
//! switched off and the log says so, instead of patching the wrong place.
//!
//! Addresses are for Napoleon.exe 2023-05-12 (PE timestamp 1683919231), image base 0x400000.
//! Found by decompiling the exe (Kuna).

use crate::ffi::HMODULE;
use crate::iat;
use std::sync::atomic::{AtomicUsize, Ordering};

pub struct Site {
    pub name: &'static str,
    /// Return address minus image base: the instruction after the 6-byte CALL [slot].
    ret_rva: usize,
    dll: &'static str,
    func: &'static str,
    /// Absolute return address once checked; 0 = not found, fix off.
    pub addr: AtomicUsize,
}

impl Site {
    const fn new(name: &'static str, ret_rva: usize, dll: &'static str, func: &'static str) -> Site {
        Site { name, ret_rva, dll, func, addr: AtomicUsize::new(0) }
    }
    #[inline]
    pub fn is(&self, ret: usize) -> bool {
        let a = self.addr.load(Ordering::Relaxed);
        a != 0 && a == ret
    }
}

/// sub_1188920 (focus handler), fullscreen + focus lost: ShowWindow(hwnd, SW_MINIMIZE).
pub static MINIMISE_ON_FOCUS_LOSS: Site = Site::new("minimise on focus loss", 0xD8_895F, "user32.dll", "ShowWindow");
/// sub_1188920, right after: ChangeDisplaySettingsW(NULL, CDS_RESET).
pub static RESET_DISPLAY_ON_FOCUS_LOSS: Site = Site::new("display reset on focus loss", 0xD8_8978, "user32.dll", "ChangeDisplaySettingsW");
/// sub_1245ff0 (device state check), fullscreen only: GetActiveWindow() == game window, else "lost".
pub static DEVICE_CHECK_ACTIVE: Site = Site::new("device check: active window", 0xE4_6012, "user32.dll", "GetActiveWindow");
/// sub_1245ff0, right after: GetFocus() == game window, else "lost".
pub static DEVICE_CHECK_FOCUS: Site = Site::new("device check: focus", 0xE4_6022, "user32.dll", "GetFocus");
/// sub_1188530 (per-frame update + draw): skipped entirely while IsIconic(game window).
pub static FRAME_GATE_ICONIC: Site = Site::new("frame skipped while minimised", 0xD8_85DC, "user32.dll", "IsIconic");

/// sub_121e6a0 (the game's Present), windowed only: no Present while IsIconic(game window).
/// Reached once per updated frame, drawn or not: debug_stats counts it.
pub static PRESENT_ICONIC: Site = Site::new("present skipped while minimised", 0xE1_E6BD, "user32.dll", "IsIconic");

pub static ALL: [&Site; 6] = [
    &MINIMISE_ON_FOCUS_LOSS,
    &RESET_DISPLAY_ON_FOCUS_LOSS,
    &DEVICE_CHECK_ACTIVE,
    &DEVICE_CHECK_FOCUS,
    &FRAME_GATE_ICONIC,
    &PRESENT_ICONIC,
];

/// The game's renderer object is a global (VA 0x182ef6c at base 0x400000); its D3D device is
/// at +0x7b8 and is cleared when the game drops its device. Checked at startup against
/// sub_117d780: `MOV ESI, [0x182ef6c]` at 0x117d792 and `CMP dword [ESI+0x7b8], 0` at 0x117d79f.
const RENDERER_GLOBAL_RVA: usize = 0x142_EF6C;
const DEVICE_FIELD: usize = 0x7B8;
static RENDERER_GLOBAL: AtomicUsize = AtomicUsize::new(0);

unsafe fn check_renderer(base: HMODULE) {
    let b = base as usize;
    let global = b + RENDERER_GLOBAL_RVA;
    let mov = core::slice::from_raw_parts((b + 0xD7_D792) as *const u8, 6);
    let cmp = core::slice::from_raw_parts((b + 0xD7_D79F) as *const u8, 7);
    let mov_ok = mov[0] == 0x8B && mov[1] == 0x35 && u32::from_le_bytes([mov[2], mov[3], mov[4], mov[5]]) as usize == global;
    let cmp_ok = cmp == [0x83, 0xBE, 0xB8, 0x07, 0x00, 0x00, 0x00];
    if mov_ok && cmp_ok {
        RENDERER_GLOBAL.store(global, Ordering::Relaxed);
        crate::log!("site 'game device': found ({global:#x} + {DEVICE_FIELD:#x})");
    } else {
        crate::log!("site 'game device': not found (bytes {mov:02x?} {cmp:02x?}): Reset upkeep off");
    }
}

/// The D3D device the game holds right now (0 if none, or if the site was not found).
pub fn game_device() -> usize {
    let g = RENDERER_GLOBAL.load(Ordering::Relaxed);
    if g == 0 {
        return 0;
    }
    unsafe {
        let r = core::ptr::read_volatile(g as *const usize);
        if r == 0 {
            return 0;
        }
        core::ptr::read_volatile((r + DEVICE_FIELD) as *const usize)
    }
}

/// Checks every site against the loaded exe. Call before any IAT slot is changed (only the slot's
/// address is compared, so order does not matter, but it keeps the log in one place).
pub unsafe fn check_all(base: HMODULE) {
    check_renderer(base);
    for s in ALL {
        let Some(slot) = iat::slot_addr(base, s.dll, s.func) else {
            crate::log!("site '{}': {} not imported: fix off", s.name, s.func);
            continue;
        };
        let call = base as usize + s.ret_rva - 6;
        let b = core::slice::from_raw_parts(call as *const u8, 6);
        let target = u32::from_le_bytes([b[2], b[3], b[4], b[5]]) as usize;
        if b[0] == 0xFF && b[1] == 0x15 && target == slot {
            s.addr.store(base as usize + s.ret_rva, Ordering::Relaxed);
            crate::log!("site '{}': found at {:#x}", s.name, call);
        } else {
            crate::log!(
                "site '{}': not at {:#x} (bytes {:02x?}): different game version? fix off",
                s.name, call, b
            );
        }
    }
}

/// Per-frame upkeep (Reset hook, borderless windowed) runs from the frame-gate site.
/// Without it, d3d9 drops the Reset hook after a few frames, so a later Reset could go exclusive
/// behind our back: then the game's own fullscreen is used instead. Returns whether upkeep runs.
pub fn per_frame_upkeep_ok() -> bool {
    let gate = FRAME_GATE_ICONIC.addr.load(Ordering::Relaxed) != 0;
    let device = RENDERER_GLOBAL.load(Ordering::Relaxed) != 0;
    if !(gate && device) {
        crate::log!("per-frame upkeep off (frame gate found: {gate}, game device found: {device}): borderless fullscreen and borderless windowed are off; the game's own modes are used");
    }
    gate && device
}
