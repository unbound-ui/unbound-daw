use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const REMOTE_CONTROLS_COUNT: usize = 8;
const MAX_PAGES_PER_PLUGIN: usize = 64;
const MAX_SECTION_DEPTH: usize = 4;
const MAX_MACROS_PER_BANK: usize = 16;
const MAX_BINDINGS_PER_MACRO: usize = 8;
const MAX_NAME_LEN: usize = 256;
const INVALID_PARAM_ID: u32 = u32::MAX;

pub fn remote_controls_count() -> usize {
    REMOTE_CONTROLS_COUNT
}

pub fn max_pages_per_plugin() -> usize {
    MAX_PAGES_PER_PLUGIN
}

pub fn max_macros_per_bank() -> usize {
    MAX_MACROS_PER_BANK
}

pub fn max_bindings_per_macro() -> usize {
    MAX_BINDINGS_PER_MACRO
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ControlPolarity {
    Unipolar,
    Bipolar,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ControlCurve {
    Linear,
    Logarithmic,
    Exponential,
    Stepped { steps: u16 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HardwareEncoderMode {
    Absolute,
    RelativeSigned,
    RelativeTwoComplement,
    MomentaryButton,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MacroCurveMode {
    Direct,
    Inverted,
    CenteredSplit,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct SectionPath {
    segments: Vec<String>,
}

impl SectionPath {
    pub fn parse(raw: &str) -> Result<Self, LayoutSpecError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(LayoutSpecError::InvalidSectionPath(
                "分区路径不能为空".to_string(),
            ));
        }
        if trimmed.len() > MAX_NAME_LEN {
            return Err(LayoutSpecError::InvalidSectionPath(
                "分区路径长度超出上限".to_string(),
            ));
        }
        let mut segments = Vec::new();
        for part in trimmed.split('/') {
            let seg = part.trim();
            if seg.is_empty() {
                return Err(LayoutSpecError::InvalidSectionPath(
                    "分区路径不能包含空层级".to_string(),
                ));
            }
            segments.push(seg.to_string());
        }
        if segments.len() > MAX_SECTION_DEPTH {
            return Err(LayoutSpecError::InvalidSectionPath(
                "分区路径层级超过最大深度 4".to_string(),
            ));
        }
        Ok(Self { segments })
    }

    pub fn segments(&self) -> &[String] {
        &self.segments
    }

    pub fn as_canonical(&self) -> String {
        self.segments.join("/")
    }

    pub fn matches_prefix(&self, prefix: &str) -> bool {
        let canonical = self.as_canonical();
        let p = prefix.trim().trim_end_matches('/');
        if p.is_empty() {
            return true;
        }
        canonical == p || canonical.starts_with(&format!("{p}/"))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParameterSpec {
    pub param_id: u32,
    pub min_value: f64,
    pub max_value: f64,
    pub default_value: f64,
    pub automatable: bool,
    pub read_only: bool,
    pub stepped_count: Option<u16>,
}

impl ParameterSpec {
    pub fn validate(&self) -> Result<(), LayoutSpecError> {
        if self.param_id == INVALID_PARAM_ID {
            return Err(LayoutSpecError::InvalidParamId(self.param_id));
        }
        if !self.min_value.is_finite()
            || !self.max_value.is_finite()
            || !self.default_value.is_finite()
        {
            return Err(LayoutSpecError::InvalidNormalizedValue(
                "参数范围与默认值必须为有限浮点数".to_string(),
            ));
        }
        if self.min_value >= self.max_value {
            return Err(LayoutSpecError::InvalidParameterRange(self.param_id));
        }
        if self.default_value < self.min_value || self.default_value > self.max_value {
            return Err(LayoutSpecError::DefaultOutOfRange(self.param_id));
        }
        if let Some(steps) = self.stepped_count
            && steps < 2
        {
            return Err(LayoutSpecError::InvalidCurve(
                "步进参数阶数必须至少为 2".to_string(),
            ));
        }
        Ok(())
    }

    pub fn normalized_to_plain(&self, normalized: f64) -> f64 {
        let clamped = normalized.clamp(0.0, 1.0);
        let mapped = match self.stepped_count {
            Some(steps) if steps >= 2 => {
                let denom = f64::from(steps - 1);
                (clamped * denom).round() / denom
            }
            _ => clamped,
        };
        self.min_value + (self.max_value - self.min_value) * mapped
    }

    pub fn plain_to_normalized(&self, plain: f64) -> f64 {
        let span = self.max_value - self.min_value;
        if span <= 0.0 || !plain.is_finite() {
            return 0.0;
        }
        ((plain - self.min_value) / span).clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RemoteControlSlot {
    pub slot_index: u8,
    pub param_id: Option<u32>,
    pub label: String,
    pub short_label: String,
    pub polarity: ControlPolarity,
    pub curve: ControlCurve,
    pub encoder_mode: HardwareEncoderMode,
    pub default_normalized: f64,
    pub is_locked: bool,
}

impl RemoteControlSlot {
    pub fn validate(&self) -> Result<(), LayoutSpecError> {
        if usize::from(self.slot_index) >= REMOTE_CONTROLS_COUNT {
            return Err(LayoutSpecError::SlotOutOfBounds(self.slot_index));
        }
        if let Some(pid) = self.param_id
            && pid == INVALID_PARAM_ID
        {
            return Err(LayoutSpecError::InvalidParamId(pid));
        }
        validate_label(&self.label, "槽位标签")?;
        if self.short_label.len() > MAX_NAME_LEN {
            return Err(LayoutSpecError::InvalidName(
                "槽位短标签长度超出上限".to_string(),
            ));
        }
        if !self.default_normalized.is_finite()
            || self.default_normalized < 0.0
            || self.default_normalized > 1.0
        {
            return Err(LayoutSpecError::InvalidNormalizedValue(
                "槽位默认归一化值必须在 0.0 到 1.0 之间".to_string(),
            ));
        }
        if let ControlCurve::Stepped { steps } = self.curve
            && steps < 2
        {
            return Err(LayoutSpecError::InvalidCurve(
                "步进曲线阶数必须至少为 2".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RemoteControlPage {
    pub page_id: u32,
    pub name: String,
    pub section: Option<SectionPath>,
    pub is_for_preset: bool,
    pub slots: [Option<RemoteControlSlot>; REMOTE_CONTROLS_COUNT],
}

impl RemoteControlPage {
    pub fn new(page_id: u32, name: impl Into<String>, section: Option<SectionPath>) -> Self {
        Self {
            page_id,
            name: name.into(),
            section,
            is_for_preset: false,
            slots: [None, None, None, None, None, None, None, None],
        }
    }

    pub fn validate(&self) -> Result<(), LayoutSpecError> {
        if self.page_id == INVALID_PARAM_ID {
            return Err(LayoutSpecError::InvalidPageId(self.page_id));
        }
        validate_label(&self.name, "分页名称")?;
        for (idx, maybe_slot) in self.slots.iter().enumerate() {
            if let Some(slot) = maybe_slot {
                slot.validate()?;
                if usize::from(slot.slot_index) != idx {
                    return Err(LayoutSpecError::SlotIndexMismatch {
                        expected: idx as u8,
                        actual: slot.slot_index,
                    });
                }
            }
        }
        Ok(())
    }

    pub fn mapped_slot_count(&self) -> usize {
        self.slots
            .iter()
            .filter(|s| s.as_ref().and_then(|v| v.param_id).is_some())
            .count()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroBinding {
    pub param_id: u32,
    pub page_id: Option<u32>,
    pub slot_index: Option<u8>,
    pub min_normalized: f64,
    pub max_normalized: f64,
    pub curve_mode: MacroCurveMode,
    pub weight: f64,
    pub enabled: bool,
}

impl MacroBinding {
    pub fn validate(&self) -> Result<(), LayoutSpecError> {
        if self.param_id == INVALID_PARAM_ID {
            return Err(LayoutSpecError::InvalidParamId(self.param_id));
        }
        if let Some(idx) = self.slot_index
            && usize::from(idx) >= REMOTE_CONTROLS_COUNT
        {
            return Err(LayoutSpecError::SlotOutOfBounds(idx));
        }
        if !self.min_normalized.is_finite()
            || !self.max_normalized.is_finite()
            || self.min_normalized < 0.0
            || self.min_normalized > 1.0
            || self.max_normalized < 0.0
            || self.max_normalized > 1.0
        {
            return Err(LayoutSpecError::InvalidNormalizedValue(
                "宏绑定归一化上下限必须在 0.0 到 1.0 之间".to_string(),
            ));
        }
        if !self.weight.is_finite() || self.weight < 0.0 || self.weight > 1.0 {
            return Err(LayoutSpecError::InvalidNormalizedValue(
                "宏绑定权重必须在 0.0 到 1.0 之间".to_string(),
            ));
        }
        Ok(())
    }

    pub fn apply(&self, macro_value: f64) -> (f64, bool) {
        let clamped_in = macro_value.clamp(0.0, 1.0);
        let shaped = match self.curve_mode {
            MacroCurveMode::Direct => clamped_in,
            MacroCurveMode::Inverted => 1.0 - clamped_in,
            MacroCurveMode::CenteredSplit => {
                if clamped_in <= 0.5 {
                    0.0
                } else {
                    ((clamped_in - 0.5) * 2.0).clamp(0.0, 1.0)
                }
            }
        };
        let raw = self.min_normalized + (self.max_normalized - self.min_normalized) * shaped;
        let weighted = self.min_normalized + (raw - self.min_normalized) * self.weight;
        let clamped_out = weighted.clamp(0.0, 1.0);
        let did_clamp = (weighted - clamped_out).abs() > f64::EPSILON
            || (macro_value - clamped_in).abs() > f64::EPSILON;
        (clamped_out, did_clamp)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroKnob {
    pub macro_id: u32,
    pub name: String,
    pub value_normalized: f64,
    pub bindings: Vec<MacroBinding>,
}

impl MacroKnob {
    pub fn validate(&self) -> Result<(), LayoutSpecError> {
        if self.macro_id == INVALID_PARAM_ID {
            return Err(LayoutSpecError::InvalidMacroId(self.macro_id));
        }
        validate_label(&self.name, "宏旋钮名称")?;
        if !self.value_normalized.is_finite()
            || self.value_normalized < 0.0
            || self.value_normalized > 1.0
        {
            return Err(LayoutSpecError::InvalidNormalizedValue(
                "宏旋钮归一化值必须在 0.0 到 1.0 之间".to_string(),
            ));
        }
        if self.bindings.len() > MAX_BINDINGS_PER_MACRO {
            return Err(LayoutSpecError::MacroBindingLimitExceeded {
                macro_id: self.macro_id,
                limit: MAX_BINDINGS_PER_MACRO,
            });
        }
        let mut seen_params = BTreeSet::new();
        for binding in &self.bindings {
            binding.validate()?;
            if !seen_params.insert(binding.param_id) {
                return Err(LayoutSpecError::DuplicateMacroBinding {
                    macro_id: self.macro_id,
                    param_id: binding.param_id,
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HardwareProfile {
    pub profile_id: String,
    pub device_name: String,
    pub encoder_count: u8,
    pub supports_bipolar_led: bool,
    pub supports_motorized_feedback: bool,
    pub page_order: Vec<u32>,
}

impl HardwareProfile {
    pub fn validate(&self) -> Result<(), LayoutSpecError> {
        validate_label(&self.profile_id, "硬件配置标识")?;
        validate_label(&self.device_name, "硬件设备名称")?;
        if self.encoder_count == 0 || usize::from(self.encoder_count) > REMOTE_CONTROLS_COUNT {
            return Err(LayoutSpecError::InvalidEncoderCount(self.encoder_count));
        }
        let mut seen = BTreeSet::new();
        for &pid in &self.page_order {
            if !seen.insert(pid) {
                return Err(LayoutSpecError::DuplicatePageId(pid));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BindingTargetValue {
    pub param_id: u32,
    pub normalized: f64,
    pub plain_value: f64,
    pub clamped: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageLayoutReport {
    pub plugin_id: String,
    pub page_count: usize,
    pub mapped_slot_count: usize,
    pub empty_slot_count: usize,
    pub macro_count: usize,
    pub active_binding_count: usize,
    pub sections: BTreeSet<String>,
    pub unmapped_automatable_params: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LayoutSnapshot {
    pub plugin_id: String,
    pub page_order: Vec<u32>,
    pub pages: BTreeMap<u32, RemoteControlPage>,
    pub macros: BTreeMap<u32, MacroKnob>,
    pub parameters: BTreeMap<u32, ParameterSpec>,
    pub active_profile: Option<HardwareProfile>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LayoutSpecError {
    InvalidName(String),
    InvalidSectionPath(String),
    InvalidPageId(u32),
    InvalidParamId(u32),
    InvalidMacroId(u32),
    InvalidParameterRange(u32),
    DefaultOutOfRange(u32),
    InvalidNormalizedValue(String),
    InvalidCurve(String),
    InvalidEncoderCount(u8),
    SlotOutOfBounds(u8),
    SlotIndexMismatch { expected: u8, actual: u8 },
    SlotLocked { page_id: u32, slot_index: u8 },
    PageLimitExceeded(usize),
    MacroLimitExceeded(usize),
    MacroBindingLimitExceeded { macro_id: u32, limit: usize },
    DuplicatePageId(u32),
    DuplicateParamId(u32),
    DuplicateMacroId(u32),
    DuplicateMacroBinding { macro_id: u32, param_id: u32 },
    PageNotFound(u32),
    ParamNotFound(u32),
    ParamReadOnly(u32),
    MacroNotFound(u32),
    InvalidBankOffset(usize),
    SnapshotPluginMismatch { expected: String, actual: String },
}

impl fmt::Display for LayoutSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidName(msg) => write!(f, "名称无效：{msg}"),
            Self::InvalidSectionPath(msg) => write!(f, "分区路径无效：{msg}"),
            Self::InvalidPageId(id) => write!(f, "分页标识无效：{id}"),
            Self::InvalidParamId(id) => write!(f, "参数标识无效：{id}"),
            Self::InvalidMacroId(id) => write!(f, "宏旋钮标识无效：{id}"),
            Self::InvalidParameterRange(id) => write!(f, "参数范围无效：{id}"),
            Self::DefaultOutOfRange(id) => write!(f, "参数默认值超出范围：{id}"),
            Self::InvalidNormalizedValue(msg) => write!(f, "归一化数值无效：{msg}"),
            Self::InvalidCurve(msg) => write!(f, "控制曲线无效：{msg}"),
            Self::InvalidEncoderCount(count) => write!(f, "硬件编码器数量无效：{count}"),
            Self::SlotOutOfBounds(slot) => write!(f, "槽位索引越界：{slot}"),
            Self::SlotIndexMismatch { expected, actual } => {
                write!(f, "槽位索引不匹配：期望 {expected}，实际 {actual}")
            }
            Self::SlotLocked {
                page_id,
                slot_index,
            } => write!(f, "槽位已锁定：分页 {page_id} 槽位 {slot_index}"),
            Self::PageLimitExceeded(limit) => write!(f, "分页数量超出上限：{limit}"),
            Self::MacroLimitExceeded(limit) => write!(f, "宏旋钮数量超出上限：{limit}"),
            Self::MacroBindingLimitExceeded { macro_id, limit } => {
                write!(f, "宏旋钮 {macro_id} 绑定数量超出上限：{limit}")
            }
            Self::DuplicatePageId(id) => write!(f, "重复的分页标识：{id}"),
            Self::DuplicateParamId(id) => write!(f, "重复的参数标识：{id}"),
            Self::DuplicateMacroId(id) => write!(f, "重复的宏旋钮标识：{id}"),
            Self::DuplicateMacroBinding { macro_id, param_id } => {
                write!(f, "宏旋钮 {macro_id} 重复绑定参数 {param_id}")
            }
            Self::PageNotFound(id) => write!(f, "未找到分页：{id}"),
            Self::ParamNotFound(id) => write!(f, "未找到参数：{id}"),
            Self::ParamReadOnly(id) => write!(f, "参数为只读不可绑定：{id}"),
            Self::MacroNotFound(id) => write!(f, "未找到宏旋钮：{id}"),
            Self::InvalidBankOffset(offset) => write!(f, "硬件编码器偏移量越界：{offset}"),
            Self::SnapshotPluginMismatch { expected, actual } => {
                write!(f, "快照插件标识不匹配：期望 {expected}，实际 {actual}")
            }
        }
    }
}

impl Error for LayoutSpecError {}

fn validate_label(value: &str, field: &str) -> Result<(), LayoutSpecError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(LayoutSpecError::InvalidName(format!("{field}不能为空")));
    }
    if trimmed.len() > MAX_NAME_LEN {
        return Err(LayoutSpecError::InvalidName(format!("{field}长度超出上限")));
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub struct RemoteControlsLayoutSpec {
    plugin_id: String,
    parameters: BTreeMap<u32, ParameterSpec>,
    pages: BTreeMap<u32, RemoteControlPage>,
    page_order: Vec<u32>,
    macros: BTreeMap<u32, MacroKnob>,
    active_profile: Option<HardwareProfile>,
}

impl RemoteControlsLayoutSpec {
    pub fn new(plugin_id: impl Into<String>) -> Result<Self, LayoutSpecError> {
        let id = plugin_id.into();
        validate_label(&id, "插件标识")?;
        Ok(Self {
            plugin_id: id,
            parameters: BTreeMap::new(),
            pages: BTreeMap::new(),
            page_order: Vec::new(),
            macros: BTreeMap::new(),
            active_profile: None,
        })
    }

    pub fn plugin_id(&self) -> &str {
        &self.plugin_id
    }

    pub fn register_parameter(&mut self, spec: ParameterSpec) -> Result<(), LayoutSpecError> {
        spec.validate()?;
        if self.parameters.contains_key(&spec.param_id) {
            return Err(LayoutSpecError::DuplicateParamId(spec.param_id));
        }
        self.parameters.insert(spec.param_id, spec);
        Ok(())
    }

    pub fn add_page(&mut self, page: RemoteControlPage) -> Result<(), LayoutSpecError> {
        page.validate()?;
        if self.pages.len() >= MAX_PAGES_PER_PLUGIN {
            return Err(LayoutSpecError::PageLimitExceeded(MAX_PAGES_PER_PLUGIN));
        }
        if self.pages.contains_key(&page.page_id) {
            return Err(LayoutSpecError::DuplicatePageId(page.page_id));
        }
        for slot in page.slots.iter().flatten() {
            if let Some(pid) = slot.param_id
                && !self.parameters.contains_key(&pid)
            {
                return Err(LayoutSpecError::ParamNotFound(pid));
            }
        }
        self.page_order.push(page.page_id);
        self.pages.insert(page.page_id, page);
        Ok(())
    }

    pub fn remove_page(&mut self, page_id: u32) -> Result<RemoteControlPage, LayoutSpecError> {
        let page = self
            .pages
            .remove(&page_id)
            .ok_or(LayoutSpecError::PageNotFound(page_id))?;
        self.page_order.retain(|&id| id != page_id);
        Ok(page)
    }

    pub fn get_page(&self, page_id: u32) -> Option<&RemoteControlPage> {
        self.pages.get(&page_id)
    }

    pub fn page_order(&self) -> &[u32] {
        &self.page_order
    }

    pub fn assign_slot(
        &mut self,
        page_id: u32,
        slot: RemoteControlSlot,
    ) -> Result<(), LayoutSpecError> {
        slot.validate()?;
        if let Some(pid) = slot.param_id {
            let param = self
                .parameters
                .get(&pid)
                .ok_or(LayoutSpecError::ParamNotFound(pid))?;
            if param.read_only {
                return Err(LayoutSpecError::ParamReadOnly(pid));
            }
        }
        let page = self
            .pages
            .get_mut(&page_id)
            .ok_or(LayoutSpecError::PageNotFound(page_id))?;
        let idx = usize::from(slot.slot_index);
        if let Some(existing) = &page.slots[idx]
            && existing.is_locked
        {
            return Err(LayoutSpecError::SlotLocked {
                page_id,
                slot_index: slot.slot_index,
            });
        }
        page.slots[idx] = Some(slot);
        Ok(())
    }

    pub fn clear_slot(&mut self, page_id: u32, slot_index: u8) -> Result<(), LayoutSpecError> {
        if usize::from(slot_index) >= REMOTE_CONTROLS_COUNT {
            return Err(LayoutSpecError::SlotOutOfBounds(slot_index));
        }
        let page = self
            .pages
            .get_mut(&page_id)
            .ok_or(LayoutSpecError::PageNotFound(page_id))?;
        let idx = usize::from(slot_index);
        if let Some(existing) = &page.slots[idx]
            && existing.is_locked
        {
            return Err(LayoutSpecError::SlotLocked {
                page_id,
                slot_index,
            });
        }
        page.slots[idx] = None;
        Ok(())
    }

    pub fn swap_slots(
        &mut self,
        page_id: u32,
        slot_a: u8,
        slot_b: u8,
    ) -> Result<(), LayoutSpecError> {
        if usize::from(slot_a) >= REMOTE_CONTROLS_COUNT {
            return Err(LayoutSpecError::SlotOutOfBounds(slot_a));
        }
        if usize::from(slot_b) >= REMOTE_CONTROLS_COUNT {
            return Err(LayoutSpecError::SlotOutOfBounds(slot_b));
        }
        if slot_a == slot_b {
            return Ok(());
        }
        let page = self
            .pages
            .get_mut(&page_id)
            .ok_or(LayoutSpecError::PageNotFound(page_id))?;
        let idx_a = usize::from(slot_a);
        let idx_b = usize::from(slot_b);
        if let Some(existing) = &page.slots[idx_a]
            && existing.is_locked
        {
            return Err(LayoutSpecError::SlotLocked {
                page_id,
                slot_index: slot_a,
            });
        }
        if let Some(existing) = &page.slots[idx_b]
            && existing.is_locked
        {
            return Err(LayoutSpecError::SlotLocked {
                page_id,
                slot_index: slot_b,
            });
        }
        page.slots.swap(idx_a, idx_b);
        if let Some(s) = &mut page.slots[idx_a] {
            s.slot_index = slot_a;
        }
        if let Some(s) = &mut page.slots[idx_b] {
            s.slot_index = slot_b;
        }
        Ok(())
    }

    pub fn add_macro(&mut self, macro_knob: MacroKnob) -> Result<(), LayoutSpecError> {
        macro_knob.validate()?;
        if self.macros.len() >= MAX_MACROS_PER_BANK {
            return Err(LayoutSpecError::MacroLimitExceeded(MAX_MACROS_PER_BANK));
        }
        if self.macros.contains_key(&macro_knob.macro_id) {
            return Err(LayoutSpecError::DuplicateMacroId(macro_knob.macro_id));
        }
        for binding in &macro_knob.bindings {
            self.validate_binding_refs(binding)?;
        }
        self.macros.insert(macro_knob.macro_id, macro_knob);
        Ok(())
    }

    pub fn bind_macro(
        &mut self,
        macro_id: u32,
        binding: MacroBinding,
    ) -> Result<(), LayoutSpecError> {
        binding.validate()?;
        self.validate_binding_refs(&binding)?;
        let knob = self
            .macros
            .get_mut(&macro_id)
            .ok_or(LayoutSpecError::MacroNotFound(macro_id))?;
        if knob.bindings.iter().any(|b| b.param_id == binding.param_id) {
            return Err(LayoutSpecError::DuplicateMacroBinding {
                macro_id,
                param_id: binding.param_id,
            });
        }
        if knob.bindings.len() >= MAX_BINDINGS_PER_MACRO {
            return Err(LayoutSpecError::MacroBindingLimitExceeded {
                macro_id,
                limit: MAX_BINDINGS_PER_MACRO,
            });
        }
        knob.bindings.push(binding);
        Ok(())
    }

    pub fn unbind_macro_param(
        &mut self,
        macro_id: u32,
        param_id: u32,
    ) -> Result<(), LayoutSpecError> {
        let knob = self
            .macros
            .get_mut(&macro_id)
            .ok_or(LayoutSpecError::MacroNotFound(macro_id))?;
        let before = knob.bindings.len();
        knob.bindings.retain(|b| b.param_id != param_id);
        if knob.bindings.len() == before {
            return Err(LayoutSpecError::ParamNotFound(param_id));
        }
        Ok(())
    }

    pub fn set_macro_value(
        &mut self,
        macro_id: u32,
        value_normalized: f64,
    ) -> Result<Vec<BindingTargetValue>, LayoutSpecError> {
        if !value_normalized.is_finite() {
            return Err(LayoutSpecError::InvalidNormalizedValue(
                "宏旋钮目标值必须为有限浮点数".to_string(),
            ));
        }
        let clamped = value_normalized.clamp(0.0, 1.0);
        let did_clamp_input = (value_normalized - clamped).abs() > f64::EPSILON;
        let knob = self
            .macros
            .get_mut(&macro_id)
            .ok_or(LayoutSpecError::MacroNotFound(macro_id))?;
        knob.value_normalized = clamped;
        let mut results = self.evaluate_macro(macro_id)?;
        if did_clamp_input {
            for item in &mut results {
                item.clamped = true;
            }
        }
        Ok(results)
    }

    pub fn evaluate_macro(
        &self,
        macro_id: u32,
    ) -> Result<Vec<BindingTargetValue>, LayoutSpecError> {
        let knob = self
            .macros
            .get(&macro_id)
            .ok_or(LayoutSpecError::MacroNotFound(macro_id))?;
        let mut outputs = Vec::new();
        for binding in &knob.bindings {
            if !binding.enabled {
                continue;
            }
            let spec = self
                .parameters
                .get(&binding.param_id)
                .ok_or(LayoutSpecError::ParamNotFound(binding.param_id))?;
            let (norm, clamped) = binding.apply(knob.value_normalized);
            outputs.push(BindingTargetValue {
                param_id: binding.param_id,
                normalized: norm,
                plain_value: spec.normalized_to_plain(norm),
                clamped,
            });
        }
        Ok(outputs)
    }

    pub fn resolve_page_for_encoder_bank(
        &self,
        page_id: u32,
        encoder_count: u8,
        bank_offset: usize,
    ) -> Result<Vec<Option<RemoteControlSlot>>, LayoutSpecError> {
        if encoder_count == 0 || usize::from(encoder_count) > REMOTE_CONTROLS_COUNT {
            return Err(LayoutSpecError::InvalidEncoderCount(encoder_count));
        }
        if bank_offset >= REMOTE_CONTROLS_COUNT {
            return Err(LayoutSpecError::InvalidBankOffset(bank_offset));
        }
        let page = self
            .pages
            .get(&page_id)
            .ok_or(LayoutSpecError::PageNotFound(page_id))?;
        let width = usize::from(encoder_count);
        let mut bank = Vec::with_capacity(width);
        for i in 0..width {
            let slot_idx = bank_offset + i;
            if slot_idx < REMOTE_CONTROLS_COUNT {
                bank.push(page.slots[slot_idx].clone());
            } else {
                bank.push(None);
            }
        }
        Ok(bank)
    }

    pub fn apply_hardware_profile(
        &mut self,
        profile: HardwareProfile,
    ) -> Result<Vec<u32>, LayoutSpecError> {
        profile.validate()?;
        let mut new_order = Vec::new();
        let mut placed = BTreeSet::new();
        for &pid in &profile.page_order {
            if !self.pages.contains_key(&pid) {
                return Err(LayoutSpecError::PageNotFound(pid));
            }
            if placed.insert(pid) {
                new_order.push(pid);
            }
        }
        for &existing_pid in &self.page_order {
            if placed.insert(existing_pid) {
                new_order.push(existing_pid);
            }
        }
        self.page_order = new_order.clone();
        self.active_profile = Some(profile);
        Ok(new_order)
    }

    pub fn active_profile(&self) -> Option<&HardwareProfile> {
        self.active_profile.as_ref()
    }

    pub fn next_page(&self, current_page_id: u32) -> Result<u32, LayoutSpecError> {
        let pos = self
            .page_order
            .iter()
            .position(|&id| id == current_page_id)
            .ok_or(LayoutSpecError::PageNotFound(current_page_id))?;
        let next = (pos + 1) % self.page_order.len();
        Ok(self.page_order[next])
    }

    pub fn prev_page(&self, current_page_id: u32) -> Result<u32, LayoutSpecError> {
        let pos = self
            .page_order
            .iter()
            .position(|&id| id == current_page_id)
            .ok_or(LayoutSpecError::PageNotFound(current_page_id))?;
        let prev = if pos == 0 {
            self.page_order.len() - 1
        } else {
            pos - 1
        };
        Ok(self.page_order[prev])
    }

    pub fn pages_by_section(&self, section_prefix: &str) -> Vec<&RemoteControlPage> {
        let mut result = Vec::new();
        for &pid in &self.page_order {
            if let Some(page) = self.pages.get(&pid)
                && let Some(section) = &page.section
                && section.matches_prefix(section_prefix)
            {
                result.push(page);
            }
        }
        result
    }

    pub fn find_pages_for_param(&self, param_id: u32) -> Vec<(u32, u8)> {
        let mut hits = Vec::new();
        for &pid in &self.page_order {
            if let Some(page) = self.pages.get(&pid) {
                for (idx, maybe_slot) in page.slots.iter().enumerate() {
                    if let Some(slot) = maybe_slot
                        && slot.param_id == Some(param_id)
                    {
                        hits.push((pid, idx as u8));
                    }
                }
            }
        }
        hits
    }

    pub fn build_layout_report(&self) -> PageLayoutReport {
        let mut mapped_slot_count = 0usize;
        let mut empty_slot_count = 0usize;
        let mut sections = BTreeSet::new();
        let mut mapped_params = BTreeSet::new();

        for page in self.pages.values() {
            if let Some(section) = &page.section {
                sections.insert(section.as_canonical());
            }
            for maybe_slot in &page.slots {
                match maybe_slot.as_ref().and_then(|s| s.param_id) {
                    Some(pid) => {
                        mapped_slot_count += 1;
                        mapped_params.insert(pid);
                    }
                    None => {
                        empty_slot_count += 1;
                    }
                }
            }
        }

        let mut active_binding_count = 0usize;
        for knob in self.macros.values() {
            active_binding_count += knob.bindings.iter().filter(|b| b.enabled).count();
        }

        let mut unmapped_automatable_params = Vec::new();
        for (&pid, spec) in &self.parameters {
            if spec.automatable && !spec.read_only && !mapped_params.contains(&pid) {
                unmapped_automatable_params.push(pid);
            }
        }

        PageLayoutReport {
            plugin_id: self.plugin_id.clone(),
            page_count: self.pages.len(),
            mapped_slot_count,
            empty_slot_count,
            macro_count: self.macros.len(),
            active_binding_count,
            sections,
            unmapped_automatable_params,
        }
    }

    pub fn snapshot_state(&self) -> LayoutSnapshot {
        LayoutSnapshot {
            plugin_id: self.plugin_id.clone(),
            page_order: self.page_order.clone(),
            pages: self.pages.clone(),
            macros: self.macros.clone(),
            parameters: self.parameters.clone(),
            active_profile: self.active_profile.clone(),
        }
    }

    pub fn restore_state(&mut self, snapshot: &LayoutSnapshot) -> Result<(), LayoutSpecError> {
        if snapshot.plugin_id != self.plugin_id {
            return Err(LayoutSpecError::SnapshotPluginMismatch {
                expected: self.plugin_id.clone(),
                actual: snapshot.plugin_id.clone(),
            });
        }
        for spec in snapshot.parameters.values() {
            spec.validate()?;
        }
        for page in snapshot.pages.values() {
            page.validate()?;
        }
        for knob in snapshot.macros.values() {
            knob.validate()?;
        }
        if let Some(profile) = &snapshot.active_profile {
            profile.validate()?;
        }
        self.parameters = snapshot.parameters.clone();
        self.pages = snapshot.pages.clone();
        self.page_order = snapshot.page_order.clone();
        self.macros = snapshot.macros.clone();
        self.active_profile = snapshot.active_profile.clone();
        Ok(())
    }

    fn validate_binding_refs(&self, binding: &MacroBinding) -> Result<(), LayoutSpecError> {
        let spec = self
            .parameters
            .get(&binding.param_id)
            .ok_or(LayoutSpecError::ParamNotFound(binding.param_id))?;
        if spec.read_only {
            return Err(LayoutSpecError::ParamReadOnly(binding.param_id));
        }
        if let Some(page_id) = binding.page_id
            && !self.pages.contains_key(&page_id)
        {
            return Err(LayoutSpecError::PageNotFound(page_id));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
