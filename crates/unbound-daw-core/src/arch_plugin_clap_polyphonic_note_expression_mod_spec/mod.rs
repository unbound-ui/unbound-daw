use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const BIT_MODULATABLE: u32 = 1 << 0;
const BIT_MODULATABLE_PER_NOTE_ID: u32 = 1 << 1;
const BIT_MODULATABLE_PER_KEY: u32 = 1 << 2;
const BIT_MODULATABLE_PER_CHANNEL: u32 = 1 << 3;
const BIT_MODULATABLE_PER_PORT: u32 = 1 << 4;
const BIT_AUTOMATABLE: u32 = 1 << 5;
const BIT_AUTOMATABLE_PER_NOTE_ID: u32 = 1 << 6;
const BIT_AUTOMATABLE_PER_KEY: u32 = 1 << 7;
const BIT_AUTOMATABLE_PER_CHANNEL: u32 = 1 << 8;
const BIT_AUTOMATABLE_PER_PORT: u32 = 1 << 9;
const BIT_EXPR_VOLUME: u32 = 1 << 10;
const BIT_EXPR_PAN: u32 = 1 << 11;
const BIT_EXPR_TUNING: u32 = 1 << 12;
const BIT_EXPR_VIBRATO: u32 = 1 << 13;
const BIT_EXPR_EXPRESSION: u32 = 1 << 14;
const BIT_EXPR_BRIGHTNESS: u32 = 1 << 15;
const BIT_EXPR_PRESSURE: u32 = 1 << 16;
const BIT_NON_DESTRUCTIVE_OFFSET: u32 = 1 << 17;
const BIT_NOTE_END_AUTO_CLEANUP: u32 = 1 << 18;

const KNOWN_CAPABILITY_MASK: u32 = BIT_MODULATABLE
    | BIT_MODULATABLE_PER_NOTE_ID
    | BIT_MODULATABLE_PER_KEY
    | BIT_MODULATABLE_PER_CHANNEL
    | BIT_MODULATABLE_PER_PORT
    | BIT_AUTOMATABLE
    | BIT_AUTOMATABLE_PER_NOTE_ID
    | BIT_AUTOMATABLE_PER_KEY
    | BIT_AUTOMATABLE_PER_CHANNEL
    | BIT_AUTOMATABLE_PER_PORT
    | BIT_EXPR_VOLUME
    | BIT_EXPR_PAN
    | BIT_EXPR_TUNING
    | BIT_EXPR_VIBRATO
    | BIT_EXPR_EXPRESSION
    | BIT_EXPR_BRIGHTNESS
    | BIT_EXPR_PRESSURE
    | BIT_NON_DESTRUCTIVE_OFFSET
    | BIT_NOTE_END_AUTO_CLEANUP;

const WILDCARD_I16: i16 = -1;
const WILDCARD_I32: i32 = -1;
const MAX_CHANNEL: i16 = 15;
const MAX_KEY: i16 = 127;

#[derive(Debug, Clone, PartialEq)]
pub enum ClapPolyModError {
    InvalidCapabilityMask {
        mask: u32,
    },
    InvalidNoteAddress {
        port_index: i16,
        channel: i16,
        key: i16,
        note_id: i32,
    },
    NonFiniteValue {
        field: &'static str,
    },
    InvalidVelocity {
        velocity: f64,
    },
    InvalidParameterRange {
        param_id: u32,
        min_value: f64,
        max_value: f64,
        default_value: f64,
    },
    ParameterNotFound {
        param_id: u32,
    },
    DuplicateParameter {
        param_id: u32,
    },
    VoiceAlreadyActive {
        note_id: i32,
    },
    VoiceNotFound {
        note_id: i32,
    },
    VoiceCapacityExceeded {
        max_voices: usize,
    },
    InvalidVoiceCapacity {
        max_voices: usize,
    },
    ModulationNotNegotiated {
        param_id: u32,
        required_bits: u32,
        negotiated_bits: u32,
    },
    ExpressionNotNegotiated {
        expression: ClapNoteExpressionKind,
        required_bit: u32,
        negotiated_bits: u32,
    },
    WildcardNotAllowedForNoteOn,
    InvalidExpressionValue {
        expression: ClapNoteExpressionKind,
        value: f64,
    },
}

