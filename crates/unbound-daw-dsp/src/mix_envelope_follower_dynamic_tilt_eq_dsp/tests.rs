use super::*;

#[test]
fn core_math_accuracy() {
    assert!((sqrt_f64(4.0) - 2.0).abs() < 1.0e-12);
    assert!((sqrt_f64(2.0) - core::f64::consts::SQRT_2).abs() < 1.0e-12);
    assert!((ln_f64(1.0)).abs() < 1.0e-12);
    assert!((exp_f64(0.0) - 1.0).abs() < 1.0e-12);
    assert!((exp_f64(ln_f64(7.25)) - 7.25).abs() < 1.0e-10);
    assert!((log10_f64(1000.0) - 3.0).abs() < 1.0e-10);
    assert!((pow10_f64(2.0) - 100.0).abs() < 1.0e-9);
    assert!((db_to_lin(0.0) - 1.0).abs() < 1.0e-10);
    assert!((db_to_lin(6.0205999) - 2.0).abs() < 1.0e-5);
    assert!((lin_to_db(1.0)).abs() < 1.0e-9);
    let (s0, c0) = sin_cos_f64(0.0);
    assert!(s0.abs() < 1.0e-12 && (c0 - 1.0).abs() < 1.0e-12);
    let (sp, cp) = sin_cos_f64(HALF_PI);
    assert!((sp - 1.0).abs() < 1.0e-10 && cp.abs() < 1.0e-10);
}

#[test]
fn parameter_validation_rejects_invalid_values() {
    let base = TiltEqParams::default();
    assert!(base.validate().is_ok());

    let mut p = base;
    p.sample_rate_hz = 4000.0;
    assert_eq!(p.validate(), Err(TiltEqError::InvalidSampleRate));

    p = base;
    p.pivot_hz = 25000.0;
    assert_eq!(p.validate(), Err(TiltEqError::InvalidPivotFrequency));

    p = base;
    p.base_tilt_db = 20.0;
    assert_eq!(p.validate(), Err(TiltEqError::InvalidBaseTiltDb));

    p = base;
    p.dynamic_tilt_db = -30.0;
    assert_eq!(p.validate(), Err(TiltEqError::InvalidDynamicTiltDb));

    p = base;
    p.attack_ms = 0.01;
    assert_eq!(p.validate(), Err(TiltEqError::InvalidAttackMs));

    p = base;
    p.release_ms = 5000.0;
    assert_eq!(p.validate(), Err(TiltEqError::InvalidReleaseMs));

    p = base;
    p.threshold_db = -80.0;
    assert_eq!(p.validate(), Err(TiltEqError::InvalidThresholdDb));

    p = base;
    p.range_db = 0.5;
    assert_eq!(p.validate(), Err(TiltEqError::InvalidRangeDb));

    p = base;
    p.q = 3.0;
    assert_eq!(p.validate(), Err(TiltEqError::InvalidQ));

    p = base;
    p.output_trim_db = 30.0;
    assert_eq!(p.validate(), Err(TiltEqError::InvalidOutputTrimDb));

    p = base;
    p.sidechain_hpf_hz = 10.0;
    assert_eq!(p.validate(), Err(TiltEqError::InvalidSidechainHpfHz));

    p = base;
    p.detector_mix = 1.5;
    assert_eq!(p.validate(), Err(TiltEqError::InvalidDetectorMix));

    p = base;
    p.wet_mix = -0.1;
    assert_eq!(p.validate(), Err(TiltEqError::InvalidWetMix));

    p = base;
    p.stereo_link = 2.0;
    assert_eq!(p.validate(), Err(TiltEqError::InvalidStereoLink));

    assert!(TiltEqError::InvalidSampleRate.message().contains("采样率"));
    assert!(TiltEqError::NonFiniteSample.message().contains("非有限"));
    assert!(
        TiltEqError::ChannelBufferMismatch
            .message()
            .contains("长度不一致")
    );
}

