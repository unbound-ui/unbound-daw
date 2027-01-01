use super::*;

fn assert_ok<T, E: fmt::Display>(res: Result<T, E>) -> T {
    match res {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "调用失败：{err}");
            loop {}
        }
    }
}

fn assert_err<T, E>(res: Result<T, E>) -> E {
    match res {
        Err(err) => err,
        Ok(_) => {
            assert!(false, "调用本应失败却返回成功");
            loop {}
        }
    }
}

fn assert_some<T>(opt: Option<T>) -> T {
    match opt {
        Some(val) => val,
        None => {
            assert!(false, "值本应存在却为空");
            loop {}
        }
    }
}

fn assert_approx(actual: f64, target: f64, eps: f64) {
    assert!(
        (actual - target).abs() <= eps,
        "浮点误差超限：actual={actual}, target={target}, eps={eps}"
    );
}

#[test]
fn fader_scale_db_norm_roundtrip_and_clamps() {
    let scale = FaderScaleSpec::standard();
    assert_approx(scale.floor_db(), -96.0, 1e-9);
    assert_approx(scale.unity_norm(), 0.75, 1e-9);
    assert_approx(scale.max_db(), 12.0, 1e-9);
    assert_approx(scale.taper_exponent(), 2.0, 1e-9);

    assert_approx(
        assert_ok(scale.db_to_normalized(f64::NEG_INFINITY)),
        0.0,
        1e-9,
    );
    assert_approx(assert_ok(scale.db_to_normalized(-120.0)), 0.0, 1e-9);
    assert_approx(assert_ok(scale.db_to_normalized(-96.0)), 0.0, 1e-9);
    assert_approx(assert_ok(scale.db_to_normalized(0.0)), 0.75, 1e-9);
    assert_approx(assert_ok(scale.db_to_normalized(12.0)), 1.0, 1e-9);
    assert_approx(assert_ok(scale.db_to_normalized(24.0)), 1.0, 1e-9);

    assert!(assert_ok(scale.normalized_to_db(0.0)).is_infinite());
    assert!(assert_ok(scale.normalized_to_db(-0.2)).is_infinite());
    assert_approx(assert_ok(scale.normalized_to_db(0.75)), 0.0, 1e-9);
    assert_approx(assert_ok(scale.normalized_to_db(1.0)), 12.0, 1e-9);
    assert_approx(assert_ok(scale.normalized_to_db(1.5)), 12.0, 1e-9);

    for db in [-48.0, -24.0, -6.0, 0.0, 6.0, 11.5] {
        let norm = assert_ok(scale.db_to_normalized(db));
        let back = assert_ok(scale.normalized_to_db(norm));
        assert_approx(back, db, 1e-6);
    }

    assert_approx(
        assert_ok(scale.db_to_linear_gain(f64::NEG_INFINITY)),
        0.0,
        1e-9,
    );
    assert_approx(assert_ok(scale.db_to_linear_gain(0.0)), 1.0, 1e-9);
    assert_approx(assert_ok(scale.db_to_linear_gain(-6.020599913)), 0.5, 1e-4);

    let err_nan = assert_err(scale.db_to_normalized(f64::NAN));
    assert!(err_nan.to_string().contains("非有限数值"));

    let err_inf = assert_err(scale.clamp_db(f64::INFINITY));
    assert!(err_inf.to_string().contains("非有限数值"));

    let err_scale = assert_err(FaderScaleSpec::new(0.0, 0.75, 12.0, 2.0));
    assert!(err_scale.to_string().contains("静音下限分贝"));

    let err_unity = assert_err(FaderScaleSpec::new(-96.0, 1.0, 12.0, 2.0));
    assert!(err_unity.to_string().contains("单位增益归一化位置"));

    let custom = assert_ok(FaderScaleSpec::new(-80.0, 0.7, 10.0, 1.5));
    assert_approx(assert_ok(custom.db_to_normalized(0.0)), 0.7, 1e-9);
}

