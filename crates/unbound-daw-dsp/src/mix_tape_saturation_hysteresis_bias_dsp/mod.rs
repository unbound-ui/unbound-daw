#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::f32::consts::{LN_2, PI};
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384000.0;
const MIN_DRIVE_DB: f32 = -24.0;
const MAX_DRIVE_DB: f32 = 36.0;
const MIN_BIAS: f32 = -1.0;
const MAX_BIAS: f32 = 1.0;
const MIN_HYSTERESIS: f32 = 0.0;
const MAX_HYSTERESIS: f32 = 1.0;
const MIN_EVEN_HARMONIC: f32 = 0.0;
const MAX_EVEN_HARMONIC: f32 = 1.0;
const MIN_HEAD_BUMP_HZ: f32 = 20.0;
const MAX_HEAD_BUMP_HZ: f32 = 500.0;
const MIN_HEAD_BUMP_DB: f32 = 0.0;
const MAX_HEAD_BUMP_DB: f32 = 12.0;
const MIN_HF_ROLLOFF_HZ: f32 = 1000.0;
const MIN_OUTPUT_TRIM_DB: f32 = -24.0;
const MAX_OUTPUT_TRIM_DB: f32 = 24.0;
const MIN_MIX: f32 = 0.0;
const MAX_MIX: f32 = 1.0;
const LN_10_OVER_20: f32 = 0.115_129_255;
const INV_LN_2: f32 = 1.442_695;
const DC_BLOCKER_HZ: f32 = 12.0;
const HEAD_BUMP_Q: f32 = 1.4;
const BUTTERWORTH_Q: f32 = 0.707_106_77;
const MAX_MAGNETIZATION_LIMIT: f32 = 1.5;

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum TapeHysteresisError {
    InvalidSampleRate,
    InvalidDriveDb,
    InvalidBias,
    InvalidHysteresis,
    InvalidEvenHarmonic,
    InvalidHeadBumpHz,
    InvalidHeadBumpDb,
    InvalidRolloffHz,
    InvalidOutputTrimDb,
    InvalidMix,
    InvalidOversampling,
    InvalidChannelCount,
    BufferMismatch,
}

impl TapeHysteresisError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且处于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidDriveDb => "驱动增益必须为有限数值且处于 -24.0 dB 至 36.0 dB 之间",
            Self::InvalidBias => "偏置系数必须为有限数值且处于 -1.0 至 1.0 之间",
            Self::InvalidHysteresis => "磁滞记忆强度必须为有限数值且处于 0.0 至 1.0 之间",
            Self::InvalidEvenHarmonic => "偶次谐波分量必须为有限数值且处于 0.0 至 1.0 之间",
            Self::InvalidHeadBumpHz => "磁头凸起频率必须为有限数值且处于 20.0 Hz 至 500.0 Hz 之间",
            Self::InvalidHeadBumpDb => "磁头凸起增益必须为有限数值且处于 0.0 dB 至 12.0 dB 之间",
            Self::InvalidRolloffHz => {
                "高频滚降截止频率必须为有限数值且处于 1000.0 Hz 至 Nyquist 频率之间"
            }
            Self::InvalidOutputTrimDb => {
                "输出补偿增益必须为有限数值且处于 -24.0 dB 至 24.0 dB 之间"
            }
            Self::InvalidMix => "干湿比必须为有限数值且处于 0.0 至 1.0 之间",
            Self::InvalidOversampling => "过采样倍率仅支持 1、2 或 4 倍",
            Self::InvalidChannelCount => "声道数必须为 1 或 2",
            Self::BufferMismatch => "输入与输出缓冲区长度不一致或未按声道对齐",
        }
    }
}

