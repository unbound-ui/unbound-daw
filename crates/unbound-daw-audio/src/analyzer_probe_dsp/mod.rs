use core::f64::consts::PI;

pub const DENORMAL_THRESHOLD: f32 = 1.0e-20;
pub const DENORMAL_THRESHOLD_F64: f64 = 1.0e-30;
pub const SILENCE_DB: f32 = -120.0;
pub const SILENCE_LUFS: f32 = -120.0;
pub const MAX_DB: f32 = 24.0;
pub const DEFAULT_SAMPLE_RATE_HZ: f32 = 48_000.0;
pub const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
pub const DEFAULT_WINDOW_LEN: usize = 64;
pub const PROBE_BAND_COUNT: usize = 4;
pub const LUFS_OFFSET_DB: f32 = -0.691;
pub const LUFS_BLOCK_COUNT: usize = 30;
pub const DEFAULT_PEAK_HOLD_MS: f32 = 500.0;
pub const DEFAULT_PEAK_DECAY_DB_PER_SEC: f32 = 20.0;
pub const DEFAULT_BAND_CUTOFFS_HZ: [f32; PROBE_BAND_COUNT - 1] = [160.0, 1_000.0, 5_000.0];

const MIN_ENERGY_FLOOR: f64 = 1.0e-12;
const BUTTERWORTH_Q: f64 = core::f64::consts::FRAC_1_SQRT_2;

#[inline]
pub fn sanitize_sample(sample: f32) -> f32 {
    if !sample.is_finite() || sample.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        sample
    }
}

#[inline]
pub fn sanitize_sample_f64(sample: f64) -> f64 {
    if !sample.is_finite() || sample.abs() < DENORMAL_THRESHOLD_F64 {
        0.0
    } else {
        sample
    }
}

#[inline]
pub fn linear_to_db(linear: f32) -> f32 {
    let clean = sanitize_sample(linear).abs();
    if clean <= 0.0 {
        return SILENCE_DB;
    }
    let db = 20.0 * clean.log10();
    if !db.is_finite() {
        return SILENCE_DB;
    }
    db.clamp(SILENCE_DB, MAX_DB)
}

#[inline]
pub fn energy_to_db(mean_square: f64) -> f32 {
    if !mean_square.is_finite() || mean_square <= MIN_ENERGY_FLOOR {
        return SILENCE_DB;
    }
    let db = (10.0 * mean_square.log10()) as f32;
    if !db.is_finite() {
        return SILENCE_DB;
    }
    db.clamp(SILENCE_DB, MAX_DB)
}

#[inline]
pub fn mean_square_to_lufs(mean_square: f64) -> f32 {
    if !mean_square.is_finite() || mean_square <= MIN_ENERGY_FLOOR {
        return SILENCE_LUFS;
    }
    let lufs = LUFS_OFFSET_DB + (10.0 * mean_square.log10()) as f32;
    if !lufs.is_finite() {
        return SILENCE_LUFS;
    }
    lufs.clamp(SILENCE_LUFS, MAX_DB)
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct AnalyzerProbeConfig {
    pub sample_rate_hz: f32,
    pub peak_hold_ms: f32,
    pub peak_decay_db_per_sec: f32,
    pub bypass: bool,
    pub band_cutoffs_hz: [f32; PROBE_BAND_COUNT - 1],
}

impl Default for AnalyzerProbeConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            peak_hold_ms: DEFAULT_PEAK_HOLD_MS,
            peak_decay_db_per_sec: DEFAULT_PEAK_DECAY_DB_PER_SEC,
            bypass: false,
            band_cutoffs_hz: DEFAULT_BAND_CUTOFFS_HZ,
        }
    }
}

