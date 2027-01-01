use super::*;

#[test]
fn rejects_invalid_parameters_with_chinese_messages() {
    let mut cfg = AzimuthPhaseConfig::default();
    cfg.sample_rate_hz = 0.0;
    let err = AzimuthPhaseProcessor::new(cfg).err();
    assert_eq!(err, Some(AzimuthPhaseError::InvalidSampleRate));
    if let Some(e) = err {
        assert_eq!(e.as_str(), "采样率必须为有限正数");
    }

    let mut cfg = AzimuthPhaseConfig::default();
    cfg.tape_speed = TapeSpeed::CustomIps(-7.5);
    assert_eq!(
        AzimuthPhaseProcessor::new(cfg).err(),
        Some(AzimuthPhaseError::InvalidTapeSpeed)
    );

    let mut cfg = AzimuthPhaseConfig::default();
    cfg.track_spacing_mm = 0.0;
    assert_eq!(
        AzimuthPhaseProcessor::new(cfg).err(),
        Some(AzimuthPhaseError::InvalidTrackSpacing)
    );

    let mut cfg = AzimuthPhaseConfig::default();
    cfg.azimuth_error_arcmin = 150.0;
    assert_eq!(
        AzimuthPhaseProcessor::new(cfg).err(),
        Some(AzimuthPhaseError::InvalidAzimuthAngle)
    );

    let mut cfg = AzimuthPhaseConfig::default();
    cfg.dry_wet_mix = 1.5;
    assert_eq!(
        AzimuthPhaseProcessor::new(cfg).err(),
        Some(AzimuthPhaseError::InvalidMix)
    );

    let mut cfg = AzimuthPhaseConfig::default();
    cfg.delay_smoothing = -0.1;
    assert_eq!(
        AzimuthPhaseProcessor::new(cfg).err(),
        Some(AzimuthPhaseError::InvalidSmoothing)
    );
}

#[test]
fn zero_azimuth_preserves_stereo_alignment() {
    let cfg = AzimuthPhaseConfig::default();
    let mut proc = match AzimuthPhaseProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };
    let mut peak_diff = 0.0_f32;
    for i in 0..64 {
        let s = sin_f32(2.0 * PI * 1_000.0 * (i as f32) / 48_000.0);
        let (ol, or) = proc.process_sample(s, s);
        let d = abs_f32(ol - or);
        if d > peak_diff {
            peak_diff = d;
        }
    }
    assert!(peak_diff < 1.0e-6);
}

#[test]
fn azimuth_delay_formula_matches_geometry() {
    let delay_s = match compute_azimuth_delay_seconds(TapeSpeed::Ips15, 2.0, 15.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let target_s = 0.002 * tan_f32(15.0 * ARCMIN_TO_RAD) / (15.0 * 0.0254);
    assert!(abs_f32(delay_s - target_s) < 1.0e-8);
    let delay_samples = match compute_azimuth_delay_samples(48_000.0, TapeSpeed::Ips15, 2.0, 15.0) {
        Ok(v) => v,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(delay_samples > 0.5 && delay_samples < 2.0);
}

#[test]
fn comb_analysis_detects_first_null_frequency() {
    let mut cfg = AzimuthPhaseConfig::default();
    cfg.sample_rate_hz = 48_000.0;
    cfg.tape_speed = TapeSpeed::Ips7_5;
    cfg.track_spacing_mm = 2.0;
    cfg.azimuth_error_arcmin = 30.0;
    let proc = match AzimuthPhaseProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let analysis = match proc.analyze_comb(5_000.0) {
        Ok(a) => a,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(analysis.delay_samples > 3.0);
    assert!(analysis.first_null_hz.is_finite());
    assert!(analysis.mono_sum_gain_at_probe < 0.99);
    assert!(analysis.mono_sum_loss_db < 0.0);
}

#[test]
fn correction_recovers_mono_sum_high_frequency_energy() {
    let mut skew_cfg = AzimuthPhaseConfig::default();
    skew_cfg.sample_rate_hz = 48_000.0;
    skew_cfg.tape_speed = TapeSpeed::Ips7_5;
    skew_cfg.track_spacing_mm = 2.0;
    skew_cfg.azimuth_error_arcmin = 25.0;
    skew_cfg.delay_smoothing = 0.0;
    skew_cfg.correction_enabled = false;
    let mut skew_proc = match AzimuthPhaseProcessor::new(skew_cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut fix_cfg = skew_cfg;
    fix_cfg.correction_enabled = true;
    let mut fix_proc = match AzimuthPhaseProcessor::new(fix_cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let freq = 6_000.0_f32;
    let mut raw_mono_energy = 0.0_f32;
    let mut fixed_mono_energy = 0.0_f32;
    for i in 0..256 {
        let s = sin_f32(2.0 * PI * freq * (i as f32) / 48_000.0);
        let (sl, sr) = skew_proc.process_sample(s, s);
        let (fl, fr) = fix_proc.process_sample(sl, sr);
        if i >= 64 {
            let rm = 0.5 * (sl + sr);
            let fm = 0.5 * (fl + fr);
            raw_mono_energy += rm * rm;
            fixed_mono_energy += fm * fm;
        }
    }
    assert!(fixed_mono_energy > raw_mono_energy * 2.0);
}

#[test]
fn bypass_and_buffer_mismatch_behave_correctly() {
    let mut cfg = AzimuthPhaseConfig::default();
    cfg.bypass = true;
    let mut proc = match AzimuthPhaseProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let (ol, or) = proc.process_sample(0.25, -0.5);
    assert_eq!(ol, 0.25);
    assert_eq!(or, -0.5);

    let mut left = [0.0_f32; 4];
    let mut right = [0.0_f32; 3];
    assert_eq!(
        proc.process_buffer(&mut left, &mut right).err(),
        Some(AzimuthPhaseError::BufferLengthMismatch)
    );
}

#[test]
fn sanitizes_non_finite_and_subnormal_inputs() {
    let cfg = AzimuthPhaseConfig::default();
    let mut proc = match AzimuthPhaseProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let (l1, r1) = proc.process_sample(f32::NAN, f32::INFINITY);
    let (l2, r2) = proc.process_sample(f32::NEG_INFINITY, 1.0e-42);
    assert!(l1.is_finite() && r1.is_finite());
    assert!(l2.is_finite() && r2.is_finite());
    let tel = proc.telemetry();
    assert!(tel.sanitized_samples >= 4);
    assert_eq!(tel.processed_frames, 2);
}

#[test]
fn reset_clears_state_and_preserves_sample_rate_stability() {
    let mut cfg = AzimuthPhaseConfig::default();
    cfg.azimuth_error_arcmin = 12.0;
    cfg.auto_azimuth_tracking = true;
    let mut proc = match AzimuthPhaseProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    for i in 0..32 {
        let s = sin_f32(2.0 * PI * 440.0 * (i as f32) / 48_000.0);
        let _ = proc.process_sample(s, s * 0.9);
    }
    proc.reset();
    let tel = proc.telemetry();
    assert_eq!(tel.processed_frames, 0);
    assert_eq!(tel.sanitized_samples, 0);
    assert_eq!(tel.applied_delay_samples, 0.0);
    cfg.sample_rate_hz = 96_000.0;
    assert_eq!(proc.set_config(cfg), Ok(()));
    assert_eq!(proc.config().sample_rate_hz, 96_000.0);
}
