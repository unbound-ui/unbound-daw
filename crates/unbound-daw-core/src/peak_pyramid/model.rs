use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::peak_pyramid::{MAX_BUCKETS_PER_LEVEL, PEAK_LOD_BUCKET_SIZES, PEAK_LOD_LEVELS};

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum PeakPyramidError {
    #[error("采样率或声道数非法：sample_rate={sample_rate_hz}, channels={channels}")]
    InvalidAudioFormat { sample_rate_hz: u32, channels: u16 },
    #[error("峰值层级数量必须为 {expected}，实际收到 {actual}")]
    InvalidLevelCount { expected: usize, actual: usize },
    #[error("层级 {level_index} 的桶跨度非法：期望 {expected}，实际 {actual}")]
    InvalidBucketSize {
        level_index: usize,
        expected: u32,
        actual: u32,
    },
    #[error("层级 {level_index} 的桶数 {count} 超过安全上限 {max_allowed}")]
    BucketCountExceeded {
        level_index: usize,
        count: usize,
        max_allowed: usize,
    },
    #[error("峰值桶包含非有限浮点或非法区间")]
    NonFiniteOrInvalidBucket,
    #[error("持久化数据魔数不匹配")]
    InvalidMagic,
    #[error("不支持的持久化格式版本：{version}")]
    UnsupportedVersion { version: u16 },
    #[error("持久化数据长度 {actual_bytes} 超过安全上限 {max_bytes}")]
    PayloadTooLarge {
        actual_bytes: usize,
        max_bytes: usize,
    },
    #[error("持久化数据已截断或长度不足")]
    TruncatedPayload,
    #[error("校验和验证失败：期望 0x{expected:08x}，实际 0x{actual:08x}")]
    ChecksumMismatch { expected: u32, actual: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PeakLodBucket {
    pub min_l: f32,
    pub max_l: f32,
    pub rms_l: f32,
    pub min_r: f32,
    pub max_r: f32,
    pub rms_r: f32,
}

impl Default for PeakLodBucket {
    fn default() -> Self {
        Self::SILENCE
    }
}

impl PeakLodBucket {
    pub const SILENCE: Self = Self {
        min_l: 0.0,
        max_l: 0.0,
        rms_l: 0.0,
        min_r: 0.0,
        max_r: 0.0,
        rms_r: 0.0,
    };

    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.min_l.is_finite()
            && self.max_l.is_finite()
            && self.rms_l.is_finite()
            && self.min_r.is_finite()
            && self.max_r.is_finite()
            && self.rms_r.is_finite()
            && self.min_l <= self.max_l
            && self.min_r <= self.max_r
            && self.rms_l >= 0.0
            && self.rms_r >= 0.0
    }

    #[must_use]
    pub fn merge_weighted(a: Self, weight_a: u64, b: Self, weight_b: u64) -> Self {
        let total = weight_a.saturating_add(weight_b);
        if total == 0 {
            return Self::SILENCE;
        }
        let wa = weight_a as f64;
        let wb = weight_b as f64;
        let denom = total as f64;
        let rms_l = (((a.rms_l as f64).powi(2) * wa + (b.rms_l as f64).powi(2) * wb) / denom)
            .max(0.0)
            .sqrt() as f32;
        let rms_r = (((a.rms_r as f64).powi(2) * wa + (b.rms_r as f64).powi(2) * wb) / denom)
            .max(0.0)
            .sqrt() as f32;
        Self {
            min_l: a.min_l.min(b.min_l),
            max_l: a.max_l.max(b.max_l),
            rms_l: if rms_l.is_finite() { rms_l } else { 0.0 },
            min_r: a.min_r.min(b.min_r),
            max_r: a.max_r.max(b.max_r),
            rms_r: if rms_r.is_finite() { rms_r } else { 0.0 },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct PeakContentFingerprint {
    pub content_hash_fnv1a: u64,
    pub source_file_bytes: u64,
    pub source_mtime_secs: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PeakLodLevel {
    pub bucket_frames: u32,
    pub buckets: Vec<PeakLodBucket>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PeakPyramid {
    pub fingerprint: PeakContentFingerprint,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub total_frames: u64,
    pub levels: [PeakLodLevel; PEAK_LOD_LEVELS],
}

impl PeakPyramid {
    pub fn new(
        fingerprint: PeakContentFingerprint,
        sample_rate_hz: u32,
        channels: u16,
        total_frames: u64,
        levels: [PeakLodLevel; PEAK_LOD_LEVELS],
    ) -> Result<Self, PeakPyramidError> {
        let pyramid = Self {
            fingerprint,
            sample_rate_hz,
            channels,
            total_frames,
            levels,
        };
        pyramid.validate()?;
        Ok(pyramid)
    }

    pub fn validate(&self) -> Result<(), PeakPyramidError> {
        if self.sample_rate_hz == 0 || self.channels == 0 || self.channels > 8 {
            return Err(PeakPyramidError::InvalidAudioFormat {
                sample_rate_hz: self.sample_rate_hz,
                channels: self.channels,
            });
        }
        for (idx, level) in self.levels.iter().enumerate() {
            let expected = PEAK_LOD_BUCKET_SIZES[idx];
            if level.bucket_frames != expected {
                return Err(PeakPyramidError::InvalidBucketSize {
                    level_index: idx,
                    expected,
                    actual: level.bucket_frames,
                });
            }
            if level.buckets.len() > MAX_BUCKETS_PER_LEVEL {
                return Err(PeakPyramidError::BucketCountExceeded {
                    level_index: idx,
                    count: level.buckets.len(),
                    max_allowed: MAX_BUCKETS_PER_LEVEL,
                });
            }
            for bucket in &level.buckets {
                if !bucket.is_valid() {
                    return Err(PeakPyramidError::NonFiniteOrInvalidBucket);
                }
            }
        }
        Ok(())
    }

    #[must_use]
    pub fn total_bucket_count(&self) -> usize {
        self.levels.iter().map(|level| level.buckets.len()).sum()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PeakQueryStats {
    pub selected_level: usize,
    pub columns_written: usize,
    pub buckets_visited: usize,
}

#[must_use]
pub fn select_lod_level(frames_per_pixel: f64) -> usize {
    if !frames_per_pixel.is_finite() || frames_per_pixel <= 0.0 {
        return 0;
    }
    let mut chosen = 0usize;
    for (idx, &bucket_size) in PEAK_LOD_BUCKET_SIZES.iter().enumerate() {
        if frames_per_pixel >= f64::from(bucket_size) {
            chosen = idx;
        } else {
            break;
        }
    }
    chosen
}

pub fn query_peak_columns_into(
    pyramid: &PeakPyramid,
    start_frame: u64,
    frame_span: u64,
    pixel_columns: usize,
    out: &mut Vec<PeakLodBucket>,
) -> PeakQueryStats {
    out.clear();
    if pixel_columns == 0 || frame_span == 0 || pyramid.total_frames == 0 {
        return PeakQueryStats {
            selected_level: 0,
            columns_written: 0,
            buckets_visited: 0,
        };
    }

    let frames_per_pixel = frame_span as f64 / pixel_columns as f64;
    let level_idx = select_lod_level(frames_per_pixel);
    let level = &pyramid.levels[level_idx];
    let bucket_frames = u64::from(level.bucket_frames).max(1);
    let bucket_len = level.buckets.len();

    if bucket_len == 0 {
        out.resize(pixel_columns, PeakLodBucket::SILENCE);
        return PeakQueryStats {
            selected_level: level_idx,
            columns_written: pixel_columns,
            buckets_visited: 0,
        };
    }

    let max_samples_per_col = 8usize;
    let mut buckets_visited = 0usize;

    for col in 0..pixel_columns {
        let col_start = start_frame.saturating_add(
            ((col as u128).saturating_mul(u128::from(frame_span)) / (pixel_columns as u128)) as u64,
        );
        let col_end = start_frame
            .saturating_add(
                (((col + 1) as u128).saturating_mul(u128::from(frame_span))
                    / (pixel_columns as u128)) as u64,
            )
            .max(col_start.saturating_add(1));

        if col_start >= pyramid.total_frames {
            out.push(PeakLodBucket::SILENCE);
            continue;
        }

        let clamped_end = col_end.min(pyramid.total_frames);
        let first_bucket = ((col_start / bucket_frames) as usize).min(bucket_len - 1);
        let last_bucket = (((clamped_end.saturating_sub(1)) / bucket_frames) as usize)
            .min(bucket_len - 1)
            .max(first_bucket);

        let range_len = last_bucket.saturating_sub(first_bucket).saturating_add(1);
        let step = if range_len > max_samples_per_col {
            range_len.div_ceil(max_samples_per_col)
        } else {
            1
        };

        let mut acc = level.buckets[first_bucket];
        let mut acc_weight = 1u64;
        buckets_visited = buckets_visited.saturating_add(1);

        let mut idx = first_bucket.saturating_add(step);
        while idx <= last_bucket {
            acc = PeakLodBucket::merge_weighted(acc, acc_weight, level.buckets[idx], 1);
            acc_weight = acc_weight.saturating_add(1);
            buckets_visited = buckets_visited.saturating_add(1);
            idx = idx.saturating_add(step);
        }

        if last_bucket > first_bucket && !(last_bucket - first_bucket).is_multiple_of(step) {
            acc = PeakLodBucket::merge_weighted(acc, acc_weight, level.buckets[last_bucket], 1);
            buckets_visited = buckets_visited.saturating_add(1);
        }

        out.push(acc);
    }

    PeakQueryStats {
        selected_level: level_idx,
        columns_written: out.len(),
        buckets_visited,
    }
}
