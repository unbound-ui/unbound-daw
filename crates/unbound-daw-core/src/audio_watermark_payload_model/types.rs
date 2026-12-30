use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const MANIFEST_VERSION: u16 = 1;
pub const MAX_PAYLOAD_BYTES: usize = 4096;
pub const DEFAULT_ISRC_LEN: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum WatermarkScheme {
    SpreadSpectrum,
    EchoHiding,
    HybridDual,
}

impl WatermarkScheme {
    pub const fn tag_byte(self) -> u8 {
        match self {
            Self::SpreadSpectrum => 0,
            Self::EchoHiding => 1,
            Self::HybridDual => 2,
        }
    }

    pub const fn from_tag_byte(tag: u8) -> Option<Self> {
        match tag {
            0 => Some(Self::SpreadSpectrum),
            1 => Some(Self::EchoHiding),
            2 => Some(Self::HybridDual),
            _ => None,
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::SpreadSpectrum => "扩频水印",
            Self::EchoHiding => "回声隐藏",
            Self::HybridDual => "双模混合",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatermarkIdentity {
    pub isrc: String,
    pub owner_id: String,
    pub license_id: String,
    pub issued_epoch_sec: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatermarkPayloadFrame {
    pub frame_index: u32,
    pub scheme: WatermarkScheme,
    pub payload_bits: Vec<u8>,
    pub checksum_crc32: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatermarkAuditManifest {
    pub version: u16,
    pub identity: WatermarkIdentity,
    pub frames: BTreeMap<u32, WatermarkPayloadFrame>,
    pub tags: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum WatermarkPayloadError {
    #[error("所有者标识不能为空")]
    EmptyOwnerId,
    #[error("ISRC 格式非法，须为 12 位标准字母数字编码")]
    InvalidIsrcFormat,
    #[error("水印载荷超出上限：当前 {actual} 字节，最大允许 {max} 字节")]
    PayloadTooLarge { actual: usize, max: usize },
    #[error("帧校验和不匹配：期望 {expected:#010x}，实际 {actual:#010x}")]
    ChecksumMismatch { expected: u32, actual: u32 },
    #[error("清单序列化或反序列化失败：{0}")]
    SerdeError(String),
}
