use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::disk_stream_cache::{
    DEFAULT_HARD_WATERMARK_BYTES, DEFAULT_SOFT_WATERMARK_BYTES, STREAM_BLOCK_BYTES_STEREO_F32,
};

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum DiskStreamCacheError {
    #[error("硬内存水位线必须大于零且至少容纳一个音频块（收到 {hard_bytes} 字节）")]
    InvalidHardWatermark { hard_bytes: usize },
    #[error("软内存水位线（{soft_bytes} 字节）不能超过硬内存水位线（{hard_bytes} 字节）")]
    SoftExceedsHard {
        soft_bytes: usize,
        hard_bytes: usize,
    },
    #[error("单块字节大小（{block_bytes}）非法或超过硬内存水位线（{hard_bytes}）")]
    BlockExceedsHardLimit {
        block_bytes: usize,
        hard_bytes: usize,
    },
    #[error("硬内存水位线已满且无可淘汰块（当前 {resident_bytes} / 上限 {hard_bytes} 字节）")]
    HardWatermarkExhausted {
        resident_bytes: usize,
        hard_bytes: usize,
    },
    #[error("并发流轨道数已达上限 {max_tracks}")]
    TrackCapacityExceeded { max_tracks: usize },
    #[error("循环区间非法：起点 {start_frame} 必须严格小于终点 {end_frame}")]
    InvalidLoopRange { start_frame: u64, end_frame: u64 },
    #[error("预读窗口配置非法：前瞻块数与单轮调度上限必须大于零")]
    InvalidPrefetchPolicy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WatermarkLevel {
    Normal,
    SoftExceeded,
    HardLimitReached,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryWatermarkPolicy {
    pub soft_watermark_bytes: usize,
    pub hard_watermark_bytes: usize,
    pub target_after_eviction_bytes: usize,
}

impl Default for MemoryWatermarkPolicy {
    fn default() -> Self {
        Self {
            soft_watermark_bytes: DEFAULT_SOFT_WATERMARK_BYTES,
            hard_watermark_bytes: DEFAULT_HARD_WATERMARK_BYTES,
            target_after_eviction_bytes: (DEFAULT_SOFT_WATERMARK_BYTES / 8) * 7,
        }
    }
}

impl MemoryWatermarkPolicy {
    pub fn new(
        soft_watermark_bytes: usize,
        hard_watermark_bytes: usize,
    ) -> Result<Self, DiskStreamCacheError> {
        if hard_watermark_bytes < STREAM_BLOCK_BYTES_STEREO_F32 {
            return Err(DiskStreamCacheError::InvalidHardWatermark {
                hard_bytes: hard_watermark_bytes,
            });
        }
        if soft_watermark_bytes > hard_watermark_bytes {
            return Err(DiskStreamCacheError::SoftExceedsHard {
                soft_bytes: soft_watermark_bytes,
                hard_bytes: hard_watermark_bytes,
            });
        }
        let target_after_eviction_bytes = (soft_watermark_bytes / 8) * 7;
        Ok(Self {
            soft_watermark_bytes,
            hard_watermark_bytes,
            target_after_eviction_bytes,
        })
    }

    pub fn with_eviction_target(
        soft_watermark_bytes: usize,
        hard_watermark_bytes: usize,
        target_after_eviction_bytes: usize,
    ) -> Result<Self, DiskStreamCacheError> {
        let mut policy = Self::new(soft_watermark_bytes, hard_watermark_bytes)?;
        policy.target_after_eviction_bytes = target_after_eviction_bytes.min(soft_watermark_bytes);
        Ok(policy)
    }

    pub fn validate(&self) -> Result<(), DiskStreamCacheError> {
        if self.hard_watermark_bytes < STREAM_BLOCK_BYTES_STEREO_F32 {
            return Err(DiskStreamCacheError::InvalidHardWatermark {
                hard_bytes: self.hard_watermark_bytes,
            });
        }
        if self.soft_watermark_bytes > self.hard_watermark_bytes {
            return Err(DiskStreamCacheError::SoftExceedsHard {
                soft_bytes: self.soft_watermark_bytes,
                hard_bytes: self.hard_watermark_bytes,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct EvictionSummary {
    pub evicted_blocks: usize,
    pub reclaimed_bytes: usize,
    pub remaining_bytes: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryWatermarkGuard {
    policy: MemoryWatermarkPolicy,
    resident_bytes: usize,
    pinned_bytes: usize,
    peak_resident_bytes: usize,
}

impl MemoryWatermarkGuard {
    pub fn new(policy: MemoryWatermarkPolicy) -> Result<Self, DiskStreamCacheError> {
        policy.validate()?;
        Ok(Self {
            policy,
            resident_bytes: 0,
            pinned_bytes: 0,
            peak_resident_bytes: 0,
        })
    }

    #[must_use]
    pub const fn policy(&self) -> MemoryWatermarkPolicy {
        self.policy
    }

    #[must_use]
    pub const fn resident_bytes(&self) -> usize {
        self.resident_bytes
    }

    #[must_use]
    pub const fn pinned_bytes(&self) -> usize {
        self.pinned_bytes
    }

    #[must_use]
    pub const fn peak_resident_bytes(&self) -> usize {
        self.peak_resident_bytes
    }

    #[must_use]
    pub const fn evictable_bytes(&self) -> usize {
        self.resident_bytes.saturating_sub(self.pinned_bytes)
    }

    #[must_use]
    pub const fn level(&self) -> WatermarkLevel {
        if self.resident_bytes >= self.policy.hard_watermark_bytes {
            WatermarkLevel::HardLimitReached
        } else if self.resident_bytes >= self.policy.soft_watermark_bytes {
            WatermarkLevel::SoftExceeded
        } else {
            WatermarkLevel::Normal
        }
    }

    #[must_use]
    pub fn utilization_ratio(&self) -> f32 {
        if self.policy.hard_watermark_bytes == 0 {
            return 0.0;
        }
        (self.resident_bytes as f32 / self.policy.hard_watermark_bytes as f32).clamp(0.0, 1.0)
    }

    #[must_use]
    pub const fn can_admit(&self, additional_bytes: usize) -> bool {
        match self.resident_bytes.checked_add(additional_bytes) {
            Some(total) => total <= self.policy.hard_watermark_bytes,
            None => false,
        }
    }

    #[must_use]
    pub const fn bytes_to_reclaim_for(&self, additional_bytes: usize) -> usize {
        let projected = self.resident_bytes.saturating_add(additional_bytes);
        if projected <= self.policy.hard_watermark_bytes {
            return 0;
        }
        projected.saturating_sub(self.policy.hard_watermark_bytes)
    }

    #[must_use]
    pub const fn soft_reclaim_target_bytes(&self) -> usize {
        if self.resident_bytes <= self.policy.soft_watermark_bytes {
            return 0;
        }
        self.resident_bytes
            .saturating_sub(self.policy.target_after_eviction_bytes)
    }

    pub fn record_insert(&mut self, byte_size: usize, pinned: bool) {
        self.resident_bytes = self.resident_bytes.saturating_add(byte_size);
        if pinned {
            self.pinned_bytes = self.pinned_bytes.saturating_add(byte_size);
        }
        if self.resident_bytes > self.peak_resident_bytes {
            self.peak_resident_bytes = self.resident_bytes;
        }
    }

    pub fn record_remove(&mut self, byte_size: usize, pinned: bool) {
        self.resident_bytes = self.resident_bytes.saturating_sub(byte_size);
        if pinned {
            self.pinned_bytes = self.pinned_bytes.saturating_sub(byte_size);
        }
    }

    pub fn record_pin_change(&mut self, byte_size: usize, now_pinned: bool) {
        if now_pinned {
            self.pinned_bytes = self
                .pinned_bytes
                .saturating_add(byte_size)
                .min(self.resident_bytes);
        } else {
            self.pinned_bytes = self.pinned_bytes.saturating_sub(byte_size);
        }
    }
}
