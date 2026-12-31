use core::fmt;

const INV_SQRT_2: f64 = core::f64::consts::FRAC_1_SQRT_2;
const PI_F64: f64 = core::f64::consts::PI;
const TAU_F64: f64 = core::f64::consts::TAU;
const LN_10_OVER_20: f64 = core::f64::consts::LN_10 * 0.05;
const LN_2: f64 = core::f64::consts::LN_2;
const INV_LN_2: f64 = core::f64::consts::LOG2_E;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_MATRIX_GAIN_DB: f32 = -24.0;
const MAX_MATRIX_GAIN_DB: f32 = 24.0;
const MIN_SHELF_GAIN_DB: f32 = -18.0;
const MAX_SHELF_GAIN_DB: f32 = 18.0;
const MIN_SHELF_Q: f32 = 0.2;
const MAX_SHELF_Q: f32 = 2.0;
const MIN_WIDTH: f32 = 0.0;
const MAX_WIDTH: f32 = 2.0;
const MIN_FILTER_HZ: f32 = 10.0;
const NYQUIST_RATIO_LIMIT: f32 = 0.45;
const BUTTERWORTH_Q_2: f64 = core::f64::consts::FRAC_1_SQRT_2;
const BUTTERWORTH_Q_4A: f64 = 0.541_196_100_146_197;
const BUTTERWORTH_Q_4B: f64 = 1.306_562_964_876_376_6;
const DENORMAL_GUARD: f64 = 1.0e-24;
const EPS_GAIN_DB: f64 = 1.0e-6;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum MidSideEqError {
    InvalidSampleRate,
    InvalidMatrixGainDb,
    InvalidLowCutFreq,
    InvalidHighShelfFreq,
    InvalidHighShelfGainDb,
    InvalidShelfQ,
    InvalidStereoWidth,
    InvalidBassMonoFreq,
    BufferLengthMismatch,
    OddInterleavedLength,
}

impl MidSideEqError {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且在 8000 Hz 至 384000 Hz 之间",
            Self::InvalidMatrixGainDb => "矩阵增益必须为有限值且在 -24.0 dB 至 +24.0 dB 之间",
            Self::InvalidLowCutFreq => "低切频率必须为有限正数且低于奈奎斯特频率的 45%",
            Self::InvalidHighShelfFreq => "高架频率必须为有限正数且低于奈奎斯特频率的 45%",
            Self::InvalidHighShelfGainDb => "高架增益必须为有限值且在 -18.0 dB 至 +18.0 dB 之间",
            Self::InvalidShelfQ => "高架品质因数必须为有限正数且在 0.2 至 2.0 之间",
            Self::InvalidStereoWidth => "立体声宽度必须为有限值且在 0.0 至 2.0 之间",
            Self::InvalidBassMonoFreq => "侧声道低频切除频率必须为有限正数且低于奈奎斯特频率的 45%",
            Self::BufferLengthMismatch => "左右声道输入或输出缓冲区长度不一致",
            Self::OddInterleavedLength => "交错立体声缓冲区长度必须为偶数",
        }
    }
}

