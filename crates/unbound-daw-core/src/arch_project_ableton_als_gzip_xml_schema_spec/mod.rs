use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const GZIP_MAGIC_0: u8 = 0x1f;
const GZIP_MAGIC_1: u8 = 0x8b;
const GZIP_METHOD_DEFLATE: u8 = 0x08;
const GZIP_FLAG_FHCRC: u8 = 0x02;
const GZIP_FLAG_FEXTRA: u8 = 0x04;
const GZIP_FLAG_FNAME: u8 = 0x08;
const GZIP_FLAG_FCOMMENT: u8 = 0x10;
const GZIP_MIN_HEADER_LEN: usize = 10;
const GZIP_TRAILER_LEN: usize = 8;
const DEFAULT_MAX_ISIZE_BYTES: u32 = 64 * 1024 * 1024;
const MAX_SAMPLE_PATH_LEN: usize = 4096;
const MIN_TEMPO_BPM: f64 = 20.0;
const MAX_TEMPO_BPM: f64 = 999.0;

#[derive(Debug, Clone, PartialEq)]
pub enum AlsSchemaError {
    EmptyPayload,
    InvalidGzipMagic {
        found: [u8; 2],
    },
    UnsupportedCompressionMethod {
        method: u8,
    },
    TruncatedGzipHeader {
        expected: usize,
        actual: usize,
    },
    InvalidGzipExtraField {
        declared: usize,
        available: usize,
    },
    UnterminatedHeaderString {
        field: &'static str,
    },
    InvalidTrailerSize {
        declared_isize: u32,
        max_allowed: u32,
    },
    EmptyXmlPayload,
    MissingRootElement,
    MalformedAttribute {
        element: String,
        detail: String,
    },
    MissingRequiredAttribute {
        element: String,
        attribute: String,
    },
    UnsupportedMajorVersion {
        version: String,
    },
    InvalidNumericValue {
        field: String,
        raw: String,
    },
    DuplicateTrackId {
        track_id: u64,
    },
    InvalidTrackKind {
        raw: String,
    },
    UnknownTrackId {
        track_id: u64,
    },
    EmptyDeviceName {
        track_id: u64,
    },
    DuplicateDeviceId {
        track_id: u64,
        device_id: u64,
    },
    InvalidParameterRange {
        field: String,
        value: f64,
    },
    EmptySamplePath {
        sample_id: String,
    },
    PathTraversalDetected {
        path: String,
    },
    ControlCharInPath {
        path: String,
    },
    InvalidSampleExtension {
        path: String,
        extension: String,
    },
    SamplePathTooLong {
        path: String,
        length: usize,
        limit: usize,
    },
    DuplicateSampleId {
        sample_id: String,
    },
    TempoOutOfRange {
        bpm: f64,
    },
}

