//! The advanced tutorials in Help › Tutorials: hands-on lessons for looping,
//! effects, filtering the list, Automix and the DDJ-FLX4, on the guided
//! tour's engine ([`crate::tour`]). Each points at the real control, waits
//! until the DJ has used it (on screen or on a controller) and ends with a
//! link to its page in the user guide ([`finish`]). Finishing one marks it
//! done.

use serde_json::json;
use slint::{ComponentHandle, Model};

use crate::settings;
use crate::tour::{Action, Lesson, Step, Wait};
use crate::{AppWindow, FilterUi, MixerMode, PadsUi, StoreUi};

/// A tutorial, as Help › Tutorials lists it.
#[derive(Debug)]
pub struct Tutorial {
    /// Its id in settings.
    pub id: &'static str,
    pub name: &'static str,
    /// About how long it takes, shown beside it in Help › Tutorials.
    pub minutes: u32,
    /// A controller it needs plugged in, by a word of its port name.
    pub controller: Option<&'static str>,
    pub lesson: &'static Lesson,
}

pub const TUTORIALS: [Tutorial; 18] = [
    Tutorial {
        id: "looping",
        name: "Looping",
        minutes: 3,
        controller: None,
        lesson: &LOOPING,
    },
    Tutorial {
        id: "fx",
        name: "Using FX",
        minutes: 3,
        controller: None,
        lesson: &USING_FX,
    },
    Tutorial {
        id: "filtering",
        name: "Filtering tracks",
        minutes: 3,
        controller: None,
        lesson: &FILTERING,
    },
    Tutorial {
        id: "automix",
        name: "Automix",
        minutes: 3,
        controller: None,
        lesson: &AUTOMIX,
    },
    Tutorial {
        id: "stems",
        name: "Stems",
        minutes: 3,
        controller: None,
        lesson: &STEMS,
    },
    Tutorial {
        id: "hq-stems",
        name: "High Quality Stems",
        minutes: 3,
        controller: None,
        lesson: &HQ_STEMS,
    },
    Tutorial {
        id: "instinct-mix",
        name: "Instinct: First Mix",
        minutes: 5,
        controller: None,
        lesson: &INSTINCT_MIX,
    },
    Tutorial {
        id: "instinct-looping",
        name: "Instinct: Looping",
        minutes: 3,
        controller: None,
        lesson: &INSTINCT_LOOPING,
    },
    Tutorial {
        id: "instinct-pads",
        name: "Instinct: Pads (Cues, Samples & FX)",
        minutes: 4,
        controller: None,
        lesson: &INSTINCT_PADS,
    },
    Tutorial {
        id: "instinct-shift",
        name: "Instinct: Pro Shift (Filter, Stems & Jump)",
        minutes: 4,
        controller: None,
        lesson: &INSTINCT_SHIFT,
    },
    Tutorial {
        id: "ddj-flx4",
        name: "DDJ-FLX4",
        minutes: 5,
        controller: Some("DDJ-FLX4"),
        lesson: &DDJ_FLX4,
    },
    Tutorial {
        id: "beats-and-bars",
        name: "Beats, Bars & Tempo",
        minutes: 4,
        controller: None,
        lesson: &BEATS_AND_BARS,
    },
    Tutorial {
        id: "phrasing",
        name: "Phrasing & Counting Bars",
        minutes: 4,
        controller: None,
        lesson: &PHRASING,
    },
    Tutorial {
        id: "beatmatching-ear",
        name: "Beatmatching by Ear",
        minutes: 4,
        controller: None,
        lesson: &BEATMATCHING_EAR,
    },
    Tutorial {
        id: "eq-and-levels",
        name: "EQ, Gain & Mixing Levels",
        minutes: 4,
        controller: None,
        lesson: &EQ_AND_LEVELS,
    },
    Tutorial {
        id: "track-prep",
        name: "Track Prep: Beatgrids & Hot Cues",
        minutes: 4,
        controller: None,
        lesson: &TRACK_PREP,
    },
    Tutorial {
        id: "mixing-in-key",
        name: "Mixing in Key (Camelot & Keylock)",
        minutes: 4,
        controller: None,
        lesson: &MIXING_IN_KEY,
    },
    Tutorial {
        id: "headphone-cueing",
        name: "Headphone Cueing (PFL & Cue/Mix)",
        minutes: 3,
        controller: None,
        lesson: &HEADPHONE_CUEING,
    },
];

pub fn find(id: &str) -> Option<&'static Tutorial> {
    TUTORIALS.iter().find(|t| t.id == id)
}

fn done_key(id: &str) -> String {
    format!("tutorial_done_{id}")
}

/// Whether the DJ has finished the tutorial.
pub fn done(id: &str) -> bool {
    settings::flag(&done_key(id), false)
}

pub fn mark_done(id: &str) {
    settings::set(&done_key(id), json!(true));
}

const EQ_A: &str = "[EqualizerRack1_[Channel1]_Effect1]";
const EQ_B: &str = "[EqualizerRack1_[Channel2]_Effect1]";
const CFX_A: &str = "[QuickEffectRack1_[Channel1]]";
const FX_A2: &str = "[EffectRack1_EffectUnit1_Effect2]";
const BEAT_FX: &str = "[EffectRack1_EffectUnit5_Effect1]";

/// Loads a track on deck A, or a demo track, then plays it: the start of
/// most tutorials.
const LOAD_A: Step = Step {
    target: "[Channel1],load",
    title: "Have a track on deck A",
    body: "Drag a track from the browser onto deck A, or load a demo track. If deck A \
           already has one, this step is done.",
    wait: Wait::HasTrack(0),
    action: Some(("Load demo track", Action::LoadDemo { deck: 0, demo: 0 })),
};

const PLAY_A: Step = Step {
    target: "[Channel1],play",
    title: "Press PLAY",
    body: "Deck A plays on the speakers.",
    wait: Wait::Above("[Channel1]", "play", 0.5),
    action: None,
};

/// The last tip: what was learnt, and the guide.
const fn finish(title: &'static str, body: &'static str, guide: &'static str) -> Step {
    Step {
        target: "",
        title,
        body,
        wait: Wait::Next,
        action: Some(("Open the guide", Action::Open(guide))),
    }
}

/// Set on a pad: a saved loop is hot cue type 4, as in Mixxx.
const SAVED_LOOP: Wait = Wait::Any(&[
    Wait::Above("[Channel1]", "hotcue_1_type", 3.5),
    Wait::Above("[Channel1]", "hotcue_2_type", 3.5),
    Wait::Above("[Channel1]", "hotcue_3_type", 3.5),
    Wait::Above("[Channel1]", "hotcue_4_type", 3.5),
    Wait::Above("[Channel1]", "hotcue_5_type", 3.5),
    Wait::Above("[Channel1]", "hotcue_6_type", 3.5),
    Wait::Above("[Channel1]", "hotcue_7_type", 3.5),
    Wait::Above("[Channel1]", "hotcue_8_type", 3.5),
]);

/// Any loop roll held, by the sizes the LOOP ROLL pads have.
const ROLLING: Wait = Wait::Any(&[
    Wait::Above("[Channel1]", "beatlooproll_0.0625_activate", 0.5),
    Wait::Above("[Channel1]", "beatlooproll_0.125_activate", 0.5),
    Wait::Above("[Channel1]", "beatlooproll_0.25_activate", 0.5),
    Wait::Above("[Channel1]", "beatlooproll_0.5_activate", 0.5),
    Wait::Above("[Channel1]", "beatlooproll_1_activate", 0.5),
    Wait::Above("[Channel1]", "beatlooproll_2_activate", 0.5),
    Wait::Above("[Channel1]", "beatlooproll_4_activate", 0.5),
    Wait::Above("[Channel1]", "beatlooproll_8_activate", 0.5),
]);

pub const LOOPING: Lesson = Lesson {
    layout: Some(0),
    prepare: &[
        ("[Channel1]", "play", 0.0),
        ("[Channel2]", "play", 0.0),
        ("[Channel1]", "volume", 1.0),
        ("[Channel1]", "loop_enabled", 0.0),
        ("[Channel1]", "beatloop_size", 4.0),
    ],
    keep: &[
        ("[Channel1]", "pad_slot_1"),
        ("[Channel1]", "pad_slot_2"),
        ("[Channel1]", "pad_slot_3"),
        ("[Channel1]", "pad_slot_4"),
        ("[Channel1]", "pad_slot_5"),
        ("[Channel1]", "pad_slot_6"),
        ("[Channel1]", "pad_slot_7"),
        ("[Channel1]", "pad_slot_8"),
    ],
    steps: &[
        LOAD_A,
        PLAY_A,
        Step {
            target: "[Channel1],beatloop_activate",
            title: "Loop 4 beats",
            body: "Press the 4 in the LOOP box. Deck A repeats the 4 beats from where it is, \
                   in time, until you let go.",
            wait: Wait::Above("[Channel1]", "loop_enabled", 0.5),
            action: None,
        },
        Step {
            target: "[Channel1],loop_halve",
            title: "Halve it",
            body: "Press ‹ to halve the loop to 2 beats. Halving again and again makes a \
                   build-up.",
            wait: Wait::Below("[Channel1]", "beatloop_size", 3.0),
            action: None,
        },
        Step {
            target: "[Channel1],loop_double",
            title: "Double it back",
            body: "Press › to double it back to 4 beats.",
            wait: Wait::Above("[Channel1]", "beatloop_size", 3.0),
            action: None,
        },
        Step {
            target: "[Channel1],beatloop_activate",
            title: "Let go",
            body: "Press the loop length again to leave the loop. The track plays on from \
                   there.",
            wait: Wait::Below("[Channel1]", "loop_enabled", 0.5),
            action: None,
        },
        Step {
            target: "[Channel1],loop_in",
            title: "Make your own loop",
            body: "Press IN where the loop should start, then OUT where it should end. Any \
                   length works; with quantize on, both land on a beat.",
            wait: Wait::Above("[Channel1]", "loop_enabled", 0.5),
            action: None,
        },
        Step {
            target: "[Channel1],pads",
            title: "Save it on a pad",
            body: "Click the HOT CUES tab above Deck A's pads, then press an empty pad while the \
                   loop runs. The pad keeps the loop and shows a loop sign instead of a play mark.",
            wait: SAVED_LOOP,
            action: None,
        },
        Step {
            target: "[Channel1],beatloop_activate",
            title: "Leave the loop",
            body: "Press the loop length to let go of it again.",
            wait: Wait::Below("[Channel1]", "loop_enabled", 0.5),
            action: None,
        },
        Step {
            target: "[Channel1],pads",
            title: "Jump back into it",
            body: "Press the loop's pad. Deck A jumps to the loop and plays it; press the pad \
                   once more to leave it.",
            wait: Wait::Above("[Channel1]", "loop_enabled", 0.5),
            action: None,
        },
        Step {
            target: "ui,pad_tabs_1",
            title: "Hold a loop roll",
            body: "Right-click any pad tab above Deck A's pads, pick Loop Roll, then hold a pad. \
                   It loops while you hold it; let go and the track carries on where it would have \
                   been, so you stay in time.",
            wait: ROLLING,
            action: None,
        },
        finish(
            "That's looping",
            "Loops by length, halved and doubled, your own with IN and OUT, kept on a pad, \
             and rolls. The guide has the rest, such as loops on a controller.",
            "https://opendj.app/docs/guide/looping.html",
        ),
    ],
};

fn fx_bar_shown(app: &AppWindow) -> bool {
    app.get_fx_bar_visible()
}

