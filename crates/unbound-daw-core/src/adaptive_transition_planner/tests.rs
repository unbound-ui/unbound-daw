use super::*;
use std::collections::BTreeMap;

#[expect(clippy::too_many_arguments)]
fn make_segment(
    segment_id: u32,
    name_zh: &str,
    bpm_milli: u32,
    beats_per_bar: u8,
    beat_unit_den: u8,
    entry_cue_tick: u64,
    exit_cue_tick: u64,
    total_length_ticks: u64,
    loop_enabled: bool,
) -> PlannerSegmentSummary {
    PlannerSegmentSummary {
        segment_id,
        name_zh: name_zh.to_owned(),
        bpm_milli,
        beats_per_bar,
        beat_unit_den,
        total_length_ticks,
        entry_cue_tick,
        exit_cue_tick,
        loop_enabled,
        custom_cues: vec![
            PlannerCustomCue {
                cue_tag_id: 10,
                tick: entry_cue_tick + 1200,
            },
            PlannerCustomCue {
                cue_tag_id: 10,
                tick: entry_cue_tick + 2400,
            },
            PlannerCustomCue {
                cue_tag_id: 20,
                tick: entry_cue_tick + 1800,
            },
        ],
    }
}

#[test]
fn sync_resolver_all_seven_policies_across_four_time_signatures_zero_tick_error() {
    let time_sigs: [(u8, u8, u64, u64); 4] = [
        (3, 4, 960, 2880),
        (4, 4, 960, 3840),
        (6, 8, 480, 2880),
        (7, 8, 480, 3360),
    ];

    for (num, den, expected_beat, expected_bar) in time_sigs {
        assert_eq!(beat_duration_ticks(num, den), Ok(expected_beat));
        assert_eq!(bar_duration_ticks(num, den), Ok(expected_bar));

        let entry = 480u64;
        let exit = entry + expected_bar * 2;
        let now = entry + expected_beat + 137;
        let grid = 240u64;
        let cues = [entry + 600, entry + expected_beat + 300, exit - 100];

        assert_eq!(
            resolve_next_sync_tick(
                now,
                entry,
                exit,
                num,
                den,
                SYNC_POLICY_IMMEDIATE,
                grid,
                &cues
            ),
            Ok(now)
        );
        assert_eq!(
            resolve_next_sync_tick(
                now,
                entry,
                exit,
                num,
                den,
                SYNC_POLICY_NEXT_BEAT,
                grid,
                &cues
            ),
            Ok(entry + expected_beat * 2)
        );
        assert_eq!(
            resolve_next_sync_tick(
                now,
                entry,
                exit,
                num,
                den,
                SYNC_POLICY_NEXT_BAR,
                grid,
                &cues
            ),
            Ok(entry + expected_bar)
        );
        assert_eq!(
            resolve_next_sync_tick(
                entry - 100,
                entry,
                exit,
                num,
                den,
                SYNC_POLICY_ENTRY_CUE,
                grid,
                &cues,
            ),
            Ok(entry)
        );
        assert_eq!(
            resolve_next_sync_tick(
                now,
                entry,
                exit,
                num,
                den,
                SYNC_POLICY_ENTRY_CUE,
                grid,
                &cues
            ),
            Ok(exit)
        );
        assert_eq!(
            resolve_next_sync_tick(
                now,
                entry,
                exit,
                num,
                den,
                SYNC_POLICY_EXIT_CUE,
                grid,
                &cues
            ),
            Ok(exit)
        );

        let expected_grid = entry + (now - entry).div_ceil(grid) * grid;
        assert_eq!(
            resolve_next_sync_tick(
                now,
                entry,
                exit,
                num,
                den,
                SYNC_POLICY_GRID_TICKS,
                grid,
                &cues
            ),
            Ok(expected_grid)
        );
        assert_eq!(
            resolve_next_sync_tick(
                now,
                entry,
                exit,
                num,
                den,
                SYNC_POLICY_CUSTOM_CUE,
                grid,
                &cues
            ),
            Ok(entry + expected_beat + 300)
        );
        assert_eq!(
            resolve_next_sync_tick(
                exit - 50,
                entry,
                exit,
                num,
                den,
                SYNC_POLICY_CUSTOM_CUE,
                grid,
                &cues,
            ),
            Ok(exit)
        );
    }
}

