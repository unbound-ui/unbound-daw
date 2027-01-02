use super::{
    AlignmentAction, BeatAnchor, BeatConfidenceLevel, CapturedTake, ProjectTempoMode,
    RecordingContextKind, ResolvedEffectiveMode, SmartTempoConfig, SmartTempoError,
    SmartTempoStateMachine, TempoAlignmentPhase, TempoCurve, TempoCurveShape, TempoPoint,
    TimeSignature, classify_confidence, resolve_effective_mode,
};

fn build_steady_take(
    take_id: &str,
    bpm: u32,
    beats: u64,
    context: RecordingContextKind,
) -> CapturedTake {
    let sample_rate_hz = 48_000u32;
    let samples_per_beat = (u64::from(sample_rate_hz) * 60) / u64::from(bpm);
    let mut anchors = Vec::new();
    for beat in 0..beats {
        anchors.push(BeatAnchor {
            sample_pos: beat * samples_per_beat + 1200,
            beat_index: beat,
            is_downbeat: beat % 4 == 0,
            confidence_permille: 880,
        });
    }
    CapturedTake {
        take_id: take_id.to_string(),
        start_sample: 0,
        duration_samples: beats * samples_per_beat + 4800,
        sample_rate_hz,
        context,
        anchors,
    }
}

#[test]
fn auto_mode_resolves_adapt_on_empty_project_and_keep_on_overdub() {
    assert_eq!(
        resolve_effective_mode(
            ProjectTempoMode::Auto,
            RecordingContextKind::EmptyProjectFirstTake,
            false
        ),
        ResolvedEffectiveMode::AdaptFollowRecording
    );
    assert_eq!(
        resolve_effective_mode(
            ProjectTempoMode::Auto,
            RecordingContextKind::ExistingContentOverdub,
            true
        ),
        ResolvedEffectiveMode::KeepLocked
    );
    assert_eq!(
        resolve_effective_mode(
            ProjectTempoMode::Keep,
            RecordingContextKind::EmptyProjectFirstTake,
            false
        ),
        ResolvedEffectiveMode::KeepLocked
    );
    assert_eq!(
        resolve_effective_mode(
            ProjectTempoMode::Adapt,
            RecordingContextKind::ExistingContentOverdub,
            true
        ),
        ResolvedEffectiveMode::AdaptFollowRecording
    );
}

#[test]
fn adapt_mode_infers_project_curve_and_supports_rollback() {
    let initial = TempoCurve::new_constant(120_000, TimeSignature::four_four());
    assert!(initial.is_ok());
    let Ok(initial_curve) = initial else { return };

    let config = SmartTempoConfig {
        mode: ProjectTempoMode::Adapt,
        preserve_outside_range: false,
        smooth_window_beats: 1,
        ..SmartTempoConfig::default()
    };
    let sm_res = SmartTempoStateMachine::new(config, initial_curve);
    assert!(sm_res.is_ok());
    let Ok(mut sm) = sm_res else { return };

    let take = build_steady_take(
        "take_01",
        100,
        8,
        RecordingContextKind::EmptyProjectFirstTake,
    );
    let mode_res = sm.register_take(take, false);
    assert_eq!(mode_res, Ok(ResolvedEffectiveMode::AdaptFollowRecording));
    assert_eq!(sm.phase(), TempoAlignmentPhase::RecordingCaptured);

    let conf = sm.analyze_transients("take_01");
    assert_eq!(conf, Ok(880));
    assert_eq!(sm.phase(), TempoAlignmentPhase::TransientsAnalyzed);

    let offset = sm.resolve_downbeat();
    assert_eq!(offset, Ok(1200));
    assert_eq!(sm.phase(), TempoAlignmentPhase::DownbeatResolved);

    let inferred = sm.infer_project_tempo_curve();
    assert!(inferred.is_ok());
    assert_eq!(sm.phase(), TempoAlignmentPhase::TempoCurveInferred);

    let markers = sm.align_region_flex();
    assert!(markers.is_ok());
    let Ok(marker_list) = markers else { return };
    assert_eq!(marker_list.len(), 8);
    assert_eq!(sm.phase(), TempoAlignmentPhase::RegionFlexAligned);

    let committed = sm.commit();
    assert!(committed.is_ok());
    let Ok(result) = committed else { return };
    assert_eq!(result.action, AlignmentAction::ReplaceProjectCurveFromTake);
    assert_eq!(result.confidence_level, BeatConfidenceLevel::High);
    assert!(result.detected_bpm_milli >= 99_500 && result.detected_bpm_milli <= 100_500);
    assert!(sm.committed_take_ids().contains("take_01"));
    assert_eq!(sm.history_depth(), 1);

    let rolled = sm.rollback();
    assert!(rolled.is_ok());
    assert_eq!(sm.phase(), TempoAlignmentPhase::RolledBack);
    assert_eq!(sm.project_curve().average_bpm_milli(), Ok(120_000));
}

