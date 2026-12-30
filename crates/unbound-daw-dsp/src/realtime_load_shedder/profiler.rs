use crate::node_kind_cpu_weight;

use super::TrackCpuHotspot;

pub const HOTSPOT_WINDOW_SAMPLES: usize = 16;
const SUBNORMAL_FLOOR: f32 = 1.0e-18;
const EMA_ALPHA: f32 = 0.18;

#[must_use]
pub fn sanitize_f32(value: f32) -> f32 {
    if !value.is_finite() || value.abs() < SUBNORMAL_FLOOR {
        0.0
    } else {
        value
    }
}

#[must_use]
pub fn sanitize_non_negative_f32(value: f32) -> f32 {
    let clean = sanitize_f32(value);
    if clean < 0.0 { 0.0 } else { clean }
}

#[must_use]
pub fn seed_static_weight_from_node_kinds(node_kinds: &[&str]) -> f32 {
    let mut sum = 0.0_f64;
    for kind in node_kinds {
        sum += node_kind_cpu_weight(kind);
    }
    sanitize_non_negative_f32(sum as f32)
}

#[derive(Debug, Clone, Copy)]
pub struct TrackHotspotSlot {
    pub active: bool,
    pub track_id: u64,
    pub static_weight: f32,
    pub ema_block_us: f32,
    pub last_block_us: f32,
    pub p99_block_us: f32,
    pub pdc_samples: u32,
    pub frozen: bool,
    pub window: [f32; HOTSPOT_WINDOW_SAMPLES],
    pub window_cursor: usize,
    pub window_len: usize,
}

impl TrackHotspotSlot {
    pub const EMPTY: Self = Self {
        active: false,
        track_id: 0,
        static_weight: 0.0,
        ema_block_us: 0.0,
        last_block_us: 0.0,
        p99_block_us: 0.0,
        pdc_samples: 0,
        frozen: false,
        window: [0.0; HOTSPOT_WINDOW_SAMPLES],
        window_cursor: 0,
        window_len: 0,
    };

    pub fn configure(&mut self, track_id: u64, static_weight: f32, frozen: bool) {
        self.active = track_id != 0;
        self.track_id = track_id;
        self.static_weight = sanitize_non_negative_f32(static_weight);
        self.frozen = frozen;
    }

    pub fn record_block_rt(&mut self, track_id: u64, elapsed_us: f32, pdc_samples: u32) {
        let clean_us = sanitize_non_negative_f32(elapsed_us);
        if self.track_id != track_id {
            self.window = [0.0; HOTSPOT_WINDOW_SAMPLES];
            self.window_cursor = 0;
            self.window_len = 0;
            self.ema_block_us = clean_us;
        } else if self.window_len == 0 {
            self.ema_block_us = clean_us;
        } else {
            self.ema_block_us = sanitize_non_negative_f32(
                self.ema_block_us * (1.0 - EMA_ALPHA) + clean_us * EMA_ALPHA,
            );
        }
        self.active = true;
        self.track_id = track_id;
        self.last_block_us = clean_us;
        self.pdc_samples = pdc_samples;
        self.window[self.window_cursor] = clean_us;
        self.window_cursor = (self.window_cursor + 1) % HOTSPOT_WINDOW_SAMPLES;
        if self.window_len < HOTSPOT_WINDOW_SAMPLES {
            self.window_len += 1;
        }
        self.p99_block_us = self.compute_p99_no_alloc();
    }

    #[must_use]
    pub fn compute_p99_no_alloc(&self) -> f32 {
        if self.window_len == 0 {
            return 0.0;
        }
        let mut sorted = [0.0_f32; HOTSPOT_WINDOW_SAMPLES];
        let mut i = 0;
        while i < self.window_len {
            let val = self.window[i];
            let mut j = i;
            while j > 0 && sorted[j - 1] > val {
                sorted[j] = sorted[j - 1];
                j -= 1;
            }
            sorted[j] = val;
            i += 1;
        }
        let idx = ((self.window_len - 1) * 99) / 100;
        let p99_idx = idx.min(self.window_len - 1);
        sanitize_non_negative_f32(sorted[p99_idx])
    }

    #[must_use]
    pub fn to_hotspot(&self, total_budget_us: f32) -> TrackCpuHotspot {
        let safe_budget = sanitize_non_negative_f32(total_budget_us).max(1.0);
        let cpu_share_pct = sanitize_non_negative_f32((self.ema_block_us / safe_budget) * 100.0);
        let pdc_bonus = sanitize_non_negative_f32((self.pdc_samples as f32) * 0.02);
        let freeze_priority_score = if self.frozen {
            0.0
        } else {
            sanitize_non_negative_f32(
                self.ema_block_us * 0.65
                    + self.p99_block_us * 0.35
                    + self.static_weight * 40.0
                    + pdc_bonus,
            )
        };
        TrackCpuHotspot {
            track_id: self.track_id,
            static_weight: self.static_weight,
            ema_block_us: self.ema_block_us,
            p99_block_us: self.p99_block_us,
            cpu_share_pct,
            pdc_samples: self.pdc_samples,
            frozen: self.frozen,
            freeze_priority_score,
        }
    }
}
