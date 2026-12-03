//! How the decks' waveforms look: the colour scheme, the stacked bands'
//! palette, whether they are drawn whole or from the bottom up, and where
//! the large waveforms' play line (the needle) is.
//!
//! Picked in the waveforms button's drop-down and kept here, so the renderer can read it
//! every frame without reading the settings file; [`version`] changes with
//! every pick so the renderer applies it once.

use std::sync::atomic::{AtomicU32, Ordering};

use opendj_waveform::{Palette, StemLayout, Style, BAND_PALETTES, RGB_PALETTES};

use crate::settings;

pub const COLOR_KEY: &str = "waveform_color";
pub const PALETTE_KEY: &str = "waveform_palette";
/// RGB's palette: 0 Red-Amber (the default), 1 Red-Green-Blue.
pub const RGB_PALETTE_KEY: &str = "waveform_rgb_palette";
/// How the Stems look lays the stems out: 0 Stacked (the default), 1 in
/// 3 Lanes.
pub const STEM_LAYOUT_KEY: &str = "waveform_stem_layout";
/// Full or Half, for the large waveforms and the overviews alike (the key
/// keeps its first name, from when only the overview could be half).
pub const HALF_KEY: &str = "waveform_overview_half";
/// The needle: 0 in the middle, 1 a quarter in from the left.
pub const NEEDLE_KEY: &str = "waveform_needle";
/// Settings › Appearance › Size follows gain, on at first: a deck's gain
/// knob sizes its large waveform (not the overview).
pub const GAIN_KEY: &str = "waveform_follows_gain";
/// Beatgrid lines on the large waveforms: false = subtle edge ticks (upstream
/// default), true = full-height white bar lines + red beat-1 marker.
pub const BEATGRID_LINES_KEY: &str = "waveform_beatgrid_lines";
/// Vocals, in the waveforms button's drop-down: what runs along the bottom
/// of the large waveforms, one of [`VOCALS_LABELS`]. Lyrics at first.
pub const VOCALS_KEY: &str = "waveform_vocals";
/// The switches Vocals took over: Show vocals (the cyan strip) and Show
/// lyrics. Read once, when Vocals has never been picked.
const OLD_BAR_KEY: &str = "waveform_vocal_tint";
const OLD_LYRICS_KEY: &str = "waveform_lyrics";
/// What runs along the bottom of the large waveforms, never both: nothing,
/// a cyan bar where someone sings, or the timed lyrics.
pub const VOCALS_LABELS: [&str; 3] = ["Off", "Bar", "Lyrics"];
const VOCALS_BAR: u32 = 1;
const VOCALS_LYRICS: u32 = 2;
/// Phrases, in the waveforms button's drop-down: the overviews' phrase bar
/// and the large waveforms' phrase flags, each kept under its own key.
pub const PHRASES_LABELS: [&str; 4] = ["Off", "Overview", "Waveform", "Both"];
const PHRASE_BAR_KEY: &str = "phrases_visible";
const PHRASE_FLAGS_KEY: &str = "phrase_flags_visible";
/// What the 2-Deck phrase bar's blocks say (Settings › Appearance ›
/// Phrases); the large waveforms' flags always name the next phrase.
pub const PHRASE_LABELS_KEY: &str = "phrase_labels";
pub const PHRASE_LABELS: [&str; 4] = ["Off", "Type", "Type + length", "Length"];
/// Settings' Phrases switch: on shows the phrase bar and the flags.
pub const PHRASES_ON_KEY: &str = "phrases";

