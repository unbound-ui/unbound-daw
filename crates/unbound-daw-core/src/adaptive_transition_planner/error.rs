use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TransitionPlannerError {
    #[error("无效拍号：{numerator}/{denominator}")]
    InvalidTimeSignature { numerator: u8, denominator: u8 },

    #[error("无效拍速（毫拍/分）：{bpm_milli}")]
    InvalidBpmMilli { bpm_milli: u32 },

    #[error("无效采样率：{sample_rate_hz} Hz")]
    InvalidSampleRate { sample_rate_hz: u32 },

    #[error(
        "段落 {segment_id} 边界无效：entry={entry_cue_tick}, exit={exit_cue_tick}, total={total_length_ticks}"
    )]
    InvalidSegmentBounds {
        segment_id: u32,
        entry_cue_tick: u64,
        exit_cue_tick: u64,
        total_length_ticks: u64,
    },

    #[error("无效同步点策略编码：{code}")]
    InvalidSyncPolicyCode { code: u8 },

    #[error("无效网格步长：{grid_ticks}")]
    InvalidGridTicks { grid_ticks: u64 },

    #[error("无效淡变曲线编码：{code}")]
    InvalidFadeCurveCode { code: u8 },

    #[error("无效淡变时长参数 {field}：{value_ms} ms")]
    InvalidFadeDurationMs {
        field: &'static str,
        value_ms: String,
    },

    #[error("无效实时参数值：rtpc_id={rtpc_id}")]
    InvalidRtpcValue { rtpc_id: u32 },

    #[error("未找到目标段落：{segment_id}")]
    SegmentNotFound { segment_id: u32 },

    #[error("无效过渡桥段 {bridge_segment_id}：{reason_zh}")]
    InvalidBridgeSegment {
        bridge_segment_id: u32,
        reason_zh: String,
    },

    #[error("整数时间换算溢出：{context}")]
    ArithmeticOverflow { context: &'static str },

    #[error("序列化失败：{detail}")]
    SerializationFailed { detail: String },
}
