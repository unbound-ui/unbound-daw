use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum RppChunkKind {
    ReaperProject,
    Track,
    Item,
    Source,
    FxChain,
    Plugin,
    Envelope,
    Notes,
    TempoEnvEx,
    Metronome,
    ProjBay,
    Other(String),
}

impl RppChunkKind {
    pub fn from_tag(tag: &str) -> Self {
        match tag {
            "REAPER_PROJECT" => Self::ReaperProject,
            "TRACK" => Self::Track,
            "ITEM" => Self::Item,
            "SOURCE" => Self::Source,
            "FXCHAIN" | "TAKEFX" => Self::FxChain,
            "VST" | "VST3" | "JS" | "CLAP" | "AU" | "LV2" | "DX" => Self::Plugin,
            "NOTES" => Self::Notes,
            "TEMPOENVEX" => Self::TempoEnvEx,
            "METRONOME" => Self::Metronome,
            "PROJBAY" => Self::ProjBay,
            other if other.ends_with("ENV") || other.ends_with("ENV2") => Self::Envelope,
            other => Self::Other(other.to_string()),
        }
    }

    pub fn is_valid_child_of(&self, parent: &Self) -> bool {
        match self {
            Self::ReaperProject => false,
            Self::Track | Self::Notes | Self::TempoEnvEx | Self::Metronome | Self::ProjBay => {
                matches!(parent, Self::ReaperProject)
            }
            Self::Item | Self::FxChain => matches!(parent, Self::Track | Self::Item),
            Self::Source => matches!(parent, Self::Item),
            Self::Plugin => matches!(parent, Self::FxChain),
            Self::Envelope => matches!(parent, Self::ReaperProject | Self::Track | Self::Item),
            Self::Other(_) => true,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum RppError {
    EmptyInput,
    MissingRootChunk,
    MultipleRootChunks {
        line: usize,
    },
    InvalidRootChunk {
        found: String,
    },
    UnclosedChunk {
        tag: String,
        line: usize,
    },
    UnexpectedClosingTag {
        line: usize,
    },
    InvalidChunkTag {
        tag: String,
        line: usize,
    },
    UnknownChunkDisallowed {
        tag: String,
        line: usize,
    },
    InvalidHierarchy {
        child: String,
        parent: String,
        line: usize,
    },
    MaxDepthExceeded {
        max_depth: usize,
        line: usize,
    },
    MaxChunksExceeded {
        max_chunks: usize,
    },
    InvalidMetadataValue {
        key: String,
        value: String,
        reason: String,
    },
    MissingRequiredMetadata {
        key: String,
    },
    DuplicateGuid {
        guid: String,
    },
    InvalidGuidFormat {
        guid: String,
    },
    SampleRateOutOfRange {
        sample_rate: u32,
        min_hz: u32,
        max_hz: u32,
    },
    TempoOutOfRange {
        bpm: f64,
        min_bpm: f64,
        max_bpm: f64,
    },
    TimeSignatureInvalid {
        numerator: u16,
        denominator: u16,
    },
    InvalidTrackChannels {
        channels: u16,
        max_channels: u16,
    },
    InvalidItemTiming {
        position_sec: f64,
        length_sec: f64,
    },
    InvalidPolicy {
        reason: String,
    },
}

impl fmt::Display for RppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInput => write!(f, "工程文本内容为空"),
            Self::MissingRootChunk => write!(f, "缺少根节点 REAPER_PROJECT 文本块"),
            Self::MultipleRootChunks { line } => {
                write!(f, "第 {line} 行检测到多个根节点 REAPER_PROJECT 文本块")
            }
            Self::InvalidRootChunk { found } => {
                write!(f, "根文本块类型无效，期望 REAPER_PROJECT，实际为 {found}")
            }
            Self::UnclosedChunk { tag, line } => {
                write!(f, "第 {line} 行起始的文本块 <{tag}> 未正确闭合")
            }
            Self::UnexpectedClosingTag { line } => {
                write!(f, "第 {line} 行出现多余的闭合符号 '>'")
            }
            Self::InvalidChunkTag { tag, line } => {
                write!(f, "第 {line} 行文本块标签 '{tag}' 格式非法")
            }
            Self::UnknownChunkDisallowed { tag, line } => {
                write!(f, "第 {line} 行存在策略禁止的未知文本块 <{tag}>")
            }
            Self::InvalidHierarchy {
                child,
                parent,
                line,
            } => write!(f, "第 {line} 行文本块 <{child}> 不能嵌套在 <{parent}> 下"),
            Self::MaxDepthExceeded { max_depth, line } => {
                write!(f, "第 {line} 行嵌套层级超过上限 {max_depth}")
            }
            Self::MaxChunksExceeded { max_chunks } => {
                write!(f, "文本块总数超过上限 {max_chunks}")
            }
            Self::InvalidMetadataValue { key, value, reason } => {
                write!(f, "元数据键 '{key}' 的值 '{value}' 无效：{reason}")
            }
            Self::MissingRequiredMetadata { key } => {
                write!(f, "缺少必需的元数据键 '{key}'")
            }
            Self::DuplicateGuid { guid } => {
                write!(f, "检测到重复的唯一标识 GUID：{guid}")
            }
            Self::InvalidGuidFormat { guid } => {
                write!(f, "GUID 格式无效：{guid}")
            }
            Self::SampleRateOutOfRange {
                sample_rate,
                min_hz,
                max_hz,
            } => write!(
                f,
                "工程采样率 {sample_rate} Hz 超出允许范围 [{min_hz}, {max_hz}]"
            ),
            Self::TempoOutOfRange {
                bpm,
                min_bpm,
                max_bpm,
            } => write!(f, "工程速度 {bpm} BPM 超出允许范围 [{min_bpm}, {max_bpm}]"),
            Self::TimeSignatureInvalid {
                numerator,
                denominator,
            } => write!(f, "拍号 {numerator}/{denominator} 无效"),
            Self::InvalidTrackChannels {
                channels,
                max_channels,
            } => write!(
                f,
                "轨道声道数 {channels} 无效，必须在 2..={max_channels} 且为偶数"
            ),
            Self::InvalidItemTiming {
                position_sec,
                length_sec,
            } => write!(
                f,
                "片段时间参数无效：位置 {position_sec} 秒，长度 {length_sec} 秒"
            ),
            Self::InvalidPolicy { reason } => {
                write!(f, "校验策略配置无效：{reason}")
            }
        }
    }
}

