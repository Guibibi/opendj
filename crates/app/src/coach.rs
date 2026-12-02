//! Interactive DJ Coach: guided, scored DJ lessons, focused skill drills,
//! Live Set Coach (multi-transition Free Mix), Blind Beatmatch mode,
//! Visual Transition Timeline, Audio Transition Replay, Track Ban/Skip list,
//! and Progress History built directly into openDJ.
//!
//! Opens from Help › DJ Coach…. Scoring reads only engine controls, visual
//! positions, and track beat grids — so it works identically on any
//! controller, mouse, or keyboard, while adapting step instructions when the
//! Hercules DJControl Instinct is connected.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use opendj_control::ControlRegistry;
use opendj_controllers::Controllers;
use opendj_engine::beats::BeatGrid;
use opendj_engine::{
    AudioEngine, RecordFormat, RecordSettings, Source, Track, VisualPositions, NUM_DECKS,
};
use serde_json::{json, Value};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::browser::Browser;
use crate::{
    settings, AppWindow, Coach as CoachUi, CoachCheckRow, CoachDrillRow, CoachHistoryRow,
    CoachLessonRow, CoachMetricRow, CoachTimelineBin, CoachTrackRow, MixerMode, Tour as TourUi,
};

const SAMPLE_DT: Duration = Duration::from_millis(50);
const DONE_PAUSE: Duration = Duration::from_millis(1300);
const DRILL_FEEDBACK_PAUSE: Duration = Duration::from_millis(1200);
const AUDIBLE: f64 = 0.08;
const BASS_ON: f64 = 0.45;
const SCORES_KEY: &str = "coach_scores";
const HISTORY_KEY: &str = "coach_history";
const BANNED_KEY: &str = "coach_banned_tracks";
const MAX_HISTORY: usize = 200;
const TIMELINE_BINS: usize = 48;

// ---------------------------------------------------------------------------
// Lesson & Drill definitions
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Technique {
    EqSwap,
    Filter,
    Loop,
    EchoOut,
    HotCue,
    Scratch,
    Stems,
    DoubleDrop,
    VocalMashup,
    RescueLoop,
    QuickCut,
    LoopBuildup,
    TempoRide,
}

#[derive(Clone, Copy, Debug)]
pub struct Weights {
    pub tempo: f64,
    pub beat: f64,
    pub phrasing: f64,
    pub bass: f64,
    pub levels: f64,
    pub smoothness: f64,
    pub key: f64,
    pub rules: f64,
    pub technique: f64,
}

