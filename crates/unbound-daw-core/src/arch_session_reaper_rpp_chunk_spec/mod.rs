use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RppSpecError {
    EmptyInput,
    UnclosedChunk { tag: String, line: usize },
    UnexpectedClosingTag { line: usize },
    MissingRootChunk,
    InvalidRootTag { found: String },
    DuplicateTrackGuid { guid: String },
    InvalidGuidFormat { raw: String },
    UnknownTrackGuid { guid: String },
    InvalidTempoValue { raw: String },
    InvalidNumericToken { field: String, raw: String },
    EmptyMediaPath,
    PathEscapesRoot { path: String },
    InvalidQuoteSyntax { line: usize },
}

impl fmt::Display for RppSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInput => write!(f, "REAPER 项目文本内容为空"),
            Self::UnclosedChunk { tag, line } => {
                write!(f, "第 {} 行的文本块 <{}> 未正确闭合", line, tag)
            }
            Self::UnexpectedClosingTag { line } => {
                write!(f, "第 {} 行出现多余的闭合标记 >", line)
            }
            Self::MissingRootChunk => write!(f, "缺少顶层 REAPER_PROJECT 文本块"),
            Self::InvalidRootTag { found } => {
                write!(
                    f,
                    "顶层文本块标记非法，期望 REAPER_PROJECT，实际为 {}",
                    found
                )
            }
            Self::DuplicateTrackGuid { guid } => {
                write!(f, "检测到重复的轨道 GUID: {}", guid)
            }
            Self::InvalidGuidFormat { raw } => {
                write!(f, "轨道或媒体项 GUID 格式非法: {}", raw)
            }
            Self::UnknownTrackGuid { guid } => {
                write!(f, "未找到对应的轨道 GUID: {}", guid)
            }
            Self::InvalidTempoValue { raw } => {
                write!(f, "工程速度 TEMPO 数值非法: {}", raw)
            }
            Self::InvalidNumericToken { field, raw } => {
                write!(f, "字段 {} 的数值非法: {}", field, raw)
            }
            Self::EmptyMediaPath => write!(f, "媒体文件路径为空"),
            Self::PathEscapesRoot { path } => {
                write!(f, "相对媒体路径越界逃逸出工程根目录: {}", path)
            }
            Self::InvalidQuoteSyntax { line } => {
                write!(f, "第 {} 行存在未闭合的引号", line)
            }
        }
    }
}

impl Error for RppSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RppProperty {
    pub key: String,
    pub tokens: Vec<String>,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RppChunk {
    pub tag: String,
    pub header_tokens: Vec<String>,
    pub properties: Vec<RppProperty>,
    pub children: Vec<RppChunk>,
    pub line: usize,
}

impl RppChunk {
    pub fn find_property(&self, key: &str) -> Option<&RppProperty> {
        self.properties.iter().find(|prop| prop.key == key)
    }

    pub fn find_properties(&self, key: &str) -> Vec<&RppProperty> {
        self.properties
            .iter()
            .filter(|prop| prop.key == key)
            .collect()
    }

    pub fn find_children(&self, tag: &str) -> Vec<&RppChunk> {
        self.children
            .iter()
            .filter(|child| child.tag == tag)
            .collect()
    }

