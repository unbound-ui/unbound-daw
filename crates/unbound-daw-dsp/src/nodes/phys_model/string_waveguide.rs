use std::f64::consts::TAU;

use crate::DeterministicRng;
use crate::smoother::flush_denormal;

use super::primitives::{DcBlocker, DelayLine, DispersionAllpassChain};

#[derive(Debug, Clone)]
pub(crate) struct StringWaveguideVoice {
    nut_line: DelayLine,
    bridge_line: DelayLine,
    dispersion: DispersionAllpassChain,
    bridge_lp: f64,
    nut_lp: f64,
    dc_blocker: DcBlocker,
    base_freq_hz: f64,
    velocity_norm: f64,
    bow_env: f64,
    vibrato_phase: f64,
    energy_estimate: f64,
    age_samples: u64,
}

impl StringWaveguideVoice {
    pub(crate) fn new(max_delay_samples: usize) -> Self {
        Self {
            nut_line: DelayLine::new(max_delay_samples),
            bridge_line: DelayLine::new(max_delay_samples),
            dispersion: DispersionAllpassChain::new(),
            bridge_lp: 0.0,
            nut_lp: 0.0,
            dc_blocker: DcBlocker::new(0.996),
            base_freq_hz: 261.625_565_3,
            velocity_norm: 0.0,
            bow_env: 0.0,
            vibrato_phase: 0.0,
            energy_estimate: 0.0,
            age_samples: 0,
        }
    }

    #[expect(clippy::too_many_arguments)]
    pub(crate) fn trigger(
        &mut self,
        freq_hz: f64,
        velocity_norm: f64,
        pick_position: f64,
        hammer_hardness: f64,
        is_bowed: bool,
        sample_rate_hz: f64,
        rng: &mut DeterministicRng,
    ) {
        self.nut_line.clear();
        self.bridge_line.clear();
        self.dispersion.reset();
        self.bridge_lp = 0.0;
        self.nut_lp = 0.0;
        self.dc_blocker.reset();
        self.base_freq_hz = freq_hz.clamp(32.0, 3600.0);
        self.velocity_norm = velocity_norm.clamp(0.05, 1.0);
        self.bow_env = 0.0;
        self.vibrato_phase = 0.0;
        self.energy_estimate = 1.0;
        self.age_samples = 0;

        let total_delay = (sample_rate_hz / self.base_freq_hz)
            .clamp(8.0, (self.nut_line.capacity().saturating_sub(6)) as f64);
        let pos = pick_position.clamp(0.08, 0.48);
        let bridge_len = ((total_delay * pos).round() as usize).max(3);
        let nut_len = ((total_delay * (1.0 - pos)).round() as usize).max(3);

        if is_bowed {
            for i in 0..bridge_len.min(32) {
                let seed_noise = rng.next_f64_bipolar() * 0.008 * self.velocity_norm;
                self.bridge_line.inject_at(i, seed_noise);
            }
        } else {
            let brightness =
                (0.2 + 0.8 * (0.5 * hammer_hardness + 0.5 * self.velocity_norm)).clamp(0.1, 1.0);
            let lp_coef = 0.08 + 0.85 * brightness;
            let mut prev = 0.0;
            let exc_len = nut_len.min(self.nut_line.capacity().saturating_sub(2));
            let mut sum = 0.0;
            for i in 0..exc_len {
                let w = rng.next_f64_bipolar() * self.velocity_norm * 0.85;
                prev += (w - prev) * lp_coef;
                sum += prev;
                self.nut_line.inject_at(i, prev);
            }
            let mean = sum / (exc_len.max(1) as f64);
            for i in 0..exc_len {
                self.nut_line.inject_at(i, -mean);
            }
            for i in 0..bridge_len.min(self.bridge_line.capacity().saturating_sub(2)) {
                let w = rng.next_f64_bipolar() * self.velocity_norm * 0.35;
                prev += (w - prev) * lp_coef;
                self.bridge_line.inject_at(i, prev * 0.5);
            }
        }
    }

