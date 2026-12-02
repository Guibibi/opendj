//! Ableton Link, or a stand-in for builds without it.
//!
//! The full app uses `rusty_link`. openDJ Lite (the Mac App Store build)
//! can't carry Link's GPL code, so its engine is built with the `no-link`
//! feature; builds without the `link` feature (Studio, which runs Link
//! itself) get the same stand-in below: a session that is never on, the
//! same host clock MIDI clock out and the hardware synths time against, and
//! a host time filter of its own.

#[cfg(all(feature = "link", not(feature = "no-link")))]
pub(crate) use rusty_link::{AblLink, HostTimeFilter, SessionState};

#[cfg(any(feature = "no-link", not(feature = "link")))]
pub(crate) use stand_in::{AblLink, HostTimeFilter, SessionState};

#[cfg(any(feature = "no-link", not(feature = "link")))]
mod stand_in {
    use std::collections::VecDeque;
    use std::sync::OnceLock;
    use std::time::Instant;

    /// A Link session that never joins one: off, with no peers.
    pub(crate) struct AblLink {
        tempo: f64,
    }

    impl AblLink {
        pub(crate) fn new(bpm: f64) -> Self {
            Self { tempo: bpm }
        }

        /// Microseconds on a steady clock, as Link's host clock.
        pub(crate) fn clock_micros(&self) -> i64 {
            static START: OnceLock<Instant> = OnceLock::new();
            START.get_or_init(Instant::now).elapsed().as_micros() as i64
        }

        pub(crate) fn is_enabled(&self) -> bool {
            false
        }

        pub(crate) fn enable(&self, _enable: bool) {}

        pub(crate) fn num_peers(&self) -> u64 {
            0
        }

        pub(crate) fn capture_audio_session_state(&self, state: &mut SessionState) {
            state.tempo = self.tempo;
        }

        pub(crate) fn commit_audio_session_state(&self, _state: &SessionState) {}

        #[allow(dead_code)]
        pub(crate) fn capture_app_session_state(&self, state: &mut SessionState) {
            state.tempo = self.tempo;
        }

        #[allow(dead_code)]
        pub(crate) fn commit_app_session_state(&self, _state: &SessionState) {}
    }

    /// A session's tempo and beat timeline: `beat` at `time` (µs).
    pub(crate) struct SessionState {
        tempo: f64,
        beat: f64,
        time: i64,
    }

    impl SessionState {
        pub(crate) fn new() -> Self {
            Self {
                tempo: 120.0,
                beat: 0.0,
                time: 0,
            }
        }

        pub(crate) fn tempo(&self) -> f64 {
            self.tempo
        }

        pub(crate) fn set_tempo(&mut self, bpm: f64, at_time: i64) {
            self.beat = self.beat_at_time(at_time, 1.0);
            self.time = at_time;
            self.tempo = bpm;
        }

        pub(crate) fn beat_at_time(&self, time: i64, _quantum: f64) -> f64 {
            self.beat + (time - self.time) as f64 / 60e6 * self.tempo
        }

        pub(crate) fn force_beat_at_time(&mut self, beat: f64, time: i64, _quantum: f64) {
            self.beat = beat;
            self.time = time;
        }
    }

    /// Smooths the host time a buffer is rendered at: a straight line
    /// fitted, by least squares, through the last points of (frames
    /// rendered, host time), so scheduling jitter doesn't reach the clock.
    pub(crate) struct HostTimeFilter {
        points: VecDeque<(f64, f64)>,
    }

    /// Points the line is fitted through.
    const POINTS: usize = 512;

    impl HostTimeFilter {
        pub(crate) fn new() -> Self {
            Self {
                points: VecDeque::with_capacity(POINTS),
            }
        }

        pub(crate) fn sample_time_to_host_time(
            &mut self,
            clock_micros: i64,
            sample_clock: u64,
        ) -> i64 {
            if self.points.len() == POINTS {
                self.points.pop_front();
            }
            self.points
                .push_back((sample_clock as f64, clock_micros as f64));
            let n = self.points.len() as f64;
            if n < 2.0 {
                return clock_micros;
            }
            let (sx, sy) = self
                .points
                .iter()
                .fold((0.0, 0.0), |(a, b), &(x, y)| (a + x, b + y));
            let (mx, my) = (sx / n, sy / n);
            let (mut sxy, mut sxx) = (0.0, 0.0);
            for &(x, y) in &self.points {
                sxy += (x - mx) * (y - my);
                sxx += (x - mx) * (x - mx);
            }
            if sxx == 0.0 {
                return clock_micros;
            }
            let slope = sxy / sxx;
            (my + slope * (sample_clock as f64 - mx)).round() as i64
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn filter_follows_a_steady_clock_through_jitter() {
            let mut f = HostTimeFilter::new();
            let mut last = 0;
            for i in 0..1000u64 {
                // 512 frames at 48 kHz, with ±300 µs of jitter.
                let truth = (i as f64 * 512.0 / 48_000.0 * 1e6) as i64;
                let jitter = if i % 2 == 0 { 300 } else { -300 };
                last = f.sample_time_to_host_time(truth + jitter, i * 512);
                if i > 100 {
                    assert!((last - truth).abs() < 100, "{last} vs {truth}");
                }
            }
            assert!(last > 0);
        }

        #[test]
        fn session_counts_beats_at_its_tempo() {
            let mut s = SessionState::new();
            s.set_tempo(120.0, 0);
            s.force_beat_at_time(4.0, 1_000_000, 4.0);
            assert!((s.beat_at_time(1_500_000, 4.0) - 5.0).abs() < 1e-9);
            assert!(!AblLink::new(120.0).is_enabled());
        }
    }
}
