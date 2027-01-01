use std::collections::BTreeSet;

use super::{
    AudibilityState, AutomationWriteMode, GainLimits, GroupLinkMode, MuteSoloPriorityPolicy,
    SpillEntityKind, SpillOrderPolicy, VcaSpecError, VcaSpillGroupTrimEngine, db_to_linear,
    default_max_gain_db, default_silence_floor_db, linear_to_db, sum_db_with_clamp,
};

fn build_demo_engine() -> Result<VcaSpillGroupTrimEngine, VcaSpecError> {
    let mut engine = VcaSpillGroupTrimEngine::new(
        GainLimits::default(),
        MuteSoloPriorityPolicy::SelfMuteAlwaysWins,
    )?;
    engine.add_vca("vca_master", "总控 VCA", 2.0)?;
    engine.add_vca("vca_drums", "鼓组 VCA", -3.0)?;
    engine.add_vca("vca_perc", "打击乐子 VCA", 1.5)?;
    engine.assign_vca_parent("vca_drums", "vca_master")?;
    engine.assign_vca_parent("vca_perc", "vca_drums")?;

    engine.add_track("trk_kick", "底鼓", 1, -1.0)?;
    engine.add_track("trk_snare", "军鼓", 2, 0.0)?;
    engine.add_track("trk_shaker", "沙锤", 3, -4.0)?;

    engine.assign_track_to_vca("trk_kick", "vca_drums")?;
    engine.assign_track_to_vca("trk_snare", "vca_drums")?;
    engine.assign_track_to_vca("trk_shaker", "vca_perc")?;
    Ok(engine)
}

#[test]
fn test_nested_vca_gain_summing_and_clamp() -> Result<(), String> {
    let mut engine = build_demo_engine().map_err(|e| e.to_string())?;
    let shaker = engine
        .evaluate_track("trk_shaker")
        .map_err(|e| e.to_string())?;
    assert!((shaker.vca_contribution_db - 0.5).abs() < 1e-9);
    assert!((shaker.effective_gain_db - (-3.5)).abs() < 1e-9);
    assert_eq!(shaker.max_vca_depth, 3);
    assert!(!shaker.clamped_high);
    assert!(!shaker.silenced_by_neg_inf);

    engine
        .set_vca_fader_db("vca_master", 10.0)
        .map_err(|e| e.to_string())?;
    engine
        .set_vca_fader_db("vca_drums", 8.0)
        .map_err(|e| e.to_string())?;
    engine
        .set_track_base_fader_db("trk_kick", 2.0)
        .map_err(|e| e.to_string())?;
    let kick = engine
        .evaluate_track("trk_kick")
        .map_err(|e| e.to_string())?;
    assert!((kick.unclamped_db - 20.0).abs() < 1e-9);
    assert!((kick.effective_gain_db - default_max_gain_db()).abs() < 1e-9);
    assert!(kick.clamped_high);
    Ok(())
}

