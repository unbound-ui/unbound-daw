use super::{
    FlangerThruZeroCombDelay, FlangerThruZeroConfig, FlangerThruZeroError, FlangerWaveform,
    cubic_hermite, lfo_sine, lfo_triangle,
};

fn approx_eq(a: f32, b: f32, eps: f32) -> bool {
    let diff = a - b;
    diff <= eps && diff >= -eps
}

fn contains_chinese(text: &str) -> bool {
    text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
}

#[test]
fn config_validation_rejects_invalid_parameters_with_chinese_errors() {
    let cases = [
        (
            FlangerThruZeroConfig {
                sample_rate_hz: 100.0,
                ..FlangerThruZeroConfig::default()
            },
            FlangerThruZeroError::InvalidSampleRate,
        ),
        (
            FlangerThruZeroConfig {
                base_delay_ms: 0.1,
                ..FlangerThruZeroConfig::default()
            },
            FlangerThruZeroError::InvalidBaseDelay,
        ),
        (
            FlangerThruZeroConfig {
                base_delay_ms: 5.0,
                depth_ms: 6.0,
                ..FlangerThruZeroConfig::default()
            },
            FlangerThruZeroError::InvalidModDepth,
        ),
        (
            FlangerThruZeroConfig {
                rate_hz: 25.0,
                ..FlangerThruZeroConfig::default()
            },
            FlangerThruZeroError::InvalidLfoRate,
        ),
        (
            FlangerThruZeroConfig {
                stereo_phase_deg: 400.0,
                ..FlangerThruZeroConfig::default()
            },
            FlangerThruZeroError::InvalidStereoPhase,
        ),
        (
            FlangerThruZeroConfig {
                feedback: 1.0,
                ..FlangerThruZeroConfig::default()
            },
            FlangerThruZeroError::InvalidFeedback,
        ),
        (
            FlangerThruZeroConfig {
                mix: 1.5,
                ..FlangerThruZeroConfig::default()
            },
            FlangerThruZeroError::InvalidMix,
        ),
        (
            FlangerThruZeroConfig {
                manual_offset: -1.2,
                ..FlangerThruZeroConfig::default()
            },
            FlangerThruZeroError::InvalidManualOffset,
        ),
    ];

    for (cfg, expected) in cases {
        let err = FlangerThruZeroCombDelay::new(cfg).err();
        assert_eq!(err, Some(expected));
        if let Some(e) = err {
            let msg = format!("{e}");
            assert!(contains_chinese(&msg));
        }
    }
}

#[test]
fn thru_zero_exact_cancellation_with_inverted_wet() {
    let cfg = FlangerThruZeroConfig {
        sample_rate_hz: 48_000.0,
        base_delay_ms: 5.0,
        depth_ms: 4.0,
        rate_hz: 0.0,
        stereo_phase_deg: 0.0,
        feedback: 0.0,
        invert_wet: true,
        mix: 0.5,
        manual_offset: 0.0,
        waveform: FlangerWaveform::Sine,
    };
    let res = FlangerThruZeroCombDelay::new(cfg);
    assert!(res.is_ok());
    if let Ok(mut fx) = res {
        for i in 0..512 {
            let x = lfo_sine(i as f32 / 64.0) * 0.7;
            let (out_l, out_r) = fx.process_frame(x, x);
            assert!(approx_eq(out_l, 0.0, 1.0e-5));
            assert!(approx_eq(out_r, 0.0, 1.0e-5));
        }
        assert!(fx.telemetry().left_zero_crossing);
        assert!(fx.telemetry().right_zero_crossing);
    }
}

#[test]
fn non_inverted_wet_at_zero_crossing_preserves_signal() {
    let cfg = FlangerThruZeroConfig {
        sample_rate_hz: 48_000.0,
        base_delay_ms: 2.0,
        depth_ms: 1.5,
        rate_hz: 0.0,
        stereo_phase_deg: 0.0,
        feedback: 0.0,
        invert_wet: false,
        mix: 0.5,
        manual_offset: 0.0,
        waveform: FlangerWaveform::Sine,
    };
    let res = FlangerThruZeroCombDelay::new(cfg);
    assert!(res.is_ok());
    if let Ok(mut fx) = res {
        let delay_samples = (2.0_f32 * 48.0) as usize;
        let mut max_out = 0.0_f32;
        for i in 0..(delay_samples + 4) {
            let x = if i == 0 { 0.8 } else { 0.0 };
            let (l, r) = fx.process_frame(x, x);
            assert!(approx_eq(l, r, 1.0e-6));
            if l > max_out {
                max_out = l;
            }
        }
        assert!(approx_eq(max_out, 0.8, 1.0e-5));
    }
}

#[test]
fn positive_and_negative_feedback_produce_distinct_comb_echoes() {
    let base_cfg = FlangerThruZeroConfig {
        sample_rate_hz: 48_000.0,
        base_delay_ms: 1.0,
        depth_ms: 0.5,
        rate_hz: 0.0,
        stereo_phase_deg: 0.0,
        feedback: 0.7,
        invert_wet: false,
        mix: 1.0,
        manual_offset: 0.0,
        waveform: FlangerWaveform::Sine,
    };
    let pos_res = FlangerThruZeroCombDelay::new(base_cfg);
    let neg_res = FlangerThruZeroCombDelay::new(FlangerThruZeroConfig {
        feedback: -0.7,
        ..base_cfg
    });
    assert!(pos_res.is_ok());
    assert!(neg_res.is_ok());
    if let (Ok(mut pos), Ok(mut neg)) = (pos_res, neg_res) {
        let mut pos_echo = 0.0;
        let mut neg_echo = 0.0;
        for i in 0..98 {
            let x = if i == 0 { 1.0 } else { 0.0 };
            let (pl, _) = pos.process_frame(x, x);
            let (nl, _) = neg.process_frame(x, x);
            pos_echo = pl;
            neg_echo = nl;
        }
        assert!(approx_eq(pos_echo, 0.7, 1.0e-4));
        assert!(approx_eq(neg_echo, -0.7, 1.0e-4));
    }
}

