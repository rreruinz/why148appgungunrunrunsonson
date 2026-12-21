use crate::{
    config::{Config, Mode, Shared, NAMES, SRC_PRESENT, SRC_PUMP},
    input,
    theme::*,
    toast::{self, Toast},
};
use eframe::egui::{
    self, load::SizedTexture, pos2, vec2, Align2, Color32, Id, LayerId, Rect, Rounding, Sense, Stroke, Ui,
};
use std::{
    sync::{atomic::Ordering::Relaxed, Arc},
    time::{Duration, Instant},
};

const TABS: [&str; 3] = ["MACRO", "TUNING", "SETTINGS"];

pub struct App {
    sh: Arc<Shared>,
    logo: egui::TextureHandle,
    logo_ratio: f32,
    icon: egui::TextureHandle,
    tab: usize,
    // key capture
    capturing: bool,
    armed: bool,
    done: bool,
    msg: String,
    // toast
    toast: Option<Toast>,
    last_seq: u64,
    // live numbers
    cps_t: Instant,
    cps_clicks: u64,
    cps: f32,
    shown_uptime: u64,
    top_applied: Option<bool>,
}

fn load_tex(cc: &eframe::CreationContext<'_>, name: &str, bytes: &[u8]) -> (egui::TextureHandle, f32) {
    let img = image::load_from_memory(bytes).unwrap().to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let ratio = size[1] as f32 / size[0] as f32;
    let tex = cc.egui_ctx.load_texture(
        name,
        egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw()),
        egui::TextureOptions::LINEAR,
    );
    (tex, ratio)
}

