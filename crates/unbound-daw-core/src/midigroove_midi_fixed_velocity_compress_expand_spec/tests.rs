use super::*;

#[test]
fn fixed_hard_velocity_maps_all_active_values() {
    let fixed = FixedVelocitySpec::hard(96);
    assert!(fixed.is_ok());
    let Ok(fixed) = fixed else {
        return;
    };
    let spec = VelocityRemapSpec {
        mode: VelocityTransformMode::Fixed(fixed),
        deadzone: VelocityDeadzone::standard(),
        channel_filter: None,
    };
    let lut = compile_velocity_lut(&spec);
    assert!(lut.is_ok());
    let Ok(lut) = lut else {
        return;
    };
    assert_eq!(lut.lookup_rt(0), 1);
    for vel in 1..=127u8 {
        assert_eq!(lut.lookup_rt(vel), 96);
    }
    assert!(is_monotonic_non_decreasing(&lut));
}

#[test]
fn fixed_blend_interpolates_deterministically() {
    let spec = VelocityRemapSpec {
        mode: VelocityTransformMode::Fixed(FixedVelocitySpec {
            target_velocity: 100,
            blend_bps: 5_000,
            rounding: VelocityRoundingMode::NearestHalfUp,
        }),
        deadzone: VelocityDeadzone::standard(),
        channel_filter: None,
    };
    let out = remap_single_velocity(60, &spec, 0);
    assert!(out.is_ok());
    let Ok(out) = out else {
        return;
    };
    assert_eq!(out.remapped_velocity, 80);
    assert!(!out.was_floor_clamped);
    assert!(!out.was_ceiling_clamped);
}

#[test]
fn linear_compression_pulls_extremes_toward_pivot() {
    let spec = VelocityRemapSpec {
        mode: VelocityTransformMode::LinearCompressExpand(LinearCompressExpandSpec {
            pivot: 64,
            ratio_bps: 5_000,
            mode: LinearRemapMode::Compress,
            input_low: 1,
            input_high: 127,
            output_low: 1,
            output_high: 127,
            makeup_offset: 0,
            rounding: VelocityRoundingMode::NearestHalfUp,
        }),
        deadzone: VelocityDeadzone::standard(),
        channel_filter: None,
    };
    let low = remap_single_velocity(24, &spec, 0);
    let mid = remap_single_velocity(64, &spec, 1);
    let high = remap_single_velocity(104, &spec, 2);
    assert_eq!(low.map(|o| o.remapped_velocity), Ok(44));
    assert_eq!(mid.map(|o| o.remapped_velocity), Ok(64));
    assert_eq!(high.map(|o| o.remapped_velocity), Ok(84));
}

#[test]
fn linear_expansion_pushes_extremes_away_and_clamps_deadzone() {
    let deadzone = VelocityDeadzone::new(12, 118, ZeroVelocityPolicy::LiftToMinFloor);
    assert!(deadzone.is_ok());
    let Ok(deadzone) = deadzone else {
        return;
    };
    let spec = VelocityRemapSpec {
        mode: VelocityTransformMode::LinearCompressExpand(LinearCompressExpandSpec {
            pivot: 64,
            ratio_bps: 20_000,
            mode: LinearRemapMode::Expand,
            input_low: 1,
            input_high: 127,
            output_low: 1,
            output_high: 127,
            makeup_offset: 0,
            rounding: VelocityRoundingMode::NearestHalfUp,
        }),
        deadzone,
        channel_filter: None,
    };
    let low = remap_single_velocity(30, &spec, 0);
    let high = remap_single_velocity(100, &spec, 1);
    let Ok(low) = low else {
        return;
    };
    let Ok(high) = high else {
        return;
    };
    assert_eq!(low.remapped_velocity, 12);
    assert!(low.was_floor_clamped);
    assert_eq!(high.remapped_velocity, 118);
    assert!(high.was_ceiling_clamped);
}