#[test]
fn dag_cycle_detection_and_max_nesting_depth_enforcement() {
    let mut graph = assert_ok(VcaGraph::new(FaderScaleSpec::standard(), 2));
    assert_eq!(graph.max_nesting_depth_limit(), 2);

    assert_ok(graph.add_vca_master("vca_a", "总控 A", 0.0));
    assert_ok(graph.add_vca_master("vca_b", "子控 B", 0.0));
    assert_ok(graph.add_vca_master("vca_c", "子控 C", 0.0));
    assert_ok(graph.add_audio_track("trk_1", "底鼓", -3.0));

    let self_err = assert_err(graph.assign_member("vca_a", "vca_a"));
    assert!(matches!(
        self_err,
        VcaSpecError::SelfAssignmentNotAllowed(_)
    ));
    assert!(self_err.to_string().contains("分配给自身"));

    let not_master = assert_err(graph.assign_member("trk_1", "vca_a"));
    assert!(matches!(not_master, VcaSpecError::NotAVcaMaster(_)));

    assert_ok(graph.assign_member("vca_a", "vca_b"));
    assert_ok(graph.assign_member("vca_b", "vca_c"));
    assert_eq!(graph.max_dag_depth(), 2);

    let cycle_err = assert_err(graph.assign_member("vca_c", "vca_a"));
    assert!(matches!(cycle_err, VcaSpecError::CycleDetected { .. }));
    assert!(cycle_err.to_string().contains("环路"));

    let depth_err = assert_err(graph.assign_member("vca_c", "trk_1"));
    assert!(matches!(
        depth_err,
        VcaSpecError::MaxNestingDepthExceeded {
            limit: 2,
            actual: 3
        }
    ));
    assert!(depth_err.to_string().contains("最大嵌套深度"));

    assert_ok(graph.assign_member("vca_b", "trk_1"));
    assert_eq!(graph.max_dag_depth(), 2);

    let topo = assert_ok(graph.topological_order());
    assert_eq!(topo.len(), 4);
    let pos_a = assert_some(topo.iter().position(|x| x == "vca_a"));
    let pos_b = assert_some(topo.iter().position(|x| x == "vca_b"));
    let pos_trk = assert_some(topo.iter().position(|x| x == "trk_1"));
    assert!(pos_a < pos_b && pos_b < pos_trk);

    let removed = assert_ok(graph.unassign_member("vca_b", "vca_c"));
    assert!(removed);
    let removed_again = assert_ok(graph.unassign_member("vca_b", "vca_c"));
    assert!(!removed_again);
}

