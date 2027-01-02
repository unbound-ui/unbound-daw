use super::*;

fn build_demo_engine() -> Result<AutomationLaneViewEngine, AutomationLaneViewError> {
    let mut engine = AutomationLaneViewEngine::new(AutomationLaneViewConfig::standard())?;
    engine.register_track(
        "trk_vocal",
        "主唱人声",
        1,
        ChannelKind::Audio,
        Some("grp_vox".to_string()),
    )?;
    engine.register_track(
        "trk_synth",
        "主音合成器",
        2,
        ChannelKind::Instrument,
        Some("grp_keys".to_string()),
    )?;
    engine.register_track(
        "trk_bus_drum",
        "鼓组总线",
        3,
        ChannelKind::Bus,
        Some("grp_vox".to_string()),
    )?;

    engine.register_lane(
        "trk_vocal",
        "lane_vol",
        "轨道音量",
        0,
        ParamSourceKind::ChannelStrip {
            control_key: "volume".to_string(),
        },
        LaneDataState {
            point_count: 12,
            has_non_default_value: true,
            is_bypassed: false,
            is_read_enabled: true,
            is_write_armed: false,
            has_modulation_link: false,
        },
    )?;
    engine.register_lane(
        "trk_vocal",
        "lane_pan",
        "声像平衡",
        1,
        ParamSourceKind::ChannelStrip {
            control_key: "pan".to_string(),
        },
        LaneDataState::empty(),
    )?;
    engine.register_lane(
        "trk_vocal",
        "lane_eq_freq",
        "均衡高频截止",
        2,
        ParamSourceKind::InsertPlugin {
            plugin_id: "eq_pro_1".to_string(),
            plugin_name: "ProEQ".to_string(),
            category: PluginCategory::Eq,
        },
        LaneDataState {
            point_count: 4,
            has_non_default_value: true,
            is_bypassed: true,
            is_read_enabled: true,
            is_write_armed: false,
            has_modulation_link: false,
        },
    )?;
    engine.register_lane(
        "trk_vocal",
        "lane_send_rev",
        "混响发送量",
        3,
        ParamSourceKind::SendSlot { send_index: 0 },
        LaneDataState {
            point_count: 0,
            has_non_default_value: false,
            is_bypassed: false,
            is_read_enabled: true,
            is_write_armed: true,
            has_modulation_link: false,
        },
    )?;

    engine.register_lane(
        "trk_synth",
        "lane_vol",
        "轨道音量",
        0,
        ParamSourceKind::ChannelStrip {
            control_key: "volume".to_string(),
        },
        LaneDataState {
            point_count: 6,
            has_non_default_value: true,
            is_bypassed: false,
            is_read_enabled: true,
            is_write_armed: false,
            has_modulation_link: false,
        },
    )?;
    engine.register_lane(
        "trk_synth",
        "lane_cutoff",
        "滤波器截止频率",
        1,
        ParamSourceKind::InstrumentPlugin {
            plugin_id: "synth_x".to_string(),
            plugin_name: "NebulaSynth".to_string(),
            category: PluginCategory::Synth,
        },
        LaneDataState {
            point_count: 0,
            has_non_default_value: false,
            is_bypassed: false,
            is_read_enabled: true,
            is_write_armed: false,
            has_modulation_link: true,
        },
    )?;
    engine.register_lane(
        "trk_synth",
        "lane_modwheel",
        "调制轮 CC1",
        2,
        ParamSourceKind::MidiCc { cc_number: 1 },
        LaneDataState::empty(),
    )?;

    engine.register_lane(
        "trk_bus_drum",
        "lane_vol",
        "轨道音量",
        0,
        ParamSourceKind::ChannelStrip {
            control_key: "volume".to_string(),
        },
        LaneDataState {
            point_count: 8,
            has_non_default_value: true,
            is_bypassed: false,
            is_read_enabled: true,
            is_write_armed: false,
            has_modulation_link: false,
        },
    )?;

    Ok(engine)
}

#[test]
fn show_active_only_filters_empty_and_bypassed_lanes() {
    let Ok(mut engine) = build_demo_engine() else {
        assert!(false);
        return;
    };
    engine.apply_filter_preset(FilterPreset::ActiveOnly);

    let snap = engine.compute_layout_snapshot();
    assert_eq!(snap.summary.total_lanes, 8);
    assert_eq!(snap.summary.visible_lanes, 4);
    assert_eq!(snap.summary.hidden_lanes, 4);

    let vocal = &snap.sections[0];
    assert_eq!(vocal.track_id, "trk_vocal");
    assert_eq!(vocal.visible_lanes.len(), 1);
    assert_eq!(vocal.visible_lanes[0].lane_id, "lane_vol");

    let synth = &snap.sections[1];
    assert_eq!(synth.visible_lanes.len(), 2);
    assert_eq!(synth.visible_lanes[0].lane_id, "lane_vol");
    assert_eq!(synth.visible_lanes[1].lane_id, "lane_cutoff");
}

