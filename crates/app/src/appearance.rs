//! Settings › Appearance: Dark, Light or Match system.
//!
//! Sets `Theme.light`, which every Theme colour reads, and the window's
//! native appearance so the title bar matches. Under Match system the
//! computer's setting is followed, also when it changes while openDJ runs
//! (winit's `ThemeChanged`, sent on macOS and Windows; elsewhere the
//! system's look is unknown and Dark is used).
//!
//! Also Settings › Appearance › Accent color: sets `Theme.accent`, the
//! colour every lilac shade follows, from the saved `accent` (`"#rrggbb"`;
//! lilac when unset or unreadable), and keeps the DJ's own picked colour in
//! `accent_custom` so it stays offered after a swatch is picked.
//!
//! Also Settings › Appearance › Buttons: Flat (default) or Raised (`Theme.flat`).

use std::sync::atomic::{AtomicU32, AtomicU8, Ordering};
use std::time::Duration;

use serde_json::json;
use slint::winit_030::winit::window::Theme as WindowTheme;
use slint::winit_030::WinitWindowAccessor;
use slint::ComponentHandle;

use crate::{settings, AccentUi, AppWindow, LayoutsUi, Theme};

pub const KEY: &str = "appearance";
/// The accent colour, saved as `"#rrggbb"`.
pub const ACCENT_KEY: &str = "accent";
/// The DJ's own colour from the picker, saved as `"#rrggbb"`.
const CUSTOM_KEY: &str = "accent_custom";
/// Electric Lilac, the default accent.
pub const LILAC: u32 = 0xb69cff;
/// The accent's swatches, lilac first, all at lilac's OKLCH lightness so
/// text and fills keep their contrast whichever is picked.
pub const SWATCHES: [(&str, u32); 8] = [
    ("Lilac", LILAC),
    ("Blue", 0x7cb4ff),
    ("Cyan", 0x5fd4e6),
    ("Mint", 0x6fe0b0),
    ("Lime", 0xc4e66a),
    ("Amber", 0xffc35a),
    ("Coral", 0xff8a7a),
    ("Pink", 0xff8fc8),
];
/// The accent in use, `0xRRGGBB`, for colours drawn in Rust.
static ACCENT: AtomicU32 = AtomicU32::new(LILAC);
/// In Settings order; the index is what's saved.
pub const LABELS: [&str; 3] = ["Dark", "Light", "Match system"];
const DARK: u8 = 0;
const LIGHT: u8 = 1;
const SYSTEM: u8 = 2;

static MODE: AtomicU8 = AtomicU8::new(DARK);

/// Settings › Appearance › Buttons: the deck's keys Flat (the default) or
/// Raised (lit from above, a platter under the jog). Saved as the index into
/// the labels.
pub const BUTTONS_KEY: &str = "buttons";
pub const BUTTON_LABELS: [&str; 2] = ["Flat", "Raised"];
const FLAT: u8 = 0;
static BUTTONS: AtomicU8 = AtomicU8::new(FLAT);

/// The saved Buttons choice, as an index into [`BUTTON_LABELS`].
pub fn buttons() -> usize {
    BUTTONS.load(Ordering::Relaxed) as usize
}

/// Picked in Settings.
pub fn choose_buttons(app: &AppWindow, index: usize) {
    let b = index.min(1) as u8;
    BUTTONS.store(b, Ordering::Relaxed);
    settings::set(BUTTONS_KEY, json!(b));
    app.global::<Theme>().set_flat(b == FLAT);
}

/// The saved choice, as an index into [`LABELS`].
pub fn mode() -> usize {
    MODE.load(Ordering::Relaxed) as usize
}

/// Reads the saved choice and applies it, again once the window is up, as
/// the system's look can only be asked of a window that exists.
pub fn install(app: &AppWindow) {
    let saved = settings::number(KEY, 0.0).clamp(0.0, SYSTEM as f64) as u8;
    MODE.store(saved, Ordering::Relaxed);
    apply(app);
    install_accent(app);
    let b = settings::number(BUTTONS_KEY, FLAT as f64).clamp(0.0, 1.0) as u8;
    BUTTONS.store(b, Ordering::Relaxed);
    app.global::<Theme>().set_flat(b == FLAT);
    let weak = app.as_weak();
    slint::Timer::single_shot(Duration::ZERO, move || {
        if let Some(app) = weak.upgrade() {
            apply(&app);
        }
    });
}

/// Picked in Settings or the layout menu.
pub fn choose(app: &AppWindow, index: usize) {
    let m = index.min(SYSTEM as usize) as u8;
    MODE.store(m, Ordering::Relaxed);
    settings::set(KEY, json!(m));
    apply(app);
}

/// The computer switched between light and dark.
pub fn system_changed(app: &AppWindow, theme: WindowTheme) {
    if MODE.load(Ordering::Relaxed) == SYSTEM {
        app.global::<Theme>().set_light(theme == WindowTheme::Light);
    }
}

fn apply(app: &AppWindow) {
    let m = MODE.load(Ordering::Relaxed);
    let light = app
        .window()
        .with_winit_window(|w| {
            w.set_theme(match m {
                DARK => Some(WindowTheme::Dark),
                LIGHT => Some(WindowTheme::Light),
                _ => None,
            });
            match m {
                DARK => false,
                LIGHT => true,
                _ => w.theme() == Some(WindowTheme::Light),
            }
        })
        .unwrap_or(m == LIGHT);
    app.global::<Theme>().set_light(light);
    app.global::<LayoutsUi>().set_appearance(m as i32);
}

