use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum ScalaExchangeError {
    #[error("Scala .scl 解析失败（第 {line} 行）：{message}")]
    SclParse { line: usize, message: String },
    #[error("Scala .kbm 解析失败（第 {line} 行）：{message}")]
    KbmParse { line: usize, message: String },
    #[error("无效的 Scala 音阶定义：{message}")]
    InvalidScale { message: String },
    #[error("无效的 Scala 键盘映射定义：{message}")]
    InvalidKbm { message: String },
    #[error("无效的频率值 {freq_hz} Hz：{message}")]
    InvalidFrequency { freq_hz: f64, message: String },
    #[error("无效的 MIDI 参数 {field}={value}，允许范围 0..={max}")]
    InvalidMidiParameter {
        field: &'static str,
        value: u8,
        max: u8,
    },
    #[error("无效的 MTS SysEx 数据：{message}")]
    InvalidSysex { message: String },
    #[error("MTS SysEx 校验和不匹配：期望 0x{expected:02X}，实际 0x{actual:02X}")]
    SysexChecksumMismatch { expected: u8, actual: u8 },
    #[error("无效的 MPE 弯音参数：{message}")]
    InvalidMpeParameter { message: String },
}

pub type ScalaParseError = ScalaExchangeError;
