use crate::smoother::flush_denormal;

use super::primitives::{
    DelayLine, LfoOscillator, OnePoleLowpass, hadamard_8, rt60_to_feedback_gain,
    scale_delay_samples,
};

const HALL_DELAYS_48K: [usize; 8] = [1499, 1877, 2269, 2687, 3163, 3671, 4157, 4649];
const HALL_LFO_RATIOS: [f64; 8] = [0.83, 0.91, 0.97, 1.03, 1.09, 1.15, 1.21, 1.29];
const HALL_LFO_PHASES: [f64; 8] = [0.03, 0.17, 0.29, 0.43, 0.59, 0.71, 0.83, 0.94];

#[derive(Debug, Clone)]
pub(crate) struct HallEngine {
    sample_rate_hz: f64,
    delays: [DelayLine; 8],
    delay_lengths: [f64; 8],
    dampers: [OnePoleLowpass; 8],
    lfos: [LfoOscillator; 8],
    max_mod_samples: f64,
}

impl HallEngine {
    pub(crate) fn new(sample_rate_hz: f64) -> Self {
        let max_mod = ((sample_rate_hz * 0.00075).round() as usize).max(4);
        let lengths = HALL_DELAYS_48K.map(|d| scale_delay_samples(d, sample_rate_hz));
        let delays = lengths.map(|len| DelayLine::new(len + max_mod + 4));
        let delay_lengths = lengths.map(|len| len as f64);
        let dampers = std::array::from_fn(|_| OnePoleLowpass::new());
        let lfos = HALL_LFO_PHASES.map(LfoOscillator::new);

        Self {
            sample_rate_hz,
            delays,
            delay_lengths,
            dampers,
            lfos,
            max_mod_samples: max_mod as f64,
        }
    }

    pub(crate) fn reset(&mut self) {
        for delay in &mut self.delays {
            delay.reset();
        }
        for damper in &mut self.dampers {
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
        let damp_coeff = OnePoleLowpass::coeff_from_hz(damping_hz, self.sample_rate_hz);
        let excursion = self.max_mod_samples * mod_depth.clamp(0.0, 1.0) * (1.0 - 0.9 * freeze_mix);
        let hf_rt60 = (decay_seconds * 0.42).max(0.12);

        let mut tapped = [0.0_f64; 8];
        for i in 0..8 {
            let lfo_rate = mod_rate_hz * HALL_LFO_RATIOS[i];
            let (sin_m, _) = self.lfos[i].next_sin_cos(lfo_rate, self.sample_rate_hz);
            let read_pos = (self.delay_lengths[i] + sin_m * excursion)
                .clamp(2.0, self.delays[i].max_delay() as f64);
            let raw = self.delays[i].read_linear(read_pos);

            let len = self.delay_lengths[i];
            let g_low = rt60_to_feedback_gain(len, self.sample_rate_hz, decay_seconds);
            let g_high = rt60_to_feedback_gain(len, self.sample_rate_hz, hf_rt60);
            let low = self.dampers[i].process(raw, damp_coeff);
            let high = raw - low;
            let damped_weighted = low * g_low + high * g_high;
            tapped[i] = damped_weighted + (raw - damped_weighted) * freeze_mix;
        }

        let mut mixed = tapped;
        hadamard_8(&mut mixed);

        let inject = (1.0 - freeze_mix).clamp(0.0, 1.0) * 0.353_553_390_593_273_8;
        let in_vec = [in_l, in_r, in_l, -in_r, -in_l, in_r, -in_l, -in_r];
        for i in 0..8 {
            let next_val = (mixed[i] + in_vec[i] * inject).clamp(-8.0, 8.0);
            self.delays[i].push(next_val);
        }

        const OUT_SCALE: f64 = 0.353_553_390_593_273_8;
        let sum_l = tapped[0] - tapped[2] + tapped[4] - tapped[6] + 0.5 * (tapped[1] + tapped[5]);
        let sum_r = tapped[1] - tapped[3] + tapped[5] - tapped[7] - 0.5 * (tapped[2] + tapped[6]);
        let wet_l = OUT_SCALE * sum_l;
        let wet_r = OUT_SCALE * sum_r;

        (flush_denormal(wet_l), flush_denormal(wet_r))
    }
}