#[test]
fn sync_resolver_rejects_invalid_inputs_and_preserves_u128_sample_precision() {
    assert!(matches!(
        resolve_next_sync_tick(100, 0, 3840, 0, 4, SYNC_POLICY_NEXT_BEAT, 240, &[]),
        Err(TransitionPlannerError::InvalidTimeSignature { .. })
    ));
    assert!(matches!(
        resolve_next_sync_tick(100, 0, 3840, 4, 6, SYNC_POLICY_NEXT_BEAT, 240, &[]),
        Err(TransitionPlannerError::InvalidTimeSignature { .. })
    ));
    assert!(matches!(
        resolve_next_sync_tick(100, 3840, 3840, 4, 4, SYNC_POLICY_NEXT_BEAT, 240, &[]),
        Err(TransitionPlannerError::InvalidSegmentBounds { .. })
    ));
    assert!(matches!(
        resolve_next_sync_tick(100, 0, 3840, 4, 4, SYNC_POLICY_GRID_TICKS, 0, &[]),
        Err(TransitionPlannerError::InvalidGridTicks { grid_ticks: 0 })
    ));
    assert!(matches!(
        resolve_next_sync_tick(100, 0, 3840, 4, 4, 99, 240, &[]),
        Err(TransitionPlannerError::InvalidSyncPolicyCode { code: 99 })
    ));

    let s1 = ticks_to_samples(960, 120_000, 48_000);
    assert_eq!(s1, Ok(24_000));
    let t1 = samples_to_ticks(24_000, 120_000, 48_000);
    assert_eq!(t1, Ok(960));

    let long_ticks = 960u64 * 120 * 60 * 10;
    let long_samples = ticks_to_samples(long_ticks, 120_000, 96_000);
    assert_eq!(long_samples, Ok(3_456_000_000));
    assert_eq!(
        samples_to_ticks(3_456_000_000, 120_000, 96_000),
        Ok(long_ticks)
    );
}

#[test]
fn fade_window_pre_entry_post_exit_and_bridge_splicing_have_no_underflow() {
    let source = make_segment(1, "探索", 120_000, 4, 4, 480, 4320, 5280, true);
    let dest = make_segment(2, "战斗", 120_000, 4, 4, 960, 8640, 9600, true);
    let bridge = make_segment(3, "过门桥段", 120_000, 4, 4, 240, 2160, 2640, false);

    let direct_req = TransitionPlanRequest {
        source: source.clone(),
        destination: dest.clone(),
        bridge: None,
        now_tick: 1500,
        timeline_origin_sample: 0,
        sample_rate_hz: 48_000,
        sync_policy_code: SYNC_POLICY_NEXT_BEAT,
        grid_ticks: 0,
        target_custom_cue_tag: None,
        fade: PlannerFadeConfig {
            source_fade_out_ms: 250.0,
            source_fade_offset_ms: 0.0,
            dest_fade_in_ms: 200.0,
            dest_fade_offset_ms: 0.0,
            curve_code: FADE_CURVE_EQUAL_POWER_COS_SIN,
            play_source_post_exit: true,
            play_dest_pre_entry: true,
        },
    };
    let direct_res = plan_horizontal_transition(&direct_req);
    assert!(direct_res.is_ok());
    let Ok(direct) = direct_res else { return };
    assert_eq!(direct.sync_tick, 2400);
    assert_eq!(direct.sync_sample, 60_000);
    assert_eq!(direct.bridge_segment_id, None);
    assert_eq!(direct.bridge_entry_sample, None);
    assert_eq!(direct.bridge_exit_sample, None);
    assert_eq!(direct.source_fade_out.start_sample, 60_000);
    assert_eq!(direct.source_fade_out.end_sample, 72_000);
    assert_eq!(direct.dest_pre_entry_start_sample, 36_000);
    assert_eq!(direct.dest_fade_in.start_sample, 36_000);
    assert_eq!(direct.dest_fade_in.end_sample, 45_600);

    let bridged_req = TransitionPlanRequest {
        bridge: Some(bridge),
        ..direct_req.clone()
    };
    let bridged_res = plan_horizontal_transition(&bridged_req);
    assert!(bridged_res.is_ok());
    let Ok(bridged) = bridged_res else { return };
    assert_eq!(bridged.bridge_segment_id, Some(3));
    assert_eq!(bridged.bridge_entry_sample, Some(60_000));
    assert_eq!(bridged.bridge_exit_sample, Some(108_000));
    assert_eq!(bridged.dest_pre_entry_start_sample, 84_000);
    assert_eq!(bridged.dest_fade_in.start_sample, 84_000);
    assert_eq!(bridged.dest_fade_in.end_sample, 93_600);

    let clamp_req = TransitionPlanRequest {
        now_tick: 100,
        sync_policy_code: SYNC_POLICY_IMMEDIATE,
        fade: PlannerFadeConfig {
            play_source_post_exit: false,
            play_dest_pre_entry: true,
            source_fade_out_ms: 500.0,
            dest_fade_in_ms: 200.0,
            ..PlannerFadeConfig::default()
        },
        ..direct_req
    };
    let clamp_res = plan_horizontal_transition(&clamp_req);
    assert!(clamp_res.is_ok());
    let Ok(clamped) = clamp_res else { return };
    assert_eq!(clamped.sync_sample, 2_500);
    assert_eq!(clamped.source_fade_out.start_sample, 0);
    assert_eq!(clamped.source_fade_out.end_sample, 2_500);
    assert_eq!(clamped.dest_pre_entry_start_sample, 0);
}

