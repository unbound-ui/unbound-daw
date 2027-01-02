use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIN_SUPPORTED_BPM: f64 = 20.0;
const MAX_SUPPORTED_BPM: f64 = 300.0;
const DEFAULT_TAP_WINDOW_SIZE: usize = 8;
const MIN_TAP_WINDOW_SIZE: usize = 3;
const MAX_TAP_WINDOW_SIZE: usize = 32;
const DEFAULT_TAP_TIMEOUT_MS: f64 = 2500.0;
const DEFAULT_OUTLIER_RATIO_MIN: f64 = 0.55;
const DEFAULT_OUTLIER_RATIO_MAX: f64 = 1.85;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;
const DEFAULT_PPQN: u32 = 960;
const MS_PER_MINUTE: f64 = 60_000.0;
const MIN_SWING_RATIO: f64 = 0.5;
const MAX_SWING_RATIO: f64 = 0.75;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TapTempoBeatGridError {
    InvalidBpmRange,
    InvalidWindowSize(usize),
    InvalidTimeoutMs,
    InvalidOutlierRatioRange,
    InvalidSubdivisionFactor,
    NonMonotonicTimestamp,
    InsufficientTaps { required: usize, actual: usize },
    InvalidSampleRate(u32),
    InvalidPpqn(u32),
    InvalidTimeSignature { numerator: u8, denominator: u8 },
    InvalidSwingRatio,
    NonFiniteParameter,
    InvalidTransientList,
    InvalidTempoValue,
    InvalidToleranceMs,
    InvalidQuantizeStrength,
    InvalidGridRange,
}

impl fmt::Display for TapTempoBeatGridError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBpmRange => {
                write!(
                    f,
                    "测速范围无效：最低速度必须小于最高速度且位于 20 至 300 每分钟拍数之间"
                )
            }
            Self::InvalidWindowSize(size) => {
                write!(
                    f,
                    "滑动中值滤波窗口长度无效（当前为 {}），必须在 3 至 32 之间",
                    size
                )
            }
            Self::InvalidTimeoutMs => {
                write!(f, "打拍超时阈值必须为大于零的有限毫秒数")
            }
            Self::InvalidOutlierRatioRange => {
                write!(
                    f,
                    "离群间隔剔除倍率区间无效：下限须小于 1.0 且上限须大于 1.0"
                )
            }
            Self::InvalidSubdivisionFactor => {
                write!(f, "打拍细分倍率必须为大于零的有限数值")
            }
            Self::NonMonotonicTimestamp => {
                write!(f, "打拍时间戳必须为非负有限数值且严格单调递增")
            }
            Self::InsufficientTaps { required, actual } => {
                write!(
                    f,
                    "有效打拍次数不足：至少需要 {} 次，当前仅有 {} 次",
                    required, actual
                )
            }
            Self::InvalidSampleRate(rate) => {
                write!(
                    f,
                    "采样率超出支持范围（当前为 {} 赫兹，允许 8000 至 384000 赫兹）",
                    rate
                )
            }
            Self::InvalidPpqn(ppqn) => {
                write!(f, "每四分音符刻度数无效（当前为 {}），必须大于零", ppqn)
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(
                    f,
                    "拍号无效（当前为 {}/{}）：分子须大于零且分母须为 1、2、4、8 或 16",
                    numerator, denominator
                )
            }
            Self::InvalidSwingRatio => {
                write!(f, "摇摆比例无效：必须位于 0.50 至 0.75 之间")
            }
            Self::NonFiniteParameter => {
                write!(f, "参数包含非有限数值")
            }
            Self::InvalidTransientList => {
                write!(f, "音频瞬态列表为空或包含无效时间戳与强度")
            }
            Self::InvalidTempoValue => {
                write!(f, "速度数值无效或超出允许区间（20 至 300 每分钟拍数）")
            }
            Self::InvalidToleranceMs => {
                write!(f, "网格吸附容差必须为非负有限毫秒数")
            }
            Self::InvalidQuantizeStrength => {
                write!(f, "量化强度必须位于 0.0 至 1.0 之间")
            }
            Self::InvalidGridRange => {
                write!(f, "节拍网格起止时间范围无效：起始时间不得晚于结束时间")
            }
        }
    }
}

impl std::error::Error for TapTempoBeatGridError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TapStabilityGrade {
    Initial,
    Converging,
    Locked,
    Unstable,
}

