use super::*;

fn setup_drums_state() -> VcaSpillMixerState {
    let mut state = VcaSpillMixerState::new();
    let _ = state.register_channel("vca_drums", "鼓组主控", ChannelRole::VcaMaster, 0.0);
    let _ = state.register_channel("ch_kick", "底鼓", ChannelRole::AudioTrack, -3.0);
    let _ = state.register_channel("ch_snare", "军鼓", ChannelRole::AudioTrack, -6.0);
    let _ = state.register_channel("ch_bass", "贝斯", ChannelRole::InstrumentTrack, -4.0);
    let _ = state.create_group("grp_drums", "鼓组", 0.0, VcaPolicy::default(), None);
    let _ = state.assign_member("grp_drums", "ch_kick");
    let _ = state.assign_member("grp_drums", "ch_snare");
    state
}

#[test]
fn test_relative_offset_fader_link() {
    let mut state = setup_drums_state();
    let snap = state
        .apply_operation(
            "grp_drums",
            FaderLinkOperation::MoveMasterDb { delta_db: -4.5 },
        )
        .ok();
    assert!(snap.is_some());
    if let Some(s) = snap {
        assert!((s.master_fader_db - (-4.5)).abs() < 1e-9);
        assert!((s.effective_members["ch_kick"] - (-7.5)).abs() < 1e-9);
        assert!((s.effective_members["ch_snare"] - (-10.5)).abs() < 1e-9);
    }
    assert!(state.validate_invariants().is_ok());
}

#[test]
fn test_absolute_follow_and_unity_trim_modes() {
    let mut state = setup_drums_state();
    assert!(
        state
            .set_group_link_mode("grp_drums", VcaLinkMode::AbsoluteFollow)
            .is_ok()
    );
    let _ = state.apply_operation(
        "grp_drums",
        FaderLinkOperation::SetMasterDb { target_db: -2.0 },
    );
    assert!(
        state
            .apply_operation(
                "grp_drums",
                FaderLinkOperation::SetMemberTrimDb {
                    channel_id: "ch_kick".to_owned(),
                    trim_db: 1.5,
                }
            )
            .is_ok()
    );
    let kick = state.channel("ch_kick");
    assert!(kick.is_some());
    if let Some(k) = kick {
        assert!((k.effective_fader_db - (-0.5)).abs() < 1e-9);
    }
    assert!(
        state
            .set_group_link_mode("grp_drums", VcaLinkMode::UnityTrim)
            .is_ok()
    );
    if let Some(k) = state.channel("ch_kick") {
        assert!((k.effective_fader_db - (-1.5)).abs() < 1e-9);
    }
}

#[test]
fn test_clamp_master_move_and_reject_invalid_set() {
    let mut state = setup_drums_state();
    let snap = state.apply_operation(
        "grp_drums",
        FaderLinkOperation::MoveMasterDb { delta_db: 40.0 },
    );
    assert!(snap.is_ok());
    if let Some(s) = snap.ok() {
        assert!((s.master_fader_db - 12.0).abs() < 1e-9);
        assert!((s.effective_members["ch_kick"] - 9.0).abs() < 1e-9);
    }
    let bad = state.apply_operation(
        "grp_drums",
        FaderLinkOperation::SetMasterDb { target_db: 25.0 },
    );
    assert!(matches!(bad, Err(VcaSpillError::InvalidGainRange { .. })));
    let bad_trim = state.apply_operation(
        "grp_drums",
        FaderLinkOperation::SetMemberTrimDb {
            channel_id: "ch_snare".to_owned(),
            trim_db: 30.0,
        },
    );
    assert!(matches!(
        bad_trim,
        Err(VcaSpillError::InvalidTrimOffset { .. })
    ));
}

#[test]
fn test_mute_and_solo_link_policies() {
    let mut state = VcaSpillMixerState::new();
    let mut policy = VcaPolicy::default();
    policy.mute_policy = MuteLinkPolicy::OverrideUnlessSoloed;
    policy.solo_policy = SoloLinkPolicy::MasterOnly;
    let _ = state.register_channel("ch_a", "通道甲", ChannelRole::AudioTrack, 0.0);
    let _ = state.register_channel("ch_b", "通道乙", ChannelRole::AudioTrack, 0.0);
    let _ = state.create_group("grp_vox", "人声", 0.0, policy, None);
    let _ = state.assign_member("grp_vox", "ch_a");
    let _ = state.assign_member("grp_vox", "ch_b");
    let _ = state.set_channel_solo("ch_a", true);
    let _ = state.apply_operation("grp_vox", FaderLinkOperation::SetMasterMute { muted: true });
    if let Some(a) = state.channel("ch_a") {
        assert!(!a.master_muted);
        assert!(!a.master_soloed);
    }
    if let Some(b) = state.channel("ch_b") {
        assert!(b.master_muted);
        assert!(!b.master_soloed);
    }
}

