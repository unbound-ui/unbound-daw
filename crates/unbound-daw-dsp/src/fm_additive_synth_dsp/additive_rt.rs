use std::f32::consts::{PI, TAU};

use crate::BLOCK_FRAMES;
use crate::smoother::flush_denormal;

use super::plan_dto::{ADDITIVE_HARMONIC_COUNT, AdditiveHarmonicPlan};

const COEFF_UPDATE_STRIDE: usize = 32;

#[derive(Clone, Copy, Debug)]
pub struct AdditiveVoiceState {
    re: [f32; ADDITIVE_HARMONIC_COUNT],
    im: [f32; ADDITIVE_HARMONIC_COUNT],
    d_re: [f32; ADDITIVE_HARMONIC_COUNT],
    d_im: [f32; ADDITIVE_HARMONIC_COUNT],
    eff_amps: [f32; ADDITIVE_HARMONIC_COUNT],
    active_limit: usize,
    renorm_counter: usize,
    coeff_counter: usize,
    amp_sum: f32,
    cached_f0_hz: f32,
    cached_prism: f32,
    cached_inharmonicity: f32,
    cached_formant_shift: f32,
    cached_formant_q: f32,
    initialized: bool,
}

impl Default for AdditiveVoiceState {
    fn default() -> Self {
        Self {
            re: [1.0; ADDITIVE_HARMONIC_COUNT],
            im: [0.0; ADDITIVE_HARMONIC_COUNT],
            d_re: [1.0; ADDITIVE_HARMONIC_COUNT],
            d_im: [0.0; ADDITIVE_HARMONIC_COUNT],
            eff_amps: [0.0; ADDITIVE_HARMONIC_COUNT],
            active_limit: 0,
            renorm_counter: 0,
            coeff_counter: 0,
            amp_sum: 1.0,
            cached_f0_hz: 0.0,
            cached_prism: 0.0,
            cached_inharmonicity: 0.0,
            cached_formant_shift: 0.0,
            cached_formant_q: 1.0,
            initialized: false,
        }
    }
}

impl AdditiveVoiceState {
    pub fn reset(&mut self) {
        self.re = [1.0; ADDITIVE_HARMONIC_COUNT];
        self.im = [0.0; ADDITIVE_HARMONIC_COUNT];
        self.d_re = [1.0; ADDITIVE_HARMONIC_COUNT];
        self.d_im = [0.0; ADDITIVE_HARMONIC_COUNT];
        self.eff_amps = [0.0; ADDITIVE_HARMONIC_COUNT];
        self.active_limit = 0;
        self.renorm_counter = 0;
        self.coeff_counter = 0;
        self.amp_sum = 1.0;
        self.cached_f0_hz = 0.0;
        self.initialized = false;
    }

    pub fn note_on(&mut self, plan: &AdditiveHarmonicPlan, f0_hz: f32, sample_rate: f32) {
        self.renorm_counter = 0;
        self.coeff_counter = 0;
        for k in 0..ADDITIVE_HARMONIC_COUNT {
            let phase = plan.phases_norm[k] * TAU;
            self.re[k] = phase.cos();
            self.im[k] = phase.sin();
        }
        self.initialized = false;
        self.update_coefficients(
            plan,
            f0_hz,
            sample_rate,
            plan.prism_amount,
            plan.formant_shift_semitones,
        );
    }

    pub fn update_coefficients(
        &mut self,
        plan: &AdditiveHarmonicPlan,
        f0_hz: f32,
        sample_rate: f32,
        prism_amount: f32,
        formant_shift_semitones: f32,
    ) {
        if !plan.enabled {
            self.active_limit = 0;
            return;
        }
        if self.initialized {
            self.coeff_counter += 1;
            if self.coeff_counter < COEFF_UPDATE_STRIDE {
                return;
            }
            self.coeff_counter = 0;
        }
        let prism = prism_amount.clamp(-1.0, 1.0);
        let formant_shift = formant_shift_semitones.clamp(-24.0, 24.0);
        let need_update = !self.initialized
            || (f0_hz - self.cached_f0_hz).abs() > 1e-4
            || (prism - self.cached_prism).abs() > 1e-4
            || (plan.inharmonicity - self.cached_inharmonicity).abs() > 1e-4
            || (formant_shift - self.cached_formant_shift).abs() > 1e-4
            || (plan.formant_q - self.cached_formant_q).abs() > 1e-4;
        if !need_update {
            return;
        }
        self.initialized = true;
        self.cached_f0_hz = f0_hz;
        self.cached_prism = prism;
        self.cached_inharmonicity = plan.inharmonicity;
        self.cached_formant_shift = formant_shift;
        self.cached_formant_q = plan.formant_q;

        let sr = sample_rate.max(8000.0);
        let nyq_start = 0.45 * sr;
        let nyq_end = 0.49 * sr;
        let nyq_span = (nyq_end - nyq_start).max(1.0);
        let formant_scale = 2.0_f32.powf(-formant_shift / 12.0);
        let formant_center_scale = 2.0_f32.powf(formant_shift / 12.0);
        let mut last_active = 0usize;
        let mut total_amp = 0.0_f32;

        for idx in 0..ADDITIVE_HARMONIC_COUNT {
            let k = (idx + 1) as f32;
            let rk = harmonic_ratio(k, plan.inharmonicity, prism);
            let freq = f0_hz * rk;
            if freq <= 0.0 || freq >= nyq_end {
                self.eff_amps[idx] = 0.0;
                self.d_re[idx] = 1.0;
                self.d_im[idx] = 0.0;
                continue;
            }
            let nyq_gain = if freq <= nyq_start {
                1.0
            } else {
                let t = ((freq - nyq_start) / nyq_span).clamp(0.0, 1.0);
                0.5 * (1.0 + (PI * t).cos())
            };

            let src_k = k * formant_scale;
            let base_amp = sample_harmonic_amp(&plan.amplitudes, src_k);
            let tilt_gain = 10.0_f32.powf((plan.tilt_db_per_oct * k.log2()) / 20.0);
            let is_even = (idx & 1) == 1;
            let odd_even_gain = if is_even {
                (1.0 + plan.odd_even_balance).clamp(0.0, 2.0)
            } else {
                (1.0 - plan.odd_even_balance).clamp(0.0, 2.0)
            };
            let formant_env = formant_envelope(freq, formant_center_scale, plan.formant_q);
            let amp =
                (base_amp * tilt_gain * odd_even_gain * formant_env * nyq_gain).clamp(0.0, 2.0);

            self.eff_amps[idx] = flush_denormal(amp as f64) as f32;
            if self.eff_amps[idx] > 1e-7 {
                let omega = TAU * freq / sr;
                self.d_re[idx] = omega.cos();
                self.d_im[idx] = omega.sin();
                last_active = idx + 1;
                total_amp += self.eff_amps[idx];
            } else {
                self.d_re[idx] = 1.0;
                self.d_im[idx] = 0.0;
            }
        }
        self.active_limit = last_active;
        self.amp_sum = total_amp.max(1.0);
    }

