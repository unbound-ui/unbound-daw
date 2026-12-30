use assert_no_alloc::assert_no_alloc;
use core::f32::consts::TAU;

use super::{
    HEARING_RT_BAND_COUNT, HEARING_RT_DENORMAL_FLOOR, HEARING_RT_SAFETY_CEILING,
    HearingIntelligibilityRtProcessor, HearingRtDspError, HearingRtMode, HearingRtRuntimeParams,
    RtAdDuckingParam, RtTinnitusNotchParam, RtWdrcBandParam, db_to_linear_clamped,
    linear_to_db_floor, sanitize_rt_sample,
};

const SAMPLE_RATE: f32 = 48_000.0;
const BAND_CENTERS_HZ: [f32; HEARING_RT_BAND_COUNT] = [
    125.0, 250.0, 500.0, 1_000.0, 2_000.0, 4_000.0, 6_000.0, 8_000.0,
];

fn flat_bands() -> [RtWdrcBandParam; HEARING_RT_BAND_COUNT] {
    core::array::from_fn(|idx| RtWdrcBandParam {
        center_hz: BAND_CENTERS_HZ[idx],
        target_gain_db: 0.0,
        compression_ratio: 1.0,
        kneepoint_dbfs: -24.0,
        attack_ms: 10.0,
        release_ms: 100.0,
    })
}

fn default_params(mode: HearingRtMode) -> HearingRtRuntimeParams {
    HearingRtRuntimeParams {
        mode,
        left_bands: flat_bands(),
        right_bands: flat_bands(),
        consonant_boost_db: 0.0,
        tinnitus_notch: RtTinnitusNotchParam {
            enabled: false,
            center_hz: 4_000.0,
            q_factor: 6.0,
            depth_db: 12.0,
        },
        ad_ducking: RtAdDuckingParam {
            ad_active: false,
            duck_depth_db: -12.0,
            attack_ms: 10.0,
            release_ms: 80.0,
        },
        output_ceiling_linear: HEARING_RT_SAFETY_CEILING,
    }
}

fn fill_sine(buffer: &mut [f32], freq_hz: f32, amp: f32, sr: f32, offset: usize) {
    for (idx, sample) in buffer.iter_mut().enumerate() {
        let phase = TAU * freq_hz * ((offset + idx) as f32) / sr;
        *sample = amp * phase.sin();
    }
}

fn rms(buffer: &[f32]) -> f32 {
    if buffer.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0_f64;
    for &sample in buffer {
        sum += f64::from(sample) * f64::from(sample);
    }
    (sum / (buffer.len() as f64)).sqrt() as f32
}

#[test]
fn new_rejects_invalid_sample_rates() {
    assert_eq!(
        HearingIntelligibilityRtProcessor::new(0.0).err(),
        Some(HearingRtDspError::InvalidSampleRate)
    );
    assert_eq!(
        HearingIntelligibilityRtProcessor::new(7_999.0).err(),
        Some(HearingRtDspError::InvalidSampleRate)
    );
    assert_eq!(
        HearingIntelligibilityRtProcessor::new(192_001.0).err(),
        Some(HearingRtDspError::InvalidSampleRate)
    );
    assert_eq!(
        HearingIntelligibilityRtProcessor::new(f32::NAN).err(),
        Some(HearingRtDspError::InvalidSampleRate)
    );
    assert_eq!(
        HearingIntelligibilityRtProcessor::new(f32::INFINITY).err(),
        Some(HearingRtDspError::InvalidSampleRate)
    );
    assert!(HearingIntelligibilityRtProcessor::new(8_000.0).is_ok());
    assert!(HearingIntelligibilityRtProcessor::new(192_000.0).is_ok());
}

