use std::f64::consts::LN_10;

use crate::broadcast_voice_dsp::config::{
    MAX_DUGAN_CHANNELS, MAX_DUGAN_WEIGHT, MIN_DUGAN_WEIGHT, validate_range, validate_sample_rate,
};
use crate::broadcast_voice_dsp::error::BroadcastVoiceDspError;
use crate::smoother::flush_denormal;

const DUGAN_ENERGY_FLOOR: f64 = 1e-10;
const DUGAN_MIN_GAIN: f64 = 0.003_981_071_705_534_973;

#[derive(Debug, Clone)]
pub struct DuganAutoMixer {
    channel_count: usize,
    weights: [f64; MAX_DUGAN_CHANNELS],
    energy: [f64; MAX_DUGAN_CHANNELS],
    gains: [f64; MAX_DUGAN_CHANNELS],
    alpha_env: f64,
    alpha_att: f64,
    alpha_rel: f64,
}

impl DuganAutoMixer {
    pub fn new(sample_rate_hz: f64, channel_count: usize) -> Result<Self, BroadcastVoiceDspError> {
        validate_sample_rate(sample_rate_hz)?;
        if channel_count == 0 || channel_count > MAX_DUGAN_CHANNELS {
            return Err(BroadcastVoiceDspError::InvalidChannelCount {
                count: channel_count,
                max: MAX_DUGAN_CHANNELS,
            });
        }
        let initial_gain = 1.0 / channel_count as f64;
        let mut gains = [1.0; MAX_DUGAN_CHANNELS];
        for g in gains.iter_mut().take(channel_count) {
            *g = initial_gain;
        }
        Ok(Self {
            channel_count,
            weights: [1.0; MAX_DUGAN_CHANNELS],
            energy: [0.0; MAX_DUGAN_CHANNELS],
            gains,
            alpha_env: time_coeff(sample_rate_hz, 10.0),
            alpha_att: time_coeff(sample_rate_hz, 5.0),
            alpha_rel: time_coeff(sample_rate_hz, 35.0),
        })
    }

    pub const fn channel_count(&self) -> usize {
        self.channel_count
    }

    pub fn set_channel_weight(
        &mut self,
        channel: usize,
        weight: f64,
    ) -> Result<(), BroadcastVoiceDspError> {
        if channel >= self.channel_count {
            return Err(BroadcastVoiceDspError::ChannelOutOfRange {
                channel,
                channel_count: self.channel_count,
            });
        }
        validate_range("dugan_weight", weight, MIN_DUGAN_WEIGHT, MAX_DUGAN_WEIGHT)?;
        self.weights[channel] = weight;
        Ok(())
    }

    pub fn process_multichannel_block(
        &mut self,
        channels: &mut [&mut [f32]],
    ) -> Result<[f64; MAX_DUGAN_CHANNELS], BroadcastVoiceDspError> {
        if channels.len() != self.channel_count {
            return Err(BroadcastVoiceDspError::ChannelCountMismatch {
                expected: self.channel_count,
                actual: channels.len(),
            });
        }
        let frames = channels[0].len();
        for (ch_idx, buf) in channels.iter().enumerate() {
            if buf.len() != frames {
                return Err(BroadcastVoiceDspError::BufferLengthMismatch {
                    channel: ch_idx,
                    expected: frames,
                    actual: buf.len(),
                });
            }
        }

        let mut total_weight = 0.0;
        for w in self.weights.iter().take(self.channel_count) {
            total_weight += *w;
        }
        let floor_per_weight = DUGAN_ENERGY_FLOOR / total_weight.max(1e-6);

        for frame in 0..frames {
            let mut weighted_sum = DUGAN_ENERGY_FLOOR;
            for (ch_idx, buf) in channels.iter().enumerate() {
                let raw = buf[frame];
                let x = if raw.is_finite() { f64::from(raw) } else { 0.0 };
                let sq = x * x;
                self.energy[ch_idx] = flush_denormal(
                    self.energy[ch_idx] + self.alpha_env * (sq - self.energy[ch_idx]),
                );
                weighted_sum += self.weights[ch_idx] * self.energy[ch_idx];
            }

            let mut gain_sum = 0.0;
            for ch_idx in 0..self.channel_count {
                let numer = self.weights[ch_idx] * (self.energy[ch_idx] + floor_per_weight);
                let target_gain = (numer / weighted_sum).clamp(DUGAN_MIN_GAIN, 1.0);
                let alpha = if target_gain > self.gains[ch_idx] {
                    self.alpha_att
                } else {
                    self.alpha_rel
                };
                self.gains[ch_idx] =
                    flush_denormal(self.gains[ch_idx] + alpha * (target_gain - self.gains[ch_idx]));
                gain_sum += self.gains[ch_idx];
            }

            let norm = if gain_sum > 1e-9 {
                1.0 / gain_sum
            } else {
                1.0 / self.channel_count as f64
            };
            for (ch_idx, buf) in channels.iter_mut().enumerate() {
                self.gains[ch_idx] = (self.gains[ch_idx] * norm).clamp(DUGAN_MIN_GAIN, 1.0);
                let raw = buf[frame];
                let x = if raw.is_finite() { f64::from(raw) } else { 0.0 };
                let y = flush_denormal(x * self.gains[ch_idx]);
                buf[frame] = if y.is_finite() { y as f32 } else { 0.0 };
            }
        }

        let mut gains_db = [0.0; MAX_DUGAN_CHANNELS];
        for (ch_idx, slot) in gains_db.iter_mut().enumerate().take(self.channel_count) {
            *slot = 20.0 * self.gains[ch_idx].max(1e-6).log10();
        }
        Ok(gains_db)
    }
}

