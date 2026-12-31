use std::f64::consts::PI;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const GRANULAR_CLOUD_SCHEMA_VERSION: u32 = 1;
pub const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
pub const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
pub const MIN_GRAIN_DURATION_MS: f64 = 1.0;
pub const MAX_GRAIN_DURATION_MS: f64 = 4_000.0;
pub const MIN_DENSITY_HZ: f64 = 0.1;
pub const MAX_DENSITY_HZ: f64 = 500.0;
pub const MIN_POSITION_NORM: f64 = 0.0;
pub const MAX_POSITION_NORM: f64 = 1.0;
pub const MIN_POSITION_SPRAY: f64 = 0.0;
pub const MAX_POSITION_SPRAY: f64 = 1.0;
pub const MIN_TIMING_JITTER: f64 = 0.0;
pub const MAX_TIMING_JITTER: f64 = 1.0;
pub const MIN_DURATION_JITTER: f64 = 0.0;
pub const MAX_DURATION_JITTER: f64 = 0.9;
pub const MIN_PITCH_SEMITONES: f64 = -48.0;
pub const MAX_PITCH_SEMITONES: f64 = 48.0;
pub const MIN_PITCH_SPRAY_CENTS: f64 = 0.0;
pub const MAX_PITCH_SPRAY_CENTS: f64 = 1_200.0;
pub const MIN_PAN_CENTER: f64 = -1.0;
pub const MAX_PAN_CENTER: f64 = 1.0;
pub const MIN_PAN_SPREAD: f64 = 0.0;
pub const MAX_PAN_SPREAD: f64 = 1.0;
pub const MIN_REVERSE_PROB: f64 = 0.0;
pub const MAX_REVERSE_PROB: f64 = 1.0;
pub const MIN_WINDOW_SHAPE: f64 = 0.0;
pub const MAX_WINDOW_SHAPE: f64 = 1.0;
pub const MIN_WINDOW_SKEW: f64 = -1.0;
pub const MAX_WINDOW_SKEW: f64 = 1.0;
pub const MIN_GAIN_DB: f64 = -60.0;
pub const MAX_GAIN_DB: f64 = 12.0;
pub const MIN_OVERLAP_CAP: usize = 1;
pub const MAX_OVERLAP_CAP: usize = 256;
pub const MAX_SCHEDULED_GRAINS: usize = 16_384;
pub const MAX_PLAN_HORIZON_MS: f64 = 600_000.0;

const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum GranularCloudPlannerError {
    #[error("不支持的颗粒云架构版本：{found}（要求 {required}）")]
    UnsupportedSchemaVersion { found: u32, required: u32 },

    #[error("采样率无效：{sample_rate_hz} Hz（允许范围 {MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ}）")]
    InvalidSampleRate { sample_rate_hz: u32 },

    #[error("参数存在非有限浮点值：{field}")]
    NonFiniteParameter { field: &'static str },

    #[error("参数超出合法闭区间：{field}={value}（允许范围 [{min}, {max}]）")]
    ParameterOutOfRange {
        field: &'static str,
        value: String,
        min: String,
        max: String,
    },

    #[error("重叠上限无效：{overlap_cap}（允许范围 {min}..={max}）")]
    InvalidOverlapCap {
        overlap_cap: usize,
        min: usize,
        max: usize,
    },

    #[error("规划时长无效：{horizon_ms} ms（需大于 0 且不超过 {max_ms} ms）")]
    InvalidPlanHorizon { horizon_ms: String, max_ms: String },

    #[error("源音频帧数无效：{source_frames}（必须大于 0）")]
    InvalidSourceFrameCount { source_frames: u64 },

    #[error("颗粒数量上限无效：{limit}（允许范围 1..={max}）")]
    InvalidGrainCountLimit { limit: usize, max: usize },

    #[error("窗函数相位无效：{phase}（允许范围 [0.0, 1.0]）")]
    InvalidWindowPhase { phase: String },

    #[error("序列化颗粒云数据失败：{detail}")]
    SerializationFailed { detail: String },

    #[error("反序列化颗粒云数据失败：{detail}")]
    DeserializationFailed { detail: String },

    #[error("颗粒云规划一致性校验失败：{detail}")]
    InconsistentPlan { detail: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Default)]
pub enum CloudWindowKind {
    #[default]
    Hann,
    Tukey,
    Blackman,
    Gaussian,
    Triangular,
    Trapezoid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Default)]
