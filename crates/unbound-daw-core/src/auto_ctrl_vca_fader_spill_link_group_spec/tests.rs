use super::*;

fn check_ok<E: std::fmt::Display>(res: Result<(), E>) {
    if let Err(err) = res {
        assert_eq!(err.to_string(), "");
    }
}

fn take_ok<T, E: std::fmt::Display>(res: Result<T, E>) -> Option<T> {
    match res {
        Ok(v) => Some(v),
        Err(err) => {
            assert_eq!(err.to_string(), "");
            None
        }
    }
}

fn db(val: f64) -> GainDb {
    match GainDb::new(val) {
        Ok(g) => g,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            GainDb::unity()
        }
    }
}

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn gain_db_bounds_and_linear_conversion() {
    assert_eq!(gain_db_bounds(), (-144.0, 24.0));
    assert!(approx_eq(silence_threshold_db(), -120.0, 1e-9));
    assert_eq!(max_vca_nesting_depth(), 8);

    assert!(GainDb::new(f64::NAN).is_err());
    assert!(GainDb::new(30.0).is_err());
    assert!(GainDb::new(-150.0).is_err());

    assert!(approx_eq(GainDb::unity().to_linear(), 1.0, 1e-9));
    assert!(approx_eq(GainDb::silence().to_linear(), 0.0, 1e-9));
    let Some(back) = take_ok(GainDb::from_linear(0.5)) else {
        return;
    };
    assert!(approx_eq(back.value(), -6.0205999, 1e-4));
    let Some(zero_lin) = take_ok(GainDb::from_linear(0.0)) else {
        return;
    };
    assert!(zero_lin.is_silence());
    assert!(GainDb::from_linear(-0.1).is_err());
}

#[test]
fn multi_vca_membership_and_nested_diamond_summing() {
    let mut engine = VcaSpillLinkGroupEngine::new();
    check_ok(engine.register_track(TrackId(1), "底鼓", db(-6.0)));
    check_ok(engine.register_vca(VcaGroupId(10), "鼓组 VCA"));
    check_ok(engine.register_vca(VcaGroupId(20), "节奏部 VCA"));
    check_ok(engine.register_vca(VcaGroupId(30), "乐器总控 VCA"));

    check_ok(engine.assign_track_to_vca(TrackId(1), VcaGroupId(10)));
    check_ok(engine.assign_track_to_vca(TrackId(1), VcaGroupId(20)));
    check_ok(engine.attach_child_vca(VcaGroupId(30), VcaGroupId(10)));
    check_ok(engine.attach_child_vca(VcaGroupId(30), VcaGroupId(20)));

    check_ok(engine.set_vca_fader(VcaGroupId(10), db(-2.0)));
    check_ok(engine.set_vca_fader(VcaGroupId(20), db(-1.5)));
    check_ok(engine.set_vca_fader(VcaGroupId(30), db(-3.0)));

    let Some(dedup) = take_ok(engine.compute_track_effective_gain(TrackId(1))) else {
        return;
    };
    assert!(approx_eq(dedup.total_vca_offset_db, -6.5, 1e-9));
    assert!(approx_eq(dedup.effective_fader_db.value(), -12.5, 1e-9));
    assert_eq!(dedup.vca_contributions.len(), 3);

    let mut cfg = engine.config();
    cfg.diamond_policy = VcaDiamondSummingPolicy::SumAllPaths;
    engine.update_config(cfg);

    let Some(sum_paths) = take_ok(engine.compute_track_effective_gain(TrackId(1))) else {
        return;
    };
    assert!(approx_eq(sum_paths.total_vca_offset_db, -9.5, 1e-9));
    assert!(approx_eq(sum_paths.effective_fader_db.value(), -15.5, 1e-9));
}

