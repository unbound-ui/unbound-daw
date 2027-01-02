#![cfg_attr(not(test), no_std)]

use core::f32::consts::{LN_2, TAU};

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_DRIVE_DB: f32 = -24.0;
const MAX_DRIVE_DB: f32 = 36.0;
const MIN_BIAS_OFFSET: f32 = -0.85;
const MAX_BIAS_OFFSET: f32 = 0.85;
const MIN_CATHODE_TAU_MS: f32 = 2.0;
const MAX_CATHODE_TAU_MS: f32 = 500.0;
const MIN_SAG_ATTACK_MS: f32 = 0.5;
const MAX_SAG_ATTACK_MS: f32 = 120.0;
const MIN_SAG_RELEASE_MS: f32 = 10.0;
const MAX_SAG_RELEASE_MS: f32 = 1_500.0;
const MIN_DC_BLOCK_HZ: f32 = 2.0;
const MAX_DC_BLOCK_HZ: f32 = 80.0;
const MIN_OUTPUT_GAIN_DB: f32 = -24.0;
const MAX_OUTPUT_GAIN_DB: f32 = 24.0;
const MIN_MILLER_LPF_HZ: f32 = 2_000.0;
const MAX_MILLER_LPF_HZ: f32 = 24_000.0;
const DEFAULT_SMOOTH_MS: f32 = 5.0;
const RAIL_MIN_RATIO: f32 = 0.42;
const DC_EST_TAU_MS: f32 = 80.0;
const LN_10_OVER_20: f32 = 0.115_129_255;
const TWENTY_OVER_LN_10: f32 = 8.685_889;
const DENORMAL_FLOOR: f32 = f32::MIN_POSITIVE;
const MAX_EXP_INPUT: f32 = 88.0;
const MIN_EXP_INPUT: f32 = -88.0;
const INV_LN_2: f32 = 1.442_695;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriodeDspError {
    InvalidSampleRate,
    InvalidDriveDb,
    InvalidBiasOffset,
    InvalidAsymmetry,
    InvalidGridConduction,
    InvalidCathodeBiasDepth,
    InvalidCathodeTauMs,
    InvalidSagDepth,
    InvalidSagAttackMs,
    InvalidSagReleaseMs,
    InvalidDcBlockHz,
    InvalidOutputGainDb,
    InvalidMix,
    InvalidOversampleFactor,
    InvalidMillerLpfHz,
    BufferLengthMismatch,
}

