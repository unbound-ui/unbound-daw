#[allow(dead_code)]
#[path = "../src/transient_preserve_scheduler/mod.rs"]
mod transient_preserve_scheduler;

use transient_preserve_scheduler::{
    AlignedAnchorPair, AlignmentMode, DEFAULT_MAX_HISTORY_DEPTH, DetectionMethod, DetectorConfig,
    MAX_DFT_WINDOW_SIZE, MAX_STRETCH_FACTOR, MIN_STRETCH_FACTOR, MIN_WINDOW_SIZE,
    TrackAlignmentMap, TrackAnchorSet, TransientAnchor, TransientAnchorId, TransientSchedulerError,
    WARP_SCHEMA_VERSION, WarpCommand, WarpHistory, WarpMarker, WarpMarkerId, WarpMarkerList,
    build_multitrack_alignment_map, compute_energy_envelope, compute_spectral_flux,
    deduplicate_anchors, detect_transient_anchors,
};

fn make_anchor(
    id: u64,
    frame_index: u64,
    sample_rate_hz: u32,
    energy_score: f64,
    spectral_flux_score: f64,
    combined_confidence: f64,
    method: DetectionMethod,
    locked: bool,
) -> TransientAnchor {
    TransientAnchor {
        id: TransientAnchorId::new(id),
        frame_index,
        time_sec: frame_index as f64 / f64::from(sample_rate_hz),
        energy_score,
        spectral_flux_score,
        combined_confidence,
        method,
        locked,
    }
}

fn make_marker(
    id: u64,
    source_frame: u64,
    target_frame: u64,
    anchor_id: Option<u64>,
    locked: bool,
    preserve_transient: bool,
    label: &str,
) -> WarpMarker {
    WarpMarker {
        id: WarpMarkerId::new(id),
        source_frame,
        target_frame,
        anchor_id: anchor_id.map(TransientAnchorId::new),
        locked,
        preserve_transient,
        label: label.to_owned(),
    }
}

fn unwrap_cfg(cfg: Result<DetectorConfig, TransientSchedulerError>) -> DetectorConfig {
    match cfg {
        Ok(value) => value,
        Err(err) => unreachable!("初始化检测器配置失败：{err}"),
    }
}

fn unwrap_list(list: Result<WarpMarkerList, TransientSchedulerError>) -> WarpMarkerList {
    match list {
        Ok(value) => value,
        Err(err) => unreachable!("初始化标记列表失败：{err}"),
    }
}

fn unwrap_history(history: Result<WarpHistory, TransientSchedulerError>) -> WarpHistory {
    match history {
        Ok(value) => value,
        Err(err) => unreachable!("初始化历史栈失败：{err}"),
    }
}

fn unwrap_map(map: Result<TrackAlignmentMap, TransientSchedulerError>) -> TrackAlignmentMap {
    match map {
        Ok(value) => value,
        Err(err) => unreachable!("构建多轨对齐映射失败：{err}"),
    }
}

fn unwrap_anchors(
    res: Result<Vec<TransientAnchor>, TransientSchedulerError>,
) -> Vec<TransientAnchor> {
    match res {
        Ok(value) => value,
        Err(err) => unreachable!("瞬态锚点检测失败：{err}"),
    }
}

fn unwrap_series(res: Result<Vec<f64>, TransientSchedulerError>) -> Vec<f64> {
    match res {
        Ok(value) => value,
        Err(err) => unreachable!("特征序列计算失败：{err}"),
    }
}

fn unwrap_frame(res: Result<u64, TransientSchedulerError>) -> u64 {
    match res {
        Ok(value) => value,
        Err(err) => unreachable!("帧位置映射失败：{err}"),
    }
}

fn unwrap_json(res: Result<String, TransientSchedulerError>) -> String {
    match res {
        Ok(value) => value,
        Err(err) => unreachable!("序列化失败：{err}"),
    }
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x00000100000001b3);
    }
    hash
}

fn contains_cjk(text: &str) -> bool {
    text.chars().any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
}

fn impulse_signal(total_len: usize, peaks: &[usize]) -> Vec<f32> {
    let mut signal = vec![0.0_f32; total_len];
    for &pos in peaks {
        for offset in 0..8usize {
            let idx = pos.saturating_add(offset);
            if idx < total_len {
                let amp = 0.95_f32 * (-(offset as f32) * 0.35_f32).exp();
                signal[idx] = if offset % 2 == 0 { amp } else { -amp * 0.8 };
            }
        }
    }
    signal
}

