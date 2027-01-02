#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::fmt;

const PI: f64 = 3.14159265358979323846;
const TAU: f64 = 6.28318530717958647692;
const FRAC_PI_2: f64 = 1.57079632679489661923;
const FRAC_PI_6: f64 = 0.52359877559829887308;
const INV_SQRT_2: f64 = 0.70710678118654752440;
const SQRT_3: f64 = 1.73205080756887729353;
const LN_2: f64 = 0.69314718055994530942;
const LN_10: f64 = 2.30258509299404568402;
const TAN_FRAC_PI_12: f64 = 0.26794919243112270647;
const BUTTERWORTH_6_Q1: f64 = 0.51763809020504152470;
const BUTTERWORTH_6_Q2: f64 = 0.70710678118654752440;
const BUTTERWORTH_6_Q3: f64 = 1.93185165257813657349;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_CUTOFF_HZ: f64 = 20.0;
const MAX_CUTOFF_HZ: f64 = 500.0;
const MAX_CUTOFF_NYQUIST_RATIO: f64 = 0.45;
const MIN_GAIN_DB: f64 = -12.0;
const MAX_GAIN_DB: f64 = 12.0;
const MIN_WIDTH: f64 = 0.0;
const MAX_WIDTH: f64 = 2.0;
const MIN_BLEND: f64 = 0.0;
const MAX_BLEND: f64 = 1.0;
const MAX_SMOOTHING_MS: f64 = 250.0;
const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
const DEFAULT_CUTOFF_HZ: f64 = 90.0;
const DEFAULT_SMOOTHING_MS: f64 = 10.0;
const MAX_STAGES: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidSideMatrixMode {
    EqualPower,
    HalfSum,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EllipticalSlope {
    Order1_6dB,
    Order2_12dB,
    Order4_24dB,
    Order6_36dB,
}

impl EllipticalSlope {
    pub fn stage_count(self) -> usize {
        match self {
            Self::Order1_6dB => 1,
            Self::Order2_12dB => 1,
            Self::Order4_24dB => 2,
            Self::Order6_36dB => 3,
        }
    }

    pub fn db_per_octave(self) -> f64 {
        match self {
            Self::Order1_6dB => 6.0,
            Self::Order2_12dB => 12.0,
            Self::Order4_24dB => 24.0,
            Self::Order6_36dB => 36.0,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Order1_6dB => "一阶 6 dB/倍频程",
            Self::Order2_12dB => "二阶 12 dB/倍频程",
            Self::Order4_24dB => "四阶 24 dB/倍频程",
            Self::Order6_36dB => "六阶 36 dB/倍频程",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EllipticalPreset {
    VinylMastering,
    ClubBassTight,
    SubMonoGentle,
    WideMixSafe,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EllipticalBassEqError {
    InvalidSampleRate(f64),
    InvalidCutoffHz { cutoff_hz: f64, max_allowed_hz: f64 },
    InvalidMidGainDb(f64),
    InvalidSideGainDb(f64),
    InvalidOutputTrimDb(f64),
    InvalidStereoWidth(f64),
    InvalidMonoBlend(f64),
    InvalidSmoothingMs(f64),
    InvalidAnalysisFrequency(f64),
    ChannelLengthMismatch { left_len: usize, right_len: usize },
}

impl fmt::Display for EllipticalBassEqError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(sr) => {
                write!(
                    f,
                    "采样率 {sr:.1} Hz 无效，必须在 {MIN_SAMPLE_RATE_HZ:.0} 至 {MAX_SAMPLE_RATE_HZ:.0} Hz 之间"
                )
            }
            Self::InvalidCutoffHz {
                cutoff_hz,
                max_allowed_hz,
            } => {
                write!(
                    f,
                    "椭圆高通截止频率 {cutoff_hz:.2} Hz 无效，必须在 {MIN_CUTOFF_HZ:.0} 至 {max_allowed_hz:.2} Hz 之间"
                )
            }
            Self::InvalidMidGainDb(db) => {
                write!(
                    f,
                    "中声道增益 {db:.2} dB 无效，必须在 {MIN_GAIN_DB:.1} 至 {MAX_GAIN_DB:.1} dB 之间"
                )
            }
            Self::InvalidSideGainDb(db) => {
                write!(
                    f,
                    "侧声道增益 {db:.2} dB 无效，必须在 {MIN_GAIN_DB:.1} 至 {MAX_GAIN_DB:.1} dB 之间"
                )
            }
            Self::InvalidOutputTrimDb(db) => {
                write!(
                    f,
                    "输出修剪增益 {db:.2} dB 无效，必须在 {MIN_GAIN_DB:.1} 至 {MAX_GAIN_DB:.1} dB 之间"
                )
            }
            Self::InvalidStereoWidth(w) => {
                write!(
                    f,
                    "立体声宽度 {w:.2} 无效，必须在 {MIN_WIDTH:.1} 至 {MAX_WIDTH:.1} 之间"
                )
            }
            Self::InvalidMonoBlend(b) => {
                write!(
                    f,
                    "低频单声道混合比例 {b:.2} 无效，必须在 {MIN_BLEND:.1} 至 {MAX_BLEND:.1} 之间"
                )
            }
            Self::InvalidSmoothingMs(ms) => {
                write!(
                    f,
                    "参数平滑时间 {ms:.2} ms 无效，必须在 0.0 至 {MAX_SMOOTHING_MS:.1} ms 之间"
                )
            }
            Self::InvalidAnalysisFrequency(freq) => {
                write!(
                    f,
                    "频响分析频率 {freq:.2} Hz 无效，必须为有限正数且小于奈奎斯特频率"
                )
            }
            Self::ChannelLengthMismatch {
                left_len,
                right_len,
            } => {
                write!(
                    f,
                    "左右声道缓冲区长度不一致：左声道 {left_len}，右声道 {right_len}"
                )
            }
        }
    }
}

impl Error for EllipticalBassEqError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EllipticalBassEqConfig {
    pub sample_rate_hz: f64,
    pub matrix_mode: MidSideMatrixMode,
    pub slope: EllipticalSlope,
    pub side_hpf_cutoff_hz: f64,
    pub mono_blend: f64,
    pub match_mid_phase: bool,
    pub mid_gain_db: f64,
    pub side_gain_db: f64,
    pub stereo_width: f64,
    pub output_trim_db: f64,
    pub smoothing_ms: f64,
    pub bypassed: bool,
    pub side_listen: bool,
}

impl Default for EllipticalBassEqConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            matrix_mode: MidSideMatrixMode::EqualPower,
            slope: EllipticalSlope::Order2_12dB,
            side_hpf_cutoff_hz: DEFAULT_CUTOFF_HZ,
            mono_blend: 1.0,
            match_mid_phase: true,
            mid_gain_db: 0.0,
            side_gain_db: 0.0,
            stereo_width: 1.0,
            output_trim_db: 0.0,
            smoothing_ms: DEFAULT_SMOOTHING_MS,
            bypassed: false,
            side_listen: false,
        }
    }
}

