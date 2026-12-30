use std::f64::consts::PI;

use super::{VOCODER_DSP_LPC_ENVELOPE_BINS, linear_to_db, sanitize_f64, sanitize_f64_to_f32};

const LPC_FRAME_SIZE: usize = 256;
const LPC_HOP_SIZE: usize = 64;
const LPC_MAX_ORDER: usize = 16;

#[derive(Debug, Clone, Copy)]
pub(crate) struct LpcTalkboxCore {
    sample_rate: f64,
    lpc_order: usize,
    ring_buf: [f64; LPC_FRAME_SIZE],
    hann_window: [f64; LPC_FRAME_SIZE],
    write_pos: usize,
    hop_counter: usize,
    k_target: [f64; LPC_MAX_ORDER + 1],
    k_smooth: [f64; LPC_MAX_ORDER + 1],
    a_coeffs: [f64; LPC_MAX_ORDER + 1],
    b_left: [f64; LPC_MAX_ORDER + 1],
    b_right: [f64; LPC_MAX_ORDER + 1],
    mod_env: f64,
    env_attack: f64,
    env_release: f64,
    gain_scale: f64,
    envelope_db: [f32; VOCODER_DSP_LPC_ENVELOPE_BINS],
    formant_peaks_hz: [f32; 4],
}

impl LpcTalkboxCore {
    pub(crate) fn new(sample_rate: f64) -> Self {
        let sr = sample_rate.clamp(8_000.0, 384_000.0);
        let mut hann_window = [0.0; LPC_FRAME_SIZE];
        let denom = (LPC_FRAME_SIZE - 1) as f64;
        for (idx, slot) in hann_window.iter_mut().enumerate() {
            *slot = 0.5 * (1.0 - (2.0 * PI * (idx as f64) / denom).cos());
        }
        Self {
            sample_rate: sr,
            lpc_order: 12,
            ring_buf: [0.0; LPC_FRAME_SIZE],
            hann_window,
            write_pos: 0,
            hop_counter: 0,
            k_target: [0.0; LPC_MAX_ORDER + 1],
            k_smooth: [0.0; LPC_MAX_ORDER + 1],
            a_coeffs: [0.0; LPC_MAX_ORDER + 1],
            b_left: [0.0; LPC_MAX_ORDER + 1],
            b_right: [0.0; LPC_MAX_ORDER + 1],
            mod_env: 0.0,
            env_attack: 1.0 - (-1.0 / (0.005 * sr)).exp(),
            env_release: 1.0 - (-1.0 / (0.045 * sr)).exp(),
            gain_scale: 0.25,
            envelope_db: [-120.0; VOCODER_DSP_LPC_ENVELOPE_BINS],
            formant_peaks_hz: [0.0; 4],
        }
    }

    pub(crate) fn reset(&mut self) {
        self.ring_buf = [0.0; LPC_FRAME_SIZE];
        self.write_pos = 0;
        self.hop_counter = 0;
        self.k_target = [0.0; LPC_MAX_ORDER + 1];
        self.k_smooth = [0.0; LPC_MAX_ORDER + 1];
        self.a_coeffs = [0.0; LPC_MAX_ORDER + 1];
        self.b_left = [0.0; LPC_MAX_ORDER + 1];
        self.b_right = [0.0; LPC_MAX_ORDER + 1];
        self.mod_env = 0.0;
        self.gain_scale = 0.25;
        self.envelope_db = [-120.0; VOCODER_DSP_LPC_ENVELOPE_BINS];
        self.formant_peaks_hz = [0.0; 4];
    }

    pub(crate) fn set_order(&mut self, order: usize) {
        self.lpc_order = order.clamp(8, LPC_MAX_ORDER);
    }

    #[inline]
    pub(crate) fn process_sample(&mut self, mod_mono: f64, car_l: f64, car_r: f64) -> (f64, f64) {
        let m = sanitize_f64(mod_mono);
        let c_l = sanitize_f64(car_l);
        let c_r = sanitize_f64(car_r);

        let m_abs = m.abs();
        let coeff = if m_abs > self.mod_env {
            self.env_attack
        } else {
            self.env_release
        };
        self.mod_env = sanitize_f64(self.mod_env + coeff * (m_abs - self.mod_env));

        self.ring_buf[self.write_pos] = m;
        self.write_pos = (self.write_pos + 1) % LPC_FRAME_SIZE;
        self.hop_counter += 1;

        if self.hop_counter >= LPC_HOP_SIZE {
            self.hop_counter = 0;
            self.update_lpc_model();
        }

        let order = self.lpc_order;
        for idx in 1..=order {
            let next = self.k_smooth[idx] + 0.02 * (self.k_target[idx] - self.k_smooth[idx]);
            self.k_smooth[idx] = sanitize_f64(next.clamp(-0.992, 0.992));
        }

        let drive = sanitize_f64(self.mod_env * self.gain_scale).clamp(0.0, 2.0);
        let mut f_l = sanitize_f64(c_l * drive);
        let mut f_r = sanitize_f64(c_r * drive);

        for stage in (1..=order).rev() {
            let k = self.k_smooth[stage];
            let prev_bl = self.b_left[stage - 1];
            f_l = sanitize_f64(f_l - k * prev_bl);
            self.b_left[stage] = sanitize_f64(prev_bl + k * f_l);

            let prev_br = self.b_right[stage - 1];
            f_r = sanitize_f64(f_r - k * prev_br);
            self.b_right[stage] = sanitize_f64(prev_br + k * f_r);
        }

        self.b_left[0] = sanitize_f64(f_l.clamp(-8.0, 8.0));
        self.b_right[0] = sanitize_f64(f_r.clamp(-8.0, 8.0));

        let out_l = sanitize_f64((f_l * 1.4).tanh());
        let out_r = sanitize_f64((f_r * 1.4).tanh());
        (out_l, out_r)
    }