impl fmt::Display for ClapPolyModError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidCapabilityMask { mask } => {
                write!(f, "宿主或插件能力位掩码包含未定义保留位：0x{mask:08X}")
            }
            Self::InvalidNoteAddress {
                port_index,
                channel,
                key,
                note_id,
            } => write!(
                f,
                "音符四元组定位越界：端口={port_index}，通道={channel}，键号={key}，音符编号={note_id}"
            ),
            Self::NonFiniteValue { field } => {
                write!(f, "参数字段「{field}」包含非有限浮点数")
            }
            Self::InvalidVelocity { velocity } => {
                write!(f, "音符力度超出合法范围 [0.0, 1.0]：{velocity}")
            }
            Self::InvalidParameterRange {
                param_id,
                min_value,
                max_value,
                default_value,
            } => write!(
                f,
                "参数 {param_id} 取值范围无效：最小值={min_value}，最大值={max_value}，默认值={default_value}"
            ),
            Self::ParameterNotFound { param_id } => {
                write!(f, "未找到已注册的参数编号：{param_id}")
            }
            Self::DuplicateParameter { param_id } => {
                write!(f, "参数编号重复注册：{param_id}")
            }
            Self::VoiceAlreadyActive { note_id } => {
                write!(f, "复音通道已存在活动音符编号：{note_id}")
            }
            Self::VoiceNotFound { note_id } => {
                write!(f, "未找到活动复音通道对应的音符编号：{note_id}")
            }
            Self::VoiceCapacityExceeded { max_voices } => {
                write!(f, "复音通道数量已达上限 {max_voices}，无法分配新音符")
            }
            Self::InvalidVoiceCapacity { max_voices } => {
                write!(f, "复音通道容量必须大于零，当前值：{max_voices}")
            }
            Self::ModulationNotNegotiated {
                param_id,
                required_bits,
                negotiated_bits,
            } => write!(
                f,
                "参数 {param_id} 调制能力协商未通过：需要位掩码 0x{required_bits:08X}，当前协商掩码 0x{negotiated_bits:08X}"
            ),
            Self::ExpressionNotNegotiated {
                expression,
                required_bit,
                negotiated_bits,
            } => write!(
                f,
                "音符表情「{}」协商未通过：需要位掩码 0x{required_bit:08X}，当前协商掩码 0x{negotiated_bits:08X}",
                expression.label_zh()
            ),
            Self::WildcardNotAllowedForNoteOn => {
                write!(f, "音符触发事件必须提供完整的具体四元组，禁止使用通配符")
            }
            Self::InvalidExpressionValue { expression, value } => {
                write!(f, "音符表情「{}」数值越界：{value}", expression.label_zh())
            }
        }
    }
}

impl Error for ClapPolyModError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClapNoteExpressionKind {
    Volume,
    Pan,
    Tuning,
    Vibrato,
    Expression,
    Brightness,
    Pressure,
}

impl ClapNoteExpressionKind {
    pub fn capability_bit(self) -> u32 {
        match self {
            Self::Volume => BIT_EXPR_VOLUME,
            Self::Pan => BIT_EXPR_PAN,
            Self::Tuning => BIT_EXPR_TUNING,
            Self::Vibrato => BIT_EXPR_VIBRATO,
            Self::Expression => BIT_EXPR_EXPRESSION,
            Self::Brightness => BIT_EXPR_BRIGHTNESS,
            Self::Pressure => BIT_EXPR_PRESSURE,
        }
    }

    pub fn valid_range(self) -> (f64, f64) {
        match self {
            Self::Volume => (0.0, 4.0),
            Self::Pan => (0.0, 1.0),
            Self::Tuning => (-120.0, 120.0),
            Self::Vibrato | Self::Expression | Self::Brightness | Self::Pressure => (0.0, 1.0),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Volume => "音量",
            Self::Pan => "声像",
            Self::Tuning => "微调音高",
            Self::Vibrato => "颤音",
            Self::Expression => "表情力度",
            Self::Brightness => "明亮度",
            Self::Pressure => "触后压力",
        }
    }

