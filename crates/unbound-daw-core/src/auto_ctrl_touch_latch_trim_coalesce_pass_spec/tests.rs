use super::*;

fn sample_lane() -> AutomationLane {
    let track_id = match TrackId::new(1) {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "初始化轨道失败：{err}");
            return AutomationLane {
                lane_id: LaneId(1),
                track_id: TrackId(1),
                parameter_name: String::new(),
                domain: ParameterDomain::Linear,
                default_value: NormalizedValue(0.5),
                points: Vec::new(),
                revision: 1,
            };
        }
    };
    let lane_id = match LaneId::new(10) {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "初始化通道失败：{err}");
            return AutomationLane {
                lane_id: LaneId(1),
                track_id,
                parameter_name: String::new(),
                domain: ParameterDomain::Linear,
                default_value: NormalizedValue(0.5),
                points: Vec::new(),
                revision: 1,
            };
        }
    };
    let points = vec![
        AutomationPoint::new(
            SampleTick(0),
            NormalizedValue::clamped(0.5).0,
            CurveShape::Linear,
            false,
            None,
        ),
        AutomationPoint::new(
            SampleTick(1000),
            NormalizedValue::clamped(0.5).0,
            CurveShape::Linear,
            false,
            None,
        ),
    ];
    match AutomationLane::new(
        lane_id,
        track_id,
        String::from("volume"),
        ParameterDomain::Linear,
        NormalizedValue::clamped(0.5).0,
        points,
    ) {
        Ok(lane) => lane,
        Err(err) => {
            assert!(false, "创建基础通道失败：{err}");
            AutomationLane {
                lane_id,
                track_id,
                parameter_name: String::new(),
                domain: ParameterDomain::Linear,
                default_value: NormalizedValue(0.5),
                points: Vec::new(),
                revision: 1,
            }
        }
    }
}

fn make_pass(
    id: u64,
    lane_id: u64,
    mode: AutomationMode,
    rule: TrimCombineRule,
    seq: u64,
    start: u64,
    end: u64,
    glide: u64,
    pts: Vec<(u64, f64, CurveShape)>,
) -> TrimPassRecord {
    let pass_id = match PassId::new(id) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "创建遍次标识失败：{err}");
            PassId(1)
        }
    };
    let lid = match LaneId::new(lane_id) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "创建通道标识失败：{err}");
            LaneId(1)
        }
    };
    let mut trim_pts = Vec::with_capacity(pts.len());
    for (t, off, shape) in pts {
        match TrimPoint::new(SampleTick(t), off, shape, true) {
            Ok(tp) => trim_pts.push(tp),
            Err(err) => assert!(false, "创建微调点失败：{err}"),
        }
    }
    match TrimPassRecord::new(
        pass_id,
        lid,
        mode,
        rule,
        seq,
        SampleTick(start),
        SampleTick(end),
        glide,
        trim_pts,
        None,
    ) {
        Ok(rec) => rec,
        Err(err) => {
            assert!(false, "创建微调遍次失败：{err}");
            TrimPassRecord {
                pass_id,
                lane_id: lid,
                mode,
                combine_rule: rule,
                sequence_order: seq,
                start_tick: SampleTick(start),
                end_tick: SampleTick(end),
                release_glide_ticks: glide,
                points: Vec::new(),
                region_id: None,
            }
        }
    }
}

#[test]
fn test_id_and_mode_validation() {
    assert_eq!(TrackId::new(0), Err(TrimCoalesceError::InvalidTrackId));
    assert_eq!(LaneId::new(0), Err(TrimCoalesceError::InvalidLaneId));
    assert_eq!(PassId::new(0), Err(TrimCoalesceError::InvalidPassId));
    assert_eq!(RegionId::new(0), Err(TrimCoalesceError::InvalidRegionId));
    assert!(NormalizedValue::new(f64::NAN).is_err());
    assert!(NormalizedValue::new(1.5).is_err());
    assert!(TrimSession::new(4000).is_err());

    let err = TrimPassRecord::new(
        PassId(1),
        LaneId(1),
        AutomationMode::Touch,
        TrimCombineRule::Additive,
        1,
        SampleTick(0),
        SampleTick(100),
        0,
        vec![TrimPoint {
            tick: SampleTick(0),
            offset: 0.1,
            shape: CurveShape::Linear,
            touched: true,
        }],
        None,
    );
    assert_eq!(
        err,
        Err(TrimCoalesceError::InvalidModeForTrim {
            mode: AutomationMode::Touch
        })
    );
}

