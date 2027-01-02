use super::{
    AutomationWriteMode, BooleanTargetAttribute, ClampRecoveryPolicy, ClipEditOperation, ClipId,
    ClipSpan, ConflictResolutionPolicy, FaderBounds, FaderLinkMode, GroupDomain, GroupId,
    GroupLinkPolicy, GroupMask, GroupPriority, GroupSlot, LinkAttribute, LinkAttributeMask,
    MatrixError, PhaseLockMode, SuspendReason, SuspendScope, SuspendToken, ToggleLinkBehavior,
    TrackGroupEditLinkMatrix, TrackId, max_group_slots, max_suspend_stack_depth,
};

fn must_ok<T, E: std::fmt::Display>(res: Result<T, E>) -> T {
    match res {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误：{}", err);
            loop {}
        }
    }
}

fn assert_approx(actual: f64, target: f64, eps: f64) {
    let diff = (actual - target).abs();
    assert!(
        diff <= eps,
        "浮点断言失败：实际值 {:.6}，目标值 {:.6}，误差 {:.6} > {:.6}",
        actual,
        target,
        diff,
        eps
    );
}

fn slot(idx: u8) -> GroupSlot {
    must_ok(GroupSlot::new(idx))
}

fn build_drum_matrix() -> TrackGroupEditLinkMatrix {
    let mut matrix = TrackGroupEditLinkMatrix::with_defaults();
    must_ok(matrix.register_track(TrackId(1), "底鼓".to_string(), 0.0));
    must_ok(matrix.register_track(TrackId(2), "军鼓".to_string(), 8.0));
    must_ok(matrix.register_track(TrackId(3), "吊麦左".to_string(), -140.0));
    must_ok(matrix.register_track(TrackId(4), "贝斯".to_string(), -6.0));
    must_ok(matrix.register_group(
        GroupId(10),
        slot(0),
        "鼓组总控".to_string(),
        GroupLinkPolicy::edit_and_mix_phase_locked(100),
    ));
    must_ok(matrix.assign_track_to_group(TrackId(1), GroupId(10)));
    must_ok(matrix.assign_track_to_group(TrackId(2), GroupId(10)));
    must_ok(matrix.assign_track_to_group(TrackId(3), GroupId(10)));
    matrix
}

#[test]
fn group_bitmask_and_slot_bounds_invariants() {
    assert_eq!(max_group_slots(), 64);
    assert!(matches!(
        GroupSlot::new(64),
        Err(MatrixError::GroupSlotOutOfRange {
            slot: 64,
            limit: 64
        })
    ));
    let mut mask_a = GroupMask::empty();
    assert!(mask_a.is_empty());
    assert_eq!(mask_a.lowest_slot(), None);
    mask_a.insert(slot(3));
    mask_a.insert(slot(63));
    assert_eq!(mask_a.count(), 2);
    assert!(mask_a.contains(slot(3)));
    assert!(mask_a.contains(slot(63)));
    assert_eq!(mask_a.lowest_slot(), Some(slot(3)));

    let mut mask_b = GroupMask::empty();
    mask_b.insert(slot(3));
    mask_b.insert(slot(12));
    assert_eq!(mask_a.intersection(mask_b).raw(), slot(3).bit());
    assert_eq!(mask_a.union(mask_b).count(), 3);
    assert_eq!(mask_a.difference(mask_b).raw(), slot(63).bit());
    assert_eq!(mask_a.slots(), vec![slot(3), slot(63)]);
    mask_a.remove(slot(3));
    assert_eq!(mask_a.lowest_slot(), Some(slot(63)));
}

