use std::f64::consts::TAU;

use crate::smoother::{ParamSmoother, flush_denormal};

use super::adaa_shaper::eval_f0;
use super::params::{
    AUTO_GAIN_MAX_DB, DspTopology, METER_FLOOR_DB, SaturatorMeterSnapshot, db_to_linear,
    linear_to_db,
};
use super::{DSP_BAND_COUNT, DSP_HARMONIC_BINS, DSP_SPECTRUM_BINS};

const FFT_SIZE: usize = DSP_SPECTRUM_BINS * 2;
const THD_POINTS: usize = 64;

#[derive(Debug, Clone, Copy)]
pub struct BandEnvelopeFollower {
    sample_rate: f64,
    attack_coeff: f64,
    release_coeff: f64,
    attack_ms: f32,
    release_ms: f32,
    env_sq: f64,
}

impl BandEnvelopeFollower {
    pub fn new(sample_rate: f64) -> Self {
        let mut follower = Self {
            sample_rate: sample_rate.max(1000.0),
            attack_coeff: 0.01,
            release_coeff: 0.001,
            attack_ms: -1.0,
            release_ms: -1.0,
            env_sq: 0.0,
        };
        follower.set_times(10.0, 80.0);
        follower
    }

    pub fn set_times(&mut self, attack_ms: f32, release_ms: f32) {
        if (self.attack_ms - attack_ms).abs() > 1e-6 {
            self.attack_ms = attack_ms;
            let samples = (f64::from(attack_ms).max(0.5) * 0.001 * self.sample_rate).max(1.0);
            self.attack_coeff = (1.0 - (-1.0 / samples).exp()).clamp(1e-6, 1.0);
        }
        if (self.release_ms - release_ms).abs() > 1e-6 {
            self.release_ms = release_ms;
            let samples = (f64::from(release_ms).max(5.0) * 0.001 * self.sample_rate).max(1.0);
            self.release_coeff = (1.0 - (-1.0 / samples).exp()).clamp(1e-6, 1.0);
        }
    }

    pub fn reset(&mut self) {
        self.env_sq = 0.0;
    }

