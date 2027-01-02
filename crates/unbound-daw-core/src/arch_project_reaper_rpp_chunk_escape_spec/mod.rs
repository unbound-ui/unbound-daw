use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_INDENT_SPACES: usize = 2;
const MAX_CHUNK_DEPTH: usize = 64;
const MAX_TOKEN_LEN: usize = 4096;
const DEFAULT_BASE64_WRAP_LEN: usize = 76;
const MAX_BASE64_LINE_LEN: usize = 128;
const MAX_STATE_CHUNK_BYTES: usize = 16 * 1024 * 1024;
const BASE64_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RppQuoteStyle {
    Unquoted,
    DoubleQuoted,
    SingleQuoted,
    BacktickQuoted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RppLineEnding {
    Lf,
    CrLf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RppChunkKind {
    Project,
    Track,
    Item,
    Source,
    Envelope,
    FxChain,
    PluginState,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RppSpecError {
    InvalidIndentWidth {
        width: usize,
    },
    InvalidIndentAlignment {
        line: usize,
        spaces: usize,
        unit: usize,
    },
    ChunkDepthExceeded {
        line: usize,
        depth: usize,
        max_depth: usize,
    },
    UnexpectedClosingBracket {
        line: usize,
    },
    UnclosedChunk {
        tag: String,
        line: usize,
    },
    EmptyChunkTag {
        line: usize,
    },
    InvalidChunkTag {
        line: usize,
        tag: String,
    },
    UnterminatedQuote {
        line: usize,
        quote: char,
    },
    InvalidQuoteEscape {
        line: usize,
        ch: char,
    },
    ControlCharInToken {
        line: usize,
        code: u32,
    },
    TokenTooLong {
        line: usize,
        len: usize,
        max_len: usize,
    },
    InvalidBase64Length {
        len: usize,
    },
    InvalidBase64Char {
        index: usize,
        ch: char,
    },
    InvalidBase64Padding {
        index: usize,
    },
    Base64LineTooLong {
        line: usize,
        len: usize,
        max_len: usize,
    },
    InvalidBase64WrapWidth {
        wrap_len: usize,
        max_len: usize,
    },
    StateChunkTooLarge {
        bytes: usize,
        max_bytes: usize,
    },
    EmptyBase64Block,
}

impl fmt::Display for RppSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidIndentWidth { width } => {
                write!(f, "缩进空格数无效：{}，必须在 1 到 8 之间", width)
            }
            Self::InvalidIndentAlignment { line, spaces, unit } => {
                write!(
                    f,
                    "第 {} 行缩进空格数 {} 未按 {} 空格对齐",
                    line, spaces, unit
                )
            }
            Self::ChunkDepthExceeded {
                line,
                depth,
                max_depth,
            } => {
                write!(
                    f,
                    "第 {} 行块嵌套深度 {} 超过上限 {}",
                    line, depth, max_depth
                )
            }
            Self::UnexpectedClosingBracket { line } => {
                write!(f, "第 {} 行出现多余的块结束符 '>'", line)
            }
            Self::UnclosedChunk { tag, line } => {
                write!(f, "第 {} 行开启的块 '<{}' 未闭合", line, tag)
            }
            Self::EmptyChunkTag { line } => {
                write!(f, "第 {} 行块标签不能为空", line)
            }
            Self::InvalidChunkTag { line, tag } => {
                write!(f, "第 {} 行块标签 '{}' 含有非法字符", line, tag)
            }
            Self::UnterminatedQuote { line, quote } => {
                write!(f, "第 {} 行引号 '{}' 未闭合", line, quote)
            }
            Self::InvalidQuoteEscape { line, ch } => {
                write!(f, "第 {} 行存在非法转义字符 '\\{}'", line, ch)
            }
            Self::ControlCharInToken { line, code } => {
                write!(f, "第 {} 行字段包含非法控制字符 (U+{:04X})", line, code)
            }
            Self::TokenTooLong { line, len, max_len } => {
                write!(f, "第 {} 行字段长度 {} 超过上限 {}", line, len, max_len)
            }
            Self::InvalidBase64Length { len } => {
                write!(f, "Base64 插件状态块有效长度 {} 不是 4 的倍数", len)
            }
            Self::InvalidBase64Char { index, ch } => {
                write!(f, "Base64 插件状态块位置 {} 存在非法字符 '{}'", index, ch)
            }
            Self::InvalidBase64Padding { index } => {
                write!(f, "Base64 插件状态块位置 {} 填充符 '=' 无效", index)
            }
            Self::Base64LineTooLong { line, len, max_len } => {
                write!(
                    f,
                    "Base64 第 {} 行长度 {} 超过单行上限 {}",
                    line, len, max_len
                )
            }
            Self::InvalidBase64WrapWidth { wrap_len, max_len } => {
                write!(
                    f,
                    "Base64 折行宽度 {} 无效，必须为 4 的倍数且不超过 {}",
                    wrap_len, max_len
                )
            }
            Self::StateChunkTooLarge { bytes, max_bytes } => {
                write!(
                    f,
                    "插件状态块解码后大小 {} 字节超过上限 {} 字节",
                    bytes, max_bytes
                )
            }
            Self::EmptyBase64Block => {
                write!(f, "Base64 插件状态块不能为空")
            }
        }
    }
}

