use std::f32::consts::PI;

pub const SPECTRUM_BIN_COUNT: usize = 64;
pub const SCOPE_SAMPLE_COUNT: usize = 128;
pub const FFT_WINDOW_SIZE: usize = 1024;
pub const MIN_SPECTRUM_FREQ_HZ: f32 = 20.0;
pub const MAX_SPECTRUM_FREQ_HZ: f32 = 20_000.0;
pub const SPECTRUM_FLOOR_DB: f32 = -90.0;
pub const LUFS_SILENCE_FLOOR: f32 = -70.0;
pub const TRUE_PEAK_CLIP_THRESHOLD_DBTP: f32 = -0.1;

const MOMENTARY_WINDOW_BLOCKS: usize = 4;
const SHORT_TERM_WINDOW_BLOCKS: usize = 30;
const MAX_GATED_HISTORY: usize = 600;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RealtimeAcousticFrame {
    pub sample_rate_hz: u32,
    pub frame_seq: u64,
    pub spectrum_db: [f32; SPECTRUM_BIN_COUNT],
    pub scope_left: [f32; SCOPE_SAMPLE_COUNT],
    pub scope_right: [f32; SCOPE_SAMPLE_COUNT],
    pub momentary_lufs: f32,
    pub short_term_lufs: f32,
    pub integrated_lufs: f32,
    pub loudness_range_lu: f32,
    pub true_peak_left_dbtp: f32,
    pub true_peak_right_dbtp: f32,
    pub clip_left: bool,
    pub clip_right: bool,
    pub phase_correlation: f32,
}

impl Default for RealtimeAcousticFrame {
    fn default() -> Self {
        Self::silence(48_000)
    }
}

impl RealtimeAcousticFrame {
    pub fn silence(sample_rate_hz: u32) -> Self {
        Self {
            sample_rate_hz: sample_rate_hz.max(8_000),
            frame_seq: 0,
            spectrum_db: [SPECTRUM_FLOOR_DB; SPECTRUM_BIN_COUNT],
            scope_left: [0.0; SCOPE_SAMPLE_COUNT],
            scope_right: [0.0; SCOPE_SAMPLE_COUNT],
            momentary_lufs: LUFS_SILENCE_FLOOR,
            short_term_lufs: LUFS_SILENCE_FLOOR,
            integrated_lufs: LUFS_SILENCE_FLOOR,
            loudness_range_lu: 0.0,
            true_peak_left_dbtp: SPECTRUM_FLOOR_DB,
            true_peak_right_dbtp: SPECTRUM_FLOOR_DB,
            clip_left: false,
            clip_right: false,
            phase_correlation: 0.0,
        }
    }

    pub fn sanitize(&mut self) {
        if self.sample_rate_hz < 8_000 {
            self.sample_rate_hz = 48_000;
        }
        for bin in &mut self.spectrum_db {
            *bin = sanitize_db(*bin, SPECTRUM_FLOOR_DB, 0.0);
        }
        for sample in &mut self.scope_left {
            *sample = sanitize_sample(*sample);
        }
        for sample in &mut self.scope_right {
            *sample = sanitize_sample(*sample);
        }
        self.momentary_lufs = sanitize_db(self.momentary_lufs, LUFS_SILENCE_FLOOR, 6.0);
        self.short_term_lufs = sanitize_db(self.short_term_lufs, LUFS_SILENCE_FLOOR, 6.0);
        self.integrated_lufs = sanitize_db(self.integrated_lufs, LUFS_SILENCE_FLOOR, 6.0);
        self.loudness_range_lu = if self.loudness_range_lu.is_finite() {
            self.loudness_range_lu.clamp(0.0, 60.0)
        } else {
            0.0
        };
        self.true_peak_left_dbtp = sanitize_db(self.true_peak_left_dbtp, SPECTRUM_FLOOR_DB, 12.0);
        self.true_peak_right_dbtp = sanitize_db(self.true_peak_right_dbtp, SPECTRUM_FLOOR_DB, 12.0);
        self.phase_correlation = if self.phase_correlation.is_finite() {
            self.phase_correlation.clamp(-1.0, 1.0)
        } else {
            0.0
        };
    }