/// The color schemes, in the drop-down's order.
pub const COLOR_LABELS: [&str; 4] = ["RGB", "3-Band", "Stems", "Mono"];
/// What each scheme is saved as: Stems kept the 3 it had beside the Blue
/// scheme (2), which is gone; a saved Blue comes back as RGB.
const COLOR_SAVED: [u32; 4] = [0, 1, 3, 4];
/// The Shape row: mirrored about the centre line (the summary), or the
/// track's real wave at every zoom.
pub const WAVE_SHAPE_LABELS: [&str; 2] = ["Mirrored", "Real wave"];
/// The Shape: 0 Mirrored (at first), 1 Real wave.
pub const WAVE_SHAPE_KEY: &str = "waveform_shape";
/// Mono's tint: 0 the accent (at first), 1 white, 2 one of the accent
/// swatches, [`MONO_SWATCH_KEY`].
pub const MONO_TINT_KEY: &str = "waveform_mono_tint";
pub const MONO_SWATCH_KEY: &str = "waveform_mono_swatch";
pub const MONO_TINT_LABELS: [&str; 3] = ["Accent", "White", "Custom"];
/// Mono's White: a light grey, so its dim end is grey and its bright end
/// white.
const MONO_WHITE: u32 = 0xE4E8EA;
/// The stacked bands' palettes, in [`BAND_PALETTES`] order.
pub const PALETTE_LABELS: [&str; BAND_PALETTES.len()] = ["Blue-Orange-White", "Lilac-Cyan-White"];
/// The Stems look's layouts, in [`StemLayout`] order.
pub const STEM_LAYOUT_LABELS: [&str; 2] = ["Stacked", "3 Lanes"];
pub const SHAPE_LABELS: [&str; 2] = ["Full", "Half"];
/// Where the needle is, as a fraction of the waveform's width, for Center
/// and Left.
pub const NEEDLE_AT: [f32; 2] = [0.5, 0.25];

static COLOR: AtomicU32 = AtomicU32::new(0);
static PALETTE: AtomicU32 = AtomicU32::new(0);
static RGB_PALETTE: AtomicU32 = AtomicU32::new(0);
static STEM_LAYOUT: AtomicU32 = AtomicU32::new(0);
static HALF: AtomicU32 = AtomicU32::new(0);
static NEEDLE: AtomicU32 = AtomicU32::new(0);
static VERSION: AtomicU32 = AtomicU32::new(1);
static GAIN: AtomicU32 = AtomicU32::new(1);
static VOCALS: AtomicU32 = AtomicU32::new(VOCALS_LYRICS);
static WAVE_SHAPE: AtomicU32 = AtomicU32::new(0);
static MONO_TINT: AtomicU32 = AtomicU32::new(0);
static MONO_SWATCH: AtomicU32 = AtomicU32::new(0);
static BEATGRID_LINES: AtomicU32 = AtomicU32::new(1);

/// Reads the saved choices; called once at start.
pub fn load() {
    let read = |key, len: usize| (settings::number(key, 0.0).max(0.0) as usize).min(len - 1) as u32;
    let saved = settings::number(COLOR_KEY, 0.0).max(0.0) as u32;
    COLOR.store(color_from_saved(saved) as u32, Ordering::Relaxed);
    PALETTE.store(read(PALETTE_KEY, PALETTE_LABELS.len()), Ordering::Relaxed);
    RGB_PALETTE.store(read(RGB_PALETTE_KEY, RGB_PALETTES.len()), Ordering::Relaxed);
    STEM_LAYOUT.store(
        read(STEM_LAYOUT_KEY, STEM_LAYOUT_LABELS.len()),
        Ordering::Relaxed,
    );
    HALF.store(read(HALF_KEY, SHAPE_LABELS.len()), Ordering::Relaxed);
    NEEDLE.store(read(NEEDLE_KEY, NEEDLE_AT.len()), Ordering::Relaxed);
    WAVE_SHAPE.store(
        read(WAVE_SHAPE_KEY, WAVE_SHAPE_LABELS.len()),
        Ordering::Relaxed,
    );
    MONO_TINT.store(
        read(MONO_TINT_KEY, MONO_TINT_LABELS.len()),
        Ordering::Relaxed,
    );
    MONO_SWATCH.store(
        read(MONO_SWATCH_KEY, crate::appearance::SWATCHES.len()),
        Ordering::Relaxed,
    );
    GAIN.store(settings::flag(GAIN_KEY, true) as u32, Ordering::Relaxed);
    BEATGRID_LINES.store(
        settings::flag(BEATGRID_LINES_KEY, true) as u32,
        Ordering::Relaxed,
    );
    VOCALS.store(saved_vocals(), Ordering::Relaxed);
    crate::browser::set_wave_lyrics(vocals() == VOCALS_LYRICS as usize);
    VERSION.fetch_add(1, Ordering::Relaxed);
}

fn pick(cell: &AtomicU32, key: &str, index: usize, len: usize) {
    let i = index.min(len - 1) as u32;
    cell.store(i, Ordering::Relaxed);
    settings::set(key, serde_json::json!(i));
    VERSION.fetch_add(1, Ordering::Relaxed);
}

