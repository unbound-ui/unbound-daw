use crate::smoother::flush_denormal;

use super::primitives::{
    DelayLine, LfoOscillator, ModAllpass, OnePoleLowpass, rt60_to_feedback_gain,
    scale_delay_samples,
};

#[derive(Debug, Clone)]
pub(crate) struct PlateEngine {
    sample_rate_hz: f64,
    input_bw: OnePoleLowpass,
    in_diff: [ModAllpass; 4],
    tank_a_ap1: ModAllpass,
    tank_a_d1: DelayLine,
    tank_a_damp: OnePoleLowpass,
    tank_a_ap2: ModAllpass,
    tank_a_d2: DelayLine,
    tank_b_ap1: ModAllpass,
    tank_b_d1: DelayLine,
    tank_b_damp: OnePoleLowpass,
    tank_b_ap2: ModAllpass,
    tank_b_d2: DelayLine,
    tank_a_out: f64,
    tank_b_out: f64,
    lfo: LfoOscillator,
    max_mod_samples: f64,
    loop_delay_samples: f64,
    taps_l: [usize; 7],
    taps_r: [usize; 7],
    a_d1_len: usize,
    a_d2_len: usize,
    b_d1_len: usize,
    b_d2_len: usize,
}

impl PlateEngine {
    pub(crate) fn new(sample_rate_hz: f64) -> Self {
        let max_mod = ((sample_rate_hz * 0.00055).round() as usize).max(4);
        let a_d1_len = scale_delay_samples(7199, sample_rate_hz);
        let a_d2_len = scale_delay_samples(6011, sample_rate_hz);
        let b_d1_len = scale_delay_samples(6827, sample_rate_hz);
        let b_d2_len = scale_delay_samples(5119, sample_rate_hz);
        let a_ap1_len = scale_delay_samples(1091, sample_rate_hz);
        let a_ap2_len = scale_delay_samples(2917, sample_rate_hz);
        let b_ap1_len = scale_delay_samples(1481, sample_rate_hz);
        let b_ap2_len = scale_delay_samples(4327, sample_rate_hz);

        let total_loop = a_d1_len
            + a_d2_len
            + b_d1_len
            + b_d2_len
            + a_ap1_len
            + a_ap2_len
            + b_ap1_len
            + b_ap2_len;
        let loop_delay_samples = (total_loop as f64) * 0.5;

        let taps_l = [
            scale_delay_samples(431, sample_rate_hz).min(b_d1_len - 1),
            scale_delay_samples(4813, sample_rate_hz).min(b_d1_len - 1),
            scale_delay_samples(3109, sample_rate_hz).min(b_d2_len - 1),
            scale_delay_samples(3229, sample_rate_hz).min(a_d1_len - 1),
            scale_delay_samples(1721, sample_rate_hz).min(a_d2_len - 1),
            scale_delay_samples(5237, sample_rate_hz).min(b_d1_len - 1),
            scale_delay_samples(2851, sample_rate_hz).min(a_d2_len - 1),
        ];
        let taps_r = [
            scale_delay_samples(571, sample_rate_hz).min(a_d1_len - 1),
            scale_delay_samples(5897, sample_rate_hz).min(a_d1_len - 1),
            scale_delay_samples(4391, sample_rate_hz).min(a_d2_len - 1),
            scale_delay_samples(3413, sample_rate_hz).min(b_d1_len - 1),
            scale_delay_samples(1367, sample_rate_hz).min(b_d2_len - 1),
            scale_delay_samples(4933, sample_rate_hz).min(a_d1_len - 1),
            scale_delay_samples(2143, sample_rate_hz).min(b_d2_len - 1),
        ];

        Self {
            sample_rate_hz,
            input_bw: OnePoleLowpass::new(),
            in_diff: [
                ModAllpass::new(scale_delay_samples(231, sample_rate_hz), 0, 0.75),
                ModAllpass::new(scale_delay_samples(173, sample_rate_hz), 0, 0.75),
                ModAllpass::new(scale_delay_samples(613, sample_rate_hz), 0, 0.625),
                ModAllpass::new(scale_delay_samples(449, sample_rate_hz), 0, 0.625),
            ],
            tank_a_ap1: ModAllpass::new(a_ap1_len, max_mod, 0.7),
            tank_a_d1: DelayLine::new(a_d1_len + 4),
            tank_a_damp: OnePoleLowpass::new(),
            tank_a_ap2: ModAllpass::new(a_ap2_len, 0, -0.5),
            tank_a_d2: DelayLine::new(a_d2_len + 4),
            tank_b_ap1: ModAllpass::new(b_ap1_len, max_mod, 0.7),
            tank_b_d1: DelayLine::new(b_d1_len + 4),
            tank_b_damp: OnePoleLowpass::new(),
            tank_b_ap2: ModAllpass::new(b_ap2_len, 0, -0.5),
            tank_b_d2: DelayLine::new(b_d2_len + 4),
            tank_a_out: 0.0,
            tank_b_out: 0.0,
            lfo: LfoOscillator::new(0.11),
            max_mod_samples: max_mod as f64,
            loop_delay_samples,
            taps_l,
            taps_r,
            a_d1_len,
            a_d2_len,
            b_d1_len,
            b_d2_len,
        }
    }

