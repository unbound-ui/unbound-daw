use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MAX_MACROS: usize = 64;
const MAX_SCENES: usize = 128;
const MAX_AUDIT_ENTRIES: usize = 128;
const EPSILON: f64 = 1e-9;

#[derive(Debug, Clone, PartialEq)]
pub enum MorphBankError {
    InvalidIdentifier {
        field: &'static str,
        reason: &'static str,
    },
    EmptyMacroName,
    DuplicateMacroId(u32),
    DuplicateSceneId(u32),
    MacroNotFound(u32),
    SceneNotFound(u32),
    MacroLimitExceeded {
        max: usize,
    },
    SceneLimitExceeded {
        max: usize,
    },
    InvalidRange {
        min: f64,
        max: f64,
    },
    InvalidDefaultValue {
        macro_id: u32,
        value: f64,
        min: f64,
        max: f64,
    },
    NonFiniteNumber {
        field: &'static str,
    },
    InvalidCrossfaderPosition {
        value: f64,
    },
    InvalidMorphDuration {
        duration_ms: f64,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidTempo {
        bpm: f64,
    },
    InvalidBeatDuration {
        beats: f64,
    },
    SameSceneSlot {
        scene_id: u32,
    },
    SlotNotAssigned {
        slot: CrossfaderSlot,
    },
    InvalidSlewRate {
        max_delta_per_sec: f64,
    },
    InvalidStepCount {
        steps: u32,
    },
    InvalidTransitionState {
        expected: &'static str,
        actual: MorphPlaybackState,
    },
    MacroValueOutOfRange {
        macro_id: u32,
        value: f64,
        min: f64,
        max: f64,
    },
}

impl fmt::Display for MorphBankError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidIdentifier { field, reason } => {
                write!(f, "字段 {field} 标识无效：{reason}")
            }
            Self::EmptyMacroName => write!(f, "宏参数名称不能为空"),
            Self::DuplicateMacroId(id) => write!(f, "宏参数编号 {id} 已存在"),
            Self::DuplicateSceneId(id) => write!(f, "场景快照编号 {id} 已存在"),
            Self::MacroNotFound(id) => write!(f, "未找到宏参数编号 {id}"),
            Self::SceneNotFound(id) => write!(f, "未找到场景快照编号 {id}"),
            Self::MacroLimitExceeded { max } => write!(f, "宏参数数量超过上限 {max}"),
            Self::SceneLimitExceeded { max } => write!(f, "场景快照数量超过上限 {max}"),
            Self::InvalidRange { min, max } => {
                write!(f, "宏参数取值范围无效：最小值 {min} 必须小于最大值 {max}")
            }
            Self::InvalidDefaultValue {
                macro_id,
                value,
                min,
                max,
            } => write!(
                f,
                "宏参数 {macro_id} 默认值 {value} 超出范围 [{min}, {max}]"
            ),
            Self::NonFiniteNumber { field } => write!(f, "字段 {field} 必须为有限实数"),
            Self::InvalidCrossfaderPosition { value } => {
                write!(f, "交叉推子位置 {value} 无效，必须在 [0.0, 1.0] 范围内")
            }
            Self::InvalidMorphDuration { duration_ms } => {
                write!(f, "变形时长 {duration_ms} 毫秒无效，必须为非负有限实数")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率 {sample_rate_hz} Hz 无效，必须大于 0")
            }
            Self::InvalidTempo { bpm } => {
                write!(f, "速度 {bpm} BPM 无效，必须位于 (0.0, 999.0]")
            }
            Self::InvalidBeatDuration { beats } => {
                write!(f, "拍数 {beats} 无效，必须为非负有限实数")
            }
            Self::SameSceneSlot { scene_id } => {
                write!(f, "场景快照 {scene_id} 不能同时分配给 A 与 B 槽位")
            }
            Self::SlotNotAssigned { slot } => {
                write!(f, "交叉推子槽位 {} 尚未绑定场景快照", slot.label_zh())
            }
            Self::InvalidSlewRate { max_delta_per_sec } => {
                write!(f, "斜率限制 {max_delta_per_sec} 无效，必须为正有限实数")
            }
            Self::InvalidStepCount { steps } => {
                write!(f, "步进档位数量 {steps} 无效，至少需要 2 档")
            }
            Self::InvalidTransitionState { expected, actual } => {
                write!(
                    f,
                    "变形状态机异常：期望 {expected}，当前为 {}",
                    actual.label_zh()
                )
            }
            Self::MacroValueOutOfRange {
                macro_id,
                value,
                min,
                max,
            } => write!(
                f,
                "宏参数 {macro_id} 的场景值 {value} 超出范围 [{min}, {max}]"
            ),
        }
    }
}