/// Vocals as saved, or from the two switches it replaced: the bar if Show
/// vocals was on (it was off at first), else the lyrics unless Show lyrics
/// was switched off.
fn saved_vocals() -> u32 {
    let saved = settings::load();
    if let Some(n) = saved[VOCALS_KEY].as_u64() {
        return (n as usize).min(VOCALS_LABELS.len() - 1) as u32;
    }
    vocals_from_switches(
        saved[OLD_BAR_KEY].as_bool().unwrap_or(false),
        saved[OLD_LYRICS_KEY].as_bool().unwrap_or(true),
    )
}

fn vocals_from_switches(bar: bool, lyrics: bool) -> u32 {
    match (bar, lyrics) {
        (true, _) => VOCALS_BAR,
        (false, true) => VOCALS_LYRICS,
        (false, false) => 0,
    }
}

/// The drop-down's scheme for a saved value: RGB for anything unknown,
/// and for the Blue scheme that was dropped.
fn color_from_saved(saved: u32) -> usize {
    COLOR_SAVED.iter().position(|&v| v == saved).unwrap_or(0)
}

pub fn choose_color(index: usize) {
    let i = index.min(COLOR_LABELS.len() - 1);
    COLOR.store(i as u32, Ordering::Relaxed);
    settings::set(COLOR_KEY, serde_json::json!(COLOR_SAVED[i]));
    VERSION.fetch_add(1, Ordering::Relaxed);
}

pub fn choose_palette(index: usize) {
    pick(&PALETTE, PALETTE_KEY, index, PALETTE_LABELS.len());
}

pub fn choose_rgb_palette(index: usize) {
    pick(&RGB_PALETTE, RGB_PALETTE_KEY, index, RGB_PALETTES.len());
}

pub fn choose_stem_layout(index: usize) {
    pick(
        &STEM_LAYOUT,
        STEM_LAYOUT_KEY,
        index,
        STEM_LAYOUT_LABELS.len(),
    );
}

/// How the Stems look lays the stems out.
pub fn stem_layout() -> StemLayout {
    match STEM_LAYOUT.load(Ordering::Relaxed) {
        1 => StemLayout::Lanes,
        _ => StemLayout::Stacked,
    }
}

pub fn choose_half(index: usize) {
    pick(&HALF, HALF_KEY, index, SHAPE_LABELS.len());
}

pub fn choose_needle(index: usize) {
    pick(&NEEDLE, NEEDLE_KEY, index, NEEDLE_AT.len());
}

pub fn choose_wave_shape(index: usize) {
    pick(&WAVE_SHAPE, WAVE_SHAPE_KEY, index, WAVE_SHAPE_LABELS.len());
}

/// Whether the large waveforms draw the real wave at every zoom. 3-Band
/// keeps its stacked bands, so never with it.
pub fn real_wave() -> bool {
    WAVE_SHAPE.load(Ordering::Relaxed) == 1 && style() != Style::Bands
}

pub fn choose_mono_tint(index: usize) {
    pick(&MONO_TINT, MONO_TINT_KEY, index, MONO_TINT_LABELS.len());
}

/// Mono's Custom tint: one of the accent swatches.
pub fn choose_mono_swatch(index: usize) {
    pick(
        &MONO_SWATCH,
        MONO_SWATCH_KEY,
        index,
        crate::appearance::SWATCHES.len(),
    );
}

/// The accent changed: Mono following it is drawn again in it.
pub fn accent_changed() {
    VERSION.fetch_add(1, Ordering::Relaxed);
}

/// Mono's tint, `0xRRGGBB`.
pub fn mono_tint() -> u32 {
    let swatches = &crate::appearance::SWATCHES;
    match MONO_TINT.load(Ordering::Relaxed) {
        1 => MONO_WHITE,
        2 => swatches[(MONO_SWATCH.load(Ordering::Relaxed) as usize).min(swatches.len() - 1)].1,
        _ => crate::appearance::accent(),
    }
}

/// Size follows gain was switched; saved by the caller.
pub fn set_follows_gain(on: bool) {
    GAIN.store(on as u32, Ordering::Relaxed);
}

pub fn follows_gain() -> bool {
    GAIN.load(Ordering::Relaxed) == 1
}