#[test]
fn fader_relative_db_ceiling_floor_clamp_and_shadow_recovery() {
    let mut matrix = build_drum_matrix();
    let sid = must_ok(matrix.begin_fader_gesture(TrackId(1)));

    let step1 = must_ok(matrix.step_fader_gesture(sid, 8.0));
    assert_approx(step1.applied_leader_db, 8.0, 1e-6);
    let snare_s1 = &step1.results[&TrackId(2)];
    assert_approx(snare_s1.new_db, 12.0, 1e-6);
    assert_approx(snare_s1.virtual_db, 16.0, 1e-6);
    assert!(snare_s1.clamped_ceiling);
    assert_approx(snare_s1.residual_overflow_db, 4.0, 1e-6);

    let step2 = must_ok(matrix.step_fader_gesture(sid, -3.0));
    let snare_s2 = &step2.results[&TrackId(2)];
    assert_approx(snare_s2.new_db, 12.0, 1e-6);
    assert_approx(snare_s2.virtual_db, 13.0, 1e-6);
    assert!(snare_s2.clamped_ceiling);
    assert!(!snare_s2.recovered_from_clamp);

    let step3 = must_ok(matrix.step_fader_gesture(sid, -5.0));
    let snare_s3 = &step3.results[&TrackId(2)];
    assert_approx(snare_s3.new_db, 8.0, 1e-6);
    assert!(!snare_s3.clamped_ceiling);
    assert!(snare_s3.recovered_from_clamp);

    let step4 = must_ok(matrix.step_fader_gesture(sid, -10.0));
    let oh_s4 = &step4.results[&TrackId(3)];
    assert_approx(oh_s4.new_db, -144.0, 1e-6);
    assert!(oh_s4.clamped_floor);
    assert_approx(oh_s4.residual_underflow_db, 6.0, 1e-6);

    let step5 = must_ok(matrix.step_fader_gesture(sid, 10.0));
    let oh_s5 = &step5.results[&TrackId(3)];
    assert_approx(oh_s5.new_db, -140.0, 1e-6);
    assert!(!oh_s5.clamped_floor);
    assert!(oh_s5.recovered_from_clamp);

    must_ok(matrix.commit_fader_gesture(sid));
    assert_approx(
        matrix.track(TrackId(1)).map_or(99.0, |t| t.fader_db),
        0.0,
        1e-6,
    );
    assert_approx(
        matrix.track(TrackId(2)).map_or(99.0, |t| t.fader_db),
        8.0,
        1e-6,
    );
    assert_approx(
        matrix.track(TrackId(3)).map_or(99.0, |t| t.fader_db),
        -140.0,
        1e-6,
    );
}

#[test]
fn fader_gesture_rollback_and_immediate_clamp_mode() {
    let mut matrix = build_drum_matrix();
    let mut policy = GroupLinkPolicy::mix_group(100);
    policy.clamp_recovery = ClampRecoveryPolicy::ImmediateStepClamp;
    must_ok(matrix.update_group_policy(GroupId(10), policy));

    let sid = must_ok(matrix.begin_fader_gesture(TrackId(1)));
    assert!(matches!(
        matrix.begin_fader_gesture(TrackId(1)),
        Err(MatrixError::FaderGestureAlreadyActive(_))
    ));
    assert!(matches!(
        matrix.step_fader_gesture(sid + 99, 1.0),
        Err(MatrixError::FaderGestureSessionMismatch { .. })
    ));

    let s1 = must_ok(matrix.step_fader_gesture(sid, 10.0));
    assert_approx(s1.results[&TrackId(2)].new_db, 12.0, 1e-6);
    let s2 = must_ok(matrix.step_fader_gesture(sid, -2.0));
    assert_approx(s2.results[&TrackId(2)].new_db, 10.0, 1e-6);

    must_ok(matrix.rollback_fader_gesture(sid));
    assert_approx(
        matrix.track(TrackId(1)).map_or(99.0, |t| t.fader_db),
        0.0,
        1e-6,
    );
    assert_approx(
        matrix.track(TrackId(2)).map_or(99.0, |t| t.fader_db),
        8.0,
        1e-6,
    );
}

