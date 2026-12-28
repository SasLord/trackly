//! Набор файлов значков приложения (55.4 D-15): один список для генератора и для сверки.

use link_app::app_icon::DIRECTIONS;
use link_app::badge_icons::{
    direction_colors, render, render_template, render_tile, tile_color, BadgeState,
};

/// Знак exe, установщика и ярлыка: «l в облачке», направление «Сланец» (D-12).
pub const DEFAULT: (char, u8) = ('A', 3);

pub type Png = (String, u32, Vec<u8>);
pub type Frame = (u32, Vec<u8>);

fn glyph(direction: char, shape: u8, size: u32) -> Vec<u8> {
    let color = direction_colors(direction).0;
    render(shape, color, BadgeState::Normal, size)
}

/// (имя, сторона, RGBA) всех PNG.
pub fn pngs() -> Vec<Png> {
    let (d, s) = DEFAULT;
    let mut out: Vec<Png> = [
        ("32x32.png", 32),
        ("64x64.png", 64),
        ("128x128.png", 128),
        ("128x128@2x.png", 256),
        ("icon.png", 256),
        ("Square30x30Logo.png", 30),
        ("Square44x44Logo.png", 44),
        ("Square71x71Logo.png", 71),
        ("Square89x89Logo.png", 89),
        ("Square107x107Logo.png", 107),
        ("Square142x142Logo.png", 142),
        ("Square150x150Logo.png", 150),
        ("StoreLogo.png", 50),
        ("tray/tray-normal-22.png", 22),
    ]
    .into_iter()
    .map(|(n, size)| (n.to_string(), size, glyph(d, s, size)))
    .collect();
    let gray = render(s, [0; 3], BadgeState::Gray, 22);
    out.push(("tray/tray-gray-22.png".into(), 22, gray));
    for (name, state) in [
        ("tray/tray-template.png", BadgeState::Normal),
        ("tray/tray-template-gray.png", BadgeState::Gray),
    ] {
        out.push((name.into(), 36, render_template(s, state, 36)));
    }
    for d in DIRECTIONS {
        for s in 1..=3 {
            let rgba = render_tile(s, tile_color(d), 512);
            out.push((format!("app/mac/{d}{s}.png"), 512, rgba));
        }
    }
    out
}

pub const ICO_SIZES: [u32; 9] = [16, 20, 24, 32, 40, 48, 64, 128, 256];
pub const TRAY_ICO_SIZES: [u32; 5] = [16, 20, 24, 32, 48];

/// (имя, кадры (сторона, RGBA)) всех ICO.
pub fn icos() -> Vec<(String, Vec<Frame>)> {
    let frames = |d: char, s: u8, sizes: &[u32]| -> Vec<Frame> {
        sizes.iter().map(|z| (*z, glyph(d, s, *z))).collect()
    };
    let (d, s) = DEFAULT;
    let mut out = vec![
        ("icon.ico".to_string(), frames(d, s, &ICO_SIZES)),
        (
            "tray/tray-normal.ico".to_string(),
            frames(d, s, &TRAY_ICO_SIZES),
        ),
        (
            "tray/tray-gray.ico".to_string(),
            TRAY_ICO_SIZES
                .iter()
                .map(|z| (*z, render(s, [0; 3], BadgeState::Gray, *z)))
                .collect(),
        ),
    ];
    for d in DIRECTIONS {
        for s in 1..=3 {
            out.push((format!("app/{d}{s}.ico"), frames(d, s, &ICO_SIZES)));
        }
    }
    out
}

/// Записи ICNS: тип и сторона.
pub const ICNS: [([u8; 4], u32); 8] = [
    (*b"ic11", 32),
    (*b"ic12", 64),
    (*b"ic07", 128),
    (*b"ic13", 256),
    (*b"ic08", 256),
    (*b"ic14", 512),
    (*b"ic09", 512),
    (*b"ic10", 1024),
];

pub fn icns_tile(size: u32) -> Vec<u8> {
    render_tile(DEFAULT.1, tile_color(DEFAULT.0), size)
}