pub const USING_FX: Lesson = Lesson {
    layout: Some(0),
    prepare: &[
        ("[Channel1]", "play", 0.0),
        ("[Channel2]", "play", 0.0),
        ("[Channel1]", "volume", 1.0),
        ("[EffectRack1_EffectUnit1_Effect1]", "enabled", 0.0),
        (FX_A2, "enabled", 0.0),
        ("[EffectRack1_EffectUnit1_Effect3]", "enabled", 0.0),
        (FX_A2, "meta", 0.5),
        (BEAT_FX, "enabled", 0.0),
        (CFX_A, "loaded_chain_preset", 1.0),
        (CFX_A, "super1", 0.5),
    ],
    keep: &[],
    steps: &[
        LOAD_A,
        PLAY_A,
        Step {
            target: "ui,fx_button",
            title: "Show the FX bar",
            body: "The FX button in the top bar shows the effects under the decks. Turn it on \
                   if the bar is hidden.",
            wait: Wait::App(fx_bar_shown),
            action: None,
        },
        Step {
            target: "[EffectRack1_EffectUnit1_Effect2],enabled",
            title: "Turn on an effect",
            body: "Deck A's three effects sit on its side of the FX bar. Press ON on the \
                   second one.",
            wait: Wait::Above(FX_A2, "enabled", 0.5),
            action: None,
        },
        Step {
            target: "[EffectRack1_EffectUnit1_Effect2],meta",
            title: "Turn up D/W",
            body: "D/W is how much of the effect you hear, from none (D, dry) to all of it \
                   (W, wet). Turn it right.",
            wait: Wait::Above(FX_A2, "meta", 0.75),
            action: None,
        },
        Step {
            target: "[EffectRack1_EffectUnit1_Effect2],beats",
            title: "Change its length",
            body: "Effects that follow the beat, such as echo, have a length in beats: try \
                   another with the arrows. Effects without one show a slider for their main \
                   setting instead.",
            wait: Wait::Changed(FX_A2, "beats"),
            action: None,
        },
        Step {
            target: "[EffectRack1_EffectUnit1_Effect2]",
            title: "Try another effect",
            body: "Click the effect's name for the list, or step through them with the arrows \
                   beside it.",
            wait: Wait::Changed(FX_A2, "loaded_effect"),
            action: None,
        },
        Step {
            target: "[EffectRack1_EffectUnit1_Effect2],enabled",
            title: "Turn it off",
            body: "Press ON again. The effect's tail rings out, as on a mixer.",
            wait: Wait::Below(FX_A2, "enabled", 0.5),
            action: None,
        },
        Step {
            target: "[EffectRack1_EffectUnit5]",
            title: "Beat FX",
            body: "The Beat FX in the middle plays on deck 1, deck 2 or both, as on a Pioneer \
                   mixer. Pick 1, then press its ON.",
            wait: Wait::Above(BEAT_FX, "enabled", 0.5),
            action: None,
        },
        Step {
            target: "[EffectRack1_EffectUnit5_Effect1],enabled",
            title: "Turn the Beat FX off",
            body: "Press its ON again.",
            wait: Wait::Below(BEAT_FX, "enabled", 0.5),
            action: None,
        },
        Step {
            target: "[QuickEffectRack1_[Channel1]],super1",
            title: "Pick a Color FX",
            body: "Right-click deck A's filter knob to pick what the knob plays. Pick Space.",
            wait: Wait::Above(CFX_A, "loaded_chain_preset", 1.5),
            action: None,
        },
        Step {
            target: "[QuickEffectRack1_[Channel1]],super1",
            title: "Turn the knob left",
            body: "The knob's name now says which Color FX it plays. Turn it left: the effect \
                   grows the further you go.",
            wait: Wait::Below(CFX_A, "super1", 0.25),
            action: None,
        },
        Step {
            target: "[QuickEffectRack1_[Channel1]],super1",
            title: "Now right",
            body: "Turn it right past the middle. Each side plays the effect its own way.",
            wait: Wait::Above(CFX_A, "super1", 0.75),
            action: None,
        },
        Step {
            target: "[QuickEffectRack1_[Channel1]],super1",
            title: "Back to the middle",
            body: "In the middle the knob does nothing. Double-click it to snap it there.",
            wait: Wait::Both(
                &Wait::Above(CFX_A, "super1", 0.45),
                &Wait::Below(CFX_A, "super1", 0.55),
            ),
            action: None,
        },
        finish(
            "That's FX",
            "Deck effects, the Beat FX and Color FX. The guide lists every effect and what \
             its settings do.",
            "https://opendj.app/docs/guide/fx.html",
        ),
    ],
};

fn searching(app: &AppWindow) -> bool {
    !app.global::<StoreUi>().get_search_text().is_empty()
}

fn not_searching(app: &AppWindow) -> bool {
    !searching(app)
}

/// Whether a chip of `kind` (see FilterChip in filters.slint) is on.
fn chip_on(app: &AppWindow, kind: fn(i32) -> bool) -> bool {
    app.global::<FilterUi>()
        .get_chips()
        .iter()
        .any(|c| c.active && kind(c.kind))
}

/// A mix under way: the status reads "Mixing into <title>", not the
/// "Mixing into <title> in 0:12" countdown before one. (The crossfader
/// moves as soon as Automix starts, so it can't tell.)
fn mixing(app: &AppWindow) -> bool {
    is_mixing(&app.get_automix_status())
}

fn is_mixing(status: &str) -> bool {
    let countdown = status.rsplit_once(" in ").is_some_and(|(_, t)| {
        t.split_once(':').is_some_and(|(m, s)| {
            !m.is_empty() && s.len() == 2 && (m.to_owned() + s).bytes().all(|b| b.is_ascii_digit())
        })
    });
    status.starts_with("Mixing into ") && !countdown
}

fn filter_bar_shown(app: &AppWindow) -> bool {
    app.global::<FilterUi>().get_shown()
}

fn bpm_match(app: &AppWindow) -> bool {
    chip_on(app, |k| k == 2)
}

fn key_match(app: &AppWindow) -> bool {
    chip_on(app, |k| k == 3)
}

fn field_chip(app: &AppWindow) -> bool {
    chip_on(app, |k| k == 0 || k == 1)
}

fn smart_list_open(app: &AppWindow) -> bool {
    let folders = app.get_folders();
    usize::try_from(app.get_current_folder())
        .ok()
        .and_then(|i| folders.row_data(i))
        .is_some_and(|f| f.kind == 3)
}

fn nothing_narrows(app: &AppWindow) -> bool {
    !searching(app) && !app.global::<FilterUi>().get_any_active()
}

pub const FILTERING: Lesson = Lesson {
    layout: Some(0),
    prepare: &[("[Channel1]", "volume", 1.0)],
    keep: &[],
    steps: &[
        LOAD_A,
        PLAY_A,
        Step {
            target: "ui,search",
            title: "Search",
            body: "Type part of an artist or a title. The list narrows as you type. ⌘F (Ctrl+F) \
                   jumps here from anywhere.",
            wait: Wait::App(searching),
            action: None,
        },
        Step {
            target: "ui,search",
            title: "Clear it",
            body: "Press Esc, or delete what you typed.",
            wait: Wait::App(not_searching),
            action: None,
        },
        Step {
            target: "ui,filter_button",
            title: "Show the filter bar",
            body: "This button shows the filter bar over the list. It lights up while a search \
                   or a filter narrows the list.",
            wait: Wait::App(filter_bar_shown),
            action: None,
        },
        Step {
            target: "ui,chip_bpm",
            title: "Match the tempo",
            body: "Click the BPM chip on the filter bar. The list keeps the tracks near deck \
                   A's tempo; its ▾ sets how near.",
            wait: Wait::App(bpm_match),
            action: None,
        },
        Step {
            target: "ui,chip_key",
            title: "Match the key",
            body: "Click the Key chip. Now only tracks in a key that mixes with deck A are left, \
                   ready to go next.",
            wait: Wait::App(key_match),
            action: None,
        },
        Step {
            target: "ui,filter_add",
            title: "Filter by a field",
            body: "Click a chip such as Genre and tick what to keep. + puts another field on \
                   the bar.",
            wait: Wait::App(field_chip),
            action: None,
        },
        Step {
            target: "ui,save_search",
            title: "Keep it as a smart playlist",
            body: "Press Save and give it a name. A smart playlist fills itself: new tracks \
                   that match join it.",
            wait: Wait::App(smart_list_open),
            action: None,
        },
        Step {
            target: "ui,filter_clear",
            title: "Clear the filters",
            body: "Back in your collection, Clear on the filter bar lets every track back in.",
            wait: Wait::App(nothing_narrows),
            action: None,
        },
        finish(
            "That's filtering",
            "Search, tempo and key match, filter chips and smart playlists. The guide has \
             the search words, such as bpm:120-126.",
            "https://opendj.app/docs/guide/filtering.html",
        ),
    ],
};

fn automix_open(app: &AppWindow) -> bool {
    app.get_side_panel_visible() && app.get_side_tab() == 0
}

fn automix_queued(app: &AppWindow) -> bool {
    automix_open(app) && app.get_side_rows().row_count() >= 3
}

fn bars_16(app: &AppWindow) -> bool {
    app.get_automix_length() == 4
}

fn bass_swap(app: &AppWindow) -> bool {
    app.get_automix_style() == 1
}

pub const AUTOMIX: Lesson = Lesson {
    layout: Some(0),
    prepare: &[("[AutoDJ]", "enabled", 0.0)],
    keep: &[],
    steps: &[
        Step {
            target: "ui,side_automix",
            title: "Open Automix",
            body: "The panel on the right holds the Automix list. Click its Automix tab.",
            wait: Wait::App(automix_open),
            action: None,
        },
        Step {
            target: "ui,side_automix",
            title: "Queue three tracks",
            body: "Drag tracks from the list into Automix, or right-click a track and choose \
                   Add to Automix.",
            wait: Wait::App(automix_queued),
            action: None,
        },
        Step {
            target: "ui,automix_length",
            title: "Pick a length",
            body: "How long each mix lasts, in seconds or bars. Step it to 16 bars with the \
                   arrows, or press it for the list.",
            wait: Wait::App(bars_16),
            action: None,
        },
        Step {
            target: "ui,automix_style",
            title: "Pick a style",
            body: "How the tracks blend: press Style until it says Bass swap. The next track \
                   comes in without its bass, then the two swap.",
            wait: Wait::App(bass_swap),
            action: None,
        },
        Step {
            target: "ui,automix_button",
            title: "Turn Automix on",
            body: "Press the power button by its name. Automix plays the list, beatmatched, \
                   mixing each track into the next.",
            wait: Wait::Above("[AutoDJ]", "enabled", 0.5),
            action: None,
        },
        Step {
            target: "ui,automix_mix_now",
            title: "Mix now",
            body: "Automix mixes near the end of each track. Press Mix now to start the next \
                   mix straight away.",
            wait: Wait::App(mixing),
            action: None,
        },
        Step {
            target: "ui,automix_button",
            title: "Take over",
            body: "Turn Automix off and the decks are yours. What's playing keeps playing.",
            wait: Wait::Below("[AutoDJ]", "enabled", 0.5),
            action: None,
        },
        finish(
            "That's Automix",
            "A queue, its length and style, Mix now and taking over. The guide covers the \
             rest of the list, such as ordering it by key.",
            "https://opendj.app/docs/guide/automix.html",
        ),
    ],
};

const STEM_A_KICK: &str = "[Channel1_Stem1]";
const STEM_A_BASS: &str = "[Channel1_Stem2]";
const STEM_A_INSTRU: &str = "[Channel1_Stem3]";
const STEM_A_VOCAL: &str = "[Channel1_Stem4]";
const STEM_A_HIHAT: &str = "[Channel1_Stem5]";

/// Loads a real audio file onto deck A, needed for instant and HQ stems.
const LOAD_FILE_A: Step = Step {
    target: "[Channel1],load",
    title: "Load a track on deck A",
    body: "Drag a track from your library onto deck A, or press Load a track below. Stems work \
           on real audio files (MP3, WAV, FLAC, M4A). If deck A already has one, this step is \
           done.",
    wait: Wait::HasFileTrack(0),
    action: Some(("Load a track", Action::LoadLibraryFile { deck: 0, pick: 0 })),
};

fn stems_pads_open(app: &AppWindow) -> bool {
    app.global::<PadsUi>().get_deck1_page() == 4
}

fn mixer_in_stems_mode(app: &AppWindow) -> bool {
    app.global::<MixerMode>().get_mode() == 1
}

fn mixer_in_eq_mode(app: &AppWindow) -> bool {
    app.global::<MixerMode>().get_mode() == 0
}

fn deck1_hq_started_or_ready(app: &AppWindow) -> bool {
    app.get_decks()
        .row_data(0)
        .is_some_and(|d| d.stem_preparing || d.stem_hq)
}

/// Vocal unmuted, kick/bass/instruments muted (Acapella pad state).
const ACAPELLA_A: Wait = Wait::Both(
    &Wait::Below(STEM_A_VOCAL, "mute", 0.5),
    &Wait::Both(
        &Wait::Above(STEM_A_KICK, "mute", 0.5),
        &Wait::Both(
            &Wait::Above(STEM_A_BASS, "mute", 0.5),
            &Wait::Above(STEM_A_INSTRU, "mute", 0.5),
        ),
    ),
);

/// Vocal muted, kick/bass/instruments unmuted (Instrumental pad state).
const INSTRUMENTAL_A: Wait = Wait::Both(
    &Wait::Above(STEM_A_VOCAL, "mute", 0.5),
    &Wait::Both(
        &Wait::Below(STEM_A_KICK, "mute", 0.5),
        &Wait::Both(
            &Wait::Below(STEM_A_BASS, "mute", 0.5),
            &Wait::Below(STEM_A_INSTRU, "mute", 0.5),
        ),
    ),
);