#[test]
fn neutral_tilt_is_transparent() {
    let params = TiltEqParams {
        base_tilt_db: 0.0,
        dynamic_tilt_db: 0.0,
        ..TiltEqParams::default()
    };
    let mut proc = match DynamicTiltEqProcessor::new(params) {
        Ok(p) => p,
        Err(_) => return,
    };
    let samples = [0.0f32, 0.25, -0.5, 0.75, -0.125, 0.33];
    for &s in &samples {
        let out = proc.process_sample_mono(s);
        assert!(out.is_ok());
        if let Ok(v) = out {
            assert!((v - s).abs() < 1.0e-5);
        }
    }
}

#[test]
fn theoretical_tilt_response_symmetry_and_pivot() {
    let params = TiltEqParams {
        sample_rate_hz: 48000.0,
        pivot_hz: 1000.0,
        ..TiltEqParams::default()
    };
    let proc = match DynamicTiltEqProcessor::new(params) {
        Ok(p) => p,
        Err(_) => return,
    };
    if let (Ok(at_pivot), Ok(at_low), Ok(at_high)) = (
        proc.theoretical_tilt_db_at(1000.0, 8.0),
        proc.theoretical_tilt_db_at(100.0, 8.0),
        proc.theoretical_tilt_db_at(10000.0, 8.0),
    ) {
        assert!(at_pivot.abs() < 0.05);
        assert!(at_low < -3.0);
        assert!(at_high > 3.0);
    } else {
        panic_free_fail();
    }

    if let (Ok(at_low_neg), Ok(at_high_neg)) = (
        proc.theoretical_tilt_db_at(100.0, -8.0),
        proc.theoretical_tilt_db_at(10000.0, -8.0),
    ) {
        assert!(at_low_neg > 3.0);
        assert!(at_high_neg < -3.0);
    } else {
        panic_free_fail();
    }
}

fn panic_free_fail() {
    assert_eq!(0, 1);
}

#[test]
fn polarity_brighten_darken_and_bipolar() {
    let mut p_bright = TiltEqParams {
        threshold_db: -24.0,
        range_db: 18.0,
        dynamic_tilt_db: 6.0,
        attack_ms: 0.5,
        release_ms: 10.0,
        sidechain_hpf_hz: 0.0,
        polarity: TiltPolarity::BrightenOnPeak,
        ..TiltEqParams::default()
    };
    let mut proc_b = match DynamicTiltEqProcessor::new(p_bright) {
        Ok(p) => p,
        Err(_) => {
            panic_free_fail();
            return;
        }
    };
    for _ in 0..400 {
        assert!(proc_b.process_sample_mono(0.5).is_ok());
    }
    assert!(proc_b.meter().dynamic_delta_db_left > 1.0);
    assert!(proc_b.meter().active_tilt_db_left > 0.5);

    p_bright.polarity = TiltPolarity::DarkenOnPeak;
    let mut proc_d = match DynamicTiltEqProcessor::new(p_bright) {
        Ok(p) => p,
        Err(_) => {
            panic_free_fail();
            return;
        }
    };
    for _ in 0..400 {
        assert!(proc_d.process_sample_mono(0.5).is_ok());
    }
    assert!(proc_d.meter().dynamic_delta_db_left < -1.0);
    assert!(proc_d.meter().active_tilt_db_left < -0.5);

    p_bright.polarity = TiltPolarity::Bipolar;
    p_bright.threshold_db = -12.0;
    let mut proc_bi = match DynamicTiltEqProcessor::new(p_bright) {
        Ok(p) => p,
        Err(_) => {
            panic_free_fail();
            return;
        }
    };
    for _ in 0..400 {
        assert!(proc_bi.process_sample_mono(0.05).is_ok());
    }
    let low_delta = proc_bi.meter().dynamic_delta_db_left;
    assert!(low_delta < -1.0);
    for _ in 0..400 {
        assert!(proc_bi.process_sample_mono(0.8).is_ok());
    }
    let high_delta = proc_bi.meter().dynamic_delta_db_left;
    assert!(high_delta > 1.0);
}

