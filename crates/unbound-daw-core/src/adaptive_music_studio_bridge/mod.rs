use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::adaptive_music_model::{
    ADAPTIVE_MUSIC_EXTENSION_KEY, AdaptiveMusicDocument, AdaptiveMusicError, CrossfadeCurveKind,
    CurveInterpolation, CustomCueMarker, MusicSegmentSpec, RtpcCurvePoint, RtpcId,
    RtpcLayerBinding, RtpcParameterSpec, SegmentId, SegmentMatcher, StateGroupId, StateSwitchRoute,
    StateValueId, StingerId, StingerRuleSpec, SwitchGroupId, SwitchValueId, SyncPointPolicy,
    TransitionFadeSpec, TransitionRuleSpec, VerticalLayerId, VerticalTrackLayer,
    load_adaptive_music_from_project, save_adaptive_music_to_project,
};
use crate::adaptive_transition_planner::{
    FADE_CURVE_EQUAL_POWER_COS_SIN, FADE_CURVE_LINEAR, FADE_CURVE_LOGARITHMIC, FADE_CURVE_S_CURVE,
    GraphDiagnostic, PlannerCustomCue, PlannerFadeConfig, PlannerGraphSnapshot, PlannerRuleSummary,
    PlannerSegmentMatcher, PlannerSegmentSummary, PlannerStateSwitchRoute, PlannerStingerSummary,
    SYNC_POLICY_CUSTOM_CUE, SYNC_POLICY_ENTRY_CUE, SYNC_POLICY_EXIT_CUE, SYNC_POLICY_GRID_TICKS,
    SYNC_POLICY_IMMEDIATE, SYNC_POLICY_NEXT_BAR, SYNC_POLICY_NEXT_BEAT, ScenarioReplayTimeline,
    ScenarioScriptEvent, TransitionPlannerError, audit_transition_graph,
    export_scenario_timeline_csv, export_scenario_timeline_json, run_deterministic_scenario_script,
};
use crate::id::AudioAssetId;
use crate::model::Project;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AdaptiveMusicExtensionHealth {
    Missing,
    Valid {
        schema_version: u32,
        checksum_fnv1a: u64,
        segment_count: usize,
        rtpc_count: usize,
        rule_count: usize,
        stinger_count: usize,
    },
    Corrupted {
        reason: String,
    },
}

pub fn load_project_adaptive_music(
    project: &Project,
) -> Result<Option<AdaptiveMusicDocument>, AdaptiveMusicError> {
    load_adaptive_music_from_project(project)
}

pub fn validate_adaptive_music_document(
    doc: &AdaptiveMusicDocument,
) -> Result<(), AdaptiveMusicError> {
    doc.validate()
}

pub fn store_project_adaptive_music_optional(
    project: &mut Project,
    doc: Option<&AdaptiveMusicDocument>,
) -> Result<(), AdaptiveMusicError> {
    match doc {
        Some(document) => save_adaptive_music_to_project(project, document),
        None => {
            project.extra_fields.remove(ADAPTIVE_MUSIC_EXTENSION_KEY);
            Ok(())
        }
    }
}

pub fn adaptive_music_health_check(project: &Project) -> AdaptiveMusicExtensionHealth {
    if !project
        .extra_fields
        .contains_key(ADAPTIVE_MUSIC_EXTENSION_KEY)
    {
        return AdaptiveMusicExtensionHealth::Missing;
    }
    match load_adaptive_music_from_project(project) {
        Ok(Some(doc)) => AdaptiveMusicExtensionHealth::Valid {
            schema_version: doc.schema_version,
            checksum_fnv1a: doc.checksum_fnv1a,
            segment_count: doc.segments.len(),
            rtpc_count: doc.rtpc_params.len(),
            rule_count: doc.transition_rules.len(),
            stinger_count: doc.stingers.len(),
        },
        Ok(None) => AdaptiveMusicExtensionHealth::Missing,
        Err(err) => AdaptiveMusicExtensionHealth::Corrupted {
            reason: err.to_string(),
        },
    }
}

