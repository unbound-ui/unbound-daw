use thiserror::Error;

use crate::hearing_intelligibility_rt_dsp::ducking::step_duck_gain;
use crate::hearing_intelligibility_rt_dsp::notch::build_tinnitus_notch_coeffs;
use crate::hearing_intelligibility_rt_dsp::sanitize::{
    HEARING_RT_SAFETY_CEILING, linear_to_db_floor, sanitize_rt_sample,
};
use crate::hearing_intelligibility_rt_dsp::wdrc::{process_consonant_boost, process_wdrc_chain};

pub const HEARING_RT_BAND_COUNT: usize = 8;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 192_000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HearingRtMode {
    Bypass,
    HearingLossSimulation,
    HearingAidCompensation,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RtWdrcBandParam {
    pub center_hz: f32,
    pub target_gain_db: f32,
    pub compression_ratio: f32,
    pub kneepoint_dbfs: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RtTinnitusNotchParam {
    pub enabled: bool,
    pub center_hz: f32,
    pub q_factor: f32,
    pub depth_db: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RtAdDuckingParam {
    pub ad_active: bool,
    pub duck_depth_db: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HearingRtRuntimeParams {
    pub mode: HearingRtMode,
    pub left_bands: [RtWdrcBandParam; HEARING_RT_BAND_COUNT],
    pub right_bands: [RtWdrcBandParam; HEARING_RT_BAND_COUNT],
    pub consonant_boost_db: f32,
    pub tinnitus_notch: RtTinnitusNotchParam,
    pub ad_ducking: RtAdDuckingParam,
    pub output_ceiling_linear: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct HearingRtTelemetry {
    pub left_peak_linear: f32,
    pub right_peak_linear: f32,
    pub applied_ducking_db: f32,
    pub speech_band_rms_db: f32,
    pub background_rms_db: f32,
    pub estimated_snr_db: f32,
    pub limiter_engaged: bool,
    pub sanitized_samples: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum HearingRtDspError {
    #[error("采样率必须有限且位于 8000..=192000 Hz")]
    InvalidSampleRate,
    #[error("左右声道或口述旁白缓冲长度不一致")]
    BufferLengthMismatch,
    #[error("实时参数包含非有限值")]
    NonFiniteParameter,
}

pub struct HearingIntelligibilityRtProcessor {
    sample_rate_hz: f32,
    left_env: [f32; HEARING_RT_BAND_COUNT],
    right_env: [f32; HEARING_RT_BAND_COUNT],
    left_band_z1: [f32; HEARING_RT_BAND_COUNT],
    left_band_z2: [f32; HEARING_RT_BAND_COUNT],
    right_band_z1: [f32; HEARING_RT_BAND_COUNT],
    right_band_z2: [f32; HEARING_RT_BAND_COUNT],
    notch_l_z1: f32,
    notch_l_z2: f32,
    notch_r_z1: f32,
    notch_r_z2: f32,
    consonant_l_z1: f32,
    consonant_r_z1: f32,
    duck_gain_linear: f32,
}

fn band_params_finite(bands: &[RtWdrcBandParam; HEARING_RT_BAND_COUNT]) -> bool {
    for band in bands {
        if !band.center_hz.is_finite()
            || !band.target_gain_db.is_finite()
            || !band.compression_ratio.is_finite()
            || !band.kneepoint_dbfs.is_finite()
            || !band.attack_ms.is_finite()
            || !band.release_ms.is_finite()
        {
            return false;
        }
    }
    true
}

fn validate_runtime_params(params: &HearingRtRuntimeParams) -> Result<(), HearingRtDspError> {
    if !band_params_finite(&params.left_bands)
        || !band_params_finite(&params.right_bands)
        || !params.consonant_boost_db.is_finite()
        || !params.tinnitus_notch.center_hz.is_finite()
        || !params.tinnitus_notch.q_factor.is_finite()
        || !params.tinnitus_notch.depth_db.is_finite()
        || !params.ad_ducking.duck_depth_db.is_finite()
        || !params.ad_ducking.attack_ms.is_finite()
        || !params.ad_ducking.release_ms.is_finite()
        || !params.output_ceiling_linear.is_finite()
    {
        return Err(HearingRtDspError::NonFiniteParameter);
    }
    Ok(())
}

impl HearingIntelligibilityRtProcessor {
    pub fn new(sample_rate_hz: f32) -> Result<Self, HearingRtDspError> {
        if !sample_rate_hz.is_finite()
            || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
        {
            return Err(HearingRtDspError::InvalidSampleRate);
        }
        Ok(Self {
            sample_rate_hz,
            left_env: [0.0; HEARING_RT_BAND_COUNT],
            right_env: [0.0; HEARING_RT_BAND_COUNT],
            left_band_z1: [0.0; HEARING_RT_BAND_COUNT],
            left_band_z2: [0.0; HEARING_RT_BAND_COUNT],
            right_band_z1: [0.0; HEARING_RT_BAND_COUNT],
            right_band_z2: [0.0; HEARING_RT_BAND_COUNT],
            notch_l_z1: 0.0,
            notch_l_z2: 0.0,
            notch_r_z1: 0.0,
            notch_r_z2: 0.0,
            consonant_l_z1: 0.0,
            consonant_r_z1: 0.0,
            duck_gain_linear: 1.0,
        })
    }

    pub fn reset(&mut self) {
        self.left_env = [0.0; HEARING_RT_BAND_COUNT];
        self.right_env = [0.0; HEARING_RT_BAND_COUNT];
        self.left_band_z1 = [0.0; HEARING_RT_BAND_COUNT];
        self.left_band_z2 = [0.0; HEARING_RT_BAND_COUNT];
        self.right_band_z1 = [0.0; HEARING_RT_BAND_COUNT];
        self.right_band_z2 = [0.0; HEARING_RT_BAND_COUNT];
        self.notch_l_z1 = 0.0;
        self.notch_l_z2 = 0.0;
        self.notch_r_z1 = 0.0;
        self.notch_r_z2 = 0.0;
        self.consonant_l_z1 = 0.0;
        self.consonant_r_z1 = 0.0;
        self.duck_gain_linear = 1.0;
    }

    pub fn process_stereo_with_ad_in_place(
        &mut self,
        program_left: &mut [f32],
        program_right: &mut [f32],
        ad_narration: &[f32],
        params: &HearingRtRuntimeParams,
    ) -> Result<HearingRtTelemetry, HearingRtDspError> {
        let len = program_left.len();
        if program_right.len() != len || ad_narration.len() != len {
            return Err(HearingRtDspError::BufferLengthMismatch);
        }
        validate_runtime_params(params)?;

        if len == 0 {
            let applied_ducking_db = linear_to_db_floor(self.duck_gain_linear);
            let floor_db = linear_to_db_floor(0.0);
            return Ok(HearingRtTelemetry {
                applied_ducking_db,
                speech_band_rms_db: floor_db,
                background_rms_db: floor_db,
                estimated_snr_db: 0.0,
                ..HearingRtTelemetry::default()
            });
        }

        let ceiling = params
            .output_ceiling_linear
            .clamp(0.0, HEARING_RT_SAFETY_CEILING);
        let notch_coeffs = build_tinnitus_notch_coeffs(self.sample_rate_hz, &params.tinnitus_notch);
        let mut telemetry = HearingRtTelemetry::default();
        let mut bg_sq_sum = 0.0_f64;
        let mut speech_sq_sum = 0.0_f64;

        for idx in 0..len {
            let (in_l, bad_l) = sanitize_rt_sample(program_left[idx]);
            let (in_r, bad_r) = sanitize_rt_sample(program_right[idx]);
            let (in_ad, bad_ad) = sanitize_rt_sample(ad_narration[idx]);
            let sanitized_count = u32::from(bad_l) + u32::from(bad_r) + u32::from(bad_ad);
            telemetry.sanitized_samples =
                telemetry.sanitized_samples.saturating_add(sanitized_count);

            let (mut out_l, mut out_r) = if params.mode == HearingRtMode::Bypass {
                let mix_l = in_l + in_ad;
                let mix_r = in_r + in_ad;
                let bg_mid = 0.5_f64 * (f64::from(in_l) + f64::from(in_r));
                bg_sq_sum += bg_mid * bg_mid;
                speech_sq_sum += f64::from(in_ad) * f64::from(in_ad);
                (mix_l, mix_r)
            } else {
                self.duck_gain_linear = step_duck_gain(
                    self.duck_gain_linear,
                    self.sample_rate_hz,
                    &params.ad_ducking,
                );
                let ducked_l = in_l * self.duck_gain_linear;
                let ducked_r = in_r * self.duck_gain_linear;

                let bg_mid = 0.5_f64 * (f64::from(ducked_l) + f64::from(ducked_r));
                bg_sq_sum += bg_mid * bg_mid;
                speech_sq_sum += f64::from(in_ad) * f64::from(in_ad);

                let wdrc_l = process_wdrc_chain(
                    ducked_l,
                    self.sample_rate_hz,
                    params.mode,
                    &params.left_bands,
                    &mut self.left_env,
                    &mut self.left_band_z1,
                    &mut self.left_band_z2,
                );
                let wdrc_r = process_wdrc_chain(
                    ducked_r,
                    self.sample_rate_hz,
                    params.mode,
                    &params.right_bands,
                    &mut self.right_env,
                    &mut self.right_band_z1,
                    &mut self.right_band_z2,
                );

                let boost_l = process_consonant_boost(
                    wdrc_l,
                    self.sample_rate_hz,
                    params.mode,
                    params.consonant_boost_db,
                    &mut self.consonant_l_z1,
                );
                let boost_r = process_consonant_boost(
                    wdrc_r,
                    self.sample_rate_hz,
                    params.mode,
                    params.consonant_boost_db,
                    &mut self.consonant_r_z1,
                );

                let notched_l = if params.tinnitus_notch.enabled {
                    notch_coeffs.process(boost_l, &mut self.notch_l_z1, &mut self.notch_l_z2)
                } else {
                    boost_l
                };
                let notched_r = if params.tinnitus_notch.enabled {
                    notch_coeffs.process(boost_r, &mut self.notch_r_z1, &mut self.notch_r_z2)
                } else {
                    boost_r
                };

                (notched_l + in_ad, notched_r + in_ad)
            };

            let (clean_out_l, post_bad_l) = sanitize_rt_sample(out_l);
            let (clean_out_r, post_bad_r) = sanitize_rt_sample(out_r);
            telemetry.sanitized_samples = telemetry
                .sanitized_samples
                .saturating_add(u32::from(post_bad_l) + u32::from(post_bad_r));
            out_l = clean_out_l;
            out_r = clean_out_r;

            if params.mode != HearingRtMode::Bypass {
                if out_l.abs() > ceiling {
                    out_l = out_l.clamp(-ceiling, ceiling);
                    telemetry.limiter_engaged = true;
                }
                if out_r.abs() > ceiling {
                    out_r = out_r.clamp(-ceiling, ceiling);
                    telemetry.limiter_engaged = true;
                }
            } else {
                if out_l.abs() > HEARING_RT_SAFETY_CEILING && in_ad != 0.0 {
                    out_l = out_l.clamp(-ceiling, ceiling);
                    telemetry.limiter_engaged = true;
                }
                if out_r.abs() > HEARING_RT_SAFETY_CEILING && in_ad != 0.0 {
                    out_r = out_r.clamp(-ceiling, ceiling);
                    telemetry.limiter_engaged = true;
                }
            }

            program_left[idx] = out_l;
            program_right[idx] = out_r;

            telemetry.left_peak_linear = telemetry.left_peak_linear.max(out_l.abs());
            telemetry.right_peak_linear = telemetry.right_peak_linear.max(out_r.abs());
        }

        let inv_len = 1.0_f64 / (len as f64);
        let bg_rms = (bg_sq_sum * inv_len).sqrt() as f32;
        let speech_rms = (speech_sq_sum * inv_len).sqrt() as f32;
        telemetry.applied_ducking_db = linear_to_db_floor(self.duck_gain_linear);
        telemetry.background_rms_db = linear_to_db_floor(bg_rms);
        telemetry.speech_band_rms_db = linear_to_db_floor(speech_rms);
        telemetry.estimated_snr_db = telemetry.speech_band_rms_db - telemetry.background_rms_db;

        Ok(telemetry)
    }
}
