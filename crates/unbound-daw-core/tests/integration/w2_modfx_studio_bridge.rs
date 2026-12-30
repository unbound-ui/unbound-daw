use serde_json::json;
use unbound_daw_core::NonEmptyString;
use unbound_daw_core::bus::{Actor, Command, HistoryConfig, Transaction, TransactionBus};
use unbound_daw_core::id::TransactionId;
use unbound_daw_core::model::Project;
use unbound_daw_core::multitap_delay_mod_model::{
    AnalogColorMode, MODFX_EXTENSION_KEY, MODFX_SCHEMA_VERSION, ModFxProjectState,
};
use unbound_daw_core::multitap_mod_fx_studio_bridge::{
    DEFAULT_MODFX_BPM, DEFAULT_MODFX_SAMPLE_RATE_HZ, ModFxStudioCommand, ModFxUndoHistory,
    active_patch, compile_model_patch_plan, factory_preset_model_patches_24,
    load_or_default_mod_fx_project, mod_fx_project_health_check, project_has_mod_fx_extension,
    save_and_verify_mod_fx_project,
};
use unbound_daw_core::multitap_rhythm_mod_planner::{
    MODFX_FACTORY_PRESET_COUNT, PlannerSyncNoteDivision, RhythmGridRequest, TapRhythmPattern,
};
use unbound_daw_core::patch::{NodeKindId, NodeRegistry, NodeSpec};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

struct EmptyRegistry;

impl NodeRegistry for EmptyRegistry {
    fn lookup(&self, _kind: &NodeKindId) -> Option<&NodeSpec> {
        None
    }
}

fn make_test_project() -> Project {
    let name = NonEmptyString::new("ModFxW2Bridge").expect("valid project name");
    let tb = Timebase::new(
        BpmMilli::new(124_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(name, tb)
}

#[test]
fn w2_modfx_command_bus_undo_redo_and_project_persistence() {
    let mut project = make_test_project();
    project
        .extra_fields
        .insert("tape_console_studio_v1".to_owned(), json!({"keep": true}));

    let history_cfg = HistoryConfig::new(64).expect("history config");
    let registry = EmptyRegistry;
    let mut bus = TransactionBus::new(project, history_cfg, &registry).expect("bus");
    assert!(!project_has_mod_fx_extension(bus.snapshot().as_ref()));

    let presets = factory_preset_model_patches_24();
    assert_eq!(presets.len(), MODFX_FACTORY_PRESET_COUNT);

    let tx1 = Transaction {
        id: TransactionId::new(1),
        actor: Actor::Human,
        label: NonEmptyString::new("Load ModFX Preset").expect("label"),
        commands: vec![Command::ModFxStudio {
            command: Box::new(ModFxStudioCommand::LoadFactoryPreset {
                preset_id: presets[3].patch_id.clone(),
            }),
        }],
    };
    let _ = bus.dispatch(tx1, &registry).expect("commit preset load");
    assert!(project_has_mod_fx_extension(bus.snapshot().as_ref()));

    let after_tx1 =
        load_or_default_mod_fx_project(bus.snapshot().as_ref()).expect("load after tx1");
    assert_eq!(active_patch(&after_tx1).patch_id, presets[3].patch_id);

    let tx2 = Transaction {
        id: TransactionId::new(2),
        actor: Actor::Human,
        label: NonEmptyString::new("Apply Golden Ratio Rhythm").expect("label"),
        commands: vec![Command::ModFxStudio {
            command: Box::new(ModFxStudioCommand::ApplyRhythmPattern {
                request: RhythmGridRequest {
                    pattern: TapRhythmPattern::GoldenRatioAccelerando,
                    active_tap_count: 12,
                    bpm: DEFAULT_MODFX_BPM,
                    base_division: PlannerSyncNoteDivision::Eighth,
                    swing_pct: 12.0,
                    stereo_spread: 0.85,
                    gain_slope_db: -6.0,
                },
            }),
        }],
    };
    let _ = bus.dispatch(tx2, &registry).expect("commit rhythm pattern");
    let after_tx2 =
        load_or_default_mod_fx_project(bus.snapshot().as_ref()).expect("load after tx2");
    assert_ne!(after_tx2.checksum_fnv1a64, after_tx1.checksum_fnv1a64);

    let _ = bus.undo().expect("undo tx2");
    let after_undo =
        load_or_default_mod_fx_project(bus.snapshot().as_ref()).expect("load after undo");
    assert_eq!(after_undo.checksum_fnv1a64, after_tx1.checksum_fnv1a64);

    let _ = bus.redo().expect("redo tx2");
    let after_redo =
        load_or_default_mod_fx_project(bus.snapshot().as_ref()).expect("load after redo");
    assert_eq!(after_redo.checksum_fnv1a64, after_tx2.checksum_fnv1a64);

    assert_eq!(
        bus.snapshot().extra_fields.get("tape_console_studio_v1"),
        Some(&json!({"keep": true}))
    );

    let health = mod_fx_project_health_check(bus.snapshot().as_ref());
    assert!(health.valid);
    assert_eq!(health.extension_key, MODFX_EXTENSION_KEY);
    assert_eq!(health.schema_version, MODFX_SCHEMA_VERSION);
    assert_eq!(health.factory_preset_count, MODFX_FACTORY_PRESET_COUNT);
}

#[test]
fn w2_modfx_all_24_presets_compile_and_history_roundtrip() {
    let mut project = make_test_project();
    let presets = factory_preset_model_patches_24();
    assert_eq!(presets.len(), MODFX_FACTORY_PRESET_COUNT);

    let mut state = ModFxProjectState::default();
    let mut history = ModFxUndoHistory::new();

    for (idx, preset) in presets.iter().enumerate() {
        history
            .execute(
                &mut state,
                &ModFxStudioCommand::LoadFactoryPresetByIndex { index: idx },
            )
            .expect("load factory preset by index");
        assert_eq!(active_patch(&state).patch_id, preset.patch_id);

        let plan = compile_model_patch_plan(
            active_patch(&state),
            DEFAULT_MODFX_BPM,
            DEFAULT_MODFX_SAMPLE_RATE_HZ,
            idx as f64 * 0.5,
        )
        .expect("compile model patch plan");
        assert_eq!(plan.sample_rate, DEFAULT_MODFX_SAMPLE_RATE_HZ);
        assert_ne!(plan.plan_hash_fnv1a64, 0);
    }

    let mut color = active_patch(&state).color;
    color.mode = AnalogColorMode::VintageBbd;
    color.bbd_stages = 1024;
    history
        .execute(&mut state, &ModFxStudioCommand::SetAnalogColor { color })
        .expect("set analog color");
    assert_eq!(active_patch(&state).color.mode, AnalogColorMode::VintageBbd);

    assert!(history.undo(&mut state).expect("undo color"));
    assert!(history.redo(&mut state).expect("redo color"));
    assert_eq!(active_patch(&state).color.mode, AnalogColorMode::VintageBbd);

    let checksum = save_and_verify_mod_fx_project(&mut project, &state)
        .expect("save and verify mod fx project");
    let json_text = serde_json::to_string(&project).expect("serialize project");
    let restored: Project = serde_json::from_str(&json_text).expect("deserialize project");
    let reloaded = load_or_default_mod_fx_project(&restored).expect("reload mod fx project");
    assert_eq!(reloaded.checksum_fnv1a64, checksum);
}
