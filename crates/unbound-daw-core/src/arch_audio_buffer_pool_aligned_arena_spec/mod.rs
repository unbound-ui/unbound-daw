use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const SIMD_ALIGNMENT_BYTES: usize = 64;
const F32_SAMPLE_BYTES: usize = 4;
const SIMD_F32_LANES: usize = 16;
const BPS_SCALE: u64 = 10_000;

pub fn simd_alignment_bytes() -> usize {
    SIMD_ALIGNMENT_BYTES
}

pub fn simd_f32_lanes() -> usize {
    SIMD_F32_LANES
}

pub fn aligned_channel_cache_lines(frames: u32) -> usize {
    let sample_count = frames as usize;
    if sample_count == 0 {
        0
    } else {
        sample_count.div_ceil(SIMD_F32_LANES)
    }
}

pub fn aligned_channel_stride_samples(frames: u32) -> usize {
    aligned_channel_cache_lines(frames) * SIMD_F32_LANES
}

pub fn aligned_block_bytes(channels: u16, frames: u32) -> usize {
    (channels as usize) * aligned_channel_cache_lines(frames) * SIMD_ALIGNMENT_BYTES
}

#[repr(align(64))]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AlignedCacheLine([f32; 16]);

impl AlignedCacheLine {
    pub fn zeroed() -> Self {
        Self([0.0; 16])
    }

    pub fn lanes(&self) -> &[f32; 16] {
        &self.0
    }

    pub fn lanes_mut(&mut self) -> &mut [f32; 16] {
        &mut self.0
    }

    pub fn address_is_aligned(&self) -> bool {
        ((self as *const Self) as usize).is_multiple_of(SIMD_ALIGNMENT_BYTES)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WatermarkSeverity {
    Normal,
    Warning,
    Critical,
    Exhausted,
}

impl fmt::Display for WatermarkSeverity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::Normal => "正常",
            Self::Warning => "预警",
            Self::Critical => "危急",
            Self::Exhausted => "耗尽",
        };
        write!(f, "{label}")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReleaseOrigin {
    ExplicitRelease,
    EpochResetReclaim,
}

impl fmt::Display for ReleaseOrigin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::ExplicitRelease => "显式归还",
            Self::EpochResetReclaim => "周期结束自动回收",
        };
        write!(f, "{label}")
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArenaPoolError {
    InvalidTierConfig {
        tier_id: u16,
        detail: String,
    },
    DuplicateTierId {
        tier_id: u16,
    },
    EmptyPoolConfig,
    InvalidWatermarkPolicy {
        detail: String,
    },
    InvalidRequestDimensions {
        channels: u16,
        frames: u32,
    },
    NoSuitableTier {
        channels: u16,
        frames: u32,
    },
    PoolExhausted {
        channels: u16,
        frames: u32,
        candidate_tiers: Vec<u16>,
    },
    UnknownTier {
        tier_id: u16,
    },
    InvalidSlotIndex {
        tier_id: u16,
        slot_index: u32,
        capacity: u32,
    },
    DoubleRelease {
        tier_id: u16,
        slot_index: u32,
        generation: u64,
    },
    StaleEpochHandle {
        tier_id: u16,
        slot_index: u32,
        handle_epoch: u64,
        current_epoch: u64,
    },
    StaleGenerationHandle {
        tier_id: u16,
        slot_index: u32,
        handle_generation: u64,
        current_generation: u64,
    },
    HandleMetadataMismatch {
        tier_id: u16,
        slot_index: u32,
    },
    ChannelOutOfBounds {
        channel: u16,
        total_channels: u16,
    },
    FrameOutOfBounds {
        frame: u32,
        total_frames: u32,
    },
    SliceLengthMismatch {
        actual: usize,
        limit: usize,
    },
    CallbackAlreadyActive {
        epoch: u64,
    },
    CallbackNotActive {
        epoch: u64,
    },
}

impl fmt::Display for ArenaPoolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTierConfig { tier_id, detail } => {
                write!(f, "档位 {tier_id} 配置无效：{detail}")
            }
            Self::DuplicateTierId { tier_id } => {
                write!(f, "缓冲池配置中存在重复的档位编号 {tier_id}")
            }
            Self::EmptyPoolConfig => {
                write!(f, "缓冲池至少需要配置一个预分配档位")
            }
            Self::InvalidWatermarkPolicy { detail } => {
                write!(f, "水位告警策略无效：{detail}")
            }
            Self::InvalidRequestDimensions { channels, frames } => {
                write!(
                    f,
                    "借出请求尺寸无效：通道数 {channels} 与采样帧数 {frames} 必须均大于零"
                )
            }
            Self::NoSuitableTier { channels, frames } => {
                write!(
                    f,
                    "无匹配预分配档位可容纳 {channels} 通道 x {frames} 帧音频块"
                )
            }
            Self::PoolExhausted {
                channels,
                frames,
                candidate_tiers,
            } => {
                write!(
                    f,
                    "预分配缓冲池已耗尽：无法满足 {channels} 通道 x {frames} 帧请求，已检查档位 {:?}",
                    candidate_tiers
                )
            }
            Self::UnknownTier { tier_id } => {
                write!(f, "句柄引用了不存在的档位编号 {tier_id}")
            }
            Self::InvalidSlotIndex {
                tier_id,
                slot_index,
                capacity,
            } => {
                write!(
                    f,
                    "档位 {tier_id} 槽位索引 {slot_index} 越界，当前容量上限为 {capacity}"
                )
            }
            Self::DoubleRelease {
                tier_id,
                slot_index,
                generation,
            } => {
                write!(
                    f,
                    "检测到重复释放：档位 {tier_id} 槽位 {slot_index}（代际 {generation}）已显式归还"
                )
            }
            Self::StaleEpochHandle {
                tier_id,
                slot_index,
                handle_epoch,
                current_epoch,
            } => {
                write!(
                    f,
                    "检测到跨周期悬空句柄：档位 {tier_id} 槽位 {slot_index} 属于周期 {handle_epoch}，当前周期为 {current_epoch}"
                )
            }
            Self::StaleGenerationHandle {
                tier_id,
                slot_index,
                handle_generation,
                current_generation,
            } => {
                write!(
                    f,
                    "检测到代际过期悬空句柄：档位 {tier_id} 槽位 {slot_index} 句柄代际 {handle_generation} 与当前代际 {current_generation} 不一致"
                )
            }
            Self::HandleMetadataMismatch {
                tier_id,
                slot_index,
            } => {
                write!(
                    f,
                    "档位 {tier_id} 槽位 {slot_index} 的句柄通道数或帧数与借出登记不符"
                )
            }
            Self::ChannelOutOfBounds {
                channel,
                total_channels,
            } => {
                write!(
                    f,
                    "通道索引 {channel} 越界，当前音频块共 {total_channels} 个通道"
                )
            }
            Self::FrameOutOfBounds {
                frame,
                total_frames,
            } => {
                write!(f, "采样帧索引 {frame} 越界，当前音频块共 {total_frames} 帧")
            }
            Self::SliceLengthMismatch { actual, limit } => {
                write!(
                    f,
                    "切片长度不匹配：传入 {actual} 个采样点，要求恰好为 {limit} 个采样点"
                )
            }
            Self::CallbackAlreadyActive { epoch } => {
                write!(f, "音频回调周期 {epoch} 尚未复位结束，禁止重复开启新周期")
            }
            Self::CallbackNotActive { epoch } => {
                write!(f, "当前周期 {epoch} 未处于音频回调激活状态，无法执行该操作")
            }
        }
    }
}