#[test]
fn process_rejects_buffer_length_mismatch() -> Result<(), HearingRtDspError> {
    let mut proc = HearingIntelligibilityRtProcessor::new(SAMPLE_RATE)?;
    let params = default_params(HearingRtMode::Bypass);
    let mut left = [0.0_f32; 64];
    let mut right = [0.0_f32; 63];
    let ad = [0.0_f32; 64];
    assert_eq!(
        proc.process_stereo_with_ad_in_place(&mut left, &mut right, &ad, &params),
        Err(HearingRtDspError::BufferLengthMismatch)
    );
    let mut right_ok = [0.0_f32; 64];
    let ad_short = [0.0_f32; 32];
    assert_eq!(
        proc.process_stereo_with_ad_in_place(&mut left, &mut right_ok, &ad_short, &params),
        Err(HearingRtDspError::BufferLengthMismatch)
    );
    Ok(())
}

#[test]
fn process_rejects_non_finite_parameters() -> Result<(), HearingRtDspError> {
    let mut proc = HearingIntelligibilityRtProcessor::new(SAMPLE_RATE)?;
    let mut left = [0.0_f32; 16];
    let mut right = [0.0_f32; 16];
    let ad = [0.0_f32; 16];

    let mut bad_band = default_params(HearingRtMode::HearingAidCompensation);
    bad_band.left_bands[3].target_gain_db = f32::NAN;
    assert_eq!(
        proc.process_stereo_with_ad_in_place(&mut left, &mut right, &ad, &bad_band),
        Err(HearingRtDspError::NonFiniteParameter)
    );

    let mut bad_notch = default_params(HearingRtMode::HearingAidCompensation);
    bad_notch.tinnitus_notch.depth_db = f32::INFINITY;
    assert_eq!(
        proc.process_stereo_with_ad_in_place(&mut left, &mut right, &ad, &bad_notch),
        Err(HearingRtDspError::NonFiniteParameter)
    );

    let mut bad_ceiling = default_params(HearingRtMode::HearingAidCompensation);
    bad_ceiling.output_ceiling_linear = f32::NEG_INFINITY;
    assert_eq!(
        proc.process_stereo_with_ad_in_place(&mut left, &mut right, &ad, &bad_ceiling),
        Err(HearingRtDspError::NonFiniteParameter)
    );
    Ok(())
}

#[test]
fn error_messages_are_chinese() {
    let m1 = HearingRtDspError::InvalidSampleRate.to_string();
    let m2 = HearingRtDspError::BufferLengthMismatch.to_string();
    let m3 = HearingRtDspError::NonFiniteParameter.to_string();
    assert!(m1.contains("采样率"));
    assert!(m2.contains("缓冲长度"));
    assert!(m3.contains("非有限值"));
}

#[test]
fn sanitize_helpers_cover_bounds() {
    assert_eq!(sanitize_rt_sample(f32::NAN), (0.0, true));
    assert_eq!(sanitize_rt_sample(f32::INFINITY), (0.0, true));
    assert_eq!(sanitize_rt_sample(f32::NEG_INFINITY), (0.0, true));
    assert_eq!(sanitize_rt_sample(1.0e-30), (0.0, true));
    assert_eq!(
        sanitize_rt_sample(-HEARING_RT_DENORMAL_FLOOR * 0.5),
        (0.0, true)
    );
    assert_eq!(sanitize_rt_sample(0.25), (0.25, false));
    assert_eq!(sanitize_rt_sample(0.0), (0.0, false));

    assert!((db_to_linear_clamped(0.0) - 1.0).abs() < 1.0e-6);
    assert!((db_to_linear_clamped(-12.0) - 0.25118864).abs() < 1.0e-5);
    assert_eq!(db_to_linear_clamped(-200.0), 0.0);
    assert_eq!(db_to_linear_clamped(f32::NAN), 1.0);
    assert!((linear_to_db_floor(1.0) - 0.0).abs() < 1.0e-4);
    assert!((linear_to_db_floor(0.0) - (-120.0)).abs() < 1.0e-4);
    assert!(linear_to_db_floor(f32::NAN).is_finite());
}

