use super::*;

fn sample_anchors() -> Vec<WarpAnchor> {
    vec![
        WarpAnchor {
            id: 1,
            tick: 0,
            frame: 0,
            kind: WarpAnchorKind::Downbeat,
            locked: false,
            label: "小节起点".to_string(),
        },
        WarpAnchor {
            id: 2,
            tick: 3_840,
            frame: 96_000,
            kind: WarpAnchorKind::Transient,
            locked: false,
            label: "第二小节瞬态".to_string(),
        },
        WarpAnchor {
            id: 3,
            tick: 7_680,
            frame: 192_000,
            kind: WarpAnchorKind::MarkerLocked,
            locked: true,
            label: "结构标记".to_string(),
        },
    ]
}

#[test]
fn test_division_ticks_and_labels() {
    assert_eq!(BeatGridDivision::Whole.ticks_per_step(960), Ok(3_840));
    assert_eq!(BeatGridDivision::Quarter.ticks_per_step(960), Ok(960));
    assert_eq!(BeatGridDivision::Sixteenth.ticks_per_step(960), Ok(240));
    assert_eq!(BeatGridDivision::TripletEighth.ticks_per_step(960), Ok(320));
    assert_eq!(BeatGridDivision::DottedEighth.ticks_per_step(960), Ok(720));
    assert_eq!(
        BeatGridDivision::CustomTicks(150).ticks_per_step(960),
        Ok(150)
    );
    assert_eq!(
        BeatGridDivision::CustomTicks(0).ticks_per_step(960),
        Err(WarpSpecError::InvalidDivisionTicks(0))
    );
    assert_eq!(BeatGridDivision::Quarter.label_zh(), "四分音符");
}

#[test]
fn test_tick_frame_roundtrip_and_f64_conversion() {
    let frames = ticks_to_frames_at_tempo(960, 960, 48_000, 120_000);
    assert_eq!(frames, Ok(24_000));
    assert_eq!(
        frames_to_ticks_at_tempo(24_000, 960, 48_000, 120_000),
        Ok(960)
    );
    let beats = ticks_to_beats_f64(1_440, 960);
    assert!(beats.is_ok());
    if let Ok(v) = beats {
        assert!((v - 1.5).abs() < 1e-9);
    }
    assert_eq!(beats_to_ticks_f64(2.5, 960), Ok(2_400));
    assert_eq!(
        beats_to_ticks_f64(f64::NAN, 960),
        Err(WarpSpecError::NonFiniteValue)
    );
    assert_eq!(
        ticks_to_frames_at_tempo(100, 0, 48_000, 120_000),
        Err(WarpSpecError::InvalidPpq(0))
    );
}

#[test]
fn test_snap_modes_and_elastic_radius() {
    let mut cfg = BeatGridConfig::default();
    let policy = ElasticWarpPolicy::default();

    cfg.snap_mode = GridSnapMode::Off;
    let off = snap_tick(250, 30, &cfg, &policy);
    assert!(off.is_ok());
    if let Ok(res) = off {
        assert!(!res.engaged);
        assert_eq!(res.snapped_tick, 250);
        assert!(res.candidate.is_none());
    }

    cfg.snap_mode = GridSnapMode::Absolute;
    let abs_res = snap_tick(250, 30, &cfg, &policy);
    assert!(abs_res.is_ok());
    if let Ok(res) = abs_res {
        assert!(res.engaged);
        assert_eq!(res.snapped_tick, 242);
        assert_eq!(res.delta_ticks, -8);
    }

    cfg.snap_mode = GridSnapMode::RelativeOffset;
    let rel_res = snap_tick(280, 30, &cfg, &policy);
    assert!(rel_res.is_ok());
    if let Ok(res) = rel_res {
        assert!(res.engaged);
        assert_eq!(res.snapped_tick, 272);
    }

    cfg.snap_mode = GridSnapMode::ElasticMagnetic;
    let near = snap_tick(255, 0, &cfg, &policy);
    assert!(near.is_ok());
    if let Ok(res) = near {
        assert!(res.engaged);
        assert!(res.snapped_tick < 255);
    }
    let cfg_half = BeatGridConfig {
        division: BeatGridDivision::Half,
        snap_mode: GridSnapMode::ElasticMagnetic,
        ..BeatGridConfig::default()
    };
    let far = snap_tick(500, 0, &cfg_half, &policy);
    assert!(far.is_ok());
    if let Ok(res) = far {
        assert!(!res.engaged);
        assert_eq!(res.snapped_tick, 500);
    }
}

