use std::f64::consts::{FRAC_1_SQRT_2, PI, TAU};

use crate::smoother::flush_denormal;

use super::{STEM_HOP_SIZE, STEM_STFT_SIZE};

pub const STEM_STFT_BINS: usize = STEM_STFT_SIZE / 2 + 1;
const HPSS_TIME_FRAMES: usize = 9;
const HPSS_FREQ_WINDOW: usize = 9;
const STFT_COLA_NORM: f64 = 1.5;
const HPSS_MASK_EPSILON: f64 = 1e-12;
const VOCAL_LOW_RAMP_START_HZ: f64 = 180.0;
const VOCAL_PASS_START_HZ: f64 = 280.0;
const VOCAL_PASS_END_HZ: f64 = 4_200.0;
const VOCAL_HIGH_RAMP_END_HZ: f64 = 6_500.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WhiteboxStemSplitterConfig {
    pub sample_rate_hz: f64,
    pub bass_crossover_hz: f64,
    pub bass_center_focus: f64,
}

impl Default for WhiteboxStemSplitterConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            bass_crossover_hz: 180.0,
            bass_center_focus: 0.75,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StemGains {
    pub drums: f32,
    pub bass: f32,
    pub vocals: f32,
    pub other: f32,
    pub drums_kill: bool,
    pub bass_kill: bool,
    pub vocals_kill: bool,
    pub other_kill: bool,
}

impl Default for StemGains {
    fn default() -> Self {
        Self {
            drums: 1.0,
            bass: 1.0,
            vocals: 1.0,
            other: 1.0,
            drums_kill: false,
            bass_kill: false,
            vocals_kill: false,
            other_kill: false,
        }
    }
}

