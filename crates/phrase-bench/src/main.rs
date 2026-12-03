//! Scores openDJ's phrase detection, and other ways of finding phrases
//! (see `methods.rs`), against reference phrases.
//!
//!     cargo run --release -p phrase-bench -- LIBRARY [--limit N] [--csv] [--tracks]
//!     cargo run --release -p phrase-bench -- --dir DIR [--tracks] [--sweep]
//!
//! LIBRARY is openDJ's `library.sqlite` (on macOS in
//! `~/Library/Application Support/openDJ`): every track there with phrases
//! imported from rekordbox, whose file can be read, is decoded and analysed
//! afresh (nothing is written), on the library's own beat grid.
//!
//! With `--dir`, the audio files in DIR are used instead. A file may have a
//! reference beside it, `NAME.phrases.txt`: optional lines `bpm X` and
//! `first_beat S` (the grid to use, else the analysis's), then one line per
//! phrase, `BAR LABEL`, bars counted from 1 on the grid, labels rekordbox's
//! (Intro, Up, Chorus, Down, Bridge, Verse, Outro). Files without one are
//! only printed.
//!
//! Each method is scored on:
//! - boundaries: precision, recall and F1 with a cut counting as found
//!   on the same bar, within 1 bar, and within 4 bars;
//! - intro end and outro start, what Automix mixes on: the error in bars;
//! - labels: the share of bars whose kind agrees (Drop and Chorus count as
//!   rekordbox's Chorus, Build as Up, Breakdown as Down or Bridge).
//!
//! `--sweep` also tries openDJ's fit over a grid of its settings.
//! Beat This! refines each grid, as in the app, when its models are in
//! `OPENDJ_MODELS`; `--dsp-grid` keeps the standard analysis's grid, and
//! `--own-grid` ignores the grid a reference file gives.

mod methods;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use opendj_engine::beats::BeatGrid;
use opendj_engine::phrases::{self, Params, Phrase, PhraseKind};
use opendj_engine::track::{MarkerKind, Source, Track};
use opendj_engine::{analysis, beatthis, decode};

/// `--dsp-grid`: keep the standard analysis's grid, without Beat This!.
static DSP_GRID: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// `--own-grid`: ignore the grid a reference file gives.
static OWN_GRID: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

struct Options {
    library: PathBuf,
    dir: Option<PathBuf>,
    limit: usize,
    csv: bool,
    tracks: bool,
    sweep: bool,
}

fn options() -> Result<Options, String> {
    let mut o = Options {
        library: PathBuf::new(),
        dir: None,
        limit: usize::MAX,
        csv: false,
        tracks: false,
        sweep: false,
    };
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--limit" => {
                o.limit = args
                    .next()
                    .and_then(|n| n.parse().ok())
                    .ok_or("--limit needs a number")?
            }
            "--csv" => o.csv = true,
            "--tracks" => o.tracks = true,
            "--dsp-grid" => DSP_GRID.store(true, std::sync::atomic::Ordering::Relaxed),
            "--own-grid" => OWN_GRID.store(true, std::sync::atomic::Ordering::Relaxed),
            "--sweep" => o.sweep = true,
            "--dir" => o.dir = Some(PathBuf::from(args.next().ok_or("--dir needs a folder")?)),
            "-h" | "--help" => return Err(String::new()),
            _ if o.library.as_os_str().is_empty() => o.library = PathBuf::from(a),
            _ => return Err(format!("unexpected argument {a}")),
        }
    }
    if o.library.as_os_str().is_empty() && o.dir.is_none() {
        return Err("give the path of openDJ's library.sqlite".into());
    }
    Ok(o)
}

/// Phrase families both apps share.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Family {
    Intro,
    Up,
    Chorus,
    Down,
    Verse,
    Outro,
    Other,
}

fn theirs_family(name: &str) -> Family {
    match name {
        // rekordbox's names, and those of apps that name the main groove,
        // instrumental parts and the lead-in.
        "Intro" | "Trim" => Family::Intro,
        "Up" | "Buildup" | "Build" => Family::Up,
        "Chorus" | "Drop" | "Groove" | "Inst" | "Instrumental" => Family::Chorus,
        "Down" | "Bridge" | "Break" | "Breakdown" => Family::Down,
        "Outro" => Family::Outro,
        n if n.starts_with("Verse") => Family::Verse,
        _ => Family::Other,
    }
}