#[test]
fn test_spill_expand_nested_lock_and_collapse() {
    let mut state = setup_drums_state();
    let _ = state.register_channel("ch_oh", "吊顶麦", ChannelRole::AudioTrack, -8.0);
    let _ = state.create_group(
        "grp_cymbals",
        "镲片子组",
        0.0,
        VcaPolicy::default(),
        Some("grp_drums"),
    );
    let _ = state.assign_member("grp_cymbals", "ch_oh");

    let frame = state.expand_spill("grp_drums", true);
    assert!(frame.is_ok());
    if let Some(f) = frame.ok() {
        assert_eq!(f.depth, 1);
        assert_eq!(f.expanded_member_ids, vec!["ch_kick", "ch_oh", "ch_snare"]);
        assert_eq!(f.hidden_channel_ids, vec!["ch_bass"]);
    }
    let visible = state.visible_channels();
    assert_eq!(visible, vec!["ch_kick", "ch_oh", "ch_snare", "vca_drums"]);

    assert!(state.set_group_spill_lock("grp_drums", true).is_ok());
    let locked_err = state.collapse_spill_top();
    assert!(matches!(locked_err, Err(VcaSpillError::SpillLocked { .. })));

    state.collapse_all_spills();
    if let Some(g) = state.group("grp_drums") {
        assert_eq!(g.spill_state, SpillVisibilityState::Pinned);
    }
    if let Some(c) = state.group("grp_cymbals") {
        assert_eq!(c.spill_state, SpillVisibilityState::Collapsed);
    }

    assert!(state.set_group_spill_lock("grp_drums", false).is_ok());
    assert_eq!(
        state.collapse_spill_top().ok().as_deref(),
        Some("grp_drums")
    );
    assert!(matches!(
        state.collapse_spill_top(),
        Err(VcaSpillError::EmptySpillStack)
    ));
}

#[test]
fn test_member_uniqueness_and_vca_master_guard() {
    let mut state = setup_drums_state();
    let _ = state.create_group("grp_other", "其他", 0.0, VcaPolicy::default(), None);
    let dup = state.assign_member("grp_other", "ch_kick");
    assert!(matches!(dup, Err(VcaSpillError::MemberAlreadyBound { .. })));
    let master_err = state.assign_member("grp_other", "vca_drums");
    assert!(matches!(
        master_err,
        Err(VcaSpillError::LinkConflict { .. })
    ));
    assert!(state.remove_member("grp_drums", "ch_kick").is_ok());
    assert!(state.assign_member("grp_other", "ch_kick").is_ok());
    assert!(state.validate_invariants().is_ok());
}

#[test]
fn test_error_messages_are_chinese() {
    let err = VcaSpillError::EmptySpillStack;
    assert_eq!(err.to_string(), "当前没有可折叠的溢出展开编组");
    let err2 = VcaSpillError::CycleDetected {
        group_id: "g1".to_owned(),
    };
    assert!(err2.to_string().contains("环路"));
}

#[test]
fn test_depth_limit_and_member_limit_enforced() {
    let mut state = VcaSpillMixerState::new();
    let mut policy = VcaPolicy::default();
    policy.max_spill_depth = 1;
    policy.max_members_per_group = 1;
    let _ = state.register_channel("c1", "通道一", ChannelRole::AudioTrack, 0.0);
    let _ = state.register_channel("c2", "通道二", ChannelRole::AudioTrack, 0.0);
    assert!(
        state
            .create_group("g_root", "根组", 0.0, policy.clone(), None)
            .is_ok()
    );
    assert!(state.assign_member("g_root", "c1").is_ok());
    assert!(matches!(
        state.assign_member("g_root", "c2"),
        Err(VcaSpillError::GroupMemberLimitExceeded { .. })
    ));
    assert!(matches!(
        state.create_group("g_child", "子组", 0.0, policy, Some("g_root")),
        Err(VcaSpillError::NestedSpillDepthExceeded { .. })
    ));
}
