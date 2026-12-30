use super::*;

fn sample_anchor(id: u64, frame: u64, confidence: f64, locked: bool) -> TransientAnchor {
    TransientAnchor {
        id: TransientAnchorId::new(id),
        frame_index: frame,
        time_sec: frame as f64 / 48_000.0,
        energy_score: confidence,
        spectral_flux_score: confidence,
        combined_confidence: confidence,
        method: DetectionMethod::Hybrid,
        locked,
    }
}

fn synthetic_impulses(total_len: usize, positions: &[usize]) -> Vec<f32> {
    let mut samples = vec![0.0_f32; total_len];
    for &pos in positions {
        for offset in 0..24 {
            let idx = pos + offset;
            if idx < total_len {
                let env = (-(offset as f32) * 0.18).exp();
                let tone = ((offset as f32) * 0.9).sin();
                samples[idx] = env * (0.6 + 0.4 * tone);
            }
        }
    }
    samples
}

fn default_config(method: DetectionMethod) -> DetectorConfig {
    let cfg = DetectorConfig::new(48_000, 64, 16, 0.35, 0.35, 0.5, 0.5, 64, method);
    assert!(cfg.is_ok());
    cfg.unwrap_or(DetectorConfig {
        sample_rate_hz: 48_000,
        window_size: 64,
        hop_size: 16,
        energy_threshold: 0.35,
        flux_threshold: 0.35,
        energy_weight: 0.5,
        flux_weight: 0.5,
        min_spacing_frames: 64,
        method,
    })
}

#[test]
fn config_validation_rejects_invalid_inputs() {
    assert!(matches!(
        DetectorConfig::new(0, 64, 16, 0.5, 0.5, 0.5, 0.5, 16, DetectionMethod::Hybrid),
        Err(TransientSchedulerError::InvalidSampleRate { .. })
    ));
    assert!(matches!(
        DetectorConfig::new(48_000, 63, 16, 0.5, 0.5, 0.5, 0.5, 16, DetectionMethod::Hybrid),
        Err(TransientSchedulerError::InvalidWindowSize { .. })
    ));
    assert!(matches!(
        DetectorConfig::new(48_000, 64, 0, 0.5, 0.5, 0.5, 0.5, 16, DetectionMethod::Hybrid),
        Err(TransientSchedulerError::InvalidHopSize { .. })
    ));
    assert!(matches!(
        DetectorConfig::new(48_000, 64, 65, 0.5, 0.5, 0.5, 0.5, 16, DetectionMethod::Hybrid),
        Err(TransientSchedulerError::InvalidHopSize { .. })
    ));
    assert!(matches!(
        DetectorConfig::new(48_000, 64, 16, 1.5, 0.5, 0.5, 0.5, 16, DetectionMethod::Hybrid),
        Err(TransientSchedulerError::InvalidThreshold { .. })
    ));
    assert!(matches!(
        DetectorConfig::new(
            48_000,
            64,
            16,
            0.5,
            f64::NAN,
            0.5,
            0.5,
            16,
            DetectionMethod::Hybrid
        ),
        Err(TransientSchedulerError::InvalidThreshold { .. })
    ));
    assert!(matches!(
        DetectorConfig::new(48_000, 64, 16, 0.5, 0.5, 0.0, 0.0, 16, DetectionMethod::Hybrid),
        Err(TransientSchedulerError::InvalidWeight { .. })
    ));
}

#[test]
fn energy_and_flux_validate_samples() {
    assert!(matches!(
        compute_energy_envelope(&[], 64, 16),
        Err(TransientSchedulerError::EmptyAudioSamples)
    ));
    assert!(matches!(
        compute_energy_envelope(&[0.1; 32], 64, 16),
        Err(TransientSchedulerError::InsufficientSamples { .. })
    ));
    let mut bad = vec![0.0_f32; 128];
    bad[10] = f32::NAN;
    assert!(matches!(
        compute_energy_envelope(&bad, 64, 16),
        Err(TransientSchedulerError::NonFiniteSample { index: 10 })
    ));
    assert!(matches!(
        compute_spectral_flux(&bad, 64, 16),
        Err(TransientSchedulerError::NonFiniteSample { index: 10 })
    ));
}

#[test]
fn energy_envelope_and_flux_detect_impulses() {
    let samples = synthetic_impulses(1024, &[128, 512, 820]);
    let energy = compute_energy_envelope(&samples, 64, 16);
    assert!(energy.is_ok());
    let energy_vals = energy.unwrap_or_default();
    assert!(!energy_vals.is_empty());
    assert!(energy_vals.iter().all(|v| (0.0..=1.0).contains(v)));

    let flux = compute_spectral_flux(&samples, 64, 16);
    assert!(flux.is_ok());
    let flux_vals = flux.unwrap_or_default();
    assert_eq!(energy_vals.len(), flux_vals.len());
    assert_eq!(flux_vals[0], 0.0);

    for method in [
        DetectionMethod::EnergyEnvelope,
        DetectionMethod::SpectralFlux,
        DetectionMethod::Hybrid,
    ] {
        let cfg = default_config(method);
        let detected = detect_transient_anchors(&samples, &cfg, 100);
        assert!(detected.is_ok());
        let anchors = detected.unwrap_or_default();
        assert!(anchors.len() >= 2);
        assert!(anchors.iter().all(|a| !a.locked));
        for pair in anchors.windows(2) {
            assert!(pair[1].frame_index.saturating_sub(pair[0].frame_index) >= 64);
        }
    }
}

