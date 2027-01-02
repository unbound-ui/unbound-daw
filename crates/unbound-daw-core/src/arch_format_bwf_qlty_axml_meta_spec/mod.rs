use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const RIFF_MAX_BYTES: u64 = 0xFFFF_FFFF;
const DEFAULT_MAX_QLTY_BYTES: u64 = 4 * 1024 * 1024;
const DEFAULT_MAX_AXML_BYTES: u64 = 32 * 1024 * 1024;
const DEFAULT_MAX_TOTAL_META_BYTES: u64 = 36 * 1024 * 1024;
const DEFAULT_MAX_QUALITY_EVENTS: usize = 65_536;
const DEFAULT_MAX_COMMENT_BYTES: usize = 256;
const DEFAULT_MIN_QLTY_BYTES: u64 = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BwfChunkKind {
    Qlty,
    Axml,
}

impl BwfChunkKind {
    pub fn as_fourcc(self) -> &'static str {
        match self {
            Self::Qlty => "qlty",
            Self::Axml => "axml",
        }
    }
}

impl fmt::Display for BwfChunkKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_fourcc())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum QltyOrigin {
    Recorder,
    AdConverter,
    Transfer,
    Restoration,
    Manual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum QltySeverity {
    Info,
    Warning,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum QltyEventType {
    Glitch,
    Clip,
    Dropout,
    SyncSlip,
    DcOffset,
    Silence,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AxmlFormat {
    Adm,
    IXml,
    EbuCore,
    Custom,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BwfMetaError {
    InvalidSampleRate {
        value: u32,
    },
    InvalidChannelCount {
        value: u16,
    },
    ZeroTotalFrames,
    InvalidChunkSize {
        chunk: BwfChunkKind,
        size: u64,
        limit: u64,
    },
    ChunkSizeTooSmall {
        chunk: BwfChunkKind,
        size: u64,
        minimum: u64,
    },
    UnalignedChunkSize {
        chunk: BwfChunkKind,
        size: u64,
    },
    DuplicateEventId {
        event_id: u32,
    },
    EventTimestampInverted {
        event_id: u32,
        start_sample: u64,
        end_sample: u64,
    },
    EventDurationZero {
        event_id: u32,
    },
    EventTimestampOutOfRange {
        event_id: u32,
        start_sample: u64,
        end_sample: u64,
        total_frames: u64,
    },
    EventsNotMonotonic {
        prev_event_id: u32,
        prev_start: u64,
        current_event_id: u32,
        current_start: u64,
    },
    InvalidEventChannel {
        event_id: u32,
        channel: u16,
        channel_count: u16,
    },
    EmptyCueComment {
        event_id: u32,
    },
    CueCommentTooLong {
        event_id: u32,
        len: usize,
        max_len: usize,
    },
    TooManyQualityEvents {
        count: usize,
        max_count: usize,
    },
    EventFileSizeMismatch {
        declared_size: u64,
        actual_size: u64,
    },
    DuplicateChannelSummary {
        channel: u16,
    },
    InvalidSummaryChannel {
        channel: u16,
        channel_count: u16,
    },
    SummaryMissingChannel {
        channel: u16,
    },
    TimeReferenceOverflow {
        sample_offset: u64,
        time_reference: u64,
    },
    AxmlPayloadEmpty,
    AxmlPayloadTooLarge {
        size: usize,
        limit: usize,
    },
    AxmlDeclaredSizeMismatch {
        declared_size: u64,
        actual_size: u64,
    },
    AxmlInvalidXml {
        reason: &'static str,
    },
    AxmlRootMismatch {
        expected: String,
        actual: String,
    },
    TotalMetadataBudgetExceeded {
        total_bytes: u64,
        limit_bytes: u64,
    },
}

impl fmt::Display for BwfMetaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { value } => {
                write!(f, "无效的采样率：{value} Hz，必须大于 0")
            }
            Self::InvalidChannelCount { value } => {
                write!(f, "无效的声道数：{value}，必须大于 0")
            }
            Self::ZeroTotalFrames => f.write_str("音频总帧数必须大于 0"),
            Self::InvalidChunkSize { chunk, size, limit } => {
                write!(f, "块 {chunk} 大小超限：{size} 字节，上限为 {limit} 字节")
            }
            Self::ChunkSizeTooSmall {
                chunk,
                size,
                minimum,
            } => {
                write!(
                    f,
                    "块 {chunk} 大小过小：{size} 字节，最小要求 {minimum} 字节"
                )
            }
            Self::UnalignedChunkSize { chunk, size } => {
                write!(f, "块 {chunk} 大小未按 2 字节偶数对齐：{size} 字节")
            }
            Self::DuplicateEventId { event_id } => {
                write!(f, "质量事件编号重复：{event_id}")
            }
            Self::EventTimestampInverted {
                event_id,
                start_sample,
                end_sample,
            } => {
                write!(
                    f,
                    "质量事件 {event_id} 时间戳倒置：起始 {start_sample} 大于结束 {end_sample}"
                )
            }
            Self::EventDurationZero { event_id } => {
                write!(f, "质量事件 {event_id} 持续时间为 0 采样")
            }
            Self::EventTimestampOutOfRange {
                event_id,
                start_sample,
                end_sample,
                total_frames,
            } => {
                write!(
                    f,
                    "质量事件 {event_id} 时间戳越界：[{start_sample}, {end_sample}) 超出总帧数 {total_frames}"
                )
            }
            Self::EventsNotMonotonic {
                prev_event_id,
                prev_start,
                current_event_id,
                current_start,
            } => {
                write!(
                    f,
                    "质量事件起始时间戳非单调递增：事件 {prev_event_id}({prev_start}) 早于事件 {current_event_id}({current_start}) 排序冲突"
                )
            }
            Self::InvalidEventChannel {
                event_id,
                channel,
                channel_count,
            } => {
                write!(
                    f,
                    "质量事件 {event_id} 声道索引 {channel} 越界，总声道数为 {channel_count}"
                )
            }
            Self::EmptyCueComment { event_id } => {
                write!(f, "质量事件 {event_id} 备注文本不能为空")
            }
            Self::CueCommentTooLong {
                event_id,
                len,
                max_len,
            } => {
                write!(
                    f,
                    "质量事件 {event_id} 备注过长：{len} 字节，上限为 {max_len} 字节"
                )
            }
            Self::TooManyQualityEvents { count, max_count } => {
                write!(f, "质量事件数量超限：{count} 条，上限为 {max_count} 条")
            }
            Self::EventFileSizeMismatch {
                declared_size,
                actual_size,
            } => {
                write!(
                    f,
                    "qlty 声明的文件大小与实际不符：声明 {declared_size} 字节，实际 {actual_size} 字节"
                )
            }
            Self::DuplicateChannelSummary { channel } => {
                write!(f, "声道 {channel} 的质量摘要记录重复")
            }
            Self::InvalidSummaryChannel {
                channel,
                channel_count,
            } => {
                write!(
                    f,
                    "质量摘要声道索引 {channel} 越界，总声道数为 {channel_count}"
                )
            }
            Self::SummaryMissingChannel { channel } => {
                write!(f, "质量摘要缺少声道 {channel} 的统计记录")
            }
            Self::TimeReferenceOverflow {
                sample_offset,
                time_reference,
            } => {
                write!(
                    f,
                    "参考时间戳叠加溢出：偏移 {sample_offset} 与基准 {time_reference} 相加超出 u64"
                )
            }
            Self::AxmlPayloadEmpty => f.write_str("axml 载荷内容不能为空"),
            Self::AxmlPayloadTooLarge { size, limit } => {
                write!(f, "axml 载荷大小超限：{size} 字节，上限为 {limit} 字节")
            }
            Self::AxmlDeclaredSizeMismatch {
                declared_size,
                actual_size,
            } => {
                write!(
                    f,
                    "axml 声明块大小与载荷不符：声明 {declared_size} 字节，实际载荷 {actual_size} 字节"
                )
            }
            Self::AxmlInvalidXml { reason } => {
                write!(f, "axml XML 结构非法：{reason}")
            }
            Self::AxmlRootMismatch { expected, actual } => {
                write!(f, "axml 根元素不匹配：期望 {expected}，实际 {actual}")
            }
            Self::TotalMetadataBudgetExceeded {
                total_bytes,
                limit_bytes,
            } => {
                write!(
                    f,
                    "元数据总大小超出预算：{total_bytes} 字节，上限为 {limit_bytes} 字节"
                )
            }
        }
    }
}

impl std::error::Error for BwfMetaError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BwfMetaPolicy {
    pub max_qlty_chunk_bytes: u64,
    pub max_axml_chunk_bytes: u64,
    pub max_total_metadata_bytes: u64,
    pub max_quality_events: usize,
    pub max_comment_bytes: usize,
    pub require_even_chunk_size: bool,
    pub require_monotonic_events: bool,
    pub require_full_channel_summary: bool,
}

impl BwfMetaPolicy {
    pub fn default_strict() -> Self {
        Self {
            max_qlty_chunk_bytes: DEFAULT_MAX_QLTY_BYTES,
            max_axml_chunk_bytes: DEFAULT_MAX_AXML_BYTES,
            max_total_metadata_bytes: DEFAULT_MAX_TOTAL_META_BYTES,
            max_quality_events: DEFAULT_MAX_QUALITY_EVENTS,
            max_comment_bytes: DEFAULT_MAX_COMMENT_BYTES,
            require_even_chunk_size: true,
            require_monotonic_events: true,
            require_full_channel_summary: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QltyEvent {
    pub event_id: u32,
    pub start_sample: u64,
    pub end_sample: u64,
    pub channel: Option<u16>,
    pub event_type: QltyEventType,
    pub severity: QltySeverity,
    pub origin: QltyOrigin,
    pub comment: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QltyChannelSummary {
    pub channel: u16,
    pub event_count: u32,
    pub max_severity: Option<QltySeverity>,
    pub total_affected_samples: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QltyChunkSpec {
    pub version: u16,
    pub declared_chunk_bytes: u64,
    pub declared_file_size: u64,
    pub actual_file_size: u64,
    pub time_reference: u64,
    pub events: Vec<QltyEvent>,
    pub summaries: Vec<QltyChannelSummary>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AxmlChunkSpec {
    pub format: AxmlFormat,
    pub declared_chunk_bytes: u64,
    pub payload: String,
    pub root_element: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BwfMetaSpec {
    pub sample_rate: u32,
    pub channel_count: u16,
    pub total_frames: u64,
    pub riff_total_bytes: u64,
    pub qlty: Option<QltyChunkSpec>,
    pub axml: Option<AxmlChunkSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QltyValidationSummary {
    pub event_count: usize,
    pub severity_counts: BTreeMap<QltySeverity, usize>,
    pub type_counts: BTreeMap<QltyEventType, usize>,
    pub affected_channels: BTreeSet<u16>,
    pub total_affected_samples: u64,
    pub earliest_abs_sample: Option<u64>,
    pub latest_abs_sample: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AxmlValidationSummary {
    pub format: AxmlFormat,
    pub payload_bytes: usize,
    pub padded_chunk_bytes: u64,
    pub element_count: usize,
    pub detected_root: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BwfMetaReport {
    pub qlty_summary: Option<QltyValidationSummary>,
    pub axml_summary: Option<AxmlValidationSummary>,
    pub total_metadata_bytes: u64,
    pub is_rf64_required: bool,
    pub warnings: Vec<String>,
}

pub fn aligned_riff_chunk_size(payload_bytes: u64) -> u64 {
    if payload_bytes % 2 == 0 {
        payload_bytes
    } else {
        payload_bytes.saturating_add(1)
    }
}

pub fn requires_rf64(riff_total_bytes: u64) -> bool {
    riff_total_bytes > RIFF_MAX_BYTES
}

pub fn sample_to_milliseconds(sample: u64, sample_rate: u32) -> Result<u64, BwfMetaError> {
    if sample_rate == 0 {
        return Err(BwfMetaError::InvalidSampleRate { value: sample_rate });
    }
    let numerator = u128::from(sample).saturating_mul(1000u128);
    let ms = numerator / u128::from(sample_rate);
    Ok(ms.min(u128::from(u64::MAX)) as u64)
}

fn validate_chunk_alignment(
    chunk: BwfChunkKind,
    size: u64,
    require_even: bool,
) -> Result<(), BwfMetaError> {
    if require_even && size % 2 != 0 {
        return Err(BwfMetaError::UnalignedChunkSize { chunk, size });
    }
    Ok(())
}

pub fn validate_qlty_chunk(
    chunk: &QltyChunkSpec,
    sample_rate: u32,
    channel_count: u16,
    total_frames: u64,
    policy: &BwfMetaPolicy,
) -> Result<QltyValidationSummary, BwfMetaError> {
    if sample_rate == 0 {
        return Err(BwfMetaError::InvalidSampleRate { value: sample_rate });
    }
    if channel_count == 0 {
        return Err(BwfMetaError::InvalidChannelCount {
            value: channel_count,
        });
    }
    if total_frames == 0 {
        return Err(BwfMetaError::ZeroTotalFrames);
    }
    if chunk.declared_chunk_bytes < DEFAULT_MIN_QLTY_BYTES {
        return Err(BwfMetaError::ChunkSizeTooSmall {
            chunk: BwfChunkKind::Qlty,
            size: chunk.declared_chunk_bytes,
            minimum: DEFAULT_MIN_QLTY_BYTES,
        });
    }
    if chunk.declared_chunk_bytes > policy.max_qlty_chunk_bytes {
        return Err(BwfMetaError::InvalidChunkSize {
            chunk: BwfChunkKind::Qlty,
            size: chunk.declared_chunk_bytes,
            limit: policy.max_qlty_chunk_bytes,
        });
    }
    validate_chunk_alignment(
        BwfChunkKind::Qlty,
        chunk.declared_chunk_bytes,
        policy.require_even_chunk_size,
    )?;
    if chunk.declared_file_size != chunk.actual_file_size {
        return Err(BwfMetaError::EventFileSizeMismatch {
            declared_size: chunk.declared_file_size,
            actual_size: chunk.actual_file_size,
        });
    }
    if chunk.events.len() > policy.max_quality_events {
        return Err(BwfMetaError::TooManyQualityEvents {
            count: chunk.events.len(),
            max_count: policy.max_quality_events,
        });
    }

    let mut seen_ids: BTreeSet<u32> = BTreeSet::new();
    let mut severity_counts: BTreeMap<QltySeverity, usize> = BTreeMap::new();
    let mut type_counts: BTreeMap<QltyEventType, usize> = BTreeMap::new();
    let mut affected_channels: BTreeSet<u16> = BTreeSet::new();
    let mut total_affected_samples: u64 = 0;
    let mut prev_event: Option<(u32, u64)> = None;
    let mut earliest_abs_sample: Option<u64> = None;
    let mut latest_abs_sample: Option<u64> = None;

    for event in &chunk.events {
        if !seen_ids.insert(event.event_id) {
            return Err(BwfMetaError::DuplicateEventId {
                event_id: event.event_id,
            });
        }
        if event.end_sample < event.start_sample {
            return Err(BwfMetaError::EventTimestampInverted {
                event_id: event.event_id,
                start_sample: event.start_sample,
                end_sample: event.end_sample,
            });
        }
        if event.end_sample == event.start_sample {
            return Err(BwfMetaError::EventDurationZero {
                event_id: event.event_id,
            });
        }
        if event.end_sample > total_frames {
            return Err(BwfMetaError::EventTimestampOutOfRange {
                event_id: event.event_id,
                start_sample: event.start_sample,
                end_sample: event.end_sample,
                total_frames,
            });
        }
        if policy.require_monotonic_events {
            if let Some((prev_id, prev_start)) = prev_event {
                if event.start_sample < prev_start {
                    return Err(BwfMetaError::EventsNotMonotonic {
                        prev_event_id: prev_id,
                        prev_start,
                        current_event_id: event.event_id,
                        current_start: event.start_sample,
                    });
                }
            }
        }
        prev_event = Some((event.event_id, event.start_sample));

        let abs_start = chunk.time_reference.checked_add(event.start_sample).ok_or(
            BwfMetaError::TimeReferenceOverflow {
                sample_offset: event.start_sample,
                time_reference: chunk.time_reference,
            },
        )?;
        let abs_end = chunk.time_reference.checked_add(event.end_sample).ok_or(
            BwfMetaError::TimeReferenceOverflow {
                sample_offset: event.end_sample,
                time_reference: chunk.time_reference,
            },
        )?;
        earliest_abs_sample = Some(match earliest_abs_sample {
            Some(current) => current.min(abs_start),
            None => abs_start,
        });
        latest_abs_sample = Some(match latest_abs_sample {
            Some(current) => current.max(abs_end),
            None => abs_end,
        });

        match event.channel {
            Some(ch) => {
                if ch >= channel_count {
                    return Err(BwfMetaError::InvalidEventChannel {
                        event_id: event.event_id,
                        channel: ch,
                        channel_count,
                    });
                }
                affected_channels.insert(ch);
            }
            None => {
                for ch in 0..channel_count {
                    affected_channels.insert(ch);
                }
            }
        }

        if event.comment.trim().is_empty() {
            return Err(BwfMetaError::EmptyCueComment {
                event_id: event.event_id,
            });
        }
        if event.comment.len() > policy.max_comment_bytes {
            return Err(BwfMetaError::CueCommentTooLong {
                event_id: event.event_id,
                len: event.comment.len(),
                max_len: policy.max_comment_bytes,
            });
        }

        let duration = event.end_sample - event.start_sample;
        total_affected_samples = total_affected_samples.saturating_add(duration);
        *severity_counts.entry(event.severity).or_insert(0) += 1;
        *type_counts.entry(event.event_type).or_insert(0) += 1;
    }

    let mut summary_channels: BTreeSet<u16> = BTreeSet::new();
    for summary in &chunk.summaries {
        if summary.channel >= channel_count {
            return Err(BwfMetaError::InvalidSummaryChannel {
                channel: summary.channel,
                channel_count,
            });
        }
        if !summary_channels.insert(summary.channel) {
            return Err(BwfMetaError::DuplicateChannelSummary {
                channel: summary.channel,
            });
        }
    }
    if policy.require_full_channel_summary {
        for ch in 0..channel_count {
            if !summary_channels.contains(&ch) {
                return Err(BwfMetaError::SummaryMissingChannel { channel: ch });
            }
        }
    }

    Ok(QltyValidationSummary {
        event_count: chunk.events.len(),
        severity_counts,
        type_counts,
        affected_channels,
        total_affected_samples,
        earliest_abs_sample,
        latest_abs_sample,
    })
}

fn parse_xml_structure(payload: &str) -> Result<(String, usize), BwfMetaError> {
    let bytes = payload.as_bytes();
    let mut pos = 0usize;
    let mut stack: Vec<String> = Vec::new();
    let mut root: Option<String> = None;
    let mut element_count = 0usize;

    while pos < bytes.len() {
        if bytes[pos] != b'<' {
            pos += 1;
            continue;
        }
        let rest = &payload[pos..];
        if rest.starts_with("<?") {
            let end = rest.find("?>").ok_or(BwfMetaError::AxmlInvalidXml {
                reason: "XML 声明未闭合",
            })?;
            pos += end + 2;
            continue;
        }
        if rest.starts_with("<!--") {
            let end = rest.find("-->").ok_or(BwfMetaError::AxmlInvalidXml {
                reason: "XML 注释未闭合",
            })?;
            pos += end + 3;
            continue;
        }
        let close_idx = rest.find('>').ok_or(BwfMetaError::AxmlInvalidXml {
            reason: "XML 标签缺少右尖括号",
        })?;
        let raw_tag = rest[1..close_idx].trim();
        if raw_tag.is_empty() {
            return Err(BwfMetaError::AxmlInvalidXml {
                reason: "存在空 XML 标签",
            });
        }
        if let Some(closing_name) = raw_tag.strip_prefix('/') {
            let name = closing_name.trim();
            let popped = stack.pop().ok_or(BwfMetaError::AxmlInvalidXml {
                reason: "发现多余的闭合标签",
            })?;
            if popped != name {
                return Err(BwfMetaError::AxmlInvalidXml {
                    reason: "XML 开闭标签不匹配",
                });
            }
        } else {
            let is_self_closing = raw_tag.ends_with('/');
            let header = if is_self_closing {
                raw_tag[..raw_tag.len() - 1].trim()
            } else {
                raw_tag
            };
            let name = header.split_whitespace().next().unwrap_or("");
            if name.is_empty() {
                return Err(BwfMetaError::AxmlInvalidXml {
                    reason: "XML 标签名称为空",
                });
            }
            if root.is_none() {
                root = Some(name.to_string());
            }
            element_count += 1;
            if !is_self_closing {
                stack.push(name.to_string());
            }
        }
        pos += close_idx + 1;
    }

    if !stack.is_empty() {
        return Err(BwfMetaError::AxmlInvalidXml {
            reason: "存在未闭合的 XML 元素",
        });
    }
    let detected_root = root.ok_or(BwfMetaError::AxmlInvalidXml {
        reason: "未检测到根元素",
    })?;
    Ok((detected_root, element_count))
}

pub fn validate_axml_chunk(
    chunk: &AxmlChunkSpec,
    policy: &BwfMetaPolicy,
) -> Result<AxmlValidationSummary, BwfMetaError> {
    let payload_bytes = chunk.payload.len();
    if payload_bytes == 0 || chunk.payload.trim().is_empty() {
        return Err(BwfMetaError::AxmlPayloadEmpty);
    }
    let max_payload = usize::try_from(policy.max_axml_chunk_bytes).unwrap_or(usize::MAX);
    if payload_bytes > max_payload {
        return Err(BwfMetaError::AxmlPayloadTooLarge {
            size: payload_bytes,
            limit: max_payload,
        });
    }
    if chunk.declared_chunk_bytes > policy.max_axml_chunk_bytes {
        return Err(BwfMetaError::InvalidChunkSize {
            chunk: BwfChunkKind::Axml,
            size: chunk.declared_chunk_bytes,
            limit: policy.max_axml_chunk_bytes,
        });
    }
    validate_chunk_alignment(
        BwfChunkKind::Axml,
        chunk.declared_chunk_bytes,
        policy.require_even_chunk_size,
    )?;
    let actual_padded = aligned_riff_chunk_size(payload_bytes as u64);
    if chunk.declared_chunk_bytes != actual_padded
        && chunk.declared_chunk_bytes != payload_bytes as u64
    {
        return Err(BwfMetaError::AxmlDeclaredSizeMismatch {
            declared_size: chunk.declared_chunk_bytes,
            actual_size: payload_bytes as u64,
        });
    }

    let (detected_root, element_count) = parse_xml_structure(&chunk.payload)?;
    if !chunk.root_element.trim().is_empty() && detected_root != chunk.root_element {
        return Err(BwfMetaError::AxmlRootMismatch {
            expected: chunk.root_element.clone(),
            actual: detected_root,
        });
    }

    Ok(AxmlValidationSummary {
        format: chunk.format,
        payload_bytes,
        padded_chunk_bytes: actual_padded,
        element_count,
        detected_root,
    })
}

pub fn validate_bwf_meta(
    spec: &BwfMetaSpec,
    policy: &BwfMetaPolicy,
) -> Result<BwfMetaReport, BwfMetaError> {
    if spec.sample_rate == 0 {
        return Err(BwfMetaError::InvalidSampleRate {
            value: spec.sample_rate,
        });
    }
    if spec.channel_count == 0 {
        return Err(BwfMetaError::InvalidChannelCount {
            value: spec.channel_count,
        });
    }
    if spec.total_frames == 0 {
        return Err(BwfMetaError::ZeroTotalFrames);
    }

    let mut total_metadata_bytes: u64 = 0;
    let mut warnings: Vec<String> = Vec::new();

    let qlty_summary = match &spec.qlty {
        Some(qlty) => {
            let summary = validate_qlty_chunk(
                qlty,
                spec.sample_rate,
                spec.channel_count,
                spec.total_frames,
                policy,
            )?;
            total_metadata_bytes = total_metadata_bytes.saturating_add(qlty.declared_chunk_bytes);
            Some(summary)
        }
        None => None,
    };

    let axml_summary = match &spec.axml {
        Some(axml) => {
            let summary = validate_axml_chunk(axml, policy)?;
            total_metadata_bytes = total_metadata_bytes.saturating_add(summary.padded_chunk_bytes);
            Some(summary)
        }
        None => None,
    };

    if total_metadata_bytes > policy.max_total_metadata_bytes {
        return Err(BwfMetaError::TotalMetadataBudgetExceeded {
            total_bytes: total_metadata_bytes,
            limit_bytes: policy.max_total_metadata_bytes,
        });
    }

    let is_rf64_required = requires_rf64(spec.riff_total_bytes);
    if is_rf64_required {
        warnings.push("文件总大小超过 4 GiB，必须升级为 RF64 容器格式".to_string());
    }

    Ok(BwfMetaReport {
        qlty_summary,
        axml_summary,
        total_metadata_bytes,
        is_rf64_required,
        warnings,
    })
}

#[cfg(test)]
mod tests;
