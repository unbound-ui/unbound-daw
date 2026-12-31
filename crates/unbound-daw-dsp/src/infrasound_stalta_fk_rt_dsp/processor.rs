use super::config::{
    InfrasoundDetectorConfig, MAX_ARRAY_CHANNELS, MAX_DELAY_BUFFER_LEN, MAX_RT_TRIGGER_CAPACITY,
    RtArrayTelemetry, RtInfrasoundTrigger, TriggerConfigError, validate_config,
};
use super::filters::{BiquadCoeffs, BiquadState, sanitize_sample};

const DEFAULT_SLOWNESS_S_PER_KM: f32 = 2.9;
const INITIAL_LTA_ENERGY: f32 = 1.0e-8;
const MIN_LTA_DENOM: f32 = 1.0e-12;
const CORR_WINDOW_LEN: usize = 32;
const CORR_MAX_LAG: usize = 16;

pub struct InfrasoundStaltaFkRt {
    config: InfrasoundDetectorConfig,
    hp_coeffs: BiquadCoeffs,
    lp_coeffs: BiquadCoeffs,
    hp_states: [BiquadState; MAX_ARRAY_CHANNELS],
    lp_states: [BiquadState; MAX_ARRAY_CHANNELS],
    sta_alpha: f32,
    lta_alpha: f32,
    sample_cursor: u64,
    sta_energy: f32,
    lta_energy: f32,
    in_trigger: bool,
    trigger_start_sample: u64,
    trigger_peak_ratio: f32,
    trigger_peak_amp: f32,
    last_azimuth_deg: f32,
    last_slowness_s_per_km: f32,
    last_coherence: f32,
    ring_head: usize,
    ring_tail: usize,
    ring_len: usize,
    dropped_triggers: u32,
    delay_cursor: usize,
    delay_lines: [[f32; MAX_DELAY_BUFFER_LEN]; MAX_ARRAY_CHANNELS],
    triggers: [RtInfrasoundTrigger; MAX_RT_TRIGGER_CAPACITY],
}

impl InfrasoundStaltaFkRt {
    pub fn new(config: InfrasoundDetectorConfig) -> Result<Self, TriggerConfigError> {
        validate_config(&config)?;
        let hp_coeffs = BiquadCoeffs::highpass(config.sample_rate_hz, config.bandpass_low_hz);
        let lp_coeffs = BiquadCoeffs::lowpass(config.sample_rate_hz, config.bandpass_high_hz);
        let sta_alpha = 1.0 / (config.sta_samples as f32);
        let lta_alpha = 1.0 / (config.lta_samples as f32);
        let empty = RtInfrasoundTrigger::empty();
        Ok(Self {
            config,
            hp_coeffs,
            lp_coeffs,
            hp_states: [BiquadState::default(); MAX_ARRAY_CHANNELS],
            lp_states: [BiquadState::default(); MAX_ARRAY_CHANNELS],
            sta_alpha,
            lta_alpha,
            sample_cursor: 0,
            sta_energy: 0.0,
            lta_energy: INITIAL_LTA_ENERGY,
            in_trigger: false,
            trigger_start_sample: 0,
            trigger_peak_ratio: 0.0,
            trigger_peak_amp: 0.0,
            last_azimuth_deg: 0.0,
            last_slowness_s_per_km: DEFAULT_SLOWNESS_S_PER_KM,
            last_coherence: 0.0,
            ring_head: 0,
            ring_tail: 0,
            ring_len: 0,
            dropped_triggers: 0,
            delay_cursor: 0,
            delay_lines: [[0.0; MAX_DELAY_BUFFER_LEN]; MAX_ARRAY_CHANNELS],
            triggers: [empty; MAX_RT_TRIGGER_CAPACITY],
        })
    }

    pub fn reset(&mut self) {
        self.sample_cursor = 0;
        self.sta_energy = 0.0;
        self.lta_energy = INITIAL_LTA_ENERGY;
        self.in_trigger = false;
        self.trigger_start_sample = 0;
        self.trigger_peak_ratio = 0.0;
        self.trigger_peak_amp = 0.0;
        self.last_azimuth_deg = 0.0;
        self.last_slowness_s_per_km = DEFAULT_SLOWNESS_S_PER_KM;
        self.last_coherence = 0.0;
        self.ring_head = 0;
        self.ring_tail = 0;
        self.ring_len = 0;
        self.dropped_triggers = 0;
        self.delay_cursor = 0;
        self.delay_lines = [[0.0; MAX_DELAY_BUFFER_LEN]; MAX_ARRAY_CHANNELS];
        self.triggers = [RtInfrasoundTrigger::empty(); MAX_RT_TRIGGER_CAPACITY];
        for state in &mut self.hp_states {
            state.reset();
        }
        for state in &mut self.lp_states {
            state.reset();
        }
    }

