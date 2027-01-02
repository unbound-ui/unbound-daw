use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_SAMPLE_RATE_HZ: f64 = 44_100.0;
const DEFAULT_HOP_SIZE_SAMPLES: usize = 512;
const DEFAULT_WINDOW_SIZE_SAMPLES: usize = 1_024;
const DEFAULT_MIN_BPM: f64 = 50.0;
const DEFAULT_MAX_BPM: f64 = 220.0;
const DEFAULT_PRIOR_BPM: f64 = 120.0;
const DEFAULT_PRIOR_SIGMA_OCTAVES: f64 = 0.85;
const DEFAULT_MIN_CONFIDENCE: f64 = 0.15;
const DEFAULT_MAX_CANDIDATES: usize = 8;
const DEFAULT_LOCAL_PEAK_RADIUS: usize = 2;
const DEFAULT_OCTAVE_RATIO_TOLERANCE: f64 = 0.08;
const DEFAULT_OCTAVE_MERGE_WEIGHT: f64 = 0.25;
const DEFAULT_SUBHARMONIC_PENALTY: f64 = 0.12;
const DEFAULT_DOUBLE_TIME_THRESHOLD_BPM: f64 = 175.0;
const DEFAULT_HALF_TIME_THRESHOLD_BPM: f64 = 72.0;
const DEFAULT_BEATS_PER_BAR: u32 = 4;
const DEFAULT_BEAT_UNIT: u32 = 4;
const DEFAULT_SUBDIVISIONS_PER_BEAT: u32 = 4;
const DEFAULT_ALIGNMENT_WINDOW_MS: f64 = 35.0;
const DEFAULT_PHASE_SEARCH_STEPS: usize = 64;
const DEFAULT_DOWNBEAT_WEIGHT: f64 = 1.25;
const SECONDS_PER_MINUTE: f64 = 60.0;
const MS_PER_SECOND: f64 = 1_000.0;
const MIN_ENV_FRAMES: usize = 4;
const EPSILON: f64 = 1e-12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TempoDetectionError {
    InvalidSampleRate,
    InvalidHopSize,
    InvalidWindowSize,
    InvalidBpmRange,
    InvalidTempoPrior,
    InvalidPriorSigma,
    InvalidConfidenceThreshold,
    InvalidMaxCandidates,
    InvalidOctaveTolerance,
    InvalidSignalLength,
    NonFiniteSample,
    EmptyOnsetEnvelope,
    InvalidBeatGridConfig,
    InvalidAlignmentWindow,
    InsufficientConfidence,
    CandidateNotFound,
    EmptyBeatGrid,
    InvalidBpmValue,
}

impl fmt::Display for TempoDetectionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidSampleRate => "采样率必须为有限正数",
            Self::InvalidHopSize => "帧移样本数必须大于零",
            Self::InvalidWindowSize => "分析窗口样本数必须大于零且不小于帧移",
            Self::InvalidBpmRange => "BPM 搜索范围无效：最小值必须为有限正数且小于最大值",
            Self::InvalidTempoPrior => "先验 BPM 必须为有限正数",
            Self::InvalidPriorSigma => "先验对数八度标准差必须为有限正数",
            Self::InvalidConfidenceThreshold => "最小置信度阈值必须位于 0.0 到 1.0 之间",
            Self::InvalidMaxCandidates => "候选速度上限必须大于零",
            Self::InvalidOctaveTolerance => "八度比例容差必须为有限正数且小于 0.5",
            Self::InvalidSignalLength => "音频采样序列长度不足以提取起音包络",
            Self::NonFiniteSample => "音频采样序列包含非有限数值（NaN 或无穷大）",
            Self::EmptyOnsetEnvelope => "起音包络为空或帧数不足以执行自相关测速",
            Self::InvalidBeatGridConfig => {
                "节拍网格配置无效：拍号分子、分母、细分及相位步数必须大于零"
            }
            Self::InvalidAlignmentWindow => "节拍对齐容差窗口（毫秒）必须为有限非负数",
            Self::InsufficientConfidence => "自相关主峰置信度低于最小阈值，无法确定稳定速度",
            Self::CandidateNotFound => "未在指定 BPM 范围内检测到有效自相关候选峰值",
            Self::EmptyBeatGrid => "节拍网格锚点列表为空，无法执行对齐",
            Self::InvalidBpmValue => "BPM 数值必须为有限正数",
        };
        f.write_str(message)
    }
}

