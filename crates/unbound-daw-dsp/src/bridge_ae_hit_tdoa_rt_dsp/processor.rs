use super::types::{AeDspConfig, MAX_AE_CHANNELS, RtAeHitFrame, TdoaLocationEstimate};

pub struct BridgeAeHitTdoaRtProcessor {
    config: AeDspConfig,
    in_hit: [bool; MAX_AE_CHANNELS],
    hit_start: [u64; MAX_AE_CHANNELS],
    hit_peak_sample: [u64; MAX_AE_CHANNELS],
    hit_last_cross: [u64; MAX_AE_CHANNELS],
    hit_peak_v: [f64; MAX_AE_CHANNELS],
    hit_energy_acc: [f64; MAX_AE_CHANNELS],
    hit_counts: [u32; MAX_AE_CHANNELS],
    lockout_until: [u64; MAX_AE_CHANNELS],
    sample_cursor: u64,
}

impl BridgeAeHitTdoaRtProcessor {
    pub fn new(config: AeDspConfig) -> Self {
        Self {
            config,
            in_hit: [false; MAX_AE_CHANNELS],
            hit_start: [0; MAX_AE_CHANNELS],
            hit_peak_sample: [0; MAX_AE_CHANNELS],
            hit_last_cross: [0; MAX_AE_CHANNELS],
            hit_peak_v: [0.0; MAX_AE_CHANNELS],
            hit_energy_acc: [0.0; MAX_AE_CHANNELS],
            hit_counts: [0; MAX_AE_CHANNELS],
            lockout_until: [0; MAX_AE_CHANNELS],
            sample_cursor: 0,
        }
    }

    pub fn reset(&mut self) {
        self.in_hit = [false; MAX_AE_CHANNELS];
        self.hit_start = [0; MAX_AE_CHANNELS];
        self.hit_peak_sample = [0; MAX_AE_CHANNELS];
        self.hit_last_cross = [0; MAX_AE_CHANNELS];
        self.hit_peak_v = [0.0; MAX_AE_CHANNELS];
        self.hit_energy_acc = [0.0; MAX_AE_CHANNELS];
        self.hit_counts = [0; MAX_AE_CHANNELS];
        self.lockout_until = [0; MAX_AE_CHANNELS];
        self.sample_cursor = 0;
    }

    pub fn process_sample_no_alloc(
        &mut self,
        ch_samples: &[f32; MAX_AE_CHANNELS],
        out_hits: &mut [RtAeHitFrame; MAX_AE_CHANNELS],
    ) -> usize {
        let mut emitted = 0usize;
        let ch_count = self.config.active_channels.min(MAX_AE_CHANNELS);
        let dt_us = 1.0e6 / self.config.sample_rate_hz.max(1.0);
        for ch in 0..ch_count {
            out_hits[ch] = RtAeHitFrame::EMPTY;
            if self.sample_cursor < self.lockout_until[ch] {
                continue;
            }
            let mag = f64::from(ch_samples[ch]).abs();
            if mag >= self.config.hit_threshold_v {
                if !self.in_hit[ch] {
                    self.in_hit[ch] = true;
                    self.hit_start[ch] = self.sample_cursor;
                    self.hit_peak_sample[ch] = self.sample_cursor;
                    self.hit_peak_v[ch] = mag;
                    self.hit_energy_acc[ch] = mag * mag;
                    self.hit_counts[ch] = 1;
                } else {
                    self.hit_counts[ch] = self.hit_counts[ch].saturating_add(1);
                    self.hit_energy_acc[ch] += mag * mag;
                    if mag > self.hit_peak_v[ch] {
                        self.hit_peak_v[ch] = mag;
                        self.hit_peak_sample[ch] = self.sample_cursor;
                    }
                }
                self.hit_last_cross[ch] = self.sample_cursor;
            } else if self.in_hit[ch]
                && self.sample_cursor.saturating_sub(self.hit_last_cross[ch])
                    >= u64::from(self.config.hdt_samples)
            {
                let rise_samples = self.hit_peak_sample[ch].saturating_sub(self.hit_start[ch]);
                let dur_samples = self.hit_last_cross[ch]
                    .saturating_sub(self.hit_start[ch])
                    .max(1);
                let peak_db = 20.0 * (self.hit_peak_v[ch].max(1.0e-6) / 1.0e-6).log10();
                out_hits[ch] = RtAeHitFrame {
                    valid: true,
                    channel_idx: ch as u8,
                    peak_v: self.hit_peak_v[ch],
                    peak_db,
                    rise_time_us: rise_samples as f64 * dt_us,
                    duration_us: dur_samples as f64 * dt_us,
                    ring_counts: self.hit_counts[ch],
                    abs_energy_aj: self.hit_energy_acc[ch] * dt_us * 1.0e6,
                    arrival_sample: self.hit_start[ch],
                };
                self.in_hit[ch] = false;
                self.lockout_until[ch] = self
                    .sample_cursor
                    .saturating_add(u64::from(self.config.hlt_samples));
                emitted += 1;
            }
        }
        for slot in out_hits.iter_mut().skip(ch_count) {
            *slot = RtAeHitFrame::EMPTY;
        }
        self.sample_cursor = self.sample_cursor.saturating_add(1);
        emitted
    }

    pub fn localize_1d_tdoa_pair(
        &self,
        ch_a: usize,
        t_a_s: f64,
        ch_b: usize,
        t_b_s: f64,
    ) -> TdoaLocationEstimate {
        if ch_a >= MAX_AE_CHANNELS || ch_b >= MAX_AE_CHANNELS || ch_a == ch_b {
            return TdoaLocationEstimate::INVALID;
        }
        let x_a = self.config.sensor_positions_m[ch_a];
        let x_b = self.config.sensor_positions_m[ch_b];
        if !x_a.is_finite()
            || !x_b.is_finite()
            || !t_a_s.is_finite()
            || !t_b_s.is_finite()
            || !self.config.wave_speed_mps.is_finite()
            || self.config.wave_speed_mps <= 0.0
        {
            return TdoaLocationEstimate::INVALID;
        }
        let mid = 0.5 * (x_a + x_b);
        let dir = if x_b >= x_a { 1.0 } else { -1.0 };
        let dt_s = t_a_s - t_b_s;
        let offset = 0.5 * self.config.wave_speed_mps * dt_s * dir;
        let pos = mid + offset;
        let lo = x_a.min(x_b);
        let hi = x_a.max(x_b);
        let clamped = pos.clamp(lo, hi);
        let expected_dt =
            ((clamped - x_a).abs() - (clamped - x_b).abs()) / self.config.wave_speed_mps.max(1.0);
        TdoaLocationEstimate {
            valid: true,
            position_m: clamped,
            residual_ms: (dt_s - expected_dt).abs() * 1.0e3,
            pair_count: 1,
        }
    }
}
