use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const SCHEMA_VERSION_V1: u32 = 1;
const MIN_SEMITONES: i32 = -48;
const MAX_SEMITONES: i32 = 48;
const MIN_FINE_TUNE_CENTS: i32 = -100;
const MAX_FINE_TUNE_CENTS: i32 = 100;
const MIN_FORMANT_SHIFT: f64 = -24.0;
const MAX_FORMANT_SHIFT: f64 = 24.0;
const MIN_WINDOW_SAMPLES: u32 = 256;
const MAX_WINDOW_SAMPLES: u32 = 16384;
const MIN_SAMPLE_RATE_HZ: u32 = 8000;
const MAX_SAMPLE_RATE_HZ: u32 = 384000;
const MIN_DETECTED_HZ: f64 = 20.0;
const MAX_DETECTED_HZ: f64 = 20000.0;
const MAX_KEY_LABEL_BYTES: usize = 32;
const MAX_CLIP_ID_BYTES: usize = 128;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum PitchShiftAlgorithm {
    ElasticPro,
    RubberBand,
    PhaseVocoder,
    TimeDomainPsola,
    ResampleVarispeed,
    SpectralFormant,
}

impl PitchShiftAlgorithm {
    pub fn supports_formant_preservation(self) -> bool {
        !matches!(self, Self::ResampleVarispeed)
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::ElasticPro => "Elastic Pro",
            Self::RubberBand => "Rubber Band",
            Self::PhaseVocoder => "Phase Vocoder",
            Self::TimeDomainPsola => "Time-Domain PSOLA",
            Self::ResampleVarispeed => "Resample Varispeed",
            Self::SpectralFormant => "Spectral Formant",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum FormantPreservationMode {
    Disabled,
    Auto,
    PreserveOriginal,
    ManualShift,
    AdaptiveVocal,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum TransientHandlingMode {
    Smooth,
    Crisp,
    PreserveAttack,
    Adaptive,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum PitchAnalysisStatus {
    Unanalyzed,
    Pending,
    Analyzed,
    Stale,
    Failed,
}

#[derive(Clone, PartialEq, Debug)]
pub enum ClipPitchValidationError {
    EmptyClipId,
    ClipIdTooLong { length: usize },
    EmptySourceId,
    SemitonesOutOfRange { semitones: i32 },
    FineTuneCentsOutOfRange { cents: i32 },
    FormantShiftOutOfRange { semitones: f64 },
    FormantDisabledWithManualShift,
    VarispeedDisallowsFormantPreservation,
    InvalidMixRatio { ratio: f64 },
    InvalidWindowSize { window_samples: u32 },
    InvalidOverlapFactor { overlap_factor: u8 },
    InvalidSampleRate { sample_rate_hz: u32 },
    InvalidVocalRange { low_hz: f64, high_hz: f64 },
    InvalidDetectedPitchHz { hz: f64 },
    InvalidConfidence { confidence: f64 },
    InvalidMidiNote { note: u8 },
    InvalidKeySignature,
    InvalidEnvelopeShift { semitones: f64 },
    InvalidEnvelopeFormant { semitones: f64 },
    DuplicateClipId { clip_id: String },
    ClipNotFound { clip_id: String },
    InvalidRevision { expected: u64, actual: u64 },
    EmptyTag,
}

impl fmt::Display for ClipPitchValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyClipId => write!(f, "音频片段标识不能为空"),
            Self::ClipIdTooLong { length } => {
                write!(
                    f,
                    "音频片段标识长度超出上限：当前 {length} 字节，上限 {MAX_CLIP_ID_BYTES} 字节"
                )
            }
            Self::EmptySourceId => write!(f, "源音频资源标识不能为空"),
            Self::SemitonesOutOfRange { semitones } => {
                write!(
                    f,
                    "移调半音数超出允许范围：当前 {semitones}，要求 {MIN_SEMITONES}..={MAX_SEMITONES}"
                )
            }
            Self::FineTuneCentsOutOfRange { cents } => {
                write!(
                    f,
                    "微调音分超出允许范围：当前 {cents}，要求 {MIN_FINE_TUNE_CENTS}..={MAX_FINE_TUNE_CENTS}"
                )
            }
            Self::FormantShiftOutOfRange { semitones } => {
                write!(
                    f,
                    "共振峰偏移超出允许范围：当前 {semitones}，要求 {MIN_FORMANT_SHIFT}..={MAX_FORMANT_SHIFT}"
                )
            }
            Self::FormantDisabledWithManualShift => {
                write!(f, "共振峰保护已禁用，不允许设置非零手动共振峰偏移")
            }
            Self::VarispeedDisallowsFormantPreservation => {
                write!(f, "变速重采样算法不支持共振峰保护模式")
            }
            Self::InvalidMixRatio { ratio } => {
                write!(
                    f,
                    "干湿比或混合系数无效：当前 {ratio}，要求 0.0..=1.0 内的有限数值"
                )
            }
            Self::InvalidWindowSize { window_samples } => {
                write!(
                    f,
                    "分析窗口大小无效：当前 {window_samples}，要求 {MIN_WINDOW_SAMPLES}..={MAX_WINDOW_SAMPLES} 内的 2 的幂"
                )
            }
            Self::InvalidOverlapFactor { overlap_factor } => {
                write!(f, "重叠因子无效：当前 {overlap_factor}，仅允许 2、4 或 8")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率超出允许范围：当前 {sample_rate_hz} Hz，要求 {MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ} Hz"
                )
            }
            Self::InvalidVocalRange { low_hz, high_hz } => {
                write!(
                    f,
                    "人声共振峰保护频段无效：下限 {low_hz} Hz，上限 {high_hz} Hz"
                )
            }
            Self::InvalidDetectedPitchHz { hz } => {
                write!(
                    f,
                    "检测到的基频无效：当前 {hz} Hz，要求 {MIN_DETECTED_HZ}..={MAX_DETECTED_HZ} Hz"
                )
            }
            Self::InvalidConfidence { confidence } => {
                write!(
                    f,
                    "音高分析置信度无效：当前 {confidence}，要求 0.0..=1.0 内的有限数值"
                )
            }
            Self::InvalidMidiNote { note } => {
                write!(f, "检测到的 MIDI 音高编号无效：当前 {note}，要求 0..=127")
            }
            Self::InvalidKeySignature => write!(f, "调式标签不能为空且长度不能超过 32 字节"),
            Self::InvalidEnvelopeShift { semitones } => {
                write!(
                    f,
                    "包络移调偏移超出范围：当前 {semitones}，要求 {MIN_SEMITONES}.0..={MAX_SEMITONES}.0"
                )
            }
            Self::InvalidEnvelopeFormant { semitones } => {
                write!(
                    f,
                    "包络共振峰偏移超出范围：当前 {semitones}，要求 {MIN_FORMANT_SHIFT}..={MAX_FORMANT_SHIFT}"
                )
            }
            Self::DuplicateClipId { clip_id } => {
                write!(f, "音频片段标识已存在：{clip_id}")
            }
            Self::ClipNotFound { clip_id } => {
                write!(f, "未找到指定的音频片段：{clip_id}")
            }
            Self::InvalidRevision { expected, actual } => {
                write!(f, "元数据修订号冲突：期望 {expected}，实际 {actual}")
            }
            Self::EmptyTag => write!(f, "元数据标签不能为空"),
        }
    }
}

