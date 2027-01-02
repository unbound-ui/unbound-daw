use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_SCHEMA_VERSION: u32 = 1;
const DEFAULT_MAX_PATH_BYTES: usize = 240;
const DEFAULT_MAX_SEGMENT_BYTES: usize = 128;
const DEFAULT_MAX_DEPTH: usize = 12;
const DEFAULT_MAX_ENTRY_COUNT: usize = 10_000;
const DEFAULT_MAX_SINGLE_FILE_BYTES: u64 = 4 * 1024 * 1024 * 1024;
const DEFAULT_MAX_TOTAL_UNCOMPRESSED_BYTES: u64 = 32 * 1024 * 1024 * 1024;
const DEFAULT_MAX_COMPRESSION_RATIO: f64 = 100.0;
const MANIFEST_HEADER_MAGIC: &str = "UNBOUND_DAW_ARCHIVE_MANIFEST";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SourcePlatform {
    Windows,
    MacOs,
    Linux,
    Unknown,
}

impl SourcePlatform {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Windows => "windows",
            Self::MacOs => "macos",
            Self::Linux => "linux",
            Self::Unknown => "unknown",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "windows" | "win32" | "win" => Ok(Self::Windows),
            "macos" | "darwin" | "osx" => Ok(Self::MacOs),
            "linux" | "unix" => Ok(Self::Linux),
            "unknown" => Ok(Self::Unknown),
            other => Err(format!("不支持的来源平台标识：{other}")),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CompressionMethod {
    Stored,
    Deflate,
    Zstd,
}

impl CompressionMethod {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Stored => "stored",
            Self::Deflate => "deflate",
            Self::Zstd => "zstd",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "stored" | "store" | "none" => Ok(Self::Stored),
            "deflate" | "zip" => Ok(Self::Deflate),
            "zstd" => Ok(Self::Zstd),
            other => Err(format!("不支持的压缩算法：{other}")),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArchiveEntryRole {
    Manifest,
    ProjectFile,
    AudioAsset,
    MidiAsset,
    PresetData,
    AutomationData,
    PeakCache,
    CustomAttachment,
}

impl ArchiveEntryRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Manifest => "manifest",
            Self::ProjectFile => "project_file",
            Self::AudioAsset => "audio_asset",
            Self::MidiAsset => "midi_asset",
            Self::PresetData => "preset_data",
            Self::AutomationData => "automation_data",
            Self::PeakCache => "peak_cache",
            Self::CustomAttachment => "custom_attachment",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "manifest" => Ok(Self::Manifest),
            "project_file" => Ok(Self::ProjectFile),
            "audio_asset" => Ok(Self::AudioAsset),
            "midi_asset" => Ok(Self::MidiAsset),
            "preset_data" => Ok(Self::PresetData),
            "automation_data" => Ok(Self::AutomationData),
            "peak_cache" => Ok(Self::PeakCache),
            "custom_attachment" => Ok(Self::CustomAttachment),
            other => Err(format!("未知的归档条目角色：{other}")),
        }
    }

    pub fn classify_path(normalized_path: &str) -> Self {
        let lower = normalized_path.to_ascii_lowercase();
        if lower == "manifest.txt"
            || lower == "manifest.udm"
            || lower.ends_with("/manifest.txt")
            || lower.ends_with("/manifest.udm")
        {
            return Self::Manifest;
        }
        if lower.ends_with(".udaw") || lower.ends_with(".udproj") || lower.ends_with(".project") {
            return Self::ProjectFile;
        }
        if lower.ends_with(".wav")
            || lower.ends_with(".flac")
            || lower.ends_with(".aif")
            || lower.ends_with(".aiff")
            || lower.ends_with(".ogg")
            || lower.ends_with(".mp3")
        {
            return Self::AudioAsset;
        }
        if lower.ends_with(".mid") || lower.ends_with(".midi") {
            return Self::MidiAsset;
        }
        if lower.ends_with(".preset") || lower.ends_with(".fxp") || lower.ends_with(".fxb") {
            return Self::PresetData;
        }
        if lower.ends_with(".auto") || lower.ends_with(".automation") {
            return Self::AutomationData;
        }
        if lower.ends_with(".peak") || lower.ends_with(".pkf") {
            return Self::PeakCache;
        }
        Self::CustomAttachment
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathPolicy {
    pub max_path_bytes: usize,
    pub max_segment_bytes: usize,
    pub max_depth: usize,
    pub reject_windows_reserved_names: bool,
    pub reject_trailing_dot_or_space: bool,
}

impl Default for PathPolicy {
    fn default() -> Self {
        Self {
            max_path_bytes: DEFAULT_MAX_PATH_BYTES,
            max_segment_bytes: DEFAULT_MAX_SEGMENT_BYTES,
            max_depth: DEFAULT_MAX_DEPTH,
            reject_windows_reserved_names: true,
            reject_trailing_dot_or_space: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VerificationPolicy {
    pub max_entry_count: usize,
    pub max_single_file_bytes: u64,
    pub max_total_uncompressed_bytes: u64,
    pub max_compression_ratio: f64,
    pub reject_symlinks: bool,
    pub reject_encrypted: bool,
    pub allow_extra_unlisted_files: bool,
    pub allow_missing_optional_files: bool,
    pub require_sha256: bool,
    pub require_manifest_entry: bool,
    pub check_case_collisions: bool,
    pub path_policy: PathPolicy,
}

impl Default for VerificationPolicy {
    fn default() -> Self {
        Self {
            max_entry_count: DEFAULT_MAX_ENTRY_COUNT,
            max_single_file_bytes: DEFAULT_MAX_SINGLE_FILE_BYTES,
            max_total_uncompressed_bytes: DEFAULT_MAX_TOTAL_UNCOMPRESSED_BYTES,
            max_compression_ratio: DEFAULT_MAX_COMPRESSION_RATIO,
            reject_symlinks: true,
            reject_encrypted: true,
            allow_extra_unlisted_files: false,
            allow_missing_optional_files: true,
            require_sha256: false,
            require_manifest_entry: false,
            check_case_collisions: true,
            path_policy: PathPolicy::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PathError {
    EmptyPath,
    ControlCharacter(char),
    AbsoluteUnixPath,
    WindowsDrivePrefix,
    UncPathPrefix,
    ParentTraversal,
    InvalidWindowsChar(char),
    ReservedDeviceName(String),
    TrailingDotOrSpace(String),
    SegmentTooLong {
        segment: String,
        bytes: usize,
        limit: usize,
    },
    PathTooLong {
        path: String,
        bytes: usize,
        limit: usize,
    },
    DepthExceeded {
        path: String,
        depth: usize,
        limit: usize,
    },
}

impl fmt::Display for PathError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyPath => write!(f, "归档路径为空"),
            Self::ControlCharacter(ch) => {
                write!(f, "归档路径包含非法控制字符：0x{:02x}", *ch as u32)
            }
            Self::AbsoluteUnixPath => write!(f, "禁止使用绝对路径（以 / 开头）"),
            Self::WindowsDrivePrefix => write!(f, "禁止使用 Windows 盘符绝对路径"),
            Self::UncPathPrefix => write!(f, "禁止使用 UNC 网络路径前缀"),
            Self::ParentTraversal => write!(f, "禁止使用父目录穿越路径段（..）"),
            Self::InvalidWindowsChar(ch) => {
                write!(f, "归档路径包含跨平台非法字符：{ch}")
            }
            Self::ReservedDeviceName(name) => {
                write!(f, "归档路径包含 Windows 保留设备名：{name}")
            }
            Self::TrailingDotOrSpace(segment) => {
                write!(f, "路径段不得以点或空格结尾：{segment}")
            }
            Self::SegmentTooLong {
                segment,
                bytes,
                limit,
            } => {
                write!(f, "路径段超出长度上限（{bytes} > {limit} 字节）：{segment}")
            }
            Self::PathTooLong { path, bytes, limit } => {
                write!(
                    f,
                    "规范化路径超出长度上限（{bytes} > {limit} 字节）：{path}"
                )
            }
            Self::DepthExceeded { path, depth, limit } => {
                write!(f, "目录层级超出上限（{depth} > {limit}）：{path}")
            }
        }
    }
}

pub fn is_windows_reserved_name(segment: &str) -> bool {
    let base = match segment.split('.').next() {
        Some(prefix) => prefix,
        None => segment,
    };
    let upper = base.trim_end_matches(' ').to_ascii_uppercase();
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

pub fn normalize_bundle_path(raw: &str, policy: &PathPolicy) -> Result<String, PathError> {
    if raw.is_empty() {
        return Err(PathError::EmptyPath);
    }
    for ch in raw.chars() {
        if ch == '\0' || ch.is_control() {
            return Err(PathError::ControlCharacter(ch));
        }
    }
    if raw.starts_with("\\\\") || raw.as_bytes().starts_with(&[b'/', b'/']) {
        return Err(PathError::UncPathPrefix);
    }
    if raw.starts_with('/') || raw.starts_with('\\') {
        return Err(PathError::AbsoluteUnixPath);
    }
    let bytes = raw.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return Err(PathError::WindowsDrivePrefix);
    }

    let unified = raw.replace('\\', "/");
    let mut segments: Vec<&str> = Vec::new();
    for segment in unified.split('/') {
        if segment.is_empty() || segment == "." {
            continue;
        }
        if segment == ".." {
            return Err(PathError::ParentTraversal);
        }
        for ch in segment.chars() {
            if matches!(ch, '<' | '>' | ':' | '"' | '|' | '?' | '*') {
                return Err(PathError::InvalidWindowsChar(ch));
            }
        }
        if policy.reject_trailing_dot_or_space && (segment.ends_with('.') || segment.ends_with(' '))
        {
            return Err(PathError::TrailingDotOrSpace(segment.to_string()));
        }
        if policy.reject_windows_reserved_names && is_windows_reserved_name(segment) {
            return Err(PathError::ReservedDeviceName(segment.to_string()));
        }
        if segment.len() > policy.max_segment_bytes {
            return Err(PathError::SegmentTooLong {
                segment: segment.to_string(),
                bytes: segment.len(),
                limit: policy.max_segment_bytes,
            });
        }
        segments.push(segment);
    }

    if segments.is_empty() {
        return Err(PathError::EmptyPath);
    }
    if segments.len() > policy.max_depth {
        return Err(PathError::DepthExceeded {
            path: segments.join("/"),
            depth: segments.len(),
            limit: policy.max_depth,
        });
    }
    let normalized = segments.join("/");
    if normalized.len() > policy.max_path_bytes {
        return Err(PathError::PathTooLong {
            path: normalized.clone(),
            bytes: normalized.len(),
            limit: policy.max_path_bytes,
        });
    }
    Ok(normalized)
}

pub fn canonical_case_key(normalized_path: &str) -> String {
    normalized_path.to_lowercase()
}

pub fn detect_case_collisions(paths: &[String]) -> Vec<(String, Vec<String>)> {
    let mut buckets: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for path in paths {
        buckets
            .entry(canonical_case_key(path))
            .or_default()
            .insert(path.clone());
    }
    let mut collisions = Vec::new();
    for (key, set) in buckets {
        if set.len() > 1 {
            collisions.push((key, set.into_iter().collect()));
        }
    }
    collisions
}

pub fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xffff_ffff;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ 0xedb8_8320;
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}

pub fn fnv1a_64(data: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &byte in data {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

pub fn is_valid_sha256_hex(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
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

    let mut h: [u32; 8] = [
        0x6a09_e667,
        0xbb67_ae85,
        0x3c6e_f372,
        0xa54f_f53a,
        0x510e_527f,
        0x9b05_688c,
        0x1f83_d9ab,
        0x5be0_cd19,
    ];

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = data.to_vec();
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    let mut w = [0u32; 64];
    for chunk in padded.chunks_exact(64) {
        for (i, word) in chunk.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let mut a = h[0];
        let mut b = h[1];
        let mut c = h[2];
        let mut d = h[3];
        let mut e = h[4];
        let mut f = h[5];
        let mut g = h[6];
        let mut hh = h[7];

        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = String::with_capacity(64);
    for word in h {
        out.push_str(&format!("{word:08x}"));
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestEntry {
    pub raw_path: String,
    pub normalized_path: String,
    pub role: ArchiveEntryRole,
    pub declared_size_bytes: u64,
    pub declared_crc32: u32,
    pub declared_sha256_hex: Option<String>,
    pub compression_method: CompressionMethod,
    pub required: bool,
    pub mtime_unix_sec: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveManifest {
    pub schema_version: u32,
    pub bundle_id: String,
    pub project_name: String,
    pub daw_version: String,
    pub created_at_unix_sec: u64,
    pub source_platform: SourcePlatform,
    pub total_declared_files: usize,
    pub total_declared_bytes: u64,
    pub metadata: BTreeMap<String, String>,
    pub entries: Vec<ManifestEntry>,
}

impl ArchiveManifest {
    pub fn canonical_text(&self) -> String {
        let mut lines = Vec::new();
        lines.push(MANIFEST_HEADER_MAGIC.to_string());
        lines.push(format!("schema_version={}", self.schema_version));
        lines.push(format!("bundle_id={}", self.bundle_id));
        lines.push(format!("project_name={}", self.project_name));
        lines.push(format!("daw_version={}", self.daw_version));
        lines.push(format!("created_at_unix_sec={}", self.created_at_unix_sec));
        lines.push(format!("source_platform={}", self.source_platform.as_str()));
        lines.push(format!(
            "total_declared_files={}",
            self.total_declared_files
        ));
        lines.push(format!(
            "total_declared_bytes={}",
            self.total_declared_bytes
        ));
        for (k, v) in &self.metadata {
            lines.push(format!("meta.{k}={v}"));
        }
        let mut sorted = self.entries.clone();
        sorted.sort_by(|a, b| a.normalized_path.cmp(&b.normalized_path));
        for entry in sorted {
            let sha = entry.declared_sha256_hex.as_deref().unwrap_or("-");
            lines.push(format!(
                "entry={}|{}|{}|{:08x}|{}|{}|{}|{}",
                entry.normalized_path,
                entry.role.as_str(),
                entry.declared_size_bytes,
                entry.declared_crc32,
                sha,
                entry.compression_method.as_str(),
                if entry.required { "1" } else { "0" },
                entry.mtime_unix_sec
            ));
        }
        lines.join("\n")
    }

    pub fn digest_sha256_hex(&self) -> String {
        sha256_hex(self.canonical_text().as_bytes())
    }

    pub fn parse_canonical_text(text: &str, policy: &PathPolicy) -> Result<Self, String> {
        let mut lines = text.lines();
        match lines.next() {
            Some(magic) if magic.trim() == MANIFEST_HEADER_MAGIC => {}
            _ => return Err("清单文件头部魔数无效或缺失".to_string()),
        }

        let mut schema_version: Option<u32> = None;
        let mut bundle_id: Option<String> = None;
        let mut project_name: Option<String> = None;
        let mut daw_version: Option<String> = None;
        let mut created_at_unix_sec: Option<u64> = None;
        let mut source_platform: Option<SourcePlatform> = None;
        let mut total_declared_files: Option<usize> = None;
        let mut total_declared_bytes: Option<u64> = None;
        let mut metadata: BTreeMap<String, String> = BTreeMap::new();
        let mut entries: Vec<ManifestEntry> = Vec::new();
        let mut seen_paths: BTreeSet<String> = BTreeSet::new();

        for (line_idx, raw_line) in lines.enumerate() {
            let line = raw_line.trim();
            if line.is_empty() {
                continue;
            }
            let (key, value) = match line.split_once('=') {
                Some(pair) => pair,
                None => return Err(format!("清单第 {} 行缺少键值分隔符 =", line_idx + 2)),
            };
            if let Some(meta_key) = key.strip_prefix("meta.") {
                if metadata
                    .insert(meta_key.to_string(), value.to_string())
                    .is_some()
                {
                    return Err(format!("清单元数据键重复：{meta_key}"));
                }
                continue;
            }
            match key {
                "schema_version" => {
                    let parsed = value
                        .parse::<u32>()
                        .map_err(|_| format!("清单 schema_version 格式无效：{value}"))?;
                    if parsed == 0 || parsed > DEFAULT_SCHEMA_VERSION {
                        return Err(format!("不支持的清单 schema_version：{parsed}"));
                    }
                    schema_version = Some(parsed);
                }
                "bundle_id" => bundle_id = Some(value.to_string()),
                "project_name" => project_name = Some(value.to_string()),
                "daw_version" => daw_version = Some(value.to_string()),
                "created_at_unix_sec" => {
                    created_at_unix_sec = Some(
                        value
                            .parse::<u64>()
                            .map_err(|_| format!("清单 created_at_unix_sec 格式无效：{value}"))?,
                    );
                }
                "source_platform" => {
                    source_platform = Some(SourcePlatform::parse(value)?);
                }
                "total_declared_files" => {
                    total_declared_files = Some(
                        value
                            .parse::<usize>()
                            .map_err(|_| format!("清单 total_declared_files 格式无效：{value}"))?,
                    );
                }
                "total_declared_bytes" => {
                    total_declared_bytes = Some(
                        value
                            .parse::<u64>()
                            .map_err(|_| format!("清单 total_declared_bytes 格式无效：{value}"))?,
                    );
                }
                "entry" => {
                    let parts: Vec<&str> = value.split('|').collect();
                    if parts.len() != 8 {
                        return Err(format!(
                            "清单第 {} 行条目字段数量错误：期望 8 项，实际 {} 项",
                            line_idx + 2,
                            parts.len()
                        ));
                    }
                    let normalized = normalize_bundle_path(parts[0], policy)
                        .map_err(|err| format!("清单条目路径非法（{}）：{err}", parts[0]))?;
                    if !seen_paths.insert(normalized.clone()) {
                        return Err(format!("清单存在重复规范化路径：{normalized}"));
                    }
                    let role = ArchiveEntryRole::parse(parts[1])?;
                    let size = parts[2]
                        .parse::<u64>()
                        .map_err(|_| format!("清单条目字节大小无效：{}", parts[2]))?;
                    let crc = u32::from_str_radix(parts[3], 16)
                        .map_err(|_| format!("清单条目 CRC32 格式无效：{}", parts[3]))?;
                    let sha = if parts[4] == "-" {
                        None
                    } else {
                        if !is_valid_sha256_hex(parts[4]) {
                            return Err(format!("清单条目 SHA-256 格式无效：{}", parts[4]));
                        }
                        Some(parts[4].to_ascii_lowercase())
                    };
                    let compression_method = CompressionMethod::parse(parts[5])?;
                    let required = match parts[6] {
                        "1" => true,
                        "0" => false,
                        other => return Err(format!("清单条目 required 标记无效：{other}")),
                    };
                    let mtime = parts[7]
                        .parse::<u64>()
                        .map_err(|_| format!("清单条目时间戳无效：{}", parts[7]))?;
                    entries.push(ManifestEntry {
                        raw_path: parts[0].to_string(),
                        normalized_path: normalized,
                        role,
                        declared_size_bytes: size,
                        declared_crc32: crc,
                        declared_sha256_hex: sha,
                        compression_method,
                        required,
                        mtime_unix_sec: mtime,
                    });
                }
                other => return Err(format!("清单包含未知字段：{other}")),
            }
        }

        let manifest = Self {
            schema_version: schema_version.ok_or_else(|| "清单缺少 schema_version".to_string())?,
            bundle_id: bundle_id.ok_or_else(|| "清单缺少 bundle_id".to_string())?,
            project_name: project_name.ok_or_else(|| "清单缺少 project_name".to_string())?,
            daw_version: daw_version.ok_or_else(|| "清单缺少 daw_version".to_string())?,
            created_at_unix_sec: created_at_unix_sec
                .ok_or_else(|| "清单缺少 created_at_unix_sec".to_string())?,
            source_platform: source_platform
                .ok_or_else(|| "清单缺少 source_platform".to_string())?,
            total_declared_files: total_declared_files
                .ok_or_else(|| "清单缺少 total_declared_files".to_string())?,
            total_declared_bytes: total_declared_bytes
                .ok_or_else(|| "清单缺少 total_declared_bytes".to_string())?,
            metadata,
            entries,
        };
        if manifest.total_declared_files != manifest.entries.len() {
            return Err(format!(
                "清单文件总数不一致：声明 {} 项，实际解析 {} 项",
                manifest.total_declared_files,
                manifest.entries.len()
            ));
        }
        let summed_bytes = manifest
            .entries
            .iter()
            .try_fold(0u64, |acc, item| acc.checked_add(item.declared_size_bytes))
            .ok_or_else(|| "清单声明字节总数发生溢出".to_string())?;
        if manifest.total_declared_bytes != summed_bytes {
            return Err(format!(
                "清单字节总数不一致：声明 {} 字节，条目求和 {} 字节",
                manifest.total_declared_bytes, summed_bytes
            ));
        }
        Ok(manifest)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveActualEntry {
    pub raw_path: String,
    pub compressed_size_bytes: u64,
    pub actual_size_bytes: u64,
    pub actual_crc32: u32,
    pub actual_sha256_hex: Option<String>,
    pub compression_method: CompressionMethod,
    pub is_symlink: bool,
    pub is_directory: bool,
    pub encrypted: bool,
    pub mtime_unix_sec: u64,
    pub payload_bytes: Option<Vec<u8>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum IssueSeverity {
    Error,
    Warning,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum IssueCode {
    UnsafePath,
    DuplicateEntry,
    CaseCollision,
    SymlinkRejected,
    EncryptedEntryRejected,
    EntryCountExceeded,
    SingleFileSizeExceeded,
    TotalSizeExceeded,
    ZipBombRatioExceeded,
    MissingRequiredFile,
    MissingOptionalFile,
    ExtraUnlistedFile,
    MissingManifestEntry,
    ManifestHeaderMismatch,
    SizeMismatch,
    Crc32Mismatch,
    Sha256Mismatch,
    Sha256Missing,
    CompressionMethodMismatch,
    PayloadDigestMismatch,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerificationIssue {
    pub severity: IssueSeverity,
    pub code: IssueCode,
    pub path: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerificationStatus {
    Verified,
    VerifiedWithWarnings,
    Failed,
}

impl VerificationStatus {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Verified => "校验通过",
            Self::VerifiedWithWarnings => "通过（存在告警）",
            Self::Failed => "校验失败",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedEntrySummary {
    pub normalized_path: String,
    pub role: ArchiveEntryRole,
    pub size_bytes: u64,
    pub crc32: u32,
    pub sha256_hex: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VerificationStats {
    pub manifest_entry_count: usize,
    pub actual_entry_count: usize,
    pub matched_count: usize,
    pub missing_required_count: usize,
    pub missing_optional_count: usize,
    pub extra_unlisted_count: usize,
    pub checksum_mismatch_count: usize,
    pub size_mismatch_count: usize,
    pub case_collision_count: usize,
    pub unsafe_path_count: usize,
    pub zip_bomb_flag_count: usize,
    pub total_compressed_bytes: u64,
    pub total_uncompressed_bytes: u64,
    pub overall_compression_ratio: f64,
    pub manifest_digest_sha256: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VerificationReport {
    pub passed: bool,
    pub status: VerificationStatus,
    pub normalized_map: BTreeMap<String, String>,
    pub verified_entries: Vec<VerifiedEntrySummary>,
    pub issues: Vec<VerificationIssue>,
    pub stats: VerificationStats,
}

impl VerificationReport {
    pub fn summary_text(&self) -> String {
        let mut lines = Vec::new();
        lines.push(format!("工程归档校验结果：{}", self.status.label_zh()));
        lines.push(format!(
            "清单条目：{}，实际条目：{}，匹配成功：{}",
            self.stats.manifest_entry_count,
            self.stats.actual_entry_count,
            self.stats.matched_count
        ));
        lines.push(format!(
            "总压缩字节：{}，总解压字节：{}，总体压缩比：{:.2}x",
            self.stats.total_compressed_bytes,
            self.stats.total_uncompressed_bytes,
            self.stats.overall_compression_ratio
        ));
        lines.push(format!(
            "缺失必需：{}，缺失可选：{}，未登记多余：{}，校验和异常：{}，大小异常：{}",
            self.stats.missing_required_count,
            self.stats.missing_optional_count,
            self.stats.extra_unlisted_count,
            self.stats.checksum_mismatch_count,
            self.stats.size_mismatch_count
        ));
        lines.push(format!(
            "路径危险：{}，大小写冲突：{}，压缩炸弹告警：{}",
            self.stats.unsafe_path_count,
            self.stats.case_collision_count,
            self.stats.zip_bomb_flag_count
        ));
        lines.push(format!("清单摘要：{}", self.stats.manifest_digest_sha256));
        for issue in &self.issues {
            let sev = match issue.severity {
                IssueSeverity::Error => "错误",
                IssueSeverity::Warning => "告警",
            };
            match &issue.path {
                Some(path) => lines.push(format!("[{sev}] ({path}) {}", issue.message)),
                None => lines.push(format!("[{sev}] {}", issue.message)),
            }
        }
        lines.join("\n")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemediationKind {
    RejectUnsafeEntry,
    AbortZipBomb,
    RestoreMissingFile,
    RecomputeChecksum,
    RenameCaseCollision,
    RemoveExtraEntry,
    UpdateManifestHeader,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemediationAction {
    pub kind: RemediationKind,
    pub path: Option<String>,
    pub detail: String,
}

pub fn build_manifest_from_entries(
    bundle_id: &str,
    project_name: &str,
    daw_version: &str,
    created_at_unix_sec: u64,
    source_platform: SourcePlatform,
    entries: &[ArchiveActualEntry],
    policy: &PathPolicy,
) -> Result<ArchiveManifest, String> {
    let mut built = Vec::new();
    let mut seen = BTreeSet::new();
    let mut total_bytes: u64 = 0;

    for actual in entries {
        if actual.is_directory {
            continue;
        }
        let normalized = normalize_bundle_path(&actual.raw_path, policy)
            .map_err(|err| format!("构建清单时发现非法路径（{}）：{err}", actual.raw_path))?;
        if !seen.insert(normalized.clone()) {
            return Err(format!("构建清单时发现重复规范化路径：{normalized}"));
        }
        let (size, crc, sha) = match &actual.payload_bytes {
            Some(bytes) => (
                bytes.len() as u64,
                crc32_ieee(bytes),
                Some(sha256_hex(bytes)),
            ),
            None => (
                actual.actual_size_bytes,
                actual.actual_crc32,
                actual
                    .actual_sha256_hex
                    .as_ref()
                    .map(|s| s.to_ascii_lowercase()),
            ),
        };
        total_bytes = total_bytes
            .checked_add(size)
            .ok_or_else(|| "构建清单时字节总数溢出".to_string())?;
        built.push(ManifestEntry {
            raw_path: actual.raw_path.clone(),
            normalized_path: normalized.clone(),
            role: ArchiveEntryRole::classify_path(&normalized),
            declared_size_bytes: size,
            declared_crc32: crc,
            declared_sha256_hex: sha,
            compression_method: actual.compression_method,
            required: true,
            mtime_unix_sec: actual.mtime_unix_sec,
        });
    }

    built.sort_by(|a, b| a.normalized_path.cmp(&b.normalized_path));
    Ok(ArchiveManifest {
        schema_version: DEFAULT_SCHEMA_VERSION,
        bundle_id: bundle_id.to_string(),
        project_name: project_name.to_string(),
        daw_version: daw_version.to_string(),
        created_at_unix_sec,
        source_platform,
        total_declared_files: built.len(),
        total_declared_bytes: total_bytes,
        metadata: BTreeMap::new(),
        entries: built,
    })
}

pub fn verify_archive_bundle(
    manifest: &ArchiveManifest,
    actual_entries: &[ArchiveActualEntry],
    policy: &VerificationPolicy,
) -> VerificationReport {
    let mut issues: Vec<VerificationIssue> = Vec::new();
    let mut normalized_map: BTreeMap<String, String> = BTreeMap::new();
    let mut verified_entries: Vec<VerifiedEntrySummary> = Vec::new();
    let mut stats = VerificationStats {
        manifest_entry_count: manifest.entries.len(),
        actual_entry_count: actual_entries.iter().filter(|e| !e.is_directory).count(),
        matched_count: 0,
        missing_required_count: 0,
        missing_optional_count: 0,
        extra_unlisted_count: 0,
        checksum_mismatch_count: 0,
        size_mismatch_count: 0,
        case_collision_count: 0,
        unsafe_path_count: 0,
        zip_bomb_flag_count: 0,
        total_compressed_bytes: 0,
        total_uncompressed_bytes: 0,
        overall_compression_ratio: 1.0,
        manifest_digest_sha256: manifest.digest_sha256_hex(),
    };

    if manifest.total_declared_files != manifest.entries.len() {
        issues.push(VerificationIssue {
            severity: IssueSeverity::Error,
            code: IssueCode::ManifestHeaderMismatch,
            path: None,
            message: format!(
                "清单声明文件总数与实际条目数不一致：声明 {}，条目 {}",
                manifest.total_declared_files,
                manifest.entries.len()
            ),
        });
    }
    let declared_sum = manifest.entries.iter().fold(0u64, |acc, item| {
        acc.saturating_add(item.declared_size_bytes)
    });
    if manifest.total_declared_bytes != declared_sum {
        issues.push(VerificationIssue {
            severity: IssueSeverity::Error,
            code: IssueCode::ManifestHeaderMismatch,
            path: None,
            message: format!(
                "清单声明字节总数与条目求和不一致：声明 {}，求和 {}",
                manifest.total_declared_bytes, declared_sum
            ),
        });
    }

    let mut manifest_by_path: BTreeMap<String, &ManifestEntry> = BTreeMap::new();
    let mut manifest_paths_for_collision: Vec<String> = Vec::new();
    for item in &manifest.entries {
        match normalize_bundle_path(&item.normalized_path, &policy.path_policy) {
            Ok(norm) => {
                if manifest_by_path.insert(norm.clone(), item).is_some() {
                    issues.push(VerificationIssue {
                        severity: IssueSeverity::Error,
                        code: IssueCode::DuplicateEntry,
                        path: Some(norm.clone()),
                        message: format!("清单存在重复规范化路径：{norm}"),
                    });
                } else {
                    manifest_paths_for_collision.push(norm);
                }
            }
            Err(err) => {
                stats.unsafe_path_count += 1;
                issues.push(VerificationIssue {
                    severity: IssueSeverity::Error,
                    code: IssueCode::UnsafePath,
                    path: Some(item.raw_path.clone()),
                    message: format!("清单路径不安全：{err}"),
                });
            }
        }
    }

    if stats.actual_entry_count > policy.max_entry_count {
        issues.push(VerificationIssue {
            severity: IssueSeverity::Error,
            code: IssueCode::EntryCountExceeded,
            path: None,
            message: format!(
                "归档文件数量超出上限：实际 {} > 上限 {}",
                stats.actual_entry_count, policy.max_entry_count
            ),
        });
    }

    let mut actual_by_path: BTreeMap<String, &ArchiveActualEntry> = BTreeMap::new();
    let mut actual_paths_for_collision: Vec<String> = Vec::new();
    let mut has_manifest_file = false;

    for entry in actual_entries {
        if entry.is_directory {
            continue;
        }
        stats.total_compressed_bytes = stats
            .total_compressed_bytes
            .saturating_add(entry.compressed_size_bytes);
        stats.total_uncompressed_bytes = stats
            .total_uncompressed_bytes
            .saturating_add(entry.actual_size_bytes);

        let normalized = match normalize_bundle_path(&entry.raw_path, &policy.path_policy) {
            Ok(path) => path,
            Err(err) => {
                stats.unsafe_path_count += 1;
                issues.push(VerificationIssue {
                    severity: IssueSeverity::Error,
                    code: IssueCode::UnsafePath,
                    path: Some(entry.raw_path.clone()),
                    message: format!("归档条目路径不安全：{err}"),
                });
                continue;
            }
        };

        normalized_map.insert(entry.raw_path.clone(), normalized.clone());

        if ArchiveEntryRole::classify_path(&normalized) == ArchiveEntryRole::Manifest {
            has_manifest_file = true;
        }

        if entry.is_symlink && policy.reject_symlinks {
            issues.push(VerificationIssue {
                severity: IssueSeverity::Error,
                code: IssueCode::SymlinkRejected,
                path: Some(normalized.clone()),
                message: "安全策略禁止归档包含符号链接".to_string(),
            });
        }
        if entry.encrypted && policy.reject_encrypted {
            issues.push(VerificationIssue {
                severity: IssueSeverity::Error,
                code: IssueCode::EncryptedEntryRejected,
                path: Some(normalized.clone()),
                message: "安全策略禁止归档包含未声明加密条目".to_string(),
            });
        }
        if entry.actual_size_bytes > policy.max_single_file_bytes {
            issues.push(VerificationIssue {
                severity: IssueSeverity::Error,
                code: IssueCode::SingleFileSizeExceeded,
                path: Some(normalized.clone()),
                message: format!(
                    "单文件解压大小超出上限：{} > {} 字节",
                    entry.actual_size_bytes, policy.max_single_file_bytes
                ),
            });
        }
        if entry.compressed_size_bytes > 0 {
            let ratio = entry.actual_size_bytes as f64 / entry.compressed_size_bytes as f64;
            if ratio > policy.max_compression_ratio {
                stats.zip_bomb_flag_count += 1;
                issues.push(VerificationIssue {
                    severity: IssueSeverity::Error,
                    code: IssueCode::ZipBombRatioExceeded,
                    path: Some(normalized.clone()),
                    message: format!(
                        "检测到疑似压缩炸弹：压缩比 {:.2}x 超过上限 {:.2}x",
                        ratio, policy.max_compression_ratio
                    ),
                });
            }
        } else if entry.actual_size_bytes > 0 {
            stats.zip_bomb_flag_count += 1;
            issues.push(VerificationIssue {
                severity: IssueSeverity::Error,
                code: IssueCode::ZipBombRatioExceeded,
                path: Some(normalized.clone()),
                message: "压缩大小为 0 但解压大小大于 0，疑似异常压缩炸弹".to_string(),
            });
        }

        if let Some(payload) = &entry.payload_bytes {
            let payload_len = payload.len() as u64;
            let payload_crc = crc32_ieee(payload);
            if payload_len != entry.actual_size_bytes {
                stats.size_mismatch_count += 1;
                issues.push(VerificationIssue {
                    severity: IssueSeverity::Error,
                    code: IssueCode::PayloadDigestMismatch,
                    path: Some(normalized.clone()),
                    message: format!(
                        "条目载荷实际长度与记录不符：载荷 {} 字节，记录 {} 字节",
                        payload_len, entry.actual_size_bytes
                    ),
                });
            }
            if payload_crc != entry.actual_crc32 {
                stats.checksum_mismatch_count += 1;
                issues.push(VerificationIssue {
                    severity: IssueSeverity::Error,
                    code: IssueCode::PayloadDigestMismatch,
                    path: Some(normalized.clone()),
                    message: format!(
                        "条目载荷 CRC32 与记录不符：载荷 {:08x}，记录 {:08x}",
                        payload_crc, entry.actual_crc32
                    ),
                });
            }
            if let Some(recorded_sha) = &entry.actual_sha256_hex {
                let computed_sha = sha256_hex(payload);
                if !computed_sha.eq_ignore_ascii_case(recorded_sha) {
                    stats.checksum_mismatch_count += 1;
                    issues.push(VerificationIssue {
                        severity: IssueSeverity::Error,
                        code: IssueCode::PayloadDigestMismatch,
                        path: Some(normalized.clone()),
                        message: "条目载荷 SHA-256 与记录摘要不符".to_string(),
                    });
                }
            }
        }

        if actual_by_path.insert(normalized.clone(), entry).is_some() {
            issues.push(VerificationIssue {
                severity: IssueSeverity::Error,
                code: IssueCode::DuplicateEntry,
                path: Some(normalized.clone()),
                message: format!("归档存在重复规范化路径：{normalized}"),
            });
        } else {
            actual_paths_for_collision.push(normalized);
        }
    }

    if stats.total_uncompressed_bytes > policy.max_total_uncompressed_bytes {
        issues.push(VerificationIssue {
            severity: IssueSeverity::Error,
            code: IssueCode::TotalSizeExceeded,
            path: None,
            message: format!(
                "归档解压总大小超出上限：{} > {} 字节",
                stats.total_uncompressed_bytes, policy.max_total_uncompressed_bytes
            ),
        });
    }

    if stats.total_compressed_bytes > 0 {
        stats.overall_compression_ratio =
            stats.total_uncompressed_bytes as f64 / stats.total_compressed_bytes as f64;
    }

    if policy.require_manifest_entry && !has_manifest_file {
        issues.push(VerificationIssue {
            severity: IssueSeverity::Error,
            code: IssueCode::MissingManifestEntry,
            path: None,
            message: "归档内缺少清单文件条目".to_string(),
        });
    }

    if policy.check_case_collisions {
        let mut combined_paths = actual_paths_for_collision.clone();
        combined_paths.extend(manifest_paths_for_collision.clone());
        let collisions = detect_case_collisions(&combined_paths);
        for (_key, conflicting) in collisions {
            stats.case_collision_count += 1;
            issues.push(VerificationIssue {
                severity: IssueSeverity::Error,
                code: IssueCode::CaseCollision,
                path: Some(conflicting.join(", ")),
                message: format!("检测到跨平台大小写路径冲突：{}", conflicting.join(" 与 ")),
            });
        }
    }

    for (norm_path, declared) in &manifest_by_path {
        let Some(actual) = actual_by_path.get(norm_path) else {
            if declared.required {
                stats.missing_required_count += 1;
                issues.push(VerificationIssue {
                    severity: IssueSeverity::Error,
                    code: IssueCode::MissingRequiredFile,
                    path: Some(norm_path.clone()),
                    message: "归档中缺少清单声明的必需文件".to_string(),
                });
            } else {
                stats.missing_optional_count += 1;
                let severity = if policy.allow_missing_optional_files {
                    IssueSeverity::Warning
                } else {
                    IssueSeverity::Error
                };
                issues.push(VerificationIssue {
                    severity,
                    code: IssueCode::MissingOptionalFile,
                    path: Some(norm_path.clone()),
                    message: "归档中缺少清单声明的可选文件".to_string(),
                });
            }
            continue;
        };

        let mut entry_ok = true;
        if actual.actual_size_bytes != declared.declared_size_bytes {
            entry_ok = false;
            stats.size_mismatch_count += 1;
            issues.push(VerificationIssue {
                severity: IssueSeverity::Error,
                code: IssueCode::SizeMismatch,
                path: Some(norm_path.clone()),
                message: format!(
                    "文件大小不匹配：清单声明 {} 字节，实际 {} 字节",
                    declared.declared_size_bytes, actual.actual_size_bytes
                ),
            });
        }
        if actual.actual_crc32 != declared.declared_crc32 {
            entry_ok = false;
            stats.checksum_mismatch_count += 1;
            issues.push(VerificationIssue {
                severity: IssueSeverity::Error,
                code: IssueCode::Crc32Mismatch,
                path: Some(norm_path.clone()),
                message: format!(
                    "CRC32 校验和不匹配：清单 {:08x}，实际 {:08x}",
                    declared.declared_crc32, actual.actual_crc32
                ),
            });
        }
        match (&declared.declared_sha256_hex, &actual.actual_sha256_hex) {
            (Some(want), Some(got)) => {
                if !want.eq_ignore_ascii_case(got) {
                    entry_ok = false;
                    stats.checksum_mismatch_count += 1;
                    issues.push(VerificationIssue {
                        severity: IssueSeverity::Error,
                        code: IssueCode::Sha256Mismatch,
                        path: Some(norm_path.clone()),
                        message: "SHA-256 摘要不匹配".to_string(),
                    });
                }
            }
            (Some(_), None) if policy.require_sha256 => {
                entry_ok = false;
                stats.checksum_mismatch_count += 1;
                issues.push(VerificationIssue {
                    severity: IssueSeverity::Error,
                    code: IssueCode::Sha256Missing,
                    path: Some(norm_path.clone()),
                    message: "策略要求强校验 SHA-256，但实际条目未提供摘要".to_string(),
                });
            }
            (None, _) if policy.require_sha256 => {
                entry_ok = false;
                stats.checksum_mismatch_count += 1;
                issues.push(VerificationIssue {
                    severity: IssueSeverity::Error,
                    code: IssueCode::Sha256Missing,
                    path: Some(norm_path.clone()),
                    message: "策略要求强校验 SHA-256，但清单未声明摘要".to_string(),
                });
            }
            _ => {}
        }
        if actual.compression_method != declared.compression_method {
            issues.push(VerificationIssue {
                severity: IssueSeverity::Warning,
                code: IssueCode::CompressionMethodMismatch,
                path: Some(norm_path.clone()),
                message: format!(
                    "压缩算法与清单记录不一致：声明 {}，实际 {}",
                    declared.compression_method.as_str(),
                    actual.compression_method.as_str()
                ),
            });
        }

        if entry_ok {
            stats.matched_count += 1;
            verified_entries.push(VerifiedEntrySummary {
                normalized_path: norm_path.clone(),
                role: declared.role,
                size_bytes: actual.actual_size_bytes,
                crc32: actual.actual_crc32,
                sha256_hex: actual
                    .actual_sha256_hex
                    .as_ref()
                    .map(|s| s.to_ascii_lowercase()),
            });
        }
    }

    for norm_path in actual_by_path.keys() {
        if !manifest_by_path.contains_key(norm_path) {
            stats.extra_unlisted_count += 1;
            let severity = if policy.allow_extra_unlisted_files {
                IssueSeverity::Warning
            } else {
                IssueSeverity::Error
            };
            issues.push(VerificationIssue {
                severity,
                code: IssueCode::ExtraUnlistedFile,
                path: Some(norm_path.clone()),
                message: "归档包含清单中未登记的多余文件".to_string(),
            });
        }
    }

    let has_error = issues.iter().any(|i| i.severity == IssueSeverity::Error);
    let has_warning = issues.iter().any(|i| i.severity == IssueSeverity::Warning);
    let status = if has_error {
        VerificationStatus::Failed
    } else if has_warning {
        VerificationStatus::VerifiedWithWarnings
    } else {
        VerificationStatus::Verified
    };

    VerificationReport {
        passed: !has_error,
        status,
        normalized_map,
        verified_entries,
        issues,
        stats,
    }
}

pub fn plan_bundle_remediation(report: &VerificationReport) -> Vec<RemediationAction> {
    let mut actions = Vec::new();
    for issue in &report.issues {
        let (kind, detail) = match issue.code {
            IssueCode::UnsafePath
            | IssueCode::SymlinkRejected
            | IssueCode::EncryptedEntryRejected
            | IssueCode::DuplicateEntry => (
                RemediationKind::RejectUnsafeEntry,
                format!("拒绝解包不安全条目：{}", issue.message),
            ),
            IssueCode::ZipBombRatioExceeded
            | IssueCode::SingleFileSizeExceeded
            | IssueCode::TotalSizeExceeded
            | IssueCode::EntryCountExceeded => (
                RemediationKind::AbortZipBomb,
                format!("中止解包以防资源耗尽：{}", issue.message),
            ),
            IssueCode::MissingRequiredFile | IssueCode::MissingManifestEntry => (
                RemediationKind::RestoreMissingFile,
                format!("从备份或源工程补齐缺失文件：{}", issue.message),
            ),
            IssueCode::MissingOptionalFile => continue,
            IssueCode::SizeMismatch
            | IssueCode::Crc32Mismatch
            | IssueCode::Sha256Mismatch
            | IssueCode::Sha256Missing
            | IssueCode::PayloadDigestMismatch => (
                RemediationKind::RecomputeChecksum,
                format!("重新打包并重算校验和：{}", issue.message),
            ),
            IssueCode::CaseCollision => (
                RemediationKind::RenameCaseCollision,
                format!("重命名冲突条目以确保跨平台唯一：{}", issue.message),
            ),
            IssueCode::ExtraUnlistedFile => (
                RemediationKind::RemoveExtraEntry,
                format!("清理未登记文件或更新清单：{}", issue.message),
            ),
            IssueCode::ManifestHeaderMismatch => (
                RemediationKind::UpdateManifestHeader,
                format!("重新计算并写回清单汇总字段：{}", issue.message),
            ),
            IssueCode::CompressionMethodMismatch => continue,
        };
        actions.push(RemediationAction {
            kind,
            path: issue.path.clone(),
            detail,
        });
    }
    actions
}

#[cfg(test)]
mod tests;