#[test]
fn fader_proportional_taper_and_absolute_match_modes() {
    let mut matrix = build_drum_matrix();
    let mut prop_policy = GroupLinkPolicy::mix_group(50);
    prop_policy.fader_mode = FaderLinkMode::ProportionalTaper;
    must_ok(matrix.update_group_policy(GroupId(10), prop_policy));

    let rep_prop = must_ok(matrix.apply_fader_delta_once(TrackId(1), -12.0));
    assert!(rep_prop.results[&TrackId(2)].new_db < 8.0);
    assert!(rep_prop.results[&TrackId(2)].new_db > -12.0);

    let mut abs_policy = GroupLinkPolicy::mix_group(50);
    abs_policy.fader_mode = FaderLinkMode::AbsoluteMatch;
    must_ok(matrix.update_group_policy(GroupId(10), abs_policy));
    let rep_abs = must_ok(matrix.apply_fader_delta_once(TrackId(1), 6.0));
    assert_approx(rep_abs.results[&TrackId(2)].new_db, -6.0, 1e-6);
    assert_approx(rep_abs.results[&TrackId(3)].new_db, -6.0, 1e-6);
}

#[test]
fn granular_toggle_attributes_solo_safe_and_automation() {
    let mut matrix = build_drum_matrix();
    must_ok(matrix.set_track_solo_safe(TrackId(3), true));

    let mute_rep =
        must_ok(matrix.propagate_boolean_toggle(TrackId(1), BooleanTargetAttribute::Mute, true));
    assert!(mute_rep.outcomes[&TrackId(1)].new_value);
    assert!(mute_rep.outcomes[&TrackId(2)].new_value);
    assert!(!mute_rep.outcomes[&TrackId(3)].new_value);
    assert!(mute_rep.outcomes[&TrackId(3)].skipped_solo_safe);

    let mut inv_policy = GroupLinkPolicy::edit_and_mix_phase_locked(100);
    inv_policy.toggle_behavior = ToggleLinkBehavior::RelativeInvert;
    inv_policy.enabled_attrs = inv_policy.enabled_attrs.with(LinkAttribute::AutomationMode);
    must_ok(matrix.update_group_policy(GroupId(10), inv_policy));

    let arm_rep = must_ok(matrix.propagate_boolean_toggle(
        TrackId(1),
        BooleanTargetAttribute::RecordArm,
        true,
    ));
    assert!(arm_rep.outcomes[&TrackId(2)].new_value);

    let (auto_map, _conflicts) =
        must_ok(matrix.propagate_automation_mode(TrackId(1), AutomationWriteMode::Touch));
    assert_eq!(auto_map.len(), 3);
    assert_eq!(auto_map[&TrackId(2)], AutomationWriteMode::Touch);
}

#[test]
fn clip_selection_edit_offset_and_phase_lock_arbitration() {
    let mut matrix = build_drum_matrix();
    must_ok(matrix.register_clip(must_ok(ClipSpan::new(ClipId(101), TrackId(1), 1000, 4000))));
    must_ok(matrix.register_clip(must_ok(ClipSpan::new(ClipId(102), TrackId(2), 1000, 4000))));
    must_ok(matrix.register_clip(must_ok(ClipSpan::new(ClipId(103), TrackId(3), 500, 4500))));

    let sel_rep = must_ok(matrix.apply_clip_edit_sync(
        ClipId(101),
        ClipEditOperation::SetSelection { selected: true },
    ));
    assert_eq!(sel_rep.outcomes.len(), 3);
    assert!(sel_rep.outcomes[&ClipId(102)].new_selected);

    let move_rep = must_ok(matrix.apply_clip_edit_sync(
        ClipId(101),
        ClipEditOperation::MoveDelta {
            delta_samples: -800,
        },
    ));
    assert!(move_rep.clamped_for_phase_lock);
    assert_eq!(move_rep.effective_delta_samples, -500);
    assert_eq!(move_rep.outcomes[&ClipId(101)].new_start_samples, 500);
    assert_eq!(move_rep.outcomes[&ClipId(102)].new_start_samples, 500);
    assert_eq!(move_rep.outcomes[&ClipId(103)].new_start_samples, 0);

    let trim_rep = must_ok(matrix.apply_clip_edit_sync(
        ClipId(101),
        ClipEditOperation::TrimTail {
            delta_samples: -200,
        },
    ));
    assert_eq!(trim_rep.outcomes[&ClipId(101)].new_length_samples, 3800);
    assert_eq!(trim_rep.outcomes[&ClipId(102)].new_length_samples, 3800);

    let mut reject_policy = GroupLinkPolicy::edit_and_mix_phase_locked(100);
    reject_policy.phase_lock_mode = PhaseLockMode::RejectOnBoundary;
    must_ok(matrix.update_group_policy(GroupId(10), reject_policy));
    assert!(matches!(
        matrix.apply_clip_edit_sync(
            ClipId(101),
            ClipEditOperation::MoveDelta {
                delta_samples: -100,
            },
        ),
        Err(MatrixError::PhaseLockBoundaryRejected {
            group_id: GroupId(10),
            blocking_clip: ClipId(103),
            blocking_track: TrackId(3),
            requested_delta: -100,
        })
    ));

    let audit = must_ok(matrix.audit_group_phase_alignment(GroupId(10)));
    assert_eq!(audit.max_skew_samples, 500);
    assert!(!audit.within_tolerance);
}

