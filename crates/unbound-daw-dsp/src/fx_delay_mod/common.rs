use std::f64::consts::TAU;

use serde::{Deserialize, Serialize};

use crate::fx_delay_mod::error::DelayModError;
use crate::smoother::flush_denormal;

pub const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
pub const MIN_BPM: f64 = 20.0;
pub const MAX_BPM: f64 = 300.0;
pub const MIN_SMOOTHING_TAU_MS: f64 = 0.5;
pub const MAX_SMOOTHING_TAU_MS: f64 = 200.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoteDivision {
    Whole,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    DottedHalf,
    DottedQuarter,
    DottedEighth,
    DottedSixteenth,
    TripletHalf,
    TripletQuarter,
    TripletEighth,
    TripletSixteenth,
}

impl NoteDivision {
    pub const fn beats(self) -> f64 {
        match self {
            Self::Whole => 4.0,
            Self::Half => 2.0,
            Self::Quarter => 1.0,
            Self::Eighth => 0.5,
            Self::Sixteenth => 0.25,
            Self::ThirtySecond => 0.125,
            Self::DottedHalf => 3.0,
            Self::DottedQuarter => 1.5,
            Self::DottedEighth => 0.75,
            Self::DottedSixteenth => 0.375,
            Self::TripletHalf => 4.0 / 3.0,
            Self::TripletQuarter => 2.0 / 3.0,
            Self::TripletEighth => 1.0 / 3.0,
            Self::TripletSixteenth => 1.0 / 6.0,
        }
    }

    pub fn to_delay_ms(self, bpm: f64) -> f64 {
        (60_000.0 / bpm) * self.beats()
    }
}