#[test]
fn silence_produces_no_anchors() {
    let silence = vec![0.0_f32; 512];
    let cfg = default_config(DetectionMethod::Hybrid);
    let anchors = detect_transient_anchors(&silence, &cfg, 1);
    assert!(anchors.is_ok());
    assert!(anchors.unwrap_or_default().is_empty());
}

#[test]
fn deduplicate_respects_confidence_and_lock_priority() {
    let input = vec![
        sample_anchor(1, 100, 0.4, false),
        sample_anchor(2, 120, 0.9, false),
        sample_anchor(3, 300, 0.3, true),
        sample_anchor(4, 320, 0.95, false),
        sample_anchor(5, 600, 0.5, true),
        sample_anchor(6, 610, 0.6, true),
    ];

    let deduped = deduplicate_anchors(&input, 100);
    let ids: Vec<u64> = deduped.iter().map(|a| a.id.get()).collect();
    assert_eq!(ids, vec![2, 3, 5, 6]);

    let kept_all = deduplicate_anchors(&input, 0);
    assert_eq!(kept_all.len(), input.len());
}

#[test]
fn multitrack_alignment_maps_and_interpolates_frames() {
    let leader = TrackAnchorSet {
        track_id: 1,
        clip_id: 10,
        anchors: vec![
            sample_anchor(1, 1000, 0.9, false),
            sample_anchor(2, 2000, 0.85, false),
        ],
    };
    let follower = TrackAnchorSet {
        track_id: 2,
        clip_id: 20,
        anchors: vec![
            sample_anchor(11, 1040, 0.8, false),
            sample_anchor(12, 1960, 0.8, false),
        ],
    };
    let locked_follower = TrackAnchorSet {
        track_id: 3,
        clip_id: 30,
        anchors: vec![
            sample_anchor(21, 1050, 0.8, true),
            sample_anchor(22, 2050, 0.8, false),
        ],
    };

    let map = build_multitrack_alignment_map(
        &[leader, follower, locked_follower],
        1,
        1.5,
        100,
        AlignmentMode::SnapToLeader,
    );
    assert!(map.is_ok());
    let alignment = map.unwrap_or(TrackAlignmentMap {
        leader_track_id: 1,
        stretch_factor: 1.0,
        tolerance_frames: 0,
        mode: AlignmentMode::SnapToLeader,
        track_pairs: BTreeMap::new(),
    });

    let f_pairs = alignment.pairs_for_track(2);
    assert!(f_pairs.is_some());
    let f_pairs = f_pairs.unwrap_or(&[]);
    assert_eq!(f_pairs.len(), 2);
    assert_eq!(f_pairs[0].target_frame, 1500);
    assert_eq!(f_pairs[0].drift_frames, 40);
    assert_eq!(f_pairs[1].target_frame, 3000);
    assert_eq!(f_pairs[1].drift_frames, -40);

    let l_pairs = alignment.pairs_for_track(3).unwrap_or(&[]);
    assert_eq!(l_pairs[0].target_frame, 1575);
    assert_eq!(l_pairs[1].target_frame, 3000);

    let mid = alignment.map_source_to_target_frame(2, 1500);
    assert_eq!(mid, Ok(2250));
    let inv = alignment.map_target_to_source_frame(2, 2250);
    assert_eq!(inv, Ok(1500));

    assert!(matches!(
        alignment.map_source_to_target_frame(999, 100),
        Err(TransientSchedulerError::TrackMappingNotFound { track_id: 999 })
    ));
}

#[test]
fn multitrack_alignment_rejects_invalid_params() {
    let t1 = TrackAnchorSet {
        track_id: 1,
        clip_id: 1,
        anchors: vec![],
    };
    assert!(matches!(
        build_multitrack_alignment_map(&[t1.clone()], 1, 5.0, 100, AlignmentMode::Proportional),
        Err(TransientSchedulerError::InvalidStretchFactor { .. })
    ));
    assert!(matches!(
        build_multitrack_alignment_map(
            &[t1.clone()],
            1,
            1.0,
            0,
            AlignmentMode::NearestWithinTolerance
        ),
        Err(TransientSchedulerError::InvalidToleranceFrames { .. })
    ));
    assert!(matches!(
        build_multitrack_alignment_map(&[t1.clone()], 99, 1.0, 100, AlignmentMode::SnapToLeader),
        Err(TransientSchedulerError::LeaderTrackNotFound { leader_track_id: 99 })
    ));
    assert!(matches!(
        build_multitrack_alignment_map(&[t1.clone(), t1], 1, 1.0, 100, AlignmentMode::SnapToLeader),
        Err(TransientSchedulerError::DuplicateTrackId { track_id: 1 })
    ));
}

