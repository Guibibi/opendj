//! Background AI phrase detection (`allin1` / Harmonix Set).
//!
//! Runs the pure-Rust 8-fold `allin1` neural structure ensemble on selected
//! tracks (1 track, a selection, or a whole playlist), reusing cached HQ stems
//! when present or separating with HTDemucs first. Results are persisted with
//! `source = 'allin1'` (`detected = false`) so energy-based detection never
//! overwrites them, and any loaded deck showing the track refreshes live.

use std::collections::{HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use opendj_engine::allin1::{self, Stage};
use opendj_engine::background::{self, Task};
use opendj_engine::{phrases, Marker, Source, Track};

use super::Browser;

struct Job {
    id: usize,
    path: PathBuf,
    track: Arc<Track>,
}

enum Msg {
    Started(usize),
    Finished {
        id: usize,
        result: Result<Vec<Marker>, String>,
    },
    AllDone {
        cancelled: bool,
    },
}

const STAGE_IDLE: u8 = 0;
const STAGE_DOWNLOADING: u8 = 1;
const STAGE_SEPARATING: u8 = 2;
const STAGE_ANALYZING: u8 = 3;

fn stage_code(s: Stage) -> u8 {
    match s {
        Stage::Downloading => STAGE_DOWNLOADING,
        Stage::Separating => STAGE_SEPARATING,
        Stage::Analyzing => STAGE_ANALYZING,
    }
}

fn stage_text(code: u8) -> &'static str {
    match code {
        STAGE_DOWNLOADING => "Downloading model…",
        STAGE_SEPARATING => "Separating stems…",
        STAGE_ANALYZING => "Analyzing structure…",
        _ => "",
    }
}

pub(super) struct Running {
    rx: Receiver<Msg>,
    queue: Arc<Mutex<VecDeque<Job>>>,
    queued_ids: Arc<Mutex<HashSet<usize>>>,
    cancel: Arc<AtomicBool>,
    stage: Arc<AtomicU8>,
    done: usize,
    total: Arc<AtomicUsize>,
    current_id: Option<usize>,
    started: Instant,
    failed: Vec<String>,
}

#[derive(Default)]
pub(super) struct State {
    running: Option<Running>,
}

impl Browser {
    /// Queues neural (`allin1`) phrase detection for the picked rows `first..=last`.
    pub(super) fn detect_ai_phrases_rows(&mut self, first: i32, last: i32) {
        let picked = self.picked_rows(first, last);
        if picked.is_empty() {
            return;
        }
        let mut jobs = Vec::new();
        for idx in picked {
            let Some(track) = self.library.get(idx).cloned() else {
                continue;
            };
            let Source::File(path) = &track.source else {
                continue;
            };
            jobs.push(Job {
                id: track.id,
                path: path.clone(),
                track,
            });
        }
        if jobs.is_empty() {
            self.engine
                .alert("AI phrase detection requires local audio files.".into());
            return;
        }

        // If a batch is already running, append any tracks not already queued.
        if let Some(run) = &mut self.ai_phrases.running {
            let mut q = run.queue.lock().unwrap();
            let mut seen = run.queued_ids.lock().unwrap();
            let mut added = 0usize;
            for job in jobs {
                if seen.insert(job.id) {
                    q.push_back(job);
                    added += 1;
                }
            }
            if added > 0 {
                run.total.fetch_add(added, Ordering::Relaxed);
                self.tasks_shown.at = None;
            }
            return;
        }

        let mut seen = HashSet::with_capacity(jobs.len());
        let mut deque = VecDeque::with_capacity(jobs.len());
        for job in jobs {
            if seen.insert(job.id) {
                deque.push_back(job);
            }
        }
        let count = deque.len();
        let queue = Arc::new(Mutex::new(deque));
        let queued_ids = Arc::new(Mutex::new(seen));
        let cancel = Arc::new(AtomicBool::new(false));
        let stage = Arc::new(AtomicU8::new(STAGE_IDLE));
        let total = Arc::new(AtomicUsize::new(count));
        let (tx, rx) = mpsc::channel();

        let q_worker = queue.clone();
        let c_worker = cancel.clone();
        let s_worker = stage.clone();
        std::thread::Builder::new()
            .name("ai-phrases".into())
            .spawn(move || {
                background::lower_priority();
                let mut cancelled = false;
                loop {
                    if c_worker.load(Ordering::Relaxed) {
                        cancelled = true;
                        break;
                    }
                    background::wait_while_held(Task::AiPhrases, || {
                        !c_worker.load(Ordering::Relaxed)
                    });
                    if c_worker.load(Ordering::Relaxed) {
                        cancelled = true;
                        break;
                    }
                    let next = q_worker.lock().unwrap().pop_front();
                    let Some(job) = next else {
                        break;
                    };
                    let _ = tx.send(Msg::Started(job.id));
                    s_worker.store(STAGE_ANALYZING, Ordering::Relaxed);

                    let result = {
                        let _heavy = background::heavy_lock();
                        allin1::analyze_file(&job.path, &|st| {
                            s_worker.store(stage_code(st), Ordering::Relaxed);
                        })
                        .map(|segs| {
                            let duration = if job.track.duration > 0.0 {
                                job.track.duration
                            } else {
                                segs.last().map_or(0.0, |s| s.end)
                            };
                            let ph = allin1::segments_to_phrases(&segs, Some(&job.track));
                            allin1::to_ai_markers(&ph, duration)
                        })
                    };
                    s_worker.store(STAGE_IDLE, Ordering::Relaxed);
                    let _ = tx.send(Msg::Finished {
                        id: job.id,
                        result,
                    });
                }
                let _ = tx.send(Msg::AllDone { cancelled });
            })
            .ok();

        self.ai_phrases.running = Some(Running {
            rx,
            queue,
            queued_ids,
            cancel,
            stage,
            done: 0,
            total,
            current_id: None,
            started: Instant::now(),
            failed: Vec::new(),
        });
        self.tasks_shown.at = None;
    }