impl Error for ArenaPoolError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TierSpec {
    pub tier_id: u16,
    pub max_channels: u16,
    pub max_frames: u32,
    pub slot_count: u32,
}

impl TierSpec {
    pub fn validate(&self) -> Result<(), ArenaPoolError> {
        if self.max_channels == 0 {
            return Err(ArenaPoolError::InvalidTierConfig {
                tier_id: self.tier_id,
                detail: String::from("最大通道数必须大于零"),
            });
        }
        if self.max_frames == 0 {
            return Err(ArenaPoolError::InvalidTierConfig {
                tier_id: self.tier_id,
                detail: String::from("最大采样帧数必须大于零"),
            });
        }
        if self.slot_count == 0 {
            return Err(ArenaPoolError::InvalidTierConfig {
                tier_id: self.tier_id,
                detail: String::from("预分配槽位数量必须大于零"),
            });
        }
        let per_channel = aligned_channel_cache_lines(self.max_frames);
        let per_slot = per_channel.checked_mul(self.max_channels as usize);
        let total_lines = match per_slot {
            Some(lines) => lines.checked_mul(self.slot_count as usize),
            None => None,
        };
        let total_bytes = match total_lines {
            Some(lines) => lines.checked_mul(SIMD_ALIGNMENT_BYTES),
            None => None,
        };
        if total_bytes.is_none() {
            return Err(ArenaPoolError::InvalidTierConfig {
                tier_id: self.tier_id,
                detail: String::from("预分配内存字节数发生整数溢出"),
            });
        }
        Ok(())
    }

    pub fn lines_per_channel(&self) -> usize {
        aligned_channel_cache_lines(self.max_frames)
    }

    pub fn lines_per_slot(&self) -> usize {
        self.lines_per_channel() * (self.max_channels as usize)
    }

    pub fn bytes_per_slot(&self) -> usize {
        self.lines_per_slot() * SIMD_ALIGNMENT_BYTES
    }

