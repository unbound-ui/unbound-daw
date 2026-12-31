use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const MCU_HUI_PROTOCOL_SCHEMA_VERSION: u32 = 1;
pub const MCU_SCRIBBLE_STRIP_COLS: usize = 56;
pub const MCU_SCRIBBLE_CELL_WIDTH: usize = 7;
pub const STRIPS_PER_BANK: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum SurfaceProtocolKind {
    MackieControlUniversal,
    AvidHui,
    MackieControlExtender,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VPotLedMode {
    SingleDot,
    BoostCut,
    Wrap,
    Spread,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct VPotRingState {
    pub mode: VPotLedMode,
    pub value_0_to_11: u8,
    pub center_dot: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StripDisplayCell {
    pub strip_index: u8,
    pub top_line: [u8; MCU_SCRIBBLE_CELL_WIDTH],
    pub bottom_line: [u8; MCU_SCRIBBLE_CELL_WIDTH],
    pub fader_14bit: u16,
    pub vpot: VPotRingState,
    pub mute_lit: bool,
    pub solo_lit: bool,
    pub rec_arm_lit: bool,
    pub select_lit: bool,
    pub touch_active: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SevenSegmentTimecode {
    pub digits: [u8; 10],
    pub smpte_mode: bool,
    pub beats_mode: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransportLedFrame {
    pub rewind: bool,
    pub fast_forward: bool,
    pub stop: bool,
    pub play: bool,
    pub record: bool,
    pub cycle: bool,
    pub click: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConnectionHeartbeatState {
    Disconnected,
    AwaitingAck { last_ping_ms: u64, missed_count: u8 },
    Connected { last_ack_ms: u64, rtt_ms: u32 },
    TimedOut { last_ack_ms: u64 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SurfaceFramePacket {
    pub protocol: SurfaceProtocolKind,
    pub sysex_bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BankDisplaySnapshot {
    pub protocol: SurfaceProtocolKind,
    pub bank_offset: u16,
    pub cells: BTreeMap<u8, StripDisplayCell>,
    pub timecode: SevenSegmentTimecode,
    pub transport: TransportLedFrame,
}

#[derive(Debug, Clone, Error, PartialEq, Eq)]
pub enum McuHuiError {
    #[error("通道索引越界 (0..=7): {0}")]
    InvalidStripIndex(u8),
    #[error("V-Pot 数值越界 (0..=11): {0}")]
    InvalidVPotValue(u8),
    #[error("推子 14-bit 值越界 (0..=16383): {0}")]
    InvalidFaderValue(u16),
    #[error("SysEx 帧格式非法: {0}")]
    MalformedFrame(&'static str),
    #[error("心跳超时")]
    HeartbeatTimeout,
}
