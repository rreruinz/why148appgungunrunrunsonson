use serde::{Deserialize, Serialize};
use std::sync::{
    atomic::{AtomicBool, AtomicU32, AtomicUsize},
    Mutex,
};

pub const NAMES: [&str; 3] = ["Db", "Tac", "Rev"];

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Config {
    /// Virtual-key code of the main toggle key (keyboard or mouse button).
    pub main_key: Option<u16>,
    /// Number key (0-9) for Db, Tac, Rev. Never the same number twice.
    pub slots: [Option<u8>; 3],
    pub cps: u32,       // left clicks per second
    pub switch_ms: u32, // how long to click before switching weapon
    /// Slow the macro down automatically when the game's FPS drops.
    pub fps_adjust: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self { main_key: None, slots: [None, None, None], cps: 50, switch_ms: 20, fps_adjust: true }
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

pub struct Shared {
    pub cfg: Mutex<Config>,
    pub running: AtomicBool,
    pub capturing: AtomicBool,
    /// 0 = none, otherwise slot index + 1 of the weapon used right now.
    pub current: AtomicUsize,
    /// Measured game FPS (0 = unknown) and the speed factor x1000 (1000 = full speed).
    pub fps: AtomicU32,
    pub factor: AtomicU32,
}

impl Shared {
    pub fn new() -> Self {
        Self {
            cfg: Mutex::new(Config::load()),
            running: AtomicBool::new(false),
            capturing: AtomicBool::new(false),
            current: AtomicUsize::new(0),
            fps: AtomicU32::new(0),
            factor: AtomicU32::new(1000),
        }
    }
}