/// Any stem on deck A sent into its stem effect (echo / reverb out).
const STEM_FX_SENT: Wait = Wait::Any(&[
    Wait::Above("[QuickEffectRack1_[Channel1_Stem1]]", "enabled", 0.5),
    Wait::Above("[QuickEffectRack1_[Channel1_Stem2]]", "enabled", 0.5),
    Wait::Above("[QuickEffectRack1_[Channel1_Stem3]]", "enabled", 0.5),
    Wait::Above("[QuickEffectRack1_[Channel1_Stem4]]", "enabled", 0.5),
    Wait::Above("[QuickEffectRack1_[Channel1_Stem5]]", "enabled", 0.5),
]);

pub const STEMS: Lesson = Lesson {
    layout: Some(0),
    prepare: &[
        ("[Channel1]", "play", 0.0),
        ("[Channel2]", "play", 0.0),
        ("[Channel1]", "volume", 1.0),
        ("[Channel1]", "stem_fx_mode", 0.0),
        (STEM_A_KICK, "mute", 0.0),
        (STEM_A_BASS, "mute", 0.0),
        (STEM_A_INSTRU, "mute", 0.0),
        (STEM_A_VOCAL, "mute", 0.0),
        (STEM_A_HIHAT, "mute", 0.0),
        (STEM_A_KICK, "volume", 1.0),
        (STEM_A_BASS, "volume", 1.0),
        (STEM_A_INSTRU, "volume", 1.0),
        (STEM_A_VOCAL, "volume", 1.0),
        (STEM_A_HIHAT, "volume", 1.0),
        ("[QuickEffectRack1_[Channel1_Stem1]]", "enabled", 0.0),
        ("[QuickEffectRack1_[Channel1_Stem2]]", "enabled", 0.0),
        ("[QuickEffectRack1_[Channel1_Stem3]]", "enabled", 0.0),
        ("[QuickEffectRack1_[Channel1_Stem4]]", "enabled", 0.0),
        ("[QuickEffectRack1_[Channel1_Stem5]]", "enabled", 0.0),
        ("[Mixer]", "knob_mode", 0.0),
    ],
    keep: &[
        ("[Channel1]", "pad_slot_1"),
        ("[Channel1]", "pad_slot_2"),
        ("[Channel1]", "pad_slot_3"),
        ("[Channel1]", "pad_slot_4"),
        ("[Channel1]", "pad_slot_5"),
        ("[Channel1]", "pad_slot_6"),
        ("[Channel1]", "pad_slot_7"),
        ("[Channel1]", "pad_slot_8"),
        ("[Mixer]", "knob_mode"),
    ],
    steps: &[
        LOAD_FILE_A,
        PLAY_A,
        Step {
            target: "ui,pad_tabs_1",
            title: "Open the Stems pads",
            body: "Right-click any pad tab above Deck A's pads and pick Stems. Quick stems split \
                   the track automatically a second or two after it loads.",
            wait: Wait::App(stems_pads_open),
            action: None,
        },
        Step {
            target: "[Channel1_Stem4],mute",
            title: "Mute the vocals",
            body: "Press Vocal to mute just the voice while the drums, bass, and instruments \
                   keep playing. (If the pads are dim for a moment, quick stems are still \
                   separating.)",
            wait: Wait::Above(STEM_A_VOCAL, "mute", 0.5),
            action: None,
        },
        Step {
            target: "[Channel1_Stem4],mute",
            title: "Bring the vocals back",
            body: "Press Vocal again to unmute it.",
            wait: Wait::Below(STEM_A_VOCAL, "mute", 0.5),
            action: None,
        },
        Step {
            target: "ui,stem_acapella_1",
            title: "One-tap Acapella",
            body: "Press Acapella to solo just the vocals in one click — ideal for vocal drops \
                   and live mashups over another track.",
            wait: ACAPELLA_A,
            action: None,
        },
        Step {
            target: "ui,stem_instrumental_1",
            title: "One-tap Instrumental",
            body: "Press Instrumental to cut the vocals and keep the full beat and music. Press \
                   Instrumental once more anytime to bring every stem back.",
            wait: INSTRUMENTAL_A,
            action: None,
        },
        Step {
            target: "[Channel1],stem_fx_mode",
            title: "Turn on Stems FX",
            body: "Press Stems FX. While it's lit, muting a stem echoes it out smoothly instead \
                   of cutting it dry. Right-click Stems FX anytime to pick Echo or Reverb.",
            wait: Wait::Above("[Channel1]", "stem_fx_mode", 0.5),
            action: None,
        },
        Step {
            target: "[Channel1_Stem1],mute",
            title: "Echo a stem out",
            body: "Press Kick (or any lit stem pad) to hear it echo out into space while the \
                   rest of the track keeps grooving.",
            wait: STEM_FX_SENT,
            action: None,
        },
        Step {
            target: "[Mixer],knob_mode",
            title: "Switch mixer knobs to Stems",
            body: "Click EQ in the middle of the mixer and pick STEMS. Each channel's four knobs \
                   become smooth volume controls for Hi-hat, Vocal, Kick, and Bass — and your \
                   controller's EQ knobs follow too.",
            wait: Wait::App(mixer_in_stems_mode),
            action: None,
        },
        Step {
            target: "[Channel1_Stem2],volume",
            title: "Blend a stem with its knob",
            body: "Turn deck A's Bass knob left to fade the bass smoothly instead of hard-muting \
                   it. Double-click any stem knob to snap it back to full volume.",
            wait: Wait::Changed(STEM_A_BASS, "volume"),
            action: None,
        },
        Step {
            target: "[Mixer],knob_mode",
            title: "Switch back to EQ",
            body: "Click STEMS in the middle of the mixer and pick EQ to put your High, Mid, Low, \
                   and Filter knobs back.",
            wait: Wait::App(mixer_in_eq_mode),
            action: None,
        },
        finish(
            "That's stems",
            "Muting single stems, Acapella and Instrumental pads, Stems FX echo/reverb out, and \
             smooth stem knobs on the mixer. Try Help › Tutorials › High Quality Stems next to \
             upgrade from instant stems to studio-grade HQ stems.",
            "https://opendj.app/docs/guide/stems.html",
        ),
    ],
};

pub const HQ_STEMS: Lesson = Lesson {
    layout: Some(0),
    prepare: &[
        ("[Channel1]", "volume", 1.0),
        ("[Channel1]", "stem_fx_mode", 0.0),
        (STEM_A_KICK, "mute", 0.0),
        (STEM_A_BASS, "mute", 0.0),
        (STEM_A_INSTRU, "mute", 0.0),
        (STEM_A_VOCAL, "mute", 0.0),
        (STEM_A_HIHAT, "mute", 0.0),
        (STEM_A_KICK, "volume", 1.0),
        (STEM_A_BASS, "volume", 1.0),
        (STEM_A_INSTRU, "volume", 1.0),
        (STEM_A_VOCAL, "volume", 1.0),
        (STEM_A_HIHAT, "volume", 1.0),
    ],
    keep: &[
        ("[Channel1]", "pad_slot_1"),
        ("[Channel1]", "pad_slot_2"),
        ("[Channel1]", "pad_slot_3"),
        ("[Channel1]", "pad_slot_4"),
        ("[Channel1]", "pad_slot_5"),
        ("[Channel1]", "pad_slot_6"),
        ("[Channel1]", "pad_slot_7"),
        ("[Channel1]", "pad_slot_8"),
    ],
    steps: &[
        LOAD_FILE_A,
        Step {
            target: "ui,pad_tabs_1",
            title: "Open the Stems pads",
            body: "Right-click any pad tab above Deck A's pads and pick Stems.",
            wait: Wait::App(stems_pads_open),
            action: None,
        },
        Step {
            target: "ui,stem_acapella_1",
            title: "INSTANT vs HQ",
            body: "Look at the corner badge on the Acapella pad. INSTANT uses the fast Spleeter \
                   model so stems work seconds after loading. HQ uses the studio-grade HTDemucs \
                   model for cleaner vocals, tighter bass, and much less bleed.",
            wait: Wait::Next,
            action: None,
        },
        Step {
            target: "ui,stem_acapella_1",
            title: "Prepare HQ Stems on this deck",
            body: "Right-click the Acapella pad (or any stem pad) and choose Prepare HQ Stems. \
                   It runs in the background and shows progress (HQ %) on the badge. The first \
                   time downloads the HTDemucs model once.",
            wait: Wait::App(deck1_hq_started_or_ready),
            action: None,
        },
        Step {
            target: "[Channel1],play",
            title: "Live seamless upgrade",
            body: "You don't have to stop the music: when HQ stems finish, openDJ crossfades \
                   from INSTANT to HQ live without a glitch, and the badge turns lilac HQ. \
                   They're cached on disk, so next time this track loads straight into HQ.",
            wait: Wait::Next,
            action: None,
        },
        Step {
            target: "ui,search",
            title: "Batch-prepare ahead of a set",
            body: "To prep tracks before playing: right-click any track (or multi-selection) in \
                   the browser and pick Prepare HQ Stems — or right-click any playlist or folder \
                   in the left sidebar and pick Prepare HQ Stems for All.",
            wait: Wait::Next,
            action: None,
        },
        Step {
            target: "ui,settings_button",
            title: "Stems settings and cache",
            body: "Click the Settings gear button at the top right and open Analysis. Under \
                   STEMS you can toggle Stems on load, set how many GB of HQ stems to keep \
                   (default 10 GB), and check model status. Clear cached stems anytime in \
                   Collection › Storage.",
            wait: Wait::Next,
            action: None,
        },
        Step {
            target: "",
            title: "Export NI Stem files",
            body: "Once a playlist's tracks have HQ stems ready, File › Export › Stem Files… \
                   writes standard Native Instruments .stem.m4a files you can archive or play in \
                   other DJ software.",
            wait: Wait::Next,
            action: None,
        },
        finish(
            "That's High Quality Stems",
            "Quick stems on load, studio-grade HTDemucs HQ stems on a deck or in batches from \
             your library, cache settings in Analysis, and Stem file export.",
            "https://opendj.app/docs/guide/stems.html",
        ),
    ],
};

const INSTINCT_HOTCUE_A_USED: Wait = Wait::Any(&[
    Wait::Triggered("[Channel1]", "hotcue_1_activate"),
    Wait::Triggered("[Channel1]", "hotcue_2_activate"),
    Wait::Triggered("[Channel1]", "hotcue_3_activate"),
    Wait::Triggered("[Channel1]", "hotcue_4_activate"),
    Wait::Changed("[Channel1]", "hotcue_1_enabled"),
    Wait::Changed("[Channel1]", "hotcue_2_enabled"),
    Wait::Changed("[Channel1]", "hotcue_3_enabled"),
    Wait::Changed("[Channel1]", "hotcue_4_enabled"),
]);

const INSTINCT_HOTCUE_A_CLEARED: Wait = Wait::Any(&[
    Wait::Triggered("[Channel1]", "hotcue_1_clear"),
    Wait::Triggered("[Channel1]", "hotcue_2_clear"),
    Wait::Triggered("[Channel1]", "hotcue_3_clear"),
    Wait::Triggered("[Channel1]", "hotcue_4_clear"),
]);

const INSTINCT_SAMPLE_A: Wait = Wait::Any(&[
    Wait::Triggered("[Sampler1]", "cue_gotoandplay"),
    Wait::Triggered("[Sampler2]", "cue_gotoandplay"),
    Wait::Triggered("[Sampler3]", "cue_gotoandplay"),
    Wait::Triggered("[Sampler4]", "cue_gotoandplay"),
    Wait::Above("[Sampler1]", "play", 0.5),
    Wait::Above("[Sampler2]", "play", 0.5),
    Wait::Above("[Sampler3]", "play", 0.5),
    Wait::Above("[Sampler4]", "play", 0.5),
]);

const INSTINCT_FX_TOGGLED: Wait = Wait::Any(&[
    Wait::Triggered("[EffectRack1_EffectUnit1]", "group_[Channel1]_enable"),
    Wait::Triggered("[EffectRack1_EffectUnit2]", "group_[Channel1]_enable"),
    Wait::Triggered("[EffectRack1_EffectUnit3]", "group_[Channel1]_enable"),
    Wait::Triggered("[EffectRack1_EffectUnit4]", "group_[Channel1]_enable"),
]);

