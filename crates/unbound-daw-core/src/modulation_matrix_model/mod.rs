use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

pub const MOD_MATRIX_EXTRA_FIELD_KEY: &str = "modulation_matrix_model_v1";
pub const MOD_MATRIX_SCHEMA_VERSION: u32 = 1;
pub const MAX_MOD_SLOTS: usize = 64;
pub const MAX_UNDO_HISTORY: usize = 64;
pub const MIN_MOD_DEPTH: f32 = -1.0;
pub const MAX_MOD_DEPTH: f32 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ModSourceKind {
    Lfo,
    Envelope,
    MacroKnob,
    Velocity,
    Aftertouch,
    ModWheel,
    SidechainFollower,
}

impl ModSourceKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Lfo => "lfo",
            Self::Envelope => "envelope",
            Self::MacroKnob => "macro_knob",
            Self::Velocity => "velocity",
            Self::Aftertouch => "aftertouch",
            Self::ModWheel => "mod_wheel",
            Self::SidechainFollower => "sidechain_follower",
        }
    }

    pub fn from_str_key(raw: &str) -> Result<Self, ModMatrixError> {
        match raw {
            "lfo" => Ok(Self::Lfo),
            "envelope" => Ok(Self::Envelope),
            "macro_knob" => Ok(Self::MacroKnob),
            "velocity" => Ok(Self::Velocity),
            "aftertouch" => Ok(Self::Aftertouch),
            "mod_wheel" => Ok(Self::ModWheel),
            "sidechain_follower" => Ok(Self::SidechainFollower),
            other => Err(ModMatrixError::UnknownSourceKind(other.to_string())),
        }
    }

    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::Lfo => "低频振荡器",
            Self::Envelope => "包络发生器",
            Self::MacroKnob => "宏旋钮",
            Self::Velocity => "音符力度",
            Self::Aftertouch => "触后压力",
            Self::ModWheel => "调制轮",
            Self::SidechainFollower => "侧链包络跟随器",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ModTargetKind {
    FilterCutoff,
    FilterResonance,
    OscPitch,
    OscDetune,
    OscMix,
    AmpGain,
    Pan,
    LfoRate,
    LfoDepth,
    EnvelopeDecay,
    EffectMix,
    CustomParam,
}

impl ModTargetKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::FilterCutoff => "filter_cutoff",
            Self::FilterResonance => "filter_resonance",
            Self::OscPitch => "osc_pitch",
            Self::OscDetune => "osc_detune",
            Self::OscMix => "osc_mix",
            Self::AmpGain => "amp_gain",
            Self::Pan => "pan",
            Self::LfoRate => "lfo_rate",
            Self::LfoDepth => "lfo_depth",
            Self::EnvelopeDecay => "envelope_decay",
            Self::EffectMix => "effect_mix",
            Self::CustomParam => "custom_param",
        }
    }

    pub fn from_str_key(raw: &str) -> Result<Self, ModMatrixError> {
        match raw {
            "filter_cutoff" => Ok(Self::FilterCutoff),
            "filter_resonance" => Ok(Self::FilterResonance),
            "osc_pitch" => Ok(Self::OscPitch),
            "osc_detune" => Ok(Self::OscDetune),
            "osc_mix" => Ok(Self::OscMix),
            "amp_gain" => Ok(Self::AmpGain),
            "pan" => Ok(Self::Pan),
            "lfo_rate" => Ok(Self::LfoRate),
            "lfo_depth" => Ok(Self::LfoDepth),
            "envelope_decay" => Ok(Self::EnvelopeDecay),
            "effect_mix" => Ok(Self::EffectMix),
            "custom_param" => Ok(Self::CustomParam),
            other => Err(ModMatrixError::UnknownTargetKind(other.to_string())),
        }
    }

    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::FilterCutoff => "滤波器截止频率",
            Self::FilterResonance => "滤波器共振",
            Self::OscPitch => "振荡器音高",
            Self::OscDetune => "振荡器微调",
            Self::OscMix => "振荡器混合比",
            Self::AmpGain => "放大器增益",
            Self::Pan => "声像定位",
            Self::LfoRate => "低频振荡器速率",
            Self::LfoDepth => "低频振荡器深度",
            Self::EnvelopeDecay => "包络衰减时间",
            Self::EffectMix => "效果器干湿比",
            Self::CustomParam => "自定义参数",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ModPolarity {
    Unipolar,
    Bipolar,
}

