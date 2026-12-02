//! Core DJ Coach engine: lessons, skill drills, beginner briefings,
//! preflight check specs, and real-time mix telemetry & scoring.
//!
//! Extracted into its own workspace crate (`opendj-coach`) so it has zero UI
//! dependency, builds and tests independently in seconds, and keeps upstream
//! merges into `crates/app` minimal.

use opendj_engine::beats::BeatGrid;

pub const AUDIBLE: f64 = 0.08;
pub const BASS_ON: f64 = 0.45;
pub const TIMELINE_BINS: usize = 48;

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

pub const EQ_A: &str = "[EqualizerRack1_[Channel1]_Effect1]";
pub const EQ_B: &str = "[EqualizerRack1_[Channel2]_Effect1]";
pub const CFX_A: &str = "[QuickEffectRack1_[Channel1]]";
pub const FX_A_ECHO: &str = "[EffectRack1_EffectUnit1_Effect2]";

pub const PREP_STANDARD: &[(&str, &str, f64)] = &[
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

pub fn lin(x: f64, best: f64, worst: f64) -> f64 {
    if (best - worst).abs() < 1e-12 {
        return 100.0;
    }
    (((x - worst) / (best - worst)) * 100.0).clamp(0.0, 100.0)
}

pub fn wrap(x: f64, period: f64) -> f64 {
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

pub fn grade_for(score: u32) -> &'static str {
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
pub struct TransitionSpan {
    pub out_deck: usize,
    pub in_deck: usize,
    pub entry_idx: usize,
    pub start_idx: usize,
    pub end_idx: usize,
}

pub fn find_transitions(samples: &[Sample]) -> Vec<TransitionSpan> {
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

pub fn score_transition(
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


#[derive(Clone, Copy)]
pub enum PreflightTarget {
    Lesson { idx: usize, attempt: usize },
    Drill { idx: usize, attempt: usize },
}

#[derive(Clone, Copy, Debug)]
pub struct PreflightSpec {
    pub label: &'static str,
    pub group: &'static str,
    pub key: &'static str,
    pub tour_target: &'static str,
    pub target_norm: f64,
    pub tol: f64,
    pub instruction: &'static str,
}

impl PreflightSpec {
    pub fn check(&self, val: f64) -> bool {
        (val - self.target_norm).abs() <= self.tol
    }
}

pub fn preflight_specs_for(target: PreflightTarget) -> Vec<PreflightSpec> {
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