    fn update_lpc_model(&mut self) {
        let order = self.lpc_order;
        let mut windowed = [0.0; LPC_FRAME_SIZE];
        for (i, slot) in windowed.iter_mut().enumerate() {
            let pos = (self.write_pos + i) % LPC_FRAME_SIZE;
            *slot = self.ring_buf[pos] * self.hann_window[i];
        }

        let mut autocorr = [0.0; LPC_MAX_ORDER + 1];
        for (lag, r_slot) in autocorr.iter_mut().enumerate().take(order + 1) {
            let mut sum = 0.0;
            for i in lag..LPC_FRAME_SIZE {
                sum += windowed[i] * windowed[i - lag];
            }
            *r_slot = sanitize_f64(sum);
        }

        autocorr[0] = sanitize_f64(autocorr[0] * 1.002 + 1.0e-9);
        let r0 = autocorr[0];

        let mut a = [0.0; LPC_MAX_ORDER + 1];
        let mut a_prev = [0.0; LPC_MAX_ORDER + 1];
        let mut k_new = [0.0; LPC_MAX_ORDER + 1];
        let mut pred_err = r0;

        for m in 1..=order {
            let mut num = autocorr[m];
            for j in 1..m {
                num += a_prev[j] * autocorr[m - j];
            }
            let km = if pred_err > 1.0e-12 {
                (-num / pred_err).clamp(-0.992, 0.992)
            } else {
                0.0
            };
            k_new[m] = sanitize_f64(km);
            a[m] = km;
            for j in 1..m {
                a[j] = sanitize_f64(a_prev[j] + km * a_prev[m - j]);
            }
            a_prev[1..=m].copy_from_slice(&a[1..=m]);
            pred_err = sanitize_f64((pred_err * (1.0 - km * km)).max(1.0e-12));
        }

        self.k_target = k_new;
        self.a_coeffs = a;
        self.gain_scale = (pred_err / r0).sqrt().clamp(0.05, 1.0);
        self.update_envelope_and_formants();
    }

    fn update_envelope_and_formants(&mut self) {
        let min_hz = 80.0;
        let max_hz = (self.sample_rate * 0.45).max(1_000.0);
        let ratio = max_hz / min_hz;
        let denom = (VOCODER_DSP_LPC_ENVELOPE_BINS - 1) as f64;
        let order = self.lpc_order;

        let mut freqs = [0.0; VOCODER_DSP_LPC_ENVELOPE_BINS];
        let mut mags = [0.0; VOCODER_DSP_LPC_ENVELOPE_BINS];

        for bin in 0..VOCODER_DSP_LPC_ENVELOPE_BINS {
            let t = (bin as f64) / denom;
            let fc = min_hz * ratio.powf(t);
            freqs[bin] = fc;
            let omega = 2.0 * PI * fc / self.sample_rate;
            let mut re = 1.0;
            let mut im = 0.0;
            for (m, &coeff) in self.a_coeffs.iter().enumerate().take(order + 1).skip(1) {
                let angle = omega * (m as f64);
                re += coeff * angle.cos();
                im -= coeff * angle.sin();
            }
            let mag_sq = (re * re + im * im).max(1.0e-6);
            let mag = (self.gain_scale / mag_sq.sqrt()).clamp(1.0e-6, 16.0);
            mags[bin] = mag;
            self.envelope_db[bin] = linear_to_db(mag);
        }

        let mut peaks = [0.0_f32; 4];
        let mut peak_count = 0usize;
        for bin in 1..(VOCODER_DSP_LPC_ENVELOPE_BINS - 1) {
            let fc = freqs[bin];
            if !(150.0..=5_000.0).contains(&fc) {
                continue;
            }
            if mags[bin] > mags[bin - 1] && mags[bin] > mags[bin + 1] {
                peaks[peak_count] = sanitize_f64_to_f32(fc);
                peak_count += 1;
                if peak_count >= 4 {
                    break;
                }
            }
        }
        self.formant_peaks_hz = peaks;
    }

    pub(crate) fn envelope_db(&self) -> [f32; VOCODER_DSP_LPC_ENVELOPE_BINS] {
        self.envelope_db
    }

    pub(crate) fn formant_peaks_hz(&self) -> [f32; 4] {
        self.formant_peaks_hz
    }
}
