//! napoleon-fixes.ini next to the game: every fix can be turned off. Written with defaults if missing.

use std::path::Path;

#[derive(Clone, Copy, Debug)]
pub struct Config {
    /// The game's Fullscreen mode becomes borderless fullscreen (a window the size of the monitor).
    pub fullscreen_as_borderless: bool,
    /// The game keeps running while its window is minimised.
    pub keep_running_minimised: bool,
    /// In Windowed mode, a window as big as the monitor loses its frame.
    pub borderless_windowed: bool,
    /// A borderless fullscreen game at a lower resolution than the monitor is stretched to fill it.
    pub stretch_to_monitor: bool,
    /// The mouse stays inside the game while it is the front window (edge scrolling on more monitors).
    pub confine_cursor: bool,
    /// Write napoleon-fixes.log next to the game.
    pub log: bool,
    /// Log frames presented every 2 s (for testing).
    pub debug_stats: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            fullscreen_as_borderless: true,
            keep_running_minimised: true,
            borderless_windowed: true,
            stretch_to_monitor: true,
            confine_cursor: true,
            log: true,
            debug_stats: false,
        }
    }
}

pub const DEFAULT_INI: &str = "\
; napoleon-fixes settings. true or false. Changes apply the next time the game starts.

[fixes]
; The game's Fullscreen mode becomes borderless fullscreen: alt-tab no longer minimises the
; game, so a multiplayer battle does not stop for everyone while you are tabbed out.
; false = the game's own (exclusive) fullscreen.
fullscreen_as_borderless = true

; The game keeps running while its window is minimised.
keep_running_minimised = true

; In Windowed mode, pick your monitor's resolution and the window loses its frame
; (borderless fullscreen without touching the Fullscreen setting). Smaller sizes stay normal windows.
borderless_windowed = true

; Borderless fullscreen at a lower resolution than the monitor is stretched to fill the monitor.
stretch_to_monitor = true

; Keep the mouse inside the game while it is the front window, so edge scrolling works with
; more than one monitor. It is let go as soon as you alt-tab.
confine_cursor = true

; Write napoleon-fixes.log next to the game (what was fixed, and anything that failed).
log = true

; Testing only: log how many frames the game draws every 2 seconds.
debug_stats = false
";

fn parse_bool(v: &str) -> Option<bool> {
    match v.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "on" => Some(true),
        "false" | "0" | "no" | "off" => Some(false),
        _ => None,
    }
}

/// Parses ini text over the defaults. Unknown keys and bad values are reported, not fatal.
pub fn parse(text: &str) -> (Config, Vec<String>) {
    let mut c = Config::default();
    let mut warnings = Vec::new();
    for raw in text.lines() {
        let line = raw.split(';').next().unwrap_or("").trim();
        if line.is_empty() || line.starts_with('[') || line.starts_with('#') {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            warnings.push(format!("ignored line: {raw}"));
            continue;
        };
        let k = k.trim().to_ascii_lowercase();
        let Some(b) = parse_bool(v) else {
            warnings.push(format!("{k}: not true/false: {}", v.trim()));
            continue;
        };
        match k.as_str() {
            "fullscreen_as_borderless" => c.fullscreen_as_borderless = b,
            "keep_running_minimised" | "keep_running_minimized" => c.keep_running_minimised = b,
            "borderless_windowed" => c.borderless_windowed = b,
            "stretch_to_monitor" => c.stretch_to_monitor = b,
            "confine_cursor" => c.confine_cursor = b,
            "log" => c.log = b,
            "debug_stats" => c.debug_stats = b,
            _ => warnings.push(format!("unknown setting: {k}")),
        }
    }
    (c, warnings)
}

/// Reads the ini beside the game, creating it with the defaults when it is missing.
pub fn load(dir: &Path) -> (Config, Vec<String>) {
    let path = dir.join("napoleon-fixes.ini");
    match std::fs::read_to_string(&path) {
        Ok(t) => parse(&t),
        Err(_) => {
            let _ = std::fs::write(&path, DEFAULT_INI.replace('\n', "\r\n"));
            (Config::default(), vec!["napoleon-fixes.ini was missing: wrote the defaults".into()])
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_ini_parses_to_defaults() {
        let (c, w) = parse(DEFAULT_INI);
        assert!(w.is_empty(), "{w:?}");
        let d = Config::default();
        assert_eq!(c.fullscreen_as_borderless, d.fullscreen_as_borderless);
        assert_eq!(c.confine_cursor, d.confine_cursor);
    }

    #[test]
    fn shipped_ini_matches_defaults() {
        let shipped = include_str!("../napoleon-fixes.ini").replace("\r\n", "\n");
        assert_eq!(shipped, DEFAULT_INI, "napoleon-fixes.ini differs from DEFAULT_INI");
    }

    #[test]
    fn values_and_warnings() {
        let (c, w) = parse("[fixes]\nconfine_cursor = false ; off\nstretch_to_monitor=No\nfoo=true\nlog=maybe\n");
        assert!(!c.confine_cursor);
        assert!(!c.stretch_to_monitor);
        assert!(c.log);
        assert_eq!(w.len(), 2);
    }
}