fn alignment_digest(map: &TrackAlignmentMap) -> (u64, String) {
    let json = match serde_json::to_string(map) {
        Ok(text) => text,
        Err(err) => unreachable!("对齐映射序列化失败：{err}"),
    };
    (fnv1a_64(json.as_bytes()), json)
}

#[test]
fn transient_detection_boundary_checks() {
    let min_cfg = unwrap_cfg(DetectorConfig::new(
        48_000,
        MIN_WINDOW_SIZE,
        1,
        0.0,
        0.0,
        1.0,
        0.0,
        0,
        DetectionMethod::EnergyEnvelope,
    ));
    assert!(min_cfg.validate().is_ok());

    let max_cfg = unwrap_cfg(DetectorConfig::new(
        96_000,
        MAX_DFT_WINDOW_SIZE,
        MAX_DFT_WINDOW_SIZE,
        1.0,
        1.0,
        0.0,
        1.0,
        1024,
        DetectionMethod::SpectralFlux,
    ));
    assert!(max_cfg.validate().is_ok());

    assert_eq!(
        DetectorConfig::new(
            0,
            64,
            16,
            0.5,
            0.5,
            0.5,
            0.5,
            8,
            DetectionMethod::Hybrid
        ),
        Err(TransientSchedulerError::InvalidSampleRate { sample_rate_hz: 0 })
    );

    for bad_window in [0usize, MIN_WINDOW_SIZE - 1, MIN_WINDOW_SIZE + 1, MAX_DFT_WINDOW_SIZE + 2] {
        assert_eq!(
            DetectorConfig::new(
                44_100,
                bad_window,
                1,
                0.5,
                0.5,
                0.5,
                0.5,
                0,
                DetectionMethod::Hybrid
            ),
            Err(TransientSchedulerError::InvalidWindowSize {
                window_size: bad_window
            })
        );
    }

    assert_eq!(
        DetectorConfig::new(
            44_100,
            64,
            0,
            0.5,
            0.5,
            0.5,
            0.5,
            0,
            DetectionMethod::Hybrid
        ),
        Err(TransientSchedulerError::InvalidHopSize {
            hop_size: 0,
            window_size: 64
        })
    );
    assert_eq!(
        DetectorConfig::new(
            44_100,
            64,
            65,
            0.5,
            0.5,
            0.5,
            0.5,
            0,
            DetectionMethod::Hybrid
        ),
        Err(TransientSchedulerError::InvalidHopSize {
            hop_size: 65,
            window_size: 64
        })
    );

    for bad_threshold in [-0.01_f64, 1.01, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let e_err = DetectorConfig::new(
            44_100,
            64,
            16,
            bad_threshold,
            0.5,
            0.5,
            0.5,
            0,
            DetectionMethod::Hybrid,
        );
        assert!(matches!(
            e_err,
            Err(TransientSchedulerError::InvalidThreshold {
                field: "energy_threshold",
                ..
            })
        ));
        let f_err = DetectorConfig::new(
            44_100,
            64,
            16,
            0.5,
            bad_threshold,
            0.5,
            0.5,
            0,
            DetectionMethod::Hybrid,
        );
        assert!(matches!(
            f_err,
            Err(TransientSchedulerError::InvalidThreshold {
                field: "flux_threshold",
                ..
            })
        ));
    }

    for bad_weight in [-0.5_f64, f64::NAN, f64::INFINITY] {
        assert!(matches!(
            DetectorConfig::new(
                44_100,
                64,
                16,
                0.5,
                0.5,
                bad_weight,
                0.5,
                0,
                DetectionMethod::Hybrid,
            ),
            Err(TransientSchedulerError::InvalidWeight {
                field: "energy_weight",
                ..
            })
        ));
        assert!(matches!(
            DetectorConfig::new(
                44_100,
                64,
                16,
                0.5,
                0.5,
                0.5,
                bad_weight,
                0,
                DetectionMethod::Hybrid,
            ),
            Err(TransientSchedulerError::InvalidWeight {
                field: "flux_weight",
                ..
            })
        ));
    }

    assert!(matches!(
        DetectorConfig::new(
            44_100,
            64,
            16,
            0.5,
            0.5,
            0.0,
            0.0,
            0,
            DetectionMethod::Hybrid,
        ),
        Err(TransientSchedulerError::InvalidWeight {
            field: "energy_weight+flux_weight",
            ..
        })
    ));

    assert_eq!(
        compute_energy_envelope(&[], 32, 8),
        Err(TransientSchedulerError::EmptyAudioSamples)
    );
    assert_eq!(
        compute_spectral_flux(&vec![0.0_f32; 31], 32, 8),
        Err(TransientSchedulerError::InsufficientSamples {
            actual: 31,
            required: 32
        })
    );

    let mut with_nan = vec![0.0_f32; 64];
    with_nan[19] = f32::NAN;
    assert_eq!(
        compute_energy_envelope(&with_nan, 32, 8),
        Err(TransientSchedulerError::NonFiniteSample { index: 19 })
    );
    with_nan[19] = f32::NEG_INFINITY;
    assert_eq!(
        compute_spectral_flux(&with_nan, 32, 8),
        Err(TransientSchedulerError::NonFiniteSample { index: 19 })
    );

    let exact_silence = vec![0.0_f32; 32];
    assert_eq!(unwrap_series(compute_energy_envelope(&exact_silence, 32, 16)), vec![0.0]);
    assert_eq!(unwrap_series(compute_spectral_flux(&exact_silence, 32, 16)), vec![0.0]);

    let exact_impulse = impulse_signal(32, &[8]);
    let energy_one = unwrap_series(compute_energy_envelope(&exact_impulse, 32, 32));
    assert_eq!(energy_one.len(), 1);
    assert!((energy_one[0] - 1.0).abs() < 1e-12);
    let flux_one = unwrap_series(compute_spectral_flux(&exact_impulse, 32, 32));
    assert_eq!(flux_one, vec![0.0]);

    let signal = impulse_signal(512, &[96, 320]);
    for method in [
        DetectionMethod::EnergyEnvelope,
        DetectionMethod::SpectralFlux,
        DetectionMethod::Hybrid,
    ] {
        let cfg = unwrap_cfg(DetectorConfig::new(
            48_000,
            32,
            16,
            0.55,
            0.55,
            0.5,
            0.5,
            80,
            method,
        ));
        let anchors = unwrap_anchors(detect_transient_anchors(&signal, &cfg, 700));
        assert!(
            anchors.len() >= 2,
            "检测方法 {method:?} 至少应检出两个脉冲瞬态"
        );
        assert_eq!(anchors[0].id.get(), 700);
        for pair in anchors.windows(2) {
            assert!(pair[1].frame_index.saturating_sub(pair[0].frame_index) >= 80);
        }
        for anchor in &anchors {
            assert!(anchor.validate().is_ok());
            assert_eq!(anchor.method, method);
            assert!(!anchor.locked);
            let expected_time = anchor.frame_index as f64 / 48_000.0;
            assert!((anchor.time_sec - expected_time).abs() < 1e-12);
            assert!((0.0..=1.0).contains(&anchor.energy_score));
            assert!((0.0..=1.0).contains(&anchor.spectral_flux_score));
            assert!((0.0..=1.0).contains(&anchor.combined_confidence));
        }
    }
}