#[test]
fn json_persistence_roundtrip_and_validation() {
    let anchor = sample_anchor(1, 512, 0.85, false);
    let marker = WarpMarker {
        id: WarpMarkerId::new(10),
        source_frame: 512,
        target_frame: 768,
        anchor_id: Some(TransientAnchorId::new(1)),
        locked: false,
        preserve_transient: true,
        label: String::from("军鼓起音"),
    };
    let list = WarpMarkerList::new(42, 48_000, vec![anchor], vec![marker]);
    assert!(list.is_ok());
    let list = list.unwrap_or(WarpMarkerList {
        schema_version: WARP_SCHEMA_VERSION,
        clip_id: 0,
        sample_rate_hz: 48_000,
        anchors: vec![],
        markers: vec![],
    });

    let json = list.to_json_string();
    assert!(json.is_ok());
    let json_text = json.unwrap_or_default();
    let restored = WarpMarkerList::from_json_str(&json_text);
    assert_eq!(restored, Ok(list));

    let bad_version = json_text.replace("\"schema_version\": 1", "\"schema_version\": 99");
    assert!(matches!(
        WarpMarkerList::from_json_str(&bad_version),
        Err(TransientSchedulerError::UnsupportedSchemaVersion {
            found: 99,
            expected: WARP_SCHEMA_VERSION
        })
    ));
}

#[test]
fn atomic_undo_redo_and_rollback_on_failure() {
    let a1 = sample_anchor(1, 1000, 0.8, false);
    let a2 = sample_anchor(2, 1040, 0.95, false);
    let list = WarpMarkerList::new(7, 48_000, vec![a1, a2], vec![]);
    assert!(list.is_ok());
    let mut state = list.unwrap_or(WarpMarkerList {
        schema_version: WARP_SCHEMA_VERSION,
        clip_id: 7,
        sample_rate_hz: 48_000,
        anchors: vec![],
        markers: vec![],
    });
    let history = WarpHistory::new(4);
    assert!(history.is_ok());
    let mut history = history.unwrap_or(WarpHistory {
        max_depth: 4,
        undo_stack: vec![],
        redo_stack: vec![],
    });

    let m1 = WarpMarker {
        id: WarpMarkerId::new(1),
        source_frame: 1000,
        target_frame: 1000,
        anchor_id: Some(TransientAnchorId::new(1)),
        locked: false,
        preserve_transient: true,
        label: String::from("起音1"),
    };
    let m2 = WarpMarker {
        id: WarpMarkerId::new(2),
        source_frame: 2000,
        target_frame: 2200,
        anchor_id: None,
        locked: false,
        preserve_transient: true,
        label: String::from("起音2"),
    };

    assert!(
        history
            .apply_command(&mut state, WarpCommand::InsertMarker { marker: m1 })
            .is_ok()
    );
    assert!(
        history
            .apply_command(&mut state, WarpCommand::InsertMarker { marker: m2 })
            .is_ok()
    );
    assert_eq!(state.markers.len(), 2);
    assert_eq!(history.undo_len(), 2);

    let snapshot_before_fail = state.clone();
    let invalid_move = history.apply_command(
        &mut state,
        WarpCommand::MoveMarker {
            marker_id: WarpMarkerId::new(1),
            new_target_frame: 2500,
        },
    );
    assert!(matches!(
        invalid_move,
        Err(TransientSchedulerError::NonMonotonicTargetFrame { .. })
    ));
    assert_eq!(state, snapshot_before_fail);
    assert_eq!(history.undo_len(), 2);

    assert!(
        history
            .apply_command(
                &mut state,
                WarpCommand::SetAnchorLocked {
                    anchor_id: TransientAnchorId::new(1),
                    locked: true,
                }
            )
            .is_ok()
    );
    assert!(state.anchors[0].locked);
    assert!(state.markers[0].locked);

    assert!(matches!(
        history.apply_command(
            &mut state,
            WarpCommand::RemoveMarker {
                marker_id: WarpMarkerId::new(1),
            }
        ),
        Err(TransientSchedulerError::MarkerLocked { marker_id: 1 })
    ));

    assert!(
        history
            .apply_command(
                &mut state,
                WarpCommand::ApplyDeduplication {
                    min_spacing_frames: 100,
                }
            )
            .is_ok()
    );
    assert_eq!(state.anchors.len(), 1);
    assert_eq!(state.anchors[0].id, TransientAnchorId::new(1));

    let undone = history.undo(&mut state);
    assert!(undone.is_ok());
    assert_eq!(state.anchors.len(), 2);
    assert_eq!(history.redo_len(), 1);

    let redone = history.redo(&mut state);
    assert!(redone.is_ok());
    assert_eq!(state.anchors.len(), 1);
    assert_eq!(history.redo_len(), 0);
}