fn ours_family(kind: PhraseKind) -> Family {
    match kind {
        PhraseKind::Intro => Family::Intro,
        PhraseKind::Build => Family::Up,
        PhraseKind::Drop | PhraseKind::Chorus => Family::Chorus,
        PhraseKind::Breakdown => Family::Down,
        PhraseKind::Verse => Family::Verse,
        PhraseKind::Outro => Family::Outro,
    }
}

/// Phrase starts in bars and families, earliest first.
type Bars = Vec<(f64, Family)>;

/// Matches `found` cuts to `truth` cuts one to one within `tolerance`
/// bars: how many matched.
fn hits(truth: &[f64], found: &[f64], tolerance: f64) -> usize {
    let mut used = vec![false; found.len()];
    let mut n = 0;
    for t in truth {
        let best = found
            .iter()
            .enumerate()
            .filter(|(i, f)| !used[*i] && (*f - t).abs() <= tolerance)
            .min_by(|a, b| (a.1 - t).abs().total_cmp(&(b.1 - t).abs()));
        if let Some((i, _)) = best {
            used[i] = true;
            n += 1;
        }
    }
    n
}

#[derive(Default)]
struct Score {
    truth: usize,
    found: usize,
    hit0: usize,
    hit1: usize,
    hit4: usize,
    /// The same, with neighbours of one family merged on both sides.
    sec_truth: usize,
    sec_found: usize,
    sec_hit1: usize,
    agree_bars: f64,
    bars: f64,
    intro_err: Vec<f64>,
    outro_err: Vec<f64>,
}

fn f1(hit: usize, truth: usize, found: usize) -> (f64, f64, f64) {
    let p = hit as f64 / found.max(1) as f64;
    let r = hit as f64 / truth.max(1) as f64;
    let f = if p + r > 0.0 {
        2.0 * p * r / (p + r)
    } else {
        0.0
    };
    (p, r, f)
}

fn cuts(b: &Bars) -> Vec<f64> {
    b.iter().skip(1).map(|p| p.0).collect()
}

/// Where the intro ends and the outro starts, in bars, if there are both.
fn edges(b: &Bars) -> (Option<f64>, Option<f64>) {
    let intro_end = (b.first().map(|p| p.1) == Some(Family::Intro))
        .then(|| b.get(1).map(|p| p.0))
        .flatten();
    let outro = b.iter().rev().find(|p| p.1 == Family::Outro).map(|p| p.0);
    (intro_end, outro)
}

/// The share of bars `0..end` whose families agree.
fn agreement(a: &Bars, b: &Bars, end: f64) -> f64 {
    let at = |v: &Bars, bar: f64| v.iter().rev().find(|p| p.0 <= bar).map(|p| p.1);
    let n = end.floor() as usize;
    (0..n)
        .filter(|&i| {
            let x = i as f64 + 0.5;
            at(a, x).is_some() && at(a, x) == at(b, x)
        })
        .count() as f64
}

fn median(v: &mut [f64]) -> f64 {
    if v.is_empty() {
        return f64::NAN;
    }
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

fn analysed(track: &Track, path: &Path) -> Result<Track, String> {
    let audio = decode::decode(path)?;
    let hint = (track.bpm > 0.0).then_some(track.bpm);
    let mut a = analysis::analyse(&audio, hint);
    // As the app does: Beat This! refines the grid when its models are in
    // OPENDJ_MODELS (and `--dsp-grid` isn't given).
    if !DSP_GRID.load(std::sync::atomic::Ordering::Relaxed) && beatthis::wanted(&a) {
        if let Err(e) = beatthis::refine(&mut a, &audio, hint) {
            eprintln!("no Beat This! beats for {}: {e}", path.display());
        }
    }
    let mut t = track.clone();
    // The grid given (rekordbox's, from the import, or the reference's)
    // when there is one, so both sides count the same bars.
    if t.grid.is_empty() || t.bpm <= 0.0 {
        t.bpm = a.bpm;
        t.first_beat = a.first_beat;
        t.set_grid(a.grid.clone());
    }
    let finest = a.waveform.levels.first().map_or(0, Vec::len);
    if t.duration <= 0.0 && a.waveform.bins_per_second > 0.0 {
        t.duration = finest as f64 / a.waveform.bins_per_second;
    }
    t.waveform = Arc::new(a.waveform);
    Ok(t)
}

/// A track to score, with its reference phrases in bars when it has some.
struct Case {
    name: String,
    track: Track,
    truth: Option<Bars>,
}

fn from_library(o: &Options) -> Vec<Case> {
    let library = match opendj_library::Library::open(&o.library) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("can't open {}: {e}", o.library.display());
            std::process::exit(1);
        }
    };
    let tracks = library.tracks(|p| p.exists()).unwrap_or_default();
    let with_phrases: Vec<&Track> = tracks
        .iter()
        .filter(|t| phrases::imported(t) && matches!(t.source, Source::File(_)))
        .take(o.limit)
        .collect();
    eprintln!("{} tracks with imported phrases", with_phrases.len());
    let mut out = Vec::new();
    for track in with_phrases {
        let Source::File(path) = &track.source else {
            continue;
        };
        let t = match analysed(track, path) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("skipped {}: {e}", path.display());
                continue;
            }
        };
        let bar = |s: f64| t.beat_at(s) / 4.0;
        let mut truth: Bars = t
            .info
            .markers
            .iter()
            .filter(|m| m.kind == MarkerKind::Phrase && !m.detected)
            .map(|m| (bar(m.seconds), theirs_family(&m.name)))
            .collect();
        truth.sort_by(|a, b| a.0.total_cmp(&b.0));
        out.push(Case {
            name: format!("{} – {}", t.artist, t.title),
            track: t,
            truth: Some(truth),
        });
    }
    out
}