#[test]
fn stereo_lfo_phase_offset_creates_divergent_delays() {
    let cfg = FlangerThruZeroConfig {
        sample_rate_hz: 48_000.0,
        base_delay_ms: 5.0,
        depth_ms: 4.0,
        rate_hz: 1.0,
        stereo_phase_deg: 90.0,
        feedback: 0.0,
        invert_wet: true,
        mix: 0.5,
        manual_offset: 0.0,
        waveform: FlangerWaveform::Sine,
    };
    let res = FlangerThruZeroCombDelay::new(cfg);
    assert!(res.is_ok());
    if let Ok(mut fx) = res {
        let _ = fx.process_frame(0.5, 0.5);
        let t = fx.telemetry();
        assert!(approx_eq(t.left_lfo_value, 0.0, 1.0e-5));
        assert!(approx_eq(t.right_lfo_value, 1.0, 1.0e-4));
        assert!(approx_eq(t.left_relative_delay_ms, 0.0, 1.0e-4));
        assert!(approx_eq(t.right_relative_delay_ms, 4.0, 0.05));
    }
}

#[test]
fn cubic_hermite_interpolates_exact_nodes_and_ramp() {
    assert!(approx_eq(
        cubic_hermite(0.0, 1.0, 2.0, 3.0, 0.0),
        1.0,
        1.0e-6
    ));
    assert!(approx_eq(
        cubic_hermite(0.0, 1.0, 2.0, 3.0, 1.0),
        2.0,
        1.0e-6
    ));
    assert!(approx_eq(
        cubic_hermite(0.0, 1.0, 2.0, 3.0, 0.5),
        1.5,
        1.0e-6
    ));
    assert!(approx_eq(
        cubic_hermite(0.0, 1.0, 2.0, 3.0, 0.25),
        1.25,
        1.0e-6
    ));
}

#[test]
fn triangle_and_sine_waveforms_stay_bounded() {
    for i in 0..1000 {
        let p = i as f32 / 250.0;
        let s = lfo_sine(p);
        let t = lfo_triangle(p);
        assert!(s >= -1.0 && s <= 1.0);
        assert!(t >= -1.0 && t <= 1.0);
    }
}

#[test]
fn nan_inf_and_denormal_inputs_are_sanitized() {
    let res = FlangerThruZeroCombDelay::with_default_sample_rate(48_000.0);
    assert!(res.is_ok());
    if let Ok(mut fx) = res {
        let (l1, r1) = fx.process_frame(f32::NAN, f32::INFINITY);
        assert!(l1.is_finite());
        assert!(r1.is_finite());
        assert_eq!(fx.telemetry().sanitized_non_finite_count, 2);

        let (l2, r2) = fx.process_frame(1.0e-30, -1.0e-30);
        assert!(l2 == 0.0 && r2 == 0.0);
        assert!(fx.telemetry().flushed_denormal_count >= 2);
    }
}

#[test]
fn process_stereo_checks_length_mismatch() {
    let res = FlangerThruZeroCombDelay::with_default_sample_rate(48_000.0);
    assert!(res.is_ok());
    if let Ok(mut fx) = res {
        let mut left = [0.1, 0.2, 0.3];
        let mut right = [0.1, 0.2];
        assert_eq!(
            fx.process_stereo(&mut left, &mut right),
            Err(FlangerThruZeroError::BufferLengthMismatch)
        );
    }
}

#[test]
fn reset_restores_initial_state() {
    let cfg = FlangerThruZeroConfig {
        sample_rate_hz: 48_000.0,
        base_delay_ms: 2.0,
        depth_ms: 1.5,
        rate_hz: 0.75,
        stereo_phase_deg: 120.0,
        feedback: 0.65,
        invert_wet: true,
        mix: 0.6,
        manual_offset: 0.2,
        waveform: FlangerWaveform::Triangle,
    };
    let res = FlangerThruZeroCombDelay::new(cfg);
    assert!(res.is_ok());
    if let Ok(mut fx) = res {
        let mut first_block_l = [0.0_f32; 128];
        let mut first_block_r = [0.0_f32; 128];
        for i in 0..128 {
            first_block_l[i] = lfo_sine(i as f32 / 32.0) * 0.5;
            first_block_r[i] = lfo_triangle(i as f32 / 48.0) * 0.5;
        }
        let mut second_block_l = first_block_l;
        let mut second_block_r = first_block_r;

        assert!(
            fx.process_stereo(&mut first_block_l, &mut first_block_r)
                .is_ok()
        );
        fx.reset();
        assert_eq!(fx.telemetry().sanitized_non_finite_count, 0);
        assert_eq!(fx.telemetry().flushed_denormal_count, 0);
        assert!(
            fx.process_stereo(&mut second_block_l, &mut second_block_r)
                .is_ok()
        );

        for i in 0..128 {
            assert!(approx_eq(first_block_l[i], second_block_l[i], 1.0e-6));
            assert!(approx_eq(first_block_r[i], second_block_r[i], 1.0e-6));
        }
    }
}