/// A complete mix on the Hercules DJControl Instinct (with fixed mapping & Pro
/// Shift layer).
pub const INSTINCT_MIX: Lesson = Lesson {
    layout: Some(0),
    prepare: &[
        ("[Channel1]", "play", 0.0),
        ("[Channel2]", "play", 0.0),
        ("[Channel1]", "volume", 1.0),
        ("[Channel2]", "volume", 0.0),
        ("[Channel2]", "pfl", 0.0),
        ("[Channel2]", "sync_enabled", 0.0),
        ("[Channel1]", "vinyl_mode", 1.0),
        ("[Channel2]", "vinyl_mode", 1.0),
        ("[Master]", "crossfader", 0.0),
        (EQ_A, "parameter1", 1.0),
        (EQ_B, "parameter1", 1.0),
        (CFX_A, "super1", 0.5),
        ("[Mixer]", "knob_mode", 0.0),
    ],
    keep: &[],
    steps: &[
        Step {
            target: "[Channel1],load",
            title: "Browse & load Deck A",
            body: "Use FOLDERS / FILES in the middle to move between the sidebar and track list, \
                   UP / DOWN to pick a track, then press LOAD A.",
            wait: Wait::Loaded(0),
            action: Some(("Load a track", Action::LoadLibraryFile { deck: 0, pick: 0 })),
        },
        Step {
            target: "[Channel1],play",
            title: "PLAY/PAUSE on Deck A",
            body: "Press PLAY/PAUSE at the bottom of the left deck. Its light stays solid while \
                   playing.",
            wait: Wait::Above("[Channel1]", "play", 0.5),
            action: None,
        },
        Step {
            target: "[Channel1],cue_default",
            title: "Tap CUE",
            body: "Tap CUE on Deck A to jump back to the cue point and stop. (Holding CUE while \
                   playing is your Pro Shift key — tapping it alone cues as usual.)",
            wait: Wait::Below("[Channel1]", "play", 0.5),
            action: None,
        },
        Step {
            target: "[Channel1],play",
            title: "Play Deck A again",
            body: "Press PLAY/PAUSE and let Deck A roll.",
            wait: Wait::Above("[Channel1]", "play", 0.5),
            action: None,
        },
        Step {
            target: "[Channel1],jog",
            title: "Jog wheel: scratch & nudge",
            body: "With VINYL lit in the middle, touch the top of Jog Wheel A and move it back \
                   and forth to scratch. Spinning the outer edge (or turning VINYL off) nudges \
                   the tempo without stopping the track.",
            wait: Wait::Either(
                &Wait::Above("[Channel1]", "scratch2_enable", 0.5),
                &Wait::Triggered("[Channel1]", "jog_bend"),
            ),
            action: None,
        },
        Step {
            target: "[Channel1],rate",
            title: "PITCH knob & PITCH − / +",
            body: "Turn Deck A's endless PITCH knob (0.1% per click) or hold PITCH − / + to \
                   bend the beat. Press PITCH − and + together anytime to snap tempo back to 0%.",
            wait: Wait::Any(&[
                Wait::Changed("[Channel1]", "rate"),
                Wait::Triggered("[Channel1]", "rate_temp_up"),
                Wait::Triggered("[Channel1]", "rate_temp_down"),
            ]),
            action: None,
        },
        Step {
            target: "[Channel2],load",
            title: "Load Deck B",
            body: "Pick a second track with UP / DOWN and press LOAD B. Keep VOLUME B fader down \
                   so the crowd can't hear it yet.",
            wait: Wait::Loaded(1),
            action: Some(("Load track B", Action::LoadLibraryFile { deck: 1, pick: 1 })),
        },
        Step {
            target: "[Channel2],pfl",
            title: "Headphone CUE B & PHONES −/+",
            body: "Press CUE B in the center mixer to listen to Deck B in your headphones. Use \
                   PHONES − and + at the top center to set your headphone level.",
            wait: Wait::Above("[Channel2]", "pfl", 0.5),
            action: None,
        },
        Step {
            target: "[Channel2],sync_enabled",
            title: "SYNC Deck B (tap or hold)",
            body: "Tap SYNC on Deck B to snap its tempo and beats to Deck A once — or hold SYNC \
                   briefly to toggle Sync Lock so it stays locked.",
            wait: Wait::Either(
                &Wait::Triggered("[Channel2]", "beatsync"),
                &Wait::Above("[Channel2]", "sync_enabled", 0.5),
            ),
            action: None,
        },
        Step {
            target: "[EqualizerRack1_[Channel2]_Effect1],parameter1",
            title: "Cut Deck B's BASS",
            body: "Turn BASS B all the way left so Deck B's kick waits for the bass swap.",
            wait: Wait::Below(EQ_B, "parameter1", 0.25),
            action: None,
        },
        Step {
            target: "[Channel2],play",
            title: "Start Deck B",
            body: "Press PLAY/PAUSE on Deck B. It plays in time in your headphones.",
            wait: Wait::Above("[Channel2]", "play", 0.5),
            action: None,
        },
        Step {
            target: "[Channel2],volume",
            title: "Bring VOLUME B up",
            body: "Push VOLUME B smoothly up to the top. Both decks are now playing together.",
            wait: Wait::Above("[Channel2]", "volume", 0.85),
            action: None,
        },
        Step {
            target: "[EqualizerRack1_[Channel1]_Effect1],parameter1",
            title: "Swap the bass",
            body: "Turn BASS A all the way left, then bring BASS B back up to 12 o'clock.",
            wait: Wait::Both(
                &Wait::Below(EQ_A, "parameter1", 0.25),
                &Wait::Above(EQ_B, "parameter1", 0.75),
            ),
            action: None,
        },
        Step {
            target: "[QuickEffectRack1_[Channel1]],super1",
            title: "Filter Deck A out (Pro Shift)",
            body: "Hold CUE A (safe while playing!) and turn TREBLE A left or right to sweep \
                   Deck A's Quick Filter.",
            wait: Wait::Either(
                &Wait::Below(CFX_A, "super1", 0.25),
                &Wait::Above(CFX_A, "super1", 0.75),
            ),
            action: None,
        },
        Step {
            target: "[Channel1],volume",
            title: "Take Deck A out",
            body: "Pull VOLUME A all the way down, or slide the CROSSFADER all the way right to \
                   Deck B.",
            wait: Wait::Either(
                &Wait::Below("[Channel1]", "volume", 0.1),
                &Wait::Above("[Master]", "crossfader", 0.9),
            ),
            action: None,
        },
        finish(
            "That's a mix on the Instinct",
            "Browsing, jog wheel scratch and nudge, tempo controls, headphone CUE, SYNC tap/hold, \
             bass swap, and Pro Shift filter on your Hercules DJControl Instinct. Try the \
             Instinct: Looping, Pads, and Pro Shift tutorials next!",
            "https://opendj.app/docs/guide/controllers.html",
        ),
    ],
};

/// Looping & beatjumping on the Hercules DJControl Instinct's MODE → LOOP pads.
pub const INSTINCT_LOOPING: Lesson = Lesson {
    layout: Some(0),
    prepare: &[
        ("[Channel1]", "play", 0.0),
        ("[Channel2]", "play", 0.0),
        ("[Channel1]", "volume", 1.0),
        ("[Channel1]", "loop_enabled", 0.0),
    ],
    keep: &[],
    steps: &[
        LOAD_FILE_A,
        PLAY_A,
        Step {
            target: "[Channel1],pads",
            title: "Switch pads to LOOP mode",
            body: "Press the center MODE button on your Hercules until the LOOP light is on. On \
                   each deck: Pad 1 = LOOP IN, Pad 2 = LOOP OUT, Pad 3 = HALVE, Pad 4 = RELOOP / \
                   EXIT.",
            wait: Wait::Next,
            action: None,
        },
        Step {
            target: "[Channel1],loop_in",
            title: "Mark LOOP IN (Pad 1)",
            body: "Press PAD 1 on Deck A on a beat to mark where your loop starts. The IN button \
                   on screen lights up while waiting for OUT.",
            wait: Wait::Either(
                &Wait::Above("[Channel1]", "loop_in_pending", 0.5),
                &Wait::Triggered("[Channel1]", "loop_in"),
            ),
            action: None,
        },
        Step {
            target: "[Channel1],loop_out",
            title: "Close with LOOP OUT (Pad 2)",
            body: "Count 4 or 8 beats, then press PAD 2 on Deck A to close the loop. The loop \
                   pads light up and Deck A repeats seamlessly in time.",
            wait: Wait::Above("[Channel1]", "loop_enabled", 0.5),
            action: None,
        },
        Step {
            target: "[Channel1],loop_halve",
            title: "Halve for a build-up (Pad 3)",
            body: "Press PAD 3 on Deck A to cut the loop length in half. Tap it repeatedly \
                   before a drop to build tension!",
            wait: Wait::Either(
                &Wait::Triggered("[Channel1]", "loop_halve"),
                &Wait::Changed("[Channel1]", "loop_end_position"),
            ),
            action: None,
        },
        Step {
            target: "[Channel1],beatloop_activate",
            title: "Exit the loop (Pad 4)",
            body: "Press PAD 4 (RELOOP / EXIT) on Deck A to leave the loop and let the track \
                   play on.",
            wait: Wait::Below("[Channel1]", "loop_enabled", 0.5),
            action: None,
        },
        Step {
            target: "[Channel1],beatloop_activate",
            title: "Jump back in with Reloop (Pad 4)",
            body: "Press PAD 4 again! Deck A remembers your loop and jumps right back into it — \
                   great for extending an outro during a long transition.",
            wait: Wait::Above("[Channel1]", "loop_enabled", 0.5),
            action: None,
        },
        Step {
            target: "[Channel1],beatloop_activate",
            title: "Release the loop (Pad 4)",
            body: "Press PAD 4 once more to exit the loop.",
            wait: Wait::Below("[Channel1]", "loop_enabled", 0.5),
            action: None,
        },
        Step {
            target: "[Channel1],beatloop_back_activate",
            title: "Backward loop (Hold CUE + Pad 1)",
            body: "Want to loop the last 4 beats you just heard? Hold CUE A and press PAD 1 (or \
                   click ↺ on screen). Deck A jumps back and loops what just played. Press PAD 4 \
                   or ↺ again to exit.",
            wait: Wait::Triggered("[Channel1]", "beatloop_back_activate"),
            action: None,
        },
        Step {
            target: "[Channel1],pads",
            title: "Bonus: Beatjump (Hold CUE + PITCH)",
            body: "Hold CUE A and tap PITCH + or PITCH − to jump 4 beats forward or back in \
                   time — works in any pad mode!",
            wait: Wait::Either(
                &Wait::Triggered("[Channel1]", "beatjump_4_forward"),
                &Wait::Triggered("[Channel1]", "beatjump_4_backward"),
            ),
            action: None,
        },
        finish(
            "That's looping on the Instinct",
            "Pad 1 IN (Hold CUE + Pad 1 = Backward Loop), Pad 2 OUT, Pad 3 HALVE (Hold CUE + Pad \
             3 = Double), Pad 4 RELOOP / EXIT, plus Hold CUE + PITCH −/+ for 4-beat jumps.",
            "https://opendj.app/docs/guide/looping.html",
        ),
    ],
};

