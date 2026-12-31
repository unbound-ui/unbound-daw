use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thiserror::Error;

pub const MIDI_LEARN_BINDING_SCHEMA_VERSION: u32 = 1;
pub const MAX_BANKS_PER_PROFILE: usize = 16;
pub const MAX_BINDINGS_PER_BANK: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct BankId(pub u16);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct BindingId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum MidiMessageKind {
    ControlChange {
        controller: u8,
        high_res_pair: Option<u8>,
    },
    NoteToggle {
        note: u8,
    },
    NoteMomentary {
        note: u8,
    },
    PitchBend14Bit,
    Nrpn14Bit {
        param: u16,
    },
    RelativeEncoderTwosComplement {
        controller: u8,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct MidiSignalKey {
    pub port_slot: u8,
    pub channel: u8,
    pub kind: MidiMessageKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ResponseCurve {
    Linear,
    Exponential { millishape: i16 },
    Logarithmic { millishape: i16 },
    Stepped { steps: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TakeoverMode {
    Immediate,
    Pickup { deadzone_permille: u16 },
    Scaled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ControlBinding {
    pub id: BindingId,
    pub bank_id: BankId,
    pub signal: MidiSignalKey,
    pub target_param_path: String,
    pub target_label_zh: String,
    pub min_permille: i32,
    pub max_permille: i32,
    pub curve: ResponseCurve,
    pub takeover: TakeoverMode,
    pub invert: bool,
    pub feedback_enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LearnSessionState {
    Idle,
    Armed {
        bank_id: BankId,
        awaiting_since_ms: u64,
    },
    Captured {
        bank_id: BankId,
        candidate: MidiSignalKey,
    },
    ConflictPending {
        existing: BindingId,
        candidate: MidiSignalKey,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MidiLearnProfile {
    pub schema_version: u32,
    pub profile_name: String,
    pub active_bank: BankId,
    pub banks: BTreeMap<BankId, String>,
    pub bindings: BTreeMap<BindingId, ControlBinding>,
    pub learn_state: LearnSessionState,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BindingConflict {
    pub existing_id: BindingId,
    pub signal: MidiSignalKey,
    pub bank_id: BankId,
    pub existing_target: String,
}

#[derive(Debug, Clone, Error, PartialEq, Eq)]
pub enum MidiLearnError {
    #[error("MIDI 通道超出范围 (0..=15): {0}")]
    InvalidChannel(u8),
    #[error("Bank 数量超出上限 {MAX_BANKS_PER_PROFILE}")]
    BankLimitExceeded,
    #[error("目标 Bank 不存在: {0:?}")]
    UnknownBank(BankId),
    #[error("目标绑定不存在: {0:?}")]
    UnknownBinding(BindingId),
    #[error("单 Bank 绑定数超出上限 {MAX_BINDINGS_PER_BANK}")]
    BindingLimitExceeded,
    #[error("信号范围非法: min={min} > max={max}")]
    InvalidRange { min: i32, max: i32 },
    #[error("当前学习状态不支持该操作")]
    InvalidLearnState,
    #[error("检测到重复信号绑定冲突")]
    SignalConflict(BindingConflict),
}