/// A reference file: the grid (bpm, first beat) if given, and the phrases
/// in bars from 0.
fn reference(text: &str) -> (Option<(f64, f64)>, Bars) {
    let (mut bpm, mut first) = (None, 0.0);
    let mut bars = Bars::new();
    for line in text.lines() {
        let mut w = line.split_whitespace();
        match (w.next(), w.next()) {
            (Some("bpm"), Some(v)) => bpm = v.parse().ok(),
            (Some("first_beat"), Some(v)) => first = v.parse().unwrap_or(0.0),
            (Some(b), Some(label)) => {
                if let Some(sec) = b.strip_suffix('s').and_then(|x| x.parse::<f64>().ok()) {
                    // In seconds: turned into bars once the grid is known.
                    bars.push((-1.0 - sec, theirs_family(label)));
                } else if let Ok(b) = b.parse::<f64>() {
                    bars.push((b - 1.0, theirs_family(label)));
                }
            }
            _ => {}
        }
    }
    bars.sort_by(|a, b| a.0.total_cmp(&b.0));
    (bpm.map(|b| (b, first)), bars)
}

fn from_dir(dir: &Path, limit: usize) -> Vec<Case> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|r| r.filter_map(|e| e.ok().map(|e| e.path())).collect())
        .unwrap_or_default();
    files.retain(|p| {
        p.extension().and_then(|e| e.to_str()).is_some_and(|e| {
            ["wav", "flac", "aiff", "aif", "mp3", "m4a", "ogg"].contains(&e.to_lowercase().as_str())
        })
    });
    files.sort();
    files.truncate(limit);
    let mut out = Vec::new();
    for path in files {
        let stem = path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        let sidecar = path.with_file_name(format!("{stem}.phrases.txt"));
        let (grid, truth) = match std::fs::read_to_string(&sidecar) {
            Ok(text) => {
                let (g, b) = reference(&text);
                (g, Some(b))
            }
            Err(_) => (None, None),
        };
        let mut base = Track {
            id: 0,
            artist: String::new(),
            title: stem.clone(),
            album: String::new(),
            genre: String::new(),
            rating: 0,
            bpm: 0.0,
            key: String::new(),
            duration: 0.0,
            first_beat: 0.0,
            grid: Default::default(),
            source: Source::File(path.clone()),
            waveform: Default::default(),
            audio: None,
            cover: None,
            info: Default::default(),
        };
        if let Some((bpm, first)) =
            grid.filter(|_| !OWN_GRID.load(std::sync::atomic::Ordering::Relaxed))
        {
            base.bpm = bpm;
            base.first_beat = first;
            base.set_grid(BeatGrid::constant(bpm, first));
        }
        match analysed(&base, &path) {
            Ok(track) => {
                // Reference times in seconds (stored as -1 - s) to bars on
                // the grid used.
                let truth = truth.map(|b| {
                    let mut b: Bars = b
                        .into_iter()
                        .map(|(x, f)| {
                            (
                                if x <= -1.0 {
                                    (track.beat_at(-1.0 - x) / 4.0).max(0.0)
                                } else {
                                    x
                                },
                                f,
                            )
                        })
                        .collect();
                    b.sort_by(|p, q| p.0.total_cmp(&q.0));
                    b
                });
                out.push(Case {
                    name: stem,
                    track,
                    truth,
                })
            }
            Err(e) => eprintln!("skipped {}: {e}", path.display()),
        }
    }
    out
}