impl Default for Weights {
    fn default() -> Self {
        Self {
            tempo: 2.0,
            beat: 3.0,
            phrasing: 2.0,
            bass: 2.0,
            levels: 2.0,
            smoothness: 1.0,
            key: 0.0,
            rules: 2.0,
            technique: 3.0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum CoachWait {
    Above(&'static str, &'static str, f64),
    Below(&'static str, &'static str, f64),
    Loaded(usize),
    BeatLocked {
        hold_secs: f64,
    },
    TransitionComplete {
        need: usize,
    },
    Both(&'static CoachWait, &'static CoachWait),
    Either(&'static CoachWait, &'static CoachWait),
    FxBarVisible,
    ScratchStrokes(usize),
    StemsModeActive,
    StemIsolated(usize),
    QuickCutComplete,
    ManualOnly,
}

#[derive(Clone, Copy, Debug)]
pub enum CoachAction {
    LoadLessonTrack { deck: usize, slot: usize },
    ShowFxBar,
    ShowStemsMode,
    SeekNearEnd { deck: usize, seconds_left: f64 },
    FinishNow,
}

#[derive(Clone, Copy, Debug)]
pub struct CoachStep {
    pub target: &'static str,
    pub title: &'static str,
    pub body: &'static str,
    pub wait: CoachWait,
    pub action: Option<(&'static str, CoachAction)>,
    pub live_hud: bool,
    pub record: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct CoachLesson {
    pub id: &'static str,
    pub number: usize,
    pub title: &'static str,
    pub genre: &'static str,
    pub genre_folder: &'static str,
    pub genre_folder_b: Option<&'static str>,
    pub bpm_range: (f64, f64),
    pub bpm_diff: (f64, f64),
    pub track_count: usize,
    pub summary: &'static str,
    pub goal: &'static str,
    pub no_sync: bool,
    pub supports_blind: bool,
    pub solo: bool,
    pub transitions: usize,
    pub technique: Option<Technique>,
    pub weights: Weights,
    #[allow(dead_code)]
    pub prepare: &'static [(&'static str, &'static str, f64)],
    pub steps: &'static [CoachStep],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrillKind {
    BeatmatchSpeed,
    PhraseDrop,
    BassSwapReflex,
    EarDirection,
}

#[derive(Clone, Copy, Debug)]
pub struct CoachDrill {
    pub id: &'static str,
    pub kind: DrillKind,
    pub title: &'static str,
    pub subtitle: &'static str,
    pub goal: &'static str,
    pub rounds: usize,
    pub supports_blind: bool,
}

pub const DRILLS: [CoachDrill; 4] = [
    CoachDrill {
        id: "drill-beatmatch-speed",
        kind: DrillKind::BeatmatchSpeed,
        title: "Beatmatch Speed Drill",
        subtitle: "5 rapid-fire rounds — random tempo & phase offsets, SYNC off-limits.",
        goal: "Each round randomizes Deck B's tempo (±2.5% to ±5.6%) and beat phase. Match Deck B to Deck A by ear (within 18 ms and 0.35% tempo for 1.8 s) as fast as you can. Toggle Blind mode for a pure ear test!",
        rounds: 5,
        supports_blind: true,
    },
    CoachDrill {
        id: "drill-phrase-drop",
        kind: DrillKind::PhraseDrop,
        title: "Phrase-Drop Timing Drill",
        subtitle: "5 reps — count Bar 6 → 7 → 8 (4-3-2-1-DROP!) and hit PLAY on Bar 1.",
        goal: "Each rep jumps Deck A to Bar 6 Beat 1 (3 bars before the next 8-bar phrase) and cues Deck B to Beat 1. Follow the rhythmic 4-3-2-1 countdown and press PLAY on Deck B right as Bar 1 hits — we measure your exact error in milliseconds!",
        rounds: 5,
        supports_blind: false,
    },
    CoachDrill {
        id: "drill-bass-swap",
        kind: DrillKind::BassSwapReflex,
        title: "Bass-Swap Reflex Drill",
        subtitle: "5 reps — swap Deck A & B basslines cleanly right on Bar 1.",
        goal: "Both decks play synced with Deck B's bass cut. Watch Bar 6 → 7 → 8 (4-3-2-1-SWAP!) and turn Deck A's LOW knob down while bringing Deck B's LOW knob up right on Bar 1. We score exact timing, clash overlap, and bass-hole gap!",
        rounds: 5,
        supports_blind: false,
    },
    CoachDrill {
        id: "drill-ear-direction",
        kind: DrillKind::EarDirection,
        title: "\"Faster or Slower?\" Ear Drill",
        subtitle: "8 blind rounds — hear which way Deck B is drifting before touching a knob.",
        goal: "Both decks start locked on beat 1 with Deck B subtly faster or slower (getting closer each round from ±3.4% down to ±1.1%). No visual tempo meters! Listen to the kicks drift apart and call whether Deck B is SLOWER or FASTER as quickly and accurately as you can.",
        rounds: 8,
        supports_blind: false,
    },
];

pub const FREE_MIX_LESSON: CoachLesson = CoachLesson {
    id: "free-mix",
    number: 0,
    title: "Live Set Coach",
    genre: "Any Genre",
    genre_folder: "",
    genre_folder_b: None,
    bpm_range: (60.0, 200.0),
    bpm_diff: (0.0, 100.0),
    track_count: 0,
    summary: "Mix a full multi-track set from your collection with a non-blocking docked HUD that auto-scores every transition in real time.",
    goal: "Play as many transitions as you want — each finished transition gets a live badge, then click Finish & Score for your full set score, timeline, and audio replay.",
    no_sync: false,
    supports_blind: true,
    solo: false,
    transitions: 1,
    technique: None,
    weights: Weights {
        tempo: 2.0,
        beat: 3.0,
        phrasing: 2.0,
        bass: 3.0,
        levels: 2.0,
        smoothness: 1.0,
        key: 1.0,
        rules: 0.0,
        technique: 0.0,
    },
    prepare: &[],
    steps: &[CoachStep {
        target: "",
        title: "Live Set Coach",
        body: "Mix any tracks from your collection — every transition is scored live as you go.",
        wait: CoachWait::ManualOnly,
        action: Some(("Finish & Score", CoachAction::FinishNow)),
        live_hud: true,
        record: true,
    }],
};

const EQ_A: &str = "[EqualizerRack1_[Channel1]_Effect1]";
const EQ_B: &str = "[EqualizerRack1_[Channel2]_Effect1]";
const CFX_A: &str = "[QuickEffectRack1_[Channel1]]";
const FX_A_ECHO: &str = "[EffectRack1_EffectUnit1_Effect2]";

const PREP_STANDARD: &[(&str, &str, f64)] = &[
    ("[Channel1]", "play", 0.0),
    ("[Channel2]", "play", 0.0),
    ("[Channel1]", "volume", 1.0),
    ("[Channel2]", "volume", 0.0),
    ("[Channel1]", "pfl", 0.0),
    ("[Channel2]", "pfl", 0.0),
    ("[Channel1]", "sync_enabled", 0.0),
    ("[Channel2]", "sync_enabled", 0.0),
    ("[Channel1]", "loop_enabled", 0.0),
    ("[Channel2]", "loop_enabled", 0.0),
    ("[Master]", "crossfader", 0.0),
    (EQ_A, "parameter1", 1.0),
    (EQ_A, "parameter2", 1.0),
    (EQ_A, "parameter3", 1.0),
    (EQ_B, "parameter1", 1.0),
    (EQ_B, "parameter2", 1.0),
    (EQ_B, "parameter3", 1.0),
    (CFX_A, "super1", 0.5),
    ("[Mixer]", "knob_mode", 0.0),
];

const PREP_SCRATCH: &[(&str, &str, f64)] = &[
    ("[Channel1]", "play", 0.0),
    ("[Channel2]", "play", 0.0),
    ("[Channel1]", "volume", 0.85),
    ("[Channel2]", "volume", 0.0),
    ("[Channel1]", "pfl", 0.0),
    ("[Channel2]", "pfl", 0.0),
    ("[Channel2]", "vinyl_mode", 1.0),
    ("[Master]", "crossfader", 0.0),
    (EQ_A, "parameter1", 1.0),
    (EQ_B, "parameter1", 1.0),
];

const STEP_LOAD_A: CoachStep = CoachStep {
    target: "[Channel1],load",
    title: "Load Track A",
    body: "Load the first practice track onto Deck A — click the button below, or drag any track onto Deck A.",
    wait: CoachWait::Loaded(0),
    action: Some(("Load Track A", CoachAction::LoadLessonTrack { deck: 0, slot: 0 })),
    live_hud: false,
    record: false,
};

const STEP_PLAY_A: CoachStep = CoachStep {
    target: "[Channel1],play",
    title: "Play Deck A",
    body: "Press PLAY on Deck A. Its channel fader is up, so it plays out loud.",
    wait: CoachWait::Above("[Channel1]", "play", 0.5),
    action: None,
    live_hud: false,
    record: true,
};

const STEP_LOAD_B: CoachStep = CoachStep {
    target: "[Channel2],load",
    title: "Load Track B",
    body: "Load the second practice track onto Deck B. Its fader is down, so only you will hear it in your headphones.",
    wait: CoachWait::Loaded(1),
    action: Some(("Load Track B", CoachAction::LoadLessonTrack { deck: 1, slot: 1 })),
    live_hud: false,
    record: true,
};

const STEP_PFL_B: CoachStep = CoachStep {
    target: "[Channel2],pfl",
    title: "Cue Deck B in headphones",
    body: "Press Deck B's headphone cue (PFL) button so you can preview it before bringing it in.",
    wait: CoachWait::Above("[Channel2]", "pfl", 0.5),
    action: None,
    live_hud: false,
    record: true,
};

const STEP_SYNC_B: CoachStep = CoachStep {
    target: "[Channel2],sync_enabled",
    title: "Match tempo with SYNC",
    body: "SYNC is allowed in this lesson so you can focus on the technique. Press SYNC on Deck B (or match the tempo by ear if you want extra practice).",
    wait: CoachWait::Above("[Channel2]", "sync_enabled", 0.5),
    action: None,
    live_hud: true,
    record: true,
};

const STEP_BASS_DOWN_B: CoachStep = CoachStep {
    target: "[EqualizerRack1_[Channel2]_Effect1],parameter1",
    title: "Cut Deck B's bass",
    body: "Turn Deck B's {bass} all the way down before bringing it in, so the two basslines don't clash.",
    wait: CoachWait::Below(EQ_B, "parameter1", 0.3),
    action: None,
    live_hud: true,
    record: true,
};

const WAIT_SWAP_BASS: CoachWait = CoachWait::Both(
    &CoachWait::Below(EQ_A, "parameter1", 0.35),
    &CoachWait::Above(EQ_B, "parameter1", 0.75),
);

const WAIT_TAKE_OUT_A: CoachWait = CoachWait::Either(
    &CoachWait::Below("[Channel1]", "volume", 0.1),
    &CoachWait::Above("[Master]", "crossfader", 0.85),
);

pub const LESSONS: [CoachLesson; 18] = [
    // 1. Beatmatching by ear
    CoachLesson {
        id: "beatmatching",
        number: 1,
        title: "Beatmatching by ear",
        genre: "House",
        genre_folder: "house",
        genre_folder_b: None,
        bpm_range: (118.0, 128.0),
        bpm_diff: (1.0, 5.0),
        track_count: 2,
        summary: "Match two house tracks at different tempos by ear — SYNC is off-limits.",
        goal: "Beats within 10 ms and tempo within 0.1%, with SYNC off.",
        no_sync: true,
        supports_blind: true,
        solo: false,
        transitions: 1,
        technique: None,
        weights: Weights {
            tempo: 4.0,
            beat: 5.0,
            phrasing: 0.0,
            bass: 1.0,
            levels: 1.0,
            smoothness: 0.0,
            key: 0.0,
            rules: 3.0,
            technique: 0.0,
        },
        prepare: PREP_STANDARD,
        steps: &[
            STEP_LOAD_A,
            STEP_PLAY_A,
            STEP_LOAD_B,
            STEP_PFL_B,
            CoachStep {
                target: "[Channel2],play",
                title: "Start Deck B in headphones",
                body: "Press PLAY on Deck B (on beat 1 if you can). Keep its fader down while you match the tempo.",
                wait: CoachWait::Above("[Channel2]", "play", 0.5),
                action: None,
                live_hud: true,
                record: true,
            },
            CoachStep {
                target: "[Channel2],rate",
                title: "Match tempo & beats by ear",
                body: "SYNC is off-limits! Adjust Deck B's {tempo} until the kicks stop drifting, and nudge with the {nudge}. Watch the live beat meter turn green (or trust your ears in Blind mode), or push B's fader up when ready.",
                wait: CoachWait::Either(
                    &CoachWait::BeatLocked { hold_secs: 2.5 },
                    &CoachWait::Above("[Channel2]", "volume", 0.35),
                ),
                action: None,
                live_hud: true,
                record: true,
            },
            CoachStep {
                target: "[Channel2],volume",
                title: "Mix Deck B in, then fade A out",
                body: "Bring Deck B's fader up so both tracks play together for at least 4 seconds, then fade Deck A out. Your score appears automatically once A is out.",
                wait: CoachWait::TransitionComplete { need: 1 },
                action: Some(("Finish & Score", CoachAction::FinishNow)),
                live_hud: true,
                record: true,
            },
        ],
    },
    // 2. Counting phrases
    CoachLesson {
        id: "phrasing",
        number: 2,
        title: "Counting phrases",
        genre: "House",
        genre_folder: "house",
        genre_folder_b: None,
        bpm_range: (118.0, 128.0),
        bpm_diff: (0.0, 3.0),
        track_count: 2,
        summary: "Time your incoming track so its first beat lands right on an 8-bar phrase boundary.",
        goal: "Start Deck B within 1 beat of an 8-bar boundary, downbeat on downbeat.",
        no_sync: false,
        supports_blind: false,
        solo: false,
        transitions: 1,
        technique: None,
        weights: Weights {
            tempo: 1.0,
            beat: 2.0,
            phrasing: 6.0,
            bass: 1.0,
            levels: 1.0,
            smoothness: 1.0,
            key: 0.0,
            rules: 0.0,
            technique: 0.0,
        },
        prepare: PREP_STANDARD,
        steps: &[
            STEP_LOAD_A,
            STEP_PLAY_A,
            STEP_LOAD_B,
            STEP_SYNC_B,
            CoachStep {
                target: "[Channel2],play",
                title: "Wait for Bar 1, then press PLAY on Deck B",
                body: "Keep Deck B paused on Beat 1 until Deck A counts down 4-3-2-1-DROP! at the end of Bar 8, then press PLAY right on Bar 1. ({beatjump})",
                wait: CoachWait::Above("[Channel2]", "play", 0.5),
                action: None,
                live_hud: true,
                record: true,
            },
            CoachStep {
                target: "[Channel2],volume",
                title: "Bring Deck B's fader up right away",
                body: "Raise Deck B's fader right as it starts so both tracks enter the mix on Bar 1 (waiting a couple bars makes B enter mid-phrase). Let them ride together, then fade Deck A out.",
                wait: CoachWait::TransitionComplete { need: 1 },
                action: Some(("Finish & Score", CoachAction::FinishNow)),
                live_hud: true,
                record: true,
            },
        ],
    },
    // 3. EQ bass swap
    CoachLesson {
        id: "bass-swap",
        number: 3,
        title: "EQ bass swap",
        genre: "Techno",
        genre_folder: "techno",
        genre_folder_b: None,
        bpm_range: (124.0, 136.0),
        bpm_diff: (0.0, 3.0),
        track_count: 2,
        summary: "Prevent muddy low-end by bringing Track B in with its bass cut, then swapping basslines cleanly on a phrase.",
        goal: "Under 2 beats of doubled bass; crisp swap under 2 s; steady volume.",
        no_sync: false,
        supports_blind: false,
        solo: false,
        transitions: 1,
        technique: Some(Technique::EqSwap),
        weights: Weights {
            tempo: 1.0,
            beat: 2.0,
            phrasing: 2.0,
            bass: 5.0,
            levels: 3.0,
            smoothness: 1.0,
            key: 0.0,
            rules: 0.0,
            technique: 4.0,
        },
        prepare: PREP_STANDARD,
        steps: &[
            STEP_LOAD_A,
            STEP_PLAY_A,
            STEP_LOAD_B,
            STEP_SYNC_B,
            STEP_BASS_DOWN_B,
            CoachStep {
                target: "[Channel2],play",
                title: "Start Deck B",
                body: "Start Deck B on the start of a phrase (watch the 4-3-2-1 countdown during Bar 8).",
                wait: CoachWait::Above("[Channel2]", "play", 0.5),
                action: None,
                live_hud: true,
                record: true,
            },
            CoachStep {
                target: "[Channel2],volume",
                title: "Bring Deck B in (bass still cut)",
                body: "Push Deck B's fader up. You'll hear B's highs and mids blending cleanly over A's kick.",
                wait: CoachWait::Above("[Channel2]", "volume", 0.8),
                action: None,
                live_hud: true,
                record: true,
            },
            CoachStep {
                target: "[EqualizerRack1_[Channel1]_Effect1],parameter1",
                title: "Swap the bass on the next phrase!",
                body: "On Bar 1 of the next phrase, turn Deck A's {bass} down while turning Deck B's {bass} back up to 12 o'clock at the same time.",
                wait: WAIT_SWAP_BASS,
                action: None,
                live_hud: true,
                record: true,
            },
            CoachStep {
                target: "[Channel1],volume",
                title: "Fade Deck A out",
                body: "Now pull Deck A's fader smoothly all the way down to complete the transition.",
                wait: WAIT_TAKE_OUT_A,
                action: Some(("Finish & Score", CoachAction::FinishNow)),
                live_hud: true,
                record: true,
            },
        ],
    },
    // 4. Filter transition
    CoachLesson {
        id: "filter",
        number: 4,
        title: "Filter transition",
        genre: "Techno",
        genre_folder: "techno",
        genre_folder_b: None,
        bpm_range: (124.0, 136.0),
        bpm_diff: (0.0, 3.0),
        track_count: 2,
        summary: "Sweep the outgoing track away smoothly using a high-pass filter over 8–16 beats.",
        goal: "A wide, smooth filter sweep of at least 8 beats without bass clash.",
        no_sync: false,
        supports_blind: false,
        solo: false,
        transitions: 1,
        technique: Some(Technique::Filter),
        weights: Weights {
            tempo: 1.0,
            beat: 2.0,
            phrasing: 2.0,
            bass: 2.0,
            levels: 2.0,
            smoothness: 1.0,
            key: 0.0,
            rules: 0.0,
            technique: 4.0,
        },
        prepare: PREP_STANDARD,
        steps: &[
            STEP_LOAD_A,
            STEP_PLAY_A,
            STEP_LOAD_B,
            STEP_SYNC_B,
            STEP_BASS_DOWN_B,
            CoachStep {
                target: "[Channel2],play",
                title: "Start & bring in Deck B",
                body: "Start Deck B on a phrase and push its fader up while its bass is cut.",
                wait: CoachWait::Both(
                    &CoachWait::Above("[Channel2]", "play", 0.5),
                    &CoachWait::Above("[Channel2]", "volume", 0.75),
                ),
                action: None,
                live_hud: true,
                record: true,
            },
            CoachStep {
                target: "[QuickEffectRack1_[Channel1]],super1",
                title: "Sweep Deck A's filter & bring B's bass in",
                body: "Slowly sweep Deck A's {filter} to the right (high-pass) over 8–16 beats while bringing B's bass up, then take A's fader down.",
                wait: CoachWait::TransitionComplete { need: 1 },
                action: Some(("Finish & Score", CoachAction::FinishNow)),
                live_hud: true,
                record: true,
            },
        ],
    },
    // 5. Looping
    CoachLesson {
        id: "looping",
        number: 5,
        title: "Looping to stretch an intro",
        genre: "Disco / Funk",
        genre_folder: "disco-funk",
        genre_folder_b: None,
        bpm_range: (100.0, 126.0),
        bpm_diff: (0.0, 3.0),
        track_count: 2,
        summary: "Catch a clean 4- or 8-beat loop on Deck A to buy extra time, then mix Track B in over it.",
        goal: "Loop start within 10 ms of the beat, clean power-of-2 length, smooth mix.",
        no_sync: false,
        supports_blind: false,
        solo: false,
        transitions: 1,
        technique: Some(Technique::Loop),
        weights: Weights {
            tempo: 1.0,
            beat: 2.0,
            phrasing: 1.0,
            bass: 1.0,
            levels: 1.0,
            smoothness: 1.0,
            key: 0.0,
            rules: 0.0,
            technique: 4.0,
        },
        prepare: PREP_STANDARD,
        steps: &[
            STEP_LOAD_A,
            STEP_PLAY_A,
            CoachStep {
                target: "[Channel1],beatloop_activate",
                title: "Engage a loop on Deck A",
                body: "Activate a 4- or 8-beat loop on a downbeat ({loop}).",
                wait: CoachWait::Above("[Channel1]", "loop_enabled", 0.5),
                action: None,
                live_hud: true,
                record: true,
            },
            STEP_LOAD_B,
            STEP_SYNC_B,
            CoachStep {
                target: "[Channel2],volume",
                title: "Mix Deck B in over the loop",
                body: "Start Deck B, bring its fader up while Deck A keeps looping, then fade Deck A out.",
                wait: CoachWait::TransitionComplete { need: 1 },
                action: Some(("Finish & Score", CoachAction::FinishNow)),
                live_hud: true,
                record: true,
            },
        ],
    },
    // 6. Echo-out
    CoachLesson {
        id: "echo-out",
        number: 6,
        title: "Echo-out",
        genre: "Disco / Funk",
        genre_folder: "disco-funk",
        genre_folder_b: None,
        bpm_range: (100.0, 126.0),
        bpm_diff: (0.0, 6.0),
        track_count: 2,
        summary: "Switch tracks cleanly without beatmatching by letting an Echo tail cover the cut.",
        goal: "Turn Echo ON before the phrase ends, then cut A and start B on the phrase.",
        no_sync: false,
        supports_blind: false,
        solo: false,
        transitions: 1,
        technique: Some(Technique::EchoOut),
        weights: Weights {
            tempo: 0.0,
            beat: 0.0,
            phrasing: 2.0,
            bass: 1.0,
            levels: 1.0,
            smoothness: 0.0,
            key: 0.0,
            rules: 0.0,
            technique: 5.0,
        },
        prepare: PREP_STANDARD,
        steps: &[
            STEP_LOAD_A,
            STEP_PLAY_A,
            STEP_LOAD_B,
            CoachStep {
                target: "ui,fx_button",
                title: "Open the FX bar",
                body: "Open the FX bar so you can see Deck A's Echo slot (slot 2 of Unit 1).",
                wait: CoachWait::FxBarVisible,
                action: Some(("Open FX bar", CoachAction::ShowFxBar)),
                live_hud: false,
                record: true,
            },
            CoachStep {
                target: "[EffectRack1_EffectUnit1_Effect2],enabled",
                title: "Switch Echo ON before the cut",
                body: "Two beats before the end of a phrase (Bar 8, beat 3), switch Echo ON on Deck A ({fx}).",
                wait: CoachWait::Either(
                    &CoachWait::Above(FX_A_ECHO, "enabled", 0.5),
                    &CoachWait::Above("[EffectRack1_EffectUnit1]", "group_[Channel1]_enable", 0.5),
                ),
                action: None,
                live_hud: true,
                record: true,
            },
            CoachStep {
                target: "[Channel2],play",
                title: "Cut Deck A & drop Deck B on the phrase!",
                body: "On Bar 1 of the next phrase, start Deck B with its fader up and pull Deck A's fader down — the echo tail carries the transition!",
                wait: CoachWait::TransitionComplete { need: 1 },
                action: Some(("Finish & Score", CoachAction::FinishNow)),
                live_hud: true,
                record: true,
            },
        ],
    },
    // 7. Hot cue drops
    CoachLesson {
        id: "hot-cues",
        number: 7,
        title: "Hot cue drops",
        genre: "Hip-Hop (90s Boom Bap)",
        genre_folder: "hip-hop",
        genre_folder_b: None,
        bpm_range: (82.0, 98.0),
        bpm_diff: (0.0, 4.0),
        track_count: 2,
        summary: "Drop a 90s boom bap beat straight onto its pocket using Hot Cue 1 right on the bar.",
        goal: "Hot cue drop landing within 15 ms of Deck A's beat, right on Bar 1.",
        no_sync: false,
        supports_blind: false,
        solo: false,
        transitions: 1,
        technique: Some(Technique::HotCue),
        weights: Weights {
            tempo: 1.0,
            beat: 2.0,
            phrasing: 1.0,
            bass: 1.0,
            levels: 1.0,
            smoothness: 0.0,
            key: 0.0,
            rules: 0.0,
            technique: 5.0,
        },
        prepare: PREP_STANDARD,
        steps: &[
            STEP_LOAD_A,
            STEP_PLAY_A,
            STEP_LOAD_B,
            STEP_SYNC_B,
            CoachStep {
                target: "[Channel2],pads",
                title: "Set Hot Cue 1 on Deck B",
                body: "Cue Deck B to the kick/drop you want, then press Hot Cue 1 ({hotcue}) to store it.",
                wait: CoachWait::Above("[Channel2]", "hotcue_1_status", 0.5),
                action: None,
                live_hud: true,
                record: true,
            },
            CoachStep {
                target: "[Channel2],pads",
                title: "Drop Hot Cue 1 on the bar!",
                body: "On beat 1 of Deck A's bar, hit Hot Cue 1 on Deck B and bring its fader up, then cut or fade Deck A out.",
                wait: CoachWait::TransitionComplete { need: 1 },
                action: Some(("Finish & Score", CoachAction::FinishNow)),
                live_hud: true,
                record: true,
            },
        ],
    },
    // 8. Mixing in key
    CoachLesson {
        id: "key-mixing",
        number: 8,
        title: "Mixing in key",
        genre: "House",
        genre_folder: "house",
        genre_folder_b: None,
        bpm_range: (118.0, 128.0),
        bpm_diff: (0.0, 5.0),
        track_count: 2,
        summary: "Mix two harmonically compatible tracks on the Camelot wheel (same key, ±1 number, or same number A↔B).",
        goal: "Compatible Camelot keys (turn on KEYLOCK if changing tempo) + clean bass swap.",
        no_sync: false,
        supports_blind: false,
        solo: false,
        transitions: 1,
        technique: Some(Technique::EqSwap),
        weights: Weights {
            tempo: 1.0,
            beat: 2.0,
            phrasing: 1.0,
            bass: 2.0,
            levels: 1.0,
            smoothness: 1.0,
            key: 6.0,
            rules: 0.0,
            technique: 2.0,
        },
        prepare: PREP_STANDARD,
        steps: &[
            STEP_LOAD_A,
            STEP_PLAY_A,
            CoachStep {
                target: "[Channel2],load",
                title: "Load a key-compatible track on Deck B",
                body: "Check Deck A's Camelot key in its header (e.g. 6B matches 6B, 5B, 7B, or 6A). {keylock} Click below to load a matching pair.",
                wait: CoachWait::Loaded(1),
                action: Some(("Load compatible Track B", CoachAction::LoadLessonTrack { deck: 1, slot: 1 })),
                live_hud: true,
                record: true,
            },
            STEP_SYNC_B,
            STEP_BASS_DOWN_B,
            CoachStep {
                target: "[Channel2],volume",
                title: "Mix harmonically & swap the bass",
                body: "Start Deck B on a phrase, bring it in smoothly, swap the basslines, and fade Deck A out.",
                wait: CoachWait::TransitionComplete { need: 1 },
                action: Some(("Finish & Score", CoachAction::FinishNow)),
                live_hud: true,
                record: true,
            },
        ],
    },
    // 9. Baby scratch on the beat
    CoachLesson {
        id: "scratch",
        number: 9,
        title: "Baby scratch on the beat",
        genre: "Hip-Hop (90s Boom Bap)",
        genre_folder: "hip-hop",
        genre_folder_b: None,
        bpm_range: (82.0, 98.0),
        bpm_diff: (0.0, 5.0),
        track_count: 2,
        summary: "Practice baby scratches over a 90s boom bap beat — hand on the platter, forward & back on 8th notes.",
        goal: "Over 70% of scratch strokes starting in time with an 8th note of Deck A.",
        no_sync: false,
        supports_blind: false,
        solo: true,
        transitions: 0,
        technique: Some(Technique::Scratch),
        weights: Weights {
            tempo: 0.0,
            beat: 0.0,
            phrasing: 0.0,
            bass: 0.0,
            levels: 0.0,
            smoothness: 0.0,
            key: 0.0,
            rules: 0.0,
            technique: 10.0,
        },
        prepare: PREP_SCRATCH,
        steps: &[
            STEP_LOAD_A,
            STEP_PLAY_A,
            STEP_LOAD_B,
            CoachStep {
                target: "[Channel2],volume",
                title: "Bring Deck B's fader up (paused)",
                body: "Keep Deck B paused on a crisp word or horn hit, and bring its fader up so your scratches are heard.",
                wait: CoachWait::Above("[Channel2]", "volume", 0.6),
                action: None,
                live_hud: true,
                record: true,
            },
            CoachStep {
                target: "[Channel2],jog",
                title: "Baby scratch in time!",
                body: "{scratch} Do at least 8 scratch strokes in time with Deck A's beat, then click Finish & Score.",
                wait: CoachWait::ScratchStrokes(12),
                action: Some(("Finish & Score", CoachAction::FinishNow)),
                live_hud: true,
                record: true,
            },
        ],
    },
    // 10. Drum & bass mini set
    CoachLesson {
        id: "mini-set",
        number: 10,
        title: "Drum & bass mini set",
        genre: "Drum & Bass",
        genre_folder: "drum-and-bass",
        genre_folder_b: None,
        bpm_range: (160.0, 178.0),
        bpm_diff: (0.0, 4.0),
        track_count: 3,
        summary: "Put everything together at 170+ BPM: three DnB tracks, two full transitions by ear (no SYNC).",
        goal: "Two clean bass-swap transitions on phrases, no SYNC, both over 75.",
        no_sync: true,
        supports_blind: true,
        solo: false,
        transitions: 2,
        technique: Some(Technique::EqSwap),
        weights: Weights {
            tempo: 2.0,
            beat: 3.0,
            phrasing: 2.0,
            bass: 3.0,
            levels: 2.0,
            smoothness: 1.0,
            key: 1.0,
            rules: 3.0,
            technique: 2.0,
        },
        prepare: PREP_STANDARD,
        steps: &[
            STEP_LOAD_A,
            STEP_PLAY_A,
            STEP_LOAD_B,
            CoachStep {
                target: "[Channel2],volume",
                title: "Transition 1: Mix A → B by ear",
                body: "No SYNC! Beatmatch B by ear ({tempo} + {nudge}), cut B's {bass}, drop on a phrase, swap basslines, and fade A out.",
                wait: CoachWait::TransitionComplete { need: 1 },
                action: None,
                live_hud: true,
                record: true,
            },
            CoachStep {
                target: "[Channel1],load",
                title: "Load Track C onto Deck A",
                body: "Nice! Now load the 3rd drum & bass track onto Deck A for your second transition.",
                wait: CoachWait::Loaded(0),
                action: Some(("Load Track C", CoachAction::LoadLessonTrack { deck: 0, slot: 2 })),
                live_hud: true,
                record: true,
            },
            CoachStep {
                target: "[Channel1],volume",
                title: "Transition 2: Mix B → A by ear",
                body: "Beatmatch Deck A to Deck B by ear (no SYNC), bass swap on a phrase, and fade Deck B out to finish the mini set!",
                wait: CoachWait::TransitionComplete { need: 2 },
                action: Some(("Finish & Score", CoachAction::FinishNow)),
                live_hud: true,
                record: true,
            },
        ],
    },
    // 11. Stem vocal mixing
    CoachLesson {
        id: "stem-mixing",
        number: 11,
        title: "Stem vocal mixing",
        genre: "House",
        genre_folder: "house",
        genre_folder_b: None,
        bpm_range: (118.0, 128.0),
        bpm_diff: (0.0, 4.0),
        track_count: 2,
        summary: "Use openDJ's real-time stem separation to strip Deck A's drums & bass and float its vocals cleanly over Track B's groove.",
        goal: "Switch to Stems mode, mute or cut Deck A's Drums/Bass while keeping its vocals, then drop Track B's beat underneath.",
        no_sync: false,
        supports_blind: false,
        solo: false,
        transitions: 1,
        technique: Some(Technique::Stems),
        weights: Weights {
            tempo: 1.0,
            beat: 2.0,
            phrasing: 2.0,
            bass: 2.0,
            levels: 1.0,
            smoothness: 1.0,
            key: 0.0,
            rules: 0.0,
            technique: 6.0,
        },
        prepare: PREP_STANDARD,
        steps: &[
            STEP_LOAD_A,
            STEP_PLAY_A,
            STEP_LOAD_B,
            STEP_SYNC_B,
            CoachStep {
                target: "[Channel1],pads",
                title: "Switch to Stems mode",
                body: "Click below to switch the mixer knobs and performance pads to STEMS mode ({stems}).",
                wait: CoachWait::StemsModeActive,
                action: Some(("Switch to Stems mode", CoachAction::ShowStemsMode)),
                live_hud: true,
                record: true,
            },
            CoachStep {
                target: "[Channel1],pads",
                title: "Strip Deck A's drums & bass",
                body: "Mute or pull down Deck A's Kick/Drums and Bass stems (keep Vocals up) — {stems}.",
                wait: CoachWait::StemIsolated(0),
                action: None,
                live_hud: true,
                record: true,
            },
            CoachStep {
                target: "[Channel2],volume",
                title: "Drop Deck B's beat under A's vocal",
                body: "Start Deck B on Bar 1 of a phrase and push its fader up so Deck B's beat carries Deck A's vocal, then fade Deck A out.",
                wait: CoachWait::TransitionComplete { need: 1 },
                action: Some(("Finish & Score", CoachAction::FinishNow)),
                live_hud: true,
                record: true,
            },
        ],
    },
    // 12. Genre switch (BPM jump)
    CoachLesson {
        id: "genre-switch",
        number: 12,
        title: "Genre switch (BPM jump)",
        genre: "Hip-Hop → House",
        genre_folder: "hip-hop",
        genre_folder_b: Some("house"),
        bpm_range: (80.0, 130.0),
        bpm_diff: (20.0, 50.0),
        track_count: 2,
        summary: "Jump 30+ BPM from 90s Boom Bap (~90 BPM) straight into House (~122 BPM) using a timed Echo-out on a phrase boundary.",
        goal: "Do NOT beatmatch! Engage Echo on Deck A two beats before Bar 8 ends, then cut A and drop the 120+ BPM House track right on Bar 1.",
        no_sync: false,
        supports_blind: false,
        solo: false,
        transitions: 1,
        technique: Some(Technique::EchoOut),
        weights: Weights {
            tempo: 0.0,
            beat: 0.0,
            phrasing: 3.0,
            bass: 2.0,
            levels: 1.0,
            smoothness: 0.0,
            key: 0.0,
            rules: 0.0,
            technique: 6.0,
        },
        prepare: PREP_STANDARD,
        steps: &[
            STEP_LOAD_A,
            STEP_PLAY_A,
            STEP_LOAD_B,
            CoachStep {
                target: "ui,fx_button",
                title: "Open the FX bar for Echo-out",
                body: "You're jumping ~30 BPM (Hip-Hop → House), so skip SYNC and let Echo bridge the tempo jump. Open the FX bar first.",
                wait: CoachWait::FxBarVisible,
                action: Some(("Open FX bar", CoachAction::ShowFxBar)),
                live_hud: false,
                record: true,
            },
            CoachStep {
                target: "[EffectRack1_EffectUnit1_Effect2],enabled",
                title: "Engage Echo on Deck A before the cut",
                body: "Wait for Bar 8 beat 3 of the Hip-Hop beat and switch Echo ON on Deck A ({fx}).",
                wait: CoachWait::Either(
                    &CoachWait::Above(FX_A_ECHO, "enabled", 0.5),
                    &CoachWait::Above("[EffectRack1_EffectUnit1]", "group_[Channel1]_enable", 0.5),
                ),
                action: None,
                live_hud: true,
                record: true,
            },
            CoachStep {
                target: "[Channel2],play",
                title: "Cut Hip-Hop & drop House on Bar 1!",
                body: "Right on Bar 1 of the next phrase, hit PLAY on Deck B (House) with its fader up and pull Deck A's fader down — the echo tail covers the BPM jump!",
                wait: CoachWait::TransitionComplete { need: 1 },
                action: Some(("Finish & Score", CoachAction::FinishNow)),
                live_hud: true,
                record: true,
            },
        ],
    },
    // 13. Double drop
    CoachLesson {
        id: "double-drop",
        number: 13,
        title: "Double drop",
        genre: "Drum & Bass",
        genre_folder: "drum-and-bass",
        genre_folder_b: None,
        bpm_range: (160.0, 178.0),
        bpm_diff: (0.0, 4.0),
        track_count: 2,
        summary: "Line up two high-energy DnB tracks so both drops hit on the exact same downbeat at full fader volume, with only one bassline active.",
        goal: "Drop Deck B right on an 8-bar boundary, ride both faders >= 75% together for 4+ seconds with zero bass clash, then fade Deck A out.",
        no_sync: false,
        supports_blind: false,
        solo: false,
        transitions: 1,
        technique: Some(Technique::DoubleDrop),
        weights: Weights {
            tempo: 1.0,
            beat: 3.0,
            phrasing: 4.0,
            bass: 3.0,
            levels: 2.0,
            smoothness: 0.0,
            key: 0.0,
            rules: 0.0,
            technique: 5.0,
        },
        prepare: PREP_STANDARD,
        steps: &[
            STEP_LOAD_A,
            STEP_PLAY_A,
            STEP_LOAD_B,
            STEP_SYNC_B,
            STEP_BASS_DOWN_B,
            CoachStep {
                target: "[Channel2],play",
                title: "Launch Deck B on Bar 1 of the build",
                body: "Watch the 4-3-2-1-DROP! countdown during Bar 8 and hit PLAY on Deck B right on Bar 1 so both phrases lock together! ({beatjump})",
                wait: CoachWait::Above("[Channel2]", "play", 0.5),
                action: None,
                live_hud: true,
                record: true,
            },
            CoachStep {
                target: "[Channel2],volume",
                title: "Ride the Double Drop at full energy!",
                body: "Push Deck B's fader all the way up alongside Deck A so both tracks hit together for 8+ bars (swap {bass} on the drop so only one bassline drives!), then fade Deck A out.",
                wait: CoachWait::TransitionComplete { need: 1 },
                action: Some(("Finish & Score", CoachAction::FinishNow)),
                live_hud: true,
                record: true,
            },
        ],
    },
    // 14. 16-bar live mashup (Stems)
    CoachLesson {
        id: "live-mashup",
        number: 14,
        title: "16-bar live mashup (Stems)",
        genre: "House",
        genre_folder: "house",
        genre_folder_b: None,
        bpm_range: (118.0, 128.0),
        bpm_diff: (0.0, 4.0),
        track_count: 2,
        summary: "Create a live vocal mashup: isolate Deck A's vocal stem and hold it cleanly over Deck B's groove for a full 16-bar (64-beat) phrase.",
        goal: "Keep Deck A's Drums & Bass cut with Vocals riding cleanly over Deck B for at least 32–64 beats without bass clash, then fade A out.",
        no_sync: false,
        supports_blind: false,
        solo: false,
        transitions: 1,
        technique: Some(Technique::VocalMashup),
        weights: Weights {
            tempo: 1.0,
            beat: 2.0,
            phrasing: 2.0,
            bass: 2.0,
            levels: 1.0,
            smoothness: 1.0,
            key: 1.0,
            rules: 0.0,
            technique: 6.0,
        },
        prepare: PREP_STANDARD,
        steps: &[
            STEP_LOAD_A,
            STEP_PLAY_A,
            STEP_LOAD_B,
            STEP_SYNC_B,
            CoachStep {
                target: "[Channel1],pads",
                title: "Switch to Stems mode",
                body: "Switch into STEMS mode so you can isolate Deck A's vocals cleanly ({stems}).",
                wait: CoachWait::StemsModeActive,
                action: Some(("Switch to Stems mode", CoachAction::ShowStemsMode)),
                live_hud: true,
                record: true,
            },
            CoachStep {
                target: "[Channel1],pads",
                title: "Isolate Deck A's vocal stem",
                body: "Mute or cut Deck A's Drums & Bass stems while keeping its Vocals up ({stems}).",
                wait: CoachWait::StemIsolated(0),
                action: None,
                live_hud: true,
                record: true,
            },
            CoachStep {
                target: "[Channel2],volume",
                title: "Hold the mashup for 16 bars!",
                body: "Drop Deck B on Bar 1 with its fader up and let Deck A's vocal ride cleanly over Deck B's groove for a full 16 bars (64 beats), then fade Deck A out to score!",
                wait: CoachWait::TransitionComplete { need: 1 },
                action: Some(("Finish & Score", CoachAction::FinishNow)),
                live_hud: true,
                record: true,
            },
        ],
    },
    // 15. Emergency rescue (backward loop)
    CoachLesson {
        id: "rescue-loop",
        number: 15,
        title: "Emergency rescue (backward loop)",
        genre: "House",
        genre_folder: "house",
        genre_folder_b: None,
        bpm_range: (118.0, 128.0),
        bpm_diff: (0.0, 4.0),
        track_count: 2,
        summary: "Save a track that is running out of runway by grabbing a clean backward loop (↺) of the last 4 beats, then mix Deck B in calmly.",
        goal: "Engage a beat-aligned rescue loop on Deck A while mixing Deck B in, swap bass cleanly, and fade A out.",
        no_sync: false,
        supports_blind: false,
        solo: false,
        transitions: 1,
        technique: Some(Technique::RescueLoop),
        weights: Weights {
            tempo: 1.0,
            beat: 2.0,
            phrasing: 1.0,
            bass: 2.0,
            levels: 1.0,
            smoothness: 1.0,
            key: 0.0,
            rules: 0.0,
            technique: 6.0,
        },
        prepare: PREP_STANDARD,
        steps: &[
            STEP_LOAD_A,
            STEP_PLAY_A,
            STEP_LOAD_B,
            STEP_SYNC_B,
            STEP_BASS_DOWN_B,
            CoachStep {
                target: "[Channel1],beatloop_back_activate",
                title: "Grab a backward loop on Deck A",
                body: "Press ↺ on Deck A (or Hold CUE + Pad 1 in LOOP mode on Hercules) to loop the 4 beats that just played and hold your runway. Click 'Jump to last 20 s' below if you want real end-of-track pressure.",
                wait: CoachWait::Above("[Channel1]", "loop_enabled", 0.5),
                action: Some((
                    "Jump to last 20 s",
                    CoachAction::SeekNearEnd {
                        deck: 0,
                        seconds_left: 20.0,
                    },
                )),
                live_hud: true,
                record: true,
            },
            CoachStep {
                target: "[Channel2],volume",
                title: "Mix Deck B in over the rescue loop",
                body: "Keep Deck A looping while you start Deck B on Bar 1 and raise Deck B's fader. Swap {bass} on the next Bar 1, then fade Deck A out to score.",
                wait: CoachWait::TransitionComplete { need: 1 },
                action: Some(("Finish & Score", CoachAction::FinishNow)),
                live_hud: true,
                record: true,
            },
        ],
    },
    // 16. Quick cut / drop swap
    CoachLesson {
        id: "quick-cut",
        number: 16,
        title: "Quick cut / drop swap",
        genre: "Hip-Hop",
        genre_folder: "hip-hop",
        genre_folder_b: None,
        bpm_range: (82.0, 104.0),
        bpm_diff: (0.0, 6.0),
        track_count: 2,
        summary: "Swap tracks cleanly on Bar 1 with a crisp crossfader cut instead of a long blend — essential for hip-hop, pop, and tracks with immediate vocals.",
        goal: "Cut cleanly from Deck A to Deck B right on Bar 1 with no silence gap and steady loudness.",
        no_sync: false,
        supports_blind: false,
        solo: false,
        transitions: 1,
        technique: Some(Technique::QuickCut),
        weights: Weights {
            tempo: 0.0,
            beat: 0.0,
            phrasing: 4.0,
            bass: 0.0,
            levels: 2.0,
            smoothness: 0.0,
            key: 0.0,
            rules: 0.0,
            technique: 4.0,
        },
        prepare: PREP_STANDARD,
        steps: &[
            STEP_LOAD_A,
            STEP_PLAY_A,
            STEP_LOAD_B,
            STEP_SYNC_B,
            CoachStep {
                target: "[Master],crossfader",
                title: "Stage the crossfader on Deck A",
                body: "Slide the crossfader all the way left to Deck A, then push Deck B's volume fader all the way up (nobody hears B while the crossfader is left). Keep Deck B paused on Beat 1 with full Bass.",
                wait: CoachWait::Both(
                    &CoachWait::Below("[Master]", "crossfader", -0.8),
                    &CoachWait::Above("[Channel2]", "volume", 0.8),
                ),
                action: None,
                live_hud: true,
                record: false,
            },
            CoachStep {
                target: "[Master],crossfader",
                title: "Slam the cut on Bar 1!",
                body: "Watch the 4-3-2-1-DROP! countdown during Bar 8. Right on Bar 1, press PLAY on Deck B and snap the crossfader all the way right in one crisp motion! ({beatjump})",
                wait: CoachWait::QuickCutComplete,
                action: Some(("Finish & Score", CoachAction::FinishNow)),
                live_hud: true,
                record: true,
            },
        ],
    },
    // 17. Loop-halve buildup
    CoachLesson {
        id: "loop-buildup",
        number: 17,
        title: "Loop-halve buildup",
        genre: "Techno",
        genre_folder: "techno",
        genre_folder_b: None,
        bpm_range: (122.0, 136.0),
        bpm_diff: (0.0, 4.0),
        track_count: 2,
        summary: "Build peak tension by tightening a 4-beat loop down to 2, 1, and 1/2 beats before releasing cleanly into Deck B's drop.",
        goal: "Halve Deck A's loop at least twice (e.g. 4 → 2 → 1 beat) leading into Deck B on Bar 1, then fade A out cleanly.",
        no_sync: false,
        supports_blind: false,
        solo: false,
        transitions: 1,
        technique: Some(Technique::LoopBuildup),
        weights: Weights {
            tempo: 1.0,
            beat: 2.0,
            phrasing: 2.0,
            bass: 2.0,
            levels: 1.0,
            smoothness: 0.0,
            key: 0.0,
            rules: 0.0,
            technique: 6.0,
        },
        prepare: PREP_STANDARD,
        steps: &[
            STEP_LOAD_A,
            STEP_PLAY_A,
            STEP_LOAD_B,
            STEP_SYNC_B,
            STEP_BASS_DOWN_B,
            CoachStep {
                target: "[Channel1],beatloop_activate",
                title: "Start a 4-beat loop on Deck A",
                body: "Turn on a 4-beat loop on Deck A ({loop}) right on a beat so we can tighten it into a buildup.",
                wait: CoachWait::Above("[Channel1]", "loop_enabled", 0.5),
                action: None,
                live_hud: true,
                record: true,
            },
            CoachStep {
                target: "[Channel1],loop_halve",
                title: "Halve the loop into Deck B's drop!",
                body: "Tap ‹ (Loop Halve, or Pad 3 in LOOP mode on Hercules) 2 or 3 times (4 → 2 → 1 → 1/2 beat) to build tension. On Bar 1, drop Deck B, bring B's bass in, and pull Deck A out!",
                wait: CoachWait::TransitionComplete { need: 1 },
                action: Some(("Finish & Score", CoachAction::FinishNow)),
                live_hud: true,
                record: true,
            },
        ],
    },
    // 18. Tempo-ride transition (gradual BPM shift)
    CoachLesson {
        id: "tempo-ride",
        number: 18,
        title: "Tempo-ride transition",
        genre: "Hip-Hop → House",
        genre_folder: "hip-hop",
        genre_folder_b: Some("house"),
        bpm_range: (90.0, 128.0),
        bpm_diff: (8.0, 30.0),
        track_count: 2,
        summary: "Bridge a BPM gap smoothly by locking SYNC and gliding the tempo slider up gradually over 8–16 bars instead of cutting abruptly.",
        goal: "Glide BPM smoothly by at least 6% while both tracks stay beat-locked, swap bass cleanly, then fade Deck A out.",
        no_sync: false,
        supports_blind: false,
        solo: false,
        transitions: 1,
        technique: Some(Technique::TempoRide),
        weights: Weights {
            tempo: 1.0,
            beat: 2.0,
            phrasing: 1.0,
            bass: 2.0,
            levels: 1.0,
            smoothness: 1.0,
            key: 0.0,
            rules: 0.0,
            technique: 6.0,
        },
        prepare: PREP_STANDARD,
        steps: &[
            STEP_LOAD_A,
            STEP_PLAY_A,
            STEP_LOAD_B,
            STEP_SYNC_B,
            STEP_BASS_DOWN_B,
            CoachStep {
                target: "[Channel2],volume",
                title: "Bring Deck B in locked with SYNC",
                body: "Start Deck B on Bar 1 and bring its volume fader up with SYNC on. With SYNC locked, both tracks will glide together when you move Deck A's tempo slider.",
                wait: CoachWait::Both(
                    &CoachWait::Above("[Channel2]", "play", 0.5),
                    &CoachWait::Above("[Channel2]", "volume", 0.5),
                ),
                action: None,
                live_hud: true,
                record: true,
            },
            CoachStep {
                target: "[Channel1],rate",
                title: "Glide the tempo up smoothly, then fade A out",
                body: "Slowly push Deck A's pitch slider faster over 8+ beats (at least +6% BPM) so both tracks climb smoothly together. Swap {bass} on Bar 1, then fade Deck A out!",
                wait: CoachWait::TransitionComplete { need: 1 },
                action: Some(("Finish & Score", CoachAction::FinishNow)),
                live_hud: true,
                record: true,
            },
        ],
    },
];

// ---------------------------------------------------------------------------
// Live sample capture & scoring engine
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct DeckSnap {
    pub playing: bool,
    pub seconds: f64,
    pub speed: f64,
    pub volume: f64,
    pub pregain: f64,
    pub orientation: f64,
    pub eq: [f64; 3],
    pub eq_kill: [bool; 3],
    pub filter: f64,
    pub sync_enabled: bool,
    pub beatsync: bool,
    pub keylock: bool,
    pub loop_enabled: bool,
    pub loop_start: f64,
    pub loop_end: f64,
    pub hotcue_active: [bool; 8],
    pub scratch_enabled: bool,
    pub fx_on: bool,
    pub stem_muted: [bool; 4],
    pub stem_vol: [f64; 4],
    pub track_key: String,
    pub grid: Option<BeatGrid>,
    pub fallback_bpm: f64,
}

impl Default for DeckSnap {
    fn default() -> Self {
        Self {
            playing: false,
            seconds: 0.0,
            speed: 0.0,
            volume: 0.0,
            pregain: 1.0,
            orientation: 1.0,
            eq: [1.0, 1.0, 1.0],
            eq_kill: [false; 3],
            filter: 0.5,
            sync_enabled: false,
            beatsync: false,
            keylock: false,
            loop_enabled: false,
            loop_start: 0.0,
            loop_end: 0.0,
            hotcue_active: [false; 8],
            scratch_enabled: false,
            fx_on: false,
            stem_muted: [false; 4],
            stem_vol: [1.0; 4],
            track_key: String::new(),
            grid: None,
            fallback_bpm: 0.0,
        }
    }
}

impl DeckSnap {
    pub fn beat_at(&self, s: f64) -> Option<f64> {
        if let Some(g) = &self.grid {
            if !g.is_empty() {
                return Some(g.beat_at(s));
            }
        }
        if self.fallback_bpm > 0.0 {
            Some(s * self.fallback_bpm / 60.0)
        } else {
            None
        }
    }

    pub fn bpm_at(&self, s: f64) -> Option<f64> {
        if let Some(g) = &self.grid {
            if !g.is_empty() {
                return Some(g.bpm_at(s));
            }
        }
        (self.fallback_bpm > 0.0).then_some(self.fallback_bpm)
    }

    pub fn eff_bpm(&self) -> Option<f64> {
        let base = self.bpm_at(self.seconds)?;
        let sp = self.speed.abs();
        (sp > 0.05).then_some(base * sp)
    }

    pub fn eq_gain(&self, band: usize) -> f64 {
        if self.eq_kill[band] {
            0.0
        } else {
            self.eq[band]
        }
    }

    pub fn stem_gain(&self, stem_idx: usize) -> f64 {
        if self.stem_muted[stem_idx] {
            0.0
        } else {
            self.stem_vol[stem_idx].clamp(0.0, 2.0)
        }
    }

    pub fn has_non_vocal_stem_cut(&self) -> bool {
        (0..3).any(|i| self.stem_muted[i] || self.stem_vol[i] < 0.25)
    }
}

#[derive(Clone, Debug)]
pub struct Sample {
    pub t: f64,
    pub decks: [DeckSnap; 2],
    pub crossfader: f64,
    pub xfader_enabled: bool,
    pub xfader_shape: u8,
    pub xfader_cut_in: f64,
    pub xfader_reverse: bool,
}

impl Sample {
    fn xfader_gain(&self, d: usize) -> f64 {
        if !self.xfader_enabled {
            return 1.0;
        }
        let mut x = self.crossfader;
        if self.xfader_reverse {
            x = -x;
        }
        let t = (x.clamp(-1.0, 1.0) + 1.0) * 0.5;
        let sides = match self.xfader_shape {
            1 => [1.0 - t, t],
            2 => {
                let cut = self.xfader_cut_in.clamp(0.001, 0.5);
                [((1.0 - t) / cut).min(1.0), (t / cut).min(1.0)]
            }
            _ => {
                let a = t * std::f64::consts::FRAC_PI_2;
                [
                    (a.cos() * std::f64::consts::SQRT_2).min(1.0),
                    (a.sin() * std::f64::consts::SQRT_2).min(1.0),
                ]
            }
        };
        let o = self.decks[d].orientation;
        if o < 0.5 {
            sides[0]
        } else if o > 1.5 {
            sides[1]
        } else {
            1.0
        }
    }

    pub fn deck_gain(&self, d: usize) -> f64 {
        let dk = &self.decks[d];
        if !dk.playing {
            return 0.0;
        }
        dk.volume * dk.pregain * self.xfader_gain(d)
    }

    pub fn deck_low(&self, d: usize) -> f64 {
        let dk = &self.decks[d];
        let f = dk.filter;
        let hp = if f <= 0.55 {
            1.0
        } else {
            (1.0 - (f - 0.55) / 0.3).max(0.0)
        };
        let bass_stem = dk.stem_gain(1).min(1.0);
        self.deck_gain(d) * dk.eq_gain(0).min(2.0) * hp * bass_stem
    }

    pub fn deck_body(&self, d: usize) -> f64 {
        let dk = &self.decks[d];
        let filt = 1.0 - ((dk.filter - 0.5).abs() * 1.6).min(1.0) * 0.8;
        let eqm = (dk.eq_gain(0) + dk.eq_gain(1) + dk.eq_gain(2)) / 3.0;
        self.deck_gain(d) * eqm.min(2.0) * filt
    }

    pub fn heard(&self, d: usize) -> bool {
        self.deck_gain(d) > AUDIBLE && self.decks[d].bpm_at(self.decks[d].seconds).is_some()
    }
}

#[derive(Clone, Debug)]
pub struct MetricScore {
    #[allow(dead_code)]
    pub id: &'static str,
    pub label: &'static str,
    pub score: u32,
    pub detail: String,
    pub weight: f64,
}

#[derive(Clone, Debug)]
pub struct TimelinePoint {
    pub out_bass: f32,
    pub in_bass: f32,
    pub beat_norm: f32,
    pub clash: bool,
}

#[derive(Clone, Debug)]
pub struct CoachReport {
    pub overall: u32,
    pub grade: &'static str,
    pub metrics: Vec<MetricScore>,
    pub timeline: Vec<TimelinePoint>,
    pub tips: Vec<String>,
    pub new_best: bool,
    /// Best transition time window `(start_t, end_t)` in sample seconds, for audio replay.
    pub best_span_t: Option<(f64, f64)>,
    pub transition_count: usize,
}

fn lin(x: f64, best: f64, worst: f64) -> f64 {
    if (best - worst).abs() < 1e-12 {
        return 100.0;
    }
    (((x - worst) / (best - worst)) * 100.0).clamp(0.0, 100.0)
}

fn wrap(x: f64, period: f64) -> f64 {
    ((x + period * 0.5).rem_euclid(period)) - period * 0.5
}

fn median(mut v: Vec<f64>) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(|a, b| a.total_cmp(b));
    let mid = v.len() / 2;
    if v.len() % 2 == 1 {
        v[mid]
    } else {
        (v[mid - 1] + v[mid]) * 0.5
    }
}

fn grade_for(score: u32) -> &'static str {
    if score >= 90 {
        "Great"
    } else if score >= 75 {
        "Good"
    } else if score >= 55 {
        "Getting there"
    } else {
        "Needs work"
    }
}

pub fn camelot_compatible(a: &str, b: &str) -> Option<bool> {
    let parse = |s: &str| -> Option<(i32, char)> {
        let s = s.trim();
        if s.len() < 2 {
            return None;
        }
        let letter = s.chars().last()?.to_ascii_uppercase();
        if letter != 'A' && letter != 'B' {
            return None;
        }
        let num: i32 = s[..s.len() - 1].parse().ok()?;
        (1..=12).contains(&num).then_some((num, letter))
    };
    let (na, la) = parse(a)?;
    let (nb, lb) = parse(b)?;
    if la == lb {
        let d = (na - nb).rem_euclid(12).min((nb - na).rem_euclid(12));
        Some(d <= 1)
    } else {
        Some(na == nb)
    }
}

#[derive(Clone, Debug)]
struct TransitionSpan {
    out_deck: usize,
    in_deck: usize,
    entry_idx: usize,
    start_idx: usize,
    end_idx: usize,
}

fn find_transitions(samples: &[Sample]) -> Vec<TransitionSpan> {
    let mut out = Vec::new();
    let n = samples.len();
    let mut i = 0;
    while i < n {
        if samples[i].heard(0) && samples[i].heard(1) {
            let mut j = i;
            while j < n && samples[j].heard(0) && samples[j].heard(1) {
                j += 1;
            }
            let dur = samples[j - 1].t - samples[i].t;
            if dur >= 2.0 {
                let first_heard = |d: usize| -> usize {
                    let mut k = i;
                    while k > 0 && samples[k - 1].deck_gain(d) > 0.02 {
                        k -= 1;
                    }
                    k
                };
                let f0 = first_heard(0);
                let f1 = first_heard(1);
                let (out_deck, in_deck) = if f0 <= f1 { (0, 1) } else { (1, 0) };
                let entry_idx = f0.max(f1);
                let mut end_idx = j - 1;
                while end_idx + 1 < n && samples[end_idx + 1].heard(out_deck) {
                    end_idx += 1;
                }
                out.push(TransitionSpan {
                    out_deck,
                    in_deck,
                    entry_idx,
                    start_idx: i,
                    end_idx,
                });
            }
            i = j;
        } else {
            i += 1;
        }
    }
    out
}

fn build_timeline(samples: &[Sample], sp: &TransitionSpan, ratio: f64) -> Vec<TimelinePoint> {
    let slice = &samples[sp.start_idx..=sp.end_idx];
    if slice.is_empty() {
        return Vec::new();
    }
    let bins = slice.len().min(TIMELINE_BINS);
    let o = sp.out_deck;
    let n = sp.in_deck;
    let mut out = Vec::with_capacity(bins);
    for b in 0..bins {
        let a = b * slice.len() / bins;
        let z = ((b + 1) * slice.len() / bins).max(a + 1).min(slice.len());
        let chunk = &slice[a..z];
        let mut out_bass = 0.0_f64;
        let mut in_bass = 0.0_f64;
        let mut beat_sum = 0.0_f64;
        let mut beat_cnt = 0usize;
        let mut clash = false;
        for s in chunk {
            let lo = s.deck_low(o).clamp(0.0, 1.0);
            let ln = s.deck_low(n).clamp(0.0, 1.0);
            out_bass += lo;
            in_bass += ln;
            if lo > BASS_ON && ln > BASS_ON {
                clash = true;
            }
            if let (Some(bo), Some(bn), Some(eb)) = (
                s.decks[o].beat_at(s.decks[o].seconds),
                s.decks[n].beat_at(s.decks[n].seconds),
                s.decks[o].eff_bpm(),
            ) {
                let ms = wrap(bn * ratio - bo, 1.0).abs() * 60_000.0 / eb;
                beat_sum += (ms / 60.0).clamp(0.0, 1.0);
                beat_cnt += 1;
            }
        }
        let len = chunk.len() as f64;
        out.push(TimelinePoint {
            out_bass: (out_bass / len) as f32,
            in_bass: (in_bass / len) as f32,
            beat_norm: if beat_cnt > 0 {
                (beat_sum / beat_cnt as f64) as f32
            } else {
                0.0
            },
            clash,
        });
    }
    out
}

/// Evaluates recorded samples against `lesson` and produces a full score report.
pub fn evaluate(samples: &[Sample], lesson: &CoachLesson) -> CoachReport {
    if lesson.solo {
        return evaluate_scratch(samples, lesson);
    }
    if lesson.technique == Some(Technique::QuickCut) {
        return evaluate_quick_cut(samples, lesson);
    }

    let spans = find_transitions(samples);
    if spans.is_empty() {
        return CoachReport {
            overall: 0,
            grade: "Needs work",
            metrics: Vec::new(),
            timeline: Vec::new(),
            tips: vec![
                "No transition was recorded: both decks need to be heard together for at least 2 seconds."
                    .into(),
            ],
            new_best: false,
            best_span_t: None,
            transition_count: 0,
        };
    }

    struct ScoredTr {
        num: usize,
        score: u32,
        metrics: Vec<MetricScore>,
        tips: Vec<(f64, String)>,
        timeline: Vec<TimelinePoint>,
        span_t: (f64, f64),
    }

    let mut tr_scores: Vec<ScoredTr> = Vec::new();
    for (ti, sp) in spans.iter().enumerate() {
        let (score, metrics, tips, timeline) = score_transition(samples, sp, lesson, ti + 1);
        tr_scores.push(ScoredTr {
            num: ti + 1,
            score,
            metrics,
            tips,
            timeline,
            span_t: (samples[sp.start_idx].t, samples[sp.end_idx].t),
        });
    }
    let transition_count = tr_scores.len();

    // Live Set Coach (Free Mix, lesson.number == 0) averages ALL transitions in the set.
    let is_live_set = lesson.number == 0 && transition_count > 1;
    let set_summary_detail = if is_live_set {
        Some(
            tr_scores
                .iter()
                .map(|t| format!("T{}: {}", t.num, t.score))
                .collect::<Vec<_>>()
                .join(" · "),
        )
    } else {
        None
    };

    tr_scores.sort_by(|a, b| b.score.cmp(&a.score));

    let overall = if is_live_set {
        let avg = tr_scores.iter().map(|t| t.score as f64).sum::<f64>() / transition_count as f64;
        avg.round().clamp(0.0, 100.0) as u32
    } else {
        let need = lesson.transitions.max(1);
        let kept = &tr_scores[..tr_scores.len().min(need)];
        let mut avg = kept.iter().map(|t| t.score as f64).sum::<f64>() / (need as f64);
        if tr_scores.len() < need {
            avg *= (tr_scores.len() as f64) / (need as f64);
        }
        avg.round().clamp(0.0, 100.0) as u32
    };

    let mut best_metrics = tr_scores[0].metrics.clone();
    if let Some(summary) = set_summary_detail {
        best_metrics.insert(
            0,
            MetricScore {
                id: "set_transitions",
                label: "All set transitions",
                score: overall,
                detail: summary,
                weight: 1.0,
            },
        );
    }
    let best_timeline = tr_scores[0].timeline.clone();
    let best_span_t = Some(tr_scores[0].span_t);

    let mut all_tips: Vec<(f64, String)> = tr_scores
        .iter()
        .take(lesson.transitions.max(2))
        .flat_map(|t| t.tips.clone())
        .collect();
    all_tips.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut tips = Vec::new();
    for (_, msg) in all_tips {
        if !tips.contains(&msg) {
            tips.push(msg);
            if tips.len() == 3 {
                break;
            }
        }
    }

    CoachReport {
        overall,
        grade: grade_for(overall),
        metrics: best_metrics,
        timeline: best_timeline,
        tips,
        new_best: false,
        best_span_t,
        transition_count,
    }
}

fn score_transition(
    samples: &[Sample],
    sp: &TransitionSpan,
    lesson: &CoachLesson,
    tr_num: usize,
) -> (u32, Vec<MetricScore>, Vec<(f64, String)>, Vec<TimelinePoint>) {
    let w = lesson.weights;
    let o = sp.out_deck;
    let n = sp.in_deck;
    let t0 = samples[sp.start_idx].t;
    let t1 = samples[sp.end_idx].t;
    let entry_t = samples[sp.entry_idx].t;
    let slice = &samples[sp.start_idx..=sp.end_idx];

    let mut metrics = Vec::new();
    let mut tips: Vec<(f64, String)> = Vec::new();
    let mut ratio_used = 1.0;

    // 1. Tempo match
    let mut tempo_errs = Vec::new();
    for s in slice.iter().step_by(4) {
        if let (Some(bo), Some(bn)) = (s.decks[o].eff_bpm(), s.decks[n].eff_bpm()) {
            let r = [1.0, 2.0, 0.5]
                .into_iter()
                .min_by(|a, b| (bn * a / bo - 1.0).abs().total_cmp(&(bn * b / bo - 1.0).abs()))
                .unwrap_or(1.0);
            ratio_used = r;
            tempo_errs.push((bn * r / bo - 1.0).abs() * 100.0);
        }
    }
    if !tempo_errs.is_empty() && w.tempo > 0.0 {
        let e = median(tempo_errs);
        let sc = lin(e, 0.1, 2.0);
        metrics.push(MetricScore {
            id: "tempo",
            label: "Tempo match",
            score: sc.round() as u32,
            detail: format!("{e:.2}% apart"),
            weight: w.tempo,
        });
        if sc < 80.0 {
            tips.push((
                sc,
                format!(
                    "Transition {tr_num}: tempos were {e:.2}% apart. Adjust the tempo until the kicks stop drifting (aim for under 0.1%)."
                ),
            ));
        }
    }

    // 2. Beat alignment (ms)
    let mut beat_diffs = Vec::new();
    for s in slice {
        if s.t < t0 + 1.0 {
            continue;
        }
        if let (Some(bo), Some(bn), Some(eb)) = (
            s.decks[o].beat_at(s.decks[o].seconds),
            s.decks[n].beat_at(s.decks[n].seconds),
            s.decks[o].eff_bpm(),
        ) {
            let ms = wrap(bn * ratio_used - bo, 1.0).abs() * 60_000.0 / eb;
            beat_diffs.push(ms);
        }
    }
    if !beat_diffs.is_empty() && w.beat > 0.0 {
        let mean = beat_diffs.iter().sum::<f64>() / beat_diffs.len() as f64;
        beat_diffs.sort_by(|a, b| a.total_cmp(b));
        let p90 = beat_diffs[((beat_diffs.len() as f64 * 0.9) as usize).min(beat_diffs.len() - 1)];
        let sc = 0.7 * lin(mean, 8.0, 60.0) + 0.3 * lin(p90, 15.0, 90.0);
        metrics.push(MetricScore {
            id: "beat",
            label: "Beat alignment",
            score: sc.round() as u32,
            detail: format!("{mean:.0} ms avg (worst {p90:.0} ms)"),
            weight: w.beat,
        });
        if sc < 80.0 {
            tips.push((
                sc,
                format!(
                    "Transition {tr_num}: beats averaged {mean:.0} ms apart. Under 10 ms sounds like one kick — nudge gently when you hear doubling."
                ),
            ));
        }
    }

    // 3. Phrasing & downbeat alignment
    if w.phrasing > 0.0 {
        let es = &samples[sp.entry_idx];
        if let (Some(bo), Some(bn)) = (
            es.decks[o].beat_at(es.decks[o].seconds),
            es.decks[n].beat_at(es.decks[n].seconds),
        ) {
            let bar_off = ((bn * ratio_used - bo).round() as i64).rem_euclid(4);
            let out_ph = wrap(bo, 32.0).abs();
            let out_16 = wrap(bo, 16.0).abs();
            let in_ph = wrap(bn, 32.0).abs();
            let mut sc = if out_ph <= 1.0 {
                100.0
            } else if out_16 <= 1.0 {
                70.0
            } else {
                lin(out_ph, 1.0, 12.0)
            };
            if in_ph > 1.0 {
                sc *= 0.65;
            }
            if bar_off != 0 && w.beat > 0.0 {
                sc *= 0.5;
            }
            metrics.push(MetricScore {
                id: "phrasing",
                label: "Phrasing",
                score: sc.round() as u32,
                detail: if bar_off == 0 || w.beat == 0.0 {
                    format!("{out_ph:.1} beats from phrase")
                } else {
                    format!("{out_ph:.1} beats off · downbeat {bar_off} off")
                },
                weight: w.phrasing,
            });
            if sc < 80.0 {
                let mut msg = format!(
                    "Transition {tr_num}: incoming track started {out_ph:.1} beats from an 8-bar phrase."
                );
                if bar_off != 0 && w.beat > 0.0 {
                    msg.push_str(&format!(
                        " Downbeats were {bar_off} beat(s) apart — cue on beat 1."
                    ));
                }
                tips.push((sc, msg));
            }
        }
    }

    // 4. Bass clash
    let mut clash_s = 0.0;
    for pair in slice.windows(2) {
        let dt = (pair[1].t - pair[0].t).clamp(0.0, 0.25);
        if pair[0].deck_low(o) > BASS_ON && pair[0].deck_low(n) > BASS_ON {
            clash_s += dt;
        }
    }
    let beat_s = 60.0 / slice[0].decks[o].eff_bpm().unwrap_or(120.0);
    if w.bass > 0.0 {
        let sc = lin(clash_s, beat_s * 2.0, 8.0);
        metrics.push(MetricScore {
            id: "bass",
            label: "Bass (no clash)",
            score: sc.round() as u32,
            detail: format!("{clash_s:.1} s doubled"),
            weight: w.bass,
        });
        if sc < 80.0 {
            tips.push((
                sc,
                format!(
                    "Transition {tr_num}: both basslines played together for {clash_s:.1} s. Cut the incoming track's bass until the swap."
                ),
            ));
        }
    }

    // 5. Volume steadiness
    if w.levels > 0.0 {
        let before: Vec<f64> = samples[..sp.entry_idx]
            .iter()
            .rev()
            .take(60)
            .map(|s| s.deck_body(o))
            .filter(|&v| v > 0.05)
            .collect();
        let ref_lvl = if before.is_empty() {
            1.0
        } else {
            median(before)
        };
        let (mut dip, mut bump, mut off_s) = (0.0_f64, 0.0_f64, 0.0_f64);
        for pair in slice.windows(2) {
            let dt = (pair[1].t - pair[0].t).clamp(0.0, 0.25);
            let total = (pair[0].deck_body(o).powi(2) + pair[0].deck_body(n).powi(2)).sqrt();
            let db = 20.0 * (total.max(1e-4) / ref_lvl.max(1e-4)).log10();
            dip = dip.min(db);
            bump = bump.max(db);
            if !(-4.0..=3.0).contains(&db) {
                off_s += dt;
            }
        }
        let sc = lin(off_s, 0.5, 8.0) * if bump > 6.0 { 0.7 } else { 1.0 };
        metrics.push(MetricScore {
            id: "levels",
            label: "Volume steadiness",
            score: sc.round() as u32,
            detail: format!("dip {dip:.1} dB · bump +{bump:.1} dB"),
            weight: w.levels,
        });
        if sc < 80.0 {
            tips.push((
                sc,
                format!(
                    "Transition {tr_num}: volume dipped to {dip:.1} dB / bumped to +{bump:.1} dB. Bring one fader up as the other comes down."
                ),
            ));
        }
    }

    // 6. Smooth moves
    if w.smoothness > 0.0 {
        let mut abrupt = 0usize;
        let window_start = samples.partition_point(|s| s.t < t0 - 1.5);
        let window_end = samples.partition_point(|s| s.t <= t1 + 1.0);
        let sub = &samples[window_start..window_end.min(samples.len())];
        let mut last_jump: [f64; 5] = [-10.0; 5];
        for (idx, s) in sub.iter().enumerate() {
            let mut k = idx;
            while k > 0 && s.t - sub[k].t < 0.15 {
                k -= 1;
            }
            let prev = &sub[k];
            let checks = [
                ((s.decks[o].volume - prev.decks[o].volume).abs(), 1.0),
                ((s.decks[n].volume - prev.decks[n].volume).abs(), 1.0),
                ((s.crossfader - prev.crossfader).abs(), 2.0),
                ((s.decks[o].eq[0] - prev.decks[o].eq[0]).abs(), 4.0),
                ((s.decks[n].eq[0] - prev.decks[n].eq[0]).abs(), 4.0),
            ];
            for (ci, (delta, span)) in checks.into_iter().enumerate() {
                if delta / span >= 0.4 && s.t - last_jump[ci] >= 0.5 {
                    abrupt += 1;
                    last_jump[ci] = s.t;
                }
            }
        }
        let sc = lin(abrupt as f64, 0.0, 4.0);
        metrics.push(MetricScore {
            id: "smoothness",
            label: "Smooth moves",
            score: sc.round() as u32,
            detail: format!("{abrupt} sudden jump(s)"),
            weight: w.smoothness,
        });
        if sc < 75.0 {
            tips.push((
                sc,
                format!(
                    "Transition {tr_num}: {abrupt} sudden fader/EQ jump(s). Move controls gradually over 1–2 beats unless cutting."
                ),
            ));
        }
    }

    // 7. Rules (no SYNC)
    if lesson.no_sync && w.rules > 0.0 {
        let win_start = samples.partition_point(|s| s.t < entry_t - 30.0);
        let sync_used = samples[win_start..=sp.end_idx].iter().any(|s| {
            s.decks[0].sync_enabled
                || s.decks[1].sync_enabled
                || s.decks[0].beatsync
                || s.decks[1].beatsync
        });
        let sc = if sync_used { 0.0 } else { 100.0 };
        metrics.push(MetricScore {
            id: "rules",
            label: "Rules (no SYNC)",
            score: sc as u32,
            detail: if sync_used {
                "SYNC used".into()
            } else {
                "By ear ✓".into()
            },
            weight: w.rules,
        });
        if sync_used {
            tips.push((
                0.0,
                "SYNC was switched on — this lesson is about matching tempo and beats by ear."
                    .into(),
            ));
        }
    }

    // 8. Key compatibility
    if w.key > 0.0 {
        let ka = &samples[sp.entry_idx].decks[o].track_key;
        let kb = &samples[sp.entry_idx].decks[n].track_key;
        if let Some(mut ok) = camelot_compatible(ka, kb) {
            let sp_in = samples[sp.start_idx].decks[n].speed.abs();
            let shift = if sp_in > 0.1 {
                12.0 * sp_in.log2()
            } else {
                0.0
            };
            let keylock = samples[sp.entry_idx].decks[n].keylock;
            if !keylock && shift.abs() > 0.5 {
                ok = false;
            }
            let sc = if ok { 100.0 } else { 30.0 };
            metrics.push(MetricScore {
                id: "key",
                label: "Key match",
                score: sc as u32,
                detail: format!("{ka} → {kb}"),
                weight: w.key,
            });
            if !ok {
                tips.push((
                    sc,
                    format!(
                        "Keys {ka} → {kb} clash (pick same key, ±1 on the Camelot wheel, or A↔B; turn on KEYLOCK if shifting tempo)."
                    ),
                ));
            }
        }
    }

    // 9. Lesson-specific technique
    if let Some(tech) = lesson.technique {
        if w.technique > 0.0 {
            score_technique(
                samples,
                sp,
                tech,
                w.technique,
                ratio_used,
                &mut metrics,
                &mut tips,
            );
        }
    }

    let timeline = build_timeline(samples, sp, ratio_used);
    let num: f64 = metrics.iter().map(|m| m.score as f64 * m.weight).sum();
    let den: f64 = metrics.iter().map(|m| m.weight).sum();
    let total = if den > 0.0 {
        (num / den).round().clamp(0.0, 100.0) as u32
    } else {
        0
    };
    (total, metrics, tips, timeline)
}

fn score_technique(
    samples: &[Sample],
    sp: &TransitionSpan,
    tech: Technique,
    weight: f64,
    ratio: f64,
    metrics: &mut Vec<MetricScore>,
    tips: &mut Vec<(f64, String)>,
) {
    let o = sp.out_deck;
    let n = sp.in_deck;
    let win_start = samples.partition_point(|s| s.t < samples[sp.entry_idx].t - 20.0);
    let win_end = samples.partition_point(|s| s.t <= samples[sp.end_idx].t + 3.0);
    let win = &samples[win_start..win_end.min(samples.len())];
    let slice = &samples[sp.start_idx..=sp.end_idx];

    match tech {
        Technique::EqSwap => {
            let entry_low = samples[sp.entry_idx].decks[n].eq_gain(0);
            let start_t = slice.iter().find(|s| s.deck_low(n) > 0.15).map(|s| s.t);
            let end_t = slice
                .iter()
                .find(|s| s.deck_low(n) > BASS_ON && s.deck_low(o) < 0.15)
                .map(|s| s.t);
            let swap_dur = match (start_t, end_t) {
                (Some(a), Some(b)) if b >= a => Some(b - a),
                _ => None,
            };
            let mut sc = if entry_low <= 0.35 {
                100.0
            } else {
                lin(entry_low, 0.35, 1.0)
            };
            match swap_dur {
                None => sc *= 0.3,
                Some(d) => sc *= lin(d, 2.0, 12.0) / 100.0 * 0.5 + 0.5,
            }
            let detail = match swap_dur {
                Some(d) => format!("entry bass {:.0}% · swap {d:.1} s", entry_low * 100.0),
                None => "no swap detected".into(),
            };
            metrics.push(MetricScore {
                id: "eq_swap",
                label: "Bass swap",
                score: sc.round() as u32,
                detail,
                weight,
            });
            if sc < 75.0 {
                tips.push((
                    sc,
                    "Start the incoming track with its bass cut below 35%, then swap both LOW knobs crisply within 2 seconds.".into(),
                ));
            }
        }
        Technique::Filter => {
            let moved: Vec<(f64, f64)> = win
                .iter()
                .filter(|s| (s.decks[o].filter - 0.5).abs() > 0.03)
                .map(|s| (s.t, s.decks[o].filter))
                .collect();
            let (sc, detail) = if moved.is_empty() {
                (0.0, "filter not moved".into())
            } else {
                let reach = moved
                    .iter()
                    .map(|(_, v)| (*v - 0.5).abs())
                    .fold(0.0_f64, f64::max);
                let dur = moved.last().unwrap().0 - moved.first().unwrap().0;
                let beat_s = 60.0 / samples[sp.entry_idx].decks[o].eff_bpm().unwrap_or(120.0);
                let beats = dur / beat_s;
                let sc = lin(reach, 0.4, 0.1) * 0.5 + lin(beats, 8.0, 1.0) * 0.5;
                (sc, format!("{beats:.1} beats · {:.0}% travel", reach * 200.0))
            };
            metrics.push(MetricScore {
                id: "filter",
                label: "Filter sweep",
                score: sc.round() as u32,
                detail,
                weight,
            });
            if sc < 75.0 {
                tips.push((
                    sc,
                    "Sweep Deck A's filter smoothly over at least 8 beats, reaching near the edge."
                        .into(),
                ));
            }
        }
        Technique::Loop => {
            let mut loop_scores = Vec::new();
            let mut best_detail = String::from("no loop used");
            for d in [o, n] {
                for pair in win.windows(2) {
                    if !pair[0].decks[d].loop_enabled && pair[1].decks[d].loop_enabled {
                        let dk = &pair[1].decks[d];
                        if dk.loop_end > dk.loop_start {
                            if let (Some(b0), Some(b1), Some(bpm)) = (
                                dk.beat_at(dk.loop_start),
                                dk.beat_at(dk.loop_end),
                                dk.bpm_at(dk.loop_start),
                            ) {
                                let len = b1 - b0;
                                let pow2 = [0.25, 0.5, 1.0, 2.0, 4.0, 8.0, 16.0, 32.0]
                                    .into_iter()
                                    .min_by(|a, b| (a - len).abs().total_cmp(&(b - len).abs()))
                                    .unwrap_or(4.0);
                                let off_ms = wrap(b0, 1.0).abs() * 60_000.0 / bpm;
                                let s = lin(off_ms, 10.0, 60.0)
                                    * if (len - pow2).abs() < 0.08 { 1.0 } else { 0.6 };
                                loop_scores.push(s);
                                best_detail = format!("{len:.1} beats · {off_ms:.0} ms from beat");
                            }
                        }
                    }
                }
            }
            let sc = if loop_scores.is_empty() {
                0.0
            } else {
                loop_scores.iter().sum::<f64>() / loop_scores.len() as f64
            };
            metrics.push(MetricScore {
                id: "loop",
                label: "Loop timing",
                score: sc.round() as u32,
                detail: best_detail,
                weight,
            });
            if sc < 75.0 {
                tips.push((
                    sc,
                    "Trigger a 4- or 8-beat loop right on the downbeat (within 10 ms).".into(),
                ));
            }
        }
        Technique::EchoOut => {
            let used = win.iter().any(|s| s.decks[o].fx_on);
            let end_s = &samples[sp.end_idx];
            let bo = end_s.decks[o]
                .beat_at(end_s.decks[o].seconds)
                .map(|b| wrap(b, 16.0).abs())
                .unwrap_or(99.0);
            let bn = end_s.decks[n]
                .beat_at(end_s.decks[n].seconds)
                .map(|b| wrap(b, 16.0).abs())
                .unwrap_or(99.0);
            let off = bo.min(bn);
            let sc = (if used { 100.0 } else { 20.0 })
                * if off <= 1.0 { 1.0 } else { lin(off, 1.0, 6.0) / 100.0 };
            metrics.push(MetricScore {
                id: "echo_out",
                label: "Echo-out",
                score: sc.round() as u32,
                detail: if used {
                    format!("echo ON · cut {off:.1} beats off phrase")
                } else {
                    "echo not turned on".into()
                },
                weight,
            });
            if sc < 75.0 {
                tips.push((
                    sc,
                    "Turn Deck A's Echo on 2 beats before the phrase ends, then cut A right on Bar 1."
                        .into(),
                ));
            }
        }
        Technique::HotCue => {
            let mut drops = Vec::new();
            let mut detail = String::from("no hot cue triggered");
            for idx in 1..win.len() {
                let fired = (0..8).any(|k| {
                    !win[idx - 1].decks[n].hotcue_active[k] && win[idx].decks[n].hotcue_active[k]
                });
                if !fired {
                    continue;
                }
                let mut errs = Vec::new();
                for s in &win[idx..win.len().min(idx + 30)] {
                    if let (Some(bo), Some(bn), Some(eb)) = (
                        s.decks[o].beat_at(s.decks[o].seconds),
                        s.decks[n].beat_at(s.decks[n].seconds),
                        s.decks[o].eff_bpm(),
                    ) {
                        errs.push(wrap(bn * ratio - bo, 1.0).abs() * 60_000.0 / eb);
                    }
                }
                let bar = win[idx].decks[o]
                    .beat_at(win[idx].decks[o].seconds)
                    .map(|b| wrap(b, 4.0).abs())
                    .unwrap_or(9.0);
                if !errs.is_empty() {
                    let e = median(errs);
                    let sc = lin(e, 15.0, 90.0) * if bar <= 0.5 { 1.0 } else { 0.7 };
                    drops.push(sc);
                    detail = format!("{e:.0} ms off beat · {bar:.1} from bar");
                }
            }
            let sc = if drops.is_empty() {
                0.0
            } else {
                drops.iter().sum::<f64>() / drops.len() as f64
            };
            metrics.push(MetricScore {
                id: "hotcue",
                label: "Hot cue drop",
                score: sc.round() as u32,
                detail,
                weight,
            });
            if sc < 75.0 {
                tips.push((
                    sc,
                    "Hit Hot Cue 1 right on beat 1 of Deck A's bar so the drop locks into the pocket."
                        .into(),
                ));
            }
        }
        Technique::Stems => {
            let mut full_iso = false;
            let mut partial_iso = false;
            for s in slice.iter().chain(win.iter()) {
                for d in [o, n] {
                    let dk = &s.decks[d];
                    let drums_cut = dk.stem_gain(0) < 0.25;
                    let bass_cut = dk.stem_gain(1) < 0.25;
                    let instru_cut = dk.stem_gain(2) < 0.25;
                    let vocal_up = dk.stem_gain(3) >= 0.5;
                    if drums_cut && bass_cut && vocal_up {
                        full_iso = true;
                    } else if (drums_cut || bass_cut || instru_cut) && vocal_up {
                        partial_iso = true;
                    }
                }
            }
            let (sc, detail) = if full_iso {
                (100.0, "drums & bass stripped · vocals isolated ✓".into())
            } else if partial_iso {
                (75.0, "partial stem isolation".into())
            } else {
                (0.0, "no stem isolation detected".into())
            };
            metrics.push(MetricScore {
                id: "stems",
                label: "Stem vocal isolation",
                score: sc as u32,
                detail,
                weight,
            });
            if sc < 85.0 {
                tips.push((
                    sc,
                    "Switch to STEMS mode and mute or cut both Drums and Bass on Deck A while keeping Vocals up, then bring Deck B's beat in underneath.".into(),
                ));
            }
        }
        Technique::DoubleDrop => {
            let mut full_both_s = 0.0;
            let mut clash_during_double_s = 0.0;
            for pair in slice.windows(2) {
                let dt = (pair[1].t - pair[0].t).clamp(0.0, 0.25);
                if pair[0].deck_gain(o) >= 0.72 && pair[0].deck_gain(n) >= 0.72 {
                    full_both_s += dt;
                    if pair[0].deck_low(o) > BASS_ON && pair[0].deck_low(n) > BASS_ON {
                        clash_during_double_s += dt;
                    }
                }
            }
            let hold_sc = lin(full_both_s, 6.0, 1.0);
            let clean_sc = lin(clash_during_double_s, 0.5, 4.0);
            let sc = hold_sc * 0.65 + clean_sc * 0.35;
            metrics.push(MetricScore {
                id: "double_drop",
                label: "Double drop ride",
                score: sc.round() as u32,
                detail: format!("{full_both_s:.1} s full energy · {clash_during_double_s:.1} s clash"),
                weight,
            });
            if sc < 75.0 {
                tips.push((
                    sc,
                    "Keep both channel faders >= 75% together for at least 6 seconds on the drop while keeping only one bassline up.".into(),
                ));
            }
        }
        Technique::VocalMashup => {
            let bpm = slice[0].decks[o].eff_bpm().unwrap_or(122.0);
            let mut cur_s = 0.0_f64;
            let mut max_s = 0.0_f64;
            for pair in slice.windows(2) {
                let dt = (pair[1].t - pair[0].t).clamp(0.0, 0.25);
                let s = &pair[0];
                let iso_on_either = [o, n].into_iter().any(|d| {
                    let dk = &s.decks[d];
                    dk.stem_gain(0) < 0.25 && dk.stem_gain(1) < 0.25 && dk.stem_gain(3) >= 0.5
                });
                let no_clash = !(s.deck_low(o) > BASS_ON && s.deck_low(n) > BASS_ON);
                if iso_on_either && no_clash {
                    cur_s += dt;
                    max_s = max_s.max(cur_s);
                } else {
                    cur_s = 0.0;
                }
            }
            let beats = max_s * bpm / 60.0;
            let bars = beats / 4.0;
            let sc = lin(beats, 56.0, 4.0);
            metrics.push(MetricScore {
                id: "vocal_mashup",
                label: "16-bar vocal mashup",
                score: sc.round() as u32,
                detail: format!("{bars:.1} bars ({beats:.0} beats) clean vocal ride"),
                weight,
            });
            if sc < 80.0 {
                tips.push((
                    sc,
                    format!(
                        "Held the isolated vocal for {bars:.1} bars — strip Drums & Bass on Deck A and ride Deck A's vocal over Deck B for a full 16 bars!"
                    ),
                ));
            }
        }
        Technique::RescueLoop => {
            let mut held_during_mix = false;
            let mut loop_quality = 0.0_f64;
            let mut detail = String::from("no rescue loop detected");
            for s in slice {
                if s.decks[o].loop_enabled {
                    held_during_mix = true;
                    break;
                }
            }
            for s in win {
                let dk = &s.decks[o];
                if dk.loop_enabled && dk.loop_end > dk.loop_start {
                    if let (Some(b0), Some(b1), Some(bpm)) = (
                        dk.beat_at(dk.loop_start),
                        dk.beat_at(dk.loop_end),
                        dk.bpm_at(dk.loop_start),
                    ) {
                        let len = b1 - b0;
                        let pow2 = [1.0, 2.0, 4.0, 8.0, 16.0]
                            .into_iter()
                            .min_by(|a, b| (a - len).abs().total_cmp(&(b - len).abs()))
                            .unwrap_or(4.0);
                        let off_ms = wrap(b0, 1.0).abs() * 60_000.0 / bpm;
                        let q = lin(off_ms, 15.0, 75.0)
                            * if (len - pow2).abs() < 0.12 { 1.0 } else { 0.65 };
                        if q > loop_quality {
                            loop_quality = q;
                            detail = format!(
                                "{len:.1}-beat loop · {off_ms:.0} ms from beat{}",
                                if held_during_mix { " · held in mix" } else { "" }
                            );
                        }
                    }
                }
            }
            let sc = if loop_quality <= 0.0 {
                0.0
            } else if held_during_mix {
                loop_quality
            } else {
                loop_quality * 0.6
            };
            metrics.push(MetricScore {
                id: "rescue_loop",
                label: "Rescue loop",
                score: sc.round() as u32,
                detail,
                weight,
            });
            if sc < 75.0 {
                tips.push((
                    sc,
                    "Hit ↺ on Deck A to grab a clean 4-beat backward loop and keep it looping while you bring Deck B in."
                        .into(),
                ));
            }
        }
        Technique::LoopBuildup => {
            let mut prev_len: Option<f64> = None;
            let mut max_len = 0.0_f64;
            let mut min_len = f64::MAX;
            let mut halve_steps = 0usize;
            for s in win {
                let dk = &s.decks[o];
                if dk.loop_enabled && dk.loop_end > dk.loop_start {
                    if let (Some(b0), Some(b1)) =
                        (dk.beat_at(dk.loop_start), dk.beat_at(dk.loop_end))
                    {
                        let len = (b1 - b0).max(0.0);
                        if len > 0.05 {
                            max_len = max_len.max(len);
                            min_len = min_len.min(len);
                            if let Some(prev) = prev_len {
                                if len <= prev * 0.65 {
                                    halve_steps += 1;
                                    prev_len = Some(len);
                                } else if len > prev * 1.35 {
                                    prev_len = Some(len);
                                }
                            } else {
                                prev_len = Some(len);
                            }
                        }
                    }
                }
            }
            let (sc, detail): (f64, String) = if max_len <= 0.0 {
                (0.0, "no loop buildup detected".into())
            } else {
                let step_sc = match halve_steps {
                    0 => 20.0,
                    1 => 70.0,
                    _ => 100.0,
                };
                let tight_sc = if min_len <= 1.05 {
                    100.0
                } else if min_len <= 2.1 {
                    80.0
                } else {
                    40.0
                };
                (
                    step_sc * 0.65 + tight_sc * 0.35,
                    format!("{max_len:.1} → {min_len:.2} beats ({halve_steps} halve steps)"),
                )
            };
            metrics.push(MetricScore {
                id: "loop_buildup",
                label: "Loop-halve buildup",
                score: sc.round() as u32,
                detail,
                weight,
            });
            if sc < 75.0 {
                tips.push((
                    sc,
                    "Start a 4-beat loop on Deck A and tap Loop Halve at least twice (4 → 2 → 1 beat) right before dropping Deck B."
                        .into(),
                ));
            }
        }
        Technique::TempoRide => {
            let mut best_pct = 0.0_f64;
            let mut best_jump = 0.0_f64;
            let mut best_range = (0.0_f64, 0.0_f64);
            for d in [o, n] {
                let bpms: Vec<f64> = win
                    .iter()
                    .filter(|s| s.decks[d].playing)
                    .filter_map(|s| s.decks[d].eff_bpm())
                    .collect();
                if bpms.len() >= 4 {
                    let lo = bpms.iter().copied().fold(f64::INFINITY, f64::min);
                    let hi = bpms.iter().copied().fold(0.0_f64, f64::max);
                    if lo > 1.0 {
                        let pct = (hi - lo) / lo * 100.0;
                        let max_jump = bpms
                            .windows(2)
                            .map(|w| (w[1] - w[0]).abs())
                            .fold(0.0_f64, f64::max);
                        if pct > best_pct {
                            best_pct = pct;
                            best_jump = max_jump;
                            best_range = (lo, hi);
                        }
                    }
                }
            }
            let travel_sc = lin(best_pct, 6.0, 1.0);
            let smooth_sc = lin(best_jump, 1.2, 6.0);
            let sc = if best_pct < 0.5 {
                0.0
            } else {
                travel_sc * 0.75 + smooth_sc * 0.25
            };
            let detail = if best_pct < 0.5 {
                "no tempo glide detected".into()
            } else {
                format!(
                    "{:.1} → {:.1} BPM ({best_pct:.1}% glide)",
                    best_range.0, best_range.1
                )
            };
            metrics.push(MetricScore {
                id: "tempo_ride",
                label: "Tempo glide",
                score: sc.round() as u32,
                detail,
                weight,
            });
            if sc < 75.0 {
                tips.push((
                    sc,
                    "Gradually push the pitch slider by at least 6% over 8+ beats while both decks are synced so the tempo climbs smoothly."
                        .into(),
                ));
            }
        }
        Technique::Scratch | Technique::QuickCut => {}
    }
}

fn evaluate_quick_cut(samples: &[Sample], _lesson: &CoachLesson) -> CoachReport {
    // Find when Deck A is heard, then Deck B takes over with Deck A silent.
    let first_a = samples.iter().position(|s| s.heard(0));
    let first_b = first_a.and_then(|ia| {
        samples[ia..]
            .iter()
            .position(|s| s.heard(1))
            .map(|off| ia + off)
    });
    let Some(ib) = first_b else {
        return CoachReport {
            overall: 0,
            grade: "Needs work",
            metrics: Vec::new(),
            timeline: Vec::new(),
            tips: vec![
                "No cut recorded: play Deck A, then snap the crossfader to Deck B on Bar 1."
                    .into(),
            ],
            new_best: false,
            best_span_t: None,
            transition_count: 0,
        };
    };

    // Last moment Deck A is heard (starting from before Deck B enters).
    let mut last_a = first_a.unwrap_or(0);
    for (idx, s) in samples.iter().enumerate() {
        if s.heard(0) {
            last_a = idx;
        }
        // Once Deck A has been silent for > 0.5 s after Deck B entered, stop scanning.
        if idx > ib && !s.heard(0) && s.t - samples[last_a].t > 0.5 {
            break;
        }
    }

    let t_a_end = samples[last_a].t;
    let t_b_start = samples[ib].t;
    // Positive = silence gap between A ending and B starting; negative = overlap duration.
    let gap = t_b_start - t_a_end;
    let crisp_sc = if gap > 0.08 {
        lin(gap, 0.08, 1.0)
    } else if gap < -0.35 {
        lin(-gap, 0.35, 4.0)
    } else {
        100.0
    };
    let crisp_detail = if gap > 0.08 {
        format!("{:.0} ms silence gap", gap * 1000.0)
    } else if gap < -0.05 {
        format!("{:.2} s overlap", -gap)
    } else {
        "instant cut ✓".into()
    };

    // Phrase timing on Deck A cut and Deck B drop.
    let cut_a_off = samples[last_a].decks[0]
        .beat_at(samples[last_a].decks[0].seconds)
        .map(|b| wrap(b, 16.0).abs())
        .unwrap_or(8.0);
    let drop_b_off = samples[ib].decks[1]
        .beat_at(samples[ib].decks[1].seconds)
        .map(|b| wrap(b, 16.0).abs())
        .unwrap_or(8.0);
    let phrase_base = lin(cut_a_off, 1.0, 6.0);
    let phrase_sc = phrase_base * if drop_b_off <= 1.0 { 1.0 } else { 0.7 };

    // Loudness match across the cut.
    let pre_a_gain = samples[..=last_a]
        .iter()
        .rev()
        .take(20)
        .map(|s| s.deck_gain(0))
        .fold(0.0_f64, f64::max);
    let post_b_gain = samples[ib..]
        .iter()
        .take(30)
        .map(|s| s.deck_gain(1))
        .fold(0.0_f64, f64::max);
    let level_diff = (post_b_gain - pre_a_gain).abs();
    let level_sc = lin(level_diff, 0.12, 0.55) * if post_b_gain >= 0.7 { 1.0 } else { 0.6 };

    let metrics = vec![
        MetricScore {
            id: "cut_crispness",
            label: "Cut crispness",
            score: crisp_sc.round() as u32,
            detail: crisp_detail,
            weight: 4.0,
        },
        MetricScore {
            id: "phrasing",
            label: "Bar 1 cut timing",
            score: phrase_sc.round() as u32,
            detail: format!("A {cut_a_off:.1} beats · B {drop_b_off:.1} beats off phrase"),
            weight: 4.0,
        },
        MetricScore {
            id: "levels",
            label: "Drop level",
            score: level_sc.round() as u32,
            detail: format!("A {:.0}% → B {:.0}%", pre_a_gain * 100.0, post_b_gain * 100.0),
            weight: 2.0,
        },
    ];
    let overall = ((crisp_sc * 4.0 + phrase_sc * 4.0 + level_sc * 2.0) / 10.0)
        .round()
        .clamp(0.0, 100.0) as u32;

    let mut tips = Vec::new();
    if crisp_sc < 80.0 {
        if gap > 0.08 {
            tips.push("Press PLAY on Deck B the exact instant you snap the crossfader right so there is no silence gap.".into());
        } else {
            tips.push("Snap the crossfader across in one quick flick instead of riding both tracks together.".into());
        }
    }
    if phrase_sc < 80.0 {
        tips.push("Keep Deck B parked on Beat 1 and execute the cut right on Bar 1 after Bar 8 finishes.".into());
    }
    if level_sc < 80.0 {
        tips.push("Stage Deck B's volume fader all the way up before cutting across with the crossfader.".into());
    }

    let cut_t = t_b_start.min(t_a_end);
    let win_start = samples
        .iter()
        .position(|s| s.t >= (cut_t - 3.0).max(0.0))
        .unwrap_or(0);
    let win_end = samples
        .iter()
        .rposition(|s| s.t <= cut_t + 3.0)
        .unwrap_or(samples.len().saturating_sub(1))
        .max(win_start);
    let span = TransitionSpan {
        out_deck: 0,
        in_deck: 1,
        entry_idx: ib,
        start_idx: win_start,
        end_idx: win_end,
    };
    let timeline = build_timeline(samples, &span, 1.0);

    CoachReport {
        overall,
        grade: grade_for(overall),
        metrics,
        timeline,
        tips,
        new_best: false,
        best_span_t: Some((samples[win_start].t, samples[win_end].t)),
        transition_count: 1,
    }
}

fn evaluate_scratch(samples: &[Sample], _lesson: &CoachLesson) -> CoachReport {
    let mut strokes = 0usize;
    let mut on_time = 0usize;
    for pair in samples.windows(2) {
        for d in 0..2 {
            if !pair[0].decks[d].scratch_enabled && pair[1].decks[d].scratch_enabled {
                strokes += 1;
                let ref_d = if pair[1].heard(1 - d) { 1 - d } else { d };
                if let Some(b) = pair[1].decks[ref_d].beat_at(pair[1].decks[ref_d].seconds) {
                    if wrap(b, 0.5).abs() <= 0.08 {
                        on_time += 1;
                    }
                }
            }
        }
    }
    let pct = if strokes == 0 {
        0.0
    } else {
        100.0 * (on_time as f64) / (strokes as f64)
    };
    let score = pct.round() as u32;
    let mut tips = Vec::new();
    if strokes == 0 {
        tips.push("No scratches detected — make sure VINYL mode is on and touch the top of Deck B's jog wheel.".into());
    } else if score < 70 {
        tips.push(format!(
            "{on_time} of {strokes} strokes landed on an 8th note. Count '1-and-2-and-3-and-4-and' and push forward right on each count."
        ));
    }
    CoachReport {
        overall: score,
        grade: grade_for(score),
        metrics: vec![MetricScore {
            id: "scratch",
            label: "Scratch timing",
            score,
            detail: format!("{on_time} / {strokes} strokes on time"),
            weight: 1.0,
        }],
        timeline: Vec::new(),
        tips,
        new_best: false,
        best_span_t: None,
        transition_count: 0,
    }
}

pub fn score_beatmatch_drill(lock_times_s: &[Option<f64>], sync_used: bool) -> CoachReport {
    let total_rounds = lock_times_s.len().max(1);
    let locked: Vec<f64> = lock_times_s.iter().filter_map(|&t| t).collect();
    let completion = 100.0 * (locked.len() as f64) / (total_rounds as f64);
    let avg_s = if locked.is_empty() {
        30.0
    } else {
        locked.iter().sum::<f64>() / locked.len() as f64
    };
    let speed_sc = if locked.is_empty() {
        0.0
    } else {
        lin(avg_s, 6.0, 28.0)
    };
    let rules_sc = if sync_used { 0.0 } else { 100.0 };
    let overall = ((speed_sc * 4.0 + completion * 3.0 + rules_sc * 3.0) / 10.0)
        .round()
        .clamp(0.0, 100.0) as u32;

    let mut tips = Vec::new();
    if sync_used {
        tips.push("SYNC was triggered during the drill — keep SYNC off to build ear-matching reflexes.".into());
    }
    if locked.len() < total_rounds {
        tips.push(format!(
            "Completed {} of {total_rounds} rounds. Focus on matching the pitch first until the kicks stop drifting, then nudge the jog edge.",
            locked.len()
        ));
    } else if avg_s > 12.0 {
        tips.push(format!(
            "Average lock time was {avg_s:.1} s — try larger initial tempo sweeps to bracket the BPM faster, then fine-tune under 10 s."
        ));
    }
    let round_summary: String = lock_times_s
        .iter()
        .enumerate()
        .map(|(i, t)| match t {
            Some(s) => format!("R{}: {s:.1}s", i + 1),
            None => format!("R{}: skipped", i + 1),
        })
        .collect::<Vec<_>>()
        .join(" · ");

    CoachReport {
        overall,
        grade: grade_for(overall),
        metrics: vec![
            MetricScore {
                id: "drill_speed",
                label: "Lock speed",
                score: speed_sc.round() as u32,
                detail: if locked.is_empty() {
                    "no rounds locked".into()
                } else {
                    format!("{avg_s:.1} s avg")
                },
                weight: 4.0,
            },
            MetricScore {
                id: "drill_completion",
                label: "Rounds locked",
                score: completion.round() as u32,
                detail: round_summary,
                weight: 3.0,
            },
            MetricScore {
                id: "rules",
                label: "Rules (no SYNC)",
                score: rules_sc as u32,
                detail: if sync_used {
                    "SYNC used".into()
                } else {
                    "By ear ✓".into()
                },
                weight: 3.0,
            },
        ],
        timeline: Vec::new(),
        tips,
        new_best: false,
        best_span_t: None,
        transition_count: 0,
    }
}

pub fn score_phrase_drill(rep_errors_ms: &[Option<f64>]) -> CoachReport {
    let total = rep_errors_ms.len().max(1);
    let hits: Vec<f64> = rep_errors_ms.iter().filter_map(|&e| e).collect();
    let completion = 100.0 * (hits.len() as f64) / (total as f64);
    let mean_abs = if hits.is_empty() {
        200.0
    } else {
        hits.iter().map(|e| e.abs()).sum::<f64>() / hits.len() as f64
    };
    let tight = hits.iter().filter(|e| e.abs() <= 35.0).count();
    let tight_pct = if hits.is_empty() {
        0.0
    } else {
        100.0 * (tight as f64) / (total as f64)
    };
    let acc_sc = if hits.is_empty() {
        0.0
    } else {
        lin(mean_abs, 15.0, 140.0)
    };
    let overall = ((acc_sc * 5.0 + tight_pct * 3.0 + completion * 2.0) / 10.0)
        .round()
        .clamp(0.0, 100.0) as u32;

    let mut tips = Vec::new();
    if hits.is_empty() {
        tips.push("No drops recorded — press PLAY on Deck B right as Bar 8 beat 4 turns into Bar 1.".into());
    } else {
        let avg_signed = hits.iter().sum::<f64>() / hits.len() as f64;
        if mean_abs > 40.0 {
            let bias = if avg_signed < -15.0 {
                "You tended to hit PLAY slightly early — wait for the snare on beat 4 before dropping."
            } else if avg_signed > 15.0 {
                "You tended to hit PLAY slightly late — anticipate Bar 1 by tapping along to Bar 8 (4-3-2-1-DROP)."
            } else {
                "Count aloud through Bar 7 and Bar 8 ('4-3-2-1-DROP') to lock in consistency."
            };
            tips.push(bias.into());
        }
    }

    let rep_summary: String = rep_errors_ms
        .iter()
        .enumerate()
        .map(|(i, e)| match e {
            Some(ms) => format!("R{}: {ms:+.0}ms", i + 1),
            None => format!("R{}: skipped", i + 1),
        })
        .collect::<Vec<_>>()
        .join(" · ");

    CoachReport {
        overall,
        grade: grade_for(overall),
        metrics: vec![
            MetricScore {
                id: "phrase_acc",
                label: "Drop precision",
                score: acc_sc.round() as u32,
                detail: if hits.is_empty() {
                    "no drops".into()
                } else {
                    format!("{mean_abs:.0} ms avg error")
                },
                weight: 5.0,
            },
            MetricScore {
                id: "phrase_tight",
                label: "Tight drops (≤35 ms)",
                score: tight_pct.round() as u32,
                detail: format!("{tight} / {total} tight"),
                weight: 3.0,
            },
            MetricScore {
                id: "phrase_reps",
                label: "Per-rep timing",
                score: completion.round() as u32,
                detail: rep_summary,
                weight: 2.0,
            },
        ],
        timeline: Vec::new(),
        tips,
        new_best: false,
        best_span_t: None,
        transition_count: 0,
    }
}

#[derive(Clone, Copy, Debug)]
pub struct BassSwapRep {
    pub timing_err_ms: f64,
    pub clash_s: f64,
    pub hole_s: f64,
}

pub fn score_bass_swap_drill(reps: &[Option<BassSwapRep>]) -> CoachReport {
    let total = reps.len().max(1);
    let done: Vec<BassSwapRep> = reps.iter().filter_map(|&r| r).collect();
    let completion = 100.0 * (done.len() as f64) / (total as f64);
    let avg_err_ms = if done.is_empty() {
        400.0
    } else {
        done.iter().map(|r| r.timing_err_ms.abs()).sum::<f64>() / done.len() as f64
    };
    let avg_clash = if done.is_empty() {
        3.0
    } else {
        done.iter().map(|r| r.clash_s).sum::<f64>() / done.len() as f64
    };
    let avg_hole = if done.is_empty() {
        3.0
    } else {
        done.iter().map(|r| r.hole_s).sum::<f64>() / done.len() as f64
    };

    let timing_sc = if done.is_empty() {
        0.0
    } else {
        lin(avg_err_ms, 80.0, 600.0)
    };
    let clean_sc = if done.is_empty() {
        0.0
    } else {
        lin(avg_clash + avg_hole, 0.25, 2.2)
    };
    let overall = ((timing_sc * 4.0 + clean_sc * 4.0 + completion * 2.0) / 10.0)
        .round()
        .clamp(0.0, 100.0) as u32;

    let mut tips = Vec::new();
    if done.is_empty() {
        tips.push("No swaps completed — turn Deck A's LOW knob down while bringing Deck B's LOW knob up right on Bar 1.".into());
    } else {
        if avg_clash > 0.45 {
            tips.push(format!(
                "Average bass overlap was {avg_clash:.2} s — cut Deck A's bass slightly earlier or twist both LOW knobs simultaneously."
            ));
        }
        if avg_hole > 0.45 {
            tips.push(format!(
                "Average bass-free gap was {avg_hole:.2} s — bring Deck B's bass up right as A goes down so the kick energy never drops."
            ));
        }
        if avg_err_ms > 220.0 {
            tips.push(format!(
                "Swaps averaged {avg_err_ms:.0} ms from Bar 1 — put both hands on the LOW knobs during Bar 8 beat 3 and twist right on beat 1!"
            ));
        }
    }

    CoachReport {
        overall,
        grade: grade_for(overall),
        metrics: vec![
            MetricScore {
                id: "swap_timing",
                label: "Bar-1 timing",
                score: timing_sc.round() as u32,
                detail: if done.is_empty() {
                    "no swaps".into()
                } else {
                    format!("{avg_err_ms:.0} ms from Bar 1")
                },
                weight: 4.0,
            },
            MetricScore {
                id: "swap_clean",
                label: "Swap cleanliness",
                score: clean_sc.round() as u32,
                detail: if done.is_empty() {
                    "—".into()
                } else {
                    format!("{avg_clash:.2} s clash · {avg_hole:.2} s gap")
                },
                weight: 4.0,
            },
            MetricScore {
                id: "swap_done",
                label: "Reps completed",
                score: completion.round() as u32,
                detail: format!("{} / {total} reps", done.len()),
                weight: 2.0,
            },
        ],
        timeline: Vec::new(),
        tips,
        new_best: false,
        best_span_t: None,
        transition_count: 0,
    }
}

#[derive(Clone, Copy, Debug)]
pub struct EarRep {
    pub correct: bool,
    pub reaction_s: f64,
}

pub fn score_ear_drill(reps: &[Option<EarRep>]) -> CoachReport {
    let total = reps.len().max(1);
    let answered: Vec<EarRep> = reps.iter().filter_map(|&r| r).collect();
    let correct = answered.iter().filter(|r| r.correct).count();
    let acc_sc = 100.0 * (correct as f64) / (total as f64);
    let avg_s = if answered.is_empty() {
        12.0
    } else {
        answered.iter().map(|r| r.reaction_s).sum::<f64>() / answered.len() as f64
    };
    let speed_sc = if answered.is_empty() {
        0.0
    } else {
        lin(avg_s, 3.0, 12.0)
    };
    let overall = ((acc_sc * 7.5 + speed_sc * 2.5) / 10.0)
        .round()
        .clamp(0.0, 100.0) as u32;

    let mut tips = Vec::new();
    if correct < total {
        tips.push(format!(
            "Got {correct} of {total} right. Tip: listen to Deck B's hi-hat or snare — if it starts arriving BEFORE Deck A's beat ('flamming' early), Deck B is faster; if it drags behind, Deck B is slower!"
        ));
    } else if avg_s > 6.0 {
        tips.push(format!(
            "100% accurate! Work on calling the drift even faster (currently {avg_s:.1} s avg — aim for under 4 s)."
        ));
    }

    CoachReport {
        overall,
        grade: grade_for(overall),
        metrics: vec![
            MetricScore {
                id: "ear_acc",
                label: "Direction accuracy",
                score: acc_sc.round() as u32,
                detail: format!("{correct} / {total} correct"),
                weight: 7.5,
            },
            MetricScore {
                id: "ear_speed",
                label: "Recognition speed",
                score: speed_sc.round() as u32,
                detail: if answered.is_empty() {
                    "no answers".into()
                } else {
                    format!("{avg_s:.1} s avg")
                },
                weight: 2.5,
            },
        ],
        timeline: Vec::new(),
        tips,
        new_best: false,
        best_span_t: None,
        transition_count: 0,
    }
}

// ---------------------------------------------------------------------------
// Persistent scores, history & banned tracks in settings.json
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct HistoryEntry {
    id: String,
    title: String,
    score: u32,
    ts: u64,
}

pub fn best_scores() -> HashMap<String, u32> {
    let v = settings::load();
    let mut out = HashMap::new();
    if let Some(map) = v[SCORES_KEY].as_object() {
        for (k, val) in map {
            if let Some(n) = val.as_u64() {
                out.insert(k.clone(), n as u32);
            }
        }
    }
    out
}

fn save_best_score(id: &str, score: u32) -> bool {
    let mut map = best_scores();
    let prev = map.get(id).copied();
    let is_best = prev.is_none_or(|p| score > p);
    if is_best {
        map.insert(id.to_string(), score);
        let obj: serde_json::Map<String, Value> =
            map.into_iter().map(|(k, v)| (k, json!(v))).collect();
        settings::set(SCORES_KEY, Value::Object(obj));
    }
    is_best
}

fn load_history() -> Vec<HistoryEntry> {
    let v = settings::load();
    let Some(arr) = v[HISTORY_KEY].as_array() else {
        return Vec::new();
    };
    arr.iter()
        .filter_map(|item| {
            Some(HistoryEntry {
                id: item.get("id")?.as_str()?.to_string(),
                title: item.get("title")?.as_str()?.to_string(),
                score: item.get("score")?.as_u64()? as u32,
                ts: item.get("ts").and_then(|x| x.as_u64()).unwrap_or(0),
            })
        })
        .collect()
}

fn record_attempt(id: &str, title: &str, score: u32) {
    let mut hist = load_history();
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    hist.push(HistoryEntry {
        id: id.to_string(),
        title: title.to_string(),
        score,
        ts,
    });
    if hist.len() > MAX_HISTORY {
        let drop = hist.len() - MAX_HISTORY;
        hist.drain(..drop);
    }
    let arr: Vec<Value> = hist
        .into_iter()
        .map(|e| json!({ "id": e.id, "title": e.title, "score": e.score, "ts": e.ts }))
        .collect();
    settings::set(HISTORY_KEY, Value::Array(arr));
}

fn banned_tracks() -> HashSet<String> {
    let v = settings::load();
    let Some(arr) = v[BANNED_KEY].as_array() else {
        return HashSet::new();
    };
    arr.iter()
        .filter_map(|x| x.as_str().map(String::from))
        .collect()
}

fn add_banned_track(path: &str) {
    if path.is_empty() {
        return;
    }
    let mut set = banned_tracks();
    set.insert(path.to_string());
    let mut list: Vec<String> = set.into_iter().collect();
    list.sort();
    settings::set(
        BANNED_KEY,
        Value::Array(list.into_iter().map(Value::String).collect()),
    );
}

fn clear_banned_tracks() {
    settings::set(BANNED_KEY, Value::Array(Vec::new()));
}

const ONBOARDED_KEY: &str = "coach_onboarded";

fn is_onboarded() -> bool {
    settings::flag(ONBOARDED_KEY, false)
}

fn mark_onboarded() {
    settings::set(ONBOARDED_KEY, Value::Bool(true));
}

// ---------------------------------------------------------------------------
// Beginner-friendly Module Briefings (for every lesson & skill drill)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct ModuleBriefing {
    pub level: &'static str,
    pub tagline: &'static str,
    pub what: &'static str,
    pub without_it: &'static str,
    pub with_it: &'static str,
    pub steps: &'static [&'static str],
    pub controls: &'static [&'static str],
    pub scoring: &'static str,
    pub pro_tip: &'static str,
}