#[test]
fn multi_level_vca_gain_mute_solo_evaluation() {
    let mut graph = VcaGraph::standard();
    assert_approx(graph.scale().max_db(), 12.0, 1e-9);

    assert_ok(graph.add_vca_master("vca_band", "乐队总控", -2.0));
    assert_ok(graph.add_vca_master("vca_drums", "鼓组 VCA", -3.0));
    assert_ok(graph.add_audio_track("kick", "底鼓", -4.0));
    assert_ok(graph.add_audio_track("snare", "军鼓", -5.0));
    assert_ok(graph.add_audio_track("vocal", "主唱", -1.0));

    assert_ok(graph.assign_member("vca_band", "vca_drums"));
    assert_ok(graph.assign_member("vca_drums", "kick"));
    assert_ok(graph.assign_member("vca_drums", "snare"));
    assert_ok(graph.assign_member("vca_band", "vocal"));

    assert_ok(graph.set_node_trim_offset("vca_drums", 1.5));
    assert_ok(graph.set_node_trim_offset("kick", 0.5));

    let kick_eval = assert_ok(graph.evaluate_track_at("kick", 0.0, None));
    assert_approx(kick_eval.own_db, -4.0, 1e-6);
    assert_approx(kick_eval.vca_contribution_db, -5.0, 1e-6);
    assert_approx(kick_eval.trim_contribution_db, 2.0, 1e-6);
    assert_approx(kick_eval.effective_db, -7.0, 1e-6);
    assert!(!kick_eval.effective_muted);
    assert!(!kick_eval.effectively_soloed);
    assert_eq!(kick_eval.contributing_vcas.len(), 2);

    assert_ok(graph.set_node_solo("vca_drums", SoloState::Soloed));
    assert_ok(graph.set_node_solo("vocal", SoloState::SoloSafe));

    let kick_solo = assert_ok(graph.evaluate_track_at("kick", 0.0, None));
    assert!(kick_solo.effectively_soloed);
    assert!(!kick_solo.muted_by_other_solo);
    assert!(!kick_solo.effective_muted);

    let vocal_safe = assert_ok(graph.evaluate_track_at("vocal", 0.0, None));
    assert!(!vocal_safe.effectively_soloed);
    assert!(!vocal_safe.muted_by_other_solo);
    assert!(!vocal_safe.effective_muted);

    assert_ok(graph.set_node_solo("vocal", SoloState::Off));
    let vocal_muted = assert_ok(graph.evaluate_track_at("vocal", 0.0, None));
    assert!(vocal_muted.muted_by_other_solo);
    assert!(vocal_muted.effective_muted);

    assert_ok(graph.set_node_mute("vca_band", true));
    let kick_muted = assert_ok(graph.evaluate_track_at("kick", 0.0, None));
    assert!(kick_muted.effective_muted);

    assert_ok(graph.set_node_automation(
        "vca_drums",
        assert_ok(AutomationEnvelope::new(f64::NEG_INFINITY)),
    ));
    let kick_inf = assert_ok(graph.evaluate_track_at("kick", 0.0, None));
    assert!(kick_inf.effective_db.is_infinite());
    assert_approx(kick_inf.effective_linear_gain, 0.0, 1e-9);
}

#[test]
fn spill_view_state_machine_filtering_nesting_and_sorting() {
    let mut graph = VcaGraph::standard();
    assert_ok(graph.add_vca_master("vca_root", "总控", 0.0));
    assert_ok(graph.add_vca_master("vca_sub", "子控", -2.0));
    assert_ok(graph.add_audio_track("trk_a", "吉他", -6.0));
    assert_ok(graph.add_audio_track("trk_b", "贝斯", -3.0));
    assert_ok(graph.add_audio_track("trk_ext", "独立旁白", 0.0));

    assert_ok(graph.assign_member("vca_root", "vca_sub"));
    assert_ok(graph.assign_member("vca_root", "trk_a"));
    assert_ok(graph.assign_member("vca_sub", "trk_b"));

    let collapsed = assert_ok(graph.build_spill_view(0.0));
    assert!(!collapsed.is_spilled);
    assert_eq!(collapsed.visible_entries.len(), 5);
    assert!(collapsed.hidden_node_ids.is_empty());

    assert_ok(graph.open_spill("vca_root"));
    assert_eq!(
        graph.spill_state().active_master_id.as_deref(),
        Some("vca_root")
    );
    let direct_spill = assert_ok(graph.build_spill_view(0.0));
    assert!(direct_spill.is_spilled);
    let visible_ids: Vec<&str> = direct_spill
        .visible_entries
        .iter()
        .map(|e| e.node_id.as_str())
        .collect();
    assert_eq!(visible_ids, vec!["vca_root", "vca_sub", "trk_a"]);
    assert_eq!(direct_spill.hidden_node_ids, vec!["trk_b", "trk_ext"]);

    let expanded_now = assert_ok(graph.toggle_nested_vca_expand("vca_sub"));
    assert!(expanded_now);
    let nested_spill = assert_ok(graph.build_spill_view(0.0));
    let nested_ids: Vec<&str> = nested_spill
        .visible_entries
        .iter()
        .map(|e| e.node_id.as_str())
        .collect();
    assert_eq!(nested_ids, vec!["vca_root", "vca_sub", "trk_a", "trk_b"]);
    assert_eq!(nested_spill.hidden_node_ids, vec!["trk_ext"]);

    graph.set_spill_options(false, true, SpillSortOrder::EffectiveGainDesc);
    let sorted_gain = assert_ok(graph.build_spill_view(0.0));
    assert_eq!(sorted_gain.visible_entries[0].node_id, "vca_root");

    graph.set_spill_options(true, false, SpillSortOrder::VcaHierarchyDepth);
    let no_master_depth = assert_ok(graph.build_spill_view(0.0));
    assert!(
        !no_master_depth
            .visible_entries
            .iter()
            .any(|e| e.node_id == "vca_root")
    );
    assert_eq!(
        assert_some(no_master_depth.visible_entries.last()).node_id,
        "trk_b"
    );

    graph.set_spill_options(false, true, SpillSortOrder::MasterFirstThenName);
    let master_first = assert_ok(graph.build_spill_view(0.0));
    assert_eq!(master_first.visible_entries[0].node_id, "vca_root");

    let collapsed_sub = assert_ok(graph.toggle_nested_vca_expand("vca_sub"));
    assert!(!collapsed_sub);

    let toggled_off = assert_ok(graph.toggle_spill("vca_root"));
    assert!(!toggled_off);
    assert!(graph.spill_state().active_master_id.is_none());

    let toggled_on = assert_ok(graph.toggle_spill("vca_sub"));
    assert!(toggled_on);
    graph.close_spill();
    assert!(graph.spill_state().active_master_id.is_none());
}

