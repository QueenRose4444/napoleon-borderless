//! Direct3D 9: when the game asks for an exclusive fullscreen device, give it a windowed one on
//! its (already borderless, monitor-sized) window. Nothing is lost on alt-tab, so the game never
//! minimises or stops drawing. The game's back buffer keeps its resolution; D3D scales it to the
//! window when the two differ.
//!
//! The device's vtable lives on the heap, one per device, and something rewrites its Reset and
//! Present entries back to d3d9.dll after CreateDevice returns (seen on frames 0-2, 2026-12-13).
//! So the device hooks are checked once per frame (keep_hooks, from the frame gate on the game's
//! thread) on the device the game itself holds right now, and only an entry that points into
//! d3d9.dll is ever replaced: never another program's hook, so two hooks cannot call each other.

use crate::ffi::{write_ptr, HMODULE};
use crate::sites;
use crate::state::{borderless_fullscreen, cfg, CONVERTED, CONVERT_FAILED, DEVICE_WINDOWED};
use core::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::OnceLock;

/// D3DPRESENT_PARAMETERS (32-bit).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct PresentParams {
    pub back_buffer_width: u32,
    pub back_buffer_height: u32,
    pub back_buffer_format: u32,
    pub back_buffer_count: u32,
    pub multi_sample_type: u32,
    pub multi_sample_quality: u32,
    pub swap_effect: u32,
    pub device_window: isize,
    pub windowed: i32,
    pub enable_auto_depth_stencil: i32,
    pub auto_depth_stencil_format: u32,
    pub flags: u32,
    pub fullscreen_refresh_rate: u32,
    pub presentation_interval: u32,
}
const _: () = assert!(core::mem::size_of::<PresentParams>() == 56);

/// IDirect3D9::CreateDevice; IDirect3DDevice9::Reset, Present, GetSwapChain;
/// IDirect3DSwapChain9::Present, GetPresentParameters; IUnknown::Release.
const VT_CREATE_DEVICE: usize = 16;
const VT_RESET: usize = 16;
const VT_PRESENT: usize = 17;
const VT_GET_SWAP_CHAIN: usize = 14;
const VT_SC_PRESENT: usize = 3;
const VT_SC_GET_PARAMS: usize = 9;
const VT_RELEASE: usize = 2;

const D3DERR_INVALIDCALL: i32 = 0x8876_086Cu32 as i32;
const D3DERR_NOTAVAILABLE: i32 = 0x8876_086Au32 as i32;

type Create9 = unsafe extern "system" fn(u32) -> *mut c_void;
type CreateDevice = unsafe extern "system" fn(*mut c_void, u32, u32, isize, u32, *mut PresentParams, *mut *mut c_void) -> i32;
type Reset = unsafe extern "system" fn(*mut c_void, *mut PresentParams) -> i32;
type Present = unsafe extern "system" fn(*mut c_void, *const c_void, *const c_void, isize, *const c_void) -> i32;
type ScPresent = unsafe extern "system" fn(*mut c_void, *const c_void, *const c_void, isize, *const c_void, u32) -> i32;
type GetSwapChain = unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> i32;
type GetParams = unsafe extern "system" fn(*mut c_void, *mut PresentParams) -> i32;
type Release = unsafe extern "system" fn(*mut c_void) -> u32;

static O_CREATE9: AtomicUsize = AtomicUsize::new(0);
static O_CREATE_DEVICE: AtomicUsize = AtomicUsize::new(0);
/// IDirect3D9's vtable (in d3d9.dll, shared): hooked once; a second one is left alone.
static VT_D3D: AtomicUsize = AtomicUsize::new(0);
static VT_SWAP_CHAIN: AtomicUsize = AtomicUsize::new(0);
static O_SC_PRESENT: AtomicUsize = AtomicUsize::new(0);

const ORIGS: usize = 8;
#[allow(clippy::declare_interior_mutable_const)]
const ZERO: AtomicUsize = AtomicUsize::new(0);

