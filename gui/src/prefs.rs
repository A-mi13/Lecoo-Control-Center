//! Window and tray preferences that Rust needs before the webview is up.
//!
//! The frontend keeps every setting in localStorage, but whether to show the
//! window at all has to be known before any page has loaded. So these three are
//! mirrored into a small JSON file next to the app's config.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ShellPrefs {
    pub start_minimized: bool,
    pub close_to_tray: bool,
    pub show_tray_icon: bool,
}

impl Default for ShellPrefs {
    fn default() -> Self {
        Self { start_minimized: false, close_to_tray: true, show_tray_icon: true }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum StartMode {
    Normal,
    /// Hidden, reachable through the tray icon
    Tray,
    /// No tray icon to come back from, so minimize to the taskbar instead
    Taskbar,
}

impl ShellPrefs {
    /// Hiding is only allowed while there is a tray icon to bring the window
    /// back. Without one the app would keep running with no way to reach it.
    pub fn close_hides(&self) -> bool {
        self.close_to_tray && self.show_tray_icon
    }

    pub fn start_mode(&self) -> StartMode {
        match (self.start_minimized, self.show_tray_icon) {
            (false, _) => StartMode::Normal,
            (true, true) => StartMode::Tray,
            (true, false) => StartMode::Taskbar,
        }
    }
}

fn path(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_config_dir().ok().map(|d| d.join("shell-prefs.json"))
}

/// Missing or broken file means defaults: not worth refusing to start over.
fn read(path: &Path) -> ShellPrefs {
    std::fs::read(path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn write(path: &Path, prefs: &ShellPrefs) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, serde_json::to_vec_pretty(prefs)?)
}

pub fn load(app: &AppHandle) -> ShellPrefs {
    path(app).map(|p| read(&p)).unwrap_or_default()
}

pub fn save(app: &AppHandle, prefs: &ShellPrefs) -> Result<(), String> {
    let path = path(app).ok_or("no config directory")?;
    write(&path, prefs).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_never_hides_without_a_tray_icon() {
        let p = ShellPrefs { start_minimized: true, close_to_tray: true, show_tray_icon: false };
        assert!(!p.close_hides());
        assert_eq!(p.start_mode(), StartMode::Taskbar);

        let p = ShellPrefs { show_tray_icon: true, ..p };
        assert!(p.close_hides());
        assert_eq!(p.start_mode(), StartMode::Tray);
    }

    #[test]
    fn survives_a_round_trip_and_a_broken_file() {
        let dir = std::env::temp_dir().join(format!("lecoo-prefs-{}", std::process::id()));
        let file = dir.join("shell-prefs.json");
        assert_eq!(read(&file), ShellPrefs::default());

        let p = ShellPrefs { start_minimized: true, close_to_tray: false, show_tray_icon: true };
        write(&file, &p).unwrap();
        assert_eq!(read(&file), p);

        std::fs::write(&file, b"{ nope").unwrap();
        assert_eq!(read(&file), ShellPrefs::default());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Sent by useStartupSync.ts
    #[test]
    fn accepts_the_frontend_payload() {
        let p: ShellPrefs =
            serde_json::from_str(r#"{"startMinimized":true,"closeToTray":false,"showTrayIcon":true}"#)
                .unwrap();
        assert!(p.start_minimized && !p.close_to_tray && p.show_tray_icon);
    }
}
