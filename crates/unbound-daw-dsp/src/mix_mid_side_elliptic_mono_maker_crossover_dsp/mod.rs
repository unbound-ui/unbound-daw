#![cfg_attr(not(test), no_std)]

use core::f64::consts::{LN_2, LN_10, PI};
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_CUTOFF_HZ: f32 = 20.0;
const MAX_CUTOFF_HZ: f32 = 2_000.0;
const MIN_MONO_AMOUNT: f32 = 0.0;
const MAX_MONO_AMOUNT: f32 = 1.0;
const MIN_TRIM_DB: f32 = -12.0;
const MAX_TRIM_DB: f32 = 12.0;
const MIN_SIDE_WIDTH: f32 = 0.0;
const MAX_SIDE_WIDTH: f32 = 2.0;
const MAX_STAGES: usize = 4;
const TWO_PI_F64: f64 = 2.0 * PI;
const HALF_PI_F64: f64 = 0.5 * PI;
const SQRT_HALF_F64: f64 = 0.707_106_781_186_547_6;
const LR8_Q1_F64: f64 = 0.541_196_100_146_197;
const LR8_Q2_F64: f64 = 1.306_562_964_876_376_6;
const DENORMAL_GUARD_F64: f64 = 1.0e-30;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EllipticError {
    InvalidSampleRate,
    InvalidCutoffFrequency,
    InvalidMonoAmount,
    InvalidLowMidTrimDb,
    InvalidHighSideWidth,
    InvalidFrequencyProbe,
    BufferLengthMismatch,
    NonFiniteSample,
}

impl EllipticError {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须在 8000 至 384000 Hz 之间且为有限值",
            Self::InvalidCutoffFrequency => {
                "椭圆分频频率必须在 20 至 2000 Hz 之间且低于奈奎斯特频率"
            }
            Self::InvalidMonoAmount => "低频单声道化强度必须在 0 至 1 之间且为有限值",
            Self::InvalidLowMidTrimDb => "低频中置补偿增益必须在 -12 至 +12 dB 之间且为有限值",
            Self::InvalidHighSideWidth => "高频侧声道宽度必须在 0 至 2 之间且为有限值",
            Self::InvalidFrequencyProbe => "频响检测频率必须为非负有限值且不超过奈奎斯特频率",
            Self::BufferLengthMismatch => "输入与输出声道缓冲区长度不一致",
            Self::NonFiniteSample => "音频样本包含非有限值",
        }
    }
}

impl fmt::Display for EllipticError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EllipticSlope {
    DbPerOct6,
    DbPerOct12,
    DbPerOct24,
    DbPerOct48,
}

impl EllipticSlope {
    pub fn stage_count(self) -> usize {
        match self {
            Self::DbPerOct6 => 1,
            Self::DbPerOct12 => 1,
            Self::DbPerOct24 => 2,
            Self::DbPerOct48 => 4,
        }
    }

    pub fn db_per_octave(self) -> u8 {
        match self {
            Self::DbPerOct6 => 6,
            Self::DbPerOct12 => 12,
            Self::DbPerOct24 => 24,
            Self::DbPerOct48 => 48,
        }
    }

