use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq)]
pub enum AutoDuckingDspError {
    #[error("无效采样率 {sample_rate_hz} Hz，允许范围为 [{min_hz}, {max_hz}] Hz")]
    InvalidSampleRate {
        sample_rate_hz: f64,
        min_hz: f64,
        max_hz: f64,
    },
    #[error("无效配置参数 {param}: {value}，允许范围为 [{min}, {max}]")]
    InvalidParameterRange {
        param: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    #[error("无效配置参数关系: {detail}")]
    InvalidParameterRelation { detail: &'static str },
    #[error(
        "音频缓冲长度不匹配: music_l={music_l}, music_r={music_r}, voice_sidechain={voice_sidechain}"
    )]
    BufferLengthMismatch {
        music_l: usize,
        music_r: usize,
        voice_sidechain: usize,
    },
}