#[test]
fn test_touch_trim_return_glide_coalesce() {
    let lane = sample_lane();
    let pass = make_pass(
        1,
        10,
        AutomationMode::TrimTouch,
        TrimCombineRule::Additive,
        1,
        200,
        400,
        100,
        vec![
            (200, 0.2, CurveShape::Linear),
            (400, 0.2, CurveShape::Linear),
        ],
    );

    let policy = CoalescePolicy::default();
    let output = match coalesce_lane(&lane, &[pass], &policy) {
        Ok(out) => out,
        Err(err) => {
            assert!(false, "合并失败：{err}");
            return;
        }
    };

    assert_eq!(output.report.merged_pass_ids, vec![PassId(1)]);
    assert_eq!(output.report.clamped_low_count, 0);
    assert_eq!(output.report.clamped_high_count, 0);
    assert!((output.new_lane.evaluate_at(SampleTick(100)) - 0.5).abs() < 1e-9);
    assert!((output.new_lane.evaluate_at(SampleTick(300)) - 0.7).abs() < 1e-9);
    assert!((output.new_lane.evaluate_at(SampleTick(450)) - 0.6).abs() < 1e-9);
    assert!((output.new_lane.evaluate_at(SampleTick(500)) - 0.5).abs() < 1e-9);
}

#[test]
fn test_overlap_strategies_stack_latest_max_average() {
    let lane = sample_lane();
    let p1 = make_pass(
        1,
        10,
        AutomationMode::TrimLatch,
        TrimCombineRule::Additive,
        1,
        100,
        600,
        0,
        vec![
            (100, 0.2, CurveShape::Linear),
            (600, 0.2, CurveShape::Linear),
        ],
    );
    let p2 = make_pass(
        2,
        10,
        AutomationMode::TrimLatch,
        TrimCombineRule::Additive,
        2,
        200,
        500,
        0,
        vec![
            (200, -0.3, CurveShape::Linear),
            (500, -0.3, CurveShape::Linear),
        ],
    );
    let passes = vec![p1, p2];

    let mut stack_policy = CoalescePolicy::default();
    stack_policy.overlap_strategy = OverlapStrategy::StackAdditive;
    let stack_out = match coalesce_lane(&lane, &passes, &stack_policy) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "叠加合并失败：{err}");
            return;
        }
    };
    assert!((stack_out.new_lane.evaluate_at(SampleTick(300)) - 0.4).abs() < 1e-9);

    let mut latest_policy = CoalescePolicy::default();
    latest_policy.overlap_strategy = OverlapStrategy::LatestPassWins;
    let latest_out = match coalesce_lane(&lane, &passes, &latest_policy) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "覆盖合并失败：{err}");
            return;
        }
    };
    assert!((latest_out.new_lane.evaluate_at(SampleTick(300)) - 0.2).abs() < 1e-9);

    let mut max_policy = CoalescePolicy::default();
    max_policy.overlap_strategy = OverlapStrategy::MaxMagnitudeWins;
    let max_out = match coalesce_lane(&lane, &passes, &max_policy) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "最大幅值合并失败：{err}");
            return;
        }
    };
    assert!((max_out.new_lane.evaluate_at(SampleTick(300)) - 0.2).abs() < 1e-9);

    let mut avg_policy = CoalescePolicy::default();
    avg_policy.overlap_strategy = OverlapStrategy::Average;
    let avg_out = match coalesce_lane(&lane, &passes, &avg_policy) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "均值合并失败：{err}");
            return;
        }
    };
    assert!((avg_out.new_lane.evaluate_at(SampleTick(300)) - 0.45).abs() < 1e-9);
}

#[test]
fn test_clamping_and_locked_point_preservation() {
    let points = vec![
        AutomationPoint::new(
            SampleTick(0),
            NormalizedValue::clamped(0.9).0,
            CurveShape::Linear,
            false,
            None,
        ),
        AutomationPoint::new(
            SampleTick(500),
            NormalizedValue::clamped(0.5).0,
            CurveShape::Linear,
            true,
            None,
        ),
        AutomationPoint::new(
            SampleTick(1000),
            NormalizedValue::clamped(0.1).0,
            CurveShape::Linear,
            false,
            None,
        ),
    ];
    let lane = match AutomationLane::new(
        LaneId(10),
        TrackId(1),
        String::from("drive"),
        ParameterDomain::Linear,
        NormalizedValue::clamped(0.5).0,
        points,
    ) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "创建通道失败：{err}");
            return;
        }
    };

    let p_high = make_pass(
        1,
        10,
        AutomationMode::TrimWrite,
        TrimCombineRule::Additive,
        1,
        0,
        600,
        0,
        vec![(0, 0.5, CurveShape::Linear), (600, 0.5, CurveShape::Linear)],
    );
    let p_low = make_pass(
        2,
        10,
        AutomationMode::TrimWrite,
        TrimCombineRule::Additive,
        2,
        800,
        1000,
        0,
        vec![
            (800, -0.8, CurveShape::Linear),
            (1000, -0.8, CurveShape::Linear),
        ],
    );

    let policy = CoalescePolicy::default();
    let out = match coalesce_lane(&lane, &[p_high, p_low], &policy) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "钳制合并失败：{err}");
            return;
        }
    };

    assert!(out.report.clamped_high_count > 0);
    assert!(out.report.clamped_low_count > 0);
    assert_eq!(out.report.locked_skipped_count, 1);
    assert!((out.new_lane.evaluate_at(SampleTick(0)) - 1.0).abs() < 1e-9);
    assert!((out.new_lane.evaluate_at(SampleTick(500)) - 0.5).abs() < 1e-9);
    assert!((out.new_lane.evaluate_at(SampleTick(1000)) - 0.0).abs() < 1e-9);
}

