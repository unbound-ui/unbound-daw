use std::f64::consts::{PI, TAU};

use super::fft::Radix2Fft;
use crate::smoother::flush_denormal;

fn wrap_phase(mut phase: f64) -> f64 {
    phase = (phase + PI).rem_euclid(TAU) - PI;
    phase
}

pub(crate) fn select_fft_size(sample_rate_hz: u32) -> usize {
    if sample_rate_hz > 48_000 { 2048 } else { 1024 }
}

#[derive(Debug, Clone)]
pub(crate) struct PhaseVocoderChannel {
    fft_size: usize,
    hop_size: usize,
    half_bins: usize,
    lifter_order: usize,
    fft: Radix2Fft,
    window: Vec<f64>,
    in_ring: Vec<f64>,
    in_write: usize,
    ola_ring: Vec<f64>,
    ola_pos: usize,
    hop_accum: usize,
    fft_re: Vec<f64>,
    fft_im: Vec<f64>,
    cep_re: Vec<f64>,
    cep_im: Vec<f64>,
    mag: Vec<f64>,
    phase: Vec<f64>,
    prev_phase: Vec<f64>,
    true_freq: Vec<f64>,
    env: Vec<f64>,
    fine_mag: Vec<f64>,
    syn_mag: Vec<f64>,
    syn_freq: Vec<f64>,
    syn_phase: Vec<f64>,
    has_prev_frame: bool,
}

impl PhaseVocoderChannel {
    pub(crate) fn new(sample_rate_hz: u32) -> Self {
        let fft_size = select_fft_size(sample_rate_hz);
        let hop_size = fft_size / 4;
        let half_bins = fft_size / 2;
        let lifter_order = ((f64::from(sample_rate_hz) / 1_600.0).round() as usize).clamp(16, 64);
        let fft = Radix2Fft::new(fft_size);
        let mut window = Vec::with_capacity(fft_size);
        for i in 0..fft_size {
            let w = 0.5 * (1.0 - (TAU * (i as f64) / (fft_size as f64)).cos());
            window.push(w);
        }
        Self {
            fft_size,
            hop_size,
            half_bins,
            lifter_order,
            fft,
            window,
            in_ring: vec![0.0; fft_size],
            in_write: 0,
            ola_ring: vec![0.0; fft_size],
            ola_pos: 0,
            hop_accum: 0,
            fft_re: vec![0.0; fft_size],
            fft_im: vec![0.0; fft_size],
            cep_re: vec![0.0; fft_size],
            cep_im: vec![0.0; fft_size],
            mag: vec![0.0; half_bins + 1],
            phase: vec![0.0; half_bins + 1],
            prev_phase: vec![0.0; half_bins + 1],
            true_freq: vec![0.0; half_bins + 1],
            env: vec![1.0; half_bins + 1],
            fine_mag: vec![0.0; half_bins + 1],
            syn_mag: vec![0.0; half_bins + 1],
            syn_freq: vec![0.0; half_bins + 1],
            syn_phase: vec![0.0; half_bins + 1],
            has_prev_frame: false,
        }
    }

    pub(crate) fn latency_samples(&self) -> usize {
        self.fft_size
    }

    pub(crate) fn hop_size(&self) -> usize {
        self.hop_size
    }

    pub(crate) fn reset(&mut self) {
        self.in_ring.fill(0.0);
        self.in_write = 0;
        self.ola_ring.fill(0.0);
        self.ola_pos = 0;
        self.hop_accum = 0;
        self.prev_phase.fill(0.0);
        self.syn_phase.fill(0.0);
        self.has_prev_frame = false;
    }

    pub(crate) fn process_sample(
        &mut self,
        input: f64,
        pitch_ratio: f64,
        preserve_formants: bool,
        formant_shift_semitones: f64,
    ) -> f64 {
        let out = self.ola_ring[self.ola_pos];
        self.ola_ring[self.ola_pos] = 0.0;
        self.ola_pos += 1;
        if self.ola_pos == self.fft_size {
            self.ola_pos = 0;
        }

        let clean_in = if input.is_finite() { input } else { 0.0 };
        self.in_ring[self.in_write] = clean_in;
        self.in_write += 1;
        if self.in_write == self.fft_size {
            self.in_write = 0;
        }

        self.hop_accum += 1;
        if self.hop_accum == self.hop_size {
            self.hop_accum = 0;
            self.process_hop(pitch_ratio, preserve_formants, formant_shift_semitones);
        }

        flush_denormal(out)
    }

