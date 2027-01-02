use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const STUDIOONE_MAX_ENTRIES: usize = 65_536;
const STUDIOONE_MAX_PATH_BYTES: usize = 512;
const STUDIOONE_MAX_TOTAL_UNCOMPRESSED_BYTES: u64 = 16 * 1024 * 1024 * 1024;
const STUDIOONE_MAX_ENTRY_UNCOMPRESSED_BYTES: u64 = 4 * 1024 * 1024 * 1024;
const STUDIOONE_MAX_COMPRESSION_RATIO: u64 = 100;
const STUDIOONE_MANIFEST_PATH: &str = "metainfo.xml";
const STUDIOONE_SONG_XML_PATH: &str = "Song/song.xml";
const STUDIOONE_MEDIA_POOL_PREFIX: &str = "Media/";
const STUDIOONE_MAX_SEND_GAIN_DB: f64 = 12.0;
const STUDIOONE_MIN_SEND_GAIN_DB: f64 = -144.0;
const STUDIOONE_MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const STUDIOONE_MAX_SAMPLE_RATE_HZ: u32 = 384_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StudioOneZipCompression {
    Stored,
    Deflated,
    Unsupported(u16),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StudioOneEntryKind {
    Manifest,
    SongXml,
    MediaAudio,
    MediaCache,
    Preset,
    Automation,
    History,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StudioOneTrackKind {
    Audio,
    Instrument,
    Bus,
    Vca,
    FxChannel,
    Automation,
    Folder,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StudioOneMediaFormat {
    Wav,
    Flac,
    Aiff,
    Ogg,
    Mp3,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StudioOneSeverity {
    Error,
    Warning,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StudioOneValidationCode {
    EmptyArchive,
    MissingManifest,
    MissingSongXml,
    TooManyEntries,
    DuplicateEntryPath,
    InvalidArchivePath,
    PathTraversalDetected,
    AbsolutePathForbidden,
    BackslashSeparatorForbidden,
    ControlCharacterInPath,
    PathTooLong,
    ArchiveSizeLimitExceeded,
    EntrySizeLimitExceeded,
    CompressionRatioExceeded,
    UnsupportedCompression,
    InvalidXmlVersion,
    InvalidSampleRate,
    InvalidTempoBpm,
    DuplicateTrackId,
    MissingTrackName,
    MissingParentFolder,
    ParentIsNotFolder,
    FolderCycleDetected,
    MissingOutputTarget,
    DuplicateClipId,
    MissingClipTrackRef,
    MissingMediaClipRef,
    InvalidClipTimeRange,
    DuplicateMediaPoolId,
    MediaPathOutsidePool,
    MediaEntryMissingInArchive,
    MediaFormatUnsupported,
    MediaFileSizeZero,
    OrphanMediaArchiveEntry,
    DuplicateSendTarget,
    MissingSendSource,
    MissingSendTarget,
    SendTargetNotRoutable,
    InvalidSendLevel,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StudioOneZipEntry {
    pub path: String,
    pub compression: StudioOneZipCompression,
    pub compressed_bytes: u64,
    pub uncompressed_bytes: u64,
    pub crc32: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StudioOneTrackRef {
    pub id: String,
    pub name: String,
    pub kind: StudioOneTrackKind,
    pub parent_folder_id: Option<String>,
    pub output_target_id: Option<String>,
    pub muted: bool,
    pub solo: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StudioOneSendRef {
    pub source_track_id: String,
    pub target_bus_id: String,
    pub gain_db: f64,
    pub pre_fader: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StudioOneClipRef {
    pub id: String,
    pub track_id: String,
    pub media_id: Option<String>,
    pub start_samples: u64,
    pub length_samples: u64,
    pub offset_samples: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StudioOneMediaPoolItem {
    pub id: String,
    pub relative_path: String,
    pub format: StudioOneMediaFormat,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub byte_len: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StudioOneSongXml {
    pub xml_version: String,
    pub song_title: String,
    pub sample_rate_hz: u32,
    pub tempo_bpm: f64,
    pub tracks: Vec<StudioOneTrackRef>,
    pub sends: Vec<StudioOneSendRef>,
    pub clips: Vec<StudioOneClipRef>,
    pub media_pool: Vec<StudioOneMediaPoolItem>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StudioOneSongArchive {
    pub entries: Vec<StudioOneZipEntry>,
    pub song: StudioOneSongXml,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StudioOneValidationIssue {
    pub code: StudioOneValidationCode,
    pub severity: StudioOneSeverity,
    pub subject: String,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StudioOneValidationLimits {
    pub max_entries: usize,
    pub max_path_bytes: usize,
    pub max_total_uncompressed_bytes: u64,
    pub max_entry_uncompressed_bytes: u64,
    pub max_compression_ratio: u64,
    pub require_manifest: bool,
    pub require_media_in_archive: bool,
    pub warn_orphan_media: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StudioOneValidationReport {
    pub valid: bool,
    pub total_entries: usize,
    pub total_uncompressed_bytes: u64,
    pub total_compressed_bytes: u64,
    pub entry_kind_counts: BTreeMap<StudioOneEntryKind, usize>,
    pub media_format_counts: BTreeMap<StudioOneMediaFormat, usize>,
    pub resolved_media_paths: BTreeSet<String>,
    pub orphan_media_paths: BTreeSet<String>,
    pub issues: Vec<StudioOneValidationIssue>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StudioOneArchiveError {
    pub code: StudioOneValidationCode,
    pub message: String,
}

impl fmt::Display for StudioOneArchiveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for StudioOneArchiveError {}

pub fn default_limits() -> StudioOneValidationLimits {
    StudioOneValidationLimits {
        max_entries: STUDIOONE_MAX_ENTRIES,
        max_path_bytes: STUDIOONE_MAX_PATH_BYTES,
        max_total_uncompressed_bytes: STUDIOONE_MAX_TOTAL_UNCOMPRESSED_BYTES,
        max_entry_uncompressed_bytes: STUDIOONE_MAX_ENTRY_UNCOMPRESSED_BYTES,
        max_compression_ratio: STUDIOONE_MAX_COMPRESSION_RATIO,
        require_manifest: true,
        require_media_in_archive: true,
        warn_orphan_media: true,
    }
}

pub fn classify_entry_kind(path: &str) -> StudioOneEntryKind {
    if path == STUDIOONE_MANIFEST_PATH {
        StudioOneEntryKind::Manifest
    } else if path == STUDIOONE_SONG_XML_PATH {
        StudioOneEntryKind::SongXml
    } else if path.starts_with(STUDIOONE_MEDIA_POOL_PREFIX) {
        if path.ends_with(".peak") || path.ends_with(".cache") {
            StudioOneEntryKind::MediaCache
        } else {
            StudioOneEntryKind::MediaAudio
        }
    } else if path.starts_with("Presets/") {
        StudioOneEntryKind::Preset
    } else if path.starts_with("Automation/") {
        StudioOneEntryKind::Automation
    } else if path.starts_with("History/") {
        StudioOneEntryKind::History
    } else {
        StudioOneEntryKind::Other
    }
}

pub fn detect_media_format(path: &str) -> StudioOneMediaFormat {
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".wav") {
        StudioOneMediaFormat::Wav
    } else if lower.ends_with(".flac") {
        StudioOneMediaFormat::Flac
    } else if lower.ends_with(".aif") || lower.ends_with(".aiff") {
        StudioOneMediaFormat::Aiff
    } else if lower.ends_with(".ogg") {
        StudioOneMediaFormat::Ogg
    } else if lower.ends_with(".mp3") {
        StudioOneMediaFormat::Mp3
    } else {
        StudioOneMediaFormat::Unknown
    }
}

pub fn validate_archive_entry_path(
    path: &str,
    max_path_bytes: usize,
) -> Result<(), StudioOneArchiveError> {
    if path.is_empty() {
        return Err(StudioOneArchiveError {
            code: StudioOneValidationCode::InvalidArchivePath,
            message: "归档条目路径不能为空".to_string(),
        });
    }
    if path.len() > max_path_bytes {
        return Err(StudioOneArchiveError {
            code: StudioOneValidationCode::PathTooLong,
            message: format!("归档条目路径长度超过上限 {} 字节：{}", max_path_bytes, path),
        });
    }
    if path.bytes().any(|b| b < 0x20 || b == 0x7f) {
        return Err(StudioOneArchiveError {
            code: StudioOneValidationCode::ControlCharacterInPath,
            message: format!("归档条目路径包含非法控制字符：{}", path),
        });
    }
    if path.contains('\\') {
        return Err(StudioOneArchiveError {
            code: StudioOneValidationCode::BackslashSeparatorForbidden,
            message: format!("归档条目路径禁止使用反斜杠分隔符：{}", path),
        });
    }
    if path.starts_with('/') || is_windows_drive_path(path) {
        return Err(StudioOneArchiveError {
            code: StudioOneValidationCode::AbsolutePathForbidden,
            message: format!("归档条目路径禁止使用绝对路径：{}", path),
        });
    }
    if path.ends_with('/') {
        return Err(StudioOneArchiveError {
            code: StudioOneValidationCode::InvalidArchivePath,
            message: format!("归档条目路径不得以斜杠结尾：{}", path),
        });
    }
    for segment in path.split('/') {
        if segment.is_empty() || segment == "." {
            return Err(StudioOneArchiveError {
                code: StudioOneValidationCode::InvalidArchivePath,
                message: format!("归档条目路径包含空段或当前目录段：{}", path),
            });
        }
        if segment == ".." {
            return Err(StudioOneArchiveError {
                code: StudioOneValidationCode::PathTraversalDetected,
                message: format!("归档条目路径检测到目录穿越段：{}", path),
            });
        }
    }
    Ok(())
}

pub fn normalize_media_relative_path(raw: &str) -> Result<String, StudioOneArchiveError> {
    if raw.is_empty() {
        return Err(StudioOneArchiveError {
            code: StudioOneValidationCode::MediaPathOutsidePool,
            message: "媒体池相对路径不能为空".to_string(),
        });
    }
    if raw.bytes().any(|b| b < 0x20 || b == 0x7f) {
        return Err(StudioOneArchiveError {
            code: StudioOneValidationCode::ControlCharacterInPath,
            message: format!("媒体池相对路径包含非法控制字符：{}", raw),
        });
    }
    if raw.contains('\\') {
        return Err(StudioOneArchiveError {
            code: StudioOneValidationCode::BackslashSeparatorForbidden,
            message: format!("媒体池相对路径禁止使用反斜杠：{}", raw),
        });
    }
    if raw.starts_with('/') || is_windows_drive_path(raw) {
        return Err(StudioOneArchiveError {
            code: StudioOneValidationCode::AbsolutePathForbidden,
            message: format!("媒体池路径禁止使用绝对路径：{}", raw),
        });
    }
    let trimmed = raw.strip_prefix("./").unwrap_or(raw);
    let mut parts: Vec<&str> = Vec::new();
    for segment in trimmed.split('/') {
        if segment.is_empty() || segment == "." {
            return Err(StudioOneArchiveError {
                code: StudioOneValidationCode::InvalidArchivePath,
                message: format!("媒体池相对路径包含空段或冗余段：{}", raw),
            });
        }
        if segment == ".." {
            return Err(StudioOneArchiveError {
                code: StudioOneValidationCode::PathTraversalDetected,
                message: format!("媒体池相对路径检测到越界穿越：{}", raw),
            });
        }
        parts.push(segment);
    }
    if parts.is_empty() || parts[0] != "Media" || parts.len() < 2 {
        return Err(StudioOneArchiveError {
            code: StudioOneValidationCode::MediaPathOutsidePool,
            message: format!("媒体池相对路径必须位于 Media/ 目录下：{}", raw),
        });
    }
    Ok(parts.join("/"))
}

pub fn validate_studioone_archive(
    archive: &StudioOneSongArchive,
    limits: &StudioOneValidationLimits,
) -> StudioOneValidationReport {
    let mut issues: Vec<StudioOneValidationIssue> = Vec::new();
    let mut entry_paths: BTreeSet<String> = BTreeSet::new();
    let mut entry_kind_counts: BTreeMap<StudioOneEntryKind, usize> = BTreeMap::new();
    let mut media_format_counts: BTreeMap<StudioOneMediaFormat, usize> = BTreeMap::new();
    let mut resolved_media_paths: BTreeSet<String> = BTreeSet::new();
    let mut archive_media_paths: BTreeSet<String> = BTreeSet::new();
    let mut total_uncompressed_bytes: u64 = 0;
    let mut total_compressed_bytes: u64 = 0;

    if archive.entries.is_empty() {
        push_error(
            &mut issues,
            StudioOneValidationCode::EmptyArchive,
            "archive",
            "Studio One 工程归档不包含任何条目".to_string(),
        );
    }

    if archive.entries.len() > limits.max_entries {
        push_error(
            &mut issues,
            StudioOneValidationCode::TooManyEntries,
            "archive",
            format!(
                "归档条目数量 {} 超过上限 {}",
                archive.entries.len(),
                limits.max_entries
            ),
        );
    }

    for entry in &archive.entries {
        if let Err(err) = validate_archive_entry_path(&entry.path, limits.max_path_bytes) {
            push_error(&mut issues, err.code, &entry.path, err.message);
            continue;
        }
        if !entry_paths.insert(entry.path.clone()) {
            push_error(
                &mut issues,
                StudioOneValidationCode::DuplicateEntryPath,
                &entry.path,
                format!("归档中存在重复条目路径：{}", entry.path),
            );
            continue;
        }

        if let StudioOneZipCompression::Unsupported(method) = entry.compression {
            push_error(
                &mut issues,
                StudioOneValidationCode::UnsupportedCompression,
                &entry.path,
                format!("条目 {} 使用了不支持的压缩方法：{}", entry.path, method),
            );
        }

        if entry.uncompressed_bytes > limits.max_entry_uncompressed_bytes {
            push_error(
                &mut issues,
                StudioOneValidationCode::EntrySizeLimitExceeded,
                &entry.path,
                format!(
                    "条目 {} 解压体积 {} 超过单文件上限 {}",
                    entry.path, entry.uncompressed_bytes, limits.max_entry_uncompressed_bytes
                ),
            );
        }

        if entry.compressed_bytes > 0 {
            let ratio = entry.uncompressed_bytes / entry.compressed_bytes;
            if ratio > limits.max_compression_ratio {
                push_error(
                    &mut issues,
                    StudioOneValidationCode::CompressionRatioExceeded,
                    &entry.path,
                    format!(
                        "条目 {} 压缩比 {} 超过安全上限 {}",
                        entry.path, ratio, limits.max_compression_ratio
                    ),
                );
            }
        }

        total_uncompressed_bytes =
            total_uncompressed_bytes.saturating_add(entry.uncompressed_bytes);
        total_compressed_bytes = total_compressed_bytes.saturating_add(entry.compressed_bytes);

        let kind = classify_entry_kind(&entry.path);
        *entry_kind_counts.entry(kind).or_insert(0) += 1;
        if kind == StudioOneEntryKind::MediaAudio {
            archive_media_paths.insert(entry.path.clone());
        }
    }

    if total_uncompressed_bytes > limits.max_total_uncompressed_bytes {
        push_error(
            &mut issues,
            StudioOneValidationCode::ArchiveSizeLimitExceeded,
            "archive",
            format!(
                "归档解压总体积 {} 超过上限 {}",
                total_uncompressed_bytes, limits.max_total_uncompressed_bytes
            ),
        );
    }

    if limits.require_manifest && !entry_paths.contains(STUDIOONE_MANIFEST_PATH) {
        push_error(
            &mut issues,
            StudioOneValidationCode::MissingManifest,
            STUDIOONE_MANIFEST_PATH,
            "归档缺少必需的 metainfo.xml 清单文件".to_string(),
        );
    }

    if !entry_paths.contains(STUDIOONE_SONG_XML_PATH) {
        push_error(
            &mut issues,
            StudioOneValidationCode::MissingSongXml,
            STUDIOONE_SONG_XML_PATH,
            "归档缺少必需的 Song/song.xml 主工程描述文件".to_string(),
        );
    }

    validate_song_xml_header(&archive.song, &mut issues);

    let track_map = validate_tracks(&archive.song.tracks, &mut issues);
    validate_folder_cycles(&track_map, &mut issues);
    validate_sends(&archive.song.sends, &track_map, &mut issues);

    let media_ids = validate_media_pool(
        &archive.song.media_pool,
        &entry_paths,
        limits.require_media_in_archive,
        &mut media_format_counts,
        &mut resolved_media_paths,
        &mut issues,
    );

    validate_clips(&archive.song.clips, &track_map, &media_ids, &mut issues);

    let orphan_media_paths: BTreeSet<String> = archive_media_paths
        .difference(&resolved_media_paths)
        .cloned()
        .collect();

    if limits.warn_orphan_media {
        for orphan in &orphan_media_paths {
            issues.push(StudioOneValidationIssue {
                code: StudioOneValidationCode::OrphanMediaArchiveEntry,
                severity: StudioOneSeverity::Warning,
                subject: orphan.clone(),
                message: format!("归档中存在未被媒体池引用的孤立音频文件：{}", orphan),
            });
        }
    }

    let valid = !issues
        .iter()
        .any(|issue| issue.severity == StudioOneSeverity::Error);

    StudioOneValidationReport {
        valid,
        total_entries: archive.entries.len(),
        total_uncompressed_bytes,
        total_compressed_bytes,
        entry_kind_counts,
        media_format_counts,
        resolved_media_paths,
        orphan_media_paths,
        issues,
    }
}

pub fn validate_studioone_archive_strict(
    archive: &StudioOneSongArchive,
) -> Result<StudioOneValidationReport, Vec<StudioOneValidationIssue>> {
    let limits = default_limits();
    let report = validate_studioone_archive(archive, &limits);
    if report.valid {
        Ok(report)
    } else {
        Err(report.issues)
    }
}

fn is_windows_drive_path(path: &str) -> bool {
    let bytes = path.as_bytes();
    bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

fn push_error(
    issues: &mut Vec<StudioOneValidationIssue>,
    code: StudioOneValidationCode,
    subject: &str,
    message: String,
) {
    issues.push(StudioOneValidationIssue {
        code,
        severity: StudioOneSeverity::Error,
        subject: subject.to_string(),
        message,
    });
}

fn validate_song_xml_header(song: &StudioOneSongXml, issues: &mut Vec<StudioOneValidationIssue>) {
    if song.xml_version.trim() != "1.0" {
        push_error(
            issues,
            StudioOneValidationCode::InvalidXmlVersion,
            STUDIOONE_SONG_XML_PATH,
            format!("Song/song.xml 版本号非法：{}", song.xml_version),
        );
    }
    if song.sample_rate_hz < STUDIOONE_MIN_SAMPLE_RATE_HZ
        || song.sample_rate_hz > STUDIOONE_MAX_SAMPLE_RATE_HZ
    {
        push_error(
            issues,
            StudioOneValidationCode::InvalidSampleRate,
            STUDIOONE_SONG_XML_PATH,
            format!("工程采样率 {} Hz 超出允许范围", song.sample_rate_hz),
        );
    }
    if !song.tempo_bpm.is_finite() || song.tempo_bpm <= 0.0 || song.tempo_bpm > 999.0 {
        push_error(
            issues,
            StudioOneValidationCode::InvalidTempoBpm,
            STUDIOONE_SONG_XML_PATH,
            format!("工程速度 {} BPM 非法", song.tempo_bpm),
        );
    }
}

fn validate_tracks<'a>(
    tracks: &'a [StudioOneTrackRef],
    issues: &mut Vec<StudioOneValidationIssue>,
) -> BTreeMap<&'a str, &'a StudioOneTrackRef> {
    let mut track_map: BTreeMap<&'a str, &'a StudioOneTrackRef> = BTreeMap::new();
    for track in tracks {
        if track.name.trim().is_empty() {
            push_error(
                issues,
                StudioOneValidationCode::MissingTrackName,
                &track.id,
                format!("轨道 {} 缺少有效名称", track.id),
            );
        }
        if track_map.contains_key(track.id.as_str()) {
            push_error(
                issues,
                StudioOneValidationCode::DuplicateTrackId,
                &track.id,
                format!("Song/song.xml 存在重复轨道标识：{}", track.id),
            );
            continue;
        }
        track_map.insert(track.id.as_str(), track);
    }

    for track in tracks {
        if let Some(parent_id) = &track.parent_folder_id {
            match track_map.get(parent_id.as_str()) {
                None => {
                    push_error(
                        issues,
                        StudioOneValidationCode::MissingParentFolder,
                        &track.id,
                        format!("轨道 {} 引用的父文件夹轨道不存在：{}", track.id, parent_id),
                    );
                }
                Some(parent) => {
                    if parent.kind != StudioOneTrackKind::Folder {
                        push_error(
                            issues,
                            StudioOneValidationCode::ParentIsNotFolder,
                            &track.id,
                            format!("轨道 {} 的父引用 {} 不是文件夹轨道", track.id, parent_id),
                        );
                    }
                }
            }
        }
        if let Some(output_id) = &track.output_target_id
            && !track_map.contains_key(output_id.as_str())
        {
            push_error(
                issues,
                StudioOneValidationCode::MissingOutputTarget,
                &track.id,
                format!("轨道 {} 引用的输出目标不存在：{}", track.id, output_id),
            );
        }
    }

    track_map
}

fn validate_folder_cycles(
    track_map: &BTreeMap<&str, &StudioOneTrackRef>,
    issues: &mut Vec<StudioOneValidationIssue>,
) {
    let mut reported: BTreeSet<String> = BTreeSet::new();
    for (&track_id, &track) in track_map {
        let mut visited: BTreeSet<&str> = BTreeSet::new();
        visited.insert(track_id);
        let mut current = track.parent_folder_id.as_deref();
        while let Some(parent_id) = current {
            if !visited.insert(parent_id) {
                if reported.insert(track_id.to_string()) {
                    push_error(
                        issues,
                        StudioOneValidationCode::FolderCycleDetected,
                        track_id,
                        format!("轨道文件夹层级检测到循环引用：{}", track_id),
                    );
                }
                break;
            }
            current = track_map
                .get(parent_id)
                .and_then(|parent| parent.parent_folder_id.as_deref());
        }
    }
}

fn validate_sends(
    sends: &[StudioOneSendRef],
    track_map: &BTreeMap<&str, &StudioOneTrackRef>,
    issues: &mut Vec<StudioOneValidationIssue>,
) {
    let mut seen_pairs: BTreeSet<(&str, &str)> = BTreeSet::new();
    for send in sends {
        if !track_map.contains_key(send.source_track_id.as_str()) {
            push_error(
                issues,
                StudioOneValidationCode::MissingSendSource,
                &send.source_track_id,
                format!("发送源轨道不存在：{}", send.source_track_id),
            );
        }
        match track_map.get(send.target_bus_id.as_str()) {
            None => {
                push_error(
                    issues,
                    StudioOneValidationCode::MissingSendTarget,
                    &send.target_bus_id,
                    format!("发送目标总线不存在：{}", send.target_bus_id),
                );
            }
            Some(target) => {
                if !matches!(
                    target.kind,
                    StudioOneTrackKind::Bus | StudioOneTrackKind::FxChannel
                ) {
                    push_error(
                        issues,
                        StudioOneValidationCode::SendTargetNotRoutable,
                        &send.target_bus_id,
                        format!(
                            "发送目标 {} 类型不支持作为总线或效果通道接收发送",
                            send.target_bus_id
                        ),
                    );
                }
            }
        }
        if !seen_pairs.insert((send.source_track_id.as_str(), send.target_bus_id.as_str())) {
            push_error(
                issues,
                StudioOneValidationCode::DuplicateSendTarget,
                &send.source_track_id,
                format!(
                    "轨道 {} 到总线 {} 存在重复发送连接",
                    send.source_track_id, send.target_bus_id
                ),
            );
        }
        if !send.gain_db.is_finite()
            || send.gain_db < STUDIOONE_MIN_SEND_GAIN_DB
            || send.gain_db > STUDIOONE_MAX_SEND_GAIN_DB
        {
            push_error(
                issues,
                StudioOneValidationCode::InvalidSendLevel,
                &send.source_track_id,
                format!(
                    "轨道 {} 发送增益 {} dB 超出允许范围",
                    send.source_track_id, send.gain_db
                ),
            );
        }
    }
}

fn validate_media_pool<'a>(
    media_pool: &'a [StudioOneMediaPoolItem],
    entry_paths: &BTreeSet<String>,
    require_media_in_archive: bool,
    media_format_counts: &mut BTreeMap<StudioOneMediaFormat, usize>,
    resolved_media_paths: &mut BTreeSet<String>,
    issues: &mut Vec<StudioOneValidationIssue>,
) -> BTreeSet<&'a str> {
    let mut media_ids: BTreeSet<&'a str> = BTreeSet::new();
    for item in media_pool {
        if !media_ids.insert(item.id.as_str()) {
            push_error(
                issues,
                StudioOneValidationCode::DuplicateMediaPoolId,
                &item.id,
                format!("媒体池存在重复媒体标识：{}", item.id),
            );
            continue;
        }

        let normalized = match normalize_media_relative_path(&item.relative_path) {
            Ok(path) => path,
            Err(err) => {
                push_error(issues, err.code, &item.id, err.message);
                continue;
            }
        };

        let detected = detect_media_format(&normalized);
        let format = if item.format == StudioOneMediaFormat::Unknown {
            detected
        } else {
            item.format
        };
        if format == StudioOneMediaFormat::Unknown {
            push_error(
                issues,
                StudioOneValidationCode::MediaFormatUnsupported,
                &item.id,
                format!("媒体项 {} 文件格式不受支持：{}", item.id, normalized),
            );
        } else {
            *media_format_counts.entry(format).or_insert(0) += 1;
        }

        if item.byte_len == 0 {
            push_error(
                issues,
                StudioOneValidationCode::MediaFileSizeZero,
                &item.id,
                format!("媒体项 {} 字节长度不能为零", item.id),
            );
        }

        if require_media_in_archive && !entry_paths.contains(&normalized) {
            push_error(
                issues,
                StudioOneValidationCode::MediaEntryMissingInArchive,
                &item.id,
                format!("媒体池引用的归档文件缺失：{}", normalized),
            );
        }

        resolved_media_paths.insert(normalized);
    }
    media_ids
}

fn validate_clips(
    clips: &[StudioOneClipRef],
    track_map: &BTreeMap<&str, &StudioOneTrackRef>,
    media_ids: &BTreeSet<&str>,
    issues: &mut Vec<StudioOneValidationIssue>,
) {
    let mut seen_clip_ids: BTreeSet<&str> = BTreeSet::new();
    for clip in clips {
        if !seen_clip_ids.insert(clip.id.as_str()) {
            push_error(
                issues,
                StudioOneValidationCode::DuplicateClipId,
                &clip.id,
                format!("Song/song.xml 存在重复片段标识：{}", clip.id),
            );
        }
        if !track_map.contains_key(clip.track_id.as_str()) {
            push_error(
                issues,
                StudioOneValidationCode::MissingClipTrackRef,
                &clip.id,
                format!("片段 {} 引用的轨道不存在：{}", clip.id, clip.track_id),
            );
        }
        if let Some(media_id) = &clip.media_id
            && !media_ids.contains(media_id.as_str())
        {
            push_error(
                issues,
                StudioOneValidationCode::MissingMediaClipRef,
                &clip.id,
                format!("片段 {} 引用的媒体池条目不存在：{}", clip.id, media_id),
            );
        }
        if clip.length_samples == 0
            || clip
                .start_samples
                .checked_add(clip.length_samples)
                .is_none()
        {
            push_error(
                issues,
                StudioOneValidationCode::InvalidClipTimeRange,
                &clip.id,
                format!("片段 {} 采样时间区间非法", clip.id),
            );
        }
    }
}

#[cfg(test)]
mod tests;
