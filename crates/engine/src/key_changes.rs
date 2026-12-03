//! Key changes within a track: where it moves to another key, as songs
//! that go up a semitone for the last chorus do.
//!
//! The key network ([`crate::keynet`]) scores all 24 keys every 1.6 s in
//! one pass over the track ([`crate::track::KeyTimeline`]). Each bar takes
//! the steps it covers. A key and its relative minor share their notes, so
//! a move between them is not a change for mixing: they count together, as
//! one key signature. A Viterbi pass then picks one signature per bar, with
//! a price on each change and at least [`MIN_BARS`] bars in each, so a
//! short passage that leans elsewhere doesn't count. A change near a phrase
//! start moves onto it, as key changes come with new sections. Each part
//! then takes the major or minor its bars lean to.

use crate::key::Key;
use crate::phrases;
use crate::track::{KeyTimeline, Marker, MarkerKind, Track};

/// Fewest bars in a key.
pub const MIN_BARS: usize = 8;
/// The price of a change, in the network's score units summed over bars.
const PENALTY: f64 = 3.0;
/// The price of a move to a key a fifth away (a neighbour on the Camelot
/// wheel): never taken, as a long stretch on a loop's fourth or fifth chord
/// looks just like one, and the two keys mix anyway.
const FIFTH_PENALTY: f64 = f64::INFINITY;
/// How much better, on average over its bars, a part's key must score than
/// the key before it to count as a change (the network's score units; a
/// real change scores about twice the old key).
const SURE_MARGIN: f64 = 4.0;
/// How strong, next to the track's typical bar, a part's key must sound.
const SURE_STRENGTH: f64 = 0.6;
/// How far, in bars, a change moves to a phrase start.
const SNAP_BARS: f64 = 2.0;

/// A part of a track in one key.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeyPart {
    /// Where it starts, in seconds; the first starts at 0.
    pub start: f64,
    pub key: Key,
}

/// The keys `track` moves through, earliest first; empty when it stays in
/// one key, has no tempo or key timeline, or is shorter than two parts.
pub fn detect(track: &Track) -> Vec<KeyPart> {
    let timeline = &track.waveform.keys;
    if track.bpm <= 0.0 || timeline.steps.is_empty() || timeline.per_second <= 0.0 {
        return Vec::new();
    }
    // Bars as the waveform and phrases count them, from the first bar line.
    let first = (track.beat_at(0.0) / 4.0 - 1e-6).ceil() * 4.0;
    let mut starts = Vec::new();
    let mut bars = Vec::new();
    loop {
        let beat = first + 4.0 * starts.len() as f64;
        let (a, b) = (track.seconds_at(beat), track.seconds_at(beat + 4.0));
        if b > track.duration + 1e-6 || b <= a {
            break;
        }
        let Some(scores) = bar_scores(timeline, a, b) else {
            break;
        };
        starts.push(a);
        bars.push(scores);
    }
    if bars.len() < 2 * MIN_BARS {
        return Vec::new();
    }
    let mut sigs = signatures(&bars, MIN_BARS, PENALTY);
    let runs = sure_runs(&bars, &mut sigs);
    if runs.len() < 2 {
        return Vec::new();
    }
    let bar_len = 240.0 / track.bpm;
    let phrase_starts = phrase_starts(track);
    runs.iter()
        .enumerate()
        .map(|(i, &(a, b))| {
            let sig = sigs[a];
            let minor = relative_minor(sig);
            let (mut maj, mut min) = (0.0, 0.0);
            for s in &bars[a..b] {
                maj += s[sig];
                min += s[minor];
            }
            let key =
                Key::from_index(if min > maj { minor } else { sig } as u8).expect("a key index");
            let start = if i == 0 {
                0.0
            } else {
                snap(starts[a], &phrase_starts, SNAP_BARS * bar_len)
            };
            KeyPart { start, key }
        })
        .collect()
}

