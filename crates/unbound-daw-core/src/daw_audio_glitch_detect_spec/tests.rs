use super::{
    GlitchDetectConfig, GlitchSpecError, RegressionBudget, ReportGrade, compare_reports,
    inspect_interleaved, inspect_planar,
};

fn build_sine(frames: usize, sample_rate_hz: u32, freq_hz: f32, amplitude: f32) -> Vec<f32> {
    let mut out = Vec::with_capacity(frames);
    let step = std::f32::consts::TAU * freq_hz / sample_rate_hz as f32;
    for i in 0..frames {
        out.push((i as f32 * step).sin() * amplitude);
    }
    out
}

#[test]
fn clean_sine_passes_all_checks() {
    let cfg = GlitchDetectConfig::default();
    let mono = build_sine(2048, cfg.sample_rate_hz, 375.0, 0.5);
    let report = inspect_planar(&[&mono], &cfg);
    assert!(report.is_ok());
    let Ok(report) = report else {
        return;
    };
    assert_eq!(report.grade, ReportGrade::Pass);
    assert!(!report.grade.blocks_release());
    assert!(report.slope_jumps.is_empty());
    assert!(report.dropout_spans.is_empty());
    assert!(report.dc_warnings.is_empty());
    assert!(report.clip_spans.is_empty());
    assert_eq!(report.non_finite_count, 0);
    assert!(report.summary_zh().contains("通过"));
}

#[test]
fn detects_slope_jump_and_escalates_grade() {
    let cfg = GlitchDetectConfig {
        slope_jump_threshold: 0.5,
        fail_slope_jump_count: 2,
        blocker_slope_jump_count: 5,
        ..GlitchDetectConfig::default()
    };
    let mut signal = vec![0.1_f32; 64];
    signal[10] = 0.9;
    signal[11] = -0.2;
    let Ok(report) = inspect_planar(&[&signal], &cfg) else {
        return;
    };
    assert!(report.slope_jumps.len() >= 2);
    assert_eq!(report.grade, ReportGrade::Fail);
    assert!(report.grade.blocks_release());
    assert!(report.max_slope_jump >= 1.0);
}

#[test]
fn detects_consecutive_silence_dropout_span() {
    let cfg = GlitchDetectConfig {
        min_dropout_frames: 8,
        fail_dropout_frames: 16,
        ..GlitchDetectConfig::default()
    };
    let mut signal = build_sine(128, cfg.sample_rate_hz, 375.0, 0.25);
    for sample in &mut signal[40..52] {
        *sample = 0.0;
    }
    let Ok(report) = inspect_planar(&[&signal], &cfg) else {
        return;
    };
    assert_eq!(report.dropout_spans.len(), 1);
    assert_eq!(report.dropout_spans[0].start_frame, 40);
    assert_eq!(report.dropout_spans[0].end_frame, 51);
    assert_eq!(report.total_dropout_frames, 12);
    assert_eq!(report.grade, ReportGrade::Warn);
}

#[test]
fn detects_dc_offset_and_window_drift() {
    let cfg = GlitchDetectConfig {
        dc_window_frames: 64,
        dc_offset_warn_threshold: 0.05,
        dc_drift_warn_threshold: 0.04,
        min_dropout_frames: 128,
        ..GlitchDetectConfig::default()
    };
    let mut signal = vec![0.0_f32; 128];
    for sample in &mut signal[64..128] {
        *sample = 0.08;
    }
    let Ok(report) = inspect_planar(&[&signal], &cfg) else {
        return;
    };
    assert_eq!(report.dc_warnings.len(), 1);
    assert_eq!(report.dc_warnings[0].window_start_frame, 64);
    assert!(report.max_abs_dc_offset >= 0.079);
    assert!(report.max_dc_drift >= 0.079);
    assert_eq!(report.grade, ReportGrade::Notice);
}

