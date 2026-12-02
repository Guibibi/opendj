//! DJ Mixer: one channel of openDJ's mixer as a device, so a recorded set
//! rebuilt in the Arrangement sounds like the recording. It runs openDJ's
//! own DSP in openDJ's order: the trim, the three-band isolator EQ (a band
//! turned fully down is killed), the deck's filter (low-pass to the left,
//! high-pass to the right) and the channel fader.
//!
//! Its settings are in the units a panel shows (dB, -100..100 % for the
//! filter); [`DjMixerSettings::from_control`] turns the values openDJ's
//! control log records into them, so the log's moves become automation.

use opendj_engine::dsp::{Isolator, SweepFilter};

use crate::devices::{from_db, Param, Unit};

/// The trim's range, dB (openDJ's pregain runs 0..4, so +12 dB at the top).
pub const GAIN_DB: (f32, f32) = (-24.0, 12.0);
/// An EQ band's range, dB; the bottom kills the band.
pub const EQ_DB: (f32, f32) = (-40.0, 12.0);
/// Per-frame glide of the gains: about 5 ms at 48 kHz, so moves don't zip.
const GLIDE: f32 = 0.004;

/// The settings, in order: [`DjMixerSettings::params`] takes the same
/// indices.
pub const GAIN: usize = 0;
pub const HIGH: usize = 1;
pub const MID: usize = 2;
pub const LOW: usize = 3;
pub const FILTER: usize = 4;
pub const FADER: usize = 5;

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DjMixerSettings {
    pub gain_db: f32,
    pub high_db: f32,
    pub mid_db: f32,
    pub low_db: f32,
    /// -1 (low-pass closed) .. 0 (off) .. 1 (high-pass closed).
    pub filter: f32,
    /// The channel fader's gain, 0..1.
    pub fader: f32,
}

impl Default for DjMixerSettings {
    fn default() -> Self {
        DjMixerSettings {
            gain_db: 0.0,
            high_db: 0.0,
            mid_db: 0.0,
            low_db: 0.0,
            filter: 0.0,
            fader: 1.0,
        }
    }
}

/// A linear gain in dB, held to `range` (0 is its bottom).
fn to_db(v: f64, range: (f32, f32)) -> f32 {
    if v <= 0.0 {
        range.0
    } else {
        (20.0 * v.log10() as f32).clamp(range.0, range.1)
    }
}

/// An EQ band's gain: its bottom is silence.
fn band_gain(db: f32) -> f32 {
    if db <= EQ_DB.0 + 0.05 {
        0.0
    } else {
        from_db(db)
    }
}

impl DjMixerSettings {
    pub fn summary(&self) -> String {
        let mut parts = Vec::new();
        if self.gain_db.abs() > 0.05 {
            parts.push(format!("trim {:+.1} dB", self.gain_db));
        }
        let bands = [
            ("high", self.high_db),
            ("mid", self.mid_db),
            ("low", self.low_db),
        ];
        for (name, db) in bands {
            if db <= EQ_DB.0 + 0.05 {
                parts.push(format!("{name} killed"));
            } else if db.abs() > 0.05 {
                parts.push(format!("{name} {db:+.1} dB"));
            }
        }
        if self.filter.abs() > 0.005 {
            parts.push(format!("filter {:+.0}%", self.filter * 100.0));
        }
        if parts.is_empty() {
            "Flat".into()
        } else {
            parts.join(" · ")
        }
    }

    pub fn params(&self) -> Vec<Param> {
        vec![
            Param::knob("Gain", self.gain_db, GAIN_DB.0, GAIN_DB.1, Unit::Db).bipolar(),
            Param::knob("High", self.high_db, EQ_DB.0, EQ_DB.1, Unit::Db).bipolar(),
            Param::knob("Mid", self.mid_db, EQ_DB.0, EQ_DB.1, Unit::Db).bipolar(),
            Param::knob("Low", self.low_db, EQ_DB.0, EQ_DB.1, Unit::Db).bipolar(),
            Param::knob("Filter", self.filter, -1.0, 1.0, Unit::Percent).bipolar(),
            Param::knob("Fader", self.fader, 0.0, 1.0, Unit::Percent),
        ]
    }

    /// Never allocates, so the audio thread runs it too.
    pub fn set(&mut self, i: usize, v: f32) {
        match i {
            GAIN => self.gain_db = v.clamp(GAIN_DB.0, GAIN_DB.1),
            HIGH => self.high_db = v.clamp(EQ_DB.0, EQ_DB.1),
            MID => self.mid_db = v.clamp(EQ_DB.0, EQ_DB.1),
            LOW => self.low_db = v.clamp(EQ_DB.0, EQ_DB.1),
            FILTER => self.filter = v.clamp(-1.0, 1.0),
            FADER => self.fader = v.clamp(0.0, 1.0),
            _ => {}
        }
    }

