use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const HEADER_BYTES: usize = 8;
const FORM_TYPE_BYTES: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChunkTag([u8; 4]);

impl ChunkTag {
    pub fn from_bytes(raw: [u8; 4]) -> Result<Self, CprChunkSpecError> {
        for &byte in &raw {
            if !(0x20..=0x7e).contains(&byte) {
                return Err(CprChunkSpecError::InvalidChunkTag { raw });
            }
        }
        Ok(Self(raw))
    }

    pub fn as_bytes(&self) -> [u8; 4] {
        self.0
    }

    pub fn as_str(&self) -> Result<&str, CprChunkSpecError> {
        core::str::from_utf8(&self.0)
            .map_err(|_| CprChunkSpecError::InvalidChunkTag { raw: self.0 })
    }

    pub fn is_container(&self) -> bool {
        matches!(&self.0, b"RIFF" | b"RIFX" | b"LIST" | b"FORM" | b"CAT ")
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CprChunkSpecError {
    EmptyData,
    InvalidChunkTag {
        raw: [u8; 4],
    },
    TruncatedHeader {
        offset: usize,
        available: usize,
    },
    TruncatedBeU32 {
        available: usize,
    },
    InvalidContainerHeader {
        tag: String,
        declared_size: u32,
    },
    SizeOverflow {
        offset: usize,
        declared_size: u32,
    },
    PayloadOutOfBounds {
        tag: String,
        offset: usize,
        declared_size: u32,
        parent_end: usize,
    },
    MissingPaddingByte {
        tag: String,
        offset: usize,
    },
    MaxDepthExceeded {
        max_depth: usize,
        observed: usize,
    },
    MaxChunkCountExceeded {
        max_chunks: usize,
    },
    MaxPayloadBytesExceeded {
        max_bytes: usize,
        observed: usize,
    },
    TooManyTracks {
        max_tracks: usize,
        observed: usize,
    },
    InvalidTrackName {
        track_index: u32,
    },
    DuplicateTrackIndex {
        track_index: u32,
    },
    NonContiguousTrackIndex {
        expected: u32,
        found: u32,
    },
    MissingParentTrack {
        track_index: u32,
        parent_index: u32,
    },
    SelfParentTrack {
        track_index: u32,
    },
    TrackParentCycle {
        track_index: u32,
    },
    InvalidChannelCount {
        track_index: u32,
    },
    InvalidLimit {
        field: &'static str,
    },
}

impl fmt::Display for CprChunkSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyData => write!(f, "工程数据为空，无法解析 RIFF 块结构"),
            Self::InvalidChunkTag { raw } => {
                write!(
                    f,
                    "非法的四字节块标识: [{:02X}, {:02X}, {:02X}, {:02X}]",
                    raw[0], raw[1], raw[2], raw[3]
                )
            }
            Self::TruncatedHeader { offset, available } => {
                write!(
                    f,
                    "偏移 {} 处的块头长度不足，仅剩 {} 字节（需要 {} 字节）",
                    offset, available, HEADER_BYTES
                )
            }
            Self::TruncatedBeU32 { available } => {
                write!(f, "大端序 32 位长度字段字节不足，仅剩 {} 字节", available)
            }
            Self::InvalidContainerHeader { tag, declared_size } => {
                write!(
                    f,
                    "容器块 {} 声明尺寸为 {}，不足以包含四字节表单类型",
                    tag, declared_size
                )
            }
            Self::SizeOverflow {
                offset,
                declared_size,
            } => {
                write!(
                    f,
                    "偏移 {} 处块尺寸 {} 计算发生整数溢出",
                    offset, declared_size
                )
            }
            Self::PayloadOutOfBounds {
                tag,
                offset,
                declared_size,
                parent_end,
            } => {
                write!(
                    f,
                    "块 {}（偏移 {}）声明尺寸 {} 超出父级边界 {}",
                    tag, offset, declared_size, parent_end
                )
            }
            Self::MissingPaddingByte { tag, offset } => {
                write!(f, "奇数长度块 {}（偏移 {}）缺少偶字节对齐填充", tag, offset)
            }
            Self::MaxDepthExceeded {
                max_depth,
                observed,
            } => {
                write!(f, "块嵌套深度 {} 超过上限 {}", observed, max_depth)
            }
            Self::MaxChunkCountExceeded { max_chunks } => {
                write!(f, "块总数超过上限 {}", max_chunks)
            }
            Self::MaxPayloadBytesExceeded {
                max_bytes,
                observed,
            } => {
                write!(f, "块负载总字节数 {} 超过上限 {}", observed, max_bytes)
            }
            Self::TooManyTracks {
                max_tracks,
                observed,
            } => {
                write!(f, "音轨节点数量 {} 超过上限 {}", observed, max_tracks)
            }
            Self::InvalidTrackName { track_index } => {
                write!(f, "音轨节点索引 {} 的名称为空或包含控制字符", track_index)
            }
            Self::DuplicateTrackIndex { track_index } => {
                write!(f, "检测到重复的音轨节点索引: {}", track_index)
            }
            Self::NonContiguousTrackIndex { expected, found } => {
                write!(f, "音轨节点索引不连续，期望 {}，实际为 {}", expected, found)
            }
            Self::MissingParentTrack {
                track_index,
                parent_index,
            } => {
                write!(
                    f,
                    "音轨节点 {} 引用的父节点索引 {} 不存在",
                    track_index, parent_index
                )
            }
            Self::SelfParentTrack { track_index } => {
                write!(f, "音轨节点 {} 不能将自身作为父节点", track_index)
            }
            Self::TrackParentCycle { track_index } => {
                write!(f, "音轨节点 {} 存在循环父子引用", track_index)
            }
            Self::InvalidChannelCount { track_index } => {
                write!(f, "音轨节点 {} 的声道数必须大于 0", track_index)
            }
            Self::InvalidLimit { field } => {
                write!(f, "校验上限配置项 {} 必须大于 0", field)
            }
        }
    }
}

