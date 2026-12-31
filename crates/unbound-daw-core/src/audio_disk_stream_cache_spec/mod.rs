use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const MIN_SAMPLE_RATE_HZ: u32 = 44_100;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_CHANNELS: u16 = 1;
const MAX_CHANNELS: u16 = 64;
const MIN_BLOCK_FRAMES: usize = 256;
const MAX_BLOCK_FRAMES: usize = 65_536;
const MIN_RING_BLOCKS: usize = 4;
const MAX_RING_BLOCKS: usize = 4_096;
const MIN_CACHE_BYTES_LIMIT: usize = 256 * 1024;
const MAX_CACHE_BYTES_LIMIT: usize = 4 * 1024 * 1024 * 1024;
const MIN_TRACK_COUNT: usize = 1;
const MAX_TRACK_COUNT: usize = 2_048;
const MIN_DISK_BANDWIDTH_BPS: u64 = 1_000_000;
const MAX_DISK_BANDWIDTH_BPS: u64 = 100_000_000_000;
const WARN_UTILIZATION_PERCENT: u16 = 70;
const CRITICAL_UTILIZATION_PERCENT: u16 = 85;
const DROPOUT_RISK_UTILIZATION_PERCENT: u16 = 95;
const MAX_SEEK_OVERHEAD_US: u64 = 500_000;
const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;
const DEFAULT_CHANNELS: u16 = 2;
const DEFAULT_BYTES_PER_SAMPLE: u8 = 4;
const DEFAULT_BLOCK_FRAMES: usize = 4_096;
const DEFAULT_RING_BLOCKS: usize = 32;
const DEFAULT_LOW_WATERMARK_BLOCKS: usize = 8;
const DEFAULT_HIGH_WATERMARK_BLOCKS: usize = 24;
const DEFAULT_CACHE_MEMORY_LIMIT_BYTES: usize = 128 * 1024 * 1024;
const DEFAULT_DISK_BANDWIDTH_BPS: u64 = 500_000_000;
const DEFAULT_SEEK_OVERHEAD_US: u64 = 200;
const MICROSECONDS_PER_SECOND: u64 = 1_000_000;
const MILLISECONDS_PER_SECOND: u64 = 1_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiskCacheSpecError {
    InvalidSampleRate {
        value: u32,
    },
    InvalidChannelCount {
        value: u16,
    },
    InvalidBytesPerSample {
        value: u8,
    },
    InvalidBlockFrames {
        value: usize,
    },
    InvalidRingBlockCount {
        value: usize,
    },
    InvalidWatermarkRange {
        low: usize,
        high: usize,
        capacity: usize,
    },
    InvalidTrackCount {
        value: usize,
    },
    InvalidDiskBandwidth {
        value: u64,
    },
    InvalidSeekOverheadUs {
        value: u64,
    },
    InvalidCacheMemoryLimit {
        value: usize,
    },
    CacheCapacityInsufficient {
        required_bytes: usize,
        limit_bytes: usize,
    },
    DuplicateTrackBlock {
        track_id: u64,
        block_index: u64,
    },
    TrackBlockNotFound {
        track_id: u64,
        block_index: u64,
    },
    OffsetOutOfBounds {
        read_frame: u64,
        write_frame: u64,
        total_frames: u64,
    },
    ReaderOvertookWriter {
        read_frame: u64,
        write_frame: u64,
    },
    WriterLappedReader {
        read_frame: u64,
        write_frame: u64,
        capacity_frames: u64,
    },
    InvalidRingCapacityFrames {
        capacity_frames: u64,
    },
    InvalidReadWindow {
        start_frame: u64,
        frame_count: u64,
    },
    PinnedBlockCannotEvict {
        track_id: u64,
        block_index: u64,
    },
    InvalidBlockSize {
        size_bytes: usize,
    },
    ArithmeticOverflow {
        context: &'static str,
    },
}

