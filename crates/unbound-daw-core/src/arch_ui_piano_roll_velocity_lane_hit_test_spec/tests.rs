use super::*;

fn sample_viewport() -> Viewport {
    let rect = match LaneRect::new(0.0, 0.0, 200.0, 126.0) {
        Ok(r) => r,
        Err(_) => LaneRect {
            x: 0.0,
            y: 0.0,
            width: 200.0,
            height: 126.0,
        },
    };
    match Viewport::new(0, 10.0, rect) {
        Ok(v) => v,
        Err(_) => Viewport {
            start_tick: 0,
            ticks_per_px: 10.0,
            rect,
        },
    }
}

fn make_stem(id: u64, tick: u64, velocity: u8) -> VelocityStem {
    VelocityStem {
        id,
        tick,
        velocity,
        channel: 0,
        pitch: 60,
        selected: false,
        muted: false,
    }
}

#[test]
fn coordinate_roundtrip_and_bounds() {
    let vp = sample_viewport();
    let x = vp.tick_to_x(500);
    assert_eq!(x, Ok(50.0));
    assert_eq!(vp.x_to_tick(50.0), Ok(500));
    assert_eq!(vp.x_to_tick(-20.0), Ok(0));

    assert_eq!(vp.velocity_to_y(127), Ok(0.0));
    assert_eq!(vp.velocity_to_y(1), Ok(126.0));
    assert_eq!(vp.y_to_velocity(0.0), Ok(127));
    assert_eq!(vp.y_to_velocity(126.0), Ok(1));
    assert_eq!(vp.y_to_velocity(-50.0), Ok(127));
    assert_eq!(vp.y_to_velocity(500.0), Ok(1));
    assert_eq!(
        vp.velocity_to_y(0),
        Err(VelocityLaneError::InvalidVelocityRange)
    );
    assert_eq!(
        vp.velocity_to_y(128),
        Err(VelocityLaneError::InvalidVelocityRange)
    );
}

#[test]
fn cap_zone_takes_priority_over_stalk() {
    let vp = sample_viewport();
    let mut idx = VelocityLaneIndex::new();
    assert!(idx.insert(make_stem(1, 500, 64)).is_ok());

    let cfg = HitTestConfig::default();
    let top_y = match vp.velocity_to_y(64) {
        Ok(y) => y,
        Err(_) => 0.0,
    };
    let cap_hit = idx.hit_test(vp, cfg, 50.0, top_y);
    assert!(matches!(
        cap_hit,
        Ok(Some(HitResult {
            stem_id: 1,
            zone: HitZone::Cap,
            ..
        }))
    ));

    let stalk_hit = idx.hit_test(vp, cfg, 52.0, top_y + 30.0);
    assert!(matches!(
        stalk_hit,
        Ok(Some(HitResult {
            stem_id: 1,
            zone: HitZone::Stalk,
            ..
        }))
    ));

    let miss = idx.hit_test(vp, cfg, 100.0, 60.0);
    assert_eq!(miss, Ok(None));
}

#[test]
fn overlap_policies_resolve_ties_deterministically() {
    let vp = sample_viewport();
    let mut idx = VelocityLaneIndex::new();
    assert!(idx.insert(make_stem(1, 500, 40)).is_ok());
    assert!(idx.insert(make_stem(2, 500, 100)).is_ok());
    assert!(idx.set_selected(1, true).is_ok());

    let top_40 = match vp.velocity_to_y(40) {
        Ok(y) => y,
        Err(_) => 86.0,
    };
    let py = top_40 + 15.0;

    let mut cfg = HitTestConfig::default();
    cfg.overlap_policy = OverlapPolicy::SelectedFirst;
    let res = idx.hit_test(vp, cfg, 50.0, py);
    assert!(matches!(res, Ok(Some(HitResult { stem_id: 1, .. }))));

    cfg.overlap_policy = OverlapPolicy::HigherVelocityFirst;
    let res = idx.hit_test(vp, cfg, 50.0, py);
    assert!(matches!(res, Ok(Some(HitResult { stem_id: 2, .. }))));

    cfg.overlap_policy = OverlapPolicy::LowerVelocityFirst;
    let res = idx.hit_test(vp, cfg, 50.0, py);
    assert!(matches!(res, Ok(Some(HitResult { stem_id: 1, .. }))));

    cfg.overlap_policy = OverlapPolicy::HigherIdFirst;
    let res = idx.hit_test(vp, cfg, 50.0, py);
    assert!(matches!(res, Ok(Some(HitResult { stem_id: 2, .. }))));
}

#[test]
fn muted_and_channel_filters_work() {
    let vp = sample_viewport();
    let mut idx = VelocityLaneIndex::new();
    let mut s1 = make_stem(1, 400, 90);
    s1.muted = true;
    s1.channel = 2;
    let mut s2 = make_stem(2, 400, 90);
    s2.channel = 3;
    assert!(idx.insert(s1).is_ok());
    assert!(idx.insert(s2).is_ok());

    let top_y = match vp.velocity_to_y(90) {
        Ok(y) => y,
        Err(_) => 36.0,
    };

    let mut cfg = HitTestConfig::default();
    cfg.filter_channel = Some(2);
    cfg.ignore_muted = true;
    assert_eq!(idx.hit_test(vp, cfg, 40.0, top_y), Ok(None));

    cfg.ignore_muted = false;
    assert!(matches!(
        idx.hit_test(vp, cfg, 40.0, top_y),
        Ok(Some(HitResult { stem_id: 1, .. }))
    ));
}

