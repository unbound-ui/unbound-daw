use std::collections::BTreeMap;

use super::cc_mapper::{CC1_MODULATION, CC11_EXPRESSION, CC21_VIBRATO, evaluate_velocity_curve};
use super::{
    ArticulationGroupBlueprint, ArticulationMode, ArticulationSlotBlueprint, ArticulationSpanInput,
    CcCurveShape, CompileError, CompileTimelineRequest, CompiledMapBlueprint, CompiledMidiKind,
    CompiledTempoTimeline, DEFAULT_PPQ, DynamicCrossfadeSpec, EXPRESSION_MAP_SCHEMA_VERSION,
    LegatoConfig, LegatoOverlapDetector, LookaheadClampPolicy, LookaheadSpec, LookaheadUnit,
    SORT_ORDER_BANK_LSB, SORT_ORDER_BANK_MSB, SORT_ORDER_CC, SORT_ORDER_KEYSWITCH_ON,
    SORT_ORDER_NOTE_ON, SORT_ORDER_PROGRAM_CHANGE, TempoSegment, TimelineNoteInput, TriggerAction,
    blueprint_fingerprint, compile_timeline, decode_blueprint_json, decode_expressionmap_xml,
    encode_blueprint_json, encode_expressionmap_xml,
};

fn build_orchestral_strings_blueprint() -> CompiledMapBlueprint {
    let mut groups = BTreeMap::new();
    groups.insert(
        0,
        ArticulationGroupBlueprint {
            id: 0,
            name: "Bow Technique".to_string(),
            default_slot_id: Some(1),
        },
    );
    groups.insert(
        1,
        ArticulationGroupBlueprint {
            id: 1,
            name: "Mute State".to_string(),
            default_slot_id: None,
        },
    );

    let mut slots = BTreeMap::new();
    slots.insert(
        1,
        ArticulationSlotBlueprint {
            id: 1,
            name: "Sustain".to_string(),
            short_label: "Sus".to_string(),
            group_id: 0,
            mode: ArticulationMode::Direction,
            triggers: vec![TriggerAction::KeyswitchNote {
                pitch: 24,
                velocity: 100,
                latch: true,
            }],
            release_triggers: vec![],
            lookahead: LookaheadSpec {
                note_pre_delay: LookaheadUnit::Milliseconds(60.0),
                keyswitch_lead: LookaheadUnit::Milliseconds(2.0),
                clamp_policy: LookaheadClampPolicy::ClampAndWarn,
            },
            dynamic_rule: DynamicCrossfadeSpec {
                enable_velocity_to_cc1: true,
                enable_velocity_to_cc11: true,
                cc1_gamma: 1.0,
                cc1_min: 10,
                cc1_max: 127,
                cc11_floor: 32,
                cc11_ceil: 127,
                curve_shape: CcCurveShape::Linear,
                min_delta_threshold: 0,
                cc21_vibrato_default: Some(64),
            },
            retrigger_on_same_slot: false,
            legato_eligible: false,
            priority: 100,
        },
    );
    slots.insert(
        2,
        ArticulationSlotBlueprint {
            id: 2,
            name: "Legato".to_string(),
            short_label: "Leg".to_string(),
            group_id: 0,
            mode: ArticulationMode::Direction,
            triggers: vec![TriggerAction::KeyswitchNote {
                pitch: 25,
                velocity: 100,
                latch: true,
            }],
            release_triggers: vec![],
            lookahead: LookaheadSpec {
                note_pre_delay: LookaheadUnit::Milliseconds(80.0),
                keyswitch_lead: LookaheadUnit::Milliseconds(2.5),
                clamp_policy: LookaheadClampPolicy::ClampAndWarn,
            },
            dynamic_rule: DynamicCrossfadeSpec::default(),
            retrigger_on_same_slot: false,
            legato_eligible: true,
            priority: 120,
        },
    );
    slots.insert(
        3,
        ArticulationSlotBlueprint {
            id: 3,
            name: "Pizzicato".to_string(),
            short_label: "Pizz".to_string(),
            group_id: 0,
            mode: ArticulationMode::Attribute,
            triggers: vec![TriggerAction::KeyswitchNote {
                pitch: 26,
                velocity: 110,
                latch: false,
            }],
            release_triggers: vec![TriggerAction::ControlChange {
                controller: 64,
                value: 0,
            }],
            lookahead: LookaheadSpec {
                note_pre_delay: LookaheadUnit::Milliseconds(15.0),
                keyswitch_lead: LookaheadUnit::Milliseconds(2.0),
                clamp_policy: LookaheadClampPolicy::ClampAndWarn,
            },
            dynamic_rule: DynamicCrossfadeSpec::default(),
            retrigger_on_same_slot: false,
            legato_eligible: false,
            priority: 150,
        },
    );
    slots.insert(
        4,
        ArticulationSlotBlueprint {
            id: 4,
            name: "Spiccato".to_string(),
            short_label: "Spic".to_string(),
            group_id: 0,
            mode: ArticulationMode::Direction,
            triggers: vec![TriggerAction::KeyswitchNote {
                pitch: 27,
                velocity: 120,
                latch: true,
            }],
            release_triggers: vec![],
            lookahead: LookaheadSpec {
                note_pre_delay: LookaheadUnit::Ticks(16),
                keyswitch_lead: LookaheadUnit::Samples(96),
                clamp_policy: LookaheadClampPolicy::ClampAndWarn,
            },
            dynamic_rule: DynamicCrossfadeSpec::default(),
            retrigger_on_same_slot: true,
            legato_eligible: false,
            priority: 120,
        },
    );
    slots.insert(
        10,
        ArticulationSlotBlueprint {
            id: 10,
            name: "Con Sordino".to_string(),
            short_label: "Sord".to_string(),
            group_id: 1,
            mode: ArticulationMode::Direction,
            triggers: vec![
                TriggerAction::ControlChange {
                    controller: 32,
                    value: 64,
                },
                TriggerAction::ProgramChange {
                    bank_msb: Some(1),
                    bank_lsb: Some(2),
                    program: 5,
                },
            ],
            release_triggers: vec![],
            lookahead: LookaheadSpec::default(),
            dynamic_rule: DynamicCrossfadeSpec::default(),
            retrigger_on_same_slot: false,
            legato_eligible: false,
            priority: 80,
        },
    );

    CompiledMapBlueprint {
        schema_version: EXPRESSION_MAP_SCHEMA_VERSION,
        name: "Strings Ensemble & Solo <Test>".to_string(),
        groups,
        slots,
        default_legato_slot_id: Some(2),
    }
}