#[test]
fn deduplication_and_lock_priority_suite() {
    assert!(deduplicate_anchors(&[], 64).is_empty());

    let a_low = make_anchor(10, 100, 48_000, 0.4, 0.4, 0.4, DetectionMethod::Hybrid, false);
    let a_high = make_anchor(11, 140, 48_000, 0.9, 0.9, 0.9, DetectionMethod::Hybrid, false);
    let a_locked_early =
        make_anchor(12, 120, 48_000, 0.2, 0.2, 0.2, DetectionMethod::Hybrid, true);
    let a_locked_same =
        make_anchor(13, 120, 48_000, 0.3, 0.3, 0.3, DetectionMethod::Hybrid, true);
    let a_boundary =
        make_anchor(14, 170, 48_000, 0.7, 0.7, 0.7, DetectionMethod::Hybrid, false);

    let zero_spacing = deduplicate_anchors(
        &[
            a_boundary.clone(),
            a_low.clone(),
            a_locked_same.clone(),
            a_high.clone(),
            a_locked_early.clone(),
        ],
        0,
    );
    assert_eq!(zero_spacing.len(), 5);
    assert_eq!(zero_spacing[0].id.get(), 10);
    assert_eq!(zero_spacing[1].id.get(), 13);
    assert_eq!(zero_spacing[2].id.get(), 12);
    assert_eq!(zero_spacing[3].id.get(), 11);
    assert_eq!(zero_spacing[4].id.get(), 14);

    let forward = deduplicate_anchors(
        &[
            a_low.clone(),
            a_locked_early.clone(),
            a_locked_same.clone(),
            a_high.clone(),
            a_boundary.clone(),
        ],
        50,
    );
    let reversed = deduplicate_anchors(
        &[
            a_boundary,
            a_high,
            a_locked_same,
            a_locked_early,
            a_low,
        ],
        50,
    );
    assert_eq!(forward, reversed);
    let kept_ids: Vec<u64> = forward.iter().map(|a| a.id.get()).collect();
    assert_eq!(kept_ids, vec![13, 12, 14]);

    let exact_gap_left =
        make_anchor(20, 100, 48_000, 0.5, 0.5, 0.5, DetectionMethod::EnergyEnvelope, false);
    let exact_gap_right =
        make_anchor(21, 150, 48_000, 0.6, 0.6, 0.6, DetectionMethod::EnergyEnvelope, false);
    let exact_kept = deduplicate_anchors(&[exact_gap_left, exact_gap_right], 50);
    assert_eq!(exact_kept.len(), 2);

    let tight_left =
        make_anchor(30, 100, 48_000, 0.5, 0.5, 0.5, DetectionMethod::SpectralFlux, false);
    let tight_right =
        make_anchor(31, 149, 48_000, 0.8, 0.8, 0.8, DetectionMethod::SpectralFlux, false);
    let tight_kept = deduplicate_anchors(&[tight_left, tight_right], 50);
    assert_eq!(tight_kept.len(), 1);
    assert_eq!(tight_kept[0].id.get(), 31);
}