#[test]
fn rt_zero_alloc_128_blocks_of_256() -> Result<(), HearingRtDspError> {
    let mut proc = HearingIntelligibilityRtProcessor::new(SAMPLE_RATE)?;
    let mut params = default_params(HearingRtMode::HearingAidCompensation);
    params.left_bands[4].target_gain_db = 6.0;
    params.right_bands[5].target_gain_db = 8.0;
    params.left_bands[4].compression_ratio = 2.5;
    params.right_bands[5].compression_ratio = 3.0;
    params.consonant_boost_db = 4.0;
    params.tinnitus_notch.enabled = true;
    params.ad_ducking.ad_active = true;

    let mut left = [0.0_f32; 256];
    let mut right = [0.0_f32; 256];
    let mut ad = [0.0_f32; 256];

    let mut result = Ok(Default::default());
    assert_no_alloc(|| {
        for block in 0..128 {
            let offset = block * 256;
            fill_sine(&mut left, 440.0, 0.2, SAMPLE_RATE, offset);
            fill_sine(&mut right, 880.0, 0.2, SAMPLE_RATE, offset);
            fill_sine(&mut ad, 1_500.0, 0.15, SAMPLE_RATE, offset);
            if let Ok(tel) =
                proc.process_stereo_with_ad_in_place(&mut left, &mut right, &ad, &params)
            {
                result = Ok(tel);
            } else {
                result = Err(HearingRtDspError::NonFiniteParameter);
            }
        }
    });
    let tel = result?;
    assert!(tel.left_peak_linear.is_finite());
    assert!(tel.right_peak_linear.is_finite());
    Ok(())
}

#[test]
fn sanitizes_nan_inf_and_denormals_accurately() -> Result<(), HearingRtDspError> {
    let mut proc = HearingIntelligibilityRtProcessor::new(SAMPLE_RATE)?;
    let params = default_params(HearingRtMode::HearingAidCompensation);
    let mut left = [f32::NAN, f32::INFINITY, 1.0e-30, 0.2, -0.2, 0.0, 0.1, -0.1];
    let mut right = [0.1, f32::NEG_INFINITY, -1.0e-30, 0.1, 0.0, 0.0, 0.0, 0.0];
    let ad = [0.0, 0.0, 0.0, f32::NAN, 0.0, 0.0, 0.0, 0.0];

    let tel = proc.process_stereo_with_ad_in_place(&mut left, &mut right, &ad, &params)?;
    assert_eq!(tel.sanitized_samples, 6);
    for &sample in left.iter().chain(right.iter()) {
        assert!(sample.is_finite());
        assert!(sample == 0.0 || sample.abs() >= HEARING_RT_DENORMAL_FLOOR);
    }
    Ok(())
}

#[test]
fn bypass_mode_matches_sanitized_input() -> Result<(), HearingRtDspError> {
    let mut proc = HearingIntelligibilityRtProcessor::new(SAMPLE_RATE)?;
    let params = default_params(HearingRtMode::Bypass);
    let mut left = [0.0_f32; 256];
    let mut right = [0.0_f32; 256];
    let ad = [0.0_f32; 256];
    fill_sine(&mut left, 1_000.0, 0.35, SAMPLE_RATE, 0);
    fill_sine(&mut right, 500.0, 0.25, SAMPLE_RATE, 0);
    let orig_l = left;
    let orig_r = right;

    proc.process_stereo_with_ad_in_place(&mut left, &mut right, &ad, &params)?;
    for idx in 0..256 {
        assert!((left[idx] - orig_l[idx]).abs() <= 1.0e-6);
        assert!((right[idx] - orig_r[idx]).abs() <= 1.0e-6);
    }
    Ok(())
}

#[test]
fn ad_ducking_converges_to_target_depth_without_clicks() -> Result<(), HearingRtDspError> {
    let mut proc = HearingIntelligibilityRtProcessor::new(SAMPLE_RATE)?;
    let mut params = default_params(HearingRtMode::HearingAidCompensation);
    params.ad_ducking = RtAdDuckingParam {
        ad_active: true,
        duck_depth_db: -12.0,
        attack_ms: 10.0,
        release_ms: 80.0,
    };

    let mut left = [0.5_f32; 256];
    let mut right = [0.5_f32; 256];
    let ad = [0.0_f32; 256];
    let mut max_step = 0.0_f32;
    let mut prev = 0.5_f32;
    let mut last_duck_db = 0.0_f32;

    for _ in 0..32 {
        left.fill(0.5);
        right.fill(0.5);
        let tel = proc.process_stereo_with_ad_in_place(&mut left, &mut right, &ad, &params)?;
        for &sample in &left {
            let step = (sample - prev).abs();
            if step > max_step {
                max_step = step;
            }
            prev = sample;
        }
        last_duck_db = tel.applied_ducking_db;
    }

    assert!((last_duck_db - (-12.0)).abs() <= 0.5);
    assert!(max_step <= 0.05);
    Ok(())
}