impl fmt::Display for MidSideEqError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum MidSideMode {
    #[default]
    Standard,
    HalfSumDiff,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum LowCutSlope {
    #[default]
    Bypass,
    Slope12DbPerOct,
    Slope24DbPerOct,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct BandEqConfig {
    pub low_cut_slope: LowCutSlope,
    pub low_cut_hz: f32,
    pub high_shelf_enabled: bool,
    pub high_shelf_hz: f32,
    pub high_shelf_gain_db: f32,
    pub high_shelf_q: f32,
}

impl Default for BandEqConfig {
    fn default() -> Self {
        Self {
            low_cut_slope: LowCutSlope::Bypass,
            low_cut_hz: 30.0,
            high_shelf_enabled: false,
            high_shelf_hz: 8_000.0,
            high_shelf_gain_db: 0.0,
            high_shelf_q: 0.707_106_77,
        }
    }
}

impl BandEqConfig {
    pub fn validate(&self, sample_rate_hz: f32) -> Result<(), MidSideEqError> {
        let max_freq = sample_rate_hz * NYQUIST_RATIO_LIMIT;
        if !self.low_cut_hz.is_finite()
            || self.low_cut_hz < MIN_FILTER_HZ
            || self.low_cut_hz > max_freq
        {
            return Err(MidSideEqError::InvalidLowCutFreq);
        }
        if !self.high_shelf_hz.is_finite()
            || self.high_shelf_hz < MIN_FILTER_HZ
            || self.high_shelf_hz > max_freq
        {
            return Err(MidSideEqError::InvalidHighShelfFreq);
        }
        if !self.high_shelf_gain_db.is_finite()
            || self.high_shelf_gain_db < MIN_SHELF_GAIN_DB
            || self.high_shelf_gain_db > MAX_SHELF_GAIN_DB
        {
            return Err(MidSideEqError::InvalidHighShelfGainDb);
        }
        if !self.high_shelf_q.is_finite()
            || self.high_shelf_q < MIN_SHELF_Q
            || self.high_shelf_q > MAX_SHELF_Q
        {
            return Err(MidSideEqError::InvalidShelfQ);
        }
        Ok(())
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct MidSideMatrixEqConfig {
    pub sample_rate_hz: f32,
    pub mode: MidSideMode,
    pub mid_gain_db: f32,
    pub side_gain_db: f32,
    pub stereo_width: f32,
    pub side_bass_mono_enabled: bool,
    pub side_bass_mono_hz: f32,
    pub bypass: bool,
    pub mid_eq: BandEqConfig,
    pub side_eq: BandEqConfig,
}

impl Default for MidSideMatrixEqConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            mode: MidSideMode::Standard,
            mid_gain_db: 0.0,
            side_gain_db: 0.0,
            stereo_width: 1.0,
            side_bass_mono_enabled: false,
            side_bass_mono_hz: 120.0,
            bypass: false,
            mid_eq: BandEqConfig::default(),
            side_eq: BandEqConfig::default(),
        }
    }
}

impl MidSideMatrixEqConfig {
    pub fn validate(&self) -> Result<(), MidSideEqError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(MidSideEqError::InvalidSampleRate);
        }
        if !self.mid_gain_db.is_finite()
            || self.mid_gain_db < MIN_MATRIX_GAIN_DB
            || self.mid_gain_db > MAX_MATRIX_GAIN_DB
        {
            return Err(MidSideEqError::InvalidMatrixGainDb);
        }
        if !self.side_gain_db.is_finite()
            || self.side_gain_db < MIN_MATRIX_GAIN_DB
            || self.side_gain_db > MAX_MATRIX_GAIN_DB
        {
            return Err(MidSideEqError::InvalidMatrixGainDb);
        }
        if !self.stereo_width.is_finite()
            || self.stereo_width < MIN_WIDTH
            || self.stereo_width > MAX_WIDTH
        {
            return Err(MidSideEqError::InvalidStereoWidth);
        }
        let max_freq = self.sample_rate_hz * NYQUIST_RATIO_LIMIT;
        if !self.side_bass_mono_hz.is_finite()
            || self.side_bass_mono_hz < MIN_FILTER_HZ
            || self.side_bass_mono_hz > max_freq
        {
            return Err(MidSideEqError::InvalidBassMonoFreq);
        }
        self.mid_eq.validate(self.sample_rate_hz)?;
        self.side_eq.validate(self.sample_rate_hz)?;
        Ok(())
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Default)]
pub struct MidSideTelemetry {
    pub mid_peak: f32,
    pub side_peak: f32,
    pub mid_rms: f32,
    pub side_rms: f32,
    pub correlation: f32,
    pub processed_frames: u64,
    pub sanitized_non_finite_count: u64,
}

