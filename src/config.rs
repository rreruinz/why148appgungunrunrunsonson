use eframe::egui;
use serde::{Deserialize, Serialize};
use std::{
    sync::{
        atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicU8, AtomicUsize, Ordering::Relaxed},
        Mutex, OnceLock,
    },
    time::Instant,
};

pub const NAMES: [&str; 3] = ["Db", "Tac", "Rev"];

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Press the key once to start, again to stop.
    Toggle,
    /// Active only while the key is held down.
    Hold,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Config {
    /// Virtual-key code of the main key (keyboard or mouse button).
    pub main_key: Option<u16>,
    /// Number key (0-9) for Db, Tac, Rev. Never the same number twice.
    pub slots: [Option<u8>; 3],
    pub cps: u32,       // left clicks per second
    pub switch_ms: u32, // how long to click before switching weapon
    /// Slow the macro down automatically when the game lags.
    pub fps_adjust: bool,
    /// Never slower than 1/max_slow of the normal speed.
    pub max_slow: f32,
    pub mode: Mode,
    /// Random +/- percentage on click spacing and switch time.
    pub humanize: u32,
    /// Only run while the Roblox window is in front.
    pub roblox_only: bool,
    /// Turn off by itself after this many seconds (0 = never).
    pub auto_stop_s: u32,
    pub notify: bool,
    pub notify_off: bool,
    pub sound: bool,
    pub volume: u32,
    pub always_on_top: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            main_key: None,
            slots: [None, None, None],
            cps: 50,
            switch_ms: 20,
            fps_adjust: true,
            max_slow: 5.0,
            mode: Mode::Toggle,
            humanize: 0,
            roblox_only: true,
            auto_stop_s: 0,
            notify: true,
            notify_off: false,
            sound: true,
            volume: 70,
            always_on_top: false,
        }
    }
}

impl Config {
    fn path() -> Option<std::path::PathBuf> {
        let dir = std::path::PathBuf::from(std::env::var_os("APPDATA")?).join("Why148");
        std::fs::create_dir_all(&dir).ok()?;
        Some(dir.join("config.json"))
    }

    pub fn load() -> Self {
        Self::path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        if let (Some(p), Ok(s)) = (Self::path(), serde_json::to_string_pretty(self)) {
            let _ = std::fs::write(p, s);
        }
    }

    /// (slot index, virtual key) for every slot that has a number.
    pub fn weapon_keys(&self) -> Vec<(usize, u16)> {
        self.slots
            .iter()
            .enumerate()
            .filter_map(|(i, s)| s.map(|n| (i, 0x30 + n as u16)))
            .collect()
    }
}

/// Where the frame-rate number comes from.
pub const SRC_NONE: u8 = 0;
pub const SRC_PRESENT: u8 = 1; // DWM present counter -> real FPS
pub const SRC_PUMP: u8 = 2; // Roblox message-loop latency -> frame stall in ms

pub struct Shared {
    pub cfg: Mutex<Config>,
    pub epoch: Instant,
    pub ctx: OnceLock<egui::Context>,

    pub running: AtomicBool,
    pub capturing: AtomicBool,
    /// Running, but held back because Roblox is not in front.
    pub paused: AtomicBool,
    /// 0 = none, otherwise slot index + 1 of the weapon used right now.
    pub current: AtomicUsize,
    pub clicks: AtomicU64,
    pub switches: AtomicU64,
    /// ms since `epoch` when the current run started.
    pub run_started_ms: AtomicU64,

    // Roblox / frame rate (written by the fps thread)
    pub rb_found: AtomicBool,
    pub rb_focused: AtomicBool,
    pub fps_src: AtomicU8,
    pub fps_x10: AtomicU32,      // SRC_PRESENT: fps * 10
    pub stall_x10: AtomicU32,    // frame time / stall in ms * 10 (0 = unknown)
    pub factor: AtomicU32,       // speed factor * 1000 (1000 = full speed)
    pub fps_demand_ms: AtomicU64, // UI asks for live readings (Tuning tab open)

    // notification events for the UI (1 = on, 2 = off)
    pub notify_seq: AtomicU64,
    pub notify_kind: AtomicU8,
}

impl Shared {
    pub fn new() -> Self {
        Self {
            cfg: Mutex::new(Config::load()),
            epoch: Instant::now(),
            ctx: OnceLock::new(),
            running: AtomicBool::new(false),
            capturing: AtomicBool::new(false),
            paused: AtomicBool::new(false),
            current: AtomicUsize::new(0),
            clicks: AtomicU64::new(0),
            switches: AtomicU64::new(0),
            run_started_ms: AtomicU64::new(0),
            rb_found: AtomicBool::new(false),
            rb_focused: AtomicBool::new(false),
            fps_src: AtomicU8::new(SRC_NONE),
            fps_x10: AtomicU32::new(0),
            stall_x10: AtomicU32::new(0),
            factor: AtomicU32::new(1000),
            fps_demand_ms: AtomicU64::new(0),
            notify_seq: AtomicU64::new(0),
            notify_kind: AtomicU8::new(0),
        }
    }

    pub fn now_ms(&self) -> u64 {
        self.epoch.elapsed().as_millis() as u64
    }

    pub fn factor(&self) -> f32 {
        (self.factor.load(Relaxed) as f32 / 1000.0).clamp(0.05, 1.0)
    }

    /// Single place that turns the macro on or off: state, toast and sound.
    pub fn set_running(&self, on: bool) {
        if self.running.load(Relaxed) == on {
            return;
        }
        if on {
            self.clicks.store(0, Relaxed);
            self.switches.store(0, Relaxed);
            self.run_started_ms.store(self.now_ms().max(1), Relaxed);
        } else {
            self.current.store(0, Relaxed);
            self.paused.store(false, Relaxed);
        }
        self.running.store(on, Relaxed);

        let (notify, notify_off, sound, volume) = {
            let c = self.cfg.lock().unwrap();
            (c.notify, c.notify_off, c.sound, c.volume)
        };
        if on || notify_off {
            if notify {
                self.notify_kind.store(if on { 1 } else { 2 }, Relaxed);
                self.notify_seq.fetch_add(1, Relaxed);
            }
            if sound && notify {
                crate::sound::play(volume);
            }
        }
        self.wake_ui();
    }

    pub fn wake_ui(&self) {
        if let Some(c) = self.ctx.get() {
            c.request_repaint();
        }
    }

    /// Fire the toast and sound without touching the macro state.
    pub fn test_notification(&self) {
        let (sound, volume) = {
            let c = self.cfg.lock().unwrap();
            (c.sound, c.volume)
        };
        self.notify_kind.store(1, Relaxed);
        self.notify_seq.fetch_add(1, Relaxed);
        if sound {
            crate::sound::play(volume);
        }
        self.wake_ui();
    }
}
