//! Times the library with many made-up tracks, to see how far it scales:
//! the first scan, loading at startup, memory, searching as the DJ types,
//! and how long a small save waits while a scan holds the database.
//!
//! `cargo run --release -p library-bench -- 10000 30000 100000`
//!
//! It writes empty files and a library under a temporary folder (or
//! `--dir <folder>`) and removes them afterwards. Nothing here runs in CI
//! beyond a small smoke test, as 100,000 tracks need a few hundred MB.

use std::alloc::{GlobalAlloc, Layout, System};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use opendj_engine::beats::{BeatGrid, GridMarker};
use opendj_engine::{Hotcue, Source, Track, TrackTag};
use opendj_library::query::{self, Context, Indexed, Query};
use opendj_library::Library;

/// Counts the bytes allocated now, for what the tracks take in memory.
struct Counting;

static LIVE: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        LIVE.fetch_add(l.size(), Ordering::Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        LIVE.fetch_sub(l.size(), Ordering::Relaxed);
        System.dealloc(p, l)
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, new: usize) -> *mut u8 {
        LIVE.fetch_add(new, Ordering::Relaxed);
        LIVE.fetch_sub(l.size(), Ordering::Relaxed);
        System.realloc(p, l, new)
    }
}

#[global_allocator]
static ALLOC: Counting = Counting;

fn live() -> usize {
    LIVE.load(Ordering::Relaxed)
}

/// A small, repeatable random number source.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 33
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    fn pick<'a>(&mut self, from: &[&'a str]) -> &'a str {
        from[self.below(from.len())]
    }
}

const SYLLABLES: &[&str] = &[
    "ka", "lo", "mi", "ra", "ven", "tor", "sa", "nu", "bel", "dax", "or", "fen", "li", "mar", "zo",
    "quin", "te", "vo", "ash", "rin", "el", "dor", "pha", "sky",
];
const WORDS: &[&str] = &[
    "Night", "Drive", "Echo", "Deep", "Sunrise", "Lost", "Signal", "Ocean", "Fire", "Dream",
    "Pulse", "Gravity", "Velvet", "Shadow", "Golden", "Riot", "Silent", "Electric", "Wild",
    "Glass", "Heart", "Motion", "River", "Static", "Neon", "Summer", "Ghost", "Higher",
];
const GENRES: &[&str] = &[
    "House",
    "Deep House",
    "Techno",
    "Melodic Techno",
    "Tech House",
    "Disco",
    "Afro House",
    "Progressive House",
    "Drum & Bass",
    "Hip-Hop",
    "Ambient",
    "Breaks",
    "Trance",
    "Pop",
];
const KEYS: &[&str] = &[
    "1A", "2A", "3A", "4A", "5A", "6A", "7A", "8A", "9A", "10A", "11A", "12A", "1B", "2B", "3B",
    "4B", "5B", "6B", "7B", "8B", "9B", "10B", "11B", "12B",
];
const MOODS: &[&str] = &[
    "dreamy",
    "dark",
    "uplifting",
    "groovy",
    "peak",
    "warmup",
    "vocal",
];

fn name(rng: &mut Rng, syllables: usize) -> String {
    let mut s = String::new();
    for _ in 0..syllables {
        s.push_str(rng.pick(SYLLABLES));
    }
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => s,
    }
}

