use std::f64::consts::{PI, TAU};

use crate::DeterministicRng;
use crate::smoother::flush_denormal;

use super::primitives::{BiquadFilter, DcBlocker, DelayLine};

#[derive(Debug, Clone)]
pub(crate) struct WindBrassVoice {
    bore_line: DelayLine,
    bore_lp: f64,
    lip_x1: f64,
    lip_x2: f64,
    lip_y1: f64,
    lip_y2: f64,
    bell_hp: BiquadFilter,
    dc_blocker: DcBlocker,
    base_freq_hz: f64,
    velocity_norm: f64,
    env_level: f64,
    vibrato_phase: f64,
    age_samples: u64,
}

impl WindBrassVoice {
    pub(crate) fn new(max_delay_samples: usize, sample_rate_hz: f64) -> Self {
        Self {
            bore_line: DelayLine::new(max_delay_samples),
            bore_lp: 0.0,
            lip_x1: 0.0,
            lip_x2: 0.0,
            lip_y1: 0.0,
            lip_y2: 0.0,
            bell_hp: BiquadFilter::highpass(420.0, 0.75, sample_rate_hz),
            dc_blocker: DcBlocker::new(0.995),
            base_freq_hz: 261.625_565_3,
            velocity_norm: 0.0,
            env_level: 0.0,
            vibrato_phase: 0.0,
            age_samples: 0,
        }
    }

    pub(crate) fn trigger(&mut self, freq_hz: f64, velocity_norm: f64, sample_rate_hz: f64) {
        self.bore_line.clear();
        self.bore_lp = 0.0;
        self.lip_x1 = 0.0;
        self.lip_x2 = 0.0;
        self.lip_y1 = 0.0;
        self.lip_y2 = 0.0;
        self.bell_hp
            .set_highpass((freq_hz * 1.4).clamp(240.0, 2200.0), 0.75, sample_rate_hz);
        self.bell_hp.reset();
        self.dc_blocker.reset();
        self.base_freq_hz = freq_hz.clamp(48.0, 3200.0);
        self.velocity_norm = velocity_norm.clamp(0.05, 1.0);
        self.env_level = 0.0;
        self.vibrato_phase = 0.0;
        self.age_samples = 0;
    }

