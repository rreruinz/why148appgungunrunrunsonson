//! Colours, fonts and the custom-drawn widgets used by the UI.

use eframe::egui::{
    self, epaint::Mesh, pos2, vec2, Align2, Color32, CursorIcon, FontData, FontDefinitions, FontFamily, FontId,
    Painter, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, Vec2,
};
use std::f32::consts::PI;

// ---------- palette ----------
pub const BG: Color32 = Color32::from_rgb(0x0b, 0x0b, 0x0e);
pub const BAR: Color32 = Color32::from_rgb(0x0f, 0x0f, 0x13);
pub const CARD: Color32 = Color32::from_rgb(0x13, 0x13, 0x18);
pub const CARD_HI: Color32 = Color32::from_rgb(0x1a, 0x1a, 0x21);
pub const FIELD: Color32 = Color32::from_rgb(0x0d, 0x0d, 0x11);
pub const FIELD2: Color32 = Color32::from_rgb(0x22, 0x22, 0x2b);
pub const STROKE: Color32 = Color32::from_rgb(0x25, 0x25, 0x2e);
pub const TEXT: Color32 = Color32::from_rgb(0xf3, 0xf3, 0xf6);
pub const DIM: Color32 = Color32::from_rgb(0x8c, 0x8c, 0x99);
pub const FAINT: Color32 = Color32::from_rgb(0x5b, 0x5b, 0x68);
pub const MINT: Color32 = Color32::from_rgb(0x5c, 0xff, 0xb0);
pub const AMBER: Color32 = Color32::from_rgb(0xff, 0xc1, 0x5e);
pub const RED: Color32 = Color32::from_rgb(0xff, 0x6b, 0x7a);
/// One accent per weapon slot: Db, Tac, Rev.
pub const SLOT_COLORS: [Color32; 3] = [
    Color32::from_rgb(0x7a, 0xa2, 0xff),
    Color32::from_rgb(0xff, 0xb8, 0x6b),
    Color32::from_rgb(0xff, 0x7a, 0xa8),
];

pub fn fade(c: Color32, a: f32) -> Color32 {
    c.gamma_multiply(a.clamp(0.0, 1.0))
}
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t.clamp(0.0, 1.0))
}
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
pub fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(4)
}
pub fn ease_in(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * t
}

// ---------- fonts ----------
pub fn reg(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}
pub fn semi(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semi".into()))
}
pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

pub fn setup(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert("inter".into(), FontData::from_static(include_bytes!("../assets/Inter-Regular.ttf")));
    fonts.font_data.insert("inter-semi".into(), FontData::from_static(include_bytes!("../assets/Inter-SemiBold.ttf")));
    fonts.font_data.insert("inter-bold".into(), FontData::from_static(include_bytes!("../assets/Inter-Bold.ttf")));
    // Inter first, the built-in fonts stay behind it as a fallback for symbols
    fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "inter".into());
    let fallback = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    for (name, face) in [("semi", "inter-semi"), ("bold", "inter-bold")] {
        let mut list = vec![face.to_string()];
        list.extend(fallback.iter().filter(|f| *f != "inter").cloned());
        fonts.families.insert(FontFamily::Name(name.into()), list);
    }
    ctx.set_fonts(fonts);

    ctx.style_mut(|s| {
        let v = &mut s.visuals;
        *v = egui::Visuals::dark();
        v.panel_fill = Color32::TRANSPARENT;
        v.window_fill = BG;
        v.override_text_color = Some(TEXT);
        v.selection.bg_fill = fade(MINT, 0.35);
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, STROKE);
        s.interaction.selectable_labels = false;
        s.spacing.item_spacing = vec2(8.0, 0.0);
        s.spacing.button_padding = vec2(10.0, 6.0);
        use egui::TextStyle::*;
        s.text_styles.insert(Body, reg(13.0));
        s.text_styles.insert(Button, semi(13.0));
        s.text_styles.insert(Small, reg(11.0));
        s.text_styles.insert(Heading, bold(18.0));
        s.text_styles.insert(Monospace, FontId::monospace(12.0));
    });
}