/// The accent in use, `0xRRGGBB`.
pub fn accent() -> u32 {
    ACCENT.load(Ordering::Relaxed)
}

fn rgb(v: u32) -> slint::Color {
    slint::Color::from_rgb_u8((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

fn to_u32(c: slint::Color) -> u32 {
    (c.red() as u32) << 16 | (c.green() as u32) << 8 | c.blue() as u32
}

fn hex(v: u32) -> String {
    format!("#{v:06X}")
}

fn install_accent(app: &AppWindow) {
    let ui = app.global::<AccentUi>();
    let colors: Vec<slint::Color> = SWATCHES.iter().map(|&(_, v)| rgb(v)).collect();
    let names: Vec<slint::SharedString> = SWATCHES.iter().map(|&(n, _)| n.into()).collect();
    ui.set_swatches(std::rc::Rc::new(slint::VecModel::from(colors)).into());
    ui.set_names(std::rc::Rc::new(slint::VecModel::from(names)).into());
    if let Some(c) = parse_hex(&settings::string(CUSTOM_KEY)) {
        ui.set_custom(c);
        ui.set_has_custom(true);
    }
    let saved = parse_hex(&settings::string(ACCENT_KEY)).map_or(LILAC, to_u32);
    set_accent(app, saved);
    let weak = app.as_weak();
    ui.on_chose(move |c, custom, save| {
        let Some(app) = weak.upgrade() else { return };
        choose_accent(&app, to_u32(c), custom, save);
    });
    let weak = app.as_weak();
    ui.on_hex_typed(move |text| {
        let Some(app) = weak.upgrade() else { return };
        match parse_hex(&text) {
            Some(c) => choose_accent(&app, to_u32(c), true, true),
            // Not a colour: show the accent's again.
            None => app.global::<AccentUi>().set_hex(hex(accent()).into()),
        }
    });
}

/// Shows `v` as the accent everywhere.
fn set_accent(app: &AppWindow, v: u32) {
    if ACCENT.swap(v, Ordering::Relaxed) != v {
        crate::waves::accent_changed();
        crate::wave_look::accent_changed();
    }
    app.global::<Theme>().set_accent(rgb(v));
    app.global::<AccentUi>().set_hex(hex(v).into());
}

/// A swatch or a colour from the picker (`custom`); saved when `save`, so a
/// drag shows each step but writes the settings once, at its end.
fn choose_accent(app: &AppWindow, v: u32, custom: bool, save: bool) {
    set_accent(app, v);
    let ui = app.global::<AccentUi>();
    if custom && !SWATCHES.iter().any(|&(_, s)| s == v) {
        ui.set_custom(rgb(v));
        ui.set_has_custom(true);
        if save {
            settings::set(CUSTOM_KEY, json!(hex(v)));
        }
    }
    if save {
        settings::set(ACCENT_KEY, json!(hex(v)));
    }
}

/// A lilac shade (`0..=255` per channel) moved onto the accent, as
/// `Theme.tint` does it: OKLCH lightness kept, chroma scaled by the
/// accent's (at most 1.6 times), hue turned by the angle from lilac to the
/// accent. With the accent at lilac the shade comes back unchanged.
pub fn tint(shade: [f32; 3]) -> [f32; 3] {
    let v = accent();
    if v == LILAC {
        return shade;
    }
    let c = |f: f32| f.round().clamp(0.0, 255.0) as u8;
    let s = slint::Color::from_rgb_u8(c(shade[0]), c(shade[1]), c(shade[2])).to_oklch();
    let a = rgb(v).to_oklch();
    let base = rgb(LILAC).to_oklch();
    let scale = if base.chroma > 0.0 {
        (a.chroma / base.chroma).min(1.6)
    } else {
        1.0
    };
    let out = slint::Color::from_oklch(
        s.lightness,
        s.chroma * scale,
        (s.hue + a.hue - base.hue).rem_euclid(360.0),
        1.0,
    );
    [out.red() as f32, out.green() as f32, out.blue() as f32]
}

/// `"#rrggbb"` (the `#` optional) as a colour.
fn parse_hex(s: &str) -> Option<slint::Color> {
    let h = s.trim().trim_start_matches('#');
    if h.len() != 6 || !h.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let v = u32::from_str_radix(h, 16).ok()?;
    Some(slint::Color::from_rgb_u8(
        (v >> 16) as u8,
        (v >> 8) as u8,
        v as u8,
    ))
}

#[cfg(test)]
mod tests {
    use super::{hex, parse_hex, tint, SWATCHES};

    #[test]
    fn accent_hex() {
        assert_eq!(
            parse_hex("#0a84ff"),
            Some(slint::Color::from_rgb_u8(0x0a, 0x84, 0xff))
        );
        assert_eq!(
            parse_hex(" B69CFF "),
            Some(slint::Color::from_rgb_u8(0xb6, 0x9c, 0xff))
        );
        assert_eq!(parse_hex(""), None);
        assert_eq!(parse_hex("#12345"), None);
        assert_eq!(parse_hex("#gggggg"), None);
        assert_eq!(hex(0x0a84ff), "#0A84FF");
    }

    #[test]
    fn swatches_differ_and_lilac_is_first() {
        assert_eq!(SWATCHES[0].1, super::LILAC);
        for (i, a) in SWATCHES.iter().enumerate() {
            assert!(SWATCHES[i + 1..].iter().all(|b| b.1 != a.1));
        }
        // Lilac is the default accent, so shades come back as they are.
        assert_eq!(tint([122.0, 92.0, 214.0]), [122.0, 92.0, 214.0]);
    }
}
