use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const GROOVE_QUANTIZE_STORAGE_KEY: &str = "groove_quantize_model_v1";
pub const GROOVE_QUANTIZE_SCHEMA_VERSION: u32 = 1;
pub const DEFAULT_PPQ: u32 = 480;
pub const MIN_PPQ: u32 = 24;
pub const MAX_PPQ: u32 = 9600;
pub const MIN_GRID_DIVISION: u32 = 1;
pub const MAX_GRID_DIVISION: u32 = 64;
pub const MIN_LENGTH_BEATS: u32 = 1;
pub const MAX_LENGTH_BEATS: u32 = 64;
pub const MAX_GROOVE_STEPS: usize = 256;
pub const MAX_TEMPLATE_ID_LEN: usize = 64;
pub const MAX_TEMPLATE_NAME_LEN: usize = 96;
pub const MIN_SWING_AMOUNT: f64 = 0.0;
pub const MAX_SWING_AMOUNT: f64 = 1.0;
pub const MIN_STRENGTH: f64 = 0.0;
pub const MAX_STRENGTH: f64 = 1.0;
pub const MIN_VELOCITY_SCALE: f64 = 0.0;
pub const MAX_VELOCITY_SCALE: f64 = 2.0;
pub const MIN_GATE_SCALE: f64 = 0.05;
pub const MAX_GATE_SCALE: f64 = 4.0;
pub const MAX_MIDI_VELOCITY: u8 = 127;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum GrooveQuantizeError {
    #[error("不支持的律动模板架构版本 {found}，当前仅支持版本 {expected}")]
    UnsupportedSchemaVersion { expected: u32, found: u32 },
    #[error("模板标识「{id}」非法：{reason}")]
    InvalidTemplateId { id: String, reason: String },
    #[error(
        "模板名称「{name}」非法：去除首尾空白后不能为空且字符数不能超过 {MAX_TEMPLATE_NAME_LEN}"
    )]
    InvalidTemplateName { name: String },
    #[error("每四分音符刻度数 {ppq} 超出允许范围 {MIN_PPQ}..={MAX_PPQ}")]
    InvalidPpq { ppq: u32 },
    #[error(
        "网格细分 {grid_division} 非法：必须在 {MIN_GRID_DIVISION}..={MAX_GRID_DIVISION} 范围内且单个步进至少包含 1 个刻度"
    )]
    InvalidGridDivision { grid_division: u32, ppq: u32 },
    #[error("模板拍数长度 {length_beats} 超出允许范围 {MIN_LENGTH_BEATS}..={MAX_LENGTH_BEATS}")]
    InvalidLengthBeats { length_beats: u32 },
    #[error("参数「{field}」取值「{value}」非有限浮点数")]
    NonFiniteValue { field: &'static str, value: String },
    #[error("参数「{field}」取值 {value} 超出允许范围 {min}..={max}")]
    OutOfRange {
        field: &'static str,
        value: String,
        min: String,
        max: String,
    },
    #[error("律动步进数量 {count} 超过上限 {MAX_GROOVE_STEPS}")]
    TooManySteps { count: usize },
    #[error("步进索引 {step_index} 超出模板总步进数 {total_steps}")]
    StepIndexOutOfBounds { step_index: u32, total_steps: u32 },
    #[error("步进索引 {step_index} 存在重复定义")]
    DuplicateStepIndex { step_index: u32 },
    #[error("步进列表未按 step_index 严格递增排列：索引 {previous} 之后出现 {current}")]
    UnsortedSteps { previous: u32, current: u32 },
    #[error(
        "步进 {step_index} 的时间偏移 {offset_ticks} 超过允许绝对值上限 {max_abs_offset_ticks}"
    )]
    TimingOffsetOutOfRange {
        step_index: u32,
        offset_ticks: i32,
        max_abs_offset_ticks: i32,
    },
    #[error("模板总步进数为零，无法执行量化计算")]
    EmptyGrid,
    #[error("JSON 序列化失败：{0}")]
    SerializeFailed(String),
    #[error("JSON 反序列化失败：{0}")]
    DeserializeFailed(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct GrooveStep {
    pub step_index: u32,
    pub timing_offset_ticks: i32,
    pub velocity_scale: f64,
    pub gate_scale: f64,
}

impl GrooveStep {
    pub const fn neutral(step_index: u32) -> Self {
        Self {
            step_index,
            timing_offset_ticks: 0,
            velocity_scale: 1.0,
            gate_scale: 1.0,
        }
    }

    pub fn validate(
        &self,
        total_steps: u32,
        max_abs_offset_ticks: i32,
    ) -> Result<(), GrooveQuantizeError> {
        if self.step_index >= total_steps {
            return Err(GrooveQuantizeError::StepIndexOutOfBounds {
                step_index: self.step_index,
                total_steps,
            });
        }
        let abs_offset = self.timing_offset_ticks.unsigned_abs();
        if abs_offset > max_abs_offset_ticks.max(0) as u32 {
            return Err(GrooveQuantizeError::TimingOffsetOutOfRange {
                step_index: self.step_index,
                offset_ticks: self.timing_offset_ticks,
                max_abs_offset_ticks,
            });
        }
        validate_finite_range(
            "velocity_scale",
            self.velocity_scale,
            MIN_VELOCITY_SCALE,
            MAX_VELOCITY_SCALE,
        )?;
        validate_finite_range(
            "gate_scale",
            self.gate_scale,
            MIN_GATE_SCALE,
            MAX_GATE_SCALE,
        )?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct QuantizeParams {
    pub timing_strength: f64,
    pub velocity_strength: f64,
    pub gate_strength: f64,
    pub preserve_offbeat: bool,
}

impl QuantizeParams {
    pub const fn full() -> Self {
        Self {
            timing_strength: 1.0,
            velocity_strength: 1.0,
            gate_strength: 1.0,
            preserve_offbeat: false,
        }
    }

    pub const fn neutral() -> Self {
        Self {
            timing_strength: 0.0,
            velocity_strength: 0.0,
            gate_strength: 0.0,
            preserve_offbeat: false,
        }
    }

    pub fn validate(&self) -> Result<(), GrooveQuantizeError> {
        validate_finite_range(
            "timing_strength",
            self.timing_strength,
            MIN_STRENGTH,
            MAX_STRENGTH,
        )?;
        validate_finite_range(
            "velocity_strength",
            self.velocity_strength,
            MIN_STRENGTH,
            MAX_STRENGTH,
        )?;
        validate_finite_range(
            "gate_strength",
            self.gate_strength,
            MIN_STRENGTH,
            MAX_STRENGTH,
        )?;
        Ok(())
    }

    pub fn clamped(&self) -> Result<Self, GrooveQuantizeError> {
        Ok(Self {
            timing_strength: clamp_finite(
                "timing_strength",
                self.timing_strength,
                MIN_STRENGTH,
                MAX_STRENGTH,
            )?,
            velocity_strength: clamp_finite(
                "velocity_strength",
                self.velocity_strength,
                MIN_STRENGTH,
                MAX_STRENGTH,
            )?,
            gate_strength: clamp_finite(
                "gate_strength",
                self.gate_strength,
                MIN_STRENGTH,
                MAX_STRENGTH,
            )?,
            preserve_offbeat: self.preserve_offbeat,
        })
    }
}

impl Default for QuantizeParams {
    fn default() -> Self {
        Self::full()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GrooveTemplate {
    pub schema_version: u32,
    pub template_id: String,
    pub name: String,
    pub ppq: u32,
    pub grid_division: u32,
    pub length_beats: u32,
    pub swing_amount: f64,
    pub steps: Vec<GrooveStep>,
}

impl GrooveTemplate {
    pub fn straight_16th(
        template_id: impl Into<String>,
        name: impl Into<String>,
        ppq: u32,
    ) -> Result<Self, GrooveQuantizeError> {
        let template = Self {
            schema_version: GROOVE_QUANTIZE_SCHEMA_VERSION,
            template_id: template_id.into(),
            name: name.into(),
            ppq,
            grid_division: 16,
            length_beats: 4,
            swing_amount: 0.0,
            steps: Vec::new(),
        };
        template.validate()?;
        Ok(template)
    }

    pub fn swing_16th(
        template_id: impl Into<String>,
        name: impl Into<String>,
        ppq: u32,
        swing_amount: f64,
    ) -> Result<Self, GrooveQuantizeError> {
        let template = Self {
            schema_version: GROOVE_QUANTIZE_SCHEMA_VERSION,
            template_id: template_id.into(),
            name: name.into(),
            ppq,
            grid_division: 16,
            length_beats: 4,
            swing_amount,
            steps: Vec::new(),
        };
        template.validate()?;
        Ok(template)
    }

    pub fn step_ticks(&self) -> Result<u64, GrooveQuantizeError> {
        if !(MIN_PPQ..=MAX_PPQ).contains(&self.ppq) {
            return Err(GrooveQuantizeError::InvalidPpq { ppq: self.ppq });
        }
        if !(MIN_GRID_DIVISION..=MAX_GRID_DIVISION).contains(&self.grid_division) {
            return Err(GrooveQuantizeError::InvalidGridDivision {
                grid_division: self.grid_division,
                ppq: self.ppq,
            });
        }
        let ticks = (self.ppq as u64).saturating_mul(4) / (self.grid_division as u64);
        if ticks == 0 {
            return Err(GrooveQuantizeError::InvalidGridDivision {
                grid_division: self.grid_division,
                ppq: self.ppq,
            });
        }
        Ok(ticks)
    }

    pub fn total_steps(&self) -> Result<u32, GrooveQuantizeError> {
        if !(MIN_LENGTH_BEATS..=MAX_LENGTH_BEATS).contains(&self.length_beats) {
            return Err(GrooveQuantizeError::InvalidLengthBeats {
                length_beats: self.length_beats,
            });
        }
        if !(MIN_GRID_DIVISION..=MAX_GRID_DIVISION).contains(&self.grid_division) {
            return Err(GrooveQuantizeError::InvalidGridDivision {
                grid_division: self.grid_division,
                ppq: self.ppq,
            });
        }
        let raw = (self.length_beats as u64).saturating_mul(self.grid_division as u64) / 4;
        if raw == 0 {
            return Err(GrooveQuantizeError::EmptyGrid);
        }
        Ok(raw.min(u32::MAX as u64) as u32)
    }

    pub fn loop_length_ticks(&self) -> Result<u64, GrooveQuantizeError> {
        let _ = self.step_ticks()?;
        let _ = self.total_steps()?;
        Ok((self.ppq as u64).saturating_mul(self.length_beats as u64))
    }

    pub fn max_abs_timing_offset_ticks(&self) -> i32 {
        (self.ppq / 2).min(i32::MAX as u32) as i32
    }

    pub fn canonicalize_steps(&mut self) -> Result<(), GrooveQuantizeError> {
        self.steps.sort_by_key(|step| step.step_index);
        for pair in self.steps.windows(2) {
            if pair[0].step_index == pair[1].step_index {
                return Err(GrooveQuantizeError::DuplicateStepIndex {
                    step_index: pair[0].step_index,
                });
            }
        }
        Ok(())
    }

    pub fn validate(&self) -> Result<(), GrooveQuantizeError> {
        if self.schema_version != GROOVE_QUANTIZE_SCHEMA_VERSION {
            return Err(GrooveQuantizeError::UnsupportedSchemaVersion {
                expected: GROOVE_QUANTIZE_SCHEMA_VERSION,
                found: self.schema_version,
            });
        }
        validate_template_id(&self.template_id)?;
        let trimmed_name = self.name.trim();
        if trimmed_name.is_empty() || self.name.chars().count() > MAX_TEMPLATE_NAME_LEN {
            return Err(GrooveQuantizeError::InvalidTemplateName {
                name: self.name.clone(),
            });
        }
        let _ = self.step_ticks()?;
        let total_steps = self.total_steps()?;
        validate_finite_range(
            "swing_amount",
            self.swing_amount,
            MIN_SWING_AMOUNT,
            MAX_SWING_AMOUNT,
        )?;
        if self.steps.len() > MAX_GROOVE_STEPS {
            return Err(GrooveQuantizeError::TooManySteps {
                count: self.steps.len(),
            });
        }
        let max_abs_offset_ticks = self.max_abs_timing_offset_ticks();
        let mut previous_index: Option<u32> = None;
        for step in &self.steps {
            if let Some(prev) = previous_index {
                if step.step_index == prev {
                    return Err(GrooveQuantizeError::DuplicateStepIndex {
                        step_index: step.step_index,
                    });
                }
                if step.step_index < prev {
                    return Err(GrooveQuantizeError::UnsortedSteps {
                        previous: prev,
                        current: step.step_index,
                    });
                }
            }
            step.validate(total_steps, max_abs_offset_ticks)?;
            previous_index = Some(step.step_index);
        }
        Ok(())
    }

    pub fn swing_offset_ticks(&self, step_index: u32) -> Result<i64, GrooveQuantizeError> {
        let step_ticks = self.step_ticks()?;
        validate_finite_range(
            "swing_amount",
            self.swing_amount,
            MIN_SWING_AMOUNT,
            MAX_SWING_AMOUNT,
        )?;
        if step_index % 2 == 1 {
            Ok(((step_ticks as f64) * self.swing_amount * 0.5).round() as i64)
        } else {
            Ok(0)
        }
    }

    pub fn step_at(&self, step_index: u32) -> Option<&GrooveStep> {
        self.steps
            .binary_search_by_key(&step_index, |step| step.step_index)
            .ok()
            .and_then(|idx| self.steps.get(idx))
    }

    pub fn apply_to_tick(
        &self,
        tick: u64,
        params: &QuantizeParams,
    ) -> Result<u64, GrooveQuantizeError> {
        self.validate()?;
        params.validate()?;
        let step_ticks = self.step_ticks()?;
        let total_steps = self.total_steps()? as u64;
        if total_steps == 0 {
            return Err(GrooveQuantizeError::EmptyGrid);
        }
        let nearest_step = tick.saturating_add(step_ticks / 2) / step_ticks;
        let grid_tick = nearest_step.saturating_mul(step_ticks);
        let wrapped_step = (nearest_step % total_steps) as u32;
        let template_offset = self
            .step_at(wrapped_step)
            .map_or(0_i64, |step| step.timing_offset_ticks as i64);
        let apply_swing = !(params.preserve_offbeat && wrapped_step % 2 == 1);
        let swing_offset = if apply_swing {
            self.swing_offset_ticks(wrapped_step)?
        } else {
            0
        };
        let target_tick = (grid_tick as f64) + (template_offset as f64) + (swing_offset as f64);
        let blended = (tick as f64) + (target_tick - (tick as f64)) * params.timing_strength;
        if blended <= 0.0 {
            Ok(0)
        } else {
            Ok(blended.round() as u64)
        }
    }

    pub fn apply_to_velocity(
        &self,
        velocity: u8,
        step_index: u32,
        params: &QuantizeParams,
    ) -> Result<u8, GrooveQuantizeError> {
        self.validate()?;
        params.validate()?;
        let total_steps = self.total_steps()?;
        let wrapped_step = step_index % total_steps;
        let scale = self
            .step_at(wrapped_step)
            .map_or(1.0, |step| step.velocity_scale);
        let blended_scale = 1.0 + (scale - 1.0) * params.velocity_strength;
        let scaled = ((velocity as f64) * blended_scale).round();
        Ok(scaled.clamp(0.0, MAX_MIDI_VELOCITY as f64) as u8)
    }

    pub fn apply_to_gate(
        &self,
        duration_ticks: u64,
        step_index: u32,
        params: &QuantizeParams,
    ) -> Result<u64, GrooveQuantizeError> {
        self.validate()?;
        params.validate()?;
        let total_steps = self.total_steps()?;
        let wrapped_step = step_index % total_steps;
        let scale = self
            .step_at(wrapped_step)
            .map_or(1.0, |step| step.gate_scale);
        let blended_scale = 1.0 + (scale - 1.0) * params.gate_strength;
        let scaled = ((duration_ticks as f64) * blended_scale).round();
        if duration_ticks == 0 {
            Ok(0)
        } else {
            Ok(scaled.max(1.0) as u64)
        }
    }

    pub fn to_json(&self) -> Result<String, GrooveQuantizeError> {
        self.validate()?;
        serde_json::to_string(self)
            .map_err(|err| GrooveQuantizeError::SerializeFailed(err.to_string()))
    }

    pub fn from_json(json: &str) -> Result<Self, GrooveQuantizeError> {
        let template: Self = serde_json::from_str(json)
            .map_err(|err| GrooveQuantizeError::DeserializeFailed(err.to_string()))?;
        template.validate()?;
        Ok(template)
    }
}

fn validate_template_id(id: &str) -> Result<(), GrooveQuantizeError> {
    if id.is_empty() || id.len() > MAX_TEMPLATE_ID_LEN {
        return Err(GrooveQuantizeError::InvalidTemplateId {
            id: id.to_string(),
            reason: format!("长度必须在 1..={MAX_TEMPLATE_ID_LEN} 字节之间"),
        });
    }
    if !id
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
    {
        return Err(GrooveQuantizeError::InvalidTemplateId {
            id: id.to_string(),
            reason: "仅允许 ASCII 字母、数字、下划线、连字符和句点".to_string(),
        });
    }
    Ok(())
}

fn validate_finite_range(
    field: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), GrooveQuantizeError> {
    if !value.is_finite() {
        return Err(GrooveQuantizeError::NonFiniteValue {
            field,
            value: value.to_string(),
        });
    }
    if value < min || value > max {
        return Err(GrooveQuantizeError::OutOfRange {
            field,
            value: value.to_string(),
            min: min.to_string(),
            max: max.to_string(),
        });
    }
    Ok(())
}

fn clamp_finite(
    field: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<f64, GrooveQuantizeError> {
    if !value.is_finite() {
        return Err(GrooveQuantizeError::NonFiniteValue {
            field,
            value: value.to_string(),
        });
    }
    Ok(value.clamp(min, max))
}

#[cfg(test)]
mod tests;
