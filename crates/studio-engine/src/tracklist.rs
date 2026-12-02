//! A mixed set's tracklist: the songs on the Arrangement's deck tracks in
//! the order they come in, and the edits a DJ makes to it (reorder, add,
//! swap). Each edit lays the songs out again one after the other: a song
//! keeps its length and how long it overlaps the one before (its mix in),
//! the decks alternate, and its lane points and locator go with it.

use crate::arrangement::{Lane, Locator, Placed, Point, Target, Timeline};
use crate::clip::Track;

/// The track that holds the recording itself: not part of the tracklist.
pub const REFERENCE: &str = "Reference";

/// How long a song dropped in overlaps the one before, in beats.
pub const MIX_BEATS: f64 = 32.0;

/// A song in the set: where its clip is.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub track: usize,
    pub index: usize,
    pub start: f64,
    pub end: f64,
}

/// The songs on the deck tracks (every audio clip on a track other than
/// the Reference, but for stretches of the recording itself, such as a
/// scratch), in the order they come in.
pub fn entries(tracks: &[Track]) -> Vec<Entry> {
    let recording: Vec<&std::path::Path> = tracks
        .iter()
        .filter(|t| t.name == REFERENCE)
        .flat_map(|t| &t.arrangement)
        .filter_map(|p| p.clip.audio.as_ref().map(|a| a.path.as_path()))
        .collect();
    let recording = recording.as_slice();
    let mut out: Vec<Entry> = tracks
        .iter()
        .enumerate()
        .filter(|(_, t)| t.name != REFERENCE)
        .flat_map(|(ti, t)| {
            t.arrangement
                .iter()
                .enumerate()
                .filter(move |(_, p)| {
                    p.clip
                        .audio
                        .as_ref()
                        .is_some_and(|a| !recording.contains(&a.path.as_path()))
                })
                .map(move |(i, p)| Entry {
                    track: ti,
                    index: i,
                    start: p.start,
                    end: p.end(),
                })
        })
        .collect();
    out.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.track.cmp(&b.track)));
    out
}

/// Whether the set has an audio track (not the Reference) for songs.
pub fn can_add(tracks: &[Track]) -> bool {
    tracks
        .iter()
        .any(|t| t.name != REFERENCE && t.sound == crate::clip::Sound::Audio)
}

/// A song lifted out of the Arrangement to be laid out again.
#[derive(Clone, Debug)]
pub struct Item {
    pub placed: Placed,
    /// How long it overlaps the song before it, in beats.
    pub mix_in: f64,
    /// Its lane points, in beats from its start.
    pub lanes: Vec<(Target, Vec<Point>)>,
    /// Its locators' names (a locator where it starts).
    pub locators: Vec<String>,
}

impl Item {
    /// A new song, crossfading in over `mix_in` beats and out over
    /// `mix_out`.
    pub fn new(placed: Placed, mix_in: f64, mix_out: f64) -> Item {
        let len = placed.length;
        let full = crate::control::UNITY;
        let (mix_in, mix_out) = (mix_in.min(len / 2.0), mix_out.min(len / 2.0));
        let mut points = Vec::new();
        if mix_in > 0.0 {
            points.push(Point::new(0.0, 0.0));
        }
        points.push(Point::new(mix_in, full));
        points.push(Point::new(len - mix_out, full));
        if mix_out > 0.0 {
            points.push(Point::new(len, 0.0));
        }
        Item {
            placed,
            mix_in,
            lanes: vec![(Target::Volume, points)],
            locators: Vec::new(),
        }
    }
}

/// What to do to the list.
#[derive(Clone, Debug)]
pub enum Edit {
    /// Move song `from` so it plays at place `to` (counted before the move).
    Move { from: usize, to: usize },
    /// Put a new song before place `at` (the list's length: at the end).
    Insert { at: usize, placed: Placed },
    /// Play another song at place `at`: on the same beat, keeping the mix
    /// in and out, as long as the old one or the new one's length if less.
    Swap { at: usize, placed: Placed },
    /// Take song `at` out, its lane points and locator with it; the songs
    /// after it come in sooner.
    Remove { at: usize },
}

