use crate::smoother::ParamSmoother;

use super::plan_dto::{clamp_finite_f64, sanitize_f64};

const DIFFUSER_STAGES: usize = 4;
const MAX_DIFFUSER_DELAY_MS: f64 = 24.0;
const BASE_PRIMES_L_MS: [f64; DIFFUSER_STAGES] = [3.27, 5.48, 8.73, 14.02];
const BASE_PRIMES_R_MS: [f64; DIFFUSER_STAGES] = [3.73, 6.10, 9.60, 15.27];

struct SchroederAllpass {
    buffer: Vec<f64>,
    mask: usize,
    write_pos: usize,
    delay_samples: usize,
}

impl SchroederAllpass {
    fn new(max_samples: usize, initial_delay: usize) -> Self {
        let cap = max_samples.max(16).next_power_of_two();
        let delay = initial_delay.clamp(1, cap - 1);
        Self {
            buffer: vec![0.0; cap],
            mask: cap - 1,
            write_pos: 0,
            delay_samples: delay,
        }
    }

    fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_pos = 0;
    }

    fn set_delay_samples(&mut self, samples: usize) {
        let max_d = self.mask.max(1);
        self.delay_samples = samples.clamp(1, max_d);
    }

    #[inline]
    fn process(&mut self, input: f64, gain: f64) -> f64 {
        let read_pos = self.write_pos.wrapping_sub(self.delay_samples) & self.mask;
        let delayed = self.buffer[read_pos];
        let v = sanitize_f64(input + gain * delayed);
        self.buffer[self.write_pos] = v;
        self.write_pos = (self.write_pos + 1) & self.mask;
        sanitize_f64(delayed - gain * v)
    }
}

fn nearest_odd_coprime(target: usize, offset: usize) -> usize {
    let base = target.max(3) | 1;
    let mut candidate = base + offset * 2;
    while candidate.is_multiple_of(3) || candidate.is_multiple_of(5) {
        candidate += 2;
    }
    candidate
}

pub(crate) struct StereoAllpassDiffuser {
    sample_rate: f64,
    stages_l: [SchroederAllpass; DIFFUSER_STAGES],
    stages_r: [SchroederAllpass; DIFFUSER_STAGES],
    amount_smoother: ParamSmoother,
    active_amount: f64,
}

impl StereoAllpassDiffuser {
    pub(crate) fn new(sample_rate: f64) -> Self {
        let sr = sample_rate.max(1.0);
        let max_samples = ((MAX_DIFFUSER_DELAY_MS * 0.001 * sr).ceil() as usize) + 16;
        let stages_l = std::array::from_fn(|i| {
            let d = nearest_odd_coprime((BASE_PRIMES_L_MS[i] * 0.001 * sr).round() as usize, i);
            SchroederAllpass::new(max_samples, d)
        });
        let stages_r = std::array::from_fn(|i| {
            let d = nearest_odd_coprime((BASE_PRIMES_R_MS[i] * 0.001 * sr).round() as usize, i + 4);
            SchroederAllpass::new(max_samples, d)
        });
        Self {
            sample_rate: sr,
            stages_l,
            stages_r,
            amount_smoother: ParamSmoother::new(0.0, 12.0, sr),
            active_amount: 0.0,
        }
    }

    pub(crate) fn reset(&mut self) {
        for stage in &mut self.stages_l {
            stage.reset();
        }
        for stage in &mut self.stages_r {
            stage.reset();
        }
        self.amount_smoother.reset(self.active_amount);
    }

    pub(crate) fn configure(&mut self, amount: f32, size_ms: f32) {
        let amt = clamp_finite_f64(f64::from(amount), 0.0, 1.0, 0.0);
        self.active_amount = amt;
        self.amount_smoother.set_target(amt);

        let scale = clamp_finite_f64(f64::from(size_ms), 3.0, 19.0, 8.0) / 8.0;
        for i in 0..DIFFUSER_STAGES {
            let l_ms = (BASE_PRIMES_L_MS[i] * scale).clamp(3.0, 19.0);
            let r_ms = (BASE_PRIMES_R_MS[i] * scale).clamp(3.0, 19.0);
            let d_l = nearest_odd_coprime((l_ms * 0.001 * self.sample_rate).round() as usize, i);
            let d_r =
                nearest_odd_coprime((r_ms * 0.001 * self.sample_rate).round() as usize, i + 4);
            self.stages_l[i].set_delay_samples(d_l);
            self.stages_r[i].set_delay_samples(d_r);
        }
    }

    #[inline]
    pub(crate) fn process(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        let amt = self.amount_smoother.next();
        if amt <= 1e-6 {
            return (in_l, in_r);
        }
        let g = amt * 0.70;
        let mut l = in_l;
        let mut r = in_r;
        for i in 0..DIFFUSER_STAGES {
            l = self.stages_l[i].process(l, g);
            r = self.stages_r[i].process(r, g);
        }
        (l, r)
    }
}
