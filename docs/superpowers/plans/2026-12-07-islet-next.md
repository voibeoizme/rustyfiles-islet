# Islet Next Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build **Islet Next** (`islet.exe`), a standalone Windows Dynamic Island app sharing 100% of Islet's UI and logic with **Rustyfiles + Islet** via a shared `crates/rf-islet` crate, with automatic coexistence yielding and unified GitHub Releases (`islet-v<ver>`).

**Architecture (Cách A — 1 workspace, 2 apps, shared `rf-islet`, automatic yielding):**
- Upstream Rustyfiles files in `crates/rf-app` (`dock/backdrop.rs`, `dock/look.rs`, `dock/tone.rs`, `glass_watch.rs`, `i18n.rs`, `theme.rs`, `prompt.rs`) remain untouched to avoid upstream merge conflicts.
- `crates/rf-islet` owns all shared Islet logic, GPUI island views/windows, self-contained `IslandGlass` wrapper, FNV-1a Vietnamese localization over `crates/rf-app/locales/vi.json`, and a `Host` trait abstracting host-specific actions (storage path, opening folders/tools/settings, snipping, file sharing services, downloads).
- `crates/rf-app` implements `RustyfilesHost`, keeps `Settings › Islet` (`islet/page.rs`), and yields its internal island automatically when `islet-next` is running.
- `crates/islet-next` (`islet.exe`) implements `StandaloneHost` with its own storage (`%APPDATA%\islet-next` or portable `data\`), own Settings window, own standalone Tools window, `--snip` handler, `rf-nearby` + `rf-isletlan` + QR sharing, tray icon, and Windows startup toggle.

**Tech Stack:** Rust (MSVC 2024 edition), `gpui-kit = "=0.9.0"`, `gpui-pre-windows = "0.3.11"`, `windows = "0.62"`, `rf-win`, `rf-tools`, `rf-send`, `rf-isletlan`, `rf-nearby`, Velopack `1.2.161`, `packaging-islet/build.ps1`.

## Global Constraints
- Never run `cargo fmt` and never reformat untouched lines.
- All UI text must use `t!("...")` with Vietnamese translations in `crates/rf-app/locales/vi.json` (`packaging-islet/tools/vi_islet.json` + `vi_add.py`).
- Preserve Islet UI principles: seamless top tab/action row (`shape::HEAD_*`), `HOME_PAD = 20` / `HOME_GAP = 16`, marquee scrolling instead of clipping, `IslandGlass` backdrop, `cx.defer` / `foreground_executor` when opening or moving GPUI windows, `rf_win::window::bring_to_front` for windows opened from the island, one-line tab-delimited pipe messages.
- No cloud, no user accounts, no skins/themes on the island itself; external lyrics/weather sources stay free.
- Unified release: `packaging-islet/build.ps1` produces both `Rustyfiles-Islet-<ver>` and `Islet-Next-<ver>` (`.zip` + `-Setup.exe`) and publishes all 4 assets under `islet-v<ver>`.

## Review Focus
1. **Coexistence race / double island:** If `islet.exe` starts while `rustyfiles.exe --islet` is already running (or vice versa), Rustyfiles must stop/yield its internal island instead of showing two overlapping islands at the top of the screen.
2. **Storage isolation:** `islet.exe` must never read or overwrite `%APPDATA%\rustyfiles` (and portable `Islet-Next\data\` must stay isolated from `Rustyfiles-Islet\data\`).
3. **Host-independent commands:** Opening a received file/folder, running `--snip`, or opening **Tools** from `islet.exe` must work on a PC where Rustyfiles is not installed at all.
4. **Settings live reload & startup:** Changing any setting in `islet.exe`'s Settings window must reload the running island immediately over the `islet-next` pipe, and the Windows startup switch must point to `islet.exe` cleanly (portable or installed).
5. **Version & build script coupling:** `packaging-islet/build.ps1` parses `VERSION` from source; both apps must read the exact same `rf_islet::VERSION` and pass `cargo test -p rf-islet -p rf-app -p islet-next`.

---

## Milestones Overview

- [x] **Milestone 1: `crates/rf-islet` foundation & pure-logic modules**
  - Create `crates/rf-islet` in workspace (`Cargo.toml`, `crates/rf-islet/Cargo.toml`, `crates/rf-app/Cargo.toml`).
  - Add `VERSION`, `storage` (`set_app_dir` / `app_dir`), `i18n` (`t!`, `Lang::{System, Vi, En}` embedding `locales/vi.json`), and `host::Host` skeleton.
  - Move the 10 pure modules (`acts`, `clips`, `clock`, `folders`, `links`, `lyrics`, `notes`, `room`, `settings`, `shape`) from `crates/rf-app/src/islet/` to `crates/rf-islet/src/`, re-exported in `crates/rf-app/src/islet/mod.rs`.
  - Update `packaging-islet/build.ps1` line 27 to read `VERSION` from `crates/rf-islet/src/lib.rs`.
  - Verify: `cargo test -p rf-islet`, `cargo test -p rf-app islet`, `cargo build -p rf-app`.

- [x] **Milestone 2: Move Island UI, Glass, Windows & `Host` trait into `crates/rf-islet`**
  - Add `rf_islet::glass` (self-contained `IslandGlass`, `Tone`, `Machine` calling `rf_win::glass`) and `rf_islet::ui` (`hwnd_of`, `Palette`, `prompt`, `icons`, `weather_code_label`, `cleartype_material`).
  - Define full `Host` trait in `rf_islet::host` covering: `open_path`, `reveal_path`, `open_tools`, `open_settings`, `snip`, `quit_app`, `send_files`, `answer_offer`, `cancel_transfer`, `pair_with`, `peers`, `downloads_snapshot`, `nearby_news`, `host_in_island`, `run_main_app`.
  - Move `island.rs`, `views.rs`, `bubble.rs`, `picker.rs`, `share.rs`, `phone.rs`, `downloads.rs`, `note_window.rs`, `shot_window.rs`, `tools_window.rs` into `crates/rf-islet`.
  - Wire `RustyfilesHost` in `crates/rf-app/src/islet/mod.rs` + `control.rs`.
  - Verify: `cargo test -p rf-islet`, `cargo test -p rf-app`, `cargo build -p rf-app`.

- [x] **Milestone 3: Standalone `crates/islet-next` (`islet.exe`)**
  - Create binary crate `crates/islet-next` (`islet.exe`) with `StandaloneHost`.
  - Portable (`data\`) and installed (`%APPDATA%\islet-next`) storage + `settings.toml` (`[islet]` + standalone fields: `theme`, `plain_glass`, `weather_city`, `weather_location`, `lang`, `launch_on_startup`).
  - Standalone `--tools=<n> <files...>` window reusing `rf_islet::tools_window` and notifying the island via pipe `tool-done`.
  - Standalone `--snip` handler using `rf_win::snip` and notifying the island via pipe.
  - Standalone `rf-nearby` listener + `rf-isletlan` + QR sharing (`StandaloneHost`).
  - System tray icon (`rf_win::tray`) with menu: Mở bảng điều khiển / Công cụ văn phòng / Chụp màn hình / Cài đặt / Thoát.
  - Verify: `cargo test -p islet-next`, `cargo build -p islet-next`.

- [x] **Milestone 4: Standalone Settings window in `islet-next`**
  - Add `--settings` mode + tray menu trigger to open a themed GPUI Settings window (`rf_islet::ui::Palette` + Mica/plain backdrop).
  - Include all 8 Islet sections from `rf-app/src/islet/page.rs` plus standalone General/Appearance settings (weather city + PC location switch, theme System/Light/Dark + solid glass, language System/Vi/En, launch on Windows startup via `rf_win::startup`).
  - Live-reload settings over the `islet-next` pipe on every toggle/change.
  - Verify: unit tests for settings round-trip and live-reload pipe messages, `cargo build -p islet-next`.

- [x] **Milestone 5: Coexistence between `islet.exe` and `rustyfiles.exe --islet`**
  - `islet-next` acquires single-instance pipe `"islet-next"` and exposes `is_running()`.
  - `rf-app/src/islet/control.rs` checks `islet_next_running()` in `plan()` / `sync_process()` and stops/skips starting `rustyfiles.exe --islet` whenever `islet.exe` is active; resumes when `islet.exe` exits if `s.islet.enabled` is true.
  - Add unit tests in `rf-app/src/islet/control.rs` covering yielding and resuming.

- [x] **Milestone 6: Packaging & unified GitHub Release (`islet-v<ver>`)**
  - Update `packaging-islet/build.ps1` to also run `cargo test -p islet-next` and `cargo build --release -p islet-next`.
  - Stage `dist\Islet-Next-<ver>\` (`current\islet.exe`, `LICENSE`, `.portable`, `CHANGELOG.md`, `HUONG-DAN-ISLET.html`), compress `dist\Islet-Next-<ver>.zip`, and pack `dist\Islet-Next-<ver>-Setup.exe` via `vpk pack -u islet-next`.
  - Update `-Release` upload in `build.ps1` so all 4 assets (`Rustyfiles-Islet-<ver>-Setup.exe`, `Rustyfiles-Islet-<ver>.zip`, `Islet-Next-<ver>-Setup.exe`, `Islet-Next-<ver>.zip`) are published together under `islet-v<ver>`.
  - Add `Build Islet Next.bat` (or `-OnlyIsletNext` flag on `build.ps1` if helpful) while keeping `Build Islet.bat` producing the unified build.
  - Verify full `cargo test --workspace` (excluding interactive benchmarks) and local `build.ps1`.