#[test]
fn locked_anchor_multitrack_alignment_suite() {
    let leader = TrackAnchorSet {
        track_id: 1,
        clip_id: 100,
        anchors: vec![
            make_anchor(1, 1000, 48_000, 0.9, 0.9, 0.9, DetectionMethod::Hybrid, false),
            make_anchor(2, 2000, 48_000, 0.8, 0.8, 0.8, DetectionMethod::Hybrid, false),
            make_anchor(3, 3000, 48_000, 0.85, 0.85, 0.85, DetectionMethod::Hybrid, false),
        ],
    };
    let follower = TrackAnchorSet {
        track_id: 2,
        clip_id: 200,
        anchors: vec![
            make_anchor(11, 1040, 48_000, 0.8, 0.8, 0.8, DetectionMethod::Hybrid, false),
            make_anchor(12, 1960, 48_000, 0.9, 0.9, 0.9, DetectionMethod::Hybrid, true),
            make_anchor(13, 3400, 48_000, 0.7, 0.7, 0.7, DetectionMethod::Hybrid, false),
        ],
    };
    let empty_follower = TrackAnchorSet {
        track_id: 3,
        clip_id: 300,
        anchors: Vec::new(),
    };

    assert!(matches!(
        build_multitrack_alignment_map(
            &[leader.clone(), follower.clone()],
            1,
            MIN_STRETCH_FACTOR - 0.01,
            100,
            AlignmentMode::SnapToLeader,
        ),
        Err(TransientSchedulerError::InvalidStretchFactor { .. })
    ));
    assert!(matches!(
        build_multitrack_alignment_map(
            &[leader.clone(), follower.clone()],
            1,
            MAX_STRETCH_FACTOR + 0.01,
            100,
            AlignmentMode::SnapToLeader,
        ),
        Err(TransientSchedulerError::InvalidStretchFactor { .. })
    ));
    assert!(matches!(
        build_multitrack_alignment_map(
            &[leader.clone(), follower.clone()],
            1,
            f64::NAN,
            100,
            AlignmentMode::SnapToLeader,
        ),
        Err(TransientSchedulerError::InvalidStretchFactor { .. })
    ));
    assert_eq!(
        build_multitrack_alignment_map(
            &[leader.clone(), follower.clone()],
            1,
            1.25,
            0,
            AlignmentMode::NearestWithinTolerance,
        ),
        Err(TransientSchedulerError::InvalidToleranceFrames {
            tolerance_frames: 0
        })
    );
    assert_eq!(
        build_multitrack_alignment_map(
            &[leader.clone(), leader.clone()],
            1,
            1.0,
            50,
            AlignmentMode::SnapToLeader,
        ),
        Err(TransientSchedulerError::DuplicateTrackId { track_id: 1 })
    );
    assert_eq!(
        build_multitrack_alignment_map(
            &[leader.clone(), follower.clone()],
            999,
            1.0,
            50,
            AlignmentMode::SnapToLeader,
        ),
        Err(TransientSchedulerError::LeaderTrackNotFound {
            leader_track_id: 999
        })
    );

    let snap_map = unwrap_map(build_multitrack_alignment_map(
        &[leader.clone(), follower.clone(), empty_follower.clone()],
        1,
        1.5,
        80,
        AlignmentMode::SnapToLeader,
    ));
    let snap_pairs: &[AlignedAnchorPair] = match snap_map.pairs_for_track(2) {
        Some(pairs) => pairs,
        None => unreachable!("应存在轨道 2 的对齐配对"),
    };
    assert_eq!(snap_pairs.len(), 2);
    assert_eq!(snap_pairs[0].target_frame, 1500);
    assert_eq!(snap_pairs[0].drift_frames, 40);
    assert_eq!(snap_pairs[1].target_frame, 2940);
    assert_eq!(snap_pairs[1].drift_frames, -40);

    let prop_map = unwrap_map(build_multitrack_alignment_map(
        &[leader.clone(), follower.clone()],
        1,
        1.5,
        80,
        AlignmentMode::Proportional,
    ));
    let prop_pairs = match prop_map.pairs_for_track(2) {
        Some(pairs) => pairs,
        None => unreachable!("应存在比例对齐配对"),
    };
    assert_eq!(prop_pairs.len(), 2);
    assert_eq!(prop_pairs[0].target_frame, 1530);
    assert_eq!(prop_pairs[1].target_frame, 2940);

    let nearest_map = unwrap_map(build_multitrack_alignment_map(
        &[leader, follower],
        1,
        1.5,
        80,
        AlignmentMode::NearestWithinTolerance,
    ));
    assert_eq!(nearest_map.pairs_for_track(2), Some(snap_pairs));

    assert_eq!(unwrap_frame(snap_map.map_source_to_target_frame(2, 0)), 0);
    assert_eq!(unwrap_frame(snap_map.map_source_to_target_frame(2, 1040)), 1500);
    assert_eq!(unwrap_frame(snap_map.map_source_to_target_frame(2, 1500)), 2220);
    assert_eq!(unwrap_frame(snap_map.map_source_to_target_frame(2, 1960)), 2940);
    assert_eq!(unwrap_frame(snap_map.map_source_to_target_frame(2, 2160)), 3240);

    assert_eq!(unwrap_frame(snap_map.map_target_to_source_frame(2, 0)), 0);
    assert_eq!(unwrap_frame(snap_map.map_target_to_source_frame(2, 1500)), 1040);
    assert_eq!(unwrap_frame(snap_map.map_target_to_source_frame(2, 2220)), 1500);
    assert_eq!(unwrap_frame(snap_map.map_target_to_source_frame(2, 2940)), 1960);
    assert_eq!(unwrap_frame(snap_map.map_target_to_source_frame(2, 3240)), 2160);

    assert_eq!(unwrap_frame(snap_map.map_source_to_target_frame(3, 1000)), 1500);
    assert_eq!(unwrap_frame(snap_map.map_target_to_source_frame(3, 1500)), 1000);
    assert_eq!(
        snap_map.map_source_to_target_frame(88, 100),
        Err(TransientSchedulerError::TrackMappingNotFound { track_id: 88 })
    );
    assert_eq!(
        snap_map.map_target_to_source_frame(88, 100),
        Err(TransientSchedulerError::TrackMappingNotFound { track_id: 88 })
    );

    let zero_tol_snap = unwrap_map(build_multitrack_alignment_map(
        &[
            TrackAnchorSet {
                track_id: 1,
                clip_id: 1,
                anchors: vec![make_anchor(
                    1,
                    0,
                    48_000,
                    0.9,
                    0.9,
                    0.9,
                    DetectionMethod::Hybrid,
                    false,
                )],
            },
            TrackAnchorSet {
                track_id: 2,
                clip_id: 2,
                anchors: vec![make_anchor(
                    2,
                    0,
                    48_000,
                    0.9,
                    0.9,
                    0.9,
                    DetectionMethod::Hybrid,
                    false,
                )],
            },
        ],
        1,
        2.0,
        0,
        AlignmentMode::SnapToLeader,
    ));
    assert_eq!(unwrap_frame(zero_tol_snap.map_source_to_target_frame(2, 0)), 0);
    assert_eq!(unwrap_frame(zero_tol_snap.map_target_to_source_frame(2, 0)), 0);
}

