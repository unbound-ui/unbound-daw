use super::*;

fn sample_lane(lane_id: &str, pts: Vec<(u64, f64, BreakpointCurveKind)>) -> AutomationLane {
    AutomationLane {
        lane_id: lane_id.to_string(),
        points: pts
            .into_iter()
            .map(|(sample_pos, gain_db, curve)| AutomationBreakpoint {
                sample_pos,
                gain_db,
                curve,
            })
            .collect(),
        is_armed_read: true,
    }
}

fn sample_member(id: &str, lane: AutomationLane) -> MemberFaderChannel {
    MemberFaderChannel {
        channel_id: id.to_string(),
        label: id.to_string(),
        lane,
        trim_offset_db: 0.0,
        min_gain_db: -96.0,
        max_gain_db: 12.0,
        is_locked: false,
        is_muted: false,
    }
}

#[test]
fn aligns_breakpoints_within_tolerance_and_keeps_outer_vca_points() {
    let vca = vec![
        AutomationBreakpoint {
            sample_pos: 1020,
            gain_db: 2.0,
            curve: BreakpointCurveKind::Linear,
        },
        AutomationBreakpoint {
            sample_pos: 2500,
            gain_db: -3.0,
            curve: BreakpointCurveKind::Linear,
        },
    ];
    let member = vec![AutomationBreakpoint {
        sample_pos: 1000,
        gain_db: 0.0,
        curve: BreakpointCurveKind::Linear,
    }];
    let aligned = align_breakpoints(&vca, &member, 0, 4000, 64);
    assert_eq!(
        aligned,
        vec![
            (0, AlignmentOrigin::MemberOnly),
            (1000, AlignmentOrigin::AlignedPair),
            (2500, AlignmentOrigin::VcaOnly),
            (4000, AlignmentOrigin::MemberOnly),
        ]
    );
}

#[test]
fn headroom_and_floor_clamp_flags_are_accurate() {
    assert_eq!(
        clamp_with_headroom(9.5, -96.0, 12.0, 6.0),
        (6.0, true, false)
    );
    assert_eq!(
        clamp_with_headroom(-120.0, -96.0, 12.0, 6.0),
        (-96.0, false, true)
    );
    assert_eq!(
        clamp_with_headroom(2.5, -96.0, 12.0, 6.0),
        (2.5, false, false)
    );
}

#[test]
fn evaluates_all_curve_kinds() {
    let left = AutomationBreakpoint {
        sample_pos: 0,
        gain_db: 0.0,
        curve: BreakpointCurveKind::Linear,
    };
    let right = AutomationBreakpoint {
        sample_pos: 100,
        gain_db: 10.0,
        curve: BreakpointCurveKind::Linear,
    };
    assert!((evaluate_curve_db(left, right, 50) - 5.0).abs() < 1e-9);

    let hold_left = AutomationBreakpoint {
        curve: BreakpointCurveKind::Hold,
        ..left
    };
    assert!((evaluate_curve_db(hold_left, right, 99) - 0.0).abs() < 1e-9);

    let log_left = AutomationBreakpoint {
        curve: BreakpointCurveKind::FastLog,
        ..left
    };
    assert!(evaluate_curve_db(log_left, right, 25) > 4.9);

    let exp_left = AutomationBreakpoint {
        curve: BreakpointCurveKind::SlowExp,
        ..left
    };
    assert!(evaluate_curve_db(exp_left, right, 50) < 2.6);
}