#[derive(Copy, Clone, Debug, PartialEq)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    fn highpass(sample_rate_hz: f64, cutoff_hz: f64, q: f64) -> Self {
        let w0 = TAU_F64 * cutoff_hz / sample_rate_hz;
        let (sin_w0, cos_w0) = sin_cos_f64(w0);
        let alpha = sin_w0 / (2.0 * q);
        let inv_a0 = 1.0 / (1.0 + alpha);
        let b0 = (1.0 + cos_w0) * 0.5 * inv_a0;
        let b1 = -(1.0 + cos_w0) * inv_a0;
        let b2 = b0;
        let a1 = (-2.0 * cos_w0) * inv_a0;
        let a2 = (1.0 - alpha) * inv_a0;
        Self { b0, b1, b2, a1, a2 }
    }

    fn high_shelf(sample_rate_hz: f64, freq_hz: f64, gain_db: f64, q: f64) -> Self {
        if abs_f64(gain_db) < EPS_GAIN_DB {
            return Self::identity();
        }
        let a = exp_f64(gain_db * (LN_10_OVER_20 * 0.5));
        let w0 = TAU_F64 * freq_hz / sample_rate_hz;
        let (sin_w0, cos_w0) = sin_cos_f64(w0);
        let alpha = sin_w0 / (2.0 * q);
        let two_sqrt_a_alpha = 2.0 * sqrt_f64(a) * alpha;
        let a_plus = a + 1.0;
        let a_minus = a - 1.0;
        let a0 = a_plus - a_minus * cos_w0 + two_sqrt_a_alpha;
        let inv_a0 = 1.0 / a0;
        let b0 = a * (a_plus + a_minus * cos_w0 + two_sqrt_a_alpha) * inv_a0;
        let b1 = -2.0 * a * (a_minus + a_plus * cos_w0) * inv_a0;
        let b2 = a * (a_plus + a_minus * cos_w0 - two_sqrt_a_alpha) * inv_a0;
        let a1 = 2.0 * (a_minus - a_plus * cos_w0) * inv_a0;
        let a2 = (a_plus - a_minus * cos_w0 - two_sqrt_a_alpha) * inv_a0;
        Self { b0, b1, b2, a1, a2 }
    }
}

#[derive(Copy, Clone, Debug, Default)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, x: f64, c: &BiquadCoeffs) -> f64 {
        let y = c.b0 * x + self.z1;
        let mut z1 = c.b1 * x - c.a1 * y + self.z2;
        let mut z2 = c.b2 * x - c.a2 * y;
        if abs_f64(z1) < DENORMAL_GUARD {
            z1 = 0.0;
        }
        if abs_f64(z2) < DENORMAL_GUARD {
            z2 = 0.0;
        }
        self.z1 = z1;
        self.z2 = z2;
        y
    }
}

#[derive(Copy, Clone, Debug)]
struct BandEqSection {
    hp1_coeffs: BiquadCoeffs,
    hp2_coeffs: BiquadCoeffs,
    hs_coeffs: BiquadCoeffs,
    hp1_state: BiquadState,
    hp2_state: BiquadState,
    hs_state: BiquadState,
    hp1_active: bool,
    hp2_active: bool,
    hs_active: bool,
}

impl BandEqSection {
    fn new(sample_rate_hz: f64, cfg: BandEqConfig) -> Self {
        let mut section = Self {
            hp1_coeffs: BiquadCoeffs::identity(),
            hp2_coeffs: BiquadCoeffs::identity(),
            hs_coeffs: BiquadCoeffs::identity(),
            hp1_state: BiquadState::default(),
            hp2_state: BiquadState::default(),
            hs_state: BiquadState::default(),
            hp1_active: false,
            hp2_active: false,
            hs_active: false,
        };
        section.configure(sample_rate_hz, cfg);
        section
    }

    fn configure(&mut self, sample_rate_hz: f64, cfg: BandEqConfig) {
        let low_cut_hz = cfg.low_cut_hz as f64;
        match cfg.low_cut_slope {
            LowCutSlope::Bypass => {
                self.hp1_coeffs = BiquadCoeffs::identity();
                self.hp2_coeffs = BiquadCoeffs::identity();
                self.hp1_active = false;
                self.hp2_active = false;
            }
            LowCutSlope::Slope12DbPerOct => {
                self.hp1_coeffs =
                    BiquadCoeffs::highpass(sample_rate_hz, low_cut_hz, BUTTERWORTH_Q_2);
                self.hp2_coeffs = BiquadCoeffs::identity();
                self.hp1_active = true;
                self.hp2_active = false;
            }
            LowCutSlope::Slope24DbPerOct => {
                self.hp1_coeffs =
                    BiquadCoeffs::highpass(sample_rate_hz, low_cut_hz, BUTTERWORTH_Q_4A);
                self.hp2_coeffs =
                    BiquadCoeffs::highpass(sample_rate_hz, low_cut_hz, BUTTERWORTH_Q_4B);
                self.hp1_active = true;
                self.hp2_active = true;
            }
        }
        if cfg.high_shelf_enabled && abs_f64(cfg.high_shelf_gain_db as f64) >= EPS_GAIN_DB {
            self.hs_coeffs = BiquadCoeffs::high_shelf(
                sample_rate_hz,
                cfg.high_shelf_hz as f64,
                cfg.high_shelf_gain_db as f64,
                cfg.high_shelf_q as f64,
            );
            self.hs_active = true;
        } else {
            self.hs_coeffs = BiquadCoeffs::identity();
            self.hs_active = false;
        }
    }

