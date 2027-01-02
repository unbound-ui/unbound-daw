use super::*;

fn sample_clip(
    clip_id: &str,
    track_id: &str,
    start: u64,
    end: u64,
    head_handle: u64,
    tail_handle: u64,
) -> TimelineClipSpan {
    TimelineClipSpan {
        clip_id: clip_id.to_string(),
        track_id: track_id.to_string(),
        timeline_start_sample: start,
        timeline_end_sample: end,
        source_head_handle_samples: head_handle,
        source_tail_handle_samples: tail_handle,
        locked: false,
    }
}

#[test]
fn equal_power_curve_preserves_unit_power() {
    let ok = verify_curve_invariants(CrossfadeCurveKind::EqualPower, 128, 1e-9, 1e-9);
    assert_eq!(ok, Ok(true));
    let mid = evaluate_crossfade_gain(CrossfadeCurveKind::EqualPower, 0.5);
    assert!(mid.is_ok());
    if let Ok(pair) = mid {
        assert!((pair.power_sum - 1.0).abs() < 1e-9);
        assert!((pair.outgoing_gain - pair.incoming_gain).abs() < 1e-9);
    }
}

#[test]
fn equal_gain_and_s_curve_preserve_unit_sum() {
    assert_eq!(
        verify_curve_invariants(CrossfadeCurveKind::EqualGain, 64, 1e-9, 1e-9),
        Ok(true)
    );
    assert_eq!(
        verify_curve_invariants(CrossfadeCurveKind::SCurve, 64, 1e-9, 1e-9),
        Ok(true)
    );
    assert_eq!(
        verify_curve_invariants(CrossfadeCurveKind::EqualPowerSCurve, 64, 1e-9, 1e-9),
        Ok(true)
    );
}

#[test]
fn s_curve_mid_point_is_symmetric() {
    let pair = evaluate_crossfade_gain(CrossfadeCurveKind::SCurve, 0.5);
    assert!(pair.is_ok());
    if let Ok(p) = pair {
        assert!((p.outgoing_gain - 0.5).abs() < 1e-9);
        assert!((p.incoming_gain - 0.5).abs() < 1e-9);
    }
}

#[test]
fn clamp_to_available_overlap_limits_duration() {
    let out_clip = sample_clip("a", "t1", 0, 1200, 100, 100);
    let in_clip = sample_clip("b", "t1", 1000, 2200, 100, 100);
    let mut cfg = AutoCrossfadeSpecConfig::default_spec();
    cfg.policy = OverlapClipPolicy::ClampToAvailableOverlap;
    cfg.requested_duration_samples = 600;
    let res = resolve_pair_crossfade(&out_clip, &in_clip, &cfg);
    assert!(res.is_ok());
    if let Ok(r) = res {
        assert_eq!(r.effective_duration_samples, 200);
        assert_eq!(r.fade_start_sample, 1000);
        assert_eq!(r.fade_end_sample, 1200);
        assert!(
            r.clip_reasons
                .contains(&BoundaryClipReason::ClampedToOverlap)
        );
    }
}

#[test]
fn preserve_incoming_start_anchors_fade_start() {
    let out_clip = sample_clip("a", "t1", 0, 1500, 200, 200);
    let in_clip = sample_clip("b", "t1", 1000, 2600, 200, 200);
    let mut cfg = AutoCrossfadeSpecConfig::default_spec();
    cfg.policy = OverlapClipPolicy::PreserveIncomingStart;
    cfg.requested_duration_samples = 400;
    let res = resolve_pair_crossfade(&out_clip, &in_clip, &cfg);
    assert!(res.is_ok());
    if let Ok(r) = res {
        assert_eq!(r.fade_start_sample, 1000);
        assert_eq!(r.fade_end_sample, 1400);
        assert_eq!(r.clipped_outgoing_tail_samples, 100);
    }
}

#[test]
fn preserve_outgoing_end_anchors_fade_end() {
    let out_clip = sample_clip("a", "t1", 0, 1500, 200, 200);
    let in_clip = sample_clip("b", "t1", 1000, 2600, 200, 200);
    let mut cfg = AutoCrossfadeSpecConfig::default_spec();
    cfg.policy = OverlapClipPolicy::PreserveOutgoingEnd;
    cfg.requested_duration_samples = 400;
    let res = resolve_pair_crossfade(&out_clip, &in_clip, &cfg);
    assert!(res.is_ok());
    if let Ok(r) = res {
        assert_eq!(r.fade_start_sample, 1100);
        assert_eq!(r.fade_end_sample, 1500);
        assert_eq!(r.clipped_incoming_head_samples, 100);
    }
}

