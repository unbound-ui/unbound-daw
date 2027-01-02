use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_MIN_SEMITONES: i16 = -48;
const DEFAULT_MAX_SEMITONES: i16 = 48;
const DEFAULT_MIN_FINE_CENTS: i16 = -100;
const DEFAULT_MAX_FINE_CENTS: i16 = 100;
const DEFAULT_MIN_TOTAL_CENTS: i32 = -4800;
const DEFAULT_MAX_TOTAL_CENTS: i32 = 4800;
const DEFAULT_WARNING_MARGIN_CENTS: i32 = 200;
const DEFAULT_MIN_FORMANT_CENTS: i32 = -1200;
const DEFAULT_MAX_FORMANT_CENTS: i32 = 1200;
const DEFAULT_MIN_GRAIN_FRAMES: u32 = 128;
const DEFAULT_MAX_GRAIN_FRAMES: u32 = 8192;
const DEFAULT_GRAIN_FRAMES: u32 = 1024;
const DEFAULT_MIN_OVERLAP_PERMILLE: u16 = 250;
const DEFAULT_MAX_OVERLAP_PERMILLE: u16 = 875;
const DEFAULT_OVERLAP_PERMILLE: u16 = 500;
const CENTS_PER_SEMITONE: i32 = 100;
const CENTS_PER_OCTAVE: i32 = 1200;
const DEFAULT_MAX_HISTORY: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PitchShiftError {
    EmptyClipId,
    InvalidSemitones {
        value: i16,
        min: i16,
        max: i16,
    },
    InvalidCents {
        value: i16,
        min: i16,
        max: i16,
    },
    InvalidTotalCents {
        value: i32,
        min: i32,
        max: i32,
    },
    NonFiniteSampleRate,
    NonFiniteRatio,
    InvalidFormantShift {
        value: i32,
        min: i32,
        max: i32,
    },
    InvalidGrainSize {
        value: u32,
        min: u32,
        max: u32,
    },
    InvalidOverlapRatio {
        value: u16,
        min: u16,
        max: u16,
    },
    InvalidGuardMargin {
        value: i32,
    },
    InvalidBoundsConfig(String),
    InvalidDurationFrames,
    DuplicateClipId(String),
    UnknownClipId(String),
    ClipLocked(String),
    InvalidPresetName,
    DuplicatePresetName(String),
    UnknownPresetName(String),
    InvalidFormat(String),
    ArithmeticOverflow,
    UnsupportedAlgorithmParameter {
        algorithm: PitchAlgorithm,
        detail: String,
    },
    ExceedsMaxHistory {
        max_history: usize,
    },
}

impl fmt::Display for PitchShiftError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyClipId => write!(f, "音频片段标识不能为空"),
            Self::InvalidSemitones { value, min, max } => {
                write!(f, "半音偏移量 {} 超出允许范围 [{}, {}]", value, min, max)
            }
            Self::InvalidCents { value, min, max } => {
                write!(f, "音分偏移量 {} 超出允许范围 [{}, {}]", value, min, max)
            }
            Self::InvalidTotalCents { value, min, max } => {
                write!(f, "总移调音分 {} 超出保护边界 [{}, {}]", value, min, max)
            }
            Self::NonFiniteSampleRate => write!(f, "采样率必须为有限正数"),
            Self::NonFiniteRatio => write!(f, "移调倍率计算结果无效或非有限数"),
            Self::InvalidFormantShift { value, min, max } => {
                write!(f, "共振峰偏移 {} 超出允许范围 [{}, {}]", value, min, max)
            }
            Self::InvalidGrainSize { value, min, max } => {
                write!(
                    f,
                    "粒合成窗口采样数 {} 超出允许范围 [{}, {}]",
                    value, min, max
                )
            }
            Self::InvalidOverlapRatio { value, min, max } => {
                write!(
                    f,
                    "窗口重叠比例千分比 {} 超出允许范围 [{}, {}]",
                    value, min, max
                )
            }
            Self::InvalidGuardMargin { value } => {
                write!(f, "保护边界预警余量 {} 必须为非负数", value)
            }
            Self::InvalidBoundsConfig(msg) => {
                write!(f, "移调边界配置无效: {}", msg)
            }
            Self::InvalidDurationFrames => write!(f, "音频片段帧数必须大于零"),
            Self::DuplicateClipId(id) => write!(f, "重复的音频片段标识: {}", id),
            Self::UnknownClipId(id) => write!(f, "未找到指定的音频片段: {}", id),
            Self::ClipLocked(id) => write!(f, "音频片段已锁定，禁止修改移调参数: {}", id),
            Self::InvalidPresetName => write!(f, "移调预设名称不能为空"),
            Self::DuplicatePresetName(name) => write!(f, "重复的移调预设名称: {}", name),
            Self::UnknownPresetName(name) => write!(f, "未找到指定的移调预设: {}", name),
            Self::InvalidFormat(raw) => write!(f, "无法解析移调偏移文本: {}", raw),
            Self::ArithmeticOverflow => write!(f, "移调参数计算发生整数溢出"),
            Self::UnsupportedAlgorithmParameter { algorithm, detail } => {
                write!(
                    f,
                    "算法 {} 不支持参数组合: {}",
                    algorithm.label_zh(),
                    detail
                )
            }
            Self::ExceedsMaxHistory { max_history } => {
                write!(f, "移调变更历史上限无效: {}", max_history)
            }
        }
    }
}