#[test]
fn detects_consecutive_clipping_frames() {
    let cfg = GlitchDetectConfig {
        clip_threshold: 0.99,
        min_clip_frames: 3,
        fail_clip_frames: 4,
        slope_jump_threshold: 1.5,
        ..GlitchDetectConfig::default()
    };
    let signal = vec![0.2, 0.6, 0.995, 1.0, 1.0, 0.992, 0.5, 0.1];
    let Ok(report) = inspect_planar(&[&signal], &cfg) else {
        return;
    };
    assert_eq!(report.clip_spans.len(), 1);
    assert_eq!(report.clip_spans[0].start_frame, 2);
    assert_eq!(report.clip_spans[0].end_frame, 5);
    assert_eq!(report.total_clip_frames, 4);
    assert_eq!(report.grade, ReportGrade::Fail);
}

#[test]
fn non_finite_sample_triggers_blocker() {
    let cfg = GlitchDetectConfig::default();
    let signal = vec![0.0, 0.1, f32::NAN, 0.1, f32::INFINITY, 0.0];
    let Ok(report) = inspect_planar(&[&signal], &cfg) else {
        return;
    };
    assert_eq!(report.non_finite_count, 2);
    assert_eq!(report.grade, ReportGrade::Blocker);
}

#[test]
fn interleaved_matches_planar_counts() {
    let cfg = GlitchDetectConfig {
        min_dropout_frames: 4,
        slope_jump_threshold: 0.5,
        ..GlitchDetectConfig::default()
    };
    let left = vec![0.0, 0.0, 0.0, 0.0, 0.8, 0.1];
    let right = vec![0.1, 0.1, 0.1, 0.1, 0.1, 0.1];
    let mut interleaved = Vec::with_capacity(left.len() * 2);
    for i in 0..left.len() {
        interleaved.push(left[i]);
        interleaved.push(right[i]);
    }
    let Ok(r_inter) = inspect_interleaved(&interleaved, 2, &cfg) else {
        return;
    };
    let Ok(r_planar) = inspect_planar(&[&left, &right], &cfg) else {
        return;
    };
    assert_eq!(r_inter.slope_jumps.len(), r_planar.slope_jumps.len());
    assert_eq!(r_inter.total_dropout_frames, r_planar.total_dropout_frames);
    assert_eq!(r_inter.grade, r_planar.grade);
}

#[test]
fn regression_comparison_flags_new_issues() {
    let cfg = GlitchDetectConfig {
        slope_jump_threshold: 0.5,
        fail_slope_jump_count: 10,
        blocker_slope_jump_count: 20,
        ..GlitchDetectConfig::default()
    };
    let clean = vec![0.1_f32; 64];
    let mut noisy = clean.clone();
    noisy[20] = 0.9;
    let Ok(baseline) = inspect_planar(&[&clean], &cfg) else {
        return;
    };
    let Ok(candidate) = inspect_planar(&[&noisy], &cfg) else {
        return;
    };
    let delta = compare_reports(&baseline, &candidate, &RegressionBudget::default());
    assert!(delta.delta_slope_jumps > 0);
    assert_eq!(delta.grade, ReportGrade::Fail);
    assert!(!delta.reasons.is_empty());
}

#[test]
fn config_and_input_validation_return_chinese_errors() {
    let bad_rate = GlitchDetectConfig {
        sample_rate_hz: 123,
        ..GlitchDetectConfig::default()
    };
    let err = inspect_planar(&[&[0.0]], &bad_rate);
    assert!(matches!(
        err,
        Err(GlitchSpecError::InvalidSampleRate { .. })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("采样率"));
    }

    let ok_cfg = GlitchDetectConfig::default();
    let mismatch = inspect_interleaved(&[0.0, 0.1, 0.2], 2, &ok_cfg);
    assert!(matches!(
        mismatch,
        Err(GlitchSpecError::InvalidInterleavedLength { .. })
    ));
    if let Err(e) = mismatch {
        assert!(e.to_string().contains("整除"));
    }

    let empty = inspect_planar(&[&[]], &ok_cfg);
    assert!(matches!(empty, Err(GlitchSpecError::EmptyAudioBuffer)));
}