#[test]
fn warp_locking_and_atomic_history_suite() {
    let anchors = vec![
        make_anchor(1, 500, 48_000, 0.9, 0.9, 0.9, DetectionMethod::Hybrid, false),
        make_anchor(2, 520, 48_000, 0.6, 0.6, 0.6, DetectionMethod::Hybrid, false),
    ];
    let markers = vec![
        make_marker(101, 500, 500, Some(1), false, true, "主底鼓"),
        make_marker(102, 520, 520, Some(1), false, true, "联动标记"),
        make_marker(103, 900, 900, None, false, false, "手动标记"),
    ];
    let mut state = unwrap_list(WarpMarkerList::new(10, 48_000, anchors, markers));

    assert!(state.lock_anchor(TransientAnchorId::new(1)).is_ok());
    assert!(state.anchors[0].locked);
    assert!(state.markers[0].locked);
    assert!(state.markers[1].locked);
    assert!(!state.markers[2].locked);
    assert_eq!(
        state.lock_anchor(TransientAnchorId::new(999)),
        Err(TransientSchedulerError::AnchorNotFound { anchor_id: 999 })
    );
    assert!(state.unlock_anchor(TransientAnchorId::new(1)).is_ok());
    assert!(!state.anchors[0].locked);
    assert!(!state.markers[0].locked);
    assert!(!state.markers[1].locked);

    assert_eq!(
        WarpHistory::new(0),
        Err(TransientSchedulerError::InvalidHistoryDepth { max_depth: 0 })
    );
    let mut history = unwrap_history(WarpHistory::new(3));
    assert_eq!(DEFAULT_MAX_HISTORY_DEPTH, 256);
    assert_eq!(history.undo(&mut state), Ok(None));
    assert_eq!(history.redo(&mut state), Ok(None));

    assert!(history
        .apply_command(
            &mut state,
            WarpCommand::SetAnchorLocked {
                anchor_id: TransientAnchorId::new(1),
                locked: true,
            },
        )
        .is_ok());
    let locked_snapshot = state.clone();
    assert_eq!(
        history.apply_command(
            &mut state,
            WarpCommand::MoveMarker {
                marker_id: WarpMarkerId::new(101),
                new_target_frame: 510,
            },
        ),
        Err(TransientSchedulerError::MarkerLocked { marker_id: 101 })
    );
    assert_eq!(
        history.apply_command(
            &mut state,
            WarpCommand::RemoveMarker {
                marker_id: WarpMarkerId::new(102),
            },
        ),
        Err(TransientSchedulerError::MarkerLocked { marker_id: 102 })
    );
    assert_eq!(state, locked_snapshot);
    assert_eq!(history.undo_len(), 1);
    assert_eq!(history.redo_len(), 0);

    assert!(history
        .apply_command(
            &mut state,
            WarpCommand::SetPreserveTransient {
                marker_id: WarpMarkerId::new(103),
                preserve: true,
            },
        )
        .is_ok());
    assert!(state.markers[2].preserve_transient);

    assert!(history
        .apply_command(
            &mut state,
            WarpCommand::InsertMarker {
                marker: make_marker(104, 1200, 1250, Some(2), false, true, "新增瞬态"),
            },
        )
        .is_ok());
    assert_eq!(history.undo_len(), 3);

    assert_eq!(
        history.apply_command(
            &mut state,
            WarpCommand::InsertMarker {
                marker: make_marker(105, 1300, 1100, None, false, false, "非单调"),
            },
        ),
        Err(TransientSchedulerError::NonMonotonicTargetFrame {
            marker_id: 105,
            target_frame: 1100,
            previous_target_frame: 1250,
        })
    );
    assert_eq!(history.undo_len(), 3);

    assert!(history
        .apply_command(
            &mut state,
            WarpCommand::ApplyDeduplication {
                min_spacing_frames: 64,
            },
        )
        .is_ok());
    assert_eq!(history.undo_len(), 3);
    assert_eq!(state.anchors.len(), 1);
    assert_eq!(state.anchors[0].id.get(), 1);
    assert_eq!(state.markers[3].anchor_id, None);

    assert!(history
        .apply_command(
            &mut state,
            WarpCommand::ReplaceAnchors {
                anchors: vec![make_anchor(
                    9,
                    500,
                    48_000,
                    0.95,
                    0.95,
                    0.95,
                    DetectionMethod::Hybrid,
                    false,
                )],
            },
        )
        .is_ok());
    assert!(state.markers.iter().all(|m| m.anchor_id.is_none()));

    assert!(matches!(history.undo(&mut state), Ok(Some(WarpCommand::ReplaceAnchors { .. }))));
    assert_eq!(state.anchors[0].id.get(), 1);
    assert_eq!(history.redo_len(), 1);
    assert!(matches!(history.redo(&mut state), Ok(Some(WarpCommand::ReplaceAnchors { .. }))));
    assert_eq!(state.anchors[0].id.get(), 9);
    assert_eq!(history.redo_len(), 0);

    history.clear();
    assert_eq!(history.undo_len(), 0);
    assert_eq!(history.redo_len(), 0);
}

