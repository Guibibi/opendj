//! The Arrangement: clips placed in song time on each track, automation
//! lanes under them, and the song's tempo lane, locators and loop brace.
//!
//! A track plays either its Session clip or the Arrangement, as in Live:
//! launching a Session clip takes the track off the Arrangement until
//! Back to Arrangement.

use crate::clip::Clip;
use serde::{Deserialize, Serialize};

/// A clip placed on a track's Arrangement: a window onto its notes or
/// recording, in song beats.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Placed {
    /// Where it starts in the song, in beats.
    pub start: f64,
    /// How long it plays, in beats.
    pub length: f64,
    /// Where in the clip it starts playing, in clip beats: from the
    /// clip's first beat, or from its loop start when it loops.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub offset: f64,
    /// Plays the clip's loop round and round, else its content once from
    /// its first beat (silent past the end).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub looped: bool,
    /// Fades at its start and end, in beats (audio clips).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub fade_in: f64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub fade_out: f64,
    pub clip: Clip,
}

impl Placed {
    pub fn new(start: f64, length: f64, clip: Clip) -> Placed {
        Placed {
            start,
            length,
            offset: 0.0,
            looped: false,
            fade_in: 0.0,
            fade_out: 0.0,
            clip,
        }
    }

    pub fn end(&self) -> f64 {
        self.start + self.length
    }
}

/// Sorts a track's placed clips by start and makes them not overlap: a
/// clip placed over another cuts the earlier one short, as in Live.
/// Clips with no length go.
pub fn tidy(clips: &mut Vec<Placed>) {
    clips.retain(|p| p.length > 1e-9 && p.start.is_finite());
    clips.sort_by(|a, b| a.start.total_cmp(&b.start));
    for i in 1..clips.len() {
        let next = clips[i].start;
        let prev = &mut clips[i - 1];
        if prev.end() > next {
            prev.length = next - prev.start;
            prev.fade_out = prev.fade_out.min(prev.length);
        }
    }
    clips.retain(|p| p.length > 1e-9);
}

/// A point on an automation lane: the value from `beat`, and how it bends
/// on the way to the next point (0 straight, towards 1 slow then fast,
/// towards -1 fast then slow).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub beat: f64,
    pub value: f32,
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub curve: f32,
}

impl Point {
    pub fn new(beat: f64, value: f32) -> Point {
        Point {
            beat,
            value,
            curve: 0.0,
        }
    }
}

/// What a lane moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Target {
    /// The track's fader, 0..1 as the fader shows it.
    Volume,
    /// The track's pan, 0 (left) to 1 (right).
    Pan,
    /// A knob of the track's built-in sound (see `sound::params`).
    Param(usize),
    /// A setting of a built-in device, by its place in the chain.
    Device { device: usize, index: usize },
}

/// An automation lane: a target and its points, sorted by beat.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Lane {
    pub target: Target,
    pub points: Vec<Point>,
}

impl Lane {
    pub fn value_at(&self, beat: f64) -> Option<f32> {
        value_at(&self.points, beat)
    }
}

/// The value of sorted `points` at `beat`: the first point's value before
/// it, the last one's after it, and on the way between two points along
/// the first one's curve.
pub fn value_at(points: &[Point], beat: f64) -> Option<f32> {
    let first = points.first()?;
    if beat <= first.beat {
        return Some(first.value);
    }
    // The first point after `beat`.
    let i = points.partition_point(|p| p.beat <= beat);
    if i == points.len() {
        return points.last().map(|p| p.value);
    }
    let (a, b) = (points[i - 1], points[i]);
    let span = b.beat - a.beat;
    if span <= 1e-12 {
        return Some(b.value);
    }
    let t = ((beat - a.beat) / span) as f32;
    Some(a.value + (b.value - a.value) * bend(t, a.curve))
}

/// `t` (0..1) bent by `curve` (-1..1).
fn bend(t: f32, curve: f32) -> f32 {
    let c = curve.clamp(-1.0, 1.0);
    if c.abs() < 1e-4 {
        t
    } else if c > 0.0 {
        t.powf(1.0 + 4.0 * c)
    } else {
        1.0 - (1.0 - t).powf(1.0 - 4.0 * c)
    }
}

/// A named place in the song.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Locator {
    pub name: String,
    pub beat: f64,
}

/// The loop brace: while it's on, playing past its end goes back to its
/// start.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Brace {
    pub start: f64,
    pub end: f64,
    pub on: bool,
}

impl Default for Brace {
    fn default() -> Brace {
        Brace {
            start: 0.0,
            end: 16.0,
            on: false,
        }
    }
}

impl Brace {
    /// Its start and end while it is on and not empty.
    pub fn active(&self) -> Option<(f64, f64)> {
        (self.on && self.end > self.start + 1e-6).then_some((self.start, self.end))
    }
}

/// The song's own lanes and marks: what isn't on any one track.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Timeline {
    /// Tempo in BPM by beat; empty keeps the set's tempo.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tempo: Vec<Point>,
    /// Sorted by beat.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub locators: Vec<Locator>,
    #[serde(default)]
    pub brace: Brace,
}