/// The runs of one signature in `sigs` (first bar, end bar), after folding
/// each run that isn't clearly in its own key into the run before it (the
/// first into the one after): its signature must beat its neighbour's by
/// [`SURE_MARGIN`] on average over its bars, and score at least
/// [`SURE_STRENGTH`] of the track's typical best. Drum-only stretches and
/// loops that lean between two keys fail one or the other.
fn sure_runs(bars: &[[f64; 24]], sigs: &mut [usize]) -> Vec<(usize, usize)> {
    let sig = |s: &[f64; 24], k: usize| s[k] + s[relative_minor(k)];
    let mut best: Vec<f64> = bars
        .iter()
        .map(|s| (0..12).map(|k| sig(s, k)).fold(f64::MIN, f64::max))
        .collect();
    best.sort_by(f64::total_cmp);
    let typical = best[best.len() / 2];
    loop {
        let mut runs: Vec<(usize, usize)> = Vec::new();
        for (i, s) in sigs.iter().enumerate() {
            match runs.last_mut() {
                Some(r) if sigs[r.0] == *s => r.1 = i + 1,
                _ => runs.push((i, i + 1)),
            }
        }
        if runs.len() < 2 {
            return runs;
        }
        let mean = |(a, b): (usize, usize), k: usize| {
            bars[a..b].iter().map(|s| sig(s, k)).sum::<f64>() / (b - a) as f64
        };
        // The weakest run that isn't sure, folded into its neighbour.
        let weakest = runs
            .iter()
            .enumerate()
            .map(|(i, &r)| {
                let other = sigs[if i == 0 { runs[1].0 } else { runs[i - 1].0 }];
                let own = mean(r, sigs[r.0]);
                (i, own - mean(r, other), own, other)
            })
            .filter(|&(_, margin, own, _)| margin < SURE_MARGIN || own < SURE_STRENGTH * typical)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((i, _, _, other)) = weakest else {
            return runs;
        };
        let (a, b) = runs[i];
        sigs[a..b].fill(other);
    }
}

/// The key at `seconds` into a track with `parts`, if it has any.
pub fn key_at(parts: &[KeyPart], seconds: f64) -> Option<Key> {
    parts
        .iter()
        .rev()
        .find(|p| p.start <= seconds)
        .or(parts.first())
        .map(|p| p.key)
}

/// `parts` as markers of kind [`MarkerKind::Key`], each lasting until the
/// next, the last until `duration`.
pub fn to_markers(parts: &[KeyPart], duration: f64) -> Vec<Marker> {
    parts
        .iter()
        .enumerate()
        .map(|(i, p)| Marker {
            kind: MarkerKind::Key,
            seconds: p.start,
            end: Some(parts.get(i + 1).map_or(duration, |n| n.start)),
            name: p.key.camelot(),
            color: None,
            detected: true,
        })
        .collect()
}

/// The key parts kept in `track`'s markers, earliest first.
pub fn stored(track: &Track) -> Vec<KeyPart> {
    track
        .info
        .markers
        .iter()
        .filter(|m| m.kind == MarkerKind::Key)
        .filter_map(|m| {
            Some(KeyPart {
                start: m.seconds,
                key: Key::parse(&m.name)?,
            })
        })
        .collect()
}

/// `track` with its key parts found again from its key timeline and grid,
/// in its markers. A key analysis found takes the first part's key, which
/// is where a mix comes in.
pub fn apply(track: &mut Track, key_detected: bool) {
    let parts = detect(track);
    track.info.markers.retain(|m| m.kind != MarkerKind::Key);
    if let (Some(first), true) = (parts.first(), key_detected) {
        track.key = first.key.camelot();
    }
    track
        .info
        .markers
        .extend(to_markers(&parts, track.duration));
    track
        .info
        .markers
        .sort_by(|a, b| a.seconds.total_cmp(&b.seconds));
}

/// The 24 scores of the timeline's steps centred in `a..b` seconds (the
/// nearest step when none is); None past the timeline's end.
fn bar_scores(t: &KeyTimeline, a: f64, b: f64) -> Option<[f64; 24]> {
    let at = |s: f64| (s - t.offset) * t.per_second;
    let (lo, hi) = (
        at(a).ceil().max(0.0) as usize,
        at(b).ceil().max(0.0) as usize,
    );
    if lo >= t.steps.len() {
        return None;
    }
    let range = if hi > lo {
        lo..hi.min(t.steps.len())
    } else {
        let near = at((a + b) * 0.5)
            .round()
            .clamp(0.0, (t.steps.len() - 1) as f64) as usize;
        near..near + 1
    };
    let n = range.len() as f64;
    let mut out = [0.0f64; 24];
    for s in &t.steps[range] {
        for (o, v) in out.iter_mut().zip(s) {
            *o += *v as f64 / n;
        }
    }
    Some(out)
}

