//! Persistent user settings (monitoring enabled, restore mode) plus the pure menu-action logic
//! shared by the tray UI and the power monitor.

use std::path::PathBuf;

use crate::device::{GuardError, RestoreMode};

/// Restore color presets offered in the tray menu, in display order.
pub const RESTORE_PRESETS: &[(&str, RestoreMode)] = &[
    ("Nativ (Standard)", RestoreMode::Native),
    (
        "Weiß",
        RestoreMode::Static {
            r: 255,
            g: 255,
            b: 255,
        },
    ),
    (
        "Warmweiß",
        RestoreMode::Static {
            r: 255,
            g: 180,
            b: 100,
        },
    ),
    (
        "Blau",
        RestoreMode::Static {
            r: 0,
            g: 90,
            b: 255,
        },
    ),
];

/// User-adjustable settings that survive restarts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    /// When `false` the monitor ignores display and suspend events.
    pub enabled: bool,
    /// Lighting applied when backlights are restored on wake.
    pub restore: RestoreMode,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: true,
            restore: RestoreMode::Native,
        }
    }
}

/// Actions triggered by tray menu entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    /// Switch monitoring on or off.
    ToggleEnabled,
    /// Select a restore mode.
    SetRestore(RestoreMode),
    /// Add or remove the Windows autostart entry.
    ToggleAutostart,
    /// Exit the application.
    Quit,
}

/// Menu id for the enabled toggle.
pub const ID_TOGGLE_ENABLED: &str = "toggle-enabled";
/// Menu id for the autostart toggle.
pub const ID_TOGGLE_AUTOSTART: &str = "toggle-autostart";
/// Menu id for quitting.
pub const ID_QUIT: &str = "quit";

/// Menu id for restore preset `index`.
#[must_use]
pub fn restore_menu_id(index: usize) -> String {
    format!("restore-{index}")
}

/// Maps a tray menu id to its action, or `None` for unknown ids.
#[must_use]
pub fn action_for_menu_id(id: &str) -> Option<MenuAction> {
    match id {
        ID_TOGGLE_ENABLED => Some(MenuAction::ToggleEnabled),
        ID_TOGGLE_AUTOSTART => Some(MenuAction::ToggleAutostart),
        ID_QUIT => Some(MenuAction::Quit),
        _ => id
            .strip_prefix("restore-")
            .and_then(|idx| idx.parse::<usize>().ok())
            .and_then(|idx| RESTORE_PRESETS.get(idx))
            .map(|(_, mode)| MenuAction::SetRestore(*mode)),
    }
}

/// Applies a settings-changing action. `ToggleAutostart` and `Quit` leave settings unchanged.
#[must_use]
pub fn apply_action(settings: Settings, action: MenuAction) -> Settings {
    match action {
        MenuAction::ToggleEnabled => Settings {
            enabled: !settings.enabled,
            ..settings
        },
        MenuAction::SetRestore(restore) => Settings {
            restore,
            ..settings
        },
        MenuAction::ToggleAutostart | MenuAction::Quit => settings,
    }
}

fn render_restore(mode: RestoreMode) -> String {
    match mode {
        RestoreMode::Native => "native".to_owned(),
        RestoreMode::Static { r, g, b } => format!("static:{r},{g},{b}"),
    }
}

fn parse_restore(value: &str) -> Option<RestoreMode> {
    if value == "native" {
        return Some(RestoreMode::Native);
    }
    let rgb = value.strip_prefix("static:")?;
    let mut parts = rgb.split(',').map(|p| p.trim().parse::<u8>());
    let r = parts.next()?.ok()?;
    let g = parts.next()?.ok()?;
    let b = parts.next()?.ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some(RestoreMode::Static { r, g, b })
}

/// Serializes settings as `key=value` lines.
#[must_use]
pub fn render_settings(settings: &Settings) -> String {
    format!(
        "enabled={}\nrestore={}\n",
        settings.enabled,
        render_restore(settings.restore)
    )
}