impl std::error::Error for RppSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RppSpecConfig {
    pub indent_spaces: usize,
    pub max_depth: usize,
    pub max_token_len: usize,
    pub max_base64_line_len: usize,
    pub base64_wrap_len: usize,
    pub max_state_bytes: usize,
    pub line_ending: RppLineEnding,
}

impl Default for RppSpecConfig {
    fn default() -> Self {
        Self {
            indent_spaces: DEFAULT_INDENT_SPACES,
            max_depth: MAX_CHUNK_DEPTH,
            max_token_len: MAX_TOKEN_LEN,
            max_base64_line_len: MAX_BASE64_LINE_LEN,
            base64_wrap_len: DEFAULT_BASE64_WRAP_LEN,
            max_state_bytes: MAX_STATE_CHUNK_BYTES,
            line_ending: RppLineEnding::Lf,
        }
    }
}

impl RppSpecConfig {
    pub fn validate(&self) -> Result<(), RppSpecError> {
        if self.indent_spaces == 0 || self.indent_spaces > 8 {
            return Err(RppSpecError::InvalidIndentWidth {
                width: self.indent_spaces,
            });
        }
        if self.base64_wrap_len == 0
            || !self.base64_wrap_len.is_multiple_of(4)
            || self.base64_wrap_len > self.max_base64_line_len
        {
            return Err(RppSpecError::InvalidBase64WrapWidth {
                wrap_len: self.base64_wrap_len,
                max_len: self.max_base64_line_len,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RppToken {
    pub value: String,
    pub style: RppQuoteStyle,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RppChunkSummary {
    pub tag: String,
    pub kind: RppChunkKind,
    pub open_line: usize,
    pub close_line: usize,
    pub depth: usize,
    pub line_count: usize,
    pub attributes: BTreeMap<String, usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RppDocumentReport {
    pub max_depth_reached: usize,
    pub total_chunks: usize,
    pub chunk_counts: BTreeMap<String, usize>,
    pub plugin_state_tags: BTreeSet<String>,
    pub chunks: Vec<RppChunkSummary>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginStateChunkReport {
    pub line_count: usize,
    pub encoded_len: usize,
    pub decoded_len: usize,
    pub max_line_len: usize,
    pub padded: bool,
}

struct OpenChunkFrame {
    tag: String,
    kind: RppChunkKind,
    open_line: usize,
    depth: usize,
    attributes: BTreeMap<String, usize>,
    base64_lines: Vec<String>,
}

pub fn classify_chunk_kind(tag: &str) -> RppChunkKind {
    match tag {
        "REAPER_PROJECT" => RppChunkKind::Project,
        "TRACK" => RppChunkKind::Track,
        "ITEM" => RppChunkKind::Item,
        "SOURCE" => RppChunkKind::Source,
        "FXCHAIN" => RppChunkKind::FxChain,
        "VST" | "VST3" | "AU" | "CLAP" | "LV2" | "JS" | "DX" => RppChunkKind::PluginState,
        name if name.ends_with("ENV") || name.ends_with("ENV2") || name.ends_with("ENVLIST") => {
            RppChunkKind::Envelope
        }
        _ => RppChunkKind::Other,
    }
}

pub fn is_valid_chunk_tag(tag: &str) -> bool {
    if tag.is_empty() {
        return false;
    }
    let mut chars = tag.chars();
    match chars.next() {
        Some(ch) if ch.is_ascii_uppercase() => {}
        _ => return false,
    }
    chars.all(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit() || ch == '_' || ch == '-')
}

pub fn format_indent(depth: usize, config: &RppSpecConfig) -> Result<String, RppSpecError> {
    config.validate()?;
    Ok(" ".repeat(depth.saturating_mul(config.indent_spaces)))
}

pub fn choose_quote_style(value: &str) -> RppQuoteStyle {
    if !value.is_empty()
        && !value.starts_with('<')
        && !value.starts_with('>')
        && value
            .chars()
            .all(|ch| !ch.is_whitespace() && ch != '"' && ch != '\'' && ch != '`' && ch != '\\')
    {
        return RppQuoteStyle::Unquoted;
    }
    if !value.contains('"') {
        RppQuoteStyle::DoubleQuoted
    } else if !value.contains('\'') {
        RppQuoteStyle::SingleQuoted
    } else if !value.contains('`') {
        RppQuoteStyle::BacktickQuoted
    } else {
        RppQuoteStyle::DoubleQuoted
    }
}

pub fn escape_rpp_token(
    value: &str,
    line: usize,
    config: &RppSpecConfig,
) -> Result<RppToken, RppSpecError> {
    if value.len() > config.max_token_len {
        return Err(RppSpecError::TokenTooLong {
            line,
            len: value.len(),
            max_len: config.max_token_len,
        });
    }
    for ch in value.chars() {
        if ch.is_control() {
            return Err(RppSpecError::ControlCharInToken {
                line,
                code: ch as u32,
            });
        }
    }
    let style = choose_quote_style(value);
    let rendered = match style {
        RppQuoteStyle::Unquoted => value.to_string(),
        RppQuoteStyle::DoubleQuoted => {
            let mut out = String::with_capacity(value.len() + 2);
            out.push('"');
            for ch in value.chars() {
                if ch == '\\' || ch == '"' {
                    out.push('\\');
                }
                out.push(ch);
            }
            out.push('"');
            out
        }
        RppQuoteStyle::SingleQuoted => {
            let mut out = String::with_capacity(value.len() + 2);
            out.push('\'');
            for ch in value.chars() {
                if ch == '\\' || ch == '\'' {
                    out.push('\\');
                }
                out.push(ch);
            }
            out.push('\'');
            out
        }
        RppQuoteStyle::BacktickQuoted => {
            let mut out = String::with_capacity(value.len() + 2);
            out.push('`');
            for ch in value.chars() {
                if ch == '\\' || ch == '`' {
                    out.push('\\');
                }
                out.push(ch);
            }
            out.push('`');
            out
        }
    };
    Ok(RppToken {
        value: rendered,
        style,
    })
}

pub fn unescape_rpp_token(raw: &str, line: usize) -> Result<RppToken, RppSpecError> {
    let mut chars = raw.chars();
    let first = match chars.next() {
        Some(ch) => ch,
        None => {
            return Ok(RppToken {
                value: String::new(),
                style: RppQuoteStyle::Unquoted,
            });
        }
    };
    let (quote, style) = match first {
        '"' => ('"', RppQuoteStyle::DoubleQuoted),
        '\'' => ('\'', RppQuoteStyle::SingleQuoted),
        '`' => ('`', RppQuoteStyle::BacktickQuoted),
        _ => {
            for ch in raw.chars() {
                if ch.is_control() {
                    return Err(RppSpecError::ControlCharInToken {
                        line,
                        code: ch as u32,
                    });
                }
            }
            return Ok(RppToken {
                value: raw.to_string(),
                style: RppQuoteStyle::Unquoted,
            });
        }
    };

    let mut out = String::new();
    let mut closed = false;
    while let Some(ch) = chars.next() {
        if ch.is_control() {
            return Err(RppSpecError::ControlCharInToken {
                line,
                code: ch as u32,
            });
        }
        if ch == '\\' {
            match chars.next() {
                Some(esc) if esc == '\\' || esc == quote => out.push(esc),
                Some(esc) => {
                    return Err(RppSpecError::InvalidQuoteEscape { line, ch: esc });
                }
                None => {
                    return Err(RppSpecError::UnterminatedQuote { line, quote });
                }
            }
        } else if ch == quote {
            closed = true;
            break;
        } else {
            out.push(ch);
        }
    }
    if !closed {
        return Err(RppSpecError::UnterminatedQuote { line, quote });
    }
    Ok(RppToken { value: out, style })
}

pub fn parse_rpp_line_tokens(
    line_text: &str,
    line_no: usize,
    config: &RppSpecConfig,
) -> Result<Vec<RppToken>, RppSpecError> {
    let mut tokens = Vec::new();
    let mut chars = line_text.chars().peekable();
    while let Some(&ch) = chars.peek() {
        if ch.is_whitespace() {
            chars.next();
            continue;
        }
        if ch.is_control() {
            return Err(RppSpecError::ControlCharInToken {
                line: line_no,
                code: ch as u32,
            });
        }
        if ch == '"' || ch == '\'' || ch == '`' {
            let quote = ch;
            let style = match quote {
                '"' => RppQuoteStyle::DoubleQuoted,
                '\'' => RppQuoteStyle::SingleQuoted,
                _ => RppQuoteStyle::BacktickQuoted,
            };
            chars.next();
            let mut value = String::new();
            let mut closed = false;
            while let Some(inner) = chars.next() {
                if inner.is_control() {
                    return Err(RppSpecError::ControlCharInToken {
                        line: line_no,
                        code: inner as u32,
                    });
                }
                if inner == '\\' {
                    match chars.next() {
                        Some(esc) if esc == '\\' || esc == quote => value.push(esc),
                        Some(esc) => {
                            return Err(RppSpecError::InvalidQuoteEscape {
                                line: line_no,
                                ch: esc,
                            });
                        }
                        None => {
                            return Err(RppSpecError::UnterminatedQuote {
                                line: line_no,
                                quote,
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
                return Err(RppSpecError::UnterminatedQuote {
                    line: line_no,
                    quote,
                });
            }
            if value.len() > config.max_token_len {
                return Err(RppSpecError::TokenTooLong {
                    line: line_no,
                    len: value.len(),
                    max_len: config.max_token_len,
                });
            }
            tokens.push(RppToken { value, style });
        } else {
            let mut value = String::new();
            while let Some(&inner) = chars.peek() {
                if inner.is_whitespace() {
                    break;
                }
                if inner.is_control() {
                    return Err(RppSpecError::ControlCharInToken {
                        line: line_no,
                        code: inner as u32,
                    });
                }
                value.push(inner);
                chars.next();
            }
            if value.len() > config.max_token_len {
                return Err(RppSpecError::TokenTooLong {
                    line: line_no,
                    len: value.len(),
                    max_len: config.max_token_len,
                });
            }
            tokens.push(RppToken {
                value,
                style: RppQuoteStyle::Unquoted,
            });
        }
    }
    Ok(tokens)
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

pub fn encode_base64_lines(
    data: &[u8],
    config: &RppSpecConfig,
) -> Result<Vec<String>, RppSpecError> {
    config.validate()?;
    if data.len() > config.max_state_bytes {
        return Err(RppSpecError::StateChunkTooLarge {
            bytes: data.len(),
            max_bytes: config.max_state_bytes,
        });
    }
    if data.is_empty() {
        return Ok(Vec::new());
    }
    let mut encoded = Vec::with_capacity(data.len().div_ceil(3) * 4);
    let mut index = 0;
    while index < data.len() {
        let b0 = data[index] as u32;
        let b1 = if index + 1 < data.len() {
            data[index + 1] as u32
        } else {
            0
        };
        let b2 = if index + 2 < data.len() {
            data[index + 2] as u32
        } else {
            0
        };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        encoded.push(BASE64_ALPHABET[((triple >> 18) & 0x3F) as usize]);
        encoded.push(BASE64_ALPHABET[((triple >> 12) & 0x3F) as usize]);
        if index + 1 < data.len() {
            encoded.push(BASE64_ALPHABET[((triple >> 6) & 0x3F) as usize]);
        } else {
            encoded.push(b'=');
        }
        if index + 2 < data.len() {
            encoded.push(BASE64_ALPHABET[(triple & 0x3F) as usize]);
        } else {
            encoded.push(b'=');
        }
        index += 3;
    }
    let mut lines = Vec::new();
    for chunk in encoded.chunks(config.base64_wrap_len) {
        let line = String::from_utf8_lossy(chunk).into_owned();
        lines.push(line);
    }
    Ok(lines)
}

pub fn validate_and_decode_base64_chunk(
    lines: &[&str],
    config: &RppSpecConfig,
) -> Result<(Vec<u8>, PluginStateChunkReport), RppSpecError> {
    config.validate()?;
    if lines.is_empty() {
        return Err(RppSpecError::EmptyBase64Block);
    }
    let mut compact = Vec::new();
    let mut max_line_len = 0usize;
    let mut non_empty_lines = 0usize;
    for (idx, raw_line) in lines.iter().enumerate() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }
        non_empty_lines += 1;
        if trimmed.len() > config.max_base64_line_len {
            return Err(RppSpecError::Base64LineTooLong {
                line: idx + 1,
                len: trimmed.len(),
                max_len: config.max_base64_line_len,
            });
        }
        if trimmed.len() > max_line_len {
            max_line_len = trimmed.len();
        }
        compact.extend_from_slice(trimmed.as_bytes());
    }
    if compact.is_empty() {
        return Err(RppSpecError::EmptyBase64Block);
    }
    if !compact.len().is_multiple_of(4) {
        return Err(RppSpecError::InvalidBase64Length { len: compact.len() });
    }
    let estimated_len = (compact.len() / 4) * 3;
    if estimated_len > config.max_state_bytes.saturating_add(2) {
        return Err(RppSpecError::StateChunkTooLarge {
            bytes: estimated_len,
            max_bytes: config.max_state_bytes,
        });
    }
    let mut decoded = Vec::with_capacity(estimated_len);
    let mut padded = false;
    let mut pos = 0usize;
    while pos < compact.len() {
        let c0 = compact[pos];
        let c1 = compact[pos + 1];
        let c2 = compact[pos + 2];
        let c3 = compact[pos + 3];

        let v0 = decode_base64_value(c0).ok_or(RppSpecError::InvalidBase64Char {
            index: pos,
            ch: c0 as char,
        })?;
        let v1 = decode_base64_value(c1).ok_or(RppSpecError::InvalidBase64Char {
            index: pos + 1,
            ch: c1 as char,
        })?;

        let is_last = pos + 4 == compact.len();
        if c2 == b'=' {
            if !is_last || c3 != b'=' {
                return Err(RppSpecError::InvalidBase64Padding { index: pos + 2 });
            }
            padded = true;
            decoded.push((v0 << 2) | (v1 >> 4));
        } else {
            let v2 = decode_base64_value(c2).ok_or(RppSpecError::InvalidBase64Char {
                index: pos + 2,
                ch: c2 as char,
            })?;
            if c3 == b'=' {
                if !is_last {
                    return Err(RppSpecError::InvalidBase64Padding { index: pos + 3 });
                }
                padded = true;
                decoded.push((v0 << 2) | (v1 >> 4));
                decoded.push(((v1 & 0x0F) << 4) | (v2 >> 2));
            } else {
                let v3 = decode_base64_value(c3).ok_or(RppSpecError::InvalidBase64Char {
                    index: pos + 3,
                    ch: c3 as char,
                })?;
                decoded.push((v0 << 2) | (v1 >> 4));
                decoded.push(((v1 & 0x0F) << 4) | (v2 >> 2));
                decoded.push(((v2 & 0x03) << 6) | v3);
            }
        }
        pos += 4;
    }
    if decoded.len() > config.max_state_bytes {
        return Err(RppSpecError::StateChunkTooLarge {
            bytes: decoded.len(),
            max_bytes: config.max_state_bytes,
        });
    }
    let report = PluginStateChunkReport {
        line_count: non_empty_lines,
        encoded_len: compact.len(),
        decoded_len: decoded.len(),
        max_line_len,
        padded,
    };
    Ok((decoded, report))
}

pub fn validate_plugin_state_block(
    header_tag: &str,
    base64_lines: &[&str],
    config: &RppSpecConfig,
) -> Result<PluginStateChunkReport, RppSpecError> {
    if header_tag.is_empty() {
        return Err(RppSpecError::EmptyChunkTag { line: 1 });
    }
    if !is_valid_chunk_tag(header_tag) {
        return Err(RppSpecError::InvalidChunkTag {
            line: 1,
            tag: header_tag.to_string(),
        });
    }
    let (_bytes, report) = validate_and_decode_base64_chunk(base64_lines, config)?;
    Ok(report)
}

pub fn render_chunk_open(
    tag: &str,
    args: &[&str],
    depth: usize,
    config: &RppSpecConfig,
) -> Result<String, RppSpecError> {
    if tag.is_empty() {
        return Err(RppSpecError::EmptyChunkTag { line: 1 });
    }
    if !is_valid_chunk_tag(tag) {
        return Err(RppSpecError::InvalidChunkTag {
            line: 1,
            tag: tag.to_string(),
        });
    }
    let indent = format_indent(depth, config)?;
    let mut line = String::new();
    line.push_str(&indent);
    line.push('<');
    line.push_str(tag);
    for arg in args {
        let token = escape_rpp_token(arg, 1, config)?;
        line.push(' ');
        line.push_str(&token.value);
    }
    Ok(line)
}

pub fn render_chunk_close(depth: usize, config: &RppSpecConfig) -> Result<String, RppSpecError> {
    let mut line = format_indent(depth, config)?;
    line.push('>');
    Ok(line)
}

pub fn validate_rpp_hierarchy(
    text: &str,
    config: &RppSpecConfig,
) -> Result<RppDocumentReport, RppSpecError> {
    config.validate()?;
    let mut stack: Vec<OpenChunkFrame> = Vec::new();
    let mut chunks: Vec<RppChunkSummary> = Vec::new();
    let mut chunk_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut plugin_state_tags: BTreeSet<String> = BTreeSet::new();
    let mut max_depth_reached = 0usize;

    for (idx, raw_line) in text.lines().enumerate() {
        let line_no = idx + 1;
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        if line.trim().is_empty() {
            continue;
        }
        let leading_spaces = line.bytes().take_while(|b| *b == b' ').count();
        if !leading_spaces.is_multiple_of(config.indent_spaces) {
            return Err(RppSpecError::InvalidIndentAlignment {
                line: line_no,
                spaces: leading_spaces,
                unit: config.indent_spaces,
            });
        }
        let trimmed = line[leading_spaces..].trim_end();
        if let Some(after_lt) = trimmed.strip_prefix('<') {
            let tokens = parse_rpp_line_tokens(after_lt, line_no, config)?;
            let tag_token = tokens
                .first()
                .ok_or(RppSpecError::EmptyChunkTag { line: line_no })?;
            if !is_valid_chunk_tag(&tag_token.value) {
                return Err(RppSpecError::InvalidChunkTag {
                    line: line_no,
                    tag: tag_token.value.clone(),
                });
            }
            let next_depth = stack.len() + 1;
            if next_depth > config.max_depth {
                return Err(RppSpecError::ChunkDepthExceeded {
                    line: line_no,
                    depth: next_depth,
                    max_depth: config.max_depth,
                });
            }
            if next_depth > max_depth_reached {
                max_depth_reached = next_depth;
            }
            let kind = classify_chunk_kind(&tag_token.value);
            stack.push(OpenChunkFrame {
                tag: tag_token.value.clone(),
                kind,
                open_line: line_no,
                depth: stack.len(),
                attributes: BTreeMap::new(),
                base64_lines: Vec::new(),
            });
        } else if trimmed == ">" {
            let frame = stack
                .pop()
                .ok_or(RppSpecError::UnexpectedClosingBracket { line: line_no })?;
            if frame.kind == RppChunkKind::PluginState && !frame.base64_lines.is_empty() {
                let refs: Vec<&str> = frame.base64_lines.iter().map(String::as_str).collect();
                let _ = validate_and_decode_base64_chunk(&refs, config)?;
                plugin_state_tags.insert(frame.tag.clone());
            }
            *chunk_counts.entry(frame.tag.clone()).or_insert(0) += 1;
            chunks.push(RppChunkSummary {
                tag: frame.tag,
                kind: frame.kind,
                open_line: frame.open_line,
                close_line: line_no,
                depth: frame.depth,
                line_count: line_no.saturating_sub(frame.open_line) + 1,
                attributes: frame.attributes,
            });
        } else if let Some(top) = stack.last_mut() {
            if top.kind == RppChunkKind::PluginState {
                top.base64_lines.push(trimmed.to_string());
            } else {
                let tokens = parse_rpp_line_tokens(trimmed, line_no, config)?;
                if let Some(first) = tokens.first() {
                    *top.attributes.entry(first.value.clone()).or_insert(0) += 1;
                }
            }
        } else {
            let _ = parse_rpp_line_tokens(trimmed, line_no, config)?;
        }
    }

    if let Some(unclosed) = stack.pop() {
        return Err(RppSpecError::UnclosedChunk {
            tag: unclosed.tag,
            line: unclosed.open_line,
        });
    }

    Ok(RppDocumentReport {
        max_depth_reached,
        total_chunks: chunks.len(),
        chunk_counts,
        plugin_state_tags,
        chunks,
    })
}

#[cfg(test)]
mod tests;