#[test]
fn vca_cycle_detection_and_depth_guard() {
    let mut cfg = VcaSpecConfig::default();
    cfg.max_nesting_depth = 2;
    let mut engine = VcaSpillLinkGroupEngine::with_config(cfg);

    for id in 1..=4 {
        check_ok(engine.register_vca(VcaGroupId(id), format!("VCA-{}", id)));
    }
    assert!(matches!(
        engine.attach_child_vca(VcaGroupId(1), VcaGroupId(1)),
        Err(VcaSpillSpecError::VcaCycleDetected { .. })
    ));
    check_ok(engine.attach_child_vca(VcaGroupId(1), VcaGroupId(2)));
    check_ok(engine.attach_child_vca(VcaGroupId(2), VcaGroupId(3)));
    assert!(matches!(
        engine.attach_child_vca(VcaGroupId(3), VcaGroupId(1)),
        Err(VcaSpillSpecError::VcaCycleDetected { .. })
    ));
    assert!(matches!(
        engine.attach_child_vca(VcaGroupId(3), VcaGroupId(4)),
        Err(VcaSpillSpecError::NestingDepthExceeded { .. })
    ));

    let Some(depth3) = take_ok(engine.vca_nesting_depth(VcaGroupId(3))) else {
        return;
    };
    assert_eq!(depth3, 2);
    assert_eq!(engine.topological_vca_order().len(), 4);
}

#[test]
fn post_fader_send_scaling_and_vca_silence_cutoff() {
    let mut engine = VcaSpillLinkGroupEngine::new();
    check_ok(engine.register_track(TrackId(1), "主唱", db(-4.0)));
    check_ok(engine.register_vca(VcaGroupId(1), "人声 VCA"));
    check_ok(engine.assign_track_to_vca(TrackId(1), VcaGroupId(1)));

    let Some(pre) = take_ok(TrackSendSlot::new(
        SendSlotId(1),
        "监听耳机",
        db(-10.0),
        SendTapPoint::PreFader,
    )) else {
        return;
    };
    let Some(post) = take_ok(TrackSendSlot::new(
        SendSlotId(2),
        "大厅混响",
        db(-12.0),
        SendTapPoint::PostFader,
    )) else {
        return;
    };
    check_ok(engine.add_track_send(TrackId(1), pre));
    check_ok(engine.add_track_send(TrackId(1), post));
    check_ok(engine.set_vca_fader(VcaGroupId(1), db(-5.0)));

    let Some(report) = take_ok(engine.compute_track_effective_gain(TrackId(1))) else {
        return;
    };
    let Some(pre_s) = report.send_states.get(&SendSlotId(1)) else {
        return;
    };
    let Some(post_s) = report.send_states.get(&SendSlotId(2)) else {
        return;
    };
    assert!(approx_eq(pre_s.effective_level_db.value(), -10.0, 1e-9));
    assert!(approx_eq(post_s.effective_level_db.value(), -17.0, 1e-9));
    assert!(!post_s.effective_muted);

    check_ok(engine.set_vca_fader(VcaGroupId(1), GainDb::silence()));
    let Some(silent) = take_ok(engine.compute_track_effective_gain(TrackId(1))) else {
        return;
    };
    assert!(silent.forced_silence_by_vca);
    assert!(silent.effective_fader_db.is_silence());
    let Some(post_silent) = silent.send_states.get(&SendSlotId(2)) else {
        return;
    };
    assert!(post_silent.effective_level_db.is_silence());
    assert!(post_silent.effective_muted);
}

#[test]
fn mute_solo_cascade_arbitration_and_conflict_policies() {
    let mut engine = VcaSpillLinkGroupEngine::new();
    check_ok(engine.register_track(TrackId(1), "吉他左", db(-3.0)));
    check_ok(engine.register_track(TrackId(2), "吉他右", db(-3.0)));
    check_ok(engine.register_track(TrackId(3), "混响返回", db(-6.0)));
    check_ok(engine.set_track_solo_safe(TrackId(3), true));
    check_ok(engine.register_vca(VcaGroupId(10), "吉他 VCA"));
    check_ok(engine.register_vca(VcaGroupId(20), "乐队 VCA"));
    check_ok(engine.assign_track_to_vca(TrackId(1), VcaGroupId(10)));
    check_ok(engine.assign_track_to_vca(TrackId(2), VcaGroupId(20)));
    check_ok(engine.attach_child_vca(VcaGroupId(20), VcaGroupId(10)));

    check_ok(engine.set_vca_solo(VcaGroupId(10), true));
    let Some(snap) = take_ok(engine.evaluate_mix_bus_arbitration()) else {
        return;
    };
    assert!(snap.any_solo_active);
    assert_eq!(snap.audible_track_count, 2);
    assert_eq!(snap.muted_track_count, 1);
    assert!(matches!(snap.channels.get(&TrackId(1)), Some(c) if c.audible));
    assert!(matches!(
        snap.channels.get(&TrackId(2)).map(|c| &c.mute_state),
        Some(EffectiveMuteState::ImplicitSoloMuted)
    ));
    assert!(matches!(
        snap.channels.get(&TrackId(3)).map(|c| &c.solo_state),
        Some(EffectiveSoloState::SoloSafeProtected)
    ));

    check_ok(engine.set_vca_mute(VcaGroupId(20), true));
    let Some(mute_wins) = take_ok(engine.evaluate_mix_bus_arbitration()) else {
        return;
    };
    assert!(matches!(
        mute_wins.channels.get(&TrackId(1)).map(|c| &c.mute_state),
        Some(EffectiveMuteState::VcaMuted { .. })
    ));

    let mut cfg = engine.config();
    cfg.mute_solo_conflict = MuteSoloConflictPolicy::SoloOverridesVcaMute;
    engine.update_config(cfg);
    let Some(solo_wins) = take_ok(engine.evaluate_mix_bus_arbitration()) else {
        return;
    };
    assert!(matches!(
        solo_wins.channels.get(&TrackId(1)).map(|c| &c.mute_state),
        Some(EffectiveMuteState::Audible)
    ));
}

