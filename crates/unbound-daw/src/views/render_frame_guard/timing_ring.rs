pub const FRAME_TIMING_RING_CAPACITY: usize = 120;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct FrameSample {
    pub frame_time_ms: f32,
    pub primitive_count: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct FrameTimingStats {
    pub sample_count: usize,
    pub p50_ms: f32,
    pub p95_ms: f32,
    pub p99_ms: f32,
    pub avg_ms: f32,
    pub measured_fps: f32,
    pub max_primitives: u32,
    pub avg_primitives: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameTimingRing {
    samples: [FrameSample; FRAME_TIMING_RING_CAPACITY],
    write_index: usize,
    len: usize,
    total_recorded: u64,
}

impl Default for FrameTimingRing {
    fn default() -> Self {
        Self::new()
    }
}

impl FrameTimingRing {
    pub const fn new() -> Self {
        Self {
            samples: [FrameSample {
                frame_time_ms: 0.0,
                primitive_count: 0,
            }; FRAME_TIMING_RING_CAPACITY],
            write_index: 0,
            len: 0,
            total_recorded: 0,
        }
    }

    pub const fn capacity(&self) -> usize {
        FRAME_TIMING_RING_CAPACITY
    }

    pub const fn len(&self) -> usize {
        self.len
    }

    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub const fn total_recorded(&self) -> u64 {
        self.total_recorded
    }

    pub fn record_frame(&mut self, frame_time_ms: f32, primitive_count: u32) {
        let sanitized_ms = if frame_time_ms.is_finite() && frame_time_ms >= 0.0 {
            frame_time_ms
        } else {
            0.0
        };
        if let Some(slot) = self.samples.get_mut(self.write_index) {
            *slot = FrameSample {
                frame_time_ms: sanitized_ms,
                primitive_count,
            };
        }
        self.write_index = (self.write_index + 1) % FRAME_TIMING_RING_CAPACITY;
        if self.len < FRAME_TIMING_RING_CAPACITY {
            self.len += 1;
        }
        self.total_recorded = self.total_recorded.saturating_add(1);
    }

    pub fn latest(&self) -> Option<FrameSample> {
        if self.len == 0 {
            return None;
        }
        let idx = if self.write_index == 0 {
            FRAME_TIMING_RING_CAPACITY - 1
        } else {
            self.write_index - 1
        };
        self.samples.get(idx).copied()
    }

    pub fn reset(&mut self) {
        self.samples = [FrameSample {
            frame_time_ms: 0.0,
            primitive_count: 0,
        }; FRAME_TIMING_RING_CAPACITY];
        self.write_index = 0;
        self.len = 0;
        self.total_recorded = 0;
    }

    pub fn stats(&self) -> FrameTimingStats {
        if self.len == 0 {
            return FrameTimingStats::default();
        }

        let mut sorted = [0.0_f32; FRAME_TIMING_RING_CAPACITY];
        let mut sum_ms: f64 = 0.0;
        let mut sum_primitives: u64 = 0;
        let mut max_primitives: u32 = 0;

        let start = if self.len < FRAME_TIMING_RING_CAPACITY {
            0
        } else {
            self.write_index
        };

        for offset in 0..self.len {
            let ring_idx = (start + offset) % FRAME_TIMING_RING_CAPACITY;
            let sample = self.samples.get(ring_idx).copied().unwrap_or_default();
            if let Some(dst) = sorted.get_mut(offset) {
                *dst = sample.frame_time_ms;
            }
            sum_ms += f64::from(sample.frame_time_ms);
            sum_primitives = sum_primitives.saturating_add(u64::from(sample.primitive_count));
            if sample.primitive_count > max_primitives {
                max_primitives = sample.primitive_count;
            }
        }

        let active = sorted.get_mut(..self.len).unwrap_or(&mut []);
        active.sort_by(f32::total_cmp);

        let avg_ms = (sum_ms / (self.len as f64)) as f32;
        let measured_fps = if avg_ms > 0.0 && avg_ms.is_finite() {
            1000.0 / avg_ms
        } else {
            0.0
        };
        let avg_primitives = (sum_primitives / (self.len as u64)) as u32;

        FrameTimingStats {
            sample_count: self.len,
            p50_ms: percentile_nearest_rank(active, 50),
            p95_ms: percentile_nearest_rank(active, 95),
            p99_ms: percentile_nearest_rank(active, 99),
            avg_ms,
            measured_fps,
            max_primitives,
            avg_primitives,
        }
    }
}

fn percentile_nearest_rank(sorted: &[f32], percentile: usize) -> f32 {
    if sorted.is_empty() {
        return 0.0;
    }
    let count = sorted.len();
    let rank = (percentile.saturating_mul(count)).div_ceil(100);
    let idx = rank.saturating_sub(1).min(count - 1);
    sorted.get(idx).copied().unwrap_or(0.0)
}
