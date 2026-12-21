# Why148 (Rust)

Windows macro app for Roblox in pure Rust (egui + Win32 SendInput). Dark premium UI, custom title bar,
rounded window, animated top-right notification with sound.

1. Upload everything in this folder to a GitHub repo (branch `main`). Keep the folder layout
   (`src/`, `assets/`, `.github/workflows/build.yaml`).
2. **Actions** -> "Build Why148 Macro" runs by itself. **Releases** -> `Why148.exe`.

## Use
- **Toggle key**: click the key box, then press any key, number or mouse button (not left click, not a weapon number).
  `Toggle` mode: press once to start, again to stop. `Hold` mode: fires only while the key is held.
- **Db / Tac / Rev**: pick a number 0-9 for each. A number can only be used once; click it again to clear.
- When running it randomly switches between the weapon numbers (never the same twice in a row) and left-clicks fast.
- When the macro turns on, a pop-up in the top-right corner says **"Your gun macro is on"**, plays the sound and
  slides away after 2.5 seconds.

## Tabs
- **Macro** - live status, start/stop button, clicks / uptime / clicks per second, key and weapon setup.
- **Tuning** - quick presets (Smooth / Balanced / Max), clicks per second, switch time, humanize (random +/-%),
  and the Roblox lag adapter.
- **Settings** - only run while Roblox is in front, always on top, auto-stop timer, notification on/off, sound on/off,
  volume, "also notify when off", test notification, reset.

## Adjust to FPS drops (Roblox)
The old version read a DirectX counter that Roblox never updates, so it never did anything. Now it finds the Roblox
window itself and uses two signals, picking whichever one works:
1. the Windows frame counter of the Roblox window (real FPS), or
2. how long Roblox takes to answer a window message (about one frame, works in windowed / borderless / fullscreen).

If it drops below its recent normal, clicks/sec go down and the switch time goes up by the same ratio (down to
`Max slowdown`, default 5x), key presses and clicks are held a little longer so the game does not miss them, and it
speeds back up when Roblox recovers. The **Tuning** tab shows what it sees live (Roblox detected, signal, speed now).

Settings are saved in `%APPDATA%\Why148\config.json`.
Local build: `cargo run --release` on Windows.

If keys do not register in Roblox, right-click `Why148.exe` -> Run as administrator.
