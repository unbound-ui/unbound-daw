use std::f64::consts::{FRAC_1_SQRT_2, PI};

use serde::{Deserialize, Serialize};

use super::{
    HeadphoneCrossfeedError, MODE_CROSSFADE_MS, sanitize_f32, sanitize_f64, validate_sample_rate,
};

pub const SPEAKER_SIM_STAGES: usize = 4;
pub const EARLY_REFLECTION_TAPS: usize = 4;
pub const MAX_EARLY_REFLECTION_DELAY_SAMPLES: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum MonitorSimMode {
    Bypass,
    Nearfield,
    MainStudio,
    MonoCube,
    Consumer,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SpeakerSimConfig {
    pub mode: MonitorSimMode,
    pub room_reflection_mix: f32,
}

impl Default for SpeakerSimConfig {
    fn default() -> Self {
        Self {
            mode: MonitorSimMode::Bypass,
            room_reflection_mix: 0.25,
        }
    }
}

impl SpeakerSimConfig {
    pub fn sanitized(self) -> Self {
        let room_reflection_mix = if self.room_reflection_mix.is_finite() {
            self.room_reflection_mix.clamp(0.0, 1.0)
        } else {
            0.0
        };
        Self {
            mode: self.mode,
            room_reflection_mix,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadCoeffs {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl BiquadCoeffs {
    pub const fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    pub fn lowpass(freq_hz: f64, q: f64, sample_rate_hz: f64) -> Self {
        let fc = clamp_filter_freq(freq_hz, sample_rate_hz);
        let omega = 2.0 * PI * fc / sample_rate_hz;
        let cos_w = omega.cos();
        let alpha = omega.sin() / (2.0 * q.max(0.1));
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        Self {
            b0: ((1.0 - cos_w) * 0.5) * inv_a0,
            b1: (1.0 - cos_w) * inv_a0,
            b2: ((1.0 - cos_w) * 0.5) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    pub fn highpass(freq_hz: f64, q: f64, sample_rate_hz: f64) -> Self {
        let fc = clamp_filter_freq(freq_hz, sample_rate_hz);
        let omega = 2.0 * PI * fc / sample_rate_hz;
        let cos_w = omega.cos();
        let alpha = omega.sin() / (2.0 * q.max(0.1));
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        Self {
            b0: ((1.0 + cos_w) * 0.5) * inv_a0,
            b1: (-(1.0 + cos_w)) * inv_a0,
            b2: ((1.0 + cos_w) * 0.5) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    pub fn peaking_eq(freq_hz: f64, q: f64, gain_db: f64, sample_rate_hz: f64) -> Self {
        let fc = clamp_filter_freq(freq_hz, sample_rate_hz);
        let a = 10.0_f64.powf(gain_db / 40.0);
        let omega = 2.0 * PI * fc / sample_rate_hz;
        let cos_w = omega.cos();
        let alpha = omega.sin() / (2.0 * q.max(0.1));
        let a0 = 1.0 + alpha / a;
        let inv_a0 = 1.0 / a0;
        Self {
            b0: (1.0 + alpha * a) * inv_a0,
            b1: (-2.0 * cos_w) * inv_a0,
            b2: (1.0 - alpha * a) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha / a) * inv_a0,
        }
    }

    pub fn high_shelf(freq_hz: f64, q: f64, gain_db: f64, sample_rate_hz: f64) -> Self {
        let fc = clamp_filter_freq(freq_hz, sample_rate_hz);
        let a = 10.0_f64.powf(gain_db / 40.0);
        let omega = 2.0 * PI * fc / sample_rate_hz;
        let cos_w = omega.cos();
        let sin_w = omega.sin();
        let alpha = sin_w / (2.0 * q.max(0.1));
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
        let a0 = (a + 1.0) - (a - 1.0) * cos_w + two_sqrt_a_alpha;
        let inv_a0 = 1.0 / a0;
        Self {
            b0: a * ((a + 1.0) + (a - 1.0) * cos_w + two_sqrt_a_alpha) * inv_a0,
            b1: -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w) * inv_a0,
            b2: a * ((a + 1.0) + (a - 1.0) * cos_w - two_sqrt_a_alpha) * inv_a0,
            a1: 2.0 * ((a - 1.0) - (a + 1.0) * cos_w) * inv_a0,
            a2: ((a + 1.0) - (a - 1.0) * cos_w - two_sqrt_a_alpha) * inv_a0,
        }
    }
}

#[inline]
fn clamp_filter_freq(freq_hz: f64, sample_rate_hz: f64) -> f64 {
    let max_hz = (sample_rate_hz * 0.45).max(20.0);
    freq_hz.clamp(10.0, max_hz)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadSection {
    coeffs: BiquadCoeffs,
    z1: f64,
    z2: f64,
}

impl BiquadSection {
    pub const fn new(coeffs: BiquadCoeffs) -> Self {
        Self {
            coeffs,
            z1: 0.0,
            z2: 0.0,
        }
    }

    pub fn set_coeffs(&mut self, coeffs: BiquadCoeffs) {
        self.coeffs = coeffs;
    }

    pub const fn coeffs(&self) -> BiquadCoeffs {
        self.coeffs
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    pub fn process_sample(&mut self, input: f64) -> f64 {
        let x = sanitize_f64(input);
        let raw_y = self.coeffs.b0 * x + self.z1;
        let y = if raw_y.is_finite() { raw_y } else { 0.0 };
        let next_z1 = self.coeffs.b1 * x - self.coeffs.a1 * y + self.z2;
        let next_z2 = self.coeffs.b2 * x - self.coeffs.a2 * y;
        self.z1 = if next_z1.is_finite() { next_z1 } else { 0.0 };
        self.z2 = if next_z2.is_finite() { next_z2 } else { 0.0 };
        if self.z1.abs() < super::FTZ_THRESHOLD_F64 && self.z2.abs() < super::FTZ_THRESHOLD_F64 {
            self.z1 = 0.0;
            self.z2 = 0.0;
        }
        sanitize_f64(y)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EarlyReflectionTap {
    pub delay_ms: f64,
    pub gain_ipsi: f64,
    pub gain_contra: f64,
}

impl EarlyReflectionTap {
    pub const fn zero() -> Self {
        Self {
            delay_ms: 0.0,
            gain_ipsi: 0.0,
            gain_contra: 0.0,
        }
    }

    pub fn delay_samples(self, sample_rate_hz: f64) -> usize {
        if self.delay_ms <= 0.0 || !self.delay_ms.is_finite() {
            return 0;
        }
        let samples = (self.delay_ms * 0.001 * sample_rate_hz).round() as usize;
        samples.clamp(1, MAX_EARLY_REFLECTION_DELAY_SAMPLES - 2)
    }
}

pub fn monitor_mode_biquad_coeffs(
    mode: MonitorSimMode,
    sample_rate_hz: f64,
) -> [BiquadCoeffs; SPEAKER_SIM_STAGES] {
    match mode {
        MonitorSimMode::Bypass => [BiquadCoeffs::identity(); SPEAKER_SIM_STAGES],
        MonitorSimMode::Nearfield => [
            BiquadCoeffs::highpass(48.0, FRAC_1_SQRT_2, sample_rate_hz),
            BiquadCoeffs::highpass(48.0, FRAC_1_SQRT_2, sample_rate_hz),
            BiquadCoeffs::peaking_eq(3_200.0, 1.0, 0.5, sample_rate_hz),
            BiquadCoeffs::high_shelf(14_000.0, FRAC_1_SQRT_2, -0.5, sample_rate_hz),
        ],
        MonitorSimMode::MainStudio => [
            BiquadCoeffs::highpass(32.0, FRAC_1_SQRT_2, sample_rate_hz),
            BiquadCoeffs::peaking_eq(58.0, 1.0, 4.0, sample_rate_hz),
            BiquadCoeffs::peaking_eq(350.0, 1.1, -2.0, sample_rate_hz),
            BiquadCoeffs::high_shelf(9_500.0, FRAC_1_SQRT_2, -1.5, sample_rate_hz),
        ],
        MonitorSimMode::MonoCube => [
            BiquadCoeffs::highpass(180.0, FRAC_1_SQRT_2, sample_rate_hz),
            BiquadCoeffs::highpass(180.0, FRAC_1_SQRT_2, sample_rate_hz),
            BiquadCoeffs::peaking_eq(1_600.0, 1.2, 4.0, sample_rate_hz),
            BiquadCoeffs::lowpass(7_500.0, FRAC_1_SQRT_2, sample_rate_hz),
        ],
        MonitorSimMode::Consumer => [
            BiquadCoeffs::peaking_eq(65.0, 0.9, 4.5, sample_rate_hz),
            BiquadCoeffs::peaking_eq(260.0, 1.1, -3.0, sample_rate_hz),
            BiquadCoeffs::peaking_eq(2_800.0, 1.0, 2.0, sample_rate_hz),
            BiquadCoeffs::lowpass(11_000.0, FRAC_1_SQRT_2, sample_rate_hz),
        ],
    }
}

pub const fn monitor_mode_early_reflections(
    mode: MonitorSimMode,
) -> [EarlyReflectionTap; EARLY_REFLECTION_TAPS] {
    match mode {
        MonitorSimMode::Bypass => [EarlyReflectionTap::zero(); EARLY_REFLECTION_TAPS],
        MonitorSimMode::Nearfield => [
            EarlyReflectionTap {
                delay_ms: 2.2,
                gain_ipsi: 0.055,
                gain_contra: 0.025,
            },
            EarlyReflectionTap {
                delay_ms: 4.1,
                gain_ipsi: -0.042,
                gain_contra: 0.020,
            },
            EarlyReflectionTap {
                delay_ms: 6.8,
                gain_ipsi: 0.032,
                gain_contra: -0.018,
            },
            EarlyReflectionTap {
                delay_ms: 9.5,
                gain_ipsi: -0.024,
                gain_contra: 0.014,
            },
        ],
        MonitorSimMode::MainStudio => [
            EarlyReflectionTap {
                delay_ms: 4.5,
                gain_ipsi: 0.075,
                gain_contra: 0.035,
            },
            EarlyReflectionTap {
                delay_ms: 8.2,
                gain_ipsi: -0.058,
                gain_contra: 0.028,
            },
            EarlyReflectionTap {
                delay_ms: 12.6,
                gain_ipsi: 0.044,
                gain_contra: -0.024,
            },
            EarlyReflectionTap {
                delay_ms: 16.4,
                gain_ipsi: -0.034,
                gain_contra: 0.018,
            },
        ],
        MonitorSimMode::MonoCube => [
            EarlyReflectionTap {
                delay_ms: 1.8,
                gain_ipsi: 0.040,
                gain_contra: 0.0,
            },
            EarlyReflectionTap {
                delay_ms: 3.4,
                gain_ipsi: -0.030,
                gain_contra: 0.0,
            },
            EarlyReflectionTap {
                delay_ms: 5.1,
                gain_ipsi: 0.022,
                gain_contra: 0.0,
            },
            EarlyReflectionTap {
                delay_ms: 7.2,
                gain_ipsi: -0.016,
                gain_contra: 0.0,
            },
        ],
        MonitorSimMode::Consumer => [
            EarlyReflectionTap {
                delay_ms: 1.4,
                gain_ipsi: 0.085,
                gain_contra: 0.045,
            },
            EarlyReflectionTap {
                delay_ms: 2.7,
                gain_ipsi: -0.068,
                gain_contra: 0.036,
            },
            EarlyReflectionTap {
                delay_ms: 4.3,
                gain_ipsi: 0.052,
                gain_contra: -0.028,
            },
            EarlyReflectionTap {
                delay_ms: 6.5,
                gain_ipsi: -0.038,
                gain_contra: 0.022,
            },
        ],
    }
}

#[derive(Debug, Clone)]
struct EarlyReflectionBank {
    buf_l: [f32; MAX_EARLY_REFLECTION_DELAY_SAMPLES],
    buf_r: [f32; MAX_EARLY_REFLECTION_DELAY_SAMPLES],
    write_index: usize,
    taps: [EarlyReflectionTap; EARLY_REFLECTION_TAPS],
    tap_delays: [usize; EARLY_REFLECTION_TAPS],
}

impl EarlyReflectionBank {
    fn new(mode: MonitorSimMode, sample_rate_hz: f64) -> Self {
        let mut bank = Self {
            buf_l: [0.0; MAX_EARLY_REFLECTION_DELAY_SAMPLES],
            buf_r: [0.0; MAX_EARLY_REFLECTION_DELAY_SAMPLES],
            write_index: 0,
            taps: [EarlyReflectionTap::zero(); EARLY_REFLECTION_TAPS],
            tap_delays: [0; EARLY_REFLECTION_TAPS],
        };
        bank.configure(mode, sample_rate_hz);
        bank
    }

    fn configure(&mut self, mode: MonitorSimMode, sample_rate_hz: f64) {
        self.taps = monitor_mode_early_reflections(mode);
        for (idx, tap) in self.taps.iter().enumerate() {
            self.tap_delays[idx] = tap.delay_samples(sample_rate_hz);
        }
    }

    fn reset(&mut self) {
        self.buf_l.fill(0.0);
        self.buf_r.fill(0.0);
        self.write_index = 0;
    }

    #[inline]
    fn process(&mut self, in_l: f64, in_r: f64, mix: f64) -> (f64, f64) {
        let clean_l = sanitize_f32(in_l as f32);
        let clean_r = sanitize_f32(in_r as f32);
        self.buf_l[self.write_index] = clean_l;
        self.buf_r[self.write_index] = clean_r;

        let mut er_l = 0.0;
        let mut er_r = 0.0;
        if mix > 1e-9 {
            for idx in 0..EARLY_REFLECTION_TAPS {
                let d = self.tap_delays[idx];
                if d == 0 {
                    continue;
                }
                let read_idx = (self.write_index + MAX_EARLY_REFLECTION_DELAY_SAMPLES - d)
                    % MAX_EARLY_REFLECTION_DELAY_SAMPLES;
                let dl = f64::from(self.buf_l[read_idx]);
                let dr = f64::from(self.buf_r[read_idx]);
                let tap = self.taps[idx];
                er_l += tap.gain_ipsi * dl + tap.gain_contra * dr;
                er_r += tap.gain_ipsi * dr + tap.gain_contra * dl;
            }
        }

        self.write_index = (self.write_index + 1) % MAX_EARLY_REFLECTION_DELAY_SAMPLES;
        (
            sanitize_f64(in_l + mix * er_l),
            sanitize_f64(in_r + mix * er_r),
        )
    }
}

#[derive(Debug, Clone)]
struct MonitorChain {
    mode: MonitorSimMode,
    stages_l: [BiquadSection; SPEAKER_SIM_STAGES],
    stages_r: [BiquadSection; SPEAKER_SIM_STAGES],
    early_reflections: EarlyReflectionBank,
}

impl MonitorChain {
    fn new(mode: MonitorSimMode, sample_rate_hz: f64) -> Self {
        let coeffs = monitor_mode_biquad_coeffs(mode, sample_rate_hz);
        Self {
            mode,
            stages_l: coeffs.map(BiquadSection::new),
            stages_r: coeffs.map(BiquadSection::new),
            early_reflections: EarlyReflectionBank::new(mode, sample_rate_hz),
        }
    }

    fn reconfigure(&mut self, mode: MonitorSimMode, sample_rate_hz: f64) {
        self.mode = mode;
        let coeffs = monitor_mode_biquad_coeffs(mode, sample_rate_hz);
        for (stage, coeff) in self.stages_l.iter_mut().zip(coeffs.iter()) {
            stage.set_coeffs(*coeff);
            stage.reset();
        }
        for (stage, coeff) in self.stages_r.iter_mut().zip(coeffs.iter()) {
            stage.set_coeffs(*coeff);
            stage.reset();
        }
        self.early_reflections.configure(mode, sample_rate_hz);
        self.early_reflections.reset();
    }

    fn reset(&mut self) {
        for stage in &mut self.stages_l {
            stage.reset();
        }
        for stage in &mut self.stages_r {
            stage.reset();
        }
        self.early_reflections.reset();
    }

    #[inline]
    fn process(&mut self, in_l: f64, in_r: f64, reflection_mix: f64) -> (f64, f64) {
        if self.mode == MonitorSimMode::Bypass {
            return (sanitize_f64(in_l), sanitize_f64(in_r));
        }
        let (mut l, mut r) = if self.mode == MonitorSimMode::MonoCube {
            let mono = 0.5 * (in_l + in_r);
            (mono, mono)
        } else {
            (in_l, in_r)
        };
        for stage in &mut self.stages_l {
            l = stage.process_sample(l);
        }
        for stage in &mut self.stages_r {
            r = stage.process_sample(r);
        }
        self.early_reflections.process(l, r, reflection_mix)
    }
}

#[derive(Debug, Clone)]
pub struct SpeakerSimulator {
    sample_rate_hz: f64,
    config: SpeakerSimConfig,
    active: MonitorChain,
    previous: MonitorChain,
    crossfade_pos: usize,
    crossfade_len: usize,
    mix_current: f64,
    mix_target: f64,
    mix_alpha: f64,
}

impl SpeakerSimulator {
    pub fn new(
        sample_rate_hz: f64,
        config: SpeakerSimConfig,
    ) -> Result<Self, HeadphoneCrossfeedError> {
        let sr = validate_sample_rate(sample_rate_hz)?;
        let cfg = config.sanitized();
        let crossfade_len = ((MODE_CROSSFADE_MS * 0.001 * sr).round() as usize).max(1);
        let mix = f64::from(cfg.room_reflection_mix);
        let mix_alpha = super::exp_smoothing_alpha(super::DEFAULT_SMOOTHING_TAU_MS, sr);
        Ok(Self {
            sample_rate_hz: sr,
            config: cfg,
            active: MonitorChain::new(cfg.mode, sr),
            previous: MonitorChain::new(cfg.mode, sr),
            crossfade_pos: crossfade_len,
            crossfade_len,
            mix_current: mix,
            mix_target: mix,
            mix_alpha,
        })
    }

    pub const fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub const fn config(&self) -> SpeakerSimConfig {
        self.config
    }

    pub fn set_config(&mut self, config: SpeakerSimConfig) {
        let cfg = config.sanitized();
        let mode_changed = cfg.mode != self.config.mode;
        self.config = cfg;
        self.mix_target = f64::from(cfg.room_reflection_mix);
        if mode_changed {
            core::mem::swap(&mut self.previous, &mut self.active);
            self.active.reconfigure(cfg.mode, self.sample_rate_hz);
            self.crossfade_pos = 0;
        }
    }

    pub fn set_mode(&mut self, mode: MonitorSimMode) {
        self.set_config(SpeakerSimConfig {
            mode,
            room_reflection_mix: self.config.room_reflection_mix,
        });
    }

    pub fn is_crossfading(&self) -> bool {
        self.crossfade_pos < self.crossfade_len
    }

    pub fn reset(&mut self) {
        self.active.reset();
        self.previous.reset();
        self.crossfade_pos = self.crossfade_len;
        self.mix_current = self.mix_target;
    }

    #[inline]
    pub fn process_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let in_l = f64::from(sanitize_f32(left));
        let in_r = f64::from(sanitize_f32(right));

        let diff = self.mix_target - self.mix_current;
        if diff.abs() <= 1e-9 {
            self.mix_current = self.mix_target;
        } else {
            self.mix_current = sanitize_f64(self.mix_current + diff * self.mix_alpha);
        }

        let (act_l, act_r) = self.active.process(in_l, in_r, self.mix_current);
        if self.crossfade_pos < self.crossfade_len {
            let (prev_l, prev_r) = self.previous.process(in_l, in_r, self.mix_current);
            let t = (self.crossfade_pos as f64) / (self.crossfade_len as f64);
            let fade_in = 0.5 - 0.5 * (PI * t).cos();
            let fade_out = 1.0 - fade_in;
            self.crossfade_pos += 1;
            let out_l = prev_l * fade_out + act_l * fade_in;
            let out_r = prev_r * fade_out + act_r * fade_in;
            (sanitize_f32(out_l as f32), sanitize_f32(out_r as f32))
        } else {
            (sanitize_f32(act_l as f32), sanitize_f32(act_r as f32))
        }
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), HeadphoneCrossfeedError> {
        if left.len() != right.len() {
            return Err(HeadphoneCrossfeedError::StereoLengthMismatch {
                left: left.len(),
                right: right.len(),
            });
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_sample(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }
}
