//! The Tracklist tab and its Collection pane: the rows for the window, and
//! songs dragged in to add, swap or reorder.

use std::sync::Arc;

use slint::{ComponentHandle, Image, Model, ModelRc, SharedString, VecModel};

use opendj_studio_engine::control::Controls;
use opendj_studio_engine::tracklist::{Edit, MIX_BEATS};

use crate::arrange_ui::{self, View};
use crate::collection::{self, Filter, Song};
use crate::{AppWindow, ColRow, SongDrag, TlRow};

/// Most songs the Collection lists at once; the search narrows the rest.
const SHOWN: usize = 300;

/// What the pane shows, and what it showed last.
#[derive(Default)]
pub struct Panel {
    pub words: String,
    pub bpm_on: bool,
    pub key_on: bool,
    pub genre: Option<String>,
    /// The collection's songs listed now, by their place in it.
    shown: Vec<usize>,
    drawn: Option<Drawn>,
}

#[derive(Clone, PartialEq)]
struct Drawn {
    controls: u64,
    collection: u64,
    tempo: u64,
    selected: Option<(usize, usize)>,
    filter: (String, bool, bool, Option<String>),
}

impl Panel {
    fn filter_key(&self) -> (String, bool, bool, Option<String>) {
        (
            self.words.clone(),
            self.bpm_on,
            self.key_on,
            self.genre.clone(),
        )
    }
}

fn bpm_text(bpm: f64) -> String {
    if bpm <= 0.0 {
        String::new()
    } else if (bpm - bpm.round()).abs() < 0.05 {
        format!("{bpm:.0}")
    } else {
        format!("{bpm:.1}")
    }
}

fn cover(s: Option<&Song>) -> (Image, bool) {
    match s.and_then(|s| collection::cover(&s.path, &s.album)) {
        Some(px) => (Image::from_rgba8(px), true),
        None => (Image::default(), false),
    }
}