impl Error for TempoDetectionError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnsetMethod {
    EnergyFlux,
    SpectralHighFreqProxy,
    HalfWaveRectifiedDiff,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TempoPriorCurve {
    GaussianLogBpm,
    Uniform,
    ElectronicBias,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OctaveRelation {
    Fundamental,
    HalfTime,
    DoubleTime,
    TripletRelated,
    Unrelated,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TempoDetectionConfig {
    pub sample_rate_hz: f64,
    pub hop_size_samples: usize,
    pub window_size_samples: usize,
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub prior_bpm: f64,
    pub prior_sigma_octaves: f64,
    pub min_confidence: f64,
    pub max_candidates: usize,
    pub onset_method: OnsetMethod,
    pub prior_curve: TempoPriorCurve,
    pub normalize_envelope: bool,
    pub remove_dc_bias: bool,
    pub local_peak_radius: usize,
    pub octave_ratio_tolerance: f64,
    pub octave_merge_weight: f64,
    pub subharmonic_penalty: f64,
    pub double_time_threshold_bpm: f64,
    pub half_time_threshold_bpm: f64,
}

impl Default for TempoDetectionConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            hop_size_samples: DEFAULT_HOP_SIZE_SAMPLES,
            window_size_samples: DEFAULT_WINDOW_SIZE_SAMPLES,
            min_bpm: DEFAULT_MIN_BPM,
            max_bpm: DEFAULT_MAX_BPM,
            prior_bpm: DEFAULT_PRIOR_BPM,
            prior_sigma_octaves: DEFAULT_PRIOR_SIGMA_OCTAVES,
            min_confidence: DEFAULT_MIN_CONFIDENCE,
            max_candidates: DEFAULT_MAX_CANDIDATES,
            onset_method: OnsetMethod::HalfWaveRectifiedDiff,
            prior_curve: TempoPriorCurve::GaussianLogBpm,
            normalize_envelope: true,
            remove_dc_bias: true,
            local_peak_radius: DEFAULT_LOCAL_PEAK_RADIUS,
            octave_ratio_tolerance: DEFAULT_OCTAVE_RATIO_TOLERANCE,
            octave_merge_weight: DEFAULT_OCTAVE_MERGE_WEIGHT,
            subharmonic_penalty: DEFAULT_SUBHARMONIC_PENALTY,
            double_time_threshold_bpm: DEFAULT_DOUBLE_TIME_THRESHOLD_BPM,
            half_time_threshold_bpm: DEFAULT_HALF_TIME_THRESHOLD_BPM,
        }
    }
}

impl TempoDetectionConfig {
    pub fn validate(&self) -> Result<(), TempoDetectionError> {
        if !self.sample_rate_hz.is_finite() || self.sample_rate_hz <= 0.0 {
            return Err(TempoDetectionError::InvalidSampleRate);
        }
        if self.hop_size_samples == 0 {
            return Err(TempoDetectionError::InvalidHopSize);
        }
        if self.window_size_samples == 0 || self.window_size_samples < self.hop_size_samples {
            return Err(TempoDetectionError::InvalidWindowSize);
        }
        if !self.min_bpm.is_finite()
            || !self.max_bpm.is_finite()
            || self.min_bpm <= 0.0
            || self.min_bpm >= self.max_bpm
        {
            return Err(TempoDetectionError::InvalidBpmRange);
        }
        if !self.prior_bpm.is_finite() || self.prior_bpm <= 0.0 {
            return Err(TempoDetectionError::InvalidTempoPrior);
        }
        if !self.prior_sigma_octaves.is_finite() || self.prior_sigma_octaves <= 0.0 {
            return Err(TempoDetectionError::InvalidPriorSigma);
        }
        if !self.min_confidence.is_finite()
            || self.min_confidence < 0.0
            || self.min_confidence > 1.0
        {
            return Err(TempoDetectionError::InvalidConfidenceThreshold);
        }
        if self.max_candidates == 0 {
            return Err(TempoDetectionError::InvalidMaxCandidates);
        }
        if !self.octave_ratio_tolerance.is_finite()
            || self.octave_ratio_tolerance <= 0.0
            || self.octave_ratio_tolerance >= 0.5
        {
            return Err(TempoDetectionError::InvalidOctaveTolerance);
        }
        if !self.octave_merge_weight.is_finite() || self.octave_merge_weight < 0.0 {
            return Err(TempoDetectionError::InvalidOctaveTolerance);
        }
        if !self.subharmonic_penalty.is_finite() || self.subharmonic_penalty < 0.0 {
            return Err(TempoDetectionError::InvalidOctaveTolerance);
        }
        if !self.double_time_threshold_bpm.is_finite()
            || !self.half_time_threshold_bpm.is_finite()
            || self.half_time_threshold_bpm <= 0.0
            || self.half_time_threshold_bpm >= self.double_time_threshold_bpm
        {
            return Err(TempoDetectionError::InvalidBpmRange);
        }
        Ok(())
    }