pub fn validate_sample_rate(sample_rate_hz: f64) -> Result<(), DelayModError> {
    if !sample_rate_hz.is_finite()
        || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
    {
        return Err(DelayModError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}

pub fn validate_finite(field: &'static str, value: f64) -> Result<(), DelayModError> {
    if !value.is_finite() {
        return Err(DelayModError::NonFiniteParam { field, value });
    }
    Ok(())
}

pub fn validate_range(
    field: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), DelayModError> {
    validate_finite(field, value)?;
    if value < min || value > max {
        return Err(DelayModError::OutOfRangeParam {
            field,
            value,
            min,
            max,
        });
    }
    Ok(())
}

pub fn validate_freq_below_nyquist(
    field: &'static str,
    freq_hz: f64,
    min_hz: f64,
    max_hz: f64,
    sample_rate_hz: f64,
) -> Result<(), DelayModError> {
    validate_range(field, freq_hz, min_hz, max_hz)?;
    let nyquist_hz = 0.5 * sample_rate_hz;
    if freq_hz >= nyquist_hz * 0.99 {
        return Err(DelayModError::FrequencyExceedsNyquist {
            field,
            freq_hz,
            nyquist_hz,
        });
    }
    Ok(())
}

pub fn validate_stereo_buffers<T>(
    in_l: &[T],
    in_r: &[T],
    out_l: &[T],
    out_r: &[T],
) -> Result<(), DelayModError> {
    if in_l.len() != in_r.len() {
        return Err(DelayModError::BufferLengthMismatch {
            left_len: in_l.len(),
            right_len: in_r.len(),
        });
    }
    if out_l.len() != out_r.len() {
        return Err(DelayModError::BufferLengthMismatch {
            left_len: out_l.len(),
            right_len: out_r.len(),
        });
    }
    if in_l.len() != out_l.len() {
        return Err(DelayModError::OutputLengthMismatch {
            input_len: in_l.len(),
            output_len: out_l.len(),
        });
    }
    Ok(())
}

#[inline]
pub fn sanitize_sample(sample: f64) -> f64 {
    if sample.is_finite() { sample } else { 0.0 }
}

#[inline]
pub fn soft_limit(x: f64) -> f64 {
    let limit = 1.5;
    limit * (x / limit).tanh()
}

#[inline]
pub fn tape_soft_saturate(x: f64, drive: f64, bias: f64) -> f64 {
    if drive <= 1e-6 {
        return soft_limit(x);
    }
    let gain = 1.0 + drive * 4.5;
    let asym = bias * drive * 0.35;
    let dc_offset = (gain * asym).tanh();
    let saturated = (gain * (x + asym)).tanh() - dc_offset;
    let norm = 1.0 / gain.tanh().max(1e-6);
    soft_limit(saturated * norm)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InterpolationMode {
    Hermite,
    Lagrange,
}

#[derive(Debug, Clone)]
pub struct FractionalDelayLine {
    buffer: Vec<f64>,
    write_pos: usize,
    max_delay_samples: usize,
}

impl FractionalDelayLine {
    pub fn new(max_delay_samples: usize) -> Self {
        let clamped_max = max_delay_samples.max(8);
        let len = clamped_max + 8;
        Self {
            buffer: vec![0.0; len],
            write_pos: 0,
            max_delay_samples: clamped_max,
        }
    }

    pub fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_pos = 0;
    }

    pub const fn max_delay_samples(&self) -> usize {
        self.max_delay_samples
    }

    #[inline]
    pub fn write(&mut self, sample: f64) {
        let len = self.buffer.len();
        self.buffer[self.write_pos] = flush_denormal(sanitize_sample(sample));
        self.write_pos += 1;
        if self.write_pos >= len {
            self.write_pos = 0;
        }
    }

    #[inline]
    fn sample_at_offset(&self, offset: usize) -> f64 {
        let len = self.buffer.len();
        let idx = (self.write_pos + len - (offset % len)) % len;
        self.buffer[idx]
    }

    #[inline]
    pub fn read(&self, delay_samples: f64, mode: InterpolationMode) -> f64 {
        match mode {
            InterpolationMode::Hermite => self.read_hermite(delay_samples),
            InterpolationMode::Lagrange => self.read_lagrange(delay_samples),
        }
    }

    #[inline]
    pub fn read_hermite(&self, delay_samples: f64) -> f64 {
        let max_d = self.max_delay_samples as f64;
        let clamped = delay_samples.clamp(1.0, max_d);
        let int_delay = clamped.floor() as usize;
        let frac = clamped - (int_delay as f64);

        let xm1 = self.sample_at_offset(int_delay);
        let x0 = self.sample_at_offset(int_delay + 1);
        let x1 = self.sample_at_offset(int_delay + 2);
        let x2 = self.sample_at_offset(int_delay + 3);

        let c0 = x0;
        let c1 = 0.5 * (x1 - xm1);
        let c2 = xm1 - 2.5 * x0 + 2.0 * x1 - 0.5 * x2;
        let c3 = 0.5 * (x2 - xm1) + 1.5 * (x0 - x1);
        flush_denormal(((c3 * frac + c2) * frac + c1) * frac + c0)
    }

    #[inline]
    pub fn read_lagrange(&self, delay_samples: f64) -> f64 {
        let max_d = self.max_delay_samples as f64;
        let clamped = delay_samples.clamp(1.0, max_d);
        let int_delay = clamped.floor() as usize;
        let frac = clamped - (int_delay as f64);

        let y0 = self.sample_at_offset(int_delay);
        let y1 = self.sample_at_offset(int_delay + 1);
        let y2 = self.sample_at_offset(int_delay + 2);
        let y3 = self.sample_at_offset(int_delay + 3);

        let d = frac + 1.0;
        let d0 = d;
        let d1 = d - 1.0;
        let d2 = d - 2.0;
        let d3 = d - 3.0;

        let l0 = -(d1 * d2 * d3) / 6.0;
        let l1 = (d0 * d2 * d3) * 0.5;
        let l2 = -(d0 * d1 * d3) * 0.5;
        let l3 = (d0 * d1 * d2) / 6.0;
        flush_denormal(l0 * y0 + l1 * y1 + l2 * y2 + l3 * y3)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct OnePoleLowPass {
    state: f64,
    alpha: f64,
}

impl OnePoleLowPass {
    pub fn new(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let mut filter = Self {
            state: 0.0,
            alpha: 1.0,
        };
        filter.set_cutoff(cutoff_hz, sample_rate_hz);
        filter
    }

    pub fn set_cutoff(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        let fc = cutoff_hz.clamp(10.0, 0.49 * sample_rate_hz);
        let omega = TAU * fc / sample_rate_hz;
        self.alpha = (1.0 - (-omega).exp()).clamp(1e-6, 1.0);
    }

    pub fn reset(&mut self) {
        self.state = 0.0;
    }

    #[inline]
    pub fn process(&mut self, input: f64) -> f64 {
        self.state = flush_denormal(self.state + self.alpha * (input - self.state));
        self.state
    }
}

#[derive(Debug, Clone, Copy)]
pub struct OnePoleHighPass {
    prev_in: f64,
    prev_out: f64,
    coeff: f64,
}

impl OnePoleHighPass {
    pub fn new(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let mut filter = Self {
            prev_in: 0.0,
            prev_out: 0.0,
            coeff: 0.99,
        };
        filter.set_cutoff(cutoff_hz, sample_rate_hz);
        filter
    }

    pub fn set_cutoff(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        let fc = cutoff_hz.clamp(5.0, 0.49 * sample_rate_hz);
        let rc = 1.0 / (TAU * fc);
        let dt = 1.0 / sample_rate_hz;
        self.coeff = (rc / (rc + dt)).clamp(0.0, 0.9999);
    }

    pub fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    #[inline]
    pub fn process(&mut self, input: f64) -> f64 {
        let y = flush_denormal(self.coeff * (self.prev_out + input - self.prev_in));
        self.prev_in = flush_denormal(input);
        self.prev_out = y;
        y
    }
}

#[derive(Debug, Clone, Copy)]
pub struct PhaseLfo {
    phase: f64,
    initial_phase: f64,
}

impl PhaseLfo {
    pub fn new(initial_phase: f64) -> Self {
        let wrapped = initial_phase.rem_euclid(1.0);
        Self {
            phase: wrapped,
            initial_phase: wrapped,
        }
    }

    pub fn reset(&mut self) {
        self.phase = self.initial_phase;
    }

    #[inline]
    pub fn advance(&mut self, rate_hz: f64, sample_rate_hz: f64) -> f64 {
        let current = self.phase;
        self.phase += rate_hz.max(0.0) / sample_rate_hz;
        if self.phase >= 1.0 {
            self.phase -= self.phase.floor();
        }
        current
    }

    #[inline]
    pub fn sine_at(phase_cycles: f64) -> f64 {
        (TAU * phase_cycles).sin()
    }

    #[inline]
    pub fn triangle_at(phase_cycles: f64) -> f64 {
        let p = phase_cycles.rem_euclid(1.0);
        if p < 0.25 {
            4.0 * p
        } else if p < 0.75 {
            2.0 - 4.0 * p
        } else {
            4.0 * p - 4.0
        }
    }
}
