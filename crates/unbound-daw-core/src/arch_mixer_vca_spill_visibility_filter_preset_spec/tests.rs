use super::*;

fn setup_studio_session() -> MixerSpillCoordinator {
    let mut ctrl = MixerSpillCoordinator::new();

    let mut kick = TrackChannel::new("trk_kick", "底鼓 Kick", TrackRole::Audio, 1);
    kick.color_tag = String::from("红");
    kick.gain_tenths_db = -30;
    kick.flags.insert(TrackFlag::HasInserts);

    let mut snare = TrackChannel::new("trk_snare", "军鼓 Snare", TrackRole::Audio, 2);
    snare.color_tag = String::from("红");
    snare.gain_tenths_db = -60;
    snare.flags.insert(TrackFlag::Muted);

    let mut bass = TrackChannel::new("trk_bass", "贝斯 Bass", TrackRole::Instrument, 3);
    bass.color_tag = String::from("蓝");
    bass.gain_tenths_db = -15;
    bass.flags.insert(TrackFlag::Armed);
    bass.flags.insert(TrackFlag::AutomationActive);

    let mut vocal = TrackChannel::new("trk_vocal", "主唱 Vocal", TrackRole::Audio, 4);
    vocal.color_tag = String::from("金");
    vocal.gain_tenths_db = 0;
    vocal.flags.insert(TrackFlag::Soloed);
    vocal.pinned = true;

    let mut fx_rev = TrackChannel::new("trk_rev", "混响返回", TrackRole::EffectsReturn, 5);
    fx_rev.color_tag = String::from("紫");
    fx_rev.gain_tenths_db = -120;
    fx_rev.locked_visible = true;

    let drum_vca_master = TrackChannel::new("vca_trk_drums", "鼓组 VCA", TrackRole::VcaMaster, 6);
    let rhythm_vca_master =
        TrackChannel::new("vca_trk_rhythm", "节奏组 VCA", TrackRole::VcaMaster, 7);
    let master = TrackChannel::new("trk_master", "总输出", TrackRole::Master, 8);

    assert!(ctrl.register_track(kick).is_ok());
    assert!(ctrl.register_track(snare).is_ok());
    assert!(ctrl.register_track(bass).is_ok());
    assert!(ctrl.register_track(vocal).is_ok());
    assert!(ctrl.register_track(fx_rev).is_ok());
    assert!(ctrl.register_track(drum_vca_master).is_ok());
    assert!(ctrl.register_track(rhythm_vca_master).is_ok());
    assert!(ctrl.register_track(master).is_ok());

    let mut drum_members = BTreeSet::new();
    drum_members.insert(String::from("trk_kick"));
    drum_members.insert(String::from("trk_snare"));
    let drum_vca = VcaGroup {
        id: String::from("vca_drums"),
        label: String::from("鼓组控制"),
        master_track_id: String::from("vca_trk_drums"),
        member_track_ids: drum_members,
        nested_child_vca_ids: BTreeSet::new(),
        default_mode: SpillMode::Exclusive,
        default_sort: SpillSortOrder::ConsoleOrder,
        include_master_strip: true,
    };
    assert!(ctrl.register_vca_group(drum_vca).is_ok());

    let mut rhythm_members = BTreeSet::new();
    rhythm_members.insert(String::from("trk_bass"));
    let mut nested = BTreeSet::new();
    nested.insert(String::from("vca_drums"));
    let rhythm_vca = VcaGroup {
        id: String::from("vca_rhythm"),
        label: String::from("节奏控制"),
        master_track_id: String::from("vca_trk_rhythm"),
        member_track_ids: rhythm_members,
        nested_child_vca_ids: nested,
        default_mode: SpillMode::Nested,
        default_sort: SpillSortOrder::ConsoleOrder,
        include_master_strip: true,
    };
    assert!(ctrl.register_vca_group(rhythm_vca).is_ok());

    ctrl
}

