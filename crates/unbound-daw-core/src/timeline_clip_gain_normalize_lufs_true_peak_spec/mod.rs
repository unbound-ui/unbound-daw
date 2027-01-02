use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_MIN_GAIN_DB: f64 = -48.0;
const DEFAULT_MAX_GAIN_DB: f64 = 24.0;
const DEFAULT_NOISE_FLOOR_DBFS: f64 = -90.0;
const DEFAULT_TRUE_PEAK_CEILING_DBTP: f64 = -1.0;
const DEFAULT_OVERSAMPLE_FACTOR: u8 = 4;
const DEFAULT_MAX_BATCH_CLIPS: usize = 4096;
const DEFAULT_MAX_UNDO_DEPTH: usize = 128;

const MIN_TARGET_DBFS: f64 = -60.0;
const MAX_TARGET_DBFS: f64 = 0.0;
const MAX_RMS_TARGET_DBFS: f64 = -3.0;
const MIN_TARGET_LUFS: f64 = -60.0;
const MAX_TARGET_LUFS: f64 = -3.0;
const MIN_TRUE_PEAK_CEILING_DBTP: f64 = -24.0;
const MAX_TRUE_PEAK_CEILING_DBTP: f64 = 0.0;
const MIN_ALLOWED_GAIN_DB: f64 = -96.0;
const MAX_ALLOWED_GAIN_DB: f64 = 60.0;
const MIN_NOISE_FLOOR_DBFS: f64 = -144.0;
const MAX_NOISE_FLOOR_DBFS: f64 = -24.0;
const MAX_SOFT_CLIP_MARGIN_DB: f64 = 6.0;
const GAIN_EPSILON_DB: f64 = 1e-6;
const ABSOLUTE_LUFS_GATE: f64 = -70.0;
const RELATIVE_LUFS_GATE_OFFSET: f64 = -10.0;
const LUFS_OFFSET_DB: f64 = -0.691;
const MIN_LINEAR_AMPLITUDE: f64 = 1e-12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NormalizationRevision(pub u64);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NormalizeError {
    NonFiniteParameter,
    InvalidTargetDbfs,
    InvalidTargetLufs,
    InvalidTruePeakCeiling,
    InvalidGainRange,
    InvalidSampleRate,
    EmptyMeasurement,
    SilentClipMeasurement,
    InvalidClipDuration,
    InvalidOversampleFactor,
    InvalidClipGainDb,
    ClipNotFound(ClipId),
    RevisionConflict { expected: u64, actual: u64 },
    NothingToUndo,
    NothingToRedo,
    BatchLimitExceeded,
    EmptySelection,
    InvalidNoiseFloor,
    InvalidSoftClipMargin,
}

impl fmt::Display for NormalizeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteParameter => write!(f, "归一化参数包含非有限数值"),
            Self::InvalidTargetDbfs => write!(f, "目标电平超出允许范围"),
            Self::InvalidTargetLufs => write!(f, "目标集成响度超出允许范围"),
            Self::InvalidTruePeakCeiling => write!(f, "真峰值上限超出允许范围"),
            Self::InvalidGainRange => write!(f, "允许增益调整范围无效"),
            Self::InvalidSampleRate => write!(f, "采样率必须大于零"),
            Self::EmptyMeasurement => write!(f, "片段测量数据为空或未包含有效样本"),
            Self::SilentClipMeasurement => write!(f, "片段为静音或低于噪声门限，无法执行归一化"),
            Self::InvalidClipDuration => write!(f, "片段时长必须大于零"),
            Self::InvalidOversampleFactor => {
                write!(f, "真峰值过采样倍率无效，仅支持 1、2、4 或 8 倍")
            }
            Self::InvalidClipGainDb => write!(f, "片段增益值超出允许范围"),
            Self::ClipNotFound(id) => write!(f, "找不到指定片段编号：{}", id.0),
            Self::RevisionConflict { expected, actual } => {
                write!(f, "修订号冲突，期望 {}，实际 {}", expected, actual)
            }
            Self::NothingToUndo => write!(f, "撤销栈已空，无可撤销记录"),
            Self::NothingToRedo => write!(f, "重做栈已空，无可重做记录"),
            Self::BatchLimitExceeded => write!(f, "单次批处理片段数量超出上限"),
            Self::EmptySelection => write!(f, "未选择任何需要归一化的片段"),
            Self::InvalidNoiseFloor => write!(f, "噪声门限超出允许范围"),
            Self::InvalidSoftClipMargin => write!(f, "软裁剪余量超出允许范围"),
        }
    }
}

impl Error for NormalizeError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NormalizeMode {
    SamplePeak {
        target_dbfs: f64,
    },
    Rms {
        target_dbfs: f64,
        compensate_crest_factor: bool,
    },
    IntegratedLufs {
        target_lufs: f64,
    },
}

