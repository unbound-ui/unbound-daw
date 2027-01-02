use super::*;

fn build_test_audio(sample_rate: u32, hit_positions_sec: &[f64], total_sec: f64) -> Vec<f32> {
    let total_frames = ((sample_rate as f64) * total_sec).round() as usize;
    let mut buf = vec![0.0_f32; total_frames];
    for (idx, pos_sec) in hit_positions_sec.iter().enumerate() {
        let start = ((*pos_sec) * (sample_rate as f64)).round() as usize;
        let len = (sample_rate as usize) / 18;
        let freq = if idx % 2 == 0 { 110.0_f64 } else { 3200.0_f64 };
        for offset in 0..len {
            let i = start + offset;
            if i >= total_frames {
                break;
            }
            let t = (offset as f64) / (sample_rate as f64);
            let env = (-t * 28.0).exp();
            let wave = (2.0 * std::f64::consts::PI * freq * t).sin();
            buf[i] += (env * wave * 0.9) as f32;
        }
    }
    buf
}

fn build_four_bar_map(tempo_bpm: f64, ppq: u32) -> Result<WarpMarkerMap, WarpSpecError> {
    let sr = SampleRateHz::new(48_000)?;
    let total_ticks = (ppq as i64) * 16;
    let total_frames = sr
        .ticks_to_frames(total_ticks as f64, tempo_bpm, ppq)?
        .round() as u64;
    WarpMarkerMap::new(
        ClipId(1001),
        sr,
        ppq,
        tempo_bpm,
        SourceFrame(0),
        SourceFrame(total_frames),
        TimelineTick(0),
        TimelineTick(total_ticks),
    )
}

#[test]
fn test_sample_rate_and_time_signature_validation() -> Result<(), WarpSpecError> {
    let sr = SampleRateHz::new(48_000)?;
    let ticks = sr.frames_to_ticks(24_000, 120.0, 960)?;
    assert!((ticks - 960.0).abs() < 1e-6);
    let frames = sr.ticks_to_frames(960.0, 120.0, 960)?;
    assert!((frames - 24_000.0).abs() < 1e-6);

    assert!(SampleRateHz::new(1_000).is_err());
    assert!(SampleRateHz::new(1_000_000).is_err());
    assert!(TimeSignature::new(0, 4).is_err());
    assert!(TimeSignature::new(4, 3).is_err());

    let ts = TimeSignature::new(3, 4)?;
    assert_eq!(ts.ticks_per_bar(960)?, 2_880);
    let err_msg = format!("{}", WarpSpecError::InvalidSampleRate { value: 1_000 });
    assert!(err_msg.contains("采样率"));
    Ok(())
}

#[test]
fn test_transient_detector_modes_and_separation() -> Result<(), WarpSpecError> {
    let sr = SampleRateHz::new(48_000)?;
    let hits = [0.25, 0.75, 1.25, 1.75];
    let audio = build_test_audio(sr.0, &hits, 2.2);

    let modes = [
        TransientDetectionMode::EnergyFlux,
        TransientDetectionMode::SpectralHighFreqWeighted,
        TransientDetectionMode::DualBandPercussive,
        TransientDetectionMode::AdaptiveEnvelopeSlope,
    ];
    for mode in modes {
        let cfg = TransientDetectorConfig {
            mode,
            sensitivity: 0.75,
            min_separation_ms: 80.0,
            min_strength: 0.12,
            energy_window_frames: 128,
            hop_frames: 64,
            zero_crossing_snap_frames: 64,
            max_anchors: 64,
            adaptive_baseline_windows: 6,
        };
        let detector = TransientDetector::new(cfg)?;
        let anchors = detector.detect(&audio, sr)?;
        assert!(!anchors.is_empty());
        for pair in anchors.windows(2) {
            let gap = pair[1]
                .source_frame
                .0
                .saturating_sub(pair[0].source_frame.0);
            assert!(gap >= sr.frames_from_ms(80.0)?);
        }
        let checksum_a = compute_anchors_checksum(&anchors);
        let checksum_b = compute_anchors_checksum(&anchors);
        assert_eq!(checksum_a, checksum_b);
    }

    let detector = TransientDetector::new(TransientDetectorConfig::default())?;
    assert!(matches!(
        detector.detect(&[], sr),
        Err(WarpSpecError::EmptyAudioBuffer)
    ));
    Ok(())
}