const fn map_sync_policy(policy: SyncPointPolicy) -> (u8, u64, Option<u32>) {
    match policy {
        SyncPointPolicy::Immediate => (SYNC_POLICY_IMMEDIATE, 0, None),
        SyncPointPolicy::NextBeat => (SYNC_POLICY_NEXT_BEAT, 0, None),
        SyncPointPolicy::NextBar => (SYNC_POLICY_NEXT_BAR, 0, None),
        SyncPointPolicy::EntryCue => (SYNC_POLICY_ENTRY_CUE, 0, None),
        SyncPointPolicy::ExitCue => (SYNC_POLICY_EXIT_CUE, 0, None),
        SyncPointPolicy::GridTicks(ticks) => (SYNC_POLICY_GRID_TICKS, ticks, None),
        SyncPointPolicy::CustomCue(tag) => (SYNC_POLICY_CUSTOM_CUE, 0, Some(tag)),
    }
}

const fn map_fade_curve(curve: CrossfadeCurveKind) -> u8 {
    match curve {
        CrossfadeCurveKind::EqualPowerCosSin => FADE_CURVE_EQUAL_POWER_COS_SIN,
        CrossfadeCurveKind::Linear => FADE_CURVE_LINEAR,
        CrossfadeCurveKind::Logarithmic => FADE_CURVE_LOGARITHMIC,
        CrossfadeCurveKind::SCurve => FADE_CURVE_S_CURVE,
    }
}

const fn map_segment_matcher(matcher: SegmentMatcher) -> PlannerSegmentMatcher {
    match matcher {
        SegmentMatcher::Any => PlannerSegmentMatcher::Any,
        SegmentMatcher::Specific(id) => PlannerSegmentMatcher::Specific(id.0),
    }
}

pub fn document_to_planner_snapshot(doc: &AdaptiveMusicDocument) -> PlannerGraphSnapshot {
    let mut segments = BTreeMap::new();
    for (&seg_id, seg) in &doc.segments {
        let custom_cues = seg
            .custom_cues
            .iter()
            .map(|cue| PlannerCustomCue {
                cue_tag_id: cue.cue_tag_id,
                tick: cue.tick,
            })
            .collect();
        segments.insert(
            seg_id.0,
            PlannerSegmentSummary {
                segment_id: seg_id.0,
                name_zh: seg.name_zh.clone(),
                bpm_milli: seg.bpm_milli,
                beats_per_bar: seg.time_sig_numerator,
                beat_unit_den: seg.time_sig_denominator,
                total_length_ticks: seg.total_length_ticks,
                entry_cue_tick: seg.entry_cue_tick,
                exit_cue_tick: seg.exit_cue_tick,
                loop_enabled: seg.loop_enabled,
                custom_cues,
            },
        );
    }

    let routes = doc
        .routes
        .iter()
        .map(|route| PlannerStateSwitchRoute {
            state_conditions: route
                .state_conditions
                .iter()
                .map(|(g, v)| (g.0, v.0))
                .collect(),
            switch_conditions: route
                .switch_conditions
                .iter()
                .map(|(g, v)| (g.0, v.0))
                .collect(),
            target_segment_id: route.target_segment_id.0,
            priority: route.priority,
        })
        .collect();

    let rules = doc
        .transition_rules
        .iter()
        .map(|rule| {
            let (sync_policy_code, grid_ticks, target_custom_cue_tag) =
                map_sync_policy(rule.sync_policy);
            PlannerRuleSummary {
                rule_id: rule.rule_id,
                priority: rule.priority,
                source: map_segment_matcher(rule.source),
                destination: map_segment_matcher(rule.destination),
                sync_policy_code,
                grid_ticks,
                target_custom_cue_tag,
                bridge_segment_id: rule.transition_segment_id.map(|id| id.0),
                fade: PlannerFadeConfig {
                    source_fade_out_ms: rule.fade.source_fade_out_ms,
                    source_fade_offset_ms: rule.fade.source_fade_offset_ms,
                    dest_fade_in_ms: rule.fade.dest_fade_in_ms,
                    dest_fade_offset_ms: rule.fade.dest_fade_offset_ms,
                    curve_code: map_fade_curve(rule.fade.curve),
                    play_source_post_exit: rule.fade.play_source_post_exit,
                    play_dest_pre_entry: rule.fade.play_dest_pre_entry,
                },
            }
        })
        .collect();

    let mut stingers = BTreeMap::new();
    for (&stinger_id, stinger) in &doc.stingers {
        let (sync_policy_code, grid_ticks, target_custom_cue_tag) =
            map_sync_policy(stinger.sync_policy);
        stingers.insert(
            stinger_id.0,
            PlannerStingerSummary {
                stinger_id: stinger_id.0,
                name_zh: stinger.name_zh.clone(),
                sync_policy_code,
                grid_ticks,
                target_custom_cue_tag,
                duck_main_db: stinger.duck_main_db,
            },
        );
    }

    PlannerGraphSnapshot {
        initial_segment_id: doc.initial_segment_id.map(|id| id.0),
        segments,
        routes,
        rules,
        stingers,
    }
}

