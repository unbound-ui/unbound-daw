use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const SCHEMA_VERSION_V1: u32 = 1;
const MAX_ID_LEN: usize = 96;
const MAX_PATH_LEN: usize = 260;
const MAX_TITLE_LEN: usize = 160;
const MAX_STEMS_PER_MANIFEST: usize = 1024;
const MAX_NOTES_PER_MANIFEST: usize = 256;
const MAX_SIGNATURES_PER_MANIFEST: usize = 32;
const FNV1A_64_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_64_PRIME: u64 = 0x0000_0100_0000_01b3;

const SHA256_INIT: [u32; 8] = [
    0x6a09_e667,
    0xbb67_ae85,
    0x3c6e_f372,
    0xa54f_f53a,
    0x510e_527f,
    0x9b05_688c,
    0x1f83_d9ab,
    0x5be0_cd19,
];

const SHA256_K: [u32; 64] = [
    0x428a_2f98,
    0x7137_4491,
    0xb5c0_fbcf,
    0xe9b5_dba5,
    0x3956_c25b,
    0x59f1_11f1,
    0x923f_82a4,
    0xab1c_5ed5,
    0xd807_aa98,
    0x1283_5b01,
    0x2431_85be,
    0x550c_7dc3,
    0x72be_5d74,
    0x80de_b1fe,
    0x9bdc_06a7,
    0xc19b_f174,
    0xe49b_69c1,
    0xefbe_4786,
    0x0fc1_9dc6,
    0x240c_a1cc,
    0x2de9_2c6f,
    0x4a74_84aa,
    0x5cb0_a9dc,
    0x76f9_88da,
    0x983e_5152,
    0xa831_c66d,
    0xb003_27c8,
    0xbf59_7fc7,
    0xc6e0_0bf3,
    0xd5a7_9147,
    0x06ca_6351,
    0x1429_2967,
    0x27b7_0a85,
    0x2e1b_2138,
    0x4d2c_6dfc,
    0x5338_0d13,
    0x650a_7354,
    0x766a_0abb,
    0x81c2_c92e,
    0x9272_2c85,
    0xa2bf_e8a1,
    0xa81a_664b,
    0xc24b_8b70,
    0xc76c_51a3,
    0xd192_e819,
    0xd699_0624,
    0xf40e_3585,
    0x106a_a070,
    0x19a4_c116,
    0x1e37_6c08,
    0x2748_774c,
    0x34b0_bcb5,
    0x391c_0cb3,
    0x4ed8_aa4a,
    0x5b9c_ca4f,
    0x682e_6ff3,
    0x748f_82ee,
    0x78a5_636f,
    0x84c8_7814,
    0x8cc7_0208,
    0x90be_fffa,
    0xa450_6ceb,
    0xbef9_a3f7,
    0xc671_78f2,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DeliveryErrorKind {
    InvalidParameter,
    InvalidPath,
    InvalidDigest,
    InvalidSignature,
    DuplicateEntry,
    MissingEntry,
    CapacityExceeded,
    IntegrityMismatch,
    LoudnessViolation,
    FormatParseError,
    ArchiveStateError,
    PolicyViolation,
    TimestampError,
}

impl DeliveryErrorKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::InvalidParameter => "参数无效",
            Self::InvalidPath => "交付路径非法",
            Self::InvalidDigest => "摘要格式非法",
            Self::InvalidSignature => "归档签名无效",
            Self::DuplicateEntry => "条目重复",
            Self::MissingEntry => "条目缺失",
            Self::CapacityExceeded => "超出容量上限",
            Self::IntegrityMismatch => "完整性校验不一致",
            Self::LoudnessViolation => "响度指标不达标",
            Self::FormatParseError => "清单文本解析失败",
            Self::ArchiveStateError => "归档状态不允许该操作",
            Self::PolicyViolation => "交付策略校验失败",
            Self::TimestampError => "时间戳非法",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeliveryError {
    pub kind: DeliveryErrorKind,
    pub field: String,
    pub detail: String,
}

impl DeliveryError {
    pub fn new(
        kind: DeliveryErrorKind,
        field: impl Into<String>,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            kind,
            field: field.into(),
            detail: detail.into(),
        }
    }
}

impl fmt::Display for DeliveryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "[{}] 字段 {}：{}",
            self.kind.label_zh(),
            self.field,
            self.detail
        )
    }
}

impl Error for DeliveryError {}

fn validate_identifier(raw: &str, field: &str) -> Result<String, DeliveryError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(DeliveryError::new(
            DeliveryErrorKind::InvalidParameter,
            field,
            "标识符不能为空",
        ));
    }
    if trimmed.len() > MAX_ID_LEN {
        return Err(DeliveryError::new(
            DeliveryErrorKind::InvalidParameter,
            field,
            format!("标识符长度超过上限 {MAX_ID_LEN}"),
        ));
    }
    if !trimmed
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.')
    {
        return Err(DeliveryError::new(
            DeliveryErrorKind::InvalidParameter,
            field,
            "标识符仅允许 ASCII 字母、数字、连字符、下划线与点号",
        ));
    }
    if trimmed.starts_with('.') || trimmed.ends_with('.') || trimmed.contains("..") {
        return Err(DeliveryError::new(
            DeliveryErrorKind::InvalidParameter,
            field,
            "标识符不允许首尾点号或连续点号",
        ));
    }
    Ok(trimmed.to_string())
}

fn validate_text_field(raw: &str, field: &str, max_len: usize) -> Result<String, DeliveryError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(DeliveryError::new(
            DeliveryErrorKind::InvalidParameter,
            field,
            "文本字段不能为空",
        ));
    }
    if trimmed.len() > max_len {
        return Err(DeliveryError::new(
            DeliveryErrorKind::InvalidParameter,
            field,
            format!("文本长度超过上限 {max_len}"),
        ));
    }
    if trimmed
        .chars()
        .any(|c| c == '\0' || c == '\r' || c == '\n' || c == '\t')
    {
        return Err(DeliveryError::new(
            DeliveryErrorKind::InvalidParameter,
            field,
            "文本字段不允许包含换行、制表或空字符",
        ));
    }
    Ok(trimmed.to_string())
}

