use super::{PlateReverbDattorro, PlateReverbError, PlateReverbParams};

#[test]
fn rejects_invalid_sample_rate() {
    assert_eq!(
        PlateReverbDattorro::with_defaults(0.0).err(),
        Some(PlateReverbError::InvalidSampleRate)
    );
    assert_eq!(
        PlateReverbDattorro::with_defaults(96_000.0).err(),
        Some(PlateReverbError::InvalidSampleRate)
    );
    assert_eq!(
        PlateReverbDattorro::with_defaults(f32::NAN).err(),
        Some(PlateReverbError::InvalidSampleRate)
    );
}

#[test]
fn rejects_invalid_params_with_chinese_messages() {
    let mut bad = PlateReverbParams::default();
    bad.pre_delay_ms = 300.0;
    let err = PlateReverbDattorro::new(48_000.0, bad).err();
    assert_eq!(err, Some(PlateReverbError::InvalidPreDelay));
    if let Some(e) = err {
        assert!(e.message().contains("预延迟"));
    }

    bad = PlateReverbParams::default();
    bad.decay = 1.0;
    assert_eq!(
        PlateReverbDattorro::new(48_000.0, bad).err(),
        Some(PlateReverbError::InvalidDecay)
    );

    bad = PlateReverbParams::default();
    bad.damping = -0.1;
    assert_eq!(
        PlateReverbDattorro::new(48_000.0, bad).err(),
        Some(PlateReverbError::InvalidDamping)
    );

    bad = PlateReverbParams::default();
    bad.wet = 1.2;
    assert_eq!(
        PlateReverbDattorro::new(48_000.0, bad).err(),
        Some(PlateReverbError::InvalidMix)
    );

    bad = PlateReverbParams::default();
    bad.stereo_width = 2.5;
    assert_eq!(
        PlateReverbDattorro::new(48_000.0, bad).err(),
        Some(PlateReverbError::InvalidStereoWidth)
    );
}

#[test]
fn silent_input_produces_zero_output() {
    let Ok(mut reverb) = PlateReverbDattorro::with_defaults(48_000.0) else {
        panic!("初始化默认板式混响失败");
    };
    for _ in 0..512 {
        let (l, r) = reverb.process_sample(0.0, 0.0);
        assert_eq!(l, 0.0);
        assert_eq!(r, 0.0);
    }
    assert_eq!(reverb.telemetry().processed_frames, 512);
    assert_eq!(reverb.telemetry().peak_wet, 0.0);
}

#[test]
fn impulse_generates_stereo_reverb_tail() {
    let mut params = PlateReverbParams::default();
    params.pre_delay_ms = 0.0;
    params.dry = 0.0;
    params.wet = 1.0;
    params.decay = 0.72;
    let Ok(mut reverb) = PlateReverbDattorro::new(48_000.0, params) else {
        panic!("初始化混响实例失败");
    };

    let mut energy_l = 0.0_f32;
    let mut energy_r = 0.0_f32;
    let mut diff_energy = 0.0_f32;
    for i in 0..16_000 {
        let x = if i == 0 { 1.0 } else { 0.0 };
        let (l, r) = reverb.process_sample(x, x);
        assert!(l.is_finite() && r.is_finite());
        energy_l += l * l;
        energy_r += r * r;
        let d = l - r;
        diff_energy += d * d;
    }

    assert!(energy_l > 0.01);
    assert!(energy_r > 0.01);
    assert!(diff_energy > 0.005);
    assert!(reverb.telemetry().peak_wet > 0.0);
}

#[test]
fn higher_decay_produces_longer_tail() {
    let mut short_p = PlateReverbParams::default();
    short_p.pre_delay_ms = 0.0;
    short_p.dry = 0.0;
    short_p.wet = 1.0;
    short_p.decay = 0.25;

    let mut long_p = short_p;
    long_p.decay = 0.85;

    let Ok(mut rev) = PlateReverbDattorro::new(44_100.0, short_p) else {
        panic!("初始化短衰减混响失败");
    };

    let mut late_short = 0.0_f32;
    for i in 0..24_000 {
        let x = if i == 0 { 1.0 } else { 0.0 };
        let (sl, sr) = rev.process_sample(x, x);
        if i >= 12_000 {
            late_short += sl * sl + sr * sr;
        }
    }

    assert_eq!(rev.set_params(long_p), Ok(()));
    rev.reset();

    let mut late_long = 0.0_f32;
    for i in 0..24_000 {
        let x = if i == 0 { 1.0 } else { 0.0 };
        let (ll, lr) = rev.process_sample(x, x);
        if i >= 12_000 {
            late_long += ll * ll + lr * lr;
        }
    }

    assert!(late_long > late_short * 4.0);
}