pub fn audit_adaptive_music_document(doc: &AdaptiveMusicDocument) -> Vec<GraphDiagnostic> {
    let snapshot = document_to_planner_snapshot(doc);
    let segments: Vec<PlannerSegmentSummary> = snapshot.segments.values().cloned().collect();
    audit_transition_graph(&segments, &snapshot.rules, snapshot.initial_segment_id)
}

pub fn run_document_scenario_script(
    doc: &AdaptiveMusicDocument,
    events: &[ScenarioScriptEvent],
    sample_rate_hz: u32,
    total_duration_samples: u64,
) -> Result<ScenarioReplayTimeline, TransitionPlannerError> {
    let snapshot = document_to_planner_snapshot(doc);
    run_deterministic_scenario_script(&snapshot, events, sample_rate_hz, total_duration_samples)
}

pub fn export_document_scenario_json(
    timeline: &ScenarioReplayTimeline,
) -> Result<String, TransitionPlannerError> {
    export_scenario_timeline_json(timeline)
}

pub fn export_document_scenario_csv(timeline: &ScenarioReplayTimeline) -> String {
    export_scenario_timeline_csv(timeline)
}

fn make_vertical_layer(
    id: u32,
    name_zh: &str,
    asset_raw: u64,
    base_gain_db: f64,
    pan: f64,
    rtpc_id: Option<RtpcId>,
    points: Vec<RtpcCurvePoint>,
) -> VerticalTrackLayer {
    VerticalTrackLayer {
        id: VerticalLayerId(id),
        name_zh: name_zh.to_string(),
        asset_id: AudioAssetId::new(asset_raw),
        base_gain_db,
        pan,
        muted: false,
        soloed: false,
        rtpc_binding: rtpc_id.map(|rid| RtpcLayerBinding {
            rtpc_id: rid,
            points,
            mute_below_threshold: Some(0.05),
        }),
    }
}