#[test]
fn test_promote_transients_and_locked_boundary_protection() -> Result<(), WarpSpecError> {
    let mut map = build_four_bar_map(120.0, 960)?;
    let anchors = vec![
        TransientAnchor {
            id: TransientId(10),
            source_frame: SourceFrame(24_000),
            zero_crossing_frame: SourceFrame(24_012),
            strength: 0.9,
            prominence_db: 18.0,
            attack_slope: 0.25,
            high_freq_ratio: 0.15,
            confidence: 0.92,
            kind: TransientAnchorKind::Kick,
            locked: false,
        },
        TransientAnchor {
            id: TransientId(11),
            source_frame: SourceFrame(48_000),
            zero_crossing_frame: SourceFrame(48_004),
            strength: 0.85,
            prominence_db: 16.0,
            attack_slope: 0.22,
            high_freq_ratio: 0.38,
            confidence: 0.88,
            kind: TransientAnchorKind::Snare,
            locked: true,
        },
    ];
    let ids = map.promote_transients_to_markers(&anchors)?;
    assert_eq!(ids.len(), 2);
    let m1 = ids[0];
    let m2 = ids[1];

    assert!(matches!(
        map.remove_marker(map.start_marker_id()),
        Err(WarpSpecError::ProtectedBoundaryMarker { .. })
    ));
    assert!(matches!(
        map.set_marker_locked(map.start_marker_id(), false),
        Err(WarpSpecError::ProtectedBoundaryMarker { .. })
    ));
    assert!(matches!(
        map.remove_marker(m2),
        Err(WarpSpecError::LockedMarkerModification { .. })
    ));

    let policy = StretchConstraintPolicy::default();
    let cross_locked = map.move_marker_target(m1, TimelineTick(2_200), &policy);
    assert!(matches!(
        cross_locked,
        Err(WarpSpecError::LockedBoundaryViolation { .. })
    ));

    let cross_start = map.move_marker_target(m1, TimelineTick(-10), &policy);
    assert!(matches!(
        cross_start,
        Err(WarpSpecError::LockedBoundaryViolation { .. })
    ));
    Ok(())
}

#[test]
fn test_stretch_ratio_constraints_clamp_and_reject() -> Result<(), WarpSpecError> {
    let mut map = build_four_bar_map(120.0, 960)?;
    let mid = map.add_auto_marker(
        Some(TransientId(1)),
        SourceFrame(48_000),
        TimelineTick(1_920),
        false,
        WarpMarkerKind::UserAnchor,
        0.9,
        "第二拍".to_string(),
    )?;
    let third = map.add_auto_marker(
        Some(TransientId(2)),
        SourceFrame(96_000),
        TimelineTick(3_840),
        false,
        WarpMarkerKind::UserAnchor,
        0.9,
        "第三拍".to_string(),
    )?;
    assert!(third.0 > mid.0);

    let reject_policy = StretchConstraintPolicy {
        min_ratio: 0.75,
        max_ratio: 1.5,
        min_segment_source_frames: 16,
        min_segment_target_ticks: 16,
        max_adjacent_ratio_jump: 1.8,
        algorithm: StretchAlgorithmKind::BeatsPercussive,
        constraint_mode: StretchConstraintMode::RejectOutOfBounds,
    };
    let rejected = map.move_marker_target(mid, TimelineTick(3_500), &reject_policy);
    assert!(matches!(
        rejected,
        Err(WarpSpecError::StretchRatioOutOfBounds { .. })
    ));

    let clamp_policy = StretchConstraintPolicy {
        constraint_mode: StretchConstraintMode::ClampToNearestLimit,
        ..reject_policy.clone()
    };
    let clamped = map.move_marker_target(mid, TimelineTick(3_500), &clamp_policy)?;
    assert!(clamped.0 <= 2_880);
    assert!(clamped.0 > 1_920);

    let report = map.evaluate_stretch(&clamp_policy)?;
    assert_eq!(report.segment_count, 3);
    assert!(report.all_within_bounds);
    assert!(report.max_ratio <= 1.5 + 1e-4);
    assert!(report.min_ratio >= 0.75 - 1e-4);
    Ok(())
}