#[test]
fn locked_clip_overlap_returns_error() {
    let mut out_clip = sample_clip("a", "t1", 0, 1400, 100, 100);
    out_clip.locked = true;
    let in_clip = sample_clip("b", "t1", 1000, 2400, 100, 100);
    let cfg = AutoCrossfadeSpecConfig::default_spec();
    let res = resolve_pair_crossfade(&out_clip, &in_clip, &cfg);
    assert_eq!(
        res,
        Err(CrossfadeSpecError::LockedClipConflict {
            clip_id: "a".to_string()
        })
    );
}

#[test]
fn track_audit_sorts_clips_and_aggregates_counts() {
    let clips = vec![
        sample_clip("c", "trk", 2000, 3500, 300, 300),
        sample_clip("a", "trk", 0, 1200, 300, 300),
        sample_clip("b", "trk", 1000, 2300, 300, 300),
    ];
    let mut cfg = AutoCrossfadeSpecConfig::default_spec();
    cfg.curve = CrossfadeCurveKind::EqualPowerSCurve;
    cfg.policy = OverlapClipPolicy::ClampToAvailableOverlap;
    cfg.requested_duration_samples = 250;
    let report = audit_track_crossfades(&clips, &cfg);
    assert!(report.is_ok());
    if let Ok(rep) = report {
        assert_eq!(rep.results.len(), 2);
        assert_eq!(rep.total_fade_samples, 450);
        assert_eq!(
            rep.curve_counts
                .get(&CrossfadeCurveKind::EqualPowerSCurve)
                .copied(),
            Some(2)
        );
        assert_eq!(
            rep.reason_counts
                .get(&BoundaryClipReason::ClampedToOverlap)
                .copied(),
            Some(1)
        );
    }
}

#[test]
fn adjacent_clips_without_overlap_use_handles() {
    let out_clip = sample_clip("a", "t1", 0, 1000, 200, 120);
    let in_clip = sample_clip("b", "t1", 1000, 2000, 150, 200);
    let mut cfg = AutoCrossfadeSpecConfig::default_spec();
    cfg.requested_duration_samples = 200;
    let res = resolve_pair_crossfade(&out_clip, &in_clip, &cfg);
    assert!(res.is_ok());
    if let Ok(r) = res {
        assert_eq!(r.fade_start_sample, 900);
        assert_eq!(r.fade_end_sample, 1100);
        assert_eq!(r.effective_duration_samples, 200);
    }
}

#[test]
fn gap_between_clips_reports_no_overlap() {
    let out_clip = sample_clip("a", "t1", 0, 1000, 200, 200);
    let in_clip = sample_clip("b", "t1", 1400, 2400, 200, 200);
    let cfg = AutoCrossfadeSpecConfig::default_spec();
    let res = resolve_pair_crossfade(&out_clip, &in_clip, &cfg);
    assert!(res.is_ok());
    if let Ok(r) = res {
        assert_eq!(r.effective_duration_samples, 0);
        assert!(r.clip_reasons.contains(&BoundaryClipReason::NoOverlap));
    }
}

#[test]
fn invalid_inputs_return_chinese_errors() {
    let err = evaluate_crossfade_gain(CrossfadeCurveKind::EqualPower, 1.5);
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.to_string().contains("交叉淡变归一化位置"));
    }
    let bad_sr = format_duration_ms(480, 0);
    assert!(bad_sr.is_err());
    if let Err(e) = bad_sr {
        assert!(e.to_string().contains("采样率"));
    }
    let mut bad_cfg = AutoCrossfadeSpecConfig::default_spec();
    bad_cfg.asymmetry_bias = 1.5;
    let cfg_err = bad_cfg.validate();
    assert!(cfg_err.is_err());
    if let Err(e) = cfg_err {
        assert!(e.to_string().contains("非对称偏置"));
    }
}

#[test]
fn duration_ms_converts_accurately() {
    let ms = format_duration_ms(480, 48_000);
    assert!(ms.is_ok());
    if let Ok(v) = ms {
        assert!((v - 10.0).abs() < 1e-9);
    }
}