    #[inline]
    #[expect(clippy::too_many_arguments)]
    pub(crate) fn tick(
        &mut self,
        is_bowed: bool,
        releasing: bool,
        pick_position: f64,
        bow_velocity: f64,
        bow_pressure: f64,
        string_damping: f64,
        inharmonicity: f64,
        aftertouch: f64,
        expression: f64,
        damper_pedal: f64,
        sample_rate_hz: f64,
        rng: &mut DeterministicRng,
    ) -> (f64, bool) {
        let atk_step = 1.0 / (0.045 * sample_rate_hz).max(1.0);
        let rel_step = 1.0 / (0.14 * sample_rate_hz).max(1.0);
        if releasing {
            self.bow_env = (self.bow_env - rel_step).max(0.0);
        } else {
            self.bow_env = (self.bow_env + atk_step).min(1.0);
        }

        let vib_rate = 5.4;
        self.vibrato_phase =
            (self.vibrato_phase + vib_rate / sample_rate_hz.max(1.0)).rem_euclid(1.0);
        let vib_cents = if is_bowed {
            (TAU * self.vibrato_phase).sin() * (4.0 + 18.0 * aftertouch.clamp(0.0, 1.0))
        } else {
            0.0
        };
        let inst_freq = self.base_freq_hz * 2.0_f64.powf(vib_cents / 1200.0);

        let max_branch = (self.nut_line.capacity().saturating_sub(4)) as f64;
        let total_delay = (sample_rate_hz / inst_freq).clamp(6.0, max_branch * 1.6);
        let pos = pick_position.clamp(0.08, 0.48);
        let bridge_delay = (total_delay * pos).clamp(2.5, max_branch);
        let nut_delay = (total_delay * (1.0 - pos)).clamp(2.5, max_branch);

        let from_nut = self.nut_line.read_allpass(nut_delay);
        let from_bridge = self.bridge_line.read_allpass(bridge_delay);

        let damp = string_damping.clamp(0.0, 0.92);
        let bridge_damp = (0.12 + 0.72 * damp).clamp(0.05, 0.93);
        let nut_damp = (0.08 + 0.55 * damp).clamp(0.04, 0.90);

        self.bridge_lp =
            flush_denormal((1.0 - bridge_damp) * from_bridge + bridge_damp * self.bridge_lp);
        self.nut_lp = flush_denormal((1.0 - nut_damp) * from_nut + nut_damp * self.nut_lp);

        let pedal_held = damper_pedal >= 0.45;
        let loop_loss = if releasing && !pedal_held {
            if is_bowed { 0.986 } else { 0.980 }
        } else {
            (0.9965 - 0.004 * damp).clamp(0.985, 0.999)
        };

        let reflected_bridge = -self.dispersion.process(self.bridge_lp, inharmonicity) * loop_loss;
        let reflected_nut = -self.nut_lp * loop_loss;

        let (to_bridge, to_nut) = if is_bowed {
            let eff_pressure = ((0.32 + 0.68 * bow_pressure.clamp(0.05, 1.0))
                * (0.75 + 0.35 * aftertouch.clamp(0.0, 1.0)))
            .clamp(0.2, 1.25);
            let target_v = (0.18 + 0.62 * bow_velocity.clamp(0.05, 1.0))
                * self.velocity_norm
                * self.bow_env
                * (0.35 + 0.65 * expression.clamp(0.0, 1.0));
            let string_v = reflected_nut + reflected_bridge;
            let delta_v = target_v - string_v;
            let friction_slope = 2.4 + 3.4 * eff_pressure;
            let stick_slip = (1.0 / (1.0 + (friction_slope * delta_v).abs())).powi(2);
            let rosin = rng.next_f64_bipolar() * 0.015 * target_v * eff_pressure;
            let bow_force =
                (delta_v * stick_slip * (0.68 + 0.32 * eff_pressure) + rosin).clamp(-0.95, 0.95);
            (
                (reflected_nut + bow_force).clamp(-2.0, 2.0),
                (reflected_bridge + bow_force).clamp(-2.0, 2.0),
            )
        } else {
            (
                reflected_nut.clamp(-2.0, 2.0),
                reflected_bridge.clamp(-2.0, 2.0),
            )
        };

        self.bridge_line.write(to_bridge);
        self.nut_line.write(to_nut);

        let bridge_out = (from_bridge - reflected_bridge) * 0.55;
        let dc_out = self.dc_blocker.process(bridge_out) * (0.4 + 0.6 * expression.clamp(0.0, 1.0));
        self.energy_estimate = self.energy_estimate * 0.995 + dc_out.abs() * 0.005;
        self.age_samples += 1;

        let alive = if is_bowed && !releasing && self.bow_env > 1e-4 {
            true
        } else {
            self.age_samples < 1024 || self.energy_estimate > 1.5e-5
        };

        (dc_out, alive)
    }
}