fn constant_tempo(bpm: f64) -> Vec<TempoSegment> {
    vec![TempoSegment {
        start_tick: 0,
        start_bpm: bpm,
        end_bpm: None,
        time_signature_num: 4,
        time_signature_den: 4,
    }]
}

#[test]
fn attribute_overrides_direction_and_auto_restores_with_redundancy_suppression() {
    let blueprint = build_orchestral_strings_blueprint();
    let request = CompileTimelineRequest {
        notes: vec![
            TimelineNoteInput {
                note_id: 1,
                start_tick: 960,
                duration_ticks: 480,
                pitch: 60,
                velocity: 90,
                channel: 0,
                attribute_slot_ids: vec![],
            },
            TimelineNoteInput {
                note_id: 2,
                start_tick: 1920,
                duration_ticks: 480,
                pitch: 62,
                velocity: 100,
                channel: 0,
                attribute_slot_ids: vec![3],
            },
            TimelineNoteInput {
                note_id: 3,
                start_tick: 2880,
                duration_ticks: 480,
                pitch: 64,
                velocity: 95,
                channel: 0,
                attribute_slot_ids: vec![],
            },
            TimelineNoteInput {
                note_id: 4,
                start_tick: 3840,
                duration_ticks: 480,
                pitch: 65,
                velocity: 95,
                channel: 0,
                attribute_slot_ids: vec![],
            },
        ],
        articulation_spans: vec![ArticulationSpanInput {
            start_tick: 0,
            end_tick: None,
            slot_id: 1,
            channel: None,
        }],
        map_blueprint: blueprint,
        tempo_segments: constant_tempo(120.0),
        ppq: DEFAULT_PPQ,
        sample_rate: 48_000,
        floor_sample: 0,
        legato_config: LegatoConfig::default(),
    };

    let output = compile_timeline(&request).expect("compile should succeed");
    let keyswitches: Vec<(u8, u32)> = output
        .events
        .iter()
        .filter_map(|ev| match ev.kind {
            CompiledMidiKind::KeyswitchNoteOn { pitch, .. } => Some((pitch, ev.source_slot_id)),
            _ => None,
        })
        .collect();

    assert_eq!(keyswitches, vec![(24, 1), (26, 3), (24, 1)]);
    assert_eq!(output.suppressed_redundant_triggers, 1);

    for pair in output.events.windows(2) {
        let a = (pair[0].sample_frame, pair[0].sort_order);
        let b = (pair[1].sample_frame, pair[1].sort_order);
        assert!(a <= b, "monotonic ordering violated: {:?} > {:?}", a, b);
    }
}

