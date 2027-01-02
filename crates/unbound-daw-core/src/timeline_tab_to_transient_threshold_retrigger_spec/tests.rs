use super::{
    BoundaryWrapPolicy, ClipKey, RetriggerArbitration, TrackKey, TransientCandidate,
    TransientDirection, TransientMarkerId, TransientNavError, TransientNavIndex,
    TransientNavSession, TransientThresholdSpec,
};

fn make_candidate(
    id: u64,
    clip: u64,
    frame: u64,
    strength: f64,
    peak_db: f64,
    trough_level_before: f64,
) -> TransientCandidate {
    TransientCandidate {
        marker_id: TransientMarkerId(id),
        clip_key: ClipKey(clip),
        frame,
        strength,
        peak_db,
        trough_level_before,
    }
}

#[test]
fn spec_validation_rejects_invalid_ranges() {
    let base = TransientThresholdSpec::default();
    assert!(base.validate().is_ok());

    let bad_rate = TransientThresholdSpec {
        sample_rate_hz: 4000,
        ..base.clone()
    };
    assert_eq!(
        bad_rate.validate(),
        Err(TransientNavError::InvalidSampleRate(4000))
    );

    let bad_sens = TransientThresholdSpec {
        sensitivity: 1.5,
        ..base.clone()
    };
    assert_eq!(
        bad_sens.validate(),
        Err(TransientNavError::InvalidSensitivity)
    );

    let bad_db = TransientThresholdSpec {
        threshold_floor_db: 3.0,
        ..base.clone()
    };
    assert_eq!(
        bad_db.validate(),
        Err(TransientNavError::InvalidThresholdDb)
    );

    let bad_retrigger = TransientThresholdSpec {
        min_retrigger_ms: 0.5,
        ..base.clone()
    };
    assert_eq!(
        bad_retrigger.validate(),
        Err(TransientNavError::InvalidRetriggerInterval)
    );

    let bad_hysteresis = TransientThresholdSpec {
        hysteresis_ratio: f64::NAN,
        ..base
    };
    assert_eq!(
        bad_hysteresis.validate(),
        Err(TransientNavError::InvalidHysteresisRatio)
    );
}

#[test]
fn effective_threshold_and_retrigger_frames_match_spec() {
    let spec = TransientThresholdSpec {
        sensitivity: 0.7,
        threshold_floor_db: -40.0,
        min_retrigger_ms: 25.0,
        hysteresis_ratio: 0.5,
        sample_rate_hz: 48000,
        arbitration: RetriggerArbitration::KeepStrongest,
        wrap_policy: BoundaryWrapPolicy::Clamp,
    };
    assert!((spec.effective_threshold() - 0.3).abs() < 1e-9);
    assert!((spec.release_threshold() - 0.15).abs() < 1e-9);
    assert_eq!(spec.min_retrigger_frames(), 1200);
}

#[test]
fn build_filters_floor_threshold_hysteresis_and_retrigger_keep_strongest() {
    let spec = TransientThresholdSpec {
        sensitivity: 0.6,
        threshold_floor_db: -36.0,
        min_retrigger_ms: 20.0,
        hysteresis_ratio: 0.5,
        sample_rate_hz: 48000,
        arbitration: RetriggerArbitration::KeepStrongest,
        wrap_policy: BoundaryWrapPolicy::Clamp,
    };
    let candidates = vec![
        make_candidate(1, 10, 1000, 0.8, -50.0, 0.0),
        make_candidate(2, 10, 2000, 0.2, -12.0, 0.0),
        make_candidate(3, 10, 3000, 0.5, -10.0, 0.05),
        make_candidate(4, 10, 3500, 0.9, -6.0, 0.05),
        make_candidate(5, 10, 5000, 0.7, -8.0, 0.35),
        make_candidate(6, 10, 6000, 0.75, -7.0, 0.1),
    ];

    let index = TransientNavIndex::build(TrackKey(1), spec, candidates);
    assert!(index.is_ok());
    let index = match index {
        Ok(value) => value,
        Err(_) => return,
    };

    assert_eq!(index.len(), 2);
    assert_eq!(index.markers()[0].marker_id, TransientMarkerId(4));
    assert_eq!(index.markers()[0].frame, 3500);
    assert_eq!(index.markers()[0].suppressed_count, 2);
    assert_eq!(index.markers()[1].marker_id, TransientMarkerId(6));
    assert_eq!(index.markers()[1].frame, 6000);

    let audit = index.audit();
    assert_eq!(audit.input_count, 6);
    assert_eq!(audit.accepted_count, 2);
    assert_eq!(audit.rejected_floor_db_count, 1);
    assert_eq!(audit.rejected_threshold_count, 1);
    assert_eq!(audit.replaced_by_stronger_count, 1);
    assert_eq!(audit.rejected_hysteresis_count, 1);
}