    pub fn is_all_finite(&self) -> bool {
        self.spectrum_db.iter().all(|v| v.is_finite())
            && self.scope_left.iter().all(|v| v.is_finite())
            && self.scope_right.iter().all(|v| v.is_finite())
            && self.momentary_lufs.is_finite()
            && self.short_term_lufs.is_finite()
            && self.integrated_lufs.is_finite()
            && self.loudness_range_lu.is_finite()
            && self.true_peak_left_dbtp.is_finite()
            && self.true_peak_right_dbtp.is_finite()
            && self.phase_correlation.is_finite()
    }
}

pub fn spectrum_bin_frequency_hz(index: usize) -> f32 {
    let clamped = index.min(SPECTRUM_BIN_COUNT - 1);
    let t = clamped as f32 / (SPECTRUM_BIN_COUNT - 1) as f32;
    let ratio = MAX_SPECTRUM_FREQ_HZ / MIN_SPECTRUM_FREQ_HZ;
    MIN_SPECTRUM_FREQ_HZ * ratio.powf(t)
}

#[derive(Debug, Clone, Copy)]
struct BiquadState {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn new(b0: f64, b1: f64, b2: f64, a1: f64, a2: f64) -> Self {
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

    fn process(&mut self, input: f64) -> f64 {
        let out = self.b0 * input + self.z1;
        self.z1 = self.b1 * input - self.a1 * out + self.z2;
        self.z2 = self.b2 * input - self.a2 * out;
        if out.is_finite() {
            out
        } else {
            self.z1 = 0.0;
            self.z2 = 0.0;
            0.0
        }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

#[derive(Debug, Clone, Copy)]
struct KWeightingFilter {
    shelf: BiquadState,
    highpass: BiquadState,
}

impl KWeightingFilter {
    fn new(sample_rate_hz: u32) -> Self {
        let fs = (sample_rate_hz.max(8_000)) as f64;
        let f0_shelf = 1681.974_450_955_533_f64;
        let gain_db = 3.999_843_853_973_347_f64;
        let q_shelf = 0.707_175_236_955_419_6_f64;
        let k_shelf = (std::f64::consts::PI * f0_shelf / fs).tan();
        let vh = 10.0_f64.powf(gain_db / 20.0);
        let vb = vh.powf(0.499_666_774_154_541_6);
        let a0_s = 1.0 + k_shelf / q_shelf + k_shelf * k_shelf;
        let shelf = BiquadState::new(
            (vh + vb * k_shelf / q_shelf + k_shelf * k_shelf) / a0_s,
            2.0 * (k_shelf * k_shelf - vh) / a0_s,
            (vh - vb * k_shelf / q_shelf + k_shelf * k_shelf) / a0_s,
            2.0 * (k_shelf * k_shelf - 1.0) / a0_s,
            (1.0 - k_shelf / q_shelf + k_shelf * k_shelf) / a0_s,
        );

        let f0_hp = 38.135_470_876_024_44_f64;
        let q_hp = 0.500_327_037_323_877_3_f64;
        let k_hp = (std::f64::consts::PI * f0_hp / fs).tan();
        let a0_h = 1.0 + k_hp / q_hp + k_hp * k_hp;
        let highpass = BiquadState::new(
            1.0 / a0_h,
            -2.0 / a0_h,
            1.0 / a0_h,
            2.0 * (k_hp * k_hp - 1.0) / a0_h,
            (1.0 - k_hp / q_hp + k_hp * k_hp) / a0_h,
        );

        Self { shelf, highpass }
    }

    fn process(&mut self, sample: f32) -> f64 {
        let s = if sample.is_finite() {
            f64::from(sample.clamp(-16.0, 16.0))
        } else {
            0.0
        };
        let stage1 = self.shelf.process(s);
        self.highpass.process(stage1)
    }

    fn reset(&mut self) {
        self.shelf.reset();
        self.highpass.reset();
    }
}

#[derive(Debug, Clone)]
pub struct RealtimeAcousticAnalyzer {
    sample_rate_hz: u32,
    frame_seq: u64,
    ring_mono: [f32; FFT_WINDOW_SIZE],
    ring_cursor: usize,
    k_left: KWeightingFilter,
    k_right: KWeightingFilter,
    block_energy_acc: f64,
    block_sample_count: usize,
    hop_samples: usize,
    recent_block_energies: Vec<f64>,
    gated_block_energies: Vec<f64>,
    short_term_lufs_history: Vec<f32>,
    latest_frame: RealtimeAcousticFrame,
}

impl RealtimeAcousticAnalyzer {
    pub fn new(sample_rate_hz: u32) -> Self {
        let sr = sample_rate_hz.max(8_000);
        let hop_samples = ((sr as f64) * 0.1).round().max(64.0) as usize;
        Self {
            sample_rate_hz: sr,
            frame_seq: 0,
            ring_mono: [0.0; FFT_WINDOW_SIZE],
            ring_cursor: 0,
            k_left: KWeightingFilter::new(sr),
            k_right: KWeightingFilter::new(sr),
            block_energy_acc: 0.0,
            block_sample_count: 0,
            hop_samples,
            recent_block_energies: Vec::with_capacity(SHORT_TERM_WINDOW_BLOCKS),
            gated_block_energies: Vec::with_capacity(MAX_GATED_HISTORY),
            short_term_lufs_history: Vec::with_capacity(MAX_GATED_HISTORY),
            latest_frame: RealtimeAcousticFrame::silence(sr),
        }
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn current_frame(&self) -> RealtimeAcousticFrame {
        self.latest_frame
    }

    pub fn reset_integrated(&mut self) {
        self.k_left.reset();
        self.k_right.reset();
        self.block_energy_acc = 0.0;
        self.block_sample_count = 0;
        self.recent_block_energies.clear();
        self.gated_block_energies.clear();
        self.short_term_lufs_history.clear();
        self.latest_frame.integrated_lufs = LUFS_SILENCE_FLOOR;
        self.latest_frame.loudness_range_lu = 0.0;
        self.latest_frame.clip_left = false;
        self.latest_frame.clip_right = false;
    }

    pub fn push_stereo_block(&mut self, left: &[f32], right: &[f32]) -> RealtimeAcousticFrame {
        let len = left.len().min(right.len());
        if len == 0 {
            return self.latest_frame;
        }

        let mut dot_lr = 0.0_f64;
        let mut energy_l = 0.0_f64;
        let mut energy_r = 0.0_f64;

        for i in 0..len {
            let l = sanitize_sample(left[i]);
            let r = sanitize_sample(right[i]);
            let mono = 0.5 * (l + r);
            self.ring_mono[self.ring_cursor] = mono;
            self.ring_cursor = (self.ring_cursor + 1) % FFT_WINDOW_SIZE;

            dot_lr += f64::from(l) * f64::from(r);
            energy_l += f64::from(l) * f64::from(l);
            energy_r += f64::from(r) * f64::from(r);

            let kl = self.k_left.process(l);
            let kr = self.k_right.process(r);
            self.block_energy_acc += kl * kl + kr * kr;
            self.block_sample_count += 1;

            if self.block_sample_count >= self.hop_samples {
                let mean_sq = self.block_energy_acc / (self.block_sample_count as f64);
                self.push_loudness_hop(mean_sq);
                self.block_energy_acc = 0.0;
                self.block_sample_count = 0;
            }
        }

        if self.recent_block_energies.is_empty() && self.block_sample_count > 0 {
            let partial_mean = self.block_energy_acc / (self.block_sample_count as f64);
            self.latest_frame.momentary_lufs = energy_to_lufs(partial_mean);
            self.latest_frame.short_term_lufs = self.latest_frame.momentary_lufs;
        } else {
            self.latest_frame.momentary_lufs =
                self.window_lufs(MOMENTARY_WINDOW_BLOCKS);
            self.latest_frame.short_term_lufs =
                self.window_lufs(SHORT_TERM_WINDOW_BLOCKS);
        }

        self.latest_frame.integrated_lufs = self.compute_gated_integrated_lufs();
        self.latest_frame.loudness_range_lu = self.compute_loudness_range_lu();

        let tp_l = estimate_true_peak_linear(&left[..len]);
        let tp_r = estimate_true_peak_linear(&right[..len]);
        let tp_l_db = linear_to_db_floor(tp_l, SPECTRUM_FLOOR_DB);
        let tp_r_db = linear_to_db_floor(tp_r, SPECTRUM_FLOOR_DB);
        self.latest_frame.true_peak_left_dbtp = tp_l_db;
        self.latest_frame.true_peak_right_dbtp = tp_r_db;
        self.latest_frame.clip_left = tp_l_db >= TRUE_PEAK_CLIP_THRESHOLD_DBTP || tp_l >= 1.0;
        self.latest_frame.clip_right = tp_r_db >= TRUE_PEAK_CLIP_THRESHOLD_DBTP || tp_r >= 1.0;

        let denom = (energy_l * energy_r).sqrt();
        self.latest_frame.phase_correlation = if denom > 1e-12 {
            (dot_lr / denom).clamp(-1.0, 1.0) as f32
        } else {
            0.0
        };

        fill_downsampled_scope(&left[..len], &mut self.latest_frame.scope_left);
        fill_downsampled_scope(&right[..len], &mut self.latest_frame.scope_right);

        self.compute_log_spectrum();

        self.frame_seq = self.frame_seq.saturating_add(1);
        self.latest_frame.frame_seq = self.frame_seq;
        self.latest_frame.sanitize();
        self.latest_frame
    }

    fn push_loudness_hop(&mut self, mean_sq: f64) {
        let clamped = if mean_sq.is_finite() && mean_sq > 0.0 {
            mean_sq
        } else {
            0.0
        };
        if self.recent_block_energies.len() >= SHORT_TERM_WINDOW_BLOCKS {
            self.recent_block_energies.remove(0);
        }
        self.recent_block_energies.push(clamped);

        if self.recent_block_energies.len() >= MOMENTARY_WINDOW_BLOCKS {
            let m_energy = self.window_mean_energy(MOMENTARY_WINDOW_BLOCKS);
            if energy_to_lufs(m_energy) > LUFS_SILENCE_FLOOR {
                if self.gated_block_energies.len() >= MAX_GATED_HISTORY {
                    self.gated_block_energies.remove(0);
                }
                self.gated_block_energies.push(m_energy);
            }
        }

        let st_lufs = self.window_lufs(SHORT_TERM_WINDOW_BLOCKS);
        if st_lufs > LUFS_SILENCE_FLOOR {
            if self.short_term_lufs_history.len() >= MAX_GATED_HISTORY {
                self.short_term_lufs_history.remove(0);
            }
            self.short_term_lufs_history.push(st_lufs);
        }
    }

    fn window_mean_energy(&self, max_blocks: usize) -> f64 {
        let count = self.recent_block_energies.len().min(max_blocks);
        if count == 0 {
            return 0.0;
        }
        let start = self.recent_block_energies.len() - count;
        let sum: f64 = self.recent_block_energies[start..].iter().sum();
        sum / (count as f64)
    }

    fn window_lufs(&self, max_blocks: usize) -> f32 {
        energy_to_lufs(self.window_mean_energy(max_blocks))
    }

    fn compute_gated_integrated_lufs(&self) -> f32 {
        if self.gated_block_energies.is_empty() {
            return LUFS_SILENCE_FLOOR;
        }
        let abs_mean = self.gated_block_energies.iter().sum::<f64>()
            / (self.gated_block_energies.len() as f64);
        let rel_threshold_lufs = f64::from(energy_to_lufs(abs_mean)) - 10.0;
        let mut rel_sum = 0.0_f64;
        let mut rel_count = 0_usize;
        for &e in &self.gated_block_energies {
            if f64::from(energy_to_lufs(e)) >= rel_threshold_lufs {
                rel_sum += e;
                rel_count += 1;
            }
        }
        if rel_count == 0 {
            return LUFS_SILENCE_FLOOR;
        }
        energy_to_lufs(rel_sum / (rel_count as f64))
    }

    fn compute_loudness_range_lu(&self) -> f32 {
        if self.short_term_lufs_history.len() < 2 {
            return 0.0;
        }
        let mut sorted = self.short_term_lufs_history.clone();
        sorted.sort_by(|a, b| a.total_cmp(b));
        let lo_idx = ((sorted.len() - 1) as f32 * 0.10).round() as usize;
        let hi_idx = ((sorted.len() - 1) as f32 * 0.95).round() as usize;
        (sorted[hi_idx] - sorted[lo_idx]).clamp(0.0, 60.0)
    }

    fn compute_log_spectrum(&mut self) {
        let mut re = [0.0_f32; FFT_WINDOW_SIZE];
        let mut im = [0.0_f32; FFT_WINDOW_SIZE];
        let denom = (FFT_WINDOW_SIZE - 1) as f32;
        for i in 0..FFT_WINDOW_SIZE {
            let idx = (self.ring_cursor + i) % FFT_WINDOW_SIZE;
            let hann = 0.5 * (1.0 - (2.0 * PI * (i as f32) / denom).cos());
            re[i] = self.ring_mono[idx] * hann;
        }

        radix2_fft_in_place(&mut re, &mut im);

        let half = FFT_WINDOW_SIZE / 2;
        let bin_hz = (self.sample_rate_hz as f32) / (FFT_WINDOW_SIZE as f32);
        let norm_scale = 4.0 / (FFT_WINDOW_SIZE as f32);

        let mut mags = [0.0_f32; FFT_WINDOW_SIZE / 2];
        for k in 0..half {
            mags[k] = (re[k] * re[k] + im[k] * im[k]).sqrt() * norm_scale;
        }

        for i in 0..SPECTRUM_BIN_COUNT {
            let f_center = spectrum_bin_frequency_hz(i);
            let f_lo = if i == 0 {
                MIN_SPECTRUM_FREQ_HZ
            } else {
                (spectrum_bin_frequency_hz(i - 1) * f_center).sqrt()
            };
            let f_hi = if i + 1 == SPECTRUM_BIN_COUNT {
                MAX_SPECTRUM_FREQ_HZ
            } else {
                (f_center * spectrum_bin_frequency_hz(i + 1)).sqrt()
            };

            let k_lo = ((f_lo / bin_hz).floor() as usize).clamp(1, half - 1);
            let k_hi = ((f_hi / bin_hz).ceil() as usize).clamp(k_lo, half - 1);

            let mut peak_mag = 0.0_f32;
            for mag in &mags[k_lo..=k_hi] {
                if *mag > peak_mag {
                    peak_mag = *mag;
                }
            }
            if k_lo == k_hi {
                let exact = (f_center / bin_hz).clamp(1.0, (half - 1) as f32);
                let idx0 = exact.floor() as usize;
                let idx1 = (idx0 + 1).min(half - 1);
                let frac = exact - (idx0 as f32);
                let interp = mags[idx0] * (1.0 - frac) + mags[idx1] * frac;
                peak_mag = peak_mag.max(interp);
            }
            self.latest_frame.spectrum_db[i] =
                linear_to_db_floor(peak_mag, SPECTRUM_FLOOR_DB).min(0.0);
        }
    }
}

fn radix2_fft_in_place(re: &mut [f32; FFT_WINDOW_SIZE], im: &mut [f32; FFT_WINDOW_SIZE]) {
    let n = FFT_WINDOW_SIZE;
    let mut j = 0_usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while (j & bit) != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }

    let mut len = 2_usize;
    while len <= n {
        let half = len >> 1;
        let angle_step = -2.0 * PI / (len as f32);
        let wlen_re = angle_step.cos();
        let wlen_im = angle_step.sin();
        let mut start = 0_usize;
        while start < n {
            let mut w_re = 1.0_f32;
            let mut w_im = 0.0_f32;
            for k in 0..half {
                let u_idx = start + k;
                let v_idx = u_idx + half;
                let t_re = re[v_idx] * w_re - im[v_idx] * w_im;
                let t_im = re[v_idx] * w_im + im[v_idx] * w_re;
                re[v_idx] = re[u_idx] - t_re;
                im[v_idx] = im[u_idx] - t_im;
                re[u_idx] += t_re;
                im[u_idx] += t_im;
                let next_re = w_re * wlen_re - w_im * wlen_im;
                let next_im = w_re * wlen_im + w_im * wlen_re;
                w_re = next_re;
                w_im = next_im;
            }
            start += len;
        }
        len <<= 1;
    }
}

fn estimate_true_peak_linear(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut max_abs = 0.0_f32;
    for &s in samples {
        let v = sanitize_sample(s).abs();
        if v > max_abs {
            max_abs = v;
        }
    }
    if samples.len() < 4 {
        return max_abs;
    }
    for i in 1..(samples.len() - 2) {
        let p0 = sanitize_sample(samples[i - 1]);
        let p1 = sanitize_sample(samples[i]);
        let p2 = sanitize_sample(samples[i + 1]);
        let p3 = sanitize_sample(samples[i + 2]);
        for frac in [0.25_f32, 0.50, 0.75] {
            let t2 = frac * frac;
            let t3 = t2 * frac;
            let interp = 0.5
                * ((2.0 * p1)
                    + (-p0 + p2) * frac
                    + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
                    + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t3);
            let abs_v = interp.abs();
            if abs_v.is_finite() && abs_v > max_abs {
                max_abs = abs_v;
            }
        }
    }
    max_abs
}

fn fill_downsampled_scope(input: &[f32], output: &mut [f32; SCOPE_SAMPLE_COUNT]) {
    if input.is_empty() {
        output.fill(0.0);
        return;
    }
    let n = input.len();
    for (i, slot) in output.iter_mut().enumerate() {
        let src_idx = (i * n) / SCOPE_SAMPLE_COUNT;
        *slot = sanitize_sample(input[src_idx.min(n - 1)]).clamp(-1.0, 1.0);
    }
}

fn energy_to_lufs(mean_sq: f64) -> f32 {
    if !mean_sq.is_finite() || mean_sq <= 1e-12 {
        return LUFS_SILENCE_FLOOR;
    }
    let lufs = -0.691 + 10.0 * mean_sq.log10();
    (lufs as f32).clamp(LUFS_SILENCE_FLOOR, 6.0)
}

fn linear_to_db_floor(linear: f32, floor_db: f32) -> f32 {
    if !linear.is_finite() || linear <= 1e-6 {
        return floor_db;
    }
    (20.0 * linear.log10()).max(floor_db)
}

fn sanitize_sample(sample: f32) -> f32 {
    if sample.is_finite() {
        sample.clamp(-16.0, 16.0)
    } else {
        0.0
    }
}

fn sanitize_db(db: f32, floor_db: f32, ceil_db: f32) -> f32 {
    if db.is_finite() {
        db.clamp(floor_db, ceil_db)
    } else {
        floor_db
    }
}

pub fn generate_sine_block(
    freq_hz: f32,
    sample_rate_hz: u32,
    len: usize,
    amplitude: f32,
    right_phase_offset_rad: f32,
) -> (Vec<f32>, Vec<f32>) {
    let sr = (sample_rate_hz.max(8_000)) as f32;
    let mut left = Vec::with_capacity(len);
    let mut right = Vec::with_capacity(len);
    for i in 0..len {
        let phase = 2.0 * PI * freq_hz * (i as f32) / sr;
        left.push(amplitude * phase.sin());
        right.push(amplitude * (phase + right_phase_offset_rad).sin());
    }
    (left, right)
}

pub fn generate_antiphase_sine_block(
    freq_hz: f32,
    sample_rate_hz: u32,
    len: usize,
    amplitude: f32,
) -> (Vec<f32>, Vec<f32>) {
    generate_sine_block(freq_hz, sample_rate_hz, len, amplitude, PI)
}

pub fn generate_pink_noise_block(len: usize, amplitude: f32, seed: u64) -> (Vec<f32>, Vec<f32>) {
    let mut state = seed.max(1);
    let mut b0_l = 0.0_f32;
    let mut b1_l = 0.0_f32;
    let mut b2_l = 0.0_f32;
    let mut b0_r = 0.0_f32;
    let mut b1_r = 0.0_f32;
    let mut b2_r = 0.0_f32;
    let mut left = Vec::with_capacity(len);
    let mut right = Vec::with_capacity(len);

    for _ in 0..len {
        let w_common = next_prng_unit(&mut state);
        let w_side = next_prng_unit(&mut state);
        let wl = 0.8 * w_common + 0.2 * w_side;
        let wr = 0.8 * w_common - 0.2 * w_side;

        b0_l = 0.997_65 * b0_l + wl * 0.099_046;
        b1_l = 0.963_00 * b1_l + wl * 0.296_516_4;
        b2_l = 0.570_00 * b2_l + wl * 1.052_691_3;
        let pl = (b0_l + b1_l + b2_l + wl * 0.1848) * 0.18 * amplitude;

        b0_r = 0.997_65 * b0_r + wr * 0.099_046;
        b1_r = 0.963_00 * b1_r + wr * 0.296_516_4;
        b2_r = 0.570_00 * b2_r + wr * 1.052_691_3;
        let pr = (b0_r + b1_r + b2_r + wr * 0.1848) * 0.18 * amplitude;

        left.push(pl.clamp(-1.0, 1.0));
        right.push(pr.clamp(-1.0, 1.0));
    }
    (left, right)
}

pub fn generate_clipping_block(len: usize, amplitude: f32) -> (Vec<f32>, Vec<f32>) {
    generate_sine_block(1000.0, 48_000, len, amplitude.max(1.2), 0.15)
}

pub fn generate_nan_inf_block(len: usize) -> (Vec<f32>, Vec<f32>) {
    let mut left = Vec::with_capacity(len);
    let mut right = Vec::with_capacity(len);
    for i in 0..len {
        let v = match i % 4 {
            0 => f32::NAN,
            1 => f32::INFINITY,
            2 => f32::NEG_INFINITY,
            _ => 0.0,
        };
        left.push(v);
        right.push(v);
    }
    (left, right)
}

pub fn build_demo_acoustic_frame(sample_rate_hz: u32) -> RealtimeAcousticFrame {
    let sr = sample_rate_hz.max(8_000);
    let mut analyzer = RealtimeAcousticAnalyzer::new(sr);
    let block_len = 2048_usize;
    for step in 0..8 {
        let mut left = Vec::with_capacity(block_len);
        let mut right = Vec::with_capacity(block_len);
        for i in 0..block_len {
            let t = ((step * block_len + i) as f32) / (sr as f32);
            let sub = 0.28 * (2.0 * PI * 110.0 * t).sin();
            let mid = 0.24 * (2.0 * PI * 440.0 * t).sin();
            let pres_l = 0.14 * (2.0 * PI * 1760.0 * t).sin();
            let pres_r = 0.14 * (2.0 * PI * 1760.0 * t + 0.45).sin();
            let air_l = 0.08 * (2.0 * PI * 6200.0 * t + 0.2).sin();
            let air_r = 0.08 * (2.0 * PI * 6200.0 * t + 0.7).sin();
            left.push((sub + mid + pres_l + air_l).clamp(-0.95, 0.95));
            right.push((sub + mid + pres_r + air_r).clamp(-0.95, 0.95));
        }
        analyzer.push_stereo_block(&left, &right);
    }
    analyzer.current_frame()
}

fn next_prng_unit(state: &mut u64) -> f32 {
    let mut x = *state;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    let norm = ((x >> 40) as f32) / ((1_u32 << 24) as f32);
    norm * 2.0 - 1.0
}
