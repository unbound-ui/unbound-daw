use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const DSBSIZE_MIN_BYTES: u32 = 4;
const DSBSIZE_MAX_BYTES: u32 = 0x0FFF_FFFF;
const DSBPN_OFFSET_STOP_VALUE: u32 = 0xFFFF_FFFF;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MAX_CHANNELS: u16 = 32;
const MAX_SEGMENTS: u16 = 64;
const NOTIFY_RECORD_WIRE_BYTES: usize = 8;

pub fn dsbpn_offset_stop() -> u32 {
    DSBPN_OFFSET_STOP_VALUE
}

pub fn dsbsize_min_bytes() -> u32 {
    DSBSIZE_MIN_BYTES
}

pub fn dsbsize_max_bytes() -> u32 {
    DSBSIZE_MAX_BYTES
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DirectSoundNotifyErrorCode {
    InvalidSampleRate,
    InvalidChannelCount,
    InvalidBitDepth,
    InvalidBufferSize,
    BufferNotBlockAligned,
    InvalidSegmentCount,
    BufferNotSegmentAligned,
    CursorOutOfRange,
    CursorNotBlockAligned,
    ZeroCommitGapWhilePlaying,
    CommitGapExceedsLimit,
    LockOffsetOutOfRange,
    LockLengthInvalid,
    LockNotBlockAligned,
    LockOverlapsHazardZone,
    InsufficientSafeLead,
    EmptyNotifyTable,
    NotifyCountExceedsLimit,
    NotifyOffsetOutOfRange,
    NotifyOffsetNotAligned,
    DuplicateNotifyOffset,
    InvalidEventSlotId,
    DuplicateEventSlotId,
    NotifyOrderNotAscending,
    StopSentinelRequired,
    StopSentinelNotLast,
    NotifySpacingTooSmall,
    InvalidWireLength,
    NumericOverflow,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirectSoundNotifySpecError {
    pub code: DirectSoundNotifyErrorCode,
    pub detail: String,
}

impl DirectSoundNotifySpecError {
    fn new(code: DirectSoundNotifyErrorCode, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }
}

impl fmt::Display for DirectSoundNotifySpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.detail)
    }
}

impl std::error::Error for DirectSoundNotifySpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DirectSoundBufferFormat {
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub bits_per_sample: u16,
}