#[test]
fn stereo_link_modes_behave_as_expected() {
    let mut params = TiltEqParams {
        threshold_db: -30.0,
        dynamic_tilt_db: 8.0,
        attack_ms: 0.5,
        sidechain_hpf_hz: 0.0,
        link_mode: LinkMode::DualMono,
        stereo_link: 1.0,
        ..TiltEqParams::default()
    };
    let mut dual = match DynamicTiltEqProcessor::new(params) {
        Ok(p) => p,
        Err(_) => {
            panic_free_fail();
            return;
        }
    };
    for _ in 0..300 {
        assert!(dual.process_sample_stereo(0.5, 0.0).is_ok());
    }
    assert!(dual.meter().active_tilt_db_left > dual.meter().active_tilt_db_right + 1.0);

    params.link_mode = LinkMode::StereoLinkMax;
    let mut linked_max = match DynamicTiltEqProcessor::new(params) {
        Ok(p) => p,
        Err(_) => {
            panic_free_fail();
            return;
        }
    };
    for _ in 0..300 {
        assert!(linked_max.process_sample_stereo(0.5, 0.0).is_ok());
    }
    assert!(
        (linked_max.meter().active_tilt_db_left - linked_max.meter().active_tilt_db_right).abs()
            < 1.0e-6
    );

    params.link_mode = LinkMode::StereoLinkEnergy;
    let mut linked_e = match DynamicTiltEqProcessor::new(params) {
        Ok(p) => p,
        Err(_) => {
            panic_free_fail();
            return;
        }
    };
    for _ in 0..300 {
        assert!(linked_e.process_sample_stereo(0.5, 0.0).is_ok());
    }
    assert!(
        (linked_e.meter().active_tilt_db_left - linked_e.meter().active_tilt_db_right).abs()
            < 1.0e-6
    );
    assert!(
        linked_e.meter().detector_level_db_left < linked_max.meter().detector_level_db_left - 2.0
    );
}

#[test]
fn sidechain_hpf_attenuates_sub_bass() {
    let base = TiltEqParams {
        threshold_db: -36.0,
        dynamic_tilt_db: 10.0,
        attack_ms: 1.0,
        release_ms: 20.0,
        detector_mode: DetectorMode::Rms,
        sidechain_hpf_hz: 0.0,
        ..TiltEqParams::default()
    };
    let mut no_hpf = match DynamicTiltEqProcessor::new(base) {
        Ok(p) => p,
        Err(_) => {
            panic_free_fail();
            return;
        }
    };
    let mut with_hpf = base;
    with_hpf.sidechain_hpf_hz = 1000.0;
    let mut hpf_proc = match DynamicTiltEqProcessor::new(with_hpf) {
        Ok(p) => p,
        Err(_) => {
            panic_free_fail();
            return;
        }
    };
    for i in 0..1000 {
        let phase = TWO_PI * 40.0 * (i as f64) / 48000.0;
        let (s, _) = sin_cos_f64(phase);
        let x = (s * 0.5) as f32;
        assert!(no_hpf.process_sample_mono(x).is_ok());
        assert!(hpf_proc.process_sample_mono(x).is_ok());
    }
    assert!(hpf_proc.meter().detector_level_db_left < no_hpf.meter().detector_level_db_left - 12.0);
}

#[test]
fn wet_mix_and_bypass_and_reset() {
    let params = TiltEqParams {
        base_tilt_db: 8.0,
        dynamic_tilt_db: 0.0,
        wet_mix: 0.0,
        ..TiltEqParams::default()
    };
    let mut dry_proc = match DynamicTiltEqProcessor::new(params) {
        Ok(p) => p,
        Err(_) => {
            panic_free_fail();
            return;
        }
    };
    if let Ok(out) = dry_proc.process_sample_mono(0.42) {
        assert!((out - 0.42).abs() < 1.0e-6);
    } else {
        panic_free_fail();
    }

    let mut bp_params = params;
    bp_params.wet_mix = 1.0;
    bp_params.bypass = true;
    let mut bp_proc = match DynamicTiltEqProcessor::new(bp_params) {
        Ok(p) => p,
        Err(_) => {
            panic_free_fail();
            return;
        }
    };
    if let Ok(out) = bp_proc.process_sample_mono(-0.33) {
        assert!((out + 0.33).abs() < 1.0e-6);
    } else {
        panic_free_fail();
    }

    let active_params = TiltEqParams {
        base_tilt_db: 3.0,
        dynamic_tilt_db: 6.0,
        ..TiltEqParams::default()
    };
    let mut proc = match DynamicTiltEqProcessor::new(active_params) {
        Ok(p) => p,
        Err(_) => {
            panic_free_fail();
            return;
        }
    };
    for _ in 0..200 {
        assert!(proc.process_sample_mono(0.9).is_ok());
    }
    proc.reset();
    let m = proc.meter();
    assert_eq!(m.clipped_samples, 0);
    assert!((m.active_tilt_db_left - 3.0).abs() < 1.0e-9);
    assert_eq!(m.detector_level_db_left, FLOOR_DB);
}