    pub fn next_sample(&mut self, mix_gain: f32) -> f32 {
        if self.active_limit == 0 || mix_gain <= 1e-7 {
            return 0.0;
        }
        let mut sum = 0.0_f32;
        for idx in 0..self.active_limit {
            let amp = self.eff_amps[idx];
            if amp <= 1e-7 {
                continue;
            }
            let r = self.re[idx];
            let i = self.im[idx];
            let dr = self.d_re[idx];
            let di = self.d_im[idx];
            let nr = r * dr - i * di;
            let ni = r * di + i * dr;
            self.re[idx] = nr;
            self.im[idx] = ni;
            sum += ni * amp;
        }

        self.renorm_counter += 1;
        if self.renorm_counter >= BLOCK_FRAMES {
            self.renorm_counter = 0;
            self.renormalize();
        }

        let out = (sum / self.amp_sum) * mix_gain;
        flush_denormal(out as f64) as f32
    }

    pub fn effective_amps(&self) -> &[f32; ADDITIVE_HARMONIC_COUNT] {
        &self.eff_amps
    }

    fn renormalize(&mut self) {
        for idx in 0..self.active_limit {
            let r = self.re[idx];
            let i = self.im[idx];
            let mag_sq = r * r + i * i;
            if mag_sq > 1e-12 && mag_sq.is_finite() {
                let inv = 1.0 / mag_sq.sqrt();
                self.re[idx] = r * inv;
                self.im[idx] = i * inv;
            } else {
                self.re[idx] = 1.0;
                self.im[idx] = 0.0;
            }
        }
    }
}

#[inline]
pub fn harmonic_ratio(k: f32, inharmonicity: f32, prism: f32) -> f32 {
    let stretch = (1.0 + inharmonicity * (k * k - 1.0) * 1e-4).max(0.1).sqrt();
    let prism_factor = (1.0 + prism * k.log2() * 0.08).max(0.1);
    k * stretch * prism_factor
}

#[inline]
fn sample_harmonic_amp(amps: &[f32; ADDITIVE_HARMONIC_COUNT], src_k: f32) -> f32 {
    if src_k > ADDITIVE_HARMONIC_COUNT as f32 {
        return 0.0;
    }
    let pos = (src_k - 1.0).clamp(0.0, (ADDITIVE_HARMONIC_COUNT - 1) as f32);
    let i0 = (pos.floor() as usize).min(ADDITIVE_HARMONIC_COUNT - 1);
    let i1 = (i0 + 1).min(ADDITIVE_HARMONIC_COUNT - 1);
    let frac = pos - (i0 as f32);
    amps[i0] * (1.0 - frac) + amps[i1] * frac
}

#[inline]
fn formant_envelope(freq_hz: f32, shift_scale: f32, q: f32) -> f32 {
    let f1 = 500.0 * shift_scale;
    let f2 = 1400.0 * shift_scale;
    let f3 = 2600.0 * shift_scale;
    let bw_scale = 1.0 / q.clamp(0.25, 8.0);
    let g1 = formant_peak(freq_hz, f1, (f1 * 0.35 * bw_scale).max(60.0));
    let g2 = formant_peak(freq_hz, f2, (f2 * 0.32 * bw_scale).max(100.0));
    let g3 = formant_peak(freq_hz, f3, (f3 * 0.30 * bw_scale).max(140.0));
    0.05 + 0.95 * (g1 + 0.85 * g2 + 0.70 * g3).min(1.5)
}

#[inline]
fn formant_peak(freq: f32, center: f32, width: f32) -> f32 {
    let d = (freq - center) / width;
    (-0.5 * d * d).exp()
}
