use crate::smoother::flush_denormal;

use super::primitives::{
    DelayLine, LfoOscillator, OnePoleLowpass, ShimmerPitchShifter, hadamard_8,
    rt60_to_feedback_gain, scale_delay_samples,
};

const SHIMMER_DELAYS_48K: [usize; 8] = [1747, 2131, 2557, 2999, 3491, 3989, 4481, 4993];
const SHIMMER_LFO_RATIOS: [f64; 8] = [0.79, 0.87, 0.95, 1.03, 1.11, 1.19, 1.27, 1.35];
const SHIMMER_LFO_PHASES: [f64; 8] = [0.05, 0.19, 0.33, 0.47, 0.61, 0.73, 0.87, 0.96];

#[derive(Debug, Clone)]
pub(crate) struct ShimmerEngine {
    sample_rate_hz: f64,
    delays: [DelayLine; 8],
    delay_lengths: [f64; 8],
    dampers: [OnePoleLowpass; 8],
    lfos: [LfoOscillator; 8],
    shifter_l: ShimmerPitchShifter,
    shifter_r: ShimmerPitchShifter,
    anti_whistle_l: OnePoleLowpass,
    anti_whistle_r: OnePoleLowpass,
    max_mod_samples: f64,
}

impl ShimmerEngine {
    pub(crate) fn new(sample_rate_hz: f64) -> Self {
        let max_mod = ((sample_rate_hz * 0.00085).round() as usize).max(4);
        let lengths = SHIMMER_DELAYS_48K.map(|d| scale_delay_samples(d, sample_rate_hz));
        let delays = lengths.map(|len| DelayLine::new(len + max_mod + 4));
        let delay_lengths = lengths.map(|len| len as f64);
        let dampers = std::array::from_fn(|_| OnePoleLowpass::new());
        let lfos = SHIMMER_LFO_PHASES.map(LfoOscillator::new);

        Self {
            sample_rate_hz,
            delays,
            delay_lengths,
            dampers,
            lfos,
            shifter_l: ShimmerPitchShifter::new(sample_rate_hz, 0.0),
            shifter_r: ShimmerPitchShifter::new(sample_rate_hz, 0.25),
            anti_whistle_l: OnePoleLowpass::new(),
            anti_whistle_r: OnePoleLowpass::new(),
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
        self.shifter_l.reset();
        self.shifter_r.reset();
        self.anti_whistle_l.reset();
        self.anti_whistle_r.reset();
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
        pitch_ratio: f64,
        shimmer_mix: f64,
        feedback_lpf_hz: f64,
    ) -> (f64, f64) {
        let damp_coeff = OnePoleLowpass::coeff_from_hz(damping_hz, self.sample_rate_hz);
        let anti_whistle_coeff =
            OnePoleLowpass::coeff_from_hz(feedback_lpf_hz, self.sample_rate_hz);
        let excursion = self.max_mod_samples * mod_depth.clamp(0.0, 1.0) * (1.0 - 0.9 * freeze_mix);

        let mut tapped = [0.0_f64; 8];
        for i in 0..8 {
            let (sin_m, _) =
                self.lfos[i].next_sin_cos(mod_rate_hz * SHIMMER_LFO_RATIOS[i], self.sample_rate_hz);
            let read_pos = (self.delay_lengths[i] + sin_m * excursion)
                .clamp(2.0, self.delays[i].max_delay() as f64);
            let raw = self.delays[i].read_linear(read_pos);
            let g =
                rt60_to_feedback_gain(self.delay_lengths[i], self.sample_rate_hz, decay_seconds);
            let damped = self.dampers[i].process(raw, damp_coeff) * g;
            tapped[i] = damped + (raw - damped) * freeze_mix;
        }

        let bus_l = 0.5 * (tapped[0] + tapped[2] + tapped[4] + tapped[6]);
        let bus_r = 0.5 * (tapped[1] + tapped[3] + tapped[5] + tapped[7]);

        let shifted_l = self.shifter_l.process(bus_l, pitch_ratio);
        let shifted_r = self.shifter_r.process(bus_r, pitch_ratio);

        let filtered_shift_l = self.anti_whistle_l.process(shifted_l, anti_whistle_coeff);
        let filtered_shift_r = self.anti_whistle_r.process(shifted_r, anti_whistle_coeff);

        let effective_shimmer = shimmer_mix.clamp(0.0, 1.0) * (1.0 - 0.85 * freeze_mix);
        let shimmer_fb = [
            filtered_shift_l,
            filtered_shift_r,
            -filtered_shift_l,
            filtered_shift_r,
            filtered_shift_l,
            -filtered_shift_r,
            -filtered_shift_l,
            -filtered_shift_r,
        ];

        let mut mixed = tapped;
        hadamard_8(&mut mixed);

        let inject = (1.0 - freeze_mix).clamp(0.0, 1.0) * 0.353_553_390_593_273_8;
        let in_vec = [in_l, in_r, in_l, -in_r, -in_l, in_r, -in_l, -in_r];
        let angle = effective_shimmer * 0.35 * std::f64::consts::FRAC_PI_2;
        let base_keep = angle.cos();
        let shimmer_inject = angle.sin() * 1.12;

        for i in 0..8 {
            let combined =
                mixed[i] * base_keep + shimmer_fb[i] * shimmer_inject + in_vec[i] * inject;
            let soft_limited = if combined.abs() > 1.5 {
                2.0 * (combined * 0.5).tanh()
            } else {
                combined
            };
            self.delays[i].push(soft_limited);
        }

        let base_out_l = 0.353_553_390_593_273_8 * (tapped[0] - tapped[2] + tapped[4] - tapped[6]);
        let base_out_r = 0.353_553_390_593_273_8 * (tapped[1] - tapped[3] + tapped[5] - tapped[7]);
        let wet_l = base_out_l + filtered_shift_l * (0.45 * shimmer_mix.clamp(0.0, 1.0));
        let wet_r = base_out_r + filtered_shift_r * (0.45 * shimmer_mix.clamp(0.0, 1.0));

        (flush_denormal(wet_l), flush_denormal(wet_r))
    }
}