#[test]
fn trim_relative_offset_preview_and_commit() {
    let mut graph = VcaGraph::standard();
    assert_ok(graph.add_vca_master("vca_1", "合成器总控", 0.0));
    assert_ok(graph.add_audio_track("synth_l", "合成器左", -6.0));
    assert_ok(graph.add_audio_track("synth_r", "合成器右", -4.0));
    assert_ok(graph.assign_member("vca_1", "synth_l"));
    assert_ok(graph.assign_member("vca_1", "synth_r"));

    let range = assert_ok(TrimRangeSpec::new(2.0, 6.0, -3.0, TrimMode::AdditiveDb));
    let preview_spec = TrimPreviewSpec {
        target_id: String::from("vca_1"),
        range,
    };
    let preview = assert_ok(graph.preview_trim(&preview_spec, &[0.0, 2.0, 4.0, 6.0, 8.0]));
    assert_eq!(preview.affected_tracks.len(), 2);

    let left_samples = assert_some(preview.affected_tracks.get("synth_l"));
    assert_approx(left_samples[0].after_db, -6.0, 1e-6);
    assert_approx(left_samples[1].after_db, -9.0, 1e-6);
    assert_approx(left_samples[2].delta_db, -3.0, 1e-6);
    assert_approx(left_samples[4].after_db, -6.0, 1e-6);

    let still_unchanged = assert_ok(graph.evaluate_track_at("synth_l", 4.0, None));
    assert_approx(still_unchanged.effective_db, -6.0, 1e-6);

    let committed_points = assert_ok(graph.commit_trim(&preview_spec));
    assert!(committed_points >= 2);

    let after_commit_in = assert_ok(graph.evaluate_track_at("synth_l", 4.0, None));
    assert_approx(after_commit_in.effective_db, -9.0, 1e-6);
    let after_commit_out = assert_ok(graph.evaluate_track_at("synth_l", 8.0, None));
    assert_approx(after_commit_out.effective_db, -6.0, 1e-6);

    let replace_range = assert_ok(TrimRangeSpec::new(2.0, 6.0, 2.0, TrimMode::ReplaceRange));
    let replace_spec = TrimPreviewSpec {
        target_id: String::from("synth_l"),
        range: replace_range,
    };
    let replace_preview = assert_ok(graph.preview_trim(&replace_spec, &[4.0]));
    let s = assert_some(replace_preview.affected_tracks.get("synth_l"));
    assert_approx(s[0].after_db, -7.0, 1e-6);

    assert_ok(graph.commit_trim(&replace_spec));
    let final_eval = assert_ok(graph.evaluate_track_at("synth_l", 4.0, None));
    assert_approx(final_eval.effective_db, -7.0, 1e-6);
}