pub fn lesson_briefing(id: &str) -> ModuleBriefing {
    match id {
        "beatmatching" => ModuleBriefing {
            level: "Foundations · No SYNC",
            tagline: "Match two tracks' speed and beat timing by ear.",
            what: "Beatmatching means adjusting Deck B's tempo so its kicks land at the exact same speed and moment as Deck A, like two runners keeping pace side by side.",
            without_it: "Both songs drift out of step into double kicks and echoing drums.",
            with_it: "Both songs lock into one steady groove so the transition feels invisible.",
            steps: &[
                "Play Song A on the speakers and cue Song B in your headphones.",
                "Adjust Deck B's pitch until both tracks run at the same speed.",
                "Nudge the jog wheel edge or PITCH −/+ until the kicks line up.",
                "Bring Deck B's fader up, then fade Deck A out.",
            ],
            controls: &[
                "PITCH knob / Tempo fader",
                "Jog wheel edge (nudge)",
                "PITCH − / + (bend)",
                "Headphone CUE B & faders",
            ],
            scoring: "Scored on tempo match, beat alignment (ms), phrasing, and zero SYNC. 75+ passes.",
            pro_tip: "Don't guess blind: tap PITCH + briefly. If the kicks get messier, slow Deck B down instead.",
        },
        "phrasing" => ModuleBriefing {
            level: "Foundations",
            tagline: "Start the next song on Bar 1 so musical sections line up.",
            what: "Dance music is built in 8-bar blocks called phrases (32 beats). Every 8 bars something changes: drums enter, vocals start, or a drop lands.",
            without_it: "Vocals collide mid-sentence or energy drops halfway through a bar.",
            with_it: "Song B enters the exact moment Song A's chorus wraps up.",
            steps: &[
                "Play Song A and follow the 8-bar phrase counter (Bars 1 to 8).",
                "Cue Song B on Beat 1 in your headphones with SYNC on and BASS cut.",
                "Count Bar 8 down (4, 3, 2, 1) and press PLAY on Deck B right on Bar 1.",
                "Blend Song B in over the phrase, then fade Song A out.",
            ],
            controls: &[
                "8-bar phrase tracker",
                "PLAY / PAUSE B & SYNC B",
                "Volume faders A & B",
            ],
            scoring: "Scored on how close to Bar 1 Beat 1 you dropped Deck B, plus beat lock and fader balance.",
            pro_tip: "Count '1-2-3-4' eight times in your head. When Bar 8 counts down 4-3-2-1, hit PLAY right on 1.",
        },
        "bass-swap" => ModuleBriefing {
            level: "Foundations",
            tagline: "Trade basslines on Bar 1 so two low ends never fight.",
            what: "Bring Song B in with its LOW (Bass) knob turned all the way down, then trade on Bar 1: cut Song A's Bass the same beat you bring Song B's Bass up to 12 o'clock.",
            without_it: "Two full basslines stack into muddy boom that swallows the kick.",
            with_it: "Clean club punch with no volume dip and no low-end mud.",
            steps: &[
                "Turn Deck B's BASS knob all the way left before raising its volume.",
                "Start Deck B in time and raise VOLUME B (only Song A's bass plays).",
                "On Bar 1 of the next phrase, turn BASS A down and BASS B up together.",
                "Fade Deck A's volume fader smoothly down.",
            ],
            controls: &[
                "BASS A & BASS B knobs",
                "VOLUME A & VOLUME B faders",
                "8-bar phrase tracker",
            ],
            scoring: "Scored on zero bass clash, no empty bass hole, and Bar 1 swap timing.",
            pro_tip: "Think of two basslines like two people talking loudly: mute one the exact beat you unmute the other.",
        },
        "filter" => ModuleBriefing {
            level: "Foundations",
            tagline: "Sweep Song A out smoothly with the Filter knob.",
            what: "The Filter knob sits centered at 12 o'clock (off). Turning left cuts the highs for a warm fade; turning right cuts the lows for an airy wash.",
            without_it: "Pulling a channel fader straight down can feel abrupt.",
            with_it: "Song A glides into the background while Song B steps forward.",
            steps: &[
                "Bring Deck B in cleanly (synced, bass cut) while Deck A plays.",
                "Slowly sweep Deck A's Filter right or left over 4 to 8 beats.",
                "Bring Deck B's Bass up to 12 o'clock as Deck A washes away.",
                "Pull Deck A's volume fader down once it has cleared.",
            ],
            controls: &[
                "Deck A Filter knob",
                "Hercules: Hold CUE A + TREBLE A",
                "BASS B & volume faders",
            ],
            scoring: "Scored on a smooth Filter sweep on Deck A, clean bass handoff, and beat alignment.",
            pro_tip: "Go slow: a gradual sweep over 4 to 8 beats sounds natural, while a sudden twist sounds jarring.",
        },
        "looping" => ModuleBriefing {
            level: "Creative tools",
            tagline: "Repeat 4 clean beats on Song A so you never run out of track.",
            what: "Looping locks a 4- or 8-beat section of Song A to repeat in time, giving you as much runway as you need to bring Song B in calmly.",
            without_it: "Song A hits a vocal breakdown or ends before your transition finishes.",
            with_it: "You control how long Song A stays alive while layering Song B over it.",
            steps: &[
                "Play Song A and turn on a 4-beat loop over a clean drum section.",
                "Cue Song B in headphones, match tempo, and cut Deck B's bass.",
                "Bring Song B's fader up over Song A's steady loop.",
                "Swap the bass on Bar 1 and fade Song A's loop out.",
            ],
            controls: &[
                "LOOP 4 button (screen)",
                "Hercules LOOP mode: Pad 1 IN / Pad 2 OUT / Pad 4 EXIT",
                "BASS A & B knobs",
            ],
            scoring: "Scored on keeping a loop active during the blend, beat lock, and clean bass swap.",
            pro_tip: "Loop a clean drum bar without lyrics. A vocal phrase repeating over and over gives the trick away.",
        },
        "echo-out" => ModuleBriefing {
            level: "Creative tools",
            tagline: "Let Song A echo away while Song B drops cleanly on Bar 1.",
            what: "An Echo-out turns on a beat-synced Echo on Deck A right before you pull its fader down, so the last beat trails out smoothly over Song B.",
            without_it: "Cutting a track suddenly leaves a sharp gap.",
            with_it: "Clean, radio-style transitions that work even on tricky tracks.",
            steps: &[
                "Open the FX bar and ready Echo on Deck A.",
                "Cue Deck B on Beat 1 with full Bass ready.",
                "Switch Deck A's Echo ON 1 to 2 beats before Bar 1 so it catches audio.",
                "On Bar 1, pull Deck A's fader down and press PLAY on Deck B.",
            ],
            controls: &[
                "FX bar · Deck A Echo ON",
                "Hercules FX mode: Pad 1",
                "VOLUME A & PLAY B",
            ],
            scoring: "Scored on engaging Echo right before cutting Deck A and clean Bar 1 timing on Deck B.",
            pro_tip: "Turn Echo ON a beat before you pull the fader down. If you cut first, there is nothing left to echo.",
        },
        "hot-cues" => ModuleBriefing {
            level: "Creative tools",
            tagline: "Drop instant bookmarks to jump straight to the best part of a track.",
            what: "Hot Cues are pad bookmarks inside a song (intro, vocal, drop). Tap a pad and the deck jumps straight to that beat with zero delay.",
            without_it: "Waiting 45 seconds through a quiet intro before energy arrives.",
            with_it: "Instant on-beat drops and quick edits during live sets.",
            steps: &[
                "Play Song A while previewing Song B in your headphones.",
                "Find a punchy beat in Song B and tap Hot Cue Pad 1 to save it.",
                "Count Bar 8 down (4, 3, 2, 1) and tap Hot Cue Pad 1 right on Bar 1.",
                "Swap the bass and fade Song A out.",
            ],
            controls: &[
                "Hot Cue Pad 1 (Deck B)",
                "Hercules CUE mode: Pad 1 (Hold CUE + Pad clears)",
                "Volume & Bass knobs",
            ],
            scoring: "Scored on setting and triggering Hot Cue 1 on Deck B, Bar 1 timing, and clean transition.",
            pro_tip: "Set Hot Cue 1 right on Beat 1 of a strong bar so tapping it lands directly in the groove.",
        },
        "key-mixing" => ModuleBriefing {
            level: "Creative tools",
            tagline: "Pair tracks whose musical keys blend smoothly on the Camelot Wheel.",
            what: "Every song's musical key is shown as a Camelot code (like 8A). Matching codes — or moving ±1 step around the wheel (7A, 8A, 9A, 8B) — keeps melodies in tune together.",
            without_it: "Melodies and chords clash out of tune even when the beats match.",
            with_it: "Long, smooth blends where two tracks sound written for each other.",
            steps: &[
                "Check Song A's Camelot key in Deck A's header (for example, 8A).",
                "Load a compatible key onto Deck B (same code, ±1 number, or A↔B).",
                "Overlap both tracks long enough to hear the melodies blend.",
                "Swap the bass on Bar 1 and fade Song A out.",
            ],
            controls: &[
                "Camelot Key badge (Deck header)",
                "Track browser",
                "EQ Bass swap & faders",
            ],
            scoring: "Scored on Camelot key compatibility, harmonic overlap, and zero bass clash.",
            pro_tip: "Use the ±1 clock rule: from 8A you can mix cleanly into 7A, 8A, 9A, or 8B.",
        },
        "scratch" => ModuleBriefing {
            level: "Creative tools",
            tagline: "Practice the baby scratch on beat with your jog wheel.",
            what: "A baby scratch keeps the fader open while pushing the jog wheel forward and back over the first beat of a sound ('chika-chika') in time with Deck A.",
            without_it: "Every drop enters the exact same static way.",
            with_it: "Tactile rhythm and live energy straight from the platter.",
            steps: &[
                "Turn VINYL mode ON so touching the top of the jog wheel grabs the audio.",
                "Play Deck A and raise Deck B's fader while Deck B stays paused on a sound.",
                "Touch the top of Jog Wheel B and move forward/back in rhythm with the beat.",
                "Land 8 on-beat strokes, then release on Bar 1 to drop Deck B.",
            ],
            controls: &[
                "VINYL button (center)",
                "Jog Wheel B top platter",
                "VOLUME B fader",
            ],
            scoring: "Scored on how closely each forward/back scratch stroke lands on Deck A's beat grid.",
            pro_tip: "Keep your wrist loose and fingertips light on the platter. Small crisp strokes sound cleanest.",
        },
        "mini-set" => ModuleBriefing {
            level: "Sets & stems · No SYNC",
            tagline: "Chain two full beatmatched transitions back to back at DnB tempo.",
            what: "Mix Track A into Track B by ear, immediately load Track C onto Deck A, and mix B into C without breaking momentum.",
            without_it: "Pausing or panicking right after a transition because nothing is queued next.",
            with_it: "Real set flow: always thinking one track ahead at high energy (~174 BPM).",
            steps: &[
                "Mix Track A into Track B by ear (no SYNC) with a clean bass swap.",
                "Once Track B owns the speakers, load Track C onto Deck A right away.",
                "Preview Track C in headphones, match speed by ear, and cut its bass.",
                "Mix Track B into Track C smoothly to finish the 3-track set.",
            ],
            controls: &[
                "Full 2-Deck mixer",
                "PITCH & jog wheels (no SYNC)",
                "LOAD A / B & BASS knobs",
            ],
            scoring: "Both transitions are scored on tempo lock, beat accuracy, phrasing, bass control, and zero SYNC.",
            pro_tip: "The second Track A's fader reaches zero, load Track C immediately. Never wait until Track B is nearly over.",
        },
        "stem-mixing" => ModuleBriefing {
            level: "Sets & stems",
            tagline: "Keep only Song A's vocal and drop Song B's beat underneath it.",
            what: "AI Stems split a track into live layers: Vocal, Bass, Kick, Instruments, and Hi-Hat. Strip Song A's drums and bass away so just the voice rides over Song B.",
            without_it: "Standard EQ can't separate vocals from drums without leaving bleed behind.",
            with_it: "Live remixes where Song A's singer floats cleanly over Song B's beat.",
            steps: &[
                "Switch the mixer's center mode pill from EQ to STEMS.",
                "Play Song A and turn down its Kick and Bass stems so the Vocal stands out.",
                "Bring Song B's full beat and bass in underneath Song A's vocal.",
                "Fade Song A's vocal out cleanly at the end of the phrase.",
            ],
            controls: &[
                "Mixer EQ → STEMS pill",
                "Vocal / Kick / Bass stem knobs",
                "Hercules: Hold CUE + MID / BASS",
            ],
            scoring: "Scored on clean vocal isolation on Deck A, beat alignment with Deck B, and zero bass clash.",
            pro_tip: "Bring Song B's beat in at full punch while cutting Song A's Kick and Bass so the vocal sits clearly on top.",
        },
        "genre-switch" => ModuleBriefing {
            level: "Sets & stems",
            tagline: "Jump cleanly from Hip-Hop (~90 BPM) to House (~125 BPM).",
            what: "Stretching a 90 BPM track up to 125 BPM ruins the vocals. Instead, use an Echo-out on the slow track to reset the tempo cleanly for the faster track.",
            without_it: "Chipmunk vocals or a jarring tempo trainwreck across a 30+ BPM gap.",
            with_it: "Clean genre pivots so you can move freely between Hip-Hop, House, and more.",
            steps: &[
                "Play the slower Hip-Hop track on Deck A and open the FX bar.",
                "Cue the faster House track on Deck B on Beat 1 (leave SYNC off).",
                "Switch Deck A's Echo ON 1 to 2 beats before the phrase ends.",
                "On Bar 1, cut Deck A's volume into the echo and press PLAY on Deck B.",
            ],
            controls: &[
                "FX bar · Deck A Echo ON",
                "VOLUME A fader",
                "PLAY / PAUSE B",
            ],
            scoring: "Scored on engaging Echo before the cut, clean tempo pivot without clashing overlap, and drop timing.",
            pro_tip: "Don't try to overlap two different tempos. Let the Echo tail bridge the gap for a second instead.",
        },
        "double-drop" => ModuleBriefing {
            level: "Sets & stems",
            tagline: "Line up two builds so both drops hit on the exact same Bar 1.",
            what: "A Double Drop layers two high-energy tracks so both climaxes land together, pairing the lead of one track with the bassline of the other.",
            without_it: "One-at-a-time drops can feel predictable at peak energy.",
            with_it: "Big mainstage impact while keeping the low end surgical and clean.",
            steps: &[
                "Play Song A into its build with SYNC on and Deck B's BASS cut.",
                "Launch Deck B on Bar 1 of the build so both tracks rise together.",
                "Ride both tracks at full volume as tension builds toward the drop.",
                "Land the Double Drop on Bar 1 while keeping only one bassline active.",
            ],
            controls: &[
                "8-bar phrase tracker",
                "SYNC B & PLAY B",
                "BASS A & BASS B knobs",
            ],
            scoring: "Scored on dual full-volume overlap across the drop, tight beat lock, and single-bass discipline.",
            pro_tip: "Keep Deck B's bass cut during the build, then pick one track's bass for the drop so the punch hits twice as hard.",
        },
        "live-mashup" => ModuleBriefing {
            level: "Sets & stems",
            tagline: "Hold Song A's isolated vocal over Song B's beat for 16 full bars.",
            what: "Use live AI Stems to turn two separate songs into a sustained 16-bar live mashup, keeping both decks locked across two full 8-bar phrases.",
            without_it: "Playing every track straight as released.",
            with_it: "A custom live remix created on the fly in real time.",
            steps: &[
                "Switch the mixer to STEMS mode (or use Hercules Hold CUE + MID/BASS).",
                "Isolate Song A's vocal stem by cutting its Kick and Bass.",
                "Bring Song B's beat and bass in underneath in time.",
                "Hold both locked together for 16 bars (two 8-bar phrases), then fade A out.",
            ],
            controls: &[
                "Mixer EQ → STEMS pill",
                "Stem knobs / STEMS pads",
                "Hercules: Hold CUE + MID / BASS",
            ],
            scoring: "Scored on clean vocal stem isolation, sustained 16-bar overlap, and zero bass clash.",
            pro_tip: "Watch the 8-bar counter cycle twice (2 × 8 = 16 bars) before fading Song A out.",
        },
        "rescue-loop" => ModuleBriefing {
            level: "Sets & stems",
            tagline: "Catch a backward loop before Song A runs out of track.",
            what: "Sometimes a song ends sooner than you expected. Backward Loop (↺) instantly grabs the 4 beats that just played behind the playhead, holding the groove alive while you finish loading and mixing Song B.",
            without_it: "The track runs out into dead silence while you scramble to load the next song.",
            with_it: "Calm, invisible recovery under pressure — the crowd never notices you ran short on time.",
            steps: &[
                "Play Song A and optionally click 'Jump to last 20 s' to simulate running out of time.",
                "Press ↺ (Backward Loop) on Deck A (or Hold CUE + Pad 1 in LOOP mode on Hercules) to loop the last 4 beats.",
                "With Deck A safely looping, drop Deck B on Bar 1 with its bass cut.",
                "Swap the bass cleanly on the next Bar 1 and fade Deck A's loop out.",
            ],
            controls: &[
                "↺ Backward Loop button (Deck A)",
                "Hercules LOOP mode: Hold CUE + Pad 1",
                "VOLUME B & BASS A / B",
            ],
            scoring: "Scored on engaging a beat-aligned loop on Deck A while mixing Deck B in, plus clean bass handoff.",
            pro_tip: "Hit ↺ right after a clean 4-beat drum bar passes — it grabs what you just heard, so you already know it sounds good.",
        },
        "quick-cut" => ModuleBriefing {
            level: "Creative tools",
            tagline: "Snap straight from Song A to Song B on Bar 1 with the crossfader.",
            what: "Not every track wants an 8-bar blend. Hip-hop, pop, and tracks with immediate vocals often sound sharpest when you cut Deck A out and slam Deck B in on the exact same Bar 1.",
            without_it: "Two rappers or lead vocals collide awkwardly when blended over each other.",
            with_it: "Punchy, radio-clean transitions that keep momentum high with zero clutter.",
            steps: &[
                "Slide the crossfader all the way left to Deck A, then push VOLUME B all the way up.",
                "Keep Deck B paused on Beat 1 with full Bass (nobody hears it while the crossfader is left).",
                "Count down Bar 8 (4, 3, 2, 1).",
                "Right on Bar 1, press PLAY on Deck B and flick the crossfader all the way right in one move.",
            ],
            controls: &[
                "Crossfader (left → right)",
                "VOLUME B fader (staged up)",
                "PLAY / PAUSE B",
            ],
            scoring: "Scored on cut crispness (no silence gap or muddy overlap), Bar 1 timing, and matched drop loudness.",
            pro_tip: "Keep one hand on PLAY B and the other on the crossfader so both happen on the exact same beat.",
        },
        "loop-buildup" => ModuleBriefing {
            level: "Creative tools",
            tagline: "Tighten a 4-beat loop down to 2, 1, and 1/2 beats into Deck B's drop.",
            what: "A loop-halve buildup repeats a bar faster and faster (4 → 2 → 1 → 1/2 beats) over the final 4 bars of a phrase, creating rising anticipation right before Song B hits.",
            without_it: "Flat transitions where one track simply fades into the next without a lift.",
            with_it: "Club-style energy builds you can create on any track, even one without a big built-in riser.",
            steps: &[
                "Play Song A and engage a 4-beat loop right on a beat.",
                "Tap Loop Halve (‹ or Hercules Pad 3 in LOOP mode) on Beat 1 of the next bars: 4 → 2 → 1 → 1/2 beat.",
                "Optional: sweep Deck A's Filter up as the loop tightens to build even more lift.",
                "Right on Bar 1, drop Deck B at full punch and pull Deck A out.",
            ],
            controls: &[
                "LOOP 4 & ‹ Halve buttons (Deck A)",
                "Hercules LOOP mode: Pad 3 (Halve)",
                "VOLUME A & B + BASS swap",
            ],
            scoring: "Scored on halving the loop at least twice down to 1 beat or tighter, Bar 1 drop timing, and clean transition.",
            pro_tip: "Don't wait too long on the 1/2-beat stutter — 2 to 4 beats of fast roll before releasing into Deck B hits hardest.",
        },
        "tempo-ride" => ModuleBriefing {
            level: "Sets & stems",
            tagline: "Bridge a BPM gap smoothly by gliding both synced tracks up together.",
            what: "Instead of cutting across a tempo jump, lock SYNC on Deck B (with Key Lock on) and slowly glide Deck A's tempo slider up over 8 to 16 bars so the floor speeds up without noticing.",
            without_it: "Stuck playing one single BPM all night or making abrupt tempo cuts.",
            with_it: "Effortless journeys from 95–100 BPM Hip-Hop right up into 122–126 BPM House.",
            steps: &[
                "Play Deck A and bring Deck B in locked with SYNC and Deck B's Bass cut.",
                "Slowly push Deck A's tempo slider faster over 8+ beats (at least +6% BPM).",
                "Swap the Bass on Bar 1 once the energy climbs.",
                "Fade Deck A out smoothly, leaving Deck B driving at the new tempo.",
            ],
            controls: &[
                "Deck A tempo slider / PITCH knob",
                "SYNC B & Key Lock",
                "BASS A & BASS B knobs",
            ],
            scoring: "Scored on a smooth, gradual BPM glide of at least 6% while staying beat-locked with zero bass clash.",
            pro_tip: "Move the pitch slider smoothly over 8 to 16 bars during an instrumental section — sudden jerks are immediately audible.",
        },
        _ => ModuleBriefing {
            level: "DJ Coach",
            tagline: "Practice this technique step by step with live scoring.",
            what: "Follow each guided step on the mixer to build muscle memory with real-time feedback and audio replay.",
            without_it: "Practicing without feedback hides small timing and bass errors.",
            with_it: "Clear cues and replay let you hear your improvement on every attempt.",
            steps: &[
                "Check your mixer knobs in the quick setup check.",
                "Follow each step in the docked coach bar.",
                "Review your score, timeline, and audio replay at the end.",
            ],
            controls: &["Decks A & B", "Mixer faders & EQ knobs"],
            scoring: "Scored 0–100 on timing, beat alignment, and mixer control. 75+ passes.",
            pro_tip: "Take your time. Calm, deliberate moves always sound cleaner than rushed ones.",
        },
    }
}