    /// Drains finished AI phrase results, persists them to SQLite, and
    /// refreshes both the library entry and any loaded deck.
    pub fn poll_ai_phrases(&mut self) {
        let mut finished = false;
        let mut completed_results: Vec<(usize, Result<Vec<Marker>, String>)> = Vec::new();
        let mut errors_on_done: Option<(Vec<String>, bool)> = None;

        if let Some(run) = &mut self.ai_phrases.running {
            while let Ok(msg) = run.rx.try_recv() {
                match msg {
                    Msg::Started(id) => {
                        run.current_id = Some(id);
                        self.tasks_shown.at = None;
                    }
                    Msg::Finished { id, result } => {
                        run.done += 1;
                        if let Err(e) = &result {
                            run.failed.push(e.clone());
                        }
                        completed_results.push((id, result));
                        self.tasks_shown.at = None;
                    }
                    Msg::AllDone { cancelled } => {
                        finished = true;
                        errors_on_done = Some((std::mem::take(&mut run.failed), cancelled));
                    }
                }
            }
        }

        for (id, result) in completed_results {
            match result {
                Ok(markers) if !markers.is_empty() => {
                    if let (true, Some(db)) = (self.saved(), &self.db) {
                        if let Err(e) = db.save_ai_phrases(id, &markers) {
                            eprintln!("can't save AI phrases: {e}");
                        }
                    }
                    if let Some(&i) = self.index_of.get(&id) {
                        let mut updated = (*self.library[i]).clone();
                        updated.info.markers =
                            phrases::with_ai_phrases(&updated.info.markers, markers.clone());
                        self.library[i] = Arc::new(updated);
                    }
                    self.engine.set_track_phrases(id, &markers);
                }
                Ok(_) => {}
                Err(e) => {
                    eprintln!("AI phrase detection failed for track {id}: {e}");
                }
            }
        }

        if finished {
            self.ai_phrases.running = None;
            self.tasks_shown.at = None;
            if let Some((failed, cancelled)) = errors_on_done {
                if !cancelled && !failed.is_empty() {
                    self.engine.alert(format!(
                        "AI phrase detection failed for {} track(s): {}",
                        failed.len(),
                        failed[0]
                    ));
                }
            }
        }
    }

    /// Progress of the AI phrase batch for the Background panel:
    /// `(done, total, current_id, stage_label, eta)`.
    pub(super) fn ai_phrases_task(
        &self,
    ) -> Option<(usize, usize, Option<usize>, &'static str, Option<Duration>)> {
        let run = self.ai_phrases.running.as_ref()?;
        let total = run.total.load(Ordering::Relaxed).max(1);
        let stage = stage_text(run.stage.load(Ordering::Relaxed));
        let eta = if run.done > 0 {
            let elapsed = run.started.elapsed();
            let remaining = total.saturating_sub(run.done);
            Some(elapsed.mul_f64(remaining as f64 / run.done as f64))
        } else {
            None
        };
        Some((run.done, total, run.current_id, stage, eta))
    }

    /// Cancels the active AI phrase batch (called from the Background panel's Stop).
    pub(super) fn cancel_ai_phrases(&mut self) {
        if let Some(run) = &self.ai_phrases.running {
            run.cancel.store(true, Ordering::Relaxed);
            run.queue.lock().unwrap().clear();
        }
    }
}