    #[inline]
    #[expect(clippy::too_many_arguments)]
    pub(crate) fn tick(
        &mut self,
        is_brass: bool,
        releasing: bool,
        breath: f64,
        expression: f64,
        aftertouch: f64,
        reed_stiffness: f64,
        blow_noise: f64,
        bore_damping: f64,
        overblow: f64,
        sample_rate_hz: f64,
        rng: &mut DeterministicRng,
    ) -> (f64, bool) {
        let atk_ms = if is_brass { 32.0 } else { 26.0 };
        let rel_ms = if is_brass { 130.0 } else { 110.0 };
        let atk_step = 1.0 / (atk_ms * 0.001 * sample_rate_hz).max(1.0);
        let rel_step = 1.0 / (rel_ms * 0.001 * sample_rate_hz).max(1.0);
        if releasing {
            self.env_level = (self.env_level - rel_step).max(0.0);
        } else {
            self.env_level = (self.env_level + atk_step).min(1.0);
        }

        let vib_rate = if is_brass { 4.8 } else { 5.2 };
        self.vibrato_phase =
            (self.vibrato_phase + vib_rate / sample_rate_hz.max(1.0)).rem_euclid(1.0);
        let vib_cents =
            (TAU * self.vibrato_phase).sin() * (5.0 + 18.0 * aftertouch.clamp(0.0, 1.0));

        let breath_eff = (breath.clamp(0.05, 1.0)
            * (0.35 + 0.65 * expression.clamp(0.0, 1.0))
            * self.velocity_norm
            * self.env_level)
            .clamp(0.0, 1.2);

        let overblow_drive = (overblow.clamp(0.0, 1.0) * (0.6 + 0.4 * breath_eff)).clamp(0.0, 1.0);
        let harmonic_mul = if overblow_drive > 0.72 {
            2.0
        } else if overblow_drive > 0.42 && is_brass {
            1.5
        } else {
            1.0
        };

        let inst_freq = (self.base_freq_hz * harmonic_mul * 2.0_f64.powf(vib_cents / 1200.0))
            .clamp(48.0, sample_rate_hz * 0.22);

        let max_delay = (self.bore_line.capacity().saturating_sub(4)) as f64;
        let bore_delay = if is_brass {
            (sample_rate_hz / inst_freq).clamp(4.0, max_delay)
        } else {
            (0.5 * sample_rate_hz / inst_freq).clamp(4.0, max_delay)
        };

        let bore_raw = self.bore_line.read_allpass(bore_delay);
        let damp = bore_damping.clamp(0.05, 0.92);
        self.bore_lp = flush_denormal((1.0 - damp) * bore_raw + damp * self.bore_lp);

        let turbulence = rng.next_f64_bipolar() * blow_noise.clamp(0.0, 0.5) * breath_eff;

        let radiated = if is_brass {
            let lip_freq = (inst_freq * (0.99 + 0.04 * aftertouch.clamp(0.0, 1.0)))
                .clamp(40.0, sample_rate_hz * 0.25);
            let omega = 2.0 * PI * lip_freq / sample_rate_hz.max(1.0);
            let lip_r = (0.986 - 0.02 * reed_stiffness.clamp(0.0, 1.0)).clamp(0.92, 0.994);
            let bore_refl = 0.86 * self.bore_lp;
            let drive = bore_refl + 0.35 * turbulence + 0.06 * breath_eff;
            let lip_gain = (1.0 - lip_r) * 2.8;
            let lip_next = flush_denormal(
                2.0 * lip_r * omega.cos() * self.lip_y1 - lip_r * lip_r * self.lip_y2
                    + lip_gain * (drive - self.lip_x2),
            );
            self.lip_x2 = self.lip_x1;
            self.lip_x1 = drive;
            self.lip_y2 = self.lip_y1;
            self.lip_y1 = lip_next.clamp(-1.5, 1.5);
            let brassy =
                (1.1 + 2.2 * overblow_drive + 0.6 * aftertouch.clamp(0.0, 1.0)).clamp(0.8, 4.0);
            let lip_drive = (self.lip_y1 * brassy + 0.14 * self.lip_y1 * self.lip_y1).tanh();
            let bore_in =
                flush_denormal((lip_drive * breath_eff * 0.65 + bore_refl * 0.62).clamp(-1.2, 1.2));
            self.bore_line.write(bore_in);
            let bell = self.bell_hp.process(self.bore_lp);
            let bright_mix = (0.12 + 0.68 * overblow_drive + 0.18 * aftertouch.clamp(0.0, 1.0))
                .clamp(0.10, 0.88);
            (1.0 - bright_mix) * self.bore_lp + bright_mix * bell + 0.02 * turbulence
        } else {
            let breath_in = breath_eff + turbulence;
            let reflected = -0.94 * self.bore_lp;
            let pressure_diff = reflected - breath_in;
            let reed_slope = -(0.34 + 0.38 * reed_stiffness.clamp(0.0, 1.0));
            let reed_refl = (0.68 + reed_slope * pressure_diff).clamp(-1.0, 1.0);
            let bore_in =
                flush_denormal((breath_in + pressure_diff * reed_refl).clamp(-1.25, 1.25));
            self.bore_line.write(bore_in);
            self.bore_lp + 0.22 * turbulence
        };

        let dc_out = self.dc_blocker.process(radiated);
        self.age_samples += 1;

        let alive = !(releasing && self.env_level <= 1e-6 && dc_out.abs() < 1.5e-5);
        (dc_out, alive)
    }
}
