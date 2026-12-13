//! Loads the built DLL in a process that is not the game and calls DirectInput8Create through it.
//! Checks: the DLL loads, writes its ini and log next to this exe, skips the game fixes, and
//! forwards DirectInput to the system dinput8.dll.
//!   cargo build --release && cargo run --release --example smoke

use core::ffi::c_void;

#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryW(name: *const u16) -> isize;
    fn GetProcAddress(m: isize, name: *const u8) -> *mut c_void;
    fn GetModuleHandleW(name: *const u16) -> isize;
}

#[repr(C)]
struct Guid(u32, u16, u16, [u8; 8]);
// IID_IDirectInput8W {BF798031-483A-4DA2-AA99-5D64ED369700}
const IID_IDIRECTINPUT8W: Guid = Guid(0xBF798031, 0x483A, 0x4DA2, [0xAA, 0x99, 0x5D, 0x64, 0xED, 0x36, 0x97, 0x00]);

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn main() {
    let exe_dir = std::env::current_exe().unwrap().parent().unwrap().to_path_buf();
    let dll = exe_dir.parent().unwrap().join("napoleon_fixes.dll");
    let ini = exe_dir.join("napoleon-fixes.ini");
    let log = exe_dir.join("napoleon-fixes.log");
    let _ = std::fs::remove_file(&ini);
    let _ = std::fs::remove_file(&log);

    let h = unsafe { LoadLibraryW(wide(dll.to_str().unwrap()).as_ptr()) };
    assert!(h != 0, "LoadLibrary failed: {}", dll.display());
    let f = unsafe { GetProcAddress(h, b"DirectInput8Create\0".as_ptr()) };
    assert!(!f.is_null(), "no DirectInput8Create export");
    let f: unsafe extern "system" fn(isize, u32, *const Guid, *mut *mut c_void, *mut c_void) -> i32 =
        unsafe { core::mem::transmute(f) };
    let mut out: *mut c_void = core::ptr::null_mut();
    let hr = unsafe { f(GetModuleHandleW(core::ptr::null()), 0x0800, &IID_IDIRECTINPUT8W, &mut out, core::ptr::null_mut()) };
    println!("DirectInput8Create hr={hr:#x} out={out:?}");
    assert!(hr >= 0 && !out.is_null(), "forwarding failed");
    // Release the interface: vtable slot 2.
    unsafe {
        let vt = *(out as *const *const usize);
        let release: unsafe extern "system" fn(*mut c_void) -> u32 = core::mem::transmute(*vt.add(2));
        release(out);
    }
    let log_text = std::fs::read_to_string(&log).expect("no log written");
    println!("--- log ---\n{log_text}");
    assert!(ini.exists(), "no ini written");
    assert!(log_text.contains("not Napoleon.exe"), "fixes should be skipped outside the game");
    println!("SMOKE OK");
}