#[test]
fn tinnitus_notch_attenuates_target_frequency() -> Result<(), HearingRtDspError> {
    let target_hz = 4_000.0;
    let mut proc_off = HearingIntelligibilityRtProcessor::new(SAMPLE_RATE)?;
    let mut proc_on = HearingIntelligibilityRtProcessor::new(SAMPLE_RATE)?;

    let params_off = default_params(HearingRtMode::HearingAidCompensation);
    let mut params_on = default_params(HearingRtMode::HearingAidCompensation);
    params_on.tinnitus_notch = RtTinnitusNotchParam {
        enabled: true,
        center_hz: target_hz,
        q_factor: 6.0,
        depth_db: 12.0,
    };

    let ad = [0.0_f32; 512];
    let mut rms_off = 0.0_f32;
    let mut rms_on = 0.0_f32;

    for block in 0..8 {
        let mut l_off = [0.0_f32; 512];
        let mut r_off = [0.0_f32; 512];
        fill_sine(&mut l_off, target_hz, 0.3, SAMPLE_RATE, block * 512);
        fill_sine(&mut r_off, target_hz, 0.3, SAMPLE_RATE, block * 512);
        let mut l_on = l_off;
        let mut r_on = r_off;
        proc_off.process_stereo_with_ad_in_place(&mut l_off, &mut r_off, &ad, &params_off)?;
        proc_on.process_stereo_with_ad_in_place(&mut l_on, &mut r_on, &ad, &params_on)?;
        rms_off = rms(&l_off);
        rms_on = rms(&l_on);
    }

    let atten_db = linear_to_db_floor(rms_on) - linear_to_db_floor(rms_off);
    assert!(atten_db <= -6.0);
    Ok(())
}

#[test]
fn output_ceiling_limiter_clamps_overloaded_signal() -> Result<(), HearingRtDspError> {
    let mut proc = HearingIntelligibilityRtProcessor::new(SAMPLE_RATE)?;
    let ceiling = 0.5_f32;
    let mut params = default_params(HearingRtMode::HearingAidCompensation);
    params.output_ceiling_linear = ceiling;

    let mut left = [1.8_f32; 128];
    let mut right = [-2.2_f32; 128];
    let ad = [0.4_f32; 128];

    let tel = proc.process_stereo_with_ad_in_place(&mut left, &mut right, &ad, &params)?;
    assert!(tel.limiter_engaged);
    assert!(tel.left_peak_linear <= ceiling + 1.0e-4);
    assert!(tel.right_peak_linear <= ceiling + 1.0e-4);
    for &sample in left.iter().chain(right.iter()) {
        assert!(sample.abs() <= ceiling + 1.0e-4);
    }
    Ok(())
}

#[test]
fn hearing_loss_simulation_attenuates_high_frequencies() -> Result<(), HearingRtDspError> {
    let mut proc = HearingIntelligibilityRtProcessor::new(SAMPLE_RATE)?;
    let mut params = default_params(HearingRtMode::HearingLossSimulation);
    params.left_bands[5].target_gain_db = 18.0;
    params.right_bands[5].target_gain_db = 18.0;

    let ad = [0.0_f32; 512];
    let mut in_rms = 0.0_f32;
    let mut out_rms = 0.0_f32;
    for block in 0..8 {
        let mut left = [0.0_f32; 512];
        let mut right = [0.0_f32; 512];
        fill_sine(&mut left, 4_000.0, 0.3, SAMPLE_RATE, block * 512);
        fill_sine(&mut right, 4_000.0, 0.3, SAMPLE_RATE, block * 512);
        in_rms = rms(&left);
        proc.process_stereo_with_ad_in_place(&mut left, &mut right, &ad, &params)?;
        out_rms = rms(&left);
    }
    let delta_db = linear_to_db_floor(out_rms) - linear_to_db_floor(in_rms);
    assert!(delta_db < -8.0);
    Ok(())
}

