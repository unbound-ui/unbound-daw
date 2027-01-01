use super::*;

#[test]
fn adaptive_grid_selects_finer_division_when_zoomed_in() {
    let zoomed_out = AdaptiveGridConfig {
        px_per_beat: 8.0,
        min_spacing_px: 12.0,
        ..AdaptiveGridConfig::default()
    };
    let zoomed_in = AdaptiveGridConfig {
        px_per_beat: 128.0,
        min_spacing_px: 12.0,
        ..AdaptiveGridConfig::default()
    };
    let plan_out = plan_adaptive_grid(&zoomed_out);
    let plan_in = plan_adaptive_grid(&zoomed_in);
    assert!(plan_out.is_ok());
    assert!(plan_in.is_ok());
    if let (Ok(out), Ok(inn)) = (plan_out, plan_in) {
        assert_eq!(out.division, SnapDivision::Half);
        assert_eq!(out.step_ticks, 1920);
        assert_eq!(inn.division, SnapDivision::ThirtySecond);
        assert_eq!(inn.step_ticks, 120);
        assert!(!out.is_manual_override);
        assert_ne!(out.digest_hex, inn.digest_hex);
    }
}

#[test]
fn adaptive_grid_falls_back_to_bar_when_extremely_zoomed_out() {
    let cfg = AdaptiveGridConfig {
        px_per_beat: 2.0,
        min_spacing_px: 64.0,
        beats_per_bar: 4,
        ..AdaptiveGridConfig::default()
    };
    let res = plan_adaptive_grid(&cfg);
    assert!(res.is_ok());
    if let Ok(plan) = res {
        assert_eq!(plan.division, SnapDivision::Bar);
        assert_eq!(plan.step_ticks, 3840);
        assert_eq!(plan.spacing_px, 8.0);
    }
}

#[test]
fn manual_override_and_mode_switch_triplet_and_dotted() {
    let cfg = AdaptiveGridConfig {
        manual_override: Some(SnapDivision::Quarter),
        ..AdaptiveGridConfig::default()
    };
    let straight = plan_adaptive_grid(&cfg);
    let triplet = switch_grid_mode(&cfg, GridSubdivisionMode::Triplet);
    let dotted = switch_grid_mode(&cfg, GridSubdivisionMode::Dotted);
    assert!(straight.is_ok());
    assert!(triplet.is_ok());
    assert!(dotted.is_ok());
    if let (Ok(s), Ok(t), Ok(d)) = (straight, triplet, dotted) {
        assert_eq!(s.step_ticks, 960);
        assert_eq!(t.step_ticks, 640);
        assert_eq!(d.step_ticks, 1440);
        assert!(t.is_manual_override);
        assert_eq!(t.mode, GridSubdivisionMode::Triplet);
        assert_eq!(d.mode, GridSubdivisionMode::Dotted);
    }
}

#[test]
fn non_divisible_ppq_returns_chinese_error() {
    let cfg = AdaptiveGridConfig {
        ppq: 100,
        mode: GridSubdivisionMode::Triplet,
        manual_override: Some(SnapDivision::Quarter),
        ..AdaptiveGridConfig::default()
    };
    let err = plan_adaptive_grid(&cfg);
    assert!(err.is_err());
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("无法整除"));
        assert!(msg.contains("三连音"));
    }
}

#[test]
fn magnet_priority_prefers_playhead_over_closer_grid_line() {
    let grid_cfg = AdaptiveGridConfig {
        px_per_beat: 96.0,
        manual_override: Some(SnapDivision::Quarter),
        ..AdaptiveGridConfig::default()
    };
    let plan = plan_adaptive_grid(&grid_cfg);
    assert!(plan.is_ok());
    if let Ok(grid_plan) = plan {
        let candidates = vec![
            SnapCandidate {
                id: "marker-1".to_string(),
                tick: 990,
                kind: SnapTargetKind::Marker,
                priority_bias: 0,
            },
            SnapCandidate {
                id: "playhead".to_string(),
                tick: 1010,
                kind: SnapTargetKind::Playhead,
                priority_bias: 0,
            },
        ];
        let policy = MagnetPolicy {
            radius_px: 8.0,
            px_per_beat: 96.0,
            allow_grid_fallback: true,
            ..MagnetPolicy::default()
        };
        let res = resolve_magnet_snap(965, 0, &grid_plan, &candidates, &policy);
        assert!(res.is_ok());
        if let Ok(outcome) = res {
            assert!(outcome.snapped);
            assert_eq!(outcome.anchor_tick, 1010);
            assert_eq!(outcome.matched_kind, Some(SnapTargetKind::Playhead));
            assert_eq!(outcome.matched_id.as_deref(), Some("playhead"));
            assert_eq!(outcome.delta_ticks, 45);
        }
    }
}