#[test]
fn exclusive_solo_clears_previous_solo_sources() {
    let mut cfg = VcaSpecConfig::default();
    cfg.solo_mode = SoloMode::ExclusiveSolo;
    let mut engine = VcaSpillLinkGroupEngine::with_config(cfg);
    check_ok(engine.register_track(TrackId(1), "轨道一", db(0.0)));
    check_ok(engine.register_track(TrackId(2), "轨道二", db(0.0)));
    check_ok(engine.register_vca(VcaGroupId(1), "编组一"));
    check_ok(engine.assign_track_to_vca(TrackId(1), VcaGroupId(1)));

    check_ok(engine.set_vca_solo(VcaGroupId(1), true));
    check_ok(engine.set_track_solo(TrackId(2), true));
    let Some(snap) = take_ok(engine.evaluate_mix_bus_arbitration()) else {
        return;
    };
    assert_eq!(snap.soloed_track_count, 1);
    assert!(matches!(snap.channels.get(&TrackId(1)), Some(c) if !c.audible));
    assert!(matches!(snap.channels.get(&TrackId(2)), Some(c) if c.audible));
}

#[test]
fn fader_link_group_relative_clutch_and_mute_sync() {
    let mut engine = VcaSpillLinkGroupEngine::new();
    check_ok(engine.register_track(TrackId(1), "吊麦左", db(-6.0)));
    check_ok(engine.register_track(TrackId(2), "吊麦右", db(-9.0)));
    check_ok(engine.register_track(TrackId(3), "房间麦", db(-12.0)));
    check_ok(engine.create_link_group(
        LinkGroupId(1),
        "鼓房联动",
        FaderLinkMode::RelativeDb,
        true,
        false,
    ));
    for tid in [TrackId(1), TrackId(2), TrackId(3)] {
        check_ok(engine.add_track_to_link_group(LinkGroupId(1), tid));
    }
    check_ok(engine.set_link_clutch(LinkGroupId(1), TrackId(3), true));

    let Some(moved) = take_ok(engine.move_linked_track_fader(LinkGroupId(1), TrackId(1), 3.0))
    else {
        return;
    };
    assert_eq!(moved.len(), 2);
    assert!(matches!(moved.get(&TrackId(1)), Some(g) if approx_eq(g.value(), -3.0, 1e-9)));
    assert!(matches!(moved.get(&TrackId(2)), Some(g) if approx_eq(g.value(), -6.0, 1e-9)));
    assert!(
        matches!(engine.track(TrackId(3)), Some(t) if approx_eq(t.base_fader_db.value(), -12.0, 1e-9))
    );

    check_ok(engine.set_track_mute(TrackId(1), true));
    assert!(matches!(engine.track(TrackId(2)), Some(t) if t.local_mute));
    assert!(matches!(engine.track(TrackId(3)), Some(t) if !t.local_mute));
}

