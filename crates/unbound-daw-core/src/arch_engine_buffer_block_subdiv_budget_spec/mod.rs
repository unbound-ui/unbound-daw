use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MAX_HOST_BLOCK_FRAMES: u32 = 8_192;
const MAX_UTILIZATION_BPS: u32 = 10_000;
const NANOS_PER_SECOND: u128 = 1_000_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EventKind {
    TransportBoundary,
    TempoMapChange,
    PluginBypassToggle,
    MidiNote,
    ParameterAutomation,
}

impl EventKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::TransportBoundary => "走带边界",
            Self::TempoMapChange => "速度变更",
            Self::PluginBypassToggle => "旁通切换",
            Self::MidiNote => "音符事件",
            Self::ParameterAutomation => "参数自动化",
        }
    }

    pub fn forces_hard_split(self) -> bool {
        matches!(self, Self::TransportBoundary | Self::TempoMapChange)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubBlockEvent {
    pub event_id: u64,
    pub node_id: u32,
    pub sample_offset: u32,
    pub kind: EventKind,
    pub priority: u8,
    pub requires_hard_split: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BufferBlockSubdivBudgetPolicy {
    pub sample_rate_hz: u32,
    pub host_block_frames: u32,
    pub min_subblock_frames: u32,
    pub max_subblock_frames: u32,
    pub max_subblocks_per_host_block: u32,
    pub max_events_per_host_block: u32,
    pub max_events_per_subblock: u32,
    pub per_subblock_overhead_ns: u64,
    pub per_event_dispatch_ns: u64,
    pub per_frame_dsp_ns: u64,
    pub max_budget_utilization_bps: u32,
    pub coalesce_window_frames: u32,
    pub enforce_simd_alignment_frames: u32,
}

impl BufferBlockSubdivBudgetPolicy {
    pub fn studio_default(sample_rate_hz: u32, host_block_frames: u32) -> Self {
        let max_subblock = if host_block_frames < 64 {
            host_block_frames.max(1)
        } else {
            64
        };
        let min_subblock = if max_subblock < 16 { max_subblock } else { 16 };
        let simd_align = if min_subblock >= 8 && min_subblock.is_multiple_of(8) {
            8
        } else {
            1
        };
        Self {
            sample_rate_hz,
            host_block_frames,
            min_subblock_frames: min_subblock,
            max_subblock_frames: max_subblock,
            max_subblocks_per_host_block: 32,
            max_events_per_host_block: 512,
            max_events_per_subblock: 64,
            per_subblock_overhead_ns: 4_500,
            per_event_dispatch_ns: 600,
            per_frame_dsp_ns: 1_200,
            max_budget_utilization_bps: 7_500,
            coalesce_window_frames: 4,
            enforce_simd_alignment_frames: simd_align,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ViolationSeverity {
    Warning,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ViolationCode {
    SubblockCountExceeded,
    TotalEventsExceeded,
    SubblockEventsExceeded,
    SubblockTooShort,
    SubblockTooLong,
    SimdAlignmentMismatch,
    TimeBudgetExceeded,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubdivBudgetViolation {
    pub code: ViolationCode,
    pub severity: ViolationSeverity,
    pub slice_index: Option<u32>,
    pub actual: u64,
    pub limit: u64,
    pub message_zh: String,
}

impl fmt::Display for SubdivBudgetViolation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message_zh)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SubdivBudgetError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidHostBlockFrames {
        host_block_frames: u32,
    },
    InvalidSubblockBounds {
        min_frames: u32,
        max_frames: u32,
        host_frames: u32,
    },
    InvalidSubblockCountLimit {
        max_subblocks: u32,
    },
    InvalidEventLimit {
        field_zh: &'static str,
    },
    InvalidUtilizationBps {
        bps: u32,
    },
    InvalidSimdAlignment {
        alignment: u32,
        min_frames: u32,
    },
    DuplicateEventId {
        event_id: u64,
    },
    EventOffsetOutOfRange {
        event_id: u64,
        sample_offset: u32,
        host_block_frames: u32,
    },
    InvalidSliceCoverage {
        detail_zh: String,
    },
    BudgetArithmeticOverflow {
        detail_zh: &'static str,
    },
}

impl fmt::Display for SubdivBudgetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => write!(
                f,
                "采样率 {} 赫兹超出允许范围（{} 至 {} 赫兹）",
                sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
            ),
            Self::InvalidHostBlockFrames { host_block_frames } => write!(
                f,
                "宿主块帧数 {} 无效，必须在 1 至 {} 帧之间",
                host_block_frames, MAX_HOST_BLOCK_FRAMES
            ),
            Self::InvalidSubblockBounds {
                min_frames,
                max_frames,
                host_frames,
            } => write!(
                f,
                "子块帧数边界无效：最小 {} 帧、最大 {} 帧、宿主块 {} 帧",
                min_frames, max_frames, host_frames
            ),
            Self::InvalidSubblockCountLimit { max_subblocks } => {
                write!(f, "单宿主块最大子块数量上限 {} 必须大于零", max_subblocks)
            }
            Self::InvalidEventLimit { field_zh } => {
                write!(f, "事件数量预算上限字段「{}」必须大于零", field_zh)
            }
            Self::InvalidUtilizationBps { bps } => write!(
                f,
                "实时预算利用率上限 {} 基点无效，必须在 1 至 {} 基点之间",
                bps, MAX_UTILIZATION_BPS
            ),
            Self::InvalidSimdAlignment {
                alignment,
                min_frames,
            } => write!(
                f,
                "向量对齐帧数 {} 无效，必须为二的幂且能整除最小子块帧数 {}",
                alignment, min_frames
            ),
            Self::DuplicateEventId { event_id } => {
                write!(f, "存在重复的事件编号 {}", event_id)
            }
            Self::EventOffsetOutOfRange {
                event_id,
                sample_offset,
                host_block_frames,
            } => write!(
                f,
                "事件编号 {} 的采样偏移 {} 超出宿主块范围（最大有效偏移为 {}）",
                event_id,
                sample_offset,
                host_block_frames.saturating_sub(1)
            ),
            Self::InvalidSliceCoverage { detail_zh } => {
                write!(f, "子块切片覆盖校验失败：{}", detail_zh)
            }
            Self::BudgetArithmeticOverflow { detail_zh } => {
                write!(f, "预算数值计算溢出：{}", detail_zh)
            }
        }
    }
}

impl std::error::Error for SubdivBudgetError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubBlockSlice {
    pub slice_index: u32,
    pub start_frame: u32,
    pub frame_count: u32,
    pub event_ids: Vec<u64>,
    pub event_counts_by_kind: BTreeMap<EventKind, u32>,
    pub coalesced_event_count: u32,
    pub estimated_cost_ns: u64,
}

impl SubBlockSlice {
    pub fn end_frame(&self) -> u32 {
        self.start_frame.saturating_add(self.frame_count)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubdivBudgetReport {
    pub slices: Vec<SubBlockSlice>,
    pub total_frames_covered: u32,
    pub total_events_scheduled: u32,
    pub total_coalesced_events: u32,
    pub hard_split_offsets: BTreeSet<u32>,
    pub block_deadline_ns: u64,
    pub budget_ceiling_ns: u64,
    pub estimated_total_ns: u64,
    pub utilization_bps: u32,
    pub node_event_histogram: BTreeMap<u32, u32>,
    pub violations: Vec<SubdivBudgetViolation>,
}

impl SubdivBudgetReport {
    pub fn is_budget_compliant(&self) -> bool {
        !self
            .violations
            .iter()
            .any(|v| v.severity == ViolationSeverity::Error)
    }

    pub fn error_violation_count(&self) -> usize {
        self.violations
            .iter()
            .filter(|v| v.severity == ViolationSeverity::Error)
            .count()
    }
}

pub fn validate_policy(policy: &BufferBlockSubdivBudgetPolicy) -> Result<(), SubdivBudgetError> {
    if policy.sample_rate_hz < MIN_SAMPLE_RATE_HZ || policy.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
        return Err(SubdivBudgetError::InvalidSampleRate {
            sample_rate_hz: policy.sample_rate_hz,
        });
    }
    if policy.host_block_frames == 0 || policy.host_block_frames > MAX_HOST_BLOCK_FRAMES {
        return Err(SubdivBudgetError::InvalidHostBlockFrames {
            host_block_frames: policy.host_block_frames,
        });
    }
    if policy.min_subblock_frames == 0
        || policy.max_subblock_frames == 0
        || policy.min_subblock_frames > policy.max_subblock_frames
        || policy.max_subblock_frames > policy.host_block_frames
    {
        return Err(SubdivBudgetError::InvalidSubblockBounds {
            min_frames: policy.min_subblock_frames,
            max_frames: policy.max_subblock_frames,
            host_frames: policy.host_block_frames,
        });
    }
    if policy.max_subblocks_per_host_block == 0 {
        return Err(SubdivBudgetError::InvalidSubblockCountLimit {
            max_subblocks: policy.max_subblocks_per_host_block,
        });
    }
    if policy.max_events_per_host_block == 0 {
        return Err(SubdivBudgetError::InvalidEventLimit {
            field_zh: "单宿主块最大事件数",
        });
    }
    if policy.max_events_per_subblock == 0 {
        return Err(SubdivBudgetError::InvalidEventLimit {
            field_zh: "单子块最大事件数",
        });
    }
    if policy.max_budget_utilization_bps == 0
        || policy.max_budget_utilization_bps > MAX_UTILIZATION_BPS
    {
        return Err(SubdivBudgetError::InvalidUtilizationBps {
            bps: policy.max_budget_utilization_bps,
        });
    }
    let align = policy.enforce_simd_alignment_frames;
    if align == 0 || !align.is_power_of_two() || !policy.min_subblock_frames.is_multiple_of(align) {
        return Err(SubdivBudgetError::InvalidSimdAlignment {
            alignment: align,
            min_frames: policy.min_subblock_frames,
        });
    }
    Ok(())
}

pub fn compute_block_deadline_ns(
    host_block_frames: u32,
    sample_rate_hz: u32,
) -> Result<u64, SubdivBudgetError> {
    if sample_rate_hz < MIN_SAMPLE_RATE_HZ || sample_rate_hz > MAX_SAMPLE_RATE_HZ {
        return Err(SubdivBudgetError::InvalidSampleRate { sample_rate_hz });
    }
    if host_block_frames == 0 || host_block_frames > MAX_HOST_BLOCK_FRAMES {
        return Err(SubdivBudgetError::InvalidHostBlockFrames { host_block_frames });
    }
    let numer = u128::from(host_block_frames) * NANOS_PER_SECOND;
    let denom = u128::from(sample_rate_hz);
    let deadline = numer / denom;
    u64::try_from(deadline).map_err(|_| SubdivBudgetError::BudgetArithmeticOverflow {
        detail_zh: "实时块截止时长超出无符号六十四位整数范围",
    })
}

pub fn verify_slice_coverage(
    host_block_frames: u32,
    slices: &[SubBlockSlice],
) -> Result<(), SubdivBudgetError> {
    if host_block_frames == 0 || host_block_frames > MAX_HOST_BLOCK_FRAMES {
        return Err(SubdivBudgetError::InvalidHostBlockFrames { host_block_frames });
    }
    if slices.is_empty() {
        return Err(SubdivBudgetError::InvalidSliceCoverage {
            detail_zh: "子块切片列表不能为空".to_string(),
        });
    }
    let mut cursor: u32 = 0;
    for (idx, slice) in slices.iter().enumerate() {
        let target_index =
            u32::try_from(idx).map_err(|_| SubdivBudgetError::BudgetArithmeticOverflow {
                detail_zh: "子块切片索引超出范围",
            })?;
        if slice.slice_index != target_index {
            return Err(SubdivBudgetError::InvalidSliceCoverage {
                detail_zh: format!(
                    "第 {} 个切片的索引号 {} 与目标序号 {} 不一致",
                    idx, slice.slice_index, target_index
                ),
            });
        }
        if slice.frame_count == 0 {
            return Err(SubdivBudgetError::InvalidSliceCoverage {
                detail_zh: format!("切片 {} 的帧数不能为零", slice.slice_index),
            });
        }
        if slice.start_frame != cursor {
            return Err(SubdivBudgetError::InvalidSliceCoverage {
                detail_zh: format!(
                    "切片 {} 起始帧 {} 与前驱结束帧 {} 不连续",
                    slice.slice_index, slice.start_frame, cursor
                ),
            });
        }
        cursor = cursor.checked_add(slice.frame_count).ok_or(
            SubdivBudgetError::BudgetArithmeticOverflow {
                detail_zh: "累计覆盖帧数溢出",
            },
        )?;
    }
    if cursor != host_block_frames {
        return Err(SubdivBudgetError::InvalidSliceCoverage {
            detail_zh: format!(
                "子块累计覆盖 {} 帧，与宿主块总帧数 {} 不匹配",
                cursor, host_block_frames
            ),
        });
    }
    Ok(())
}

pub fn plan_and_audit_subdiv_budget(
    policy: &BufferBlockSubdivBudgetPolicy,
    events: &[SubBlockEvent],
) -> Result<SubdivBudgetReport, SubdivBudgetError> {
    validate_policy(policy)?;

    let mut seen_ids = BTreeSet::new();
    let mut sorted_events: Vec<&SubBlockEvent> = Vec::with_capacity(events.len());
    for ev in events {
        if !seen_ids.insert(ev.event_id) {
            return Err(SubdivBudgetError::DuplicateEventId {
                event_id: ev.event_id,
            });
        }
        if ev.sample_offset >= policy.host_block_frames {
            return Err(SubdivBudgetError::EventOffsetOutOfRange {
                event_id: ev.event_id,
                sample_offset: ev.sample_offset,
                host_block_frames: policy.host_block_frames,
            });
        }
        sorted_events.push(ev);
    }

    sorted_events.sort_by(|a, b| {
        a.sample_offset
            .cmp(&b.sample_offset)
            .then_with(|| a.priority.cmp(&b.priority))
            .then_with(|| a.event_id.cmp(&b.event_id))
    });

    let mut split_points = BTreeSet::new();
    split_points.insert(0_u32);
    split_points.insert(policy.host_block_frames);

    let mut hard_split_offsets = BTreeSet::new();
    for ev in &sorted_events {
        if ev.sample_offset > 0 && (ev.requires_hard_split || ev.kind.forces_hard_split()) {
            split_points.insert(ev.sample_offset);
            hard_split_offsets.insert(ev.sample_offset);
        }
    }

    let mut last_soft_boundary: u32 = 0;
    for ev in &sorted_events {
        if ev.sample_offset == 0 {
            continue;
        }
        if split_points.contains(&ev.sample_offset) {
            last_soft_boundary = ev.sample_offset;
            continue;
        }
        let prev_boundary = match split_points.range(..ev.sample_offset).next_back() {
            Some(v) => *v,
            None => 0,
        };
        let next_boundary = match split_points.range(ev.sample_offset..).next() {
            Some(v) => *v,
            None => policy.host_block_frames,
        };
        let dist_prev = ev.sample_offset.saturating_sub(prev_boundary);
        let dist_next = next_boundary.saturating_sub(ev.sample_offset);
        let dist_last_soft = ev.sample_offset.saturating_sub(last_soft_boundary);
        if dist_prev >= policy.min_subblock_frames
            && dist_next >= policy.min_subblock_frames
            && dist_last_soft > policy.coalesce_window_frames
        {
            split_points.insert(ev.sample_offset);
            last_soft_boundary = ev.sample_offset;
        }
    }

    let base_points: Vec<u32> = split_points.iter().copied().collect();
    for pair in base_points.windows(2) {
        let mut seg_start = pair[0];
        let seg_end = pair[1];
        while seg_end.saturating_sub(seg_start) > policy.max_subblock_frames {
            let remaining = seg_end.saturating_sub(seg_start);
            let mut step = policy.max_subblock_frames;
            let tail = remaining.saturating_sub(step);
            if tail < policy.min_subblock_frames
                && remaining >= policy.min_subblock_frames.saturating_mul(2)
            {
                step = remaining.saturating_sub(policy.min_subblock_frames);
            }
            seg_start = seg_start.saturating_add(step);
            if seg_start < seg_end {
                split_points.insert(seg_start);
            } else {
                break;
            }
        }
    }

    let final_points: Vec<u32> = split_points.into_iter().collect();
    let mut slices: Vec<SubBlockSlice> = Vec::with_capacity(final_points.len().saturating_sub(1));
    let mut node_event_histogram: BTreeMap<u32, u32> = BTreeMap::new();
    let mut total_coalesced_events: u32 = 0;

    for (idx, pair) in final_points.windows(2).enumerate() {
        let start_frame = pair[0];
        let end_frame = pair[1];
        let frame_count = end_frame.saturating_sub(start_frame);
        let slice_index =
            u32::try_from(idx).map_err(|_| SubdivBudgetError::BudgetArithmeticOverflow {
                detail_zh: "子块索引超出范围",
            })?;
        slices.push(SubBlockSlice {
            slice_index,
            start_frame,
            frame_count,
            event_ids: Vec::new(),
            event_counts_by_kind: BTreeMap::new(),
            coalesced_event_count: 0,
            estimated_cost_ns: 0,
        });
    }

    for ev in &sorted_events {
        let target_idx = match slices.binary_search_by(|slice| {
            if ev.sample_offset < slice.start_frame {
                core::cmp::Ordering::Greater
            } else if ev.sample_offset >= slice.end_frame() {
                core::cmp::Ordering::Less
            } else {
                core::cmp::Ordering::Equal
            }
        }) {
            Ok(i) => i,
            Err(_) => {
                return Err(SubdivBudgetError::InvalidSliceCoverage {
                    detail_zh: format!(
                        "事件编号 {} 的采样偏移 {} 无法映射到任何子块切片",
                        ev.event_id, ev.sample_offset
                    ),
                });
            }
        };
        let slice = &mut slices[target_idx];
        slice.event_ids.push(ev.event_id);
        let kind_entry = slice.event_counts_by_kind.entry(ev.kind).or_insert(0);
        *kind_entry = kind_entry.saturating_add(1);
        if ev.sample_offset > slice.start_frame {
            slice.coalesced_event_count = slice.coalesced_event_count.saturating_add(1);
            total_coalesced_events = total_coalesced_events.saturating_add(1);
        }
        let node_entry = node_event_histogram.entry(ev.node_id).or_insert(0);
        *node_entry = node_entry.saturating_add(1);
    }

    let mut estimated_total_ns: u64 = 0;
    for slice in &mut slices {
        let event_count_u64 = u64::try_from(slice.event_ids.len()).map_err(|_| {
            SubdivBudgetError::BudgetArithmeticOverflow {
                detail_zh: "单子块事件数转换溢出",
            }
        })?;
        let frame_cost = u128::from(slice.frame_count) * u128::from(policy.per_frame_dsp_ns);
        let event_cost = u128::from(event_count_u64) * u128::from(policy.per_event_dispatch_ns);
        let slice_cost_u128 = u128::from(policy.per_subblock_overhead_ns)
            .checked_add(frame_cost)
            .and_then(|v| v.checked_add(event_cost))
            .ok_or(SubdivBudgetError::BudgetArithmeticOverflow {
                detail_zh: "单子块耗时预算累加溢出",
            })?;
        let slice_cost = u64::try_from(slice_cost_u128).map_err(|_| {
            SubdivBudgetError::BudgetArithmeticOverflow {
                detail_zh: "单子块耗时超出无符号六十四位整数范围",
            }
        })?;
        slice.estimated_cost_ns = slice_cost;
        estimated_total_ns = estimated_total_ns.checked_add(slice_cost).ok_or(
            SubdivBudgetError::BudgetArithmeticOverflow {
                detail_zh: "宿主块总耗时预算累加溢出",
            },
        )?;
    }

    verify_slice_coverage(policy.host_block_frames, &slices)?;

    let block_deadline_ns =
        compute_block_deadline_ns(policy.host_block_frames, policy.sample_rate_hz)?;
    let budget_ceiling_u128 = (u128::from(block_deadline_ns)
        * u128::from(policy.max_budget_utilization_bps))
        / u128::from(MAX_UTILIZATION_BPS);
    let budget_ceiling_ns = u64::try_from(budget_ceiling_u128).map_err(|_| {
        SubdivBudgetError::BudgetArithmeticOverflow {
            detail_zh: "预算耗时上限超出范围",
        }
    })?;

    let utilization_bps = if block_deadline_ns == 0 {
        MAX_UTILIZATION_BPS
    } else {
        let raw_bps = (u128::from(estimated_total_ns) * u128::from(MAX_UTILIZATION_BPS))
            / u128::from(block_deadline_ns);
        match u32::try_from(raw_bps) {
            Ok(v) => v,
            Err(_) => u32::MAX,
        }
    };

    let mut violations: Vec<SubdivBudgetViolation> = Vec::new();

    let slice_count_u64 =
        u64::try_from(slices.len()).map_err(|_| SubdivBudgetError::BudgetArithmeticOverflow {
            detail_zh: "子块总数转换溢出",
        })?;
    if slice_count_u64 > u64::from(policy.max_subblocks_per_host_block) {
        violations.push(SubdivBudgetViolation {
            code: ViolationCode::SubblockCountExceeded,
            severity: ViolationSeverity::Error,
            slice_index: None,
            actual: slice_count_u64,
            limit: u64::from(policy.max_subblocks_per_host_block),
            message_zh: format!(
                "子块切分总数 {} 超出单宿主块上限 {}",
                slice_count_u64, policy.max_subblocks_per_host_block
            ),
        });
    }

    let total_events_u32 = u32::try_from(sorted_events.len()).map_err(|_| {
        SubdivBudgetError::BudgetArithmeticOverflow {
            detail_zh: "总事件数超出三十二位无符号整数范围",
        }
    })?;
    if total_events_u32 > policy.max_events_per_host_block {
        violations.push(SubdivBudgetViolation {
            code: ViolationCode::TotalEventsExceeded,
            severity: ViolationSeverity::Error,
            slice_index: None,
            actual: u64::from(total_events_u32),
            limit: u64::from(policy.max_events_per_host_block),
            message_zh: format!(
                "宿主块事件总数 {} 超出预算上限 {}",
                total_events_u32, policy.max_events_per_host_block
            ),
        });
    }

    for slice in &slices {
        let ev_len = u64::try_from(slice.event_ids.len()).map_err(|_| {
            SubdivBudgetError::BudgetArithmeticOverflow {
                detail_zh: "子块事件长度转换溢出",
            }
        })?;
        if ev_len > u64::from(policy.max_events_per_subblock) {
            violations.push(SubdivBudgetViolation {
                code: ViolationCode::SubblockEventsExceeded,
                severity: ViolationSeverity::Error,
                slice_index: Some(slice.slice_index),
                actual: ev_len,
                limit: u64::from(policy.max_events_per_subblock),
                message_zh: format!(
                    "子块 {} 承载事件数 {} 超出单子块上限 {}",
                    slice.slice_index, ev_len, policy.max_events_per_subblock
                ),
            });
        }
        if slice.frame_count < policy.min_subblock_frames {
            violations.push(SubdivBudgetViolation {
                code: ViolationCode::SubblockTooShort,
                severity: ViolationSeverity::Warning,
                slice_index: Some(slice.slice_index),
                actual: u64::from(slice.frame_count),
                limit: u64::from(policy.min_subblock_frames),
                message_zh: format!(
                    "子块 {} 长度 {} 帧低于最小推荐粒度 {} 帧（由硬切分边界触发）",
                    slice.slice_index, slice.frame_count, policy.min_subblock_frames
                ),
            });
        }
        if slice.frame_count > policy.max_subblock_frames {
            violations.push(SubdivBudgetViolation {
                code: ViolationCode::SubblockTooLong,
                severity: ViolationSeverity::Error,
                slice_index: Some(slice.slice_index),
                actual: u64::from(slice.frame_count),
                limit: u64::from(policy.max_subblock_frames),
                message_zh: format!(
                    "子块 {} 长度 {} 帧超出最大允许粒度 {} 帧",
                    slice.slice_index, slice.frame_count, policy.max_subblock_frames
                ),
            });
        }
        if policy.enforce_simd_alignment_frames > 1
            && !slice
                .frame_count
                .is_multiple_of(policy.enforce_simd_alignment_frames)
        {
            violations.push(SubdivBudgetViolation {
                code: ViolationCode::SimdAlignmentMismatch,
                severity: ViolationSeverity::Warning,
                slice_index: Some(slice.slice_index),
                actual: u64::from(slice.frame_count),
                limit: u64::from(policy.enforce_simd_alignment_frames),
                message_zh: format!(
                    "子块 {} 长度 {} 帧未满足 {} 帧向量对齐要求",
                    slice.slice_index, slice.frame_count, policy.enforce_simd_alignment_frames
                ),
            });
        }
    }

    if estimated_total_ns > budget_ceiling_ns {
        violations.push(SubdivBudgetViolation {
            code: ViolationCode::TimeBudgetExceeded,
            severity: ViolationSeverity::Error,
            slice_index: None,
            actual: estimated_total_ns,
            limit: budget_ceiling_ns,
            message_zh: format!(
                "预估块处理耗时 {} 纳秒超出实时预算上限 {} 纳秒（利用率 {} 基点）",
                estimated_total_ns, budget_ceiling_ns, utilization_bps
            ),
        });
    }

    Ok(SubdivBudgetReport {
        slices,
        total_frames_covered: policy.host_block_frames,
        total_events_scheduled: total_events_u32,
        total_coalesced_events,
        hard_split_offsets,
        block_deadline_ns,
        budget_ceiling_ns,
        estimated_total_ns,
        utilization_bps,
        node_event_histogram,
        violations,
    })
}

pub fn summarize_budget_report_zh(report: &SubdivBudgetReport) -> String {
    let status = if report.is_budget_compliant() {
        "通过"
    } else {
        "超限"
    };
    format!(
        "块切分预算审计{}：共 {} 个子块，覆盖 {} 帧，调度 {} 条事件（合并 {} 条），预估耗时 {} 纳秒 / 上限 {} 纳秒（利用率 {} 基点），告警与错误 {} 项",
        status,
        report.slices.len(),
        report.total_frames_covered,
        report.total_events_scheduled,
        report.total_coalesced_events,
        report.estimated_total_ns,
        report.budget_ceiling_ns,
        report.utilization_bps,
        report.violations.len()
    )
}

#[cfg(test)]
mod tests;