#[test]
fn magnet_custom_priority_override_and_bias_work() {
    let grid_cfg = AdaptiveGridConfig {
        px_per_beat: 96.0,
        manual_override: Some(SnapDivision::Quarter),
        ..AdaptiveGridConfig::default()
    };
    let plan = plan_adaptive_grid(&grid_cfg);
    assert!(plan.is_ok());
    if let Ok(grid_plan) = plan {
        let mut overrides = BTreeMap::new();
        overrides.insert(SnapTargetKind::Transient, 5);
        let policy = MagnetPolicy {
            radius_px: 8.0,
            px_per_beat: 96.0,
            allow_grid_fallback: false,
            priority_overrides: overrides,
            ..MagnetPolicy::default()
        };
        let candidates = vec![
            SnapCandidate {
                id: "playhead".to_string(),
                tick: 960,
                kind: SnapTargetKind::Playhead,
                priority_bias: 0,
            },
            SnapCandidate {
                id: "tr-a".to_string(),
                tick: 980,
                kind: SnapTargetKind::Transient,
                priority_bias: 0,
            },
        ];
        let res = resolve_magnet_snap(970, 0, &grid_plan, &candidates, &policy);
        assert!(res.is_ok());
        if let Ok(outcome) = res {
            assert!(outcome.snapped);
            assert_eq!(outcome.matched_kind, Some(SnapTargetKind::Transient));
            assert_eq!(outcome.matched_id.as_deref(), Some("tr-a"));
        }
    }
}

#[test]
fn magnet_outside_radius_does_not_snap() {
    let grid_cfg = AdaptiveGridConfig {
        px_per_beat: 96.0,
        manual_override: Some(SnapDivision::Quarter),
        ..AdaptiveGridConfig::default()
    };
    let plan = plan_adaptive_grid(&grid_cfg);
    assert!(plan.is_ok());
    if let Ok(grid_plan) = plan {
        let policy = MagnetPolicy {
            radius_px: 4.0,
            px_per_beat: 96.0,
            allow_grid_fallback: true,
            ..MagnetPolicy::default()
        };
        let res = resolve_magnet_snap(480, 0, &grid_plan, &[], &policy);
        assert!(res.is_ok());
        if let Ok(outcome) = res {
            assert!(!outcome.snapped);
            assert_eq!(outcome.anchor_tick, 480);
            assert_eq!(outcome.applied_tick, 480);
            assert_eq!(outcome.matched_kind, None);
        }
    }
}

#[test]
fn relative_offset_mode_preserves_phase_and_grab_offset() {
    let grid_cfg = AdaptiveGridConfig {
        px_per_beat: 96.0,
        manual_override: Some(SnapDivision::Quarter),
        ..AdaptiveGridConfig::default()
    };
    let plan = plan_adaptive_grid(&grid_cfg);
    assert!(plan.is_ok());
    if let Ok(grid_plan) = plan {
        let policy = MagnetPolicy {
            radius_px: 8.0,
            px_per_beat: 96.0,
            allow_grid_fallback: true,
            relative_offset_mode: true,
            ..MagnetPolicy::default()
        };
        let res = resolve_magnet_snap(1090, 120, &grid_plan, &[], &policy);
        assert!(res.is_ok());
        if let Ok(outcome) = res {
            assert!(outcome.snapped);
            assert_eq!(outcome.anchor_tick, 1080);
            assert_eq!(outcome.preserved_offset_ticks, 120);
            assert_eq!(outcome.applied_tick, 960);
            assert_eq!(outcome.matched_kind, Some(SnapTargetKind::GridLine));
        }
    }
}