/// Updates the rows when the set, the collection, the selection or the
/// chips changed.
pub fn refresh(w: &AppWindow, c: &Controls, v: &View, p: &mut Panel, tempo: f64) {
    let songs = collection::songs();
    let drawn = Drawn {
        controls: c.version(),
        collection: collection::version(),
        tempo: tempo.to_bits(),
        selected: v.selected,
        filter: p.filter_key(),
    };
    if p.drawn.as_ref() == Some(&drawn) {
        return;
    }
    p.drawn = Some(drawn);
    let timeline = c.timeline();
    let list = c.songs();
    let find = |path: &std::path::Path| songs.as_ref().and_then(|s| s.find(path).cloned());

    // The Tracklist.
    let mut rows = Vec::with_capacity(list.len());
    let mut reference: Option<Song> = None;
    for (k, (e, placed)) in list.iter().enumerate() {
        let song = placed.clip.audio.as_ref().and_then(|a| find(&a.path));
        let selected = v.selected == Some((e.track, e.index));
        if selected || (v.selected.is_none() && k + 1 == list.len()) {
            reference = song.clone();
        }
        let (title, artist) = match &song {
            Some(s) => (s.title.clone(), s.artist.clone()),
            // Not in the collection: the clip's name, as "Artist – Title".
            None => match placed.clip.name.split_once(" – ") {
                Some((artist, title)) => (title.to_string(), artist.to_string()),
                None => (placed.clip.name.clone(), String::new()),
            },
        };
        let (from, to) = (
            timeline.seconds_at(e.start, tempo),
            timeline.seconds_at(e.end, tempo),
        );
        let (image, has) = cover(song.as_ref());
        rows.push(TlRow {
            number: k as i32 + 1,
            title: title.into(),
            artist: artist.into(),
            cover: image,
            has_cover: has,
            start: arrange_ui::clock(from).into(),
            length: arrange_ui::clock(to - from).into(),
            bpm: song
                .as_ref()
                .map(|s| bpm_text(s.bpm))
                .filter(|b| !b.is_empty())
                .map_or_else(String::new, |b| format!("{b} BPM"))
                .into(),
            key: song.as_ref().map(Song::key_text).unwrap_or_default().into(),
            selected,
        });
    }
    let span = match (
        list.first(),
        list.iter().map(|(e, _)| e.end).reduce(f64::max),
    ) {
        (Some((first, _)), Some(end)) => {
            timeline.seconds_at(end, tempo) - timeline.seconds_at(first.start, tempo)
        }
        _ => 0.0,
    };
    w.set_tl_summary(
        match list.len() {
            0 => String::new(),
            1 => format!("1 song · {}", arrange_ui::clock(span)),
            n => format!("{n} songs · {}", arrange_ui::clock(span)),
        }
        .into(),
    );
    w.set_tl_empty(
        if c.can_add_songs() {
            "Drag songs here from the Collection below to start a set."
        } else {
            "Songs play on audio tracks, and this set has none: start one with File › New Mixed Set."
        }
        .into(),
    );
    sync(w.get_tl_rows(), rows, |m| w.set_tl_rows(m));

    // The chips: around the selected song, else the last one.
    let r_bpm = reference.as_ref().map(|s| s.bpm).filter(|b| *b > 0.0);
    let r_key = reference.as_ref().and_then(Song::key);
    w.set_col_bpm_chip(
        r_bpm
            .map(|b| {
                format!(
                    "{}–{}",
                    bpm_text((b - collection::BPM_RANGE).round()),
                    bpm_text((b + collection::BPM_RANGE).round())
                )
            })
            .unwrap_or_default()
            .into(),
    );
    w.set_col_key_chip(
        r_key
            .map(|k| format!("{} ±1", k.camelot()))
            .unwrap_or_default()
            .into(),
    );
    w.set_col_bpm_on(p.bpm_on && r_bpm.is_some());
    w.set_col_key_on(p.key_on && r_key.is_some());
    w.set_col_genre_chip(p.genre.clone().unwrap_or_default().into());

    // The Collection.
    let Some(songs) = songs else {
        w.set_col_count("".into());
        w.set_col_note("Reading openDJ's collection…".into());
        w.set_col_songs(ModelRc::new(VecModel::<ColRow>::default()));
        p.shown.clear();
        return;
    };
    let genres = songs.genres();
    if w.get_col_genres().row_count() != genres.len() {
        let g: Vec<SharedString> = genres.iter().map(|g| g.as_str().into()).collect();
        w.set_col_genres(ModelRc::new(VecModel::from(g)));
    }
    let filter = Filter {
        words: p.words.clone(),
        bpm: r_bpm.filter(|_| p.bpm_on),
        key: r_key.filter(|_| p.key_on),
        genre: p.genre.clone(),
    };
    let matching: Vec<usize> = songs
        .list
        .iter()
        .enumerate()
        .filter(|(_, s)| filter.matches(s))
        .map(|(i, _)| i)
        .collect();
    w.set_col_count(
        if matching.len() == songs.list.len() {
            format!("{}", songs.list.len())
        } else {
            format!("{} of {}", matching.len(), songs.list.len())
        }
        .into(),
    );
    w.set_col_note(
        if songs.list.is_empty() {
            "No tracks yet: add music in openDJ and it shows up here."
        } else {
            "No tracks match."
        }
        .into(),
    );
    p.shown = matching.into_iter().take(SHOWN).collect();
    let col: Vec<ColRow> = p
        .shown
        .iter()
        .map(|&i| {
            let s = &songs.list[i];
            let (image, has) = cover(Some(s));
            ColRow {
                title: s.title.as_str().into(),
                artist: s.artist.as_str().into(),
                cover: image,
                has_cover: has,
                bpm: bpm_text(s.bpm).into(),
                key: s.key_text().into(),
                length: arrange_ui::clock(s.duration).into(),
            }
        })
        .collect();
    sync(w.get_col_songs(), col, |m| w.set_col_songs(m));
}

