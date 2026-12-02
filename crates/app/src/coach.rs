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
const SCORES_KEY: &str = "coach_scores";
const HISTORY_KEY: &str = "coach_history";
const BANNED_KEY: &str = "coach_banned_tracks";
const MAX_HISTORY: usize = 200;


pub use opendj_coach::*;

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