#[test]
fn consonant_boost_increases_high_frequency_energy() -> Result<(), HearingRtDspError> {
    let mut proc_flat = HearingIntelligibilityRtProcessor::new(SAMPLE_RATE)?;
    let mut proc_boost = HearingIntelligibilityRtProcessor::new(SAMPLE_RATE)?;
    let params_flat = default_params(HearingRtMode::HearingAidCompensation);
    let mut params_boost = default_params(HearingRtMode::HearingAidCompensation);
    params_boost.consonant_boost_db = 6.0;

    let ad = [0.0_f32; 512];
    let mut flat_rms = 0.0_f32;
    let mut boost_rms = 0.0_f32;
    for block in 0..6 {
        let mut l_flat = [0.0_f32; 512];
        let mut r_flat = [0.0_f32; 512];
        fill_sine(&mut l_flat, 3_500.0, 0.2, SAMPLE_RATE, block * 512);
        fill_sine(&mut r_flat, 3_500.0, 0.2, SAMPLE_RATE, block * 512);
        let mut l_boost = l_flat;
        let mut r_boost = r_flat;
        proc_flat.process_stereo_with_ad_in_place(&mut l_flat, &mut r_flat, &ad, &params_flat)?;
        proc_boost.process_stereo_with_ad_in_place(
            &mut l_boost,
            &mut r_boost,
            &ad,
            &params_boost,
        )?;
        flat_rms = rms(&l_flat);
        boost_rms = rms(&l_boost);
    }
    assert!(boost_rms > flat_rms * 1.2);
    Ok(())
}

#[test]
fn reset_restores_clean_state_and_unity_duck_gain() -> Result<(), HearingRtDspError> {
    let mut proc = HearingIntelligibilityRtProcessor::new(SAMPLE_RATE)?;
    let mut params = default_params(HearingRtMode::HearingAidCompensation);
    params.ad_ducking.ad_active = true;
    params.tinnitus_notch.enabled = true;

    let mut left = [0.4_f32; 256];
    let mut right = [0.4_f32; 256];
    let ad = [0.0_f32; 256];
    for _ in 0..10 {
        proc.process_stereo_with_ad_in_place(&mut left, &mut right, &ad, &params)?;
    }

    proc.reset();
    let empty_l: &mut [f32] = &mut [];
    let empty_r: &mut [f32] = &mut [];
    let empty_ad: &[f32] = &[];
    let tel = proc.process_stereo_with_ad_in_place(empty_l, empty_r, empty_ad, &params)?;
    assert!((tel.applied_ducking_db - 0.0).abs() < 1.0e-4);
    Ok(())
}

#[test]
fn telemetry_reports_speech_and_background_snr() -> Result<(), HearingRtDspError> {
    let mut proc = HearingIntelligibilityRtProcessor::new(SAMPLE_RATE)?;
    let params = default_params(HearingRtMode::HearingAidCompensation);
    let mut left = [0.0_f32; 1_024];
    let mut right = [0.0_f32; 1_024];
    let mut ad = [0.0_f32; 1_024];
    fill_sine(&mut left, 400.0, 0.05, SAMPLE_RATE, 0);
    fill_sine(&mut right, 400.0, 0.05, SAMPLE_RATE, 0);
    fill_sine(&mut ad, 1_200.0, 0.2, SAMPLE_RATE, 0);

    let tel = proc.process_stereo_with_ad_in_place(&mut left, &mut right, &ad, &params)?;
    assert!((tel.estimated_snr_db - 12.04).abs() < 0.5);
    assert!(tel.speech_band_rms_db > tel.background_rms_db);
    Ok(())
}