    pub fn process_frame_block(&mut self, channels: &[&[f32]]) -> RtArrayTelemetry {
        let active_channels = channels.len().min(self.config.channel_count);
        if active_channels == 0 {
            return self.telemetry();
        }
        let mut frame_count = usize::MAX;
        for ch_slice in channels.iter().take(active_channels) {
            frame_count = frame_count.min(ch_slice.len());
        }
        if frame_count == 0 || frame_count == usize::MAX {
            return self.telemetry();
        }

        let inv_ch = 1.0 / (active_channels as f32);
        for frame_idx in 0..frame_count {
            let mut energy_sum = 0.0_f32;
            let mut frame_peak = 0.0_f32;
            for ch in 0..active_channels {
                let raw = channels[ch][frame_idx];
                let hp_out = self.hp_states[ch].process(raw, self.hp_coeffs);
                let bp_out = self.lp_states[ch].process(hp_out, self.lp_coeffs);
                self.delay_lines[ch][self.delay_cursor] = bp_out;
                energy_sum += bp_out * bp_out;
                let abs_val = bp_out.abs();
                if abs_val > frame_peak {
                    frame_peak = abs_val;
                }
            }
            self.delay_cursor = (self.delay_cursor + 1) % MAX_DELAY_BUFFER_LEN;

            let instant_energy = sanitize_sample(energy_sum * inv_ch);
            self.sta_energy = sanitize_sample(
                self.sta_energy + self.sta_alpha * (instant_energy - self.sta_energy),
            );
            self.lta_energy = sanitize_sample(
                self.lta_energy + self.lta_alpha * (instant_energy - self.lta_energy),
            )
            .max(INITIAL_LTA_ENERGY);

            let ratio = self.current_ratio();
            if !self.in_trigger && ratio >= self.config.trigger_ratio {
                self.in_trigger = true;
                self.trigger_start_sample = self.sample_cursor;
                self.trigger_peak_ratio = ratio;
                self.trigger_peak_amp = frame_peak;
            } else if self.in_trigger {
                if ratio > self.trigger_peak_ratio {
                    self.trigger_peak_ratio = ratio;
                }
                if frame_peak > self.trigger_peak_amp {
                    self.trigger_peak_amp = frame_peak;
                }
                if ratio <= self.config.detrigger_ratio {
                    let duration = self
                        .sample_cursor
                        .saturating_sub(self.trigger_start_sample)
                        .min(u32::MAX as u64) as u32;
                    self.update_fk_estimate(active_channels);
                    if duration >= self.config.min_event_samples {
                        let event = RtInfrasoundTrigger {
                            start_sample: self.trigger_start_sample,
                            duration_samples: duration,
                            peak_stalta_ratio: self.trigger_peak_ratio,
                            estimated_azimuth_deg: self.last_azimuth_deg,
                            estimated_slowness_s_per_km: self.last_slowness_s_per_km,
                            coherence_score: self.last_coherence,
                            peak_abs_amplitude: self.trigger_peak_amp,
                        };
                        self.push_trigger(event);
                    }
                    self.in_trigger = false;
                    self.trigger_peak_ratio = 0.0;
                    self.trigger_peak_amp = 0.0;
                }
            }

            self.sample_cursor = self.sample_cursor.saturating_add(1);
        }

        self.update_fk_estimate(active_channels);
        self.telemetry()
    }

    pub fn pop_trigger(&mut self) -> Option<RtInfrasoundTrigger> {
        if self.ring_len == 0 {
            return None;
        }
        let item = self.triggers[self.ring_tail];
        self.ring_tail = (self.ring_tail + 1) % MAX_RT_TRIGGER_CAPACITY;
        self.ring_len -= 1;
        Some(item)
    }

