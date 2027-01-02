use super::{
    AutomationLaneEntry, AutomationLaneFilterEngine, AutomationLanePoint, AutomationParamCategory,
    InactiveFilterMode, LaneActivityState, LaneAggregationStrategy, LaneFilterPolicyConfig,
    LaneFoldMode, LaneHideInactiveFilterError, LaneSortPolicy, LaneVisibilityReason,
};
use std::collections::BTreeSet;

fn make_lane(
    lane_id: &str,
    name: &str,
    category: AutomationParamCategory,
    order: usize,
    default_value: f64,
    points: Vec<(u64, f64)>,
) -> AutomationLaneEntry {
    AutomationLaneEntry {
        lane_id: lane_id.to_string(),
        track_id: "trk_01".to_string(),
        param_name: name.to_string(),
        category,
        display_order: order,
        pinned: false,
        armed_or_touched: false,
        muted: false,
        bypassed: false,
        min_value: 0.0,
        max_value: 1.0,
        default_value,
        last_modified_tick: points.last().map(|p| p.0),
        points: points
            .into_iter()
            .map(|(tick, value)| AutomationLanePoint {
                tick,
                value,
                selected: false,
            })
            .collect(),
    }
}

#[test]
fn hide_inactive_filters_default_and_empty_lanes() -> Result<(), LaneHideInactiveFilterError> {
    let engine = AutomationLaneFilterEngine::new();
    let lanes = vec![
        make_lane(
            "l_vol",
            "主音量",
            AutomationParamCategory::Volume,
            0,
            0.8,
            vec![],
        ),
        make_lane(
            "l_send",
            "混响发送",
            AutomationParamCategory::Send,
            1,
            0.0,
            vec![(0, 0.0), (480, 0.65)],
        ),
        make_lane(
            "l_fx_flat",
            "滤波截止",
            AutomationParamCategory::PluginParam,
            2,
            0.5,
            vec![(0, 0.5), (960, 0.5)],
        ),
        make_lane(
            "l_fx_idle",
            "失真度",
            AutomationParamCategory::PluginParam,
            3,
            0.0,
            vec![],
        ),
    ];

    let config = LaneFilterPolicyConfig::default();
    let plan = engine.build_filter_plan("trk_01", &lanes, &config, None)?;

    assert_eq!(plan.stats.total_lanes, 4);
    assert_eq!(plan.stats.visible_lanes, 2);
    assert_eq!(plan.stats.hidden_lanes, 2);
    assert_eq!(plan.visible_lane_ids, vec!["l_vol", "l_send"]);
    assert_eq!(plan.hidden_lane_ids, vec!["l_fx_flat", "l_fx_idle"]);
    assert_eq!(
        plan.ordered_lanes[0].visibility_reason,
        LaneVisibilityReason::VisiblePinned
    );
    assert_eq!(
        plan.ordered_lanes[1].visibility_reason,
        LaneVisibilityReason::VisibleHasPoints
    );
    assert_eq!(
        plan.ordered_lanes[2].activity_state,
        LaneActivityState::LatchedModified
    );
    Ok(())
}

