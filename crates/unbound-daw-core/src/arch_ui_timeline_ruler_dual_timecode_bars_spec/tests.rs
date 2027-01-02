use super::*;

fn default_map() -> TempoMeterMap {
    let sig = TimeSignature {
        numerator: 4,
        denominator: 4,
    };
    TempoMeterMap::new(960, 120_000, sig).unwrap_or_else(|_| build_empty_map())
}

fn build_empty_map() -> TempoMeterMap {
    TempoMeterMap {
        ppq: 960,
        tempo_events: BTreeMap::new(),
        meter_events: BTreeMap::new(),
        tempo_anchors_sec: BTreeMap::new(),
    }
}

#[test]
fn test_tempo_map_roundtrip_single_and_multi_tempo() {
    let sig = TimeSignature::new(4, 4);
    assert!(sig.is_ok());
    let Ok(sig) = sig else { return };
    let Ok(mut map) = TempoMeterMap::new(960, 120_000, sig) else {
        return;
    };
    assert!(map.insert_tempo(3840, 150_000).is_ok());
    let Ok(sec_bar2) = map.tick_to_seconds(3840) else {
        return;
    };
    assert!((sec_bar2 - 2.0).abs() < 1e-6);
    let Ok(sec_bar3) = map.tick_to_seconds(7680) else {
        return;
    };
    assert!((sec_bar3 - 3.6).abs() < 1e-6);
    let Ok(tick_back) = map.seconds_to_tick(3.6) else {
        return;
    };
    assert_eq!(tick_back, 7680);
}

#[test]
fn test_meter_change_bar_numbering() {
    let Ok(sig44) = TimeSignature::new(4, 4) else {
        return;
    };
    let Ok(sig34) = TimeSignature::new(3, 4) else {
        return;
    };
    let Ok(mut map) = TempoMeterMap::new(960, 120_000, sig44) else {
        return;
    };
    assert!(map.insert_meter(3840 * 2, sig34).is_ok());
    let Ok(pos_bar3) = map.tick_to_musical_pos(3840 * 2) else {
        return;
    };
    assert_eq!(pos_bar3.bar, 3);
    assert_eq!(pos_bar3.beat, 1);
    let Ok(pos_bar4) = map.tick_to_musical_pos(3840 * 2 + 960 * 3) else {
        return;
    };
    assert_eq!(pos_bar4.bar, 4);
    assert_eq!(pos_bar4.beat, 1);
    let Ok(tick_bar4) = map.musical_pos_to_tick(4, 1, 0) else {
        return;
    };
    assert_eq!(tick_bar4, 3840 * 2 + 960 * 3);
}

#[test]
fn test_invalid_time_signature_and_tempo_errors_are_chinese() {
    let err_sig = TimeSignature::new(4, 3);
    assert!(err_sig.is_err());
    if let Err(e) = err_sig {
        let msg = e.to_string();
        assert!(msg.contains("拍号"));
    }
    let err_tempo = TempoEvent::new(0, 1_000);
    assert!(err_tempo.is_err());
    if let Err(e) = err_tempo {
        let msg = e.to_string();
        assert!(msg.contains("速度"));
    }
}

#[test]
fn test_smpte_non_drop_and_drop_frame_roundtrip() {
    let tc_res = seconds_to_timecode(61.0, TimecodeFrameRate::Fps25, 0.0);
    assert!(tc_res.is_ok());
    if let Ok(tc) = tc_res {
        assert_eq!(tc.format_text(), "00:01:01:00");
        let back = timecode_to_seconds(tc, 0.0);
        assert!(back.is_ok());
        if let Ok(s) = back {
            assert!((s - 61.0).abs() < 0.05);
        }
    }

    let df_res = seconds_to_timecode(60.06, TimecodeFrameRate::Fps2997Drop, 0.0);
    assert!(df_res.is_ok());
    if let Ok(tc) = df_res {
        assert!(tc.format_text().contains(';'));
        let back = timecode_to_seconds(tc, 0.0);
        assert!(back.is_ok());
        if let Ok(s) = back {
            assert!((s - 60.06).abs() < 0.04);
        }
    }
}