impl std::error::Error for PitchShiftError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PitchAlgorithm {
    ElastiquePro,
    FormantPreserving,
    TransientCrisp,
    TapeVarispeed,
    GranularSmooth,
}

impl PitchAlgorithm {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ElastiquePro => "高质量弹性移调",
            Self::FormantPreserving => "共振峰保护移调",
            Self::TransientCrisp => "瞬态清晰移调",
            Self::TapeVarispeed => "磁带变速移调",
            Self::GranularSmooth => "粒合成平滑移调",
        }
    }

    pub fn supports_formant_control(self) -> bool {
        matches!(self, Self::ElastiquePro | Self::FormantPreserving)
    }

    pub fn supports_tempo_lock(self) -> bool {
        !matches!(self, Self::TapeVarispeed)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoundaryMode {
    Reject,
    ClampToBounds,
    WrapOctave,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapScale {
    Chromatic,
    MajorPentatonic,
    MinorPentatonic,
    WholeTone,
    OctavesOnly,
}

impl SnapScale {
    pub fn pitch_classes(self) -> &'static [i32] {
        match self {
            Self::Chromatic => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
            Self::MajorPentatonic => &[0, 2, 4, 7, 9],
            Self::MinorPentatonic => &[0, 3, 5, 7, 10],
            Self::WholeTone => &[0, 2, 4, 6, 8, 10],
            Self::OctavesOnly => &[0],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuardStatus {
    WithinBounds,
    NearUpperBound,
    NearLowerBound,
    ClampedUpper,
    ClampedLower,
    WrappedOctave,
    Rejected,
}

impl GuardStatus {
    pub fn is_warning(self) -> bool {
        matches!(
            self,
            Self::NearUpperBound | Self::NearLowerBound | Self::ClampedUpper | Self::ClampedLower
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PitchShiftBounds {
    pub min_semitones: i16,
    pub max_semitones: i16,
    pub min_cents: i16,
    pub max_cents: i16,
    pub min_total_cents: i32,
    pub max_total_cents: i32,
    pub warning_margin_cents: i32,
    pub min_formant_cents: i32,
    pub max_formant_cents: i32,
    pub min_grain_frames: u32,
    pub max_grain_frames: u32,
    pub min_overlap_permille: u16,
    pub max_overlap_permille: u16,
}

impl Default for PitchShiftBounds {
    fn default() -> Self {
        default_studio_bounds()
    }
}

impl PitchShiftBounds {
    pub fn validate(&self) -> Result<(), PitchShiftError> {
        if self.min_semitones > self.max_semitones {
            return Err(PitchShiftError::InvalidBoundsConfig(
                "最小半音大于最大半音".to_string(),
            ));
        }
        if self.min_cents > self.max_cents {
            return Err(PitchShiftError::InvalidBoundsConfig(
                "最小音分大于最大音分".to_string(),
            ));
        }
        if self.min_total_cents > self.max_total_cents {
            return Err(PitchShiftError::InvalidBoundsConfig(
                "最小总音分大于最大总音分".to_string(),
            ));
        }
        if self.warning_margin_cents < 0 {
            return Err(PitchShiftError::InvalidGuardMargin {
                value: self.warning_margin_cents,
            });
        }
        if self.min_formant_cents > self.max_formant_cents {
            return Err(PitchShiftError::InvalidBoundsConfig(
                "最小共振峰偏移大于最大共振峰偏移".to_string(),
            ));
        }
        if self.min_grain_frames == 0 || self.min_grain_frames > self.max_grain_frames {
            return Err(PitchShiftError::InvalidBoundsConfig(
                "粒合成窗口采样数范围无效".to_string(),
            ));
        }
        if self.min_overlap_permille > self.max_overlap_permille
            || self.max_overlap_permille >= 1000
        {
            return Err(PitchShiftError::InvalidBoundsConfig(
                "窗口重叠比例千分比范围必须在 [0, 999] 内".to_string(),
            ));
        }
        Ok(())
    }

    pub fn evaluate_guard_status(&self, total_cents: i32) -> GuardStatus {
        if total_cents > self.max_total_cents || total_cents < self.min_total_cents {
            return GuardStatus::Rejected;
        }
        let upper_warn = self
            .max_total_cents
            .saturating_sub(self.warning_margin_cents);
        let lower_warn = self
            .min_total_cents
            .saturating_add(self.warning_margin_cents);
        if total_cents >= upper_warn {
            GuardStatus::NearUpperBound
        } else if total_cents <= lower_warn {
            GuardStatus::NearLowerBound
        } else {
            GuardStatus::WithinBounds
        }
    }
}

pub fn default_studio_bounds() -> PitchShiftBounds {
    PitchShiftBounds {
        min_semitones: DEFAULT_MIN_SEMITONES,
        max_semitones: DEFAULT_MAX_SEMITONES,
        min_cents: DEFAULT_MIN_FINE_CENTS,
        max_cents: DEFAULT_MAX_FINE_CENTS,
        min_total_cents: DEFAULT_MIN_TOTAL_CENTS,
        max_total_cents: DEFAULT_MAX_TOTAL_CENTS,
        warning_margin_cents: DEFAULT_WARNING_MARGIN_CENTS,
        min_formant_cents: DEFAULT_MIN_FORMANT_CENTS,
        max_formant_cents: DEFAULT_MAX_FORMANT_CENTS,
        min_grain_frames: DEFAULT_MIN_GRAIN_FRAMES,
        max_grain_frames: DEFAULT_MAX_GRAIN_FRAMES,
        min_overlap_permille: DEFAULT_MIN_OVERLAP_PERMILLE,
        max_overlap_permille: DEFAULT_MAX_OVERLAP_PERMILLE,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PitchShiftSpec {
    pub semitones: i16,
    pub cents: i16,
    pub algorithm: PitchAlgorithm,
    pub preserve_formant: bool,
    pub formant_shift_cents: i32,
    pub grain_frames: u32,
    pub overlap_permille: u16,
    pub lock_tempo: bool,
}

impl Default for PitchShiftSpec {
    fn default() -> Self {
        Self::neutral()
    }
}

impl PitchShiftSpec {
    pub fn neutral() -> Self {
        Self {
            semitones: 0,
            cents: 0,
            algorithm: PitchAlgorithm::ElastiquePro,
            preserve_formant: true,
            formant_shift_cents: 0,
            grain_frames: DEFAULT_GRAIN_FRAMES,
            overlap_permille: DEFAULT_OVERLAP_PERMILLE,
            lock_tempo: true,
        }
    }

    pub fn from_total_cents(total_cents: i32, algorithm: PitchAlgorithm) -> Self {
        let (semitones, cents) = decompose_total_cents(total_cents);
        let lock_tempo = algorithm.supports_tempo_lock();
        let preserve_formant = algorithm.supports_formant_control();
        Self {
            semitones,
            cents,
            algorithm,
            preserve_formant,
            formant_shift_cents: 0,
            grain_frames: DEFAULT_GRAIN_FRAMES,
            overlap_permille: DEFAULT_OVERLAP_PERMILLE,
            lock_tempo,
        }
    }

    pub fn total_cents(&self) -> Result<i32, PitchShiftError> {
        compose_total_cents(self.semitones, self.cents)
    }

    pub fn frequency_ratio(&self) -> Result<f64, PitchShiftError> {
        cents_to_ratio(self.total_cents()?)
    }

    pub fn playback_duration_frames(&self, source_frames: u64) -> Result<u64, PitchShiftError> {
        if source_frames == 0 {
            return Err(PitchShiftError::InvalidDurationFrames);
        }
        if self.lock_tempo {
            return Ok(source_frames);
        }
        let ratio = self.frequency_ratio()?;
        let scaled = (source_frames as f64) / ratio;
        if !scaled.is_finite() || scaled <= 0.0 || scaled > (u64::MAX as f64) {
            return Err(PitchShiftError::NonFiniteRatio);
        }
        Ok(scaled.round().max(1.0) as u64)
    }

    pub fn effective_nyquist_limit_hz(&self, sample_rate_hz: f64) -> Result<f64, PitchShiftError> {
        if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
            return Err(PitchShiftError::NonFiniteSampleRate);
        }
        let ratio = self.frequency_ratio()?;
        let nyquist = sample_rate_hz * 0.5;
        let limit = nyquist / ratio.max(1.0);
        if !limit.is_finite() || limit <= 0.0 {
            return Err(PitchShiftError::NonFiniteRatio);
        }
        Ok(limit)
    }

    pub fn normalize_fine_cents(&self) -> Result<Self, PitchShiftError> {
        let total = self.total_cents()?;
        let (semitones, cents) = decompose_total_cents(total);
        let mut out = self.clone();
        out.semitones = semitones;
        out.cents = cents;
        Ok(out)
    }

    pub fn snap_to_scale(&self, scale: SnapScale) -> Result<Self, PitchShiftError> {
        let total = self.total_cents()?;
        let rounded_semitone = ((total as f64) / (CENTS_PER_SEMITONE as f64)).round() as i32;
        let classes = scale.pitch_classes();
        let octave = rounded_semitone.div_euclid(12);

        let mut best_semitone = rounded_semitone;
        let mut best_dist = i32::MAX;
        for cand_oct in (octave - 1)..=(octave + 1) {
            for &class in classes {
                let candidate = cand_oct * 12 + class;
                let dist = (candidate - rounded_semitone).abs();
                if dist < best_dist {
                    best_dist = dist;
                    best_semitone = candidate;
                }
            }
        }

        let target_cents = best_semitone
            .checked_mul(CENTS_PER_SEMITONE)
            .ok_or(PitchShiftError::ArithmeticOverflow)?;
        let (semitones, cents) = decompose_total_cents(target_cents);
        let mut out = self.clone();
        out.semitones = semitones;
        out.cents = cents;
        Ok(out)
    }

    pub fn validate_with_bounds(
        &self,
        bounds: &PitchShiftBounds,
    ) -> Result<GuardStatus, PitchShiftError> {
        bounds.validate()?;
        if self.semitones < bounds.min_semitones || self.semitones > bounds.max_semitones {
            return Err(PitchShiftError::InvalidSemitones {
                value: self.semitones,
                min: bounds.min_semitones,
                max: bounds.max_semitones,
            });
        }
        if self.cents < bounds.min_cents || self.cents > bounds.max_cents {
            return Err(PitchShiftError::InvalidCents {
                value: self.cents,
                min: bounds.min_cents,
                max: bounds.max_cents,
            });
        }
        let total = self.total_cents()?;
        if total < bounds.min_total_cents || total > bounds.max_total_cents {
            return Err(PitchShiftError::InvalidTotalCents {
                value: total,
                min: bounds.min_total_cents,
                max: bounds.max_total_cents,
            });
        }
        if self.formant_shift_cents < bounds.min_formant_cents
            || self.formant_shift_cents > bounds.max_formant_cents
        {
            return Err(PitchShiftError::InvalidFormantShift {
                value: self.formant_shift_cents,
                min: bounds.min_formant_cents,
                max: bounds.max_formant_cents,
            });
        }
        if self.grain_frames < bounds.min_grain_frames
            || self.grain_frames > bounds.max_grain_frames
        {
            return Err(PitchShiftError::InvalidGrainSize {
                value: self.grain_frames,
                min: bounds.min_grain_frames,
                max: bounds.max_grain_frames,
            });
        }
        if self.overlap_permille < bounds.min_overlap_permille
            || self.overlap_permille > bounds.max_overlap_permille
        {
            return Err(PitchShiftError::InvalidOverlapRatio {
                value: self.overlap_permille,
                min: bounds.min_overlap_permille,
                max: bounds.max_overlap_permille,
            });
        }
        if !self.algorithm.supports_formant_control()
            && (self.preserve_formant || self.formant_shift_cents != 0)
        {
            return Err(PitchShiftError::UnsupportedAlgorithmParameter {
                algorithm: self.algorithm,
                detail: "不支持共振峰保护或共振峰偏移".to_string(),
            });
        }
        if !self.algorithm.supports_tempo_lock() && self.lock_tempo {
            return Err(PitchShiftError::UnsupportedAlgorithmParameter {
                algorithm: self.algorithm,
                detail: "不支持锁定速度".to_string(),
            });
        }
        Ok(bounds.evaluate_guard_status(total))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GuardReport {
    pub requested_total_cents: i32,
    pub applied_total_cents: i32,
    pub status: GuardStatus,
    pub frequency_ratio: f64,
    pub clipped_cents: i32,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClipPitchRecord {
    pub clip_id: String,
    pub sample_rate_hz: f64,
    pub source_frames: u64,
    pub spec: PitchShiftSpec,
    pub last_guard_status: GuardStatus,
    pub revision: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PitchShiftPreset {
    pub name: String,
    pub description: String,
    pub spec: PitchShiftSpec,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PitchShiftChangeEntry {
    pub clip_id: String,
    pub previous_total_cents: i32,
    pub next_total_cents: i32,
    pub reason: String,
    pub revision: u64,
}

#[derive(Debug, Clone)]
pub struct PitchShiftRegistry {
    bounds: PitchShiftBounds,
    clips: BTreeMap<String, ClipPitchRecord>,
    locked_clips: BTreeSet<String>,
    presets: BTreeMap<String, PitchShiftPreset>,
    history: Vec<PitchShiftChangeEntry>,
    max_history: usize,
}

impl Default for PitchShiftRegistry {
    fn default() -> Self {
        Self::new(default_studio_bounds(), DEFAULT_MAX_HISTORY).unwrap_or_else(|_| Self {
            bounds: default_studio_bounds(),
            clips: BTreeMap::new(),
            locked_clips: BTreeSet::new(),
            presets: BTreeMap::new(),
            history: Vec::new(),
            max_history: DEFAULT_MAX_HISTORY,
        })
    }
}

impl PitchShiftRegistry {
    pub fn new(bounds: PitchShiftBounds, max_history: usize) -> Result<Self, PitchShiftError> {
        bounds.validate()?;
        if max_history == 0 {
            return Err(PitchShiftError::ExceedsMaxHistory { max_history });
        }
        Ok(Self {
            bounds,
            clips: BTreeMap::new(),
            locked_clips: BTreeSet::new(),
            presets: BTreeMap::new(),
            history: Vec::new(),
            max_history,
        })
    }

    pub fn bounds(&self) -> &PitchShiftBounds {
        &self.bounds
    }

    pub fn total_clip_count(&self) -> usize {
        self.clips.len()
    }

    pub fn history(&self) -> &[PitchShiftChangeEntry] {
        &self.history
    }

    pub fn register_clip(
        &mut self,
        clip_id: &str,
        sample_rate_hz: f64,
        source_frames: u64,
    ) -> Result<(), PitchShiftError> {
        let trimmed = clip_id.trim();
        if trimmed.is_empty() {
            return Err(PitchShiftError::EmptyClipId);
        }
        if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
            return Err(PitchShiftError::NonFiniteSampleRate);
        }
        if source_frames == 0 {
            return Err(PitchShiftError::InvalidDurationFrames);
        }
        if self.clips.contains_key(trimmed) {
            return Err(PitchShiftError::DuplicateClipId(trimmed.to_string()));
        }
        let spec = PitchShiftSpec::neutral();
        let status = self.bounds.evaluate_guard_status(0);
        self.clips.insert(
            trimmed.to_string(),
            ClipPitchRecord {
                clip_id: trimmed.to_string(),
                sample_rate_hz,
                source_frames,
                spec,
                last_guard_status: status,
                revision: 0,
            },
        );
        Ok(())
    }

    pub fn remove_clip(&mut self, clip_id: &str) -> Result<ClipPitchRecord, PitchShiftError> {
        let record = self
            .clips
            .remove(clip_id)
            .ok_or_else(|| PitchShiftError::UnknownClipId(clip_id.to_string()))?;
        self.locked_clips.remove(clip_id);
        Ok(record)
    }

    pub fn get_clip(&self, clip_id: &str) -> Option<&ClipPitchRecord> {
        self.clips.get(clip_id)
    }

    pub fn lock_clip(&mut self, clip_id: &str) -> Result<(), PitchShiftError> {
        if !self.clips.contains_key(clip_id) {
            return Err(PitchShiftError::UnknownClipId(clip_id.to_string()));
        }
        self.locked_clips.insert(clip_id.to_string());
        Ok(())
    }

    pub fn unlock_clip(&mut self, clip_id: &str) -> Result<(), PitchShiftError> {
        if !self.clips.contains_key(clip_id) {
            return Err(PitchShiftError::UnknownClipId(clip_id.to_string()));
        }
        self.locked_clips.remove(clip_id);
        Ok(())
    }

    pub fn is_clip_locked(&self, clip_id: &str) -> bool {
        self.locked_clips.contains(clip_id)
    }

    pub fn apply_pitch_shift(
        &mut self,
        clip_id: &str,
        spec: PitchShiftSpec,
        mode: BoundaryMode,
        reason: &str,
    ) -> Result<GuardReport, PitchShiftError> {
        if !self.clips.contains_key(clip_id) {
            return Err(PitchShiftError::UnknownClipId(clip_id.to_string()));
        }
        if self.locked_clips.contains(clip_id) {
            return Err(PitchShiftError::ClipLocked(clip_id.to_string()));
        }

        let requested_total = spec.total_cents()?;
        let (applied_total, mode_status) =
            apply_boundary_mode(requested_total, &self.bounds, mode)?;
        let mut adjusted = spec.clone();
        let (semitones, cents) = decompose_total_cents(applied_total);
        adjusted.semitones = semitones;
        adjusted.cents = cents;
        let validated_status = adjusted.validate_with_bounds(&self.bounds)?;
        let final_status = match mode_status {
            GuardStatus::ClampedUpper | GuardStatus::ClampedLower | GuardStatus::WrappedOctave => {
                mode_status
            }
            _ => validated_status,
        };

        let ratio = cents_to_ratio(applied_total)?;
        let clipped_cents = requested_total.saturating_sub(applied_total);
        let mut warnings = Vec::new();
        match final_status {
            GuardStatus::NearUpperBound => {
                warnings.push("接近移调上限保护边界".to_string());
            }
            GuardStatus::NearLowerBound => {
                warnings.push("接近移调下限保护边界".to_string());
            }
            GuardStatus::ClampedUpper => {
                warnings.push("已钳制到移调上限保护边界".to_string());
            }
            GuardStatus::ClampedLower => {
                warnings.push("已钳制到移调下限保护边界".to_string());
            }
            GuardStatus::WrappedOctave => {
                warnings.push("已按八度折返到保护边界内".to_string());
            }
            GuardStatus::WithinBounds | GuardStatus::Rejected => {}
        }

        let (prev_total, next_revision) = {
            let record = self
                .clips
                .get_mut(clip_id)
                .ok_or_else(|| PitchShiftError::UnknownClipId(clip_id.to_string()))?;
            let prev = record.spec.total_cents()?;
            record.spec = adjusted;
            record.last_guard_status = final_status;
            record.revision = record.revision.saturating_add(1);
            (prev, record.revision)
        };

        self.push_history(PitchShiftChangeEntry {
            clip_id: clip_id.to_string(),
            previous_total_cents: prev_total,
            next_total_cents: applied_total,
            reason: reason.to_string(),
            revision: next_revision,
        });

        Ok(GuardReport {
            requested_total_cents: requested_total,
            applied_total_cents: applied_total,
            status: final_status,
            frequency_ratio: ratio,
            clipped_cents,
            warnings,
        })
    }

    pub fn batch_transpose(
        &mut self,
        clip_ids: &[&str],
        delta_cents: i32,
        mode: BoundaryMode,
    ) -> Result<BTreeMap<String, GuardReport>, PitchShiftError> {
        let mut results = BTreeMap::new();
        for &clip_id in clip_ids {
            let current = self
                .clips
                .get(clip_id)
                .ok_or_else(|| PitchShiftError::UnknownClipId(clip_id.to_string()))?;
            let base_cents = current.spec.total_cents()?;
            let next_total = base_cents
                .checked_add(delta_cents)
                .ok_or(PitchShiftError::ArithmeticOverflow)?;
            let mut next_spec = current.spec.clone();
            let (semitones, cents) = decompose_total_cents(next_total);
            next_spec.semitones = semitones;
            next_spec.cents = cents;
            let report = self.apply_pitch_shift(clip_id, next_spec, mode, "批量移调")?;
            results.insert(clip_id.to_string(), report);
        }
        Ok(results)
    }

    pub fn reset_clip(&mut self, clip_id: &str) -> Result<GuardReport, PitchShiftError> {
        self.apply_pitch_shift(
            clip_id,
            PitchShiftSpec::neutral(),
            BoundaryMode::Reject,
            "重置为零偏移",
        )
    }

    pub fn register_preset(&mut self, preset: PitchShiftPreset) -> Result<(), PitchShiftError> {
        let trimmed = preset.name.trim();
        if trimmed.is_empty() {
            return Err(PitchShiftError::InvalidPresetName);
        }
        if self.presets.contains_key(trimmed) {
            return Err(PitchShiftError::DuplicatePresetName(trimmed.to_string()));
        }
        preset.spec.validate_with_bounds(&self.bounds)?;
        self.presets.insert(trimmed.to_string(), preset);
        Ok(())
    }

    pub fn apply_preset(
        &mut self,
        clip_id: &str,
        preset_name: &str,
        mode: BoundaryMode,
    ) -> Result<GuardReport, PitchShiftError> {
        let spec = self
            .presets
            .get(preset_name)
            .ok_or_else(|| PitchShiftError::UnknownPresetName(preset_name.to_string()))?
            .spec
            .clone();
        self.apply_pitch_shift(clip_id, spec, mode, preset_name)
    }

    pub fn remove_preset(
        &mut self,
        preset_name: &str,
    ) -> Result<PitchShiftPreset, PitchShiftError> {
        self.presets
            .remove(preset_name)
            .ok_or_else(|| PitchShiftError::UnknownPresetName(preset_name.to_string()))
    }

    pub fn list_clips_near_bounds(&self) -> Vec<String> {
        let mut out = Vec::new();
        for (id, record) in &self.clips {
            if record.last_guard_status.is_warning() {
                out.push(id.clone());
            }
        }
        out
    }

    pub fn summary_by_algorithm(&self) -> BTreeMap<PitchAlgorithm, usize> {
        let mut counts = BTreeMap::new();
        for record in self.clips.values() {
            *counts.entry(record.spec.algorithm).or_insert(0) += 1;
        }
        counts
    }

    pub fn export_report(&self) -> String {
        let mut lines = Vec::new();
        lines.push(format!("音频片段移调统计: 共 {} 个片段", self.clips.len()));
        lines.push(format!(
            "保护边界: [{}, {}] 音分 (预警余量 {} 音分)",
            self.bounds.min_total_cents,
            self.bounds.max_total_cents,
            self.bounds.warning_margin_cents
        ));
        for (id, record) in &self.clips {
            let offset = format_pitch_offset(record.spec.semitones, record.spec.cents);
            let locked = if self.locked_clips.contains(id) {
                " [已锁定]"
            } else {
                ""
            };
            lines.push(format!(
                "- {} | 偏移 {} | 算法 {}{}",
                id,
                offset,
                record.spec.algorithm.label_zh(),
                locked
            ));
        }
        lines.join("\n")
    }

    fn push_history(&mut self, entry: PitchShiftChangeEntry) {
        if self.history.len() >= self.max_history {
            self.history.remove(0);
        }
        self.history.push(entry);
    }
}

pub fn cents_to_ratio(total_cents: i32) -> Result<f64, PitchShiftError> {
    let exponent = (total_cents as f64) / (CENTS_PER_OCTAVE as f64);
    let ratio = 2.0_f64.powf(exponent);
    if !ratio.is_finite() || ratio <= 0.0 {
        return Err(PitchShiftError::NonFiniteRatio);
    }
    Ok(ratio)
}

pub fn ratio_to_cents(ratio: f64) -> Result<f64, PitchShiftError> {
    if !ratio.is_finite() || ratio <= 0.0 {
        return Err(PitchShiftError::NonFiniteRatio);
    }
    let cents = (CENTS_PER_OCTAVE as f64) * ratio.log2();
    if !cents.is_finite() {
        return Err(PitchShiftError::NonFiniteRatio);
    }
    Ok(cents)
}

pub fn decompose_total_cents(total_cents: i32) -> (i16, i16) {
    let semitones = total_cents / CENTS_PER_SEMITONE;
    let cents = total_cents % CENTS_PER_SEMITONE;
    let clamped_semi = semitones.clamp(i16::MIN as i32, i16::MAX as i32) as i16;
    let clamped_cents = cents.clamp(i16::MIN as i32, i16::MAX as i32) as i16;
    (clamped_semi, clamped_cents)
}

pub fn compose_total_cents(semitones: i16, cents: i16) -> Result<i32, PitchShiftError> {
    let semi_cents = (semitones as i32)
        .checked_mul(CENTS_PER_SEMITONE)
        .ok_or(PitchShiftError::ArithmeticOverflow)?;
    semi_cents
        .checked_add(cents as i32)
        .ok_or(PitchShiftError::ArithmeticOverflow)
}

pub fn apply_boundary_mode(
    total_cents: i32,
    bounds: &PitchShiftBounds,
    mode: BoundaryMode,
) -> Result<(i32, GuardStatus), PitchShiftError> {
    bounds.validate()?;
    if total_cents >= bounds.min_total_cents && total_cents <= bounds.max_total_cents {
        return Ok((total_cents, bounds.evaluate_guard_status(total_cents)));
    }
    match mode {
        BoundaryMode::Reject => Err(PitchShiftError::InvalidTotalCents {
            value: total_cents,
            min: bounds.min_total_cents,
            max: bounds.max_total_cents,
        }),
        BoundaryMode::ClampToBounds => {
            if total_cents > bounds.max_total_cents {
                Ok((bounds.max_total_cents, GuardStatus::ClampedUpper))
            } else {
                Ok((bounds.min_total_cents, GuardStatus::ClampedLower))
            }
        }
        BoundaryMode::WrapOctave => {
            let mut val = total_cents;
            while val > bounds.max_total_cents {
                val = val.saturating_sub(CENTS_PER_OCTAVE);
                if val < bounds.min_total_cents {
                    val = bounds.max_total_cents;
                    break;
                }
            }
            while val < bounds.min_total_cents {
                val = val.saturating_add(CENTS_PER_OCTAVE);
                if val > bounds.max_total_cents {
                    val = bounds.min_total_cents;
                    break;
                }
            }
            Ok((val, GuardStatus::WrappedOctave))
        }
    }
}

pub fn format_pitch_offset(semitones: i16, cents: i16) -> String {
    let semi_sign = if semitones >= 0 { "+" } else { "" };
    let cent_sign = if cents >= 0 { "+" } else { "" };
    format!("{}{}st {}{}ct", semi_sign, semitones, cent_sign, cents)
}

pub fn parse_pitch_offset(input: &str) -> Result<(i16, i16), PitchShiftError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(PitchShiftError::InvalidFormat(input.to_string()));
    }
    let parts: Vec<&str> = trimmed.split_whitespace().collect();
    if parts.len() != 2 {
        return Err(PitchShiftError::InvalidFormat(input.to_string()));
    }
    let semi_str = parts[0]
        .strip_suffix("st")
        .ok_or_else(|| PitchShiftError::InvalidFormat(input.to_string()))?;
    let cent_str = parts[1]
        .strip_suffix("ct")
        .ok_or_else(|| PitchShiftError::InvalidFormat(input.to_string()))?;
    let semitones = semi_str
        .parse::<i16>()
        .map_err(|_| PitchShiftError::InvalidFormat(input.to_string()))?;
    let cents = cent_str
        .parse::<i16>()
        .map_err(|_| PitchShiftError::InvalidFormat(input.to_string()))?;
    Ok((semitones, cents))
}

#[cfg(test)]
mod tests;
