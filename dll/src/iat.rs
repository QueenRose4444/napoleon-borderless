//! Import-table hooks on Napoleon.exe only: a call the game makes to user32!IsIconic goes to us,
//! calls from every other module (Steam overlay, drivers) are untouched.

use crate::ffi::{write_ptr, HMODULE};

unsafe fn rd32(base: usize, off: usize) -> u32 {
    core::ptr::read_unaligned((base + off) as *const u32)
}

unsafe fn cstr_eq_ignore_case(p: *const u8, want: &str) -> bool {
    let w = want.as_bytes();
    for (i, &b) in w.iter().enumerate() {
        let c = *p.add(i);
        if c.to_ascii_lowercase() != b.to_ascii_lowercase() {
            return false;
        }
    }
    *p.add(w.len()) == 0
}

unsafe fn cstr_eq(p: *const u8, want: &str) -> bool {
    let w = want.as_bytes();
    for (i, &b) in w.iter().enumerate() {
        if *p.add(i) != b {
            return false;
        }
    }
    *p.add(w.len()) == 0
}

/// Finds the IAT slot of `dll!func` in the module at `base`. Returns the slot address.
pub unsafe fn find_slot(base: HMODULE, dll: &str, func: &str) -> Option<*mut usize> {
    let base = base as usize;
    if core::ptr::read_unaligned(base as *const u16) != 0x5A4D {
        return None; // MZ
    }
    let nt = base + rd32(base, 0x3C) as usize;
    if rd32(nt, 0) != 0x0000_4550 {
        return None; // PE\0\0
    }
    // 32-bit optional header: data directory 1 (imports) is at optional header + 0x68.
    let opt = nt + 24;
    let imp_rva = rd32(opt, 0x68) as usize;
    if imp_rva == 0 {
        return None;
    }
    let mut desc = base + imp_rva;
    loop {
        let original_first_thunk = rd32(desc, 0) as usize;
        let name_rva = rd32(desc, 12) as usize;
        let first_thunk = rd32(desc, 16) as usize;
        if name_rva == 0 && first_thunk == 0 {
            return None;
        }
        if cstr_eq_ignore_case((base + name_rva) as *const u8, dll) {
            let names = if original_first_thunk != 0 { original_first_thunk } else { first_thunk };
            let mut i = 0usize;
            loop {
                let entry = rd32(base + names, i * 4) as usize;
                if entry == 0 {
                    break;
                }
                if entry & 0x8000_0000 == 0 && cstr_eq((base + entry + 2) as *const u8, func) {
                    return Some((base + first_thunk + i * 4) as *mut usize);
                }
                i += 1;
            }
        }
        desc += 20;
    }
}

/// Points `dll!func` in the module's import table at `hook`. Returns the original target.
pub unsafe fn hook(base: HMODULE, dll: &str, func: &str, hook: usize) -> Result<usize, String> {
    let slot = find_slot(base, dll, func).ok_or_else(|| format!("{dll}!{func}: not imported"))?;
    let orig = core::ptr::read_volatile(slot);
    // An unresolved slot still holds the name's RVA (below SizeOfImage); a resolved one points
    // into another module, never into the exe itself.
    let base_u = base as usize;
    let size_of_image = rd32(base_u + rd32(base_u, 0x3C) as usize + 24, 0x38) as usize;
    if orig < size_of_image || (orig >= base_u && orig < base_u + size_of_image) || orig == hook {
        return Err(format!("{dll}!{func}: slot not resolved yet ({orig:#x})"));
    }
    if !write_ptr(slot, hook) {
        return Err(format!("{dll}!{func}: VirtualProtect failed"));
    }
    Ok(orig)
}

/// Address of the IAT slot as the game's code sees it (absolute, after relocation).
pub unsafe fn slot_addr(base: HMODULE, dll: &str, func: &str) -> Option<usize> {
    find_slot(base, dll, func).map(|p| p as usize)
}
