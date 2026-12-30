pub const TELEMETRY_RING_CAPACITY: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DuckingTelemetryFrame {
    pub key_level_db: f32,
    pub main_level_db: f32,
    pub gain_reduction_db: f32,
}

impl Default for DuckingTelemetryFrame {
    fn default() -> Self {
        Self {
            key_level_db: -60.0,
            main_level_db: -60.0,
            gain_reduction_db: 0.0,
        }
    }
}

impl DuckingTelemetryFrame {
    #[inline]
    pub fn sanitized(key_level_db: f32, main_level_db: f32, gain_reduction_db: f32) -> Self {
        Self {
            key_level_db: if key_level_db.is_finite() {
                key_level_db.clamp(-60.0, 0.0)
            } else {
                -60.0
            },
            main_level_db: if main_level_db.is_finite() {
                main_level_db.clamp(-60.0, 0.0)
            } else {
                -60.0
            },
            gain_reduction_db: if gain_reduction_db.is_finite() {
                gain_reduction_db.clamp(0.0, 36.0)
            } else {
                0.0
            },
        }
    }
}

#[derive(Debug, Clone)]
pub struct DuckingTelemetryRing {
    frames: [DuckingTelemetryFrame; TELEMETRY_RING_CAPACITY],
    write_idx: usize,
    len: usize,
    last_gain_reduction_db: f32,
    peak_gain_reduction_db: f32,
}

impl Default for DuckingTelemetryRing {
    fn default() -> Self {
        Self::new()
    }
}

impl DuckingTelemetryRing {
    pub const fn new() -> Self {
        Self {
            frames: [DuckingTelemetryFrame {
                key_level_db: -60.0,
                main_level_db: -60.0,
                gain_reduction_db: 0.0,
            }; TELEMETRY_RING_CAPACITY],
            write_idx: 0,
            len: 0,
            last_gain_reduction_db: 0.0,
            peak_gain_reduction_db: 0.0,
        }
    }

    #[inline]
    pub fn push(&mut self, frame: DuckingTelemetryFrame) {
        let clean = DuckingTelemetryFrame::sanitized(
            frame.key_level_db,
            frame.main_level_db,
            frame.gain_reduction_db,
        );
        self.frames[self.write_idx] = clean;
        self.write_idx = (self.write_idx + 1) % TELEMETRY_RING_CAPACITY;
        if self.len < TELEMETRY_RING_CAPACITY {
            self.len += 1;
        }
        self.last_gain_reduction_db = clean.gain_reduction_db;
        if clean.gain_reduction_db > self.peak_gain_reduction_db {
            self.peak_gain_reduction_db = clean.gain_reduction_db;
        }
    }

    pub const fn len(&self) -> usize {
        self.len
    }

    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub const fn capacity(&self) -> usize {
        TELEMETRY_RING_CAPACITY
    }

    pub const fn last_gain_reduction_db(&self) -> f32 {
        self.last_gain_reduction_db
    }

    pub const fn peak_gain_reduction_db(&self) -> f32 {
        self.peak_gain_reduction_db
    }

    pub fn reset_peak(&mut self) {
        self.peak_gain_reduction_db = 0.0;
    }

    pub fn clear(&mut self) {
        self.frames = [DuckingTelemetryFrame::default(); TELEMETRY_RING_CAPACITY];
        self.write_idx = 0;
        self.len = 0;
        self.last_gain_reduction_db = 0.0;
        self.peak_gain_reduction_db = 0.0;
    }

    pub fn copy_ordered_into(&self, dst: &mut [DuckingTelemetryFrame]) -> usize {
        let count = self.len.min(dst.len());
        if count == 0 {
            return 0;
        }
        let start = if self.len == TELEMETRY_RING_CAPACITY {
            (self.write_idx + TELEMETRY_RING_CAPACITY - count) % TELEMETRY_RING_CAPACITY
        } else {
            self.len - count
        };
        for (i, slot) in dst.iter_mut().take(count).enumerate() {
            let idx = (start + i) % TELEMETRY_RING_CAPACITY;
            *slot = self.frames[idx];
        }
        count
    }
}