#[test]
fn build_keep_first_preserves_initial_marker_within_retrigger_window() {
    let spec = TransientThresholdSpec {
        sensitivity: 0.7,
        threshold_floor_db: -48.0,
        min_retrigger_ms: 50.0,
        hysteresis_ratio: 0.8,
        sample_rate_hz: 48000,
        arbitration: RetriggerArbitration::KeepFirst,
        wrap_policy: BoundaryWrapPolicy::Stop,
    };
    let candidates = vec![
        make_candidate(10, 2, 1000, 0.6, -12.0, 0.0),
        make_candidate(11, 2, 2000, 0.95, -2.0, 0.0),
        make_candidate(12, 2, 5000, 0.7, -9.0, 0.0),
    ];

    let index = TransientNavIndex::build(TrackKey(7), spec, candidates);
    assert!(index.is_ok());
    let index = match index {
        Ok(value) => value,
        Err(_) => return,
    };

    assert_eq!(index.len(), 2);
    assert_eq!(index.markers()[0].marker_id, TransientMarkerId(10));
    assert_eq!(index.markers()[0].suppressed_count, 1);
    assert_eq!(index.markers()[1].marker_id, TransientMarkerId(12));
    assert_eq!(index.audit().rejected_retrigger_count, 1);
    assert_eq!(index.audit().replaced_by_stronger_count, 0);
}

#[test]
fn forward_backward_wrap_clamp_stop_and_reverse_index() {
    let candidates = vec![
        make_candidate(1, 100, 1000, 0.8, -6.0, 0.0),
        make_candidate(2, 100, 4000, 0.8, -6.0, 0.0),
        make_candidate(3, 200, 7000, 0.8, -6.0, 0.0),
    ];

    let clamp_spec = TransientThresholdSpec {
        wrap_policy: BoundaryWrapPolicy::Clamp,
        ..TransientThresholdSpec::default()
    };
    let clamp_index = match TransientNavIndex::build(TrackKey(1), clamp_spec, candidates.clone()) {
        Ok(value) => value,
        Err(_) => return,
    };
    assert_eq!(
        clamp_index
            .step(7000, TransientDirection::Forward)
            .map(|m| m.frame),
        Some(7000)
    );
    assert_eq!(
        clamp_index
            .step(1000, TransientDirection::Backward)
            .map(|m| m.frame),
        Some(1000)
    );

    let wrap_spec = TransientThresholdSpec {
        wrap_policy: BoundaryWrapPolicy::Wrap,
        ..TransientThresholdSpec::default()
    };
    let wrap_index = match TransientNavIndex::build(TrackKey(1), wrap_spec, candidates.clone()) {
        Ok(value) => value,
        Err(_) => return,
    };
    assert_eq!(
        wrap_index
            .step(7000, TransientDirection::Forward)
            .map(|m| m.frame),
        Some(1000)
    );
    assert_eq!(
        wrap_index
            .step(1000, TransientDirection::Backward)
            .map(|m| m.frame),
        Some(7000)
    );

    let stop_spec = TransientThresholdSpec {
        wrap_policy: BoundaryWrapPolicy::Stop,
        ..TransientThresholdSpec::default()
    };
    let stop_index = match TransientNavIndex::build(TrackKey(1), stop_spec, candidates) {
        Ok(value) => value,
        Err(_) => return,
    };
    assert!(stop_index.step(7000, TransientDirection::Forward).is_none());
    assert!(
        stop_index
            .step(1000, TransientDirection::Backward)
            .is_none()
    );

    let rev = stop_index.reverse_index_from(7500, 2);
    assert_eq!(rev.len(), 2);
    assert_eq!(rev[0].frame, 7000);
    assert_eq!(rev[1].frame, 4000);

    let clip_100 = stop_index.markers_for_clip(ClipKey(100));
    assert_eq!(clip_100.len(), 2);
    let ranged = stop_index.markers_in_range(2000, 7000);
    assert_eq!(ranged.len(), 2);
    assert_eq!(stop_index.nearest_to(3800).map(|m| m.frame), Some(4000));
}