impl Error for RppError {}

#[derive(Debug, Clone, PartialEq)]
pub struct RppPolicy {
    pub max_depth: usize,
    pub max_chunks: usize,
    pub min_sample_rate: u32,
    pub max_sample_rate: u32,
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub max_track_channels: u16,
    pub require_track_guid: bool,
    pub allow_unknown_chunks: bool,
}

impl Default for RppPolicy {
    fn default() -> Self {
        Self {
            max_depth: 16,
            max_chunks: 10000,
            min_sample_rate: 8000,
            max_sample_rate: 384000,
            min_bpm: 1.0,
            max_bpm: 999.0,
            max_track_channels: 64,
            require_track_guid: false,
            allow_unknown_chunks: true,
        }
    }
}

impl RppPolicy {
    pub fn validate(&self) -> Result<(), RppError> {
        if self.max_depth == 0 {
            return Err(RppError::InvalidPolicy {
                reason: "最大嵌套深度必须大于 0".to_string(),
            });
        }
        if self.max_chunks == 0 {
            return Err(RppError::InvalidPolicy {
                reason: "最大文本块数量必须大于 0".to_string(),
            });
        }
        if self.min_sample_rate == 0 || self.min_sample_rate > self.max_sample_rate {
            return Err(RppError::InvalidPolicy {
                reason: "采样率范围上下限配置非法".to_string(),
            });
        }
        if !self.min_bpm.is_finite()
            || !self.max_bpm.is_finite()
            || self.min_bpm <= 0.0
            || self.min_bpm > self.max_bpm
        {
            return Err(RppError::InvalidPolicy {
                reason: "速度 BPM 范围上下限配置非法".to_string(),
            });
        }
        if self.max_track_channels < 2 || self.max_track_channels % 2 != 0 {
            return Err(RppError::InvalidPolicy {
                reason: "轨道最大声道数必须是不小于 2 的偶数".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RppProperty {
    pub key: String,
    pub args: Vec<String>,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RppChunkNode {
    pub id: usize,
    pub tag: String,
    pub kind: RppChunkKind,
    pub header_args: Vec<String>,
    pub line: usize,
    pub depth: usize,
    pub parent_id: Option<usize>,
    pub properties: Vec<RppProperty>,
    pub children: Vec<usize>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct RppProjectMeta {
    pub reaper_version: Option<String>,
    pub sample_rate_hz: Option<u32>,
    pub tempo_bpm: Option<f64>,
    pub time_sig_num: Option<u16>,
    pub time_sig_den: Option<u16>,
    pub master_channels: Option<u16>,
    pub record_path: Option<String>,
    pub markers_count: usize,
    pub regions_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RppTrackMeta {
    pub chunk_id: usize,
    pub name: String,
    pub guid: Option<String>,
    pub channels: u16,
    pub volume: f64,
    pub pan: f64,
    pub muted: bool,
    pub solo: u8,
    pub item_count: usize,
    pub fx_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RppItemMeta {
    pub chunk_id: usize,
    pub track_chunk_id: usize,
    pub name: String,
    pub guid: Option<String>,
    pub position_sec: f64,
    pub length_sec: f64,
    pub source_type: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RppDocument {
    pub nodes: BTreeMap<usize, RppChunkNode>,
    pub root_id: usize,
    pub project_meta: RppProjectMeta,
    pub tracks: Vec<RppTrackMeta>,
    pub items: Vec<RppItemMeta>,
    pub seen_guids: BTreeSet<String>,
    pub chunk_counts: BTreeMap<String, usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RppAuditReport {
    pub total_chunks: usize,
    pub max_depth_seen: usize,
    pub track_count: usize,
    pub item_count: usize,
    pub fx_count: usize,
    pub unique_guid_count: usize,
    pub chunk_counts: BTreeMap<String, usize>,
    pub project_meta: RppProjectMeta,
    pub warnings: Vec<String>,
}

pub fn parse_rpp_tokens(line: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut chars = line.chars().peekable();
    while let Some(&ch) = chars.peek() {
        if ch.is_whitespace() {
            chars.next();
            continue;
        }
        if ch == '"' || ch == '\'' || ch == '`' {
            let quote = ch;
            chars.next();
            let mut buf = String::new();
            let mut escaped = false;
            for inner in chars.by_ref() {
                if escaped {
                    buf.push(inner);
                    escaped = false;
                } else if inner == '\\' {
                    escaped = true;
                } else if inner == quote {
                    break;
                } else {
                    buf.push(inner);
                }
            }
            tokens.push(buf);
        } else {
            let mut buf = String::new();
            while let Some(&inner) = chars.peek() {
                if inner.is_whitespace() {
                    break;
                }
                buf.push(inner);
                chars.next();
            }
            tokens.push(buf);
        }
    }
    tokens
}

pub fn validate_guid_format(guid: &str) -> Result<(), RppError> {
    let inner = guid
        .strip_prefix('{')
        .and_then(|s| s.strip_suffix('}'))
        .ok_or_else(|| RppError::InvalidGuidFormat {
            guid: guid.to_string(),
        })?;
    let parts: Vec<&str> = inner.split('-').collect();
    if parts.len() != 5 {
        return Err(RppError::InvalidGuidFormat {
            guid: guid.to_string(),
        });
    }
    let lengths = [8usize, 4, 4, 4, 12];
    for (part, expected_len) in parts.iter().zip(lengths.iter()) {
        if part.len() != *expected_len || !part.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(RppError::InvalidGuidFormat {
                guid: guid.to_string(),
            });
        }
    }
    Ok(())
}

fn is_valid_chunk_tag(tag: &str) -> bool {
    !tag.is_empty()
        && tag
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

fn parse_u32_arg(key: &str, args: &[String], idx: usize) -> Result<u32, RppError> {
    let raw = args
        .get(idx)
        .ok_or_else(|| RppError::InvalidMetadataValue {
            key: key.to_string(),
            value: String::new(),
            reason: "缺少必需参数".to_string(),
        })?;
    raw.parse::<u32>()
        .map_err(|_| RppError::InvalidMetadataValue {
            key: key.to_string(),
            value: raw.clone(),
            reason: "无法解析为无符号整数".to_string(),
        })
}

fn parse_u16_arg(key: &str, args: &[String], idx: usize) -> Result<u16, RppError> {
    let raw = args
        .get(idx)
        .ok_or_else(|| RppError::InvalidMetadataValue {
            key: key.to_string(),
            value: String::new(),
            reason: "缺少必需参数".to_string(),
        })?;
    raw.parse::<u16>()
        .map_err(|_| RppError::InvalidMetadataValue {
            key: key.to_string(),
            value: raw.clone(),
            reason: "无法解析为 16 位无符号整数".to_string(),
        })
}

fn parse_f64_arg(key: &str, args: &[String], idx: usize) -> Result<f64, RppError> {
    let raw = args
        .get(idx)
        .ok_or_else(|| RppError::InvalidMetadataValue {
            key: key.to_string(),
            value: String::new(),
            reason: "缺少必需参数".to_string(),
        })?;
    let val = raw
        .parse::<f64>()
        .map_err(|_| RppError::InvalidMetadataValue {
            key: key.to_string(),
            value: raw.clone(),
            reason: "无法解析为浮点数".to_string(),
        })?;
    if !val.is_finite() {
        return Err(RppError::InvalidMetadataValue {
            key: key.to_string(),
            value: raw.clone(),
            reason: "浮点数值必须为有限实数".to_string(),
        });
    }
    Ok(val)
}

fn register_guid(seen: &mut BTreeSet<String>, guid: &str) -> Result<(), RppError> {
    validate_guid_format(guid)?;
    let normalized = guid.to_ascii_uppercase();
    if !seen.insert(normalized) {
        return Err(RppError::DuplicateGuid {
            guid: guid.to_string(),
        });
    }
    Ok(())
}

pub fn parse_rpp_document(text: &str, policy: &RppPolicy) -> Result<RppDocument, RppError> {
    policy.validate()?;
    if text.trim().is_empty() {
        return Err(RppError::EmptyInput);
    }

    let mut nodes: BTreeMap<usize, RppChunkNode> = BTreeMap::new();
    let mut stack: Vec<usize> = Vec::new();
    let mut root_id: Option<usize> = None;
    let mut next_id: usize = 0;
    let mut chunk_counts: BTreeMap<String, usize> = BTreeMap::new();

    for (idx, raw_line) in text.lines().enumerate() {
        let line_no = idx + 1;
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix('<') {
            let tokens = parse_rpp_tokens(rest);
            let Some(tag) = tokens.first() else {
                return Err(RppError::InvalidChunkTag {
                    tag: String::new(),
                    line: line_no,
                });
            };
            if !is_valid_chunk_tag(tag) {
                return Err(RppError::InvalidChunkTag {
                    tag: tag.clone(),
                    line: line_no,
                });
            }
            if stack.is_empty() {
                if root_id.is_some() {
                    return Err(RppError::MultipleRootChunks { line: line_no });
                }
                if tag != "REAPER_PROJECT" {
                    return Err(RppError::InvalidRootChunk { found: tag.clone() });
                }
            }
            let depth = stack.len();
            if depth >= policy.max_depth {
                return Err(RppError::MaxDepthExceeded {
                    max_depth: policy.max_depth,
                    line: line_no,
                });
            }
            if next_id >= policy.max_chunks {
                return Err(RppError::MaxChunksExceeded {
                    max_chunks: policy.max_chunks,
                });
            }
            let kind = RppChunkKind::from_tag(tag);
            if !policy.allow_unknown_chunks && matches!(kind, RppChunkKind::Other(_)) {
                return Err(RppError::UnknownChunkDisallowed {
                    tag: tag.clone(),
                    line: line_no,
                });
            }
            let parent_id = stack.last().copied();
            let id = next_id;
            next_id += 1;
            let header_args = if tokens.len() > 1 {
                tokens[1..].to_vec()
            } else {
                Vec::new()
            };
            *chunk_counts.entry(tag.clone()).or_insert(0) += 1;
            let node = RppChunkNode {
                id,
                tag: tag.clone(),
                kind,
                header_args,
                line: line_no,
                depth,
                parent_id,
                properties: Vec::new(),
                children: Vec::new(),
            };
            nodes.insert(id, node);
            if let Some(pid) = parent_id {
                if let Some(parent_node) = nodes.get_mut(&pid) {
                    parent_node.children.push(id);
                }
            } else {
                root_id = Some(id);
            }
            stack.push(id);
        } else if trimmed == ">" {
            if stack.pop().is_none() {
                return Err(RppError::UnexpectedClosingTag { line: line_no });
            }
        } else if let Some(&current_id) = stack.last() {
            let tokens = parse_rpp_tokens(trimmed);
            if let Some(key) = tokens.first() {
                let args = if tokens.len() > 1 {
                    tokens[1..].to_vec()
                } else {
                    Vec::new()
                };
                if let Some(current_node) = nodes.get_mut(&current_id) {
                    current_node.properties.push(RppProperty {
                        key: key.clone(),
                        args,
                        line: line_no,
                    });
                }
            }
        } else if root_id.is_none() {
            return Err(RppError::MissingRootChunk);
        }
    }

    if let Some(open_id) = stack.last()
        && let Some(open_node) = nodes.get(open_id)
    {
        return Err(RppError::UnclosedChunk {
            tag: open_node.tag.clone(),
            line: open_node.line,
        });
    }

    let root_id = root_id.ok_or(RppError::MissingRootChunk)?;
    let mut seen_guids = BTreeSet::new();
    let mut project_meta = RppProjectMeta::default();
    let mut tracks = Vec::new();
    let mut items = Vec::new();

    if let Some(root) = nodes.get(&root_id) {
        if let Some(ver) = root.header_args.get(1) {
            project_meta.reaper_version = Some(ver.clone());
        }
        for prop in &root.properties {
            match prop.key.as_str() {
                "SAMPLERATE" => {
                    let sr = parse_u32_arg("SAMPLERATE", &prop.args, 0)?;
                    project_meta.sample_rate_hz = Some(sr);
                }
                "TEMPO" => {
                    let bpm = parse_f64_arg("TEMPO", &prop.args, 0)?;
                    let num = parse_u16_arg("TEMPO", &prop.args, 1)?;
                    let den = parse_u16_arg("TEMPO", &prop.args, 2)?;
                    project_meta.tempo_bpm = Some(bpm);
                    project_meta.time_sig_num = Some(num);
                    project_meta.time_sig_den = Some(den);
                }
                "MASTER_NCH" => {
                    let ch = parse_u16_arg("MASTER_NCH", &prop.args, 0)?;
                    project_meta.master_channels = Some(ch);
                }
                "RECORD_PATH" => {
                    if let Some(path) = prop.args.first() {
                        project_meta.record_path = Some(path.clone());
                    }
                }
                "MARKER" => {
                    let flags = prop
                        .args
                        .get(3)
                        .and_then(|s| s.parse::<u32>().ok())
                        .unwrap_or(0);
                    if flags & 1 == 1 {
                        project_meta.regions_count += 1;
                    } else {
                        project_meta.markers_count += 1;
                    }
                }
                _ => {}
            }
        }
    }

    for node in nodes.values() {
        if matches!(node.kind, RppChunkKind::Track) {
            let mut guid = node.header_args.first().cloned();
            let mut name = String::new();
            let mut channels: u16 = 2;
            let mut volume: f64 = 1.0;
            let mut pan: f64 = 0.0;
            let mut muted = false;
            let mut solo: u8 = 0;
            for prop in &node.properties {
                match prop.key.as_str() {
                    "NAME" => {
                        if let Some(v) = prop.args.first() {
                            name = v.clone();
                        }
                    }
                    "TRACKID" => {
                        if let Some(v) = prop.args.first() {
                            guid = Some(v.clone());
                        }
                    }
                    "NCHAN" => {
                        channels = parse_u16_arg("NCHAN", &prop.args, 0)?;
                    }
                    "VOLPAN" => {
                        volume = parse_f64_arg("VOLPAN", &prop.args, 0)?;
                        pan = parse_f64_arg("VOLPAN", &prop.args, 1)?;
                    }
                    "MUTESOLO" => {
                        let m = parse_u16_arg("MUTESOLO", &prop.args, 0)?;
                        let s = parse_u16_arg("MUTESOLO", &prop.args, 1)?;
                        muted = m != 0;
                        solo = u8::try_from(s).map_err(|_| RppError::InvalidMetadataValue {
                            key: "MUTESOLO".to_string(),
                            value: s.to_string(),
                            reason: "独奏标志位超出范围".to_string(),
                        })?;
                    }
                    _ => {}
                }
            }
            if let Some(ref g) = guid {
                register_guid(&mut seen_guids, g)?;
            }
            let mut item_count = 0usize;
            let mut fx_count = 0usize;
            for &child_id in &node.children {
                if let Some(child) = nodes.get(&child_id) {
                    match child.kind {
                        RppChunkKind::Item => {
                            item_count += 1;
                            let mut item_name = String::new();
                            let mut item_guid: Option<String> = None;
                            let mut position_sec = 0.0f64;
                            let mut length_sec = 0.0f64;
                            for prop in &child.properties {
                                match prop.key.as_str() {
                                    "NAME" => {
                                        if let Some(v) = prop.args.first() {
                                            item_name = v.clone();
                                        }
                                    }
                                    "GUID" | "IGUID" => {
                                        if let Some(v) = prop.args.first() {
                                            item_guid = Some(v.clone());
                                        }
                                    }
                                    "POSITION" => {
                                        position_sec = parse_f64_arg("POSITION", &prop.args, 0)?;
                                    }
                                    "LENGTH" => {
                                        length_sec = parse_f64_arg("LENGTH", &prop.args, 0)?;
                                    }
                                    _ => {}
                                }
                            }
                            if let Some(ref g) = item_guid {
                                register_guid(&mut seen_guids, g)?;
                            }
                            let mut source_type = None;
                            for &grand_id in &child.children {
                                if let Some(grand) = nodes.get(&grand_id)
                                    && matches!(grand.kind, RppChunkKind::Source)
                                {
                                    source_type = grand.header_args.first().cloned();
                                }
                            }
                            items.push(RppItemMeta {
                                chunk_id: child.id,
                                track_chunk_id: node.id,
                                name: item_name,
                                guid: item_guid,
                                position_sec,
                                length_sec,
                                source_type,
                            });
                        }
                        RppChunkKind::FxChain => {
                            for &grand_id in &child.children {
                                if let Some(grand) = nodes.get(&grand_id)
                                    && matches!(grand.kind, RppChunkKind::Plugin)
                                {
                                    fx_count += 1;
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
            tracks.push(RppTrackMeta {
                chunk_id: node.id,
                name,
                guid,
                channels,
                volume,
                pan,
                muted,
                solo,
                item_count,
                fx_count,
            });
        }
    }

    let doc = RppDocument {
        nodes,
        root_id,
        project_meta,
        tracks,
        items,
        seen_guids,
        chunk_counts,
    };
    validate_rpp_hierarchy(&doc, policy)?;
    validate_rpp_metadata(&doc, policy)?;
    Ok(doc)
}

pub fn validate_rpp_hierarchy(doc: &RppDocument, policy: &RppPolicy) -> Result<(), RppError> {
    policy.validate()?;
    for node in doc.nodes.values() {
        if node.depth >= policy.max_depth {
            return Err(RppError::MaxDepthExceeded {
                max_depth: policy.max_depth,
                line: node.line,
            });
        }
        if !policy.allow_unknown_chunks && matches!(node.kind, RppChunkKind::Other(_)) {
            return Err(RppError::UnknownChunkDisallowed {
                tag: node.tag.clone(),
                line: node.line,
            });
        }
        if let Some(pid) = node.parent_id {
            let parent = doc
                .nodes
                .get(&pid)
                .ok_or_else(|| RppError::InvalidHierarchy {
                    child: node.tag.clone(),
                    parent: "缺失父节点".to_string(),
                    line: node.line,
                })?;
            if !node.kind.is_valid_child_of(&parent.kind) {
                return Err(RppError::InvalidHierarchy {
                    child: node.tag.clone(),
                    parent: parent.tag.clone(),
                    line: node.line,
                });
            }
        } else if node.id != doc.root_id {
            return Err(RppError::MultipleRootChunks { line: node.line });
        }
    }
    Ok(())
}

pub fn validate_rpp_metadata(doc: &RppDocument, policy: &RppPolicy) -> Result<(), RppError> {
    policy.validate()?;
    if let Some(sr) = doc.project_meta.sample_rate_hz
        && (sr < policy.min_sample_rate || sr > policy.max_sample_rate)
    {
        return Err(RppError::SampleRateOutOfRange {
            sample_rate: sr,
            min_hz: policy.min_sample_rate,
            max_hz: policy.max_sample_rate,
        });
    }
    if let Some(bpm) = doc.project_meta.tempo_bpm
        && (!bpm.is_finite() || bpm < policy.min_bpm || bpm > policy.max_bpm)
    {
        return Err(RppError::TempoOutOfRange {
            bpm,
            min_bpm: policy.min_bpm,
            max_bpm: policy.max_bpm,
        });
    }
    if let (Some(num), Some(den)) = (doc.project_meta.time_sig_num, doc.project_meta.time_sig_den)
        && (num == 0 || den == 0 || !den.is_power_of_two())
    {
        return Err(RppError::TimeSignatureInvalid {
            numerator: num,
            denominator: den,
        });
    }
    for track in &doc.tracks {
        if policy.require_track_guid && track.guid.is_none() {
            return Err(RppError::MissingRequiredMetadata {
                key: "TRACKID".to_string(),
            });
        }
        if track.channels < 2
            || track.channels > policy.max_track_channels
            || track.channels % 2 != 0
        {
            return Err(RppError::InvalidTrackChannels {
                channels: track.channels,
                max_channels: policy.max_track_channels,
            });
        }
    }
    for item in &doc.items {
        if !item.position_sec.is_finite()
            || !item.length_sec.is_finite()
            || item.position_sec < 0.0
            || item.length_sec < 0.0
        {
            return Err(RppError::InvalidItemTiming {
                position_sec: item.position_sec,
                length_sec: item.length_sec,
            });
        }
    }
    Ok(())
}

pub fn audit_rpp_text(text: &str, policy: &RppPolicy) -> Result<RppAuditReport, RppError> {
    let doc = parse_rpp_document(text, policy)?;
    let max_depth_seen = doc.nodes.values().map(|n| n.depth).max().unwrap_or(0);
    let fx_count: usize = doc.tracks.iter().map(|t| t.fx_count).sum();
    let mut warnings = Vec::new();
    if doc.project_meta.sample_rate_hz.is_none() {
        warnings.push("未显式声明工程采样率 SAMPLERATE".to_string());
    }
    if doc.project_meta.tempo_bpm.is_none() {
        warnings.push("未显式声明工程速度 TEMPO".to_string());
    }
    for track in &doc.tracks {
        if track.name.trim().is_empty() {
            warnings.push(format!("轨道块 #{} 未设置名称", track.chunk_id));
        }
    }
    Ok(RppAuditReport {
        total_chunks: doc.nodes.len(),
        max_depth_seen,
        track_count: doc.tracks.len(),
        item_count: doc.items.len(),
        fx_count,
        unique_guid_count: doc.seen_guids.len(),
        chunk_counts: doc.chunk_counts,
        project_meta: doc.project_meta,
        warnings,
    })
}

#[cfg(test)]
mod tests;
