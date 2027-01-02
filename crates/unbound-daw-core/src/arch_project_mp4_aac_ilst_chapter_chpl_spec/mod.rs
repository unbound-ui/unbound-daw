use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const CHPL_TIMESCALE: u64 = 10_000_000;
const MS_TIMESCALE: u64 = 1_000;
const CUE_FRAMES_PER_SEC: u64 = 75;
const MAX_CHPL_ENTRIES: usize = 255;
const MAX_CHPL_TITLE_BYTES: usize = 255;
const MAX_TREF_TEXT_BYTES: usize = 65_535;
const CHPL_ATOM_FOURCC: [u8; 4] = *b"chpl";
const TREF_ATOM_FOURCC: [u8; 4] = *b"tref";
const CHAP_ATOM_FOURCC: [u8; 4] = *b"chap";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChapterRoundingMode {
    Floor,
    RoundHalfUp,
    Ceil,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChapterAtomError {
    ZeroTimescale {
        label: &'static str,
    },
    NumericOverflow {
        context: &'static str,
    },
    InvalidTimestampFormat {
        input: String,
    },
    EmptyTitle {
        index: usize,
    },
    TitleTooLong {
        index: usize,
        bytes: usize,
        max_bytes: usize,
    },
    TooManyChapters {
        count: usize,
        max_count: usize,
    },
    EmptyChapterList,
    NonMonotonicTimestamp {
        index: usize,
        previous_ticks: u64,
        current_ticks: u64,
    },
    DuplicateTimestamp {
        index: usize,
        ticks: u64,
    },
    TimestampExceedsDuration {
        index: usize,
        ticks: u64,
        duration_ticks: u64,
    },
    ChapterTooShort {
        index: usize,
        duration_ms: u64,
        min_ms: u64,
    },
    InvalidTrackId {
        track_id: u32,
    },
    InvalidBoxFormat {
        detail: String,
    },
    UnsupportedBoxVersion {
        version: u8,
    },
    InvalidUtf8 {
        index: usize,
    },
    TrackDeltaOverflow {
        index: usize,
        delta: u64,
    },
}

impl fmt::Display for ChapterAtomError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroTimescale { label } => {
                write!(f, "时间刻度不能为零：{label}")
            }
            Self::NumericOverflow { context } => {
                write!(f, "时间戳换算发生整数溢出：{context}")
            }
            Self::InvalidTimestampFormat { input } => {
                write!(f, "无效的时间戳格式：{input}")
            }
            Self::EmptyTitle { index } => {
                write!(f, "第 {index} 个章节归一化后标题为空")
            }
            Self::TitleTooLong {
                index,
                bytes,
                max_bytes,
            } => {
                write!(
                    f,
                    "第 {index} 个章节标题字节数超出上限：{bytes} > {max_bytes}"
                )
            }
            Self::TooManyChapters { count, max_count } => {
                write!(f, "章节数量超出原子上限：{count} > {max_count}")
            }
            Self::EmptyChapterList => write!(f, "章节列表不能为空"),
            Self::NonMonotonicTimestamp {
                index,
                previous_ticks,
                current_ticks,
            } => {
                write!(
                    f,
                    "第 {index} 个章节时间戳未递增：{current_ticks} < {previous_ticks}"
                )
            }
            Self::DuplicateTimestamp { index, ticks } => {
                write!(f, "第 {index} 个章节存在重复时间戳：{ticks}")
            }
            Self::TimestampExceedsDuration {
                index,
                ticks,
                duration_ticks,
            } => {
                write!(
                    f,
                    "第 {index} 个章节时间戳超出总时长：{ticks} > {duration_ticks}"
                )
            }
            Self::ChapterTooShort {
                index,
                duration_ms,
                min_ms,
            } => {
                write!(
                    f,
                    "第 {index} 个章节时长过短：{duration_ms} 毫秒 < {min_ms} 毫秒"
                )
            }
            Self::InvalidTrackId { track_id } => {
                write!(f, "无效的引用轨道编号：{track_id}")
            }
            Self::InvalidBoxFormat { detail } => {
                write!(f, "原子二进制格式无效：{detail}")
            }
            Self::UnsupportedBoxVersion { version } => {
                write!(f, "不支持的 chpl 原子版本：{version}")
            }
            Self::InvalidUtf8 { index } => {
                write!(f, "第 {index} 个章节标题包含非法 UTF-8 字节序列")
            }
            Self::TrackDeltaOverflow { index, delta } => {
                write!(f, "第 {index} 个章节轨道采样增量超出 u32 上限：{delta}")
            }
        }
    }
}

