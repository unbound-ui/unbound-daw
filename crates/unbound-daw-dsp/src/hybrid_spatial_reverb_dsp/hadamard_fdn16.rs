use std::f64::consts::TAU;

use crate::smoother::{DENORMAL_FLUSH_THRESHOLD, flush_denormal};
use crate::{DeterministicRng, RenderSeed};

use super::damping_filter::ThreeBandDampingFilter;

pub const FDN_CHANNELS: usize = 16;

const BASE_PRIME_DELAYS_48K: [usize; FDN_CHANNELS] = [
    557, 631, 709, 787, 863, 947, 1031, 1117, 1213, 1307, 1409, 1511, 1619, 1733, 1847, 1973,
];

const LEFT_TAP_SIGNS: [f64; FDN_CHANNELS] = [
    1.0, -1.0, 1.0, -1.0, 1.0, -1.0, 1.0, -1.0, -1.0, 1.0, -1.0, 1.0, -1.0, 1.0, -1.0, 1.0,
];

const RIGHT_TAP_SIGNS: [f64; FDN_CHANNELS] = [
    1.0, 1.0, -1.0, -1.0, 1.0, 1.0, -1.0, -1.0, 1.0, 1.0, -1.0, -1.0, -1.0, -1.0, 1.0, 1.0,
];

const MAX_MOD_EXCURSION_SAMPLES: f64 = 20.0;
const MIN_DELAY_SAMPLES: f64 = 32.0;

#[inline]
pub fn fwht16_in_place(v: &mut [f64; FDN_CHANNELS]) {
    let mut step = 1_usize;
    while step < FDN_CHANNELS {
        let block = step << 1;
        let mut base = 0_usize;
        while base < FDN_CHANNELS {
            for i in 0..step {
                let a = v[base + i];
                let b = v[base + i + step];
                v[base + i] = a + b;
                v[base + i + step] = a - b;
            }
            base += block;
        }
        step = block;
    }
    for x in v.iter_mut() {
        *x *= 0.25;
    }
}

#[derive(Debug, Clone)]
pub struct HadamardFdn16 {
    sample_rate: f64,
    buffer_len: usize,
    delay_buffers: Vec<Vec<f64>>,
    write_pos: [usize; FDN_CHANNELS],
    base_delays: [f64; FDN_CHANNELS],
    lfo_phases: [f64; FDN_CHANNELS],
    lfo_rate_multipliers: [f64; FDN_CHANNELS],
    damping: [ThreeBandDampingFilter; FDN_CHANNELS],
}

impl HadamardFdn16 {
    pub fn new(sample_rate: u32, seed: u64) -> Self {
        let fs = f64::from(sample_rate.max(1));
        let sr_ratio = fs / 48_000.0;
        let mut base_delays = [0.0_f64; FDN_CHANNELS];
        let mut max_needed = 4096_usize;
        for (i, &prime) in BASE_PRIME_DELAYS_48K.iter().enumerate() {
            let scaled = ((prime as f64) * sr_ratio).round().max(MIN_DELAY_SAMPLES);
            base_delays[i] = scaled;
            let needed = (scaled as usize) + 128;
            if needed > max_needed {
                max_needed = needed;
            }
        }
        let buffer_len = max_needed.next_power_of_two();

        let mut rng = DeterministicRng::from_seed(RenderSeed::new(seed ^ 0x4644_4E31_3600_0001));
        let mut lfo_phases = [0.0_f64; FDN_CHANNELS];
        let mut lfo_rate_multipliers = [1.0_f64; FDN_CHANNELS];
        for i in 0..FDN_CHANNELS {
            let base_phase = (i as f64) / (FDN_CHANNELS as f64);
            let jitter = rng.next_f64_unit() * (1.0 / (FDN_CHANNELS as f64));
            lfo_phases[i] = (base_phase + jitter).fract();
            lfo_rate_multipliers[i] = 0.85 + 0.30 * rng.next_f64_unit();
        }

        let mut delay_buffers = Vec::with_capacity(FDN_CHANNELS);
        for _ in 0..FDN_CHANNELS {
            delay_buffers.push(vec![0.0_f64; buffer_len]);
        }

        let mut fdn = Self {
            sample_rate: fs,
            buffer_len,
            delay_buffers,
            write_pos: [0_usize; FDN_CHANNELS],
            base_delays,
            lfo_phases,
            lfo_rate_multipliers,
            damping: [ThreeBandDampingFilter::new(); FDN_CHANNELS],
        };
        fdn.update_damping(2.0, 1.6, 0.9, 250.0, 4000.0);
        fdn
    }

    pub fn reset(&mut self) {
        for buf in &mut self.delay_buffers {
            buf.fill(0.0);
        }
        self.write_pos.fill(0);
        for d in &mut self.damping {
            d.reset();
        }
    }

