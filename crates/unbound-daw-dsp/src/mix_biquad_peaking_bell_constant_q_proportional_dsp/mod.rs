#![cfg_attr(not(test), no_std)]

use core::fmt;

const PI: f64 = core::f64::consts::PI;
const TWO_PI: f64 = 2.0 * core::f64::consts::PI;
const HALF_PI: f64 = core::f64::consts::FRAC_PI_2;
const QUARTER_PI: f64 = core::f64::consts::FRAC_PI_4;
const FRAC_PI_6: f64 = core::f64::consts::FRAC_PI_6;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const SQRT_2: f64 = core::f64::consts::SQRT_2;
const SQRT_HALF: f64 = core::f64::consts::FRAC_1_SQRT_2;
const SQRT_3: f64 = 1.7320508075688772;
const TAN_PI_12: f64 = 0.2679491924311227;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 768_000.0;
const MIN_CENTER_FREQ_HZ: f64 = 5.0;
const MIN_Q_LIMIT: f64 = 0.05;
const MAX_Q_LIMIT: f64 = 100.0;
const MIN_GAIN_DB: f64 = -48.0;
const MAX_GAIN_DB: f64 = 48.0;
const MIN_BANDWIDTH_OCTAVES: f64 = 0.01;
const MAX_BANDWIDTH_OCTAVES: f64 = 10.0;
const MIN_REF_GAIN_DB: f64 = 0.5;
const MAX_REF_GAIN_DB: f64 = 48.0;
const MAX_CURVE_STRENGTH: f64 = 16.0;
const MAX_SMOOTHING_MS: f64 = 5_000.0;
const DENORMAL_THRESHOLD: f64 = 1.0e-24;
const SMOOTH_SETTLE_EPS: f64 = 1.0e-9;
const MAGNITUDE_FLOOR: f64 = 1.0e-12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeakingEqError {
    InvalidSampleRate,
    InvalidFrequency,
    InvalidQ,
    InvalidGainDb,
    InvalidBandwidthOctaves,
    InvalidProportionalConfig,
    InvalidSmoothingMs,
    InvalidBlockSize,
    UnstableCoefficients,
    NonFiniteSample,
}

impl fmt::Display for PeakingEqError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且处于有效范围内",
            Self::InvalidFrequency => "中心频率必须为有限正数且小于奈奎斯特频率",
            Self::InvalidQ => "品质因数必须为有限正数且处于有效范围内",
            Self::InvalidGainDb => "增益值必须为有限数值且处于有效范围内",
            Self::InvalidBandwidthOctaves => "倍频程带宽必须为有限正数且处于有效范围内",
            Self::InvalidProportionalConfig => "比例品质因数参数无效或超出允许范围",
            Self::InvalidSmoothingMs => "平滑时间常数必须为有限非负数且不超过上限",
            Self::InvalidBlockSize => "输入与输出音频块长度不一致",
            Self::UnstableCoefficients => "双二阶滤波器系数不稳定或包含非有限数值",
            Self::NonFiniteSample => "输入音频采样包含非有限数值",
        };
        f.write_str(message)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PeakingEqMode {
    #[default]
    ConstantQ,
    ProportionalQ,
    AsymmetricProportionalQ,
}

impl PeakingEqMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ConstantQ => "恒定品质因数",
            Self::ProportionalQ => "比例品质因数",
            Self::AsymmetricProportionalQ => "非对称比例品质因数",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProportionalCurveParams {
    pub reference_gain_db: f64,
    pub boost_strength: f64,
    pub cut_strength: f64,
    pub min_q: f64,
    pub max_q: f64,
}

impl Default for ProportionalCurveParams {
    fn default() -> Self {
        Self {
            reference_gain_db: 12.0,
            boost_strength: 1.5,
            cut_strength: 2.0,
            min_q: 0.1,
            max_q: 24.0,
        }
    }
}