/// The index of the relative minor of the major key with index `major`.
fn relative_minor(major: usize) -> usize {
    (major + 9) % 12 + 12
}

/// Where the track's phrases start: the imported ones, else those found.
fn phrase_starts(track: &Track) -> Vec<f64> {
    let marked: Vec<f64> = track
        .info
        .markers
        .iter()
        .filter(|m| m.kind == MarkerKind::Phrase)
        .map(|m| m.seconds)
        .collect();
    if !marked.is_empty() {
        return marked;
    }
    phrases::detect(track).iter().map(|p| p.start).collect()
}

/// `seconds`, moved to the nearest of `targets` within `reach`.
fn snap(seconds: f64, targets: &[f64], reach: f64) -> f64 {
    targets
        .iter()
        .map(|&t| (t, (t - seconds).abs()))
        .filter(|&(_, d)| d <= reach + 1e-6)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map_or(seconds, |(t, _)| t)
}

/// The price of moving from signature `from` to `to` (major key indices):
/// `penalty`, or [`FIFTH_PENALTY`] a fifth apart, as a loop that sits on its
/// fourth or fifth chord for a while reads like that move.
fn price(from: usize, to: usize, penalty: f64) -> f64 {
    let steps = ((to + 12 - from) * 7) % 12;
    if steps == 1 || steps == 11 {
        FIFTH_PENALTY
    } else {
        penalty
    }
}

