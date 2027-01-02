use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TargetPlatform {
    Windows,
    MacOs,
    Linux,
    CrossPlatform,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ExportToken {
    Project,
    TrackIndex,
    TrackName,
    Bpm,
    SampleRate,
    BitDepth,
    Date,
    Channels,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StemMetadata {
    pub project: String,
    pub track_index: usize,
    pub track_name: String,
    pub bpm: u32,
    pub sample_rate: u32,
    pub bit_depth: u16,
    pub date: String,
    pub channels: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SanitizePolicy {
    pub platform: TargetPlatform,
    pub replacement_char: char,
    pub collapse_replacements: bool,
    pub fallback_stem: String,
    pub reserved_prefix: String,
    pub extension: String,
    pub max_filename_bytes: usize,
    pub dedup_separator: String,
    pub case_insensitive_dedup: bool,
}

impl Default for SanitizePolicy {
    fn default() -> Self {
        Self {
            platform: TargetPlatform::CrossPlatform,
            replacement_char: '_',
            collapse_replacements: true,
            fallback_stem: String::from("stem"),
            reserved_prefix: String::from("_"),
            extension: String::from("wav"),
            max_filename_bytes: 255,
            dedup_separator: String::from("_"),
            case_insensitive_dedup: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NamingError {
    EmptyTemplate,
    UnclosedToken {
        position: usize,
    },
    UnexpectedCloseBrace {
        position: usize,
    },
    EmptyToken {
        position: usize,
    },
    UnknownToken {
        token: String,
    },
    InvalidFormatSpec {
        token: String,
        spec: String,
    },
    InvalidMaxBytes {
        max_bytes: usize,
        minimum_required: usize,
    },
    EmptyFallbackStem,
    EmptyDedupSeparator,
    InvalidReplacementChar {
        ch: char,
    },
    DedupOverflow {
        stem: String,
    },
}

impl fmt::Display for NamingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTemplate => write!(f, "导出命名模板不能为空"),
            Self::UnclosedToken { position } => {
                write!(f, "模板第 {position} 字节处存在未闭合的左大括号")
            }
            Self::UnexpectedCloseBrace { position } => {
                write!(f, "模板第 {position} 字节处存在多余的右大括号")
            }
            Self::EmptyToken { position } => {
                write!(f, "模板第 {position} 字节处存在空令牌占位符")
            }
            Self::UnknownToken { token } => {
                write!(f, "不支持的导出命名令牌: {token}")
            }
            Self::InvalidFormatSpec { token, spec } => {
                write!(f, "令牌 {token} 的格式说明符无效: {spec}")
            }
            Self::InvalidMaxBytes {
                max_bytes,
                minimum_required,
            } => write!(
                f,
                "文件名最大字节上限 {max_bytes} 过小，至少需要 {minimum_required} 字节"
            ),
            Self::EmptyFallbackStem => write!(f, "回退基础文件名不能为空"),
            Self::EmptyDedupSeparator => write!(f, "重名去重分隔符不能为空"),
            Self::InvalidReplacementChar { ch } => {
                write!(f, "替换字符 {ch:?} 本身属于当前目标平台的非法字符")
            }
            Self::DedupOverflow { stem } => {
                write!(f, "基础文件名 {stem} 的重名去重后缀递增超出可用上限")
            }
        }
    }
}

impl std::error::Error for NamingError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictGroup {
    pub normalized_key: String,
    pub indices: Vec<usize>,
    pub filenames: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedStem {
    pub track_index: usize,
    pub raw_expanded: String,
    pub sanitized_stem: String,
    pub filename: String,
    pub byte_len: usize,
    pub was_truncated: bool,
    pub had_reserved_rename: bool,
    pub had_traversal_guard: bool,
    pub collision_suffix: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchExportPlan {
    pub items: Vec<ResolvedStem>,
    pub preflight_conflicts: Vec<ConflictGroup>,
    pub remaining_conflicts: Vec<ConflictGroup>,
}

pub fn parse_token_key(key: &str) -> Option<ExportToken> {
    match key.trim() {
        "project" | "project_name" | "工程名" => Some(ExportToken::Project),
        "track" | "track_index" | "track_no" | "轨号" => Some(ExportToken::TrackIndex),
        "name" | "track_name" | "stem" | "轨名" => Some(ExportToken::TrackName),
        "bpm" | "tempo" | "BPM" => Some(ExportToken::Bpm),
        "sr" | "sample_rate" | "采样率" => Some(ExportToken::SampleRate),
        "bit" | "bit_depth" | "bits" | "位深" => Some(ExportToken::BitDepth),
        "date" | "日期" => Some(ExportToken::Date),
        "ch" | "channels" | "通道数" => Some(ExportToken::Channels),
        _ => None,
    }
}

pub fn token_canonical_name(token: ExportToken) -> &'static str {
    match token {
        ExportToken::Project => "project",
        ExportToken::TrackIndex => "track_index",
        ExportToken::TrackName => "track_name",
        ExportToken::Bpm => "bpm",
        ExportToken::SampleRate => "sample_rate",
        ExportToken::BitDepth => "bit_depth",
        ExportToken::Date => "date",
        ExportToken::Channels => "channels",
    }
}

fn parse_zero_pad_width(token_raw: &str, spec: &str) -> Result<usize, NamingError> {
    let digits = spec.strip_prefix('0').unwrap_or(spec);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(NamingError::InvalidFormatSpec {
            token: token_raw.to_string(),
            spec: spec.to_string(),
        });
    }
    let width = digits
        .parse::<usize>()
        .map_err(|_| NamingError::InvalidFormatSpec {
            token: token_raw.to_string(),
            spec: spec.to_string(),
        })?;
    if width == 0 || width > 12 {
        return Err(NamingError::InvalidFormatSpec {
            token: token_raw.to_string(),
            spec: spec.to_string(),
        });
    }
    Ok(width)
}

fn format_numeric(value: u64, spec: Option<&str>, token_raw: &str) -> Result<String, NamingError> {
    match spec {
        None => Ok(value.to_string()),
        Some(s) => {
            let width = parse_zero_pad_width(token_raw, s)?;
            if s.starts_with('0') {
                Ok(format!("{value:0width$}"))
            } else {
                Ok(format!("{value:width$}"))
            }
        }
    }
}

pub fn expand_template(template: &str, meta: &StemMetadata) -> Result<String, NamingError> {
    if template.is_empty() {
        return Err(NamingError::EmptyTemplate);
    }
    let bytes = template.as_bytes();
    let mut out = String::with_capacity(template.len() + 32);
    let mut idx = 0;

    while idx < bytes.len() {
        let slice = &template[idx..];
        let Some(ch) = slice.chars().next() else {
            break;
        };
        let next_idx = idx + ch.len_utf8();

        if ch == '{' {
            if next_idx < bytes.len() && bytes[next_idx] == b'{' {
                out.push('{');
                idx = next_idx + 1;
                continue;
            }
            let Some(rel_close) = template[next_idx..].find('}') else {
                return Err(NamingError::UnclosedToken { position: idx });
            };
            let close_pos = next_idx + rel_close;
            let inside = &template[next_idx..close_pos];
            if inside.trim().is_empty() {
                return Err(NamingError::EmptyToken { position: idx });
            }
            let (token_raw, spec) = match inside.split_once(':') {
                Some((left, right)) => (left.trim(), Some(right.trim())),
                None => (inside.trim(), None),
            };
            let token = parse_token_key(token_raw).ok_or_else(|| NamingError::UnknownToken {
                token: token_raw.to_string(),
            })?;
            match token {
                ExportToken::Project => {
                    if let Some(s) = spec {
                        return Err(NamingError::InvalidFormatSpec {
                            token: token_raw.to_string(),
                            spec: s.to_string(),
                        });
                    }
                    out.push_str(&meta.project);
                }
                ExportToken::TrackName => {
                    if let Some(s) = spec {
                        return Err(NamingError::InvalidFormatSpec {
                            token: token_raw.to_string(),
                            spec: s.to_string(),
                        });
                    }
                    out.push_str(&meta.track_name);
                }
                ExportToken::Date => {
                    if let Some(s) = spec {
                        return Err(NamingError::InvalidFormatSpec {
                            token: token_raw.to_string(),
                            spec: s.to_string(),
                        });
                    }
                    out.push_str(&meta.date);
                }
                ExportToken::TrackIndex => {
                    out.push_str(&format_numeric(meta.track_index as u64, spec, token_raw)?);
                }
                ExportToken::Bpm => {
                    out.push_str(&format_numeric(meta.bpm as u64, spec, token_raw)?);
                }
                ExportToken::SampleRate => {
                    out.push_str(&format_numeric(meta.sample_rate as u64, spec, token_raw)?);
                }
                ExportToken::BitDepth => {
                    out.push_str(&format_numeric(meta.bit_depth as u64, spec, token_raw)?);
                }
                ExportToken::Channels => {
                    out.push_str(&format_numeric(meta.channels as u64, spec, token_raw)?);
                }
            }
            idx = close_pos + 1;
        } else if ch == '}' {
            if next_idx < bytes.len() && bytes[next_idx] == b'}' {
                out.push('}');
                idx = next_idx + 1;
            } else {
                return Err(NamingError::UnexpectedCloseBrace { position: idx });
            }
        } else {
            out.push(ch);
            idx = next_idx;
        }
    }

    Ok(out)
}

pub fn is_illegal_char(ch: char, platform: TargetPlatform) -> bool {
    let code = ch as u32;
    if code == 0 {
        return true;
    }
    match platform {
        TargetPlatform::Linux => ch == '/',
        TargetPlatform::MacOs => ch == '/' || ch == ':',
        TargetPlatform::Windows | TargetPlatform::CrossPlatform => {
            code <= 0x1F
                || code == 0x7F
                || matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
        }
    }
}

pub fn is_windows_reserved_name(stem: &str) -> bool {
    let trimmed = stem.trim_end_matches(|c: char| c == ' ' || c == '.');
    let base = trimmed.split('.').next().unwrap_or("");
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

pub fn neutralize_traversal(input: &str, replacement: char) -> (String, bool) {
    let mut guarded = false;
    let normalized = input.replace('\\', "/");
    if input.contains('/') || input.contains('\\') || input.contains("..") {
        guarded = true;
    }

    let mut segments = Vec::new();
    for seg in normalized.split('/') {
        if seg == ".." || seg == "." {
            guarded = true;
            continue;
        }
        if seg.is_empty() {
            continue;
        }
        if seg.contains("..") {
            guarded = true;
            let cleaned = seg.replace("..", &replacement.to_string());
            segments.push(cleaned);
        } else {
            segments.push(seg.to_string());
        }
    }

    let joined = segments.join(&replacement.to_string());
    (joined, guarded)
}

fn collapse_char(input: &str, target: char) -> String {
    let mut out = String::with_capacity(input.len());
    let mut prev_target = false;
    for ch in input.chars() {
        if ch == target {
            if !prev_target {
                out.push(ch);
                prev_target = true;
            }
        } else {
            out.push(ch);
            prev_target = false;
        }
    }
    out
}

pub fn sanitize_stem(raw: &str, policy: &SanitizePolicy) -> (String, bool, bool) {
    let (after_traversal, had_traversal_guard) = neutralize_traversal(raw, policy.replacement_char);

    let mut out = String::with_capacity(after_traversal.len());
    for ch in after_traversal.chars() {
        if is_illegal_char(ch, policy.platform) {
            out.push(policy.replacement_char);
        } else {
            out.push(ch);
        }
    }

    if policy.collapse_replacements {
        out = collapse_char(&out, policy.replacement_char);
    }

    let trimmed = out
        .trim_matches(|c: char| c.is_whitespace() || c == '.' || c == policy.replacement_char)
        .to_string();

    let mut stem = if trimmed.is_empty() {
        policy.fallback_stem.clone()
    } else {
        trimmed
    };

    let needs_reserved_check = matches!(
        policy.platform,
        TargetPlatform::Windows | TargetPlatform::CrossPlatform
    );
    let mut had_reserved_rename = false;
    if needs_reserved_check && is_windows_reserved_name(&stem) {
        had_reserved_rename = true;
        let prefix = if policy.reserved_prefix.is_empty() {
            "_"
        } else {
            policy.reserved_prefix.as_str()
        };
        stem = format!("{prefix}{stem}");
    }

    (stem, had_reserved_rename, had_traversal_guard)
}

pub fn truncate_utf8_bytes(input: &str, max_bytes: usize) -> (String, bool) {
    if input.len() <= max_bytes {
        return (input.to_string(), false);
    }
    let mut end = max_bytes;
    while end > 0 && !input.is_char_boundary(end) {
        end -= 1;
    }
    let truncated = input[..end]
        .trim_end_matches(|c: char| c.is_whitespace() || c == '.')
        .to_string();
    (truncated, true)
}

pub fn normalize_conflict_key(filename: &str, case_insensitive: bool) -> String {
    if case_insensitive {
        filename.to_lowercase()
    } else {
        filename.to_string()
    }
}

pub fn detect_conflicts(filenames: &[String], case_insensitive: bool) -> Vec<ConflictGroup> {
    let mut grouped: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (idx, name) in filenames.iter().enumerate() {
        let key = normalize_conflict_key(name, case_insensitive);
        grouped.entry(key).or_default().push(idx);
    }

    let mut conflicts = Vec::new();
    for (key, indices) in grouped {
        if indices.len() > 1 {
            let group_names = indices.iter().map(|&i| filenames[i].clone()).collect();
            conflicts.push(ConflictGroup {
                normalized_key: key,
                indices,
                filenames: group_names,
            });
        }
    }
    conflicts
}

fn normalized_extension(ext: &str) -> String {
    let trimmed = ext.trim().trim_start_matches('.');
    if trimmed.is_empty() {
        String::new()
    } else {
        format!(".{trimmed}")
    }
}

fn compose_filename(stem: &str, ext_suffix: &str) -> String {
    format!("{stem}{ext_suffix}")
}

pub fn plan_batch_export(
    template: &str,
    metas: &[StemMetadata],
    policy: &SanitizePolicy,
) -> Result<BatchExportPlan, NamingError> {
    if template.is_empty() {
        return Err(NamingError::EmptyTemplate);
    }
    if policy.fallback_stem.trim().is_empty() {
        return Err(NamingError::EmptyFallbackStem);
    }
    if policy.dedup_separator.is_empty() {
        return Err(NamingError::EmptyDedupSeparator);
    }
    if is_illegal_char(policy.replacement_char, policy.platform) {
        return Err(NamingError::InvalidReplacementChar {
            ch: policy.replacement_char,
        });
    }

    let ext_suffix = normalized_extension(&policy.extension);
    let min_required = ext_suffix.len() + 1;
    if policy.max_filename_bytes < min_required {
        return Err(NamingError::InvalidMaxBytes {
            max_bytes: policy.max_filename_bytes,
            minimum_required: min_required,
        });
    }
    let max_stem_bytes = policy.max_filename_bytes - ext_suffix.len();

    let mut pre_entries = Vec::with_capacity(metas.len());
    let mut pre_filenames = Vec::with_capacity(metas.len());

    for meta in metas {
        let raw_expanded = expand_template(template, meta)?;
        let (sanitized_stem, had_reserved_rename, had_traversal_guard) =
            sanitize_stem(&raw_expanded, policy);
        let (truncated_stem, was_truncated) = truncate_utf8_bytes(&sanitized_stem, max_stem_bytes);
        let base_stem = if truncated_stem.is_empty() {
            let (fb, _) = truncate_utf8_bytes(&policy.fallback_stem, max_stem_bytes);
            fb
        } else {
            truncated_stem
        };
        let filename = compose_filename(&base_stem, &ext_suffix);
        pre_filenames.push(filename);
        pre_entries.push((
            meta.track_index,
            raw_expanded,
            base_stem,
            was_truncated,
            had_reserved_rename,
            had_traversal_guard,
        ));
    }

    let preflight_conflicts = detect_conflicts(&pre_filenames, policy.case_insensitive_dedup);

    let mut used_keys: BTreeSet<String> = BTreeSet::new();
    let mut items = Vec::with_capacity(pre_entries.len());
    let mut final_filenames = Vec::with_capacity(pre_entries.len());

    for (
        track_index,
        raw_expanded,
        base_stem,
        base_truncated,
        had_reserved_rename,
        had_traversal_guard,
    ) in pre_entries
    {
        let initial_filename = compose_filename(&base_stem, &ext_suffix);
        let initial_key = normalize_conflict_key(&initial_filename, policy.case_insensitive_dedup);

        let (final_stem, final_filename, was_truncated, collision_suffix) = if used_keys
            .insert(initial_key)
        {
            (base_stem, initial_filename, base_truncated, None)
        } else {
            let mut found = None;
            let mut counter = 2usize;
            while counter <= 100_000 {
                let suffix = format!("{}{counter}", policy.dedup_separator);
                if suffix.len() >= max_stem_bytes {
                    return Err(NamingError::DedupOverflow { stem: base_stem });
                }
                let allowed_base = max_stem_bytes - suffix.len();
                let (prefix, truncated_for_suffix) = truncate_utf8_bytes(&base_stem, allowed_base);
                let candidate_stem = format!("{prefix}{suffix}");
                let candidate_filename = compose_filename(&candidate_stem, &ext_suffix);
                let candidate_key =
                    normalize_conflict_key(&candidate_filename, policy.case_insensitive_dedup);
                if used_keys.insert(candidate_key) {
                    found = Some((
                        candidate_stem,
                        candidate_filename,
                        base_truncated || truncated_for_suffix,
                        Some(counter),
                    ));
                    break;
                }
                counter += 1;
            }
            found.ok_or(NamingError::DedupOverflow { stem: base_stem })?
        };

        let byte_len = final_filename.len();
        final_filenames.push(final_filename.clone());
        items.push(ResolvedStem {
            track_index,
            raw_expanded,
            sanitized_stem: final_stem,
            filename: final_filename,
            byte_len,
            was_truncated,
            had_reserved_rename,
            had_traversal_guard,
            collision_suffix,
        });
    }

    let remaining_conflicts = detect_conflicts(&final_filenames, policy.case_insensitive_dedup);

    Ok(BatchExportPlan {
        items,
        preflight_conflicts,
        remaining_conflicts,
    })
}

#[cfg(test)]
mod tests;
