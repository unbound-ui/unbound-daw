use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum LooperDspError {
    #[error("采样率非法：{sample_rate_hz} Hz（需在 8000..=384000 之间）")]
    InvalidSampleRate { sample_rate_hz: u32 },
    #[error("最大循环帧数非法：{max_frames}（需大于交叉淡入长度 {crossfade_frames}）")]
    InvalidCapacity {
        max_frames: usize,
        crossfade_frames: usize,
    },
    #[error("输入或输出缓冲长度不匹配：左 {left_len}，右 {right_len}")]
    BufferLengthMismatch { left_len: usize, right_len: usize },
    #[error("反馈系数超出合法范围：{feedback_bits}")]
    InvalidFeedback { feedback_bits: u32 },
    #[error("尚未录制有效循环长度，无法进入叠录或播放状态")]
    EmptyLoopBuffer,
}
