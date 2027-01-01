use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

const CANONICAL_PPQ: u32 = 960;
const MIN_SUPPORTED_PPQ: u32 = 24;
const MAX_SUPPORTED_PPQ: u32 = 9600;
const MIN_SWING_PERCENT: f64 = 0.0;
const MAX_SWING_PERCENT: f64 = 100.0;
const STRAIGHT_SWING_PERCENT: f64 = 50.0;
const MAX_TEMPLATE_STEPS: usize = 64;
const MAX_TIMING_OFFSET_TICKS: i64 = 480;
const MAX_HUMANIZE_TIMING_TICKS: u32 = 120;
const MAX_HUMANIZE_VELOCITY_DELTA: u8 = 40;
const MIN_VELOCITY_SCALE: f64 = 0.0;
const MAX_VELOCITY_SCALE: f64 = 2.0;
const MIN_VELOCITY_OFFSET: i16 = -127;
const MAX_VELOCITY_OFFSET: i16 = 127;
const MIN_DURATION_SCALE: f64 = 0.05;
const MAX_DURATION_SCALE: f64 = 4.0;
const MIN_UNIT_WEIGHT: f64 = 0.0;
const MAX_UNIT_WEIGHT: f64 = 1.0;
const MIN_MIDI_VELOCITY: u8 = 1;
const MAX_MIDI_VELOCITY: u8 = 127;
const MAX_MIDI_PITCH: u8 = 127;
const MIN_NOTE_DURATION_TICKS: u64 = 1;
const TIMING_HUMANIZE_LANE_TAG: u64 = 0x54_49_4D_45_00_00_00_01;
const VELOCITY_HUMANIZE_LANE_TAG: u64 = 0x56_45_4C_4F_00_00_00_02;

pub fn canonical_ppq() -> u32 {
    CANONICAL_PPQ
}

pub fn max_template_steps() -> usize {
    MAX_TEMPLATE_STEPS
}

pub fn max_timing_offset_ticks() -> i64 {
    MAX_TIMING_OFFSET_TICKS
}

pub fn max_humanize_timing_ticks() -> u32 {
    MAX_HUMANIZE_TIMING_TICKS
}

pub fn max_humanize_velocity_delta() -> u8 {
    MAX_HUMANIZE_VELOCITY_DELTA
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GrooveQuantizeSpecError {
    InvalidPpq {
        ppq: u32,
    },
    NonFiniteParameter {
        field: &'static str,
    },
    ParameterOutOfRange {
        field: &'static str,
        min: String,
        max: String,
        actual: String,
    },
    EmptyTemplateId,
    EmptyTemplateName,
    InvalidStepCount {
        count: usize,
        max: usize,
    },
    StepTimingOffsetOutOfRange {
        step_index: usize,
        offset_ticks: i64,
        limit_ticks: i64,
    },
    DuplicateTemplateId {
        template_id: String,
    },
    TemplateNotFound {
        template_id: String,
    },
    InvalidMidiNote {
        note_id: u64,
        detail: &'static str,
    },
    TickOverflow {
        context: &'static str,
    },
}

impl fmt::Display for GrooveQuantizeSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq { ppq } => write!(
                f,
                "不支持的四分音符刻度基准（{ppq}），允许范围为 {MIN_SUPPORTED_PPQ}..={MAX_SUPPORTED_PPQ}"
            ),
            Self::NonFiniteParameter { field } => {
                write!(f, "参数「{field}」必须为有限数值")
            }
            Self::ParameterOutOfRange {
                field,
                min,
                max,
                actual,
            } => write!(
                f,
                "参数「{field}」超出允许范围 [{min}, {max}]，当前值为 {actual}"
            ),
            Self::EmptyTemplateId => write!(f, "律动模板标识不能为空"),
            Self::EmptyTemplateName => write!(f, "律动模板名称不能为空"),
            Self::InvalidStepCount { count, max } => {
                write!(f, "律动模板步数无效（{count}），允许范围为 1..={max}")
            }
            Self::StepTimingOffsetOutOfRange {
                step_index,
                offset_ticks,
                limit_ticks,
            } => write!(
                f,
                "第 {step_index} 步的时序偏移 {offset_ticks} 超出允许范围 ±{limit_ticks}"
            ),
            Self::DuplicateTemplateId { template_id } => {
                write!(f, "律动模板标识「{template_id}」已存在")
            }
            Self::TemplateNotFound { template_id } => {
                write!(f, "未找到标识为「{template_id}」的律动模板")
            }
            Self::InvalidMidiNote { note_id, detail } => {
                write!(f, "音符 {note_id} 参数无效：{detail}")
            }
            Self::TickOverflow { context } => {
                write!(f, "时间刻度计算发生溢出：{context}")
            }
        }
    }
}

