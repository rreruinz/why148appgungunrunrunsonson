//! Finds the Roblox window, tells whether it is in front, and measures how well it is running.
//!
//! The old version asked Windows for the "DirectX present count" of whatever window was in front.
//! Roblox usually does not update that counter, so it read nothing and the feature never kicked in.
//! Now two independent signals are used and the working one is picked automatically:
//!   1. DWM present counters of the Roblox window (gives a real FPS number when Windows exposes it)
//!   2. "Frame pump" latency: how long Roblox takes to answer a harmless WM_NULL message. Roblox
//!      only answers between frames, so the slowest answer is about one frame time. Works in
//!      windowed, borderless and fullscreen.

use crate::config::{Shared, SRC_NONE, SRC_PRESENT, SRC_PUMP};
use std::{
    sync::{atomic::Ordering::Relaxed, Arc},
    thread::sleep,
    time::{Duration, Instant},
};

#[cfg(windows)]
mod sys {
    use windows_sys::Win32::{
        Foundation::{CloseHandle, HWND, LPARAM},
        Graphics::Dwm::{DwmGetCompositionTimingInfo, DWM_TIMING_INFO},
        System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION},
        UI::WindowsAndMessaging::*,
    };

    fn class_name(h: HWND) -> String {
        let mut buf = [0u16; 64];
        let n = unsafe { GetClassNameW(h, buf.as_mut_ptr(), buf.len() as i32) };
        String::from_utf16_lossy(&buf[..n.max(0) as usize])
    }

    fn title(h: HWND) -> String {
        let mut buf = [0u16; 128];
        let n = unsafe { GetWindowTextW(h, buf.as_mut_ptr(), buf.len() as i32) };
        String::from_utf16_lossy(&buf[..n.max(0) as usize])
    }

    fn exe_name(h: HWND) -> String {
        unsafe {
            let mut pid = 0u32;
            GetWindowThreadProcessId(h, &mut pid);
            if pid == 0 {
                return String::new();
            }
            let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if p.is_null() {
                return String::new();
            }
            let mut buf = [0u16; 520];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(p, 0, buf.as_mut_ptr(), &mut len);
            CloseHandle(p);
            if ok == 0 {
                return String::new();
            }
            String::from_utf16_lossy(&buf[..len as usize]).to_lowercase()
        }
    }

    pub fn is_roblox(h: HWND) -> bool {
        if h.is_null() {
            return false;
        }
        // desktop client: class WINDOWSCLIENT, exe RobloxPlayerBeta.exe
        if class_name(h) == "WINDOWSCLIENT" {
            return true;
        }
        let exe = exe_name(h);
        exe.ends_with("robloxplayerbeta.exe") || (exe.ends_with("windows10universal.exe") && title(h) == "Roblox")
    }

    unsafe extern "system" fn enum_cb(h: HWND, lp: LPARAM) -> i32 {
        if IsWindowVisible(h) != 0 && is_roblox(h) {
            *(lp as *mut usize) = h as usize;
            return 0; // stop
        }
        1
    }

    pub fn find_roblox() -> usize {
        let mut found = 0usize;
        unsafe {
            EnumWindows(Some(enum_cb), &mut found as *mut usize as LPARAM);
        }
        found
    }

    pub fn alive(h: usize) -> bool {
        unsafe { IsWindow(h as HWND) != 0 }
    }

    pub fn foreground() -> usize {
        unsafe { GetForegroundWindow() as usize }
    }

    /// Round trip of a WM_NULL message in ms (None = no answer in time).
    pub fn ping(h: usize) -> Option<f32> {
        let t0 = std::time::Instant::now();
        let mut res = 0usize;
        let r = unsafe { SendMessageTimeoutW(h as HWND, WM_NULL, 0, 0, SMTO_ABORTIFHUNG | SMTO_BLOCK, 250, &mut res) };
        if r == 0 {
            None
        } else {
            Some(t0.elapsed().as_secs_f32() * 1000.0)
        }
    }

    /// Counters that tick when the window presents frames. Which one Windows really
    /// updates depends on the game, so the caller picks whichever one is moving.
    pub fn dwm_counters(h: usize) -> Option<[u64; 3]> {
        unsafe {
            let mut ti: DWM_TIMING_INFO = std::mem::zeroed();
            ti.cbSize = std::mem::size_of::<DWM_TIMING_INFO>() as u32;
            if DwmGetCompositionTimingInfo(h as HWND, &mut ti) == 0 {
                Some([ti.cDXPresent as u64, ti.cFrame as u64, ti.cFramesDisplayed as u64])
            } else {
                None
            }
        }
    }
}

#[cfg(not(windows))]
mod sys {
    pub fn find_roblox() -> usize {
        0
    }
    pub fn alive(_h: usize) -> bool {
        false
    }
    pub fn foreground() -> usize {
        0
    }
    pub fn ping(_h: usize) -> Option<f32> {
        None
    }
    pub fn dwm_counters(_h: usize) -> Option<[u64; 3]> {
        None
    }
}

/// Starts the background thread that tracks Roblox and measures its frame rate.
pub fn spawn(sh: Arc<Shared>) {
    std::thread::Builder::new()
        .name("why148-fps".into())
        .spawn(move || monitor(sh))
        .ok();
}