impl std::error::Error for CprChunkSpecError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CprSpecLimits {
    pub max_depth: usize,
    pub max_chunks: usize,
    pub max_payload_bytes: usize,
    pub max_tracks: usize,
    pub require_even_padding: bool,
    pub require_contiguous_track_indices: bool,
}

impl Default for CprSpecLimits {
    fn default() -> Self {
        Self {
            max_depth: 16,
            max_chunks: 4096,
            max_payload_bytes: 256 * 1024 * 1024,
            max_tracks: 2048,
            require_even_padding: true,
            require_contiguous_track_indices: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CprChunkNode {
    pub tag: ChunkTag,
    pub offset: usize,
    pub declared_size: u32,
    pub payload_offset: usize,
    pub payload_len: usize,
    pub form_type: Option<ChunkTag>,
    pub children: Vec<CprChunkNode>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CprTrackNodeSpec {
    pub track_index: u32,
    pub name: String,
    pub chunk_tag: ChunkTag,
    pub parent_track_index: Option<u32>,
    pub channel_count: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CprValidationSummary {
    pub root_tag: String,
    pub total_chunks: usize,
    pub max_observed_depth: usize,
    pub total_payload_bytes: usize,
    pub track_count: usize,
    pub root_track_count: usize,
}

struct ParseStats {
    total_chunks: usize,
    max_observed_depth: usize,
    total_payload_bytes: usize,
}

pub fn decode_be_u32(bytes: &[u8]) -> Result<u32, CprChunkSpecError> {
    if bytes.len() < 4 {
        return Err(CprChunkSpecError::TruncatedBeU32 {
            available: bytes.len(),
        });
    }
    Ok(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

pub fn encode_be_u32(value: u32) -> [u8; 4] {
    value.to_be_bytes()
}

pub fn validate_chunk_tag(raw: [u8; 4]) -> Result<ChunkTag, CprChunkSpecError> {
    ChunkTag::from_bytes(raw)
}

fn validate_limits(limits: &CprSpecLimits) -> Result<(), CprChunkSpecError> {
    if limits.max_depth == 0 {
        return Err(CprChunkSpecError::InvalidLimit { field: "max_depth" });
    }
    if limits.max_chunks == 0 {
        return Err(CprChunkSpecError::InvalidLimit {
            field: "max_chunks",
        });
    }
    if limits.max_payload_bytes == 0 {
        return Err(CprChunkSpecError::InvalidLimit {
            field: "max_payload_bytes",
        });
    }
    if limits.max_tracks == 0 {
        return Err(CprChunkSpecError::InvalidLimit {
            field: "max_tracks",
        });
    }
    Ok(())
}

fn parse_chunk_at(
    data: &[u8],
    offset: usize,
    parent_end: usize,
    depth: usize,
    limits: &CprSpecLimits,
    stats: &mut ParseStats,
) -> Result<(CprChunkNode, usize), CprChunkSpecError> {
    if depth > limits.max_depth {
        return Err(CprChunkSpecError::MaxDepthExceeded {
            max_depth: limits.max_depth,
            observed: depth,
        });
    }
    if stats.total_chunks >= limits.max_chunks {
        return Err(CprChunkSpecError::MaxChunkCountExceeded {
            max_chunks: limits.max_chunks,
        });
    }
    let available = parent_end.saturating_sub(offset);
    if available < HEADER_BYTES {
        return Err(CprChunkSpecError::TruncatedHeader { offset, available });
    }
    let raw_tag = [
        data[offset],
        data[offset + 1],
        data[offset + 2],
        data[offset + 3],
    ];
    let tag = ChunkTag::from_bytes(raw_tag)?;
    let tag_text = tag.as_str()?.to_string();
    let declared_size = decode_be_u32(&data[offset + 4..offset + 8])?;
    let payload_len =
        usize::try_from(declared_size).map_err(|_| CprChunkSpecError::SizeOverflow {
            offset,
            declared_size,
        })?;
    let payload_offset =
        offset
            .checked_add(HEADER_BYTES)
            .ok_or(CprChunkSpecError::SizeOverflow {
                offset,
                declared_size,
            })?;
    let payload_end =
        payload_offset
            .checked_add(payload_len)
            .ok_or(CprChunkSpecError::SizeOverflow {
                offset,
                declared_size,
            })?;
    if payload_end > parent_end {
        return Err(CprChunkSpecError::PayloadOutOfBounds {
            tag: tag_text,
            offset,
            declared_size,
            parent_end,
        });
    }
    stats.total_chunks =
        stats
            .total_chunks
            .checked_add(1)
            .ok_or(CprChunkSpecError::MaxChunkCountExceeded {
                max_chunks: limits.max_chunks,
            })?;
    if depth > stats.max_observed_depth {
        stats.max_observed_depth = depth;
    }
    let next_payload_total = stats.total_payload_bytes.checked_add(payload_len).ok_or(
        CprChunkSpecError::MaxPayloadBytesExceeded {
            max_bytes: limits.max_payload_bytes,
            observed: usize::MAX,
        },
    )?;
    if next_payload_total > limits.max_payload_bytes {
        return Err(CprChunkSpecError::MaxPayloadBytesExceeded {
            max_bytes: limits.max_payload_bytes,
            observed: next_payload_total,
        });
    }
    stats.total_payload_bytes = next_payload_total;

    let mut form_type = None;
    let mut children = Vec::new();
    if tag.is_container() {
        if payload_len < FORM_TYPE_BYTES {
            return Err(CprChunkSpecError::InvalidContainerHeader {
                tag: tag_text,
                declared_size,
            });
        }
        let raw_form = [
            data[payload_offset],
            data[payload_offset + 1],
            data[payload_offset + 2],
            data[payload_offset + 3],
        ];
        form_type = Some(ChunkTag::from_bytes(raw_form)?);
        let mut cursor = payload_offset + FORM_TYPE_BYTES;
        while cursor < payload_end {
            let (child, next_cursor) =
                parse_chunk_at(data, cursor, payload_end, depth + 1, limits, stats)?;
            children.push(child);
            cursor = next_cursor;
        }
    }

    let next_offset = if limits.require_even_padding && (payload_len % 2 == 1) {
        let padded_end = payload_end
            .checked_add(1)
            .ok_or(CprChunkSpecError::SizeOverflow {
                offset,
                declared_size,
            })?;
        if padded_end > parent_end {
            return Err(CprChunkSpecError::MissingPaddingByte {
                tag: tag_text,
                offset,
            });
        }
        padded_end
    } else {
        payload_end
    };

    Ok((
        CprChunkNode {
            tag,
            offset,
            declared_size,
            payload_offset,
            payload_len,
            form_type,
            children,
        },
        next_offset,
    ))
}

fn parse_with_stats(
    data: &[u8],
    limits: &CprSpecLimits,
) -> Result<(CprChunkNode, ParseStats), CprChunkSpecError> {
    validate_limits(limits)?;
    if data.is_empty() {
        return Err(CprChunkSpecError::EmptyData);
    }
    let mut stats = ParseStats {
        total_chunks: 0,
        max_observed_depth: 0,
        total_payload_bytes: 0,
    };
    let (root, next_offset) = parse_chunk_at(data, 0, data.len(), 1, limits, &mut stats)?;
    if next_offset < data.len() {
        let remaining = data.len() - next_offset;
        return Err(CprChunkSpecError::TruncatedHeader {
            offset: next_offset,
            available: remaining,
        });
    }
    Ok((root, stats))
}

pub fn parse_and_validate_cpr_chunks(
    data: &[u8],
    limits: &CprSpecLimits,
) -> Result<CprChunkNode, CprChunkSpecError> {
    let (root, _) = parse_with_stats(data, limits)?;
    Ok(root)
}

pub fn validate_track_nodes(
    tracks: &[CprTrackNodeSpec],
    limits: &CprSpecLimits,
) -> Result<usize, CprChunkSpecError> {
    validate_limits(limits)?;
    if tracks.len() > limits.max_tracks {
        return Err(CprChunkSpecError::TooManyTracks {
            max_tracks: limits.max_tracks,
            observed: tracks.len(),
        });
    }
    let mut parent_map: BTreeMap<u32, Option<u32>> = BTreeMap::new();
    let mut root_count: usize = 0;

    for track in tracks {
        ChunkTag::from_bytes(track.chunk_tag.as_bytes())?;
        if track.name.trim().is_empty() || track.name.chars().any(char::is_control) {
            return Err(CprChunkSpecError::InvalidTrackName {
                track_index: track.track_index,
            });
        }
        if track.channel_count == 0 {
            return Err(CprChunkSpecError::InvalidChannelCount {
                track_index: track.track_index,
            });
        }
        if parent_map.contains_key(&track.track_index) {
            return Err(CprChunkSpecError::DuplicateTrackIndex {
                track_index: track.track_index,
            });
        }
        if let Some(parent_index) = track.parent_track_index {
            if parent_index == track.track_index {
                return Err(CprChunkSpecError::SelfParentTrack {
                    track_index: track.track_index,
                });
            }
        } else {
            root_count += 1;
        }
        parent_map.insert(track.track_index, track.parent_track_index);
    }

    if limits.require_contiguous_track_indices {
        for (expected_idx, (&actual_idx, _)) in parent_map.iter().enumerate() {
            let expected =
                u32::try_from(expected_idx).map_err(|_| CprChunkSpecError::InvalidLimit {
                    field: "max_tracks",
                })?;
            if actual_idx != expected {
                return Err(CprChunkSpecError::NonContiguousTrackIndex {
                    expected,
                    found: actual_idx,
                });
            }
        }
    }

    for (&track_index, &parent_opt) in &parent_map {
        if let Some(parent_index) = parent_opt {
            if !parent_map.contains_key(&parent_index) {
                return Err(CprChunkSpecError::MissingParentTrack {
                    track_index,
                    parent_index,
                });
            }
        }
        let mut visited: BTreeSet<u32> = BTreeSet::new();
        visited.insert(track_index);
        let mut current = parent_opt;
        while let Some(parent_index) = current {
            if !visited.insert(parent_index) {
                return Err(CprChunkSpecError::TrackParentCycle { track_index });
            }
            current = parent_map.get(&parent_index).copied().flatten();
        }
    }

    Ok(root_count)
}

pub fn validate_cpr_document(
    data: &[u8],
    tracks: &[CprTrackNodeSpec],
    limits: &CprSpecLimits,
) -> Result<CprValidationSummary, CprChunkSpecError> {
    let (root, stats) = parse_with_stats(data, limits)?;
    let root_track_count = validate_track_nodes(tracks, limits)?;
    let root_tag = root.tag.as_str()?.to_string();
    Ok(CprValidationSummary {
        root_tag,
        total_chunks: stats.total_chunks,
        max_observed_depth: stats.max_observed_depth,
        total_payload_bytes: stats.total_payload_bytes,
        track_count: tracks.len(),
        root_track_count,
    })
}

pub fn format_summary_zh(summary: &CprValidationSummary) -> String {
    format!(
        "根块={}，总块数={}，最大深度={}，负载总字节={}，音轨数={}，根音轨数={}",
        summary.root_tag,
        summary.total_chunks,
        summary.max_observed_depth,
        summary.total_payload_bytes,
        summary.track_count,
        summary.root_track_count
    )
}

#[cfg(test)]
mod tests;