impl fmt::Display for DiskCacheSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { value } => {
                write!(
                    f,
                    "采样率 {value} Hz 超出合法范围（{MIN_SAMPLE_RATE_HZ} 至 {MAX_SAMPLE_RATE_HZ} Hz）"
                )
            }
            Self::InvalidChannelCount { value } => {
                write!(
                    f,
                    "声道数 {value} 超出合法范围（{MIN_CHANNELS} 至 {MAX_CHANNELS}）"
                )
            }
            Self::InvalidBytesPerSample { value } => {
                write!(f, "采样位宽 {value} 字节无效（仅支持 2、3、4 或 8 字节）")
            }
            Self::InvalidBlockFrames { value } => {
                write!(
                    f,
                    "缓存块帧数 {value} 无效（须为 2 的幂次且在 {MIN_BLOCK_FRAMES} 至 {MAX_BLOCK_FRAMES} 之间）"
                )
            }
            Self::InvalidRingBlockCount { value } => {
                write!(
                    f,
                    "环形缓存块数 {value} 无效（须为 2 的幂次且在 {MIN_RING_BLOCKS} 至 {MAX_RING_BLOCKS} 之间）"
                )
            }
            Self::InvalidWatermarkRange {
                low,
                high,
                capacity,
            } => {
                write!(
                    f,
                    "预读水位线配置无效：低水位 {low}、高水位 {high}、总块数 {capacity}"
                )
            }
            Self::InvalidTrackCount { value } => {
                write!(
                    f,
                    "活跃音轨数 {value} 超出合法范围（{MIN_TRACK_COUNT} 至 {MAX_TRACK_COUNT}）"
                )
            }
            Self::InvalidDiskBandwidth { value } => {
                write!(
                    f,
                    "磁盘持续吞吐上限 {value} 字节/秒超出合法范围（{MIN_DISK_BANDWIDTH_BPS} 至 {MAX_DISK_BANDWIDTH_BPS}）"
                )
            }
            Self::InvalidSeekOverheadUs { value } => {
                write!(
                    f,
                    "单块磁盘寻道开销 {value} 微秒超出合法范围（上限 {MAX_SEEK_OVERHEAD_US} 微秒）"
                )
            }
            Self::InvalidCacheMemoryLimit { value } => {
                write!(
                    f,
                    "缓存内存预算 {value} 字节超出合法范围（{MIN_CACHE_BYTES_LIMIT} 至 {MAX_CACHE_BYTES_LIMIT}）"
                )
            }
            Self::CacheCapacityInsufficient {
                required_bytes,
                limit_bytes,
            } => {
                write!(
                    f,
                    "缓存容量不足：所需 {required_bytes} 字节超过上限 {limit_bytes} 字节"
                )
            }
            Self::DuplicateTrackBlock {
                track_id,
                block_index,
            } => {
                write!(f, "音轨 {track_id} 的数据块 {block_index} 已存在于缓存中")
            }
            Self::TrackBlockNotFound {
                track_id,
                block_index,
            } => {
                write!(f, "未找到音轨 {track_id} 的数据块 {block_index}")
            }
            Self::OffsetOutOfBounds {
                read_frame,
                write_frame,
                total_frames,
            } => {
                write!(
                    f,
                    "帧偏移越界：读偏移 {read_frame}、写偏移 {write_frame}、总帧数 {total_frames}"
                )
            }
            Self::ReaderOvertookWriter {
                read_frame,
                write_frame,
            } => {
                write!(
                    f,
                    "读取偏移 {read_frame} 超过写入偏移 {write_frame}，发生流式欠载"
                )
            }
            Self::WriterLappedReader {
                read_frame,
                write_frame,
                capacity_frames,
            } => {
                write!(
                    f,
                    "写入偏移 {write_frame} 超越读取偏移 {read_frame} 一个环形容量（{capacity_frames} 帧），发生覆盖风险"
                )
            }
            Self::InvalidRingCapacityFrames { capacity_frames } => {
                write!(
                    f,
                    "环形缓冲区容量 {capacity_frames} 帧无效（须大于 0 且为 2 的幂次）"
                )
            }
            Self::InvalidReadWindow {
                start_frame,
                frame_count,
            } => {
                write!(f, "读取窗口无效：起始帧 {start_frame}、帧数 {frame_count}")
            }
            Self::PinnedBlockCannotEvict {
                track_id,
                block_index,
            } => {
                write!(
                    f,
                    "音轨 {track_id} 的数据块 {block_index} 处于预读锁定状态，无法驱逐"
                )
            }
            Self::InvalidBlockSize { size_bytes } => {
                write!(f, "数据块字节大小 {size_bytes} 无效（须大于 0）")
            }
            Self::ArithmeticOverflow { context } => {
                write!(f, "数值计算溢出：{context}")
            }
        }
    }
}

