use super::multiband_detector::{BAND_COUNT, DB_FLOOR};

pub const TELEMETRY_WAVEFORM_BUCKETS: usize = 64;
pub const TELEMETRY_HIT_RING_CAPACITY: usize = 32;
pub const TELEMETRY_SLOT_COUNT: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TelemetryHitMarker {
    pub sample_pos: u64,
    pub peak_dbfs: f32,
    pub velocity: u8,
    pub suppressed_by_bleed: bool,
    pub bleed_confidence: f32,
    pub estimated_lag_samples: f32,
}

impl Default for TelemetryHitMarker {
    fn default() -> Self {
        Self {
            sample_pos: 0,
            peak_dbfs: DB_FLOOR as f32,
            velocity: 0,
            suppressed_by_bleed: false,
            bleed_confidence: 0.0,
            estimated_lag_samples: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrumTriggerTelemetryFrame {
    pub sample_cursor: u64,
    pub waveform_min: [f32; TELEMETRY_WAVEFORM_BUCKETS],
    pub waveform_max: [f32; TELEMETRY_WAVEFORM_BUCKETS],
    pub waveform_write_idx: usize,
    pub hit_ring: [TelemetryHitMarker; TELEMETRY_HIT_RING_CAPACITY],
    pub hit_write_idx: usize,
    pub hit_total_count: u64,
    pub bleed_suppressed_count: u64,
    pub bleed_floor_db: f32,
    pub band_energies_db: [f32; BAND_COUNT],
    pub phase_correlation: f32,
    pub estimated_lag_samples: f32,
    pub phase_locked: bool,
    pub slot_levels_db: [f32; TELEMETRY_SLOT_COUNT],
    pub slot_active_velocity_layer: [u8; TELEMETRY_SLOT_COUNT],
    pub slot_active_rr_index: [u8; TELEMETRY_SLOT_COUNT],
    pub active_voice_count: u8,
}

impl Default for DrumTriggerTelemetryFrame {
    fn default() -> Self {
        Self {
            sample_cursor: 0,
            waveform_min: [0.0; TELEMETRY_WAVEFORM_BUCKETS],
            waveform_max: [0.0; TELEMETRY_WAVEFORM_BUCKETS],
            waveform_write_idx: 0,
            hit_ring: [TelemetryHitMarker::default(); TELEMETRY_HIT_RING_CAPACITY],
            hit_write_idx: 0,
            hit_total_count: 0,
            bleed_suppressed_count: 0,
            bleed_floor_db: DB_FLOOR as f32,
            band_energies_db: [DB_FLOOR as f32; BAND_COUNT],
            phase_correlation: 1.0,
            estimated_lag_samples: 0.0,
            phase_locked: false,
            slot_levels_db: [DB_FLOOR as f32; TELEMETRY_SLOT_COUNT],
            slot_active_velocity_layer: [0; TELEMETRY_SLOT_COUNT],
            slot_active_rr_index: [0; TELEMETRY_SLOT_COUNT],
            active_voice_count: 0,
        }
    }
}

impl DrumTriggerTelemetryFrame {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    #[inline]
    pub fn push_waveform_bucket(&mut self, min_val: f32, max_val: f32) {
        let idx = self.waveform_write_idx % TELEMETRY_WAVEFORM_BUCKETS;
        self.waveform_min[idx] = if min_val.is_finite() { min_val } else { 0.0 };
        self.waveform_max[idx] = if max_val.is_finite() { max_val } else { 0.0 };
        self.waveform_write_idx = (idx + 1) % TELEMETRY_WAVEFORM_BUCKETS;
    }

    #[inline]
    pub fn push_hit(&mut self, marker: TelemetryHitMarker) {
        let idx = self.hit_write_idx % TELEMETRY_HIT_RING_CAPACITY;
        self.hit_ring[idx] = marker;
        self.hit_write_idx = (idx + 1) % TELEMETRY_HIT_RING_CAPACITY;
        if marker.suppressed_by_bleed {
            self.bleed_suppressed_count = self.bleed_suppressed_count.saturating_add(1);
        } else {
            self.hit_total_count = self.hit_total_count.saturating_add(1);
        }
    }
}