/// One device vtable entry we keep hooked. Each device has its own vtable (on the heap), so the
/// original is kept per vtable: a call is always passed on to its own device's d3d9 function.
struct Slot {
    name: &'static str,
    index: usize,
    vts: [AtomicUsize; ORIGS],
    origs: [AtomicUsize; ORIGS],
    next: AtomicUsize,
    rehooks: AtomicUsize,
    foreign_logged: AtomicBool,
}
impl Slot {
    const fn new(name: &'static str, index: usize) -> Slot {
        Slot { name, index, vts: [ZERO; ORIGS], origs: [ZERO; ORIGS], next: ZERO, rehooks: ZERO, foreign_logged: AtomicBool::new(false) }
    }
    /// Remembers `orig` for vtable `vt` (replacing its old entry, or the oldest one).
    fn remember(&self, vt: usize, orig: usize) {
        for i in 0..ORIGS {
            if self.vts[i].load(Ordering::Relaxed) == vt {
                self.origs[i].store(orig, Ordering::Relaxed);
                return;
            }
        }
        let i = self.next.fetch_add(1, Ordering::Relaxed) % ORIGS;
        self.origs[i].store(orig, Ordering::Relaxed);
        self.vts[i].store(vt, Ordering::Relaxed);
    }
    /// The original for the object's vtable. Our hook is only ever written into a vtable after
    /// remember(), on the same thread, so a match always exists when the hook is called.
    unsafe fn orig_for(&self, obj: *mut c_void) -> usize {
        let vt = *(obj as *const usize);
        for i in 0..ORIGS {
            if self.vts[i].load(Ordering::Relaxed) == vt {
                return self.origs[i].load(Ordering::Relaxed);
            }
        }
        // Not expected; the newest original is the best guess.
        let i = (self.next.load(Ordering::Relaxed) + ORIGS - 1) % ORIGS;
        self.origs[i].load(Ordering::Relaxed)
    }
}
static RESET: Slot = Slot::new("IDirect3DDevice9::Reset", VT_RESET);
static PRESENT: Slot = Slot::new("IDirect3DDevice9::Present (stats)", VT_PRESENT);
/// The last device our CreateDevice hook handed to the game: the only one keep_hooks touches.
static OUR_DEVICE: AtomicUsize = AtomicUsize::new(0);

unsafe fn vtable_slot(obj: *mut c_void, index: usize) -> *mut usize {
    let vt = *(obj as *mut *mut usize);
    vt.add(index)
}

static D3D9_RANGE: OnceLock<(usize, usize)> = OnceLock::new();

/// d3d9.dll's address range in this process (never called under the loader lock).
fn d3d9_range() -> (usize, usize) {
    *D3D9_RANGE.get_or_init(|| unsafe {
        let m = crate::ffi::GetModuleHandleW(crate::ffi::wide("d3d9.dll").as_ptr()) as usize;
        if m == 0 {
            return (0, 0);
        }
        let nt = m + core::ptr::read_unaligned((m + 0x3C) as *const u32) as usize;
        let size = core::ptr::read_unaligned((nt + 24 + 0x38) as *const u32) as usize;
        (m, m + size)
    })
}

fn in_d3d9(p: usize) -> bool {
    let (lo, hi) = d3d9_range();
    p >= lo && p < hi
}

/// Hooks one device vtable entry if it points into d3d9.dll. Returns whether it is ours now.
unsafe fn hook_device_slot(dev: *mut c_void, s: &Slot, ours: usize) -> bool {
    let slot = vtable_slot(dev, s.index);
    let cur = core::ptr::read_volatile(slot);
    if cur == ours {
        return true;
    }
    if in_d3d9(cur) {
        s.remember(*(dev as *const usize), cur);
        if write_ptr(slot, ours) {
            let n = s.rehooks.fetch_add(1, Ordering::Relaxed);
            if n < 5 || n % 1000 == 0 {
                crate::log!("d3d9: {} hooked ({} time{})", s.name, n + 1, if n == 0 { "" } else { "s" });
            }
            return true;
        }
        return false;
    }
    if !s.foreign_logged.swap(true, Ordering::Relaxed) {
        crate::log!("d3d9: {} points into {} ({cur:#x}): left alone", s.name, crate::ffi::module_of(cur));
    }
    false
}