    fn process_hop(
        &mut self,
        pitch_ratio: f64,
        preserve_formants: bool,
        formant_shift_semitones: f64,
    ) {
        let n = self.fft_size;
        let half = self.half_bins;
        let hop_f = self.hop_size as f64;
        let n_f = n as f64;

        let mut read_idx = self.in_write;
        for i in 0..n {
            self.fft_re[i] = self.in_ring[read_idx] * self.window[i];
            self.fft_im[i] = 0.0;
            read_idx += 1;
            if read_idx == n {
                read_idx = 0;
            }
        }

        self.fft.forward(&mut self.fft_re, &mut self.fft_im);

        let omega_step = TAU * hop_f / n_f;
        let inv_omega_step = n_f / (TAU * hop_f);
        for k in 0..=half {
            let re = self.fft_re[k];
            let im = self.fft_im[k];
            self.mag[k] = re.hypot(im);
            let ph = im.atan2(re);
            self.phase[k] = ph;
            if self.has_prev_frame {
                let expected = omega_step * (k as f64);
                let delta = wrap_phase(ph - self.prev_phase[k] - expected);
                self.true_freq[k] = (k as f64) + delta * inv_omega_step;
            } else {
                self.true_freq[k] = k as f64;
                self.syn_phase[k] = ph;
            }
            self.prev_phase[k] = ph;
        }
        self.has_prev_frame = true;

        let ratio = pitch_ratio.clamp(0.25, 4.0);
        let formant_st = formant_shift_semitones.clamp(-12.0, 12.0);
        let bypass_spectral = (ratio - 1.0).abs() < 1e-6 && formant_st.abs() < 1e-6;

        if bypass_spectral {
            for k in 0..=half {
                self.syn_phase[k] = self.phase[k];
            }
        } else {
            let use_env = preserve_formants || formant_st.abs() >= 1e-6;
            if use_env {
                self.extract_cepstral_envelope();
            }
            let formant_ratio = 2.0_f64.powf(formant_st / 12.0);
            let eff_formant_ratio = if preserve_formants {
                formant_ratio
            } else {
                ratio * formant_ratio
            };

            for m in 0..=half {
                let src = (m as f64) / ratio;
                if src < 0.0 || src > (half as f64) {
                    self.syn_mag[m] = 0.0;
                    self.syn_freq[m] = m as f64;
                    continue;
                }
                let k0 = src.floor() as usize;
                let k1 = (k0 + 1).min(half);
                let frac = src - (k0 as f64);

                let dom_k = if self.mag[k0] >= self.mag[k1] { k0 } else { k1 };
                self.syn_freq[m] = self.true_freq[dom_k] * ratio;

                if use_env {
                    let base_mag = self.fine_mag[k0] * (1.0 - frac) + self.fine_mag[k1] * frac;
                    let env_src = (m as f64) / eff_formant_ratio;
                    let target_env = if env_src >= 0.0 && env_src <= (half as f64) {
                        let e0 = env_src.floor() as usize;
                        let e1 = (e0 + 1).min(half);
                        let ef = env_src - (e0 as f64);
                        self.env[e0] * (1.0 - ef) + self.env[e1] * ef
                    } else {
                        self.env[half] * 0.25
                    };
                    let max_allowed = self.mag[k0].max(self.mag[k1]) * 8.0 + 1e-6;
                    self.syn_mag[m] = (base_mag * target_env).min(max_allowed);
                } else {
                    self.syn_mag[m] = self.mag[k0] * (1.0 - frac) + self.mag[k1] * frac;
                }
            }

            for m in 0..=half {
                self.syn_phase[m] = wrap_phase(self.syn_phase[m] + omega_step * self.syn_freq[m]);
                self.fft_re[m] = self.syn_mag[m] * self.syn_phase[m].cos();
                self.fft_im[m] = self.syn_mag[m] * self.syn_phase[m].sin();
            }
            self.fft_im[0] = 0.0;
            self.fft_im[half] = 0.0;
            for m in 1..half {
                self.fft_re[n - m] = self.fft_re[m];
                self.fft_im[n - m] = -self.fft_im[m];
            }
        }

        self.fft.inverse(&mut self.fft_re, &mut self.fft_im);

        let cola_scale = 1.0 / 1.5;
        let mut out_idx = self.ola_pos;
        for i in 0..n {
            self.ola_ring[out_idx] += self.fft_re[i] * self.window[i] * cola_scale;
            out_idx += 1;
            if out_idx == n {
                out_idx = 0;
            }
        }
    }

    fn extract_cepstral_envelope(&mut self) {
        let n = self.fft_size;
        let half = self.half_bins;
        for k in 0..=half {
            self.cep_re[k] = self.mag[k].max(1e-7).ln();
            self.cep_im[k] = 0.0;
        }
        for k in 1..half {
            self.cep_re[n - k] = self.cep_re[k];
            self.cep_im[n - k] = 0.0;
        }

        self.fft.inverse(&mut self.cep_re, &mut self.cep_im);

        let order = self.lifter_order.min(half);
        for q in 1..order {
            let taper = 0.5 * (1.0 + (PI * (q as f64) / (order as f64)).cos());
            self.cep_re[q] *= taper;
            self.cep_re[n - q] *= taper;
        }
        self.cep_re[order..=(n - order)].fill(0.0);
        self.cep_im.fill(0.0);

        self.fft.forward(&mut self.cep_re, &mut self.cep_im);

        for k in 0..=half {
            let e = self.cep_re[k].clamp(-18.0, 18.0).exp();
            self.env[k] = e;
            self.fine_mag[k] = self.mag[k] / e.max(1e-7);
        }
    }
}
