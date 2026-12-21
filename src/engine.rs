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

pub fn spawn(sh: Arc<Shared>) {
    std::thread::spawn(move || {
        let mut prev = false;
        let mut last: Option<usize> = None;
        loop {
            poll_toggle(&sh, &mut prev);
            if !sh.running.load(Relaxed) {
                sh.current.store(0, Relaxed);
                sleep(Duration::from_millis(2));
                continue;
            }

            let cfg = sh.cfg.lock().unwrap().clone();
            let keys = cfg.weapon_keys();
            if keys.is_empty() {
                sh.running.store(false, Relaxed);
                continue;
            }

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

            // click fast until it's time to switch (or the main key stops it)
            let end = Instant::now() + Duration::from_millis(cfg.switch_ms.max(10) as u64);
            let interval = Duration::from_micros(1_000_000 / cfg.cps.clamp(1, 100) as u64);
            while Instant::now() < end && sh.running.load(Relaxed) {
                input::left_click();
                let next = Instant::now() + interval;
                while Instant::now() < next && sh.running.load(Relaxed) {
                    poll_toggle(&sh, &mut prev);
                    sleep(Duration::from_millis(1));
                }
            }
        }
    });
}