#[test]
fn coalesce_bakes_vca_automation_resets_vca_and_supports_revert() {
    let mut graph = VcaGraph::standard();
    assert_ok(graph.add_vca_master("vca_drums", "鼓组 VCA", 0.0));
    assert_ok(graph.add_audio_track("kick", "底鼓", -6.0));
    assert_ok(graph.add_audio_track("oh", "吊麦", -10.0));
    assert_ok(graph.assign_member("vca_drums", "kick"));
    assert_ok(graph.assign_member("vca_drums", "oh"));

    let vca_env = assert_ok(AutomationEnvelope::from_points(
        0.0,
        vec![
            assert_ok(AutomationPoint::new(0.0, 0.0, InterpolationCurve::Linear)),
            assert_ok(AutomationPoint::new(4.0, -6.0, InterpolationCurve::Linear)),
            assert_ok(AutomationPoint::new(8.0, 3.0, InterpolationCurve::Linear)),
        ],
    ));
    assert_ok(graph.set_node_automation("vca_drums", vca_env));
    assert_ok(graph.set_node_trim_offset("vca_drums", -1.0));
    assert_ok(graph.set_node_mute("vca_drums", true));

    let kick_env = assert_ok(AutomationEnvelope::from_points(
        -6.0,
        vec![
            assert_ok(AutomationPoint::new(0.0, -6.0, InterpolationCurve::Linear)),
            assert_ok(AutomationPoint::new(4.0, -4.0, InterpolationCurve::Linear)),
            assert_ok(AutomationPoint::new(8.0, -8.0, InterpolationCurve::Linear)),
        ],
    ));
    assert_ok(graph.set_node_automation("kick", kick_env));

    let mut before_kick = Vec::new();
    for t in [0.0, 2.0, 4.0, 6.0, 8.0] {
        before_kick.push(assert_ok(graph.evaluate_track_at("kick", t, None)).effective_db);
    }

    let mut opts = assert_ok(CoalesceOptions::new(0.0, 8.0, 2.0));
    opts.clear_vca_mute = true;
    opts.unassign_members_after_coalesce = true;

    let res = assert_ok(graph.coalesce_vca("vca_drums", &opts));
    assert_eq!(res.audit.affected_track_ids, vec!["kick", "oh"]);
    assert!(res.audit.baked_point_count >= 10);
    assert!(res.audit.vca_reset_to_unity);
    assert!(!res.audit.reverted);

    let vca_after = assert_ok(graph.node("vca_drums"));
    assert_approx(vca_after.base_fader_db, 0.0, 1e-9);
    assert_approx(vca_after.trim_offset_db, 0.0, 1e-9);
    assert!(!vca_after.muted);
    assert_eq!(vca_after.automation.default_db(), 0.0);

    for (idx, t) in [0.0, 2.0, 4.0, 6.0, 8.0].iter().enumerate() {
        let after_db = assert_ok(graph.evaluate_track_at("kick", *t, None)).effective_db;
        assert_approx(after_db, before_kick[idx], 1e-6);
    }

    let snap = assert_some(graph.snapshot(res.snapshot_id));
    assert!(!snap.reverted);
    assert_eq!(graph.audit_log().len(), 1);

    let reverted_audit = assert_ok(graph.revert_coalesce(res.snapshot_id));
    assert!(reverted_audit.reverted);

    let vca_restored = assert_ok(graph.node("vca_drums"));
    assert_approx(vca_restored.trim_offset_db, -1.0, 1e-9);
    assert!(vca_restored.muted);
    assert_eq!(vca_restored.automation.points().len(), 3);

    let kick_restored = assert_ok(graph.node("kick"));
    assert_approx(
        assert_ok(kick_restored.automation.evaluate_db(4.0)),
        -4.0,
        1e-6,
    );

    let double_revert = assert_err(graph.revert_coalesce(res.snapshot_id));
    assert!(matches!(
        double_revert,
        VcaSpecError::SnapshotAlreadyReverted(_)
    ));
    assert!(double_revert.to_string().contains("已执行回滚"));

    let missing_snap = assert_err(graph.revert_coalesce(999));
    assert!(matches!(missing_snap, VcaSpecError::SnapshotNotFound(999)));

    let summary = graph.summarize();
    assert_eq!(summary.total_nodes, 3);
    assert_eq!(summary.vca_master_count, 1);
    assert_eq!(summary.audio_track_count, 2);
    assert_eq!(summary.total_assignments, 2);
    assert_eq!(summary.coalesce_count, 1);
    assert_eq!(summary.reverted_coalesce_count, 1);
    assert_eq!(summary.muted_node_count, 1);
}