impl TapStabilityGrade {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Initial => "初始采样",
            Self::Converging => "收敛中",
            Self::Locked => "稳定锁定",
            Self::Unstable => "节拍抖动",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TapTempoConfig {
    pub window_size: usize,
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub timeout_ms: f64,
    pub outlier_ratio_min: f64,
    pub outlier_ratio_max: f64,
    pub subdivision_factor: f64,
}

impl Default for TapTempoConfig {
    fn default() -> Self {
        Self {
            window_size: DEFAULT_TAP_WINDOW_SIZE,
            min_bpm: MIN_SUPPORTED_BPM,
            max_bpm: MAX_SUPPORTED_BPM,
            timeout_ms: DEFAULT_TAP_TIMEOUT_MS,
            outlier_ratio_min: DEFAULT_OUTLIER_RATIO_MIN,
            outlier_ratio_max: DEFAULT_OUTLIER_RATIO_MAX,
            subdivision_factor: 1.0,
        }
    }
}

impl TapTempoConfig {
    pub fn validate(&self) -> Result<(), TapTempoBeatGridError> {
        if !(MIN_TAP_WINDOW_SIZE..=MAX_TAP_WINDOW_SIZE).contains(&self.window_size) {
            return Err(TapTempoBeatGridError::InvalidWindowSize(self.window_size));
        }
        if !self.min_bpm.is_finite()
            || !self.max_bpm.is_finite()
            || self.min_bpm < MIN_SUPPORTED_BPM
            || self.max_bpm > MAX_SUPPORTED_BPM
            || self.min_bpm >= self.max_bpm
        {
            return Err(TapTempoBeatGridError::InvalidBpmRange);
        }
        if !self.timeout_ms.is_finite() || self.timeout_ms <= 0.0 {
            return Err(TapTempoBeatGridError::InvalidTimeoutMs);
        }
        if !self.outlier_ratio_min.is_finite()
            || !self.outlier_ratio_max.is_finite()
            || self.outlier_ratio_min <= 0.0
            || self.outlier_ratio_min >= 1.0
            || self.outlier_ratio_max <= 1.0
        {
            return Err(TapTempoBeatGridError::InvalidOutlierRatioRange);
        }
        if !self.subdivision_factor.is_finite() || self.subdivision_factor <= 0.0 {
            return Err(TapTempoBeatGridError::InvalidSubdivisionFactor);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TapTempoEstimate {
    pub bpm: f64,
    pub median_ioi_ms: f64,
    pub mad_ms: f64,
    pub jitter_ratio: f64,
    pub accepted_interval_count: usize,
    pub rejected_outlier_count: usize,
    pub confidence: f64,
    pub stability: TapStabilityGrade,
    pub diagnostic_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TapTempoSession {
    config: TapTempoConfig,
    last_tap_ms: Option<f64>,
    tap_count: usize,
    recent_intervals_ms: Vec<f64>,
    rejected_outlier_count: usize,
    reset_count: usize,
}

impl TapTempoSession {
    pub fn new(config: TapTempoConfig) -> Result<Self, TapTempoBeatGridError> {
        config.validate()?;
        Ok(Self {
            config,
            last_tap_ms: None,
            tap_count: 0,
            recent_intervals_ms: Vec::new(),
            rejected_outlier_count: 0,
            reset_count: 0,
        })
    }

    pub fn config(&self) -> TapTempoConfig {
        self.config
    }

    pub fn tap_count(&self) -> usize {
        self.tap_count
    }

    pub fn reset_count(&self) -> usize {
        self.reset_count
    }

    pub fn rejected_outlier_count(&self) -> usize {
        self.rejected_outlier_count
    }

    pub fn window_intervals(&self) -> &[f64] {
        &self.recent_intervals_ms
    }

    pub fn reset(&mut self) {
        self.last_tap_ms = None;
        self.tap_count = 0;
        self.recent_intervals_ms.clear();
        self.rejected_outlier_count = 0;
        self.reset_count += 1;
    }

    pub fn record_tap(
        &mut self,
        timestamp_ms: f64,
    ) -> Result<Option<TapTempoEstimate>, TapTempoBeatGridError> {
        if !timestamp_ms.is_finite() || timestamp_ms < 0.0 {
            return Err(TapTempoBeatGridError::NonMonotonicTimestamp);
        }

        let Some(prev_ms) = self.last_tap_ms else {
            self.last_tap_ms = Some(timestamp_ms);
            self.tap_count = 1;
            return Ok(None);
        };

        if timestamp_ms <= prev_ms {
            return Err(TapTempoBeatGridError::NonMonotonicTimestamp);
        }

        let ioi_ms = timestamp_ms - prev_ms;
        if ioi_ms > self.config.timeout_ms {
            self.reset();
            self.last_tap_ms = Some(timestamp_ms);
            self.tap_count = 1;
            return Ok(None);
        }

        self.last_tap_ms = Some(timestamp_ms);
        self.tap_count += 1;

        if self.recent_intervals_ms.len() >= MIN_TAP_WINDOW_SIZE {
            let current_median = compute_median(&self.recent_intervals_ms);
            let min_allowed = current_median * self.config.outlier_ratio_min;
            let max_allowed = current_median * self.config.outlier_ratio_max;
            if ioi_ms < min_allowed || ioi_ms > max_allowed {
                self.rejected_outlier_count += 1;
                return self.current_estimate().map(Some);
            }
        }

        self.recent_intervals_ms.push(ioi_ms);
        if self.recent_intervals_ms.len() > self.config.window_size {
            self.recent_intervals_ms.remove(0);
        }

        self.current_estimate().map(Some)
    }

    pub fn current_estimate(&self) -> Result<TapTempoEstimate, TapTempoBeatGridError> {
        if self.recent_intervals_ms.is_empty() {
            return Err(TapTempoBeatGridError::InsufficientTaps {
                required: 2,
                actual: self.tap_count,
            });
        }

        let median_ioi_ms = compute_median(&self.recent_intervals_ms);
        let deviations: Vec<f64> = self
            .recent_intervals_ms
            .iter()
            .map(|value| (value - median_ioi_ms).abs())
            .collect();
        let mad_ms = compute_median(&deviations);
        let jitter_ratio = if median_ioi_ms > 0.0 {
            mad_ms / median_ioi_ms
        } else {
            1.0
        };

        let raw_bpm = (MS_PER_MINUTE / median_ioi_ms) / self.config.subdivision_factor;
        let bpm = raw_bpm.clamp(self.config.min_bpm, self.config.max_bpm);
        let accepted = self.recent_intervals_ms.len();

        let stability = if accepted < MIN_TAP_WINDOW_SIZE {
            TapStabilityGrade::Initial
        } else if jitter_ratio <= 0.035 && accepted >= 4 {
            TapStabilityGrade::Locked
        } else if jitter_ratio <= 0.09 {
            TapStabilityGrade::Converging
        } else {
            TapStabilityGrade::Unstable
        };

        let sample_factor = (accepted as f64 / self.config.window_size as f64).clamp(0.25, 1.0);
        let jitter_factor = (1.0 - jitter_ratio * 6.0).clamp(0.05, 1.0);
        let confidence = (sample_factor * 0.45 + jitter_factor * 0.55).clamp(0.0, 1.0);

        let diagnostic_zh = format!(
            "手动打拍测速 {:.2} 每分钟拍数，中位间隔 {:.2} 毫秒，中位绝对偏差 {:.2} 毫秒，状态：{}（有效间隔 {} 个，剔除离群 {} 次）",
            bpm,
            median_ioi_ms,
            mad_ms,
            stability.label_zh(),
            accepted,
            self.rejected_outlier_count
        );

        Ok(TapTempoEstimate {
            bpm,
            median_ioi_ms,
            mad_ms,
            jitter_ratio,
            accepted_interval_count: accepted,
            rejected_outlier_count: self.rejected_outlier_count,
            confidence,
            stability,
            diagnostic_zh,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AudioTransient {
    pub id: u64,
    pub time_ms: f64,
    pub strength: f64,
    pub is_downbeat_hint: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BpmDetectionConfig {
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub preferred_center_bpm: f64,
    pub min_transient_strength: f64,
    pub histogram_bin_bpm: f64,
}

impl Default for BpmDetectionConfig {
    fn default() -> Self {
        Self {
            min_bpm: 60.0,
            max_bpm: 200.0,
            preferred_center_bpm: 120.0,
            min_transient_strength: 0.15,
            histogram_bin_bpm: 0.5,
        }
    }
}

impl BpmDetectionConfig {
    pub fn validate(&self) -> Result<(), TapTempoBeatGridError> {
        if !self.min_bpm.is_finite()
            || !self.max_bpm.is_finite()
            || self.min_bpm < MIN_SUPPORTED_BPM
            || self.max_bpm > MAX_SUPPORTED_BPM
            || self.min_bpm >= self.max_bpm
        {
            return Err(TapTempoBeatGridError::InvalidBpmRange);
        }
        if !self.preferred_center_bpm.is_finite()
            || self.preferred_center_bpm < self.min_bpm
            || self.preferred_center_bpm > self.max_bpm
        {
            return Err(TapTempoBeatGridError::InvalidTempoValue);
        }
        if !self.min_transient_strength.is_finite()
            || !(0.0..=1.0).contains(&self.min_transient_strength)
            || !self.histogram_bin_bpm.is_finite()
            || self.histogram_bin_bpm <= 0.0
        {
            return Err(TapTempoBeatGridError::NonFiniteParameter);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BpmCandidate {
    pub bpm: f64,
    pub score: f64,
    pub support_pairs: usize,
    pub phase_offset_ms: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BpmDetectionReport {
    pub detected_bpm: f64,
    pub raw_median_bpm: f64,
    pub phase_offset_ms: f64,
    pub confidence: f64,
    pub used_transient_count: usize,
    pub octave_adjusted: bool,
    pub candidates: Vec<BpmCandidate>,
    pub diagnostic_zh: String,
}

pub fn detect_bpm_from_transients(
    transients: &[AudioTransient],
    config: &BpmDetectionConfig,
) -> Result<BpmDetectionReport, TapTempoBeatGridError> {
    config.validate()?;
    if transients.is_empty() {
        return Err(TapTempoBeatGridError::InvalidTransientList);
    }

    let mut filtered = Vec::new();
    for item in transients {
        if !item.time_ms.is_finite()
            || item.time_ms < 0.0
            || !item.strength.is_finite()
            || !(0.0..=1.0).contains(&item.strength)
        {
            return Err(TapTempoBeatGridError::InvalidTransientList);
        }
        if item.strength >= config.min_transient_strength {
            filtered.push(*item);
        }
    }

    if filtered.len() < 2 {
        return Err(TapTempoBeatGridError::InsufficientTaps {
            required: 2,
            actual: filtered.len(),
        });
    }

    filtered.sort_by(|a, b| {
        a.time_ms
            .total_cmp(&b.time_ms)
            .then_with(|| a.id.cmp(&b.id))
    });

    let mut direct_intervals = Vec::new();
    let mut histogram: BTreeMap<i64, (f64, usize, f64)> = BTreeMap::new();

    for i in 0..filtered.len() {
        let max_j = (i + 4).min(filtered.len());
        for j in (i + 1)..max_j {
            let dt = filtered[j].time_ms - filtered[i].time_ms;
            if dt <= 1.0 {
                continue;
            }
            if j == i + 1 {
                direct_intervals.push(dt);
            }
            let base_bpm = MS_PER_MINUTE / dt;
            let pair_weight =
                (filtered[i].strength * filtered[j].strength).sqrt() / ((j - i) as f64);

            for harmonic in [0.5_f64, 1.0_f64, 2.0_f64] {
                let candidate_bpm = base_bpm * harmonic;
                if candidate_bpm < config.min_bpm || candidate_bpm > config.max_bpm {
                    continue;
                }
                let bin_key = (candidate_bpm / config.histogram_bin_bpm).round() as i64;
                let center_ratio = (candidate_bpm / config.preferred_center_bpm).ln().abs();
                let center_bias = (-center_ratio * center_ratio * 1.35).exp();
                let harmonic_weight = if (harmonic - 1.0).abs() < 1e-9 {
                    1.0
                } else {
                    0.78
                };
                let vote = pair_weight * harmonic_weight * (0.45 + 0.55 * center_bias);
                let entry = histogram.entry(bin_key).or_insert((0.0, 0, 0.0));
                entry.0 += vote;
                entry.1 += 1;
                entry.2 += candidate_bpm * vote;
            }
        }
    }

    if histogram.is_empty() || direct_intervals.is_empty() {
        return Err(TapTempoBeatGridError::InvalidTransientList);
    }

    let raw_median_ioi = compute_median(&direct_intervals);
    let raw_median_bpm =
        (MS_PER_MINUTE / raw_median_ioi).clamp(MIN_SUPPORTED_BPM, MAX_SUPPORTED_BPM);

    let mut total_score = 0.0;
    let mut candidates = Vec::new();
    for (_bin, (score, pairs, weighted_bpm_sum)) in histogram {
        total_score += score;
        let refined_bpm = (weighted_bpm_sum / score).clamp(config.min_bpm, config.max_bpm);
        let phase_offset_ms = estimate_phase_offset_ms(&filtered, refined_bpm);
        candidates.push(BpmCandidate {
            bpm: refined_bpm,
            score,
            support_pairs: pairs,
            phase_offset_ms,
        });
    }

    candidates.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| a.bpm.total_cmp(&b.bpm))
    });
    candidates.truncate(5);

    let best = &candidates[0];
    let detected_bpm = best.bpm;
    let phase_offset_ms = best.phase_offset_ms;
    let octave_adjusted = ((detected_bpm / raw_median_bpm) - 1.0).abs() > 0.25;
    let dominance = if total_score > 0.0 {
        (best.score / total_score).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let alignment_fit = compute_phase_alignment_fit(&filtered, detected_bpm, phase_offset_ms);
    let confidence = (dominance * 0.45 + alignment_fit * 0.55).clamp(0.0, 1.0);

    let octave_label = if octave_adjusted {
        "已执行倍速折返校正"
    } else {
        "基频直出"
    };
    let diagnostic_zh = format!(
        "音频瞬态测速 {:.2} 每分钟拍数（原始中位 {:.2}，{}），相位偏移 {:.2} 毫秒，有效瞬态 {} 个，置信度 {:.0}%",
        detected_bpm,
        raw_median_bpm,
        octave_label,
        phase_offset_ms,
        filtered.len(),
        confidence * 100.0
    );

    Ok(BpmDetectionReport {
        detected_bpm,
        raw_median_bpm,
        phase_offset_ms,
        confidence,
        used_transient_count: filtered.len(),
        octave_adjusted,
        candidates,
        diagnostic_zh,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl Default for TimeSignature {
    fn default() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }
}

impl TimeSignature {
    pub fn validate(&self) -> Result<(), TapTempoBeatGridError> {
        let valid_denom = matches!(self.denominator, 1 | 2 | 4 | 8 | 16);
        if self.numerator == 0 || !valid_denom {
            return Err(TapTempoBeatGridError::InvalidTimeSignature {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        Ok(())
    }

    pub fn quarter_notes_per_bar(&self) -> f64 {
        f64::from(self.numerator) * (4.0 / f64::from(self.denominator))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BeatGridDivision {
    Bar,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    TripletEighth,
}

impl BeatGridDivision {
    pub fn quarter_notes_per_step(&self, signature: TimeSignature) -> f64 {
        match self {
            Self::Bar => signature.quarter_notes_per_bar(),
            Self::Half => 2.0,
            Self::Quarter => 1.0,
            Self::Eighth => 0.5,
            Self::Sixteenth => 0.25,
            Self::TripletEighth => 1.0 / 3.0,
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Bar => "小节网格",
            Self::Half => "二分音符网格",
            Self::Quarter => "四分音符网格",
            Self::Eighth => "八分音符网格",
            Self::Sixteenth => "十六分音符网格",
            Self::TripletEighth => "八分三连音网格",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GridAlignmentPolicy {
    NearestGridLine,
    PullWithinTolerance,
    DownbeatPriority,
}

impl GridAlignmentPolicy {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::NearestGridLine => "最近网格线吸附",
            Self::PullWithinTolerance => "容差区间内牵引吸附",
            Self::DownbeatPriority => "强拍优先对齐",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeatGridSpec {
    pub bpm: f64,
    pub time_signature: TimeSignature,
    pub origin_offset_ms: f64,
    pub sample_rate_hz: u32,
    pub ppqn: u32,
    pub swing_ratio: f64,
}

impl Default for BeatGridSpec {
    fn default() -> Self {
        Self {
            bpm: 120.0,
            time_signature: TimeSignature::default(),
            origin_offset_ms: 0.0,
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            ppqn: DEFAULT_PPQN,
            swing_ratio: 0.5,
        }
    }
}

impl BeatGridSpec {
    pub fn validate(&self) -> Result<(), TapTempoBeatGridError> {
        if !self.bpm.is_finite() || !(MIN_SUPPORTED_BPM..=MAX_SUPPORTED_BPM).contains(&self.bpm) {
            return Err(TapTempoBeatGridError::InvalidTempoValue);
        }
        self.time_signature.validate()?;
        if !self.origin_offset_ms.is_finite() {
            return Err(TapTempoBeatGridError::NonFiniteParameter);
        }
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(TapTempoBeatGridError::InvalidSampleRate(
                self.sample_rate_hz,
            ));
        }
        if self.ppqn == 0 {
            return Err(TapTempoBeatGridError::InvalidPpqn(self.ppqn));
        }
        if !self.swing_ratio.is_finite()
            || !(MIN_SWING_RATIO..=MAX_SWING_RATIO).contains(&self.swing_ratio)
        {
            return Err(TapTempoBeatGridError::InvalidSwingRatio);
        }
        Ok(())
    }

    pub fn quarter_note_ms(&self) -> f64 {
        MS_PER_MINUTE / self.bpm
    }

    pub fn bar_duration_ms(&self) -> f64 {
        self.quarter_note_ms() * self.time_signature.quarter_notes_per_bar()
    }

    pub fn ms_to_sample_frame(&self, time_ms: f64) -> u64 {
        if !time_ms.is_finite() || time_ms <= 0.0 {
            return 0;
        }
        ((time_ms / 1000.0) * f64::from(self.sample_rate_hz)).round() as u64
    }

    pub fn ms_to_ticks(&self, time_ms: f64) -> i64 {
        let rel_ms = time_ms - self.origin_offset_ms;
        let beats = rel_ms / self.quarter_note_ms();
        (beats * f64::from(self.ppqn)).round() as i64
    }

    pub fn ticks_to_ms(&self, ticks: i64) -> f64 {
        let beats = ticks as f64 / f64::from(self.ppqn);
        self.origin_offset_ms + beats * self.quarter_note_ms()
    }

    pub fn step_time_ms(&self, step_index: i64, division: BeatGridDivision) -> f64 {
        let step_q = division.quarter_notes_per_step(self.time_signature);
        let step_ms = self.quarter_note_ms() * step_q;
        let base_ms = self.origin_offset_ms + (step_index as f64) * step_ms;
        let apply_swing = matches!(
            division,
            BeatGridDivision::Eighth | BeatGridDivision::Sixteenth
        ) && step_index.rem_euclid(2) == 1
            && (self.swing_ratio - 0.5).abs() > 1e-9;
        if apply_swing {
            base_ms + step_ms * (2.0 * self.swing_ratio - 1.0)
        } else {
            base_ms
        }
    }

    pub fn build_grid_lines(
        &self,
        start_ms: f64,
        end_ms: f64,
        division: BeatGridDivision,
    ) -> Result<Vec<BeatGridLine>, TapTempoBeatGridError> {
        self.validate()?;
        if !start_ms.is_finite() || !end_ms.is_finite() || start_ms > end_ms {
            return Err(TapTempoBeatGridError::InvalidGridRange);
        }

        let step_q = division.quarter_notes_per_step(self.time_signature);
        let step_ms = self.quarter_note_ms() * step_q;
        let first_idx = ((start_ms - self.origin_offset_ms) / step_ms).floor() as i64 - 1;
        let last_idx = ((end_ms - self.origin_offset_ms) / step_ms).ceil() as i64 + 1;
        let bar_ms = self.bar_duration_ms();
        let beat_ms = self.quarter_note_ms() * (4.0 / f64::from(self.time_signature.denominator));

        let mut lines = Vec::new();
        for step_index in first_idx..=last_idx {
            let time_ms = self.step_time_ms(step_index, division);
            if time_ms + 1e-6 < start_ms || time_ms - 1e-6 > end_ms {
                continue;
            }
            let rel_ms = time_ms - self.origin_offset_ms;
            let bar_zero = (rel_ms / bar_ms + 1e-9).floor() as i64;
            let pos_in_bar_ms = rel_ms - (bar_zero as f64) * bar_ms;
            let beat_zero = (pos_in_bar_ms / beat_ms + 1e-9).floor().max(0.0) as u8;
            let beat_in_bar = (beat_zero % self.time_signature.numerator) + 1;
            let is_downbeat = pos_in_bar_ms.abs() < 1e-4;
            lines.push(BeatGridLine {
                step_index,
                bar_index: bar_zero + 1,
                beat_in_bar,
                time_ms,
                tick: self.ms_to_ticks(time_ms),
                sample_frame: self.ms_to_sample_frame(time_ms),
                is_downbeat,
            });
        }
        Ok(lines)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeatGridLine {
    pub step_index: i64,
    pub bar_index: i64,
    pub beat_in_bar: u8,
    pub time_ms: f64,
    pub tick: i64,
    pub sample_frame: u64,
    pub is_downbeat: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeatGridAlignmentConfig {
    pub division: BeatGridDivision,
    pub policy: GridAlignmentPolicy,
    pub tolerance_ms: f64,
    pub quantize_strength: f64,
    pub min_transient_strength: f64,
}

impl Default for BeatGridAlignmentConfig {
    fn default() -> Self {
        Self {
            division: BeatGridDivision::Quarter,
            policy: GridAlignmentPolicy::PullWithinTolerance,
            tolerance_ms: 45.0,
            quantize_strength: 1.0,
            min_transient_strength: 0.1,
        }
    }
}

impl BeatGridAlignmentConfig {
    pub fn validate(&self) -> Result<(), TapTempoBeatGridError> {
        if !self.tolerance_ms.is_finite() || self.tolerance_ms < 0.0 {
            return Err(TapTempoBeatGridError::InvalidToleranceMs);
        }
        if !self.quantize_strength.is_finite() || !(0.0..=1.0).contains(&self.quantize_strength) {
            return Err(TapTempoBeatGridError::InvalidQuantizeStrength);
        }
        if !self.min_transient_strength.is_finite()
            || !(0.0..=1.0).contains(&self.min_transient_strength)
        {
            return Err(TapTempoBeatGridError::NonFiniteParameter);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransientAlignmentItem {
    pub transient_id: u64,
    pub original_time_ms: f64,
    pub target_grid_time_ms: f64,
    pub aligned_time_ms: f64,
    pub error_before_ms: f64,
    pub error_after_ms: f64,
    pub target_step_index: i64,
    pub target_bar_index: i64,
    pub snapped: bool,
    pub warp_ratio: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeatGridAlignmentPlan {
    pub spec: BeatGridSpec,
    pub items: Vec<TransientAlignmentItem>,
    pub snapped_count: usize,
    pub unaligned_count: usize,
    pub mean_abs_error_before_ms: f64,
    pub mean_abs_error_after_ms: f64,
    pub max_abs_error_before_ms: f64,
    pub max_abs_error_after_ms: f64,
    pub alignment_score: f64,
    pub by_bar_counts: BTreeMap<i64, usize>,
    pub snapped_transient_ids: BTreeSet<u64>,
    pub diagnostic_zh: String,
}

pub fn align_transients_to_beat_grid(
    spec: &BeatGridSpec,
    transients: &[AudioTransient],
    config: &BeatGridAlignmentConfig,
) -> Result<BeatGridAlignmentPlan, TapTempoBeatGridError> {
    spec.validate()?;
    config.validate()?;
    if transients.is_empty() {
        return Err(TapTempoBeatGridError::InvalidTransientList);
    }

    let mut filtered = Vec::new();
    for item in transients {
        if !item.time_ms.is_finite()
            || item.time_ms < 0.0
            || !item.strength.is_finite()
            || !(0.0..=1.0).contains(&item.strength)
        {
            return Err(TapTempoBeatGridError::InvalidTransientList);
        }
        if item.strength >= config.min_transient_strength {
            filtered.push(*item);
        }
    }

    if filtered.is_empty() {
        return Err(TapTempoBeatGridError::InvalidTransientList);
    }

    filtered.sort_by(|a, b| {
        a.time_ms
            .total_cmp(&b.time_ms)
            .then_with(|| a.id.cmp(&b.id))
    });

    let step_q = config.division.quarter_notes_per_step(spec.time_signature);
    let step_ms = spec.quarter_note_ms() * step_q;
    let bar_ms = spec.bar_duration_ms();

    let mut items = Vec::with_capacity(filtered.len());
    let mut by_bar_counts: BTreeMap<i64, usize> = BTreeMap::new();
    let mut snapped_transient_ids: BTreeSet<u64> = BTreeSet::new();

    let mut snapped_count = 0usize;
    let mut unaligned_count = 0usize;
    let mut sum_abs_before = 0.0;
    let mut sum_abs_after = 0.0;
    let mut max_abs_before = 0.0_f64;
    let mut max_abs_after = 0.0_f64;

    let mut prev_orig: Option<f64> = None;
    let mut prev_aligned: Option<f64> = None;

    for tr in &filtered {
        let effective_division = if matches!(config.policy, GridAlignmentPolicy::DownbeatPriority)
            && tr.is_downbeat_hint
        {
            BeatGridDivision::Bar
        } else {
            config.division
        };

        let eff_step_ms =
            spec.quarter_note_ms() * effective_division.quarter_notes_per_step(spec.time_signature);
        let approx_idx = ((tr.time_ms - spec.origin_offset_ms) / eff_step_ms).round() as i64;

        let mut best_step = approx_idx;
        let mut best_grid_ms = spec.step_time_ms(approx_idx, effective_division);
        let mut best_err = (tr.time_ms - best_grid_ms).abs();

        for offset in [-1_i64, 1_i64] {
            let cand_step = approx_idx + offset;
            let cand_ms = spec.step_time_ms(cand_step, effective_division);
            let cand_err = (tr.time_ms - cand_ms).abs();
            if cand_err < best_err {
                best_err = cand_err;
                best_step = cand_step;
                best_grid_ms = cand_ms;
            }
        }

        let error_before_ms = tr.time_ms - best_grid_ms;
        let should_snap = match config.policy {
            GridAlignmentPolicy::NearestGridLine => true,
            GridAlignmentPolicy::PullWithinTolerance => {
                error_before_ms.abs() <= config.tolerance_ms
            }
            GridAlignmentPolicy::DownbeatPriority => {
                tr.is_downbeat_hint || error_before_ms.abs() <= config.tolerance_ms
            }
        };

        let aligned_time_ms = if should_snap {
            snapped_count += 1;
            snapped_transient_ids.insert(tr.id);
            tr.time_ms + (best_grid_ms - tr.time_ms) * config.quantize_strength
        } else {
            unaligned_count += 1;
            tr.time_ms
        };

        let error_after_ms = aligned_time_ms - best_grid_ms;
        let rel_ms = best_grid_ms - spec.origin_offset_ms;
        let target_bar_index = (rel_ms / bar_ms + 1e-9).floor() as i64 + 1;
        *by_bar_counts.entry(target_bar_index).or_insert(0) += 1;

        let warp_ratio = match (prev_orig, prev_aligned) {
            (Some(po), Some(pa)) => {
                let orig_span = tr.time_ms - po;
                let aligned_span = aligned_time_ms - pa;
                if orig_span > 1e-6 && aligned_span > 1e-6 {
                    aligned_span / orig_span
                } else {
                    1.0
                }
            }
            _ => 1.0,
        };
        prev_orig = Some(tr.time_ms);
        prev_aligned = Some(aligned_time_ms);

        sum_abs_before += error_before_ms.abs();
        sum_abs_after += error_after_ms.abs();
        max_abs_before = max_abs_before.max(error_before_ms.abs());
        max_abs_after = max_abs_after.max(error_after_ms.abs());

        items.push(TransientAlignmentItem {
            transient_id: tr.id,
            original_time_ms: tr.time_ms,
            target_grid_time_ms: best_grid_ms,
            aligned_time_ms,
            error_before_ms,
            error_after_ms,
            target_step_index: best_step,
            target_bar_index,
            snapped: should_snap,
            warp_ratio,
        });
    }

    let count = items.len() as f64;
    let mean_abs_error_before_ms = sum_abs_before / count;
    let mean_abs_error_after_ms = sum_abs_after / count;
    let half_step_ms = (step_ms * 0.5).max(1.0);
    let alignment_score = (1.0 - (mean_abs_error_after_ms / half_step_ms)).clamp(0.0, 1.0);

    let diagnostic_zh = format!(
        "节拍网格对齐完成（{}，{}）：已吸附 {} 个瞬态，未吸附 {} 个，平均绝对偏差由 {:.2} 毫秒降至 {:.2} 毫秒，对齐评分 {:.0}%",
        config.division.label_zh(),
        config.policy.label_zh(),
        snapped_count,
        unaligned_count,
        mean_abs_error_before_ms,
        mean_abs_error_after_ms,
        alignment_score * 100.0
    );

    Ok(BeatGridAlignmentPlan {
        spec: *spec,
        items,
        snapped_count,
        unaligned_count,
        mean_abs_error_before_ms,
        mean_abs_error_after_ms,
        max_abs_error_before_ms: max_abs_before,
        max_abs_error_after_ms: max_abs_after,
        alignment_score,
        by_bar_counts,
        snapped_transient_ids,
        diagnostic_zh,
    })
}

pub fn fuse_tap_and_transient_grid(
    tap_estimate: &TapTempoEstimate,
    detection: &BpmDetectionReport,
    time_signature: TimeSignature,
    sample_rate_hz: u32,
    ppqn: u32,
) -> Result<BeatGridSpec, TapTempoBeatGridError> {
    if !tap_estimate.bpm.is_finite()
        || !detection.detected_bpm.is_finite()
        || !tap_estimate.confidence.is_finite()
        || !detection.confidence.is_finite()
        || !detection.phase_offset_ms.is_finite()
    {
        return Err(TapTempoBeatGridError::NonFiniteParameter);
    }

    let mut aligned_audio_bpm = detection.detected_bpm;
    for factor in [0.5_f64, 1.0_f64, 2.0_f64] {
        let candidate = detection.detected_bpm * factor;
        if (MIN_SUPPORTED_BPM..=MAX_SUPPORTED_BPM).contains(&candidate)
            && (candidate - tap_estimate.bpm).abs() < (aligned_audio_bpm - tap_estimate.bpm).abs()
        {
            aligned_audio_bpm = candidate;
        }
    }

    let w_tap = tap_estimate.confidence.max(0.1);
    let w_audio = detection.confidence.max(0.1);
    let fused_bpm = ((tap_estimate.bpm * w_tap + aligned_audio_bpm * w_audio) / (w_tap + w_audio))
        .clamp(MIN_SUPPORTED_BPM, MAX_SUPPORTED_BPM);

    let spec = BeatGridSpec {
        bpm: fused_bpm,
        time_signature,
        origin_offset_ms: detection.phase_offset_ms,
        sample_rate_hz,
        ppqn,
        swing_ratio: 0.5,
    };
    spec.validate()?;
    Ok(spec)
}

fn compute_median(values: &[f64]) -> f64 {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let len = sorted.len();
    if len % 2 == 1 {
        sorted[len / 2]
    } else {
        (sorted[len / 2 - 1] + sorted[len / 2]) * 0.5
    }
}

fn estimate_phase_offset_ms(transients: &[AudioTransient], bpm: f64) -> f64 {
    let period = MS_PER_MINUTE / bpm;
    let tau = std::f64::consts::TAU;
    let mut sin_sum = 0.0;
    let mut cos_sum = 0.0;
    for tr in transients {
        let weight = if tr.is_downbeat_hint {
            tr.strength * 2.0
        } else {
            tr.strength
        };
        let angle = (tr.time_ms.rem_euclid(period) / period) * tau;
        sin_sum += weight * angle.sin();
        cos_sum += weight * angle.cos();
    }
    let mut mean_angle = sin_sum.atan2(cos_sum);
    if mean_angle < 0.0 {
        mean_angle += tau;
    }
    (mean_angle / tau) * period
}

fn compute_phase_alignment_fit(
    transients: &[AudioTransient],
    bpm: f64,
    phase_offset_ms: f64,
) -> f64 {
    let period = MS_PER_MINUTE / bpm;
    let half_period = (period * 0.5).max(1.0);
    let mut weighted_err = 0.0;
    let mut weight_sum = 0.0;
    for tr in transients {
        let rel = (tr.time_ms - phase_offset_ms).rem_euclid(period);
        let dist = rel.min(period - rel);
        weighted_err += dist * tr.strength;
        weight_sum += tr.strength;
    }
    if weight_sum <= 0.0 {
        return 0.0;
    }
    let mean_dist = weighted_err / weight_sum;
    (1.0 - mean_dist / half_period).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests;
