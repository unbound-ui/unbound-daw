use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const SECONDS_PER_MINUTE: f64 = 60.0;
const MS_PER_SECOND: f64 = 1000.0;
const MAX_HISTORY_DEPTH: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TempoFitError {
    InvalidSampleRate { value: u32 },
    InvalidBpmRange { min_bpm: String, max_bpm: String },
    InvalidTolerance { ratio: String },
    InvalidConfidenceThreshold { threshold: String },
    InvalidSubdivision { subdivision: u8 },
    InvalidBeatsPerBar { beats_per_bar: u8 },
    InvalidOctaveBiasWeight { weight: String },
    InvalidTapOutlierRatio { ratio: String },
    InsufficientTransients { found: usize, required: usize },
    InvalidTransientStrength { transient_id: u64 },
    UnsortedOrDuplicateTransient { transient_id: u64, frame: u64 },
    DuplicateTransientId { transient_id: u64 },
    TransientNotFound { transient_id: u64 },
    InvalidCandidateBpm { bpm: String },
    InvalidGridAnchor { anchor: String },
    InvalidDownbeatSelection { frame: u64 },
    InsufficientTaps { found: usize, required: usize },
    InvalidTapInterval { prev_frame: u64, curr_frame: u64 },
    RevisionConflict { expected: u64, actual: u64 },
    NoUndoSnapshot,
    NoRedoSnapshot,
}

impl fmt::Display for TempoFitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { value } => {
                write!(f, "采样率无效：{value} Hz，须位于 8000 至 384000 Hz 之间")
            }
            Self::InvalidBpmRange { min_bpm, max_bpm } => {
                write!(
                    f,
                    "BPM 范围无效：最小值 {min_bpm}、最大值 {max_bpm}，须满足 20 <= 最小值 < 最大值 <= 400"
                )
            }
            Self::InvalidTolerance { ratio } => {
                write!(f, "网格匹配容差比例无效：{ratio}，须位于 (0.0, 0.5) 开区间")
            }
            Self::InvalidConfidenceThreshold { threshold } => {
                write!(f, "置信度阈值无效：{threshold}，须位于 [0.0, 1.0] 闭区间")
            }
            Self::InvalidSubdivision { subdivision } => {
                write!(f, "拍内细分无效：{subdivision}，须位于 1 至 16 之间")
            }
            Self::InvalidBeatsPerBar { beats_per_bar } => {
                write!(f, "每小节拍数无效：{beats_per_bar}，须位于 1 至 32 之间")
            }
            Self::InvalidOctaveBiasWeight { weight } => {
                write!(f, "倍频偏置权重无效：{weight}，须为非负有限数值")
            }
            Self::InvalidTapOutlierRatio { ratio } => {
                write!(f, "敲击离群剔除比例无效：{ratio}，须位于 (0.0, 1.0) 开区间")
            }
            Self::InsufficientTransients { found, required } => {
                write!(
                    f,
                    "瞬态标记数量不足：当前 {found} 个，至少需要 {required} 个"
                )
            }
            Self::InvalidTransientStrength { transient_id } => {
                write!(
                    f,
                    "瞬态强度无效：标记编号 {transient_id}，须位于 [0.0, 1.0] 闭区间"
                )
            }
            Self::UnsortedOrDuplicateTransient {
                transient_id,
                frame,
            } => {
                write!(
                    f,
                    "瞬态采样位置未严格递增或重复：标记编号 {transient_id}，位置 {frame} 帧"
                )
            }
            Self::DuplicateTransientId { transient_id } => {
                write!(f, "瞬态标记编号重复：{transient_id}")
            }
            Self::TransientNotFound { transient_id } => {
                write!(f, "未找到指定瞬态标记：{transient_id}")
            }
            Self::InvalidCandidateBpm { bpm } => {
                write!(f, "候选 BPM 无效：{bpm}，须为正数且有限")
            }
            Self::InvalidGridAnchor { anchor } => {
                write!(f, "网格首拍锚点无效：{anchor}，须为有限数值")
            }
            Self::InvalidDownbeatSelection { frame } => {
                write!(f, "首拍校准参考帧无效：{frame}")
            }
            Self::InsufficientTaps { found, required } => {
                write!(
                    f,
                    "手动敲击点数量不足：当前 {found} 次，至少需要 {required} 次"
                )
            }
            Self::InvalidTapInterval {
                prev_frame,
                curr_frame,
            } => {
                write!(
                    f,
                    "手动敲击间隔无效：前一帧 {prev_frame}、当前帧 {curr_frame}，须严格递增"
                )
            }
            Self::RevisionConflict { expected, actual } => {
                write!(f, "会话修订号冲突：预期 {expected}，当前 {actual}")
            }
            Self::NoUndoSnapshot => write!(f, "当前没有可撤销的节拍拟合快照"),
            Self::NoRedoSnapshot => write!(f, "当前没有可重做的节拍拟合快照"),
        }
    }
}

