use super::{
    PitchBendBank, PitchBendConfig, PitchBendError, PitchBendRaw, PitchBendSmoother, SmoothingMode,
    semitones_to_ratio,
};

fn approx_eq(left: f64, right: f64, tolerance: f64) -> bool {
    (left - right).abs() <= tolerance
}

#[test]
fn raw_bytes_roundtrip_and_bounds() {
    let center = PitchBendRaw::center();
    assert_eq!(center.value(), 8192);
    assert_eq!(center.signed_offset(), 0);
    assert!(center.is_center());
    assert_eq!(center.to_bytes(), (0, 64));

    let rebuilt = PitchBendRaw::from_bytes(0, 64);
    assert_eq!(rebuilt, Ok(center));

    let minimum = PitchBendRaw::minimum();
    assert_eq!(minimum.signed_offset(), -8192);
    assert_eq!(minimum.to_bytes(), (0, 0));

    let maximum = PitchBendRaw::maximum();
    assert_eq!(maximum.signed_offset(), 8191);
    assert_eq!(maximum.to_bytes(), (127, 127));

    assert_eq!(
        PitchBendRaw::new(16384),
        Err(PitchBendError::RawOutOfRange(16384))
    );
    assert_eq!(
        PitchBendRaw::from_bytes(128, 64),
        Err(PitchBendError::DataByteOutOfRange {
            is_msb: false,
            value: 128,
        })
    );
    assert_eq!(
        PitchBendRaw::from_bytes(0, 200),
        Err(PitchBendError::DataByteOutOfRange {
            is_msb: true,
            value: 200,
        })
    );
}

#[test]
fn error_messages_are_simplified_chinese() {
    let err = PitchBendError::RawOutOfRange(20000);
    let msg = err.to_string();
    assert!(msg.contains("弯音轮"));
    assert!(msg.contains("20000"));

    let ch_err = PitchBendError::ChannelNotRegistered(3);
    assert!(ch_err.to_string().contains("尚未注册"));
}

#[test]
fn config_validation_rejects_invalid_inputs() {
    assert!(matches!(
        PitchBendConfig::new(5000, 2.0, 2.0, SmoothingMode::Immediate, 48_000.0),
        Err(PitchBendError::DeadzoneOutOfRange {
            deadzone: 5000,
            limit: 4096,
        })
    ));
    assert!(matches!(
        PitchBendConfig::new(64, 0.0, 2.0, SmoothingMode::Immediate, 48_000.0),
        Err(PitchBendError::InvalidSemitoneRange { is_up: false, .. })
    ));
    assert!(matches!(
        PitchBendConfig::new(64, 12.0, 120.0, SmoothingMode::Immediate, 48_000.0),
        Err(PitchBendError::InvalidSemitoneRange { is_up: true, .. })
    ));
    assert!(matches!(
        PitchBendConfig::new(64, 2.0, 2.0, SmoothingMode::Immediate, 0.0),
        Err(PitchBendError::InvalidSampleRate(_))
    ));
    assert!(matches!(
        PitchBendConfig::new(
            64,
            2.0,
            2.0,
            SmoothingMode::Linear { ramp_samples: 0 },
            48_000.0,
        ),
        Err(PitchBendError::InvalidLinearRampSamples(0))
    ));
    assert!(matches!(
        PitchBendConfig::new(
            64,
            2.0,
            2.0,
            SmoothingMode::OnePole {
                time_constant_ms: -1.0,
            },
            48_000.0,
        ),
        Err(PitchBendError::InvalidTimeConstantMs(_))
    ));
}

#[test]
fn center_deadzone_clamps_and_stays_continuous() {
    let config = PitchBendConfig::asymmetric_with_deadzone(
        256,
        12.0,
        2.0,
        SmoothingMode::Immediate,
        48_000.0,
    );
    assert!(config.is_ok());
    let Ok(config) = config else {
        return;
    };

    for raw_val in (8192 - 256)..=(8192 + 256) {
        let Ok(raw) = PitchBendRaw::new(raw_val) else {
            return;
        };
        let mapping = config.map_raw(raw);
        assert!(mapping.in_deadzone);
        assert_eq!(mapping.normalized, 0.0);
        assert_eq!(mapping.semitones, 0.0);
        assert_eq!(mapping.frequency_ratio, 1.0);
    }

    let Ok(just_above) = PitchBendRaw::new(8192 + 257) else {
        return;
    };
    let above_map = config.map_raw(just_above);
    assert!(!above_map.in_deadzone);
    assert!(above_map.normalized > 0.0 && above_map.normalized < 0.001);
    assert!(above_map.semitones > 0.0 && above_map.semitones < 0.002);

    let Ok(just_below) = PitchBendRaw::new(8192 - 257) else {
        return;
    };
    let below_map = config.map_raw(just_below);
    assert!(!below_map.in_deadzone);
    assert!(below_map.normalized < 0.0 && below_map.normalized > -0.001);
    assert!(below_map.semitones < 0.0 && below_map.semitones > -0.003);
}