impl Error for DiskCacheSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CacheEvictionPolicy {
    StrictLru,
    LruWithReadAheadPin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ThroughputAlertLevel {
    Healthy,
    Warning,
    Critical,
    DropoutRisk,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiskStreamCacheConfig {
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub bytes_per_sample: u8,
    pub block_frames: usize,
    pub ring_blocks: usize,
    pub low_watermark_blocks: usize,
    pub high_watermark_blocks: usize,
    pub cache_memory_limit_bytes: usize,
    pub disk_bandwidth_bps: u64,
    pub seek_overhead_us: u64,
    pub eviction_policy: CacheEvictionPolicy,
}

impl DiskStreamCacheConfig {
    pub fn commercial_default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            channels: DEFAULT_CHANNELS,
            bytes_per_sample: DEFAULT_BYTES_PER_SAMPLE,
            block_frames: DEFAULT_BLOCK_FRAMES,
            ring_blocks: DEFAULT_RING_BLOCKS,
            low_watermark_blocks: DEFAULT_LOW_WATERMARK_BLOCKS,
            high_watermark_blocks: DEFAULT_HIGH_WATERMARK_BLOCKS,
            cache_memory_limit_bytes: DEFAULT_CACHE_MEMORY_LIMIT_BYTES,
            disk_bandwidth_bps: DEFAULT_DISK_BANDWIDTH_BPS,
            seek_overhead_us: DEFAULT_SEEK_OVERHEAD_US,
            eviction_policy: CacheEvictionPolicy::LruWithReadAheadPin,
        }
    }