/// Reset is not ours (another program holds it), so a Reset may have changed the mode without
/// us: read the device's real mode and set the flags from it.
unsafe fn sync_flags(dev: *mut c_void) {
    let get_sc: GetSwapChain = core::mem::transmute(*vtable_slot(dev, VT_GET_SWAP_CHAIN));
    let mut sc: *mut c_void = core::ptr::null_mut();
    if get_sc(dev, 0, &mut sc) < 0 || sc.is_null() {
        return;
    }
    let get_params: GetParams = core::mem::transmute(*vtable_slot(sc, VT_SC_GET_PARAMS));
    let mut pp: PresentParams = core::mem::zeroed();
    let ok = get_params(sc, &mut pp) >= 0;
    let release: Release = core::mem::transmute(*vtable_slot(sc, VT_RELEASE));
    release(sc);
    if !ok {
        return;
    }
    DEVICE_WINDOWED.store(pp.windowed != 0, Ordering::Relaxed);
    if pp.windowed == 0 && CONVERTED.load(Ordering::Relaxed) {
        crate::log!("d3d9: the device went exclusive fullscreen without our Reset: borderless off for this session");
        fall_back();
    }
}

/// Once per game frame, on the game's thread (from the frame gate, before it draws). Uses the
/// device the game holds now, so a released device is never touched.
pub fn keep_hooks() {
    let dev = sites::game_device();
    // Only the device our CreateDevice hook saw: never a pointer the game has not set up yet or
    // has already freed, and never anything that is not a d3d9 device.
    if dev == 0 || dev != OUR_DEVICE.load(Ordering::Relaxed) {
        return;
    }
    let dev = dev as *mut c_void;
    unsafe {
        // Always: Reset also records whether the device is windowed (keep_running_minimised).
        if !hook_device_slot(dev, &RESET, reset as *const () as usize) {
            sync_flags(dev);
        }
        if cfg().debug_stats {
            hook_device_slot(dev, &PRESENT, present as *const () as usize);
        }
    }
}

static HELPER_LOGGED: AtomicBool = AtomicBool::new(false);

/// A small windowed device the game makes beside its own (not for drawing the game). A back
/// buffer of 0 means "the window's size", so 0 is not small.
fn is_helper(pp: &PresentParams) -> bool {
    let small = |v: u32| v != 0 && v < 64;
    pp.windowed != 0 && (small(pp.back_buffer_width) || small(pp.back_buffer_height))
}

/// Returns the parameters to pass on: the game's own, or a windowed copy.
fn convert(pp: &PresentParams, what: &str) -> Option<PresentParams> {
    if pp.windowed != 0 {
        CONVERTED.store(false, Ordering::Relaxed);
        DEVICE_WINDOWED.store(true, Ordering::Relaxed);
        crate::log!("d3d9: {what}: windowed {}x{}", pp.back_buffer_width, pp.back_buffer_height);
        return None;
    }
    if !borderless_fullscreen() {
        DEVICE_WINDOWED.store(false, Ordering::Relaxed);
        return None;
    }
    let mut w = *pp;
    w.windowed = 1;
    w.fullscreen_refresh_rate = 0;
    crate::log!(
        "d3d9: {what}: fullscreen {}x{} @{} Hz -> borderless (windowed device)",
        pp.back_buffer_width, pp.back_buffer_height, pp.fullscreen_refresh_rate
    );
    Some(w)
}

/// What D3D may write back into the caller's parameters.
fn copy_back(game: &mut PresentParams, used: &PresentParams) {
    game.back_buffer_width = used.back_buffer_width;
    game.back_buffer_height = used.back_buffer_height;
    game.back_buffer_format = used.back_buffer_format;
    game.back_buffer_count = used.back_buffer_count;
}

