use core::cmp::Ordering;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const QUICK_SAMPLE_WINDOW: usize = 4096;
const MAX_FUZZY_NAME_LEN: usize = 256;
const MAX_ASSET_PATH_LEN: usize = 1024;
const MAX_ID_LEN: usize = 128;

const SHA256_INITIAL: [u32; 8] = [
    0x6a09_e667,
    0xbb67_ae85,
    0x3c6e_f372,
    0xa54f_f53a,
    0x510e_527f,
    0x9b05_688c,
    0x1f83_d9ab,
    0x5be0_cd19,
];

const SHA256_ROUND_CONSTANTS: [u32; 64] = [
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelinkerError {
    EmptyField {
        field: &'static str,
    },
    FieldTooLong {
        field: &'static str,
        max_len: usize,
        actual_len: usize,
    },
    InvalidPathControlChar {
        path: String,
    },
    InvalidPathEscape {
        path: String,
    },
    InvalidSha256Hex {
        value: String,
    },
    DuplicateReferenceId {
        ref_id: String,
    },
    DuplicateDiskPath {
        path: String,
    },
    DuplicateCanonicalId {
        canonical_id: String,
    },
    DuplicateCanonicalPath {
        path: String,
    },
    InvalidSampleRate {
        ref_id: String,
        sample_rate_hz: u32,
    },
    InvalidChannelCount {
        ref_id: String,
        channels: u16,
    },
    InvalidAudioMetadata {
        path: String,
    },
    CandidateOutsideAllowedRoots {
        path: String,
    },
    UnknownReference {
        ref_id: String,
    },
    UnreadableCandidate {
        path: String,
    },
    MissingPoolEntry {
        canonical_id: String,
    },
    PoolRefCountMismatch {
        canonical_id: String,
        expected: usize,
        actual: usize,
    },
    PoolAliasCollision {
        alias_path: String,
    },
    FingerprintMismatch {
        expected: u64,
        actual: u64,
    },
    InvalidThreshold {
        score: u32,
    },
    EmptyRollbackJournal,
    ArithmeticOverflow {
        context: &'static str,
    },
    IncompatibleRelinkStatus {
        ref_id: String,
    },
    ConflictingDedupSurvivor {
        group_digest: String,
    },
}

impl fmt::Display for RelinkerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyField { field } => write!(f, "字段不能为空：{field}"),
            Self::FieldTooLong {
                field,
                max_len,
                actual_len,
            } => {
                write!(
                    f,
                    "字段长度超出上限：{field}（实际 {actual_len}，上限 {max_len}）"
                )
            }
            Self::InvalidPathControlChar { path } => {
                write!(f, "资产路径包含非法控制字符：{path}")
            }
            Self::InvalidPathEscape { path } => {
                write!(f, "资产路径试图越界逃逸根目录：{path}")
            }
            Self::InvalidSha256Hex { value } => {
                write!(f, "无效的 SHA-256 十六进制摘要：{value}")
            }
            Self::DuplicateReferenceId { ref_id } => {
                write!(f, "存在重复的资产引用标识：{ref_id}")
            }
            Self::DuplicateDiskPath { path } => {
                write!(f, "存在重复的磁盘资产路径：{path}")
            }
            Self::DuplicateCanonicalId { canonical_id } => {
                write!(f, "存在重复的规范资产池标识：{canonical_id}")
            }
            Self::DuplicateCanonicalPath { path } => {
                write!(f, "存在重复的规范资产池路径：{path}")
            }
            Self::InvalidSampleRate {
                ref_id,
                sample_rate_hz,
            } => {
                write!(f, "资产引用采样率无效：{ref_id}（{sample_rate_hz} Hz）")
            }
            Self::InvalidChannelCount { ref_id, channels } => {
                write!(f, "资产引用声道数无效：{ref_id}（{channels} 声道）")
            }
            Self::InvalidAudioMetadata { path } => {
                write!(f, "候选磁盘资产的音频元信息无效：{path}")
            }
            Self::CandidateOutsideAllowedRoots { path } => {
                write!(f, "候选资产超出允许的搜索根目录范围：{path}")
            }
            Self::UnknownReference { ref_id } => {
                write!(f, "未找到对应的资产引用：{ref_id}")
            }
            Self::UnreadableCandidate { path } => {
                write!(f, "候选磁盘资产不可读：{path}")
            }
            Self::MissingPoolEntry { canonical_id } => {
                write!(f, "规范资产池缺少对应条目：{canonical_id}")
            }
            Self::PoolRefCountMismatch {
                canonical_id,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "规范资产池引用计数不一致：{canonical_id}（预期 {expected}，实际 {actual}）"
                )
            }
            Self::PoolAliasCollision { alias_path } => {
                write!(f, "规范资产池别名路径冲突：{alias_path}")
            }
            Self::FingerprintMismatch { expected, actual } => {
                write!(
                    f,
                    "状态指纹校验失败（预期 {expected:#018x}，实际 {actual:#018x}）"
                )
            }
            Self::InvalidThreshold { score } => {
                write!(f, "置信度阈值超出合法范围 0..=1000：{score}")
            }
            Self::EmptyRollbackJournal => write!(f, "回滚日志为空，无法执行回滚"),
            Self::ArithmeticOverflow { context } => write!(f, "发生算术溢出：{context}"),
            Self::IncompatibleRelinkStatus { ref_id } => {
                write!(f, "资产引用当前状态不允许自动重连：{ref_id}")
            }
            Self::ConflictingDedupSurvivor { group_digest } => {
                write!(f, "去重组存在冲突的规范保留项：{group_digest}")
            }
        }
    }
}

impl Error for RelinkerError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Sha256Digest([u8; 32]);

impl Sha256Digest {
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    pub fn to_hex(&self) -> String {
        let mut out = String::with_capacity(64);
        let digits = b"0123456789abcdef";
        for byte in self.0 {
            out.push(digits[(byte >> 4) as usize] as char);
            out.push(digits[(byte & 0x0f) as usize] as char);
        }
        out
    }

    pub fn from_hex(text: &str) -> Result<Self, RelinkerError> {
        let trimmed = text.trim();
        if trimmed.len() != 64 {
            return Err(RelinkerError::InvalidSha256Hex {
                value: text.to_owned(),
            });
        }
        let mut bytes = [0u8; 32];
        let raw = trimmed.as_bytes();
        let mut i = 0usize;
        while i < 32 {
            let hi = hex_nibble(raw[i * 2]).ok_or_else(|| RelinkerError::InvalidSha256Hex {
                value: text.to_owned(),
            })?;
            let lo = hex_nibble(raw[i * 2 + 1]).ok_or_else(|| RelinkerError::InvalidSha256Hex {
                value: text.to_owned(),
            })?;
            bytes[i] = (hi << 4) | lo;
            i += 1;
        }
        Ok(Self(bytes))
    }

    pub fn compute(data: &[u8]) -> Self {
        sha256_bytes(data)
    }

    pub fn constant_time_eq(&self, other: &Self) -> bool {
        let mut diff = 0u8;
        let mut i = 0usize;
        while i < 32 {
            diff |= self.0[i] ^ other.0[i];
            i += 1;
        }
        diff == 0
    }
}

impl fmt::Display for Sha256Digest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