// ---------- drawing helpers ----------

/// Soft coloured glow: stacked translucent circles.
pub fn glow(p: &Painter, c: Pos2, r: f32, col: Color32, strength: f32) {
    let n = 9;
    for i in 0..n {
        let k = i as f32 / n as f32; // 0 outer .. 1 inner
        p.circle_filled(c, r * (1.0 + (1.0 - k) * 0.9), fade(col, strength * 0.06 * (0.25 + k)));
    }
}

fn rounded_points(rect: Rect, r: f32, segs: usize) -> Vec<Pos2> {
    let r = r.min(rect.width() / 2.0).min(rect.height() / 2.0);
    let corners = [
        (pos2(rect.right() - r, rect.top() + r), -PI / 2.0),
        (pos2(rect.right() - r, rect.bottom() - r), 0.0),
        (pos2(rect.left() + r, rect.bottom() - r), PI / 2.0),
        (pos2(rect.left() + r, rect.top() + r), PI),
    ];
    let mut pts = Vec::new();
    for (c, start) in corners {
        for i in 0..=segs {
            let a = start + (PI / 2.0) * i as f32 / segs as f32;
            pts.push(pos2(c.x + r * a.cos(), c.y + r * a.sin()));
        }
    }
    pts
}

/// Rounded rectangle filled with a top-to-bottom gradient.
pub fn grad_rounded(p: &Painter, rect: Rect, r: f32, top: Color32, bottom: Color32) {
    let pts = rounded_points(rect, r, 8);
    let mut m = Mesh::default();
    let h = rect.height().max(1.0);
    let col = |y: f32| mix(top, bottom, (y - rect.top()) / h);
    let c = rect.center();
    m.colored_vertex(c, col(c.y));
    for q in &pts {
        m.colored_vertex(*q, col(q.y));
    }
    let n = pts.len() as u32;
    for i in 0..n {
        m.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    p.add(Shape::mesh(m));
}

/// Plain left-to-right gradient quad.
fn hgradient(p: &Painter, rect: Rect, left: Color32, right: Color32) {
    let mut m = Mesh::default();
    m.colored_vertex(rect.left_top(), left);
    m.colored_vertex(rect.right_top(), right);
    m.colored_vertex(rect.right_bottom(), right);
    m.colored_vertex(rect.left_bottom(), left);
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(Shape::mesh(m));
}

/// Power symbol (arc with a stem).
pub fn power_icon(p: &Painter, c: Pos2, r: f32, col: Color32, w: f32) {
    let mut pts = Vec::new();
    let (a0, a1) = (0.55f32, 2.0 * PI - 0.55);
    for i in 0..=28 {
        let a = a0 + (a1 - a0) * i as f32 / 28.0;
        pts.push(pos2(c.x + r * a.sin(), c.y - r * a.cos()));
    }
    p.add(Shape::line(pts.clone(), Stroke::new(w, col)));
    p.circle_filled(pts[0], w / 2.0, col);
    p.circle_filled(*pts.last().unwrap(), w / 2.0, col);
    let (top, mid) = (pos2(c.x, c.y - r * 1.15), pos2(c.x, c.y - r * 0.1));
    p.add(Shape::line_segment([top, mid], Stroke::new(w, col)));
    p.circle_filled(top, w / 2.0, col);
    p.circle_filled(mid, w / 2.0, col);
}

fn hand(r: Response) -> Response {
    r.on_hover_cursor(CursorIcon::PointingHand)
}

// ---------- layout pieces ----------

/// Rounded card with a small caps title.
pub fn card(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    egui::Frame::none()
        .fill(CARD)
        .stroke(Stroke::new(1.0_f32, STROKE))
        .rounding(14.0)
        .inner_margin(egui::Margin::symmetric(16.0, 14.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if !title.is_empty() {
                ui.label(egui::RichText::new(title).font(bold(10.5)).color(DIM));
                ui.add_space(10.0);
            }
            add(ui);
        });
}

/// Title + description on the left, a control on the right.
pub fn row(ui: &mut Ui, title: &str, desc: &str, control: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.set_min_height(36.0);
        ui.vertical(|ui| {
            ui.add_space(1.0);
            ui.label(egui::RichText::new(title).font(semi(13.0)));
            if !desc.is_empty() {
                ui.label(egui::RichText::new(desc).font(reg(11.0)).color(DIM));
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), control);
    });
}