/// Applies `edit` to the set's songs and lays them out again. Returns the
/// place of the song the edit was about, afterwards. Nothing changes when
/// the place isn't there.
pub fn apply(tracks: &mut [Track], timeline: &mut Timeline, edit: Edit) -> Option<usize> {
    let list = entries(tracks);
    let mut decks: Vec<usize> = list.iter().map(|e| e.track).collect();
    decks.sort_unstable();
    decks.dedup();
    // A mix takes two decks: with fewer in use, the next audio tracks join
    // in. Songs only play on audio tracks.
    while decks.len() < 2 {
        let spare = tracks.iter().enumerate().position(|(i, t)| {
            t.name != REFERENCE && !decks.contains(&i) && t.sound == crate::clip::Sound::Audio
        });
        match spare {
            Some(i) => decks.push(i),
            None => break,
        }
    }
    decks.sort_unstable();
    let first = decks.first().copied()?;
    match &edit {
        Edit::Move { from, to } if *from >= list.len() || *to > list.len() => return None,
        Edit::Insert { at, .. } if *at > list.len() => return None,
        Edit::Swap { at, .. } | Edit::Remove { at } if *at >= list.len() => return None,
        _ => {}
    }
    let origin = list.first().map_or(0.0, |e| e.start);
    let mut items = lift(tracks, timeline, &list);
    let at = match edit {
        Edit::Move { from, to } => {
            let item = items.remove(from);
            let to = if to > from { to - 1 } else { to };
            items.insert(to, item);
            // A song that opened the set and now follows another takes
            // the mix in of the song that opens it now.
            if from == 0 || to == 0 {
                let opener = items[0].mix_in;
                if let Some(old) = items.iter_mut().skip(1).find(|i| i.mix_in == 0.0) {
                    old.mix_in = opener;
                }
                items[0].mix_in = 0.0;
            }
            to
        }
        Edit::Insert { at, placed } => {
            let next_mix = items.get(at).map_or(0.0, |i| i.mix_in);
            let mix_in = if at == 0 { 0.0 } else { MIX_BEATS };
            items.insert(at, Item::new(placed, mix_in, next_mix));
            at
        }
        Edit::Remove { at } => {
            items.remove(at);
            at
        }
        Edit::Swap { at, mut placed } => {
            let old = &items[at];
            placed.length = placed.length.min(old.placed.length).max(1.0);
            placed.fade_in = old.placed.fade_in.min(placed.length);
            placed.fade_out = old.placed.fade_out.min(placed.length - placed.fade_in);
            let lanes = old
                .lanes
                .iter()
                .map(|(t, pts)| {
                    let mut pts = pts.clone();
                    // The mix out (the old song's second half) ends where
                    // the new song does.
                    let cut = old.placed.length - placed.length;
                    if cut > 0.0 {
                        let half = old.placed.length / 2.0;
                        for p in pts.iter_mut().filter(|p| p.beat > half) {
                            p.beat = (p.beat - cut).max(placed.length / 2.0);
                        }
                        pts.sort_by(|a, b| a.beat.total_cmp(&b.beat));
                    }
                    (*t, pts)
                })
                .collect();
            items[at] = Item {
                placed,
                mix_in: old.mix_in,
                lanes,
                locators: old.locators.clone(),
            };
            at
        }
    };
    // The deck the first song was on stays first.
    if let Some(e) = list.first() {
        let k = decks.iter().position(|&d| d == e.track).unwrap_or(0);
        decks.rotate_left(k);
    }
    lay_out(tracks, timeline, &decks, first, origin, items);
    Some(at)
}

/// Takes the songs out of the tracks, with their lane points and
/// locators, in order.
fn lift(tracks: &mut [Track], timeline: &mut Timeline, list: &[Entry]) -> Vec<Item> {
    let mut items = Vec::with_capacity(list.len());
    let mut prev_end: Option<f64> = None;
    for e in list {
        let p = tracks[e.track].arrangement[e.index].clone();
        let mix_in = prev_end.map_or(0.0, |end| (end - e.start).max(0.0));
        prev_end = Some(prev_end.map_or(e.end, |end| end.max(e.end)));
        let mut lanes = Vec::new();
        for lane in &mut tracks[e.track].automation {
            let (mine, rest): (Vec<Point>, Vec<Point>) = lane
                .points
                .iter()
                .partition(|pt| pt.beat >= e.start - 1e-9 && pt.beat <= e.end + 1e-9);
            if !mine.is_empty() {
                lane.points = rest;
                lanes.push((
                    lane.target,
                    mine.into_iter()
                        .map(|pt| Point {
                            beat: pt.beat - e.start,
                            ..pt
                        })
                        .collect(),
                ));
            }
        }
        let (here, rest): (Vec<Locator>, Vec<Locator>) = timeline
            .locators
            .drain(..)
            .partition(|l| (l.beat - e.start).abs() < 1e-6);
        timeline.locators = rest;
        items.push(Item {
            placed: p,
            mix_in,
            lanes,
            locators: here.into_iter().map(|l| l.name).collect(),
        });
    }
    // The clips go last, from the back, so the indices hold.
    let mut gone: Vec<(usize, usize)> = list.iter().map(|e| (e.track, e.index)).collect();
    gone.sort_unstable_by(|a, b| b.cmp(a));
    for (t, i) in gone {
        tracks[t].arrangement.remove(i);
    }
    items
}