pub fn sha256_bytes(data: &[u8]) -> Sha256Digest {
    let mut state = SHA256_INITIAL;
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(((data.len() + 9 + 63) / 64) * 64);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while padded.len() % 64 != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    let mut offset = 0usize;
    while offset < padded.len() {
        let block = &padded[offset..offset + 64];
        let mut schedule = [0u32; 64];
        let mut i = 0usize;
        while i < 16 {
            let base = i * 4;
            schedule[i] = u32::from_be_bytes([
                block[base],
                block[base + 1],
                block[base + 2],
                block[base + 3],
            ]);
            i += 1;
        }
        while i < 64 {
            let s0 = schedule[i - 15].rotate_right(7)
                ^ schedule[i - 15].rotate_right(18)
                ^ (schedule[i - 15] >> 3);
            let s1 = schedule[i - 2].rotate_right(17)
                ^ schedule[i - 2].rotate_right(19)
                ^ (schedule[i - 2] >> 10);
            schedule[i] = schedule[i - 16]
                .wrapping_add(s0)
                .wrapping_add(schedule[i - 7])
                .wrapping_add(s1);
            i += 1;
        }

        let mut a = state[0];
        let mut b = state[1];
        let mut c = state[2];
        let mut d = state[3];
        let mut e = state[4];
        let mut f = state[5];
        let mut g = state[6];
        let mut h = state[7];

        let mut j = 0usize;
        while j < 64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_ROUND_CONSTANTS[j])
                .wrapping_add(schedule[j]);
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
            j += 1;
        }

        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
        state[4] = state[4].wrapping_add(e);
        state[5] = state[5].wrapping_add(f);
        state[6] = state[6].wrapping_add(g);
        state[7] = state[7].wrapping_add(h);

        offset += 64;
    }

    let mut out = [0u8; 32];
    let mut k = 0usize;
    while k < 8 {
        let word = state[k].to_be_bytes();
        out[k * 4] = word[0];
        out[k * 4 + 1] = word[1];
        out[k * 4 + 2] = word[2];
        out[k * 4 + 3] = word[3];
        k += 1;
    }
    Sha256Digest(out)
}

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for byte in bytes {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn fnv1a_feed_u64(hash: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        *hash ^= byte as u64;
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn fnv1a_feed_str(hash: &mut u64, text: &str) {
    fnv1a_feed_u64(hash, text.len() as u64);
    for byte in text.as_bytes() {
        *hash ^= *byte as u64;
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn fnv1a_feed_bytes(hash: &mut u64, bytes: &[u8]) {
    fnv1a_feed_u64(hash, bytes.len() as u64);
    for byte in bytes {
        *hash ^= *byte as u64;
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

pub fn compute_quick_fingerprint(data: &[u8]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    fnv1a_feed_u64(&mut hash, data.len() as u64);
    if data.len() <= QUICK_SAMPLE_WINDOW * 3 {
        fnv1a_feed_bytes(&mut hash, data);
        return hash;
    }
    let head = &data[..QUICK_SAMPLE_WINDOW];
    let mid_start = (data.len() / 2).saturating_sub(QUICK_SAMPLE_WINDOW / 2);
    let mid_end = mid_start
        .saturating_add(QUICK_SAMPLE_WINDOW)
        .min(data.len());
    let tail_start = data.len().saturating_sub(QUICK_SAMPLE_WINDOW);
    fnv1a_feed_bytes(&mut hash, head);
    fnv1a_feed_bytes(&mut hash, &data[mid_start..mid_end]);
    fnv1a_feed_bytes(&mut hash, &data[tail_start..]);
    hash
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChecksumRecord {
    pub size_bytes: u64,
    pub quick_hash: u64,
    pub sha256: Sha256Digest,
}

impl ChecksumRecord {
    pub fn from_bytes(data: &[u8]) -> Self {
        Self {
            size_bytes: data.len() as u64,
            quick_hash: compute_quick_fingerprint(data),
            sha256: sha256_bytes(data),
        }
    }

    pub fn matches_quick(&self, size_bytes: u64, quick_hash: u64) -> bool {
        self.size_bytes == size_bytes && self.quick_hash == quick_hash
    }

    pub fn matches_full(&self, other: &Self) -> bool {
        self.size_bytes == other.size_bytes
            && self.quick_hash == other.quick_hash
            && self.sha256.constant_time_eq(&other.sha256)
    }
}

fn validate_non_empty_id(field: &'static str, value: &str) -> Result<(), RelinkerError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(RelinkerError::EmptyField { field });
    }
    if trimmed.len() > MAX_ID_LEN {
        return Err(RelinkerError::FieldTooLong {
            field,
            max_len: MAX_ID_LEN,
            actual_len: trimmed.len(),
        });
    }
    Ok(())
}

pub fn normalize_asset_path(raw: &str) -> Result<String, RelinkerError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(RelinkerError::EmptyField {
            field: "资产路径"
        });
    }
    if trimmed.len() > MAX_ASSET_PATH_LEN {
        return Err(RelinkerError::FieldTooLong {
            field: "资产路径",
            max_len: MAX_ASSET_PATH_LEN,
            actual_len: trimmed.len(),
        });
    }
    for ch in trimmed.chars() {
        if ch.is_control() {
            return Err(RelinkerError::InvalidPathControlChar {
                path: raw.to_owned(),
            });
        }
    }

    let unified = trimmed.replace('\\', "/");
    let is_abs = unified.starts_with('/');
    let mut segments: Vec<&str> = Vec::new();
    for part in unified.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            if segments.pop().is_none() {
                return Err(RelinkerError::InvalidPathEscape {
                    path: raw.to_owned(),
                });
            }
            continue;
        }
        segments.push(part);
    }

    if segments.is_empty() {
        if is_abs {
            return Ok("/".to_owned());
        }
        return Err(RelinkerError::EmptyField {
            field: "资产路径"
        });
    }

    let joined = segments.join("/");
    if is_abs {
        Ok(format!("/{joined}"))
    } else {
        Ok(joined)
    }
}

pub fn file_name_of(path: &str) -> &str {
    match path.rsplit_once('/') {
        Some((_, name)) => name,
        None => path,
    }
}

pub fn parent_of(path: &str) -> &str {
    match path.rsplit_once('/') {
        Some((parent, _)) if parent.is_empty() => "/",
        Some((parent, _)) => parent,
        None => "",
    }
}

pub fn stem_of(path: &str) -> &str {
    let name = file_name_of(path);
    match name.rsplit_once('.') {
        Some((stem, _)) if !stem.is_empty() => stem,
        _ => name,
    }
}

pub fn extension_of(path: &str) -> &str {
    let name = file_name_of(path);
    match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => ext,
        _ => "",
    }
}

pub fn is_within_root(path: &str, root: &str) -> bool {
    if root == "/" {
        return path.starts_with('/');
    }
    if path == root {
        return true;
    }
    if let Some(rest) = path.strip_prefix(root) {
        return rest.starts_with('/');
    }
    false
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AssetKind {
    AudioWav,
    AudioFlac,
    AudioAiff,
    AudioCaf,
    AudioOgg,
    AudioMp3,
    MidiSmf,
    ImpulseResponse,
    SamplerInstrument,
    VideoReference,
    PeakCache,
    ProjectPreset,
    Other,
}

impl AssetKind {
    pub fn from_extension(ext: &str) -> Self {
        match ext.to_ascii_lowercase().as_str() {
            "wav" | "bwf" | "rf64" => Self::AudioWav,
            "flac" => Self::AudioFlac,
            "aif" | "aiff" | "aifc" => Self::AudioAiff,
            "caf" => Self::AudioCaf,
            "ogg" | "oga" => Self::AudioOgg,
            "mp3" => Self::AudioMp3,
            "mid" | "midi" | "smf" => Self::MidiSmf,
            "ir" | "imp" => Self::ImpulseResponse,
            "sfz" | "sf2" | "instrument" => Self::SamplerInstrument,
            "mp4" | "mov" | "mkv" | "avi" => Self::VideoReference,
            "peak" | "pkf" => Self::PeakCache,
            "preset" | "fxp" | "fxb" => Self::ProjectPreset,
            _ => Self::Other,
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::AudioWav => "WAV 音频",
            Self::AudioFlac => "FLAC 无损音频",
            Self::AudioAiff => "AIFF 音频",
            Self::AudioCaf => "CAF 音频",
            Self::AudioOgg => "OGG 音频",
            Self::AudioMp3 => "MP3 音频",
            Self::MidiSmf => "SMF MIDI 文件",
            Self::ImpulseResponse => "脉冲响应文件",
            Self::SamplerInstrument => "采样器乐器",
            Self::VideoReference => "参考视频",
            Self::PeakCache => "波形峰值缓存",
            Self::ProjectPreset => "工程预设",
            Self::Other => "其他资产",
        }
    }

    fn tag_byte(&self) -> u8 {
        match self {
            Self::AudioWav => 1,
            Self::AudioFlac => 2,
            Self::AudioAiff => 3,
            Self::AudioCaf => 4,
            Self::AudioOgg => 5,
            Self::AudioMp3 => 6,
            Self::MidiSmf => 7,
            Self::ImpulseResponse => 8,
            Self::SamplerInstrument => 9,
            Self::VideoReference => 10,
            Self::PeakCache => 11,
            Self::ProjectPreset => 12,
            Self::Other => 255,
        }
    }

    pub fn is_audio_stream(&self) -> bool {
        matches!(
            self,
            Self::AudioWav
                | Self::AudioFlac
                | Self::AudioAiff
                | Self::AudioCaf
                | Self::AudioOgg
                | Self::AudioMp3
                | Self::ImpulseResponse
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetReference {
    pub ref_id: String,
    pub track_id: String,
    pub clip_id: String,
    pub kind: AssetKind,
    pub declared_path: String,
    pub expected_size_bytes: u64,
    pub expected_quick_hash: Option<u64>,
    pub expected_sha256: Option<Sha256Digest>,
    pub sample_rate_hz: Option<u32>,
    pub channels: Option<u16>,
    pub frame_count: Option<u64>,
    pub required: bool,
}

impl AssetReference {
    pub fn validate(&self) -> Result<(), RelinkerError> {
        validate_non_empty_id("ref_id", &self.ref_id)?;
        validate_non_empty_id("track_id", &self.track_id)?;
        validate_non_empty_id("clip_id", &self.clip_id)?;
        let _ = normalize_asset_path(&self.declared_path)?;
        if let Some(sr) = self.sample_rate_hz
            && sr == 0
        {
            return Err(RelinkerError::InvalidSampleRate {
                ref_id: self.ref_id.clone(),
                sample_rate_hz: sr,
            });
        }
        if let Some(ch) = self.channels
            && ch == 0
        {
            return Err(RelinkerError::InvalidChannelCount {
                ref_id: self.ref_id.clone(),
                channels: ch,
            });
        }
        Ok(())
    }

    pub fn audio_format_matches(&self, candidate: &DiskAssetCandidate) -> bool {
        if let (Some(a), Some(b)) = (self.sample_rate_hz, candidate.sample_rate_hz)
            && a != b
        {
            return false;
        }
        if let (Some(a), Some(b)) = (self.channels, candidate.channels)
            && a != b
        {
            return false;
        }
        if let (Some(a), Some(b)) = (self.frame_count, candidate.frame_count)
            && a != b
        {
            return false;
        }
        true
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiskAssetCandidate {
    pub path: String,
    pub size_bytes: u64,
    pub quick_hash: u64,
    pub sha256: Sha256Digest,
    pub kind: AssetKind,
    pub sample_rate_hz: Option<u32>,
    pub channels: Option<u16>,
    pub frame_count: Option<u64>,
    pub modified_epoch_secs: u64,
    pub readable: bool,
}

impl DiskAssetCandidate {
    pub fn validate(&self) -> Result<String, RelinkerError> {
        let normalized = normalize_asset_path(&self.path)?;
        if let Some(sr) = self.sample_rate_hz
            && sr == 0
        {
            return Err(RelinkerError::InvalidAudioMetadata { path: normalized });
        }
        if let Some(ch) = self.channels
            && ch == 0
        {
            return Err(RelinkerError::InvalidAudioMetadata { path: normalized });
        }
        Ok(normalized)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaPoolEntry {
    pub canonical_id: String,
    pub canonical_path: String,
    pub size_bytes: u64,
    pub quick_hash: u64,
    pub sha256: Sha256Digest,
    pub kind: AssetKind,
    pub ref_count: usize,
    pub aliases: BTreeSet<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanonicalStrategy {
    PreferPoolRoot,
    PreferShortestPath,
    PreferHighestRefCount,
    PreferOldestModified,
    PreferLexicographical,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DedupPolicy {
    pub pool_root: String,
    pub strategy: CanonicalStrategy,
    pub require_same_kind: bool,
    pub min_file_size_bytes: u64,
    pub exclude_peak_cache: bool,
}

impl Default for DedupPolicy {
    fn default() -> Self {
        Self {
            pool_root: "media/pool".to_owned(),
            strategy: CanonicalStrategy::PreferPoolRoot,
            require_same_kind: true,
            min_file_size_bytes: 1,
            exclude_peak_cache: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DedupGroup {
    pub group_id: String,
    pub sha256: Sha256Digest,
    pub quick_hash: u64,
    pub size_bytes: u64,
    pub kind: AssetKind,
    pub canonical_path: String,
    pub duplicate_paths: Vec<String>,
    pub affected_ref_ids: Vec<String>,
    pub reclaimable_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DedupAction {
    pub ref_id: String,
    pub from_path: String,
    pub to_path: String,
    pub sha256: Sha256Digest,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DedupPlan {
    pub groups: Vec<DedupGroup>,
    pub actions: Vec<DedupAction>,
    pub path_rewrites: BTreeMap<String, String>,
    pub total_duplicate_files: usize,
    pub total_reclaimable_bytes: u64,
    pub skipped_small_files: usize,
    pub skipped_peak_caches: usize,
    pub quick_collision_avoided: usize,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DedupJournal {
    pub before_fingerprint: u64,
    pub after_fingerprint: u64,
    pub prior_paths: BTreeMap<String, String>,
    pub prior_pool: BTreeMap<String, MediaPoolEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DedupApplyResult {
    pub updated_refs: Vec<AssetReference>,
    pub pool_entries: BTreeMap<String, MediaPoolEntry>,
    pub rewritten_count: usize,
    pub reclaimed_bytes: u64,
    pub journal: DedupJournal,
}

fn compute_refs_fingerprint(refs: &[AssetReference]) -> u64 {
    let mut sorted: Vec<&AssetReference> = refs.iter().collect();
    sorted.sort_by(|a, b| a.ref_id.cmp(&b.ref_id));
    let mut hash = FNV_OFFSET_BASIS;
    fnv1a_feed_u64(&mut hash, sorted.len() as u64);
    for item in sorted {
        fnv1a_feed_str(&mut hash, &item.ref_id);
        fnv1a_feed_str(&mut hash, &item.track_id);
        fnv1a_feed_str(&mut hash, &item.clip_id);
        fnv1a_feed_u64(&mut hash, item.kind.tag_byte() as u64);
        fnv1a_feed_str(&mut hash, &item.declared_path);
        fnv1a_feed_u64(&mut hash, item.expected_size_bytes);
        if let Some(q) = item.expected_quick_hash {
            fnv1a_feed_u64(&mut hash, 1);
            fnv1a_feed_u64(&mut hash, q);
        } else {
            fnv1a_feed_u64(&mut hash, 0);
        }
        if let Some(digest) = item.expected_sha256 {
            fnv1a_feed_u64(&mut hash, 1);
            fnv1a_feed_bytes(&mut hash, digest.as_bytes());
        } else {
            fnv1a_feed_u64(&mut hash, 0);
        }
        fnv1a_feed_u64(&mut hash, item.required as u64);
    }
    hash
}

fn compute_dedup_plan_fingerprint(
    groups: &[DedupGroup],
    rewrites: &BTreeMap<String, String>,
    total_reclaimable_bytes: u64,
) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    fnv1a_feed_u64(&mut hash, groups.len() as u64);
    fnv1a_feed_u64(&mut hash, total_reclaimable_bytes);
    for group in groups {
        fnv1a_feed_str(&mut hash, &group.group_id);
        fnv1a_feed_bytes(&mut hash, group.sha256.as_bytes());
        fnv1a_feed_str(&mut hash, &group.canonical_path);
        for dup in &group.duplicate_paths {
            fnv1a_feed_str(&mut hash, dup);
        }
    }
    for (from, to) in rewrites {
        fnv1a_feed_str(&mut hash, from);
        fnv1a_feed_str(&mut hash, to);
    }
    hash
}

fn validate_references_and_candidates(
    refs: &[AssetReference],
    candidates: &[DiskAssetCandidate],
) -> Result<
    (
        BTreeMap<String, String>,
        BTreeMap<String, DiskAssetCandidate>,
    ),
    RelinkerError,
> {
    let mut seen_refs: BTreeSet<String> = BTreeSet::new();
    let mut normalized_ref_paths: BTreeMap<String, String> = BTreeMap::new();
    for item in refs {
        item.validate()?;
        if !seen_refs.insert(item.ref_id.clone()) {
            return Err(RelinkerError::DuplicateReferenceId {
                ref_id: item.ref_id.clone(),
            });
        }
        let norm = normalize_asset_path(&item.declared_path)?;
        normalized_ref_paths.insert(item.ref_id.clone(), norm);
    }

    let mut candidate_map: BTreeMap<String, DiskAssetCandidate> = BTreeMap::new();
    for cand in candidates {
        let norm = cand.validate()?;
        let mut cloned = cand.clone();
        cloned.path = norm.clone();
        if candidate_map.insert(norm.clone(), cloned).is_some() {
            return Err(RelinkerError::DuplicateDiskPath { path: norm });
        }
    }

    Ok((normalized_ref_paths, candidate_map))
}

fn select_canonical_path(
    paths: &[String],
    candidate_map: &BTreeMap<String, DiskAssetCandidate>,
    ref_counts: &BTreeMap<String, usize>,
    policy: &DedupPolicy,
    pool_root_norm: &str,
) -> Result<String, RelinkerError> {
    let mut best = paths.first().cloned().ok_or(RelinkerError::EmptyField {
        field: "去重组路径列表",
    })?;

    for path in paths.iter().skip(1) {
        if compare_canonical_candidate(
            path,
            &best,
            candidate_map,
            ref_counts,
            policy,
            pool_root_norm,
        ) == Ordering::Less
        {
            best = path.clone();
        }
    }
    Ok(best)
}

fn compare_canonical_candidate(
    a: &str,
    b: &str,
    candidate_map: &BTreeMap<String, DiskAssetCandidate>,
    ref_counts: &BTreeMap<String, usize>,
    policy: &DedupPolicy,
    pool_root_norm: &str,
) -> Ordering {
    let in_pool_a = is_within_root(a, pool_root_norm);
    let in_pool_b = is_within_root(b, pool_root_norm);
    let refs_a = ref_counts.get(a).copied().unwrap_or(0);
    let refs_b = ref_counts.get(b).copied().unwrap_or(0);
    let mtime_a = candidate_map
        .get(a)
        .map(|c| c.modified_epoch_secs)
        .unwrap_or(u64::MAX);
    let mtime_b = candidate_map
        .get(b)
        .map(|c| c.modified_epoch_secs)
        .unwrap_or(u64::MAX);

    let primary = match policy.strategy {
        CanonicalStrategy::PreferPoolRoot => in_pool_b.cmp(&in_pool_a),
        CanonicalStrategy::PreferShortestPath => a.len().cmp(&b.len()),
        CanonicalStrategy::PreferHighestRefCount => refs_b.cmp(&refs_a),
        CanonicalStrategy::PreferOldestModified => mtime_a.cmp(&mtime_b),
        CanonicalStrategy::PreferLexicographical => a.cmp(b),
    };

    if primary != Ordering::Equal {
        return primary;
    }

    in_pool_b
        .cmp(&in_pool_a)
        .then_with(|| refs_b.cmp(&refs_a))
        .then_with(|| a.len().cmp(&b.len()))
        .then_with(|| mtime_a.cmp(&mtime_b))
        .then_with(|| a.cmp(b))
}

pub fn plan_deduplication(
    refs: &[AssetReference],
    disk_assets: &[DiskAssetCandidate],
    policy: &DedupPolicy,
) -> Result<DedupPlan, RelinkerError> {
    let pool_root_norm = normalize_asset_path(&policy.pool_root)?;
    let (ref_paths, candidate_map) = validate_references_and_candidates(refs, disk_assets)?;

    let mut path_ref_ids: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut path_ref_counts: BTreeMap<String, usize> = BTreeMap::new();
    for (ref_id, path) in &ref_paths {
        path_ref_ids
            .entry(path.clone())
            .or_default()
            .push(ref_id.clone());
        *path_ref_counts.entry(path.clone()).or_insert(0) += 1;
    }

    let mut skipped_small_files = 0usize;
    let mut skipped_peak_caches = 0usize;
    let mut quick_buckets: BTreeMap<(u64, u64), Vec<&DiskAssetCandidate>> = BTreeMap::new();

    for cand in candidate_map.values() {
        if !cand.readable {
            continue;
        }
        if policy.exclude_peak_cache && cand.kind == AssetKind::PeakCache {
            skipped_peak_caches += 1;
            continue;
        }
        if cand.size_bytes < policy.min_file_size_bytes {
            skipped_small_files += 1;
            continue;
        }
        quick_buckets
            .entry((cand.size_bytes, cand.quick_hash))
            .or_default()
            .push(cand);
    }

    let mut quick_collision_avoided = 0usize;
    let mut groups: Vec<DedupGroup> = Vec::new();
    let mut actions: Vec<DedupAction> = Vec::new();
    let mut path_rewrites: BTreeMap<String, String> = BTreeMap::new();
    let mut total_duplicate_files = 0usize;
    let mut total_reclaimable_bytes = 0u64;

    for ((size_bytes, quick_hash), bucket) in quick_buckets {
        if bucket.len() < 2 {
            continue;
        }

        let mut verified_buckets: BTreeMap<
            (Sha256Digest, Option<AssetKind>),
            Vec<&DiskAssetCandidate>,
        > = BTreeMap::new();
        let mut distinct_digests: BTreeSet<Sha256Digest> = BTreeSet::new();
        for cand in bucket {
            distinct_digests.insert(cand.sha256);
            let kind_key = if policy.require_same_kind {
                Some(cand.kind)
            } else {
                None
            };
            verified_buckets
                .entry((cand.sha256, kind_key))
                .or_default()
                .push(cand);
        }
        if distinct_digests.len() > 1 {
            quick_collision_avoided += distinct_digests.len().saturating_sub(1);
        }

        for ((digest, _), exact_group) in verified_buckets {
            if exact_group.len() < 2 {
                continue;
            }
            let mut paths: Vec<String> = exact_group.iter().map(|c| c.path.clone()).collect();
            paths.sort();
            let canonical_path = select_canonical_path(
                &paths,
                &candidate_map,
                &path_ref_counts,
                policy,
                &pool_root_norm,
            )?;

            let mut duplicate_paths: Vec<String> = Vec::new();
            let mut affected_ref_ids: Vec<String> = Vec::new();
            for p in &paths {
                if p == &canonical_path {
                    continue;
                }
                duplicate_paths.push(p.clone());
                if let Some(existing) = path_rewrites.insert(p.clone(), canonical_path.clone())
                    && existing != canonical_path
                {
                    return Err(RelinkerError::ConflictingDedupSurvivor {
                        group_digest: digest.to_hex(),
                    });
                }
                if let Some(ref_list) = path_ref_ids.get(p) {
                    for rid in ref_list {
                        affected_ref_ids.push(rid.clone());
                        actions.push(DedupAction {
                            ref_id: rid.clone(),
                            from_path: p.clone(),
                            to_path: canonical_path.clone(),
                            sha256: digest,
                        });
                    }
                }
            }
            affected_ref_ids.sort();

            let dup_count = duplicate_paths.len();
            let reclaimable = size_bytes.checked_mul(dup_count as u64).ok_or(
                RelinkerError::ArithmeticOverflow {
                    context: "计算去重可回收字节数",
                },
            )?;
            total_duplicate_files = total_duplicate_files.checked_add(dup_count).ok_or(
                RelinkerError::ArithmeticOverflow {
                    context: "累计重复文件数量",
                },
            )?;
            total_reclaimable_bytes = total_reclaimable_bytes.checked_add(reclaimable).ok_or(
                RelinkerError::ArithmeticOverflow {
                    context: "累计可回收字节数",
                },
            )?;

            let digest_hex = digest.to_hex();
            let group_id = format!("dedup-{}", &digest_hex[..16]);
            let kind = exact_group[0].kind;
            groups.push(DedupGroup {
                group_id,
                sha256: digest,
                quick_hash,
                size_bytes,
                kind,
                canonical_path,
                duplicate_paths,
                affected_ref_ids,
                reclaimable_bytes: reclaimable,
            });
        }
    }

    actions.sort_by(|a, b| a.ref_id.cmp(&b.ref_id));
    let fingerprint =
        compute_dedup_plan_fingerprint(&groups, &path_rewrites, total_reclaimable_bytes);

    Ok(DedupPlan {
        groups,
        actions,
        path_rewrites,
        total_duplicate_files,
        total_reclaimable_bytes,
        skipped_small_files,
        skipped_peak_caches,
        quick_collision_avoided,
        fingerprint,
    })
}

pub fn build_media_pool(
    refs: &[AssetReference],
    disk_assets: &[DiskAssetCandidate],
) -> Result<BTreeMap<String, MediaPoolEntry>, RelinkerError> {
    let (ref_paths, candidate_map) = validate_references_and_candidates(refs, disk_assets)?;
    let mut pool: BTreeMap<String, MediaPoolEntry> = BTreeMap::new();
    let mut path_to_id: BTreeMap<String, String> = BTreeMap::new();

    for cand in candidate_map.values() {
        let hex = cand.sha256.to_hex();
        let canonical_id = format!("asset-{}", &hex[..16]);
        if let Some(entry) = pool.get_mut(&canonical_id) {
            entry.aliases.insert(cand.path.clone());
            path_to_id.insert(cand.path.clone(), canonical_id);
            continue;
        }
        let mut aliases = BTreeSet::new();
        aliases.insert(cand.path.clone());
        let entry = MediaPoolEntry {
            canonical_id: canonical_id.clone(),
            canonical_path: cand.path.clone(),
            size_bytes: cand.size_bytes,
            quick_hash: cand.quick_hash,
            sha256: cand.sha256,
            kind: cand.kind,
            ref_count: 0,
            aliases,
        };
        path_to_id.insert(cand.path.clone(), canonical_id.clone());
        pool.insert(canonical_id, entry);
    }

    for path in ref_paths.values() {
        if let Some(canonical_id) = path_to_id.get(path)
            && let Some(entry) = pool.get_mut(canonical_id)
        {
            entry.ref_count += 1;
        }
    }

    Ok(pool)
}

pub fn apply_deduplication(
    refs: &[AssetReference],
    disk_assets: &[DiskAssetCandidate],
    pool: &BTreeMap<String, MediaPoolEntry>,
    plan: &DedupPlan,
) -> Result<DedupApplyResult, RelinkerError> {
    let expected_fp = compute_dedup_plan_fingerprint(
        &plan.groups,
        &plan.path_rewrites,
        plan.total_reclaimable_bytes,
    );
    if expected_fp != plan.fingerprint {
        return Err(RelinkerError::FingerprintMismatch {
            expected: expected_fp,
            actual: plan.fingerprint,
        });
    }

    let before_fingerprint = compute_refs_fingerprint(refs);
    let mut prior_paths: BTreeMap<String, String> = BTreeMap::new();
    let mut updated_refs: Vec<AssetReference> = Vec::with_capacity(refs.len());
    let mut rewritten_count = 0usize;

    for item in refs {
        let norm = normalize_asset_path(&item.declared_path)?;
        prior_paths.insert(item.ref_id.clone(), item.declared_path.clone());
        let mut cloned = item.clone();
        if let Some(target) = plan.path_rewrites.get(&norm) {
            cloned.declared_path = target.clone();
            rewritten_count += 1;
        }
        updated_refs.push(cloned);
    }

    let mut next_pool = pool.clone();
    let disk_map: BTreeMap<String, &DiskAssetCandidate> = {
        let mut m = BTreeMap::new();
        for c in disk_assets {
            let norm = normalize_asset_path(&c.path)?;
            m.insert(norm, c);
        }
        m
    };

    for group in &plan.groups {
        let hex = group.sha256.to_hex();
        let canonical_id = format!("asset-{}", &hex[..16]);
        let entry = next_pool
            .entry(canonical_id.clone())
            .or_insert_with(|| MediaPoolEntry {
                canonical_id,
                canonical_path: group.canonical_path.clone(),
                size_bytes: group.size_bytes,
                quick_hash: group.quick_hash,
                sha256: group.sha256,
                kind: group.kind,
                ref_count: 0,
                aliases: BTreeSet::new(),
            });
        entry.canonical_path = group.canonical_path.clone();
        entry.aliases.insert(group.canonical_path.clone());
        for dup in &group.duplicate_paths {
            entry.aliases.insert(dup.clone());
        }
        if let Some(cand) = disk_map.get(&group.canonical_path) {
            entry.size_bytes = cand.size_bytes;
            entry.quick_hash = cand.quick_hash;
            entry.sha256 = cand.sha256;
        }
    }

    for entry in next_pool.values_mut() {
        entry.ref_count = 0;
    }
    let mut alias_to_id: BTreeMap<String, String> = BTreeMap::new();
    for entry in next_pool.values() {
        for alias in &entry.aliases {
            alias_to_id.insert(alias.clone(), entry.canonical_id.clone());
        }
        alias_to_id.insert(entry.canonical_path.clone(), entry.canonical_id.clone());
    }
    for item in &updated_refs {
        let norm = normalize_asset_path(&item.declared_path)?;
        if let Some(cid) = alias_to_id.get(&norm)
            && let Some(entry) = next_pool.get_mut(cid)
        {
            entry.ref_count += 1;
        }
    }

    let after_fingerprint = compute_refs_fingerprint(&updated_refs);
    let journal = DedupJournal {
        before_fingerprint,
        after_fingerprint,
        prior_paths,
        prior_pool: pool.clone(),
    };

    Ok(DedupApplyResult {
        updated_refs,
        pool_entries: next_pool,
        rewritten_count,
        reclaimed_bytes: plan.total_reclaimable_bytes,
        journal,
    })
}

pub fn rollback_dedup(
    current_refs: &[AssetReference],
    journal: &DedupJournal,
) -> Result<(Vec<AssetReference>, BTreeMap<String, MediaPoolEntry>), RelinkerError> {
    if journal.prior_paths.is_empty() && journal.prior_pool.is_empty() {
        return Err(RelinkerError::EmptyRollbackJournal);
    }
    let current_fp = compute_refs_fingerprint(current_refs);
    if current_fp != journal.after_fingerprint {
        return Err(RelinkerError::FingerprintMismatch {
            expected: journal.after_fingerprint,
            actual: current_fp,
        });
    }

    let mut restored: Vec<AssetReference> = Vec::with_capacity(current_refs.len());
    for item in current_refs {
        let prior = journal.prior_paths.get(&item.ref_id).ok_or_else(|| {
            RelinkerError::UnknownReference {
                ref_id: item.ref_id.clone(),
            }
        })?;
        let mut cloned = item.clone();
        cloned.declared_path = prior.clone();
        restored.push(cloned);
    }

    let restored_fp = compute_refs_fingerprint(&restored);
    if restored_fp != journal.before_fingerprint {
        return Err(RelinkerError::FingerprintMismatch {
            expected: journal.before_fingerprint,
            actual: restored_fp,
        });
    }

    Ok((restored, journal.prior_pool.clone()))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LinkHealth {
    Healthy,
    HealthyChecksumUnknown,
    SizeMismatch,
    ChecksumMismatch,
    Missing,
}

impl LinkHealth {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Healthy => "正常",
            Self::HealthyChecksumUnknown => "路径存在但无预期校验和",
            Self::SizeMismatch => "文件大小不匹配",
            Self::ChecksumMismatch => "校验和不匹配",
            Self::Missing => "文件缺失断链",
        }
    }

    pub fn needs_relink(&self) -> bool {
        matches!(
            self,
            Self::SizeMismatch | Self::ChecksumMismatch | Self::Missing
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MatchConfidence {
    ExactChecksum,
    QuickHashMatch,
    FilenameAndSize,
    StemAndSize,
    FuzzyName,
}

impl MatchConfidence {
    pub fn base_score(&self) -> u32 {
        match self {
            Self::ExactChecksum => 1000,
            Self::QuickHashMatch => 900,
            Self::FilenameAndSize => 820,
            Self::StemAndSize => 720,
            Self::FuzzyName => 550,
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::ExactChecksum => "SHA-256 精确匹配",
            Self::QuickHashMatch => "大小与快速指纹匹配",
            Self::FilenameAndSize => "文件名与大小匹配",
            Self::StemAndSize => "主文件名与大小匹配",
            Self::FuzzyName => "模糊名称相似度匹配",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AmbiguousPolicy {
    FlagForReview,
    PickHighestScore,
    PreferSameSubdir,
    PreferNewest,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelinkPolicy {
    pub allowed_roots: Vec<String>,
    pub enforce_allowed_roots: bool,
    pub min_auto_relink_score: u32,
    pub fuzzy_min_similarity_permille: u32,
    pub max_size_tolerance_bytes: u64,
    pub require_audio_format_match: bool,
    pub ambiguous_policy: AmbiguousPolicy,
    pub verify_existing_checksums: bool,
}

impl Default for RelinkPolicy {
    fn default() -> Self {
        Self {
            allowed_roots: Vec::new(),
            enforce_allowed_roots: false,
            min_auto_relink_score: 720,
            fuzzy_min_similarity_permille: 650,
            max_size_tolerance_bytes: 0,
            require_audio_format_match: true,
            ambiguous_policy: AmbiguousPolicy::FlagForReview,
            verify_existing_checksums: true,
        }
    }
}

impl RelinkPolicy {
    pub fn validate(&self) -> Result<Vec<String>, RelinkerError> {
        if self.min_auto_relink_score > 1000 {
            return Err(RelinkerError::InvalidThreshold {
                score: self.min_auto_relink_score,
            });
        }
        if self.fuzzy_min_similarity_permille > 1000 {
            return Err(RelinkerError::InvalidThreshold {
                score: self.fuzzy_min_similarity_permille,
            });
        }
        let mut norm_roots = Vec::with_capacity(self.allowed_roots.len());
        for root in &self.allowed_roots {
            norm_roots.push(normalize_asset_path(root)?);
        }
        Ok(norm_roots)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandidateMatch {
    pub path: String,
    pub confidence: MatchConfidence,
    pub score: u32,
    pub name_similarity_permille: u32,
    pub same_subdir: bool,
    pub modified_epoch_secs: u64,
    pub size_delta_bytes: u64,
    pub audio_format_ok: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RelinkStatus {
    UnchangedHealthy,
    AutoRelinked,
    NeedsManualReview,
    AmbiguousConflict,
    UnresolvedMissing,
}

impl RelinkStatus {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::UnchangedHealthy => "健康无需重连",
            Self::AutoRelinked => "可自动重连",
            Self::NeedsManualReview => "需人工复核",
            Self::AmbiguousConflict => "存在多候选歧义",
            Self::UnresolvedMissing => "未找到匹配候选",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelinkDecision {
    pub ref_id: String,
    pub health: LinkHealth,
    pub status: RelinkStatus,
    pub original_path: String,
    pub target_path: Option<String>,
    pub chosen_confidence: Option<MatchConfidence>,
    pub chosen_score: Option<u32>,
    pub candidates: Vec<CandidateMatch>,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelinkSummary {
    pub total_refs: usize,
    pub healthy_refs: usize,
    pub broken_refs: usize,
    pub auto_relinked: usize,
    pub manual_review: usize,
    pub ambiguous_conflicts: usize,
    pub unresolved_missing: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelinkPlan {
    pub decisions: Vec<RelinkDecision>,
    pub summary: RelinkSummary,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelinkJournal {
    pub before_fingerprint: u64,
    pub after_fingerprint: u64,
    pub prior_refs: BTreeMap<String, AssetReference>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelinkApplyResult {
    pub updated_refs: Vec<AssetReference>,
    pub applied_count: usize,
    pub journal: RelinkJournal,
}

fn compute_relink_plan_fingerprint(decisions: &[RelinkDecision]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    fnv1a_feed_u64(&mut hash, decisions.len() as u64);
    for d in decisions {
        fnv1a_feed_str(&mut hash, &d.ref_id);
        fnv1a_feed_str(&mut hash, &d.original_path);
        fnv1a_feed_str(&mut hash, d.status.label_zh());
        if let Some(target) = &d.target_path {
            fnv1a_feed_u64(&mut hash, 1);
            fnv1a_feed_str(&mut hash, target);
        } else {
            fnv1a_feed_u64(&mut hash, 0);
        }
        fnv1a_feed_u64(&mut hash, d.chosen_score.unwrap_or(0) as u64);
    }
    hash
}

pub fn levenshtein_distance(a: &str, b: &str) -> usize {
    let lhs: Vec<char> = a.chars().take(MAX_FUZZY_NAME_LEN).collect();
    let rhs: Vec<char> = b.chars().take(MAX_FUZZY_NAME_LEN).collect();
    if lhs.is_empty() {
        return rhs.len();
    }
    if rhs.is_empty() {
        return lhs.len();
    }

    let mut prev: Vec<usize> = (0..=rhs.len()).collect();
    let mut curr: Vec<usize> = vec![0; rhs.len() + 1];

    for (i, lc) in lhs.iter().enumerate() {
        curr[0] = i + 1;
        for (j, rc) in rhs.iter().enumerate() {
            let cost = if lc == rc { 0 } else { 1 };
            let del = prev[j + 1] + 1;
            let ins = curr[j] + 1;
            let sub = prev[j] + cost;
            curr[j + 1] = del.min(ins).min(sub);
        }
        prev.copy_from_slice(&curr);
    }

    prev[rhs.len()]
}

pub fn name_similarity_permille(a: &str, b: &str) -> u32 {
    let la = a.to_ascii_lowercase();
    let lb = b.to_ascii_lowercase();
    if la.is_empty() && lb.is_empty() {
        return 1000;
    }
    if la == lb {
        return 1000;
    }
    let max_len = la
        .chars()
        .count()
        .max(lb.chars().count())
        .min(MAX_FUZZY_NAME_LEN);
    if max_len == 0 {
        return 0;
    }
    let dist = levenshtein_distance(&la, &lb);
    let kept = max_len.saturating_sub(dist);
    ((kept as u64 * 1000) / max_len as u64) as u32
}

fn evaluate_link_health(
    item: &AssetReference,
    norm_path: &str,
    candidate_map: &BTreeMap<String, DiskAssetCandidate>,
    verify_checksums: bool,
) -> LinkHealth {
    let Some(cand) = candidate_map.get(norm_path) else {
        return LinkHealth::Missing;
    };
    if !cand.readable {
        return LinkHealth::Missing;
    }
    if item.expected_size_bytes > 0 && cand.size_bytes != item.expected_size_bytes {
        return LinkHealth::SizeMismatch;
    }
    if !verify_checksums {
        return LinkHealth::Healthy;
    }
    if let Some(expected_sha) = item.expected_sha256 {
        if cand.sha256.constant_time_eq(&expected_sha) {
            return LinkHealth::Healthy;
        }
        return LinkHealth::ChecksumMismatch;
    }
    if let Some(expected_quick) = item.expected_quick_hash {
        if cand.quick_hash == expected_quick {
            return LinkHealth::Healthy;
        }
        return LinkHealth::ChecksumMismatch;
    }
    LinkHealth::HealthyChecksumUnknown
}

fn is_candidate_allowed(path: &str, allowed_roots: &[String], enforce: bool) -> bool {
    if !enforce || allowed_roots.is_empty() {
        return true;
    }
    allowed_roots.iter().any(|root| is_within_root(path, root))
}

fn score_candidate(
    item: &AssetReference,
    norm_ref_path: &str,
    cand: &DiskAssetCandidate,
    policy: &RelinkPolicy,
) -> Option<CandidateMatch> {
    if !cand.readable {
        return None;
    }
    let ref_name = file_name_of(norm_ref_path);
    let cand_name = file_name_of(&cand.path);
    let ref_stem = stem_of(norm_ref_path);
    let cand_stem = stem_of(&cand.path);
    let ref_parent = parent_of(norm_ref_path);
    let cand_parent = parent_of(&cand.path);
    let same_subdir = !ref_parent.is_empty() && ref_parent == cand_parent;

    let size_delta = item.expected_size_bytes.abs_diff(cand.size_bytes);
    let audio_format_ok = item.audio_format_matches(cand);
    let sim = name_similarity_permille(ref_stem, cand_stem);

    if let Some(expected_sha) = item.expected_sha256
        && cand.sha256.constant_time_eq(&expected_sha)
        && (item.expected_size_bytes == 0 || size_delta == 0)
    {
        let mut score = MatchConfidence::ExactChecksum.base_score();
        if !audio_format_ok && policy.require_audio_format_match {
            score = score.saturating_sub(20);
        }
        return Some(CandidateMatch {
            path: cand.path.clone(),
            confidence: MatchConfidence::ExactChecksum,
            score,
            name_similarity_permille: sim,
            same_subdir,
            modified_epoch_secs: cand.modified_epoch_secs,
            size_delta_bytes: size_delta,
            audio_format_ok,
        });
    }

    if let Some(expected_quick) = item.expected_quick_hash
        && item.expected_size_bytes > 0
        && size_delta == 0
        && cand.quick_hash == expected_quick
    {
        if policy.require_audio_format_match && !audio_format_ok {
            return None;
        }
        let bonus = if same_subdir { 15 } else { 0 };
        return Some(CandidateMatch {
            path: cand.path.clone(),
            confidence: MatchConfidence::QuickHashMatch,
            score: (MatchConfidence::QuickHashMatch.base_score() + bonus).min(999),
            name_similarity_permille: sim,
            same_subdir,
            modified_epoch_secs: cand.modified_epoch_secs,
            size_delta_bytes: size_delta,
            audio_format_ok,
        });
    }

    if policy.require_audio_format_match && !audio_format_ok {
        return None;
    }

    if item.expected_size_bytes > 0 && size_delta == 0 && ref_name.eq_ignore_ascii_case(cand_name) {
        let bonus = if same_subdir { 25 } else { 0 };
        return Some(CandidateMatch {
            path: cand.path.clone(),
            confidence: MatchConfidence::FilenameAndSize,
            score: (MatchConfidence::FilenameAndSize.base_score() + bonus).min(899),
            name_similarity_permille: sim,
            same_subdir,
            modified_epoch_secs: cand.modified_epoch_secs,
            size_delta_bytes: size_delta,
            audio_format_ok,
        });
    }

    if item.expected_size_bytes > 0 && size_delta == 0 && ref_stem.eq_ignore_ascii_case(cand_stem) {
        let bonus = if same_subdir { 20 } else { 0 };
        return Some(CandidateMatch {
            path: cand.path.clone(),
            confidence: MatchConfidence::StemAndSize,
            score: (MatchConfidence::StemAndSize.base_score() + bonus).min(819),
            name_similarity_permille: sim,
            same_subdir,
            modified_epoch_secs: cand.modified_epoch_secs,
            size_delta_bytes: size_delta,
            audio_format_ok,
        });
    }

    if sim >= policy.fuzzy_min_similarity_permille
        && (item.expected_size_bytes == 0 || size_delta <= policy.max_size_tolerance_bytes)
    {
        let bonus = (sim.saturating_sub(policy.fuzzy_min_similarity_permille)) / 4
            + if same_subdir { 15 } else { 0 };
        let score = (MatchConfidence::FuzzyName.base_score() + bonus).min(719);
        return Some(CandidateMatch {
            path: cand.path.clone(),
            confidence: MatchConfidence::FuzzyName,
            score,
            name_similarity_permille: sim,
            same_subdir,
            modified_epoch_secs: cand.modified_epoch_secs,
            size_delta_bytes: size_delta,
            audio_format_ok,
        });
    }

    None
}

pub fn plan_relink(
    refs: &[AssetReference],
    disk_assets: &[DiskAssetCandidate],
    policy: &RelinkPolicy,
) -> Result<RelinkPlan, RelinkerError> {
    let norm_roots = policy.validate()?;
    let (ref_paths, candidate_map) = validate_references_and_candidates(refs, disk_assets)?;

    let mut ordered_refs: Vec<&AssetReference> = refs.iter().collect();
    ordered_refs.sort_by(|a, b| a.ref_id.cmp(&b.ref_id));

    let mut decisions: Vec<RelinkDecision> = Vec::with_capacity(ordered_refs.len());
    let mut healthy_refs = 0usize;
    let mut broken_refs = 0usize;
    let mut auto_relinked = 0usize;
    let mut manual_review = 0usize;
    let mut ambiguous_conflicts = 0usize;
    let mut unresolved_missing = 0usize;

    for item in ordered_refs {
        let norm_ref_path =
            ref_paths
                .get(&item.ref_id)
                .ok_or_else(|| RelinkerError::UnknownReference {
                    ref_id: item.ref_id.clone(),
                })?;
        let health = evaluate_link_health(
            item,
            norm_ref_path,
            &candidate_map,
            policy.verify_existing_checksums,
        );

        if !health.needs_relink() {
            healthy_refs += 1;
            decisions.push(RelinkDecision {
                ref_id: item.ref_id.clone(),
                health,
                status: RelinkStatus::UnchangedHealthy,
                original_path: norm_ref_path.clone(),
                target_path: None,
                chosen_confidence: None,
                chosen_score: None,
                candidates: Vec::new(),
                reason_zh: health.label_zh().to_owned(),
            });
            continue;
        }

        broken_refs += 1;
        let mut matches: Vec<CandidateMatch> = Vec::new();
        for cand in candidate_map.values() {
            if cand.path == *norm_ref_path {
                continue;
            }
            if !is_candidate_allowed(&cand.path, &norm_roots, policy.enforce_allowed_roots) {
                continue;
            }
            if let Some(m) = score_candidate(item, norm_ref_path, cand, policy) {
                matches.push(m);
            }
        }

        matches.sort_by(|a, b| {
            b.score
                .cmp(&a.score)
                .then_with(|| b.same_subdir.cmp(&a.same_subdir))
                .then_with(|| b.modified_epoch_secs.cmp(&a.modified_epoch_secs))
                .then_with(|| a.path.cmp(&b.path))
        });

        if matches.is_empty() {
            unresolved_missing += 1;
            decisions.push(RelinkDecision {
                ref_id: item.ref_id.clone(),
                health,
                status: RelinkStatus::UnresolvedMissing,
                original_path: norm_ref_path.clone(),
                target_path: None,
                chosen_confidence: None,
                chosen_score: None,
                candidates: matches,
                reason_zh: "未在允许目录中找到符合条件的候选资产".to_owned(),
            });
            continue;
        }

        let top_score = matches[0].score;
        let tied_count = matches.iter().take_while(|m| m.score == top_score).count();

        if tied_count > 1 && policy.ambiguous_policy == AmbiguousPolicy::FlagForReview {
            ambiguous_conflicts += 1;
            decisions.push(RelinkDecision {
                ref_id: item.ref_id.clone(),
                health,
                status: RelinkStatus::AmbiguousConflict,
                original_path: norm_ref_path.clone(),
                target_path: None,
                chosen_confidence: Some(matches[0].confidence),
                chosen_score: Some(top_score),
                candidates: matches,
                reason_zh: format!(
                    "存在 {tied_count} 个同分候选资产（分值 {top_score}），需人工消歧"
                ),
            });
            continue;
        }

        let chosen = match policy.ambiguous_policy {
            AmbiguousPolicy::PreferSameSubdir if tied_count > 1 => {
                let mut pool: Vec<&CandidateMatch> = matches.iter().take(tied_count).collect();
                pool.sort_by(|a, b| {
                    b.same_subdir
                        .cmp(&a.same_subdir)
                        .then_with(|| a.path.cmp(&b.path))
                });
                pool[0].clone()
            }
            AmbiguousPolicy::PreferNewest if tied_count > 1 => {
                let mut pool: Vec<&CandidateMatch> = matches.iter().take(tied_count).collect();
                pool.sort_by(|a, b| {
                    b.modified_epoch_secs
                        .cmp(&a.modified_epoch_secs)
                        .then_with(|| a.path.cmp(&b.path))
                });
                pool[0].clone()
            }
            _ => matches[0].clone(),
        };

        if chosen.score >= policy.min_auto_relink_score {
            auto_relinked += 1;
            decisions.push(RelinkDecision {
                ref_id: item.ref_id.clone(),
                health,
                status: RelinkStatus::AutoRelinked,
                original_path: norm_ref_path.clone(),
                target_path: Some(chosen.path.clone()),
                chosen_confidence: Some(chosen.confidence),
                chosen_score: Some(chosen.score),
                candidates: matches,
                reason_zh: format!("{}（评分 {}）", chosen.confidence.label_zh(), chosen.score),
            });
        } else {
            manual_review += 1;
            decisions.push(RelinkDecision {
                ref_id: item.ref_id.clone(),
                health,
                status: RelinkStatus::NeedsManualReview,
                original_path: norm_ref_path.clone(),
                target_path: Some(chosen.path.clone()),
                chosen_confidence: Some(chosen.confidence),
                chosen_score: Some(chosen.score),
                candidates: matches,
                reason_zh: format!(
                    "最佳候选评分 {} 低于自动重连阈值 {}",
                    chosen.score, policy.min_auto_relink_score
                ),
            });
        }
    }

    let summary = RelinkSummary {
        total_refs: refs.len(),
        healthy_refs,
        broken_refs,
        auto_relinked,
        manual_review,
        ambiguous_conflicts,
        unresolved_missing,
    };
    let fingerprint = compute_relink_plan_fingerprint(&decisions);

    Ok(RelinkPlan {
        decisions,
        summary,
        fingerprint,
    })
}

pub fn apply_relink(
    refs: &[AssetReference],
    disk_assets: &[DiskAssetCandidate],
    plan: &RelinkPlan,
    policy: &RelinkPolicy,
) -> Result<RelinkApplyResult, RelinkerError> {
    let norm_roots = policy.validate()?;
    let expected_fp = compute_relink_plan_fingerprint(&plan.decisions);
    if expected_fp != plan.fingerprint {
        return Err(RelinkerError::FingerprintMismatch {
            expected: expected_fp,
            actual: plan.fingerprint,
        });
    }

    let (_, candidate_map) = validate_references_and_candidates(refs, disk_assets)?;
    let before_fingerprint = compute_refs_fingerprint(refs);
    let mut prior_refs: BTreeMap<String, AssetReference> = BTreeMap::new();
    let mut ref_index: BTreeMap<String, AssetReference> = BTreeMap::new();
    for item in refs {
        prior_refs.insert(item.ref_id.clone(), item.clone());
        ref_index.insert(item.ref_id.clone(), item.clone());
    }

    let mut applied_count = 0usize;
    for decision in &plan.decisions {
        if decision.status != RelinkStatus::AutoRelinked {
            continue;
        }
        let Some(target_path) = &decision.target_path else {
            return Err(RelinkerError::IncompatibleRelinkStatus {
                ref_id: decision.ref_id.clone(),
            });
        };
        let norm_target = normalize_asset_path(target_path)?;
        if !is_candidate_allowed(&norm_target, &norm_roots, policy.enforce_allowed_roots) {
            return Err(RelinkerError::CandidateOutsideAllowedRoots { path: norm_target });
        }
        let cand =
            candidate_map
                .get(&norm_target)
                .ok_or_else(|| RelinkerError::UnreadableCandidate {
                    path: norm_target.clone(),
                })?;
        if !cand.readable {
            return Err(RelinkerError::UnreadableCandidate { path: norm_target });
        }
        let entry =
            ref_index
                .get_mut(&decision.ref_id)
                .ok_or_else(|| RelinkerError::UnknownReference {
                    ref_id: decision.ref_id.clone(),
                })?;
        entry.declared_path = norm_target;
        entry.expected_size_bytes = cand.size_bytes;
        entry.expected_quick_hash = Some(cand.quick_hash);
        entry.expected_sha256 = Some(cand.sha256);
        applied_count += 1;
    }

    let mut updated_refs: Vec<AssetReference> = Vec::with_capacity(refs.len());
    for item in refs {
        let updated =
            ref_index
                .remove(&item.ref_id)
                .ok_or_else(|| RelinkerError::UnknownReference {
                    ref_id: item.ref_id.clone(),
                })?;
        updated_refs.push(updated);
    }

    let after_fingerprint = compute_refs_fingerprint(&updated_refs);
    let journal = RelinkJournal {
        before_fingerprint,
        after_fingerprint,
        prior_refs,
    };

    Ok(RelinkApplyResult {
        updated_refs,
        applied_count,
        journal,
    })
}

pub fn rollback_relink(
    current_refs: &[AssetReference],
    journal: &RelinkJournal,
) -> Result<Vec<AssetReference>, RelinkerError> {
    if journal.prior_refs.is_empty() {
        return Err(RelinkerError::EmptyRollbackJournal);
    }
    let current_fp = compute_refs_fingerprint(current_refs);
    if current_fp != journal.after_fingerprint {
        return Err(RelinkerError::FingerprintMismatch {
            expected: journal.after_fingerprint,
            actual: current_fp,
        });
    }

    let mut restored: Vec<AssetReference> = Vec::with_capacity(current_refs.len());
    for item in current_refs {
        let prior = journal.prior_refs.get(&item.ref_id).ok_or_else(|| {
            RelinkerError::UnknownReference {
                ref_id: item.ref_id.clone(),
            }
        })?;
        restored.push(prior.clone());
    }

    let restored_fp = compute_refs_fingerprint(&restored);
    if restored_fp != journal.before_fingerprint {
        return Err(RelinkerError::FingerprintMismatch {
            expected: journal.before_fingerprint,
            actual: restored_fp,
        });
    }

    Ok(restored)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetAuditReport {
    pub dedup_plan: DedupPlan,
    pub relink_plan: RelinkPlan,
    pub orphan_disk_paths: BTreeSet<String>,
    pub orphan_bytes: u64,
    pub missing_required_refs: Vec<String>,
    pub pool_valid: bool,
}

pub fn audit_pool_invariants(
    refs: &[AssetReference],
    pool: &BTreeMap<String, MediaPoolEntry>,
) -> Result<(), RelinkerError> {
    let mut seen_ids: BTreeSet<String> = BTreeSet::new();
    let mut seen_canonical_paths: BTreeSet<String> = BTreeSet::new();
    let mut alias_owner: BTreeMap<String, String> = BTreeMap::new();

    for (key, entry) in pool {
        if key != &entry.canonical_id {
            return Err(RelinkerError::MissingPoolEntry {
                canonical_id: key.clone(),
            });
        }
        if !seen_ids.insert(entry.canonical_id.clone()) {
            return Err(RelinkerError::DuplicateCanonicalId {
                canonical_id: entry.canonical_id.clone(),
            });
        }
        let norm_canonical = normalize_asset_path(&entry.canonical_path)?;
        if !seen_canonical_paths.insert(norm_canonical.clone()) {
            return Err(RelinkerError::DuplicateCanonicalPath {
                path: norm_canonical,
            });
        }
        if let Some(prev) = alias_owner.insert(norm_canonical.clone(), entry.canonical_id.clone())
            && prev != entry.canonical_id
        {
            return Err(RelinkerError::PoolAliasCollision {
                alias_path: norm_canonical,
            });
        }
        for alias in &entry.aliases {
            let norm_alias = normalize_asset_path(alias)?;
            if let Some(prev) = alias_owner.insert(norm_alias.clone(), entry.canonical_id.clone())
                && prev != entry.canonical_id
            {
                return Err(RelinkerError::PoolAliasCollision {
                    alias_path: norm_alias,
                });
            }
        }
    }

    let mut counted: BTreeMap<String, usize> = BTreeMap::new();
    for item in refs {
        let norm = normalize_asset_path(&item.declared_path)?;
        if let Some(cid) = alias_owner.get(&norm) {
            *counted.entry(cid.clone()).or_insert(0) += 1;
        }
    }

    for entry in pool.values() {
        let actual = counted.get(&entry.canonical_id).copied().unwrap_or(0);
        if actual != entry.ref_count {
            return Err(RelinkerError::PoolRefCountMismatch {
                canonical_id: entry.canonical_id.clone(),
                expected: entry.ref_count,
                actual,
            });
        }
    }

    Ok(())
}

pub fn run_asset_health_audit(
    refs: &[AssetReference],
    disk_assets: &[DiskAssetCandidate],
    dedup_policy: &DedupPolicy,
    relink_policy: &RelinkPolicy,
) -> Result<AssetAuditReport, RelinkerError> {
    let dedup_plan = plan_deduplication(refs, disk_assets, dedup_policy)?;
    let relink_plan = plan_relink(refs, disk_assets, relink_policy)?;
    let pool = build_media_pool(refs, disk_assets)?;
    let pool_valid = audit_pool_invariants(refs, &pool).is_ok();

    let mut referenced_paths: BTreeSet<String> = BTreeSet::new();
    let mut missing_required_refs: Vec<String> = Vec::new();
    for item in refs {
        referenced_paths.insert(normalize_asset_path(&item.declared_path)?);
    }
    for decision in &relink_plan.decisions {
        if let Some(target) = &decision.target_path {
            referenced_paths.insert(normalize_asset_path(target)?);
        }
        if decision.status == RelinkStatus::UnresolvedMissing
            && let Some(item) = refs.iter().find(|r| r.ref_id == decision.ref_id)
            && item.required
        {
            missing_required_refs.push(item.ref_id.clone());
        }
    }
    missing_required_refs.sort();

    let mut orphan_disk_paths: BTreeSet<String> = BTreeSet::new();
    let mut orphan_bytes = 0u64;
    for cand in disk_assets {
        let norm = normalize_asset_path(&cand.path)?;
        if !referenced_paths.contains(&norm) {
            orphan_disk_paths.insert(norm);
            orphan_bytes = orphan_bytes.checked_add(cand.size_bytes).ok_or(
                RelinkerError::ArithmeticOverflow {
                    context: "统计孤立磁盘资产字节数",
                },
            )?;
        }
    }

    Ok(AssetAuditReport {
        dedup_plan,
        relink_plan,
        orphan_disk_paths,
        orphan_bytes,
        missing_required_refs,
        pool_valid,
    })
}

pub fn format_audit_summary_zh(report: &AssetAuditReport) -> String {
    let mut lines = Vec::new();
    lines.push("工程资产健康审计报告".to_owned());
    lines.push(format!(
        "引用总数：{}，健康：{}，断链或异常：{}",
        report.relink_plan.summary.total_refs,
        report.relink_plan.summary.healthy_refs,
        report.relink_plan.summary.broken_refs
    ));
    lines.push(format!(
        "重连建议：自动重连 {}，人工复核 {}，多候选歧义 {}，未解决缺失 {}",
        report.relink_plan.summary.auto_relinked,
        report.relink_plan.summary.manual_review,
        report.relink_plan.summary.ambiguous_conflicts,
        report.relink_plan.summary.unresolved_missing
    ));
    lines.push(format!(
        "去重统计：重复组 {}，重复文件 {}，可回收字节 {}，快速指纹碰撞拦截 {}",
        report.dedup_plan.groups.len(),
        report.dedup_plan.total_duplicate_files,
        report.dedup_plan.total_reclaimable_bytes,
        report.dedup_plan.quick_collision_avoided
    ));
    lines.push(format!(
        "孤立磁盘资产：{} 个（{} 字节），资产池不变量：{}",
        report.orphan_disk_paths.len(),
        report.orphan_bytes,
        if report.pool_valid {
            "通过"
        } else {
            "异常"
        }
    ));
    if !report.missing_required_refs.is_empty() {
        lines.push(format!(
            "缺失的必需引用：{}",
            report.missing_required_refs.join("、")
        ));
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests;