#[test]
fn spill_view_nested_drilldown_and_pinned_reference() {
    let mut engine = VcaSpillLinkGroupEngine::new();
    check_ok(engine.register_track(TrackId(1), "底鼓", db(-2.0)));
    check_ok(engine.register_track(TrackId(2), "军鼓", db(-4.0)));
    check_ok(engine.register_track(TrackId(3), "参考母带", db(0.0)));
    check_ok(engine.register_vca(VcaGroupId(1), "总鼓组"));
    check_ok(engine.register_vca(VcaGroupId(2), "军鼓子组"));
    check_ok(engine.assign_track_to_vca(TrackId(1), VcaGroupId(1)));
    check_ok(engine.assign_track_to_vca(TrackId(2), VcaGroupId(2)));
    check_ok(engine.attach_child_vca(VcaGroupId(1), VcaGroupId(2)));
    check_ok(engine.set_spill_pin(TrackId(3), true));

    let Some(layout1) = take_ok(engine.spill_vca(VcaGroupId(1))) else {
        return;
    };
    assert!(matches!(
        layout1.state,
        SpillViewState::PinnedComparison {
            active_vca: VcaGroupId(1),
            pinned_count: 1
        }
    ));
    assert_eq!(layout1.hidden_track_count, 0);

    let Some(layout2) = take_ok(engine.drill_into_child_vca(VcaGroupId(2))) else {
        return;
    };
    assert!(matches!(
        layout2.state,
        SpillViewState::NestedDrillDown { .. }
    ));
    assert_eq!(layout2.drill_breadcrumb, vec![VcaGroupId(1), VcaGroupId(2)]);
    assert_eq!(layout2.hidden_track_count, 1);

    let Some(popped) = take_ok(engine.pop_spill_level()) else {
        return;
    };
    assert_eq!(popped.drill_breadcrumb, vec![VcaGroupId(1)]);

    engine.configure_spill(
        SpillMasterPlacement::RightEdge,
        SpillMemberOrdering::FaderLevelDesc,
        true,
    );
    let Some(right_layout) = take_ok(engine.build_spill_layout()) else {
        return;
    };
    assert!(matches!(
        right_layout.visible_slots.last().map(|s| s.kind),
        Some(SpillSlotKind::SpillMasterVca)
    ));

    let Some(overview) = take_ok(engine.exit_spill()) else {
        return;
    };
    assert_eq!(overview.state, SpillViewState::Overview);
    assert!(matches!(
        engine.pop_spill_level(),
        Err(VcaSpillSpecError::SpillStackEmpty)
    ));
}

#[test]
fn coalesce_lossless_automation_bake_reset_and_rollback() {
    let mut engine = VcaSpillLinkGroupEngine::new();
    check_ok(engine.register_track(TrackId(1), "贝斯", db(-6.0)));
    check_ok(engine.register_vca(VcaGroupId(1), "低频 VCA"));
    check_ok(engine.assign_track_to_vca(TrackId(1), VcaGroupId(1)));
    let Some(post_send) = take_ok(TrackSendSlot::new(
        SendSlotId(1),
        "低频激励",
        db(-10.0),
        SendTapPoint::PostFader,
    )) else {
        return;
    };
    check_ok(engine.add_track_send(TrackId(1), post_send));

    check_ok(engine.upsert_track_automation_point(TrackId(1), AutomationPoint::new(0, db(-6.0))));
    check_ok(engine.upsert_track_automation_point(TrackId(1), AutomationPoint::new(960, db(-2.0))));
    check_ok(engine.upsert_vca_automation_point(VcaGroupId(1), AutomationPoint::new(0, db(-3.0))));
    check_ok(engine.upsert_vca_automation_point(VcaGroupId(1), AutomationPoint::new(480, db(1.0))));
    check_ok(
        engine.upsert_vca_automation_point(VcaGroupId(1), AutomationPoint::new(960, db(-4.0))),
    );
    check_ok(engine.set_vca_fader(VcaGroupId(1), db(-2.5)));

    let check_ticks = [0_u64, 240, 480, 720, 960];
    let mut before_track = Vec::new();
    let mut before_send = Vec::new();
    for tick in check_ticks {
        let Some(rep) = take_ok(engine.compute_track_effective_gain_at(TrackId(1), Some(tick)))
        else {
            return;
        };
        before_track.push(rep.effective_fader_db.value());
        if let Some(s) = rep.send_states.get(&SendSlotId(1)) {
            before_send.push(s.effective_level_db.value());
        }
    }

    let req =
        CoalesceRequest::full_range(VcaGroupId(1), CoalesceResetMode::ResetVcaToUnityKeepLinks);
    let Some(job_id) = take_ok(engine.plan_coalesce(req)) else {
        return;
    };
    let Some(sim) = take_ok(engine.simulate_coalesce(job_id)) else {
        return;
    };
    assert!(sim.lossless_verified);
    assert_eq!(sim.total_saturated_points, 0);

    let Some(audit) = take_ok(engine.commit_coalesce(job_id)) else {
        return;
    };
    assert!(audit.lossless_verified);
    assert_eq!(audit.baked_track_count, 1);
    assert_eq!(audit.baked_send_count, 1);
    assert!(
        matches!(engine.vca(VcaGroupId(1)), Some(v) if approx_eq(v.fader_db.value(), 0.0, 1e-9))
    );

    for (idx, tick) in check_ticks.iter().copied().enumerate() {
        let Some(rep) = take_ok(engine.compute_track_effective_gain_at(TrackId(1), Some(tick)))
        else {
            return;
        };
        assert!(approx_eq(
            rep.effective_fader_db.value(),
            before_track[idx],
            1e-6
        ));
        if let Some(s) = rep.send_states.get(&SendSlotId(1)) {
            assert!(approx_eq(
                s.effective_level_db.value(),
                before_send[idx],
                1e-6
            ));
        }
    }

    check_ok(engine.rollback_coalesce(job_id));
    assert!(
        matches!(engine.vca(VcaGroupId(1)), Some(v) if approx_eq(v.fader_db.value(), -2.5, 1e-9))
    );
    assert!(matches!(
        engine.coalesce_job(job_id).map(|j| j.phase),
        Some(CoalescePhase::RolledBack)
    ));
    assert!(matches!(
        engine.commit_coalesce(job_id),
        Err(VcaSpillSpecError::InvalidCoalesceTransition { .. })
    ));
}

