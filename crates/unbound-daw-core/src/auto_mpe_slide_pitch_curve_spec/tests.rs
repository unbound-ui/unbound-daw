use super::{
    AutomationNode, CompressionSpec, CurveSegmentShape, DeadzoneSnapSpec, LaneKind, MpeCurveLane,
    MpeSlidePitchError, MultiVoiceSlewBank, PitchBendRange, VoiceSlewConfig, cc74_to_normalized,
    compress_lane, normalized_to_cc74,
};

#[test]
fn test_curve_segment_shapes_and_bounds() -> Result<(), MpeSlidePitchError> {
    assert_eq!(CurveSegmentShape::Linear.evaluate_progress(0.5)?, 0.5);
    assert_eq!(CurveSegmentShape::Hold.evaluate_progress(0.99)?, 0.0);
    assert_eq!(CurveSegmentShape::Hold.evaluate_progress(1.0)?, 1.0);
    assert!((CurveSegmentShape::EaseIn.evaluate_progress(0.5)? - 0.25).abs() < 1e-12);
    assert!((CurveSegmentShape::EaseOut.evaluate_progress(0.5)? - 0.75).abs() < 1e-12);
    assert!((CurveSegmentShape::SCurve.evaluate_progress(0.5)? - 0.5).abs() < 1e-12);

    let tension_pos = CurveSegmentShape::ExponentialTension { tension: 0.5 };
    let val_pos = tension_pos.evaluate_progress(0.5)?;
    assert!(val_pos > 0.0 && val_pos < 0.5);

    let tension_neg = CurveSegmentShape::ExponentialTension { tension: -0.5 };
    let val_neg = tension_neg.evaluate_progress(0.5)?;
    assert!(val_neg > 0.5 && val_neg < 1.0);

    let bad_tension = CurveSegmentShape::ExponentialTension { tension: 1.5 };
    assert!(matches!(
        bad_tension.evaluate_progress(0.5),
        Err(MpeSlidePitchError::InvalidTension { .. })
    ));
    assert!(matches!(
        CurveSegmentShape::Linear.evaluate_progress(f64::NAN),
        Err(MpeSlidePitchError::NonFiniteValue { .. })
    ));
    Ok(())
}

#[test]
fn test_pitch_bend_and_cc74_mapping_roundtrip() -> Result<(), MpeSlidePitchError> {
    let range = PitchBendRange::mpe_default();
    assert_eq!(range.semitones(), 48);
    assert_eq!(range.normalized_to_bend14(0.0)?, 8_192);
    assert_eq!(range.normalized_to_bend14(1.0)?, 16_383);
    assert_eq!(range.normalized_to_bend14(-1.0)?, 0);
    assert!((range.bend14_to_semitones(8_192)?).abs() < 1e-12);
    assert!((range.bend14_to_semitones(16_383)? - 48.0).abs() < 1e-9);
    assert!((range.bend14_to_semitones(0)? + 48.0).abs() < 1e-9);
    assert!((range.semitones_to_cents(12.0)? - 1_200.0).abs() < 1e-9);

    let raw_plus = range.semitones_to_bend14(24.0)?;
    let recovered = range.bend14_to_semitones(raw_plus)?;
    assert!((recovered - 24.0).abs() < 0.02);

    assert!((cc74_to_normalized(0)?).abs() < 1e-12);
    assert!((cc74_to_normalized(127)? - 1.0).abs() < 1e-12);
    assert_eq!(normalized_to_cc74(0.5)?, 64);

    assert!(matches!(
        PitchBendRange::new(0),
        Err(MpeSlidePitchError::InvalidPitchBendRange { .. })
    ));
    assert!(matches!(
        PitchBendRange::new(97),
        Err(MpeSlidePitchError::InvalidPitchBendRange { .. })
    ));
    assert!(matches!(
        range.bend14_to_normalized(16_384),
        Err(MpeSlidePitchError::InvalidPitchBend14 { .. })
    ));
    assert!(matches!(
        cc74_to_normalized(128),
        Err(MpeSlidePitchError::InvalidCc74 { .. })
    ));
    Ok(())
}

#[test]
fn test_deadzone_and_semitone_snap() -> Result<(), MpeSlidePitchError> {
    let range = PitchBendRange::new(24)?;
    let spec = DeadzoneSnapSpec::new(0.0, 0.05, 1.0, Some(1.0))?;
    assert_eq!(spec.apply_normalized(0.04)?, 0.0);
    assert_eq!(spec.apply_normalized(-0.05)?, 0.0);
    assert!(spec.apply_normalized(0.5)? > 0.0);
    assert!(spec.apply_normalized(-0.5)? < 0.0);

    let snapped = spec.apply_semitone_snap(3.4, range)?;
    assert!((snapped - snapped.round()).abs() < 1e-9);
    assert!((spec.apply_semitone_snap(0.8, range)?).abs() < 1e-9);

    assert!(matches!(
        DeadzoneSnapSpec::new(0.0, 0.6, 0.5, None),
        Err(MpeSlidePitchError::InvalidDeadzoneRadius { .. })
    ));
    assert!(matches!(
        DeadzoneSnapSpec::new(0.0, 0.02, 1.2, None),
        Err(MpeSlidePitchError::InvalidSnapStrength { .. })
    ));
    assert!(matches!(
        DeadzoneSnapSpec::new(0.0, 0.02, 0.5, Some(0.0)),
        Err(MpeSlidePitchError::InvalidSnapStep { .. })
    ));
    Ok(())
}