impl Error for ChapterAtomError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedTitle {
    pub text: String,
    pub original_bytes: usize,
    pub normalized_bytes: usize,
    pub truncated: bool,
    pub sanitized_controls: bool,
    pub collapsed_whitespace: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawChapterInput {
    pub start_chpl_ticks: u64,
    pub title: String,
    pub url: Option<String>,
    pub img_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanonicalChapter {
    pub index: usize,
    pub start_chpl_ticks: u64,
    pub end_chpl_ticks: Option<u64>,
    pub start_ms: u64,
    pub title: NormalizedTitle,
    pub url: Option<String>,
    pub img_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChapterPolicy {
    pub max_chapters: usize,
    pub max_title_bytes: usize,
    pub truncate_long_titles: bool,
    pub sort_by_timestamp: bool,
    pub auto_insert_intro_at_zero: bool,
    pub intro_title: String,
    pub min_chapter_duration_ms: u64,
    pub require_non_empty: bool,
    pub rounding: ChapterRoundingMode,
}

impl Default for ChapterPolicy {
    fn default() -> Self {
        Self {
            max_chapters: MAX_CHPL_ENTRIES,
            max_title_bytes: MAX_CHPL_TITLE_BYTES,
            truncate_long_titles: true,
            sort_by_timestamp: false,
            auto_insert_intro_at_zero: false,
            intro_title: String::from("开场"),
            min_chapter_duration_ms: 0,
            require_non_empty: true,
            rounding: ChapterRoundingMode::RoundHalfUp,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChapterExportSummary {
    pub chapter_count: usize,
    pub total_duration_ticks: Option<u64>,
    pub track_timescale: u64,
    pub rounding: ChapterRoundingMode,
    pub chpl_box_bytes: usize,
    pub tref_box_bytes: usize,
    pub stts_deltas: Vec<u32>,
    pub diagnostics: BTreeMap<String, usize>,
}

pub fn chpl_timescale() -> u64 {
    CHPL_TIMESCALE
}

pub fn ms_timescale() -> u64 {
    MS_TIMESCALE
}

pub fn max_chpl_entries() -> usize {
    MAX_CHPL_ENTRIES
}

pub fn max_chpl_title_bytes() -> usize {
    MAX_CHPL_TITLE_BYTES
}

pub fn max_tref_text_bytes() -> usize {
    MAX_TREF_TEXT_BYTES
}

pub fn convert_ticks_u64(
    value: u64,
    src_timescale: u64,
    dst_timescale: u64,
    rounding: ChapterRoundingMode,
) -> Result<u64, ChapterAtomError> {
    if src_timescale == 0 {
        return Err(ChapterAtomError::ZeroTimescale {
            label: "源时间刻度",
        });
    }
    if dst_timescale == 0 {
        return Err(ChapterAtomError::ZeroTimescale {
            label: "目标时间刻度",
        });
    }
    if value == 0 || src_timescale == dst_timescale {
        return Ok(value);
    }

    let num = u128::from(value)
        .checked_mul(u128::from(dst_timescale))
        .ok_or(ChapterAtomError::NumericOverflow {
            context: "分子乘法溢出",
        })?;
    let den = u128::from(src_timescale);
    let q = num / den;
    let r = num % den;
    let adjusted = match rounding {
        ChapterRoundingMode::Floor => q,
        ChapterRoundingMode::Ceil => {
            if r == 0 {
                q
            } else {
                q.checked_add(1).ok_or(ChapterAtomError::NumericOverflow {
                    context: "向上取整溢出",
                })?
            }
        }
        ChapterRoundingMode::RoundHalfUp => {
            let twice_r = r.checked_mul(2).ok_or(ChapterAtomError::NumericOverflow {
                context: "四舍五入余数溢出",
            })?;
            if twice_r >= den {
                q.checked_add(1).ok_or(ChapterAtomError::NumericOverflow {
                    context: "四舍五入进位溢出",
                })?
            } else {
                q
            }
        }
    };

    u64::try_from(adjusted).map_err(|_| ChapterAtomError::NumericOverflow {
        context: "结果超出 u64 上限",
    })
}

pub fn chpl_ticks_to_ms(
    ticks: u64,
    rounding: ChapterRoundingMode,
) -> Result<u64, ChapterAtomError> {
    convert_ticks_u64(ticks, CHPL_TIMESCALE, MS_TIMESCALE, rounding)
}

pub fn ms_to_chpl_ticks(ms: u64) -> Result<u64, ChapterAtomError> {
    convert_ticks_u64(ms, MS_TIMESCALE, CHPL_TIMESCALE, ChapterRoundingMode::Floor)
}

pub fn chpl_ticks_to_track_ticks(
    ticks: u64,
    track_timescale: u64,
    rounding: ChapterRoundingMode,
) -> Result<u64, ChapterAtomError> {
    convert_ticks_u64(ticks, CHPL_TIMESCALE, track_timescale, rounding)
}

pub fn track_ticks_to_chpl_ticks(
    track_ticks: u64,
    track_timescale: u64,
    rounding: ChapterRoundingMode,
) -> Result<u64, ChapterAtomError> {
    convert_ticks_u64(track_ticks, track_timescale, CHPL_TIMESCALE, rounding)
}

pub fn samples_to_chpl_ticks(
    samples: u64,
    sample_rate: u64,
    rounding: ChapterRoundingMode,
) -> Result<u64, ChapterAtomError> {
    convert_ticks_u64(samples, sample_rate, CHPL_TIMESCALE, rounding)
}

pub fn chpl_ticks_to_samples(
    ticks: u64,
    sample_rate: u64,
    rounding: ChapterRoundingMode,
) -> Result<u64, ChapterAtomError> {
    convert_ticks_u64(ticks, CHPL_TIMESCALE, sample_rate, rounding)
}

pub fn format_timestamp_hhmmss_ms(ms: u64) -> String {
    let total_secs = ms / 1_000;
    let millis = ms % 1_000;
    let hours = total_secs / 3_600;
    let mins = (total_secs % 3_600) / 60;
    let secs = total_secs % 60;
    format!("{hours:02}:{mins:02}:{secs:02}.{millis:03}")
}

pub fn format_podcast_timestamp(ms: u64) -> String {
    let total_secs = ms / 1_000;
    let hours = total_secs / 3_600;
    let mins = (total_secs % 3_600) / 60;
    let secs = total_secs % 60;
    if hours > 0 {
        format!("{hours:02}:{mins:02}:{secs:02}")
    } else {
        format!("{mins:02}:{secs:02}")
    }
}

pub fn parse_timestamp_to_ms(input: &str) -> Result<u64, ChapterAtomError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(ChapterAtomError::InvalidTimestampFormat {
            input: String::from(input),
        });
    }
    let (time_part, frac_part) = match trimmed.split_once('.') {
        Some((t, f)) => (t, Some(f)),
        None => (trimmed, None),
    };
    let segments: Vec<&str> = time_part.split(':').collect();
    let (hours, mins, secs) = match segments.as_slice() {
        [m, s] => (0_u64, parse_digits(m, input)?, parse_digits(s, input)?),
        [h, m, s] => (
            parse_digits(h, input)?,
            parse_digits(m, input)?,
            parse_digits(s, input)?,
        ),
        _ => {
            return Err(ChapterAtomError::InvalidTimestampFormat {
                input: String::from(input),
            });
        }
    };
    if mins >= 60 || secs >= 60 {
        return Err(ChapterAtomError::InvalidTimestampFormat {
            input: String::from(input),
        });
    }
    let millis = match frac_part {
        None => 0_u64,
        Some(f) => {
            if f.is_empty() || f.len() > 3 || !f.chars().all(|c| c.is_ascii_digit()) {
                return Err(ChapterAtomError::InvalidTimestampFormat {
                    input: String::from(input),
                });
            }
            let raw = parse_digits(f, input)?;
            match f.len() {
                1 => raw * 100,
                2 => raw * 10,
                _ => raw,
            }
        }
    };
    let total_secs = hours
        .checked_mul(3_600)
        .and_then(|v| v.checked_add(mins.checked_mul(60)?))
        .and_then(|v| v.checked_add(secs))
        .ok_or(ChapterAtomError::NumericOverflow {
            context: "时间戳秒数累加溢出",
        })?;
    total_secs
        .checked_mul(1_000)
        .and_then(|v| v.checked_add(millis))
        .ok_or(ChapterAtomError::NumericOverflow {
            context: "时间戳毫秒转换溢出",
        })
}

fn parse_digits(seg: &str, full_input: &str) -> Result<u64, ChapterAtomError> {
    if seg.is_empty() || !seg.chars().all(|c| c.is_ascii_digit()) {
        return Err(ChapterAtomError::InvalidTimestampFormat {
            input: String::from(full_input),
        });
    }
    seg.parse::<u64>()
        .map_err(|_| ChapterAtomError::InvalidTimestampFormat {
            input: String::from(full_input),
        })
}

fn is_zero_width_char(ch: char) -> bool {
    matches!(ch, '\u{200B}' | '\u{200C}' | '\u{200D}' | '\u{FEFF}')
}

pub fn normalize_chapter_title(
    index: usize,
    raw: &str,
    max_bytes: usize,
    allow_truncate: bool,
) -> Result<NormalizedTitle, ChapterAtomError> {
    let original_bytes = raw.len();
    let mut sanitized_controls = false;
    let mut collapsed_whitespace = false;
    let mut cleaned = String::with_capacity(raw.len());
    let mut pending_space = false;

    for ch in raw.chars() {
        if is_zero_width_char(ch) {
            sanitized_controls = true;
            continue;
        }
        if ch == '\r' || ch == '\n' || ch == '\t' {
            sanitized_controls = true;
            if !cleaned.is_empty() {
                if pending_space {
                    collapsed_whitespace = true;
                }
                pending_space = true;
            } else {
                collapsed_whitespace = true;
            }
            continue;
        }
        if ch.is_control() {
            sanitized_controls = true;
            continue;
        }
        if ch.is_whitespace() {
            if ch != ' ' {
                collapsed_whitespace = true;
            }
            if !cleaned.is_empty() {
                if pending_space {
                    collapsed_whitespace = true;
                }
                pending_space = true;
            } else {
                collapsed_whitespace = true;
            }
            continue;
        }
        if pending_space {
            cleaned.push(' ');
            pending_space = false;
        }
        cleaned.push(ch);
    }

    if pending_space {
        collapsed_whitespace = true;
    }

    if cleaned.is_empty() {
        return Err(ChapterAtomError::EmptyTitle { index });
    }

    let mut truncated = false;
    let final_text = if cleaned.len() > max_bytes {
        if !allow_truncate {
            return Err(ChapterAtomError::TitleTooLong {
                index,
                bytes: cleaned.len(),
                max_bytes,
            });
        }
        truncated = true;
        let mut cut = 0_usize;
        for ch in cleaned.chars() {
            let next = cut + ch.len_utf8();
            if next > max_bytes {
                break;
            }
            cut = next;
        }
        let sliced = cleaned[..cut].trim_end();
        if sliced.is_empty() {
            return Err(ChapterAtomError::EmptyTitle { index });
        }
        String::from(sliced)
    } else {
        cleaned
    };

    let normalized_bytes = final_text.len();
    Ok(NormalizedTitle {
        text: final_text,
        original_bytes,
        normalized_bytes,
        truncated,
        sanitized_controls,
        collapsed_whitespace,
    })
}

pub fn validate_and_canonicalize_chapters(
    raw_inputs: &[RawChapterInput],
    total_duration_ticks: Option<u64>,
    policy: &ChapterPolicy,
) -> Result<Vec<CanonicalChapter>, ChapterAtomError> {
    if raw_inputs.is_empty() {
        if policy.require_non_empty {
            return Err(ChapterAtomError::EmptyChapterList);
        }
        return Ok(Vec::new());
    }

    let mut working: Vec<RawChapterInput> = raw_inputs.to_vec();
    if policy.sort_by_timestamp {
        working.sort_by_key(|item| item.start_chpl_ticks);
    }

    if policy.auto_insert_intro_at_zero && working[0].start_chpl_ticks > 0 {
        working.insert(
            0,
            RawChapterInput {
                start_chpl_ticks: 0,
                title: policy.intro_title.clone(),
                url: None,
                img_url: None,
            },
        );
    }

    if working.len() > policy.max_chapters {
        return Err(ChapterAtomError::TooManyChapters {
            count: working.len(),
            max_count: policy.max_chapters,
        });
    }

    let mut canonical = Vec::with_capacity(working.len());
    for (idx, item) in working.iter().enumerate() {
        if idx > 0 {
            let prev = working[idx - 1].start_chpl_ticks;
            if item.start_chpl_ticks < prev {
                return Err(ChapterAtomError::NonMonotonicTimestamp {
                    index: idx,
                    previous_ticks: prev,
                    current_ticks: item.start_chpl_ticks,
                });
            }
            if item.start_chpl_ticks == prev {
                return Err(ChapterAtomError::DuplicateTimestamp {
                    index: idx,
                    ticks: item.start_chpl_ticks,
                });
            }
        }
        if let Some(total) = total_duration_ticks
            && item.start_chpl_ticks > total
        {
            return Err(ChapterAtomError::TimestampExceedsDuration {
                index: idx,
                ticks: item.start_chpl_ticks,
                duration_ticks: total,
            });
        }

        let normalized = normalize_chapter_title(
            idx,
            &item.title,
            policy.max_title_bytes,
            policy.truncate_long_titles,
        )?;
        let start_ms = chpl_ticks_to_ms(item.start_chpl_ticks, policy.rounding)?;
        let end_chpl_ticks = if idx + 1 < working.len() {
            Some(working[idx + 1].start_chpl_ticks)
        } else {
            total_duration_ticks
        };

        if policy.min_chapter_duration_ms > 0
            && let Some(end_ticks) = end_chpl_ticks
        {
            let span_ticks = end_ticks.saturating_sub(item.start_chpl_ticks);
            let span_ms = chpl_ticks_to_ms(span_ticks, policy.rounding)?;
            if span_ms < policy.min_chapter_duration_ms {
                return Err(ChapterAtomError::ChapterTooShort {
                    index: idx,
                    duration_ms: span_ms,
                    min_ms: policy.min_chapter_duration_ms,
                });
            }
        }

        canonical.push(CanonicalChapter {
            index: idx,
            start_chpl_ticks: item.start_chpl_ticks,
            end_chpl_ticks,
            start_ms,
            title: normalized,
            url: item.url.clone().filter(|s| !s.trim().is_empty()),
            img_url: item.img_url.clone().filter(|s| !s.trim().is_empty()),
        });
    }

    Ok(canonical)
}

pub fn encode_chpl_box(chapters: &[CanonicalChapter]) -> Result<Vec<u8>, ChapterAtomError> {
    if chapters.len() > MAX_CHPL_ENTRIES {
        return Err(ChapterAtomError::TooManyChapters {
            count: chapters.len(),
            max_count: MAX_CHPL_ENTRIES,
        });
    }

    let mut payload = Vec::with_capacity(5 + chapters.len() * 24);
    payload.extend_from_slice(&0_u32.to_be_bytes());
    let count_u8 = u8::try_from(chapters.len()).map_err(|_| ChapterAtomError::TooManyChapters {
        count: chapters.len(),
        max_count: MAX_CHPL_ENTRIES,
    })?;
    payload.push(count_u8);

    for (idx, chapter) in chapters.iter().enumerate() {
        let title_bytes = chapter.title.text.as_bytes();
        let len_u8 =
            u8::try_from(title_bytes.len()).map_err(|_| ChapterAtomError::TitleTooLong {
                index: idx,
                bytes: title_bytes.len(),
                max_bytes: MAX_CHPL_TITLE_BYTES,
            })?;
        payload.extend_from_slice(&chapter.start_chpl_ticks.to_be_bytes());
        payload.push(len_u8);
        payload.extend_from_slice(title_bytes);
    }

    let total_size =
        12_usize
            .checked_add(payload.len())
            .ok_or(ChapterAtomError::NumericOverflow {
                context: "chpl 原子长度溢出",
            })?;
    let size_u32 = u32::try_from(total_size).map_err(|_| ChapterAtomError::NumericOverflow {
        context: "chpl 原子大小超出 u32 上限",
    })?;

    let mut out = Vec::with_capacity(total_size);
    out.extend_from_slice(&size_u32.to_be_bytes());
    out.extend_from_slice(&CHPL_ATOM_FOURCC);
    out.push(1_u8);
    out.extend_from_slice(&[0_u8; 3]);
    out.extend_from_slice(&payload);
    Ok(out)
}

pub fn decode_chpl_box(bytes: &[u8]) -> Result<Vec<RawChapterInput>, ChapterAtomError> {
    if bytes.len() < 12 {
        return Err(ChapterAtomError::InvalidBoxFormat {
            detail: String::from("chpl 原子长度不足 12 字节"),
        });
    }
    let declared_size = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize;
    if declared_size != bytes.len() {
        return Err(ChapterAtomError::InvalidBoxFormat {
            detail: format!(
                "chpl 声明长度 {declared_size} 与实际长度 {} 不符",
                bytes.len()
            ),
        });
    }
    if bytes[4..8] != CHPL_ATOM_FOURCC {
        return Err(ChapterAtomError::InvalidBoxFormat {
            detail: String::from("原子标识不是 chpl"),
        });
    }
    let version = bytes[8];
    let mut cursor = match version {
        0 => 12_usize,
        1 => {
            if bytes.len() < 16 {
                return Err(ChapterAtomError::InvalidBoxFormat {
                    detail: String::from("chpl v1 缺少 reserved 字段"),
                });
            }
            16_usize
        }
        other => return Err(ChapterAtomError::UnsupportedBoxVersion { version: other }),
    };

    if cursor >= bytes.len() {
        return Err(ChapterAtomError::InvalidBoxFormat {
            detail: String::from("chpl 缺少 entry_count 字段"),
        });
    }
    let entry_count = usize::from(bytes[cursor]);
    cursor += 1;

    let mut result = Vec::with_capacity(entry_count);
    for idx in 0..entry_count {
        if cursor + 9 > bytes.len() {
            return Err(ChapterAtomError::InvalidBoxFormat {
                detail: format!("第 {idx} 个章节条目头部越界"),
            });
        }
        let ts = u64::from_be_bytes([
            bytes[cursor],
            bytes[cursor + 1],
            bytes[cursor + 2],
            bytes[cursor + 3],
            bytes[cursor + 4],
            bytes[cursor + 5],
            bytes[cursor + 6],
            bytes[cursor + 7],
        ]);
        cursor += 8;
        let title_len = usize::from(bytes[cursor]);
        cursor += 1;
        if cursor + title_len > bytes.len() {
            return Err(ChapterAtomError::InvalidBoxFormat {
                detail: format!("第 {idx} 个章节标题越界"),
            });
        }
        let title_str = std::str::from_utf8(&bytes[cursor..cursor + title_len])
            .map_err(|_| ChapterAtomError::InvalidUtf8 { index: idx })?;
        cursor += title_len;
        result.push(RawChapterInput {
            start_chpl_ticks: ts,
            title: String::from(title_str),
            url: None,
            img_url: None,
        });
    }

    if cursor != bytes.len() {
        return Err(ChapterAtomError::InvalidBoxFormat {
            detail: format!("chpl 末尾存在 {} 字节未解析数据", bytes.len() - cursor),
        });
    }

    Ok(result)
}

pub fn encode_tref_chap_box(text_track_id: u32) -> Result<Vec<u8>, ChapterAtomError> {
    if text_track_id == 0 {
        return Err(ChapterAtomError::InvalidTrackId {
            track_id: text_track_id,
        });
    }
    let mut out = Vec::with_capacity(20);
    out.extend_from_slice(&20_u32.to_be_bytes());
    out.extend_from_slice(&TREF_ATOM_FOURCC);
    out.extend_from_slice(&12_u32.to_be_bytes());
    out.extend_from_slice(&CHAP_ATOM_FOURCC);
    out.extend_from_slice(&text_track_id.to_be_bytes());
    Ok(out)
}

pub fn decode_tref_chap_box(bytes: &[u8]) -> Result<u32, ChapterAtomError> {
    if bytes.len() != 20 {
        return Err(ChapterAtomError::InvalidBoxFormat {
            detail: format!("tref/chap 原子长度必须为 20 字节，实际为 {}", bytes.len()),
        });
    }
    let outer_size = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    if outer_size != 20 || bytes[4..8] != TREF_ATOM_FOURCC {
        return Err(ChapterAtomError::InvalidBoxFormat {
            detail: String::from("外层原子不是有效的 tref"),
        });
    }
    let inner_size = u32::from_be_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
    if inner_size != 12 || bytes[12..16] != CHAP_ATOM_FOURCC {
        return Err(ChapterAtomError::InvalidBoxFormat {
            detail: String::from("内层原子不是有效的 chap 引用"),
        });
    }
    let track_id = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    if track_id == 0 {
        return Err(ChapterAtomError::InvalidTrackId { track_id });
    }
    Ok(track_id)
}

pub fn build_tref_stts_deltas(
    chapters: &[CanonicalChapter],
    total_duration_ticks: u64,
    track_timescale: u64,
    rounding: ChapterRoundingMode,
) -> Result<Vec<u32>, ChapterAtomError> {
    if chapters.is_empty() {
        return Ok(Vec::new());
    }
    if track_timescale == 0 {
        return Err(ChapterAtomError::ZeroTimescale {
            label: "轨道时间刻度",
        });
    }
    let mut deltas = Vec::with_capacity(chapters.len());
    let mut prev_pos =
        chpl_ticks_to_track_ticks(chapters[0].start_chpl_ticks, track_timescale, rounding)?;

    for (idx, chapter) in chapters.iter().enumerate() {
        let end_chpl = if idx + 1 < chapters.len() {
            chapters[idx + 1].start_chpl_ticks
        } else {
            total_duration_ticks.max(chapter.start_chpl_ticks)
        };
        let end_pos = chpl_ticks_to_track_ticks(end_chpl, track_timescale, rounding)?;
        let delta_u64 = end_pos.saturating_sub(prev_pos);
        let delta_u32 =
            u32::try_from(delta_u64).map_err(|_| ChapterAtomError::TrackDeltaOverflow {
                index: idx,
                delta: delta_u64,
            })?;
        deltas.push(delta_u32);
        prev_pos = end_pos;
    }

    Ok(deltas)
}

fn escape_ffmetadata_value(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        if matches!(ch, '=' | ';' | '#' | '\\') {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

fn escape_json_string(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {
                let code = u32::from(c);
                out.push_str(&format!("\\u{code:04x}"));
            }
            c => out.push(c),
        }
    }
    out
}

pub fn export_podcast_ffmetadata(
    chapters: &[CanonicalChapter],
    total_duration_ticks: u64,
) -> Result<String, ChapterAtomError> {
    let mut out = String::from(";FFMETADATA1\n");
    for (idx, chapter) in chapters.iter().enumerate() {
        let start_ms =
            chpl_ticks_to_ms(chapter.start_chpl_ticks, ChapterRoundingMode::RoundHalfUp)?;
        let end_chpl = match chapter.end_chpl_ticks {
            Some(v) => v,
            None => total_duration_ticks.max(chapter.start_chpl_ticks),
        };
        let end_ms = chpl_ticks_to_ms(end_chpl, ChapterRoundingMode::RoundHalfUp)?;
        let escaped_title = escape_ffmetadata_value(&chapter.title.text);
        out.push_str("[CHAPTER]\nTIMEBASE=1/1000\n");
        out.push_str(&format!("START={start_ms}\n"));
        out.push_str(&format!("END={end_ms}\n"));
        out.push_str(&format!("title={escaped_title}\n"));
        if idx + 1 < chapters.len() {
            out.push('\n');
        }
    }
    Ok(out)
}

pub fn export_podcast_json(chapters: &[CanonicalChapter]) -> Result<String, ChapterAtomError> {
    let mut out = String::from("{\"version\":\"1.2.0\",\"chapters\":[");
    for (idx, chapter) in chapters.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        let start_secs = chapter.start_ms / 1_000;
        let start_rem_ms = chapter.start_ms % 1_000;
        let escaped_title = escape_json_string(&chapter.title.text);
        out.push_str(&format!(
            "{{\"startTime\":{start_secs}.{start_rem_ms:03},\"title\":\"{escaped_title}\""
        ));
        if let Some(url) = &chapter.url {
            let escaped_url = escape_json_string(url);
            out.push_str(&format!(",\"url\":\"{escaped_url}\""));
        }
        if let Some(img) = &chapter.img_url {
            let escaped_img = escape_json_string(img);
            out.push_str(&format!(",\"img\":\"{escaped_img}\""));
        }
        out.push('}');
    }
    out.push_str("]}");
    Ok(out)
}

pub fn export_cue_sheet_chapters(
    chapters: &[CanonicalChapter],
    audio_filename: &str,
) -> Result<String, ChapterAtomError> {
    let mut out = format!("FILE \"{audio_filename}\" WAVE\n");
    for (idx, chapter) in chapters.iter().enumerate() {
        let track_num = idx + 1;
        let total_frames = convert_ticks_u64(
            chapter.start_chpl_ticks,
            CHPL_TIMESCALE,
            CUE_FRAMES_PER_SEC,
            ChapterRoundingMode::Floor,
        )?;
        let frames = total_frames % CUE_FRAMES_PER_SEC;
        let total_secs = total_frames / CUE_FRAMES_PER_SEC;
        let secs = total_secs % 60;
        let mins = total_secs / 60;
        let title = chapter.title.text.replace('"', "'");
        out.push_str(&format!(
            "  TRACK {track_num:02} AUDIO\n    TITLE \"{title}\"\n    INDEX 01 {mins:02}:{secs:02}:{frames:02}\n"
        ));
    }
    Ok(out)
}

pub fn export_chapter_tsv_report(
    chapters: &[CanonicalChapter],
    track_timescale: u64,
    rounding: ChapterRoundingMode,
) -> Result<String, ChapterAtomError> {
    let mut out = String::from("index\tstart_time\tstart_chpl_ticks\tstart_track_ticks\ttitle\n");
    for chapter in chapters {
        let ts = format_timestamp_hhmmss_ms(chapter.start_ms);
        let track_ticks =
            chpl_ticks_to_track_ticks(chapter.start_chpl_ticks, track_timescale, rounding)?;
        out.push_str(&format!(
            "{}\t{ts}\t{}\t{track_ticks}\t{}\n",
            chapter.index, chapter.start_chpl_ticks, chapter.title.text
        ));
    }
    Ok(out)
}

pub fn evaluate_chapter_export_plan(
    raw_inputs: &[RawChapterInput],
    total_duration_ticks: u64,
    track_timescale: u64,
    text_track_id: u32,
    policy: &ChapterPolicy,
) -> Result<ChapterExportSummary, ChapterAtomError> {
    let canonical =
        validate_and_canonicalize_chapters(raw_inputs, Some(total_duration_ticks), policy)?;
    let chpl_box = encode_chpl_box(&canonical)?;
    let tref_box = encode_tref_chap_box(text_track_id)?;
    let stts_deltas = build_tref_stts_deltas(
        &canonical,
        total_duration_ticks,
        track_timescale,
        policy.rounding,
    )?;

    let mut diagnostics = BTreeMap::new();
    let truncated_count = canonical.iter().filter(|c| c.title.truncated).count();
    let sanitized_count = canonical
        .iter()
        .filter(|c| c.title.sanitized_controls)
        .count();
    let collapsed_count = canonical
        .iter()
        .filter(|c| c.title.collapsed_whitespace)
        .count();
    let url_count = canonical.iter().filter(|c| c.url.is_some()).count();

    diagnostics.insert(String::from("truncated_titles"), truncated_count);
    diagnostics.insert(String::from("sanitized_controls"), sanitized_count);
    diagnostics.insert(String::from("collapsed_whitespace"), collapsed_count);
    diagnostics.insert(String::from("chapters_with_url"), url_count);

    Ok(ChapterExportSummary {
        chapter_count: canonical.len(),
        total_duration_ticks: Some(total_duration_ticks),
        track_timescale,
        rounding: policy.rounding,
        chpl_box_bytes: chpl_box.len(),
        tref_box_bytes: tref_box.len(),
        stts_deltas,
        diagnostics,
    })
}

#[cfg(test)]
mod tests;