#[test]
fn active_and_armed_mode_includes_write_armed_empty_lane() {
    let Ok(mut engine) = build_demo_engine() else {
        assert!(false);
        return;
    };
    let mut filter = LaneFilterQuery::all();
    filter.active_mode = ActiveFilterMode::ActiveAndArmed;
    filter.include_bypassed = false;
    engine.set_filter(filter);

    let snap = engine.compute_layout_snapshot();
    let vocal_ids: Vec<&str> = snap.sections[0]
        .visible_lanes
        .iter()
        .map(|r| r.lane_id.as_str())
        .collect();
    assert_eq!(vocal_ids, vec!["lane_vol", "lane_send_rev"]);
}

#[test]
fn last_touched_parameter_auto_pins_and_auto_reveals_under_active_filter() {
    let Ok(mut engine) = build_demo_engine() else {
        assert!(false);
        return;
    };
    engine.apply_filter_preset(FilterPreset::ActiveOnly);

    let touch =
        engine.record_parameter_touch("trk_vocal", "lane_pan", 1200, TouchSource::MixerFader);
    assert!(touch.is_ok());

    let snap = engine.compute_layout_snapshot();
    let vocal = &snap.sections[0];
    assert_eq!(vocal.visible_lanes.len(), 2);
    assert_eq!(vocal.visible_lanes[0].lane_id, "lane_pan");
    assert_eq!(
        vocal.visible_lanes[0].pin_reason,
        PinReason::AutoLastTouched
    );
    assert_eq!(vocal.visible_lanes[1].lane_id, "lane_vol");
    assert_eq!(vocal.visible_lanes[1].pin_reason, PinReason::None);

    let second_touch =
        engine.record_parameter_touch("trk_vocal", "lane_eq_freq", 1500, TouchSource::PluginUi);
    assert!(second_touch.is_ok());

    let snap2 = engine.compute_layout_snapshot();
    let vocal2 = &snap2.sections[0];
    assert_eq!(vocal2.visible_lanes.len(), 2);
    assert_eq!(vocal2.visible_lanes[0].lane_id, "lane_eq_freq");
    assert_eq!(
        vocal2.visible_lanes[0].pin_reason,
        PinReason::AutoLastTouched
    );
    assert_eq!(vocal2.visible_lanes[1].lane_id, "lane_vol");
}

#[test]
fn global_focus_policy_floats_touched_track_to_top() {
    let mut cfg = AutomationLaneViewConfig::standard();
    cfg.pin_policy = LastTouchedPinPolicy::PinGloballyAndFocusTrack;
    let Ok(mut engine) = build_demo_engine() else {
        assert!(false);
        return;
    };
    assert!(engine.update_config(cfg).is_ok());

    assert!(
        engine
            .record_parameter_touch(
                "trk_bus_drum",
                "lane_vol",
                2000,
                TouchSource::ControlSurface
            )
            .is_ok()
    );

    let snap = engine.compute_layout_snapshot();
    assert_eq!(snap.sections[0].track_id, "trk_bus_drum");
    assert!(snap.sections[0].is_focused_by_touch);
    assert_eq!(
        snap.sections[0].visible_lanes[0].pin_reason,
        PinReason::AutoLastTouched
    );
}

#[test]
fn temporary_pin_policy_clears_auto_pin_when_collapsed() {
    let mut cfg = AutomationLaneViewConfig::standard();
    cfg.pin_policy = LastTouchedPinPolicy::PinTemporaryUntilCollapse;
    let Ok(mut engine) = build_demo_engine() else {
        assert!(false);
        return;
    };
    assert!(engine.update_config(cfg).is_ok());

    assert!(
        engine
            .record_parameter_touch("trk_vocal", "lane_send_rev", 500, TouchSource::Inspector)
            .is_ok()
    );
    let snap_before = engine.compute_layout_snapshot();
    assert_eq!(
        snap_before.sections[0].visible_lanes[0].lane_id,
        "lane_send_rev"
    );
    assert_eq!(
        snap_before.sections[0].visible_lanes[0].pin_reason,
        PinReason::AutoLastTouched
    );

    assert!(
        engine
            .set_lane_collapsed("trk_vocal", "lane_send_rev", true)
            .is_ok()
    );
    let snap_after = engine.compute_layout_snapshot();
    assert_eq!(snap_after.sections[0].visible_lanes[0].lane_id, "lane_vol");
    let send_row = snap_after.sections[0]
        .visible_lanes
        .iter()
        .find(|r| r.lane_id == "lane_send_rev");
    assert!(send_row.is_some());
    if let Some(row) = send_row {
        assert_eq!(row.pin_reason, PinReason::None);
        assert!(row.is_collapsed);
    }
}

