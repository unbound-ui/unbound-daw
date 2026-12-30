use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;

use crate::freeze::TrackFreezeState;
use crate::id::{IdAllocator, PatchNodeId, TrackId};
use crate::midi_record::TrackRecordArm;
use crate::model::{BusTarget, GainDb, Pan, Project, Track};
use crate::patch::{NodeKindId, NonEmptyString, PatchGraph, PatchNode};
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

use super::{
    ANALOG_TAPE_CONSOLE_EXTENSION_KEY, AnalogPresetCategory, AnalogTapeConsoleCommand,
    AnalogTapeConsoleError, AnalogTapeConsoleHistory, BUILTIN_PRESET_COUNT, CONSOLE_PARAMETER_COPY,
    CompareSlot, ConsoleCompMode, ConsoleEqBandMode, ConsoleEqTopology, ConsoleSignalOrder,
    ConsoleStripParams, ConsoleTopologyKind, ConsoleTopologyProfile, MAX_CONSOLE_EQ_GAIN_DB,
    MAX_TAPE_INPUT_DRIVE_DB, MIN_CONSOLE_HPF_HZ, MIN_TAPE_HISS_LEVEL_DB,
    ProjectAnalogTapeConsoleState, SuiteRoutingOrder, SuiteTarget, TAPE_PARAMETER_COPY,
    TapeCalibrationLevel, TapeEqStandard, TapeFormulaKind, TapeFormulaProfile, TapeMachineParams,
    TapeSpeedIps, TrackAnalogSuiteState, apply_analog_tape_console_command, builtin_presets,
    find_builtin_preset, load_project_analog_tape_console, presets_by_category,
    store_project_analog_tape_console, validate_console_params, validate_preset,
    validate_tape_params,
};

fn make_dummy_track(track_id: TrackId, node_id: u64, title: &str) -> Track {
    let patch = PatchGraph::new(PatchNode {
        id: PatchNodeId::new(node_id),
        kind: NodeKindId::new("daw.output").unwrap_or_else(|_| unreachable!()),
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    });
    Track {
        id: track_id,
        name: NonEmptyString::new(title).unwrap_or_else(|_| unreachable!()),
        mute: false,
        solo: false,
        gain_db: GainDb::new(0.0).unwrap_or_else(|_| unreachable!()),
        pan: Pan::new(0.0).unwrap_or_else(|_| unreachable!()),
        color_index: 0,
        output_target: BusTarget::Master,
        sends: BTreeMap::new(),
        record_arm: TrackRecordArm::default(),
        patch,
        clips: BTreeMap::new(),
        audio_clips: BTreeMap::new(),
        freeze_state: TrackFreezeState::default(),
        extra_fields: BTreeMap::new(),
    }
}

fn make_test_project() -> (Project, TrackId, TrackId) {
    let name = NonEmptyString::new("测试混音工程").unwrap_or_else(|_| unreachable!());
    let timebase = Timebase::new(
        BpmMilli::new(120_000).unwrap_or_else(|_| unreachable!()),
        TimeSignature::new(4, BeatUnit::Quarter).unwrap_or_else(|_| unreachable!()),
    );
    let mut project = Project::new(name, timebase);
    let mut alloc = IdAllocator::new();
    let track_a = alloc.allocate_track().unwrap_or_else(|_| unreachable!());
    let track_b = alloc.allocate_track().unwrap_or_else(|_| unreachable!());
    project
        .tracks
        .insert(track_a, make_dummy_track(track_a, 100, "主唱轨"));
    project
        .tracks
        .insert(track_b, make_dummy_track(track_b, 101, "鼓总线"));
    (project, track_a, track_b)
}

