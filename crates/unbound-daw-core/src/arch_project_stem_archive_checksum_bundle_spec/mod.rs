use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct Sha256Digest([u8; 32]);

impl Sha256Digest {
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }

    pub fn to_hex(&self) -> String {
        let alphabet = b"0123456789abcdef";
        let mut out = String::with_capacity(64);
        for byte in self.0 {
            out.push(alphabet[(byte >> 4) as usize] as char);
            out.push(alphabet[(byte & 0x0f) as usize] as char);
        }
        out
    }

    pub fn from_hex(input: &str) -> Result<Self, StemArchiveError> {
        let trimmed = input.trim();
        if trimmed.len() != 64 {
            return Err(StemArchiveError::InvalidChecksumFormat {
                detail: format!("摘要长度必须为 64 个十六进制字符，实际为 {}", trimmed.len()),
            });
        }
        let raw = trimmed.as_bytes();
        let mut bytes = [0u8; 32];
        for i in 0..32 {
            let hi = decode_hex_nibble(raw[i * 2])?;
            let lo = decode_hex_nibble(raw[i * 2 + 1])?;
            bytes[i] = (hi << 4) | lo;
        }
        Ok(Self(bytes))
    }
}

impl fmt::Display for Sha256Digest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

fn decode_hex_nibble(byte: u8) -> Result<u8, StemArchiveError> {
    match byte {
        b'0'..=b'9' => Ok(byte - b'0'),
        b'a'..=b'f' => Ok(byte - b'a' + 10),
        b'A'..=b'F' => Ok(byte - b'A' + 10),
        _ => Err(StemArchiveError::InvalidChecksumFormat {
            detail: format!("摘要包含非法十六进制字符：0x{byte:02x}"),
        }),
    }
}

fn sha256_round_constants() -> [u32; 64] {
    [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ]
}

