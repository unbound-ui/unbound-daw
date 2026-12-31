use super::{
    WarpAlgorithm, WarpMap, WarpMarker, WarpMarkerConfig, WarpMarkerError, WarpTransientKind,
    snap_frame_to_nearest_transient,
};

fn approx_eq(left: f64, right: f64, tol: f64) -> bool {
    (left - right).abs() <= tol
}

#[test]
fn linear_default_roundtrip_and_summary() {
    let config = match WarpMarkerConfig::standard_48k(120.0) {
        Ok(cfg) => cfg,
        Err(err) => {
            assert!(false, "意外的配置错误：{err}");
            return;
        }
    };
    let map = match WarpMap::linear_default(config, 96_000) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "意外的映射创建错误：{err}");
            return;
        }
    };
    assert_eq!(map.markers().len(), 2);
    assert!(approx_eq(map.source_to_beat(0).unwrap_or(-1.0), 0.0, 1e-9));
    assert!(approx_eq(
        map.source_to_beat(24_000).unwrap_or(-1.0),
        1.0,
        1e-9
    ));
    assert!(approx_eq(
        map.source_to_beat(96_000).unwrap_or(-1.0),
        4.0,
        1e-9
    ));
    assert!(approx_eq(
        map.beat_to_source(2.5).unwrap_or(-1.0),
        60_000.0,
        1e-6
    ));
    let summary = map.digest_summary();
    assert_eq!(summary.marker_count, 2);
    assert_eq!(summary.segment_count, 1);
    assert!(approx_eq(summary.total_beats, 4.0, 1e-9));
    assert!(approx_eq(summary.min_stretch_ratio, 1.0, 1e-9));
    assert!(approx_eq(summary.max_effective_bpm, 120.0, 1e-9));
    assert_eq!(summary.algorithm_label_zh, "节拍保持");
}

#[test]
fn config_validation_rejects_invalid_inputs() {
    assert!(matches!(
        WarpMarkerConfig::new(4_000, 120.0, 0.5, 2.0, 64, WarpAlgorithm::ComplexPro),
        Err(WarpMarkerError::InvalidSampleRate { .. })
    ));
    assert!(matches!(
        WarpMarkerConfig::new(48_000, 500.0, 0.5, 2.0, 64, WarpAlgorithm::ComplexPro),
        Err(WarpMarkerError::InvalidTempoBpm { .. })
    ));
    assert!(matches!(
        WarpMarkerConfig::new(48_000, f64::NAN, 0.5, 2.0, 64, WarpAlgorithm::ComplexPro),
        Err(WarpMarkerError::InvalidTempoBpm { .. })
    ));
    assert!(matches!(
        WarpMarkerConfig::new(48_000, 120.0, 2.0, 1.0, 64, WarpAlgorithm::ComplexPro),
        Err(WarpMarkerError::InvalidStretchRatioBounds)
    ));
    assert!(matches!(
        WarpMarkerConfig::new(48_000, 120.0, 0.5, 2.0, 1, WarpAlgorithm::ComplexPro),
        Err(WarpMarkerError::InvalidMarkerLimit { .. })
    ));
}

#[test]
fn insert_move_and_remove_marker_with_atomic_rollback() {
    let config = WarpMarkerConfig::standard_48k(120.0);
    assert!(config.is_ok());
    let Ok(config) = config else { return };
    let Ok(mut map) = WarpMap::linear_default(config, 96_000) else {
        assert!(false, "初始化映射失败");
        return;
    };
    let Ok(mid) = WarpMarker::new(10, 48_000, 2.0, WarpTransientKind::OnsetPeak, false, 0.92)
    else {
        assert!(false, "构造中间锚点失败");
        return;
    };
    assert!(map.insert_marker(mid).is_ok());
    assert_eq!(map.markers().len(), 3);

    assert!(matches!(
        map.insert_marker(mid),
        Err(WarpMarkerError::DuplicateMarkerId { marker_id: 10 })
    ));

    let before_bad_move = map.clone();
    assert!(matches!(
        map.move_marker_beat(10, 4.5),
        Err(WarpMarkerError::BeatPositionOutOfOrder { .. })
    ));
    assert_eq!(map, before_bad_move);

    assert!(map.move_marker_beat(10, 2.5).is_ok());
    assert!(approx_eq(
        map.source_to_beat(48_000).unwrap_or(-1.0),
        2.5,
        1e-9
    ));
    let segs = map.segments();
    assert_eq!(segs.len(), 2);
    assert!(approx_eq(segs[0].stretch_ratio, 1.25, 1e-9));
    assert!(approx_eq(segs[0].effective_bpm, 96.0, 1e-9));
    assert!(approx_eq(segs[1].stretch_ratio, 0.75, 1e-9));
    assert!(approx_eq(segs[1].effective_bpm, 160.0, 1e-9));

    assert!(matches!(
        map.remove_marker(1),
        Err(WarpMarkerError::BoundaryAnchorLocked { marker_id: 1 })
    ));
    assert!(matches!(
        map.remove_marker(2),
        Err(WarpMarkerError::BoundaryAnchorLocked { marker_id: 2 })
    ));

    let removed = map.remove_marker(10);
    assert!(removed.is_ok());
    assert_eq!(map.markers().len(), 2);
}

