use std::collections::BTreeMap;
use std::error::Error;
use std::fmt::{Display, Formatter, Result as FmtResult, Write as FmtWrite};

#[cfg(test)]
mod tests;

pub const SCHEMA_VERSION: u32 = 1;
pub const MAX_BANKS: usize = 16;
pub const MAX_MAPPINGS_PER_BANK: usize = 128;
pub const MAX_TOTAL_MAPPINGS: usize = 512;
pub const MIDI_CHANNEL_MAX: u8 = 15;
pub const MIDI_DATA7_MAX: u8 = 127;
pub const MIDI_DATA14_MAX: u16 = 16_383;
pub const DEFAULT_PICKUP_WINDOW_PERMILLE: u16 = 20;
pub const MAX_PICKUP_WINDOW_PERMILLE: u16 = 500;
pub const DEFAULT_RELATIVE_STEP_PERMILLE: u16 = 10;
pub const MAX_RELATIVE_STEP_PERMILLE: u16 = 1000;
pub const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
pub const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MidiLearnError {
    EmptyControllerName,
    EmptyBankId,
    EmptyBankName,
    EmptyMappingId,
    EmptyTargetParamId,
    InvalidMidiChannel { channel: u8 },
    InvalidMidiData7 { label: &'static str, value: u8 },
    InvalidMidiData14 { label: &'static str, value: u16 },
    InvalidRange { field: &'static str },
    InvalidPickupWindow { window_permille: u16 },
    InvalidRelativeStep { step_permille: u16 },
    InvalidControlValue { detail: String },
    DuplicateBankId { bank_id: String },
    BankNotFound { bank_id: String },
    LastBankCannotBeRemoved,
    BankLimitExceeded { max: usize },
    DuplicateMappingId { mapping_id: String },
    MappingNotFound { mapping_id: String },
    BankMappingLimitExceeded { bank_id: String, max: usize },
    TotalMappingLimitExceeded { max: usize },
    LearnNotListening,
    ConflictRejected { detail: String },
    JsonParse { detail: String },
    SchemaVersionMismatch { expected: u32, found: u32 },
    ChecksumMismatch { expected: String, actual: String },
}

impl Display for MidiLearnError {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        match self {
            Self::EmptyControllerName => write!(f, "控制器名称不能为空"),
            Self::EmptyBankId => write!(f, "Bank 标识不能为空"),
            Self::EmptyBankName => write!(f, "Bank 名称不能为空"),
            Self::EmptyMappingId => write!(f, "映射标识不能为空"),
            Self::EmptyTargetParamId => write!(f, "目标参数标识不能为空"),
            Self::InvalidMidiChannel { channel } => {
                write!(f, "MIDI 通道 {channel} 超出有效范围 0..=15")
            }
            Self::InvalidMidiData7 { label, value } => {
                write!(f, "{label} 数值 {value} 超出 7 位 MIDI 范围 0..=127")
            }
            Self::InvalidMidiData14 { label, value } => {
                write!(f, "{label} 数值 {value} 超出 14 位 MIDI 范围 0..=16383")
            }
            Self::InvalidRange { field } => {
                write!(f, "字段 {field} 必须是有限数值且位于合法范围内")
            }
            Self::InvalidPickupWindow { window_permille } => {
                write!(
                    f,
                    "Pickup 捕获窗口千分比 {window_permille} 必须位于 1..=500"
                )
            }
            Self::InvalidRelativeStep { step_permille } => {
                write!(f, "Relative 步长千分比 {step_permille} 必须位于 1..=1000")
            }
            Self::InvalidControlValue { detail } => write!(f, "控制输入值无效：{detail}"),
            Self::DuplicateBankId { bank_id } => write!(f, "Bank 标识 \"{bank_id}\" 已存在"),
            Self::BankNotFound { bank_id } => write!(f, "未找到 Bank \"{bank_id}\""),
            Self::LastBankCannotBeRemoved => write!(f, "至少需要保留一个 Bank，无法删除最后一个"),
            Self::BankLimitExceeded { max } => write!(f, "Bank 数量超出上限 {max}"),
            Self::DuplicateMappingId { mapping_id } => {
                write!(f, "映射标识 \"{mapping_id}\" 已存在")
            }
            Self::MappingNotFound { mapping_id } => write!(f, "未找到映射 \"{mapping_id}\""),
            Self::BankMappingLimitExceeded { bank_id, max } => {
                write!(f, "Bank \"{bank_id}\" 映射数量超出上限 {max}")
            }
            Self::TotalMappingLimitExceeded { max } => write!(f, "映射总数超出上限 {max}"),
            Self::LearnNotListening => write!(f, "当前未处于 MIDI Learn 监听状态"),
            Self::ConflictRejected { detail } => write!(f, "检测到映射冲突：{detail}"),
            Self::JsonParse { detail } => write!(f, "JSON 解析失败：{detail}"),
            Self::SchemaVersionMismatch { expected, found } => {
                write!(f, "映射表架构版本不匹配：期望 {expected}，实际 {found}")
            }
            Self::ChecksumMismatch { expected, actual } => {
                write!(f, "FNV-1a 校验和不匹配：期望 {expected}，实际 {actual}")
            }
        }
    }
}

impl Error for MidiLearnError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MidiSource {
    Cc7 {
        channel: u8,
        cc: u8,
    },
    Cc14 {
        channel: u8,
        msb_cc: u8,
        lsb_cc: u8,
    },
    Nrpn14 {
        channel: u8,
        param_msb: u8,
        param_lsb: u8,
    },
    PitchBend14 {
        channel: u8,
    },
    Note {
        channel: u8,
        note: u8,
    },
}

impl MidiSource {
    pub fn validate(&self) -> Result<(), MidiLearnError> {
        let ch = self.channel();
        if ch > MIDI_CHANNEL_MAX {
            return Err(MidiLearnError::InvalidMidiChannel { channel: ch });
        }
        match *self {
            Self::Cc7 { cc, .. } => validate_data7("CC 编号", cc),
            Self::Cc14 { msb_cc, lsb_cc, .. } => {
                validate_data7("CC14 MSB 编号", msb_cc)?;
                validate_data7("CC14 LSB 编号", lsb_cc)?;
                if msb_cc == lsb_cc {
                    return Err(MidiLearnError::InvalidRange {
                        field: "cc14_msb_lsb_distinct",
                    });
                }
                Ok(())
            }
            Self::Nrpn14 {
                param_msb,
                param_lsb,
                ..
            } => {
                validate_data7("NRPN MSB 编号", param_msb)?;
                validate_data7("NRPN LSB 编号", param_lsb)
            }
            Self::PitchBend14 { .. } => Ok(()),
            Self::Note { note, .. } => validate_data7("音符编号", note),
        }
    }

    pub fn channel(&self) -> u8 {
        match *self {
            Self::Cc7 { channel, .. }
            | Self::Cc14 { channel, .. }
            | Self::Nrpn14 { channel, .. }
            | Self::PitchBend14 { channel }
            | Self::Note { channel, .. } => channel,
        }
    }

    pub fn kind_tag(&self) -> &'static str {
        match self {
            Self::Cc7 { .. } => "cc7",
            Self::Cc14 { .. } => "cc14",
            Self::Nrpn14 { .. } => "nrpn14",
            Self::PitchBend14 { .. } => "pitch_bend14",
            Self::Note { .. } => "note",
        }
    }

    pub fn overlaps_cc(&self, other: &Self) -> bool {
        if self.channel() != other.channel() {
            return false;
        }
        match (*self, *other) {
            (Self::Cc14 { msb_cc, lsb_cc, .. }, Self::Cc7 { cc, .. })
            | (Self::Cc7 { cc, .. }, Self::Cc14 { msb_cc, lsb_cc, .. }) => {
                cc == msb_cc || cc == lsb_cc
            }
            _ => false,
        }
    }

    pub fn canonical_key(&self) -> String {
        match *self {
            Self::Cc7 { channel, cc } => format!("cc7:{channel}:{cc}"),
            Self::Cc14 {
                channel,
                msb_cc,
                lsb_cc,
            } => format!("cc14:{channel}:{msb_cc}:{lsb_cc}"),
            Self::Nrpn14 {
                channel,
                param_msb,
                param_lsb,
            } => format!("nrpn14:{channel}:{param_msb}:{param_lsb}"),
            Self::PitchBend14 { channel } => format!("pitch_bend14:{channel}"),
            Self::Note { channel, note } => format!("note:{channel}:{note}"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiInputMessage {
    Cc7 {
        channel: u8,
        cc: u8,
        value: u8,
    },
    Cc14 {
        channel: u8,
        msb_cc: u8,
        lsb_cc: u8,
        value14: u16,
    },
    Nrpn14 {
        channel: u8,
        param_msb: u8,
        param_lsb: u8,
        value14: u16,
    },
    PitchBend14 {
        channel: u8,
        value14: u16,
    },
    Note {
        channel: u8,
        note: u8,
        velocity: u8,
    },
}

impl MidiInputMessage {
    pub fn source(&self) -> MidiSource {
        match *self {
            Self::Cc7 { channel, cc, .. } => MidiSource::Cc7 { channel, cc },
            Self::Cc14 {
                channel,
                msb_cc,
                lsb_cc,
                ..
            } => MidiSource::Cc14 {
                channel,
                msb_cc,
                lsb_cc,
            },
            Self::Nrpn14 {
                channel,
                param_msb,
                param_lsb,
                ..
            } => MidiSource::Nrpn14 {
                channel,
                param_msb,
                param_lsb,
            },
            Self::PitchBend14 { channel, .. } => MidiSource::PitchBend14 { channel },
            Self::Note { channel, note, .. } => MidiSource::Note { channel, note },
        }
    }

    pub fn validate(&self) -> Result<(), MidiLearnError> {
        self.source().validate()?;
        match *self {
            Self::Cc7 { value, .. } => validate_data7("CC 数值", value),
            Self::Cc14 { value14, .. } => validate_data14("CC14 数值", value14),
            Self::Nrpn14 { value14, .. } => validate_data14("NRPN 数值", value14),
            Self::PitchBend14 { value14, .. } => validate_data14("弯音数值", value14),
            Self::Note { velocity, .. } => validate_data7("音符力度", velocity),
        }
    }

    pub fn normalized_value(&self) -> Result<f64, MidiLearnError> {
        self.validate()?;
        let norm = match *self {
            Self::Cc7 { value, .. } => f64::from(value) / f64::from(MIDI_DATA7_MAX),
            Self::Cc14 { value14, .. }
            | Self::Nrpn14 { value14, .. }
            | Self::PitchBend14 { value14, .. } => f64::from(value14) / f64::from(MIDI_DATA14_MAX),
            Self::Note { velocity, .. } => f64::from(velocity) / f64::from(MIDI_DATA7_MAX),
        };
        Ok(clamp_unit(norm))
    }

    pub fn raw_data7(&self) -> Option<u8> {
        match *self {
            Self::Cc7 { value, .. } => Some(value),
            Self::Note { velocity, .. } => Some(velocity),
            Self::Cc14 { .. } | Self::Nrpn14 { .. } | Self::PitchBend14 { .. } => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RelativeEncoding {
    BinaryOffset64,
    TwosComplement,
    SignBit64,
}

impl RelativeEncoding {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::BinaryOffset64 => "binary_offset_64",
            Self::TwosComplement => "twos_complement",
            Self::SignBit64 => "sign_bit_64",
        }
    }

    pub fn parse(value: &str) -> Result<Self, MidiLearnError> {
        match value {
            "binary_offset_64" => Ok(Self::BinaryOffset64),
            "twos_complement" => Ok(Self::TwosComplement),
            "sign_bit_64" => Ok(Self::SignBit64),
            _ => Err(MidiLearnError::JsonParse {
                detail: format!("未知相对编码类型 \"{value}\""),
            }),
        }
    }

    pub fn decode_delta(self, raw_data7: u8) -> Result<i8, MidiLearnError> {
        validate_data7("相对编码数据", raw_data7)?;
        let delta = match self {
            Self::BinaryOffset64 => i16::from(raw_data7) - 64,
            Self::TwosComplement => {
                if raw_data7 < 64 {
                    i16::from(raw_data7)
                } else {
                    i16::from(raw_data7) - 128
                }
            }
            Self::SignBit64 => {
                let mag = i16::from(raw_data7 & 0x3F);
                if (raw_data7 & 0x40) != 0 { -mag } else { mag }
            }
        };
        Ok(delta.clamp(-64, 63) as i8)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TakeoverMode {
    Pickup {
        window_permille: u16,
    },
    Scaled,
    Relative {
        encoding: RelativeEncoding,
        step_permille: u16,
    },
}

impl TakeoverMode {
    pub fn default_pickup() -> Self {
        Self::Pickup {
            window_permille: DEFAULT_PICKUP_WINDOW_PERMILLE,
        }
    }

    pub fn default_relative(encoding: RelativeEncoding) -> Self {
        Self::Relative {
            encoding,
            step_permille: DEFAULT_RELATIVE_STEP_PERMILLE,
        }
    }

    pub fn validate(&self) -> Result<(), MidiLearnError> {
        match *self {
            Self::Pickup { window_permille } => {
                if window_permille == 0 || window_permille > MAX_PICKUP_WINDOW_PERMILLE {
                    return Err(MidiLearnError::InvalidPickupWindow { window_permille });
                }
                Ok(())
            }
            Self::Scaled => Ok(()),
            Self::Relative { step_permille, .. } => {
                if step_permille == 0 || step_permille > MAX_RELATIVE_STEP_PERMILLE {
                    return Err(MidiLearnError::InvalidRelativeStep { step_permille });
                }
                Ok(())
            }
        }
    }

    pub fn kind_tag(&self) -> &'static str {
        match self {
            Self::Pickup { .. } => "pickup",
            Self::Scaled => "scaled",
            Self::Relative { .. } => "relative",
        }
    }

    pub fn pickup_window(window_permille: u16) -> f64 {
        f64::from(window_permille) / 1000.0
    }

    pub fn relative_step(step_permille: u16) -> f64 {
        f64::from(step_permille) / 1000.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TakeoverInput {
    Absolute(f64),
    RelativeTick(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TakeoverState {
    pub latched: bool,
    pub last_hardware_norm: Option<f64>,
}

impl TakeoverState {
    pub fn new() -> Self {
        Self {
            latched: false,
            last_hardware_norm: None,
        }
    }

    pub fn reset(&mut self) {
        self.latched = false;
        self.last_hardware_norm = None;
    }

    pub fn apply(
        &mut self,
        mode: TakeoverMode,
        current_param_norm: f64,
        input: TakeoverInput,
    ) -> Result<f64, MidiLearnError> {
        mode.validate()?;
        if !current_param_norm.is_finite() {
            return Err(MidiLearnError::InvalidControlValue {
                detail: "当前参数值不是有限数值".to_string(),
            });
        }
        let current = clamp_unit(current_param_norm);
        match (mode, input) {
            (TakeoverMode::Pickup { window_permille }, TakeoverInput::Absolute(raw_hw)) => {
                let hw = require_finite_unit(raw_hw, "硬件归一化值")?;
                let window = TakeoverMode::pickup_window(window_permille);
                let prev = self.last_hardware_norm;
                self.last_hardware_norm = Some(hw);
                if self.latched {
                    return Ok(hw);
                }
                let crossed = match prev {
                    Some(p) => (p < current && hw >= current) || (p > current && hw <= current),
                    None => false,
                };
                if (hw - current).abs() <= window || crossed {
                    self.latched = true;
                    Ok(hw)
                } else {
                    Ok(current)
                }
            }
            (TakeoverMode::Scaled, TakeoverInput::Absolute(raw_hw)) => {
                let hw = require_finite_unit(raw_hw, "硬件归一化值")?;
                if self.latched {
                    self.last_hardware_norm = Some(hw);
                    return Ok(hw);
                }
                let Some(prev_hw) = self.last_hardware_norm else {
                    self.last_hardware_norm = Some(hw);
                    if (hw - current).abs() <= 1e-6 {
                        self.latched = true;
                        return Ok(hw);
                    }
                    return Ok(current);
                };
                self.last_hardware_norm = Some(hw);
                let hw_delta = hw - prev_hw;
                if hw_delta.abs() <= 1e-9 {
                    return Ok(current);
                }
                let target_delta = current - prev_hw;
                if hw_delta.signum() != target_delta.signum() {
                    return Ok(current);
                }
                let next = if hw_delta > 0.0 {
                    let rem_hw = 1.0 - prev_hw;
                    if rem_hw <= 1e-9 || hw >= 1.0 - 1e-9 {
                        self.latched = true;
                        hw
                    } else {
                        let ratio = (hw - prev_hw) / rem_hw;
                        current + ratio * (1.0 - current)
                    }
                } else {
                    let rem_hw = prev_hw;
                    if rem_hw <= 1e-9 || hw <= 1e-9 {
                        self.latched = true;
                        hw
                    } else {
                        let ratio = (prev_hw - hw) / rem_hw;
                        current - ratio * current
                    }
                };
                let clamped = clamp_unit(next);
                if (hw - clamped).abs() <= 1e-6 {
                    self.latched = true;
                    Ok(hw)
                } else {
                    Ok(clamped)
                }
            }
            (
                TakeoverMode::Relative {
                    encoding,
                    step_permille,
                },
                TakeoverInput::RelativeTick(raw_data7),
            ) => {
                let delta = encoding.decode_delta(raw_data7)?;
                let step = TakeoverMode::relative_step(step_permille);
                self.latched = true;
                Ok(clamp_unit(current + f64::from(delta) * step))
            }
            (TakeoverMode::Relative { .. }, TakeoverInput::Absolute(raw_hw)) => {
                let hw = require_finite_unit(raw_hw, "相对模式输入归一化值")?;
                let prev = self.last_hardware_norm;
                self.last_hardware_norm = Some(hw);
                self.latched = true;
                match prev {
                    Some(p) => Ok(clamp_unit(current + (hw - p))),
                    None => Ok(current),
                }
            }
            (
                TakeoverMode::Pickup { .. } | TakeoverMode::Scaled,
                TakeoverInput::RelativeTick(raw),
            ) => {
                let norm = f64::from(raw) / f64::from(MIDI_DATA7_MAX);
                self.apply(mode, current, TakeoverInput::Absolute(norm))
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MidiLearnMapping {
    pub id: String,
    pub bank_id: String,
    pub source: MidiSource,
    pub target_param_id: String,
    pub min_norm: f64,
    pub max_norm: f64,
    pub inverted: bool,
    pub takeover: TakeoverMode,
    pub enabled: bool,
}

impl MidiLearnMapping {
    pub fn validate(&self) -> Result<(), MidiLearnError> {
        if self.id.trim().is_empty() {
            return Err(MidiLearnError::EmptyMappingId);
        }
        if self.bank_id.trim().is_empty() {
            return Err(MidiLearnError::EmptyBankId);
        }
        if self.target_param_id.trim().is_empty() {
            return Err(MidiLearnError::EmptyTargetParamId);
        }
        self.source.validate()?;
        self.takeover.validate()?;
        if !self.min_norm.is_finite() || !(0.0..=1.0).contains(&self.min_norm) {
            return Err(MidiLearnError::InvalidRange { field: "min_norm" });
        }
        if !self.max_norm.is_finite() || !(0.0..=1.0).contains(&self.max_norm) {
            return Err(MidiLearnError::InvalidRange { field: "max_norm" });
        }
        if self.min_norm > self.max_norm {
            return Err(MidiLearnError::InvalidRange {
                field: "min_norm <= max_norm",
            });
        }
        Ok(())
    }

    pub fn project_value(&self, logical_norm: f64) -> Result<f64, MidiLearnError> {
        self.validate()?;
        let t = require_finite_unit(logical_norm, "逻辑归一化值")?;
        let shaped = if self.inverted { 1.0 - t } else { t };
        Ok(clamp_unit(
            self.min_norm + (self.max_norm - self.min_norm) * shaped,
        ))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MidiLearnBank {
    pub id: String,
    pub name: String,
    pub mappings: BTreeMap<String, MidiLearnMapping>,
}

impl MidiLearnBank {
    pub fn new(id: &str, name: &str) -> Result<Self, MidiLearnError> {
        if id.trim().is_empty() {
            return Err(MidiLearnError::EmptyBankId);
        }
        if name.trim().is_empty() {
            return Err(MidiLearnError::EmptyBankName);
        }
        Ok(Self {
            id: id.to_string(),
            name: name.to_string(),
            mappings: BTreeMap::new(),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConflictKind {
    DuplicateSource,
    DuplicateTarget,
    Cc14OverlapsCc7,
}

impl ConflictKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::DuplicateSource => "重复 MIDI 源",
            Self::DuplicateTarget => "重复目标参数",
            Self::Cc14OverlapsCc7 => "CC14 与 CC7 编号重叠",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MappingConflict {
    pub bank_id: String,
    pub kind: ConflictKind,
    pub first_mapping_id: String,
    pub second_mapping_id: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LearnState {
    Idle,
    Listening {
        bank_id: String,
        mapping_id: String,
        target_param_id: String,
        takeover: TakeoverMode,
    },
    Captured {
        mapping_id: String,
        source: MidiSource,
    },
    ConflictDetected {
        mapping_id: String,
        source: MidiSource,
        conflicts: Vec<MappingConflict>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiLearnSession {
    pub state: LearnState,
}

impl Default for MidiLearnSession {
    fn default() -> Self {
        Self::new()
    }
}

impl MidiLearnSession {
    pub fn new() -> Self {
        Self {
            state: LearnState::Idle,
        }
    }

    pub fn begin_listen(
        &mut self,
        table: &MidiLearnMappingTable,
        bank_id: &str,
        mapping_id: &str,
        target_param_id: &str,
        takeover: TakeoverMode,
    ) -> Result<(), MidiLearnError> {
        if !table.banks.contains_key(bank_id) {
            return Err(MidiLearnError::BankNotFound {
                bank_id: bank_id.to_string(),
            });
        }
        if mapping_id.trim().is_empty() {
            return Err(MidiLearnError::EmptyMappingId);
        }
        if target_param_id.trim().is_empty() {
            return Err(MidiLearnError::EmptyTargetParamId);
        }
        takeover.validate()?;
        self.state = LearnState::Listening {
            bank_id: bank_id.to_string(),
            mapping_id: mapping_id.to_string(),
            target_param_id: target_param_id.to_string(),
            takeover,
        };
        Ok(())
    }

    pub fn cancel(&mut self) {
        self.state = LearnState::Idle;
    }

    pub fn capture(
        &mut self,
        table: &mut MidiLearnMappingTable,
        message: &MidiInputMessage,
        reject_on_conflict: bool,
    ) -> Result<LearnState, MidiLearnError> {
        message.validate()?;
        let (bank_id, mapping_id, target_param_id, takeover) = match &self.state {
            LearnState::Listening {
                bank_id,
                mapping_id,
                target_param_id,
                takeover,
            } => (
                bank_id.clone(),
                mapping_id.clone(),
                target_param_id.clone(),
                *takeover,
            ),
            LearnState::Idle
            | LearnState::Captured { .. }
            | LearnState::ConflictDetected { .. } => {
                return Err(MidiLearnError::LearnNotListening);
            }
        };
        let source = message.source();
        let mapping = MidiLearnMapping {
            id: mapping_id.clone(),
            bank_id,
            source,
            target_param_id,
            min_norm: 0.0,
            max_norm: 1.0,
            inverted: false,
            takeover,
            enabled: true,
        };
        let conflicts = table.insert_mapping(mapping, reject_on_conflict)?;
        let next = if conflicts.is_empty() {
            LearnState::Captured { mapping_id, source }
        } else {
            LearnState::ConflictDetected {
                mapping_id,
                source,
                conflicts,
            }
        };
        self.state = next.clone();
        Ok(next)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MidiLearnMappingTable {
    pub schema_version: u32,
    pub controller_name: String,
    pub active_bank_id: String,
    pub banks: BTreeMap<String, MidiLearnBank>,
}

impl MidiLearnMappingTable {
    pub fn new(
        controller_name: &str,
        initial_bank_id: &str,
        initial_bank_name: &str,
    ) -> Result<Self, MidiLearnError> {
        if controller_name.trim().is_empty() {
            return Err(MidiLearnError::EmptyControllerName);
        }
        let bank = MidiLearnBank::new(initial_bank_id, initial_bank_name)?;
        let mut banks = BTreeMap::new();
        let active_bank_id = bank.id.clone();
        banks.insert(bank.id.clone(), bank);
        Ok(Self {
            schema_version: SCHEMA_VERSION,
            controller_name: controller_name.to_string(),
            active_bank_id,
            banks,
        })
    }

    pub fn add_bank(&mut self, bank_id: &str, bank_name: &str) -> Result<(), MidiLearnError> {
        if self.banks.len() >= MAX_BANKS {
            return Err(MidiLearnError::BankLimitExceeded { max: MAX_BANKS });
        }
        let bank = MidiLearnBank::new(bank_id, bank_name)?;
        if self.banks.contains_key(&bank.id) {
            return Err(MidiLearnError::DuplicateBankId { bank_id: bank.id });
        }
        self.banks.insert(bank.id.clone(), bank);
        Ok(())
    }

    pub fn remove_bank(&mut self, bank_id: &str) -> Result<MidiLearnBank, MidiLearnError> {
        if !self.banks.contains_key(bank_id) {
            return Err(MidiLearnError::BankNotFound {
                bank_id: bank_id.to_string(),
            });
        }
        if self.banks.len() <= 1 {
            return Err(MidiLearnError::LastBankCannotBeRemoved);
        }
        let removed = self
            .banks
            .remove(bank_id)
            .ok_or_else(|| MidiLearnError::BankNotFound {
                bank_id: bank_id.to_string(),
            })?;
        if self.active_bank_id == bank_id
            && let Some(first_key) = self.banks.keys().next()
        {
            self.active_bank_id = first_key.clone();
        }
        Ok(removed)
    }

    pub fn switch_bank(&mut self, bank_id: &str) -> Result<(), MidiLearnError> {
        if !self.banks.contains_key(bank_id) {
            return Err(MidiLearnError::BankNotFound {
                bank_id: bank_id.to_string(),
            });
        }
        self.active_bank_id = bank_id.to_string();
        Ok(())
    }

    pub fn cycle_bank(&mut self, forward: bool) -> Result<&str, MidiLearnError> {
        let keys: Vec<String> = self.banks.keys().cloned().collect();
        let Some(pos) = keys.iter().position(|k| k == &self.active_bank_id) else {
            return Err(MidiLearnError::BankNotFound {
                bank_id: self.active_bank_id.clone(),
            });
        };
        let next_pos = if forward {
            (pos + 1) % keys.len()
        } else if pos == 0 {
            keys.len() - 1
        } else {
            pos - 1
        };
        self.active_bank_id = keys[next_pos].clone();
        Ok(&self.active_bank_id)
    }

    pub fn active_bank(&self) -> Result<&MidiLearnBank, MidiLearnError> {
        self.banks
            .get(&self.active_bank_id)
            .ok_or_else(|| MidiLearnError::BankNotFound {
                bank_id: self.active_bank_id.clone(),
            })
    }

    pub fn total_mappings(&self) -> usize {
        self.banks.values().map(|b| b.mappings.len()).sum()
    }

    pub fn insert_mapping(
        &mut self,
        mapping: MidiLearnMapping,
        reject_on_conflict: bool,
    ) -> Result<Vec<MappingConflict>, MidiLearnError> {
        mapping.validate()?;
        if !self.banks.contains_key(&mapping.bank_id) {
            return Err(MidiLearnError::BankNotFound {
                bank_id: mapping.bank_id,
            });
        }
        if self.total_mappings() >= MAX_TOTAL_MAPPINGS {
            return Err(MidiLearnError::TotalMappingLimitExceeded {
                max: MAX_TOTAL_MAPPINGS,
            });
        }
        let bank =
            self.banks
                .get(&mapping.bank_id)
                .ok_or_else(|| MidiLearnError::BankNotFound {
                    bank_id: mapping.bank_id.clone(),
                })?;
        if bank.mappings.contains_key(&mapping.id) {
            return Err(MidiLearnError::DuplicateMappingId {
                mapping_id: mapping.id,
            });
        }
        if bank.mappings.len() >= MAX_MAPPINGS_PER_BANK {
            return Err(MidiLearnError::BankMappingLimitExceeded {
                bank_id: mapping.bank_id,
                max: MAX_MAPPINGS_PER_BANK,
            });
        }
        let conflicts = detect_conflicts_against_candidate(bank, &mapping);
        if reject_on_conflict && !conflicts.is_empty() {
            let summary = conflicts
                .iter()
                .map(|c| c.detail.as_str())
                .collect::<Vec<&str>>()
                .join("；");
            return Err(MidiLearnError::ConflictRejected { detail: summary });
        }
        let bank_mut =
            self.banks
                .get_mut(&mapping.bank_id)
                .ok_or_else(|| MidiLearnError::BankNotFound {
                    bank_id: mapping.bank_id.clone(),
                })?;
        bank_mut.mappings.insert(mapping.id.clone(), mapping);
        Ok(conflicts)
    }

    pub fn remove_mapping(
        &mut self,
        bank_id: &str,
        mapping_id: &str,
    ) -> Result<MidiLearnMapping, MidiLearnError> {
        let bank = self
            .banks
            .get_mut(bank_id)
            .ok_or_else(|| MidiLearnError::BankNotFound {
                bank_id: bank_id.to_string(),
            })?;
        bank.mappings
            .remove(mapping_id)
            .ok_or_else(|| MidiLearnError::MappingNotFound {
                mapping_id: mapping_id.to_string(),
            })
    }

    pub fn detect_bank_conflicts(
        &self,
        bank_id: &str,
    ) -> Result<Vec<MappingConflict>, MidiLearnError> {
        let bank = self
            .banks
            .get(bank_id)
            .ok_or_else(|| MidiLearnError::BankNotFound {
                bank_id: bank_id.to_string(),
            })?;
        Ok(detect_conflicts_in_bank(bank))
    }

    pub fn detect_all_conflicts(&self) -> Vec<MappingConflict> {
        let mut all = Vec::new();
        for bank in self.banks.values() {
            all.extend(detect_conflicts_in_bank(bank));
        }
        all
    }

    pub fn dispatch_message(
        &self,
        message: &MidiInputMessage,
        current_values: &BTreeMap<String, f64>,
        takeover_states: &mut BTreeMap<String, TakeoverState>,
    ) -> Result<Vec<(String, f64)>, MidiLearnError> {
        message.validate()?;
        let source = message.source();
        let bank = self.active_bank()?;
        let mut updates = Vec::new();
        for mapping in bank.mappings.values() {
            if !mapping.enabled || mapping.source != source {
                continue;
            }
            let current = current_values
                .get(&mapping.target_param_id)
                .copied()
                .unwrap_or(mapping.min_norm);
            let input = match mapping.takeover {
                TakeoverMode::Relative { .. } => {
                    if let Some(raw) = message.raw_data7() {
                        TakeoverInput::RelativeTick(raw)
                    } else {
                        TakeoverInput::Absolute(message.normalized_value()?)
                    }
                }
                TakeoverMode::Pickup { .. } | TakeoverMode::Scaled => {
                    TakeoverInput::Absolute(message.normalized_value()?)
                }
            };
            let state = takeover_states.entry(mapping.id.clone()).or_default();
            let logical = state.apply(mapping.takeover, current, input)?;
            let projected = mapping.project_value(logical)?;
            updates.push((mapping.target_param_id.clone(), projected));
        }
        Ok(updates)
    }

    pub fn payload_json_without_checksum(&self) -> String {
        let mut out = String::new();
        let _ = write!(out, "{{");
        let _ = write!(
            out,
            "\"active_bank_id\":{},",
            json_escape(&self.active_bank_id)
        );
        let _ = write!(out, "\"banks\":[");
        for (bank_idx, bank) in self.banks.values().enumerate() {
            if bank_idx > 0 {
                out.push(',');
            }
            let _ = write!(out, "{{\"id\":{},\"mappings\":[", json_escape(&bank.id));
            for (map_idx, mapping) in bank.mappings.values().enumerate() {
                if map_idx > 0 {
                    out.push(',');
                }
                write_mapping_json(&mut out, mapping);
            }
            let _ = write!(out, "],\"name\":{}}}", json_escape(&bank.name));
        }
        let _ = write!(
            out,
            "],\"controller_name\":{},\"schema_version\":{}}}",
            json_escape(&self.controller_name),
            self.schema_version
        );
        out
    }

    pub fn payload_checksum_fnv1a64(&self) -> u64 {
        fnv1a64(self.payload_json_without_checksum().as_bytes())
    }

    pub fn payload_checksum_hex(&self) -> String {
        format!("{:016x}", self.payload_checksum_fnv1a64())
    }

    pub fn canonical_json(&self) -> String {
        let payload = self.payload_json_without_checksum();
        let checksum = self.payload_checksum_hex();
        let mut out = String::with_capacity(payload.len() + 48);
        let trimmed = payload.strip_suffix('}').unwrap_or(&payload);
        let _ = write!(
            out,
            "{trimmed},\"checksum_fnv1a64\":{}}}",
            json_escape(&checksum)
        );
        out
    }

    pub fn from_json(json: &str) -> Result<Self, MidiLearnError> {
        let mut parser = JsonParser::new(json);
        let root = parser.parse_value()?;
        parser.skip_ws();
        if !parser.is_eof() {
            return Err(MidiLearnError::JsonParse {
                detail: "JSON 末尾存在多余字符".to_string(),
            });
        }
        let obj = root.as_object()?;
        let schema_version = require_u64(obj, "schema_version")? as u32;
        if schema_version != SCHEMA_VERSION {
            return Err(MidiLearnError::SchemaVersionMismatch {
                expected: SCHEMA_VERSION,
                found: schema_version,
            });
        }
        let controller_name = require_string(obj, "controller_name")?;
        let active_bank_id = require_string(obj, "active_bank_id")?;
        let checksum = require_string(obj, "checksum_fnv1a64")?;
        let banks_val = obj.get("banks").ok_or_else(|| MidiLearnError::JsonParse {
            detail: "缺少字段 \"banks\"".to_string(),
        })?;
        let banks_arr = banks_val.as_array()?;
        if banks_arr.is_empty() {
            return Err(MidiLearnError::JsonParse {
                detail: "banks 数组不能为空".to_string(),
            });
        }
        if banks_arr.len() > MAX_BANKS {
            return Err(MidiLearnError::BankLimitExceeded { max: MAX_BANKS });
        }

        let mut banks = BTreeMap::new();
        let mut total_count = 0usize;
        for bank_item in banks_arr {
            let bank_obj = bank_item.as_object()?;
            let id = require_string(bank_obj, "id")?;
            let name = require_string(bank_obj, "name")?;
            let mut bank = MidiLearnBank::new(&id, &name)?;
            if banks.contains_key(&bank.id) {
                return Err(MidiLearnError::DuplicateBankId { bank_id: bank.id });
            }
            let mappings_val =
                bank_obj
                    .get("mappings")
                    .ok_or_else(|| MidiLearnError::JsonParse {
                        detail: format!("Bank \"{id}\" 缺少字段 \"mappings\""),
                    })?;
            let mappings_arr = mappings_val.as_array()?;
            if mappings_arr.len() > MAX_MAPPINGS_PER_BANK {
                return Err(MidiLearnError::BankMappingLimitExceeded {
                    bank_id: id,
                    max: MAX_MAPPINGS_PER_BANK,
                });
            }
            for mapping_item in mappings_arr {
                total_count += 1;
                if total_count > MAX_TOTAL_MAPPINGS {
                    return Err(MidiLearnError::TotalMappingLimitExceeded {
                        max: MAX_TOTAL_MAPPINGS,
                    });
                }
                let mapping = parse_mapping_json(mapping_item, &bank.id)?;
                if bank.mappings.contains_key(&mapping.id) {
                    return Err(MidiLearnError::DuplicateMappingId {
                        mapping_id: mapping.id,
                    });
                }
                bank.mappings.insert(mapping.id.clone(), mapping);
            }
            banks.insert(bank.id.clone(), bank);
        }

        if controller_name.trim().is_empty() {
            return Err(MidiLearnError::EmptyControllerName);
        }
        if !banks.contains_key(&active_bank_id) {
            return Err(MidiLearnError::BankNotFound {
                bank_id: active_bank_id,
            });
        }

        let table = Self {
            schema_version,
            controller_name,
            active_bank_id,
            banks,
        };
        let actual_checksum = table.payload_checksum_hex();
        if actual_checksum != checksum {
            return Err(MidiLearnError::ChecksumMismatch {
                expected: checksum,
                actual: actual_checksum,
            });
        }
        Ok(table)
    }
}

pub fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn validate_data7(label: &'static str, value: u8) -> Result<(), MidiLearnError> {
    if value > MIDI_DATA7_MAX {
        return Err(MidiLearnError::InvalidMidiData7 { label, value });
    }
    Ok(())
}

fn validate_data14(label: &'static str, value: u16) -> Result<(), MidiLearnError> {
    if value > MIDI_DATA14_MAX {
        return Err(MidiLearnError::InvalidMidiData14 { label, value });
    }
    Ok(())
}

fn clamp_unit(value: f64) -> f64 {
    if !value.is_finite() {
        return 0.0;
    }
    value.clamp(0.0, 1.0)
}

fn require_finite_unit(value: f64, label: &str) -> Result<f64, MidiLearnError> {
    if !value.is_finite() {
        return Err(MidiLearnError::InvalidControlValue {
            detail: format!("{label} 不是有限数值"),
        });
    }
    Ok(value.clamp(0.0, 1.0))
}

fn pair_conflicts(
    bank_id: &str,
    a: &MidiLearnMapping,
    b: &MidiLearnMapping,
) -> Vec<MappingConflict> {
    if !a.enabled || !b.enabled {
        return Vec::new();
    }
    let mut conflicts = Vec::new();
    if a.source == b.source {
        conflicts.push(MappingConflict {
            bank_id: bank_id.to_string(),
            kind: ConflictKind::DuplicateSource,
            first_mapping_id: a.id.clone(),
            second_mapping_id: b.id.clone(),
            detail: format!(
                "映射 \"{}\" 与 \"{}\" 在 Bank \"{}\" 共享相同的 MIDI 源 {}",
                a.id,
                b.id,
                bank_id,
                a.source.canonical_key()
            ),
        });
    } else if a.source.overlaps_cc(&b.source) {
        conflicts.push(MappingConflict {
            bank_id: bank_id.to_string(),
            kind: ConflictKind::Cc14OverlapsCc7,
            first_mapping_id: a.id.clone(),
            second_mapping_id: b.id.clone(),
            detail: format!(
                "映射 \"{}\"（{}）与 \"{}\"（{}）在 Bank \"{}\" 存在 CC14/CC7 编号重叠",
                a.id,
                a.source.canonical_key(),
                b.id,
                b.source.canonical_key(),
                bank_id
            ),
        });
    }
    if a.target_param_id == b.target_param_id {
        conflicts.push(MappingConflict {
            bank_id: bank_id.to_string(),
            kind: ConflictKind::DuplicateTarget,
            first_mapping_id: a.id.clone(),
            second_mapping_id: b.id.clone(),
            detail: format!(
                "映射 \"{}\" 与 \"{}\" 在 Bank \"{}\" 同时绑定目标参数 \"{}\"",
                a.id, b.id, bank_id, a.target_param_id
            ),
        });
    }
    conflicts
}

fn detect_conflicts_in_bank(bank: &MidiLearnBank) -> Vec<MappingConflict> {
    let items: Vec<&MidiLearnMapping> = bank.mappings.values().collect();
    let mut conflicts = Vec::new();
    for i in 0..items.len() {
        for j in (i + 1)..items.len() {
            conflicts.extend(pair_conflicts(&bank.id, items[i], items[j]));
        }
    }
    conflicts
}

fn detect_conflicts_against_candidate(
    bank: &MidiLearnBank,
    candidate: &MidiLearnMapping,
) -> Vec<MappingConflict> {
    let mut conflicts = Vec::new();
    for existing in bank.mappings.values() {
        conflicts.extend(pair_conflicts(&bank.id, existing, candidate));
    }
    conflicts
}

fn format_norm_f64(value: f64) -> String {
    let clamped = clamp_unit(value);
    let rounded = (clamped * 1_000_000.0).round() / 1_000_000.0;
    let formatted = format!("{rounded:.6}");
    let trimmed = formatted.trim_end_matches('0').trim_end_matches('.');
    if trimmed.is_empty() || trimmed == "-0" {
        "0.0".to_string()
    } else if !trimmed.contains('.') {
        format!("{trimmed}.0")
    } else {
        trimmed.to_string()
    }
}

fn json_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 2);
    out.push('"');
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn write_mapping_json(out: &mut String, mapping: &MidiLearnMapping) {
    let _ = write!(
        out,
        "{{\"bank_id\":{},\"enabled\":{},\"id\":{},\"inverted\":{},\"max_norm\":{},\"min_norm\":{},\"source\":",
        json_escape(&mapping.bank_id),
        mapping.enabled,
        json_escape(&mapping.id),
        mapping.inverted,
        format_norm_f64(mapping.max_norm),
        format_norm_f64(mapping.min_norm)
    );
    write_source_json(out, &mapping.source);
    let _ = write!(out, ",\"takeover\":");
    write_takeover_json(out, &mapping.takeover);
    let _ = write!(
        out,
        ",\"target_param_id\":{}}}",
        json_escape(&mapping.target_param_id)
    );
}

fn write_source_json(out: &mut String, source: &MidiSource) {
    match *source {
        MidiSource::Cc7 { channel, cc } => {
            let _ = write!(
                out,
                "{{\"cc\":{cc},\"channel\":{channel},\"kind\":\"cc7\"}}"
            );
        }
        MidiSource::Cc14 {
            channel,
            msb_cc,
            lsb_cc,
        } => {
            let _ = write!(
                out,
                "{{\"channel\":{channel},\"kind\":\"cc14\",\"lsb_cc\":{lsb_cc},\"msb_cc\":{msb_cc}}}"
            );
        }
        MidiSource::Nrpn14 {
            channel,
            param_msb,
            param_lsb,
        } => {
            let _ = write!(
                out,
                "{{\"channel\":{channel},\"kind\":\"nrpn14\",\"param_lsb\":{param_lsb},\"param_msb\":{param_msb}}}"
            );
        }
        MidiSource::PitchBend14 { channel } => {
            let _ = write!(out, "{{\"channel\":{channel},\"kind\":\"pitch_bend14\"}}");
        }
        MidiSource::Note { channel, note } => {
            let _ = write!(
                out,
                "{{\"channel\":{channel},\"kind\":\"note\",\"note\":{note}}}"
            );
        }
    }
}

fn write_takeover_json(out: &mut String, mode: &TakeoverMode) {
    match *mode {
        TakeoverMode::Pickup { window_permille } => {
            let _ = write!(
                out,
                "{{\"kind\":\"pickup\",\"window_permille\":{window_permille}}}"
            );
        }
        TakeoverMode::Scaled => {
            let _ = write!(out, "{{\"kind\":\"scaled\"}}");
        }
        TakeoverMode::Relative {
            encoding,
            step_permille,
        } => {
            let _ = write!(
                out,
                "{{\"encoding\":{},\"kind\":\"relative\",\"step_permille\":{step_permille}}}",
                json_escape(encoding.as_str())
            );
        }
    }
}

fn parse_mapping_json(
    val: &JsonValue,
    expected_bank_id: &str,
) -> Result<MidiLearnMapping, MidiLearnError> {
    let obj = val.as_object()?;
    let id = require_string(obj, "id")?;
    let bank_id = require_string(obj, "bank_id")?;
    if bank_id != expected_bank_id {
        return Err(MidiLearnError::JsonParse {
            detail: format!(
                "映射 \"{id}\" 的 bank_id \"{bank_id}\" 与所属 Bank \"{expected_bank_id}\" 不一致"
            ),
        });
    }
    let target_param_id = require_string(obj, "target_param_id")?;
    let enabled = require_bool(obj, "enabled")?;
    let inverted = require_bool(obj, "inverted")?;
    let min_norm = require_f64(obj, "min_norm")?;
    let max_norm = require_f64(obj, "max_norm")?;
    let source_val = obj.get("source").ok_or_else(|| MidiLearnError::JsonParse {
        detail: format!("映射 \"{id}\" 缺少字段 \"source\""),
    })?;
    let source = parse_source_json(source_val)?;
    let takeover_val = obj
        .get("takeover")
        .ok_or_else(|| MidiLearnError::JsonParse {
            detail: format!("映射 \"{id}\" 缺少字段 \"takeover\""),
        })?;
    let takeover = parse_takeover_json(takeover_val)?;
    let mapping = MidiLearnMapping {
        id,
        bank_id,
        source,
        target_param_id,
        min_norm,
        max_norm,
        inverted,
        takeover,
        enabled,
    };
    mapping.validate()?;
    Ok(mapping)
}

fn parse_source_json(val: &JsonValue) -> Result<MidiSource, MidiLearnError> {
    let obj = val.as_object()?;
    let kind = require_string(obj, "kind")?;
    let channel = require_u8(obj, "channel")?;
    let source = match kind.as_str() {
        "cc7" => MidiSource::Cc7 {
            channel,
            cc: require_u8(obj, "cc")?,
        },
        "cc14" => MidiSource::Cc14 {
            channel,
            msb_cc: require_u8(obj, "msb_cc")?,
            lsb_cc: require_u8(obj, "lsb_cc")?,
        },
        "nrpn14" => MidiSource::Nrpn14 {
            channel,
            param_msb: require_u8(obj, "param_msb")?,
            param_lsb: require_u8(obj, "param_lsb")?,
        },
        "pitch_bend14" => MidiSource::PitchBend14 { channel },
        "note" => MidiSource::Note {
            channel,
            note: require_u8(obj, "note")?,
        },
        _ => {
            return Err(MidiLearnError::JsonParse {
                detail: format!("未知 MIDI 源类型 \"{kind}\""),
            });
        }
    };
    source.validate()?;
    Ok(source)
}

fn parse_takeover_json(val: &JsonValue) -> Result<TakeoverMode, MidiLearnError> {
    let obj = val.as_object()?;
    let kind = require_string(obj, "kind")?;
    let mode = match kind.as_str() {
        "pickup" => TakeoverMode::Pickup {
            window_permille: require_u16(obj, "window_permille")?,
        },
        "scaled" => TakeoverMode::Scaled,
        "relative" => TakeoverMode::Relative {
            encoding: RelativeEncoding::parse(&require_string(obj, "encoding")?)?,
            step_permille: require_u16(obj, "step_permille")?,
        },
        _ => {
            return Err(MidiLearnError::JsonParse {
                detail: format!("未知接管模式 \"{kind}\""),
            });
        }
    };
    mode.validate()?;
    Ok(mode)
}

#[derive(Debug, Clone)]
enum JsonValue {
    Bool(bool),
    Number(f64),
    Str(String),
    Array(Vec<JsonValue>),
    Object(BTreeMap<String, JsonValue>),
}

impl JsonValue {
    fn as_object(&self) -> Result<&BTreeMap<String, JsonValue>, MidiLearnError> {
        match self {
            Self::Object(map) => Ok(map),
            _ => Err(MidiLearnError::JsonParse {
                detail: "期望 JSON 对象".to_string(),
            }),
        }
    }

    fn as_array(&self) -> Result<&[JsonValue], MidiLearnError> {
        match self {
            Self::Array(arr) => Ok(arr),
            _ => Err(MidiLearnError::JsonParse {
                detail: "期望 JSON 数组".to_string(),
            }),
        }
    }
}

fn require_string(obj: &BTreeMap<String, JsonValue>, key: &str) -> Result<String, MidiLearnError> {
    match obj.get(key) {
        Some(JsonValue::Str(s)) => Ok(s.clone()),
        _ => Err(MidiLearnError::JsonParse {
            detail: format!("字段 \"{key}\" 必须是字符串"),
        }),
    }
}

fn require_bool(obj: &BTreeMap<String, JsonValue>, key: &str) -> Result<bool, MidiLearnError> {
    match obj.get(key) {
        Some(JsonValue::Bool(b)) => Ok(*b),
        _ => Err(MidiLearnError::JsonParse {
            detail: format!("字段 \"{key}\" 必须是布尔值"),
        }),
    }
}

fn require_f64(obj: &BTreeMap<String, JsonValue>, key: &str) -> Result<f64, MidiLearnError> {
    match obj.get(key) {
        Some(JsonValue::Number(n)) if n.is_finite() => Ok(*n),
        _ => Err(MidiLearnError::JsonParse {
            detail: format!("字段 \"{key}\" 必须是有限数字"),
        }),
    }
}

fn require_u64(obj: &BTreeMap<String, JsonValue>, key: &str) -> Result<u64, MidiLearnError> {
    let num = require_f64(obj, key)?;
    if num < 0.0 || num.fract() != 0.0 || num > u64::MAX as f64 {
        return Err(MidiLearnError::JsonParse {
            detail: format!("字段 \"{key}\" 必须是非负整数"),
        });
    }
    Ok(num as u64)
}

fn require_u16(obj: &BTreeMap<String, JsonValue>, key: &str) -> Result<u16, MidiLearnError> {
    let num = require_u64(obj, key)?;
    u16::try_from(num).map_err(|_| MidiLearnError::JsonParse {
        detail: format!("字段 \"{key}\" 超出 16 位无符号整数范围"),
    })
}

fn require_u8(obj: &BTreeMap<String, JsonValue>, key: &str) -> Result<u8, MidiLearnError> {
    let num = require_u64(obj, key)?;
    u8::try_from(num).map_err(|_| MidiLearnError::JsonParse {
        detail: format!("字段 \"{key}\" 超出 8 位无符号整数范围"),
    })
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

    fn skip_ws(&mut self) {
        while let Some(b) = self.peek() {
            if matches!(b, b' ' | b'\t' | b'\n' | b'\r') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn parse_value(&mut self) -> Result<JsonValue, MidiLearnError> {
        self.skip_ws();
        match self.peek() {
            Some(b'{') => self.parse_object(),
            Some(b'[') => self.parse_array(),
            Some(b'"') => self.parse_string().map(JsonValue::Str),
            Some(b't') => self.parse_literal(b"true", JsonValue::Bool(true)),
            Some(b'f') => self.parse_literal(b"false", JsonValue::Bool(false)),
            Some(b'-' | b'0'..=b'9') => self.parse_number().map(JsonValue::Number),
            Some(b) => Err(MidiLearnError::JsonParse {
                detail: format!("位置 {} 出现意外字符 '{}'", self.pos, b as char),
            }),
            None => Err(MidiLearnError::JsonParse {
                detail: "JSON 内容意外结束".to_string(),
            }),
        }
    }

    fn parse_literal(
        &mut self,
        expected: &[u8],
        value: JsonValue,
    ) -> Result<JsonValue, MidiLearnError> {
        if self.bytes.get(self.pos..self.pos + expected.len()) == Some(expected) {
            self.pos += expected.len();
            Ok(value)
        } else {
            Err(MidiLearnError::JsonParse {
                detail: format!("位置 {} 出现无效字面量", self.pos),
            })
        }
    }

    fn parse_object(&mut self) -> Result<JsonValue, MidiLearnError> {
        self.pos += 1;
        let mut map = BTreeMap::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsonValue::Object(map));
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err(MidiLearnError::JsonParse {
                    detail: format!("位置 {} 缺少冒号分隔符", self.pos),
                });
            }
            self.pos += 1;
            let value = self.parse_value()?;
            map.insert(key, value);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(JsonValue::Object(map));
                }
                _ => {
                    return Err(MidiLearnError::JsonParse {
                        detail: format!("位置 {} 对象缺少逗号或右大括号", self.pos),
                    });
                }
            }
        }
    }

    fn parse_array(&mut self) -> Result<JsonValue, MidiLearnError> {
        self.pos += 1;
        let mut arr = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(JsonValue::Array(arr));
        }
        loop {
            arr.push(self.parse_value()?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(JsonValue::Array(arr));
                }
                _ => {
                    return Err(MidiLearnError::JsonParse {
                        detail: format!("位置 {} 数组缺少逗号或右中括号", self.pos),
                    });
                }
            }
        }
    }

    fn parse_string(&mut self) -> Result<String, MidiLearnError> {
        if self.peek() != Some(b'"') {
            return Err(MidiLearnError::JsonParse {
                detail: format!("位置 {} 期望字符串起始引号", self.pos),
            });
        }
        self.pos += 1;
        let mut out = String::new();
        while let Some(b) = self.peek() {
            self.pos += 1;
            if b == b'"' {
                return Ok(out);
            }
            if b == b'\\' {
                let esc = self.peek().ok_or_else(|| MidiLearnError::JsonParse {
                    detail: "字符串转义意外结束".to_string(),
                })?;
                self.pos += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let code = self.parse_hex4()?;
                        if let Some(ch) = char::from_u32(u32::from(code)) {
                            out.push(ch);
                        } else {
                            return Err(MidiLearnError::JsonParse {
                                detail: format!("无效 Unicode 转义码 \\u{code:04x}"),
                            });
                        }
                    }
                    _ => {
                        return Err(MidiLearnError::JsonParse {
                            detail: format!("不支持的转义字符 \\{}", esc as char),
                        });
                    }
                }
            } else if b < 0x80 {
                out.push(b as char);
            } else {
                let start = self.pos - 1;
                let mut end = self.pos;
                while end < self.bytes.len() && (self.bytes[end] & 0xC0) == 0x80 {
                    end += 1;
                }
                let slice = std::str::from_utf8(&self.bytes[start..end]).map_err(|_| {
                    MidiLearnError::JsonParse {
                        detail: format!("位置 {start} 出现非法 UTF-8 字节序列"),
                    }
                })?;
                out.push_str(slice);
                self.pos = end;
            }
        }
        Err(MidiLearnError::JsonParse {
            detail: "字符串缺少结束引号".to_string(),
        })
    }

    fn parse_hex4(&mut self) -> Result<u16, MidiLearnError> {
        let slice =
            self.bytes
                .get(self.pos..self.pos + 4)
                .ok_or_else(|| MidiLearnError::JsonParse {
                    detail: "Unicode 转义长度不足".to_string(),
                })?;
        self.pos += 4;
        let text = std::str::from_utf8(slice).map_err(|_| MidiLearnError::JsonParse {
            detail: "Unicode 转义包含非 ASCII 字符".to_string(),
        })?;
        u16::from_str_radix(text, 16).map_err(|_| MidiLearnError::JsonParse {
            detail: format!("无效十六进制转义 \"{text}\""),
        })
    }

    fn parse_number(&mut self) -> Result<f64, MidiLearnError> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        while let Some(b) = self.peek() {
            if b.is_ascii_digit() || matches!(b, b'.' | b'e' | b'E' | b'+' | b'-') {
                self.pos += 1;
            } else {
                break;
            }
        }
        let text = std::str::from_utf8(&self.bytes[start..self.pos]).map_err(|_| {
            MidiLearnError::JsonParse {
                detail: "数字字段包含非法编码".to_string(),
            }
        })?;
        let val = text.parse::<f64>().map_err(|_| MidiLearnError::JsonParse {
            detail: format!("无法解析数字 \"{text}\""),
        })?;
        if !val.is_finite() {
            return Err(MidiLearnError::JsonParse {
                detail: format!("数字 \"{text}\" 非有限值"),
            });
        }
        Ok(val)
    }
}
