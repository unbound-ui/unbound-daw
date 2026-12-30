use crate::interp_audio_dsp::config::{
    InterpDspConfig, InterpDspError, InterpDspMeterSnapshot, MAX_NOTCH_BANDS, MonitorRouteTarget,
    validate_config,
};
use crate::interp_audio_dsp::crossfade::{
    advance_cough_gain, advance_crossfade, equal_power_mix, ramp_step_per_sample,
};
use crate::interp_audio_dsp::feedback_notch::{BiquadCoeffs, process_biquad, sanitize_sample};
use crate::interp_audio_dsp::shock_limiter::{
    dbfs_to_linear, linear_to_dbfs, process_shock_limiter_sample, release_coeff_per_sample,
};

pub struct InterpAudioProcessor {
    config: InterpDspConfig,
    target_route: MonitorRouteTarget,
    cough_muted: bool,
    crossfade_pos: f32,
    crossfade_step: f32,
    cough_gain: f32,
    cough_step: f32,
    limiter_env: f32,
    limiter_in_reduction: bool,
    ceiling_linear: f32,
    release_coeff: f32,
    shock_trigger_count: u32,
    sanitized_sample_count: u32,
    hpf_coeffs: BiquadCoeffs,
    hpf_z1: f32,
    hpf_z2: f32,
    notch_coeffs: [BiquadCoeffs; MAX_NOTCH_BANDS],
    notch_z1: [f32; MAX_NOTCH_BANDS],
    notch_z2: [f32; MAX_NOTCH_BANDS],
}

impl InterpAudioProcessor {
    pub fn new(config: InterpDspConfig) -> Result<Self, InterpDspError> {
        validate_config(&config)?;
        let hpf_coeffs =
            BiquadCoeffs::highpass_butterworth(config.hpf_cutoff_hz, config.sample_rate_hz);
        let mut notch_coeffs = [BiquadCoeffs::IDENTITY; MAX_NOTCH_BANDS];
        for idx in 0..MAX_NOTCH_BANDS {
            notch_coeffs[idx] =
                BiquadCoeffs::peaking_notch(config.notch_bands[idx], config.sample_rate_hz);
        }
        Ok(Self {
            config,
            target_route: MonitorRouteTarget::Floor,
            cough_muted: false,
            crossfade_pos: 0.0,
            crossfade_step: ramp_step_per_sample(config.crossfade_ms, config.sample_rate_hz),
            cough_gain: 1.0,
            cough_step: ramp_step_per_sample(config.cough_ramp_ms, config.sample_rate_hz),
            limiter_env: 0.0,
            limiter_in_reduction: false,
            ceiling_linear: dbfs_to_linear(config.shock_ceiling_dbfs),
            release_coeff: release_coeff_per_sample(config.shock_release_ms, config.sample_rate_hz),
            shock_trigger_count: 0,
            sanitized_sample_count: 0,
            hpf_coeffs,
            hpf_z1: 0.0,
            hpf_z2: 0.0,
            notch_coeffs,
            notch_z1: [0.0; MAX_NOTCH_BANDS],
            notch_z2: [0.0; MAX_NOTCH_BANDS],
        })
    }

    pub fn config(&self) -> &InterpDspConfig {
        &self.config
    }

    pub fn set_route(&mut self, target: MonitorRouteTarget) {
        self.target_route = target;
    }

    pub fn set_cough_muted(&mut self, muted: bool) {
        self.cough_muted = muted;
    }

    pub fn reset(&mut self) {
        self.crossfade_pos = match self.target_route {
            MonitorRouteTarget::Floor => 0.0,
            MonitorRouteTarget::Relay => 1.0,
        };
        self.cough_gain = if self.cough_muted { 0.0 } else { 1.0 };
        self.limiter_env = 0.0;
        self.limiter_in_reduction = false;
        self.hpf_z1 = 0.0;
        self.hpf_z2 = 0.0;
        self.notch_z1 = [0.0; MAX_NOTCH_BANDS];
        self.notch_z2 = [0.0; MAX_NOTCH_BANDS];
    }

    pub fn process_block(
        &mut self,
        floor_in: &[f32],
        relay_in: &[f32],
        monitor_out: &mut [f32],
    ) -> Result<InterpDspMeterSnapshot, InterpDspError> {
        let len = floor_in.len();
        if relay_in.len() != len {
            return Err(InterpDspError::BufferLengthMismatch {
                expected: len,
                actual: relay_in.len(),
            });
        }
        if monitor_out.len() != len {
            return Err(InterpDspError::BufferLengthMismatch {
                expected: len,
                actual: monitor_out.len(),
            });
        }

        let mut peak_abs = 0.0_f32;
        let mut sum_sq = 0.0_f64;
        let mut min_limiter_gain = 1.0_f32;

        for idx in 0..len {
            let floor_s = sanitize_sample(floor_in[idx], &mut self.sanitized_sample_count);
            let relay_s = sanitize_sample(relay_in[idx], &mut self.sanitized_sample_count);

            self.crossfade_pos =
                advance_crossfade(self.crossfade_pos, self.target_route, self.crossfade_step);
            let mixed = equal_power_mix(floor_s, relay_s, self.crossfade_pos);

            let mut filtered =
                process_biquad(mixed, &mut self.hpf_z1, &mut self.hpf_z2, &self.hpf_coeffs);
            for band in 0..MAX_NOTCH_BANDS {
                if self.config.notch_bands[band].enabled {
                    filtered = process_biquad(
                        filtered,
                        &mut self.notch_z1[band],
                        &mut self.notch_z2[band],
                        &self.notch_coeffs[band],
                    );
                }
            }

            self.cough_gain =
                advance_cough_gain(self.cough_gain, self.cough_muted, self.cough_step);
            let gated = filtered * self.cough_gain;

            let (limited, gain) = process_shock_limiter_sample(
                gated,
                &mut self.limiter_env,
                &mut self.limiter_in_reduction,
                &mut self.shock_trigger_count,
                self.ceiling_linear,
                self.release_coeff,
            );
            if gain < min_limiter_gain {
                min_limiter_gain = gain;
            }

            let out_s = sanitize_sample(limited, &mut self.sanitized_sample_count);
            monitor_out[idx] = out_s;

            let abs_out = out_s.abs();
            if abs_out > peak_abs {
                peak_abs = abs_out;
            }
            let out_f64 = f64::from(out_s);
            sum_sq += out_f64 * out_f64;
        }

        let rms = if len > 0 {
            (sum_sq / (len as f64)).sqrt() as f32
        } else {
            0.0
        };
        let shock_gain_reduction_db = if min_limiter_gain < 1.0 {
            (-20.0 * min_limiter_gain.max(1.0e-6).log10()).max(0.0)
        } else {
            0.0
        };

        Ok(InterpDspMeterSnapshot {
            output_peak_dbfs: linear_to_dbfs(peak_abs),
            output_rms_dbfs: linear_to_dbfs(rms),
            shock_gain_reduction_db,
            shock_trigger_count: self.shock_trigger_count,
            cough_gain_linear: self.cough_gain,
            crossfade_position: self.crossfade_pos,
            sanitized_sample_count: self.sanitized_sample_count,
        })
    }
}