struct Estimator {
    window_max: f32,
    samples: u32,
    dwm_prev: Option<([u64; 3], Instant)>,
    last_est: Instant,
    ema_ms: f32,
    baseline_ms: f32,
    factor: f32,
    src: u8,
}

impl Estimator {
    fn new() -> Self {
        Self {
            window_max: 0.0,
            samples: 0,
            dwm_prev: None,
            last_est: Instant::now(),
            ema_ms: 0.0,
            baseline_ms: 0.0,
            factor: 1.0,
            src: SRC_NONE,
        }
    }
}

fn monitor(sh: Arc<Shared>) {
    let mut hwnd = 0usize;
    let mut last_find = Instant::now() - Duration::from_secs(5);
    let mut last_track = Instant::now() - Duration::from_secs(1);
    let mut est = Estimator::new();
    let mut prev_hwnd = 0usize;

    loop {
        // ---- 1. where is Roblox, is it in front? (20x per second) ----
        if last_track.elapsed() >= Duration::from_millis(50) {
            last_track = Instant::now();
            if hwnd != 0 && !sys::alive(hwnd) {
                hwnd = 0;
            }
            if hwnd == 0 && last_find.elapsed() >= Duration::from_millis(1000) {
                last_find = Instant::now();
                hwnd = sys::find_roblox();
            }
            sh.rb_found.store(hwnd != 0, Relaxed);
            sh.rb_focused.store(hwnd != 0 && sys::foreground() == hwnd, Relaxed);
        }

        if hwnd != prev_hwnd {
            est = Estimator::new(); // new game window: start measuring from scratch
            prev_hwnd = hwnd;
        }

        // ---- 2. measure, but only while someone needs it ----
        let demand = sh.running.load(Relaxed) || sh.now_ms().saturating_sub(sh.fps_demand_ms.load(Relaxed)) < 1500;
        if hwnd == 0 || !demand {
            if est.src != SRC_NONE || est.factor != 1.0 {
                est = Estimator::new();
                sh.fps_src.store(SRC_NONE, Relaxed);
                sh.fps_x10.store(0, Relaxed);
                sh.stall_x10.store(0, Relaxed);
                sh.factor.store(1000, Relaxed);
            }
            sleep(Duration::from_millis(20));
            continue;
        }

        if let Some(ms) = sys::ping(hwnd) {
            est.window_max = est.window_max.max(ms);
            est.samples += 1;
        }

        // ---- 3. every 250 ms: turn the readings into a frame time and a speed factor ----
        let dt = est.last_est.elapsed();
        if dt >= Duration::from_millis(250) {
            let secs = dt.as_secs_f32();
            est.last_est = Instant::now();
            let cfg = sh.cfg.lock().unwrap().clone();

            // signal 1: a present counter that is clearly moving
            let mut dwm_rate = 0.0f32;
            if let Some(now) = sys::dwm_counters(hwnd) {
                if let Some((prev, _)) = est.dwm_prev {
                    for i in 0..3 {
                        let rate = now[i].saturating_sub(prev[i]) as f32 / secs;
                        if (4.0..=1000.0).contains(&rate) {
                            dwm_rate = rate;
                            break;
                        }
                    }
                }
                est.dwm_prev = Some((now, Instant::now()));
            }

            let (src, frame_ms) = if dwm_rate > 0.0 {
                (SRC_PRESENT, 1000.0 / dwm_rate)
            } else if est.samples >= 5 {
                // signal 2: slowest answer in this window ~ one frame. Never below 8 ms
                // so a very fast game does not make normal jitter look like a drop.
                (SRC_PUMP, est.window_max.max(8.0))
            } else {
                (SRC_NONE, 0.0)
            };
            est.window_max = 0.0;
            est.samples = 0;

            if src == SRC_NONE {
                sh.fps_src.store(SRC_NONE, Relaxed);
            } else {
                if src != est.src {
                    est.ema_ms = frame_ms;
                    est.baseline_ms = frame_ms;
                    est.src = src;
                }
                est.ema_ms += (frame_ms - est.ema_ms) * 0.5;
                // "normal" = the best recent frame time; it drifts up slowly so a long
                // slow stretch eventually becomes the new normal
                if est.ema_ms < est.baseline_ms {
                    est.baseline_ms = est.ema_ms;
                } else {
                    est.baseline_ms += (est.ema_ms - est.baseline_ms) * (0.015 * secs).min(1.0);
                }

                let min_f = 1.0 / cfg.max_slow.clamp(1.5, 8.0);
                let mut target = (est.baseline_ms / est.ema_ms).clamp(min_f, 1.0);
                if target > 0.88 || !cfg.fps_adjust {
                    target = 1.0; // ignore normal jitter
                }
                let k = if target < est.factor { 0.6 } else { 0.3 };
                est.factor += (target - est.factor) * k;
                if est.factor > 0.985 {
                    est.factor = 1.0;
                }

                sh.fps_src.store(src, Relaxed);
                sh.fps_x10.store(if src == SRC_PRESENT { (1000.0 / est.ema_ms * 10.0) as u32 } else { 0 }, Relaxed);
                sh.stall_x10.store((est.ema_ms * 10.0) as u32, Relaxed);
                sh.factor.store((est.factor * 1000.0) as u32, Relaxed);
            }
        }

        sleep(Duration::from_millis(4));
    }
}