#[test]
fn zero_velocity_policies_prevent_silent_note_drop() {
    let reject_spec = VelocityRemapSpec {
        mode: VelocityTransformMode::Identity,
        deadzone: VelocityDeadzone {
            min_floor: 8,
            max_ceiling: 120,
            zero_policy: ZeroVelocityPolicy::Reject,
        },
        channel_filter: None,
    };
    assert_eq!(
        remap_single_velocity(0, &reject_spec, 3),
        Err(VelocityRemapError::ZeroNoteOnVelocity { index: 3 })
    );

    let lift_spec = VelocityRemapSpec {
        mode: VelocityTransformMode::Identity,
        deadzone: VelocityDeadzone {
            min_floor: 8,
            max_ceiling: 120,
            zero_policy: ZeroVelocityPolicy::LiftToMinFloor,
        },
        channel_filter: None,
    };
    let lifted = remap_single_velocity(0, &lift_spec, 0);
    assert_eq!(lifted.map(|o| o.remapped_velocity), Ok(8));

    let note_off_spec = VelocityRemapSpec {
        mode: VelocityTransformMode::Identity,
        deadzone: VelocityDeadzone {
            min_floor: 8,
            max_ceiling: 120,
            zero_policy: ZeroVelocityPolicy::PreserveAsNoteOff,
        },
        channel_filter: None,
    };
    let preserved = remap_single_velocity(0, &note_off_spec, 0);
    assert!(preserved.is_ok());
    let Ok(preserved) = preserved else {
        return;
    };
    assert_eq!(preserved.remapped_velocity, 0);
    assert!(preserved.was_note_off_preserved);
}

#[test]
fn negative_makeup_offset_never_drops_active_note_to_zero() {
    let spec = VelocityRemapSpec {
        mode: VelocityTransformMode::LinearCompressExpand(LinearCompressExpandSpec {
            pivot: 64,
            ratio_bps: 10_000,
            mode: LinearRemapMode::Auto,
            input_low: 1,
            input_high: 127,
            output_low: 1,
            output_high: 127,
            makeup_offset: -120,
            rounding: VelocityRoundingMode::Floor,
        }),
        deadzone: VelocityDeadzone::standard(),
        channel_filter: None,
    };
    let out = remap_single_velocity(10, &spec, 0);
    assert!(out.is_ok());
    let Ok(out) = out else {
        return;
    };
    assert_eq!(out.remapped_velocity, 1);
    assert!(out.was_floor_clamped);
}

#[test]
fn window_mapping_scales_narrow_input_to_full_output() {
    let spec = VelocityRemapSpec {
        mode: VelocityTransformMode::LinearCompressExpand(LinearCompressExpandSpec {
            pivot: 64,
            ratio_bps: 10_000,
            mode: LinearRemapMode::Auto,
            input_low: 32,
            input_high: 96,
            output_low: 16,
            output_high: 112,
            makeup_offset: 0,
            rounding: VelocityRoundingMode::NearestHalfUp,
        }),
        deadzone: VelocityDeadzone::standard(),
        channel_filter: None,
    };
    assert_eq!(
        remap_single_velocity(10, &spec, 0).map(|o| o.remapped_velocity),
        Ok(16)
    );
    assert_eq!(
        remap_single_velocity(64, &spec, 1).map(|o| o.remapped_velocity),
        Ok(64)
    );
    assert_eq!(
        remap_single_velocity(120, &spec, 2).map(|o| o.remapped_velocity),
        Ok(112)
    );
}

#[test]
fn batch_remap_respects_channel_filter_and_reports_stats() {
    let spec = VelocityRemapSpec {
        mode: VelocityTransformMode::Fixed(FixedVelocitySpec {
            target_velocity: 90,
            blend_bps: 10_000,
            rounding: VelocityRoundingMode::NearestHalfUp,
        }),
        deadzone: VelocityDeadzone {
            min_floor: 10,
            max_ceiling: 120,
            zero_policy: ZeroVelocityPolicy::LiftToMinFloor,
        },
        channel_filter: Some(1),
    };
    let events = vec![
        MidiVelocityEvent {
            note_id: 101,
            tick: 0,
            channel: 1,
            pitch: 60,
            velocity: 40,
        },
        MidiVelocityEvent {
            note_id: 102,
            tick: 240,
            channel: 1,
            pitch: 62,
            velocity: 0,
        },
        MidiVelocityEvent {
            note_id: 103,
            tick: 480,
            channel: 2,
            pitch: 64,
            velocity: 55,
        },
    ];
    let report = remap_event_batch(&events, &spec);
    assert!(report.is_ok());
    let Ok(report) = report else {
        return;
    };
    assert_eq!(report.total_events, 3);
    assert_eq!(report.remapped_count, 2);
    assert_eq!(report.zero_lifted_count, 1);
    assert_eq!(report.bypassed_channel_count, 1);
    assert_eq!(report.min_output_active, Some(10));
    assert_eq!(report.max_output_active, Some(90));
    assert_eq!(report.channel_counts.get(&1), Some(&2));
    assert_eq!(report.channel_counts.get(&2), Some(&1));
}