/// Switches full-height white beatgrid bar lines on the large waveforms.
pub fn choose_beatgrid_lines(on: bool) {
    BEATGRID_LINES.store(on as u32, Ordering::Relaxed);
    settings::set(BEATGRID_LINES_KEY, serde_json::json!(on));
    VERSION.fetch_add(1, Ordering::Relaxed);
}

/// Whether full-height white bar lines + red beat-1 markers are enabled.
pub fn beatgrid_lines() -> bool {
    BEATGRID_LINES.load(Ordering::Relaxed) == 1
}

/// Picks what runs along the bottom of the large waveforms, and saves it.
pub fn choose_vocals(index: usize) {
    let i = index.min(VOCALS_LABELS.len() - 1) as u32;
    VOCALS.store(i, Ordering::Relaxed);
    settings::set(VOCALS_KEY, serde_json::json!(i));
    crate::browser::set_wave_lyrics(i == VOCALS_LYRICS);
    VERSION.fetch_add(1, Ordering::Relaxed);
}

/// Which of [`VOCALS_LABELS`] is in use.
pub fn vocals() -> usize {
    VOCALS.load(Ordering::Relaxed) as usize
}

/// Whether the large waveforms mark the sung parts with a cyan bar.
pub fn show_vocals() -> bool {
    VOCALS.load(Ordering::Relaxed) == VOCALS_BAR
}

/// Whether the large waveforms label the tempo where it changes: always,
/// as only a grid whose tempo moves (Flexible, or with tempo sections)
/// has labels to show.
pub fn tempo_labels() -> bool {
    true
}

/// Which of [`PHRASES_LABELS`] the overviews' phrase bar and the large
/// waveforms' flags make.
fn phrases_index(bar: bool, flags: bool) -> usize {
    bar as usize + 2 * flags as usize
}

/// How tall a deck's waveforms are drawn for its gain knob (1 at the
/// middle, 0 to 4): unchanged unless Size follows gain is on, and then kept
/// between a quarter and twice the height so a waveform never vanishes.
pub fn gain_scale(pregain: f64) -> f32 {
    if follows_gain() {
        pregain.clamp(0.25, 2.0) as f32
    } else {
        1.0
    }
}

/// Which of [`COLOR_LABELS`] is in use.
pub fn color() -> usize {
    COLOR.load(Ordering::Relaxed) as usize
}

/// Which of [`PALETTE_LABELS`] is in use.
pub fn palette_index() -> usize {
    PALETTE.load(Ordering::Relaxed) as usize
}

/// Whether the waveforms are drawn from the bottom up.
pub fn half() -> bool {
    HALF.load(Ordering::Relaxed) == 1
}

/// Which of [`PHRASE_LABELS`] the phrase bar uses: Type unless picked.
pub fn phrase_label() -> usize {
    (settings::number(PHRASE_LABELS_KEY, 1.0).max(0.0) as usize).min(PHRASE_LABELS.len() - 1)
}

/// Which of [`WAVE_SHAPE_LABELS`] is in use.
pub fn wave_shape() -> usize {
    WAVE_SHAPE.load(Ordering::Relaxed) as usize
}

/// Whether the play line sits left rather than in the middle.
pub fn needle_left() -> bool {
    NEEDLE.load(Ordering::Relaxed) == 1
}

/// Where the large waveforms' play line is, as a fraction of their width.
pub fn needle() -> f32 {
    NEEDLE_AT[(NEEDLE.load(Ordering::Relaxed) as usize).min(NEEDLE_AT.len() - 1)]
}