macro_rules! define_id_type {
    ($name:ident, $field:expr) => {
        #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(String);

        impl $name {
            pub fn new(raw: impl AsRef<str>) -> Result<Self, DeliveryError> {
                Ok(Self(validate_identifier(raw.as_ref(), $field)?))
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

define_id_type!(ManifestId, "manifest_id");
define_id_type!(StemId, "stem_id");
define_id_type!(ArchiveId, "archive_id");
define_id_type!(KeyId, "key_id");
define_id_type!(ProjectId, "project_id");
define_id_type!(ReportId, "report_id");

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct DeliveryPath(String);

impl DeliveryPath {
    pub fn new(raw: impl AsRef<str>) -> Result<Self, DeliveryError> {
        let s = raw.as_ref().trim();
        if s.is_empty() {
            return Err(DeliveryError::new(
                DeliveryErrorKind::InvalidPath,
                "relative_path",
                "交付路径不能为空",
            ));
        }
        if s.len() > MAX_PATH_LEN {
            return Err(DeliveryError::new(
                DeliveryErrorKind::InvalidPath,
                "relative_path",
                format!("交付路径长度超过上限 {MAX_PATH_LEN}"),
            ));
        }
        if s.starts_with('/') || s.ends_with('/') || s.contains('\\') {
            return Err(DeliveryError::new(
                DeliveryErrorKind::InvalidPath,
                "relative_path",
                "交付路径必须为无前导或尾随斜杠的 POSIX 相对路径",
            ));
        }
        if s.chars()
            .any(|c| c == '\0' || c == '\r' || c == '\n' || c == ':')
        {
            return Err(DeliveryError::new(
                DeliveryErrorKind::InvalidPath,
                "relative_path",
                "交付路径包含非法控制字符或冒号",
            ));
        }
        let mut normalized = Vec::new();
        for seg in s.split('/') {
            if seg.is_empty() || seg == "." || seg == ".." {
                return Err(DeliveryError::new(
                    DeliveryErrorKind::InvalidPath,
                    "relative_path",
                    "交付路径不允许空段、当前目录或父目录跳转",
                ));
            }
            if is_reserved_windows_name(seg) {
                return Err(DeliveryError::new(
                    DeliveryErrorKind::InvalidPath,
                    "relative_path",
                    format!("交付路径包含平台保留名称 {seg}"),
                ));
            }
            normalized.push(seg);
        }
        Ok(Self(normalized.join("/")))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn file_name(&self) -> &str {
        match self.0.rsplit_once('/') {
            Some((_, name)) => name,
            None => &self.0,
        }
    }

    pub fn extension(&self) -> Option<&str> {
        let name = self.file_name();
        match name.rsplit_once('.') {
            Some((stem, ext)) if !stem.is_empty() && !ext.is_empty() => Some(ext),
            _ => None,
        }
    }
}

impl fmt::Display for DeliveryPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

fn is_reserved_windows_name(seg: &str) -> bool {
    let base = match seg.split_once('.') {
        Some((prefix, _)) => prefix,
        None => seg,
    };
    let upper = base.to_ascii_uppercase();
    matches!(
        upper.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Sha256Digest([u8; 32]);

impl Sha256Digest {
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    pub fn to_hex(&self) -> String {
        bytes_to_hex(&self.0)
    }

    pub fn from_hex(raw: &str) -> Result<Self, DeliveryError> {
        let trimmed = raw.trim();
        if trimmed.len() != 64 {
            return Err(DeliveryError::new(
                DeliveryErrorKind::InvalidDigest,
                "sha256",
                "SHA-256 十六进制摘要长度必须为 64 字符",
            ));
        }
        let decoded = hex_to_bytes(trimmed).map_err(|_| {
            DeliveryError::new(
                DeliveryErrorKind::InvalidDigest,
                "sha256",
                "SHA-256 摘要包含非法十六进制字符",
            )
        })?;
        let mut out = [0u8; 32];
        out.copy_from_slice(&decoded);
        Ok(Self(out))
    }

    pub fn compute(data: &[u8]) -> Self {
        let mut hasher = Sha256Hasher::new();
        hasher.update(data);
        hasher.finalize()
    }

    pub fn verify_data(&self, data: &[u8]) -> bool {
        constant_time_eq(&self.0, &Self::compute(data).0)
    }
}

impl fmt::Display for Sha256Digest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

pub struct Sha256Hasher {
    state: [u32; 8],
    buffer: [u8; 64],
    buffer_len: usize,
    total_len: u64,
}

impl Sha256Hasher {
    pub fn new() -> Self {
        Self {
            state: SHA256_INIT,
            buffer: [0u8; 64],
            buffer_len: 0,
            total_len: 0,
        }
    }

    pub fn update(&mut self, mut data: &[u8]) {
        self.total_len = self.total_len.wrapping_add(data.len() as u64);
        if self.buffer_len > 0 {
            let take = (64 - self.buffer_len).min(data.len());
            self.buffer[self.buffer_len..self.buffer_len + take].copy_from_slice(&data[..take]);
            self.buffer_len += take;
            data = &data[take..];
            if self.buffer_len == 64 {
                let block = self.buffer;
                self.compress(&block);
                self.buffer_len = 0;
            }
        }
        while data.len() >= 64 {
            let mut block = [0u8; 64];
            block.copy_from_slice(&data[..64]);
            self.compress(&block);
            data = &data[64..];
        }
        if !data.is_empty() {
            self.buffer[..data.len()].copy_from_slice(data);
            self.buffer_len = data.len();
        }
    }

    pub fn finalize(mut self) -> Sha256Digest {
        let bit_len = self.total_len.wrapping_mul(8);
        self.buffer[self.buffer_len] = 0x80;
        self.buffer_len += 1;
        if self.buffer_len > 56 {
            for slot in &mut self.buffer[self.buffer_len..64] {
                *slot = 0;
            }
            let block = self.buffer;
            self.compress(&block);
            self.buffer_len = 0;
        }
        for slot in &mut self.buffer[self.buffer_len..56] {
            *slot = 0;
        }
        self.buffer[56..64].copy_from_slice(&bit_len.to_be_bytes());
        let block = self.buffer;
        self.compress(&block);
        let mut out = [0u8; 32];
        for (idx, word) in self.state.iter().enumerate() {
            let start = idx * 4;
            out[start..start + 4].copy_from_slice(&word.to_be_bytes());
        }
        Sha256Digest(out)
    }

    fn compress(&mut self, block: &[u8; 64]) {
        let mut w = [0u32; 64];
        for idx in 0..16 {
            let start = idx * 4;
            w[idx] = u32::from_be_bytes([
                block[start],
                block[start + 1],
                block[start + 2],
                block[start + 3],
            ]);
        }
        for idx in 16..64 {
            let s0 =
                w[idx - 15].rotate_right(7) ^ w[idx - 15].rotate_right(18) ^ (w[idx - 15] >> 3);
            let s1 = w[idx - 2].rotate_right(17) ^ w[idx - 2].rotate_right(19) ^ (w[idx - 2] >> 10);
            w[idx] = w[idx - 16]
                .wrapping_add(s0)
                .wrapping_add(w[idx - 7])
                .wrapping_add(s1);
        }
        let mut a = self.state[0];
        let mut b = self.state[1];
        let mut c = self.state[2];
        let mut d = self.state[3];
        let mut e = self.state[4];
        let mut f = self.state[5];
        let mut g = self.state[6];
        let mut h = self.state[7];
        for idx in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[idx])
                .wrapping_add(w[idx]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        self.state[0] = self.state[0].wrapping_add(a);
        self.state[1] = self.state[1].wrapping_add(b);
        self.state[2] = self.state[2].wrapping_add(c);
        self.state[3] = self.state[3].wrapping_add(d);
        self.state[4] = self.state[4].wrapping_add(e);
        self.state[5] = self.state[5].wrapping_add(f);
        self.state[6] = self.state[6].wrapping_add(g);
        self.state[7] = self.state[7].wrapping_add(h);
    }
}

impl Default for Sha256Hasher {
    fn default() -> Self {
        Self::new()
    }
}

pub fn hmac_sha256(key: &[u8], message: &[u8]) -> Sha256Digest {
    let mut key_block = [0u8; 64];
    if key.len() > 64 {
        let hashed = Sha256Digest::compute(key);
        key_block[..32].copy_from_slice(hashed.as_bytes());
    } else {
        key_block[..key.len()].copy_from_slice(key);
    }
    let mut ipad = [0x36u8; 64];
    let mut opad = [0x5cu8; 64];
    for idx in 0..64 {
        ipad[idx] ^= key_block[idx];
        opad[idx] ^= key_block[idx];
    }
    let mut inner = Sha256Hasher::new();
    inner.update(&ipad);
    inner.update(message);
    let inner_digest = inner.finalize();
    let mut outer = Sha256Hasher::new();
    outer.update(&opad);
    outer.update(inner_digest.as_bytes());
    outer.finalize()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Crc32Checksum(u32);

impl Crc32Checksum {
    pub fn from_u32(value: u32) -> Self {
        Self(value)
    }

    pub fn value(self) -> u32 {
        self.0
    }

    pub fn to_hex(self) -> String {
        format!("{:08x}", self.0)
    }

    pub fn from_hex(raw: &str) -> Result<Self, DeliveryError> {
        let trimmed = raw.trim();
        if trimmed.len() != 8 {
            return Err(DeliveryError::new(
                DeliveryErrorKind::InvalidDigest,
                "crc32",
                "CRC-32 十六进制校验和长度必须为 8 字符",
            ));
        }
        let parsed = u32::from_str_radix(trimmed, 16).map_err(|_| {
            DeliveryError::new(
                DeliveryErrorKind::InvalidDigest,
                "crc32",
                "CRC-32 校验和包含非法十六进制字符",
            )
        })?;
        Ok(Self(parsed))
    }

    pub fn compute(data: &[u8]) -> Self {
        let mut crc = 0xffff_ffffu32;
        for &byte in data {
            crc ^= u32::from(byte);
            for _ in 0..8 {
                let mask = (crc & 1).wrapping_neg();
                crc = (crc >> 1) ^ (0xedb8_8320u32 & mask);
            }
        }
        Self(!crc)
    }
}

pub fn fnv1a_64(data: &[u8]) -> u64 {
    let mut hash = FNV1A_64_OFFSET;
    for &byte in data {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

pub fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&a, &b) in left.iter().zip(right.iter()) {
        diff |= a ^ b;
    }
    diff == 0
}

fn bytes_to_hex(bytes: &[u8]) -> String {
    let table = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(char::from(table[(b >> 4) as usize]));
        out.push(char::from(table[(b & 0x0f) as usize]));
    }
    out
}

fn hex_nibble(b: u8) -> Result<u8, ()> {
    match b {
        b'0'..=b'9' => Ok(b - b'0'),
        b'a'..=b'f' => Ok(b - b'a' + 10),
        b'A'..=b'F' => Ok(b - b'A' + 10),
        _ => Err(()),
    }
}

fn hex_to_bytes(hex: &str) -> Result<Vec<u8>, ()> {
    let raw = hex.as_bytes();
    if !raw.len().is_multiple_of(2) {
        return Err(());
    }
    let mut out = Vec::with_capacity(raw.len() / 2);
    let mut idx = 0;
    while idx < raw.len() {
        let hi = hex_nibble(raw[idx])?;
        let lo = hex_nibble(raw[idx + 1])?;
        out.push((hi << 4) | lo);
        idx += 2;
    }
    Ok(out)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum StemCategory {
    MasterMix,
    Instrumental,
    Acapella,
    Drums,
    Bass,
    Vocals,
    BackingVocals,
    Guitars,
    Keys,
    Synths,
    Strings,
    Brass,
    Woodwinds,
    Percussion,
    FxSfx,
    Ambience,
    ClickGuide,
    Dialogue,
    Custom,
}

impl StemCategory {
    pub fn code(self) -> &'static str {
        match self {
            Self::MasterMix => "master_mix",
            Self::Instrumental => "instrumental",
            Self::Acapella => "acapella",
            Self::Drums => "drums",
            Self::Bass => "bass",
            Self::Vocals => "vocals",
            Self::BackingVocals => "backing_vocals",
            Self::Guitars => "guitars",
            Self::Keys => "keys",
            Self::Synths => "synths",
            Self::Strings => "strings",
            Self::Brass => "brass",
            Self::Woodwinds => "woodwinds",
            Self::Percussion => "percussion",
            Self::FxSfx => "fx_sfx",
            Self::Ambience => "ambience",
            Self::ClickGuide => "click_guide",
            Self::Dialogue => "dialogue",
            Self::Custom => "custom",
        }
    }

    pub fn from_code(raw: &str) -> Result<Self, DeliveryError> {
        match raw.trim() {
            "master_mix" => Ok(Self::MasterMix),
            "instrumental" => Ok(Self::Instrumental),
            "acapella" => Ok(Self::Acapella),
            "drums" => Ok(Self::Drums),
            "bass" => Ok(Self::Bass),
            "vocals" => Ok(Self::Vocals),
            "backing_vocals" => Ok(Self::BackingVocals),
            "guitars" => Ok(Self::Guitars),
            "keys" => Ok(Self::Keys),
            "synths" => Ok(Self::Synths),
            "strings" => Ok(Self::Strings),
            "brass" => Ok(Self::Brass),
            "woodwinds" => Ok(Self::Woodwinds),
            "percussion" => Ok(Self::Percussion),
            "fx_sfx" => Ok(Self::FxSfx),
            "ambience" => Ok(Self::Ambience),
            "click_guide" => Ok(Self::ClickGuide),
            "dialogue" => Ok(Self::Dialogue),
            "custom" => Ok(Self::Custom),
            other => Err(DeliveryError::new(
                DeliveryErrorKind::FormatParseError,
                "category",
                format!("未知分轨类别 {other}"),
            )),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MasterMix => "最终母带",
            Self::Instrumental => "伴奏母带",
            Self::Acapella => "纯人声",
            Self::Drums => "鼓组",
            Self::Bass => "贝斯",
            Self::Vocals => "主唱",
            Self::BackingVocals => "和声",
            Self::Guitars => "吉他",
            Self::Keys => "键盘",
            Self::Synths => "合成器",
            Self::Strings => "弦乐",
            Self::Brass => "铜管",
            Self::Woodwinds => "木管",
            Self::Percussion => "打击乐",
            Self::FxSfx => "音效",
            Self::Ambience => "环境声",
            Self::ClickGuide => "节拍引导",
            Self::Dialogue => "对白",
            Self::Custom => "自定义",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AudioContainerFormat {
    WavBwf,
    WavRf64,
    Aiff,
    Flac,
    AdmBwf,
    DdpImage,
}

impl AudioContainerFormat {
    pub fn code(self) -> &'static str {
        match self {
            Self::WavBwf => "wav_bwf",
            Self::WavRf64 => "wav_rf64",
            Self::Aiff => "aiff",
            Self::Flac => "flac",
            Self::AdmBwf => "adm_bwf",
            Self::DdpImage => "ddp_image",
        }
    }

    pub fn from_code(raw: &str) -> Result<Self, DeliveryError> {
        match raw.trim() {
            "wav_bwf" => Ok(Self::WavBwf),
            "wav_rf64" => Ok(Self::WavRf64),
            "aiff" => Ok(Self::Aiff),
            "flac" => Ok(Self::Flac),
            "adm_bwf" => Ok(Self::AdmBwf),
            "ddp_image" => Ok(Self::DdpImage),
            other => Err(DeliveryError::new(
                DeliveryErrorKind::FormatParseError,
                "format",
                format!("未知音频容器格式 {other}"),
            )),
        }
    }

    pub fn default_extension(self) -> &'static str {
        match self {
            Self::WavBwf | Self::WavRf64 | Self::AdmBwf => "wav",
            Self::Aiff => "aiff",
            Self::Flac => "flac",
            Self::DdpImage => "dat",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum BitDepth {
    Int16,
    Int24,
    Float32,
    Float64,
}

impl BitDepth {
    pub fn bits(self) -> u16 {
        match self {
            Self::Int16 => 16,
            Self::Int24 => 24,
            Self::Float32 => 32,
            Self::Float64 => 64,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Int16 => "int16",
            Self::Int24 => "int24",
            Self::Float32 => "float32",
            Self::Float64 => "float64",
        }
    }

    pub fn from_code(raw: &str) -> Result<Self, DeliveryError> {
        match raw.trim() {
            "int16" => Ok(Self::Int16),
            "int24" => Ok(Self::Int24),
            "float32" => Ok(Self::Float32),
            "float64" => Ok(Self::Float64),
            other => Err(DeliveryError::new(
                DeliveryErrorKind::FormatParseError,
                "bit_depth",
                format!("未知采样位深 {other}"),
            )),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelLayout {
    Mono,
    Stereo,
    Lcr,
    Surround51,
    Surround71,
    Atmos714,
    Custom(u16),
}

impl ChannelLayout {
    pub fn channel_count(self) -> u16 {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::Lcr => 3,
            Self::Surround51 => 6,
            Self::Surround71 => 8,
            Self::Atmos714 => 12,
            Self::Custom(n) => n,
        }
    }

    pub fn code(self) -> String {
        match self {
            Self::Mono => "mono".to_string(),
            Self::Stereo => "stereo".to_string(),
            Self::Lcr => "lcr".to_string(),
            Self::Surround51 => "5.1".to_string(),
            Self::Surround71 => "7.1".to_string(),
            Self::Atmos714 => "7.1.4".to_string(),
            Self::Custom(n) => format!("custom:{n}"),
        }
    }

    pub fn from_code(raw: &str) -> Result<Self, DeliveryError> {
        match raw.trim() {
            "mono" => Ok(Self::Mono),
            "stereo" => Ok(Self::Stereo),
            "lcr" => Ok(Self::Lcr),
            "5.1" => Ok(Self::Surround51),
            "7.1" => Ok(Self::Surround71),
            "7.1.4" => Ok(Self::Atmos714),
            other => {
                if let Some(rest) = other.strip_prefix("custom:") {
                    let count = rest.parse::<u16>().map_err(|_| {
                        DeliveryError::new(
                            DeliveryErrorKind::FormatParseError,
                            "channels",
                            format!("自定义声道数无效 {other}"),
                        )
                    })?;
                    if count == 0 {
                        return Err(DeliveryError::new(
                            DeliveryErrorKind::InvalidParameter,
                            "channels",
                            "声道数不能为 0",
                        ));
                    }
                    Ok(Self::Custom(count))
                } else {
                    Err(DeliveryError::new(
                        DeliveryErrorKind::FormatParseError,
                        "channels",
                        format!("未知声道布局 {other}"),
                    ))
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DitherProfile {
    None,
    TriangularPdf,
    NoiseShapedMild,
    NoiseShapedAggressive,
    PowR1,
    PowR2,
    PowR3,
}

impl DitherProfile {
    pub fn code(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::TriangularPdf => "tpdf",
            Self::NoiseShapedMild => "ns_mild",
            Self::NoiseShapedAggressive => "ns_aggressive",
            Self::PowR1 => "powr1",
            Self::PowR2 => "powr2",
            Self::PowR3 => "powr3",
        }
    }

    pub fn from_code(raw: &str) -> Result<Self, DeliveryError> {
        match raw.trim() {
            "none" => Ok(Self::None),
            "tpdf" => Ok(Self::TriangularPdf),
            "ns_mild" => Ok(Self::NoiseShapedMild),
            "ns_aggressive" => Ok(Self::NoiseShapedAggressive),
            "powr1" => Ok(Self::PowR1),
            "powr2" => Ok(Self::PowR2),
            "powr3" => Ok(Self::PowR3),
            other => Err(DeliveryError::new(
                DeliveryErrorKind::FormatParseError,
                "dither",
                format!("未知抖动配置 {other}"),
            )),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TimecodeRate {
    Fps23976,
    Fps24,
    Fps25,
    Fps2997Df,
    Fps2997Ndf,
    Fps30,
    Fps50,
    Fps5994,
    Fps60,
}

impl TimecodeRate {
    pub fn code(self) -> &'static str {
        match self {
            Self::Fps23976 => "23.976",
            Self::Fps24 => "24",
            Self::Fps25 => "25",
            Self::Fps2997Df => "29.97df",
            Self::Fps2997Ndf => "29.97ndf",
            Self::Fps30 => "30",
            Self::Fps50 => "50",
            Self::Fps5994 => "59.94",
            Self::Fps60 => "60",
        }
    }

    pub fn from_code(raw: &str) -> Result<Self, DeliveryError> {
        match raw.trim() {
            "23.976" => Ok(Self::Fps23976),
            "24" => Ok(Self::Fps24),
            "25" => Ok(Self::Fps25),
            "29.97df" => Ok(Self::Fps2997Df),
            "29.97ndf" => Ok(Self::Fps2997Ndf),
            "30" => Ok(Self::Fps30),
            "50" => Ok(Self::Fps50),
            "59.94" => Ok(Self::Fps5994),
            "60" => Ok(Self::Fps60),
            other => Err(DeliveryError::new(
                DeliveryErrorKind::FormatParseError,
                "timecode_rate",
                format!("未知时间码帧率 {other}"),
            )),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StemDeliveryEntry {
    pub stem_id: StemId,
    pub category: StemCategory,
    pub title: String,
    pub relative_path: DeliveryPath,
    pub format: AudioContainerFormat,
    pub sample_rate_hz: u32,
    pub bit_depth: BitDepth,
    pub channels: ChannelLayout,
    pub frame_count: u64,
    pub byte_size: u64,
    pub sha256: Sha256Digest,
    pub crc32: Crc32Checksum,
    pub dither: DitherProfile,
    pub timecode_rate: Option<TimecodeRate>,
    pub start_offset_frames: u64,
    pub is_primary_master: bool,
    pub tags: BTreeSet<String>,
    pub metadata: BTreeMap<String, String>,
}

impl StemDeliveryEntry {
    pub fn validate(&self) -> Result<(), DeliveryError> {
        let _ = validate_text_field(&self.title, "title", MAX_TITLE_LEN)?;
        if self.sample_rate_hz < 8_000 || self.sample_rate_hz > 384_000 {
            return Err(DeliveryError::new(
                DeliveryErrorKind::InvalidParameter,
                "sample_rate_hz",
                "采样率必须位于 8000 至 384000 Hz 之间",
            ));
        }
        if self.channels.channel_count() == 0 {
            return Err(DeliveryError::new(
                DeliveryErrorKind::InvalidParameter,
                "channels",
                "声道数必须大于 0",
            ));
        }
        if self.frame_count == 0 {
            return Err(DeliveryError::new(
                DeliveryErrorKind::InvalidParameter,
                "frame_count",
                "音频帧数必须大于 0",
            ));
        }
        if self.byte_size == 0 {
            return Err(DeliveryError::new(
                DeliveryErrorKind::InvalidParameter,
                "byte_size",
                "文件字节数必须大于 0",
            ));
        }
        Ok(())
    }

    pub fn duration_ms(&self) -> u64 {
        if self.sample_rate_hz == 0 {
            return 0;
        }
        self.frame_count
            .saturating_mul(1000)
            .checked_div(u64::from(self.sample_rate_hz))
            .unwrap_or(0)
    }

    pub fn estimated_pcm_bytes(&self) -> u64 {
        let bytes_per_sample = u64::from(self.bit_depth.bits()) / 8;
        self.frame_count
            .saturating_mul(u64::from(self.channels.channel_count()))
            .saturating_mul(bytes_per_sample)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LoudnessStandard {
    EbuR128Broadcast,
    StreamingSpotify,
    StreamingAppleMusic,
    StreamingYoutube,
    StreamingTidal,
    CdMaster,
    FilmAtmos,
    Custom,
}

impl LoudnessStandard {
    pub fn code(self) -> &'static str {
        match self {
            Self::EbuR128Broadcast => "ebu_r128",
            Self::StreamingSpotify => "spotify",
            Self::StreamingAppleMusic => "apple_music",
            Self::StreamingYoutube => "youtube",
            Self::StreamingTidal => "tidal",
            Self::CdMaster => "cd_master",
            Self::FilmAtmos => "film_atmos",
            Self::Custom => "custom",
        }
    }

    pub fn from_code(raw: &str) -> Result<Self, DeliveryError> {
        match raw.trim() {
            "ebu_r128" => Ok(Self::EbuR128Broadcast),
            "spotify" => Ok(Self::StreamingSpotify),
            "apple_music" => Ok(Self::StreamingAppleMusic),
            "youtube" => Ok(Self::StreamingYoutube),
            "tidal" => Ok(Self::StreamingTidal),
            "cd_master" => Ok(Self::CdMaster),
            "film_atmos" => Ok(Self::FilmAtmos),
            "custom" => Ok(Self::Custom),
            other => Err(DeliveryError::new(
                DeliveryErrorKind::FormatParseError,
                "target_standard",
                format!("未知响度标准 {other}"),
            )),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::EbuR128Broadcast => "EBU R128 广播规范",
            Self::StreamingSpotify => "Spotify 流媒体规范",
            Self::StreamingAppleMusic => "Apple Music 流媒体规范",
            Self::StreamingYoutube => "YouTube 流媒体规范",
            Self::StreamingTidal => "TIDAL 流媒体规范",
            Self::CdMaster => "CD 母带发行规范",
            Self::FilmAtmos => "杜比全景声影院规范",
            Self::Custom => "自定义响度规范",
        }
    }

    pub fn default_target(self) -> LoudnessTarget {
        match self {
            Self::EbuR128Broadcast => LoudnessTarget {
                standard: self,
                integrated_target_mlufs: -23_000,
                integrated_tolerance_mlu: 1_000,
                true_peak_ceiling_mdb_tp: -1_000,
                lra_min_mlu: 2_000,
                lra_max_mlu: 18_000,
                short_term_max_mlufs: -18_000,
                momentary_max_mlufs: -15_000,
                max_dc_offset_ppm: 500,
                min_phase_correlation_milli: 0,
                allow_clipped_samples: 0,
            },
            Self::StreamingSpotify => LoudnessTarget {
                standard: self,
                integrated_target_mlufs: -14_000,
                integrated_tolerance_mlu: 1_000,
                true_peak_ceiling_mdb_tp: -1_000,
                lra_min_mlu: 1_000,
                lra_max_mlu: 20_000,
                short_term_max_mlufs: -8_000,
                momentary_max_mlufs: -5_000,
                max_dc_offset_ppm: 500,
                min_phase_correlation_milli: -100,
                allow_clipped_samples: 0,
            },
            Self::StreamingAppleMusic => LoudnessTarget {
                standard: self,
                integrated_target_mlufs: -16_000,
                integrated_tolerance_mlu: 1_000,
                true_peak_ceiling_mdb_tp: -1_000,
                lra_min_mlu: 1_500,
                lra_max_mlu: 20_000,
                short_term_max_mlufs: -9_000,
                momentary_max_mlufs: -6_000,
                max_dc_offset_ppm: 400,
                min_phase_correlation_milli: 0,
                allow_clipped_samples: 0,
            },
            Self::StreamingYoutube | Self::StreamingTidal => LoudnessTarget {
                standard: self,
                integrated_target_mlufs: -14_000,
                integrated_tolerance_mlu: 1_500,
                true_peak_ceiling_mdb_tp: -1_000,
                lra_min_mlu: 1_000,
                lra_max_mlu: 20_000,
                short_term_max_mlufs: -8_000,
                momentary_max_mlufs: -5_000,
                max_dc_offset_ppm: 500,
                min_phase_correlation_milli: -100,
                allow_clipped_samples: 0,
            },
            Self::CdMaster => LoudnessTarget {
                standard: self,
                integrated_target_mlufs: -9_000,
                integrated_tolerance_mlu: 3_000,
                true_peak_ceiling_mdb_tp: -300,
                lra_min_mlu: 1_000,
                lra_max_mlu: 16_000,
                short_term_max_mlufs: -5_000,
                momentary_max_mlufs: -3_000,
                max_dc_offset_ppm: 300,
                min_phase_correlation_milli: 0,
                allow_clipped_samples: 0,
            },
            Self::FilmAtmos => LoudnessTarget {
                standard: self,
                integrated_target_mlufs: -24_000,
                integrated_tolerance_mlu: 2_000,
                true_peak_ceiling_mdb_tp: -2_000,
                lra_min_mlu: 4_000,
                lra_max_mlu: 28_000,
                short_term_max_mlufs: -16_000,
                momentary_max_mlufs: -12_000,
                max_dc_offset_ppm: 300,
                min_phase_correlation_milli: 0,
                allow_clipped_samples: 0,
            },
            Self::Custom => LoudnessTarget {
                standard: self,
                integrated_target_mlufs: -14_000,
                integrated_tolerance_mlu: 2_000,
                true_peak_ceiling_mdb_tp: -1_000,
                lra_min_mlu: 1_000,
                lra_max_mlu: 24_000,
                short_term_max_mlufs: -8_000,
                momentary_max_mlufs: -4_000,
                max_dc_offset_ppm: 1_000,
                min_phase_correlation_milli: -200,
                allow_clipped_samples: 0,
            },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoudnessTarget {
    pub standard: LoudnessStandard,
    pub integrated_target_mlufs: i32,
    pub integrated_tolerance_mlu: i32,
    pub true_peak_ceiling_mdb_tp: i32,
    pub lra_min_mlu: u32,
    pub lra_max_mlu: u32,
    pub short_term_max_mlufs: i32,
    pub momentary_max_mlufs: i32,
    pub max_dc_offset_ppm: u32,
    pub min_phase_correlation_milli: i32,
    pub allow_clipped_samples: u32,
}

impl LoudnessTarget {
    pub fn validate(&self) -> Result<(), DeliveryError> {
        if self.integrated_tolerance_mlu <= 0 {
            return Err(DeliveryError::new(
                DeliveryErrorKind::InvalidParameter,
                "integrated_tolerance_mlu",
                "积分响度容差必须大于 0",
            ));
        }
        if self.lra_min_mlu > self.lra_max_mlu {
            return Err(DeliveryError::new(
                DeliveryErrorKind::InvalidParameter,
                "lra_min_mlu",
                "响度范围下限不能高于上限",
            ));
        }
        if self.min_phase_correlation_milli < -1000 || self.min_phase_correlation_milli > 1000 {
            return Err(DeliveryError::new(
                DeliveryErrorKind::InvalidParameter,
                "min_phase_correlation_milli",
                "相位相关系数下限必须位于 -1000 至 1000 之间",
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoudnessMeasurement {
    pub integrated_mlufs: i32,
    pub true_peak_mdb_tp: i32,
    pub sample_peak_mdb_fs: i32,
    pub short_term_max_mlufs: i32,
    pub momentary_max_mlufs: i32,
    pub loudness_range_mlu: u32,
    pub crest_factor_mdb: i32,
    pub dc_offset_ppm: u32,
    pub phase_correlation_milli: i32,
    pub clipped_samples: u32,
    pub silence_head_ms: u32,
    pub silence_tail_ms: u32,
    pub duration_ms: u64,
    pub measured_at_unix_sec: u64,
}

impl LoudnessMeasurement {
    pub fn validate(&self) -> Result<(), DeliveryError> {
        if self.phase_correlation_milli < -1000 || self.phase_correlation_milli > 1000 {
            return Err(DeliveryError::new(
                DeliveryErrorKind::InvalidParameter,
                "phase_correlation_milli",
                "实测相位相关系数必须位于 -1000 至 1000 之间",
            ));
        }
        if self.measured_at_unix_sec == 0 {
            return Err(DeliveryError::new(
                DeliveryErrorKind::TimestampError,
                "measured_at_unix_sec",
                "测量时间戳不能为 0",
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AcceptanceSeverity {
    Pass,
    Warning,
    Fail,
}

impl AcceptanceSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Pass => "通过",
            Self::Warning => "告警",
            Self::Fail => "失败",
        }
    }

    pub fn merge(self, other: Self) -> Self {
        if self >= other { self } else { other }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AcceptanceFinding {
    pub code: String,
    pub severity: AcceptanceSeverity,
    pub metric_name: String,
    pub measured_text: String,
    pub threshold_text: String,
    pub message_zh: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StemLoudnessReport {
    pub stem_id: StemId,
    pub standard: LoudnessStandard,
    pub measurement: LoudnessMeasurement,
    pub severity: AcceptanceSeverity,
    pub findings: Vec<AcceptanceFinding>,
    pub compliant: bool,
}

pub fn format_milli_db(milli: i32) -> String {
    let abs = i64::from(milli).abs();
    let whole = abs / 1000;
    let frac = abs % 1000;
    if milli < 0 {
        format!("-{whole}.{frac:03}")
    } else {
        format!("{whole}.{frac:03}")
    }
}

pub fn evaluate_stem_loudness(
    stem_id: &StemId,
    target: &LoudnessTarget,
    measurement: &LoudnessMeasurement,
) -> Result<StemLoudnessReport, DeliveryError> {
    target.validate()?;
    measurement.validate()?;
    let mut findings = Vec::new();
    let mut overall = AcceptanceSeverity::Pass;

    let diff =
        (i64::from(measurement.integrated_mlufs) - i64::from(target.integrated_target_mlufs)).abs();
    if diff > i64::from(target.integrated_tolerance_mlu) {
        let sev = if diff > i64::from(target.integrated_tolerance_mlu) * 2 {
            AcceptanceSeverity::Fail
        } else {
            AcceptanceSeverity::Warning
        };
        overall = overall.merge(sev);
        findings.push(AcceptanceFinding {
            code: "LOUDNESS_INTEGRATED_DEVIATION".to_string(),
            severity: sev,
            metric_name: "积分响度(LUFS)".to_string(),
            measured_text: format_milli_db(measurement.integrated_mlufs),
            threshold_text: format!(
                "{} ± {}",
                format_milli_db(target.integrated_target_mlufs),
                format_milli_db(target.integrated_tolerance_mlu)
            ),
            message_zh: "积分响度超出目标容差范围".to_string(),
        });
    }

    if measurement.true_peak_mdb_tp > target.true_peak_ceiling_mdb_tp {
        overall = overall.merge(AcceptanceSeverity::Fail);
        findings.push(AcceptanceFinding {
            code: "TRUE_PEAK_EXCEEDED".to_string(),
            severity: AcceptanceSeverity::Fail,
            metric_name: "真实峰值(dBTP)".to_string(),
            measured_text: format_milli_db(measurement.true_peak_mdb_tp),
            threshold_text: format!("<= {}", format_milli_db(target.true_peak_ceiling_mdb_tp)),
            message_zh: "真实峰值突破安全上限，存在编码削波风险".to_string(),
        });
    }

    if measurement.loudness_range_mlu < target.lra_min_mlu
        || measurement.loudness_range_mlu > target.lra_max_mlu
    {
        overall = overall.merge(AcceptanceSeverity::Warning);
        findings.push(AcceptanceFinding {
            code: "LRA_OUT_OF_RANGE".to_string(),
            severity: AcceptanceSeverity::Warning,
            metric_name: "响度动态范围(LU)".to_string(),
            measured_text: format_milli_db(measurement.loudness_range_mlu as i32),
            threshold_text: format!(
                "{}..{}",
                format_milli_db(target.lra_min_mlu as i32),
                format_milli_db(target.lra_max_mlu as i32)
            ),
            message_zh: "响度动态范围超出建议区间".to_string(),
        });
    }

    if measurement.short_term_max_mlufs > target.short_term_max_mlufs {
        overall = overall.merge(AcceptanceSeverity::Warning);
        findings.push(AcceptanceFinding {
            code: "SHORT_TERM_LOUDNESS_HIGH".to_string(),
            severity: AcceptanceSeverity::Warning,
            metric_name: "最大短期响度(LUFS)".to_string(),
            measured_text: format_milli_db(measurement.short_term_max_mlufs),
            threshold_text: format!("<= {}", format_milli_db(target.short_term_max_mlufs)),
            message_zh: "短期响度峰值偏高".to_string(),
        });
    }

    if measurement.momentary_max_mlufs > target.momentary_max_mlufs {
        overall = overall.merge(AcceptanceSeverity::Warning);
        findings.push(AcceptanceFinding {
            code: "MOMENTARY_LOUDNESS_HIGH".to_string(),
            severity: AcceptanceSeverity::Warning,
            metric_name: "最大瞬时响度(LUFS)".to_string(),
            measured_text: format_milli_db(measurement.momentary_max_mlufs),
            threshold_text: format!("<= {}", format_milli_db(target.momentary_max_mlufs)),
            message_zh: "瞬时响度峰值偏高".to_string(),
        });
    }

    if measurement.dc_offset_ppm > target.max_dc_offset_ppm {
        overall = overall.merge(AcceptanceSeverity::Warning);
        findings.push(AcceptanceFinding {
            code: "DC_OFFSET_HIGH".to_string(),
            severity: AcceptanceSeverity::Warning,
            metric_name: "直流偏移(ppm)".to_string(),
            measured_text: measurement.dc_offset_ppm.to_string(),
            threshold_text: format!("<= {}", target.max_dc_offset_ppm),
            message_zh: "直流偏移偏高，建议增加高通隔直处理".to_string(),
        });
    }

    if measurement.phase_correlation_milli < target.min_phase_correlation_milli {
        overall = overall.merge(AcceptanceSeverity::Fail);
        findings.push(AcceptanceFinding {
            code: "PHASE_CORRELATION_LOW".to_string(),
            severity: AcceptanceSeverity::Fail,
            metric_name: "相位相关系数".to_string(),
            measured_text: format_milli_db(measurement.phase_correlation_milli),
            threshold_text: format!(">= {}", format_milli_db(target.min_phase_correlation_milli)),
            message_zh: "立体声相位相关性过低，存在单声道抵消风险".to_string(),
        });
    }

    if measurement.clipped_samples > target.allow_clipped_samples {
        overall = overall.merge(AcceptanceSeverity::Fail);
        findings.push(AcceptanceFinding {
            code: "CLIPPED_SAMPLES_DETECTED".to_string(),
            severity: AcceptanceSeverity::Fail,
            metric_name: "削波采样数".to_string(),
            measured_text: measurement.clipped_samples.to_string(),
            threshold_text: format!("<= {}", target.allow_clipped_samples),
            message_zh: "检测到超出允许阈值的削波采样点".to_string(),
        });
    }

    let compliant = overall != AcceptanceSeverity::Fail;
    Ok(StemLoudnessReport {
        stem_id: stem_id.clone(),
        standard: target.standard,
        measurement: measurement.clone(),
        severity: overall,
        findings,
        compliant,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoudnessAcceptanceReport {
    pub report_id: ReportId,
    pub project_id: ProjectId,
    pub manifest_id: ManifestId,
    pub standard: LoudnessStandard,
    pub created_at_unix_sec: u64,
    pub stem_reports: BTreeMap<StemId, StemLoudnessReport>,
    pub overall_severity: AcceptanceSeverity,
    pub pass_count: usize,
    pub warning_count: usize,
    pub fail_count: usize,
    pub compliant: bool,
}

impl LoudnessAcceptanceReport {
    pub fn canonical_payload(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "REPORT-V1\nreport_id={}\nproject_id={}\nmanifest_id={}\nstandard={}\ncreated_at={}\noverall={}\n",
            self.report_id,
            self.project_id,
            self.manifest_id,
            self.standard.code(),
            self.created_at_unix_sec,
            self.overall_severity.label_zh()
        ));
        for (stem_id, report) in &self.stem_reports {
            out.push_str(&format!(
                "stem={}|int={}|tp={}|lra={}|phase={}|clip={}|sev={}\n",
                stem_id,
                report.measurement.integrated_mlufs,
                report.measurement.true_peak_mdb_tp,
                report.measurement.loudness_range_mlu,
                report.measurement.phase_correlation_milli,
                report.measurement.clipped_samples,
                report.severity.label_zh()
            ));
        }
        out
    }

    pub fn canonical_sha256(&self) -> Sha256Digest {
        Sha256Digest::compute(self.canonical_payload().as_bytes())
    }
}

pub fn build_loudness_acceptance_report(
    report_id: ReportId,
    manifest: &DeliveryManifest,
    target: &LoudnessTarget,
    measurements: &BTreeMap<StemId, LoudnessMeasurement>,
    created_at_unix_sec: u64,
) -> Result<LoudnessAcceptanceReport, DeliveryError> {
    if created_at_unix_sec == 0 {
        return Err(DeliveryError::new(
            DeliveryErrorKind::TimestampError,
            "created_at_unix_sec",
            "响度验收报告时间戳不能为 0",
        ));
    }
    target.validate()?;
    let mut stem_reports = BTreeMap::new();
    let mut overall = AcceptanceSeverity::Pass;
    let mut pass_count = 0usize;
    let mut warning_count = 0usize;
    let mut fail_count = 0usize;

    for stem_id in manifest.stems.keys() {
        let measurement = measurements.get(stem_id).ok_or_else(|| {
            DeliveryError::new(
                DeliveryErrorKind::MissingEntry,
                "measurements",
                format!("缺少分轨 {stem_id} 的响度实测数据"),
            )
        })?;
        let report = evaluate_stem_loudness(stem_id, target, measurement)?;
        overall = overall.merge(report.severity);
        match report.severity {
            AcceptanceSeverity::Pass => pass_count += 1,
            AcceptanceSeverity::Warning => warning_count += 1,
            AcceptanceSeverity::Fail => fail_count += 1,
        }
        stem_reports.insert(stem_id.clone(), report);
    }

    Ok(LoudnessAcceptanceReport {
        report_id,
        project_id: manifest.project_id.clone(),
        manifest_id: manifest.manifest_id.clone(),
        standard: target.standard,
        created_at_unix_sec,
        stem_reports,
        overall_severity: overall,
        pass_count,
        warning_count,
        fail_count,
        compliant: fail_count == 0,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SignatureAlgorithm {
    HmacSha256,
}

impl SignatureAlgorithm {
    pub fn code(self) -> &'static str {
        match self {
            Self::HmacSha256 => "hmac_sha256",
        }
    }

    pub fn from_code(raw: &str) -> Result<Self, DeliveryError> {
        match raw.trim() {
            "hmac_sha256" => Ok(Self::HmacSha256),
            other => Err(DeliveryError::new(
                DeliveryErrorKind::FormatParseError,
                "algorithm",
                format!("不支持的签名算法 {other}"),
            )),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArchiveSignature {
    pub key_id: KeyId,
    pub algorithm: SignatureAlgorithm,
    pub signer_name: String,
    pub signer_role: String,
    pub signed_at_unix_sec: u64,
    pub payload_sha256: Sha256Digest,
    pub signature_hex: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyStatus {
    Active,
    Rotated,
    Revoked,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyRecord {
    pub key_id: KeyId,
    pub owner: String,
    pub role: String,
    pub status: KeyStatus,
    pub created_at_unix_sec: u64,
    pub expires_at_unix_sec: Option<u64>,
    secret: Vec<u8>,
}

impl KeyRecord {
    pub fn new(
        key_id: KeyId,
        owner: impl AsRef<str>,
        role: impl AsRef<str>,
        secret: Vec<u8>,
        created_at_unix_sec: u64,
        expires_at_unix_sec: Option<u64>,
    ) -> Result<Self, DeliveryError> {
        if secret.len() < 16 {
            return Err(DeliveryError::new(
                DeliveryErrorKind::InvalidParameter,
                "secret",
                "签名密钥长度不能少于 16 字节",
            ));
        }
        if created_at_unix_sec == 0 {
            return Err(DeliveryError::new(
                DeliveryErrorKind::TimestampError,
                "created_at_unix_sec",
                "密钥创建时间戳不能为 0",
            ));
        }
        if let Some(exp) = expires_at_unix_sec
            && exp <= created_at_unix_sec
        {
            return Err(DeliveryError::new(
                DeliveryErrorKind::TimestampError,
                "expires_at_unix_sec",
                "密钥过期时间必须晚于创建时间",
            ));
        }
        Ok(Self {
            key_id,
            owner: validate_text_field(owner.as_ref(), "owner", MAX_TITLE_LEN)?,
            role: validate_text_field(role.as_ref(), "role", MAX_TITLE_LEN)?,
            status: KeyStatus::Active,
            created_at_unix_sec,
            expires_at_unix_sec,
            secret,
        })
    }

    pub fn is_usable_at(&self, now_unix_sec: u64) -> bool {
        if self.status != KeyStatus::Active {
            return false;
        }
        if now_unix_sec < self.created_at_unix_sec {
            return false;
        }
        if let Some(exp) = self.expires_at_unix_sec
            && now_unix_sec >= exp
        {
            return false;
        }
        true
    }
}

#[derive(Clone, Debug, Default)]
pub struct KeyRing {
    keys: BTreeMap<KeyId, KeyRecord>,
}

impl KeyRing {
    pub fn new() -> Self {
        Self {
            keys: BTreeMap::new(),
        }
    }

    pub fn register_key(&mut self, record: KeyRecord) -> Result<(), DeliveryError> {
        if self.keys.contains_key(&record.key_id) {
            return Err(DeliveryError::new(
                DeliveryErrorKind::DuplicateEntry,
                "key_id",
                format!("密钥 {} 已存在", record.key_id),
            ));
        }
        self.keys.insert(record.key_id.clone(), record);
        Ok(())
    }

    pub fn revoke_key(&mut self, key_id: &KeyId) -> Result<(), DeliveryError> {
        let record = self.keys.get_mut(key_id).ok_or_else(|| {
            DeliveryError::new(
                DeliveryErrorKind::MissingEntry,
                "key_id",
                format!("未找到密钥 {key_id}"),
            )
        })?;
        record.status = KeyStatus::Revoked;
        Ok(())
    }

    pub fn rotate_key(
        &mut self,
        old_key_id: &KeyId,
        replacement: KeyRecord,
    ) -> Result<(), DeliveryError> {
        if !self.keys.contains_key(old_key_id) {
            return Err(DeliveryError::new(
                DeliveryErrorKind::MissingEntry,
                "old_key_id",
                format!("待轮换的旧密钥 {old_key_id} 不存在"),
            ));
        }
        if self.keys.contains_key(&replacement.key_id) {
            return Err(DeliveryError::new(
                DeliveryErrorKind::DuplicateEntry,
                "key_id",
                format!("新密钥 {} 已存在", replacement.key_id),
            ));
        }
        if let Some(old) = self.keys.get_mut(old_key_id) {
            old.status = KeyStatus::Rotated;
        }
        self.keys.insert(replacement.key_id.clone(), replacement);
        Ok(())
    }

    pub fn get_key(&self, key_id: &KeyId) -> Option<&KeyRecord> {
        self.keys.get(key_id)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ManifestLifecycleState {
    Draft,
    Frozen,
    Verified,
    Signed,
    Archived,
    Revoked,
}

impl ManifestLifecycleState {
    pub fn code(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Frozen => "frozen",
            Self::Verified => "verified",
            Self::Signed => "signed",
            Self::Archived => "archived",
            Self::Revoked => "revoked",
        }
    }

    pub fn from_code(raw: &str) -> Result<Self, DeliveryError> {
        match raw.trim() {
            "draft" => Ok(Self::Draft),
            "frozen" => Ok(Self::Frozen),
            "verified" => Ok(Self::Verified),
            "signed" => Ok(Self::Signed),
            "archived" => Ok(Self::Archived),
            "revoked" => Ok(Self::Revoked),
            other => Err(DeliveryError::new(
                DeliveryErrorKind::FormatParseError,
                "state",
                format!("未知清单状态 {other}"),
            )),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Draft => "草稿",
            Self::Frozen => "已冻结",
            Self::Verified => "已校验",
            Self::Signed => "已签名",
            Self::Archived => "已归档",
            Self::Revoked => "已吊销",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeliveryManifest {
    pub manifest_id: ManifestId,
    pub project_id: ProjectId,
    pub project_title: String,
    pub schema_version: u32,
    pub revision: u32,
    pub state: ManifestLifecycleState,
    pub created_at_unix_sec: u64,
    pub updated_at_unix_sec: u64,
    pub author: String,
    pub client_name: String,
    pub target_standard: LoudnessStandard,
    pub stems: BTreeMap<StemId, StemDeliveryEntry>,
    path_index: BTreeMap<String, StemId>,
    pub notes: BTreeMap<String, String>,
    pub signatures: Vec<ArchiveSignature>,
}

impl DeliveryManifest {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        manifest_id: ManifestId,
        project_id: ProjectId,
        project_title: impl AsRef<str>,
        author: impl AsRef<str>,
        client_name: impl AsRef<str>,
        target_standard: LoudnessStandard,
        created_at_unix_sec: u64,
    ) -> Result<Self, DeliveryError> {
        if created_at_unix_sec == 0 {
            return Err(DeliveryError::new(
                DeliveryErrorKind::TimestampError,
                "created_at_unix_sec",
                "清单创建时间戳不能为 0",
            ));
        }
        Ok(Self {
            manifest_id,
            project_id,
            project_title: validate_text_field(
                project_title.as_ref(),
                "project_title",
                MAX_TITLE_LEN,
            )?,
            schema_version: SCHEMA_VERSION_V1,
            revision: 1,
            state: ManifestLifecycleState::Draft,
            created_at_unix_sec,
            updated_at_unix_sec: created_at_unix_sec,
            author: validate_text_field(author.as_ref(), "author", MAX_TITLE_LEN)?,
            client_name: validate_text_field(client_name.as_ref(), "client_name", MAX_TITLE_LEN)?,
            target_standard,
            stems: BTreeMap::new(),
            path_index: BTreeMap::new(),
            notes: BTreeMap::new(),
            signatures: Vec::new(),
        })
    }

    fn ensure_mutable(&self) -> Result<(), DeliveryError> {
        if self.state != ManifestLifecycleState::Draft {
            return Err(DeliveryError::new(
                DeliveryErrorKind::ArchiveStateError,
                "state",
                format!("清单当前处于 {} 状态，禁止修改分轨", self.state.label_zh()),
            ));
        }
        Ok(())
    }

    pub fn add_stem(&mut self, entry: StemDeliveryEntry, now: u64) -> Result<(), DeliveryError> {
        self.ensure_mutable()?;
        entry.validate()?;
        if self.stems.len() >= MAX_STEMS_PER_MANIFEST {
            return Err(DeliveryError::new(
                DeliveryErrorKind::CapacityExceeded,
                "stems",
                format!("分轨数量已达上限 {MAX_STEMS_PER_MANIFEST}"),
            ));
        }
        if self.stems.contains_key(&entry.stem_id) {
            return Err(DeliveryError::new(
                DeliveryErrorKind::DuplicateEntry,
                "stem_id",
                format!("分轨 {} 已存在于清单中", entry.stem_id),
            ));
        }
        let path_key = entry.relative_path.as_str().to_string();
        if self.path_index.contains_key(&path_key) {
            return Err(DeliveryError::new(
                DeliveryErrorKind::DuplicateEntry,
                "relative_path",
                format!("路径 {path_key} 已被其他分轨占用"),
            ));
        }
        self.path_index.insert(path_key, entry.stem_id.clone());
        self.stems.insert(entry.stem_id.clone(), entry);
        self.bump_revision(now);
        Ok(())
    }

    pub fn remove_stem(
        &mut self,
        stem_id: &StemId,
        now: u64,
    ) -> Result<StemDeliveryEntry, DeliveryError> {
        self.ensure_mutable()?;
        let removed = self.stems.remove(stem_id).ok_or_else(|| {
            DeliveryError::new(
                DeliveryErrorKind::MissingEntry,
                "stem_id",
                format!("未找到待移除分轨 {stem_id}"),
            )
        })?;
        self.path_index.remove(removed.relative_path.as_str());
        self.bump_revision(now);
        Ok(removed)
    }

    pub fn set_note(
        &mut self,
        key: impl AsRef<str>,
        value: impl AsRef<str>,
        now: u64,
    ) -> Result<(), DeliveryError> {
        self.ensure_mutable()?;
        if self.notes.len() >= MAX_NOTES_PER_MANIFEST && !self.notes.contains_key(key.as_ref()) {
            return Err(DeliveryError::new(
                DeliveryErrorKind::CapacityExceeded,
                "notes",
                format!("备注条目已达上限 {MAX_NOTES_PER_MANIFEST}"),
            ));
        }
        let k = validate_identifier(key.as_ref(), "note_key")?;
        let v = validate_text_field(value.as_ref(), "note_value", MAX_TITLE_LEN * 2)?;
        self.notes.insert(k, v);
        self.bump_revision(now);
        Ok(())
    }

    pub fn get_stem(&self, stem_id: &StemId) -> Option<&StemDeliveryEntry> {
        self.stems.get(stem_id)
    }

    pub fn get_by_path(&self, path: &str) -> Option<&StemDeliveryEntry> {
        let id = self.path_index.get(path)?;
        self.stems.get(id)
    }

    pub fn total_bytes(&self) -> u64 {
        self.stems
            .values()
            .fold(0u64, |acc, s| acc.saturating_add(s.byte_size))
    }

    pub fn primary_masters(&self) -> Vec<&StemDeliveryEntry> {
        self.stems
            .values()
            .filter(|s| s.is_primary_master)
            .collect()
    }

    pub fn freeze(&mut self, now: u64) -> Result<(), DeliveryError> {
        self.ensure_mutable()?;
        if self.stems.is_empty() {
            return Err(DeliveryError::new(
                DeliveryErrorKind::InvalidParameter,
                "stems",
                "空清单不允许冻结",
            ));
        }
        self.state = ManifestLifecycleState::Frozen;
        self.bump_revision(now);
        Ok(())
    }

    pub fn mark_verified(&mut self, now: u64) -> Result<(), DeliveryError> {
        if self.state != ManifestLifecycleState::Frozen
            && self.state != ManifestLifecycleState::Verified
        {
            return Err(DeliveryError::new(
                DeliveryErrorKind::ArchiveStateError,
                "state",
                "仅已冻结状态的清单可标记为已校验",
            ));
        }
        self.state = ManifestLifecycleState::Verified;
        self.bump_revision(now);
        Ok(())
    }

    pub fn revoke(&mut self, reason: impl AsRef<str>, now: u64) -> Result<(), DeliveryError> {
        if self.state == ManifestLifecycleState::Revoked {
            return Err(DeliveryError::new(
                DeliveryErrorKind::ArchiveStateError,
                "state",
                "清单已处于吊销状态",
            ));
        }
        let cleaned = validate_text_field(reason.as_ref(), "revoke_reason", MAX_TITLE_LEN)?;
        self.notes.insert("revoke_reason".to_string(), cleaned);
        self.state = ManifestLifecycleState::Revoked;
        self.bump_revision(now);
        Ok(())
    }

    pub fn canonical_payload(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "MANIFEST-CANONICAL-V{}\nmanifest_id={}\nproject_id={}\nproject_title={}\nrevision={}\nauthor={}\nclient_name={}\ntarget_standard={}\ncreated_at={}\n",
            self.schema_version,
            self.manifest_id,
            self.project_id,
            escape_field(&self.project_title),
            self.revision,
            escape_field(&self.author),
            escape_field(&self.client_name),
            self.target_standard.code(),
            self.created_at_unix_sec,
        ));
        for (k, v) in &self.notes {
            if k == "revoke_reason" {
                continue;
            }
            out.push_str(&format!("note.{k}={}\n", escape_field(v)));
        }
        for entry in self.stems.values() {
            let tags_joined = entry.tags.iter().cloned().collect::<Vec<_>>().join(",");
            let tc = entry.timecode_rate.map_or("none", TimecodeRate::code);
            out.push_str(&format!(
                "stem|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}\n",
                entry.stem_id,
                entry.category.code(),
                escape_field(&entry.title),
                entry.relative_path,
                entry.format.code(),
                entry.sample_rate_hz,
                entry.bit_depth.code(),
                entry.channels.code(),
                entry.frame_count,
                entry.byte_size,
                entry.sha256.to_hex(),
                entry.crc32.to_hex(),
                entry.dither.code(),
                tc,
                entry.start_offset_frames,
                if entry.is_primary_master { "1" } else { "0" },
                escape_field(&tags_joined),
            ));
        }
        out
    }

    pub fn canonical_sha256(&self) -> Sha256Digest {
        Sha256Digest::compute(self.canonical_payload().as_bytes())
    }

    pub fn canonical_fingerprint_fnv1a64(&self) -> u64 {
        fnv1a_64(self.canonical_payload().as_bytes())
    }

    pub fn rebuild_path_index(&mut self) -> Result<(), DeliveryError> {
        let mut rebuilt = BTreeMap::new();
        for (stem_id, entry) in &self.stems {
            let p = entry.relative_path.as_str().to_string();
            if rebuilt.contains_key(&p) {
                return Err(DeliveryError::new(
                    DeliveryErrorKind::DuplicateEntry,
                    "relative_path",
                    format!("重建索引发现重复路径 {p}"),
                ));
            }
            rebuilt.insert(p, stem_id.clone());
        }
        self.path_index = rebuilt;
        Ok(())
    }

    fn bump_revision(&mut self, now: u64) {
        self.revision = self.revision.saturating_add(1);
        if now > self.updated_at_unix_sec {
            self.updated_at_unix_sec = now;
        }
    }
}

fn escape_field(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '|' => out.push_str("\\p"),
            '=' => out.push_str("\\e"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            other => out.push(other),
        }
    }
    out
}

fn unescape_field(raw: &str) -> Result<String, DeliveryError> {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('\\') => out.push('\\'),
                Some('p') => out.push('|'),
                Some('e') => out.push('='),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                _ => {
                    return Err(DeliveryError::new(
                        DeliveryErrorKind::FormatParseError,
                        "escape",
                        "文本转义序列非法",
                    ));
                }
            }
        } else {
            out.push(ch);
        }
    }
    Ok(out)
}

pub fn export_manifest_text(manifest: &DeliveryManifest) -> String {
    let mut out = manifest.canonical_payload();
    out.push_str(&format!("state={}\n", manifest.state.code()));
    out.push_str(&format!("updated_at={}\n", manifest.updated_at_unix_sec));
    out.push_str(&format!(
        "digest={}\n",
        manifest.canonical_sha256().to_hex()
    ));
    out
}

pub fn import_manifest_text(raw: &str) -> Result<DeliveryManifest, DeliveryError> {
    let mut lines = raw.lines();
    let header = lines.next().ok_or_else(|| {
        DeliveryError::new(
            DeliveryErrorKind::FormatParseError,
            "header",
            "清单文本为空",
        )
    })?;
    if header.trim() != "MANIFEST-CANONICAL-V1" {
        return Err(DeliveryError::new(
            DeliveryErrorKind::FormatParseError,
            "header",
            "清单版本头不受支持",
        ));
    }
    let mut kv: BTreeMap<String, String> = BTreeMap::new();
    let mut notes: BTreeMap<String, String> = BTreeMap::new();
    let mut stem_lines: Vec<String> = Vec::new();
    for line in lines {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with("stem|") {
            stem_lines.push(trimmed.to_string());
        } else if let Some((k, v)) = trimmed.split_once('=') {
            if let Some(note_key) = k.strip_prefix("note.") {
                notes.insert(note_key.to_string(), unescape_field(v)?);
            } else {
                kv.insert(k.to_string(), v.to_string());
            }
        } else {
            return Err(DeliveryError::new(
                DeliveryErrorKind::FormatParseError,
                "line",
                format!("无法识别的清单行 {trimmed}"),
            ));
        }
    }
    let req = |key: &str| -> Result<&str, DeliveryError> {
        kv.get(key).map(String::as_str).ok_or_else(|| {
            DeliveryError::new(
                DeliveryErrorKind::MissingEntry,
                key,
                format!("清单缺少必要字段 {key}"),
            )
        })
    };
    let manifest_id = ManifestId::new(req("manifest_id")?)?;
    let project_id = ProjectId::new(req("project_id")?)?;
    let project_title = unescape_field(req("project_title")?)?;
    let author = unescape_field(req("author")?)?;
    let client_name = unescape_field(req("client_name")?)?;
    let target_standard = LoudnessStandard::from_code(req("target_standard")?)?;
    let created_at = req("created_at")?.parse::<u64>().map_err(|_| {
        DeliveryError::new(
            DeliveryErrorKind::FormatParseError,
            "created_at",
            "创建时间字段格式非法",
        )
    })?;
    let revision = req("revision")?.parse::<u32>().map_err(|_| {
        DeliveryError::new(
            DeliveryErrorKind::FormatParseError,
            "revision",
            "版本号字段格式非法",
        )
    })?;
    let mut manifest = DeliveryManifest::new(
        manifest_id,
        project_id,
        project_title,
        author,
        client_name,
        target_standard,
        created_at,
    )?;
    manifest.revision = revision;
    manifest.notes = notes;
    for stem_line in stem_lines {
        let parts: Vec<&str> = stem_line.split('|').collect();
        if parts.len() != 18 {
            return Err(DeliveryError::new(
                DeliveryErrorKind::FormatParseError,
                "stem",
                "分轨记录字段数量不匹配",
            ));
        }
        let stem_id = StemId::new(parts[1])?;
        let category = StemCategory::from_code(parts[2])?;
        let title = unescape_field(parts[3])?;
        let relative_path = DeliveryPath::new(parts[4])?;
        let format = AudioContainerFormat::from_code(parts[5])?;
        let sample_rate_hz = parts[6].parse::<u32>().map_err(|_| {
            DeliveryError::new(
                DeliveryErrorKind::FormatParseError,
                "sample_rate_hz",
                "采样率解析失败",
            )
        })?;
        let bit_depth = BitDepth::from_code(parts[7])?;
        let channels = ChannelLayout::from_code(parts[8])?;
        let frame_count = parts[9].parse::<u64>().map_err(|_| {
            DeliveryError::new(
                DeliveryErrorKind::FormatParseError,
                "frame_count",
                "帧数解析失败",
            )
        })?;
        let byte_size = parts[10].parse::<u64>().map_err(|_| {
            DeliveryError::new(
                DeliveryErrorKind::FormatParseError,
                "byte_size",
                "字节数解析失败",
            )
        })?;
        let sha256 = Sha256Digest::from_hex(parts[11])?;
        let crc32 = Crc32Checksum::from_hex(parts[12])?;
        let dither = DitherProfile::from_code(parts[13])?;
        let timecode_rate = if parts[14] == "none" {
            None
        } else {
            Some(TimecodeRate::from_code(parts[14])?)
        };
        let start_offset_frames = parts[15].parse::<u64>().map_err(|_| {
            DeliveryError::new(
                DeliveryErrorKind::FormatParseError,
                "start_offset_frames",
                "起始偏移帧解析失败",
            )
        })?;
        let is_primary_master = match parts[16] {
            "1" => true,
            "0" => false,
            _ => {
                return Err(DeliveryError::new(
                    DeliveryErrorKind::FormatParseError,
                    "is_primary_master",
                    "主母带标记只能为 0 或 1",
                ));
            }
        };
        let tags_raw = unescape_field(parts[17])?;
        let mut tags = BTreeSet::new();
        if !tags_raw.is_empty() {
            for t in tags_raw.split(',') {
                if !t.is_empty() {
                    tags.insert(t.to_string());
                }
            }
        }
        let entry = StemDeliveryEntry {
            stem_id: stem_id.clone(),
            category,
            title,
            relative_path,
            format,
            sample_rate_hz,
            bit_depth,
            channels,
            frame_count,
            byte_size,
            sha256,
            crc32,
            dither,
            timecode_rate,
            start_offset_frames,
            is_primary_master,
            tags,
            metadata: BTreeMap::new(),
        };
        entry.validate()?;
        if manifest.stems.contains_key(&stem_id) {
            return Err(DeliveryError::new(
                DeliveryErrorKind::DuplicateEntry,
                "stem_id",
                format!("清单文本包含重复分轨 {stem_id}"),
            ));
        }
        manifest.stems.insert(stem_id, entry);
    }
    manifest.rebuild_path_index()?;
    if let Some(expected_hex) = kv.get("digest") {
        let expected = Sha256Digest::from_hex(expected_hex)?;
        let actual = manifest.canonical_sha256();
        if expected != actual {
            return Err(DeliveryError::new(
                DeliveryErrorKind::IntegrityMismatch,
                "digest",
                "清单正文摘要校验失败，文件可能已被篡改",
            ));
        }
    }
    if let Some(state_code) = kv.get("state") {
        manifest.state = ManifestLifecycleState::from_code(state_code)?;
    }
    if let Some(updated_raw) = kv.get("updated_at") {
        manifest.updated_at_unix_sec = updated_raw.parse::<u64>().map_err(|_| {
            DeliveryError::new(
                DeliveryErrorKind::FormatParseError,
                "updated_at",
                "更新时间字段格式非法",
            )
        })?;
    }
    Ok(manifest)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObservedFileDigest {
    pub relative_path: DeliveryPath,
    pub byte_size: u64,
    pub sha256: Sha256Digest,
    pub crc32: Crc32Checksum,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum VerificationIssueKind {
    MissingFile,
    UnexpectedFile,
    SizeMismatch,
    Sha256Mismatch,
    Crc32Mismatch,
    DuplicateObservedPath,
}

impl VerificationIssueKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MissingFile => "缺少交付文件",
            Self::UnexpectedFile => "存在未登记的额外文件",
            Self::SizeMismatch => "文件字节数不一致",
            Self::Sha256Mismatch => "SHA-256 校验和不匹配",
            Self::Crc32Mismatch => "CRC-32 校验和不匹配",
            Self::DuplicateObservedPath => "观测清单存在重复路径",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ManifestVerificationIssue {
    pub kind: VerificationIssueKind,
    pub relative_path: String,
    pub detail_zh: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ManifestVerificationReport {
    pub manifest_id: ManifestId,
    pub verified_files: usize,
    pub matched_files: usize,
    pub issues: Vec<ManifestVerificationIssue>,
    pub all_valid: bool,
}

pub fn verify_manifest_against_observed(
    manifest: &DeliveryManifest,
    observed: &[ObservedFileDigest],
    allow_extra_files: bool,
) -> ManifestVerificationReport {
    let mut issues = Vec::new();
    let mut obs_map: BTreeMap<&str, &ObservedFileDigest> = BTreeMap::new();
    for item in observed {
        let key = item.relative_path.as_str();
        if obs_map.contains_key(key) {
            issues.push(ManifestVerificationIssue {
                kind: VerificationIssueKind::DuplicateObservedPath,
                relative_path: key.to_string(),
                detail_zh: "观测集合中出现重复路径".to_string(),
            });
            continue;
        }
        obs_map.insert(key, item);
    }

    let mut matched = 0usize;
    for entry in manifest.stems.values() {
        let key = entry.relative_path.as_str();
        let Some(obs) = obs_map.get(key) else {
            issues.push(ManifestVerificationIssue {
                kind: VerificationIssueKind::MissingFile,
                relative_path: key.to_string(),
                detail_zh: "交付目录中缺少清单登记的分轨文件".to_string(),
            });
            continue;
        };
        let mut entry_ok = true;
        if obs.byte_size != entry.byte_size {
            entry_ok = false;
            issues.push(ManifestVerificationIssue {
                kind: VerificationIssueKind::SizeMismatch,
                relative_path: key.to_string(),
                detail_zh: format!("期望 {} 字节，实测 {} 字节", entry.byte_size, obs.byte_size),
            });
        }
        if !constant_time_eq(obs.sha256.as_bytes(), entry.sha256.as_bytes()) {
            entry_ok = false;
            issues.push(ManifestVerificationIssue {
                kind: VerificationIssueKind::Sha256Mismatch,
                relative_path: key.to_string(),
                detail_zh: "文件 SHA-256 摘要与清单不一致".to_string(),
            });
        }
        if obs.crc32 != entry.crc32 {
            entry_ok = false;
            issues.push(ManifestVerificationIssue {
                kind: VerificationIssueKind::Crc32Mismatch,
                relative_path: key.to_string(),
                detail_zh: format!(
                    "期望 CRC-32 {}，实测 {}",
                    entry.crc32.to_hex(),
                    obs.crc32.to_hex()
                ),
            });
        }
        if entry_ok {
            matched += 1;
        }
    }

    if !allow_extra_files {
        for &obs_path in obs_map.keys() {
            if !manifest.path_index.contains_key(obs_path) {
                issues.push(ManifestVerificationIssue {
                    kind: VerificationIssueKind::UnexpectedFile,
                    relative_path: obs_path.to_string(),
                    detail_zh: "交付目录中存在未写入清单的额外文件".to_string(),
                });
            }
        }
    }

    let all_valid = issues.is_empty();
    ManifestVerificationReport {
        manifest_id: manifest.manifest_id.clone(),
        verified_files: manifest.stems.len(),
        matched_files: matched,
        issues,
        all_valid,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ManifestDiff {
    pub added_stems: BTreeSet<StemId>,
    pub removed_stems: BTreeSet<StemId>,
    pub modified_stems: BTreeSet<StemId>,
    pub unchanged_count: usize,
}

pub fn diff_manifests(before: &DeliveryManifest, after: &DeliveryManifest) -> ManifestDiff {
    let mut added_stems = BTreeSet::new();
    let mut removed_stems = BTreeSet::new();
    let mut modified_stems = BTreeSet::new();
    let mut unchanged_count = 0usize;

    for (id, entry) in &after.stems {
        match before.stems.get(id) {
            None => {
                added_stems.insert(id.clone());
            }
            Some(prev) if prev != entry => {
                modified_stems.insert(id.clone());
            }
            Some(_) => {
                unchanged_count += 1;
            }
        }
    }
    for id in before.stems.keys() {
        if !after.stems.contains_key(id) {
            removed_stems.insert(id.clone());
        }
    }
    ManifestDiff {
        added_stems,
        removed_stems,
        modified_stems,
        unchanged_count,
    }
}

fn signature_signing_message(
    payload_sha256: &Sha256Digest,
    key_id: &KeyId,
    algorithm: SignatureAlgorithm,
    signed_at_unix_sec: u64,
) -> String {
    format!(
        "SIGN-V1|{}|{}|{}|{}",
        payload_sha256.to_hex(),
        key_id,
        algorithm.code(),
        signed_at_unix_sec
    )
}

pub fn sign_manifest_hmac(
    manifest: &mut DeliveryManifest,
    keyring: &KeyRing,
    key_id: &KeyId,
    signed_at_unix_sec: u64,
) -> Result<ArchiveSignature, DeliveryError> {
    if matches!(
        manifest.state,
        ManifestLifecycleState::Draft | ManifestLifecycleState::Revoked
    ) {
        return Err(DeliveryError::new(
            DeliveryErrorKind::ArchiveStateError,
            "state",
            format!("清单状态为 {}，不允许签署", manifest.state.label_zh()),
        ));
    }
    if manifest.signatures.len() >= MAX_SIGNATURES_PER_MANIFEST {
        return Err(DeliveryError::new(
            DeliveryErrorKind::CapacityExceeded,
            "signatures",
            format!("签名数量已达上限 {MAX_SIGNATURES_PER_MANIFEST}"),
        ));
    }
    let key = keyring.get_key(key_id).ok_or_else(|| {
        DeliveryError::new(
            DeliveryErrorKind::MissingEntry,
            "key_id",
            format!("密钥环中不存在签名密钥 {key_id}"),
        )
    })?;
    if !key.is_usable_at(signed_at_unix_sec) {
        return Err(DeliveryError::new(
            DeliveryErrorKind::InvalidSignature,
            "key_id",
            "签名密钥未启用、已轮换、已吊销或超出有效期",
        ));
    }
    let payload_sha256 = manifest.canonical_sha256();
    let msg = signature_signing_message(
        &payload_sha256,
        key_id,
        SignatureAlgorithm::HmacSha256,
        signed_at_unix_sec,
    );
    let mac = hmac_sha256(&key.secret, msg.as_bytes());
    let sig = ArchiveSignature {
        key_id: key.key_id.clone(),
        algorithm: SignatureAlgorithm::HmacSha256,
        signer_name: key.owner.clone(),
        signer_role: key.role.clone(),
        signed_at_unix_sec,
        payload_sha256,
        signature_hex: mac.to_hex(),
    };
    manifest.signatures.push(sig.clone());
    if manifest.state == ManifestLifecycleState::Frozen
        || manifest.state == ManifestLifecycleState::Verified
    {
        manifest.state = ManifestLifecycleState::Signed;
    }
    if signed_at_unix_sec > manifest.updated_at_unix_sec {
        manifest.updated_at_unix_sec = signed_at_unix_sec;
    }
    Ok(sig)
}

pub fn verify_manifest_signature(
    manifest: &DeliveryManifest,
    keyring: &KeyRing,
    signature: &ArchiveSignature,
) -> Result<(), DeliveryError> {
    let expected_payload = manifest.canonical_sha256();
    if !constant_time_eq(
        expected_payload.as_bytes(),
        signature.payload_sha256.as_bytes(),
    ) {
        return Err(DeliveryError::new(
            DeliveryErrorKind::InvalidSignature,
            "payload_sha256",
            "签名绑定的清单摘要与当前清单内容不一致",
        ));
    }
    let key = keyring.get_key(&signature.key_id).ok_or_else(|| {
        DeliveryError::new(
            DeliveryErrorKind::MissingEntry,
            "key_id",
            format!("验签失败：未找到密钥 {}", signature.key_id),
        )
    })?;
    if key.status == KeyStatus::Revoked {
        return Err(DeliveryError::new(
            DeliveryErrorKind::InvalidSignature,
            "key_id",
            "验签失败：签名密钥已被吊销",
        ));
    }
    if let Some(exp) = key.expires_at_unix_sec
        && signature.signed_at_unix_sec >= exp
    {
        return Err(DeliveryError::new(
            DeliveryErrorKind::InvalidSignature,
            "signed_at_unix_sec",
            "验签失败：签署时刻密钥已过期",
        ));
    }
    let sig_digest = Sha256Digest::from_hex(&signature.signature_hex)?;
    let msg = signature_signing_message(
        &signature.payload_sha256,
        &signature.key_id,
        signature.algorithm,
        signature.signed_at_unix_sec,
    );
    let computed = hmac_sha256(&key.secret, msg.as_bytes());
    if !constant_time_eq(sig_digest.as_bytes(), computed.as_bytes()) {
        return Err(DeliveryError::new(
            DeliveryErrorKind::InvalidSignature,
            "signature_hex",
            "验签失败：HMAC-SHA256 签名值不匹配",
        ));
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArchiveBundleRecord {
    pub archive_id: ArchiveId,
    pub manifest_id: ManifestId,
    pub manifest_sha256: Sha256Digest,
    pub report_id: ReportId,
    pub report_sha256: Sha256Digest,
    pub total_bytes: u64,
    pub stem_count: usize,
    pub archived_at_unix_sec: u64,
    pub retention_days: u32,
    pub signature_count: usize,
    pub chain_prev_hash: Sha256Digest,
    pub bundle_hash: Sha256Digest,
}

impl ArchiveBundleRecord {
    pub fn compute_bundle_hash(
        archive_id: &ArchiveId,
        manifest_id: &ManifestId,
        manifest_sha256: &Sha256Digest,
        report_id: &ReportId,
        report_sha256: &Sha256Digest,
        total_bytes: u64,
        stem_count: usize,
        archived_at_unix_sec: u64,
        retention_days: u32,
        signature_count: usize,
        chain_prev_hash: &Sha256Digest,
    ) -> Sha256Digest {
        let material = format!(
            "ARCHIVE-V1|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
            archive_id,
            manifest_id,
            manifest_sha256.to_hex(),
            report_id,
            report_sha256.to_hex(),
            total_bytes,
            stem_count,
            archived_at_unix_sec,
            retention_days,
            signature_count,
            chain_prev_hash.to_hex()
        );
        Sha256Digest::compute(material.as_bytes())
    }
}

#[derive(Clone, Debug, Default)]
pub struct ArchiveLedger {
    entries: Vec<ArchiveBundleRecord>,
}

impl ArchiveLedger {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    pub fn entries(&self) -> &[ArchiveBundleRecord] {
        &self.entries
    }

    pub fn latest_record(&self) -> Option<&ArchiveBundleRecord> {
        self.entries.last()
    }

    pub fn find_by_manifest(&self, manifest_id: &ManifestId) -> Option<&ArchiveBundleRecord> {
        self.entries
            .iter()
            .rev()
            .find(|r| &r.manifest_id == manifest_id)
    }

    pub fn append_bundle(
        &mut self,
        archive_id: ArchiveId,
        manifest: &mut DeliveryManifest,
        report: &LoudnessAcceptanceReport,
        archived_at_unix_sec: u64,
        retention_days: u32,
    ) -> Result<ArchiveBundleRecord, DeliveryError> {
        if archived_at_unix_sec == 0 {
            return Err(DeliveryError::new(
                DeliveryErrorKind::TimestampError,
                "archived_at_unix_sec",
                "归档时间戳不能为 0",
            ));
        }
        if retention_days == 0 {
            return Err(DeliveryError::new(
                DeliveryErrorKind::InvalidParameter,
                "retention_days",
                "归档保留天数必须大于 0",
            ));
        }
        if self.entries.iter().any(|r| r.archive_id == archive_id) {
            return Err(DeliveryError::new(
                DeliveryErrorKind::DuplicateEntry,
                "archive_id",
                format!("归档编号 {archive_id} 已存在于账本中"),
            ));
        }
        if manifest.state != ManifestLifecycleState::Signed {
            return Err(DeliveryError::new(
                DeliveryErrorKind::ArchiveStateError,
                "state",
                "仅已签名状态的清单允许写入归档账本",
            ));
        }
        if report.manifest_id != manifest.manifest_id {
            return Err(DeliveryError::new(
                DeliveryErrorKind::IntegrityMismatch,
                "report.manifest_id",
                "响度验收报告绑定的清单编号不一致",
            ));
        }
        let prev_hash = match self.entries.last() {
            Some(last) => last.bundle_hash,
            None => Sha256Digest::from_bytes([0u8; 32]),
        };
        let manifest_sha256 = manifest.canonical_sha256();
        let report_sha256 = report.canonical_sha256();
        let total_bytes = manifest.total_bytes();
        let stem_count = manifest.stems.len();
        let signature_count = manifest.signatures.len();
        let bundle_hash = ArchiveBundleRecord::compute_bundle_hash(
            &archive_id,
            &manifest.manifest_id,
            &manifest_sha256,
            &report.report_id,
            &report_sha256,
            total_bytes,
            stem_count,
            archived_at_unix_sec,
            retention_days,
            signature_count,
            &prev_hash,
        );
        let record = ArchiveBundleRecord {
            archive_id,
            manifest_id: manifest.manifest_id.clone(),
            manifest_sha256,
            report_id: report.report_id.clone(),
            report_sha256,
            total_bytes,
            stem_count,
            archived_at_unix_sec,
            retention_days,
            signature_count,
            chain_prev_hash: prev_hash,
            bundle_hash,
        };
        self.entries.push(record.clone());
        manifest.state = ManifestLifecycleState::Archived;
        if archived_at_unix_sec > manifest.updated_at_unix_sec {
            manifest.updated_at_unix_sec = archived_at_unix_sec;
        }
        Ok(record)
    }

    pub fn verify_chain_integrity(&self) -> Result<(), DeliveryError> {
        let mut expected_prev = Sha256Digest::from_bytes([0u8; 32]);
        for record in &self.entries {
            if record.chain_prev_hash != expected_prev {
                return Err(DeliveryError::new(
                    DeliveryErrorKind::IntegrityMismatch,
                    "chain_prev_hash",
                    format!("归档记录 {} 前驱哈希链断裂", record.archive_id),
                ));
            }
            let computed = ArchiveBundleRecord::compute_bundle_hash(
                &record.archive_id,
                &record.manifest_id,
                &record.manifest_sha256,
                &record.report_id,
                &record.report_sha256,
                record.total_bytes,
                record.stem_count,
                record.archived_at_unix_sec,
                record.retention_days,
                record.signature_count,
                &record.chain_prev_hash,
            );
            if computed != record.bundle_hash {
                return Err(DeliveryError::new(
                    DeliveryErrorKind::IntegrityMismatch,
                    "bundle_hash",
                    format!("归档记录 {} 哈希值校验失败", record.archive_id),
                ));
            }
            expected_prev = record.bundle_hash;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeliveryPolicy {
    pub require_primary_master: bool,
    pub require_loudness_pass: bool,
    pub min_signatures: usize,
    pub allowed_formats: BTreeSet<AudioContainerFormat>,
    pub min_sample_rate_hz: u32,
    pub min_bit_depth_bits: u16,
    pub max_total_bytes: u64,
    pub enforce_timecode_consistency: bool,
}

impl DeliveryPolicy {
    pub fn commercial_master_default() -> Self {
        let mut allowed_formats = BTreeSet::new();
        allowed_formats.insert(AudioContainerFormat::WavBwf);
        allowed_formats.insert(AudioContainerFormat::WavRf64);
        allowed_formats.insert(AudioContainerFormat::AdmBwf);
        allowed_formats.insert(AudioContainerFormat::Flac);
        allowed_formats.insert(AudioContainerFormat::DdpImage);
        Self {
            require_primary_master: true,
            require_loudness_pass: true,
            min_signatures: 1,
            allowed_formats,
            min_sample_rate_hz: 44_100,
            min_bit_depth_bits: 24,
            max_total_bytes: 500_u64 * 1024 * 1024 * 1024,
            enforce_timecode_consistency: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PolicyCheckReport {
    pub ready_for_release: bool,
    pub valid_signatures: usize,
    pub violations_zh: Vec<String>,
}

pub fn evaluate_delivery_readiness(
    manifest: &DeliveryManifest,
    verification: &ManifestVerificationReport,
    loudness: &LoudnessAcceptanceReport,
    keyring: &KeyRing,
    policy: &DeliveryPolicy,
) -> PolicyCheckReport {
    let mut violations = Vec::new();
    if manifest.state == ManifestLifecycleState::Revoked {
        violations.push("交付清单已被吊销，禁止放行".to_string());
    }
    if manifest.stems.is_empty() {
        violations.push("交付清单不包含任何分轨文件".to_string());
    }
    if policy.require_primary_master && manifest.primary_masters().is_empty() {
        violations.push("缺少标记为主母带的分轨条目".to_string());
    }
    if !verification.all_valid {
        violations.push(format!(
            "校验和核对存在 {} 项异常",
            verification.issues.len()
        ));
    }
    if policy.require_loudness_pass && !loudness.compliant {
        violations.push(format!("响度验收未通过（{} 项失败）", loudness.fail_count));
    }
    if loudness.manifest_id != manifest.manifest_id {
        violations.push("响度验收报告绑定的清单编号与当前清单不匹配".to_string());
    }
    if manifest.total_bytes() > policy.max_total_bytes {
        violations.push("交付包总字节数超过策略上限".to_string());
    }

    let mut seen_tc: Option<TimecodeRate> = None;
    for entry in manifest.stems.values() {
        if !policy.allowed_formats.contains(&entry.format) {
            violations.push(format!(
                "分轨 {} 使用了未授权的容器格式 {}",
                entry.stem_id,
                entry.format.code()
            ));
        }
        if entry.sample_rate_hz < policy.min_sample_rate_hz {
            violations.push(format!(
                "分轨 {} 采样率 {} Hz 低于策略要求 {} Hz",
                entry.stem_id, entry.sample_rate_hz, policy.min_sample_rate_hz
            ));
        }
        if entry.bit_depth.bits() < policy.min_bit_depth_bits {
            violations.push(format!(
                "分轨 {} 位深 {} bit 低于策略要求 {} bit",
                entry.stem_id,
                entry.bit_depth.bits(),
                policy.min_bit_depth_bits
            ));
        }
        if policy.enforce_timecode_consistency
            && let Some(tc) = entry.timecode_rate
        {
            match seen_tc {
                None => seen_tc = Some(tc),
                Some(prev) if prev != tc => {
                    violations.push(format!(
                        "分轨 {} 时间码帧率 {} 与其他分轨 {} 不一致",
                        entry.stem_id,
                        tc.code(),
                        prev.code()
                    ));
                }
                Some(_) => {}
            }
        }
    }

    let mut valid_signers: BTreeSet<KeyId> = BTreeSet::new();
    for sig in &manifest.signatures {
        if verify_manifest_signature(manifest, keyring, sig).is_ok() {
            valid_signers.insert(sig.key_id.clone());
        } else {
            violations.push(format!("密钥 {} 的归档签名验证失败", sig.key_id));
        }
    }
    let valid_signatures = valid_signers.len();
    if valid_signatures < policy.min_signatures {
        violations.push(format!(
            "有效独立签名数量 {valid_signatures} 少于策略要求 {}",
            policy.min_signatures
        ));
    }

    PolicyCheckReport {
        ready_for_release: violations.is_empty(),
        valid_signatures,
        violations_zh: violations,
    }
}

#[cfg(test)]
mod tests;