#[test]
fn exclusive_and_nested_spill_visibility() {
    let mut ctrl = setup_studio_session();
    let plan = ctrl.enter_spill(
        "vca_drums",
        SpillMode::Exclusive,
        SpillSortOrder::ConsoleOrder,
    );
    assert!(plan.is_ok());
    let plan = match plan {
        Ok(p) => p,
        Err(_) => return,
    };
    assert_eq!(plan.spill_depth, 1);
    assert!(plan.visible_track_ids.contains(&String::from("trk_kick")));
    assert!(plan.visible_track_ids.contains(&String::from("trk_snare")));
    assert!(
        plan.visible_track_ids
            .contains(&String::from("vca_trk_drums"))
    );
    assert!(plan.visible_track_ids.contains(&String::from("trk_vocal")));
    assert!(plan.visible_track_ids.contains(&String::from("trk_rev")));
    assert!(plan.visible_track_ids.contains(&String::from("trk_master")));
    assert!(!plan.visible_track_ids.contains(&String::from("trk_bass")));

    let nested_plan = ctrl.enter_spill("vca_rhythm", SpillMode::Nested, SpillSortOrder::MemberName);
    assert!(nested_plan.is_ok());
    let nested_plan = match nested_plan {
        Ok(p) => p,
        Err(_) => return,
    };
    assert_eq!(nested_plan.spill_depth, 2);
    assert!(
        nested_plan
            .visible_track_ids
            .contains(&String::from("trk_bass"))
    );
    assert!(
        nested_plan
            .visible_track_ids
            .contains(&String::from("trk_kick"))
    );
    assert!(
        nested_plan
            .visible_track_ids
            .contains(&String::from("trk_snare"))
    );

    let restored = ctrl.exit_spill();
    assert!(restored.is_ok());
    let restored = match restored {
        Ok(p) => p,
        Err(_) => return,
    };
    assert_eq!(restored.spill_depth, 1);
    assert!(
        !restored
            .visible_track_ids
            .contains(&String::from("trk_bass"))
    );
}

#[test]
fn additive_spill_and_gain_sort_order() {
    let mut ctrl = setup_studio_session();
    let _ = ctrl.enter_spill(
        "vca_drums",
        SpillMode::Exclusive,
        SpillSortOrder::ConsoleOrder,
    );
    let plan = ctrl.enter_spill(
        "vca_rhythm",
        SpillMode::Additive,
        SpillSortOrder::GainDescending,
    );
    assert!(plan.is_ok());
    let plan = match plan {
        Ok(p) => p,
        Err(_) => return,
    };
    assert!(plan.visible_track_ids.contains(&String::from("trk_kick")));
    assert!(plan.visible_track_ids.contains(&String::from("trk_bass")));
    let bass_pos = plan
        .visible_track_ids
        .iter()
        .position(|id| id == "trk_bass");
    let snare_pos = plan
        .visible_track_ids
        .iter()
        .position(|id| id == "trk_snare");
    assert!(bass_pos < snare_pos);
}

#[test]
fn builtin_presets_filter_and_immutability() {
    let mut ctrl = setup_studio_session();
    let added = ctrl.register_builtin_presets();
    assert_eq!(added, Ok(7));
    let added_again = ctrl.register_builtin_presets();
    assert_eq!(added_again, Ok(0));

    let plan = ctrl.apply_preset("builtin.muted");
    assert!(plan.is_ok());
    let plan = match plan {
        Ok(p) => p,
        Err(_) => return,
    };
    assert!(plan.visible_track_ids.contains(&String::from("trk_snare")));
    assert!(!plan.visible_track_ids.contains(&String::from("trk_kick")));

    let rm_err = ctrl.remove_preset("builtin.muted");
    assert_eq!(
        rm_err,
        Err(VcaSpillError::BuiltinPresetImmutable {
            preset_id: String::from("builtin.muted"),
        })
    );
    if let Err(err) = rm_err {
        assert!(err.to_string().contains("内置筛选预设不可修改或删除"));
    }
}