fn standard_eight_layers(asset_base: u64) -> Vec<VerticalTrackLayer> {
    let linear_rise = vec![
        RtpcCurvePoint {
            x_norm: 0.0,
            y_value: 0.15,
            interp_to_next: CurveInterpolation::SCurve,
        },
        RtpcCurvePoint {
            x_norm: 0.5,
            y_value: 0.68,
            interp_to_next: CurveInterpolation::Linear,
        },
        RtpcCurvePoint {
            x_norm: 1.0,
            y_value: 1.0,
            interp_to_next: CurveInterpolation::Linear,
        },
    ];
    let tension_curve = vec![
        RtpcCurvePoint {
            x_norm: 0.0,
            y_value: 0.0,
            interp_to_next: CurveInterpolation::Exponential,
        },
        RtpcCurvePoint {
            x_norm: 1.0,
            y_value: 1.1,
            interp_to_next: CurveInterpolation::Linear,
        },
    ];
    vec![
        make_vertical_layer(
            1,
            "主弦乐铺底",
            asset_base + 1,
            -2.0,
            -0.15,
            None,
            Vec::new(),
        ),
        make_vertical_layer(
            2,
            "脉冲低音合成",
            asset_base + 2,
            -3.5,
            0.0,
            Some(RtpcId(1)),
            linear_rise.clone(),
        ),
        make_vertical_layer(
            3,
            "战争打击乐组",
            asset_base + 3,
            -1.5,
            0.1,
            Some(RtpcId(1)),
            tension_curve.clone(),
        ),
        make_vertical_layer(
            4,
            "铜管齐奏强奏",
            asset_base + 4,
            -2.5,
            0.25,
            Some(RtpcId(1)),
            tension_curve,
        ),
        make_vertical_layer(
            5,
            "悬疑木管织体",
            asset_base + 5,
            -4.0,
            -0.25,
            Some(RtpcId(2)),
            linear_rise.clone(),
        ),
        make_vertical_layer(
            6,
            "人声史诗合唱",
            asset_base + 6,
            -3.0,
            0.0,
            Some(RtpcId(2)),
            linear_rise.clone(),
        ),
        make_vertical_layer(
            7,
            "危急心跳低频",
            asset_base + 7,
            -5.0,
            0.0,
            Some(RtpcId(3)),
            linear_rise.clone(),
        ),
        make_vertical_layer(
            8,
            "风雨环境氛围",
            asset_base + 8,
            -6.0,
            0.0,
            Some(RtpcId(4)),
            linear_rise,
        ),
    ]
}