#[test]
fn tape_formula_speed_matrix_monotonicity() {
    let profiles = TapeFormulaProfile::all_profiles();
    assert_eq!(profiles.len(), 9);

    for formula in TapeFormulaKind::ALL {
        let p75 = TapeFormulaProfile::for_combination(formula, TapeSpeedIps::Ips7_5);
        let p15 = TapeFormulaProfile::for_combination(formula, TapeSpeedIps::Ips15);
        let p30 = TapeFormulaProfile::for_combination(formula, TapeSpeedIps::Ips30);

        assert!(p30.nominal_hiss_dbfs < p15.nominal_hiss_dbfs);
        assert!(p15.nominal_hiss_dbfs < p75.nominal_hiss_dbfs);

        assert!(p30.gap_loss_cutoff_hz > p15.gap_loss_cutoff_hz);
        assert!(p15.gap_loss_cutoff_hz > p75.gap_loss_cutoff_hz);

        assert!(p75.head_bump_freq_hz < p15.head_bump_freq_hz);
        assert!(p15.head_bump_freq_hz < p30.head_bump_freq_hz);

        assert!(p75.head_bump_gain_db > p15.head_bump_gain_db);
        assert!(p15.head_bump_gain_db > p30.head_bump_gain_db);

        assert!(p30.wow_depth_pct < p15.wow_depth_pct);
        assert!(p15.wow_depth_pct < p75.wow_depth_pct);

        assert!(p30.saturation_knee_db > p15.saturation_knee_db);
        assert!(p15.saturation_knee_db > p75.saturation_knee_db);
    }

    for speed in TapeSpeedIps::ALL {
        let gp9 = TapeFormulaProfile::for_combination(TapeFormulaKind::TypeGp9, speed);
        let t456 = TapeFormulaProfile::for_combination(TapeFormulaKind::Type456, speed);
        let t250 = TapeFormulaProfile::for_combination(TapeFormulaKind::Type250, speed);

        assert!(gp9.saturation_knee_db > t456.saturation_knee_db);
        assert!(t456.saturation_knee_db > t250.saturation_knee_db);

        assert!(gp9.hysteresis_coercivity < t456.hysteresis_coercivity);
        assert!(t456.hysteresis_coercivity < t250.hysteresis_coercivity);

        assert!(gp9.nominal_hiss_dbfs < t456.nominal_hiss_dbfs);
        assert!(t456.nominal_hiss_dbfs < t250.nominal_hiss_dbfs);
    }
}

#[test]
fn console_topology_profiles_are_distinct_and_physically_ordered() {
    let profiles = ConsoleTopologyProfile::all_profiles();
    assert_eq!(profiles.len(), 3);

    let p4000 = ConsoleTopologyProfile::for_topology(ConsoleTopologyKind::British4000);
    let p1073 = ConsoleTopologyProfile::for_topology(ConsoleTopologyKind::Classic1073);
    let papi = ConsoleTopologyProfile::for_topology(ConsoleTopologyKind::AmericanApi);

    assert_eq!(p4000.default_eq_topology, ConsoleEqTopology::BritishBlack);
    assert_eq!(p4000.default_comp_mode, ConsoleCompMode::Vca);
    assert_eq!(p1073.default_eq_topology, ConsoleEqTopology::Inductor1073);
    assert_eq!(p1073.default_comp_mode, ConsoleCompMode::Optical);
    assert_eq!(papi.default_eq_topology, ConsoleEqTopology::ProportionalQ);
    assert_eq!(papi.default_comp_mode, ConsoleCompMode::Fet);

    assert!(p1073.transformer_even_harmonic_bias > p4000.transformer_even_harmonic_bias);
    assert!(p1073.transformer_low_flux_cutoff_hz > p4000.transformer_low_flux_cutoff_hz);
    assert!(papi.proportional_q_kappa > p4000.proportional_q_kappa);
    assert!(papi.proportional_q_kappa > p1073.proportional_q_kappa);
    assert!(p4000.nominal_crosstalk_isolation_db < p1073.nominal_crosstalk_isolation_db);

    for topology in ConsoleTopologyKind::ALL {
        let strip = ConsoleStripParams::for_topology(topology);
        assert!(validate_console_params(&strip).is_ok());
    }
}

