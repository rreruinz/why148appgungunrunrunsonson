//! Top-right pop-up ("Your gun macro is on"). It lives in its own transparent, click-through,
//! always-on-top window so it never takes focus from the game and floats over it.

use crate::theme::*;
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, Context, Rect, Rounding, Stroke, TextureId, ViewportBuilder, ViewportId,
};
use std::time::Instant;

/// How long the toast stays on screen in total, including both animations.
pub const TOTAL: f32 = 2.5;
const SLIDE_IN: f32 = 0.42;
const SLIDE_OUT: f32 = 0.42;

const WIN: egui::Vec2 = vec2(400.0, 128.0); // window (transparent padding included)
const PAD: f32 = 24.0; // room for the shadow
const MARGIN: f32 = 18.0; // distance from the screen edge
const CARD: egui::Vec2 = vec2(352.0, 76.0);

pub struct Toast {
    pub started: Instant,
    /// 1 = macro on, 2 = macro off
    pub kind: u8,
}

pub fn show(ctx: &Context, toast: &Toast, icon: TextureId) {
    let monitor = ctx.input(|i| i.viewport().monitor_size).unwrap_or(vec2(1920.0, 1080.0));
    let pos = pos2(monitor.x - WIN.x + PAD - MARGIN, MARGIN - PAD);
    let builder = ViewportBuilder::default()
        .with_title("Why148 notification")
        .with_inner_size(WIN)
        .with_position(pos)
        .with_decorations(false)
        .with_transparent(true)
        .with_resizable(false)
        .with_always_on_top()
        .with_taskbar(false)
        .with_mouse_passthrough(true)
        .with_active(false);
    let (started, kind) = (toast.started, toast.kind);
    ctx.show_viewport_deferred(ViewportId::from_hash_of("why148_toast"), builder, move |ctx, _| {
        paint(ctx, started, kind, icon);
        ctx.request_repaint();
    });
}

fn paint(ctx: &Context, started: Instant, kind: u8, icon: TextureId) {
    let age = started.elapsed().as_secs_f32();
    let p_in = ease_out(age / SLIDE_IN);
    let p_out = ease_in((age - (TOTAL - SLIDE_OUT)) / SLIDE_OUT);
    let alpha = (p_in * (1.0 - p_out)).clamp(0.0, 1.0);
    // comes in from above the top edge of the screen, leaves by sliding up while fading
    let off = -(1.0 - p_in) * (CARD.y + PAD + 6.0) - p_out * 34.0;

    let on = kind == 1;
    let accent = if on { MINT } else { RED };
    let msg = if on { "Your gun macro is on" } else { "Your gun macro is off" };

    egui::CentralPanel::default().frame(egui::Frame::none()).show(ctx, |ui| {
        let p = ui.painter();
        let card = Rect::from_min_size(pos2((WIN.x - CARD.x) / 2.0, PAD + off), CARD);

        // soft shadow
        for i in 0..7 {
            let k = i as f32;
            p.rect_filled(
                card.expand(k * 3.0).translate(vec2(0.0, 7.0)),
                20.0 + k * 3.0,
                fade(Color32::BLACK, 0.055 * alpha * (1.0 - k / 7.0)),
            );
        }
        // body
        grad_rounded(p, card, 18.0, fade(Color32::from_rgb(0x1d, 0x1d, 0x25), alpha), fade(Color32::from_rgb(0x10, 0x10, 0x15), alpha));
        p.rect_stroke(card, Rounding::same(18.0), Stroke::new(1.0_f32, fade(mix(STROKE, accent, 0.30), alpha)));
        // coloured glow behind the icon
        glow(p, pos2(card.left() + 39.0, card.center().y - 3.0), 17.0, accent, 1.2 * alpha);

        // icon
        let ic = Rect::from_center_size(pos2(card.left() + 16.0 + 23.0, card.center().y - 3.0), vec2(46.0, 46.0));
        p.image(icon, ic, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), fade(Color32::WHITE, alpha));

        // texts
        let tx = ic.right() + 14.0;
        p.text(pos2(tx, card.top() + 23.0), Align2::LEFT_CENTER, "WHY148  ·  GUN MACRO", semi(10.0), fade(DIM, alpha));
        p.text(pos2(tx, card.top() + 43.0), Align2::LEFT_CENTER, msg, bold(16.0), fade(TEXT, alpha));

        // ON / OFF pill
        let label = if on { "ON" } else { "OFF" };
        let g = p.layout_no_wrap(label.into(), bold(11.0), fade(accent, alpha));
        let pill = Rect::from_min_size(
            pos2(card.right() - 16.0 - g.size().x - 18.0, card.top() + 14.0),
            vec2(g.size().x + 18.0, 22.0),
        );
        p.rect(pill, 11.0, fade(accent, 0.12 * alpha), Stroke::new(1.0_f32, fade(accent, 0.35 * alpha)));
        dot(p, pos2(pill.left() + 9.0, pill.center().y), fade(accent, alpha), 0.9 * alpha);
        p.galley(pos2(pill.left() + 15.0, pill.center().y - g.size().y / 2.0), g, accent);

        // time-left bar
        let left = 1.0 - ((age - SLIDE_IN) / (TOTAL - SLIDE_IN - SLIDE_OUT)).clamp(0.0, 1.0);
        let track = Rect::from_min_max(pos2(card.left() + 18.0, card.bottom() - 11.0), pos2(card.right() - 18.0, card.bottom() - 8.5));
        p.rect_filled(track, 2.0, fade(Color32::WHITE, 0.07 * alpha));
        let fill = Rect::from_min_max(track.min, pos2(track.left() + track.width() * left, track.bottom()));
        p.rect_filled(fill, 2.0, fade(accent, 0.9 * alpha));
    });
}