#[test]
fn test_multi_voice_independent_slew_smoothing() -> Result<(), MpeSlidePitchError> {
    let deadzone = DeadzoneSnapSpec::pitch_center_default();
    let fast_cfg = VoiceSlewConfig::new(48_000.0, 2.0, 20.0, deadzone)?;
    let slow_cfg = VoiceSlewConfig::new(48_000.0, 50.0, 2.0, deadzone)?;

    let mut bank = MultiVoiceSlewBank::new();
    bank.register_voice(1, fast_cfg, 0.0)?;
    bank.register_voice(2, slow_cfg, 0.0)?;
    assert_eq!(bank.voice_count(), 2);

    for _ in 0..240 {
        let _ = bank.step_voice(1, 1.0)?;
        let _ = bank.step_voice(2, 1.0)?;
    }

    let v1 = bank.voice_value(1)?;
    let v2 = bank.voice_value(2)?;
    assert!(v1 > v2);
    assert!(v1 > 0.9);
    assert!(v2 < 0.25);

    let digest_before_reset = bank.digest_fnv1a64();
    bank.reset_all(0.0)?;
    assert_eq!(bank.voice_value(1)?, 0.0);
    assert_eq!(bank.voice_value(2)?, 0.0);
    assert_ne!(bank.digest_fnv1a64(), digest_before_reset);

    assert!(matches!(
        bank.step_voice(16, 0.5),
        Err(MpeSlidePitchError::InvalidVoiceChannel { .. })
    ));
    assert!(matches!(
        bank.step_voice(3, 0.5),
        Err(MpeSlidePitchError::VoiceNotRegistered { .. })
    ));
    Ok(())
}

#[test]
fn test_lane_sampling_validation_and_compression() -> Result<(), MpeSlidePitchError> {
    let nodes = vec![
        AutomationNode::new(0, 0.0, CurveSegmentShape::Linear, 0.0, 1.0)?,
        AutomationNode::new(100, 0.25, CurveSegmentShape::Linear, 0.0, 1.0)?,
        AutomationNode::new(200, 0.5, CurveSegmentShape::Linear, 0.0, 1.0)?,
        AutomationNode::new(300, 0.75, CurveSegmentShape::Linear, 0.0, 1.0)?,
        AutomationNode::new(400, 1.0, CurveSegmentShape::Hold, 0.0, 1.0)?,
        AutomationNode::new(600, 0.2, CurveSegmentShape::Linear, 0.0, 1.0)?,
    ];
    let lane = MpeCurveLane::new(1, LaneKind::SlideCc74, nodes)?;
    assert!((lane.sample_at(150)? - 0.375).abs() < 1e-12);
    assert!((lane.sample_at(500)? - 1.0).abs() < 1e-12);
    assert!((lane.sample_at(600)? - 0.2).abs() < 1e-12);

    let report = compress_lane(&lane, CompressionSpec::new(0.01, 0, true)?)?;
    assert_eq!(report.original_count, 6);
    assert_eq!(report.compressed_count, 3);
    assert_eq!(report.removed_count, 3);
    assert!(report.max_error <= 0.01);
    assert!((report.compression_ratio - 0.5).abs() < 1e-12);
    assert_eq!(report.digest_fnv1a64, report.lane.digest_fnv1a64());

    let bad_order = vec![
        AutomationNode::new(100, 0.1, CurveSegmentShape::Linear, 0.0, 1.0)?,
        AutomationNode::new(100, 0.2, CurveSegmentShape::Linear, 0.0, 1.0)?,
    ];
    assert!(matches!(
        MpeCurveLane::new(1, LaneKind::SlideCc74, bad_order),
        Err(MpeSlidePitchError::InvalidNodeOrder { .. })
    ));
    assert!(matches!(
        MpeCurveLane::new(1, LaneKind::SlideCc74, Vec::new()),
        Err(MpeSlidePitchError::EmptyLane)
    ));
    Ok(())
}

#[test]
fn test_error_messages_are_chinese() -> Result<(), MpeSlidePitchError> {
    let err = MpeSlidePitchError::InvalidPitchBendRange { semitones: 120 };
    let msg = err.to_string();
    assert!(msg.contains("弯音范围"));
    assert!(msg.contains("120"));
    assert!(LaneKind::SlideCc74.label_zh().contains("CC74"));
    assert_eq!(LaneKind::PitchBendNormalized.label_zh(), "多维弯音");
    assert_eq!(CurveSegmentShape::SCurve.label_zh(), "S 型平滑");
    Ok(())
}
