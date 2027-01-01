use super::{
    CurveSegmentKind, SampleRoundingMode, SnapMode, TempoCurveSnapError, TempoCurveSpec, TempoNode,
    TempoSnapConfig, snap_beat, snap_bpm, snap_node,
};

fn approx_eq(actual: f64, target: f64, tol: f64) -> bool {
    (actual - target).abs() <= tol
}

#[test]
fn snap_beat_supports_modes_and_tolerance() {
    let nearest = TempoSnapConfig::new(0.25, 0.08, SnapMode::Nearest, None);
    assert!(nearest.is_ok());
    let cfg = match nearest {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    let hit = snap_beat(1.22, &cfg);
    assert_eq!(hit, Ok((1.25, true)));
    let miss = snap_beat(1.12, &cfg);
    assert_eq!(miss, Ok((1.12, false)));

    let floor_cfg = match TempoSnapConfig::new(0.5, 0.5, SnapMode::Floor, None) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(snap_beat(2.49, &floor_cfg), Ok((2.0, true)));

    let ceil_cfg = match TempoSnapConfig::new(0.5, 0.5, SnapMode::Ceil, None) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(snap_beat(2.01, &ceil_cfg), Ok((2.5, true)));

    let off_cfg = match TempoSnapConfig::new(0.5, 1.0, SnapMode::Off, None) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(snap_beat(2.33, &off_cfg), Ok((2.33, false)));
}

#[test]
fn snap_node_quantizes_beat_and_bpm() {
    let cfg = match TempoSnapConfig::new(0.25, 0.1, SnapMode::Nearest, Some(5.0)) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    let node = TempoNode::new(3.21, 122.4, CurveSegmentKind::Linear);
    let result = match snap_node(&node, &cfg, 20.0, 300.0) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert!(approx_eq(result.snapped_beat, 3.25, 1e-12));
    assert!(approx_eq(result.snapped_bpm, 120.0, 1e-12));
    assert!(result.beat_snapped);
    assert!(result.bpm_snapped);
    assert_eq!(snap_bpm(120.0, Some(5.0), 20.0, 300.0), Ok((120.0, false)));
}

#[test]
fn step_and_linear_integration_match_closed_form() {
    let nodes = vec![
        TempoNode::new(0.0, 120.0, CurveSegmentKind::Step),
        TempoNode::new(4.0, 120.0, CurveSegmentKind::Linear),
        TempoNode::new(8.0, 240.0, CurveSegmentKind::Step),
    ];
    let spec = match TempoCurveSpec::new(nodes, 48_000) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(spec.nodes().len(), 3);
    assert_eq!(spec.sample_rate_hz(), 48_000);
    let sec_4 = match spec.seconds_at_beat(4.0) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert!(approx_eq(sec_4, 2.0, 1e-12));

    let linear_ref = 60.0 * 4.0 * 2.0_f64.ln() / 120.0;
    let sec_8 = match spec.seconds_at_beat(8.0) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert!(approx_eq(sec_8, 2.0 + linear_ref, 1e-12));

    let inv_beat = match spec.beat_at_seconds(2.0 + linear_ref * 0.5) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    let roundtrip = match spec.seconds_at_beat(inv_beat) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert!(approx_eq(roundtrip, 2.0 + linear_ref * 0.5, 1e-9));
}

#[test]
fn parabolic_integration_and_inverse_roundtrip() {
    let nodes = vec![
        TempoNode::new(0.0, 100.0, CurveSegmentKind::Parabolic { curvature: 80.0 }),
        TempoNode::new(4.0, 140.0, CurveSegmentKind::Step),
    ];
    let spec = match TempoCurveSpec::new(nodes, 44_100) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    let mid_bpm = match spec.bpm_at_beat(2.0) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert!(approx_eq(mid_bpm, 140.0, 1e-12));

    let linear_spec = match TempoCurveSpec::new(
        vec![
            TempoNode::new(0.0, 100.0, CurveSegmentKind::Linear),
            TempoNode::new(4.0, 140.0, CurveSegmentKind::Step),
        ],
        44_100,
    ) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    let para_sec = match spec.seconds_at_beat(4.0) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    let lin_sec = match linear_spec.seconds_at_beat(4.0) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert!(para_sec < lin_sec);

    let inv = match spec.beat_at_seconds(para_sec * 0.5) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    let back_sec = match spec.seconds_at_beat(inv) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert!(approx_eq(back_sec, para_sec * 0.5, 1e-6));
}

#[test]
fn playhead_sample_conversion_and_range_work() {
    let nodes = vec![
        TempoNode::new(0.0, 120.0, CurveSegmentKind::Step),
        TempoNode::new(4.0, 150.0, CurveSegmentKind::Linear),
        TempoNode::new(8.0, 150.0, CurveSegmentKind::Step),
    ];
    let spec = match TempoCurveSpec::new(nodes, 48_000) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    let playhead = match spec.beat_to_playhead(2.0, SampleRoundingMode::Nearest) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(playhead.sample_index, 48_000);
    assert!(approx_eq(playhead.seconds, 1.0, 1e-12));

    assert_eq!(
        spec.seconds_to_sample(1.0 + 0.3 / 48_000.0, SampleRoundingMode::Floor),
        Ok(48_000)
    );
    assert_eq!(
        spec.seconds_to_sample(1.0 + 0.3 / 48_000.0, SampleRoundingMode::Ceil),
        Ok(48_001)
    );

    let reverse = match spec.sample_to_playhead(96_000) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert!(approx_eq(reverse.beat, 4.0, 1e-9));

    let range = match spec.convert_sample_range(24_000, 96_000) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(range.frame_count, 72_000);
    assert!(approx_eq(range.start_beat, 1.0, 1e-9));
    assert!(approx_eq(range.end_beat, 4.0, 1e-9));

    let hash_a = spec.checksum_fnv1a64();
    let hash_b = spec.checksum_fnv1a64();
    assert_eq!(hash_a, hash_b);
    assert_ne!(hash_a, 0);
}

#[test]
fn errors_use_simplified_chinese_messages() {
    let empty_err = TempoCurveSpec::new(vec![], 48_000);
    assert_eq!(empty_err, Err(TempoCurveSnapError::EmptyCurve));
    if let Err(err) = empty_err {
        assert!(err.to_string().contains("不能为空"));
    }

    let rate_err = TempoCurveSpec::new(vec![TempoNode::new(0.0, 120.0, CurveSegmentKind::Step)], 0);
    assert_eq!(
        rate_err,
        Err(TempoCurveSnapError::InvalidSampleRate { sample_rate_hz: 0 })
    );
    if let Err(err) = rate_err {
        assert!(err.to_string().contains("采样率"));
    }

    let non_mono = TempoCurveSpec::new(
        vec![
            TempoNode::new(4.0, 120.0, CurveSegmentKind::Step),
            TempoNode::new(4.0, 130.0, CurveSegmentKind::Step),
        ],
        48_000,
    );
    assert!(non_mono.is_err());
    if let Err(err) = non_mono {
        assert!(err.to_string().contains("严格递增"));
    }

    let para_neg = TempoCurveSpec::new(
        vec![
            TempoNode::new(
                0.0,
                100.0,
                CurveSegmentKind::Parabolic { curvature: -500.0 },
            ),
            TempoNode::new(4.0, 100.0, CurveSegmentKind::Step),
        ],
        48_000,
    );
    assert!(para_neg.is_err());
    if let Err(err) = para_neg {
        assert!(err.to_string().contains("抛物线拍速"));
    }

    let spec = match TempoCurveSpec::new(
        vec![TempoNode::new(0.0, 120.0, CurveSegmentKind::Step)],
        48_000,
    ) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    let bad_range = spec.convert_sample_range(200, 100);
    assert!(bad_range.is_err());
    if let Err(err) = bad_range {
        assert!(err.to_string().contains("采样区间非法"));
    }
}

#[test]
fn snap_all_nodes_preserves_order_and_respects_bounds() {
    let nodes = vec![
        TempoNode::new(0.02, 118.2, CurveSegmentKind::Linear),
        TempoNode::new(3.98, 139.6, CurveSegmentKind::Step),
    ];
    let spec = match TempoCurveSpec::new(nodes, 48_000) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    let cfg = match TempoSnapConfig::new(0.5, 0.1, SnapMode::Nearest, Some(2.0)) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    let snapped = match spec.snap_all_nodes(&cfg) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(snapped.len(), 2);
    assert!(approx_eq(snapped[0].snapped_beat, 0.0, 1e-12));
    assert!(approx_eq(snapped[0].snapped_bpm, 118.0, 1e-12));
    assert!(approx_eq(snapped[1].snapped_beat, 4.0, 1e-12));
    assert!(approx_eq(snapped[1].snapped_bpm, 140.0, 1e-12));
}
