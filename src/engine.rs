use crate::{
    config::{Config, Mode, Shared},
    input,
};
use std::{
    sync::{atomic::Ordering::Relaxed, Arc},
    thread::sleep,
    time::{Duration, Instant},
};

/// Main key handling: toggle or hold. `prev` remembers if the key was down last time.
fn poll_toggle(sh: &Shared, cfg: &Config, prev: &mut bool) {
    let down = !sh.capturing.load(Relaxed) && cfg.main_key.map_or(false, input::is_down);
    let running = sh.running.load(Relaxed);
    let focus_ok = !cfg.roblox_only || !sh.rb_found.load(Relaxed) || sh.rb_focused.load(Relaxed);

    if down && !*prev {
        match cfg.mode {
            Mode::Toggle => {
                // turning off always works, turning on only when Roblox is the active window
                if running || focus_ok {
                    sh.set_running(!running);
                }
            }
            Mode::Hold => {
                if focus_ok && !cfg.weapon_keys().is_empty() {
                    sh.set_running(true);
                }
            }
        }
    } else if !down && *prev && cfg.mode == Mode::Hold {
        sh.set_running(false);
    }
    *prev = down;
}

/// +/- `pct` percent of random variation.
fn jitter(base: f32, pct: u32) -> f32 {
    if pct == 0 {
        base
    } else {
        base * (1.0 + (fastrand::f32() * 2.0 - 1.0) * pct as f32 / 100.0)
    }
}

pub fn spawn(sh: Arc<Shared>) {
    std::thread::Builder::new()
        .name("why148-engine".into())
        .spawn(move || {
            let mut prev = false;
            let mut last: Option<usize> = None;
            loop {
                let cfg = sh.cfg.lock().unwrap().clone();
                poll_toggle(&sh, &cfg, &mut prev);

                if !sh.running.load(Relaxed) {
                    sleep(Duration::from_millis(2));
                    continue;
                }

                let keys = cfg.weapon_keys();
                if keys.is_empty() {
                    sh.set_running(false);
                    continue;
                }

                // auto stop timer
                if cfg.auto_stop_s > 0 {
                    let started = sh.run_started_ms.load(Relaxed);
                    if sh.now_ms().saturating_sub(started) >= cfg.auto_stop_s as u64 * 1000 {
                        sh.set_running(false);
                        continue;
                    }
                }

                // Roblox not in front: hold everything, resume as soon as it is back
                if cfg.roblox_only && sh.rb_found.load(Relaxed) && !sh.rb_focused.load(Relaxed) {
                    sh.paused.store(true, Relaxed);
                    sh.current.store(0, Relaxed);
                    sleep(Duration::from_millis(10));
                    continue;
                }
                sh.paused.store(false, Relaxed);

                // random weapon, never the same one twice in a row
                let mut pick = fastrand::usize(..keys.len());
                if keys.len() > 1 {
                    while Some(keys[pick].0) == last {
                        pick = fastrand::usize(..keys.len());
                    }
                }
                let (slot, vk) = keys[pick];
                last = Some(slot);
                sh.current.store(slot + 1, Relaxed);

                // When the game lags, key presses and clicks are held a bit longer so the
                // game sees them, clicks come slower and the switch time gets longer.
                let f = if cfg.fps_adjust { sh.factor() } else { 1.0 };
                let frame_ms = sh.stall_x10.load(Relaxed) as f32 / 10.0;
                let key_hold = (if cfg.fps_adjust { (frame_ms * 0.8).clamp(8.0, 50.0) } else { 8.0 }) as u64;
                input::key_tap(vk, key_hold);
                sh.switches.fetch_add(1, Relaxed);

                let switch = jitter(cfg.switch_ms.max(10) as f32 / f, cfg.humanize).max(5.0) as u64;
                let end = Instant::now() + Duration::from_millis(switch);
                let mut next = Instant::now();

                while Instant::now() < end && sh.running.load(Relaxed) {
                    poll_toggle(&sh, &cfg, &mut prev);
                    let now = Instant::now();
                    if now >= next {
                        let f = if cfg.fps_adjust { sh.factor() } else { 1.0 };
                        let cps = (cfg.cps.clamp(1, 100) as f32 * f).max(1.0);
                        let interval_ms = jitter(1000.0 / cps, cfg.humanize);
                        let click_hold = (if cfg.fps_adjust { (frame_ms * 0.4).clamp(1.0, (interval_ms * 0.6).max(1.0)) } else { 1.0 }) as u64;
                        input::left_click(click_hold.max(1));
                        sh.clicks.fetch_add(1, Relaxed);
                        next += Duration::from_micros((interval_ms * 1000.0) as u64);
                        if next < Instant::now() {
                            next = Instant::now(); // fell behind: do not burst to catch up
                        }
                    } else {
                        sleep(Duration::from_millis(1));
                    }
                }
            }
        })
        .ok();
}