/// Hot Cues, Samples, and FX pads on the Hercules DJControl Instinct's MODE layers.
pub const INSTINCT_PADS: Lesson = Lesson {
    layout: Some(0),
    prepare: &[
        ("[Channel1]", "play", 0.0),
        ("[Channel2]", "play", 0.0),
        ("[Channel1]", "volume", 1.0),
        ("[EffectRack1_EffectUnit1_Effect1]", "enabled", 1.0),
        ("[EffectRack1_EffectUnit1_Effect1]", "meta", 0.6),
        ("[EffectRack1_EffectUnit1]", "group_[Channel1]_enable", 0.0),
    ],
    keep: &[
        ("[EffectRack1_EffectUnit1]", "group_[Channel1]_enable"),
        ("[EffectRack1_EffectUnit1_Effect1]", "enabled"),
        ("[EffectRack1_EffectUnit1_Effect1]", "meta"),
    ],
    steps: &[
        LOAD_FILE_A,
        PLAY_A,
        Step {
            target: "ui,pad_tabs_1",
            title: "Switch pads to HOT CUE mode",
            body: "Press the center MODE button on your Hercules until the CUE / HOT CUE light is \
                   on (or click the Hot Cues tab above Deck A's pads). Pads 1–4 become Hot Cues \
                   1–4 on each deck.",
            wait: Wait::Next,
            action: None,
        },
        Step {
            target: "[Channel1],pads",
            title: "Set or jump to a Hot Cue (Pad 1–4)",
            body: "Press PAD 1 (or any pad 1–4) on Deck A to drop a Hot Cue. Press a lit pad \
                   anytime to jump right back to that beat.",
            wait: INSTINCT_HOTCUE_A_USED,
            action: None,
        },
        Step {
            target: "[Channel1],pads",
            title: "Clear a Hot Cue (Hold CUE + Pad)",
            body: "Hold Deck A's CUE button (safe while playing!) and tap that pad to clear the \
                   Hot Cue.",
            wait: INSTINCT_HOTCUE_A_CLEARED,
            action: None,
        },
        Step {
            target: "ui,pad_tabs_1",
            title: "Switch pads to SAMPLE mode",
            body: "Press MODE until the SAMPLE light is on (or click the Sampler tab above Deck \
                   A's pads). Deck A's pads 1–4 trigger Samplers 1–4, and Deck B's pads 1–4 \
                   trigger Samplers 5–8.",
            wait: Wait::Next,
            action: None,
        },
        Step {
            target: "[Channel1],pads",
            title: "Trigger a Sampler pad (Pad 1–4)",
            body: "Press PAD 1, 2, 3, or 4 on Deck A to fire a sample over the mix!",
            wait: INSTINCT_SAMPLE_A,
            action: None,
        },
        Step {
            target: "ui,fx_button",
            title: "Show the FX bar",
            body: "Turn on FX in the top bar so you can see the effect units as you control them \
                   from your Hercules.",
            wait: Wait::App(fx_bar_shown),
            action: None,
        },
        Step {
            target: "[EffectRack1_EffectUnit1_Effect1],enabled",
            title: "FX mode: turn on FX 1 (Pad 1)",
            body: "Press MODE until the FX light is on, then press PAD 1 on Deck A to route \
                   Effect Unit 1 onto Deck A. (Pads 1–4 toggle Effect Units 1–4 on that deck.)",
            wait: INSTINCT_FX_TOGGLED,
            action: None,
        },
        Step {
            target: "[EffectRack1_EffectUnit1_Effect1],enabled",
            title: "Turn FX 1 back off (Pad 1)",
            body: "Press PAD 1 again to turn Effect Unit 1 off and let its tail ring out.",
            wait: INSTINCT_FX_TOGGLED,
            action: None,
        },
        finish(
            "That's the Instinct pads",
            "You've used Hot Cues (with Hold CUE + Pad to clear), Samplers 1–8, and FX Units 1–4 \
             via the center MODE button.",
            "https://opendj.app/docs/guide/controllers.html",
        ),
    ],
};

/// The custom Pro Shift Layer on the Hercules DJControl Instinct (Hold CUE).
pub const INSTINCT_SHIFT: Lesson = Lesson {
    layout: Some(0),
    prepare: &[
        ("[Channel1]", "play", 0.0),
        ("[Channel2]", "play", 0.0),
        ("[Channel1]", "volume", 1.0),
        ("[Mixer]", "knob_mode", 0.0),
        (CFX_A, "super1", 0.5),
        (STEM_A_KICK, "mute", 0.0),
        (STEM_A_BASS, "mute", 0.0),
        (STEM_A_INSTRU, "mute", 0.0),
        (STEM_A_VOCAL, "mute", 0.0),
        (STEM_A_HIHAT, "mute", 0.0),
        (STEM_A_KICK, "volume", 1.0),
        (STEM_A_BASS, "volume", 1.0),
        (STEM_A_INSTRU, "volume", 1.0),
        (STEM_A_VOCAL, "volume", 1.0),
        (STEM_A_HIHAT, "volume", 1.0),
    ],
    keep: &[("[Mixer]", "knob_mode"), ("[Channel1]", "keylock")],
    steps: &[
        LOAD_FILE_A,
        PLAY_A,
        Step {
            target: "[Channel1],cue_default",
            title: "Smart CUE Shift — safe while playing",
            body: "Your Hercules has a Pro Shift Layer on the CUE button. While a deck plays, \
                   holding CUE does NOT stop the music as long as you turn a knob or press a \
                   button before releasing CUE. Let's try each combo!",
            wait: Wait::Next,
            action: None,
        },
        Step {
            target: "[QuickEffectRack1_[Channel1]],super1",
            title: "Quick Filter: Hold CUE + TREBLE",
            body: "Hold CUE A and turn TREBLE A left (low-pass) or right (high-pass), then let \
                   go of CUE A. Notice Deck A keeps playing without interruption!",
            wait: Wait::Either(
                &Wait::Below(CFX_A, "super1", 0.3),
                &Wait::Above(CFX_A, "super1", 0.7),
            ),
            action: None,
        },
        Step {
            target: "[QuickEffectRack1_[Channel1]],super1",
            title: "Center the Filter again",
            body: "Hold CUE A and bring TREBLE A back to 12 o'clock (or double-click Filter on \
                   screen) so the full sound comes back.",
            wait: Wait::Both(
                &Wait::Above(CFX_A, "super1", 0.42),
                &Wait::Below(CFX_A, "super1", 0.58),
            ),
            action: None,
        },
        Step {
            target: "[EqualizerRack1_[Channel1]_Effect1],parameter2",
            title: "Vocal Stem: Hold CUE + MID",
            body: "Hold CUE A and turn MID A left to smoothly fade out the vocals while the beat \
                   rides on — right from EQ mode! (Allow a second after load for quick stems.)",
            wait: Wait::Changed(STEM_A_VOCAL, "volume"),
            action: None,
        },
        Step {
            target: "[EqualizerRack1_[Channel1]_Effect1],parameter1",
            title: "Bass Stem: Hold CUE + BASS",
            body: "Now hold CUE A and turn BASS A left to smoothly dial down the bass stem. \
                   (Tip: if the mixer is in Stems mode, CUE + TREBLE is Vocal and CUE + MID is \
                   Kick.)",
            wait: Wait::Changed(STEM_A_BASS, "volume"),
            action: None,
        },
        Step {
            target: "[Channel1],pads",
            title: "Beatjump ±4: Hold CUE + PITCH",
            body: "Hold CUE A and tap PITCH + (forward 4 beats) or PITCH − (back 4 beats) to \
                   jump cleanly in time.",
            wait: Wait::Either(
                &Wait::Triggered("[Channel1]", "beatjump_4_forward"),
                &Wait::Triggered("[Channel1]", "beatjump_4_backward"),
            ),
            action: None,
        },
        Step {
            target: "[Channel1],sync_enabled",
            title: "Keylock: Hold CUE + SYNC",
            body: "Hold CUE A and tap SYNC to toggle Keylock on or off. With Keylock on, \
                   changing tempo keeps vocals in their original musical key.",
            wait: Wait::Changed("[Channel1]", "keylock"),
            action: None,
        },
        Step {
            target: "[Channel1],rate",
            title: "Bonus: Reset tempo (PITCH − and +)",
            body: "Press PITCH − and PITCH + on Deck A at the same time to snap Deck A's tempo \
                   instantly back to 0.0%.",
            wait: Wait::Triggered("[Channel1]", "rate_set_zero"),
            action: None,
        },
        finish(
            "You've mastered Pro Shift",
            "Hold CUE + TREBLE (Filter), MID (Vocal stem), BASS (Bass stem), PITCH −/+ \
             (Beatjump ±4), SYNC (Keylock), and Hot Cue pads (Clear) — all safe while playing!",
            "https://opendj.app/docs/guide/controllers.html",
        ),
    ],
};

/// A hot cue set on deck B since the step began.
const NEW_CUE_B: Wait = Wait::Any(&[
    Wait::Changed("[Channel2]", "hotcue_1_enabled"),
    Wait::Changed("[Channel2]", "hotcue_2_enabled"),
    Wait::Changed("[Channel2]", "hotcue_3_enabled"),
    Wait::Changed("[Channel2]", "hotcue_4_enabled"),
    Wait::Changed("[Channel2]", "hotcue_5_enabled"),
    Wait::Changed("[Channel2]", "hotcue_6_enabled"),
    Wait::Changed("[Channel2]", "hotcue_7_enabled"),
    Wait::Changed("[Channel2]", "hotcue_8_enabled"),
]);

/// A sampler pad playing: deck B's pads play the second bank's sounds or
/// the first's.
const SAMPLE_PLAYING: Wait = Wait::Any(&[
    Wait::Above("[Sampler1]", "play", 0.5),
    Wait::Above("[Sampler2]", "play", 0.5),
    Wait::Above("[Sampler3]", "play", 0.5),
    Wait::Above("[Sampler4]", "play", 0.5),
    Wait::Above("[Sampler5]", "play", 0.5),
    Wait::Above("[Sampler6]", "play", 0.5),
    Wait::Above("[Sampler7]", "play", 0.5),
    Wait::Above("[Sampler8]", "play", 0.5),
    Wait::Above("[Sampler9]", "play", 0.5),
    Wait::Above("[Sampler10]", "play", 0.5),
    Wait::Above("[Sampler11]", "play", 0.5),
    Wait::Above("[Sampler12]", "play", 0.5),
    Wait::Above("[Sampler13]", "play", 0.5),
    Wait::Above("[Sampler14]", "play", 0.5),
    Wait::Above("[Sampler15]", "play", 0.5),
    Wait::Above("[Sampler16]", "play", 0.5),
]);