/// The driver refused the windowed parameters themselves (not a passing device loss, such as
/// the lock screen, which the game retries and which must not end borderless).
fn refused(hr: i32) -> bool {
    hr == D3DERR_INVALIDCALL || hr == D3DERR_NOTAVAILABLE
}

/// Borderless was refused: the game gets its exclusive fullscreen, and the borderless window
/// fixes (not topmost, stretch, focus answers) stand down for the rest of the session.
fn fall_back() {
    CONVERTED.store(false, Ordering::Relaxed);
    CONVERT_FAILED.store(true, Ordering::Relaxed);
    DEVICE_WINDOWED.store(false, Ordering::Relaxed);
}

#[inline(never)]
unsafe extern "system" fn create_device(
    d3d: *mut c_void, adapter: u32, kind: u32, focus: isize, behaviour: u32, pp: *mut PresentParams,
    out: *mut *mut c_void,
) -> i32 {
    let orig: CreateDevice = core::mem::transmute(O_CREATE_DEVICE.load(Ordering::Relaxed));
    if !pp.is_null() && is_helper(&*pp) {
        // Loading a battle makes a second, 1x1 windowed device next to the game's own (measured).
        // It says nothing about the game's mode: taking it as the game's device turned the
        // borderless answers off, and the battle froze whenever the game was behind.
        if !HELPER_LOGGED.swap(true, Ordering::Relaxed) {
            crate::log!(
                "d3d9: CreateDevice: helper device {}x{} (window {:#x}, focus {:#x}): left alone",
                (*pp).back_buffer_width, (*pp).back_buffer_height, (*pp).device_window, focus
            );
        }
        return orig(d3d, adapter, kind, focus, behaviour, pp, out);
    }
    let conv = if pp.is_null() { None } else { convert(&*pp, "CreateDevice") };
    let hr = match conv {
        Some(mut w) => {
            let hr = orig(d3d, adapter, kind, focus, behaviour, &mut w, out);
            if hr >= 0 {
                copy_back(&mut *pp, &w);
                CONVERTED.store(true, Ordering::Relaxed);
            } else if !refused(hr) {
                crate::log!("d3d9: borderless CreateDevice failed ({hr:#x}), not a refusal: passed to the game");
                return hr;
            } else {
                crate::log!("d3d9: borderless CreateDevice failed ({hr:#x}): using the game's own fullscreen");
                fall_back();
                return orig(d3d, adapter, kind, focus, behaviour, pp, out);
            }
            hr
        }
        None => orig(d3d, adapter, kind, focus, behaviour, pp, out),
    };
    if hr >= 0 && !out.is_null() && !(*out).is_null() {
        let dev = *out;
        OUR_DEVICE.store(dev as usize, Ordering::Relaxed);
        // Hook this device now (a new device has a new vtable); keep_hooks keeps it hooked.
        hook_device_slot(dev, &RESET, reset as *const () as usize);
        if cfg().debug_stats {
            hook_device_slot(dev, &PRESENT, present as *const () as usize);
            // Swap-chain presents too (counted the same way).
            let get_sc: GetSwapChain = core::mem::transmute(*vtable_slot(dev, VT_GET_SWAP_CHAIN));
            let mut sc: *mut c_void = core::ptr::null_mut();
            if get_sc(dev, 0, &mut sc) >= 0 && !sc.is_null() {
                hook_once(sc, VT_SC_PRESENT, sc_present as *const () as usize, &O_SC_PRESENT, &VT_SWAP_CHAIN, "IDirect3DSwapChain9::Present (stats)");
                let release: Release = core::mem::transmute(*vtable_slot(sc, VT_RELEASE));
                release(sc);
            }
            crate::stats::start();
        }
    }
    hr
}