pub fn default_adaptive_music_showcase_document()
-> Result<AdaptiveMusicDocument, AdaptiveMusicError> {
    let mut rtpc_params = BTreeMap::new();
    rtpc_params.insert(
        RtpcId(1),
        RtpcParameterSpec {
            id: RtpcId(1),
            name_zh: "战斗烈度".to_string(),
            min_value: 0.0,
            max_value: 100.0,
            default_value: 35.0,
            smooth_ms: 24.0,
        },
    );
    rtpc_params.insert(
        RtpcId(2),
        RtpcParameterSpec {
            id: RtpcId(2),
            name_zh: "环境危险度".to_string(),
            min_value: 0.0,
            max_value: 100.0,
            default_value: 20.0,
            smooth_ms: 30.0,
        },
    );
    rtpc_params.insert(
        RtpcId(3),
        RtpcParameterSpec {
            id: RtpcId(3),
            name_zh: "角色生命值".to_string(),
            min_value: 0.0,
            max_value: 100.0,
            default_value: 85.0,
            smooth_ms: 18.0,
        },
    );
    rtpc_params.insert(
        RtpcId(4),
        RtpcParameterSpec {
            id: RtpcId(4),
            name_zh: "天气强度".to_string(),
            min_value: 0.0,
            max_value: 100.0,
            default_value: 40.0,
            smooth_ms: 45.0,
        },
    );

    let mut segments = BTreeMap::new();
    segments.insert(
        SegmentId(1),
        MusicSegmentSpec {
            id: SegmentId(1),
            name_zh: "探索·晨雾森林".to_string(),
            bpm_milli: 120_000,
            time_sig_numerator: 4,
            time_sig_denominator: 4,
            total_length_ticks: 19_200,
            entry_cue_tick: 1_920,
            exit_cue_tick: 17_280,
            loop_enabled: true,
            custom_cues: vec![CustomCueMarker {
                cue_tag_id: 101,
                label_zh: "旋律转折点".to_string(),
                tick: 9_600,
            }],
            vertical_layers: standard_eight_layers(1000),
        },
    );
    segments.insert(
        SegmentId(2),
        MusicSegmentSpec {
            id: SegmentId(2),
            name_zh: "潜行·古堡回廊".to_string(),
            bpm_milli: 120_000,
            time_sig_numerator: 4,
            time_sig_denominator: 4,
            total_length_ticks: 19_200,
            entry_cue_tick: 1_920,
            exit_cue_tick: 17_280,
            loop_enabled: true,
            custom_cues: vec![CustomCueMarker {
                cue_tag_id: 102,
                label_zh: "警觉切点".to_string(),
                tick: 9_600,
            }],
            vertical_layers: standard_eight_layers(2000),
        },
    );
    segments.insert(
        SegmentId(3),
        MusicSegmentSpec {
            id: SegmentId(3),
            name_zh: "遭遇战·边境突袭".to_string(),
            bpm_milli: 132_000,
            time_sig_numerator: 4,
            time_sig_denominator: 4,
            total_length_ticks: 19_200,
            entry_cue_tick: 1_920,
            exit_cue_tick: 17_280,
            loop_enabled: true,
            custom_cues: vec![CustomCueMarker {
                cue_tag_id: 103,
                label_zh: "高潮冲锋点".to_string(),
                tick: 9_600,
            }],
            vertical_layers: standard_eight_layers(3000),
        },
    );
    segments.insert(
        SegmentId(4),
        MusicSegmentSpec {
            id: SegmentId(4),
            name_zh: "首领战·终末祭坛".to_string(),
            bpm_milli: 140_000,
            time_sig_numerator: 4,
            time_sig_denominator: 4,
            total_length_ticks: 19_200,
            entry_cue_tick: 1_920,
            exit_cue_tick: 17_280,
            loop_enabled: true,
            custom_cues: vec![CustomCueMarker {
                cue_tag_id: 104,
                label_zh: "阶段转换点".to_string(),
                tick: 9_600,
            }],
            vertical_layers: standard_eight_layers(4000),
        },
    );
    segments.insert(
        SegmentId(5),
        MusicSegmentSpec {
            id: SegmentId(5),
            name_zh: "战斗切入过门".to_string(),
            bpm_milli: 128_000,
            time_sig_numerator: 4,
            time_sig_denominator: 4,
            total_length_ticks: 5_760,
            entry_cue_tick: 960,
            exit_cue_tick: 4_800,
            loop_enabled: false,
            custom_cues: Vec::new(),
            vertical_layers: vec![make_vertical_layer(
                1,
                "过门鼓击与铜管上升",
                5001,
                -1.0,
                0.0,
                None,
                Vec::new(),
            )],
        },
    );

    let mut game_state_values = BTreeMap::new();
    game_state_values.insert(StateValueId(1), "探索".to_string());
    game_state_values.insert(StateValueId(2), "潜行".to_string());
    game_state_values.insert(StateValueId(3), "遭遇战".to_string());
    game_state_values.insert(StateValueId(4), "首领战".to_string());
    let mut state_groups = BTreeMap::new();
    state_groups.insert(StateGroupId(1), game_state_values);

    let mut weather_switch_values = BTreeMap::new();
    weather_switch_values.insert(SwitchValueId(1), "晴朗".to_string());
    weather_switch_values.insert(SwitchValueId(2), "暴雨".to_string());
    let mut switch_groups = BTreeMap::new();
    switch_groups.insert(SwitchGroupId(1), weather_switch_values);

    let routes = vec![
        StateSwitchRoute {
            state_conditions: BTreeMap::from([(StateGroupId(1), StateValueId(1))]),
            switch_conditions: BTreeMap::new(),
            target_segment_id: SegmentId(1),
            priority: 10,
        },
        StateSwitchRoute {
            state_conditions: BTreeMap::from([(StateGroupId(1), StateValueId(2))]),
            switch_conditions: BTreeMap::new(),
            target_segment_id: SegmentId(2),
            priority: 20,
        },
        StateSwitchRoute {
            state_conditions: BTreeMap::from([(StateGroupId(1), StateValueId(3))]),
            switch_conditions: BTreeMap::new(),
            target_segment_id: SegmentId(3),
            priority: 30,
        },
        StateSwitchRoute {
            state_conditions: BTreeMap::from([(StateGroupId(1), StateValueId(4))]),
            switch_conditions: BTreeMap::new(),
            target_segment_id: SegmentId(4),
            priority: 40,
        },
    ];

    let default_fade = TransitionFadeSpec {
        source_fade_out_ms: 220.0,
        source_fade_offset_ms: 0.0,
        dest_fade_in_ms: 180.0,
        dest_fade_offset_ms: 0.0,
        curve: CrossfadeCurveKind::EqualPowerCosSin,
        play_source_post_exit: true,
        play_dest_pre_entry: true,
    };

    let transition_rules = vec![
        TransitionRuleSpec {
            rule_id: 1,
            priority: 100,
            source: SegmentMatcher::Specific(SegmentId(1)),
            destination: SegmentMatcher::Specific(SegmentId(3)),
            sync_policy: SyncPointPolicy::NextBar,
            fade: default_fade.clone(),
            transition_segment_id: Some(SegmentId(5)),
            destination_jump_cue: None,
        },
        TransitionRuleSpec {
            rule_id: 2,
            priority: 90,
            source: SegmentMatcher::Specific(SegmentId(1)),
            destination: SegmentMatcher::Specific(SegmentId(2)),
            sync_policy: SyncPointPolicy::NextBeat,
            fade: default_fade.clone(),
            transition_segment_id: None,
            destination_jump_cue: None,
        },
        TransitionRuleSpec {
            rule_id: 3,
            priority: 95,
            source: SegmentMatcher::Specific(SegmentId(2)),
            destination: SegmentMatcher::Specific(SegmentId(3)),
            sync_policy: SyncPointPolicy::NextBar,
            fade: default_fade.clone(),
            transition_segment_id: Some(SegmentId(5)),
            destination_jump_cue: None,
        },
        TransitionRuleSpec {
            rule_id: 4,
            priority: 110,
            source: SegmentMatcher::Specific(SegmentId(3)),
            destination: SegmentMatcher::Specific(SegmentId(4)),
            sync_policy: SyncPointPolicy::ExitCue,
            fade: default_fade.clone(),
            transition_segment_id: None,
            destination_jump_cue: None,
        },
        TransitionRuleSpec {
            rule_id: 5,
            priority: 80,
            source: SegmentMatcher::Specific(SegmentId(4)),
            destination: SegmentMatcher::Specific(SegmentId(1)),
            sync_policy: SyncPointPolicy::ExitCue,
            fade: default_fade.clone(),
            transition_segment_id: None,
            destination_jump_cue: None,
        },
        TransitionRuleSpec {
            rule_id: 6,
            priority: 50,
            source: SegmentMatcher::Any,
            destination: SegmentMatcher::Specific(SegmentId(1)),
            sync_policy: SyncPointPolicy::NextBar,
            fade: default_fade,
            transition_segment_id: None,
            destination_jump_cue: None,
        },
    ];

    let mut stingers = BTreeMap::new();
    stingers.insert(
        StingerId(1),
        StingerRuleSpec {
            id: StingerId(1),
            name_zh: "暴击提示音".to_string(),
            trigger_name_zh: "触发暴击".to_string(),
            segment_id: SegmentId(5),
            sync_policy: SyncPointPolicy::NextBeat,
            duck_main_db: -6.0,
            duck_attack_ms: 15.0,
            duck_release_ms: 180.0,
            allow_retrigger: true,
        },
    );
    stingers.insert(
        StingerId(2),
        StingerRuleSpec {
            id: StingerId(2),
            name_zh: "发现敌人".to_string(),
            trigger_name_zh: "敌方警觉".to_string(),
            segment_id: SegmentId(5),
            sync_policy: SyncPointPolicy::Immediate,
            duck_main_db: -8.0,
            duck_attack_ms: 10.0,
            duck_release_ms: 220.0,
            allow_retrigger: false,
        },
    );

    let doc = AdaptiveMusicDocument {
        schema_version: 1,
        title_zh: "商业级游戏交互动态音乐工程".to_string(),
        initial_segment_id: Some(SegmentId(1)),
        segments,
        rtpc_params,
        state_groups,
        switch_groups,
        routes,
        transition_rules,
        stingers,
        checksum_fnv1a: 0,
    };
    let doc = doc.with_computed_checksum()?;
    doc.validate()?;
    Ok(doc)
}