impl EllipticalBassEqConfig {
    pub fn from_preset(preset: EllipticalPreset, sample_rate_hz: f64) -> Self {
        let mut cfg = Self {
            sample_rate_hz,
            ..Self::default()
        };
        match preset {
            EllipticalPreset::VinylMastering => {
                cfg.slope = EllipticalSlope::Order1_6dB;
                cfg.side_hpf_cutoff_hz = 120.0;
                cfg.mono_blend = 1.0;
                cfg.match_mid_phase = true;
                cfg.stereo_width = 1.0;
            }
            EllipticalPreset::ClubBassTight => {
                cfg.slope = EllipticalSlope::Order4_24dB;
                cfg.side_hpf_cutoff_hz = 100.0;
                cfg.mono_blend = 1.0;
                cfg.match_mid_phase = true;
                cfg.stereo_width = 1.05;
            }
            EllipticalPreset::SubMonoGentle => {
                cfg.slope = EllipticalSlope::Order2_12dB;
                cfg.side_hpf_cutoff_hz = 80.0;
                cfg.mono_blend = 0.85;
                cfg.match_mid_phase = true;
                cfg.stereo_width = 1.0;
            }
            EllipticalPreset::WideMixSafe => {
                cfg.slope = EllipticalSlope::Order2_12dB;
                cfg.side_hpf_cutoff_hz = 60.0;
                cfg.mono_blend = 1.0;
                cfg.match_mid_phase = false;
                cfg.stereo_width = 1.15;
            }
        }
        cfg
    }

