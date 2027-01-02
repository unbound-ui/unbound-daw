use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RppChunkSpecError {
    EmptyInput,
    InputTooLarge {
        actual: usize,
        limit: usize,
    },
    NestingTooDeep {
        line: usize,
        actual: usize,
        limit: usize,
    },
    UnexpectedClosingBrace {
        line: usize,
    },
    UnclosedChunk {
        tag: String,
        open_line: usize,
    },
    TooManyChunks {
        actual: usize,
        limit: usize,
    },
    TooManyProperties {
        tag: String,
        actual: usize,
        limit: usize,
    },
    InvalidChunkTag {
        line: usize,
        tag: String,
    },
    InvalidLimits {
        detail: String,
    },
    UnterminatedQuote {
        line: usize,
        quote: char,
    },
    InvalidEscapeSequence {
        line: usize,
        sequence: String,
    },
    EmptyTokenLine {
        line: usize,
    },
    InvalidBase64Character {
        line: usize,
        ch: char,
    },
    InvalidBase64Padding {
        line: usize,
    },
    InvalidBase64Length {
        line: usize,
        length: usize,
    },
    Base64BlockTooLarge {
        tag: String,
        actual: usize,
        limit: usize,
    },
    Base64LineTooLong {
        line: usize,
        actual: usize,
        limit: usize,
    },
    EmptyPluginStateBlock {
        tag: String,
        open_line: usize,
    },
    MalformedPluginHeader {
        tag: String,
        open_line: usize,
    },
}

impl fmt::Display for RppChunkSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInput => write!(f, "工程 RPP 输入文本为空"),
            Self::InputTooLarge { actual, limit } => {
                write!(f, "工程 RPP 输入字节数超出上限：{actual} > {limit}")
            }
            Self::NestingTooDeep {
                line,
                actual,
                limit,
            } => {
                write!(f, "第 {line} 行文本块嵌套深度超出上限：{actual} > {limit}")
            }
            Self::UnexpectedClosingBrace { line } => {
                write!(f, "第 {line} 行出现多余的块结束符 >")
            }
            Self::UnclosedChunk { tag, open_line } => {
                write!(f, "第 {open_line} 行打开的文本块 <{tag}> 未正确闭合")
            }
            Self::TooManyChunks { actual, limit } => {
                write!(f, "文本块总数超出上限：{actual} > {limit}")
            }
            Self::TooManyProperties { tag, actual, limit } => {
                write!(f, "文本块 <{tag}> 属性行数超出上限：{actual} > {limit}")
            }
            Self::InvalidChunkTag { line, tag } => {
                write!(f, "第 {line} 行存在非法文本块标签：{tag}")
            }
            Self::InvalidLimits { detail } => {
                write!(f, "解析限制配置非法：{detail}")
            }
            Self::UnterminatedQuote { line, quote } => {
                write!(f, "第 {line} 行存在未闭合的引号：{quote}")
            }
            Self::InvalidEscapeSequence { line, sequence } => {
                write!(f, "第 {line} 行存在非法转义序列：{sequence}")
            }
            Self::EmptyTokenLine { line } => {
                write!(f, "第 {line} 行不包含有效词元")
            }
            Self::InvalidBase64Character { line, ch } => {
                write!(f, "第 {line} 行 Base64 状态块包含非法字符：{ch}")
            }
            Self::InvalidBase64Padding { line } => {
                write!(f, "第 {line} 行 Base64 状态块填充符边界非法")
            }
            Self::InvalidBase64Length { line, length } => {
                write!(f, "第 {line} 行 Base64 状态块总长度非法：{length}")
            }
            Self::Base64BlockTooLarge { tag, actual, limit } => {
                write!(f, "插件块 <{tag}> 解码后字节数超出上限：{actual} > {limit}")
            }
            Self::Base64LineTooLong {
                line,
                actual,
                limit,
            } => {
                write!(
                    f,
                    "第 {line} 行 Base64 单行字符数超出上限：{actual} > {limit}"
                )
            }
            Self::EmptyPluginStateBlock { tag, open_line } => {
                write!(f, "第 {open_line} 行插件块 <{tag}> 缺少 Base64 状态载荷")
            }
            Self::MalformedPluginHeader { tag, open_line } => {
                write!(f, "第 {open_line} 行插件块 <{tag}> 头信息不完整")
            }
        }
    }
}

