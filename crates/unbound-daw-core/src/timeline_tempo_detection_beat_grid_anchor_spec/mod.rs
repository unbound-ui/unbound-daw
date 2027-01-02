use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const DEFAULT_MIN_BPM: f64 = 40.0;
const DEFAULT_MAX_BPM: f64 = 240.0;
const PI: f64 = core::f64::consts::PI;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TempoBeatGridError {
    InvalidSampleRate(u32),
    InvalidFrameSize(usize),
    InvalidHopSize(usize, usize),
    InvalidBpmRange(String),
    InvalidThreshold(String),
    InvalidMeter(u8, u8),
    EmptySignal,
    NonFiniteSample(usize),
    DuplicateAnchorId(u64),
    DuplicateAnchorFrame(u64),
    NonMonotonicAnchorBeat(u64),
    MissingAnchor(u64),
    InvalidAlignmentTolerance(String),
    InvalidSnapStrength(String),
}

impl fmt::Display for TempoBeatGridError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(rate) => {
                write!(f, "采样率无效：{} Hz，必须大于 0 且不超过 384000 Hz", rate)
            }
            Self::InvalidFrameSize(size) => {
                write!(f, "分析窗长无效：{}，必须为不小于 16 且为 2 的幂次", size)
            }
            Self::InvalidHopSize(hop, frame) => {
                write!(
                    f,
                    "帧步长无效：{}，必须大于 0 且不超过分析窗长 {}",
                    hop, frame
                )
            }
            Self::InvalidBpmRange(msg) => write!(f, "节拍范围无效：{}", msg),
            Self::InvalidThreshold(msg) => write!(f, "检测阈值参数无效：{}", msg),
            Self::InvalidMeter(num, den) => {
                write!(
                    f,
                    "拍号无效：{}/{}，分子需为 1..=32，分母需为 2 的幂次（1..=32）",
                    num, den
                )
            }
            Self::EmptySignal => write!(f, "音频采样序列为空，无法执行瞬态检测"),
            Self::NonFiniteSample(idx) => {
                write!(f, "音频采样包含非有限数值，位置索引：{}", idx)
            }
            Self::DuplicateAnchorId(id) => {
                write!(f, "拍格锚点标识重复：{}", id)
            }
            Self::DuplicateAnchorFrame(frame) => {
                write!(f, "拍格锚点采样帧重复：{}", frame)
            }
            Self::NonMonotonicAnchorBeat(id) => {
                write!(f, "拍格锚点拍位未严格递增，冲突锚点标识：{}", id)
            }
            Self::MissingAnchor(id) => {
                write!(f, "未找到指定的拍格锚点：{}", id)
            }
            Self::InvalidAlignmentTolerance(msg) => write!(f, "对齐容差配置无效：{}", msg),
            Self::InvalidSnapStrength(msg) => write!(f, "吸附强度配置无效：{}", msg),
        }
    }
}

