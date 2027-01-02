use super::*;

#[test]
fn test_cents_ratio_roundtrip() {
    let cases = [-2400, -1200, -700, -100, 0, 50, 100, 700, 1200, 2400];
    for c in cases {
        let ratio = cents_to_ratio(c).ok();
        assert!(ratio.is_some());
        if let Some(r) = ratio {
            let back = ratio_to_cents(r).ok();
            assert!(back.is_some());
            if let Some(b) = back {
                assert!((b - c as f64).abs() < 1e-6);
            }
        }
    }
}

#[test]
fn test_ratio_to_cents_rejects_invalid() {
    assert_eq!(ratio_to_cents(0.0), Err(PitchShiftError::NonFiniteRatio));
    assert_eq!(ratio_to_cents(-1.5), Err(PitchShiftError::NonFiniteRatio));
    assert_eq!(
        ratio_to_cents(f64::NAN),
        Err(PitchShiftError::NonFiniteRatio)
    );
    assert_eq!(
        ratio_to_cents(f64::INFINITY),
        Err(PitchShiftError::NonFiniteRatio)
    );
}

#[test]
fn test_decompose_and_compose() {
    assert_eq!(decompose_total_cents(1250), (12, 50));
    assert_eq!(decompose_total_cents(-1250), (-12, -50));
    assert_eq!(decompose_total_cents(0), (0, 0));
    assert_eq!(compose_total_cents(12, 50), Ok(1250));
    assert_eq!(compose_total_cents(-12, -50), Ok(-1250));
    assert_eq!(compose_total_cents(3, -25), Ok(275));
}

#[test]
fn test_format_and_parse_offset() {
    let formatted = format_pitch_offset(7, 25);
    assert_eq!(formatted, "+7st +25ct");
    assert_eq!(parse_pitch_offset(&formatted), Ok((7, 25)));

    let neg = format_pitch_offset(-12, -15);
    assert_eq!(neg, "-12st -15ct");
    assert_eq!(parse_pitch_offset(&neg), Ok((-12, -15)));

    assert!(parse_pitch_offset("invalid").is_err());
    assert!(parse_pitch_offset("+12").is_err());
    assert!(parse_pitch_offset("").is_err());
}

#[test]
fn test_bounds_validation() {
    let bounds = default_studio_bounds();
    assert_eq!(bounds.validate(), Ok(()));

    let mut bad = bounds.clone();
    bad.min_semitones = 10;
    bad.max_semitones = 5;
    assert!(bad.validate().is_err());

    let mut bad_margin = bounds.clone();
    bad_margin.warning_margin_cents = -1;
    assert!(bad_margin.validate().is_err());

    let mut bad_overlap = bounds;
    bad_overlap.max_overlap_permille = 1000;
    assert!(bad_overlap.validate().is_err());
}

#[test]
fn test_boundary_modes() {
    let bounds = default_studio_bounds();

    assert_eq!(
        apply_boundary_mode(0, &bounds, BoundaryMode::Reject),
        Ok((0, GuardStatus::WithinBounds))
    );
    assert_eq!(
        apply_boundary_mode(4700, &bounds, BoundaryMode::Reject),
        Ok((4700, GuardStatus::NearUpperBound))
    );
    assert_eq!(
        apply_boundary_mode(-4700, &bounds, BoundaryMode::Reject),
        Ok((-4700, GuardStatus::NearLowerBound))
    );
    assert!(apply_boundary_mode(5000, &bounds, BoundaryMode::Reject).is_err());
    assert_eq!(
        apply_boundary_mode(5000, &bounds, BoundaryMode::ClampToBounds),
        Ok((4800, GuardStatus::ClampedUpper))
    );
    assert_eq!(
        apply_boundary_mode(-5000, &bounds, BoundaryMode::ClampToBounds),
        Ok((-4800, GuardStatus::ClampedLower))
    );
    assert_eq!(
        apply_boundary_mode(5100, &bounds, BoundaryMode::WrapOctave),
        Ok((3900, GuardStatus::WrappedOctave))
    );
    assert_eq!(
        apply_boundary_mode(-5100, &bounds, BoundaryMode::WrapOctave),
        Ok((-3900, GuardStatus::WrappedOctave))
    );
}

#[test]
fn test_spec_validation_and_algorithm_constraints() {
    let bounds = default_studio_bounds();
    let neutral = PitchShiftSpec::neutral();
    assert_eq!(
        neutral.validate_with_bounds(&bounds),
        Ok(GuardStatus::WithinBounds)
    );

    let mut tape = PitchShiftSpec::from_total_cents(1200, PitchAlgorithm::TapeVarispeed);
    assert_eq!(
        tape.validate_with_bounds(&bounds),
        Ok(GuardStatus::WithinBounds)
    );

    tape.lock_tempo = true;
    assert!(matches!(
        tape.validate_with_bounds(&bounds),
        Err(PitchShiftError::UnsupportedAlgorithmParameter { .. })
    ));

    tape.lock_tempo = false;
    tape.preserve_formant = true;
    assert!(matches!(
        tape.validate_with_bounds(&bounds),
        Err(PitchShiftError::UnsupportedAlgorithmParameter { .. })
    ));
}