pub enum GrainDistributionMode {
    Periodic,
    #[default]
    Jittered,
    PoissonLike,
    BurstCluster,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Default)]
pub enum OverlapLimitPolicy {
    #[default]
    DropNew,
    StealOldest,
    DeferToNextSlot,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CloudWindowParams {
    pub kind: CloudWindowKind,
    pub shape: f64,
    pub skew: f64,
    pub gain_norm: bool,
}

impl Default for CloudWindowParams {
    fn default() -> Self {
        Self {
            kind: CloudWindowKind::Hann,
            shape: 0.5,
            skew: 0.0,
            gain_norm: true,
        }
    }
}

impl CloudWindowParams {
    pub fn validate(&self) -> Result<(), GranularCloudPlannerError> {
        validate_finite_range("window.shape", self.shape, MIN_WINDOW_SHAPE, MAX_WINDOW_SHAPE)?;
        validate_finite_range("window.skew", self.skew, MIN_WINDOW_SKEW, MAX_WINDOW_SKEW)?;
        Ok(())
    }

    fn evaluate_unchecked_phase(&self, phase: f64) -> f64 {
        let clamped_phase = phase.clamp(0.0, 1.0);
        let warped = apply_skew(clamped_phase, self.skew);
        let raw = match self.kind {
            CloudWindowKind::Hann => 0.5 * (1.0 - (2.0 * PI * warped).cos()),
            CloudWindowKind::Tukey => evaluate_tukey(warped, self.shape),
            CloudWindowKind::Blackman => {
                0.42 - 0.5 * (2.0 * PI * warped).cos() + 0.08 * (4.0 * PI * warped).cos()
            }
            CloudWindowKind::Gaussian => {
                let sigma = 0.12 + 0.38 * self.shape;
                let centered = (warped - 0.5) / sigma;
                (-0.5 * centered * centered).exp()
            }
            CloudWindowKind::Triangular => 1.0 - (2.0 * warped - 1.0).abs(),
            CloudWindowKind::Trapezoid => evaluate_trapezoid(warped, self.shape),
        };
        canonical_f64(raw.clamp(0.0, 1.0))
    }

    pub fn evaluate(&self, phase: f64) -> Result<f64, GranularCloudPlannerError> {
        self.validate()?;
        if !phase.is_finite() || !(0.0..=1.0).contains(&phase) {
            return Err(GranularCloudPlannerError::InvalidWindowPhase {
                phase: format!("{phase}"),
            });
        }
        Ok(self.evaluate_unchecked_phase(phase))
    }