#[derive(Debug, Clone)]
pub struct AdaptiveVoiceGate {
    margin_db: f64,
    range_db: f64,
    env_sq: f64,
    gate_open: bool,
    hold_samples_left: usize,
    hold_samples_max: usize,
    gr_db: f64,
    alpha_env_att: f64,
    alpha_env_rel: f64,
    alpha_open: f64,
    alpha_close: f64,
}

impl AdaptiveVoiceGate {
    pub fn new(sample_rate_hz: f64, margin_db: f64, range_db: f64) -> Self {
        let sr = sample_rate_hz.max(8_000.0);
        Self {
            margin_db: margin_db.clamp(0.0, 30.0),
            range_db: range_db.clamp(0.0, 48.0),
            env_sq: 0.0,
            gate_open: false,
            hold_samples_left: 0,
            hold_samples_max: (sr * 0.080).round() as usize,
            gr_db: 0.0,
            alpha_env_att: time_coeff(sr, 3.0),
            alpha_env_rel: time_coeff(sr, 45.0),
            alpha_open: time_coeff(sr, 3.0),
            alpha_close: time_coeff(sr, 90.0),
        }
    }

    pub fn set_params(&mut self, margin_db: f64, range_db: f64) {
        self.margin_db = margin_db.clamp(0.0, 30.0);
        self.range_db = range_db.clamp(0.0, 48.0);
    }

    #[inline]
    pub fn process_sample(&mut self, input: f64, noise_floor_dbfs: f64) -> (f64, f64) {
        let sq = input * input;
        let env_alpha = if sq > self.env_sq {
            self.alpha_env_att
        } else {
            self.alpha_env_rel
        };
        self.env_sq = flush_denormal(self.env_sq + env_alpha * (sq - self.env_sq));

        let level_db = if self.env_sq > 1e-12 {
            10.0 * self.env_sq.log10()
        } else {
            -120.0
        };

        let clamped_floor = noise_floor_dbfs.clamp(-90.0, -38.0);
        let open_threshold_db = (clamped_floor + self.margin_db).clamp(-65.0, -28.0);
        let close_threshold_db = open_threshold_db - 3.0;

        if level_db >= open_threshold_db {
            self.gate_open = true;
            self.hold_samples_left = self.hold_samples_max;
        } else if self.gate_open {
            if level_db < close_threshold_db {
                if self.hold_samples_left > 0 {
                    self.hold_samples_left -= 1;
                } else {
                    self.gate_open = false;
                }
            } else {
                self.hold_samples_left = self.hold_samples_max;
            }
        }

        let target_gr_db = if self.gate_open || self.range_db <= 1e-6 {
            0.0
        } else {
            -self.range_db
        };

        let alpha = if target_gr_db > self.gr_db {
            self.alpha_open
        } else {
            self.alpha_close
        };
        self.gr_db = flush_denormal(self.gr_db + alpha * (target_gr_db - self.gr_db));

        let gain = (self.gr_db * (LN_10 / 20.0)).exp();
        (flush_denormal(input * gain), self.gr_db)
    }
}

fn time_coeff(sample_rate_hz: f64, tau_ms: f64) -> f64 {
    let samples = (tau_ms.max(0.1) * 0.001 * sample_rate_hz).max(1.0);
    (1.0 - (-1.0 / samples).exp()).clamp(1e-6, 1.0)
}