#[test]
fn same_tick_conflict_resolves_by_priority_desc_then_slot_id_asc() {
    let blueprint = build_orchestral_strings_blueprint();
    let request = CompileTimelineRequest {
        notes: vec![TimelineNoteInput {
            note_id: 1,
            start_tick: 960,
            duration_ticks: 480,
            pitch: 67,
            velocity: 100,
            channel: 0,
            attribute_slot_ids: vec![],
        }],
        articulation_spans: vec![
            ArticulationSpanInput {
                start_tick: 960,
                end_tick: None,
                slot_id: 1,
                channel: None,
            },
            ArticulationSpanInput {
                start_tick: 960,
                end_tick: None,
                slot_id: 4,
                channel: None,
            },
            ArticulationSpanInput {
                start_tick: 960,
                end_tick: None,
                slot_id: 2,
                channel: None,
            },
        ],
        map_blueprint: blueprint,
        tempo_segments: constant_tempo(120.0),
        ppq: DEFAULT_PPQ,
        sample_rate: 48_000,
        floor_sample: 0,
        legato_config: LegatoConfig::default(),
    };

    let output = compile_timeline(&request).expect("compile should succeed");
    assert_eq!(output.conflict_diagnostics.len(), 1);
    let diag = &output.conflict_diagnostics[0];
    assert_eq!(diag.tick, 960);
    assert_eq!(diag.group_id, 0);
    assert_eq!(diag.winning_slot_id, 2);
    assert_eq!(diag.suppressed_slot_ids, vec![4, 1]);

    let ks_slots: Vec<u32> = output
        .events
        .iter()
        .filter_map(|ev| match ev.kind {
            CompiledMidiKind::KeyswitchNoteOn { .. } => Some(ev.source_slot_id),
            _ => None,
        })
        .collect();
    assert_eq!(ks_slots, vec![2]);
}

#[test]
fn retrigger_on_same_slot_emits_keyswitch_for_every_note() {
    let blueprint = build_orchestral_strings_blueprint();
    let request = CompileTimelineRequest {
        notes: vec![
            TimelineNoteInput {
                note_id: 1,
                start_tick: 960,
                duration_ticks: 240,
                pitch: 60,
                velocity: 110,
                channel: 0,
                attribute_slot_ids: vec![],
            },
            TimelineNoteInput {
                note_id: 2,
                start_tick: 1920,
                duration_ticks: 240,
                pitch: 62,
                velocity: 110,
                channel: 0,
                attribute_slot_ids: vec![],
            },
        ],
        articulation_spans: vec![ArticulationSpanInput {
            start_tick: 0,
            end_tick: None,
            slot_id: 4,
            channel: None,
        }],
        map_blueprint: blueprint,
        tempo_segments: constant_tempo(120.0),
        ppq: DEFAULT_PPQ,
        sample_rate: 48_000,
        floor_sample: 0,
        legato_config: LegatoConfig::default(),
    };

    let output = compile_timeline(&request).expect("compile should succeed");
    let ks_count = output
        .events
        .iter()
        .filter(|ev| matches!(ev.kind, CompiledMidiKind::KeyswitchNoteOn { pitch: 27, .. }))
        .count();
    assert_eq!(ks_count, 2);
    assert_eq!(output.suppressed_redundant_triggers, 0);
}