fn sha256_compress(state: &mut [u32; 8], block: &[u8]) {
    let k = sha256_round_constants();
    let mut w = [0u32; 64];
    for i in 0..16 {
        let base = i * 4;
        w[i] = u32::from_be_bytes([
            block[base],
            block[base + 1],
            block[base + 2],
            block[base + 3],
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
            .wrapping_add(k[i])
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

pub fn sha256_bytes(data: &[u8]) -> Sha256Digest {
    let mut state: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut offset = 0usize;
    while offset + 64 <= data.len() {
        sha256_compress(&mut state, &data[offset..offset + 64]);
        offset += 64;
    }

    let rem = &data[offset..];
    let mut tail = Vec::with_capacity(128);
    tail.extend_from_slice(rem);
    tail.push(0x80);
    while (tail.len() + 8) % 64 != 0 {
        tail.push(0x00);
    }
    let bit_len = (data.len() as u64).wrapping_mul(8);
    tail.extend_from_slice(&bit_len.to_be_bytes());

    let mut t_offset = 0usize;
    while t_offset < tail.len() {
        sha256_compress(&mut state, &tail[t_offset..t_offset + 64]);
        t_offset += 64;
    }

    let mut out = [0u8; 32];
    for i in 0..8 {
        let bytes = state[i].to_be_bytes();
        out[i * 4] = bytes[0];
        out[i * 4 + 1] = bytes[1];
        out[i * 4 + 2] = bytes[2];
        out[i * 4 + 3] = bytes[3];
    }
    Sha256Digest(out)
}

pub fn sha256_hex(data: &[u8]) -> String {
    sha256_bytes(data).to_hex()
}

fn fnv1a_64_update(hash: &mut u64, bytes: &[u8]) {
    let prime: u64 = 0x100000001b3;
    for byte in bytes {
        *hash ^= *byte as u64;
        *hash = hash.wrapping_mul(prime);
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum ArchiveFormat {
    TarUncompressed,
    ZipStore,
    UnboundStemPack,
}

impl ArchiveFormat {
    pub fn as_code(&self) -> &'static str {
        match self {
            Self::TarUncompressed => "tar_uncompressed",
            Self::ZipStore => "zip_store",
            Self::UnboundStemPack => "unbound_stem_pack",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum StemCategory {
    Master,
    Drums,
    Bass,
    Vocals,
    Guitars,
    Keys,
    Fx,
    AuxBus,
    Other,
}

impl StemCategory {
    pub fn as_code(&self) -> &'static str {
        match self {
            Self::Master => "master",
            Self::Drums => "drums",
            Self::Bass => "bass",
            Self::Vocals => "vocals",
            Self::Guitars => "guitars",
            Self::Keys => "keys",
            Self::Fx => "fx",
            Self::AuxBus => "aux_bus",
            Self::Other => "other",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum AudioEncoding {
    Pcm16,
    Pcm24,
    Float32,
    Float64,
    FlacLossless,
}

impl AudioEncoding {
    pub fn as_code(&self) -> &'static str {
        match self {
            Self::Pcm16 => "pcm16",
            Self::Pcm24 => "pcm24",
            Self::Float32 => "float32",
            Self::Float64 => "float64",
            Self::FlacLossless => "flac_lossless",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum ConflictPolicy {
    FailOnConflict,
    SkipExisting,
    OverwriteVerified,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum EntryVerificationStatus {
    Verified,
    SkippedExisting,
    Overwritten,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StemArchiveError {
    InvalidSchemaVersion {
        version: u32,
    },
    EmptyProjectId,
    EmptyProjectName,
    EmptyManifestEntries,
    InvalidStemId {
        stem_id: String,
    },
    DuplicateStemId {
        stem_id: String,
    },
    InvalidRelativePath {
        path: String,
        reason: String,
    },
    DuplicateArchivePath {
        path: String,
    },
    ExtensionNotAllowed {
        path: String,
        ext: String,
    },
    InvalidAudioSpec {
        stem_id: String,
        reason: String,
    },
    SampleRateMismatch {
        stem_id: String,
        required_hz: u32,
        actual_hz: u32,
    },
    ManifestTotalSizeMismatch {
        declared: u64,
        computed: u64,
    },
    ManifestChecksumMissing,
    ManifestChecksumMismatch {
        declared: String,
        actual: String,
    },
    InvalidChecksumFormat {
        detail: String,
    },
    EntryCountExceeded {
        max_allowed: usize,
        actual: usize,
    },
    SingleFileSizeExceeded {
        path: String,
        max_allowed: u64,
        actual: u64,
    },
    TotalSizeExceeded {
        max_allowed: u64,
        actual: u64,
    },
    MissingPayloadFile {
        path: String,
    },
    ExtraPayloadFile {
        path: String,
    },
    PayloadSizeMismatch {
        path: String,
        declared: u64,
        actual: u64,
    },
    PayloadChecksumMismatch {
        path: String,
        declared: String,
        actual: String,
    },
    DestinationConflict {
        path: String,
    },
    SizeOverflow,
}

impl fmt::Display for StemArchiveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSchemaVersion { version } => {
                write!(f, "不支持的归档清单协议版本：{version}")
            }
            Self::EmptyProjectId => write!(f, "工程标识不能为空"),
            Self::EmptyProjectName => write!(f, "工程名称不能为空"),
            Self::EmptyManifestEntries => write!(f, "分轨归档清单至少需要包含一条分轨记录"),
            Self::InvalidStemId { stem_id } => write!(f, "非法分轨标识：{stem_id}"),
            Self::DuplicateStemId { stem_id } => write!(f, "分轨标识重复：{stem_id}"),
            Self::InvalidRelativePath { path, reason } => {
                write!(f, "归档相对路径不安全（{path}）：{reason}")
            }
            Self::DuplicateArchivePath { path } => write!(f, "归档路径存在冲突或重复：{path}"),
            Self::ExtensionNotAllowed { path, ext } => {
                write!(f, "文件扩展名不受允许（{path}）：{ext}")
            }
            Self::InvalidAudioSpec { stem_id, reason } => {
                write!(f, "分轨音频参数非法（{stem_id}）：{reason}")
            }
            Self::SampleRateMismatch {
                stem_id,
                required_hz,
                actual_hz,
            } => write!(
                f,
                "分轨采样率与策略不一致（{stem_id}）：期望 {required_hz} Hz，实际 {actual_hz} Hz"
            ),
            Self::ManifestTotalSizeMismatch { declared, computed } => write!(
                f,
                "清单声明总字节数与分轨累计不一致：声明 {declared}，累计 {computed}"
            ),
            Self::ManifestChecksumMissing => write!(f, "策略要求清单必须携带 SHA-256 整体摘要"),
            Self::ManifestChecksumMismatch { declared, actual } => {
                write!(
                    f,
                    "清单 SHA-256 摘要校验失败：期望 {declared}，实际 {actual}"
                )
            }
            Self::InvalidChecksumFormat { detail } => write!(f, "SHA-256 摘要格式无效：{detail}"),
            Self::EntryCountExceeded {
                max_allowed,
                actual,
            } => write!(
                f,
                "归档条目数量超出上限：允许最多 {max_allowed} 项，实际 {actual} 项"
            ),
            Self::SingleFileSizeExceeded {
                path,
                max_allowed,
                actual,
            } => write!(
                f,
                "单个分轨文件超出体积上限（{path}）：允许最多 {max_allowed} 字节，实际 {actual} 字节"
            ),
            Self::TotalSizeExceeded {
                max_allowed,
                actual,
            } => write!(
                f,
                "归档包解包总大小超出上限：允许最多 {max_allowed} 字节，实际 {actual} 字节"
            ),
            Self::MissingPayloadFile { path } => write!(f, "归档负载缺少清单声明的文件：{path}"),
            Self::ExtraPayloadFile { path } => {
                write!(f, "归档负载包含未在清单声明的额外文件：{path}")
            }
            Self::PayloadSizeMismatch {
                path,
                declared,
                actual,
            } => write!(
                f,
                "分轨文件大小校验失败（{path}）：期望 {declared} 字节，实际 {actual} 字节"
            ),
            Self::PayloadChecksumMismatch {
                path,
                declared,
                actual,
            } => write!(
                f,
                "分轨文件 SHA-256 校验失败（{path}）：期望 {declared}，实际 {actual}"
            ),
            Self::DestinationConflict { path } => {
                write!(f, "离线解包目标路径已存在且策略禁止覆盖：{path}")
            }
            Self::SizeOverflow => write!(f, "归档体积累加发生整数溢出"),
        }
    }
}

impl Error for StemArchiveError {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StemManifestEntry {
    pub stem_id: String,
    pub relative_path: String,
    pub category: StemCategory,
    pub encoding: AudioEncoding,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub frame_count: u64,
    pub size_bytes: u64,
    pub sha256: Sha256Digest,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StemArchiveManifest {
    pub schema_version: u32,
    pub project_id: String,
    pub project_name: String,
    pub format: ArchiveFormat,
    pub created_epoch_secs: u64,
    pub total_size_bytes: u64,
    pub manifest_checksum: Option<Sha256Digest>,
    pub entries: Vec<StemManifestEntry>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UnpackPolicy {
    pub max_entry_count: usize,
    pub max_single_file_bytes: u64,
    pub max_total_bytes: u64,
    pub allowed_extensions: BTreeSet<String>,
    pub require_manifest_checksum: bool,
    pub allow_extra_files: bool,
    pub conflict_policy: ConflictPolicy,
    pub strict_sample_rate_match: Option<u32>,
}

impl Default for UnpackPolicy {
    fn default() -> Self {
        let mut allowed_extensions = BTreeSet::new();
        allowed_extensions.insert("wav".to_string());
        allowed_extensions.insert("flac".to_string());
        allowed_extensions.insert("aif".to_string());
        allowed_extensions.insert("aiff".to_string());
        Self {
            max_entry_count: 512,
            max_single_file_bytes: 4 * 1024 * 1024 * 1024,
            max_total_bytes: 64 * 1024 * 1024 * 1024,
            allowed_extensions,
            require_manifest_checksum: true,
            allow_extra_files: false,
            conflict_policy: ConflictPolicy::FailOnConflict,
            strict_sample_rate_match: None,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ArchivePayloadFile {
    pub relative_path: String,
    pub bytes: Vec<u8>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VerifiedEntryRecord {
    pub stem_id: String,
    pub relative_path: String,
    pub size_bytes: u64,
    pub sha256_hex: String,
    pub status: EntryVerificationStatus,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UnpackPlanReport {
    pub project_id: String,
    pub manifest_checksum_hex: String,
    pub bundle_fingerprint: u64,
    pub total_verified_bytes: u64,
    pub verified_count: usize,
    pub skipped_count: usize,
    pub overwritten_count: usize,
    pub ignored_extra_files: Vec<String>,
    pub records: Vec<VerifiedEntryRecord>,
    pub planned_writes: BTreeMap<String, Vec<u8>>,
}

fn is_reserved_windows_stem(segment: &str) -> bool {
    let base = match segment.split('.').next() {
        Some(value) => value,
        None => segment,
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

pub fn validate_relative_path(raw_path: &str) -> Result<String, StemArchiveError> {
    if raw_path.is_empty() {
        return Err(StemArchiveError::InvalidRelativePath {
            path: raw_path.to_string(),
            reason: "路径为空".to_string(),
        });
    }
    if raw_path.bytes().any(|b| b < 0x20 || b == 0x7f) {
        return Err(StemArchiveError::InvalidRelativePath {
            path: raw_path.to_string(),
            reason: "包含控制字符".to_string(),
        });
    }
    if raw_path.contains('\\') {
        return Err(StemArchiveError::InvalidRelativePath {
            path: raw_path.to_string(),
            reason: "禁止使用反斜杠分隔符".to_string(),
        });
    }
    if raw_path.starts_with('/') {
        return Err(StemArchiveError::InvalidRelativePath {
            path: raw_path.to_string(),
            reason: "禁止使用绝对路径".to_string(),
        });
    }
    if raw_path.ends_with('/') {
        return Err(StemArchiveError::InvalidRelativePath {
            path: raw_path.to_string(),
            reason: "路径不能以斜杠结尾".to_string(),
        });
    }
    let bytes = raw_path.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return Err(StemArchiveError::InvalidRelativePath {
            path: raw_path.to_string(),
            reason: "禁止包含磁盘盘符前缀".to_string(),
        });
    }

    let mut segments = Vec::new();
    for segment in raw_path.split('/') {
        if segment.is_empty() {
            return Err(StemArchiveError::InvalidRelativePath {
                path: raw_path.to_string(),
                reason: "包含空路径段".to_string(),
            });
        }
        if segment == "." || segment == ".." {
            return Err(StemArchiveError::InvalidRelativePath {
                path: raw_path.to_string(),
                reason: "禁止使用相对跳转段".to_string(),
            });
        }
        if segment.ends_with(' ') || segment.ends_with('.') {
            return Err(StemArchiveError::InvalidRelativePath {
                path: raw_path.to_string(),
                reason: "路径段不能以空格或句点结尾".to_string(),
            });
        }
        if is_reserved_windows_stem(segment) {
            return Err(StemArchiveError::InvalidRelativePath {
                path: raw_path.to_string(),
                reason: format!("命中系统保留设备名：{segment}"),
            });
        }
        segments.push(segment);
    }

    Ok(segments.join("/"))
}

fn extract_extension_lower(path: &str) -> String {
    let filename = match path.rsplit('/').next() {
        Some(value) => value,
        None => path,
    };
    match filename.rsplit_once('.') {
        Some((_, ext)) if !ext.is_empty() => ext.to_ascii_lowercase(),
        _ => String::new(),
    }
}

fn is_valid_stem_id(stem_id: &str) -> bool {
    if stem_id.is_empty() || stem_id.len() > 64 {
        return false;
    }
    stem_id
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

pub fn canonical_manifest_payload(manifest: &StemArchiveManifest) -> Vec<u8> {
    let mut lines = Vec::new();
    lines.push(format!("schema_version={}", manifest.schema_version));
    lines.push(format!("project_id={}", manifest.project_id.trim()));
    lines.push(format!("project_name={}", manifest.project_name.trim()));
    lines.push(format!("format={}", manifest.format.as_code()));
    lines.push(format!(
        "created_epoch_secs={}",
        manifest.created_epoch_secs
    ));
    lines.push(format!("total_size_bytes={}", manifest.total_size_bytes));

    let mut sorted = manifest.entries.clone();
    sorted.sort_by(|a, b| a.relative_path.cmp(&b.relative_path));
    for entry in sorted {
        lines.push(format!(
            "entry={}|{}|{}|{}|{}|{}|{}|{}|{}",
            entry.stem_id,
            entry.relative_path,
            entry.category.as_code(),
            entry.encoding.as_code(),
            entry.sample_rate_hz,
            entry.channels,
            entry.frame_count,
            entry.size_bytes,
            entry.sha256.to_hex()
        ));
    }
    lines.join("\n").into_bytes()
}

pub fn compute_manifest_checksum(manifest: &StemArchiveManifest) -> Sha256Digest {
    let payload = canonical_manifest_payload(manifest);
    sha256_bytes(&payload)
}

pub fn verify_and_plan_unpack(
    manifest: &StemArchiveManifest,
    payload_files: &[ArchivePayloadFile],
    existing_paths: &BTreeSet<String>,
    policy: &UnpackPolicy,
) -> Result<UnpackPlanReport, StemArchiveError> {
    if manifest.schema_version != 1 {
        return Err(StemArchiveError::InvalidSchemaVersion {
            version: manifest.schema_version,
        });
    }
    if manifest.project_id.trim().is_empty() {
        return Err(StemArchiveError::EmptyProjectId);
    }
    if manifest.project_name.trim().is_empty() {
        return Err(StemArchiveError::EmptyProjectName);
    }
    if manifest.entries.is_empty() {
        return Err(StemArchiveError::EmptyManifestEntries);
    }
    if manifest.entries.len() > policy.max_entry_count {
        return Err(StemArchiveError::EntryCountExceeded {
            max_allowed: policy.max_entry_count,
            actual: manifest.entries.len(),
        });
    }

    let computed_manifest_digest = compute_manifest_checksum(manifest);
    match (
        &manifest.manifest_checksum,
        policy.require_manifest_checksum,
    ) {
        (Some(declared), _) => {
            if *declared != computed_manifest_digest {
                return Err(StemArchiveError::ManifestChecksumMismatch {
                    declared: declared.to_hex(),
                    actual: computed_manifest_digest.to_hex(),
                });
            }
        }
        (None, true) => {
            return Err(StemArchiveError::ManifestChecksumMissing);
        }
        (None, false) => {}
    }

    let mut seen_ids = BTreeSet::new();
    let mut seen_lower_paths = BTreeSet::new();
    let mut manifest_by_path: BTreeMap<String, &StemManifestEntry> = BTreeMap::new();
    let mut sum_bytes: u64 = 0;

    for entry in &manifest.entries {
        if !is_valid_stem_id(&entry.stem_id) {
            return Err(StemArchiveError::InvalidStemId {
                stem_id: entry.stem_id.clone(),
            });
        }
        if !seen_ids.insert(entry.stem_id.clone()) {
            return Err(StemArchiveError::DuplicateStemId {
                stem_id: entry.stem_id.clone(),
            });
        }
        let normalized_path = validate_relative_path(&entry.relative_path)?;
        let lower_path = normalized_path.to_ascii_lowercase();
        if !seen_lower_paths.insert(lower_path) {
            return Err(StemArchiveError::DuplicateArchivePath {
                path: normalized_path,
            });
        }
        let ext = extract_extension_lower(&normalized_path);
        if !policy.allowed_extensions.contains(&ext) {
            return Err(StemArchiveError::ExtensionNotAllowed {
                path: normalized_path,
                ext,
            });
        }
        if entry.sample_rate_hz == 0 {
            return Err(StemArchiveError::InvalidAudioSpec {
                stem_id: entry.stem_id.clone(),
                reason: "采样率必须大于 0".to_string(),
            });
        }
        if entry.channels == 0 || entry.channels > 64 {
            return Err(StemArchiveError::InvalidAudioSpec {
                stem_id: entry.stem_id.clone(),
                reason: format!("声道数必须在 1..=64 范围内，实际为 {}", entry.channels),
            });
        }
        if entry.frame_count == 0 {
            return Err(StemArchiveError::InvalidAudioSpec {
                stem_id: entry.stem_id.clone(),
                reason: "采样帧数必须大于 0".to_string(),
            });
        }
        if let Some(required_hz) = policy.strict_sample_rate_match
            && entry.sample_rate_hz != required_hz
        {
            return Err(StemArchiveError::SampleRateMismatch {
                stem_id: entry.stem_id.clone(),
                required_hz,
                actual_hz: entry.sample_rate_hz,
            });
        }
        if entry.size_bytes > policy.max_single_file_bytes {
            return Err(StemArchiveError::SingleFileSizeExceeded {
                path: normalized_path,
                max_allowed: policy.max_single_file_bytes,
                actual: entry.size_bytes,
            });
        }
        sum_bytes = sum_bytes
            .checked_add(entry.size_bytes)
            .ok_or(StemArchiveError::SizeOverflow)?;
        if sum_bytes > policy.max_total_bytes {
            return Err(StemArchiveError::TotalSizeExceeded {
                max_allowed: policy.max_total_bytes,
                actual: sum_bytes,
            });
        }
        manifest_by_path.insert(normalized_path, entry);
    }

    if sum_bytes != manifest.total_size_bytes {
        return Err(StemArchiveError::ManifestTotalSizeMismatch {
            declared: manifest.total_size_bytes,
            computed: sum_bytes,
        });
    }

    let mut payload_by_path: BTreeMap<String, &[u8]> = BTreeMap::new();
    let mut payload_lower_paths = BTreeSet::new();
    let mut ignored_extra_files = Vec::new();

    for file in payload_files {
        let normalized = validate_relative_path(&file.relative_path)?;
        let lower = normalized.to_ascii_lowercase();
        if !payload_lower_paths.insert(lower) {
            return Err(StemArchiveError::DuplicateArchivePath { path: normalized });
        }
        if !manifest_by_path.contains_key(&normalized) {
            if policy.allow_extra_files {
                ignored_extra_files.push(normalized);
                continue;
            }
            return Err(StemArchiveError::ExtraPayloadFile { path: normalized });
        }
        payload_by_path.insert(normalized, file.bytes.as_slice());
    }
    ignored_extra_files.sort();

    let mut existing_lower = BTreeSet::new();
    for path in existing_paths {
        let normalized = validate_relative_path(path)?;
        existing_lower.insert(normalized.to_ascii_lowercase());
    }

    let mut records = Vec::with_capacity(manifest_by_path.len());
    let mut planned_writes = BTreeMap::new();
    let mut verified_count = 0usize;
    let mut skipped_count = 0usize;
    let mut overwritten_count = 0usize;
    let mut total_verified_bytes = 0u64;
    let mut fingerprint: u64 = 0xcbf29ce484222325;

    for (normalized_path, entry) in manifest_by_path {
        let payload = match payload_by_path.get(&normalized_path) {
            Some(bytes) => *bytes,
            None => {
                return Err(StemArchiveError::MissingPayloadFile {
                    path: normalized_path,
                });
            }
        };
        let actual_size = payload.len() as u64;
        if actual_size != entry.size_bytes {
            return Err(StemArchiveError::PayloadSizeMismatch {
                path: normalized_path,
                declared: entry.size_bytes,
                actual: actual_size,
            });
        }
        let actual_digest = sha256_bytes(payload);
        if actual_digest != entry.sha256 {
            return Err(StemArchiveError::PayloadChecksumMismatch {
                path: normalized_path,
                declared: entry.sha256.to_hex(),
                actual: actual_digest.to_hex(),
            });
        }

        let lower = normalized_path.to_ascii_lowercase();
        let has_conflict = existing_lower.contains(&lower);
        let status = if has_conflict {
            match policy.conflict_policy {
                ConflictPolicy::FailOnConflict => {
                    return Err(StemArchiveError::DestinationConflict {
                        path: normalized_path,
                    });
                }
                ConflictPolicy::SkipExisting => {
                    skipped_count += 1;
                    EntryVerificationStatus::SkippedExisting
                }
                ConflictPolicy::OverwriteVerified => {
                    overwritten_count += 1;
                    planned_writes.insert(normalized_path.clone(), payload.to_vec());
                    EntryVerificationStatus::Overwritten
                }
            }
        } else {
            verified_count += 1;
            planned_writes.insert(normalized_path.clone(), payload.to_vec());
            EntryVerificationStatus::Verified
        };

        total_verified_bytes = total_verified_bytes
            .checked_add(actual_size)
            .ok_or(StemArchiveError::SizeOverflow)?;

        let digest_hex = actual_digest.to_hex();
        fnv1a_64_update(&mut fingerprint, entry.stem_id.as_bytes());
        fnv1a_64_update(&mut fingerprint, b":");
        fnv1a_64_update(&mut fingerprint, normalized_path.as_bytes());
        fnv1a_64_update(&mut fingerprint, b":");
        fnv1a_64_update(&mut fingerprint, digest_hex.as_bytes());
        fnv1a_64_update(&mut fingerprint, b"\n");

        records.push(VerifiedEntryRecord {
            stem_id: entry.stem_id.clone(),
            relative_path: normalized_path,
            size_bytes: actual_size,
            sha256_hex: digest_hex,
            status,
        });
    }

    Ok(UnpackPlanReport {
        project_id: manifest.project_id.clone(),
        manifest_checksum_hex: computed_manifest_digest.to_hex(),
        bundle_fingerprint: fingerprint,
        total_verified_bytes,
        verified_count,
        skipped_count,
        overwritten_count,
        ignored_extra_files,
        records,
        planned_writes,
    })
}

pub fn audit_bundle_summary(report: &UnpackPlanReport) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    map.insert("工程标识".to_string(), report.project_id.clone());
    map.insert("清单摘要".to_string(), report.manifest_checksum_hex.clone());
    map.insert(
        "归档指纹".to_string(),
        format!("{:016x}", report.bundle_fingerprint),
    );
    map.insert(
        "校验总字节".to_string(),
        report.total_verified_bytes.to_string(),
    );
    map.insert("新增解包数".to_string(), report.verified_count.to_string());
    map.insert("跳过冲突数".to_string(), report.skipped_count.to_string());
    map.insert(
        "覆盖写入数".to_string(),
        report.overwritten_count.to_string(),
    );
    map.insert(
        "忽略额外文件数".to_string(),
        report.ignored_extra_files.len().to_string(),
    );
    map
}

#[cfg(test)]
mod tests;
