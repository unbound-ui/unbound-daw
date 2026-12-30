use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::id::AudioAssetId;
use crate::model::Project;
use crate::patch::NonEmptyString;
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

use super::*;

fn empty_project() -> Result<Project, Box<dyn std::error::Error>> {
    let name = NonEmptyString::new("AdaptiveMusicTestProject")?;
    let timebase = Timebase::new(
        BpmMilli::new(120_000)?,
        TimeSignature::new(4, BeatUnit::Quarter)?,
    );
    Ok(Project::new(name, timebase))
}

fn default_fade_spec() -> TransitionFadeSpec {
    TransitionFadeSpec {
        source_fade_out_ms: 250.0,
        source_fade_offset_ms: 0.0,
        dest_fade_in_ms: 200.0,
        dest_fade_offset_ms: -50.0,
        curve: CrossfadeCurveKind::EqualPowerCosSin,
        play_source_post_exit: true,
        play_dest_pre_entry: true,
    }
}

fn make_layer(id: u32, rtpc_binding: Option<RtpcLayerBinding>) -> VerticalTrackLayer {
    VerticalTrackLayer {
        id: VerticalLayerId(id),
        name_zh: format!("垂直层-{id}"),
        asset_id: AudioAssetId::new(u64::from(id) + 100),
        base_gain_db: 0.0,
        pan: 0.0,
        muted: false,
        soloed: false,
        rtpc_binding,
    }
}

fn make_segment(id: u32, name_zh: &str) -> MusicSegmentSpec {
    MusicSegmentSpec {
        id: SegmentId(id),
        name_zh: name_zh.to_string(),
        bpm_milli: 120_000,
        time_sig_numerator: 4,
        time_sig_denominator: 4,
        total_length_ticks: 19_200,
        entry_cue_tick: 1_920,
        exit_cue_tick: 17_280,
        loop_enabled: true,
        custom_cues: vec![
            CustomCueMarker {
                cue_tag_id: 1,
                label_zh: "副歌切入".to_string(),
                tick: 9_600,
            },
            CustomCueMarker {
                cue_tag_id: 2,
                label_zh: "尾声收束".to_string(),
                tick: 15_360,
            },
        ],
        vertical_layers: vec![make_layer(1, None), make_layer(2, None)],
    }
}

