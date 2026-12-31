use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

pub const SCHEMA_VERSION_V1: u16 = 1;
pub const MAX_BINDINGS_PER_SPEC: usize = 512;
pub const MAX_MIDI_CHANNEL: u8 = 15;
pub const MAX_MIDI_DATA_VALUE: u8 = 127;
pub const MAX_DEADBAND_NORM: f64 = 0.25;
pub const MAX_HYSTERESIS_NORM: f64 = 0.25;
pub const DEFAULT_PICKUP_WINDOW_NORM: f64 = 0.02;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;
const SUBNORMAL_FLUSH_THRESHOLD: f64 = 1.0e-24;
const EPSILON_NORM: f64 = 1.0e-12;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ControlElementKind {
    Fader,
    Knob,
    Button,
    Pad,
}

impl ControlElementKind {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::Fader => "fader",
            Self::Knob => "knob",
            Self::Button => "button",
            Self::Pad => "pad",
        }
    }

    pub fn is_momentary_switch(self) -> bool {
        matches!(self, Self::Button | Self::Pad)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ProtocolSource {
    MidiCc7 {
        channel: u8,
        cc: u8,
    },
    MidiCc14 {
        channel: u8,
        msb_cc: u8,
        lsb_cc: u8,
    },
    MidiNrpn14 {
        channel: u8,
        param_msb: u8,
        param_lsb: u8,
    },
    OscAddress {
        address: String,
    },
}

impl ProtocolSource {
    pub fn canonical_key(&self) -> String {
        match self {
            Self::MidiCc7 { channel, cc } => format!("cc7:{channel}:{cc}"),
            Self::MidiCc14 {
                channel,
                msb_cc,
                lsb_cc,
            } => format!("cc14:{channel}:{msb_cc}:{lsb_cc}"),
            Self::MidiNrpn14 {
                channel,
                param_msb,
                param_lsb,
            } => format!("nrpn14:{channel}:{param_msb}:{param_lsb}"),
            Self::OscAddress { address } => format!("osc:{address}"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MappingScope {
    Global,
    Track,
    Bus,
    PluginSlot,
    MacroBank,
}

impl MappingScope {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::Global => "global",
            Self::Track => "track",
            Self::Bus => "bus",
            Self::PluginSlot => "plugin_slot",
            Self::MacroBank => "macro_bank",
        }
    }

    pub fn base_rank(self) -> u16 {
        match self {
            Self::Global => 10,
            Self::Track => 20,
            Self::Bus => 30,
            Self::PluginSlot => 40,
            Self::MacroBank => 50,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MappingCurve {
    Linear,
    Logarithmic,
    Exponential { tension: f64 },
    SCurve,
    Bipolar,
    Stepped { levels: u16 },
}

impl MappingCurve {
    pub fn canonical_code(&self) -> String {
        match self {
            Self::Linear => String::from("linear"),
            Self::Logarithmic => String::from("logarithmic"),
            Self::Exponential { tension } => format!("exponential:{tension:.6}"),
            Self::SCurve => String::from("scurve"),
            Self::Bipolar => String::from("bipolar"),
            Self::Stepped { levels } => format!("stepped:{levels}"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ValueMode {
    Absolute,
    RelativeTwosComplement { step_scale: f64 },
    PickupLatch { pickup_window: f64 },
}

impl ValueMode {
    pub fn canonical_code(&self) -> String {
        match self {
            Self::Absolute => String::from("absolute"),
            Self::RelativeTwosComplement { step_scale } => {
                format!("relative_2c:{step_scale:.6}")
            }
            Self::PickupLatch { pickup_window } => {
                format!("pickup:{pickup_window:.6}")
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeadbandHysteresisSpec {
    pub deadband_norm: f64,
    pub hysteresis_norm: f64,
    pub center_detent_norm: Option<f64>,
    pub button_press_threshold: f64,
    pub button_release_threshold: f64,
}

impl Default for DeadbandHysteresisSpec {
    fn default() -> Self {
        Self {
            deadband_norm: 0.005,
            hysteresis_norm: 0.002,
            center_detent_norm: None,
            button_press_threshold: 0.65,
            button_release_threshold: 0.35,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TargetParamRef {
    pub target_id: String,
    pub scope: MappingScope,
    pub min_norm: f64,
    pub max_norm: f64,
}

impl TargetParamRef {
    pub fn canonical_key(&self) -> String {
        format!("{}:{}", self.scope.as_code(), self.target_id)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ControlBindingSpec {
    pub binding_id: String,
    pub bank_index: u16,
    pub is_pinned: bool,
    pub element_kind: ControlElementKind,
    pub source: ProtocolSource,
    pub target: TargetParamRef,
    pub value_mode: ValueMode,
    pub curve: MappingCurve,
    pub deadband: DeadbandHysteresisSpec,
    pub priority_hint: i16,
    pub context_tag: Option<String>,
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SurfaceMappingSpec {
    pub schema_version: u16,
    pub surface_id: String,
    pub bindings: Vec<ControlBindingSpec>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FocusContext {
    pub active_bank: u16,
    pub focused_scope: MappingScope,
    pub focused_context_tag: Option<String>,
}

impl Default for FocusContext {
    fn default() -> Self {
        Self {
            active_bank: 0,
            focused_scope: MappingScope::Track,
            focused_context_tag: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArbitrationRule {
    ContextFocusFirst,
    HighestPriorityFirst,
    LatestBindingWins,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConflictKind {
    DuplicateHardwareSource,
    DuplicateTargetParam,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConflictSeverity {
    Warning,
    Blocking,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConflictRecord {
    pub conflict_kind: ConflictKind,
    pub severity: ConflictSeverity,
    pub resource_key: String,
    pub binding_ids: Vec<String>,
    pub winner_id: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ArbitrationReport {
    pub active_bindings: Vec<ControlBindingSpec>,
    pub suppressed_ids: Vec<String>,
    pub conflicts: Vec<ConflictRecord>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ControlRuntimeState {
    pub latched: bool,
    pub last_output_norm: f64,
    pub last_hardware_norm: Option<f64>,
    pub switch_engaged: bool,
}

impl Default for ControlRuntimeState {
    fn default() -> Self {
        Self {
            latched: false,
            last_output_norm: 0.0,
            last_hardware_norm: None,
            switch_engaged: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ControlEvalOutput {
    pub next_state: ControlRuntimeState,
    pub output_norm: f64,
    pub applied: bool,
    pub pickup_acquired: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ExportedBindingRow {
    pub binding_id: String,
    pub bank_index: u16,
    pub is_pinned: bool,
    pub element_kind: &'static str,
    pub source_key: String,
    pub target_key: String,
    pub min_norm: f64,
    pub max_norm: f64,
    pub value_mode: String,
    pub curve: String,
    pub deadband_norm: f64,
    pub hysteresis_norm: f64,
    pub priority_hint: i16,
    pub context_tag: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DeterministicMappingExport {
    pub schema_version: u16,
    pub surface_id: String,
    pub active_bank: u16,
    pub bindings_by_id: BTreeMap<String, ExportedBindingRow>,
    pub source_index: BTreeMap<String, Vec<String>>,
    pub target_index: BTreeMap<String, Vec<String>>,
    pub canonical_payload: String,
    pub fnv1a_64_value: u64,
    pub fnv1a_64_hex: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MappingError {
    EmptySurfaceId,
    UnsupportedSchemaVersion(u16),
    TooManyBindings {
        count: usize,
        max: usize,
    },
    EmptyBindingId,
    DuplicateBindingId(String),
    InvalidMidiChannel {
        binding_id: String,
        channel: u8,
    },
    InvalidMidiDataByte {
        binding_id: String,
        field: &'static str,
        value: u8,
    },
    DuplicateMsbLsbCc {
        binding_id: String,
        cc: u8,
    },
    InvalidOscAddress {
        binding_id: String,
        address: String,
    },
    EmptyTargetId {
        binding_id: String,
    },
    InvalidTargetRange {
        binding_id: String,
    },
    InvalidCurveParameter {
        binding_id: String,
    },
    InvalidValueModeParameter {
        binding_id: String,
    },
    InvalidDeadbandParameter {
        binding_id: String,
    },
    InvalidHysteresisParameter {
        binding_id: String,
    },
    InvalidCenterDetent {
        binding_id: String,
    },
    InvalidButtonThresholds {
        binding_id: String,
    },
    DigestMismatch {
        expected: String,
        actual: String,
    },
}

impl fmt::Display for MappingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptySurfaceId => write!(f, "控制面标识不能为空"),
            Self::UnsupportedSchemaVersion(v) => {
                write!(f, "不支持的映射契约版本号：{v}")
            }
            Self::TooManyBindings { count, max } => {
                write!(f, "映射绑定数量超出上限：当前 {count}，上限 {max}")
            }
            Self::EmptyBindingId => write!(f, "绑定标识不能为空"),
            Self::DuplicateBindingId(id) => {
                write!(f, "存在重复的绑定标识：{id}")
            }
            Self::InvalidMidiChannel {
                binding_id,
                channel,
            } => write!(
                f,
                "绑定 {binding_id} 的通道号非法：{channel}，允许范围为 0 到 15"
            ),
            Self::InvalidMidiDataByte {
                binding_id,
                field,
                value,
            } => write!(
                f,
                "绑定 {binding_id} 的字段 {field} 数据字节非法：{value}，允许范围为 0 到 127"
            ),
            Self::DuplicateMsbLsbCc { binding_id, cc } => {
                write!(f, "绑定 {binding_id} 的高位与低位控制器编号不能相同：{cc}")
            }
            Self::InvalidOscAddress {
                binding_id,
                address,
            } => write!(
                f,
                "绑定 {binding_id} 的地址格式非法：{address}，必须以斜杠开头且不含空白字符"
            ),
            Self::EmptyTargetId { binding_id } => {
                write!(f, "绑定 {binding_id} 的目标参数标识不能为空")
            }
            Self::InvalidTargetRange { binding_id } => {
                write!(
                    f,
                    "绑定 {binding_id} 的目标归一化范围非法，须为有限值且位于 0 到 1 之间"
                )
            }
            Self::InvalidCurveParameter { binding_id } => {
                write!(f, "绑定 {binding_id} 的映射曲线参数非法")
            }
            Self::InvalidValueModeParameter { binding_id } => {
                write!(f, "绑定 {binding_id} 的取值模式参数非法")
            }
            Self::InvalidDeadbandParameter { binding_id } => {
                write!(f, "绑定 {binding_id} 的死区参数非法，须位于 0 到 0.25 之间")
            }
            Self::InvalidHysteresisParameter { binding_id } => {
                write!(
                    f,
                    "绑定 {binding_id} 的滞回参数非法，须为非负有限值且不超过 0.25"
                )
            }
            Self::InvalidCenterDetent { binding_id } => {
                write!(
                    f,
                    "绑定 {binding_id} 的中心定位点非法，须位于 0 到 1 的有限范围内"
                )
            }
            Self::InvalidButtonThresholds { binding_id } => {
                write!(
                    f,
                    "绑定 {binding_id} 的按键触发阈值非法，须满足释放阈值严格小于按下阈值"
                )
            }
            Self::DigestMismatch { expected, actual } => {
                write!(f, "摘要校验失败：期望 {expected}，实际 {actual}")
            }
        }
    }
}

impl Error for MappingError {}

pub fn sanitize_unit_norm(value: f64, fallback: f64) -> f64 {
    let safe_fallback = if fallback.is_finite() {
        fallback.clamp(0.0, 1.0)
    } else {
        0.0
    };
    if !value.is_finite() {
        return safe_fallback;
    }
    let flushed = if value.abs() < SUBNORMAL_FLUSH_THRESHOLD {
        0.0
    } else {
        value
    };
    flushed.clamp(0.0, 1.0)
}

pub fn validate_deadband(
    binding_id: &str,
    spec: &DeadbandHysteresisSpec,
) -> Result<(), MappingError> {
    if !spec.deadband_norm.is_finite()
        || spec.deadband_norm < 0.0
        || spec.deadband_norm > MAX_DEADBAND_NORM
    {
        return Err(MappingError::InvalidDeadbandParameter {
            binding_id: binding_id.to_owned(),
        });
    }
    if !spec.hysteresis_norm.is_finite()
        || spec.hysteresis_norm < 0.0
        || spec.hysteresis_norm > MAX_HYSTERESIS_NORM
        || spec.deadband_norm + spec.hysteresis_norm > 0.5
    {
        return Err(MappingError::InvalidHysteresisParameter {
            binding_id: binding_id.to_owned(),
        });
    }
    if let Some(detent) = spec.center_detent_norm
        && (!detent.is_finite() || !(0.0..=1.0).contains(&detent))
    {
        return Err(MappingError::InvalidCenterDetent {
            binding_id: binding_id.to_owned(),
        });
    }
    if !spec.button_press_threshold.is_finite()
        || !spec.button_release_threshold.is_finite()
        || !(0.0..=1.0).contains(&spec.button_press_threshold)
        || !(0.0..=1.0).contains(&spec.button_release_threshold)
        || spec.button_release_threshold >= spec.button_press_threshold
    {
        return Err(MappingError::InvalidButtonThresholds {
            binding_id: binding_id.to_owned(),
        });
    }
    Ok(())
}

pub fn validate_binding(binding: &ControlBindingSpec) -> Result<(), MappingError> {
    if binding.binding_id.trim().is_empty() {
        return Err(MappingError::EmptyBindingId);
    }
    match &binding.source {
        ProtocolSource::MidiCc7 { channel, cc } => {
            if *channel > MAX_MIDI_CHANNEL {
                return Err(MappingError::InvalidMidiChannel {
                    binding_id: binding.binding_id.clone(),
                    channel: *channel,
                });
            }
            if *cc > MAX_MIDI_DATA_VALUE {
                return Err(MappingError::InvalidMidiDataByte {
                    binding_id: binding.binding_id.clone(),
                    field: "cc",
                    value: *cc,
                });
            }
        }
        ProtocolSource::MidiCc14 {
            channel,
            msb_cc,
            lsb_cc,
        } => {
            if *channel > MAX_MIDI_CHANNEL {
                return Err(MappingError::InvalidMidiChannel {
                    binding_id: binding.binding_id.clone(),
                    channel: *channel,
                });
            }
            if *msb_cc > MAX_MIDI_DATA_VALUE {
                return Err(MappingError::InvalidMidiDataByte {
                    binding_id: binding.binding_id.clone(),
                    field: "msb_cc",
                    value: *msb_cc,
                });
            }
            if *lsb_cc > MAX_MIDI_DATA_VALUE {
                return Err(MappingError::InvalidMidiDataByte {
                    binding_id: binding.binding_id.clone(),
                    field: "lsb_cc",
                    value: *lsb_cc,
                });
            }
            if msb_cc == lsb_cc {
                return Err(MappingError::DuplicateMsbLsbCc {
                    binding_id: binding.binding_id.clone(),
                    cc: *msb_cc,
                });
            }
        }
        ProtocolSource::MidiNrpn14 {
            channel,
            param_msb,
            param_lsb,
        } => {
            if *channel > MAX_MIDI_CHANNEL {
                return Err(MappingError::InvalidMidiChannel {
                    binding_id: binding.binding_id.clone(),
                    channel: *channel,
                });
            }
            if *param_msb > MAX_MIDI_DATA_VALUE {
                return Err(MappingError::InvalidMidiDataByte {
                    binding_id: binding.binding_id.clone(),
                    field: "param_msb",
                    value: *param_msb,
                });
            }
            if *param_lsb > MAX_MIDI_DATA_VALUE {
                return Err(MappingError::InvalidMidiDataByte {
                    binding_id: binding.binding_id.clone(),
                    field: "param_lsb",
                    value: *param_lsb,
                });
            }
        }
        ProtocolSource::OscAddress { address } => {
            if address.is_empty()
                || !address.starts_with('/')
                || address.chars().any(char::is_whitespace)
                || address.len() > 256
            {
                return Err(MappingError::InvalidOscAddress {
                    binding_id: binding.binding_id.clone(),
                    address: address.clone(),
                });
            }
        }
    }
    if binding.target.target_id.trim().is_empty() {
        return Err(MappingError::EmptyTargetId {
            binding_id: binding.binding_id.clone(),
        });
    }
    if !binding.target.min_norm.is_finite()
        || !binding.target.max_norm.is_finite()
        || !(0.0..=1.0).contains(&binding.target.min_norm)
        || !(0.0..=1.0).contains(&binding.target.max_norm)
    {
        return Err(MappingError::InvalidTargetRange {
            binding_id: binding.binding_id.clone(),
        });
    }
    match binding.curve {
        MappingCurve::Exponential { tension } => {
            if !tension.is_finite() || !(0.05..=20.0).contains(&tension) {
                return Err(MappingError::InvalidCurveParameter {
                    binding_id: binding.binding_id.clone(),
                });
            }
        }
        MappingCurve::Stepped { levels } => {
            if levels < 2 {
                return Err(MappingError::InvalidCurveParameter {
                    binding_id: binding.binding_id.clone(),
                });
            }
        }
        MappingCurve::Linear
        | MappingCurve::Logarithmic
        | MappingCurve::SCurve
        | MappingCurve::Bipolar => {}
    }
    match binding.value_mode {
        ValueMode::Absolute => {}
        ValueMode::RelativeTwosComplement { step_scale } => {
            if !step_scale.is_finite() || step_scale <= 0.0 || step_scale > 1.0 {
                return Err(MappingError::InvalidValueModeParameter {
                    binding_id: binding.binding_id.clone(),
                });
            }
        }
        ValueMode::PickupLatch { pickup_window } => {
            if !pickup_window.is_finite() || pickup_window <= 0.0 || pickup_window > 0.25 {
                return Err(MappingError::InvalidValueModeParameter {
                    binding_id: binding.binding_id.clone(),
                });
            }
        }
    }
    validate_deadband(&binding.binding_id, &binding.deadband)?;
    Ok(())
}

pub fn validate_spec(spec: &SurfaceMappingSpec) -> Result<(), MappingError> {
    if spec.surface_id.trim().is_empty() {
        return Err(MappingError::EmptySurfaceId);
    }
    if spec.schema_version != SCHEMA_VERSION_V1 {
        return Err(MappingError::UnsupportedSchemaVersion(spec.schema_version));
    }
    if spec.bindings.len() > MAX_BINDINGS_PER_SPEC {
        return Err(MappingError::TooManyBindings {
            count: spec.bindings.len(),
            max: MAX_BINDINGS_PER_SPEC,
        });
    }
    let mut seen_ids = BTreeSet::new();
    for binding in &spec.bindings {
        validate_binding(binding)?;
        if !seen_ids.insert(binding.binding_id.as_str()) {
            return Err(MappingError::DuplicateBindingId(binding.binding_id.clone()));
        }
    }
    Ok(())
}

fn arbitration_score(
    binding: &ControlBindingSpec,
    order_index: usize,
    context: &FocusContext,
    rule: ArbitrationRule,
) -> (i64, i64, i64, i64, String) {
    let context_match = match (&binding.context_tag, &context.focused_context_tag) {
        (Some(tag), Some(active)) if tag == active => 2_i64,
        (None, _) => 1_i64,
        _ => 0_i64,
    };
    let scope_match = if binding.target.scope == context.focused_scope {
        1_i64
    } else {
        0_i64
    };
    let bank_match = if binding.bank_index == context.active_bank {
        1_i64
    } else {
        0_i64
    };
    let priority = i64::from(binding.priority_hint);
    let focus_rank = context_match * 1000
        + scope_match * 100
        + bank_match * 10
        + i64::from(binding.target.scope.base_rank());
    let order = i64::try_from(order_index).unwrap_or(i64::MAX);
    match rule {
        ArbitrationRule::ContextFocusFirst => {
            (focus_rank, priority, order, 0, binding.binding_id.clone())
        }
        ArbitrationRule::HighestPriorityFirst => {
            (priority, focus_rank, order, 0, binding.binding_id.clone())
        }
        ArbitrationRule::LatestBindingWins => {
            (order, focus_rank, priority, 0, binding.binding_id.clone())
        }
    }
}

pub fn arbitrate_mappings(
    spec: &SurfaceMappingSpec,
    context: &FocusContext,
    rule: ArbitrationRule,
) -> Result<ArbitrationReport, MappingError> {
    validate_spec(spec)?;

    let mut eligible: Vec<(usize, &ControlBindingSpec)> = Vec::new();
    for (idx, binding) in spec.bindings.iter().enumerate() {
        if !binding.enabled {
            continue;
        }
        let bank_visible = binding.is_pinned || binding.bank_index == context.active_bank;
        if !bank_visible {
            continue;
        }
        if let Some(ref required_tag) = binding.context_tag
            && context.focused_context_tag.as_deref() != Some(required_tag.as_str())
        {
            continue;
        }
        eligible.push((idx, binding));
    }

    let mut by_source: BTreeMap<String, Vec<(usize, &ControlBindingSpec)>> = BTreeMap::new();
    for item in &eligible {
        by_source
            .entry(item.1.source.canonical_key())
            .or_default()
            .push(*item);
    }

    let mut conflicts: Vec<ConflictRecord> = Vec::new();
    let mut suppressed: BTreeSet<String> = BTreeSet::new();

    for (source_key, group) in &by_source {
        if group.len() <= 1 {
            continue;
        }
        let mut ranked = group.clone();
        ranked.sort_by(|a, b| {
            let sa = arbitration_score(a.1, a.0, context, rule);
            let sb = arbitration_score(b.1, b.0, context, rule);
            sb.cmp(&sa)
        });
        let winner = ranked[0].1;
        let mut ids: Vec<String> = group.iter().map(|(_, b)| b.binding_id.clone()).collect();
        ids.sort();
        for loser in ranked.iter().skip(1) {
            suppressed.insert(loser.1.binding_id.clone());
        }
        conflicts.push(ConflictRecord {
            conflict_kind: ConflictKind::DuplicateHardwareSource,
            severity: ConflictSeverity::Blocking,
            resource_key: source_key.clone(),
            binding_ids: ids,
            winner_id: winner.binding_id.clone(),
        });
    }

    let mut by_target: BTreeMap<String, Vec<(usize, &ControlBindingSpec)>> = BTreeMap::new();
    for item in &eligible {
        if suppressed.contains(&item.1.binding_id) {
            continue;
        }
        by_target
            .entry(item.1.target.canonical_key())
            .or_default()
            .push(*item);
    }

    for (target_key, group) in &by_target {
        if group.len() <= 1 {
            continue;
        }
        let mut ranked = group.clone();
        ranked.sort_by(|a, b| {
            let sa = arbitration_score(a.1, a.0, context, rule);
            let sb = arbitration_score(b.1, b.0, context, rule);
            sb.cmp(&sa)
        });
        let winner = ranked[0].1;
        let mut ids: Vec<String> = group.iter().map(|(_, b)| b.binding_id.clone()).collect();
        ids.sort();
        for loser in ranked.iter().skip(1) {
            suppressed.insert(loser.1.binding_id.clone());
        }
        conflicts.push(ConflictRecord {
            conflict_kind: ConflictKind::DuplicateTargetParam,
            severity: ConflictSeverity::Warning,
            resource_key: target_key.clone(),
            binding_ids: ids,
            winner_id: winner.binding_id.clone(),
        });
    }

    let mut active_bindings: Vec<ControlBindingSpec> = eligible
        .into_iter()
        .filter(|(_, b)| !suppressed.contains(&b.binding_id))
        .map(|(_, b)| b.clone())
        .collect();
    active_bindings.sort_by(|a, b| a.binding_id.cmp(&b.binding_id));

    let suppressed_ids: Vec<String> = suppressed.into_iter().collect();

    Ok(ArbitrationReport {
        active_bindings,
        suppressed_ids,
        conflicts,
    })
}

pub fn decode_relative_twos_complement(raw_byte: u8) -> i8 {
    let masked = raw_byte & 0x7f;
    if masked == 0 || masked == 64 {
        return 0;
    }
    if masked < 64 {
        i8::try_from(masked).unwrap_or(0)
    } else {
        let signed = i16::from(masked) - 128;
        i8::try_from(signed).unwrap_or(0)
    }
}

pub fn apply_curve(input_norm: f64, curve: MappingCurve) -> f64 {
    let u = sanitize_unit_norm(input_norm, 0.0);
    let shaped = match curve {
        MappingCurve::Linear => u,
        MappingCurve::Logarithmic => {
            let k = 9.0_f64;
            ((1.0 + k * u).ln()) / (1.0 + k).ln()
        }
        MappingCurve::Exponential { tension } => {
            let safe_t = if tension.is_finite() {
                tension.clamp(0.05, 20.0)
            } else {
                1.0
            };
            u.powf(safe_t)
        }
        MappingCurve::SCurve => u * u * (3.0 - 2.0 * u),
        MappingCurve::Bipolar => {
            let centered = u * 2.0 - 1.0;
            let shaped_signed = centered.abs().powf(1.5).copysign(centered);
            (shaped_signed + 1.0) * 0.5
        }
        MappingCurve::Stepped { levels } => {
            let denom = f64::from(levels.max(2) - 1);
            (u * denom).round() / denom
        }
    };
    sanitize_unit_norm(shaped, u)
}

pub fn map_to_target_range(input_norm: f64, curve: MappingCurve, target: &TargetParamRef) -> f64 {
    let curved = apply_curve(input_norm, curve);
    let lo = sanitize_unit_norm(target.min_norm, 0.0);
    let hi = sanitize_unit_norm(target.max_norm, 1.0);
    let mapped = lo + (hi - lo) * curved;
    sanitize_unit_norm(mapped, lo)
}

pub fn evaluate_control_input(
    binding: &ControlBindingSpec,
    state: ControlRuntimeState,
    raw_value: f64,
    relative_byte: Option<u8>,
) -> Result<ControlEvalOutput, MappingError> {
    validate_binding(binding)?;
    let host_prev = sanitize_unit_norm(state.last_output_norm, 0.0);

    if binding.element_kind.is_momentary_switch() {
        let level = sanitize_unit_norm(raw_value, if state.switch_engaged { 1.0 } else { 0.0 });
        let next_engaged = if state.switch_engaged {
            level > binding.deadband.button_release_threshold
        } else {
            level >= binding.deadband.button_press_threshold
        };
        let target_norm = if next_engaged {
            sanitize_unit_norm(binding.target.max_norm, 1.0)
        } else {
            sanitize_unit_norm(binding.target.min_norm, 0.0)
        };
        let changed = next_engaged != state.switch_engaged;
        let next_state = ControlRuntimeState {
            latched: true,
            last_output_norm: if changed { target_norm } else { host_prev },
            last_hardware_norm: Some(level),
            switch_engaged: next_engaged,
        };
        return Ok(ControlEvalOutput {
            next_state,
            output_norm: next_state.last_output_norm,
            applied: changed,
            pickup_acquired: false,
        });
    }

    let mut next_state = state;
    let mut pickup_acquired = false;
    let candidate_norm = match binding.value_mode {
        ValueMode::Absolute => {
            next_state.latched = true;
            sanitize_unit_norm(raw_value, host_prev)
        }
        ValueMode::RelativeTwosComplement { step_scale } => {
            next_state.latched = true;
            let delta_steps = relative_byte
                .map(decode_relative_twos_complement)
                .unwrap_or(0);
            let next_val = host_prev + f64::from(delta_steps) * step_scale;
            sanitize_unit_norm(next_val, host_prev)
        }
        ValueMode::PickupLatch { pickup_window } => {
            let hw = sanitize_unit_norm(raw_value, host_prev);
            let prev_hw = state.last_hardware_norm;
            let inside_window = (hw - host_prev).abs() <= pickup_window + EPSILON_NORM;
            let crossed = prev_hw
                .map(|p| (p - host_prev) * (hw - host_prev) <= 0.0)
                .unwrap_or(false);
            if !state.latched && (inside_window || crossed) {
                next_state.latched = true;
                pickup_acquired = true;
            }
            next_state.last_hardware_norm = Some(hw);
            if !next_state.latched {
                return Ok(ControlEvalOutput {
                    next_state,
                    output_norm: host_prev,
                    applied: false,
                    pickup_acquired: false,
                });
            }
            hw
        }
    };

    let mut conditioned = candidate_norm;
    if let Some(detent) = binding.deadband.center_detent_norm
        && (conditioned - detent).abs() <= binding.deadband.deadband_norm + EPSILON_NORM
    {
        conditioned = detent;
    }

    let mapped = map_to_target_range(conditioned, binding.curve, &binding.target);
    let delta = (mapped - host_prev).abs();
    let threshold = if binding.deadband.deadband_norm > 0.0 {
        binding.deadband.hysteresis_norm
    } else {
        0.0
    };
    let is_edge = mapped <= EPSILON_NORM || mapped >= 1.0 - EPSILON_NORM;
    if delta < threshold && !is_edge && !pickup_acquired {
        next_state.last_hardware_norm = Some(candidate_norm);
        return Ok(ControlEvalOutput {
            next_state,
            output_norm: host_prev,
            applied: false,
            pickup_acquired: false,
        });
    }

    next_state.last_output_norm = mapped;
    next_state.last_hardware_norm = Some(candidate_norm);
    Ok(ControlEvalOutput {
        next_state,
        output_norm: mapped,
        applied: true,
        pickup_acquired,
    })
}

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn format_export_payload(
    schema_version: u16,
    surface_id: &str,
    active_bank: u16,
    bindings_by_id: &BTreeMap<String, ExportedBindingRow>,
) -> String {
    let mut lines = Vec::with_capacity(bindings_by_id.len() + 1);
    lines.push(format!(
        "v={schema_version};surface={surface_id};bank={active_bank}"
    ));
    for row in bindings_by_id.values() {
        lines.push(format!(
            "id={}|bank={}|pin={}|kind={}|src={}|dst={}|min={:.6}|max={:.6}|mode={}|curve={}|db={:.6}|hys={:.6}|prio={}|ctx={}",
            row.binding_id,
            row.bank_index,
            u8::from(row.is_pinned),
            row.element_kind,
            row.source_key,
            row.target_key,
            row.min_norm,
            row.max_norm,
            row.value_mode,
            row.curve,
            row.deadband_norm,
            row.hysteresis_norm,
            row.priority_hint,
            row.context_tag
        ));
    }
    lines.join("\n")
}

pub fn export_deterministic_map(
    spec: &SurfaceMappingSpec,
    context: &FocusContext,
    rule: ArbitrationRule,
) -> Result<DeterministicMappingExport, MappingError> {
    let report = arbitrate_mappings(spec, context, rule)?;
    let mut bindings_by_id = BTreeMap::new();
    let mut source_index: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut target_index: BTreeMap<String, Vec<String>> = BTreeMap::new();

    for binding in &report.active_bindings {
        let source_key = binding.source.canonical_key();
        let target_key = binding.target.canonical_key();
        source_index
            .entry(source_key.clone())
            .or_default()
            .push(binding.binding_id.clone());
        target_index
            .entry(target_key.clone())
            .or_default()
            .push(binding.binding_id.clone());
        bindings_by_id.insert(
            binding.binding_id.clone(),
            ExportedBindingRow {
                binding_id: binding.binding_id.clone(),
                bank_index: binding.bank_index,
                is_pinned: binding.is_pinned,
                element_kind: binding.element_kind.as_code(),
                source_key,
                target_key,
                min_norm: sanitize_unit_norm(binding.target.min_norm, 0.0),
                max_norm: sanitize_unit_norm(binding.target.max_norm, 1.0),
                value_mode: binding.value_mode.canonical_code(),
                curve: binding.curve.canonical_code(),
                deadband_norm: binding.deadband.deadband_norm,
                hysteresis_norm: binding.deadband.hysteresis_norm,
                priority_hint: binding.priority_hint,
                context_tag: binding.context_tag.clone().unwrap_or_default(),
            },
        );
    }

    for ids in source_index.values_mut() {
        ids.sort();
    }
    for ids in target_index.values_mut() {
        ids.sort();
    }

    let canonical_payload = format_export_payload(
        spec.schema_version,
        &spec.surface_id,
        context.active_bank,
        &bindings_by_id,
    );
    let fnv1a_64_value = fnv1a_64(canonical_payload.as_bytes());
    let fnv1a_64_hex = format!("{fnv1a_64_value:016x}");

    Ok(DeterministicMappingExport {
        schema_version: spec.schema_version,
        surface_id: spec.surface_id.clone(),
        active_bank: context.active_bank,
        bindings_by_id,
        source_index,
        target_index,
        canonical_payload,
        fnv1a_64_value,
        fnv1a_64_hex,
    })
}

pub fn verify_export_digest(export: &DeterministicMappingExport) -> Result<(), MappingError> {
    let recomputed_payload = format_export_payload(
        export.schema_version,
        &export.surface_id,
        export.active_bank,
        &export.bindings_by_id,
    );
    let recomputed_hash = fnv1a_64(recomputed_payload.as_bytes());
    let recomputed_hex = format!("{recomputed_hash:016x}");
    if recomputed_payload != export.canonical_payload
        || recomputed_hash != export.fnv1a_64_value
        || recomputed_hex != export.fnv1a_64_hex
    {
        return Err(MappingError::DigestMismatch {
            expected: export.fnv1a_64_hex.clone(),
            actual: recomputed_hex,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