    /// The setting an openDJ control drives, and its value in the
    /// setting's units: `[Channel1],pregain` to the trim, the EQ rack's
    /// `parameter1..3` (and their kills) to the bands, the quick effect's
    /// `super1` to the filter, `[Channel1],volume` to the fader. `item` is
    /// the control's name in its group, `v` its value.
    pub fn from_control(group: &str, item: &str, v: f64) -> Option<(usize, f32)> {
        if group.starts_with("[Channel") {
            return match item {
                "pregain" => Some((GAIN, to_db(v, GAIN_DB))),
                "volume" => Some((FADER, v.clamp(0.0, 1.0) as f32)),
                _ => None,
            };
        }
        if group.starts_with("[EqualizerRack") {
            let band = match item {
                "parameter1" | "button_parameter1" => LOW,
                "parameter2" | "button_parameter2" => MID,
                "parameter3" | "button_parameter3" => HIGH,
                _ => return None,
            };
            // A kill pressed is the band at its bottom; let go, the
            // knob's value comes back with its own change.
            if item.starts_with("button_") {
                return (v > 0.5).then_some((band, EQ_DB.0));
            }
            return Some((band, to_db(v, EQ_DB)));
        }
        if group.starts_with("[QuickEffectRack") && item == "super1" {
            return Some((FILTER, ((v - 0.5) * 2.0).clamp(-1.0, 1.0) as f32));
        }
        None
    }
}

/// The device as the audio thread runs it.
pub struct DjMixer {
    s: DjMixerSettings,
    eq: Isolator,
    filter: SweepFilter,
    /// The trim, the three bands (low, mid, high) and the fader, gliding.
    now: [f32; 5],
}

impl DjMixer {
    pub fn new(s: &DjMixerSettings, rate: f64) -> DjMixer {
        let mut m = DjMixer {
            s: s.clone(),
            eq: Isolator::new(rate),
            filter: SweepFilter::new(rate),
            now: [0.0; 5],
        };
        m.now = m.targets();
        m.filter.set(0.5 + s.filter as f64 * 0.5);
        m
    }

    fn targets(&self) -> [f32; 5] {
        [
            from_db(self.s.gain_db),
            band_gain(self.s.low_db),
            band_gain(self.s.mid_db),
            band_gain(self.s.high_db),
            self.s.fader,
        ]
    }

    pub fn set(&mut self, i: usize, v: f32) {
        self.s.set(i, v);
        if i == FILTER {
            self.filter.set(0.5 + self.s.filter as f64 * 0.5);
        }
    }

    pub fn process(&mut self, buf: &mut [[f32; 2]]) {
        let to = self.targets();
        for f in buf.iter_mut() {
            for (n, t) in self.now.iter_mut().zip(to) {
                *n += (t - *n) * GLIDE;
                if (t - *n).abs() < 1e-6 {
                    *n = t;
                }
            }
            let [pre, lo, mid, hi, fader] = self.now;
            let s = [f[0] * pre, f[1] * pre];
            let s = self.eq.process(s, [lo, mid, hi]);
            let s = self.filter.process(s);
            *f = [s[0] * fader, s[1] * fader];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rms_of(hz: f32, s: &DjMixerSettings) -> f32 {
        let rate = 48_000.0;
        let mut m = DjMixer::new(s, rate as f64);
        let mut buf: Vec<[f32; 2]> = (0..48_000)
            .map(|i| {
                let v = (i as f32 * hz * std::f32::consts::TAU / rate).sin();
                [v, v]
            })
            .collect();
        m.process(&mut buf);
        let tail = &buf[24_000..];
        (tail.iter().map(|f| f[0] * f[0]).sum::<f32>() / tail.len() as f32).sqrt()
    }

    #[test]
    fn flat_passes_and_a_killed_band_is_gone() {
        let flat = DjMixerSettings::default();
        let unity = std::f32::consts::FRAC_1_SQRT_2;
        assert!((rms_of(1_000.0, &flat) - unity).abs() < 0.02);
        let killed = DjMixerSettings {
            low_db: EQ_DB.0,
            ..flat.clone()
        };
        assert!(rms_of(60.0, &killed) < 0.02);
        assert!((rms_of(8_000.0, &killed) - unity).abs() < 0.03);
        let down = DjMixerSettings { fader: 0.5, ..flat };
        assert!((rms_of(1_000.0, &down) - unity * 0.5).abs() < 0.02);
    }

    #[test]
    fn opendj_controls_become_settings() {
        assert_eq!(
            DjMixerSettings::from_control("[Channel1]", "pregain", 4.0),
            Some((GAIN, 12.0))
        );
        let (i, db) =
            DjMixerSettings::from_control("[EqualizerRack1_[Channel2]_Effect1]", "parameter1", 0.0)
                .unwrap();
        assert_eq!((i, db), (LOW, EQ_DB.0));
        assert_eq!(
            DjMixerSettings::from_control("[QuickEffectRack1_[Channel1]]", "super1", 0.75),
            Some((FILTER, 0.5))
        );
        assert_eq!(
            DjMixerSettings::from_control("[Channel1]", "volume", 0.8),
            Some((FADER, 0.8))
        );
        assert_eq!(
            DjMixerSettings::from_control("[Channel1]", "rate", 0.1),
            None
        );
    }
}