impl AnalyzerProbeConfig {
    pub fn sanitized(mut self) -> Self {
        self.sample_rate_hz = if self.sample_rate_hz.is_finite() && self.sample_rate_hz > 0.0 {
            self.sample_rate_hz
                .clamp(MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ)
        } else {
            DEFAULT_SAMPLE_RATE_HZ
        };

        self.peak_hold_ms = if self.peak_hold_ms.is_finite() && self.peak_hold_ms >= 0.0 {
            self.peak_hold_ms.clamp(0.0, 10_000.0)
        } else {
            DEFAULT_PEAK_HOLD_MS
        };

        self.peak_decay_db_per_sec =
            if self.peak_decay_db_per_sec.is_finite() && self.peak_decay_db_per_sec >= 0.0 {
                self.peak_decay_db_per_sec.clamp(0.0, 120.0)
            } else {
                DEFAULT_PEAK_DECAY_DB_PER_SEC
            };

        let max_cutoff = self.sample_rate_hz * 0.45;
        let mut prev = 20.0_f32;
        for (idx, cutoff) in self.band_cutoffs_hz.iter_mut().enumerate() {
            let fallback = DEFAULT_BAND_CUTOFFS_HZ[idx];
            let candidate = if cutoff.is_finite() && *cutoff > 0.0 {
                *cutoff
            } else {
                fallback
            };
            let upper = max_cutoff.max(prev + 10.0);
            let clamped = candidate.clamp(prev, upper);
            *cutoff = clamped;
            prev = (clamped + 10.0).min(max_cutoff);
        }

        self
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct AnalyzerProbeSnapshot {
    pub peak_linear: f32,
    pub peak_db: f32,
    pub peak_hold_linear: f32,
    pub peak_hold_db: f32,
    pub rms_linear: f32,
    pub rms_db: f32,
    pub lufs_momentary: f32,
    pub lufs_short_term: f32,
    pub band_rms: [f32; PROBE_BAND_COUNT],
    pub band_db: [f32; PROBE_BAND_COUNT],
    pub crest_factor_db: f32,
    pub nan_inf_sanitized_count: u64,
    pub frames_processed: u64,
    pub bypassed: bool,
}

impl Default for AnalyzerProbeSnapshot {
    fn default() -> Self {
        Self::silent(false)
    }
}

impl AnalyzerProbeSnapshot {
    pub const fn silent(bypassed: bool) -> Self {
        Self {
            peak_linear: 0.0,
            peak_db: SILENCE_DB,
            peak_hold_linear: 0.0,
            peak_hold_db: SILENCE_DB,
            rms_linear: 0.0,
            rms_db: SILENCE_DB,
            lufs_momentary: SILENCE_LUFS,
            lufs_short_term: SILENCE_LUFS,
            band_rms: [0.0; PROBE_BAND_COUNT],
            band_db: [SILENCE_DB; PROBE_BAND_COUNT],
            crest_factor_db: 0.0,
            nan_inf_sanitized_count: 0,
            frames_processed: 0,
            bypassed,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct PeakHoldState {
    held_peak: f32,
    hold_frames: usize,
    hold_counter: usize,
    decay_coeff: f32,
}

impl PeakHoldState {
    pub fn new(sample_rate_hz: f32, hold_ms: f32, decay_db_per_sec: f32) -> Self {
        let mut state = Self {
            held_peak: 0.0,
            hold_frames: 0,
            hold_counter: 0,
            decay_coeff: 1.0,
        };
        state.set_timing(sample_rate_hz, hold_ms, decay_db_per_sec);
        state
    }

    pub fn set_timing(&mut self, sample_rate_hz: f32, hold_ms: f32, decay_db_per_sec: f32) {
        let sr = if sample_rate_hz.is_finite() && sample_rate_hz > 0.0 {
            sample_rate_hz.clamp(MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ)
        } else {
            DEFAULT_SAMPLE_RATE_HZ
        };
        let hold = if hold_ms.is_finite() && hold_ms >= 0.0 {
            hold_ms.clamp(0.0, 10_000.0)
        } else {
            DEFAULT_PEAK_HOLD_MS
        };
        let decay = if decay_db_per_sec.is_finite() && decay_db_per_sec >= 0.0 {
            decay_db_per_sec.clamp(0.0, 120.0)
        } else {
            DEFAULT_PEAK_DECAY_DB_PER_SEC
        };

        self.hold_frames = ((hold * 0.001) * sr).round() as usize;
        self.decay_coeff = if decay <= 0.0 {
            1.0
        } else {
            let db_per_sample = decay / sr;
            10.0_f32.powf(-db_per_sample / 20.0).clamp(0.0, 1.0)
        };
    }

    #[inline]
    pub fn push(&mut self, abs_sample: f32) -> f32 {
        let value = sanitize_sample(abs_sample).abs();
        if value >= self.held_peak {
            self.held_peak = value;
            self.hold_counter = self.hold_frames;
        } else if self.hold_counter > 0 {
            self.hold_counter -= 1;
        } else {
            self.held_peak = sanitize_sample(self.held_peak * self.decay_coeff);
        }
        self.held_peak
    }

    #[inline]
    pub const fn held_peak(&self) -> f32 {
        self.held_peak
    }

    #[inline]
    pub const fn hold_counter(&self) -> usize {
        self.hold_counter
    }

    pub fn reset(&mut self) {
        self.held_peak = 0.0;
        self.hold_counter = 0;
    }
}

#[derive(Copy, Clone, Debug)]
pub struct SlidingWindow<const N: usize> {
    samples: [f64; N],
    index: usize,
    count: usize,
    sum_sq: f64,
}

impl<const N: usize> Default for SlidingWindow<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> SlidingWindow<N> {
    pub const fn new() -> Self {
        Self {
            samples: [0.0; N],
            index: 0,
            count: 0,
            sum_sq: 0.0,
        }
    }

    #[inline]
    pub fn push(&mut self, sample: f64) {
        if N == 0 {
            return;
        }
        let clean = sanitize_sample_f64(sample);
        let sq = clean * clean;
        let old = self.samples[self.index];
        self.samples[self.index] = sq;
        self.sum_sq += sq - old;
        if self.sum_sq < 0.0 || !self.sum_sq.is_finite() {
            self.sum_sq = 0.0;
        }

        self.index += 1;
        if self.index >= N {
            self.index = 0;
            let mut exact = 0.0_f64;
            for &entry in &self.samples {
                exact += entry;
            }
            self.sum_sq = if exact.is_finite() && exact > 0.0 {
                exact
            } else {
                0.0
            };
        }

        if self.count < N {
            self.count += 1;
        }
    }

    #[inline]
    pub fn mean_square(&self) -> f64 {
        if self.count == 0 {
            0.0
        } else {
            let ms = self.sum_sq / (self.count as f64);
            if ms.is_finite() && ms > 0.0 { ms } else { 0.0 }
        }
    }

    #[inline]
    pub fn rms(&self) -> f32 {
        let rms = self.mean_square().sqrt() as f32;
        sanitize_sample(rms)
    }

    #[inline]
    pub const fn len(&self) -> usize {
        self.count
    }

    #[inline]
    pub const fn is_empty(&self) -> bool {
        self.count == 0
    }

    #[inline]
    pub const fn is_full(&self) -> bool {
        self.count >= N
    }

    pub fn reset(&mut self) {
        self.samples = [0.0; N];
        self.index = 0;
        self.count = 0;
        self.sum_sq = 0.0;
    }
}

#[derive(Copy, Clone, Debug)]
pub struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Default for Biquad {
    fn default() -> Self {
        Self::identity()
    }
}

impl Biquad {
    pub const fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    pub fn low_pass(sample_rate_hz: f64, cutoff_hz: f64, q: f64) -> Self {
        let sr = sample_rate_hz.clamp(MIN_SAMPLE_RATE_HZ as f64, MAX_SAMPLE_RATE_HZ as f64);
        let fc = cutoff_hz.clamp(10.0, sr * 0.45);
        let safe_q = q.max(0.1);
        let omega = 2.0 * PI * fc / sr;
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * safe_q);
        let inv_a0 = 1.0 / (1.0 + alpha);

        let b1 = (1.0 - cos_w) * inv_a0;
        let b0 = 0.5 * b1;
        let b2 = b0;
        let a1 = (-2.0 * cos_w) * inv_a0;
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

    pub fn high_pass(sample_rate_hz: f64, cutoff_hz: f64, q: f64) -> Self {
        let sr = sample_rate_hz.clamp(MIN_SAMPLE_RATE_HZ as f64, MAX_SAMPLE_RATE_HZ as f64);
        let fc = cutoff_hz.clamp(10.0, sr * 0.45);
        let safe_q = q.max(0.1);
        let omega = 2.0 * PI * fc / sr;
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * safe_q);
        let inv_a0 = 1.0 / (1.0 + alpha);

        let b0 = 0.5 * (1.0 + cos_w) * inv_a0;
        let b1 = -(1.0 + cos_w) * inv_a0;
        let b2 = b0;
        let a1 = (-2.0 * cos_w) * inv_a0;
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

    pub fn high_shelf(sample_rate_hz: f64, freq_hz: f64, q: f64, gain_db: f64) -> Self {
        let sr = sample_rate_hz.clamp(MIN_SAMPLE_RATE_HZ as f64, MAX_SAMPLE_RATE_HZ as f64);
        let fc = freq_hz.clamp(10.0, sr * 0.45);
        let safe_q = q.max(0.1);
        let amp = 10.0_f64.powf(gain_db / 40.0);
        let omega = 2.0 * PI * fc / sr;
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * safe_q);
        let two_sqrt_a_alpha = 2.0 * amp.sqrt() * alpha;

        let a0 = (amp + 1.0) - (amp - 1.0) * cos_w + two_sqrt_a_alpha;
        let inv_a0 = 1.0 / a0;

        let b0 = amp * ((amp + 1.0) + (amp - 1.0) * cos_w + two_sqrt_a_alpha) * inv_a0;
        let b1 = -2.0 * amp * ((amp - 1.0) + (amp + 1.0) * cos_w) * inv_a0;
        let b2 = amp * ((amp + 1.0) + (amp - 1.0) * cos_w - two_sqrt_a_alpha) * inv_a0;
        let a1 = 2.0 * ((amp - 1.0) - (amp + 1.0) * cos_w) * inv_a0;
        let a2 = ((amp + 1.0) - (amp - 1.0) * cos_w - two_sqrt_a_alpha) * inv_a0;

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

    #[inline]
    pub fn process(&mut self, input: f64) -> f64 {
        let x = sanitize_sample_f64(input);
        let y = sanitize_sample_f64(self.b0 * x + self.z1);
        self.z1 = sanitize_sample_f64(self.b1 * x - self.a1 * y + self.z2);
        self.z2 = sanitize_sample_f64(self.b2 * x - self.a2 * y);
        y
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

#[derive(Copy, Clone, Debug)]
pub struct KWeightingStage {
    pre_shelf: Biquad,
    rlb_high_pass: Biquad,
}

impl KWeightingStage {
    pub fn new(sample_rate_hz: f32) -> Self {
        let sr = sample_rate_hz as f64;
        Self {
            pre_shelf: Biquad::high_shelf(
                sr,
                1_681.974_450_955_533,
                0.707_175_236_955_419_6,
                3.999_8,
            ),
            rlb_high_pass: Biquad::high_pass(sr, 38.135_470_876_024_44, 0.500_327_037_323_877_3),
        }
    }

    #[inline]
    pub fn process(&mut self, input: f64) -> f64 {
        let stage1 = self.pre_shelf.process(input);
        self.rlb_high_pass.process(stage1)
    }

    pub fn reset(&mut self) {
        self.pre_shelf.reset();
        self.rlb_high_pass.reset();
    }
}

#[derive(Copy, Clone, Debug)]
pub struct BandEnergyProbe<const N: usize> {
    lp_split_0: Biquad,
    hp_split_0: Biquad,
    lp_split_1: Biquad,
    hp_split_1: Biquad,
    lp_split_2: Biquad,
    hp_split_2: Biquad,
    windows: [SlidingWindow<N>; PROBE_BAND_COUNT],
}

impl<const N: usize> BandEnergyProbe<N> {
    pub fn new(sample_rate_hz: f32, cutoffs_hz: [f32; PROBE_BAND_COUNT - 1]) -> Self {
        let sr = sample_rate_hz as f64;
        Self {
            lp_split_0: Biquad::low_pass(sr, cutoffs_hz[0] as f64, BUTTERWORTH_Q),
            hp_split_0: Biquad::high_pass(sr, cutoffs_hz[0] as f64, BUTTERWORTH_Q),
            lp_split_1: Biquad::low_pass(sr, cutoffs_hz[1] as f64, BUTTERWORTH_Q),
            hp_split_1: Biquad::high_pass(sr, cutoffs_hz[1] as f64, BUTTERWORTH_Q),
            lp_split_2: Biquad::low_pass(sr, cutoffs_hz[2] as f64, BUTTERWORTH_Q),
            hp_split_2: Biquad::high_pass(sr, cutoffs_hz[2] as f64, BUTTERWORTH_Q),
            windows: [SlidingWindow::new(); PROBE_BAND_COUNT],
        }
    }

    pub fn set_cutoffs(&mut self, sample_rate_hz: f32, cutoffs_hz: [f32; PROBE_BAND_COUNT - 1]) {
        let sr = sample_rate_hz as f64;
        self.lp_split_0 = Biquad::low_pass(sr, cutoffs_hz[0] as f64, BUTTERWORTH_Q);
        self.hp_split_0 = Biquad::high_pass(sr, cutoffs_hz[0] as f64, BUTTERWORTH_Q);
        self.lp_split_1 = Biquad::low_pass(sr, cutoffs_hz[1] as f64, BUTTERWORTH_Q);
        self.hp_split_1 = Biquad::high_pass(sr, cutoffs_hz[1] as f64, BUTTERWORTH_Q);
        self.lp_split_2 = Biquad::low_pass(sr, cutoffs_hz[2] as f64, BUTTERWORTH_Q);
        self.hp_split_2 = Biquad::high_pass(sr, cutoffs_hz[2] as f64, BUTTERWORTH_Q);
    }

    #[inline]
    pub fn process_sample(&mut self, mono: f64) -> [f32; PROBE_BAND_COUNT] {
        let x = sanitize_sample_f64(mono);
        let band0 = self.lp_split_0.process(x);
        let rem0 = self.hp_split_0.process(x);
        let band1 = self.lp_split_1.process(rem0);
        let rem1 = self.hp_split_1.process(rem0);
        let band2 = self.lp_split_2.process(rem1);
        let band3 = self.hp_split_2.process(rem1);

        self.windows[0].push(band0);
        self.windows[1].push(band1);
        self.windows[2].push(band2);
        self.windows[3].push(band3);

        self.band_rms()
    }

    #[inline]
    pub fn band_rms(&self) -> [f32; PROBE_BAND_COUNT] {
        [
            self.windows[0].rms(),
            self.windows[1].rms(),
            self.windows[2].rms(),
            self.windows[3].rms(),
        ]
    }

    #[inline]
    pub fn band_db(&self) -> [f32; PROBE_BAND_COUNT] {
        [
            energy_to_db(self.windows[0].mean_square()),
            energy_to_db(self.windows[1].mean_square()),
            energy_to_db(self.windows[2].mean_square()),
            energy_to_db(self.windows[3].mean_square()),
        ]
    }

    pub fn dominant_band(&self) -> usize {
        let mut best_idx = 0;
        let mut best_ms = self.windows[0].mean_square();
        let mut idx = 1;
        while idx < PROBE_BAND_COUNT {
            let ms = self.windows[idx].mean_square();
            if ms > best_ms {
                best_ms = ms;
                best_idx = idx;
            }
            idx += 1;
        }
        best_idx
    }

    pub fn reset(&mut self) {
        self.lp_split_0.reset();
        self.hp_split_0.reset();
        self.lp_split_1.reset();
        self.hp_split_1.reset();
        self.lp_split_2.reset();
        self.hp_split_2.reset();
        for window in &mut self.windows {
            window.reset();
        }
    }
}

#[derive(Copy, Clone, Debug)]
pub struct AnalyzerProbeDsp<const WIN: usize = DEFAULT_WINDOW_LEN> {
    config: AnalyzerProbeConfig,
    rms_window: SlidingWindow<WIN>,
    k_filter_l: KWeightingStage,
    k_filter_r: KWeightingStage,
    lufs_momentary_window: SlidingWindow<WIN>,
    lufs_short_term_blocks: [f64; LUFS_BLOCK_COUNT],
    block_accum_sq: f64,
    block_frames: usize,
    block_target_frames: usize,
    block_write_idx: usize,
    block_count: usize,
    peak_hold: PeakHoldState,
    band_probe: BandEnergyProbe<WIN>,
    block_peak: f32,
    nan_inf_sanitized_count: u64,
    frames_processed: u64,
    last_snapshot: AnalyzerProbeSnapshot,
}

impl<const WIN: usize> Default for AnalyzerProbeDsp<WIN> {
    fn default() -> Self {
        Self::new(AnalyzerProbeConfig::default())
    }
}

impl<const WIN: usize> AnalyzerProbeDsp<WIN> {
    pub fn new(config: AnalyzerProbeConfig) -> Self {
        let cfg = config.sanitized();
        let block_target_frames = (cfg.sample_rate_hz * 0.1).round().max(1.0) as usize;
        Self {
            config: cfg,
            rms_window: SlidingWindow::new(),
            k_filter_l: KWeightingStage::new(cfg.sample_rate_hz),
            k_filter_r: KWeightingStage::new(cfg.sample_rate_hz),
            lufs_momentary_window: SlidingWindow::new(),
            lufs_short_term_blocks: [0.0; LUFS_BLOCK_COUNT],
            block_accum_sq: 0.0,
            block_frames: 0,
            block_target_frames,
            block_write_idx: 0,
            block_count: 0,
            peak_hold: PeakHoldState::new(
                cfg.sample_rate_hz,
                cfg.peak_hold_ms,
                cfg.peak_decay_db_per_sec,
            ),
            band_probe: BandEnergyProbe::new(cfg.sample_rate_hz, cfg.band_cutoffs_hz),
            block_peak: 0.0,
            nan_inf_sanitized_count: 0,
            frames_processed: 0,
            last_snapshot: AnalyzerProbeSnapshot::silent(cfg.bypass),
        }
    }

    pub fn from_sample_rate(sample_rate_hz: f32) -> Self {
        Self::new(AnalyzerProbeConfig {
            sample_rate_hz,
            ..AnalyzerProbeConfig::default()
        })
    }

    pub fn set_config(&mut self, config: AnalyzerProbeConfig) {
        let cfg = config.sanitized();
        let sr_changed = (cfg.sample_rate_hz - self.config.sample_rate_hz).abs() > 1.0e-3;
        let cutoffs_changed = cfg.band_cutoffs_hz != self.config.band_cutoffs_hz;
        self.config = cfg;
        self.peak_hold.set_timing(
            cfg.sample_rate_hz,
            cfg.peak_hold_ms,
            cfg.peak_decay_db_per_sec,
        );
        self.block_target_frames = (cfg.sample_rate_hz * 0.1).round().max(1.0) as usize;
        if sr_changed {
            self.k_filter_l = KWeightingStage::new(cfg.sample_rate_hz);
            self.k_filter_r = KWeightingStage::new(cfg.sample_rate_hz);
        }
        if sr_changed || cutoffs_changed {
            self.band_probe
                .set_cutoffs(cfg.sample_rate_hz, cfg.band_cutoffs_hz);
        }
        self.last_snapshot.bypassed = cfg.bypass;
    }

    #[inline]
    pub const fn config(&self) -> AnalyzerProbeConfig {
        self.config
    }

    #[inline]
    pub fn set_bypass(&mut self, bypass: bool) {
        self.config.bypass = bypass;
        self.last_snapshot.bypassed = bypass;
    }

    #[inline]
    pub const fn is_bypassed(&self) -> bool {
        self.config.bypass
    }

    #[inline]
    pub const fn snapshot(&self) -> AnalyzerProbeSnapshot {
        self.last_snapshot
    }

    #[inline]
    pub const fn nan_inf_sanitized_count(&self) -> u64 {
        self.nan_inf_sanitized_count
    }

    #[inline]
    pub const fn frames_processed(&self) -> u64 {
        self.frames_processed
    }

    pub fn reset(&mut self) {
        self.rms_window.reset();
        self.k_filter_l.reset();
        self.k_filter_r.reset();
        self.lufs_momentary_window.reset();
        self.lufs_short_term_blocks = [0.0; LUFS_BLOCK_COUNT];
        self.block_accum_sq = 0.0;
        self.block_frames = 0;
        self.block_write_idx = 0;
        self.block_count = 0;
        self.peak_hold.reset();
        self.band_probe.reset();
        self.block_peak = 0.0;
        self.nan_inf_sanitized_count = 0;
        self.frames_processed = 0;
        self.last_snapshot = AnalyzerProbeSnapshot::silent(self.config.bypass);
    }

    #[inline]
    fn sanitize_and_count(&mut self, sample: f32) -> f32 {
        if !sample.is_finite() {
            self.nan_inf_sanitized_count = self.nan_inf_sanitized_count.saturating_add(1);
            return 0.0;
        }
        sanitize_sample(sample)
    }

    fn short_term_mean_square(&self) -> f64 {
        if self.block_count == 0 {
            if self.block_frames == 0 {
                return 0.0;
            }
            let partial = self.block_accum_sq / (self.block_frames as f64);
            return if partial.is_finite() && partial > 0.0 {
                partial
            } else {
                0.0
            };
        }
        let mut sum = 0.0_f64;
        let mut idx = 0;
        while idx < self.block_count {
            sum += self.lufs_short_term_blocks[idx];
            idx += 1;
        }
        let avg = sum / (self.block_count as f64);
        if avg.is_finite() && avg > 0.0 {
            avg
        } else {
            0.0
        }
    }

    #[inline]
    pub fn process_frame_stereo(&mut self, left: f32, right: f32) -> (f32, f32) {
        let clean_l = self.sanitize_and_count(left);
        let clean_r = self.sanitize_and_count(right);
        if self.config.bypass {
            self.last_snapshot.bypassed = true;
            self.last_snapshot.nan_inf_sanitized_count = self.nan_inf_sanitized_count;
            return (clean_l, clean_r);
        }

        let abs_peak = clean_l.abs().max(clean_r.abs());
        if abs_peak > self.block_peak {
            self.block_peak = abs_peak;
        }
        self.peak_hold.push(abs_peak);

        let mono = 0.5 * ((clean_l as f64) + (clean_r as f64));
        self.rms_window.push(mono);

        let kl = self.k_filter_l.process(clean_l as f64);
        let kr = self.k_filter_r.process(clean_r as f64);
        let k_energy = 0.5 * (kl * kl + kr * kr);
        self.lufs_momentary_window.push(k_energy.sqrt());

        self.block_accum_sq += k_energy;
        self.block_frames += 1;
        if self.block_frames >= self.block_target_frames {
            let block_ms = self.block_accum_sq / (self.block_frames as f64);
            self.lufs_short_term_blocks[self.block_write_idx] =
                if block_ms.is_finite() && block_ms > 0.0 {
                    block_ms
                } else {
                    0.0
                };
            self.block_write_idx += 1;
            if self.block_write_idx >= LUFS_BLOCK_COUNT {
                self.block_write_idx = 0;
            }
            if self.block_count < LUFS_BLOCK_COUNT {
                self.block_count += 1;
            }
            self.block_accum_sq = 0.0;
            self.block_frames = 0;
        }

        self.band_probe.process_sample(mono);
        self.frames_processed = self.frames_processed.saturating_add(1);
        (clean_l, clean_r)
    }

    fn build_snapshot(&mut self) -> AnalyzerProbeSnapshot {
        let peak_linear = sanitize_sample(self.block_peak);
        let peak_db = linear_to_db(peak_linear);
        let peak_hold_linear = sanitize_sample(self.peak_hold.held_peak());
        let peak_hold_db = linear_to_db(peak_hold_linear);
        let rms_linear = self.rms_window.rms();
        let rms_db = energy_to_db(self.rms_window.mean_square());
        let lufs_momentary = mean_square_to_lufs(self.lufs_momentary_window.mean_square());
        let lufs_short_term = mean_square_to_lufs(self.short_term_mean_square());
        let band_rms = self.band_probe.band_rms();
        let band_db = self.band_probe.band_db();
        let crest_factor_db = if peak_linear > 0.0 && rms_linear > 0.0 {
            (peak_db - rms_db).max(0.0)
        } else {
            0.0
        };

        let snapshot = AnalyzerProbeSnapshot {
            peak_linear,
            peak_db,
            peak_hold_linear,
            peak_hold_db,
            rms_linear,
            rms_db,
            lufs_momentary,
            lufs_short_term,
            band_rms,
            band_db,
            crest_factor_db,
            nan_inf_sanitized_count: self.nan_inf_sanitized_count,
            frames_processed: self.frames_processed,
            bypassed: self.config.bypass,
        };
        self.last_snapshot = snapshot;
        self.block_peak = 0.0;
        snapshot
    }

    pub fn process_stereo_block(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> AnalyzerProbeSnapshot {
        let frames = in_l.len().min(in_r.len()).min(out_l.len()).min(out_r.len());
        self.block_peak = 0.0;
        for i in 0..frames {
            let (l, r) = self.process_frame_stereo(in_l[i], in_r[i]);
            out_l[i] = l;
            out_r[i] = r;
        }
        if self.config.bypass {
            self.last_snapshot.bypassed = true;
            self.last_snapshot.nan_inf_sanitized_count = self.nan_inf_sanitized_count;
            return self.last_snapshot;
        }
        self.build_snapshot()
    }

    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> AnalyzerProbeSnapshot {
        let frames = left.len().min(right.len());
        self.block_peak = 0.0;
        for i in 0..frames {
            let (l, r) = self.process_frame_stereo(left[i], right[i]);
            left[i] = l;
            right[i] = r;
        }
        if self.config.bypass {
            self.last_snapshot.bypassed = true;
            self.last_snapshot.nan_inf_sanitized_count = self.nan_inf_sanitized_count;
            return self.last_snapshot;
        }
        self.build_snapshot()
    }

    pub fn process_mono_block(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> AnalyzerProbeSnapshot {
        let frames = input.len().min(output.len());
        self.block_peak = 0.0;
        for i in 0..frames {
            let (l, _) = self.process_frame_stereo(input[i], input[i]);
            output[i] = l;
        }
        if self.config.bypass {
            self.last_snapshot.bypassed = true;
            self.last_snapshot.nan_inf_sanitized_count = self.nan_inf_sanitized_count;
            return self.last_snapshot;
        }
        self.build_snapshot()
    }
}

#[cfg(test)]
mod tests;