#[test]
fn keep_mode_preserves_project_curve_and_conforms_clip() {
    let Ok(initial_curve) = TempoCurve::new_constant(128_000, TimeSignature::four_four()) else {
        return;
    };
    let config = SmartTempoConfig {
        mode: ProjectTempoMode::Keep,
        ..SmartTempoConfig::default()
    };
    let Ok(mut sm) = SmartTempoStateMachine::new(config, initial_curve) else {
        return;
    };
    let take = build_steady_take(
        "take_keep",
        110,
        6,
        RecordingContextKind::ExistingContentOverdub,
    );
    assert_eq!(
        sm.register_take(take, true),
        Ok(ResolvedEffectiveMode::KeepLocked)
    );
    assert!(sm.analyze_transients("take_keep").is_ok());
    assert!(sm.resolve_downbeat().is_ok());
    assert!(sm.infer_project_tempo_curve().is_ok());
    assert!(sm.align_region_flex().is_ok());
    let Ok(result) = sm.commit() else { return };
    assert_eq!(result.action, AlignmentAction::ConformClipToGrid);
    assert_eq!(sm.project_curve().average_bpm_milli(), Ok(128_000));
}

#[test]
fn rejects_low_confidence_and_non_monotonic_anchors() {
    let Ok(initial_curve) = TempoCurve::new_constant(120_000, TimeSignature::four_four()) else {
        return;
    };
    let Ok(mut sm) = SmartTempoStateMachine::new(SmartTempoConfig::default(), initial_curve) else {
        return;
    };

    let low_conf_take = CapturedTake {
        take_id: "take_low".to_string(),
        start_sample: 0,
        duration_samples: 96_000,
        sample_rate_hz: 48_000,
        context: RecordingContextKind::EmptyProjectFirstTake,
        anchors: vec![
            BeatAnchor {
                sample_pos: 1000,
                beat_index: 0,
                is_downbeat: true,
                confidence_permille: 200,
            },
            BeatAnchor {
                sample_pos: 25_000,
                beat_index: 1,
                is_downbeat: false,
                confidence_permille: 300,
            },
        ],
    };
    assert!(sm.register_take(low_conf_take, false).is_ok());
    assert_eq!(
        sm.analyze_transients("take_low"),
        Err(SmartTempoError::ConfidenceTooLow {
            detected_permille: 250,
            threshold_permille: 450
        })
    );

    sm.reset_to_idle();
    let bad_order = CapturedTake {
        take_id: "take_bad".to_string(),
        start_sample: 0,
        duration_samples: 96_000,
        sample_rate_hz: 48_000,
        context: RecordingContextKind::EmptyProjectFirstTake,
        anchors: vec![
            BeatAnchor {
                sample_pos: 20_000,
                beat_index: 0,
                is_downbeat: true,
                confidence_permille: 900,
            },
            BeatAnchor {
                sample_pos: 10_000,
                beat_index: 1,
                is_downbeat: false,
                confidence_permille: 900,
            },
        ],
    };
    assert!(sm.register_take(bad_order, false).is_ok());
    assert_eq!(
        sm.analyze_transients("take_bad"),
        Err(SmartTempoError::NonMonotonicAnchor {
            index: 1,
            prev_sample: 20_000,
            current_sample: 10_000,
        })
    );
}

#[test]
fn linear_ramp_interpolation_and_confidence_classification() {
    let Ok(mut curve) = TempoCurve::new_constant(100_000, TimeSignature::four_four()) else {
        return;
    };
    let Ok(p0) = TempoPoint::new(0, 100_000, TempoCurveShape::LinearRamp) else {
        return;
    };
    let Ok(p1) = TempoPoint::new(4_000, 140_000, TempoCurveShape::Step) else {
        return;
    };
    curve.upsert_point(p0);
    curve.upsert_point(p1);
    assert_eq!(curve.bpm_at_beat_milli(2_000), Ok(120_000));
    assert!(!curve.is_constant());
    assert_eq!(classify_confidence(800), BeatConfidenceLevel::High);
    assert_eq!(classify_confidence(500), BeatConfidenceLevel::Medium);
    assert_eq!(classify_confidence(200), BeatConfidenceLevel::Low);
}

#[test]
fn invalid_state_transition_and_chinese_error_message() {
    let Ok(initial_curve) = TempoCurve::new_constant(120_000, TimeSignature::four_four()) else {
        return;
    };
    let Ok(mut sm) = SmartTempoStateMachine::new(SmartTempoConfig::default(), initial_curve) else {
        return;
    };
    let err = sm.commit();
    assert!(err.is_err());
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("状态迁移非法"));
    }
    assert_eq!(
        sm.rollback(),
        Err(SmartTempoError::NoCurveSnapshotToRollback)
    );
}