impl fmt::Display for AlsSchemaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyPayload => write!(f, "工程文件数据为空"),
            Self::InvalidGzipMagic { found } => {
                write!(
                    f,
                    "无效的 Gzip 魔数：期望 [0x1f, 0x8b]，实际为 [0x{:02x}, 0x{:02x}]",
                    found[0], found[1]
                )
            }
            Self::UnsupportedCompressionMethod { method } => {
                write!(f, "不支持的 Gzip 压缩方法：{}", method)
            }
            Self::TruncatedGzipHeader { expected, actual } => {
                write!(
                    f,
                    "Gzip 头部长度不足：至少需要 {} 字节，实际仅 {} 字节",
                    expected, actual
                )
            }
            Self::InvalidGzipExtraField {
                declared,
                available,
            } => {
                write!(
                    f,
                    "Gzip 扩展字段越界：声明 {} 字节，剩余仅 {} 字节",
                    declared, available
                )
            }
            Self::UnterminatedHeaderString { field } => {
                write!(f, "Gzip 头部字符串字段未以 NUL 结尾：{}", field)
            }
            Self::InvalidTrailerSize {
                declared_isize,
                max_allowed,
            } => {
                write!(
                    f,
                    "Gzip 尾部声明的解压大小超出限制：{} 字节（上限 {} 字节）",
                    declared_isize, max_allowed
                )
            }
            Self::EmptyXmlPayload => write!(f, "工程 XML 内容为空"),
            Self::MissingRootElement => write!(f, "缺少 Ableton 根元素"),
            Self::MalformedAttribute { element, detail } => {
                write!(f, "元素 <{}> 属性格式错误：{}", element, detail)
            }
            Self::MissingRequiredAttribute { element, attribute } => {
                write!(f, "元素 <{}> 缺少必填属性：{}", element, attribute)
            }
            Self::UnsupportedMajorVersion { version } => {
                write!(f, "不支持的 Ableton 主版本号：{}", version)
            }
            Self::InvalidNumericValue { field, raw } => {
                write!(f, "字段 {} 的数值非法：{}", field, raw)
            }
            Self::DuplicateTrackId { track_id } => {
                write!(f, "存在重复的音轨标识：{}", track_id)
            }
            Self::InvalidTrackKind { raw } => {
                write!(f, "未知的音轨类型：{}", raw)
            }
            Self::UnknownTrackId { track_id } => {
                write!(f, "引用的编组音轨不存在：{}", track_id)
            }
            Self::EmptyDeviceName { track_id } => {
                write!(f, "音轨 {} 存在名称为空的设备节点", track_id)
            }
            Self::DuplicateDeviceId {
                track_id,
                device_id,
            } => {
                write!(f, "音轨 {} 存在重复的设备标识：{}", track_id, device_id)
            }
            Self::InvalidParameterRange { field, value } => {
                write!(f, "参数 {} 超出有效范围 [0.0, 1.0]：{}", field, value)
            }
            Self::EmptySamplePath { sample_id } => {
                write!(f, "采样引用 {} 的路径为空", sample_id)
            }
            Self::PathTraversalDetected { path } => {
                write!(f, "采样路径包含非法目录穿越片段：{}", path)
            }
            Self::ControlCharInPath { path } => {
                write!(f, "采样路径包含非法控制字符：{}", path)
            }
            Self::InvalidSampleExtension { path, extension } => {
                write!(f, "采样文件扩展名不受支持（{}）：{}", extension, path)
            }
            Self::SamplePathTooLong {
                path,
                length,
                limit,
            } => {
                write!(
                    f,
                    "采样路径长度超出上限：{} 字节（上限 {} 字节，路径：{}）",
                    length, limit, path
                )
            }
            Self::DuplicateSampleId { sample_id } => {
                write!(f, "存在重复的采样引用标识：{}", sample_id)
            }
            Self::TempoOutOfRange { bpm } => {
                write!(f, "工程速度超出有效范围 [20.0, 999.0] BPM：{}", bpm)
            }
        }
    }
}