pub fn drill_briefing(id: &str) -> ModuleBriefing {
    match id {
        "drill-beatmatch-speed" => ModuleBriefing {
            level: "Skill drill · 5 rounds · No SYNC",
            tagline: "Rapid-fire beatmatching reps to build fast ear-matching reflexes.",
            what: "Drops you straight into 5 back-to-back mismatched tempo rounds. Each round scrambles Deck B's speed and beat phase so you can practice locking fast.",
            without_it: "Only practicing beatmatching once per 3-minute song slows down progress.",
            with_it: "Five focused reps in under 3 minutes builds instinctive ear speed.",
            steps: &[
                "Each round starts Deck A and B with a random tempo and phase offset.",
                "Adjust Deck B's pitch to match speed, then nudge the jog wheel to align beats.",
                "Hold both beats locked for 1.8 seconds to clear the round.",
                "Toggle Blind mode anytime to hide visual BPM hints.",
            ],
            controls: &[
                "Deck B PITCH knob / fader",
                "Jog Wheel B edge & PITCH −/+",
                "SYNC off-limits",
            ],
            scoring: "Scored on lock speed across all 5 rounds (under 15 s is fast) with zero SYNC.",
            pro_tip: "Match the speed first so the beats stop drifting, then use one small jog nudge to align the kicks.",
        },
        "drill-phrase-drop" => ModuleBriefing {
            level: "Skill drill · 5 reps",
            tagline: "Train Bar 1 drop timing down to the millisecond.",
            what: "Each rep jumps Deck A to Bar 6 Beat 1 — three bars before the next phrase — with Deck B cued on Beat 1. Hit PLAY on Deck B the instant Bar 1 lands.",
            without_it: "Dropping half a beat late forces immediate jog-wheel scrambling.",
            with_it: "Consistent Bar 1 drops that land locked right out of the gate.",
            steps: &[
                "Listen as Deck A counts Bar 6 → Bar 7 → Bar 8.",
                "Follow the 4, 3, 2, 1 countdown on Bar 8.",
                "Press PLAY on Deck B right as Bar 1 hits.",
                "Check your exact millisecond error after each of the 5 reps.",
            ],
            controls: &["PLAY / PAUSE B", "8-bar phrase tracker"],
            scoring: "Measured in milliseconds from Bar 1 Beat 1 — under ±35 ms is tight.",
            pro_tip: "Tap your foot on beats 1-2-3-4 of Bar 8. Hitting PLAY with your body's rhythm beats staring at pixels.",
        },
        "drill-bass-swap" => ModuleBriefing {
            level: "Skill drill · 5 reps",
            tagline: "Build muscle memory for clean two-handed Bar 1 bass swaps.",
            what: "Both decks play synced with Deck B's bass cut, jumping straight to Bar 6. On Bar 1, twist BASS A down and BASS B up together in one smooth motion.",
            without_it: "Cutting too early leaves a hollow gap; cutting too late causes low-end mud.",
            with_it: "Clean two-handed swaps with zero clash and zero energy dip.",
            steps: &[
                "Put one hand on BASS A (12 o'clock) and one on BASS B (all the way left).",
                "Count Bar 6 → Bar 7 → Bar 8 (4, 3, 2, 1).",
                "On Bar 1, twist BASS A left while bringing BASS B to 12 o'clock together.",
                "Each of the 5 reps resets automatically with instant feedback.",
            ],
            controls: &["BASS A knob (left hand)", "BASS B knob (right hand)"],
            scoring: "Scored on Bar 1 timing, zero bass-clash overlap, and zero empty bass gap.",
            pro_tip: "Rest both hands on the bass knobs during Bar 7 so you move smoothly on '1'.",
        },
        "drill-ear-direction" => ModuleBriefing {
            level: "Skill drill · 8 blind rounds",
            tagline: "Hear whether Deck B is faster or slower before touching a knob.",
            what: "Both tracks start locked on Beat 1 with no BPM meters. Listen as the kicks drift apart and call whether Deck B is running SLOWER or FASTER.",
            without_it: "Twisting pitch knobs back and forth guessing which way fixes the drift.",
            with_it: "Instant instinct: within a couple beats you know which way to adjust.",
            steps: &[
                "Listen as Deck A and Deck B start locked together on Beat 1.",
                "Notice whether Deck B's kick pulls ahead (faster) or trails behind (slower).",
                "Click SLOWER or FASTER as soon as you hear it.",
                "Rounds narrow from ±3.4% down to ±1.1% to sharpen your ears.",
            ],
            controls: &["Headphones / speakers", "SLOWER & FASTER buttons"],
            scoring: "Scored on accuracy across all 8 blind rounds plus decision speed.",
            pro_tip: "Focus on Deck B's hi-hat or snare. If B arrives just before A's kick, B is faster; if it trails after, B is slower.",
        },
        _ => lesson_briefing(id),
    }
}