    pub(crate) fn reset(&mut self) {
        self.input_bw.reset();
        for stage in &mut self.in_diff {
            stage.reset();
        }
        self.tank_a_ap1.reset();
        self.tank_a_d1.reset();
        self.tank_a_damp.reset();
        self.tank_a_ap2.reset();
        self.tank_a_d2.reset();
        self.tank_b_ap1.reset();
        self.tank_b_d1.reset();
        self.tank_b_damp.reset();
        self.tank_b_ap2.reset();
        self.tank_b_d2.reset();
        self.tank_a_out = 0.0;
        self.tank_b_out = 0.0;
        self.lfo.reset();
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
        let mono_in = 0.5 * (in_l + in_r);
        let bw_coeff = OnePoleLowpass::coeff_from_hz(14_000.0, self.sample_rate_hz);
        let mut diffused = self.input_bw.process(mono_in, bw_coeff);
        for stage in &mut self.in_diff {
            diffused = stage.process_fixed(diffused);
        }

        let inject = (1.0 - freeze_mix).clamp(0.0, 1.0);
        let base_decay =
            rt60_to_feedback_gain(self.loop_delay_samples, self.sample_rate_hz, decay_seconds);
        let tank_decay = base_decay + (1.0 - base_decay) * freeze_mix;

        let damp_coeff = OnePoleLowpass::coeff_from_hz(damping_hz, self.sample_rate_hz);
        let (sin_m, cos_m) = self.lfo.next_sin_cos(mod_rate_hz, self.sample_rate_hz);
        let freeze_mod_scale = 1.0 - 0.85 * freeze_mix;
        let excursion = self.max_mod_samples * mod_depth.clamp(0.0, 1.0) * freeze_mod_scale;

        let a_in = diffused * inject + self.tank_b_out * tank_decay;
        let a_ap1 = self.tank_a_ap1.process(a_in, sin_m * excursion);
        self.tank_a_d1.push(a_ap1);
        let a_d1_out = self.tank_a_d1.read_fixed(self.a_d1_len);
        let a_damped_raw = self.tank_a_damp.process(a_d1_out, damp_coeff);
        let a_damped = a_damped_raw + (a_d1_out - a_damped_raw) * freeze_mix;
        let a_ap2 = self.tank_a_ap2.process_fixed(a_damped);
        self.tank_a_d2.push(a_ap2);
        let next_a_out = self.tank_a_d2.read_fixed(self.a_d2_len);

        let b_in = diffused * inject + self.tank_a_out * tank_decay;
        let b_ap1 = self.tank_b_ap1.process(b_in, cos_m * excursion);
        self.tank_b_d1.push(b_ap1);
        let b_d1_out = self.tank_b_d1.read_fixed(self.b_d1_len);
        let b_damped_raw = self.tank_b_damp.process(b_d1_out, damp_coeff);
        let b_damped = b_damped_raw + (b_d1_out - b_damped_raw) * freeze_mix;
        let b_ap2 = self.tank_b_ap2.process_fixed(b_damped);
        self.tank_b_d2.push(b_ap2);
        let next_b_out = self.tank_b_d2.read_fixed(self.b_d2_len);

        self.tank_a_out = flush_denormal(next_a_out.clamp(-8.0, 8.0));
        self.tank_b_out = flush_denormal(next_b_out.clamp(-8.0, 8.0));

        let wet_l = 0.28
            * (self.tank_b_d1.read_fixed(self.taps_l[0])
                + self.tank_b_d1.read_fixed(self.taps_l[1])
                - self.tank_b_d2.read_fixed(self.taps_l[2])
                + self.tank_a_d1.read_fixed(self.taps_l[3])
                - self.tank_a_d2.read_fixed(self.taps_l[4])
                + self.tank_b_d1.read_fixed(self.taps_l[5])
                - self.tank_a_d2.read_fixed(self.taps_l[6]));

        let wet_r = 0.28
            * (self.tank_a_d1.read_fixed(self.taps_r[0])
                + self.tank_a_d1.read_fixed(self.taps_r[1])
                - self.tank_a_d2.read_fixed(self.taps_r[2])
                + self.tank_b_d1.read_fixed(self.taps_r[3])
                - self.tank_b_d2.read_fixed(self.taps_r[4])
                + self.tank_a_d1.read_fixed(self.taps_r[5])
                - self.tank_b_d2.read_fixed(self.taps_r[6]));

        (flush_denormal(wet_l), flush_denormal(wet_r))
    }
}
