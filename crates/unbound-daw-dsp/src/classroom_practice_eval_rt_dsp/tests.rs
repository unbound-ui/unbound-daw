use assert_no_alloc::assert_no_alloc;
use std::f32::consts::TAU;

use super::{
    AuditionSource, ClassroomPracticeEvalDsp, MAX_EVAL_BLOCK_FRAMES, PracticeEvalConfig,
    PracticeEvalDspError,
};

fn make_sine_block(freq_hz: f32, sample_rate_hz: f32, amp: f32, frames: usize) -> Vec<f32> {
    (0..frames)
        .map(|i| amp * (TAU * freq_hz * (i as f32) / sample_rate_hz).sin())
        .collect()
}

#[test]
fn rejects_invalid_sample_rate_and_parameters() {
    let low_sr = PracticeEvalConfig {
        sample_rate_hz: 4_000.0,
        ..PracticeEvalConfig::default()
    };
    assert_eq!(
        ClassroomPracticeEvalDsp::new(low_sr).err(),
        Some(PracticeEvalDspError::InvalidSampleRate)
    );

    let nan_sr = PracticeEvalConfig {
        sample_rate_hz: f32::NAN,
        ..PracticeEvalConfig::default()
    };
    assert_eq!(
        ClassroomPracticeEvalDsp::new(nan_sr).err(),
        Some(PracticeEvalDspError::InvalidSampleRate)
    );

    let bad_onset = PracticeEvalConfig {
        onset_sensitivity: 1.5,
        ..PracticeEvalConfig::default()
    };
    assert_eq!(
        ClassroomPracticeEvalDsp::new(bad_onset).err(),
        Some(PracticeEvalDspError::InvalidConfigParameter)
    );

    let bad_pitch = PracticeEvalConfig {
        pitch_tolerance_cents: 0.0,
        ..PracticeEvalConfig::default()
    };
    assert_eq!(
        ClassroomPracticeEvalDsp::new(bad_pitch).err(),
        Some(PracticeEvalDspError::InvalidConfigParameter)
    );

    let bad_xfade = PracticeEvalConfig {
        xfade_ms: -1.0,
        ..PracticeEvalConfig::default()
    };
    assert_eq!(
        ClassroomPracticeEvalDsp::new(bad_xfade).err(),
        Some(PracticeEvalDspError::InvalidConfigParameter)
    );
}

#[test]
fn rejects_mismatched_and_oversized_blocks() -> Result<(), PracticeEvalDspError> {
    let mut dsp = ClassroomPracticeEvalDsp::new(PracticeEvalConfig::default())?;
    let a = [0.0_f32; 128];
    let b = [0.0_f32; 64];
    let mut out_l = [0.0_f32; 128];
    let mut out_r = [0.0_f32; 128];

    assert_eq!(
        dsp.process_stereo(&a, &b, &a, &a, &mut out_l, &mut out_r),
        Err(PracticeEvalDspError::BlockSizeMismatch)
    );

    let big = vec![0.0_f32; MAX_EVAL_BLOCK_FRAMES + 1];
    let mut big_out_l = vec![0.0_f32; MAX_EVAL_BLOCK_FRAMES + 1];
    let mut big_out_r = vec![0.0_f32; MAX_EVAL_BLOCK_FRAMES + 1];
    assert_eq!(
        dsp.process_stereo(&big, &big, &big, &big, &mut big_out_l, &mut big_out_r),
        Err(PracticeEvalDspError::BlockTooLarge)
    );
    Ok(())
}

#[test]
fn process_stereo_is_zero_alloc_under_assert_no_alloc() -> Result<(), PracticeEvalDspError> {
    let cfg = PracticeEvalConfig::default();
    let mut dsp = ClassroomPracticeEvalDsp::new(cfg)?;
    let sig = make_sine_block(440.0, cfg.sample_rate_hz, 0.5, 512);
    let mut out_l = [0.0_f32; 512];
    let mut out_r = [0.0_f32; 512];

    let telemetry =
        assert_no_alloc(|| dsp.process_stereo(&sig, &sig, &sig, &sig, &mut out_l, &mut out_r))?;
    assert!(telemetry.composite_score_0_100.is_finite());
    assert!(!telemetry.non_finite_input_sanitized);
    Ok(())
}