impl NormalizeMode {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::SamplePeak { .. } => "样本峰值归一化",
            Self::Rms { .. } => "均方根电平归一化",
            Self::IntegratedLufs { .. } => "集成响度归一化",
        }
    }

    pub fn validate(&self) -> Result<(), NormalizeError> {
        match *self {
            Self::SamplePeak { target_dbfs } => {
                if !target_dbfs.is_finite() {
                    return Err(NormalizeError::NonFiniteParameter);
                }
                if !(MIN_TARGET_DBFS..=MAX_TARGET_DBFS).contains(&target_dbfs) {
                    return Err(NormalizeError::InvalidTargetDbfs);
                }
                Ok(())
            }
            Self::Rms { target_dbfs, .. } => {
                if !target_dbfs.is_finite() {
                    return Err(NormalizeError::NonFiniteParameter);
                }
                if !(MIN_TARGET_DBFS..=MAX_RMS_TARGET_DBFS).contains(&target_dbfs) {
                    return Err(NormalizeError::InvalidTargetDbfs);
                }
                Ok(())
            }
            Self::IntegratedLufs { target_lufs } => {
                if !target_lufs.is_finite() {
                    return Err(NormalizeError::NonFiniteParameter);
                }
                if !(MIN_TARGET_LUFS..=MAX_TARGET_LUFS).contains(&target_lufs) {
                    return Err(NormalizeError::InvalidTargetLufs);
                }
                Ok(())
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GroupLinkMode {
    #[default]
    Independent,
    LinkedRelative,
}

impl GroupLinkMode {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Independent => "各片段独立归一化",
            Self::LinkedRelative => "编组相对平衡归一化",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TruePeakPolicy {
    pub ceiling_dbtp: f64,
    pub oversample_factor: u8,
    pub clamp_on_exceed: bool,
}

impl Default for TruePeakPolicy {
    fn default() -> Self {
        Self {
            ceiling_dbtp: DEFAULT_TRUE_PEAK_CEILING_DBTP,
            oversample_factor: DEFAULT_OVERSAMPLE_FACTOR,
            clamp_on_exceed: true,
        }
    }
}

impl TruePeakPolicy {
    pub fn validate(&self) -> Result<(), NormalizeError> {
        if !self.ceiling_dbtp.is_finite() {
            return Err(NormalizeError::NonFiniteParameter);
        }
        if !(MIN_TRUE_PEAK_CEILING_DBTP..=MAX_TRUE_PEAK_CEILING_DBTP).contains(&self.ceiling_dbtp) {
            return Err(NormalizeError::InvalidTruePeakCeiling);
        }
        match self.oversample_factor {
            1 | 2 | 4 | 8 => Ok(()),
            _ => Err(NormalizeError::InvalidOversampleFactor),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClipNormalizeConfig {
    pub mode: NormalizeMode,
    pub group_link: GroupLinkMode,
    pub true_peak: TruePeakPolicy,
    pub min_gain_db: f64,
    pub max_gain_db: f64,
    pub noise_floor_dbfs: f64,
    pub silence_skip: bool,
    pub soft_clip_margin_db: f64,
    pub max_batch_clips: usize,
    pub max_undo_depth: usize,
}

impl Default for ClipNormalizeConfig {
    fn default() -> Self {
        Self {
            mode: NormalizeMode::IntegratedLufs { target_lufs: -14.0 },
            group_link: GroupLinkMode::Independent,
            true_peak: TruePeakPolicy::default(),
            min_gain_db: DEFAULT_MIN_GAIN_DB,
            max_gain_db: DEFAULT_MAX_GAIN_DB,
            noise_floor_dbfs: DEFAULT_NOISE_FLOOR_DBFS,
            silence_skip: true,
            soft_clip_margin_db: 0.0,
            max_batch_clips: DEFAULT_MAX_BATCH_CLIPS,
            max_undo_depth: DEFAULT_MAX_UNDO_DEPTH,
        }
    }
}

impl ClipNormalizeConfig {
    pub fn validate(&self) -> Result<(), NormalizeError> {
        self.mode.validate()?;
        self.true_peak.validate()?;
        if !self.min_gain_db.is_finite()
            || !self.max_gain_db.is_finite()
            || !self.noise_floor_dbfs.is_finite()
            || !self.soft_clip_margin_db.is_finite()
        {
            return Err(NormalizeError::NonFiniteParameter);
        }
        if self.min_gain_db < MIN_ALLOWED_GAIN_DB
            || self.max_gain_db > MAX_ALLOWED_GAIN_DB
            || self.min_gain_db > 0.0
            || self.max_gain_db < 0.0
            || self.min_gain_db > self.max_gain_db
        {
            return Err(NormalizeError::InvalidGainRange);
        }
        if !(MIN_NOISE_FLOOR_DBFS..=MAX_NOISE_FLOOR_DBFS).contains(&self.noise_floor_dbfs) {
            return Err(NormalizeError::InvalidNoiseFloor);
        }
        if !(0.0..=MAX_SOFT_CLIP_MARGIN_DB).contains(&self.soft_clip_margin_db) {
            return Err(NormalizeError::InvalidSoftClipMargin);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClipLoudnessMeasurement {
    pub sample_peak_dbfs: f64,
    pub true_peak_dbtp: f64,
    pub rms_dbfs: f64,
    pub integrated_lufs: f64,
    pub crest_factor_db: f64,
    pub duration_frames: u64,
    pub sample_rate_hz: u32,
    pub channel_count: u16,
    pub is_silent: bool,
}

impl ClipLoudnessMeasurement {
    pub fn validate(&self) -> Result<(), NormalizeError> {
        if self.sample_rate_hz == 0 {
            return Err(NormalizeError::InvalidSampleRate);
        }
        if self.duration_frames == 0 || self.channel_count == 0 {
            return Err(NormalizeError::InvalidClipDuration);
        }
        if !self.sample_peak_dbfs.is_finite()
            || !self.true_peak_dbtp.is_finite()
            || !self.rms_dbfs.is_finite()
            || !self.integrated_lufs.is_finite()
            || !self.crest_factor_db.is_finite()
        {
            return Err(NormalizeError::NonFiniteParameter);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClipGainState {
    pub clip_id: ClipId,
    pub track_id: TrackId,
    pub label_zh: String,
    pub original_gain_db: f64,
    pub cumulative_gain_db: f64,
    pub measurement: ClipLoudnessMeasurement,
    pub locked: bool,
}

impl ClipGainState {
    pub fn new(
        clip_id: ClipId,
        track_id: TrackId,
        label_zh: String,
        measurement: ClipLoudnessMeasurement,
    ) -> Result<Self, NormalizeError> {
        measurement.validate()?;
        Ok(Self {
            clip_id,
            track_id,
            label_zh,
            original_gain_db: 0.0,
            cumulative_gain_db: 0.0,
            measurement,
            locked: false,
        })
    }

    pub fn validate(&self) -> Result<(), NormalizeError> {
        self.measurement.validate()?;
        if !self.original_gain_db.is_finite() || !self.cumulative_gain_db.is_finite() {
            return Err(NormalizeError::NonFiniteParameter);
        }
        if !(MIN_ALLOWED_GAIN_DB..=MAX_ALLOWED_GAIN_DB).contains(&self.cumulative_gain_db)
            || !(MIN_ALLOWED_GAIN_DB..=MAX_ALLOWED_GAIN_DB).contains(&self.original_gain_db)
        {
            return Err(NormalizeError::InvalidClipGainDb);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipNormalizeOutcomeStatus {
    Applied,
    ClampedByTruePeak,
    ClampedByGainLimit,
    SkippedSilent,
    SkippedLocked,
    Unchanged,
}

impl ClipNormalizeOutcomeStatus {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Applied => "已应用",
            Self::ClampedByTruePeak => "已按真峰值上限裁剪",
            Self::ClampedByGainLimit => "已按增益范围限幅",
            Self::SkippedSilent => "静音跳过",
            Self::SkippedLocked => "锁定跳过",
            Self::Unchanged => "无需调整",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClipNormalizeItemResult {
    pub clip_id: ClipId,
    pub track_id: TrackId,
    pub status: ClipNormalizeOutcomeStatus,
    pub previous_gain_db: f64,
    pub requested_delta_db: f64,
    pub applied_delta_db: f64,
    pub final_gain_db: f64,
    pub predicted_peak_dbfs: f64,
    pub predicted_true_peak_dbtp: f64,
    pub predicted_rms_dbfs: f64,
    pub predicted_lufs: f64,
    pub true_peak_reduction_db: f64,
    pub gain_limit_clamped: bool,
    pub exceeds_true_peak_ceiling: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NormalizeBatchSummary {
    pub total_selected: usize,
    pub applied_count: usize,
    pub clamped_true_peak_count: usize,
    pub clamped_gain_limit_count: usize,
    pub skipped_silent_count: usize,
    pub skipped_locked_count: usize,
    pub unchanged_count: usize,
    pub max_predicted_true_peak_dbtp: f64,
    pub common_group_delta_db: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClipNormalizePlan {
    pub revision: NormalizationRevision,
    pub mode: NormalizeMode,
    pub group_link: GroupLinkMode,
    pub true_peak: TruePeakPolicy,
    pub items: BTreeMap<ClipId, ClipNormalizeItemResult>,
    pub summary: NormalizeBatchSummary,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClipGainDeltaRecord {
    pub clip_id: ClipId,
    pub before_gain_db: f64,
    pub after_gain_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NormalizeTransaction {
    pub tx_id: u64,
    pub label_zh: String,
    pub base_revision: u64,
    pub next_revision: u64,
    pub deltas: Vec<ClipGainDeltaRecord>,
}

pub fn linear_to_db(linear: f64) -> f64 {
    let clamped = if linear.is_finite() {
        linear.abs().max(MIN_LINEAR_AMPLITUDE)
    } else {
        MIN_LINEAR_AMPLITUDE
    };
    20.0 * clamped.log10()
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        return 0.0;
    }
    10.0_f64.powf(db / 20.0)
}

fn catmull_rom_interpolate(p0: f64, p1: f64, p2: f64, p3: f64, t: f64) -> f64 {
    let t2 = t * t;
    let t3 = t2 * t;
    0.5 * ((2.0 * p1)
        + (-p0 + p2) * t
        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
        + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t3)
}

pub fn estimate_true_peak_linear(
    samples: &[f64],
    oversample_factor: u8,
) -> Result<f64, NormalizeError> {
    if samples.is_empty() {
        return Err(NormalizeError::EmptyMeasurement);
    }
    match oversample_factor {
        1 | 2 | 4 | 8 => {}
        _ => return Err(NormalizeError::InvalidOversampleFactor),
    }
    let mut peak = 0.0_f64;
    for &sample in samples {
        if !sample.is_finite() {
            return Err(NormalizeError::NonFiniteParameter);
        }
        let abs_s = sample.abs();
        if abs_s > peak {
            peak = abs_s;
        }
    }
    if oversample_factor == 1 || samples.len() < 2 {
        return Ok(peak);
    }
    let last_idx = samples.len().saturating_sub(1);
    let steps = usize::from(oversample_factor);
    for idx in 0..last_idx {
        let p0 = if idx == 0 {
            samples[0]
        } else {
            samples[idx - 1]
        };
        let p1 = samples[idx];
        let p2 = samples[idx + 1];
        let p3 = if idx + 2 <= last_idx {
            samples[idx + 2]
        } else {
            samples[last_idx]
        };
        for sub in 1..steps {
            let t = (sub as f64) / (steps as f64);
            let interp = catmull_rom_interpolate(p0, p1, p2, p3, t).abs();
            if interp > peak {
                peak = interp;
            }
        }
    }
    Ok(peak)
}

fn apply_k_weighting_stage(samples: &[f64], sample_rate_hz: u32) -> Vec<f64> {
    let fs = sample_rate_hz as f64;
    let f0_shelf = 1681.974450955533;
    let gain_shelf = 3.999843853973347;
    let q_shelf = 0.7071752369554196;
    let k_shelf = (core::f64::consts::PI * f0_shelf / fs).tan();
    let vh = 10.0_f64.powf(gain_shelf / 20.0);
    let vb = vh.powf(0.4996667741545416);
    let a0_s = 1.0 + k_shelf / q_shelf + k_shelf * k_shelf;
    let b0_s = (vh + vb * k_shelf / q_shelf + k_shelf * k_shelf) / a0_s;
    let b1_s = (2.0 * (k_shelf * k_shelf - vh)) / a0_s;
    let b2_s = (vh - vb * k_shelf / q_shelf + k_shelf * k_shelf) / a0_s;
    let a1_s = (2.0 * (k_shelf * k_shelf - 1.0)) / a0_s;
    let a2_s = (1.0 - k_shelf / q_shelf + k_shelf * k_shelf) / a0_s;

    let f0_hp = 38.13547087602444;
    let q_hp = 0.5003270373238773;
    let k_hp = (core::f64::consts::PI * f0_hp / fs).tan();
    let a0_h = 1.0 + k_hp / q_hp + k_hp * k_hp;
    let b0_h = 1.0 / a0_h;
    let b1_h = -2.0 / a0_h;
    let b2_h = 1.0 / a0_h;
    let a1_h = (2.0 * (k_hp * k_hp - 1.0)) / a0_h;
    let a2_h = (1.0 - k_hp / q_hp + k_hp * k_hp) / a0_h;

    let mut out = Vec::with_capacity(samples.len());
    let mut s_z1 = 0.0_f64;
    let mut s_z2 = 0.0_f64;
    let mut h_z1 = 0.0_f64;
    let mut h_z2 = 0.0_f64;
    for &x in samples {
        let s_out = b0_s * x + s_z1;
        s_z1 = b1_s * x - a1_s * s_out + s_z2;
        s_z2 = b2_s * x - a2_s * s_out;

        let h_out = b0_h * s_out + h_z1;
        h_z1 = b1_h * s_out - a1_h * h_out + h_z2;
        h_z2 = b2_h * s_out - a2_h * h_out;
        out.push(h_out);
    }
    out
}

fn compute_integrated_lufs_mono(samples: &[f64], sample_rate_hz: u32) -> f64 {
    let weighted = apply_k_weighting_stage(samples, sample_rate_hz);
    let block_len = ((sample_rate_hz as f64) * 0.4).round() as usize;
    let hop_len = ((sample_rate_hz as f64) * 0.1).round().max(1.0) as usize;
    let mut block_powers = Vec::new();
    if weighted.len() >= block_len && block_len > 0 {
        let mut start = 0usize;
        while start + block_len <= weighted.len() {
            let mut sum_sq = 0.0_f64;
            for &s in &weighted[start..start + block_len] {
                sum_sq += s * s;
            }
            block_powers.push(sum_sq / (block_len as f64));
            start += hop_len;
        }
    } else {
        let mut sum_sq = 0.0_f64;
        for &s in &weighted {
            sum_sq += s * s;
        }
        block_powers.push(sum_sq / (weighted.len() as f64));
    }

    let mut abs_gated = Vec::new();
    for power in block_powers {
        let loudness = if power > MIN_LINEAR_AMPLITUDE * MIN_LINEAR_AMPLITUDE {
            LUFS_OFFSET_DB + 10.0 * power.log10()
        } else {
            -144.0
        };
        if loudness >= ABSOLUTE_LUFS_GATE {
            abs_gated.push(power);
        }
    }
    if abs_gated.is_empty() {
        return -144.0;
    }
    let abs_mean: f64 = abs_gated.iter().sum::<f64>() / (abs_gated.len() as f64);
    let rel_threshold = LUFS_OFFSET_DB + 10.0 * abs_mean.log10() + RELATIVE_LUFS_GATE_OFFSET;
    let mut rel_gated = Vec::new();
    for power in abs_gated {
        let loudness = LUFS_OFFSET_DB + 10.0 * power.log10();
        if loudness >= rel_threshold {
            rel_gated.push(power);
        }
    }
    if rel_gated.is_empty() {
        return LUFS_OFFSET_DB + 10.0 * abs_mean.log10();
    }
    let final_mean: f64 = rel_gated.iter().sum::<f64>() / (rel_gated.len() as f64);
    LUFS_OFFSET_DB + 10.0 * final_mean.log10()
}

pub fn measure_buffer_mono(
    samples: &[f64],
    sample_rate_hz: u32,
    oversample_factor: u8,
    noise_floor_dbfs: f64,
) -> Result<ClipLoudnessMeasurement, NormalizeError> {
    if samples.is_empty() {
        return Err(NormalizeError::EmptyMeasurement);
    }
    if sample_rate_hz == 0 {
        return Err(NormalizeError::InvalidSampleRate);
    }
    if !noise_floor_dbfs.is_finite() {
        return Err(NormalizeError::NonFiniteParameter);
    }
    if !(MIN_NOISE_FLOOR_DBFS..=MAX_NOISE_FLOOR_DBFS).contains(&noise_floor_dbfs) {
        return Err(NormalizeError::InvalidNoiseFloor);
    }
    let true_peak_lin = estimate_true_peak_linear(samples, oversample_factor)?;
    let mut sample_peak_lin = 0.0_f64;
    let mut sum_sq = 0.0_f64;
    for &sample in samples {
        let abs_s = sample.abs();
        if abs_s > sample_peak_lin {
            sample_peak_lin = abs_s;
        }
        sum_sq += sample * sample;
    }
    let rms_lin = (sum_sq / (samples.len() as f64)).sqrt();
    let sample_peak_dbfs = linear_to_db(sample_peak_lin);
    let true_peak_dbtp = linear_to_db(true_peak_lin);
    let rms_dbfs = linear_to_db(rms_lin);
    let integrated_lufs = compute_integrated_lufs_mono(samples, sample_rate_hz);
    let crest_factor_db = (sample_peak_dbfs - rms_dbfs).max(0.0);
    let is_silent = sample_peak_dbfs <= noise_floor_dbfs;
    Ok(ClipLoudnessMeasurement {
        sample_peak_dbfs,
        true_peak_dbtp,
        rms_dbfs,
        integrated_lufs,
        crest_factor_db,
        duration_frames: samples.len() as u64,
        sample_rate_hz,
        channel_count: 1,
        is_silent,
    })
}

fn compute_target_delta_db(clip: &ClipGainState, mode: NormalizeMode) -> f64 {
    let current = clip.cumulative_gain_db;
    match mode {
        NormalizeMode::SamplePeak { target_dbfs } => {
            let current_peak = clip.measurement.sample_peak_dbfs + current;
            target_dbfs - current_peak
        }
        NormalizeMode::Rms {
            target_dbfs,
            compensate_crest_factor,
        } => {
            let current_rms = clip.measurement.rms_dbfs + current;
            let raw_delta = target_dbfs - current_rms;
            if compensate_crest_factor && clip.measurement.crest_factor_db > 12.0 {
                let extra_headroom = (clip.measurement.crest_factor_db - 12.0) * 0.25;
                raw_delta - extra_headroom
            } else {
                raw_delta
            }
        }
        NormalizeMode::IntegratedLufs { target_lufs } => {
            let current_lufs = clip.measurement.integrated_lufs + current;
            target_lufs - current_lufs
        }
    }
}

fn resolve_linked_delta(eligible: &[&ClipGainState], mode: NormalizeMode) -> Option<f64> {
    if eligible.is_empty() {
        return None;
    }
    let mut min_delta = f64::INFINITY;
    for clip in eligible {
        let delta = compute_target_delta_db(clip, mode);
        if delta < min_delta {
            min_delta = delta;
        }
    }
    if min_delta.is_finite() {
        Some(min_delta)
    } else {
        None
    }
}

fn build_skipped_item(
    clip: &ClipGainState,
    status: ClipNormalizeOutcomeStatus,
) -> ClipNormalizeItemResult {
    let gain = clip.cumulative_gain_db;
    ClipNormalizeItemResult {
        clip_id: clip.clip_id,
        track_id: clip.track_id,
        status,
        previous_gain_db: gain,
        requested_delta_db: 0.0,
        applied_delta_db: 0.0,
        final_gain_db: gain,
        predicted_peak_dbfs: clip.measurement.sample_peak_dbfs + gain,
        predicted_true_peak_dbtp: clip.measurement.true_peak_dbtp + gain,
        predicted_rms_dbfs: clip.measurement.rms_dbfs + gain,
        predicted_lufs: clip.measurement.integrated_lufs + gain,
        true_peak_reduction_db: 0.0,
        gain_limit_clamped: false,
        exceeds_true_peak_ceiling: false,
    }
}

#[derive(Debug, Clone)]
pub struct ClipNormalizeStore {
    clips: BTreeMap<ClipId, ClipGainState>,
    revision: u64,
    next_tx_id: u64,
    undo_stack: Vec<NormalizeTransaction>,
    redo_stack: Vec<NormalizeTransaction>,
    max_undo_depth: usize,
}

impl Default for ClipNormalizeStore {
    fn default() -> Self {
        Self::new()
    }
}

impl ClipNormalizeStore {
    pub fn new() -> Self {
        Self {
            clips: BTreeMap::new(),
            revision: 0,
            next_tx_id: 1,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_undo_depth: DEFAULT_MAX_UNDO_DEPTH,
        }
    }

    pub fn with_max_undo_depth(max_undo_depth: usize) -> Self {
        Self {
            clips: BTreeMap::new(),
            revision: 0,
            next_tx_id: 1,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_undo_depth: max_undo_depth.max(1),
        }
    }

    pub fn insert_clip(&mut self, clip: ClipGainState) -> Result<(), NormalizeError> {
        clip.validate()?;
        self.clips.insert(clip.clip_id, clip);
        Ok(())
    }

    pub fn remove_clip(&mut self, clip_id: ClipId) -> Option<ClipGainState> {
        self.clips.remove(&clip_id)
    }

    pub fn clip(&self, clip_id: ClipId) -> Option<&ClipGainState> {
        self.clips.get(&clip_id)
    }

    pub fn revision(&self) -> NormalizationRevision {
        NormalizationRevision(self.revision)
    }

    pub fn undo_depth(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_depth(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn export_gain_table(&self) -> BTreeMap<ClipId, f64> {
        let mut table = BTreeMap::new();
        for (&clip_id, state) in &self.clips {
            table.insert(clip_id, state.cumulative_gain_db);
        }
        table
    }

    pub fn preview_normalize(
        &self,
        selected: &BTreeSet<ClipId>,
        config: &ClipNormalizeConfig,
    ) -> Result<ClipNormalizePlan, NormalizeError> {
        config.validate()?;
        if selected.is_empty() {
            return Err(NormalizeError::EmptySelection);
        }
        if selected.len() > config.max_batch_clips {
            return Err(NormalizeError::BatchLimitExceeded);
        }

        let mut selected_clips = Vec::with_capacity(selected.len());
        let mut eligible_clips = Vec::new();
        for &clip_id in selected {
            let clip = self
                .clips
                .get(&clip_id)
                .ok_or(NormalizeError::ClipNotFound(clip_id))?;
            selected_clips.push(clip);
            let silent = clip.measurement.is_silent
                || clip.measurement.sample_peak_dbfs <= config.noise_floor_dbfs;
            if !clip.locked && !silent {
                eligible_clips.push(clip);
            }
        }

        let common_group_delta_db = match config.group_link {
            GroupLinkMode::Independent => None,
            GroupLinkMode::LinkedRelative => resolve_linked_delta(&eligible_clips, config.mode),
        };

        let mut items = BTreeMap::new();
        let mut applied_count = 0usize;
        let mut clamped_true_peak_count = 0usize;
        let mut clamped_gain_limit_count = 0usize;
        let mut skipped_silent_count = 0usize;
        let mut skipped_locked_count = 0usize;
        let mut unchanged_count = 0usize;
        let mut max_predicted_true_peak_dbtp = f64::NEG_INFINITY;

        for clip in selected_clips {
            if clip.locked {
                skipped_locked_count += 1;
                let item = build_skipped_item(clip, ClipNormalizeOutcomeStatus::SkippedLocked);
                if item.predicted_true_peak_dbtp > max_predicted_true_peak_dbtp {
                    max_predicted_true_peak_dbtp = item.predicted_true_peak_dbtp;
                }
                items.insert(clip.clip_id, item);
                continue;
            }
            let silent = clip.measurement.is_silent
                || clip.measurement.sample_peak_dbfs <= config.noise_floor_dbfs;
            if silent {
                if config.silence_skip {
                    skipped_silent_count += 1;
                    let item = build_skipped_item(clip, ClipNormalizeOutcomeStatus::SkippedSilent);
                    if item.predicted_true_peak_dbtp > max_predicted_true_peak_dbtp {
                        max_predicted_true_peak_dbtp = item.predicted_true_peak_dbtp;
                    }
                    items.insert(clip.clip_id, item);
                    continue;
                }
                return Err(NormalizeError::SilentClipMeasurement);
            }

            let requested_delta_db = match common_group_delta_db {
                Some(delta) => delta,
                None => compute_target_delta_db(clip, config.mode),
            };
            let previous_gain_db = clip.cumulative_gain_db;
            let mut candidate_gain_db = previous_gain_db + requested_delta_db;
            let mut gain_limit_clamped = false;

            let effective_min = config.min_gain_db;
            let effective_max = config.max_gain_db;
            if candidate_gain_db < effective_min {
                candidate_gain_db = effective_min;
                gain_limit_clamped = true;
            } else if candidate_gain_db > effective_max {
                candidate_gain_db = effective_max;
                gain_limit_clamped = true;
            }

            let allowed_ceiling = config.true_peak.ceiling_dbtp + config.soft_clip_margin_db;
            let projected_true_peak = clip.measurement.true_peak_dbtp + candidate_gain_db;
            let mut true_peak_reduction_db = 0.0_f64;
            let mut exceeds_true_peak_ceiling = false;
            if projected_true_peak > allowed_ceiling + GAIN_EPSILON_DB {
                if config.true_peak.clamp_on_exceed {
                    let excess = projected_true_peak - allowed_ceiling;
                    candidate_gain_db -= excess;
                    true_peak_reduction_db = excess;
                    if candidate_gain_db < effective_min {
                        candidate_gain_db = effective_min;
                        gain_limit_clamped = true;
                    }
                } else {
                    exceeds_true_peak_ceiling = true;
                }
            }

            let applied_delta_db = candidate_gain_db - previous_gain_db;
            let predicted_peak_dbfs = clip.measurement.sample_peak_dbfs + candidate_gain_db;
            let predicted_true_peak_dbtp = clip.measurement.true_peak_dbtp + candidate_gain_db;
            let predicted_rms_dbfs = clip.measurement.rms_dbfs + candidate_gain_db;
            let predicted_lufs = clip.measurement.integrated_lufs + candidate_gain_db;

            let status = if true_peak_reduction_db > GAIN_EPSILON_DB {
                clamped_true_peak_count += 1;
                ClipNormalizeOutcomeStatus::ClampedByTruePeak
            } else if gain_limit_clamped {
                clamped_gain_limit_count += 1;
                ClipNormalizeOutcomeStatus::ClampedByGainLimit
            } else if applied_delta_db.abs() <= GAIN_EPSILON_DB {
                unchanged_count += 1;
                ClipNormalizeOutcomeStatus::Unchanged
            } else {
                applied_count += 1;
                ClipNormalizeOutcomeStatus::Applied
            };

            if predicted_true_peak_dbtp > max_predicted_true_peak_dbtp {
                max_predicted_true_peak_dbtp = predicted_true_peak_dbtp;
            }

            items.insert(
                clip.clip_id,
                ClipNormalizeItemResult {
                    clip_id: clip.clip_id,
                    track_id: clip.track_id,
                    status,
                    previous_gain_db,
                    requested_delta_db,
                    applied_delta_db,
                    final_gain_db: candidate_gain_db,
                    predicted_peak_dbfs,
                    predicted_true_peak_dbtp,
                    predicted_rms_dbfs,
                    predicted_lufs,
                    true_peak_reduction_db,
                    gain_limit_clamped,
                    exceeds_true_peak_ceiling,
                },
            );
        }

        if !max_predicted_true_peak_dbtp.is_finite() {
            max_predicted_true_peak_dbtp = MIN_NOISE_FLOOR_DBFS;
        }

        let summary = NormalizeBatchSummary {
            total_selected: selected.len(),
            applied_count,
            clamped_true_peak_count,
            clamped_gain_limit_count,
            skipped_silent_count,
            skipped_locked_count,
            unchanged_count,
            max_predicted_true_peak_dbtp,
            common_group_delta_db,
        };

        Ok(ClipNormalizePlan {
            revision: NormalizationRevision(self.revision),
            mode: config.mode,
            group_link: config.group_link,
            true_peak: config.true_peak,
            items,
            summary,
        })
    }

    pub fn apply_normalize(
        &mut self,
        label_zh: String,
        selected: &BTreeSet<ClipId>,
        config: &ClipNormalizeConfig,
    ) -> Result<ClipNormalizePlan, NormalizeError> {
        self.apply_normalize_at_revision(self.revision, label_zh, selected, config)
    }

    pub fn apply_normalize_at_revision(
        &mut self,
        expected_revision: u64,
        label_zh: String,
        selected: &BTreeSet<ClipId>,
        config: &ClipNormalizeConfig,
    ) -> Result<ClipNormalizePlan, NormalizeError> {
        if self.revision != expected_revision {
            return Err(NormalizeError::RevisionConflict {
                expected: expected_revision,
                actual: self.revision,
            });
        }
        let mut plan = self.preview_normalize(selected, config)?;
        let mut deltas = Vec::new();
        for (&clip_id, item) in &plan.items {
            if item.applied_delta_db.abs() > GAIN_EPSILON_DB {
                if let Some(clip) = self.clips.get_mut(&clip_id) {
                    deltas.push(ClipGainDeltaRecord {
                        clip_id,
                        before_gain_db: clip.cumulative_gain_db,
                        after_gain_db: item.final_gain_db,
                    });
                    clip.cumulative_gain_db = item.final_gain_db;
                }
            }
        }
        if !deltas.is_empty() {
            let base_revision = self.revision;
            let next_revision = base_revision.saturating_add(1);
            let tx = NormalizeTransaction {
                tx_id: self.next_tx_id,
                label_zh,
                base_revision,
                next_revision,
                deltas,
            };
            self.next_tx_id = self.next_tx_id.saturating_add(1);
            self.revision = next_revision;
            plan.revision = NormalizationRevision(next_revision);
            self.push_undo(tx);
            self.redo_stack.clear();
        }
        Ok(plan)
    }

    pub fn reset_clips_gain(
        &mut self,
        label_zh: String,
        selected: &BTreeSet<ClipId>,
    ) -> Result<NormalizeTransaction, NormalizeError> {
        if selected.is_empty() {
            return Err(NormalizeError::EmptySelection);
        }
        for &clip_id in selected {
            if !self.clips.contains_key(&clip_id) {
                return Err(NormalizeError::ClipNotFound(clip_id));
            }
        }
        let mut deltas = Vec::new();
        for &clip_id in selected {
            if let Some(clip) = self.clips.get_mut(&clip_id) {
                if !clip.locked
                    && (clip.cumulative_gain_db - clip.original_gain_db).abs() > GAIN_EPSILON_DB
                {
                    deltas.push(ClipGainDeltaRecord {
                        clip_id,
                        before_gain_db: clip.cumulative_gain_db,
                        after_gain_db: clip.original_gain_db,
                    });
                    clip.cumulative_gain_db = clip.original_gain_db;
                }
            }
        }
        let base_revision = self.revision;
        let next_revision = if deltas.is_empty() {
            base_revision
        } else {
            base_revision.saturating_add(1)
        };
        let tx = NormalizeTransaction {
            tx_id: self.next_tx_id,
            label_zh,
            base_revision,
            next_revision,
            deltas,
        };
        if !tx.deltas.is_empty() {
            self.next_tx_id = self.next_tx_id.saturating_add(1);
            self.revision = next_revision;
            self.push_undo(tx.clone());
            self.redo_stack.clear();
        }
        Ok(tx)
    }

    pub fn undo_last(&mut self) -> Result<NormalizeTransaction, NormalizeError> {
        let tx = self.undo_stack.pop().ok_or(NormalizeError::NothingToUndo)?;
        for delta in tx.deltas.iter().rev() {
            if let Some(clip) = self.clips.get_mut(&delta.clip_id) {
                clip.cumulative_gain_db = delta.before_gain_db;
            }
        }
        self.revision = tx.base_revision;
        self.redo_stack.push(tx.clone());
        Ok(tx)
    }

    pub fn redo_last(&mut self) -> Result<NormalizeTransaction, NormalizeError> {
        let tx = self.redo_stack.pop().ok_or(NormalizeError::NothingToRedo)?;
        for delta in &tx.deltas {
            if let Some(clip) = self.clips.get_mut(&delta.clip_id) {
                clip.cumulative_gain_db = delta.after_gain_db;
            }
        }
        self.revision = tx.next_revision;
        self.undo_stack.push(tx.clone());
        Ok(tx)
    }

    fn push_undo(&mut self, tx: NormalizeTransaction) {
        if self.undo_stack.len() >= self.max_undo_depth {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(tx);
    }
}

#[cfg(test)]
mod tests;
