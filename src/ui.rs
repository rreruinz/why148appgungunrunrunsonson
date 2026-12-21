use crate::{
    config::{Config, Shared, NAMES},
    input,
};
use eframe::egui::{self, load::SizedTexture, Align, Button, Color32, Layout, RichText, Vec2};
use std::{
    sync::{atomic::Ordering::Relaxed, Arc},
    time::Duration,
};

const BG: Color32 = Color32::from_rgb(0x13, 0x13, 0x15);
const BAR: Color32 = Color32::from_rgb(0x0e, 0x0e, 0x10);
const CARD: Color32 = Color32::from_rgb(0x1b, 0x1b, 0x1f);
const CARD2: Color32 = Color32::from_rgb(0x2a, 0x2a, 0x30);
const DIM: Color32 = Color32::from_rgb(0xa9, 0xa9, 0xb2);
const TEXT: Color32 = Color32::from_rgb(0xf4, 0xf4, 0xf6);
const GREEN: Color32 = Color32::from_rgb(0x7c, 0xff, 0xb2);

pub struct App {
    sh: Arc<Shared>,
    logo: egui::TextureHandle,
    logo_ratio: f32,
    capturing: bool,
    armed: bool,
    done: bool,
    msg: String,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, sh: Arc<Shared>) -> Self {
        let mut v = egui::Visuals::dark();
        v.panel_fill = BG;
        v.window_fill = BG;
        v.override_text_color = Some(TEXT);
        v.widgets.inactive.weak_bg_fill = CARD2;
        v.widgets.inactive.bg_fill = CARD2;
        v.widgets.hovered.weak_bg_fill = Color32::from_rgb(0x3a, 0x3a, 0x42);
        v.widgets.active.weak_bg_fill = Color32::from_rgb(0x4a, 0x4a, 0x52);
        cc.egui_ctx.set_visuals(v);

        let img = image::load_from_memory(include_bytes!("../assets/logo.png")).unwrap().to_rgba8();
        let size = [img.width() as usize, img.height() as usize];
        let logo_ratio = size[1] as f32 / size[0] as f32;
        let logo = cc.egui_ctx.load_texture(
            "logo",
            egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw()),
            Default::default(),
        );

        Self { sh, logo, logo_ratio, capturing: false, armed: false, done: false, msg: String::new() }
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
}