impl Error for TempoBeatGridError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DetectionWindowKind {
    Hann,
    Hamming,
    Blackman,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OnsetStrengthMode {
    SpectralFlux,
    EnergyDerivative,
    ComplexDomainProxy,
    HybridWeighted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TempoOctavePolicy {
    PreferOriginal,
    FoldIntoRange,
    PreferDouble,
    PreferHalf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BeatGridAnchorSource {
    ManualPinned,
    DetectedDownbeat,
    DetectedTransient,
    BarlineBoundary,
    LoopBoundary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AnchorDriftSeverity {
    Locked,
    Subtle,
    Noticeable,
    Severe,
}

impl AnchorDriftSeverity {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Locked => "locked",
            Self::Subtle => "subtle",
            Self::Noticeable => "noticeable",
            Self::Severe => "severe",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WarpCurveKind {
    Linear,
    SmoothStep,
    Hold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AlignmentVerdict {
    Aligned,
    SnapRecommended,
    ReanchorRequired,
    OutOfBounds,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransientDetectionConfig {
    pub sample_rate_hz: u32,
    pub frame_size: usize,
    pub hop_size: usize,
    pub window_kind: DetectionWindowKind,
    pub strength_mode: OnsetStrengthMode,
    pub adaptive_window_frames: usize,
    pub adaptive_multiplier: f64,
    pub absolute_floor: f64,
    pub refractory_ms: f64,
    pub backtrack_frames: usize,
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub octave_policy: TempoOctavePolicy,
}

impl Default for TransientDetectionConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000,
            frame_size: 1024,
            hop_size: 256,
            window_kind: DetectionWindowKind::Hann,
            strength_mode: OnsetStrengthMode::HybridWeighted,
            adaptive_window_frames: 8,
            adaptive_multiplier: 1.5,
            absolute_floor: 0.015,
            refractory_ms: 90.0,
            backtrack_frames: 3,
            min_bpm: DEFAULT_MIN_BPM,
            max_bpm: DEFAULT_MAX_BPM,
            octave_policy: TempoOctavePolicy::FoldIntoRange,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeterSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl Default for MeterSignature {
    fn default() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeatGridAnchorPoint {
    pub anchor_id: u64,
    pub sample_frame: u64,
    pub beat_position: f64,
    pub bar_index: u32,
    pub beat_in_bar: u8,
    pub source: BeatGridAnchorSource,
    pub confidence: f64,
    pub locked: bool,
    pub warp_curve: WarpCurveKind,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeatGridAlignmentPolicy {
    pub tolerance_ms: f64,
    pub warning_drift_ms: f64,
    pub severe_drift_ms: f64,
    pub snap_strength: f64,
    pub preserve_locked_anchors: bool,
    pub allow_variable_tempo: bool,
}

impl Default for BeatGridAlignmentPolicy {
    fn default() -> Self {
        Self {
            tolerance_ms: 8.0,
            warning_drift_ms: 15.0,
            severe_drift_ms: 35.0,
            snap_strength: 0.85,
            preserve_locked_anchors: true,
            allow_variable_tempo: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DetectedTransient {
    pub index: usize,
    pub frame_position: u64,
    pub strength: f64,
    pub threshold_at_peak: f64,
    pub backtracked_frame: u64,
    pub time_ms: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TempoCandidate {
    pub bpm: f64,
    pub score: f64,
    pub harmonic_support: usize,
    pub folded_from_bpm: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TempoEstimationReport {
    pub primary_bpm: f64,
    pub confidence: f64,
    pub octave_policy: TempoOctavePolicy,
    pub candidates: Vec<TempoCandidate>,
    pub ioi_histogram: BTreeMap<u32, usize>,
    pub median_ioi_ms: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeatGridMarker {
    pub beat_index: i64,
    pub bar_index: i64,
    pub beat_in_bar: u8,
    pub sample_frame: u64,
    pub local_bpm: f64,
    pub is_downbeat: bool,
    pub anchor_id: Option<u64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AnchorDriftEntry {
    pub anchor_id: u64,
    pub expected_frame: u64,
    pub actual_frame: u64,
    pub drift_frames: i64,
    pub drift_ms: f64,
    pub severity: AnchorDriftSeverity,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeatGridAnchorAudit {
    pub total_anchors: usize,
    pub locked_anchors: usize,
    pub max_abs_drift_ms: f64,
    pub mean_abs_drift_ms: f64,
    pub drift_by_severity: BTreeMap<String, usize>,
    pub entries: Vec<AnchorDriftEntry>,
    pub verdict: AlignmentVerdict,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeatGridAlignmentPlan {
    pub meter: MeterSignature,
    pub estimated_tempo: TempoEstimationReport,
    pub markers: Vec<BeatGridMarker>,
    pub anchors: Vec<BeatGridAnchorPoint>,
    pub audit: BeatGridAnchorAudit,
    pub used_anchor_ids: BTreeSet<u64>,
    pub fingerprint_fnv1a: u64,
}

pub fn validate_detection_config(
    config: &TransientDetectionConfig,
) -> Result<(), TempoBeatGridError> {
    if config.sample_rate_hz == 0 || config.sample_rate_hz > 384_000 {
        return Err(TempoBeatGridError::InvalidSampleRate(config.sample_rate_hz));
    }
    if config.frame_size < 16 || !config.frame_size.is_power_of_two() {
        return Err(TempoBeatGridError::InvalidFrameSize(config.frame_size));
    }
    if config.hop_size == 0 || config.hop_size > config.frame_size {
        return Err(TempoBeatGridError::InvalidHopSize(
            config.hop_size,
            config.frame_size,
        ));
    }
    if !config.min_bpm.is_finite()
        || !config.max_bpm.is_finite()
        || config.min_bpm < 20.0
        || config.max_bpm > 400.0
        || config.min_bpm >= config.max_bpm
    {
        return Err(TempoBeatGridError::InvalidBpmRange(format!(
            "最小值 {} 与最大值 {} 必须满足 20 <= min < max <= 400",
            config.min_bpm, config.max_bpm
        )));
    }
    if !config.adaptive_multiplier.is_finite() || config.adaptive_multiplier <= 0.0 {
        return Err(TempoBeatGridError::InvalidThreshold(
            "自适应阈值倍乘系数必须为正有限数".to_string(),
        ));
    }
    if !config.absolute_floor.is_finite() || config.absolute_floor < 0.0 {
        return Err(TempoBeatGridError::InvalidThreshold(
            "绝对底限阈值不能为负数或非有限值".to_string(),
        ));
    }
    if !config.refractory_ms.is_finite() || config.refractory_ms < 0.0 {
        return Err(TempoBeatGridError::InvalidThreshold(
            "不应期毫秒数不能为负数或非有限值".to_string(),
        ));
    }
    if config.adaptive_window_frames == 0 {
        return Err(TempoBeatGridError::InvalidThreshold(
            "自适应窗口帧数必须大于 0".to_string(),
        ));
    }
    Ok(())
}

pub fn validate_meter(meter: MeterSignature) -> Result<(), TempoBeatGridError> {
    if meter.numerator == 0
        || meter.numerator > 32
        || meter.denominator == 0
        || meter.denominator > 32
        || !meter.denominator.is_power_of_two()
    {
        return Err(TempoBeatGridError::InvalidMeter(
            meter.numerator,
            meter.denominator,
        ));
    }
    Ok(())
}

pub fn validate_alignment_policy(
    policy: &BeatGridAlignmentPolicy,
) -> Result<(), TempoBeatGridError> {
    if !policy.tolerance_ms.is_finite()
        || !policy.warning_drift_ms.is_finite()
        || !policy.severe_drift_ms.is_finite()
        || policy.tolerance_ms < 0.0
        || policy.warning_drift_ms < policy.tolerance_ms
        || policy.severe_drift_ms < policy.warning_drift_ms
    {
        return Err(TempoBeatGridError::InvalidAlignmentTolerance(
            "容差需满足 0 <= tolerance_ms <= warning_drift_ms <= severe_drift_ms".to_string(),
        ));
    }
    if !policy.snap_strength.is_finite() || !(0.0..=1.0).contains(&policy.snap_strength) {
        return Err(TempoBeatGridError::InvalidSnapStrength(format!(
            "吸附强度 {} 必须在 0.0 到 1.0 之间",
            policy.snap_strength
        )));
    }
    Ok(())
}

fn window_weight(kind: DetectionWindowKind, idx: usize, len: usize) -> f64 {
    if len <= 1 {
        return 1.0;
    }
    let ratio = (idx as f64) / ((len - 1) as f64);
    match kind {
        DetectionWindowKind::Hann => 0.5 * (1.0 - (2.0 * PI * ratio).cos()),
        DetectionWindowKind::Hamming => 0.54 - 0.46 * (2.0 * PI * ratio).cos(),
        DetectionWindowKind::Blackman => {
            0.42 - 0.5 * (2.0 * PI * ratio).cos() + 0.08 * (4.0 * PI * ratio).cos()
        }
    }
}

pub fn compute_energy_envelope(
    samples: &[f32],
    config: &TransientDetectionConfig,
) -> Result<Vec<f64>, TempoBeatGridError> {
    validate_detection_config(config)?;
    if samples.is_empty() {
        return Err(TempoBeatGridError::EmptySignal);
    }
    for (idx, sample) in samples.iter().enumerate() {
        if !sample.is_finite() {
            return Err(TempoBeatGridError::NonFiniteSample(idx));
        }
    }

    let weights: Vec<f64> = (0..config.frame_size)
        .map(|i| window_weight(config.window_kind, i, config.frame_size))
        .collect();

    let mut energies = Vec::new();
    let mut start = 0usize;
    while start < samples.len() {
        let end = (start + config.frame_size).min(samples.len());
        let mut weighted_sq = 0.0f64;
        let mut weight_sum = 0.0f64;
        let mut abs_diff_sum = 0.0f64;
        let mut prev = 0.0f64;
        for (offset, sample) in samples[start..end].iter().enumerate() {
            let w = weights[offset];
            let val = (*sample as f64) * w;
            weighted_sq += val * val;
            weight_sum += w * w;
            abs_diff_sum += (val - prev).abs();
            prev = val;
        }
        let rms = if weight_sum > 0.0 {
            (weighted_sq / weight_sum).sqrt()
        } else {
            0.0
        };
        let flux_proxy = if end > start {
            abs_diff_sum / ((end - start) as f64)
        } else {
            0.0
        };
        let raw_score = match config.strength_mode {
            OnsetStrengthMode::EnergyDerivative => rms,
            OnsetStrengthMode::SpectralFlux => flux_proxy,
            OnsetStrengthMode::ComplexDomainProxy => (rms * 0.65) + (flux_proxy * 0.35),
            OnsetStrengthMode::HybridWeighted => (rms * 0.55) + (flux_proxy * 0.45),
        };
        energies.push(raw_score);
        if end == samples.len() {
            break;
        }
        start += config.hop_size;
    }

    let mut onset_curve = Vec::with_capacity(energies.len());
    let mut prev_energy = 0.0f64;
    for energy in energies {
        let pos_diff = (energy - prev_energy).max(0.0);
        onset_curve.push(pos_diff);
        prev_energy = energy;
    }
    Ok(onset_curve)
}

pub fn detect_transients(
    samples: &[f32],
    config: &TransientDetectionConfig,
) -> Result<Vec<DetectedTransient>, TempoBeatGridError> {
    let envelope = compute_energy_envelope(samples, config)?;
    detect_transients_from_envelope(&envelope, config)
}

pub fn detect_transients_from_envelope(
    envelope: &[f64],
    config: &TransientDetectionConfig,
) -> Result<Vec<DetectedTransient>, TempoBeatGridError> {
    validate_detection_config(config)?;
    if envelope.is_empty() {
        return Err(TempoBeatGridError::EmptySignal);
    }
    for (idx, val) in envelope.iter().enumerate() {
        if !val.is_finite() {
            return Err(TempoBeatGridError::NonFiniteSample(idx));
        }
    }

    let refractory_frames = ((config.refractory_ms / 1000.0) * (config.sample_rate_hz as f64)
        / (config.hop_size as f64))
        .ceil()
        .max(1.0) as usize;

    let mut detected: Vec<DetectedTransient> = Vec::new();
    let mut last_peak_idx: Option<usize> = None;

    for idx in 0..envelope.len() {
        let current = envelope[idx];
        let left_ok = if idx == 0 {
            true
        } else {
            current >= envelope[idx - 1]
        };
        let right_ok = if idx + 1 >= envelope.len() {
            true
        } else {
            current > envelope[idx + 1]
        };
        if !left_ok || !right_ok {
            continue;
        }

        let win_start = idx.saturating_sub(config.adaptive_window_frames);
        let win_end = (idx + config.adaptive_window_frames + 1).min(envelope.len());
        let mut sum = 0.0f64;
        let mut count = 0usize;
        for item in &envelope[win_start..win_end] {
            sum += *item;
            count += 1;
        }
        let local_mean = if count > 0 { sum / (count as f64) } else { 0.0 };
        let threshold = (local_mean * config.adaptive_multiplier).max(config.absolute_floor);
        if current < threshold {
            continue;
        }

        if let Some(prev_idx) = last_peak_idx
            && idx.saturating_sub(prev_idx) < refractory_frames
        {
            if let Some(last_entry) = detected.last_mut()
                && current > last_entry.strength
            {
                let back_idx = find_backtrack_index(envelope, idx, config.backtrack_frames);
                let frame_pos = (idx * config.hop_size) as u64;
                let back_frame = (back_idx * config.hop_size) as u64;
                *last_entry = DetectedTransient {
                    index: last_entry.index,
                    frame_position: frame_pos,
                    strength: current,
                    threshold_at_peak: threshold,
                    backtracked_frame: back_frame,
                    time_ms: frames_to_ms(frame_pos, config.sample_rate_hz),
                };
                last_peak_idx = Some(idx);
            }
            continue;
        }

        let back_idx = find_backtrack_index(envelope, idx, config.backtrack_frames);
        let frame_pos = (idx * config.hop_size) as u64;
        let back_frame = (back_idx * config.hop_size) as u64;
        detected.push(DetectedTransient {
            index: detected.len(),
            frame_position: frame_pos,
            strength: current,
            threshold_at_peak: threshold,
            backtracked_frame: back_frame,
            time_ms: frames_to_ms(frame_pos, config.sample_rate_hz),
        });
        last_peak_idx = Some(idx);
    }

    Ok(detected)
}

fn find_backtrack_index(envelope: &[f64], peak_idx: usize, max_steps: usize) -> usize {
    let mut best_idx = peak_idx;
    let mut best_val = envelope[peak_idx];
    let lower = peak_idx.saturating_sub(max_steps);
    let mut cursor = peak_idx;
    while cursor > lower {
        cursor -= 1;
        let val = envelope[cursor];
        if val <= best_val {
            best_val = val;
            best_idx = cursor;
        } else {
            break;
        }
    }
    best_idx
}

pub fn apply_octave_policy(
    raw_bpm: f64,
    min_bpm: f64,
    max_bpm: f64,
    policy: TempoOctavePolicy,
) -> (f64, Option<f64>) {
    if !raw_bpm.is_finite() || raw_bpm <= 0.0 {
        return (120.0, None);
    }
    let mut bpm = raw_bpm;
    match policy {
        TempoOctavePolicy::PreferOriginal => (bpm, None),
        TempoOctavePolicy::FoldIntoRange => {
            let mut folded = false;
            let mut guard = 0usize;
            while bpm < min_bpm && guard < 12 {
                bpm *= 2.0;
                folded = true;
                guard += 1;
            }
            while bpm > max_bpm && guard < 24 {
                bpm *= 0.5;
                folded = true;
                guard += 1;
            }
            (bpm, if folded { Some(raw_bpm) } else { None })
        }
        TempoOctavePolicy::PreferDouble => {
            let doubled = bpm * 2.0;
            if doubled <= max_bpm {
                (doubled, Some(raw_bpm))
            } else {
                (bpm, None)
            }
        }
        TempoOctavePolicy::PreferHalf => {
            let halved = bpm * 0.5;
            if halved >= min_bpm {
                (halved, Some(raw_bpm))
            } else {
                (bpm, None)
            }
        }
    }
}

pub fn estimate_tempo_from_transients(
    transients: &[DetectedTransient],
    config: &TransientDetectionConfig,
) -> Result<TempoEstimationReport, TempoBeatGridError> {
    validate_detection_config(config)?;
    if transients.len() < 2 {
        let fallback_bpm = ((config.min_bpm + config.max_bpm) * 0.5).clamp(40.0, 240.0);
        return Ok(TempoEstimationReport {
            primary_bpm: fallback_bpm,
            confidence: 0.0,
            octave_policy: config.octave_policy,
            candidates: vec![TempoCandidate {
                bpm: fallback_bpm,
                score: 0.0,
                harmonic_support: 0,
                folded_from_bpm: None,
            }],
            ioi_histogram: BTreeMap::new(),
            median_ioi_ms: 0.0,
        });
    }

    let mut iois_ms = Vec::new();
    let mut histogram: BTreeMap<u32, usize> = BTreeMap::new();
    for pair in transients.windows(2) {
        let dt_ms = pair[1].time_ms - pair[0].time_ms;
        if dt_ms > 1.0 && dt_ms <= 4_000.0 {
            iois_ms.push(dt_ms);
            let bin = ((dt_ms / 5.0).round() as u32).saturating_mul(5);
            let entry = histogram.entry(bin).or_insert(0);
            *entry += 1;
        }
    }

    if iois_ms.is_empty() {
        let fallback_bpm = ((config.min_bpm + config.max_bpm) * 0.5).clamp(40.0, 240.0);
        return Ok(TempoEstimationReport {
            primary_bpm: fallback_bpm,
            confidence: 0.0,
            octave_policy: config.octave_policy,
            candidates: Vec::new(),
            ioi_histogram: histogram,
            median_ioi_ms: 0.0,
        });
    }

    iois_ms.sort_by(|a, b| a.total_cmp(b));
    let median_ioi_ms = if iois_ms.len() % 2 == 1 {
        iois_ms[iois_ms.len() / 2]
    } else {
        0.5 * (iois_ms[iois_ms.len() / 2 - 1] + iois_ms[iois_ms.len() / 2])
    };

    let mut bpm_votes: BTreeMap<u32, (f64, usize, Option<f64>)> = BTreeMap::new();
    for dt_ms in &iois_ms {
        let raw_bpm = 60_000.0 / *dt_ms;
        let (folded_bpm, folded_from) = apply_octave_policy(
            raw_bpm,
            config.min_bpm,
            config.max_bpm,
            config.octave_policy,
        );
        let quantized_bpm = (folded_bpm * 2.0).round() as u32;
        let entry = bpm_votes
            .entry(quantized_bpm)
            .or_insert((0.0, 0, folded_from));
        entry.0 += 1.0;
        entry.1 += 1;
    }

    let mut candidates = Vec::with_capacity(bpm_votes.len());
    let total_votes = iois_ms.len() as f64;
    for (quantized_bpm, (base_votes, support, folded_from)) in &bpm_votes {
        let bpm = (*quantized_bpm as f64) * 0.5;
        let mut harmonic = *support;
        for (other_q, (_, other_support, _)) in &bpm_votes {
            if other_q == quantized_bpm {
                continue;
            }
            let other_bpm = (*other_q as f64) * 0.5;
            let ratio = if other_bpm > bpm {
                other_bpm / bpm
            } else {
                bpm / other_bpm
            };
            if (ratio - 2.0).abs() <= 0.06 {
                harmonic += *other_support;
            }
        }
        let score =
            (*base_votes + ((harmonic.saturating_sub(*support)) as f64) * 0.35) / total_votes;
        candidates.push(TempoCandidate {
            bpm,
            score: score.min(1.0),
            harmonic_support: harmonic,
            folded_from_bpm: *folded_from,
        });
    }

    candidates.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| a.bpm.total_cmp(&b.bpm))
    });

    let primary = &candidates[0];
    Ok(TempoEstimationReport {
        primary_bpm: primary.bpm,
        confidence: primary.score.clamp(0.0, 1.0),
        octave_policy: config.octave_policy,
        candidates,
        ioi_histogram: histogram,
        median_ioi_ms,
    })
}

pub fn normalize_and_validate_anchors(
    anchors: &[BeatGridAnchorPoint],
) -> Result<Vec<BeatGridAnchorPoint>, TempoBeatGridError> {
    let mut sorted = anchors.to_vec();
    sorted.sort_by_key(|a| (a.sample_frame, a.anchor_id));

    let mut seen_ids = BTreeSet::new();
    let mut seen_frames = BTreeSet::new();
    let mut prev_beat: Option<f64> = None;

    for anchor in &sorted {
        if !seen_ids.insert(anchor.anchor_id) {
            return Err(TempoBeatGridError::DuplicateAnchorId(anchor.anchor_id));
        }
        if !seen_frames.insert(anchor.sample_frame) {
            return Err(TempoBeatGridError::DuplicateAnchorFrame(
                anchor.sample_frame,
            ));
        }
        if let Some(last_beat) = prev_beat
            && anchor.beat_position <= last_beat
        {
            return Err(TempoBeatGridError::NonMonotonicAnchorBeat(anchor.anchor_id));
        }
        prev_beat = Some(anchor.beat_position);
    }

    Ok(sorted)
}

pub fn interpolate_beat_frame(
    beat_position: f64,
    anchors: &[BeatGridAnchorPoint],
    fallback_bpm: f64,
    sample_rate_hz: u32,
) -> u64 {
    let frames_per_beat = (sample_rate_hz as f64) * 60.0 / fallback_bpm.max(1.0);
    if anchors.is_empty() {
        return (beat_position.max(0.0) * frames_per_beat).round() as u64;
    }
    if anchors.len() == 1 {
        let a = &anchors[0];
        let delta = (beat_position - a.beat_position) * frames_per_beat;
        let frame = (a.sample_frame as f64) + delta;
        return frame.max(0.0).round() as u64;
    }

    if beat_position <= anchors[0].beat_position {
        let a0 = &anchors[0];
        let a1 = &anchors[1];
        let beat_span = (a1.beat_position - a0.beat_position).max(1e-6);
        let seg_fpb = ((a1.sample_frame as f64) - (a0.sample_frame as f64)) / beat_span;
        let frame = (a0.sample_frame as f64) + (beat_position - a0.beat_position) * seg_fpb;
        return frame.max(0.0).round() as u64;
    }

    for pair in anchors.windows(2) {
        let left = &pair[0];
        let right = &pair[1];
        if beat_position >= left.beat_position && beat_position <= right.beat_position {
            let span = (right.beat_position - left.beat_position).max(1e-6);
            let t = ((beat_position - left.beat_position) / span).clamp(0.0, 1.0);
            let shaped = match left.warp_curve {
                WarpCurveKind::Linear => t,
                WarpCurveKind::SmoothStep => t * t * (3.0 - 2.0 * t),
                WarpCurveKind::Hold => {
                    if t < 1.0 {
                        0.0
                    } else {
                        1.0
                    }
                }
            };
            let frame = (left.sample_frame as f64)
                + shaped * ((right.sample_frame as f64) - (left.sample_frame as f64));
            return frame.max(0.0).round() as u64;
        }
    }

    let last = &anchors[anchors.len() - 1];
    let prev = &anchors[anchors.len() - 2];
    let beat_span = (last.beat_position - prev.beat_position).max(1e-6);
    let seg_fpb = ((last.sample_frame as f64) - (prev.sample_frame as f64)) / beat_span;
    let frame = (last.sample_frame as f64) + (beat_position - last.beat_position) * seg_fpb;
    frame.max(0.0).round() as u64
}

pub fn build_beat_grid_markers(
    start_beat: i64,
    beat_count: usize,
    meter: MeterSignature,
    anchors: &[BeatGridAnchorPoint],
    fallback_bpm: f64,
    sample_rate_hz: u32,
) -> Result<Vec<BeatGridMarker>, TempoBeatGridError> {
    validate_meter(meter)?;
    if sample_rate_hz == 0 || sample_rate_hz > 384_000 {
        return Err(TempoBeatGridError::InvalidSampleRate(sample_rate_hz));
    }
    let normalized = normalize_and_validate_anchors(anchors)?;
    let num = meter.numerator as i64;
    let mut markers = Vec::with_capacity(beat_count);

    for offset in 0..beat_count {
        let beat_index = start_beat + (offset as i64);
        let beat_pos = beat_index as f64;
        let frame = interpolate_beat_frame(beat_pos, &normalized, fallback_bpm, sample_rate_hz);
        let next_frame =
            interpolate_beat_frame(beat_pos + 1.0, &normalized, fallback_bpm, sample_rate_hz);
        let delta_frames = next_frame.saturating_sub(frame);
        let local_bpm = if delta_frames > 0 {
            ((sample_rate_hz as f64) * 60.0) / (delta_frames as f64)
        } else {
            fallback_bpm
        };
        let bar_index = beat_index.div_euclid(num);
        let beat_in_bar = (beat_index.rem_euclid(num) + 1) as u8;
        let anchor_id = normalized
            .iter()
            .find(|a| (a.beat_position - beat_pos).abs() < 1e-6)
            .map(|a| a.anchor_id);

        markers.push(BeatGridMarker {
            beat_index,
            bar_index,
            beat_in_bar,
            sample_frame: frame,
            local_bpm,
            is_downbeat: beat_in_bar == 1,
            anchor_id,
        });
    }

    Ok(markers)
}

pub fn audit_anchor_alignment(
    anchors: &[BeatGridAnchorPoint],
    fallback_bpm: f64,
    sample_rate_hz: u32,
    policy: &BeatGridAlignmentPolicy,
) -> Result<BeatGridAnchorAudit, TempoBeatGridError> {
    validate_alignment_policy(policy)?;
    if sample_rate_hz == 0 || sample_rate_hz > 384_000 {
        return Err(TempoBeatGridError::InvalidSampleRate(sample_rate_hz));
    }
    let normalized = normalize_and_validate_anchors(anchors)?;
    let frames_per_beat = (sample_rate_hz as f64) * 60.0 / fallback_bpm.max(1.0);

    let mut drift_by_severity: BTreeMap<String, usize> = BTreeMap::new();
    let mut entries = Vec::with_capacity(normalized.len());
    let mut locked_anchors = 0usize;
    let mut max_abs_drift_ms = 0.0f64;
    let mut sum_abs_drift_ms = 0.0f64;
    let mut severe_count = 0usize;
    let mut noticeable_count = 0usize;

    for anchor in &normalized {
        if anchor.locked {
            locked_anchors += 1;
        }
        let expected_frame = (anchor.beat_position.max(0.0) * frames_per_beat).round() as u64;
        let drift_frames = (anchor.sample_frame as i64) - (expected_frame as i64);
        let drift_ms = (drift_frames as f64) * 1000.0 / (sample_rate_hz as f64);
        let abs_drift = drift_ms.abs();
        if abs_drift > max_abs_drift_ms {
            max_abs_drift_ms = abs_drift;
        }
        sum_abs_drift_ms += abs_drift;

        let severity = if abs_drift <= policy.tolerance_ms {
            AnchorDriftSeverity::Locked
        } else if abs_drift <= policy.warning_drift_ms {
            AnchorDriftSeverity::Subtle
        } else if abs_drift <= policy.severe_drift_ms {
            noticeable_count += 1;
            AnchorDriftSeverity::Noticeable
        } else {
            severe_count += 1;
            AnchorDriftSeverity::Severe
        };

        let count = drift_by_severity
            .entry(severity.as_str().to_string())
            .or_insert(0);
        *count += 1;

        entries.push(AnchorDriftEntry {
            anchor_id: anchor.anchor_id,
            expected_frame,
            actual_frame: anchor.sample_frame,
            drift_frames,
            drift_ms,
            severity,
        });
    }

    let mean_abs_drift_ms = if normalized.is_empty() {
        0.0
    } else {
        sum_abs_drift_ms / (normalized.len() as f64)
    };

    let verdict = if severe_count > 0 {
        AlignmentVerdict::ReanchorRequired
    } else if noticeable_count > 0 {
        AlignmentVerdict::SnapRecommended
    } else {
        AlignmentVerdict::Aligned
    };

    Ok(BeatGridAnchorAudit {
        total_anchors: normalized.len(),
        locked_anchors,
        max_abs_drift_ms,
        mean_abs_drift_ms,
        drift_by_severity,
        entries,
        verdict,
    })
}

pub fn snap_frame_to_grid(
    frame: u64,
    markers: &[BeatGridMarker],
    sample_rate_hz: u32,
    policy: &BeatGridAlignmentPolicy,
) -> Result<(u64, Option<i64>, AlignmentVerdict), TempoBeatGridError> {
    validate_alignment_policy(policy)?;
    if sample_rate_hz == 0 || sample_rate_hz > 384_000 {
        return Err(TempoBeatGridError::InvalidSampleRate(sample_rate_hz));
    }
    let Some(nearest) = markers
        .iter()
        .min_by_key(|m| m.sample_frame.abs_diff(frame))
    else {
        return Ok((frame, None, AlignmentVerdict::OutOfBounds));
    };

    let dist_frames = nearest.sample_frame.abs_diff(frame);
    let dist_ms = frames_to_ms(dist_frames, sample_rate_hz);
    if dist_ms <= policy.tolerance_ms {
        let delta = (nearest.sample_frame as f64) - (frame as f64);
        let snapped = ((frame as f64) + delta * policy.snap_strength).round() as u64;
        return Ok((snapped, Some(nearest.beat_index), AlignmentVerdict::Aligned));
    }
    if dist_ms <= policy.severe_drift_ms {
        return Ok((
            nearest.sample_frame,
            Some(nearest.beat_index),
            AlignmentVerdict::SnapRecommended,
        ));
    }
    Ok((
        frame,
        Some(nearest.beat_index),
        AlignmentVerdict::ReanchorRequired,
    ))
}

pub fn build_alignment_plan(
    transients: &[DetectedTransient],
    anchors: &[BeatGridAnchorPoint],
    meter: MeterSignature,
    beat_count: usize,
    config: &TransientDetectionConfig,
    policy: &BeatGridAlignmentPolicy,
) -> Result<BeatGridAlignmentPlan, TempoBeatGridError> {
    validate_detection_config(config)?;
    validate_meter(meter)?;
    validate_alignment_policy(policy)?;

    let normalized = normalize_and_validate_anchors(anchors)?;
    let estimated_tempo = estimate_tempo_from_transients(transients, config)?;
    let markers = build_beat_grid_markers(
        0,
        beat_count,
        meter,
        &normalized,
        estimated_tempo.primary_bpm,
        config.sample_rate_hz,
    )?;
    let audit = audit_anchor_alignment(
        &normalized,
        estimated_tempo.primary_bpm,
        config.sample_rate_hz,
        policy,
    )?;

    let mut used_anchor_ids = BTreeSet::new();
    for marker in &markers {
        if let Some(id) = marker.anchor_id {
            used_anchor_ids.insert(id);
        }
    }

    let fingerprint_fnv1a = compute_plan_fingerprint(
        meter,
        estimated_tempo.primary_bpm,
        &markers,
        &normalized,
        audit.verdict,
    );

    Ok(BeatGridAlignmentPlan {
        meter,
        estimated_tempo,
        markers,
        anchors: normalized,
        audit,
        used_anchor_ids,
        fingerprint_fnv1a,
    })
}

pub fn frames_to_ms(frames: u64, sample_rate_hz: u32) -> f64 {
    if sample_rate_hz == 0 {
        return 0.0;
    }
    (frames as f64) * 1000.0 / (sample_rate_hz as f64)
}

fn fnv1a_push_bytes(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= *byte as u64;
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn compute_plan_fingerprint(
    meter: MeterSignature,
    primary_bpm: f64,
    markers: &[BeatGridMarker],
    anchors: &[BeatGridAnchorPoint],
    verdict: AlignmentVerdict,
) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    fnv1a_push_bytes(&mut hash, &[meter.numerator, meter.denominator]);
    fnv1a_push_bytes(&mut hash, &primary_bpm.to_bits().to_le_bytes());
    fnv1a_push_bytes(&mut hash, &(markers.len() as u64).to_le_bytes());
    for marker in markers {
        fnv1a_push_bytes(&mut hash, &marker.beat_index.to_le_bytes());
        fnv1a_push_bytes(&mut hash, &marker.sample_frame.to_le_bytes());
    }
    fnv1a_push_bytes(&mut hash, &(anchors.len() as u64).to_le_bytes());
    for anchor in anchors {
        fnv1a_push_bytes(&mut hash, &anchor.anchor_id.to_le_bytes());
        fnv1a_push_bytes(&mut hash, &anchor.sample_frame.to_le_bytes());
        fnv1a_push_bytes(&mut hash, &anchor.beat_position.to_bits().to_le_bytes());
    }
    let verdict_code = match verdict {
        AlignmentVerdict::Aligned => 0u8,
        AlignmentVerdict::SnapRecommended => 1u8,
        AlignmentVerdict::ReanchorRequired => 2u8,
        AlignmentVerdict::OutOfBounds => 3u8,
    };
    fnv1a_push_bytes(&mut hash, &[verdict_code]);
    hash
}

#[cfg(test)]
mod tests;