fn to_bars(t: &Track, p: &[Phrase]) -> Bars {
    p.iter()
        .map(|p| (t.beat_at(p.start) / 4.0, ours_family(p.kind)))
        .collect()
}

impl Score {
    fn add(&mut self, t: &Track, truth: &Bars, ours: &Bars) {
        let (tc, oc) = (cuts(truth), cuts(ours));
        self.truth += tc.len();
        self.found += oc.len();
        self.hit0 += hits(&tc, &oc, 0.01);
        self.hit1 += hits(&tc, &oc, 1.0);
        self.hit4 += hits(&tc, &oc, 4.0);
        let (ts, os) = (cuts(&merged(truth)), cuts(&merged(ours)));
        self.sec_truth += ts.len();
        self.sec_found += os.len();
        self.sec_hit1 += hits(&ts, &os, 1.0);
        let end = t.beat_at(t.duration) / 4.0;
        self.agree_bars += agreement(truth, ours, end);
        self.bars += end.floor();
        let (ti, to) = edges(truth);
        let (oi, oo) = edges(ours);
        self.intro_err
            .extend(ti.zip(oi).map(|(a, b)| (a - b).abs()));
        self.outro_err
            .extend(to.zip(oo).map(|(a, b)| (a - b).abs()));
    }

    fn f(&self, hit: usize) -> f64 {
        f1(hit, self.truth, self.found).2
    }

    fn row(&mut self, name: &str) -> String {
        let (p, r, _) = f1(self.hit1, self.truth, self.found);
        format!(
            "{:<20} {:>5.0}% {:>5.0}% {:>5.0}% {:>5.0}% {:>5.0}% {:>8.0}% {:>6.0}% {:>7.1} {:>7.1}",
            name,
            100.0 * self.f(self.hit0),
            100.0 * p,
            100.0 * r,
            100.0 * self.f(self.hit1),
            100.0 * self.f(self.hit4),
            100.0 * f1(self.sec_hit1, self.sec_truth, self.sec_found).2,
            100.0 * self.agree_bars / self.bars.max(1.0),
            median(&mut self.intro_err),
            median(&mut self.outro_err),
        )
    }
}

const HEADER: &str =
    "method               F1@0   P@1    R@1   F1@1   F1@4  sect.F1@1  labels  intro±  outro±";

/// Neighbours of the same family as one section.
fn merged(b: &Bars) -> Bars {
    let mut out = Bars::new();
    for &(bar, fam) in b {
        if out.last().is_none_or(|l| l.1 != fam) {
            out.push((bar, fam));
        }
    }
    out
}