impl fmt::Display for TapeHysteresisError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl Error for TapeHysteresisError {}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum TapeSpeed {
    Ips7_5,
    Ips15,
    Ips30,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct TapeHysteresisConfig {
    pub sample_rate_hz: f32,
    pub drive_db: f32,
    pub bias: f32,
    pub hysteresis: f32,
    pub even_harmonic: f32,
    pub head_bump_hz: f32,
    pub head_bump_db: f32,
    pub hf_rolloff_hz: f32,
    pub output_trim_db: f32,
    pub mix: f32,
    pub oversampling: u8,
}

impl Default for TapeHysteresisConfig {
    fn default() -> Self {
        Self::from_speed(48000.0, TapeSpeed::Ips15)
    }
}

impl TapeHysteresisConfig {
    pub fn from_speed(sample_rate_hz: f32, speed: TapeSpeed) -> Self {
        let nyquist_cap = (sample_rate_hz * 0.45).max(MIN_HF_ROLLOFF_HZ);
        let (drive_db, bias, hysteresis, even_harmonic, head_bump_hz, head_bump_db, rolloff): (
            f32,
            f32,
            f32,
            f32,
            f32,
            f32,
            f32,
        ) = match speed {
            TapeSpeed::Ips7_5 => (8.5, 0.35, 0.58, 0.45, 110.0, 3.0, 10500.0),
            TapeSpeed::Ips15 => (6.0, 0.25, 0.45, 0.35, 85.0, 2.0, 14500.0),
            TapeSpeed::Ips30 => (3.5, 0.16, 0.30, 0.22, 62.0, 1.2, 19500.0),
        };
        Self {
            sample_rate_hz,
            drive_db,
            bias,
            hysteresis,
            even_harmonic,
            head_bump_hz,
            head_bump_db,
            hf_rolloff_hz: rolloff.min(nyquist_cap),
            output_trim_db: 0.0,
            mix: 1.0,
            oversampling: 2,
        }
    }