#[test]
fn graph_audit_detects_all_five_diagnostic_kinds_and_passes_clean_graph() {
    let seg_explore = make_segment(1, "探索", 120_000, 4, 4, 0, 3840, 4320, true);
    let seg_combat = make_segment(2, "战斗", 120_000, 4, 4, 0, 3840, 4320, true);
    let seg_bridge = make_segment(3, "过渡桥", 120_000, 4, 4, 0, 960, 1440, false);

    let clean_rules = vec![
        PlannerRuleSummary {
            rule_id: 101,
            priority: 10,
            source: PlannerSegmentMatcher::Specific(1),
            destination: PlannerSegmentMatcher::Specific(2),
            sync_policy_code: SYNC_POLICY_NEXT_BAR,
            grid_ticks: 0,
            target_custom_cue_tag: None,
            bridge_segment_id: Some(3),
            fade: PlannerFadeConfig::default(),
        },
        PlannerRuleSummary {
            rule_id: 102,
            priority: 10,
            source: PlannerSegmentMatcher::Specific(2),
            destination: PlannerSegmentMatcher::Specific(1),
            sync_policy_code: SYNC_POLICY_NEXT_BEAT,
            grid_ticks: 0,
            target_custom_cue_tag: None,
            bridge_segment_id: None,
            fade: PlannerFadeConfig::default(),
        },
    ];
    let clean_diags = audit_transition_graph(
        &[seg_explore.clone(), seg_combat.clone(), seg_bridge],
        &clean_rules,
        Some(1),
    );
    assert!(clean_diags.is_empty());

    let seg_dead = make_segment(4, "结局死锁", 120_000, 4, 4, 0, 3840, 3840, false);
    let seg_orphan = make_segment(5, "孤立段落", 120_000, 4, 4, 0, 3840, 3840, true);
    let broken_rules = vec![
        PlannerRuleSummary {
            rule_id: 201,
            priority: 5,
            source: PlannerSegmentMatcher::Specific(1),
            destination: PlannerSegmentMatcher::Specific(2),
            sync_policy_code: SYNC_POLICY_IMMEDIATE,
            grid_ticks: 0,
            target_custom_cue_tag: None,
            bridge_segment_id: None,
            fade: PlannerFadeConfig::default(),
        },
        PlannerRuleSummary {
            rule_id: 202,
            priority: 5,
            source: PlannerSegmentMatcher::Specific(1),
            destination: PlannerSegmentMatcher::Specific(2),
            sync_policy_code: SYNC_POLICY_IMMEDIATE,
            grid_ticks: 0,
            target_custom_cue_tag: None,
            bridge_segment_id: Some(999),
            fade: PlannerFadeConfig::default(),
        },
        PlannerRuleSummary {
            rule_id: 203,
            priority: 5,
            source: PlannerSegmentMatcher::Specific(2),
            destination: PlannerSegmentMatcher::Specific(1),
            sync_policy_code: SYNC_POLICY_IMMEDIATE,
            grid_ticks: 0,
            target_custom_cue_tag: None,
            bridge_segment_id: None,
            fade: PlannerFadeConfig::default(),
        },
        PlannerRuleSummary {
            rule_id: 204,
            priority: 1,
            source: PlannerSegmentMatcher::Specific(1),
            destination: PlannerSegmentMatcher::Specific(4),
            sync_policy_code: SYNC_POLICY_EXIT_CUE,
            grid_ticks: 0,
            target_custom_cue_tag: None,
            bridge_segment_id: None,
            fade: PlannerFadeConfig::default(),
        },
    ];

    let diags = audit_transition_graph(
        &[seg_explore, seg_combat, seg_dead, seg_orphan],
        &broken_rules,
        Some(1),
    );
    assert!(
        diags.iter().any(|d| {
            d.kind == GraphDiagnosticKind::DeadEndSegment && d.segment_ids.contains(&4)
        })
    );
    assert!(diags.iter().any(|d| {
        d.kind == GraphDiagnosticKind::UnreachableSegment && d.segment_ids.contains(&5)
    }));
    assert!(diags.iter().any(|d| {
        d.kind == GraphDiagnosticKind::ZeroDurationCycle && d.segment_ids == vec![1, 2]
    }));
    assert!(diags.iter().any(|d| {
        d.kind == GraphDiagnosticKind::AmbiguousTransitionRule && d.rule_ids == vec![201, 202]
    }));
    assert!(diags.iter().any(|d| {
        d.kind == GraphDiagnosticKind::InvalidTransitionBridge && d.segment_ids == vec![999]
    }));
}