    fn reset(&mut self) {
        self.hp1_state.reset();
        self.hp2_state.reset();
        self.hs_state.reset();
    }

    fn process(&mut self, mut x: f64) -> f64 {
        if self.hp1_active {
            x = self.hp1_state.process(x, &self.hp1_coeffs);
        }
        if self.hp2_active {
            x = self.hp2_state.process(x, &self.hp2_coeffs);
        }
        if self.hs_active {
            x = self.hs_state.process(x, &self.hs_coeffs);
        }
        x
    }
}

pub fn encode_ms(left: f32, right: f32, mode: MidSideMode) -> (f32, f32) {
    let l = left as f64;
    let r = right as f64;
    match mode {
        MidSideMode::Standard => (((l + r) * INV_SQRT_2) as f32, ((l - r) * INV_SQRT_2) as f32),
        MidSideMode::HalfSumDiff => (((l + r) * 0.5) as f32, ((l - r) * 0.5) as f32),
    }
}

pub fn decode_ms(mid: f32, side: f32, mode: MidSideMode) -> (f32, f32) {
    let m = mid as f64;
    let s = side as f64;
    match mode {
        MidSideMode::Standard => (((m + s) * INV_SQRT_2) as f32, ((m - s) * INV_SQRT_2) as f32),
        MidSideMode::HalfSumDiff => ((m + s) as f32, (m - s) as f32),
    }
}

#[derive(Copy, Clone, Debug)]
pub struct MidSideMatrixEqProcessor {
    config: MidSideMatrixEqConfig,
    mid_gain_lin: f64,
    side_gain_lin: f64,
    mid_eq: BandEqSection,
    side_eq: BandEqSection,
    side_mono_coeffs: BiquadCoeffs,
    side_mono_state: BiquadState,
    mid_peak: f64,
    side_peak: f64,
    mid_energy: f64,
    side_energy: f64,
    lr_cross_energy: f64,
    left_energy: f64,
    right_energy: f64,
    processed_frames: u64,
    sanitized_non_finite_count: u64,
}

impl MidSideMatrixEqProcessor {
    pub fn new(config: MidSideMatrixEqConfig) -> Result<Self, MidSideEqError> {
        config.validate()?;
        let sr = config.sample_rate_hz as f64;
        let side_mono_coeffs = if config.side_bass_mono_enabled {
            BiquadCoeffs::highpass(sr, config.side_bass_mono_hz as f64, BUTTERWORTH_Q_2)
        } else {
            BiquadCoeffs::identity()
        };
        Ok(Self {
            config,
            mid_gain_lin: db_to_lin_f64(config.mid_gain_db as f64),
            side_gain_lin: db_to_lin_f64(config.side_gain_db as f64) * config.stereo_width as f64,
            mid_eq: BandEqSection::new(sr, config.mid_eq),
            side_eq: BandEqSection::new(sr, config.side_eq),
            side_mono_coeffs,
            side_mono_state: BiquadState::default(),
            mid_peak: 0.0,
            side_peak: 0.0,
            mid_energy: 0.0,
            side_energy: 0.0,
            lr_cross_energy: 0.0,
            left_energy: 0.0,
            right_energy: 0.0,
            processed_frames: 0,
            sanitized_non_finite_count: 0,
        })
    }

    pub fn update_config(&mut self, config: MidSideMatrixEqConfig) -> Result<(), MidSideEqError> {
        config.validate()?;
        let sr = config.sample_rate_hz as f64;
        self.config = config;
        self.mid_gain_lin = db_to_lin_f64(config.mid_gain_db as f64);
        self.side_gain_lin = db_to_lin_f64(config.side_gain_db as f64) * config.stereo_width as f64;
        self.mid_eq.configure(sr, config.mid_eq);
        self.side_eq.configure(sr, config.side_eq);
        self.side_mono_coeffs = if config.side_bass_mono_enabled {
            BiquadCoeffs::highpass(sr, config.side_bass_mono_hz as f64, BUTTERWORTH_Q_2)
        } else {
            BiquadCoeffs::identity()
        };
        Ok(())
    }