    pub fn frame_rate_hz(&self) -> Result<f64, TempoDetectionError> {
        self.validate()?;
        Ok(self.sample_rate_hz / (self.hop_size_samples as f64))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct BeatGridConfig {
    pub beats_per_bar: u32,
    pub beat_unit: u32,
    pub subdivisions_per_beat: u32,
    pub alignment_window_ms: f64,
    pub phase_search_steps: usize,
    pub downbeat_weight: f64,
}

impl Default for BeatGridConfig {
    fn default() -> Self {
        Self {
            beats_per_bar: DEFAULT_BEATS_PER_BAR,
            beat_unit: DEFAULT_BEAT_UNIT,
            subdivisions_per_beat: DEFAULT_SUBDIVISIONS_PER_BEAT,
            alignment_window_ms: DEFAULT_ALIGNMENT_WINDOW_MS,
            phase_search_steps: DEFAULT_PHASE_SEARCH_STEPS,
            downbeat_weight: DEFAULT_DOWNBEAT_WEIGHT,
        }
    }
}

impl BeatGridConfig {
    pub fn validate(&self) -> Result<(), TempoDetectionError> {
        if self.beats_per_bar == 0
            || self.beat_unit == 0
            || self.subdivisions_per_beat == 0
            || self.phase_search_steps == 0
            || !self.downbeat_weight.is_finite()
            || self.downbeat_weight <= 0.0
        {
            return Err(TempoDetectionError::InvalidBeatGridConfig);
        }
        if !self.alignment_window_ms.is_finite() || self.alignment_window_ms < 0.0 {
            return Err(TempoDetectionError::InvalidAlignmentWindow);
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct OnsetEnvelope {
    pub frame_rate_hz: f64,
    pub values: Vec<f64>,
    pub peak_indices: Vec<usize>,
    pub noise_floor: f64,
    pub duration_seconds: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AutocorrLagScore {
    pub lag_frames: usize,
    pub period_seconds: f64,
    pub bpm: f64,
    pub raw_correlation: f64,
    pub normalized_correlation: f64,
    pub prior_weight: f64,
    pub weighted_score: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BpmCandidate {
    pub rank: usize,
    pub bpm: f64,
    pub lag_frames: f64,
    pub raw_score: f64,
    pub weighted_score: f64,
    pub disambiguated_score: f64,
    pub confidence: f64,
    pub relation_to_primary: OctaveRelation,
    pub harmonic_support: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BeatAnchor {
    pub index: usize,
    pub bar: u32,
    pub beat_in_bar: u32,
    pub time_seconds: f64,
    pub is_downbeat: bool,
    pub onset_strength: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct OnsetSnapResult {
    pub onset_frame: usize,
    pub onset_time_seconds: f64,
    pub nearest_grid_time_seconds: f64,
    pub offset_ms: f64,
    pub within_window: bool,
    pub strength: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BeatGridAlignment {
    pub bpm: f64,
    pub beat_period_seconds: f64,
    pub phase_offset_seconds: f64,
    pub phase_score: f64,
    pub mean_abs_offset_ms: f64,
    pub max_abs_offset_ms: f64,
    pub in_window_ratio: f64,
    pub anchors: Vec<BeatAnchor>,
    pub snaps: Vec<OnsetSnapResult>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TempoDetectionReport {
    pub estimated_bpm: f64,
    pub raw_peak_bpm: f64,
    pub confidence: f64,
    pub octave_adjusted: bool,
    pub disambiguation_note: String,
    pub candidates: Vec<BpmCandidate>,
    pub grid_alignment: BeatGridAlignment,
    pub lag_histogram: BTreeMap<u32, f64>,
    pub active_onset_frames: BTreeSet<usize>,
}

pub fn bpm_to_period_seconds(bpm: f64) -> Result<f64, TempoDetectionError> {
    if !bpm.is_finite() || bpm <= 0.0 {
        return Err(TempoDetectionError::InvalidBpmValue);
    }
    Ok(SECONDS_PER_MINUTE / bpm)
}

pub fn period_seconds_to_bpm(period_seconds: f64) -> Result<f64, TempoDetectionError> {
    if !period_seconds.is_finite() || period_seconds <= 0.0 {
        return Err(TempoDetectionError::InvalidBpmValue);
    }
    Ok(SECONDS_PER_MINUTE / period_seconds)
}

pub fn bpm_to_lag_frames(bpm: f64, frame_rate_hz: f64) -> Result<f64, TempoDetectionError> {
    if !frame_rate_hz.is_finite() || frame_rate_hz <= 0.0 {
        return Err(TempoDetectionError::InvalidSampleRate);
    }
    let period = bpm_to_period_seconds(bpm)?;
    Ok(period * frame_rate_hz)
}

pub fn lag_frames_to_bpm(lag_frames: f64, frame_rate_hz: f64) -> Result<f64, TempoDetectionError> {
    if !frame_rate_hz.is_finite() || frame_rate_hz <= 0.0 {
        return Err(TempoDetectionError::InvalidSampleRate);
    }
    if !lag_frames.is_finite() || lag_frames <= 0.0 {
        return Err(TempoDetectionError::InvalidBpmValue);
    }
    let period = lag_frames / frame_rate_hz;
    period_seconds_to_bpm(period)
}

pub fn classify_octave_relation(bpm: f64, reference_bpm: f64, tolerance: f64) -> OctaveRelation {
    if !bpm.is_finite() || !reference_bpm.is_finite() || bpm <= 0.0 || reference_bpm <= 0.0 {
        return OctaveRelation::Unrelated;
    }
    let ratio = bpm / reference_bpm;
    if (ratio - 1.0).abs() <= tolerance {
        OctaveRelation::Fundamental
    } else if (ratio - 0.5).abs() <= tolerance * 0.5 {
        OctaveRelation::HalfTime
    } else if (ratio - 2.0).abs() <= tolerance * 2.0 {
        OctaveRelation::DoubleTime
    } else if (ratio - (2.0 / 3.0)).abs() <= tolerance || (ratio - 1.5).abs() <= tolerance {
        OctaveRelation::TripletRelated
    } else {
        OctaveRelation::Unrelated
    }
}

pub fn snap_time_to_grid(
    time_seconds: f64,
    phase_offset_seconds: f64,
    step_seconds: f64,
) -> Result<(f64, f64), TempoDetectionError> {
    if !time_seconds.is_finite()
        || !phase_offset_seconds.is_finite()
        || !step_seconds.is_finite()
        || step_seconds <= 0.0
    {
        return Err(TempoDetectionError::InvalidBeatGridConfig);
    }
    let relative = (time_seconds - phase_offset_seconds) / step_seconds;
    let nearest_index = relative.round();
    let nearest_time = phase_offset_seconds + nearest_index * step_seconds;
    let offset_ms = (time_seconds - nearest_time) * MS_PER_SECOND;
    Ok((nearest_time, offset_ms))
}

fn prior_weight_for_bpm(bpm: f64, config: &TempoDetectionConfig) -> f64 {
    if !bpm.is_finite() || bpm <= 0.0 {
        return 0.0;
    }
    match config.prior_curve {
        TempoPriorCurve::Uniform => 1.0,
        TempoPriorCurve::GaussianLogBpm => {
            let log_ratio = (bpm / config.prior_bpm).log2();
            let sigma = config.prior_sigma_octaves;
            let exponent = -0.5 * (log_ratio / sigma) * (log_ratio / sigma);
            exponent.exp()
        }
        TempoPriorCurve::ElectronicBias => {
            let center = 126.0;
            let sigma = (config.prior_sigma_octaves * 0.75).max(0.25);
            let log_ratio = (bpm / center).log2();
            let exponent = -0.5 * (log_ratio / sigma) * (log_ratio / sigma);
            exponent.exp()
        }
    }
}

fn compute_noise_floor(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let median = sorted[sorted.len() / 2];
    let mean = values.iter().copied().sum::<f64>() / (values.len() as f64);
    (median * 0.6 + mean * 0.4).max(0.0)
}

fn pick_onset_peaks(values: &[f64], noise_floor: f64, radius: usize) -> Vec<usize> {
    let mut peaks = Vec::new();
    let threshold = noise_floor * 1.15;
    let effective_radius = radius.max(1);
    for (idx, &val) in values.iter().enumerate() {
        if val <= threshold || val <= EPSILON {
            continue;
        }
        let start = idx.saturating_sub(effective_radius);
        let end = (idx + effective_radius + 1).min(values.len());
        let mut is_peak = true;
        for (other_idx, &other_val) in values.iter().enumerate().take(end).skip(start) {
            if other_idx == idx {
                continue;
            }
            if other_val > val || (other_val == val && other_idx < idx) {
                is_peak = false;
                break;
            }
        }
        if is_peak {
            peaks.push(idx);
        }
    }
    peaks
}

pub fn extract_onset_envelope(
    samples: &[f64],
    config: &TempoDetectionConfig,
) -> Result<OnsetEnvelope, TempoDetectionError> {
    config.validate()?;
    if samples.len() < config.window_size_samples + config.hop_size_samples {
        return Err(TempoDetectionError::InvalidSignalLength);
    }
    if samples.iter().any(|s| !s.is_finite()) {
        return Err(TempoDetectionError::NonFiniteSample);
    }

    let hop = config.hop_size_samples;
    let win = config.window_size_samples;
    let mut frame_energies = Vec::new();
    let mut offset = 0usize;
    while offset + win <= samples.len() {
        let slice = &samples[offset..offset + win];
        let metric = match config.onset_method {
            OnsetMethod::EnergyFlux | OnsetMethod::HalfWaveRectifiedDiff => {
                let sum_sq = slice.iter().map(|&s| s * s).sum::<f64>();
                (sum_sq / (win as f64)).sqrt()
            }
            OnsetMethod::SpectralHighFreqProxy => {
                let mut diff_acc = 0.0;
                for pair in slice.windows(2) {
                    let d = pair[1] - pair[0];
                    diff_acc += d * d;
                }
                (diff_acc / (win.max(1) as f64)).sqrt()
            }
        };
        frame_energies.push(metric);
        offset += hop;
    }

    if frame_energies.len() < MIN_ENV_FRAMES {
        return Err(TempoDetectionError::InvalidSignalLength);
    }

    let mut values = Vec::with_capacity(frame_energies.len());
    values.push(0.0);
    for pair in frame_energies.windows(2) {
        let diff = match config.onset_method {
            OnsetMethod::EnergyFlux => (pair[1] - pair[0]).max(0.0),
            OnsetMethod::SpectralHighFreqProxy => {
                let delta = pair[1] - pair[0];
                if delta > 0.0 { delta.ln_1p() } else { 0.0 }
            }
            OnsetMethod::HalfWaveRectifiedDiff => (pair[1] - pair[0]).max(0.0),
        };
        values.push(diff);
    }

    if config.remove_dc_bias {
        let mean = values.iter().copied().sum::<f64>() / (values.len() as f64);
        for v in &mut values {
            *v = (*v - mean).max(0.0);
        }
    }

    if config.normalize_envelope {
        let max_val = values.iter().copied().fold(0.0_f64, f64::max);
        if max_val > EPSILON {
            for v in &mut values {
                *v /= max_val;
            }
        }
    }

    let frame_rate_hz = config.sample_rate_hz / (hop as f64);
    let duration_seconds = (values.len() as f64) / frame_rate_hz;
    let noise_floor = compute_noise_floor(&values);
    let peak_indices = pick_onset_peaks(&values, noise_floor, config.local_peak_radius);

    Ok(OnsetEnvelope {
        frame_rate_hz,
        values,
        peak_indices,
        noise_floor,
        duration_seconds,
    })
}

pub fn compute_autocorrelation(
    envelope: &OnsetEnvelope,
    config: &TempoDetectionConfig,
) -> Result<Vec<AutocorrLagScore>, TempoDetectionError> {
    config.validate()?;
    if !envelope.frame_rate_hz.is_finite() || envelope.frame_rate_hz <= 0.0 {
        return Err(TempoDetectionError::InvalidSampleRate);
    }
    if envelope.values.len() < MIN_ENV_FRAMES {
        return Err(TempoDetectionError::EmptyOnsetEnvelope);
    }
    if envelope.values.iter().any(|v| !v.is_finite()) {
        return Err(TempoDetectionError::NonFiniteSample);
    }

    let min_lag = (SECONDS_PER_MINUTE * envelope.frame_rate_hz / config.max_bpm)
        .floor()
        .max(1.0) as usize;
    let max_lag_raw =
        (SECONDS_PER_MINUTE * envelope.frame_rate_hz / config.min_bpm).ceil() as usize;
    let max_lag = max_lag_raw.min(envelope.values.len().saturating_sub(1));

    if min_lag >= max_lag {
        return Err(TempoDetectionError::EmptyOnsetEnvelope);
    }

    let zero_lag_energy = envelope.values.iter().map(|&v| v * v).sum::<f64>();
    if zero_lag_energy <= EPSILON {
        return Err(TempoDetectionError::EmptyOnsetEnvelope);
    }

    let n = envelope.values.len();
    let mut scores = Vec::with_capacity(max_lag - min_lag + 1);
    for lag in min_lag..=max_lag {
        let count = n - lag;
        let mut sum = 0.0;
        for i in 0..count {
            sum += envelope.values[i] * envelope.values[i + lag];
        }
        let raw_correlation = sum / (count as f64);
        let scaled_energy = zero_lag_energy / (n as f64);
        let normalized_correlation = if scaled_energy > EPSILON {
            (raw_correlation / scaled_energy).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let period_seconds = (lag as f64) / envelope.frame_rate_hz;
        let bpm = SECONDS_PER_MINUTE / period_seconds;
        let prior_weight = prior_weight_for_bpm(bpm, config);
        let weighted_score = normalized_correlation * prior_weight;
        scores.push(AutocorrLagScore {
            lag_frames: lag,
            period_seconds,
            bpm,
            raw_correlation,
            normalized_correlation,
            prior_weight,
            weighted_score,
        });
    }

    Ok(scores)
}

fn parabolic_refine_lag(lags: &[AutocorrLagScore], peak_idx: usize) -> f64 {
    if peak_idx == 0 || peak_idx + 1 >= lags.len() {
        return lags[peak_idx].lag_frames as f64;
    }
    let y0 = lags[peak_idx - 1].normalized_correlation;
    let y1 = lags[peak_idx].normalized_correlation;
    let y2 = lags[peak_idx + 1].normalized_correlation;
    let denom = y0 - 2.0 * y1 + y2;
    if denom.abs() <= EPSILON {
        return lags[peak_idx].lag_frames as f64;
    }
    let delta = 0.5 * (y0 - y2) / denom;
    let clamped = delta.clamp(-0.5, 0.5);
    (lags[peak_idx].lag_frames as f64) + clamped
}

fn lookup_correlation_at_lag(lags: &[AutocorrLagScore], target_lag: f64) -> f64 {
    if lags.is_empty() || !target_lag.is_finite() || target_lag <= 0.0 {
        return 0.0;
    }
    let mut best_score = 0.0_f64;
    let mut best_dist = f64::INFINITY;
    for entry in lags {
        let dist = ((entry.lag_frames as f64) - target_lag).abs();
        if dist < best_dist {
            best_dist = dist;
            best_score = entry.normalized_correlation;
        }
    }
    if best_dist <= 2.5 { best_score } else { 0.0 }
}

pub fn disambiguate_octave_candidates(
    lags: &[AutocorrLagScore],
    config: &TempoDetectionConfig,
) -> Result<Vec<BpmCandidate>, TempoDetectionError> {
    config.validate()?;
    if lags.is_empty() {
        return Err(TempoDetectionError::CandidateNotFound);
    }

    let mut peak_indices = Vec::new();
    for idx in 0..lags.len() {
        let cur = lags[idx].normalized_correlation;
        if cur <= EPSILON {
            continue;
        }
        let left_ok = idx == 0 || cur >= lags[idx - 1].normalized_correlation;
        let right_ok = idx + 1 == lags.len() || cur >= lags[idx + 1].normalized_correlation;
        if left_ok && right_ok {
            peak_indices.push(idx);
        }
    }

    if peak_indices.is_empty() {
        return Err(TempoDetectionError::CandidateNotFound);
    }

    let mut raw_candidates = Vec::with_capacity(peak_indices.len());
    for idx in peak_indices {
        let entry = &lags[idx];
        let refined_lag = parabolic_refine_lag(lags, idx);
        let frame_rate_hz = (entry.lag_frames as f64) / entry.period_seconds;
        let refined_bpm = SECONDS_PER_MINUTE * frame_rate_hz / refined_lag;
        if refined_bpm < config.min_bpm || refined_bpm > config.max_bpm {
            continue;
        }
        let double_lag_support = lookup_correlation_at_lag(lags, refined_lag * 2.0);
        let half_lag_support = lookup_correlation_at_lag(lags, refined_lag * 0.5);
        let harmonic_support = (double_lag_support * 0.6 + half_lag_support * 0.4).clamp(0.0, 1.0);
        let prior_w = prior_weight_for_bpm(refined_bpm, config);
        let weighted_score = entry.normalized_correlation * prior_w;

        let mut disambiguated =
            weighted_score + harmonic_support * config.octave_merge_weight * prior_w;
        if refined_bpm > config.double_time_threshold_bpm && double_lag_support > 0.05 {
            disambiguated *= 1.0 - config.subharmonic_penalty;
        } else if refined_bpm < config.half_time_threshold_bpm && half_lag_support > 0.05 {
            disambiguated *= 1.0 - config.subharmonic_penalty * 0.75;
        }

        let confidence =
            (entry.normalized_correlation * 0.7 + harmonic_support * 0.3).clamp(0.0, 1.0);
        raw_candidates.push(BpmCandidate {
            rank: 0,
            bpm: refined_bpm,
            lag_frames: refined_lag,
            raw_score: entry.normalized_correlation,
            weighted_score,
            disambiguated_score: disambiguated,
            confidence,
            relation_to_primary: OctaveRelation::Unrelated,
            harmonic_support,
        });
    }

    if raw_candidates.is_empty() {
        return Err(TempoDetectionError::CandidateNotFound);
    }

    raw_candidates.sort_by(|a, b| b.disambiguated_score.total_cmp(&a.disambiguated_score));

    let mut deduped: Vec<BpmCandidate> = Vec::new();
    for cand in raw_candidates {
        let too_close = deduped.iter().any(|existing| {
            let rel_diff = ((cand.bpm - existing.bpm).abs()) / existing.bpm.max(EPSILON);
            rel_diff < 0.025
        });
        if !too_close {
            deduped.push(cand);
        }
        if deduped.len() >= config.max_candidates {
            break;
        }
    }

    let primary_bpm = deduped[0].bpm;
    for (idx, cand) in deduped.iter_mut().enumerate() {
        cand.rank = idx + 1;
        cand.relation_to_primary = if idx == 0 {
            OctaveRelation::Fundamental
        } else {
            classify_octave_relation(cand.bpm, primary_bpm, config.octave_ratio_tolerance)
        };
    }

    Ok(deduped)
}

fn interpolate_envelope_strength(envelope: &OnsetEnvelope, time_seconds: f64) -> f64 {
    if envelope.values.is_empty() || time_seconds < 0.0 {
        return 0.0;
    }
    let frame_pos = time_seconds * envelope.frame_rate_hz;
    let base_idx = frame_pos.floor() as usize;
    if base_idx >= envelope.values.len() {
        return 0.0;
    }
    let frac = frame_pos - (base_idx as f64);
    let v0 = envelope.values[base_idx];
    let v1 = envelope.values.get(base_idx + 1).copied().unwrap_or(v0);
    v0 * (1.0 - frac) + v1 * frac
}

pub fn align_beat_grid(
    envelope: &OnsetEnvelope,
    bpm: f64,
    grid_config: &BeatGridConfig,
) -> Result<BeatGridAlignment, TempoDetectionError> {
    grid_config.validate()?;
    if !envelope.frame_rate_hz.is_finite() || envelope.frame_rate_hz <= 0.0 {
        return Err(TempoDetectionError::InvalidSampleRate);
    }
    if envelope.values.is_empty() || envelope.duration_seconds <= 0.0 {
        return Err(TempoDetectionError::EmptyOnsetEnvelope);
    }
    let beat_period_seconds = bpm_to_period_seconds(bpm)?;

    let steps = grid_config.phase_search_steps;
    let mut best_phase = 0.0_f64;
    let mut best_score = -1.0_f64;

    for step in 0..steps {
        let phase = (step as f64) * beat_period_seconds / (steps as f64);
        let mut score = 0.0_f64;
        let mut beat_idx = 0u32;
        let mut t = phase;
        while t <= envelope.duration_seconds {
            let strength = interpolate_envelope_strength(envelope, t);
            let weight = if beat_idx.is_multiple_of(grid_config.beats_per_bar) {
                grid_config.downbeat_weight
            } else {
                1.0
            };
            score += strength * weight;
            beat_idx += 1;
            t += beat_period_seconds;
        }
        if beat_idx > 0 {
            score /= beat_idx as f64;
        }
        if score > best_score {
            best_score = score;
            best_phase = phase;
        }
    }

    let mut anchors = Vec::new();
    let mut t = best_phase;
    let mut index = 0usize;
    while t <= envelope.duration_seconds + EPSILON {
        let bar = (index as u32) / grid_config.beats_per_bar + 1;
        let beat_in_bar = (index as u32) % grid_config.beats_per_bar + 1;
        let is_downbeat = beat_in_bar == 1;
        let onset_strength = interpolate_envelope_strength(envelope, t);
        anchors.push(BeatAnchor {
            index,
            bar,
            beat_in_bar,
            time_seconds: t,
            is_downbeat,
            onset_strength,
        });
        index += 1;
        t += beat_period_seconds;
    }

    if anchors.is_empty() {
        return Err(TempoDetectionError::EmptyBeatGrid);
    }

    let step_seconds = beat_period_seconds / (grid_config.subdivisions_per_beat as f64);
    let mut snaps = Vec::with_capacity(envelope.peak_indices.len());
    let mut abs_sum = 0.0_f64;
    let mut max_abs = 0.0_f64;
    let mut in_window_count = 0usize;

    for &frame_idx in &envelope.peak_indices {
        let onset_time = (frame_idx as f64) / envelope.frame_rate_hz;
        let (nearest_grid_time, offset_ms) =
            snap_time_to_grid(onset_time, best_phase, step_seconds)?;
        let abs_offset = offset_ms.abs();
        let within_window = abs_offset <= grid_config.alignment_window_ms;
        if within_window {
            in_window_count += 1;
        }
        abs_sum += abs_offset;
        if abs_offset > max_abs {
            max_abs = abs_offset;
        }
        let strength = envelope.values.get(frame_idx).copied().unwrap_or(0.0);
        snaps.push(OnsetSnapResult {
            onset_frame: frame_idx,
            onset_time_seconds: onset_time,
            nearest_grid_time_seconds: nearest_grid_time,
            offset_ms,
            within_window,
            strength,
        });
    }

    let mean_abs_offset_ms = if snaps.is_empty() {
        0.0
    } else {
        abs_sum / (snaps.len() as f64)
    };
    let in_window_ratio = if snaps.is_empty() {
        1.0
    } else {
        (in_window_count as f64) / (snaps.len() as f64)
    };

    Ok(BeatGridAlignment {
        bpm,
        beat_period_seconds,
        phase_offset_seconds: best_phase,
        phase_score: best_score.max(0.0),
        mean_abs_offset_ms,
        max_abs_offset_ms: max_abs,
        in_window_ratio,
        anchors,
        snaps,
    })
}

pub fn detect_tempo_from_envelope(
    envelope: &OnsetEnvelope,
    tempo_config: &TempoDetectionConfig,
    grid_config: &BeatGridConfig,
) -> Result<TempoDetectionReport, TempoDetectionError> {
    tempo_config.validate()?;
    grid_config.validate()?;

    let lags = compute_autocorrelation(envelope, tempo_config)?;
    let raw_best = lags
        .iter()
        .max_by(|a, b| {
            a.normalized_correlation
                .total_cmp(&b.normalized_correlation)
        })
        .ok_or(TempoDetectionError::CandidateNotFound)?;
    let raw_peak_bpm = raw_best.bpm;

    let candidates = disambiguate_octave_candidates(&lags, tempo_config)?;
    let primary = &candidates[0];
    if primary.confidence < tempo_config.min_confidence {
        return Err(TempoDetectionError::InsufficientConfidence);
    }

    let relation = classify_octave_relation(
        primary.bpm,
        raw_peak_bpm,
        tempo_config.octave_ratio_tolerance,
    );
    let octave_adjusted =
        relation == OctaveRelation::HalfTime || relation == OctaveRelation::DoubleTime;
    let disambiguation_note = match relation {
        OctaveRelation::HalfTime => "主峰已从倍速消歧为半速基础拍".to_string(),
        OctaveRelation::DoubleTime => "主峰已从半速消歧为倍速基础拍".to_string(),
        OctaveRelation::TripletRelated => "主峰经三连音相关谐波加权校正".to_string(),
        OctaveRelation::Fundamental => "主峰与原始自相关最高峰一致".to_string(),
        OctaveRelation::Unrelated => "主峰经先验与谐波联合评分选择".to_string(),
    };

    let grid_alignment = align_beat_grid(envelope, primary.bpm, grid_config)?;

    let mut lag_histogram = BTreeMap::new();
    for entry in &lags {
        let bucket = entry.bpm.round().max(1.0) as u32;
        let slot = lag_histogram.entry(bucket).or_insert(0.0);
        if entry.normalized_correlation > *slot {
            *slot = entry.normalized_correlation;
        }
    }

    let mut active_onset_frames = BTreeSet::new();
    for &idx in &envelope.peak_indices {
        active_onset_frames.insert(idx);
    }

    Ok(TempoDetectionReport {
        estimated_bpm: primary.bpm,
        raw_peak_bpm,
        confidence: primary.confidence,
        octave_adjusted,
        disambiguation_note,
        candidates,
        grid_alignment,
        lag_histogram,
        active_onset_frames,
    })
}

pub fn detect_tempo_and_align_grid(
    samples: &[f64],
    tempo_config: &TempoDetectionConfig,
    grid_config: &BeatGridConfig,
) -> Result<TempoDetectionReport, TempoDetectionError> {
    let envelope = extract_onset_envelope(samples, tempo_config)?;
    detect_tempo_from_envelope(&envelope, tempo_config, grid_config)
}

#[cfg(test)]
mod tests;
