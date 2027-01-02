use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const PROJECT_XML_ENTRY: &str = "project.xml";
const DEFAULT_MAX_ENTRIES: usize = 4096;
const DEFAULT_MAX_AUDIO_REFERENCES: usize = 1024;
const DEFAULT_MAX_TOTAL_AUDIO_BYTES: u64 = 16 * 1024 * 1024 * 1024;
const DEFAULT_SUPPORTED_MAJOR: u16 = 1;
const DEFAULT_MAX_MINOR: u16 = 0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct DawprojectSchemaVersion {
    pub major: u16,
    pub minor: u16,
}

impl DawprojectSchemaVersion {
    pub fn is_compatible_with(self, supported_major: u16, max_minor: u16) -> bool {
        self.major == supported_major && self.minor <= max_minor
    }
}

impl fmt::Display for DawprojectSchemaVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZipEntryMetadata {
    pub path: String,
    pub uncompressed_size: u64,
    pub is_directory: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioReference {
    pub raw_path: String,
    pub channel_count: Option<u16>,
    pub sample_rate_hz: Option<u32>,
    pub external: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestLimits {
    pub max_entries: usize,
    pub max_audio_references: usize,
    pub max_total_audio_bytes: u64,
    pub supported_major: u16,
    pub max_minor: u16,
    pub allow_external_audio: bool,
}

impl Default for ManifestLimits {
    fn default() -> Self {
        Self {
            max_entries: DEFAULT_MAX_ENTRIES,
            max_audio_references: DEFAULT_MAX_AUDIO_REFERENCES,
            max_total_audio_bytes: DEFAULT_MAX_TOTAL_AUDIO_BYTES,
            supported_major: DEFAULT_SUPPORTED_MAJOR,
            max_minor: DEFAULT_MAX_MINOR,
            allow_external_audio: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedAudioReference {
    pub raw_path: String,
    pub normalized_path: String,
    pub size_bytes: Option<u64>,
    pub channel_count: Option<u16>,
    pub sample_rate_hz: Option<u32>,
    pub external: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedManifest {
    pub schema_version: DawprojectSchemaVersion,
    pub project_xml_path: String,
    pub audio_references: Vec<ValidatedAudioReference>,
    pub resolved_audio_sizes: BTreeMap<String, u64>,
    pub unreferenced_audio_entries: BTreeSet<String>,
    pub total_referenced_audio_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManifestError {
    MissingProjectXml,
    DuplicateZipEntry(String),
    InvalidZipEntryPath(String),
    ExcessiveEntryCount {
        count: usize,
        limit: usize,
    },
    EmptyProjectXml,
    InvalidProjectXmlRoot(String),
    MissingSchemaVersion,
    InvalidSchemaVersion(String),
    UnsupportedSchemaVersion {
        found: String,
        supported_major: u16,
        max_minor: u16,
    },
    ExternalAudioNotAllowed(String),
    InvalidAudioReferencePath {
        raw_path: String,
        reason: &'static str,
    },
    DuplicateAudioReference(String),
    MissingAudioEntry(String),
    ExcessiveAudioReferenceCount {
        count: usize,
        limit: usize,
    },
    TotalAudioSizeOverflow,
    TotalAudioSizeExceeded {
        total_bytes: u64,
        limit_bytes: u64,
    },
}

impl fmt::Display for ManifestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingProjectXml => write!(f, "ZIP 容器缺少必需的 project.xml 入口文件"),
            Self::DuplicateZipEntry(path) => write!(f, "ZIP 容器存在重复条目路径: {path}"),
            Self::InvalidZipEntryPath(path) => {
                write!(
                    f,
                    "ZIP 条目路径不合法，禁止绝对路径、反斜杠或父目录穿越: {path}"
                )
            }
            Self::ExcessiveEntryCount { count, limit } => {
                write!(f, "ZIP 容器条目数量 {count} 超出上限 {limit}")
            }
            Self::EmptyProjectXml => write!(f, "project.xml 内容为空"),
            Self::InvalidProjectXmlRoot(root) => {
                write!(f, "project.xml 根节点无效，期望 <Project>: {root}")
            }
            Self::MissingSchemaVersion => write!(f, "project.xml 缺少 version 架构版本属性"),
            Self::InvalidSchemaVersion(raw) => {
                write!(f, "project.xml 架构版本格式无效，期望主版本.次版本: {raw}")
            }
            Self::UnsupportedSchemaVersion {
                found,
                supported_major,
                max_minor,
            } => write!(
                f,
                "不支持的 DAWproject 架构版本 {found}，当前仅支持主版本 {supported_major} 且次版本不高于 {max_minor}"
            ),
            Self::ExternalAudioNotAllowed(path) => {
                write!(f, "严格容器模式下禁止外部音频引用: {path}")
            }
            Self::InvalidAudioReferencePath { raw_path, reason } => {
                write!(f, "音频引用路径无效（{reason}）: {raw_path}")
            }
            Self::DuplicateAudioReference(path) => {
                write!(f, "project.xml 存在重复的规范化音频引用路径: {path}")
            }
            Self::MissingAudioEntry(path) => {
                write!(f, "project.xml 引用的音频文件在 ZIP 容器中不存在: {path}")
            }
            Self::ExcessiveAudioReferenceCount { count, limit } => {
                write!(f, "project.xml 音频引用数量 {count} 超出上限 {limit}")
            }
            Self::TotalAudioSizeOverflow => write!(f, "ZIP 容器音频总字节数发生算术溢出"),
            Self::TotalAudioSizeExceeded {
                total_bytes,
                limit_bytes,
            } => write!(
                f,
                "ZIP 容器音频总大小 {total_bytes} 字节超出上限 {limit_bytes} 字节"
            ),
        }
    }
}

impl std::error::Error for ManifestError {}

pub fn parse_schema_version(raw: &str) -> Result<DawprojectSchemaVersion, ManifestError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(ManifestError::MissingSchemaVersion);
    }
    let mut parts = trimmed.split('.');
    let major_str = parts
        .next()
        .ok_or_else(|| ManifestError::InvalidSchemaVersion(trimmed.to_string()))?;
    let minor_str = parts
        .next()
        .ok_or_else(|| ManifestError::InvalidSchemaVersion(trimmed.to_string()))?;
    if parts.next().is_some()
        || major_str.is_empty()
        || minor_str.is_empty()
        || !major_str.bytes().all(|b| b.is_ascii_digit())
        || !minor_str.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(ManifestError::InvalidSchemaVersion(trimmed.to_string()));
    }
    let major = major_str
        .parse::<u16>()
        .map_err(|_| ManifestError::InvalidSchemaVersion(trimmed.to_string()))?;
    let minor = minor_str
        .parse::<u16>()
        .map_err(|_| ManifestError::InvalidSchemaVersion(trimmed.to_string()))?;
    Ok(DawprojectSchemaVersion { major, minor })
}

fn has_windows_drive_prefix(path: &str) -> bool {
    let bytes = path.as_bytes();
    bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

fn has_control_char(path: &str) -> bool {
    path.bytes().any(|b| b < 0x20 || b == 0x7f)
}

fn has_uri_scheme(path: &str) -> bool {
    if let Some((prefix, _)) = path.split_once(':') {
        !prefix.is_empty()
            && !prefix.contains('/')
            && prefix.as_bytes()[0].is_ascii_alphabetic()
            && prefix
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
    } else {
        false
    }
}

fn is_supported_audio_extension(path: &str) -> bool {
    let Some((_, ext)) = path.rsplit_once('.') else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "wav" | "flac" | "aiff" | "aif" | "ogg" | "mp3" | "opus" | "wv" | "m4a" | "caf"
    )
}

pub fn normalize_zip_entry_path(raw: &str) -> Result<String, ManifestError> {
    if raw.is_empty()
        || raw.starts_with('/')
        || raw.contains('\\')
        || has_control_char(raw)
        || has_windows_drive_prefix(raw)
    {
        return Err(ManifestError::InvalidZipEntryPath(raw.to_string()));
    }
    let trimmed = raw.strip_suffix('/').unwrap_or(raw);
    if trimmed.is_empty() {
        return Err(ManifestError::InvalidZipEntryPath(raw.to_string()));
    }
    let mut normalized = Vec::new();
    for segment in trimmed.split('/') {
        if segment.is_empty() || segment == "." || segment == ".." {
            return Err(ManifestError::InvalidZipEntryPath(raw.to_string()));
        }
        normalized.push(segment);
    }
    Ok(normalized.join("/"))
}

pub fn normalize_audio_reference_path(raw: &str) -> Result<String, ManifestError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(ManifestError::InvalidAudioReferencePath {
            raw_path: raw.to_string(),
            reason: "路径为空",
        });
    }
    if has_control_char(trimmed) {
        return Err(ManifestError::InvalidAudioReferencePath {
            raw_path: raw.to_string(),
            reason: "包含控制字符",
        });
    }
    if trimmed.contains('\\') {
        return Err(ManifestError::InvalidAudioReferencePath {
            raw_path: raw.to_string(),
            reason: "禁止使用反斜杠分隔符",
        });
    }
    if trimmed.contains('?') || trimmed.contains('#') {
        return Err(ManifestError::InvalidAudioReferencePath {
            raw_path: raw.to_string(),
            reason: "禁止包含查询参数或锚点片段",
        });
    }
    if trimmed.starts_with('/') {
        return Err(ManifestError::InvalidAudioReferencePath {
            raw_path: raw.to_string(),
            reason: "禁止绝对路径",
        });
    }
    if has_windows_drive_prefix(trimmed) {
        return Err(ManifestError::InvalidAudioReferencePath {
            raw_path: raw.to_string(),
            reason: "禁止 Windows 盘符路径",
        });
    }
    if has_uri_scheme(trimmed) {
        return Err(ManifestError::InvalidAudioReferencePath {
            raw_path: raw.to_string(),
            reason: "禁止 URI 协议前缀",
        });
    }
    let mut segments = Vec::new();
    for segment in trimmed.split('/') {
        if segment.is_empty() {
            return Err(ManifestError::InvalidAudioReferencePath {
                raw_path: raw.to_string(),
                reason: "存在空路径段",
            });
        }
        if segment == "." {
            continue;
        }
        if segment == ".." {
            return Err(ManifestError::InvalidAudioReferencePath {
                raw_path: raw.to_string(),
                reason: "禁止父目录穿越",
            });
        }
        segments.push(segment);
    }
    if segments.is_empty() {
        return Err(ManifestError::InvalidAudioReferencePath {
            raw_path: raw.to_string(),
            reason: "规范化后路径为空",
        });
    }
    let normalized = segments.join("/");
    if !is_supported_audio_extension(&normalized) {
        return Err(ManifestError::InvalidAudioReferencePath {
            raw_path: raw.to_string(),
            reason: "不支持的音频文件扩展名",
        });
    }
    Ok(normalized)
}