fn strings(slice: &[&str]) -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from(
        slice.iter().map(|&s| SharedString::from(s)).collect::<Vec<_>>(),
    ))
}

// ---------------------------------------------------------------------------
// Track picking from openDJ's library (respecting missing files & bans)
// ---------------------------------------------------------------------------

fn track_path(t: &Track) -> Option<String> {
    match &t.source {
        Source::File(p) if p.is_file() => Some(p.to_string_lossy().into_owned()),
        _ => None,
    }
}

fn pool_for_folder(
    folder: &str,
    bpm_range: (f64, f64),
    need: usize,
    library: &[Arc<Track>],
    banned: &HashSet<String>,
) -> Vec<Arc<Track>> {
    let is_allowed = |t: &Track| -> Option<String> {
        let p = track_path(t)?;
        (!banned.contains(&p)).then_some(p)
    };
    let folder_needle = format!("openDJ Training/{folder}");
    let mut pool: Vec<Arc<Track>> = library
        .iter()
        .filter(|t| !folder.is_empty() && is_allowed(t).is_some_and(|p| p.contains(&folder_needle)))
        .cloned()
        .collect();

    if pool.len() < need {
        let (lo, hi) = bpm_range;
        let extras: Vec<Arc<Track>> = library
            .iter()
            .filter(|t| {
                is_allowed(t).is_some()
                    && t.bpm >= lo
                    && t.bpm <= hi
                    && !pool.iter().any(|p| p.id == t.id)
            })
            .cloned()
            .collect();
        pool.extend(extras);
    }

    if pool.len() < need {
        let extras: Vec<Arc<Track>> = library
            .iter()
            .filter(|t| {
                is_allowed(t).is_some() && t.bpm > 0.0 && !pool.iter().any(|p| p.id == t.id)
            })
            .cloned()
            .collect();
        pool.extend(extras);
    }
    pool
}

fn pick_lesson_tracks(
    lesson: &CoachLesson,
    library: &[Arc<Track>],
    attempt: usize,
    banned: &HashSet<String>,
) -> Vec<Arc<Track>> {
    if lesson.track_count == 0 {
        return Vec::new();
    }

    if let Some(folder_b) = lesson.genre_folder_b {
        let pool_a = pool_for_folder(lesson.genre_folder, (80.0, 100.0), 1, library, banned);
        let pool_b = pool_for_folder(folder_b, (118.0, 130.0), 1, library, banned);
        let mut pairs: Vec<(usize, usize)> = Vec::new();
        for (i, ta) in pool_a.iter().enumerate() {
            for (j, tb) in pool_b.iter().enumerate() {
                if ta.id != tb.id {
                    pairs.push((i, j));
                }
            }
        }
        if !pairs.is_empty() {
            let (ia, ib) = pairs[attempt % pairs.len()];
            return vec![pool_a[ia].clone(), pool_b[ib].clone()];
        }
    }

    let pool = pool_for_folder(
        lesson.genre_folder,
        lesson.bpm_range,
        lesson.track_count,
        library,
        banned,
    );
    if pool.is_empty() {
        return Vec::new();
    }

    let (dlo, dhi) = lesson.bpm_diff;
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    for i in 0..pool.len() {
        for j in (i + 1)..pool.len() {
            let diff = (pool[i].bpm - pool[j].bpm).abs();
            let key_ok = if lesson.id == "key-mixing" {
                camelot_compatible(&pool[i].key, &pool[j].key).unwrap_or(false)
            } else {
                true
            };
            if diff >= dlo && diff <= dhi && key_ok {
                pairs.push((i, j));
            }
        }
    }
    if pairs.is_empty() {
        for i in 0..pool.len() {
            for j in (i + 1)..pool.len() {
                pairs.push((i, j));
            }
        }
    }
    if pairs.is_empty() {
        return vec![pool[0].clone()];
    }

    let (ia, ib) = pairs[attempt % pairs.len()];
    let mut chosen = vec![pool[ia].clone(), pool[ib].clone()];
    if lesson.track_count > 2 {
        for (idx, t) in pool.iter().enumerate() {
            if chosen.len() >= lesson.track_count {
                break;
            }
            if idx != ia && idx != ib && (t.bpm - pool[ib].bpm).abs() <= dhi + 2.0 {
                chosen.push(t.clone());
            }
        }
    }
    chosen
}

fn pick_drill_tracks(
    kind: DrillKind,
    library: &[Arc<Track>],
    attempt: usize,
    banned: &HashSet<String>,
) -> Vec<Arc<Track>> {
    let (folder, range) = match kind {
        DrillKind::BassSwapReflex => ("techno", (124.0, 136.0)),
        _ => ("house", (118.0, 128.0)),
    };
    let pool = pool_for_folder(folder, range, 2, library, banned);
    if pool.len() < 2 {
        return pool;
    }
    let mut pairs = Vec::new();
    for i in 0..pool.len() {
        for j in (i + 1)..pool.len() {
            if (pool[i].bpm - pool[j].bpm).abs() <= 4.0 {
                pairs.push((i, j));
            }
        }
    }
    if pairs.is_empty() {
        pairs.push((0, 1));
    }
    let (ia, ib) = pairs[attempt % pairs.len()];
    vec![pool[ia].clone(), pool[ib].clone()]
}

fn format_body(template: &str, instinct: bool) -> String {
    let pairs: &[(&str, &str)] = if instinct {
        &[
            ("{tempo}", "TEMPO knob (0.1% per click; spin faster for bigger steps)"),
            ("{nudge}", "jog wheel EDGE (or PITCH - / + buttons)"),
            ("{bass}", "BASS knob"),
            ("{filter}", "Filter (hold CUE + turn TREBLE on the Instinct, or drag on-screen FILTER)"),
            ("{loop}", "press MODE for Loop mode: pad 1 IN, pad 2 OUT, pad 3 halve, pad 4 exit — or click the on-screen 4-beat loop"),
            ("{fx}", "click Echo ON on screen, or press MODE for FX mode + pad 1"),
            ("{hotcue}", "press MODE for Cue mode, then pad 1 (hold CUE + pad 1 to clear) — or click pad 1 on screen"),
            ("{scratch}", "Make sure VINYL is lit, then put your hand on top of Deck B's jog wheel and push/pull."),
            ("{stems}", "hold CUE + turn MID (Drums) & BASS (Bass) on the Instinct, or use the on-screen STEMS pads"),
            ("{keylock}", "Tip: hold CUE + SYNC on your Instinct to toggle KEYLOCK!"),
            ("{beatjump}", "Tip: hold CUE + PITCH -/+ on your Instinct to beatjump ±4 beats!"),
        ]
    } else {
        &[
            ("{tempo}", "tempo fader"),
            ("{nudge}", "jog wheel rim or nudge buttons"),
            ("{bass}", "LOW EQ knob"),
            ("{filter}", "FILTER knob"),
            ("{loop}", "click the 4-beat loop button or use your controller's loop pads"),
            ("{fx}", "click Echo ON in the FX bar or press your controller's FX button"),
            ("{hotcue}", "press Hot Cue pad 1 on screen or on your controller"),
            ("{scratch}", "Turn on vinyl mode, then touch the top of Deck B's jog wheel and push/pull."),
            ("{stems}", "use the STEMS pad panel or stem volume knobs to mute Drums & Bass"),
            ("{keylock}", "Turn on KEYLOCK if you shift tempo by more than 3%."),
            ("{beatjump}", "You can also use Beatjump ±4 beats to nudge phrase alignment."),
        ]
    };
    let mut out = template.to_string();
    for &(token, repl) in pairs {
        out = out.replace(token, repl);
    }
    out
}

// ---------------------------------------------------------------------------
// Audio Transition Replay (uses openDJ's Recorder + PreviewDeck1)
// ---------------------------------------------------------------------------

struct CoachRecording {
    saved_settings: RecordSettings,
    started_at: Instant,
    file: PathBuf,
}

#[derive(Clone)]
struct ReplayClip {
    file: PathBuf,
    from_secs: f64,
    duration_secs: f64,
}

fn replay_dir() -> PathBuf {
    std::env::temp_dir().join("opendj-coach-replay")
}

fn cleanup_old_replays(keep: Option<&PathBuf>) {
    let dir = replay_dir();
    let Ok(rd) = std::fs::read_dir(&dir) else {
        return;
    };
    for entry in rd.flatten() {
        let p = entry.path();
        if keep.is_some_and(|k| k == &p) {
            continue;
        }
        let _ = std::fs::remove_file(p);
    }
}

// ---------------------------------------------------------------------------
// Live Coach controller (installed in main.rs, polled every frame)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
enum PreflightTarget {
    Lesson { idx: usize, attempt: usize },
    Drill { idx: usize, attempt: usize },
}

#[derive(Clone, Copy, Debug)]
struct PreflightSpec {
    label: &'static str,
    group: &'static str,
    key: &'static str,
    tour_target: &'static str,
    target_norm: f64,
    tol: f64,
    instruction: &'static str,
}

impl PreflightSpec {
    fn check(&self, val: f64) -> bool {
        (val - self.target_norm).abs() <= self.tol
    }
}

fn preflight_specs_for(target: PreflightTarget) -> Vec<PreflightSpec> {
    let mut specs = Vec::new();
    match target {
        PreflightTarget::Lesson { idx, .. } => {
            let lesson = &LESSONS[idx.min(LESSONS.len() - 1)];
            let vol_a = if lesson.solo { 0.85 } else { 1.0 };
            specs.push(PreflightSpec {
                label: "Deck A Volume",
                group: "[Channel1]",
                key: "volume",
                tour_target: "[Channel1],volume",
                target_norm: vol_a,
                tol: 0.22,
                instruction: "Push Up",
            });
            specs.push(PreflightSpec {
                label: "Deck B Volume",
                group: "[Channel2]",
                key: "volume",
                tour_target: "[Channel2],volume",
                target_norm: 0.0,
                tol: 0.12,
                instruction: "Pull Down",
            });
            specs.push(PreflightSpec {
                label: "Crossfader",
                group: "[Master]",
                key: "crossfader",
                tour_target: "[Master],crossfader",
                target_norm: 0.5,
                tol: 0.12,
                instruction: "Center",
            });
            specs.push(PreflightSpec {
                label: "Deck A Bass",
                group: EQ_A,
                key: "parameter1",
                tour_target: "[EqualizerRack1_[Channel1]_Effect1],parameter1",
                target_norm: 0.5,
                tol: 0.10,
                instruction: "12 o'clock",
            });
            specs.push(PreflightSpec {
                label: "Deck B Bass",
                group: EQ_B,
                key: "parameter1",
                tour_target: "[EqualizerRack1_[Channel2]_Effect1],parameter1",
                target_norm: 0.5,
                tol: 0.10,
                instruction: "12 o'clock",
            });
            if !lesson.solo {
                specs.push(PreflightSpec {
                    label: "Deck A Mid",
                    group: EQ_A,
                    key: "parameter2",
                    tour_target: "[EqualizerRack1_[Channel1]_Effect1],parameter2",
                    target_norm: 0.5,
                    tol: 0.10,
                    instruction: "12 o'clock",
                });
                specs.push(PreflightSpec {
                    label: "Deck B Mid",
                    group: EQ_B,
                    key: "parameter2",
                    tour_target: "[EqualizerRack1_[Channel2]_Effect1],parameter2",
                    target_norm: 0.5,
                    tol: 0.10,
                    instruction: "12 o'clock",
                });
                specs.push(PreflightSpec {
                    label: "Deck A Treble",
                    group: EQ_A,
                    key: "parameter3",
                    tour_target: "[EqualizerRack1_[Channel1]_Effect1],parameter3",
                    target_norm: 0.5,
                    tol: 0.10,
                    instruction: "12 o'clock",
                });
                specs.push(PreflightSpec {
                    label: "Deck B Treble",
                    group: EQ_B,
                    key: "parameter3",
                    tour_target: "[EqualizerRack1_[Channel2]_Effect1],parameter3",
                    target_norm: 0.5,
                    tol: 0.10,
                    instruction: "12 o'clock",
                });
                specs.push(PreflightSpec {
                    label: "Deck A Filter",
                    group: CFX_A,
                    key: "super1",
                    tour_target: "[QuickEffectRack1_[Channel1]],super1",
                    target_norm: 0.5,
                    tol: 0.10,
                    instruction: "Center",
                });
            }
            if lesson.no_sync {
                specs.push(PreflightSpec {
                    label: "Deck B SYNC",
                    group: "[Channel2]",
                    key: "sync_enabled",
                    tour_target: "[Channel2],sync_enabled",
                    target_norm: 0.0,
                    tol: 0.25,
                    instruction: "Turn Off",
                });
            }
            if lesson.solo {
                specs.push(PreflightSpec {
                    label: "VINYL Mode",
                    group: "[Channel2]",
                    key: "vinyl_mode",
                    tour_target: "[Channel2],jog",
                    target_norm: 1.0,
                    tol: 0.25,
                    instruction: "Turn On",
                });
            }
        }
        PreflightTarget::Drill { idx, .. } => {
            let drill = &DRILLS[idx.min(DRILLS.len() - 1)];
            specs.push(PreflightSpec {
                label: "Deck A Volume",
                group: "[Channel1]",
                key: "volume",
                tour_target: "[Channel1],volume",
                target_norm: 1.0,
                tol: 0.22,
                instruction: "Push Up",
            });
            let (vol_b, vol_b_lbl) = match drill.kind {
                DrillKind::BassSwapReflex | DrillKind::EarDirection => (1.0, "Push Up"),
                DrillKind::PhraseDrop => (0.75, "75% Up"),
                DrillKind::BeatmatchSpeed => (0.0, "Pull Down"),
            };
            specs.push(PreflightSpec {
                label: "Deck B Volume",
                group: "[Channel2]",
                key: "volume",
                tour_target: "[Channel2],volume",
                target_norm: vol_b,
                tol: 0.22,
                instruction: vol_b_lbl,
            });
            specs.push(PreflightSpec {
                label: "Crossfader",
                group: "[Master]",
                key: "crossfader",
                tour_target: "[Master],crossfader",
                target_norm: 0.5,
                tol: 0.12,
                instruction: "Center",
            });
            specs.push(PreflightSpec {
                label: "Deck A Bass",
                group: EQ_A,
                key: "parameter1",
                tour_target: "[EqualizerRack1_[Channel1]_Effect1],parameter1",
                target_norm: 0.5,
                tol: 0.10,
                instruction: "12 o'clock",
            });
            let (bass_b, bass_b_lbl) = if drill.kind == DrillKind::BassSwapReflex {
                (0.0, "Cut to 0%")
            } else {
                (0.5, "12 o'clock")
            };
            specs.push(PreflightSpec {
                label: "Deck B Bass",
                group: EQ_B,
                key: "parameter1",
                tour_target: "[EqualizerRack1_[Channel2]_Effect1],parameter1",
                target_norm: bass_b,
                tol: 0.12,
                instruction: bass_b_lbl,
            });
            if drill.kind == DrillKind::BeatmatchSpeed {
                specs.push(PreflightSpec {
                    label: "Deck B SYNC",
                    group: "[Channel2]",
                    key: "sync_enabled",
                    tour_target: "[Channel2],sync_enabled",
                    target_norm: 0.0,
                    tol: 0.25,
                    instruction: "Turn Off",
                });
            }
        }
    }
    specs
}

struct ActivePreflight {
    target: PreflightTarget,
    specs: Vec<PreflightSpec>,
    layout_before: i32,
}

#[derive(Clone, Copy)]
enum LastSession {
    Lesson { idx: usize, attempt: usize },
    FreeMix,
    Drill { idx: usize, attempt: usize },
}

enum Mode {
    Off,
    Onboarding {
        slide: usize,
    },
    Picker {
        tab: usize,
        selected: usize,
        selected_drill: usize,
        attempt: usize,
    },
    Briefing(PreflightTarget),
    Preflight(Box<ActivePreflight>),
    Running(Box<ActiveLesson>),
    RunningDrill(Box<ActiveDrill>),
    Result {
        last: LastSession,
        replay: Option<ReplayClip>,
        replaying_since: Option<Instant>,
        replay_offset_secs: f64,
        timeline: Vec<TimelinePoint>,
    },
}

struct ActiveLesson {
    lesson_idx: Option<usize>, // None = Live Set Coach (Free Mix)
    lesson: &'static CoachLesson,
    tracks: Vec<Arc<Track>>,
    attempt: usize,
    blind: bool,
    step: usize,
    loaded: [Option<Arc<Track>>; NUM_DECKS],
    done_at: Option<Instant>,
    layout_before: Option<i32>,
    started_at: Instant,
    last_sample: Instant,
    samples: Vec<Sample>,
    beat_locked_since: Option<Instant>,
    scratch_strokes: usize,
    prev_scratch: [bool; 2],
    /// Completed transitions scored live during Free Mix Live Set mode.
    live_scored_count: usize,
    live_badges: Vec<String>,
    recording: Option<CoachRecording>,
}

struct ActiveDrill {
    drill_idx: usize,
    drill: &'static CoachDrill,
    attempt: usize,
    blind: bool,
    layout_before: i32,
    round: usize,
    round_armed: bool,
    round_started_at: Instant,
    feedback_until: Option<Instant>,
    feedback_text: String,
    // BeatmatchSpeed state
    beat_locked_since: Option<Instant>,
    lock_times: Vec<Option<f64>>,
    sync_used: bool,
    // PhraseDrop + BassSwapReflex shared state
    target_phrase_beat: f64,
    prev_play_b: bool,
    drop_errors_ms: Vec<Option<f64>>,
    // BassSwapReflex state
    swap_clash_s: f64,
    swap_hole_s: f64,
    swap_last_poll: Instant,
    swap_reps: Vec<Option<BassSwapRep>>,
    // EarDirection state
    ear_b_is_faster: bool,
    ear_offset_pct: f64,
    ear_reps: Vec<Option<EarRep>>,
}

pub struct Coach {
    app: slint::Weak<AppWindow>,
    registry: Arc<ControlRegistry>,
    engine: Rc<AudioEngine>,
    visual: Arc<VisualPositions>,
    controllers: Option<Rc<Controllers>>,
    browser: Rc<RefCell<Browser>>,
    blind_mode: bool,
    mode: Mode,
}

impl Coach {
    pub fn install(
        app: &AppWindow,
        registry: Arc<ControlRegistry>,
        engine: Rc<AudioEngine>,
        controllers: Option<Rc<Controllers>>,
        browser: Rc<RefCell<Browser>>,
    ) -> Rc<RefCell<Coach>> {
        let visual = engine.visual_positions();
        let coach = Rc::new(RefCell::new(Coach {
            app: app.as_weak(),
            registry,
            engine,
            visual,
            controllers,
            browser,
            blind_mode: false,
            mode: Mode::Off,
        }));
        let g = app.global::<CoachUi>();
        let c = coach.clone();
        g.on_open_picker(move || c.borrow_mut().open_from_menu());
        let c = coach.clone();
        g.on_open_onboarding(move || c.borrow_mut().open_onboarding(0));
        let c = coach.clone();
        g.on_onboarding_set_slide(move |s| c.borrow_mut().onboarding_set_slide(s as usize));
        let c = coach.clone();
        g.on_onboarding_finish(move |start_first| c.borrow_mut().onboarding_finish(start_first));
        let c = coach.clone();
        g.on_briefing_continue(move || c.borrow_mut().briefing_continue());
        let c = coach.clone();
        g.on_briefing_back(move || c.borrow_mut().briefing_back());
        let c = coach.clone();
        g.on_set_picker_tab(move |tab| c.borrow_mut().set_picker_tab(tab as usize));
        let c = coach.clone();
        g.on_select_lesson(move |idx| c.borrow_mut().select_lesson(idx as usize));
        let c = coach.clone();
        g.on_select_drill(move |idx| c.borrow_mut().select_drill(idx as usize));
        let c = coach.clone();
        g.on_toggle_blind(move || c.borrow_mut().toggle_blind());
        let c = coach.clone();
        g.on_shuffle_tracks(move || c.borrow_mut().shuffle_tracks());
        let c = coach.clone();
        g.on_ban_track(move |path| c.borrow_mut().ban_track(&path));
        let c = coach.clone();
        g.on_restore_banned(move || c.borrow_mut().restore_banned());
        let c = coach.clone();
        g.on_start_selected(move || c.borrow_mut().start_selected());
        let c = coach.clone();
        g.on_start_free_mix(move || c.borrow_mut().start_free_mix());
        let c = coach.clone();
        g.on_start_selected_drill(move || c.borrow_mut().start_selected_drill());
        let c = coach.clone();
        g.on_jump_mix_point(move || c.borrow_mut().jump_mix_point());
        let c = coach.clone();
        g.on_answer_ear(move |faster| c.borrow_mut().answer_ear(faster));
        let c = coach.clone();
        g.on_toggle_replay(move || c.borrow_mut().toggle_replay());
        let c = coach.clone();
        g.on_seek_replay(move |bin| c.borrow_mut().seek_replay(bin));
        let c = coach.clone();
        g.on_preflight_reset(move || c.borrow_mut().preflight_reset());
        let c = coach.clone();
        g.on_preflight_start(move || c.borrow_mut().preflight_start());
        let c = coach.clone();
        g.on_preflight_back(move || c.borrow_mut().preflight_back());
        let c = coach.clone();
        g.on_next(move || c.borrow_mut().next_step());
        let c = coach.clone();
        g.on_back(move || c.borrow_mut().prev_step());
        let c = coach.clone();
        g.on_action(move || c.borrow_mut().run_action());
        let c = coach.clone();
        g.on_close(move || c.borrow_mut().close());
        let c = coach.clone();
        g.on_retry(move || c.borrow_mut().retry(false));
        let c = coach.clone();
        g.on_retry_new_tracks(move || c.borrow_mut().retry(true));
        let c = coach.clone();
        g.on_next_lesson(move || c.borrow_mut().next_lesson());
        coach
    }

