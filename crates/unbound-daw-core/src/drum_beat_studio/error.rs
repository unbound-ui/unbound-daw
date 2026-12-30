use thiserror::Error;

use crate::drum_beat_studio::{PadId, PatternId};

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DrumBeatStudioError {
    #[error("无效的打击垫索引：{0}，有效范围为 0..64")]
    InvalidPadId(u8),
    #[error("无效的库内打击垫槽位：{0}，有效范围为 0..16")]
    InvalidBankSlot(u8),
    #[error("无效的互斥组编号：{0}，有效范围为 0..=16")]
    InvalidChokeGroup(u8),
    #[error("无效的静音组编号：{0}，有效范围为 0..=16")]
    InvalidMuteGroup(u8),
    #[error("无效的欧几里得总步数：{0}，有效范围为 1..=64")]
    InvalidEuclideanSteps(u8),
    #[error("无效的欧几里得脉冲数：{pulses} 超过总步数 {steps}")]
    InvalidEuclideanPulses { steps: u8, pulses: u8 },
    #[error("无效的欧几里得旋转偏移：{rotation} 超出步数范围 {steps}")]
    InvalidEuclideanRotation { steps: u8, rotation: u8 },
    #[error("无效的步进步数：{0}，仅支持 16、32 或 64")]
    InvalidPatternStepCount(u8),
    #[error("无效的律动网格步数：{0}，有效范围为 1..=64")]
    InvalidGrooveGridSteps(u8),
    #[error("无效的律动步长：{0}，必须大于 0")]
    InvalidStepTicks(i64),
    #[error("无效的律动模板名称：不能为空")]
    EmptyGrooveName,
    #[error("律动模板数据长度不匹配：期望 {expected}，实际 {actual}")]
    GrooveLengthMismatch { expected: usize, actual: usize },
    #[error("未找到指定的节奏型：{0:?}")]
    PatternNotFound(PatternId),
    #[error("无效的小节数：{0}，必须大于 0")]
    InvalidBarCount(u32),
    #[error("打击垫 {pad:?} 的力度层范围无效：{vel_min}..={vel_max}")]
    InvalidVelocityLayerRange {
        pad: PadId,
        vel_min: u8,
        vel_max: u8,
    },
    #[error("不支持的鼓机数据架构版本：{0}")]
    UnsupportedSchemaVersion(u32),
    #[error("鼓机状态序列化失败：{0}")]
    Serialization(String),
    #[error("鼓机状态反序列化失败：{0}")]
    Deserialization(String),
}