/// A mix on the DDJ-FLX4, each step on its own controls. The tips point at
/// the same controls on screen, which move as the controller does.
pub const DDJ_FLX4: Lesson = Lesson {
    layout: Some(0),
    prepare: &[
        ("[Channel1]", "play", 0.0),
        ("[Channel2]", "play", 0.0),
        ("[Channel1]", "volume", 1.0),
        ("[Channel2]", "volume", 0.0),
        ("[Channel2]", "pfl", 0.0),
        ("[Channel2]", "sync_enabled", 0.0),
        ("[Channel2]", "loop_enabled", 0.0),
        ("[Master]", "crossfader", 0.0),
        (EQ_A, "parameter1", 1.0),
        (EQ_B, "parameter1", 1.0),
        (CFX_A, "super1", 0.5),
        (BEAT_FX, "enabled", 0.0),
        ("[Mixer]", "knob_mode", 0.0),
    ],
    keep: &[],
    steps: &[
        Step {
            target: "[Channel1],load",
            title: "Load deck 1",
            body: "Turn the browse knob in the middle to pick a track, then press LOAD on \
                   the left.",
            wait: Wait::Loaded(0),
            action: Some(("Load demo track", Action::LoadDemo { deck: 0, demo: 0 })),
        },
        Step {
            target: "[Channel1],play",
            title: "PLAY/PAUSE",
            body: "Press PLAY/PAUSE on the left deck. Its light blinks while paused.",
            wait: Wait::Above("[Channel1]", "play", 0.5),
            action: None,
        },
        Step {
            target: "[Channel1],cue_default",
            title: "CUE",
            body: "Press CUE: the deck jumps back to the cue point and stops. Then press \
                   PLAY/PAUSE again.",
            wait: Wait::Below("[Channel1]", "play", 0.5),
            action: None,
        },
        Step {
            target: "[Channel1],play",
            title: "Play again",
            body: "Press PLAY/PAUSE and let deck 1 play.",
            wait: Wait::Above("[Channel1]", "play", 0.5),
            action: None,
        },
        Step {
            target: "[Channel1],jog",
            title: "Scratch",
            body: "Touch the top of the left jog wheel and move it back and forth. Turning \
                   the outer ring instead nudges the tempo, to fix a drift.",
            wait: Wait::Above("[Channel1]", "scratch2_enable", 0.5),
            action: None,
        },
        Step {
            target: "[Channel2],load",
            title: "Load deck 2",
            body: "Pick the next track with the browse knob and press LOAD on the right. Its \
                   channel fader is down, so nobody hears it yet.",
            wait: Wait::Loaded(1),
            action: Some(("Load demo track", Action::LoadDemo { deck: 1, demo: 1 })),
        },
        Step {
            target: "[Channel2],pfl",
            title: "Headphones CUE",
            body: "Press CUE above deck 2's channel fader to hear it in your headphones. The \
                   HEADPHONES MIXING knob blends it with the main mix.",
            wait: Wait::Above("[Channel2]", "pfl", 0.5),
            action: None,
        },
        Step {
            target: "[Channel2],sync_enabled",
            title: "BEAT SYNC",
            body: "Press BEAT SYNC on the right deck. Deck 2 takes deck 1's tempo and \
                   stays in time with it.",
            wait: Wait::Above("[Channel2]", "sync_enabled", 0.5),
            action: None,
        },
        Step {
            target: "[EqualizerRack1_[Channel2]_Effect1],parameter1",
            title: "Deck 2's LOW down",
            body: "Turn LOW on channel 2 all the way left, so its bass waits.",
            wait: Wait::Below(EQ_B, "parameter1", 0.25),
            action: None,
        },
        Step {
            target: "[Channel2],play",
            title: "Start deck 2",
            body: "Press PLAY/PAUSE on the right deck. It plays in time, in your headphones.",
            wait: Wait::Above("[Channel2]", "play", 0.5),
            action: None,
        },
        Step {
            target: "[Channel2],volume",
            title: "Channel fader up",
            body: "Push channel 2's fader slowly up. Both decks play now.",
            wait: Wait::Above("[Channel2]", "volume", 0.85),
            action: None,
        },
        Step {
            target: "[EqualizerRack1_[Channel1]_Effect1],parameter1",
            title: "Swap the bass",
            body: "Turn channel 1's LOW all the way down, then channel 2's back to the middle.",
            wait: Wait::Both(
                &Wait::Below(EQ_A, "parameter1", 0.25),
                &Wait::Above(EQ_B, "parameter1", 0.75),
            ),
            action: None,
        },
        Step {
            target: "[QuickEffectRack1_[Channel1]],super1",
            title: "Filter deck 1 away",
            body: "Turn channel 1's CFX knob: left takes the highs away, right the lows. SHIFT \
                   + SMART CFX picks another Color FX for it.",
            wait: Wait::Either(
                &Wait::Below(CFX_A, "super1", 0.2),
                &Wait::Above(CFX_A, "super1", 0.8),
            ),
            action: None,
        },
        Step {
            target: "[Channel1],volume",
            title: "Deck 1 out",
            body: "Pull channel 1's fader down, or slide the crossfader to the right.",
            wait: Wait::Either(
                &Wait::Below("[Channel1]", "volume", 0.1),
                &Wait::Above("[Master]", "crossfader", 0.9),
            ),
            action: None,
        },
        Step {
            target: "[Channel2],pads",
            title: "HOT CUE",
            body: "Press HOT CUE above deck 2's pads, then an empty pad to set a hot cue. \
                   Press it again to jump back to it.",
            wait: NEW_CUE_B,
            action: None,
        },
        Step {
            target: "[Channel2],pads",
            title: "BEAT LOOP",
            body: "Hold SHIFT and press BEAT JUMP for BEAT LOOP, then press a pad: each loops \
                   a length, 1/4 beat on the first up to 32 on the last. Press it again to \
                   leave.",
            wait: Wait::Above("[Channel2]", "loop_enabled", 0.5),
            action: None,
        },
        Step {
            target: "[Channel2],pads",
            title: "SAMPLER",
            body: "Press SAMPLER, then a pad to play a sound over the mix.",
            wait: SAMPLE_PLAYING,
            action: None,
        },
        Step {
            target: "[EffectRack1_EffectUnit5]",
            title: "Beat FX",
            body: "BEAT FX SELECT picks the effect, CH SELECT the channel and the beat \
                   buttons its length. Press ON/OFF and turn LEVEL/DEPTH.",
            wait: Wait::Above(BEAT_FX, "enabled", 0.5),
            action: None,
        },
        Step {
            target: "[EffectRack1_EffectUnit5_Effect1],enabled",
            title: "Beat FX off",
            body: "Press ON/OFF again.",
            wait: Wait::Below(BEAT_FX, "enabled", 0.5),
            action: None,
        },
        finish(
            "That's the DDJ-FLX4",
            "A whole mix on the controller, with its pads and effects. The guide shows \
             every button, with SHIFT.",
            "https://opendj.app/docs/guide/controllers/ddj-flx4.html",
        ),
    ],
};

/// Any beat jump on deck A (button, pad, controller shortcut, or action).
const BEATJUMP_A_USED: Wait = Wait::Any(&[
    Wait::Triggered("[Channel1]", "beatjump"),
    Wait::Triggered("[Channel1]", "beatjump_forward"),
    Wait::Triggered("[Channel1]", "beatjump_backward"),
    Wait::Triggered("[Channel1]", "beatjump_4_forward"),
    Wait::Triggered("[Channel1]", "beatjump_8_forward"),
    Wait::Triggered("[Channel1]", "beatjump_16_forward"),
    Wait::Triggered("[Channel1]", "beatjump_32_forward"),
    Wait::Triggered("[Channel1]", "beatjump_4_backward"),
    Wait::Triggered("[Channel1]", "beatjump_8_backward"),
    Wait::Triggered("[Channel1]", "beatjump_16_backward"),
    Wait::Triggered("[Channel1]", "beatjump_32_backward"),
]);

/// DJ fundamentals: beats, bars (4 beats), BPM, and nudging timing.
pub const BEATS_AND_BARS: Lesson = Lesson {
    layout: Some(0),
    prepare: &[
        ("[Channel1]", "play", 0.0),
        ("[Channel2]", "play", 0.0),
        ("[Channel1]", "volume", 1.0),
        ("[Channel2]", "volume", 0.0),
        ("[Channel1]", "loop_enabled", 0.0),
        ("[Channel1]", "beatloop_size", 4.0),
        ("[Channel1]", "rate", 0.0),
        ("[Channel2]", "sync_enabled", 0.0),
        ("[Master]", "crossfader", 0.0),
    ],
    keep: &[],
    steps: &[
        LOAD_FILE_A,
        PLAY_A,
        Step {
            target: "ui,beat_strip_1",
            title: "Count 1, 2, 3, 4 (one bar)",
            body: "Listen for the steady kick drum and watch the beat bar here. Every four kicks \
                   is one bar: 1, 2, 3, 4. Beat 1 (the downbeat) is where new sounds land, marked \
                   by the taller white line on the waveform.",
            wait: Wait::Next,
            action: None,
        },
        Step {
            target: "[Channel1],cue_default",
            title: "Jump back to Beat 1 with CUE",
            body: "Press CUE on Deck A to return to its cue point and pause. When a track loads, \
                   openDJ usually sets CUE on the first beat so you always have a clean starting \
                   point.",
            wait: Wait::Below("[Channel1]", "play", 0.5),
            action: None,
        },
        Step {
            target: "[Channel1],play",
            title: "Start right on Beat 1",
            body: "Press PLAY on Deck A to start from Beat 1 again. Try counting 1-2-3-4 out loud \
                   along with the kick.",
            wait: Wait::Above("[Channel1]", "play", 0.5),
            action: None,
        },
        Step {
            target: "[Channel1],beatloop_activate",
            title: "Hear one full bar in a loop",
            body: "Press the 4-beat loop button (or your controller's loop button) to repeat a \
                   single bar. Notice how 1-2-3-4 wraps straight back to 1 without stumbling.",
            wait: Wait::Above("[Channel1]", "loop_enabled", 0.5),
            action: None,
        },
        Step {
            target: "[Channel1],loop_double",
            title: "Double it to 2 bars (8 beats)",
            body: "Click › (or Double Loop) to stretch the loop to 8 beats (2 bars). Longer \
                   grooves in house, hip-hop, and pop repeat every 2, 4, or 8 bars.",
            wait: Wait::Either(
                &Wait::Triggered("[Channel1]", "loop_double"),
                &Wait::Above("[Channel1]", "beatloop_size", 5.0),
            ),
            action: None,
        },
        Step {
            target: "[Channel1],beatloop_activate",
            title: "Exit the loop",
            body: "Press the active loop button again to leave the loop and let the track keep \
                   playing.",
            wait: Wait::Below("[Channel1]", "loop_enabled", 0.5),
            action: None,
        },
        Step {
            target: "[Channel1],rate",
            title: "BPM is the track's speed",
            body: "Move Deck A's tempo slider or pitch knob. BPM (beats per minute) is how many \
                   kicks happen per minute: around 90 for hip-hop, 125 for house, 140 for dubstep \
                   or techno. Two tracks need the same BPM before their beats can stay together.",
            wait: Wait::Any(&[
                Wait::Changed("[Channel1]", "rate"),
                Wait::Triggered("[Channel1]", "rate_temp_up"),
                Wait::Triggered("[Channel1]", "rate_temp_down"),
            ]),
            action: None,
        },
        Step {
            target: "[Channel1],jog",
            title: "Nudge timing with the jog wheel",
            body: "Give the outer edge of Deck A's jog wheel (or the platter on screen) a gentle \
                   push forward or back. Even at the exact same BPM, two kicks can still sit half \
                   a beat apart. Nudging slides them into line without changing the BPM.",
            wait: Wait::Any(&[
                Wait::Triggered("[Channel1]", "jog_bend"),
                Wait::Triggered("[Channel1]", "jog"),
                Wait::Above("[Channel1]", "scratch2_enable", 0.5),
            ]),
            action: None,
        },
        Step {
            target: "[Channel2],load",
            title: "Load a second track on Deck B",
            body: "Load another track onto Deck B so you can compare two beat grids.",
            wait: Wait::Loaded(1),
            action: Some(("Load track B", Action::LoadLibraryFile { deck: 1, pick: 1 })),
        },
        Step {
            target: "[Channel2],sync_enabled",
            title: "Match BPM with SYNC",
            body: "Press SYNC on Deck B. Its BPM matches Deck A right away. SYNC is great while \
                   you learn phrasing and EQ; when you're ready to match speeds manually, try \
                   Beatmatching by Ear.",
            wait: Wait::Either(
                &Wait::Triggered("[Channel2]", "beatsync"),
                &Wait::Above("[Channel2]", "sync_enabled", 0.5),
            ),
            action: None,
        },
        finish(
            "That's beats, bars, and tempo",
            "4 beats make 1 bar, BPM is speed, and nudging lines up the kicks. Next, try \
             Help › Tutorials › Phrasing & Counting Bars to see how bars group into 8-bar \
             sections.",
            "https://opendj.app/docs/guide/mixing.html",
        ),
    ],
};

