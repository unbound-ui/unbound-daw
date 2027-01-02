use super::*;

#[test]
fn mode_presets_are_valid_across_sample_rates() {
    for sr in [44_100.0, 48_000.0, 96_000.0] {
        for mode in [
            BbdChorusMode::ModeI,
            BbdChorusMode::ModeII,
            BbdChorusMode::ModeIPlusII,
        ] {
            let chorus = BbdStereoChorus::from_mode(mode, sr);
            assert!(chorus.is_ok());
        }
    }
}

#[test]
fn dry_only_mix_passes_signal_unchanged() {
    let mut cfg = match BbdChorusConfig::from_mode(BbdChorusMode::ModeI, 48_000.0) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    cfg.mix = 0.0;
    let mut chorus = match BbdStereoChorus::new(cfg) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    for i in 0..64 {
        let s = (i as f32 * 0.13).sin() * 0.5;
        let (out_l, out_r) = chorus.process_frame(s, -s);
        assert!((out_l - s).abs() < 1e-6);
        assert!((out_r + s).abs() < 1e-6);
    }
}

#[test]
fn lfo_phase_modes_produce_expected_stereo_relations() {
    let mut cfg = match BbdChorusConfig::from_mode(BbdChorusMode::ModeI, 48_000.0) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    cfg.lfo_shape = LfoShape::Sine;
    cfg.stereo_phase = StereoPhaseMode::AntiPhase;
    let mut chorus = match BbdStereoChorus::new(cfg) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    for _ in 0..500 {
        let _ = chorus.process_frame(0.0, 0.0);
    }
    let (l, r) = chorus.current_lfo_values();
    assert!((l + r).abs() < 1e-4);

    cfg.stereo_phase = StereoPhaseMode::Quadrature;
    assert!(chorus.set_config(cfg).is_ok());
    chorus.reset();
    let (ql, qr) = chorus.current_lfo_values();
    assert!(ql.abs() < 1e-4);
    assert!((qr - 1.0).abs() < 1e-3);

    cfg.stereo_phase = StereoPhaseMode::InPhase;
    assert!(chorus.set_config(cfg).is_ok());
    for _ in 0..300 {
        let _ = chorus.process_frame(0.0, 0.0);
    }
    let (il, ir) = chorus.current_lfo_values();
    assert!((il - ir).abs() < 1e-5);
}

#[test]
fn wet_chorus_creates_stereo_width_from_mono_input() {
    let mut chorus = match BbdStereoChorus::from_mode(BbdChorusMode::ModeIPlusII, 48_000.0) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut max_diff = 0.0_f32;
    for i in 0..2048 {
        let x = (i as f32 * 0.07).sin() * 0.4;
        let (out_l, out_r) = chorus.process_frame(x, x);
        assert!(out_l.is_finite());
        assert!(out_r.is_finite());
        let diff = (out_l - out_r).abs();
        if diff > max_diff {
            max_diff = diff;
        }
    }
    assert!(max_diff > 0.05);
}

#[test]
fn high_frequency_attenuated_by_bbd_filters() {
    let mut cfg = match BbdChorusConfig::from_mode(BbdChorusMode::ModeI, 48_000.0) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    cfg.mix = 1.0;
    cfg.depth_ms = 0.0;
    cfg.feedback = 0.0;
    cfg.pre_filter_hz = 2_000.0;
    cfg.post_filter_hz = 2_000.0;
    cfg.drive = 1.0;

    let mut chorus = match BbdStereoChorus::new(cfg) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut energy_low = 0.0_f32;
    for i in 0..1024 {
        let x = (2.0 * core::f32::consts::PI * 300.0 * i as f32 / 48_000.0).sin() * 0.3;
        let (y, _) = chorus.process_frame(x, x);
        if i >= 512 {
            energy_low += y * y;
        }
    }

    chorus.reset();
    let mut energy_high = 0.0_f32;
    for i in 0..1024 {
        let x = (2.0 * core::f32::consts::PI * 16_000.0 * i as f32 / 48_000.0).sin() * 0.3;
        let (y, _) = chorus.process_frame(x, x);
        if i >= 512 {
            energy_high += y * y;
        }
    }

    assert!(energy_low > energy_high * 10.0);
}

#[test]
fn soft_clip_saturation_stays_bounded_with_high_feedback() {
    let mut cfg = match BbdChorusConfig::from_mode(BbdChorusMode::ModeII, 48_000.0) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    cfg.feedback = 0.85;
    cfg.drive = 6.0;
    cfg.mix = 1.0;
    let mut chorus = match BbdStereoChorus::new(cfg) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    for i in 0..4096 {
        let x = if i % 64 < 32 { 2.5 } else { -2.5 };
        let (out_l, out_r) = chorus.process_frame(x, -x);
        assert!(out_l.is_finite());
        assert!(out_r.is_finite());
        assert!(out_l.abs() < 2.0);
        assert!(out_r.abs() < 2.0);
    }
}

#[test]
fn interpolation_modes_and_reset_work() {
    let mut cfg = match BbdChorusConfig::from_mode(BbdChorusMode::ModeI, 48_000.0) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    cfg.interpolation = DelayInterpolation::Linear;
    let mut linear = match BbdStereoChorus::new(cfg) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    cfg.interpolation = DelayInterpolation::Hermite;
    let mut hermite = match BbdStereoChorus::new(cfg) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut left_a = [0.25_f32; 256];
    let mut right_a = [-0.25_f32; 256];
    let mut left_b = left_a;
    let mut right_b = right_a;
    assert!(linear.process_block(&mut left_a, &mut right_a).is_ok());
    assert!(hermite.process_block(&mut left_b, &mut right_b).is_ok());
    assert!(left_a[200].is_finite());
    assert!(left_b[200].is_finite());

    hermite.reset();
    let (z_l, z_r) = hermite.process_frame(0.0, 0.0);
    assert!(z_l.abs() < 1e-6);
    assert!(z_r.abs() < 1e-6);
}

#[test]
fn validation_errors_return_simplified_chinese_messages() {
    let mut cfg = match BbdChorusConfig::from_mode(BbdChorusMode::ModeI, 48_000.0) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(
        BbdChorusConfig::from_mode(BbdChorusMode::ModeI, 100.0),
        Err(BbdChorusError::InvalidSampleRate)
    );
    cfg.mix = 1.5;
    assert_eq!(cfg.validate(), Err(BbdChorusError::InvalidMix));
    cfg.mix = 0.5;
    cfg.feedback = 0.99;
    assert_eq!(cfg.validate(), Err(BbdChorusError::InvalidFeedback));
    cfg.feedback = 0.1;
    cfg.base_delay_ms = 25.0;
    cfg.depth_ms = 10.0;
    cfg.sample_rate_hz = 192_000.0;
    cfg.pre_filter_hz = 8_000.0;
    cfg.post_filter_hz = 8_000.0;
    assert_eq!(cfg.validate(), Err(BbdChorusError::DelayRangeExceeded));

    let msg = BbdChorusError::InvalidSampleRate.to_string();
    assert!(msg.contains("采样率"));

    let mut chorus = match BbdStereoChorus::from_mode(BbdChorusMode::ModeI, 48_000.0) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut l = [0.0_f32; 4];
    let mut r = [0.0_f32; 3];
    assert_eq!(
        chorus.process_block(&mut l, &mut r),
        Err(BbdChorusError::InvalidBlockLength)
    );
    let mut r4 = [0.0_f32; 4];
    l[1] = f32::NAN;
    assert_eq!(
        chorus.process_block(&mut l, &mut r4),
        Err(BbdChorusError::NonFiniteInput)
    );
}