    pub fn energy_factor(&self, resolution: usize) -> f64 {
        if self.validate().is_err() {
            return 1.0;
        }
        let steps = resolution.max(16);
        let mut sum_sq = 0.0;
        let denom = steps as f64;
        for idx in 0..steps {
            let phase = (idx as f64 + 0.5) / denom;
            let amp = self.evaluate_unchecked_phase(phase);
            sum_sq += amp * amp;
        }
        let mean_sq = sum_sq / denom;
        if mean_sq > 1e-6 {
            canonical_f64(mean_sq.sqrt())
        } else {
            1.0
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CloudSpreadParams {
    pub position_norm: f64,
    pub position_spray: f64,
    pub timing_jitter: f64,
    pub duration_jitter: f64,
    pub pitch_semitones: f64,
    pub pitch_spray_cents: f64,
    pub pan_center: f64,
    pub pan_spread: f64,
    pub reverse_prob: f64,
}

impl Default for CloudSpreadParams {
    fn default() -> Self {
        Self {
            position_norm: 0.25,
            position_spray: 0.15,
            timing_jitter: 0.25,
            duration_jitter: 0.1,
            pitch_semitones: 0.0,
            pitch_spray_cents: 8.0,
            pan_center: 0.0,
            pan_spread: 0.5,
            reverse_prob: 0.0,
        }
    }
}

impl CloudSpreadParams {
    pub fn validate(&self) -> Result<(), GranularCloudPlannerError> {
        validate_finite_range(
            "spread.position_norm",
            self.position_norm,
            MIN_POSITION_NORM,
            MAX_POSITION_NORM,
        )?;
        validate_finite_range(
            "spread.position_spray",
            self.position_spray,
            MIN_POSITION_SPRAY,
            MAX_POSITION_SPRAY,
        )?;
        validate_finite_range(
            "spread.timing_jitter",
            self.timing_jitter,
            MIN_TIMING_JITTER,
            MAX_TIMING_JITTER,
        )?;
        validate_finite_range(
            "spread.duration_jitter",
            self.duration_jitter,
            MIN_DURATION_JITTER,
            MAX_DURATION_JITTER,
        )?;
        validate_finite_range(
            "spread.pitch_semitones",
            self.pitch_semitones,
            MIN_PITCH_SEMITONES,
            MAX_PITCH_SEMITONES,
        )?;
        validate_finite_range(
            "spread.pitch_spray_cents",
            self.pitch_spray_cents,
            MIN_PITCH_SPRAY_CENTS,
            MAX_PITCH_SPRAY_CENTS,
        )?;
        validate_finite_range(
            "spread.pan_center",
            self.pan_center,
            MIN_PAN_CENTER,
            MAX_PAN_CENTER,
        )?;
        validate_finite_range(
            "spread.pan_spread",
            self.pan_spread,
            MIN_PAN_SPREAD,
            MAX_PAN_SPREAD,
        )?;
        validate_finite_range(
            "spread.reverse_prob",
            self.reverse_prob,
            MIN_REVERSE_PROB,
            MAX_REVERSE_PROB,
        )?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GranularCloudParams {
    pub schema_version: u32,
    pub sample_rate_hz: u32,
    pub grain_duration_ms: f64,
    pub density_hz: f64,
    pub overlap_cap: usize,
    pub overlap_policy: OverlapLimitPolicy,
    pub distribution_mode: GrainDistributionMode,
    pub window: CloudWindowParams,
    pub spread: CloudSpreadParams,
    pub gain_db: f64,
    pub energy_compensation: bool,
    pub seed: u64,
}

impl Default for GranularCloudParams {
    fn default() -> Self {
        Self {
            schema_version: GRANULAR_CLOUD_SCHEMA_VERSION,
            sample_rate_hz: 48_000,
            grain_duration_ms: 80.0,
            density_hz: 24.0,
            overlap_cap: 16,
            overlap_policy: OverlapLimitPolicy::DropNew,
            distribution_mode: GrainDistributionMode::Jittered,
            window: CloudWindowParams::default(),
            spread: CloudSpreadParams::default(),
            gain_db: 0.0,
            energy_compensation: true,
            seed: 0x5EED_2026_0001_0002,
        }
    }
}

impl GranularCloudParams {
    pub fn validate(&self) -> Result<(), GranularCloudPlannerError> {
        if self.schema_version != GRANULAR_CLOUD_SCHEMA_VERSION {
            return Err(GranularCloudPlannerError::UnsupportedSchemaVersion {
                found: self.schema_version,
                required: GRANULAR_CLOUD_SCHEMA_VERSION,
            });
        }
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(GranularCloudPlannerError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        validate_finite_range(
            "grain_duration_ms",
            self.grain_duration_ms,
            MIN_GRAIN_DURATION_MS,
            MAX_GRAIN_DURATION_MS,
        )?;
        validate_finite_range("density_hz", self.density_hz, MIN_DENSITY_HZ, MAX_DENSITY_HZ)?;
        if self.overlap_cap < MIN_OVERLAP_CAP || self.overlap_cap > MAX_OVERLAP_CAP {
            return Err(GranularCloudPlannerError::InvalidOverlapCap {
                overlap_cap: self.overlap_cap,
                min: MIN_OVERLAP_CAP,
                max: MAX_OVERLAP_CAP,
            });
        }
        validate_finite_range("gain_db", self.gain_db, MIN_GAIN_DB, MAX_GAIN_DB)?;
        self.window.validate()?;
        self.spread.validate()?;
        Ok(())
    }

    pub fn effective_overlap(&self) -> f64 {
        canonical_f64((self.grain_duration_ms / 1_000.0) * self.density_hz)
    }

    pub fn linear_gain(&self) -> f64 {
        canonical_f64(10.0_f64.powf(self.gain_db / 20.0))
    }

    pub fn gain_for_overlap(&self, active_overlap: usize, window_energy: f64) -> f64 {
        let base = self.linear_gain();
        if !self.energy_compensation {
            return base;
        }
        let overlap = active_overlap.max(1) as f64;
        let energy_norm = if self.window.gain_norm && window_energy > 1e-6 {
            (0.5 / window_energy).min(2.0)
        } else {
            1.0
        };
        canonical_f64((base * energy_norm) / overlap.sqrt())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScheduledGrainEvent {
    pub grain_id: u64,
    pub onset_frame: u64,
    pub end_frame: u64,
    pub duration_frames: u64,
    pub source_start_frame: u64,
    pub playback_rate: f64,
    pub pitch_cents_offset: f64,
    pub pan: f64,
    pub gain: f64,
    pub reversed: bool,
    pub window_kind: CloudWindowKind,
    pub window_shape: f64,
    pub window_skew: f64,
    pub active_overlap_at_onset: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct OverlapStats {
    pub peak_overlap: usize,
    pub average_overlap: f64,
    pub cap_limit: usize,
    pub dropped_count: usize,
    pub stolen_count: usize,
    pub deferred_count: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GranularCloudPlan {
    pub schema_version: u32,
    pub params: GranularCloudParams,
    pub source_frames: u64,
    pub horizon_ms: f64,
    pub horizon_frames: u64,
    pub events: Vec<ScheduledGrainEvent>,
    pub overlap_stats: OverlapStats,
    pub fingerprint_fnv1a64: u64,
}

#[derive(Debug, Clone, Copy)]
struct DeterministicPrng {
    state: u64,
}

impl DeterministicPrng {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn next_unit_f64(&mut self) -> f64 {
        let bits = self.next_u64() >> 11;
        canonical_f64((bits as f64) * (1.0 / ((1_u64 << 53) as f64)))
    }

    fn next_signed_unit_f64(&mut self) -> f64 {
        canonical_f64(self.next_unit_f64() * 2.0 - 1.0)
    }

    fn next_exp_unit(&mut self) -> f64 {
        let u = self.next_unit_f64().clamp(1e-9, 1.0 - 1e-9);
        canonical_f64(-(1.0 - u).ln())
    }
}

pub fn canonical_f64(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn validate_finite_range(
    field: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), GranularCloudPlannerError> {
    if !value.is_finite() {
        return Err(GranularCloudPlannerError::NonFiniteParameter { field });
    }
    if value < min || value > max {
        return Err(GranularCloudPlannerError::ParameterOutOfRange {
            field,
            value: format!("{value}"),
            min: format!("{min}"),
            max: format!("{max}"),
        });
    }
    Ok(())
}

fn apply_skew(phase: f64, skew: f64) -> f64 {
    if skew.abs() <= 1e-9 {
        return phase;
    }
    let exponent = 2.0_f64.powf(skew * 1.5);
    phase.clamp(0.0, 1.0).powf(exponent)
}

fn evaluate_tukey(phase: f64, shape: f64) -> f64 {
    let alpha = shape.clamp(0.0, 1.0);
    if alpha <= 1e-6 {
        return 1.0;
    }
    let half_alpha = 0.5 * alpha;
    if phase < half_alpha {
        0.5 * (1.0 - (PI * phase / half_alpha).cos())
    } else if phase > 1.0 - half_alpha {
        0.5 * (1.0 - (PI * (1.0 - phase) / half_alpha).cos())
    } else {
        1.0
    }
}

fn evaluate_trapezoid(phase: f64, shape: f64) -> f64 {
    let ramp = (0.02 + 0.48 * shape.clamp(0.0, 1.0)).min(0.5);
    if phase < ramp {
        phase / ramp
    } else if phase > 1.0 - ramp {
        (1.0 - phase) / ramp
    } else {
        1.0
    }
}

fn sample_duration_frames(
    params: &GranularCloudParams,
    prng: &mut DeterministicPrng,
) -> u64 {
    let base_frames = (params.grain_duration_ms / 1_000.0) * (params.sample_rate_hz as f64);
    let jitter_ratio = if params.spread.duration_jitter > 0.0 {
        1.0 + prng.next_signed_unit_f64() * params.spread.duration_jitter
    } else {
        1.0
    };
    (base_frames * jitter_ratio.max(0.1)).round().max(1.0) as u64
}

fn next_interval_frames(
    params: &GranularCloudParams,
    base_interval_frames: f64,
    burst_remaining: &mut usize,
    prng: &mut DeterministicPrng,
) -> u64 {
    let raw = match params.distribution_mode {
        GrainDistributionMode::Periodic => base_interval_frames,
        GrainDistributionMode::Jittered => {
            let jitter = prng.next_signed_unit_f64() * 0.45 * params.spread.timing_jitter;
            base_interval_frames * (1.0 + jitter)
        }
        GrainDistributionMode::PoissonLike => {
            let exp_factor = prng.next_exp_unit();
            let blend = params.spread.timing_jitter.max(0.35);
            base_interval_frames * ((1.0 - blend) + blend * exp_factor)
        }
        GrainDistributionMode::BurstCluster => {
            if *burst_remaining > 0 {
                *burst_remaining -= 1;
                let tight = 0.25 + 0.15 * prng.next_unit_f64();
                base_interval_frames * tight
            } else {
                *burst_remaining = 2 + (prng.next_u64() as usize % 3);
                let gap = 1.6 + 1.2 * prng.next_unit_f64() * params.spread.timing_jitter.max(0.5);
                base_interval_frames * gap
            }
        }
    };
    raw.round().max(1.0) as u64
}

fn prune_finished_active(active_ends: &mut Vec<(usize, u64)>, current_frame: u64) {
    active_ends.retain(|&(_, end_frame)| end_frame > current_frame);
}

fn earliest_active_end(active_ends: &[(usize, u64)]) -> Option<u64> {
    active_ends.iter().map(|&(_, end_frame)| end_frame).min()
}

pub fn plan_granular_cloud(
    params: &GranularCloudParams,
    source_frames: u64,
    horizon_ms: f64,
    max_grains: usize,
) -> Result<GranularCloudPlan, GranularCloudPlannerError> {
    params.validate()?;
    if source_frames == 0 {
        return Err(GranularCloudPlannerError::InvalidSourceFrameCount { source_frames });
    }
    if !horizon_ms.is_finite() || horizon_ms <= 0.0 || horizon_ms > MAX_PLAN_HORIZON_MS {
        return Err(GranularCloudPlannerError::InvalidPlanHorizon {
            horizon_ms: format!("{horizon_ms}"),
            max_ms: format!("{MAX_PLAN_HORIZON_MS}"),
        });
    }
    if max_grains == 0 || max_grains > MAX_SCHEDULED_GRAINS {
        return Err(GranularCloudPlannerError::InvalidGrainCountLimit {
            limit: max_grains,
            max: MAX_SCHEDULED_GRAINS,
        });
    }

    let horizon_frames = ((horizon_ms / 1_000.0) * (params.sample_rate_hz as f64))
        .round()
        .max(1.0) as u64;
    let base_interval_frames = (params.sample_rate_hz as f64 / params.density_hz).max(1.0);
    let window_energy = params.window.energy_factor(64);
    let mut prng = DeterministicPrng::new(params.seed);

    let mut events: Vec<ScheduledGrainEvent> = Vec::new();
    let mut active_ends: Vec<(usize, u64)> = Vec::new();
    let mut cursor_frame: u64 = 0;
    let mut next_grain_id: u64 = 1;
    let mut burst_remaining: usize = 0;
    let mut dropped_count: usize = 0;
    let mut stolen_count: usize = 0;
    let mut deferred_count: usize = 0;

    let max_iterations = max_grains.saturating_mul(8).max(64);
    let mut iterations: usize = 0;

    while cursor_frame < horizon_frames && events.len() < max_grains && iterations < max_iterations
    {
        iterations += 1;
        let mut onset_frame = cursor_frame;
        prune_finished_active(&mut active_ends, onset_frame);

        if active_ends.len() >= params.overlap_cap {
            match params.overlap_policy {
                OverlapLimitPolicy::DropNew => {
                    dropped_count += 1;
                    let step = next_interval_frames(
                        params,
                        base_interval_frames,
                        &mut burst_remaining,
                        &mut prng,
                    );
                    cursor_frame = cursor_frame.saturating_add(step);
                    continue;
                }
                OverlapLimitPolicy::StealOldest => {
                    if let Some((pos, &(event_idx, _))) = active_ends
                        .iter()
                        .enumerate()
                        .min_by_key(|&(_, &(idx, end))| (end, idx))
                    {
                        active_ends.swap_remove(pos);
                        if let Some(victim) = events.get_mut(event_idx) {
                            let new_end = onset_frame.max(victim.onset_frame.saturating_add(1));
                            victim.end_frame = victim.end_frame.min(new_end);
                            victim.duration_frames =
                                victim.end_frame.saturating_sub(victim.onset_frame);
                            stolen_count += 1;
                        }
                    }
                    prune_finished_active(&mut active_ends, onset_frame);
                    if active_ends.len() >= params.overlap_cap {
                        dropped_count += 1;
                        let step = next_interval_frames(
                            params,
                            base_interval_frames,
                            &mut burst_remaining,
                            &mut prng,
                        );
                        cursor_frame = cursor_frame.saturating_add(step);
                        continue;
                    }
                }
                OverlapLimitPolicy::DeferToNextSlot => {
                    if let Some(slot_frame) = earliest_active_end(&active_ends) {
                        if slot_frame >= horizon_frames {
                            dropped_count += 1;
                            break;
                        }
                        onset_frame = slot_frame;
                        deferred_count += 1;
                        prune_finished_active(&mut active_ends, onset_frame);
                    }
                }
            }
        }

        let duration_frames = sample_duration_frames(params, &mut prng);
        let end_frame = onset_frame.saturating_add(duration_frames);

        let pos_offset = prng.next_signed_unit_f64() * params.spread.position_spray;
        let normalized_pos = (params.spread.position_norm + pos_offset).clamp(0.0, 1.0);
        let max_source_idx = source_frames.saturating_sub(1);
        let source_start_frame = (normalized_pos * (max_source_idx as f64)).round() as u64;

        let pitch_cents_offset =
            canonical_f64(prng.next_signed_unit_f64() * params.spread.pitch_spray_cents);
        let total_semitones = params.spread.pitch_semitones + (pitch_cents_offset / 100.0);
        let playback_rate = canonical_f64(2.0_f64.powf(total_semitones / 12.0));

        let pan_offset = prng.next_signed_unit_f64() * params.spread.pan_spread;
        let pan = canonical_f64((params.spread.pan_center + pan_offset).clamp(-1.0, 1.0));
        let reversed = prng.next_unit_f64() < params.spread.reverse_prob;

        let active_overlap_at_onset = active_ends.len() + 1;
        let gain = params.gain_for_overlap(active_overlap_at_onset, window_energy);

        let event_idx = events.len();
        events.push(ScheduledGrainEvent {
            grain_id: next_grain_id,
            onset_frame,
            end_frame,
            duration_frames,
            source_start_frame: source_start_frame.min(max_source_idx),
            playback_rate,
            pitch_cents_offset,
            pan,
            gain,
            reversed,
            window_kind: params.window.kind,
            window_shape: canonical_f64(params.window.shape),
            window_skew: canonical_f64(params.window.skew),
            active_overlap_at_onset,
        });
        active_ends.push((event_idx, end_frame));
        next_grain_id += 1;

        let step = next_interval_frames(
            params,
            base_interval_frames,
            &mut burst_remaining,
            &mut prng,
        );
        cursor_frame = onset_frame.saturating_add(step);
    }

    events.retain(|ev| ev.duration_frames > 0 && ev.end_frame > ev.onset_frame);
    events.sort_by_key(|ev| (ev.onset_frame, ev.grain_id));

    let (peak_overlap, average_overlap) = compute_overlap_profile(&events, horizon_frames);
    let mut plan = GranularCloudPlan {
        schema_version: GRANULAR_CLOUD_SCHEMA_VERSION,
        params: params.clone(),
        source_frames,
        horizon_ms: canonical_f64(horizon_ms),
        horizon_frames,
        events,
        overlap_stats: OverlapStats {
            peak_overlap,
            average_overlap,
            cap_limit: params.overlap_cap,
            dropped_count,
            stolen_count,
            deferred_count,
        },
        fingerprint_fnv1a64: 0,
    };
    plan.fingerprint_fnv1a64 = compute_plan_fingerprint(&plan);
    Ok(plan)
}

pub fn compute_overlap_profile(
    events: &[ScheduledGrainEvent],
    horizon_frames: u64,
) -> (usize, f64) {
    if events.is_empty() || horizon_frames == 0 {
        return (0, 0.0);
    }
    let mut deltas: Vec<(u64, i64)> = Vec::with_capacity(events.len() * 2);
    for ev in events {
        if ev.onset_frame >= horizon_frames || ev.end_frame <= ev.onset_frame {
            continue;
        }
        let clipped_end = ev.end_frame.min(horizon_frames);
        deltas.push((ev.onset_frame, 1));
        deltas.push((clipped_end, -1));
    }
    deltas.sort_by_key(|&(frame, delta)| (frame, delta));

    let mut current: i64 = 0;
    let mut peak: i64 = 0;
    let mut weighted_sum: u128 = 0;
    let mut last_frame: u64 = 0;

    for (frame, delta) in deltas {
        if frame > last_frame && current > 0 {
            let span = (frame - last_frame) as u128;
            weighted_sum += span * (current as u128);
        }
        current += delta;
        if current > peak {
            peak = current;
        }
        last_frame = frame;
    }

    let avg = (weighted_sum as f64) / (horizon_frames as f64);
    (peak.max(0) as usize, canonical_f64(avg))
}

pub fn verify_cloud_plan(plan: &GranularCloudPlan) -> Result<(), GranularCloudPlannerError> {
    if plan.schema_version != GRANULAR_CLOUD_SCHEMA_VERSION {
        return Err(GranularCloudPlannerError::UnsupportedSchemaVersion {
            found: plan.schema_version,
            required: GRANULAR_CLOUD_SCHEMA_VERSION,
        });
    }
    plan.params.validate()?;
    if plan.source_frames == 0 {
        return Err(GranularCloudPlannerError::InvalidSourceFrameCount {
            source_frames: plan.source_frames,
        });
    }
    if !plan.horizon_ms.is_finite()
        || plan.horizon_ms <= 0.0
        || plan.horizon_ms > MAX_PLAN_HORIZON_MS
    {
        return Err(GranularCloudPlannerError::InvalidPlanHorizon {
            horizon_ms: format!("{}", plan.horizon_ms),
            max_ms: format!("{MAX_PLAN_HORIZON_MS}"),
        });
    }
    for (idx, ev) in plan.events.iter().enumerate() {
        if ev.end_frame <= ev.onset_frame
            || ev.duration_frames != ev.end_frame.saturating_sub(ev.onset_frame)
        {
            return Err(GranularCloudPlannerError::InconsistentPlan {
                detail: format!("事件 {idx} 的起止帧与时长不一致"),
            });
        }
        if ev.source_start_frame >= plan.source_frames {
            return Err(GranularCloudPlannerError::InconsistentPlan {
                detail: format!("事件 {idx} 的源采样起点越界"),
            });
        }
        if !ev.playback_rate.is_finite() || ev.playback_rate <= 0.0 {
            return Err(GranularCloudPlannerError::InconsistentPlan {
                detail: format!("事件 {idx} 的播放速率无效"),
            });
        }
        if !ev.pan.is_finite() || ev.pan < -1.0 || ev.pan > 1.0 {
            return Err(GranularCloudPlannerError::InconsistentPlan {
                detail: format!("事件 {idx} 的声像超出 [-1.0, 1.0]"),
            });
        }
        if !ev.gain.is_finite() || ev.gain < 0.0 {
            return Err(GranularCloudPlannerError::InconsistentPlan {
                detail: format!("事件 {idx} 的增益无效"),
            });
        }
        if idx > 0 {
            let prev = &plan.events[idx - 1];
            if (ev.onset_frame, ev.grain_id) < (prev.onset_frame, prev.grain_id) {
                return Err(GranularCloudPlannerError::InconsistentPlan {
                    detail: format!("事件序列未按起始帧与编号升序排列（索引 {idx}）"),
                });
            }
        }
    }

    let (peak, _) = compute_overlap_profile(&plan.events, plan.horizon_frames);
    if peak > plan.params.overlap_cap {
        return Err(GranularCloudPlannerError::InconsistentPlan {
            detail: format!(
                "峰值重叠 {peak} 超过上限 {}",
                plan.params.overlap_cap
            ),
        });
    }
    if peak != plan.overlap_stats.peak_overlap {
        return Err(GranularCloudPlannerError::InconsistentPlan {
            detail: format!(
                "统计峰值重叠 {} 与实际重算结果 {peak} 不一致",
                plan.overlap_stats.peak_overlap
            ),
        });
    }
    let computed_fp = compute_plan_fingerprint(plan);
    if computed_fp != plan.fingerprint_fnv1a64 {
        return Err(GranularCloudPlannerError::InconsistentPlan {
            detail: format!(
                "规划指纹不一致：记录为 {:016x}，重算为 {:016x}",
                plan.fingerprint_fnv1a64, computed_fp
            ),
        });
    }
    Ok(())
}

pub fn compute_plan_fingerprint(plan: &GranularCloudPlan) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    hash_u32(&mut hash, plan.schema_version);
    hash_u32(&mut hash, plan.params.sample_rate_hz);
    hash_u64(&mut hash, plan.params.seed);
    hash_u64(&mut hash, plan.params.overlap_cap as u64);
    hash_f64(&mut hash, plan.params.grain_duration_ms);
    hash_f64(&mut hash, plan.params.density_hz);
    hash_u64(&mut hash, plan.source_frames);
    hash_u64(&mut hash, plan.horizon_frames);
    hash_u64(&mut hash, plan.events.len() as u64);
    for ev in &plan.events {
        hash_u64(&mut hash, ev.grain_id);
        hash_u64(&mut hash, ev.onset_frame);
        hash_u64(&mut hash, ev.end_frame);
        hash_u64(&mut hash, ev.source_start_frame);
        hash_f64(&mut hash, ev.playback_rate);
        hash_f64(&mut hash, ev.pan);
        hash_f64(&mut hash, ev.gain);
        hash_u8(&mut hash, u8::from(ev.reversed));
    }
    hash
}

fn hash_u8(hash: &mut u64, byte: u8) {
    *hash ^= u64::from(byte);
    *hash = hash.wrapping_mul(FNV1A_PRIME);
}

fn hash_u32(hash: &mut u64, value: u32) {
    for byte in value.to_le_bytes() {
        hash_u8(hash, byte);
    }
}

fn hash_u64(hash: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        hash_u8(hash, byte);
    }
}

fn hash_f64(hash: &mut u64, value: f64) {
    let scaled = (canonical_f64(value) * 1_000_000_000.0).round() as i64;
    hash_u64(hash, scaled as u64);
}

pub fn encode_cloud_params_json(
    params: &GranularCloudParams,
) -> Result<String, GranularCloudPlannerError> {
    params.validate()?;
    serde_json::to_string_pretty(params).map_err(|err| {
        GranularCloudPlannerError::SerializationFailed {
            detail: err.to_string(),
        }
    })
}

pub fn decode_cloud_params_json(raw: &str) -> Result<GranularCloudParams, GranularCloudPlannerError> {
    let params: GranularCloudParams = serde_json::from_str(raw).map_err(|err| {
        GranularCloudPlannerError::DeserializationFailed {
            detail: err.to_string(),
        }
    })?;
    params.validate()?;
    Ok(params)
}

pub fn encode_cloud_plan_json(
    plan: &GranularCloudPlan,
) -> Result<String, GranularCloudPlannerError> {
    verify_cloud_plan(plan)?;
    serde_json::to_string_pretty(plan).map_err(|err| {
        GranularCloudPlannerError::SerializationFailed {
            detail: err.to_string(),
        }
    })
}

pub fn decode_cloud_plan_json(raw: &str) -> Result<GranularCloudPlan, GranularCloudPlannerError> {
    let plan: GranularCloudPlan = serde_json::from_str(raw).map_err(|err| {
        GranularCloudPlannerError::DeserializationFailed {
            detail: err.to_string(),
        }
    })?;
    verify_cloud_plan(&plan)?;
    Ok(plan)
}

#[cfg(test)]
mod tests;