pub fn hairline(ui: &mut Ui) {
    ui.add_space(8.0);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(r, 0.0, STROKE.gamma_multiply(0.7));
    ui.add_space(8.0);
}

// ---------- widgets ----------

#[derive(Clone, Copy, PartialEq)]
pub enum Btn {
    /// Solid accent colour with dark text.
    Solid(Color32),
    /// Dark field with border.
    Ghost,
    /// Outline in the given colour.
    Outline(Color32),
}

pub fn button(ui: &mut Ui, size: Vec2, label: &str, style: Btn) -> Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    paint_button(ui, rect, &resp, label, style);
    hand(resp)
}

pub fn paint_button(ui: &Ui, rect: Rect, resp: &Response, label: &str, style: Btn) {
    let h = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.12);
    let down = resp.is_pointer_button_down_on();
    let rect = if down { rect.shrink(1.0) } else { rect };
    let p = ui.painter();
    let r = 10.0;
    match style {
        Btn::Solid(c) => {
            if h > 0.0 {
                p.rect_filled(rect.expand(3.0 * h), r + 3.0, fade(c, 0.12 * h));
            }
            p.rect_filled(rect, r, mix(mix(c, Color32::BLACK, 0.12), c, h));
            p.text(rect.center(), Align2::CENTER_CENTER, label, bold(13.5), Color32::from_rgb(0x07, 0x1a, 0x10));
        }
        Btn::Ghost => {
            p.rect(rect, r, mix(FIELD, CARD_HI, h), Stroke::new(1.0_f32, mix(STROKE, FAINT, h)));
            p.text(rect.center(), Align2::CENTER_CENTER, label, semi(13.0), mix(TEXT, Color32::WHITE, h));
        }
        Btn::Outline(c) => {
            p.rect(rect, r, fade(c, 0.06 + 0.10 * h), Stroke::new(1.0_f32, fade(c, 0.55 + 0.45 * h)));
            p.text(rect.center(), Align2::CENTER_CENTER, label, bold(13.5), c);
        }
    }
}

/// Animated on/off switch. Returns true when it was clicked.
pub fn switch(ui: &mut Ui, on: &mut bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(42.0, 24.0), Sense::click());
    let mut clicked = false;
    if resp.clicked() {
        *on = !*on;
        clicked = true;
    }
    let t = ui.ctx().animate_bool_with_time(resp.id, *on, 0.18);
    let h = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.12);
    let p = ui.painter();
    if t > 0.0 {
        p.rect_filled(rect.expand(2.5), 15.0, fade(MINT, 0.10 * t));
    }
    p.rect(rect, 12.0, mix(FIELD2, MINT, t), Stroke::new(1.0_f32, mix(mix(STROKE, FAINT, h), MINT, t)));
    let x = lerp(rect.left() + 12.0, rect.right() - 12.0, ease_out(t));
    let c = pos2(x, rect.center().y);
    p.circle_filled(c + vec2(0.0, 1.0), 9.0, fade(Color32::BLACK, 0.35));
    p.circle_filled(c, 8.5 + h * 0.5, mix(Color32::from_rgb(0xd0, 0xd0, 0xd8), Color32::from_rgb(0x08, 0x16, 0x0f), t));
    hand(resp);
    clicked
}

