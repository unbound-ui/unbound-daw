use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const PPQ_BASE: u64 = 960;
const MIN_STEP_COUNT: usize = 1;
const MAX_STEP_COUNT: usize = 64;
const MAX_TIMING_OFFSET_TICKS: i64 = 480;
const MAX_VELOCITY_SCALE_BPS: u32 = 20_000;
const MIN_DURATION_SCALE_BPS: u32 = 500;
const MAX_DURATION_SCALE_BPS: u32 = 40_000;
const BPS_UNIT: u32 = 10_000;
const MAX_HUMANIZE_TIMING_TICKS: u32 = 120;
const MAX_HUMANIZE_VELOCITY: u8 = 40;
const MIN_LEGACY_PPQ: u32 = 1;
const MAX_LEGACY_PPQ: u32 = 9600;
const MIN_SWING_PERCENT_BPS: u32 = 5_000;
const MAX_SWING_PERCENT_BPS: u32 = 7_500;
const CHANNEL_TAG_TIMING: u64 = 0x54_49_4D_45;
const CHANNEL_TAG_VELOCITY: u64 = 0x56_45_4C_4F;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GrooveExtractQuantizeError {
    UnsupportedPpq { actual: u32 },
    InvalidStepCount { steps: usize },
    EmptySourceNotes,
    InvalidTemplateName,
    InvalidTemplateId,
    InvalidReferenceVelocity { velocity: u8 },
    TimingOffsetOutOfRange { offset_ticks: i64, limit_ticks: i64 },
    VelocityScaleOutOfRange { scale_bps: u32 },
    DurationScaleOutOfRange { scale_bps: u32 },
    StrengthOutOfRange { field: &'static str, value_bps: u32 },
    HumanizeTimingOutOfRange { ticks: u32 },
    HumanizeVelocityOutOfRange { amount: u8 },
    ConfidenceOutOfRange { confidence_bps: u32 },
    DuplicateNoteId { note_id: u64 },
    DuplicateTemplateId { template_id: String },
    TemplateNotFound { template_id: String },
    ClipNotBound { clip_id: u64 },
    NoteVelocityInvalid { note_id: u64, velocity: u8 },
    NoteDurationZero { note_id: u64 },
    NotePitchOutOfRange { note_id: u64, pitch: u8 },
    InvalidSwingPercent { percent_bps: u32 },
    TemplatePpqMismatch { actual: u64, expected: u64 },
    TemplateCompareMismatch { left: String, right: String },
    InvalidSnapDistance { distance_ticks: i64 },
    TickOverflow,
}

impl fmt::Display for GrooveExtractQuantizeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedPpq { actual } => {
                write!(f, "不支持的 PPQ 基准值：{actual}（允许范围 1..=9600）")
            }
            Self::InvalidStepCount { steps } => {
                write!(f, "律动模板步数无效：{steps}（允许范围 1..=64）")
            }
            Self::EmptySourceNotes => {
                write!(f, "源音符列表为空，无法提取律动模板")
            }
            Self::InvalidTemplateName => {
                write!(f, "律动模板名称不能为空")
            }
            Self::InvalidTemplateId => {
                write!(f, "律动模板标识不能为空")
            }
            Self::InvalidReferenceVelocity { velocity } => {
                write!(f, "参考力度无效：{velocity}（允许范围 1..=127）")
            }
            Self::TimingOffsetOutOfRange {
                offset_ticks,
                limit_ticks,
            } => {
                write!(
                    f,
                    "微时值偏移超出允许范围：{offset_ticks} ticks（上限 ±{limit_ticks}）"
                )
            }
            Self::VelocityScaleOutOfRange { scale_bps } => {
                write!(
                    f,
                    "力度权重缩放超出允许范围：{scale_bps} bps（允许范围 0..=20000）"
                )
            }
            Self::DurationScaleOutOfRange { scale_bps } => {
                write!(
                    f,
                    "时值缩放超出允许范围：{scale_bps} bps（允许范围 500..=40000）"
                )
            }
            Self::StrengthOutOfRange { field, value_bps } => {
                write!(
                    f,
                    "{field}混合强度超出允许范围：{value_bps} bps（允许范围 0..=10000）"
                )
            }
            Self::HumanizeTimingOutOfRange { ticks } => {
                write!(f, "人性化时值抖动超出上限：{ticks} ticks（上限 120）")
            }
            Self::HumanizeVelocityOutOfRange { amount } => {
                write!(f, "人性化力度抖动超出上限：{amount}（上限 40）")
            }
            Self::ConfidenceOutOfRange { confidence_bps } => {
                write!(
                    f,
                    "步骤置信度超出允许范围：{confidence_bps} bps（允许范围 0..=10000）"
                )
            }
            Self::DuplicateNoteId { note_id } => {
                write!(f, "源音符存在重复标识：{note_id}")
            }
            Self::DuplicateTemplateId { template_id } => {
                write!(f, "律动池中已存在模板标识：{template_id}")
            }
            Self::TemplateNotFound { template_id } => {
                write!(f, "律动池中未找到模板：{template_id}")
            }
            Self::ClipNotBound { clip_id } => {
                write!(f, "片段 {clip_id} 尚未绑定律动模板")
            }
            Self::NoteVelocityInvalid { note_id, velocity } => {
                write!(f, "音符 {note_id} 力度无效：{velocity}（允许范围 1..=127）")
            }
            Self::NoteDurationZero { note_id } => {
                write!(f, "音符 {note_id} 时值必须大于 0")
            }
            Self::NotePitchOutOfRange { note_id, pitch } => {
                write!(f, "音符 {note_id} 音高无效：{pitch}（允许范围 0..=127）")
            }
            Self::InvalidSwingPercent { percent_bps } => {
                write!(f, "摇摆比例无效：{percent_bps} bps（允许范围 5000..=7500）")
            }
            Self::TemplatePpqMismatch { actual, expected } => {
                write!(f, "律动模板 PPQ 基准不一致：实际 {actual}，要求 {expected}")
            }
            Self::TemplateCompareMismatch { left, right } => {
                write!(f, "模板对比参数不一致：{left} 与 {right} 的网格或步数不同")
            }
            Self::InvalidSnapDistance { distance_ticks } => {
                write!(
                    f,
                    "吸附窗口无效：{distance_ticks} ticks（允许范围 0..=480）"
                )
            }
            Self::TickOverflow => {
                write!(f, "时间刻度计算发生溢出")
            }
        }
    }
}

