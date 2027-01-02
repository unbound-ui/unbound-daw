use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_DEFAULT_QUEUE_SIZE: usize = 4096;
const MAX_DEFAULT_CONCURRENCY: usize = 64;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MAX_TAIL_MS: u32 = 60_000;
const MANIFEST_SCHEMA_VERSION: u32 = 1;
const MAX_IDENTIFIER_LEN: usize = 128;
const MAX_PATH_LEN: usize = 512;
const MAX_TAGS_PER_JOB: usize = 32;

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StemBounceError {
    EmptyField(&'static str),
    InvalidIdentifier {
        field: &'static str,
        value: String,
    },
    InvalidPath(String),
    InvalidTemplate(String),
    InvalidConcurrency(usize),
    InvalidQueueSize(usize),
    QueueFull {
        limit: usize,
    },
    DuplicateJobId(String),
    JobNotFound(String),
    DuplicateOutputPath(String),
    InvalidSampleRange {
        start: u64,
        end: u64,
    },
    InvalidSampleRate(u32),
    InvalidTailMs(u32),
    InvalidNormalizeLevel(i32),
    InvalidMaxAttempts(u32),
    RetryLimitReached(String),
    InvalidStateTransition {
        job_id: String,
        from: BounceJobStatus,
        to: BounceJobStatus,
    },
    MissingDependency {
        job_id: String,
        dependency_id: String,
    },
    DependencyCycle(Vec<String>),
    InvalidChecksumFormat {
        algorithm: ChecksumAlgorithm,
        value: String,
    },
    ChecksumMismatch {
        job_id: String,
        expected_hex: String,
        actual_hex: String,
    },
    ArithmeticOverflow(&'static str),
    TagLimitExceeded {
        job_id: String,
        limit: usize,
    },
    InvalidManifestLine {
        line: usize,
        detail: String,
    },
    UnsupportedSchemaVersion(u32),
    UnsupportedAlgorithm(String),
    ManifestNotReady(String),
    OutputConflict(String),
}

impl fmt::Display for StemBounceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyField(field) => write!(f, "字段不能为空: {field}"),
            Self::InvalidIdentifier { field, value } => {
                write!(f, "字段 {field} 包含非法标识符: {value}")
            }
            Self::InvalidPath(path) => write!(f, "输出路径非法: {path}"),
            Self::InvalidTemplate(detail) => write!(f, "命名模板非法: {detail}"),
            Self::InvalidConcurrency(value) => {
                write!(
                    f,
                    "并发上限超出有效范围 (1..={MAX_DEFAULT_CONCURRENCY}): {value}"
                )
            }
            Self::InvalidQueueSize(value) => {
                write!(
                    f,
                    "队列容量超出有效范围 (1..={MAX_DEFAULT_QUEUE_SIZE}): {value}"
                )
            }
            Self::QueueFull { limit } => write!(f, "并轨队列已满，当前上限为 {limit}"),
            Self::DuplicateJobId(job_id) => write!(f, "任务标识符重复: {job_id}"),
            Self::JobNotFound(job_id) => write!(f, "未找到指定并轨任务: {job_id}"),
            Self::DuplicateOutputPath(path) => write!(f, "输出路径存在冲突: {path}"),
            Self::InvalidSampleRange { start, end } => {
                write!(f, "采样区间非法，结束帧 {end} 必须大于起始帧 {start}")
            }
            Self::InvalidSampleRate(rate) => {
                write!(
                    f,
                    "采样率超出支持范围 ({MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ}): {rate}"
                )
            }
            Self::InvalidTailMs(tail) => {
                write!(f, "尾音时长超出支持范围 (0..={MAX_TAIL_MS}): {tail}")
            }
            Self::InvalidNormalizeLevel(level) => {
                write!(f, "归一化目标电平超出合理范围: {level}")
            }
            Self::InvalidMaxAttempts(attempts) => {
                write!(f, "最大重试次数必须大于等于 1，当前为 {attempts}")
            }
            Self::RetryLimitReached(job_id) => {
                write!(f, "任务已达到最大重试次数: {job_id}")
            }
            Self::InvalidStateTransition { job_id, from, to } => {
                write!(
                    f,
                    "任务 {job_id} 不允许从状态 {} 转换到 {}",
                    from.label(),
                    to.label()
                )
            }
            Self::MissingDependency {
                job_id,
                dependency_id,
            } => {
                write!(f, "任务 {job_id} 依赖的前置任务不存在: {dependency_id}")
            }
            Self::DependencyCycle(cycle) => {
                write!(f, "任务依赖存在循环: {}", cycle.join(" -> "))
            }
            Self::InvalidChecksumFormat { algorithm, value } => {
                write!(f, "校验和格式非法 ({}): {value}", algorithm.name())
            }
            Self::ChecksumMismatch {
                job_id,
                expected_hex,
                actual_hex,
            } => {
                write!(
                    f,
                    "任务 {job_id} 校验和不匹配，预期 {expected_hex}，实际 {actual_hex}"
                )
            }
            Self::ArithmeticOverflow(label) => write!(f, "数值计算发生溢出: {label}"),
            Self::TagLimitExceeded { job_id, limit } => {
                write!(f, "任务 {job_id} 标签数量超过上限 {limit}")
            }
            Self::InvalidManifestLine { line, detail } => {
                write!(f, "清单第 {line} 行格式非法: {detail}")
            }
            Self::UnsupportedSchemaVersion(version) => {
                write!(f, "不支持的清单协议版本: {version}")
            }
            Self::UnsupportedAlgorithm(name) => write!(f, "不支持的校验和算法: {name}"),
            Self::ManifestNotReady(job_id) => {
                write!(f, "任务尚未成功完成，无法写入清单: {job_id}")
            }
            Self::OutputConflict(path) => {
                write!(f, "根据冲突策略拒绝写入已存在或重复输出: {path}")
            }
        }
    }
}

impl Error for StemBounceError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StemKind {
    Track,
    Bus,
    VcaGroup,
    SendReturn,
    Master,
    Submix,
}