#[test]
fn test_session_dry_run_apply_undo_redo_and_manifest() {
    let mut session = match TrimSession::new(48_000) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "创建会话失败：{err}");
            return;
        }
    };
    let lane = sample_lane();
    let lane_id = lane.lane_id;
    let original_checksum = lane.checksum();
    assert!(session.register_lane(lane).is_ok());

    let pass = make_pass(
        1,
        10,
        AutomationMode::TrimLatch,
        TrimCombineRule::Additive,
        1,
        100,
        500,
        0,
        vec![
            (100, 0.25, CurveShape::Linear),
            (500, 0.25, CurveShape::Linear),
        ],
    );
    assert!(session.record_pass(pass).is_ok());

    let mut dry_policy = CoalescePolicy::default();
    dry_policy.dry_run = true;
    let dry_report = match session.apply_coalesce(lane_id, &dry_policy) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "预演失败：{err}");
            return;
        }
    };
    assert!(dry_report.dry_run);
    assert_eq!(session.passes.len(), 1);
    assert_eq!(session.undo_stack.len(), 0);
    assert_eq!(session.lanes[&lane_id].checksum(), original_checksum);

    let commit_policy = CoalescePolicy::default();
    let commit_report = match session.apply_coalesce(lane_id, &commit_policy) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "提交合并失败：{err}");
            return;
        }
    };
    assert!(!commit_report.dry_run);
    assert_eq!(session.passes.len(), 0);
    assert_eq!(session.undo_stack.len(), 1);
    assert!((session.lanes[&lane_id].evaluate_at(SampleTick(300)) - 0.75).abs() < 1e-9);

    let manifest = session.export_manifest();
    assert!(TrimSession::verify_manifest(&manifest).is_ok());
    let tampered = manifest.replace("TRIM_COALESCE_MANIFEST_V1", "TRIM_COALESCE_MANIFEST_V9");
    assert!(TrimSession::verify_manifest(&tampered).is_err());

    assert_eq!(session.undo_last(), Ok(lane_id));
    assert_eq!(session.passes.len(), 1);
    assert_eq!(session.lanes[&lane_id].checksum(), original_checksum);

    assert_eq!(session.redo_last(), Ok(lane_id));
    assert_eq!(session.passes.len(), 0);
    assert!((session.lanes[&lane_id].evaluate_at(SampleTick(300)) - 0.75).abs() < 1e-9);
    assert!(session.audit_invariants().is_empty());
}

#[test]
fn test_scope_filtering_and_error_messages_chinese() {
    let lane = sample_lane();
    let p1 = make_pass(
        1,
        10,
        AutomationMode::TrimLatch,
        TrimCombineRule::Additive,
        1,
        100,
        300,
        0,
        vec![
            (100, 0.1, CurveShape::Linear),
            (300, 0.1, CurveShape::Linear),
        ],
    );
    let p2 = make_pass(
        2,
        10,
        AutomationMode::TrimLatch,
        TrimCombineRule::Additive,
        2,
        600,
        900,
        0,
        vec![
            (600, 0.2, CurveShape::Linear),
            (900, 0.2, CurveShape::Linear),
        ],
    );

    let mut selected = BTreeSet::new();
    selected.insert(PassId(1));
    let mut policy = CoalescePolicy::default();
    policy.scope = CoalesceScope::SelectedPasses(selected);
    let out = match coalesce_lane(&lane, &[p1, p2], &policy) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "指定遍次合并失败：{err}");
            return;
        }
    };
    assert_eq!(out.report.merged_pass_ids, vec![PassId(1)]);
    assert_eq!(out.report.retained_pass_ids, vec![PassId(2)]);
    assert!((out.new_lane.evaluate_at(SampleTick(200)) - 0.6).abs() < 1e-9);
    assert!((out.new_lane.evaluate_at(SampleTick(700)) - 0.5).abs() < 1e-9);

    let err_text = format!("{}", TrimCoalesceError::NoUndoSnapshot);
    assert!(err_text.contains("撤销"));
    let budget_policy = CoalescePolicy {
        max_output_points: 1,
        ..CoalescePolicy::default()
    };
    let budget_err = coalesce_lane(&lane, &[], &budget_policy);
    assert!(matches!(
        budget_err,
        Err(TrimCoalesceError::OutputBudgetExceeded { .. })
    ));
}
