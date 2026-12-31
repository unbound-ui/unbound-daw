use core::error::Error;
use core::fmt;

#[cfg(test)]
mod tests;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_DRIVE_DB: f32 = -24.0;
const MAX_DRIVE_DB: f32 = 36.0;
const MIN_OUTPUT_TRIM_DB: f32 = -36.0;
const MAX_OUTPUT_TRIM_DB: f32 = 24.0;
const MIN_DC_BLOCK_HZ: f32 = 2.0;
const MAX_DC_BLOCK_HZ: f32 = 80.0;
const MIN_MILLER_CUTOFF_HZ: f32 = 1_500.0;
const MAX_MILLER_CUTOFF_HZ: f32 = 48_000.0;
const PI_F32: f32 = core::f32::consts::PI;
const LN2_F32: f32 = core::f32::consts::LN_2;
const INV_LN2_F32: f32 = core::f32::consts::LOG2_E;
const DB_TO_LN_F32: f32 = 0.115_129_255;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TriodeModel {
    Ecc83,
    Ecc82,
    Triode6Sn7,
    Ef86Triode,
}

impl TriodeModel {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Ecc83 => "ECC83 高增益三极管",
            Self::Ecc82 => "ECC82 宽余量三极管",
            Self::Triode6Sn7 => "6SN7 均衡前级三极管",
            Self::Ef86Triode => "EF86 三极管模式",
        }
    }

    fn characteristics(self) -> (f32, f32, f32, f32) {
        match self {
            Self::Ecc83 => (1.45, 1.35, 1.00, 0.42),
            Self::Ecc82 => (0.95, 0.85, 0.72, 0.28),
            Self::Triode6Sn7 => (1.15, 1.05, 0.86, 0.34),
            Self::Ef86Triode => (1.32, 1.25, 0.94, 0.48),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TriodePreampError {
    InvalidSampleRate,
    InvalidDriveDb,
    InvalidBiasOffset,
    InvalidAsymmetry,
    InvalidSecondHarmonic,
    InvalidCathodeSag,
    InvalidMillerCutoffHz,
    InvalidDcBlockHz,
    InvalidOutputTrimDb,
    InvalidDryWetMix,
    InvalidOversampleFactor,
    InvalidChannelLink,
    BufferLengthMismatch,
}

impl TriodePreampError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限数值且位于 8000 至 384000 Hz 之间",
            Self::InvalidDriveDb => "输入驱动增益必须为有限数值且位于 -24.0 至 36.0 dB 之间",
            Self::InvalidBiasOffset => "阴极偏置偏移必须为有限数值且位于 -1.0 至 1.0 之间",
            Self::InvalidAsymmetry => "非对称软削波系数必须为有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidSecondHarmonic => "二次谐波注入量必须为有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidCathodeSag => "阴极电压下坠系数必须为有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidMillerCutoffHz => {
                "米勒电容低通截止频率必须为有限数值且位于 1500.0 至 48000.0 Hz 之间"
            }
            Self::InvalidDcBlockHz => "隔直高通截止频率必须为有限数值且位于 2.0 至 80.0 Hz 之间",
            Self::InvalidOutputTrimDb => "输出补偿增益必须为有限数值且位于 -36.0 至 24.0 dB 之间",
            Self::InvalidDryWetMix => "干湿混合比例必须为有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidOversampleFactor => "过采样倍率仅支持 1、2 或 4 倍",
            Self::InvalidChannelLink => "立体声下坠联动系数必须为有限数值且位于 0.0 至 1.0 之间",
            Self::BufferLengthMismatch => "输入输出或左右声道缓冲区长度不一致",
        }
    }
}

impl fmt::Display for TriodePreampError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for TriodePreampError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TriodePreampConfig {
    pub sample_rate_hz: f32,
    pub model: TriodeModel,
    pub drive_db: f32,
    pub bias_offset: f32,
    pub asymmetry: f32,
    pub second_harmonic_amount: f32,
    pub cathode_sag: f32,
    pub miller_cutoff_hz: f32,
    pub dc_block_hz: f32,
    pub output_trim_db: f32,
    pub mix: f32,
    pub oversample_factor: u8,
    pub bypass: bool,
}