#[test]
fn sanitizes_nan_inf_and_subnormal_inputs() -> Result<(), PracticeEvalDspError> {
    let mut dsp = ClassroomPracticeEvalDsp::new(PracticeEvalConfig::default())?;
    let mut ref_l = [0.2_f32; 128];
    let mut ref_r = [0.2_f32; 128];
    let mut stu_l = [0.2_f32; 128];
    let mut stu_r = [0.2_f32; 128];
    let mut out_l = [0.0_f32; 128];
    let mut out_r = [0.0_f32; 128];

    ref_l[0] = f32::NAN;
    ref_r[1] = f32::INFINITY;
    stu_l[2] = f32::NEG_INFINITY;
    stu_r[3] = 1.0e-30;
    stu_l[4] = 1.0e-40;

    let telemetry = dsp.process_stereo(&ref_l, &ref_r, &stu_l, &stu_r, &mut out_l, &mut out_r)?;
    assert!(telemetry.non_finite_input_sanitized);
    assert!(out_l.iter().all(|v| v.is_finite()));
    assert!(out_r.iter().all(|v| v.is_finite()));
    assert!(telemetry.timing_offset_ms.is_finite());
    assert!(telemetry.pitch_deviation_cents.is_finite());
    assert!(telemetry.dynamics_delta_db.is_finite());
    assert!(telemetry.composite_score_0_100.is_finite());
    Ok(())
}

#[test]
fn ideal_in_phase_input_scores_near_100() -> Result<(), PracticeEvalDspError> {
    let cfg = PracticeEvalConfig::default();
    let mut dsp = ClassroomPracticeEvalDsp::new(cfg)?;
    let sig = make_sine_block(440.0, cfg.sample_rate_hz, 0.5, 1024);
    let mut out_l = [0.0_f32; 1024];
    let mut out_r = [0.0_f32; 1024];

    let telemetry = dsp.process_stereo(&sig, &sig, &sig, &sig, &mut out_l, &mut out_r)?;
    assert!(telemetry.timing_offset_ms.abs() < 1.0);
    assert!(telemetry.pitch_deviation_cents.abs() < 1.0);
    assert!(telemetry.dynamics_delta_db.abs() < 0.1);
    assert!(telemetry.timing_in_tolerance);
    assert!(telemetry.pitch_in_tolerance);
    assert!(telemetry.dynamics_in_tolerance);
    assert!(telemetry.composite_score_0_100 >= 95.0);
    Ok(())
}

#[test]
fn audition_source_switching_crossfades_without_jumps() -> Result<(), PracticeEvalDspError> {
    let cfg = PracticeEvalConfig {
        sample_rate_hz: 48_000.0,
        xfade_ms: 25.0,
        loudness_match_enabled: false,
        audition_source: AuditionSource::StudentTake,
        ..PracticeEvalConfig::default()
    };
    let mut dsp = ClassroomPracticeEvalDsp::new(cfg)?;
    let ref_sig = [0.8_f32; 256];
    let stu_sig = [-0.8_f32; 256];
    let mut out_l = [0.0_f32; 256];
    let mut out_r = [0.0_f32; 256];

    dsp.process_stereo(
        &ref_sig, &ref_sig, &stu_sig, &stu_sig, &mut out_l, &mut out_r,
    )?;
    let before = out_l[255];
    assert!((before - (-0.8)).abs() < 1.0e-3);

    dsp.set_audition_source(AuditionSource::InstructorReference);
    dsp.process_stereo(
        &ref_sig, &ref_sig, &stu_sig, &stu_sig, &mut out_l, &mut out_r,
    )?;
    let mut max_step = (out_l[0] - before).abs();
    for i in 1..out_l.len() {
        let step = (out_l[i] - out_l[i - 1]).abs();
        if step > max_step {
            max_step = step;
        }
    }
    assert!(max_step < 0.05);

    dsp.set_audition_source(AuditionSource::SplitLeftRefRightStudent);
    for _ in 0..8 {
        dsp.process_stereo(
            &ref_sig, &ref_sig, &stu_sig, &stu_sig, &mut out_l, &mut out_r,
        )?;
    }
    assert!((out_l[255] - 0.8).abs() < 1.0e-3);
    assert!((out_r[255] - (-0.8)).abs() < 1.0e-3);
    Ok(())
}

#[test]
fn reset_and_set_config_preserve_stability() -> Result<(), PracticeEvalDspError> {
    let mut dsp = ClassroomPracticeEvalDsp::new(PracticeEvalConfig::default())?;
    let sig = make_sine_block(440.0, 48_000.0, 0.5, 512);
    let mut out_l = [0.0_f32; 512];
    let mut out_r = [0.0_f32; 512];

    dsp.process_stereo(&sig, &sig, &sig, &sig, &mut out_l, &mut out_r)?;
    dsp.reset();
    let new_cfg = PracticeEvalConfig {
        sample_rate_hz: 44_100.0,
        xfade_ms: 10.0,
        audition_source: AuditionSource::InstructorReference,
        ..PracticeEvalConfig::default()
    };
    dsp.set_config(new_cfg)?;
    let telemetry = dsp.process_stereo(&sig, &sig, &sig, &sig, &mut out_l, &mut out_r)?;
    assert!(telemetry.composite_score_0_100.is_finite());
    Ok(())
}