#[test]
fn coalesce_commit_clamps_headroom_and_skips_locked_and_disarmed() -> Result<(), String> {
    let mut members = BTreeMap::new();
    members.insert(
        "ch_lead".to_string(),
        sample_member(
            "ch_lead",
            sample_lane(
                "lane_lead",
                vec![
                    (0, 4.0, BreakpointCurveKind::Linear),
                    (1000, 4.5, BreakpointCurveKind::Linear),
                ],
            ),
        ),
    );

    let mut locked = sample_member(
        "ch_locked",
        sample_lane("lane_locked", vec![(0, 0.0, BreakpointCurveKind::Linear)]),
    );
    locked.is_locked = true;
    members.insert("ch_locked".to_string(), locked);

    let mut disarmed = sample_member(
        "ch_disarmed",
        sample_lane("lane_disarmed", vec![(0, 0.0, BreakpointCurveKind::Linear)]),
    );
    disarmed.lane.is_armed_read = false;
    members.insert("ch_disarmed".to_string(), disarmed);

    let req = VcaCoalesceRequest {
        vca_id: "vca_vox".to_string(),
        vca_lane: sample_lane(
            "lane_vca",
            vec![
                (0, 3.0, BreakpointCurveKind::Linear),
                (500, 4.0, BreakpointCurveKind::Linear),
                (1000, 3.0, BreakpointCurveKind::Linear),
            ],
        ),
        members,
        range_start: 0,
        range_end: 1000,
        policy: CoalescePolicy::default(),
    };

    let report = plan_vca_coalesce_commit(&req).map_err(|e| e.to_string())?;
    assert_eq!(report.plans.len(), 1);
    assert_eq!(report.skipped.len(), 2);
    assert!(report.skipped.contains_key("ch_locked"));
    assert!(report.skipped.contains_key("ch_disarmed"));
    assert!(report.total_headroom_clamps >= 2);
    assert!(report.reset_vca_lane_recommended);
    assert_ne!(report.report_checksum, 0);

    let lead_plan = report
        .plans
        .get("ch_lead")
        .ok_or_else(|| "缺少 ch_lead 合并计划".to_string())?;
    assert!((lead_plan.max_committed_db - 6.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn apply_commit_preserves_points_outside_range() -> Result<(), String> {
    let member = sample_member(
        "ch_bass",
        sample_lane(
            "lane_bass",
            vec![
                (0, -10.0, BreakpointCurveKind::Linear),
                (1000, -6.0, BreakpointCurveKind::Linear),
                (2000, -6.0, BreakpointCurveKind::Linear),
                (3000, -2.0, BreakpointCurveKind::Linear),
            ],
        ),
    );
    let mut members = BTreeMap::new();
    members.insert("ch_bass".to_string(), member.clone());
    let req = VcaCoalesceRequest {
        vca_id: "vca_rhythm".to_string(),
        vca_lane: sample_lane(
            "lane_vca",
            vec![
                (1000, 2.0, BreakpointCurveKind::Linear),
                (2000, 2.0, BreakpointCurveKind::Linear),
            ],
        ),
        members,
        range_start: 1000,
        range_end: 2000,
        policy: CoalescePolicy::default(),
    };
    let report = plan_vca_coalesce_commit(&req).map_err(|e| e.to_string())?;
    let plan = report
        .plans
        .get("ch_bass")
        .ok_or_else(|| "缺少 ch_bass 合并计划".to_string())?;
    let merged_lane = apply_commit_plan_to_member(&member, plan, 1000, 2000);
    assert_eq!(merged_lane.points.len(), 4);
    assert!((merged_lane.points[0].gain_db - (-10.0)).abs() < 1e-9);
    assert!((merged_lane.points[1].gain_db - (-4.0)).abs() < 1e-9);
    assert!((merged_lane.points[2].gain_db - (-4.0)).abs() < 1e-9);
    assert!((merged_lane.points[3].gain_db - (-2.0)).abs() < 1e-9);
    Ok(())
}

#[test]
fn rejects_invalid_inputs_with_chinese_errors() {
    let mut members = BTreeMap::new();
    members.insert(
        "ch_1".to_string(),
        sample_member(
            "ch_1",
            sample_lane(
                "lane_1",
                vec![
                    (500, 0.0, BreakpointCurveKind::Linear),
                    (200, 0.0, BreakpointCurveKind::Linear),
                ],
            ),
        ),
    );
    let unsorted_req = VcaCoalesceRequest {
        vca_id: "vca_1".to_string(),
        vca_lane: sample_lane("lane_vca", vec![(0, 0.0, BreakpointCurveKind::Linear)]),
        members,
        range_start: 0,
        range_end: 1000,
        policy: CoalescePolicy::default(),
    };
    match plan_vca_coalesce_commit(&unsorted_req) {
        Err(CoalesceSpecError::UnsortedBreakpoints { .. }) => {}
        other => assert!(false, "预期升序校验错误，实际: {other:?}"),
    }

    let empty_members_req = VcaCoalesceRequest {
        vca_id: "vca_1".to_string(),
        vca_lane: sample_lane("lane_vca", vec![]),
        members: BTreeMap::new(),
        range_start: 0,
        range_end: 1000,
        policy: CoalescePolicy::default(),
    };
    assert_eq!(
        plan_vca_coalesce_commit(&empty_members_req),
        Err(CoalesceSpecError::EmptyMembers)
    );
}