/// Shows the choices in the waveforms button's drop-down and takes its
/// picks.
pub fn install(app: &crate::AppWindow) {
    use slint::ComponentHandle;
    let ui = app.global::<crate::WaveLook>();
    show(&ui);
    let weak = app.as_weak();
    let after = move |choose: &dyn Fn()| {
        choose();
        if let Some(app) = weak.upgrade() {
            show(&app.global::<crate::WaveLook>());
            app.window().request_redraw();
        }
    };
    let a = after.clone();
    ui.on_pick_color(move |i| a(&|| choose_color(i.max(0) as usize)));
    let a = after.clone();
    ui.on_pick_palette(move |i| a(&|| choose_palette(i.max(0) as usize)));
    let a = after.clone();
    ui.on_pick_rgb_palette(move |i| a(&|| choose_rgb_palette(i.max(0) as usize)));
    let a = after.clone();
    ui.on_pick_stem_layout(move |i| a(&|| choose_stem_layout(i.max(0) as usize)));
    let a = after.clone();
    ui.on_pick_half(move |half| a(&|| choose_half(half as usize)));
    let a = after.clone();
    ui.on_pick_needle_left(move |left| a(&|| choose_needle(left as usize)));
    let a = after.clone();
    ui.on_pick_wave_shape(move |i| a(&|| choose_wave_shape(i.max(0) as usize)));
    let a = after.clone();
    ui.on_pick_mono_tint(move |i| a(&|| choose_mono_tint(i.max(0) as usize)));
    let a = after.clone();
    ui.on_pick_mono_swatch(move |i| a(&|| choose_mono_swatch(i.max(0) as usize)));
    let a = after.clone();
    ui.on_pick_vocals(move |i| a(&|| choose_vocals(i.max(0) as usize)));
    let a = after.clone();
    ui.on_pick_beatgrid_lines(move |on| a(&|| choose_beatgrid_lines(on)));
    // Phrases: the overviews' bar and the large waveforms' flags.
    let phrases = app.global::<crate::PhraseView>();
    phrases.set_visible(settings::flag(PHRASE_BAR_KEY, true));
    phrases.set_waveform_visible(settings::flag(PHRASE_FLAGS_KEY, true));
    ui.set_phrases(phrases_index(phrases.get_visible(), phrases.get_waveform_visible()) as i32);
    app.global::<crate::PhraseBars>()
        .set_label(phrase_label() as i32);
    let weak = app.as_weak();
    ui.on_pick_phrases(move |i| {
        let i = (i.max(0) as usize).min(PHRASES_LABELS.len() - 1);
        let (bar, flags) = (i & 1 == 1, i & 2 == 2);
        settings::set(PHRASE_BAR_KEY, serde_json::json!(bar));
        settings::set(PHRASE_FLAGS_KEY, serde_json::json!(flags));
        if let Some(app) = weak.upgrade() {
            let phrases = app.global::<crate::PhraseView>();
            phrases.set_visible(bar);
            phrases.set_waveform_visible(flags);
            app.global::<crate::WaveLook>().set_phrases(i as i32);
            app.window().request_redraw();
        }
    });
}

fn show(ui: &crate::WaveLook) {
    ui.set_color(color() as i32);
    ui.set_palette(palette_index() as i32);
    ui.set_rgb_palette(RGB_PALETTE.load(Ordering::Relaxed) as i32);
    ui.set_stem_layout(STEM_LAYOUT.load(Ordering::Relaxed) as i32);
    ui.set_half(half());
    ui.set_needle(needle());
    ui.set_vocals(vocals() as i32);
    ui.set_wave_shape(WAVE_SHAPE.load(Ordering::Relaxed) as i32);
    ui.set_mono_tint(MONO_TINT.load(Ordering::Relaxed) as i32);
    ui.set_mono_swatch(MONO_SWATCH.load(Ordering::Relaxed) as i32);
    ui.set_beatgrid_lines(beatgrid_lines());
}

/// Changes whenever a choice does.
pub fn version() -> u32 {
    VERSION.load(Ordering::Relaxed)
}

/// The waveform style for the color scheme in use.
pub fn style() -> Style {
    match color() {
        1 => Style::Bands,
        2 => Style::Stems,
        3 => Style::Tone,
        _ => Style::Rgb,
    }
}