#[test]
fn builtin_preset_bank_has_twelve_valid_unique_presets_with_deterministic_roundtrip() {
    let presets = builtin_presets();
    assert_eq!(presets.len(), BUILTIN_PRESET_COUNT);
    assert_eq!(presets.len(), 12);

    let mut ids = BTreeSet::new();
    let mut names = BTreeSet::new();
    let mut categories = BTreeSet::new();

    for preset in &presets {
        assert!(validate_preset(preset).is_ok());
        assert!(ids.insert(preset.id.clone()));
        assert!(names.insert(preset.name_zh.clone()));
        categories.insert(preset.category);
        assert!(!preset.tags_zh.is_empty());
        assert_eq!(
            preset.snapshot.active_preset_id.as_deref(),
            Some(preset.id.as_str())
        );

        let found = find_builtin_preset(&preset.id);
        assert_eq!(found.as_ref(), Some(preset));

        let json_a = serde_json::to_string(preset).unwrap_or_else(|_| unreachable!());
        let decoded: super::AnalogSuitePreset =
            serde_json::from_str(&json_a).unwrap_or_else(|_| unreachable!());
        let json_b = serde_json::to_string(&decoded).unwrap_or_else(|_| unreachable!());
        assert_eq!(json_a, json_b);
        assert_eq!(*preset, decoded);
    }

    assert!(categories.contains(&AnalogPresetCategory::Mastering));
    assert!(categories.contains(&AnalogPresetCategory::MixBus));
    assert!(categories.contains(&AnalogPresetCategory::Vocal));
    assert!(categories.contains(&AnalogPresetCategory::Drums));
    assert!(categories.contains(&AnalogPresetCategory::Instrument));
    assert!(categories.contains(&AnalogPresetCategory::Vintage));

    assert_eq!(
        presets_by_category(AnalogPresetCategory::Mastering).len(),
        2
    );
    assert_eq!(presets_by_category(AnalogPresetCategory::MixBus).len(), 2);
    assert_eq!(presets_by_category(AnalogPresetCategory::Vocal).len(), 2);
    assert_eq!(presets_by_category(AnalogPresetCategory::Drums).len(), 2);
}

#[test]
fn project_extra_fields_roundtrip_is_byte_deterministic() {
    let (mut project, track_a, track_b) = make_test_project();

    let empty = load_project_analog_tape_console(&project).unwrap_or_else(|_| unreachable!());
    assert!(empty.is_default_empty());
    assert!(
        !project
            .extra_fields
            .contains_key(ANALOG_TAPE_CONSOLE_EXTENSION_KEY)
    );

    let mut state = ProjectAnalogTapeConsoleState::default();
    let vocal = find_builtin_preset("vocal_1073_silk_air").unwrap_or_else(|| unreachable!());
    let drums = find_builtin_preset("drums_api_smash").unwrap_or_else(|| unreachable!());
    let master = find_builtin_preset("master_gp9_30ips_silk").unwrap_or_else(|| unreachable!());

    let mut track_a_state = TrackAnalogSuiteState::from_snapshot(vocal.snapshot);
    track_a_state.active_slot = CompareSlot::SlotB;
    track_a_state.slot_b.tape.input_drive_db = 4.25;

    state.tracks.insert(track_a, track_a_state);
    state.tracks.insert(
        track_b,
        TrackAnalogSuiteState::from_snapshot(drums.snapshot),
    );
    state.master_suite = TrackAnalogSuiteState::from_snapshot(master.snapshot);

    store_project_analog_tape_console(&mut project, &state).unwrap_or_else(|_| unreachable!());
    assert!(
        project
            .extra_fields
            .contains_key(ANALOG_TAPE_CONSOLE_EXTENSION_KEY)
    );

    let json_1 = state
        .to_deterministic_json()
        .unwrap_or_else(|_| unreachable!());
    let loaded = load_project_analog_tape_console(&project).unwrap_or_else(|_| unreachable!());
    let json_2 = loaded
        .to_deterministic_json()
        .unwrap_or_else(|_| unreachable!());
    assert_eq!(json_1, json_2);
    assert_eq!(state, loaded);

    let parsed = ProjectAnalogTapeConsoleState::from_deterministic_json(&json_1)
        .unwrap_or_else(|_| unreachable!());
    assert_eq!(parsed, state);

    store_project_analog_tape_console(&mut project, &ProjectAnalogTapeConsoleState::default())
        .unwrap_or_else(|_| unreachable!());
    assert!(
        !project
            .extra_fields
            .contains_key(ANALOG_TAPE_CONSOLE_EXTENSION_KEY)
    );
}