    pub fn update_damping(
        &mut self,
        rt60_low_s: f64,
        rt60_mid_s: f64,
        rt60_high_s: f64,
        low_crossover_hz: f64,
        high_crossover_hz: f64,
    ) {
        for (i, filter) in self.damping.iter_mut().enumerate() {
            filter.update_coefficients(
                self.sample_rate,
                self.base_delays[i],
                rt60_low_s,
                rt60_mid_s,
                rt60_high_s,
                low_crossover_hz,
                high_crossover_hz,
            );
        }
    }

    #[inline]
    pub fn process_sample(
        &mut self,
        in_l: f64,
        in_r: f64,
        diffusion: f64,
        mod_rate_hz: f64,
        mod_depth_cents: f64,
        stereo_width: f64,
    ) -> (f64, f64) {
        let mask = self.buffer_len - 1;
        let max_delay = (self.buffer_len - 4) as f64;
        let rate = mod_rate_hz.clamp(0.0, 10.0);
        let depth_ratio =
            (2.0_f64.powf(mod_depth_cents.clamp(0.0, 100.0) / 1200.0) - 1.0).clamp(0.0, 0.06);
        let diff = diffusion.clamp(0.0, 1.0);
        let cross = 0.5 * diff;
        let direct = 1.0 - cross;
        let inj_l = in_l * direct + in_r * cross;
        let inj_r = in_r * direct + in_l * cross;

        let mut delayed = [0.0_f64; FDN_CHANNELS];
        for i in 0..FDN_CHANNELS {
            let phase_inc = (rate * self.lfo_rate_multipliers[i]) / self.sample_rate;
            self.lfo_phases[i] = (self.lfo_phases[i] + phase_inc).fract();
            let lfo = (TAU * self.lfo_phases[i]).sin();
            let mod_samples =
                (self.base_delays[i] * depth_ratio * 0.25).min(MAX_MOD_EXCURSION_SAMPLES) * lfo;
            let read_delay =
                (self.base_delays[i] + mod_samples).clamp(MIN_DELAY_SAMPLES, max_delay);
            let read_val =
                read_hermite_ring(&self.delay_buffers[i], self.write_pos[i], mask, read_delay);
            delayed[i] = self.damping[i].process(read_val);
        }

        let mut mixed = delayed;
        fwht16_in_place(&mut mixed);

        let inject_scale = 0.25;
        let mut out_l = 0.0_f64;
        let mut out_r = 0.0_f64;
        for i in 0..FDN_CHANNELS {
            let src = if (i & 1) == 0 { inj_l } else { inj_r };
            let sign = if ((i >> 1) & 1) == 0 { 1.0 } else { -1.0 };
            let write_val = mixed[i] + src * sign * inject_scale;
            let clean = if write_val.is_finite() {
                flush_denormal(write_val)
            } else {
                0.0
            };
            let pos = self.write_pos[i];
            self.delay_buffers[i][pos] = clean;
            self.write_pos[i] = (pos + 1) & mask;

            out_l += delayed[i] * LEFT_TAP_SIGNS[i];
            out_r += delayed[i] * RIGHT_TAP_SIGNS[i];
        }

        let norm = 0.25;
        out_l *= norm;
        out_r *= norm;

        let mid = 0.5 * (out_l + out_r);
        let side = 0.5 * (out_l - out_r) * stereo_width.clamp(0.0, 2.0);
        let final_l = flush_denormal(mid + side);
        let final_r = flush_denormal(mid - side);
        (
            if final_l.is_finite() { final_l } else { 0.0 },
            if final_r.is_finite() { final_r } else { 0.0 },
        )
    }

    pub fn all_states_denormal_free(&self) -> bool {
        for buf in &self.delay_buffers {
            for &v in buf {
                if !v.is_finite() || (v != 0.0 && v.abs() < DENORMAL_FLUSH_THRESHOLD) {
                    return false;
                }
            }
        }
        for d in &self.damping {
            if !d.is_denormal_free() {
                return false;
            }
        }
        true
    }
}

#[inline]
fn read_hermite_ring(buf: &[f64], write_pos: usize, mask: usize, delay: f64) -> f64 {
    let int_delay = delay.floor() as usize;
    let frac = delay - (int_delay as f64);
    let idx0 = write_pos.wrapping_sub(int_delay) & mask;
    let idx_m1 = idx0.wrapping_add(1) & mask;
    let idx1 = idx0.wrapping_sub(1) & mask;
    let idx2 = idx0.wrapping_sub(2) & mask;

    let ym1 = buf[idx_m1];
    let y0 = buf[idx0];
    let y1 = buf[idx1];
    let y2 = buf[idx2];

    let c0 = y0;
    let c1 = 0.5 * (y1 - ym1);
    let c2 = ym1 - 2.5 * y0 + 2.0 * y1 - 0.5 * y2;
    let c3 = 0.5 * (y2 - ym1) + 1.5 * (y0 - y1);
    ((c3 * frac + c2) * frac + c1) * frac + c0
}
