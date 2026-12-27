//! The player's symbol: an A of two bands with a cut foot, in one solid colour of the look, and a "/" beside it that shows the
//! music. The "/" is always whole, meets the foot of the A at one point and never overlaps it; the three strokes together read as an N.
use crate::theme::t;
use aquadimension_neptunia::music::BANDS;
use gpui::{Bounds, IntoElement, PathBuilder, Pixels, Styled, Window, canvas, point, px, rgb};

const LEFT: f32 = 181.;
const TOP: f32 = 235.;
const FOOT: f32 = 726.;
/// How far the strokes lean, sideways per step down.
const LEAN: f32 = 208. / 491.;
/// The "/": where it stands, and its width.
const SLASH: f32 = 744.;
const THICK: f32 = 141.;
const WIDE: f32 = SLASH + THICK + 208. - LEFT;
pub const SHAPE: f32 = WIDE / (FOOT - TOP);

type P = (f32, f32);

pub fn mark(levels: [f32; BANDS]) -> impl IntoElement {
    canvas(|_, _, _| {}, move |b, _, window, _| paint(b, &levels, window)).size_full()
}

fn paint(b: Bounds<Pixels>, levels: &[f32; BANDS], window: &mut Window) {
    let k = b.size.width / px(WIDE);
    let mut shape = |points: &[P], color: u32| {
        let mut p = PathBuilder::fill();
        for (i, (x, y)) in points.iter().enumerate() {
            let at = point(b.left() + px((x - LEFT) * k), b.top() + px((y - TOP) * k));
            if i == 0 { p.move_to(at) } else { p.line_to(at) }
        }
        p.close();
        if let Ok(p) = p.build() {
            window.paint_path(p, rgb(color));
        }
    };
    let (solid, dim) = (t().lit.1, t().fold);
    shape(&[(380., 235.), (452., 402.), (322., 726.), (181., 726.)], solid);
    shape(&[(396., 235.), (536., 235.), (691., 604.), (552., 604.)], solid);
    shape(&[(569., 640.), (706., 640.), (744., 726.), (605., 726.)], solid);

    let mut slice = |low: f32, high: f32, wide: f32, color: u32| {
        let x = |y: f32| SLASH + (FOOT - y) * LEAN;
        shape(&[(x(low), low), (x(low) + wide, low), (x(high) + wide, high), (x(high), high)], color);
    };
    slice(FOOT, TOP, THICK, dim);
    // low notes at the foot, high notes at the top
    let step = (FOOT - TOP) / BANDS as f32;
    for (i, level) in levels.iter().enumerate() {
        let low = FOOT - step * i as f32;
        let high = if i + 1 == BANDS { TOP } else { low - step * 0.7 };
        slice(low, high, THICK * (0.16 + 0.84 * level), solid);
    }
}