/// DJ fundamentals: 8-bar song sections (phrases), reading the bar strip, and
/// dropping Deck B on Bar 1 with its fader right away.
pub const PHRASING: Lesson = Lesson {
    layout: Some(0),
    prepare: &[
        ("[Channel1]", "play", 0.0),
        ("[Channel2]", "play", 0.0),
        ("[Channel1]", "volume", 1.0),
        ("[Channel2]", "volume", 0.0),
        ("[Channel2]", "pfl", 0.0),
        ("[Channel2]", "sync_enabled", 0.0),
        ("[Channel1]", "loop_enabled", 0.0),
        ("[Channel2]", "loop_enabled", 0.0),
        ("[Master]", "crossfader", 0.0),
        (EQ_A, "parameter1", 1.0),
        (EQ_B, "parameter1", 1.0),
        ("[Mixer]", "knob_mode", 0.0),
    ],
    keep: &[],
    steps: &[
        LOAD_FILE_A,
        PLAY_A,
        Step {
            target: "ui,overview_1",
            title: "Songs are built in 8-bar phrases",
            body: "Look at the full-track overview here. Notice how the waveform changes in neat \
                   chunks: intro, verse, buildup, drop, outro. Most dance and pop tracks change \
                   every 8 bars (32 beats) or 16 bars. Each block is a phrase. Hover over the \
                   colored blocks to see section names.",
            wait: Wait::Next,
            action: None,
        },
        Step {
            target: "ui,beat_strip_1",
            title: "Read the bar counter",
            body: "You don't have to count to 32 in your head. Watch this strip as Deck A plays: \
                   it shows the current beat and bar and counts down to the next phrase boundary. \
                   When it hits Bar 1, something in the track usually starts, drops, or pulls \
                   back.",
            wait: Wait::Next,
            action: None,
        },
        Step {
            target: "ui,pad_tabs_1",
            title: "Jump ahead in phrase-sized steps",
            body: "Click the Beat Jump tab above Deck A's pads, then press +16 or +32 to hop \
                   forward 4 or 8 bars at a time (or Hold CUE + PITCH + on Hercules). Jumping in \
                   multiples of 16 or 32 beats keeps you locked to the phrasing so you can reach \
                   an outro quickly without losing Bar 1.",
            wait: BEATJUMP_A_USED,
            action: None,
        },
        Step {
            target: "[Channel2],load",
            title: "Load Deck B and leave it paused on Beat 1",
            body: "Load your next track onto Deck B. Keep Deck B's fader down and leave it paused \
                   on Beat 1 for now so we can drop it right on Deck A's next Bar 1.",
            wait: Wait::Loaded(1),
            action: Some(("Load track B", Action::LoadLibraryFile { deck: 1, pick: 1 })),
        },
        Step {
            target: "[Channel2],sync_enabled",
            title: "Sync Deck B's tempo",
            body: "Press SYNC on Deck B so both tracks share the same BPM while we focus purely \
                   on phrasing.",
            wait: Wait::Either(
                &Wait::Triggered("[Channel2]", "beatsync"),
                &Wait::Above("[Channel2]", "sync_enabled", 0.5),
            ),
            action: None,
        },
        Step {
            target: "[EqualizerRack1_[Channel2]_Effect1],parameter1",
            title: "Cut Deck B's bass first",
            body: "Turn Deck B's Bass (LOW) knob all the way left. That lets you raise Deck B's \
                   fader cleanly right on Bar 1 without two basslines clashing.",
            wait: Wait::Below(EQ_B, "parameter1", 0.25),
            action: None,
        },
        Step {
            target: "[Channel2],play",
            title: "Wait for Bar 1, then press PLAY on B",
            body: "Watch Deck A's beat strip count through Bar 7 and Bar 8. The instant Deck A \
                   hits Bar 1 of the new phrase, press PLAY on Deck B. Starting B's Bar 1 on A's \
                   Bar 1 lines up both songs' sections.",
            wait: Wait::Above("[Channel2]", "play", 0.5),
            action: None,
        },
        Step {
            target: "[Channel2],volume",
            title: "Bring Deck B's fader up right away",
            body: "Push Deck B's volume fader up smoothly right as it starts. Note for DJ Coach: \
                   phrasing is scored the moment Deck B's fader enters the mix. If you start B \
                   early in headphones and raise its fader 2 bars later, B enters on Bar 3 \
                   instead of Bar 1.",
            wait: Wait::Above("[Channel2]", "volume", 0.85),
            action: None,
        },
        Step {
            target: "[EqualizerRack1_[Channel1]_Effect1],parameter1",
            title: "Swap bass on the next Bar 1",
            body: "Let both tracks ride together to the end of the 8-bar phrase. Right on the \
                   next Bar 1, turn Deck A's Bass down and bring Deck B's Bass back to 12 \
                   o'clock. Hear how natural the handover sounds on Bar 1.",
            wait: Wait::Both(
                &Wait::Below(EQ_A, "parameter1", 0.25),
                &Wait::Above(EQ_B, "parameter1", 0.75),
            ),
            action: None,
        },
        Step {
            target: "[Channel1],volume",
            title: "Fade Deck A out as its phrase ends",
            body: "Pull Deck A's volume fader down smoothly as the phrase wraps up. Deck B now \
                   owns the floor.",
            wait: Wait::Either(
                &Wait::Below("[Channel1]", "volume", 0.1),
                &Wait::Above("[Master]", "crossfader", 0.9),
            ),
            action: None,
        },
        finish(
            "That's phrasing",
            "Match Bar 1 of Deck B to Bar 1 of Deck A, bring Deck B's fader up right on the \
             phrase, and swap bass or fade out on the next Bar 1. Try DJ Coach Lesson 2 \
             (Counting phrases) now to test your timing.",
            "https://opendj.app/docs/guide/mixing.html",
        ),
    ],
};

/// DJ fundamentals: matching tempo and aligning kicks by ear without SYNC.
pub const BEATMATCHING_EAR: Lesson = Lesson {
    layout: Some(0),
    prepare: &[
        ("[Channel1]", "play", 0.0),
        ("[Channel2]", "play", 0.0),
        ("[Channel1]", "volume", 1.0),
        ("[Channel2]", "volume", 0.0),
        ("[Channel2]", "pfl", 0.0),
        ("[Channel1]", "sync_enabled", 0.0),
        ("[Channel2]", "sync_enabled", 0.0),
        ("[Channel2]", "rate", 0.0),
        ("[Master]", "crossfader", 0.0),
    ],
    keep: &[],
    steps: &[
        LOAD_FILE_A,
        PLAY_A,
        Step {
            target: "[Channel2],load",
            title: "Load Deck B with SYNC off",
            body: "Load a second track on Deck B (similar BPM makes this much easier at first). \
                   Keep Deck B's volume fader all the way down so only you hear it while \
                   matching.",
            wait: Wait::Loaded(1),
            action: Some(("Load track B", Action::LoadLibraryFile { deck: 1, pick: 1 })),
        },
        Step {
            target: "[Channel2],pfl",
            title: "Listen to Deck B in headphones",
            body: "Turn on headphone CUE (PFL) on Deck B. With one ear on your headphones and \
                   one on the speakers (or Cue/Master blended in headphones), you can hear both \
                   kicks together.",
            wait: Wait::Above("[Channel2]", "pfl", 0.5),
            action: None,
        },
        Step {
            target: "[Channel2],play",
            title: "Start Deck B and listen for drift",
            body: "Press PLAY on Deck B without touching SYNC. Listen to the two kicks: if they \
                   sound like galloping horses ('ba-dum, ba-dum') and keep sliding apart, their \
                   speeds don't match yet.",
            wait: Wait::Above("[Channel2]", "play", 0.5),
            action: None,
        },
        Step {
            target: "[Channel2],rate",
            title: "Step 1: Match speed first (Pitch)",
            body: "Move Deck B's tempo slider or pitch knob. Ignore whether the beats line up \
                   yet; only listen for whether Deck B is creeping ahead (too fast, slow it down) \
                   or falling behind (too slow, speed it up). When the gap stops changing, the \
                   speed matches.",
            wait: Wait::Changed("[Channel2]", "rate"),
            action: None,
        },
        Step {
            target: "[Channel2],jog",
            title: "Step 2: Line up the kicks (Jog edge)",
            body: "Nudge the outer edge of Deck B's jog wheel (or tap PITCH − / +) in small \
                   pushes until the two kicks land as one solid thump. Push forward if B is late, \
                   pull back if it's early. Listen for 4 bars; if it drifts again, make a tiny \
                   pitch tweak.",
            wait: Wait::Any(&[
                Wait::Triggered("[Channel2]", "jog_bend"),
                Wait::Triggered("[Channel2]", "jog"),
                Wait::Above("[Channel2]", "scratch2_enable", 0.5),
                Wait::Triggered("[Channel2]", "rate_temp_up"),
                Wait::Triggered("[Channel2]", "rate_temp_down"),
            ]),
            action: None,
        },
        Step {
            target: "ui,beat_strip_2",
            title: "Check your ears on the beat bar",
            body: "Glance at both decks' beat bars to verify what you heard. When both beat \
                   markers tick together and stay locked across 4 bars, you've beatmatched by \
                   ear.",
            wait: Wait::Next,
            action: None,
        },
        Step {
            target: "[Channel2],cue_default",
            title: "Step 3: Park Deck B back on Beat 1",
            body: "Now that Deck B's pitch is dialed in, press CUE on Deck B to jump back to \
                   Beat 1 and pause. Leaving Deck B running while you matched puts it mid-phrase, \
                   so parking on Beat 1 sets up a clean phrased drop.",
            wait: Wait::Below("[Channel2]", "play", 0.5),
            action: None,
        },
        Step {
            target: "[Channel2],play",
            title: "Drop on Bar 1 and nudge if needed",
            body: "Watch Deck A hit Bar 1 of the next phrase and press PLAY on Deck B. If your \
                   thumb was a hair early or late, give the jog edge one quick nudge, then bring \
                   Deck B's volume fader up.",
            wait: Wait::Above("[Channel2]", "play", 0.5),
            action: None,
        },
        finish(
            "That's beatmatching by ear",
            "Always go in order: match speed with Pitch first, line up kicks with the jog edge \
             second, then CUE back to Beat 1 for a phrased drop. Try DJ Coach Lesson 1 \
             (Beatmatching by ear) whenever you want to practice with a score.",
            "https://opendj.app/docs/guide/mixing.html",
        ),
    ],
};

/// DJ fundamentals: Gain staging, VU meters, and shaping Low / Mid / High EQ.
pub const EQ_AND_LEVELS: Lesson = Lesson {
    layout: Some(0),
    prepare: &[
        ("[Channel1]", "play", 0.0),
        ("[Channel2]", "play", 0.0),
        ("[Channel1]", "volume", 1.0),
        ("[Channel2]", "volume", 0.0),
        ("[Channel1]", "pregain", 1.0),
        ("[Channel2]", "pregain", 1.0),
        ("[Channel2]", "sync_enabled", 0.0),
        ("[Master]", "crossfader", 0.0),
        (EQ_A, "parameter1", 1.0),
        (EQ_A, "parameter2", 1.0),
        (EQ_A, "parameter3", 1.0),
        (EQ_B, "parameter1", 1.0),
        (EQ_B, "parameter2", 1.0),
        (EQ_B, "parameter3", 1.0),
        ("[Mixer]", "knob_mode", 0.0),
    ],
    keep: &[],
    steps: &[
        LOAD_FILE_A,
        PLAY_A,
        Step {
            target: "[Channel1],pregain",
            title: "Set loudness with Gain (keep out of the red)",
            body: "Turn Deck A's Gain (Trim) knob and watch the vertical level meter beside its \
                   fader. Keep the loudest parts in the green and yellow, never slamming solid \
                   red. Double-click the knob anytime to return to center.",
            wait: Wait::Changed("[Channel1]", "pregain"),
            action: None,
        },
        Step {
            target: "[EqualizerRack1_[Channel1]_Effect1],parameter1",
            title: "LOW controls the kick and bassline",
            body: "Turn Deck A's LOW (Bass) knob all the way left. Notice the punch and low rumble \
                   disappear while vocals and hats stay clear. Never let two tracks play full LOW \
                   at once — that's what causes muddy, booming mixes.",
            wait: Wait::Below(EQ_A, "parameter1", 0.3),
            action: None,
        },
        Step {
            target: "[EqualizerRack1_[Channel1]_Effect1],parameter1",
            title: "Bring LOW back to 12 o'clock",
            body: "Turn Deck A's LOW knob back to the middle (12 o'clock).",
            wait: Wait::Above(EQ_A, "parameter1", 0.85),
            action: None,
        },
        Step {
            target: "[EqualizerRack1_[Channel1]_Effect1],parameter2",
            title: "MID controls vocals, synths, and melodies",
            body: "Turn Deck A's MID knob down to about 9 o'clock. This is where voices and lead \
                   instruments live. Pulling MID down slightly on the outgoing track gives the \
                   incoming track room to breathe.",
            wait: Wait::Below(EQ_A, "parameter2", 0.45),
            action: None,
        },
        Step {
            target: "[EqualizerRack1_[Channel1]_Effect1],parameter2",
            title: "Bring MID back up",
            body: "Return Deck A's MID knob to 12 o'clock.",
            wait: Wait::Above(EQ_A, "parameter2", 0.85),
            action: None,
        },
        Step {
            target: "[EqualizerRack1_[Channel1]_Effect1],parameter3",
            title: "HIGH controls hi-hats and crispness",
            body: "Turn Deck A's HIGH (Treble) knob left and listen to the hats and sparkle soften. \
                   Trimming HIGH a bit on one deck stops two busy hi-hat patterns from sounding \
                   harsh together.",
            wait: Wait::Below(EQ_A, "parameter3", 0.45),
            action: None,
        },
        Step {
            target: "[EqualizerRack1_[Channel1]_Effect1],parameter3",
            title: "Bring HIGH back up",
            body: "Return Deck A's HIGH knob to 12 o'clock.",
            wait: Wait::Above(EQ_A, "parameter3", 0.85),
            action: None,
        },
        Step {
            target: "[Channel2],load",
            title: "Load Deck B to practice a balanced blend",
            body: "Load a second track on Deck B. Keep Deck B's fader down for now.",
            wait: Wait::Loaded(1),
            action: Some(("Load track B", Action::LoadLibraryFile { deck: 1, pick: 1 })),
        },
        Step {
            target: "[Channel2],pregain",
            title: "Match Deck B's meter to Deck A",
            body: "Before raising Deck B's fader in a real set, check its channel meter while \
                   cued in headphones and use Deck B's Gain knob so both tracks peak at the same \
                   height. That keeps your volume steady from song to song.",
            wait: Wait::Next,
            action: None,
        },
        Step {
            target: "[EqualizerRack1_[Channel2]_Effect1],parameter1",
            title: "Cut Deck B's LOW before bringing it in",
            body: "Turn Deck B's LOW knob all the way left (and optionally dip MID a touch).",
            wait: Wait::Below(EQ_B, "parameter1", 0.25),
            action: None,
        },
        Step {
            target: "[Channel2],sync_enabled",
            title: "Sync and start Deck B",
            body: "Press SYNC on Deck B, then press PLAY.",
            wait: Wait::Both(
                &Wait::Either(
                    &Wait::Triggered("[Channel2]", "beatsync"),
                    &Wait::Above("[Channel2]", "sync_enabled", 0.5),
                ),
                &Wait::Above("[Channel2]", "play", 0.5),
            ),
            action: None,
        },
        Step {
            target: "[Channel2],volume",
            title: "Raise Deck B's fader and trade the LOWs",
            body: "Bring Deck B's volume fader up. On the next Bar 1, cut Deck A's LOW down and \
                   bring Deck B's LOW up to 12 o'clock.",
            wait: Wait::Both(
                &Wait::Above("[Channel2]", "volume", 0.8),
                &Wait::Both(
                    &Wait::Below(EQ_A, "parameter1", 0.25),
                    &Wait::Above(EQ_B, "parameter1", 0.75),
                ),
            ),
            action: None,
        },
        finish(
            "That's EQ and levels",
            "Match track loudness with Gain, stay out of the red, keep only one LOW active at a \
             time, and trim MID or HIGH gently so vocals and hats don't crowd each other.",
            "https://opendj.app/docs/guide/mixing.html",
        ),
    ],
};

