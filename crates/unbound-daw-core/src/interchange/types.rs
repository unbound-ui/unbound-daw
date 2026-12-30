use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::arranger_track::ArrangerTrackError;
use crate::folder_vca::FolderVcaError;
use crate::id::IdError;
use crate::model::{MAX_TRACK_COLOR_INDEX, ModelError, Project};
use crate::patch::{NodeKindId, ValueError};
use crate::tempo_map::TempoMapError;
use crate::timebase::TimebaseError;

pub const DAWPROJECT_FORMAT_VERSION: &str = "1.0";
pub const DAWPROJECT_PROJECT_ENTRY: &str = "project.xml";
pub const DAWPROJECT_METADATA_ENTRY: &str = "metadata.xml";
pub const DEFAULT_APPLICATION_NAME: &str = "Unbound DAW";
pub const DEFAULT_APPLICATION_VERSION: &str = env!("CARGO_PKG_VERSION");

pub const DEFAULT_MAX_ARCHIVE_BYTES: usize = 32 * 1024 * 1024;
pub const DEFAULT_MAX_ENTRY_BYTES: usize = 16 * 1024 * 1024;
pub const DEFAULT_MAX_ARCHIVE_ENTRIES: usize = 256;
pub const DEFAULT_MAX_XML_DEPTH: usize = 64;
pub const DEFAULT_MAX_XML_NODES: usize = 100_000;
pub const DEFAULT_MAX_XML_ATTRIBUTES_PER_ELEMENT: usize = 64;
pub const DEFAULT_MAX_TRACKS: usize = 512;
pub const DEFAULT_MAX_CLIPS_PER_TRACK: usize = 4_096;
pub const DEFAULT_MAX_NOTES_PER_CLIP: usize = 65_536;
pub const DEFAULT_MAX_AUTOMATION_POINTS: usize = 65_536;
pub const DEFAULT_MAX_MARKERS: usize = 4_096;

pub const TRACK_COLOR_PALETTE_HEX: [&str; 12] = [
    "#3B82F6", "#EF4444", "#10B981", "#F59E0B", "#8B5CF6", "#EC4899", "#06B6D4", "#84CC16",
    "#F97316", "#6366F1", "#14B8A6", "#E11D48",
];

pub fn color_index_to_hex(color_index: u8) -> &'static str {
    let idx = usize::from(color_index.min(MAX_TRACK_COLOR_INDEX));
    TRACK_COLOR_PALETTE_HEX[idx]
}

pub fn hex_to_color_index(hex: &str) -> Option<u8> {
    let trimmed = hex.trim();
    let raw = trimmed.strip_prefix('#').unwrap_or(trimmed);
    let rgb = match raw.len() {
        6 => parse_hex_rgb(raw)?,
        8 => parse_hex_rgb(&raw[..6])?,
        _ => return None,
    };

    for (idx, candidate) in TRACK_COLOR_PALETTE_HEX.iter().enumerate() {
        if let Some(cand_rgb) = parse_hex_rgb(&candidate[1..])
            && cand_rgb == rgb
        {
            return u8::try_from(idx).ok();
        }
    }

    let mut best_idx = 0usize;
    let mut best_dist = u32::MAX;
    for (idx, candidate) in TRACK_COLOR_PALETTE_HEX.iter().enumerate() {
        if let Some((cr, cg, cb)) = parse_hex_rgb(&candidate[1..]) {
            let dr = i32::from(rgb.0) - i32::from(cr);
            let dg = i32::from(rgb.1) - i32::from(cg);
            let db = i32::from(rgb.2) - i32::from(cb);
            let dist = (dr * dr + dg * dg + db * db) as u32;
            if dist < best_dist {
                best_dist = dist;
                best_idx = idx;
            }
        }
    }
    u8::try_from(best_idx).ok()
}