impl ModPolarity {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Unipolar => "unipolar",
            Self::Bipolar => "bipolar",
        }
    }

    pub fn from_str_key(raw: &str) -> Result<Self, ModMatrixError> {
        match raw {
            "unipolar" => Ok(Self::Unipolar),
            "bipolar" => Ok(Self::Bipolar),
            other => Err(ModMatrixError::UnknownPolarity(other.to_string())),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ModCurveShape {
    Linear,
    Exponential,
    Logarithmic,
    SCurve,
    Stepped,
}

impl ModCurveShape {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Linear => "linear",
            Self::Exponential => "exponential",
            Self::Logarithmic => "logarithmic",
            Self::SCurve => "s_curve",
            Self::Stepped => "stepped",
        }
    }

    pub fn from_str_key(raw: &str) -> Result<Self, ModMatrixError> {
        match raw {
            "linear" => Ok(Self::Linear),
            "exponential" => Ok(Self::Exponential),
            "logarithmic" => Ok(Self::Logarithmic),
            "s_curve" => Ok(Self::SCurve),
            "stepped" => Ok(Self::Stepped),
            other => Err(ModMatrixError::UnknownCurveShape(other.to_string())),
        }
    }

    pub fn shape_unit(self, unit: f32) -> f32 {
        let clamped = unit.clamp(0.0, 1.0);
        match self {
            Self::Linear => clamped,
            Self::Exponential => clamped * clamped,
            Self::Logarithmic => clamped.sqrt(),
            Self::SCurve => clamped * clamped * (3.0 - 2.0 * clamped),
            Self::Stepped => (clamped * 8.0).floor() / 8.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModRouteSlot {
    pub slot_id: u32,
    pub source_kind: ModSourceKind,
    pub source_index: u16,
    pub target_kind: ModTargetKind,
    pub target_index: u16,
    pub target_param_id: String,
    pub depth: f32,
    pub polarity: ModPolarity,
    pub curve: ModCurveShape,
    pub bypassed: bool,
    pub inverted: bool,
}

impl ModRouteSlot {
    pub fn clamp_depth(depth: f32) -> Result<f32, ModMatrixError> {
        if !depth.is_finite() {
            return Err(ModMatrixError::NonFiniteDepth);
        }
        let clamped = depth.clamp(MIN_MOD_DEPTH, MAX_MOD_DEPTH);
        if clamped == 0.0 { Ok(0.0) } else { Ok(clamped) }
    }

    pub fn validate(&self) -> Result<(), ModMatrixError> {
        if self.target_param_id.trim().is_empty() {
            return Err(ModMatrixError::EmptyTargetParamId {
                slot_id: self.slot_id,
            });
        }
        if !self.depth.is_finite() {
            return Err(ModMatrixError::NonFiniteDepth);
        }
        if !(MIN_MOD_DEPTH..=MAX_MOD_DEPTH).contains(&self.depth) {
            return Err(ModMatrixError::DepthOutOfRange {
                slot_id: self.slot_id,
                depth: self.depth,
            });
        }
        Ok(())
    }

    pub fn effective_depth(&self) -> f32 {
        if self.bypassed {
            return 0.0;
        }
        let signed = if self.inverted {
            -self.depth
        } else {
            self.depth
        };
        if signed == 0.0 { 0.0 } else { signed }
    }

    pub fn evaluate_modulation(&self, source_value: f32) -> Result<f32, ModMatrixError> {
        if !source_value.is_finite() {
            return Err(ModMatrixError::NonFiniteSourceValue);
        }
        if self.bypassed {
            return Ok(0.0);
        }
        let shaped = match self.polarity {
            ModPolarity::Unipolar => self.curve.shape_unit(source_value.clamp(0.0, 1.0)),
            ModPolarity::Bipolar => {
                let clamped = source_value.clamp(-1.0, 1.0);
                let sign = if clamped < 0.0 { -1.0 } else { 1.0 };
                sign * self.curve.shape_unit(clamped.abs())
            }
        };
        let output = (shaped * self.effective_depth()).clamp(MIN_MOD_DEPTH, MAX_MOD_DEPTH);
        if output == 0.0 { Ok(0.0) } else { Ok(output) }
    }

    fn source_node_key(&self) -> String {
        format!("{}:{}", self.source_kind.as_str(), self.source_index)
    }

    fn target_node_key(&self) -> String {
        match self.target_kind {
            ModTargetKind::LfoRate | ModTargetKind::LfoDepth => {
                format!("lfo:{}", self.target_index)
            }
            ModTargetKind::EnvelopeDecay => format!("envelope:{}", self.target_index),
            ModTargetKind::CustomParam => self.target_param_id.trim().to_ascii_lowercase(),
            other => format!("{}:{}", other.as_str(), self.target_index),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ModMatrixError {
    UnsupportedSchemaVersion { expected: u32, found: u32 },
    SlotLimitExceeded { max: usize, actual: usize },
    DuplicateSlotId { slot_id: u32 },
    SlotNotFound { slot_id: u32 },
    EmptyTargetParamId { slot_id: u32 },
    NonFiniteDepth,
    NonFiniteSourceValue,
    DepthOutOfRange { slot_id: u32, depth: f32 },
    CycleDetected { node: String },
    UnknownSourceKind(String),
    UnknownTargetKind(String),
    UnknownPolarity(String),
    UnknownCurveShape(String),
    InvalidHistoryCapacity { actual: usize, max: usize },
    UndoHistoryEmpty,
    RedoHistoryEmpty,
    CodecError(String),
}

impl fmt::Display for ModMatrixError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedSchemaVersion { expected, found } => {
                write!(
                    f,
                    "调制矩阵数据结构版本不受支持：期望版本 {expected}，实际版本 {found}"
                )
            }
            Self::SlotLimitExceeded { max, actual } => {
                write!(
                    f,
                    "调制路由槽位数量超出上限：最多允许 {max} 条，实际 {actual} 条"
                )
            }
            Self::DuplicateSlotId { slot_id } => {
                write!(f, "检测到重复的调制路由槽位编号：{slot_id}")
            }
            Self::SlotNotFound { slot_id } => {
                write!(f, "未找到指定的调制路由槽位：{slot_id}")
            }
            Self::EmptyTargetParamId { slot_id } => {
                write!(f, "调制路由槽位 {slot_id} 的目标参数标识不能为空")
            }
            Self::NonFiniteDepth => {
                write!(f, "调制深度包含非有限数值（NaN 或无穷大）")
            }
            Self::NonFiniteSourceValue => {
                write!(f, "调制源输入包含非有限数值（NaN 或无穷大）")
            }
            Self::DepthOutOfRange { slot_id, depth } => {
                write!(
                    f,
                    "调制路由槽位 {slot_id} 的深度 {depth} 超出允许范围 [-1.0, 1.0]"
                )
            }
            Self::CycleDetected { node } => {
                write!(f, "检测到非法调制反馈闭环，涉及节点：{node}")
            }
            Self::UnknownSourceKind(raw) => {
                write!(f, "未知的调制源类型：{raw}")
            }
            Self::UnknownTargetKind(raw) => {
                write!(f, "未知的调制目标类型：{raw}")
            }
            Self::UnknownPolarity(raw) => {
                write!(f, "未知的调制极性类型：{raw}")
            }
            Self::UnknownCurveShape(raw) => {
                write!(f, "未知的调制曲线形态：{raw}")
            }
            Self::InvalidHistoryCapacity { actual, max } => {
                write!(f, "撤销历史容量非法：{actual}，必须在 1 至 {max} 之间")
            }
            Self::UndoHistoryEmpty => write!(f, "撤销历史为空，无法继续撤销"),
            Self::RedoHistoryEmpty => write!(f, "重做历史为空，无法继续重做"),
            Self::CodecError(detail) => write!(f, "调制矩阵数据编解码失败：{detail}"),
        }
    }
}

impl Error for ModMatrixError {}

#[derive(Debug, Clone, PartialEq)]
pub struct ModulationMatrixModel {
    pub schema_version: u32,
    pub slots: [Option<ModRouteSlot>; MAX_MOD_SLOTS],
}

impl Default for ModulationMatrixModel {
    fn default() -> Self {
        Self::new()
    }
}

impl ModulationMatrixModel {
    pub fn new() -> Self {
        Self {
            schema_version: MOD_MATRIX_SCHEMA_VERSION,
            slots: std::array::from_fn(|_| None),
        }
    }

    pub fn active_slot_count(&self) -> usize {
        self.slots.iter().filter(|slot| slot.is_some()).count()
    }

    pub fn iter_slots(&self) -> impl Iterator<Item = (usize, &ModRouteSlot)> {
        self.slots
            .iter()
            .enumerate()
            .filter_map(|(idx, slot)| slot.as_ref().map(|item| (idx, item)))
    }

    pub fn ordered_slots(&self) -> Vec<&ModRouteSlot> {
        let mut items: Vec<&ModRouteSlot> = self.slots.iter().flatten().collect();
        items.sort_by_key(|slot| slot.slot_id);
        items
    }

    pub fn find_slot(&self, slot_id: u32) -> Option<(usize, &ModRouteSlot)> {
        self.iter_slots().find(|(_, slot)| slot.slot_id == slot_id)
    }

    pub fn validate(&self) -> Result<(), ModMatrixError> {
        if self.schema_version != MOD_MATRIX_SCHEMA_VERSION {
            return Err(ModMatrixError::UnsupportedSchemaVersion {
                expected: MOD_MATRIX_SCHEMA_VERSION,
                found: self.schema_version,
            });
        }
        let mut seen_ids = BTreeSet::new();
        for (_, slot) in self.iter_slots() {
            slot.validate()?;
            if !seen_ids.insert(slot.slot_id) {
                return Err(ModMatrixError::DuplicateSlotId {
                    slot_id: slot.slot_id,
                });
            }
        }
        self.detect_cycle()?;
        Ok(())
    }

    pub fn detect_cycle(&self) -> Result<(), ModMatrixError> {
        let mut adjacency: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut nodes: BTreeSet<String> = BTreeSet::new();

        for (_, slot) in self.iter_slots() {
            let src = slot.source_node_key();
            let dst = slot.target_node_key();
            if src == dst {
                return Err(ModMatrixError::CycleDetected { node: src });
            }
            nodes.insert(src.clone());
            nodes.insert(dst.clone());
            adjacency.entry(src).or_default().insert(dst);
        }

        let mut states: BTreeMap<String, u8> = BTreeMap::new();
        for node in &nodes {
            if states.get(node).copied().unwrap_or(0) == 0 {
                dfs_detect_cycle(node, &adjacency, &mut states)?;
            }
        }
        Ok(())
    }

    pub fn upsert_slot(&mut self, slot: ModRouteSlot) -> Result<usize, ModMatrixError> {
        slot.validate()?;
        let mut candidate = self.clone();
        let target_index = if let Some((idx, _)) = candidate.find_slot(slot.slot_id) {
            candidate.slots[idx] = Some(slot);
            idx
        } else if let Some(empty_idx) = candidate.slots.iter().position(|item| item.is_none()) {
            candidate.slots[empty_idx] = Some(slot);
            empty_idx
        } else {
            return Err(ModMatrixError::SlotLimitExceeded {
                max: MAX_MOD_SLOTS,
                actual: MAX_MOD_SLOTS + 1,
            });
        };
        candidate.validate()?;
        *self = candidate;
        Ok(target_index)
    }

    pub fn upsert_slot_clamped(&mut self, mut slot: ModRouteSlot) -> Result<usize, ModMatrixError> {
        slot.depth = ModRouteSlot::clamp_depth(slot.depth)?;
        self.upsert_slot(slot)
    }

    pub fn remove_slot(&mut self, slot_id: u32) -> Result<ModRouteSlot, ModMatrixError> {
        let Some((idx, _)) = self.find_slot(slot_id) else {
            return Err(ModMatrixError::SlotNotFound { slot_id });
        };
        let Some(removed) = self.slots[idx].take() else {
            return Err(ModMatrixError::SlotNotFound { slot_id });
        };
        Ok(removed)
    }

    pub fn set_bypass(&mut self, slot_id: u32, bypassed: bool) -> Result<(), ModMatrixError> {
        let Some((idx, _)) = self.find_slot(slot_id) else {
            return Err(ModMatrixError::SlotNotFound { slot_id });
        };
        if let Some(slot) = self.slots[idx].as_mut() {
            slot.bypassed = bypassed;
            Ok(())
        } else {
            Err(ModMatrixError::SlotNotFound { slot_id })
        }
    }

    pub fn set_inverted(&mut self, slot_id: u32, inverted: bool) -> Result<(), ModMatrixError> {
        let Some((idx, _)) = self.find_slot(slot_id) else {
            return Err(ModMatrixError::SlotNotFound { slot_id });
        };
        if let Some(slot) = self.slots[idx].as_mut() {
            slot.inverted = inverted;
            Ok(())
        } else {
            Err(ModMatrixError::SlotNotFound { slot_id })
        }
    }

    pub fn set_depth_clamped(&mut self, slot_id: u32, depth: f32) -> Result<f32, ModMatrixError> {
        let clamped = ModRouteSlot::clamp_depth(depth)?;
        let Some((idx, _)) = self.find_slot(slot_id) else {
            return Err(ModMatrixError::SlotNotFound { slot_id });
        };
        if let Some(slot) = self.slots[idx].as_mut() {
            slot.depth = clamped;
            Ok(clamped)
        } else {
            Err(ModMatrixError::SlotNotFound { slot_id })
        }
    }

    pub fn set_depth_strict(&mut self, slot_id: u32, depth: f32) -> Result<(), ModMatrixError> {
        if !depth.is_finite() {
            return Err(ModMatrixError::NonFiniteDepth);
        }
        if !(MIN_MOD_DEPTH..=MAX_MOD_DEPTH).contains(&depth) {
            return Err(ModMatrixError::DepthOutOfRange { slot_id, depth });
        }
        let Some((idx, _)) = self.find_slot(slot_id) else {
            return Err(ModMatrixError::SlotNotFound { slot_id });
        };
        if let Some(slot) = self.slots[idx].as_mut() {
            slot.depth = if depth == 0.0 { 0.0 } else { depth };
            Ok(())
        } else {
            Err(ModMatrixError::SlotNotFound { slot_id })
        }
    }

    pub fn to_json(&self) -> Result<String, ModMatrixError> {
        self.validate()?;
        let mut out = String::with_capacity(256);
        out.push_str("{\"schema_version\":");
        out.push_str(&self.schema_version.to_string());
        out.push_str(",\"slots\":[");
        for (idx, slot) in self.ordered_slots().into_iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            out.push_str("{\"bypassed\":");
            out.push_str(if slot.bypassed { "true" } else { "false" });
            out.push_str(",\"curve\":");
            push_escaped_json_str(&mut out, slot.curve.as_str());
            out.push_str(",\"depth\":");
            push_formatted_f32(&mut out, slot.depth)?;
            out.push_str(",\"inverted\":");
            out.push_str(if slot.inverted { "true" } else { "false" });
            out.push_str(",\"polarity\":");
            push_escaped_json_str(&mut out, slot.polarity.as_str());
            out.push_str(",\"slot_id\":");
            out.push_str(&slot.slot_id.to_string());
            out.push_str(",\"source_index\":");
            out.push_str(&slot.source_index.to_string());
            out.push_str(",\"source_kind\":");
            push_escaped_json_str(&mut out, slot.source_kind.as_str());
            out.push_str(",\"target_index\":");
            out.push_str(&slot.target_index.to_string());
            out.push_str(",\"target_kind\":");
            push_escaped_json_str(&mut out, slot.target_kind.as_str());
            out.push_str(",\"target_param_id\":");
            push_escaped_json_str(&mut out, &slot.target_param_id);
            out.push('}');
        }
        out.push_str("]}");
        Ok(out)
    }

    pub fn from_json(raw: &str) -> Result<Self, ModMatrixError> {
        let mut parser = JsonParser::new(raw);
        let root = parser.parse_value()?;
        parser.skip_whitespace();
        if !parser.is_eof() {
            return Err(codec_err("JSON 末尾存在多余字符"));
        }
        let obj = match root {
            JsonValue::Object(map) => map,
            _ => return Err(codec_err("根节点必须为 JSON 对象")),
        };

        for key in obj.keys() {
            if key != "schema_version" && key != "slots" {
                return Err(codec_err(format!("存在未知的顶层字段：{key}")));
            }
        }

        let schema_version = extract_u32(&obj, "schema_version")?;
        if schema_version != MOD_MATRIX_SCHEMA_VERSION {
            return Err(ModMatrixError::UnsupportedSchemaVersion {
                expected: MOD_MATRIX_SCHEMA_VERSION,
                found: schema_version,
            });
        }

        let slots_val = obj
            .get("slots")
            .ok_or_else(|| codec_err("缺少必需字段 slots"))?;
        let slot_items = match slots_val {
            JsonValue::Array(items) => items,
            _ => return Err(codec_err("字段 slots 必须为数组")),
        };
        if slot_items.len() > MAX_MOD_SLOTS {
            return Err(ModMatrixError::SlotLimitExceeded {
                max: MAX_MOD_SLOTS,
                actual: slot_items.len(),
            });
        }

        let mut model = Self::new();
        for (idx, item) in slot_items.iter().enumerate() {
            let slot_obj = match item {
                JsonValue::Object(map) => map,
                _ => return Err(codec_err(format!("第 {idx} 个槽位元素必须为 JSON 对象"))),
            };
            let slot = decode_slot_object(slot_obj)?;
            model.slots[idx] = Some(slot);
        }

        model.validate()?;
        Ok(model)
    }

    pub fn write_extra_field(
        &self,
        extra_fields: &mut BTreeMap<String, String>,
    ) -> Result<(), ModMatrixError> {
        let encoded = self.to_json()?;
        extra_fields.insert(MOD_MATRIX_EXTRA_FIELD_KEY.to_string(), encoded);
        Ok(())
    }

    pub fn read_extra_field(
        extra_fields: &BTreeMap<String, String>,
    ) -> Result<Option<Self>, ModMatrixError> {
        let Some(raw) = extra_fields.get(MOD_MATRIX_EXTRA_FIELD_KEY) else {
            return Ok(None);
        };
        let model = Self::from_json(raw)?;
        Ok(Some(model))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModulationMatrixHistory {
    current: ModulationMatrixModel,
    undo_stack: Vec<ModulationMatrixModel>,
    redo_stack: Vec<ModulationMatrixModel>,
    max_history: usize,
}

impl ModulationMatrixHistory {
    pub fn new(initial: ModulationMatrixModel, max_history: usize) -> Result<Self, ModMatrixError> {
        if max_history == 0 || max_history > MAX_UNDO_HISTORY {
            return Err(ModMatrixError::InvalidHistoryCapacity {
                actual: max_history,
                max: MAX_UNDO_HISTORY,
            });
        }
        initial.validate()?;
        Ok(Self {
            current: initial,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_history,
        })
    }

    pub fn with_default_capacity(initial: ModulationMatrixModel) -> Result<Self, ModMatrixError> {
        Self::new(initial, MAX_UNDO_HISTORY)
    }

    pub fn current(&self) -> &ModulationMatrixModel {
        &self.current
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn apply_atomic<F, T>(&mut self, operation: F) -> Result<T, ModMatrixError>
    where
        F: FnOnce(&mut ModulationMatrixModel) -> Result<T, ModMatrixError>,
    {
        let mut candidate = self.current.clone();
        let outcome = operation(&mut candidate)?;
        candidate.validate()?;
        let previous = std::mem::replace(&mut self.current, candidate);
        self.undo_stack.push(previous);
        if self.undo_stack.len() > self.max_history {
            let excess = self.undo_stack.len() - self.max_history;
            self.undo_stack.drain(0..excess);
        }
        self.redo_stack.clear();
        Ok(outcome)
    }

    pub fn upsert_slot(&mut self, slot: ModRouteSlot) -> Result<usize, ModMatrixError> {
        self.apply_atomic(|model| model.upsert_slot(slot))
    }

    pub fn upsert_slot_clamped(&mut self, slot: ModRouteSlot) -> Result<usize, ModMatrixError> {
        self.apply_atomic(|model| model.upsert_slot_clamped(slot))
    }

    pub fn remove_slot(&mut self, slot_id: u32) -> Result<ModRouteSlot, ModMatrixError> {
        self.apply_atomic(|model| model.remove_slot(slot_id))
    }

    pub fn set_bypass(&mut self, slot_id: u32, bypassed: bool) -> Result<(), ModMatrixError> {
        self.apply_atomic(|model| model.set_bypass(slot_id, bypassed))
    }

    pub fn set_depth_clamped(&mut self, slot_id: u32, depth: f32) -> Result<f32, ModMatrixError> {
        self.apply_atomic(|model| model.set_depth_clamped(slot_id, depth))
    }

    pub fn undo(&mut self) -> Result<&ModulationMatrixModel, ModMatrixError> {
        let Some(previous) = self.undo_stack.pop() else {
            return Err(ModMatrixError::UndoHistoryEmpty);
        };
        let current = std::mem::replace(&mut self.current, previous);
        self.redo_stack.push(current);
        Ok(&self.current)
    }

    pub fn redo(&mut self) -> Result<&ModulationMatrixModel, ModMatrixError> {
        let Some(next) = self.redo_stack.pop() else {
            return Err(ModMatrixError::RedoHistoryEmpty);
        };
        let current = std::mem::replace(&mut self.current, next);
        self.undo_stack.push(current);
        Ok(&self.current)
    }

    pub fn clear_history(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
    }
}

fn dfs_detect_cycle(
    node: &str,
    adjacency: &BTreeMap<String, BTreeSet<String>>,
    states: &mut BTreeMap<String, u8>,
) -> Result<(), ModMatrixError> {
    states.insert(node.to_string(), 1);
    if let Some(neighbors) = adjacency.get(node) {
        for next in neighbors {
            match states.get(next).copied().unwrap_or(0) {
                1 => {
                    return Err(ModMatrixError::CycleDetected { node: next.clone() });
                }
                0 => {
                    dfs_detect_cycle(next, adjacency, states)?;
                }
                _ => {}
            }
        }
    }
    states.insert(node.to_string(), 2);
    Ok(())
}

fn codec_err(message: impl Into<String>) -> ModMatrixError {
    ModMatrixError::CodecError(message.into())
}

fn push_escaped_json_str(out: &mut String, value: &str) {
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let code = c as u32;
                out.push_str(&format!("\\u{code:04x}"));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn push_formatted_f32(out: &mut String, value: f32) -> Result<(), ModMatrixError> {
    if !value.is_finite() {
        return Err(ModMatrixError::NonFiniteDepth);
    }
    let normalized = if value == 0.0 { 0.0 } else { value };
    let rendered = format!("{normalized}");
    out.push_str(&rendered);
    if !rendered.contains(['.', 'e', 'E']) {
        out.push_str(".0");
    }
    Ok(())
}

fn decode_slot_object(obj: &BTreeMap<String, JsonValue>) -> Result<ModRouteSlot, ModMatrixError> {
    for key in obj.keys() {
        if !matches!(
            key.as_str(),
            "bypassed"
                | "curve"
                | "depth"
                | "inverted"
                | "polarity"
                | "slot_id"
                | "source_index"
                | "source_kind"
                | "target_index"
                | "target_kind"
                | "target_param_id"
        ) {
            return Err(codec_err(format!("槽位对象存在未知字段：{key}")));
        }
    }

    let slot_id = extract_u32(obj, "slot_id")?;
    let source_kind = ModSourceKind::from_str_key(extract_str(obj, "source_kind")?)?;
    let source_index = extract_u16(obj, "source_index")?;
    let target_kind = ModTargetKind::from_str_key(extract_str(obj, "target_kind")?)?;
    let target_index = extract_u16(obj, "target_index")?;
    let target_param_id = extract_str(obj, "target_param_id")?.to_string();
    let depth = extract_f32(obj, "depth")?;
    let polarity = ModPolarity::from_str_key(extract_str(obj, "polarity")?)?;
    let curve = ModCurveShape::from_str_key(extract_str(obj, "curve")?)?;
    let bypassed = extract_bool(obj, "bypassed")?;
    let inverted = extract_bool(obj, "inverted")?;

    let slot = ModRouteSlot {
        slot_id,
        source_kind,
        source_index,
        target_kind,
        target_index,
        target_param_id,
        depth,
        polarity,
        curve,
        bypassed,
        inverted,
    };
    slot.validate()?;
    Ok(slot)
}

fn extract_str<'a>(
    obj: &'a BTreeMap<String, JsonValue>,
    key: &str,
) -> Result<&'a str, ModMatrixError> {
    let value = obj
        .get(key)
        .ok_or_else(|| codec_err(format!("缺少必需字符串字段：{key}")))?;
    match value {
        JsonValue::Str(s) => Ok(s.as_str()),
        _ => Err(codec_err(format!("字段 {key} 必须为字符串"))),
    }
}

fn extract_bool(obj: &BTreeMap<String, JsonValue>, key: &str) -> Result<bool, ModMatrixError> {
    let value = obj
        .get(key)
        .ok_or_else(|| codec_err(format!("缺少必需布尔字段：{key}")))?;
    match value {
        JsonValue::Bool(b) => Ok(*b),
        _ => Err(codec_err(format!("字段 {key} 必须为布尔值"))),
    }
}

fn extract_u32(obj: &BTreeMap<String, JsonValue>, key: &str) -> Result<u32, ModMatrixError> {
    let value = obj
        .get(key)
        .ok_or_else(|| codec_err(format!("缺少必需整数字段：{key}")))?;
    match value {
        JsonValue::Number(raw) => raw
            .parse::<u32>()
            .map_err(|_| codec_err(format!("字段 {key} 不是合法的无符号整数：{raw}"))),
        _ => Err(codec_err(format!("字段 {key} 必须为数字"))),
    }
}

fn extract_u16(obj: &BTreeMap<String, JsonValue>, key: &str) -> Result<u16, ModMatrixError> {
    let value = obj
        .get(key)
        .ok_or_else(|| codec_err(format!("缺少必需整数字段：{key}")))?;
    match value {
        JsonValue::Number(raw) => raw
            .parse::<u16>()
            .map_err(|_| codec_err(format!("字段 {key} 不是合法的 16 位无符号整数：{raw}"))),
        _ => Err(codec_err(format!("字段 {key} 必须为数字"))),
    }
}

fn extract_f32(obj: &BTreeMap<String, JsonValue>, key: &str) -> Result<f32, ModMatrixError> {
    let value = obj
        .get(key)
        .ok_or_else(|| codec_err(format!("缺少必需浮点字段：{key}")))?;
    match value {
        JsonValue::Number(raw) => {
            let parsed = raw
                .parse::<f32>()
                .map_err(|_| codec_err(format!("字段 {key} 不是合法的浮点数：{raw}")))?;
            if !parsed.is_finite() {
                return Err(ModMatrixError::NonFiniteDepth);
            }
            Ok(parsed)
        }
        _ => Err(codec_err(format!("字段 {key} 必须为数字"))),
    }
}

enum JsonValue {
    Null,
    Bool(bool),
    Number(String),
    Str(String),
    Array(Vec<JsonValue>),
    Object(BTreeMap<String, JsonValue>),
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            bytes: input.as_bytes(),
            pos: 0,
        }
    }

    fn is_eof(&self) -> bool {
        self.pos >= self.bytes.len()
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn next_byte(&mut self) -> Option<u8> {
        let byte = self.bytes.get(self.pos).copied()?;
        self.pos += 1;
        Some(byte)
    }

    fn skip_whitespace(&mut self) {
        while let Some(b) = self.peek() {
            if matches!(b, b' ' | b'\n' | b'\r' | b'\t') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn parse_value(&mut self) -> Result<JsonValue, ModMatrixError> {
        self.skip_whitespace();
        let Some(ch) = self.peek() else {
            return Err(codec_err("JSON 输入意外结束"));
        };
        match ch {
            b'{' => self.parse_object(),
            b'[' => self.parse_array(),
            b'"' => self.parse_string().map(JsonValue::Str),
            b't' => self.parse_literal(b"true", JsonValue::Bool(true)),
            b'f' => self.parse_literal(b"false", JsonValue::Bool(false)),
            b'n' => self.parse_literal(b"null", JsonValue::Null),
            b'-' | b'0'..=b'9' => self.parse_number(),
            _ => Err(codec_err(format!("JSON 在位置 {} 遇到非法字符", self.pos))),
        }
    }

    fn parse_literal(
        &mut self,
        expected: &[u8],
        value: JsonValue,
    ) -> Result<JsonValue, ModMatrixError> {
        if self.bytes.len().saturating_sub(self.pos) < expected.len() {
            return Err(codec_err("JSON 字面量不完整"));
        }
        if &self.bytes[self.pos..self.pos + expected.len()] == expected {
            self.pos += expected.len();
            Ok(value)
        } else {
            Err(codec_err(format!(
                "JSON 在位置 {} 字面量解析失败",
                self.pos
            )))
        }
    }

    fn parse_object(&mut self) -> Result<JsonValue, ModMatrixError> {
        self.pos += 1;
        self.skip_whitespace();
        let mut map = BTreeMap::new();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsonValue::Object(map));
        }
        loop {
            self.skip_whitespace();
            if self.peek() != Some(b'"') {
                return Err(codec_err(format!(
                    "JSON 对象键在位置 {} 必须为字符串",
                    self.pos
                )));
            }
            let key = self.parse_string()?;
            self.skip_whitespace();
            if self.next_byte() != Some(b':') {
                return Err(codec_err(format!("JSON 对象在位置 {} 缺少冒号", self.pos)));
            }
            let value = self.parse_value()?;
            if map.insert(key.clone(), value).is_some() {
                return Err(codec_err(format!("JSON 对象存在重复键：{key}")));
            }
            self.skip_whitespace();
            match self.next_byte() {
                Some(b',') => continue,
                Some(b'}') => return Ok(JsonValue::Object(map)),
                _ => {
                    return Err(codec_err(format!(
                        "JSON 对象在位置 {} 缺少逗号或右花括号",
                        self.pos
                    )));
                }
            }
        }
    }

    fn parse_array(&mut self) -> Result<JsonValue, ModMatrixError> {
        self.pos += 1;
        self.skip_whitespace();
        let mut items = Vec::new();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(JsonValue::Array(items));
        }
        loop {
            let value = self.parse_value()?;
            items.push(value);
            self.skip_whitespace();
            match self.next_byte() {
                Some(b',') => continue,
                Some(b']') => return Ok(JsonValue::Array(items)),
                _ => {
                    return Err(codec_err(format!(
                        "JSON 数组在位置 {} 缺少逗号或右方括号",
                        self.pos
                    )));
                }
            }
        }
    }

    fn parse_string(&mut self) -> Result<String, ModMatrixError> {
        if self.next_byte() != Some(b'"') {
            return Err(codec_err("JSON 字符串必须以双引号开头"));
        }
        let mut out = String::new();
        while let Some(b) = self.next_byte() {
            match b {
                b'"' => return Ok(out),
                b'\\' => {
                    let Some(esc) = self.next_byte() else {
                        return Err(codec_err("JSON 字符串转义序列不完整"));
                    };
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{0008}'),
                        b'f' => out.push('\u{000C}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let code = self.parse_hex_u16()?;
                            let ch = char::from_u32(u32::from(code))
                                .ok_or_else(|| codec_err("JSON Unicode 转义字符非法"))?;
                            out.push(ch);
                        }
                        _ => return Err(codec_err("JSON 字符串包含不受支持的转义字符")),
                    }
                }
                c if c < 0x20 => {
                    return Err(codec_err("JSON 字符串包含未转义的控制字符"));
                }
                first => {
                    let start = self.pos - 1;
                    let width = utf8_char_width(first)
                        .ok_or_else(|| codec_err("JSON 字符串包含非法 UTF-8 字节"))?;
                    let end = start + width;
                    if end > self.bytes.len() {
                        return Err(codec_err("JSON 字符串 UTF-8 序列不完整"));
                    }
                    let slice = std::str::from_utf8(&self.bytes[start..end])
                        .map_err(|_| codec_err("JSON 字符串 UTF-8 编码非法"))?;
                    out.push_str(slice);
                    self.pos = end;
                }
            }
        }
        Err(codec_err("JSON 字符串缺少闭合双引号"))
    }

    fn parse_hex_u16(&mut self) -> Result<u16, ModMatrixError> {
        let mut value: u16 = 0;
        for _ in 0..4 {
            let Some(b) = self.next_byte() else {
                return Err(codec_err("JSON Unicode 转义长度不足"));
            };
            let digit = match b {
                b'0'..=b'9' => u16::from(b - b'0'),
                b'a'..=b'f' => u16::from(b - b'a' + 10),
                b'A'..=b'F' => u16::from(b - b'A' + 10),
                _ => return Err(codec_err("JSON Unicode 转义包含非十六进制字符")),
            };
            value = (value << 4) | digit;
        }
        Ok(value)
    }

    fn parse_number(&mut self) -> Result<JsonValue, ModMatrixError> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        match self.peek() {
            Some(b'0') => {
                self.pos += 1;
            }
            Some(b'1'..=b'9') => {
                self.pos += 1;
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.pos += 1;
                }
            }
            _ => return Err(codec_err(format!("JSON 数字在位置 {} 格式非法", self.pos))),
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(codec_err("JSON 小数点后缺少数字"));
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(codec_err("JSON 指数部分缺少数字"));
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        let raw = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| codec_err("JSON 数字编码非法"))?;
        Ok(JsonValue::Number(raw.to_string()))
    }
}

fn utf8_char_width(first: u8) -> Option<usize> {
    if first < 0x80 {
        Some(1)
    } else if (first & 0xE0) == 0xC0 {
        Some(2)
    } else if (first & 0xF0) == 0xE0 {
        Some(3)
    } else if (first & 0xF8) == 0xF0 {
        Some(4)
    } else {
        None
    }
}