    pub fn validate(&self) -> Result<(), TapeHysteresisError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(TapeHysteresisError::InvalidSampleRate);
        }
        if !self.drive_db.is_finite()
            || self.drive_db < MIN_DRIVE_DB
            || self.drive_db > MAX_DRIVE_DB
        {
            return Err(TapeHysteresisError::InvalidDriveDb);
        }
        if !self.bias.is_finite() || self.bias < MIN_BIAS || self.bias > MAX_BIAS {
            return Err(TapeHysteresisError::InvalidBias);
        }
        if !self.hysteresis.is_finite()
            || self.hysteresis < MIN_HYSTERESIS
            || self.hysteresis > MAX_HYSTERESIS
        {
            return Err(TapeHysteresisError::InvalidHysteresis);
        }
        if !self.even_harmonic.is_finite()
            || self.even_harmonic < MIN_EVEN_HARMONIC
            || self.even_harmonic > MAX_EVEN_HARMONIC
        {
            return Err(TapeHysteresisError::InvalidEvenHarmonic);
        }
        if !self.head_bump_hz.is_finite()
            || self.head_bump_hz < MIN_HEAD_BUMP_HZ
            || self.head_bump_hz > MAX_HEAD_BUMP_HZ
        {
            return Err(TapeHysteresisError::InvalidHeadBumpHz);
        }
        if !self.head_bump_db.is_finite()
            || self.head_bump_db < MIN_HEAD_BUMP_DB
            || self.head_bump_db > MAX_HEAD_BUMP_DB
        {
            return Err(TapeHysteresisError::InvalidHeadBumpDb);
        }
        let max_rolloff = self.sample_rate_hz * 0.49;
        if !self.hf_rolloff_hz.is_finite()
            || self.hf_rolloff_hz < MIN_HF_ROLLOFF_HZ
            || self.hf_rolloff_hz > max_rolloff
        {
            return Err(TapeHysteresisError::InvalidRolloffHz);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < MIN_OUTPUT_TRIM_DB
            || self.output_trim_db > MAX_OUTPUT_TRIM_DB
        {
            return Err(TapeHysteresisError::InvalidOutputTrimDb);
        }
        if !self.mix.is_finite() || self.mix < MIN_MIX || self.mix > MAX_MIX {
            return Err(TapeHysteresisError::InvalidMix);
        }
        if !matches!(self.oversampling, 1 | 2 | 4) {
            return Err(TapeHysteresisError::InvalidOversampling);
        }
        Ok(())
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct TapeTelemetry {
    pub peak_input: f32,
    pub peak_output: f32,
    pub max_magnetization: f32,
    pub dc_removed_estimate: f32,
    pub processed_frames: u64,
    pub nan_sanitized_count: u64,
}

#[derive(Copy, Clone, Debug, Default)]
struct BiquadCoeffs {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
}

impl BiquadCoeffs {
    fn lowpass(sample_rate_hz: f32, cutoff_hz: f32, q: f32) -> Self {
        let clamped_hz = cutoff_hz.clamp(20.0, sample_rate_hz * 0.49);
        let omega = 2.0 * PI * clamped_hz / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_approx(omega);
        let alpha = sin_w / (2.0 * q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let one_minus_cos = 1.0 - cos_w;
        Self {
            b0: (one_minus_cos * 0.5) * inv_a0,
            b1: one_minus_cos * inv_a0,
            b2: (one_minus_cos * 0.5) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn peaking(sample_rate_hz: f32, center_hz: f32, gain_db: f32, q: f32) -> Self {
        let clamped_hz = center_hz.clamp(20.0, sample_rate_hz * 0.49);
        let a = exp_approx(gain_db * (LN_10_OVER_20 * 0.5));
        let omega = 2.0 * PI * clamped_hz / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_approx(omega);
        let alpha = sin_w / (2.0 * q);
        let a0 = 1.0 + alpha / a;
        let inv_a0 = 1.0 / a0;
        Self {
            b0: (1.0 + alpha * a) * inv_a0,
            b1: (-2.0 * cos_w) * inv_a0,
            b2: (1.0 - alpha * a) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha / a) * inv_a0,
        }
    }
}

#[derive(Copy, Clone, Debug, Default)]
struct BiquadState {
    z1: f32,
    z2: f32,
}

impl BiquadState {
    fn process(&mut self, input: f32, coeffs: &BiquadCoeffs) -> f32 {
        let out = coeffs.b0 * input + self.z1;
        self.z1 = coeffs.b1 * input - coeffs.a1 * out + self.z2;
        self.z2 = coeffs.b2 * input - coeffs.a2 * out;
        out
    }
}

#[derive(Copy, Clone, Debug, Default)]
struct ChannelState {
    prev_upsampled_in: f32,
    prev_field: f32,
    magnetization: f32,
    anti_alias_state: f32,
    dc_x1: f32,
    dc_y1: f32,
    head_bump: BiquadState,
    hf_rolloff: BiquadState,
}

impl ChannelState {
    fn reset(&mut self) {
        *self = Self::default();
    }
}

#[derive(Copy, Clone, Debug)]
struct DerivedParams {
    drive_lin: f32,
    output_lin: f32,
    dc_coeff: f32,
    aa_coeff: f32,
    bias_field: f32,
    hysteresis_coupling: f32,
    pinning: f32,
    even_blend: f32,
    head_bump: BiquadCoeffs,
    hf_rolloff: BiquadCoeffs,
}

impl DerivedParams {
    fn from_config(config: &TapeHysteresisConfig) -> Self {
        let drive_lin = db_to_lin(config.drive_db);
        let output_lin = db_to_lin(config.output_trim_db);
        let dc_coeff = exp_approx(-2.0 * PI * DC_BLOCKER_HZ / config.sample_rate_hz);
        let os_rate = config.sample_rate_hz * f32::from(config.oversampling);
        let aa_cutoff = (config.sample_rate_hz * 0.44).min(config.hf_rolloff_hz * 1.15);
        let aa_coeff = exp_approx(-2.0 * PI * aa_cutoff / os_rate);
        let bias_field = config.bias * 0.65;
        let hysteresis_coupling = config.hysteresis * 0.55;
        let pinning = 0.25 + (1.0 - config.hysteresis) * 0.95;
        let even_blend = config.even_harmonic * 0.42;
        let head_bump = BiquadCoeffs::peaking(
            config.sample_rate_hz,
            config.head_bump_hz,
            config.head_bump_db,
            HEAD_BUMP_Q,
        );
        let hf_rolloff =
            BiquadCoeffs::lowpass(config.sample_rate_hz, config.hf_rolloff_hz, BUTTERWORTH_Q);
        Self {
            drive_lin,
            output_lin,
            dc_coeff,
            aa_coeff,
            bias_field,
            hysteresis_coupling,
            pinning,
            even_blend,
            head_bump,
            hf_rolloff,
        }
    }
}

#[derive(Clone, Debug)]
pub struct TapeHysteresisBiasProcessor {
    config: TapeHysteresisConfig,
    params: DerivedParams,
    channels: [ChannelState; 2],
    telemetry: TapeTelemetry,
}

impl TapeHysteresisBiasProcessor {
    pub fn new(config: TapeHysteresisConfig) -> Result<Self, TapeHysteresisError> {
        config.validate()?;
        let params = DerivedParams::from_config(&config);
        Ok(Self {
            config,
            params,
            channels: [ChannelState::default(); 2],
            telemetry: TapeTelemetry::default(),
        })
    }

    pub fn set_config(&mut self, config: TapeHysteresisConfig) -> Result<(), TapeHysteresisError> {
        config.validate()?;
        self.params = DerivedParams::from_config(&config);
        self.config = config;
        Ok(())
    }

    pub fn config(&self) -> &TapeHysteresisConfig {
        &self.config
    }

    pub fn telemetry(&self) -> TapeTelemetry {
        self.telemetry
    }

    pub fn reset(&mut self) {
        self.channels[0].reset();
        self.channels[1].reset();
        self.telemetry = TapeTelemetry::default();
    }

    pub fn process_sample_mono(&mut self, input: f32) -> f32 {
        let dry = self.sanitize_input(input);
        let dry_abs = dry.abs();
        if dry_abs > self.telemetry.peak_input {
            self.telemetry.peak_input = dry_abs;
        }
        let out = self.process_channel_sample(0, dry);
        let out_abs = out.abs();
        if out_abs > self.telemetry.peak_output {
            self.telemetry.peak_output = out_abs;
        }
        self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);
        out
    }

    pub fn process_frame_stereo(&mut self, left: f32, right: f32) -> (f32, f32) {
        let dry_l = self.sanitize_input(left);
        let dry_r = self.sanitize_input(right);
        let in_peak = dry_l.abs().max(dry_r.abs());
        if in_peak > self.telemetry.peak_input {
            self.telemetry.peak_input = in_peak;
        }
        let out_l = self.process_channel_sample(0, dry_l);
        let out_r = self.process_channel_sample(1, dry_r);
        let out_peak = out_l.abs().max(out_r.abs());
        if out_peak > self.telemetry.peak_output {
            self.telemetry.peak_output = out_peak;
        }
        self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);
        (out_l, out_r)
    }

    pub fn process_mono_buffer(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), TapeHysteresisError> {
        if input.len() != output.len() {
            return Err(TapeHysteresisError::BufferMismatch);
        }
        for (src, dst) in input.iter().zip(output.iter_mut()) {
            *dst = self.process_sample_mono(*src);
        }
        Ok(())
    }

    pub fn process_mono_in_place(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample_mono(*sample);
        }
    }

    pub fn process_stereo_interleaved(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), TapeHysteresisError> {
        if input.len() != output.len() || input.len() % 2 != 0 {
            return Err(TapeHysteresisError::BufferMismatch);
        }
        let frames = input.len() / 2;
        for frame in 0..frames {
            let idx = frame * 2;
            let (out_l, out_r) = self.process_frame_stereo(input[idx], input[idx + 1]);
            output[idx] = out_l;
            output[idx + 1] = out_r;
        }
        Ok(())
    }

    pub fn process_stereo_interleaved_in_place(
        &mut self,
        buffer: &mut [f32],
    ) -> Result<(), TapeHysteresisError> {
        if buffer.len() % 2 != 0 {
            return Err(TapeHysteresisError::BufferMismatch);
        }
        let frames = buffer.len() / 2;
        for frame in 0..frames {
            let idx = frame * 2;
            let (out_l, out_r) = self.process_frame_stereo(buffer[idx], buffer[idx + 1]);
            buffer[idx] = out_l;
            buffer[idx + 1] = out_r;
        }
        Ok(())
    }

    pub fn process_stereo_planar(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) -> Result<(), TapeHysteresisError> {
        let len = in_l.len();
        if in_r.len() != len || out_l.len() != len || out_r.len() != len {
            return Err(TapeHysteresisError::BufferMismatch);
        }
        for i in 0..len {
            let (l, r) = self.process_frame_stereo(in_l[i], in_r[i]);
            out_l[i] = l;
            out_r[i] = r;
        }
        Ok(())
    }

    pub fn process_interleaved(
        &mut self,
        channels: usize,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), TapeHysteresisError> {
        match channels {
            1 => self.process_mono_buffer(input, output),
            2 => self.process_stereo_interleaved(input, output),
            _ => Err(TapeHysteresisError::InvalidChannelCount),
        }
    }

    fn sanitize_input(&mut self, value: f32) -> f32 {
        if value.is_finite() {
            value
        } else {
            self.telemetry.nan_sanitized_count =
                self.telemetry.nan_sanitized_count.saturating_add(1);
            0.0
        }
    }

    fn process_channel_sample(&mut self, channel_idx: usize, dry: f32) -> f32 {
        let params = self.params;
        let os = usize::from(self.config.oversampling);
        let inv_os = 1.0 / (os as f32);
        let state = &mut self.channels[channel_idx];
        let start = state.prev_upsampled_in;
        let mut mag_peak = self.telemetry.max_magnetization;
        let mut decimated = 0.0;

        for step in 1..=os {
            let frac = (step as f32) * inv_os;
            let interp_in = start + (dry - start) * frac;
            let field = interp_in * params.drive_lin;
            let delta_h = field - state.prev_field;
            state.prev_field = field;

            let bias_h =
                field + params.bias_field + params.hysteresis_coupling * state.magnetization;
            let m_an = tanh_approx(bias_h);
            let m_an_zero = tanh_approx(params.bias_field);
            let centered_an = m_an - m_an_zero;

            let dir = if delta_h >= 0.0 { 1.0 } else { -1.0 };
            let diff = centered_an - state.magnetization;
            let slope_denom = params.pinning + dir * 0.35 * diff.abs();
            let dm = (diff / slope_denom.max(0.15)) * (delta_h.abs() * 0.65).clamp(0.0, 1.0);
            let next_mag = (state.magnetization + dm + 0.18 * (centered_an - state.magnetization))
                .clamp(-MAX_MAGNETIZATION_LIMIT, MAX_MAGNETIZATION_LIMIT);
            state.magnetization = next_mag;

            let mag_abs = next_mag.abs();
            if mag_abs > mag_peak {
                mag_peak = mag_abs;
            }

            let bias_sign = if params.bias_field >= 0.0 { 1.0 } else { -1.0 };
            let even_term = next_mag * next_mag * params.even_blend * bias_sign;
            let shaped = next_mag + even_term;

            if os == 1 {
                decimated = shaped;
            } else {
                state.anti_alias_state =
                    params.aa_coeff * state.anti_alias_state + (1.0 - params.aa_coeff) * shaped;
                decimated += state.anti_alias_state * inv_os;
            }
        }

        state.prev_upsampled_in = dry;
        self.telemetry.max_magnetization = mag_peak;

        let dc_out = decimated - state.dc_x1 + params.dc_coeff * state.dc_y1;
        state.dc_x1 = decimated;
        state.dc_y1 = dc_out;
        let dc_est = (decimated - dc_out).abs();
        self.telemetry.dc_removed_estimate =
            self.telemetry.dc_removed_estimate * 0.995 + dc_est * 0.005;

        let bumped = state.head_bump.process(dc_out, &params.head_bump);
        let rolled = state.hf_rolloff.process(bumped, &params.hf_rolloff);
        let wet = rolled * params.output_lin;
        let mix = self.config.mix;
        let combined = dry * (1.0 - mix) + wet * mix;

        if combined.is_finite() {
            combined
        } else {
            self.telemetry.nan_sanitized_count =
                self.telemetry.nan_sanitized_count.saturating_add(1);
            state.reset();
            0.0
        }
    }
}

pub fn db_to_lin(db: f32) -> f32 {
    exp_approx(db * LN_10_OVER_20)
}

fn exp_approx(x: f32) -> f32 {
    if !x.is_finite() {
        return if x > 0.0 { f32::MAX } else { 0.0 };
    }
    let clamped = x.clamp(-87.0, 88.0);
    let k_float = clamped * INV_LN_2;
    let k = if k_float >= 0.0 {
        (k_float + 0.5) as i32
    } else {
        (k_float - 0.5) as i32
    };
    let r = clamped - (k as f32) * LN_2;
    let poly = 1.0
        + r * (1.0
            + r * (0.5
                + r * (0.166_666_67
                    + r * (0.041_666_668 + r * (0.008_333_334 + r * 0.001_388_888_9)))));
    let pow2 = f32::from_bits(((k + 127).clamp(1, 254) as u32) << 23);
    poly * pow2
}

fn tanh_approx(x: f32) -> f32 {
    if !x.is_finite() {
        return if x > 0.0 { 1.0 } else { -1.0 };
    }
    if x >= 9.0 {
        return 1.0;
    }
    if x <= -9.0 {
        return -1.0;
    }
    let e2x = exp_approx(2.0 * x);
    (e2x - 1.0) / (e2x + 1.0)
}

fn sin_cos_approx(x: f32) -> (f32, f32) {
    let two_pi = 2.0 * PI;
    let turns = (x / two_pi) as i32;
    let mut r = x - (turns as f32) * two_pi;
    while r > PI {
        r -= two_pi;
    }
    while r < -PI {
        r += two_pi;
    }
    let mut sign_cos = 1.0;
    if r > PI * 0.5 {
        r = PI - r;
        sign_cos = -1.0;
    } else if r < -PI * 0.5 {
        r = -PI - r;
        sign_cos = -1.0;
    }
    let r2 = r * r;
    let sin_val = r * (1.0 + r2 * (-0.166_666_67 + r2 * (0.008_333_334 - r2 * 0.000_198_412_7)));
    let cos_val = sign_cos
        * (1.0
            + r2 * (-0.5
                + r2 * (0.041_666_668 + r2 * (-0.001_388_888_9 + r2 * 0.000_024_801_588))));
    (sin_val, cos_val)
}

#[cfg(test)]
mod tests;