#[test]
fn sanitizes_non_finite_input_and_counts() {
    let Ok(mut reverb) = PlateReverbDattorro::with_defaults(48_000.0) else {
        panic!("初始化混响实例失败");
    };
    let (l1, r1) = reverb.process_sample(f32::NAN, f32::INFINITY);
    let (l2, r2) = reverb.process_sample(f32::NEG_INFINITY, 0.25);
    assert!(l1.is_finite() && r1.is_finite());
    assert!(l2.is_finite() && r2.is_finite());
    assert_eq!(reverb.telemetry().sanitized_non_finite_count, 3);
}

#[test]
fn pre_delay_delays_wet_onset() {
    let mut params = PlateReverbParams::default();
    params.pre_delay_ms = 20.0;
    params.dry = 0.0;
    params.wet = 1.0;
    let Ok(mut reverb) = PlateReverbDattorro::new(48_000.0, params) else {
        panic!("初始化预延迟混响失败");
    };

    let pre_samples = 960;
    for i in 0..pre_samples {
        let x = if i == 0 { 1.0 } else { 0.0 };
        let (l, r) = reverb.process_sample(x, x);
        assert_eq!(l, 0.0);
        assert_eq!(r, 0.0);
    }

    let mut seen_wet = false;
    for _ in 0..16_000 {
        let (l, r) = reverb.process_sample(0.0, 0.0);
        if l.abs() > 1.0e-5 || r.abs() > 1.0e-5 {
            seen_wet = true;
            break;
        }
    }
    assert!(seen_wet);
}

#[test]
fn block_and_in_place_processing_match_and_validate_len() {
    let Ok(mut rev) = PlateReverbDattorro::new(48_000.0, PlateReverbParams::vocal_plate()) else {
        panic!("初始化人声板式混响失败");
    };

    let in_l = [0.5_f32, -0.25, 0.1, 0.0, 0.0, 0.0, 0.0, 0.0];
    let in_r = [0.25_f32, 0.4, -0.1, 0.0, 0.0, 0.0, 0.0, 0.0];
    let mut out_l = [0.0_f32; 8];
    let mut out_r = [0.0_f32; 8];
    let mut ip_l = in_l;
    let mut ip_r = in_r;

    assert_eq!(
        rev.process_block(&in_l, &in_r, &mut out_l, &mut out_r),
        Ok(())
    );
    rev.reset();
    assert_eq!(rev.process_in_place(&mut ip_l, &mut ip_r), Ok(()));
    assert_eq!(out_l, ip_l);
    assert_eq!(out_r, ip_r);

    let mut short_out = [0.0_f32; 4];
    assert_eq!(
        rev.process_block(&in_l, &in_r, &mut short_out, &mut out_r),
        Err(PlateReverbError::BufferLengthMismatch)
    );
}

#[test]
fn presets_are_valid_and_reset_clears_state() {
    let presets = [
        PlateReverbParams::default(),
        PlateReverbParams::vocal_plate(),
        PlateReverbParams::drum_plate(),
        PlateReverbParams::bright_hall_plate(),
        PlateReverbParams::dark_vintage_plate(),
    ];
    let Ok(mut rev) = PlateReverbDattorro::with_defaults(48_000.0) else {
        panic!("初始化默认混响失败");
    };
    for p in presets {
        assert_eq!(p.validate(), Ok(()));
        assert_eq!(rev.set_params(p), Ok(()));
        let _ = rev.process_sample(1.0, 1.0);
        rev.reset();
        assert_eq!(rev.telemetry().processed_frames, 0);
        assert_eq!(rev.telemetry().peak_wet, 0.0);
    }
}
