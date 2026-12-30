use super::CalibrationDspError;
use super::biquad::{
    BiquadCoeffs, CalibrationBandSpec, MAX_CASCADE_BANDS, design_biquad_coeffs,
    process_biquad_df2t, sample_magnitude_db, sanitize_f32, validate_sample_rate,
};
use super::fractional_delay::{FractionalDelayLine, MAX_DELAY_SAMPLES};

pub const SAFETY_CEILING_LINEAR: f32 = 0.999;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelAlignmentParams {
    pub delay_samples: f32,
    pub phase_invert: bool,
    pub trim_linear: f32,
}

impl ChannelAlignmentParams {
    pub const fn unity() -> Self {
        Self {
            delay_samples: 0.0,
            phase_invert: false,
            trim_linear: 1.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CalibrationEngineConfig {
    pub sample_rate_hz: f32,
    pub preamp_linear: f32,
    pub global_bypass: bool,
    pub safety_limiter_enabled: bool,
    pub left_alignment: ChannelAlignmentParams,
    pub right_alignment: ChannelAlignmentParams,
    pub band_count: usize,
    pub bands: [CalibrationBandSpec; MAX_CASCADE_BANDS],
}

impl CalibrationEngineConfig {
    pub fn flat(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            preamp_linear: 1.0,
            global_bypass: false,
            safety_limiter_enabled: true,
            left_alignment: ChannelAlignmentParams::unity(),
            right_alignment: ChannelAlignmentParams::unity(),
            band_count: 0,
            bands: [CalibrationBandSpec::bypass(); MAX_CASCADE_BANDS],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CalibrationBlockTelemetry {
    pub peak_in: f32,
    pub peak_out: f32,
    pub sanitized_count: u32,
    pub limited_samples: u32,
}

#[derive(Debug, Clone)]
pub struct HeadphoneEqCompensationEngine {
    sample_rate_hz: f32,
    preamp_linear: f32,
    global_bypass: bool,
    safety_limiter_enabled: bool,
    left_alignment: ChannelAlignmentParams,
    right_alignment: ChannelAlignmentParams,
    band_count: usize,
    coeffs: [BiquadCoeffs; MAX_CASCADE_BANDS],
    left_z1: [f32; MAX_CASCADE_BANDS],
    left_z2: [f32; MAX_CASCADE_BANDS],
    right_z1: [f32; MAX_CASCADE_BANDS],
    right_z2: [f32; MAX_CASCADE_BANDS],
    left_delay: FractionalDelayLine,
    right_delay: FractionalDelayLine,
}

pub type AcousticCalibrationEngine = HeadphoneEqCompensationEngine;

fn validate_alignment(params: ChannelAlignmentParams) -> Result<(), CalibrationDspError> {
    if !params.delay_samples.is_finite() || !params.trim_linear.is_finite() {
        return Err(CalibrationDspError::NonFiniteParameter);
    }
    if params.delay_samples < 0.0 || params.delay_samples >= MAX_DELAY_SAMPLES as f32 {
        return Err(CalibrationDspError::DelayOutOfRange {
            actual: params.delay_samples,
            max: MAX_DELAY_SAMPLES - 1,
        });
    }
    Ok(())
}

fn compile_config(
    config: &CalibrationEngineConfig,
) -> Result<[BiquadCoeffs; MAX_CASCADE_BANDS], CalibrationDspError> {
    let sr = validate_sample_rate(config.sample_rate_hz)?;
    if !config.preamp_linear.is_finite() {
        return Err(CalibrationDspError::NonFiniteParameter);
    }
    if config.band_count > MAX_CASCADE_BANDS {
        return Err(CalibrationDspError::InvalidBandCount(config.band_count));
    }
    validate_alignment(config.left_alignment)?;
    validate_alignment(config.right_alignment)?;

    let mut compiled = [BiquadCoeffs::identity(); MAX_CASCADE_BANDS];
    for (idx, slot) in compiled.iter_mut().enumerate().take(config.band_count) {
        let designed = design_biquad_coeffs(config.bands[idx], sr).map_err(|err| match err {
            CalibrationDspError::InvalidFilterSpec(_) => {
                CalibrationDspError::InvalidFilterSpec(idx)
            }
            other => other,
        })?;
        *slot = designed;
    }
    Ok(compiled)
}

#[inline]
fn apply_safety_limiter(value: f32, enabled: bool) -> (f32, bool) {
    if !enabled {
        return (value, false);
    }
    if value > SAFETY_CEILING_LINEAR {
        (SAFETY_CEILING_LINEAR, true)
    } else if value < -SAFETY_CEILING_LINEAR {
        (-SAFETY_CEILING_LINEAR, true)
    } else {
        (value, false)
    }
}

impl HeadphoneEqCompensationEngine {
    pub fn try_new(config: &CalibrationEngineConfig) -> Result<Self, CalibrationDspError> {
        let coeffs = compile_config(config)?;
        Ok(Self {
            sample_rate_hz: config.sample_rate_hz,
            preamp_linear: config.preamp_linear,
            global_bypass: config.global_bypass,
            safety_limiter_enabled: config.safety_limiter_enabled,
            left_alignment: config.left_alignment,
            right_alignment: config.right_alignment,
            band_count: config.band_count,
            coeffs,
            left_z1: [0.0; MAX_CASCADE_BANDS],
            left_z2: [0.0; MAX_CASCADE_BANDS],
            right_z1: [0.0; MAX_CASCADE_BANDS],
            right_z2: [0.0; MAX_CASCADE_BANDS],
            left_delay: FractionalDelayLine::new(),
            right_delay: FractionalDelayLine::new(),
        })
    }

    pub fn apply_config(
        &mut self,
        config: &CalibrationEngineConfig,
    ) -> Result<(), CalibrationDspError> {
        let coeffs = compile_config(config)?;
        self.sample_rate_hz = config.sample_rate_hz;
        self.preamp_linear = config.preamp_linear;
        self.global_bypass = config.global_bypass;
        self.safety_limiter_enabled = config.safety_limiter_enabled;
        self.left_alignment = config.left_alignment;
        self.right_alignment = config.right_alignment;
        self.band_count = config.band_count;
        self.coeffs = coeffs;
        Ok(())
    }

    pub fn reset_state(&mut self) {
        self.left_z1.fill(0.0);
        self.left_z2.fill(0.0);
        self.right_z1.fill(0.0);
        self.right_z2.fill(0.0);
        self.left_delay.reset();
        self.right_delay.reset();
    }

    pub fn active_coeffs(&self) -> &[BiquadCoeffs] {
        &self.coeffs[..self.band_count]
    }

    pub fn sample_response_db(&self, freq_hz: f32) -> f32 {
        if self.global_bypass {
            return 0.0;
        }
        sample_magnitude_db(self.active_coeffs(), freq_hz, self.sample_rate_hz)
    }

    pub fn process_sample_pair(&mut self, left: f32, right: f32) -> (f32, f32, bool, bool) {
        let (clean_l, san_l_in) = sanitize_f32(left);
        let (clean_r, san_r_in) = sanitize_f32(right);
        let mut sanitized = san_l_in || san_r_in;

        if self.global_bypass {
            return (clean_l, clean_r, sanitized, false);
        }

        let mut acc_l = clean_l * self.preamp_linear;
        let mut acc_r = clean_r * self.preamp_linear;

        for idx in 0..self.band_count {
            let (next_l, sl) = process_biquad_df2t(
                acc_l,
                &self.coeffs[idx],
                &mut self.left_z1[idx],
                &mut self.left_z2[idx],
            );
            let (next_r, sr) = process_biquad_df2t(
                acc_r,
                &self.coeffs[idx],
                &mut self.right_z1[idx],
                &mut self.right_z2[idx],
            );
            acc_l = next_l;
            acc_r = next_r;
            sanitized = sanitized || sl || sr;
        }

        let (del_l, s_del_l) = self
            .left_delay
            .process_sample(acc_l, self.left_alignment.delay_samples);
        let (del_r, s_del_r) = self
            .right_delay
            .process_sample(acc_r, self.right_alignment.delay_samples);
        sanitized = sanitized || s_del_l || s_del_r;

        let inv_l = if self.left_alignment.phase_invert {
            -1.0
        } else {
            1.0
        };
        let inv_r = if self.right_alignment.phase_invert {
            -1.0
        } else {
            1.0
        };

        let (post_l, s_post_l) = sanitize_f32(del_l * inv_l * self.left_alignment.trim_linear);
        let (post_r, s_post_r) = sanitize_f32(del_r * inv_r * self.right_alignment.trim_linear);
        sanitized = sanitized || s_post_l || s_post_r;

        let (out_l, lim_l) = apply_safety_limiter(post_l, self.safety_limiter_enabled);
        let (out_r, lim_r) = apply_safety_limiter(post_r, self.safety_limiter_enabled);

        (out_l, out_r, sanitized, lim_l || lim_r)
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<CalibrationBlockTelemetry, CalibrationDspError> {
        if left.len() != right.len() {
            return Err(CalibrationDspError::BlockLengthMismatch {
                left: left.len(),
                right: right.len(),
            });
        }
        let mut telemetry = CalibrationBlockTelemetry::default();
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let in_l = *l;
            let in_r = *r;
            if in_l.is_finite() {
                telemetry.peak_in = telemetry.peak_in.max(in_l.abs());
            }
            if in_r.is_finite() {
                telemetry.peak_in = telemetry.peak_in.max(in_r.abs());
            }

            let (out_l, out_r, sanitized, limited) = self.process_sample_pair(in_l, in_r);
            *l = out_l;
            *r = out_r;

            telemetry.peak_out = telemetry.peak_out.max(out_l.abs()).max(out_r.abs());
            if sanitized {
                telemetry.sanitized_count = telemetry.sanitized_count.saturating_add(1);
            }
            if limited {
                telemetry.limited_samples = telemetry.limited_samples.saturating_add(1);
            }
        }
        Ok(telemetry)
    }
}