impl Error for RppChunkSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RppParseLimits {
    pub max_input_bytes: usize,
    pub max_nesting_depth: usize,
    pub max_chunks: usize,
    pub max_properties_per_chunk: usize,
    pub max_base64_decoded_bytes: usize,
    pub max_base64_line_chars: usize,
    pub require_plugin_state_payload: bool,
}

impl Default for RppParseLimits {
    fn default() -> Self {
        Self {
            max_input_bytes: 16 * 1024 * 1024,
            max_nesting_depth: 32,
            max_chunks: 10_000,
            max_properties_per_chunk: 4_096,
            max_base64_decoded_bytes: 8 * 1024 * 1024,
            max_base64_line_chars: 128,
            require_plugin_state_payload: false,
        }
    }
}

impl RppParseLimits {
    pub fn validate(&self) -> Result<(), RppChunkSpecError> {
        if self.max_input_bytes == 0 {
            return Err(RppChunkSpecError::InvalidLimits {
                detail: String::from("最大输入字节数必须大于 0"),
            });
        }
        if self.max_nesting_depth == 0 {
            return Err(RppChunkSpecError::InvalidLimits {
                detail: String::from("最大嵌套深度必须大于 0"),
            });
        }
        if self.max_chunks == 0 {
            return Err(RppChunkSpecError::InvalidLimits {
                detail: String::from("最大文本块数量必须大于 0"),
            });
        }
        if self.max_properties_per_chunk == 0 {
            return Err(RppChunkSpecError::InvalidLimits {
                detail: String::from("单块最大属性行数必须大于 0"),
            });
        }
        if self.max_base64_decoded_bytes == 0 {
            return Err(RppChunkSpecError::InvalidLimits {
                detail: String::from("Base64 解码上限必须大于 0"),
            });
        }
        if self.max_base64_line_chars < 4 {
            return Err(RppChunkSpecError::InvalidLimits {
                detail: String::from("Base64 单行字符上限至少为 4"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RppQuoteStyle {
    Unquoted,
    DoubleQuoted,
    SingleQuoted,
    BacktickQuoted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuoteNormalizationMode {
    PreserveMinimal,
    AlwaysDoubleQuote,
    ReaperCompatible,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RppToken {
    pub value: String,
    pub quote_style: RppQuoteStyle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RppPluginFormat {
    Vst2,
    Vst3,
    Clap,
    Au,
    Jsfx,
    Unknown,
}

impl RppPluginFormat {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Vst2 => "VST",
            Self::Vst3 => "VST3",
            Self::Clap => "CLAP",
            Self::Au => "AU",
            Self::Jsfx => "JS",
            Self::Unknown => "UNKNOWN",
        }
    }

    pub fn from_tag(tag: &str) -> Self {
        match tag {
            "VST" => Self::Vst2,
            "VST3" => Self::Vst3,
            "CLAP" => Self::Clap,
            "AU" => Self::Au,
            "JS" => Self::Jsfx,
            _ => Self::Unknown,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Base64StateKind {
    VstChunk,
    Vst3State,
    ClapState,
    AuState,
    GenericBinary,
}

impl Base64StateKind {
    pub fn from_format(format: RppPluginFormat) -> Self {
        match format {
            RppPluginFormat::Vst2 => Self::VstChunk,
            RppPluginFormat::Vst3 => Self::Vst3State,
            RppPluginFormat::Clap => Self::ClapState,
            RppPluginFormat::Au => Self::AuState,
            RppPluginFormat::Jsfx | RppPluginFormat::Unknown => Self::GenericBinary,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginStateChunk {
    pub kind: Base64StateKind,
    pub plugin_format: RppPluginFormat,
    pub raw_lines: Vec<String>,
    pub canonical_base64: String,
    pub decoded_len: usize,
    pub padding_bytes: usize,
    pub checksum_fnv1a: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RppProperty {
    pub line_number: usize,
    pub key: String,
    pub tokens: Vec<RppToken>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RppChunk {
    pub tag: String,
    pub open_line: usize,
    pub close_line: usize,
    pub depth: usize,
    pub header_tokens: Vec<RppToken>,
    pub properties: Vec<RppProperty>,
    pub children: Vec<RppChunk>,
    pub plugin_state: Option<PluginStateChunk>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RppDocument {
    pub root: RppChunk,
    pub total_chunks: usize,
    pub max_depth_seen: usize,
    pub total_properties: usize,
    pub plugin_state_count: usize,
    pub tag_counts: BTreeMap<String, usize>,
    pub referenced_plugin_formats: BTreeSet<String>,
    pub fingerprint_fnv1a: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RppBoundaryAudit {
    pub total_chunks: usize,
    pub max_depth_seen: usize,
    pub total_properties: usize,
    pub plugin_state_count: usize,
    pub total_decoded_state_bytes: usize,
    pub tag_counts: BTreeMap<String, usize>,
    pub plugin_formats: BTreeSet<String>,
    pub fingerprint_fnv1a: u64,
}

struct OpenChunkFrame {
    chunk: RppChunk,
    base64_lines: Vec<(usize, String)>,
}

pub fn is_valid_chunk_tag(tag: &str) -> bool {
    let mut chars = tag.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_ascii_uppercase() {
        return false;
    }
    chars.all(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit() || ch == '_')
}

pub fn is_plugin_state_tag(tag: &str) -> bool {
    matches!(tag, "VST" | "VST3" | "CLAP" | "AU")
}

pub fn escape_rpp_string(value: &str, delimiter: char) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == delimiter => {
                out.push('\\');
                out.push(c);
            }
            c => out.push(c),
        }
    }
    out
}

pub fn unescape_rpp_string(value: &str, line_number: usize) -> Result<String, RppChunkSpecError> {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            let Some(next) = chars.next() else {
                return Err(RppChunkSpecError::InvalidEscapeSequence {
                    line: line_number,
                    sequence: String::from("\\"),
                });
            };
            match next {
                '\\' => out.push('\\'),
                '"' => out.push('"'),
                '\'' => out.push('\''),
                '`' => out.push('`'),
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                other => {
                    let mut seq = String::from("\\");
                    seq.push(other);
                    return Err(RppChunkSpecError::InvalidEscapeSequence {
                        line: line_number,
                        sequence: seq,
                    });
                }
            }
        } else {
            out.push(ch);
        }
    }
    Ok(out)
}

pub fn tokenize_rpp_line(
    line_text: &str,
    line_number: usize,
) -> Result<Vec<RppToken>, RppChunkSpecError> {
    let mut tokens = Vec::new();
    let mut chars = line_text.chars().peekable();
    while let Some(&ch) = chars.peek() {
        if ch.is_ascii_whitespace() {
            chars.next();
            continue;
        }
        if ch == '"' || ch == '\'' || ch == '`' {
            let quote = ch;
            chars.next();
            let mut value = String::new();
            let mut closed = false;
            while let Some(inner) = chars.next() {
                if inner == '\\' {
                    let Some(escaped) = chars.next() else {
                        return Err(RppChunkSpecError::InvalidEscapeSequence {
                            line: line_number,
                            sequence: String::from("\\"),
                        });
                    };
                    match escaped {
                        '\\' => value.push('\\'),
                        '"' => value.push('"'),
                        '\'' => value.push('\''),
                        '`' => value.push('`'),
                        'n' => value.push('\n'),
                        'r' => value.push('\r'),
                        't' => value.push('\t'),
                        other => {
                            let mut seq = String::from("\\");
                            seq.push(other);
                            return Err(RppChunkSpecError::InvalidEscapeSequence {
                                line: line_number,
                                sequence: seq,
                            });
                        }
                    }
                } else if inner == quote {
                    closed = true;
                    break;
                } else {
                    value.push(inner);
                }
            }
            if !closed {
                return Err(RppChunkSpecError::UnterminatedQuote {
                    line: line_number,
                    quote,
                });
            }
            let quote_style = match quote {
                '"' => RppQuoteStyle::DoubleQuoted,
                '\'' => RppQuoteStyle::SingleQuoted,
                _ => RppQuoteStyle::BacktickQuoted,
            };
            tokens.push(RppToken { value, quote_style });
        } else {
            let mut value = String::new();
            while let Some(&inner) = chars.peek() {
                if inner.is_ascii_whitespace() {
                    break;
                }
                if inner == '\\' {
                    chars.next();
                    let Some(escaped) = chars.next() else {
                        return Err(RppChunkSpecError::InvalidEscapeSequence {
                            line: line_number,
                            sequence: String::from("\\"),
                        });
                    };
                    match escaped {
                        '\\' => value.push('\\'),
                        '"' => value.push('"'),
                        '\'' => value.push('\''),
                        '`' => value.push('`'),
                        'n' => value.push('\n'),
                        'r' => value.push('\r'),
                        't' => value.push('\t'),
                        other => {
                            let mut seq = String::from("\\");
                            seq.push(other);
                            return Err(RppChunkSpecError::InvalidEscapeSequence {
                                line: line_number,
                                sequence: seq,
                            });
                        }
                    }
                } else {
                    value.push(inner);
                    chars.next();
                }
            }
            tokens.push(RppToken {
                value,
                quote_style: RppQuoteStyle::Unquoted,
            });
        }
    }
    if tokens.is_empty() {
        return Err(RppChunkSpecError::EmptyTokenLine { line: line_number });
    }
    Ok(tokens)
}

fn needs_quoting(value: &str) -> bool {
    if value.is_empty() {
        return true;
    }
    value.chars().any(|ch| {
        ch.is_ascii_whitespace()
            || ch == '"'
            || ch == '\''
            || ch == '`'
            || ch == '\\'
            || ch == '<'
            || ch == '>'
    })
}

pub fn format_rpp_token(value: &str, mode: QuoteNormalizationMode) -> String {
    match mode {
        QuoteNormalizationMode::AlwaysDoubleQuote => {
            let escaped = escape_rpp_string(value, '"');
            format!("\"{escaped}\"")
        }
        QuoteNormalizationMode::PreserveMinimal => {
            if needs_quoting(value) {
                let escaped = escape_rpp_string(value, '"');
                format!("\"{escaped}\"")
            } else {
                String::from(value)
            }
        }
        QuoteNormalizationMode::ReaperCompatible => {
            if !needs_quoting(value) {
                return String::from(value);
            }
            let has_double = value.contains('"');
            let has_single = value.contains('\'');
            if has_double && !has_single && !value.contains('\\') {
                format!("'{value}'")
            } else if has_double && has_single && !value.contains('`') && !value.contains('\\') {
                format!("`{value}`")
            } else {
                let escaped = escape_rpp_string(value, '"');
                format!("\"{escaped}\"")
            }
        }
    }
}

fn decode_base64_value(byte: u8) -> Option<u8> {
    match byte {
        b'A'..=b'Z' => Some(byte - b'A'),
        b'a'..=b'z' => Some(byte - b'a' + 26),
        b'0'..=b'9' => Some(byte - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn fnv1a_bytes(bytes: &[u8]) -> u64 {
    fnv1a_update(0xcbf2_9ce4_8422_2325, bytes)
}

pub fn encode_base64_lines(data: &[u8], line_width: usize) -> Vec<String> {
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut encoded = String::with_capacity(data.len().div_ceil(3) * 4);
    let mut index = 0;
    while index < data.len() {
        let b0 = data[index];
        let b1 = if index + 1 < data.len() {
            data[index + 1]
        } else {
            0
        };
        let b2 = if index + 2 < data.len() {
            data[index + 2]
        } else {
            0
        };
        let n = (u32::from(b0) << 16) | (u32::from(b1) << 8) | u32::from(b2);
        encoded.push(alphabet[((n >> 18) & 0x3f) as usize] as char);
        encoded.push(alphabet[((n >> 12) & 0x3f) as usize] as char);
        if index + 1 < data.len() {
            encoded.push(alphabet[((n >> 6) & 0x3f) as usize] as char);
        } else {
            encoded.push('=');
        }
        if index + 2 < data.len() {
            encoded.push(alphabet[(n & 0x3f) as usize] as char);
        } else {
            encoded.push('=');
        }
        index += 3;
    }
    if encoded.is_empty() {
        return Vec::new();
    }
    let width = line_width.max(4);
    let bytes = encoded.as_bytes();
    let mut lines = Vec::new();
    let mut pos = 0;
    while pos < bytes.len() {
        let end = (pos + width).min(bytes.len());
        let slice = String::from_utf8_lossy(&bytes[pos..end]).into_owned();
        lines.push(slice);
        pos = end;
    }
    lines
}

pub fn validate_and_decode_base64_lines(
    tag: &str,
    open_line: usize,
    lines: &[(usize, String)],
    limits: &RppParseLimits,
) -> Result<(Vec<u8>, String, usize, u64), RppChunkSpecError> {
    if lines.is_empty() {
        return Err(RppChunkSpecError::EmptyPluginStateBlock {
            tag: String::from(tag),
            open_line,
        });
    }
    let mut canonical = String::new();
    let mut padding_started = false;
    let mut padding_count = 0usize;
    let mut last_line_num = open_line;
    for (line_num, raw) in lines {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        last_line_num = *line_num;
        let char_count = trimmed.chars().count();
        if char_count > limits.max_base64_line_chars {
            return Err(RppChunkSpecError::Base64LineTooLong {
                line: *line_num,
                actual: char_count,
                limit: limits.max_base64_line_chars,
            });
        }
        for ch in trimmed.chars() {
            if ch == '=' {
                padding_started = true;
                padding_count += 1;
                if padding_count > 2 {
                    return Err(RppChunkSpecError::InvalidBase64Padding { line: *line_num });
                }
                canonical.push(ch);
            } else if ch.is_ascii() && decode_base64_value(ch as u8).is_some() {
                if padding_started {
                    return Err(RppChunkSpecError::InvalidBase64Padding { line: *line_num });
                }
                canonical.push(ch);
            } else {
                return Err(RppChunkSpecError::InvalidBase64Character {
                    line: *line_num,
                    ch,
                });
            }
        }
    }
    if canonical.is_empty() {
        return Err(RppChunkSpecError::EmptyPluginStateBlock {
            tag: String::from(tag),
            open_line,
        });
    }
    if !canonical.len().is_multiple_of(4) {
        return Err(RppChunkSpecError::InvalidBase64Length {
            line: last_line_num,
            length: canonical.len(),
        });
    }
    let expected_decoded = (canonical.len() / 4) * 3 - padding_count;
    if expected_decoded > limits.max_base64_decoded_bytes {
        return Err(RppChunkSpecError::Base64BlockTooLarge {
            tag: String::from(tag),
            actual: expected_decoded,
            limit: limits.max_base64_decoded_bytes,
        });
    }
    let bytes = canonical.as_bytes();
    let mut decoded = Vec::with_capacity(expected_decoded);
    let mut idx = 0;
    while idx < bytes.len() {
        let Some(v0) = decode_base64_value(bytes[idx]) else {
            return Err(RppChunkSpecError::InvalidBase64Padding {
                line: last_line_num,
            });
        };
        let Some(v1) = decode_base64_value(bytes[idx + 1]) else {
            return Err(RppChunkSpecError::InvalidBase64Padding {
                line: last_line_num,
            });
        };
        decoded.push((v0 << 2) | (v1 >> 4));
        if bytes[idx + 2] != b'=' {
            let Some(v2) = decode_base64_value(bytes[idx + 2]) else {
                return Err(RppChunkSpecError::InvalidBase64Padding {
                    line: last_line_num,
                });
            };
            decoded.push((v1 << 4) | (v2 >> 2));
            if bytes[idx + 3] != b'=' {
                let Some(v3) = decode_base64_value(bytes[idx + 3]) else {
                    return Err(RppChunkSpecError::InvalidBase64Padding {
                        line: last_line_num,
                    });
                };
                decoded.push((v2 << 6) | v3);
            }
        } else if bytes[idx + 3] != b'=' {
            return Err(RppChunkSpecError::InvalidBase64Padding {
                line: last_line_num,
            });
        }
        idx += 4;
    }
    let checksum = fnv1a_bytes(&decoded);
    Ok((decoded, canonical, padding_count, checksum))
}

fn looks_like_plugin_property(trimmed: &str) -> bool {
    if trimmed.contains(' ') || trimmed.contains('\t') {
        return true;
    }
    if trimmed.starts_with('"') || trimmed.starts_with('\'') || trimmed.starts_with('`') {
        return true;
    }
    false
}

fn finalize_chunk_plugin_state(
    frame: &mut OpenChunkFrame,
    limits: &RppParseLimits,
) -> Result<(), RppChunkSpecError> {
    if !is_plugin_state_tag(&frame.chunk.tag) {
        return Ok(());
    }
    if frame.chunk.header_tokens.is_empty() {
        return Err(RppChunkSpecError::MalformedPluginHeader {
            tag: frame.chunk.tag.clone(),
            open_line: frame.chunk.open_line,
        });
    }
    if frame.base64_lines.is_empty() {
        if limits.require_plugin_state_payload {
            return Err(RppChunkSpecError::EmptyPluginStateBlock {
                tag: frame.chunk.tag.clone(),
                open_line: frame.chunk.open_line,
            });
        }
        return Ok(());
    }
    let (decoded, canonical, padding_bytes, checksum) = validate_and_decode_base64_lines(
        &frame.chunk.tag,
        frame.chunk.open_line,
        &frame.base64_lines,
        limits,
    )?;
    let plugin_format = RppPluginFormat::from_format_tag(&frame.chunk.tag);
    let raw_lines = frame
        .base64_lines
        .iter()
        .map(|(_, line)| line.trim().to_owned())
        .collect();
    frame.chunk.plugin_state = Some(PluginStateChunk {
        kind: Base64StateKind::from_format(plugin_format),
        plugin_format,
        raw_lines,
        canonical_base64: canonical,
        decoded_len: decoded.len(),
        padding_bytes,
        checksum_fnv1a: checksum,
    });
    Ok(())
}

impl RppPluginFormat {
    fn from_format_tag(tag: &str) -> Self {
        Self::from_tag(tag)
    }
}

fn hash_chunk(chunk: &RppChunk, mut hash: u64) -> u64 {
    hash = fnv1a_update(hash, b"<");
    hash = fnv1a_update(hash, chunk.tag.as_bytes());
    for token in &chunk.header_tokens {
        hash = fnv1a_update(hash, b"|");
        hash = fnv1a_update(hash, token.value.as_bytes());
    }
    for prop in &chunk.properties {
        hash = fnv1a_update(hash, b";");
        hash = fnv1a_update(hash, prop.key.as_bytes());
        for token in &prop.tokens {
            hash = fnv1a_update(hash, b":");
            hash = fnv1a_update(hash, token.value.as_bytes());
        }
    }
    if let Some(state) = &chunk.plugin_state {
        hash = fnv1a_update(hash, b"#");
        hash = fnv1a_update(hash, state.checksum_fnv1a.to_le_bytes().as_slice());
    }
    for child in &chunk.children {
        hash = hash_chunk(child, hash);
    }
    fnv1a_update(hash, b">")
}

fn collect_stats(
    chunk: &RppChunk,
    total_chunks: &mut usize,
    max_depth: &mut usize,
    total_props: &mut usize,
    state_count: &mut usize,
    tag_counts: &mut BTreeMap<String, usize>,
    formats: &mut BTreeSet<String>,
) {
    *total_chunks += 1;
    if chunk.depth > *max_depth {
        *max_depth = chunk.depth;
    }
    *total_props += chunk.properties.len();
    *tag_counts.entry(chunk.tag.clone()).or_insert(0) += 1;
    if let Some(state) = &chunk.plugin_state {
        *state_count += 1;
        formats.insert(String::from(state.plugin_format.as_str()));
    } else if is_plugin_state_tag(&chunk.tag) {
        formats.insert(String::from(RppPluginFormat::from_tag(&chunk.tag).as_str()));
    }
    for child in &chunk.children {
        collect_stats(
            child,
            total_chunks,
            max_depth,
            total_props,
            state_count,
            tag_counts,
            formats,
        );
    }
}

pub fn parse_rpp_document(
    input: &str,
    limits: &RppParseLimits,
) -> Result<RppDocument, RppChunkSpecError> {
    limits.validate()?;
    let normalized = input.strip_prefix('\u{feff}').unwrap_or(input);
    if normalized.trim().is_empty() {
        return Err(RppChunkSpecError::EmptyInput);
    }
    if normalized.len() > limits.max_input_bytes {
        return Err(RppChunkSpecError::InputTooLarge {
            actual: normalized.len(),
            limit: limits.max_input_bytes,
        });
    }

    let mut stack: Vec<OpenChunkFrame> = Vec::new();
    let mut roots: Vec<RppChunk> = Vec::new();
    let mut chunk_counter = 0usize;

    for (idx, raw_line) in normalized.lines().enumerate() {
        let line_num = idx + 1;
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(after_open) = trimmed.strip_prefix('<') {
            if after_open.trim().is_empty() {
                return Err(RppChunkSpecError::InvalidChunkTag {
                    line: line_num,
                    tag: String::new(),
                });
            }
            let tokens = tokenize_rpp_line(after_open, line_num)?;
            let tag = tokens[0].value.clone();
            if !is_valid_chunk_tag(&tag) {
                return Err(RppChunkSpecError::InvalidChunkTag {
                    line: line_num,
                    tag,
                });
            }
            chunk_counter += 1;
            if chunk_counter > limits.max_chunks {
                return Err(RppChunkSpecError::TooManyChunks {
                    actual: chunk_counter,
                    limit: limits.max_chunks,
                });
            }
            let depth = stack.len();
            if depth + 1 > limits.max_nesting_depth {
                return Err(RppChunkSpecError::NestingTooDeep {
                    line: line_num,
                    actual: depth + 1,
                    limit: limits.max_nesting_depth,
                });
            }
            let header_tokens = tokens.into_iter().skip(1).collect();
            stack.push(OpenChunkFrame {
                chunk: RppChunk {
                    tag,
                    open_line: line_num,
                    close_line: line_num,
                    depth,
                    header_tokens,
                    properties: Vec::new(),
                    children: Vec::new(),
                    plugin_state: None,
                },
                base64_lines: Vec::new(),
            });
        } else if trimmed == ">" {
            let Some(mut frame) = stack.pop() else {
                return Err(RppChunkSpecError::UnexpectedClosingBrace { line: line_num });
            };
            frame.chunk.close_line = line_num;
            finalize_chunk_plugin_state(&mut frame, limits)?;
            if let Some(parent) = stack.last_mut() {
                parent.chunk.children.push(frame.chunk);
            } else {
                roots.push(frame.chunk);
            }
        } else {
            let Some(top) = stack.last_mut() else {
                return Err(RppChunkSpecError::UnexpectedClosingBrace { line: line_num });
            };
            if is_plugin_state_tag(&top.chunk.tag) && !looks_like_plugin_property(trimmed) {
                top.base64_lines.push((line_num, String::from(trimmed)));
            } else {
                if top.chunk.properties.len() + 1 > limits.max_properties_per_chunk {
                    return Err(RppChunkSpecError::TooManyProperties {
                        tag: top.chunk.tag.clone(),
                        actual: top.chunk.properties.len() + 1,
                        limit: limits.max_properties_per_chunk,
                    });
                }
                let tokens = tokenize_rpp_line(trimmed, line_num)?;
                let key = tokens[0].value.clone();
                top.chunk.properties.push(RppProperty {
                    line_number: line_num,
                    key,
                    tokens,
                });
            }
        }
    }

    if let Some(unclosed) = stack.pop() {
        return Err(RppChunkSpecError::UnclosedChunk {
            tag: unclosed.chunk.tag,
            open_line: unclosed.chunk.open_line,
        });
    }

    let Some(root) = roots.into_iter().next() else {
        return Err(RppChunkSpecError::EmptyInput);
    };

    let mut total_chunks = 0;
    let mut max_depth_seen = 0;
    let mut total_properties = 0;
    let mut plugin_state_count = 0;
    let mut tag_counts = BTreeMap::new();
    let mut referenced_plugin_formats = BTreeSet::new();
    collect_stats(
        &root,
        &mut total_chunks,
        &mut max_depth_seen,
        &mut total_properties,
        &mut plugin_state_count,
        &mut tag_counts,
        &mut referenced_plugin_formats,
    );
    let fingerprint_fnv1a = hash_chunk(&root, 0xcbf2_9ce4_8422_2325);

    Ok(RppDocument {
        root,
        total_chunks,
        max_depth_seen,
        total_properties,
        plugin_state_count,
        tag_counts,
        referenced_plugin_formats,
        fingerprint_fnv1a,
    })
}

fn render_chunk(
    chunk: &RppChunk,
    quote_mode: QuoteNormalizationMode,
    base64_line_width: usize,
    out: &mut String,
) {
    let indent = "  ".repeat(chunk.depth);
    out.push_str(&indent);
    out.push('<');
    out.push_str(&chunk.tag);
    for token in &chunk.header_tokens {
        out.push(' ');
        out.push_str(&format_rpp_token(&token.value, quote_mode));
    }
    out.push('\n');
    let inner_indent = "  ".repeat(chunk.depth + 1);
    for prop in &chunk.properties {
        out.push_str(&inner_indent);
        for (i, token) in prop.tokens.iter().enumerate() {
            if i > 0 {
                out.push(' ');
            }
            out.push_str(&format_rpp_token(&token.value, quote_mode));
        }
        out.push('\n');
    }
    if let Some(state) = &chunk.plugin_state {
        let width = base64_line_width.max(4);
        let raw_bytes = state.canonical_base64.as_bytes();
        let mut pos = 0;
        while pos < raw_bytes.len() {
            let end = (pos + width).min(raw_bytes.len());
            out.push_str(&inner_indent);
            out.push_str(&String::from_utf8_lossy(&raw_bytes[pos..end]));
            out.push('\n');
            pos = end;
        }
    }
    for child in &chunk.children {
        render_chunk(child, quote_mode, base64_line_width, out);
    }
    out.push_str(&indent);
    out.push_str(">\n");
}

pub fn render_canonical_rpp(
    doc: &RppDocument,
    quote_mode: QuoteNormalizationMode,
    base64_line_width: usize,
) -> String {
    let mut out = String::new();
    render_chunk(&doc.root, quote_mode, base64_line_width, &mut out);
    out
}

pub fn collect_chunks_by_tag<'a>(root: &'a RppChunk, tag: &str) -> Vec<&'a RppChunk> {
    let mut found = Vec::new();
    if root.tag == tag {
        found.push(root);
    }
    for child in &root.children {
        found.extend(collect_chunks_by_tag(child, tag));
    }
    found
}

fn sum_decoded_state_bytes(chunk: &RppChunk) -> usize {
    let own = chunk.plugin_state.as_ref().map_or(0, |s| s.decoded_len);
    let children_sum: usize = chunk.children.iter().map(sum_decoded_state_bytes).sum();
    own + children_sum
}

pub fn audit_document_boundaries(doc: &RppDocument) -> RppBoundaryAudit {
    RppBoundaryAudit {
        total_chunks: doc.total_chunks,
        max_depth_seen: doc.max_depth_seen,
        total_properties: doc.total_properties,
        plugin_state_count: doc.plugin_state_count,
        total_decoded_state_bytes: sum_decoded_state_bytes(&doc.root),
        tag_counts: doc.tag_counts.clone(),
        plugin_formats: doc.referenced_plugin_formats.clone(),
        fingerprint_fnv1a: doc.fingerprint_fnv1a,
    }
}

#[cfg(test)]
mod tests;