impl Timeline {
    pub fn is_empty(&self) -> bool {
        *self == Timeline::default()
    }

    /// The tempo lane's BPM at `beat`, if it has points.
    pub fn tempo_at(&self, beat: f64) -> Option<f64> {
        value_at(&self.tempo, beat).map(|v| (v as f64).clamp(20.0, 999.0))
    }

    /// Sorts the lanes and locators by beat.
    pub fn tidy(&mut self) {
        self.tempo.sort_by(|a, b| a.beat.total_cmp(&b.beat));
        self.locators.sort_by(|a, b| a.beat.total_cmp(&b.beat));
    }
}

/// A placed clip as the audio thread plays it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arranged {
    pub start: f64,
    pub end: f64,
    /// The beat the clip's beat 0 (or loop start) falls on: the beat it
    /// would have been launched on.
    pub launched: f64,
    pub fade_in: f64,
    pub fade_out: f64,
}

impl Arranged {
    /// The fades' gain at song beat `beat`.
    pub fn fade(&self, beat: f64) -> f32 {
        let mut g = 1.0f64;
        if self.fade_in > 0.0 {
            g = g.min((beat - self.start) / self.fade_in);
        }
        if self.fade_out > 0.0 {
            g = g.min((self.end - beat) / self.fade_out);
        }
        g.clamp(0.0, 1.0) as f32
    }
}

/// `p` as the audio thread plays it: where it sits, and the clip made to
/// play from beat 0 (looping only when placed looping).
pub fn compile(p: &Placed) -> (Arranged, Clip) {
    let at = Arranged {
        start: p.start,
        end: p.end(),
        launched: p.start - p.offset,
        fade_in: p.fade_in.max(0.0),
        fade_out: p.fade_out.max(0.0),
    };
    let clip = if p.looped || p.clip.stages.is_some() {
        p.clip.playable()
    } else {
        let mut once = p.clip.playable();
        let beats = (p.offset + p.length).max(1e-6);
        once.beats = beats;
        if let Some(a) = once.audio.as_mut() {
            a.start = 0.0;
        } else {
            once.notes = p
                .clip
                .notes
                .iter()
                .filter(|n| !n.muted && n.start >= 0.0 && n.start < beats)
                .copied()
                .collect();
        }
        once
    };
    (at, clip)
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

fn is_zero_f32(v: &f32) -> bool {
    *v == 0.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clip::Note;

    #[test]
    fn lanes_hold_before_and_after_and_bend_between() {
        let pts = [
            Point::new(4.0, 0.0),
            Point {
                beat: 8.0,
                value: 1.0,
                curve: 1.0,
            },
            Point::new(12.0, 0.5),
        ];
        assert_eq!(value_at(&pts, 0.0), Some(0.0));
        assert_eq!(value_at(&pts, 6.0), Some(0.5));
        // Slow then fast on the way down from 1 to 0.5.
        let v = value_at(&pts, 10.0).unwrap();
        assert!(v > 0.9, "{v}");
        assert_eq!(value_at(&pts, 20.0), Some(0.5));
        assert_eq!(value_at(&[], 3.0), None);
    }

    #[test]
    fn a_clip_placed_over_another_cuts_it_short() {
        let c = Clip::new("c", 4.0, vec![Note::new(0.0, 1.0, 60, 1.0)]);
        let mut clips = vec![
            Placed::new(8.0, 8.0, c.clone()),
            Placed::new(0.0, 12.0, c.clone()),
            Placed::new(20.0, 0.0, c),
        ];
        tidy(&mut clips);
        assert_eq!(clips.len(), 2);
        assert_eq!((clips[0].start, clips[0].length), (0.0, 8.0));
        assert_eq!(clips[1].start, 8.0);
    }

    #[test]
    fn a_once_clip_plays_its_notes_from_beat_0_without_looping() {
        let c = Clip::with_loop(
            "c",
            4.0,
            4.0,
            vec![Note::new(1.0, 1.0, 60, 1.0), Note::new(5.0, 1.0, 62, 1.0)],
        );
        let mut p = Placed::new(16.0, 6.0, c);
        p.offset = 1.0;
        let (at, clip) = compile(&p);
        assert_eq!(at.launched, 15.0);
        assert_eq!(clip.beats, 7.0);
        assert_eq!(clip.notes.len(), 2);
        p.looped = true;
        let (_, clip) = compile(&p);
        // The loop (beats 4..8) from its start.
        assert_eq!(clip.beats, 4.0);
        assert_eq!(clip.notes.len(), 1);
        assert_eq!(clip.notes[0].start, 1.0);
    }

    #[test]
    fn fades_ramp_at_both_ends() {
        let a = Arranged {
            start: 0.0,
            end: 8.0,
            launched: 0.0,
            fade_in: 2.0,
            fade_out: 4.0,
        };
        assert_eq!(a.fade(1.0), 0.5);
        assert_eq!(a.fade(3.0), 1.0);
        assert_eq!(a.fade(6.0), 0.5);
    }
}