    pub fn validate(&self) -> Result<(), DiskCacheSpecError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(DiskCacheSpecError::InvalidSampleRate {
                value: self.sample_rate_hz,
            });
        }
        if !(MIN_CHANNELS..=MAX_CHANNELS).contains(&self.channels) {
            return Err(DiskCacheSpecError::InvalidChannelCount {
                value: self.channels,
            });
        }
        if !matches!(self.bytes_per_sample, 2 | 3 | 4 | 8) {
            return Err(DiskCacheSpecError::InvalidBytesPerSample {
                value: self.bytes_per_sample,
            });
        }
        if !(MIN_BLOCK_FRAMES..=MAX_BLOCK_FRAMES).contains(&self.block_frames)
            || !self.block_frames.is_power_of_two()
        {
            return Err(DiskCacheSpecError::InvalidBlockFrames {
                value: self.block_frames,
            });
        }
        if !(MIN_RING_BLOCKS..=MAX_RING_BLOCKS).contains(&self.ring_blocks)
            || !self.ring_blocks.is_power_of_two()
        {
            return Err(DiskCacheSpecError::InvalidRingBlockCount {
                value: self.ring_blocks,
            });
        }
        if self.low_watermark_blocks == 0
            || self.low_watermark_blocks >= self.high_watermark_blocks
            || self.high_watermark_blocks > self.ring_blocks
        {
            return Err(DiskCacheSpecError::InvalidWatermarkRange {
                low: self.low_watermark_blocks,
                high: self.high_watermark_blocks,
                capacity: self.ring_blocks,
            });
        }
        if !(MIN_CACHE_BYTES_LIMIT..=MAX_CACHE_BYTES_LIMIT).contains(&self.cache_memory_limit_bytes)
        {
            return Err(DiskCacheSpecError::InvalidCacheMemoryLimit {
                value: self.cache_memory_limit_bytes,
            });
        }
        if !(MIN_DISK_BANDWIDTH_BPS..=MAX_DISK_BANDWIDTH_BPS).contains(&self.disk_bandwidth_bps) {
            return Err(DiskCacheSpecError::InvalidDiskBandwidth {
                value: self.disk_bandwidth_bps,
            });
        }
        if self.seek_overhead_us > MAX_SEEK_OVERHEAD_US {
            return Err(DiskCacheSpecError::InvalidSeekOverheadUs {
                value: self.seek_overhead_us,
            });
        }
        let ring_bytes = self.ring_capacity_bytes()?;
        if ring_bytes > self.cache_memory_limit_bytes {
            return Err(DiskCacheSpecError::CacheCapacityInsufficient {
                required_bytes: ring_bytes,
                limit_bytes: self.cache_memory_limit_bytes,
            });
        }
        Ok(())
    }

    pub fn bytes_per_frame(&self) -> Result<usize, DiskCacheSpecError> {
        usize::from(self.channels)
            .checked_mul(usize::from(self.bytes_per_sample))
            .ok_or(DiskCacheSpecError::ArithmeticOverflow {
                context: "每帧字节数",
            })
    }

    pub fn block_bytes(&self) -> Result<usize, DiskCacheSpecError> {
        self.block_frames
            .checked_mul(self.bytes_per_frame()?)
            .ok_or(DiskCacheSpecError::ArithmeticOverflow {
                context: "单块字节数",
            })
    }

    pub fn ring_capacity_frames(&self) -> Result<u64, DiskCacheSpecError> {
        let frames = (self.block_frames as u64)
            .checked_mul(self.ring_blocks as u64)
            .ok_or(DiskCacheSpecError::ArithmeticOverflow {
                context: "环形缓存总帧数",
            })?;
        Ok(frames)
    }

    pub fn ring_capacity_bytes(&self) -> Result<usize, DiskCacheSpecError> {
        self.block_bytes()?.checked_mul(self.ring_blocks).ok_or(
            DiskCacheSpecError::ArithmeticOverflow {
                context: "环形缓存总字节数",
            },
        )
    }

    pub fn max_resident_blocks(&self) -> Result<usize, DiskCacheSpecError> {
        let block_size = self.block_bytes()?;
        if block_size == 0 {
            return Err(DiskCacheSpecError::InvalidBlockSize { size_bytes: 0 });
        }
        Ok(self.cache_memory_limit_bytes / block_size)
    }

    pub fn read_ahead_duration_ms(&self, blocks: usize) -> Result<u64, DiskCacheSpecError> {
        if self.sample_rate_hz == 0 {
            return Err(DiskCacheSpecError::InvalidSampleRate { value: 0 });
        }
        let frames = (self.block_frames as u64)
            .checked_mul(blocks as u64)
            .ok_or(DiskCacheSpecError::ArithmeticOverflow {
                context: "预读帧数",
            })?;
        let millis_numerator = frames.checked_mul(MILLISECONDS_PER_SECOND).ok_or(
            DiskCacheSpecError::ArithmeticOverflow {
                context: "预读时长毫秒分子",
            },
        )?;
        Ok(millis_numerator / u64::from(self.sample_rate_hz))
    }

    pub fn should_trigger_prefetch(&self, buffered_blocks: usize) -> bool {
        buffered_blocks <= self.low_watermark_blocks
    }

    pub fn should_stop_prefetch(&self, buffered_blocks: usize) -> bool {
        buffered_blocks >= self.high_watermark_blocks
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RingOffsetSnapshot {
    pub read_frame: u64,
    pub write_frame: u64,
    pub total_frames: u64,
    pub capacity_frames: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OffsetHealth {
    pub buffered_frames: u64,
    pub free_frames: u64,
    pub read_slot_frame: u64,
    pub write_slot_frame: u64,
    pub occupancy_percent: u16,
}

impl RingOffsetSnapshot {
    pub fn validate_concurrent_offsets(&self) -> Result<OffsetHealth, DiskCacheSpecError> {
        if self.capacity_frames == 0 || !self.capacity_frames.is_power_of_two() {
            return Err(DiskCacheSpecError::InvalidRingCapacityFrames {
                capacity_frames: self.capacity_frames,
            });
        }
        if self.read_frame > self.total_frames || self.write_frame > self.total_frames {
            return Err(DiskCacheSpecError::OffsetOutOfBounds {
                read_frame: self.read_frame,
                write_frame: self.write_frame,
                total_frames: self.total_frames,
            });
        }
        if self.read_frame > self.write_frame {
            return Err(DiskCacheSpecError::ReaderOvertookWriter {
                read_frame: self.read_frame,
                write_frame: self.write_frame,
            });
        }
        let buffered_frames = self.write_frame - self.read_frame;
        if buffered_frames > self.capacity_frames {
            return Err(DiskCacheSpecError::WriterLappedReader {
                read_frame: self.read_frame,
                write_frame: self.write_frame,
                capacity_frames: self.capacity_frames,
            });
        }
        let free_frames = self.capacity_frames - buffered_frames;
        let mask = self.capacity_frames - 1;
        let occupancy_num =
            buffered_frames
                .checked_mul(100)
                .ok_or(DiskCacheSpecError::ArithmeticOverflow {
                    context: "缓存占用率百分比",
                })?;
        let occupancy_percent = (occupancy_num / self.capacity_frames) as u16;
        Ok(OffsetHealth {
            buffered_frames,
            free_frames,
            read_slot_frame: self.read_frame & mask,
            write_slot_frame: self.write_frame & mask,
            occupancy_percent,
        })
    }

    pub fn validate_read_window(
        &self,
        start_frame: u64,
        frame_count: u64,
    ) -> Result<(), DiskCacheSpecError> {
        if frame_count == 0 {
            return Err(DiskCacheSpecError::InvalidReadWindow {
                start_frame,
                frame_count,
            });
        }
        let end_frame =
            start_frame
                .checked_add(frame_count)
                .ok_or(DiskCacheSpecError::ArithmeticOverflow {
                    context: "读取窗口结束帧",
                })?;
        if end_frame > self.total_frames {
            return Err(DiskCacheSpecError::OffsetOutOfBounds {
                read_frame: end_frame,
                write_frame: self.write_frame,
                total_frames: self.total_frames,
            });
        }
        if start_frame < self.read_frame {
            return Err(DiskCacheSpecError::InvalidReadWindow {
                start_frame,
                frame_count,
            });
        }
        if end_frame > self.write_frame {
            return Err(DiskCacheSpecError::ReaderOvertookWriter {
                read_frame: end_frame,
                write_frame: self.write_frame,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThroughputBudgetReport {
    pub active_tracks: usize,
    pub required_stream_bps: u64,
    pub effective_disk_bps: u64,
    pub utilization_percent: u16,
    pub blocks_per_second: u64,
    pub headroom_bps: u64,
    pub dropout_margin_ms: u64,
    pub alert_level: ThroughputAlertLevel,
}

pub fn evaluate_throughput_budget(
    config: &DiskStreamCacheConfig,
    active_tracks: usize,
    buffered_blocks: usize,
) -> Result<ThroughputBudgetReport, DiskCacheSpecError> {
    config.validate()?;
    if !(MIN_TRACK_COUNT..=MAX_TRACK_COUNT).contains(&active_tracks) {
        return Err(DiskCacheSpecError::InvalidTrackCount {
            value: active_tracks,
        });
    }
    let bytes_per_frame = config.bytes_per_frame()? as u64;
    let per_track_bps = bytes_per_frame
        .checked_mul(u64::from(config.sample_rate_hz))
        .ok_or(DiskCacheSpecError::ArithmeticOverflow {
            context: "单轨码率",
        })?;
    let required_stream_bps = per_track_bps.checked_mul(active_tracks as u64).ok_or(
        DiskCacheSpecError::ArithmeticOverflow {
            context: "总音轨码率",
        },
    )?;
    let block_bytes = config.block_bytes()? as u64;
    let blocks_per_second = required_stream_bps.div_ceil(block_bytes);
    let total_seek_us = blocks_per_second
        .checked_mul(config.seek_overhead_us)
        .ok_or(DiskCacheSpecError::ArithmeticOverflow {
            context: "每秒寻道总开销",
        })?;
    let effective_disk_bps = if total_seek_us >= MICROSECONDS_PER_SECOND {
        0
    } else {
        let usable_us = MICROSECONDS_PER_SECOND - total_seek_us;
        let scaled = u128::from(config.disk_bandwidth_bps) * u128::from(usable_us);
        (scaled / u128::from(MICROSECONDS_PER_SECOND)) as u64
    };
    let utilization_percent = if effective_disk_bps == 0 {
        100
    } else {
        let pct = (u128::from(required_stream_bps) * 100) / u128::from(effective_disk_bps);
        if pct > u128::from(u16::MAX) {
            u16::MAX
        } else {
            pct as u16
        }
    };
    let alert_level = if utilization_percent >= DROPOUT_RISK_UTILIZATION_PERCENT
        || effective_disk_bps < required_stream_bps
    {
        ThroughputAlertLevel::DropoutRisk
    } else if utilization_percent >= CRITICAL_UTILIZATION_PERCENT {
        ThroughputAlertLevel::Critical
    } else if utilization_percent >= WARN_UTILIZATION_PERCENT {
        ThroughputAlertLevel::Warning
    } else {
        ThroughputAlertLevel::Healthy
    };
    let headroom_bps = effective_disk_bps.saturating_sub(required_stream_bps);
    let dropout_margin_ms = config.read_ahead_duration_ms(buffered_blocks)?;
    Ok(ThroughputBudgetReport {
        active_tracks,
        required_stream_bps,
        effective_disk_bps,
        utilization_percent,
        blocks_per_second,
        headroom_bps,
        dropout_margin_ms,
        alert_level,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct LruBlockKey {
    pub track_id: u64,
    pub block_index: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LruBlockEntry {
    pub key: LruBlockKey,
    pub size_bytes: usize,
    pub last_access_tick: u64,
    pub pinned: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvictionOutcome {
    pub evicted: Vec<LruBlockKey>,
    pub reclaimed_bytes: usize,
    pub remaining_bytes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LruCachePlanner {
    max_bytes: usize,
    used_bytes: usize,
    tick: u64,
    policy: CacheEvictionPolicy,
    entries: BTreeMap<LruBlockKey, LruBlockEntry>,
}

impl LruCachePlanner {
    pub fn new(max_bytes: usize, policy: CacheEvictionPolicy) -> Result<Self, DiskCacheSpecError> {
        if !(MIN_CACHE_BYTES_LIMIT..=MAX_CACHE_BYTES_LIMIT).contains(&max_bytes) {
            return Err(DiskCacheSpecError::InvalidCacheMemoryLimit { value: max_bytes });
        }
        Ok(Self {
            max_bytes,
            used_bytes: 0,
            tick: 0,
            policy,
            entries: BTreeMap::new(),
        })
    }

    pub fn used_bytes(&self) -> usize {
        self.used_bytes
    }

    pub fn max_bytes(&self) -> usize {
        self.max_bytes
    }

    pub fn entry_count(&self) -> usize {
        self.entries.len()
    }

    pub fn contains(&self, key: LruBlockKey) -> bool {
        self.entries.contains_key(&key)
    }

    pub fn touch(&mut self, key: LruBlockKey) -> Result<u64, DiskCacheSpecError> {
        let next_tick = self
            .tick
            .checked_add(1)
            .ok_or(DiskCacheSpecError::ArithmeticOverflow {
                context: "LRU 访问序号",
            })?;
        let entry = self
            .entries
            .get_mut(&key)
            .ok_or(DiskCacheSpecError::TrackBlockNotFound {
                track_id: key.track_id,
                block_index: key.block_index,
            })?;
        self.tick = next_tick;
        entry.last_access_tick = next_tick;
        Ok(next_tick)
    }

    pub fn set_pinned(&mut self, key: LruBlockKey, pinned: bool) -> Result<(), DiskCacheSpecError> {
        let entry = self
            .entries
            .get_mut(&key)
            .ok_or(DiskCacheSpecError::TrackBlockNotFound {
                track_id: key.track_id,
                block_index: key.block_index,
            })?;
        entry.pinned = pinned;
        Ok(())
    }

    pub fn remove_block(&mut self, key: LruBlockKey) -> Option<LruBlockEntry> {
        let removed = self.entries.remove(&key)?;
        self.used_bytes = self.used_bytes.saturating_sub(removed.size_bytes);
        Some(removed)
    }

    pub fn evict_oldest_candidate(&mut self) -> Option<LruBlockKey> {
        let respect_pin = self.policy == CacheEvictionPolicy::LruWithReadAheadPin;
        let candidate = self
            .entries
            .values()
            .filter(|entry| !respect_pin || !entry.pinned)
            .min_by_key(|entry| (entry.last_access_tick, entry.key))
            .map(|entry| entry.key)?;
        self.remove_block(candidate)?;
        Some(candidate)
    }

    pub fn plan_eviction_for(
        &mut self,
        required_bytes: usize,
    ) -> Result<EvictionOutcome, DiskCacheSpecError> {
        if required_bytes > self.max_bytes {
            return Err(DiskCacheSpecError::CacheCapacityInsufficient {
                required_bytes,
                limit_bytes: self.max_bytes,
            });
        }
        let mut evicted = Vec::new();
        let mut reclaimed_bytes = 0usize;
        while self.used_bytes.saturating_add(required_bytes) > self.max_bytes {
            let Some(key) = self.evict_oldest_candidate() else {
                let pinned_key = self.entries.keys().next().copied();
                if let Some(pk) = pinned_key {
                    return Err(DiskCacheSpecError::PinnedBlockCannotEvict {
                        track_id: pk.track_id,
                        block_index: pk.block_index,
                    });
                }
                return Err(DiskCacheSpecError::CacheCapacityInsufficient {
                    required_bytes: self.used_bytes.saturating_add(required_bytes),
                    limit_bytes: self.max_bytes,
                });
            };
            reclaimed_bytes = reclaimed_bytes.saturating_add(
                self.max_bytes
                    .saturating_sub(self.used_bytes)
                    .min(required_bytes),
            );
            evicted.push(key);
        }
        Ok(EvictionOutcome {
            evicted,
            reclaimed_bytes,
            remaining_bytes: self.used_bytes,
        })
    }

    pub fn insert_block(
        &mut self,
        key: LruBlockKey,
        size_bytes: usize,
        pinned: bool,
    ) -> Result<EvictionOutcome, DiskCacheSpecError> {
        if size_bytes == 0 {
            return Err(DiskCacheSpecError::InvalidBlockSize { size_bytes });
        }
        if self.entries.contains_key(&key) {
            return Err(DiskCacheSpecError::DuplicateTrackBlock {
                track_id: key.track_id,
                block_index: key.block_index,
            });
        }
        if size_bytes > self.max_bytes {
            return Err(DiskCacheSpecError::CacheCapacityInsufficient {
                required_bytes: size_bytes,
                limit_bytes: self.max_bytes,
            });
        }
        let before_used = self.used_bytes;
        let mut outcome = self.plan_eviction_for(size_bytes)?;
        let actual_reclaimed = before_used.saturating_sub(self.used_bytes);
        let next_tick = self
            .tick
            .checked_add(1)
            .ok_or(DiskCacheSpecError::ArithmeticOverflow {
                context: "LRU 插入序号",
            })?;
        self.tick = next_tick;
        let entry = LruBlockEntry {
            key,
            size_bytes,
            last_access_tick: next_tick,
            pinned,
        };
        self.entries.insert(key, entry);
        self.used_bytes = self.used_bytes.checked_add(size_bytes).ok_or(
            DiskCacheSpecError::ArithmeticOverflow {
                context: "已用缓存字节数",
            },
        )?;
        outcome.reclaimed_bytes = actual_reclaimed;
        outcome.remaining_bytes = self.used_bytes;
        Ok(outcome)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DropoutBudgetSummary {
    pub block_bytes: usize,
    pub ring_capacity_bytes: usize,
    pub ring_capacity_frames: u64,
    pub low_watermark_ms: u64,
    pub high_watermark_ms: u64,
    pub max_resident_blocks: usize,
    pub throughput: ThroughputBudgetReport,
    pub is_safe_for_realtime: bool,
}

pub fn compute_dropout_budget(
    config: &DiskStreamCacheConfig,
    active_tracks: usize,
    buffered_blocks: usize,
) -> Result<DropoutBudgetSummary, DiskCacheSpecError> {
    config.validate()?;
    let block_bytes = config.block_bytes()?;
    let ring_capacity_bytes = config.ring_capacity_bytes()?;
    let ring_capacity_frames = config.ring_capacity_frames()?;
    let low_watermark_ms = config.read_ahead_duration_ms(config.low_watermark_blocks)?;
    let high_watermark_ms = config.read_ahead_duration_ms(config.high_watermark_blocks)?;
    let max_resident_blocks = config.max_resident_blocks()?;
    let throughput = evaluate_throughput_budget(config, active_tracks, buffered_blocks)?;
    let is_safe_for_realtime = throughput.alert_level == ThroughputAlertLevel::Healthy
        && buffered_blocks >= config.low_watermark_blocks;
    Ok(DropoutBudgetSummary {
        block_bytes,
        ring_capacity_bytes,
        ring_capacity_frames,
        low_watermark_ms,
        high_watermark_ms,
        max_resident_blocks,
        throughput,
        is_safe_for_realtime,
    })
}

#[cfg(test)]
mod tests;