#[test]
fn test_diamond_dag_deduplicates_ancestor_vca() -> Result<(), String> {
    let mut engine = VcaSpillGroupTrimEngine::new(
        GainLimits::default(),
        MuteSoloPriorityPolicy::SelfMuteAlwaysWins,
    )
    .map_err(|e| e.to_string())?;
    engine
        .add_vca("vca_top", "顶层总控", 3.0)
        .map_err(|e| e.to_string())?;
    engine
        .add_vca("vca_left", "左支路", 1.0)
        .map_err(|e| e.to_string())?;
    engine
        .add_vca("vca_right", "右支路", 2.0)
        .map_err(|e| e.to_string())?;
    engine
        .assign_vca_parent("vca_left", "vca_top")
        .map_err(|e| e.to_string())?;
    engine
        .assign_vca_parent("vca_right", "vca_top")
        .map_err(|e| e.to_string())?;

    engine
        .add_track("trk_lead", "主唱", 1, 0.0)
        .map_err(|e| e.to_string())?;
    engine
        .assign_track_to_vca("trk_lead", "vca_left")
        .map_err(|e| e.to_string())?;
    engine
        .assign_track_to_vca("trk_lead", "vca_right")
        .map_err(|e| e.to_string())?;

    let eval = engine
        .evaluate_track("trk_lead")
        .map_err(|e| e.to_string())?;
    assert!(eval.diamond_converged);
    assert_eq!(eval.contributing_vcas.len(), 3);
    assert!((eval.vca_contribution_db - 6.0).abs() < 1e-9);
    assert!((eval.effective_gain_db - 6.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn test_cycle_detection_and_rollback() -> Result<(), String> {
    let mut engine = build_demo_engine().map_err(|e| e.to_string())?;

    let self_err = engine.assign_vca_parent("vca_master", "vca_master");
    assert!(matches!(self_err, Err(VcaSpecError::CycleDetected { .. })));

    let cycle_err = engine.assign_vca_parent("vca_master", "vca_perc");
    assert!(matches!(cycle_err, Err(VcaSpecError::CycleDetected { .. })));

    let topo = engine.validate_dag().map_err(|e| e.to_string())?;
    assert_eq!(topo.len(), 3);
    assert_eq!(topo[0], "vca_master");
    Ok(())
}

#[test]
fn test_nesting_depth_limit_enforced() -> Result<(), String> {
    let limits = GainLimits {
        max_gain_db: 12.0,
        silence_floor_db: -144.0,
        max_nesting_depth: 2,
    };
    let mut engine =
        VcaSpillGroupTrimEngine::new(limits, MuteSoloPriorityPolicy::SelfMuteAlwaysWins)
            .map_err(|e| e.to_string())?;
    engine
        .add_vca("v1", "一级", 0.0)
        .map_err(|e| e.to_string())?;
    engine
        .add_vca("v2", "二级", 0.0)
        .map_err(|e| e.to_string())?;
    engine
        .add_vca("v3", "三级", 0.0)
        .map_err(|e| e.to_string())?;
    engine
        .assign_vca_parent("v2", "v1")
        .map_err(|e| e.to_string())?;
    let err = engine.assign_vca_parent("v3", "v2");
    assert!(matches!(
        err,
        Err(VcaSpecError::NestingDepthExceeded {
            depth: 3,
            max_depth: 2,
            ..
        })
    ));
    Ok(())
}

#[test]
fn test_neg_inf_and_plus_12db_extreme_boundaries() -> Result<(), String> {
    let limits = GainLimits::default();
    let (res_inf, clamped, neg_inf) = sum_db_with_clamp(f64::NEG_INFINITY, &[12.0, 6.0], limits);
    assert!(res_inf.is_infinite() && res_inf.is_sign_negative());
    assert!(!clamped);
    assert!(neg_inf);

    let (res_floor, _, neg_inf_floor) = sum_db_with_clamp(-100.0, &[-60.0], limits);
    assert!(res_floor.is_infinite() && res_floor.is_sign_negative());
    assert!(neg_inf_floor);

    assert_eq!(
        db_to_linear(f64::NEG_INFINITY, default_silence_floor_db()),
        0.0
    );
    assert!(linear_to_db(0.0, default_silence_floor_db()).is_infinite());

    let mut engine = build_demo_engine().map_err(|e| e.to_string())?;
    let nan_err = engine.set_vca_fader_db("vca_master", f64::NAN);
    assert!(matches!(nan_err, Err(VcaSpecError::InvalidGainDb { .. })));
    let pos_inf_err = engine.set_vca_fader_db("vca_master", f64::INFINITY);
    assert!(matches!(
        pos_inf_err,
        Err(VcaSpecError::InvalidGainDb { .. })
    ));

    engine
        .set_vca_fader_db("vca_drums", f64::NEG_INFINITY)
        .map_err(|e| e.to_string())?;
    let kick = engine
        .evaluate_track("trk_kick")
        .map_err(|e| e.to_string())?;
    assert!(kick.silenced_by_neg_inf);
    assert_eq!(kick.effective_linear_gain, 0.0);
    Ok(())
}

#[test]
fn test_mute_solo_priority_policies_and_solo_safe() -> Result<(), String> {
    let mut engine = build_demo_engine().map_err(|e| e.to_string())?;
    engine
        .set_track_solo_safe("trk_snare", true)
        .map_err(|e| e.to_string())?;
    engine
        .set_vca_mute("vca_drums", true)
        .map_err(|e| e.to_string())?;
    engine
        .set_track_solo("trk_kick", true)
        .map_err(|e| e.to_string())?;

    let kick_self_wins = engine
        .evaluate_track("trk_kick")
        .map_err(|e| e.to_string())?;
    assert_eq!(kick_self_wins.audibility, AudibilityState::MutedByVca);
    assert_eq!(kick_self_wins.effective_linear_gain, 0.0);

    engine.set_priority_policy(MuteSoloPriorityPolicy::SoloOverridesVcaMute);
    let kick_solo_override = engine
        .evaluate_track("trk_kick")
        .map_err(|e| e.to_string())?;
    assert_eq!(
        kick_solo_override.audibility,
        AudibilityState::AudibleViaSolo
    );
    assert!(kick_solo_override.effective_linear_gain > 0.0);

    let snare_safe = engine
        .evaluate_track("trk_snare")
        .map_err(|e| e.to_string())?;
    assert_eq!(snare_safe.audibility, AudibilityState::AudibleViaSoloSafe);

    let shaker_suppressed = engine
        .evaluate_track("trk_shaker")
        .map_err(|e| e.to_string())?;
    assert_eq!(
        shaker_suppressed.audibility,
        AudibilityState::MutedByOtherSolo
    );

    engine
        .set_track_mute("trk_kick", true)
        .map_err(|e| e.to_string())?;
    let kick_self_muted = engine
        .evaluate_track("trk_kick")
        .map_err(|e| e.to_string())?;
    assert_eq!(kick_self_muted.audibility, AudibilityState::MutedBySelf);
    Ok(())
}

#[test]
fn test_group_link_relative_and_scaled_gain_and_mute() -> Result<(), String> {
    let mut engine = build_demo_engine().map_err(|e| e.to_string())?;
    let members: BTreeSet<String> = ["trk_kick".to_string(), "trk_snare".to_string()]
        .into_iter()
        .collect();
    engine
        .add_link_group(
            "grp_kit",
            "底鼓军鼓联动组",
            GroupLinkMode::ScaledDb { ratio: 0.5 },
            true,
            true,
            false,
            members,
        )
        .map_err(|e| e.to_string())?;

    let updated = engine
        .apply_group_gain_delta("grp_kit", 6.0)
        .map_err(|e| e.to_string())?;
    assert_eq!(updated.len(), 2);
    assert!((updated.get("trk_kick").copied().unwrap_or(0.0) - 2.0).abs() < 1e-9);
    assert!((updated.get("trk_snare").copied().unwrap_or(0.0) - 3.0).abs() < 1e-9);

    let muted_count = engine
        .apply_group_mute("grp_kit", true)
        .map_err(|e| e.to_string())?;
    assert_eq!(muted_count, 2);
    let snare = engine
        .evaluate_track("trk_snare")
        .map_err(|e| e.to_string())?;
    assert_eq!(snare.audibility, AudibilityState::MutedBySelf);
    Ok(())
}

#[test]
fn test_vca_spill_view_orders_and_mute_filter() -> Result<(), String> {
    let mut engine = build_demo_engine().map_err(|e| e.to_string())?;
    engine
        .set_track_mute("trk_snare", true)
        .map_err(|e| e.to_string())?;

    let bfs = engine
        .activate_spill(
            "vca_master",
            SpillOrderPolicy::TopologicalBreadthFirst,
            true,
            true,
            false,
        )
        .map_err(|e| e.to_string())?;
    assert_eq!(bfs.slots.len(), 6);
    assert_eq!(bfs.slots[0].kind, SpillEntityKind::MasterVca);
    assert_eq!(bfs.slots[0].entity_id, "vca_master");
    assert_eq!(bfs.slots[1].kind, SpillEntityKind::NestedVca);
    assert_eq!(bfs.slots[1].entity_id, "vca_drums");

    let filtered = engine
        .build_spill_view(
            "vca_master",
            SpillOrderPolicy::TrackOrderOnly,
            false,
            false,
            true,
        )
        .map_err(|e| e.to_string())?;
    let ids: Vec<&str> = filtered
        .slots
        .iter()
        .map(|s| s.entity_id.as_str())
        .collect();
    assert_eq!(ids, vec!["trk_kick", "trk_shaker"]);
    Ok(())
}

#[test]
fn test_trim_relative_touch_return_latch_and_absolute_switch() -> Result<(), String> {
    let mut engine = build_demo_engine().map_err(|e| e.to_string())?;
    engine
        .set_track_automation_point("trk_kick", 0, -2.0)
        .map_err(|e| e.to_string())?;
    engine
        .set_track_automation_point("trk_kick", 4000, -2.0)
        .map_err(|e| e.to_string())?;
    engine
        .set_track_return_time_ticks("trk_kick", 480)
        .map_err(|e| e.to_string())?;

    engine
        .set_track_write_mode("trk_kick", AutomationWriteMode::TrimTouch, 1000)
        .map_err(|e| e.to_string())?;
    engine
        .touch_track_fader("trk_kick", 1000, 3.0)
        .map_err(|e| e.to_string())?;
    engine
        .move_track_fader("trk_kick", 1500, 4.0)
        .map_err(|e| e.to_string())?;
    let returned = engine
        .release_track_fader("trk_kick", 1500)
        .map_err(|e| e.to_string())?;
    assert!(returned);

    let trim_lane = engine
        .track_trim_lane("trk_kick")
        .map_err(|e| e.to_string())?;
    assert!((trim_lane.evaluate_at(1500, 0.0) - 4.0).abs() < 1e-9);
    assert!((trim_lane.evaluate_at(1740, 0.0) - 2.0).abs() < 1e-9);
    assert!((trim_lane.evaluate_at(1980, 0.0) - 0.0).abs() < 1e-9);

    engine
        .set_track_write_mode("trk_kick", AutomationWriteMode::TrimLatch, 2000)
        .map_err(|e| e.to_string())?;
    engine
        .touch_track_fader("trk_kick", 2000, -1.5)
        .map_err(|e| e.to_string())?;
    let latch_released = engine
        .release_track_fader("trk_kick", 2200)
        .map_err(|e| e.to_string())?;
    assert!(!latch_released);

    engine
        .set_track_write_mode("trk_kick", AutomationWriteMode::WriteAbsolute, 2500)
        .map_err(|e| e.to_string())?;
    let auto = engine
        .track_automation("trk_kick")
        .map_err(|e| e.to_string())?;
    assert!((auto.evaluate_at(2500, 0.0) - (-3.5)).abs() < 1e-9);
    Ok(())
}

#[test]
fn test_coalesce_vca_to_members_preserves_unity_invariance() -> Result<(), String> {
    let mut engine = build_demo_engine().map_err(|e| e.to_string())?;
    engine
        .set_track_automation_point("trk_kick", 0, -2.0)
        .map_err(|e| e.to_string())?;
    engine
        .set_track_automation_point("trk_kick", 2000, 0.0)
        .map_err(|e| e.to_string())?;
    engine
        .set_vca_automation_point("vca_drums", 0, -3.0)
        .map_err(|e| e.to_string())?;
    engine
        .set_vca_automation_point("vca_drums", 1000, 4.0)
        .map_err(|e| e.to_string())?;
    engine
        .set_vca_automation_point("vca_drums", 2000, 2.0)
        .map_err(|e| e.to_string())?;

    let before_kick = engine
        .evaluate_track("trk_kick")
        .map_err(|e| e.to_string())?;

    let report = engine
        .coalesce_vca_to_members("vca_drums", true, 0.01)
        .map_err(|e| e.to_string())?;
    assert!(report.vca_reset_to_unity);
    assert!(report.unity_invariance_verified);
    assert_eq!(report.affected_tracks.len(), 3);
    assert!(
        (engine
            .vca_fader_db("vca_drums")
            .map_err(|e| e.to_string())?
            - 0.0)
            .abs()
            < 1e-9
    );

    let after_kick = engine
        .evaluate_track("trk_kick")
        .map_err(|e| e.to_string())?;
    assert!((before_kick.effective_gain_db - after_kick.effective_gain_db).abs() < 1e-9);

    let merged_auto = engine
        .track_automation("trk_kick")
        .map_err(|e| e.to_string())?;
    assert!((merged_auto.evaluate_at(0, 0.0) - (-5.0)).abs() < 1e-9);
    assert!((merged_auto.evaluate_at(1000, 0.0) - 3.0).abs() < 1e-9);
    assert!((merged_auto.evaluate_at(2000, 0.0) - 2.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn test_deterministic_snapshot_and_diagnostics() -> Result<(), String> {
    let engine_a = build_demo_engine().map_err(|e| e.to_string())?;
    let engine_b = build_demo_engine().map_err(|e| e.to_string())?;

    let snap_a = engine_a.snapshot().map_err(|e| e.to_string())?;
    let snap_b = engine_b.snapshot().map_err(|e| e.to_string())?;

    assert_eq!(snap_a.state_hash, snap_b.state_hash);
    assert_eq!(snap_a.diagnostics.vca_count, 3);
    assert_eq!(snap_a.diagnostics.track_count, 3);
    assert_eq!(snap_a.diagnostics.max_nesting_depth, 3);
    assert_eq!(snap_a.diagnostics.audible_track_count, 3);
    assert_eq!(snap_a.diagnostics.muted_track_count, 0);
    Ok(())
}