/// Puts `rows` in the model in place, so a press on a row survives.
fn sync<T: Clone + PartialEq + 'static>(model: ModelRc<T>, rows: Vec<T>, set: impl Fn(ModelRc<T>)) {
    if let Some(vm) = model.as_any().downcast_ref::<VecModel<T>>() {
        if vm.row_count() == rows.len() {
            for (i, r) in rows.into_iter().enumerate() {
                if vm.row_data(i).as_ref() != Some(&r) {
                    vm.set_row_data(i, r);
                }
            }
            return;
        }
    }
    set(ModelRc::new(VecModel::from(rows)));
}

/// A Tracklist row clicked: its clip selected, the playhead and the view
/// on it.
pub fn select_row(w: &AppWindow, c: &Controls, v: &mut View, row: usize) {
    let Some((e, _)) = c.songs().into_iter().nth(row) else {
        return;
    };
    v.selected = Some((e.track, e.index));
    c.locate(e.start);
    w.set_arr_view_start((e.start - 8.0).max(0.0) as f32);
    v.dirty();
}

/// What a drop asks for, before any audio is read.
enum Drop {
    Move {
        from: usize,
        to: usize,
    },
    Add {
        song: Box<Song>,
        at: usize,
        swap: bool,
    },
}

/// A song let go over the Tracklist or a clip.
pub fn dropped(w: &AppWindow, c: &Arc<Controls>, p: &Panel, tempo: f64, playing: bool) {
    let d = w.global::<SongDrag>();
    let (mode, place) = (d.get_mode(), d.get_place());
    let list = c.songs();
    let drop = if let Ok(from) = usize::try_from(d.get_from_row()) {
        match (mode, usize::try_from(place)) {
            (1, Ok(to)) => Some(Drop::Move { from, to }),
            _ => None,
        }
    } else {
        let song = usize::try_from(d.get_song())
            .ok()
            .and_then(|i| p.shown.get(i))
            .and_then(|&i| collection::songs().and_then(|s| s.list.get(i).cloned()));
        let at = match mode {
            1 | 2 => usize::try_from(place).ok(),
            3 => {
                let (t, i) = (d.get_track(), d.get_clip());
                list.iter()
                    .position(|(e, _)| e.track as i32 == t && e.index as i32 == i)
            }
            _ => None,
        };
        song.zip(at).map(|(song, at)| Drop::Add {
            song: Box::new(song),
            at,
            swap: mode != 1,
        })
    };
    match drop {
        Some(Drop::Move { from, to }) => {
            if let Some(at) = c.edit_tracklist(Edit::Move { from, to }) {
                after_edit(w, c, at, playing);
            }
        }
        Some(Drop::Add { .. }) if !c.can_add_songs() => {
            w.set_tl_busy("Songs need audio tracks: File › New Mixed Set".into());
        }
        Some(Drop::Add { song, at, swap }) => {
            let note = format!("Reading {}…", song.title);
            w.set_tl_busy(note.into());
            let (c, weak) = (c.clone(), w.as_weak());
            let _ = std::thread::Builder::new()
                .name("studio-add-song".into())
                .spawn(move || {
                    let mut placed = song.placed(tempo);
                    let ok = collection::load(&mut placed);
                    let _ = slint::invoke_from_event_loop(move || {
                        let Some(w) = weak.upgrade() else { return };
                        w.set_tl_busy("".into());
                        if !ok {
                            w.set_tl_busy(format!("Couldn't read {}", song.title).into());
                            return;
                        }
                        let edit = if swap {
                            Edit::Swap { at, placed }
                        } else {
                            Edit::Insert { at, placed }
                        };
                        if let Some(at) = c.edit_tracklist(edit) {
                            w.set_arrangement_shown(true);
                            after_edit(&w, &c, at, playing);
                        }
                    });
                });
        }
        None => {}
    }
}

/// The song an edit was about, selected; asks the Arrangement to show it.
fn after_edit(w: &AppWindow, c: &Controls, at: usize, playing: bool) {
    // Stopped, every track plays the Arrangement again, so the edit is
    // heard (and its clips aren't greyed).
    if !playing {
        c.back_to_arrangement();
    }
    if let Some((e, _)) = c.songs().into_iter().nth(at) {
        w.invoke_tl_edited(e.track as i32, e.index as i32);
        w.set_arr_view_start((e.start - MIX_BEATS).max(0.0) as f32);
    }
}
