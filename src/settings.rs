use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Settings {
    /// How often the process list and Power tab refresh while a window is open.
    pub ui_refresh_secs: f32,
    /// How often the tray wattage refreshes while all windows are closed.
    pub tray_refresh_secs: f32,
    /// Turn the live tray wattage off entirely (zero background work when windows are closed).
    pub tray_enabled: bool,
    /// Also read GPU power for the tray when the PC is on AC power.
    pub tray_include_gpu: bool,
    /// Share of measured draw reserved for display, drives, fans etc. when estimating per-app watts.
    pub system_reserve_pct: f32,
    pub dark_mode: bool,
    pub start_hidden: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            ui_refresh_secs: 2.0,
            tray_refresh_secs: 2.0,
            tray_enabled: true,
            tray_include_gpu: true,
            system_reserve_pct: 40.0,
            dark_mode: true,
            start_hidden: false,
        }
    }
}

impl Settings {
    fn path() -> Option<PathBuf> {
        dirs::config_dir().map(|d| d.join("PowerWatch").join("settings.json"))
    }

    pub fn load() -> Self {
        Self::path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
            .map(Settings::sanitized)
            .unwrap_or_default()
    }

    pub fn save(&self) {
        if let Some(p) = Self::path() {
            if let Some(dir) = p.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            if let Ok(json) = serde_json::to_string_pretty(self) {
                let _ = std::fs::write(p, json);
            }
        }
    }

    pub fn sanitized(mut self) -> Self {
        self.ui_refresh_secs = self.ui_refresh_secs.clamp(0.5, 30.0);
        self.tray_refresh_secs = self.tray_refresh_secs.clamp(0.5, 120.0);
        self.system_reserve_pct = self.system_reserve_pct.clamp(0.0, 95.0);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_clamps() {
        let s = Settings { ui_refresh_secs: 0.0, tray_refresh_secs: 9999.0, system_reserve_pct: 200.0, ..Default::default() }.sanitized();
        assert_eq!(s.ui_refresh_secs, 0.5);
        assert_eq!(s.tray_refresh_secs, 120.0);
        assert_eq!(s.system_reserve_pct, 95.0);
    }

    #[test]
    fn missing_fields_use_defaults() {
        let s: Settings = serde_json::from_str(r#"{"dark_mode": false}"#).unwrap();
        assert!(!s.dark_mode);
        assert_eq!(s.ui_refresh_secs, 2.0);
    }
}
