use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_SEMITONES: i32 = -48;
const MAX_SEMITONES: i32 = 48;
const MIN_CENTS: i32 = -100;
const MAX_CENTS: i32 = 100;
const MIN_TOTAL_CENTS: i32 = -4800;
const MAX_TOTAL_CENTS: i32 = 4800;
const MIN_FORMANT_SHIFT_CENTS: i32 = -2400;
const MAX_FORMANT_SHIFT_CENTS: i32 = 2400;
const MAX_FORMANT_STRENGTH_BPS: u16 = 10_000;
const MAX_LOW_FREQ_PROTECT_HZ: u32 = 1_000;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_REFERENCE_PITCH_HZ: f64 = 20.0;
const MAX_REFERENCE_PITCH_HZ: f64 = 20_000.0;
const DEFAULT_REFERENCE_PITCH_HZ: f64 = 440.0;
const SNAPSHOT_SCHEMA_VERSION: u32 = 1;
const MAX_SNAPSHOT_ENTRIES: usize = 16_384;
const CENTS_PER_OCTAVE: f64 = 1200.0;
const CENTS_PER_SEMITONE: i32 = 100;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PitchSpecError {
    EmptyClipId,
    InvalidSemitones(i32),
    InvalidCents(i32),
    TotalShiftOutOfRange(i32),
    InvalidFormantShiftCents(i32),
    InvalidFormantStrengthBps(u16),
    InvalidLowFreqProtectHz(u32),
    InvalidSampleRateHz(u32),
    InvalidReferencePitchHz,
    InvalidFrameRange,
    EmptyTag,
    EmptyReason,
    ClipNotFound(String),
    DuplicateClipId(String),
    ClipLocked(String),
    InvalidPolicyCombination(String),
    InvalidSnapshotVersion(u32),
    SnapshotTooLarge,
    NonFiniteFloat,
    InvalidRatio,
}

impl fmt::Display for PitchSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyClipId => write!(f, "音频片段标识不能为空"),
            Self::InvalidSemitones(value) => {
                write!(
                    f,
                    "半音偏移 {value} 超出允许范围 [{MIN_SEMITONES}, {MAX_SEMITONES}]"
                )
            }
            Self::InvalidCents(value) => {
                write!(
                    f,
                    "音分微调 {value} 超出允许范围 [{MIN_CENTS}, {MAX_CENTS}]"
                )
            }
            Self::TotalShiftOutOfRange(value) => {
                write!(
                    f,
                    "总音高偏移 {value} 音分超出允许范围 [{MIN_TOTAL_CENTS}, {MAX_TOTAL_CENTS}]"
                )
            }
            Self::InvalidFormantShiftCents(value) => {
                write!(
                    f,
                    "共振峰偏移 {value} 音分超出允许范围 [{MIN_FORMANT_SHIFT_CENTS}, {MAX_FORMANT_SHIFT_CENTS}]"
                )
            }
            Self::InvalidFormantStrengthBps(value) => {
                write!(
                    f,
                    "共振峰保持强度 {value} 超出有效范围 [0, {MAX_FORMANT_STRENGTH_BPS}]"
                )
            }
            Self::InvalidLowFreqProtectHz(value) => {
                write!(
                    f,
                    "低频保护截止频率 {value} Hz 超出有效范围 [0, {MAX_LOW_FREQ_PROTECT_HZ}]"
                )
            }
            Self::InvalidSampleRateHz(value) => {
                write!(
                    f,
                    "采样率 {value} Hz 超出有效范围 [{MIN_SAMPLE_RATE_HZ}, {MAX_SAMPLE_RATE_HZ}]"
                )
            }
            Self::InvalidReferencePitchHz => {
                write!(
                    f,
                    "参考基准音高必须位于 [{MIN_REFERENCE_PITCH_HZ}, {MAX_REFERENCE_PITCH_HZ}] Hz 范围内"
                )
            }
            Self::InvalidFrameRange => write!(f, "片段帧范围无效：结束帧必须大于起始帧"),
            Self::EmptyTag => write!(f, "标签名称不能为空"),
            Self::EmptyReason => write!(f, "变更原因说明不能为空"),
            Self::ClipNotFound(id) => write!(f, "未找到音频片段标识：{id}"),
            Self::DuplicateClipId(id) => write!(f, "音频片段标识已存在：{id}"),
            Self::ClipLocked(id) => write!(f, "音频片段已锁定，拒绝修改：{id}"),
            Self::InvalidPolicyCombination(msg) => {
                write!(f, "共振峰保持策略与算法组合无效：{msg}")
            }
            Self::InvalidSnapshotVersion(version) => {
                write!(
                    f,
                    "快照版本号不兼容：收到 {version}，期望 {SNAPSHOT_SCHEMA_VERSION}"
                )
            }
            Self::SnapshotTooLarge => {
                write!(f, "快照条目数量超出上限 {MAX_SNAPSHOT_ENTRIES}")
            }
            Self::NonFiniteFloat => write!(f, "浮点参数必须为有限数值"),
            Self::InvalidRatio => write!(f, "频率倍率必须为有限正数"),
        }
    }
}