#[test]
fn scenario_script_replay_and_json_csv_export_are_byte_for_byte_deterministic() {
    let mut segments = BTreeMap::new();
    segments.insert(
        1,
        make_segment(1, "探索", 120_000, 4, 4, 480, 4320, 5280, true),
    );
    segments.insert(
        2,
        make_segment(2, "战斗", 120_000, 4, 4, 480, 8160, 9120, true),
    );
    segments.insert(
        3,
        make_segment(3, "过门桥", 120_000, 4, 4, 0, 1920, 2400, false),
    );
    segments.insert(
        4,
        make_segment(4, "胜利", 120_000, 3, 4, 0, 5760, 6240, false),
    );

    let mut combat_state = BTreeMap::new();
    combat_state.insert(1, 2);
    let mut victory_switch = BTreeMap::new();
    victory_switch.insert(1, 9);

    let routes = vec![
        PlannerStateSwitchRoute {
            state_conditions: combat_state,
            switch_conditions: BTreeMap::new(),
            target_segment_id: 2,
            priority: 10,
        },
        PlannerStateSwitchRoute {
            state_conditions: BTreeMap::new(),
            switch_conditions: victory_switch,
            target_segment_id: 4,
            priority: 20,
        },
    ];

    let rules = vec![
        PlannerRuleSummary {
            rule_id: 1,
            priority: 10,
            source: PlannerSegmentMatcher::Specific(1),
            destination: PlannerSegmentMatcher::Specific(2),
            sync_policy_code: SYNC_POLICY_NEXT_BEAT,
            grid_ticks: 0,
            target_custom_cue_tag: None,
            bridge_segment_id: Some(3),
            fade: PlannerFadeConfig::default(),
        },
        PlannerRuleSummary {
            rule_id: 2,
            priority: 5,
            source: PlannerSegmentMatcher::Any,
            destination: PlannerSegmentMatcher::Specific(4),
            sync_policy_code: SYNC_POLICY_NEXT_BAR,
            grid_ticks: 0,
            target_custom_cue_tag: None,
            bridge_segment_id: None,
            fade: PlannerFadeConfig::default(),
        },
    ];

    let mut stingers = BTreeMap::new();
    stingers.insert(
        7,
        PlannerStingerSummary {
            stinger_id: 7,
            name_zh: String::from("发现敌人号角"),
            sync_policy_code: SYNC_POLICY_NEXT_BEAT,
            grid_ticks: 0,
            target_custom_cue_tag: None,
            duck_main_db: -6.0,
        },
    );

    let graph = PlannerGraphSnapshot {
        initial_segment_id: Some(1),
        segments,
        routes,
        rules,
        stingers,
    };

    let events = vec![
        ScenarioScriptEvent {
            time_samples: 40_000,
            action: ScenarioEventAction::SetRtpc {
                rtpc_id: 1,
                value: 0.75,
            },
            note_zh: String::from("紧张度拉升,准备接敌"),
        },
        ScenarioScriptEvent {
            time_samples: 50_000,
            action: ScenarioEventAction::TriggerStinger { stinger_id: 7 },
            note_zh: String::from("触发警示音"),
        },
        ScenarioScriptEvent {
            time_samples: 55_000,
            action: ScenarioEventAction::SetState {
                group_id: 1,
                value_id: 2,
            },
            note_zh: String::from("进入遭遇战"),
        },
        ScenarioScriptEvent {
            time_samples: 220_000,
            action: ScenarioEventAction::SetSwitch {
                group_id: 1,
                value_id: 9,
            },
            note_zh: String::from("首领击败"),
        },
        ScenarioScriptEvent {
            time_samples: 350_000,
            action: ScenarioEventAction::ForceSegment { segment_id: 1 },
            note_zh: String::from("返回探索"),
        },
    ];

    let run_a_res = run_deterministic_scenario_script(&graph, &events, 48_000, 480_000);
    let run_b_res = run_deterministic_scenario_script(&graph, &events, 48_000, 480_000);
    assert!(run_a_res.is_ok());
    assert!(run_b_res.is_ok());
    let (Ok(run_a), Ok(run_b)) = (run_a_res, run_b_res) else {
        return;
    };

    assert_eq!(run_a, run_b);
    assert_eq!(run_a.transitions.len(), 3);
    assert_eq!(run_a.transitions[0].bridge_segment_id, Some(3));
    assert_eq!(verify_scenario_timeline_checksum(&run_a), Ok(true));

    let mut tampered = run_a.clone();
    tampered.total_duration_samples += 1;
    assert_eq!(verify_scenario_timeline_checksum(&tampered), Ok(false));

    let json_a = export_scenario_timeline_json(&run_a);
    let json_b = export_scenario_timeline_json(&run_b);
    assert!(json_a.is_ok());
    assert_eq!(json_a, json_b);

    let csv_a = export_scenario_timeline_csv(&run_a);
    let csv_b = export_scenario_timeline_csv(&run_b);
    assert_eq!(csv_a, csv_b);
    assert!(csv_a.starts_with(
        "sequence_index,trigger_sample,executed_sample,event_kind_zh,from_segment_id,to_segment_id,detail_zh\n"
    ));
    assert!(csv_a.contains("\"RTPC 1 = 0.7500（紧张度拉升,准备接敌）\""));
}