#[test]
fn relative_offset_underflow_reports_chinese_error() {
    let grid_cfg = AdaptiveGridConfig {
        px_per_beat: 96.0,
        manual_override: Some(SnapDivision::Quarter),
        ..AdaptiveGridConfig::default()
    };
    let plan = plan_adaptive_grid(&grid_cfg);
    assert!(plan.is_ok());
    if let Ok(grid_plan) = plan {
        let policy = MagnetPolicy {
            radius_px: 8.0,
            px_per_beat: 96.0,
            relative_offset_mode: true,
            ..MagnetPolicy::default()
        };
        let err = resolve_magnet_snap(50, 200, &grid_plan, &[], &policy);
        assert!(err.is_err());
        if let Err(e) = err {
            assert!(e.message_zh().contains("下溢"));
        }
    }
}

#[test]
fn disabled_magnet_skips_snapping_and_keeps_deterministic_digest() {
    let grid_cfg = AdaptiveGridConfig::default();
    let plan = plan_adaptive_grid(&grid_cfg);
    assert!(plan.is_ok());
    if let Ok(grid_plan) = plan {
        let policy = MagnetPolicy {
            enabled: false,
            relative_offset_mode: true,
            ..MagnetPolicy::default()
        };
        let first = resolve_magnet_snap(1200, 100, &grid_plan, &[], &policy);
        let second = resolve_magnet_snap(1200, 100, &grid_plan, &[], &policy);
        assert!(first.is_ok());
        assert!(second.is_ok());
        if let (Ok(a), Ok(b)) = (first, second) {
            assert!(!a.snapped);
            assert_eq!(a.applied_tick, 1100);
            assert_eq!(a.digest_hex, b.digest_hex);
            let batch_a = batch_outcomes_digest(&[a.clone()]);
            let batch_b = batch_outcomes_digest(&[b]);
            assert_eq!(batch_a, batch_b);
            assert_eq!(batch_a.len(), 16);
        }
    }
}

#[test]
fn validation_rejects_invalid_inputs_with_chinese_messages() {
    let bad_ppq = plan_adaptive_grid(&AdaptiveGridConfig {
        ppq: 0,
        ..AdaptiveGridConfig::default()
    });
    assert!(bad_ppq.is_err());

    let bad_beats = plan_adaptive_grid(&AdaptiveGridConfig {
        beats_per_bar: 0,
        ..AdaptiveGridConfig::default()
    });
    assert!(bad_beats.is_err());

    let bad_zoom = plan_adaptive_grid(&AdaptiveGridConfig {
        px_per_beat: f64::NAN,
        ..AdaptiveGridConfig::default()
    });
    assert!(bad_zoom.is_err());

    let bad_spacing = plan_adaptive_grid(&AdaptiveGridConfig {
        min_spacing_px: 0.0,
        ..AdaptiveGridConfig::default()
    });
    assert!(bad_spacing.is_err());

    let plan = plan_adaptive_grid(&AdaptiveGridConfig::default());
    assert!(plan.is_ok());
    if let Ok(grid_plan) = plan {
        let bad_radius = resolve_magnet_snap(
            0,
            0,
            &grid_plan,
            &[],
            &MagnetPolicy {
                radius_px: 999.0,
                ..MagnetPolicy::default()
            },
        );
        assert!(bad_radius.is_err());

        let empty_id = resolve_magnet_snap(
            0,
            0,
            &grid_plan,
            &[SnapCandidate {
                id: "   ".to_string(),
                tick: 10,
                kind: SnapTargetKind::Marker,
                priority_bias: 0,
            }],
            &MagnetPolicy::default(),
        );
        assert!(empty_id.is_err());

        let many: Vec<SnapCandidate> = (0..=MAX_CANDIDATES)
            .map(|idx| SnapCandidate {
                id: format!("c-{idx}"),
                tick: idx as u64 * 10,
                kind: SnapTargetKind::Marker,
                priority_bias: 0,
            })
            .collect();
        let too_many = resolve_magnet_snap(0, 0, &grid_plan, &many, &MagnetPolicy::default());
        assert!(too_many.is_err());
    }
}
