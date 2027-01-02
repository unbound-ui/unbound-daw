#![cfg_attr(not(test), no_std)]

use core::fmt;

const LN_10_OVER_20: f32 = 0.115_129_255;
const LN_2: f32 = 0.693_147_2;
const INV_LN_2: f32 = 1.442_695;
const TAU: f32 = 6.283_185_5;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_DRIVE_DB: f32 = -24.0;
const MAX_DRIVE_DB: f32 = 42.0;
const MIN_GRID_BIAS: f32 = -0.8;
const MAX_GRID_BIAS: f32 = 0.8;
const MIN_SAG_MS: f32 = 0.1;
const MAX_SAG_MS: f32 = 2_000.0;
const MIN_DC_BLOCK_HZ: f32 = 1.0;
const MAX_DC_BLOCK_HZ: f32 = 120.0;
const MIN_TONE_HZ: f32 = 400.0;
const MIN_OUTPUT_TRIM_DB: f32 = -36.0;
const MAX_OUTPUT_TRIM_DB: f32 = 24.0;
const HARD_CEILING: f32 = 4.0;
const BIAS_LIMIT: f32 = 0.95;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TriodeError {
    InvalidSampleRate,
    InvalidDrive,
    InvalidBias,
    InvalidAsymmetry,
    InvalidSagAmount,
    InvalidSagTiming,
    InvalidDcBlockFreq,
    InvalidToneFreq,
    InvalidMix,
    InvalidOutputTrim,
    InvalidFrameLength,
}

impl TriodeError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须是 8000 到 384000 Hz 之间的有限数值",
            Self::InvalidDrive => "激励增益必须是 -24 到 42 dB 之间的有限数值",
            Self::InvalidBias => "栅极偏置必须是 -0.8 到 0.8 之间的有限数值",
            Self::InvalidAsymmetry => "非对称系数必须是 0.0 到 1.0 之间的有限数值",
            Self::InvalidSagAmount => "动态下垂深度必须是 0.0 到 1.0 之间的有限数值",
            Self::InvalidSagTiming => "下垂起音与释放时间必须是 0.1 到 2000 ms 之间的有限数值",
            Self::InvalidDcBlockFreq => "直流隔直截止频率必须是 1.0 到 120.0 Hz 之间的有限数值",
            Self::InvalidToneFreq => "高频柔化截止频率必须处于有效范围内且低于奈奎斯特频率",
            Self::InvalidMix => "干湿比必须是 0.0 到 1.0 之间的有限数值",
            Self::InvalidOutputTrim => "输出修剪增益必须是 -36 到 24 dB 之间的有限数值",
            Self::InvalidFrameLength => "输入与输出缓冲区长度必须一致",
        }
    }
}

impl fmt::Display for TriodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TriodeModelKind {
    Ecc83Warm,
    Ecc82Open,
    SixSn7Fat,
    TriodePushed,
}