#[test]
fn source_hygiene_guard() {
    let module_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("adaptive_transition_planner");
    let entries = std::fs::read_dir(&module_dir);
    assert!(entries.is_ok());
    let Ok(entries) = entries else { return };

    let slash_slash = concat!("/", "/");
    let slash_star = concat!("/", "*");
    let kw_u = concat!("un", "safe");
    let kw_e = concat!("ex", "tern");
    let kw_hm = concat!("Hash", "Map");
    let kw_hs = concat!("Hash", "Set");
    let call_uw = concat!(".un", "wrap(");
    let call_ex = concat!(".ex", "pect(");
    let macro_p = concat!("pa", "nic!");
    let macro_t = concat!("to", "do!");
    let macro_ui = concat!("unimple", "mented!");

    let mut checked_files = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        checked_files += 1;
        let is_tests = path.file_name().and_then(|s| s.to_str()) == Some("tests.rs");
        let Ok(content) = std::fs::read_to_string(&path) else {
            continue;
        };
        assert!(!content.contains(slash_slash), "line comment in {:?}", path);
        assert!(!content.contains(slash_star), "block comment in {:?}", path);
        assert!(!content.contains(kw_u), "forbidden kw_u in {:?}", path);
        assert!(!content.contains(kw_e), "forbidden kw_e in {:?}", path);
        assert!(!content.contains(kw_hm), "forbidden kw_hm in {:?}", path);
        assert!(!content.contains(kw_hs), "forbidden kw_hs in {:?}", path);
        if !is_tests {
            assert!(
                !content.contains(call_uw),
                "forbidden call_uw in {:?}",
                path
            );
            assert!(
                !content.contains(call_ex),
                "forbidden call_ex in {:?}",
                path
            );
            assert!(
                !content.contains(macro_p),
                "forbidden macro_p in {:?}",
                path
            );
            assert!(
                !content.contains(macro_t),
                "forbidden macro_t in {:?}",
                path
            );
            assert!(
                !content.contains(macro_ui),
                "forbidden macro_ui in {:?}",
                path
            );
        }
    }
    assert_eq!(checked_files, 9);
}