/// How long song `k` overlaps the one before, once laid out.
fn mix_of(items: &[Item], k: usize) -> f64 {
    if k == 0 {
        0.0
    } else {
        items[k].mix_in.min(items[k].placed.length / 2.0)
    }
}

/// Gives each song's volume a fade in where it overlaps the song before
/// and a fade out where the next one comes in, when its lane has none
/// there (a song that opened the set, or ended it, before an edit).
fn fit_crossfades(items: &mut [Item]) {
    let full = crate::control::UNITY;
    let mixes: Vec<f64> = (0..items.len()).map(|k| mix_of(items, k)).collect();
    for (k, item) in items.iter_mut().enumerate() {
        let len = item.placed.length;
        let (mix_in, mix_out) = (mixes[k], mixes.get(k + 1).copied().unwrap_or(0.0));
        if mix_in <= 0.0 && mix_out <= 0.0 {
            continue;
        }
        let at = match item.lanes.iter().position(|(t, _)| *t == Target::Volume) {
            Some(i) => i,
            None => {
                item.lanes.push((
                    Target::Volume,
                    vec![Point::new(0.0, full), Point::new(len, full)],
                ));
                item.lanes.len() - 1
            }
        };
        let pts = &mut item.lanes[at].1;
        pts.sort_by(|a, b| a.beat.total_cmp(&b.beat));
        // In: a lane that starts loud gets a fade in over the mix.
        if mix_in > 0.0 {
            if let Some(p0) = pts.first().copied() {
                let quiet_inside = pts.iter().skip(1).any(|p| p.beat < mix_in);
                if p0.beat <= 1e-6 && p0.value > 0.0 && !quiet_inside {
                    pts[0].value = 0.0;
                    pts.insert(1, Point::new(mix_in, p0.value));
                }
            }
        }
        // Out: a lane that doesn't end silent gets a fade out.
        if mix_out > 0.0 {
            if let Some(last) = pts.last().copied() {
                let from = len - mix_out;
                let silent_end = last.value <= 0.0 && last.beat >= from - 1e-6;
                if !silent_end {
                    let n = pts.len();
                    let before = n.checked_sub(2).map_or(0.0, |i| pts[i].beat);
                    if last.beat < from - 1e-6 {
                        // Loud to the end of its points: hold, then fade.
                        pts.push(Point::new(from, last.value));
                    } else if before < from - 1e-6 {
                        // Its last point (at its end) starts the fade.
                        pts[n - 1].beat = from;
                    }
                    pts.push(Point::new(len, 0.0));
                }
            }
        }
    }
}