/// `n` made-up tracks with files under `music`, about as full as a
/// tagged collection: artist, title, album, genre, comment, label, key
/// and tempo, a few tags. One in a thousand is by "Nils Frahm".
fn fake_tracks(n: usize, music: &Path, group: i64) -> Vec<Track> {
    let mut rng = Rng(42);
    let artists: Vec<String> = (0..n / 8 + 1)
        .map(|i| {
            if i % 125 == 0 {
                "Nils Frahm".to_string()
            } else {
                format!("{} {}", name(&mut rng, 2), name(&mut rng, 3))
            }
        })
        .collect();
    (0..n)
        .map(|i| {
            let artist = artists[rng.below(artists.len())].clone();
            let title = format!(
                "{} {}{}",
                rng.pick(WORDS),
                rng.pick(WORDS),
                if rng.below(3) == 0 {
                    format!(" ({} Remix)", name(&mut rng, 2))
                } else {
                    String::new()
                }
            );
            let album = format!("{} {}", rng.pick(WORDS), rng.pick(WORDS));
            let folder = music.join(format!("{:03}", i % 500)).join(&artist);
            let path = folder.join(format!("{i:06} {title}.mp3"));
            let mut info = opendj_engine::LibraryInfo {
                comment: format!("{} energy, {}", rng.below(10), rng.pick(WORDS)),
                label: format!("{} Records", name(&mut rng, 2)),
                year: format!("{}", 1990 + rng.below(36)),
                ..Default::default()
            };
            info.tags = (0..rng.below(3) + 1)
                .map(|_| TrackTag {
                    group,
                    name: rng.pick(MOODS).to_string(),
                })
                .collect();
            info.tags.dedup();
            Track {
                id: 0,
                artist,
                title,
                album,
                genre: rng.pick(GENRES).to_string(),
                rating: rng.below(6) as u8,
                bpm: 90.0 + rng.below(80) as f64 + rng.below(10) as f64 / 10.0,
                key: rng.pick(KEYS).to_string(),
                duration: 180.0 + rng.below(300) as f64,
                first_beat: 0.0,
                grid: BeatGrid::default(),
                source: Source::File(path),
                waveform: Default::default(),
                audio: None,
                cover: None,
                info,
            }
        })
        .collect()
}

fn ms(d: Duration) -> String {
    let ms = d.as_secs_f64() * 1000.0;
    if ms < 10.0 {
        format!("{ms:.2} ms")
    } else {
        format!("{ms:.0} ms")
    }
}

fn mb(bytes: usize) -> String {
    format!("{:.0} MB", bytes as f64 / 1_000_000.0)
}

fn median(mut times: Vec<Duration>) -> Duration {
    times.sort();
    times[times.len() / 2]
}

/// What one run measured.
#[derive(Default)]
pub struct Report {
    pub lines: Vec<(String, String)>,
}

impl Report {
    fn add(&mut self, what: impl Into<String>, value: impl Into<String>) {
        let (what, value) = (what.into(), value.into());
        println!("  {what:<52} {value}");
        self.lines.push((what, value));
    }
}

/// How each search goes, as the browser runs it on every key: through
/// every track, and again a letter off when nothing matched.
const SEARCHES: &[&str] = &[
    "f",
    "fr",
    "fra",
    "frah",
    "frahm",
    "deep night",
    "artist:frahm",
    "bpm:120-125 genre:house",
    "~key:8A ~bpm:124",
    "tag:dreamy -genre:techno",
    "frahn",
    "qqqqxz",
];