impl Error for AlsSchemaError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlsGzipHeader {
    pub flags: u8,
    pub mtime: u32,
    pub xfl: u8,
    pub os: u8,
    pub extra_len: Option<usize>,
    pub original_name: Option<String>,
    pub comment: Option<String>,
    pub has_header_crc: bool,
    pub payload_offset: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AlsCompatibilityTier {
    Legacy,
    Modern,
    Forward,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlsProjectHeader {
    pub major_version: u32,
    pub minor_version: String,
    pub schema_change_count: u32,
    pub creator: String,
    pub revision: Option<String>,
    pub compatibility_tier: AlsCompatibilityTier,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AlsTrackKind {
    AudioTrack,
    MidiTrack,
    ReturnTrack,
    MasterTrack,
    GroupTrack,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AlsDeviceKind {
    Instrument,
    AudioEffect,
    MidiEffect,
    MaxForLive,
    PluginVst2,
    PluginVst3,
    PluginAu,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AlsDeviceNode {
    pub device_id: u64,
    pub name: String,
    pub kind: AlsDeviceKind,
    pub enabled: bool,
    pub wet_dry: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AlsTrackSpec {
    pub track_id: u64,
    pub name: String,
    pub kind: AlsTrackKind,
    pub group_id: Option<u64>,
    pub muted: bool,
    pub soloed: bool,
    pub devices: Vec<AlsDeviceNode>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlsDeviceChainSummary {
    pub total_tracks: usize,
    pub total_devices: usize,
    pub tracks_by_kind: BTreeMap<AlsTrackKind, usize>,
    pub devices_by_kind: BTreeMap<AlsDeviceKind, usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SamplePathKind {
    RelativeToProject,
    AbsoluteUnix,
    AbsoluteWindows,
    AbsoluteUnc,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlsSampleRef {
    pub sample_id: String,
    pub raw_path: String,
    pub is_external: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedSampleRef {
    pub sample_id: String,
    pub normalized_path: String,
    pub kind: SamplePathKind,
    pub extension: String,
    pub is_external: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AlsSampleCollectionReport {
    pub by_id: BTreeMap<String, NormalizedSampleRef>,
    pub external_ids: BTreeSet<String>,
    pub unique_extensions: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AlsProjectSpecReport {
    pub header: AlsProjectHeader,
    pub tempo_bpm: Option<f64>,
    pub tracks: Vec<AlsTrackSpec>,
    pub chain_summary: AlsDeviceChainSummary,
    pub samples: AlsSampleCollectionReport,
}

pub fn default_max_isize_bytes() -> u32 {
    DEFAULT_MAX_ISIZE_BYTES
}

pub fn parse_gzip_header(bytes: &[u8]) -> Result<AlsGzipHeader, AlsSchemaError> {
    if bytes.is_empty() {
        return Err(AlsSchemaError::EmptyPayload);
    }
    if bytes.len() < GZIP_MIN_HEADER_LEN {
        return Err(AlsSchemaError::TruncatedGzipHeader {
            expected: GZIP_MIN_HEADER_LEN,
            actual: bytes.len(),
        });
    }
    if bytes[0] != GZIP_MAGIC_0 || bytes[1] != GZIP_MAGIC_1 {
        return Err(AlsSchemaError::InvalidGzipMagic {
            found: [bytes[0], bytes[1]],
        });
    }
    let method = bytes[2];
    if method != GZIP_METHOD_DEFLATE {
        return Err(AlsSchemaError::UnsupportedCompressionMethod { method });
    }
    let flags = bytes[3];
    let mtime = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    let xfl = bytes[8];
    let os = bytes[9];
    let mut offset = GZIP_MIN_HEADER_LEN;

    let extra_len = if flags & GZIP_FLAG_FEXTRA != 0 {
        if bytes.len() < offset + 2 {
            return Err(AlsSchemaError::TruncatedGzipHeader {
                expected: offset + 2,
                actual: bytes.len(),
            });
        }
        let len = u16::from_le_bytes([bytes[offset], bytes[offset + 1]]) as usize;
        offset += 2;
        if bytes.len() < offset + len {
            return Err(AlsSchemaError::InvalidGzipExtraField {
                declared: len,
                available: bytes.len() - offset,
            });
        }
        offset += len;
        Some(len)
    } else {
        None
    };

    let original_name = if flags & GZIP_FLAG_FNAME != 0 {
        let (text, next_offset) = read_nul_terminated(bytes, offset, "FNAME")?;
        offset = next_offset;
        Some(text)
    } else {
        None
    };

    let comment = if flags & GZIP_FLAG_FCOMMENT != 0 {
        let (text, next_offset) = read_nul_terminated(bytes, offset, "FCOMMENT")?;
        offset = next_offset;
        Some(text)
    } else {
        None
    };

    let has_header_crc = if flags & GZIP_FLAG_FHCRC != 0 {
        if bytes.len() < offset + 2 {
            return Err(AlsSchemaError::TruncatedGzipHeader {
                expected: offset + 2,
                actual: bytes.len(),
            });
        }
        offset += 2;
        true
    } else {
        false
    };

    Ok(AlsGzipHeader {
        flags,
        mtime,
        xfl,
        os,
        extra_len,
        original_name,
        comment,
        has_header_crc,
        payload_offset: offset,
    })
}

pub fn read_gzip_isize(bytes: &[u8]) -> Result<u32, AlsSchemaError> {
    if bytes.is_empty() {
        return Err(AlsSchemaError::EmptyPayload);
    }
    let min_total = GZIP_MIN_HEADER_LEN + GZIP_TRAILER_LEN;
    if bytes.len() < min_total {
        return Err(AlsSchemaError::TruncatedGzipHeader {
            expected: min_total,
            actual: bytes.len(),
        });
    }
    let tail = &bytes[bytes.len() - 4..];
    Ok(u32::from_le_bytes([tail[0], tail[1], tail[2], tail[3]]))
}

pub fn validate_gzip_envelope(
    bytes: &[u8],
    max_isize: u32,
) -> Result<(AlsGzipHeader, u32), AlsSchemaError> {
    let header = parse_gzip_header(bytes)?;
    if bytes.len() < header.payload_offset + GZIP_TRAILER_LEN {
        return Err(AlsSchemaError::TruncatedGzipHeader {
            expected: header.payload_offset + GZIP_TRAILER_LEN,
            actual: bytes.len(),
        });
    }
    let isize_val = read_gzip_isize(bytes)?;
    if isize_val > max_isize {
        return Err(AlsSchemaError::InvalidTrailerSize {
            declared_isize: isize_val,
            max_allowed: max_isize,
        });
    }
    Ok((header, isize_val))
}

fn read_nul_terminated(
    bytes: &[u8],
    start: usize,
    field: &'static str,
) -> Result<(String, usize), AlsSchemaError> {
    let mut cursor = start;
    while cursor < bytes.len() {
        if bytes[cursor] == 0 {
            let text = String::from_utf8_lossy(&bytes[start..cursor]).into_owned();
            return Ok((text, cursor + 1));
        }
        cursor += 1;
    }
    Err(AlsSchemaError::UnterminatedHeaderString { field })
}

pub fn parse_als_project_header(xml: &str) -> Result<AlsProjectHeader, AlsSchemaError> {
    if xml.trim().is_empty() {
        return Err(AlsSchemaError::EmptyXmlPayload);
    }
    let start_tag = find_open_tag(xml, "Ableton").ok_or(AlsSchemaError::MissingRootElement)?;
    let attrs = parse_xml_attributes(start_tag, "Ableton")?;

    let major_raw = require_attr(&attrs, "Ableton", "MajorVersion")?;
    let major_version =
        major_raw
            .parse::<u32>()
            .map_err(|_| AlsSchemaError::InvalidNumericValue {
                field: "MajorVersion".to_string(),
                raw: major_raw.to_string(),
            })?;
    let compatibility_tier = match major_version {
        4 => AlsCompatibilityTier::Legacy,
        5 => AlsCompatibilityTier::Modern,
        6..=9 => AlsCompatibilityTier::Forward,
        _ => {
            return Err(AlsSchemaError::UnsupportedMajorVersion {
                version: major_raw.to_string(),
            });
        }
    };

    let minor_version = require_attr(&attrs, "Ableton", "MinorVersion")?.to_string();
    let schema_raw = require_attr(&attrs, "Ableton", "SchemaChangeCount")?;
    let schema_change_count =
        schema_raw
            .parse::<u32>()
            .map_err(|_| AlsSchemaError::InvalidNumericValue {
                field: "SchemaChangeCount".to_string(),
                raw: schema_raw.to_string(),
            })?;
    let creator = require_attr(&attrs, "Ableton", "Creator")?.to_string();
    let revision = attrs.get("Revision").cloned();

    Ok(AlsProjectHeader {
        major_version,
        minor_version,
        schema_change_count,
        creator,
        revision,
        compatibility_tier,
    })
}

pub fn validate_tempo_bpm(bpm: f64) -> Result<f64, AlsSchemaError> {
    if !bpm.is_finite() || bpm < MIN_TEMPO_BPM || bpm > MAX_TEMPO_BPM {
        return Err(AlsSchemaError::TempoOutOfRange { bpm });
    }
    Ok(bpm)
}

pub fn parse_track_kind(raw: &str) -> Result<AlsTrackKind, AlsSchemaError> {
    match raw {
        "AudioTrack" => Ok(AlsTrackKind::AudioTrack),
        "MidiTrack" => Ok(AlsTrackKind::MidiTrack),
        "ReturnTrack" => Ok(AlsTrackKind::ReturnTrack),
        "MasterTrack" => Ok(AlsTrackKind::MasterTrack),
        "GroupTrack" => Ok(AlsTrackKind::GroupTrack),
        _ => Err(AlsSchemaError::InvalidTrackKind {
            raw: raw.to_string(),
        }),
    }
}

pub fn validate_track_device_chains(
    tracks: &[AlsTrackSpec],
) -> Result<AlsDeviceChainSummary, AlsSchemaError> {
    let mut seen_tracks = BTreeSet::new();
    let mut group_tracks = BTreeSet::new();
    let mut tracks_by_kind = BTreeMap::new();
    let mut devices_by_kind = BTreeMap::new();
    let mut total_devices = 0usize;

    for track in tracks {
        if !seen_tracks.insert(track.track_id) {
            return Err(AlsSchemaError::DuplicateTrackId {
                track_id: track.track_id,
            });
        }
        if track.kind == AlsTrackKind::GroupTrack {
            group_tracks.insert(track.track_id);
        }
        let kind_count = tracks_by_kind.entry(track.kind).or_insert(0usize);
        *kind_count += 1;

        let mut seen_devices = BTreeSet::new();
        for device in &track.devices {
            if device.name.trim().is_empty() {
                return Err(AlsSchemaError::EmptyDeviceName {
                    track_id: track.track_id,
                });
            }
            if !seen_devices.insert(device.device_id) {
                return Err(AlsSchemaError::DuplicateDeviceId {
                    track_id: track.track_id,
                    device_id: device.device_id,
                });
            }
            if !device.wet_dry.is_finite() || device.wet_dry < 0.0 || device.wet_dry > 1.0 {
                return Err(AlsSchemaError::InvalidParameterRange {
                    field: format!(
                        "track[{}].device[{}].wet_dry",
                        track.track_id, device.device_id
                    ),
                    value: device.wet_dry,
                });
            }
            let dev_count = devices_by_kind.entry(device.kind).or_insert(0usize);
            *dev_count += 1;
            total_devices += 1;
        }
    }

    for track in tracks {
        if let Some(group_id) = track.group_id
            && !group_tracks.contains(&group_id)
        {
            return Err(AlsSchemaError::UnknownTrackId { track_id: group_id });
        }
    }

    Ok(AlsDeviceChainSummary {
        total_tracks: tracks.len(),
        total_devices,
        tracks_by_kind,
        devices_by_kind,
    })
}

pub fn parse_and_validate_sample_ref(
    sample: &AlsSampleRef,
) -> Result<NormalizedSampleRef, AlsSchemaError> {
    let trimmed = sample.raw_path.trim();
    if trimmed.is_empty() {
        return Err(AlsSchemaError::EmptySamplePath {
            sample_id: sample.sample_id.clone(),
        });
    }
    if trimmed.len() > MAX_SAMPLE_PATH_LEN {
        return Err(AlsSchemaError::SamplePathTooLong {
            path: trimmed.to_string(),
            length: trimmed.len(),
            limit: MAX_SAMPLE_PATH_LEN,
        });
    }
    if trimmed.chars().any(|ch| ch.is_control()) {
        return Err(AlsSchemaError::ControlCharInPath {
            path: trimmed.to_string(),
        });
    }

    let kind = classify_sample_path(trimmed);
    let unified = trimmed.replace('\\', "/");
    let parts = split_and_check_segments(&unified, trimmed)?;
    let normalized_path = rebuild_normalized_path(kind, &unified, &parts);

    let extension = extract_extension(&normalized_path);
    if !is_supported_sample_extension(&extension) {
        return Err(AlsSchemaError::InvalidSampleExtension {
            path: normalized_path,
            extension,
        });
    }

    Ok(NormalizedSampleRef {
        sample_id: sample.sample_id.clone(),
        normalized_path,
        kind,
        extension,
        is_external: sample.is_external,
    })
}

pub fn collect_sample_references(
    samples: &[AlsSampleRef],
) -> Result<AlsSampleCollectionReport, AlsSchemaError> {
    let mut by_id = BTreeMap::new();
    let mut external_ids = BTreeSet::new();
    let mut unique_extensions = BTreeSet::new();

    for sample in samples {
        if by_id.contains_key(&sample.sample_id) {
            return Err(AlsSchemaError::DuplicateSampleId {
                sample_id: sample.sample_id.clone(),
            });
        }
        let normalized = parse_and_validate_sample_ref(sample)?;
        if normalized.is_external {
            external_ids.insert(normalized.sample_id.clone());
        }
        unique_extensions.insert(normalized.extension.clone());
        by_id.insert(normalized.sample_id.clone(), normalized);
    }

    Ok(AlsSampleCollectionReport {
        by_id,
        external_ids,
        unique_extensions,
    })
}

pub fn validate_als_xml(xml: &str) -> Result<AlsProjectSpecReport, AlsSchemaError> {
    let header = parse_als_project_header(xml)?;
    let tempo_bpm = extract_tempo_bpm(xml)?;
    let tracks = extract_tracks_from_xml(xml)?;
    let chain_summary = validate_track_device_chains(&tracks)?;
    let sample_refs = extract_sample_refs_from_xml(xml)?;
    let samples = collect_sample_references(&sample_refs)?;

    Ok(AlsProjectSpecReport {
        header,
        tempo_bpm,
        tracks,
        chain_summary,
        samples,
    })
}

fn classify_sample_path(path: &str) -> SamplePathKind {
    if path.starts_with("\\\\") || path.starts_with("//") {
        return SamplePathKind::AbsoluteUnc;
    }
    let bytes = path.as_bytes();
    if bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'\\' || bytes[2] == b'/')
    {
        return SamplePathKind::AbsoluteWindows;
    }
    if path.starts_with('/') {
        return SamplePathKind::AbsoluteUnix;
    }
    SamplePathKind::RelativeToProject
}

fn split_and_check_segments<'a>(
    unified: &'a str,
    raw_path: &str,
) -> Result<Vec<&'a str>, AlsSchemaError> {
    let mut parts = Vec::new();
    for seg in unified.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            return Err(AlsSchemaError::PathTraversalDetected {
                path: raw_path.to_string(),
            });
        }
        parts.push(seg);
    }
    Ok(parts)
}

fn rebuild_normalized_path(kind: SamplePathKind, unified: &str, parts: &[&str]) -> String {
    match kind {
        SamplePathKind::AbsoluteUnc => format!("//{}", parts.join("/")),
        SamplePathKind::AbsoluteUnix => format!("/{}", parts.join("/")),
        SamplePathKind::AbsoluteWindows => {
            if let Some(prefix) = unified.get(0..2) {
                if parts.len() > 1 {
                    format!("{}/{}", prefix, parts[1..].join("/"))
                } else {
                    format!("{}/", prefix)
                }
            } else {
                parts.join("/")
            }
        }
        SamplePathKind::RelativeToProject => parts.join("/"),
    }
}

fn extract_extension(path: &str) -> String {
    let filename = path.rsplit('/').next().unwrap_or(path);
    match filename.rsplit_once('.') {
        Some((_, ext)) if !ext.is_empty() => ext.to_ascii_lowercase(),
        _ => String::new(),
    }
}

fn is_supported_sample_extension(ext: &str) -> bool {
    matches!(
        ext,
        "wav" | "aif" | "aiff" | "flac" | "mp3" | "ogg" | "m4a" | "alp" | "asd"
    )
}

fn find_open_tag<'a>(xml: &'a str, tag_name: &str) -> Option<&'a str> {
    let needle = format!("<{}", tag_name);
    let mut search_from = 0usize;
    while let Some(rel) = xml[search_from..].find(&needle) {
        let start = search_from + rel;
        let after = start + needle.len();
        let next_char = xml[after..].chars().next()?;
        if next_char.is_ascii_whitespace() || next_char == '>' || next_char == '/' {
            let end_rel = xml[after..].find('>')?;
            return Some(&xml[after..after + end_rel]);
        }
        search_from = after;
    }
    None
}

fn parse_xml_attributes(
    raw_attrs: &str,
    element: &str,
) -> Result<BTreeMap<String, String>, AlsSchemaError> {
    let mut map = BTreeMap::new();
    let trimmed = raw_attrs.trim().trim_end_matches('/').trim();
    let mut chars = trimmed.char_indices().peekable();

    while let Some(&(idx, ch)) = chars.peek() {
        if ch.is_ascii_whitespace() {
            chars.next();
            continue;
        }
        let name_start = idx;
        while let Some(&(_, c)) = chars.peek() {
            if c == '=' || c.is_ascii_whitespace() {
                break;
            }
            chars.next();
        }
        let name_end = chars.peek().map(|&(i, _)| i).unwrap_or(trimmed.len());
        let name = trimmed[name_start..name_end].trim();
        if name.is_empty() {
            return Err(AlsSchemaError::MalformedAttribute {
                element: element.to_string(),
                detail: "属性名为空".to_string(),
            });
        }
        while let Some(&(_, c)) = chars.peek() {
            if c.is_ascii_whitespace() {
                chars.next();
            } else {
                break;
            }
        }
        match chars.next() {
            Some((_, '=')) => {}
            _ => {
                return Err(AlsSchemaError::MalformedAttribute {
                    element: element.to_string(),
                    detail: format!("属性 {} 缺少等号", name),
                });
            }
        }
        while let Some(&(_, c)) = chars.peek() {
            if c.is_ascii_whitespace() {
                chars.next();
            } else {
                break;
            }
        }
        let quote = match chars.next() {
            Some((_, q @ ('"' | '\''))) => q,
            _ => {
                return Err(AlsSchemaError::MalformedAttribute {
                    element: element.to_string(),
                    detail: format!("属性 {} 缺少引号包裹", name),
                });
            }
        };
        let val_start = chars.peek().map(|&(i, _)| i).unwrap_or(trimmed.len());
        let mut val_end = None;
        for (i, c) in chars.by_ref() {
            if c == quote {
                val_end = Some(i);
                break;
            }
        }
        let end = val_end.ok_or_else(|| AlsSchemaError::MalformedAttribute {
            element: element.to_string(),
            detail: format!("属性 {} 引号未闭合", name),
        })?;
        map.insert(name.to_string(), unescape_xml(&trimmed[val_start..end]));
    }
    Ok(map)
}

fn require_attr<'a>(
    attrs: &'a BTreeMap<String, String>,
    element: &str,
    name: &str,
) -> Result<&'a str, AlsSchemaError> {
    attrs
        .get(name)
        .map(String::as_str)
        .ok_or_else(|| AlsSchemaError::MissingRequiredAttribute {
            element: element.to_string(),
            attribute: name.to_string(),
        })
}

fn unescape_xml(input: &str) -> String {
    input
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

fn extract_tempo_bpm(xml: &str) -> Result<Option<f64>, AlsSchemaError> {
    let Some(pos) = xml.find("<Tempo>") else {
        return Ok(None);
    };
    let slice = &xml[pos..];
    let Some(end_pos) = slice.find("</Tempo>") else {
        return Ok(None);
    };
    let block = &slice[..end_pos];
    let Some(manual_attrs) = find_open_tag(block, "Manual") else {
        return Ok(None);
    };
    let attrs = parse_xml_attributes(manual_attrs, "Manual")?;
    let Some(raw) = attrs.get("Value") else {
        return Ok(None);
    };
    let parsed = raw
        .parse::<f64>()
        .map_err(|_| AlsSchemaError::InvalidNumericValue {
            field: "Tempo.Manual.Value".to_string(),
            raw: raw.clone(),
        })?;
    Ok(Some(validate_tempo_bpm(parsed)?))
}

fn extract_tracks_from_xml(xml: &str) -> Result<Vec<AlsTrackSpec>, AlsSchemaError> {
    let track_tags = [
        ("AudioTrack", AlsTrackKind::AudioTrack),
        ("MidiTrack", AlsTrackKind::MidiTrack),
        ("ReturnTrack", AlsTrackKind::ReturnTrack),
        ("GroupTrack", AlsTrackKind::GroupTrack),
    ];
    let mut tracks = Vec::new();
    for (tag, kind) in track_tags {
        let needle = format!("<{}", tag);
        let mut cursor = 0usize;
        while let Some(rel) = xml[cursor..].find(&needle) {
            let start = cursor + rel;
            let after = start + needle.len();
            let Some(next_ch) = xml[after..].chars().next() else {
                break;
            };
            if !next_ch.is_ascii_whitespace() && next_ch != '>' && next_ch != '/' {
                cursor = after;
                continue;
            }
            let Some(end_rel) = xml[after..].find('>') else {
                break;
            };
            let attrs = parse_xml_attributes(&xml[after..after + end_rel], tag)?;
            let id_raw = require_attr(&attrs, tag, "Id")?;
            let track_id =
                id_raw
                    .parse::<u64>()
                    .map_err(|_| AlsSchemaError::InvalidNumericValue {
                        field: format!("{}.Id", tag),
                        raw: id_raw.to_string(),
                    })?;
            let name = attrs
                .get("Name")
                .cloned()
                .unwrap_or_else(|| format!("{} {}", tag, track_id));
            let group_id =
                match attrs.get("GroupId") {
                    Some(raw) if !raw.is_empty() => Some(raw.parse::<u64>().map_err(|_| {
                        AlsSchemaError::InvalidNumericValue {
                            field: format!("{}.GroupId", tag),
                            raw: raw.clone(),
                        }
                    })?),
                    _ => None,
                };
            tracks.push(AlsTrackSpec {
                track_id,
                name,
                kind,
                group_id,
                muted: false,
                soloed: false,
                devices: Vec::new(),
            });
            cursor = after + end_rel + 1;
        }
    }
    Ok(tracks)
}

fn extract_sample_refs_from_xml(xml: &str) -> Result<Vec<AlsSampleRef>, AlsSchemaError> {
    let mut results = Vec::new();
    let mut cursor = 0usize;
    let mut auto_idx = 0usize;
    while let Some(rel) = xml[cursor..].find("<FileRef") {
        let start = cursor + rel;
        let Some(end_rel) = xml[start..].find("</FileRef>") else {
            break;
        };
        let block = &xml[start..start + end_rel];
        auto_idx += 1;
        let rel_path = find_open_tag(block, "RelativePath")
            .map(|a| parse_xml_attributes(a, "RelativePath"))
            .transpose()?
            .and_then(|m| m.get("Value").cloned())
            .filter(|s| !s.is_empty());
        let abs_path = find_open_tag(block, "Path")
            .map(|a| parse_xml_attributes(a, "Path"))
            .transpose()?
            .and_then(|m| m.get("Value").cloned())
            .filter(|s| !s.is_empty());
        if let Some(raw_path) = rel_path.clone().or(abs_path) {
            results.push(AlsSampleRef {
                sample_id: format!("sample-{}", auto_idx),
                raw_path,
                is_external: rel_path.is_none(),
            });
        }
        cursor = start + end_rel + "</FileRef>".len();
    }
    Ok(results)
}

#[cfg(test)]
mod tests;