#[test]
fn written_params_pin_top_sorting_policies() -> Result<(), LaneHideInactiveFilterError> {
    let engine = AutomationLaneFilterEngine::new();
    let mut fx_a = make_lane(
        "l_a",
        "共振",
        AutomationParamCategory::PluginParam,
        5,
        0.2,
        vec![(100, 0.2), (300, 0.9)],
    );
    fx_a.last_modified_tick = Some(300);

    let mut fx_b = make_lane(
        "l_b",
        "均衡低频",
        AutomationParamCategory::PluginParam,
        1,
        0.5,
        vec![],
    );
    fx_b.last_modified_tick = Some(10);

    let mut send_c = make_lane(
        "l_c",
        "延迟发送",
        AutomationParamCategory::Send,
        4,
        0.0,
        vec![(200, 0.4), (900, 0.8)],
    );
    send_c.last_modified_tick = Some(900);

    let lanes = vec![fx_b, fx_a, send_c];
    let mut config = LaneFilterPolicyConfig {
        filter_mode: InactiveFilterMode::ShowAll,
        sort_policy: LaneSortPolicy::WrittenFirstThenCategory,
        always_pin_volume_and_pan: false,
        ..LaneFilterPolicyConfig::default()
    };

    let plan_cat = engine.build_filter_plan("trk_01", &lanes, &config, None)?;
    assert_eq!(
        plan_cat
            .ordered_lanes
            .iter()
            .map(|x| x.lane_id.as_str())
            .collect::<Vec<_>>(),
        vec!["l_c", "l_a", "l_b"]
    );

    config.sort_policy = LaneSortPolicy::LastModifiedDesc;
    let plan_mod = engine.build_filter_plan("trk_01", &lanes, &config, None)?;
    assert_eq!(
        plan_mod
            .ordered_lanes
            .iter()
            .map(|x| x.lane_id.as_str())
            .collect::<Vec<_>>(),
        vec!["l_c", "l_a", "l_b"]
    );

    config.sort_policy = LaneSortPolicy::OriginalOrder;
    let plan_orig = engine.build_filter_plan("trk_01", &lanes, &config, None)?;
    assert_eq!(
        plan_orig
            .ordered_lanes
            .iter()
            .map(|x| x.lane_id.as_str())
            .collect::<Vec<_>>(),
        vec!["l_b", "l_c", "l_a"]
    );
    Ok(())
}

#[test]
fn collapsed_preview_aggregates_min_max_and_dominant_lane()
-> Result<(), LaneHideInactiveFilterError> {
    let engine = AutomationLaneFilterEngine::new();
    let lanes = vec![
        make_lane(
            "l_vol",
            "音量",
            AutomationParamCategory::Volume,
            0,
            0.5,
            vec![(100, 0.2), (200, 0.9), (750, 0.4)],
        ),
        make_lane(
            "l_pan",
            "声像",
            AutomationParamCategory::Pan,
            1,
            0.5,
            vec![(150, 0.55), (850, 0.95)],
        ),
        make_lane(
            "l_idle",
            "闲置",
            AutomationParamCategory::PluginParam,
            2,
            0.0,
            vec![],
        ),
    ];

    let config = LaneFilterPolicyConfig {
        fold_mode: LaneFoldMode::CollapsedMinMaxBand,
        aggregation_strategy: LaneAggregationStrategy::MinMaxEnvelope,
        collapsed_preview_buckets: 4,
        ..LaneFilterPolicyConfig::default()
    };

    let plan = engine.build_filter_plan("trk_01", &lanes, &config, Some((0, 1000)))?;
    let preview = match plan.collapsed_preview {
        Some(p) => p,
        None => return Err(LaneHideInactiveFilterError::InvalidBucketCount(0)),
    };

    assert_eq!(preview.bucket_count, 4);
    assert_eq!(preview.contributing_lane_ids, vec!["l_pan", "l_vol"]);
    assert!((preview.global_min_normalized - 0.2).abs() < 1e-9);
    assert!((preview.global_max_normalized - 0.95).abs() < 1e-9);
    assert_eq!(preview.buckets[0].active_lane_count, 2);
    assert_eq!(preview.buckets[0].total_point_count, 3);
    assert_eq!(
        preview.buckets[0].dominant_lane_id.as_deref(),
        Some("l_vol")
    );
    assert_eq!(preview.buckets[1].total_point_count, 0);
    assert_eq!(
        preview.buckets[3].dominant_lane_id.as_deref(),
        Some("l_pan")
    );
    Ok(())
}

