//! Notification sound. The mp3 is baked into the exe and played through Windows MCI,
//! so no audio library is needed.

#[cfg(windows)]
mod imp {
    use std::{
        path::PathBuf,
        sync::{Mutex, OnceLock},
    };
    use windows_sys::Win32::Media::Multimedia::mciSendStringW;

    const MP3: &[u8] = include_bytes!("../assets/notification.mp3");
    static PATH: OnceLock<PathBuf> = OnceLock::new();
    static LOCK: Mutex<()> = Mutex::new(());

    pub fn init() {
        let p = std::env::temp_dir().join("why148_notification.mp3");
        if std::fs::write(&p, MP3).is_ok() {
            let _ = PATH.set(p);
        }
    }

    fn mci(cmd: &str) {
        let w: Vec<u16> = cmd.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            mciSendStringW(w.as_ptr(), std::ptr::null_mut(), 0, std::ptr::null_mut());
        }
    }

    /// Plays the sound without blocking. `volume` is 0-100.
    pub fn play(volume: u32) {
        let Some(path) = PATH.get().cloned() else { return };
        std::thread::spawn(move || {
            let _guard = LOCK.lock();
            mci("close why148_notif");
            mci(&format!("open \"{}\" type mpegvideo alias why148_notif", path.display()));
            mci(&format!("setaudio why148_notif volume to {}", volume.min(100) * 10));
            mci("play why148_notif from 0");
        });
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn init() {}
    pub fn play(_volume: u32) {}
}

pub use imp::*;