#[test]
fn stretch_ratio_bounds_prevent_extreme_warp() {
    let Ok(config) =
        WarpMarkerConfig::new(48_000, 120.0, 0.5, 2.0, 32, WarpAlgorithm::TransientSlice)
    else {
        assert!(false, "配置创建失败");
        return;
    };
    let Ok(mut map) = WarpMap::linear_default(config, 96_000) else {
        assert!(false, "映射创建失败");
        return;
    };
    let Ok(early) = WarpMarker::new(3, 12_000, 0.5, WarpTransientKind::OnsetPeak, false, 0.85)
    else {
        assert!(false, "锚点构造失败");
        return;
    };
    assert!(map.insert_marker(early).is_ok());
    assert!(matches!(
        map.move_marker_beat(3, 1.5),
        Err(WarpMarkerError::StretchRatioOutOfBounds { .. })
    ));
    assert!(matches!(
        map.scale_all_beats(3.0),
        Err(WarpMarkerError::StretchRatioOutOfBounds { .. })
    ));
    assert!(map.scale_all_beats(2.0).is_ok());
    assert!(approx_eq(map.digest_summary().total_beats, 8.0, 1e-9));
    assert!(approx_eq(map.max_stretch_deviation(), 1.0, 1e-9));
}

#[test]
fn quantize_markers_respects_locked_and_strength() {
    let Ok(config) = WarpMarkerConfig::standard_48k(120.0) else {
        assert!(false, "配置创建失败");
        return;
    };
    let Ok(mut map) = WarpMap::linear_default(config, 96_000) else {
        assert!(false, "映射创建失败");
        return;
    };
    let Ok(unlocked) = WarpMarker::new(11, 24_000, 1.18, WarpTransientKind::OnsetPeak, false, 0.9)
    else {
        assert!(false, "锚点构造失败");
        return;
    };
    let Ok(locked) = WarpMarker::new(
        12,
        48_000,
        2.12,
        WarpTransientKind::StrongDownbeat,
        true,
        0.95,
    ) else {
        assert!(false, "锚点构造失败");
        return;
    };
    assert!(map.insert_marker(unlocked).is_ok());
    assert!(map.insert_marker(locked).is_ok());

    assert!(matches!(
        map.quantize_markers_to_grid(0.0, 1.0, true),
        Err(WarpMarkerError::InvalidGridDivision)
    ));
    assert!(matches!(
        map.quantize_markers_to_grid(0.5, 1.5, true),
        Err(WarpMarkerError::InvalidQuantizeStrength)
    ));

    let adjusted = map.quantize_markers_to_grid(0.5, 0.5, true);
    assert_eq!(adjusted, Ok(1));
    assert!(approx_eq(
        map.source_to_beat(24_000).unwrap_or(-1.0),
        1.09,
        1e-9
    ));
    assert!(approx_eq(
        map.source_to_beat(48_000).unwrap_or(-1.0),
        2.12,
        1e-9
    ));

    let locked_move = map.move_marker_beat(12, 2.0);
    assert!(matches!(
        locked_move,
        Err(WarpMarkerError::MarkerLocked { marker_id: 12 })
    ));
}

#[test]
fn transient_snap_and_label_localization() {
    let transients = [1_000_u64, 5_000, 12_000, 24_050];
    assert_eq!(
        snap_frame_to_nearest_transient(24_000, &transients, 100),
        Ok(Some(24_050))
    );
    assert_eq!(
        snap_frame_to_nearest_transient(24_000, &transients, 20),
        Ok(None)
    );
    assert!(matches!(
        snap_frame_to_nearest_transient(24_000, &transients, 0),
        Err(WarpMarkerError::InvalidTransientTolerance)
    ));

    assert_eq!(WarpAlgorithm::RepitchTape.label_zh(), "磁带变调");
    assert_eq!(WarpAlgorithm::TextureGranular.label_zh(), "颗粒纹理");
    assert_eq!(WarpTransientKind::ManualAnchor.label_zh(), "手动锚点");

    let err_text = format!("{}", WarpMarkerError::EmptyClipDuration);
    assert!(err_text.contains("大于零"));
    let err_text_2 = format!("{}", WarpMarkerError::MarkerNotFound { marker_id: 42 });
    assert!(err_text_2.contains("42"));
}

#[test]
fn boundary_and_ordering_errors() {
    let Ok(config) = WarpMarkerConfig::standard_48k(120.0) else {
        assert!(false, "配置创建失败");
        return;
    };
    assert!(matches!(
        WarpMap::linear_default(config, 0),
        Err(WarpMarkerError::EmptyClipDuration)
    ));
    let Ok(m1) = WarpMarker::new(1, 0, 0.0, WarpTransientKind::StrongDownbeat, true, 1.0) else {
        assert!(false, "锚点构造失败");
        return;
    };
    let Ok(m2) = WarpMarker::new(2, 0, 2.0, WarpTransientKind::OnsetPeak, false, 1.0) else {
        assert!(false, "锚点构造失败");
        return;
    };
    assert!(matches!(
        WarpMap::new(config, 96_000, vec![m1, m2]),
        Err(WarpMarkerError::SourceFrameOutOfOrder { marker_id: 2 })
    ));
    assert!(matches!(
        WarpMarker::new(0, 100, 1.0, WarpTransientKind::ManualAnchor, false, 0.5),
        Err(WarpMarkerError::InvalidMarkerId { marker_id: 0 })
    ));
    assert!(matches!(
        WarpMarker::new(5, 100, -1.0, WarpTransientKind::ManualAnchor, false, 0.5),
        Err(WarpMarkerError::BeatBelowZero)
    ));
    assert!(matches!(
        WarpMarker::new(5, 100, 1.0, WarpTransientKind::ManualAnchor, false, 1.5),
        Err(WarpMarkerError::InvalidConfidence { .. })
    ));
}