    pub fn config(&self) -> MidSideMatrixEqConfig {
        self.config
    }

    pub fn reset(&mut self) {
        self.mid_eq.reset();
        self.side_eq.reset();
        self.side_mono_state.reset();
        self.mid_peak = 0.0;
        self.side_peak = 0.0;
        self.mid_energy = 0.0;
        self.side_energy = 0.0;
        self.lr_cross_energy = 0.0;
        self.left_energy = 0.0;
        self.right_energy = 0.0;
        self.processed_frames = 0;
        self.sanitized_non_finite_count = 0;
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let l_in = sanitize_f32(left, &mut self.sanitized_non_finite_count) as f64;
        let r_in = sanitize_f32(right, &mut self.sanitized_non_finite_count) as f64;

        let (mut m, mut s) = match self.config.mode {
            MidSideMode::Standard => ((l_in + r_in) * INV_SQRT_2, (l_in - r_in) * INV_SQRT_2),
            MidSideMode::HalfSumDiff => ((l_in + r_in) * 0.5, (l_in - r_in) * 0.5),
        };

        let (out_l, out_r) = if self.config.bypass {
            (l_in, r_in)
        } else {
            m = self.mid_eq.process(m) * self.mid_gain_lin;
            s = self.side_eq.process(s);
            if self.config.side_bass_mono_enabled {
                s = self.side_mono_state.process(s, &self.side_mono_coeffs);
            }
            s *= self.side_gain_lin;
            match self.config.mode {
                MidSideMode::Standard => ((m + s) * INV_SQRT_2, (m - s) * INV_SQRT_2),
                MidSideMode::HalfSumDiff => (m + s, m - s),
            }
        };

        let out_l = sanitize_f64(out_l, &mut self.sanitized_non_finite_count);
        let out_r = sanitize_f64(out_r, &mut self.sanitized_non_finite_count);

        let am = abs_f64(m);
        let as_ = abs_f64(s);
        if am > self.mid_peak {
            self.mid_peak = am;
        }
        if as_ > self.side_peak {
            self.side_peak = as_;
        }
        self.mid_energy += m * m;
        self.side_energy += s * s;
        self.lr_cross_energy += out_l * out_r;
        self.left_energy += out_l * out_l;
        self.right_energy += out_r * out_r;
        self.processed_frames += 1;

        (out_l as f32, out_r as f32)
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), MidSideEqError> {
        if left.len() != right.len() {
            return Err(MidSideEqError::BufferLengthMismatch);
        }
        for i in 0..left.len() {
            let (ol, or) = self.process_frame(left[i], right[i]);
            left[i] = ol;
            right[i] = or;
        }
        Ok(())
    }