/// One major key index per bar, standing for its key signature (it and its
/// relative minor score together): the best total score less `penalty` per
/// change, staying at least `min_bars` bars in each.
fn signatures(bars: &[[f64; 24]], min_bars: usize, penalty: f64) -> Vec<usize> {
    let n = bars.len();
    let m = min_bars.max(1);
    let sig = |s: &[f64; 24], k: usize| s[k] + s[relative_minor(k)];
    // State k * m + d - 1: in signature k for d bars (d capped at m).
    let idx = |k: usize, d: usize| k * m + d - 1;
    let none = f64::NEG_INFINITY;
    let mut best = vec![none; 12 * m];
    for k in 0..12 {
        best[idx(k, 1)] = sig(&bars[0], k);
    }
    let mut back = vec![vec![0usize; 12 * m]; n];
    for t in 1..n {
        let mut next = vec![none; 12 * m];
        for k in 0..12 {
            let s = sig(&bars[t], k);
            for d in 1..=m {
                // A change comes from another signature that has lasted
                // min_bars, less the price of that move.
                let (from, price) = if d == 1 {
                    (0..12)
                        .filter(|&j| j != k)
                        .map(|j| (idx(j, m), price(j, k, penalty)))
                        .max_by(|a, b| (best[a.0] - a.1).total_cmp(&(best[b.0] - b.1)))
                        .expect("12 signatures")
                } else if d < m {
                    (idx(k, d - 1), 0.0)
                } else if best[idx(k, m - 1)] >= best[idx(k, m)] {
                    (idx(k, m - 1), 0.0)
                } else {
                    (idx(k, m), 0.0)
                };
                let v = best[from] - price;
                if v > none {
                    next[idx(k, d)] = v + s;
                    back[t][idx(k, d)] = from;
                }
            }
        }
        best = next;
    }
    // The last key lasts min_bars too.
    let mut state =
        (0..12)
            .map(|k| idx(k, m))
            .fold(idx(0, m), |b, i| if best[i] > best[b] { i } else { b });
    let mut out = vec![0; n];
    for t in (0..n).rev() {
        out[t] = state / m;
        state = back[t][state];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::beats::BeatGrid;
    use crate::track::Source;

    /// A track at 120 BPM (2 s bars) whose key network heard `keys` (Camelot,
    /// bars each) in turn.
    fn track(keys: &[(&str, usize)]) -> Track {
        let mut steps = Vec::new();
        for (name, bars) in keys {
            let k = Key::parse(name).unwrap().index() as usize;
            // 1.6 s steps: five steps for every four bars.
            for _ in 0..bars * 5 / 4 {
                let mut s = [0.0f32; 24];
                // About what the network gives a clear key.
                s[k] = 10.0;
                steps.push(s);
            }
        }
        let duration = steps.len() as f64 * 1.6;
        let mut t = Track {
            id: 0,
            artist: String::new(),
            title: String::new(),
            album: String::new(),
            genre: String::new(),
            rating: 0,
            bpm: 120.0,
            key: String::new(),
            duration,
            first_beat: 0.0,
            grid: Default::default(),
            source: Source::Synth { seed: 0 },
            waveform: Default::default(),
            audio: None,
            cover: None,
            info: Default::default(),
        };
        t.set_grid(BeatGrid::constant(120.0, 0.0));
        t.duration = duration;
        let w = crate::track::Waveform {
            keys: KeyTimeline {
                per_second: 1.0 / 1.6,
                offset: 0.7,
                steps,
            },
            ..Default::default()
        };
        t.waveform = std::sync::Arc::new(w);
        t
    }

    #[test]
    fn finds_a_rise_of_a_semitone() {
        let parts = detect(&track(&[("8B", 64), ("3B", 16), ("10B", 16)]));
        let keys: Vec<String> = parts.iter().map(|p| p.key.camelot()).collect();
        assert_eq!(keys, ["8B", "3B", "10B"]);
        assert_eq!(parts[0].start, 0.0);
        // Bar 65 starts 128 s in, bar 81 at 160 s.
        assert!((parts[1].start - 128.0).abs() < 2.1, "{}", parts[1].start);
        assert!((parts[2].start - 160.0).abs() < 2.1, "{}", parts[2].start);
        assert_eq!(key_at(&parts, 10.0).unwrap().camelot(), "8B");
        assert_eq!(key_at(&parts, 150.0).unwrap().camelot(), "3B");
    }

    #[test]
    fn one_key_and_its_relative_minor_are_no_change() {
        assert!(detect(&track(&[("8B", 32), ("8A", 16), ("8B", 32)])).is_empty());
        assert!(detect(&track(&[("5A", 96)])).is_empty());
    }

    #[test]
    fn a_move_to_a_neighbouring_key_is_no_change() {
        // A long stretch on a loop's fourth chord reads like this.
        assert!(detect(&track(&[("9A", 64), ("8A", 24), ("9A", 64)])).is_empty());
    }

    #[test]
    fn weak_or_close_parts_are_no_change() {
        // A part that barely leans to another key, or sounds faint.
        let mut t = track(&[("8B", 64), ("3B", 32)]);
        let mut w = (*t.waveform).clone();
        for s in w.keys.steps.iter_mut().skip(80) {
            s[Key::parse("8B").unwrap().index() as usize] = 8.0;
        }
        t.waveform = std::sync::Arc::new(w);
        assert!(detect(&t).is_empty(), "3B by 2 is too close");
        let mut t = track(&[("8B", 64), ("3B", 32)]);
        let mut w = (*t.waveform).clone();
        for s in w.keys.steps.iter_mut().skip(80) {
            s.iter_mut().for_each(|v| *v *= 0.4);
        }
        t.waveform = std::sync::Arc::new(w);
        assert!(detect(&t).is_empty(), "a faint part");
    }

    #[test]
    fn short_passages_elsewhere_are_ignored() {
        assert!(detect(&track(&[("8B", 40), ("2B", 4), ("8B", 40)])).is_empty());
    }

    #[test]
    fn a_part_takes_the_mode_it_leans_to() {
        let parts = detect(&track(&[("8A", 48), ("3A", 48)]));
        let keys: Vec<String> = parts.iter().map(|p| p.key.camelot()).collect();
        assert_eq!(keys, ["8A", "3A"]);
    }

    #[test]
    fn markers_carry_the_parts_and_the_first_key_becomes_the_tracks() {
        let mut t = track(&[("8B", 64), ("3B", 32)]);
        t.key = "5A".into();
        apply(&mut t, true);
        assert_eq!(t.key, "8B");
        let back = stored(&t);
        assert_eq!(back.len(), 2);
        assert_eq!(back[1].key.camelot(), "3B");
        // A key from tags stays.
        let mut t = track(&[("8B", 64), ("3B", 32)]);
        t.key = "5A".into();
        apply(&mut t, false);
        assert_eq!(t.key, "5A");
    }
}
