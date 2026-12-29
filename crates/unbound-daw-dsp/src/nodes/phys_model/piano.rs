use std::f64::consts::PI;

use crate::DeterministicRng;
use crate::smoother::flush_denormal;

use super::primitives::{
    DcBlocker, DelayLine, DispersionAllpassChain, ModalResonator, soft_saturate,
};

const EPIANO_TINE_MODES: usize = 4;

#[derive(Debug, Clone)]
pub(crate) struct PianoVoice {
    string_a: DelayLine,
    string_b: DelayLine,
    dispersion_a: DispersionAllpassChain,
    dispersion_b: DispersionAllpassChain,
    lp_a: f64,
    lp_b: f64,
    tine_modes: [ModalResonator; EPIANO_TINE_MODES],
    dc_blocker: DcBlocker,
    base_freq_hz: f64,
    velocity_norm: f64,
    hammer_samples_left: usize,
    hammer_total_samples: usize,
    hammer_brightness: f64,
    hammer_drive: f64,
    energy_estimate: f64,
    age_samples: u64,
}

impl PianoVoice {
    pub(crate) fn new(max_delay_samples: usize, sample_rate_hz: f64) -> Self {
        Self {
            string_a: DelayLine::new(max_delay_samples),
            string_b: DelayLine::new(max_delay_samples),
            dispersion_a: DispersionAllpassChain::new(),
            dispersion_b: DispersionAllpassChain::new(),
            lp_a: 0.0,
            lp_b: 0.0,
            tine_modes: [ModalResonator::new(261.63, 1.8, 0.4, sample_rate_hz); EPIANO_TINE_MODES],
            dc_blocker: DcBlocker::new(0.996),
            base_freq_hz: 261.625_565_3,
            velocity_norm: 0.0,
            hammer_samples_left: 0,
            hammer_total_samples: 1,
            hammer_brightness: 0.5,
            hammer_drive: 0.5,
            energy_estimate: 0.0,
            age_samples: 0,
        }
    }

    pub(crate) fn trigger(
        &mut self,
        freq_hz: f64,
        velocity_norm: f64,
        hammer_hardness: f64,
        is_electric: bool,
        sample_rate_hz: f64,
        rng: &mut DeterministicRng,
    ) {
        self.string_a.clear();
        self.string_b.clear();
        self.dispersion_a.reset();
        self.dispersion_b.reset();
        self.lp_a = 0.0;
        self.lp_b = 0.0;
        self.dc_blocker.reset();
        self.base_freq_hz = freq_hz.clamp(27.5, 4200.0);
        self.velocity_norm = velocity_norm.clamp(0.05, 1.0);
        self.age_samples = 0;
        self.energy_estimate = 1.0;

        let hardness = hammer_hardness.clamp(0.0, 1.0);
        let felt_intensity = (0.35 * hardness + 0.65 * self.velocity_norm).clamp(0.05, 1.0);
        let contact_ms = (5.2 - 4.1 * felt_intensity).clamp(0.6, 6.0);
        let contact_samples = ((contact_ms * 0.001 * sample_rate_hz).round() as usize).max(6);
        self.hammer_samples_left = contact_samples;
        self.hammer_total_samples = contact_samples;
        self.hammer_brightness = (0.12 + 0.88 * felt_intensity).clamp(0.1, 1.0);
        self.hammer_drive = self.velocity_norm.powf(1.25);

        if is_electric {
            let decay_scale = (440.0 / self.base_freq_hz).powf(0.32).clamp(0.45, 2.2);
            let mode_ratios = [1.0, 2.001, 6.267, 13.88];
            let mode_decays = [
                2.6 * decay_scale,
                1.1 * decay_scale,
                0.28 * decay_scale,
                0.09 * decay_scale,
            ];
            let mode_gains = [
                0.72,
                0.22 * (0.4 + 0.6 * felt_intensity),
                0.24 * felt_intensity,
                0.14 * felt_intensity * felt_intensity,
            ];
            for i in 0..EPIANO_TINE_MODES {
                self.tine_modes[i].reset();
                self.tine_modes[i].configure(
                    self.base_freq_hz * mode_ratios[i],
                    mode_decays[i],
                    mode_gains[i],
                    sample_rate_hz,
                );
            }
        } else {
            let init_len = ((sample_rate_hz / self.base_freq_hz).round() as usize)
                .clamp(8, self.string_a.capacity().saturating_sub(4));
            let mut lp = 0.0;
            let lp_coef = 0.06 + 0.65 * self.hammer_brightness;
            for i in 0..init_len {
                let n = rng.next_f64_bipolar() * 0.04 * self.hammer_drive;
                lp += (n - lp) * lp_coef;
                self.string_a.inject_at(i, lp);
                self.string_b.inject_at(i, lp * 0.94);
            }
        }
    }