#[test]
fn multi_group_intersection_conflict_policies() {
    let mut matrix = build_drum_matrix();
    let mut close_mics = GroupLinkPolicy::mix_group(200);
    close_mics.fader_mode = FaderLinkMode::AbsoluteMatch;
    must_ok(matrix.register_group(GroupId(20), slot(1), "近讲麦".to_string(), close_mics));
    must_ok(matrix.assign_track_to_group(TrackId(1), GroupId(20)));
    must_ok(matrix.assign_track_to_group(TrackId(2), GroupId(20)));
    assert_eq!(
        must_ok(matrix.shared_groups(TrackId(1), TrackId(2))),
        vec![GroupId(10), GroupId(20)]
    );

    matrix.set_conflict_policy(ConflictResolutionPolicy::HighestPriorityWins);
    let rep_prio = must_ok(matrix.apply_fader_delta_once(TrackId(1), -4.0));
    assert_eq!(
        rep_prio.results[&TrackId(2)].winning_group,
        Some(GroupId(20))
    );
    assert_approx(rep_prio.results[&TrackId(2)].new_db, -4.0, 1e-6);
    assert_eq!(rep_prio.conflicts.len(), 1);
    assert!(rep_prio.conflicts[0].policy_mismatch_detected);

    must_ok(matrix.set_track_primary_group(TrackId(1), Some(GroupId(10))));
    matrix.set_conflict_policy(ConflictResolutionPolicy::LeaderPrimaryGroupWins);
    let rep_primary = must_ok(matrix.apply_fader_delta_once(TrackId(1), 2.0));
    assert_eq!(
        rep_primary.results[&TrackId(2)].winning_group,
        Some(GroupId(10))
    );

    matrix.set_conflict_policy(ConflictResolutionPolicy::MostSpecificGroupWins);
    let rep_spec = must_ok(matrix.apply_fader_delta_once(TrackId(1), 1.0));
    assert_eq!(
        rep_spec.results[&TrackId(2)].winning_group,
        Some(GroupId(20))
    );

    matrix.set_conflict_policy(ConflictResolutionPolicy::RejectAmbiguousIntersection);
    assert!(matches!(
        matrix.apply_fader_delta_once(TrackId(1), 1.0),
        Err(MatrixError::AmbiguousGroupIntersection {
            leader_track: TrackId(1),
            follower_track: TrackId(2),
            attribute: LinkAttribute::VolumeFader,
            ..
        })
    ));
}

