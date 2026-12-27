//! The three waters of the mod: clean, sludge and cold. The colours follow the mod's own shader and air gauges.
use gpui::{Image, ImageFormat};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, LazyLock};

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Water,
    Sludge,
    Cold,
}

pub struct Theme {
    pub kind: Kind,
    pub name: &'static str,
    /// The water, top and bottom.
    pub shallow: u32,
    pub deep: u32,
    /// The air above it, top and bottom.
    pub air: (u32, u32),
    pub ink: u32,
    pub muted: u32,
    pub paper: u32,
    pub line: u32,
    pub edge: u32,
    pub tint: u32,
    pub tint_over: u32,
    /// The colour of things to press.
    pub act: u32,
    pub act_over: u32,
    /// Behind the player's symbol, its folded sides and its lit sides.
    pub night: u32,
    pub fold: u32,
    pub lit: (u32, u32),
    /// Dark and light end of the logo.
    pub logo: (u32, u32),
}

pub static THEMES: [Theme; 3] = [
    Theme {
        kind: Kind::Water,
        name: "Water",
        shallow: 0x17b3c1,
        deep: 0x003e54,
        air: (0xf4fbfe, 0xc9e8f4),
        ink: 0x0a3346,
        muted: 0x4a6b7a,
        paper: 0xfafdfe,
        line: 0xd5e6ec,
        edge: 0x9fc3d0,
        tint: 0xe0eff4,
        tint_over: 0xc9e3eb,
        act: 0x6b4fc9,
        act_over: 0x563cab,
        night: 0x012633,
        fold: 0x0a4a5f,
        lit: (0xf2feff, 0x35cdd8),
        logo: (0x003e54, 0x0a8f9c),
    },
    Theme {
        kind: Kind::Sludge,
        name: "Sludge",
        shallow: 0x8a9422,
        deep: 0x1a1f05,
        air: (0xfbfced, 0xdde0a8),
        ink: 0x2a2c0e,
        muted: 0x62643a,
        paper: 0xfbfcf4,
        line: 0xdfe1c4,
        edge: 0xb9bd86,
        tint: 0xecedd3,
        tint_over: 0xdcdfb4,
        act: 0xa94c0c,
        act_over: 0x873a06,
        night: 0x15180a,
        fold: 0x3d4213,
        lit: (0xfffdda, 0xc3b83a),
        logo: (0x2c3006, 0x868f1e),
    },
    Theme {
        kind: Kind::Cold,
        name: "Cold",
        shallow: 0x8fcce6,
        deep: 0x0d2445,
        air: (0xffffff, 0xd6e7f6),
        ink: 0x132a4d,
        muted: 0x506789,
        paper: 0xfbfdff,
        line: 0xd8e4f1,
        edge: 0xa9c1dc,
        tint: 0xe5eef9,
        tint_over: 0xd0dff1,
        act: 0x2c62b4,
        act_over: 0x214c90,
        night: 0x0b1a33,
        fold: 0x25426c,
        lit: (0xffffff, 0x9bd4ef),
        logo: (0x15345f, 0x5aa3cf),
    },
];

static NOW: AtomicUsize = AtomicUsize::new(0);

pub fn t() -> &'static Theme {
    &THEMES[NOW.load(Relaxed)]
}
pub fn now() -> usize {
    NOW.load(Relaxed)
}
pub fn choose(i: usize) {
    NOW.store(i.min(THEMES.len() - 1), Relaxed);
}

/// The logo is drawn once in the mod's blue. The other waters get it in their own colours, light for light.
static LOGOS: [LazyLock<Arc<Image>>; 3] = [LazyLock::new(|| logo(0)), LazyLock::new(|| logo(1)), LazyLock::new(|| logo(2))];
pub fn logo_now() -> Arc<Image> {
    LOGOS[now()].clone()
}
fn logo(i: usize) -> Arc<Image> {
    let png = include_bytes!("../../assets/logo.png");
    let recoloured = || -> Option<Vec<u8>> {
        let mut im = image::load_from_memory(png).ok()?.to_rgba8();
        let light = |p: &image::Rgba<u8>| (f32::from(p[0]) * 0.3 + f32::from(p[1]) * 0.59 + f32::from(p[2]) * 0.11) / 255.;
        let (lo, hi) = im.pixels().filter(|p| p[3] > 200).map(light).fold((1f32, 0f32), |(a, b), l| (a.min(l), b.max(l)));
        let (dark, bright) = THEMES[i].logo;
        for p in im.pixels_mut() {
            let x = ((light(p) - lo) / (hi - lo)).clamp(0., 1.);
            for c in 0..3 {
                let at = |v: u32| (v >> (16 - c * 8) & 255) as f32;
                p[c] = (at(dark) + (at(bright) - at(dark)) * x) as u8;
            }
        }
        let mut out = std::io::Cursor::new(Vec::new());
        im.write_to(&mut out, image::ImageFormat::Png).ok()?;
        Some(out.into_inner())
    };
    let bytes = if i == 0 { None } else { recoloured() };
    Arc::new(Image::from_bytes(ImageFormat::Png, bytes.unwrap_or_else(|| png.to_vec())))
}