#[test]
fn test_drop_frame_invalid_dropped_frame_rejected() {
    let bad = SmpteTimecode {
        hours: 0,
        minutes: 1,
        seconds: 0,
        frames: 0,
        frame_rate: TimecodeFrameRate::Fps2997Drop,
    };
    let err = bad.validate();
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.to_string().contains("丢帧"));
    }
}

#[test]
fn test_dual_ruler_plan_stacked_geometry_and_digest_stability() {
    let map = default_map();
    let cfg = DualRulerConfig::default();
    let vp = RulerViewport {
        start_seconds: 0.0,
        duration_seconds: 16.0,
        width_px: 1024.0,
    };
    let Ok(plan1) = DualRulerPlanner::plan(&cfg, vp, &map) else {
        return;
    };
    let Ok(plan2) = DualRulerPlanner::plan(&cfg, vp, &map) else {
        return;
    };
    assert_eq!(plan1.lanes.len(), 2);
    assert_eq!(plan1.lanes[0].kind, RulerLaneKind::BarsBeats);
    assert_eq!(plan1.lanes[1].kind, RulerLaneKind::Timecode);
    assert_eq!(plan1.signature_digest, plan2.signature_digest);
    assert!(plan1.max_roundtrip_error_ms < 1.0);
    assert!(!plan1.primary_ticks.is_empty());
    assert!(!plan1.secondary_ticks.is_empty());
}

#[test]
fn test_dual_ruler_single_primary_and_secondary_top() {
    let map = default_map();
    let vp = RulerViewport {
        start_seconds: 0.0,
        duration_seconds: 12.0,
        width_px: 800.0,
    };
    let mut cfg = DualRulerConfig {
        layout_mode: DualRulerLayoutMode::SinglePrimary,
        ..DualRulerConfig::default()
    };
    let Ok(single) = DualRulerPlanner::plan(&cfg, vp, &map) else {
        return;
    };
    assert_eq!(single.lanes.len(), 1);
    assert!(single.secondary_ticks.is_empty());

    cfg.layout_mode = DualRulerLayoutMode::StackedSecondaryTop;
    let Ok(swapped) = DualRulerPlanner::plan(&cfg, vp, &map) else {
        return;
    };
    assert_eq!(swapped.lanes.len(), 2);
    assert_eq!(swapped.lanes[0].kind, RulerLaneKind::Timecode);
    assert_eq!(swapped.lanes[1].kind, RulerLaneKind::BarsBeats);
}

#[test]
fn test_snap_resolution_prefers_specified_lane() {
    let map = default_map();
    let cfg = DualRulerConfig::default();
    let vp = RulerViewport {
        start_seconds: 0.0,
        duration_seconds: 10.0,
        width_px: 1000.0,
    };
    let Ok(plan) = DualRulerPlanner::plan(&cfg, vp, &map) else {
        return;
    };
    let target = 200.0;
    let snap =
        DualRulerPlanner::resolve_nearest_snap(&plan, target, Some(RulerLaneKind::BarsBeats), 30.0);
    assert!(snap.is_some());
    if let Some(cand) = snap {
        assert_eq!(cand.lane, RulerLaneKind::BarsBeats);
        assert!((cand.x_px - target).abs() <= 30.0);
    }
}

#[test]
fn test_seconds_and_samples_lanes() {
    let map = default_map();
    let vp = RulerViewport {
        start_seconds: 0.0,
        duration_seconds: 4.0,
        width_px: 640.0,
    };
    let cfg = DualRulerConfig {
        primary_lane: RulerLaneKind::Seconds,
        secondary_lane: RulerLaneKind::Samples,
        ..DualRulerConfig::default()
    };
    let Ok(plan) = DualRulerPlanner::plan(&cfg, vp, &map) else {
        return;
    };
    assert!(!plan.primary_ticks.is_empty());
    assert!(!plan.secondary_ticks.is_empty());
    let keys = DualRulerPlanner::collect_unique_anchor_keys(&plan);
    assert_eq!(
        keys.len(),
        plan.primary_ticks.len() + plan.secondary_ticks.len()
    );
}