fn card(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::none().fill(CARD).rounding(12.0).inner_margin(14.0).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(title).size(11.5).color(DIM).strong());
        ui.add_space(6.0);
        add(ui);
    });
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        // repaint slowly while the game has focus so we do not disturb the FPS reading
        let focused = ctx.input(|i| i.focused);
        ctx.request_repaint_after(Duration::from_millis(if focused { 40 } else { 400 }));
        self.run_capture();

        // ---------- custom title bar ----------
        egui::TopBottomPanel::top("bar")
            .exact_height(42.0)
            .frame(egui::Frame::none().fill(BAR).inner_margin(egui::Margin::symmetric(14.0, 0.0)))
            .show(ctx, |ui| {
                let drag = ui.interact(ui.max_rect(), egui::Id::new("drag"), egui::Sense::click_and_drag());
                if drag.drag_started() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }
                ui.horizontal_centered(|ui| {
                    let w = 130.0;
                    ui.add(egui::Image::new(SizedTexture::new(self.logo.id(), Vec2::new(w, w * self.logo_ratio))));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let b = |t: &str| Button::new(RichText::new(t).size(18.0)).frame(false).min_size(Vec2::new(32.0, 30.0));
                        if ui.add(b("×")).clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        if ui.add(b("–")).clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                        }
                    });
                });
            });

        // ---------- content ----------
        let mut cfg: Config = self.sh.cfg.lock().unwrap().clone();
        let mut changed = false;

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(BG).inner_margin(14.0))
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 12.0);

                // status
                let running = self.sh.running.load(Relaxed);
                let cur = self.sh.current.load(Relaxed);
                let (text, color) = if self.capturing {
                    ("Listening for a key…".to_string(), DIM)
                } else if cfg.main_key.is_none() {
                    ("Set a main keybind to begin".to_string(), DIM)
                } else if cfg.weapon_keys().is_empty() {
                    ("Pick weapon numbers below".to_string(), DIM)
                } else if running && cur > 0 {
                    (format!("RUNNING  ·  {}", NAMES[cur - 1]), GREEN)
                } else if running {
                    ("RUNNING".to_string(), GREEN)
                } else {
                    ("Idle  ·  press the main key to start".to_string(), DIM)
                };
                egui::Frame::none().fill(CARD).rounding(12.0).inner_margin(14.0).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical_centered(|ui| ui.label(RichText::new(text).size(17.0).strong().color(color)));
                });

                // main keybind
                card(ui, "MAIN KEYBIND  (TOGGLE)", |ui| {
                    let label = if self.capturing {
                        if self.armed { "Press a key or mouse button…".to_string() } else { "…".to_string() }
                    } else {
                        cfg.main_key.map(input::vk_name).unwrap_or_else(|| "Click to set".to_string())
                    };
                    let btn = Button::new(RichText::new(label).size(16.0).strong());
                    if ui.add_sized([ui.available_width(), 40.0], btn).clicked() && !self.capturing {
                        self.capturing = true;
                        self.armed = false;
                        self.done = false;
                        self.msg.clear();
                        self.sh.capturing.store(true, Relaxed);
                    }
                    ui.label(RichText::new("Any key, number or mouse button (not left click). Esc cancels.").size(11.5).color(DIM));
                });

                // weapons
                card(ui, "WEAPON KEYS  (0-9, each number only once)", |ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(4.0, 8.0);
                    for (idx, name) in NAMES.iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.add_sized([44.0, 28.0], egui::Label::new(RichText::new(*name).strong().size(16.0)));
                            for n in 0u8..=9 {
                                let selected = cfg.slots[idx] == Some(n);
                                let taken = cfg.slots.iter().enumerate().any(|(i, s)| i != idx && *s == Some(n))
                                    || cfg.main_key == Some(0x30 + n as u16);
                                let btn = Button::new(RichText::new(n.to_string()).color(if selected { Color32::BLACK } else { TEXT }))
                                    .fill(if selected { Color32::WHITE } else { CARD2 })
                                    .min_size(Vec2::new(30.0, 28.0));
                                if ui.add_enabled(!taken, btn).clicked() {
                                    cfg.slots[idx] = if selected { None } else { Some(n) };
                                    changed = true;
                                }
                            }
                        });
                    }
                    ui.label(RichText::new("Click a selected number again to clear the slot.").size(11.5).color(DIM));
                });

                // speed
                card(ui, "SPEED", |ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                    changed |= ui.add(egui::Slider::new(&mut cfg.cps, 1..=100).text("Clicks / sec")).changed();
                    changed |= ui.add(egui::Slider::new(&mut cfg.switch_ms, 20..=1000).suffix(" ms").text("Switch every")).changed();
                    changed |= ui.checkbox(&mut cfg.fps_adjust, "Adjust to FPS drops (slower clicks, longer switch)").changed();
                    if cfg.fps_adjust && self.sh.running.load(Relaxed) {
                        let fps = self.sh.fps.load(Relaxed);
                        let f = self.sh.factor.load(Relaxed) as f32 / 1000.0;
                        let txt = if fps == 0 {
                            "FPS: not detected (running at full speed)".to_string()
                        } else {
                            format!(
                                "Game FPS {}  ·  now {:.0} clicks/s, switch {:.0} ms",
                                fps,
                                (cfg.cps as f32 * f).max(1.0),
                                cfg.switch_ms as f32 / f
                            )
                        };
                        ui.label(RichText::new(txt).size(11.5).color(DIM));
                    }
                });

                if !self.msg.is_empty() {
                    ui.label(RichText::new(&self.msg).color(Color32::from_rgb(0xff, 0x9a, 0xa5)));
                }
            });

        if changed {
            *self.sh.cfg.lock().unwrap() = cfg.clone();
            cfg.save();
            if cfg.weapon_keys().is_empty() {
                self.sh.running.store(false, Relaxed);
            }
        }

        // 1px window border (frameless window)
        ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("border")))
            .rect_stroke(ctx.screen_rect(), 0.0, egui::Stroke::new(1.0_f32, CARD2));
    }
}
