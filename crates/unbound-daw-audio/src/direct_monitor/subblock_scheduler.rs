use thiserror::Error;

pub const AUTOMATION_GRID_FRAMES: u64 = 8;
pub const MAX_SUBBLOCKS_PER_CALLBACK: usize = 64;
pub const DEFAULT_MAX_SUBBLOCK_FRAMES: usize = 64;
pub const CALLBACK_HISTOGRAM_BUCKETS: usize = 128;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SchedulerError {
    #[error("invalid max subblock frames: {0}")]
    InvalidMaxSubblockFrames(usize),
    #[error("invalid automation grid frames: {0}")]
    InvalidAutomationGrid(u64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SubblockSlice {
    pub offset: usize,
    pub len: usize,
    pub abs_start_frame: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ScheduleOutcome {
    pub callback_frames: usize,
    pub subblocks_executed: usize,
    pub abs_start_frame: u64,
    pub abs_end_frame: u64,
    pub max_subblock_len: usize,
}

#[derive(Debug, Clone, Copy)]
pub struct SubblockTimingStats {
    buckets: [u64; CALLBACK_HISTOGRAM_BUCKETS],
    bucket_width_us: f64,
    total_samples: u64,
    min_us: f64,
    max_us: f64,
    sum_us: f64,
}

impl SubblockTimingStats {
    pub const fn new(bucket_width_us: f64) -> Self {
        Self {
            buckets: [0; CALLBACK_HISTOGRAM_BUCKETS],
            bucket_width_us: if bucket_width_us > 0.0 {
                bucket_width_us
            } else {
                1.0
            },
            total_samples: 0,
            min_us: f64::INFINITY,
            max_us: 0.0,
            sum_us: 0.0,
        }
    }

    pub fn record_us(&mut self, elapsed_us: f64) {
        let sanitized = if elapsed_us.is_finite() && elapsed_us >= 0.0 {
            elapsed_us
        } else {
            0.0
        };
        let raw_idx = (sanitized / self.bucket_width_us).floor() as usize;
        let idx = raw_idx.min(CALLBACK_HISTOGRAM_BUCKETS - 1);
        self.buckets[idx] = self.buckets[idx].saturating_add(1);
        self.total_samples = self.total_samples.saturating_add(1);
        if sanitized < self.min_us {
            self.min_us = sanitized;
        }
        if sanitized > self.max_us {
            self.max_us = sanitized;
        }
        self.sum_us += sanitized;
    }

    pub fn percentile_us(&self, percentile: f64) -> f64 {
        if self.total_samples == 0 {
            return 0.0;
        }
        let clamped = percentile.clamp(0.0, 100.0);
        let rank = ((clamped / 100.0) * (self.total_samples as f64)).ceil() as u64;
        let target = rank.max(1);
        let mut cumulative = 0u64;
        for (idx, &count) in self.buckets.iter().enumerate() {
            cumulative = cumulative.saturating_add(count);
            if cumulative >= target {
                return ((idx as f64) + 1.0) * self.bucket_width_us;
            }
        }
        self.max_us
    }

    pub fn p50_us(&self) -> f64 {
        self.percentile_us(50.0)
    }

    pub fn p95_us(&self) -> f64 {
        self.percentile_us(95.0)
    }

    pub fn p99_us(&self) -> f64 {
        self.percentile_us(99.0)
    }

    pub const fn max_us(&self) -> f64 {
        self.max_us
    }

    pub const fn total_samples(&self) -> u64 {
        self.total_samples
    }

    pub fn mean_us(&self) -> f64 {
        if self.total_samples == 0 {
            0.0
        } else {
            self.sum_us / (self.total_samples as f64)
        }
    }

    pub fn reset(&mut self) {
        self.buckets = [0; CALLBACK_HISTOGRAM_BUCKETS];
        self.total_samples = 0;
        self.min_us = f64::INFINITY;
        self.max_us = 0.0;
        self.sum_us = 0.0;
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SubblockScheduler {
    max_subblock_frames: usize,
    automation_grid_frames: u64,
    absolute_frame: u64,
    total_callbacks: u64,
    max_frames_per_callback_seen: usize,
    min_frames_per_callback_seen: usize,
}

impl SubblockScheduler {
    pub fn new(
        max_subblock_frames: usize,
        automation_grid_frames: u64,
    ) -> Result<Self, SchedulerError> {
        if max_subblock_frames == 0 {
            return Err(SchedulerError::InvalidMaxSubblockFrames(
                max_subblock_frames,
            ));
        }
        if automation_grid_frames == 0 {
            return Err(SchedulerError::InvalidAutomationGrid(
                automation_grid_frames,
            ));
        }
        Ok(Self {
            max_subblock_frames,
            automation_grid_frames,
            absolute_frame: 0,
            total_callbacks: 0,
            max_frames_per_callback_seen: 0,
            min_frames_per_callback_seen: usize::MAX,
        })
    }

    pub const fn standard() -> Self {
        Self {
            max_subblock_frames: DEFAULT_MAX_SUBBLOCK_FRAMES,
            automation_grid_frames: AUTOMATION_GRID_FRAMES,
            absolute_frame: 0,
            total_callbacks: 0,
            max_frames_per_callback_seen: 0,
            min_frames_per_callback_seen: usize::MAX,
        }
    }

    pub fn set_max_subblock_frames(
        &mut self,
        max_subblock_frames: usize,
    ) -> Result<(), SchedulerError> {
        if max_subblock_frames == 0 {
            return Err(SchedulerError::InvalidMaxSubblockFrames(
                max_subblock_frames,
            ));
        }
        self.max_subblock_frames = max_subblock_frames;
        Ok(())
    }

    pub const fn absolute_frame(&self) -> u64 {
        self.absolute_frame
    }

    pub fn set_absolute_frame(&mut self, abs_frame: u64) {
        self.absolute_frame = abs_frame;
    }

    pub const fn total_callbacks(&self) -> u64 {
        self.total_callbacks
    }

    pub const fn max_subblock_frames(&self) -> usize {
        self.max_subblock_frames
    }

    pub fn plan_slices(
        &self,
        callback_frames: usize,
        out_slices: &mut [SubblockSlice; MAX_SUBBLOCKS_PER_CALLBACK],
    ) -> usize {
        if callback_frames == 0 {
            return 0;
        }
        let target_chunk = callback_frames.min(self.max_subblock_frames);
        let mut remaining = callback_frames;
        let mut offset = 0usize;
        let mut abs_cursor = self.absolute_frame;
        let mut count = 0usize;

        while remaining > 0 && count < MAX_SUBBLOCKS_PER_CALLBACK {
            let mut len = remaining.min(target_chunk);
            if count + 1 == MAX_SUBBLOCKS_PER_CALLBACK {
                len = remaining;
            } else {
                let grid_rem = (self.automation_grid_frames
                    - (abs_cursor % self.automation_grid_frames))
                    as usize;
                if grid_rem > 0 && grid_rem < len && count + 2 < MAX_SUBBLOCKS_PER_CALLBACK {
                    len = grid_rem;
                }
            }
            out_slices[count] = SubblockSlice {
                offset,
                len,
                abs_start_frame: abs_cursor,
            };
            offset += len;
            abs_cursor = abs_cursor.saturating_add(len as u64);
            remaining -= len;
            count += 1;
        }
        count
    }

    pub fn process_callback<F>(
        &mut self,
        callback_frames: usize,
        mut render_slice: F,
    ) -> ScheduleOutcome
    where
        F: FnMut(SubblockSlice),
    {
        let start = self.absolute_frame;
        if callback_frames == 0 {
            return ScheduleOutcome {
                callback_frames: 0,
                subblocks_executed: 0,
                abs_start_frame: start,
                abs_end_frame: start,
                max_subblock_len: 0,
            };
        }

        let mut slices = [SubblockSlice::default(); MAX_SUBBLOCKS_PER_CALLBACK];
        let count = self.plan_slices(callback_frames, &mut slices);
        let mut max_subblock_len = 0usize;

        for slice in &slices[..count] {
            if slice.len > max_subblock_len {
                max_subblock_len = slice.len;
            }
            render_slice(*slice);
        }

        self.absolute_frame = self.absolute_frame.saturating_add(callback_frames as u64);
        self.total_callbacks = self.total_callbacks.saturating_add(1);
        if callback_frames > self.max_frames_per_callback_seen {
            self.max_frames_per_callback_seen = callback_frames;
        }
        if callback_frames < self.min_frames_per_callback_seen {
            self.min_frames_per_callback_seen = callback_frames;
        }

        ScheduleOutcome {
            callback_frames,
            subblocks_executed: count,
            abs_start_frame: start,
            abs_end_frame: self.absolute_frame,
            max_subblock_len,
        }
    }

    pub const fn max_frames_per_callback_seen(&self) -> usize {
        self.max_frames_per_callback_seen
    }

    pub const fn min_frames_per_callback_seen(&self) -> usize {
        if self.total_callbacks == 0 {
            0
        } else {
            self.min_frames_per_callback_seen
        }
    }
}
