use core::f32::consts::TAU;

use crate::intercom_mix_minus_rt_dsp::params::{
    IntercomBlockControl, IntercomBusMeterSnapshot, IntercomDspError, IntercomMixMinusConfig,
    MAX_INTERCOM_RT_BUSES, MAX_INTERCOM_RT_FRAMES,
};

const DENORMAL_FLOOR: f32 = 1.0e-30;
const GAIN_RECOVERY_SNAP: f32 = 0.9999;

#[inline]
fn sanitize_sample(sample: f32) -> f32 {
    if sample.is_finite() && sample.abs() >= DENORMAL_FLOOR {
        sample
    } else {
        0.0
    }
}

#[inline]
fn sanitize_gain(gain: f32) -> f32 {
    if gain.is_finite() && gain.abs() >= DENORMAL_FLOOR {
        gain
    } else {
        0.0
    }
}

#[inline]
fn sanitize_duck_gain(gain: f32) -> f32 {
    if gain.is_finite() {
        gain.clamp(0.0, 1.0)
    } else {
        1.0
    }
}

#[derive(Debug, Clone, Copy)]
struct DerivedCoeffs {
    hpf_alpha: f32,
    lpf_alpha: f32,
    duck_attack_coeff: f32,
    duck_release_coeff: f32,
    guard_release_coeff: f32,
    hold_samples: u32,
    ceiling: f32,
}

impl DerivedCoeffs {
    #[inline]
    fn from_config(config: &IntercomMixMinusConfig) -> Self {
        let sr = config.sample_rate_hz;
        let dt = 1.0 / sr;
        let rc_hp = 1.0 / (TAU * config.voice_hpf_hz);
        let hpf_alpha = rc_hp / (rc_hp + dt);
        let rc_lp = 1.0 / (TAU * config.voice_lpf_hz);
        let lpf_alpha = dt / (rc_lp + dt);
        let attack_samples = (config.ifb_duck_attack_ms * 0.001 * sr).max(1.0);
        let release_samples = (config.ifb_duck_release_ms * 0.001 * sr).max(1.0);
        let duck_attack_coeff = (-1.0 / attack_samples).exp();
        let duck_release_coeff = (-1.0 / release_samples).exp();
        let guard_release_coeff = duck_release_coeff;
        let hold_samples = (config.feedback_hold_ms * 0.001 * sr).max(1.0).round() as u32;
        Self {
            hpf_alpha,
            lpf_alpha,
            duck_attack_coeff,
            duck_release_coeff,
            guard_release_coeff,
            hold_samples,
            ceiling: config.feedback_guard_ceiling_lin,
        }
    }
}

pub struct IntercomMixMinusProcessor {
    config: IntercomMixMinusConfig,
    duck_env: [f32; MAX_INTERCOM_RT_BUSES],
    hpf_prev_in: [f32; MAX_INTERCOM_RT_BUSES],
    hpf_prev_out: [f32; MAX_INTERCOM_RT_BUSES],
    lpf_state: [f32; MAX_INTERCOM_RT_BUSES],
    guard_gain: [f32; MAX_INTERCOM_RT_BUSES],
    guard_hold_samples: [u32; MAX_INTERCOM_RT_BUSES],
    last_meter: IntercomBusMeterSnapshot,
}

impl IntercomMixMinusProcessor {
    pub fn new(config: IntercomMixMinusConfig) -> Result<Self, IntercomDspError> {
        config.validate()?;
        Ok(Self {
            config,
            duck_env: [1.0; MAX_INTERCOM_RT_BUSES],
            hpf_prev_in: [0.0; MAX_INTERCOM_RT_BUSES],
            hpf_prev_out: [0.0; MAX_INTERCOM_RT_BUSES],
            lpf_state: [0.0; MAX_INTERCOM_RT_BUSES],
            guard_gain: [1.0; MAX_INTERCOM_RT_BUSES],
            guard_hold_samples: [0; MAX_INTERCOM_RT_BUSES],
            last_meter: IntercomBusMeterSnapshot::default(),
        })
    }