impl TriodeDspError {
    pub fn message(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效：必须为有限值且位于 8000 Hz 到 384000 Hz 之间",
            Self::InvalidDriveDb => "驱动增益无效：必须为有限值且位于 -24 dB 到 36 dB 之间",
            Self::InvalidBiasOffset => "栅极偏压无效：必须为有限值且位于 -0.85 到 0.85 之间",
            Self::InvalidAsymmetry => "非对称度无效：必须为有限值且位于 0.0 到 1.0 之间",
            Self::InvalidGridConduction => "栅流导通度无效：必须为有限值且位于 0.0 到 1.0 之间",
            Self::InvalidCathodeBiasDepth => {
                "阴极偏压漂移深度无效：必须为有限值且位于 0.0 到 1.0 之间"
            }
            Self::InvalidCathodeTauMs => "阴极时间常数无效：必须为有限值且位于 2 ms 到 500 ms 之间",
            Self::InvalidSagDepth => "电源压降深度无效：必须为有限值且位于 0.0 到 1.0 之间",
            Self::InvalidSagAttackMs => {
                "电源压降启动时间无效：必须为有限值且位于 0.5 ms 到 120 ms 之间"
            }
            Self::InvalidSagReleaseMs => {
                "电源压降恢复时间无效：必须为有限值且位于 10 ms 到 1500 ms 之间"
            }
            Self::InvalidDcBlockHz => "直流阻断截止频率无效：必须为有限值且位于 2 Hz 到 80 Hz 之间",
            Self::InvalidOutputGainDb => "输出增益无效：必须为有限值且位于 -24 dB 到 24 dB 之间",
            Self::InvalidMix => "干湿混合比无效：必须为有限值且位于 0.0 到 1.0 之间",
            Self::InvalidOversampleFactor => "过采样倍率无效：仅支持 1、2 或 4 倍过采样",
            Self::InvalidMillerLpfHz => {
                "米勒电容低通频率无效：必须为有限值且位于 2000 Hz 到 24000 Hz 之间"
            }
            Self::BufferLengthMismatch => "立体声缓冲区长度不一致：左右声道采样点数必须相同",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriodeTubeModel {
    Ecc83HighGain,
    Ecc82Warm,
    Octal6Sn7,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct TubeCurves {
    pos_gain: f32,
    neg_gain: f32,
    knee_softness: f32,
    even_harm_weight: f32,
    grid_threshold: f32,
    cathode_scale: f32,
    sag_sensitivity: f32,
}

impl TriodeTubeModel {
    fn curves(self) -> TubeCurves {
        match self {
            Self::Ecc83HighGain => TubeCurves {
                pos_gain: 1.55,
                neg_gain: 1.18,
                knee_softness: 1.35,
                even_harm_weight: 0.24,
                grid_threshold: 0.34,
                cathode_scale: 0.42,
                sag_sensitivity: 0.58,
            },
            Self::Ecc82Warm => TubeCurves {
                pos_gain: 1.15,
                neg_gain: 1.02,
                knee_softness: 1.85,
                even_harm_weight: 0.16,
                grid_threshold: 0.48,
                cathode_scale: 0.28,
                sag_sensitivity: 0.40,
            },
            Self::Octal6Sn7 => TubeCurves {
                pos_gain: 1.32,
                neg_gain: 1.08,
                knee_softness: 1.55,
                even_harm_weight: 0.20,
                grid_threshold: 0.42,
                cathode_scale: 0.35,
                sag_sensitivity: 0.50,
            },
            Self::Custom => TubeCurves {
                pos_gain: 1.40,
                neg_gain: 1.10,
                knee_softness: 1.50,
                even_harm_weight: 0.22,
                grid_threshold: 0.40,
                cathode_scale: 0.36,
                sag_sensitivity: 0.52,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TriodeBiasSagParams {
    pub model: TriodeTubeModel,
    pub sample_rate_hz: f32,
    pub drive_db: f32,
    pub bias_offset: f32,
    pub asymmetry: f32,
    pub grid_conduction: f32,
    pub cathode_bias_depth: f32,
    pub cathode_tau_ms: f32,
    pub sag_depth: f32,
    pub sag_attack_ms: f32,
    pub sag_release_ms: f32,
    pub dc_block_hz: f32,
    pub output_gain_db: f32,
    pub mix: f32,
    pub oversample_factor: u8,
    pub miller_lpf_hz: f32,
}

impl TriodeBiasSagParams {
    pub fn preset(model: TriodeTubeModel, sample_rate_hz: f32) -> Result<Self, TriodeDspError> {
        let params = match model {
            TriodeTubeModel::Ecc83HighGain => Self {
                model,
                sample_rate_hz,
                drive_db: 12.0,
                bias_offset: 0.16,
                asymmetry: 0.55,
                grid_conduction: 0.50,
                cathode_bias_depth: 0.45,
                cathode_tau_ms: 42.0,
                sag_depth: 0.48,
                sag_attack_ms: 6.0,
                sag_release_ms: 140.0,
                dc_block_hz: 12.0,
                output_gain_db: -4.0,
                mix: 1.0,
                oversample_factor: 2,
                miller_lpf_hz: 16_500.0,
            },
            TriodeTubeModel::Ecc82Warm => Self {
                model,
                sample_rate_hz,
                drive_db: 6.0,
                bias_offset: 0.08,
                asymmetry: 0.35,
                grid_conduction: 0.30,
                cathode_bias_depth: 0.28,
                cathode_tau_ms: 65.0,
                sag_depth: 0.30,
                sag_attack_ms: 10.0,
                sag_release_ms: 190.0,
                dc_block_hz: 10.0,
                output_gain_db: -1.5,
                mix: 1.0,
                oversample_factor: 2,
                miller_lpf_hz: 19_000.0,
            },
            TriodeTubeModel::Octal6Sn7 => Self {
                model,
                sample_rate_hz,
                drive_db: 9.0,
                bias_offset: 0.12,
                asymmetry: 0.44,
                grid_conduction: 0.38,
                cathode_bias_depth: 0.36,
                cathode_tau_ms: 54.0,
                sag_depth: 0.40,
                sag_attack_ms: 8.0,
                sag_release_ms: 165.0,
                dc_block_hz: 11.0,
                output_gain_db: -2.5,
                mix: 1.0,
                oversample_factor: 2,
                miller_lpf_hz: 17_800.0,
            },
            TriodeTubeModel::Custom => Self {
                model,
                sample_rate_hz,
                drive_db: 8.0,
                bias_offset: 0.10,
                asymmetry: 0.40,
                grid_conduction: 0.35,
                cathode_bias_depth: 0.32,
                cathode_tau_ms: 50.0,
                sag_depth: 0.35,
                sag_attack_ms: 7.5,
                sag_release_ms: 150.0,
                dc_block_hz: 10.0,
                output_gain_db: -2.0,
                mix: 1.0,
                oversample_factor: 2,
                miller_lpf_hz: 18_000.0,
            },
        };
        params.validate()?;
        Ok(params)
    }

    pub fn validate(&self) -> Result<(), TriodeDspError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(TriodeDspError::InvalidSampleRate);
        }
        if !self.drive_db.is_finite()
            || self.drive_db < MIN_DRIVE_DB
            || self.drive_db > MAX_DRIVE_DB
        {
            return Err(TriodeDspError::InvalidDriveDb);
        }
        if !self.bias_offset.is_finite()
            || self.bias_offset < MIN_BIAS_OFFSET
            || self.bias_offset > MAX_BIAS_OFFSET
        {
            return Err(TriodeDspError::InvalidBiasOffset);
        }
        if !self.asymmetry.is_finite() || self.asymmetry < 0.0 || self.asymmetry > 1.0 {
            return Err(TriodeDspError::InvalidAsymmetry);
        }
        if !self.grid_conduction.is_finite()
            || self.grid_conduction < 0.0
            || self.grid_conduction > 1.0
        {
            return Err(TriodeDspError::InvalidGridConduction);
        }
        if !self.cathode_bias_depth.is_finite()
            || self.cathode_bias_depth < 0.0
            || self.cathode_bias_depth > 1.0
        {
            return Err(TriodeDspError::InvalidCathodeBiasDepth);
        }
        if !self.cathode_tau_ms.is_finite()
            || self.cathode_tau_ms < MIN_CATHODE_TAU_MS
            || self.cathode_tau_ms > MAX_CATHODE_TAU_MS
        {
            return Err(TriodeDspError::InvalidCathodeTauMs);
        }
        if !self.sag_depth.is_finite() || self.sag_depth < 0.0 || self.sag_depth > 1.0 {
            return Err(TriodeDspError::InvalidSagDepth);
        }
        if !self.sag_attack_ms.is_finite()
            || self.sag_attack_ms < MIN_SAG_ATTACK_MS
            || self.sag_attack_ms > MAX_SAG_ATTACK_MS
        {
            return Err(TriodeDspError::InvalidSagAttackMs);
        }
        if !self.sag_release_ms.is_finite()
            || self.sag_release_ms < MIN_SAG_RELEASE_MS
            || self.sag_release_ms > MAX_SAG_RELEASE_MS
        {
            return Err(TriodeDspError::InvalidSagReleaseMs);
        }
        if !self.dc_block_hz.is_finite()
            || self.dc_block_hz < MIN_DC_BLOCK_HZ
            || self.dc_block_hz > MAX_DC_BLOCK_HZ
        {
            return Err(TriodeDspError::InvalidDcBlockHz);
        }
        if !self.output_gain_db.is_finite()
            || self.output_gain_db < MIN_OUTPUT_GAIN_DB
            || self.output_gain_db > MAX_OUTPUT_GAIN_DB
        {
            return Err(TriodeDspError::InvalidOutputGainDb);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(TriodeDspError::InvalidMix);
        }
        if !matches!(self.oversample_factor, 1 | 2 | 4) {
            return Err(TriodeDspError::InvalidOversampleFactor);
        }
        if !self.miller_lpf_hz.is_finite()
            || self.miller_lpf_hz < MIN_MILLER_LPF_HZ
            || self.miller_lpf_hz > MAX_MILLER_LPF_HZ
        {
            return Err(TriodeDspError::InvalidMillerLpfHz);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TriodeTelemetry {
    pub b_plus_ratio: f32,
    pub sag_db: f32,
    pub cathode_shift: f32,
    pub grid_conduction_peak: f32,
    pub output_peak: f32,
    pub dc_offset_estimate: f32,
}

impl TriodeTelemetry {
    pub fn zeroed() -> Self {
        Self {
            b_plus_ratio: 1.0,
            sag_db: 0.0,
            cathode_shift: 0.0,
            grid_conduction_peak: 0.0,
            output_peak: 0.0,
            dc_offset_estimate: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct TriodeChannelState {
    cathode_env: f32,
    miller_state: f32,
    dc_prev_in: f32,
    dc_prev_out: f32,
    prev_input: f32,
    grid_cond_peak: f32,
    output_peak: f32,
    dc_est: f32,
}

impl TriodeChannelState {
    fn new() -> Self {
        Self {
            cathode_env: 0.0,
            miller_state: 0.0,
            dc_prev_in: 0.0,
            dc_prev_out: 0.0,
            prev_input: 0.0,
            grid_cond_peak: 0.0,
            output_peak: 0.0,
            dc_est: 0.0,
        }
    }

    fn reset(&mut self) {
        *self = Self::new();
    }
}

#[derive(Debug, Clone, Copy)]
struct DerivedCoeffs {
    smooth_coeff: f32,
    cathode_coeff: f32,
    sag_attack_coeff: f32,
    sag_release_coeff: f32,
    miller_coeff: f32,
    dc_block_r: f32,
    dc_est_coeff: f32,
    target_drive_lin: f32,
    target_output_lin: f32,
    curves: TubeCurves,
}

#[derive(Debug, Clone, Copy)]
pub struct TriodeBiasSagProcessor {
    params: TriodeBiasSagParams,
    coeffs: DerivedCoeffs,
    smooth_drive_lin: f32,
    smooth_bias: f32,
    smooth_mix: f32,
    smooth_output_lin: f32,
    sag_env: f32,
    b_plus_ratio: f32,
    left: TriodeChannelState,
    right: TriodeChannelState,
}

impl TriodeBiasSagProcessor {
    pub fn new(params: TriodeBiasSagParams) -> Result<Self, TriodeDspError> {
        params.validate()?;
        let coeffs = compute_coeffs(&params);
        Ok(Self {
            params,
            coeffs,
            smooth_drive_lin: coeffs.target_drive_lin,
            smooth_bias: params.bias_offset,
            smooth_mix: params.mix,
            smooth_output_lin: coeffs.target_output_lin,
            sag_env: 0.0,
            b_plus_ratio: 1.0,
            left: TriodeChannelState::new(),
            right: TriodeChannelState::new(),
        })
    }

    pub fn from_model(model: TriodeTubeModel, sample_rate_hz: f32) -> Result<Self, TriodeDspError> {
        let params = TriodeBiasSagParams::preset(model, sample_rate_hz)?;
        Self::new(params)
    }

    pub fn params(&self) -> TriodeBiasSagParams {
        self.params
    }

    pub fn set_params(&mut self, params: TriodeBiasSagParams) -> Result<(), TriodeDspError> {
        params.validate()?;
        let rate_changed = params.sample_rate_hz != self.params.sample_rate_hz
            || params.oversample_factor != self.params.oversample_factor;
        self.params = params;
        self.coeffs = compute_coeffs(&self.params);
        if rate_changed {
            self.smooth_drive_lin = self.coeffs.target_drive_lin;
            self.smooth_bias = self.params.bias_offset;
            self.smooth_mix = self.params.mix;
            self.smooth_output_lin = self.coeffs.target_output_lin;
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        self.smooth_drive_lin = self.coeffs.target_drive_lin;
        self.smooth_bias = self.params.bias_offset;
        self.smooth_mix = self.params.mix;
        self.smooth_output_lin = self.coeffs.target_output_lin;
        self.sag_env = 0.0;
        self.b_plus_ratio = 1.0;
        self.left.reset();
        self.right.reset();
    }

    pub fn telemetry(&self) -> TriodeTelemetry {
        let sag_db = sanitize_f32(linear_to_db(max_f32(self.b_plus_ratio, RAIL_MIN_RATIO)));
        let cathode_shift = max_f32(self.left.cathode_env, self.right.cathode_env);
        let grid_peak = max_f32(self.left.grid_cond_peak, self.right.grid_cond_peak);
        let out_peak = max_f32(self.left.output_peak, self.right.output_peak);
        let dc_est = if abs_f32(self.left.dc_est) >= abs_f32(self.right.dc_est) {
            self.left.dc_est
        } else {
            self.right.dc_est
        };
        TriodeTelemetry {
            b_plus_ratio: sanitize_f32(self.b_plus_ratio),
            sag_db,
            cathode_shift: sanitize_f32(cathode_shift),
            grid_conduction_peak: sanitize_f32(grid_peak),
            output_peak: sanitize_f32(out_peak),
            dc_offset_estimate: sanitize_f32(dc_est),
        }
    }

    pub fn clear_peaks(&mut self) {
        self.left.grid_cond_peak = 0.0;
        self.left.output_peak = 0.0;
        self.right.grid_cond_peak = 0.0;
        self.right.output_peak = 0.0;
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        let dry = sanitize_f32(input);
        let os = self.params.oversample_factor as usize;
        let prev = self.left.prev_input;
        let mut out_acc = 0.0_f32;
        let inv_os = 1.0_f32 / (os as f32);

        for sub in 1..=os {
            self.advance_smoothers();
            let alpha = (sub as f32) * inv_os;
            let interp = prev + (dry - prev) * alpha;
            let sub_out = self.process_left_sub(interp);
            self.update_sag_rail(abs_f32(sub_out));
            out_acc += sub_out;
        }

        self.left.prev_input = dry;
        let wet = out_acc * inv_os;
        let mixed = dry + (wet - dry) * self.smooth_mix;
        let final_out = sanitize_f32(mixed);
        let abs_out = abs_f32(final_out);
        if abs_out > self.left.output_peak {
            self.left.output_peak = abs_out;
        }
        final_out
    }

    pub fn process_stereo_sample(&mut self, left_in: f32, right_in: f32) -> (f32, f32) {
        let dry_l = sanitize_f32(left_in);
        let dry_r = sanitize_f32(right_in);
        let os = self.params.oversample_factor as usize;
        let prev_l = self.left.prev_input;
        let prev_r = self.right.prev_input;
        let mut acc_l = 0.0_f32;
        let mut acc_r = 0.0_f32;
        let inv_os = 1.0_f32 / (os as f32);

        for sub in 1..=os {
            self.advance_smoothers();
            let alpha = (sub as f32) * inv_os;
            let interp_l = prev_l + (dry_l - prev_l) * alpha;
            let interp_r = prev_r + (dry_r - prev_r) * alpha;
            let sub_l = self.process_left_sub(interp_l);
            let sub_r = self.process_right_sub(interp_r);
            let shared_demand = 0.5_f32 * (abs_f32(sub_l) + abs_f32(sub_r));
            self.update_sag_rail(shared_demand);
            acc_l += sub_l;
            acc_r += sub_r;
        }

        self.left.prev_input = dry_l;
        self.right.prev_input = dry_r;

        let wet_l = acc_l * inv_os;
        let wet_r = acc_r * inv_os;
        let out_l = sanitize_f32(dry_l + (wet_l - dry_l) * self.smooth_mix);
        let out_r = sanitize_f32(dry_r + (wet_r - dry_r) * self.smooth_mix);

        let abs_l = abs_f32(out_l);
        if abs_l > self.left.output_peak {
            self.left.output_peak = abs_l;
        }
        let abs_r = abs_f32(out_r);
        if abs_r > self.right.output_peak {
            self.right.output_peak = abs_r;
        }

        (out_l, out_r)
    }

    pub fn process_block_mono(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }

    pub fn process_block_stereo(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), TriodeDspError> {
        if left.len() != right.len() {
            return Err(TriodeDspError::BufferLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_stereo_sample(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    fn advance_smoothers(&mut self) {
        let s = self.coeffs.smooth_coeff;
        self.smooth_drive_lin =
            s * self.smooth_drive_lin + (1.0 - s) * self.coeffs.target_drive_lin;
        self.smooth_bias = s * self.smooth_bias + (1.0 - s) * self.params.bias_offset;
        self.smooth_mix = s * self.smooth_mix + (1.0 - s) * self.params.mix;
        self.smooth_output_lin =
            s * self.smooth_output_lin + (1.0 - s) * self.coeffs.target_output_lin;
    }

    fn update_sag_rail(&mut self, plate_demand: f32) {
        let demand = clamp_f32(sanitize_f32(plate_demand), 0.0, 4.0);
        let coeff = if demand > self.sag_env {
            self.coeffs.sag_attack_coeff
        } else {
            self.coeffs.sag_release_coeff
        };
        self.sag_env = sanitize_f32(coeff * self.sag_env + (1.0 - coeff) * demand);
        let droop = self.params.sag_depth * self.coeffs.curves.sag_sensitivity * self.sag_env;
        self.b_plus_ratio = clamp_f32(1.0 - droop, RAIL_MIN_RATIO, 1.0);
    }

    fn process_left_sub(&mut self, x: f32) -> f32 {
        process_channel_sub(
            &mut self.left,
            x,
            self.smooth_drive_lin,
            self.smooth_bias,
            self.smooth_output_lin,
            self.b_plus_ratio,
            &self.params,
            &self.coeffs,
        )
    }

    fn process_right_sub(&mut self, x: f32) -> f32 {
        process_channel_sub(
            &mut self.right,
            x,
            self.smooth_drive_lin,
            self.smooth_bias,
            self.smooth_output_lin,
            self.b_plus_ratio,
            &self.params,
            &self.coeffs,
        )
    }
}

#[allow(clippy::too_many_arguments)]
fn process_channel_sub(
    ch: &mut TriodeChannelState,
    x: f32,
    drive_lin: f32,
    bias_offset: f32,
    output_lin: f32,
    b_plus_ratio: f32,
    params: &TriodeBiasSagParams,
    coeffs: &DerivedCoeffs,
) -> f32 {
    let curves = coeffs.curves;
    let driven = sanitize_f32(x * drive_lin);
    let cathode_shift = params.cathode_bias_depth * curves.cathode_scale * ch.cathode_env;
    let v_grid_raw = driven - bias_offset - cathode_shift;

    let mut grid_cond_amount = 0.0_f32;
    let v_grid = if v_grid_raw > curves.grid_threshold {
        let excess = v_grid_raw - curves.grid_threshold;
        grid_cond_amount = params.grid_conduction * excess;
        if grid_cond_amount > ch.grid_cond_peak {
            ch.grid_cond_peak = grid_cond_amount;
        }
        let clamp_ratio = 1.0_f32 + 2.2_f32 * params.grid_conduction;
        curves.grid_threshold + tanh_f32(excess * clamp_ratio) / clamp_ratio
    } else {
        v_grid_raw
    };

    let bias_excitation = abs_f32(v_grid_raw) + grid_cond_amount * 0.65_f32;
    ch.cathode_env = sanitize_f32(
        coeffs.cathode_coeff * ch.cathode_env + (1.0 - coeffs.cathode_coeff) * bias_excitation,
    );

    let inv_rail = 1.0_f32 / max_f32(b_plus_ratio, RAIL_MIN_RATIO);
    let asym = params.asymmetry;
    let pos_slope = curves.pos_gain * (1.0 + 0.45 * asym) * inv_rail;
    let neg_slope = curves.neg_gain * (1.0 - 0.25 * asym) * inv_rail;
    let shaped_base = if v_grid >= 0.0 {
        tanh_f32(v_grid * pos_slope / curves.knee_softness) * curves.knee_softness
    } else {
        tanh_f32(v_grid * neg_slope / curves.knee_softness) * curves.knee_softness
    };

    let quad_term = curves.even_harm_weight * (0.25 + 0.75 * asym) * shaped_base * shaped_base;
    let plate_raw = (shaped_base + quad_term) * b_plus_ratio;

    let bias_dc = if bias_offset >= 0.0 {
        tanh_f32(-bias_offset * neg_slope / curves.knee_softness) * curves.knee_softness
    } else {
        tanh_f32(-bias_offset * pos_slope / curves.knee_softness) * curves.knee_softness
    };
    let plate_centered = plate_raw
        - (bias_dc + curves.even_harm_weight * (0.25 + 0.75 * asym) * bias_dc * bias_dc)
            * b_plus_ratio;

    ch.miller_state = sanitize_f32(
        coeffs.miller_coeff * ch.miller_state + (1.0 - coeffs.miller_coeff) * plate_centered,
    );

    let dc_out = sanitize_f32(ch.miller_state - ch.dc_prev_in + coeffs.dc_block_r * ch.dc_prev_out);
    ch.dc_prev_in = ch.miller_state;
    ch.dc_prev_out = dc_out;

    ch.dc_est =
        sanitize_f32(coeffs.dc_est_coeff * ch.dc_est + (1.0 - coeffs.dc_est_coeff) * dc_out);

    sanitize_f32(dc_out * output_lin)
}

fn compute_coeffs(params: &TriodeBiasSagParams) -> DerivedCoeffs {
    let internal_rate = params.sample_rate_hz * (params.oversample_factor as f32);
    let nyquist_cap = internal_rate * 0.48_f32;
    let miller_hz = min_f32(params.miller_lpf_hz, nyquist_cap);
    DerivedCoeffs {
        smooth_coeff: rc_coeff(DEFAULT_SMOOTH_MS, internal_rate),
        cathode_coeff: rc_coeff(params.cathode_tau_ms, internal_rate),
        sag_attack_coeff: rc_coeff(params.sag_attack_ms, internal_rate),
        sag_release_coeff: rc_coeff(params.sag_release_ms, internal_rate),
        miller_coeff: one_pole_coeff(miller_hz, internal_rate),
        dc_block_r: clamp_f32(
            one_pole_coeff(params.dc_block_hz, internal_rate),
            0.90,
            0.9999,
        ),
        dc_est_coeff: rc_coeff(DC_EST_TAU_MS, internal_rate),
        target_drive_lin: db_to_linear(params.drive_db),
        target_output_lin: db_to_linear(params.output_gain_db),
        curves: params.model.curves(),
    }
}

pub fn sanitize_f32(value: f32) -> f32 {
    if !value.is_finite() || abs_f32(value) < DENORMAL_FLOOR {
        0.0
    } else {
        value
    }
}

fn abs_f32(x: f32) -> f32 {
    f32::from_bits(x.to_bits() & 0x7FFF_FFFF)
}

fn min_f32(a: f32, b: f32) -> f32 {
    if a <= b { a } else { b }
}

fn max_f32(a: f32, b: f32) -> f32 {
    if a >= b { a } else { b }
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

fn floor_f32(x: f32) -> f32 {
    let i = x as i32;
    let f = i as f32;
    if f > x { f - 1.0 } else { f }
}

fn exp_f32(x: f32) -> f32 {
    if x >= MAX_EXP_INPUT {
        return f32::from_bits(0x7F7F_FFFF);
    }
    if x <= MIN_EXP_INPUT {
        return 0.0;
    }
    let kf = floor_f32(x * INV_LN_2 + 0.5);
    let k = kf as i32;
    let r = x - kf * LN_2;
    let p =
        1.0 + r * (1.0 + r * (0.5 + r * (0.166_666_67 + r * (0.041_666_668 + r * 0.008_333_334))));
    let exp_bits = ((k + 127).clamp(1, 254) as u32) << 23;
    let scale = f32::from_bits(exp_bits);
    p * scale
}

fn ln_f32(x: f32) -> f32 {
    if x <= 0.0 || !x.is_finite() {
        return -88.0;
    }
    let bits = x.to_bits();
    let exp = ((bits >> 23) & 0xFF) as i32 - 127;
    let mant_bits = (bits & 0x007F_FFFF) | 0x3F80_0000;
    let m = f32::from_bits(mant_bits);
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let series =
        y * (1.0 + y2 * (0.333_333_34 + y2 * (0.2 + y2 * (0.142_857_15 + y2 * 0.111_111_11))));
    2.0 * series + (exp as f32) * LN_2
}

fn tanh_f32(x: f32) -> f32 {
    if x >= 10.0 {
        return 1.0;
    }
    if x <= -10.0 {
        return -1.0;
    }
    let e2x = exp_f32(2.0 * x);
    let denom = e2x + 1.0;
    if denom == 0.0 || !denom.is_finite() {
        if x >= 0.0 { 1.0 } else { -1.0 }
    } else {
        (e2x - 1.0) / denom
    }
}

fn db_to_linear(db: f32) -> f32 {
    exp_f32(db * LN_10_OVER_20)
}

fn linear_to_db(lin: f32) -> f32 {
    if lin <= DENORMAL_FLOOR {
        -120.0
    } else {
        ln_f32(lin) * TWENTY_OVER_LN_10
    }
}

fn one_pole_coeff(freq_hz: f32, sample_rate_hz: f32) -> f32 {
    let clamped = clamp_f32(freq_hz, 0.01, sample_rate_hz * 0.49);
    exp_f32(-TAU * clamped / sample_rate_hz)
}

fn rc_coeff(tau_ms: f32, sample_rate_hz: f32) -> f32 {
    let tau_s = max_f32(tau_ms * 0.001, 0.000_05);
    exp_f32(-1.0 / (tau_s * sample_rate_hz))
}

#[cfg(test)]
pub fn core_pi() -> f32 {
    core::f32::consts::PI
}

#[cfg(test)]
mod tests;
