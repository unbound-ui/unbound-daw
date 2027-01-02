#![cfg_attr(not(test), no_std)]

use core::f64::consts::{FRAC_1_SQRT_2, LN_2, LN_10, PI, SQRT_2};

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_CROSSOVER_HZ: f64 = 20.0;
const MAX_CROSSOVER_NYQUIST_RATIO: f64 = 0.45;
const MIN_WIDTH: f64 = 0.0;
const MAX_WIDTH: f64 = 2.0;
const MIN_TRIM_DB: f64 = -24.0;
const MAX_TRIM_DB: f64 = 24.0;
const MIN_CORR_WINDOW_MS: f64 = 1.0;
const MAX_CORR_WINDOW_MS: f64 = 2_000.0;
const DENORMAL_FLOOR: f64 = 1.0e-18;
const DB_FLOOR_LINEAR: f64 = 1.0e-12;
const DB_FLOOR_VALUE: f64 = -240.0;
const TWO_PI: f64 = 2.0 * PI;
const HALF_PI: f64 = 0.5 * PI;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrossoverSlope {
    Lr2,
    Lr4,
}

impl CrossoverSlope {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Lr2 => "Linkwitz-Riley 12 dB/oct (2 阶)",
            Self::Lr4 => "Linkwitz-Riley 24 dB/oct (4 阶)",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WidthMode {
    Linear,
    ConstantPower,
}

impl WidthMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Linear => "线性中侧缩放",
            Self::ConstantPower => "恒功率声场旋转",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BassMonoError {
    InvalidSampleRate,
    InvalidCrossoverFreq,
    InvalidWidth,
    InvalidLowMonoBlend,
    InvalidHighWidthOffset,
    InvalidTrimDb,
    InvalidCorrelationWindow,
    InvalidBufferLength,
    InvalidInterleavedLength,
}

impl BassMonoError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidCrossoverFreq => "分频频率必须为有限正数且不高于奈奎斯特频率的 0.45 倍",
            Self::InvalidWidth => "声场宽度参数必须为有限数值且位于 0.0 至 2.0 之间",
            Self::InvalidLowMonoBlend => "低频单声道混合比例必须为有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidHighWidthOffset => "高频宽度偏移必须为有限数值且位于 -1.0 至 1.0 之间",
            Self::InvalidTrimDb => "增益微调参数必须为有限数值且位于 -24.0 dB 至 24.0 dB 之间",
            Self::InvalidCorrelationWindow => {
                "相关性平滑时间窗口必须为有限正数且位于 1.0 ms 至 2000.0 ms 之间"
            }
            Self::InvalidBufferLength => "输入与输出左右声道缓冲区长度必须完全一致",
            Self::InvalidInterleavedLength => "交错立体声缓冲区长度必须为偶数",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StereoFrame {
    pub left: f64,
    pub right: f64,
}

impl StereoFrame {
    pub fn new(left: f64, right: f64) -> Self {
        Self { left, right }
    }

