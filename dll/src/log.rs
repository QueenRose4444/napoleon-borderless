//! napoleon-fixes.log next to the game, rewritten each launch. Off when the ini says log = false.

use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::sync::Mutex;

static LOG: Mutex<Option<File>> = Mutex::new(None);

pub fn open(dir: &Path) {
    if let Ok(f) = File::create(dir.join("napoleon-fixes.log")) {
        *LOG.lock().unwrap_or_else(|e| e.into_inner()) = Some(f);
    }
}

pub fn close() {
    *LOG.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

pub fn line(s: &str) {
    if let Some(f) = LOG.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        let _ = writeln!(f, "{s}");
        let _ = f.flush();
    }
}

#[macro_export]
macro_rules! log {
    ($($t:tt)*) => { $crate::log::line(&format!($($t)*)) };
}