impl ProportionalCurveParams {
    pub fn new(
        reference_gain_db: f64,
        boost_strength: f64,
        cut_strength: f64,
        min_q: f64,
        max_q: f64,
    ) -> Result<Self, PeakingEqError> {
        let cfg = Self {
            reference_gain_db,
            boost_strength,
            cut_strength,
            min_q,
            max_q,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), PeakingEqError> {
        if !self.reference_gain_db.is_finite()
            || self.reference_gain_db < MIN_REF_GAIN_DB
            || self.reference_gain_db > MAX_REF_GAIN_DB
        {
            return Err(PeakingEqError::InvalidProportionalConfig);
        }
        if !self.boost_strength.is_finite()
            || self.boost_strength < 0.0
            || self.boost_strength > MAX_CURVE_STRENGTH
        {
            return Err(PeakingEqError::InvalidProportionalConfig);
        }
        if !self.cut_strength.is_finite()
            || self.cut_strength < 0.0
            || self.cut_strength > MAX_CURVE_STRENGTH
        {
            return Err(PeakingEqError::InvalidProportionalConfig);
        }
        if !self.min_q.is_finite()
            || !self.max_q.is_finite()
            || self.min_q < MIN_Q_LIMIT
            || self.max_q > MAX_Q_LIMIT
            || self.min_q > self.max_q
        {
            return Err(PeakingEqError::InvalidProportionalConfig);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PeakingBellParams {
    pub mode: PeakingEqMode,
    pub center_freq_hz: f64,
    pub gain_db: f64,
    pub base_q: f64,
    pub proportional: ProportionalCurveParams,
    pub smoothing_ms: f64,
    pub bypass: bool,
}

impl Default for PeakingBellParams {
    fn default() -> Self {
        Self {
            mode: PeakingEqMode::ConstantQ,
            center_freq_hz: 1_000.0,
            gain_db: 0.0,
            base_q: SQRT_HALF,
            proportional: ProportionalCurveParams::default(),
            smoothing_ms: 8.0,
            bypass: false,
        }
    }
}

impl PeakingBellParams {
    pub fn validate(&self, sample_rate_hz: f64) -> Result<(), PeakingEqError> {
        validate_sample_rate(sample_rate_hz)?;
        let nyquist = 0.5 * sample_rate_hz;
        if !self.center_freq_hz.is_finite()
            || self.center_freq_hz < MIN_CENTER_FREQ_HZ
            || self.center_freq_hz >= nyquist * 0.999
        {
            return Err(PeakingEqError::InvalidFrequency);
        }
        if !self.gain_db.is_finite() || self.gain_db < MIN_GAIN_DB || self.gain_db > MAX_GAIN_DB {
            return Err(PeakingEqError::InvalidGainDb);
        }
        if !self.base_q.is_finite() || self.base_q < MIN_Q_LIMIT || self.base_q > MAX_Q_LIMIT {
            return Err(PeakingEqError::InvalidQ);
        }
        self.proportional.validate()?;
        if !self.smoothing_ms.is_finite()
            || self.smoothing_ms < 0.0
            || self.smoothing_ms > MAX_SMOOTHING_MS
        {
            return Err(PeakingEqError::InvalidSmoothingMs);
        }
        Ok(())
    }

    pub fn with_bandwidth_octaves(mut self, octaves: f64) -> Result<Self, PeakingEqError> {
        self.base_q = bandwidth_octaves_to_q(octaves)?;
        Ok(self)
    }

    pub fn effective_q(&self) -> Result<f64, PeakingEqError> {
        compute_effective_q(self.mode, self.base_q, self.gain_db, &self.proportional)
    }

    pub fn effective_bandwidth_octaves(&self) -> Result<f64, PeakingEqError> {
        q_to_bandwidth_octaves(self.effective_q()?)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadCoeffs {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl Default for BiquadCoeffs {
    fn default() -> Self {
        Self::identity()
    }
}

impl BiquadCoeffs {
    pub fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    pub fn is_finite(&self) -> bool {
        self.b0.is_finite()
            && self.b1.is_finite()
            && self.b2.is_finite()
            && self.a1.is_finite()
            && self.a2.is_finite()
    }

    pub fn is_stable(&self) -> bool {
        if !self.is_finite() {
            return false;
        }
        self.a2.abs() < 1.0 && self.a1.abs() < 1.0 + self.a2
    }

    pub fn magnitude_response_at(&self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        let omega = TWO_PI * freq_hz / sample_rate_hz;
        let (s1, c1) = sin_cos_core(omega);
        let (s2, c2) = sin_cos_core(2.0 * omega);

        let num_re = self.b0 + self.b1 * c1 + self.b2 * c2;
        let num_im = -(self.b1 * s1 + self.b2 * s2);
        let den_re = 1.0 + self.a1 * c1 + self.a2 * c2;
        let den_im = -(self.a1 * s1 + self.a2 * s2);

        let num_mag_sq = num_re * num_re + num_im * num_im;
        let den_mag_sq = den_re * den_re + den_im * den_im;
        if den_mag_sq <= 1.0e-30 {
            return 0.0;
        }
        sqrt_core(num_mag_sq / den_mag_sq)
    }

    pub fn magnitude_db_at(&self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        let mag = self.magnitude_response_at(freq_hz, sample_rate_hz);
        let clamped = if mag < MAGNITUDE_FLOOR {
            MAGNITUDE_FLOOR
        } else {
            mag
        };
        20.0 * log10_core(clamped)
    }

    pub fn phase_rad_at(&self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        let omega = TWO_PI * freq_hz / sample_rate_hz;
        let (s1, c1) = sin_cos_core(omega);
        let (s2, c2) = sin_cos_core(2.0 * omega);

        let num_re = self.b0 + self.b1 * c1 + self.b2 * c2;
        let num_im = -(self.b1 * s1 + self.b2 * s2);
        let den_re = 1.0 + self.a1 * c1 + self.a2 * c2;
        let den_im = -(self.a1 * s1 + self.a2 * s2);

        let den_mag_sq = den_re * den_re + den_im * den_im;
        if den_mag_sq <= 1.0e-30 {
            return 0.0;
        }
        let re = (num_re * den_re + num_im * den_im) / den_mag_sq;
        let im = (num_im * den_re - num_re * den_im) / den_mag_sq;
        atan2_core(im, re)
    }

    pub fn design(params: &PeakingBellParams, sample_rate_hz: f64) -> Result<Self, PeakingEqError> {
        design_peaking_bell(params, sample_rate_hz)
    }

    fn max_abs_diff(&self, other: &Self) -> f64 {
        let d0 = (self.b0 - other.b0).abs();
        let d1 = (self.b1 - other.b1).abs();
        let d2 = (self.b2 - other.b2).abs();
        let d3 = (self.a1 - other.a1).abs();
        let d4 = (self.a2 - other.a2).abs();
        d0.max(d1).max(d2).max(d3).max(d4)
    }

    fn lerp_step(&self, target: &Self, coeff: f64) -> Self {
        Self {
            b0: self.b0 + coeff * (target.b0 - self.b0),
            b1: self.b1 + coeff * (target.b1 - self.b1),
            b2: self.b2 + coeff * (target.b2 - self.b2),
            a1: self.a1 + coeff * (target.a1 - self.a1),
            a2: self.a2 + coeff * (target.a2 - self.a2),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BiquadDf2tState {
    z1: f64,
    z2: f64,
}

impl BiquadDf2tState {
    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    pub fn process_sample(&mut self, input: f64, coeffs: &BiquadCoeffs) -> f64 {
        let y = coeffs.b0 * input + self.z1;
        let next_z1 = coeffs.b1 * input - coeffs.a1 * y + self.z2;
        let next_z2 = coeffs.b2 * input - coeffs.a2 * y;

        self.z1 = flush_denormal(next_z1);
        self.z2 = flush_denormal(next_z2);
        flush_denormal(y)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PeakingBellTelemetry {
    pub effective_q: f64,
    pub bandwidth_octaves: f64,
    pub peak_magnitude_db: f64,
    pub dc_magnitude_db: f64,
    pub nyquist_magnitude_db: f64,
    pub is_stable: bool,
    pub is_smoothing: bool,
    pub bypassed: bool,
    pub peak_output_abs: f64,
    pub non_finite_error_count: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PeakingBellProcessor {
    sample_rate_hz: f64,
    params: PeakingBellParams,
    current_coeffs: BiquadCoeffs,
    target_coeffs: BiquadCoeffs,
    smoothing_coeff: f64,
    state: BiquadDf2tState,
    peak_output_abs: f64,
    non_finite_error_count: u64,
}

impl PeakingBellProcessor {
    pub fn new(sample_rate_hz: f64, params: PeakingBellParams) -> Result<Self, PeakingEqError> {
        let target_coeffs = design_peaking_bell(&params, sample_rate_hz)?;
        let smoothing_coeff = compute_smoothing_coeff(params.smoothing_ms, sample_rate_hz);
        Ok(Self {
            sample_rate_hz,
            params,
            current_coeffs: target_coeffs,
            target_coeffs,
            smoothing_coeff,
            state: BiquadDf2tState::default(),
            peak_output_abs: 0.0,
            non_finite_error_count: 0,
        })
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn params(&self) -> PeakingBellParams {
        self.params
    }

    pub fn current_coeffs(&self) -> BiquadCoeffs {
        self.current_coeffs
    }

    pub fn target_coeffs(&self) -> BiquadCoeffs {
        self.target_coeffs
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f64) -> Result<(), PeakingEqError> {
        let next_target = design_peaking_bell(&self.params, sample_rate_hz)?;
        self.sample_rate_hz = sample_rate_hz;
        self.target_coeffs = next_target;
        self.smoothing_coeff = compute_smoothing_coeff(self.params.smoothing_ms, sample_rate_hz);
        if self.smoothing_coeff >= 1.0 {
            self.current_coeffs = next_target;
        }
        Ok(())
    }

    pub fn set_params(&mut self, params: PeakingBellParams) -> Result<(), PeakingEqError> {
        let next_target = design_peaking_bell(&params, self.sample_rate_hz)?;
        let next_smooth = compute_smoothing_coeff(params.smoothing_ms, self.sample_rate_hz);
        self.params = params;
        self.target_coeffs = next_target;
        self.smoothing_coeff = next_smooth;
        if next_smooth >= 1.0 {
            self.current_coeffs = next_target;
        }
        Ok(())
    }

    pub fn snap_to_target(&mut self) {
        self.current_coeffs = self.target_coeffs;
    }

    pub fn reset(&mut self) {
        self.state.reset();
        self.peak_output_abs = 0.0;
    }

    pub fn is_smoothing(&self) -> bool {
        self.current_coeffs.max_abs_diff(&self.target_coeffs) > SMOOTH_SETTLE_EPS
    }

    pub fn process_sample(&mut self, input: f64) -> Result<f64, PeakingEqError> {
        if !input.is_finite() {
            self.non_finite_error_count = self.non_finite_error_count.saturating_add(1);
            return Err(PeakingEqError::NonFiniteSample);
        }

        if self.params.bypass {
            let abs_in = input.abs();
            if abs_in > self.peak_output_abs {
                self.peak_output_abs = abs_in;
            }
            return Ok(input);
        }

        if self.is_smoothing() {
            let next = self
                .current_coeffs
                .lerp_step(&self.target_coeffs, self.smoothing_coeff);
            if next.is_stable() {
                self.current_coeffs = next;
            } else {
                self.current_coeffs = self.target_coeffs;
            }
            if !self.is_smoothing() {
                self.current_coeffs = self.target_coeffs;
            }
        }

        let y = self.state.process_sample(input, &self.current_coeffs);
        if !y.is_finite() {
            self.state.reset();
            self.non_finite_error_count = self.non_finite_error_count.saturating_add(1);
            return Err(PeakingEqError::UnstableCoefficients);
        }

        let abs_y = y.abs();
        if abs_y > self.peak_output_abs {
            self.peak_output_abs = abs_y;
        }
        Ok(y)
    }

    pub fn process_sample_f32(&mut self, input: f32) -> Result<f32, PeakingEqError> {
        let out = self.process_sample(input as f64)?;
        Ok(out as f32)
    }

    pub fn process_block(
        &mut self,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<(), PeakingEqError> {
        if input.len() != output.len() {
            return Err(PeakingEqError::InvalidBlockSize);
        }
        for (in_sample, out_sample) in input.iter().zip(output.iter_mut()) {
            *out_sample = self.process_sample(*in_sample)?;
        }
        Ok(())
    }

    pub fn process_in_place(&mut self, buffer: &mut [f64]) -> Result<(), PeakingEqError> {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample)?;
        }
        Ok(())
    }

    pub fn telemetry(&self) -> PeakingBellTelemetry {
        let effective_q = self.params.effective_q().unwrap_or(self.params.base_q);
        let bandwidth_octaves = q_to_bandwidth_octaves(effective_q).unwrap_or(0.0);
        let peak_magnitude_db = self
            .current_coeffs
            .magnitude_db_at(self.params.center_freq_hz, self.sample_rate_hz);
        let dc_magnitude_db = self
            .current_coeffs
            .magnitude_db_at(0.0, self.sample_rate_hz);
        let nyquist_magnitude_db = self
            .current_coeffs
            .magnitude_db_at(0.5 * self.sample_rate_hz, self.sample_rate_hz);
        PeakingBellTelemetry {
            effective_q,
            bandwidth_octaves,
            peak_magnitude_db,
            dc_magnitude_db,
            nyquist_magnitude_db,
            is_stable: self.current_coeffs.is_stable() && self.target_coeffs.is_stable(),
            is_smoothing: self.is_smoothing(),
            bypassed: self.params.bypass,
            peak_output_abs: self.peak_output_abs,
            non_finite_error_count: self.non_finite_error_count,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoPeakingBellProcessor {
    left: PeakingBellProcessor,
    right: PeakingBellProcessor,
}

impl StereoPeakingBellProcessor {
    pub fn new(sample_rate_hz: f64, params: PeakingBellParams) -> Result<Self, PeakingEqError> {
        let left = PeakingBellProcessor::new(sample_rate_hz, params)?;
        let right = PeakingBellProcessor::new(sample_rate_hz, params)?;
        Ok(Self { left, right })
    }

    pub fn set_params(&mut self, params: PeakingBellParams) -> Result<(), PeakingEqError> {
        let _ = design_peaking_bell(&params, self.left.sample_rate_hz())?;
        self.left.set_params(params)?;
        self.right.set_params(params)?;
        Ok(())
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f64) -> Result<(), PeakingEqError> {
        let _ = design_peaking_bell(&self.left.params(), sample_rate_hz)?;
        self.left.set_sample_rate(sample_rate_hz)?;
        self.right.set_sample_rate(sample_rate_hz)?;
        Ok(())
    }

    pub fn snap_to_target(&mut self) {
        self.left.snap_to_target();
        self.right.snap_to_target();
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn process_frame(&mut self, left: f64, right: f64) -> Result<(f64, f64), PeakingEqError> {
        let out_l = self.left.process_sample(left)?;
        let out_r = self.right.process_sample(right)?;
        Ok((out_l, out_r))
    }

    pub fn process_block(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), PeakingEqError> {
        if left.len() != right.len() {
            return Err(PeakingEqError::InvalidBlockSize);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_frame(*l, *r)?;
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    pub fn telemetry(&self) -> PeakingBellTelemetry {
        let mut tel = self.left.telemetry();
        let right_tel = self.right.telemetry();
        if right_tel.peak_output_abs > tel.peak_output_abs {
            tel.peak_output_abs = right_tel.peak_output_abs;
        }
        tel.non_finite_error_count = tel
            .non_finite_error_count
            .saturating_add(right_tel.non_finite_error_count);
        tel.is_stable = tel.is_stable && right_tel.is_stable;
        tel.is_smoothing = tel.is_smoothing || right_tel.is_smoothing;
        tel
    }
}

pub fn validate_sample_rate(sample_rate_hz: f64) -> Result<(), PeakingEqError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(PeakingEqError::InvalidSampleRate);
    }
    Ok(())
}

pub fn q_to_bandwidth_octaves(q: f64) -> Result<f64, PeakingEqError> {
    if !q.is_finite() || q < MIN_Q_LIMIT || q > MAX_Q_LIMIT {
        return Err(PeakingEqError::InvalidQ);
    }
    let ratio = 1.0 / (2.0 * q);
    let octaves = (2.0 / LN_2) * asinh_core(ratio);
    Ok(octaves)
}

pub fn bandwidth_octaves_to_q(octaves: f64) -> Result<f64, PeakingEqError> {
    if !octaves.is_finite() || octaves < MIN_BANDWIDTH_OCTAVES || octaves > MAX_BANDWIDTH_OCTAVES {
        return Err(PeakingEqError::InvalidBandwidthOctaves);
    }
    let half_bw_ln2 = 0.5 * LN_2 * octaves;
    let s = sinh_core(half_bw_ln2);
    if !s.is_finite() || s <= 1.0e-12 {
        return Err(PeakingEqError::InvalidBandwidthOctaves);
    }
    let q = 0.5 / s;
    if !q.is_finite() || q < MIN_Q_LIMIT || q > MAX_Q_LIMIT {
        return Err(PeakingEqError::InvalidQ);
    }
    Ok(q)
}

pub fn compute_effective_q(
    mode: PeakingEqMode,
    base_q: f64,
    gain_db: f64,
    curve: &ProportionalCurveParams,
) -> Result<f64, PeakingEqError> {
    if !base_q.is_finite() || base_q < MIN_Q_LIMIT || base_q > MAX_Q_LIMIT {
        return Err(PeakingEqError::InvalidQ);
    }
    if !gain_db.is_finite() || gain_db < MIN_GAIN_DB || gain_db > MAX_GAIN_DB {
        return Err(PeakingEqError::InvalidGainDb);
    }
    curve.validate()?;

    let q_raw = match mode {
        PeakingEqMode::ConstantQ => base_q,
        PeakingEqMode::ProportionalQ => {
            let norm = gain_db.abs() / curve.reference_gain_db;
            base_q * (1.0 + curve.boost_strength * norm)
        }
        PeakingEqMode::AsymmetricProportionalQ => {
            let norm = gain_db.abs() / curve.reference_gain_db;
            let strength = if gain_db >= 0.0 {
                curve.boost_strength
            } else {
                curve.cut_strength
            };
            base_q * (1.0 + strength * norm)
        }
    };

    let q_clamped = if mode == PeakingEqMode::ConstantQ {
        q_raw.clamp(MIN_Q_LIMIT, MAX_Q_LIMIT)
    } else {
        q_raw.clamp(curve.min_q, curve.max_q)
    };
    Ok(q_clamped)
}

pub fn compare_constant_vs_proportional_q(
    base_q: f64,
    gain_db: f64,
    curve: &ProportionalCurveParams,
) -> Result<(f64, f64), PeakingEqError> {
    let q_const = compute_effective_q(PeakingEqMode::ConstantQ, base_q, gain_db, curve)?;
    let q_prop = compute_effective_q(PeakingEqMode::ProportionalQ, base_q, gain_db, curve)?;
    Ok((q_const, q_prop))
}

pub fn design_peaking_bell(
    params: &PeakingBellParams,
    sample_rate_hz: f64,
) -> Result<BiquadCoeffs, PeakingEqError> {
    params.validate(sample_rate_hz)?;

    if params.gain_db.abs() <= 1.0e-12 {
        return Ok(BiquadCoeffs::identity());
    }

    let q_eff = params.effective_q()?;
    let a = pow10_core(params.gain_db / 40.0);
    let omega = TWO_PI * params.center_freq_hz / sample_rate_hz;
    let (sin_w, cos_w) = sin_cos_core(omega);
    let alpha = sin_w / (2.0 * q_eff);

    let b0_raw = 1.0 + alpha * a;
    let b1_raw = -2.0 * cos_w;
    let b2_raw = 1.0 - alpha * a;
    let a0_raw = 1.0 + alpha / a;
    let a1_raw = -2.0 * cos_w;
    let a2_raw = 1.0 - alpha / a;

    if !a0_raw.is_finite() || a0_raw.abs() <= 1.0e-18 {
        return Err(PeakingEqError::UnstableCoefficients);
    }

    let inv_a0 = 1.0 / a0_raw;
    let coeffs = BiquadCoeffs {
        b0: b0_raw * inv_a0,
        b1: b1_raw * inv_a0,
        b2: b2_raw * inv_a0,
        a1: a1_raw * inv_a0,
        a2: a2_raw * inv_a0,
    };

    if !coeffs.is_stable() {
        return Err(PeakingEqError::UnstableCoefficients);
    }
    Ok(coeffs)
}

fn compute_smoothing_coeff(smoothing_ms: f64, sample_rate_hz: f64) -> f64 {
    if smoothing_ms <= 0.0 {
        return 1.0;
    }
    let tau_samples = (smoothing_ms * 0.001) * sample_rate_hz;
    if tau_samples <= 1.0e-6 {
        return 1.0;
    }
    let coeff = 1.0 - exp_core(-1.0 / tau_samples);
    coeff.clamp(1.0e-6, 1.0)
}

fn flush_denormal(x: f64) -> f64 {
    if x.abs() < DENORMAL_THRESHOLD { 0.0 } else { x }
}

fn sqrt_core(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if !x.is_finite() {
        return x;
    }
    let mut m = x;
    let mut scale = 1.0;
    while m >= 4.0 {
        m *= 0.25;
        scale *= 2.0;
    }
    while m < 1.0 {
        m *= 4.0;
        scale *= 0.5;
    }
    let mut g = 0.5 * (m + 1.0);
    let mut i = 0;
    while i < 8 {
        g = 0.5 * (g + m / g);
        i += 1;
    }
    g * scale
}

fn floor_to_i64(x: f64) -> i64 {
    let i = x as i64;
    if (i as f64) > x { i - 1 } else { i }
}

fn round_to_i64(x: f64) -> i64 {
    if x >= 0.0 {
        (x + 0.5) as i64
    } else {
        (x - 0.5) as i64
    }
}

fn sin_cos_unit(t: f64) -> (f64, f64) {
    let t2 = t * t;
    let mut sin_sum = t;
    let mut sin_term = t;
    let mut cos_sum = 1.0;
    let mut cos_term = 1.0;
    let mut n = 1;
    while n <= 8 {
        let k1 = (2 * n - 1) as f64;
        let k2 = (2 * n) as f64;
        cos_term *= -t2 / (k1 * k2);
        cos_sum += cos_term;
        let k3 = (2 * n + 1) as f64;
        sin_term *= -t2 / (k2 * k3);
        sin_sum += sin_term;
        n += 1;
    }
    (sin_sum, cos_sum)
}

fn sin_cos_core(x: f64) -> (f64, f64) {
    let cycles = round_to_i64(x / TWO_PI) as f64;
    let mut r = x - cycles * TWO_PI;

    let mut sign_cos = 1.0;
    if r > HALF_PI {
        r = PI - r;
        sign_cos = -1.0;
    } else if r < -HALF_PI {
        r = -PI - r;
        sign_cos = -1.0;
    }

    let (s, c) = if r > QUARTER_PI {
        let (s0, c0) = sin_cos_unit(HALF_PI - r);
        (c0, s0)
    } else if r < -QUARTER_PI {
        let (s0, c0) = sin_cos_unit(HALF_PI + r);
        (-c0, s0)
    } else {
        sin_cos_unit(r)
    };

    (s, c * sign_cos)
}

fn ln_core(x: f64) -> f64 {
    if x <= 0.0 {
        return f64::NEG_INFINITY;
    }
    if !x.is_finite() {
        return x;
    }
    let mut m = x;
    let mut k = 0i64;
    while m > SQRT_2 {
        m *= 0.5;
        k += 1;
    }
    while m < SQRT_HALF {
        m *= 2.0;
        k -= 1;
    }
    let u = (m - 1.0) / (m + 1.0);
    let u2 = u * u;
    let mut power = u;
    let mut sum = u;
    let mut n = 1;
    while n <= 12 {
        power *= u2;
        sum += power / ((2 * n + 1) as f64);
        n += 1;
    }
    (k as f64) * LN_2 + 2.0 * sum
}

fn exp_core(x: f64) -> f64 {
    if x > 709.0 {
        return f64::INFINITY;
    }
    if x < -745.0 {
        return 0.0;
    }
    let k = floor_to_i64(x / LN_2 + 0.5);
    let r = x - (k as f64) * LN_2;

    let mut sum = 1.0;
    let mut term = 1.0;
    let mut n = 1;
    while n <= 20 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }

    let mut scale = 1.0;
    let mut exp_abs = if k >= 0 { k } else { -k };
    let mut base = 2.0;
    while exp_abs > 0 {
        if (exp_abs & 1) != 0 {
            scale *= base;
        }
        base *= base;
        exp_abs >>= 1;
    }

    if k >= 0 { sum * scale } else { sum / scale }
}

fn pow10_core(x: f64) -> f64 {
    exp_core(x * LN_10)
}

fn log10_core(x: f64) -> f64 {
    ln_core(x) / LN_10
}

fn sinh_core(x: f64) -> f64 {
    0.5 * (exp_core(x) - exp_core(-x))
}

fn asinh_core(x: f64) -> f64 {
    if x.abs() < 1.0e-8 {
        return x;
    }
    if x >= 0.0 {
        ln_core(x + sqrt_core(x * x + 1.0))
    } else {
        -ln_core(-x + sqrt_core(x * x + 1.0))
    }
}

fn atan_positive(u: f64) -> f64 {
    let mut x = u;
    let mut invert = false;
    if x > 1.0 {
        x = 1.0 / x;
        invert = true;
    }
    let mut shift = false;
    if x > TAN_PI_12 {
        x = (SQRT_3 * x - 1.0) / (SQRT_3 + x);
        shift = true;
    }
    let x2 = x * x;
    let mut power = x;
    let mut sum = x;
    let mut n = 1;
    while n <= 12 {
        power *= -x2;
        sum += power / ((2 * n + 1) as f64);
        n += 1;
    }
    let mut res = if shift { FRAC_PI_6 + sum } else { sum };
    if invert {
        res = HALF_PI - res;
    }
    res
}

fn atan2_core(y: f64, x: f64) -> f64 {
    if x > 0.0 {
        if y >= 0.0 {
            atan_positive(y / x)
        } else {
            -atan_positive(-y / x)
        }
    } else if x < 0.0 {
        if y >= 0.0 {
            PI - atan_positive(y / -x)
        } else {
            -PI + atan_positive(-y / -x)
        }
    } else if y > 0.0 {
        HALF_PI
    } else if y < 0.0 {
        -HALF_PI
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests;