/// Slider with a labelled header, gradient fill and a glowing knob. Returns true if the value changed.
pub fn slider(
    ui: &mut Ui,
    label: &str,
    value: &mut f32,
    (min, max): (f32, f32),
    step: f32,
    fmt: impl Fn(f32) -> String,
    accent: Color32,
) -> bool {
    let w = ui.available_width();
    let (head, _) = ui.allocate_exact_size(vec2(w, 20.0), Sense::hover());
    let p = ui.painter();
    p.text(head.left_center(), Align2::LEFT_CENTER, label, semi(13.0), TEXT);
    let txt = fmt(*value);
    let g = p.layout_no_wrap(txt, bold(12.0), accent);
    let pill = Rect::from_min_size(
        pos2(head.right() - g.size().x - 16.0, head.center().y - 11.0),
        vec2(g.size().x + 16.0, 22.0),
    );
    p.rect(pill, 7.0, fade(accent, 0.10), Stroke::new(1.0_f32, fade(accent, 0.28)));
    p.galley(pos2(pill.left() + 8.0, pill.center().y - g.size().y / 2.0), g, accent);
    ui.add_space(2.0);

    let (rect, resp) = ui.allocate_exact_size(vec2(w, 24.0), Sense::click_and_drag());
    let (x0, x1) = (rect.left() + 10.0, rect.right() - 10.0);
    let mut changed = false;
    if resp.dragged() || resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let t = ((pos.x - x0) / (x1 - x0)).clamp(0.0, 1.0);
            let v = ((min + t * (max - min)) / step).round() * step;
            let v = v.clamp(min, max);
            if (v - *value).abs() > 1e-4 {
                *value = v;
                changed = true;
            }
        }
    }
    let t = ((*value - min) / (max - min)).clamp(0.0, 1.0);
    let active = resp.dragged() || resp.is_pointer_button_down_on();
    let h = ui.ctx().animate_bool_with_time(resp.id, resp.hovered() || active, 0.14);
    let kx = lerp(x0, x1, t);
    let cy = rect.center().y;
    let p = ui.painter();
    let track = Rect::from_min_max(pos2(x0, cy - 3.0), pos2(x1, cy + 3.0));
    p.rect_filled(track, 3.0, FIELD2);
    if kx > x0 + 1.0 {
        let dark = mix(accent, BG, 0.45);
        p.circle_filled(pos2(x0 + 3.0, cy), 3.0, dark);
        hgradient(p, Rect::from_min_max(pos2(x0 + 3.0, cy - 3.0), pos2(kx, cy + 3.0)), dark, accent);
    }
    let kc = pos2(kx, cy);
    glow(p, kc, 9.0 + 3.0 * h, accent, 1.0 * h);
    p.circle_filled(kc + vec2(0.0, 1.0), 9.5, fade(Color32::BLACK, 0.4));
    p.circle_filled(kc, 8.5 + h * 1.0, Color32::from_rgb(0xf4, 0xf4, 0xf7));
    p.circle_filled(kc, 3.5, accent);
    hand(resp);
    changed
}

/// Integer slider on top of `slider`.
pub fn slider_u32(
    ui: &mut Ui,
    label: &str,
    value: &mut u32,
    range: (u32, u32),
    fmt: impl Fn(u32) -> String,
    accent: Color32,
) -> bool {
    let mut f = *value as f32;
    let changed = slider(ui, label, &mut f, (range.0 as f32, range.1 as f32), 1.0, |v| fmt(v as u32), accent);
    if changed {
        *value = f.round() as u32;
    }
    changed
}

/// Pill-shaped segmented control with a sliding highlight.
pub fn segmented(ui: &mut Ui, items: &[&str], sel: &mut usize, accent: Color32) -> bool {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 36.0), Sense::click());
    let n = items.len();
    let seg_w = (rect.width() - 8.0) / n as f32;
    let mut changed = false;
    if resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let i = (((pos.x - rect.left() - 4.0) / seg_w).floor().max(0.0) as usize).min(n - 1);
            if i != *sel {
                *sel = i;
                changed = true;
            }
        }
    }
    let at = ui.ctx().animate_value_with_time(resp.id, *sel as f32, 0.18);
    let p = ui.painter();
    p.rect(rect, 11.0, FIELD, Stroke::new(1.0_f32, STROKE));
    let pill = Rect::from_min_size(pos2(rect.left() + 4.0 + at * seg_w, rect.top() + 4.0), vec2(seg_w, rect.height() - 8.0));
    p.rect_filled(pill.expand(2.0), 9.0, fade(accent, 0.10));
    p.rect(pill, 8.0, fade(accent, 0.16), Stroke::new(1.0_f32, fade(accent, 0.55)));
    for (i, label) in items.iter().enumerate() {
        let c = pos2(rect.left() + 4.0 + (i as f32 + 0.5) * seg_w, rect.center().y);
        let on = 1.0 - (at - i as f32).abs().min(1.0);
        p.text(c, Align2::CENTER_CENTER, *label, semi(12.5), mix(DIM, accent, on));
    }
    hand(resp);
    changed
}