fn thousands(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn clock(secs: u64) -> String {
    format!("{}:{:02}", secs / 60, secs % 60)
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, sh: Arc<Shared>) -> Self {
        setup(&cc.egui_ctx);
        let _ = sh.ctx.set(cc.egui_ctx.clone());
        let (logo, logo_ratio) = load_tex(cc, "logo", include_bytes!("../assets/logo.png"));
        let (icon, _) = load_tex(cc, "icon", include_bytes!("../assets/app-icon.png"));

        // Linux preview helpers (never compiled into the Windows build)
        #[cfg(not(windows))]
        let tab = std::env::var("WHY148_TAB").ok().and_then(|s| s.parse().ok()).unwrap_or(0);
        #[cfg(windows)]
        let tab = 0;

        Self {
            sh,
            logo,
            logo_ratio,
            icon,
            tab,
            capturing: false,
            armed: false,
            done: false,
            msg: String::new(),
            toast: None,
            last_seq: 0,
            cps_t: Instant::now(),
            cps_clicks: 0,
            cps: 0.0,
            shown_uptime: 0,
            top_applied: None,
        }
    }

    /// Key capture for the main keybind. Runs every frame while active.
    fn run_capture(&mut self) {
        if !self.capturing {
            return;
        }
        if !self.armed {
            // wait until the click that started the capture is released
            if !input::any_down() {
                self.armed = true;
            }
        } else if !self.done {
            if input::is_down(0x1B) {
                self.done = true; // Esc cancels
            } else if let Some(vk) = input::pressed_binding() {
                let mut cfg = self.sh.cfg.lock().unwrap();
                if cfg.weapon_keys().iter().any(|&(_, k)| k == vk) {
                    self.msg = "That key is used by a weapon slot.".into();
                } else {
                    cfg.main_key = Some(vk);
                    cfg.save();
                    self.msg.clear();
                }
                self.done = true;
            }
        } else if !input::any_down() {
            // key released again: only now the engine may listen to the main key
            self.capturing = false;
            self.sh.capturing.store(false, Relaxed);
        }
    }

    fn start_capture(&mut self) {
        if self.capturing {
            return;
        }
        self.capturing = true;
        self.armed = false;
        self.done = false;
        self.msg.clear();
        self.sh.capturing.store(true, Relaxed);
    }

    fn update_stats(&mut self, running: bool) {
        let dt = self.cps_t.elapsed().as_secs_f32();
        if dt >= 0.4 {
            let clicks = self.sh.clicks.load(Relaxed);
            let inst = clicks.saturating_sub(self.cps_clicks) as f32 / dt;
            self.cps = if running { lerp(self.cps, inst, 0.6) } else { 0.0 };
            self.cps_clicks = clicks;
            self.cps_t = Instant::now();
        }
        if running {
            let started = self.sh.run_started_ms.load(Relaxed);
            self.shown_uptime = self.sh.now_ms().saturating_sub(started) / 1000;
        }
    }

    // ------------------------------------------------------------------ title bar
    fn title_bar(&self, ui: &mut Ui, ctx: &egui::Context, running: bool, paused: bool) {
        let bar = ui.max_rect();
        let drag = ui.interact(bar, Id::new("drag"), Sense::click_and_drag());
        if drag.drag_started() {
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        ui.horizontal_centered(|ui| {
            let h = 22.0;
            ui.add(egui::Image::new(SizedTexture::new(self.logo.id(), vec2(h / self.logo_ratio, h))));

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                // window buttons
                for (i, kind) in ["close", "min"].iter().enumerate() {
                    let (r, resp) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::click());
                    let hv = ctx.animate_bool_with_time(resp.id, resp.hovered(), 0.1);
                    let p = ui.painter();
                    let tint = if i == 0 { RED } else { TEXT };
                    p.rect_filled(r, 9.0, fade(tint, 0.12 * hv));
                    let c = r.center();
                    let col = mix(DIM, if i == 0 { RED } else { Color32::WHITE }, hv);
                    let s = Stroke::new(1.6_f32, col);
                    if i == 0 {
                        p.line_segment([c + vec2(-4.5, -4.5), c + vec2(4.5, 4.5)], s);
                        p.line_segment([c + vec2(4.5, -4.5), c + vec2(-4.5, 4.5)], s);
                    } else {
                        p.line_segment([c + vec2(-5.0, 0.0), c + vec2(5.0, 0.0)], s);
                    }
                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        ctx.send_viewport_cmd(if *kind == "close" {
                            egui::ViewportCommand::Close
                        } else {
                            egui::ViewportCommand::Minimized(true)
                        });
                    }
                }
                ui.add_space(8.0);

                // status chip
                let (txt, col) = if paused {
                    ("PAUSED", AMBER)
                } else if running {
                    ("ACTIVE", MINT)
                } else {
                    ("OFF", FAINT)
                };
                let t = ctx.animate_bool_with_time(Id::new("chip_on"), running, 0.25);
                let g = ui.painter().layout_no_wrap(txt.into(), bold(10.5), col);
                let (r, _) = ui.allocate_exact_size(vec2(g.size().x + 34.0, 24.0), Sense::hover());
                let p = ui.painter();
                p.rect(r, 12.0, fade(col, 0.08 + 0.05 * t), Stroke::new(1.0_f32, fade(col, 0.30 + 0.2 * t)));
                let pulse = if running { 0.6 + 0.4 * ((ctx.input(|i| i.time) * 3.0).sin() as f32 * 0.5 + 0.5) } else { 0.0 };
                dot(p, pos2(r.left() + 13.0, r.center().y), col, pulse);
                p.galley(pos2(r.left() + 23.0, r.center().y - g.size().y / 2.0), g, col);
            });
        });
    }

    // ------------------------------------------------------------------ MACRO tab
    fn tab_macro(&mut self, ui: &mut Ui, cfg: &mut Config, changed: &mut bool) {
        let ctx = ui.ctx().clone();
        let sh = self.sh.clone();
        let running = sh.running.load(Relaxed);
        let paused = running && sh.paused.load(Relaxed);
        let cur = sh.current.load(Relaxed);
        let ready = cfg.main_key.is_some() && !cfg.weapon_keys().is_empty();
        let key_name = cfg.main_key.map(input::vk_name).unwrap_or_default();
        let w = ui.available_width();

        // ---- hero ----
        let (rect, _) = ui.allocate_exact_size(vec2(w, 168.0), Sense::hover());
        let t_on = ctx.animate_bool_with_time(Id::new("hero_on"), running, 0.35);
        let col = if paused { AMBER } else { MINT };
        let time = ctx.input(|i| i.time) as f32;
        {
            let p = ui.painter();
            grad_rounded(p, rect, 16.0, mix(CARD_HI, mix(CARD_HI, col, 0.06), t_on), CARD);
            let orb = pos2(rect.left() + 56.0, rect.top() + 52.0);
            let clip = p.with_clip_rect(rect);
            glow(&clip, orb, 25.0, col, 1.8 * t_on);
            p.rect_stroke(rect, Rounding::same(16.0), Stroke::new(1.0_f32, mix(STROKE, fade(col, 0.55), t_on)));

            // orb with pulsing rings
            if running && !paused {
                for k in 0..2 {
                    let ph = (time * 0.7 + k as f32 * 0.5) % 1.0;
                    p.circle_stroke(orb, 30.0 + ph * 20.0, Stroke::new(1.5_f32, fade(col, (1.0 - ph) * 0.45)));
                }
            }
            p.circle(orb, 30.0, mix(FIELD, fade(col, 0.14), t_on), Stroke::new(1.5_f32, mix(STROKE, col, t_on)));
            power_icon(p, orb, 11.0, mix(DIM, col, t_on), 2.4);

            // status text
            let tx = rect.left() + 108.0;
            let (title, sub): (&str, String) = if self.capturing {
                ("LISTENING", "Press the key or mouse button you want".into())
            } else if cfg.main_key.is_none() {
                ("SET UP", "Choose a toggle key to get started".into())
            } else if cfg.weapon_keys().is_empty() {
                ("SET UP", "Pick weapon numbers below".into())
            } else if paused {
                ("PAUSED", "Waiting for Roblox to be in front".into())
            } else if running {
                ("MACRO ACTIVE", "Switching weapons and clicking".into())
            } else if cfg.mode == Mode::Hold {
                ("STANDBY", format!("Hold {} in Roblox to fire", key_name))
            } else {
                ("STANDBY", format!("Press {} in Roblox to start", key_name))
            };
            let tcol = if running || self.capturing { col } else { TEXT };
            p.text(pos2(tx, rect.top() + 40.0), Align2::LEFT_CENTER, title, bold(20.0), if self.capturing { AMBER } else { tcol });
            let g = p.layout(sub, semi(12.0), DIM, rect.right() - tx - 14.0);
            let sub_h = g.size().y;
            p.galley(pos2(tx, rect.top() + 58.0), g, DIM);
            if running && !paused && cur > 0 {
                let c = SLOT_COLORS[cur - 1];
                let label = format!("NOW  {}", NAMES[cur - 1]);
                let gg = p.layout_no_wrap(label, bold(10.5), c);
                let pr = Rect::from_min_size(pos2(tx, rect.top() + 58.0 + sub_h + 6.0), vec2(gg.size().x + 18.0, 20.0));
                p.rect(pr, 10.0, fade(c, 0.12), Stroke::new(1.0_f32, fade(c, 0.4)));
                p.galley(pos2(pr.left() + 9.0, pr.center().y - gg.size().y / 2.0), gg, c);
            }
        }
        // big start / stop button
        let br = Rect::from_min_size(pos2(rect.left() + 16.0, rect.bottom() - 16.0 - 40.0), vec2(w - 32.0, 40.0));
        let resp = ui.interact(br, Id::new("startstop"), Sense::click());
        let (label, style) = if running {
            ("Stop macro", Btn::Outline(RED))
        } else if ready {
            ("Start macro", Btn::Solid(MINT))
        } else {
            ("Start macro", Btn::Ghost)
        };
        paint_button(ui, br, &resp, label, style);
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && (ready || running) {
            sh.set_running(!running);
        }

        ui.add_space(10.0);

        // ---- live stats ----
        let tw = (w - 20.0) / 3.0;
        let clicks = sh.clicks.load(Relaxed);
        let up = self.shown_uptime;
        let stats = [
            ("CLICKS", thousands(clicks)),
            ("UPTIME", clock(up)),
            ("CLICKS / SEC", if running { format!("{:.0}", self.cps) } else { "—".into() }),
        ];
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            for (name, val) in stats {
                let (r, _) = ui.allocate_exact_size(vec2(tw, 54.0), Sense::hover());
                let p = ui.painter();
                p.rect(r, 12.0, CARD, Stroke::new(1.0_f32, STROKE));
                p.text(pos2(r.left() + 14.0, r.top() + 18.0), Align2::LEFT_CENTER, name, bold(9.5), DIM);
                p.text(pos2(r.left() + 14.0, r.top() + 38.0), Align2::LEFT_CENTER, val, bold(18.0), if running { TEXT } else { mix(TEXT, DIM, 0.5) });
            }
        });

        ui.add_space(10.0);

        // ---- toggle key ----
        card(ui, "TOGGLE KEY", |ui| {
            let w = ui.available_width();
            let (bar, resp) = ui.allocate_exact_size(vec2(w, 52.0), Sense::click());
            let h = ctx.animate_bool_with_time(resp.id, resp.hovered(), 0.12);
            let pulse = if self.capturing { 0.5 + 0.5 * (time * 4.0).sin() } else { 0.0 };
            let p = ui.painter();
            p.rect(bar, 12.0, FIELD, Stroke::new(1.0_f32, mix(mix(STROKE, FAINT, h), AMBER, if self.capturing { 0.4 + 0.6 * pulse } else { 0.0 })));
            let text = if self.capturing {
                if self.armed { "Press any key…".to_string() } else { "…".to_string() }
            } else {
                cfg.main_key.map(input::vk_name).unwrap_or_else(|| "Click to set".to_string())
            };
            let set = cfg.main_key.is_some() && !self.capturing;
            let g = p.layout_no_wrap(text, bold(15.0), if set { TEXT } else if self.capturing { AMBER } else { DIM });
            let face_w = (g.size().x + 44.0).max(110.0);
            let face = Rect::from_center_size(bar.center() + vec2(0.0, -2.0), vec2(face_w, 34.0));
            p.rect(face.translate(vec2(0.0, 3.0)), 9.0, BAR, Stroke::new(1.0_f32, STROKE));
            grad_rounded(p, face, 9.0, CARD_HI.gamma_multiply(1.0), mix(CARD_HI, FIELD2, 0.6));
            p.rect_stroke(face, Rounding::same(9.0), Stroke::new(1.0_f32, mix(FAINT, MINT, if set { 0.0 } else { 0.0 })));
            p.galley(pos2(face.center().x - g.size().x / 2.0, face.center().y - g.size().y / 2.0), g, TEXT);

            // clear button
            if set {
                let cr = Rect::from_center_size(pos2(bar.right() - 22.0, bar.center().y), vec2(26.0, 26.0));
                let cresp = ui.interact(cr, Id::new("clearkey"), Sense::click());
                let ch = ctx.animate_bool_with_time(cresp.id, cresp.hovered(), 0.1);
                let p = ui.painter();
                p.circle_filled(cr.center(), 11.0, fade(RED, 0.14 * ch));
                let s = Stroke::new(1.4_f32, mix(FAINT, RED, ch));
                let c = cr.center();
                p.line_segment([c + vec2(-3.5, -3.5), c + vec2(3.5, 3.5)], s);
                p.line_segment([c + vec2(3.5, -3.5), c + vec2(-3.5, 3.5)], s);
                if cresp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    cfg.main_key = None;
                    sh.set_running(false);
                    *changed = true;
                    self.capturing = false;
                    sh.capturing.store(false, Relaxed);
                    return;
                }
            }
            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                self.start_capture();
            }

            ui.add_space(10.0);
            let mut m = if cfg.mode == Mode::Toggle { 0 } else { 1 };
            if segmented(ui, &["Toggle  ·  press to start / stop", "Hold  ·  fires while held"], &mut m, MINT) {
                cfg.mode = if m == 0 { Mode::Toggle } else { Mode::Hold };
                *changed = true;
            }
            if !self.msg.is_empty() {
                ui.add_space(6.0);
                ui.label(egui::RichText::new(&self.msg).font(reg(11.5)).color(RED));
            }
        });

        ui.add_space(10.0);

        // ---- weapons ----
        card(ui, "WEAPON KEYS   ·   each number only once", |ui| {
            for (idx, name) in NAMES.iter().enumerate() {
                if idx > 0 {
                    ui.add_space(7.0);
                }
                let accent = SLOT_COLORS[idx];
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let (r, _) = ui.allocate_exact_size(vec2(46.0, 28.0), Sense::hover());
                    let p = ui.painter();
                    p.circle_filled(pos2(r.left() + 5.0, r.center().y), 3.5, accent);
                    p.text(pos2(r.left() + 15.0, r.center().y), Align2::LEFT_CENTER, *name, bold(14.0), accent);
                    for n in 0u8..=9 {
                        let selected = cfg.slots[idx] == Some(n);
                        let taken = cfg.slots.iter().enumerate().any(|(i, s)| i != idx && *s == Some(n))
                            || cfg.main_key == Some(0x30 + n as u16);
                        if chip(ui, &n.to_string(), selected, !taken, accent).clicked() {
                            cfg.slots[idx] = if selected { None } else { Some(n) };
                            *changed = true;
                        }
                    }
                });
            }
            ui.add_space(8.0);
            ui.label(egui::RichText::new("Click a selected number again to clear it.").font(reg(11.0)).color(FAINT));
        });
    }

    // ------------------------------------------------------------------ TUNING tab
    fn tab_tuning(&mut self, ui: &mut Ui, cfg: &mut Config, changed: &mut bool) {
        let sh = self.sh.clone();
        sh.fps_demand_ms.store(sh.now_ms(), Relaxed); // ask the monitor for live readings

        // presets
        let presets = [("Smooth", 30u32, 40u32), ("Balanced", 50, 20), ("Max", 100, 10)];
        let w = ui.available_width();
        let bw = (w - 20.0) / 3.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            for (name, cps, ms) in presets {
                let active = cfg.cps == cps && cfg.switch_ms == ms;
                let style = if active { Btn::Outline(MINT) } else { Btn::Ghost };
                if button(ui, vec2(bw, 36.0), name, style).clicked() {
                    cfg.cps = cps;
                    cfg.switch_ms = ms;
                    *changed = true;
                }
            }
        });
        ui.add_space(10.0);

        card(ui, "SPEED", |ui| {
            *changed |= slider_u32(ui, "Clicks per second", &mut cfg.cps, (1, 100), |v| format!("{v} /s"), MINT);
            ui.add_space(12.0);
            *changed |= slider_u32(ui, "Switch weapon every", &mut cfg.switch_ms, (10, 1000), |v| format!("{v} ms"), SLOT_COLORS[0]);
            ui.add_space(12.0);
            *changed |= slider_u32(
                ui,
                "Humanize",
                &mut cfg.humanize,
                (0, 40),
                |v| if v == 0 { "Off".into() } else { format!("±{v}%") },
                SLOT_COLORS[2],
            );
        });
        ui.add_space(10.0);

        card(ui, "ADAPT TO ROBLOX LAG", |ui| {
            row(ui, "Adjust to FPS drops", "Slower clicks and longer switch time while Roblox lags", |ui| {
                if switch(ui, &mut cfg.fps_adjust) {
                    *changed = true;
                }
            });
            ui.add_space(8.0);
            let mut slow = cfg.max_slow;
            if slider(ui, "Max slowdown", &mut slow, (1.5, 8.0), 0.5, |v| format!("{v:.1}x"), AMBER) {
                cfg.max_slow = slow;
                *changed = true;
            }
            ui.add_space(12.0);

            // live readout
            let found = sh.rb_found.load(Relaxed);
            let src = sh.fps_src.load(Relaxed);
            let fps = sh.fps_x10.load(Relaxed) as f32 / 10.0;
            let stall = sh.stall_x10.load(Relaxed) as f32 / 10.0;
            let f = sh.factor();
            let w = ui.available_width();
            let (r, _) = ui.allocate_exact_size(vec2(w, 104.0), Sense::hover());
            let p = ui.painter();
            p.rect(r, 12.0, FIELD, Stroke::new(1.0_f32, STROKE));
            let line = |y: f32, k: &str, v: String, c: Color32| {
                p.text(pos2(r.left() + 14.0, r.top() + y), Align2::LEFT_CENTER, k, semi(12.0), DIM);
                p.text(pos2(r.right() - 14.0, r.top() + y), Align2::RIGHT_CENTER, v, semi(12.0), c);
            };
            line(20.0, "Roblox", if found { "Detected".into() } else { "Not running".into() }, if found { MINT } else { FAINT });
            let (sig, sc) = match src {
                SRC_PRESENT => (format!("Frame counter  ·  {fps:.0} FPS"), MINT),
                SRC_PUMP => (format!("Frame timing  ·  {stall:.0} ms per frame"), MINT),
                _ if found => ("Measuring…".to_string(), AMBER),
                _ => ("Waiting for Roblox".to_string(), FAINT),
            };
            line(42.0, "Signal", sig, sc);
            let eff_cps = (cfg.cps as f32 * if cfg.fps_adjust { f } else { 1.0 }).max(1.0);
            let eff_ms = cfg.switch_ms as f32 / if cfg.fps_adjust { f } else { 1.0 };
            let pct = if cfg.fps_adjust { f } else { 1.0 };
            line(64.0, "Speed now", format!("{:.0}%  ·  {:.0} /s  ·  {:.0} ms", pct * 100.0, eff_cps, eff_ms), TEXT);
            // meter
            let track = Rect::from_min_max(pos2(r.left() + 14.0, r.bottom() - 16.0), pos2(r.right() - 14.0, r.bottom() - 11.0));
            p.rect_filled(track, 2.5, FIELD2);
            let mc = if pct > 0.7 { MINT } else if pct > 0.4 { AMBER } else { RED };
            let fill = Rect::from_min_max(track.min, pos2(track.left() + track.width() * pct, track.bottom()));
            p.rect_filled(fill, 2.5, mc);
        });
    }

    // ------------------------------------------------------------------ SETTINGS tab
    fn tab_settings(&mut self, ui: &mut Ui, cfg: &mut Config, changed: &mut bool) {
        let sh = self.sh.clone();
        card(ui, "BEHAVIOUR", |ui| {
            row(ui, "Only run in Roblox", "Pauses when another window is in front", |ui| {
                if switch(ui, &mut cfg.roblox_only) {
                    *changed = true;
                }
            });
            hairline(ui);
            row(ui, "Always on top", "Keep this window above other windows", |ui| {
                if switch(ui, &mut cfg.always_on_top) {
                    *changed = true;
                }
            });
            hairline(ui);
            *changed |= slider_u32(
                ui,
                "Auto-stop timer",
                &mut cfg.auto_stop_s,
                (0, 300),
                |v| if v == 0 { "Off".into() } else if v < 60 { format!("{v}s") } else { format!("{}m {:02}s", v / 60, v % 60) },
                AMBER,
            );
        });
        ui.add_space(10.0);

        card(ui, "NOTIFICATIONS", |ui| {
            row(ui, "Pop-up notification", "Top-right toast when the macro turns on", |ui| {
                if switch(ui, &mut cfg.notify) {
                    *changed = true;
                }
            });
            hairline(ui);
            row(ui, "Notification sound", "Plays together with the pop-up", |ui| {
                if switch(ui, &mut cfg.sound) {
                    *changed = true;
                }
            });
            hairline(ui);
            *changed |= slider_u32(ui, "Volume", &mut cfg.volume, (0, 100), |v| format!("{v}%"), MINT);
            hairline(ui);
            row(ui, "Also notify when off", "Show a pop-up when the macro turns off", |ui| {
                if switch(ui, &mut cfg.notify_off) {
                    *changed = true;
                }
            });
            ui.add_space(14.0);
            let w = ui.available_width();
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                if button(ui, vec2((w - 10.0) / 2.0, 34.0), "Test notification", Btn::Ghost).clicked() {
                    // the toast reads its own settings, so make sure they are saved first
                    *sh.cfg.lock().unwrap() = cfg.clone();
                    sh.test_notification();
                }
                if button(ui, vec2((w - 10.0) / 2.0, 34.0), "Reset settings", Btn::Outline(RED)).clicked() {
                    let keep = (cfg.main_key, cfg.slots);
                    *cfg = Config::default();
                    cfg.main_key = keep.0;
                    cfg.slots = keep.1;
                    *changed = true;
                }
            });
        });
    }
}

