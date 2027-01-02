use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIN_CENTS: f64 = -100.0;
const MAX_CENTS: f64 = 100.0;
const MIN_FORMANT_SHIFT_SEMITONES: f64 = -12.0;
const MAX_FORMANT_SHIFT_SEMITONES: f64 = 12.0;
const DEFAULT_MAX_CLIPS_PER_TRACK: usize = 2048;
const MAX_UNDO_DEPTH: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum PitchAlgorithmMode {
    TapeResample,
    GranularTransient,
    #[default]
    PhaseVocoder,
    HarmonicFormant,
}

impl PitchAlgorithmMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::TapeResample => "磁带重采样",
            Self::GranularTransient => "颗粒瞬态",
            Self::PhaseVocoder => "相位声码器",
            Self::HarmonicFormant => "谐波共振峰",
        }
    }

    pub fn supports_formant_preserve(self) -> bool {
        matches!(self, Self::PhaseVocoder | Self::HarmonicFormant)
    }

    pub fn semitone_bounds(self) -> (f64, f64) {
        match self {
            Self::TapeResample => (-12.0, 12.0),
            Self::GranularTransient => (-24.0, 24.0),
            Self::PhaseVocoder => (-24.0, 24.0),
            Self::HarmonicFormant => (-18.0, 18.0),
        }
    }

    pub fn base_latency_ms(self) -> u32 {
        match self {
            Self::TapeResample => 0,
            Self::GranularTransient => 8,
            Self::PhaseVocoder => 24,
            Self::HarmonicFormant => 16,
        }
    }

    pub fn estimate_latency_samples(self, sample_rate_hz: u32) -> Result<u32, PitchSpecError> {
        if sample_rate_hz == 0 {
            return Err(PitchSpecError::SampleRateInvalid(sample_rate_hz));
        }
        let ms = u64::from(self.base_latency_ms());
        let sr = u64::from(sample_rate_hz);
        let samples = sr.saturating_mul(ms) / 1000;
        u32::try_from(samples).map_err(|_| PitchSpecError::SampleRateInvalid(sample_rate_hz))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormantConstraintKind {
    Disabled,
    PreserveAuto,
    ManualOffset,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ModeSwitchPolicy {
    StrictReject,
    #[default]
    AutoAdapt,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PitchSpecError {
    InvalidClipId,
    InvalidTrackId,
    ClipNotFound(ClipId),
    DuplicateClipId(ClipId),
    TrackProtected(TrackId),
    SemitoneOutOfRange {
        mode: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    CentsOutOfRange {
        value: f64,
        min: f64,
        max: f64,
    },
    FormantShiftOutOfRange {
        value: f64,
        min: f64,
        max: f64,
    },
    NonFiniteParameter(&'static str),
    FormantUnsupportedByMode {
        mode: &'static str,
    },
    FormantShiftDisabled,
    SampleRateInvalid(u32),
    MaxClipsPerTrackExceeded {
        track_id: TrackId,
        limit: usize,
    },
    RevisionConflict {
        expected: u64,
        actual: u64,
    },
    TransactionActive,
    NoActiveTransaction,
    NothingToUndo,
    NothingToRedo,
    InvalidClipRange {
        start_tick: u64,
        end_tick: u64,
    },
}

impl fmt::Display for PitchSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidClipId => write!(f, "音频片段编号必须大于零"),
            Self::InvalidTrackId => write!(f, "轨道编号必须大于零"),
            Self::ClipNotFound(id) => write!(f, "找不到指定的音频片段编号：{}", id.0),
            Self::DuplicateClipId(id) => write!(f, "音频片段编号重复：{}", id.0),
            Self::TrackProtected(id) => {
                write!(f, "目标轨道已锁定或已冻结，无法修改变调配置：{}", id.0)
            }
            Self::SemitoneOutOfRange {
                mode,
                value,
                min,
                max,
            } => write!(
                f,
                "算法模式“{}”下半音变调超出允许范围（{} 至 {}）：{}",
                mode, min, max, value
            ),
            Self::CentsOutOfRange { value, min, max } => {
                write!(f, "音分微调超出允许范围（{} 至 {}）：{}", min, max, value)
            }
            Self::FormantShiftOutOfRange { value, min, max } => {
                write!(f, "共振峰偏移超出允许范围（{} 至 {}）：{}", min, max, value)
            }
            Self::NonFiniteParameter(name) => write!(f, "参数包含非有限数值：{}", name),
            Self::FormantUnsupportedByMode { mode } => {
                write!(f, "当前算法模式不支持共振峰保持：{}", mode)
            }
            Self::FormantShiftDisabled => {
                write!(f, "未开启共振峰保持时禁止设置非零共振峰偏移")
            }
            Self::SampleRateInvalid(rate) => write!(f, "采样率必须大于零：{}", rate),
            Self::MaxClipsPerTrackExceeded { track_id, limit } => {
                write!(f, "轨道 {} 的音频片段数量超过上限：{}", track_id.0, limit)
            }
            Self::RevisionConflict { expected, actual } => {
                write!(f, "配置修订号冲突，期望 {} 实际 {}", expected, actual)
            }
            Self::TransactionActive => write!(f, "当前存在未提交的预览事务，请先提交或取消"),
            Self::NoActiveTransaction => write!(f, "当前没有正在进行的预览事务"),
            Self::NothingToUndo => write!(f, "撤销栈为空，无可撤销记录"),
            Self::NothingToRedo => write!(f, "重做栈为空，无可重做记录"),
            Self::InvalidClipRange {
                start_tick,
                end_tick,
            } => write!(
                f,
                "片段时间区间无效：起始 {} 必须小于结束 {}",
                start_tick, end_tick
            ),
        }
    }
}

impl std::error::Error for PitchSpecError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClipPitchConfig {
    pub semitones: f64,
    pub cents: f64,
    pub formant_preserve: bool,
    pub formant_shift_semitones: f64,
    pub algorithm: PitchAlgorithmMode,
}

impl Default for ClipPitchConfig {
    fn default() -> Self {
        Self {
            semitones: 0.0,
            cents: 0.0,
            formant_preserve: false,
            formant_shift_semitones: 0.0,
            algorithm: PitchAlgorithmMode::PhaseVocoder,
        }
    }
}

impl ClipPitchConfig {
    pub fn effective_semitones(&self) -> f64 {
        self.semitones + self.cents / 100.0
    }

    pub fn pitch_ratio(&self) -> f64 {
        2.0_f64.powf(self.effective_semitones() / 12.0)
    }

    pub fn formant_ratio(&self) -> f64 {
        if !self.formant_preserve {
            self.pitch_ratio()
        } else {
            2.0_f64.powf(self.formant_shift_semitones / 12.0)
        }
    }

    pub fn formant_constraint(&self) -> FormantConstraintKind {
        if !self.formant_preserve {
            FormantConstraintKind::Disabled
        } else if self.formant_shift_semitones.abs() <= f64::EPSILON {
            FormantConstraintKind::PreserveAuto
        } else {
            FormantConstraintKind::ManualOffset
        }
    }

    pub fn validate(&self) -> Result<(), PitchSpecError> {
        if !self.semitones.is_finite() {
            return Err(PitchSpecError::NonFiniteParameter("semitones"));
        }
        if !self.cents.is_finite() {
            return Err(PitchSpecError::NonFiniteParameter("cents"));
        }
        if !self.formant_shift_semitones.is_finite() {
            return Err(PitchSpecError::NonFiniteParameter(
                "formant_shift_semitones",
            ));
        }
        let (min_semi, max_semi) = self.algorithm.semitone_bounds();
        if self.semitones < min_semi || self.semitones > max_semi {
            return Err(PitchSpecError::SemitoneOutOfRange {
                mode: self.algorithm.label_zh(),
                value: self.semitones,
                min: min_semi,
                max: max_semi,
            });
        }
        if self.cents < MIN_CENTS || self.cents > MAX_CENTS {
            return Err(PitchSpecError::CentsOutOfRange {
                value: self.cents,
                min: MIN_CENTS,
                max: MAX_CENTS,
            });
        }
        if self.formant_preserve && !self.algorithm.supports_formant_preserve() {
            return Err(PitchSpecError::FormantUnsupportedByMode {
                mode: self.algorithm.label_zh(),
            });
        }
        if !self.formant_preserve && self.formant_shift_semitones.abs() > f64::EPSILON {
            return Err(PitchSpecError::FormantShiftDisabled);
        }
        if self.formant_shift_semitones < MIN_FORMANT_SHIFT_SEMITONES
            || self.formant_shift_semitones > MAX_FORMANT_SHIFT_SEMITONES
        {
            return Err(PitchSpecError::FormantShiftOutOfRange {
                value: self.formant_shift_semitones,
                min: MIN_FORMANT_SHIFT_SEMITONES,
                max: MAX_FORMANT_SHIFT_SEMITONES,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioClipPitchRecord {
    pub clip_id: ClipId,
    pub track_id: TrackId,
    pub start_tick: u64,
    pub end_tick: u64,
    pub sample_rate_hz: u32,
    pub config: ClipPitchConfig,
}

impl AudioClipPitchRecord {
    pub fn validate(&self) -> Result<(), PitchSpecError> {
        if self.clip_id.0 == 0 {
            return Err(PitchSpecError::InvalidClipId);
        }
        if self.track_id.0 == 0 {
            return Err(PitchSpecError::InvalidTrackId);
        }
        if self.start_tick >= self.end_tick {
            return Err(PitchSpecError::InvalidClipRange {
                start_tick: self.start_tick,
                end_tick: self.end_tick,
            });
        }
        if self.sample_rate_hz == 0 {
            return Err(PitchSpecError::SampleRateInvalid(self.sample_rate_hz));
        }
        self.config.validate()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModeSwitchPlan {
    pub clip_id: ClipId,
    pub from_mode: PitchAlgorithmMode,
    pub to_mode: PitchAlgorithmMode,
    pub adapted_config: ClipPitchConfig,
    pub formant_disabled: bool,
    pub formant_shift_reset: bool,
    pub semitones_clamped: bool,
    pub estimated_latency_samples: u32,
    pub latency_delta_samples: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModeSwitchAuditEntry {
    pub revision: u64,
    pub clip_id: ClipId,
    pub from_mode: PitchAlgorithmMode,
    pub to_mode: PitchAlgorithmMode,
    pub policy: ModeSwitchPolicy,
    pub formant_disabled: bool,
    pub formant_shift_reset: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PitchConfigDelta {
    pub revision: u64,
    pub label_zh: String,
    pub clip_id: ClipId,
    pub before: ClipPitchConfig,
    pub after: ClipPitchConfig,
}

#[derive(Debug, Clone, PartialEq)]
struct PreviewSession {
    base_revision: u64,
    clip_id: ClipId,
    original_config: ClipPitchConfig,
    staged_config: ClipPitchConfig,
}

#[derive(Debug, Clone)]
pub struct ClipPitchRegistry {
    clips: BTreeMap<ClipId, AudioClipPitchRecord>,
    protected_tracks: BTreeSet<TrackId>,
    track_clip_counts: BTreeMap<TrackId, usize>,
    undo_stack: Vec<PitchConfigDelta>,
    redo_stack: Vec<PitchConfigDelta>,
    audit_log: Vec<ModeSwitchAuditEntry>,
    preview: Option<PreviewSession>,
    revision: u64,
    max_clips_per_track: usize,
}

impl Default for ClipPitchRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl ClipPitchRegistry {
    pub fn new() -> Self {
        Self {
            clips: BTreeMap::new(),
            protected_tracks: BTreeSet::new(),
            track_clip_counts: BTreeMap::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            audit_log: Vec::new(),
            preview: None,
            revision: 0,
            max_clips_per_track: DEFAULT_MAX_CLIPS_PER_TRACK,
        }
    }

    pub fn with_max_clips_per_track(max_clips_per_track: usize) -> Self {
        let mut reg = Self::new();
        reg.max_clips_per_track = max_clips_per_track.max(1);
        reg
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn clip_count(&self) -> usize {
        self.clips.len()
    }

    pub fn track_clip_count(&self, track_id: TrackId) -> usize {
        self.track_clip_counts.get(&track_id).copied().unwrap_or(0)
    }

    pub fn audit_log(&self) -> &[ModeSwitchAuditEntry] {
        &self.audit_log
    }

    pub fn get_clip(&self, clip_id: ClipId) -> Option<&AudioClipPitchRecord> {
        self.clips.get(&clip_id)
    }

    pub fn protect_track(&mut self, track_id: TrackId) -> Result<(), PitchSpecError> {
        if track_id.0 == 0 {
            return Err(PitchSpecError::InvalidTrackId);
        }
        self.protected_tracks.insert(track_id);
        Ok(())
    }

    pub fn unprotect_track(&mut self, track_id: TrackId) -> Result<(), PitchSpecError> {
        if track_id.0 == 0 {
            return Err(PitchSpecError::InvalidTrackId);
        }
        self.protected_tracks.remove(&track_id);
        Ok(())
    }

    pub fn is_track_protected(&self, track_id: TrackId) -> bool {
        self.protected_tracks.contains(&track_id)
    }

    pub fn register_clip(&mut self, record: AudioClipPitchRecord) -> Result<(), PitchSpecError> {
        if self.preview.is_some() {
            return Err(PitchSpecError::TransactionActive);
        }
        record.validate()?;
        if self.clips.contains_key(&record.clip_id) {
            return Err(PitchSpecError::DuplicateClipId(record.clip_id));
        }
        let current_count = self.track_clip_count(record.track_id);
        if current_count >= self.max_clips_per_track {
            return Err(PitchSpecError::MaxClipsPerTrackExceeded {
                track_id: record.track_id,
                limit: self.max_clips_per_track,
            });
        }
        let track_id = record.track_id;
        let clip_id = record.clip_id;
        self.clips.insert(clip_id, record);
        self.track_clip_counts
            .insert(track_id, current_count.saturating_add(1));
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn plan_mode_switch(
        &self,
        clip_id: ClipId,
        target_mode: PitchAlgorithmMode,
        policy: ModeSwitchPolicy,
    ) -> Result<ModeSwitchPlan, PitchSpecError> {
        let record = self
            .clips
            .get(&clip_id)
            .ok_or(PitchSpecError::ClipNotFound(clip_id))?;
        if self.protected_tracks.contains(&record.track_id) {
            return Err(PitchSpecError::TrackProtected(record.track_id));
        }
        let from_mode = record.config.algorithm;
        let from_latency = from_mode.estimate_latency_samples(record.sample_rate_hz)?;
        let to_latency = target_mode.estimate_latency_samples(record.sample_rate_hz)?;
        let latency_delta_samples = i64::from(to_latency) - i64::from(from_latency);

        let mut adapted = record.config;
        adapted.algorithm = target_mode;
        let mut formant_disabled = false;
        let mut formant_shift_reset = false;
        let mut semitones_clamped = false;

        match policy {
            ModeSwitchPolicy::StrictReject => {
                adapted.validate()?;
            }
            ModeSwitchPolicy::AutoAdapt => {
                let (min_semi, max_semi) = target_mode.semitone_bounds();
                if adapted.semitones < min_semi {
                    adapted.semitones = min_semi;
                    semitones_clamped = true;
                } else if adapted.semitones > max_semi {
                    adapted.semitones = max_semi;
                    semitones_clamped = true;
                }
                if adapted.formant_preserve && !target_mode.supports_formant_preserve() {
                    adapted.formant_preserve = false;
                    formant_disabled = true;
                    if adapted.formant_shift_semitones.abs() > f64::EPSILON {
                        adapted.formant_shift_semitones = 0.0;
                        formant_shift_reset = true;
                    }
                }
                adapted.validate()?;
            }
        }

        Ok(ModeSwitchPlan {
            clip_id,
            from_mode,
            to_mode: target_mode,
            adapted_config: adapted,
            formant_disabled,
            formant_shift_reset,
            semitones_clamped,
            estimated_latency_samples: to_latency,
            latency_delta_samples,
        })
    }

    pub fn set_semitones(
        &mut self,
        clip_id: ClipId,
        semitones: f64,
        cents: f64,
        expected_revision: u64,
    ) -> Result<u64, PitchSpecError> {
        self.ensure_writable_revision(expected_revision)?;
        let before = self.ensure_editable_clip_config(clip_id)?;
        let mut after = before;
        after.semitones = semitones;
        after.cents = cents;
        after.validate()?;
        Ok(self.commit_delta("调整半音变调", clip_id, before, after))
    }

    pub fn set_formant_preserve(
        &mut self,
        clip_id: ClipId,
        preserve: bool,
        formant_shift_semitones: f64,
        expected_revision: u64,
    ) -> Result<u64, PitchSpecError> {
        self.ensure_writable_revision(expected_revision)?;
        let before = self.ensure_editable_clip_config(clip_id)?;
        let mut after = before;
        after.formant_preserve = preserve;
        after.formant_shift_semitones = if preserve {
            formant_shift_semitones
        } else if formant_shift_semitones.abs() > f64::EPSILON {
            return Err(PitchSpecError::FormantShiftDisabled);
        } else {
            0.0
        };
        after.validate()?;
        Ok(self.commit_delta("切换共振峰保持", clip_id, before, after))
    }

    pub fn switch_algorithm(
        &mut self,
        clip_id: ClipId,
        target_mode: PitchAlgorithmMode,
        policy: ModeSwitchPolicy,
        expected_revision: u64,
    ) -> Result<ModeSwitchPlan, PitchSpecError> {
        self.ensure_writable_revision(expected_revision)?;
        let plan = self.plan_mode_switch(clip_id, target_mode, policy)?;
        let before = self.ensure_editable_clip_config(clip_id)?;
        let next_rev = self.commit_delta("切换变调算法模式", clip_id, before, plan.adapted_config);
        self.audit_log.push(ModeSwitchAuditEntry {
            revision: next_rev,
            clip_id,
            from_mode: plan.from_mode,
            to_mode: plan.to_mode,
            policy,
            formant_disabled: plan.formant_disabled,
            formant_shift_reset: plan.formant_shift_reset,
        });
        Ok(plan)
    }

    pub fn begin_preview(
        &mut self,
        clip_id: ClipId,
        expected_revision: u64,
    ) -> Result<(), PitchSpecError> {
        self.ensure_writable_revision(expected_revision)?;
        let original = self.ensure_editable_clip_config(clip_id)?;
        self.preview = Some(PreviewSession {
            base_revision: self.revision,
            clip_id,
            original_config: original,
            staged_config: original,
        });
        Ok(())
    }

    pub fn update_preview(&mut self, staged_config: ClipPitchConfig) -> Result<(), PitchSpecError> {
        staged_config.validate()?;
        let session = self
            .preview
            .as_mut()
            .ok_or(PitchSpecError::NoActiveTransaction)?;
        session.staged_config = staged_config;
        Ok(())
    }

    pub fn commit_preview(&mut self, label_zh: &str) -> Result<u64, PitchSpecError> {
        let session = self
            .preview
            .take()
            .ok_or(PitchSpecError::NoActiveTransaction)?;
        if session.base_revision != self.revision {
            return Err(PitchSpecError::RevisionConflict {
                expected: session.base_revision,
                actual: self.revision,
            });
        }
        Ok(self.commit_delta(
            label_zh,
            session.clip_id,
            session.original_config,
            session.staged_config,
        ))
    }

    pub fn cancel_preview(&mut self) -> Result<(), PitchSpecError> {
        if self.preview.take().is_none() {
            return Err(PitchSpecError::NoActiveTransaction);
        }
        Ok(())
    }

    pub fn undo(&mut self) -> Result<PitchConfigDelta, PitchSpecError> {
        if self.preview.is_some() {
            return Err(PitchSpecError::TransactionActive);
        }
        let delta = self.undo_stack.pop().ok_or(PitchSpecError::NothingToUndo)?;
        let record = self
            .clips
            .get_mut(&delta.clip_id)
            .ok_or(PitchSpecError::ClipNotFound(delta.clip_id))?;
        record.config = delta.before;
        self.revision = self.revision.saturating_add(1);
        self.redo_stack.push(delta.clone());
        Ok(delta)
    }

    pub fn redo(&mut self) -> Result<PitchConfigDelta, PitchSpecError> {
        if self.preview.is_some() {
            return Err(PitchSpecError::TransactionActive);
        }
        let delta = self.redo_stack.pop().ok_or(PitchSpecError::NothingToRedo)?;
        let record = self
            .clips
            .get_mut(&delta.clip_id)
            .ok_or(PitchSpecError::ClipNotFound(delta.clip_id))?;
        record.config = delta.after;
        self.revision = self.revision.saturating_add(1);
        self.undo_stack.push(delta.clone());
        Ok(delta)
    }

    pub fn total_latency_samples_for_track(&self, track_id: TrackId) -> u64 {
        let mut max_latency = 0_u64;
        for record in self.clips.values() {
            if record.track_id == track_id {
                if let Ok(lat) = record
                    .config
                    .algorithm
                    .estimate_latency_samples(record.sample_rate_hz)
                {
                    max_latency = max_latency.max(u64::from(lat));
                }
            }
        }
        max_latency
    }

    fn ensure_writable_revision(&self, expected_revision: u64) -> Result<(), PitchSpecError> {
        if self.preview.is_some() {
            return Err(PitchSpecError::TransactionActive);
        }
        if self.revision != expected_revision {
            return Err(PitchSpecError::RevisionConflict {
                expected: expected_revision,
                actual: self.revision,
            });
        }
        Ok(())
    }

    fn ensure_editable_clip_config(
        &self,
        clip_id: ClipId,
    ) -> Result<ClipPitchConfig, PitchSpecError> {
        let record = self
            .clips
            .get(&clip_id)
            .ok_or(PitchSpecError::ClipNotFound(clip_id))?;
        if self.protected_tracks.contains(&record.track_id) {
            return Err(PitchSpecError::TrackProtected(record.track_id));
        }
        Ok(record.config)
    }

    fn commit_delta(
        &mut self,
        label_zh: &str,
        clip_id: ClipId,
        before: ClipPitchConfig,
        after: ClipPitchConfig,
    ) -> u64 {
        if let Some(record) = self.clips.get_mut(&clip_id) {
            record.config = after;
        }
        self.revision = self.revision.saturating_add(1);
        let delta = PitchConfigDelta {
            revision: self.revision,
            label_zh: label_zh.to_owned(),
            clip_id,
            before,
            after,
        };
        if self.undo_stack.len() >= MAX_UNDO_DEPTH {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(delta);
        self.redo_stack.clear();
        self.revision
    }
}

#[cfg(test)]
mod tests;