#[test]
fn validation_rejects_illegal_parameters_with_chinese_messages() {
    let bad_compress = VelocityRemapSpec {
        mode: VelocityTransformMode::LinearCompressExpand(LinearCompressExpandSpec {
            pivot: 64,
            ratio_bps: 15_000,
            mode: LinearRemapMode::Compress,
            input_low: 1,
            input_high: 127,
            output_low: 1,
            output_high: 127,
            makeup_offset: 0,
            rounding: VelocityRoundingMode::NearestHalfUp,
        }),
        deadzone: VelocityDeadzone::standard(),
        channel_filter: None,
    };
    let err = bad_compress.validate();
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.to_string().contains("缩放倍率"));
    }

    let bad_expand = VelocityRemapSpec {
        mode: VelocityTransformMode::LinearCompressExpand(LinearCompressExpandSpec {
            pivot: 64,
            ratio_bps: 5_000,
            mode: LinearRemapMode::Expand,
            input_low: 1,
            input_high: 127,
            output_low: 1,
            output_high: 127,
            makeup_offset: 0,
            rounding: VelocityRoundingMode::NearestHalfUp,
        }),
        deadzone: VelocityDeadzone::standard(),
        channel_filter: None,
    };
    assert!(bad_expand.validate().is_err());

    let bad_zone = VelocityDeadzone::new(90, 40, ZeroVelocityPolicy::LiftToMinFloor);
    assert!(bad_zone.is_err());

    let bad_fixed = FixedVelocitySpec::hard(0);
    assert!(bad_fixed.is_err());

    let bad_empty = remap_event_batch(
        &[],
        &VelocityRemapSpec {
            mode: VelocityTransformMode::Identity,
            deadzone: VelocityDeadzone::standard(),
            channel_filter: None,
        },
    );
    assert_eq!(bad_empty, Err(VelocityRemapError::EmptyEventBatch));
}

#[test]
fn lut_checked_respects_reject_and_bounds() {
    let spec = VelocityRemapSpec {
        mode: VelocityTransformMode::Identity,
        deadzone: VelocityDeadzone {
            min_floor: 5,
            max_ceiling: 122,
            zero_policy: ZeroVelocityPolicy::Reject,
        },
        channel_filter: None,
    };
    let lut = compile_velocity_lut(&spec);
    assert!(lut.is_ok());
    let Ok(lut) = lut else {
        return;
    };
    assert_eq!(
        lut.lookup_checked(0),
        Err(VelocityRemapError::ZeroNoteOnVelocity { index: 0 })
    );
    assert_eq!(lut.lookup_checked(1), Ok(5));
    assert_eq!(lut.lookup_checked(64), Ok(64));
    assert_eq!(lut.lookup_checked(127), Ok(122));
    assert!(lut.lookup_checked(128).is_err());
    assert!(is_monotonic_non_decreasing(&lut));
}

#[test]
fn verify_no_zero_note_on_drop_detects_violation() {
    let bad = [VelocityRemapOutcome {
        note_id: 77,
        channel: 0,
        pitch: 60,
        original_velocity: 48,
        remapped_velocity: 0,
        was_zero_input: false,
        was_note_off_preserved: false,
        was_floor_clamped: false,
        was_ceiling_clamped: false,
        was_bypassed_by_channel: false,
    }];
    assert_eq!(
        verify_no_zero_note_on_drop(&bad),
        Err(VelocityRemapError::ZeroNoteOnDropDetected { note_id: 77 })
    );
}

#[test]
fn rounding_modes_handle_half_and_fractional_cases() {
    let make_spec = |rounding: VelocityRoundingMode| VelocityRemapSpec {
        mode: VelocityTransformMode::Fixed(FixedVelocitySpec {
            target_velocity: 61,
            blend_bps: 5_000,
            rounding,
        }),
        deadzone: VelocityDeadzone::standard(),
        channel_filter: None,
    };
    assert_eq!(
        remap_single_velocity(60, &make_spec(VelocityRoundingMode::Floor), 0)
            .map(|o| o.remapped_velocity),
        Ok(60)
    );
    assert_eq!(
        remap_single_velocity(60, &make_spec(VelocityRoundingMode::Ceil), 0)
            .map(|o| o.remapped_velocity),
        Ok(61)
    );
    assert_eq!(
        remap_single_velocity(60, &make_spec(VelocityRoundingMode::NearestHalfUp), 0)
            .map(|o| o.remapped_velocity),
        Ok(61)
    );
}
