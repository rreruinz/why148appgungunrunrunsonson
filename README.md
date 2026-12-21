# Why148 (Rust)

Windows macro app in pure Rust (egui + Win32 SendInput). Dark theme, custom title bar, small fixed window.

1. Upload everything in this folder to a GitHub repo (branch `main`).
2. **Actions** -> "Build Why148 Macro" runs by itself. **Releases** -> `Why148.exe`.

## Use
- **Main keybind**: click it, then press any key, number or mouse button (not left click, not a weapon number).
- **Db / Tac / Rev**: pick a number 0-9 for each. A number can only be used once; click it again to clear.
- Press the main key once: it randomly switches between the weapon numbers (never the same twice in a row) and
  left-clicks fast. Press the main key again to stop.
- **Clicks / sec** and **Switch every** (ms per weapon) are adjustable.

Settings are saved in `%APPDATA%\Why148\config.json`.
Local build: `cargo run --release` on Windows.