#[test]
fn test_adjacent_ratio_jump_detection_and_algorithm_hint() -> Result<(), WarpSpecError> {
    let mut map = build_four_bar_map(120.0, 960)?;
    let m1 = map.add_auto_marker(
        None,
        SourceFrame(48_000),
        TimelineTick(600),
        false,
        WarpMarkerKind::UserAnchor,
        0.8,
        "压缩段".to_string(),
    )?;
    let _m2 = map.add_auto_marker(
        None,
        SourceFrame(96_000),
        TimelineTick(5_800),
        false,
        WarpMarkerKind::UserAnchor,
        0.8,
        "拉长段".to_string(),
    )?;
    assert!(m1.0 >= 3);

    let strict = StretchConstraintPolicy {
        min_ratio: 0.2,
        max_ratio: 4.0,
        min_segment_source_frames: 16,
        min_segment_target_ticks: 16,
        max_adjacent_ratio_jump: 1.5,
        algorithm: StretchAlgorithmKind::BeatsPercussive,
        constraint_mode: StretchConstraintMode::ClampToNearestLimit,
    };
    let eval = map.evaluate_stretch(&strict)?;
    assert!(!eval.all_within_bounds);
    assert!(!eval.jump_violations.is_empty());
    assert_eq!(
        eval.recommended_algorithm,
        StretchAlgorithmKind::TextureAmbient
    );
    Ok(())
}

#[test]
fn test_monotonicity_validation_and_duplicate_rejection() -> Result<(), WarpSpecError> {
    let mut map = build_four_bar_map(120.0, 960)?;
    let _m1 = map.add_auto_marker(
        None,
        SourceFrame(48_000),
        TimelineTick(1_920),
        false,
        WarpMarkerKind::AutoTransient,
        0.7,
        "A".to_string(),
    )?;
    let dup = map.add_auto_marker(
        None,
        SourceFrame(48_000),
        TimelineTick(2_000),
        false,
        WarpMarkerKind::AutoTransient,
        0.7,
        "B".to_string(),
    );
    assert!(matches!(
        dup,
        Err(WarpSpecError::DuplicateSourceFrame { .. })
    ));

    let order_bad = map.add_auto_marker(
        None,
        SourceFrame(72_000),
        TimelineTick(1_800),
        false,
        WarpMarkerKind::AutoTransient,
        0.7,
        "C".to_string(),
    );
    assert!(matches!(
        order_bad,
        Err(WarpSpecError::TargetOrderViolation { .. })
    ));

    let report = map.validate_monotonicity(None);
    assert!(report.is_valid);
    assert!(report.issues.is_empty());
    Ok(())
}

#[test]
fn test_beat_quantize_strength_swing_and_apply_rollback() -> Result<(), WarpSpecError> {
    let mut map = build_four_bar_map(120.0, 960)?;
    let m1 = map.add_auto_marker(
        Some(TransientId(101)),
        SourceFrame(24_000),
        TimelineTick(1_010),
        false,
        WarpMarkerKind::AutoTransient,
        0.9,
        "略微偏晚".to_string(),
    )?;
    let m_weak = map.add_auto_marker(
        Some(TransientId(102)),
        SourceFrame(48_000),
        TimelineTick(1_990),
        false,
        WarpMarkerKind::AutoTransient,
        0.05,
        "极弱瞬态".to_string(),
    )?;
    let m_locked = map.add_auto_marker(
        Some(TransientId(103)),
        SourceFrame(72_000),
        TimelineTick(2_930),
        true,
        WarpMarkerKind::LockedGuard,
        0.95,
        "锁定拍点".to_string(),
    )?;

    let policy = QuantizeStrengthPolicy {
        division: QuantizeGridDivision::QuarterNote,
        strength: 0.8,
        swing_percent: 50.0,
        magnet_window_ratio: 0.5,
        min_transient_strength: 0.2,
        preserve_locked: true,
        respect_boundaries: true,
        max_shift_ticks: Some(30),
        stretch_policy: StretchConstraintPolicy::default(),
    };
    let plan = build_quantize_plan(&map, &policy, TimeSignature::four_four())?;
    assert_eq!(plan.grid_step_ticks, 960);

    let c1 = plan
        .candidates
        .iter()
        .find(|c| c.marker_id == m1)
        .ok_or(WarpSpecError::MarkerNotFound { marker_id: m1.0 })?;
    assert_eq!(c1.nearest_grid_tick, TimelineTick(960));
    assert_eq!(c1.decision, QuantizeDecisionKind::ClampedByMaxShift);
    assert_eq!(c1.final_tick, TimelineTick(980));

    let c_weak = plan
        .candidates
        .iter()
        .find(|c| c.marker_id == m_weak)
        .ok_or(WarpSpecError::MarkerNotFound {
            marker_id: m_weak.0,
        })?;
    assert_eq!(c_weak.decision, QuantizeDecisionKind::SkippedWeakTransient);

    let c_locked = plan
        .candidates
        .iter()
        .find(|c| c.marker_id == m_locked)
        .ok_or(WarpSpecError::MarkerNotFound {
            marker_id: m_locked.0,
        })?;
    assert_eq!(c_locked.decision, QuantizeDecisionKind::SkippedLocked);

    let report = apply_quantize_plan(&mut map, &plan, &policy.stretch_policy)?;
    assert_ne!(report.pre_checksum, report.post_checksum);
    assert!(report.monotonicity.is_valid);
    assert_eq!(
        map.get_marker(m_locked).map(|m| m.target_tick),
        Some(TimelineTick(2_930))
    );
    assert_eq!(
        map.get_marker(m_weak).map(|m| m.target_tick),
        Some(TimelineTick(1_990))
    );
    assert_eq!(
        map.get_marker(m1).map(|m| m.target_tick),
        Some(TimelineTick(980))
    );
    Ok(())
}

