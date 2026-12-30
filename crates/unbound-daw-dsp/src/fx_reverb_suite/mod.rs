mod hall;
mod plate;
mod primitives;
mod room;
mod shimmer;

use serde::{Deserialize, Serialize};
use thiserror::Error;
use unbound_daw_core::SampleRate;

use crate::smoother::{ParamSmoother, flush_denormal};
use crate::telemetry::{
    AcousticDelta, DetailedAcousticReport, analyze_stereo_slices_detailed, compute_acoustic_delta,
};

use self::hall::HallEngine;
use self::plate::PlateEngine;
use self::primitives::{BiquadFilter, DelayLine};
use self::room::RoomEngine;
use self::shimmer::ShimmerEngine;

pub const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
pub const MAX_SAMPLE_RATE_HZ: u32 = 192_000;
pub const DEFAULT_SMOOTHING_TAU_MS: f64 = 15.0;
pub const FREEZE_SMOOTHING_TAU_MS: f64 = 25.0;
pub const PRE_DELAY_SMOOTHING_TAU_MS: f64 = 25.0;

pub const MIN_PRE_DELAY_MS: f64 = 0.0;
pub const MAX_PRE_DELAY_MS: f64 = 250.0;
pub const MIN_DECAY_SECONDS: f64 = 0.15;
pub const MAX_DECAY_SECONDS: f64 = 20.0;
pub const MIN_DAMPING_HZ: f64 = 800.0;
pub const MAX_DAMPING_HZ: f64 = 20_000.0;
pub const MIN_MOD_RATE_HZ: f64 = 0.05;
pub const MAX_MOD_RATE_HZ: f64 = 5.0;
pub const MIN_LOW_CUT_HZ: f64 = 20.0;
pub const MAX_LOW_CUT_HZ: f64 = 1_000.0;
pub const MIN_HIGH_CUT_HZ: f64 = 1_500.0;
pub const MAX_HIGH_CUT_HZ: f64 = 20_000.0;
pub const MIN_SHIMMER_FEEDBACK_LPF_HZ: f64 = 1_500.0;
pub const MAX_SHIMMER_FEEDBACK_LPF_HZ: f64 = 14_000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ReverbAlgorithm {
    Plate,
    #[default]
    Hall,
    Room,
    Shimmer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ShimmerInterval {
    #[default]
    OctaveUp,
    FifthUp,
}

impl ShimmerInterval {
    pub const fn semitones(self) -> u8 {
        match self {
            Self::OctaveUp => 12,
            Self::FifthUp => 7,
        }
    }

    pub fn pitch_ratio(self) -> f64 {
        match self {
            Self::OctaveUp => 2.0,
            Self::FifthUp => 2.0_f64.powf(7.0 / 12.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ReverbSuiteConfig {
    pub sample_rate_hz: u32,
    pub smoothing_tau_ms: f64,
}

impl Default for ReverbSuiteConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000,
            smoothing_tau_ms: DEFAULT_SMOOTHING_TAU_MS,
        }
    }
}

impl ReverbSuiteConfig {
    pub fn validate(self) -> Result<(), ReverbSuiteError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(ReverbSuiteError::InvalidSampleRate(self.sample_rate_hz));
        }
        if !self.smoothing_tau_ms.is_finite() || self.smoothing_tau_ms < 0.0 {
            return Err(ReverbSuiteError::InvalidParameter {
                name: "smoothing_tau_ms",
                value: self.smoothing_tau_ms,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ReverbSuiteParams {
    pub algorithm: ReverbAlgorithm,
    pub pre_delay_ms: f64,
    pub decay_seconds: f64,
    pub damping_hz: f64,
    pub mod_rate_hz: f64,
    pub mod_depth: f64,
    pub freeze: bool,
    pub low_cut_hz: f64,
    pub high_cut_hz: f64,
    pub dry_wet: f64,
    pub shimmer_interval: ShimmerInterval,
    pub shimmer_mix: f64,
    pub shimmer_feedback_lpf_hz: f64,
}

impl Default for ReverbSuiteParams {
    fn default() -> Self {
        Self {
            algorithm: ReverbAlgorithm::Hall,
            pre_delay_ms: 12.0,
            decay_seconds: 2.4,
            damping_hz: 6_500.0,
            mod_rate_hz: 0.65,
            mod_depth: 0.35,
            freeze: false,
            low_cut_hz: 80.0,
            high_cut_hz: 12_000.0,
            dry_wet: 0.35,
            shimmer_interval: ShimmerInterval::OctaveUp,
            shimmer_mix: 0.45,
            shimmer_feedback_lpf_hz: 5_500.0,
        }
    }
}

impl ReverbSuiteParams {
    pub fn validate(self) -> Result<(), ReverbSuiteError> {
        check_range(
            "pre_delay_ms",
            self.pre_delay_ms,
            MIN_PRE_DELAY_MS,
            MAX_PRE_DELAY_MS,
        )?;
        check_range(
            "decay_seconds",
            self.decay_seconds,
            MIN_DECAY_SECONDS,
            MAX_DECAY_SECONDS,
        )?;
        check_range(
            "damping_hz",
            self.damping_hz,
            MIN_DAMPING_HZ,
            MAX_DAMPING_HZ,
        )?;
        check_range(
            "mod_rate_hz",
            self.mod_rate_hz,
            MIN_MOD_RATE_HZ,
            MAX_MOD_RATE_HZ,
        )?;
        check_range("mod_depth", self.mod_depth, 0.0, 1.0)?;
        check_range(
            "low_cut_hz",
            self.low_cut_hz,
            MIN_LOW_CUT_HZ,
            MAX_LOW_CUT_HZ,
        )?;
        check_range(
            "high_cut_hz",
            self.high_cut_hz,
            MIN_HIGH_CUT_HZ,
            MAX_HIGH_CUT_HZ,
        )?;
        check_range("dry_wet", self.dry_wet, 0.0, 1.0)?;
        check_range("shimmer_mix", self.shimmer_mix, 0.0, 1.0)?;
        check_range(
            "shimmer_feedback_lpf_hz",
            self.shimmer_feedback_lpf_hz,
            MIN_SHIMMER_FEEDBACK_LPF_HZ,
            MAX_SHIMMER_FEEDBACK_LPF_HZ,
        )?;
        Ok(())
    }

    pub fn sanitized(self) -> Self {
        Self {
            algorithm: self.algorithm,
            pre_delay_ms: sanitize_clamp(
                self.pre_delay_ms,
                MIN_PRE_DELAY_MS,
                MAX_PRE_DELAY_MS,
                12.0,
            ),
            decay_seconds: sanitize_clamp(
                self.decay_seconds,
                MIN_DECAY_SECONDS,
                MAX_DECAY_SECONDS,
                2.4,
            ),
            damping_hz: sanitize_clamp(self.damping_hz, MIN_DAMPING_HZ, MAX_DAMPING_HZ, 6_500.0),
            mod_rate_hz: sanitize_clamp(self.mod_rate_hz, MIN_MOD_RATE_HZ, MAX_MOD_RATE_HZ, 0.65),
            mod_depth: sanitize_clamp(self.mod_depth, 0.0, 1.0, 0.35),
            freeze: self.freeze,
            low_cut_hz: sanitize_clamp(self.low_cut_hz, MIN_LOW_CUT_HZ, MAX_LOW_CUT_HZ, 80.0),
            high_cut_hz: sanitize_clamp(
                self.high_cut_hz,
                MIN_HIGH_CUT_HZ,
                MAX_HIGH_CUT_HZ,
                12_000.0,
            ),
            dry_wet: sanitize_clamp(self.dry_wet, 0.0, 1.0, 0.35),
            shimmer_interval: self.shimmer_interval,
            shimmer_mix: sanitize_clamp(self.shimmer_mix, 0.0, 1.0, 0.45),
            shimmer_feedback_lpf_hz: sanitize_clamp(
                self.shimmer_feedback_lpf_hz,
                MIN_SHIMMER_FEEDBACK_LPF_HZ,
                MAX_SHIMMER_FEEDBACK_LPF_HZ,
                5_500.0,
            ),
        }
    }
}

#[derive(Debug, Error)]
pub enum ReverbSuiteError {
    #[error("invalid sample rate {0} Hz (must be in 8000..=192000)")]
    InvalidSampleRate(u32),
    #[error("invalid parameter '{name}' value {value}")]
    InvalidParameter { name: &'static str, value: f64 },
    #[error("mismatched stereo channel lengths: left={left}, right={right}")]
    MismatchedChannelLength { left: usize, right: usize },
}

#[derive(Debug, Clone)]
pub struct ReverbSuite {
    config: ReverbSuiteConfig,
    params: ReverbSuiteParams,
    sample_rate_hz: f64,
    pre_delay_l: DelayLine,
    pre_delay_r: DelayLine,
    plate: PlateEngine,
    hall: HallEngine,
    room: RoomEngine,
    shimmer: ShimmerEngine,
    low_cut_l: BiquadFilter,
    low_cut_r: BiquadFilter,
    high_cut_l: BiquadFilter,
    high_cut_r: BiquadFilter,
    last_low_cut_hz: f64,
    last_high_cut_hz: f64,
    pre_delay_smoother: ParamSmoother,
    decay_smoother: ParamSmoother,
    damping_smoother: ParamSmoother,
    mod_rate_smoother: ParamSmoother,
    mod_depth_smoother: ParamSmoother,
    freeze_smoother: ParamSmoother,
    low_cut_smoother: ParamSmoother,
    high_cut_smoother: ParamSmoother,
    dry_wet_smoother: ParamSmoother,
    shimmer_mix_smoother: ParamSmoother,
    shimmer_lpf_smoother: ParamSmoother,
}

impl ReverbSuite {
    pub fn new(
        config: ReverbSuiteConfig,
        params: ReverbSuiteParams,
    ) -> Result<Self, ReverbSuiteError> {
        config.validate()?;
        params.validate()?;

        let sample_rate_hz = f64::from(config.sample_rate_hz);
        let tau_ms = config.smoothing_tau_ms;
        let max_pre_delay_samples =
            ((MAX_PRE_DELAY_MS * 0.001 * sample_rate_hz).ceil() as usize).max(8);

        let mut low_cut_l = BiquadFilter::new_identity();
        let mut low_cut_r = BiquadFilter::new_identity();
        low_cut_l.set_highpass(params.low_cut_hz, sample_rate_hz);
        low_cut_r.set_highpass(params.low_cut_hz, sample_rate_hz);

        let mut high_cut_l = BiquadFilter::new_identity();
        let mut high_cut_r = BiquadFilter::new_identity();
        high_cut_l.set_lowpass(params.high_cut_hz, sample_rate_hz);
        high_cut_r.set_lowpass(params.high_cut_hz, sample_rate_hz);

        let freeze_init = if params.freeze { 1.0 } else { 0.0 };
        let pre_delay_tau = tau_ms.max(PRE_DELAY_SMOOTHING_TAU_MS);
        let freeze_tau = tau_ms.max(FREEZE_SMOOTHING_TAU_MS);

        Ok(Self {
            config,
            params,
            sample_rate_hz,
            pre_delay_l: DelayLine::new(max_pre_delay_samples),
            pre_delay_r: DelayLine::new(max_pre_delay_samples),
            plate: PlateEngine::new(sample_rate_hz),
            hall: HallEngine::new(sample_rate_hz),
            room: RoomEngine::new(sample_rate_hz),
            shimmer: ShimmerEngine::new(sample_rate_hz),
            low_cut_l,
            low_cut_r,
            high_cut_l,
            high_cut_r,
            last_low_cut_hz: params.low_cut_hz,
            last_high_cut_hz: params.high_cut_hz,
            pre_delay_smoother: ParamSmoother::new(
                params.pre_delay_ms,
                pre_delay_tau,
                sample_rate_hz,
            ),
            decay_smoother: ParamSmoother::new(params.decay_seconds, tau_ms, sample_rate_hz),
            damping_smoother: ParamSmoother::new(params.damping_hz, tau_ms, sample_rate_hz),
            mod_rate_smoother: ParamSmoother::new(params.mod_rate_hz, tau_ms, sample_rate_hz),
            mod_depth_smoother: ParamSmoother::new(params.mod_depth, tau_ms, sample_rate_hz),
            freeze_smoother: ParamSmoother::new(freeze_init, freeze_tau, sample_rate_hz),
            low_cut_smoother: ParamSmoother::new(params.low_cut_hz, tau_ms, sample_rate_hz),
            high_cut_smoother: ParamSmoother::new(params.high_cut_hz, tau_ms, sample_rate_hz),
            dry_wet_smoother: ParamSmoother::new(params.dry_wet, tau_ms, sample_rate_hz),
            shimmer_mix_smoother: ParamSmoother::new(params.shimmer_mix, tau_ms, sample_rate_hz),
            shimmer_lpf_smoother: ParamSmoother::new(
                params.shimmer_feedback_lpf_hz,
                tau_ms,
                sample_rate_hz,
            ),
        })
    }

    pub const fn config(&self) -> ReverbSuiteConfig {
        self.config
    }

    pub const fn params(&self) -> ReverbSuiteParams {
        self.params
    }

    pub fn set_params(&mut self, params: ReverbSuiteParams) {
        let sanitized = params.sanitized();
        self.params = sanitized;
        self.pre_delay_smoother.set_target(sanitized.pre_delay_ms);
        self.decay_smoother.set_target(sanitized.decay_seconds);
        self.damping_smoother.set_target(sanitized.damping_hz);
        self.mod_rate_smoother.set_target(sanitized.mod_rate_hz);
        self.mod_depth_smoother.set_target(sanitized.mod_depth);
        self.freeze_smoother
            .set_target(if sanitized.freeze { 1.0 } else { 0.0 });
        self.low_cut_smoother.set_target(sanitized.low_cut_hz);
        self.high_cut_smoother.set_target(sanitized.high_cut_hz);
        self.dry_wet_smoother.set_target(sanitized.dry_wet);
        self.shimmer_mix_smoother.set_target(sanitized.shimmer_mix);
        self.shimmer_lpf_smoother
            .set_target(sanitized.shimmer_feedback_lpf_hz);
    }

    pub fn set_freeze(&mut self, freeze: bool) {
        self.params.freeze = freeze;
        self.freeze_smoother
            .set_target(if freeze { 1.0 } else { 0.0 });
    }

    pub fn reset(&mut self) {
        self.pre_delay_l.reset();
        self.pre_delay_r.reset();
        self.plate.reset();
        self.hall.reset();
        self.room.reset();
        self.shimmer.reset();
        self.low_cut_l.reset();
        self.low_cut_r.reset();
        self.high_cut_l.reset();
        self.high_cut_r.reset();

        self.pre_delay_smoother.reset(self.params.pre_delay_ms);
        self.decay_smoother.reset(self.params.decay_seconds);
        self.damping_smoother.reset(self.params.damping_hz);
        self.mod_rate_smoother.reset(self.params.mod_rate_hz);
        self.mod_depth_smoother.reset(self.params.mod_depth);
        self.freeze_smoother
            .reset(if self.params.freeze { 1.0 } else { 0.0 });
        self.low_cut_smoother.reset(self.params.low_cut_hz);
        self.high_cut_smoother.reset(self.params.high_cut_hz);
        self.dry_wet_smoother.reset(self.params.dry_wet);
        self.shimmer_mix_smoother.reset(self.params.shimmer_mix);
        self.shimmer_lpf_smoother
            .reset(self.params.shimmer_feedback_lpf_hz);

        self.low_cut_l
            .set_highpass(self.params.low_cut_hz, self.sample_rate_hz);
        self.low_cut_r
            .set_highpass(self.params.low_cut_hz, self.sample_rate_hz);
        self.high_cut_l
            .set_lowpass(self.params.high_cut_hz, self.sample_rate_hz);
        self.high_cut_r
            .set_lowpass(self.params.high_cut_hz, self.sample_rate_hz);
        self.last_low_cut_hz = self.params.low_cut_hz;
        self.last_high_cut_hz = self.params.high_cut_hz;
    }

    pub fn process_sample(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        let dry_l = sanitize_sample(in_l);
        let dry_r = sanitize_sample(in_r);

        let pre_delay_ms = self.pre_delay_smoother.next();
        let decay_seconds = self.decay_smoother.next();
        let damping_hz = self.damping_smoother.next();
        let mod_rate_hz = self.mod_rate_smoother.next();
        let mod_depth = self.mod_depth_smoother.next();
        let freeze_mix = self.freeze_smoother.next().clamp(0.0, 1.0);
        let low_cut_hz = self.low_cut_smoother.next();
        let high_cut_hz = self.high_cut_smoother.next();
        let dry_wet = self.dry_wet_smoother.next().clamp(0.0, 1.0);
        let shimmer_mix = self.shimmer_mix_smoother.next();
        let shimmer_lpf_hz = self.shimmer_lpf_smoother.next();

        let pre_delay_samples = pre_delay_ms * 0.001 * self.sample_rate_hz;
        let delayed_l = read_pre_delay(&self.pre_delay_l, dry_l, pre_delay_samples);
        let delayed_r = read_pre_delay(&self.pre_delay_r, dry_r, pre_delay_samples);
        self.pre_delay_l.push(dry_l);
        self.pre_delay_r.push(dry_r);

        let (raw_wet_l, raw_wet_r) = match self.params.algorithm {
            ReverbAlgorithm::Plate => self.plate.process_sample(
                delayed_l,
                delayed_r,
                decay_seconds,
                damping_hz,
                mod_rate_hz,
                mod_depth,
                freeze_mix,
            ),
            ReverbAlgorithm::Hall => self.hall.process_sample(
                delayed_l,
                delayed_r,
                decay_seconds,
                damping_hz,
                mod_rate_hz,
                mod_depth,
                freeze_mix,
            ),
            ReverbAlgorithm::Room => self.room.process_sample(
                delayed_l,
                delayed_r,
                decay_seconds,
                damping_hz,
                mod_rate_hz,
                mod_depth,
                freeze_mix,
            ),
            ReverbAlgorithm::Shimmer => self.shimmer.process_sample(
                delayed_l,
                delayed_r,
                decay_seconds,
                damping_hz,
                mod_rate_hz,
                mod_depth,
                freeze_mix,
                self.params.shimmer_interval.pitch_ratio(),
                shimmer_mix,
                shimmer_lpf_hz,
            ),
        };

        if (low_cut_hz - self.last_low_cut_hz).abs() > 1e-6 {
            self.low_cut_l.set_highpass(low_cut_hz, self.sample_rate_hz);
            self.low_cut_r.set_highpass(low_cut_hz, self.sample_rate_hz);
            self.last_low_cut_hz = low_cut_hz;
        }
        if (high_cut_hz - self.last_high_cut_hz).abs() > 1e-6 {
            self.high_cut_l
                .set_lowpass(high_cut_hz, self.sample_rate_hz);
            self.high_cut_r
                .set_lowpass(high_cut_hz, self.sample_rate_hz);
            self.last_high_cut_hz = high_cut_hz;
        }

        let shaped_l = self.high_cut_l.process(self.low_cut_l.process(raw_wet_l));
        let shaped_r = self.high_cut_r.process(self.low_cut_r.process(raw_wet_r));

        let dry_gain = 1.0 - dry_wet;
        let out_l = flush_denormal(dry_l * dry_gain + shaped_l * dry_wet);
        let out_r = flush_denormal(dry_r * dry_gain + shaped_r * dry_wet);
        (out_l, out_r)
    }

    pub fn process_block(
        &mut self,
        in_l: &[f64],
        in_r: &[f64],
        out_l: &mut [f64],
        out_r: &mut [f64],
    ) -> usize {
        let frames = in_l.len().min(in_r.len()).min(out_l.len()).min(out_r.len());
        for i in 0..frames {
            let (l, r) = self.process_sample(in_l[i], in_r[i]);
            out_l[i] = l;
            out_r[i] = r;
        }
        frames
    }

    pub fn process_block_f32(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> usize {
        let frames = in_l.len().min(in_r.len()).min(out_l.len()).min(out_r.len());
        for i in 0..frames {
            let (l, r) = self.process_sample(f64::from(in_l[i]), f64::from(in_r[i]));
            out_l[i] = l as f32;
            out_r[i] = r as f32;
        }
        frames
    }
}

#[derive(Debug, Clone)]
pub struct ReverbSuiteOfflineOutput {
    pub left: Vec<f32>,
    pub right: Vec<f32>,
    pub baseline_report: DetailedAcousticReport,
    pub wet_report: DetailedAcousticReport,
    pub delta: AcousticDelta,
}

pub fn render_reverb_suite_offline(
    config: ReverbSuiteConfig,
    params: ReverbSuiteParams,
    dry_left: &[f32],
    dry_right: &[f32],
    tail_frames: usize,
) -> Result<ReverbSuiteOfflineOutput, ReverbSuiteError> {
    if dry_left.len() != dry_right.len() {
        return Err(ReverbSuiteError::MismatchedChannelLength {
            left: dry_left.len(),
            right: dry_right.len(),
        });
    }
    let mut engine = ReverbSuite::new(config, params)?;
    let total_frames = dry_left.len().saturating_add(tail_frames);
    let mut padded_l = vec![0.0_f32; total_frames];
    let mut padded_r = vec![0.0_f32; total_frames];
    padded_l[..dry_left.len()].copy_from_slice(dry_left);
    padded_r[..dry_right.len()].copy_from_slice(dry_right);

    let mut wet_l = vec![0.0_f32; total_frames];
    let mut wet_r = vec![0.0_f32; total_frames];
    engine.process_block_f32(&padded_l, &padded_r, &mut wet_l, &mut wet_r);

    let sample_rate = SampleRate::new(config.sample_rate_hz)
        .map_err(|_| ReverbSuiteError::InvalidSampleRate(config.sample_rate_hz))?;
    let baseline_report = analyze_stereo_slices_detailed(&padded_l, &padded_r, sample_rate);
    let wet_report = analyze_stereo_slices_detailed(&wet_l, &wet_r, sample_rate);
    let delta = compute_acoustic_delta(&baseline_report, &wet_report);

    Ok(ReverbSuiteOfflineOutput {
        left: wet_l,
        right: wet_r,
        baseline_report,
        wet_report,
        delta,
    })
}

fn read_pre_delay(line: &DelayLine, current_input: f64, delay_samples: f64) -> f64 {
    let max_d = line.max_delay() as f64;
    let clamped = delay_samples.clamp(0.0, max_d);
    if clamped <= 1e-9 {
        current_input
    } else if clamped < 1.0 {
        let prev = line.read_fixed(1);
        current_input + (prev - current_input) * clamped
    } else {
        line.read_linear(clamped)
    }
}

fn sanitize_sample(value: f64) -> f64 {
    if value.is_finite() {
        flush_denormal(value)
    } else {
        0.0
    }
}

fn sanitize_clamp(value: f64, min: f64, max: f64, fallback: f64) -> f64 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback
    }
}

fn check_range(name: &'static str, value: f64, min: f64, max: f64) -> Result<(), ReverbSuiteError> {
    if !value.is_finite() || value < min || value > max {
        return Err(ReverbSuiteError::InvalidParameter { name, value });
    }
    Ok(())
}