#[test]
fn error_variants_and_envelope_edge_cases() {
    let mut graph = VcaGraph::standard();
    assert!(matches!(
        assert_err(VcaGraph::new(FaderScaleSpec::standard(), 0)),
        VcaSpecError::ZeroMaxNestingDepth
    ));
    assert!(matches!(
        assert_err(graph.add_audio_track("", "空标识", 0.0)),
        VcaSpecError::EmptyNodeId
    ));
    assert!(matches!(
        assert_err(graph.add_audio_track("t1", "   ", 0.0)),
        VcaSpecError::EmptyDisplayName
    ));
    assert_ok(graph.add_audio_track("t1", "轨一", 0.0));
    assert!(matches!(
        assert_err(graph.add_audio_track("t1", "重复", 0.0)),
        VcaSpecError::DuplicateNodeId(_)
    ));
    assert!(matches!(
        assert_err(graph.node("missing")),
        VcaSpecError::NodeNotFound(_)
    ));
    assert_ok(graph.add_vca_master("v_empty", "空主控", 0.0));
    let opts = assert_ok(CoalesceOptions::new(0.0, 4.0, 1.0));
    assert!(matches!(
        assert_err(graph.coalesce_vca("v_empty", &opts)),
        VcaSpecError::EmptyCoalesceTarget(_)
    ));
    assert!(matches!(
        assert_err(CoalesceOptions::new(4.0, 2.0, 1.0)),
        VcaSpecError::InvalidTimeRange { .. }
    ));
    assert!(matches!(
        assert_err(CoalesceOptions::new(0.0, 4.0, 0.0)),
        VcaSpecError::InvalidSampleStep(_)
    ));

    let step_env = assert_ok(AutomationEnvelope::from_points(
        0.0,
        vec![
            assert_ok(AutomationPoint::new(
                1.0,
                -6.0,
                InterpolationCurve::StepHold,
            )),
            assert_ok(AutomationPoint::new(3.0, 0.0, InterpolationCurve::Linear)),
        ],
    ));
    assert_approx(assert_ok(step_env.evaluate_db(2.0)), -6.0, 1e-9);
    assert_approx(assert_ok(step_env.evaluate_db(0.0)), -6.0, 1e-9);
    assert_approx(assert_ok(step_env.evaluate_db(5.0)), 0.0, 1e-9);

    let bad_order = assert_err(AutomationEnvelope::from_points(
        0.0,
        vec![
            assert_ok(AutomationPoint::new(3.0, 0.0, InterpolationCurve::Linear)),
            assert_ok(AutomationPoint::new(1.0, -2.0, InterpolationCurve::Linear)),
        ],
    ));
    assert!(matches!(
        bad_order,
        VcaSpecError::EnvelopePointOutOfOrder { .. }
    ));
    assert!(bad_order.to_string().contains("时间顺序无效"));

    let not_member_msg = VcaSpecError::NotAMemberTrack(String::from("v_empty")).to_string();
    assert!(not_member_msg.contains("成员音频轨"));
}