    #[inline]
    #[expect(clippy::too_many_arguments)]
    pub(crate) fn tick(
        &mut self,
        is_electric: bool,
        releasing: bool,
        damper_pedal: f64,
        string_damping: f64,
        inharmonicity: f64,
        unison_detune_cents: f64,
        aftertouch: f64,
        expression: f64,
        sample_rate_hz: f64,
        rng: &mut DeterministicRng,
    ) -> (f64, bool) {
        let mut hammer_exc = 0.0;
        if self.hammer_samples_left > 0 {
            let step = self.hammer_total_samples - self.hammer_samples_left;
            let phase = (step as f64) / (self.hammer_total_samples.max(1) as f64);
            let pulse = (PI * phase).sin();
            let felt_exponent = 2.8 - 1.5 * self.hammer_brightness;
            let shaped_pulse = pulse.powf(felt_exponent);
            let transient_noise =
                rng.next_f64_bipolar() * 0.14 * self.hammer_brightness * self.hammer_brightness;
            hammer_exc = (shaped_pulse + transient_noise * pulse) * self.hammer_drive * 0.72;
            self.hammer_samples_left -= 1;
        }

        let pedal_held = damper_pedal >= 0.45;
        let damped = releasing && !pedal_held;

        let raw_out = if is_electric {
            let exc = hammer_exc * (1.0 + 0.35 * aftertouch);
            let mut sum = 0.0;
            for mode in &mut self.tine_modes {
                sum += mode.process(exc);
            }
            if damped {
                for mode in &mut self.tine_modes {
                    let _ = mode.process(-0.08 * sum);
                }
            }
            let pickup_drive = 1.0 + 1.3 * self.velocity_norm + 0.55 * aftertouch;
            let pickup = soft_saturate(sum * pickup_drive + 0.12 * sum * sum, 0.95);
            if damped {
                pickup * (0.9965_f64).powf((self.age_samples.min(4096) as f64) * 0.08)
            } else {
                pickup
            }
        } else {
            let detune_ratio = 2.0_f64.powf(unison_detune_cents.clamp(0.0, 25.0) / 1200.0);
            let delay_a = (sample_rate_hz / self.base_freq_hz)
                .clamp(4.0, (self.string_a.capacity().saturating_sub(4)) as f64);
            let delay_b = (sample_rate_hz / (self.base_freq_hz * detune_ratio))
                .clamp(4.0, (self.string_b.capacity().saturating_sub(4)) as f64);

            let out_a = self.string_a.read_allpass(delay_a);
            let out_b = self.string_b.read_allpass(delay_b);

            let vel_bright = (1.0 - self.hammer_brightness) * 0.38;
            let base_damp = (string_damping.clamp(0.0, 0.92) * 0.55 + vel_bright).clamp(0.04, 0.92);
            let eff_damp = if damped {
                (base_damp + 0.35).min(0.96)
            } else {
                base_damp
            };

            self.lp_a = flush_denormal((1.0 - eff_damp) * out_a + eff_damp * self.lp_a);
            self.lp_b = flush_denormal((1.0 - eff_damp) * out_b + eff_damp * self.lp_b);

            let disp_a = self.dispersion_a.process(self.lp_a, inharmonicity);
            let disp_b = self.dispersion_b.process(self.lp_b, inharmonicity);

            let decay = if damped {
                0.968
            } else {
                let pedal_boost = if pedal_held { 0.0012 } else { 0.0 };
                (0.9968 + pedal_boost - 0.003 * string_damping.clamp(0.0, 1.0)).clamp(0.985, 0.9992)
            };

            let coupling = 0.012;
            let write_a = (disp_a * (1.0 - coupling) + disp_b * coupling) * decay + hammer_exc;
            let write_b =
                (disp_b * (1.0 - coupling) + disp_a * coupling) * decay + hammer_exc * 0.96;

            self.string_a.write(write_a.clamp(-2.5, 2.5));
            self.string_b.write(write_b.clamp(-2.5, 2.5));

            0.52 * (out_a + out_b)
        };

        let dc_out = self.dc_blocker.process(raw_out) * (0.45 + 0.55 * expression.clamp(0.0, 1.0));
        self.energy_estimate = self.energy_estimate * 0.996 + dc_out.abs() * 0.004;
        self.age_samples += 1;

        let min_age = if is_electric { 1024 } else { 2048 };
        let still_alive = if self.hammer_samples_left > 0 {
            true
        } else if is_electric {
            let tine_energy = self
                .tine_modes
                .iter()
                .fold(0.0_f64, |acc, m| acc.max(m.energy()));
            self.age_samples < min_age || (self.energy_estimate > 1.5e-5 && tine_energy > 1e-5)
        } else {
            self.age_samples < min_age || self.energy_estimate > 1.5e-5
        };

        (dc_out, still_alive)
    }
}
