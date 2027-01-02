use super::*;

#[test]
fn nested_vca_union_sampling_and_db_sum() {
    let root_lane = AutomationLane::from_points(vec![
        AutomationPoint::new(0, 0.0, CoalesceCurveKind::Linear)
            .ok()
            .unwrap_or(AutomationPoint {
                tick: 0,
                db: 0.0,
                curve: CoalesceCurveKind::Linear,
            }),
        AutomationPoint::new(100, -6.0, CoalesceCurveKind::Linear)
            .ok()
            .unwrap_or(AutomationPoint {
                tick: 100,
                db: -6.0,
                curve: CoalesceCurveKind::Linear,
            }),
    ])
    .ok()
    .unwrap_or_else(AutomationLane::unity);

    let sub_lane = AutomationLane::from_points(vec![
        AutomationPoint::new(0, 2.0, CoalesceCurveKind::Linear)
            .ok()
            .unwrap_or(AutomationPoint {
                tick: 0,
                db: 2.0,
                curve: CoalesceCurveKind::Linear,
            }),
        AutomationPoint::new(50, 4.0, CoalesceCurveKind::Linear)
            .ok()
            .unwrap_or(AutomationPoint {
                tick: 50,
                db: 4.0,
                curve: CoalesceCurveKind::Linear,
            }),
    ])
    .ok()
    .unwrap_or_else(AutomationLane::unity);

    let track_lane = AutomationLane::from_points(vec![
        AutomationPoint::new(0, -1.0, CoalesceCurveKind::Linear)
            .ok()
            .unwrap_or(AutomationPoint {
                tick: 0,
                db: -1.0,
                curve: CoalesceCurveKind::Linear,
            }),
        AutomationPoint::new(200, 1.0, CoalesceCurveKind::Linear)
            .ok()
            .unwrap_or(AutomationPoint {
                tick: 200,
                db: 1.0,
                curve: CoalesceCurveKind::Linear,
            }),
    ])
    .ok()
    .unwrap_or_else(AutomationLane::unity);

    let vcas = vec![
        VcaNode {
            id: "vca_root".to_string(),
            parent_vca_id: None,
            static_db: -2.0,
            lane: root_lane,
            mute: MuteLane::unmuted(),
        },
        VcaNode {
            id: "vca_sub".to_string(),
            parent_vca_id: Some("vca_root".to_string()),
            static_db: 1.0,
            lane: sub_lane,
            mute: MuteLane::unmuted(),
        },
    ];
    let tracks = vec![SlaveTrack {
        id: "trk_lead".to_string(),
        parent_vca_id: Some("vca_sub".to_string()),
        static_db: 0.5,
        lane: track_lane,
        mute: MuteLane::unmuted(),
    }];

    let plan = coalesce_vca_automation(&vcas, &tracks, default_residual_tolerance_db());
    assert!(plan.is_ok());
    let Ok(plan) = plan else {
        return;
    };

    assert!(plan.summary.all_passed);
    assert_eq!(plan.summary.total_vcas_reset, 2);
    assert_eq!(plan.summary.total_tracks, 1);

    for vca in plan.vcas.values() {
        assert!((vca.static_db - 0.0).abs() < 1e-12);
        assert!(vca.lane.is_unity());
        assert!(!vca.mute.static_muted);
    }

    let Some(trk) = plan.tracks.get("trk_lead") else {
        assert!(false);
        return;
    };
    assert!(trk.parent_vca_id.is_none());
    let s0 = trk.lane.sample_db(0);
    let s50 = trk.lane.sample_db(50);
    let s100 = trk.lane.sample_db(100);
    let s200 = trk.lane.sample_db(200);
    assert!((s0 - 0.5).abs() < 1e-9);
    assert!((s50 - 0.0).abs() < 1e-9);
    assert!((s100 - (-2.5)).abs() < 1e-9);
    assert!((s200 - (-1.5)).abs() < 1e-9);

    let verify = verify_unbound_residuals(&plan, &vcas, &tracks, default_residual_tolerance_db());
    assert!(verify.is_ok());
    if let Ok(summary) = verify {
        assert!(summary.all_passed);
        assert!(summary.max_abs_residual_db <= default_residual_tolerance_db());
    }
    let text = format_audit_report(&plan);
    assert!(text.contains("通过"));
}