/// Puts the songs back one after the other from `origin`, the decks
/// taking turns.
fn lay_out(
    tracks: &mut [Track],
    timeline: &mut Timeline,
    decks: &[usize],
    first: usize,
    origin: f64,
    items: Vec<Item>,
) {
    let mut items = items;
    fit_crossfades(&mut items);
    let mut end = origin;
    for (k, mut item) in items.into_iter().enumerate() {
        let mix = if k == 0 {
            0.0
        } else {
            item.mix_in.min(item.placed.length / 2.0)
        };
        let start = if k == 0 { origin } else { (end - mix).max(0.0) };
        let deck = if decks.is_empty() {
            first
        } else {
            decks[k % decks.len()]
        };
        item.placed.start = start;
        end = start + item.placed.length;
        let t = &mut tracks[deck];
        for (target, points) in item.lanes {
            let lane = match t.automation.iter().position(|l| l.target == target) {
                Some(i) => &mut t.automation[i],
                None => {
                    t.automation.push(Lane {
                        target,
                        points: Vec::new(),
                    });
                    t.automation.last_mut().expect("just pushed")
                }
            };
            lane.points.extend(points.into_iter().map(|p| Point {
                beat: p.beat + start,
                ..p
            }));
            lane.points.sort_by(|a, b| a.beat.total_cmp(&b.beat));
        }
        for name in item.locators {
            timeline.locators.push(Locator { name, beat: start });
        }
        t.arrangement.push(item.placed);
    }
    for t in tracks.iter_mut() {
        crate::arrangement::tidy(&mut t.arrangement);
    }
    timeline.tidy();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clip::{AudioClip, Clip, Sound};

    fn song(name: &str, start: f64, length: f64) -> Placed {
        let mut c = Clip::new(name, length, vec![]);
        c.audio = Some(AudioClip {
            path: format!("{name}.wav").into(),
            data: None,
            stream: None,
            warp: Vec::new(),
            start: 0.0,
            gain: 1.0,
        });
        Placed::new(start, length, c)
    }

    #[test]
    fn stretches_of_the_recording_are_not_songs() {
        let (mut tracks, _) = set();
        // A scratch: the recording itself, on deck 2.
        tracks[1].arrangement.push(song("mix", 120.0, 4.0));
        let names: Vec<&str> = entries(&tracks)
            .iter()
            .map(|e| tracks[e.track].arrangement[e.index].clip.name.as_str())
            .collect();
        assert_eq!(names, ["one", "two", "three"]);
    }

    /// Three songs of 64 beats, each overlapping the one before by 16, on
    /// two decks, a locator each.
    fn set() -> (Vec<Track>, Timeline) {
        let mut a = Track::new("Deck 1", Sound::Audio, vec![]);
        let mut b = Track::new("Deck 2", Sound::Audio, vec![]);
        let mut r = Track::new(REFERENCE, Sound::Audio, vec![]);
        a.arrangement = vec![song("one", 0.0, 64.0), song("three", 96.0, 64.0)];
        b.arrangement = vec![song("two", 48.0, 64.0)];
        r.arrangement = vec![song("mix", 0.0, 160.0)];
        b.automation = vec![Lane {
            target: Target::Volume,
            points: vec![Point::new(48.0, 0.0), Point::new(64.0, 0.9)],
        }];
        let t = Timeline {
            locators: ["one", "two", "three"]
                .iter()
                .zip([0.0, 48.0, 96.0])
                .map(|(n, b)| Locator {
                    name: n.to_string(),
                    beat: b,
                })
                .collect(),
            ..Timeline::default()
        };
        (vec![a, b, r], t)
    }

    fn order(tracks: &[Track]) -> Vec<(String, f64, usize)> {
        entries(tracks)
            .iter()
            .map(|e| {
                (
                    tracks[e.track].arrangement[e.index].clip.name.clone(),
                    e.start,
                    e.track,
                )
            })
            .collect()
    }

    #[test]
    fn the_list_leaves_out_the_reference() {
        let (tracks, _) = set();
        let names: Vec<String> = order(&tracks).into_iter().map(|o| o.0).collect();
        assert_eq!(names, ["one", "two", "three"]);
    }

    #[test]
    fn moving_a_song_lays_the_set_out_again() {
        let (mut tracks, mut t) = set();
        assert_eq!(
            apply(&mut tracks, &mut t, Edit::Move { from: 2, to: 0 }),
            Some(0)
        );
        assert_eq!(
            order(&tracks),
            [
                ("three".into(), 0.0, 0),
                ("one".into(), 64.0 - 16.0, 1),
                ("two".into(), 96.0, 0),
            ]
        );
        // "two"'s fade in went with it, to deck 1.
        let lane = &tracks[0].automation[0];
        assert!(lane.points.iter().any(|p| p.beat == 96.0 && p.value == 0.0));
        let marks: Vec<(&str, f64)> = t
            .locators
            .iter()
            .map(|l| (l.name.as_str(), l.beat))
            .collect();
        assert_eq!(marks, [("three", 0.0), ("one", 48.0), ("two", 96.0)]);
        // The recording stays where it is.
        assert_eq!(tracks[2].arrangement[0].start, 0.0);
    }

    #[test]
    fn a_song_added_pushes_the_rest_later() {
        let (mut tracks, mut t) = set();
        apply(
            &mut tracks,
            &mut t,
            Edit::Insert {
                at: 1,
                placed: song("new", 0.0, 80.0),
            },
        );
        let o = order(&tracks);
        assert_eq!(o.len(), 4);
        assert_eq!((o[1].0.as_str(), o[1].1), ("new", 64.0 - MIX_BEATS));
        // "two" now comes in 16 beats before "new" ends.
        assert_eq!((o[2].0.as_str(), o[2].1), ("two", 32.0 + 80.0 - 16.0));
        assert_ne!(o[1].2, o[2].2, "the decks take turns");
    }

    #[test]
    fn a_shorter_swap_pulls_the_rest_in() {
        let (mut tracks, mut t) = set();
        apply(
            &mut tracks,
            &mut t,
            Edit::Swap {
                at: 1,
                placed: song("short", 0.0, 40.0),
            },
        );
        let o = order(&tracks);
        assert_eq!((o[1].0.as_str(), o[1].1), ("short", 48.0));
        assert_eq!((o[2].0.as_str(), o[2].1), ("three", 48.0 + 40.0 - 16.0));
        // A longer one keeps the slot.
        apply(
            &mut tracks,
            &mut t,
            Edit::Swap {
                at: 1,
                placed: song("long", 0.0, 400.0),
            },
        );
        let o = order(&tracks);
        assert_eq!(
            tracks[o[1].2]
                .arrangement
                .iter()
                .find(|p| p.clip.name == "long")
                .map(|p| p.length),
            Some(40.0)
        );
    }

    #[test]
    fn songs_added_to_an_empty_set_take_turns_on_two_decks() {
        let a = Track::new("1 Audio", Sound::Audio, vec![]);
        let b = Track::new("2 Audio", Sound::Audio, vec![]);
        let (mut tracks, mut t) = (vec![a, b], Timeline::default());
        for (k, name) in ["one", "two", "three"].iter().enumerate() {
            apply(
                &mut tracks,
                &mut t,
                Edit::Insert {
                    at: k,
                    placed: song(name, 0.0, 64.0),
                },
            );
        }
        let decks: Vec<usize> = order(&tracks).into_iter().map(|o| o.2).collect();
        assert_eq!(decks, [0, 1, 0]);
    }

    #[test]
    fn a_song_added_after_the_last_fades_it_out() {
        let a = Track::new("1 Audio", Sound::Audio, vec![]);
        let b = Track::new("2 Audio", Sound::Audio, vec![]);
        let (mut tracks, mut t) = (vec![a, b], Timeline::default());
        for (k, name) in ["one", "two"].iter().enumerate() {
            let placed = song(name, 0.0, 128.0);
            apply(&mut tracks, &mut t, Edit::Insert { at: k, placed });
        }
        let lane = |t: &Track| -> Vec<(f64, f32)> {
            t.automation[0]
                .points
                .iter()
                .map(|p| (p.beat, p.value))
                .collect()
        };
        let full = crate::control::UNITY;
        // "one" fades out over the 32 beats "two" comes in.
        assert_eq!(lane(&tracks[0]), [(0.0, full), (96.0, full), (128.0, 0.0)]);
        assert_eq!(
            lane(&tracks[1]),
            [(96.0, 0.0), (128.0, full), (224.0, full)]
        );
        // Moved to the front, "two" plays loud from its start, "one" fades in.
        apply(&mut tracks, &mut t, Edit::Move { from: 1, to: 0 });
        let one = tracks
            .iter()
            .find(|t| t.arrangement.iter().any(|p| p.clip.name == "one"));
        let pts = lane(one.expect("one"));
        assert_eq!((pts[0].1, pts[1].1), (0.0, full));
    }

    #[test]
    fn a_song_taken_out_brings_the_next_in() {
        let (mut tracks, mut t) = set();
        apply(&mut tracks, &mut t, Edit::Remove { at: 1 });
        // "three" follows "one", overlapping it as it did "two", on the
        // other deck; the recording stays.
        assert_eq!(
            order(&tracks),
            [("one".into(), 0.0, 0), ("three".into(), 48.0, 1)]
        );
        let marks: Vec<&str> = t.locators.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(marks, ["one", "three"]);
        assert_eq!(tracks[2].arrangement.len(), 1);
    }

    #[test]
    fn edits_off_the_list_change_nothing() {
        let (mut tracks, mut t) = set();
        assert_eq!(
            apply(&mut tracks, &mut t, Edit::Move { from: 5, to: 0 }),
            None
        );
        assert_eq!(order(&tracks).len(), 3);
    }
}