#[test]
fn legato_overlap_detector_injects_slot_trims_overlap_and_ignores_chords() {
    let blueprint = build_orchestral_strings_blueprint();
    let notes = vec![
        TimelineNoteInput {
            note_id: 1,
            start_tick: 960,
            duration_ticks: 600,
            pitch: 60,
            velocity: 85,
            channel: 0,
            attribute_slot_ids: vec![],
        },
        TimelineNoteInput {
            note_id: 2,
            start_tick: 1440,
            duration_ticks: 480,
            pitch: 64,
            velocity: 88,
            channel: 0,
            attribute_slot_ids: vec![],
        },
        TimelineNoteInput {
            note_id: 3,
            start_tick: 1440,
            duration_ticks: 480,
            pitch: 67,
            velocity: 88,
            channel: 0,
            attribute_slot_ids: vec![],
        },
        TimelineNoteInput {
            note_id: 4,
            start_tick: 1900,
            duration_ticks: 480,
            pitch: 84,
            velocity: 90,
            channel: 0,
            attribute_slot_ids: vec![],
        },
    ];

    let config = LegatoConfig {
        enabled: true,
        min_overlap_ticks: 15,
        max_legato_interval_semitones: 12,
        target_legato_slot_id: None,
        legato_trim_ticks: Some(30),
    };

    let result = LegatoOverlapDetector::detect(&notes, &blueprint, &config)
        .expect("legato detection should succeed");

    assert_eq!(result.transitions.len(), 1);
    let tr = &result.transitions[0];
    assert_eq!(tr.from_note_id, 1);
    assert_eq!(tr.to_note_id, 2);
    assert_eq!(tr.overlap_ticks, 120);
    assert_eq!(tr.interval_semitones, 4);
    assert_eq!(tr.injected_slot_id, 2);
    assert_eq!(tr.trimmed_from_duration_ticks, Some(510));
    assert_eq!(result.effective_durations.get(&0), Some(&510));
    assert_eq!(result.injected_slots.get(&1), Some(&2));
}

#[test]
fn variable_tempo_and_ramp_lookahead_clamps_safely_at_floor_and_cue_boundary() {
    let tempo_segments = vec![
        TempoSegment {
            start_tick: 0,
            start_bpm: 120.0,
            end_bpm: Some(120.0),
            time_signature_num: 4,
            time_signature_den: 4,
        },
        TempoSegment {
            start_tick: 960,
            start_bpm: 120.0,
            end_bpm: Some(180.0),
            time_signature_num: 4,
            time_signature_den: 4,
        },
        TempoSegment {
            start_tick: 1920,
            start_bpm: 60.0,
            end_bpm: None,
            time_signature_num: 3,
            time_signature_den: 4,
        },
    ];

    let timeline = CompiledTempoTimeline::new(&tempo_segments, DEFAULT_PPQ, 48_000)
        .expect("tempo timeline should build");

    assert_eq!(timeline.tick_to_sample(960), 24_000);
    let ramp_end_sec = timeline.tick_to_seconds(1920);
    let expected_ramp_sec = 0.5 + (60.0 / 60.0) * (180.0_f64 / 120.0_f64).ln();
    assert!((ramp_end_sec - expected_ramp_sec).abs() < 1e-9);

    let after_60bpm_sec = timeline.tick_to_seconds(2880);
    assert!((after_60bpm_sec - (expected_ramp_sec + 1.0)).abs() < 1e-9);

    let blueprint = build_orchestral_strings_blueprint();
    let request = CompileTimelineRequest {
        notes: vec![
            TimelineNoteInput {
                note_id: 10,
                start_tick: 0,
                duration_ticks: 480,
                pitch: 60,
                velocity: 100,
                channel: 0,
                attribute_slot_ids: vec![],
            },
            TimelineNoteInput {
                note_id: 11,
                start_tick: 1920,
                duration_ticks: 480,
                pitch: 64,
                velocity: 100,
                channel: 0,
                attribute_slot_ids: vec![],
            },
        ],
        articulation_spans: vec![
            ArticulationSpanInput {
                start_tick: 0,
                end_tick: None,
                slot_id: 1,
                channel: None,
            },
            ArticulationSpanInput {
                start_tick: 0,
                end_tick: None,
                slot_id: 10,
                channel: None,
            },
        ],
        map_blueprint: blueprint,
        tempo_segments,
        ppq: DEFAULT_PPQ,
        sample_rate: 48_000,
        floor_sample: 1000,
        legato_config: LegatoConfig::default(),
    };

    let output = compile_timeline(&request).expect("compile should succeed");
    assert_eq!(output.clamp_diagnostics.len(), 1);
    let diag = &output.clamp_diagnostics[0];
    assert_eq!(diag.note_id, 10);
    assert_eq!(diag.clamped_sample, 1000);
    assert!(diag.requested_sample < 1000);
    assert!(diag.truncated_ms > 50.0);

    for ev in &output.events {
        assert!(ev.sample_frame >= 1000);
    }

    let note10_events: Vec<&super::CompiledMidiEvent> = output
        .events
        .iter()
        .filter(|ev| ev.sample_frame == 1000)
        .collect();
    let ks_pos = note10_events
        .iter()
        .position(|ev| ev.sort_order == SORT_ORDER_KEYSWITCH_ON);
    let msb_pos = note10_events
        .iter()
        .position(|ev| ev.sort_order == SORT_ORDER_BANK_MSB);
    let lsb_pos = note10_events
        .iter()
        .position(|ev| ev.sort_order == SORT_ORDER_BANK_LSB);
    let pc_pos = note10_events
        .iter()
        .position(|ev| ev.sort_order == SORT_ORDER_PROGRAM_CHANGE);
    let cc_pos = note10_events
        .iter()
        .position(|ev| ev.sort_order == SORT_ORDER_CC);
    let note_pos = note10_events
        .iter()
        .position(|ev| ev.sort_order == SORT_ORDER_NOTE_ON);

    assert!(ks_pos < msb_pos);
    assert!(msb_pos < lsb_pos);
    assert!(lsb_pos < pc_pos);
    assert!(pc_pos < cc_pos);
    assert!(cc_pos < note_pos);
}