impl std::error::Error for MorphBankError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CrossfaderSlot {
    SceneA,
    SceneB,
}

impl CrossfaderSlot {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::SceneA => "场景 A",
            Self::SceneB => "场景 B",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MorphCurve {
    Linear,
    SmoothStep,
    EqualPower,
    ExponentialIn,
    ExponentialOut,
    SCurve,
}

impl MorphCurve {
    pub fn evaluate(self, t: f64) -> f64 {
        let x = if t.is_finite() {
            t.clamp(0.0, 1.0)
        } else {
            0.0
        };
        match self {
            Self::Linear => x,
            Self::SmoothStep => x * x * (3.0 - 2.0 * x),
            Self::EqualPower => (x * core::f64::consts::FRAC_PI_2).sin(),
            Self::ExponentialIn => x * x,
            Self::ExponentialOut => 1.0 - (1.0 - x) * (1.0 - x),
            Self::SCurve => x * x * x * (x * (x * 6.0 - 15.0) + 10.0),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Linear => "线性",
            Self::SmoothStep => "平滑阶跃",
            Self::EqualPower => "等功率",
            Self::ExponentialIn => "指数渐入",
            Self::ExponentialOut => "指数渐出",
            Self::SCurve => "五次 S 曲线",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MacroScaleMode {
    Linear,
    Logarithmic,
    Bipolar,
    Stepped { steps: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MorphSyncMode {
    FreeTimeMs(f64),
    BeatQuantized { beats: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MacroAssignmentPolicy {
    Morphable,
    InstantSnap,
    LockedIgnore,
}

impl MacroAssignmentPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Morphable => "可平滑变形",
            Self::InstantSnap => "过半瞬切",
            Self::LockedIgnore => "锁定忽略",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MorphPlaybackState {
    Idle,
    Morphing,
    Paused,
    Completed,
}

impl MorphPlaybackState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Idle => "空闲",
            Self::Morphing => "变形中",
            Self::Paused => "已暂停",
            Self::Completed => "已完成",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroParamSpec {
    pub macro_id: u32,
    pub name: String,
    pub unit: String,
    pub min_value: f64,
    pub max_value: f64,
    pub default_value: f64,
    pub scale_mode: MacroScaleMode,
    pub policy: MacroAssignmentPolicy,
    pub curve_override: Option<MorphCurve>,
    pub max_slew_per_sec: Option<f64>,
}

impl MacroParamSpec {
    pub fn validate(&self) -> Result<(), MorphBankError> {
        if self.name.trim().is_empty() {
            return Err(MorphBankError::EmptyMacroName);
        }
        if !self.min_value.is_finite() {
            return Err(MorphBankError::NonFiniteNumber { field: "min_value" });
        }
        if !self.max_value.is_finite() {
            return Err(MorphBankError::NonFiniteNumber { field: "max_value" });
        }
        if !self.default_value.is_finite() {
            return Err(MorphBankError::NonFiniteNumber {
                field: "default_value",
            });
        }
        if self.min_value >= self.max_value {
            return Err(MorphBankError::InvalidRange {
                min: self.min_value,
                max: self.max_value,
            });
        }
        if matches!(self.scale_mode, MacroScaleMode::Logarithmic) && self.min_value <= 0.0 {
            return Err(MorphBankError::InvalidRange {
                min: self.min_value,
                max: self.max_value,
            });
        }
        if let MacroScaleMode::Stepped { steps } = self.scale_mode
            && steps < 2
        {
            return Err(MorphBankError::InvalidStepCount { steps });
        }
        if self.default_value < self.min_value - EPSILON
            || self.default_value > self.max_value + EPSILON
        {
            return Err(MorphBankError::InvalidDefaultValue {
                macro_id: self.macro_id,
                value: self.default_value,
                min: self.min_value,
                max: self.max_value,
            });
        }
        if let Some(slew) = self.max_slew_per_sec
            && (!slew.is_finite() || slew <= 0.0)
        {
            return Err(MorphBankError::InvalidSlewRate {
                max_delta_per_sec: slew,
            });
        }
        Ok(())
    }

    pub fn clamp_value(&self, value: f64) -> f64 {
        if !value.is_finite() {
            return self.default_value.clamp(self.min_value, self.max_value);
        }
        value.clamp(self.min_value, self.max_value)
    }

    pub fn normalize(&self, value: f64) -> f64 {
        let clamped = self.clamp_value(value);
        match self.scale_mode {
            MacroScaleMode::Logarithmic => {
                let lo = self.min_value.ln();
                let hi = self.max_value.ln();
                ((clamped.ln() - lo) / (hi - lo)).clamp(0.0, 1.0)
            }
            MacroScaleMode::Linear | MacroScaleMode::Bipolar | MacroScaleMode::Stepped { .. } => {
                ((clamped - self.min_value) / (self.max_value - self.min_value)).clamp(0.0, 1.0)
            }
        }
    }

    pub fn denormalize(&self, normalized: f64) -> f64 {
        let n = if normalized.is_finite() {
            normalized.clamp(0.0, 1.0)
        } else {
            0.0
        };
        match self.scale_mode {
            MacroScaleMode::Logarithmic => {
                let lo = self.min_value.ln();
                let hi = self.max_value.ln();
                (lo + (hi - lo) * n)
                    .exp()
                    .clamp(self.min_value, self.max_value)
            }
            MacroScaleMode::Stepped { steps } => {
                let max_idx = (steps.saturating_sub(1)) as f64;
                let quantized = (n * max_idx).round() / max_idx;
                self.min_value + (self.max_value - self.min_value) * quantized
            }
            MacroScaleMode::Linear | MacroScaleMode::Bipolar => {
                self.min_value + (self.max_value - self.min_value) * n
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SceneSnapshot {
    pub scene_id: u32,
    pub label: String,
    pub values: BTreeMap<u32, f64>,
    pub tags: BTreeSet<String>,
    pub preferred_curve: Option<MorphCurve>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrossfaderAssignment {
    pub slot_a: Option<u32>,
    pub slot_b: Option<u32>,
    pub position: f64,
    pub active_curve: MorphCurve,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MorphTransitionPlan {
    pub from_position: f64,
    pub to_position: f64,
    pub duration_ms: f64,
    pub curve: MorphCurve,
    pub sync_mode: MorphSyncMode,
    pub elapsed_ms: f64,
    pub state: MorphPlaybackState,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EvaluatedMacroValue {
    pub macro_id: u32,
    pub raw_value: f64,
    pub normalized_value: f64,
    pub value_a: f64,
    pub value_b: f64,
    pub applied_curve: MorphCurve,
    pub slew_limited: bool,
    pub policy: MacroAssignmentPolicy,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MorphBankSnapshot {
    pub bank_id: u32,
    pub position: f64,
    pub curved_blend: f64,
    pub slot_a: Option<u32>,
    pub slot_b: Option<u32>,
    pub playback_state: MorphPlaybackState,
    pub values: BTreeMap<u32, EvaluatedMacroValue>,
    pub diagnostic_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MorphAuditEntry {
    pub seq: u64,
    pub from_position: f64,
    pub to_position: f64,
    pub duration_ms: f64,
    pub summary_zh: String,
}

#[derive(Debug, Clone)]
pub struct SceneMacroMorphBank {
    pub bank_id: u32,
    pub bank_name: String,
    macros: BTreeMap<u32, MacroParamSpec>,
    scenes: BTreeMap<u32, SceneSnapshot>,
    assignment: CrossfaderAssignment,
    active_transition: Option<MorphTransitionPlan>,
    last_outputs: BTreeMap<u32, f64>,
    audit_log: Vec<MorphAuditEntry>,
    next_seq: u64,
}

pub fn beat_duration_to_ms(beats: f64, bpm: f64) -> Result<f64, MorphBankError> {
    if !beats.is_finite() || beats < 0.0 {
        return Err(MorphBankError::InvalidBeatDuration { beats });
    }
    if !bpm.is_finite() || bpm <= 0.0 || bpm > 999.0 {
        return Err(MorphBankError::InvalidTempo { bpm });
    }
    Ok(beats * (60_000.0 / bpm))
}

pub fn samples_to_ms(samples: u64, sample_rate_hz: u32) -> Result<f64, MorphBankError> {
    if sample_rate_hz == 0 {
        return Err(MorphBankError::InvalidSampleRate { sample_rate_hz });
    }
    Ok((samples as f64) * 1000.0 / (sample_rate_hz as f64))
}

impl SceneMacroMorphBank {
    pub fn new(bank_id: u32, bank_name: &str) -> Result<Self, MorphBankError> {
        let trimmed = bank_name.trim();
        if trimmed.is_empty() {
            return Err(MorphBankError::InvalidIdentifier {
                field: "bank_name",
                reason: "名称不能为空",
            });
        }
        Ok(Self {
            bank_id,
            bank_name: trimmed.to_string(),
            macros: BTreeMap::new(),
            scenes: BTreeMap::new(),
            assignment: CrossfaderAssignment {
                slot_a: None,
                slot_b: None,
                position: 0.0,
                active_curve: MorphCurve::SmoothStep,
            },
            active_transition: None,
            last_outputs: BTreeMap::new(),
            audit_log: Vec::new(),
            next_seq: 1,
        })
    }

    pub fn register_macro(&mut self, spec: MacroParamSpec) -> Result<(), MorphBankError> {
        spec.validate()?;
        if self.macros.contains_key(&spec.macro_id) {
            return Err(MorphBankError::DuplicateMacroId(spec.macro_id));
        }
        if self.macros.len() >= MAX_MACROS {
            return Err(MorphBankError::MacroLimitExceeded { max: MAX_MACROS });
        }
        let default_clamped = spec.clamp_value(spec.default_value);
        self.last_outputs.insert(spec.macro_id, default_clamped);
        self.macros.insert(spec.macro_id, spec);
        Ok(())
    }

    pub fn set_macro_policy(
        &mut self,
        macro_id: u32,
        policy: MacroAssignmentPolicy,
    ) -> Result<(), MorphBankError> {
        let spec = self
            .macros
            .get_mut(&macro_id)
            .ok_or(MorphBankError::MacroNotFound(macro_id))?;
        spec.policy = policy;
        Ok(())
    }

    pub fn capture_scene(
        &mut self,
        scene_id: u32,
        label: &str,
        overrides: &BTreeMap<u32, f64>,
        preferred_curve: Option<MorphCurve>,
        tags: BTreeSet<String>,
    ) -> Result<(), MorphBankError> {
        let trimmed = label.trim();
        if trimmed.is_empty() {
            return Err(MorphBankError::InvalidIdentifier {
                field: "scene_label",
                reason: "场景名称不能为空",
            });
        }
        if self.scenes.contains_key(&scene_id) {
            return Err(MorphBankError::DuplicateSceneId(scene_id));
        }
        if self.scenes.len() >= MAX_SCENES {
            return Err(MorphBankError::SceneLimitExceeded { max: MAX_SCENES });
        }
        let mut values = BTreeMap::new();
        for (macro_id, raw) in overrides {
            let spec = self
                .macros
                .get(macro_id)
                .ok_or(MorphBankError::MacroNotFound(*macro_id))?;
            if !raw.is_finite() {
                return Err(MorphBankError::NonFiniteNumber {
                    field: "scene_macro_value",
                });
            }
            if *raw < spec.min_value - EPSILON || *raw > spec.max_value + EPSILON {
                return Err(MorphBankError::MacroValueOutOfRange {
                    macro_id: *macro_id,
                    value: *raw,
                    min: spec.min_value,
                    max: spec.max_value,
                });
            }
            values.insert(*macro_id, spec.clamp_value(*raw));
        }
        for (macro_id, spec) in &self.macros {
            values
                .entry(*macro_id)
                .or_insert_with(|| spec.clamp_value(spec.default_value));
        }
        self.scenes.insert(
            scene_id,
            SceneSnapshot {
                scene_id,
                label: trimmed.to_string(),
                values,
                tags,
                preferred_curve,
            },
        );
        Ok(())
    }

    pub fn assign_slot(
        &mut self,
        slot: CrossfaderSlot,
        scene_id: u32,
    ) -> Result<(), MorphBankError> {
        if !self.scenes.contains_key(&scene_id) {
            return Err(MorphBankError::SceneNotFound(scene_id));
        }
        match slot {
            CrossfaderSlot::SceneA => {
                if self.assignment.slot_b == Some(scene_id) {
                    return Err(MorphBankError::SameSceneSlot { scene_id });
                }
                self.assignment.slot_a = Some(scene_id);
            }
            CrossfaderSlot::SceneB => {
                if self.assignment.slot_a == Some(scene_id) {
                    return Err(MorphBankError::SameSceneSlot { scene_id });
                }
                self.assignment.slot_b = Some(scene_id);
            }
        }
        Ok(())
    }

    pub fn swap_slots(&mut self) -> Result<(), MorphBankError> {
        if self.assignment.slot_a.is_none() {
            return Err(MorphBankError::SlotNotAssigned {
                slot: CrossfaderSlot::SceneA,
            });
        }
        if self.assignment.slot_b.is_none() {
            return Err(MorphBankError::SlotNotAssigned {
                slot: CrossfaderSlot::SceneB,
            });
        }
        core::mem::swap(&mut self.assignment.slot_a, &mut self.assignment.slot_b);
        self.assignment.position = (1.0 - self.assignment.position).clamp(0.0, 1.0);
        self.record_audit(
            1.0 - self.assignment.position,
            self.assignment.position,
            0.0,
            "已互换 A/B 槽位并翻转交叉推子位置".to_string(),
        );
        Ok(())
    }

    pub fn set_curve(&mut self, curve: MorphCurve) {
        self.assignment.active_curve = curve;
    }

    pub fn assignment(&self) -> &CrossfaderAssignment {
        &self.assignment
    }

    pub fn active_transition(&self) -> Option<&MorphTransitionPlan> {
        self.active_transition.as_ref()
    }

    pub fn audit_log(&self) -> &[MorphAuditEntry] {
        &self.audit_log
    }

    pub fn set_crossfader_position(
        &mut self,
        position: f64,
    ) -> Result<MorphBankSnapshot, MorphBankError> {
        if !position.is_finite() || !(0.0..=1.0).contains(&position) {
            return Err(MorphBankError::InvalidCrossfaderPosition { value: position });
        }
        let previous = self.assignment.position;
        self.assignment.position = position;
        self.active_transition = None;
        self.record_audit(
            previous,
            position,
            0.0,
            format!("手动设定交叉推子位置为 {:.3}", position),
        );
        self.evaluate_internal(None)
    }

    pub fn start_morph(
        &mut self,
        target_position: f64,
        sync_mode: MorphSyncMode,
        bpm: f64,
        curve: Option<MorphCurve>,
    ) -> Result<MorphTransitionPlan, MorphBankError> {
        if !target_position.is_finite() || !(0.0..=1.0).contains(&target_position) {
            return Err(MorphBankError::InvalidCrossfaderPosition {
                value: target_position,
            });
        }
        if self.assignment.slot_a.is_none() {
            return Err(MorphBankError::SlotNotAssigned {
                slot: CrossfaderSlot::SceneA,
            });
        }
        if self.assignment.slot_b.is_none() {
            return Err(MorphBankError::SlotNotAssigned {
                slot: CrossfaderSlot::SceneB,
            });
        }
        let duration_ms = match sync_mode {
            MorphSyncMode::FreeTimeMs(ms) => {
                if !ms.is_finite() || ms < 0.0 {
                    return Err(MorphBankError::InvalidMorphDuration { duration_ms: ms });
                }
                ms
            }
            MorphSyncMode::BeatQuantized { beats } => beat_duration_to_ms(beats, bpm)?,
        };
        let resolved_curve = curve.unwrap_or(self.assignment.active_curve);
        let plan = MorphTransitionPlan {
            from_position: self.assignment.position,
            to_position: target_position,
            duration_ms,
            curve: resolved_curve,
            sync_mode,
            elapsed_ms: 0.0,
            state: if duration_ms <= EPSILON {
                self.assignment.position = target_position;
                MorphPlaybackState::Completed
            } else {
                MorphPlaybackState::Morphing
            },
        };
        self.record_audit(
            plan.from_position,
            plan.to_position,
            duration_ms,
            format!(
                "启动变形过渡：{:.3} -> {:.3}，时长 {:.1} 毫秒，曲线{}",
                plan.from_position,
                plan.to_position,
                duration_ms,
                resolved_curve.label_zh()
            ),
        );
        self.active_transition = Some(plan.clone());
        Ok(plan)
    }

    pub fn pause_morph(&mut self) -> Result<(), MorphBankError> {
        let Some(plan) = self.active_transition.as_mut() else {
            return Err(MorphBankError::InvalidTransitionState {
                expected: "变形中",
                actual: MorphPlaybackState::Idle,
            });
        };
        if plan.state != MorphPlaybackState::Morphing {
            return Err(MorphBankError::InvalidTransitionState {
                expected: "变形中",
                actual: plan.state,
            });
        }
        plan.state = MorphPlaybackState::Paused;
        Ok(())
    }

    pub fn resume_morph(&mut self) -> Result<(), MorphBankError> {
        let Some(plan) = self.active_transition.as_mut() else {
            return Err(MorphBankError::InvalidTransitionState {
                expected: "已暂停",
                actual: MorphPlaybackState::Idle,
            });
        };
        if plan.state != MorphPlaybackState::Paused {
            return Err(MorphBankError::InvalidTransitionState {
                expected: "已暂停",
                actual: plan.state,
            });
        }
        plan.state = MorphPlaybackState::Morphing;
        Ok(())
    }

    pub fn cancel_morph(&mut self) {
        self.active_transition = None;
    }

    pub fn advance_morph_ms(&mut self, delta_ms: f64) -> Result<MorphBankSnapshot, MorphBankError> {
        if !delta_ms.is_finite() || delta_ms < 0.0 {
            return Err(MorphBankError::InvalidMorphDuration {
                duration_ms: delta_ms,
            });
        }
        if let Some(plan) = self.active_transition.as_mut()
            && plan.state == MorphPlaybackState::Morphing
        {
            plan.elapsed_ms = (plan.elapsed_ms + delta_ms).min(plan.duration_ms);
            let progress = if plan.duration_ms <= EPSILON {
                1.0
            } else {
                (plan.elapsed_ms / plan.duration_ms).clamp(0.0, 1.0)
            };
            let curved = plan.curve.evaluate(progress);
            self.assignment.position = (plan.from_position
                + (plan.to_position - plan.from_position) * curved)
                .clamp(0.0, 1.0);
            if plan.elapsed_ms >= plan.duration_ms - EPSILON {
                self.assignment.position = plan.to_position;
                plan.state = MorphPlaybackState::Completed;
            }
        }
        self.evaluate_internal(None)
    }

    pub fn evaluate_snapshot(&mut self) -> Result<MorphBankSnapshot, MorphBankError> {
        self.evaluate_internal(None)
    }

    pub fn evaluate_with_slew(
        &mut self,
        delta_ms: f64,
    ) -> Result<MorphBankSnapshot, MorphBankError> {
        if !delta_ms.is_finite() || delta_ms < 0.0 {
            return Err(MorphBankError::InvalidMorphDuration {
                duration_ms: delta_ms,
            });
        }
        self.evaluate_internal(Some(delta_ms))
    }

    pub fn compute_diff_between_slots(&self) -> Result<BTreeMap<u32, f64>, MorphBankError> {
        let (scene_a, scene_b) = self.assigned_scenes()?;
        let mut diffs = BTreeMap::new();
        for macro_id in self.macros.keys() {
            let val_a = scene_a.values.get(macro_id).copied().unwrap_or(0.0);
            let val_b = scene_b.values.get(macro_id).copied().unwrap_or(0.0);
            diffs.insert(*macro_id, val_b - val_a);
        }
        Ok(diffs)
    }

    pub fn format_status_report_zh(&self) -> String {
        let slot_a_desc = self
            .assignment
            .slot_a
            .and_then(|id| self.scenes.get(&id))
            .map(|s| format!("{} (#{})", s.label, s.scene_id))
            .unwrap_or_else(|| "未分配".to_string());
        let slot_b_desc = self
            .assignment
            .slot_b
            .and_then(|id| self.scenes.get(&id))
            .map(|s| format!("{} (#{})", s.label, s.scene_id))
            .unwrap_or_else(|| "未分配".to_string());
        let state = self
            .active_transition
            .as_ref()
            .map(|p| p.state)
            .unwrap_or(MorphPlaybackState::Idle);
        format!(
            "变形推子库[{}]：槽位 A={}，槽位 B={}，位置={:.3}，曲线={}，状态={}，宏参数数={}，场景数={}，审计记录={}",
            self.bank_name,
            slot_a_desc,
            slot_b_desc,
            self.assignment.position,
            self.assignment.active_curve.label_zh(),
            state.label_zh(),
            self.macros.len(),
            self.scenes.len(),
            self.audit_log.len()
        )
    }

    fn assigned_scenes(&self) -> Result<(&SceneSnapshot, &SceneSnapshot), MorphBankError> {
        let id_a = self
            .assignment
            .slot_a
            .ok_or(MorphBankError::SlotNotAssigned {
                slot: CrossfaderSlot::SceneA,
            })?;
        let id_b = self
            .assignment
            .slot_b
            .ok_or(MorphBankError::SlotNotAssigned {
                slot: CrossfaderSlot::SceneB,
            })?;
        let scene_a = self
            .scenes
            .get(&id_a)
            .ok_or(MorphBankError::SceneNotFound(id_a))?;
        let scene_b = self
            .scenes
            .get(&id_b)
            .ok_or(MorphBankError::SceneNotFound(id_b))?;
        Ok((scene_a, scene_b))
    }

    fn evaluate_internal(
        &mut self,
        slew_delta_ms: Option<f64>,
    ) -> Result<MorphBankSnapshot, MorphBankError> {
        let (id_a, id_b) = match (self.assignment.slot_a, self.assignment.slot_b) {
            (Some(a), Some(b)) => (a, b),
            (None, _) => {
                return Err(MorphBankError::SlotNotAssigned {
                    slot: CrossfaderSlot::SceneA,
                });
            }
            (_, None) => {
                return Err(MorphBankError::SlotNotAssigned {
                    slot: CrossfaderSlot::SceneB,
                });
            }
        };
        let scene_a = self
            .scenes
            .get(&id_a)
            .ok_or(MorphBankError::SceneNotFound(id_a))?
            .clone();
        let scene_b = self
            .scenes
            .get(&id_b)
            .ok_or(MorphBankError::SceneNotFound(id_b))?
            .clone();

        let pos = self.assignment.position.clamp(0.0, 1.0);
        let bank_curve = scene_b
            .preferred_curve
            .unwrap_or(self.assignment.active_curve);
        let curved_blend = bank_curve.evaluate(pos);
        let mut values = BTreeMap::new();
        let mut limited_count = 0usize;

        for (macro_id, spec) in &self.macros {
            let val_a = scene_a
                .values
                .get(macro_id)
                .copied()
                .unwrap_or(spec.default_value);
            let val_b = scene_b
                .values
                .get(macro_id)
                .copied()
                .unwrap_or(spec.default_value);
            let applied_curve = spec.curve_override.unwrap_or(bank_curve);
            let target_raw = match spec.policy {
                MacroAssignmentPolicy::LockedIgnore => self
                    .last_outputs
                    .get(macro_id)
                    .copied()
                    .unwrap_or(spec.default_value),
                MacroAssignmentPolicy::InstantSnap => {
                    if pos >= 0.5 {
                        val_b
                    } else {
                        val_a
                    }
                }
                MacroAssignmentPolicy::Morphable => {
                    let norm_a = spec.normalize(val_a);
                    let norm_b = spec.normalize(val_b);
                    let blend = applied_curve.evaluate(pos);
                    let interpolated_norm = norm_a + (norm_b - norm_a) * blend;
                    spec.denormalize(interpolated_norm)
                }
            };

            let (final_raw, slew_limited) =
                if let (Some(dt_ms), Some(max_slew)) = (slew_delta_ms, spec.max_slew_per_sec) {
                    let prev = self
                        .last_outputs
                        .get(macro_id)
                        .copied()
                        .unwrap_or(target_raw);
                    let max_step = max_slew * (dt_ms / 1000.0);
                    let delta = target_raw - prev;
                    if delta.abs() > max_step + EPSILON {
                        limited_count += 1;
                        (spec.clamp_value(prev + delta.signum() * max_step), true)
                    } else {
                        (spec.clamp_value(target_raw), false)
                    }
                } else {
                    (spec.clamp_value(target_raw), false)
                };

            self.last_outputs.insert(*macro_id, final_raw);
            values.insert(
                *macro_id,
                EvaluatedMacroValue {
                    macro_id: *macro_id,
                    raw_value: final_raw,
                    normalized_value: spec.normalize(final_raw),
                    value_a: val_a,
                    value_b: val_b,
                    applied_curve,
                    slew_limited,
                    policy: spec.policy,
                },
            );
        }

        let playback_state = self
            .active_transition
            .as_ref()
            .map(|p| p.state)
            .unwrap_or(MorphPlaybackState::Idle);
        let diagnostic_zh = if limited_count > 0 {
            format!(
                "已完成快照求值，当前位置 {:.3}，其中 {limited_count} 个宏参数触发斜率限制",
                pos
            )
        } else {
            format!("已完成快照求值，当前位置 {:.3}，全部宏参数正常同步", pos)
        };

        Ok(MorphBankSnapshot {
            bank_id: self.bank_id,
            position: pos,
            curved_blend,
            slot_a: Some(id_a),
            slot_b: Some(id_b),
            playback_state,
            values,
            diagnostic_zh,
        })
    }

    fn record_audit(
        &mut self,
        from_position: f64,
        to_position: f64,
        duration_ms: f64,
        summary_zh: String,
    ) {
        if self.audit_log.len() >= MAX_AUDIT_ENTRIES {
            self.audit_log.remove(0);
        }
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        self.audit_log.push(MorphAuditEntry {
            seq,
            from_position,
            to_position,
            duration_ms,
            summary_zh,
        });
    }
}

#[cfg(test)]
mod tests;