    pub fn process_block_into(
        &mut self,
        in_left: &[f32],
        in_right: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<(), MidSideEqError> {
        let len = in_left.len();
        if in_right.len() != len || out_left.len() != len || out_right.len() != len {
            return Err(MidSideEqError::BufferLengthMismatch);
        }
        for i in 0..len {
            let (ol, or) = self.process_frame(in_left[i], in_right[i]);
            out_left[i] = ol;
            out_right[i] = or;
        }
        Ok(())
    }

    pub fn process_interleaved(&mut self, stereo: &mut [f32]) -> Result<(), MidSideEqError> {
        if !stereo.len().is_multiple_of(2) {
            return Err(MidSideEqError::OddInterleavedLength);
        }
        let mut i = 0;
        while i < stereo.len() {
            let (ol, or) = self.process_frame(stereo[i], stereo[i + 1]);
            stereo[i] = ol;
            stereo[i + 1] = or;
            i += 2;
        }
        Ok(())
    }

    pub fn telemetry(&self) -> MidSideTelemetry {
        let (mid_rms, side_rms, correlation) = if self.processed_frames > 0 {
            let inv_n = 1.0 / (self.processed_frames as f64);
            let m_rms = sqrt_f64(self.mid_energy * inv_n) as f32;
            let s_rms = sqrt_f64(self.side_energy * inv_n) as f32;
            let denom = sqrt_f64(self.left_energy * self.right_energy);
            let corr = if denom > 1.0e-18 {
                let raw = self.lr_cross_energy / denom;
                raw.clamp(-1.0, 1.0) as f32
            } else {
                0.0
            };
            (m_rms, s_rms, corr)
        } else {
            (0.0, 0.0, 0.0)
        };
        MidSideTelemetry {
            mid_peak: self.mid_peak as f32,
            side_peak: self.side_peak as f32,
            mid_rms,
            side_rms,
            correlation,
            processed_frames: self.processed_frames,
            sanitized_non_finite_count: self.sanitized_non_finite_count,
        }
    }
}

fn sanitize_f32(x: f32, counter: &mut u64) -> f32 {
    if x.is_finite() {
        x
    } else {
        *counter += 1;
        0.0
    }
}

fn sanitize_f64(x: f64, counter: &mut u64) -> f64 {
    if x.is_finite() {
        x
    } else {
        *counter += 1;
        0.0
    }
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn db_to_lin_f64(db: f64) -> f64 {
    exp_f64(db * LN_10_OVER_20)
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut g = if x > 1.0 { x * 0.5 } else { 1.0 };
    let mut bits = x.to_bits();
    bits = (bits >> 1) + 0x1ff8_0000_0000_0000;
    let init = f64::from_bits(bits);
    if init.is_finite() && init > 0.0 {
        g = init;
    }
    for _ in 0..8 {
        g = 0.5 * (g + x / g);
    }
    g
}

fn sin_cos_f64(x: f64) -> (f64, f64) {
    let k = round_to_i64(x / TAU_F64) as f64;
    let mut r = x - k * TAU_F64;
    let mut flip_sin = 1.0;
    let mut flip_cos = 1.0;
    if r > PI_F64 {
        r -= TAU_F64;
    } else if r < -PI_F64 {
        r += TAU_F64;
    }
    let half_pi = core::f64::consts::FRAC_PI_2;
    if r > half_pi {
        r = PI_F64 - r;
        flip_cos = -1.0;
    } else if r < -half_pi {
        r = -PI_F64 - r;
        flip_cos = -1.0;
    }
    if r < 0.0 {
        r = -r;
        flip_sin = -1.0;
    }
    let (s, c) = if r > core::f64::consts::FRAC_PI_4 {
        let u = half_pi - r;
        (cos_poly_f64(u), sin_poly_f64(u))
    } else {
        (sin_poly_f64(r), cos_poly_f64(r))
    };
    (s * flip_sin, c * flip_cos)
}

fn sin_poly_f64(x: f64) -> f64 {
    let x2 = x * x;
    let mut acc = 1.0 / 6_227_020_800.0;
    acc = acc * (-x2) + 1.0 / 39_916_800.0;
    acc = acc * (-x2) + 1.0 / 362_880.0;
    acc = acc * (-x2) + 1.0 / 5_040.0;
    acc = acc * (-x2) + 1.0 / 120.0;
    acc = acc * (-x2) + 1.0 / 6.0;
    acc = acc * (-x2) + 1.0;
    x * acc
}

fn cos_poly_f64(x: f64) -> f64 {
    let x2 = x * x;
    let mut acc = 1.0 / 479_001_600.0;
    acc = acc * (-x2) + 1.0 / 3_628_800.0;
    acc = acc * (-x2) + 1.0 / 40_320.0;
    acc = acc * (-x2) + 1.0 / 720.0;
    acc = acc * (-x2) + 1.0 / 24.0;
    acc = acc * (-x2) + 1.0 / 2.0;
    acc = acc * (-x2) + 1.0;
    acc
}

fn exp_f64(x: f64) -> f64 {
    let xc = x.clamp(-700.0, 700.0);
    let k = round_to_i64(xc * INV_LN_2);
    let r = xc - (k as f64) * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    for i in 1..=16 {
        term *= r / (i as f64);
        sum += term;
    }
    ldexp_f64(sum, k as i32)
}

fn round_to_i64(x: f64) -> i64 {
    if x >= 0.0 {
        (x + 0.5) as i64
    } else {
        (x - 0.5) as i64
    }
}

fn ldexp_f64(x: f64, exp: i32) -> f64 {
    let mut v = x;
    let mut e = exp;
    while e > 0 {
        let step = if e > 1000 { 1000 } else { e };
        let factor = f64::from_bits(((step + 1023) as u64) << 52);
        v *= factor;
        e -= step;
    }
    while e < 0 {
        let step = if e < -1000 { -1000 } else { e };
        let factor = f64::from_bits(((step + 1023) as u64) << 52);
        v *= factor;
        e -= step;
    }
    v
}

#[cfg(test)]
mod tests;
