use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_STRETCH_RATIO: f64 = 0.25;
const MAX_STRETCH_RATIO: f64 = 4.0;
const SAFE_FORMANT_MIN_RATIO: f64 = 0.5;
const SAFE_FORMANT_MAX_RATIO: f64 = 2.0;
const MIN_PITCH_SHIFT_ST: f64 = -24.0;
const MAX_PITCH_SHIFT_ST: f64 = 24.0;
const MIN_FORMANT_SHIFT_ST: f64 = -12.0;
const MAX_FORMANT_SHIFT_ST: f64 = 12.0;
const MIN_CLIP_DURATION_MS: f64 = 20.0;
const MAX_FORMANT_SMOOTHING_MS: f64 = 200.0;
const MAX_WINDOW_MS: f64 = 500.0;
const MAX_NYQUIST_RATIO: f64 = 0.49;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MaterialCategory {
    SoloVocal,
    Dialogue,
    Choir,
    Percussion,
    AcousticGuitar,
    SustainedPad,
    FullMix,
    Bass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StretchAlgorithm {
    PhaseVocoder,
    Wsola,
    ElastiqueFormant,
    TransientSlice,
    SpectralHybrid,
    Bypass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FormantPreserveMode {
    Disabled,
    StrictLock,
    AdaptiveShift,
    VocalWeighted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TransientProtectMode {
    Off,
    SoftBlend,
    HardPin,
    AdaptiveWindow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum QualityTier {
    Draft,
    Balanced,
    Studio,
    OfflineMaster,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FallbackReason {
    RatioOutOfRange,
    PitchShiftConflict,
    CpuBudgetExceeded,
    ClipTooShort,
    AlgorithmUnsupported,
    SampleRateMismatch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SeverityLevel {
    Info,
    Warning,
    Critical,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FormantBandSpec {
    pub low_hz: f64,
    pub high_hz: f64,
    pub weight: f64,
}

impl FormantBandSpec {
    pub fn new(low_hz: f64, high_hz: f64, weight: f64) -> Self {
        Self {
            low_hz,
            high_hz,
            weight,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FormantPreservePolicy {
    pub mode: FormantPreserveMode,
    pub shift_semitones: f64,
    pub blend_ratio: f64,
    pub preserve_bands: Vec<FormantBandSpec>,
    pub min_pitch_hz: f64,
    pub max_pitch_hz: f64,
    pub smoothing_ms: f64,
}

impl FormantPreservePolicy {
    pub fn disabled() -> Self {
        Self {
            mode: FormantPreserveMode::Disabled,
            shift_semitones: 0.0,
            blend_ratio: 0.0,
            preserve_bands: Vec::new(),
            min_pitch_hz: 60.0,
            max_pitch_hz: 1_200.0,
            smoothing_ms: 15.0,
        }
    }

    pub fn vocal_default() -> Self {
        Self {
            mode: FormantPreserveMode::VocalWeighted,
            shift_semitones: 0.0,
            blend_ratio: 0.85,
            preserve_bands: vec![
                FormantBandSpec::new(250.0, 900.0, 1.0),
                FormantBandSpec::new(900.0, 2_800.0, 1.2),
                FormantBandSpec::new(2_800.0, 4_200.0, 0.7),
            ],
            min_pitch_hz: 70.0,
            max_pitch_hz: 1_100.0,
            smoothing_ms: 18.0,
        }
    }

    pub fn strict_lock_default() -> Self {
        Self {
            mode: FormantPreserveMode::StrictLock,
            shift_semitones: 0.0,
            blend_ratio: 1.0,
            preserve_bands: vec![
                FormantBandSpec::new(200.0, 1_000.0, 1.0),
                FormantBandSpec::new(1_000.0, 3_600.0, 1.0),
            ],
            min_pitch_hz: 65.0,
            max_pitch_hz: 1_000.0,
            smoothing_ms: 12.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransientMarker {
    pub id: u64,
    pub sample_offset: u64,
    pub strength: f64,
    pub attack_ms: f64,
    pub decay_ms: f64,
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransientProtectPolicy {
    pub mode: TransientProtectMode,
    pub sensitivity: f64,
    pub pre_attack_ms: f64,
    pub post_release_ms: f64,
    pub min_interval_ms: f64,
    pub crossfade_ms: f64,
    pub preserve_locked_only: bool,
}

impl TransientProtectPolicy {
    pub fn off() -> Self {
        Self {
            mode: TransientProtectMode::Off,
            sensitivity: 0.0,
            pre_attack_ms: 0.0,
            post_release_ms: 0.0,
            min_interval_ms: 20.0,
            crossfade_ms: 2.0,
            preserve_locked_only: false,
        }
    }

    pub fn percussion_default() -> Self {
        Self {
            mode: TransientProtectMode::HardPin,
            sensitivity: 0.35,
            pre_attack_ms: 2.0,
            post_release_ms: 18.0,
            min_interval_ms: 25.0,
            crossfade_ms: 3.0,
            preserve_locked_only: false,
        }
    }

    pub fn adaptive_default() -> Self {
        Self {
            mode: TransientProtectMode::AdaptiveWindow,
            sensitivity: 0.5,
            pre_attack_ms: 3.0,
            post_release_ms: 14.0,
            min_interval_ms: 30.0,
            crossfade_ms: 4.0,
            preserve_locked_only: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClipStretchRequest {
    pub clip_id: u64,
    pub material: MaterialCategory,
    pub sample_rate_hz: u32,
    pub source_duration_ms: f64,
    pub stretch_ratio: f64,
    pub pitch_shift_semitones: f64,
    pub quality_tier: QualityTier,
    pub cpu_budget_ms: f64,
    pub formant: FormantPreservePolicy,
    pub transient: TransientProtectPolicy,
    pub markers: Vec<TransientMarker>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProtectedWindow {
    pub marker_id: u64,
    pub start_sample: u64,
    pub end_sample: u64,
    pub crossfade_samples: u64,
    pub source_strength: f64,
    pub merged_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiagnosticEntry {
    pub code: String,
    pub severity: SeverityLevel,
    pub message: String,
}

impl DiagnosticEntry {
    fn new(code: &str, severity: SeverityLevel, message: impl Into<String>) -> Self {
        Self {
            code: code.to_string(),
            severity,
            message: message.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StretchExecutionPlan {
    pub clip_id: u64,
    pub material: MaterialCategory,
    pub selected_algorithm: StretchAlgorithm,
    pub effective_formant_mode: FormantPreserveMode,
    pub effective_formant_shift_st: f64,
    pub effective_transient_mode: TransientProtectMode,
    pub effective_stretch_ratio: f64,
    pub target_duration_ms: f64,
    pub estimated_latency_ms: f64,
    pub estimated_cpu_ms: f64,
    pub fallback_reasons: BTreeSet<FallbackReason>,
    pub protected_windows: Vec<ProtectedWindow>,
    pub diagnostics: Vec<DiagnosticEntry>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MaterialDefaultProfile {
    pub material: MaterialCategory,
    pub preferred_algorithm: StretchAlgorithm,
    pub formant_policy: FormantPreservePolicy,
    pub transient_policy: TransientProtectPolicy,
    pub max_safe_ratio: f64,
    pub min_safe_ratio: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicyAuditReport {
    pub total_plans: usize,
    pub total_protected_windows: usize,
    pub algorithm_counts: BTreeMap<StretchAlgorithm, usize>,
    pub fallback_counts: BTreeMap<FallbackReason, usize>,
    pub severity_counts: BTreeMap<SeverityLevel, usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum StretchPolicyError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidDuration {
        duration_ms: f64,
    },
    InvalidStretchRatio {
        ratio: f64,
    },
    InvalidPitchShift {
        semitones: f64,
    },
    InvalidCpuBudget {
        budget_ms: f64,
    },
    InvalidFormantShift {
        semitones: f64,
    },
    InvalidFormantBlend {
        blend_ratio: f64,
    },
    InvalidPitchRange {
        min_pitch_hz: f64,
        max_pitch_hz: f64,
    },
    InvalidFormantSmoothing {
        smoothing_ms: f64,
    },
    InvalidFormantBand {
        index: usize,
        low_hz: f64,
        high_hz: f64,
        weight: f64,
    },
    InvalidTransientParameter {
        field: String,
        value: f64,
    },
    DuplicateMarkerId {
        marker_id: u64,
    },
    MarkerOutOfBounds {
        marker_id: u64,
        sample_offset: u64,
        total_samples: u64,
    },
    InvalidMarkerStrength {
        marker_id: u64,
        strength: f64,
    },
    PlanNotFound {
        clip_id: u64,
    },
}

impl fmt::Display for StretchPolicyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率超出允许范围：{sample_rate_hz} Hz（需在 {MIN_SAMPLE_RATE_HZ} 至 {MAX_SAMPLE_RATE_HZ} Hz 之间）"
                )
            }
            Self::InvalidDuration { duration_ms } => {
                write!(f, "音频片段时长非法：{duration_ms} 毫秒（必须为有限正数）")
            }
            Self::InvalidStretchRatio { ratio } => {
                write!(
                    f,
                    "时间伸缩倍率非法：{ratio}（需为有限数值且位于 {MIN_STRETCH_RATIO} 至 {MAX_STRETCH_RATIO} 之间）"
                )
            }
            Self::InvalidPitchShift { semitones } => {
                write!(
                    f,
                    "移调半音数非法：{semitones}（需在 {MIN_PITCH_SHIFT_ST} 至 {MAX_PITCH_SHIFT_ST} 半音之间）"
                )
            }
            Self::InvalidCpuBudget { budget_ms } => {
                write!(f, "处理器时间预算非法：{budget_ms} 毫秒（必须为有限正数）")
            }
            Self::InvalidFormantShift { semitones } => {
                write!(
                    f,
                    "共振峰偏移半音数非法：{semitones}（需在 {MIN_FORMANT_SHIFT_ST} 至 {MAX_FORMANT_SHIFT_ST} 半音之间）"
                )
            }
            Self::InvalidFormantBlend { blend_ratio } => {
                write!(
                    f,
                    "共振峰混合比例非法：{blend_ratio}（需在 0.0 至 1.0 之间）"
                )
            }
            Self::InvalidPitchRange {
                min_pitch_hz,
                max_pitch_hz,
            } => {
                write!(
                    f,
                    "共振峰基频追踪范围非法：{min_pitch_hz} 至 {max_pitch_hz} Hz"
                )
            }
            Self::InvalidFormantSmoothing { smoothing_ms } => {
                write!(
                    f,
                    "共振峰包络平滑时间非法：{smoothing_ms} 毫秒（需在 0.0 至 {MAX_FORMANT_SMOOTHING_MS} 毫秒之间）"
                )
            }
            Self::InvalidFormantBand {
                index,
                low_hz,
                high_hz,
                weight,
            } => {
                write!(
                    f,
                    "第 {index} 个共振峰频段配置非法：下限 {low_hz} Hz，上限 {high_hz} Hz，权重 {weight}"
                )
            }
            Self::InvalidTransientParameter { field, value } => {
                write!(f, "瞬态保护参数「{field}」数值非法：{value}")
            }
            Self::DuplicateMarkerId { marker_id } => {
                write!(f, "检测到重复的瞬态标记编号：{marker_id}")
            }
            Self::MarkerOutOfBounds {
                marker_id,
                sample_offset,
                total_samples,
            } => {
                write!(
                    f,
                    "瞬态标记 {marker_id} 位置越界：采样偏移 {sample_offset} 超出总采样数 {total_samples}"
                )
            }
            Self::InvalidMarkerStrength {
                marker_id,
                strength,
            } => {
                write!(
                    f,
                    "瞬态标记 {marker_id} 强度非法：{strength}（需在 0.0 至 1.0 之间）"
                )
            }
            Self::PlanNotFound { clip_id } => {
                write!(f, "未找到编号为 {clip_id} 的音频片段伸缩执行计划")
            }
        }
    }
}

impl Error for StretchPolicyError {}

pub fn duration_ms_to_samples(duration_ms: f64, sample_rate_hz: u32) -> u64 {
    let raw = (duration_ms * f64::from(sample_rate_hz)) / 1_000.0;
    if !raw.is_finite() || raw <= 0.0 {
        0
    } else {
        raw.round() as u64
    }
}

pub fn validate_request(req: &ClipStretchRequest) -> Result<u64, StretchPolicyError> {
    if req.sample_rate_hz < MIN_SAMPLE_RATE_HZ || req.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
        return Err(StretchPolicyError::InvalidSampleRate {
            sample_rate_hz: req.sample_rate_hz,
        });
    }
    if !req.source_duration_ms.is_finite() || req.source_duration_ms <= 0.0 {
        return Err(StretchPolicyError::InvalidDuration {
            duration_ms: req.source_duration_ms,
        });
    }
    if !req.stretch_ratio.is_finite()
        || req.stretch_ratio < MIN_STRETCH_RATIO
        || req.stretch_ratio > MAX_STRETCH_RATIO
    {
        return Err(StretchPolicyError::InvalidStretchRatio {
            ratio: req.stretch_ratio,
        });
    }
    if !req.pitch_shift_semitones.is_finite()
        || req.pitch_shift_semitones < MIN_PITCH_SHIFT_ST
        || req.pitch_shift_semitones > MAX_PITCH_SHIFT_ST
    {
        return Err(StretchPolicyError::InvalidPitchShift {
            semitones: req.pitch_shift_semitones,
        });
    }
    if !req.cpu_budget_ms.is_finite() || req.cpu_budget_ms <= 0.0 {
        return Err(StretchPolicyError::InvalidCpuBudget {
            budget_ms: req.cpu_budget_ms,
        });
    }

    validate_formant_policy(&req.formant, req.sample_rate_hz)?;
    validate_transient_policy(&req.transient)?;

    let total_samples = duration_ms_to_samples(req.source_duration_ms, req.sample_rate_hz);
    let mut seen_ids = BTreeSet::new();
    for marker in &req.markers {
        if !seen_ids.insert(marker.id) {
            return Err(StretchPolicyError::DuplicateMarkerId {
                marker_id: marker.id,
            });
        }
        if !marker.strength.is_finite() || !(0.0..=1.0).contains(&marker.strength) {
            return Err(StretchPolicyError::InvalidMarkerStrength {
                marker_id: marker.id,
                strength: marker.strength,
            });
        }
        if marker.sample_offset > total_samples {
            return Err(StretchPolicyError::MarkerOutOfBounds {
                marker_id: marker.id,
                sample_offset: marker.sample_offset,
                total_samples,
            });
        }
        if !marker.attack_ms.is_finite()
            || marker.attack_ms < 0.0
            || marker.attack_ms > MAX_WINDOW_MS
        {
            return Err(StretchPolicyError::InvalidTransientParameter {
                field: "标记起音时间".to_string(),
                value: marker.attack_ms,
            });
        }
        if !marker.decay_ms.is_finite() || marker.decay_ms < 0.0 || marker.decay_ms > MAX_WINDOW_MS
        {
            return Err(StretchPolicyError::InvalidTransientParameter {
                field: "标记衰减时间".to_string(),
                value: marker.decay_ms,
            });
        }
    }

    Ok(total_samples)
}

fn validate_formant_policy(
    policy: &FormantPreservePolicy,
    sample_rate_hz: u32,
) -> Result<(), StretchPolicyError> {
    if !policy.shift_semitones.is_finite()
        || policy.shift_semitones < MIN_FORMANT_SHIFT_ST
        || policy.shift_semitones > MAX_FORMANT_SHIFT_ST
    {
        return Err(StretchPolicyError::InvalidFormantShift {
            semitones: policy.shift_semitones,
        });
    }
    if !policy.blend_ratio.is_finite() || !(0.0..=1.0).contains(&policy.blend_ratio) {
        return Err(StretchPolicyError::InvalidFormantBlend {
            blend_ratio: policy.blend_ratio,
        });
    }
    if !policy.min_pitch_hz.is_finite()
        || !policy.max_pitch_hz.is_finite()
        || policy.min_pitch_hz <= 0.0
        || policy.max_pitch_hz <= policy.min_pitch_hz
    {
        return Err(StretchPolicyError::InvalidPitchRange {
            min_pitch_hz: policy.min_pitch_hz,
            max_pitch_hz: policy.max_pitch_hz,
        });
    }
    if !policy.smoothing_ms.is_finite()
        || policy.smoothing_ms < 0.0
        || policy.smoothing_ms > MAX_FORMANT_SMOOTHING_MS
    {
        return Err(StretchPolicyError::InvalidFormantSmoothing {
            smoothing_ms: policy.smoothing_ms,
        });
    }

    let nyquist_limit = f64::from(sample_rate_hz) * MAX_NYQUIST_RATIO;
    for (index, band) in policy.preserve_bands.iter().enumerate() {
        if !band.low_hz.is_finite()
            || !band.high_hz.is_finite()
            || !band.weight.is_finite()
            || band.low_hz <= 0.0
            || band.high_hz <= band.low_hz
            || band.high_hz > nyquist_limit
            || band.weight <= 0.0
        {
            return Err(StretchPolicyError::InvalidFormantBand {
                index,
                low_hz: band.low_hz,
                high_hz: band.high_hz,
                weight: band.weight,
            });
        }
    }
    Ok(())
}

fn validate_transient_policy(policy: &TransientProtectPolicy) -> Result<(), StretchPolicyError> {
    if !policy.sensitivity.is_finite() || !(0.0..=1.0).contains(&policy.sensitivity) {
        return Err(StretchPolicyError::InvalidTransientParameter {
            field: "灵敏度".to_string(),
            value: policy.sensitivity,
        });
    }
    if !policy.pre_attack_ms.is_finite()
        || policy.pre_attack_ms < 0.0
        || policy.pre_attack_ms > MAX_WINDOW_MS
    {
        return Err(StretchPolicyError::InvalidTransientParameter {
            field: "前导保护时长".to_string(),
            value: policy.pre_attack_ms,
        });
    }
    if !policy.post_release_ms.is_finite()
        || policy.post_release_ms < 0.0
        || policy.post_release_ms > MAX_WINDOW_MS
    {
        return Err(StretchPolicyError::InvalidTransientParameter {
            field: "释放保护时长".to_string(),
            value: policy.post_release_ms,
        });
    }
    if !policy.min_interval_ms.is_finite()
        || policy.min_interval_ms < 0.0
        || policy.min_interval_ms > MAX_WINDOW_MS
    {
        return Err(StretchPolicyError::InvalidTransientParameter {
            field: "最小保护间隔".to_string(),
            value: policy.min_interval_ms,
        });
    }
    if !policy.crossfade_ms.is_finite()
        || policy.crossfade_ms < 0.0
        || policy.crossfade_ms > MAX_WINDOW_MS
    {
        return Err(StretchPolicyError::InvalidTransientParameter {
            field: "交叉淡化时长".to_string(),
            value: policy.crossfade_ms,
        });
    }
    Ok(())
}

fn select_base_algorithm(
    material: MaterialCategory,
    formant_mode: FormantPreserveMode,
    transient_mode: TransientProtectMode,
    quality_tier: QualityTier,
) -> StretchAlgorithm {
    match material {
        MaterialCategory::Percussion => {
            if matches!(
                transient_mode,
                TransientProtectMode::HardPin | TransientProtectMode::AdaptiveWindow
            ) {
                StretchAlgorithm::TransientSlice
            } else {
                StretchAlgorithm::Wsola
            }
        }
        MaterialCategory::SoloVocal | MaterialCategory::Dialogue | MaterialCategory::Choir => {
            if formant_mode != FormantPreserveMode::Disabled {
                StretchAlgorithm::ElastiqueFormant
            } else {
                StretchAlgorithm::Wsola
            }
        }
        MaterialCategory::SustainedPad => StretchAlgorithm::PhaseVocoder,
        MaterialCategory::AcousticGuitar => {
            if matches!(
                quality_tier,
                QualityTier::Studio | QualityTier::OfflineMaster
            ) {
                StretchAlgorithm::SpectralHybrid
            } else {
                StretchAlgorithm::Wsola
            }
        }
        MaterialCategory::FullMix => {
            if matches!(
                quality_tier,
                QualityTier::Studio | QualityTier::OfflineMaster
            ) {
                StretchAlgorithm::SpectralHybrid
            } else {
                StretchAlgorithm::PhaseVocoder
            }
        }
        MaterialCategory::Bass => StretchAlgorithm::Wsola,
    }
}

fn estimate_cost_ms(
    algorithm: StretchAlgorithm,
    quality_tier: QualityTier,
    sample_rate_hz: u32,
    formant_enabled: bool,
    window_count: usize,
) -> (f64, f64) {
    let sr_scale = f64::from(sample_rate_hz) / 48_000.0;
    let tier_scale = match quality_tier {
        QualityTier::Draft => 0.7,
        QualityTier::Balanced => 1.0,
        QualityTier::Studio => 1.45,
        QualityTier::OfflineMaster => 1.9,
    };
    let (base_cpu, base_latency) = match algorithm {
        StretchAlgorithm::Bypass => (0.05, 0.0),
        StretchAlgorithm::Wsola => (0.8, 6.0),
        StretchAlgorithm::TransientSlice => (1.1, 4.0),
        StretchAlgorithm::PhaseVocoder => (1.8, 22.0),
        StretchAlgorithm::ElastiqueFormant => (2.9, 18.0),
        StretchAlgorithm::SpectralHybrid => (3.8, 26.0),
    };
    let formant_overhead = if formant_enabled && algorithm != StretchAlgorithm::Bypass {
        0.55
    } else {
        0.0
    };
    let window_overhead = (window_count as f64) * 0.02;
    let cpu = (base_cpu + formant_overhead) * tier_scale * sr_scale + window_overhead;
    let latency = base_latency * (sr_scale.max(0.5));
    (cpu, latency)
}

fn downgrade_algorithm(current: StretchAlgorithm) -> StretchAlgorithm {
    match current {
        StretchAlgorithm::SpectralHybrid => StretchAlgorithm::ElastiqueFormant,
        StretchAlgorithm::ElastiqueFormant => StretchAlgorithm::PhaseVocoder,
        StretchAlgorithm::PhaseVocoder => StretchAlgorithm::Wsola,
        StretchAlgorithm::TransientSlice => StretchAlgorithm::Wsola,
        StretchAlgorithm::Wsola => StretchAlgorithm::Bypass,
        StretchAlgorithm::Bypass => StretchAlgorithm::Bypass,
    }
}

pub fn build_protected_windows(
    markers: &[TransientMarker],
    policy: &TransientProtectPolicy,
    sample_rate_hz: u32,
    total_samples: u64,
) -> Vec<ProtectedWindow> {
    if policy.mode == TransientProtectMode::Off || markers.is_empty() {
        return Vec::new();
    }

    let min_interval_samples = duration_ms_to_samples(policy.min_interval_ms, sample_rate_hz);
    let crossfade_samples = duration_ms_to_samples(policy.crossfade_ms, sample_rate_hz);

    let mut filtered: Vec<&TransientMarker> = markers
        .iter()
        .filter(|m| {
            if policy.preserve_locked_only {
                m.locked
            } else {
                m.locked || m.strength >= policy.sensitivity
            }
        })
        .collect();

    filtered.sort_by_key(|m| (m.sample_offset, m.id));

    let mut merged: Vec<ProtectedWindow> = Vec::new();
    for marker in filtered {
        let extra_pre = match policy.mode {
            TransientProtectMode::AdaptiveWindow => policy.pre_attack_ms + marker.attack_ms * 0.5,
            _ => policy.pre_attack_ms,
        };
        let extra_post = match policy.mode {
            TransientProtectMode::AdaptiveWindow => policy.post_release_ms + marker.decay_ms * 0.5,
            _ => policy.post_release_ms,
        };

        let pre_samples = duration_ms_to_samples(extra_pre, sample_rate_hz);
        let post_samples = duration_ms_to_samples(extra_post, sample_rate_hz);
        let start_sample = marker.sample_offset.saturating_sub(pre_samples);
        let end_sample = marker
            .sample_offset
            .saturating_add(post_samples)
            .min(total_samples);

        if let Some(last) = merged.last_mut() {
            let merge_threshold = last.end_sample.saturating_add(min_interval_samples);
            if start_sample <= merge_threshold {
                last.end_sample = last.end_sample.max(end_sample);
                last.source_strength = last.source_strength.max(marker.strength);
                last.merged_count += 1;
                continue;
            }
        }

        merged.push(ProtectedWindow {
            marker_id: marker.id,
            start_sample,
            end_sample,
            crossfade_samples,
            source_strength: marker.strength,
            merged_count: 1,
        });
    }

    merged
}

pub fn resolve_stretch_plan(
    req: &ClipStretchRequest,
) -> Result<StretchExecutionPlan, StretchPolicyError> {
    let total_samples = validate_request(req)?;
    let mut fallback_reasons = BTreeSet::new();
    let mut diagnostics = Vec::new();

    let is_identity = (req.stretch_ratio - 1.0).abs() < 1e-6
        && req.pitch_shift_semitones.abs() < 1e-6
        && req.formant.shift_semitones.abs() < 1e-6;

    if is_identity {
        diagnostics.push(DiagnosticEntry::new(
            "IDENTITY_BYPASS",
            SeverityLevel::Info,
            "伸缩倍率与移调量均为默认值，已直接切换为直通模式",
        ));
        return Ok(StretchExecutionPlan {
            clip_id: req.clip_id,
            material: req.material,
            selected_algorithm: StretchAlgorithm::Bypass,
            effective_formant_mode: FormantPreserveMode::Disabled,
            effective_formant_shift_st: 0.0,
            effective_transient_mode: TransientProtectMode::Off,
            effective_stretch_ratio: 1.0,
            target_duration_ms: req.source_duration_ms,
            estimated_latency_ms: 0.0,
            estimated_cpu_ms: 0.05,
            fallback_reasons,
            protected_windows: Vec::new(),
            diagnostics,
        });
    }

    let mut effective_formant_mode = req.formant.mode;
    let mut effective_formant_shift_st = req.formant.shift_semitones;
    let mut effective_transient_mode = req.transient.mode;
    let mut effective_ratio = req.stretch_ratio;

    if req.source_duration_ms < MIN_CLIP_DURATION_MS {
        fallback_reasons.insert(FallbackReason::ClipTooShort);
        effective_formant_mode = FormantPreserveMode::Disabled;
        effective_formant_shift_st = 0.0;
        effective_transient_mode = TransientProtectMode::Off;
        diagnostics.push(DiagnosticEntry::new(
            "CLIP_TOO_SHORT",
            SeverityLevel::Warning,
            "音频片段时长过短，已关闭共振峰保留与瞬态保护以防止窗口抖动",
        ));
    }

    if !(SAFE_FORMANT_MIN_RATIO..=SAFE_FORMANT_MAX_RATIO).contains(&effective_ratio) {
        fallback_reasons.insert(FallbackReason::RatioOutOfRange);
        effective_ratio = effective_ratio.clamp(SAFE_FORMANT_MIN_RATIO, SAFE_FORMANT_MAX_RATIO);
        diagnostics.push(DiagnosticEntry::new(
            "RATIO_CLAMPED",
            SeverityLevel::Warning,
            "时间伸缩倍率超出共振峰安全区间，已钳制到安全范围",
        ));
    }

    if effective_formant_mode != FormantPreserveMode::Disabled
        && (req.pitch_shift_semitones + effective_formant_shift_st).abs() > MAX_FORMANT_SHIFT_ST
    {
        fallback_reasons.insert(FallbackReason::PitchShiftConflict);
        let limit = MAX_FORMANT_SHIFT_ST;
        effective_formant_shift_st = (limit - req.pitch_shift_semitones.abs())
            .max(0.0)
            .copysign(effective_formant_shift_st);
        diagnostics.push(DiagnosticEntry::new(
            "PITCH_FORMANT_CONFLICT",
            SeverityLevel::Warning,
            "移调量与共振峰偏移叠加过大，已自动收敛共振峰偏移量以避免音色失真",
        ));
    }

    let protected_windows = if effective_transient_mode == TransientProtectMode::Off {
        Vec::new()
    } else {
        build_protected_windows(
            &req.markers,
            &req.transient,
            req.sample_rate_hz,
            total_samples,
        )
    };

    let mut selected_algorithm = if fallback_reasons.contains(&FallbackReason::ClipTooShort) {
        StretchAlgorithm::Wsola
    } else {
        select_base_algorithm(
            req.material,
            effective_formant_mode,
            effective_transient_mode,
            req.quality_tier,
        )
    };

    if matches!(
        req.material,
        MaterialCategory::Percussion | MaterialCategory::FullMix
    ) && effective_formant_mode == FormantPreserveMode::StrictLock
    {
        fallback_reasons.insert(FallbackReason::AlgorithmUnsupported);
        effective_formant_mode = FormantPreserveMode::AdaptiveShift;
        diagnostics.push(DiagnosticEntry::new(
            "STRICT_LOCK_DOWNGRADED",
            SeverityLevel::Info,
            "打击乐或混音素材不适合严格共振峰锁定，已切换为自适应共振峰策略",
        ));
    }

    let (mut est_cpu, mut est_latency) = estimate_cost_ms(
        selected_algorithm,
        req.quality_tier,
        req.sample_rate_hz,
        effective_formant_mode != FormantPreserveMode::Disabled,
        protected_windows.len(),
    );

    while est_cpu > req.cpu_budget_ms && selected_algorithm != StretchAlgorithm::Bypass {
        fallback_reasons.insert(FallbackReason::CpuBudgetExceeded);
        let next_algo = downgrade_algorithm(selected_algorithm);
        selected_algorithm = next_algo;
        if selected_algorithm == StretchAlgorithm::Wsola
            || selected_algorithm == StretchAlgorithm::Bypass
        {
            effective_formant_mode = FormantPreserveMode::Disabled;
            effective_formant_shift_st = 0.0;
        }
        let (new_cpu, new_latency) = estimate_cost_ms(
            selected_algorithm,
            req.quality_tier,
            req.sample_rate_hz,
            effective_formant_mode != FormantPreserveMode::Disabled,
            protected_windows.len(),
        );
        est_cpu = new_cpu;
        est_latency = new_latency;
    }

    if fallback_reasons.contains(&FallbackReason::CpuBudgetExceeded) {
        let severity = if selected_algorithm == StretchAlgorithm::Bypass {
            SeverityLevel::Critical
        } else {
            SeverityLevel::Warning
        };
        diagnostics.push(DiagnosticEntry::new(
            "CPU_BUDGET_DOWNGRADE",
            severity,
            "估算开销超出处理器预算，已自动降级时间伸缩算法",
        ));
    }

    if !protected_windows.is_empty() {
        diagnostics.push(DiagnosticEntry::new(
            "TRANSIENT_WINDOWS_READY",
            SeverityLevel::Info,
            format!("已计算 {} 个瞬态保护窗口", protected_windows.len()),
        ));
    }

    let target_duration_ms = req.source_duration_ms * effective_ratio;

    Ok(StretchExecutionPlan {
        clip_id: req.clip_id,
        material: req.material,
        selected_algorithm,
        effective_formant_mode,
        effective_formant_shift_st,
        effective_transient_mode,
        effective_stretch_ratio: effective_ratio,
        target_duration_ms,
        estimated_latency_ms: est_latency,
        estimated_cpu_ms: est_cpu,
        fallback_reasons,
        protected_windows,
        diagnostics,
    })
}

#[derive(Debug, Clone, Default)]
pub struct StretchPolicyRegistry {
    defaults: BTreeMap<MaterialCategory, MaterialDefaultProfile>,
    plans: BTreeMap<u64, StretchExecutionPlan>,
}

impl StretchPolicyRegistry {
    pub fn with_builtin_defaults() -> Self {
        let mut registry = Self::default();
        let profiles = vec![
            MaterialDefaultProfile {
                material: MaterialCategory::SoloVocal,
                preferred_algorithm: StretchAlgorithm::ElastiqueFormant,
                formant_policy: FormantPreservePolicy::vocal_default(),
                transient_policy: TransientProtectPolicy::adaptive_default(),
                max_safe_ratio: 1.75,
                min_safe_ratio: 0.65,
            },
            MaterialDefaultProfile {
                material: MaterialCategory::Dialogue,
                preferred_algorithm: StretchAlgorithm::ElastiqueFormant,
                formant_policy: FormantPreservePolicy::strict_lock_default(),
                transient_policy: TransientProtectPolicy::adaptive_default(),
                max_safe_ratio: 1.5,
                min_safe_ratio: 0.7,
            },
            MaterialDefaultProfile {
                material: MaterialCategory::Percussion,
                preferred_algorithm: StretchAlgorithm::TransientSlice,
                formant_policy: FormantPreservePolicy::disabled(),
                transient_policy: TransientProtectPolicy::percussion_default(),
                max_safe_ratio: 2.0,
                min_safe_ratio: 0.5,
            },
            MaterialDefaultProfile {
                material: MaterialCategory::SustainedPad,
                preferred_algorithm: StretchAlgorithm::PhaseVocoder,
                formant_policy: FormantPreservePolicy::disabled(),
                transient_policy: TransientProtectPolicy::off(),
                max_safe_ratio: 2.5,
                min_safe_ratio: 0.4,
            },
        ];
        for profile in profiles {
            registry.defaults.insert(profile.material, profile);
        }
        registry
    }

    pub fn default_profile(&self, material: MaterialCategory) -> Option<&MaterialDefaultProfile> {
        self.defaults.get(&material)
    }

    pub fn resolve_and_store(
        &mut self,
        req: &ClipStretchRequest,
    ) -> Result<&StretchExecutionPlan, StretchPolicyError> {
        let plan = resolve_stretch_plan(req)?;
        let clip_id = plan.clip_id;
        self.plans.insert(clip_id, plan);
        self.plans
            .get(&clip_id)
            .ok_or(StretchPolicyError::PlanNotFound { clip_id })
    }

    pub fn get_plan(&self, clip_id: u64) -> Option<&StretchExecutionPlan> {
        self.plans.get(&clip_id)
    }

    pub fn remove_plan(
        &mut self,
        clip_id: u64,
    ) -> Result<StretchExecutionPlan, StretchPolicyError> {
        self.plans
            .remove(&clip_id)
            .ok_or(StretchPolicyError::PlanNotFound { clip_id })
    }

    pub fn plan_count(&self) -> usize {
        self.plans.len()
    }

    pub fn audit_report(&self) -> PolicyAuditReport {
        let mut algorithm_counts = BTreeMap::new();
        let mut fallback_counts = BTreeMap::new();
        let mut severity_counts = BTreeMap::new();
        let mut total_protected_windows = 0usize;

        for plan in self.plans.values() {
            *algorithm_counts.entry(plan.selected_algorithm).or_insert(0) += 1;
            total_protected_windows += plan.protected_windows.len();
            for reason in &plan.fallback_reasons {
                *fallback_counts.entry(*reason).or_insert(0) += 1;
            }
            for diag in &plan.diagnostics {
                *severity_counts.entry(diag.severity).or_insert(0) += 1;
            }
        }

        PolicyAuditReport {
            total_plans: self.plans.len(),
            total_protected_windows,
            algorithm_counts,
            fallback_counts,
            severity_counts,
        }
    }
}

#[cfg(test)]
mod tests;
