use core::f32::consts::PI;

use super::loudness_guard::LoudnessGuard;
use super::sanitize::{
    coeff_from_ms, db_to_linear_safe, flush_denormal, linear_to_db_safe, sanitize_podcast_sample,
    sanitize_sample_rate,
};

pub const PODCAST_RT_MAX_BANDS: usize = 8;
pub const PODCAST_RT_MAX_TRACKS: usize = 16;
pub const PODCAST_RT_DEFAULT_CEILING_DBTP: f32 = -1.0;

pub const DEFAULT_BAND_CROSSOVER_HZ: [f32; PODCAST_RT_MAX_BANDS - 1] = [
    120.0, 240.0, 480.0, 960.0, 1_920.0, 3_840.0, 7_680.0,
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RtDenoiseBandParam {
    pub threshold_db: f32,
    pub max_reduction_db: f32,
    pub attack_coeff: f32,
    pub release_coeff: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RtTrimEnvelopeParam {
    pub active: bool,
    pub target_gain_linear: f32,
    pub crossfade_samples: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RtTrackRuntimeParam {
    pub denoise_enabled: bool,
    pub denoise_strength: f32,
    pub trim_env: RtTrimEnvelopeParam,
    pub loudness_gain_db: f32,
    pub true_peak_ceiling_dbtp: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RtTelemetryFrame {
    pub input_peak_linear: f32,
    pub output_peak_linear: f32,
    pub applied_reduction_db: f32,
    pub k_weighted_energy: f32,
    pub limiter_active: bool,
    pub sanitized_samples: u32,
}

pub struct PodcastDenoiseTrimProcessor {
    crossover_alpha: [f32; PODCAST_RT_MAX_BANDS - 1],
    crossover_state: [f32; PODCAST_RT_MAX_BANDS - 1],
    band_params: [RtDenoiseBandParam; PODCAST_RT_MAX_BANDS],
    band_env: [f32; PODCAST_RT_MAX_BANDS],
    band_gain: [f32; PODCAST_RT_MAX_BANDS],
    trim_current_gain: f32,
    trim_ramp_start: f32,
    trim_ramp_target: f32,
    trim_ramp_pos: u32,
    trim_ramp_len: u32,
    loudness_guard: LoudnessGuard,
}

impl PodcastDenoiseTrimProcessor {
    pub fn new(sample_rate_hz: f32) -> Self {
        let sr = sanitize_sample_rate(sample_rate_hz);
        let max_cutoff = sr * 0.45;
        let mut crossover_alpha = [0.0_f32; PODCAST_RT_MAX_BANDS - 1];
        for (slot, &freq) in crossover_alpha.iter_mut().zip(DEFAULT_BAND_CROSSOVER_HZ.iter()) {
            let safe_freq = freq.clamp(20.0, max_cutoff);
            let alpha = 1.0 - (-2.0 * PI * safe_freq / sr).exp();
            *slot = if alpha.is_finite() {
                alpha.clamp(1.0e-4, 0.999)
            } else {
                0.25
            };
        }

        let default_attack = coeff_from_ms(4.0, sr);
        let default_release = coeff_from_ms(45.0, sr);
        let default_band = RtDenoiseBandParam {
            threshold_db: -42.0,
            max_reduction_db: 18.0,
            attack_coeff: default_attack,
            release_coeff: default_release,
        };

        Self {
            crossover_alpha,
            crossover_state: [0.0; PODCAST_RT_MAX_BANDS - 1],
            band_params: [default_band; PODCAST_RT_MAX_BANDS],
            band_env: [0.0; PODCAST_RT_MAX_BANDS],
            band_gain: [1.0; PODCAST_RT_MAX_BANDS],
            trim_current_gain: 1.0,
            trim_ramp_start: 1.0,
            trim_ramp_target: 1.0,
            trim_ramp_pos: 0,
            trim_ramp_len: 0,
            loudness_guard: LoudnessGuard::new(sr),
        }
    }

    pub fn reset(&mut self) {
        self.crossover_state = [0.0; PODCAST_RT_MAX_BANDS - 1];
        self.band_env = [0.0; PODCAST_RT_MAX_BANDS];
        self.band_gain = [1.0; PODCAST_RT_MAX_BANDS];
        self.trim_current_gain = 1.0;
        self.trim_ramp_start = 1.0;
        self.trim_ramp_target = 1.0;
        self.trim_ramp_pos = 0;
        self.trim_ramp_len = 0;
        self.loudness_guard.reset();
    }

    pub fn set_bands(&mut self, bands: &[RtDenoiseBandParam; PODCAST_RT_MAX_BANDS]) {
        for (dst, src) in self.band_params.iter_mut().zip(bands.iter()) {
            let threshold_db = if src.threshold_db.is_finite() {
                src.threshold_db.clamp(-96.0, 0.0)
            } else {
                -42.0
            };
            let max_reduction_db = if src.max_reduction_db.is_finite() {
                src.max_reduction_db.clamp(0.0, 36.0)
            } else {
                0.0
            };
            let attack_coeff = if src.attack_coeff.is_finite() {
                src.attack_coeff.clamp(1.0e-5, 1.0)
            } else {
                0.05
            };
            let release_coeff = if src.release_coeff.is_finite() {
                src.release_coeff.clamp(1.0e-5, 1.0)
            } else {
                0.01
            };
            *dst = RtDenoiseBandParam {
                threshold_db,
                max_reduction_db,
                attack_coeff,
                release_coeff,
            };
        }
    }

    #[inline]
    fn process_denoise(&mut self, sample: f32, strength: f32) -> (f32, f32) {
        let mut remainder = sample;
        let mut sum = 0.0_f32;
        let mut max_reduction_db = 0.0_f32;

        for idx in 0..PODCAST_RT_MAX_BANDS {
            let band_sample = if idx < PODCAST_RT_MAX_BANDS - 1 {
                let prev = self.crossover_state[idx];
                let alpha = self.crossover_alpha[idx];
                let lp = flush_denormal(prev + alpha * (remainder - prev));
                self.crossover_state[idx] = lp;
                remainder = flush_denormal(remainder - lp);
                lp
            } else {
                remainder
            };

            let param = self.band_params[idx];
            let level = band_sample.abs();
            let env_coeff = if level > self.band_env[idx] {
                param.attack_coeff
            } else {
                param.release_coeff
            };
            self.band_env[idx] =
                flush_denormal(self.band_env[idx] + env_coeff * (level - self.band_env[idx]));

            let env_db = linear_to_db_safe(self.band_env[idx]);
            let desired_reduction_db = if env_db < param.threshold_db {
                let deficit = (param.threshold_db - env_db).max(0.0);
                let scaled = (deficit * 1.5).min(param.max_reduction_db);
                (scaled * strength).clamp(0.0, 36.0)
            } else {
                0.0
            };

            let target_gain = if desired_reduction_db > 0.0 {
                db_to_linear_safe(-desired_reduction_db)
            } else {
                1.0
            };
            let gain_coeff = if target_gain > self.band_gain[idx] {
                param.attack_coeff
            } else {
                param.release_coeff
            };
            self.band_gain[idx] += gain_coeff * (target_gain - self.band_gain[idx]);
            self.band_gain[idx] = self.band_gain[idx].clamp(0.0, 1.0);

            if desired_reduction_db > max_reduction_db {
                max_reduction_db = desired_reduction_db;
            }
            sum += band_sample * self.band_gain[idx];
        }

        (flush_denormal(sum), max_reduction_db)
    }

    #[inline]
    fn next_trim_gain(&mut self, env: RtTrimEnvelopeParam) -> f32 {
        let desired = if env.active {
            if env.target_gain_linear.is_finite() {
                env.target_gain_linear.clamp(0.0, 1.0)
            } else {
                1.0
            }
        } else {
            1.0
        };

        if (desired - self.trim_ramp_target).abs() > 1.0e-6 {
            self.trim_ramp_start = self.trim_current_gain;
            self.trim_ramp_target = desired;
            self.trim_ramp_pos = 0;
            self.trim_ramp_len = env.crossfade_samples.max(1);
        }

        if self.trim_ramp_pos < self.trim_ramp_len {
            self.trim_ramp_pos += 1;
            let t = (self.trim_ramp_pos as f32) / (self.trim_ramp_len as f32);
            let weight = 0.5 - 0.5 * (t * PI).cos();
            self.trim_current_gain =
                self.trim_ramp_start + (self.trim_ramp_target - self.trim_ramp_start) * weight;
        } else {
            self.trim_current_gain = self.trim_ramp_target;
        }

        flush_denormal(self.trim_current_gain.clamp(0.0, 1.0))
    }

    pub fn process_block_in_place(
        &mut self,
        buffer: &mut [f32],
        param: RtTrackRuntimeParam,
    ) -> RtTelemetryFrame {
        if buffer.is_empty() {
            return RtTelemetryFrame {
                input_peak_linear: 0.0,
                output_peak_linear: 0.0,
                applied_reduction_db: 0.0,
                k_weighted_energy: 0.0,
                limiter_active: false,
                sanitized_samples: 0,
            };
        }

        let strength = if param.denoise_strength.is_finite() {
            param.denoise_strength.clamp(0.0, 1.0)
        } else {
            0.0
        };

        let mut input_peak = 0.0_f32;
        let mut output_peak = 0.0_f32;
        let mut max_reduction_db = 0.0_f32;
        let mut k_energy_sum = 0.0_f32;
        let mut limiter_active = false;
        let mut sanitized_samples = 0_u32;

        for slot in buffer.iter_mut() {
            let (clean_in, was_bad) = sanitize_podcast_sample(*slot);
            if was_bad {
                sanitized_samples = sanitized_samples.saturating_add(1);
            }
            let in_abs = clean_in.abs();
            if in_abs > input_peak {
                input_peak = in_abs;
            }

            let denoised = if param.denoise_enabled && strength > 0.0 {
                let (out, reduction_db) = self.process_denoise(clean_in, strength);
                if reduction_db > max_reduction_db {
                    max_reduction_db = reduction_db;
                }
                out
            } else {
                clean_in
            };

            let trim_gain = self.next_trim_gain(param.trim_env);
            let trimmed = flush_denormal(denoised * trim_gain);

            let (guarded, k_energy, lim_on) = self.loudness_guard.process_sample(
                trimmed,
                param.loudness_gain_db,
                param.true_peak_ceiling_dbtp,
            );
            if lim_on {
                limiter_active = true;
            }
            k_energy_sum += k_energy;

            let (clean_out, out_bad) = sanitize_podcast_sample(guarded);
            if out_bad {
                sanitized_samples = sanitized_samples.saturating_add(1);
            }
            let out_abs = clean_out.abs();
            if out_abs > output_peak {
                output_peak = out_abs;
            }
            *slot = clean_out;
        }

        let mean_k_energy = flush_denormal(k_energy_sum / (buffer.len() as f32));
        RtTelemetryFrame {
            input_peak_linear: flush_denormal(input_peak),
            output_peak_linear: flush_denormal(output_peak),
            applied_reduction_db: flush_denormal(max_reduction_db),
            k_weighted_energy: mean_k_energy,
            limiter_active,
            sanitized_samples,
        }
    }
}