impl Error for TempoFitError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OctaveCandidateKind {
    Half,
    Fundamental,
    Double,
}

impl OctaveCandidateKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Half => "半速候选",
            Self::Fundamental => "基速候选",
            Self::Double => "倍速候选",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransientMarker {
    pub id: u64,
    pub sample_frame: u64,
    pub strength: f64,
    pub is_manual_tap: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TempoFitConfig {
    pub sample_rate_hz: u32,
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub match_tolerance_ratio: f64,
    pub min_confidence: f64,
    pub subdivision_per_beat: u8,
    pub beats_per_bar: u8,
    pub octave_bias_weight: f64,
    pub tap_outlier_ratio: f64,
}

pub fn build_default_config() -> TempoFitConfig {
    TempoFitConfig {
        sample_rate_hz: 48_000,
        min_bpm: 60.0,
        max_bpm: 180.0,
        match_tolerance_ratio: 0.12,
        min_confidence: 0.55,
        subdivision_per_beat: 1,
        beats_per_bar: 4,
        octave_bias_weight: 0.08,
        tap_outlier_ratio: 0.35,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TempoCandidate {
    pub bpm: f64,
    pub raw_period_frames: f64,
    pub anchor_offset_frames: i64,
    pub matched_count: usize,
    pub total_count: usize,
    pub mean_abs_error_ms: f64,
    pub rms_error_ms: f64,
    pub confidence: f64,
    pub octave_kind: OctaveCandidateKind,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransientResidual {
    pub transient_id: u64,
    pub nearest_grid_frame: f64,
    pub residual_frames: f64,
    pub residual_ms: f64,
    pub matched: bool,
    pub nearest_subdivision_index: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DownbeatAnchorCalibration {
    pub original_anchor_frame: f64,
    pub calibrated_anchor_frame: f64,
    pub offset_shift_frames: i64,
    pub offset_shift_ms: f64,
    pub bar_start_beat_index: u32,
    pub pickup_frames: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TempoFitResult {
    pub sample_rate_hz: u32,
    pub best_bpm: f64,
    pub beat_period_frames: f64,
    pub anchor_frame: f64,
    pub confidence: f64,
    pub candidates: Vec<TempoCandidate>,
    pub residuals: Vec<TransientResidual>,
    pub histogram_bins: BTreeMap<u32, usize>,
    pub octave_notes: BTreeSet<String>,
    pub calibration: DownbeatAnchorCalibration,
    pub audit_fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TapTempoEstimate {
    pub bpm: f64,
    pub mean_interval_frames: f64,
    pub median_interval_frames: f64,
    pub accepted_intervals: usize,
    pub rejected_outliers: usize,
    pub anchor_frame: u64,
    pub stability: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TapTempoEstimator {
    sample_rate_hz: u32,
    outlier_ratio: f64,
    tap_frames: Vec<u64>,
}

impl TapTempoEstimator {
    pub fn new(sample_rate_hz: u32, outlier_ratio: f64) -> Result<Self, TempoFitError> {
        if !(8_000..=384_000).contains(&sample_rate_hz) {
            return Err(TempoFitError::InvalidSampleRate {
                value: sample_rate_hz,
            });
        }
        if !outlier_ratio.is_finite() || outlier_ratio <= 0.0 || outlier_ratio >= 1.0 {
            return Err(TempoFitError::InvalidTapOutlierRatio {
                ratio: format!("{outlier_ratio:.4}"),
            });
        }
        Ok(Self {
            sample_rate_hz,
            outlier_ratio,
            tap_frames: Vec::new(),
        })
    }

    pub fn push_tap(&mut self, frame: u64) -> Result<(), TempoFitError> {
        if let Some(&prev) = self.tap_frames.last()
            && frame <= prev
        {
            return Err(TempoFitError::InvalidTapInterval {
                prev_frame: prev,
                curr_frame: frame,
            });
        }
        self.tap_frames.push(frame);
        Ok(())
    }

    pub fn tap_count(&self) -> usize {
        self.tap_frames.len()
    }

    pub fn clear(&mut self) {
        self.tap_frames.clear();
    }

    pub fn estimate(&self) -> Result<TapTempoEstimate, TempoFitError> {
        if self.tap_frames.len() < 2 {
            return Err(TempoFitError::InsufficientTaps {
                found: self.tap_frames.len(),
                required: 2,
            });
        }
        let mut intervals: Vec<f64> = Vec::with_capacity(self.tap_frames.len() - 1);
        for pair in self.tap_frames.windows(2) {
            intervals.push((pair[1] - pair[0]) as f64);
        }
        let mut sorted = intervals.clone();
        sorted.sort_by(|a, b| a.total_cmp(b));
        let mid = sorted.len() / 2;
        let median = if sorted.len().is_multiple_of(2) {
            (sorted[mid - 1] + sorted[mid]) * 0.5
        } else {
            sorted[mid]
        };

        let mut accepted: Vec<f64> = Vec::new();
        let mut rejected_outliers = 0usize;
        for interval in intervals {
            let rel_err = (interval - median).abs() / median;
            if rel_err <= self.outlier_ratio {
                accepted.push(interval);
            } else {
                rejected_outliers += 1;
            }
        }
        if accepted.is_empty() {
            accepted.push(median);
        }
        let sum: f64 = accepted.iter().sum();
        let mean_interval_frames = sum / accepted.len() as f64;
        let bpm = (SECONDS_PER_MINUTE * f64::from(self.sample_rate_hz)) / mean_interval_frames;
        let variance: f64 = accepted
            .iter()
            .map(|v| {
                let d = v - mean_interval_frames;
                d * d
            })
            .sum::<f64>()
            / accepted.len() as f64;
        let rel_std = variance.sqrt() / mean_interval_frames;
        let stability = (1.0 - rel_std).clamp(0.0, 1.0);
        let anchor_frame = self.tap_frames[0];
        Ok(TapTempoEstimate {
            bpm,
            mean_interval_frames,
            median_interval_frames: median,
            accepted_intervals: accepted.len(),
            rejected_outliers,
            anchor_frame,
            stability,
        })
    }
}

pub fn validate_config(config: &TempoFitConfig) -> Result<(), TempoFitError> {
    if !(8_000..=384_000).contains(&config.sample_rate_hz) {
        return Err(TempoFitError::InvalidSampleRate {
            value: config.sample_rate_hz,
        });
    }
    if !config.min_bpm.is_finite()
        || !config.max_bpm.is_finite()
        || config.min_bpm < 20.0
        || config.max_bpm > 400.0
        || config.min_bpm >= config.max_bpm
    {
        return Err(TempoFitError::InvalidBpmRange {
            min_bpm: format!("{:.2}", config.min_bpm),
            max_bpm: format!("{:.2}", config.max_bpm),
        });
    }
    if !config.match_tolerance_ratio.is_finite()
        || config.match_tolerance_ratio <= 0.0
        || config.match_tolerance_ratio >= 0.5
    {
        return Err(TempoFitError::InvalidTolerance {
            ratio: format!("{:.4}", config.match_tolerance_ratio),
        });
    }
    if !config.min_confidence.is_finite()
        || config.min_confidence < 0.0
        || config.min_confidence > 1.0
    {
        return Err(TempoFitError::InvalidConfidenceThreshold {
            threshold: format!("{:.4}", config.min_confidence),
        });
    }
    if !(1..=16).contains(&config.subdivision_per_beat) {
        return Err(TempoFitError::InvalidSubdivision {
            subdivision: config.subdivision_per_beat,
        });
    }
    if !(1..=32).contains(&config.beats_per_bar) {
        return Err(TempoFitError::InvalidBeatsPerBar {
            beats_per_bar: config.beats_per_bar,
        });
    }
    if !config.octave_bias_weight.is_finite() || config.octave_bias_weight < 0.0 {
        return Err(TempoFitError::InvalidOctaveBiasWeight {
            weight: format!("{:.4}", config.octave_bias_weight),
        });
    }
    if !config.tap_outlier_ratio.is_finite()
        || config.tap_outlier_ratio <= 0.0
        || config.tap_outlier_ratio >= 1.0
    {
        return Err(TempoFitError::InvalidTapOutlierRatio {
            ratio: format!("{:.4}", config.tap_outlier_ratio),
        });
    }
    Ok(())
}

pub fn validate_transients(transients: &[TransientMarker]) -> Result<(), TempoFitError> {
    if transients.len() < 2 {
        return Err(TempoFitError::InsufficientTransients {
            found: transients.len(),
            required: 2,
        });
    }
    let mut seen_ids = BTreeSet::new();
    let mut prev_frame: Option<u64> = None;
    for marker in transients {
        if !seen_ids.insert(marker.id) {
            return Err(TempoFitError::DuplicateTransientId {
                transient_id: marker.id,
            });
        }
        if !marker.strength.is_finite() || marker.strength < 0.0 || marker.strength > 1.0 {
            return Err(TempoFitError::InvalidTransientStrength {
                transient_id: marker.id,
            });
        }
        if let Some(prev) = prev_frame
            && marker.sample_frame <= prev
        {
            return Err(TempoFitError::UnsortedOrDuplicateTransient {
                transient_id: marker.id,
                frame: marker.sample_frame,
            });
        }
        prev_frame = Some(marker.sample_frame);
    }
    Ok(())
}

pub fn bpm_to_period_frames(bpm: f64, sample_rate_hz: u32) -> Result<f64, TempoFitError> {
    if !bpm.is_finite() || bpm <= 0.0 {
        return Err(TempoFitError::InvalidCandidateBpm {
            bpm: format!("{bpm:.4}"),
        });
    }
    if !(8_000..=384_000).contains(&sample_rate_hz) {
        return Err(TempoFitError::InvalidSampleRate {
            value: sample_rate_hz,
        });
    }
    Ok((SECONDS_PER_MINUTE * f64::from(sample_rate_hz)) / bpm)
}

pub fn fold_bpm_into_range(bpm: f64, min_bpm: f64, max_bpm: f64) -> Result<f64, TempoFitError> {
    if !bpm.is_finite() || bpm <= 0.0 {
        return Err(TempoFitError::InvalidCandidateBpm {
            bpm: format!("{bpm:.4}"),
        });
    }
    if !min_bpm.is_finite() || !max_bpm.is_finite() || min_bpm <= 0.0 || min_bpm >= max_bpm {
        return Err(TempoFitError::InvalidBpmRange {
            min_bpm: format!("{min_bpm:.2}"),
            max_bpm: format!("{max_bpm:.2}"),
        });
    }
    let mut folded = bpm;
    while folded < min_bpm {
        folded *= 2.0;
    }
    while folded > max_bpm {
        folded *= 0.5;
    }
    Ok(folded)
}

pub fn estimate_ioi_histogram(
    transients: &[TransientMarker],
    sample_rate_hz: u32,
    min_bpm: f64,
    max_bpm: f64,
) -> Result<BTreeMap<u32, usize>, TempoFitError> {
    validate_transients(transients)?;
    if !(8_000..=384_000).contains(&sample_rate_hz) {
        return Err(TempoFitError::InvalidSampleRate {
            value: sample_rate_hz,
        });
    }
    let mut histogram: BTreeMap<u32, usize> = BTreeMap::new();
    let max_lag = transients.len().min(6);
    for i in 0..transients.len() {
        for lag in 1..=max_lag {
            let j = i + lag;
            if j >= transients.len() {
                break;
            }
            let diff_frames = (transients[j].sample_frame - transients[i].sample_frame) as f64;
            if diff_frames <= 0.0 {
                continue;
            }
            let raw_bpm = (SECONDS_PER_MINUTE * f64::from(sample_rate_hz)) / diff_frames;
            if raw_bpm < min_bpm * 0.25 || raw_bpm > max_bpm * 4.0 {
                continue;
            }
            let folded = fold_bpm_into_range(raw_bpm, min_bpm, max_bpm)?;
            let bin = folded.round() as u32;
            let weight = if lag == 1 { 2 } else { 1 };
            *histogram.entry(bin).or_insert(0) += weight;
        }
    }
    Ok(histogram)
}

fn compute_residuals_for_anchor(
    transients: &[TransientMarker],
    anchor_frame: f64,
    step_frames: f64,
    sample_rate_hz: u32,
    tolerance_frames: f64,
) -> (Vec<TransientResidual>, usize, f64, f64, f64) {
    let mut residuals = Vec::with_capacity(transients.len());
    let mut matched_count = 0usize;
    let mut sum_abs_ms = 0.0;
    let mut sum_sq_ms = 0.0;
    let mut weighted_match = 0.0;
    let mut total_weight = 0.0;
    let sr = f64::from(sample_rate_hz);

    for marker in transients {
        let frame_f = marker.sample_frame as f64;
        let step_index = ((frame_f - anchor_frame) / step_frames).round();
        let nearest = anchor_frame + step_index * step_frames;
        let residual_frames = frame_f - nearest;
        let residual_ms = (residual_frames / sr) * MS_PER_SECOND;
        let matched = residual_frames.abs() <= tolerance_frames;
        let weight = marker.strength.max(0.1) * if marker.is_manual_tap { 1.25 } else { 1.0 };
        total_weight += weight;
        if matched {
            matched_count += 1;
            weighted_match += weight;
        }
        sum_abs_ms += residual_ms.abs();
        sum_sq_ms += residual_ms * residual_ms;
        residuals.push(TransientResidual {
            transient_id: marker.id,
            nearest_grid_frame: nearest,
            residual_frames,
            residual_ms,
            matched,
            nearest_subdivision_index: step_index as i64,
        });
    }

    let n = transients.len() as f64;
    let mean_abs_error_ms = sum_abs_ms / n;
    let rms_error_ms = (sum_sq_ms / n).sqrt();
    let weighted_ratio = if total_weight > 0.0 {
        weighted_match / total_weight
    } else {
        0.0
    };
    (
        residuals,
        matched_count,
        mean_abs_error_ms,
        rms_error_ms,
        weighted_ratio,
    )
}

pub fn score_tempo_candidate(
    bpm: f64,
    transients: &[TransientMarker],
    config: &TempoFitConfig,
    octave_kind: OctaveCandidateKind,
) -> Result<TempoCandidate, TempoFitError> {
    validate_config(config)?;
    validate_transients(transients)?;
    let beat_period = bpm_to_period_frames(bpm, config.sample_rate_hz)?;
    let step_frames = beat_period / f64::from(config.subdivision_per_beat);
    let tolerance_frames = step_frames * config.match_tolerance_ratio;

    let mut best_anchor = transients[0].sample_frame as f64;
    let mut best_score = f64::NEG_INFINITY;
    let mut best_matched = 0usize;
    let mut best_mean_ms = 0.0;
    let mut best_rms_ms = 0.0;

    for marker in transients {
        let phase = (marker.sample_frame as f64).rem_euclid(beat_period);
        let (_, matched, mean_ms, rms_ms, weighted_ratio) = compute_residuals_for_anchor(
            transients,
            phase,
            step_frames,
            config.sample_rate_hz,
            tolerance_frames,
        );
        let norm_rms = (rms_ms
            / ((tolerance_frames / f64::from(config.sample_rate_hz)) * MS_PER_SECOND))
            .clamp(0.0, 2.0);
        let octave_penalty = match octave_kind {
            OctaveCandidateKind::Fundamental => 0.0,
            OctaveCandidateKind::Half | OctaveCandidateKind::Double => {
                config.octave_bias_weight * 0.5
            }
        };
        let confidence =
            (weighted_ratio * (1.0 - 0.35 * norm_rms) - octave_penalty).clamp(0.0, 1.0);
        if confidence > best_score || (confidence == best_score && rms_ms < best_rms_ms) {
            best_score = confidence;
            best_anchor = phase;
            best_matched = matched;
            best_mean_ms = mean_ms;
            best_rms_ms = rms_ms;
        }
    }

    Ok(TempoCandidate {
        bpm,
        raw_period_frames: beat_period,
        anchor_offset_frames: best_anchor.round() as i64,
        matched_count: best_matched,
        total_count: transients.len(),
        mean_abs_error_ms: best_mean_ms,
        rms_error_ms: best_rms_ms,
        confidence: best_score,
        octave_kind,
    })
}

pub fn calibrate_downbeat_anchor(
    original_anchor_frame: f64,
    beat_period_frames: f64,
    sample_rate_hz: u32,
    selected_downbeat_frame: u64,
    beats_per_bar: u8,
) -> Result<DownbeatAnchorCalibration, TempoFitError> {
    if !original_anchor_frame.is_finite() {
        return Err(TempoFitError::InvalidGridAnchor {
            anchor: format!("{original_anchor_frame:.2}"),
        });
    }
    if !beat_period_frames.is_finite() || beat_period_frames <= 0.0 {
        return Err(TempoFitError::InvalidCandidateBpm {
            bpm: format!("{beat_period_frames:.2}"),
        });
    }
    if !(8_000..=384_000).contains(&sample_rate_hz) {
        return Err(TempoFitError::InvalidSampleRate {
            value: sample_rate_hz,
        });
    }
    if !(1..=32).contains(&beats_per_bar) {
        return Err(TempoFitError::InvalidBeatsPerBar { beats_per_bar });
    }
    let selected_f = selected_downbeat_frame as f64;
    let delta = selected_f - original_anchor_frame;
    let raw_shift = delta.rem_euclid(beat_period_frames);
    let centered_shift = if raw_shift > beat_period_frames * 0.5 {
        raw_shift - beat_period_frames
    } else {
        raw_shift
    };
    let calibrated = (original_anchor_frame + centered_shift).rem_euclid(beat_period_frames);
    let shift_frames = (calibrated - original_anchor_frame).round() as i64;
    let shift_ms = (shift_frames as f64 / f64::from(sample_rate_hz)) * MS_PER_SECOND;
    let beats_before = ((selected_f - calibrated) / beat_period_frames)
        .round()
        .max(0.0) as u32;
    let bar_start_beat_index = beats_before % u32::from(beats_per_bar);
    let pickup_frames = if selected_f >= calibrated {
        ((selected_f - calibrated) % (beat_period_frames * f64::from(beats_per_bar))).round() as u64
    } else {
        0
    };
    Ok(DownbeatAnchorCalibration {
        original_anchor_frame,
        calibrated_anchor_frame: calibrated,
        offset_shift_frames: shift_frames,
        offset_shift_ms: shift_ms,
        bar_start_beat_index,
        pickup_frames,
    })
}

fn compute_audit_fingerprint(
    sample_rate_hz: u32,
    best_bpm: f64,
    anchor_frame: f64,
    transients: &[TransientMarker],
) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for byte in sample_rate_hz.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    for byte in best_bpm.to_bits().to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    for byte in anchor_frame.to_bits().to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    for marker in transients {
        for byte in marker.id.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        for byte in marker.sample_frame.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
    }
    hash
}

pub fn fit_tempo_grid(
    transients: &[TransientMarker],
    config: &TempoFitConfig,
) -> Result<TempoFitResult, TempoFitError> {
    validate_config(config)?;
    validate_transients(transients)?;

    let histogram = estimate_ioi_histogram(
        transients,
        config.sample_rate_hz,
        config.min_bpm,
        config.max_bpm,
    )?;

    let mut ranked_bins: Vec<(u32, usize)> = histogram.iter().map(|(&k, &v)| (k, v)).collect();
    ranked_bins.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let mut candidate_specs: Vec<(f64, OctaveCandidateKind)> = Vec::new();
    let mut seen_bpms: BTreeSet<u32> = BTreeSet::new();
    for (bin_bpm, _) in ranked_bins.into_iter().take(6) {
        let base = f64::from(bin_bpm);
        if seen_bpms.insert((base * 100.0).round() as u32) {
            candidate_specs.push((base, OctaveCandidateKind::Fundamental));
        }
        let half = base * 0.5;
        if half >= config.min_bpm && seen_bpms.insert((half * 100.0).round() as u32) {
            candidate_specs.push((half, OctaveCandidateKind::Half));
        }
        let dbl = base * 2.0;
        if dbl <= config.max_bpm && seen_bpms.insert((dbl * 100.0).round() as u32) {
            candidate_specs.push((dbl, OctaveCandidateKind::Double));
        }
    }
    if candidate_specs.is_empty() {
        let fallback_diff = (transients[1].sample_frame - transients[0].sample_frame) as f64;
        let raw_bpm = (SECONDS_PER_MINUTE * f64::from(config.sample_rate_hz)) / fallback_diff;
        let folded = fold_bpm_into_range(raw_bpm, config.min_bpm, config.max_bpm)?;
        candidate_specs.push((folded, OctaveCandidateKind::Fundamental));
    }

    let mut candidates = Vec::with_capacity(candidate_specs.len());
    let mut octave_notes = BTreeSet::new();
    for (bpm, kind) in candidate_specs {
        let candidate = score_tempo_candidate(bpm, transients, config, kind)?;
        octave_notes.insert(format!("{}:{:.2}", kind.label_zh(), candidate.bpm));
        candidates.push(candidate);
    }

    candidates.sort_by(|a, b| {
        b.confidence
            .total_cmp(&a.confidence)
            .then_with(|| a.rms_error_ms.total_cmp(&b.rms_error_ms))
            .then_with(|| a.bpm.total_cmp(&b.bpm))
    });

    let best = &candidates[0];
    let step_frames = best.raw_period_frames / f64::from(config.subdivision_per_beat);
    let tolerance_frames = step_frames * config.match_tolerance_ratio;
    let (residuals, _, _, _, _) = compute_residuals_for_anchor(
        transients,
        best.anchor_offset_frames as f64,
        step_frames,
        config.sample_rate_hz,
        tolerance_frames,
    );
    let calibration = calibrate_downbeat_anchor(
        best.anchor_offset_frames as f64,
        best.raw_period_frames,
        config.sample_rate_hz,
        transients[0].sample_frame,
        config.beats_per_bar,
    )?;
    let audit_fingerprint = compute_audit_fingerprint(
        config.sample_rate_hz,
        best.bpm,
        calibration.calibrated_anchor_frame,
        transients,
    );

    Ok(TempoFitResult {
        sample_rate_hz: config.sample_rate_hz,
        best_bpm: best.bpm,
        beat_period_frames: best.raw_period_frames,
        anchor_frame: calibration.calibrated_anchor_frame,
        confidence: best.confidence,
        candidates,
        residuals,
        histogram_bins: histogram,
        octave_notes,
        calibration,
        audit_fingerprint,
    })
}

#[derive(Debug, Clone, PartialEq)]
struct SessionSnapshot {
    config: TempoFitConfig,
    transients: BTreeMap<u64, TransientMarker>,
    last_result: Option<TempoFitResult>,
}

#[derive(Debug, Clone)]
pub struct TempoFitSession {
    config: TempoFitConfig,
    revision: u64,
    transients: BTreeMap<u64, TransientMarker>,
    last_result: Option<TempoFitResult>,
    undo_stack: Vec<SessionSnapshot>,
    redo_stack: Vec<SessionSnapshot>,
}

impl TempoFitSession {
    pub fn new(config: TempoFitConfig) -> Result<Self, TempoFitError> {
        validate_config(&config)?;
        Ok(Self {
            config,
            revision: 0,
            transients: BTreeMap::new(),
            last_result: None,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        })
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn config(&self) -> &TempoFitConfig {
        &self.config
    }

    pub fn last_result(&self) -> Option<&TempoFitResult> {
        self.last_result.as_ref()
    }

    pub fn transient_count(&self) -> usize {
        self.transients.len()
    }

    fn snapshot(&self) -> SessionSnapshot {
        SessionSnapshot {
            config: self.config.clone(),
            transients: self.transients.clone(),
            last_result: self.last_result.clone(),
        }
    }

    fn push_undo(&mut self) {
        if self.undo_stack.len() >= MAX_HISTORY_DEPTH {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(self.snapshot());
        self.redo_stack.clear();
    }

    fn check_revision(&self, expected: u64) -> Result<(), TempoFitError> {
        if self.revision != expected {
            return Err(TempoFitError::RevisionConflict {
                expected,
                actual: self.revision,
            });
        }
        Ok(())
    }

    pub fn insert_transient(
        &mut self,
        expected_revision: u64,
        marker: TransientMarker,
    ) -> Result<u64, TempoFitError> {
        self.check_revision(expected_revision)?;
        if self.transients.contains_key(&marker.id) {
            return Err(TempoFitError::DuplicateTransientId {
                transient_id: marker.id,
            });
        }
        if !marker.strength.is_finite() || marker.strength < 0.0 || marker.strength > 1.0 {
            return Err(TempoFitError::InvalidTransientStrength {
                transient_id: marker.id,
            });
        }
        self.push_undo();
        self.transients.insert(marker.id, marker);
        self.revision += 1;
        Ok(self.revision)
    }

    pub fn remove_transient(
        &mut self,
        expected_revision: u64,
        transient_id: u64,
    ) -> Result<u64, TempoFitError> {
        self.check_revision(expected_revision)?;
        if !self.transients.contains_key(&transient_id) {
            return Err(TempoFitError::TransientNotFound { transient_id });
        }
        self.push_undo();
        self.transients.remove(&transient_id);
        self.revision += 1;
        Ok(self.revision)
    }

    pub fn sorted_transients(&self) -> Vec<TransientMarker> {
        let mut items: Vec<TransientMarker> = self.transients.values().cloned().collect();
        items.sort_by(|a, b| {
            a.sample_frame
                .cmp(&b.sample_frame)
                .then_with(|| a.id.cmp(&b.id))
        });
        items
    }

    pub fn run_fit(&mut self, expected_revision: u64) -> Result<TempoFitResult, TempoFitError> {
        self.check_revision(expected_revision)?;
        let ordered = self.sorted_transients();
        let result = fit_tempo_grid(&ordered, &self.config)?;
        self.push_undo();
        self.last_result = Some(result.clone());
        self.revision += 1;
        Ok(result)
    }

    pub fn recalibrate_downbeat(
        &mut self,
        expected_revision: u64,
        selected_frame: u64,
    ) -> Result<DownbeatAnchorCalibration, TempoFitError> {
        self.check_revision(expected_revision)?;
        let current = self
            .last_result
            .as_ref()
            .ok_or(TempoFitError::InsufficientTransients {
                found: self.transients.len(),
                required: 2,
            })?;
        let calibration = calibrate_downbeat_anchor(
            current.anchor_frame,
            current.beat_period_frames,
            self.config.sample_rate_hz,
            selected_frame,
            self.config.beats_per_bar,
        )?;
        let ordered = self.sorted_transients();
        self.push_undo();
        if let Some(res) = &mut self.last_result {
            res.anchor_frame = calibration.calibrated_anchor_frame;
            res.calibration = calibration.clone();
            res.audit_fingerprint = compute_audit_fingerprint(
                self.config.sample_rate_hz,
                res.best_bpm,
                res.anchor_frame,
                &ordered,
            );
        }
        self.revision += 1;
        Ok(calibration)
    }

    pub fn undo_last(&mut self) -> Result<u64, TempoFitError> {
        let prev = self.undo_stack.pop().ok_or(TempoFitError::NoUndoSnapshot)?;
        self.redo_stack.push(self.snapshot());
        self.config = prev.config;
        self.transients = prev.transients;
        self.last_result = prev.last_result;
        self.revision += 1;
        Ok(self.revision)
    }

    pub fn redo_last(&mut self) -> Result<u64, TempoFitError> {
        let next = self.redo_stack.pop().ok_or(TempoFitError::NoRedoSnapshot)?;
        self.undo_stack.push(self.snapshot());
        self.config = next.config;
        self.transients = next.transients;
        self.last_result = next.last_result;
        self.revision += 1;
        Ok(self.revision)
    }
}

#[cfg(test)]
mod tests;