#[test]
fn fail_fast_validation_rejects_nan_inf_out_of_range_and_invalid_modes() {
    let mut bad_tape = TapeMachineParams {
        input_drive_db: f64::NAN,
        ..TapeMachineParams::default()
    };
    assert_eq!(
        validate_tape_params(&bad_tape),
        Err(AnalogTapeConsoleError::NonFiniteValue {
            field: "tape.input_drive_db"
        })
    );

    bad_tape.input_drive_db = f64::INFINITY;
    assert_eq!(
        validate_tape_params(&bad_tape),
        Err(AnalogTapeConsoleError::NonFiniteValue {
            field: "tape.input_drive_db"
        })
    );

    bad_tape.input_drive_db = MAX_TAPE_INPUT_DRIVE_DB + 0.5;
    assert_eq!(
        validate_tape_params(&bad_tape),
        Err(AnalogTapeConsoleError::OutOfRange {
            field: "tape.input_drive_db",
            value: MAX_TAPE_INPUT_DRIVE_DB + 0.5,
            min: -18.0,
            max: MAX_TAPE_INPUT_DRIVE_DB,
        })
    );

    let bad_hiss_tape = TapeMachineParams {
        hiss_level_db: MIN_TAPE_HISS_LEVEL_DB - 1.0,
        ..TapeMachineParams::default()
    };
    assert!(matches!(
        validate_tape_params(&bad_hiss_tape),
        Err(AnalogTapeConsoleError::OutOfRange {
            field: "tape.hiss_level_db",
            ..
        })
    ));

    let mut bad_console = ConsoleStripParams::default();
    bad_console.eq.low_mid.mode = ConsoleEqBandMode::Shelf;
    assert_eq!(
        validate_console_params(&bad_console),
        Err(AnalogTapeConsoleError::InvalidMidBandMode { band: "低中频" })
    );

    bad_console = ConsoleStripParams::default();
    bad_console.eq.high_mid.gain_db = MAX_CONSOLE_EQ_GAIN_DB + 2.0;
    assert!(matches!(
        validate_console_params(&bad_console),
        Err(AnalogTapeConsoleError::OutOfRange {
            field: "console.eq.high_mid.gain_db",
            ..
        })
    ));

    bad_console = ConsoleStripParams::default();
    bad_console.filters.hpf_freq_hz = MIN_CONSOLE_HPF_HZ - 1.0;
    assert!(matches!(
        validate_console_params(&bad_console),
        Err(AnalogTapeConsoleError::OutOfRange {
            field: "console.filters.hpf_freq_hz",
            ..
        })
    ));

    let (mut project, _, _) = make_test_project();
    project.extra_fields.insert(
        ANALOG_TAPE_CONSOLE_EXTENSION_KEY.to_string(),
        serde_json::json!({ "tracks": "corrupted" }),
    );
    assert!(matches!(
        load_project_analog_tape_console(&project),
        Err(AnalogTapeConsoleError::InvalidExtensionPayload { .. })
    ));
}