#[test]
fn global_single_group_and_track_suspend_stack_arbitration() {
    let mut matrix = build_drum_matrix();
    let mut master_policy = GroupLinkPolicy::mix_group(300);
    master_policy.domain = GroupDomain::MasterControl;
    master_policy.follow_global_suspend = false;
    must_ok(matrix.register_group(GroupId(30), slot(2), "总控母线".to_string(), master_policy));
    must_ok(matrix.assign_track_to_group(TrackId(1), GroupId(30)));
    must_ok(matrix.assign_track_to_group(TrackId(4), GroupId(30)));

    let tok_single = must_ok(matrix.push_suspend(
        SuspendScope::SingleGroup(GroupId(10)),
        SuspendReason::SoloAuditInspection,
    ));
    let tok_global = must_ok(matrix.push_suspend(
        SuspendScope::GlobalAllGroups,
        SuspendReason::UserClutchShortcut,
    ));

    let eval_g10 =
        must_ok(matrix.evaluate_suspension(GroupId(10), TrackId(2), LinkAttribute::VolumeFader));
    assert!(eval_g10.suspended);
    assert_eq!(eval_g10.blocking_tokens.len(), 2);

    let eval_g30 =
        must_ok(matrix.evaluate_suspension(GroupId(30), TrackId(4), LinkAttribute::VolumeFader));
    assert!(!eval_g30.suspended);
    assert!(eval_g30.bypassed_by_global_ignore);

    let rep_global = must_ok(matrix.apply_fader_delta_once(TrackId(1), -3.0));
    assert!(!rep_global.results.contains_key(&TrackId(2)));
    assert!(rep_global.results.contains_key(&TrackId(4)));

    must_ok(matrix.release_suspend_token(tok_global));
    let eval_after =
        must_ok(matrix.evaluate_suspension(GroupId(10), TrackId(2), LinkAttribute::VolumeFader));
    assert!(eval_after.suspended);
    assert_eq!(eval_after.blocking_tokens, vec![tok_single]);

    let tok_bypass = must_ok(matrix.push_suspend(
        SuspendScope::TrackTemporaryBypass(TrackId(1)),
        SuspendReason::AltFineTrimGesture,
    ));
    let rep_bypass = must_ok(matrix.apply_fader_delta_once(TrackId(1), 1.0));
    assert_eq!(rep_bypass.results.len(), 1);
    must_ok(matrix.release_suspend_token(tok_bypass));
    assert!(matrix.pop_latest_suspend().is_some());
    assert_eq!(matrix.clear_all_suspends(), 0);
}

#[test]
fn suspend_stack_overflow_health_and_chinese_error_messages() {
    let mut matrix = build_drum_matrix();
    for _ in 0..max_suspend_stack_depth() {
        must_ok(matrix.push_suspend(
            SuspendScope::AttributeMask(LinkAttributeMask::from_attr(LinkAttribute::Mute)),
            SuspendReason::AutomationTrimPass,
        ));
    }
    let overflow_err = matrix.push_suspend(
        SuspendScope::GlobalAllGroups,
        SuspendReason::UserClutchShortcut,
    );
    assert!(matches!(
        overflow_err,
        Err(MatrixError::SuspendStackOverflow { .. })
    ));
    if let Err(err) = overflow_err {
        assert!(err.to_string().contains("临时暂停栈深度已达上限"));
    }

    assert!(matches!(
        matrix.release_suspend_token(SuspendToken(99999)),
        Err(MatrixError::SuspendTokenNotFound(SuspendToken(99999)))
    ));
    assert!(FaderBounds::new(12.0, -10.0, 0.0).is_err());
    assert!(
        matrix
            .set_track_primary_group(TrackId(4), Some(GroupId(10)))
            .is_err()
    );
    matrix.set_min_clip_samples(16);
    must_ok(matrix.set_group_enabled(GroupId(10), false));
    assert!(matrix.group(GroupId(10)).is_some_and(|g| !g.enabled));
    assert!(matrix.clip(ClipId(999)).is_none());

    let health = matrix.verify_health();
    assert!(health.invariant_violations.is_empty());
    assert_eq!(health.track_count, 4);
    assert_eq!(health.group_count, 1);
    assert_eq!(health.suspended_group_count, 1);
    assert_eq!(health.phase_locked_group_count, 1);
    assert_eq!(health.suspend_stack_depth, max_suspend_stack_depth());
    assert!(!health.active_fader_gesture);

    must_ok(matrix.remove_track_from_group(TrackId(2), GroupId(10)));
    assert!(matrix.verify_health().invariant_violations.is_empty());
    let _ = GroupPriority(1);
    let _ = GroupLinkPolicy::edit_group(10, true);
    let _ = GroupLinkPolicy::edit_group(10, false);
    let _ = LinkAttributeMask::full()
        .without(LinkAttribute::Pan)
        .count();
}