impl Error for PitchSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PitchAlgorithm {
    Resample,
    PhaseVocoder,
    SpectralEnvelope,
    Granular,
    ElastiquePro,
}

impl PitchAlgorithm {
    pub fn supports_formant_preservation(self) -> bool {
        !matches!(self, Self::Resample)
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Resample => "重采样变速变调",
            Self::PhaseVocoder => "相位声码器",
            Self::SpectralEnvelope => "频谱包络保形",
            Self::Granular => "颗粒合成",
            Self::ElastiquePro => "高精度弹性音高",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FormantPreservationMode {
    Disabled,
    Auto,
    Preserve,
    LinkedShift,
    IndependentShift,
}

impl FormantPreservationMode {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Disabled => "禁用共振峰保持",
            Self::Auto => "自适应共振峰保持",
            Self::Preserve => "强制保持原共振峰",
            Self::LinkedShift => "随音高联动偏移",
            Self::IndependentShift => "独立共振峰偏移",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormantPolicy {
    pub mode: FormantPreservationMode,
    pub shift_cents: i32,
    pub strength_bps: u16,
    pub preserve_transients: bool,
    pub low_freq_protect_hz: u32,
}

impl FormantPolicy {
    pub fn disabled() -> Self {
        Self {
            mode: FormantPreservationMode::Disabled,
            shift_cents: 0,
            strength_bps: 0,
            preserve_transients: true,
            low_freq_protect_hz: 0,
        }
    }

    pub fn auto_default() -> Self {
        Self {
            mode: FormantPreservationMode::Auto,
            shift_cents: 0,
            strength_bps: 8_000,
            preserve_transients: true,
            low_freq_protect_hz: 120,
        }
    }

    pub fn preserve_default() -> Self {
        Self {
            mode: FormantPreservationMode::Preserve,
            shift_cents: 0,
            strength_bps: MAX_FORMANT_STRENGTH_BPS,
            preserve_transients: true,
            low_freq_protect_hz: 150,
        }
    }

    pub fn independent(shift_cents: i32, strength_bps: u16) -> Result<Self, PitchSpecError> {
        let policy = Self {
            mode: FormantPreservationMode::IndependentShift,
            shift_cents,
            strength_bps,
            preserve_transients: true,
            low_freq_protect_hz: 120,
        };
        policy.validate(PitchAlgorithm::SpectralEnvelope)?;
        Ok(policy)
    }

    pub fn validate(&self, algorithm: PitchAlgorithm) -> Result<(), PitchSpecError> {
        if !(MIN_FORMANT_SHIFT_CENTS..=MAX_FORMANT_SHIFT_CENTS).contains(&self.shift_cents) {
            return Err(PitchSpecError::InvalidFormantShiftCents(self.shift_cents));
        }
        if self.strength_bps > MAX_FORMANT_STRENGTH_BPS {
            return Err(PitchSpecError::InvalidFormantStrengthBps(self.strength_bps));
        }
        if self.low_freq_protect_hz > MAX_LOW_FREQ_PROTECT_HZ {
            return Err(PitchSpecError::InvalidLowFreqProtectHz(
                self.low_freq_protect_hz,
            ));
        }
        if self.mode != FormantPreservationMode::Disabled
            && !algorithm.supports_formant_preservation()
        {
            return Err(PitchSpecError::InvalidPolicyCombination(String::from(
                "重采样算法不支持共振峰保持模式",
            )));
        }
        if self.mode == FormantPreservationMode::Disabled && self.shift_cents != 0 {
            return Err(PitchSpecError::InvalidPolicyCombination(String::from(
                "禁用共振峰保持时偏移量必须为零",
            )));
        }
        if self.mode == FormantPreservationMode::Preserve && self.shift_cents != 0 {
            return Err(PitchSpecError::InvalidPolicyCombination(String::from(
                "强制保持原共振峰时偏移量必须为零",
            )));
        }
        if self.mode == FormantPreservationMode::Preserve && self.strength_bps == 0 {
            return Err(PitchSpecError::InvalidPolicyCombination(String::from(
                "强制保持原共振峰时保持强度必须大于零",
            )));
        }
        Ok(())
    }

    pub fn effective_formant_ratio(&self, total_pitch_cents: i32) -> f64 {
        let strength = f64::from(self.strength_bps) / f64::from(MAX_FORMANT_STRENGTH_BPS);
        let pitch_f = f64::from(total_pitch_cents);
        let target_shift = match self.mode {
            FormantPreservationMode::Disabled => pitch_f,
            FormantPreservationMode::Auto => pitch_f * (1.0 - strength * 0.75),
            FormantPreservationMode::Preserve => pitch_f * (1.0 - strength),
            FormantPreservationMode::LinkedShift => pitch_f + f64::from(self.shift_cents),
            FormantPreservationMode::IndependentShift => {
                f64::from(self.shift_cents) * strength + pitch_f * (1.0 - strength)
            }
        };
        2.0_f64.powf(target_shift / CENTS_PER_OCTAVE)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PitchOffset {
    pub semitones: i32,
    pub cents: i32,
}

impl PitchOffset {
    pub fn zero() -> Self {
        Self {
            semitones: 0,
            cents: 0,
        }
    }

    pub fn new(semitones: i32, cents: i32) -> Result<Self, PitchSpecError> {
        if !(MIN_SEMITONES..=MAX_SEMITONES).contains(&semitones) {
            return Err(PitchSpecError::InvalidSemitones(semitones));
        }
        if !(MIN_CENTS..=MAX_CENTS).contains(&cents) {
            return Err(PitchSpecError::InvalidCents(cents));
        }
        let total = semitones
            .checked_mul(CENTS_PER_SEMITONE)
            .and_then(|v| v.checked_add(cents))
            .ok_or(PitchSpecError::TotalShiftOutOfRange(i32::MAX))?;
        if !(MIN_TOTAL_CENTS..=MAX_TOTAL_CENTS).contains(&total) {
            return Err(PitchSpecError::TotalShiftOutOfRange(total));
        }
        Ok(Self { semitones, cents })
    }

    pub fn from_total_cents(total_cents: i32) -> Result<Self, PitchSpecError> {
        if !(MIN_TOTAL_CENTS..=MAX_TOTAL_CENTS).contains(&total_cents) {
            return Err(PitchSpecError::TotalShiftOutOfRange(total_cents));
        }
        let semitones = total_cents / CENTS_PER_SEMITONE;
        let cents = total_cents % CENTS_PER_SEMITONE;
        Self::new(semitones, cents)
    }

    pub fn total_cents(self) -> i32 {
        self.semitones * CENTS_PER_SEMITONE + self.cents
    }

    pub fn normalized(self) -> Self {
        let total = self.total_cents();
        Self {
            semitones: total / CENTS_PER_SEMITONE,
            cents: total % CENTS_PER_SEMITONE,
        }
    }

    pub fn pitch_ratio(self) -> f64 {
        2.0_f64.powf(f64::from(self.total_cents()) / CENTS_PER_OCTAVE)
    }

    pub fn frequency_hz(self, base_hz: f64) -> Result<f64, PitchSpecError> {
        validate_reference_pitch_hz(base_hz)?;
        Ok(base_hz * self.pitch_ratio())
    }

    pub fn add_offset(self, delta: Self) -> Result<Self, PitchSpecError> {
        let total = self
            .total_cents()
            .checked_add(delta.total_cents())
            .ok_or(PitchSpecError::TotalShiftOutOfRange(i32::MAX))?;
        Self::from_total_cents(total)
    }

    pub fn negated(self) -> Self {
        Self {
            semitones: -self.semitones,
            cents: -self.cents,
        }
    }

    pub fn is_zero(self) -> bool {
        self.total_cents() == 0
    }

    pub fn is_octave_multiple(self) -> bool {
        let total = self.total_cents();
        total != 0 && total % 1200 == 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClipPitchRange {
    pub start_frame: u64,
    pub end_frame: u64,
    pub sample_rate_hz: u32,
}

impl ClipPitchRange {
    pub fn new(
        start_frame: u64,
        end_frame: u64,
        sample_rate_hz: u32,
    ) -> Result<Self, PitchSpecError> {
        if end_frame <= start_frame {
            return Err(PitchSpecError::InvalidFrameRange);
        }
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
            return Err(PitchSpecError::InvalidSampleRateHz(sample_rate_hz));
        }
        Ok(Self {
            start_frame,
            end_frame,
            sample_rate_hz,
        })
    }

    pub fn frame_count(self) -> u64 {
        self.end_frame - self.start_frame
    }

    pub fn duration_seconds(self) -> f64 {
        self.frame_count() as f64 / f64::from(self.sample_rate_hz)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioClipPitchMetadata {
    pub clip_id: String,
    pub offset: PitchOffset,
    pub algorithm: PitchAlgorithm,
    pub formant: FormantPolicy,
    pub reference_pitch_hz: f64,
    pub range: Option<ClipPitchRange>,
    pub locked: bool,
    pub revision: u64,
    pub tags: BTreeSet<String>,
}

impl AudioClipPitchMetadata {
    pub fn new(
        clip_id: impl Into<String>,
        offset: PitchOffset,
        algorithm: PitchAlgorithm,
        formant: FormantPolicy,
    ) -> Result<Self, PitchSpecError> {
        let clip_id = clip_id.into();
        let metadata = Self {
            clip_id,
            offset: offset.normalized(),
            algorithm,
            formant,
            reference_pitch_hz: DEFAULT_REFERENCE_PITCH_HZ,
            range: None,
            locked: false,
            revision: 1,
            tags: BTreeSet::new(),
        };
        metadata.validate()?;
        Ok(metadata)
    }

    pub fn validate(&self) -> Result<(), PitchSpecError> {
        if self.clip_id.trim().is_empty() {
            return Err(PitchSpecError::EmptyClipId);
        }
        PitchOffset::new(self.offset.semitones, self.offset.cents)?;
        self.formant.validate(self.algorithm)?;
        validate_reference_pitch_hz(self.reference_pitch_hz)?;
        if let Some(range) = self.range {
            ClipPitchRange::new(range.start_frame, range.end_frame, range.sample_rate_hz)?;
        }
        for tag in &self.tags {
            if tag.trim().is_empty() {
                return Err(PitchSpecError::EmptyTag);
            }
        }
        Ok(())
    }

    pub fn effective_pitch_ratio(&self) -> f64 {
        self.offset.pitch_ratio()
    }

    pub fn effective_formant_ratio(&self) -> f64 {
        self.formant
            .effective_formant_ratio(self.offset.total_cents())
    }

    pub fn with_range(mut self, range: ClipPitchRange) -> Result<Self, PitchSpecError> {
        ClipPitchRange::new(range.start_frame, range.end_frame, range.sample_rate_hz)?;
        self.range = Some(range);
        Ok(self)
    }

    pub fn with_reference_pitch_hz(mut self, hz: f64) -> Result<Self, PitchSpecError> {
        validate_reference_pitch_hz(hz)?;
        self.reference_pitch_hz = hz;
        Ok(self)
    }

    pub fn with_locked(mut self, locked: bool) -> Self {
        self.locked = locked;
        self
    }

    pub fn add_tag(&mut self, tag: impl Into<String>) -> Result<bool, PitchSpecError> {
        let tag = tag.into();
        if tag.trim().is_empty() {
            return Err(PitchSpecError::EmptyTag);
        }
        Ok(self.tags.insert(tag))
    }

    pub fn remove_tag(&mut self, tag: &str) -> bool {
        self.tags.remove(tag)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PitchMetadataAuditEntry {
    pub revision: u64,
    pub clip_id: String,
    pub previous_total_cents: i32,
    pub next_total_cents: i32,
    pub algorithm: PitchAlgorithm,
    pub formant_mode: FormantPreservationMode,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PitchSpecSnapshot {
    pub version: u32,
    pub entries: BTreeMap<String, AudioClipPitchMetadata>,
    pub default_reference_pitch_hz: f64,
}

#[derive(Debug, Clone)]
pub struct AudioClipPitchRegistry {
    clips: BTreeMap<String, AudioClipPitchMetadata>,
    audit_log: Vec<PitchMetadataAuditEntry>,
    default_reference_pitch_hz: f64,
}

impl Default for AudioClipPitchRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl AudioClipPitchRegistry {
    pub fn new() -> Self {
        Self {
            clips: BTreeMap::new(),
            audit_log: Vec::new(),
            default_reference_pitch_hz: DEFAULT_REFERENCE_PITCH_HZ,
        }
    }

    pub fn with_reference_pitch(hz: f64) -> Result<Self, PitchSpecError> {
        validate_reference_pitch_hz(hz)?;
        Ok(Self {
            clips: BTreeMap::new(),
            audit_log: Vec::new(),
            default_reference_pitch_hz: hz,
        })
    }

    pub fn default_reference_pitch_hz(&self) -> f64 {
        self.default_reference_pitch_hz
    }

    pub fn register(&mut self, metadata: AudioClipPitchMetadata) -> Result<(), PitchSpecError> {
        metadata.validate()?;
        if self.clips.contains_key(&metadata.clip_id) {
            return Err(PitchSpecError::DuplicateClipId(metadata.clip_id));
        }
        let id = metadata.clip_id.clone();
        self.audit_log.push(PitchMetadataAuditEntry {
            revision: metadata.revision,
            clip_id: id.clone(),
            previous_total_cents: 0,
            next_total_cents: metadata.offset.total_cents(),
            algorithm: metadata.algorithm,
            formant_mode: metadata.formant.mode,
            reason: String::from("注册初始移调元数据"),
        });
        self.clips.insert(id, metadata);
        Ok(())
    }

    pub fn get(&self, clip_id: &str) -> Option<&AudioClipPitchMetadata> {
        self.clips.get(clip_id)
    }

    pub fn remove(&mut self, clip_id: &str) -> Result<AudioClipPitchMetadata, PitchSpecError> {
        self.clips
            .remove(clip_id)
            .ok_or_else(|| PitchSpecError::ClipNotFound(String::from(clip_id)))
    }

    pub fn update_offset(
        &mut self,
        clip_id: &str,
        offset: PitchOffset,
        reason: &str,
    ) -> Result<u64, PitchSpecError> {
        validate_reason(reason)?;
        PitchOffset::new(offset.semitones, offset.cents)?;
        let clip = self
            .clips
            .get_mut(clip_id)
            .ok_or_else(|| PitchSpecError::ClipNotFound(String::from(clip_id)))?;
        if clip.locked {
            return Err(PitchSpecError::ClipLocked(String::from(clip_id)));
        }
        let prev = clip.offset.total_cents();
        let normalized = offset.normalized();
        clip.offset = normalized;
        clip.revision = clip.revision.saturating_add(1);
        let rev = clip.revision;
        let algorithm = clip.algorithm;
        let formant_mode = clip.formant.mode;
        self.audit_log.push(PitchMetadataAuditEntry {
            revision: rev,
            clip_id: String::from(clip_id),
            previous_total_cents: prev,
            next_total_cents: normalized.total_cents(),
            algorithm,
            formant_mode,
            reason: String::from(reason),
        });
        Ok(rev)
    }

    pub fn update_formant_policy(
        &mut self,
        clip_id: &str,
        policy: FormantPolicy,
        reason: &str,
    ) -> Result<u64, PitchSpecError> {
        validate_reason(reason)?;
        let clip = self
            .clips
            .get_mut(clip_id)
            .ok_or_else(|| PitchSpecError::ClipNotFound(String::from(clip_id)))?;
        if clip.locked {
            return Err(PitchSpecError::ClipLocked(String::from(clip_id)));
        }
        policy.validate(clip.algorithm)?;
        let total = clip.offset.total_cents();
        let algorithm = clip.algorithm;
        let formant_mode = policy.mode;
        clip.formant = policy;
        clip.revision = clip.revision.saturating_add(1);
        let rev = clip.revision;
        self.audit_log.push(PitchMetadataAuditEntry {
            revision: rev,
            clip_id: String::from(clip_id),
            previous_total_cents: total,
            next_total_cents: total,
            algorithm,
            formant_mode,
            reason: String::from(reason),
        });
        Ok(rev)
    }

    pub fn update_algorithm(
        &mut self,
        clip_id: &str,
        algorithm: PitchAlgorithm,
        reason: &str,
    ) -> Result<u64, PitchSpecError> {
        validate_reason(reason)?;
        let clip = self
            .clips
            .get_mut(clip_id)
            .ok_or_else(|| PitchSpecError::ClipNotFound(String::from(clip_id)))?;
        if clip.locked {
            return Err(PitchSpecError::ClipLocked(String::from(clip_id)));
        }
        clip.formant.validate(algorithm)?;
        let total = clip.offset.total_cents();
        let formant_mode = clip.formant.mode;
        clip.algorithm = algorithm;
        clip.revision = clip.revision.saturating_add(1);
        let rev = clip.revision;
        self.audit_log.push(PitchMetadataAuditEntry {
            revision: rev,
            clip_id: String::from(clip_id),
            previous_total_cents: total,
            next_total_cents: total,
            algorithm,
            formant_mode,
            reason: String::from(reason),
        });
        Ok(rev)
    }

    pub fn transpose_by(
        &mut self,
        clip_id: &str,
        delta: PitchOffset,
        reason: &str,
    ) -> Result<PitchOffset, PitchSpecError> {
        let current = self
            .clips
            .get(clip_id)
            .ok_or_else(|| PitchSpecError::ClipNotFound(String::from(clip_id)))?
            .offset;
        let next = current.add_offset(delta)?;
        self.update_offset(clip_id, next, reason)?;
        Ok(next)
    }

    pub fn transpose_by_tag(
        &mut self,
        tag: &str,
        delta: PitchOffset,
        reason: &str,
    ) -> Result<usize, PitchSpecError> {
        if tag.trim().is_empty() {
            return Err(PitchSpecError::EmptyTag);
        }
        validate_reason(reason)?;
        let ids: Vec<String> = self
            .clips
            .iter()
            .filter(|(_, clip)| !clip.locked && clip.tags.contains(tag))
            .map(|(id, _)| id.clone())
            .collect();
        let mut updates = Vec::with_capacity(ids.len());
        for id in &ids {
            if let Some(clip) = self.clips.get(id) {
                let next = clip.offset.add_offset(delta)?;
                updates.push((id.clone(), next));
            }
        }
        for (id, next) in &updates {
            self.update_offset(id, *next, reason)?;
        }
        Ok(updates.len())
    }

    pub fn reset_clip_pitch(&mut self, clip_id: &str, reason: &str) -> Result<(), PitchSpecError> {
        self.update_offset(clip_id, PitchOffset::zero(), reason)?;
        Ok(())
    }

    pub fn clips_by_algorithm(&self, algorithm: PitchAlgorithm) -> Vec<&AudioClipPitchMetadata> {
        self.clips
            .values()
            .filter(|clip| clip.algorithm == algorithm)
            .collect()
    }

    pub fn clips_by_formant_mode(
        &self,
        mode: FormantPreservationMode,
    ) -> Vec<&AudioClipPitchMetadata> {
        self.clips
            .values()
            .filter(|clip| clip.formant.mode == mode)
            .collect()
    }

    pub fn clips_with_tag(&self, tag: &str) -> Vec<&AudioClipPitchMetadata> {
        self.clips
            .values()
            .filter(|clip| clip.tags.contains(tag))
            .collect()
    }

    pub fn active_modified_count(&self) -> usize {
        self.clips
            .values()
            .filter(|clip| !clip.offset.is_zero())
            .count()
    }

    pub fn total_count(&self) -> usize {
        self.clips.len()
    }

    pub fn audit_entries(&self) -> &[PitchMetadataAuditEntry] {
        &self.audit_log
    }

    pub fn export_snapshot(&self) -> PitchSpecSnapshot {
        PitchSpecSnapshot {
            version: SNAPSHOT_SCHEMA_VERSION,
            entries: self.clips.clone(),
            default_reference_pitch_hz: self.default_reference_pitch_hz,
        }
    }

    pub fn import_snapshot(
        &mut self,
        snapshot: PitchSpecSnapshot,
    ) -> Result<usize, PitchSpecError> {
        if snapshot.version != SNAPSHOT_SCHEMA_VERSION {
            return Err(PitchSpecError::InvalidSnapshotVersion(snapshot.version));
        }
        if snapshot.entries.len() > MAX_SNAPSHOT_ENTRIES {
            return Err(PitchSpecError::SnapshotTooLarge);
        }
        validate_reference_pitch_hz(snapshot.default_reference_pitch_hz)?;
        for (key, entry) in &snapshot.entries {
            if key != &entry.clip_id {
                return Err(PitchSpecError::InvalidPolicyCombination(String::from(
                    "快照键值与音频片段标识不一致",
                )));
            }
            entry.validate()?;
        }
        let count = snapshot.entries.len();
        self.default_reference_pitch_hz = snapshot.default_reference_pitch_hz;
        self.clips = snapshot.entries;
        self.audit_log.clear();
        Ok(count)
    }
}

pub fn default_reference_pitch_hz() -> f64 {
    DEFAULT_REFERENCE_PITCH_HZ
}

pub fn semitones_cents_to_ratio(semitones: i32, cents: i32) -> Result<f64, PitchSpecError> {
    let offset = PitchOffset::new(semitones, cents)?;
    Ok(offset.pitch_ratio())
}

pub fn ratio_to_total_cents(ratio: f64) -> Result<i32, PitchSpecError> {
    if !ratio.is_finite() || ratio <= 0.0 {
        return Err(PitchSpecError::InvalidRatio);
    }
    let cents_f = CENTS_PER_OCTAVE * ratio.log2();
    if !cents_f.is_finite() {
        return Err(PitchSpecError::NonFiniteFloat);
    }
    let rounded = cents_f.round() as i32;
    if !(MIN_TOTAL_CENTS..=MAX_TOTAL_CENTS).contains(&rounded) {
        return Err(PitchSpecError::TotalShiftOutOfRange(rounded));
    }
    Ok(rounded)
}

pub fn hz_to_cents_deviation(measured_hz: f64, reference_hz: f64) -> Result<f64, PitchSpecError> {
    validate_reference_pitch_hz(reference_hz)?;
    if !measured_hz.is_finite() || measured_hz <= 0.0 {
        return Err(PitchSpecError::InvalidRatio);
    }
    let deviation = CENTS_PER_OCTAVE * (measured_hz / reference_hz).log2();
    if !deviation.is_finite() {
        return Err(PitchSpecError::NonFiniteFloat);
    }
    Ok(deviation)
}

pub fn recommend_algorithm(total_cents: i32, is_vocal_like: bool) -> PitchAlgorithm {
    let magnitude = total_cents.abs();
    if magnitude == 0 {
        PitchAlgorithm::Resample
    } else if is_vocal_like {
        if magnitude >= 700 {
            PitchAlgorithm::ElastiquePro
        } else {
            PitchAlgorithm::SpectralEnvelope
        }
    } else if magnitude <= 100 {
        PitchAlgorithm::PhaseVocoder
    } else {
        PitchAlgorithm::ElastiquePro
    }
}

pub fn recommend_formant_policy(total_cents: i32, is_vocal_like: bool) -> FormantPolicy {
    let magnitude = total_cents.abs();
    if magnitude == 0 {
        FormantPolicy::disabled()
    } else if is_vocal_like {
        FormantPolicy::preserve_default()
    } else if magnitude <= 200 {
        FormantPolicy::auto_default()
    } else {
        FormantPolicy::preserve_default()
    }
}

fn validate_reference_pitch_hz(hz: f64) -> Result<(), PitchSpecError> {
    if !hz.is_finite() {
        return Err(PitchSpecError::NonFiniteFloat);
    }
    if !(MIN_REFERENCE_PITCH_HZ..=MAX_REFERENCE_PITCH_HZ).contains(&hz) {
        return Err(PitchSpecError::InvalidReferencePitchHz);
    }
    Ok(())
}

fn validate_reason(reason: &str) -> Result<(), PitchSpecError> {
    if reason.trim().is_empty() {
        return Err(PitchSpecError::EmptyReason);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
