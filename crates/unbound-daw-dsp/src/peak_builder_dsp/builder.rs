use thiserror::Error;
use unbound_daw_core::peak_pyramid::{
    PEAK_LOD_BUCKET_SIZES, PEAK_LOD_LEVELS, PeakContentFingerprint, PeakLodBucket, PeakLodLevel,
    PeakPyramid, PeakPyramidError,
};

use crate::smoother::DENORMAL_FLUSH_THRESHOLD;

pub const DEFAULT_PEAK_CHUNK_FRAMES: usize = 65_536;
const LOD_DECIMATION_RATIO: usize = 4;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum PeakBuilderError {
    #[error("采样率必须大于零")]
    InvalidSampleRate,
    #[error("左右声道分块长度不一致：left={left_len}, right={right_len}")]
    MismatchedChannelLengths { left_len: usize, right_len: usize },
    #[error("构建器已完成封口，无法继续写入")]
    AlreadyFinished,
    #[error(transparent)]
    Pyramid(#[from] PeakPyramidError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PeakBuilderConfig {
    pub fingerprint: PeakContentFingerprint,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub expected_total_frames: u64,
}

impl PeakBuilderConfig {
    #[must_use]
    pub const fn new(
        fingerprint: PeakContentFingerprint,
        sample_rate_hz: u32,
        channels: u16,
        expected_total_frames: u64,
    ) -> Self {
        Self {
            fingerprint,
            sample_rate_hz,
            channels,
            expected_total_frames,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PeakBuildProgress {
    pub processed_frames: u64,
    pub expected_total_frames: u64,
    pub ratio: f32,
    pub completed: bool,
}

#[must_use]
pub fn sanitize_peak_sample(sample: f32) -> f32 {
    if !sample.is_finite() {
        return 0.0;
    }
    if sample.abs() < DENORMAL_FLUSH_THRESHOLD as f32 {
        return 0.0;
    }
    sample
}

#[derive(Debug, Clone, Copy)]
struct BucketAccumulator {
    min_l: f32,
    max_l: f32,
    sum_sq_l: f64,
    min_r: f32,
    max_r: f32,
    sum_sq_r: f64,
    frames: u64,
    sub_items: usize,
}

impl BucketAccumulator {
    const fn empty() -> Self {
        Self {
            min_l: f32::INFINITY,
            max_l: f32::NEG_INFINITY,
            sum_sq_l: 0.0,
            min_r: f32::INFINITY,
            max_r: f32::NEG_INFINITY,
            sum_sq_r: 0.0,
            frames: 0,
            sub_items: 0,
        }
    }

    fn push_sample(&mut self, left: f32, right: f32) {
        let l = sanitize_peak_sample(left);
        let r = sanitize_peak_sample(right);
        if self.frames == 0 {
            self.min_l = l;
            self.max_l = l;
            self.min_r = r;
            self.max_r = r;
        } else {
            self.min_l = self.min_l.min(l);
            self.max_l = self.max_l.max(l);
            self.min_r = self.min_r.min(r);
            self.max_r = self.max_r.max(r);
        }
        let lf = f64::from(l);
        let rf = f64::from(r);
        self.sum_sq_l += lf * lf;
        self.sum_sq_r += rf * rf;
        self.frames = self.frames.saturating_add(1);
        self.sub_items = self.sub_items.saturating_add(1);
    }

    fn push_child(&mut self, child: &Self) {
        if child.frames == 0 {
            return;
        }
        if self.frames == 0 {
            self.min_l = child.min_l;
            self.max_l = child.max_l;
            self.min_r = child.min_r;
            self.max_r = child.max_r;
        } else {
            self.min_l = self.min_l.min(child.min_l);
            self.max_l = self.max_l.max(child.max_l);
            self.min_r = self.min_r.min(child.min_r);
            self.max_r = self.max_r.max(child.max_r);
        }
        self.sum_sq_l += child.sum_sq_l;
        self.sum_sq_r += child.sum_sq_r;
        self.frames = self.frames.saturating_add(child.frames);
        self.sub_items = self.sub_items.saturating_add(1);
    }

    fn finalize_bucket(&self) -> PeakLodBucket {
        if self.frames == 0 {
            return PeakLodBucket::SILENCE;
        }
        let denom = self.frames as f64;
        let rms_l = (self.sum_sq_l / denom).max(0.0).sqrt() as f32;
        let rms_r = (self.sum_sq_r / denom).max(0.0).sqrt() as f32;
        PeakLodBucket {
            min_l: sanitize_peak_sample(self.min_l),
            max_l: sanitize_peak_sample(self.max_l),
            rms_l: sanitize_peak_sample(rms_l),
            min_r: sanitize_peak_sample(self.min_r),
            max_r: sanitize_peak_sample(self.max_r),
            rms_r: sanitize_peak_sample(rms_r),
        }
    }
}

#[derive(Debug, Clone)]
pub struct IncrementalPeakBuilder {
    config: PeakBuilderConfig,
    processed_frames: u64,
    finished: bool,
    levels: [Vec<PeakLodBucket>; PEAK_LOD_LEVELS],
    accumulators: [BucketAccumulator; PEAK_LOD_LEVELS],
}

impl IncrementalPeakBuilder {
    pub fn new(config: PeakBuilderConfig) -> Result<Self, PeakBuilderError> {
        if config.sample_rate_hz == 0 {
            return Err(PeakBuilderError::InvalidSampleRate);
        }
        if config.channels == 0 || config.channels > 8 {
            return Err(PeakBuilderError::Pyramid(
                PeakPyramidError::InvalidAudioFormat {
                    sample_rate_hz: config.sample_rate_hz,
                    channels: config.channels,
                },
            ));
        }

        let levels = core::array::from_fn(|idx| {
            let bucket_size = u64::from(PEAK_LOD_BUCKET_SIZES[idx]);
            let cap = if config.expected_total_frames > 0 {
                config
                    .expected_total_frames
                    .div_ceil(bucket_size)
                    .min(1_048_576) as usize
            } else {
                0
            };
            Vec::with_capacity(cap)
        });

        Ok(Self {
            config,
            processed_frames: 0,
            finished: false,
            levels,
            accumulators: [BucketAccumulator::empty(); PEAK_LOD_LEVELS],
        })
    }

    pub fn push_stereo_chunk(
        &mut self,
        left: &[f32],
        right: &[f32],
    ) -> Result<PeakBuildProgress, PeakBuilderError> {
        if self.finished {
            return Err(PeakBuilderError::AlreadyFinished);
        }
        if left.len() != right.len() {
            return Err(PeakBuilderError::MismatchedChannelLengths {
                left_len: left.len(),
                right_len: right.len(),
            });
        }

        let l0_bucket_frames = PEAK_LOD_BUCKET_SIZES[0] as usize;
        for (&l, &r) in left.iter().zip(right.iter()) {
            self.accumulators[0].push_sample(l, r);
            self.processed_frames = self.processed_frames.saturating_add(1);
            if self.accumulators[0].sub_items >= l0_bucket_frames {
                self.flush_completed_from_level(0);
            }
        }

        Ok(self.progress())
    }

    pub fn push_mono_chunk(&mut self, mono: &[f32]) -> Result<PeakBuildProgress, PeakBuilderError> {
        self.push_stereo_chunk(mono, mono)
    }

    #[must_use]
    pub fn progress(&self) -> PeakBuildProgress {
        let ratio = if self.finished {
            1.0
        } else if self.config.expected_total_frames == 0 {
            0.0
        } else {
            (self.processed_frames as f64 / self.config.expected_total_frames as f64)
                .clamp(0.0, 1.0) as f32
        };
        PeakBuildProgress {
            processed_frames: self.processed_frames,
            expected_total_frames: self.config.expected_total_frames,
            ratio,
            completed: self.finished,
        }
    }

    pub fn partial_snapshot(&self) -> Result<PeakPyramid, PeakBuilderError> {
        let mut temp_levels = self.levels.clone();
        let mut temp_accs = self.accumulators;
        Self::seal_tail_accumulators(&mut temp_levels, &mut temp_accs);
        let levels = core::array::from_fn(|idx| PeakLodLevel {
            bucket_frames: PEAK_LOD_BUCKET_SIZES[idx],
            buckets: core::mem::take(&mut temp_levels[idx]),
        });
        Ok(PeakPyramid::new(
            self.config.fingerprint,
            self.config.sample_rate_hz,
            self.config.channels,
            self.processed_frames,
            levels,
        )?)
    }

    pub fn finish(mut self) -> Result<PeakPyramid, PeakBuilderError> {
        if !self.finished {
            Self::seal_tail_accumulators(&mut self.levels, &mut self.accumulators);
            self.finished = true;
        }
        let levels = core::array::from_fn(|idx| PeakLodLevel {
            bucket_frames: PEAK_LOD_BUCKET_SIZES[idx],
            buckets: core::mem::take(&mut self.levels[idx]),
        });
        Ok(PeakPyramid::new(
            self.config.fingerprint,
            self.config.sample_rate_hz,
            self.config.channels,
            self.processed_frames,
            levels,
        )?)
    }

    fn flush_completed_from_level(&mut self, start_level: usize) {
        let mut level_idx = start_level;
        while level_idx < PEAK_LOD_LEVELS {
            let completed = self.accumulators[level_idx];
            self.levels[level_idx].push(completed.finalize_bucket());
            self.accumulators[level_idx] = BucketAccumulator::empty();

            let next_level = level_idx + 1;
            if next_level >= PEAK_LOD_LEVELS {
                break;
            }
            self.accumulators[next_level].push_child(&completed);
            if self.accumulators[next_level].sub_items < LOD_DECIMATION_RATIO {
                break;
            }
            level_idx = next_level;
        }
    }

    fn seal_tail_accumulators(
        levels: &mut [Vec<PeakLodBucket>; PEAK_LOD_LEVELS],
        accumulators: &mut [BucketAccumulator; PEAK_LOD_LEVELS],
    ) {
        for level_idx in 0..PEAK_LOD_LEVELS {
            if accumulators[level_idx].frames > 0 {
                let tail = accumulators[level_idx];
                levels[level_idx].push(tail.finalize_bucket());
                accumulators[level_idx] = BucketAccumulator::empty();
                let next_level = level_idx + 1;
                if next_level < PEAK_LOD_LEVELS {
                    accumulators[next_level].push_child(&tail);
                }
            }
        }
    }
}

pub fn build_peak_pyramid_offline(
    config: PeakBuilderConfig,
    left: &[f32],
    right: &[f32],
) -> Result<PeakPyramid, PeakBuilderError> {
    let mut builder = IncrementalPeakBuilder::new(config)?;
    builder.push_stereo_chunk(left, right)?;
    builder.finish()
}