    pub fn update_config(
        &mut self,
        config: IntercomMixMinusConfig,
    ) -> Result<(), IntercomDspError> {
        config.validate()?;
        self.config = config;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.duck_env = [1.0; MAX_INTERCOM_RT_BUSES];
        self.hpf_prev_in = [0.0; MAX_INTERCOM_RT_BUSES];
        self.hpf_prev_out = [0.0; MAX_INTERCOM_RT_BUSES];
        self.lpf_state = [0.0; MAX_INTERCOM_RT_BUSES];
        self.guard_gain = [1.0; MAX_INTERCOM_RT_BUSES];
        self.guard_hold_samples = [0; MAX_INTERCOM_RT_BUSES];
        self.last_meter = IntercomBusMeterSnapshot::default();
    }

    pub fn meter_snapshot(&self) -> IntercomBusMeterSnapshot {
        self.last_meter
    }

    fn validate_slices(
        &self,
        inputs: &[&[f32]],
        ifb_talk_inputs: &[&[f32]],
        outputs: &[&mut [f32]],
        enforce_max_frames: bool,
    ) -> Result<usize, IntercomDspError> {
        let bus_count = self.config.bus_count;
        if inputs.len() != bus_count
            || ifb_talk_inputs.len() != bus_count
            || outputs.len() != bus_count
        {
            return Err(IntercomDspError::ChannelSliceMismatch);
        }
        let frames = outputs[0].len();
        if frames == 0 || (enforce_max_frames && frames > MAX_INTERCOM_RT_FRAMES) {
            return Err(IntercomDspError::InvalidBlockLength);
        }
        for bus_idx in 0..bus_count {
            if inputs[bus_idx].len() != frames
                || ifb_talk_inputs[bus_idx].len() != frames
                || outputs[bus_idx].len() != frames
            {
                return Err(IntercomDspError::InvalidBlockLength);
            }
        }
        Ok(frames)
    }