#[inline(never)]
unsafe extern "system" fn reset(dev: *mut c_void, pp: *mut PresentParams) -> i32 {
    let orig: Reset = core::mem::transmute(RESET.orig_for(dev));
    if !pp.is_null() && is_helper(&*pp) {
        return orig(dev, pp); // in case a helper device shares the vtable: not the game's mode
    }
    let conv = if pp.is_null() { None } else { convert(&*pp, "Reset") };
    match conv {
        Some(mut w) => {
            let hr = orig(dev, &mut w);
            if hr >= 0 {
                copy_back(&mut *pp, &w);
                CONVERTED.store(true, Ordering::Relaxed);
                hr
            } else if !refused(hr) {
                hr // e.g. still lost: the game retries, converted again
            } else {
                crate::log!("d3d9: borderless Reset failed ({hr:#x}): using the game's own fullscreen");
                fall_back();
                orig(dev, pp)
            }
        }
        None => orig(dev, pp),
    }
}

/// debug_stats only: counts presented frames.
unsafe extern "system" fn present(dev: *mut c_void, src: *const c_void, dst: *const c_void, wnd: isize, dirty: *const c_void) -> i32 {
    crate::stats::count_present();
    let orig: Present = core::mem::transmute(PRESENT.orig_for(dev));
    orig(dev, src, dst, wnd, dirty)
}

/// debug_stats only: counts frames presented through a swap chain.
unsafe extern "system" fn sc_present(sc: *mut c_void, src: *const c_void, dst: *const c_void, wnd: isize, dirty: *const c_void, flags: u32) -> i32 {
    crate::stats::count_present();
    let orig: ScPresent = core::mem::transmute(O_SC_PRESENT.load(Ordering::Relaxed));
    orig(sc, src, dst, wnd, dirty, flags)
}

/// Swaps one entry of a vtable shared by every object of a class (IDirect3D9, the swap chain),
/// once, and only in the first vtable seen, so an original is never called on the wrong class.
unsafe fn hook_once(obj: *mut c_void, index: usize, hook: usize, orig: &AtomicUsize, vt_seen: &AtomicUsize, what: &str) {
    let vt = *(obj as *const usize);
    match vt_seen.compare_exchange(0, vt, Ordering::Relaxed, Ordering::Relaxed) {
        Ok(_) => {}
        Err(prev) if prev == vt => return,
        Err(prev) => {
            crate::log!("d3d9: {what}: a second vtable ({vt:#x}, first {prev:#x}): not hooked");
            return;
        }
    }
    let slot = vtable_slot(obj, index);
    let cur = core::ptr::read_volatile(slot);
    if cur == hook {
        return;
    }
    orig.store(cur, Ordering::Relaxed);
    if write_ptr(slot, hook) {
        crate::log!("d3d9: {what} hooked");
    } else {
        crate::log!("d3d9: {what}: VirtualProtect FAILED");
    }
}

#[inline(never)]
unsafe extern "system" fn direct3d_create9(sdk: u32) -> *mut c_void {
    let orig: Create9 = core::mem::transmute(O_CREATE9.load(Ordering::Relaxed));
    let d3d = orig(sdk);
    if !d3d.is_null() {
        hook_once(d3d, VT_CREATE_DEVICE, create_device as *const () as usize, &O_CREATE_DEVICE, &VT_D3D, "IDirect3D9::CreateDevice");
    }
    d3d
}

/// Always installed: with borderless off the hooks only note whether each device is windowed
/// (keep_running_minimised needs that) and pass everything through unchanged.
pub unsafe fn install(exe: HMODULE) {
    if !cfg().fullscreen_as_borderless {
        crate::log!("d3d9: fullscreen_as_borderless = false: the game's own fullscreen is used");
    }
    match crate::iat::find_slot(exe, "d3d9.dll", "Direct3DCreate9") {
        Some(p) => O_CREATE9.store(core::ptr::read_volatile(p), Ordering::Relaxed),
        None => {
            crate::log!("d3d9: Direct3DCreate9 not imported");
            return;
        }
    }
    match crate::iat::hook(exe, "d3d9.dll", "Direct3DCreate9", direct3d_create9 as *const () as usize) {
        Ok(_) => crate::log!("hook Direct3DCreate9: ok"),
        Err(e) => crate::log!("hook Direct3DCreate9: FAILED: {e}"),
    }
}