#[test]
fn coalesce_detach_and_remove_group_lifecycle() {
    let mut engine = VcaSpillLinkGroupEngine::new();
    check_ok(engine.register_track(TrackId(1), "合成器", db(-5.0)));
    check_ok(engine.register_vca(VcaGroupId(1), "临时 VCA"));
    check_ok(engine.assign_track_to_vca(TrackId(1), VcaGroupId(1)));
    check_ok(engine.set_vca_fader(VcaGroupId(1), db(-3.0)));

    let req = CoalesceRequest::full_range(VcaGroupId(1), CoalesceResetMode::ResetVcaAndRemoveGroup);
    let Some(job_id) = take_ok(engine.plan_coalesce(req)) else {
        return;
    };
    let Some(audit) = take_ok(engine.commit_coalesce(job_id)) else {
        return;
    };
    assert!(audit.lossless_verified);
    assert!(engine.vca(VcaGroupId(1)).is_none());
    assert!(
        matches!(engine.track(TrackId(1)), Some(t) if approx_eq(t.base_fader_db.value(), -8.0, 1e-9))
    );

    check_ok(engine.rollback_coalesce(job_id));
    assert!(engine.vca(VcaGroupId(1)).is_some());
    assert!(
        matches!(engine.track(TrackId(1)), Some(t) if approx_eq(t.base_fader_db.value(), -5.0, 1e-9))
    );
}

#[test]
fn partial_range_coalesce_and_chinese_error_messages() {
    let mut engine = VcaSpillLinkGroupEngine::new();
    check_ok(engine.register_track(TrackId(1), "钢琴", db(-3.0)));
    check_ok(engine.register_vca(VcaGroupId(1), "键盘 VCA"));
    check_ok(engine.assign_track_to_vca(TrackId(1), VcaGroupId(1)));
    let Some(range) = take_ok(TimeRangeTicks::new(100, 500)) else {
        return;
    };

    let bad_req = CoalesceRequest {
        target_vca: VcaGroupId(1),
        range: Some(range),
        include_nested_members: true,
        coalesce_post_fader_sends: true,
        thin_tolerance_db: 0.0,
        reset_mode: CoalesceResetMode::ResetVcaAndRemoveGroup,
    };
    match engine.plan_coalesce(bad_req) {
        Err(e) => assert!(e.to_string().contains("禁止同步移除")),
        Ok(_) => assert!(false, "局部区间烘焙不允许移除 VCA"),
    }

    check_ok(engine.set_vca_locked(VcaGroupId(1), true));
    match engine.set_vca_fader(VcaGroupId(1), db(-1.0)) {
        Err(e) => assert!(e.to_string().contains("已锁定")),
        Ok(()) => assert!(false, "锁定 VCA 必须拒绝修改"),
    }

    let metrics = engine.summary_metrics();
    assert_eq!(metrics.track_count, 1);
    assert_eq!(metrics.vca_count, 1);
    assert!(!metrics.spill_active);
}