/// DJ fundamentals: verifying/fixing beatgrids and setting Hot Cue bookmarks.
pub const TRACK_PREP: Lesson = Lesson {
    layout: Some(0),
    prepare: &[
        ("[Channel1]", "play", 0.0),
        ("[Channel2]", "play", 0.0),
        ("[Channel1]", "volume", 1.0),
        ("[Channel1]", "beats_edit", 0.0),
        ("[Channel1]", "pad_panel", 0.0),
    ],
    keep: &[],
    steps: &[
        LOAD_FILE_A,
        PLAY_A,
        Step {
            target: "ui,beat_strip_1",
            title: "Check if Beat 1 actually lands on the kick",
            body: "Before trusting SYNC, loops, or phrasing scores on a new track, watch the \
                   white Beat 1 lines as it plays. If the lines sit slightly ahead or behind the \
                   actual kick drums — or Beat 1 lands on Beat 2 — fix the beatgrid once and \
                   openDJ remembers it.",
            wait: Wait::Next,
            action: None,
        },
        Step {
            target: "[Channel1],beats_edit",
            title: "Open Grid Edit on the waveform",
            body: "Click the small pencil icon in the bottom-right corner of Deck A's scrolling \
                   waveform to open Edit Grid. While it's open, the grid lines draw louder and \
                   dragging the scrolling waveform slides the grid directly onto the kicks.",
            wait: Wait::Above("[Channel1]", "beats_edit", 0.5),
            action: None,
        },
        Step {
            target: "[Channel1],beats_edit",
            title: "Nudge or set Beat 1, then close Grid Edit",
            body: "In the Edit Grid popover, you can set Bar 1 at the playhead, shift the grid \
                   earlier or later, or open the full grid editor bar. Try a nudge or click the \
                   pencil icon again (or press Esc) to close Grid Edit.",
            wait: Wait::Any(&[
                Wait::Triggered("[Channel1]", "beats_translate_curpos"),
                Wait::Triggered("[Channel1]", "beats_translate_earlier"),
                Wait::Triggered("[Channel1]", "beats_translate_later"),
                Wait::Changed("[Channel1]", "beats_translate_by"),
                Wait::Below("[Channel1]", "beats_edit", 0.5),
            ]),
            action: None,
        },
        Step {
            target: "[Channel1],pads",
            title: "Use Hot Cues as track bookmarks",
            body: "A simple prep habit used by pro DJs: put Pad 1 on Intro Beat 1, Pad 2 where \
                   vocals or a breakdown start, Pad 3 on the Drop, and Pad 4 where you want to \
                   mix out. That way you can read any track at a glance mid-set.",
            wait: Wait::Next,
            action: None,
        },
        Step {
            target: "[Channel1],pads",
            title: "Drop a Hot Cue bookmark",
            body: "Press an empty Hot Cue pad (Pad 1–4 on screen or in CUE mode on your \
                   controller) right on a Beat 1 to save a bookmark there.",
            wait: INSTINCT_HOTCUE_A_USED,
            action: None,
        },
        Step {
            target: "[Channel1],pads",
            title: "Jump back to your Hot Cue",
            body: "Let Deck A play a few beats ahead, then tap the same Hot Cue pad again to \
                   jump straight back to it in time. Right-click a pad (or Hold CUE + Pad on \
                   Hercules) anytime to clear it.",
            wait: Wait::Any(&[
                Wait::Triggered("[Channel1]", "hotcue_1_activate"),
                Wait::Triggered("[Channel1]", "hotcue_2_activate"),
                Wait::Triggered("[Channel1]", "hotcue_3_activate"),
                Wait::Triggered("[Channel1]", "hotcue_4_activate"),
            ]),
            action: None,
        },
        finish(
            "That's track prep",
            "Verify Beat 1 in Grid Edit when a track feels slightly off, and drop consistent Hot \
             Cue bookmarks for Intro, Drop, and Mix-Out so your transitions never catch you by \
             surprise.",
            "https://opendj.app/docs/guide/decks.html",
        ),
    ],
};

/// DJ fundamentals: reading Camelot keys, using Key Lock, and matching keys.
pub const MIXING_IN_KEY: Lesson = Lesson {
    layout: Some(0),
    prepare: &[
        ("[Channel1]", "play", 0.0),
        ("[Channel2]", "play", 0.0),
        ("[Channel1]", "volume", 1.0),
        ("[Channel2]", "volume", 0.0),
        ("[Channel1]", "keylock", 0.0),
        ("[Channel1]", "rate", 0.0),
        ("[Channel2]", "sync_key", 0.0),
        ("[Channel2]", "pitch", 0.0),
    ],
    keep: &[("[Channel1]", "keylock")],
    steps: &[
        LOAD_FILE_A,
        PLAY_A,
        Step {
            target: "[Channel1],key",
            title: "Read the Camelot key code",
            body: "Look at Deck A's key pill (like 8A or 11B). The Camelot Wheel turns music \
                   theory into a clock: stay on the same code, move ±1 hour (7A or 9A), or \
                   switch A ↔ B at the same number (8B). Those tracks share almost the same notes \
                   and won't clash.",
            wait: Wait::Next,
            action: None,
        },
        Step {
            target: "[Channel1],rate",
            title: "Turn Key Lock ON",
            body: "Without Key Lock, speeding a track up raises its pitch and throws it out of \
                   key. Right-click Deck A's tempo slider — or click the tempo % above it and \
                   press Key lock (or Hold CUE + SYNC on Hercules) — to lock the musical key.",
            wait: Wait::Above("[Channel1]", "keylock", 0.5),
            action: None,
        },
        Step {
            target: "[Channel1],rate",
            title: "Change tempo without bending the pitch",
            body: "Slide Deck A's tempo fader up or down while it plays. Notice the track gets \
                   faster or slower while vocals and melodies stay in their original musical key.",
            wait: Wait::Changed("[Channel1]", "rate"),
            action: None,
        },
        Step {
            target: "[Channel2],load",
            title: "Load a second track on Deck B",
            body: "Load another track onto Deck B. Tip: in the track browser you can click the \
                   filter bar's Key button to show only Camelot-compatible tracks for Deck A.",
            wait: Wait::Loaded(1),
            action: Some(("Load track B", Action::LoadLibraryFile { deck: 1, pick: 1 })),
        },
        Step {
            target: "[Channel2],key",
            title: "Match Deck B's key to Deck A",
            body: "Click Deck B's key pill here and choose 'Match key to the other deck' (or \
                   pick a compatible key in the list). Shifting a track by ±1 or ±2 semitones \
                   sounds natural and turns a near-miss into a smooth harmonic blend.",
            wait: Wait::Any(&[
                Wait::Triggered("[Channel2]", "sync_key"),
                Wait::Changed("[Channel2]", "pitch"),
            ]),
            action: None,
        },
        finish(
            "That's harmonic mixing",
            "Use the ±1 Camelot rule (same code, ±1 number, or A ↔ B), keep Key Lock on when \
             adjusting BPM, and use Match Key for small ±1 semitone nudges. Try DJ Coach Lesson \
             8 (Mixing in key) next to score a harmonic blend.",
            "https://opendj.app/docs/guide/mixing.html",
        ),
    ],
};

/// DJ fundamentals: PFL headphone cueing, Cue/Mix balance, and headphone level.
pub const HEADPHONE_CUEING: Lesson = Lesson {
    layout: Some(0),
    prepare: &[
        ("[Channel1]", "play", 0.0),
        ("[Channel2]", "play", 0.0),
        ("[Channel1]", "volume", 1.0),
        ("[Channel2]", "volume", 0.0),
        ("[Channel1]", "pfl", 0.0),
        ("[Channel2]", "pfl", 0.0),
        ("[Master]", "crossfader", 0.0),
        ("[Master]", "headMix", -1.0),
        ("[Master]", "headGain", 0.25),
    ],
    keep: &[("[Master]", "headMix"), ("[Master]", "headGain")],
    steps: &[
        LOAD_FILE_A,
        PLAY_A,
        Step {
            target: "[Channel2],load",
            title: "Load Deck B with its volume fader down",
            body: "Load a second track onto Deck B. Because Deck B's volume fader is all the way \
                   down, the main speakers only play Deck A.",
            wait: Wait::Loaded(1),
            action: Some(("Load track B", Action::LoadLibraryFile { deck: 1, pick: 1 })),
        },
        Step {
            target: "[Channel2],pfl",
            title: "Send Deck B to your headphones (PFL)",
            body: "Click the headphones button under Deck B's fader (or CUE B on your \
                   controller). PFL means Pre-Fader Listen — it lets you hear Deck B privately \
                   even while its volume fader is at zero.",
            wait: Wait::Above("[Channel2]", "pfl", 0.5),
            action: None,
        },
        Step {
            target: "[Channel2],play",
            title: "Preview Deck B privately",
            body: "Press PLAY on Deck B. Only your headphones hear it, so you can check its \
                   beatgrid, match its speed, and test where you want to drop it without the \
                   crowd hearing anything.",
            wait: Wait::Above("[Channel2]", "play", 0.5),
            action: None,
        },
        Step {
            target: "ui,master_button",
            title: "Balance Cue / Mix in your headphones",
            body: "Click the Master pill at the top right to open the Master panel and move the \
                   Cue / Mix slider. Full CUE (left) plays only cued decks; the middle blends cued \
                   deck + master together (ideal for mixing in headphones at home without loud \
                   speakers); full MIX (right) plays only the main output.",
            wait: Wait::Changed("[Master]", "headMix"),
            action: None,
        },
        Step {
            target: "ui,master_button",
            title: "Set your headphone level",
            body: "Move the Phones slider in the Master panel (or press PHONES − / + on your \
                   controller) to set a comfortable headphone volume. It never changes the main \
                   speaker volume.",
            wait: Wait::Changed("[Master]", "headGain"),
            action: None,
        },
        Step {
            target: "[Channel2],pfl",
            title: "Turn headphone CUE off when done",
            body: "Once Deck B is mixed in and playing out loud, turn Deck B's headphones button \
                   off so your headphones stay clean for the next track you load.",
            wait: Wait::Below("[Channel2]", "pfl", 0.5),
            action: None,
        },
        finish(
            "That's headphone cueing",
            "Keep the next deck's fader down, press PFL to preview it privately, use Cue / Mix \
             at 50/50 whenever you practice strictly in headphones, and switch PFL off once the \
             track is live.",
            "https://opendj.app/docs/guide/mixing.html",
        ),
    ],
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mix_now_waits_for_the_mix_not_the_countdown() {
        assert!(is_mixing("Mixing into Sunrise"));
        assert!(is_mixing("Mixing into Lost in Space"));
        assert!(!is_mixing("Mixing into Sunrise in 0:12"));
        assert!(!is_mixing("Starting…"));
    }

    #[test]
    fn ids_are_unique_and_lessons_end_with_a_guide() {
        for (i, t) in TUTORIALS.iter().enumerate() {
            assert!(TUTORIALS[..i].iter().all(|u| u.id != t.id), "{}", t.id);
            assert_eq!(find(t.id).map(|f| f.name), Some(t.name));
            let last = t.lesson.steps.last().unwrap();
            assert!(matches!(last.wait, Wait::Next), "{}", t.id);
            assert!(
                matches!(last.action, Some((_, Action::Open(url))) if url.starts_with("https://opendj.app/docs/guide/")),
                "{}",
                t.id
            );
        }
    }
}