impl Error for GrooveExtractQuantizeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum QuantizeGrid {
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    SixtyFourth,
    QuarterTriplet,
    EighthTriplet,
    SixteenthTriplet,
    ThirtySecondTriplet,
    SixtyFourthTriplet,
}

impl QuantizeGrid {
    pub fn step_ticks(self) -> u64 {
        match self {
            Self::Quarter => PPQ_BASE,
            Self::Eighth => PPQ_BASE / 2,
            Self::Sixteenth => PPQ_BASE / 4,
            Self::ThirtySecond => PPQ_BASE / 8,
            Self::SixtyFourth => PPQ_BASE / 16,
            Self::QuarterTriplet => (PPQ_BASE * 2) / 3,
            Self::EighthTriplet => PPQ_BASE / 3,
            Self::SixteenthTriplet => PPQ_BASE / 6,
            Self::ThirtySecondTriplet => PPQ_BASE / 12,
            Self::SixtyFourthTriplet => PPQ_BASE / 24,
        }
    }

    pub fn is_triplet(self) -> bool {
        matches!(
            self,
            Self::QuarterTriplet
                | Self::EighthTriplet
                | Self::SixteenthTriplet
                | Self::ThirtySecondTriplet
                | Self::SixtyFourthTriplet
        )
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Quarter => "四分音符",
            Self::Eighth => "八分音符",
            Self::Sixteenth => "十六分音符",
            Self::ThirtySecond => "三十二分音符",
            Self::SixtyFourth => "六十四分音符",
            Self::QuarterTriplet => "四分三连音",
            Self::EighthTriplet => "八分三连音",
            Self::SixteenthTriplet => "十六分三连音",
            Self::ThirtySecondTriplet => "三十二分三连音",
            Self::SixtyFourthTriplet => "六十四分三连音",
        }
    }

    pub fn all() -> [Self; 10] {
        [
            Self::Quarter,
            Self::Eighth,
            Self::Sixteenth,
            Self::ThirtySecond,
            Self::SixtyFourth,
            Self::QuarterTriplet,
            Self::EighthTriplet,
            Self::SixteenthTriplet,
            Self::ThirtySecondTriplet,
            Self::SixtyFourthTriplet,
        ]
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceMidiNote {
    pub note_id: u64,
    pub pitch: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub velocity: u8,
}

impl SourceMidiNote {
    pub fn validate(&self) -> Result<(), GrooveExtractQuantizeError> {
        if self.pitch > 127 {
            return Err(GrooveExtractQuantizeError::NotePitchOutOfRange {
                note_id: self.note_id,
                pitch: self.pitch,
            });
        }
        if self.velocity == 0 || self.velocity > 127 {
            return Err(GrooveExtractQuantizeError::NoteVelocityInvalid {
                note_id: self.note_id,
                velocity: self.velocity,
            });
        }
        if self.duration_ticks == 0 {
            return Err(GrooveExtractQuantizeError::NoteDurationZero {
                note_id: self.note_id,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GrooveStepSample {
    pub timing_offset_ticks: i64,
    pub velocity_weight_bps: u32,
    pub duration_scale_bps: u32,
    pub hit_count: u32,
    pub confidence_bps: u32,
}

impl GrooveStepSample {
    pub fn neutral() -> Self {
        Self {
            timing_offset_ticks: 0,
            velocity_weight_bps: BPS_UNIT,
            duration_scale_bps: BPS_UNIT,
            hit_count: 0,
            confidence_bps: 0,
        }
    }

    pub fn validate(&self) -> Result<(), GrooveExtractQuantizeError> {
        if self.timing_offset_ticks.abs() > MAX_TIMING_OFFSET_TICKS {
            return Err(GrooveExtractQuantizeError::TimingOffsetOutOfRange {
                offset_ticks: self.timing_offset_ticks,
                limit_ticks: MAX_TIMING_OFFSET_TICKS,
            });
        }
        if self.velocity_weight_bps > MAX_VELOCITY_SCALE_BPS {
            return Err(GrooveExtractQuantizeError::VelocityScaleOutOfRange {
                scale_bps: self.velocity_weight_bps,
            });
        }
        if self.duration_scale_bps < MIN_DURATION_SCALE_BPS
            || self.duration_scale_bps > MAX_DURATION_SCALE_BPS
        {
            return Err(GrooveExtractQuantizeError::DurationScaleOutOfRange {
                scale_bps: self.duration_scale_bps,
            });
        }
        if self.confidence_bps > BPS_UNIT {
            return Err(GrooveExtractQuantizeError::ConfidenceOutOfRange {
                confidence_bps: self.confidence_bps,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrooveTemplateSpec {
    pub template_id: String,
    pub name: String,
    pub ppq: u64,
    pub grid: QuantizeGrid,
    pub steps: Vec<GrooveStepSample>,
    pub reference_velocity: u8,
    pub extracted_note_count: usize,
}

impl GrooveTemplateSpec {
    pub fn validate(&self) -> Result<(), GrooveExtractQuantizeError> {
        if self.template_id.trim().is_empty() {
            return Err(GrooveExtractQuantizeError::InvalidTemplateId);
        }
        if self.name.trim().is_empty() {
            return Err(GrooveExtractQuantizeError::InvalidTemplateName);
        }
        if self.ppq != PPQ_BASE {
            return Err(GrooveExtractQuantizeError::TemplatePpqMismatch {
                actual: self.ppq,
                expected: PPQ_BASE,
            });
        }
        if self.steps.len() < MIN_STEP_COUNT || self.steps.len() > MAX_STEP_COUNT {
            return Err(GrooveExtractQuantizeError::InvalidStepCount {
                steps: self.steps.len(),
            });
        }
        if self.reference_velocity == 0 || self.reference_velocity > 127 {
            return Err(GrooveExtractQuantizeError::InvalidReferenceVelocity {
                velocity: self.reference_velocity,
            });
        }
        for step in &self.steps {
            step.validate()?;
        }
        Ok(())
    }

    pub fn cycle_ticks(&self) -> Result<u64, GrooveExtractQuantizeError> {
        self.validate()?;
        self.grid
            .step_ticks()
            .checked_mul(self.steps.len() as u64)
            .ok_or(GrooveExtractQuantizeError::TickOverflow)
    }

    pub fn populated_step_count(&self) -> usize {
        self.steps.iter().filter(|step| step.hit_count > 0).count()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrooveExtractionConfig {
    pub template_id: String,
    pub name: String,
    pub grid: QuantizeGrid,
    pub step_count: usize,
    pub max_snap_distance_ticks: i64,
    pub reference_velocity: Option<u8>,
    pub normalize_velocity_weights: bool,
    pub fill_missing_with_neutral: bool,
    pub min_hits_per_step: u32,
    pub source_ppq: u32,
}

impl GrooveExtractionConfig {
    pub fn default_16th(template_id: String, name: String) -> Self {
        Self {
            template_id,
            name,
            grid: QuantizeGrid::Sixteenth,
            step_count: 16,
            max_snap_distance_ticks: 120,
            reference_velocity: None,
            normalize_velocity_weights: true,
            fill_missing_with_neutral: true,
            min_hits_per_step: 1,
            source_ppq: PPQ_BASE as u32,
        }
    }

    pub fn validate(&self) -> Result<(), GrooveExtractQuantizeError> {
        if self.template_id.trim().is_empty() {
            return Err(GrooveExtractQuantizeError::InvalidTemplateId);
        }
        if self.name.trim().is_empty() {
            return Err(GrooveExtractQuantizeError::InvalidTemplateName);
        }
        if self.source_ppq < MIN_LEGACY_PPQ || self.source_ppq > MAX_LEGACY_PPQ {
            return Err(GrooveExtractQuantizeError::UnsupportedPpq {
                actual: self.source_ppq,
            });
        }
        if self.step_count < MIN_STEP_COUNT || self.step_count > MAX_STEP_COUNT {
            return Err(GrooveExtractQuantizeError::InvalidStepCount {
                steps: self.step_count,
            });
        }
        if self.max_snap_distance_ticks < 0
            || self.max_snap_distance_ticks > MAX_TIMING_OFFSET_TICKS
        {
            return Err(GrooveExtractQuantizeError::InvalidSnapDistance {
                distance_ticks: self.max_snap_distance_ticks,
            });
        }
        if let Some(velocity) = self.reference_velocity
            && (velocity == 0 || velocity > 127)
        {
            return Err(GrooveExtractQuantizeError::InvalidReferenceVelocity { velocity });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GrooveBlendParams {
    pub quantize_strength_bps: u32,
    pub timing_strength_bps: u32,
    pub velocity_strength_bps: u32,
    pub duration_strength_bps: u32,
    pub humanize_timing_ticks: u32,
    pub humanize_velocity: u8,
    pub seed: u64,
    pub clamp_negative_to_zero: bool,
}

impl GrooveBlendParams {
    pub fn neutral() -> Self {
        Self {
            quantize_strength_bps: 0,
            timing_strength_bps: 0,
            velocity_strength_bps: 0,
            duration_strength_bps: 0,
            humanize_timing_ticks: 0,
            humanize_velocity: 0,
            seed: 0,
            clamp_negative_to_zero: true,
        }
    }

    pub fn full_groove(seed: u64) -> Self {
        Self {
            quantize_strength_bps: BPS_UNIT,
            timing_strength_bps: BPS_UNIT,
            velocity_strength_bps: BPS_UNIT,
            duration_strength_bps: BPS_UNIT,
            humanize_timing_ticks: 0,
            humanize_velocity: 0,
            seed,
            clamp_negative_to_zero: true,
        }
    }

    pub fn validate(&self) -> Result<(), GrooveExtractQuantizeError> {
        validate_strength("量化", self.quantize_strength_bps)?;
        validate_strength("时值偏移", self.timing_strength_bps)?;
        validate_strength("力度权重", self.velocity_strength_bps)?;
        validate_strength("时值缩放", self.duration_strength_bps)?;
        if self.humanize_timing_ticks > MAX_HUMANIZE_TIMING_TICKS {
            return Err(GrooveExtractQuantizeError::HumanizeTimingOutOfRange {
                ticks: self.humanize_timing_ticks,
            });
        }
        if self.humanize_velocity > MAX_HUMANIZE_VELOCITY {
            return Err(GrooveExtractQuantizeError::HumanizeVelocityOutOfRange {
                amount: self.humanize_velocity,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipGrooveBinding {
    pub clip_id: u64,
    pub template_id: String,
    pub blend: GrooveBlendParams,
    pub enabled: bool,
    pub phase_offset_steps: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppliedMidiNote {
    pub note_id: u64,
    pub pitch: u8,
    pub original_start_tick: u64,
    pub applied_start_tick: u64,
    pub timing_delta_ticks: i64,
    pub original_duration_ticks: u64,
    pub applied_duration_ticks: u64,
    pub original_velocity: u8,
    pub applied_velocity: u8,
    pub step_index: usize,
    pub grid_anchor_tick: u64,
    pub humanize_timing_delta: i64,
    pub humanize_velocity_delta: i16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrooveApplicationReport {
    pub template_id: String,
    pub applied_notes: Vec<AppliedMidiNote>,
    pub max_abs_timing_delta_ticks: u64,
    pub mean_abs_timing_delta_ticks: u64,
    pub velocity_changed_count: usize,
    pub clamped_start_count: usize,
    pub skipped_steps: BTreeSet<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrooveTemplateDiff {
    pub left_id: String,
    pub right_id: String,
    pub step_count: usize,
    pub max_abs_timing_diff_ticks: u64,
    pub max_abs_velocity_diff_bps: u32,
    pub changed_step_indices: BTreeSet<usize>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GroovePoolSpec {
    templates: BTreeMap<String, GrooveTemplateSpec>,
    bindings: BTreeMap<u64, ClipGrooveBinding>,
}

impl GroovePoolSpec {
    pub fn new() -> Self {
        Self {
            templates: BTreeMap::new(),
            bindings: BTreeMap::new(),
        }
    }

    pub fn insert_template(
        &mut self,
        template: GrooveTemplateSpec,
    ) -> Result<(), GrooveExtractQuantizeError> {
        template.validate()?;
        if self.templates.contains_key(&template.template_id) {
            return Err(GrooveExtractQuantizeError::DuplicateTemplateId {
                template_id: template.template_id,
            });
        }
        self.templates
            .insert(template.template_id.clone(), template);
        Ok(())
    }

    pub fn upsert_template(
        &mut self,
        template: GrooveTemplateSpec,
    ) -> Result<(), GrooveExtractQuantizeError> {
        template.validate()?;
        self.templates
            .insert(template.template_id.clone(), template);
        Ok(())
    }

    pub fn get_template(&self, template_id: &str) -> Option<&GrooveTemplateSpec> {
        self.templates.get(template_id)
    }

    pub fn remove_template(&mut self, template_id: &str) -> Option<GrooveTemplateSpec> {
        self.bindings
            .retain(|_, binding| binding.template_id != template_id);
        self.templates.remove(template_id)
    }

    pub fn template_ids(&self) -> Vec<String> {
        self.templates.keys().cloned().collect()
    }

    pub fn bind_clip(
        &mut self,
        binding: ClipGrooveBinding,
    ) -> Result<(), GrooveExtractQuantizeError> {
        if !self.templates.contains_key(&binding.template_id) {
            return Err(GrooveExtractQuantizeError::TemplateNotFound {
                template_id: binding.template_id,
            });
        }
        binding.blend.validate()?;
        self.bindings.insert(binding.clip_id, binding);
        Ok(())
    }

    pub fn unbind_clip(&mut self, clip_id: u64) -> Option<ClipGrooveBinding> {
        self.bindings.remove(&clip_id)
    }

    pub fn get_binding(&self, clip_id: u64) -> Option<&ClipGrooveBinding> {
        self.bindings.get(&clip_id)
    }

    pub fn bound_clips_for_template(&self, template_id: &str) -> BTreeSet<u64> {
        self.bindings
            .iter()
            .filter(|(_, binding)| binding.template_id == template_id)
            .map(|(clip_id, _)| *clip_id)
            .collect()
    }

    pub fn apply_to_clip(
        &self,
        clip_id: u64,
        notes: &[SourceMidiNote],
    ) -> Result<GrooveApplicationReport, GrooveExtractQuantizeError> {
        let binding = self
            .bindings
            .get(&clip_id)
            .ok_or(GrooveExtractQuantizeError::ClipNotBound { clip_id })?;
        let template = self.templates.get(&binding.template_id).ok_or_else(|| {
            GrooveExtractQuantizeError::TemplateNotFound {
                template_id: binding.template_id.clone(),
            }
        })?;
        if !binding.enabled {
            return apply_groove_to_notes(
                template,
                notes,
                &GrooveBlendParams::neutral(),
                binding.phase_offset_steps,
            );
        }
        apply_groove_to_notes(template, notes, &binding.blend, binding.phase_offset_steps)
    }

    pub fn commit_clip_notes(
        &self,
        clip_id: u64,
        notes: &[SourceMidiNote],
    ) -> Result<Vec<SourceMidiNote>, GrooveExtractQuantizeError> {
        let report = self.apply_to_clip(clip_id, notes)?;
        Ok(commit_applied_notes(&report))
    }
}

#[derive(Default)]
struct StepAccumulator {
    timing_sum: i128,
    velocity_sum: u128,
    duration_sum: u128,
    hit_count: u32,
}

fn validate_strength(
    field: &'static str,
    value_bps: u32,
) -> Result<(), GrooveExtractQuantizeError> {
    if value_bps > BPS_UNIT {
        return Err(GrooveExtractQuantizeError::StrengthOutOfRange { field, value_bps });
    }
    Ok(())
}

fn div_round_i128(numerator: i128, denominator: i128) -> i128 {
    let half = denominator / 2;
    if numerator >= 0 {
        (numerator + half) / denominator
    } else {
        (numerator - half) / denominator
    }
}

fn div_round_u128(numerator: u128, denominator: u128) -> u128 {
    (numerator + denominator / 2) / denominator
}

fn clamp_i64(value: i128, min: i64, max: i64) -> i64 {
    if value < i128::from(min) {
        min
    } else if value > i128::from(max) {
        max
    } else {
        value as i64
    }
}

fn clamp_u32(value: u128, min: u32, max: u32) -> u32 {
    if value < u128::from(min) {
        min
    } else if value > u128::from(max) {
        max
    } else {
        value as u32
    }
}

fn clamp_u64_min(value: u128, min: u64) -> Result<u64, GrooveExtractQuantizeError> {
    if value < u128::from(min) {
        Ok(min)
    } else {
        u64::try_from(value).map_err(|_| GrooveExtractQuantizeError::TickOverflow)
    }
}

fn ensure_unique_valid_notes(notes: &[SourceMidiNote]) -> Result<(), GrooveExtractQuantizeError> {
    let mut seen = BTreeSet::new();
    for note in notes {
        note.validate()?;
        if !seen.insert(note.note_id) {
            return Err(GrooveExtractQuantizeError::DuplicateNoteId {
                note_id: note.note_id,
            });
        }
    }
    Ok(())
}

pub fn normalize_legacy_tick(
    raw_tick: i64,
    source_ppq: u32,
) -> Result<i64, GrooveExtractQuantizeError> {
    if source_ppq < MIN_LEGACY_PPQ || source_ppq > MAX_LEGACY_PPQ {
        return Err(GrooveExtractQuantizeError::UnsupportedPpq { actual: source_ppq });
    }
    let numerator = i128::from(raw_tick) * i128::from(PPQ_BASE);
    let rounded = div_round_i128(numerator, i128::from(source_ppq));
    i64::try_from(rounded).map_err(|_| GrooveExtractQuantizeError::TickOverflow)
}

pub fn normalize_legacy_unsigned_tick(
    raw_tick: u64,
    source_ppq: u32,
) -> Result<u64, GrooveExtractQuantizeError> {
    if source_ppq < MIN_LEGACY_PPQ || source_ppq > MAX_LEGACY_PPQ {
        return Err(GrooveExtractQuantizeError::UnsupportedPpq { actual: source_ppq });
    }
    let numerator = u128::from(raw_tick) * u128::from(PPQ_BASE);
    let rounded = div_round_u128(numerator, u128::from(source_ppq));
    u64::try_from(rounded).map_err(|_| GrooveExtractQuantizeError::TickOverflow)
}

pub fn splitmix64(mut state: u64) -> u64 {
    state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

pub fn deterministic_signed_offset(
    seed: u64,
    note_id: u64,
    step_index: usize,
    channel_tag: u64,
    max_abs: i64,
) -> i64 {
    if max_abs <= 0 {
        return 0;
    }
    let h0 = splitmix64(seed ^ note_id.rotate_left(17));
    let h1 = splitmix64(h0 ^ (step_index as u64).rotate_left(31));
    let h2 = splitmix64(h1 ^ channel_tag);
    let span = (u128::from(max_abs as u64) * 2) + 1;
    let raw = u128::from(h2) % span;
    (raw as i64) - max_abs
}

fn nearest_grid_index(
    start_tick: u64,
    step_ticks: u64,
) -> Result<(u64, i64), GrooveExtractQuantizeError> {
    let step_i = i128::from(step_ticks);
    let start_i = i128::from(start_tick);
    let idx = div_round_i128(start_i, step_i);
    let anchor = idx
        .checked_mul(step_i)
        .ok_or(GrooveExtractQuantizeError::TickOverflow)?;
    let anchor_u64 = u64::try_from(anchor).map_err(|_| GrooveExtractQuantizeError::TickOverflow)?;
    let offset = clamp_i64(start_i - anchor, i64::MIN, i64::MAX);
    Ok((anchor_u64 / step_ticks, offset))
}

pub fn extract_groove_template(
    notes: &[SourceMidiNote],
    config: &GrooveExtractionConfig,
) -> Result<GrooveTemplateSpec, GrooveExtractQuantizeError> {
    config.validate()?;
    if notes.is_empty() {
        return Err(GrooveExtractQuantizeError::EmptySourceNotes);
    }
    ensure_unique_valid_notes(notes)?;

    let step_ticks = config.grid.step_ticks();
    let mut accumulators: BTreeMap<usize, StepAccumulator> = BTreeMap::new();
    let mut velocity_total: u128 = 0;
    let mut matched_count: usize = 0;
    let mut normalized_matches: Vec<(usize, i64, u8, u64)> = Vec::new();

    for note in notes {
        let start_tick = normalize_legacy_unsigned_tick(note.start_tick, config.source_ppq)?;
        let duration_tick = normalize_legacy_unsigned_tick(note.duration_ticks, config.source_ppq)?;
        let (global_step, offset_ticks) = nearest_grid_index(start_tick, step_ticks)?;
        if offset_ticks.abs() > config.max_snap_distance_ticks {
            continue;
        }
        let step_index = (global_step % (config.step_count as u64)) as usize;
        let clamped_offset = clamp_i64(
            i128::from(offset_ticks),
            -MAX_TIMING_OFFSET_TICKS,
            MAX_TIMING_OFFSET_TICKS,
        );
        normalized_matches.push((step_index, clamped_offset, note.velocity, duration_tick));
        velocity_total += u128::from(note.velocity);
        matched_count += 1;
    }

    if matched_count == 0 {
        return Err(GrooveExtractQuantizeError::EmptySourceNotes);
    }

    let ref_velocity_u8 = match config.reference_velocity {
        Some(v) => v,
        None => {
            let avg = div_round_u128(velocity_total, matched_count as u128);
            clamp_u32(avg, 1, 127) as u8
        }
    };
    let ref_velocity_u128 = u128::from(ref_velocity_u8);

    for (step_index, offset_ticks, velocity, duration_ticks) in normalized_matches {
        let entry = accumulators.entry(step_index).or_default();
        entry.timing_sum += i128::from(offset_ticks);
        entry.velocity_sum += u128::from(velocity);
        entry.duration_sum += u128::from(duration_ticks);
        entry.hit_count = entry.hit_count.saturating_add(1);
    }

    let mut steps = Vec::with_capacity(config.step_count);
    for step_index in 0..config.step_count {
        match accumulators.get(&step_index) {
            Some(acc) if acc.hit_count >= config.min_hits_per_step => {
                let count_i = i128::from(acc.hit_count);
                let count_u = u128::from(acc.hit_count);
                let avg_offset = clamp_i64(
                    div_round_i128(acc.timing_sum, count_i),
                    -MAX_TIMING_OFFSET_TICKS,
                    MAX_TIMING_OFFSET_TICKS,
                );
                let avg_vel_bps = if config.normalize_velocity_weights {
                    let vel_num = acc.velocity_sum * u128::from(BPS_UNIT);
                    let vel_den = count_u * ref_velocity_u128;
                    clamp_u32(div_round_u128(vel_num, vel_den), 0, MAX_VELOCITY_SCALE_BPS)
                } else {
                    BPS_UNIT
                };
                let avg_dur_num = acc.duration_sum * u128::from(BPS_UNIT);
                let avg_dur_den = count_u * u128::from(step_ticks);
                let avg_dur_bps = clamp_u32(
                    div_round_u128(avg_dur_num, avg_dur_den),
                    MIN_DURATION_SCALE_BPS,
                    MAX_DURATION_SCALE_BPS,
                );
                let confidence_bps = clamp_u32(
                    u128::from(acc.hit_count) * u128::from(BPS_UNIT) / 4_u128,
                    2_500,
                    BPS_UNIT,
                );
                steps.push(GrooveStepSample {
                    timing_offset_ticks: avg_offset,
                    velocity_weight_bps: avg_vel_bps,
                    duration_scale_bps: avg_dur_bps,
                    hit_count: acc.hit_count,
                    confidence_bps,
                });
            }
            _ => {
                if config.fill_missing_with_neutral {
                    steps.push(GrooveStepSample::neutral());
                } else {
                    steps.push(GrooveStepSample {
                        timing_offset_ticks: 0,
                        velocity_weight_bps: 0,
                        duration_scale_bps: BPS_UNIT,
                        hit_count: 0,
                        confidence_bps: 0,
                    });
                }
            }
        }
    }

    let template = GrooveTemplateSpec {
        template_id: config.template_id.clone(),
        name: config.name.clone(),
        ppq: PPQ_BASE,
        grid: config.grid,
        steps,
        reference_velocity: ref_velocity_u8,
        extracted_note_count: matched_count,
    };
    template.validate()?;
    Ok(template)
}

pub fn build_swing_template(
    template_id: String,
    name: String,
    grid: QuantizeGrid,
    step_count: usize,
    swing_percent_bps: u32,
) -> Result<GrooveTemplateSpec, GrooveExtractQuantizeError> {
    if template_id.trim().is_empty() {
        return Err(GrooveExtractQuantizeError::InvalidTemplateId);
    }
    if name.trim().is_empty() {
        return Err(GrooveExtractQuantizeError::InvalidTemplateName);
    }
    if step_count < MIN_STEP_COUNT || step_count > MAX_STEP_COUNT {
        return Err(GrooveExtractQuantizeError::InvalidStepCount { steps: step_count });
    }
    if swing_percent_bps < MIN_SWING_PERCENT_BPS || swing_percent_bps > MAX_SWING_PERCENT_BPS {
        return Err(GrooveExtractQuantizeError::InvalidSwingPercent {
            percent_bps: swing_percent_bps,
        });
    }

    let step_ticks = grid.step_ticks();
    let pair_ticks = step_ticks * 2;
    let delta_bps = i128::from(swing_percent_bps) - 5_000_i128;
    let raw_delay = div_round_i128(delta_bps * i128::from(pair_ticks), i128::from(BPS_UNIT));
    let offbeat_offset = clamp_i64(raw_delay, -MAX_TIMING_OFFSET_TICKS, MAX_TIMING_OFFSET_TICKS);

    let mut steps = Vec::with_capacity(step_count);
    for idx in 0..step_count {
        if idx % 2 == 1 {
            steps.push(GrooveStepSample {
                timing_offset_ticks: offbeat_offset,
                velocity_weight_bps: 9_200,
                duration_scale_bps: BPS_UNIT,
                hit_count: 1,
                confidence_bps: BPS_UNIT,
            });
        } else {
            steps.push(GrooveStepSample {
                timing_offset_ticks: 0,
                velocity_weight_bps: BPS_UNIT,
                duration_scale_bps: BPS_UNIT,
                hit_count: 1,
                confidence_bps: BPS_UNIT,
            });
        }
    }

    let template = GrooveTemplateSpec {
        template_id,
        name,
        ppq: PPQ_BASE,
        grid,
        steps,
        reference_velocity: 100,
        extracted_note_count: step_count,
    };
    template.validate()?;
    Ok(template)
}

pub fn apply_groove_to_notes(
    template: &GrooveTemplateSpec,
    notes: &[SourceMidiNote],
    blend: &GrooveBlendParams,
    phase_offset_steps: usize,
) -> Result<GrooveApplicationReport, GrooveExtractQuantizeError> {
    template.validate()?;
    blend.validate()?;
    ensure_unique_valid_notes(notes)?;

    let step_ticks = template.grid.step_ticks();
    let step_count = template.steps.len();
    let mut applied_notes = Vec::with_capacity(notes.len());
    let mut skipped_steps = BTreeSet::new();
    let mut max_abs_delta: u64 = 0;
    let mut total_abs_delta: u128 = 0;
    let mut velocity_changed_count: usize = 0;
    let mut clamped_start_count: usize = 0;

    for note in notes {
        let (global_step, _) = nearest_grid_index(note.start_tick, step_ticks)?;
        let grid_anchor_tick = global_step
            .checked_mul(step_ticks)
            .ok_or(GrooveExtractQuantizeError::TickOverflow)?;
        let step_index = ((global_step as usize) + phase_offset_steps) % step_count;
        let sample = template.steps[step_index];
        if sample.hit_count == 0 {
            skipped_steps.insert(step_index);
        }

        let quantize_delta = i128::from(grid_anchor_tick) - i128::from(note.start_tick);
        let blended_quantize = div_round_i128(
            quantize_delta * i128::from(blend.quantize_strength_bps),
            i128::from(BPS_UNIT),
        );
        let blended_groove_offset = div_round_i128(
            i128::from(sample.timing_offset_ticks) * i128::from(blend.timing_strength_bps),
            i128::from(BPS_UNIT),
        );
        let humanize_timing_delta = deterministic_signed_offset(
            blend.seed,
            note.note_id,
            step_index,
            CHANNEL_TAG_TIMING,
            i64::from(blend.humanize_timing_ticks),
        );

        let raw_start = i128::from(note.start_tick)
            + blended_quantize
            + blended_groove_offset
            + i128::from(humanize_timing_delta);
        let applied_start_tick = if raw_start < 0 {
            if blend.clamp_negative_to_zero {
                clamped_start_count += 1;
                0
            } else {
                return Err(GrooveExtractQuantizeError::TickOverflow);
            }
        } else {
            u64::try_from(raw_start).map_err(|_| GrooveExtractQuantizeError::TickOverflow)?
        };
        let timing_delta_ticks = clamp_i64(
            i128::from(applied_start_tick) - i128::from(note.start_tick),
            i64::MIN,
            i64::MAX,
        );
        let abs_delta = timing_delta_ticks.unsigned_abs();
        if abs_delta > max_abs_delta {
            max_abs_delta = abs_delta;
        }
        total_abs_delta += u128::from(abs_delta);

        let target_velocity = div_round_u128(
            u128::from(note.velocity) * u128::from(sample.velocity_weight_bps),
            u128::from(BPS_UNIT),
        );
        let target_velocity_i = i128::try_from(target_velocity)
            .map_err(|_| GrooveExtractQuantizeError::TickOverflow)?;
        let vel_diff = target_velocity_i - i128::from(note.velocity);
        let blended_vel_diff = div_round_i128(
            vel_diff * i128::from(blend.velocity_strength_bps),
            i128::from(BPS_UNIT),
        );
        let humanize_velocity_delta = deterministic_signed_offset(
            blend.seed,
            note.note_id,
            step_index,
            CHANNEL_TAG_VELOCITY,
            i64::from(blend.humanize_velocity),
        ) as i16;
        let final_velocity_i128 =
            i128::from(note.velocity) + blended_vel_diff + i128::from(humanize_velocity_delta);
        let applied_velocity = clamp_i64(final_velocity_i128, 1, 127) as u8;
        if applied_velocity != note.velocity {
            velocity_changed_count += 1;
        }

        let target_duration = div_round_u128(
            u128::from(note.duration_ticks) * u128::from(sample.duration_scale_bps),
            u128::from(BPS_UNIT),
        );
        let target_duration_i = i128::try_from(target_duration)
            .map_err(|_| GrooveExtractQuantizeError::TickOverflow)?;
        let dur_diff = target_duration_i - i128::from(note.duration_ticks);
        let blended_dur_diff = div_round_i128(
            dur_diff * i128::from(blend.duration_strength_bps),
            i128::from(BPS_UNIT),
        );
        let final_duration_i128 = (i128::from(note.duration_ticks) + blended_dur_diff).max(1);
        let applied_duration_ticks = clamp_u64_min(final_duration_i128 as u128, 1)?;

        applied_notes.push(AppliedMidiNote {
            note_id: note.note_id,
            pitch: note.pitch,
            original_start_tick: note.start_tick,
            applied_start_tick,
            timing_delta_ticks,
            original_duration_ticks: note.duration_ticks,
            applied_duration_ticks,
            original_velocity: note.velocity,
            applied_velocity,
            step_index,
            grid_anchor_tick,
            humanize_timing_delta,
            humanize_velocity_delta,
        });
    }

    let mean_abs_timing_delta_ticks = if applied_notes.is_empty() {
        0
    } else {
        div_round_u128(total_abs_delta, applied_notes.len() as u128) as u64
    };

    Ok(GrooveApplicationReport {
        template_id: template.template_id.clone(),
        applied_notes,
        max_abs_timing_delta_ticks: max_abs_delta,
        mean_abs_timing_delta_ticks,
        velocity_changed_count,
        clamped_start_count,
        skipped_steps,
    })
}

pub fn commit_applied_notes(report: &GrooveApplicationReport) -> Vec<SourceMidiNote> {
    report
        .applied_notes
        .iter()
        .map(|note| SourceMidiNote {
            note_id: note.note_id,
            pitch: note.pitch,
            start_tick: note.applied_start_tick,
            duration_ticks: note.applied_duration_ticks,
            velocity: note.applied_velocity,
        })
        .collect()
}

pub fn diff_templates_summary(
    base: &GrooveTemplateSpec,
    candidate: &GrooveTemplateSpec,
) -> Result<GrooveTemplateDiff, GrooveExtractQuantizeError> {
    base.validate()?;
    candidate.validate()?;
    if base.grid != candidate.grid || base.steps.len() != candidate.steps.len() {
        return Err(GrooveExtractQuantizeError::TemplateCompareMismatch {
            left: base.template_id.clone(),
            right: candidate.template_id.clone(),
        });
    }

    let mut max_abs_timing_diff_ticks: u64 = 0;
    let mut max_abs_velocity_diff_bps: u32 = 0;
    let mut changed_step_indices = BTreeSet::new();

    for (idx, (left, right)) in base.steps.iter().zip(candidate.steps.iter()).enumerate() {
        let timing_diff = left.timing_offset_ticks.abs_diff(right.timing_offset_ticks);
        let vel_diff = left.velocity_weight_bps.abs_diff(right.velocity_weight_bps);
        let dur_diff = left.duration_scale_bps.abs_diff(right.duration_scale_bps);
        if timing_diff > max_abs_timing_diff_ticks {
            max_abs_timing_diff_ticks = timing_diff;
        }
        if vel_diff > max_abs_velocity_diff_bps {
            max_abs_velocity_diff_bps = vel_diff;
        }
        if timing_diff > 0 || vel_diff > 0 || dur_diff > 0 {
            changed_step_indices.insert(idx);
        }
    }

    Ok(GrooveTemplateDiff {
        left_id: base.template_id.clone(),
        right_id: candidate.template_id.clone(),
        step_count: base.steps.len(),
        max_abs_timing_diff_ticks,
        max_abs_velocity_diff_bps,
        changed_step_indices,
    })
}

#[cfg(test)]
mod tests;