#[test]
fn deterministic_digest_and_json_roundtrip_suite() {
    let leader_a = TrackAnchorSet {
        track_id: 1,
        clip_id: 10,
        anchors: vec![
            make_anchor(2, 2000, 48_000, 0.8, 0.8, 0.8, DetectionMethod::Hybrid, false),
            make_anchor(1, 1000, 48_000, 0.9, 0.9, 0.9, DetectionMethod::Hybrid, false),
        ],
    };
    let leader_b = TrackAnchorSet {
        track_id: 1,
        clip_id: 10,
        anchors: vec![
            make_anchor(1, 1000, 48_000, 0.9, 0.9, 0.9, DetectionMethod::Hybrid, false),
            make_anchor(2, 2000, 48_000, 0.8, 0.8, 0.8, DetectionMethod::Hybrid, false),
        ],
    };
    let follower_a = TrackAnchorSet {
        track_id: 2,
        clip_id: 20,
        anchors: vec![
            make_anchor(22, 2020, 48_000, 0.7, 0.7, 0.7, DetectionMethod::Hybrid, true),
            make_anchor(21, 980, 48_000, 0.75, 0.75, 0.75, DetectionMethod::Hybrid, false),
        ],
    };
    let follower_b = TrackAnchorSet {
        track_id: 2,
        clip_id: 20,
        anchors: vec![
            make_anchor(21, 980, 48_000, 0.75, 0.75, 0.75, DetectionMethod::Hybrid, false),
            make_anchor(22, 2020, 48_000, 0.7, 0.7, 0.7, DetectionMethod::Hybrid, true),
        ],
    };
    let side_track = TrackAnchorSet {
        track_id: 3,
        clip_id: 30,
        anchors: vec![make_anchor(
            31,
            1010,
            48_000,
            0.8,
            0.8,
            0.8,
            DetectionMethod::Hybrid,
            false,
        )],
    };

    let map_one = unwrap_map(build_multitrack_alignment_map(
        &[side_track.clone(), follower_a, leader_a],
        1,
        1.25,
        64,
        AlignmentMode::SnapToLeader,
    ));
    let map_two = unwrap_map(build_multitrack_alignment_map(
        &[leader_b.clone(), follower_b.clone(), side_track.clone()],
        1,
        1.25,
        64,
        AlignmentMode::SnapToLeader,
    ));
    let (digest_one, json_one) = alignment_digest(&map_one);
    let (digest_two, json_two) = alignment_digest(&map_two);
    assert_eq!(digest_one, digest_two);
    assert_eq!(json_one, json_two);

    let prop_map = unwrap_map(build_multitrack_alignment_map(
        &[leader_b, follower_b, side_track],
        1,
        1.25,
        64,
        AlignmentMode::Proportional,
    ));
    let (digest_prop, _) = alignment_digest(&prop_map);
    assert_ne!(digest_one, digest_prop);

    let list = unwrap_list(WarpMarkerList::new(
        77,
        48_000,
        vec![make_anchor(
            5,
            1000,
            48_000,
            0.9,
            0.8,
            0.85,
            DetectionMethod::Hybrid,
            true,
        )],
        vec![make_marker(
            50,
            1000,
            1250,
            Some(5),
            true,
            true,
            "锁定瞬态点",
        )],
    ));
    let encoded = unwrap_json(list.to_json_string());
    let decoded = unwrap_list(WarpMarkerList::from_json_str(&encoded));
    assert_eq!(decoded, list);

    let mut wrong_schema = list.clone();
    wrong_schema.schema_version = WARP_SCHEMA_VERSION + 1;
    assert_eq!(
        wrong_schema.to_json_string(),
        Err(TransientSchedulerError::UnsupportedSchemaVersion {
            found: WARP_SCHEMA_VERSION + 1,
            expected: WARP_SCHEMA_VERSION,
        })
    );

    let bad_json = "{not-valid-json";
    assert!(matches!(
        WarpMarkerList::from_json_str(bad_json),
        Err(TransientSchedulerError::DeserializationFailed { .. })
    ));

    let bad_anchor = TransientAnchor {
        id: TransientAnchorId::new(1),
        frame_index: 0,
        time_sec: -0.1,
        energy_score: 0.5,
        spectral_flux_score: 0.5,
        combined_confidence: 0.5,
        method: DetectionMethod::Hybrid,
        locked: false,
    };
    assert!(matches!(
        bad_anchor.validate(),
        Err(TransientSchedulerError::InvalidConfidence { .. })
    ));
}