#[test]
fn asymmetric_up_down_ranges_map_full_scale() {
    let Ok(config) = PitchBendConfig::asymmetric_with_deadzone(
        128,
        12.0,
        2.0,
        SmoothingMode::Immediate,
        48_000.0,
    ) else {
        return;
    };

    let down_map = config.map_raw(PitchBendRaw::minimum());
    assert!(approx_eq(down_map.normalized, -1.0, 1e-12));
    assert!(approx_eq(down_map.semitones, -12.0, 1e-12));
    assert!(approx_eq(down_map.frequency_ratio, 0.5, 1e-12));

    let up_map = config.map_raw(PitchBendRaw::maximum());
    assert!(approx_eq(up_map.normalized, 1.0, 1e-12));
    assert!(approx_eq(up_map.semitones, 2.0, 1e-12));
    assert!(approx_eq(
        up_map.frequency_ratio,
        semitones_to_ratio(2.0),
        1e-12
    ));
}

#[test]
fn linear_smoother_reaches_target_in_exact_samples() {
    let Ok(config) = PitchBendConfig::new(
        0,
        12.0,
        4.0,
        SmoothingMode::Linear { ramp_samples: 4 },
        48_000.0,
    ) else {
        return;
    };
    let Ok(mut smoother) = PitchBendSmoother::new(config) else {
        return;
    };

    smoother.set_target_raw(PitchBendRaw::maximum());
    let mut block = [0.0; 5];
    smoother.fill_block(&mut block);

    assert!(approx_eq(block[0], 1.0, 1e-12));
    assert!(approx_eq(block[1], 2.0, 1e-12));
    assert!(approx_eq(block[2], 3.0, 1e-12));
    assert!(approx_eq(block[3], 4.0, 1e-12));
    assert!(approx_eq(block[4], 4.0, 1e-12));
    assert!(smoother.is_settled(1e-12));
}

#[test]
fn one_pole_smoother_converges_monotonically() {
    let Ok(config) = PitchBendConfig::new(
        64,
        12.0,
        2.0,
        SmoothingMode::OnePole {
            time_constant_ms: 5.0,
        },
        1_000.0,
    ) else {
        return;
    };
    let Ok(mut smoother) = PitchBendSmoother::new(config) else {
        return;
    };

    smoother.set_target_raw(PitchBendRaw::maximum());
    let mut prev = smoother.current_semitones();
    for _ in 0..40 {
        let next = smoother.next_sample();
        assert!(next >= prev);
        assert!(next <= 2.0);
        prev = next;
    }
    assert!(smoother.is_settled(0.01));
    smoother.snap_to_target();
    assert!(approx_eq(smoother.current_semitones(), 2.0, 1e-12));
}

#[test]
fn bank_manages_channels_in_sorted_order() {
    let mut bank = PitchBendBank::new();
    let Ok(cfg_ch2) = PitchBendConfig::standard_two_semitones(48_000.0) else {
        return;
    };
    let Ok(cfg_ch0) = PitchBendConfig::asymmetric_with_deadzone(
        100,
        12.0,
        3.0,
        SmoothingMode::Immediate,
        48_000.0,
    ) else {
        return;
    };

    assert_eq!(
        bank.register_channel(16, cfg_ch2),
        Err(PitchBendError::ChannelOutOfRange(16))
    );
    assert_eq!(
        bank.apply_message(0, 0, 64),
        Err(PitchBendError::ChannelNotRegistered(0))
    );

    assert_eq!(bank.register_channel(2, cfg_ch2), Ok(()));
    assert_eq!(bank.register_channel(0, cfg_ch0), Ok(()));

    let active: Vec<u8> = bank.active_channels().into_iter().collect();
    assert_eq!(active, vec![0, 2]);

    assert!(bank.apply_message(0, 127, 127).is_ok());
    assert!(bank.apply_message(2, 0, 0).is_ok());

    let advanced = bank.advance_channel(0, 4);
    assert_eq!(advanced, Ok(3.0));

    let snapshots = bank.snapshot_all();
    assert_eq!(snapshots.len(), 2);
    let snap0 = snapshots.get(&0);
    let snap2 = snapshots.get(&2);
    assert!(snap0.is_some());
    assert!(snap2.is_some());
    if let (Some(s0), Some(s2)) = (snap0, snap2) {
        assert!(approx_eq(s0.target_semitones, 3.0, 1e-12));
        assert!(approx_eq(s2.target_semitones, -2.0, 1e-12));
        assert!(!s0.in_deadzone);
        assert!(!s2.in_deadzone);
    }

    bank.reset_all();
    let after_reset = bank.snapshot_all();
    if let Some(s0) = after_reset.get(&0) {
        assert!(s0.in_deadzone);
        assert_eq!(s0.current_semitones, 0.0);
    }
}