#[test]
fn filter_by_plugin_category_channel_kind_and_name_query() {
    let Ok(mut engine) = build_demo_engine() else {
        assert!(false);
        return;
    };

    let mut filter = LaneFilterQuery::all();
    filter.channel_kinds.insert(ChannelKind::Audio);
    filter.plugin_categories.insert(PluginCategory::Eq);
    filter.name_query = Some("proeq".to_string());
    engine.set_filter(filter);

    let snap = engine.compute_layout_snapshot();
    assert_eq!(snap.summary.matched_tracks, 1);
    assert_eq!(snap.summary.visible_lanes, 1);
    assert_eq!(snap.sections[0].visible_lanes[0].lane_id, "lane_eq_freq");

    engine.apply_filter_preset(FilterPreset::InstrumentAndMidiCc);
    let snap2 = engine.compute_layout_snapshot();
    assert_eq!(snap2.summary.matched_tracks, 1);
    assert_eq!(snap2.sections[0].track_id, "trk_synth");
    let ids: Vec<&str> = snap2.sections[0]
        .visible_lanes
        .iter()
        .map(|r| r.lane_id.as_str())
        .collect();
    assert_eq!(ids, vec!["lane_cutoff", "lane_modwheel"]);
}

#[test]
fn lane_height_and_collapse_memory_survive_collapse_expand_cycle() {
    let Ok(mut engine) = build_demo_engine() else {
        assert!(false);
        return;
    };

    assert_eq!(engine.resize_lane("trk_vocal", "lane_vol", 160), Ok(160));
    assert_eq!(
        engine.apply_lane_height_tier("trk_vocal", "lane_pan", LaneHeightTier::Tall),
        Ok(144)
    );
    assert_eq!(
        engine.set_lane_collapsed("trk_vocal", "lane_pan", true),
        Ok(24)
    );

    let collapse_report = engine.set_track_lanes_expanded("trk_vocal", false, None);
    assert!(collapse_report.is_ok());

    let snap_collapsed = engine.compute_layout_snapshot();
    assert!(!snap_collapsed.sections[0].track_lanes_expanded);
    assert!(snap_collapsed.sections[0].visible_lanes.is_empty());

    let expand_report = engine.set_track_lanes_expanded("trk_vocal", true, None);
    assert!(expand_report.is_ok());

    let snap_restored = engine.compute_layout_snapshot();
    let vocal = &snap_restored.sections[0];
    assert!(vocal.track_lanes_expanded);
    assert_eq!(vocal.visible_lanes[0].lane_id, "lane_vol");
    assert!(!vocal.visible_lanes[0].is_collapsed);
    assert_eq!(vocal.visible_lanes[0].rendered_height_px, 160);
    assert_eq!(vocal.visible_lanes[0].remembered_expanded_height_px, 160);

    assert_eq!(vocal.visible_lanes[1].lane_id, "lane_pan");
    assert!(vocal.visible_lanes[1].is_collapsed);
    assert_eq!(vocal.visible_lanes[1].rendered_height_px, 24);
    assert_eq!(vocal.visible_lanes[1].remembered_expanded_height_px, 144);

    assert_eq!(
        engine.toggle_lane_collapsed("trk_vocal", "lane_pan"),
        Ok(false)
    );
    let snap_expanded_pan = engine.compute_layout_snapshot();
    assert_eq!(
        snap_expanded_pan.sections[0].visible_lanes[1].rendered_height_px,
        144
    );
}