/// Parses `key=value` lines. Unknown keys and invalid values fall back to the defaults.
#[must_use]
pub fn parse_settings(text: &str) -> Settings {
    let mut settings = Settings::default();
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        match key.trim() {
            "enabled" => {
                if let Ok(enabled) = value.trim().parse::<bool>() {
                    settings.enabled = enabled;
                }
            }
            "restore" => {
                if let Some(restore) = parse_restore(value.trim()) {
                    settings.restore = restore;
                }
            }
            _ => {}
        }
    }
    settings
}

/// Location of the settings file: `%APPDATA%\hid-backlight-guard\settings.ini` on Windows,
/// `$XDG_CONFIG_HOME` or `~/.config` elsewhere.
#[must_use]
pub fn settings_path() -> Option<PathBuf> {
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
    }?;
    Some(base.join("hid-backlight-guard").join("settings.ini"))
}

/// Loads settings from disk. A missing or unreadable file yields the defaults.
#[must_use]
pub fn load_settings() -> Settings {
    settings_path()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .map(|text| parse_settings(&text))
        .unwrap_or_default()
}

/// Writes settings to disk, creating the parent directory if needed.
///
/// # Errors
///
/// Returns [`GuardError::Io`] when the path cannot be determined or the file cannot be written.
pub fn save_settings(settings: &Settings) -> Result<(), GuardError> {
    let path = settings_path().ok_or(GuardError::InvalidArgument(
        "kein Konfigurationsverzeichnis gefunden",
    ))?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, render_settings(settings))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_enabled_native() {
        let s = Settings::default();
        assert!(s.enabled);
        assert_eq!(s.restore, RestoreMode::Native);
    }

    #[test]
    fn roundtrip_preserves_settings() {
        let s = Settings {
            enabled: false,
            restore: RestoreMode::Static { r: 1, g: 2, b: 3 },
        };
        assert_eq!(parse_settings(&render_settings(&s)), s);
    }

    #[test]
    fn invalid_values_fall_back_to_defaults() {
        let s = parse_settings("enabled=maybe\nrestore=static:300,0,0\nfoo=bar\n");
        assert_eq!(s, Settings::default());
    }

    #[test]
    fn rejects_static_with_wrong_component_count() {
        assert_eq!(parse_restore("static:1,2"), None);
        assert_eq!(parse_restore("static:1,2,3,4"), None);
    }

    #[test]
    fn menu_ids_map_to_actions() {
        assert_eq!(
            action_for_menu_id(ID_TOGGLE_ENABLED),
            Some(MenuAction::ToggleEnabled)
        );
        assert_eq!(action_for_menu_id(ID_QUIT), Some(MenuAction::Quit));
        assert_eq!(
            action_for_menu_id(&restore_menu_id(1)),
            Some(MenuAction::SetRestore(RestoreMode::Static {
                r: 255,
                g: 255,
                b: 255
            }))
        );
        assert_eq!(action_for_menu_id("restore-99"), None);
        assert_eq!(action_for_menu_id("unbekannt"), None);
    }

    #[test]
    fn toggle_enabled_flips_flag_only() {
        let s = apply_action(Settings::default(), MenuAction::ToggleEnabled);
        assert!(!s.enabled);
        assert_eq!(s.restore, RestoreMode::Native);
    }

    #[test]
    fn set_restore_changes_mode_only() {
        let mode = RestoreMode::Static {
            r: 0,
            g: 90,
            b: 255,
        };
        let s = apply_action(Settings::default(), MenuAction::SetRestore(mode));
        assert!(s.enabled);
        assert_eq!(s.restore, mode);
    }

    #[test]
    fn autostart_and_quit_keep_settings() {
        let base = Settings::default();
        assert_eq!(apply_action(base, MenuAction::ToggleAutostart), base);
        assert_eq!(apply_action(base, MenuAction::Quit), base);
    }
}