    fn process_range(
        &mut self,
        inputs: &[&[f32]],
        ifb_talk_inputs: &[&[f32]],
        control: &IntercomBlockControl,
        outputs: &mut [&mut [f32]],
        start: usize,
        end: usize,
        coeffs: &DerivedCoeffs,
        meter: &mut IntercomBusMeterSnapshot,
    ) {
        let bus_count = self.config.bus_count;
        for frame in start..end {
            let mut in_frame = [0.0_f32; MAX_INTERCOM_RT_BUSES];
            for src in 0..bus_count {
                in_frame[src] = sanitize_sample(inputs[src][frame]);
            }

            for dst in 0..bus_count {
                let exclude_self = control.exclude_self_mask[dst];
                let mut mix_sum = 0.0_f32;
                for src in 0..bus_count {
                    if exclude_self && src == dst {
                        continue;
                    }
                    let gain = sanitize_gain(control.crosspoint_gains[src][dst]);
                    mix_sum += in_frame[src] * gain;
                }
                mix_sum = sanitize_sample(mix_sum);

                let target_duck = if control.ifb_talk_active[dst] {
                    sanitize_duck_gain(control.ifb_duck_gain_lin[dst])
                } else {
                    1.0
                };
                let current_duck = self.duck_env[dst];
                let coeff = if target_duck < current_duck {
                    coeffs.duck_attack_coeff
                } else {
                    coeffs.duck_release_coeff
                };
                let next_duck =
                    (target_duck + coeff * (current_duck - target_duck)).clamp(0.0, 1.0);
                self.duck_env[dst] = next_duck;
                meter.ifb_duck_gain_applied[dst] = next_duck;

                let ifb_sample = sanitize_sample(ifb_talk_inputs[dst][frame]);
                let combined = sanitize_sample(mix_sum * next_duck + ifb_sample);

                let hp_out = sanitize_sample(
                    coeffs.hpf_alpha * (self.hpf_prev_out[dst] + combined - self.hpf_prev_in[dst]),
                );
                self.hpf_prev_in[dst] = combined;
                self.hpf_prev_out[dst] = hp_out;

                let lp_out = sanitize_sample(
                    self.lpf_state[dst] + coeffs.lpf_alpha * (hp_out - self.lpf_state[dst]),
                );
                self.lpf_state[dst] = lp_out;

                let abs_val = lp_out.abs();
                let mut g_gain = self.guard_gain[dst];
                let mut guard_triggered = false;

                if abs_val * g_gain > coeffs.ceiling {
                    let needed = if abs_val > DENORMAL_FLOOR {
                        (coeffs.ceiling / abs_val).clamp(0.0, 1.0)
                    } else {
                        1.0
                    };
                    if needed < g_gain {
                        g_gain = needed;
                    }
                    self.guard_hold_samples[dst] = coeffs.hold_samples;
                    guard_triggered = true;
                } else if self.guard_hold_samples[dst] > 0 {
                    self.guard_hold_samples[dst] -= 1;
                    guard_triggered = true;
                } else if g_gain < 1.0 {
                    g_gain = 1.0 + coeffs.guard_release_coeff * (g_gain - 1.0);
                    if g_gain >= GAIN_RECOVERY_SNAP {
                        g_gain = 1.0;
                    }
                    guard_triggered = g_gain < 1.0;
                }
                self.guard_gain[dst] = g_gain;

                let mut limited = sanitize_sample(lp_out * g_gain);
                if limited.abs() > coeffs.ceiling {
                    limited = limited.clamp(-coeffs.ceiling, coeffs.ceiling);
                    meter.clamped_sample_count = meter.clamped_sample_count.saturating_add(1);
                    guard_triggered = true;
                }
                if guard_triggered {
                    meter.feedback_guard_active[dst] = true;
                }

                let final_out = if control.tally_speaker_mute[dst] {
                    0.0
                } else {
                    sanitize_sample(limited)
                };
                outputs[dst][frame] = final_out;
                let peak = final_out.abs();
                if peak > meter.output_peak_lin[dst] {
                    meter.output_peak_lin[dst] = peak;
                }
            }
        }
    }

    pub fn process_block_rt(
        &mut self,
        inputs: &[&[f32]],
        ifb_talk_inputs: &[&[f32]],
        control: &IntercomBlockControl,
        outputs: &mut [&mut [f32]],
    ) -> Result<IntercomBusMeterSnapshot, IntercomDspError> {
        let frames = self.validate_slices(inputs, ifb_talk_inputs, outputs, true)?;
        let coeffs = DerivedCoeffs::from_config(&self.config);
        let mut meter = IntercomBusMeterSnapshot::default();
        self.process_range(
            inputs,
            ifb_talk_inputs,
            control,
            outputs,
            0,
            frames,
            &coeffs,
            &mut meter,
        );
        self.last_meter = meter;
        Ok(meter)
    }

    pub fn process_offline_buffer(
        &mut self,
        inputs: &[&[f32]],
        ifb_talk_inputs: &[&[f32]],
        control: &IntercomBlockControl,
        outputs: &mut [&mut [f32]],
    ) -> Result<IntercomBusMeterSnapshot, IntercomDspError> {
        let total_frames = self.validate_slices(inputs, ifb_talk_inputs, outputs, false)?;
        let coeffs = DerivedCoeffs::from_config(&self.config);
        let mut meter = IntercomBusMeterSnapshot::default();
        let mut offset = 0usize;
        while offset < total_frames {
            let end = (offset + MAX_INTERCOM_RT_FRAMES).min(total_frames);
            self.process_range(
                inputs,
                ifb_talk_inputs,
                control,
                outputs,
                offset,
                end,
                &coeffs,
                &mut meter,
            );
            offset = end;
        }
        self.last_meter = meter;
        Ok(meter)
    }
}