impl DirectSoundBufferFormat {
    pub fn validate(&self) -> Result<u32, DirectSoundNotifySpecError> {
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(DirectSoundNotifySpecError::new(
                DirectSoundNotifyErrorCode::InvalidSampleRate,
                format!(
                    "采样率超出允许范围（{}..={} 赫兹），实际为 {} 赫兹",
                    MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ, self.sample_rate_hz
                ),
            ));
        }
        if self.channels == 0 || self.channels > MAX_CHANNELS {
            return Err(DirectSoundNotifySpecError::new(
                DirectSoundNotifyErrorCode::InvalidChannelCount,
                format!(
                    "声道数必须在 1..={} 范围内，实际为 {}",
                    MAX_CHANNELS, self.channels
                ),
            ));
        }
        if !matches!(self.bits_per_sample, 8 | 16 | 24 | 32) {
            return Err(DirectSoundNotifySpecError::new(
                DirectSoundNotifyErrorCode::InvalidBitDepth,
                format!(
                    "采样位深仅支持 8、16、24 或 32 位，实际为 {} 位",
                    self.bits_per_sample
                ),
            ));
        }
        let bytes_per_sample = u32::from(self.bits_per_sample / 8);
        let block_align = u32::from(self.channels)
            .checked_mul(bytes_per_sample)
            .ok_or_else(|| {
                DirectSoundNotifySpecError::new(
                    DirectSoundNotifyErrorCode::NumericOverflow,
                    "帧字节对齐大小计算发生数值溢出",
                )
            })?;
        self.sample_rate_hz
            .checked_mul(block_align)
            .ok_or_else(|| {
                DirectSoundNotifySpecError::new(
                    DirectSoundNotifyErrorCode::NumericOverflow,
                    "每秒平均字节率计算发生数值溢出",
                )
            })?;
        Ok(block_align)
    }

    pub fn block_align(&self) -> Result<u32, DirectSoundNotifySpecError> {
        self.validate()
    }

    pub fn avg_bytes_per_sec(&self) -> Result<u32, DirectSoundNotifySpecError> {
        let block_align = self.validate()?;
        self.sample_rate_hz.checked_mul(block_align).ok_or_else(|| {
            DirectSoundNotifySpecError::new(
                DirectSoundNotifyErrorCode::NumericOverflow,
                "每秒平均字节率计算发生数值溢出",
            )
        })
    }

    pub fn bytes_to_microseconds(&self, bytes: u32) -> Result<u64, DirectSoundNotifySpecError> {
        let avg_bps = u64::from(self.avg_bytes_per_sec()?);
        let numerator = u64::from(bytes).checked_mul(1_000_000).ok_or_else(|| {
            DirectSoundNotifySpecError::new(
                DirectSoundNotifyErrorCode::NumericOverflow,
                "缓冲时长微秒换算发生数值溢出",
            )
        })?;
        Ok(numerator / avg_bps)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DirectSoundRingGeometry {
    pub format: DirectSoundBufferFormat,
    pub buffer_bytes: u32,
    pub segment_count: u16,
}

impl DirectSoundRingGeometry {
    pub fn validate(&self) -> Result<RingGeometryMetrics, DirectSoundNotifySpecError> {
        let block_align = self.format.validate()?;
        if self.buffer_bytes < DSBSIZE_MIN_BYTES || self.buffer_bytes > DSBSIZE_MAX_BYTES {
            return Err(DirectSoundNotifySpecError::new(
                DirectSoundNotifyErrorCode::InvalidBufferSize,
                format!(
                    "辅助环形缓冲总字节数超出范围（{}..={}），实际为 {}",
                    DSBSIZE_MIN_BYTES, DSBSIZE_MAX_BYTES, self.buffer_bytes
                ),
            ));
        }
        if self.buffer_bytes % block_align != 0 {
            return Err(DirectSoundNotifySpecError::new(
                DirectSoundNotifyErrorCode::BufferNotBlockAligned,
                format!(
                    "环形缓冲总字节数 {} 未按帧对齐字节数 {} 整除",
                    self.buffer_bytes, block_align
                ),
            ));
        }
        if self.segment_count < 2 || self.segment_count > MAX_SEGMENTS {
            return Err(DirectSoundNotifySpecError::new(
                DirectSoundNotifyErrorCode::InvalidSegmentCount,
                format!(
                    "环形缓冲分段数必须在 2..={} 范围内，实际为 {}",
                    MAX_SEGMENTS, self.segment_count
                ),
            ));
        }
        let seg_count_u32 = u32::from(self.segment_count);
        if self.buffer_bytes % seg_count_u32 != 0 {
            return Err(DirectSoundNotifySpecError::new(
                DirectSoundNotifyErrorCode::BufferNotSegmentAligned,
                format!(
                    "环形缓冲总字节数 {} 无法被分段数 {} 均分",
                    self.buffer_bytes, self.segment_count
                ),
            ));
        }
        let segment_bytes = self.buffer_bytes / seg_count_u32;
        if segment_bytes % block_align != 0 {
            return Err(DirectSoundNotifySpecError::new(
                DirectSoundNotifyErrorCode::BufferNotSegmentAligned,
                format!(
                    "单段字节数 {} 未按帧对齐字节数 {} 整除",
                    segment_bytes, block_align
                ),
            ));
        }
        let total_frames = self.buffer_bytes / block_align;
        let segment_frames = segment_bytes / block_align;
        let total_duration_us = self.format.bytes_to_microseconds(self.buffer_bytes)?;
        let segment_duration_us = self.format.bytes_to_microseconds(segment_bytes)?;
        Ok(RingGeometryMetrics {
            block_align,
            total_frames,
            segment_bytes,
            segment_frames,
            total_duration_us,
            segment_duration_us,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RingGeometryMetrics {
    pub block_align: u32,
    pub total_frames: u32,
    pub segment_bytes: u32,
    pub segment_frames: u32,
    pub total_duration_us: u64,
    pub segment_duration_us: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CursorSnapshot {
    pub play_cursor_bytes: u32,
    pub write_cursor_bytes: u32,
    pub is_playing: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SafeMarginPolicy {
    pub min_safe_lead_bytes: u32,
    pub max_commit_gap_bytes: u32,
    pub require_block_alignment: bool,
    pub allow_equal_cursors_when_stopped: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorMarginHealth {
    Safe,
    TightMargin,
    StoppedAligned,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CursorMarginAssessment {
    pub commit_gap_bytes: u32,
    pub commit_gap_frames: u32,
    pub commit_gap_us: u64,
    pub writable_bytes: u32,
    pub writable_frames: u32,
    pub safe_write_start_bytes: u32,
    pub health: CursorMarginHealth,
}

pub fn circular_forward_distance(from_bytes: u32, to_bytes: u32, ring_bytes: u32) -> u32 {
    if ring_bytes == 0 {
        return 0;
    }
    let from = from_bytes % ring_bytes;
    let to = to_bytes % ring_bytes;
    if to >= from {
        to - from
    } else {
        ring_bytes - from + to
    }
}

pub fn assess_cursor_margin(
    geometry: &DirectSoundRingGeometry,
    snapshot: &CursorSnapshot,
    policy: &SafeMarginPolicy,
) -> Result<CursorMarginAssessment, DirectSoundNotifySpecError> {
    let metrics = geometry.validate()?;
    if snapshot.play_cursor_bytes >= geometry.buffer_bytes {
        return Err(DirectSoundNotifySpecError::new(
            DirectSoundNotifyErrorCode::CursorOutOfRange,
            format!(
                "播放游标 {} 超出环形缓冲上限 {}",
                snapshot.play_cursor_bytes, geometry.buffer_bytes
            ),
        ));
    }
    if snapshot.write_cursor_bytes >= geometry.buffer_bytes {
        return Err(DirectSoundNotifySpecError::new(
            DirectSoundNotifyErrorCode::CursorOutOfRange,
            format!(
                "写入游标 {} 超出环形缓冲上限 {}",
                snapshot.write_cursor_bytes, geometry.buffer_bytes
            ),
        ));
    }
    if policy.require_block_alignment {
        if snapshot.play_cursor_bytes % metrics.block_align != 0 {
            return Err(DirectSoundNotifySpecError::new(
                DirectSoundNotifyErrorCode::CursorNotBlockAligned,
                format!(
                    "播放游标 {} 未按帧对齐字节数 {} 对齐",
                    snapshot.play_cursor_bytes, metrics.block_align
                ),
            ));
        }
        if snapshot.write_cursor_bytes % metrics.block_align != 0 {
            return Err(DirectSoundNotifySpecError::new(
                DirectSoundNotifyErrorCode::CursorNotBlockAligned,
                format!(
                    "写入游标 {} 未按帧对齐字节数 {} 对齐",
                    snapshot.write_cursor_bytes, metrics.block_align
                ),
            ));
        }
    }

    let commit_gap_bytes = circular_forward_distance(
        snapshot.play_cursor_bytes,
        snapshot.write_cursor_bytes,
        geometry.buffer_bytes,
    );

    if commit_gap_bytes == 0 {
        if snapshot.is_playing {
            return Err(DirectSoundNotifySpecError::new(
                DirectSoundNotifyErrorCode::ZeroCommitGapWhilePlaying,
                "播放态下播放游标与写入游标重合，提交禁写区间距为零",
            ));
        }
        if !policy.allow_equal_cursors_when_stopped {
            return Err(DirectSoundNotifySpecError::new(
                DirectSoundNotifyErrorCode::ZeroCommitGapWhilePlaying,
                "当前策略禁止停止态游标重合",
            ));
        }
    }

    if policy.max_commit_gap_bytes > 0 && commit_gap_bytes > policy.max_commit_gap_bytes {
        return Err(DirectSoundNotifySpecError::new(
            DirectSoundNotifyErrorCode::CommitGapExceedsLimit,
            format!(
                "播放与写入游标禁写区间距 {} 字节超过策略上限 {} 字节",
                commit_gap_bytes, policy.max_commit_gap_bytes
            ),
        ));
    }

    let writable_bytes = geometry.buffer_bytes - commit_gap_bytes;
    let commit_gap_frames = commit_gap_bytes / metrics.block_align;
    let writable_frames = writable_bytes / metrics.block_align;
    let commit_gap_us = geometry.format.bytes_to_microseconds(commit_gap_bytes)?;
    let safe_write_start_bytes =
        (snapshot.write_cursor_bytes + policy.min_safe_lead_bytes) % geometry.buffer_bytes;

    let health = if !snapshot.is_playing && commit_gap_bytes == 0 {
        CursorMarginHealth::StoppedAligned
    } else if writable_bytes <= policy.min_safe_lead_bytes.saturating_mul(2) {
        CursorMarginHealth::TightMargin
    } else {
        CursorMarginHealth::Safe
    };

    Ok(CursorMarginAssessment {
        commit_gap_bytes,
        commit_gap_frames,
        commit_gap_us,
        writable_bytes,
        writable_frames,
        safe_write_start_bytes,
        health,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LockSplitSegment {
    pub offset_bytes: u32,
    pub length_bytes: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LockRegionPlan {
    pub primary_segment: LockSplitSegment,
    pub wrap_segment: Option<LockSplitSegment>,
    pub lead_ahead_of_write_cursor_bytes: u32,
    pub remaining_writable_after_lock_bytes: u32,
}

pub fn plan_circular_lock(
    geometry: &DirectSoundRingGeometry,
    snapshot: &CursorSnapshot,
    policy: &SafeMarginPolicy,
    lock_offset_bytes: u32,
    lock_bytes: u32,
) -> Result<LockRegionPlan, DirectSoundNotifySpecError> {
    let metrics = geometry.validate()?;
    let assessment = assess_cursor_margin(geometry, snapshot, policy)?;

    if lock_offset_bytes >= geometry.buffer_bytes {
        return Err(DirectSoundNotifySpecError::new(
            DirectSoundNotifyErrorCode::LockOffsetOutOfRange,
            format!(
                "锁定起始偏移 {} 超出环形缓冲上限 {}",
                lock_offset_bytes, geometry.buffer_bytes
            ),
        ));
    }
    if lock_bytes == 0 || lock_bytes > geometry.buffer_bytes {
        return Err(DirectSoundNotifySpecError::new(
            DirectSoundNotifyErrorCode::LockLengthInvalid,
            format!(
                "锁定长度 {} 字节无效，必须在 1..={} 范围内",
                lock_bytes, geometry.buffer_bytes
            ),
        ));
    }
    if policy.require_block_alignment
        && (lock_offset_bytes % metrics.block_align != 0 || lock_bytes % metrics.block_align != 0)
    {
        return Err(DirectSoundNotifySpecError::new(
            DirectSoundNotifyErrorCode::LockNotBlockAligned,
            format!(
                "锁定偏移 {} 或长度 {} 未按帧对齐字节数 {} 对齐",
                lock_offset_bytes, lock_bytes, metrics.block_align
            ),
        ));
    }

    let offset_from_play = circular_forward_distance(
        snapshot.play_cursor_bytes,
        lock_offset_bytes,
        geometry.buffer_bytes,
    );
    if offset_from_play < assessment.commit_gap_bytes {
        return Err(DirectSoundNotifySpecError::new(
            DirectSoundNotifyErrorCode::LockOverlapsHazardZone,
            format!(
                "锁定起点 {} 落入播放至写入禁写区（距播放游标 {} 字节，禁写区 {} 字节）",
                lock_offset_bytes, offset_from_play, assessment.commit_gap_bytes
            ),
        ));
    }

    let lead_ahead_of_write = offset_from_play - assessment.commit_gap_bytes;
    let total_needed_from_write = lead_ahead_of_write.checked_add(lock_bytes).ok_or_else(|| {
        DirectSoundNotifySpecError::new(
            DirectSoundNotifyErrorCode::NumericOverflow,
            "锁定区域与写入游标前置间距相加发生数值溢出",
        )
    })?;

    if total_needed_from_write > assessment.writable_bytes {
        return Err(DirectSoundNotifySpecError::new(
            DirectSoundNotifyErrorCode::LockOverlapsHazardZone,
            format!(
                "锁定区间尾部越界侵入播放游标禁写区（需求 {} 字节，安全可写 {} 字节）",
                total_needed_from_write, assessment.writable_bytes
            ),
        ));
    }

    if snapshot.is_playing && lead_ahead_of_write < policy.min_safe_lead_bytes {
        return Err(DirectSoundNotifySpecError::new(
            DirectSoundNotifyErrorCode::InsufficientSafeLead,
            format!(
                "锁定起点距写入游标前置安全间距仅 {} 字节，低于策略要求 {} 字节",
                lead_ahead_of_write, policy.min_safe_lead_bytes
            ),
        ));
    }

    let tail_capacity = geometry.buffer_bytes - lock_offset_bytes;
    let (primary_segment, wrap_segment) = if lock_bytes <= tail_capacity {
        (
            LockSplitSegment {
                offset_bytes: lock_offset_bytes,
                length_bytes: lock_bytes,
            },
            None,
        )
    } else {
        (
            LockSplitSegment {
                offset_bytes: lock_offset_bytes,
                length_bytes: tail_capacity,
            },
            Some(LockSplitSegment {
                offset_bytes: 0,
                length_bytes: lock_bytes - tail_capacity,
            }),
        )
    };

    Ok(LockRegionPlan {
        primary_segment,
        wrap_segment,
        lead_ahead_of_write_cursor_bytes: lead_ahead_of_write,
        remaining_writable_after_lock_bytes: assessment.writable_bytes - total_needed_from_write,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotifyAnchorMode {
    SegmentStart,
    SegmentEnd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotifyPositionEntry {
    pub offset_bytes: u32,
    pub event_slot_id: u32,
}

impl NotifyPositionEntry {
    pub fn is_stop_sentinel(&self) -> bool {
        self.offset_bytes == DSBPN_OFFSET_STOP_VALUE
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotifyTablePolicy {
    pub max_positions: usize,
    pub min_notify_spacing_bytes: u32,
    pub require_block_alignment: bool,
    pub require_sorted_ascending: bool,
    pub require_stop_sentinel: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotifyPlanSummary {
    pub playback_notify_count: usize,
    pub has_stop_sentinel: bool,
    pub min_circular_spacing_bytes: u32,
    pub max_circular_spacing_bytes: u32,
    pub offset_to_event_slot: BTreeMap<u32, u32>,
}

pub fn build_segmented_notify_table(
    geometry: &DirectSoundRingGeometry,
    anchor_mode: NotifyAnchorMode,
    base_event_slot_id: u32,
    include_stop_sentinel: bool,
) -> Result<Vec<NotifyPositionEntry>, DirectSoundNotifySpecError> {
    let metrics = geometry.validate()?;
    if base_event_slot_id == 0 {
        return Err(DirectSoundNotifySpecError::new(
            DirectSoundNotifyErrorCode::InvalidEventSlotId,
            "通知事件槽位基准编号不能为零",
        ));
    }
    let count = usize::from(geometry.segment_count);
    let extra = if include_stop_sentinel { 1 } else { 0 };
    let total = count.checked_add(extra).ok_or_else(|| {
        DirectSoundNotifySpecError::new(
            DirectSoundNotifyErrorCode::NumericOverflow,
            "通知条目总数计算发生数值溢出",
        )
    })?;
    let mut entries = Vec::with_capacity(total);

    for idx in 0..count {
        let idx_u32 = u32::try_from(idx).map_err(|_| {
            DirectSoundNotifySpecError::new(
                DirectSoundNotifyErrorCode::NumericOverflow,
                "分段索引转换发生数值溢出",
            )
        })?;
        let slot_id = base_event_slot_id.checked_add(idx_u32).ok_or_else(|| {
            DirectSoundNotifySpecError::new(
                DirectSoundNotifyErrorCode::NumericOverflow,
                "通知事件槽位编号递增发生数值溢出",
            )
        })?;
        let offset_bytes = match anchor_mode {
            NotifyAnchorMode::SegmentStart => idx_u32 * metrics.segment_bytes,
            NotifyAnchorMode::SegmentEnd => {
                (idx_u32 + 1) * metrics.segment_bytes - metrics.block_align
            }
        };
        entries.push(NotifyPositionEntry {
            offset_bytes,
            event_slot_id: slot_id,
        });
    }

    if include_stop_sentinel {
        let count_u32 = u32::from(geometry.segment_count);
        let stop_slot_id = base_event_slot_id.checked_add(count_u32).ok_or_else(|| {
            DirectSoundNotifySpecError::new(
                DirectSoundNotifyErrorCode::NumericOverflow,
                "停止哨兵事件槽位编号发生数值溢出",
            )
        })?;
        entries.push(NotifyPositionEntry {
            offset_bytes: DSBPN_OFFSET_STOP_VALUE,
            event_slot_id: stop_slot_id,
        });
    }

    Ok(entries)
}

pub fn validate_notify_positions(
    geometry: &DirectSoundRingGeometry,
    policy: &NotifyTablePolicy,
    entries: &[NotifyPositionEntry],
) -> Result<NotifyPlanSummary, DirectSoundNotifySpecError> {
    let metrics = geometry.validate()?;
    if entries.is_empty() {
        return Err(DirectSoundNotifySpecError::new(
            DirectSoundNotifyErrorCode::EmptyNotifyTable,
            "通知位置表不能为空",
        ));
    }
    if entries.len() > policy.max_positions {
        return Err(DirectSoundNotifySpecError::new(
            DirectSoundNotifyErrorCode::NotifyCountExceedsLimit,
            format!(
                "通知位置数量 {} 超过策略上限 {}",
                entries.len(),
                policy.max_positions
            ),
        ));
    }

    let mut seen_offsets = BTreeSet::new();
    let mut seen_slots = BTreeSet::new();
    let mut offset_to_event_slot = BTreeMap::new();
    let mut playback_offsets = Vec::new();
    let mut has_stop_sentinel = false;
    let mut prev_offset: Option<u32> = None;

    for (index, entry) in entries.iter().enumerate() {
        if entry.event_slot_id == 0 {
            return Err(DirectSoundNotifySpecError::new(
                DirectSoundNotifyErrorCode::InvalidEventSlotId,
                format!("第 {} 项通知事件槽位编号为零，非法", index),
            ));
        }
        if !seen_slots.insert(entry.event_slot_id) {
            return Err(DirectSoundNotifySpecError::new(
                DirectSoundNotifyErrorCode::DuplicateEventSlotId,
                format!("通知事件槽位编号 {} 重复绑定", entry.event_slot_id),
            ));
        }
        if !seen_offsets.insert(entry.offset_bytes) {
            return Err(DirectSoundNotifySpecError::new(
                DirectSoundNotifyErrorCode::DuplicateNotifyOffset,
                format!("通知偏移位置 {} 重复注册", entry.offset_bytes),
            ));
        }

        if let Some(prev) = prev_offset
            && policy.require_sorted_ascending
            && entry.offset_bytes <= prev
        {
            return Err(DirectSoundNotifySpecError::new(
                DirectSoundNotifyErrorCode::NotifyOrderNotAscending,
                format!(
                    "通知位置未按严格升序排列：前项 {}，当前项 {}",
                    prev, entry.offset_bytes
                ),
            ));
        }
        prev_offset = Some(entry.offset_bytes);

        if entry.is_stop_sentinel() {
            has_stop_sentinel = true;
            if policy.require_sorted_ascending && index + 1 != entries.len() {
                return Err(DirectSoundNotifySpecError::new(
                    DirectSoundNotifyErrorCode::StopSentinelNotLast,
                    "停止哨兵位置必须位于升序通知表末尾",
                ));
            }
        } else {
            if entry.offset_bytes >= geometry.buffer_bytes {
                return Err(DirectSoundNotifySpecError::new(
                    DirectSoundNotifyErrorCode::NotifyOffsetOutOfRange,
                    format!(
                        "通知偏移 {} 超出环形缓冲上限 {}",
                        entry.offset_bytes, geometry.buffer_bytes
                    ),
                ));
            }
            if policy.require_block_alignment && entry.offset_bytes % metrics.block_align != 0 {
                return Err(DirectSoundNotifySpecError::new(
                    DirectSoundNotifyErrorCode::NotifyOffsetNotAligned,
                    format!(
                        "通知偏移 {} 未按帧对齐字节数 {} 对齐",
                        entry.offset_bytes, metrics.block_align
                    ),
                ));
            }
            playback_offsets.push(entry.offset_bytes);
        }

        offset_to_event_slot.insert(entry.offset_bytes, entry.event_slot_id);
    }

    if policy.require_stop_sentinel && !has_stop_sentinel {
        return Err(DirectSoundNotifySpecError::new(
            DirectSoundNotifyErrorCode::StopSentinelRequired,
            "当前策略要求通知表必须包含停止哨兵位置",
        ));
    }

    playback_offsets.sort_unstable();
    let (min_spacing, max_spacing) = if playback_offsets.is_empty() {
        (0, 0)
    } else if playback_offsets.len() == 1 {
        (geometry.buffer_bytes, geometry.buffer_bytes)
    } else {
        let mut min_gap = u32::MAX;
        let mut max_gap = 0u32;
        for pair in playback_offsets.windows(2) {
            let gap = pair[1] - pair[0];
            if gap < min_gap {
                min_gap = gap;
            }
            if gap > max_gap {
                max_gap = gap;
            }
        }
        let wrap_gap = geometry.buffer_bytes - playback_offsets[playback_offsets.len() - 1]
            + playback_offsets[0];
        if wrap_gap < min_gap {
            min_gap = wrap_gap;
        }
        if wrap_gap > max_gap {
            max_gap = wrap_gap;
        }
        (min_gap, max_gap)
    };

    if !playback_offsets.is_empty() && min_spacing < policy.min_notify_spacing_bytes {
        return Err(DirectSoundNotifySpecError::new(
            DirectSoundNotifyErrorCode::NotifySpacingTooSmall,
            format!(
                "相邻通知位置最小环形间距 {} 字节低于策略下限 {} 字节",
                min_spacing, policy.min_notify_spacing_bytes
            ),
        ));
    }

    Ok(NotifyPlanSummary {
        playback_notify_count: playback_offsets.len(),
        has_stop_sentinel,
        min_circular_spacing_bytes: min_spacing,
        max_circular_spacing_bytes: max_spacing,
        offset_to_event_slot,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NextNotifyTrigger {
    pub entry: NotifyPositionEntry,
    pub distance_bytes: u32,
    pub distance_frames: u32,
    pub eta_us: u64,
}

pub fn next_notify_after_cursor(
    geometry: &DirectSoundRingGeometry,
    entries: &[NotifyPositionEntry],
    play_cursor_bytes: u32,
) -> Result<Option<NextNotifyTrigger>, DirectSoundNotifySpecError> {
    let metrics = geometry.validate()?;
    if play_cursor_bytes >= geometry.buffer_bytes {
        return Err(DirectSoundNotifySpecError::new(
            DirectSoundNotifyErrorCode::CursorOutOfRange,
            format!(
                "播放游标 {} 超出环形缓冲上限 {}",
                play_cursor_bytes, geometry.buffer_bytes
            ),
        ));
    }

    let mut best: Option<(u32, NotifyPositionEntry)> = None;
    for &entry in entries {
        if entry.is_stop_sentinel() {
            continue;
        }
        if entry.offset_bytes >= geometry.buffer_bytes {
            return Err(DirectSoundNotifySpecError::new(
                DirectSoundNotifyErrorCode::NotifyOffsetOutOfRange,
                format!(
                    "通知偏移 {} 超出环形缓冲上限 {}",
                    entry.offset_bytes, geometry.buffer_bytes
                ),
            ));
        }
        let raw_dist =
            circular_forward_distance(play_cursor_bytes, entry.offset_bytes, geometry.buffer_bytes);
        let dist = if raw_dist == 0 {
            geometry.buffer_bytes
        } else {
            raw_dist
        };
        match best {
            Some((best_dist, _)) if dist >= best_dist => {}
            _ => {
                best = Some((dist, entry));
            }
        }
    }

    match best {
        None => Ok(None),
        Some((distance_bytes, entry)) => {
            let distance_frames = distance_bytes / metrics.block_align;
            let eta_us = geometry.format.bytes_to_microseconds(distance_bytes)?;
            Ok(Some(NextNotifyTrigger {
                entry,
                distance_bytes,
                distance_frames,
                eta_us,
            }))
        }
    }
}

pub fn encode_notify_positions_le(entries: &[NotifyPositionEntry]) -> Vec<u8> {
    let mut out = Vec::with_capacity(entries.len().saturating_mul(NOTIFY_RECORD_WIRE_BYTES));
    for entry in entries {
        out.extend_from_slice(&entry.offset_bytes.to_le_bytes());
        out.extend_from_slice(&entry.event_slot_id.to_le_bytes());
    }
    out
}

pub fn decode_notify_positions_le(
    bytes: &[u8],
) -> Result<Vec<NotifyPositionEntry>, DirectSoundNotifySpecError> {
    if bytes.is_empty() || bytes.len() % NOTIFY_RECORD_WIRE_BYTES != 0 {
        return Err(DirectSoundNotifySpecError::new(
            DirectSoundNotifyErrorCode::InvalidWireLength,
            format!(
                "通知位置线协议字节长度 {} 非法，须为 {} 字节的非零整数倍",
                bytes.len(),
                NOTIFY_RECORD_WIRE_BYTES
            ),
        ));
    }
    let count = bytes.len() / NOTIFY_RECORD_WIRE_BYTES;
    let mut out = Vec::with_capacity(count);
    for chunk in bytes.chunks_exact(NOTIFY_RECORD_WIRE_BYTES) {
        let offset_bytes = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        let event_slot_id = u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]);
        out.push(NotifyPositionEntry {
            offset_bytes,
            event_slot_id,
        });
    }
    Ok(out)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotifyAuditMatrixReport {
    pub accepted_indices: Vec<usize>,
    pub rejected_indices: Vec<usize>,
    pub valid_playback_offsets: BTreeSet<u32>,
    pub error_distribution: BTreeMap<DirectSoundNotifyErrorCode, usize>,
}

pub fn audit_notify_table_matrix(
    geometry: &DirectSoundRingGeometry,
    policy: &NotifyTablePolicy,
    candidates: &[Vec<NotifyPositionEntry>],
) -> NotifyAuditMatrixReport {
    let mut accepted_indices = Vec::new();
    let mut rejected_indices = Vec::new();
    let mut valid_playback_offsets = BTreeSet::new();
    let mut error_distribution = BTreeMap::new();

    for (idx, table) in candidates.iter().enumerate() {
        match validate_notify_positions(geometry, policy, table) {
            Ok(summary) => {
                accepted_indices.push(idx);
                for &offset in summary.offset_to_event_slot.keys() {
                    if offset != DSBPN_OFFSET_STOP_VALUE {
                        valid_playback_offsets.insert(offset);
                    }
                }
            }
            Err(err) => {
                rejected_indices.push(idx);
                let counter = error_distribution.entry(err.code).or_insert(0);
                *counter += 1;
            }
        }
    }

    NotifyAuditMatrixReport {
        accepted_indices,
        rejected_indices,
        valid_playback_offsets,
        error_distribution,
    }
}

#[cfg(test)]
mod tests;
