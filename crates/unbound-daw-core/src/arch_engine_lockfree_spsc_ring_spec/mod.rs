use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RingQueueRole {
    AudioBlockStream,
    MidiEventPipe,
    ParameterUpdates,
    MeterSnapshotFeed,
    DiskPreloadStream,
    ControlCommandPipe,
}

impl RingQueueRole {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AudioBlockStream => "音频块流",
            Self::MidiEventPipe => "MIDI事件管道",
            Self::ParameterUpdates => "参数更新队列",
            Self::MeterSnapshotFeed => "电平快照流",
            Self::DiskPreloadStream => "磁盘预读流",
            Self::ControlCommandPipe => "控制命令管道",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CacheLineClass {
    Standard64,
    AppleSilicon128,
    ServerPrefetch128,
}

impl CacheLineClass {
    pub fn bytes(self) -> usize {
        match self {
            Self::Standard64 => 64,
            Self::AppleSilicon128 => 128,
            Self::ServerPrefetch128 => 128,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoundingPolicy {
    ExactPowerOfTwo,
    CeilPowerOfTwo,
    FloorPowerOfTwo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverflowStrategy {
    DropNewest,
    OverwriteOldest,
    RejectBackpressure,
    SignalXrun,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WatermarkSeverity {
    Normal,
    LowWatermarkWarning,
    HighWatermarkWarning,
    StarvationRisk,
    OverflowRisk,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpscRingError {
    EmptyIdentifier {
        field: &'static str,
    },
    InvalidCapacity {
        reason: String,
    },
    CapacityNotPowerOfTwo {
        requested: usize,
    },
    InvalidElementLayout {
        reason: String,
    },
    InvalidWatermark {
        reason: String,
    },
    FalseSharingDetected {
        head_offset: usize,
        tail_offset: usize,
        cache_line_bytes: usize,
    },
    BudgetExceeded {
        actual_bytes: usize,
        max_bytes: usize,
    },
    InvalidSampleRateOrBlock {
        reason: String,
    },
    DuplicateQueue {
        id: String,
    },
    QueueNotFound {
        id: String,
    },
}

impl fmt::Display for SpscRingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => write!(f, "字段 {} 不能为空", field),
            Self::InvalidCapacity { reason } => write!(f, "环形队列容量无效：{}", reason),
            Self::CapacityNotPowerOfTwo { requested } => {
                write!(f, "请求容量 {} 不是二的幂次", requested)
            }
            Self::InvalidElementLayout { reason } => write!(f, "元素内存布局无效：{}", reason),
            Self::InvalidWatermark { reason } => write!(f, "高/低水线配置无效：{}", reason),
            Self::FalseSharingDetected {
                head_offset,
                tail_offset,
                cache_line_bytes,
            } => write!(
                f,
                "检测到缓存行伪共享风险：读写游标偏移 {} 与 {} 未按 {} 字节隔离",
                head_offset, tail_offset, cache_line_bytes
            ),
            Self::BudgetExceeded {
                actual_bytes,
                max_bytes,
            } => write!(
                f,
                "环形队列内存占用 {} 字节超出预算上限 {} 字节",
                actual_bytes, max_bytes
            ),
            Self::InvalidSampleRateOrBlock { reason } => {
                write!(f, "采样率或块大小参数无效：{}", reason)
            }
            Self::DuplicateQueue { id } => write!(f, "环形队列标识 {} 已存在", id),
            Self::QueueNotFound { id } => write!(f, "未找到环形队列标识 {}", id),
        }
    }
}

impl std::error::Error for SpscRingError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RingLayoutSpec {
    pub queue_id: String,
    pub role: RingQueueRole,
    pub requested_slots: usize,
    pub element_size_bytes: usize,
    pub element_align_bytes: usize,
    pub cache_line: CacheLineClass,
    pub rounding: RoundingPolicy,
    pub overflow: OverflowStrategy,
    pub low_watermark_pct: u8,
    pub high_watermark_pct: u8,
    pub max_memory_budget_bytes: usize,
    pub head_cursor_offset_bytes: usize,
    pub tail_cursor_offset_bytes: usize,
    pub buffer_base_offset_bytes: usize,
    pub head_tail_padded: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlignedRingGeometry {
    pub aligned_slots: usize,
    pub index_mask: usize,
    pub usable_slots: usize,
    pub cache_line_bytes: usize,
    pub element_stride_bytes: usize,
    pub data_region_bytes: usize,
    pub header_padded_bytes: usize,
    pub total_footprint_bytes: usize,
    pub head_cache_line_index: usize,
    pub tail_cache_line_index: usize,
    pub buffer_cache_line_index: usize,
    pub low_watermark_slots: usize,
    pub high_watermark_slots: usize,
    pub false_sharing_free: bool,
    pub within_memory_budget: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OccupancySample {
    pub occupied_slots: usize,
    pub sample_rate_hz: u32,
    pub block_frames: u32,
    pub dropped_count: u64,
    pub overwritten_count: u64,
    pub timestamp_us: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatermarkAssessment {
    pub occupancy_pct: u8,
    pub free_slots: usize,
    pub buffered_duration_us: u64,
    pub severity: WatermarkSeverity,
    pub needs_producer_throttle: bool,
    pub needs_consumer_boost: bool,
    pub diagnostic: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RealtimeBudgetReport {
    pub queue_id: String,
    pub geometry: AlignedRingGeometry,
    pub peak_occupancy_pct: u8,
    pub min_occupancy_pct: u8,
    pub total_dropped: u64,
    pub total_overwritten: u64,
    pub warnings: Vec<String>,
    pub healthy: bool,
}

fn validate_non_empty(value: &str, field: &'static str) -> Result<(), SpscRingError> {
    if value.trim().is_empty() {
        return Err(SpscRingError::EmptyIdentifier { field });
    }
    Ok(())
}

pub fn align_up_to(value: usize, align: usize) -> Option<usize> {
    if align == 0 || !align.is_power_of_two() {
        return None;
    }
    let mask = align - 1;
    value.checked_add(mask).map(|v| v & !mask)
}

pub fn resolve_power_of_two_capacity(
    requested: usize,
    policy: RoundingPolicy,
) -> Result<usize, SpscRingError> {
    if requested < 2 {
        return Err(SpscRingError::InvalidCapacity {
            reason: "无锁 SPSC 环形队列容量至少需要 2 个槽位以区分空与满".to_string(),
        });
    }
    match policy {
        RoundingPolicy::ExactPowerOfTwo => {
            if !requested.is_power_of_two() {
                return Err(SpscRingError::CapacityNotPowerOfTwo { requested });
            }
            Ok(requested)
        }
        RoundingPolicy::CeilPowerOfTwo => {
            requested
                .checked_next_power_of_two()
                .ok_or_else(|| SpscRingError::InvalidCapacity {
                    reason: "向上对齐二的幂次时发生整数溢出".to_string(),
                })
        }
        RoundingPolicy::FloorPowerOfTwo => {
            if requested.is_power_of_two() {
                Ok(requested)
            } else {
                let next = requested.checked_next_power_of_two().ok_or_else(|| {
                    SpscRingError::InvalidCapacity {
                        reason: "向下对齐二的幂次时超出可表示范围".to_string(),
                    }
                })?;
                let floored = next >> 1;
                if floored < 2 {
                    return Err(SpscRingError::InvalidCapacity {
                        reason: "向下对齐后容量不足 2 个槽位".to_string(),
                    });
                }
                Ok(floored)
            }
        }
    }
}

pub fn compute_element_stride(
    size_bytes: usize,
    align_bytes: usize,
) -> Result<usize, SpscRingError> {
    if size_bytes == 0 {
        return Err(SpscRingError::InvalidElementLayout {
            reason: "元素字节大小不能为 0".to_string(),
        });
    }
    if align_bytes == 0 || !align_bytes.is_power_of_two() {
        return Err(SpscRingError::InvalidElementLayout {
            reason: "元素对齐值必须为非零二的幂次".to_string(),
        });
    }
    align_up_to(size_bytes, align_bytes).ok_or_else(|| SpscRingError::InvalidElementLayout {
        reason: "计算元素步长时发生整数溢出".to_string(),
    })
}

pub fn validate_watermarks(
    low_pct: u8,
    high_pct: u8,
    usable_slots: usize,
) -> Result<(usize, usize), SpscRingError> {
    if usable_slots == 0 {
        return Err(SpscRingError::InvalidCapacity {
            reason: "可用槽位数必须大于 0".to_string(),
        });
    }
    if low_pct >= high_pct {
        return Err(SpscRingError::InvalidWatermark {
            reason: "低水线百分比必须严格小于高水线百分比".to_string(),
        });
    }
    if high_pct > 100 {
        return Err(SpscRingError::InvalidWatermark {
            reason: "高水线百分比不能超过 100".to_string(),
        });
    }
    let low_slots = usable_slots
        .saturating_mul(usize::from(low_pct))
        .div_ceil(100);
    let high_slots = usable_slots
        .saturating_mul(usize::from(high_pct))
        .saturating_add(99)
        / 100;
    let clamped_high = high_slots.min(usable_slots);
    if low_slots >= clamped_high {
        return Err(SpscRingError::InvalidWatermark {
            reason: "换算后的低水线槽位必须小于高水线槽位".to_string(),
        });
    }
    Ok((low_slots, clamped_high))
}

pub fn validate_cursor_isolation(
    spec: &RingLayoutSpec,
    cache_line_bytes: usize,
) -> Result<(usize, usize, usize), SpscRingError> {
    if cache_line_bytes == 0 || !cache_line_bytes.is_power_of_two() {
        return Err(SpscRingError::InvalidElementLayout {
            reason: "缓存行大小必须为非零二的幂次".to_string(),
        });
    }
    let head_line = spec.head_cursor_offset_bytes / cache_line_bytes;
    let tail_line = spec.tail_cursor_offset_bytes / cache_line_bytes;
    let buffer_line = spec.buffer_base_offset_bytes / cache_line_bytes;
    if !spec.head_tail_padded || head_line == tail_line {
        return Err(SpscRingError::FalseSharingDetected {
            head_offset: spec.head_cursor_offset_bytes,
            tail_offset: spec.tail_cursor_offset_bytes,
            cache_line_bytes,
        });
    }
    if buffer_line == head_line || buffer_line == tail_line {
        return Err(SpscRingError::FalseSharingDetected {
            head_offset: spec.head_cursor_offset_bytes,
            tail_offset: spec.buffer_base_offset_bytes,
            cache_line_bytes,
        });
    }
    Ok((head_line, tail_line, buffer_line))
}

pub fn build_aligned_geometry(spec: &RingLayoutSpec) -> Result<AlignedRingGeometry, SpscRingError> {
    validate_non_empty(&spec.queue_id, "queue_id")?;
    let cache_line_bytes = spec.cache_line.bytes();
    let aligned_slots = resolve_power_of_two_capacity(spec.requested_slots, spec.rounding)?;
    let usable_slots = aligned_slots - 1;
    let index_mask = aligned_slots - 1;
    let element_stride_bytes =
        compute_element_stride(spec.element_size_bytes, spec.element_align_bytes)?;
    let (head_line, tail_line, buffer_line) = validate_cursor_isolation(spec, cache_line_bytes)?;
    let (low_watermark_slots, high_watermark_slots) = validate_watermarks(
        spec.low_watermark_pct,
        spec.high_watermark_pct,
        usable_slots,
    )?;
    let raw_data_bytes = aligned_slots
        .checked_mul(element_stride_bytes)
        .ok_or_else(|| SpscRingError::InvalidCapacity {
            reason: "数据区总字节数计算溢出".to_string(),
        })?;
    let data_region_bytes = align_up_to(raw_data_bytes, cache_line_bytes).ok_or_else(|| {
        SpscRingError::InvalidCapacity {
            reason: "数据区按缓存行向上对齐时溢出".to_string(),
        }
    })?;
    let header_padded_bytes =
        cache_line_bytes
            .checked_mul(2)
            .ok_or_else(|| SpscRingError::InvalidCapacity {
                reason: "头部填充区字节数计算溢出".to_string(),
            })?;
    let total_footprint_bytes = header_padded_bytes
        .checked_add(data_region_bytes)
        .ok_or_else(|| SpscRingError::InvalidCapacity {
            reason: "环形队列总内存占用计算溢出".to_string(),
        })?;
    if spec.max_memory_budget_bytes == 0 || total_footprint_bytes > spec.max_memory_budget_bytes {
        return Err(SpscRingError::BudgetExceeded {
            actual_bytes: total_footprint_bytes,
            max_bytes: spec.max_memory_budget_bytes,
        });
    }
    Ok(AlignedRingGeometry {
        aligned_slots,
        index_mask,
        usable_slots,
        cache_line_bytes,
        element_stride_bytes,
        data_region_bytes,
        header_padded_bytes,
        total_footprint_bytes,
        head_cache_line_index: head_line,
        tail_cache_line_index: tail_line,
        buffer_cache_line_index: buffer_line,
        low_watermark_slots,
        high_watermark_slots,
        false_sharing_free: true,
        within_memory_budget: true,
    })
}

pub fn assess_occupancy(
    geometry: &AlignedRingGeometry,
    sample: &OccupancySample,
    role: RingQueueRole,
) -> Result<WatermarkAssessment, SpscRingError> {
    if sample.sample_rate_hz == 0 || sample.block_frames == 0 {
        return Err(SpscRingError::InvalidSampleRateOrBlock {
            reason: "采样率与块帧数必须大于 0".to_string(),
        });
    }
    if geometry.usable_slots == 0 {
        return Err(SpscRingError::InvalidCapacity {
            reason: "可用槽位数必须大于 0".to_string(),
        });
    }
    let clamped = sample.occupied_slots.min(geometry.usable_slots);
    let free_slots = geometry.usable_slots - clamped;
    let pct_usize = clamped.saturating_mul(100) / geometry.usable_slots;
    let occupancy_pct = pct_usize.min(100) as u8;
    let total_frames = (clamped as u64).saturating_mul(u64::from(sample.block_frames));
    let buffered_duration_us =
        total_frames.saturating_mul(1_000_000) / u64::from(sample.sample_rate_hz);
    let (severity, needs_producer_throttle, needs_consumer_boost, diagnostic) =
        if sample.occupied_slots > geometry.usable_slots || sample.dropped_count > 0 {
            (
                WatermarkSeverity::OverflowRisk,
                true,
                true,
                format!(
                    "{} 存在溢出或丢弃风险（占用 {}%，丢弃 {} 次）",
                    role.label_zh(),
                    occupancy_pct,
                    sample.dropped_count
                ),
            )
        } else if clamped >= geometry.high_watermark_slots {
            (
                WatermarkSeverity::HighWatermarkWarning,
                true,
                false,
                format!(
                    "{} 触及高水线告警（占用 {}%，阈值 {} 槽）",
                    role.label_zh(),
                    occupancy_pct,
                    geometry.high_watermark_slots
                ),
            )
        } else if clamped == 0 {
            (
                WatermarkSeverity::StarvationRisk,
                false,
                true,
                format!("{} 当前为空，存在消费者欠载风险", role.label_zh()),
            )
        } else if clamped <= geometry.low_watermark_slots {
            (
                WatermarkSeverity::LowWatermarkWarning,
                false,
                true,
                format!(
                    "{} 低于低水线（占用 {}%，阈值 {} 槽）",
                    role.label_zh(),
                    occupancy_pct,
                    geometry.low_watermark_slots
                ),
            )
        } else {
            (
                WatermarkSeverity::Normal,
                false,
                false,
                format!(
                    "{} 水线处于安全区间（占用 {}%）",
                    role.label_zh(),
                    occupancy_pct
                ),
            )
        };
    Ok(WatermarkAssessment {
        occupancy_pct,
        free_slots,
        buffered_duration_us,
        severity,
        needs_producer_throttle,
        needs_consumer_boost,
        diagnostic,
    })
}

pub fn audit_occupancy_series(
    spec: &RingLayoutSpec,
    geometry: &AlignedRingGeometry,
    samples: &[OccupancySample],
) -> Result<RealtimeBudgetReport, SpscRingError> {
    if samples.is_empty() {
        return Err(SpscRingError::InvalidSampleRateOrBlock {
            reason: "水线审计采样序列不能为空".to_string(),
        });
    }
    let mut peak_pct = 0u8;
    let mut min_pct = 100u8;
    let mut total_dropped = 0u64;
    let mut total_overwritten = 0u64;
    let mut warnings = Vec::new();
    let mut healthy = true;
    for sample in samples {
        let assessment = assess_occupancy(geometry, sample, spec.role)?;
        if assessment.occupancy_pct > peak_pct {
            peak_pct = assessment.occupancy_pct;
        }
        if assessment.occupancy_pct < min_pct {
            min_pct = assessment.occupancy_pct;
        }
        total_dropped = total_dropped.saturating_add(sample.dropped_count);
        total_overwritten = total_overwritten.saturating_add(sample.overwritten_count);
        if assessment.severity != WatermarkSeverity::Normal {
            warnings.push(assessment.diagnostic);
            if assessment.severity == WatermarkSeverity::OverflowRisk
                || assessment.severity == WatermarkSeverity::StarvationRisk
            {
                healthy = false;
            }
        }
    }
    Ok(RealtimeBudgetReport {
        queue_id: spec.queue_id.clone(),
        geometry: geometry.clone(),
        peak_occupancy_pct: peak_pct,
        min_occupancy_pct: min_pct,
        total_dropped,
        total_overwritten,
        warnings,
        healthy,
    })
}

#[derive(Debug, Clone, Default)]
pub struct SpscRingRegistry {
    entries: BTreeMap<String, (RingLayoutSpec, AlignedRingGeometry)>,
    roles_seen: BTreeSet<RingQueueRole>,
}

impl SpscRingRegistry {
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
            roles_seen: BTreeSet::new(),
        }
    }

    pub fn register(&mut self, spec: RingLayoutSpec) -> Result<AlignedRingGeometry, SpscRingError> {
        let geometry = build_aligned_geometry(&spec)?;
        if self.entries.contains_key(&spec.queue_id) {
            return Err(SpscRingError::DuplicateQueue { id: spec.queue_id });
        }
        self.roles_seen.insert(spec.role);
        let id = spec.queue_id.clone();
        self.entries.insert(id, (spec, geometry.clone()));
        Ok(geometry)
    }

    pub fn remove(&mut self, queue_id: &str) -> Result<AlignedRingGeometry, SpscRingError> {
        let (_, geometry) =
            self.entries
                .remove(queue_id)
                .ok_or_else(|| SpscRingError::QueueNotFound {
                    id: queue_id.to_string(),
                })?;
        self.roles_seen = self.entries.values().map(|(s, _)| s.role).collect();
        Ok(geometry)
    }

    pub fn get(&self, queue_id: &str) -> Option<&AlignedRingGeometry> {
        self.entries.get(queue_id).map(|(_, g)| g)
    }

    pub fn total_footprint_bytes(&self) -> usize {
        self.entries.values().fold(0usize, |acc, (_, g)| {
            acc.saturating_add(g.total_footprint_bytes)
        })
    }

    pub fn role_count(&self) -> usize {
        self.roles_seen.len()
    }

    pub fn ids_by_role(&self, role: RingQueueRole) -> Vec<String> {
        self.entries
            .iter()
            .filter(|(_, (s, _))| s.role == role)
            .map(|(id, _)| id.clone())
            .collect()
    }

    pub fn audit_all(&self) -> BTreeMap<String, usize> {
        let mut summary = BTreeMap::new();
        for (id, (_, geometry)) in &self.entries {
            summary.insert(id.clone(), geometry.total_footprint_bytes);
        }
        summary
    }
}

#[cfg(test)]
mod tests;