fn main() {
    let o = match options() {
        Ok(o) => o,
        Err(e) => {
            if !e.is_empty() {
                eprintln!("{e}");
            }
            eprintln!("usage: phrase-bench LIBRARY.sqlite [--limit N] [--csv] [--tracks]");
            eprintln!("       phrase-bench --dir DIR [--limit N] [--tracks] [--sweep]");
            std::process::exit(2);
        }
    };
    let cases = match &o.dir {
        Some(d) => from_dir(d, o.limit),
        None => from_library(&o),
    };
    let methods = methods::all();
    let feats: Vec<_> = cases
        .iter()
        .map(|c| phrases::bar_features(&c.track))
        .collect();
    let mut scores: Vec<Score> = methods.iter().map(|_| Score::default()).collect();
    if o.csv {
        println!("track,method,truth_cuts,found_cuts,hit_0,hit_1bar,hit_4bar,label_agree,intro_err,outro_err");
    }
    for (c, f) in cases.iter().zip(&feats) {
        let Some(f) = f else {
            eprintln!("no bars for {}", c.name);
            continue;
        };
        if o.tracks || c.truth.is_none() {
            println!(
                "\n{}  ({:.2} BPM, first beat {:.3} s, {} bars)",
                c.name,
                c.track.bpm,
                c.track.first_beat,
                f.levels.len()
            );
            let nov = phrases::harmony_novelty(f);
            let mut top: Vec<(usize, f32)> = nov.iter().copied().enumerate().collect();
            top.sort_by(|a, b| b.1.total_cmp(&a.1));
            println!(
                "  chroma {}; strongest harmony changes (bar, novelty): {:?}",
                if f.chroma.is_some() { "yes" } else { "no" },
                top.iter()
                    .take(5)
                    .map(|(b, v)| (b + 1, (v * 100.0).round() / 100.0))
                    .collect::<Vec<_>>()
            );
            if let Some(t) = &c.truth {
                println!("  {:<18} {}", "reference", show(t));
            }
        }
        for ((name, m), score) in methods.iter().zip(scores.iter_mut()) {
            let ours = to_bars(&c.track, &m(f));
            if o.tracks || c.truth.is_none() {
                println!("  {:<18} {}", name, show(&ours));
            }
            if let Some(truth) = &c.truth {
                if o.csv {
                    let mut one = Score::default();
                    one.add(&c.track, truth, &ours);
                    let fmt = |v: &[f64]| v.first().map_or(String::new(), |v| format!("{v:.1}"));
                    println!(
                        "\"{}\",{},{},{},{},{},{},{:.2},{},{}",
                        c.name.replace('"', "'"),
                        name,
                        one.truth,
                        one.found,
                        one.hit0,
                        one.hit1,
                        one.hit4,
                        one.agree_bars / one.bars.max(1.0),
                        fmt(&one.intro_err),
                        fmt(&one.outro_err)
                    );
                }
                score.add(&c.track, truth, &ours);
            }
        }
    }
    let scored = cases.iter().filter(|c| c.truth.is_some()).count();
    if scored == 0 {
        return;
    }
    eprintln!(
        "\n{scored} tracks with a reference, {} reference cuts",
        scores[0].truth
    );
    eprintln!("{HEADER}");
    for ((name, _), s) in methods.iter().zip(scores.iter_mut()) {
        eprintln!("{}", s.row(name));
    }
    if o.sweep {
        eprintln!("\nsweep of openDJ's fit (per_section, novelty_weight, not_eight, snap)");
        eprintln!("{HEADER}");
        let mut rows: Vec<(f64, String)> = Vec::new();
        for per in [0.6f32, 0.9, 1.2, 1.6, 2.2, 3.0] {
            for nw in [0.0f32, 2.0, 4.0, 8.0] {
                for ne in [0.2f32, 0.4, 0.8] {
                    for snap in [true, false] {
                        let p = Params {
                            per_section: per,
                            novelty_weight: nw,
                            not_eight: ne,
                            snap,
                            ..Params::default()
                        };
                        let mut s = Score::default();
                        for (c, f) in cases.iter().zip(&feats) {
                            if let (Some(f), Some(truth)) = (f, &c.truth) {
                                s.add(
                                    &c.track,
                                    truth,
                                    &to_bars(&c.track, &phrases::detect_bars(f, &p)),
                                );
                            }
                        }
                        let key = s.f(s.hit1);
                        rows.push((
                            key,
                            s.row(&format!(
                                "{per}/{nw}/{ne}/{}",
                                if snap { "snap" } else { "-" }
                            )),
                        ));
                    }
                }
            }
        }
        rows.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, r) in rows.iter().take(12) {
            eprintln!("{r}");
        }
    }
}

/// Phrases as "1 Intro, 17 Up, …" (bars from 1).
fn show(b: &Bars) -> String {
    b.iter()
        .map(|(bar, fam)| format!("{} {:?}", (bar + 1.0).round(), fam))
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cuts_match_one_to_one_within_the_tolerance() {
        let truth = [16.0, 32.0, 64.0];
        assert_eq!(hits(&truth, &[16.5, 31.0, 40.0], 1.0), 2);
        // One found cut can't answer two.
        assert_eq!(hits(&[16.0, 17.0], &[16.5], 1.0), 1);
        assert_eq!(hits(&truth, &[20.0], 4.0), 1);
        let (p, r, f) = f1(2, 3, 4);
        assert!((p - 0.5).abs() < 1e-9 && (r - 2.0 / 3.0).abs() < 1e-9 && f > 0.5);
    }

    #[test]
    fn edges_and_labels() {
        let truth: Bars = vec![
            (0.0, Family::Intro),
            (16.0, Family::Chorus),
            (48.0, Family::Outro),
        ];
        let ours: Bars = vec![
            (0.0, Family::Intro),
            (12.0, Family::Chorus),
            (48.0, Family::Outro),
        ];
        assert_eq!(edges(&truth), (Some(16.0), Some(48.0)));
        assert_eq!(agreement(&truth, &ours, 64.0), 60.0);
        assert_eq!(ours_family(PhraseKind::Drop), theirs_family("Chorus"));
        assert_eq!(theirs_family("Verse 2"), Family::Verse);
    }
}