impl Error for GrooveQuantizeSpecError {}

fn validate_ppq(ppq: u32) -> Result<(), GrooveQuantizeSpecError> {
    if !(MIN_SUPPORTED_PPQ..=MAX_SUPPORTED_PPQ).contains(&ppq) {
        return Err(GrooveQuantizeSpecError::InvalidPpq { ppq });
    }
    Ok(())
}

fn validate_f64_range(
    field: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), GrooveQuantizeSpecError> {
    if !value.is_finite() {
        return Err(GrooveQuantizeSpecError::NonFiniteParameter { field });
    }
    if value < min || value > max {
        return Err(GrooveQuantizeSpecError::ParameterOutOfRange {
            field,
            min: format!("{min}"),
            max: format!("{max}"),
            actual: format!("{value}"),
        });
    }
    Ok(())
}

pub fn normalize_tick_to_ppq(
    raw_tick: i64,
    source_ppq: u32,
    target_ppq: u32,
) -> Result<i64, GrooveQuantizeSpecError> {
    validate_ppq(source_ppq)?;
    validate_ppq(target_ppq)?;
    if source_ppq == target_ppq {
        return Ok(raw_tick);
    }
    let numerator = i128::from(raw_tick) * i128::from(target_ppq);
    let denom = i128::from(source_ppq);
    let rounded = if numerator >= 0 {
        (numerator + denom / 2) / denom
    } else {
        (numerator - denom / 2) / denom
    };
    i64::try_from(rounded).map_err(|_| GrooveQuantizeSpecError::TickOverflow {
        context: "跨基准时间刻度换算",
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum QuantizeGridDivision {
    Eighth,
    EighthTriplet,
    Sixteenth,
    SixteenthTriplet,
    ThirtySecond,
    ThirtySecondTriplet,
}

impl QuantizeGridDivision {
    pub fn all() -> [Self; 6] {
        [
            Self::Eighth,
            Self::EighthTriplet,
            Self::Sixteenth,
            Self::SixteenthTriplet,
            Self::ThirtySecond,
            Self::ThirtySecondTriplet,
        ]
    }

    pub fn is_triplet(self) -> bool {
        matches!(
            self,
            Self::EighthTriplet | Self::SixteenthTriplet | Self::ThirtySecondTriplet
        )
    }

    pub fn steps_per_quarter(self) -> u32 {
        match self {
            Self::Eighth => 2,
            Self::EighthTriplet => 3,
            Self::Sixteenth => 4,
            Self::SixteenthTriplet => 6,
            Self::ThirtySecond => 8,
            Self::ThirtySecondTriplet => 12,
        }
    }

    pub fn default_cycle_steps(self) -> usize {
        match self {
            Self::Eighth => 8,
            Self::EighthTriplet => 12,
            Self::Sixteenth => 16,
            Self::SixteenthTriplet => 24,
            Self::ThirtySecond => 32,
            Self::ThirtySecondTriplet => 48,
        }
    }

    pub fn step_ticks(self, ppq: u32) -> Result<u64, GrooveQuantizeSpecError> {
        validate_ppq(ppq)?;
        let divisor = u128::from(self.steps_per_quarter());
        let numerator = u128::from(ppq);
        let rounded = (numerator + divisor / 2) / divisor;
        let ticks = u64::try_from(rounded).map_err(|_| GrooveQuantizeSpecError::TickOverflow {
            context: "网格步长刻度换算",
        })?;
        Ok(ticks.max(MIN_NOTE_DURATION_TICKS))
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Eighth => "八分音符",
            Self::EighthTriplet => "八分三连音",
            Self::Sixteenth => "十六分音符",
            Self::SixteenthTriplet => "十六分三连音",
            Self::ThirtySecond => "三十二分音符",
            Self::ThirtySecondTriplet => "三十二分三连音",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SwingOffsetSpec {
    pub grid: QuantizeGridDivision,
    pub swing_percent: f64,
    pub offbeat_only: bool,
}

impl SwingOffsetSpec {
    pub fn new(
        grid: QuantizeGridDivision,
        swing_percent: f64,
    ) -> Result<Self, GrooveQuantizeSpecError> {
        let spec = Self {
            grid,
            swing_percent,
            offbeat_only: true,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), GrooveQuantizeSpecError> {
        validate_f64_range(
            "摇摆百分比",
            self.swing_percent,
            MIN_SWING_PERCENT,
            MAX_SWING_PERCENT,
        )
    }

    pub fn offset_ticks_for_step(
        &self,
        grid_step: u64,
        ppq: u32,
    ) -> Result<i64, GrooveQuantizeSpecError> {
        self.validate()?;
        let step_ticks = self.grid.step_ticks(ppq)?;
        if self.offbeat_only && grid_step % 2 == 0 {
            return Ok(0);
        }
        let ratio = (self.swing_percent - STRAIGHT_SWING_PERCENT) / STRAIGHT_SWING_PERCENT;
        let raw_offset = (ratio * (step_ticks as f64)).round() as i64;
        let max_offset = normalize_tick_to_ppq(MAX_TIMING_OFFSET_TICKS, CANONICAL_PPQ, ppq)?;
        Ok(raw_offset.clamp(-max_offset, max_offset))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GrooveStep {
    pub timing_offset_ticks: i64,
    pub velocity_scale: f64,
    pub velocity_offset: i16,
    pub duration_scale: f64,
    pub accent_weight: f64,
}

impl GrooveStep {
    pub fn neutral() -> Self {
        Self {
            timing_offset_ticks: 0,
            velocity_scale: 1.0,
            velocity_offset: 0,
            duration_scale: 1.0,
            accent_weight: 1.0,
        }
    }

    pub fn with_timing_and_velocity(
        timing_offset_ticks: i64,
        velocity_scale: f64,
        velocity_offset: i16,
        duration_scale: f64,
        accent_weight: f64,
    ) -> Result<Self, GrooveQuantizeSpecError> {
        let step = Self {
            timing_offset_ticks,
            velocity_scale,
            velocity_offset,
            duration_scale,
            accent_weight,
        };
        step.validate(0, CANONICAL_PPQ)?;
        Ok(step)
    }

    pub fn validate(&self, step_index: usize, ppq: u32) -> Result<(), GrooveQuantizeSpecError> {
        let limit_ticks = normalize_tick_to_ppq(MAX_TIMING_OFFSET_TICKS, CANONICAL_PPQ, ppq)?;
        if self.timing_offset_ticks < -limit_ticks || self.timing_offset_ticks > limit_ticks {
            return Err(GrooveQuantizeSpecError::StepTimingOffsetOutOfRange {
                step_index,
                offset_ticks: self.timing_offset_ticks,
                limit_ticks,
            });
        }
        validate_f64_range(
            "步进力度缩放",
            self.velocity_scale,
            MIN_VELOCITY_SCALE,
            MAX_VELOCITY_SCALE,
        )?;
        if self.velocity_offset < MIN_VELOCITY_OFFSET || self.velocity_offset > MAX_VELOCITY_OFFSET
        {
            return Err(GrooveQuantizeSpecError::ParameterOutOfRange {
                field: "步进力度偏移",
                min: format!("{MIN_VELOCITY_OFFSET}"),
                max: format!("{MAX_VELOCITY_OFFSET}"),
                actual: format!("{}", self.velocity_offset),
            });
        }
        validate_f64_range(
            "步进时值缩放",
            self.duration_scale,
            MIN_DURATION_SCALE,
            MAX_DURATION_SCALE,
        )?;
        validate_f64_range(
            "步进重音权重",
            self.accent_weight,
            MIN_UNIT_WEIGHT,
            MAX_UNIT_WEIGHT,
        )?;
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct GrooveQuantizeTemplate {
    pub id: String,
    pub name: String,
    pub grid: QuantizeGridDivision,
    pub ppq: u32,
    pub swing_percent: f64,
    pub steps: Vec<GrooveStep>,
    pub tags: BTreeSet<String>,
}

impl GrooveQuantizeTemplate {
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        grid: QuantizeGridDivision,
        ppq: u32,
        swing_percent: f64,
        steps: Vec<GrooveStep>,
        tags: BTreeSet<String>,
    ) -> Result<Self, GrooveQuantizeSpecError> {
        let template = Self {
            id: id.into(),
            name: name.into(),
            grid,
            ppq,
            swing_percent,
            steps,
            tags,
        };
        template.validate()?;
        Ok(template)
    }

    pub fn validate(&self) -> Result<(), GrooveQuantizeSpecError> {
        if self.id.trim().is_empty() {
            return Err(GrooveQuantizeSpecError::EmptyTemplateId);
        }
        if self.name.trim().is_empty() {
            return Err(GrooveQuantizeSpecError::EmptyTemplateName);
        }
        validate_ppq(self.ppq)?;
        validate_f64_range(
            "摇摆百分比",
            self.swing_percent,
            MIN_SWING_PERCENT,
            MAX_SWING_PERCENT,
        )?;
        if self.steps.is_empty() || self.steps.len() > MAX_TEMPLATE_STEPS {
            return Err(GrooveQuantizeSpecError::InvalidStepCount {
                count: self.steps.len(),
                max: MAX_TEMPLATE_STEPS,
            });
        }
        for (idx, step) in self.steps.iter().enumerate() {
            step.validate(idx, self.ppq)?;
        }
        Ok(())
    }

    pub fn swing_spec(&self) -> Result<SwingOffsetSpec, GrooveQuantizeSpecError> {
        SwingOffsetSpec::new(self.grid, self.swing_percent)
    }

    pub fn step_for_grid_index(&self, grid_step: u64) -> Option<(usize, GrooveStep)> {
        if self.steps.is_empty() {
            return None;
        }
        let step_len = self.steps.len() as u64;
        let idx = (grid_step % step_len) as usize;
        self.steps.get(idx).copied().map(|step| (idx, step))
    }

    pub fn straight_16th() -> Result<Self, GrooveQuantizeSpecError> {
        let mut tags = BTreeSet::new();
        tags.insert(String::from("直拍"));
        tags.insert(String::from("十六分"));
        Self::new(
            "builtin_straight_16th",
            "标准十六分直拍",
            QuantizeGridDivision::Sixteenth,
            CANONICAL_PPQ,
            STRAIGHT_SWING_PERCENT,
            vec![GrooveStep::neutral(); QuantizeGridDivision::Sixteenth.default_cycle_steps()],
            tags,
        )
    }

    pub fn classic_swing_8th(swing_percent: f64) -> Result<Self, GrooveQuantizeSpecError> {
        let mut tags = BTreeSet::new();
        tags.insert(String::from("摇摆"));
        tags.insert(String::from("八分"));
        let mut steps = Vec::with_capacity(QuantizeGridDivision::Eighth.default_cycle_steps());
        for idx in 0..QuantizeGridDivision::Eighth.default_cycle_steps() {
            if idx % 2 == 0 {
                steps.push(GrooveStep {
                    timing_offset_ticks: 0,
                    velocity_scale: 1.06,
                    velocity_offset: 3,
                    duration_scale: 1.0,
                    accent_weight: 0.85,
                });
            } else {
                steps.push(GrooveStep {
                    timing_offset_ticks: 0,
                    velocity_scale: 0.90,
                    velocity_offset: -3,
                    duration_scale: 0.94,
                    accent_weight: 0.70,
                });
            }
        }
        Self::new(
            format!("builtin_swing_8th_{}", swing_percent.round() as i64),
            format!("经典八分摇摆 {}%", swing_percent.round() as i64),
            QuantizeGridDivision::Eighth,
            CANONICAL_PPQ,
            swing_percent,
            steps,
            tags,
        )
    }

    pub fn classic_swing_16th(swing_percent: f64) -> Result<Self, GrooveQuantizeSpecError> {
        let mut tags = BTreeSet::new();
        tags.insert(String::from("摇摆"));
        tags.insert(String::from("十六分"));
        let mut steps = Vec::with_capacity(QuantizeGridDivision::Sixteenth.default_cycle_steps());
        for idx in 0..QuantizeGridDivision::Sixteenth.default_cycle_steps() {
            if idx % 4 == 0 {
                steps.push(GrooveStep {
                    timing_offset_ticks: 0,
                    velocity_scale: 1.08,
                    velocity_offset: 4,
                    duration_scale: 1.0,
                    accent_weight: 0.90,
                });
            } else if idx % 2 == 1 {
                steps.push(GrooveStep {
                    timing_offset_ticks: 0,
                    velocity_scale: 0.88,
                    velocity_offset: -4,
                    duration_scale: 0.92,
                    accent_weight: 0.75,
                });
            } else {
                steps.push(GrooveStep {
                    timing_offset_ticks: 0,
                    velocity_scale: 0.98,
                    velocity_offset: 0,
                    duration_scale: 0.98,
                    accent_weight: 0.65,
                });
            }
        }
        Self::new(
            format!("builtin_swing_16th_{}", swing_percent.round() as i64),
            format!("经典十六分摇摆 {}%", swing_percent.round() as i64),
            QuantizeGridDivision::Sixteenth,
            CANONICAL_PPQ,
            swing_percent,
            steps,
            tags,
        )
    }

    pub fn tight_32nd_hihat() -> Result<Self, GrooveQuantizeSpecError> {
        let mut tags = BTreeSet::new();
        tags.insert(String::from("紧凑"));
        tags.insert(String::from("三十二分"));
        let mut steps =
            Vec::with_capacity(QuantizeGridDivision::ThirtySecond.default_cycle_steps());
        for idx in 0..QuantizeGridDivision::ThirtySecond.default_cycle_steps() {
            if idx % 4 == 0 {
                steps.push(GrooveStep {
                    timing_offset_ticks: 0,
                    velocity_scale: 1.12,
                    velocity_offset: 5,
                    duration_scale: 0.95,
                    accent_weight: 0.95,
                });
            } else if idx % 2 == 1 {
                steps.push(GrooveStep {
                    timing_offset_ticks: 6,
                    velocity_scale: 0.78,
                    velocity_offset: -6,
                    duration_scale: 0.85,
                    accent_weight: 0.80,
                });
            } else {
                steps.push(GrooveStep {
                    timing_offset_ticks: 2,
                    velocity_scale: 0.92,
                    velocity_offset: -2,
                    duration_scale: 0.90,
                    accent_weight: 0.60,
                });
            }
        }
        Self::new(
            "builtin_tight_32nd_hihat",
            "紧凑三十二分律动",
            QuantizeGridDivision::ThirtySecond,
            CANONICAL_PPQ,
            53.0,
            steps,
            tags,
        )
    }

    pub fn laid_back_pocket_16th() -> Result<Self, GrooveQuantizeSpecError> {
        let mut tags = BTreeSet::new();
        tags.insert(String::from("松弛后拍"));
        tags.insert(String::from("十六分"));
        let mut steps = Vec::with_capacity(QuantizeGridDivision::Sixteenth.default_cycle_steps());
        for idx in 0..QuantizeGridDivision::Sixteenth.default_cycle_steps() {
            let offset = match idx % 4 {
                0 => 4,
                1 => 18,
                2 => 10,
                _ => 22,
            };
            let velocity_scale = match idx % 4 {
                0 => 1.05,
                2 => 0.96,
                _ => 0.86,
            };
            steps.push(GrooveStep {
                timing_offset_ticks: offset,
                velocity_scale,
                velocity_offset: 0,
                duration_scale: 1.02,
                accent_weight: 0.85,
            });
        }
        Self::new(
            "builtin_laid_back_pocket_16th",
            "松弛后拍十六分律动",
            QuantizeGridDivision::Sixteenth,
            CANONICAL_PPQ,
            56.0,
            steps,
            tags,
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GrooveQuantizeParams {
    pub strength: f64,
    pub timing_weight: f64,
    pub velocity_weight: f64,
    pub duration_weight: f64,
    pub humanize_timing_max_ticks: u32,
    pub humanize_velocity_max_delta: u8,
    pub seed: u64,
}

impl GrooveQuantizeParams {
    pub fn full_snap(seed: u64) -> Self {
        Self {
            strength: 1.0,
            timing_weight: 1.0,
            velocity_weight: 1.0,
            duration_weight: 1.0,
            humanize_timing_max_ticks: 0,
            humanize_velocity_max_delta: 0,
            seed,
        }
    }

    pub fn validate(&self) -> Result<(), GrooveQuantizeSpecError> {
        validate_f64_range("吸附强度", self.strength, MIN_UNIT_WEIGHT, MAX_UNIT_WEIGHT)?;
        validate_f64_range(
            "时序权重",
            self.timing_weight,
            MIN_UNIT_WEIGHT,
            MAX_UNIT_WEIGHT,
        )?;
        validate_f64_range(
            "力度加权系数",
            self.velocity_weight,
            MIN_UNIT_WEIGHT,
            MAX_UNIT_WEIGHT,
        )?;
        validate_f64_range(
            "时值权重",
            self.duration_weight,
            MIN_UNIT_WEIGHT,
            MAX_UNIT_WEIGHT,
        )?;
        if self.humanize_timing_max_ticks > MAX_HUMANIZE_TIMING_TICKS {
            return Err(GrooveQuantizeSpecError::ParameterOutOfRange {
                field: "随机人性化时序上限",
                min: String::from("0"),
                max: format!("{MAX_HUMANIZE_TIMING_TICKS}"),
                actual: format!("{}", self.humanize_timing_max_ticks),
            });
        }
        if self.humanize_velocity_max_delta > MAX_HUMANIZE_VELOCITY_DELTA {
            return Err(GrooveQuantizeSpecError::ParameterOutOfRange {
                field: "随机人性化力度上限",
                min: String::from("0"),
                max: format!("{MAX_HUMANIZE_VELOCITY_DELTA}"),
                actual: format!("{}", self.humanize_velocity_max_delta),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MidiNoteEvent {
    pub note_id: u64,
    pub pitch: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub velocity: u8,
}

impl MidiNoteEvent {
    pub fn validate(&self) -> Result<(), GrooveQuantizeSpecError> {
        if self.pitch > MAX_MIDI_PITCH {
            return Err(GrooveQuantizeSpecError::InvalidMidiNote {
                note_id: self.note_id,
                detail: "音高超出 0..=127 范围",
            });
        }
        if self.duration_ticks < MIN_NOTE_DURATION_TICKS {
            return Err(GrooveQuantizeSpecError::InvalidMidiNote {
                note_id: self.note_id,
                detail: "音符时值必须至少为 1 刻度",
            });
        }
        if self.velocity < MIN_MIDI_VELOCITY || self.velocity > MAX_MIDI_VELOCITY {
            return Err(GrooveQuantizeSpecError::InvalidMidiNote {
                note_id: self.note_id,
                detail: "音符力度超出 1..=127 范围",
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuantizedMidiNote {
    pub note_id: u64,
    pub pitch: u8,
    pub original_start_tick: u64,
    pub quantized_start_tick: u64,
    pub applied_timing_delta_ticks: i64,
    pub original_duration_ticks: u64,
    pub quantized_duration_ticks: u64,
    pub original_velocity: u8,
    pub quantized_velocity: u8,
    pub matched_grid_step: u64,
    pub matched_template_step: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct QuantizeBatchReport {
    pub template_id: String,
    pub grid: QuantizeGridDivision,
    pub notes: Vec<QuantizedMidiNote>,
    pub max_abs_timing_delta_ticks: u64,
    pub mean_abs_timing_delta_ticks: f64,
    pub affected_note_count: usize,
    pub step_distribution: BTreeMap<usize, usize>,
}

fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = x;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn deterministic_signed_unit(seed: u64, note_id: u64, grid_step: u64, lane_tag: u64) -> f64 {
    let h1 = splitmix64(seed ^ lane_tag);
    let h2 = splitmix64(h1 ^ note_id.wrapping_mul(0xD6E8_FEB8_6659_FD93));
    let h3 = splitmix64(h2 ^ grid_step.wrapping_mul(0xA076_1D64_78BD_642F));
    let mantissa = h3 >> 11;
    let unit_0_to_1 = (mantissa as f64) / ((1_u64 << 53) as f64);
    (unit_0_to_1 * 2.0) - 1.0
}

fn compute_humanize_timing_delta(
    params: &GrooveQuantizeParams,
    note_id: u64,
    grid_step: u64,
) -> i64 {
    if params.humanize_timing_max_ticks == 0 {
        return 0;
    }
    let signed =
        deterministic_signed_unit(params.seed, note_id, grid_step, TIMING_HUMANIZE_LANE_TAG);
    let limit = i64::from(params.humanize_timing_max_ticks);
    let raw = (signed * (limit as f64)).round() as i64;
    raw.clamp(-limit, limit)
}

fn compute_humanize_velocity_delta(
    params: &GrooveQuantizeParams,
    note_id: u64,
    grid_step: u64,
) -> i16 {
    if params.humanize_velocity_max_delta == 0 {
        return 0;
    }
    let signed =
        deterministic_signed_unit(params.seed, note_id, grid_step, VELOCITY_HUMANIZE_LANE_TAG);
    let limit = i16::from(params.humanize_velocity_max_delta);
    let raw = (signed * (limit as f64)).round() as i16;
    raw.clamp(-limit, limit)
}

pub fn quantize_note(
    note: &MidiNoteEvent,
    template: &GrooveQuantizeTemplate,
    params: &GrooveQuantizeParams,
) -> Result<QuantizedMidiNote, GrooveQuantizeSpecError> {
    note.validate()?;
    template.validate()?;
    params.validate()?;

    let step_ticks = template.grid.step_ticks(template.ppq)?;
    let step_ticks_u128 = u128::from(step_ticks);
    let start_u128 = u128::from(note.start_tick);
    let nearest_grid_step_u128 = (start_u128 + step_ticks_u128 / 2) / step_ticks_u128;
    let matched_grid_step = u64::try_from(nearest_grid_step_u128).map_err(|_| {
        GrooveQuantizeSpecError::TickOverflow {
            context: "最近网格索引计算",
        }
    })?;

    let (matched_template_step, step_spec) = template
        .step_for_grid_index(matched_grid_step)
        .ok_or(GrooveQuantizeSpecError::InvalidStepCount {
            count: template.steps.len(),
            max: MAX_TEMPLATE_STEPS,
        })?;

    let swing_spec = template.swing_spec()?;
    let swing_offset = swing_spec.offset_ticks_for_step(matched_grid_step, template.ppq)?;
    let combined_template_offset = ((swing_offset + step_spec.timing_offset_ticks) as f64
        * params.timing_weight)
        .round() as i128;

    let grid_tick_i128 = i128::from(matched_grid_step) * i128::from(step_ticks);
    let target_tick_i128 = (grid_tick_i128 + combined_template_offset).max(0);
    let original_tick_i128 = i128::from(note.start_tick);
    let pull_delta =
        ((target_tick_i128 - original_tick_i128) as f64 * params.strength).round() as i128;

    let humanize_timing = i128::from(compute_humanize_timing_delta(
        params,
        note.note_id,
        matched_grid_step,
    ));
    let final_start_i128 = (original_tick_i128 + pull_delta + humanize_timing).max(0);
    let quantized_start_tick =
        u64::try_from(final_start_i128).map_err(|_| GrooveQuantizeSpecError::TickOverflow {
            context: "量化后起音刻度计算",
        })?;
    let applied_timing_delta_ticks =
        i64::try_from(final_start_i128 - original_tick_i128).map_err(|_| {
            GrooveQuantizeSpecError::TickOverflow {
                context: "量化时序差值计算",
            }
        })?;

    let orig_dur = note.duration_ticks as f64;
    let target_dur = orig_dur * step_spec.duration_scale;
    let blended_dur = orig_dur + (target_dur - orig_dur) * params.duration_weight;
    let quantized_duration_ticks = (blended_dur.round().max(MIN_NOTE_DURATION_TICKS as f64)) as u64;

    let orig_vel = f64::from(note.velocity);
    let target_vel = orig_vel * step_spec.velocity_scale + f64::from(step_spec.velocity_offset);
    let effective_vel_weight = params.velocity_weight * step_spec.accent_weight;
    let blended_vel = orig_vel + (target_vel - orig_vel) * effective_vel_weight;
    let humanize_vel = f64::from(compute_humanize_velocity_delta(
        params,
        note.note_id,
        matched_grid_step,
    ));
    let final_vel = (blended_vel + humanize_vel)
        .round()
        .clamp(f64::from(MIN_MIDI_VELOCITY), f64::from(MAX_MIDI_VELOCITY))
        as u8;

    Ok(QuantizedMidiNote {
        note_id: note.note_id,
        pitch: note.pitch,
        original_start_tick: note.start_tick,
        quantized_start_tick,
        applied_timing_delta_ticks,
        original_duration_ticks: note.duration_ticks,
        quantized_duration_ticks,
        original_velocity: note.velocity,
        quantized_velocity: final_vel,
        matched_grid_step,
        matched_template_step,
    })
}

pub fn quantize_notes_batch(
    notes: &[MidiNoteEvent],
    template: &GrooveQuantizeTemplate,
    params: &GrooveQuantizeParams,
) -> Result<QuantizeBatchReport, GrooveQuantizeSpecError> {
    template.validate()?;
    params.validate()?;

    let mut quantized_notes = Vec::with_capacity(notes.len());
    let mut step_distribution: BTreeMap<usize, usize> = BTreeMap::new();
    let mut max_abs_timing_delta_ticks: u64 = 0;
    let mut sum_abs_timing_delta_ticks: u128 = 0;
    let mut affected_note_count: usize = 0;

    for note in notes {
        let q = quantize_note(note, template, params)?;
        let abs_delta = q.applied_timing_delta_ticks.unsigned_abs();
        if abs_delta > max_abs_timing_delta_ticks {
            max_abs_timing_delta_ticks = abs_delta;
        }
        sum_abs_timing_delta_ticks += u128::from(abs_delta);
        if q.quantized_start_tick != q.original_start_tick
            || q.quantized_duration_ticks != q.original_duration_ticks
            || q.quantized_velocity != q.original_velocity
        {
            affected_note_count += 1;
        }
        let count_entry = step_distribution
            .entry(q.matched_template_step)
            .or_insert(0);
        *count_entry += 1;
        quantized_notes.push(q);
    }

    let mean_abs_timing_delta_ticks = if quantized_notes.is_empty() {
        0.0
    } else {
        (sum_abs_timing_delta_ticks as f64) / (quantized_notes.len() as f64)
    };

    Ok(QuantizeBatchReport {
        template_id: template.id.clone(),
        grid: template.grid,
        notes: quantized_notes,
        max_abs_timing_delta_ticks,
        mean_abs_timing_delta_ticks,
        affected_note_count,
        step_distribution,
    })
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GrooveTemplateRegistry {
    templates: BTreeMap<String, GrooveQuantizeTemplate>,
}

impl GrooveTemplateRegistry {
    pub fn new() -> Self {
        Self {
            templates: BTreeMap::new(),
        }
    }

    pub fn with_builtin_presets() -> Result<Self, GrooveQuantizeSpecError> {
        let mut registry = Self::new();
        registry.register(GrooveQuantizeTemplate::straight_16th()?)?;
        registry.register(GrooveQuantizeTemplate::classic_swing_8th(58.0)?)?;
        registry.register(GrooveQuantizeTemplate::classic_swing_16th(54.0)?)?;
        registry.register(GrooveQuantizeTemplate::classic_swing_16th(62.0)?)?;
        registry.register(GrooveQuantizeTemplate::tight_32nd_hihat()?)?;
        registry.register(GrooveQuantizeTemplate::laid_back_pocket_16th()?)?;
        Ok(registry)
    }

    pub fn register(
        &mut self,
        template: GrooveQuantizeTemplate,
    ) -> Result<(), GrooveQuantizeSpecError> {
        template.validate()?;
        if self.templates.contains_key(&template.id) {
            return Err(GrooveQuantizeSpecError::DuplicateTemplateId {
                template_id: template.id,
            });
        }
        self.templates.insert(template.id.clone(), template);
        Ok(())
    }

    pub fn upsert(
        &mut self,
        template: GrooveQuantizeTemplate,
    ) -> Result<(), GrooveQuantizeSpecError> {
        template.validate()?;
        self.templates.insert(template.id.clone(), template);
        Ok(())
    }

    pub fn get(&self, template_id: &str) -> Option<&GrooveQuantizeTemplate> {
        self.templates.get(template_id)
    }

    pub fn remove(
        &mut self,
        template_id: &str,
    ) -> Result<GrooveQuantizeTemplate, GrooveQuantizeSpecError> {
        self.templates.remove(template_id).ok_or_else(|| {
            GrooveQuantizeSpecError::TemplateNotFound {
                template_id: String::from(template_id),
            }
        })
    }

    pub fn len(&self) -> usize {
        self.templates.len()
    }

    pub fn is_empty(&self) -> bool {
        self.templates.is_empty()
    }

    pub fn list_ids(&self) -> Vec<String> {
        self.templates.keys().cloned().collect()
    }

    pub fn filter_by_grid(&self, grid: QuantizeGridDivision) -> Vec<&GrooveQuantizeTemplate> {
        self.templates
            .values()
            .filter(|tpl| tpl.grid == grid)
            .collect()
    }

    pub fn filter_by_tag(&self, tag: &str) -> Vec<&GrooveQuantizeTemplate> {
        self.templates
            .values()
            .filter(|tpl| tpl.tags.contains(tag))
            .collect()
    }

    pub fn quantize_with_template(
        &self,
        template_id: &str,
        notes: &[MidiNoteEvent],
        params: &GrooveQuantizeParams,
    ) -> Result<QuantizeBatchReport, GrooveQuantizeSpecError> {
        let template =
            self.get(template_id)
                .ok_or_else(|| GrooveQuantizeSpecError::TemplateNotFound {
                    template_id: String::from(template_id),
                })?;
        quantize_notes_batch(notes, template, params)
    }
}
