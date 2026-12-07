//! Windows notification-area (tray) icon with a settings menu.
//!
//! The tray is driven by the monitor's own Win32 message loop (see `power_monitor`): after every
//! dispatched message, [`TrayUi::pump`] drains pending menu events.

use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

use crate::autostart;
use crate::device::GuardError;
use crate::power_monitor::apply_runtime_settings;
use crate::settings::{
    ID_QUIT, ID_TOGGLE_AUTOSTART, ID_TOGGLE_ENABLED, MenuAction, RESTORE_PRESETS, Settings,
    action_for_menu_id, apply_action, load_settings, restore_menu_id, save_settings,
};

/// Tray icon bitmap: 32x32 pixels, RGBA8, row-major.
const TRAY_ICON_RGBA: &[u8] = include_bytes!("../assets/icons/tray-32.rgba");
const TRAY_ICON_SIZE: u32 = 32;

fn platform_error(op: &'static str) -> impl FnOnce(String) -> GuardError {
    move |detail| GuardError::Platform { op, detail }
}

/// Owns the tray icon and keeps the menu checkmarks in sync with the settings.
pub struct TrayUi {
    _icon: TrayIcon,
    settings: Settings,
    enabled_item: CheckMenuItem,
    autostart_item: CheckMenuItem,
    preset_items: Vec<CheckMenuItem>,
}

impl TrayUi {
    /// Creates the tray icon and its menu using the saved settings.
    ///
    /// # Errors
    ///
    /// Returns [`GuardError::Platform`] when the menu or the tray icon cannot be created.
    pub fn new() -> Result<Self, GuardError> {
        let settings = load_settings();
        apply_runtime_settings(&settings);

        let enabled_item = CheckMenuItem::with_id(
            ID_TOGGLE_ENABLED,
            "Überwachung aktiv",
            true,
            settings.enabled,
            None,
        );
        let autostart_item = CheckMenuItem::with_id(
            ID_TOGGLE_AUTOSTART,
            "Mit Windows starten",
            true,
            autostart::is_autostart_installed(),
            None,
        );
        let preset_items: Vec<CheckMenuItem> = RESTORE_PRESETS
            .iter()
            .enumerate()
            .map(|(index, (label, mode))| {
                CheckMenuItem::with_id(
                    restore_menu_id(index),
                    *label,
                    true,
                    *mode == settings.restore,
                    None,
                )
            })
            .collect();

        let restore_menu = Submenu::new("Farbe nach Aufwachen", true);
        for item in &preset_items {
            restore_menu
                .append(item)
                .map_err(|err| platform_error("muda::Submenu::append")(err.to_string()))?;
        }

        let quit_item = MenuItem::with_id(ID_QUIT, "Beenden", true, None);
        let menu = Menu::new();
        let separator = PredefinedMenuItem::separator();
        for item in [
            &enabled_item as &dyn tray_icon::menu::IsMenuItem,
            &restore_menu,
            &autostart_item,
            &separator,
            &quit_item,
        ] {
            menu.append(item)
                .map_err(|err| platform_error("muda::Menu::append")(err.to_string()))?;
        }

        let icon = Icon::from_rgba(TRAY_ICON_RGBA.to_vec(), TRAY_ICON_SIZE, TRAY_ICON_SIZE)
            .map_err(|err| platform_error("tray_icon::Icon::from_rgba")(err.to_string()))?;
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("hid-backlight-guard")
            .with_icon(icon)
            .build()
            .map_err(|err| platform_error("tray_icon::TrayIconBuilder::build")(err.to_string()))?;

        Ok(Self {
            _icon: tray,
            settings,
            enabled_item,
            autostart_item,
            preset_items,
        })
    }

    /// Handles all queued menu events. Returns `false` when the user chose "Beenden".
    pub fn pump(&mut self) -> bool {
        while let Ok(event) = MenuEvent::receiver().try_recv() {
            match action_for_menu_id(event.id.as_ref()) {
                Some(MenuAction::Quit) => return false,
                Some(action) => self.handle(action),
                None => {}
            }
        }
        true
    }

    fn handle(&mut self, action: MenuAction) {
        match action {
            MenuAction::ToggleAutostart => {
                // muda already flipped the checkmark; the flipped state is the requested one.
                let want = self.autostart_item.is_checked();
                let result = if want {
                    autostart::install_autostart().map(|_| ())
                } else {
                    autostart::uninstall_autostart()
                };
                if let Err(err) = result {
                    eprintln!("Autostart konnte nicht geändert werden: {err}");
                    self.autostart_item.set_checked(!want);
                }
            }
            MenuAction::Quit => {}
            _ => {
                let next = apply_action(self.settings, action);
                self.settings = next;
                apply_runtime_settings(&next);
                if let Err(err) = save_settings(&next) {
                    eprintln!("Einstellungen konnten nicht gespeichert werden: {err}");
                }
                self.sync_checks();
            }
        }
    }

    /// Makes every checkmark reflect the current settings (radio behaviour for color presets).
    fn sync_checks(&self) {
        self.enabled_item.set_checked(self.settings.enabled);
        for (item, (_, mode)) in self.preset_items.iter().zip(RESTORE_PRESETS.iter()) {
            item.set_checked(*mode == self.settings.restore);
        }
    }
}