    pub fn telemetry(&self) -> RtArrayTelemetry {
        let ratio = self.current_ratio();
        let rms = self.sta_energy.max(0.0).sqrt();
        RtArrayTelemetry {
            stalta_ratio: sanitize_sample(ratio),
            rms_amplitude: sanitize_sample(rms),
            coherence_score: sanitize_sample(self.last_coherence).clamp(0.0, 1.0),
            azimuth_deg: sanitize_sample(self.last_azimuth_deg).rem_euclid(360.0),
            slowness_s_per_km: sanitize_sample(self.last_slowness_s_per_km),
            in_trigger: self.in_trigger,
            queued_trigger_count: self.ring_len as u32,
            dropped_trigger_count: self.dropped_triggers,
        }
    }

    #[inline]
    fn current_ratio(&self) -> f32 {
        if self.lta_energy > MIN_LTA_DENOM {
            let ratio = self.sta_energy / self.lta_energy;
            if ratio.is_finite() && ratio >= 0.0 {
                ratio
            } else {
                0.0
            }
        } else {
            0.0
        }
    }

    #[inline]
    fn push_trigger(&mut self, event: RtInfrasoundTrigger) {
        if self.ring_len >= MAX_RT_TRIGGER_CAPACITY {
            self.dropped_triggers = self.dropped_triggers.saturating_add(1);
            return;
        }
        self.triggers[self.ring_head] = event;
        self.ring_head = (self.ring_head + 1) % MAX_RT_TRIGGER_CAPACITY;
        self.ring_len += 1;
    }

    fn update_fk_estimate(&mut self, active_channels: usize) {
        if active_channels < 2 {
            self.last_coherence = 0.0;
            self.last_azimuth_deg = 0.0;
            self.last_slowness_s_per_km = DEFAULT_SLOWNESS_S_PER_KM;
            return;
        }

        let (lag_x, corr_x) = self.best_lag_and_corr(0, 1);
        let (lag_y, corr_y) = if active_channels >= 3 {
            self.best_lag_and_corr(0, 2)
        } else {
            (0, corr_x)
        };

        let avg_corr = ((corr_x + corr_y) * 0.5).clamp(0.0, 1.0);
        self.last_coherence = sanitize_sample(avg_corr);

        let spacing_km =
            if self.config.array_spacing_m.is_finite() && self.config.array_spacing_m > 0.0 {
                self.config.array_spacing_m * 0.001
            } else {
                0.12
            };

        let sx = (lag_x as f32) / self.config.sample_rate_hz / spacing_km;
        let sy = (lag_y as f32) / self.config.sample_rate_hz / spacing_km;
        let slowness_mag = (sx * sx + sy * sy).sqrt();
        if slowness_mag.is_finite() && slowness_mag > 1.0e-4 {
            self.last_slowness_s_per_km = slowness_mag;
            self.last_azimuth_deg = sx.atan2(sy).to_degrees().rem_euclid(360.0);
        } else {
            self.last_slowness_s_per_km = DEFAULT_SLOWNESS_S_PER_KM;
            self.last_azimuth_deg = 0.0;
        }
    }

    fn best_lag_and_corr(&self, ch_a: usize, ch_b: usize) -> (i32, f32) {
        let mut best_lag = 0_i32;
        let mut best_corr = 0.0_f32;
        let max_lag = CORR_MAX_LAG as i32;

        for lag in -max_lag..=max_lag {
            let mut dot = 0.0_f32;
            let mut norm_a = 0.0_f32;
            let mut norm_b = 0.0_f32;

            for i in 0..CORR_WINDOW_LEN {
                let offset_a = i + 1 + CORR_MAX_LAG;
                let idx_a = (self.delay_cursor + MAX_DELAY_BUFFER_LEN
                    - (offset_a % MAX_DELAY_BUFFER_LEN))
                    % MAX_DELAY_BUFFER_LEN;
                let offset_b = ((offset_a as i32) - lag).max(0) as usize;
                let idx_b = (self.delay_cursor + MAX_DELAY_BUFFER_LEN
                    - (offset_b % MAX_DELAY_BUFFER_LEN))
                    % MAX_DELAY_BUFFER_LEN;
                let a = self.delay_lines[ch_a][idx_a];
                let b = self.delay_lines[ch_b][idx_b];
                dot += a * b;
                norm_a += a * a;
                norm_b += b * b;
            }

            let denom = (norm_a * norm_b).sqrt();
            let corr = if denom > MIN_LTA_DENOM {
                (dot / denom).clamp(0.0, 1.0)
            } else {
                0.0
            };
            if corr > best_corr {
                best_corr = corr;
                best_lag = lag;
            }
        }

        (best_lag, best_corr)
    }
}
