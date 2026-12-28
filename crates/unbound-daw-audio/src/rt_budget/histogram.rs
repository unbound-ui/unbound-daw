pub const HISTOGRAM_BUCKET_COUNT: usize = 128;

const BAND0_END: usize = 32;
const BAND1_END: usize = 64;
const BAND2_END: usize = 96;
const OVERFLOW_BUCKET: usize = HISTOGRAM_BUCKET_COUNT - 1;

const BAND0_STEP_US: f64 = 25.0;
const BAND1_BASE_US: f64 = 800.0;
const BAND1_STEP_US: f64 = 100.0;
const BAND2_BASE_US: f64 = 4_000.0;
const BAND2_STEP_US: f64 = 500.0;
const BAND3_BASE_US: f64 = 20_000.0;
const BAND3_STEP_US: f64 = 2_000.0;
const OVERFLOW_BASE_US: f64 = 82_000.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CallbackDurationHistogram {
    buckets: [u64; HISTOGRAM_BUCKET_COUNT],
    total_samples: u64,
    min_us: f64,
    max_us: f64,
    sum_us: f64,
}

impl CallbackDurationHistogram {
    pub const fn new() -> Self {
        Self {
            buckets: [0; HISTOGRAM_BUCKET_COUNT],
            total_samples: 0,
            min_us: 0.0,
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
        let idx = bucket_index_for_us(sanitized);
        self.buckets[idx] = self.buckets[idx].saturating_add(1);
        if self.total_samples == 0 {
            self.min_us = sanitized;
            self.max_us = sanitized;
        } else {
            if sanitized < self.min_us {
                self.min_us = sanitized;
            }
            if sanitized > self.max_us {
                self.max_us = sanitized;
            }
        }
        self.total_samples = self.total_samples.saturating_add(1);
        self.sum_us += sanitized;
    }

    pub fn percentile_us(&self, percentile: f64) -> f64 {
        if self.total_samples == 0 {
            return 0.0;
        }
        let clamped_pct = if percentile.is_finite() {
            percentile.clamp(0.0, 100.0)
        } else {
            0.0
        };
        if clamped_pct <= 0.0 {
            return self.min_us;
        }
        if clamped_pct >= 100.0 {
            return self.max_us;
        }

        let raw_rank = ((self.total_samples as f64) * (clamped_pct / 100.0)).ceil() as u64;
        let target_rank = raw_rank.clamp(1, self.total_samples);

        let mut cumulative = 0_u64;
        for (idx, &count) in self.buckets.iter().enumerate() {
            if count == 0 {
                continue;
            }
            let prev_cumulative = cumulative;
            cumulative = cumulative.saturating_add(count);
            if cumulative >= target_rank {
                if idx == OVERFLOW_BUCKET {
                    return self.max_us;
                }
                let (low_us, high_us) = bucket_bounds_us(idx);
                let within_bucket = (target_rank - prev_cumulative) as f64 / (count as f64);
                let interpolated = low_us + (high_us - low_us) * within_bucket;
                return interpolated.clamp(self.min_us, self.max_us);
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

    pub const fn min_us(&self) -> f64 {
        if self.total_samples == 0 {
            0.0
        } else {
            self.min_us
        }
    }

    pub const fn max_us(&self) -> f64 {
        self.max_us
    }

    pub fn mean_us(&self) -> f64 {
        if self.total_samples == 0 {
            0.0
        } else {
            self.sum_us / (self.total_samples as f64)
        }
    }

    pub const fn sample_count(&self) -> u64 {
        self.total_samples
    }

    pub const fn bucket_counts(&self) -> &[u64; HISTOGRAM_BUCKET_COUNT] {
        &self.buckets
    }

    pub fn reset(&mut self) {
        self.buckets = [0; HISTOGRAM_BUCKET_COUNT];
        self.total_samples = 0;
        self.min_us = 0.0;
        self.max_us = 0.0;
        self.sum_us = 0.0;
    }
}

impl Default for CallbackDurationHistogram {
    fn default() -> Self {
        Self::new()
    }
}

fn bucket_index_for_us(us: f64) -> usize {
    if us < BAND1_BASE_US {
        let offset = (us / BAND0_STEP_US) as usize;
        offset.min(BAND0_END - 1)
    } else if us < BAND2_BASE_US {
        let offset = ((us - BAND1_BASE_US) / BAND1_STEP_US) as usize;
        (BAND0_END + offset).min(BAND1_END - 1)
    } else if us < BAND3_BASE_US {
        let offset = ((us - BAND2_BASE_US) / BAND2_STEP_US) as usize;
        (BAND1_END + offset).min(BAND2_END - 1)
    } else if us < OVERFLOW_BASE_US {
        let offset = ((us - BAND3_BASE_US) / BAND3_STEP_US) as usize;
        (BAND2_END + offset).min(OVERFLOW_BUCKET - 1)
    } else {
        OVERFLOW_BUCKET
    }
}

fn bucket_bounds_us(idx: usize) -> (f64, f64) {
    if idx < BAND0_END {
        let low = (idx as f64) * BAND0_STEP_US;
        (low, low + BAND0_STEP_US)
    } else if idx < BAND1_END {
        let low = BAND1_BASE_US + ((idx - BAND0_END) as f64) * BAND1_STEP_US;
        (low, low + BAND1_STEP_US)
    } else if idx < BAND2_END {
        let low = BAND2_BASE_US + ((idx - BAND1_END) as f64) * BAND2_STEP_US;
        (low, low + BAND2_STEP_US)
    } else if idx < OVERFLOW_BUCKET {
        let low = BAND3_BASE_US + ((idx - BAND2_END) as f64) * BAND3_STEP_US;
        (low, low + BAND3_STEP_US)
    } else {
        (OVERFLOW_BASE_US, OVERFLOW_BASE_US)
    }
}