    pub fn total_chunk_count(&self) -> usize {
        let child_total: usize = self.children.iter().map(RppChunk::total_chunk_count).sum();
        1 + child_total
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RppTrackSummary {
    pub index: usize,
    pub guid: String,
    pub name: String,
    pub volume: f64,
    pub pan: f64,
    pub muted: bool,
    pub solo: bool,
    pub phase_inverted: bool,
    pub folder_delta: i32,
    pub folder_depth: usize,
    pub parent_guid: Option<String>,
    pub receive_sources: Vec<usize>,
    pub item_count: usize,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct RppTrackMap {
    pub by_guid: BTreeMap<String, usize>,
    pub tracks: Vec<RppTrackSummary>,
}

impl RppTrackMap {
    pub fn get_by_guid(&self, guid: &str) -> Result<Option<&RppTrackSummary>, RppSpecError> {
        let normalized = normalize_guid(guid)?;
        Ok(self
            .by_guid
            .get(&normalized)
            .and_then(|idx| self.tracks.get(*idx)))
    }

    pub fn resolve_parent_chain(&self, guid: &str) -> Result<Vec<String>, RppSpecError> {
        let start = normalize_guid(guid)?;
        if !self.by_guid.contains_key(&start) {
            return Err(RppSpecError::UnknownTrackGuid { guid: start });
        }
        let mut chain = Vec::new();
        let mut visited = BTreeSet::new();
        visited.insert(start.clone());
        let mut current = start;
        while let Some(idx) = self.by_guid.get(&current) {
            let parent = self
                .tracks
                .get(*idx)
                .and_then(|track| track.parent_guid.clone());
            match parent {
                Some(parent_guid) => {
                    if !visited.insert(parent_guid.clone()) {
                        break;
                    }
                    chain.push(parent_guid.clone());
                    current = parent_guid;
                }
                None => break,
            }
        }
        Ok(chain)
    }

    pub fn unique_guids(&self) -> BTreeSet<String> {
        self.by_guid.keys().cloned().collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RppSourceKind {
    Wave,
    Flac,
    Mp3,
    Ogg,
    Midi,
    Other(String),
}

impl RppSourceKind {
    fn from_tag(tag: &str) -> Self {
        match tag.to_ascii_uppercase().as_str() {
            "WAVE" => Self::Wave,
            "FLAC" => Self::Flac,
            "MP3" => Self::Mp3,
            "VORBIS" | "OGG" => Self::Ogg,
            "MIDI" => Self::Midi,
            other => Self::Other(other.to_string()),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RppMediaRef {
    pub track_guid: String,
    pub item_guid: Option<String>,
    pub position_sec: f64,
    pub length_sec: f64,
    pub source_kind: RppSourceKind,
    pub raw_path: String,
    pub resolved_path: String,
    pub is_relative: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PathResolutionPolicy {
    pub allow_parent_escape: bool,
    pub normalize_separators: bool,
}

impl Default for PathResolutionPolicy {
    fn default() -> Self {
        Self {
            allow_parent_escape: false,
            normalize_separators: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RppProjectSpec {
    pub version: String,
    pub tempo_bpm: f64,
    pub time_sig_num: u32,
    pub time_sig_den: u32,
    pub sample_rate: Option<u32>,
    pub record_path: Option<String>,
    pub track_map: RppTrackMap,
    pub media_refs: Vec<RppMediaRef>,
    pub missing_parent_refs: BTreeSet<String>,
}

pub fn tokenize_rpp_line(line: &str, line_no: usize) -> Result<Vec<String>, RppSpecError> {
    let mut tokens = Vec::new();
    let mut chars = line.chars().peekable();
    while let Some(&ch) = chars.peek() {
        if ch.is_ascii_whitespace() {
            chars.next();
            continue;
        }
        if ch == '"' || ch == '\'' || ch == '`' {
            let quote = ch;
            chars.next();
            let mut token = String::new();
            let mut closed = false;
            for inner in chars.by_ref() {
                if inner == quote {
                    closed = true;
                    break;
                }
                token.push(inner);
            }
            if !closed {
                return Err(RppSpecError::InvalidQuoteSyntax { line: line_no });
            }
            tokens.push(token);
        } else {
            let mut token = String::new();
            while let Some(&inner) = chars.peek() {
                if inner.is_ascii_whitespace() {
                    break;
                }
                token.push(inner);
                chars.next();
            }
            tokens.push(token);
        }
    }
    Ok(tokens)
}

pub fn parse_rpp_chunks(input: &str) -> Result<RppChunk, RppSpecError> {
    if input.trim().is_empty() {
        return Err(RppSpecError::EmptyInput);
    }

    let mut stack: Vec<RppChunk> = Vec::new();
    let mut root: Option<RppChunk> = None;

    for (idx, raw_line) in input.lines().enumerate() {
        let line_no = idx + 1;
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed == ">" {
            let finished = stack
                .pop()
                .ok_or(RppSpecError::UnexpectedClosingTag { line: line_no })?;
            if let Some(parent) = stack.last_mut() {
                parent.children.push(finished);
            } else {
                root = Some(finished);
            }
            continue;
        }
        if let Some(after_lt) = trimmed.strip_prefix('<') {
            let tokens = tokenize_rpp_line(after_lt, line_no)?;
            let Some((tag, rest)) = tokens.split_first() else {
                return Err(RppSpecError::InvalidRootTag {
                    found: String::new(),
                });
            };
            stack.push(RppChunk {
                tag: tag.clone(),
                header_tokens: rest.to_vec(),
                properties: Vec::new(),
                children: Vec::new(),
                line: line_no,
            });
            continue;
        }
        if let Some(current) = stack.last_mut() {
            let tokens = tokenize_rpp_line(trimmed, line_no)?;
            if let Some((key, rest)) = tokens.split_first() {
                current.properties.push(RppProperty {
                    key: key.clone(),
                    tokens: rest.to_vec(),
                    line: line_no,
                });
            }
        } else {
            return Err(RppSpecError::MissingRootChunk);
        }
    }

    if let Some(unclosed) = stack.pop() {
        return Err(RppSpecError::UnclosedChunk {
            tag: unclosed.tag,
            line: unclosed.line,
        });
    }

    let root_chunk = root.ok_or(RppSpecError::MissingRootChunk)?;
    if root_chunk.tag != "REAPER_PROJECT" {
        return Err(RppSpecError::InvalidRootTag {
            found: root_chunk.tag,
        });
    }
    Ok(root_chunk)
}

pub fn normalize_guid(raw: &str) -> Result<String, RppSpecError> {
    let trimmed = raw.trim();
    let inner = match (trimmed.strip_prefix('{'), trimmed.strip_suffix('}')) {
        (Some(without_start), Some(_)) => {
            without_start
                .strip_suffix('}')
                .ok_or_else(|| RppSpecError::InvalidGuidFormat {
                    raw: raw.to_string(),
                })?
        }
        (None, None) => trimmed,
        _ => {
            return Err(RppSpecError::InvalidGuidFormat {
                raw: raw.to_string(),
            });
        }
    };

    let parts: Vec<&str> = inner.split('-').collect();
    let expected_lens = [8usize, 4, 4, 4, 12];
    if parts.len() != expected_lens.len() {
        return Err(RppSpecError::InvalidGuidFormat {
            raw: raw.to_string(),
        });
    }
    for (part, expected) in parts.iter().zip(expected_lens.iter()) {
        if part.len() != *expected || !part.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(RppSpecError::InvalidGuidFormat {
                raw: raw.to_string(),
            });
        }
    }

    Ok(format!("{{{}}}", inner.to_ascii_uppercase()))
}

fn is_windows_absolute(path: &str) -> bool {
    let bytes = path.as_bytes();
    bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'\\' || bytes[2] == b'/')
}

fn is_absolute_path(path: &str) -> bool {
    path.starts_with('/') || is_windows_absolute(path)
}

fn normalize_path_segments(path: &str, normalize_separators: bool) -> (String, usize) {
    let has_leading_slash = path.starts_with('/');
    let replaced = if normalize_separators {
        path.replace('\\', "/")
    } else {
        path.to_string()
    };

    let mut prefix: Option<String> = None;
    let body = if is_windows_absolute(&replaced) {
        let drive = &replaced[..2];
        prefix = Some(drive.to_ascii_uppercase());
        &replaced[3..]
    } else if has_leading_slash {
        &replaced[1..]
    } else {
        replaced.as_str()
    };

    let mut segments: Vec<&str> = Vec::new();
    let mut parent_escapes = 0usize;

    for seg in body.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            if segments.pop().is_none() {
                parent_escapes += 1;
            }
            continue;
        }
        segments.push(seg);
    }

    let mut out = String::new();
    if let Some(drive) = prefix {
        out.push_str(&drive);
        out.push('/');
    } else if has_leading_slash {
        out.push('/');
    } else {
        for i in 0..parent_escapes {
            if i > 0 {
                out.push('/');
            }
            out.push_str("..");
        }
        if parent_escapes > 0 && !segments.is_empty() {
            out.push('/');
        }
    }
    out.push_str(&segments.join("/"));
    (out, parent_escapes)
}

pub fn resolve_media_path(
    project_dir: &str,
    record_path: Option<&str>,
    raw_path: &str,
    policy: PathResolutionPolicy,
) -> Result<(String, bool), RppSpecError> {
    let trimmed_raw = raw_path.trim();
    if trimmed_raw.is_empty() {
        return Err(RppSpecError::EmptyMediaPath);
    }

    let sep_normalized_raw = if policy.normalize_separators {
        trimmed_raw.replace('\\', "/")
    } else {
        trimmed_raw.to_string()
    };

    if is_absolute_path(&sep_normalized_raw) {
        let (clean, _) = normalize_path_segments(&sep_normalized_raw, policy.normalize_separators);
        return Ok((clean, false));
    }

    let base_dir = match record_path.map(str::trim).filter(|s| !s.is_empty()) {
        Some(rec) => {
            let rec_norm = if policy.normalize_separators {
                rec.replace('\\', "/")
            } else {
                rec.to_string()
            };
            if is_absolute_path(&rec_norm) {
                rec_norm
            } else {
                format!(
                    "{}/{}",
                    project_dir.trim_end_matches(['/', '\\']),
                    rec_norm.trim_start_matches(['/', '\\'])
                )
            }
        }
        None => project_dir.trim_end_matches(['/', '\\']).to_string(),
    };

    let (base_clean, base_escapes) =
        normalize_path_segments(&base_dir, policy.normalize_separators);
    let combined = if base_clean.is_empty() {
        sep_normalized_raw.clone()
    } else {
        format!(
            "{}/{}",
            base_clean.trim_end_matches('/'),
            sep_normalized_raw.trim_start_matches('/')
        )
    };

    let (raw_rel_norm, rel_escapes) =
        normalize_path_segments(&sep_normalized_raw, policy.normalize_separators);
    if !policy.allow_parent_escape && rel_escapes > 0 {
        return Err(RppSpecError::PathEscapesRoot { path: raw_rel_norm });
    }

    let (resolved, total_escapes) = normalize_path_segments(&combined, policy.normalize_separators);
    if !policy.allow_parent_escape && total_escapes > base_escapes {
        return Err(RppSpecError::PathEscapesRoot { path: resolved });
    }

    Ok((resolved, true))
}

fn parse_f64_token(field: &str, raw: &str) -> Result<f64, RppSpecError> {
    raw.parse::<f64>()
        .map_err(|_| RppSpecError::InvalidNumericToken {
            field: field.to_string(),
            raw: raw.to_string(),
        })
}

fn parse_u32_token(field: &str, raw: &str) -> Result<u32, RppSpecError> {
    raw.parse::<u32>()
        .map_err(|_| RppSpecError::InvalidNumericToken {
            field: field.to_string(),
            raw: raw.to_string(),
        })
}

fn parse_i32_token(field: &str, raw: &str) -> Result<i32, RppSpecError> {
    raw.parse::<i32>()
        .map_err(|_| RppSpecError::InvalidNumericToken {
            field: field.to_string(),
            raw: raw.to_string(),
        })
}

pub fn parse_rpp_project(
    input: &str,
    project_dir: &str,
    policy: PathResolutionPolicy,
) -> Result<RppProjectSpec, RppSpecError> {
    let root = parse_rpp_chunks(input)?;

    let version = root
        .header_tokens
        .get(1)
        .cloned()
        .unwrap_or_else(|| "unknown".to_string());

    let (tempo_bpm, time_sig_num, time_sig_den) = match root.find_property("TEMPO") {
        Some(prop) => {
            let bpm_raw = prop
                .tokens
                .first()
                .ok_or_else(|| RppSpecError::InvalidTempoValue { raw: String::new() })?;
            let bpm = bpm_raw
                .parse::<f64>()
                .map_err(|_| RppSpecError::InvalidTempoValue {
                    raw: bpm_raw.clone(),
                })?;
            if !bpm.is_finite() || bpm <= 0.0 {
                return Err(RppSpecError::InvalidTempoValue {
                    raw: bpm_raw.clone(),
                });
            }
            let num = match prop.tokens.get(1) {
                Some(tok) => parse_u32_token("TEMPO_NUM", tok)?,
                None => 4,
            };
            let den = match prop.tokens.get(2) {
                Some(tok) => parse_u32_token("TEMPO_DEN", tok)?,
                None => 4,
            };
            (bpm, num, den)
        }
        None => (120.0, 4, 4),
    };

    let sample_rate = match root.find_property("SAMPLERATE") {
        Some(prop) => match prop.tokens.first() {
            Some(tok) => Some(parse_u32_token("SAMPLERATE", tok)?),
            None => None,
        },
        None => None,
    };

    let record_path = root
        .find_property("RECORD_PATH")
        .and_then(|prop| prop.tokens.first().cloned())
        .filter(|path| !path.trim().is_empty());

    let mut track_map = RppTrackMap::default();
    let mut media_refs = Vec::new();
    let mut missing_parent_refs = BTreeSet::new();
    let mut folder_stack: Vec<String> = Vec::new();

    for (index, track_chunk) in root.find_children("TRACK").into_iter().enumerate() {
        let raw_guid = track_chunk
            .find_property("TRACKID")
            .and_then(|prop| prop.tokens.first())
            .or_else(|| track_chunk.header_tokens.first())
            .ok_or_else(|| RppSpecError::InvalidGuidFormat {
                raw: format!("TRACK#{}", index),
            })?;
        let guid = normalize_guid(raw_guid)?;
        if track_map.by_guid.contains_key(&guid) {
            return Err(RppSpecError::DuplicateTrackGuid { guid });
        }

        let name = track_chunk
            .find_property("NAME")
            .and_then(|prop| prop.tokens.first())
            .cloned()
            .unwrap_or_default();

        let (volume, pan) = match track_chunk.find_property("VOLPAN") {
            Some(prop) => {
                let vol = match prop.tokens.first() {
                    Some(tok) => parse_f64_token("VOLPAN_VOL", tok)?,
                    None => 1.0,
                };
                let pan_val = match prop.tokens.get(1) {
                    Some(tok) => parse_f64_token("VOLPAN_PAN", tok)?,
                    None => 0.0,
                };
                (vol, pan_val)
            }
            None => (1.0, 0.0),
        };

        let (muted, solo) = match track_chunk.find_property("MUTESOLO") {
            Some(prop) => {
                let m = prop.tokens.first().is_some_and(|tok| tok != "0");
                let s = prop.tokens.get(1).is_some_and(|tok| tok != "0");
                (m, s)
            }
            None => (false, false),
        };

        let phase_inverted = track_chunk
            .find_property("IPHASE")
            .and_then(|prop| prop.tokens.first())
            .is_some_and(|tok| tok != "0");

        let folder_delta = match track_chunk.find_property("ISBUS") {
            Some(prop) => match prop.tokens.get(1) {
                Some(tok) => parse_i32_token("ISBUS_DELTA", tok)?,
                None => 0,
            },
            None => 0,
        };

        let parent_guid = folder_stack.last().cloned();
        let folder_depth = folder_stack.len();

        let mut receive_sources = Vec::new();
        for recv in track_chunk.find_properties("AUXRECV") {
            if let Some(src_tok) = recv.tokens.first() {
                let src_idx =
                    src_tok
                        .parse::<usize>()
                        .map_err(|_| RppSpecError::InvalidNumericToken {
                            field: "AUXRECV_SRC".to_string(),
                            raw: src_tok.clone(),
                        })?;
                receive_sources.push(src_idx);
            }
        }

        let item_chunks = track_chunk.find_children("ITEM");
        for item in &item_chunks {
            let item_guid = match item.find_property("IGUID").and_then(|p| p.tokens.first()) {
                Some(tok) => Some(normalize_guid(tok)?),
                None => None,
            };
            let position_sec = match item
                .find_property("POSITION")
                .and_then(|p| p.tokens.first())
            {
                Some(tok) => parse_f64_token("POSITION", tok)?,
                None => 0.0,
            };
            let length_sec = match item.find_property("LENGTH").and_then(|p| p.tokens.first()) {
                Some(tok) => parse_f64_token("LENGTH", tok)?,
                None => 0.0,
            };

            for src_chunk in item.find_children("SOURCE") {
                let kind_tag = src_chunk
                    .header_tokens
                    .first()
                    .map(String::as_str)
                    .unwrap_or("OTHER");
                if let Some(file_prop) = src_chunk.find_property("FILE")
                    && let Some(raw_file) = file_prop.tokens.first()
                {
                    let (resolved_path, is_relative) =
                        resolve_media_path(project_dir, record_path.as_deref(), raw_file, policy)?;
                    media_refs.push(RppMediaRef {
                        track_guid: guid.clone(),
                        item_guid: item_guid.clone(),
                        position_sec,
                        length_sec,
                        source_kind: RppSourceKind::from_tag(kind_tag),
                        raw_path: raw_file.clone(),
                        resolved_path,
                        is_relative,
                    });
                }
            }
        }

        track_map.by_guid.insert(guid.clone(), index);
        track_map.tracks.push(RppTrackSummary {
            index,
            guid: guid.clone(),
            name,
            volume,
            pan,
            muted,
            solo,
            phase_inverted,
            folder_delta,
            folder_depth,
            parent_guid,
            receive_sources,
            item_count: item_chunks.len(),
        });

        if folder_delta > 0 {
            for _ in 0..folder_delta {
                folder_stack.push(guid.clone());
            }
        } else if folder_delta < 0 {
            let pop_count = (-folder_delta) as usize;
            for _ in 0..pop_count {
                folder_stack.pop();
            }
        }
    }

    for track in &track_map.tracks {
        if let Some(parent) = &track.parent_guid
            && !track_map.by_guid.contains_key(parent)
        {
            missing_parent_refs.insert(parent.clone());
        }
    }

    Ok(RppProjectSpec {
        version,
        tempo_bpm,
        time_sig_num,
        time_sig_den,
        sample_rate,
        record_path,
        track_map,
        media_refs,
        missing_parent_refs,
    })
}

#[cfg(test)]
mod tests;