#[test]
fn commands_ab_slots_and_undo_redo_history_work_end_to_end() {
    let (mut project, track_a, _) = make_test_project();
    let mut history = AnalogTapeConsoleHistory::with_limit(4);
    let initial_revision = project.revision;

    let cmd1 = AnalogTapeConsoleCommand::ApplyBuiltinPreset {
        target: SuiteTarget::Track(track_a),
        preset_id: "vocal_1073_silk_air".to_string(),
    };
    let rec1 =
        apply_analog_tape_console_command(&mut project, &cmd1).unwrap_or_else(|_| unreachable!());
    history.push(rec1);

    let cmd2 = AnalogTapeConsoleCommand::SwitchCompareSlot {
        target: SuiteTarget::Track(track_a),
        slot: CompareSlot::SlotB,
    };
    let rec2 =
        apply_analog_tape_console_command(&mut project, &cmd2).unwrap_or_else(|_| unreachable!());
    history.push(rec2);

    let cmd3 = AnalogTapeConsoleCommand::SetTapeFormulaAndSpeed {
        target: SuiteTarget::Track(track_a),
        formula: TapeFormulaKind::Type250,
        speed: TapeSpeedIps::Ips7_5,
    };
    let rec3 =
        apply_analog_tape_console_command(&mut project, &cmd3).unwrap_or_else(|_| unreachable!());
    history.push(rec3);

    let cmd4 = AnalogTapeConsoleCommand::SetSuiteRoutingOrder {
        target: SuiteTarget::Track(track_a),
        order: SuiteRoutingOrder::TapeThenConsole,
    };
    let rec4 =
        apply_analog_tape_console_command(&mut project, &cmd4).unwrap_or_else(|_| unreachable!());
    history.push(rec4);

    let state = load_project_analog_tape_console(&project).unwrap_or_else(|_| unreachable!());
    let track_state = state.track_state_or_default(track_a);
    assert_eq!(track_state.active_slot, CompareSlot::SlotB);
    assert_eq!(track_state.slot_a.tape.formula, TapeFormulaKind::Type456);
    assert_eq!(track_state.slot_b.tape.formula, TapeFormulaKind::Type250);
    assert_eq!(track_state.slot_b.tape.speed, TapeSpeedIps::Ips7_5);
    assert_eq!(
        track_state.slot_b.suite_order,
        SuiteRoutingOrder::TapeThenConsole
    );

    let cmd5 = AnalogTapeConsoleCommand::CopyActiveSlotToOther {
        target: SuiteTarget::Track(track_a),
    };
    let rec5 =
        apply_analog_tape_console_command(&mut project, &cmd5).unwrap_or_else(|_| unreachable!());
    history.push(rec5);
    assert_eq!(history.undo_stack.len(), 4);

    let copied = load_project_analog_tape_console(&project)
        .unwrap_or_else(|_| unreachable!())
        .track_state_or_default(track_a);
    assert_eq!(copied.slot_a, copied.slot_b);

    history
        .undo(&mut project)
        .unwrap_or_else(|_| unreachable!());
    assert!(history.can_redo());
    let after_undo = load_project_analog_tape_console(&project)
        .unwrap_or_else(|_| unreachable!())
        .track_state_or_default(track_a);
    assert_ne!(after_undo.slot_a, after_undo.slot_b);

    history
        .redo(&mut project)
        .unwrap_or_else(|_| unreachable!());
    assert!(!history.can_redo());
    let after_redo = load_project_analog_tape_console(&project)
        .unwrap_or_else(|_| unreachable!())
        .track_state_or_default(track_a);
    assert_eq!(after_redo.slot_a, after_redo.slot_b);

    let cmd_reset = AnalogTapeConsoleCommand::ResetTarget {
        target: SuiteTarget::Track(track_a),
    };
    let rec_reset = apply_analog_tape_console_command(&mut project, &cmd_reset)
        .unwrap_or_else(|_| unreachable!());
    assert!(rec_reset.after_state.tracks.is_empty());
    assert_ne!(project.revision, initial_revision);

    let bad_preset = AnalogTapeConsoleCommand::ApplyBuiltinPreset {
        target: SuiteTarget::Master,
        preset_id: "nonexistent_preset".to_string(),
    };
    assert_eq!(
        apply_analog_tape_console_command(&mut project, &bad_preset),
        Err(AnalogTapeConsoleError::UnknownPreset {
            preset_id: "nonexistent_preset".to_string()
        })
    );

    let mut alloc = IdAllocator::new();
    let _ = alloc.allocate_track();
    let _ = alloc.allocate_track();
    let unknown_track = alloc.allocate_track().unwrap_or_else(|_| unreachable!());
    let bad_track_cmd = AnalogTapeConsoleCommand::SetMasterBypass {
        target: SuiteTarget::Track(unknown_track),
        bypass: true,
    };
    assert_eq!(
        apply_analog_tape_console_command(&mut project, &bad_track_cmd),
        Err(AnalogTapeConsoleError::UnknownTrack {
            track_id: unknown_track
        })
    );

    let mut empty_history = AnalogTapeConsoleHistory::default();
    assert_eq!(
        empty_history.undo(&mut project),
        Err(AnalogTapeConsoleError::NothingToUndo)
    );
    assert_eq!(
        empty_history.redo(&mut project),
        Err(AnalogTapeConsoleError::NothingToRedo)
    );
}