#[test]
fn test_playback_duration_and_nyquist() {
    let locked = PitchShiftSpec::from_total_cents(1200, PitchAlgorithm::ElastiquePro);
    assert_eq!(locked.playback_duration_frames(48000), Ok(48000));

    let tape_up = PitchShiftSpec::from_total_cents(1200, PitchAlgorithm::TapeVarispeed);
    assert_eq!(tape_up.playback_duration_frames(48000), Ok(24000));

    let nyquist = tape_up.effective_nyquist_limit_hz(48000.0).ok();
    assert!(nyquist.is_some());
    if let Some(hz) = nyquist {
        assert!((hz - 12000.0).abs() < 1e-3);
    }

    assert_eq!(
        tape_up.effective_nyquist_limit_hz(0.0),
        Err(PitchShiftError::NonFiniteSampleRate)
    );
}

#[test]
fn test_snap_to_scale() {
    let spec = PitchShiftSpec::from_total_cents(160, PitchAlgorithm::ElastiquePro);
    let snapped = spec.snap_to_scale(SnapScale::MajorPentatonic).ok();
    assert!(snapped.is_some());
    if let Some(s) = snapped {
        assert_eq!(s.total_cents(), Ok(200));
    }

    let oct_spec = PitchShiftSpec::from_total_cents(500, PitchAlgorithm::ElastiquePro);
    let oct_snapped = oct_spec.snap_to_scale(SnapScale::OctavesOnly).ok();
    assert!(oct_snapped.is_some());
    if let Some(s) = oct_snapped {
        assert_eq!(s.total_cents(), Ok(0));
    }
}

#[test]
fn test_registry_lifecycle_and_lock() {
    let mut reg = PitchShiftRegistry::default();
    assert_eq!(reg.register_clip("vocal_01", 48000.0, 96000), Ok(()));
    assert!(matches!(
        reg.register_clip("vocal_01", 48000.0, 96000),
        Err(PitchShiftError::DuplicateClipId(_))
    ));
    assert!(matches!(
        reg.register_clip("   ", 48000.0, 96000),
        Err(PitchShiftError::EmptyClipId)
    ));

    let spec = PitchShiftSpec::from_total_cents(500, PitchAlgorithm::FormantPreserving);
    let report =
        reg.apply_pitch_shift("vocal_01", spec.clone(), BoundaryMode::Reject, "升降调测试");
    assert!(report.is_ok());
    assert_eq!(reg.total_clip_count(), 1);
    assert_eq!(reg.history().len(), 1);

    assert_eq!(reg.lock_clip("vocal_01"), Ok(()));
    assert!(reg.is_clip_locked("vocal_01"));
    assert!(matches!(
        reg.apply_pitch_shift("vocal_01", spec, BoundaryMode::Reject, "锁定测试"),
        Err(PitchShiftError::ClipLocked(_))
    ));

    assert_eq!(reg.unlock_clip("vocal_01"), Ok(()));
    assert!(reg.reset_clip("vocal_01").is_ok());
    assert!(reg.remove_clip("vocal_01").is_ok());
    assert_eq!(reg.total_clip_count(), 0);
}

#[test]
fn test_registry_batch_transpose_and_presets() {
    let mut reg = PitchShiftRegistry::default();
    assert_eq!(reg.register_clip("kick", 44100.0, 44100), Ok(()));
    assert_eq!(reg.register_clip("snare", 44100.0, 44100), Ok(()));

    let preset = PitchShiftPreset {
        name: "高八度".to_string(),
        description: "提升一个八度".to_string(),
        spec: PitchShiftSpec::from_total_cents(1200, PitchAlgorithm::ElastiquePro),
    };
    assert_eq!(reg.register_preset(preset), Ok(()));
    assert!(
        reg.apply_preset("kick", "高八度", BoundaryMode::Reject)
            .is_ok()
    );

    let batch = reg.batch_transpose(&["kick", "snare"], 3600, BoundaryMode::ClampToBounds);
    assert!(batch.is_ok());
    if let Ok(map) = batch {
        assert_eq!(map.get("kick").map(|r| r.applied_total_cents), Some(4800));
        assert_eq!(
            map.get("kick").map(|r| r.status),
            Some(GuardStatus::NearUpperBound)
        );
    }

    let near = reg.list_clips_near_bounds();
    assert!(near.contains(&"kick".to_string()));
    let summary = reg.summary_by_algorithm();
    assert_eq!(summary.get(&PitchAlgorithm::ElastiquePro), Some(&2));
    let exported = reg.export_report();
    assert!(exported.contains("音频片段移调统计: 共 2 个片段"));
}
