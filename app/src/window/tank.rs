//! The left side: the logo above a tank of water. Dry means the original game, flooded means the mod is in.
use crate::theme::{Kind, logo_now, t};
use gpui::{Bounds, IntoElement, ParentElement, PathBuilder, Pixels, Styled, Window, canvas, div, img, linear_color_stop, linear_gradient, point, prelude::*, px, relative, rgb, rgba, size};

pub const DRY: f32 = 0.09;
/// The least water while something runs: the white numbers stand in it.
pub const LOW: f32 = 0.27;
pub const WET: f32 = 0.66;

/// x and start height as shares of the tank, radius, speed.
const BUBBLES: [(f32, f32, f32, f32); 11] = [
    (0.12, 0.10, 5., 0.10),
    (0.18, 0.62, 3., 0.13),
    (0.27, 0.35, 8., 0.07),
    (0.41, 0.80, 4., 0.11),
    (0.52, 0.18, 3., 0.14),
    (0.58, 0.52, 6., 0.08),
    (0.69, 0.90, 4., 0.12),
    (0.74, 0.28, 10., 0.06),
    (0.83, 0.66, 5., 0.09),
    (0.90, 0.44, 3., 0.15),
    (0.35, 0.05, 4., 0.12),
];

fn wave(b: Bounds<Pixels>, top: Pixels, t: f32, high: f32, long: f32, phase: f32) -> Option<gpui::Path> {
    let mut p = PathBuilder::fill();
    p.move_to(b.bottom_left());
    let steps = 60;
    for i in 0..=steps {
        let x = i as f32 / steps as f32;
        let y = (x * long + t * 1.6 + phase).sin() * high + (x * long * 2.3 - t * 1.1 + phase).sin() * high * 0.35;
        p.line_to(point(b.left() + b.size.width * x, top + px(y)));
    }
    p.line_to(b.bottom_right());
    p.close();
    p.build().ok()
}

/// Plates of ice on the water: middle and width as shares of the tank, height, how much of it is above the water.
const ICE: [(f32, f32, f32); 5] = [(0.06, 0.26, 15.), (0.31, 0.17, 11.), (0.53, 0.22, 17.), (0.76, 0.15, 10.), (0.97, 0.20, 14.)];

fn ice(b: Bounds<Pixels>, top: Pixels, clock: f32, window: &mut Window) {
    for (i, (x, wide, tall)) in ICE.into_iter().enumerate() {
        let i = i as f32;
        let at = b.left() + b.size.width * (x + (clock * 0.35 + i * 1.9).sin() * 0.012);
        let y = top + px((clock * 0.8 + i * 2.3).sin() * 1.6);
        let half = b.size.width * wide / 2.;
        let mut shape = |points: &[(f32, f32)], color: u32| {
            let mut p = PathBuilder::fill();
            for (n, (dx, dy)) in points.iter().enumerate() {
                let q = point(at + half * *dx, y + px(tall * dy));
                if n == 0 { p.move_to(q) } else { p.line_to(q) }
            }
            p.close();
            if let Ok(p) = p.build() {
                window.paint_path(p, rgba(color));
            }
        };
        shape(&[(-0.97, 0.), (0.97, 0.), (0.72, 0.9), (0.2, 1.5), (-0.5, 1.2), (-0.8, 0.6)], 0xe4f3fc66);
        shape(&[(-1., 0.), (-0.86, -0.75), (-0.3, -0.95), (0.55, -0.8), (0.9, -0.55), (1., 0.05)], 0xf7fcffff);
        shape(&[(-1., 0.), (-0.55, -0.3), (0.2, -0.22), (1., 0.05)], 0xc4e1f2ff);
    }
}

fn paint(b: Bounds<Pixels>, level: f32, clock: f32, text: bool, window: &mut Window) {
    let th = t();
    let top = b.bottom() - b.size.height * level;
    // sludge is thick: slow, low waves; under ice the water hardly moves
    let (pace, high) = match th.kind {
        Kind::Water => (1., 1.),
        Kind::Sludge => (0.45, 0.8),
        Kind::Cold => (0.6, 0.35),
    };
    let w = clock * pace;
    if let Some(p) = wave(b, top - px(9. * high), w * 0.8, 7. * high, 7.0, 1.9) {
        window.paint_path(p, rgba(th.shallow << 8 | 0x66));
    }
    if let Some(p) = wave(b, top, w, 5. * high, 9.0, 0.0) {
        window.paint_path(p, linear_gradient(180., linear_color_stop(rgb(th.shallow), 0.), linear_color_stop(rgb(th.deep), 1.)));
    }
    if th.kind == Kind::Cold {
        ice(b, top, clock, window);
    }
    let depth = b.bottom() - top;
    for (n, (x, y, r, speed)) in BUBBLES.into_iter().enumerate() {
        let (r, rise, fill, rim) = match th.kind {
            Kind::Water => (r, y + clock * speed, 0xffffff1c, 0xffffff80),
            Kind::Sludge => (r * 1.35, y + clock * speed * 0.4, 0xd9d56a30, 0xe8e48a8c),
            Kind::Cold => (r * 0.45, y + 40. - clock * speed * 0.35, 0xf2faffb0, 0xffffffc0), // flecks of ice sink
        };
        if th.kind == Kind::Sludge && n % 3 == 1 {
            continue;
        }
        let up = rise.rem_euclid(1.);
        let c = point(b.left() + b.size.width * (x + (w * 1.3 + x * 20.).sin() * 0.008), b.bottom() - depth * up);
        let behind_text = text && c.y > b.bottom() - px(140.);
        let clear = if th.kind == Kind::Cold { 30. } else { 12. };
        if behind_text || c.y - px(r) < top + px(clear) {
            continue;
        }
        window.paint_quad(gpui::quad(Bounds { origin: c - point(px(r), px(r)), size: size(px(r * 2.), px(r * 2.)) }, px(r), rgba(fill), px(1.2), rgba(rim), gpui::BorderStyle::Solid));
    }
}

pub fn tank(level: f32, clock: f32, caption: Option<(String, String)>) -> impl IntoElement {
    let text = caption.is_some();
    div()
        .w(px(390.))
        .flex_none()
        .h_full()
        .relative()
        .overflow_hidden()
        .bg(linear_gradient(180., linear_color_stop(rgb(t().air.0), 0.), linear_color_stop(rgb(t().air.1), 1.)))
        .window_control_area(gpui::WindowControlArea::Drag)
        .child(canvas(|_, _, _| {}, move |b, _, window, _| paint(b, level, clock, text, window)).absolute().size_full())
        .child(div().absolute().top(px(56.)).left(px(34.)).child(img(logo_now()).w(px(322.)).h(px(89.))))
        .children(caption.map(|(big, small)| {
            div()
                .absolute()
                .left(px(34.))
                .bottom(px(30.))
                .w(relative(0.85))
                .text_color(rgb(0xffffff))
                .child(div().text_size(px(68.)).line_height(px(70.)).font_weight(gpui::FontWeight::LIGHT).child(big))
                .child(div().text_size(px(16.)).child(small))
        }))
}