impl StemKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Track => "track",
            Self::Bus => "bus",
            Self::VcaGroup => "vca_group",
            Self::SendReturn => "send_return",
            Self::Master => "master",
            Self::Submix => "submix",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "track" => Some(Self::Track),
            "bus" => Some(Self::Bus),
            "vca_group" => Some(Self::VcaGroup),
            "send_return" => Some(Self::SendReturn),
            "master" => Some(Self::Master),
            "submix" => Some(Self::Submix),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AudioContainer {
    Wav,
    Flac,
    Aiff,
    Caf,
    Bwf,
}

impl AudioContainer {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Wav | Self::Bwf => "wav",
            Self::Flac => "flac",
            Self::Aiff => "aiff",
            Self::Caf => "caf",
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Wav => "wav",
            Self::Flac => "flac",
            Self::Aiff => "aiff",
            Self::Caf => "caf",
            Self::Bwf => "bwf",
        }
    }

    pub fn is_compressed_estimate(self) -> bool {
        matches!(self, Self::Flac)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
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

    pub fn bytes_per_sample(self) -> u64 {
        match self {
            Self::Int16 => 2,
            Self::Int24 => 3,
            Self::Float32 => 4,
            Self::Float64 => 8,
        }
    }

    pub fn is_float(self) -> bool {
        matches!(self, Self::Float32 | Self::Float64)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DitherMode {
    None,
    Triangular,
    NoiseShaped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelLayout {
    Mono,
    Stereo,
    Lcr,
    Quad,
    Surround51,
    Surround71,
    Atmos714,
}

impl ChannelLayout {
    pub fn channel_count(self) -> u64 {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::Lcr => 3,
            Self::Quad => 4,
            Self::Surround51 => 6,
            Self::Surround71 => 8,
            Self::Atmos714 => 12,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NormalizeMode {
    Disabled,
    PeakCentidb(i32),
    TruePeakCentidb(i32),
    LoudnessCentilufs(i32),
}

impl NormalizeMode {
    pub fn validate(self) -> Result<(), StemBounceError> {
        match self {
            Self::Disabled => Ok(()),
            Self::PeakCentidb(v) | Self::TruePeakCentidb(v) => {
                if (-6000..=0).contains(&v) {
                    Ok(())
                } else {
                    Err(StemBounceError::InvalidNormalizeLevel(v))
                }
            }
            Self::LoudnessCentilufs(v) => {
                if (-7000..=-100).contains(&v) {
                    Ok(())
                } else {
                    Err(StemBounceError::InvalidNormalizeLevel(v))
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BounceJobStatus {
    Pending,
    Blocked,
    Ready,
    Running,
    Verifying,
    Succeeded,
    Failed,
    Cancelled,
    Skipped,
}

impl BounceJobStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Blocked => "blocked",
            Self::Ready => "ready",
            Self::Running => "running",
            Self::Verifying => "verifying",
            Self::Succeeded => "succeeded",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
            Self::Skipped => "skipped",
        }
    }

    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::Succeeded | Self::Failed | Self::Cancelled | Self::Skipped
        )
    }

    pub fn can_transition_to(self, next: Self) -> bool {
        if self == next {
            return true;
        }
        matches!(
            (self, next),
            (
                Self::Pending,
                Self::Blocked | Self::Ready | Self::Cancelled | Self::Skipped
            ) | (Self::Blocked, Self::Ready | Self::Cancelled | Self::Skipped)
                | (
                    Self::Ready,
                    Self::Running | Self::Blocked | Self::Cancelled | Self::Skipped
                )
                | (
                    Self::Running,
                    Self::Verifying | Self::Failed | Self::Cancelled
                )
                | (
                    Self::Verifying,
                    Self::Succeeded | Self::Failed | Self::Cancelled
                )
                | (Self::Failed, Self::Ready | Self::Pending | Self::Cancelled)
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChecksumAlgorithm {
    Fnv1a64,
    Crc32,
    Sha256,
}

impl ChecksumAlgorithm {
    pub fn name(self) -> &'static str {
        match self {
            Self::Fnv1a64 => "fnv1a64",
            Self::Crc32 => "crc32",
            Self::Sha256 => "sha256",
        }
    }

    pub fn parse(text: &str) -> Result<Self, StemBounceError> {
        match text {
            "fnv1a64" => Ok(Self::Fnv1a64),
            "crc32" => Ok(Self::Crc32),
            "sha256" => Ok(Self::Sha256),
            _ => Err(StemBounceError::UnsupportedAlgorithm(text.to_string())),
        }
    }

    pub fn hex_len(self) -> usize {
        match self {
            Self::Crc32 => 8,
            Self::Fnv1a64 => 16,
            Self::Sha256 => 64,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConflictPolicy {
    Fail,
    SkipExisting,
    Overwrite,
    AutoSuffix,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum QueueDispatchPolicy {
    Fifo,
    PriorityDesc,
    ShortestFirst,
    DependencyTopological,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ManifestVerificationStatus {
    Verified,
    MissingFile,
    UnexpectedFile,
    SizeMismatch,
    FrameCountMismatch,
    ChecksumMismatch,
    AlgorithmMismatch,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ChecksumDigest {
    pub algorithm: ChecksumAlgorithm,
    pub hex: String,
}

impl ChecksumDigest {
    pub fn compute(algorithm: ChecksumAlgorithm, data: &[u8]) -> Self {
        let hex = match algorithm {
            ChecksumAlgorithm::Fnv1a64 => format!("{:016x}", compute_fnv1a64(data)),
            ChecksumAlgorithm::Crc32 => format!("{:08x}", compute_crc32(data)),
            ChecksumAlgorithm::Sha256 => bytes_to_hex(&compute_sha256(data)),
        };
        Self { algorithm, hex }
    }

    pub fn parse(algorithm: ChecksumAlgorithm, raw_hex: &str) -> Result<Self, StemBounceError> {
        let trimmed = raw_hex.trim().to_ascii_lowercase();
        if trimmed.len() != algorithm.hex_len() || !trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(StemBounceError::InvalidChecksumFormat {
                algorithm,
                value: raw_hex.to_string(),
            });
        }
        Ok(Self {
            algorithm,
            hex: trimmed,
        })
    }

    pub fn matches_bytes(&self, data: &[u8]) -> bool {
        Self::compute(self.algorithm, data) == *self
    }
}

pub fn compute_fnv1a64(data: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in data {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

pub fn compute_crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xffff_ffff;
    for byte in data {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xedb8_8320 & mask);
        }
    }
    !crc
}

pub fn compute_sha256(data: &[u8]) -> [u8; 32] {
    let mut state = SHA256_INIT;
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(data.len() + 72);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in padded.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            let base = i * 4;
            w[i] = u32::from_be_bytes([
                chunk[base],
                chunk[base + 1],
                chunk[base + 2],
                chunk[base + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let mut a = state[0];
        let mut b = state[1];
        let mut c = state[2];
        let mut d = state[3];
        let mut e = state[4];
        let mut f = state[5];
        let mut g = state[6];
        let mut h = state[7];

        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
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

        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
        state[4] = state[4].wrapping_add(e);
        state[5] = state[5].wrapping_add(f);
        state[6] = state[6].wrapping_add(g);
        state[7] = state[7].wrapping_add(h);
    }

    let mut out = [0u8; 32];
    for (idx, word) in state.iter().enumerate() {
        let bytes = word.to_be_bytes();
        let base = idx * 4;
        out[base] = bytes[0];
        out[base + 1] = bytes[1];
        out[base + 2] = bytes[2];
        out[base + 3] = bytes[3];
    }
    out
}

fn bytes_to_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let high = (byte >> 4) & 0x0f;
        let low = byte & 0x0f;
        out.push(nibble_to_char(high));
        out.push(nibble_to_char(low));
    }
    out
}

fn nibble_to_char(nibble: u8) -> char {
    match nibble {
        0..=9 => (b'0' + nibble) as char,
        10..=15 => (b'a' + (nibble - 10)) as char,
        _ => '0',
    }
}

fn validate_identifier(field: &'static str, value: &str) -> Result<(), StemBounceError> {
    if value.trim().is_empty() {
        return Err(StemBounceError::EmptyField(field));
    }
    if value.len() > MAX_IDENTIFIER_LEN {
        return Err(StemBounceError::InvalidIdentifier {
            field,
            value: value.to_string(),
        });
    }
    let valid = value
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'));
    if !valid || value == "." || value == ".." {
        return Err(StemBounceError::InvalidIdentifier {
            field,
            value: value.to_string(),
        });
    }
    Ok(())
}

fn validate_relative_path(path: &str) -> Result<String, StemBounceError> {
    let normalized = path.trim().replace('\\', "/");
    if normalized.is_empty() || normalized.len() > MAX_PATH_LEN {
        return Err(StemBounceError::InvalidPath(path.to_string()));
    }
    if normalized.starts_with('/') || normalized.ends_with('/') {
        return Err(StemBounceError::InvalidPath(path.to_string()));
    }
    if normalized.bytes().any(|b| {
        b < 0x20
            || b == b':'
            || b == b'*'
            || b == b'?'
            || b == b'"'
            || b == b'<'
            || b == b'>'
            || b == b'|'
    }) {
        return Err(StemBounceError::InvalidPath(path.to_string()));
    }
    let mut parts = Vec::new();
    for segment in normalized.split('/') {
        if segment.is_empty() || segment == "." || segment == ".." {
            return Err(StemBounceError::InvalidPath(path.to_string()));
        }
        parts.push(segment);
    }
    Ok(parts.join("/"))
}

fn sanitize_filename_segment(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '.') {
            out.push(ch);
        } else if ch.is_whitespace()
            || matches!(ch, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
        {
            if !out.ends_with('_') {
                out.push('_');
            }
        } else {
            out.push(ch);
        }
    }
    let trimmed = out.trim_matches(|c| c == '_' || c == '.' || c == ' ');
    if trimmed.is_empty() {
        "stem".to_string()
    } else {
        trimmed.to_string()
    }
}

fn split_path_stem_ext(path: &str) -> (&str, &str) {
    let file_start = path.rfind('/').map_or(0, |idx| idx + 1);
    let file_name = &path[file_start..];
    if let Some(dot_rel) = file_name.rfind('.')
        && dot_rel > 0
    {
        let dot_abs = file_start + dot_rel;
        return (&path[..dot_abs], &path[dot_abs..]);
    }
    (path, "")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SampleRange {
    pub start_frame: u64,
    pub end_frame: u64,
}

impl SampleRange {
    pub fn new(start_frame: u64, end_frame: u64) -> Result<Self, StemBounceError> {
        if end_frame <= start_frame {
            return Err(StemBounceError::InvalidSampleRange {
                start: start_frame,
                end: end_frame,
            });
        }
        Ok(Self {
            start_frame,
            end_frame,
        })
    }

    pub fn frame_count(self) -> u64 {
        self.end_frame.saturating_sub(self.start_frame)
    }

    pub fn duration_ms(self, sample_rate_hz: u32) -> Result<u64, StemBounceError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
            return Err(StemBounceError::InvalidSampleRate(sample_rate_hz));
        }
        let numerator = u128::from(self.frame_count())
            .checked_mul(1_000)
            .ok_or(StemBounceError::ArithmeticOverflow("duration_ms"))?;
        Ok((numerator / u128::from(sample_rate_hz)) as u64)
    }

    pub fn overlaps(self, other: Self) -> bool {
        self.start_frame < other.end_frame && other.start_frame < self.end_frame
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StemRenderFormat {
    pub container: AudioContainer,
    pub sample_rate_hz: u32,
    pub bit_depth: BitDepth,
    pub channels: ChannelLayout,
    pub dither: DitherMode,
    pub normalize: NormalizeMode,
    pub tail_ms: u32,
    pub include_effects: bool,
    pub include_automation: bool,
    pub split_interleaved: bool,
}

impl StemRenderFormat {
    pub fn validate(&self) -> Result<(), StemBounceError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(StemBounceError::InvalidSampleRate(self.sample_rate_hz));
        }
        if self.tail_ms > MAX_TAIL_MS {
            return Err(StemBounceError::InvalidTailMs(self.tail_ms));
        }
        self.normalize.validate()?;
        Ok(())
    }

    pub fn tail_frames(&self) -> Result<u64, StemBounceError> {
        self.validate()?;
        let numerator = u128::from(self.sample_rate_hz)
            .checked_mul(u128::from(self.tail_ms))
            .ok_or(StemBounceError::ArithmeticOverflow("tail_frames"))?;
        Ok((numerator / 1_000) as u64)
    }

    pub fn total_frames(&self, range: SampleRange) -> Result<u64, StemBounceError> {
        let tail = self.tail_frames()?;
        range
            .frame_count()
            .checked_add(tail)
            .ok_or(StemBounceError::ArithmeticOverflow("total_frames"))
    }

    pub fn effective_dither(&self) -> DitherMode {
        if self.bit_depth.is_float() {
            DitherMode::None
        } else {
            self.dither
        }
    }

    pub fn estimated_bytes(&self, range: SampleRange) -> Result<u64, StemBounceError> {
        let frames = self.total_frames(range)?;
        let pcm_bytes = frames
            .checked_mul(self.channels.channel_count())
            .and_then(|v| v.checked_mul(self.bit_depth.bytes_per_sample()))
            .ok_or(StemBounceError::ArithmeticOverflow("estimated_bytes"))?;
        let header_bytes: u64 = if self.container == AudioContainer::Bwf {
            1024
        } else {
            128
        };
        let total =
            pcm_bytes
                .checked_add(header_bytes)
                .ok_or(StemBounceError::ArithmeticOverflow(
                    "estimated_bytes_header",
                ))?;
        Ok(total)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StemNamingTemplate {
    pattern: String,
}

impl StemNamingTemplate {
    pub fn new(pattern: &str) -> Result<Self, StemBounceError> {
        let trimmed = pattern.trim();
        if trimmed.is_empty() {
            return Err(StemBounceError::InvalidTemplate("模板为空".to_string()));
        }
        let mut chars = trimmed.chars();
        while let Some(ch) = chars.next() {
            if ch == '{' {
                let mut token = String::new();
                let mut closed = false;
                for inner in chars.by_ref() {
                    if inner == '}' {
                        closed = true;
                        break;
                    }
                    token.push(inner);
                }
                if !closed {
                    return Err(StemBounceError::InvalidTemplate(
                        "存在未闭合占位符".to_string(),
                    ));
                }
                let allowed = matches!(
                    token.as_str(),
                    "project" | "stem" | "index" | "kind" | "rate" | "depth" | "ext" | "take"
                );
                if !allowed {
                    return Err(StemBounceError::InvalidTemplate(format!(
                        "未知占位符: {token}"
                    )));
                }
            } else if ch == '}' {
                return Err(StemBounceError::InvalidTemplate(
                    "存在多余右花括号".to_string(),
                ));
            }
        }
        Ok(Self {
            pattern: trimmed.to_string(),
        })
    }

    pub fn render(
        &self,
        project_name: &str,
        stem_name: &str,
        index: usize,
        kind: StemKind,
        format: &StemRenderFormat,
        take: u32,
    ) -> Result<String, StemBounceError> {
        let safe_project = sanitize_filename_segment(project_name);
        let safe_stem = sanitize_filename_segment(stem_name);
        let rendered = self
            .pattern
            .replace("{project}", &safe_project)
            .replace("{stem}", &safe_stem)
            .replace("{index}", &format!("{index:03}"))
            .replace("{kind}", kind.as_str())
            .replace("{rate}", &format.sample_rate_hz.to_string())
            .replace("{depth}", &format!("{}b", format.bit_depth.bits()))
            .replace("{ext}", format.container.extension())
            .replace("{take}", &format!("t{take:02}"));
        validate_relative_path(&rendered)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StemBounceJob {
    pub job_id: String,
    pub stem_id: String,
    pub stem_name: String,
    pub stem_kind: StemKind,
    pub priority: u16,
    pub enqueue_order: u64,
    pub range: SampleRange,
    pub format: StemRenderFormat,
    pub relative_output_path: String,
    pub depends_on: BTreeSet<String>,
    pub status: BounceJobStatus,
    pub attempt: u32,
    pub max_attempts: u32,
    pub checksum_algorithm: ChecksumAlgorithm,
    pub expected_checksum: Option<ChecksumDigest>,
    pub actual_checksum: Option<ChecksumDigest>,
    pub actual_bytes: Option<u64>,
    pub actual_frames: Option<u64>,
    pub last_error: Option<String>,
    pub tags: BTreeSet<String>,
}

impl StemBounceJob {
    pub fn validate(&self) -> Result<(), StemBounceError> {
        validate_identifier("job_id", &self.job_id)?;
        validate_identifier("stem_id", &self.stem_id)?;
        if self.stem_name.trim().is_empty() {
            return Err(StemBounceError::EmptyField("stem_name"));
        }
        if self.max_attempts == 0 {
            return Err(StemBounceError::InvalidMaxAttempts(self.max_attempts));
        }
        if self.tags.len() > MAX_TAGS_PER_JOB {
            return Err(StemBounceError::TagLimitExceeded {
                job_id: self.job_id.clone(),
                limit: MAX_TAGS_PER_JOB,
            });
        }
        let _ = SampleRange::new(self.range.start_frame, self.range.end_frame)?;
        self.format.validate()?;
        let _ = validate_relative_path(&self.relative_output_path)?;
        if let Some(expected) = &self.expected_checksum {
            let _ = ChecksumDigest::parse(expected.algorithm, &expected.hex)?;
        }
        if self.depends_on.contains(&self.job_id) {
            return Err(StemBounceError::DependencyCycle(vec![
                self.job_id.clone(),
                self.job_id.clone(),
            ]));
        }
        Ok(())
    }

    pub fn transition_to(&mut self, next: BounceJobStatus) -> Result<(), StemBounceError> {
        if !self.status.can_transition_to(next) {
            return Err(StemBounceError::InvalidStateTransition {
                job_id: self.job_id.clone(),
                from: self.status,
                to: next,
            });
        }
        self.status = next;
        Ok(())
    }

    pub fn can_retry(&self) -> bool {
        self.status == BounceJobStatus::Failed && self.attempt < self.max_attempts
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueueSummary {
    pub total: usize,
    pub pending: usize,
    pub blocked: usize,
    pub ready: usize,
    pub running: usize,
    pub verifying: usize,
    pub succeeded: usize,
    pub failed: usize,
    pub cancelled: usize,
    pub skipped: usize,
    pub verified_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StemBounceQueueSpec {
    pub queue_id: String,
    pub project_name: String,
    pub output_root: String,
    pub max_concurrency: usize,
    pub max_queue_size: usize,
    pub conflict_policy: ConflictPolicy,
    pub dispatch_policy: QueueDispatchPolicy,
    pub default_algorithm: ChecksumAlgorithm,
    pub jobs: BTreeMap<String, StemBounceJob>,
    next_order: u64,
}

impl StemBounceQueueSpec {
    pub fn new(
        queue_id: &str,
        project_name: &str,
        output_root: &str,
        max_concurrency: usize,
        max_queue_size: usize,
        conflict_policy: ConflictPolicy,
        dispatch_policy: QueueDispatchPolicy,
        default_algorithm: ChecksumAlgorithm,
    ) -> Result<Self, StemBounceError> {
        validate_identifier("queue_id", queue_id)?;
        if project_name.trim().is_empty() {
            return Err(StemBounceError::EmptyField("project_name"));
        }
        if output_root.trim().is_empty() {
            return Err(StemBounceError::EmptyField("output_root"));
        }
        if max_concurrency == 0 || max_concurrency > MAX_DEFAULT_CONCURRENCY {
            return Err(StemBounceError::InvalidConcurrency(max_concurrency));
        }
        if max_queue_size == 0 || max_queue_size > MAX_DEFAULT_QUEUE_SIZE {
            return Err(StemBounceError::InvalidQueueSize(max_queue_size));
        }
        Ok(Self {
            queue_id: queue_id.to_string(),
            project_name: project_name.trim().to_string(),
            output_root: output_root.trim().to_string(),
            max_concurrency,
            max_queue_size,
            conflict_policy,
            dispatch_policy,
            default_algorithm,
            jobs: BTreeMap::new(),
            next_order: 0,
        })
    }

    pub fn enqueue(&mut self, mut job: StemBounceJob) -> Result<String, StemBounceError> {
        if self.jobs.len() >= self.max_queue_size {
            return Err(StemBounceError::QueueFull {
                limit: self.max_queue_size,
            });
        }
        job.relative_output_path = validate_relative_path(&job.relative_output_path)?;
        job.validate()?;
        if self.jobs.contains_key(&job.job_id) {
            return Err(StemBounceError::DuplicateJobId(job.job_id));
        }

        let existing_paths: BTreeSet<String> = self
            .jobs
            .values()
            .map(|item| item.relative_output_path.clone())
            .collect();

        if existing_paths.contains(&job.relative_output_path) {
            match self.conflict_policy {
                ConflictPolicy::Fail => {
                    return Err(StemBounceError::DuplicateOutputPath(
                        job.relative_output_path,
                    ));
                }
                ConflictPolicy::SkipExisting => {
                    job.status = BounceJobStatus::Skipped;
                }
                ConflictPolicy::Overwrite => {}
                ConflictPolicy::AutoSuffix => {
                    job.relative_output_path =
                        resolve_suffixed_path(&job.relative_output_path, &existing_paths)?;
                }
            }
        }

        job.enqueue_order = self.next_order;
        self.next_order = self.next_order.saturating_add(1);
        let assigned_id = job.job_id.clone();
        self.jobs.insert(assigned_id.clone(), job);
        Ok(assigned_id)
    }

    pub fn validate_graph(&self) -> Result<Vec<String>, StemBounceError> {
        let mut indegree: BTreeMap<String, usize> = BTreeMap::new();
        let mut dependents: BTreeMap<String, Vec<String>> = BTreeMap::new();

        for job_id in self.jobs.keys() {
            indegree.insert(job_id.clone(), 0);
            dependents.entry(job_id.clone()).or_default();
        }

        for (job_id, job) in &self.jobs {
            for dep in &job.depends_on {
                if !self.jobs.contains_key(dep) {
                    return Err(StemBounceError::MissingDependency {
                        job_id: job_id.clone(),
                        dependency_id: dep.clone(),
                    });
                }
                if let Some(count) = indegree.get_mut(job_id) {
                    *count += 1;
                }
                dependents
                    .entry(dep.clone())
                    .or_default()
                    .push(job_id.clone());
            }
        }

        let mut ready: BTreeSet<String> = indegree
            .iter()
            .filter_map(|(id, deg)| if *deg == 0 { Some(id.clone()) } else { None })
            .collect();
        let mut order = Vec::with_capacity(self.jobs.len());

        while let Some(current) = ready.pop_first() {
            order.push(current.clone());
            if let Some(children) = dependents.get(&current) {
                for child in children {
                    if let Some(deg) = indegree.get_mut(child) {
                        *deg -= 1;
                        if *deg == 0 {
                            ready.insert(child.clone());
                        }
                    }
                }
            }
        }

        if order.len() != self.jobs.len() {
            let remaining: Vec<String> = indegree
                .into_iter()
                .filter_map(|(id, deg)| if deg > 0 { Some(id) } else { None })
                .collect();
            return Err(StemBounceError::DependencyCycle(remaining));
        }

        Ok(order)
    }

    pub fn refresh_readiness(&mut self) -> Result<(), StemBounceError> {
        let _ = self.validate_graph()?;
        let succeeded: BTreeSet<String> = self
            .jobs
            .iter()
            .filter_map(|(id, job)| {
                if job.status == BounceJobStatus::Succeeded {
                    Some(id.clone())
                } else {
                    None
                }
            })
            .collect();

        for job in self.jobs.values_mut() {
            if matches!(
                job.status,
                BounceJobStatus::Pending | BounceJobStatus::Blocked | BounceJobStatus::Ready
            ) {
                let deps_met = job.depends_on.iter().all(|dep| succeeded.contains(dep));
                job.status = if deps_met {
                    BounceJobStatus::Ready
                } else {
                    BounceJobStatus::Blocked
                };
            }
        }
        Ok(())
    }

    pub fn next_dispatchable(&self, limit: usize) -> Result<Vec<String>, StemBounceError> {
        let effective_limit = limit.min(self.max_concurrency);
        if effective_limit == 0 {
            return Ok(Vec::new());
        }
        let topo = self.validate_graph()?;
        let mut topo_pos: BTreeMap<String, usize> = BTreeMap::new();
        for (idx, id) in topo.iter().enumerate() {
            topo_pos.insert(id.clone(), idx);
        }

        let mut candidates: Vec<&StemBounceJob> = self
            .jobs
            .values()
            .filter(|job| job.status == BounceJobStatus::Ready)
            .collect();

        match self.dispatch_policy {
            QueueDispatchPolicy::Fifo => {
                candidates.sort_by_key(|job| (job.enqueue_order, job.job_id.as_str()));
            }
            QueueDispatchPolicy::PriorityDesc => {
                candidates.sort_by(|a, b| {
                    b.priority
                        .cmp(&a.priority)
                        .then_with(|| a.enqueue_order.cmp(&b.enqueue_order))
                        .then_with(|| a.job_id.cmp(&b.job_id))
                });
            }
            QueueDispatchPolicy::ShortestFirst => {
                candidates.sort_by_key(|job| {
                    (
                        job.range.frame_count(),
                        job.enqueue_order,
                        job.job_id.as_str(),
                    )
                });
            }
            QueueDispatchPolicy::DependencyTopological => {
                candidates.sort_by_key(|job| {
                    (
                        match topo_pos.get(&job.job_id) {
                            Some(pos) => *pos,
                            None => usize::MAX,
                        },
                        job.enqueue_order,
                        job.job_id.as_str(),
                    )
                });
            }
        }

        Ok(candidates
            .into_iter()
            .take(effective_limit)
            .map(|job| job.job_id.clone())
            .collect())
    }

    pub fn transition_job(
        &mut self,
        job_id: &str,
        next: BounceJobStatus,
    ) -> Result<(), StemBounceError> {
        let job = self
            .jobs
            .get_mut(job_id)
            .ok_or_else(|| StemBounceError::JobNotFound(job_id.to_string()))?;
        if next == BounceJobStatus::Running && job.status == BounceJobStatus::Ready {
            job.attempt = job.attempt.saturating_add(1);
        }
        job.transition_to(next)
    }

    pub fn complete_job(
        &mut self,
        job_id: &str,
        payload: &[u8],
        actual_frames: u64,
    ) -> Result<ChecksumDigest, StemBounceError> {
        let job = self
            .jobs
            .get_mut(job_id)
            .ok_or_else(|| StemBounceError::JobNotFound(job_id.to_string()))?;

        if job.status == BounceJobStatus::Running {
            job.transition_to(BounceJobStatus::Verifying)?;
        } else if job.status != BounceJobStatus::Verifying {
            return Err(StemBounceError::InvalidStateTransition {
                job_id: job.job_id.clone(),
                from: job.status,
                to: BounceJobStatus::Verifying,
            });
        }

        let digest = ChecksumDigest::compute(job.checksum_algorithm, payload);
        if let Some(expected) = &job.expected_checksum
            && expected != &digest
        {
            let err = StemBounceError::ChecksumMismatch {
                job_id: job.job_id.clone(),
                expected_hex: expected.hex.clone(),
                actual_hex: digest.hex.clone(),
            };
            job.last_error = Some(err.to_string());
            job.actual_checksum = Some(digest);
            job.actual_bytes = Some(payload.len() as u64);
            job.actual_frames = Some(actual_frames);
            job.status = BounceJobStatus::Failed;
            return Err(err);
        }

        job.actual_checksum = Some(digest.clone());
        job.actual_bytes = Some(payload.len() as u64);
        job.actual_frames = Some(actual_frames);
        job.last_error = None;
        job.transition_to(BounceJobStatus::Succeeded)?;
        Ok(digest)
    }

    pub fn fail_job(
        &mut self,
        job_id: &str,
        reason: &str,
    ) -> Result<BounceJobStatus, StemBounceError> {
        let job = self
            .jobs
            .get_mut(job_id)
            .ok_or_else(|| StemBounceError::JobNotFound(job_id.to_string()))?;
        job.transition_to(BounceJobStatus::Failed)?;
        job.last_error = Some(reason.to_string());
        Ok(job.status)
    }

    pub fn retry_failed(&mut self) -> Result<Vec<String>, StemBounceError> {
        let mut retried = Vec::new();
        for job in self.jobs.values_mut() {
            if job.can_retry() {
                job.status = BounceJobStatus::Pending;
                job.last_error = None;
                retried.push(job.job_id.clone());
            }
        }
        if !retried.is_empty() {
            self.refresh_readiness()?;
        }
        Ok(retried)
    }

    pub fn cancel_pending(&mut self) -> usize {
        let mut count = 0usize;
        for job in self.jobs.values_mut() {
            if matches!(
                job.status,
                BounceJobStatus::Pending | BounceJobStatus::Blocked | BounceJobStatus::Ready
            ) {
                job.status = BounceJobStatus::Cancelled;
                count += 1;
            }
        }
        count
    }

    pub fn estimated_total_bytes(&self) -> Result<u64, StemBounceError> {
        let mut total = 0u64;
        for job in self.jobs.values() {
            if job.status != BounceJobStatus::Cancelled && job.status != BounceJobStatus::Skipped {
                let bytes = job.format.estimated_bytes(job.range)?;
                total = total
                    .checked_add(bytes)
                    .ok_or(StemBounceError::ArithmeticOverflow("estimated_total_bytes"))?;
            }
        }
        Ok(total)
    }

    pub fn summary(&self) -> QueueSummary {
        let mut summary = QueueSummary {
            total: self.jobs.len(),
            pending: 0,
            blocked: 0,
            ready: 0,
            running: 0,
            verifying: 0,
            succeeded: 0,
            failed: 0,
            cancelled: 0,
            skipped: 0,
            verified_bytes: 0,
        };
        for job in self.jobs.values() {
            match job.status {
                BounceJobStatus::Pending => summary.pending += 1,
                BounceJobStatus::Blocked => summary.blocked += 1,
                BounceJobStatus::Ready => summary.ready += 1,
                BounceJobStatus::Running => summary.running += 1,
                BounceJobStatus::Verifying => summary.verifying += 1,
                BounceJobStatus::Succeeded => {
                    summary.succeeded += 1;
                    summary.verified_bytes =
                        summary
                            .verified_bytes
                            .saturating_add(match job.actual_bytes {
                                Some(v) => v,
                                None => 0,
                            });
                }
                BounceJobStatus::Failed => summary.failed += 1,
                BounceJobStatus::Cancelled => summary.cancelled += 1,
                BounceJobStatus::Skipped => summary.skipped += 1,
            }
        }
        summary
    }

    pub fn build_manifest(
        &self,
        created_at_epoch_ms: u64,
    ) -> Result<BounceManifest, StemBounceError> {
        let mut entries = BTreeMap::new();
        for job in self.jobs.values() {
            if job.status == BounceJobStatus::Skipped || job.status == BounceJobStatus::Cancelled {
                continue;
            }
            if job.status != BounceJobStatus::Succeeded {
                return Err(StemBounceError::ManifestNotReady(job.job_id.clone()));
            }
            let digest = job
                .actual_checksum
                .clone()
                .ok_or_else(|| StemBounceError::ManifestNotReady(job.job_id.clone()))?;
            let bytes = job
                .actual_bytes
                .ok_or_else(|| StemBounceError::ManifestNotReady(job.job_id.clone()))?;
            let frames = job
                .actual_frames
                .ok_or_else(|| StemBounceError::ManifestNotReady(job.job_id.clone()))?;
            entries.insert(
                job.relative_output_path.clone(),
                BounceManifestEntry {
                    job_id: job.job_id.clone(),
                    stem_id: job.stem_id.clone(),
                    stem_kind: job.stem_kind,
                    relative_output_path: job.relative_output_path.clone(),
                    byte_len: bytes,
                    frame_count: frames,
                    checksum: digest,
                },
            );
        }

        Ok(BounceManifest {
            schema_version: MANIFEST_SCHEMA_VERSION,
            queue_id: self.queue_id.clone(),
            project_name: self.project_name.clone(),
            created_at_epoch_ms,
            algorithm: self.default_algorithm,
            entries,
        })
    }
}

fn resolve_suffixed_path(
    base_path: &str,
    existing: &BTreeSet<String>,
) -> Result<String, StemBounceError> {
    let (stem, ext) = split_path_stem_ext(base_path);
    for idx in 1..=9999u32 {
        let candidate = format!("{stem}_{idx:02}{ext}");
        if !existing.contains(&candidate) {
            return validate_relative_path(&candidate);
        }
    }
    Err(StemBounceError::OutputConflict(base_path.to_string()))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BounceManifestEntry {
    pub job_id: String,
    pub stem_id: String,
    pub stem_kind: StemKind,
    pub relative_output_path: String,
    pub byte_len: u64,
    pub frame_count: u64,
    pub checksum: ChecksumDigest,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObservedBounceArtifact {
    pub relative_output_path: String,
    pub byte_len: u64,
    pub frame_count: u64,
    pub checksum: ChecksumDigest,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestVerificationItem {
    pub relative_output_path: String,
    pub status: ManifestVerificationStatus,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestVerificationReport {
    pub all_verified: bool,
    pub verified_count: usize,
    pub issue_count: usize,
    pub items: Vec<ManifestVerificationItem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BounceManifest {
    pub schema_version: u32,
    pub queue_id: String,
    pub project_name: String,
    pub created_at_epoch_ms: u64,
    pub algorithm: ChecksumAlgorithm,
    pub entries: BTreeMap<String, BounceManifestEntry>,
}

impl BounceManifest {
    pub fn verify_against(
        &self,
        observed: &BTreeMap<String, ObservedBounceArtifact>,
    ) -> ManifestVerificationReport {
        let mut items = Vec::new();
        let mut verified_count = 0usize;
        let mut issue_count = 0usize;

        for (path, expected) in &self.entries {
            match observed.get(path) {
                None => {
                    issue_count += 1;
                    items.push(ManifestVerificationItem {
                        relative_output_path: path.clone(),
                        status: ManifestVerificationStatus::MissingFile,
                        detail: "输出文件缺失".to_string(),
                    });
                }
                Some(actual) => {
                    if actual.checksum.algorithm != expected.checksum.algorithm {
                        issue_count += 1;
                        items.push(ManifestVerificationItem {
                            relative_output_path: path.clone(),
                            status: ManifestVerificationStatus::AlgorithmMismatch,
                            detail: format!(
                                "校验和算法不一致: 预期 {}, 实际 {}",
                                expected.checksum.algorithm.name(),
                                actual.checksum.algorithm.name()
                            ),
                        });
                    } else if actual.byte_len != expected.byte_len {
                        issue_count += 1;
                        items.push(ManifestVerificationItem {
                            relative_output_path: path.clone(),
                            status: ManifestVerificationStatus::SizeMismatch,
                            detail: format!(
                                "字节数不一致: 预期 {}, 实际 {}",
                                expected.byte_len, actual.byte_len
                            ),
                        });
                    } else if actual.frame_count != expected.frame_count {
                        issue_count += 1;
                        items.push(ManifestVerificationItem {
                            relative_output_path: path.clone(),
                            status: ManifestVerificationStatus::FrameCountMismatch,
                            detail: format!(
                                "帧数不一致: 预期 {}, 实际 {}",
                                expected.frame_count, actual.frame_count
                            ),
                        });
                    } else if actual.checksum.hex != expected.checksum.hex {
                        issue_count += 1;
                        items.push(ManifestVerificationItem {
                            relative_output_path: path.clone(),
                            status: ManifestVerificationStatus::ChecksumMismatch,
                            detail: format!(
                                "校验和不一致: 预期 {}, 实际 {}",
                                expected.checksum.hex, actual.checksum.hex
                            ),
                        });
                    } else {
                        verified_count += 1;
                        items.push(ManifestVerificationItem {
                            relative_output_path: path.clone(),
                            status: ManifestVerificationStatus::Verified,
                            detail: "校验通过".to_string(),
                        });
                    }
                }
            }
        }

        for path in observed.keys() {
            if !self.entries.contains_key(path) {
                issue_count += 1;
                items.push(ManifestVerificationItem {
                    relative_output_path: path.clone(),
                    status: ManifestVerificationStatus::UnexpectedFile,
                    detail: "发现未登记的多余输出文件".to_string(),
                });
            }
        }

        ManifestVerificationReport {
            all_verified: issue_count == 0,
            verified_count,
            issue_count,
            items,
        }
    }

    pub fn to_canonical_tsv(&self) -> String {
        let mut lines = Vec::with_capacity(self.entries.len() + 1);
        lines.push(format!(
            "HEADER\t{}\t{}\t{}\t{}\t{}",
            self.schema_version,
            self.queue_id,
            self.project_name.replace('\t', " "),
            self.created_at_epoch_ms,
            self.algorithm.name()
        ));
        for entry in self.entries.values() {
            lines.push(format!(
                "ENTRY\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                entry.job_id,
                entry.stem_id,
                entry.stem_kind.as_str(),
                entry.relative_output_path,
                entry.byte_len,
                entry.frame_count,
                entry.checksum.algorithm.name(),
                entry.checksum.hex
            ));
        }
        lines.join("\n")
    }

    pub fn parse_canonical_tsv(text: &str) -> Result<Self, StemBounceError> {
        let mut lines = text.lines();
        let header_line = lines
            .next()
            .ok_or_else(|| StemBounceError::InvalidManifestLine {
                line: 1,
                detail: "缺少表头".to_string(),
            })?;
        let header_parts: Vec<&str> = header_line.split('\t').collect();
        if header_parts.len() != 6 || header_parts[0] != "HEADER" {
            return Err(StemBounceError::InvalidManifestLine {
                line: 1,
                detail: "表头列数或标签非法".to_string(),
            });
        }
        let schema_version: u32 =
            header_parts[1]
                .parse()
                .map_err(|_| StemBounceError::InvalidManifestLine {
                    line: 1,
                    detail: "版本号非整数".to_string(),
                })?;
        if schema_version != MANIFEST_SCHEMA_VERSION {
            return Err(StemBounceError::UnsupportedSchemaVersion(schema_version));
        }
        validate_identifier("queue_id", header_parts[2])?;
        if header_parts[3].trim().is_empty() {
            return Err(StemBounceError::EmptyField("project_name"));
        }
        let created_at_epoch_ms: u64 =
            header_parts[4]
                .parse()
                .map_err(|_| StemBounceError::InvalidManifestLine {
                    line: 1,
                    detail: "时间戳非整数".to_string(),
                })?;
        let algorithm = ChecksumAlgorithm::parse(header_parts[5])?;

        let mut entries = BTreeMap::new();
        for (offset, line) in lines.enumerate() {
            let line_no = offset + 2;
            if line.is_empty() {
                continue;
            }
            let parts: Vec<&str> = line.split('\t').collect();
            if parts.len() != 9 || parts[0] != "ENTRY" {
                return Err(StemBounceError::InvalidManifestLine {
                    line: line_no,
                    detail: "条目列数或标签非法".to_string(),
                });
            }
            validate_identifier("job_id", parts[1])?;
            validate_identifier("stem_id", parts[2])?;
            let stem_kind =
                StemKind::parse(parts[3]).ok_or_else(|| StemBounceError::InvalidManifestLine {
                    line: line_no,
                    detail: format!("未知分轨类型: {}", parts[3]),
                })?;
            let relative_output_path = validate_relative_path(parts[4])?;
            if entries.contains_key(&relative_output_path) {
                return Err(StemBounceError::DuplicateOutputPath(relative_output_path));
            }
            let byte_len: u64 =
                parts[5]
                    .parse()
                    .map_err(|_| StemBounceError::InvalidManifestLine {
                        line: line_no,
                        detail: "字节数非整数".to_string(),
                    })?;
            let frame_count: u64 =
                parts[6]
                    .parse()
                    .map_err(|_| StemBounceError::InvalidManifestLine {
                        line: line_no,
                        detail: "帧数非整数".to_string(),
                    })?;
            let entry_algo = ChecksumAlgorithm::parse(parts[7])?;
            let checksum = ChecksumDigest::parse(entry_algo, parts[8])?;
            entries.insert(
                relative_output_path.clone(),
                BounceManifestEntry {
                    job_id: parts[1].to_string(),
                    stem_id: parts[2].to_string(),
                    stem_kind,
                    relative_output_path,
                    byte_len,
                    frame_count,
                    checksum,
                },
            );
        }

        Ok(Self {
            schema_version,
            queue_id: header_parts[2].to_string(),
            project_name: header_parts[3].to_string(),
            created_at_epoch_ms,
            algorithm,
            entries,
        })
    }

    pub fn compute_manifest_digest(&self) -> ChecksumDigest {
        ChecksumDigest::compute(self.algorithm, self.to_canonical_tsv().as_bytes())
    }
}

#[cfg(test)]
mod tests;