impl TriodeModelKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Ecc83Warm => "ECC83 温暖三极管",
            Self::Ecc82Open => "ECC82 通透三极管",
            Self::SixSn7Fat => "6SN7 丰厚三极管",
            Self::TriodePushed => "过驱三极管饱和",
        }
    }

    fn curve_profile(self) -> TriodeCurveProfile {
        match self {
            Self::Ecc83Warm => TriodeCurveProfile {
                pos_gain: 1.45,
                neg_gain: 0.92,
                grid_threshold: 0.22,
                grid_knee: 0.55,
                cutoff_softness: 0.72,
                plate_tilt: 0.18,
            },
            Self::Ecc82Open => TriodeCurveProfile {
                pos_gain: 1.18,
                neg_gain: 1.02,
                grid_threshold: 0.34,
                grid_knee: 0.35,
                cutoff_softness: 0.88,
                plate_tilt: 0.10,
            },
            Self::SixSn7Fat => TriodeCurveProfile {
                pos_gain: 1.62,
                neg_gain: 0.86,
                grid_threshold: 0.18,
                grid_knee: 0.65,
                cutoff_softness: 0.64,
                plate_tilt: 0.24,
            },
            Self::TriodePushed => TriodeCurveProfile {
                pos_gain: 2.05,
                neg_gain: 0.78,
                grid_threshold: 0.12,
                grid_knee: 0.82,
                cutoff_softness: 0.52,
                plate_tilt: 0.30,
            },
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct TriodeCurveProfile {
    pos_gain: f32,
    neg_gain: f32,
    grid_threshold: f32,
    grid_knee: f32,
    cutoff_softness: f32,
    plate_tilt: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OversamplingMode {
    Off,
    X2,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TriodeParams {
    pub sample_rate_hz: f32,
    pub model: TriodeModelKind,
    pub drive_db: f32,
    pub grid_bias: f32,
    pub asymmetry: f32,
    pub grid_sag_amount: f32,
    pub sag_attack_ms: f32,
    pub sag_release_ms: f32,
    pub b_plus_sag_depth: f32,
    pub dc_block_hz: f32,
    pub tone_hz: f32,
    pub mix: f32,
    pub output_trim_db: f32,
    pub oversampling: OversamplingMode,
    pub bypass: bool,
}

impl TriodeParams {
    pub fn default_for_sample_rate(sample_rate_hz: f32) -> Result<Self, TriodeError> {
        let max_tone = sample_rate_hz * 0.45;
        let tone_hz = min_f32(18_000.0, max_tone);
        let params = Self {
            sample_rate_hz,
            model: TriodeModelKind::Ecc83Warm,
            drive_db: 6.0,
            grid_bias: -0.08,
            asymmetry: 0.45,
            grid_sag_amount: 0.35,
            sag_attack_ms: 4.5,
            sag_release_ms: 140.0,
            b_plus_sag_depth: 0.22,
            dc_block_hz: 12.0,
            tone_hz,
            mix: 1.0,
            output_trim_db: 0.0,
            oversampling: OversamplingMode::X2,
            bypass: false,
        };
        params.validate()?;
        Ok(params)
    }

    pub fn from_model(sample_rate_hz: f32, model: TriodeModelKind) -> Result<Self, TriodeError> {
        let mut params = Self::default_for_sample_rate(sample_rate_hz)?;
        params.model = model;
        match model {
            TriodeModelKind::Ecc83Warm => {
                params.drive_db = 8.0;
                params.grid_bias = -0.10;
                params.asymmetry = 0.50;
                params.grid_sag_amount = 0.38;
            }
            TriodeModelKind::Ecc82Open => {
                params.drive_db = 3.0;
                params.grid_bias = -0.04;
                params.asymmetry = 0.25;
                params.grid_sag_amount = 0.18;
            }
            TriodeModelKind::SixSn7Fat => {
                params.drive_db = 10.0;
                params.grid_bias = -0.14;
                params.asymmetry = 0.62;
                params.grid_sag_amount = 0.48;
            }
            TriodeModelKind::TriodePushed => {
                params.drive_db = 18.0;
                params.grid_bias = -0.22;
                params.asymmetry = 0.78;
                params.grid_sag_amount = 0.65;
            }
        }
        params.validate()?;
        Ok(params)
    }

    pub fn validate(&self) -> Result<(), TriodeError> {
        if !in_range_finite(self.sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ) {
            return Err(TriodeError::InvalidSampleRate);
        }
        if !in_range_finite(self.drive_db, MIN_DRIVE_DB, MAX_DRIVE_DB) {
            return Err(TriodeError::InvalidDrive);
        }
        if !in_range_finite(self.grid_bias, MIN_GRID_BIAS, MAX_GRID_BIAS) {
            return Err(TriodeError::InvalidBias);
        }
        if !in_range_finite(self.asymmetry, 0.0, 1.0) {
            return Err(TriodeError::InvalidAsymmetry);
        }
        if !in_range_finite(self.grid_sag_amount, 0.0, 1.0) {
            return Err(TriodeError::InvalidSagAmount);
        }
        if !in_range_finite(self.sag_attack_ms, MIN_SAG_MS, MAX_SAG_MS)
            || !in_range_finite(self.sag_release_ms, MIN_SAG_MS, MAX_SAG_MS)
        {
            return Err(TriodeError::InvalidSagTiming);
        }
        if !in_range_finite(self.b_plus_sag_depth, 0.0, 1.0) {
            return Err(TriodeError::InvalidSagAmount);
        }
        if !in_range_finite(self.dc_block_hz, MIN_DC_BLOCK_HZ, MAX_DC_BLOCK_HZ) {
            return Err(TriodeError::InvalidDcBlockFreq);
        }
        let max_tone_hz = self.sample_rate_hz * 0.49;
        if !in_range_finite(self.tone_hz, MIN_TONE_HZ, max_tone_hz) {
            return Err(TriodeError::InvalidToneFreq);
        }
        if !in_range_finite(self.mix, 0.0, 1.0) {
            return Err(TriodeError::InvalidMix);
        }
        if !in_range_finite(self.output_trim_db, MIN_OUTPUT_TRIM_DB, MAX_OUTPUT_TRIM_DB) {
            return Err(TriodeError::InvalidOutputTrim);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TriodeTelemetry {
    pub last_output: f32,
    pub grid_sag_env: f32,
    pub b_plus_sag_env: f32,
    pub effective_bias: f32,
    pub dc_estimate: f32,
    pub peak_in: f32,
    pub peak_out: f32,
    pub processed_frames: u64,
    pub nan_sanitized_count: u64,
}

#[derive(Clone, Copy, Debug)]
struct CachedCoeffs {
    drive_lin: f32,
    output_trim_lin: f32,
    attack_coeff: f32,
    release_coeff: f32,
    b_plus_attack_coeff: f32,
    b_plus_release_coeff: f32,
    dc_alpha: f32,
    tone_alpha: f32,
    effective_rate_hz: f32,
}

impl CachedCoeffs {
    fn from_params(params: &TriodeParams) -> Self {
        let oversample_mul = match params.oversampling {
            OversamplingMode::Off => 1.0,
            OversamplingMode::X2 => 2.0,
        };
        let effective_rate_hz = params.sample_rate_hz * oversample_mul;
        let drive_lin = db_to_linear(params.drive_db);
        let output_trim_lin = db_to_linear(params.output_trim_db);
        let attack_coeff = one_pole_coeff(params.sag_attack_ms, effective_rate_hz);
        let release_coeff = one_pole_coeff(params.sag_release_ms, effective_rate_hz);
        let b_plus_attack_coeff = one_pole_coeff(params.sag_attack_ms * 2.5, effective_rate_hz);
        let b_plus_release_coeff = one_pole_coeff(params.sag_release_ms * 1.8, effective_rate_hz);
        let dc_alpha = hz_to_alpha(params.dc_block_hz, params.sample_rate_hz);
        let tone_alpha = hz_to_alpha(params.tone_hz, params.sample_rate_hz);
        Self {
            drive_lin,
            output_trim_lin,
            attack_coeff,
            release_coeff,
            b_plus_attack_coeff,
            b_plus_release_coeff,
            dc_alpha,
            tone_alpha,
            effective_rate_hz,
        }
    }
}

#[derive(Clone, Debug)]
pub struct TriodeGridBiasWaveshaper {
    params: TriodeParams,
    coeffs: CachedCoeffs,
    prev_input: f32,
    grid_sag_env: f32,
    b_plus_sag_env: f32,
    dc_state: f32,
    tone_state: f32,
    effective_bias: f32,
    last_output: f32,
    peak_in: f32,
    peak_out: f32,
    processed_frames: u64,
    nan_sanitized_count: u64,
}

impl TriodeGridBiasWaveshaper {
    pub fn new(params: TriodeParams) -> Result<Self, TriodeError> {
        params.validate()?;
        let coeffs = CachedCoeffs::from_params(&params);
        let bias = params.grid_bias;
        Ok(Self {
            params,
            coeffs,
            prev_input: 0.0,
            grid_sag_env: 0.0,
            b_plus_sag_env: 0.0,
            dc_state: 0.0,
            tone_state: 0.0,
            effective_bias: bias,
            last_output: 0.0,
            peak_in: 0.0,
            peak_out: 0.0,
            processed_frames: 0,
            nan_sanitized_count: 0,
        })
    }

    pub fn set_params(&mut self, params: TriodeParams) -> Result<(), TriodeError> {
        params.validate()?;
        self.coeffs = CachedCoeffs::from_params(&params);
        self.params = params;
        self.effective_bias = clamp_f32(
            params.grid_bias - params.grid_sag_amount * self.grid_sag_env,
            -BIAS_LIMIT,
            BIAS_LIMIT,
        );
        Ok(())
    }

    pub fn params(&self) -> &TriodeParams {
        &self.params
    }

    pub fn effective_sample_rate_hz(&self) -> f32 {
        self.coeffs.effective_rate_hz
    }

    pub fn reset(&mut self) {
        self.prev_input = 0.0;
        self.grid_sag_env = 0.0;
        self.b_plus_sag_env = 0.0;
        self.dc_state = 0.0;
        self.tone_state = 0.0;
        self.effective_bias = self.params.grid_bias;
        self.last_output = 0.0;
        self.peak_in = 0.0;
        self.peak_out = 0.0;
        self.processed_frames = 0;
        self.nan_sanitized_count = 0;
    }

    pub fn reset_peaks(&mut self) {
        self.peak_in = 0.0;
        self.peak_out = 0.0;
    }

    pub fn telemetry(&self) -> TriodeTelemetry {
        TriodeTelemetry {
            last_output: self.last_output,
            grid_sag_env: self.grid_sag_env,
            b_plus_sag_env: self.b_plus_sag_env,
            effective_bias: self.effective_bias,
            dc_estimate: self.dc_state,
            peak_in: self.peak_in,
            peak_out: self.peak_out,
            processed_frames: self.processed_frames,
            nan_sanitized_count: self.nan_sanitized_count,
        }
    }

    fn eval_core_sample(&mut self, sample: f32, external_sag: Option<(f32, f32)>) -> f32 {
        let profile = self.params.model.curve_profile();
        let driven = sample * self.coeffs.drive_lin;
        let (grid_env, b_plus_env) = if let Some((ext_grid, ext_bp)) = external_sag {
            self.grid_sag_env = clamp_f32(ext_grid, 0.0, 1.0);
            self.b_plus_sag_env = clamp_f32(ext_bp, 0.0, 1.0);
            (self.grid_sag_env, self.b_plus_sag_env)
        } else {
            let pre_grid = driven + self.params.grid_bias;
            let grid_current = max_f32(0.0, pre_grid - profile.grid_threshold);
            let grid_target = tanh_f32(grid_current * 1.4);
            let g_coeff = if grid_target > self.grid_sag_env {
                self.coeffs.attack_coeff
            } else {
                self.coeffs.release_coeff
            };
            self.grid_sag_env += g_coeff * (grid_target - self.grid_sag_env);

            let bp_target = tanh_f32(abs_f32(driven) * 0.65);
            let bp_coeff = if bp_target > self.b_plus_sag_env {
                self.coeffs.b_plus_attack_coeff
            } else {
                self.coeffs.b_plus_release_coeff
            };
            self.b_plus_sag_env += bp_coeff * (bp_target - self.b_plus_sag_env);
            (self.grid_sag_env, self.b_plus_sag_env)
        };

        let dyn_bias = clamp_f32(
            self.params.grid_bias - self.params.grid_sag_amount * 0.55 * grid_env,
            -BIAS_LIMIT,
            BIAS_LIMIT,
        );
        self.effective_bias = dyn_bias;

        let quiescent = triode_transfer(dyn_bias, self.params.asymmetry, profile);
        let v_g = driven + dyn_bias;
        let raw_plate = triode_transfer(v_g, self.params.asymmetry, profile) - quiescent;
        let sag_headroom = clamp_f32(
            1.0 - self.params.b_plus_sag_depth * 0.45 * b_plus_env,
            0.35,
            1.0,
        );
        let compressed = raw_plate * sag_headroom;
        tanh_f32(compressed * 1.05) * sag_headroom
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        self.process_sample_with_sag(input, None)
    }

    fn process_sample_with_sag(&mut self, input: f32, external_sag: Option<(f32, f32)>) -> f32 {
        let (clean_in, was_bad) = sanitize_f32(input);
        if was_bad {
            self.nan_sanitized_count = self.nan_sanitized_count.saturating_add(1);
        }
        let abs_in = abs_f32(clean_in);
        if abs_in > self.peak_in {
            self.peak_in = abs_in;
        }
        self.processed_frames = self.processed_frames.saturating_add(1);

        if self.params.bypass {
            self.prev_input = clean_in;
            self.last_output = clean_in;
            if abs_in > self.peak_out {
                self.peak_out = abs_in;
            }
            return clean_in;
        }

        let shaped = match self.params.oversampling {
            OversamplingMode::Off => self.eval_core_sample(clean_in, external_sag),
            OversamplingMode::X2 => {
                let mid = 0.5 * (self.prev_input + clean_in);
                let y0 = self.eval_core_sample(mid, external_sag);
                let y1 = self.eval_core_sample(clean_in, external_sag);
                0.5 * (y0 + y1)
            }
        };
        self.prev_input = clean_in;

        self.dc_state += self.coeffs.dc_alpha * (shaped - self.dc_state);
        let dc_blocked = shaped - self.dc_state;

        self.tone_state += self.coeffs.tone_alpha * (dc_blocked - self.tone_state);
        let wet = self.tone_state * self.coeffs.output_trim_lin;

        let blended = clean_in * (1.0 - self.params.mix) + wet * self.params.mix;
        let (clean_out, out_bad) = sanitize_f32(blended);
        if out_bad {
            self.nan_sanitized_count = self.nan_sanitized_count.saturating_add(1);
        }
        let clamped_out = clamp_f32(clean_out, -HARD_CEILING, HARD_CEILING);
        let abs_out = abs_f32(clamped_out);
        if abs_out > self.peak_out {
            self.peak_out = abs_out;
        }
        self.last_output = clamped_out;
        clamped_out
    }

    pub fn process_block(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<usize, TriodeError> {
        if input.len() != output.len() {
            return Err(TriodeError::InvalidFrameLength);
        }
        for (src, dst) in input.iter().zip(output.iter_mut()) {
            *dst = self.process_sample(*src);
        }
        Ok(output.len())
    }

    pub fn process_block_in_place(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }
}

#[derive(Clone, Debug)]
pub struct StereoTriodeGridBiasWaveshaper {
    left: TriodeGridBiasWaveshaper,
    right: TriodeGridBiasWaveshaper,
    link_sag: bool,
    linked_grid_env: f32,
    linked_b_plus_env: f32,
}

impl StereoTriodeGridBiasWaveshaper {
    pub fn new(params: TriodeParams, link_sag: bool) -> Result<Self, TriodeError> {
        let left = TriodeGridBiasWaveshaper::new(params)?;
        let right = TriodeGridBiasWaveshaper::new(params)?;
        Ok(Self {
            left,
            right,
            link_sag,
            linked_grid_env: 0.0,
            linked_b_plus_env: 0.0,
        })
    }

    pub fn set_params(&mut self, params: TriodeParams) -> Result<(), TriodeError> {
        params.validate()?;
        self.left.set_params(params)?;
        self.right.set_params(params)?;
        Ok(())
    }

    pub fn set_link_sag(&mut self, link_sag: bool) {
        self.link_sag = link_sag;
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        self.linked_grid_env = 0.0;
        self.linked_b_plus_env = 0.0;
    }

    pub fn telemetry(&self) -> (TriodeTelemetry, TriodeTelemetry) {
        (self.left.telemetry(), self.right.telemetry())
    }

    pub fn process_frame(&mut self, left_in: f32, right_in: f32) -> (f32, f32) {
        if !self.link_sag {
            return (
                self.left.process_sample(left_in),
                self.right.process_sample(right_in),
            );
        }

        let (cl, _) = sanitize_f32(left_in);
        let (cr, _) = sanitize_f32(right_in);
        let profile = self.left.params.model.curve_profile();
        let driven_l = cl * self.left.coeffs.drive_lin;
        let driven_r = cr * self.right.coeffs.drive_lin;
        let peak_driven = max_f32(abs_f32(driven_l), abs_f32(driven_r));
        let max_grid_in = max_f32(driven_l, driven_r) + self.left.params.grid_bias;
        let grid_current = max_f32(0.0, max_grid_in - profile.grid_threshold);
        let grid_target = tanh_f32(grid_current * 1.4);
        let g_coeff = if grid_target > self.linked_grid_env {
            self.left.coeffs.attack_coeff
        } else {
            self.left.coeffs.release_coeff
        };
        self.linked_grid_env += g_coeff * (grid_target - self.linked_grid_env);

        let bp_target = tanh_f32(peak_driven * 0.65);
        let bp_coeff = if bp_target > self.linked_b_plus_env {
            self.left.coeffs.b_plus_attack_coeff
        } else {
            self.left.coeffs.b_plus_release_coeff
        };
        self.linked_b_plus_env += bp_coeff * (bp_target - self.linked_b_plus_env);

        let shared = Some((self.linked_grid_env, self.linked_b_plus_env));
        let out_l = self.left.process_sample_with_sag(left_in, shared);
        let out_r = self.right.process_sample_with_sag(right_in, shared);
        (out_l, out_r)
    }

    pub fn process_stereo_blocks(
        &mut self,
        left_in: &[f32],
        right_in: &[f32],
        left_out: &mut [f32],
        right_out: &mut [f32],
    ) -> Result<usize, TriodeError> {
        let len = left_in.len();
        if right_in.len() != len || left_out.len() != len || right_out.len() != len {
            return Err(TriodeError::InvalidFrameLength);
        }
        for i in 0..len {
            let (ol, or) = self.process_frame(left_in[i], right_in[i]);
            left_out[i] = ol;
            right_out[i] = or;
        }
        Ok(len)
    }
}

fn triode_transfer(v_g: f32, asymmetry: f32, profile: TriodeCurveProfile) -> f32 {
    let asym = clamp_f32(asymmetry, 0.0, 1.0);
    if v_g >= 0.0 {
        let drive = v_g * (profile.pos_gain + asym * 0.55);
        let grid_excess = max_f32(0.0, v_g - profile.grid_threshold);
        let grid_clamp = 1.0 / (1.0 + grid_excess * (1.2 + profile.grid_knee * 1.4));
        let base = tanh_f32(drive);
        base * (0.72 + 0.28 * grid_clamp) + profile.plate_tilt * asym * base * base
    } else {
        let drive = v_g * (profile.neg_gain - asym * 0.22);
        let softness = profile.cutoff_softness;
        let scaled = drive * (0.85 + 0.25 * softness);
        tanh_f32(scaled) * (0.88 + 0.12 * softness)
    }
}

fn in_range_finite(value: f32, lo: f32, hi: f32) -> bool {
    value.is_finite() && value >= lo && value <= hi
}

fn sanitize_f32(x: f32) -> (f32, bool) {
    if x.is_finite() {
        (x, false)
    } else {
        (0.0, true)
    }
}

fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

fn max_f32(a: f32, b: f32) -> f32 {
    if a >= b { a } else { b }
}

fn min_f32(a: f32, b: f32) -> f32 {
    if a <= b { a } else { b }
}

fn clamp_f32(x: f32, lo: f32, hi: f32) -> f32 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

fn exp_f32(x: f32) -> f32 {
    if x <= -20.0 {
        return 0.0;
    }
    if x >= 20.0 {
        return 485_165_195.0;
    }
    let k_float = x * INV_LN_2;
    let k = if k_float >= 0.0 {
        (k_float + 0.5) as i32
    } else {
        (k_float - 0.5) as i32
    };
    let r = x - (k as f32) * LN_2;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r3 * r;
    let r5 = r4 * r;
    let poly = 1.0 + r + 0.5 * r2 + (1.0 / 6.0) * r3 + (1.0 / 24.0) * r4 + (1.0 / 120.0) * r5;
    let bits = ((k + 127) as u32) << 23;
    let pow2 = f32::from_bits(bits);
    poly * pow2
}

fn tanh_f32(x: f32) -> f32 {
    if x >= 9.0 {
        return 1.0;
    }
    if x <= -9.0 {
        return -1.0;
    }
    let e2x = exp_f32(2.0 * x);
    (e2x - 1.0) / (e2x + 1.0)
}

fn db_to_linear(db: f32) -> f32 {
    exp_f32(db * LN_10_OVER_20)
}

fn one_pole_coeff(time_ms: f32, sample_rate_hz: f32) -> f32 {
    let denom = max_f32(0.001, time_ms * sample_rate_hz);
    let coeff = 1.0 - exp_f32(-1000.0 / denom);
    clamp_f32(coeff, 0.0, 1.0)
}

fn hz_to_alpha(freq_hz: f32, sample_rate_hz: f32) -> f32 {
    let omega = TAU * freq_hz / max_f32(1.0, sample_rate_hz);
    let alpha = 1.0 - exp_f32(-omega);
    clamp_f32(alpha, 0.0, 1.0)
}

#[cfg(test)]
mod tests;