fn strip_xml_declaration(input: &str) -> &str {
    let trimmed = input.trim_start_matches('\u{feff}').trim_start();
    if let Some(rest) = trimmed.strip_prefix("<?xml")
        && let Some(end) = rest.find("?>")
    {
        return rest[end + 2..].trim_start();
    }
    trimmed
}

fn extract_attribute_value<'a>(attrs: &'a str, target_name: &str) -> Option<&'a str> {
    let mut cursor = attrs;
    while !cursor.is_empty() {
        cursor = cursor.trim_start();
        if cursor.is_empty() {
            break;
        }
        let eq_pos = cursor.find('=')?;
        let name = cursor[..eq_pos].trim_end();
        cursor = cursor[eq_pos + 1..].trim_start();
        let quote = cursor.as_bytes().first().copied()?;
        if quote != b'"' && quote != b'\'' {
            return None;
        }
        let rest = &cursor[1..];
        let close_pos = rest.find(quote as char)?;
        let value = &rest[..close_pos];
        if name == target_name {
            return Some(value);
        }
        cursor = &rest[close_pos + 1..];
    }
    None
}

pub fn extract_project_schema_version(
    project_xml: &str,
) -> Result<DawprojectSchemaVersion, ManifestError> {
    let body = strip_xml_declaration(project_xml);
    if body.is_empty() {
        return Err(ManifestError::EmptyProjectXml);
    }
    let Some(after_lt) = body.strip_prefix('<') else {
        return Err(ManifestError::InvalidProjectXmlRoot(body.to_string()));
    };
    let Some(gt_pos) = after_lt.find('>') else {
        return Err(ManifestError::InvalidProjectXmlRoot(body.to_string()));
    };
    let tag_content = after_lt[..gt_pos].trim().trim_end_matches('/').trim_end();
    let (tag_name, attrs) = match tag_content.find(|c: char| c.is_ascii_whitespace()) {
        Some(idx) => (&tag_content[..idx], &tag_content[idx..]),
        None => (tag_content, ""),
    };
    if tag_name != "Project" {
        return Err(ManifestError::InvalidProjectXmlRoot(tag_name.to_string()));
    }
    let version_raw =
        extract_attribute_value(attrs, "version").ok_or(ManifestError::MissingSchemaVersion)?;
    parse_schema_version(version_raw)
}