#[test]
fn buffer_mismatch_and_non_finite_errors() {
    let mut proc = match DynamicTiltEqProcessor::new(TiltEqParams::default()) {
        Ok(p) => p,
        Err(_) => {
            panic_free_fail();
            return;
        }
    };
    let mut left = [0.1f32, 0.2, 0.3];
    let mut right = [0.1f32, 0.2];
    assert_eq!(
        proc.process_block_stereo(&mut left, &mut right),
        Err(TiltEqError::ChannelBufferMismatch)
    );
    assert_eq!(
        proc.process_sample_mono(f32::NAN),
        Err(TiltEqError::NonFiniteSample)
    );
    assert_eq!(
        proc.process_sample_stereo(f32::INFINITY, 0.0),
        Err(TiltEqError::NonFiniteSample)
    );
}

#[test]
fn block_processing_matches_sample_by_sample() {
    let params = TiltEqParams::default();
    let mut p_sample = match DynamicTiltEqProcessor::new(params) {
        Ok(p) => p,
        Err(_) => {
            panic_free_fail();
            return;
        }
    };
    let mut p_block = match DynamicTiltEqProcessor::new(params) {
        Ok(p) => p,
        Err(_) => {
            panic_free_fail();
            return;
        }
    };
    let mut left_b = [0.0f32; 64];
    let mut right_b = [0.0f32; 64];
    let mut left_s = [0.0f32; 64];
    let mut right_s = [0.0f32; 64];
    for i in 0..64 {
        let phase = TWO_PI * 440.0 * (i as f64) / 48000.0;
        let (s, c) = sin_cos_f64(phase);
        left_b[i] = (s * 0.4) as f32;
        right_b[i] = (c * 0.3) as f32;
        if let Ok((ol, or)) = p_sample.process_sample_stereo(left_b[i], right_b[i]) {
            left_s[i] = ol;
            right_s[i] = or;
        } else {
            panic_free_fail();
        }
    }
    assert!(
        p_block
            .process_block_stereo(&mut left_b, &mut right_b)
            .is_ok()
    );
    for i in 0..64 {
        assert!((left_b[i] - left_s[i]).abs() < 1.0e-7);
        assert!((right_b[i] - right_s[i]).abs() < 1.0e-7);
    }
}

#[test]
fn set_params_and_attack_release_ballistics() {
    let mut fast = TiltEqParams {
        threshold_db: -40.0,
        dynamic_tilt_db: 6.0,
        attack_ms: 0.5,
        release_ms: 20.0,
        sidechain_hpf_hz: 0.0,
        detector_mode: DetectorMode::Peak,
        ..TiltEqParams::default()
    };
    let mut slow = fast;
    slow.attack_ms = 50.0;
    let mut p_fast = match DynamicTiltEqProcessor::new(fast) {
        Ok(p) => p,
        Err(_) => {
            panic_free_fail();
            return;
        }
    };
    let mut p_slow = match DynamicTiltEqProcessor::new(slow) {
        Ok(p) => p,
        Err(_) => {
            panic_free_fail();
            return;
        }
    };
    for _ in 0..100 {
        assert!(p_fast.process_sample_mono(0.5).is_ok());
        assert!(p_slow.process_sample_mono(0.5).is_ok());
    }
    assert!(p_fast.meter().detector_level_db_left > p_slow.meter().detector_level_db_left + 3.0);

    fast.pivot_hz = 2500.0;
    assert!(p_fast.set_params(fast).is_ok());
    assert!((p_fast.params().pivot_hz - 2500.0).abs() < 1.0e-9);
}