fn parse_hex_rgb(hex6: &str) -> Option<(u8, u8, u8)> {
    if hex6.len() != 6 || !hex6.is_ascii() {
        return None;
    }
    let r = u8::from_str_radix(&hex6[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex6[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex6[4..6], 16).ok()?;
    Some((r, g, b))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecurityLimits {
    pub max_archive_bytes: usize,
    pub max_entry_bytes: usize,
    pub max_archive_entries: usize,
    pub max_xml_depth: usize,
    pub max_xml_nodes: usize,
    pub max_xml_attributes_per_element: usize,
    pub max_tracks: usize,
    pub max_clips_per_track: usize,
    pub max_notes_per_clip: usize,
    pub max_automation_points: usize,
    pub max_markers: usize,
}

impl Default for SecurityLimits {
    fn default() -> Self {
        Self {
            max_archive_bytes: DEFAULT_MAX_ARCHIVE_BYTES,
            max_entry_bytes: DEFAULT_MAX_ENTRY_BYTES,
            max_archive_entries: DEFAULT_MAX_ARCHIVE_ENTRIES,
            max_xml_depth: DEFAULT_MAX_XML_DEPTH,
            max_xml_nodes: DEFAULT_MAX_XML_NODES,
            max_xml_attributes_per_element: DEFAULT_MAX_XML_ATTRIBUTES_PER_ELEMENT,
            max_tracks: DEFAULT_MAX_TRACKS,
            max_clips_per_track: DEFAULT_MAX_CLIPS_PER_TRACK,
            max_notes_per_clip: DEFAULT_MAX_NOTES_PER_CLIP,
            max_automation_points: DEFAULT_MAX_AUTOMATION_POINTS,
            max_markers: DEFAULT_MAX_MARKERS,
        }
    }
}

impl SecurityLimits {
    pub fn validate(&self) -> Result<(), InterchangeError> {
        if self.max_archive_bytes == 0
            || self.max_entry_bytes == 0
            || self.max_archive_entries == 0
            || self.max_xml_depth == 0
            || self.max_xml_nodes == 0
            || self.max_xml_attributes_per_element == 0
            || self.max_tracks == 0
            || self.max_clips_per_track == 0
            || self.max_notes_per_clip == 0
            || self.max_automation_points == 0
            || self.max_markers == 0
        {
            return Err(InterchangeError::InvalidSecurityLimits);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DawprojectExportOptions {
    pub application_name: String,
    pub application_version: String,
    pub include_metadata: bool,
    pub include_automation: bool,
    pub include_markers: bool,
}

impl Default for DawprojectExportOptions {
    fn default() -> Self {
        Self {
            application_name: DEFAULT_APPLICATION_NAME.to_owned(),
            application_version: DEFAULT_APPLICATION_VERSION.to_owned(),
            include_metadata: true,
            include_automation: true,
            include_markers: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DawprojectImportOptions {
    pub fallback_project_name: String,
    pub default_instrument_kind: NodeKindId,
    pub limits: SecurityLimits,
}

impl Default for DawprojectImportOptions {
    fn default() -> Self {
        let default_instrument_kind = match NodeKindId::new("synth.poly") {
            Ok(kind) => kind,
            Err(_) => unreachable!(),
        };
        Self {
            fallback_project_name: "导入工程".to_owned(),
            default_instrument_kind,
            limits: SecurityLimits::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InterchangeDirection {
    Export,
    Import,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InterchangeFormat {
    DawprojectXml,
    DawprojectArchive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InterchangeSeverity {
    Info,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InterchangeDiagnostic {
    pub code: String,
    pub severity: InterchangeSeverity,
    pub target: Option<String>,
    pub message_zh: String,
}

impl InterchangeDiagnostic {
    pub fn info(
        code: impl Into<String>,
        target: Option<String>,
        message_zh: impl Into<String>,
    ) -> Self {
        Self {
            code: code.into(),
            severity: InterchangeSeverity::Info,
            target,
            message_zh: message_zh.into(),
        }
    }

    pub fn warning(
        code: impl Into<String>,
        target: Option<String>,
        message_zh: impl Into<String>,
    ) -> Self {
        Self {
            code: code.into(),
            severity: InterchangeSeverity::Warning,
            target,
            message_zh: message_zh.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct TrackInterchangeSummary {
    pub track_name: String,
    pub parent_folder_name: Option<String>,
    pub clip_count: usize,
    pub note_count: usize,
    pub automation_lane_count: usize,
    pub degraded_features: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct InterchangeCounts {
    pub folders: usize,
    pub tracks: usize,
    pub midi_clips: usize,
    pub midi_notes: usize,
    pub tempo_points: usize,
    pub time_signature_points: usize,
    pub automation_lanes: usize,
    pub automation_points: usize,
    pub markers: usize,
    pub degraded_items: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InterchangeReport {
    pub direction: InterchangeDirection,
    pub format: InterchangeFormat,
    pub format_version: String,
    pub project_name: String,
    pub counts: InterchangeCounts,
    pub track_summaries: Vec<TrackInterchangeSummary>,
    pub diagnostics: Vec<InterchangeDiagnostic>,
    pub summary_zh: String,
}

impl InterchangeReport {
    pub fn finalize(
        direction: InterchangeDirection,
        format: InterchangeFormat,
        format_version: String,
        project_name: String,
        mut counts: InterchangeCounts,
        track_summaries: Vec<TrackInterchangeSummary>,
        diagnostics: Vec<InterchangeDiagnostic>,
    ) -> Self {
        counts.degraded_items = diagnostics
            .iter()
            .filter(|item| item.severity == InterchangeSeverity::Warning)
            .count();
        let summary_zh = build_chinese_summary(direction, &project_name, &counts);
        Self {
            direction,
            format,
            format_version,
            project_name,
            counts,
            track_summaries,
            diagnostics,
            summary_zh,
        }
    }

    pub fn has_warnings(&self) -> bool {
        self.counts.degraded_items > 0
    }
}

fn build_chinese_summary(
    direction: InterchangeDirection,
    project_name: &str,
    counts: &InterchangeCounts,
) -> String {
    let action = match direction {
        InterchangeDirection::Export => "导出",
        InterchangeDirection::Import => "导入",
    };
    let mut text = format!(
        "已完成工程「{project_name}」的 DAWproject {action}：共处理 {} 个轨道文件夹、{} 条轨道、{} 个 MIDI 片段、{} 个音符、{} 条自动化轨（{} 个控制点）与 {} 个编曲标记",
        counts.folders,
        counts.tracks,
        counts.midi_clips,
        counts.midi_notes,
        counts.automation_lanes,
        counts.automation_points,
        counts.markers,
    );
    if counts.degraded_items > 0 {
        text.push_str(&format!(
            "；另有 {} 项兼容性提示或降级处理，请查看诊断明细。",
            counts.degraded_items
        ));
    } else {
        text.push_str("，核心工程数据均已无损迁移。");
    }
    text
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DawprojectExportOutput {
    pub project_xml: String,
    pub metadata_xml: Option<String>,
    pub report: InterchangeReport,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DawprojectArchiveExportOutput {
    pub archive_bytes: Vec<u8>,
    pub report: InterchangeReport,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DawprojectImportOutput {
    pub project: Project,
    pub report: InterchangeReport,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum InterchangeError {
    #[error("安全限制参数必须全部大于零")]
    InvalidSecurityLimits,
    #[error("归档体积 {actual} 字节超出上限 {limit} 字节")]
    ArchiveTooLarge { actual: usize, limit: usize },
    #[error("归档条目「{entry}」体积 {actual} 字节超出上限 {limit} 字节")]
    EntryTooLarge {
        entry: String,
        actual: usize,
        limit: usize,
    },
    #[error("归档条目数量 {actual} 超出上限 {limit}")]
    TooManyArchiveEntries { actual: usize, limit: usize },
    #[error("检测到不安全的归档路径「{path}」")]
    UnsafeArchivePath { path: String },
    #[error("归档格式无效：{reason}")]
    InvalidArchiveFormat { reason: String },
    #[error("归档条目「{entry}」使用了不支持的压缩方式 {method}")]
    UnsupportedCompressionMethod { entry: String, method: u16 },
    #[error("归档条目「{entry}」CRC-32 校验失败（期望 {expected:#010x}，实际 {actual:#010x}）")]
    ArchiveCrcMismatch {
        entry: String,
        expected: u32,
        actual: u32,
    },
    #[error("归档缺少必需的 project.xml 文件")]
    MissingProjectXml,
    #[error("出于安全策略禁止 XML 实体或 DOCTYPE 声明")]
    XmlEntityForbidden,
    #[error("XML 嵌套深度 {depth} 超出上限 {limit}")]
    XmlDepthLimitExceeded { depth: usize, limit: usize },
    #[error("XML 节点数量超出上限 {limit}")]
    XmlNodeLimitExceeded { limit: usize },
    #[error("XML 元素「{element}」属性数量超出上限 {limit}")]
    XmlAttributeLimitExceeded { element: String, limit: usize },
    #[error("XML 语法错误（字节偏移 {position}）：{reason}")]
    XmlMalformed { position: usize, reason: String },
    #[error("XML 内容不是合法的 UTF-8 编码")]
    XmlInvalidUtf8,
    #[error("DAWproject 工程结构无效：{reason}")]
    InvalidProjectStructure { reason: String },
    #[error("不支持的 DAWproject 版本：{version}")]
    UnsupportedFormatVersion { version: String },
    #[error("{kind} 数量 {actual} 超出上限 {limit}")]
    LimitExceeded {
        kind: &'static str,
        actual: usize,
        limit: usize,
    },
    #[error(transparent)]
    Model(#[from] ModelError),
    #[error(transparent)]
    Timebase(#[from] TimebaseError),
    #[error(transparent)]
    TempoMap(#[from] TempoMapError),
    #[error(transparent)]
    Id(#[from] IdError),
    #[error(transparent)]
    FolderVca(#[from] FolderVcaError),
    #[error(transparent)]
    ArrangerTrack(#[from] ArrangerTrackError),
    #[error(transparent)]
    Value(#[from] ValueError),
}