pub fn run(n: usize, dir: &Path) -> Report {
    let mut report = Report::default();
    println!("\n{n} tracks");
    let music = dir.join("music");
    let db_path = dir.join("library.sqlite");
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(&music).unwrap();

    // The files, empty: only their names and times matter here.
    let group = {
        let db = Library::open(&db_path).unwrap();
        match db.tag_groups().unwrap().first() {
            Some(g) => g.id,
            None => db.add_tag_group("Mood").unwrap(),
        }
    };
    let scanned = fake_tracks(n, &music, group);
    for t in &scanned {
        if let Source::File(p) = &t.source {
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::File::create(p).unwrap();
        }
    }

    // The first scan brings every track in, in one write.
    let mut db = Library::open(&db_path).unwrap();
    let t = Instant::now();
    let r = db.sync(&scanned).unwrap();
    assert_eq!(r.added, n);
    report.add("First scan into the library (write held)", ms(t.elapsed()));

    // Cues on half the tracks, a grid and tags on all, as a DJ's library has.
    let ids: Vec<usize> = db
        .all_tracks(|_| true)
        .unwrap()
        .iter()
        .map(|t| t.id)
        .collect();
    let t = Instant::now();
    for (i, (&id, track)) in ids.iter().zip(&scanned).enumerate() {
        db.save_tags(id, &track.info).unwrap();
        if i % 2 == 0 {
            let cues: Vec<Hotcue> = (0..4)
                .map(|c| Hotcue {
                    number: c,
                    seconds: 16.0 * c as f64,
                    ..Default::default()
                })
                .collect();
            db.save_cues(id, &cues).unwrap();
        }
        if i % 10 == 0 {
            let grid = BeatGrid::new(vec![
                GridMarker {
                    seconds: 0.1,
                    bpm: track.bpm,
                },
                GridMarker {
                    seconds: 120.0,
                    bpm: track.bpm + 0.5,
                },
            ]);
            db.save_grid(id, &grid, track.bpm).unwrap();
        }
    }
    println!("  (filled in tags, cues and grids in {})", ms(t.elapsed()));
    let size = std::fs::metadata(&db_path).map(|m| m.len()).unwrap_or(0)
        + std::fs::metadata(dir.join("library.sqlite-wal"))
            .map(|m| m.len())
            .unwrap_or(0);
    report.add("Library file size", mb(size as usize));
    drop(db);

    // Startup: open, read every track (checking each file is there), and
    // fold the text for searching, as the app does before its window shows.
    let before = live();
    let t = Instant::now();
    let db = Library::open(&db_path).unwrap();
    let tracks: Vec<Arc<Track>> = db
        .all_tracks(Path::exists)
        .unwrap()
        .into_iter()
        .map(Arc::new)
        .collect();
    let load = t.elapsed();
    let track_bytes = live() - before;
    let t = Instant::now();
    let indexed: Vec<Indexed> = tracks.iter().map(|t| Indexed::new(t)).collect();
    let index_time = t.elapsed();
    let index_bytes = live() - before - track_bytes;
    report.add("Load all tracks at startup (files on local disk)", ms(load));
    report.add("Fold text for search (Indexed)", ms(index_time));
    let t = Instant::now();
    let dupes = query::duplicates(tracks.iter().map(|t| &**t));
    report.add("Find duplicates (query::duplicates)", ms(t.elapsed()));
    report.add(
        "Memory: tracks",
        format!("{} ({} per track)", mb(track_bytes), track_bytes / n),
    );
    report.add(
        "Memory: search text",
        format!("{} ({} per track)", mb(index_bytes), index_bytes / n),
    );

    // The same with no file check (the cost of the check itself), and with
    // the music drive gone: every file is then marked missing.
    let t = Instant::now();
    let _ = db.all_tracks(|_| true).unwrap();
    let no_check = t.elapsed();
    report.add("Load with no file check", ms(no_check));
    let gone = dir.join("music-unplugged");
    std::fs::rename(&music, &gone).unwrap();
    let t = Instant::now();
    let missing = db.all_tracks(Path::exists).unwrap();
    report.add("Load with the music drive unplugged", ms(t.elapsed()));
    assert!(missing.iter().all(|t| t.info.missing));
    drop(missing);
    std::fs::rename(&gone, &music).unwrap();
    // A slow drive: each check waits as long as one network round trip.
    // Timed on a slice and scaled, so the bench doesn't sleep for minutes.
    let per_check = Duration::from_micros(500);
    let sample = 2000.min(n);
    let t = Instant::now();
    for tr in tracks.iter().take(sample) {
        if let Source::File(p) = &tr.source {
            std::thread::sleep(per_check);
            let _ = p.exists();
        }
    }
    let slow = t.elapsed().as_secs_f64() / sample as f64 * n as f64;
    report.add(
        "Load, slow drive (0.5 ms per file check, scaled)",
        ms(no_check + Duration::from_secs_f64(slow)),
    );

    // Searching as the DJ types: every track, then a letter off when
    // nothing matched, then sorting what matched by artist.
    let cx = Context {
        now: 1_764_600_000,
        duplicates: Some(&dupes),
        ..Default::default()
    };
    for text in SEARCHES {
        let mut found = 0;
        let mut loose = false;
        let times: Vec<Duration> = (0..5)
            .map(|_| {
                let t = Instant::now();
                let q = Query::parse(text);
                let mut hits: Vec<usize> = (0..tracks.len())
                    .filter(|&i| q.matches(&tracks[i], &indexed[i], &cx))
                    .collect();
                if hits.is_empty() {
                    if let Some(l) = q.loosened() {
                        loose = true;
                        hits = (0..tracks.len())
                            .filter(|&i| l.matches(&tracks[i], &indexed[i], &cx))
                            .collect();
                    }
                }
                hits.sort_by(|&a, &b| tracks[a].artist.cmp(&tracks[b].artist));
                found = hits.len();
                t.elapsed()
            })
            .collect();
        report.add(
            format!(
                "Search {text:?} ({found} found{})",
                if loose { ", a letter off" } else { "" }
            ),
            ms(median(times)),
        );
    }

    // A small save (a rating) while a rescan holds the write: how long it
    // waits. The rescan checks every file's time inside its write.
    let rescan = scanned.clone();
    let path = db_path.clone();
    let started = Arc::new(AtomicBool::new(false));
    let flag = started.clone();
    let scan = std::thread::spawn(move || {
        let mut db = Library::open(&path).unwrap();
        flag.store(true, Ordering::SeqCst);
        let t = Instant::now();
        db.sync(&rescan).unwrap();
        t.elapsed()
    });
    while !started.load(Ordering::SeqCst) {
        std::thread::yield_now();
    }
    std::thread::sleep(Duration::from_millis(5));
    let mut waits = Vec::new();
    let mut failed = 0;
    while !scan.is_finished() || waits.is_empty() {
        let t = Instant::now();
        // Past the 5 s busy timeout the save fails with "database is locked".
        if db.set_rating(ids[waits.len() % ids.len()], 3).is_err() {
            failed += 1;
        }
        waits.push(t.elapsed());
        std::thread::sleep(Duration::from_millis(20));
    }
    let held = scan.join().unwrap();
    report.add("Rescan, nothing changed (write held)", ms(held));
    report.add(
        "Rating saved during that rescan: longest wait",
        format!(
            "{} ({} saves, {failed} failed)",
            ms(*waits.iter().max().unwrap()),
            waits.len()
        ),
    );

    // Reading (as Collection Health or a load does) doesn't hold saves up.
    let path = db_path.clone();
    let reader = std::thread::spawn(move || {
        let db = Library::open(&path).unwrap();
        let _ = db.all_tracks(|_| true).unwrap();
    });
    let mut longest = Duration::ZERO;
    while !reader.is_finished() {
        let t = Instant::now();
        db.set_rating(ids[0], 4).unwrap();
        longest = longest.max(t.elapsed());
        std::thread::sleep(Duration::from_millis(5));
    }
    reader.join().unwrap();
    report.add("Rating saved during a full read: longest wait", ms(longest));

    drop((tracks, indexed, db));
    let _ = std::fs::remove_dir_all(dir);
    report
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mut sizes = Vec::new();
    let mut dir = std::env::temp_dir().join(format!("opendj-library-bench-{}", std::process::id()));
    while let Some(a) = args.next() {
        if a == "--dir" {
            dir = PathBuf::from(args.next().expect("--dir takes a folder"));
        } else {
            sizes.push(
                a.replace([',', '_'], "")
                    .parse::<usize>()
                    .expect("a number of tracks"),
            );
        }
    }
    if sizes.is_empty() {
        sizes = vec![10_000, 30_000, 100_000];
    }
    for n in sizes {
        run(n, &dir);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn runs_on_a_small_library() {
        let dir =
            std::env::temp_dir().join(format!("opendj-library-bench-test-{}", std::process::id()));
        let report = super::run(300, &dir);
        assert!(report.lines.len() > 10);
        assert!(!dir.exists());
    }
}