    pub fn total_bytes(&self) -> usize {
        self.bytes_per_slot() * (self.slot_count as usize)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WatermarkPolicy {
    pub warning_ratio_bps: u16,
    pub critical_ratio_bps: u16,
    pub max_leaked_handles_per_epoch: u32,
    pub max_internal_waste_bps: u16,
    pub max_alert_history: usize,
}

impl WatermarkPolicy {
    pub fn standard_realtime() -> Self {
        Self {
            warning_ratio_bps: 7_500,
            critical_ratio_bps: 9_000,
            max_leaked_handles_per_epoch: 0,
            max_internal_waste_bps: 3_500,
            max_alert_history: 64,
        }
    }

    pub fn validate(&self) -> Result<(), ArenaPoolError> {
        if self.warning_ratio_bps == 0 || (self.warning_ratio_bps as u64) > BPS_SCALE {
            return Err(ArenaPoolError::InvalidWatermarkPolicy {
                detail: String::from("预警水位万分比必须位于 1 到 10000 之间"),
            });
        }
        if self.critical_ratio_bps < self.warning_ratio_bps
            || (self.critical_ratio_bps as u64) > BPS_SCALE
        {
            return Err(ArenaPoolError::InvalidWatermarkPolicy {
                detail: String::from("危急水位万分比必须不低于预警水位且不超过 10000"),
            });
        }
        if (self.max_internal_waste_bps as u64) > BPS_SCALE {
            return Err(ArenaPoolError::InvalidWatermarkPolicy {
                detail: String::from("内部浪费告警阈值万分比不能超过 10000"),
            });
        }
        if self.max_alert_history == 0 {
            return Err(ArenaPoolError::InvalidWatermarkPolicy {
                detail: String::from("告警历史保留条数必须大于零"),
            });
        }
        Ok(())
    }

    pub fn classify_utilization(&self, utilization_bps: u16) -> WatermarkSeverity {
        if (utilization_bps as u64) >= BPS_SCALE {
            WatermarkSeverity::Exhausted
        } else if utilization_bps >= self.critical_ratio_bps {
            WatermarkSeverity::Critical
        } else if utilization_bps >= self.warning_ratio_bps {
            WatermarkSeverity::Warning
        } else {
            WatermarkSeverity::Normal
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArenaPoolConfig {
    pub tiers: Vec<TierSpec>,
    pub watermark: WatermarkPolicy,
    pub zero_on_release: bool,
    pub zero_on_epoch_reset: bool,
    pub enforce_callback_scope: bool,
}

impl ArenaPoolConfig {
    pub fn default_daw_preset() -> Self {
        Self {
            tiers: vec![
                TierSpec {
                    tier_id: 1,
                    max_channels: 2,
                    max_frames: 256,
                    slot_count: 32,
                },
                TierSpec {
                    tier_id: 2,
                    max_channels: 2,
                    max_frames: 1024,
                    slot_count: 16,
                },
                TierSpec {
                    tier_id: 3,
                    max_channels: 8,
                    max_frames: 1024,
                    slot_count: 8,
                },
            ],
            watermark: WatermarkPolicy::standard_realtime(),
            zero_on_release: true,
            zero_on_epoch_reset: true,
            enforce_callback_scope: true,
        }
    }

    pub fn validate(&self) -> Result<(), ArenaPoolError> {
        if self.tiers.is_empty() {
            return Err(ArenaPoolError::EmptyPoolConfig);
        }
        self.watermark.validate()?;
        let mut seen = BTreeSet::new();
        for tier in &self.tiers {
            tier.validate()?;
            if !seen.insert(tier.tier_id) {
                return Err(ArenaPoolError::DuplicateTierId {
                    tier_id: tier.tier_id,
                });
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct BufferHandle {
    tier_id: u16,
    slot_index: u32,
    generation: u64,
    epoch: u64,
    channels: u16,
    frames: u32,
}

impl BufferHandle {
    pub fn tier_id(&self) -> u16 {
        self.tier_id
    }

    pub fn slot_index(&self) -> u32 {
        self.slot_index
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn epoch(&self) -> u64 {
        self.epoch
    }

    pub fn channels(&self) -> u16 {
        self.channels
    }

    pub fn frames(&self) -> u32 {
        self.frames
    }

    pub fn aligned_channel_stride(&self) -> usize {
        aligned_channel_stride_samples(self.frames)
    }

    pub fn aligned_block_bytes(&self) -> usize {
        aligned_block_bytes(self.channels, self.frames)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WatermarkAlert {
    pub epoch: u64,
    pub tier_id: Option<u16>,
    pub severity: WatermarkSeverity,
    pub utilization_bps: u16,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReclaimedLeakRecord {
    pub tier_id: u16,
    pub slot_index: u32,
    pub invalidated_generation: u64,
    pub tag: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EpochResetReport {
    pub ended_epoch: u64,
    pub next_epoch: u64,
    pub reclaimed_count: u32,
    pub reclaimed_records: Vec<ReclaimedLeakRecord>,
    pub peak_utilization_bps_in_epoch: u16,
    pub internal_waste_bps_in_epoch: u16,
    pub post_reset_fragmentation_bps: u16,
    pub watermark_severity: WatermarkSeverity,
    pub summary: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TierTelemetry {
    pub tier_id: u16,
    pub capacity_slots: u32,
    pub active_slots: u32,
    pub current_epoch_peak_slots: u32,
    pub lifetime_peak_slots: u32,
    pub current_utilization_bps: u16,
    pub lifetime_peak_utilization_bps: u16,
    pub total_borrows: u64,
    pub total_releases: u64,
    pub total_epoch_reclaims: u64,
    pub double_release_rejections: u64,
    pub stale_handle_rejections: u64,
    pub exhaustion_events: u64,
    pub total_allocated_bytes: usize,
    pub active_payload_bytes: usize,
    pub active_padding_bytes: usize,
    pub free_slot_fragmentation_bps: u16,
    pub highest_severity: WatermarkSeverity,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PoolTelemetrySnapshot {
    pub current_epoch: u64,
    pub in_callback: bool,
    pub total_allocated_bytes: usize,
    pub total_capacity_slots: u32,
    pub total_active_slots: u32,
    pub total_lifetime_peak_slots: u32,
    pub global_utilization_bps: u16,
    pub global_peak_utilization_bps: u16,
    pub global_internal_waste_bps: u16,
    pub global_external_fragmentation_bps: u16,
    pub highest_severity: WatermarkSeverity,
    pub tiers: BTreeMap<u16, TierTelemetry>,
    pub alerts: Vec<WatermarkAlert>,
}

impl PoolTelemetrySnapshot {
    pub fn format_diagnostic_report(&self) -> String {
        let callback_state = if self.in_callback {
            "回调进行中"
        } else {
            "空闲待命"
        };
        let mut lines = Vec::new();
        lines.push(format!(
            "音频对齐缓冲池遥测报告 | 周期={} | 状态={} | 预分配={}字节 | 活跃槽位={}/{} | 峰值水位={}.{:02}% | 告警级别={}",
            self.current_epoch,
            callback_state,
            self.total_allocated_bytes,
            self.total_active_slots,
            self.total_capacity_slots,
            self.global_peak_utilization_bps / 100,
            self.global_peak_utilization_bps % 100,
            self.highest_severity
        ));
        lines.push(format!(
            "防碎片指标 | 内部对齐浪费={}.{:02}% | 槽位离散碎片={}.{:02}% | 累计告警={}条",
            self.global_internal_waste_bps / 100,
            self.global_internal_waste_bps % 100,
            self.global_external_fragmentation_bps / 100,
            self.global_external_fragmentation_bps % 100,
            self.alerts.len()
        ));
        for tier in self.tiers.values() {
            lines.push(format!(
                "档位#{} | 活跃={}/{} | 历史峰值={} | 借出={} | 归还={} | 周期回收={} | 重复释放拦截={} | 悬空拦截={} | 耗尽={}",
                tier.tier_id,
                tier.active_slots,
                tier.capacity_slots,
                tier.lifetime_peak_slots,
                tier.total_borrows,
                tier.total_releases,
                tier.total_epoch_reclaims,
                tier.double_release_rejections,
                tier.stale_handle_rejections,
                tier.exhaustion_events
            ));
        }
        lines.join("\n")
    }
}

#[derive(Debug)]
pub struct AlignedChannelRef<'a> {
    lines: &'a [AlignedCacheLine],
    frames: u32,
}

impl<'a> AlignedChannelRef<'a> {
    pub fn frames(&self) -> u32 {
        self.frames
    }

    pub fn stride_samples(&self) -> usize {
        self.lines.len() * SIMD_F32_LANES
    }

    pub fn cache_lines(&self) -> usize {
        self.lines.len()
    }

    pub fn base_address(&self) -> usize {
        self.lines.as_ptr() as usize
    }

    pub fn is_simd_64b_aligned(&self) -> bool {
        self.base_address().is_multiple_of(SIMD_ALIGNMENT_BYTES)
    }

    pub fn sample(&self, frame: u32) -> Result<f32, ArenaPoolError> {
        if frame >= self.frames {
            return Err(ArenaPoolError::FrameOutOfBounds {
                frame,
                total_frames: self.frames,
            });
        }
        let idx = frame as usize;
        let line_idx = idx / SIMD_F32_LANES;
        let lane_idx = idx % SIMD_F32_LANES;
        Ok(self.lines[line_idx].lanes()[lane_idx])
    }

    pub fn lane_block(&self, block_index: usize) -> Option<&[f32; 16]> {
        self.lines.get(block_index).map(AlignedCacheLine::lanes)
    }

    pub fn copy_to_slice(&self, dst: &mut [f32]) -> Result<(), ArenaPoolError> {
        let limit = self.frames as usize;
        if dst.len() != limit {
            return Err(ArenaPoolError::SliceLengthMismatch {
                actual: dst.len(),
                limit,
            });
        }
        let mut written = 0usize;
        for line in self.lines {
            let remaining = limit - written;
            if remaining == 0 {
                break;
            }
            let take = remaining.min(SIMD_F32_LANES);
            dst[written..written + take].copy_from_slice(&line.lanes()[..take]);
            written += take;
        }
        Ok(())
    }
}

#[derive(Debug)]
pub struct AlignedChannelMut<'a> {
    lines: &'a mut [AlignedCacheLine],
    frames: u32,
}

impl<'a> AlignedChannelMut<'a> {
    pub fn frames(&self) -> u32 {
        self.frames
    }

    pub fn stride_samples(&self) -> usize {
        self.lines.len() * SIMD_F32_LANES
    }

    pub fn cache_lines(&self) -> usize {
        self.lines.len()
    }

    pub fn base_address(&self) -> usize {
        self.lines.as_ptr() as usize
    }

    pub fn is_simd_64b_aligned(&self) -> bool {
        self.base_address().is_multiple_of(SIMD_ALIGNMENT_BYTES)
    }

    pub fn sample(&self, frame: u32) -> Result<f32, ArenaPoolError> {
        if frame >= self.frames {
            return Err(ArenaPoolError::FrameOutOfBounds {
                frame,
                total_frames: self.frames,
            });
        }
        let idx = frame as usize;
        let line_idx = idx / SIMD_F32_LANES;
        let lane_idx = idx % SIMD_F32_LANES;
        Ok(self.lines[line_idx].lanes()[lane_idx])
    }

    pub fn set_sample(&mut self, frame: u32, value: f32) -> Result<(), ArenaPoolError> {
        if frame >= self.frames {
            return Err(ArenaPoolError::FrameOutOfBounds {
                frame,
                total_frames: self.frames,
            });
        }
        let idx = frame as usize;
        let line_idx = idx / SIMD_F32_LANES;
        let lane_idx = idx % SIMD_F32_LANES;
        self.lines[line_idx].lanes_mut()[lane_idx] = value;
        Ok(())
    }

    pub fn lane_block_mut(&mut self, block_index: usize) -> Option<&mut [f32; 16]> {
        self.lines
            .get_mut(block_index)
            .map(AlignedCacheLine::lanes_mut)
    }

    pub fn copy_from_slice(&mut self, src: &[f32]) -> Result<(), ArenaPoolError> {
        let limit = self.frames as usize;
        if src.len() != limit {
            return Err(ArenaPoolError::SliceLengthMismatch {
                actual: src.len(),
                limit,
            });
        }
        let mut copied = 0usize;
        for line in self.lines.iter_mut() {
            let remaining = limit - copied;
            if remaining == 0 {
                *line = AlignedCacheLine::zeroed();
                continue;
            }
            let take = remaining.min(SIMD_F32_LANES);
            let lanes = line.lanes_mut();
            lanes[..take].copy_from_slice(&src[copied..copied + take]);
            for pad in &mut lanes[take..] {
                *pad = 0.0;
            }
            copied += take;
        }
        Ok(())
    }

    pub fn clear_padding(&mut self) {
        let used_samples = self.frames as usize;
        let full_lines = used_samples / SIMD_F32_LANES;
        let tail = used_samples % SIMD_F32_LANES;
        if tail > 0 && full_lines < self.lines.len() {
            let lanes = self.lines[full_lines].lanes_mut();
            for pad in &mut lanes[tail..] {
                *pad = 0.0;
            }
            for line in &mut self.lines[full_lines + 1..] {
                *line = AlignedCacheLine::zeroed();
            }
        } else if full_lines < self.lines.len() {
            for line in &mut self.lines[full_lines..] {
                *line = AlignedCacheLine::zeroed();
            }
        }
    }

    pub fn clear_all(&mut self) {
        for line in self.lines.iter_mut() {
            *line = AlignedCacheLine::zeroed();
        }
    }
}

#[derive(Clone, Debug)]
struct ActiveLease {
    epoch: u64,
    channels: u16,
    frames: u32,
    tag: String,
}

#[derive(Clone, Debug)]
struct SlotMeta {
    generation: u64,
    active: Option<ActiveLease>,
    last_release_origin: Option<ReleaseOrigin>,
    last_released_generation: Option<u64>,
    last_released_epoch: Option<u64>,
}

struct ArenaTier {
    spec: TierSpec,
    lines_per_channel: usize,
    lines_per_slot: usize,
    storage: Vec<AlignedCacheLine>,
    slots: Vec<SlotMeta>,
    free_stack: Vec<u32>,
    active_slots: u32,
    current_epoch_peak_slots: u32,
    lifetime_peak_slots: u32,
    total_borrows: u64,
    total_releases: u64,
    total_epoch_reclaims: u64,
    double_release_rejections: u64,
    stale_handle_rejections: u64,
    exhaustion_events: u64,
    highest_severity: WatermarkSeverity,
}

impl ArenaTier {
    fn new(spec: TierSpec) -> Self {
        let lines_per_channel = spec.lines_per_channel();
        let lines_per_slot = spec.lines_per_slot();
        let total_lines = lines_per_slot * (spec.slot_count as usize);
        let storage = vec![AlignedCacheLine::zeroed(); total_lines];
        let mut slots = Vec::with_capacity(spec.slot_count as usize);
        let mut free_stack = Vec::with_capacity(spec.slot_count as usize);
        for index in 0..spec.slot_count {
            slots.push(SlotMeta {
                generation: 1,
                active: None,
                last_release_origin: None,
                last_released_generation: None,
                last_released_epoch: None,
            });
            free_stack.push(spec.slot_count - 1 - index);
        }
        Self {
            spec,
            lines_per_channel,
            lines_per_slot,
            storage,
            slots,
            free_stack,
            active_slots: 0,
            current_epoch_peak_slots: 0,
            lifetime_peak_slots: 0,
            total_borrows: 0,
            total_releases: 0,
            total_epoch_reclaims: 0,
            double_release_rejections: 0,
            stale_handle_rejections: 0,
            exhaustion_events: 0,
            highest_severity: WatermarkSeverity::Normal,
        }
    }

    fn fits(&self, channels: u16, frames: u32) -> bool {
        channels <= self.spec.max_channels && frames <= self.spec.max_frames
    }

    fn slot_line_range(&self, slot_index: u32) -> (usize, usize) {
        let start = (slot_index as usize) * self.lines_per_slot;
        (start, start + self.lines_per_slot)
    }

    fn channel_line_range(&self, slot_index: u32, channel: u16) -> (usize, usize) {
        let slot_start = (slot_index as usize) * self.lines_per_slot;
        let ch_start = slot_start + (channel as usize) * self.lines_per_channel;
        (ch_start, ch_start + self.lines_per_channel)
    }

    fn zero_slot(&mut self, slot_index: u32) {
        let (start, end) = self.slot_line_range(slot_index);
        for line in &mut self.storage[start..end] {
            *line = AlignedCacheLine::zeroed();
        }
    }

    fn utilization_bps(&self, count: u32) -> u16 {
        ratio_bps(count as u64, self.spec.slot_count as u64)
    }

    fn free_slot_fragmentation_bps(&self) -> u16 {
        let free_count = self.spec.slot_count.saturating_sub(self.active_slots);
        if free_count <= 1 {
            return 0;
        }
        let mut best_run = 0u32;
        let mut current_run = 0u32;
        for meta in &self.slots {
            if meta.active.is_none() {
                current_run += 1;
                if current_run > best_run {
                    best_run = current_run;
                }
            } else {
                current_run = 0;
            }
        }
        let scattered = free_count.saturating_sub(best_run);
        ratio_bps(scattered as u64, free_count as u64)
    }

    fn active_payload_and_padding_bytes(&self) -> (usize, usize) {
        let mut payload = 0usize;
        let mut padding = 0usize;
        let slot_bytes = self.spec.bytes_per_slot();
        for meta in &self.slots {
            if let Some(lease) = &meta.active {
                let raw = (lease.channels as usize) * (lease.frames as usize) * F32_SAMPLE_BYTES;
                payload += raw;
                padding += slot_bytes.saturating_sub(raw);
            }
        }
        (payload, padding)
    }

    fn verify_alignment(&self) -> bool {
        if !(self.storage.as_ptr() as usize).is_multiple_of(SIMD_ALIGNMENT_BYTES) {
            return false;
        }
        for slot_index in 0..self.spec.slot_count {
            for ch in 0..self.spec.max_channels {
                let (start, _) = self.channel_line_range(slot_index, ch);
                if !self.storage[start].address_is_aligned() {
                    return false;
                }
            }
        }
        true
    }

    fn validate_active_handle(
        &self,
        handle: BufferHandle,
        current_epoch: u64,
    ) -> Result<&ActiveLease, ArenaPoolError> {
        let slot_idx = handle.slot_index as usize;
        let Some(meta) = self.slots.get(slot_idx) else {
            return Err(ArenaPoolError::InvalidSlotIndex {
                tier_id: handle.tier_id,
                slot_index: handle.slot_index,
                capacity: self.spec.slot_count,
            });
        };
        if let Some(lease) = &meta.active {
            if handle.generation != meta.generation {
                if handle.epoch != current_epoch {
                    return Err(ArenaPoolError::StaleEpochHandle {
                        tier_id: handle.tier_id,
                        slot_index: handle.slot_index,
                        handle_epoch: handle.epoch,
                        current_epoch,
                    });
                }
                return Err(ArenaPoolError::StaleGenerationHandle {
                    tier_id: handle.tier_id,
                    slot_index: handle.slot_index,
                    handle_generation: handle.generation,
                    current_generation: meta.generation,
                });
            }
            if handle.epoch != lease.epoch {
                return Err(ArenaPoolError::StaleEpochHandle {
                    tier_id: handle.tier_id,
                    slot_index: handle.slot_index,
                    handle_epoch: handle.epoch,
                    current_epoch,
                });
            }
            if handle.channels != lease.channels || handle.frames != lease.frames {
                return Err(ArenaPoolError::HandleMetadataMismatch {
                    tier_id: handle.tier_id,
                    slot_index: handle.slot_index,
                });
            }
            return Ok(lease);
        }

        if meta.last_release_origin == Some(ReleaseOrigin::ExplicitRelease)
            && meta.last_released_generation == Some(handle.generation)
            && meta.last_released_epoch == Some(handle.epoch)
        {
            return Err(ArenaPoolError::DoubleRelease {
                tier_id: handle.tier_id,
                slot_index: handle.slot_index,
                generation: handle.generation,
            });
        }

        if handle.epoch != current_epoch {
            return Err(ArenaPoolError::StaleEpochHandle {
                tier_id: handle.tier_id,
                slot_index: handle.slot_index,
                handle_epoch: handle.epoch,
                current_epoch,
            });
        }

        Err(ArenaPoolError::StaleGenerationHandle {
            tier_id: handle.tier_id,
            slot_index: handle.slot_index,
            handle_generation: handle.generation,
            current_generation: meta.generation,
        })
    }

    fn telemetry(&self) -> TierTelemetry {
        let (active_payload_bytes, active_padding_bytes) = self.active_payload_and_padding_bytes();
        TierTelemetry {
            tier_id: self.spec.tier_id,
            capacity_slots: self.spec.slot_count,
            active_slots: self.active_slots,
            current_epoch_peak_slots: self.current_epoch_peak_slots,
            lifetime_peak_slots: self.lifetime_peak_slots,
            current_utilization_bps: self.utilization_bps(self.active_slots),
            lifetime_peak_utilization_bps: self.utilization_bps(self.lifetime_peak_slots),
            total_borrows: self.total_borrows,
            total_releases: self.total_releases,
            total_epoch_reclaims: self.total_epoch_reclaims,
            double_release_rejections: self.double_release_rejections,
            stale_handle_rejections: self.stale_handle_rejections,
            exhaustion_events: self.exhaustion_events,
            total_allocated_bytes: self.spec.total_bytes(),
            active_payload_bytes,
            active_padding_bytes,
            free_slot_fragmentation_bps: self.free_slot_fragmentation_bps(),
            highest_severity: self.highest_severity,
        }
    }
}

pub struct AlignedAudioBufferArena {
    config: ArenaPoolConfig,
    tiers: BTreeMap<u16, ArenaTier>,
    tier_lookup_order: Vec<u16>,
    current_epoch: u64,
    in_callback: bool,
    total_capacity_slots: u32,
    total_active_slots: u32,
    current_epoch_peak_slots: u32,
    lifetime_peak_slots: u32,
    current_epoch_peak_waste_bps: u16,
    highest_severity: WatermarkSeverity,
    alerts: Vec<WatermarkAlert>,
}

impl AlignedAudioBufferArena {
    pub fn new(config: ArenaPoolConfig) -> Result<Self, ArenaPoolError> {
        config.validate()?;
        let mut tiers = BTreeMap::new();
        let mut order_entries = Vec::with_capacity(config.tiers.len());
        let mut total_capacity_slots = 0u32;

        for spec in &config.tiers {
            total_capacity_slots = total_capacity_slots.saturating_add(spec.slot_count);
            order_entries.push((
                spec.bytes_per_slot(),
                spec.max_channels,
                spec.max_frames,
                spec.tier_id,
            ));
            tiers.insert(spec.tier_id, ArenaTier::new(spec.clone()));
        }
        order_entries.sort();
        let tier_lookup_order = order_entries
            .into_iter()
            .map(|(_, _, _, tier_id)| tier_id)
            .collect();

        Ok(Self {
            config,
            tiers,
            tier_lookup_order,
            current_epoch: 1,
            in_callback: false,
            total_capacity_slots,
            total_active_slots: 0,
            current_epoch_peak_slots: 0,
            lifetime_peak_slots: 0,
            current_epoch_peak_waste_bps: 0,
            highest_severity: WatermarkSeverity::Normal,
            alerts: Vec::new(),
        })
    }

    pub fn current_epoch(&self) -> u64 {
        self.current_epoch
    }

    pub fn is_in_callback(&self) -> bool {
        self.in_callback
    }

    pub fn total_allocated_bytes(&self) -> usize {
        self.tiers
            .values()
            .map(|tier| tier.spec.total_bytes())
            .sum()
    }

    pub fn begin_callback_epoch(&mut self) -> Result<u64, ArenaPoolError> {
        if self.in_callback {
            return Err(ArenaPoolError::CallbackAlreadyActive {
                epoch: self.current_epoch,
            });
        }
        self.in_callback = true;
        self.current_epoch_peak_slots = self.total_active_slots;
        self.current_epoch_peak_waste_bps = 0;
        for tier in self.tiers.values_mut() {
            tier.current_epoch_peak_slots = tier.active_slots;
        }
        Ok(self.current_epoch)
    }

    pub fn borrow(
        &mut self,
        channels: u16,
        frames: u32,
        tag: &str,
    ) -> Result<BufferHandle, ArenaPoolError> {
        if self.config.enforce_callback_scope && !self.in_callback {
            return Err(ArenaPoolError::CallbackNotActive {
                epoch: self.current_epoch,
            });
        }
        if channels == 0 || frames == 0 {
            return Err(ArenaPoolError::InvalidRequestDimensions { channels, frames });
        }

        let mut candidate_tiers = Vec::new();
        for &tier_id in &self.tier_lookup_order {
            if let Some(tier) = self.tiers.get(&tier_id)
                && tier.fits(channels, frames)
            {
                candidate_tiers.push(tier_id);
            }
        }
        if candidate_tiers.is_empty() {
            return Err(ArenaPoolError::NoSuitableTier { channels, frames });
        }

        let mut chosen_tier_id = None;
        for &tier_id in &candidate_tiers {
            if let Some(tier) = self.tiers.get(&tier_id)
                && !tier.free_stack.is_empty()
            {
                chosen_tier_id = Some(tier_id);
                break;
            }
        }

        let Some(selected_id) = chosen_tier_id else {
            for &tier_id in &candidate_tiers {
                if let Some(tier) = self.tiers.get_mut(&tier_id) {
                    tier.exhaustion_events += 1;
                    tier.highest_severity = WatermarkSeverity::Exhausted;
                }
            }
            self.highest_severity = WatermarkSeverity::Exhausted;
            self.push_alert(WatermarkAlert {
                epoch: self.current_epoch,
                tier_id: candidate_tiers.first().copied(),
                severity: WatermarkSeverity::Exhausted,
                utilization_bps: BPS_SCALE as u16,
                message: format!(
                    "音频回调周期 {} 发生缓冲池耗尽：请求 {} 通道 x {} 帧（标签：{}）",
                    self.current_epoch, channels, frames, tag
                ),
            });
            return Err(ArenaPoolError::PoolExhausted {
                channels,
                frames,
                candidate_tiers,
            });
        };

        let (handle, tier_util_bps, tier_severity) = {
            let Some(tier) = self.tiers.get_mut(&selected_id) else {
                return Err(ArenaPoolError::UnknownTier {
                    tier_id: selected_id,
                });
            };
            let Some(slot_index) = tier.free_stack.pop() else {
                return Err(ArenaPoolError::PoolExhausted {
                    channels,
                    frames,
                    candidate_tiers,
                });
            };
            let meta = &mut tier.slots[slot_index as usize];
            let generation = meta.generation;
            meta.active = Some(ActiveLease {
                epoch: self.current_epoch,
                channels,
                frames,
                tag: String::from(tag),
            });
            tier.active_slots += 1;
            tier.total_borrows += 1;
            if tier.active_slots > tier.current_epoch_peak_slots {
                tier.current_epoch_peak_slots = tier.active_slots;
            }
            if tier.active_slots > tier.lifetime_peak_slots {
                tier.lifetime_peak_slots = tier.active_slots;
            }
            let util_bps = tier.utilization_bps(tier.active_slots);
            let severity = self.config.watermark.classify_utilization(util_bps);
            if severity > tier.highest_severity {
                tier.highest_severity = severity;
            }
            let handle = BufferHandle {
                tier_id: selected_id,
                slot_index,
                generation,
                epoch: self.current_epoch,
                channels,
                frames,
            };
            (handle, util_bps, severity)
        };

        self.total_active_slots += 1;
        if self.total_active_slots > self.current_epoch_peak_slots {
            self.current_epoch_peak_slots = self.total_active_slots;
        }
        if self.total_active_slots > self.lifetime_peak_slots {
            self.lifetime_peak_slots = self.total_active_slots;
        }

        let global_util_bps = ratio_bps(
            self.total_active_slots as u64,
            self.total_capacity_slots as u64,
        );
        let global_severity = self.config.watermark.classify_utilization(global_util_bps);
        let combined_severity = tier_severity.max(global_severity);
        if combined_severity > self.highest_severity {
            self.highest_severity = combined_severity;
        }

        if tier_severity >= WatermarkSeverity::Warning {
            self.push_alert(WatermarkAlert {
                epoch: self.current_epoch,
                tier_id: Some(selected_id),
                severity: tier_severity,
                utilization_bps: tier_util_bps,
                message: format!(
                    "档位 {} 水位达到{}阈值：{}.{:02}%（标签：{}）",
                    selected_id,
                    tier_severity,
                    tier_util_bps / 100,
                    tier_util_bps % 100,
                    tag
                ),
            });
        }

        let current_waste_bps = self.compute_global_internal_waste_bps();
        if current_waste_bps > self.current_epoch_peak_waste_bps {
            self.current_epoch_peak_waste_bps = current_waste_bps;
        }
        if current_waste_bps > self.config.watermark.max_internal_waste_bps {
            self.push_alert(WatermarkAlert {
                epoch: self.current_epoch,
                tier_id: Some(selected_id),
                severity: WatermarkSeverity::Warning,
                utilization_bps: current_waste_bps,
                message: format!(
                    "内部对齐与档位冗余占比偏高：{}.{:02}%，超过阈值 {}.{:02}%",
                    current_waste_bps / 100,
                    current_waste_bps % 100,
                    self.config.watermark.max_internal_waste_bps / 100,
                    self.config.watermark.max_internal_waste_bps % 100
                ),
            });
        }

        Ok(handle)
    }

    pub fn release(&mut self, handle: BufferHandle) -> Result<(), ArenaPoolError> {
        let current_epoch = self.current_epoch;
        let zero_on_release = self.config.zero_on_release;
        let Some(tier) = self.tiers.get_mut(&handle.tier_id) else {
            return Err(ArenaPoolError::UnknownTier {
                tier_id: handle.tier_id,
            });
        };

        if let Err(err) = tier.validate_active_handle(handle, current_epoch) {
            match &err {
                ArenaPoolError::DoubleRelease { .. } => {
                    tier.double_release_rejections += 1;
                }
                ArenaPoolError::StaleEpochHandle { .. }
                | ArenaPoolError::StaleGenerationHandle { .. } => {
                    tier.stale_handle_rejections += 1;
                }
                _ => {}
            }
            return Err(err);
        }

        if zero_on_release {
            tier.zero_slot(handle.slot_index);
        }
        let meta = &mut tier.slots[handle.slot_index as usize];
        meta.active = None;
        meta.last_release_origin = Some(ReleaseOrigin::ExplicitRelease);
        meta.last_released_generation = Some(meta.generation);
        meta.last_released_epoch = Some(handle.epoch);
        meta.generation = meta.generation.saturating_add(1);
        tier.free_stack.push(handle.slot_index);
        tier.active_slots = tier.active_slots.saturating_sub(1);
        tier.total_releases += 1;
        self.total_active_slots = self.total_active_slots.saturating_sub(1);
        Ok(())
    }

    pub fn channel_ref(
        &self,
        handle: BufferHandle,
        channel: u16,
    ) -> Result<AlignedChannelRef<'_>, ArenaPoolError> {
        let Some(tier) = self.tiers.get(&handle.tier_id) else {
            return Err(ArenaPoolError::UnknownTier {
                tier_id: handle.tier_id,
            });
        };
        let lease = tier.validate_active_handle(handle, self.current_epoch)?;
        if channel >= lease.channels {
            return Err(ArenaPoolError::ChannelOutOfBounds {
                channel,
                total_channels: lease.channels,
            });
        }
        let (start, end) = tier.channel_line_range(handle.slot_index, channel);
        Ok(AlignedChannelRef {
            lines: &tier.storage[start..end],
            frames: lease.frames,
        })
    }

    pub fn channel_mut(
        &mut self,
        handle: BufferHandle,
        channel: u16,
    ) -> Result<AlignedChannelMut<'_>, ArenaPoolError> {
        let current_epoch = self.current_epoch;
        let Some(tier) = self.tiers.get_mut(&handle.tier_id) else {
            return Err(ArenaPoolError::UnknownTier {
                tier_id: handle.tier_id,
            });
        };
        let (lease_channels, lease_frames) = {
            let lease = tier.validate_active_handle(handle, current_epoch)?;
            (lease.channels, lease.frames)
        };
        if channel >= lease_channels {
            return Err(ArenaPoolError::ChannelOutOfBounds {
                channel,
                total_channels: lease_channels,
            });
        }
        let (start, end) = tier.channel_line_range(handle.slot_index, channel);
        Ok(AlignedChannelMut {
            lines: &mut tier.storage[start..end],
            frames: lease_frames,
        })
    }

    pub fn end_callback_epoch_reset(&mut self) -> Result<EpochResetReport, ArenaPoolError> {
        if self.config.enforce_callback_scope && !self.in_callback {
            return Err(ArenaPoolError::CallbackNotActive {
                epoch: self.current_epoch,
            });
        }

        let ended_epoch = self.current_epoch;
        let zero_on_reset = self.config.zero_on_epoch_reset;
        let mut reclaimed_records = Vec::new();
        let mut reclaimed_count = 0u32;

        for tier in self.tiers.values_mut() {
            let tier_id = tier.spec.tier_id;
            let slot_count = tier.spec.slot_count;
            let mut slots_to_zero = Vec::new();
            for slot_index in 0..slot_count {
                let meta = &mut tier.slots[slot_index as usize];
                if let Some(lease) = meta.active.take() {
                    let invalidated_generation = meta.generation;
                    meta.last_release_origin = Some(ReleaseOrigin::EpochResetReclaim);
                    meta.last_released_generation = Some(invalidated_generation);
                    meta.last_released_epoch = Some(ended_epoch);
                    meta.generation = meta.generation.saturating_add(1);
                    tier.total_epoch_reclaims += 1;
                    reclaimed_count += 1;
                    reclaimed_records.push(ReclaimedLeakRecord {
                        tier_id,
                        slot_index,
                        invalidated_generation,
                        tag: lease.tag,
                    });
                    if zero_on_reset {
                        slots_to_zero.push(slot_index);
                    }
                }
            }
            for slot_index in slots_to_zero {
                tier.zero_slot(slot_index);
            }
            tier.active_slots = 0;
            tier.free_stack.clear();
            for idx in 0..slot_count {
                tier.free_stack.push(slot_count - 1 - idx);
            }
        }

        self.total_active_slots = 0;
        let peak_utilization_bps_in_epoch = ratio_bps(
            self.current_epoch_peak_slots as u64,
            self.total_capacity_slots as u64,
        );
        let watermark_severity = self
            .config
            .watermark
            .classify_utilization(peak_utilization_bps_in_epoch);
        if watermark_severity > self.highest_severity {
            self.highest_severity = watermark_severity;
        }

        if reclaimed_count > self.config.watermark.max_leaked_handles_per_epoch {
            self.push_alert(WatermarkAlert {
                epoch: ended_epoch,
                tier_id: None,
                severity: WatermarkSeverity::Warning,
                utilization_bps: peak_utilization_bps_in_epoch,
                message: format!(
                    "音频回调周期 {ended_epoch} 结束时自动回收了 {reclaimed_count} 个未显式归还的句柄"
                ),
            });
        }

        let post_reset_fragmentation_bps = self.compute_global_external_fragmentation_bps();
        let next_epoch = ended_epoch.saturating_add(1);
        self.current_epoch = next_epoch;
        self.in_callback = false;

        let summary = format!(
            "周期 {ended_epoch} 复位完成 -> 下一周期 {next_epoch} | 自动回收未归还句柄={reclaimed_count} | 周期峰值水位={}.{:02}% | 复位后碎片={}.{:02}%",
            peak_utilization_bps_in_epoch / 100,
            peak_utilization_bps_in_epoch % 100,
            post_reset_fragmentation_bps / 100,
            post_reset_fragmentation_bps % 100
        );

        Ok(EpochResetReport {
            ended_epoch,
            next_epoch,
            reclaimed_count,
            reclaimed_records,
            peak_utilization_bps_in_epoch,
            internal_waste_bps_in_epoch: self.current_epoch_peak_waste_bps,
            post_reset_fragmentation_bps,
            watermark_severity,
            summary,
        })
    }

    pub fn verify_all_slots_64b_aligned(&self) -> bool {
        self.tiers.values().all(ArenaTier::verify_alignment)
    }

    pub fn telemetry_snapshot(&self) -> PoolTelemetrySnapshot {
        let mut tiers_map = BTreeMap::new();
        for (&tier_id, tier) in &self.tiers {
            tiers_map.insert(tier_id, tier.telemetry());
        }
        let global_utilization_bps = ratio_bps(
            self.total_active_slots as u64,
            self.total_capacity_slots as u64,
        );
        let global_peak_utilization_bps = ratio_bps(
            self.lifetime_peak_slots as u64,
            self.total_capacity_slots as u64,
        );
        PoolTelemetrySnapshot {
            current_epoch: self.current_epoch,
            in_callback: self.in_callback,
            total_allocated_bytes: self.total_allocated_bytes(),
            total_capacity_slots: self.total_capacity_slots,
            total_active_slots: self.total_active_slots,
            total_lifetime_peak_slots: self.lifetime_peak_slots,
            global_utilization_bps,
            global_peak_utilization_bps,
            global_internal_waste_bps: self.compute_global_internal_waste_bps(),
            global_external_fragmentation_bps: self.compute_global_external_fragmentation_bps(),
            highest_severity: self.highest_severity,
            tiers: tiers_map,
            alerts: self.alerts.clone(),
        }
    }

    fn compute_global_internal_waste_bps(&self) -> u16 {
        let mut payload = 0u64;
        let mut padding = 0u64;
        for tier in self.tiers.values() {
            let (tier_payload, tier_padding) = tier.active_payload_and_padding_bytes();
            payload += tier_payload as u64;
            padding += tier_padding as u64;
        }
        let total = payload + padding;
        if total == 0 {
            0
        } else {
            ratio_bps(padding, total)
        }
    }

    fn compute_global_external_fragmentation_bps(&self) -> u16 {
        let mut weighted_sum = 0u64;
        let mut total_free = 0u64;
        for tier in self.tiers.values() {
            let free = tier.spec.slot_count.saturating_sub(tier.active_slots) as u64;
            if free > 0 {
                weighted_sum += (tier.free_slot_fragmentation_bps() as u64) * free;
                total_free += free;
            }
        }
        if total_free == 0 {
            0
        } else {
            (weighted_sum / total_free) as u16
        }
    }

    fn push_alert(&mut self, alert: WatermarkAlert) {
        if self.alerts.len() >= self.config.watermark.max_alert_history {
            self.alerts.remove(0);
        }
        self.alerts.push(alert);
    }
}

fn ratio_bps(numerator: u64, denominator: u64) -> u16 {
    if denominator == 0 {
        return 0;
    }
    let scaled = numerator.saturating_mul(BPS_SCALE) / denominator;
    if scaled > BPS_SCALE {
        BPS_SCALE as u16
    } else {
        scaled as u16
    }
}

#[cfg(test)]
mod tests;