impl StemGains {
    pub fn effective_linear(&self) -> [f64; 4] {
        let clamp_gain = |v: f32, kill: bool| -> f64 {
            if kill || !v.is_finite() {
                0.0
            } else {
                f64::from(v.clamp(0.0, 2.0))
            }
        };
        [
            clamp_gain(self.drums, self.drums_kill),
            clamp_gain(self.bass, self.bass_kill),
            clamp_gain(self.vocals, self.vocals_kill),
            clamp_gain(self.other, self.other_kill),
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct StemSplitFrame {
    pub drums_l: f64,
    pub drums_r: f64,
    pub bass_l: f64,
    pub bass_r: f64,
    pub vocals_l: f64,
    pub vocals_r: f64,
    pub other_l: f64,
    pub other_r: f64,
}

#[derive(Debug, Clone, Copy)]
struct BiquadSection {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl BiquadSection {
    fn butterworth_lowpass(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let safe_sr = sample_rate_hz.clamp(8_000.0, 384_000.0);
        let safe_fc = cutoff_hz.clamp(20.0, safe_sr * 0.45);
        let w0 = TAU * safe_fc / safe_sr;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * FRAC_1_SQRT_2);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let b1 = (1.0 - cos_w0) * inv_a0;
        let b0 = 0.5 * b1;
        let b2 = b0;
        let a1 = (-2.0 * cos_w0) * inv_a0;
        let a2 = (1.0 - alpha) * inv_a0;
        Self {
            b0,
            b1,
            b2,
            a1,
            a2,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let y = flush_denormal(self.b0 * x + self.z1);
        self.z1 = flush_denormal(self.b1 * x - self.a1 * y + self.z2);
        self.z2 = flush_denormal(self.b2 * x - self.a2 * y);
        y
    }
}

#[derive(Debug, Clone, Copy)]
struct Lr4LowpassStereo {
    l1: BiquadSection,
    l2: BiquadSection,
    r1: BiquadSection,
    r2: BiquadSection,
}

impl Lr4LowpassStereo {
    fn new(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let s = BiquadSection::butterworth_lowpass(cutoff_hz, sample_rate_hz);
        Self {
            l1: s,
            l2: s,
            r1: s,
            r2: s,
        }
    }

    fn set_cutoff(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        let s = BiquadSection::butterworth_lowpass(cutoff_hz, sample_rate_hz);
        self.l1.b0 = s.b0;
        self.l1.b1 = s.b1;
        self.l1.b2 = s.b2;
        self.l1.a1 = s.a1;
        self.l1.a2 = s.a2;
        self.l2.b0 = s.b0;
        self.l2.b1 = s.b1;
        self.l2.b2 = s.b2;
        self.l2.a1 = s.a1;
        self.l2.a2 = s.a2;
        self.r1.b0 = s.b0;
        self.r1.b1 = s.b1;
        self.r1.b2 = s.b2;
        self.r1.a1 = s.a1;
        self.r1.a2 = s.a2;
        self.r2.b0 = s.b0;
        self.r2.b1 = s.b1;
        self.r2.b2 = s.b2;
        self.r2.a1 = s.a1;
        self.r2.a2 = s.a2;
    }

    fn reset(&mut self) {
        self.l1.reset();
        self.l2.reset();
        self.r1.reset();
        self.r2.reset();
    }

    #[inline]
    fn process(&mut self, l: f64, r: f64) -> (f64, f64) {
        let bl = self.l2.process(self.l1.process(l));
        let br = self.r2.process(self.r1.process(r));
        (bl, br)
    }
}

#[inline]
fn median9(mut vals: [f64; 9]) -> f64 {
    for i in 1..9 {
        let key = vals[i];
        let mut j = i;
        while j > 0 && vals[j - 1] > key {
            vals[j] = vals[j - 1];
            j -= 1;
        }
        vals[j] = key;
    }
    vals[4]
}

fn vocal_formant_weight(freq_hz: f64) -> f64 {
    if freq_hz <= VOCAL_LOW_RAMP_START_HZ || freq_hz >= VOCAL_HIGH_RAMP_END_HZ {
        0.0
    } else if freq_hz < VOCAL_PASS_START_HZ {
        let t =
            (freq_hz - VOCAL_LOW_RAMP_START_HZ) / (VOCAL_PASS_START_HZ - VOCAL_LOW_RAMP_START_HZ);
        0.5 * (1.0 - (PI * t).cos())
    } else if freq_hz <= VOCAL_PASS_END_HZ {
        1.0
    } else {
        let t = (freq_hz - VOCAL_PASS_END_HZ) / (VOCAL_HIGH_RAMP_END_HZ - VOCAL_PASS_END_HZ);
        0.5 * (1.0 + (PI * t).cos())
    }
}

fn radix2_fft_1024(re: &mut [f64], im: &mut [f64], inverse: bool) {
    let n = re.len();
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }

    let sign = if inverse { 1.0 } else { -1.0 };
    let mut len = 2usize;
    while len <= n {
        let half = len >> 1;
        let angle_step = sign * TAU / (len as f64);
        let w_len_re = angle_step.cos();
        let w_len_im = angle_step.sin();
        let mut start = 0usize;
        while start < n {
            let mut w_re = 1.0;
            let mut w_im = 0.0;
            for offset in 0..half {
                let u = start + offset;
                let v = u + half;
                let v_re = re[v] * w_re - im[v] * w_im;
                let v_im = re[v] * w_im + im[v] * w_re;
                let u_re = re[u];
                let u_im = im[u];
                re[u] = u_re + v_re;
                im[u] = u_im + v_im;
                re[v] = u_re - v_re;
                im[v] = u_im - v_im;
                let next_re = w_re * w_len_re - w_im * w_len_im;
                let next_im = w_re * w_len_im + w_im * w_len_re;
                w_re = next_re;
                w_im = next_im;
            }
            start += len;
        }
        len <<= 1;
    }

    if inverse {
        let inv_n = 1.0 / (n as f64);
        for i in 0..n {
            re[i] = flush_denormal(re[i] * inv_n);
            im[i] = flush_denormal(im[i] * inv_n);
        }
    }
}

#[derive(Debug, Clone)]
pub struct WhiteboxStemSplitter {
    config: WhiteboxStemSplitterConfig,
    bass_filter: Lr4LowpassStereo,
    bass_delay_l: Vec<f64>,
    bass_delay_r: Vec<f64>,
    bass_delay_pos: usize,
    hann_window: Vec<f64>,
    vocal_weights: Vec<f64>,
    in_ring_l: Vec<f64>,
    in_ring_r: Vec<f64>,
    in_ring_pos: usize,
    hop_counter: usize,
    mag_history: Vec<f64>,
    mag_history_slot: usize,
    spec_re: Vec<f64>,
    spec_im: Vec<f64>,
    work_re: Vec<f64>,
    work_im: Vec<f64>,
    mask_drums: Vec<f64>,
    mask_vocals: Vec<f64>,
    mask_other: Vec<f64>,
    ola_drums_l: Vec<f64>,
    ola_drums_r: Vec<f64>,
    ola_vocals_l: Vec<f64>,
    ola_vocals_r: Vec<f64>,
    ola_other_l: Vec<f64>,
    ola_other_r: Vec<f64>,
    ola_read_pos: usize,
}

impl WhiteboxStemSplitter {
    pub fn new(config: WhiteboxStemSplitterConfig) -> Self {
        let safe_sr = if config.sample_rate_hz.is_finite() {
            config.sample_rate_hz.clamp(8_000.0, 384_000.0)
        } else {
            48_000.0
        };
        let safe_fc = if config.bass_crossover_hz.is_finite() {
            config.bass_crossover_hz.clamp(110.0, 260.0)
        } else {
            180.0
        };
        let safe_focus = if config.bass_center_focus.is_finite() {
            config.bass_center_focus.clamp(0.0, 1.0)
        } else {
            0.75
        };
        let normalized = WhiteboxStemSplitterConfig {
            sample_rate_hz: safe_sr,
            bass_crossover_hz: safe_fc,
            bass_center_focus: safe_focus,
        };

        let mut hann_window = vec![0.0; STEM_STFT_SIZE];
        let inv_n = TAU / (STEM_STFT_SIZE as f64);
        for (i, w) in hann_window.iter_mut().enumerate() {
            *w = 0.5 * (1.0 - (inv_n * (i as f64)).cos());
        }

        let mut vocal_weights = vec![0.0; STEM_STFT_BINS];
        let bin_hz = safe_sr / (STEM_STFT_SIZE as f64);
        for (k, w) in vocal_weights.iter_mut().enumerate() {
            *w = vocal_formant_weight((k as f64) * bin_hz);
        }

        Self {
            config: normalized,
            bass_filter: Lr4LowpassStereo::new(safe_fc, safe_sr),
            bass_delay_l: vec![0.0; STEM_STFT_SIZE],
            bass_delay_r: vec![0.0; STEM_STFT_SIZE],
            bass_delay_pos: 0,
            hann_window,
            vocal_weights,
            in_ring_l: vec![0.0; STEM_STFT_SIZE],
            in_ring_r: vec![0.0; STEM_STFT_SIZE],
            in_ring_pos: 0,
            hop_counter: 0,
            mag_history: vec![0.0; HPSS_TIME_FRAMES * STEM_STFT_BINS],
            mag_history_slot: 0,
            spec_re: vec![0.0; STEM_STFT_SIZE],
            spec_im: vec![0.0; STEM_STFT_SIZE],
            work_re: vec![0.0; STEM_STFT_SIZE],
            work_im: vec![0.0; STEM_STFT_SIZE],
            mask_drums: vec![0.0; STEM_STFT_BINS],
            mask_vocals: vec![0.0; STEM_STFT_BINS],
            mask_other: vec![0.0; STEM_STFT_BINS],
            ola_drums_l: vec![0.0; STEM_STFT_SIZE],
            ola_drums_r: vec![0.0; STEM_STFT_SIZE],
            ola_vocals_l: vec![0.0; STEM_STFT_SIZE],
            ola_vocals_r: vec![0.0; STEM_STFT_SIZE],
            ola_other_l: vec![0.0; STEM_STFT_SIZE],
            ola_other_r: vec![0.0; STEM_STFT_SIZE],
            ola_read_pos: 0,
        }
    }

    pub const fn latency_samples(&self) -> usize {
        STEM_STFT_SIZE
    }

    pub fn set_bass_crossover_hz(&mut self, cutoff_hz: f64) {
        if cutoff_hz.is_finite() {
            let clamped = cutoff_hz.clamp(110.0, 260.0);
            self.config.bass_crossover_hz = clamped;
            self.bass_filter
                .set_cutoff(clamped, self.config.sample_rate_hz);
        }
    }

    pub fn set_bass_center_focus(&mut self, focus: f64) {
        if focus.is_finite() {
            self.config.bass_center_focus = focus.clamp(0.0, 1.0);
        }
    }

    pub fn reset(&mut self) {
        self.bass_filter.reset();
        self.bass_delay_l.fill(0.0);
        self.bass_delay_r.fill(0.0);
        self.bass_delay_pos = 0;
        self.in_ring_l.fill(0.0);
        self.in_ring_r.fill(0.0);
        self.in_ring_pos = 0;
        self.hop_counter = 0;
        self.mag_history.fill(0.0);
        self.mag_history_slot = 0;
        self.spec_re.fill(0.0);
        self.spec_im.fill(0.0);
        self.work_re.fill(0.0);
        self.work_im.fill(0.0);
        self.mask_drums.fill(0.0);
        self.mask_vocals.fill(0.0);
        self.mask_other.fill(0.0);
        self.ola_drums_l.fill(0.0);
        self.ola_drums_r.fill(0.0);
        self.ola_vocals_l.fill(0.0);
        self.ola_vocals_r.fill(0.0);
        self.ola_other_l.fill(0.0);
        self.ola_other_r.fill(0.0);
        self.ola_read_pos = 0;
    }

    fn synthesize_masked_stem(
        spec: (&[f64], &[f64]),
        mask: &[f64],
        work: (&mut [f64], &mut [f64]),
        window: &[f64],
        ola: (&mut [f64], &mut [f64]),
    ) {
        let (spec_re, spec_im) = spec;
        let (work_re, work_im) = work;
        let (ola_l, ola_r) = ola;
        for (k, &m) in mask.iter().enumerate().take(STEM_STFT_BINS) {
            work_re[k] = spec_re[k] * m;
            work_im[k] = spec_im[k] * m;
            if k > 0 && k < STEM_STFT_BINS - 1 {
                let mirror = STEM_STFT_SIZE - k;
                work_re[mirror] = spec_re[mirror] * m;
                work_im[mirror] = spec_im[mirror] * m;
            }
        }
        radix2_fft_1024(work_re, work_im, true);
        let inv_cola = 1.0 / STFT_COLA_NORM;
        for i in 0..STEM_STFT_SIZE {
            let scale = window[i] * inv_cola;
            ola_l[i] = flush_denormal(ola_l[i] + work_re[i] * scale);
            ola_r[i] = flush_denormal(ola_r[i] + work_im[i] * scale);
        }
    }

    fn run_stft_hop(&mut self) {
        let start = self.in_ring_pos;
        for i in 0..STEM_STFT_SIZE {
            let idx = (start + i) & (STEM_STFT_SIZE - 1);
            let w = self.hann_window[i];
            self.spec_re[i] = flush_denormal(self.in_ring_l[idx] * w);
            self.spec_im[i] = flush_denormal(self.in_ring_r[idx] * w);
        }
        radix2_fft_1024(&mut self.spec_re, &mut self.spec_im, false);

        let slot_offset = self.mag_history_slot * STEM_STFT_BINS;
        for k in 0..STEM_STFT_BINS {
            let (xl_re, xl_im, xr_re, xr_im) = if k == 0 || k == STEM_STFT_BINS - 1 {
                (self.spec_re[k], 0.0, self.spec_im[k], 0.0)
            } else {
                let m = STEM_STFT_SIZE - k;
                let zk_re = self.spec_re[k];
                let zk_im = self.spec_im[k];
                let zm_re = self.spec_re[m];
                let zm_im = self.spec_im[m];
                (
                    0.5 * (zk_re + zm_re),
                    0.5 * (zk_im - zm_im),
                    0.5 * (zk_im + zm_im),
                    0.5 * (zm_re - zk_re),
                )
            };
            let power_l = xl_re * xl_re + xl_im * xl_im;
            let power_r = xr_re * xr_re + xr_im * xr_im;
            self.mag_history[slot_offset + k] = (0.5 * (power_l + power_r)).sqrt();
        }

        let current_slot = self.mag_history_slot;
        self.mag_history_slot = (self.mag_history_slot + 1) % HPSS_TIME_FRAMES;

        let half_f = HPSS_FREQ_WINDOW / 2;
        for k in 0..STEM_STFT_BINS {
            let mut time_vals = [0.0; HPSS_TIME_FRAMES];
            for (t, dst) in time_vals.iter_mut().enumerate() {
                *dst = self.mag_history[t * STEM_STFT_BINS + k];
            }
            let harmonic = median9(time_vals);

            let mut freq_vals = [0.0; HPSS_FREQ_WINDOW];
            for (idx, dst) in freq_vals.iter_mut().enumerate() {
                let bin = (k + idx).saturating_sub(half_f).min(STEM_STFT_BINS - 1);
                *dst = self.mag_history[current_slot * STEM_STFT_BINS + bin];
            }
            let percussive = median9(freq_vals);

            let h2 = harmonic * harmonic;
            let p2 = percussive * percussive;
            let m_p = (p2 / (h2 + p2 + HPSS_MASK_EPSILON)).clamp(0.0, 1.0);
            let m_h = 1.0 - m_p;

            let (xl_re, xl_im, xr_re, xr_im) = if k == 0 || k == STEM_STFT_BINS - 1 {
                (self.spec_re[k], 0.0, self.spec_im[k], 0.0)
            } else {
                let m = STEM_STFT_SIZE - k;
                let zk_re = self.spec_re[k];
                let zk_im = self.spec_im[k];
                let zm_re = self.spec_re[m];
                let zm_im = self.spec_im[m];
                (
                    0.5 * (zk_re + zm_re),
                    0.5 * (zk_im - zm_im),
                    0.5 * (zk_im + zm_im),
                    0.5 * (zm_re - zk_re),
                )
            };
            let mid_re = 0.5 * (xl_re + xr_re);
            let mid_im = 0.5 * (xl_im + xr_im);
            let side_re = 0.5 * (xl_re - xr_re);
            let side_im = 0.5 * (xl_im - xr_im);
            let e_mid = mid_re * mid_re + mid_im * mid_im;
            let e_side = side_re * side_re + side_im * side_im;
            let center_corr = (e_mid / (e_mid + e_side + HPSS_MASK_EPSILON)).clamp(0.0, 1.0);
            let m_v = (center_corr * self.vocal_weights[k]).clamp(0.0, 1.0);

            let vocal_mask = m_h * m_v;
            let other_mask = 1.0 - m_p - vocal_mask;

            self.mask_drums[k] = m_p;
            self.mask_vocals[k] = vocal_mask;
            self.mask_other[k] = other_mask;
        }

        Self::synthesize_masked_stem(
            (&self.spec_re, &self.spec_im),
            &self.mask_drums,
            (&mut self.work_re, &mut self.work_im),
            &self.hann_window,
            (&mut self.ola_drums_l, &mut self.ola_drums_r),
        );
        Self::synthesize_masked_stem(
            (&self.spec_re, &self.spec_im),
            &self.mask_vocals,
            (&mut self.work_re, &mut self.work_im),
            &self.hann_window,
            (&mut self.ola_vocals_l, &mut self.ola_vocals_r),
        );
        Self::synthesize_masked_stem(
            (&self.spec_re, &self.spec_im),
            &self.mask_other,
            (&mut self.work_re, &mut self.work_im),
            &self.hann_window,
            (&mut self.ola_other_l, &mut self.ola_other_r),
        );
    }

    fn shift_ola_buffers(&mut self) {
        let tail = STEM_STFT_SIZE - STEM_HOP_SIZE;
        self.ola_drums_l
            .copy_within(STEM_HOP_SIZE..STEM_STFT_SIZE, 0);
        self.ola_drums_r
            .copy_within(STEM_HOP_SIZE..STEM_STFT_SIZE, 0);
        self.ola_vocals_l
            .copy_within(STEM_HOP_SIZE..STEM_STFT_SIZE, 0);
        self.ola_vocals_r
            .copy_within(STEM_HOP_SIZE..STEM_STFT_SIZE, 0);
        self.ola_other_l
            .copy_within(STEM_HOP_SIZE..STEM_STFT_SIZE, 0);
        self.ola_other_r
            .copy_within(STEM_HOP_SIZE..STEM_STFT_SIZE, 0);
        for i in tail..STEM_STFT_SIZE {
            self.ola_drums_l[i] = 0.0;
            self.ola_drums_r[i] = 0.0;
            self.ola_vocals_l[i] = 0.0;
            self.ola_vocals_r[i] = 0.0;
            self.ola_other_l[i] = 0.0;
            self.ola_other_r[i] = 0.0;
        }
    }

    pub fn process_sample(&mut self, in_l: f64, in_r: f64) -> StemSplitFrame {
        let safe_l = if in_l.is_finite() {
            flush_denormal(in_l)
        } else {
            0.0
        };
        let safe_r = if in_r.is_finite() {
            flush_denormal(in_r)
        } else {
            0.0
        };

        let (raw_bass_l, raw_bass_r) = self.bass_filter.process(safe_l, safe_r);
        let mid_bass = 0.5 * (raw_bass_l + raw_bass_r);
        let side_bass = 0.5 * (raw_bass_l - raw_bass_r);
        let side_keep = 1.0 - self.config.bass_center_focus;
        let bass_l = flush_denormal(mid_bass + side_keep * side_bass);
        let bass_r = flush_denormal(mid_bass - side_keep * side_bass);

        let midhigh_l = flush_denormal(safe_l - bass_l);
        let midhigh_r = flush_denormal(safe_r - bass_r);

        let delayed_bass_l = self.bass_delay_l[self.bass_delay_pos];
        let delayed_bass_r = self.bass_delay_r[self.bass_delay_pos];
        self.bass_delay_l[self.bass_delay_pos] = bass_l;
        self.bass_delay_r[self.bass_delay_pos] = bass_r;
        self.bass_delay_pos = (self.bass_delay_pos + 1) & (STEM_STFT_SIZE - 1);

        let out = StemSplitFrame {
            drums_l: flush_denormal(self.ola_drums_l[self.ola_read_pos]),
            drums_r: flush_denormal(self.ola_drums_r[self.ola_read_pos]),
            bass_l: flush_denormal(delayed_bass_l),
            bass_r: flush_denormal(delayed_bass_r),
            vocals_l: flush_denormal(self.ola_vocals_l[self.ola_read_pos]),
            vocals_r: flush_denormal(self.ola_vocals_r[self.ola_read_pos]),
            other_l: flush_denormal(self.ola_other_l[self.ola_read_pos]),
            other_r: flush_denormal(self.ola_other_r[self.ola_read_pos]),
        };

        self.in_ring_l[self.in_ring_pos] = midhigh_l;
        self.in_ring_r[self.in_ring_pos] = midhigh_r;
        self.in_ring_pos = (self.in_ring_pos + 1) & (STEM_STFT_SIZE - 1);

        self.ola_read_pos += 1;
        self.hop_counter += 1;
        if self.hop_counter >= STEM_HOP_SIZE {
            self.hop_counter = 0;
            self.ola_read_pos = 0;
            self.shift_ola_buffers();
            self.run_stft_hop();
        }

        out
    }
}