    pub fn all_kinds() -> [Self; 7] {
        [
            Self::Volume,
            Self::Pan,
            Self::Tuning,
            Self::Vibrato,
            Self::Expression,
            Self::Brightness,
            Self::Pressure,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClapAddressingScope {
    Global,
    PerPort,
    PerChannel,
    PerKey,
    PerNoteId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ClapCapabilityMask(u32);

impl ClapCapabilityMask {
    pub fn new(bits: u32) -> Result<Self, ClapPolyModError> {
        if bits & !KNOWN_CAPABILITY_MASK != 0 {
            return Err(ClapPolyModError::InvalidCapabilityMask { mask: bits });
        }
        Ok(Self(bits))
    }

    pub fn empty() -> Self {
        Self(0)
    }

    pub fn full_standard() -> Self {
        Self(KNOWN_CAPABILITY_MASK)
    }

    pub fn modulatable() -> Self {
        Self(BIT_MODULATABLE)
    }

    pub fn modulatable_per_note_id() -> Self {
        Self(BIT_MODULATABLE_PER_NOTE_ID)
    }

    pub fn modulatable_per_key() -> Self {
        Self(BIT_MODULATABLE_PER_KEY)
    }

    pub fn modulatable_per_channel() -> Self {
        Self(BIT_MODULATABLE_PER_CHANNEL)
    }

    pub fn modulatable_per_port() -> Self {
        Self(BIT_MODULATABLE_PER_PORT)
    }

    pub fn automatable() -> Self {
        Self(BIT_AUTOMATABLE)
    }

    pub fn automatable_per_note_id() -> Self {
        Self(BIT_AUTOMATABLE_PER_NOTE_ID)
    }

    pub fn automatable_per_key() -> Self {
        Self(BIT_AUTOMATABLE_PER_KEY)
    }

    pub fn automatable_per_channel() -> Self {
        Self(BIT_AUTOMATABLE_PER_CHANNEL)
    }

    pub fn automatable_per_port() -> Self {
        Self(BIT_AUTOMATABLE_PER_PORT)
    }

    pub fn non_destructive_offset() -> Self {
        Self(BIT_NON_DESTRUCTIVE_OFFSET)
    }

    pub fn note_end_auto_cleanup() -> Self {
        Self(BIT_NOTE_END_AUTO_CLEANUP)
    }

    pub fn expression_bit(kind: ClapNoteExpressionKind) -> Self {
        Self(kind.capability_bit())
    }

    pub fn bits(self) -> u32 {
        self.0
    }

    pub fn contains(self, required: Self) -> bool {
        (self.0 & required.0) == required.0
    }

    pub fn intersect(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }

    pub fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub fn supports_address_modulation(self, address: &ClapNoteAddress) -> bool {
        let required = address.required_modulation_bits();
        (self.0 & required) == required
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapabilityNegotiationReport {
    pub host_mask: ClapCapabilityMask,
    pub plugin_mask: ClapCapabilityMask,
    pub negotiated_mask: ClapCapabilityMask,
    pub host_only_bits: u32,
    pub plugin_only_bits: u32,
    pub supported_mod_scopes: BTreeSet<ClapAddressingScope>,
    pub supported_expressions: BTreeSet<ClapNoteExpressionKind>,
    pub non_destructive_active: bool,
    pub note_end_cleanup_active: bool,
}

pub struct ClapCapabilityNegotiator;

impl ClapCapabilityNegotiator {
    pub fn negotiate(
        host_mask: ClapCapabilityMask,
        plugin_mask: ClapCapabilityMask,
    ) -> CapabilityNegotiationReport {
        let negotiated_mask = host_mask.intersect(plugin_mask);
        let host_only_bits = host_mask.bits() & !plugin_mask.bits();
        let plugin_only_bits = plugin_mask.bits() & !host_mask.bits();

        let mut supported_mod_scopes = BTreeSet::new();
        if negotiated_mask.contains(ClapCapabilityMask::modulatable()) {
            supported_mod_scopes.insert(ClapAddressingScope::Global);
            if negotiated_mask.contains(ClapCapabilityMask::modulatable_per_port()) {
                supported_mod_scopes.insert(ClapAddressingScope::PerPort);
            }
            if negotiated_mask.contains(ClapCapabilityMask::modulatable_per_channel()) {
                supported_mod_scopes.insert(ClapAddressingScope::PerChannel);
            }
            if negotiated_mask.contains(ClapCapabilityMask::modulatable_per_key()) {
                supported_mod_scopes.insert(ClapAddressingScope::PerKey);
            }
            if negotiated_mask.contains(ClapCapabilityMask::modulatable_per_note_id()) {
                supported_mod_scopes.insert(ClapAddressingScope::PerNoteId);
            }
        }

        let mut supported_expressions = BTreeSet::new();
        for kind in ClapNoteExpressionKind::all_kinds() {
            if negotiated_mask.contains(ClapCapabilityMask::expression_bit(kind)) {
                supported_expressions.insert(kind);
            }
        }

        let non_destructive_active =
            negotiated_mask.contains(ClapCapabilityMask::non_destructive_offset());
        let note_end_cleanup_active =
            negotiated_mask.contains(ClapCapabilityMask::note_end_auto_cleanup());

        CapabilityNegotiationReport {
            host_mask,
            plugin_mask,
            negotiated_mask,
            host_only_bits,
            plugin_only_bits,
            supported_mod_scopes,
            supported_expressions,
            non_destructive_active,
            note_end_cleanup_active,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClapNoteAddress {
    pub port_index: i16,
    pub channel: i16,
    pub key: i16,
    pub note_id: i32,
}

impl ClapNoteAddress {
    pub fn new(
        port_index: i16,
        channel: i16,
        key: i16,
        note_id: i32,
    ) -> Result<Self, ClapPolyModError> {
        let addr = Self {
            port_index,
            channel,
            key,
            note_id,
        };
        addr.validate()?;
        Ok(addr)
    }

    pub fn wildcard_all() -> Self {
        Self {
            port_index: WILDCARD_I16,
            channel: WILDCARD_I16,
            key: WILDCARD_I16,
            note_id: WILDCARD_I32,
        }
    }

    pub fn validate(&self) -> Result<(), ClapPolyModError> {
        let port_ok = self.port_index >= WILDCARD_I16;
        let channel_ok = self.channel >= WILDCARD_I16 && self.channel <= MAX_CHANNEL;
        let key_ok = self.key >= WILDCARD_I16 && self.key <= MAX_KEY;
        let note_ok = self.note_id >= WILDCARD_I32;
        if !port_ok || !channel_ok || !key_ok || !note_ok {
            return Err(ClapPolyModError::InvalidNoteAddress {
                port_index: self.port_index,
                channel: self.channel,
                key: self.key,
                note_id: self.note_id,
            });
        }
        Ok(())
    }

    pub fn is_concrete(&self) -> bool {
        self.port_index >= 0 && self.channel >= 0 && self.key >= 0 && self.note_id >= 0
    }

    pub fn is_global_wildcard(&self) -> bool {
        self.port_index == WILDCARD_I16
            && self.channel == WILDCARD_I16
            && self.key == WILDCARD_I16
            && self.note_id == WILDCARD_I32
    }

    pub fn matches(&self, target: &Self) -> bool {
        let port_match = self.port_index == WILDCARD_I16 || self.port_index == target.port_index;
        let channel_match = self.channel == WILDCARD_I16 || self.channel == target.channel;
        let key_match = self.key == WILDCARD_I16 || self.key == target.key;
        let note_match = self.note_id == WILDCARD_I32 || self.note_id == target.note_id;
        port_match && channel_match && key_match && note_match
    }

    pub fn specificity_score(&self) -> u8 {
        let mut score = 0u8;
        if self.port_index >= 0 {
            score += 1;
        }
        if self.channel >= 0 {
            score += 2;
        }
        if self.key >= 0 {
            score += 4;
        }
        if self.note_id >= 0 {
            score += 8;
        }
        score
    }

    pub fn addressing_scope(&self) -> ClapAddressingScope {
        if self.note_id >= 0 {
            ClapAddressingScope::PerNoteId
        } else if self.key >= 0 {
            ClapAddressingScope::PerKey
        } else if self.channel >= 0 {
            ClapAddressingScope::PerChannel
        } else if self.port_index >= 0 {
            ClapAddressingScope::PerPort
        } else {
            ClapAddressingScope::Global
        }
    }

    pub fn required_modulation_bits(&self) -> u32 {
        let mut bits = BIT_MODULATABLE;
        if self.port_index >= 0 {
            bits |= BIT_MODULATABLE_PER_PORT;
        }
        if self.channel >= 0 {
            bits |= BIT_MODULATABLE_PER_CHANNEL;
        }
        if self.key >= 0 {
            bits |= BIT_MODULATABLE_PER_KEY;
        }
        if self.note_id >= 0 {
            bits |= BIT_MODULATABLE_PER_NOTE_ID;
        }
        bits
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClapParameterSpec {
    pub param_id: u32,
    pub min_value: f64,
    pub max_value: f64,
    pub default_value: f64,
    pub stepped: bool,
    pub capability_mask: ClapCapabilityMask,
}

impl ClapParameterSpec {
    pub fn validate(&self) -> Result<(), ClapPolyModError> {
        if !self.min_value.is_finite() {
            return Err(ClapPolyModError::NonFiniteValue {
                field: "参数最小值",
            });
        }
        if !self.max_value.is_finite() {
            return Err(ClapPolyModError::NonFiniteValue {
                field: "参数最大值",
            });
        }
        if !self.default_value.is_finite() {
            return Err(ClapPolyModError::NonFiniteValue {
                field: "参数默认值",
            });
        }
        if self.min_value > self.max_value
            || self.default_value < self.min_value
            || self.default_value > self.max_value
        {
            return Err(ClapPolyModError::InvalidParameterRange {
                param_id: self.param_id,
                min_value: self.min_value,
                max_value: self.max_value,
                default_value: self.default_value,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClapParameterState {
    pub spec: ClapParameterSpec,
    pub global_base_value: f64,
    pub global_mod_offset: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EffectiveParameterEvaluation {
    pub param_id: u32,
    pub global_base_value: f64,
    pub global_mod_offset: f64,
    pub voice_mod_offset: f64,
    pub unclamped_value: f64,
    pub effective_value: f64,
    pub was_clamped: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceLifecycleState {
    Active,
    Releasing,
    Choked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceStealingPolicy {
    RejectWhenFull,
    StealOldestReleasingThenActive,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PolyphonicVoiceSlot {
    pub address: ClapNoteAddress,
    pub velocity: f64,
    pub state: VoiceLifecycleState,
    pub created_sample_offset: u64,
    pub mod_offsets: BTreeMap<u32, f64>,
    pub expressions: BTreeMap<ClapNoteExpressionKind, f64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteOnOutcome {
    pub allocated_note_id: i32,
    pub stolen_note_id: Option<i32>,
    pub stolen_mod_entries_cleared: usize,
    pub stolen_expression_entries_cleared: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModulationDispatchReport {
    pub param_id: u32,
    pub scope: ClapAddressingScope,
    pub specificity_score: u8,
    pub applied_global_offset: bool,
    pub matched_note_ids: Vec<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceCleanupReport {
    pub removed_note_ids: Vec<i32>,
    pub cleared_mod_entries: usize,
    pub cleared_expression_entries: usize,
}

#[derive(Debug, Clone)]
pub struct ClapPolyModRouter {
    negotiation: CapabilityNegotiationReport,
    max_voices: usize,
    stealing_policy: VoiceStealingPolicy,
    params: BTreeMap<u32, ClapParameterState>,
    voices: BTreeMap<i32, PolyphonicVoiceSlot>,
    total_cleaned_mod_entries: u64,
    total_cleaned_expression_entries: u64,
}

impl ClapPolyModRouter {
    pub fn new(
        host_mask: ClapCapabilityMask,
        plugin_mask: ClapCapabilityMask,
        max_voices: usize,
        stealing_policy: VoiceStealingPolicy,
    ) -> Result<Self, ClapPolyModError> {
        if max_voices == 0 {
            return Err(ClapPolyModError::InvalidVoiceCapacity { max_voices });
        }
        let negotiation = ClapCapabilityNegotiator::negotiate(host_mask, plugin_mask);
        Ok(Self {
            negotiation,
            max_voices,
            stealing_policy,
            params: BTreeMap::new(),
            voices: BTreeMap::new(),
            total_cleaned_mod_entries: 0,
            total_cleaned_expression_entries: 0,
        })
    }

    pub fn negotiation_report(&self) -> &CapabilityNegotiationReport {
        &self.negotiation
    }

    pub fn active_voice_count(&self) -> usize {
        self.voices.len()
    }

    pub fn total_cleaned_mod_entries(&self) -> u64 {
        self.total_cleaned_mod_entries
    }

    pub fn total_cleaned_expression_entries(&self) -> u64 {
        self.total_cleaned_expression_entries
    }

    pub fn voice_slot(&self, note_id: i32) -> Option<&PolyphonicVoiceSlot> {
        self.voices.get(&note_id)
    }

    pub fn parameter_state(&self, param_id: u32) -> Option<&ClapParameterState> {
        self.params.get(&param_id)
    }

    pub fn register_parameter(&mut self, spec: ClapParameterSpec) -> Result<(), ClapPolyModError> {
        spec.validate()?;
        if self.params.contains_key(&spec.param_id) {
            return Err(ClapPolyModError::DuplicateParameter {
                param_id: spec.param_id,
            });
        }
        let state = ClapParameterState {
            global_base_value: spec.default_value,
            global_mod_offset: 0.0,
            spec,
        };
        self.params.insert(state.spec.param_id, state);
        Ok(())
    }

    pub fn set_global_automation_base(
        &mut self,
        param_id: u32,
        base_value: f64,
    ) -> Result<f64, ClapPolyModError> {
        if !base_value.is_finite() {
            return Err(ClapPolyModError::NonFiniteValue {
                field: "全局自动化基值",
            });
        }
        let Some(state) = self.params.get_mut(&param_id) else {
            return Err(ClapPolyModError::ParameterNotFound { param_id });
        };
        let clamped = clamp_param_value(&state.spec, base_value).0;
        state.global_base_value = clamped;
        Ok(clamped)
    }

    pub fn handle_note_on(
        &mut self,
        address: ClapNoteAddress,
        velocity: f64,
        sample_offset: u64,
    ) -> Result<NoteOnOutcome, ClapPolyModError> {
        address.validate()?;
        if !address.is_concrete() {
            return Err(ClapPolyModError::WildcardNotAllowedForNoteOn);
        }
        if !velocity.is_finite() {
            return Err(ClapPolyModError::NonFiniteValue {
                field: "音符力度"
            });
        }
        if !(0.0..=1.0).contains(&velocity) {
            return Err(ClapPolyModError::InvalidVelocity { velocity });
        }
        if self.voices.contains_key(&address.note_id) {
            return Err(ClapPolyModError::VoiceAlreadyActive {
                note_id: address.note_id,
            });
        }

        let mut stolen_note_id = None;
        let mut stolen_mod_entries_cleared = 0usize;
        let mut stolen_expression_entries_cleared = 0usize;

        if self.voices.len() >= self.max_voices {
            match self.stealing_policy {
                VoiceStealingPolicy::RejectWhenFull => {
                    return Err(ClapPolyModError::VoiceCapacityExceeded {
                        max_voices: self.max_voices,
                    });
                }
                VoiceStealingPolicy::StealOldestReleasingThenActive => {
                    let victim_id = self.select_steal_victim();
                    if let Some(id) = victim_id
                        && let Some(removed) = self.voices.remove(&id)
                    {
                        stolen_mod_entries_cleared = removed.mod_offsets.len();
                        stolen_expression_entries_cleared = removed.expressions.len();
                        self.total_cleaned_mod_entries += stolen_mod_entries_cleared as u64;
                        self.total_cleaned_expression_entries +=
                            stolen_expression_entries_cleared as u64;
                        stolen_note_id = Some(id);
                    }
                }
            }
        }

        let slot = PolyphonicVoiceSlot {
            address,
            velocity,
            state: VoiceLifecycleState::Active,
            created_sample_offset: sample_offset,
            mod_offsets: BTreeMap::new(),
            expressions: BTreeMap::new(),
        };
        self.voices.insert(address.note_id, slot);

        Ok(NoteOnOutcome {
            allocated_note_id: address.note_id,
            stolen_note_id,
            stolen_mod_entries_cleared,
            stolen_expression_entries_cleared,
        })
    }

    pub fn handle_note_off(
        &mut self,
        selector: ClapNoteAddress,
    ) -> Result<Vec<i32>, ClapPolyModError> {
        selector.validate()?;
        let mut affected = Vec::new();
        for (&note_id, slot) in &mut self.voices {
            if selector.matches(&slot.address) && slot.state == VoiceLifecycleState::Active {
                slot.state = VoiceLifecycleState::Releasing;
                affected.push(note_id);
            }
        }
        Ok(affected)
    }

    pub fn handle_note_choke(
        &mut self,
        selector: ClapNoteAddress,
    ) -> Result<Vec<i32>, ClapPolyModError> {
        selector.validate()?;
        let mut affected = Vec::new();
        for (&note_id, slot) in &mut self.voices {
            if selector.matches(&slot.address) && slot.state != VoiceLifecycleState::Choked {
                slot.state = VoiceLifecycleState::Choked;
                affected.push(note_id);
            }
        }
        Ok(affected)
    }

    pub fn handle_note_end(
        &mut self,
        selector: ClapNoteAddress,
    ) -> Result<VoiceCleanupReport, ClapPolyModError> {
        selector.validate()?;
        let matching_ids: Vec<i32> = self
            .voices
            .iter()
            .filter_map(|(&note_id, slot)| {
                if selector.matches(&slot.address) {
                    Some(note_id)
                } else {
                    None
                }
            })
            .collect();

        let mut cleared_mod_entries = 0usize;
        let mut cleared_expression_entries = 0usize;
        for &note_id in &matching_ids {
            if let Some(removed) = self.voices.remove(&note_id) {
                cleared_mod_entries += removed.mod_offsets.len();
                cleared_expression_entries += removed.expressions.len();
            }
        }

        self.total_cleaned_mod_entries += cleared_mod_entries as u64;
        self.total_cleaned_expression_entries += cleared_expression_entries as u64;

        Ok(VoiceCleanupReport {
            removed_note_ids: matching_ids,
            cleared_mod_entries,
            cleared_expression_entries,
        })
    }

    pub fn flush_all_voices(&mut self) -> VoiceCleanupReport {
        let removed_note_ids: Vec<i32> = self.voices.keys().copied().collect();
        let mut cleared_mod_entries = 0usize;
        let mut cleared_expression_entries = 0usize;
        for slot in self.voices.values() {
            cleared_mod_entries += slot.mod_offsets.len();
            cleared_expression_entries += slot.expressions.len();
        }
        self.voices.clear();
        self.total_cleaned_mod_entries += cleared_mod_entries as u64;
        self.total_cleaned_expression_entries += cleared_expression_entries as u64;

        VoiceCleanupReport {
            removed_note_ids,
            cleared_mod_entries,
            cleared_expression_entries,
        }
    }

    pub fn match_voices(&self, selector: &ClapNoteAddress) -> Result<Vec<i32>, ClapPolyModError> {
        selector.validate()?;
        let matched = self
            .voices
            .iter()
            .filter_map(|(&note_id, slot)| {
                if selector.matches(&slot.address) {
                    Some(note_id)
                } else {
                    None
                }
            })
            .collect();
        Ok(matched)
    }

    pub fn apply_param_modulation(
        &mut self,
        param_id: u32,
        selector: ClapNoteAddress,
        offset: f64,
    ) -> Result<ModulationDispatchReport, ClapPolyModError> {
        selector.validate()?;
        if !offset.is_finite() {
            return Err(ClapPolyModError::NonFiniteValue {
                field: "参数调制偏移量",
            });
        }
        let Some(param_state) = self.params.get(&param_id) else {
            return Err(ClapPolyModError::ParameterNotFound { param_id });
        };

        let effective_param_mask = self
            .negotiation
            .negotiated_mask
            .intersect(param_state.spec.capability_mask);
        let required_bits = selector.required_modulation_bits();
        if (effective_param_mask.bits() & required_bits) != required_bits {
            return Err(ClapPolyModError::ModulationNotNegotiated {
                param_id,
                required_bits,
                negotiated_bits: effective_param_mask.bits(),
            });
        }

        let scope = selector.addressing_scope();
        let specificity_score = selector.specificity_score();

        if selector.is_global_wildcard() {
            if let Some(state) = self.params.get_mut(&param_id) {
                state.global_mod_offset = offset;
            }
            let matched_note_ids: Vec<i32> = self.voices.keys().copied().collect();
            return Ok(ModulationDispatchReport {
                param_id,
                scope,
                specificity_score,
                applied_global_offset: true,
                matched_note_ids,
            });
        }

        let mut matched_note_ids = Vec::new();
        for (&note_id, slot) in &mut self.voices {
            if selector.matches(&slot.address) {
                if offset == 0.0 {
                    slot.mod_offsets.remove(&param_id);
                } else {
                    slot.mod_offsets.insert(param_id, offset);
                }
                matched_note_ids.push(note_id);
            }
        }

        Ok(ModulationDispatchReport {
            param_id,
            scope,
            specificity_score,
            applied_global_offset: false,
            matched_note_ids,
        })
    }

    pub fn apply_note_expression(
        &mut self,
        expression: ClapNoteExpressionKind,
        selector: ClapNoteAddress,
        value: f64,
    ) -> Result<Vec<i32>, ClapPolyModError> {
        selector.validate()?;
        if !value.is_finite() {
            return Err(ClapPolyModError::NonFiniteValue {
                field: "音符表情数值",
            });
        }
        let (min_v, max_v) = expression.valid_range();
        if value < min_v || value > max_v {
            return Err(ClapPolyModError::InvalidExpressionValue { expression, value });
        }
        let required_bit = expression.capability_bit();
        let negotiated_bits = self.negotiation.negotiated_mask.bits();
        if (negotiated_bits & required_bit) != required_bit {
            return Err(ClapPolyModError::ExpressionNotNegotiated {
                expression,
                required_bit,
                negotiated_bits,
            });
        }

        let mut matched_note_ids = Vec::new();
        for (&note_id, slot) in &mut self.voices {
            if selector.matches(&slot.address) {
                slot.expressions.insert(expression, value);
                matched_note_ids.push(note_id);
            }
        }
        Ok(matched_note_ids)
    }

    pub fn evaluate_parameter_global(
        &self,
        param_id: u32,
    ) -> Result<EffectiveParameterEvaluation, ClapPolyModError> {
        let Some(state) = self.params.get(&param_id) else {
            return Err(ClapPolyModError::ParameterNotFound { param_id });
        };
        let unclamped_value = state.global_base_value + state.global_mod_offset;
        let (effective_value, was_clamped) = clamp_param_value(&state.spec, unclamped_value);
        Ok(EffectiveParameterEvaluation {
            param_id,
            global_base_value: state.global_base_value,
            global_mod_offset: state.global_mod_offset,
            voice_mod_offset: 0.0,
            unclamped_value,
            effective_value,
            was_clamped,
        })
    }

    pub fn evaluate_parameter_for_voice(
        &self,
        param_id: u32,
        note_id: i32,
    ) -> Result<EffectiveParameterEvaluation, ClapPolyModError> {
        let Some(state) = self.params.get(&param_id) else {
            return Err(ClapPolyModError::ParameterNotFound { param_id });
        };
        let Some(slot) = self.voices.get(&note_id) else {
            return Err(ClapPolyModError::VoiceNotFound { note_id });
        };
        let voice_mod_offset = match slot.mod_offsets.get(&param_id) {
            Some(&value) => value,
            None => 0.0,
        };
        let unclamped_value = state.global_base_value + state.global_mod_offset + voice_mod_offset;
        let (effective_value, was_clamped) = clamp_param_value(&state.spec, unclamped_value);
        Ok(EffectiveParameterEvaluation {
            param_id,
            global_base_value: state.global_base_value,
            global_mod_offset: state.global_mod_offset,
            voice_mod_offset,
            unclamped_value,
            effective_value,
            was_clamped,
        })
    }

    fn select_steal_victim(&self) -> Option<i32> {
        let mut best_choked: Option<(u64, i32)> = None;
        let mut best_releasing: Option<(u64, i32)> = None;
        let mut best_active: Option<(u64, i32)> = None;

        for (&note_id, slot) in &self.voices {
            let candidate = (slot.created_sample_offset, note_id);
            match slot.state {
                VoiceLifecycleState::Choked => {
                    if best_choked.is_none_or(|cur| candidate < cur) {
                        best_choked = Some(candidate);
                    }
                }
                VoiceLifecycleState::Releasing => {
                    if best_releasing.is_none_or(|cur| candidate < cur) {
                        best_releasing = Some(candidate);
                    }
                }
                VoiceLifecycleState::Active => {
                    if best_active.is_none_or(|cur| candidate < cur) {
                        best_active = Some(candidate);
                    }
                }
            }
        }

        best_choked
            .or(best_releasing)
            .or(best_active)
            .map(|(_, id)| id)
    }
}

fn clamp_param_value(spec: &ClapParameterSpec, raw_value: f64) -> (f64, bool) {
    let clamped = raw_value.clamp(spec.min_value, spec.max_value);
    let was_clamped = (clamped - raw_value).abs() > f64::EPSILON;
    if spec.stepped {
        let quantized = clamped.round().clamp(spec.min_value, spec.max_value);
        (quantized, was_clamped)
    } else {
        (clamped, was_clamped)
    }
}

#[cfg(test)]
mod tests;