    #[inline]
    pub fn process(&mut self, left: f64, right: f64, dynamics_depth: f64) -> (f64, f32) {
        let energy = 0.5 * (left * left + right * right);
        let coeff = if energy > self.env_sq {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.env_sq = flush_denormal(self.env_sq + coeff * (energy - self.env_sq));
        let rms = self.env_sq.max(0.0).sqrt();
        let env_norm = (rms * 2.0).clamp(0.0, 2.0);
        let mod_db = dynamics_depth * 12.0 * env_norm;
        let mod_norm = (mod_db / 24.0).clamp(-1.0, 1.0) as f32;
        (mod_db, mod_norm)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct AutoRmsCompensator {
    rms_alpha: f64,
    dry_sq: f64,
    wet_sq: f64,
    gain_db_smoother: ParamSmoother,
}

impl AutoRmsCompensator {
    pub fn new(sample_rate: f64) -> Self {
        let sr = sample_rate.max(1000.0);
        let samples = (0.040 * sr).max(1.0);
        let rms_alpha = (1.0 - (-1.0 / samples).exp()).clamp(1e-6, 1.0);
        Self {
            rms_alpha,
            dry_sq: 0.0,
            wet_sq: 0.0,
            gain_db_smoother: ParamSmoother::new(0.0, 25.0, sr),
        }
    }

    pub fn reset(&mut self) {
        self.dry_sq = 0.0;
        self.wet_sq = 0.0;
        self.gain_db_smoother.reset(0.0);
    }

    #[inline]
    pub fn process(
        &mut self,
        dry_l: f64,
        dry_r: f64,
        wet_l: f64,
        wet_r: f64,
        enabled: bool,
    ) -> (f64, f32) {
        let d_e = 0.5 * (dry_l * dry_l + dry_r * dry_r);
        let w_e = 0.5 * (wet_l * wet_l + wet_r * wet_r);
        self.dry_sq = flush_denormal(self.dry_sq + self.rms_alpha * (d_e - self.dry_sq));
        self.wet_sq = flush_denormal(self.wet_sq + self.rms_alpha * (w_e - self.wet_sq));

        let target_db = if enabled && self.dry_sq > 1e-10 && self.wet_sq > 1e-10 {
            let ratio_db = 10.0 * (self.dry_sq / self.wet_sq).log10();
            if ratio_db.is_finite() {
                ratio_db.clamp(-AUTO_GAIN_MAX_DB, AUTO_GAIN_MAX_DB)
            } else {
                0.0
            }
        } else {
            0.0
        };
        self.gain_db_smoother.set_target(target_db);
        let gain_db = self.gain_db_smoother.next();
        (db_to_linear(gain_db), gain_db as f32)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TelemetryAccumulator {
    rms_alpha: f64,
    band_in_sq: [f64; DSP_BAND_COUNT],
    band_out_sq: [f64; DSP_BAND_COUNT],
    band_env_mod: [f32; DSP_BAND_COUNT],
    band_auto_gain_db: [f32; DSP_BAND_COUNT],
    global_auto_gain_db: f32,
    active_point_in: f32,
    active_point_out: f32,
    pre_buf: [f64; FFT_SIZE],
    post_buf: [f64; FFT_SIZE],
    buf_pos: usize,
    pre_spectrum_db: [f32; DSP_SPECTRUM_BINS],
    post_spectrum_db: [f32; DSP_SPECTRUM_BINS],
    harmonic_thd_db: [f32; DSP_HARMONIC_BINS],
    total_thd_pct: f32,
}

impl TelemetryAccumulator {
    pub fn new(sample_rate: f64) -> Self {
        let sr = sample_rate.max(1000.0);
        let samples = (0.030 * sr).max(1.0);
        let rms_alpha = (1.0 - (-1.0 / samples).exp()).clamp(1e-6, 1.0);
        Self {
            rms_alpha,
            band_in_sq: [0.0; DSP_BAND_COUNT],
            band_out_sq: [0.0; DSP_BAND_COUNT],
            band_env_mod: [0.0; DSP_BAND_COUNT],
            band_auto_gain_db: [0.0; DSP_BAND_COUNT],
            global_auto_gain_db: 0.0,
            active_point_in: 0.0,
            active_point_out: 0.0,
            pre_buf: [0.0; FFT_SIZE],
            post_buf: [0.0; FFT_SIZE],
            buf_pos: 0,
            pre_spectrum_db: [METER_FLOOR_DB; DSP_SPECTRUM_BINS],
            post_spectrum_db: [METER_FLOOR_DB; DSP_SPECTRUM_BINS],
            harmonic_thd_db: [METER_FLOOR_DB; DSP_HARMONIC_BINS],
            total_thd_pct: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.band_in_sq = [0.0; DSP_BAND_COUNT];
        self.band_out_sq = [0.0; DSP_BAND_COUNT];
        self.band_env_mod = [0.0; DSP_BAND_COUNT];
        self.band_auto_gain_db = [0.0; DSP_BAND_COUNT];
        self.global_auto_gain_db = 0.0;
        self.active_point_in = 0.0;
        self.active_point_out = 0.0;
        self.pre_buf = [0.0; FFT_SIZE];
        self.post_buf = [0.0; FFT_SIZE];
        self.buf_pos = 0;
        self.pre_spectrum_db = [METER_FLOOR_DB; DSP_SPECTRUM_BINS];
        self.post_spectrum_db = [METER_FLOOR_DB; DSP_SPECTRUM_BINS];
        self.harmonic_thd_db = [METER_FLOOR_DB; DSP_HARMONIC_BINS];
        self.total_thd_pct = 0.0;
    }

    #[inline]
    #[expect(clippy::too_many_arguments)]
    pub fn record_band(
        &mut self,
        band: usize,
        in_l: f64,
        in_r: f64,
        out_l: f64,
        out_r: f64,
        env_mod: f32,
        auto_gain_db: f32,
    ) {
        let in_e = 0.5 * (in_l * in_l + in_r * in_r);
        let out_e = 0.5 * (out_l * out_l + out_r * out_r);
        self.band_in_sq[band] =
            flush_denormal(self.band_in_sq[band] + self.rms_alpha * (in_e - self.band_in_sq[band]));
        self.band_out_sq[band] = flush_denormal(
            self.band_out_sq[band] + self.rms_alpha * (out_e - self.band_out_sq[band]),
        );
        self.band_env_mod[band] = if env_mod.is_finite() { env_mod } else { 0.0 };
        self.band_auto_gain_db[band] = if auto_gain_db.is_finite() {
            auto_gain_db
        } else {
            0.0
        };
    }

    #[inline]
    #[expect(clippy::too_many_arguments)]
    pub fn record_frame(
        &mut self,
        pre_mono: f64,
        post_mono: f64,
        active_in: f64,
        active_out: f64,
        global_auto_gain_db: f32,
        selected_band: usize,
        selected_topology: DspTopology,
        selected_drive_linear: f64,
        selected_bias_dc: f64,
        selected_bypass: bool,
    ) {
        self.active_point_in = active_in.clamp(-4.0, 4.0) as f32;
        self.active_point_out = active_out.clamp(-4.0, 4.0) as f32;
        self.global_auto_gain_db = if global_auto_gain_db.is_finite() {
            global_auto_gain_db
        } else {
            0.0
        };
        self.pre_buf[self.buf_pos] = pre_mono;
        self.post_buf[self.buf_pos] = post_mono;
        self.buf_pos += 1;
        if self.buf_pos >= FFT_SIZE {
            self.buf_pos = 0;
            compute_spectrum_db(&self.pre_buf, &mut self.pre_spectrum_db);
            compute_spectrum_db(&self.post_buf, &mut self.post_spectrum_db);
            let band_rms = self.band_in_sq[selected_band].max(0.0).sqrt();
            compute_live_harmonics(
                band_rms,
                selected_topology,
                selected_drive_linear,
                selected_bias_dc,
                selected_bypass,
                &mut self.harmonic_thd_db,
                &mut self.total_thd_pct,
            );
        }
    }

    pub fn snapshot(&self) -> SaturatorMeterSnapshot {
        let mut band_in_db = [METER_FLOOR_DB; DSP_BAND_COUNT];
        let mut band_out_db = [METER_FLOOR_DB; DSP_BAND_COUNT];
        let mut i = 0;
        while i < DSP_BAND_COUNT {
            band_in_db[i] = linear_to_db(self.band_in_sq[i].max(0.0).sqrt());
            band_out_db[i] = linear_to_db(self.band_out_sq[i].max(0.0).sqrt());
            i += 1;
        }
        SaturatorMeterSnapshot {
            band_in_db,
            band_out_db,
            band_env_mod: self.band_env_mod,
            band_auto_gain_db: self.band_auto_gain_db,
            pre_spectrum_db: self.pre_spectrum_db,
            post_spectrum_db: self.post_spectrum_db,
            harmonic_thd_db: self.harmonic_thd_db,
            total_thd_pct: self.total_thd_pct,
            active_point_in: self.active_point_in,
            active_point_out: self.active_point_out,
            global_auto_gain_db: self.global_auto_gain_db,
        }
    }
}

fn compute_spectrum_db(samples: &[f64; FFT_SIZE], out_db: &mut [f32; DSP_SPECTRUM_BINS]) {
    let mut re = [0.0_f64; FFT_SIZE];
    let mut im = [0.0_f64; FFT_SIZE];
    let denom = (FFT_SIZE - 1) as f64;
    let mut i = 0;
    while i < FFT_SIZE {
        let w = 0.5 * (1.0 - (TAU * (i as f64) / denom).cos());
        re[i] = samples[i] * w;
        i += 1;
    }

    let mut j = 0_usize;
    let mut idx = 1_usize;
    while idx < FFT_SIZE {
        let mut bit = FFT_SIZE >> 1;
        while (j & bit) != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if idx < j {
            re.swap(idx, j);
            im.swap(idx, j);
        }
        idx += 1;
    }

    let mut len = 2_usize;
    while len <= FFT_SIZE {
        let half = len >> 1;
        let angle_step = -TAU / (len as f64);
        let mut start = 0_usize;
        while start < FFT_SIZE {
            let mut k = 0_usize;
            while k < half {
                let angle = angle_step * (k as f64);
                let wr = angle.cos();
                let wi = angle.sin();
                let u_re = re[start + k];
                let u_im = im[start + k];
                let v_re = re[start + k + half] * wr - im[start + k + half] * wi;
                let v_im = re[start + k + half] * wi + im[start + k + half] * wr;
                re[start + k] = u_re + v_re;
                im[start + k] = u_im + v_im;
                re[start + k + half] = u_re - v_re;
                im[start + k + half] = u_im - v_im;
                k += 1;
            }
            start += len;
        }
        len <<= 1;
    }

    let scale = 2.0 / (FFT_SIZE as f64);
    let mut bin = 0_usize;
    while bin < DSP_SPECTRUM_BINS {
        let mag = (re[bin] * re[bin] + im[bin] * im[bin]).sqrt() * scale;
        out_db[bin] = linear_to_db(mag);
        bin += 1;
    }
}

fn compute_live_harmonics(
    band_rms: f64,
    topology: DspTopology,
    drive_linear: f64,
    bias_dc: f64,
    bypass: bool,
    out_db: &mut [f32; DSP_HARMONIC_BINS],
    total_thd_pct: &mut f32,
) {
    if !band_rms.is_finite() || band_rms < 1e-6 {
        *out_db = [METER_FLOOR_DB; DSP_HARMONIC_BINS];
        *total_thd_pct = 0.0;
        return;
    }

    let amp = (band_rms * std::f64::consts::SQRT_2).clamp(1e-4, 2.0);
    let mut wave = [0.0_f64; THD_POINTS];
    let mut mean = 0.0_f64;
    let mut n = 0_usize;
    while n < THD_POINTS {
        let phase = TAU * (n as f64) / (THD_POINTS as f64);
        let x = amp * phase.sin();
        let y = if bypass || (drive_linear <= 1.0001 && bias_dc.abs() <= 1e-6) {
            x
        } else {
            eval_f0(topology, drive_linear * (x + bias_dc))
        };
        wave[n] = y;
        mean += y;
        n += 1;
    }
    mean /= THD_POINTS as f64;

    let mut fundamental_amp = 0.0_f64;
    let mut harm_sq_sum = 0.0_f64;
    let norm = 2.0 / (THD_POINTS as f64);
    let mut h = 1_usize;
    while h <= DSP_HARMONIC_BINS {
        let mut re = 0.0_f64;
        let mut im = 0.0_f64;
        let mut i = 0_usize;
        while i < THD_POINTS {
            let angle = TAU * ((h * i) as f64) / (THD_POINTS as f64);
            let s = wave[i] - mean;
            re += s * angle.cos();
            im -= s * angle.sin();
            i += 1;
        }
        let mag = (re * re + im * im).sqrt() * norm;
        out_db[h - 1] = linear_to_db(mag);
        if h == 1 {
            fundamental_amp = mag;
        } else {
            harm_sq_sum += mag * mag;
        }
        h += 1;
    }

    if fundamental_amp > 1e-7 {
        let pct = (harm_sq_sum.sqrt() / fundamental_amp) * 100.0;
        *total_thd_pct = if pct.is_finite() {
            pct.clamp(0.0, 200.0) as f32
        } else {
            0.0
        };
    } else {
        *total_thd_pct = 0.0;
    }
}