#[test]
fn multi_track_sync_selected_tracks_with_matching_param_and_height() {
    let Ok(mut engine) = build_demo_engine() else {
        assert!(false);
        return;
    };
    let mut cfg = AutomationLaneViewConfig::standard();
    cfg.sync_scope = MultiTrackSyncScope::SelectedTracks;
    cfg.sync_mode = MultiTrackSyncMode::MirrorHeightAndCollapse;
    assert!(engine.update_config(cfg).is_ok());

    assert!(engine.set_track_selected("trk_vocal", true).is_ok());
    assert!(engine.set_track_selected("trk_synth", true).is_ok());
    assert!(engine.set_track_layout_locked("trk_bus_drum", true).is_ok());

    assert_eq!(engine.resize_lane("trk_vocal", "lane_vol", 188), Ok(188));
    assert!(
        engine
            .set_track_lanes_expanded("trk_vocal", false, None)
            .is_ok()
    );

    let report = engine.set_track_lanes_expanded("trk_vocal", true, Some("lane_vol"));
    assert!(report.is_ok());
    if let Ok(rep) = report {
        assert_eq!(rep.expanded_tracks, vec!["trk_vocal", "trk_synth"]);
        assert_eq!(rep.synced_param_matches, 2);
    }

    let synth_state = engine.track_state("trk_synth");
    assert!(synth_state.is_some());
    if let Some(st) = synth_state {
        let vol = st.lanes.get("lane_vol");
        assert!(vol.is_some());
        if let Some(lane) = vol {
            assert_eq!(lane.memory.expanded_height_px, 188);
            assert!(!lane.memory.is_collapsed);
        }
    }
}

#[test]
fn exclusive_accordion_and_budget_guard_behave_deterministically() {
    let Ok(mut engine) = build_demo_engine() else {
        assert!(false);
        return;
    };
    let mut cfg = AutomationLaneViewConfig::standard();
    cfg.sync_scope = MultiTrackSyncScope::SingleTrackOnly;
    cfg.sync_mode = MultiTrackSyncMode::ExclusiveAccordion;
    assert!(engine.update_config(cfg).is_ok());

    let rep = engine.set_track_lanes_expanded("trk_synth", true, None);
    assert!(rep.is_ok());
    if let Ok(r) = rep {
        assert_eq!(r.expanded_tracks, vec!["trk_synth"]);
        assert_eq!(r.collapsed_tracks, vec!["trk_vocal", "trk_bus_drum"]);
    }

    let mut cfg_budget = AutomationLaneViewConfig::standard();
    cfg_budget.sync_scope = MultiTrackSyncScope::AllTracks;
    cfg_budget.sync_mode = MultiTrackSyncMode::MirrorExpandCollapse;
    cfg_budget.max_total_visible_lanes = 5;
    cfg_budget.overflow_guard = OverflowGuardPolicy::Reject;
    assert!(engine.update_config(cfg_budget.clone()).is_ok());

    let rejected = engine.set_track_lanes_expanded("trk_vocal", true, None);
    assert!(matches!(
        rejected,
        Err(AutomationLaneViewError::VisibleLaneBudgetExceeded {
            requested_lanes: 8,
            max_lanes: 5
        })
    ));

    cfg_budget.overflow_guard = OverflowGuardPolicy::ClampToBudget;
    assert!(engine.update_config(cfg_budget).is_ok());
    let clamped = engine.set_track_lanes_expanded("trk_vocal", true, None);
    assert!(clamped.is_ok());
    if let Ok(r) = clamped {
        assert_eq!(r.expanded_tracks, vec!["trk_vocal", "trk_bus_drum"]);
        assert_eq!(r.truncated_tracks, vec!["trk_synth"]);
        assert_eq!(r.total_visible_lanes_after, 5);
    }
}

#[test]
fn chinese_error_messages_and_validation_guards() {
    let mut bad_cfg = AutomationLaneViewConfig::standard();
    bad_cfg.min_expanded_height_px = 200;
    bad_cfg.max_expanded_height_px = 100;
    let err = AutomationLaneViewEngine::new(bad_cfg);
    assert!(err.is_err());
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("泳道高度范围配置无效"));
    }

    let Ok(mut engine) = build_demo_engine() else {
        assert!(false);
        return;
    };
    let height_err = engine.resize_lane("trk_vocal", "lane_vol", 12);
    assert!(height_err.is_err());
    if let Err(e) = height_err {
        assert!(e.to_string().contains("超出允许范围"));
    }

    assert!(engine.set_track_layout_locked("trk_vocal", true).is_ok());
    let lock_err = engine.set_track_lanes_expanded("trk_vocal", false, None);
    assert!(lock_err.is_err());
    if let Err(e) = lock_err {
        assert!(e.to_string().contains("轨道布局已锁定"));
    }
}