fn sample_document() -> AdaptiveMusicDocument {
    let rtpc_id = RtpcId(1);
    let rtpc_spec = RtpcParameterSpec {
        id: rtpc_id,
        name_zh: "战斗烈度".to_string(),
        min_value: 0.0,
        max_value: 100.0,
        default_value: 25.0,
        smooth_ms: 40.0,
    };
    let binding = RtpcLayerBinding {
        rtpc_id,
        points: vec![
            RtpcCurvePoint {
                x_norm: 0.0,
                y_value: 0.0,
                interp_to_next: CurveInterpolation::SCurve,
            },
            RtpcCurvePoint {
                x_norm: 0.5,
                y_value: 0.8,
                interp_to_next: CurveInterpolation::Linear,
            },
            RtpcCurvePoint {
                x_norm: 1.0,
                y_value: 1.0,
                interp_to_next: CurveInterpolation::Step,
            },
        ],
        mute_below_threshold: Some(0.05),
    };

    let mut explore = make_segment(1, "探索主题");
    explore.vertical_layers[1].rtpc_binding = Some(binding);
    let combat = make_segment(2, "战斗主题");
    let bridge = make_segment(3, "战前桥段");
    let stinger_seg = make_segment(4, "胜利提示音");

    let mut segments = BTreeMap::new();
    segments.insert(explore.id, explore);
    segments.insert(combat.id, combat);
    segments.insert(bridge.id, bridge);
    segments.insert(stinger_seg.id, stinger_seg);

    let mut rtpc_params = BTreeMap::new();
    rtpc_params.insert(rtpc_id, rtpc_spec);

    let mut state_groups = BTreeMap::new();
    let mut game_states = BTreeMap::new();
    game_states.insert(StateValueId(1), "探索".to_string());
    game_states.insert(StateValueId(2), "战斗".to_string());
    state_groups.insert(StateGroupId(1), game_states);

    let mut switch_groups = BTreeMap::new();
    let mut terrain_switches = BTreeMap::new();
    terrain_switches.insert(SwitchValueId(1), "平原".to_string());
    terrain_switches.insert(SwitchValueId(2), "遗迹".to_string());
    switch_groups.insert(SwitchGroupId(1), terrain_switches);

    let mut route_explore_states = BTreeMap::new();
    route_explore_states.insert(StateGroupId(1), StateValueId(1));
    let mut route_combat_states = BTreeMap::new();
    route_combat_states.insert(StateGroupId(1), StateValueId(2));
    let mut route_combat_switches = BTreeMap::new();
    route_combat_switches.insert(SwitchGroupId(1), SwitchValueId(2));

    let routes = vec![
        StateSwitchRoute {
            state_conditions: route_explore_states,
            switch_conditions: BTreeMap::new(),
            target_segment_id: SegmentId(1),
            priority: 10,
        },
        StateSwitchRoute {
            state_conditions: route_combat_states.clone(),
            switch_conditions: BTreeMap::new(),
            target_segment_id: SegmentId(2),
            priority: 10,
        },
        StateSwitchRoute {
            state_conditions: route_combat_states,
            switch_conditions: route_combat_switches,
            target_segment_id: SegmentId(3),
            priority: 20,
        },
    ];

    let transition_rules = vec![
        TransitionRuleSpec {
            rule_id: 1,
            priority: 1,
            source: SegmentMatcher::Any,
            destination: SegmentMatcher::Any,
            sync_policy: SyncPointPolicy::NextBar,
            fade: default_fade_spec(),
            transition_segment_id: None,
            destination_jump_cue: None,
        },
        TransitionRuleSpec {
            rule_id: 2,
            priority: 5,
            source: SegmentMatcher::Specific(SegmentId(1)),
            destination: SegmentMatcher::Specific(SegmentId(2)),
            sync_policy: SyncPointPolicy::NextBeat,
            fade: default_fade_spec(),
            transition_segment_id: Some(SegmentId(3)),
            destination_jump_cue: Some(1),
        },
    ];

    let mut stingers = BTreeMap::new();
    stingers.insert(
        StingerId(1),
        StingerRuleSpec {
            id: StingerId(1),
            name_zh: "首领破防提示".to_string(),
            trigger_name_zh: "触发破防".to_string(),
            segment_id: SegmentId(4),
            sync_policy: SyncPointPolicy::NextBeat,
            duck_main_db: -6.0,
            duck_attack_ms: 15.0,
            duck_release_ms: 250.0,
            allow_retrigger: true,
        },
    );

    let mut doc = AdaptiveMusicDocument {
        schema_version: ADAPTIVE_MUSIC_SCHEMA_VERSION,
        title_zh: "主线关卡交互音乐".to_string(),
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
    if let Ok(checksum) = doc.compute_checksum() {
        doc.checksum_fnv1a = checksum;
    }
    doc
}

#[test]
fn sample_document_validates_and_computes_segment_regions() -> Result<(), AdaptiveMusicError> {
    let doc = sample_document();
    doc.validate()?;
    let seg = doc
        .segments
        .get(&SegmentId(1))
        .ok_or(AdaptiveMusicError::MissingInitialSegment {
            segment_id: SegmentId(1),
        })?;
    assert_eq!(seg.pre_entry_ticks(), 1_920);
    assert_eq!(seg.body_length_ticks(), 15_360);
    assert_eq!(seg.post_exit_ticks(), 1_920);
    assert!(seg.has_custom_cue(1));
    assert!(!seg.has_custom_cue(99));
    Ok(())
}

#[test]
fn segment_cue_invariants_and_layer_limits_enforced() {
    let empty_rtpc = BTreeMap::new();

    let mut seg = make_segment(10, "边界段");
    seg.entry_cue_tick = 0;
    seg.exit_cue_tick = seg.total_length_ticks;
    assert_eq!(seg.validate(&empty_rtpc), Ok(()));

    seg.entry_cue_tick = 4_000;
    seg.exit_cue_tick = 4_000;
    assert!(matches!(
        seg.validate(&empty_rtpc),
        Err(AdaptiveMusicError::InvalidSegmentCueWindow { .. })
    ));

    seg.entry_cue_tick = 5_000;
    seg.exit_cue_tick = 4_000;
    assert!(matches!(
        seg.validate(&empty_rtpc),
        Err(AdaptiveMusicError::InvalidSegmentCueWindow { .. })
    ));

    seg.entry_cue_tick = 1_000;
    seg.exit_cue_tick = seg.total_length_ticks + 1;
    assert!(matches!(
        seg.validate(&empty_rtpc),
        Err(AdaptiveMusicError::InvalidSegmentCueWindow { .. })
    ));

    let mut full_layers = make_segment(11, "满载16层");
    full_layers.vertical_layers = (1..=MAX_VERTICAL_LAYERS_PER_SEGMENT as u32)
        .map(|i| make_layer(i, None))
        .collect();
    assert_eq!(full_layers.validate(&empty_rtpc), Ok(()));

    full_layers.vertical_layers.push(make_layer(17, None));
    assert!(matches!(
        full_layers.validate(&empty_rtpc),
        Err(AdaptiveMusicError::VerticalLayerLimitExceeded {
            count: 17,
            max: 16,
            ..
        })
    ));

    let mut dup_layer = make_segment(12, "重复层");
    dup_layer.vertical_layers = vec![make_layer(1, None), make_layer(1, None)];
    assert!(matches!(
        dup_layer.validate(&empty_rtpc),
        Err(AdaptiveMusicError::DuplicateVerticalLayerId { .. })
    ));
}

#[test]
fn segment_custom_cue_and_audible_rules() {
    let empty_rtpc = BTreeMap::new();
    let mut seg = make_segment(20, "标记校验段");
    seg.custom_cues[0].tick = seg.total_length_ticks + 1;
    assert!(matches!(
        seg.validate(&empty_rtpc),
        Err(AdaptiveMusicError::CustomCueOutOfBounds { .. })
    ));

    let mut dup_cue = make_segment(21, "重复标记段");
    dup_cue.custom_cues.push(CustomCueMarker {
        cue_tag_id: 1,
        label_zh: "重复".to_string(),
        tick: 1_000,
    });
    assert!(matches!(
        dup_cue.validate(&empty_rtpc),
        Err(AdaptiveMusicError::DuplicateCustomCueTag { .. })
    ));

    let mut audible_seg = make_segment(22, "独奏静音段");
    assert!(audible_seg.effective_layer_audible(VerticalLayerId(1)));
    assert!(audible_seg.effective_layer_audible(VerticalLayerId(2)));
    audible_seg.vertical_layers[0].muted = true;
    assert!(!audible_seg.effective_layer_audible(VerticalLayerId(1)));
    assert!(audible_seg.effective_layer_audible(VerticalLayerId(2)));
    audible_seg.vertical_layers[0].soloed = true;
    assert!(audible_seg.effective_layer_audible(VerticalLayerId(1)));
    assert!(!audible_seg.effective_layer_audible(VerticalLayerId(2)));
}

#[test]
fn rtpc_five_curves_accuracy_within_1e_12() -> Result<(), AdaptiveMusicError> {
    let spec = RtpcParameterSpec {
        id: RtpcId(7),
        name_zh: "能量强度".to_string(),
        min_value: 0.0,
        max_value: 100.0,
        default_value: 50.0,
        smooth_ms: 20.0,
    };

    let test_inputs = [0.0_f64, 12.5, 25.0, 50.0, 75.0, 87.5, 100.0];
    let y0 = 0.2_f64;
    let y1 = 1.8_f64;

    for interp in [
        CurveInterpolation::Linear,
        CurveInterpolation::SCurve,
        CurveInterpolation::Logarithmic,
        CurveInterpolation::Exponential,
        CurveInterpolation::Step,
    ] {
        let binding = RtpcLayerBinding {
            rtpc_id: spec.id,
            points: vec![
                RtpcCurvePoint {
                    x_norm: 0.0,
                    y_value: y0,
                    interp_to_next: interp,
                },
                RtpcCurvePoint {
                    x_norm: 1.0,
                    y_value: y1,
                    interp_to_next: CurveInterpolation::Linear,
                },
            ],
            mute_below_threshold: None,
        };
        for &raw in &test_inputs {
            let u = raw / 100.0;
            let expected_t = match interp {
                CurveInterpolation::Linear => u,
                CurveInterpolation::SCurve => u * u * (3.0 - 2.0 * u),
                CurveInterpolation::Logarithmic => (1.0 + 9.0 * u).log10(),
                CurveInterpolation::Exponential => (10.0_f64.powf(u) - 1.0) / 9.0,
                CurveInterpolation::Step => {
                    if u < 1.0 {
                        0.0
                    } else {
                        1.0
                    }
                }
            };
            let expected = y0 + (y1 - y0) * expected_t;
            let actual = AdaptiveMusicDocument::evaluate_rtpc_curve(&binding, raw, &spec)?;
            assert!(
                (actual - expected).abs() <= 1e-12,
                "curve {interp:?} at raw={raw}: actual={actual}, expected={expected}"
            );
        }
    }

    for &u in &[0.0_f64, 0.2, 0.5, 0.8, 1.0] {
        let log_v = CurveInterpolation::Logarithmic.evaluate_unit(u);
        let roundtrip = CurveInterpolation::Exponential.evaluate_unit(log_v);
        assert!((roundtrip - u).abs() <= 1e-12);
    }

    Ok(())
}

#[test]
fn rtpc_mute_threshold_clamping_and_validation() -> Result<(), AdaptiveMusicError> {
    let spec = RtpcParameterSpec {
        id: RtpcId(3),
        name_zh: "潜行警觉".to_string(),
        min_value: -10.0,
        max_value: 10.0,
        default_value: 0.0,
        smooth_ms: 15.0,
    };
    let binding = RtpcLayerBinding {
        rtpc_id: spec.id,
        points: vec![
            RtpcCurvePoint {
                x_norm: 0.2,
                y_value: 0.1,
                interp_to_next: CurveInterpolation::Linear,
            },
            RtpcCurvePoint {
                x_norm: 0.8,
                y_value: 1.0,
                interp_to_next: CurveInterpolation::Linear,
            },
        ],
        mute_below_threshold: Some(0.25),
    };

    assert_eq!(
        AdaptiveMusicDocument::evaluate_rtpc_curve(&binding, -100.0, &spec)?,
        0.0
    );
    assert!(
        (AdaptiveMusicDocument::evaluate_rtpc_curve(&binding, 100.0, &spec)? - 1.0).abs() <= 1e-12
    );
    assert!(matches!(
        AdaptiveMusicDocument::evaluate_rtpc_curve(&binding, f64::NAN, &spec),
        Err(AdaptiveMusicError::NonFiniteValue {
            field: "rtpc.raw_value"
        })
    ));

    let bad_binding = RtpcLayerBinding {
        rtpc_id: spec.id,
        points: vec![
            RtpcCurvePoint {
                x_norm: 0.5,
                y_value: 0.5,
                interp_to_next: CurveInterpolation::Linear,
            },
            RtpcCurvePoint {
                x_norm: 0.5,
                y_value: 1.0,
                interp_to_next: CurveInterpolation::Linear,
            },
        ],
        mute_below_threshold: None,
    };
    assert!(matches!(
        bad_binding.validate(),
        Err(AdaptiveMusicError::NonMonotonicRtpcCurve { index: 1, .. })
    ));
    Ok(())
}

#[test]
fn state_switch_routing_priority_and_specificity() {
    let doc = sample_document();

    let mut states = BTreeMap::new();
    states.insert(StateGroupId(1), StateValueId(1));
    assert_eq!(
        doc.resolve_target_segment(&states, &BTreeMap::new()),
        Some(SegmentId(1))
    );

    states.insert(StateGroupId(1), StateValueId(2));
    assert_eq!(
        doc.resolve_target_segment(&states, &BTreeMap::new()),
        Some(SegmentId(2))
    );

    let mut switches = BTreeMap::new();
    switches.insert(SwitchGroupId(1), SwitchValueId(2));
    assert_eq!(
        doc.resolve_target_segment(&states, &switches),
        Some(SegmentId(3))
    );

    let mut unmatched = BTreeMap::new();
    unmatched.insert(StateGroupId(99), StateValueId(1));
    assert_eq!(
        doc.resolve_target_segment(&unmatched, &BTreeMap::new()),
        None
    );
}

#[test]
fn transition_rule_any_specific_priority_and_bridge_matching() {
    let mut doc = sample_document();
    doc.transition_rules.push(TransitionRuleSpec {
        rule_id: 3,
        priority: 100,
        source: SegmentMatcher::Specific(SegmentId(1)),
        destination: SegmentMatcher::Any,
        sync_policy: SyncPointPolicy::ExitCue,
        fade: default_fade_spec(),
        transition_segment_id: None,
        destination_jump_cue: None,
    });
    doc.transition_rules.push(TransitionRuleSpec {
        rule_id: 4,
        priority: 100,
        source: SegmentMatcher::Any,
        destination: SegmentMatcher::Specific(SegmentId(2)),
        sync_policy: SyncPointPolicy::Immediate,
        fade: default_fade_spec(),
        transition_segment_id: None,
        destination_jump_cue: None,
    });

    let exact = doc.match_transition_rule(SegmentId(1), SegmentId(2));
    assert_eq!(exact.map(|r| r.rule_id), Some(2));
    assert_eq!(
        exact.and_then(|r| r.transition_segment_id),
        Some(SegmentId(3))
    );

    let src_only = doc.match_transition_rule(SegmentId(1), SegmentId(4));
    assert_eq!(src_only.map(|r| r.rule_id), Some(3));

    let dst_only = doc.match_transition_rule(SegmentId(4), SegmentId(2));
    assert_eq!(dst_only.map(|r| r.rule_id), Some(4));

    let fallback = doc.match_transition_rule(SegmentId(4), SegmentId(3));
    assert_eq!(fallback.map(|r| r.rule_id), Some(1));
}

#[test]
fn validation_rejects_invalid_transition_and_stinger_references() {
    let mut doc = sample_document();
    doc.transition_rules[1].transition_segment_id = Some(SegmentId(999));
    assert!(matches!(
        doc.validate(),
        Err(AdaptiveMusicError::UnknownTransitionSegment {
            rule_id: 2,
            segment_id: SegmentId(999)
        })
    ));

    let mut doc_jump = sample_document();
    doc_jump.transition_rules[1].destination_jump_cue = Some(777);
    assert!(matches!(
        doc_jump.validate(),
        Err(AdaptiveMusicError::UnknownDestinationJumpCue {
            rule_id: 2,
            segment_id: SegmentId(2),
            cue_tag_id: 777
        })
    ));

    let mut doc_grid = sample_document();
    doc_grid.transition_rules[0].sync_policy = SyncPointPolicy::GridTicks(0);
    assert!(matches!(
        doc_grid.validate(),
        Err(AdaptiveMusicError::InvalidSyncPolicyGrid { grid_ticks: 0, .. })
    ));

    let mut doc_stinger = sample_document();
    if let Some(stinger) = doc_stinger.stingers.get_mut(&StingerId(1)) {
        stinger.duck_main_db = -30.0;
    }
    assert!(matches!(
        doc_stinger.validate(),
        Err(AdaptiveMusicError::ValueOutOfRange {
            field: "stinger.duck_main_db",
            ..
        })
    ));
}

#[test]
fn project_extra_fields_roundtrip_is_byte_exact_and_rejects_tampering()
-> Result<(), Box<dyn std::error::Error>> {
    let mut project = empty_project()?;
    assert_eq!(load_adaptive_music_from_project(&project)?, None);

    let doc = sample_document();
    save_adaptive_music_to_project(&mut project, &doc)?;
    assert!(
        project
            .extra_fields
            .contains_key(ADAPTIVE_MUSIC_EXTENSION_KEY)
    );

    let json_a = encode_adaptive_music_json(&doc)?;
    let json_b = encode_adaptive_music_json(&doc)?;
    assert_eq!(json_a, json_b);

    let project_json = serde_json::to_string(&project)?;
    let restored_project: Project = serde_json::from_str(&project_json)?;
    let loaded = load_adaptive_music_from_project(&restored_project)?;
    assert_eq!(loaded, Some(doc.clone()));

    if let Some(loaded_doc) = loaded {
        let reencoded = encode_adaptive_music_json(&loaded_doc)?;
        assert_eq!(json_a, reencoded);
        assert_eq!(loaded_doc.checksum_fnv1a, doc.checksum_fnv1a);
    }

    let mut tampered_project = restored_project.clone();
    if let Some(entry) = tampered_project
        .extra_fields
        .get_mut(ADAPTIVE_MUSIC_EXTENSION_KEY)
        && let Some(obj) = entry.as_object_mut()
    {
        obj.insert(
            "title_zh".to_string(),
            serde_json::Value::String("被篡改的标题".to_string()),
        );
    }
    assert!(matches!(
        load_adaptive_music_from_project(&tampered_project),
        Err(AdaptiveMusicError::ChecksumMismatch { .. })
    ));

    let tampered_json = json_a.replace("主线关卡交互音乐", "被篡改的标题");
    assert!(matches!(
        decode_adaptive_music_json(&tampered_json),
        Err(AdaptiveMusicError::ChecksumMismatch { .. })
    ));

    let mut corrupt_project = empty_project()?;
    corrupt_project.extra_fields.insert(
        ADAPTIVE_MUSIC_EXTENSION_KEY.to_string(),
        serde_json::json!({ "broken": true }),
    );
    assert!(matches!(
        load_adaptive_music_from_project(&corrupt_project),
        Err(AdaptiveMusicError::SerializationFailed { .. })
    ));

    let mut bad_version = sample_document();
    bad_version.schema_version = 99;
    assert_eq!(
        save_adaptive_music_to_project(&mut corrupt_project, &bad_version),
        Err(AdaptiveMusicError::UnsupportedSchemaVersion { version: 99 })
    );
    Ok(())
}

#[test]
fn source_hygiene_guard() -> Result<(), Box<dyn std::error::Error>> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/adaptive_music_model");
    let slash_comment = concat!("/", "/");
    let block_comment = concat!("/", "*");
    let pat_u = concat!("un", "safe");
    let pat_e = concat!("ex", "tern");
    let pat_hm = concat!("Hash", "Map");
    let pat_hs = concat!("Hash", "Set");
    let call_uw = concat!(".un", "wrap(");
    let call_ex = concat!(".ex", "pect(");
    let call_pn = concat!("pa", "nic!(");
    let call_td = concat!("to", "do!(");
    let call_ui = concat!("unimple", "mented!(");

    let mut checked_files = 0usize;
    for entry in fs::read_dir(&dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        checked_files += 1;
        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_string();
        let content = fs::read_to_string(&path)?;
        assert!(
            !content.contains(slash_comment),
            "{file_name} contains line comment"
        );
        assert!(
            !content.contains(block_comment),
            "{file_name} contains block comment"
        );
        assert!(
            !content.contains(pat_u),
            "{file_name} violates memory-safety policy"
        );
        assert!(
            !content.contains(pat_e),
            "{file_name} violates pure-rust policy"
        );
        assert!(
            !content.contains(pat_hm),
            "{file_name} violates determinism map policy"
        );
        assert!(
            !content.contains(pat_hs),
            "{file_name} violates determinism set policy"
        );
        if file_name != "tests.rs" {
            assert!(
                !content.contains(call_uw),
                "{file_name} violates error handling policy (u)"
            );
            assert!(
                !content.contains(call_ex),
                "{file_name} violates error handling policy (e)"
            );
            assert!(
                !content.contains(call_pn),
                "{file_name} violates error handling policy (p)"
            );
            assert!(
                !content.contains(call_td),
                "{file_name} violates completeness policy (t)"
            );
            assert!(
                !content.contains(call_ui),
                "{file_name} violates completeness policy (i)"
            );
        }
    }
    assert_eq!(checked_files, 9);
    Ok(())
}