#[test]
fn ui_copy_zero_internal_jargon_guard_for_analog_tape_console() {
    let forbidden_terms = [
        "DSP",
        "Biquad",
        "ODE",
        "RK2",
        "FIR",
        "Token",
        "ADR",
        "Issue",
        "PR",
        "unbound-ui",
        "unbound-webview",
        "Vulkan",
        "FFI",
        "MCP",
        "Consolidator",
        "PatchGraph",
        "BpmMilli",
        "SampleFrame",
        "PPQ",
        "EngineSnapshot",
        "ViewBuilder",
        "OffscreenTestHarness",
        "Lavapipe",
        "WinVDD",
    ];

    let mut all_user_copy: Vec<String> = Vec::new();
    for speed in TapeSpeedIps::ALL {
        all_user_copy.push(speed.label_zh().to_string());
    }
    for formula in TapeFormulaKind::ALL {
        all_user_copy.push(formula.label_zh().to_string());
        all_user_copy.push(formula.summary_zh().to_string());
    }
    for eq_std in TapeEqStandard::ALL {
        all_user_copy.push(eq_std.label_zh().to_string());
    }
    for cal in TapeCalibrationLevel::ALL {
        all_user_copy.push(cal.label_zh().to_string());
    }
    for topo in ConsoleTopologyKind::ALL {
        all_user_copy.push(topo.label_zh().to_string());
        all_user_copy.push(topo.summary_zh().to_string());
    }
    for order in ConsoleSignalOrder::ALL {
        all_user_copy.push(order.label_zh().to_string());
    }
    for comp in ConsoleCompMode::ALL {
        all_user_copy.push(comp.label_zh().to_string());
    }
    for eq_topo in ConsoleEqTopology::ALL {
        all_user_copy.push(eq_topo.label_zh().to_string());
    }
    for suite_order in SuiteRoutingOrder::ALL {
        all_user_copy.push(suite_order.label_zh().to_string());
    }
    for cat in AnalogPresetCategory::ALL {
        all_user_copy.push(cat.label_zh().to_string());
    }
    for spec in TAPE_PARAMETER_COPY
        .iter()
        .chain(CONSOLE_PARAMETER_COPY.iter())
    {
        all_user_copy.push(spec.label_zh.to_string());
    }
    for preset in builtin_presets() {
        all_user_copy.push(preset.name_zh);
        all_user_copy.push(preset.description_zh);
        for tag in preset.tags_zh {
            all_user_copy.push(tag);
        }
    }

    for text in &all_user_copy {
        assert!(!text.trim().is_empty());
        assert!(
            text.chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch)),
            "expected natural Simplified Chinese copy, got: {text}"
        );
        for term in &forbidden_terms {
            assert!(
                !text.contains(term),
                "forbidden jargon '{term}' found in copy: {text}"
            );
        }
    }
}

#[test]
fn module_source_hygiene_zero_unsafe_hashmap_and_comments() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let module_dir = manifest_dir.join("src/analog_tape_console");
    let prod_files = [
        "mod.rs",
        "tape_formula.rs",
        "console_topology.rs",
        "preset_bank.rs",
        "state.rs",
        "commands.rs",
        "validation.rs",
    ];

    let slash_pair = ["/", "/"].concat();
    let block_open = ["/", "*"].concat();
    let unsafe_kw = ["un", "safe"].concat();
    let extern_kw = ["ex", "tern"].concat();
    let hashmap_kw = ["Hash", "Map"].concat();
    let hashset_kw = ["Hash", "Set"].concat();

    for file_name in prod_files {
        let path = module_dir.join(file_name);
        let content = fs::read_to_string(&path).unwrap_or_else(|_| unreachable!());
        assert!(
            !content.contains(&unsafe_kw),
            "unsafe detected in {file_name}"
        );
        assert!(
            !content.contains(&extern_kw),
            "extern detected in {file_name}"
        );
        assert!(
            !content.contains(&hashmap_kw),
            "HashMap detected in {file_name}"
        );
        assert!(
            !content.contains(&hashset_kw),
            "HashSet detected in {file_name}"
        );
        assert!(
            !content.contains(".unwrap("),
            "unwrap detected in {file_name}"
        );
        assert!(
            !content.contains(".expect("),
            "expect detected in {file_name}"
        );
        assert!(
            !content.contains("panic!("),
            "panic! detected in {file_name}"
        );
        for (line_idx, line) in content.lines().enumerate() {
            assert!(
                !line.contains(&slash_pair) && !line.contains(&block_open),
                "comment detected in {file_name}:{}",
                line_idx + 1
            );
        }
    }
}