#[test]
fn marquee_select_hits_intersecting_stems() {
    let vp = sample_viewport();
    let mut idx = VelocityLaneIndex::new();
    assert!(idx.insert(make_stem(1, 200, 100)).is_ok());
    assert!(idx.insert(make_stem(2, 600, 40)).is_ok());
    let mut muted = make_stem(3, 500, 120);
    muted.muted = true;
    assert!(idx.insert(muted).is_ok());

    let hits = idx.marquee_select(vp, 70.0, 95.0, 10.0, 20.0, true);
    let mut target_set = BTreeSet::new();
    target_set.insert(1);
    target_set.insert(2);
    assert_eq!(hits, Ok(target_set));
}

#[test]
fn ramp_curves_and_error_checks() {
    assert_eq!(evaluate_curve(RampCurve::Linear, 0.5), Ok(0.5));
    assert_eq!(
        evaluate_curve(RampCurve::Exponential { tension: 0.0 }, 0.25),
        Ok(0.25)
    );
    let exp_pos = evaluate_curve(RampCurve::Exponential { tension: 0.5 }, 0.5);
    assert!(matches!(exp_pos, Ok(v) if v < 0.5));
    let scurve_mid = evaluate_curve(RampCurve::SCurve { sharpness: 3.0 }, 0.5);
    assert!(matches!(scurve_mid, Ok(v) if (v - 0.5).abs() < 1e-9));
    assert_eq!(
        evaluate_curve(RampCurve::Stepped { levels: 5 }, 0.49),
        Ok(0.25)
    );
    assert_eq!(
        evaluate_curve(RampCurve::Stepped { levels: 1 }, 0.5),
        Err(VelocityLaneError::InvalidCurveParameter)
    );
    assert_eq!(
        evaluate_curve(RampCurve::Exponential { tension: 2.0 }, 0.5),
        Err(VelocityLaneError::InvalidCurveParameter)
    );
    assert_eq!(
        evaluate_curve(RampCurve::Linear, f64::NAN),
        Err(VelocityLaneError::NonFiniteInput)
    );
}

#[test]
fn linear_ramp_apply_and_snapshot_restore() {
    let mut idx = VelocityLaneIndex::new();
    assert!(idx.insert(make_stem(1, 0, 20)).is_ok());
    assert!(idx.insert(make_stem(2, 500, 20)).is_ok());
    assert!(idx.insert(make_stem(3, 1000, 20)).is_ok());
    assert!(idx.insert(make_stem(4, 1500, 20)).is_ok());

    let snap = capture_snapshot(&idx);
    let spec = RampSpec {
        start_tick: 0,
        end_tick: 1000,
        start_velocity: 20,
        end_velocity: 100,
        curve: RampCurve::Linear,
        blend_mode: RampBlendMode::Replace,
        only_selected: false,
        ignore_muted: true,
    };

    let plan = apply_ramp(&mut idx, spec);
    assert!(plan.is_ok());
    assert_eq!(idx.get(1).map(|s| s.velocity), Some(20));
    assert_eq!(idx.get(2).map(|s| s.velocity), Some(60));
    assert_eq!(idx.get(3).map(|s| s.velocity), Some(100));
    assert_eq!(idx.get(4).map(|s| s.velocity), Some(20));

    assert_eq!(restore_snapshot(&mut idx, &snap), Ok(4));
    assert_eq!(idx.get(2).map(|s| s.velocity), Some(20));
    assert_eq!(idx.get(3).map(|s| s.velocity), Some(20));
}

#[test]
fn ramp_scale_and_offset_modes_and_atomicity() {
    let mut idx = VelocityLaneIndex::new();
    assert!(idx.insert(make_stem(1, 0, 100)).is_ok());
    assert!(idx.insert(make_stem(2, 1000, 100)).is_ok());

    let offset_spec = RampSpec {
        start_tick: 0,
        end_tick: 1000,
        start_velocity: 50,
        end_velocity: 90,
        curve: RampCurve::Linear,
        blend_mode: RampBlendMode::RelativeOffset,
        only_selected: false,
        ignore_muted: true,
    };
    assert!(apply_ramp(&mut idx, offset_spec).is_ok());
    assert_eq!(idx.get(1).map(|s| s.velocity), Some(100));
    assert_eq!(idx.get(2).map(|s| s.velocity), Some(127));

    let bad_spec = RampSpec {
        start_tick: 2000,
        end_tick: 1000,
        start_velocity: 50,
        end_velocity: 90,
        curve: RampCurve::Linear,
        blend_mode: RampBlendMode::Replace,
        only_selected: false,
        ignore_muted: true,
    };
    assert_eq!(
        apply_ramp(&mut idx, bad_spec),
        Err(VelocityLaneError::InvalidTickRange)
    );
    assert_eq!(idx.get(1).map(|s| s.velocity), Some(100));
    assert_eq!(idx.get(2).map(|s| s.velocity), Some(127));

    let scale_spec = RampSpec {
        start_tick: 0,
        end_tick: 1000,
        start_velocity: 127,
        end_velocity: 64,
        curve: RampCurve::Linear,
        blend_mode: RampBlendMode::Scale,
        only_selected: false,
        ignore_muted: true,
    };
    let scaled = apply_ramp(&mut idx, scale_spec);
    assert!(scaled.is_ok());
    assert_eq!(idx.get(1).map(|s| s.velocity), Some(100));
    assert_eq!(idx.get(2).map(|s| s.velocity), Some(64));
}

#[test]
fn validation_and_error_messages_are_chinese() {
    assert_eq!(
        VelocityStem::new(1, 0, 0, 0, 60),
        Err(VelocityLaneError::InvalidVelocityRange)
    );
    assert!(VelocityStem::new(1, 0, 64, 16, 60).is_err());
    assert!(VelocityStem::new(1, 0, 64, 0, 128).is_err());
    let msg = VelocityLaneError::InvalidVelocityRange.to_string();
    assert!(msg.contains("力度"));
    assert!(!spec_summary_rules().is_empty());
}