#[test]
fn test_warp_plan_build_and_interpolation() {
    let cfg = BeatGridConfig::default();
    let policy = ElasticWarpPolicy::default();
    let plan = build_warp_plan(&cfg, &policy, &sample_anchors());
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        assert_eq!(p.segments.len(), 2);
        assert_eq!(p.segments[0].derived_tempo_milli_bpm, 120_000);
        assert_eq!(p.segments[0].stretch_ratio_bps, 10_000);
        assert_eq!(p.kind_counts.get("瞬态锚点"), Some(&1));
        assert_eq!(p.kind_counts.get("标记锁定锚点"), Some(&1));
        assert_eq!(map_tick_to_frame(&p, 1_920), Ok(48_000));
        assert_eq!(map_frame_to_tick(&p, 48_000), Ok(1_920));
        assert_eq!(
            map_tick_to_frame(&p, 9_000),
            Err(WarpSpecError::PositionOutOfRange)
        );
        let p2 = build_warp_plan(&cfg, &policy, &sample_anchors());
        if let Ok(other) = p2 {
            assert_eq!(p.digest_hex, other.digest_hex);
        }
    }
}

#[test]
fn test_anchor_mutations_and_lock_protection() {
    let cfg = BeatGridConfig::default();
    let policy = ElasticWarpPolicy::default();
    let plan = build_warp_plan(&cfg, &policy, &sample_anchors());
    assert!(plan.is_ok());
    if let Ok(p) = plan {
        let inserted = insert_warp_anchor(
            &p,
            WarpAnchor {
                id: 4,
                tick: 1_920,
                frame: 50_000,
                kind: WarpAnchorKind::UserPinned,
                locked: false,
                label: "中间钉选".to_string(),
            },
        );
        assert!(inserted.is_ok());
        if let Ok(p_ins) = inserted {
            assert_eq!(p_ins.anchors.len(), 4);
            assert_ne!(p_ins.digest_hex, p.digest_hex);
            let moved = move_warp_anchor(&p_ins, 4, 1_920, 48_000);
            assert!(moved.is_ok());
            let removed = remove_warp_anchor(&p_ins, 4);
            assert!(removed.is_ok());
        }

        assert_eq!(
            move_warp_anchor(&p, 3, 7_800, 195_000),
            Err(WarpSpecError::LockedAnchorMutation(3))
        );
        assert_eq!(
            remove_warp_anchor(&p, 3),
            Err(WarpSpecError::LockedAnchorMutation(3))
        );
        assert_eq!(
            set_anchor_pinned(&p, 3, false),
            Err(WarpSpecError::LockedAnchorMutation(3))
        );
        let pinned = set_anchor_pinned(&p, 2, true);
        assert!(pinned.is_ok());
        if let Ok(p_pin) = pinned {
            assert_eq!(
                remove_warp_anchor(&p_pin, 2),
                Err(WarpSpecError::LockedAnchorMutation(2))
            );
        }
    }
}

#[test]
fn test_validation_errors_and_chinese_messages() {
    let cfg = BeatGridConfig::default();
    let policy = ElasticWarpPolicy::default();
    let err = validate_anchors(&sample_anchors()[..1], &cfg, &policy);
    assert_eq!(err, Err(WarpSpecError::InsufficientAnchors(1)));
    if let Err(e) = err {
        assert!(e.to_string().contains("锚点数量不足"));
    }

    let mut bad_ratio = sample_anchors();
    bad_ratio[1].frame = 10_000;
    let ratio_err = validate_anchors(&bad_ratio, &cfg, &policy);
    assert!(matches!(
        ratio_err,
        Err(WarpSpecError::StretchRatioOutOfBounds { .. })
    ));

    let bad_policy = ElasticWarpPolicy {
        min_stretch_ratio_bps: 12_000,
        max_stretch_ratio_bps: 8_000,
        ..ElasticWarpPolicy::default()
    };
    assert!(matches!(
        validate_warp_policy(&bad_policy),
        Err(WarpSpecError::InvalidStretchBounds { .. })
    ));
}