impl Error for ClipPitchValidationError {}

#[derive(Clone, PartialEq, Debug)]
pub struct PitchEnvelopePoint {
    pub tick: u64,
    pub semitone_offset: f64,
    pub formant_offset: f64,
    pub smooth_curve: bool,
}

impl PitchEnvelopePoint {
    pub fn new(tick: u64, semitone_offset: f64, formant_offset: f64, smooth_curve: bool) -> Self {
        Self {
            tick,
            semitone_offset,
            formant_offset,
            smooth_curve,
        }
    }

    pub fn validate(&self) -> Result<(), ClipPitchValidationError> {
        if !self.semitone_offset.is_finite()
            || self.semitone_offset < f64::from(MIN_SEMITONES)
            || self.semitone_offset > f64::from(MAX_SEMITONES)
        {
            return Err(ClipPitchValidationError::InvalidEnvelopeShift {
                semitones: self.semitone_offset,
            });
        }
        if !self.formant_offset.is_finite()
            || self.formant_offset < MIN_FORMANT_SHIFT
            || self.formant_offset > MAX_FORMANT_SHIFT
        {
            return Err(ClipPitchValidationError::InvalidEnvelopeFormant {
                semitones: self.formant_offset,
            });
        }
        Ok(())
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct PitchEnvelope {
    pub enabled: bool,
    pub points: BTreeMap<u64, PitchEnvelopePoint>,
}

impl Default for PitchEnvelope {
    fn default() -> Self {
        Self {
            enabled: false,
            points: BTreeMap::new(),
        }
    }
}

impl PitchEnvelope {
    pub fn new(enabled: bool) -> Self {
        Self {
            enabled,
            points: BTreeMap::new(),
        }
    }

    pub fn upsert_point(
        &mut self,
        point: PitchEnvelopePoint,
    ) -> Result<Option<PitchEnvelopePoint>, ClipPitchValidationError> {
        point.validate()?;
        Ok(self.points.insert(point.tick, point))
    }

    pub fn remove_point(&mut self, tick: u64) -> Option<PitchEnvelopePoint> {
        self.points.remove(&tick)
    }

    pub fn validate(&self) -> Result<(), ClipPitchValidationError> {
        for point in self.points.values() {
            point.validate()?;
        }
        Ok(())
    }

    pub fn sample_at_tick(&self, tick: u64) -> (f64, f64) {
        if !self.enabled || self.points.is_empty() {
            return (0.0, 0.0);
        }
        if let Some(exact) = self.points.get(&tick) {
            return (exact.semitone_offset, exact.formant_offset);
        }
        let prev = self.points.range(..tick).next_back().map(|(_, p)| p);
        let next = self.points.range(tick..).next().map(|(_, p)| p);
        match (prev, next) {
            (Some(a), Some(b)) => {
                if !a.smooth_curve {
                    return (a.semitone_offset, a.formant_offset);
                }
                let span = b.tick.saturating_sub(a.tick) as f64;
                if span <= 0.0 {
                    return (a.semitone_offset, a.formant_offset);
                }
                let t = tick.saturating_sub(a.tick) as f64 / span;
                let semitones = a.semitone_offset + (b.semitone_offset - a.semitone_offset) * t;
                let formants = a.formant_offset + (b.formant_offset - a.formant_offset) * t;
                (semitones, formants)
            }
            (Some(a), None) => (a.semitone_offset, a.formant_offset),
            (None, Some(b)) => (b.semitone_offset, b.formant_offset),
            (None, None) => (0.0, 0.0),
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct DetectedPitchInfo {
    pub root_midi_note: u8,
    pub fundamental_hz: f64,
    pub confidence: f64,
    pub key_label: String,
    pub is_monophonic: bool,
    pub analyzed_at_epoch_ms: u64,
}

impl DetectedPitchInfo {
    pub fn validate(&self) -> Result<(), ClipPitchValidationError> {
        if self.root_midi_note > 127 {
            return Err(ClipPitchValidationError::InvalidMidiNote {
                note: self.root_midi_note,
            });
        }
        if !self.fundamental_hz.is_finite()
            || self.fundamental_hz < MIN_DETECTED_HZ
            || self.fundamental_hz > MAX_DETECTED_HZ
        {
            return Err(ClipPitchValidationError::InvalidDetectedPitchHz {
                hz: self.fundamental_hz,
            });
        }
        if !self.confidence.is_finite() || self.confidence < 0.0 || self.confidence > 1.0 {
            return Err(ClipPitchValidationError::InvalidConfidence {
                confidence: self.confidence,
            });
        }
        let trimmed = self.key_label.trim();
        if trimmed.is_empty() || trimmed.len() > MAX_KEY_LABEL_BYTES {
            return Err(ClipPitchValidationError::InvalidKeySignature);
        }
        Ok(())
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct FormantProfile {
    pub mode: FormantPreservationMode,
    pub shift_semitones: f64,
    pub preserve_ratio: f64,
    pub spectral_smoothing: f64,
    pub vocal_range_low_hz: f64,
    pub vocal_range_high_hz: f64,
}

impl Default for FormantProfile {
    fn default() -> Self {
        Self::default_preserve()
    }
}

impl FormantProfile {
    pub fn default_preserve() -> Self {
        Self {
            mode: FormantPreservationMode::PreserveOriginal,
            shift_semitones: 0.0,
            preserve_ratio: 1.0,
            spectral_smoothing: 0.35,
            vocal_range_low_hz: 80.0,
            vocal_range_high_hz: 4800.0,
        }
    }

    pub fn default_disabled() -> Self {
        Self {
            mode: FormantPreservationMode::Disabled,
            shift_semitones: 0.0,
            preserve_ratio: 0.0,
            spectral_smoothing: 0.0,
            vocal_range_low_hz: 80.0,
            vocal_range_high_hz: 4800.0,
        }
    }

    pub fn validate(&self, algorithm: PitchShiftAlgorithm) -> Result<(), ClipPitchValidationError> {
        if !self.shift_semitones.is_finite()
            || self.shift_semitones < MIN_FORMANT_SHIFT
            || self.shift_semitones > MAX_FORMANT_SHIFT
        {
            return Err(ClipPitchValidationError::FormantShiftOutOfRange {
                semitones: self.shift_semitones,
            });
        }
        if !self.preserve_ratio.is_finite()
            || self.preserve_ratio < 0.0
            || self.preserve_ratio > 1.0
        {
            return Err(ClipPitchValidationError::InvalidMixRatio {
                ratio: self.preserve_ratio,
            });
        }
        if !self.spectral_smoothing.is_finite()
            || self.spectral_smoothing < 0.0
            || self.spectral_smoothing > 1.0
        {
            return Err(ClipPitchValidationError::InvalidMixRatio {
                ratio: self.spectral_smoothing,
            });
        }
        if !self.vocal_range_low_hz.is_finite()
            || !self.vocal_range_high_hz.is_finite()
            || self.vocal_range_low_hz < 40.0
            || self.vocal_range_high_hz > 12000.0
            || self.vocal_range_low_hz >= self.vocal_range_high_hz
        {
            return Err(ClipPitchValidationError::InvalidVocalRange {
                low_hz: self.vocal_range_low_hz,
                high_hz: self.vocal_range_high_hz,
            });
        }
        if self.mode == FormantPreservationMode::Disabled && self.shift_semitones.abs() > 1e-9 {
            return Err(ClipPitchValidationError::FormantDisabledWithManualShift);
        }
        if self.mode != FormantPreservationMode::Disabled
            && !algorithm.supports_formant_preservation()
        {
            return Err(ClipPitchValidationError::VarispeedDisallowsFormantPreservation);
        }
        Ok(())
    }

    pub fn effective_shift_semitones(&self, total_pitch_semitones: f64) -> f64 {
        match self.mode {
            FormantPreservationMode::Disabled => total_pitch_semitones,
            FormantPreservationMode::PreserveOriginal => self.shift_semitones,
            FormantPreservationMode::ManualShift => self.shift_semitones,
            FormantPreservationMode::Auto | FormantPreservationMode::AdaptiveVocal => {
                total_pitch_semitones * (1.0 - self.preserve_ratio) + self.shift_semitones
            }
        }
    }

    pub fn is_protected(&self) -> bool {
        self.mode != FormantPreservationMode::Disabled && self.preserve_ratio > 0.0
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PitchEngineConfig {
    pub algorithm: PitchShiftAlgorithm,
    pub transient_mode: TransientHandlingMode,
    pub window_size_samples: u32,
    pub overlap_factor: u8,
    pub sample_rate_hz: u32,
    pub high_quality_offline: bool,
}

impl Default for PitchEngineConfig {
    fn default() -> Self {
        Self::recommended_for_vocal(48000)
    }
}

impl PitchEngineConfig {
    pub fn recommended_for_vocal(sample_rate_hz: u32) -> Self {
        Self {
            algorithm: PitchShiftAlgorithm::ElasticPro,
            transient_mode: TransientHandlingMode::PreserveAttack,
            window_size_samples: 2048,
            overlap_factor: 4,
            sample_rate_hz,
            high_quality_offline: true,
        }
    }

    pub fn validate(&self) -> Result<(), ClipPitchValidationError> {
        if self.window_size_samples < MIN_WINDOW_SAMPLES
            || self.window_size_samples > MAX_WINDOW_SAMPLES
            || !self.window_size_samples.is_power_of_two()
        {
            return Err(ClipPitchValidationError::InvalidWindowSize {
                window_samples: self.window_size_samples,
            });
        }
        if !matches!(self.overlap_factor, 2 | 4 | 8) {
            return Err(ClipPitchValidationError::InvalidOverlapFactor {
                overlap_factor: self.overlap_factor,
            });
        }
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(ClipPitchValidationError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        Ok(())
    }

    pub fn estimated_latency_ms(&self) -> f64 {
        if self.sample_rate_hz == 0 {
            return 0.0;
        }
        let base_ms = (self.window_size_samples as f64 / self.sample_rate_hz as f64) * 1000.0;
        match self.algorithm {
            PitchShiftAlgorithm::ResampleVarispeed => 0.0,
            PitchShiftAlgorithm::TimeDomainPsola => base_ms * 0.5,
            PitchShiftAlgorithm::PhaseVocoder => base_ms,
            PitchShiftAlgorithm::RubberBand => base_ms * 1.25,
            PitchShiftAlgorithm::ElasticPro => base_ms * 1.15,
            PitchShiftAlgorithm::SpectralFormant => base_ms * 1.5,
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct AudioClipPitchFormantMeta {
    pub clip_id: String,
    pub source_asset_id: String,
    pub enabled: bool,
    pub transpose_semitones: i32,
    pub fine_tune_cents: i32,
    pub dry_wet_mix: f64,
    pub formant: FormantProfile,
    pub engine: PitchEngineConfig,
    pub envelope: PitchEnvelope,
    pub analysis_status: PitchAnalysisStatus,
    pub detected_pitch: Option<DetectedPitchInfo>,
    pub tags: BTreeSet<String>,
    pub revision: u64,
    pub updated_at_epoch_ms: u64,
}

impl AudioClipPitchFormantMeta {
    pub fn new(clip_id: impl Into<String>, source_asset_id: impl Into<String>) -> Self {
        Self {
            clip_id: clip_id.into(),
            source_asset_id: source_asset_id.into(),
            enabled: true,
            transpose_semitones: 0,
            fine_tune_cents: 0,
            dry_wet_mix: 1.0,
            formant: FormantProfile::default_preserve(),
            engine: PitchEngineConfig::default(),
            envelope: PitchEnvelope::default(),
            analysis_status: PitchAnalysisStatus::Unanalyzed,
            detected_pitch: None,
            tags: BTreeSet::new(),
            revision: 1,
            updated_at_epoch_ms: 0,
        }
    }

    pub fn validate(&self) -> Result<(), ClipPitchValidationError> {
        let trimmed_clip = self.clip_id.trim();
        if trimmed_clip.is_empty() {
            return Err(ClipPitchValidationError::EmptyClipId);
        }
        if trimmed_clip.len() > MAX_CLIP_ID_BYTES {
            return Err(ClipPitchValidationError::ClipIdTooLong {
                length: trimmed_clip.len(),
            });
        }
        if self.source_asset_id.trim().is_empty() {
            return Err(ClipPitchValidationError::EmptySourceId);
        }
        if self.transpose_semitones < MIN_SEMITONES || self.transpose_semitones > MAX_SEMITONES {
            return Err(ClipPitchValidationError::SemitonesOutOfRange {
                semitones: self.transpose_semitones,
            });
        }
        if self.fine_tune_cents < MIN_FINE_TUNE_CENTS || self.fine_tune_cents > MAX_FINE_TUNE_CENTS
        {
            return Err(ClipPitchValidationError::FineTuneCentsOutOfRange {
                cents: self.fine_tune_cents,
            });
        }
        if !self.dry_wet_mix.is_finite() || self.dry_wet_mix < 0.0 || self.dry_wet_mix > 1.0 {
            return Err(ClipPitchValidationError::InvalidMixRatio {
                ratio: self.dry_wet_mix,
            });
        }
        self.engine.validate()?;
        self.formant.validate(self.engine.algorithm)?;
        self.envelope.validate()?;
        if let Some(info) = &self.detected_pitch {
            info.validate()?;
        }
        for tag in &self.tags {
            if tag.trim().is_empty() {
                return Err(ClipPitchValidationError::EmptyTag);
            }
        }
        Ok(())
    }

    pub fn total_shift_semitones(&self) -> f64 {
        if !self.enabled {
            return 0.0;
        }
        f64::from(self.transpose_semitones) + f64::from(self.fine_tune_cents) / 100.0
    }

    pub fn pitch_ratio(&self) -> f64 {
        2.0_f64.powf(self.total_shift_semitones() / 12.0)
    }

    pub fn effective_pitch_shift_at_tick(&self, tick: u64) -> f64 {
        if !self.enabled {
            return 0.0;
        }
        let (env_pitch, _) = self.envelope.sample_at_tick(tick);
        self.total_shift_semitones() + env_pitch
    }

    pub fn effective_formant_shift_at_tick(&self, tick: u64) -> f64 {
        if !self.enabled {
            return 0.0;
        }
        let (env_pitch, env_formant) = self.envelope.sample_at_tick(tick);
        let pitch_at_tick = self.total_shift_semitones() + env_pitch;
        self.formant.effective_shift_semitones(pitch_at_tick) + env_formant
    }

    pub fn needs_reanalysis(&self) -> bool {
        matches!(
            self.analysis_status,
            PitchAnalysisStatus::Unanalyzed
                | PitchAnalysisStatus::Stale
                | PitchAnalysisStatus::Failed
        )
    }

    pub fn add_tag(&mut self, tag: impl Into<String>) -> Result<bool, ClipPitchValidationError> {
        let value = tag.into();
        let trimmed = value.trim();
        if trimmed.is_empty() {
            return Err(ClipPitchValidationError::EmptyTag);
        }
        Ok(self.tags.insert(trimmed.to_owned()))
    }

    pub fn remove_tag(&mut self, tag: &str) -> bool {
        self.tags.remove(tag.trim())
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct PitchFormantAuditReport {
    pub total_clips: usize,
    pub enabled_clips: usize,
    pub formant_protected_clips: usize,
    pub analyzed_clips: usize,
    pub stale_clips: usize,
    pub envelope_active_clips: usize,
    pub algorithm_counts: BTreeMap<PitchShiftAlgorithm, usize>,
    pub average_latency_ms: f64,
    pub max_abs_shift_semitones: f64,
}

#[derive(Clone, PartialEq, Debug)]
pub struct PitchFormantMetaRegistry {
    pub schema_version: u32,
    pub active_revision: u64,
    entries: BTreeMap<String, AudioClipPitchFormantMeta>,
}

impl Default for PitchFormantMetaRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl PitchFormantMetaRegistry {
    pub fn new() -> Self {
        Self {
            schema_version: SCHEMA_VERSION_V1,
            active_revision: 0,
            entries: BTreeMap::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn get(&self, clip_id: &str) -> Option<&AudioClipPitchFormantMeta> {
        self.entries.get(clip_id)
    }

    pub fn register(
        &mut self,
        meta: AudioClipPitchFormantMeta,
    ) -> Result<(), ClipPitchValidationError> {
        meta.validate()?;
        if self.entries.contains_key(&meta.clip_id) {
            return Err(ClipPitchValidationError::DuplicateClipId {
                clip_id: meta.clip_id,
            });
        }
        self.entries.insert(meta.clip_id.clone(), meta);
        self.active_revision = self.active_revision.saturating_add(1);
        Ok(())
    }

    pub fn upsert(
        &mut self,
        meta: AudioClipPitchFormantMeta,
    ) -> Result<Option<AudioClipPitchFormantMeta>, ClipPitchValidationError> {
        meta.validate()?;
        let previous = self.entries.insert(meta.clip_id.clone(), meta);
        self.active_revision = self.active_revision.saturating_add(1);
        Ok(previous)
    }

    pub fn remove(
        &mut self,
        clip_id: &str,
    ) -> Result<AudioClipPitchFormantMeta, ClipPitchValidationError> {
        let removed =
            self.entries
                .remove(clip_id)
                .ok_or_else(|| ClipPitchValidationError::ClipNotFound {
                    clip_id: clip_id.to_owned(),
                })?;
        self.active_revision = self.active_revision.saturating_add(1);
        Ok(removed)
    }

    pub fn apply_transpose_delta(
        &mut self,
        clip_id: &str,
        expected_revision: u64,
        delta_semitones: i32,
        timestamp_ms: u64,
    ) -> Result<i32, ClipPitchValidationError> {
        let entry = self.entries.get_mut(clip_id).ok_or_else(|| {
            ClipPitchValidationError::ClipNotFound {
                clip_id: clip_id.to_owned(),
            }
        })?;
        if entry.revision != expected_revision {
            return Err(ClipPitchValidationError::InvalidRevision {
                expected: expected_revision,
                actual: entry.revision,
            });
        }
        let next = entry.transpose_semitones.saturating_add(delta_semitones);
        if next < MIN_SEMITONES || next > MAX_SEMITONES {
            return Err(ClipPitchValidationError::SemitonesOutOfRange { semitones: next });
        }
        entry.transpose_semitones = next;
        entry.revision = entry.revision.saturating_add(1);
        entry.updated_at_epoch_ms = timestamp_ms;
        self.active_revision = self.active_revision.saturating_add(1);
        Ok(next)
    }

    pub fn apply_formant_profile(
        &mut self,
        clip_id: &str,
        expected_revision: u64,
        profile: FormantProfile,
        timestamp_ms: u64,
    ) -> Result<(), ClipPitchValidationError> {
        let entry = self.entries.get_mut(clip_id).ok_or_else(|| {
            ClipPitchValidationError::ClipNotFound {
                clip_id: clip_id.to_owned(),
            }
        })?;
        if entry.revision != expected_revision {
            return Err(ClipPitchValidationError::InvalidRevision {
                expected: expected_revision,
                actual: entry.revision,
            });
        }
        profile.validate(entry.engine.algorithm)?;
        entry.formant = profile;
        entry.revision = entry.revision.saturating_add(1);
        entry.updated_at_epoch_ms = timestamp_ms;
        self.active_revision = self.active_revision.saturating_add(1);
        Ok(())
    }

    pub fn record_analysis_result(
        &mut self,
        clip_id: &str,
        info: DetectedPitchInfo,
        timestamp_ms: u64,
    ) -> Result<(), ClipPitchValidationError> {
        info.validate()?;
        let entry = self.entries.get_mut(clip_id).ok_or_else(|| {
            ClipPitchValidationError::ClipNotFound {
                clip_id: clip_id.to_owned(),
            }
        })?;
        entry.detected_pitch = Some(info);
        entry.analysis_status = PitchAnalysisStatus::Analyzed;
        entry.revision = entry.revision.saturating_add(1);
        entry.updated_at_epoch_ms = timestamp_ms;
        self.active_revision = self.active_revision.saturating_add(1);
        Ok(())
    }

    pub fn mark_source_stale(&mut self, source_asset_id: &str, timestamp_ms: u64) -> usize {
        let mut count = 0usize;
        for entry in self.entries.values_mut() {
            if entry.source_asset_id == source_asset_id {
                entry.analysis_status = PitchAnalysisStatus::Stale;
                entry.revision = entry.revision.saturating_add(1);
                entry.updated_at_epoch_ms = timestamp_ms;
                count += 1;
            }
        }
        if count > 0 {
            self.active_revision = self.active_revision.saturating_add(1);
        }
        count
    }

    pub fn clips_by_tag(&self, tag: &str) -> BTreeSet<String> {
        let target = tag.trim();
        self.entries
            .values()
            .filter(|entry| entry.tags.contains(target))
            .map(|entry| entry.clip_id.clone())
            .collect()
    }

    pub fn clips_requiring_analysis(&self) -> Vec<String> {
        self.entries
            .values()
            .filter(|entry| entry.needs_reanalysis())
            .map(|entry| entry.clip_id.clone())
            .collect()
    }

    pub fn audit_report(&self) -> PitchFormantAuditReport {
        let total_clips = self.entries.len();
        let mut enabled_clips = 0usize;
        let mut formant_protected_clips = 0usize;
        let mut analyzed_clips = 0usize;
        let mut stale_clips = 0usize;
        let mut envelope_active_clips = 0usize;
        let mut algorithm_counts = BTreeMap::new();
        let mut latency_sum = 0.0;
        let mut max_abs_shift_semitones = 0.0_f64;

        for entry in self.entries.values() {
            if entry.enabled {
                enabled_clips += 1;
            }
            if entry.formant.is_protected() {
                formant_protected_clips += 1;
            }
            if entry.analysis_status == PitchAnalysisStatus::Analyzed {
                analyzed_clips += 1;
            }
            if entry.analysis_status == PitchAnalysisStatus::Stale {
                stale_clips += 1;
            }
            if entry.envelope.enabled && !entry.envelope.points.is_empty() {
                envelope_active_clips += 1;
            }
            *algorithm_counts.entry(entry.engine.algorithm).or_insert(0) += 1;
            latency_sum += entry.engine.estimated_latency_ms();
            let shift_abs = entry.total_shift_semitones().abs();
            if shift_abs > max_abs_shift_semitones {
                max_abs_shift_semitones = shift_abs;
            }
        }

        let average_latency_ms = if total_clips == 0 {
            0.0
        } else {
            latency_sum / total_clips as f64
        };

        PitchFormantAuditReport {
            total_clips,
            enabled_clips,
            formant_protected_clips,
            analyzed_clips,
            stale_clips,
            envelope_active_clips,
            algorithm_counts,
            average_latency_ms,
            max_abs_shift_semitones,
        }
    }
}

#[cfg(test)]
mod tests;