#[test]
fn velocity_to_cc1_cc11_curves_and_delta_denoising() {
    assert!((evaluate_velocity_curve(0, CcCurveShape::Linear, 1.0) - 0.0).abs() < 1e-12);
    assert!((evaluate_velocity_curve(127, CcCurveShape::Linear, 1.0) - 1.0).abs() < 1e-12);
    assert!((evaluate_velocity_curve(0, CcCurveShape::SCurve, 1.0) - 0.0).abs() < 1e-12);
    assert!((evaluate_velocity_curve(127, CcCurveShape::SCurve, 1.0) - 1.0).abs() < 1e-12);

    let p_mid = evaluate_velocity_curve(64, CcCurveShape::Power, 2.0);
    let l_mid = evaluate_velocity_curve(64, CcCurveShape::Linear, 1.0);
    assert!(p_mid < l_mid);

    let mut blueprint = build_orchestral_strings_blueprint();
    if let Some(slot) = blueprint.slots.get_mut(&1) {
        slot.dynamic_rule.curve_shape = CcCurveShape::SCurve;
        slot.dynamic_rule.min_delta_threshold = 5;
    }

    let request = CompileTimelineRequest {
        notes: vec![
            TimelineNoteInput {
                note_id: 1,
                start_tick: 960,
                duration_ticks: 480,
                pitch: 60,
                velocity: 64,
                channel: 0,
                attribute_slot_ids: vec![],
            },
            TimelineNoteInput {
                note_id: 2,
                start_tick: 1920,
                duration_ticks: 480,
                pitch: 62,
                velocity: 65,
                channel: 0,
                attribute_slot_ids: vec![],
            },
            TimelineNoteInput {
                note_id: 3,
                start_tick: 2880,
                duration_ticks: 480,
                pitch: 64,
                velocity: 120,
                channel: 0,
                attribute_slot_ids: vec![],
            },
        ],
        articulation_spans: vec![ArticulationSpanInput {
            start_tick: 0,
            end_tick: None,
            slot_id: 1,
            channel: None,
        }],
        map_blueprint: blueprint,
        tempo_segments: constant_tempo(120.0),
        ppq: DEFAULT_PPQ,
        sample_rate: 48_000,
        floor_sample: 0,
        legato_config: LegatoConfig::default(),
    };

    let output = compile_timeline(&request).expect("compile should succeed");
    let cc1_points: Vec<u8> = output
        .cc_curves
        .iter()
        .filter(|pt| pt.controller == CC1_MODULATION)
        .map(|pt| pt.midi_value)
        .collect();
    let cc11_points: Vec<u8> = output
        .cc_curves
        .iter()
        .filter(|pt| pt.controller == CC11_EXPRESSION)
        .map(|pt| pt.midi_value)
        .collect();
    let cc21_points: Vec<u8> = output
        .cc_curves
        .iter()
        .filter(|pt| pt.controller == CC21_VIBRATO)
        .map(|pt| pt.midi_value)
        .collect();

    assert_eq!(cc1_points.len(), 2);
    assert_eq!(cc11_points.len(), 2);
    assert_eq!(cc21_points, vec![64]);
    assert!(cc1_points[1] > cc1_points[0]);
    assert!(cc11_points[1] > cc11_points[0]);
}