#[test]
fn ceiling_clamp_and_neginf_audit() {
    let vca_lane = AutomationLane::from_points(vec![
        AutomationPoint {
            tick: 0,
            db: 10.0,
            curve: CoalesceCurveKind::Step,
        },
        AutomationPoint {
            tick: 100,
            db: f64::NEG_INFINITY,
            curve: CoalesceCurveKind::Step,
        },
    ])
    .ok()
    .unwrap_or_else(AutomationLane::unity);

    let vcas = vec![VcaNode {
        id: "vca_bus".to_string(),
        parent_vca_id: None,
        static_db: 0.0,
        lane: vca_lane,
        mute: MuteLane::unmuted(),
    }];
    let tracks = vec![SlaveTrack {
        id: "trk_hot".to_string(),
        parent_vca_id: Some("vca_bus".to_string()),
        static_db: 8.0,
        lane: AutomationLane::unity(),
        mute: MuteLane::unmuted(),
    }];

    let plan = coalesce_vca_automation(&vcas, &tracks, default_residual_tolerance_db());
    assert!(plan.is_ok());
    let Ok(plan) = plan else {
        return;
    };

    assert!(!plan.summary.all_passed);
    assert_eq!(plan.summary.total_clamped_upper, 1);
    assert_eq!(plan.summary.total_clamped_neginf, 1);
    assert!((plan.summary.max_abs_residual_db - 6.0).abs() < 1e-9);

    let Some(report) = plan.track_reports.get("trk_hot") else {
        assert!(false);
        return;
    };
    assert!(!report.passed);
    assert_eq!(report.residuals[0].clamp, Some(ClampKind::UpperCeiling));
    assert!((report.residuals[0].coalesced_db - fader_ceiling_db()).abs() < 1e-9);
    assert_eq!(report.residuals[1].clamp, Some(ClampKind::NegInfFloor));
    assert!(is_effective_neg_inf(report.residuals[1].coalesced_db));
    assert!(format_audit_report(&plan).contains("存在残差"));
}

#[test]
fn mute_state_merge_across_nested_chain() {
    let vca_mute = MuteLane::new(
        false,
        vec![MuteSegment {
            start_tick: 10,
            end_tick: 40,
        }],
    )
    .ok()
    .unwrap_or_else(MuteLane::unmuted);
    let track_mute = MuteLane::new(
        false,
        vec![MuteSegment {
            start_tick: 30,
            end_tick: 60,
        }],
    )
    .ok()
    .unwrap_or_else(MuteLane::unmuted);

    let vcas = vec![VcaNode {
        id: "vca_m".to_string(),
        parent_vca_id: None,
        static_db: 0.0,
        lane: AutomationLane::unity(),
        mute: vca_mute,
    }];
    let tracks = vec![SlaveTrack {
        id: "trk_m".to_string(),
        parent_vca_id: Some("vca_m".to_string()),
        static_db: 0.0,
        lane: AutomationLane::unity(),
        mute: track_mute,
    }];

    let plan = coalesce_vca_automation(&vcas, &tracks, default_residual_tolerance_db());
    assert!(plan.is_ok());
    let Ok(plan) = plan else {
        return;
    };
    assert_eq!(plan.summary.total_mute_mismatches, 0);
    let Some(trk) = plan.tracks.get("trk_m") else {
        assert!(false);
        return;
    };
    assert_eq!(trk.mute.segments.len(), 1);
    assert_eq!(trk.mute.segments[0].start_tick, 10);
    assert_eq!(trk.mute.segments[0].end_tick, 60);
    assert!(trk.mute.is_muted_at(20));
    assert!(!trk.mute.is_muted_at(60));
}

#[test]
fn rejects_cycle_and_missing_parent() {
    let cyclic = vec![
        VcaNode {
            id: "a".to_string(),
            parent_vca_id: Some("b".to_string()),
            static_db: 0.0,
            lane: AutomationLane::unity(),
            mute: MuteLane::unmuted(),
        },
        VcaNode {
            id: "b".to_string(),
            parent_vca_id: Some("a".to_string()),
            static_db: 0.0,
            lane: AutomationLane::unity(),
            mute: MuteLane::unmuted(),
        },
    ];
    let err = coalesce_vca_automation(&cyclic, &[], default_residual_tolerance_db());
    assert!(matches!(err, Err(CoalesceError::VcaCycleDetected { .. })));

    let orphan_track = vec![SlaveTrack {
        id: "t1".to_string(),
        parent_vca_id: Some("missing".to_string()),
        static_db: 0.0,
        lane: AutomationLane::unity(),
        mute: MuteLane::unmuted(),
    }];
    let err2 = coalesce_vca_automation(&[], &orphan_track, default_residual_tolerance_db());
    assert!(matches!(err2, Err(CoalesceError::MissingParentVca { .. })));
}