#[test]
fn session_tab_jump_and_jump_back_history_roundtrip() {
    let candidates = vec![
        make_candidate(1, 1, 1000, 0.9, -4.0, 0.0),
        make_candidate(2, 1, 3000, 0.85, -5.0, 0.0),
        make_candidate(3, 1, 6000, 0.8, -6.0, 0.0),
    ];
    let index =
        match TransientNavIndex::build(TrackKey(42), TransientThresholdSpec::default(), candidates)
        {
            Ok(value) => value,
            Err(_) => return,
        };

    let mut session = match TransientNavSession::with_history_depth(2) {
        Ok(value) => value,
        Err(_) => return,
    };
    session.register_track(index);
    session.set_cursor(0);

    assert_eq!(
        session.tab_jump(TrackKey(42), TransientDirection::Forward),
        Ok(1000)
    );
    assert_eq!(
        session.tab_jump(TrackKey(42), TransientDirection::Forward),
        Ok(3000)
    );
    assert_eq!(
        session.tab_jump(TrackKey(42), TransientDirection::Forward),
        Ok(6000)
    );
    assert_eq!(session.history().len(), 2);

    let back1 = session.jump_back();
    assert!(back1.is_ok());
    assert_eq!(session.cursor_frame(), 3000);

    let back2 = session.jump_back();
    assert!(back2.is_ok());
    assert_eq!(session.cursor_frame(), 1000);

    assert_eq!(
        session.jump_back(),
        Err(TransientNavError::HistoryStackEmpty)
    );

    let digest = session.snapshot_digest(TrackKey(42));
    assert!(digest.is_ok());
    if let Ok(d) = digest {
        assert_eq!(d.accepted_count, 3);
        assert_eq!(d.first_frame, Some(1000));
        assert_eq!(d.last_frame, Some(6000));
        assert_eq!(d.min_spacing_frames, Some(2000));
        assert_eq!(d.max_spacing_frames, Some(3000));
    }
}

#[test]
fn error_display_messages_are_simplified_chinese() {
    let errors = vec![
        TransientNavError::InvalidSampleRate(100),
        TransientNavError::InvalidSensitivity,
        TransientNavError::InvalidThresholdDb,
        TransientNavError::InvalidRetriggerInterval,
        TransientNavError::InvalidHysteresisRatio,
        TransientNavError::InvalidStrengthValue,
        TransientNavError::InvalidPeakDbValue,
        TransientNavError::InvalidTroughLevel,
        TransientNavError::CandidateLimitExceeded {
            count: 70000,
            limit: 65536,
        },
        TransientNavError::TrackNotIndexed(9),
        TransientNavError::EmptyNavigationIndex,
        TransientNavError::HistoryStackEmpty,
        TransientNavError::InvalidHistoryDepth,
    ];
    for err in errors {
        let text = err.to_string();
        assert!(!text.is_empty());
        assert!(
            text.chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
        );
    }
}
