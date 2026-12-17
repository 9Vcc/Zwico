# Zwico

Zed file-association icon manager for Windows, written in Rust with a native [GPUI](https://gpui.rs) interface (no WebView).

Zed registers many file types with the same generic icon, which makes them hard to tell apart in Explorer. Zwico lets you pick an icon per extension:

- **Per-user only**: everything is written under `HKCU\Software\Classes`; no admin rights needed.
- **Never changes the default app**: `UserChoice` is read-only and is never written.
- Native Rust + GPUI UI (built on the `sonorahq/gpui` fork), single `Zwico.exe`, statically linked CRT.

## Features

- Enumerates extensions associated with a Zed channel (Stable / Preview / Nightly / ZedG), including shared ProgIDs (`Applications\ZedG.exe`).
- Three icon sources: **Windows built-in icons** (imageres.dll mapping), **Zed application icon**, **custom icon folder** (`<ext>.ico` / `<ext>.png`, with `default.ico` / `default.png` fallback, then built-in icons); per-extension dedicated icons.
- Apply / reset (both snapshot the previous `DefaultIcon`, undoable **once**) and one-click repair of broken icons.
- Refresh Explorer: broadcast change notification → (optional) clear icon cache → (optional, confirmed) restart Explorer.
- **SVG to ICO** tool: rasterizes with resvg into multi-size PNG entries inside an ICO container (16/24/32/48/64/128/256).
- Watch list, search and filtering; list rows show real icon previews (GDI extraction, enlarged on hover).
- **App registration** (ZedG only): makes ZedG appear in Windows "Default apps" and the Open-with menu (candidate registration only; does not change how files open).
- Chinese / English UI, dark / light themes.
- **Tray resident** (closing the window hides to tray), launch at startup, single instance, optional auto-apply / startup icon-cache refresh.
- Preset import / export (icon source and per-extension icons only; nothing is written until you click Apply).

## Build & Run

Requirements: Windows 10/11 x64 · Rust `1.100.0` (pinned in `rust-toolchain.toml`) · Node is not required.

```bash
cargo run
cargo build --release                  # produces target/release/Zwico.exe
cargo build-installer                  # release build + NSIS installer (target/installer/Zwico_<version>_x64-setup.exe)
cargo test --workspace
cargo clippy --workspace --all-targets
```

## Installer

`cargo build-installer` builds the release exe and packages it with NSIS (`installer/zwico.nsi`, requires `makensis`). The installer is per-user (`%LOCALAPPDATA%\Programs\Zwico`, no admin rights), creates Start Menu / Desktop shortcuts, registers an uninstaller, updates an existing autostart entry to the new path, and can upgrade over the old Tauri version (≤ v0.0.4), cleaning its old program folder and WebView data while keeping `%APPDATA%\dev.qoder.rsicon` user settings.

## Project layout

Cargo workspace (same layout as WispMusic):

```text
src/crates/
  zwico    binary: entry point, key bindings, tray, single instance, asset source
  views    GPUI views: title bar, sidebar list, cards, settings, log panel, dialogs, overlays, root
  state    AppState entity: config, async orchestration, actions, window control
  ui       design system and reusable controls (theme, buttons, switch, badges, input, tooltips, scrollbar)
  logic    pure core: registry, channel detection, association listing, icon writer, renderer, refresh, app registration, undo, presets, SVG→ICO, autostart
  i18n     dictionaries, language detection, t()/tf()/t_encoded()
  paths    app data dirs, config/undo/cache paths, default icon dir, version
installer/zwico.nsi   per-user NSIS installer script
xtask/                build helper: release build + staging + makensis (cargo build-installer)
src/assets/           embedded icon/logo/i18n assets
```

## Data locations

| Content | Path |
|---|---|
| UI configuration | `%APPDATA%\dev.qoder.rsicon\config.json` |
| Undo snapshot (single use) | `%APPDATA%\dev.qoder.rsicon\undo.json` |
| Generated ICO cache (PNG-wrapped) | `%APPDATA%\dev.qoder.rsicon\generated-icons\` |
| Default custom icon folder | `icon\` next to the executable (falls back to `icon\` in the working directory in dev) |

## Safety boundaries

- File associations are written only under `HKCU\Software\Classes`; `FileExts\<ext>\UserChoice` is never written.
- App registration only writes `Software\RegisteredApplications` and `Software\ZedG\Capabilities` (ZedG channel, explicitly triggered by the user).
- Autostart writes the `Zwico` value under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
- Destructive actions (restart Explorer, delete `DefaultIcon` keys) require an explicit user action and confirmation dialog.

See [README.md](README.md) for the Chinese documentation.