impl Default for TriodePreampConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            model: TriodeModel::Ecc83,
            drive_db: 6.0,
            bias_offset: 0.16,
            asymmetry: 0.38,
            second_harmonic_amount: 0.25,
            cathode_sag: 0.18,
            miller_cutoff_hz: 14_000.0,
            dc_block_hz: 12.0,
            output_trim_db: 0.0,
            mix: 1.0,
            oversample_factor: 2,
            bypass: false,
        }
    }
}

impl TriodePreampConfig {
    pub fn validate(&self) -> Result<(), TriodePreampError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(TriodePreampError::InvalidSampleRate);
        }
        if !self.drive_db.is_finite()
            || self.drive_db < MIN_DRIVE_DB
            || self.drive_db > MAX_DRIVE_DB
        {
            return Err(TriodePreampError::InvalidDriveDb);
        }
        if !self.bias_offset.is_finite() || self.bias_offset < -1.0 || self.bias_offset > 1.0 {
            return Err(TriodePreampError::InvalidBiasOffset);
        }
        if !self.asymmetry.is_finite() || self.asymmetry < 0.0 || self.asymmetry > 1.0 {
            return Err(TriodePreampError::InvalidAsymmetry);
        }
        if !self.second_harmonic_amount.is_finite()
            || self.second_harmonic_amount < 0.0
            || self.second_harmonic_amount > 1.0
        {
            return Err(TriodePreampError::InvalidSecondHarmonic);
        }
        if !self.cathode_sag.is_finite() || self.cathode_sag < 0.0 || self.cathode_sag > 1.0 {
            return Err(TriodePreampError::InvalidCathodeSag);
        }
        if !self.miller_cutoff_hz.is_finite()
            || self.miller_cutoff_hz < MIN_MILLER_CUTOFF_HZ
            || self.miller_cutoff_hz > MAX_MILLER_CUTOFF_HZ
        {
            return Err(TriodePreampError::InvalidMillerCutoffHz);
        }
        if !self.dc_block_hz.is_finite()
            || self.dc_block_hz < MIN_DC_BLOCK_HZ
            || self.dc_block_hz > MAX_DC_BLOCK_HZ
        {
            return Err(TriodePreampError::InvalidDcBlockHz);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < MIN_OUTPUT_TRIM_DB
            || self.output_trim_db > MAX_OUTPUT_TRIM_DB
        {
            return Err(TriodePreampError::InvalidOutputTrimDb);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(TriodePreampError::InvalidDryWetMix);
        }
        if !matches!(self.oversample_factor, 1 | 2 | 4) {
            return Err(TriodePreampError::InvalidOversampleFactor);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TriodePreampTelemetry {
    pub input_peak: f32,
    pub output_peak: f32,
    pub dc_offset_estimate: f32,
    pub grid_conduction_ratio: f32,
    pub dynamic_bias_shift: f32,
    pub nonlinear_energy_ratio: f32,
    pub processed_samples: u64,
    pub non_finite_sanitized: u64,
}

#[derive(Clone, Copy, Debug)]
struct DerivedCoeffs {
    drive_lin: f32,
    trim_lin: f32,
    model_gain: f32,
    pos_asym_scale: f32,
    neg_asym_scale: f32,
    h2_model_scale: f32,
    miller_alpha: f32,
    dc_pole: f32,
    sag_attack: f32,
    sag_release: f32,
    aa_alpha: f32,
}

impl DerivedCoeffs {
    fn from_config(config: &TriodePreampConfig) -> Self {
        let (model_gain, pos_asym_scale, neg_asym_scale, h2_model_scale) =
            config.model.characteristics();
        let os_rate = config.sample_rate_hz * (config.oversample_factor as f32);
        let miller_hz = config.miller_cutoff_hz.min(0.45 * os_rate);
        let miller_alpha = one_pole_alpha(miller_hz, os_rate);
        let dc_pole = fast_exp((-2.0 * PI_F32 * config.dc_block_hz) / config.sample_rate_hz)
            .clamp(0.85, 0.999_8);
        let sag_attack = one_pole_alpha(120.0, os_rate);
        let sag_release = one_pole_alpha(8.5, os_rate);
        let aa_cutoff = (0.42 * config.sample_rate_hz).min(0.48 * os_rate);
        let aa_alpha = one_pole_alpha(aa_cutoff, os_rate);

        Self {
            drive_lin: db_to_linear(config.drive_db),
            trim_lin: db_to_linear(config.output_trim_db),
            model_gain,
            pos_asym_scale,
            neg_asym_scale,
            h2_model_scale,
            miller_alpha,
            dc_pole,
            sag_attack,
            sag_release,
            aa_alpha,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct TriodeChannelState {
    prev_input: f32,
    sag_env: f32,
    miller_z1: f32,
    aa_z1: f32,
    dc_prev_x: f32,
    dc_prev_y: f32,
    dc_est: f32,
    grid_hits: u64,
    harmonic_acc: f32,
    ref_acc: f32,
}

#[derive(Clone, Debug)]
pub struct TriodePreampDsp {
    config: TriodePreampConfig,
    coeffs: DerivedCoeffs,
    state: TriodeChannelState,
    telemetry: TriodePreampTelemetry,
}

impl TriodePreampDsp {
    pub fn new(config: TriodePreampConfig) -> Result<Self, TriodePreampError> {
        config.validate()?;
        let coeffs = DerivedCoeffs::from_config(&config);
        Ok(Self {
            config,
            coeffs,
            state: TriodeChannelState::default(),
            telemetry: TriodePreampTelemetry::default(),
        })
    }

    pub fn with_sample_rate(sample_rate_hz: f32) -> Result<Self, TriodePreampError> {
        let config = TriodePreampConfig {
            sample_rate_hz,
            ..TriodePreampConfig::default()
        };
        Self::new(config)
    }

    pub fn config(&self) -> &TriodePreampConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: TriodePreampConfig) -> Result<(), TriodePreampError> {
        config.validate()?;
        self.coeffs = DerivedCoeffs::from_config(&config);
        self.config = config;
        Ok(())
    }

    pub fn telemetry(&self) -> TriodePreampTelemetry {
        self.telemetry
    }

    pub fn reset(&mut self) {
        self.state = TriodeChannelState::default();
        self.telemetry = TriodePreampTelemetry::default();
    }

    pub fn transfer_curve_point(&self, input: f32) -> f32 {
        let safe_input = sanitize_sample(input);
        let u = safe_input * self.coeffs.drive_lin * self.coeffs.model_gain;
        let shaped = shape_triode_static(
            u,
            self.config.bias_offset,
            self.config.asymmetry,
            self.config.second_harmonic_amount,
            self.coeffs.pos_asym_scale,
            self.coeffs.neg_asym_scale,
            self.coeffs.h2_model_scale,
        );
        sanitize_sample(shaped * self.coeffs.trim_lin)
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        let clean = if input.is_finite() {
            input
        } else {
            self.telemetry.non_finite_sanitized =
                self.telemetry.non_finite_sanitized.saturating_add(1);
            0.0
        };

        let abs_in = clean.abs();
        if abs_in > self.telemetry.input_peak {
            self.telemetry.input_peak = abs_in;
        }

        if self.config.bypass {
            self.state.prev_input = clean;
            self.telemetry.processed_samples = self.telemetry.processed_samples.saturating_add(1);
            if abs_in > self.telemetry.output_peak {
                self.telemetry.output_peak = abs_in;
            }
            return clean;
        }

        let os = self.config.oversample_factor as usize;
        let inv_os = 1.0 / (os as f32);
        let prev = self.state.prev_input;
        let mut shaped_out = 0.0;
        let mut grid_hit = false;

        for step in 1..=os {
            let frac = (step as f32) * inv_os;
            let interp = prev + (clean - prev) * frac;
            let (sub_out, sub_grid) = self.process_sub_sample(interp, 0.0);
            if os > 1 {
                self.state.aa_z1 += self.coeffs.aa_alpha * (sub_out - self.state.aa_z1);
                shaped_out = self.state.aa_z1;
            } else {
                shaped_out = sub_out;
            }
            grid_hit |= sub_grid;
        }

        self.state.prev_input = clean;
        self.finalize_sample(clean, shaped_out, grid_hit)
    }

    fn process_sample_with_external_sag(&mut self, input: f32, external_sag: f32) -> f32 {
        let clean = if input.is_finite() {
            input
        } else {
            self.telemetry.non_finite_sanitized =
                self.telemetry.non_finite_sanitized.saturating_add(1);
            0.0
        };

        let abs_in = clean.abs();
        if abs_in > self.telemetry.input_peak {
            self.telemetry.input_peak = abs_in;
        }

        if self.config.bypass {
            self.state.prev_input = clean;
            self.telemetry.processed_samples = self.telemetry.processed_samples.saturating_add(1);
            if abs_in > self.telemetry.output_peak {
                self.telemetry.output_peak = abs_in;
            }
            return clean;
        }

        let os = self.config.oversample_factor as usize;
        let inv_os = 1.0 / (os as f32);
        let prev = self.state.prev_input;
        let mut shaped_out = 0.0;
        let mut grid_hit = false;

        for step in 1..=os {
            let frac = (step as f32) * inv_os;
            let interp = prev + (clean - prev) * frac;
            let (sub_out, sub_grid) = self.process_sub_sample(interp, external_sag);
            if os > 1 {
                self.state.aa_z1 += self.coeffs.aa_alpha * (sub_out - self.state.aa_z1);
                shaped_out = self.state.aa_z1;
            } else {
                shaped_out = sub_out;
            }
            grid_hit |= sub_grid;
        }

        self.state.prev_input = clean;
        self.finalize_sample(clean, shaped_out, grid_hit)
    }

    fn process_sub_sample(&mut self, x: f32, external_sag: f32) -> (f32, bool) {
        let driven = x * self.coeffs.drive_lin * self.coeffs.model_gain;
        let level = driven.abs();
        let coeff = if level > self.state.sag_env {
            self.coeffs.sag_attack
        } else {
            self.coeffs.sag_release
        };
        self.state.sag_env += coeff * (level - self.state.sag_env);

        let coupled_sag = self.state.sag_env.max(external_sag);
        let dynamic_bias =
            (self.config.cathode_sag * 0.35 * fast_tanh(coupled_sag * 0.75)).clamp(-0.5, 0.5);
        let effective_bias = (self.config.bias_offset + dynamic_bias).clamp(-1.35, 1.35);

        let grid_hit = driven + effective_bias > 0.65;
        let shaped = shape_triode_static(
            driven,
            effective_bias,
            self.config.asymmetry,
            self.config.second_harmonic_amount,
            self.coeffs.pos_asym_scale,
            self.coeffs.neg_asym_scale,
            self.coeffs.h2_model_scale,
        );

        self.state.miller_z1 += self.coeffs.miller_alpha * (shaped - self.state.miller_z1);
        (self.state.miller_z1, grid_hit)
    }

    fn finalize_sample(&mut self, dry: f32, shaped: f32, grid_hit: bool) -> f32 {
        let dc_y = shaped - self.state.dc_prev_x + self.coeffs.dc_pole * self.state.dc_prev_y;
        self.state.dc_prev_x = shaped;
        self.state.dc_prev_y = sanitize_sample(dc_y);

        let wet = self.state.dc_prev_y * self.coeffs.trim_lin;
        let mix = self.config.mix;
        let out = sanitize_sample(dry + mix * (wet - dry));

        self.state.dc_est += 0.002 * (out - self.state.dc_est);
        self.telemetry.processed_samples = self.telemetry.processed_samples.saturating_add(1);
        if grid_hit {
            self.state.grid_hits = self.state.grid_hits.saturating_add(1);
        }

        let abs_out = out.abs();
        if abs_out > self.telemetry.output_peak {
            self.telemetry.output_peak = abs_out;
        }

        let ref_linear = dry * self.coeffs.trim_lin;
        let diff = wet - ref_linear;
        self.state.harmonic_acc += 0.005 * (diff.abs() - self.state.harmonic_acc);
        self.state.ref_acc += 0.005 * (ref_linear.abs() - self.state.ref_acc);

        let count = self.telemetry.processed_samples.max(1) as f32;
        self.telemetry.dc_offset_estimate = self.state.dc_est;
        self.telemetry.grid_conduction_ratio = (self.state.grid_hits as f32) / count;
        self.telemetry.dynamic_bias_shift =
            (self.config.cathode_sag * 0.35 * fast_tanh(self.state.sag_env * 0.75))
                .clamp(-0.5, 0.5);
        self.telemetry.nonlinear_energy_ratio =
            (self.state.harmonic_acc / (self.state.ref_acc + 1.0e-5)).clamp(0.0, 4.0);
        out
    }

    pub fn process_block_in_place(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }

    pub fn process_block(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), TriodePreampError> {
        if input.len() != output.len() {
            return Err(TriodePreampError::BufferLengthMismatch);
        }
        for (src, dst) in input.iter().zip(output.iter_mut()) {
            *dst = self.process_sample(*src);
        }
        Ok(())
    }
}

#[derive(Clone, Debug)]
pub struct StereoTriodePreampDsp {
    left: TriodePreampDsp,
    right: TriodePreampDsp,
    channel_link: f32,
}

impl StereoTriodePreampDsp {
    pub fn new(config: TriodePreampConfig, channel_link: f32) -> Result<Self, TriodePreampError> {
        if !channel_link.is_finite() || !(0.0..=1.0).contains(&channel_link) {
            return Err(TriodePreampError::InvalidChannelLink);
        }
        Ok(Self {
            left: TriodePreampDsp::new(config)?,
            right: TriodePreampDsp::new(config)?,
            channel_link,
        })
    }

    pub fn set_config(&mut self, config: TriodePreampConfig) -> Result<(), TriodePreampError> {
        config.validate()?;
        self.left.set_config(config)?;
        self.right.set_config(config)?;
        Ok(())
    }

    pub fn set_channel_link(&mut self, channel_link: f32) -> Result<(), TriodePreampError> {
        if !channel_link.is_finite() || !(0.0..=1.0).contains(&channel_link) {
            return Err(TriodePreampError::InvalidChannelLink);
        }
        self.channel_link = channel_link;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let linked_left = self.right.state.sag_env * self.channel_link;
        let linked_right = self.left.state.sag_env * self.channel_link;
        let out_l = self
            .left
            .process_sample_with_external_sag(left, linked_left);
        let out_r = self
            .right
            .process_sample_with_external_sag(right, linked_right);
        (out_l, out_r)
    }

    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), TriodePreampError> {
        if left.len() != right.len() {
            return Err(TriodePreampError::BufferLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_frame(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    pub fn telemetry_left(&self) -> TriodePreampTelemetry {
        self.left.telemetry()
    }

    pub fn telemetry_right(&self) -> TriodePreampTelemetry {
        self.right.telemetry()
    }
}

fn shape_triode_static(
    u: f32,
    bias: f32,
    asymmetry: f32,
    second_harmonic_amount: f32,
    pos_asym_scale: f32,
    neg_asym_scale: f32,
    h2_model_scale: f32,
) -> f32 {
    let pos_k = 1.0 + asymmetry * pos_asym_scale;
    let neg_k = (1.0 - 0.55 * asymmetry * neg_asym_scale).max(0.25);

    let y_shifted = asym_tanh_core(u + bias, pos_k, neg_k) - asym_tanh_core(bias, pos_k, neg_k);
    let u_sat = fast_tanh(u * 0.85);
    let y_h2 = second_harmonic_amount * h2_model_scale * (u_sat * u_sat);
    y_shifted + y_h2
}

fn asym_tanh_core(v: f32, pos_k: f32, neg_k: f32) -> f32 {
    if v >= 0.0 {
        fast_tanh(v * pos_k) / pos_k
    } else {
        fast_tanh(v * neg_k) / neg_k
    }
}

fn fast_tanh(x: f32) -> f32 {
    if x >= 3.0 {
        return 1.0;
    }
    if x <= -3.0 {
        return -1.0;
    }
    let x2 = x * x;
    x * (27.0 + x2) / (27.0 + 9.0 * x2)
}

fn fast_exp(x: f32) -> f32 {
    if x <= -80.0 {
        return 0.0;
    }
    if x >= 80.0 {
        return f32::MAX;
    }
    let scaled = x * INV_LN2_F32;
    let ki = if scaled >= 0.0 {
        (scaled + 0.5) as i32
    } else {
        (scaled - 0.5) as i32
    };
    let k = ki as f32;
    let r = x - k * LN2_F32;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r3 * r;
    let poly = 1.0 + r + 0.5 * r2 + (1.0 / 6.0) * r3 + (1.0 / 24.0) * r4;
    let bits = (((ki + 127).clamp(1, 254)) as u32) << 23;
    poly * f32::from_bits(bits)
}

fn db_to_linear(db: f32) -> f32 {
    fast_exp(db * DB_TO_LN_F32)
}

fn one_pole_alpha(cutoff_hz: f32, sample_rate_hz: f32) -> f32 {
    let omega = (2.0 * PI_F32 * cutoff_hz) / sample_rate_hz;
    let pole = fast_exp(-omega).clamp(0.0, 0.999_9);
    (1.0 - pole).clamp(0.000_1, 1.0)
}

fn sanitize_sample(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    if x.abs() < 1.0e-20 {
        return 0.0;
    }
    x.clamp(-16.0, 16.0)
}