    /// Entry point from Help › DJ Coach…: shows the 4-slide complete-beginner
    /// onboarding the very first time, otherwise opens the lesson picker.
    pub fn open_from_menu(&mut self) {
        if matches!(self.mode, Mode::Off) && !is_onboarded() {
            self.open_onboarding(0);
        } else {
            self.open_picker(0);
        }
    }

    pub fn open_onboarding(&mut self, slide: usize) {
        self.stop_replay_and_recording();
        self.restore_layout();
        let slide = slide.min(3);
        self.mode = Mode::Onboarding { slide };
        if let Some(app) = self.app.upgrade() {
            app.global::<TourUi>().set_mode(0);
            let g = app.global::<CoachUi>();
            g.set_is_preflight(false);
            g.set_onboarding_slide(slide as i32);
            g.set_onboarding_has_instinct(self.instinct_connected());
            g.set_mode(5);
        }
    }

    fn onboarding_set_slide(&mut self, slide: usize) {
        let slide = slide.min(3);
        if let Mode::Onboarding { slide: cur } = &mut self.mode {
            *cur = slide;
            if let Some(app) = self.app.upgrade() {
                app.global::<CoachUi>().set_onboarding_slide(slide as i32);
            }
        }
    }

    fn onboarding_finish(&mut self, start_lesson_one: bool) {
        mark_onboarded();
        if start_lesson_one {
            self.open_briefing(PreflightTarget::Lesson { idx: 0, attempt: 0 });
        } else {
            self.open_picker(0);
        }
    }

    pub fn open_picker(&mut self, selected: usize) {
        self.stop_replay_and_recording();
        self.restore_layout();
        let selected = selected.min(LESSONS.len() - 1);
        self.mode = Mode::Picker {
            tab: 0,
            selected,
            selected_drill: 0,
            attempt: 0,
        };
        if let Some(app) = self.app.upgrade() {
            app.global::<TourUi>().set_mode(0);
            app.global::<CoachUi>().set_mode(1);
        }
        self.refresh_picker();
    }

    fn set_picker_tab(&mut self, tab: usize) {
        if let Mode::Picker { tab: cur, .. } = &mut self.mode {
            *cur = tab.min(3);
            self.refresh_picker();
        }
    }

    fn select_lesson(&mut self, idx: usize) {
        if let Mode::Picker {
            selected, attempt, ..
        } = &mut self.mode
        {
            *selected = idx.min(LESSONS.len() - 1);
            *attempt = 0;
            self.refresh_picker();
        }
    }

    fn select_drill(&mut self, idx: usize) {
        if let Mode::Picker {
            selected_drill, ..
        } = &mut self.mode
        {
            *selected_drill = idx.min(DRILLS.len() - 1);
            self.refresh_picker();
        }
    }

    fn toggle_blind(&mut self) {
        self.blind_mode = !self.blind_mode;
        self.refresh_picker();
    }

    fn shuffle_tracks(&mut self) {
        if let Mode::Picker { attempt, .. } = &mut self.mode {
            *attempt += 1;
            self.refresh_picker();
        }
    }

    fn ban_track(&mut self, path: &str) {
        add_banned_track(path);
        self.refresh_picker();
    }

    fn restore_banned(&mut self) {
        clear_banned_tracks();
        self.refresh_picker();
    }