#[test]
fn custom_preset_rules_any_and_all_logic() {
    let mut ctrl = setup_studio_session();
    let mut colors = BTreeSet::new();
    colors.insert(String::from("红"));
    let preset = VisibilityPreset {
        id: String::from("preset.red_loud"),
        name: String::from("红色且高增益轨道"),
        category: String::from("自定义"),
        builtin: false,
        logic: FilterLogic::All,
        rules: vec![
            FilterRule::ColorTagIn(colors),
            FilterRule::GainRangeDb {
                min_tenths_db: -40,
                max_tenths_db: 0,
            },
        ],
        always_show_pinned: false,
        always_show_master: false,
        respect_locked_visible: false,
        default_spill_vca_id: Some(String::from("vca_drums")),
        default_spill_mode: SpillMode::Exclusive,
    };
    assert!(ctrl.register_preset(preset).is_ok());
    let plan = ctrl.apply_preset("preset.red_loud");
    assert!(plan.is_ok());
    let plan = match plan {
        Ok(p) => p,
        Err(_) => return,
    };
    assert_eq!(plan.visible_track_ids, vec![String::from("trk_kick")]);

    let any_preset = VisibilityPreset {
        id: String::from("preset.vocal_or_bass"),
        name: String::from("主唱或贝斯"),
        category: String::from("自定义"),
        builtin: false,
        logic: FilterLogic::Any,
        rules: vec![
            FilterRule::NameContains(String::from("vocal")),
            FilterRule::VcaMemberOf(String::from("vca_rhythm")),
        ],
        always_show_pinned: false,
        always_show_master: false,
        respect_locked_visible: false,
        default_spill_vca_id: None,
        default_spill_mode: SpillMode::Exclusive,
    };
    assert!(ctrl.register_preset(any_preset).is_ok());
    let plan_any = ctrl.apply_preset("preset.vocal_or_bass");
    assert!(plan_any.is_ok());
    let plan_any = match plan_any {
        Ok(p) => p,
        Err(_) => return,
    };
    assert_eq!(
        plan_any.visible_track_ids,
        vec![String::from("trk_bass"), String::from("trk_vocal")]
    );
}

#[test]
fn cycle_detection_and_self_nesting_rejected() {
    let mut ctrl = setup_studio_session();
    let err_self = ctrl.link_nested_vca("vca_drums", "vca_drums");
    assert_eq!(
        err_self,
        Err(VcaSpillError::SelfNestingForbidden {
            vca_id: String::from("vca_drums"),
        })
    );

    let err_cycle = ctrl.link_nested_vca("vca_drums", "vca_rhythm");
    assert!(matches!(
        err_cycle,
        Err(VcaSpillError::VcaCycleDetected { .. })
    ));
    if let Err(err) = err_cycle {
        assert!(err.to_string().contains("循环引用"));
    }
}

#[test]
fn track_removal_and_vca_master_guard() {
    let mut ctrl = setup_studio_session();
    let err_master = ctrl.remove_track("vca_trk_drums");
    assert!(matches!(
        err_master,
        Err(VcaSpillError::TrackStillReferencedByVca { .. })
    ));

    let removed = ctrl.remove_track("trk_snare");
    assert!(removed.is_ok());
    let members = ctrl.collect_vca_members("vca_drums", false);
    assert!(members.is_ok());
    if let Ok(set) = members {
        assert!(!set.contains("trk_snare"));
    }
}

#[test]
fn snapshot_restore_diff_and_digest_determinism() {
    let mut ctrl = setup_studio_session();
    let _ = ctrl.register_builtin_presets();
    let before = ctrl.evaluate_plan();
    assert!(ctrl.save_snapshot("snap_default").is_ok());

    let after = ctrl.enter_spill("vca_drums", SpillMode::Exclusive, SpillSortOrder::TrackRole);
    assert!(after.is_ok());
    let after = match after {
        Ok(p) => p,
        Err(_) => return,
    };
    let diff = MixerSpillCoordinator::diff_plans(&before, &after);
    assert!(diff.newly_shown.is_empty());
    assert!(diff.newly_hidden.contains(&String::from("trk_bass")));

    let restored = ctrl.restore_snapshot("snap_default");
    assert!(restored.is_ok());
    let restored = match restored {
        Ok(p) => p,
        Err(_) => return,
    };
    assert_eq!(restored.summary_digest, before.summary_digest);
    assert_eq!(restored.visible_track_ids, before.visible_track_ids);
}

#[test]
fn validation_limits_and_audit_report() {
    assert_eq!(
        MixerSpillCoordinator::with_limits(0, 1, 1, 1).err(),
        Some(VcaSpillError::InvalidLimit {
            field: String::from("轨道上限"),
        })
    );

    let mut ctrl = setup_studio_session();
    let invalid_preset = VisibilityPreset {
        id: String::from("preset.bad_gain"),
        name: String::from("非法增益区间"),
        category: String::from("测试"),
        builtin: false,
        logic: FilterLogic::All,
        rules: vec![FilterRule::GainRangeDb {
            min_tenths_db: 60,
            max_tenths_db: -60,
        }],
        always_show_pinned: true,
        always_show_master: true,
        respect_locked_visible: true,
        default_spill_vca_id: None,
        default_spill_mode: SpillMode::Exclusive,
    };
    assert_eq!(
        ctrl.register_preset(invalid_preset),
        Err(VcaSpillError::InvalidGainRange {
            min_tenths_db: 60,
            max_tenths_db: -60,
        })
    );

    let report = ctrl.audit();
    assert!(report.healthy);
    assert_eq!(report.track_count, 8);
    assert_eq!(report.vca_count, 2);
    assert_eq!(report.max_observed_depth, 2);

    assert!(ctrl.clear_spills().active_vca_ids.is_empty());
    assert_eq!(ctrl.exit_spill(), Err(VcaSpillError::SpillStackEmpty));
}