#[test]
fn expressionmap_xml_and_json_roundtrip_is_deterministic() {
    let blueprint = build_orchestral_strings_blueprint();
    let xml_1 = encode_expressionmap_xml(&blueprint).expect("xml encode should succeed");
    let decoded_from_xml = decode_expressionmap_xml(&xml_1).expect("xml decode should succeed");
    assert_eq!(decoded_from_xml, blueprint);

    let xml_2 = encode_expressionmap_xml(&decoded_from_xml).expect("second xml encode");
    assert_eq!(xml_1, xml_2);

    let json_1 = encode_blueprint_json(&blueprint).expect("json encode should succeed");
    let decoded_from_json = decode_blueprint_json(&json_1).expect("json decode should succeed");
    assert_eq!(decoded_from_json, blueprint);

    let fp_orig = blueprint_fingerprint(&blueprint).expect("fp orig");
    let fp_xml = blueprint_fingerprint(&decoded_from_xml).expect("fp xml");
    let fp_json = blueprint_fingerprint(&decoded_from_json).expect("fp json");
    assert_eq!(fp_orig, fp_xml);
    assert_eq!(fp_orig, fp_json);
}

#[test]
fn malformed_xml_and_json_inputs_return_structured_error_without_panic() {
    let bad_xml_cases = [
        "",
        "   ",
        "plain text",
        "<WrongRoot/>",
        "<InstrumentMap><unclosed></InstrumentMap>",
        "<InstrumentMap><list name=\"slots\"></list>",
        "<InstrumentMap><string name=\"name\" value=\"unterminated/></InstrumentMap>",
        "<InstrumentMap><string name=\"name\" value=\"bad &unknown; entity\"/></InstrumentMap>",
        "<InstrumentMap><string name=\"name\" value=\"bad &amp\"/></InstrumentMap>",
        "<InstrumentMap><list name=\"slots\"><obj class=\"PSoundSlot\" ID=\"1\"><int name=\"group\" value=\"9\"/></obj></list></InstrumentMap>",
        "<InstrumentMap><list name=\"slots\"><obj class=\"PSoundSlot\" ID=\"1\"><list name=\"POutputDevices\"><obj class=\"POutputEvent\"><string name=\"kind\" value=\"keyswitch\"/><int name=\"pitch\" value=\"200\"/><int name=\"velocity\" value=\"100\"/></obj></list></obj></list></InstrumentMap>",
        "<InstrumentMap><list name=\"slots\"><obj class=\"PSoundSlot\" ID=\"1\"/><obj class=\"PSoundSlot\" ID=\"1\"/></list></InstrumentMap>",
        "<?xml version=\"1.0\"",
        "<!-- unterminated",
    ];

    for case in bad_xml_cases {
        let res = decode_expressionmap_xml(case);
        assert!(res.is_err(), "expected error for malformed xml: {case}");
    }

    let mut deep_xml = String::from("<InstrumentMap>");
    for _ in 0..40 {
        deep_xml.push_str("<list name=\"x\">");
    }
    for _ in 0..40 {
        deep_xml.push_str("</list>");
    }
    deep_xml.push_str("</InstrumentMap>");
    assert!(matches!(
        decode_expressionmap_xml(&deep_xml),
        Err(CompileError::XmlParseError { .. })
    ));

    assert!(matches!(
        decode_blueprint_json("{not valid json"),
        Err(CompileError::JsonCodecError(_))
    ));
}

#[test]
fn source_hygiene_guard() {
    let module_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("expression_map_compiler");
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
        }
    }
    assert_eq!(checked_files, 8);
}