#[test]
fn simplified_chinese_error_messages_suite() {
    let errors = [
        TransientSchedulerError::InvalidSampleRate { sample_rate_hz: 0 },
        TransientSchedulerError::InvalidWindowSize { window_size: 3 },
        TransientSchedulerError::InvalidHopSize {
            hop_size: 0,
            window_size: 64,
        },
        TransientSchedulerError::EmptyAudioSamples,
        TransientSchedulerError::InsufficientSamples {
            actual: 10,
            required: 32,
        },
        TransientSchedulerError::NonFiniteSample { index: 5 },
        TransientSchedulerError::InvalidThreshold {
            field: "energy_threshold",
            value: "1.5".to_owned(),
        },
        TransientSchedulerError::InvalidWeight {
            field: "flux_weight",
            value: "-1".to_owned(),
        },
        TransientSchedulerError::InvalidStretchFactor {
            stretch_factor: "5.0".to_owned(),
        },
        TransientSchedulerError::AnchorNotFound { anchor_id: 11 },
        TransientSchedulerError::MarkerNotFound { marker_id: 22 },
        TransientSchedulerError::DuplicateMarkerId { marker_id: 33 },
        TransientSchedulerError::DuplicateAnchorId { anchor_id: 44 },
        TransientSchedulerError::MarkerLocked { marker_id: 55 },
        TransientSchedulerError::DuplicateSourceFrame { source_frame: 128 },
        TransientSchedulerError::NonMonotonicTargetFrame {
            marker_id: 66,
            target_frame: 100,
            previous_target_frame: 200,
        },
        TransientSchedulerError::LeaderTrackNotFound { leader_track_id: 7 },
        TransientSchedulerError::DuplicateTrackId { track_id: 8 },
        TransientSchedulerError::TrackMappingNotFound { track_id: 9 },
        TransientSchedulerError::InvalidToleranceFrames {
            tolerance_frames: 0,
        },
        TransientSchedulerError::InvalidHistoryDepth { max_depth: 0 },
        TransientSchedulerError::UnsupportedSchemaVersion {
            found: 2,
            expected: 1,
        },
        TransientSchedulerError::InvalidConfidence {
            value: "NaN".to_owned(),
        },
        TransientSchedulerError::SerializationFailed {
            detail: "测试错误".to_owned(),
        },
        TransientSchedulerError::DeserializationFailed {
            detail: "测试错误".to_owned(),
        },
    ];

    for err in errors {
        let message = err.to_string();
        assert!(!message.trim().is_empty(), "错误文案不应为空");
        assert!(contains_cjk(&message), "错误文案应包含简体中文：{message}");
    }
}