impl eframe::App for App {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0] // transparent: rounded window + toast
    }

    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        let sh = self.sh.clone();
        let focused = ctx.input(|i| i.focused);
        let running = sh.running.load(Relaxed);
        let paused = running && sh.paused.load(Relaxed);

        // repaint fast while the window is in use, slowly while the game has focus
        ctx.request_repaint_after(Duration::from_millis(if focused { 16 } else if running { 250 } else { 500 }));

        // ---- toast ----
        let seq = sh.notify_seq.load(Relaxed);
        if seq != self.last_seq {
            self.last_seq = seq;
            self.toast = Some(Toast { started: Instant::now(), kind: sh.notify_kind.load(Relaxed) });
        }
        if let Some(t) = &self.toast {
            let age = t.started.elapsed().as_secs_f32();
            if age >= toast::TOTAL {
                self.toast = None;
            } else {
                toast::show(ctx, t, self.icon.id());
                ctx.request_repaint_after(Duration::from_millis(((toast::TOTAL - age) * 1000.0) as u64 + 30));
            }
        }

        self.run_capture();
        self.update_stats(running);

        let mut cfg: Config = sh.cfg.lock().unwrap().clone();
        let mut changed = false;

        // ---- window chrome ----
        let full = ctx.screen_rect();
        let bg = ctx.layer_painter(LayerId::background());
        bg.rect_filled(full, 16.0, BG);
        bg.rect_filled(
            Rect::from_min_size(full.min, vec2(full.width(), 52.0)),
            Rounding { nw: 16.0, ne: 16.0, sw: 0.0, se: 0.0 },
            BAR,
        );
        bg.rect_filled(Rect::from_min_size(pos2(full.left(), full.top() + 52.0), vec2(full.width(), 1.0)), 0.0, STROKE);

        egui::TopBottomPanel::top("bar")
            .exact_height(52.0)
            .frame(egui::Frame::none().inner_margin(egui::Margin::symmetric(18.0, 0.0)))
            .show(ctx, |ui| self.title_bar(ui, ctx, running, paused));

        egui::TopBottomPanel::bottom("foot")
            .exact_height(30.0)
            .frame(egui::Frame::none().inner_margin(egui::Margin::symmetric(20.0, 0.0)))
            .show(ctx, |ui| {
                let r = ui.max_rect();
                let p = ui.painter();
                p.text(
                    pos2(r.left(), r.center().y - 2.0),
                    Align2::LEFT_CENTER,
                    format!("Why148  ·  v{}", env!("CARGO_PKG_VERSION")),
                    reg(11.0),
                    FAINT,
                );
                let found = sh.rb_found.load(Relaxed);
                let (txt, col) = if found { ("Roblox detected", MINT) } else { ("Roblox not running", FAINT) };
                let g = p.layout_no_wrap(txt.into(), semi(11.0), if found { MINT } else { FAINT });
                let x = r.right() - g.size().x;
                p.galley(pos2(x, r.center().y - 2.0 - g.size().y / 2.0), g, col);
                dot(p, pos2(x - 12.0, r.center().y - 2.0), col, if found { 0.7 } else { 0.0 });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::none().inner_margin(egui::Margin { left: 18.0, right: 18.0, top: 8.0, bottom: 4.0 }))
            .show(ctx, |ui| {
                let mut tab = self.tab;
                tabs(ui, &TABS, &mut tab);
                if tab != self.tab {
                    self.tab = tab;
                }
                ui.add_space(12.0);

                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .drag_to_scroll(false)
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .show(ui, |ui| {
                        ui.push_id(self.tab, |ui| match self.tab {
                            0 => self.tab_macro(ui, &mut cfg, &mut changed),
                            1 => self.tab_tuning(ui, &mut cfg, &mut changed),
                            _ => self.tab_settings(ui, &mut cfg, &mut changed),
                        });
                    });
            });

        if changed {
            *sh.cfg.lock().unwrap() = cfg.clone();
            cfg.save();
            if cfg.weapon_keys().is_empty() {
                sh.set_running(false);
            }
        }

        if self.top_applied != Some(cfg.always_on_top) {
            self.top_applied = Some(cfg.always_on_top);
            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(if cfg.always_on_top {
                egui::viewport::WindowLevel::AlwaysOnTop
            } else {
                egui::viewport::WindowLevel::Normal
            }));
        }

        // 1px window border
        ctx.layer_painter(LayerId::new(egui::Order::Foreground, Id::new("border")))
            .rect_stroke(full.shrink(0.5), Rounding::same(16.0), Stroke::new(1.0_f32, STROKE));
    }
}
