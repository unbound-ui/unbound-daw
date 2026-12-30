use std::error::Error;
use std::fmt::{Display, Formatter, Result as FmtResult};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CloudStemSessionError {
    UnsupportedSchemaVersion(u32),
    EmptyField(&'static str),
    InvalidSampleRate(u32),
    InvalidChannelCount(u16),
    TooManyRecipients {
        count: usize,
        max: usize,
    },
    TooManyChunks {
        count: usize,
        max: usize,
    },
    DuplicateChunkIndex(u32),
    NonContiguousByteRange {
        chunk_index: u32,
        expected: u64,
        actual: u64,
    },
    NonContiguousFrameRange {
        chunk_index: u32,
        expected: u64,
        actual: u64,
    },
    ZeroChunkLength(u32),
    TotalFramesMismatch {
        expected: u64,
        actual: u64,
    },
    InvalidHex {
        field: &'static str,
        value: String,
    },
    RecipientNotFound(String),
    RecipientAlreadyExists(String),
    RecipientKeyMismatch {
        recipient_id: String,
    },
    EnvelopeExpired {
        recipient_id: String,
        expires_at: u64,
        now: u64,
    },
    SessionRevoked,
    PermissionDenied {
        recipient_id: String,
        role: &'static str,
        action: &'static str,
    },
    InvalidStateTransition {
        from: &'static str,
        to: &'static str,
    },
    KeyRotationUnchanged {
        recipient_id: String,
    },
    CodecError(String),
    NumericOverflow(&'static str),
}

impl Display for CloudStemSessionError {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        match self {
            Self::UnsupportedSchemaVersion(v) => {
                write!(f, "不支持的会话清单版本：{v}")
            }
            Self::EmptyField(field) => {
                write!(f, "必填字段不能为空：{field}")
            }
            Self::InvalidSampleRate(rate) => {
                write!(f, "无效的采样率：{rate} Hz")
            }
            Self::InvalidChannelCount(count) => {
                write!(f, "无效的声道数量：{count}")
            }
            Self::TooManyRecipients { count, max } => {
                write!(f, "协作者数量超限：当前 {count}，上限 {max}")
            }
            Self::TooManyChunks { count, max } => {
                write!(f, "干声分片数量超限：当前 {count}，上限 {max}")
            }
            Self::DuplicateChunkIndex(idx) => {
                write!(f, "检测到重复的分片序号：{idx}")
            }
            Self::NonContiguousByteRange {
                chunk_index,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "分片 {chunk_index} 字节偏移不连续：期望 {expected}，实际 {actual}"
                )
            }
            Self::NonContiguousFrameRange {
                chunk_index,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "分片 {chunk_index} 音频帧起始不连续：期望 {expected}，实际 {actual}"
                )
            }
            Self::ZeroChunkLength(idx) => {
                write!(f, "分片 {idx} 的字节长度或帧长度不能为 0")
            }
            Self::TotalFramesMismatch { expected, actual } => {
                write!(f, "会话总帧数不一致：期望 {expected}，分片累计 {actual}")
            }
            Self::InvalidHex { field, value } => {
                write!(f, "字段 {field} 不是合法的小写十六进制字符串：{value}")
            }
            Self::RecipientNotFound(id) => {
                write!(f, "未找到协作者：{id}")
            }
            Self::RecipientAlreadyExists(id) => {
                write!(f, "协作者已存在：{id}")
            }
            Self::RecipientKeyMismatch { recipient_id } => {
                write!(f, "协作者 {recipient_id} 的密钥标识不匹配或已轮换失效")
            }
            Self::EnvelopeExpired {
                recipient_id,
                expires_at,
                now,
            } => {
                write!(
                    f,
                    "协作者 {recipient_id} 的密钥信封已过期（过期时间 {expires_at}，当前时间 {now}）"
                )
            }
            Self::SessionRevoked => {
                write!(f, "会话已被吊销，禁止继续访问或修改")
            }
            Self::PermissionDenied {
                recipient_id,
                role,
                action,
            } => {
                write!(f, "协作者 {recipient_id}（{role}）无权执行操作：{action}")
            }
            Self::InvalidStateTransition { from, to } => {
                write!(f, "非法渲染状态流转：无法从“{from}”切换到“{to}”")
            }
            Self::KeyRotationUnchanged { recipient_id } => {
                write!(f, "协作者 {recipient_id} 轮换后的密钥标识必须与原值不同")
            }
            Self::CodecError(msg) => {
                write!(f, "会话编解码失败：{msg}")
            }
            Self::NumericOverflow(field) => {
                write!(f, "数值计算溢出：{field}")
            }
        }
    }
}

impl Error for CloudStemSessionError {}