#[test]
fn test_swing_grid_calculation_and_triplet_divisions() -> Result<(), WarpSpecError> {
    let step = QuantizeGridDivision::EighthNote.step_ticks(960)?;
    assert_eq!(step, 480);
    let swung = nearest_swing_grid_tick(TimelineTick(620), TimelineTick(0), step, 66.0);
    assert!(swung.0 > 480);
    assert!(swung.0 < 700);

    let straight = nearest_swing_grid_tick(TimelineTick(620), TimelineTick(0), step, 50.0);
    assert_eq!(straight, TimelineTick(480));

    assert_eq!(QuantizeGridDivision::QuarterTriplet.step_ticks(960)?, 640);
    assert_eq!(QuantizeGridDivision::EighthTriplet.step_ticks(960)?, 320);
    assert_eq!(QuantizeGridDivision::SixteenthTriplet.step_ticks(960)?, 160);
    Ok(())
}

#[test]
fn test_time_mapper_roundtrip_and_resample_schedule() -> Result<(), WarpSpecError> {
    let mut map = build_four_bar_map(120.0, 960)?;
    let _m1 = map.add_auto_marker(
        None,
        SourceFrame(48_000),
        TimelineTick(2_400),
        false,
        WarpMarkerKind::UserAnchor,
        0.9,
        "弹性中点".to_string(),
    )?;
    let policy = StretchConstraintPolicy::default();
    let mapper = map.build_time_mapper(&policy)?;

    let mapped_tick = mapper.map_source_to_tick(SourceFrame(24_000))?;
    assert!((mapped_tick - 1_200.0).abs() < 1e-4);
    let inverse_frame = mapper.map_tick_to_source(TimelineTick(1_200))?;
    assert!((inverse_frame - 24_000.0).abs() < 1.0);

    let ratio_left = mapper.local_stretch_ratio_at_frame(SourceFrame(24_000))?;
    assert!((ratio_left - 1.25).abs() < 1e-3);

    let schedule = mapper.build_resample_schedule(1_920)?;
    assert!(!schedule.is_empty());
    assert_eq!(schedule.first().map(|entry| entry.0), Some(TimelineTick(0)));
    Ok(())
}

#[test]
fn test_prune_redundant_markers_and_audit_report() -> Result<(), WarpSpecError> {
    let mut map = build_four_bar_map(120.0, 960)?;
    let _linear = map.add_auto_marker(
        Some(TransientId(5)),
        SourceFrame(48_000),
        TimelineTick(1_920),
        false,
        WarpMarkerKind::AutoTransient,
        0.6,
        "共线冗余点".to_string(),
    )?;
    let _locked = map.add_auto_marker(
        Some(TransientId(6)),
        SourceFrame(96_000),
        TimelineTick(3_840),
        true,
        WarpMarkerKind::LockedGuard,
        0.9,
        "锁定共线点".to_string(),
    )?;
    let baseline = map.snapshot();
    let removed = map.prune_redundant_markers(2);
    assert_eq!(removed, 1);
    assert_eq!(map.marker_count(), 3);

    let audit =
        build_warp_audit_report(&map, &StretchConstraintPolicy::default(), Some(&baseline))?;
    assert!(audit.monotonicity.is_valid);
    assert!(audit.stretch.all_within_bounds);
    assert_eq!(audit.locked_marker_count, 3);
    assert_eq!(audit.unique_transient_ids.len(), 1);
    Ok(())
}