    pub fn validate(&self) -> Result<(), EllipticalBassEqError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(EllipticalBassEqError::InvalidSampleRate(
                self.sample_rate_hz,
            ));
        }
        let max_allowed_hz = core_min(
            MAX_CUTOFF_HZ,
            self.sample_rate_hz * MAX_CUTOFF_NYQUIST_RATIO,
        );
        if !self.side_hpf_cutoff_hz.is_finite()
            || self.side_hpf_cutoff_hz < MIN_CUTOFF_HZ
            || self.side_hpf_cutoff_hz > max_allowed_hz
        {
            return Err(EllipticalBassEqError::InvalidCutoffHz {
                cutoff_hz: self.side_hpf_cutoff_hz,
                max_allowed_hz,
            });
        }
        if !self.mid_gain_db.is_finite()
            || self.mid_gain_db < MIN_GAIN_DB
            || self.mid_gain_db > MAX_GAIN_DB
        {
            return Err(EllipticalBassEqError::InvalidMidGainDb(self.mid_gain_db));
        }
        if !self.side_gain_db.is_finite()
            || self.side_gain_db < MIN_GAIN_DB
            || self.side_gain_db > MAX_GAIN_DB
        {
            return Err(EllipticalBassEqError::InvalidSideGainDb(self.side_gain_db));
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < MIN_GAIN_DB
            || self.output_trim_db > MAX_GAIN_DB
        {
            return Err(EllipticalBassEqError::InvalidOutputTrimDb(
                self.output_trim_db,
            ));
        }
        if !self.stereo_width.is_finite()
            || self.stereo_width < MIN_WIDTH
            || self.stereo_width > MAX_WIDTH
        {
            return Err(EllipticalBassEqError::InvalidStereoWidth(self.stereo_width));
        }
        if !self.mono_blend.is_finite()
            || self.mono_blend < MIN_BLEND
            || self.mono_blend > MAX_BLEND
        {
            return Err(EllipticalBassEqError::InvalidMonoBlend(self.mono_blend));
        }
        if !self.smoothing_ms.is_finite()
            || self.smoothing_ms < 0.0
            || self.smoothing_ms > MAX_SMOOTHING_MS
        {
            return Err(EllipticalBassEqError::InvalidSmoothingMs(self.smoothing_ms));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct EllipticalTelemetry {
    pub mid_rms: f64,
    pub side_rms: f64,
    pub correlation: f64,
    pub side_energy_reduction_db: f64,
    pub peak_out_left: f64,
    pub peak_out_right: f64,
    pub processed_frames: u64,
    pub clipped_samples: u64,
    pub nan_sanitized_count: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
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

    fn first_order_hpf(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let k = core_tan(PI * cutoff_hz / sample_rate_hz);
        let norm = 1.0 / (1.0 + k);
        Self {
            b0: norm,
            b1: -norm,
            b2: 0.0,
            a1: (k - 1.0) * norm,
            a2: 0.0,
        }
    }

    fn first_order_apf_from_hpf(hpf: Self) -> Self {
        Self {
            b0: hpf.a1,
            b1: 1.0,
            b2: 0.0,
            a1: hpf.a1,
            a2: 0.0,
        }
    }

    fn second_order_hpf(cutoff_hz: f64, sample_rate_hz: f64, q: f64) -> Self {
        let k = core_tan(PI * cutoff_hz / sample_rate_hz);
        let k2 = k * k;
        let k_over_q = k / q;
        let norm = 1.0 / (1.0 + k_over_q + k2);
        Self {
            b0: norm,
            b1: -2.0 * norm,
            b2: norm,
            a1: 2.0 * (k2 - 1.0) * norm,
            a2: (1.0 - k_over_q + k2) * norm,
        }
    }

    fn second_order_apf_from_hpf(hpf: Self) -> Self {
        Self {
            b0: hpf.a2,
            b1: hpf.a1,
            b2: 1.0,
            a1: hpf.a1,
            a2: hpf.a2,
        }
    }

    fn eval_complex(self, omega: f64) -> (f64, f64) {
        let (s1, c1) = core_sin_cos(omega);
        let (s2, c2) = core_sin_cos(2.0 * omega);
        let num_re = self.b0 + self.b1 * c1 + self.b2 * c2;
        let num_im = -self.b1 * s1 - self.b2 * s2;
        let den_re = 1.0 + self.a1 * c1 + self.a2 * c2;
        let den_im = -self.a1 * s1 - self.a2 * s2;
        let den_mag2 = den_re * den_re + den_im * den_im;
        if den_mag2 < 1e-24 {
            return (0.0, 0.0);
        }
        let re = (num_re * den_re + num_im * den_im) / den_mag2;
        let im = (num_im * den_re - num_re * den_im) / den_mag2;
        (re, im)
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, input: f64, c: BiquadCoeffs) -> f64 {
        let out = c.b0 * input + self.z1;
        let next_z1 = c.b1 * input - c.a1 * out + self.z2;
        let next_z2 = c.b2 * input - c.a2 * out;
        self.z1 = flush_denormal(next_z1);
        self.z2 = flush_denormal(next_z2);
        out
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleSmoother {
    current: f64,
    target: f64,
    coeff: f64,
}

impl OnePoleSmoother {
    fn new(initial: f64, coeff: f64) -> Self {
        Self {
            current: initial,
            target: initial,
            coeff,
        }
    }

    fn set_target(&mut self, target: f64) {
        self.target = target;
    }

    fn set_coeff(&mut self, coeff: f64) {
        self.coeff = coeff;
    }

    fn snap(&mut self, value: f64) {
        self.current = value;
        self.target = value;
    }

    fn next(&mut self) -> f64 {
        self.current += self.coeff * (self.target - self.current);
        self.current = flush_denormal(self.current);
        self.current
    }
}

#[derive(Debug, Clone)]
pub struct EllipticalBassEqDsp {
    config: EllipticalBassEqConfig,
    active_stages: usize,
    side_coeffs: [BiquadCoeffs; MAX_STAGES],
    mid_apf_coeffs: [BiquadCoeffs; MAX_STAGES],
    side_states: [BiquadState; MAX_STAGES],
    mid_apf_states: [BiquadState; MAX_STAGES],
    mid_gain_smoother: OnePoleSmoother,
    side_gain_smoother: OnePoleSmoother,
    width_smoother: OnePoleSmoother,
    blend_smoother: OnePoleSmoother,
    trim_smoother: OnePoleSmoother,
    sum_mid_sq: f64,
    sum_side_in_sq: f64,
    sum_side_out_sq: f64,
    sum_l_sq: f64,
    sum_r_sq: f64,
    sum_lr: f64,
    meter_frames: u64,
    peak_out_left: f64,
    peak_out_right: f64,
    processed_frames: u64,
    clipped_samples: u64,
    nan_sanitized_count: u64,
}

impl EllipticalBassEqDsp {
    pub fn new(config: EllipticalBassEqConfig) -> Result<Self, EllipticalBassEqError> {
        config.validate()?;
        let coeff = smoothing_coeff(config.smoothing_ms, config.sample_rate_hz);
        let mut dsp = Self {
            config,
            active_stages: 1,
            side_coeffs: [BiquadCoeffs::identity(); MAX_STAGES],
            mid_apf_coeffs: [BiquadCoeffs::identity(); MAX_STAGES],
            side_states: [BiquadState::default(); MAX_STAGES],
            mid_apf_states: [BiquadState::default(); MAX_STAGES],
            mid_gain_smoother: OnePoleSmoother::new(db_to_lin(config.mid_gain_db), coeff),
            side_gain_smoother: OnePoleSmoother::new(db_to_lin(config.side_gain_db), coeff),
            width_smoother: OnePoleSmoother::new(config.stereo_width, coeff),
            blend_smoother: OnePoleSmoother::new(config.mono_blend, coeff),
            trim_smoother: OnePoleSmoother::new(db_to_lin(config.output_trim_db), coeff),
            sum_mid_sq: 0.0,
            sum_side_in_sq: 0.0,
            sum_side_out_sq: 0.0,
            sum_l_sq: 0.0,
            sum_r_sq: 0.0,
            sum_lr: 0.0,
            meter_frames: 0,
            peak_out_left: 0.0,
            peak_out_right: 0.0,
            processed_frames: 0,
            clipped_samples: 0,
            nan_sanitized_count: 0,
        };
        dsp.recompute_filters();
        Ok(dsp)
    }

    pub fn config(&self) -> EllipticalBassEqConfig {
        self.config
    }

    pub fn apply_config(
        &mut self,
        config: EllipticalBassEqConfig,
    ) -> Result<(), EllipticalBassEqError> {
        config.validate()?;
        let coeff = smoothing_coeff(config.smoothing_ms, config.sample_rate_hz);
        let filter_dirty = config.sample_rate_hz != self.config.sample_rate_hz
            || config.slope != self.config.slope
            || config.side_hpf_cutoff_hz != self.config.side_hpf_cutoff_hz;
        let slope_changed = config.slope != self.config.slope;
        let sample_rate_changed = config.sample_rate_hz != self.config.sample_rate_hz;
        self.config = config;
        self.mid_gain_smoother.set_coeff(coeff);
        self.side_gain_smoother.set_coeff(coeff);
        self.width_smoother.set_coeff(coeff);
        self.blend_smoother.set_coeff(coeff);
        self.trim_smoother.set_coeff(coeff);
        self.mid_gain_smoother
            .set_target(db_to_lin(config.mid_gain_db));
        self.side_gain_smoother
            .set_target(db_to_lin(config.side_gain_db));
        self.width_smoother.set_target(config.stereo_width);
        self.blend_smoother.set_target(config.mono_blend);
        self.trim_smoother
            .set_target(db_to_lin(config.output_trim_db));
        if filter_dirty {
            self.recompute_filters();
        }
        if slope_changed || sample_rate_changed {
            self.reset_filter_states();
        }
        Ok(())
    }

    pub fn apply_preset(&mut self, preset: EllipticalPreset) -> Result<(), EllipticalBassEqError> {
        let cfg = EllipticalBassEqConfig::from_preset(preset, self.config.sample_rate_hz);
        self.apply_config(cfg)
    }

    pub fn snap_smoothers(&mut self) {
        self.mid_gain_smoother
            .snap(db_to_lin(self.config.mid_gain_db));
        self.side_gain_smoother
            .snap(db_to_lin(self.config.side_gain_db));
        self.width_smoother.snap(self.config.stereo_width);
        self.blend_smoother.snap(self.config.mono_blend);
        self.trim_smoother
            .snap(db_to_lin(self.config.output_trim_db));
    }

    pub fn reset(&mut self) {
        self.reset_filter_states();
        self.reset_telemetry();
        self.snap_smoothers();
    }

    pub fn reset_filter_states(&mut self) {
        let mut i = 0;
        while i < MAX_STAGES {
            self.side_states[i].reset();
            self.mid_apf_states[i].reset();
            i += 1;
        }
    }

    pub fn reset_telemetry(&mut self) {
        self.sum_mid_sq = 0.0;
        self.sum_side_in_sq = 0.0;
        self.sum_side_out_sq = 0.0;
        self.sum_l_sq = 0.0;
        self.sum_r_sq = 0.0;
        self.sum_lr = 0.0;
        self.meter_frames = 0;
        self.peak_out_left = 0.0;
        self.peak_out_right = 0.0;
        self.processed_frames = 0;
        self.clipped_samples = 0;
        self.nan_sanitized_count = 0;
    }

    pub fn process_frame(&mut self, left_in: f64, right_in: f64) -> (f64, f64) {
        let l_in = if left_in.is_finite() {
            left_in
        } else {
            self.nan_sanitized_count = self.nan_sanitized_count.saturating_add(1);
            0.0
        };
        let r_in = if right_in.is_finite() {
            right_in
        } else {
            self.nan_sanitized_count = self.nan_sanitized_count.saturating_add(1);
            0.0
        };

        let mid_gain = self.mid_gain_smoother.next();
        let side_gain = self.side_gain_smoother.next();
        let width = self.width_smoother.next();
        let blend = self.blend_smoother.next();
        let trim = self.trim_smoother.next();

        let (mid_in, side_in) = encode_mid_side(l_in, r_in, self.config.matrix_mode);

        let (out_l, out_r, mid_out, side_out) = if self.config.bypassed {
            (l_in, r_in, mid_in, side_in)
        } else {
            let mut side_hp = side_in;
            let mut i = 0;
            while i < self.active_stages {
                side_hp = self.side_states[i].process(side_hp, self.side_coeffs[i]);
                i += 1;
            }
            let side_blended = side_in * (1.0 - blend) + side_hp * blend;

            let mid_filtered = if self.config.match_mid_phase {
                let mut m = mid_in;
                let mut j = 0;
                while j < self.active_stages {
                    m = self.mid_apf_states[j].process(m, self.mid_apf_coeffs[j]);
                    j += 1;
                }
                m
            } else {
                mid_in
            };

            let mid_scaled = mid_filtered * mid_gain * trim;
            let side_scaled = side_blended * side_gain * width * trim;

            let (dec_l, dec_r) = if self.config.side_listen {
                (side_scaled, -side_scaled)
            } else {
                decode_mid_side(mid_scaled, side_scaled, self.config.matrix_mode)
            };
            (dec_l, dec_r, mid_scaled, side_scaled)
        };

        let final_l = if out_l.is_finite() { out_l } else { 0.0 };
        let final_r = if out_r.is_finite() { out_r } else { 0.0 };

        let abs_l = core_abs(final_l);
        let abs_r = core_abs(final_r);
        if abs_l > self.peak_out_left {
            self.peak_out_left = abs_l;
        }
        if abs_r > self.peak_out_right {
            self.peak_out_right = abs_r;
        }
        if abs_l > 1.0 {
            self.clipped_samples = self.clipped_samples.saturating_add(1);
        }
        if abs_r > 1.0 {
            self.clipped_samples = self.clipped_samples.saturating_add(1);
        }

        self.sum_mid_sq += mid_out * mid_out;
        self.sum_side_in_sq += side_in * side_in;
        self.sum_side_out_sq += side_out * side_out;
        self.sum_l_sq += final_l * final_l;
        self.sum_r_sq += final_r * final_r;
        self.sum_lr += final_l * final_r;
        self.meter_frames = self.meter_frames.saturating_add(1);
        self.processed_frames = self.processed_frames.saturating_add(1);

        (final_l, final_r)
    }

    pub fn process_block_in_place(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), EllipticalBassEqError> {
        if left.len() != right.len() {
            return Err(EllipticalBassEqError::ChannelLengthMismatch {
                left_len: left.len(),
                right_len: right.len(),
            });
        }
        let len = left.len();
        let mut i = 0;
        while i < len {
            let (l_out, r_out) = self.process_frame(left[i], right[i]);
            left[i] = l_out;
            right[i] = r_out;
            i += 1;
        }
        Ok(())
    }

    pub fn telemetry(&self) -> EllipticalTelemetry {
        if self.meter_frames == 0 {
            return EllipticalTelemetry::default();
        }
        let n = self.meter_frames as f64;
        let mid_rms = core_sqrt(self.sum_mid_sq / n);
        let side_rms = core_sqrt(self.sum_side_out_sq / n);
        let denom = core_sqrt(self.sum_l_sq * self.sum_r_sq);
        let correlation = if denom > 1e-18 {
            core_clamp(self.sum_lr / denom, -1.0, 1.0)
        } else {
            1.0
        };
        let side_energy_reduction_db = if self.sum_side_in_sq > 1e-18 {
            let ratio = core_sqrt(self.sum_side_out_sq / self.sum_side_in_sq);
            lin_to_db(ratio)
        } else {
            0.0
        };
        EllipticalTelemetry {
            mid_rms,
            side_rms,
            correlation,
            side_energy_reduction_db,
            peak_out_left: self.peak_out_left,
            peak_out_right: self.peak_out_right,
            processed_frames: self.processed_frames,
            clipped_samples: self.clipped_samples,
            nan_sanitized_count: self.nan_sanitized_count,
        }
    }

    pub fn side_hpf_response(&self, freq_hz: f64) -> Result<(f64, f64), EllipticalBassEqError> {
        let nyquist = 0.5 * self.config.sample_rate_hz;
        if !freq_hz.is_finite() || freq_hz <= 0.0 || freq_hz >= nyquist {
            return Err(EllipticalBassEqError::InvalidAnalysisFrequency(freq_hz));
        }
        let omega = TAU * freq_hz / self.config.sample_rate_hz;
        let (re, im) = self.eval_side_cascade(omega);
        let blended_re = (1.0 - self.config.mono_blend) + self.config.mono_blend * re;
        let blended_im = self.config.mono_blend * im;
        let mag = core_sqrt(blended_re * blended_re + blended_im * blended_im);
        let phase = core_atan2(blended_im, blended_re);
        Ok((lin_to_db(mag), phase))
    }

    pub fn mid_allpass_magnitude_db(&self, freq_hz: f64) -> Result<f64, EllipticalBassEqError> {
        let nyquist = 0.5 * self.config.sample_rate_hz;
        if !freq_hz.is_finite() || freq_hz <= 0.0 || freq_hz >= nyquist {
            return Err(EllipticalBassEqError::InvalidAnalysisFrequency(freq_hz));
        }
        if !self.config.match_mid_phase {
            return Ok(0.0);
        }
        let omega = TAU * freq_hz / self.config.sample_rate_hz;
        let (mut acc_re, mut acc_im) = (1.0, 0.0);
        let mut i = 0;
        while i < self.active_stages {
            let (re, im) = self.mid_apf_coeffs[i].eval_complex(omega);
            let next_re = acc_re * re - acc_im * im;
            let next_im = acc_re * im + acc_im * re;
            acc_re = next_re;
            acc_im = next_im;
            i += 1;
        }
        let mag = core_sqrt(acc_re * acc_re + acc_im * acc_im);
        Ok(lin_to_db(mag))
    }

    fn eval_side_cascade(&self, omega: f64) -> (f64, f64) {
        let (mut acc_re, mut acc_im) = (1.0, 0.0);
        let mut i = 0;
        while i < self.active_stages {
            let (re, im) = self.side_coeffs[i].eval_complex(omega);
            let next_re = acc_re * re - acc_im * im;
            let next_im = acc_re * im + acc_im * re;
            acc_re = next_re;
            acc_im = next_im;
            i += 1;
        }
        (acc_re, acc_im)
    }

    fn recompute_filters(&mut self) {
        let fc = self.config.side_hpf_cutoff_hz;
        let fs = self.config.sample_rate_hz;
        self.side_coeffs = [BiquadCoeffs::identity(); MAX_STAGES];
        self.mid_apf_coeffs = [BiquadCoeffs::identity(); MAX_STAGES];
        match self.config.slope {
            EllipticalSlope::Order1_6dB => {
                self.active_stages = 1;
                let s0 = BiquadCoeffs::first_order_hpf(fc, fs);
                self.side_coeffs[0] = s0;
                self.mid_apf_coeffs[0] = BiquadCoeffs::first_order_apf_from_hpf(s0);
            }
            EllipticalSlope::Order2_12dB => {
                self.active_stages = 1;
                let s0 = BiquadCoeffs::second_order_hpf(fc, fs, INV_SQRT_2);
                self.side_coeffs[0] = s0;
                self.mid_apf_coeffs[0] = BiquadCoeffs::second_order_apf_from_hpf(s0);
            }
            EllipticalSlope::Order4_24dB => {
                self.active_stages = 2;
                let s0 = BiquadCoeffs::second_order_hpf(fc, fs, INV_SQRT_2);
                let ap0 = BiquadCoeffs::second_order_apf_from_hpf(s0);
                self.side_coeffs[0] = s0;
                self.side_coeffs[1] = s0;
                self.mid_apf_coeffs[0] = ap0;
                self.mid_apf_coeffs[1] = ap0;
            }
            EllipticalSlope::Order6_36dB => {
                self.active_stages = 3;
                let qs = [BUTTERWORTH_6_Q1, BUTTERWORTH_6_Q2, BUTTERWORTH_6_Q3];
                let mut i = 0;
                while i < 3 {
                    let si = BiquadCoeffs::second_order_hpf(fc, fs, qs[i]);
                    self.side_coeffs[i] = si;
                    self.mid_apf_coeffs[i] = BiquadCoeffs::second_order_apf_from_hpf(si);
                    i += 1;
                }
            }
        }
    }
}

pub fn encode_mid_side(left: f64, right: f64, mode: MidSideMatrixMode) -> (f64, f64) {
    match mode {
        MidSideMatrixMode::EqualPower => ((left + right) * INV_SQRT_2, (left - right) * INV_SQRT_2),
        MidSideMatrixMode::HalfSum => (0.5 * (left + right), 0.5 * (left - right)),
    }
}

pub fn decode_mid_side(mid: f64, side: f64, mode: MidSideMatrixMode) -> (f64, f64) {
    match mode {
        MidSideMatrixMode::EqualPower => ((mid + side) * INV_SQRT_2, (mid - side) * INV_SQRT_2),
        MidSideMatrixMode::HalfSum => (mid + side, mid - side),
    }
}

fn smoothing_coeff(smoothing_ms: f64, sample_rate_hz: f64) -> f64 {
    if smoothing_ms <= 0.0 {
        return 1.0;
    }
    let samples = smoothing_ms * 0.001 * sample_rate_hz;
    if samples <= 1.0 {
        1.0
    } else {
        1.0 - core_exp(-1.0 / samples)
    }
}

fn flush_denormal(x: f64) -> f64 {
    if core_abs(x) < 1e-24 { 0.0 } else { x }
}

fn db_to_lin(db: f64) -> f64 {
    core_exp(db * (LN_10 / 20.0))
}

fn lin_to_db(lin: f64) -> f64 {
    let clamped = if lin < 1e-12 { 1e-12 } else { lin };
    20.0 * (core_ln(clamped) / LN_10)
}

fn core_abs(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn core_min(a: f64, b: f64) -> f64 {
    if a < b { a } else { b }
}

fn core_clamp(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

fn core_floor(x: f64) -> f64 {
    let trunc = (x as i64) as f64;
    if x < trunc { trunc - 1.0 } else { trunc }
}

fn core_sqrt(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut v = x;
    let mut scale = 1.0;
    while v >= 4.0 {
        v *= 0.25;
        scale *= 2.0;
    }
    while v < 0.25 {
        v *= 4.0;
        scale *= 0.5;
    }
    let mut g = 0.5 * (v + 1.0);
    let mut i = 0;
    while i < 10 {
        g = 0.5 * (g + v / g);
        i += 1;
    }
    g * scale
}

fn core_sin_cos(x: f64) -> (f64, f64) {
    let k = core_floor(x / TAU + 0.5);
    let mut r = x - k * TAU;
    let mut cos_sign = 1.0;
    if r > FRAC_PI_2 {
        r = PI - r;
        cos_sign = -1.0;
    } else if r < -FRAC_PI_2 {
        r = -PI - r;
        cos_sign = -1.0;
    }
    let r2 = r * r;
    let mut sin_sum = r;
    let mut sin_term = r;
    let mut i = 1;
    while i <= 8 {
        let d1 = (2 * i) as f64;
        let d2 = (2 * i + 1) as f64;
        sin_term *= -r2 / (d1 * d2);
        sin_sum += sin_term;
        i += 1;
    }
    let mut cos_sum = 1.0;
    let mut cos_term = 1.0;
    let mut j = 1;
    while j <= 8 {
        let d1 = (2 * j - 1) as f64;
        let d2 = (2 * j) as f64;
        cos_term *= -r2 / (d1 * d2);
        cos_sum += cos_term;
        j += 1;
    }
    (sin_sum, cos_sum * cos_sign)
}

fn core_tan(x: f64) -> f64 {
    let (s, c) = core_sin_cos(x);
    if core_abs(c) < 1e-12 {
        if s < 0.0 { -1e12 } else { 1e12 }
    } else {
        s / c
    }
}

fn core_exp(x: f64) -> f64 {
    let clamped = core_clamp(x, -700.0, 700.0);
    let k_f = core_floor(clamped / LN_2 + 0.5);
    let r = clamped - k_f * LN_2;
    let mut sum = 1.0;
    let mut term = 1.0;
    let mut i = 1;
    while i <= 18 {
        term *= r / (i as f64);
        sum += term;
        i += 1;
    }
    let mut k = k_f as i64;
    if k > 0 {
        while k > 0 {
            sum *= 2.0;
            k -= 1;
        }
    } else if k < 0 {
        while k < 0 {
            sum *= 0.5;
            k += 1;
        }
    }
    sum
}

fn core_ln(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -100.0;
    }
    let mut m = x;
    let mut k = 0i64;
    while m >= 1.4142135623730951 {
        m *= 0.5;
        k += 1;
    }
    while m < INV_SQRT_2 {
        m *= 2.0;
        k -= 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut pow = t;
    let mut sum = t;
    let mut i = 1;
    while i <= 12 {
        pow *= t2;
        sum += pow / ((2 * i + 1) as f64);
        i += 1;
    }
    2.0 * sum + (k as f64) * LN_2
}

fn core_atan(x: f64) -> f64 {
    let neg = x < 0.0;
    let mut v = if neg { -x } else { x };
    let mut invert = false;
    let mut shift = false;
    if v > 1.0 {
        v = 1.0 / v;
        invert = true;
    }
    if v > TAN_FRAC_PI_12 {
        v = (SQRT_3 * v - 1.0) / (SQRT_3 + v);
        shift = true;
    }
    let v2 = v * v;
    let mut pow = v;
    let mut sum = v;
    let mut i = 1;
    while i <= 10 {
        pow *= -v2;
        sum += pow / ((2 * i + 1) as f64);
        i += 1;
    }
    let mut res = if shift { FRAC_PI_6 + sum } else { sum };
    if invert {
        res = FRAC_PI_2 - res;
    }
    if neg { -res } else { res }
}

fn core_atan2(y: f64, x: f64) -> f64 {
    if x > 0.0 {
        core_atan(y / x)
    } else if x < 0.0 && y >= 0.0 {
        core_atan(y / x) + PI
    } else if x < 0.0 && y < 0.0 {
        core_atan(y / x) - PI
    } else if y > 0.0 {
        FRAC_PI_2
    } else if y < 0.0 {
        -FRAC_PI_2
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests;
