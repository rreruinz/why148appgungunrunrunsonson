use crate::{config::Shared, input};
use std::{
    sync::{atomic::Ordering::Relaxed, Arc},
    thread::sleep,
    time::{Duration, Instant},
};

fn poll_toggle(sh: &Shared, prev: &mut bool) {
    let key = sh.cfg.lock().unwrap().main_key;
    let down = !sh.capturing.load(Relaxed) && key.map_or(false, input::is_down);
    if down && !*prev {
        let r = sh.running.load(Relaxed);
        sh.running.store(!r, Relaxed);
    }
    *prev = down;
}

/// Watches the FPS of the foreground game and works out a speed factor (0.2 .. 1.0).
/// FPS drop -> factor goes down -> clicks/sec go down and the switch time goes up.
struct Adaptive {
    last_t: Instant,
    last_n: u64,
    baseline: f32, // "normal" FPS: the recent peak, which slowly decays
    factor: f32,
}

impl Adaptive {
    fn new() -> Self {
        Self { last_t: Instant::now(), last_n: input::dx_presents(), baseline: 0.0, factor: 1.0 }
    }

    fn tick(&mut self, sh: &Shared, enabled: bool) {
        let dt = self.last_t.elapsed();
        if dt < Duration::from_millis(250) {
            return;
        }
        let n = input::dx_presents();
        let secs = dt.as_secs_f32();
        let fps = n.saturating_sub(self.last_n) as f32 / secs;
        self.last_t = Instant::now();
        self.last_n = n;

        let target = if enabled && fps >= 8.0 {
            self.baseline = (self.baseline - self.baseline * 0.01 * secs).max(fps);
            (fps / self.baseline).clamp(0.2, 1.0)
        } else {
            1.0 // no reading (e.g. exclusive fullscreen): full speed
        };
        self.factor += (target - self.factor) * 0.5; // smooth it
        sh.fps.store(if fps >= 8.0 { fps as u32 } else { 0 }, Relaxed);
        sh.factor.store((self.factor * 1000.0) as u32, Relaxed);
    }
}

pub fn spawn(sh: Arc<Shared>) {
    std::thread::spawn(move || {
        let mut prev = false;
        let mut last: Option<usize> = None;
        let mut ad = Adaptive::new();
        let mut was_running = false;
        loop {
            poll_toggle(&sh, &mut prev);
            if !sh.running.load(Relaxed) {
                sh.current.store(0, Relaxed);
                was_running = false;
                sleep(Duration::from_millis(2));
                continue;
            }
            if !was_running {
                ad = Adaptive::new(); // fresh baseline every time it starts
                sh.factor.store(1000, Relaxed);
                was_running = true;
            }

            let cfg = sh.cfg.lock().unwrap().clone();
            let keys = cfg.weapon_keys();
            if keys.is_empty() {
                sh.running.store(false, Relaxed);
                continue;
            }
            ad.tick(&sh, cfg.fps_adjust);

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
            input::key_tap(vk);

            // FPS drop -> fewer clicks and a longer switch time
            let f = ad.factor.clamp(0.2, 1.0);
            let switch = (cfg.switch_ms.max(10) as f32 / f) as u64;
            let cps = (cfg.cps.clamp(1, 100) as f32 * f).max(1.0);
            let interval = Duration::from_micros((1_000_000.0 / cps) as u64);
            let end = Instant::now() + Duration::from_millis(switch);

            while Instant::now() < end && sh.running.load(Relaxed) {
                input::left_click();
                let next = Instant::now() + interval;
                while Instant::now() < next && sh.running.load(Relaxed) {
                    poll_toggle(&sh, &mut prev);
                    ad.tick(&sh, cfg.fps_adjust);
                    sleep(Duration::from_millis(1));
                }
            }
        }
    });
}