    fn refresh_picker(&self) {
        let Mode::Picker {
            tab,
            selected,
            selected_drill,
            attempt,
        } = self.mode
        else {
            return;
        };
        let Some(app) = self.app.upgrade() else {
            return;
        };
        let scores = best_scores();
        let banned = banned_tracks();
        let rows: Vec<CoachLessonRow> = LESSONS
            .iter()
            .map(|l| {
                let best = scores.get(l.id).copied();
                CoachLessonRow {
                    number: l.number as i32,
                    title: l.title.into(),
                    genre: l.genre.into(),
                    score_text: best
                        .map(|s| format!("{s}"))
                        .unwrap_or_else(|| "—".into())
                        .into(),
                    has_score: best.is_some(),
                    passed: best.is_some_and(|s| s >= 75),
                }
            })
            .collect();
        let passed_count = rows.iter().filter(|r| r.passed).count() as i32;

        let lesson = &LESSONS[selected];
        let tracks = pick_lesson_tracks(lesson, self.browser.borrow().library(), attempt, &banned);
        let track_rows: Vec<CoachTrackRow> = tracks
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let label = ['A', 'B', 'C', 'D'].get(i).copied().unwrap_or('?');
                let bpm = if t.bpm > 0.0 {
                    format!("{:.1} BPM", t.bpm)
                } else {
                    "? BPM".into()
                };
                let key = if t.key.is_empty() {
                    String::new()
                } else {
                    format!(" · {}", t.key)
                };
                let name = if t.artist.is_empty() {
                    t.title.clone()
                } else {
                    format!("{} — {}", t.artist, t.title)
                };
                CoachTrackRow {
                    label: format!("{label}. {name}  ({bpm}{key})").into(),
                    path: track_path(t).unwrap_or_default().into(),
                }
            })
            .collect();

        let drill_rows: Vec<CoachDrillRow> = DRILLS
            .iter()
            .map(|d| {
                let best = scores.get(d.id).copied();
                CoachDrillRow {
                    id: d.id.into(),
                    title: d.title.into(),
                    subtitle: d.subtitle.into(),
                    goal: d.goal.into(),
                    best_text: best
                        .map(|s| format!("{s}"))
                        .unwrap_or_else(|| "—".into())
                        .into(),
                    has_score: best.is_some(),
                    passed: best.is_some_and(|s| s >= 75),
                    supports_blind: d.supports_blind,
                }
            })
            .collect();

        let hist = load_history();
        let total_attempts = hist.len() as i32;
        let mut by_id: HashMap<String, (String, Vec<u32>)> = HashMap::new();
        for e in &hist {
            by_id
                .entry(e.id.clone())
                .or_insert_with(|| (e.title.clone(), Vec::new()))
                .1
                .push(e.score);
        }
        let mut order: Vec<String> = LESSONS.iter().map(|l| l.id.to_string()).collect();
        order.extend(DRILLS.iter().map(|d| d.id.to_string()));
        order.push(FREE_MIX_LESSON.id.to_string());
        let mut history_rows = Vec::new();
        for id in order {
            if let Some((title, list)) = by_id.remove(&id) {
                history_rows.push(make_history_row(title, &list));
            }
        }
        for (_, (title, list)) in by_id {
            history_rows.push(make_history_row(title, &list));
        }

        let best = scores.get(lesson.id).copied();
        let g = app.global::<CoachUi>();
        g.set_picker_tab(tab as i32);
        g.set_lessons(ModelRc::new(VecModel::from(rows)));
        g.set_selected(selected as i32);
        g.set_pick_title(format!("{}. {}", lesson.number, lesson.title).into());
        g.set_pick_genre(lesson.genre.into());
        g.set_pick_summary(lesson.summary.into());
        g.set_pick_goal(lesson.goal.into());
        g.set_pick_no_sync(lesson.no_sync);
        g.set_pick_supports_blind(lesson.supports_blind);
        g.set_pick_best(
            best.map(|s| format!("Best score: {s}/100 ({})", grade_for(s)))
                .unwrap_or_else(|| "Not attempted yet".into())
                .into(),
        );
        g.set_pick_tracks(ModelRc::new(VecModel::from(track_rows)));
        g.set_banned_count(banned.len() as i32);
        g.set_blind_mode(self.blind_mode);
        g.set_drills(ModelRc::new(VecModel::from(drill_rows)));
        g.set_selected_drill(selected_drill as i32);
        g.set_history(ModelRc::new(VecModel::from(history_rows)));
        g.set_total_attempts(total_attempts);
        g.set_passed_count(passed_count);
    }

    fn start_coach_recording(&self) -> Option<CoachRecording> {
        let rec = self.engine.recorder();
        if rec.is_recording() {
            return None; // Don't hijack a manual recording!
        }
        cleanup_old_replays(None);
        let saved_settings = rec.settings();
        rec.configure(RecordSettings {
            dir: replay_dir(),
            format: RecordFormat::Wav,
            bits: 16,
        });
        match rec.start() {
            Ok(file) => Some(CoachRecording {
                saved_settings,
                started_at: Instant::now(),
                file,
            }),
            Err(_) => {
                rec.configure(saved_settings);
                None
            }
        }
    }

    fn stop_coach_recording(&self, cr: CoachRecording) -> (PathBuf, Instant) {
        let rec = self.engine.recorder();
        rec.stop();
        rec.configure(cr.saved_settings);
        (cr.file, cr.started_at)
    }

    fn stop_replay_and_recording(&mut self) {
        if let Mode::Running(active) = &mut self.mode {
            if let Some(cr) = active.recording.take() {
                let _ = self.stop_coach_recording(cr);
            }
        }
        if let Mode::Result {
            replaying_since, ..
        } = &mut self.mode
        {
            *replaying_since = None;
        }
        if let Some(c) = self.registry.get("[PreviewDeck1]", "play") {
            c.set(0.0);
        }
        if let Some(c) = self.registry.get("[PreviewDeck1]", "main") {
            c.set(0.0);
        }
        self.engine.preview(None, false);
        if let Some(app) = self.app.upgrade() {
            app.global::<CoachUi>().set_res_replaying(false);
        }
    }

    fn start_selected(&mut self) {
        let Mode::Picker {
            selected, attempt, ..
        } = self.mode
        else {
            return;
        };
        self.open_briefing(PreflightTarget::Lesson {
            idx: selected.min(LESSONS.len() - 1),
            attempt,
        });
    }

    fn start_free_mix(&mut self) {
        self.stop_replay_and_recording();
        self.restore_layout();
        let Some(app) = self.app.upgrade() else {
            return;
        };
        let now = Instant::now();
        let recording = self.start_coach_recording();
        self.mode = Mode::Running(Box::new(ActiveLesson {
            lesson_idx: None,
            lesson: &FREE_MIX_LESSON,
            tracks: Vec::new(),
            attempt: 0,
            blind: self.blind_mode,
            step: 0,
            loaded: Default::default(),
            done_at: None,
            layout_before: None,
            started_at: now,
            last_sample: now - SAMPLE_DT,
            samples: Vec::new(),
            beat_locked_since: None,
            scratch_strokes: 0,
            prev_scratch: [false; 2],
            live_scored_count: 0,
            live_badges: Vec::new(),
            recording,
        }));
        app.global::<TourUi>().set_mode(3);
        app.global::<CoachUi>().set_is_preflight(false);
        app.global::<CoachUi>().set_mode(2);
        self.show_step();
    }

    fn start_selected_drill(&mut self) {
        let Mode::Picker {
            selected_drill,
            attempt,
            ..
        } = self.mode
        else {
            return;
        };
        self.open_briefing(PreflightTarget::Drill {
            idx: selected_drill.min(DRILLS.len() - 1),
            attempt,
        });
    }

    /// Shows the beginner-friendly Module Briefing Page ("What is this?",
    /// "Why DJs need it", "Game Plan", "Controls", "Scoring", "Pro Tip")
    /// before checking the mixer and starting music.
    fn open_briefing(&mut self, target: PreflightTarget) {
        self.stop_replay_and_recording();
        self.restore_layout();
        let Some(app) = self.app.upgrade() else {
            return;
        };
        let (kicker, title, genre, no_sync, supports_blind, b) = match target {
            PreflightTarget::Lesson { idx, .. } => {
                let l = &LESSONS[idx.min(LESSONS.len() - 1)];
                (
                    format!("LESSON {} OF {}", l.number, LESSONS.len()),
                    l.title.to_string(),
                    l.genre.to_string(),
                    l.no_sync,
                    l.supports_blind,
                    lesson_briefing(l.id),
                )
            }
            PreflightTarget::Drill { idx, .. } => {
                let d = &DRILLS[idx.min(DRILLS.len() - 1)];
                (
                    format!("SKILL DRILL · {} ROUNDS", d.rounds),
                    d.title.to_string(),
                    "Reflex Training".to_string(),
                    matches!(d.kind, DrillKind::BeatmatchSpeed | DrillKind::EarDirection),
                    d.supports_blind,
                    drill_briefing(d.id),
                )
            }
        };
        self.mode = Mode::Briefing(target);
        let t = app.global::<TourUi>();
        t.set_target_guide(-1.0);
        t.set_mode(0);
        let g = app.global::<CoachUi>();
        g.set_is_preflight(false);
        g.set_brief_kicker(kicker.into());
        g.set_brief_level(b.level.into());
        g.set_brief_title(title.into());
        g.set_brief_genre(genre.into());
        g.set_brief_tagline(b.tagline.into());
        g.set_brief_what(b.what.into());
        g.set_brief_without(b.without_it.into());
        g.set_brief_with(b.with_it.into());
        g.set_brief_steps(strings(b.steps));
        g.set_brief_controls(strings(b.controls));
        g.set_brief_scoring(b.scoring.into());
        g.set_brief_tip(b.pro_tip.into());
        g.set_brief_no_sync(no_sync);
        g.set_brief_supports_blind(supports_blind);
        g.set_mode(4);
    }

    fn briefing_continue(&mut self) {
        let Mode::Briefing(target) = self.mode else {
            return;
        };
        self.begin_preflight(target);
    }

    fn briefing_back(&mut self) {
        let Mode::Briefing(target) = self.mode else {
            return;
        };
        match target {
            PreflightTarget::Lesson { idx, .. } => self.open_picker(idx),
            PreflightTarget::Drill { idx, .. } => {
                self.open_picker(0);
                self.set_picker_tab(1);
                self.select_drill(idx);
            }
        }
    }

    fn start_lesson(&mut self, lesson_idx: usize, attempt: usize) {
        self.begin_preflight(PreflightTarget::Lesson {
            idx: lesson_idx.min(LESSONS.len() - 1),
            attempt,
        });
    }

    fn start_drill(&mut self, drill_idx: usize, attempt: usize) {
        self.begin_preflight(PreflightTarget::Drill {
            idx: drill_idx.min(DRILLS.len() - 1),
            attempt,
        });
    }

    /// Shows the live Pre-Session Mixer & Hardware Check before starting a lesson
    /// or drill so physical faders, crossfader, and EQ knobs match cleanly.
    fn begin_preflight(&mut self, target: PreflightTarget) {
        self.stop_replay_and_recording();
        self.restore_layout();
        let Some(app) = self.app.upgrade() else {
            return;
        };
        let layout_before = app.get_layout();
        if let Some(c) = self.registry.get("[Skin]", "layout") {
            c.set(0.0);
        }
        app.set_library_expanded(false);
        app.global::<MixerMode>().set_mode(0);
        // Stop playback & clear non-physical state without stomping faders/knobs!
        for &(grp, key, val) in &[
            ("[Channel1]", "play", 0.0),
            ("[Channel2]", "play", 0.0),
            ("[Channel1]", "pfl", 0.0),
            ("[Channel2]", "pfl", 0.0),
            ("[Channel1]", "loop_enabled", 0.0),
            ("[Channel2]", "loop_enabled", 0.0),
            ("[Mixer]", "knob_mode", 0.0),
        ] {
            if let Some(c) = self.registry.get(grp, key) {
                c.set(val);
            }
        }
        let title = match target {
            PreflightTarget::Lesson { idx, .. } => {
                let l = &LESSONS[idx];
                format!("{}. {}", l.number, l.title)
            }
            PreflightTarget::Drill { idx, .. } => DRILLS[idx].title.to_string(),
        };
        let hint = if self.instinct_connected() {
            "Check your Hercules Instinct sliders & knobs against the green targets below (wiggle any slider/knob to confirm its physical position, or click Auto-reset on screen for Filter)."
        } else {
            "Make sure your sliders, crossfader, and EQ knobs are in their clean starting positions before we begin — or click Auto-reset on screen."
        };
        let specs = preflight_specs_for(target);
        self.mode = Mode::Preflight(Box::new(ActivePreflight {
            target,
            specs,
            layout_before,
        }));
        app.global::<TourUi>().set_mode(3);
        let g = app.global::<CoachUi>();
        g.set_is_preflight(true);
        g.set_is_free_mix(false);
        g.set_preflight_title(title.into());
        g.set_preflight_hint(hint.into());
        g.set_mode(2);
        self.poll_preflight();
    }

    fn preflight_reset(&mut self) {
        let Mode::Preflight(pf) = &self.mode else {
            return;
        };
        for spec in &pf.specs {
            if let Some(c) = self.registry.get(spec.group, spec.key) {
                c.set_parameter(spec.target_norm);
            }
        }
        // Clear any EQ kill toggles too so knobs actually sound clean.
        for eqg in [EQ_A, EQ_B] {
            for k in ["button_parameter1", "button_parameter2", "button_parameter3"] {
                if let Some(c) = self.registry.get(eqg, k) {
                    c.set(0.0);
                }
            }
        }
        self.poll_preflight();
    }

    fn preflight_back(&mut self) {
        let target = match &self.mode {
            Mode::Preflight(pf) => pf.target,
            _ => return,
        };
        self.open_briefing(target);
    }

    fn preflight_start(&mut self) {
        let Mode::Preflight(pf) = std::mem::replace(&mut self.mode, Mode::Off) else {
            return;
        };
        if let Some(app) = self.app.upgrade() {
            app.global::<TourUi>().set_target_guide(-1.0);
            app.global::<CoachUi>().set_is_preflight(false);
        }
        match pf.target {
            PreflightTarget::Lesson { idx, attempt } => {
                self.launch_lesson(idx, attempt, pf.layout_before);
            }
            PreflightTarget::Drill { idx, attempt } => {
                self.launch_drill(idx, attempt, pf.layout_before);
            }
        }
    }

    fn poll_preflight(&self) {
        let Mode::Preflight(pf) = &self.mode else {
            return;
        };
        let Some(app) = self.app.upgrade() else {
            return;
        };
        let mut rows = Vec::with_capacity(pf.specs.len());
        let mut ok_count = 0i32;
        let mut first_missing: Option<(&'static str, f32)> = None;
        for spec in &pf.specs {
            let cur = self
                .registry
                .get(spec.group, spec.key)
                .map_or(spec.target_norm, |c| c.get_parameter());
            let ok = spec.check(cur);
            if ok {
                ok_count += 1;
            } else if first_missing.is_none() {
                first_missing = Some((spec.tour_target, spec.target_norm as f32));
            }
            rows.push(CoachCheckRow {
                label: spec.label.into(),
                instruction: if ok { "✓ Ready" } else { spec.instruction }.into(),
                current_norm: cur.clamp(0.0, 1.0) as f32,
                target_norm: spec.target_norm as f32,
                ok,
            });
        }
        let all_ok = ok_count as usize == pf.specs.len();
        let t = app.global::<TourUi>();
        let (next_target, guide) = first_missing.unwrap_or(("", -1.0));
        if t.get_target() != next_target {
            t.set_placed(false);
        }
        t.set_target(next_target.into());
        t.set_target_guide(guide);
        t.set_done(all_ok);

        let g = app.global::<CoachUi>();
        g.set_preflight_items(ModelRc::new(VecModel::from(rows)));
        g.set_preflight_ok_count(ok_count);
        g.set_preflight_all_ok(all_ok);
    }

    fn launch_lesson(&mut self, lesson_idx: usize, attempt: usize, layout_before: i32) {
        let lesson = &LESSONS[lesson_idx.min(LESSONS.len() - 1)];
        let banned = banned_tracks();
        let tracks = pick_lesson_tracks(lesson, self.browser.borrow().library(), attempt, &banned);
        let Some(app) = self.app.upgrade() else {
            return;
        };
        if let Some(c) = self.registry.get("[Skin]", "layout") {
            c.set(0.0);
        }
        app.set_library_expanded(false);
        app.global::<MixerMode>().set_mode(0);
        // Only enforce non-slider/non-knob transport prep so verified hardware stays intact.
        for &(grp, key, val) in &[
            ("[Channel1]", "play", 0.0),
            ("[Channel2]", "play", 0.0),
            ("[Channel1]", "pfl", 0.0),
            ("[Channel2]", "pfl", 0.0),
            ("[Channel1]", "loop_enabled", 0.0),
            ("[Channel2]", "loop_enabled", 0.0),
            ("[Mixer]", "knob_mode", 0.0),
        ] {
            if let Some(c) = self.registry.get(grp, key) {
                c.set(val);
            }
        }
        if lesson.no_sync {
            if let Some(c) = self.registry.get("[Channel1]", "sync_enabled") {
                c.set(0.0);
            }
            if let Some(c) = self.registry.get("[Channel2]", "sync_enabled") {
                c.set(0.0);
            }
        }
        let now = Instant::now();
        let recording = if !lesson.solo {
            self.start_coach_recording()
        } else {
            None
        };
        self.mode = Mode::Running(Box::new(ActiveLesson {
            lesson_idx: Some(lesson_idx),
            lesson,
            tracks,
            attempt,
            blind: lesson.supports_blind && self.blind_mode,
            step: 0,
            loaded: Default::default(),
            done_at: None,
            layout_before: Some(layout_before),
            started_at: now,
            last_sample: now - SAMPLE_DT,
            samples: Vec::new(),
            beat_locked_since: None,
            scratch_strokes: 0,
            prev_scratch: [false; 2],
            live_scored_count: 0,
            live_badges: Vec::new(),
            recording,
        }));
        app.global::<TourUi>().set_mode(3);
        app.global::<CoachUi>().set_is_preflight(false);
        app.global::<CoachUi>().set_mode(2);
        self.show_step();
    }

    fn launch_drill(&mut self, drill_idx: usize, attempt: usize, layout_before: i32) {
        let drill = &DRILLS[drill_idx.min(DRILLS.len() - 1)];
        let banned = banned_tracks();
        let tracks = pick_drill_tracks(drill.kind, self.browser.borrow().library(), attempt, &banned);
        let Some(app) = self.app.upgrade() else {
            return;
        };
        if let Some(c) = self.registry.get("[Skin]", "layout") {
            c.set(0.0);
        }
        app.set_library_expanded(false);
        app.global::<MixerMode>().set_mode(0);
        if let Some(t0) = tracks.first() {
            self.engine.load_track(0, t0.clone());
        }
        if let Some(t1) = tracks.get(1).or_else(|| tracks.first()) {
            self.engine.load_track(1, t1.clone());
        }

        let now = Instant::now();
        self.mode = Mode::RunningDrill(Box::new(ActiveDrill {
            drill_idx,
            drill,
            attempt,
            blind: drill.kind == DrillKind::EarDirection || (drill.supports_blind && self.blind_mode),
            layout_before,
            round: 0,
            round_armed: false,
            round_started_at: now,
            feedback_until: None,
            feedback_text: String::new(),
            beat_locked_since: None,
            lock_times: Vec::new(),
            sync_used: false,
            target_phrase_beat: 64.0,
            prev_play_b: false,
            drop_errors_ms: Vec::new(),
            swap_clash_s: 0.0,
            swap_hole_s: 0.0,
            swap_last_poll: now,
            swap_reps: Vec::new(),
            ear_b_is_faster: true,
            ear_offset_pct: 3.0,
            ear_reps: Vec::new(),
        }));
        app.global::<TourUi>().set_mode(3);
        app.global::<CoachUi>().set_is_preflight(false);
        app.global::<CoachUi>().set_mode(2);
        self.show_drill_card();
    }

    /// Jumps Deck A cleanly to an exact 8-bar phrase boundary ~62% into the track
    /// (near the mix-out section) so the DJ gets instant transition reps!
    fn jump_mix_point(&mut self) {
        let tracks_now = self.engine.loaded_tracks().read().unwrap().clone();
        let Some(ta) = &tracks_now[0] else {
            return;
        };
        let dur = ta.duration;
        if dur <= 10.0 {
            return;
        }
        let grid = if ta.grid.is_empty() {
            BeatGrid::constant(ta.bpm.max(120.0), ta.first_beat)
        } else {
            ta.grid.clone()
        };
        let target_sec = dur * 0.62;
        let beat_at_target = grid.beat_at(target_sec);
        // Snap to an 8-bar phrase boundary (32 beats), then back up 12 beats (Bar 6 Beat 1)
        // so the DJ immediately gets 3 bars of lead-in before Bar 1!
        let phrase_beat = ((beat_at_target / 32.0).round() * 32.0).max(32.0);
        let jump_beat = (phrase_beat - 12.0).max(0.0);
        let jump_sec = grid.seconds_at(jump_beat).clamp(0.0, dur * 0.85);
        if let Some(c) = self.registry.get("[Channel1]", "playposition") {
            c.set(jump_sec / dur);
        }
    }

    fn answer_ear(&mut self, user_says_faster: bool) {
        let now = Instant::now();
        let app = self.app.upgrade();
        if let Mode::RunningDrill(d) = &mut self.mode {
            if d.drill.kind != DrillKind::EarDirection || d.feedback_until.is_some() || !d.round_armed {
                return;
            }
            let reaction_s = now.duration_since(d.round_started_at).as_secs_f64();
            let correct = user_says_faster == d.ear_b_is_faster;
            d.ear_reps.push(Some(EarRep {
                correct,
                reaction_s,
            }));
            let truth = if d.ear_b_is_faster { "FASTER" } else { "SLOWER" };
            d.feedback_text = if correct {
                format!(
                    "✓ Correct! Deck B was {truth} ({:+.1}%) in {reaction_s:.1} s",
                    d.ear_offset_pct
                )
            } else {
                format!(
                    "✗ Actually Deck B was {truth} ({:+.1}%)",
                    d.ear_offset_pct
                )
            };
            d.feedback_until = Some(now + DRILL_FEEDBACK_PAUSE);
            if let Some(app) = &app {
                app.global::<CoachUi>()
                    .set_hud_drill_status(d.feedback_text.clone().into());
                app.global::<CoachUi>().set_step_done(correct);
                app.global::<TourUi>().set_done(correct);
            }
        }
    }

    fn toggle_replay(&mut self) {
        let Mode::Result {
            replay,
            replaying_since,
            replay_offset_secs,
            ..
        } = &mut self.mode
        else {
            return;
        };
        let Some(clip) = replay.clone() else {
            return;
        };
        if replaying_since.is_some() {
            *replaying_since = None;
            if let Some(c) = self.registry.get("[PreviewDeck1]", "play") {
                c.set(0.0);
            }
            if let Some(c) = self.registry.get("[PreviewDeck1]", "main") {
                c.set(0.0);
            }
            self.engine.preview(None, false);
            if let Some(app) = self.app.upgrade() {
                let g = app.global::<CoachUi>();
                g.set_res_replaying(false);
                g.set_res_replay_pos(-1.0);
            }
        } else {
            // Pause live decks so you clearly hear your recorded transition.
            if let Some(c) = self.registry.get("[Channel1]", "play") {
                c.set(0.0);
            }
            if let Some(c) = self.registry.get("[Channel2]", "play") {
                c.set(0.0);
            }
            if let Some(c) = self.registry.get("[PreviewDeck1]", "main") {
                c.set(1.0);
            }
            if let Some(c) = self.registry.get("[PreviewDeck1]", "volume") {
                c.set(1.0);
            }
            *replay_offset_secs = 0.0;
            self.engine.preview_stream(clip.file, clip.from_secs, true);
            *replaying_since = Some(Instant::now());
            if let Some(app) = self.app.upgrade() {
                let g = app.global::<CoachUi>();
                g.set_res_replaying(true);
                g.set_res_replay_pos(0.0);
            }
        }
    }

    fn seek_replay(&mut self, bin: i32) {
        let Mode::Result {
            replay,
            replaying_since,
            replay_offset_secs,
            timeline,
            ..
        } = &mut self.mode
        else {
            return;
        };
        let n = timeline.len();
        if n == 0 || bin < 0 || (bin as usize) >= n {
            return;
        }
        let idx = bin as usize;
        let pt = &timeline[idx];
        let frac = (idx as f64) / (n as f64);
        let beat_ms = (pt.beat_norm as f64) * 60.0;
        let issue = if pt.clash && beat_ms > 30.0 {
            format!("Bass clash + beat drift (~{beat_ms:.0} ms)")
        } else if pt.clash {
            "Bass clash — both decks' lows active at once".to_string()
        } else if beat_ms > 36.0 {
            format!("Beat drift (~{beat_ms:.0} ms off) — nudge the jog edge here")
        } else if beat_ms > 18.0 {
            format!("Slight beat gap (~{beat_ms:.0} ms)")
        } else {
            format!("Clean pocket (~{beat_ms:.0} ms · no bass clash)")
        };

        let clip_opt = replay.clone();
        let time_prefix = if let Some(clip) = &clip_opt {
            let offset = (frac * clip.duration_secs).clamp(0.0, (clip.duration_secs - 0.3).max(0.0));
            *replay_offset_secs = offset;
            // Pause live decks and stream from this exact moment.
            if let Some(c) = self.registry.get("[Channel1]", "play") {
                c.set(0.0);
            }
            if let Some(c) = self.registry.get("[Channel2]", "play") {
                c.set(0.0);
            }
            if let Some(c) = self.registry.get("[PreviewDeck1]", "main") {
                c.set(1.0);
            }
            if let Some(c) = self.registry.get("[PreviewDeck1]", "volume") {
                c.set(1.0);
            }
            self.engine
                .preview_stream(clip.file.clone(), clip.from_secs + offset, true);
            *replaying_since = Some(Instant::now());
            format!("+{offset:.1} s · ")
        } else {
            format!("{}% · ", (frac * 100.0).round() as i32)
        };

        if let Some(app) = self.app.upgrade() {
            let g = app.global::<CoachUi>();
            g.set_res_selected_bin(bin);
            g.set_res_bin_callout(format!("{time_prefix}{issue}").into());
            g.set_res_replay_pos(frac as f32);
            if clip_opt.is_some() {
                g.set_res_replaying(true);
            }
        }
    }

    fn instinct_connected(&self) -> bool {
        self.controllers.as_ref().is_some_and(|c| {
            c.ports()
                .iter()
                .any(|p| p.name.to_lowercase().contains("instinct"))
        })
    }

    fn show_step(&mut self) {
        let tracks_now = self.engine.loaded_tracks().read().unwrap().clone();
        let instinct = self.instinct_connected();
        let Mode::Running(active) = &mut self.mode else {
            return;
        };
        active.loaded = tracks_now;
        active.done_at = None;
        active.beat_locked_since = None;
        let s = &active.lesson.steps[active.step];
        let Some(app) = self.app.upgrade() else {
            return;
        };
        let is_free_mix = active.lesson_idx.is_none();
        let t = app.global::<TourUi>();
        if t.get_target() != s.target {
            t.set_placed(false);
        }
        t.set_target(s.target.into());
        t.set_done(false);
        let c = app.global::<CoachUi>();
        let label = if is_free_mix {
            if active.blind {
                "LIVE SET COACH · BLIND".into()
            } else {
                "LIVE SET COACH".into()
            }
        } else {
            format!(
                "LESSON {} · STEP {} OF {}{}",
                active.lesson.number,
                active.step + 1,
                active.lesson.steps.len(),
                if active.blind { " · BLIND" } else { "" }
            )
        };
        c.set_step_label(label.into());
        c.set_step_title(s.title.into());
        c.set_step_body(format_body(s.body, instinct).into());
        c.set_step_action(s.action.map_or("", |(lbl, _)| lbl).into());
        c.set_step_index(active.step as i32);
        c.set_step_total(active.lesson.steps.len() as i32);
        c.set_step_waiting(!matches!(s.wait, CoachWait::ManualOnly));
        c.set_step_done(false);
        c.set_can_back(active.step > 0);
        c.set_is_drill(false);
        c.set_is_free_mix(is_free_mix);
        c.set_is_ear_drill(false);
        c.set_can_jump_mix(!is_free_mix && !active.lesson.solo && s.live_hud && active.step >= 2);
        c.set_live_set_scores(ModelRc::new(VecModel::from(
            active
                .live_badges
                .iter()
                .cloned()
                .map(SharedString::from)
                .collect::<Vec<_>>(),
        )));
        c.set_show_hud(s.live_hud);
        c.set_hud_no_sync(active.lesson.no_sync);
        c.set_hud_blind(active.blind);
        c.set_hud_bar(0);
        c.set_hud_beat_in_bar(0);
        c.set_hud_countdown(0);
        c.set_hud_countdown_word("DROP!".into());
        c.set_hud_drill_status("".into());
    }

    fn show_drill_card(&self) {
        let instinct = self.instinct_connected();
        let Mode::RunningDrill(d) = &self.mode else {
            return;
        };
        let Some(app) = self.app.upgrade() else {
            return;
        };
        let target = match d.drill.kind {
            DrillKind::BeatmatchSpeed => "[Channel2],rate",
            DrillKind::PhraseDrop => "[Channel2],play",
            DrillKind::BassSwapReflex => "[EqualizerRack1_[Channel1]_Effect1],parameter1",
            DrillKind::EarDirection => "",
        };
        let t = app.global::<TourUi>();
        if t.get_target() != target {
            t.set_placed(false);
        }
        t.set_target(target.into());
        t.set_done(d.feedback_until.is_some());

        let body = match d.drill.kind {
            DrillKind::BeatmatchSpeed => format_body(
                "SYNC is off-limits! Adjust Deck B's {tempo} and nudge with {nudge} until the kicks lock (within 18 ms for 1.8 s).",
                instinct,
            ),
            DrillKind::PhraseDrop => {
                "Listen to Deck A count Bar 6 → Bar 7 → Bar 8 (watch 4-3-2-1-DROP!), then press PLAY on Deck B right as Bar 1 hits!".into()
            }
            DrillKind::BassSwapReflex => format_body(
                "Both tracks are synced with Deck B's bass cut. On 4-3-2-1-SWAP!, twist Deck A's {bass} down and Deck B's {bass} up at the same time!",
                instinct,
            ),
            DrillKind::EarDirection => {
                "Both decks started in phase — listen as the kicks drift apart. Is Deck B running SLOWER or FASTER than Deck A?".into()
            }
        };
        let c = app.global::<CoachUi>();
        c.set_step_label(
            format!(
                "DRILL · ROUND {} OF {}{}",
                (d.round + 1).min(d.drill.rounds),
                d.drill.rounds,
                if d.blind { " · BLIND" } else { "" }
            )
            .into(),
        );
        c.set_step_title(d.drill.title.into());
        c.set_step_body(body.into());
        c.set_step_action("Finish & Score".into());
        c.set_step_index(d.round as i32);
        c.set_step_total(d.drill.rounds as i32);
        c.set_step_waiting(true);
        c.set_step_done(d.feedback_until.is_some());
        c.set_can_back(false);
        c.set_is_drill(true);
        c.set_is_free_mix(false);
        c.set_is_ear_drill(d.drill.kind == DrillKind::EarDirection);
        c.set_can_jump_mix(false);
        c.set_show_hud(d.drill.kind != DrillKind::EarDirection);
        c.set_hud_no_sync(d.drill.kind == DrillKind::BeatmatchSpeed);
        c.set_hud_blind(d.blind);
        c.set_hud_bar(0);
        c.set_hud_beat_in_bar(0);
        c.set_hud_countdown(0);
        c.set_hud_countdown_word(
            if d.drill.kind == DrillKind::BassSwapReflex {
                "SWAP!"
            } else {
                "DROP!"
            }
            .into(),
        );
    }

    fn arm_drill_round(&mut self, tracks_now: &[Option<Arc<Track>>; NUM_DECKS]) {
        let Mode::RunningDrill(d) = &mut self.mode else {
            return;
        };
        let (Some(ta), Some(tb)) = (&tracks_now[0], &tracks_now[1]) else {
            return;
        };
        let set = |reg: &ControlRegistry, g: &str, k: &str, v: f64| {
            if let Some(c) = reg.get(g, k) {
                c.set(v);
            }
        };
        let get = |reg: &ControlRegistry, g: &str, k: &str, def: f64| {
            reg.get(g, k).map_or(def, |c| c.get())
        };

        let pick_phrase_target = |ta: &Track, round: usize| -> (BeatGrid, f64, f64, f64) {
            let grid_a = if ta.grid.is_empty() {
                BeatGrid::constant(ta.bpm.max(120.0), ta.first_beat)
            } else {
                ta.grid.clone()
            };
            let dur_a = ta.duration.max(60.0);
            let bpm_a = ta.bpm.max(120.0);
            let max_beats = (dur_a * 0.78) * bpm_a / 60.0;
            let desired_phrase = 64.0 + (round as f64) * 32.0;
            let target_beat = if desired_phrase < max_beats {
                desired_phrase
            } else {
                let phrases = ((max_beats / 32.0).floor() as i64).max(2);
                (((round as i64) % (phrases - 1)) + 2) as f64 * 32.0
            };
            let start_beat = (target_beat - 12.0).max(4.0);
            let start_sec = grid_a.seconds_at(start_beat).clamp(0.0, dur_a * 0.85);
            (grid_a, dur_a, target_beat, start_sec)
        };

        match d.drill.kind {
            DrillKind::BeatmatchSpeed => {
                set(&self.registry, "[Channel1]", "volume", 1.0);
                set(&self.registry, "[Channel2]", "volume", 0.0);
                set(&self.registry, "[Channel2]", "pfl", 1.0);
                set(&self.registry, "[Channel1]", "sync_enabled", 0.0);
                set(&self.registry, "[Channel2]", "sync_enabled", 0.0);

                let pos_a = get(&self.registry, "[Channel1]", "playposition", 0.0);
                if !(0.15..=0.70).contains(&pos_a) {
                    set(&self.registry, "[Channel1]", "playposition", 0.25);
                }
                set(&self.registry, "[Channel1]", "play", 1.0);

                const OFFSETS: [f64; 7] = [0.038, -0.045, 0.052, -0.031, 0.046, -0.056, 0.029];
                let pct = OFFSETS[(d.round + d.attempt * 3) % OFFSETS.len()];
                let rate_range = get(&self.registry, "[Channel2]", "rateRange", 0.08).max(0.04);
                let rate = (pct / rate_range).clamp(-0.92, 0.92);
                set(&self.registry, "[Channel2]", "rate", rate);

                let base_pos = 0.22 + (d.round as f64) * 0.07;
                let phase_shift = if tb.duration > 1.0 {
                    (0.18 + (d.round as f64 * 0.06)) / tb.duration
                } else {
                    0.0
                };
                set(
                    &self.registry,
                    "[Channel2]",
                    "playposition",
                    (base_pos + phase_shift).clamp(0.10, 0.72),
                );
                set(&self.registry, "[Channel2]", "play", 1.0);
                d.beat_locked_since = None;
            }
            DrillKind::PhraseDrop => {
                let (_, dur_a, target_beat, start_sec) = pick_phrase_target(ta, d.round);
                set(&self.registry, "[Channel1]", "volume", 1.0);
                set(&self.registry, "[Channel2]", "volume", 0.75);
                set(&self.registry, "[Channel2]", "pfl", 0.0);
                set(&self.registry, "[Channel2]", "play", 0.0);
                set(&self.registry, "[Channel2]", "sync_enabled", 1.0);
                let cue_b = if tb.duration > 1.0 {
                    (tb.first_beat / tb.duration).clamp(0.0, 0.5)
                } else {
                    0.0
                };
                set(&self.registry, "[Channel2]", "playposition", cue_b);
                set(&self.registry, "[Channel1]", "playposition", start_sec / dur_a);
                set(&self.registry, "[Channel1]", "play", 1.0);
                d.target_phrase_beat = target_beat;
                d.prev_play_b = false;
            }
            DrillKind::BassSwapReflex => {
                let (_, dur_a, target_beat, start_sec) = pick_phrase_target(ta, d.round);
                let grid_b = if tb.grid.is_empty() {
                    BeatGrid::constant(tb.bpm.max(120.0), tb.first_beat)
                } else {
                    tb.grid.clone()
                };
                let dur_b = tb.duration.max(60.0);
                let start_b = grid_b.seconds_at(20.0).clamp(0.0, dur_b * 0.75);
                set(&self.registry, "[Channel1]", "volume", 1.0);
                set(&self.registry, "[Channel2]", "volume", 1.0);
                set(&self.registry, EQ_A, "parameter1", 1.0);
                set(&self.registry, EQ_B, "parameter1", 0.0);
                set(&self.registry, "[Channel2]", "sync_enabled", 1.0);
                set(&self.registry, "[Channel1]", "playposition", start_sec / dur_a);
                set(&self.registry, "[Channel2]", "playposition", start_b / dur_b);
                set(&self.registry, "[Channel1]", "play", 1.0);
                set(&self.registry, "[Channel2]", "play", 1.0);
                d.target_phrase_beat = target_beat;
                d.swap_clash_s = 0.0;
                d.swap_hole_s = 0.0;
                d.swap_last_poll = Instant::now();
            }
            DrillKind::EarDirection => {
                // Gradually harder offsets across 8 rounds (±3.4% down to ±1.1%)
                const MAGS: [f64; 8] = [0.034, 0.030, 0.026, 0.022, 0.019, 0.016, 0.013, 0.011];
                const SIGNS: [f64; 8] = [1.0, -1.0, -1.0, 1.0, 1.0, -1.0, 1.0, -1.0];
                let idx = d.round % 8;
                let sign = if d.attempt % 2 == 0 {
                    SIGNS[idx]
                } else {
                    -SIGNS[idx]
                };
                let target_pct = MAGS[idx] * sign;
                let bpm_a = ta.bpm.max(120.0);
                let bpm_b = tb.bpm.max(120.0);
                // Desired effective speed of B so eff_bpm_b = bpm_a * (1 + target_pct)
                let desired_speed_b = (bpm_a * (1.0 + target_pct)) / bpm_b;
                let rate_range = get(&self.registry, "[Channel2]", "rateRange", 0.08).max(0.04);
                let rate_b = ((desired_speed_b - 1.0) / rate_range).clamp(-0.95, 0.95);
                let actual_pct = (((1.0 + rate_b * rate_range) * bpm_b) / bpm_a - 1.0) * 100.0;
                d.ear_b_is_faster = actual_pct >= 0.0;
                d.ear_offset_pct = actual_pct;

                let grid_a = if ta.grid.is_empty() {
                    BeatGrid::constant(bpm_a, ta.first_beat)
                } else {
                    ta.grid.clone()
                };
                let grid_b = if tb.grid.is_empty() {
                    BeatGrid::constant(bpm_b, tb.first_beat)
                } else {
                    tb.grid.clone()
                };
                let pos_a = grid_a.seconds_at(32.0 + (d.round as f64) * 16.0).clamp(0.0, ta.duration.max(60.0) * 0.7);
                let pos_b = grid_b.seconds_at(32.0 + (d.round as f64) * 16.0).clamp(0.0, tb.duration.max(60.0) * 0.7);

                set(&self.registry, "[Channel1]", "sync_enabled", 0.0);
                set(&self.registry, "[Channel2]", "sync_enabled", 0.0);
                set(&self.registry, "[Channel1]", "rate", 0.0);
                set(&self.registry, "[Channel2]", "rate", rate_b);
                set(&self.registry, "[Channel1]", "volume", 0.9);
                set(&self.registry, "[Channel2]", "volume", 0.9);
                set(&self.registry, EQ_A, "parameter1", 1.0);
                set(&self.registry, EQ_B, "parameter1", 0.4);
                set(&self.registry, "[Channel1]", "playposition", pos_a / ta.duration.max(1.0));
                set(&self.registry, "[Channel2]", "playposition", pos_b / tb.duration.max(1.0));
                set(&self.registry, "[Channel1]", "play", 1.0);
                set(&self.registry, "[Channel2]", "play", 1.0);
            }
        }
        d.round_armed = true;
        d.round_started_at = Instant::now();
        d.feedback_until = None;
        d.feedback_text.clear();
        self.show_drill_card();
    }

    fn next_step(&mut self) {
        if let Mode::RunningDrill(d) = &mut self.mode {
            match d.drill.kind {
                DrillKind::BeatmatchSpeed => d.lock_times.push(None),
                DrillKind::PhraseDrop => d.drop_errors_ms.push(None),
                DrillKind::BassSwapReflex => d.swap_reps.push(None),
                DrillKind::EarDirection => d.ear_reps.push(None),
            }
            d.round += 1;
            d.round_armed = false;
            d.feedback_until = None;
            if d.round >= d.drill.rounds {
                self.finish_drill();
            } else {
                self.show_drill_card();
            }
            return;
        }
        let should_finish = match &mut self.mode {
            Mode::Running(active) => {
                if active.step + 1 < active.lesson.steps.len() {
                    active.step += 1;
                    false
                } else {
                    true
                }
            }
            _ => return,
        };
        if should_finish {
            self.finish_and_score();
        } else {
            self.show_step();
        }
    }

    fn prev_step(&mut self) {
        if let Mode::Running(active) = &mut self.mode {
            active.step = active.step.saturating_sub(1);
            self.show_step();
        }
    }

    fn run_action(&mut self) {
        if matches!(self.mode, Mode::RunningDrill(_)) {
            self.finish_drill();
            return;
        }
        let act = match &self.mode {
            Mode::Running(active) => active.lesson.steps[active.step].action.map(|(_, a)| a),
            _ => None,
        };
        match act {
            Some(CoachAction::LoadLessonTrack { deck, slot }) => {
                if let Mode::Running(active) = &self.mode {
                    if let Some(t) = active.tracks.get(slot) {
                        self.engine.load_track(deck, t.clone());
                    }
                }
            }
            Some(CoachAction::ShowFxBar) => {
                if let Some(app) = self.app.upgrade() {
                    app.set_fx_bar_visible(true);
                }
            }
            Some(CoachAction::ShowStemsMode) => {
                if let Some(app) = self.app.upgrade() {
                    app.global::<MixerMode>().set_mode(1);
                }
                if let Some(c) = self.registry.get("[Mixer]", "knob_mode") {
                    c.set(1.0);
                }
                if let Some(c) = self.registry.get("[Channel1]", "pad_panel") {
                    c.set(4.0);
                }
                if let Some(c) = self.registry.get("[Channel2]", "pad_panel") {
                    c.set(4.0);
                }
            }
            Some(CoachAction::SeekNearEnd { deck, seconds_left }) => {
                let g = format!("[Channel{}]", deck + 1);
                let dur = self
                    .registry
                    .get(&g, "duration")
                    .map(|c| c.get())
                    .unwrap_or(0.0);
                if dur > seconds_left + 10.0 {
                    let pos = ((dur - seconds_left) / dur).clamp(0.15, 0.92);
                    if let Some(c) = self.registry.get(&g, "playposition") {
                        c.set(pos);
                    }
                }
            }
            Some(CoachAction::FinishNow) => self.finish_and_score(),
            None => {}
        }
    }

    fn finish_and_score(&mut self) {
        let Mode::Running(mut active) = std::mem::replace(&mut self.mode, Mode::Off) else {
            return;
        };
        if let Some(layout_before) = active.layout_before {
            if let Some(c) = self.registry.get("[Skin]", "layout") {
                c.set(layout_before as f64);
            }
        }
        let recorded = active
            .recording
            .take()
            .map(|cr| self.stop_coach_recording(cr));

        let mut report = evaluate(&active.samples, active.lesson);
        let replay = match (recorded, report.best_span_t) {
            (Some((file, rec_start)), Some((t0, t1))) if file.is_file() => {
                // Convert sample time (relative to active.started_at) into recording time.
                let delta = if rec_start >= active.started_at {
                    rec_start.duration_since(active.started_at).as_secs_f64()
                } else {
                    -(active.started_at.duration_since(rec_start).as_secs_f64())
                };
                let from_secs = (t0 - delta - 2.0).max(0.0);
                let duration_secs = ((t1 - t0) + 4.0).clamp(4.0, 90.0);
                Some(ReplayClip {
                    file,
                    from_secs,
                    duration_secs,
                })
            }
            _ => None,
        };

        let title = if active.lesson.number == 0 {
            active.lesson.title.to_string()
        } else {
            format!("{}. {}", active.lesson.number, active.lesson.title)
        };
        if report.overall > 0 {
            report.new_best = save_best_score(active.lesson.id, report.overall);
            record_attempt(active.lesson.id, &title, report.overall);
        }
        let subtitle = if active.lesson.number == 0 && report.transition_count > 1 {
            if active.blind {
                format!("Live Set · {} transitions · Blind Mode Revealed!", report.transition_count)
            } else {
                format!("Live Set · {} transitions scored", report.transition_count)
            }
        } else if active.blind {
            "Blind Beatmatch Mode — Accuracy Revealed!".into()
        } else {
            String::new()
        };
        let (last, has_next, can_new_tracks) = match active.lesson_idx {
            Some(idx) => (
                LastSession::Lesson {
                    idx,
                    attempt: active.attempt,
                },
                idx + 1 < LESSONS.len(),
                true,
            ),
            None => (LastSession::FreeMix, false, false),
        };
        self.present_report(title, subtitle, report, last, has_next, can_new_tracks, replay);
    }

    fn finish_drill(&mut self) {
        let Mode::RunningDrill(d) = std::mem::replace(&mut self.mode, Mode::Off) else {
            return;
        };
        if let Some(c) = self.registry.get("[Skin]", "layout") {
            c.set(d.layout_before as f64);
        }
        if let Some(c) = self.registry.get("[Channel1]", "play") {
            c.set(0.0);
        }
        if let Some(c) = self.registry.get("[Channel2]", "play") {
            c.set(0.0);
        }
        let mut report = match d.drill.kind {
            DrillKind::BeatmatchSpeed => {
                let mut times = d.lock_times;
                while times.len() < d.drill.rounds {
                    times.push(None);
                }
                score_beatmatch_drill(&times, d.sync_used)
            }
            DrillKind::PhraseDrop => {
                let mut errs = d.drop_errors_ms;
                while errs.len() < d.drill.rounds {
                    errs.push(None);
                }
                score_phrase_drill(&errs)
            }
            DrillKind::BassSwapReflex => {
                let mut reps = d.swap_reps;
                while reps.len() < d.drill.rounds {
                    reps.push(None);
                }
                score_bass_swap_drill(&reps)
            }
            DrillKind::EarDirection => {
                let mut reps = d.ear_reps;
                while reps.len() < d.drill.rounds {
                    reps.push(None);
                }
                score_ear_drill(&reps)
            }
        };
        if report.overall > 0 {
            report.new_best = save_best_score(d.drill.id, report.overall);
            record_attempt(d.drill.id, d.drill.title, report.overall);
        }
        let subtitle = if d.blind {
            format!("Blind Mode · {} rounds", d.drill.rounds)
        } else {
            format!("{} rounds", d.drill.rounds)
        };
        self.present_report(
            d.drill.title.into(),
            subtitle,
            report,
            LastSession::Drill {
                idx: d.drill_idx,
                attempt: d.attempt,
            },
            false,
            true,
            None,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn present_report(
        &mut self,
        title: String,
        subtitle: String,
        report: CoachReport,
        last: LastSession,
        has_next: bool,
        can_new_tracks: bool,
        replay: Option<ReplayClip>,
    ) {
        let has_replay = replay.is_some();
        self.mode = Mode::Result {
            last,
            replay,
            replaying_since: None,
            replay_offset_secs: 0.0,
            timeline: report.timeline.clone(),
        };
        let Some(app) = self.app.upgrade() else {
            return;
        };
        app.global::<TourUi>().set_mode(0);
        let g = app.global::<CoachUi>();
        g.set_res_replay_pos(-1.0);
        g.set_res_selected_bin(-1);
        g.set_res_bin_callout(SharedString::new());
        g.set_res_title(title.into());
        g.set_res_subtitle(subtitle.into());
        g.set_res_score(report.overall as i32);
        g.set_res_grade(report.grade.into());
        g.set_res_new_best(report.new_best);
        g.set_res_has_next(has_next);
        g.set_res_can_new_tracks(can_new_tracks);
        g.set_res_has_replay(has_replay);
        g.set_res_replaying(false);
        let rows: Vec<CoachMetricRow> = report
            .metrics
            .iter()
            .map(|m| CoachMetricRow {
                label: m.label.into(),
                score: m.score as i32,
                detail: m.detail.clone().into(),
            })
            .collect();
        g.set_res_metrics(ModelRc::new(VecModel::from(rows)));
        let tl: Vec<CoachTimelineBin> = report
            .timeline
            .iter()
            .map(|p| CoachTimelineBin {
                out_bass: p.out_bass,
                in_bass: p.in_bass,
                beat_norm: p.beat_norm,
                clash: p.clash,
            })
            .collect();
        g.set_res_timeline(ModelRc::new(VecModel::from(tl)));
        let tips: Vec<SharedString> = report.tips.into_iter().map(SharedString::from).collect();
        g.set_res_tips(ModelRc::new(VecModel::from(tips)));
        g.set_mode(3);
    }

    fn retry(&mut self, new_tracks: bool) {
        let last = match self.mode {
            Mode::Result { last, .. } => last,
            _ => return,
        };
        self.stop_replay_and_recording();
        match last {
            LastSession::Lesson { idx, attempt } => {
                self.start_lesson(idx, if new_tracks { attempt + 1 } else { attempt });
            }
            LastSession::FreeMix => self.start_free_mix(),
            LastSession::Drill { idx, attempt } => {
                self.start_drill(idx, if new_tracks { attempt + 1 } else { attempt });
            }
        }
    }

    fn next_lesson(&mut self) {
        let idx = match self.mode {
            Mode::Result {
                last: LastSession::Lesson { idx, .. },
                ..
            } => idx,
            _ => return,
        };
        self.stop_replay_and_recording();
        self.open_briefing(PreflightTarget::Lesson {
            idx: (idx + 1).min(LESSONS.len() - 1),
            attempt: 0,
        });
    }

    fn restore_layout(&mut self) {
        let before = match &self.mode {
            Mode::Preflight(pf) => Some(pf.layout_before),
            Mode::Running(active) => active.layout_before,
            Mode::RunningDrill(d) => Some(d.layout_before),
            _ => None,
        };
        if let Some(layout_before) = before {
            if let Some(c) = self.registry.get("[Skin]", "layout") {
                c.set(layout_before as f64);
            }
        }
    }

    pub fn close(&mut self) {
        self.stop_replay_and_recording();
        self.restore_layout();
        self.mode = Mode::Off;
        if let Some(app) = self.app.upgrade() {
            let t = app.global::<TourUi>();
            t.set_target_guide(-1.0);
            if t.get_mode() == 3 {
                t.set_mode(0);
            }
            let g = app.global::<CoachUi>();
            g.set_is_preflight(false);
            g.set_mode(0);
        }
    }

    /// Called every frame from main.rs.
    pub fn poll(&mut self) {
        match &self.mode {
            Mode::Preflight(_) => self.poll_preflight(),
            Mode::Running(_) => self.poll_lesson(),
            Mode::RunningDrill(_) => self.poll_drill(),
            Mode::Result {
                replay: Some(clip),
                replaying_since: Some(since),
                replay_offset_secs,
                ..
            } => {
                let elapsed = replay_offset_secs + since.elapsed().as_secs_f64();
                if elapsed >= clip.duration_secs {
                    self.toggle_replay();
                } else if clip.duration_secs > 0.0 {
                    if let Some(app) = self.app.upgrade() {
                        app.global::<CoachUi>()
                            .set_res_replay_pos((elapsed / clip.duration_secs).clamp(0.0, 1.0) as f32);
                    }
                }
            }
            _ => {}
        }
    }

    fn poll_lesson(&mut self) {
        let now = Instant::now();
        let tracks_now = self.engine.loaded_tracks().read().unwrap().clone();
        let snap = self.capture_sample(now, &tracks_now);
        let app = self.app.upgrade();
        let registry = self.registry.clone();

        let advance = {
            let Mode::Running(active) = &mut self.mode else {
                return;
            };
            let step = &active.lesson.steps[active.step];

            if step.record && now.duration_since(active.last_sample) >= SAMPLE_DT {
                active.last_sample = now;
                let mut s = snap.clone();
                s.t = now.duration_since(active.started_at).as_secs_f64();
                for d in 0..2 {
                    if !active.prev_scratch[d] && s.decks[d].scratch_enabled {
                        active.scratch_strokes += 1;
                    }
                    active.prev_scratch[d] = s.decks[d].scratch_enabled;
                }
                active.samples.push(s);

                // In Live Set Coach (Free Mix), auto-score every finished transition live!
                if active.lesson_idx.is_none() {
                    let spans = find_transitions(&active.samples);
                    if spans.len() > active.live_scored_count {
                        let cur_t = active.samples.last().map(|x| x.t).unwrap_or(0.0);
                        for idx in active.live_scored_count..spans.len() {
                            let sp = &spans[idx];
                            if !snap.heard(sp.out_deck)
                                && cur_t - active.samples[sp.end_idx].t >= 1.2
                            {
                                let (sc, _, _, _) = score_transition(
                                    &active.samples,
                                    sp,
                                    active.lesson,
                                    idx + 1,
                                );
                                active.live_badges.push(format!("T{}: {sc}", idx + 1));
                                active.live_scored_count = idx + 1;
                                if let Some(app) = &app {
                                    app.global::<CoachUi>().set_live_set_scores(ModelRc::new(
                                        VecModel::from(
                                            active
                                                .live_badges
                                                .iter()
                                                .cloned()
                                                .map(SharedString::from)
                                                .collect::<Vec<_>>(),
                                        ),
                                    ));
                                }
                            } else {
                                break;
                            }
                        }
                    }
                }
            }

            if step.live_hud {
                if let Some(app) = &app {
                    update_live_hud(app, &snap, active, now);
                }
            }

            match active.done_at {
                Some(t) if t.elapsed() >= DONE_PAUSE => true,
                Some(_) => false,
                None => {
                    if wait_met(
                        &step.wait,
                        &registry,
                        &active.loaded,
                        &tracks_now,
                        app.as_ref(),
                        &active.samples,
                        &snap,
                        active.beat_locked_since,
                        active.scratch_strokes,
                    ) {
                        active.done_at = Some(now);
                        if let Some(app) = &app {
                            app.global::<TourUi>().set_done(true);
                            app.global::<CoachUi>().set_step_done(true);
                        }
                    }
                    false
                }
            }
        };

        if advance {
            self.next_step();
        }
    }

    fn poll_drill(&mut self) {
        let now = Instant::now();
        let tracks_now = self.engine.loaded_tracks().read().unwrap().clone();

        let need_arm = matches!(&self.mode, Mode::RunningDrill(d) if !d.round_armed);
        if need_arm {
            self.arm_drill_round(&tracks_now);
            return;
        }

        let snap = self.capture_sample(now, &tracks_now);
        let app = self.app.upgrade();

        let mut finish_now = false;
        let mut need_next_card = false;

        if let Mode::RunningDrill(d) = &mut self.mode {
            if let Some(until) = d.feedback_until {
                if let Some(app) = &app {
                    app.global::<CoachUi>()
                        .set_hud_drill_status(d.feedback_text.clone().into());
                }
                if now >= until {
                    d.round += 1;
                    d.round_armed = false;
                    d.feedback_until = None;
                    if d.round >= d.drill.rounds {
                        finish_now = true;
                    } else {
                        need_next_card = true;
                    }
                }
            } else {
                let (tempo_ok, beat_ok) =
                    update_drill_hud(app.as_ref(), &snap, d.blind, d.drill.kind, d.sync_used);

                match d.drill.kind {
                    DrillKind::BeatmatchSpeed => {
                        if snap.decks[0].sync_enabled
                            || snap.decks[1].sync_enabled
                            || snap.decks[0].beatsync
                            || snap.decks[1].beatsync
                        {
                            d.sync_used = true;
                        }
                        let elapsed = now.duration_since(d.round_started_at).as_secs_f64();
                        if tempo_ok && beat_ok {
                            if d.beat_locked_since.is_none() {
                                d.beat_locked_since = Some(now);
                            }
                        } else {
                            d.beat_locked_since = None;
                        }
                        let hold = d
                            .beat_locked_since
                            .map(|t| t.elapsed().as_secs_f64())
                            .unwrap_or(0.0);
                        if let Some(app) = &app {
                            let status = if hold > 0.1 && !d.blind {
                                format!(
                                    "Round {}/{} · Locking… {:.1}/1.8 s ({elapsed:.1} s)",
                                    d.round + 1,
                                    d.drill.rounds,
                                    hold.min(1.8)
                                )
                            } else {
                                format!(
                                    "Round {}/{} · Timer: {elapsed:.1} s",
                                    d.round + 1,
                                    d.drill.rounds
                                )
                            };
                            app.global::<CoachUi>().set_hud_drill_status(status.into());
                        }
                        if hold >= 1.8 {
                            d.lock_times.push(Some(elapsed));
                            d.feedback_text = format!(
                                "✓ Round {}/{} locked in {elapsed:.1} s!",
                                d.round + 1,
                                d.drill.rounds
                            );
                            d.feedback_until = Some(now + DRILL_FEEDBACK_PAUSE);
                            if let Some(app) = &app {
                                app.global::<TourUi>().set_done(true);
                                app.global::<CoachUi>().set_step_done(true);
                            }
                        }
                    }
                    DrillKind::PhraseDrop => {
                        let play_b = snap.decks[1].playing;
                        let armed_age = now.duration_since(d.round_started_at).as_secs_f64();
                        if let Some(app) = &app {
                            let beats_left = snap.decks[0]
                                .beat_at(snap.decks[0].seconds)
                                .map(|b| d.target_phrase_beat - b)
                                .unwrap_or(12.0);
                            let status = if beats_left > 0.25 {
                                format!(
                                    "Rep {}/{} · Drop on Bar 1 in {:.1} beats",
                                    d.round + 1,
                                    d.drill.rounds,
                                    beats_left
                                )
                            } else {
                                format!("Rep {}/{} · DROP NOW!", d.round + 1, d.drill.rounds)
                            };
                            app.global::<CoachUi>().set_hud_drill_status(status.into());
                        }
                        if armed_age >= 0.35 && !d.prev_play_b && play_b {
                            let err_ms = if let (Some(ba), Some(eb)) = (
                                snap.decks[0].beat_at(snap.decks[0].seconds),
                                snap.decks[0].eff_bpm(),
                            ) {
                                let raw = ba - d.target_phrase_beat;
                                let err_beats = if raw.abs() <= 16.0 {
                                    raw
                                } else {
                                    wrap(ba, 32.0)
                                };
                                err_beats * 60_000.0 / eb
                            } else {
                                0.0
                            };
                            d.drop_errors_ms.push(Some(err_ms));
                            let tag = if err_ms.abs() <= 25.0 {
                                "spot on!"
                            } else if err_ms.abs() <= 55.0 {
                                "tight"
                            } else if err_ms < 0.0 {
                                "early"
                            } else {
                                "late"
                            };
                            d.feedback_text = format!(
                                "✓ Rep {}/{}: {err_ms:+.0} ms ({tag})",
                                d.round + 1,
                                d.drill.rounds
                            );
                            d.feedback_until = Some(now + DRILL_FEEDBACK_PAUSE);
                            if let Some(app) = &app {
                                app.global::<TourUi>().set_done(true);
                                app.global::<CoachUi>().set_step_done(true);
                            }
                        }
                        d.prev_play_b = play_b;
                    }
                    DrillKind::BassSwapReflex => {
                        let dt = now
                            .duration_since(d.swap_last_poll)
                            .as_secs_f64()
                            .clamp(0.0, 0.2);
                        d.swap_last_poll = now;
                        let low_a = snap.decks[0].eq_gain(0);
                        let low_b = snap.decks[1].eq_gain(0);
                        if low_a > BASS_ON && low_b > BASS_ON {
                            d.swap_clash_s += dt;
                        } else if low_a < 0.25 && low_b < 0.25 {
                            d.swap_hole_s += dt;
                        }
                        if let Some(app) = &app {
                            let beats_left = snap.decks[0]
                                .beat_at(snap.decks[0].seconds)
                                .map(|b| d.target_phrase_beat - b)
                                .unwrap_or(12.0);
                            let status = if beats_left > 0.25 {
                                format!(
                                    "Rep {}/{} · Swap bass on Bar 1 in {:.1} beats",
                                    d.round + 1,
                                    d.drill.rounds,
                                    beats_left
                                )
                            } else {
                                format!("Rep {}/{} · SWAP NOW!", d.round + 1, d.drill.rounds)
                            };
                            app.global::<CoachUi>().set_hud_drill_status(status.into());
                        }
                        let armed_age = now.duration_since(d.round_started_at).as_secs_f64();
                        if armed_age >= 0.4 && low_a < 0.35 && low_b > 0.72 {
                            let timing_err_ms = if let (Some(ba), Some(eb)) = (
                                snap.decks[0].beat_at(snap.decks[0].seconds),
                                snap.decks[0].eff_bpm(),
                            ) {
                                let raw = ba - d.target_phrase_beat;
                                let err_beats = if raw.abs() <= 16.0 {
                                    raw
                                } else {
                                    wrap(ba, 32.0)
                                };
                                err_beats * 60_000.0 / eb
                            } else {
                                0.0
                            };
                            let rep = BassSwapRep {
                                timing_err_ms,
                                clash_s: d.swap_clash_s,
                                hole_s: d.swap_hole_s,
                            };
                            d.swap_reps.push(Some(rep));
                            d.feedback_text = format!(
                                "✓ Rep {}/{}: {timing_err_ms:+.0} ms · {:.2}s clash · {:.2}s gap",
                                d.round + 1,
                                d.drill.rounds,
                                rep.clash_s,
                                rep.hole_s
                            );
                            d.feedback_until = Some(now + DRILL_FEEDBACK_PAUSE);
                            if let Some(app) = &app {
                                app.global::<TourUi>().set_done(true);
                                app.global::<CoachUi>().set_step_done(true);
                            }
                        }
                    }
                    DrillKind::EarDirection => {
                        let elapsed = now.duration_since(d.round_started_at).as_secs_f64();
                        if let Some(app) = &app {
                            app.global::<CoachUi>().set_hud_drill_status(
                                format!(
                                    "Round {}/{} · Listen closely… ({elapsed:.1} s)",
                                    d.round + 1,
                                    d.drill.rounds
                                )
                                .into(),
                            );
                        }
                    }
                }
            }
        }

        if finish_now {
            self.finish_drill();
        } else if need_next_card {
            self.show_drill_card();
        }
    }

    fn capture_sample(&self, now: Instant, tracks: &[Option<Arc<Track>>; NUM_DECKS]) -> Sample {
        let get = |g: &str, k: &str, def: f64| self.registry.get(g, k).map_or(def, |c| c.get());
        let deck = |d: usize| -> DeckSnap {
            let g = format!("[Channel{}]", d + 1);
            let eqg = format!("[EqualizerRack1_{g}_Effect1]");
            let qg = format!("[QuickEffectRack1_{g}]");
            let (seconds, speed) = self.visual.position(d, now);
            let mut hotcue_active = [false; 8];
            for k in 0..8 {
                hotcue_active[k] = get(&g, &format!("hotcue_{}_activate", k + 1), 0.0) > 0.5;
            }
            let fx_on = (1..=4).any(|u| {
                let ug = format!("[EffectRack1_EffectUnit{u}]");
                let routed = get(&ug, &format!("group_{g}_enable"), 0.0) > 0.5;
                let any_slot = (1..=3).any(|s| {
                    get(
                        &format!("[EffectRack1_EffectUnit{u}_Effect{s}]"),
                        "enabled",
                        0.0,
                    ) > 0.5
                });
                routed && any_slot
            });
            let mut stem_muted = [false; 4];
            let mut stem_vol = [1.0; 4];
            for s in 0..4 {
                let sg = format!("[Channel{}_Stem{}]", d + 1, s + 1);
                stem_muted[s] = get(&sg, "mute", 0.0) > 0.5;
                stem_vol[s] = get(&sg, "volume", 1.0);
            }
            let (track_key, grid, fallback_bpm) = match &tracks[d] {
                Some(t) => (
                    t.key.clone(),
                    if t.grid.is_empty() {
                        (t.bpm > 0.0).then(|| BeatGrid::constant(t.bpm, t.first_beat))
                    } else {
                        Some(t.grid.clone())
                    },
                    t.bpm,
                ),
                None => (String::new(), None, 0.0),
            };
            DeckSnap {
                playing: get(&g, "play", 0.0) > 0.5,
                seconds,
                speed,
                volume: get(&g, "volume", 1.0),
                pregain: get(&g, "pregain", 1.0),
                orientation: get(&g, "orientation", if d % 2 == 0 { 0.0 } else { 2.0 }),
                eq: [
                    get(&eqg, "parameter1", 1.0),
                    get(&eqg, "parameter2", 1.0),
                    get(&eqg, "parameter3", 1.0),
                ],
                eq_kill: [
                    get(&eqg, "button_parameter1", 0.0) > 0.5,
                    get(&eqg, "button_parameter2", 0.0) > 0.5,
                    get(&eqg, "button_parameter3", 0.0) > 0.5,
                ],
                filter: get(&qg, "super1", 0.5),
                sync_enabled: get(&g, "sync_enabled", 0.0) > 0.5,
                beatsync: get(&g, "beatsync", 0.0) > 0.5,
                keylock: get(&g, "keylock", 0.0) > 0.5,
                loop_enabled: get(&g, "loop_enabled", 0.0) > 0.5,
                loop_start: get(&g, "loop_start_position", 0.0),
                loop_end: get(&g, "loop_end_position", 0.0),
                hotcue_active,
                scratch_enabled: get(&g, "scratch2_enable", 0.0) > 0.5,
                fx_on,
                stem_muted,
                stem_vol,
                track_key,
                grid,
                fallback_bpm,
            }
        };
        Sample {
            t: 0.0,
            decks: [deck(0), deck(1)],
            crossfader: get("[Master]", "crossfader", 0.0),
            xfader_enabled: get("[Mixer]", "crossfader_enabled", 1.0) > 0.5,
            xfader_shape: get("[Mixer Profile]", "xFaderShape", 0.0) as u8,
            xfader_cut_in: get("[Mixer Profile]", "xFaderCutIn", 0.02),
            xfader_reverse: get("[Mixer Profile]", "xFaderReverse", 0.0) > 0.5,
        }
    }
}

fn make_history_row(title: String, scores: &[u32]) -> CoachHistoryRow {
    let attempts = scores.len() as i32;
    let best = scores.iter().copied().max().unwrap_or(0) as i32;
    let last = scores.last().copied().unwrap_or(0) as i32;
    let avg = if scores.is_empty() {
        0
    } else {
        (scores.iter().map(|&s| s as f64).sum::<f64>() / scores.len() as f64).round() as i32
    };
    let tail_start = scores.len().saturating_sub(10);
    let spark: Vec<i32> = scores[tail_start..].iter().map(|&s| s as i32).collect();
    CoachHistoryRow {
        title: title.into(),
        attempts,
        best,
        last,
        avg,
        spark: ModelRc::new(VecModel::from(spark)),
    }
}

fn compute_tempo_beat(snap: &Sample) -> (String, bool, String, f32, bool) {
    let mut tempo_text = String::from("Tempo: —");
    let mut tempo_ok = false;
    let mut beat_text = String::from("Beats: start both decks");
    let mut beat_norm: f32 = 0.0;
    let mut beat_ok = false;

    if let (Some(ba), Some(bb)) = (snap.decks[0].eff_bpm(), snap.decks[1].eff_bpm()) {
        let r = [1.0, 2.0, 0.5]
            .into_iter()
            .min_by(|a, b| (bb * a / ba - 1.0).abs().total_cmp(&(bb * b / ba - 1.0).abs()))
            .unwrap_or(1.0);
        let pct = (bb * r / ba - 1.0) * 100.0;
        tempo_ok = pct.abs() <= 0.35;
        tempo_text = format!("Tempo: {pct:+.1}%");

        if let (Some(bta), Some(btb)) = (
            snap.decks[0].beat_at(snap.decks[0].seconds),
            snap.decks[1].beat_at(snap.decks[1].seconds),
        ) {
            let ms = wrap(btb * r - bta, 1.0) * 60_000.0 / ba;
            beat_ok = ms.abs() <= 18.0;
            beat_norm = (ms / 60.0).clamp(-1.0, 1.0) as f32;
            beat_text = if beat_ok {
                format!("✓ Beats locked ({:.0} ms)", ms.abs())
            } else if ms > 0.0 {
                format!("Nudge B backward (−{:.0} ms)", ms)
            } else {
                format!("Nudge B forward (+{:.0} ms)", ms.abs())
            };
        }
    }
    (tempo_text, tempo_ok, beat_text, beat_norm, beat_ok)
}

/// Returns `(phrase_text, phrase_soon, bar, beat, countdown)` where:
/// - `bar` is `1..=8` (0 if stopped) and `beat` is `1..=4` (0 if stopped)
/// - `countdown` is `4..=1` during Bar 8 Beat 1..4, `-1` during Bar 1 Beat 1, else `0`.
fn compute_phrase_countdown(snap: &Sample) -> (String, bool, i32, i32, i32) {
    let ref_d = if snap.decks[0].playing { 0 } else { 1 };
    if !snap.decks[ref_d].playing {
        return ("Phrase: —".into(), false, 0, 0, 0);
    }
    if let Some(b) = snap.decks[ref_d].beat_at(snap.decks[ref_d].seconds) {
        let bi = b.floor() as i64;
        let bar = bi.div_euclid(4).rem_euclid(8) + 1;
        let beat = bi.rem_euclid(4) + 1;
        let countdown = if bar == 8 {
            (5 - beat) as i32
        } else if bar == 1 && beat == 1 && bi >= 4 {
            -1
        } else {
            0
        };
        (
            format!("Phrase: Bar {bar}/8 · Beat {beat}"),
            bar == 8,
            bar as i32,
            beat as i32,
            countdown,
        )
    } else {
        ("Phrase: —".into(), false, 0, 0, 0)
    }
}

fn update_live_hud(app: &AppWindow, snap: &Sample, active: &mut ActiveLesson, now: Instant) {
    let g = app.global::<CoachUi>();
    let (tempo_text, tempo_ok, beat_text, beat_norm, beat_ok) = compute_tempo_beat(snap);

    if tempo_ok && beat_ok {
        if active.beat_locked_since.is_none() {
            active.beat_locked_since = Some(now);
        }
    } else {
        active.beat_locked_since = None;
    }

    let (phrase_text, phrase_soon, bar, beat_in_bar, countdown) = compute_phrase_countdown(snap);
    let bass_clash = snap.deck_low(0) > BASS_ON && snap.deck_low(1) > BASS_ON;
    let sync_warn = active.lesson.no_sync
        && (snap.decks[0].sync_enabled
            || snap.decks[1].sync_enabled
            || active.samples.iter().any(|s| {
                s.decks[0].sync_enabled
                    || s.decks[1].sync_enabled
                    || s.decks[0].beatsync
                    || s.decks[1].beatsync
            }));

    g.set_hud_blind(active.blind);
    g.set_hud_tempo(tempo_text.into());
    g.set_hud_tempo_ok(tempo_ok);
    g.set_hud_beat(beat_text.into());
    g.set_hud_beat_norm(beat_norm);
    g.set_hud_beat_ok(beat_ok);
    g.set_hud_phrase(phrase_text.into());
    g.set_hud_phrase_soon(phrase_soon);
    g.set_hud_bar(bar);
    g.set_hud_beat_in_bar(beat_in_bar);
    g.set_hud_countdown(countdown);
    g.set_hud_bass_clash(bass_clash);
    g.set_hud_sync_warn(sync_warn);
    g.set_hud_strokes(active.scratch_strokes as i32);
}

fn update_drill_hud(
    app: Option<&AppWindow>,
    snap: &Sample,
    blind: bool,
    kind: DrillKind,
    sync_used: bool,
) -> (bool, bool) {
    let (tempo_text, tempo_ok, beat_text, beat_norm, beat_ok) = compute_tempo_beat(snap);
    let (phrase_text, phrase_soon, bar, beat_in_bar, countdown) = compute_phrase_countdown(snap);
    if let Some(app) = app {
        let g = app.global::<CoachUi>();
        g.set_hud_blind(blind);
        g.set_hud_tempo(tempo_text.into());
        g.set_hud_tempo_ok(tempo_ok);
        g.set_hud_beat(beat_text.into());
        g.set_hud_beat_norm(beat_norm);
        g.set_hud_beat_ok(beat_ok);
        g.set_hud_phrase(phrase_text.into());
        g.set_hud_phrase_soon(phrase_soon);
        g.set_hud_bar(bar);
        g.set_hud_beat_in_bar(beat_in_bar);
        g.set_hud_countdown(if matches!(kind, DrillKind::PhraseDrop | DrillKind::BassSwapReflex) {
            countdown
        } else {
            0
        });
        g.set_hud_bass_clash(
            kind == DrillKind::BassSwapReflex
                && snap.decks[0].eq_gain(0) > BASS_ON
                && snap.decks[1].eq_gain(0) > BASS_ON,
        );
        g.set_hud_sync_warn(kind == DrillKind::BeatmatchSpeed && sync_used);
    }
    (tempo_ok, beat_ok)
}

#[allow(clippy::too_many_arguments)]
fn wait_met(
    wait: &CoachWait,
    registry: &ControlRegistry,
    before: &[Option<Arc<Track>>],
    now: &[Option<Arc<Track>>],
    app: Option<&AppWindow>,
    samples: &[Sample],
    snap: &Sample,
    beat_locked_since: Option<Instant>,
    scratch_strokes: usize,
) -> bool {
    match *wait {
        CoachWait::Above(g, k, lvl) => registry.get(g, k).is_some_and(|c| c.get() > lvl),
        CoachWait::Below(g, k, lvl) => registry.get(g, k).is_some_and(|c| c.get() < lvl),
        CoachWait::Loaded(d) => match (
            before.get(d).cloned().flatten(),
            now.get(d).cloned().flatten(),
        ) {
            (_, None) => false,
            (None, Some(_)) => true,
            (Some(a), Some(b)) => !Arc::ptr_eq(&a, &b),
        },
        CoachWait::BeatLocked { hold_secs } => {
            beat_locked_since.is_some_and(|t| t.elapsed().as_secs_f64() >= hold_secs)
        }
        CoachWait::TransitionComplete { need } => {
            let spans = find_transitions(samples);
            if spans.len() < need {
                return false;
            }
            let last = &spans[need - 1];
            samples
                .last()
                .is_some_and(|s| !s.heard(last.out_deck) && s.t - samples[last.start_idx].t >= 4.0)
        }
        CoachWait::Both(a, b) => {
            wait_met(
                a,
                registry,
                before,
                now,
                app,
                samples,
                snap,
                beat_locked_since,
                scratch_strokes,
            ) && wait_met(
                b,
                registry,
                before,
                now,
                app,
                samples,
                snap,
                beat_locked_since,
                scratch_strokes,
            )
        }
        CoachWait::Either(a, b) => {
            wait_met(
                a,
                registry,
                before,
                now,
                app,
                samples,
                snap,
                beat_locked_since,
                scratch_strokes,
            ) || wait_met(
                b,
                registry,
                before,
                now,
                app,
                samples,
                snap,
                beat_locked_since,
                scratch_strokes,
            )
        }
        CoachWait::FxBarVisible => app.is_some_and(|a| a.get_fx_bar_visible()),
        CoachWait::ScratchStrokes(n) => scratch_strokes >= n,
        CoachWait::StemsModeActive => {
            registry
                .get("[Mixer]", "knob_mode")
                .is_some_and(|c| c.get() > 0.5)
                || registry
                    .get("[Channel1]", "pad_panel")
                    .is_some_and(|c| (c.get() - 4.0).abs() < 0.5)
                || app.is_some_and(|a| a.global::<MixerMode>().get_mode() == 1)
        }
        CoachWait::StemIsolated(d) => snap
            .decks
            .get(d)
            .is_some_and(|dk| dk.has_non_vocal_stem_cut()),
        CoachWait::QuickCutComplete => {
            let had_a = samples.iter().any(|s| s.heard(0));
            let first_b = samples.iter().position(|s| s.heard(1));
            match (had_a, first_b, samples.last()) {
                (true, Some(ib), Some(last)) => {
                    !last.heard(0) && last.heard(1) && (last.t - samples[ib].t) >= 1.5
                }
                _ => false,
            }
        }
        CoachWait::ManualOnly => false,
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn synth_mix(
        bpm_a: f64,
        bpm_b: f64,
        speed_b: f64,
        offset_ms: f64,
        bass_clash_s: f64,
        entry_t: f64,
        sync: bool,
        key_a: &str,
        key_b: &str,
    ) -> Vec<Sample> {
        let mut out = Vec::new();
        let dt = 0.05;
        let beat_a = 60.0 / bpm_a;
        let swap = entry_t + 16.0 * beat_a;
        let end_fade = swap + 12.0 * beat_a;
        let mut t = 0.0;
        while t <= end_fade + 5.0 {
            let playing_a = t <= end_fade + 0.5;
            let playing_b = t >= entry_t;
            let vol_a = if t <= swap + 4.0 * beat_a {
                1.0
            } else if t >= end_fade {
                0.0
            } else {
                1.0 - (t - (swap + 4.0 * beat_a)) / (8.0 * beat_a)
            };
            let vol_b = if !playing_b {
                0.0
            } else if t < entry_t + 4.0 * beat_a {
                (t - entry_t) / (4.0 * beat_a)
            } else {
                1.0
            };
            let low_a = if t < swap { 1.0 } else { 0.0 };
            let low_b = if t < swap - bass_clash_s { 0.0 } else { 1.0 };
            let s_b = if playing_b {
                (t - entry_t) * speed_b - offset_ms / 1000.0
            } else {
                0.0
            };
            out.push(Sample {
                t,
                decks: [
                    DeckSnap {
                        playing: playing_a,
                        seconds: t,
                        speed: if playing_a { 1.0 } else { 0.0 },
                        volume: vol_a,
                        eq: [low_a, 1.0, 1.0],
                        track_key: key_a.into(),
                        grid: Some(BeatGrid::constant(bpm_a, 0.0)),
                        fallback_bpm: bpm_a,
                        ..Default::default()
                    },
                    DeckSnap {
                        playing: playing_b,
                        seconds: s_b.max(0.0),
                        speed: if playing_b { speed_b } else { 0.0 },
                        volume: vol_b,
                        eq: [low_b, 1.0, 1.0],
                        sync_enabled: sync && t >= entry_t - 2.0,
                        track_key: key_b.into(),
                        grid: Some(BeatGrid::constant(bpm_b, 0.0)),
                        fallback_bpm: bpm_b,
                        ..Default::default()
                    },
                ],
                crossfader: 0.0,
                xfader_enabled: false,
                xfader_shape: 0,
                xfader_cut_in: 0.02,
                xfader_reverse: false,
            });
            t += dt;
        }
        out
    }

    #[test]
    fn clean_mix_scores_high_and_builds_timeline() {
        let samples = synth_mix(120.0, 120.0, 1.0, 0.0, 0.0, 32.0, false, "8A", "8A");
        let rep = evaluate(&samples, &LESSONS[2]);
        assert!(rep.overall >= 85, "got {}: {:?}", rep.overall, rep.metrics);
        assert_eq!(rep.timeline.len(), TIMELINE_BINS);
        assert!(rep.timeline.iter().all(|b| !b.clash));
        assert!(rep.best_span_t.is_some());
    }

    #[test]
    fn catches_40ms_beat_offset() {
        let samples = synth_mix(120.0, 120.0, 1.0, 40.0, 0.0, 32.0, false, "8A", "8A");
        let rep = evaluate(&samples, &LESSONS[0]);
        let beat = rep.metrics.iter().find(|m| m.id == "beat").unwrap();
        assert!(beat.score < 50, "beat score {}", beat.score);
    }

    #[test]
    fn catches_bass_clash_sync_violation_and_marks_timeline() {
        let samples = synth_mix(120.0, 120.0, 1.0, 0.0, 6.0, 32.0, true, "8A", "8A");
        let rep = evaluate(&samples, &LESSONS[0]);
        let rules = rep.metrics.iter().find(|m| m.id == "rules").unwrap();
        assert_eq!(rules.score, 0);
        let bass = rep.metrics.iter().find(|m| m.id == "bass").unwrap();
        assert!(bass.score < 40, "bass score {}", bass.score);
        assert!(rep.timeline.iter().any(|b| b.clash));
    }

    #[test]
    fn catches_key_clash() {
        let samples = synth_mix(120.0, 120.0, 1.0, 0.0, 0.0, 32.0, false, "8A", "3B");
        let rep = evaluate(&samples, &LESSONS[7]);
        let key = rep.metrics.iter().find(|m| m.id == "key").unwrap();
        assert_eq!(key.score, 30);
    }

    #[test]
    fn camelot_wheel_works() {
        assert_eq!(camelot_compatible("8A", "8A"), Some(true));
        assert_eq!(camelot_compatible("8A", "9A"), Some(true));
        assert_eq!(camelot_compatible("12A", "1A"), Some(true));
        assert_eq!(camelot_compatible("8A", "8B"), Some(true));
        assert_eq!(camelot_compatible("8A", "3B"), Some(false));
    }

    #[test]
    fn scratch_timing_scores_on_beat_strokes() {
        let mut samples = Vec::new();
        for i in 0..200 {
            let t = i as f64 * 0.05;
            let on_beat = i % 10 == 0 && i > 0;
            samples.push(Sample {
                t,
                decks: [
                    DeckSnap {
                        playing: true,
                        seconds: t,
                        speed: 1.0,
                        volume: 1.0,
                        grid: Some(BeatGrid::constant(120.0, 0.0)),
                        fallback_bpm: 120.0,
                        ..Default::default()
                    },
                    DeckSnap {
                        playing: false,
                        scratch_enabled: on_beat,
                        volume: 1.0,
                        ..Default::default()
                    },
                ],
                crossfader: 0.0,
                xfader_enabled: false,
                xfader_shape: 0,
                xfader_cut_in: 0.02,
                xfader_reverse: false,
            });
        }
        let rep = evaluate(&samples, &LESSONS[8]);
        assert!(rep.overall >= 95, "got {}", rep.overall);
    }

    #[test]
    fn stem_vocal_isolation_scores_clean_vs_none() {
        let mut samples = synth_mix(120.0, 120.0, 1.0, 0.0, 0.0, 32.0, false, "8A", "8A");
        let rep_none = evaluate(&samples, &LESSONS[10]);
        let stem_none = rep_none.metrics.iter().find(|m| m.id == "stems").unwrap();
        assert_eq!(stem_none.score, 0);

        for s in &mut samples {
            if s.t >= 30.0 {
                s.decks[0].stem_muted = [true, true, false, false];
            }
        }
        let rep_ok = evaluate(&samples, &LESSONS[10]);
        let stem_ok = rep_ok.metrics.iter().find(|m| m.id == "stems").unwrap();
        assert_eq!(stem_ok.score, 100);
        assert!(rep_ok.overall >= 85, "got {}: {:?}", rep_ok.overall, rep_ok.metrics);
    }

    #[test]
    fn double_drop_and_16_bar_mashup_score_accurately() {
        // Double drop: 120 BPM, both full volume for 8 s with clean bass swap
        let samples = synth_mix(120.0, 120.0, 1.0, 0.0, 0.0, 32.0, false, "8A", "8A");
        let rep_dd = evaluate(&samples, &LESSONS[12]); // Lesson 13: double-drop
        let dd = rep_dd.metrics.iter().find(|m| m.id == "double_drop").unwrap();
        assert!(dd.score >= 90, "double drop score {}", dd.score);

        // 16-bar vocal mashup: hold Deck A vocal isolated over Deck B for 32 s (64 beats at 120 BPM)
        let mut mash = Vec::new();
        let mut t = 0.0_f64;
        while t <= 72.0 {
            let playing_a = t <= 65.0;
            let playing_b = t >= 32.0;
            let vol_a = if t <= 63.0 { 1.0 } else { (65.0 - t).max(0.0) / 2.0 };
            let vol_b = if playing_b { 1.0 } else { 0.0 };
            mash.push(Sample {
                t,
                decks: [
                    DeckSnap {
                        playing: playing_a,
                        seconds: t,
                        speed: if playing_a { 1.0 } else { 0.0 },
                        volume: vol_a,
                        stem_muted: if t >= 31.0 { [true, true, false, false] } else { [false; 4] },
                        track_key: "8A".into(),
                        grid: Some(BeatGrid::constant(120.0, 0.0)),
                        fallback_bpm: 120.0,
                        ..Default::default()
                    },
                    DeckSnap {
                        playing: playing_b,
                        seconds: (t - 32.0).max(0.0),
                        speed: if playing_b { 1.0 } else { 0.0 },
                        volume: vol_b,
                        track_key: "8A".into(),
                        grid: Some(BeatGrid::constant(120.0, 0.0)),
                        fallback_bpm: 120.0,
                        ..Default::default()
                    },
                ],
                crossfader: 0.0,
                xfader_enabled: false,
                xfader_shape: 0,
                xfader_cut_in: 0.02,
                xfader_reverse: false,
            });
            t += 0.05;
        }
        let rep_mash = evaluate(&mash, &LESSONS[13]); // Lesson 14: live-mashup
        let vm = rep_mash.metrics.iter().find(|m| m.id == "vocal_mashup").unwrap();
        assert!(vm.score >= 95, "vocal mashup score {}", vm.score);
        assert!(rep_mash.overall >= 88, "overall {}", rep_mash.overall);
    }

    #[test]
    fn drill_scoring_works_for_all_four_drills() {
        let fast = score_beatmatch_drill(&[Some(5.0), Some(6.0), Some(5.5), Some(7.0), Some(6.2)], false);
        assert!(fast.overall >= 95);
        let synced = score_beatmatch_drill(&[Some(4.0), Some(4.0), Some(4.0), Some(4.0), Some(4.0)], true);
        assert!(synced.overall <= 75);

        let tight = score_phrase_drill(&[Some(10.0), Some(-12.0), Some(8.0), Some(-15.0), Some(14.0)]);
        assert!(tight.overall >= 95);
        let sloppy = score_phrase_drill(&[Some(120.0), Some(-150.0), None, Some(110.0), None]);
        assert!(sloppy.overall < 40);

        let crisp_swap = score_bass_swap_drill(&[
            Some(BassSwapRep { timing_err_ms: 40.0, clash_s: 0.1, hole_s: 0.05 }),
            Some(BassSwapRep { timing_err_ms: -60.0, clash_s: 0.15, hole_s: 0.0 }),
            Some(BassSwapRep { timing_err_ms: 50.0, clash_s: 0.05, hole_s: 0.1 }),
            Some(BassSwapRep { timing_err_ms: 30.0, clash_s: 0.1, hole_s: 0.05 }),
            Some(BassSwapRep { timing_err_ms: -45.0, clash_s: 0.1, hole_s: 0.05 }),
        ]);
        assert!(crisp_swap.overall >= 95, "crisp swap {}", crisp_swap.overall);

        let good_ear = score_ear_drill(&[
            Some(EarRep { correct: true, reaction_s: 2.5 }),
            Some(EarRep { correct: true, reaction_s: 3.1 }),
            Some(EarRep { correct: true, reaction_s: 2.8 }),
            Some(EarRep { correct: true, reaction_s: 3.0 }),
        ]);
        assert!(good_ear.overall >= 98, "good ear {}", good_ear.overall);
        let bad_ear = score_ear_drill(&[
            Some(EarRep { correct: false, reaction_s: 9.0 }),
            Some(EarRep { correct: false, reaction_s: 10.0 }),
            Some(EarRep { correct: true, reaction_s: 8.0 }),
            None,
        ]);
        assert!(bad_ear.overall < 35, "bad ear {}", bad_ear.overall);
    }

    #[test]
    fn preflight_checks_detect_misaligned_sliders_and_knobs() {
        let specs = preflight_specs_for(PreflightTarget::Lesson { idx: 0, attempt: 0 });
        assert!(specs.iter().any(|s| s.label == "Deck A Volume" && s.check(1.0) && !s.check(0.2)));
        assert!(specs.iter().any(|s| s.label == "Deck B Volume" && s.check(0.0) && !s.check(0.8)));
        assert!(specs.iter().any(|s| s.label == "Crossfader" && s.check(0.5) && !s.check(0.95)));
        assert!(specs.iter().any(|s| s.label == "Deck A Bass" && s.check(0.5) && !s.check(0.0)));
        assert!(specs.iter().any(|s| s.label == "Deck B SYNC" && s.check(0.0) && !s.check(1.0)));

        let swap_drill = preflight_specs_for(PreflightTarget::Drill { idx: 2, attempt: 0 });
        assert!(swap_drill.iter().any(|s| s.label == "Deck B Bass" && s.check(0.0) && !s.check(0.5)));
    }

    #[test]
    fn every_lesson_and_drill_has_a_beginner_briefing() {
        for l in &LESSONS {
            let b = lesson_briefing(l.id);
            assert_ne!(b.level, "DJ Coach", "missing custom briefing for lesson {}", l.id);
            assert!(!b.tagline.is_empty(), "empty tagline for {}", l.id);
            assert!(!b.what.is_empty(), "empty what for {}", l.id);
            assert!(!b.without_it.is_empty(), "empty without_it for {}", l.id);
            assert!(!b.with_it.is_empty(), "empty with_it for {}", l.id);
            assert!(b.steps.len() >= 3, "too few steps for {}", l.id);
            assert!(!b.controls.is_empty(), "empty controls for {}", l.id);
            assert!(!b.scoring.is_empty(), "empty scoring for {}", l.id);
            assert!(!b.pro_tip.is_empty(), "empty pro_tip for {}", l.id);
        }
        for d in &DRILLS {
            let b = drill_briefing(d.id);
            assert!(b.level.starts_with("Skill drill"), "missing custom briefing for drill {}", d.id);
            assert!(b.steps.len() >= 3, "too few steps for drill {}", d.id);
            assert!(!b.controls.is_empty(), "empty controls for drill {}", d.id);
        }
    }

    #[test]
    fn new_coach_lessons_score_accurately() {
        // Lesson 15: Emergency rescue (backward loop)
        let mut rescue = synth_mix(120.0, 120.0, 1.0, 0.0, 0.0, 32.0, false, "8A", "8A");
        let rep_no_loop = evaluate(&rescue, &LESSONS[14]);
        let m_none = rep_no_loop.metrics.iter().find(|m| m.id == "rescue_loop").unwrap();
        assert_eq!(m_none.score, 0);

        for s in &mut rescue {
            if s.t >= 30.0 && s.t <= 42.0 {
                s.decks[0].loop_enabled = true;
                s.decks[0].loop_start = 28.0; // exact beat 56
                s.decks[0].loop_end = 30.0; // 4 beats at 120 BPM
            }
        }
        let rep_loop = evaluate(&rescue, &LESSONS[14]);
        let m_ok = rep_loop.metrics.iter().find(|m| m.id == "rescue_loop").unwrap();
        assert!(m_ok.score >= 95, "rescue loop score {}", m_ok.score);
        assert!(rep_loop.overall >= 88, "rescue overall {}", rep_loop.overall);

        // Lesson 16: Quick cut / drop swap (Bar 1 cut at t=16.0 s = 32 beats at 120 BPM)
        let mut cut = Vec::new();
        let mut t = 0.0_f64;
        while t <= 22.0 {
            let after_cut = t >= 16.0;
            cut.push(Sample {
                t,
                decks: [
                    DeckSnap {
                        playing: true,
                        seconds: t,
                        speed: 1.0,
                        volume: 1.0,
                        orientation: 0.0,
                        grid: Some(BeatGrid::constant(120.0, 0.0)),
                        fallback_bpm: 120.0,
                        ..Default::default()
                    },
                    DeckSnap {
                        playing: after_cut,
                        seconds: (t - 16.0).max(0.0),
                        speed: if after_cut { 1.0 } else { 0.0 },
                        volume: 1.0,
                        orientation: 2.0,
                        grid: Some(BeatGrid::constant(120.0, 0.0)),
                        fallback_bpm: 120.0,
                        ..Default::default()
                    },
                ],
                crossfader: if after_cut { 1.0 } else { -1.0 },
                xfader_enabled: true,
                xfader_shape: 2,
                xfader_cut_in: 0.02,
                xfader_reverse: false,
            });
            t += 0.05;
        }
        let rep_cut = evaluate(&cut, &LESSONS[15]);
        assert!(rep_cut.overall >= 95, "quick cut overall {}: {:?}", rep_cut.overall, rep_cut.metrics);

        // Lesson 17: Loop-halve buildup (4 -> 2 -> 1 -> 0.5 beats on Deck A)
        let mut build = synth_mix(120.0, 120.0, 1.0, 0.0, 0.0, 32.0, false, "8A", "8A");
        for s in &mut build {
            if s.t >= 28.0 && s.t <= 36.0 {
                s.decks[0].loop_enabled = true;
                s.decks[0].loop_start = 28.0;
                s.decks[0].loop_end = if s.t < 30.0 {
                    30.0 // 4 beats
                } else if s.t < 32.0 {
                    29.0 // 2 beats
                } else if s.t < 34.0 {
                    28.5 // 1 beat
                } else {
                    28.25 // 1/2 beat
                };
            }
        }
        let rep_build = evaluate(&build, &LESSONS[16]);
        let m_build = rep_build.metrics.iter().find(|m| m.id == "loop_buildup").unwrap();
        assert!(m_build.score >= 95, "loop buildup score {}", m_build.score);

        // Lesson 18: Tempo-ride transition (smooth +10% BPM glide over 8 s)
        let mut ride = synth_mix(100.0, 100.0, 1.0, 0.0, 0.0, 32.0, false, "8A", "8A");
        for s in &mut ride {
            let ramp = ((s.t - 32.0) / 8.0).clamp(0.0, 1.0);
            let sp = 1.0 + 0.10 * ramp;
            if s.decks[0].playing {
                s.decks[0].speed = sp;
            }
            if s.decks[1].playing {
                s.decks[1].speed = sp;
            }
        }
        let rep_ride = evaluate(&ride, &LESSONS[17]);
        let m_ride = rep_ride.metrics.iter().find(|m| m.id == "tempo_ride").unwrap();
        assert!(m_ride.score >= 95, "tempo ride score {}", m_ride.score);
    }
}