pub fn validate_dawproject_manifest(
    entries: &[ZipEntryMetadata],
    project_xml: &str,
    audio_refs: &[AudioReference],
    limits: &ManifestLimits,
) -> Result<ValidatedManifest, ManifestError> {
    if entries.len() > limits.max_entries {
        return Err(ManifestError::ExcessiveEntryCount {
            count: entries.len(),
            limit: limits.max_entries,
        });
    }
    let mut normalized_files: BTreeMap<String, u64> = BTreeMap::new();
    let mut seen_entries: BTreeSet<String> = BTreeSet::new();
    for entry in entries {
        let normalized = normalize_zip_entry_path(&entry.path)?;
        if !seen_entries.insert(normalized.clone()) {
            return Err(ManifestError::DuplicateZipEntry(normalized));
        }
        if !entry.is_directory {
            normalized_files.insert(normalized, entry.uncompressed_size);
        }
    }
    if !normalized_files.contains_key(PROJECT_XML_ENTRY) {
        return Err(ManifestError::MissingProjectXml);
    }

    let schema_version = extract_project_schema_version(project_xml)?;
    if !schema_version.is_compatible_with(limits.supported_major, limits.max_minor) {
        return Err(ManifestError::UnsupportedSchemaVersion {
            found: schema_version.to_string(),
            supported_major: limits.supported_major,
            max_minor: limits.max_minor,
        });
    }

    if audio_refs.len() > limits.max_audio_references {
        return Err(ManifestError::ExcessiveAudioReferenceCount {
            count: audio_refs.len(),
            limit: limits.max_audio_references,
        });
    }

    let mut seen_refs: BTreeSet<String> = BTreeSet::new();
    let mut resolved_audio_sizes: BTreeMap<String, u64> = BTreeMap::new();
    let mut validated_refs = Vec::with_capacity(audio_refs.len());
    let mut total_referenced_audio_bytes: u64 = 0;

    for audio_ref in audio_refs {
        if audio_ref.external {
            if !limits.allow_external_audio {
                return Err(ManifestError::ExternalAudioNotAllowed(
                    audio_ref.raw_path.clone(),
                ));
            }
            validated_refs.push(ValidatedAudioReference {
                raw_path: audio_ref.raw_path.clone(),
                normalized_path: audio_ref.raw_path.trim().to_string(),
                size_bytes: None,
                channel_count: audio_ref.channel_count,
                sample_rate_hz: audio_ref.sample_rate_hz,
                external: true,
            });
            continue;
        }
        let normalized_path = normalize_audio_reference_path(&audio_ref.raw_path)?;
        if !seen_refs.insert(normalized_path.clone()) {
            return Err(ManifestError::DuplicateAudioReference(normalized_path));
        }
        let Some(&size_bytes) = normalized_files.get(&normalized_path) else {
            return Err(ManifestError::MissingAudioEntry(normalized_path));
        };
        total_referenced_audio_bytes = total_referenced_audio_bytes
            .checked_add(size_bytes)
            .ok_or(ManifestError::TotalAudioSizeOverflow)?;
        if total_referenced_audio_bytes > limits.max_total_audio_bytes {
            return Err(ManifestError::TotalAudioSizeExceeded {
                total_bytes: total_referenced_audio_bytes,
                limit_bytes: limits.max_total_audio_bytes,
            });
        }
        resolved_audio_sizes.insert(normalized_path.clone(), size_bytes);
        validated_refs.push(ValidatedAudioReference {
            raw_path: audio_ref.raw_path.clone(),
            normalized_path,
            size_bytes: Some(size_bytes),
            channel_count: audio_ref.channel_count,
            sample_rate_hz: audio_ref.sample_rate_hz,
            external: false,
        });
    }

    let unreferenced_audio_entries: BTreeSet<String> = normalized_files
        .keys()
        .filter(|path| is_supported_audio_extension(path) && !seen_refs.contains(*path))
        .cloned()
        .collect();

    Ok(ValidatedManifest {
        schema_version,
        project_xml_path: PROJECT_XML_ENTRY.to_string(),
        audio_references: validated_refs,
        resolved_audio_sizes,
        unreferenced_audio_entries,
        total_referenced_audio_bytes,
    })
}

#[cfg(test)]
mod tests;