    pub fn sum_hp_polarity(self) -> f64 {
        match self {
            Self::DbPerOct12 => -1.0,
            Self::DbPerOct6 | Self::DbPerOct24 | Self::DbPerOct48 => 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MidPhaseMode {
    MinimumPhase,
    PhaseAligned,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListenMode {
    Program,
    SideLow,
    SideHigh,
    MidOnly,
    SideOnly,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EllipticMonoMakerConfig {
    pub sample_rate_hz: f32,
    pub cutoff_hz: f32,
    pub slope: EllipticSlope,
    pub phase_mode: MidPhaseMode,
    pub mono_amount: f32,
    pub low_mid_trim_db: f32,
    pub high_side_width: f32,
    pub listen_mode: ListenMode,
    pub bypassed: bool,
}

impl EllipticMonoMakerConfig {
    pub fn new(sample_rate_hz: f32, cutoff_hz: f32) -> Result<Self, EllipticError> {
        let cfg = Self {
            sample_rate_hz,
            cutoff_hz,
            slope: EllipticSlope::DbPerOct24,
            phase_mode: MidPhaseMode::PhaseAligned,
            mono_amount: 1.0,
            low_mid_trim_db: 0.0,
            high_side_width: 1.0,
            listen_mode: ListenMode::Program,
            bypassed: false,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn with_slope(mut self, slope: EllipticSlope) -> Self {
        self.slope = slope;
        self
    }

    pub fn with_phase_mode(mut self, phase_mode: MidPhaseMode) -> Self {
        self.phase_mode = phase_mode;
        self
    }

    pub fn with_mono_amount(mut self, mono_amount: f32) -> Result<Self, EllipticError> {
        validate_mono_amount(mono_amount)?;
        self.mono_amount = mono_amount;
        Ok(self)
    }

    pub fn with_low_mid_trim_db(mut self, trim_db: f32) -> Result<Self, EllipticError> {
        validate_trim_db(trim_db)?;
        self.low_mid_trim_db = trim_db;
        Ok(self)
    }

    pub fn with_high_side_width(mut self, width: f32) -> Result<Self, EllipticError> {
        validate_side_width(width)?;
        self.high_side_width = width;
        Ok(self)
    }

    pub fn with_listen_mode(mut self, listen_mode: ListenMode) -> Self {
        self.listen_mode = listen_mode;
        self
    }

    pub fn with_bypassed(mut self, bypassed: bool) -> Self {
        self.bypassed = bypassed;
        self
    }

    pub fn validate(&self) -> Result<(), EllipticError> {
        validate_sample_rate(self.sample_rate_hz)?;
        validate_cutoff(self.sample_rate_hz, self.cutoff_hz)?;
        validate_mono_amount(self.mono_amount)?;
        validate_trim_db(self.low_mid_trim_db)?;
        validate_side_width(self.high_side_width)?;
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EllipticBandFrame {
    pub mid_low: f32,
    pub mid_high: f32,
    pub side_low: f32,
    pub side_high: f32,
    pub out_left: f32,
    pub out_right: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EllipticTelemetry {
    pub processed_frames: usize,
    pub input_correlation: f32,
    pub output_correlation: f32,
    pub side_low_rms_db: f32,
    pub side_high_rms_db: f32,
    pub peak_output: f32,
    pub clipped_frames: usize,
}

#[derive(Clone, Copy, Debug)]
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

    fn one_pole_lp(norm_freq: f64) -> Self {
        let k = tan_f64(PI * norm_freq);
        let norm = 1.0 / (1.0 + k);
        Self {
            b0: k * norm,
            b1: k * norm,
            b2: 0.0,
            a1: (k - 1.0) * norm,
            a2: 0.0,
        }
    }

    fn one_pole_hp(norm_freq: f64) -> Self {
        let k = tan_f64(PI * norm_freq);
        let norm = 1.0 / (1.0 + k);
        Self {
            b0: norm,
            b1: -norm,
            b2: 0.0,
            a1: (k - 1.0) * norm,
            a2: 0.0,
        }
    }

    fn second_order_lp(norm_freq: f64, q: f64) -> Self {
        let k = tan_f64(PI * norm_freq);
        let k2 = k * k;
        let inv_q = 1.0 / q;
        let norm = 1.0 / (1.0 + k * inv_q + k2);
        Self {
            b0: k2 * norm,
            b1: 2.0 * k2 * norm,
            b2: k2 * norm,
            a1: 2.0 * (k2 - 1.0) * norm,
            a2: (1.0 - k * inv_q + k2) * norm,
        }
    }

    fn second_order_hp(norm_freq: f64, q: f64) -> Self {
        let k = tan_f64(PI * norm_freq);
        let k2 = k * k;
        let inv_q = 1.0 / q;
        let norm = 1.0 / (1.0 + k * inv_q + k2);
        Self {
            b0: norm,
            b1: -2.0 * norm,
            b2: norm,
            a1: 2.0 * (k2 - 1.0) * norm,
            a2: (1.0 - k * inv_q + k2) * norm,
        }
    }

    fn eval_z(self, cos_w: f64, sin_w: f64) -> (f64, f64) {
        let cos_2w = 2.0 * cos_w * cos_w - 1.0;
        let sin_2w = 2.0 * sin_w * cos_w;
        let num_re = self.b0 + self.b1 * cos_w + self.b2 * cos_2w;
        let num_im = -self.b1 * sin_w - self.b2 * sin_2w;
        let den_re = 1.0 + self.a1 * cos_w + self.a2 * cos_2w;
        let den_im = -self.a1 * sin_w - self.a2 * sin_2w;
        let denom = den_re * den_re + den_im * den_im;
        if denom < 1.0e-30 {
            return (0.0, 0.0);
        }
        (
            (num_re * den_re + num_im * den_im) / denom,
            (num_im * den_re - num_re * den_im) / denom,
        )
    }
}

#[derive(Clone, Copy, Debug)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn zero() -> Self {
        Self { z1: 0.0, z2: 0.0 }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn tick(&mut self, coeffs: BiquadCoeffs, x: f64) -> f64 {
        let y = coeffs.b0 * x + self.z1;
        let next_z1 = coeffs.b1 * x - coeffs.a1 * y + self.z2;
        let next_z2 = coeffs.b2 * x - coeffs.a2 * y;
        self.z1 = if next_z1.abs() < DENORMAL_GUARD_F64 {
            0.0
        } else {
            next_z1
        };
        self.z2 = if next_z2.abs() < DENORMAL_GUARD_F64 {
            0.0
        } else {
            next_z2
        };
        y
    }
}

#[derive(Clone, Debug)]
pub struct MidSideEllipticMonoMaker {
    config: EllipticMonoMakerConfig,
    lp_coeffs: [BiquadCoeffs; MAX_STAGES],
    hp_coeffs: [BiquadCoeffs; MAX_STAGES],
    stage_count: usize,
    low_mid_trim_lin: f64,
    side_low_gain: f64,
    side_high_gain: f64,
    mid_lp_state: [BiquadState; MAX_STAGES],
    mid_hp_state: [BiquadState; MAX_STAGES],
    side_lp_state: [BiquadState; MAX_STAGES],
    side_hp_state: [BiquadState; MAX_STAGES],
}

impl MidSideEllipticMonoMaker {
    pub fn new(config: EllipticMonoMakerConfig) -> Result<Self, EllipticError> {
        config.validate()?;
        let mut inst = Self {
            config,
            lp_coeffs: [BiquadCoeffs::identity(); MAX_STAGES],
            hp_coeffs: [BiquadCoeffs::identity(); MAX_STAGES],
            stage_count: config.slope.stage_count(),
            low_mid_trim_lin: 1.0,
            side_low_gain: 0.0,
            side_high_gain: 1.0,
            mid_lp_state: [BiquadState::zero(); MAX_STAGES],
            mid_hp_state: [BiquadState::zero(); MAX_STAGES],
            side_lp_state: [BiquadState::zero(); MAX_STAGES],
            side_hp_state: [BiquadState::zero(); MAX_STAGES],
        };
        inst.rebuild_coefficients();
        Ok(inst)
    }

    pub fn reconfigure(&mut self, config: EllipticMonoMakerConfig) -> Result<(), EllipticError> {
        config.validate()?;
        let slope_changed = self.config.slope != config.slope;
        let sr_changed = (self.config.sample_rate_hz - config.sample_rate_hz).abs() > 0.0;
        self.config = config;
        self.rebuild_coefficients();
        if slope_changed || sr_changed {
            self.reset();
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        let mut i = 0;
        while i < MAX_STAGES {
            self.mid_lp_state[i].reset();
            self.mid_hp_state[i].reset();
            self.side_lp_state[i].reset();
            self.side_hp_state[i].reset();
            i += 1;
        }
    }

    pub fn config(&self) -> &EllipticMonoMakerConfig {
        &self.config
    }

    pub fn set_cutoff_hz(&mut self, cutoff_hz: f32) -> Result<(), EllipticError> {
        validate_cutoff(self.config.sample_rate_hz, cutoff_hz)?;
        self.config.cutoff_hz = cutoff_hz;
        self.rebuild_coefficients();
        Ok(())
    }

    pub fn set_mono_amount(&mut self, mono_amount: f32) -> Result<(), EllipticError> {
        validate_mono_amount(mono_amount)?;
        self.config.mono_amount = mono_amount;
        self.side_low_gain = (1.0 - mono_amount as f64).clamp(0.0, 1.0);
        Ok(())
    }

    pub fn set_low_mid_trim_db(&mut self, trim_db: f32) -> Result<(), EllipticError> {
        validate_trim_db(trim_db)?;
        self.config.low_mid_trim_db = trim_db;
        self.low_mid_trim_lin = pow10_f64((trim_db as f64) / 20.0);
        Ok(())
    }

    pub fn set_high_side_width(&mut self, width: f32) -> Result<(), EllipticError> {
        validate_side_width(width)?;
        self.config.high_side_width = width;
        self.side_high_gain = width as f64;
        Ok(())
    }

    pub fn set_slope(&mut self, slope: EllipticSlope) {
        if self.config.slope != slope {
            self.config.slope = slope;
            self.rebuild_coefficients();
            self.reset();
        }
    }

    pub fn set_phase_mode(&mut self, phase_mode: MidPhaseMode) {
        self.config.phase_mode = phase_mode;
    }

    pub fn set_listen_mode(&mut self, listen_mode: ListenMode) {
        self.config.listen_mode = listen_mode;
    }

    pub fn set_bypassed(&mut self, bypassed: bool) {
        self.config.bypassed = bypassed;
    }

    pub fn process_sample(&mut self, left: f32, right: f32) -> Result<(f32, f32), EllipticError> {
        let frame = self.process_sample_split(left, right)?;
        Ok((frame.out_left, frame.out_right))
    }

    pub fn process_sample_split(
        &mut self,
        left: f32,
        right: f32,
    ) -> Result<EllipticBandFrame, EllipticError> {
        if !left.is_finite() || !right.is_finite() {
            return Err(EllipticError::NonFiniteSample);
        }
        let mid_in = 0.5 * (left as f64 + right as f64);
        let side_in = 0.5 * (left as f64 - right as f64);

        let mut side_low = side_in;
        let mut side_high = side_in;
        let mut mid_low = mid_in;
        let mut mid_high = mid_in;

        let mut s = 0;
        while s < self.stage_count {
            side_low = self.side_lp_state[s].tick(self.lp_coeffs[s], side_low);
            side_high = self.side_hp_state[s].tick(self.hp_coeffs[s], side_high);
            mid_low = self.mid_lp_state[s].tick(self.lp_coeffs[s], mid_low);
            mid_high = self.mid_hp_state[s].tick(self.hp_coeffs[s], mid_high);
            s += 1;
        }

        let hp_pol = self.config.slope.sum_hp_polarity();
        let (out_l, out_r) = if self.config.bypassed {
            (left as f64, right as f64)
        } else {
            let mid_processed = match self.config.phase_mode {
                MidPhaseMode::MinimumPhase => mid_in * self.low_mid_trim_lin,
                MidPhaseMode::PhaseAligned => mid_low * self.low_mid_trim_lin + hp_pol * mid_high,
            };
            let side_processed =
                side_low * self.side_low_gain + hp_pol * side_high * self.side_high_gain;

            match self.config.listen_mode {
                ListenMode::Program => (
                    mid_processed + side_processed,
                    mid_processed - side_processed,
                ),
                ListenMode::SideLow => (side_low, -side_low),
                ListenMode::SideHigh => (side_high, -side_high),
                ListenMode::MidOnly => (mid_processed, mid_processed),
                ListenMode::SideOnly => (side_processed, -side_processed),
            }
        };

        Ok(EllipticBandFrame {
            mid_low: mid_low as f32,
            mid_high: mid_high as f32,
            side_low: side_low as f32,
            side_high: side_high as f32,
            out_left: out_l as f32,
            out_right: out_r as f32,
        })
    }

    pub fn process_block(
        &mut self,
        left_in: &[f32],
        right_in: &[f32],
        left_out: &mut [f32],
        right_out: &mut [f32],
    ) -> Result<EllipticTelemetry, EllipticError> {
        let len = left_in.len();
        if right_in.len() != len || left_out.len() != len || right_out.len() != len {
            return Err(EllipticError::BufferLengthMismatch);
        }

        let mut in_ll = 0.0f64;
        let mut in_rr = 0.0f64;
        let mut in_lr = 0.0f64;
        let mut out_ll = 0.0f64;
        let mut out_rr = 0.0f64;
        let mut out_lr = 0.0f64;
        let mut side_low_sq = 0.0f64;
        let mut side_high_sq = 0.0f64;
        let mut peak_out = 0.0f64;
        let mut clipped = 0usize;

        let mut i = 0;
        while i < len {
            let l_in = left_in[i];
            let r_in = right_in[i];
            let frame = self.process_sample_split(l_in, r_in)?;
            left_out[i] = frame.out_left;
            right_out[i] = frame.out_right;

            let li = l_in as f64;
            let ri = r_in as f64;
            let lo = frame.out_left as f64;
            let ro = frame.out_right as f64;
            let sl = frame.side_low as f64;
            let sh = frame.side_high as f64;

            in_ll += li * li;
            in_rr += ri * ri;
            in_lr += li * ri;
            out_ll += lo * lo;
            out_rr += ro * ro;
            out_lr += lo * ro;
            side_low_sq += sl * sl;
            side_high_sq += sh * sh;

            let abs_l = lo.abs();
            let abs_r = ro.abs();
            let sample_peak = if abs_l > abs_r { abs_l } else { abs_r };
            if sample_peak > peak_out {
                peak_out = sample_peak;
            }
            if sample_peak > 1.0 {
                clipped += 1;
            }
            i += 1;
        }

        let inv_n = if len > 0 { 1.0 / (len as f64) } else { 0.0 };
        Ok(EllipticTelemetry {
            processed_frames: len,
            input_correlation: compute_correlation(in_lr, in_ll, in_rr) as f32,
            output_correlation: compute_correlation(out_lr, out_ll, out_rr) as f32,
            side_low_rms_db: rms_to_db(sqrt_f64(side_low_sq * inv_n)) as f32,
            side_high_rms_db: rms_to_db(sqrt_f64(side_high_sq * inv_n)) as f32,
            peak_output: peak_out as f32,
            clipped_frames: clipped,
        })
    }

    pub fn side_magnitude_response(&self, freq_hz: f32) -> Result<f32, EllipticError> {
        validate_probe_freq(self.config.sample_rate_hz, freq_hz)?;
        let (re, im) = self.eval_side_response(freq_hz as f64);
        Ok(sqrt_f64(re * re + im * im) as f32)
    }

    pub fn side_magnitude_response_db(&self, freq_hz: f32) -> Result<f32, EllipticError> {
        let mag = self.side_magnitude_response(freq_hz)? as f64;
        Ok(rms_to_db(mag) as f32)
    }

    pub fn mid_magnitude_response(&self, freq_hz: f32) -> Result<f32, EllipticError> {
        validate_probe_freq(self.config.sample_rate_hz, freq_hz)?;
        let (re, im) = self.eval_mid_response(freq_hz as f64);
        Ok(sqrt_f64(re * re + im * im) as f32)
    }

    pub fn crossover_sum_magnitude(&self, freq_hz: f32) -> Result<f32, EllipticError> {
        validate_probe_freq(self.config.sample_rate_hz, freq_hz)?;
        let (lp_re, lp_im) = self.eval_cascade(&self.lp_coeffs, freq_hz as f64);
        let (hp_re, hp_im) = self.eval_cascade(&self.hp_coeffs, freq_hz as f64);
        let pol = self.config.slope.sum_hp_polarity();
        let re = lp_re + pol * hp_re;
        let im = lp_im + pol * hp_im;
        Ok(sqrt_f64(re * re + im * im) as f32)
    }

    pub fn band_magnitude_at_cutoff(&self) -> (f32, f32) {
        let fc = self.config.cutoff_hz as f64;
        let (lp_re, lp_im) = self.eval_cascade(&self.lp_coeffs, fc);
        let (hp_re, hp_im) = self.eval_cascade(&self.hp_coeffs, fc);
        (
            sqrt_f64(lp_re * lp_re + lp_im * lp_im) as f32,
            sqrt_f64(hp_re * hp_re + hp_im * hp_im) as f32,
        )
    }

    pub fn phase_difference_at_freq_rad(&self, freq_hz: f32) -> Result<f32, EllipticError> {
        validate_probe_freq(self.config.sample_rate_hz, freq_hz)?;
        let (m_re, m_im) = self.eval_mid_response(freq_hz as f64);
        let (s_re, s_im) = self.eval_side_response(freq_hz as f64);
        let dot = m_re * s_re + m_im * s_im;
        let cross = s_im * m_re - s_re * m_im;
        Ok(atan2_f64(cross, dot) as f32)
    }

    fn eval_cascade(&self, coeffs: &[BiquadCoeffs; MAX_STAGES], freq_hz: f64) -> (f64, f64) {
        let omega = TWO_PI_F64 * freq_hz / (self.config.sample_rate_hz as f64);
        let cos_w = cos_f64(omega);
        let sin_w = sin_f64(omega);
        let mut re = 1.0f64;
        let mut im = 0.0f64;
        let mut s = 0;
        while s < self.stage_count {
            let (sr, si) = coeffs[s].eval_z(cos_w, sin_w);
            let nr = re * sr - im * si;
            let ni = re * si + im * sr;
            re = nr;
            im = ni;
            s += 1;
        }
        (re, im)
    }

    fn eval_side_response(&self, freq_hz: f64) -> (f64, f64) {
        let (lp_re, lp_im) = self.eval_cascade(&self.lp_coeffs, freq_hz);
        let (hp_re, hp_im) = self.eval_cascade(&self.hp_coeffs, freq_hz);
        let pol = self.config.slope.sum_hp_polarity();
        (
            self.side_low_gain * lp_re + pol * self.side_high_gain * hp_re,
            self.side_low_gain * lp_im + pol * self.side_high_gain * hp_im,
        )
    }

    fn eval_mid_response(&self, freq_hz: f64) -> (f64, f64) {
        match self.config.phase_mode {
            MidPhaseMode::MinimumPhase => (self.low_mid_trim_lin, 0.0),
            MidPhaseMode::PhaseAligned => {
                let (lp_re, lp_im) = self.eval_cascade(&self.lp_coeffs, freq_hz);
                let (hp_re, hp_im) = self.eval_cascade(&self.hp_coeffs, freq_hz);
                let pol = self.config.slope.sum_hp_polarity();
                (
                    self.low_mid_trim_lin * lp_re + pol * hp_re,
                    self.low_mid_trim_lin * lp_im + pol * hp_im,
                )
            }
        }
    }

    fn rebuild_coefficients(&mut self) {
        let norm_freq = (self.config.cutoff_hz as f64) / (self.config.sample_rate_hz as f64);
        self.lp_coeffs = [BiquadCoeffs::identity(); MAX_STAGES];
        self.hp_coeffs = [BiquadCoeffs::identity(); MAX_STAGES];
        self.stage_count = self.config.slope.stage_count();
        self.low_mid_trim_lin = pow10_f64((self.config.low_mid_trim_db as f64) / 20.0);
        self.side_low_gain = (1.0 - self.config.mono_amount as f64).clamp(0.0, 1.0);
        self.side_high_gain = self.config.high_side_width as f64;

        match self.config.slope {
            EllipticSlope::DbPerOct6 => {
                self.lp_coeffs[0] = BiquadCoeffs::one_pole_lp(norm_freq);
                self.hp_coeffs[0] = BiquadCoeffs::one_pole_hp(norm_freq);
            }
            EllipticSlope::DbPerOct12 => {
                self.lp_coeffs[0] = BiquadCoeffs::second_order_lp(norm_freq, 0.5);
                self.hp_coeffs[0] = BiquadCoeffs::second_order_hp(norm_freq, 0.5);
            }
            EllipticSlope::DbPerOct24 => {
                let lp = BiquadCoeffs::second_order_lp(norm_freq, SQRT_HALF_F64);
                let hp = BiquadCoeffs::second_order_hp(norm_freq, SQRT_HALF_F64);
                self.lp_coeffs[0] = lp;
                self.lp_coeffs[1] = lp;
                self.hp_coeffs[0] = hp;
                self.hp_coeffs[1] = hp;
            }
            EllipticSlope::DbPerOct48 => {
                let lp1 = BiquadCoeffs::second_order_lp(norm_freq, LR8_Q1_F64);
                let lp2 = BiquadCoeffs::second_order_lp(norm_freq, LR8_Q2_F64);
                let hp1 = BiquadCoeffs::second_order_hp(norm_freq, LR8_Q1_F64);
                let hp2 = BiquadCoeffs::second_order_hp(norm_freq, LR8_Q2_F64);
                self.lp_coeffs = [lp1, lp2, lp1, lp2];
                self.hp_coeffs = [hp1, hp2, hp1, hp2];
            }
        }
    }
}

fn validate_sample_rate(sample_rate_hz: f32) -> Result<(), EllipticError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(EllipticError::InvalidSampleRate);
    }
    Ok(())
}

fn validate_cutoff(sample_rate_hz: f32, cutoff_hz: f32) -> Result<(), EllipticError> {
    let nyquist = 0.5 * sample_rate_hz;
    if !cutoff_hz.is_finite()
        || cutoff_hz < MIN_CUTOFF_HZ
        || cutoff_hz > MAX_CUTOFF_HZ
        || cutoff_hz >= nyquist
    {
        return Err(EllipticError::InvalidCutoffFrequency);
    }
    Ok(())
}

fn validate_mono_amount(mono_amount: f32) -> Result<(), EllipticError> {
    if !mono_amount.is_finite() || mono_amount < MIN_MONO_AMOUNT || mono_amount > MAX_MONO_AMOUNT {
        return Err(EllipticError::InvalidMonoAmount);
    }
    Ok(())
}

fn validate_trim_db(trim_db: f32) -> Result<(), EllipticError> {
    if !trim_db.is_finite() || trim_db < MIN_TRIM_DB || trim_db > MAX_TRIM_DB {
        return Err(EllipticError::InvalidLowMidTrimDb);
    }
    Ok(())
}

fn validate_side_width(width: f32) -> Result<(), EllipticError> {
    if !width.is_finite() || width < MIN_SIDE_WIDTH || width > MAX_SIDE_WIDTH {
        return Err(EllipticError::InvalidHighSideWidth);
    }
    Ok(())
}

fn validate_probe_freq(sample_rate_hz: f32, freq_hz: f32) -> Result<(), EllipticError> {
    let nyquist = 0.5 * sample_rate_hz;
    if !freq_hz.is_finite() || freq_hz < 0.0 || freq_hz > nyquist {
        return Err(EllipticError::InvalidFrequencyProbe);
    }
    Ok(())
}

fn compute_correlation(lr: f64, ll: f64, rr: f64) -> f64 {
    let denom = sqrt_f64(ll * rr);
    if denom < 1.0e-18 {
        return 1.0;
    }
    (lr / denom).clamp(-1.0, 1.0)
}

fn rms_to_db(rms: f64) -> f64 {
    let floored = if rms < 1.0e-6 { 1.0e-6 } else { rms };
    20.0 * ln_f64(floored) / LN_10
}

fn sin_f64(x: f64) -> f64 {
    let mut r = x % TWO_PI_F64;
    if r > PI {
        r -= TWO_PI_F64;
    } else if r < -PI {
        r += TWO_PI_F64;
    }
    if r > HALF_PI_F64 {
        r = PI - r;
    } else if r < -HALF_PI_F64 {
        r = -PI - r;
    }
    let r2 = r * r;
    let mut term = r;
    let mut sum = r;
    let mut k = 1u32;
    while k <= 10 {
        let d1 = (2 * k) as f64;
        let d2 = (2 * k + 1) as f64;
        term *= -r2 / (d1 * d2);
        sum += term;
        k += 1;
    }
    sum
}

fn cos_f64(x: f64) -> f64 {
    sin_f64(x + HALF_PI_F64)
}

fn tan_f64(x: f64) -> f64 {
    let s = sin_f64(x);
    let c = cos_f64(x);
    if c.abs() < 1.0e-12 {
        if s >= 0.0 { 1.0e12 } else { -1.0e12 }
    } else {
        s / c
    }
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    let mut guess = if x >= 1.0 { x * 0.5 } else { 1.0 };
    let mut i = 0;
    while i < 40 {
        let next = 0.5 * (guess + x / guess);
        if (next - guess).abs() <= guess * 1.0e-15 {
            return next;
        }
        guess = next;
        i += 1;
    }
    guess
}

fn exp_f64(x: f64) -> f64 {
    if x > 709.0 {
        return f64::INFINITY;
    }
    if x < -709.0 {
        return 0.0;
    }
    let k = round_to_i64(x / LN_2);
    let r = x - (k as f64) * LN_2;
    let mut term = 1.0f64;
    let mut sum = 1.0f64;
    let mut i = 1u32;
    while i <= 24 {
        term *= r / (i as f64);
        sum += term;
        if term.abs() < 1.0e-16 * sum.abs() {
            break;
        }
        i += 1;
    }
    let mut scale = 1.0f64;
    let mut steps = if k >= 0 { k } else { -k };
    let base = if k >= 0 { 2.0f64 } else { 0.5f64 };
    while steps > 0 {
        scale *= base;
        steps -= 1;
    }
    sum * scale
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return f64::NEG_INFINITY;
    }
    let bits = x.to_bits();
    let exp_biased = ((bits >> 52) & 0x7ff) as i64;
    let exp = exp_biased - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let mut m = f64::from_bits(mant_bits);
    let mut e = exp;
    let sqrt2 = 1.414_213_562_373_095_1f64;
    if m > sqrt2 {
        m *= 0.5;
        e += 1;
    }
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let mut term = y;
    let mut sum = y;
    let mut k = 1u32;
    while k <= 20 {
        term *= y2;
        sum += term / ((2 * k + 1) as f64);
        k += 1;
    }
    2.0 * sum + (e as f64) * LN_2
}

fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
}

fn atan_unit_f64(x: f64) -> f64 {
    let x2 = x * x;
    let mut term = x;
    let mut sum = x;
    let mut k = 1u32;
    while k <= 24 {
        term *= -x2;
        let next = term / ((2 * k + 1) as f64);
        sum += next;
        if next.abs() < 1.0e-15 {
            break;
        }
        k += 1;
    }
    sum
}

fn atan_f64(x: f64) -> f64 {
    let abs_x = x.abs();
    let val = if abs_x <= 0.414_213_562_373_095_03 {
        atan_unit_f64(abs_x)
    } else if abs_x <= 2.414_213_562_373_095 {
        PI * 0.25 + atan_unit_f64((abs_x - 1.0) / (abs_x + 1.0))
    } else {
        HALF_PI_F64 - atan_unit_f64(1.0 / abs_x)
    };
    if x < 0.0 { -val } else { val }
}

fn atan2_f64(y: f64, x: f64) -> f64 {
    if x > 0.0 {
        atan_f64(y / x)
    } else if x < 0.0 && y >= 0.0 {
        atan_f64(y / x) + PI
    } else if x < 0.0 && y < 0.0 {
        atan_f64(y / x) - PI
    } else if y > 0.0 {
        HALF_PI_F64
    } else if y < 0.0 {
        -HALF_PI_F64
    } else {
        0.0
    }
}

fn round_to_i64(x: f64) -> i64 {
    if x >= 0.0 {
        (x + 0.5) as i64
    } else {
        (x - 0.5) as i64
    }
}

#[cfg(test)]
mod tests;