/// Number chip for the weapon rows.
pub fn chip(ui: &mut Ui, text: &str, selected: bool, enabled: bool, accent: Color32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(30.0, 28.0), if enabled { Sense::click() } else { Sense::hover() });
    let h = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered() && enabled, 0.1);
    let s = ui.ctx().animate_bool_with_time(resp.id, selected, 0.14);
    let p = ui.painter();
    if s > 0.0 {
        p.rect_filled(rect.expand(2.0), 10.0, fade(accent, 0.14 * s));
    }
    let fill = mix(mix(FIELD, CARD_HI, h), accent, s);
    let stroke = mix(mix(STROKE, FAINT, h), accent, s);
    p.rect(rect, 8.0, fill, Stroke::new(1.0_f32, stroke));
    let tc = if !enabled && !selected {
        FAINT.gamma_multiply(0.55)
    } else {
        mix(TEXT, Color32::from_rgb(0x08, 0x0a, 0x10), s)
    };
    p.text(rect.center(), Align2::CENTER_CENTER, text, if selected { bold(13.0) } else { semi(13.0) }, tc);
    if enabled {
        hand(resp)
    } else {
        resp
    }
}

/// Tab bar with an animated underline. Returns true if the tab changed.
pub fn tabs(ui: &mut Ui, items: &[&str], sel: &mut usize) -> bool {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 38.0), Sense::click());
    let n = items.len();
    let seg = rect.width() / n as f32;
    let mut changed = false;
    if resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let i = (((pos.x - rect.left()) / seg).floor().max(0.0) as usize).min(n - 1);
            if i != *sel {
                *sel = i;
                changed = true;
            }
        }
    }
    let at = ui.ctx().animate_value_with_time(resp.id, *sel as f32, 0.22);
    let hover_i = resp.hover_pos().map(|p| (((p.x - rect.left()) / seg).floor().max(0.0) as usize).min(n - 1));
    let p = ui.painter();
    p.rect_filled(Rect::from_min_size(pos2(rect.left(), rect.bottom() - 1.0), vec2(rect.width(), 1.0)), 0.0, STROKE);
    for (i, label) in items.iter().enumerate() {
        let c = pos2(rect.left() + (i as f32 + 0.5) * seg, rect.center().y - 1.0);
        let on = 1.0 - (at - i as f32).abs().min(1.0);
        let hov = if hover_i == Some(i) { 0.35 } else { 0.0 };
        p.text(c, Align2::CENTER_CENTER, *label, bold(11.5), mix(mix(FAINT, DIM, hov / 0.35 * 0.6), TEXT, on));
    }
    let cx = rect.left() + (at + 0.5) * seg;
    let bar = Rect::from_center_size(pos2(cx, rect.bottom() - 1.5), vec2(34.0, 3.0));
    p.rect_filled(bar.expand(3.0), 4.0, fade(MINT, 0.10));
    p.rect_filled(bar, 2.0, MINT);
    hand(resp);
    changed
}

/// Small coloured dot with a soft glow.
pub fn dot(p: &Painter, c: Pos2, col: Color32, glow_amt: f32) {
    if glow_amt > 0.0 {
        glow(p, c, 5.0, col, glow_amt);
    }
    p.circle_filled(c, 3.5, col);
}