/// The band colours: RGB and 3-Band use the palette picked for each.
pub fn palette() -> Palette {
    match style() {
        Style::Bands => Palette::bands(palette_index()),
        Style::Rgb => Palette::rgb(RGB_PALETTE.load(Ordering::Relaxed) as usize),
        Style::Tone => {
            let v = mono_tint();
            let c = |shift: u32| ((v >> shift) & 0xFF) as f32 / 255.0;
            Palette {
                low: [c(16), c(8), c(0), 1.0],
                ..Palette::default()
            }
        }
        _ => Palette::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scheme_sets_style_and_palette() {
        COLOR.store(1, Ordering::Relaxed);
        PALETTE.store(1, Ordering::Relaxed);
        assert_eq!(style(), Style::Bands);
        assert_eq!(palette(), Palette::bands(1));
        COLOR.store(0, Ordering::Relaxed);
        assert_eq!(style(), Style::Rgb);
        assert_eq!(palette(), Palette::default());
        RGB_PALETTE.store(1, Ordering::Relaxed);
        assert_eq!(palette(), Palette::rgb(1));
        assert_ne!(palette(), Palette::default());
        RGB_PALETTE.store(0, Ordering::Relaxed);
    }

    #[test]
    fn saved_schemes_come_back_without_blue() {
        assert_eq!(color_from_saved(0), 0);
        assert_eq!(color_from_saved(1), 1);
        // The dropped Blue scheme comes back as RGB; Stems keeps its 3.
        assert_eq!(color_from_saved(2), 0);
        assert_eq!(color_from_saved(3), 2);
        assert_eq!(color_from_saved(4), 3);
        assert_eq!(color_from_saved(9), 0);
        COLOR.store(2, Ordering::Relaxed);
        assert_eq!(style(), Style::Stems);
        COLOR.store(0, Ordering::Relaxed);
    }

    #[test]
    fn mono_is_toned_in_its_tint() {
        COLOR.store(3, Ordering::Relaxed);
        assert_eq!(style(), Style::Tone);
        MONO_TINT.store(1, Ordering::Relaxed);
        assert_eq!(mono_tint(), MONO_WHITE);
        let low = palette().low;
        assert!((low[0] - 0xE4 as f32 / 255.0).abs() < 1e-6);
        MONO_TINT.store(2, Ordering::Relaxed);
        MONO_SWATCH.store(99, Ordering::Relaxed);
        let last = crate::appearance::SWATCHES.len() - 1;
        assert_eq!(mono_tint(), crate::appearance::SWATCHES[last].1);
        MONO_TINT.store(0, Ordering::Relaxed);
        assert_eq!(mono_tint(), crate::appearance::accent());
        MONO_SWATCH.store(0, Ordering::Relaxed);
        COLOR.store(0, Ordering::Relaxed);
    }

    #[test]
    fn real_wave_never_with_three_band() {
        WAVE_SHAPE.store(1, Ordering::Relaxed);
        COLOR.store(0, Ordering::Relaxed);
        assert!(real_wave());
        COLOR.store(1, Ordering::Relaxed);
        assert!(!real_wave());
        COLOR.store(0, Ordering::Relaxed);
        WAVE_SHAPE.store(0, Ordering::Relaxed);
        assert!(!real_wave());
    }

    #[test]
    fn needle_is_center_or_a_quarter_in() {
        NEEDLE.store(0, Ordering::Relaxed);
        assert_eq!(needle(), 0.5);
        NEEDLE.store(1, Ordering::Relaxed);
        assert_eq!(needle(), 0.25);
        NEEDLE.store(7, Ordering::Relaxed);
        assert_eq!(needle(), 0.25);
        NEEDLE.store(0, Ordering::Relaxed);
    }

    #[test]
    fn vocals_come_from_the_old_switches() {
        // Show vocals on wins: the bar and the lyrics never show together.
        assert_eq!(vocals_from_switches(true, true), VOCALS_BAR);
        assert_eq!(vocals_from_switches(true, false), VOCALS_BAR);
        assert_eq!(vocals_from_switches(false, true), VOCALS_LYRICS);
        assert_eq!(vocals_from_switches(false, false), 0);
    }

    #[test]
    fn phrases_pick_bar_flags_or_both() {
        assert_eq!(PHRASES_LABELS[phrases_index(false, false)], "Off");
        assert_eq!(PHRASES_LABELS[phrases_index(true, false)], "Overview");
        assert_eq!(PHRASES_LABELS[phrases_index(false, true)], "Waveform");
        assert_eq!(PHRASES_LABELS[phrases_index(true, true)], "Both");
    }

    #[test]
    fn gain_sizes_only_when_on() {
        set_follows_gain(false);
        assert_eq!(gain_scale(2.0), 1.0);
        set_follows_gain(true);
        assert_eq!(gain_scale(1.5), 1.5);
        assert_eq!(gain_scale(0.0), 0.25);
        assert_eq!(gain_scale(4.0), 2.0);
        set_follows_gain(false);
    }
}
