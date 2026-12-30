use serde::{Deserialize, Serialize};

use super::RecordingDspError;

pub const DEFAULT_A4_HZ: f32 = 440.0;
pub const MIN_A4_HZ: f32 = 430.0;
pub const MAX_A4_HZ: f32 = 450.0;
const TUNER_WINDOW_SIZE: usize = 4_096;
const TUNER_HALF_WINDOW: usize = TUNER_WINDOW_SIZE / 2;
const MIN_FREQ_HZ: f32 = 40.0;
const MAX_FREQ_HZ: f32 = 2_000.0;
const YIN_THRESHOLD: f32 = 0.15;
const MIN_RMS_THRESHOLD: f32 = 1e-4;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
pub struct TunerReading {
    pub freq_hz: f32,
    pub midi_note: u8,
    pub cents_offset: f32,
    pub confidence: f32,
    pub locked: bool,
}

#[derive(Debug, Clone)]
pub struct InputTunerAnalyzer {
    sample_rate_hz: u32,
    a4_hz: f32,
    ring: [f32; TUNER_WINDOW_SIZE],
    write_pos: usize,
    filled: usize,
    linear_scratch: [f32; TUNER_WINDOW_SIZE],
    cmndf_scratch: [f32; TUNER_HALF_WINDOW],
    last_reading: TunerReading,
}

impl InputTunerAnalyzer {
    pub fn new(sample_rate_hz: u32, a4_hz: f32) -> Result<Self, RecordingDspError> {
        if !(8_000..=192_000).contains(&sample_rate_hz) {
            return Err(RecordingDspError::InvalidSampleRate { sample_rate_hz });
        }
        if !a4_hz.is_finite() || !(MIN_A4_HZ..=MAX_A4_HZ).contains(&a4_hz) {
            return Err(RecordingDspError::InvalidReferencePitch { a4_hz });
        }
        Ok(Self {
            sample_rate_hz,
            a4_hz,
            ring: [0.0; TUNER_WINDOW_SIZE],
            write_pos: 0,
            filled: 0,
            linear_scratch: [0.0; TUNER_WINDOW_SIZE],
            cmndf_scratch: [0.0; TUNER_HALF_WINDOW],
            last_reading: TunerReading::default(),
        })
    }

    pub fn set_a4_hz(&mut self, a4_hz: f32) -> Result<(), RecordingDspError> {
        if !a4_hz.is_finite() || !(MIN_A4_HZ..=MAX_A4_HZ).contains(&a4_hz) {
            return Err(RecordingDspError::InvalidReferencePitch { a4_hz });
        }
        self.a4_hz = a4_hz;
        Ok(())
    }

    #[must_use]
    pub const fn last_reading(&self) -> TunerReading {
        self.last_reading
    }

    pub fn reset(&mut self) {
        self.ring.fill(0.0);
        self.write_pos = 0;
        self.filled = 0;
        self.last_reading = TunerReading::default();
    }

    pub fn push_block(&mut self, samples: &[f32]) -> TunerReading {
        for &raw in samples {
            let s = if raw.is_finite() { raw } else { 0.0 };
            self.ring[self.write_pos] = s;
            self.write_pos = (self.write_pos + 1) % TUNER_WINDOW_SIZE;
            if self.filled < TUNER_WINDOW_SIZE {
                self.filled += 1;
            }
        }
        if self.filled < TUNER_WINDOW_SIZE {
            return self.last_reading;
        }
        self.last_reading = self.analyze_window();
        self.last_reading
    }

    fn analyze_window(&mut self) -> TunerReading {
        let mut energy = 0.0_f64;
        for i in 0..TUNER_WINDOW_SIZE {
            let idx = (self.write_pos + i) % TUNER_WINDOW_SIZE;
            let s = self.ring[idx];
            self.linear_scratch[i] = s;
            energy += f64::from(s) * f64::from(s);
        }
        let rms = (energy / (TUNER_WINDOW_SIZE as f64)).sqrt() as f32;
        if rms < MIN_RMS_THRESHOLD {
            return TunerReading::default();
        }

        let sr = self.sample_rate_hz as f32;
        let min_tau = ((sr / MAX_FREQ_HZ).floor() as usize).clamp(2, TUNER_HALF_WINDOW - 2);
        let max_tau =
            ((sr / MIN_FREQ_HZ).ceil() as usize).clamp(min_tau + 1, TUNER_HALF_WINDOW - 1);

        self.cmndf_scratch[0] = 1.0;
        let mut running_sum = 0.0_f64;

        for tau in 1..=max_tau {
            let mut diff = 0.0_f64;
            for j in 0..TUNER_HALF_WINDOW {
                let delta =
                    f64::from(self.linear_scratch[j]) - f64::from(self.linear_scratch[j + tau]);
                diff += delta * delta;
            }
            running_sum += diff;
            if running_sum > 1e-18 {
                self.cmndf_scratch[tau] = ((diff * (tau as f64)) / running_sum) as f32;
            } else {
                self.cmndf_scratch[tau] = 1.0;
            }
        }

        let mut chosen_tau: Option<usize> = None;
        let mut tau = min_tau;
        while tau <= max_tau {
            if self.cmndf_scratch[tau] < YIN_THRESHOLD {
                while tau < max_tau && self.cmndf_scratch[tau + 1] < self.cmndf_scratch[tau] {
                    tau += 1;
                }
                chosen_tau = Some(tau);
                break;
            }
            tau += 1;
        }

        let best_tau = match chosen_tau {
            Some(t) => t,
            None => {
                let mut min_val = f32::INFINITY;
                let mut best = min_tau;
                for (t, &val) in self
                    .cmndf_scratch
                    .iter()
                    .enumerate()
                    .take(max_tau + 1)
                    .skip(min_tau)
                {
                    if val < min_val {
                        min_val = val;
                        best = t;
                    }
                }
                best
            }
        };

        let refined_tau = if best_tau > min_tau && best_tau < max_tau {
            let s0 = f64::from(self.cmndf_scratch[best_tau - 1]);
            let s1 = f64::from(self.cmndf_scratch[best_tau]);
            let s2 = f64::from(self.cmndf_scratch[best_tau + 1]);
            let denom = 2.0 * (s0 - 2.0 * s1 + s2);
            if denom.abs() > 1e-12 {
                let shift = ((s0 - s2) / denom).clamp(-0.5, 0.5);
                (best_tau as f64) + shift
            } else {
                best_tau as f64
            }
        } else {
            best_tau as f64
        };

        let freq_hz = (f64::from(self.sample_rate_hz) / refined_tau) as f32;
        if !freq_hz.is_finite() || !(MIN_FREQ_HZ..=MAX_FREQ_HZ).contains(&freq_hz) {
            return TunerReading::default();
        }

        let confidence = (1.0 - self.cmndf_scratch[best_tau]).clamp(0.0, 1.0);
        let locked = confidence >= 0.80;
        let midi_float = 69.0 + 12.0 * (f64::from(freq_hz) / f64::from(self.a4_hz)).log2();
        let midi_rounded = midi_float.round().clamp(0.0, 127.0);
        let cents_offset = ((midi_float - midi_rounded) * 100.0).clamp(-50.0, 50.0) as f32;

        TunerReading {
            freq_hz,
            midi_note: midi_rounded as u8,
            cents_offset,
            confidence,
            locked,
        }
    }
}