#[test]
fn user_hidden_respects_pin_and_lock() {
    let mut ctrl = setup_studio_session();
    assert!(
        ctrl.set_track_flag("trk_kick", TrackFlag::HiddenByUser, true)
            .is_ok()
    );
    assert!(
        ctrl.set_track_flag("trk_vocal", TrackFlag::HiddenByUser, true)
            .is_ok()
    );
    assert!(
        ctrl.set_track_flag("trk_rev", TrackFlag::HiddenByUser, true)
            .is_ok()
    );

    let plan = ctrl.evaluate_plan();
    assert!(!plan.visible_track_ids.contains(&String::from("trk_kick")));
    assert!(plan.visible_track_ids.contains(&String::from("trk_vocal")));
    assert!(plan.visible_track_ids.contains(&String::from("trk_rev")));
}

#[test]
fn assign_and_unassign_updates_parents() {
    let mut ctrl = setup_studio_session();
    assert!(ctrl.assign_track_to_vca("vca_rhythm", "trk_kick").is_ok());
    if let Some(track) = ctrl.track("trk_kick") {
        assert!(track.vca_parents.contains("vca_rhythm"));
    }
    assert!(
        ctrl.unassign_track_from_vca("vca_rhythm", "trk_kick")
            .is_ok()
    );
    if let Some(track) = ctrl.track("trk_kick") {
        assert!(!track.vca_parents.contains("vca_rhythm"));
    }
}

#[test]
fn role_labels_are_simplified_chinese() {
    assert_eq!(TrackRole::Audio.label_zh(), "音频轨");
    assert_eq!(TrackRole::VcaMaster.label_zh(), "VCA 主控");
    assert_eq!(TrackRole::Master.label_zh(), "总输出");
    assert_eq!(TrackRole::EffectsReturn.label_zh(), "效果返回");
}

#[test]
fn overlay_mode_preserves_pinned_when_preset_hides_them() {
    let mut ctrl = setup_studio_session();
    let mut ids = BTreeSet::new();
    ids.insert(String::from("trk_kick"));
    let preset = VisibilityPreset {
        id: String::from("preset.kick_only"),
        name: String::from("仅底鼓"),
        category: String::from("自定义"),
        builtin: false,
        logic: FilterLogic::All,
        rules: vec![FilterRule::TrackIdIn(ids)],
        always_show_pinned: false,
        always_show_master: false,
        respect_locked_visible: false,
        default_spill_vca_id: None,
        default_spill_mode: SpillMode::Overlay,
    };
    assert!(ctrl.register_preset(preset).is_ok());
    assert!(ctrl.apply_preset("preset.kick_only").is_ok());
    let plan = ctrl.enter_spill(
        "vca_drums",
        SpillMode::Overlay,
        SpillSortOrder::ConsoleOrder,
    );
    assert!(plan.is_ok());
    let plan = match plan {
        Ok(p) => p,
        Err(_) => return,
    };
    assert!(plan.visible_track_ids.contains(&String::from("trk_vocal")));
    assert!(plan.visible_track_ids.contains(&String::from("trk_kick")));
    assert!(!plan.visible_track_ids.contains(&String::from("trk_snare")));
}

#[test]
fn capacity_limit_enforced() {
    let mut ctrl = match MixerSpillCoordinator::with_limits(1, 1, 1, 1) {
        Ok(c) => c,
        Err(_) => return,
    };
    assert!(
        ctrl.register_track(TrackChannel::new("t1", "轨1", TrackRole::Audio, 0))
            .is_ok()
    );
    let err = ctrl.register_track(TrackChannel::new("t2", "轨2", TrackRole::Audio, 1));
    assert_eq!(
        err,
        Err(VcaSpillError::CapacityExceeded {
            resource: String::from("轨道"),
            limit: 1,
        })
    );
}
