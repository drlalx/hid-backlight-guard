# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- Windows tray icon (notification area) with a settings menu: monitoring on/off, restore color presets (Native, Weiß, Warmweiß, Blau), Autostart toggle, and Beenden. Settings persist in `%APPDATA%\hid-backlight-guard\settings.ini` and apply immediately.
- Icon design drafts in `assets/icons/` (option A/B/C, SVG + PNG); the tray uses the chosen option A (`assets/icons/tray-32.rgba`), and the Windows executable embeds `assets/icons/app.ico` (via `build.rs`).
- Full cross-platform support for **Linux** (pure-Rust `hidapi` via `linux-native-basic-udev`, D-Bus `systemd-logind` + `ScreenSaver` power/display monitor via `zbus`, `systemd --user` / XDG autostart, and `packaging/60-hid-backlight-guard.rules` udev rules) and **macOS** (native `IOKit`/`CoreFoundation` system & display power monitor, `LaunchAgent` autostart, shared HID device access).
- Multi-OS CI matrix (`ubuntu-latest`, `windows-latest`, `macos-latest`) and cross-platform release artifacts (`x86_64-unknown-linux-musl`, `aarch64-apple-darwin`, `x86_64-apple-darwin`, `x86_64-pc-windows-msvc`, `aarch64-pc-windows-msvc`).

### Changed
- Release builds on Windows use the GUI subsystem, so autostart no longer opens a console window. CLI output still appears when started from a terminal.
- Use `windows-registry` (`0.101.0`) for safe, `unsafe`-free Windows HKCU `Run` autostart handling and update `windows-sys` to `0.61`.

## [0.1.0] - 2026-11-24

### Added
- Pure-Rust Windows display & power monitor (`WM_POWERBROADCAST`) that automatically turns off peripheral backlights on display off / suspend and restores them on wake.
- Razer HID backend with 187 OpenRGB device descriptors, dynamic Extended region discovery (`0x0F:0x80`), and automatic active-effect recovery when stuck in `OFF` (`0x00`).
- Logitech Unified HID++ 2.0 backend (`0x8071`, `0x8070`, `0x0620`, `0x8081`, wireless receiver slots `1..=6`) plus legacy G-series/Lightsync fallbacks.
- CLI flags `--list`, `--probe`, `--off`, `--on`, `--static R,G,B`, `--background`, `--silent`, `--install-autostart`, and `--uninstall-autostart`.
- GitHub release infrastructure: CI (`ci.yml`), automated releases (`release.yml`) with SHA-256 checksums, Dependabot, `deny.toml` (`cargo-deny`), and static CRT linking (`.cargo/config.toml`).
