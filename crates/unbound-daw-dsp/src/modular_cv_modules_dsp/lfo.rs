use std::f64::consts::TAU;

use crate::RenderSeed;
use crate::smoother::flush_denormal;

use super::{DEFAULT_SAMPLE_RATE_HZ, read_input, read_param, sanitize_sample_rate, write_output};

pub const LFO_IN_RATE_CV: usize = 0;
pub const LFO_IN_RESET: usize = 1;

pub const LFO_PARAM_WAVEFORM: usize = 0;
pub const LFO_PARAM_RATE_MODE: usize = 1;
pub const LFO_PARAM_RATE_HZ: usize = 2;
pub const LFO_PARAM_BPM: usize = 3;
pub const LFO_PARAM_SYNC_BEATS: usize = 4;
pub const LFO_PARAM_POLARITY: usize = 5;
pub const LFO_PARAM_PHASE_OFFSET: usize = 6;

pub const LFO_OUT_MAIN: usize = 0;
pub const LFO_OUT_INVERTED: usize = 1;

const MIN_LFO_HZ: f64 = 0.01;
const MAX_LFO_HZ: f64 = 100.0;
const MIN_BPM: f64 = 20.0;
const MAX_BPM: f64 = 300.0;
const MIN_SYNC_BEATS: f64 = 0.0625;
const MAX_SYNC_BEATS: f64 = 16.0;
const RESET_THRESHOLD: f64 = 0.5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LfoWaveform {
    Sine = 0,
    Triangle = 1,
    SawUp = 2,
    SawDown = 3,
    Square = 4,
}

impl LfoWaveform {
    #[inline]
    pub fn from_param(value: f64) -> Self {
        let idx = value.round() as i32;
        match idx {
            1 => Self::Triangle,
            2 => Self::SawUp,
            3 => Self::SawDown,
            4 => Self::Square,
            _ => Self::Sine,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LfoPolarity {
    Bipolar = 0,
    Unipolar = 1,
}

impl LfoPolarity {
    #[inline]
    pub fn from_param(value: f64) -> Self {
        if value >= 0.5 {
            Self::Unipolar
        } else {
            Self::Bipolar
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LfoRateMode {
    FreeHz = 0,
    TempoSync = 1,
}

impl LfoRateMode {
    #[inline]
    pub fn from_param(value: f64) -> Self {
        if value >= 0.5 {
            Self::TempoSync
        } else {
            Self::FreeHz
        }
    }
}

#[derive(Debug, Clone)]
pub struct LfoCore {
    sample_rate: f64,
    phase: f64,
    prev_reset_high: bool,
}

impl Default for LfoCore {
    fn default() -> Self {
        Self::new(DEFAULT_SAMPLE_RATE_HZ)
    }
}

impl LfoCore {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate: sanitize_sample_rate(sample_rate),
            phase: 0.0,
            prev_reset_high: false,
        }
    }

    pub fn reset(&mut self, sample_rate: f32, _seed: RenderSeed) {
        self.sample_rate = sanitize_sample_rate(sample_rate);
        self.phase = 0.0;
        self.prev_reset_high = false;
    }

    pub fn phase(&self) -> f64 {
        self.phase
    }

    pub fn process_sample(&mut self, inputs: &[f32], params: &[f32], outputs: &mut [f32]) {
        let waveform = LfoWaveform::from_param(read_param(params, LFO_PARAM_WAVEFORM, 0.0));
        let rate_mode = LfoRateMode::from_param(read_param(params, LFO_PARAM_RATE_MODE, 0.0));
        let rate_hz = read_param(params, LFO_PARAM_RATE_HZ, 1.0).clamp(MIN_LFO_HZ, MAX_LFO_HZ);
        let bpm = read_param(params, LFO_PARAM_BPM, 120.0).clamp(MIN_BPM, MAX_BPM);
        let sync_beats =
            read_param(params, LFO_PARAM_SYNC_BEATS, 1.0).clamp(MIN_SYNC_BEATS, MAX_SYNC_BEATS);
        let polarity = LfoPolarity::from_param(read_param(params, LFO_PARAM_POLARITY, 0.0));
        let phase_offset = read_param(params, LFO_PARAM_PHASE_OFFSET, 0.0).rem_euclid(1.0);

        let rate_cv = read_input(inputs, LFO_IN_RATE_CV).clamp(-6.0, 6.0);
        let reset_high = read_input(inputs, LFO_IN_RESET) >= RESET_THRESHOLD;

        if reset_high && !self.prev_reset_high {
            self.phase = phase_offset;
        }
        self.prev_reset_high = reset_high;

        let base_hz = match rate_mode {
            LfoRateMode::FreeHz => rate_hz,
            LfoRateMode::TempoSync => (bpm / 60.0) / sync_beats,
        };
        let inst_hz = (base_hz * 2.0_f64.powf(rate_cv)).clamp(0.001, self.sample_rate * 0.25);

        let p = self.phase;
        let bipolar = match waveform {
            LfoWaveform::Sine => (TAU * p).sin(),
            LfoWaveform::Triangle => {
                if p < 0.25 {
                    4.0 * p
                } else if p < 0.75 {
                    2.0 - 4.0 * p
                } else {
                    4.0 * p - 4.0
                }
            }
            LfoWaveform::SawUp => 2.0 * p - 1.0,
            LfoWaveform::SawDown => 1.0 - 2.0 * p,
            LfoWaveform::Square => {
                if p < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
        };

        let (main_out, inv_out) = match polarity {
            LfoPolarity::Bipolar => (bipolar, -bipolar),
            LfoPolarity::Unipolar => {
                let uni = 0.5 * (bipolar + 1.0);
                (uni, 1.0 - uni)
            }
        };

        write_output(outputs, LFO_OUT_MAIN, main_out);
        if outputs.len() > LFO_OUT_INVERTED {
            write_output(outputs, LFO_OUT_INVERTED, inv_out);
        }

        let dt = inst_hz / self.sample_rate;
        let next_phase = p + dt;
        self.phase = flush_denormal(if next_phase >= 1.0 {
            next_phase - next_phase.floor()
        } else {
            next_phase
        });
    }
}