#[test]
fn range_filter_keyword_and_category_whitelist() -> Result<(), LaneHideInactiveFilterError> {
    let engine = AutomationLaneFilterEngine::new();
    let lanes = vec![
        make_lane(
            "l_vol",
            "主音量",
            AutomationParamCategory::Volume,
            0,
            0.8,
            vec![(100, 0.3)],
        ),
        make_lane(
            "l_send_reverb",
            "大厅混响",
            AutomationParamCategory::Send,
            1,
            0.0,
            vec![(500, 0.7)],
        ),
        make_lane(
            "l_send_delay",
            "乒乓延迟",
            AutomationParamCategory::Send,
            2,
            0.0,
            vec![(1200, 0.6)],
        ),
    ];

    let mut whitelist = BTreeSet::new();
    whitelist.insert(AutomationParamCategory::Send);
    let config = LaneFilterPolicyConfig {
        filter_mode: InactiveFilterMode::ActiveInRange {
            start_tick: 400,
            end_tick: 800,
        },
        always_pin_volume_and_pan: false,
        category_whitelist: whitelist,
        search_keyword: Some("混响".to_string()),
        ..LaneFilterPolicyConfig::default()
    };

    let plan = engine.build_filter_plan("trk_01", &lanes, &config, None)?;
    assert_eq!(plan.visible_lane_ids, vec!["l_send_reverb"]);
    assert_eq!(plan.stats.total_points_visible, 1);

    let map = AutomationLaneFilterEngine::export_visibility_map(&plan);
    assert_eq!(map.get("l_send_reverb"), Some(&true));
    assert_eq!(map.get("l_send_delay"), Some(&false));
    assert_eq!(map.get("l_vol"), Some(&false));
    Ok(())
}

#[test]
fn toggle_pin_and_muted_bypassed_filtering() -> Result<(), LaneHideInactiveFilterError> {
    let engine = AutomationLaneFilterEngine::new();
    let mut muted_lane = make_lane(
        "l_muted",
        "已静音发送",
        AutomationParamCategory::Send,
        0,
        0.0,
        vec![(0, 0.1), (200, 0.8)],
    );
    muted_lane.muted = true;

    let idle_lane = make_lane(
        "l_idle",
        "自定义参数",
        AutomationParamCategory::PluginParam,
        1,
        0.0,
        vec![],
    );

    let mut config = LaneFilterPolicyConfig {
        hide_muted_lanes: true,
        always_pin_volume_and_pan: false,
        ..LaneFilterPolicyConfig::default()
    };

    let pinned_on = AutomationLaneFilterEngine::toggle_pin_lane(&mut config, "l_idle")?;
    assert!(pinned_on);
    let plan = engine.build_filter_plan("trk_01", &[muted_lane, idle_lane], &config, None)?;
    assert_eq!(plan.visible_lane_ids, vec!["l_idle"]);
    assert_eq!(plan.hidden_lane_ids, vec!["l_muted"]);
    assert_eq!(plan.stats.muted_or_bypassed_lanes, 1);

    let summary = AutomationLaneFilterEngine::describe_summary_zh(&plan);
    assert!(summary.contains("轨道 trk_01"));
    assert!(summary.contains("显示 1 条"));

    let pinned_off = AutomationLaneFilterEngine::toggle_pin_lane(&mut config, "l_idle")?;
    assert!(!pinned_off);
    Ok(())
}

#[test]
fn validation_rejects_bad_inputs_with_chinese_errors() {
    let engine = AutomationLaneFilterEngine::new();
    let dup = vec![
        make_lane("dup", "甲", AutomationParamCategory::Volume, 0, 0.5, vec![]),
        make_lane("dup", "乙", AutomationParamCategory::Pan, 1, 0.5, vec![]),
    ];
    let config = LaneFilterPolicyConfig::default();

    let err = engine.build_filter_plan("trk_01", &dup, &config, None);
    assert!(matches!(
        err,
        Err(LaneHideInactiveFilterError::DuplicateLaneId(_))
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("重复"));
    }

    let mut bad_range = make_lane(
        "r1",
        "坏范围",
        AutomationParamCategory::Send,
        0,
        0.0,
        vec![],
    );
    bad_range.min_value = 1.0;
    bad_range.max_value = 0.0;
    let err2 = engine.build_filter_plan("trk_01", &[bad_range], &config, None);
    assert!(matches!(
        err2,
        Err(LaneHideInactiveFilterError::InvalidValueRange { .. })
    ));

    let bad_cfg = LaneFilterPolicyConfig {
        collapsed_preview_buckets: 0,
        ..LaneFilterPolicyConfig::default()
    };
    let err3 = engine.build_filter_plan("trk_01", &[], &bad_cfg, None);
    assert!(matches!(
        err3,
        Err(LaneHideInactiveFilterError::InvalidBucketCount(0))
    ));
}
