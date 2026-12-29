use crate::smoother::flush_denormal;

use super::primitives::{
    DelayLine, LfoOscillator, OnePoleLowpass, hadamard_4, rt60_to_feedback_gain,
    scale_delay_samples,
};

const ER_TAPS_L_MS: [f64; 6] = [3.1, 7.4, 13.7, 21.3, 31.9, 43.1];
const ER_GAINS_L: [f64; 6] = [0.62, -0.49, 0.41, -0.34, 0.27, -0.21];
const ER_TAPS_R_MS: [f64; 6] = [4.3, 9.2, 16.1, 24.7, 35.3, 47.3];
const ER_GAINS_R: [f64; 6] = [0.60, 0.48, -0.39, 0.33, -0.26, 0.20];

const ROOM_LATE_DELAYS_48K: [usize; 4] = [929, 1187, 1451, 1759];
const ROOM_LFO_RATIOS: [f64; 4] = [0.89, 1.01, 1.13, 1.27];
const ROOM_LFO_PHASES: [f64; 4] = [0.07, 0.31, 0.57, 0.81];

#[derive(Debug, Clone)]
pub(crate) struct RoomEngine {
    sample_rate_hz: f64,
    er_delay_l: DelayLine,
    er_delay_r: DelayLine,
    er_tap_samples_l: [usize; 6],
    er_tap_samples_r: [usize; 6],
    er_air_l: OnePoleLowpass,
    er_air_r: OnePoleLowpass,
    late_delays: [DelayLine; 4],
    late_lengths: [f64; 4],
    late_dampers: [OnePoleLowpass; 4],
    lfos: [LfoOscillator; 4],
    max_mod_samples: f64,
}

impl RoomEngine {
    pub(crate) fn new(sample_rate_hz: f64) -> Self {
        let er_tap_samples_l =
            ER_TAPS_L_MS.map(|ms| ((ms * 0.001 * sample_rate_hz).round() as usize).max(2));
        let er_tap_samples_r =
            ER_TAPS_R_MS.map(|ms| ((ms * 0.001 * sample_rate_hz).round() as usize).max(2));
        let max_er_l = er_tap_samples_l.into_iter().max().unwrap_or(2048);
        let max_er_r = er_tap_samples_r.into_iter().max().unwrap_or(2048);

        let max_mod = ((sample_rate_hz * 0.00045).round() as usize).max(4);
        let late_len_u = ROOM_LATE_DELAYS_48K.map(|d| scale_delay_samples(d, sample_rate_hz));
        let late_delays = late_len_u.map(|len| DelayLine::new(len + max_mod + 4));
        let late_lengths = late_len_u.map(|len| len as f64);
        let late_dampers = std::array::from_fn(|_| OnePoleLowpass::new());
        let lfos = ROOM_LFO_PHASES.map(LfoOscillator::new);

        Self {
            sample_rate_hz,
            er_delay_l: DelayLine::new(max_er_l + 8),
            er_delay_r: DelayLine::new(max_er_r + 8),
            er_tap_samples_l,
            er_tap_samples_r,
            er_air_l: OnePoleLowpass::new(),
            er_air_r: OnePoleLowpass::new(),
            late_delays,
            late_lengths,
            late_dampers,
            lfos,
            max_mod_samples: max_mod as f64,
        }
    }

    pub(crate) fn reset(&mut self) {
        self.er_delay_l.reset();
        self.er_delay_r.reset();
        self.er_air_l.reset();
        self.er_air_r.reset();
        for delay in &mut self.late_delays {
            delay.reset();
        }
        for damper in &mut self.late_dampers {
            damper.reset();
        }
        for lfo in &mut self.lfos {
            lfo.reset();
        }
    }

    #[expect(clippy::too_many_arguments)]
    pub(crate) fn process_sample(
        &mut self,
        in_l: f64,
        in_r: f64,
        decay_seconds: f64,
        damping_hz: f64,
        mod_rate_hz: f64,
        mod_depth: f64,
        freeze_mix: f64,
    ) -> (f64, f64) {
        let inject = (1.0 - freeze_mix).clamp(0.0, 1.0);
        self.er_delay_l.push(in_l * inject);
        self.er_delay_r.push(in_r * inject);

        let mut er_l = 0.0;
        let mut er_r = 0.0;
        for i in 0..6 {
            er_l += self.er_delay_l.read_fixed(self.er_tap_samples_l[i]) * ER_GAINS_L[i];
            er_r += self.er_delay_r.read_fixed(self.er_tap_samples_r[i]) * ER_GAINS_R[i];
        }
        let air_coeff = OnePoleLowpass::coeff_from_hz(
            (damping_hz * 1.25).clamp(1_200.0, 18_000.0),
            self.sample_rate_hz,
        );
        let er_filtered_l = self.er_air_l.process(er_l * 0.45, air_coeff);
        let er_filtered_r = self.er_air_r.process(er_r * 0.45, air_coeff);

        let room_decay = (decay_seconds * 0.72).clamp(0.12, 16.0);
        let damp_coeff = OnePoleLowpass::coeff_from_hz(damping_hz, self.sample_rate_hz);
        let excursion = self.max_mod_samples * mod_depth.clamp(0.0, 1.0) * (1.0 - 0.9 * freeze_mix);

        let mut tapped = [0.0_f64; 4];
        for i in 0..4 {
            let (sin_m, _) =
                self.lfos[i].next_sin_cos(mod_rate_hz * ROOM_LFO_RATIOS[i], self.sample_rate_hz);
            let read_pos = (self.late_lengths[i] + sin_m * excursion)
                .clamp(2.0, self.late_delays[i].max_delay() as f64);
            let raw = self.late_delays[i].read_linear(read_pos);
            let g = rt60_to_feedback_gain(self.late_lengths[i], self.sample_rate_hz, room_decay);
            let damped = self.late_dampers[i].process(raw, damp_coeff) * g;
            tapped[i] = damped + (raw - damped) * freeze_mix;
        }

        let mut mixed = tapped;
        hadamard_4(&mut mixed);

        let late_feed = [
            er_filtered_l + in_l * 0.25 * inject,
            er_filtered_r + in_r * 0.25 * inject,
            er_filtered_l - er_filtered_r,
            er_filtered_r - in_l * 0.20 * inject,
        ];
        for i in 0..4 {
            let next_val = (mixed[i] + late_feed[i] * 0.5 * inject).clamp(-8.0, 8.0);
            self.late_delays[i].push(next_val);
        }

        let late_l = 0.5 * (tapped[0] + tapped[2] - 0.5 * tapped[1]);
        let late_r = 0.5 * (tapped[1] + tapped[3] - 0.5 * tapped[0]);

        let wet_l = er_filtered_l * inject + late_l;
        let wet_r = er_filtered_r * inject + late_r;
        (flush_denormal(wet_l), flush_denormal(wet_r))
    }
}