    pub fn silence() -> Self {
        Self {
            left: 0.0,
            right: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MsFrame {
    pub mid: f64,
    pub side: f64,
}

impl MsFrame {
    pub fn new(mid: f64, side: f64) -> Self {
        Self { mid, side }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BassMonoConfig {
    pub sample_rate_hz: f64,
    pub bass_mono_enabled: bool,
    pub crossover_freq_hz: f64,
    pub crossover_slope: CrossoverSlope,
    pub width: f64,
    pub width_mode: WidthMode,
    pub low_mono_blend: f64,
    pub high_width_offset: f64,
    pub mid_trim_db: f64,
    pub side_trim_db: f64,
    pub output_trim_db: f64,
    pub correlation_window_ms: f64,
    pub bypass: bool,
}

impl Default for BassMonoConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            bass_mono_enabled: true,
            crossover_freq_hz: 120.0,
            crossover_slope: CrossoverSlope::Lr4,
            width: 1.0,
            width_mode: WidthMode::Linear,
            low_mono_blend: 1.0,
            high_width_offset: 0.0,
            mid_trim_db: 0.0,
            side_trim_db: 0.0,
            output_trim_db: 0.0,
            correlation_window_ms: 50.0,
            bypass: false,
        }
    }
}

impl BassMonoConfig {
    pub fn validate(&self) -> Result<(), BassMonoError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(BassMonoError::InvalidSampleRate);
        }
        let max_crossover_hz = self.sample_rate_hz * 0.5 * MAX_CROSSOVER_NYQUIST_RATIO;
        if !self.crossover_freq_hz.is_finite()
            || self.crossover_freq_hz < MIN_CROSSOVER_HZ
            || self.crossover_freq_hz > max_crossover_hz
        {
            return Err(BassMonoError::InvalidCrossoverFreq);
        }
        if !self.width.is_finite() || self.width < MIN_WIDTH || self.width > MAX_WIDTH {
            return Err(BassMonoError::InvalidWidth);
        }
        if !self.low_mono_blend.is_finite()
            || self.low_mono_blend < 0.0
            || self.low_mono_blend > 1.0
        {
            return Err(BassMonoError::InvalidLowMonoBlend);
        }
        if !self.high_width_offset.is_finite()
            || self.high_width_offset < -1.0
            || self.high_width_offset > 1.0
        {
            return Err(BassMonoError::InvalidHighWidthOffset);
        }
        if !is_valid_trim_db(self.mid_trim_db)
            || !is_valid_trim_db(self.side_trim_db)
            || !is_valid_trim_db(self.output_trim_db)
        {
            return Err(BassMonoError::InvalidTrimDb);
        }
        if !self.correlation_window_ms.is_finite()
            || self.correlation_window_ms < MIN_CORR_WINDOW_MS
            || self.correlation_window_ms > MAX_CORR_WINDOW_MS
        {
            return Err(BassMonoError::InvalidCorrelationWindow);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BassMonoTelemetry {
    pub input_mid_rms_db: f64,
    pub input_side_rms_db: f64,
    pub output_mid_rms_db: f64,
    pub output_side_rms_db: f64,
    pub output_low_side_rms_db: f64,
    pub phase_correlation: f64,
    pub width_ratio: f64,
    pub peak_output_db: f64,
    pub has_phase_warning: bool,
}

impl Default for BassMonoTelemetry {
    fn default() -> Self {
        Self {
            input_mid_rms_db: DB_FLOOR_VALUE,
            input_side_rms_db: DB_FLOOR_VALUE,
            output_mid_rms_db: DB_FLOOR_VALUE,
            output_side_rms_db: DB_FLOOR_VALUE,
            output_low_side_rms_db: DB_FLOOR_VALUE,
            phase_correlation: 1.0,
            width_ratio: 0.0,
            peak_output_db: DB_FLOOR_VALUE,
            has_phase_warning: false,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    fn lowpass(sample_rate_hz: f64, freq_hz: f64, q: f64) -> Self {
        let omega = TWO_PI * freq_hz / sample_rate_hz;
        let sin_w = sin_f64(omega);
        let cos_w = cos_f64(omega);
        let alpha = sin_w / (2.0 * q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let one_minus_cos = 1.0 - cos_w;
        Self {
            b0: (0.5 * one_minus_cos) * inv_a0,
            b1: one_minus_cos * inv_a0,
            b2: (0.5 * one_minus_cos) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn highpass(sample_rate_hz: f64, freq_hz: f64, q: f64) -> Self {
        let omega = TWO_PI * freq_hz / sample_rate_hz;
        let sin_w = sin_f64(omega);
        let cos_w = cos_f64(omega);
        let alpha = sin_w / (2.0 * q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let one_plus_cos = 1.0 + cos_w;
        Self {
            b0: (0.5 * one_plus_cos) * inv_a0,
            b1: (-one_plus_cos) * inv_a0,
            b2: (0.5 * one_plus_cos) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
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
        let y = c.b0 * input + self.z1;
        let z1_next = c.b1 * input - c.a1 * y + self.z2;
        let z2_next = c.b2 * input - c.a2 * y;
        self.z1 = flush_denormal(z1_next);
        self.z2 = flush_denormal(z2_next);
        flush_denormal(y)
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct LinkwitzRileyBand {
    lp_stage1: BiquadState,
    lp_stage2: BiquadState,
    hp_stage1: BiquadState,
    hp_stage2: BiquadState,
}

impl LinkwitzRileyBand {
    fn reset(&mut self) {
        self.lp_stage1.reset();
        self.lp_stage2.reset();
        self.hp_stage1.reset();
        self.hp_stage2.reset();
    }

    fn split(
        &mut self,
        input: f64,
        lp: BiquadCoeffs,
        hp: BiquadCoeffs,
        slope: CrossoverSlope,
    ) -> (f64, f64) {
        let low = match slope {
            CrossoverSlope::Lr2 => self.lp_stage1.process(input, lp),
            CrossoverSlope::Lr4 => {
                let first = self.lp_stage1.process(input, lp);
                self.lp_stage2.process(first, lp)
            }
        };
        let high = match slope {
            CrossoverSlope::Lr2 => -self.hp_stage1.process(input, hp),
            CrossoverSlope::Lr4 => {
                let first = self.hp_stage1.process(input, hp);
                self.hp_stage2.process(first, hp)
            }
        };
        (low, high)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct StereoMidSideWidthBassMonoDsp {
    config: BassMonoConfig,
    lp_coeffs: BiquadCoeffs,
    hp_coeffs: BiquadCoeffs,
    mid_band: LinkwitzRileyBand,
    side_band: LinkwitzRileyBand,
    mid_gain: f64,
    side_gain: f64,
    output_gain: f64,
    high_width_m_gain: f64,
    high_width_s_gain: f64,
    corr_alpha: f64,
    in_mid_sq: f64,
    in_side_sq: f64,
    out_mid_sq: f64,
    out_side_sq: f64,
    out_low_side_sq: f64,
    corr_lr: f64,
    corr_ll: f64,
    corr_rr: f64,
    peak_out: f64,
}

impl StereoMidSideWidthBassMonoDsp {
    pub fn new(config: BassMonoConfig) -> Result<Self, BassMonoError> {
        config.validate()?;
        let mut dsp = Self {
            config,
            lp_coeffs: BiquadCoeffs::default(),
            hp_coeffs: BiquadCoeffs::default(),
            mid_band: LinkwitzRileyBand::default(),
            side_band: LinkwitzRileyBand::default(),
            mid_gain: 1.0,
            side_gain: 1.0,
            output_gain: 1.0,
            high_width_m_gain: 1.0,
            high_width_s_gain: 1.0,
            corr_alpha: 0.01,
            in_mid_sq: 0.0,
            in_side_sq: 0.0,
            out_mid_sq: 0.0,
            out_side_sq: 0.0,
            out_low_side_sq: 0.0,
            corr_lr: 0.0,
            corr_ll: 0.0,
            corr_rr: 0.0,
            peak_out: 0.0,
        };
        dsp.recompute_derived();
        Ok(dsp)
    }

    pub fn update_config(&mut self, config: BassMonoConfig) -> Result<(), BassMonoError> {
        config.validate()?;
        let reset_filters = (config.sample_rate_hz - self.config.sample_rate_hz).abs() > 1.0e-6
            || config.crossover_slope != self.config.crossover_slope;
        self.config = config;
        self.recompute_derived();
        if reset_filters {
            self.reset();
        }
        Ok(())
    }

    pub fn config(&self) -> &BassMonoConfig {
        &self.config
    }

    pub fn reset(&mut self) {
        self.mid_band.reset();
        self.side_band.reset();
        self.in_mid_sq = 0.0;
        self.in_side_sq = 0.0;
        self.out_mid_sq = 0.0;
        self.out_side_sq = 0.0;
        self.out_low_side_sq = 0.0;
        self.corr_lr = 0.0;
        self.corr_ll = 0.0;
        self.corr_rr = 0.0;
        self.peak_out = 0.0;
    }

    pub fn process_frame(&mut self, input: StereoFrame) -> StereoFrame {
        let in_l = sanitize_sample(input.left);
        let in_r = sanitize_sample(input.right);
        let in_ms = encode_mid_side(StereoFrame::new(in_l, in_r));

        if self.config.bypass {
            self.update_meters(in_ms, in_ms, 0.0, StereoFrame::new(in_l, in_r));
            return StereoFrame::new(in_l, in_r);
        }

        let (low_m, high_m) = self.mid_band.split(
            in_ms.mid,
            self.lp_coeffs,
            self.hp_coeffs,
            self.config.crossover_slope,
        );
        let (low_s, high_s) = self.side_band.split(
            in_ms.side,
            self.lp_coeffs,
            self.hp_coeffs,
            self.config.crossover_slope,
        );

        let low_side_scale = if self.config.bass_mono_enabled {
            1.0 - self.config.low_mono_blend
        } else {
            1.0
        };
        let shaped_low_m = low_m;
        let shaped_low_s = low_s * low_side_scale;

        let shaped_high_m = high_m * self.high_width_m_gain;
        let shaped_high_s = high_s * self.high_width_s_gain;

        let out_mid = (shaped_low_m + shaped_high_m) * self.mid_gain * self.output_gain;
        let out_side = (shaped_low_s + shaped_high_s) * self.side_gain * self.output_gain;
        let metered_low_side = shaped_low_s * self.side_gain * self.output_gain;

        let out_ms = MsFrame::new(flush_denormal(out_mid), flush_denormal(out_side));
        let out_frame = decode_mid_side(out_ms);
        let clean_out = StereoFrame::new(
            sanitize_sample(out_frame.left),
            sanitize_sample(out_frame.right),
        );

        self.update_meters(in_ms, out_ms, flush_denormal(metered_low_side), clean_out);
        clean_out
    }

    pub fn process_block_in_place(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), BassMonoError> {
        if left.len() != right.len() {
            return Err(BassMonoError::InvalidBufferLength);
        }
        let mut idx = 0;
        while idx < left.len() {
            let out = self.process_frame(StereoFrame::new(left[idx], right[idx]));
            left[idx] = out.left;
            right[idx] = out.right;
            idx += 1;
        }
        Ok(())
    }

    pub fn process_block(
        &mut self,
        in_left: &[f64],
        in_right: &[f64],
        out_left: &mut [f64],
        out_right: &mut [f64],
    ) -> Result<(), BassMonoError> {
        let len = in_left.len();
        if in_right.len() != len || out_left.len() != len || out_right.len() != len {
            return Err(BassMonoError::InvalidBufferLength);
        }
        let mut idx = 0;
        while idx < len {
            let out = self.process_frame(StereoFrame::new(in_left[idx], in_right[idx]));
            out_left[idx] = out.left;
            out_right[idx] = out.right;
            idx += 1;
        }
        Ok(())
    }

    pub fn process_interleaved_f32(&mut self, samples: &mut [f32]) -> Result<(), BassMonoError> {
        if samples.len() % 2 != 0 {
            return Err(BassMonoError::InvalidInterleavedLength);
        }
        let mut idx = 0;
        while idx < samples.len() {
            let frame = StereoFrame::new(f64::from(samples[idx]), f64::from(samples[idx + 1]));
            let out = self.process_frame(frame);
            samples[idx] = out.left as f32;
            samples[idx + 1] = out.right as f32;
            idx += 2;
        }
        Ok(())
    }

    pub fn telemetry(&self) -> BassMonoTelemetry {
        let in_mid_rms = sqrt_f64(max_f64(self.in_mid_sq, 0.0));
        let in_side_rms = sqrt_f64(max_f64(self.in_side_sq, 0.0));
        let out_mid_rms = sqrt_f64(max_f64(self.out_mid_sq, 0.0));
        let out_side_rms = sqrt_f64(max_f64(self.out_side_sq, 0.0));
        let out_low_side_rms = sqrt_f64(max_f64(self.out_low_side_sq, 0.0));

        let denom = sqrt_f64(max_f64(self.corr_ll * self.corr_rr, 0.0));
        let phase_correlation = if denom > DB_FLOOR_LINEAR {
            clamp_f64(self.corr_lr / denom, -1.0, 1.0)
        } else {
            1.0
        };

        let ms_sum = out_mid_rms + out_side_rms;
        let width_ratio = if ms_sum > DB_FLOOR_LINEAR {
            clamp_f64(out_side_rms / ms_sum, 0.0, 1.0)
        } else {
            0.0
        };

        BassMonoTelemetry {
            input_mid_rms_db: linear_to_db(in_mid_rms),
            input_side_rms_db: linear_to_db(in_side_rms),
            output_mid_rms_db: linear_to_db(out_mid_rms),
            output_side_rms_db: linear_to_db(out_side_rms),
            output_low_side_rms_db: linear_to_db(out_low_side_rms),
            phase_correlation,
            width_ratio,
            peak_output_db: linear_to_db(self.peak_out),
            has_phase_warning: phase_correlation < 0.0,
        }
    }

    fn recompute_derived(&mut self) {
        let q = match self.config.crossover_slope {
            CrossoverSlope::Lr2 => 0.5,
            CrossoverSlope::Lr4 => FRAC_1_SQRT_2,
        };
        self.lp_coeffs =
            BiquadCoeffs::lowpass(self.config.sample_rate_hz, self.config.crossover_freq_hz, q);
        self.hp_coeffs =
            BiquadCoeffs::highpass(self.config.sample_rate_hz, self.config.crossover_freq_hz, q);

        let (base_m, base_s) = apply_width_gains(self.config.width, self.config.width_mode);
        self.mid_gain = base_m * db_to_linear(self.config.mid_trim_db);
        self.side_gain = base_s * db_to_linear(self.config.side_trim_db);
        self.output_gain = db_to_linear(self.config.output_trim_db);

        let high_effective_width =
            clamp_f64(1.0 + self.config.high_width_offset, MIN_WIDTH, MAX_WIDTH);
        let (high_m, high_s) = apply_width_gains(high_effective_width, self.config.width_mode);
        self.high_width_m_gain = high_m;
        self.high_width_s_gain = high_s;

        let tau_samples = self.config.sample_rate_hz * (self.config.correlation_window_ms * 0.001);
        let alpha = 1.0 - exp_f64(-1.0 / max_f64(tau_samples, 1.0));
        self.corr_alpha = clamp_f64(alpha, 1.0e-6, 1.0);
    }

    fn update_meters(&mut self, in_ms: MsFrame, out_ms: MsFrame, low_side: f64, out: StereoFrame) {
        let a = self.corr_alpha;
        let one_minus_a = 1.0 - a;
        self.in_mid_sq = flush_denormal(one_minus_a * self.in_mid_sq + a * in_ms.mid * in_ms.mid);
        self.in_side_sq =
            flush_denormal(one_minus_a * self.in_side_sq + a * in_ms.side * in_ms.side);
        self.out_mid_sq =
            flush_denormal(one_minus_a * self.out_mid_sq + a * out_ms.mid * out_ms.mid);
        self.out_side_sq =
            flush_denormal(one_minus_a * self.out_side_sq + a * out_ms.side * out_ms.side);
        self.out_low_side_sq =
            flush_denormal(one_minus_a * self.out_low_side_sq + a * low_side * low_side);
        self.corr_lr = flush_denormal(one_minus_a * self.corr_lr + a * out.left * out.right);
        self.corr_ll = flush_denormal(one_minus_a * self.corr_ll + a * out.left * out.left);
        self.corr_rr = flush_denormal(one_minus_a * self.corr_rr + a * out.right * out.right);
        let frame_peak = max_f64(abs_f64(out.left), abs_f64(out.right));
        if frame_peak > self.peak_out {
            self.peak_out = frame_peak;
        }
    }
}

pub fn encode_mid_side(frame: StereoFrame) -> MsFrame {
    MsFrame {
        mid: 0.5 * (frame.left + frame.right),
        side: 0.5 * (frame.left - frame.right),
    }
}

pub fn decode_mid_side(ms: MsFrame) -> StereoFrame {
    StereoFrame {
        left: ms.mid + ms.side,
        right: ms.mid - ms.side,
    }
}

pub fn apply_width_gains(width: f64, mode: WidthMode) -> (f64, f64) {
    let w = clamp_f64(width, MIN_WIDTH, MAX_WIDTH);
    match mode {
        WidthMode::Linear => (1.0, w),
        WidthMode::ConstantPower => {
            let theta = w * (PI * 0.25);
            (SQRT_2 * cos_f64(theta), SQRT_2 * sin_f64(theta))
        }
    }
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        return 0.0;
    }
    if db <= DB_FLOOR_VALUE {
        return 0.0;
    }
    pow10_f64(db * 0.05)
}

pub fn linear_to_db(linear: f64) -> f64 {
    let v = abs_f64(linear);
    if !v.is_finite() || v <= DB_FLOOR_LINEAR {
        return DB_FLOOR_VALUE;
    }
    20.0 * log10_f64(v)
}

fn is_valid_trim_db(db: f64) -> bool {
    db.is_finite() && db >= MIN_TRIM_DB && db <= MAX_TRIM_DB
}

fn sanitize_sample(x: f64) -> f64 {
    if !x.is_finite() {
        0.0
    } else {
        flush_denormal(x)
    }
}

fn flush_denormal(x: f64) -> f64 {
    if abs_f64(x) < DENORMAL_FLOOR { 0.0 } else { x }
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn min_f64(a: f64, b: f64) -> f64 {
    if a < b { a } else { b }
}

fn max_f64(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    min_f64(max_f64(x, lo), hi)
}

fn floor_f64(x: f64) -> f64 {
    let i = x as i64;
    let f = i as f64;
    if f > x { f - 1.0 } else { f }
}

fn round_f64(x: f64) -> f64 {
    floor_f64(x + 0.5)
}

fn sin_f64(x: f64) -> f64 {
    let k = round_f64(x / TWO_PI);
    let mut r = x - k * TWO_PI;
    if r > HALF_PI {
        r = PI - r;
    } else if r < -HALF_PI {
        r = -PI - r;
    }
    let r2 = r * r;
    let mut term = r;
    let mut sum = r;
    let mut n = 1;
    while n <= 9 {
        let denom = ((2 * n) * (2 * n + 1)) as f64;
        term = -term * r2 / denom;
        sum += term;
        n += 1;
    }
    sum
}

fn cos_f64(x: f64) -> f64 {
    sin_f64(x + HALF_PI)
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let bits = x.to_bits();
    let approx_bits = (bits >> 1) + 0x1ff8_0000_0000_0000_u64;
    let mut g = f64::from_bits(approx_bits);
    let mut iter = 0;
    while iter < 8 {
        g = 0.5 * (g + x / g);
        iter += 1;
    }
    g
}

fn exp_f64(x: f64) -> f64 {
    if x <= -700.0 {
        return 0.0;
    }
    if x >= 700.0 {
        return f64::MAX;
    }
    let k_f = round_f64(x / LN_2);
    let k = k_f as i32;
    let r = x - k_f * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 18 {
        term = term * r / (n as f64);
        sum += term;
        n += 1;
    }
    let pow2_bits = ((k + 1023) as u64) << 52;
    sum * f64::from_bits(pow2_bits)
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return f64::NEG_INFINITY;
    }
    let bits = x.to_bits();
    let exp_biased = ((bits >> 52) & 0x7ff) as i32;
    let exp = exp_biased - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff_u64) | (1023_u64 << 52);
    let m = f64::from_bits(mant_bits);
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut term = t;
    let mut sum = t;
    let mut k = 1;
    while k <= 16 {
        term *= t2;
        sum += term / ((2 * k + 1) as f64);
        k += 1;
    }
    2.0 * sum + (exp as f64) * LN_2
}

fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
}

fn log10_f64(x: f64) -> f64 {
    ln_f64(x) / LN_10
}

#[cfg(test)]
mod tests;
