use std::collections::BTreeMap;

use crate::model::Project;
use crate::patch::NonEmptyString;
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

use super::{
    CableId, ExecutionStage, MODULAR_CV_EXTENSION_KEY, MODULAR_PATCH_SCHEMA_VERSION_V1,
    MacroBinding, MacroCurve, MacroError, ModularPatch, ModuleId, ModuleInstance, PatchCable,
    PatchCodecError, PatchGraphError, PortDirection, PortSpec, RackLayoutConstraints,
    RackLayoutError, RackPosition, SignalDomain, compile_patch_plan,
    compile_patch_plan_with_constraints, deserialize_patch_json, diff_patches, evaluate_all_macros,
    evaluate_macro_binding, evaluate_macro_curve, evaluate_macro_slot, fnv1a_64,
    load_project_modular_patch, serialize_patch_json, store_project_modular_patch,
};

fn port(id: &str, direction: PortDirection, domain: SignalDomain) -> (String, PortSpec) {
    (
        id.to_string(),
        PortSpec {
            id: id.to_string(),
            name: id.to_string(),
            direction,
            domain,
            default_value: 0.0,
        },
    )
}

fn make_module(
    id: u64,
    module_type: &str,
    row: u16,
    hp_offset: u16,
    hp_width: u16,
) -> ModuleInstance {
    let mut ports = BTreeMap::new();
    let (k1, p1) = port("in", PortDirection::Input, SignalDomain::Audio);
    let (k2, p2) = port("cv_in", PortDirection::Input, SignalDomain::CvBipolar);
    let (k3, p3) = port("out", PortDirection::Output, SignalDomain::Audio);
    let (k4, p4) = port("cv_out", PortDirection::Output, SignalDomain::CvUnipolar);
    ports.insert(k1, p1);
    ports.insert(k2, p2);
    ports.insert(k3, p3);
    ports.insert(k4, p4);

    let mut params = BTreeMap::new();
    params.insert("cutoff".to_string(), 0.5);
    params.insert("gain".to_string(), 1.0);

    ModuleInstance {
        id: ModuleId(id),
        module_type: module_type.to_string(),
        display_name: format!("{module_type}-{id}"),
        position: RackPosition {
            row,
            hp_offset,
            hp_width,
        },
        ports,
        params,
        bypassed: false,
    }
}

fn make_cable(
    id: u64,
    src_mod: u64,
    src_port: &str,
    dst_mod: u64,
    dst_port: &str,
    explicit_feedback_delay: bool,
) -> PatchCable {
    PatchCable {
        id: CableId(id),
        source_module: ModuleId(src_mod),
        source_port: src_port.to_string(),
        target_module: ModuleId(dst_mod),
        target_port: dst_port.to_string(),
        attenuverter: 1.0,
        explicit_feedback_delay,
        muted: false,
    }
}

#[test]
fn empty_patch_compiles_and_roundtrips() {
    let patch = ModularPatch::new();
    let plan = compile_patch_plan(&patch).expect("empty patch must compile");
    assert!(plan.execution_order.is_empty());
    assert!(plan.cables.is_empty());
    assert!(plan.feedback_delay_cables.is_empty());
    assert!(plan.feedback_domains.is_empty());
    assert!(plan.stages.is_empty());

    let json = serialize_patch_json(&patch).expect("serialize empty patch");
    let decoded = deserialize_patch_json(&json, true).expect("deserialize empty patch");
    assert_eq!(decoded.schema_version, MODULAR_PATCH_SCHEMA_VERSION_V1);
    assert_eq!(decoded.modules.len(), 0);
    assert_eq!(decoded.cables.len(), 0);
    assert_ne!(decoded.checksum_fnv1a, 0);
}

#[test]
fn acyclic_dag_kahn_order_is_deterministic() {
    let mut patch = ModularPatch::new();
    patch
        .modules
        .insert(ModuleId(10), make_module(10, "vco", 0, 0, 12));
    patch
        .modules
        .insert(ModuleId(20), make_module(20, "vcf", 0, 12, 12));
    patch
        .modules
        .insert(ModuleId(30), make_module(30, "vca", 0, 24, 12));
    patch
        .modules
        .insert(ModuleId(40), make_module(40, "out", 0, 36, 12));

    patch
        .cables
        .insert(CableId(1), make_cable(1, 10, "out", 20, "in", false));
    patch
        .cables
        .insert(CableId(2), make_cable(2, 10, "cv_out", 30, "cv_in", false));
    patch
        .cables
        .insert(CableId(3), make_cable(3, 20, "out", 40, "in", false));
    patch
        .cables
        .insert(CableId(4), make_cable(4, 30, "out", 40, "cv_in", false));

    let plan_a = compile_patch_plan(&patch).expect("compile dag");
    let plan_b = compile_patch_plan(&patch).expect("compile dag repeat");
    assert_eq!(plan_a, plan_b);
    assert_eq!(
        plan_a.execution_order,
        vec![ModuleId(10), ModuleId(20), ModuleId(30), ModuleId(40)]
    );
    assert!(plan_a.feedback_delay_cables.is_empty());
    assert!(plan_a.feedback_domains.is_empty());
    assert_eq!(
        plan_a.stages,
        vec![ExecutionStage::AcyclicBlock {
            modules: vec![ModuleId(10), ModuleId(20), ModuleId(30), ModuleId(40)]
        }]
    );
}

#[test]
fn self_loop_is_marked_as_feedback_delay_edge() {
    let mut patch = ModularPatch::new();
    patch
        .modules
        .insert(ModuleId(1), make_module(1, "vcf", 0, 0, 12));
    patch
        .cables
        .insert(CableId(7), make_cable(7, 1, "out", 1, "in", false));

    let plan = compile_patch_plan(&patch).expect("compile self loop");
    assert_eq!(plan.execution_order, vec![ModuleId(1)]);
    assert_eq!(plan.feedback_delay_cables, vec![CableId(7)]);
    assert!(plan.cables[0].feedback_delay_edge);
    assert_eq!(plan.feedback_domains.len(), 1);
    assert_eq!(plan.feedback_domains[0].modules, vec![ModuleId(1)]);
    assert_eq!(plan.feedback_domains[0].feedback_cables, vec![CableId(7)]);
    assert!(plan.feedback_domains[0].requires_single_sample_eval);
}

#[test]
fn two_node_mutual_cycle_breaks_max_cable_id_or_explicit_edge() {
    let mut patch = ModularPatch::new();
    patch
        .modules
        .insert(ModuleId(1), make_module(1, "vco", 0, 0, 12));
    patch
        .modules
        .insert(ModuleId(2), make_module(2, "vcf", 0, 12, 12));
    patch
        .cables
        .insert(CableId(10), make_cable(10, 1, "out", 2, "in", false));
    patch
        .cables
        .insert(CableId(25), make_cable(25, 2, "out", 1, "in", false));

    let plan = compile_patch_plan(&patch).expect("compile 2-node loop");
    assert_eq!(plan.feedback_delay_cables, vec![CableId(25)]);
    assert_eq!(plan.execution_order, vec![ModuleId(1), ModuleId(2)]);
    assert_eq!(plan.feedback_domains.len(), 1);
    assert_eq!(
        plan.feedback_domains[0].modules,
        vec![ModuleId(1), ModuleId(2)]
    );

    let mut explicit_patch = patch.clone();
    if let Some(c) = explicit_patch.cables.get_mut(&CableId(10)) {
        c.explicit_feedback_delay = true;
    }
    let explicit_plan = compile_patch_plan(&explicit_patch).expect("compile explicit loop");
    assert_eq!(explicit_plan.feedback_delay_cables, vec![CableId(10)]);
    assert_eq!(
        explicit_plan.execution_order,
        vec![ModuleId(2), ModuleId(1)]
    );
}

#[test]
fn nested_multi_cycle_breaks_deterministically_across_runs() {
    let mut patch = ModularPatch::new();
    patch
        .modules
        .insert(ModuleId(1), make_module(1, "vco", 0, 0, 12));
    patch
        .modules
        .insert(ModuleId(2), make_module(2, "vcf", 0, 12, 12));
    patch
        .modules
        .insert(ModuleId(3), make_module(3, "vca", 0, 24, 12));
    patch
        .modules
        .insert(ModuleId(4), make_module(4, "out", 0, 36, 12));

    patch
        .cables
        .insert(CableId(1), make_cable(1, 1, "out", 2, "in", false));
    patch
        .cables
        .insert(CableId(2), make_cable(2, 2, "out", 3, "in", false));
    patch
        .cables
        .insert(CableId(3), make_cable(3, 3, "out", 1, "in", false));
    patch
        .cables
        .insert(CableId(4), make_cable(4, 2, "cv_out", 1, "cv_in", false));
    patch
        .cables
        .insert(CableId(5), make_cable(5, 3, "cv_out", 2, "cv_in", false));
    patch
        .cables
        .insert(CableId(6), make_cable(6, 3, "out", 4, "in", false));

    let first = compile_patch_plan(&patch).expect("compile nested cycles");
    for _ in 0..16 {
        let next = compile_patch_plan(&patch).expect("repeat nested cycles");
        assert_eq!(first, next);
    }

    assert!(first.feedback_delay_cables.contains(&CableId(4)));
    assert!(first.feedback_delay_cables.contains(&CableId(5)));
    assert!(first.feedback_delay_cables.contains(&CableId(3)));
    assert_eq!(
        first.execution_order,
        vec![ModuleId(1), ModuleId(2), ModuleId(3), ModuleId(4)]
    );
    assert_eq!(first.feedback_domains.len(), 1);
    assert_eq!(
        first.feedback_domains[0].modules,
        vec![ModuleId(1), ModuleId(2), ModuleId(3)]
    );
    assert_eq!(first.stages.len(), 2);
    assert!(matches!(
        first.stages[0],
        ExecutionStage::FeedbackSingleSample { .. }
    ));
    assert_eq!(
        first.stages[1],
        ExecutionStage::AcyclicBlock {
            modules: vec![ModuleId(4)]
        }
    );
}

#[test]
fn dangling_references_and_invalid_port_directions_are_rejected() {
    let mut patch = ModularPatch::new();
    patch
        .modules
        .insert(ModuleId(1), make_module(1, "vco", 0, 0, 12));

    let mut missing_dst = patch.clone();
    missing_dst
        .cables
        .insert(CableId(1), make_cable(1, 1, "out", 99, "in", false));
    assert!(matches!(
        compile_patch_plan(&missing_dst),
        Err(PatchGraphError::MissingTargetModule {
            cable_id: CableId(1),
            module_id: ModuleId(99)
        })
    ));

    let mut missing_src = patch.clone();
    missing_src
        .cables
        .insert(CableId(2), make_cable(2, 88, "out", 1, "in", false));
    assert!(matches!(
        compile_patch_plan(&missing_src),
        Err(PatchGraphError::MissingSourceModule {
            cable_id: CableId(2),
            module_id: ModuleId(88)
        })
    ));

    let mut missing_port = patch.clone();
    missing_port
        .cables
        .insert(CableId(3), make_cable(3, 1, "ghost_out", 1, "in", false));
    assert!(matches!(
        compile_patch_plan(&missing_port),
        Err(PatchGraphError::MissingSourcePort { .. })
    ));

    let mut wrong_dir = patch.clone();
    wrong_dir
        .cables
        .insert(CableId(4), make_cable(4, 1, "in", 1, "out", false));
    assert!(matches!(
        compile_patch_plan(&wrong_dir),
        Err(PatchGraphError::InvalidSourcePortDirection { .. })
    ));

    let mut wrong_dst_dir = patch;
    wrong_dst_dir
        .cables
        .insert(CableId(5), make_cable(5, 1, "out", 1, "out", false));
    assert!(matches!(
        compile_patch_plan(&wrong_dst_dir),
        Err(PatchGraphError::InvalidTargetPortDirection { .. })
    ));
}

#[test]
fn rack_hp_layout_detects_overlap_and_bounds() {
    let constraints = RackLayoutConstraints {
        max_rows: 2,
        row_hp_capacity: 40,
    };

    let mut valid = ModularPatch::new();
    valid
        .modules
        .insert(ModuleId(1), make_module(1, "vco", 0, 0, 20));
    valid
        .modules
        .insert(ModuleId(2), make_module(2, "vcf", 0, 20, 20));
    assert!(compile_patch_plan_with_constraints(&valid, constraints).is_ok());

    let mut overlap = ModularPatch::new();
    overlap
        .modules
        .insert(ModuleId(1), make_module(1, "vco", 0, 0, 16));
    overlap
        .modules
        .insert(ModuleId(2), make_module(2, "vcf", 0, 15, 12));
    assert!(matches!(
        compile_patch_plan_with_constraints(&overlap, constraints),
        Err(PatchGraphError::RackLayout(RackLayoutError::Overlap {
            row: 0,
            first_module: ModuleId(1),
            second_module: ModuleId(2),
        }))
    ));

    let mut oob_hp = ModularPatch::new();
    oob_hp
        .modules
        .insert(ModuleId(1), make_module(1, "vco", 0, 32, 12));
    assert!(matches!(
        compile_patch_plan_with_constraints(&oob_hp, constraints),
        Err(PatchGraphError::RackLayout(
            RackLayoutError::HpOutOfBounds { .. }
        ))
    ));

    let mut oob_row = ModularPatch::new();
    oob_row
        .modules
        .insert(ModuleId(1), make_module(1, "vco", 2, 0, 12));
    assert!(matches!(
        compile_patch_plan_with_constraints(&oob_row, constraints),
        Err(PatchGraphError::RackLayout(
            RackLayoutError::RowOutOfBounds { .. }
        ))
    ));

    let mut zero_width = ModularPatch::new();
    zero_width
        .modules
        .insert(ModuleId(1), make_module(1, "vco", 0, 0, 0));
    assert!(matches!(
        compile_patch_plan_with_constraints(&zero_width, constraints),
        Err(PatchGraphError::RackLayout(
            RackLayoutError::ZeroWidth { .. }
        ))
    ));
}

#[test]
fn macro_curves_and_validation_boundaries() {
    assert!((evaluate_macro_curve(0.0, MacroCurve::Linear) - 0.0).abs() < 1e-6);
    assert!((evaluate_macro_curve(0.5, MacroCurve::Linear) - 0.5).abs() < 1e-6);
    assert!((evaluate_macro_curve(1.0, MacroCurve::Linear) - 1.0).abs() < 1e-6);

    assert!((evaluate_macro_curve(0.5, MacroCurve::Exponential) - 0.25).abs() < 1e-6);
    assert!((evaluate_macro_curve(0.25, MacroCurve::Logarithmic) - 0.5).abs() < 1e-6);

    let binding = MacroBinding {
        target_module: ModuleId(1),
        param_key: "cutoff".to_string(),
        min_value: 20.0,
        max_value: 2000.0,
        curve: MacroCurve::Exponential,
    };
    let mut prev = f32::NEG_INFINITY;
    for step in 0..=10 {
        let t = (step as f32) / 10.0;
        let v = evaluate_macro_binding(0, 0, t, &binding).expect("valid macro binding");
        assert!(v >= prev);
        prev = v;
    }

    let bad_range = MacroBinding {
        target_module: ModuleId(1),
        param_key: "cutoff".to_string(),
        min_value: 500.0,
        max_value: 100.0,
        curve: MacroCurve::Linear,
    };
    assert!(matches!(
        evaluate_macro_binding(0, 0, 0.5, &bad_range),
        Err(MacroError::NonMonotonicRange { .. })
    ));

    assert!(matches!(
        evaluate_macro_binding(0, 0, 1.5, &binding),
        Err(MacroError::SlotValueOutOfRange { .. })
    ));
    assert!(matches!(
        evaluate_macro_binding(0, 0, f32::NAN, &binding),
        Err(MacroError::SlotValueOutOfRange { .. })
    ));

    let mut patch = ModularPatch::new();
    patch
        .modules
        .insert(ModuleId(1), make_module(1, "vcf", 0, 0, 12));
    patch.macros[0].value = 0.5;
    patch.macros[0].bindings.push(binding);
    let slot_eval = evaluate_macro_slot(&patch.macros[0]).expect("eval slot");
    assert_eq!(slot_eval.len(), 1);
    assert!((slot_eval[0].mapped_value - 515.0).abs() < 1e-3);

    let all_eval = evaluate_all_macros(&patch.macros).expect("eval all macros");
    assert_eq!(all_eval.len(), 1);

    let mut missing_target = patch.clone();
    missing_target.macros[1].bindings.push(MacroBinding {
        target_module: ModuleId(999),
        param_key: "gain".to_string(),
        min_value: 0.0,
        max_value: 1.0,
        curve: MacroCurve::Logarithmic,
    });
    assert!(matches!(
        compile_patch_plan(&missing_target),
        Err(PatchGraphError::Macro(
            MacroError::MissingTargetModule { .. }
        ))
    ));
}

#[test]
fn fnv1a_vectors_and_json_tamper_detection() {
    assert_eq!(fnv1a_64(b""), 0xcbf29ce484222325);
    assert_eq!(fnv1a_64(b"foobar"), 0x85944171f73967e8);

    let mut patch = ModularPatch::new();
    patch
        .modules
        .insert(ModuleId(1), make_module(1, "vco", 0, 0, 12));
    patch
        .modules
        .insert(ModuleId(2), make_module(2, "vcf", 0, 12, 12));
    patch
        .cables
        .insert(CableId(1), make_cable(1, 1, "out", 2, "in", false));
    patch.macros[0].value = 0.75;
    patch.macros[0].bindings.push(MacroBinding {
        target_module: ModuleId(2),
        param_key: "cutoff".to_string(),
        min_value: 0.1,
        max_value: 0.9,
        curve: MacroCurve::Linear,
    });

    let json_a = serialize_patch_json(&patch).expect("serialize a");
    let json_b = serialize_patch_json(&patch).expect("serialize b");
    assert_eq!(json_a, json_b);

    let decoded = deserialize_patch_json(&json_a, true).expect("verify checksum ok");
    assert_eq!(decoded.modules, patch.modules);
    assert_eq!(decoded.cables, patch.cables);
    assert_eq!(decoded.macros, patch.macros);

    let tampered_name = json_a.replacen("vco-1", "vco-9", 1);
    assert!(matches!(
        deserialize_patch_json(&tampered_name, true),
        Err(PatchCodecError::ChecksumMismatch { .. })
    ));
    assert!(deserialize_patch_json(&tampered_name, false).is_ok());

    let tampered_version = json_a.replacen("\"schema_version\":1", "\"schema_version\":2", 1);
    assert!(matches!(
        deserialize_patch_json(&tampered_version, true),
        Err(PatchCodecError::UnsupportedSchemaVersion {
            found: 2,
            expected: 1
        })
    ));

    let tampered_unknown_field = format!("{},\"injected\":1}}", &json_a[..json_a.len() - 1]);
    assert!(matches!(
        deserialize_patch_json(&tampered_unknown_field, true),
        Err(PatchCodecError::JsonParse(_))
    ));
}

#[test]
fn diff_patches_tracks_modules_cables_and_macros() {
    let mut base = ModularPatch::new();
    base.modules
        .insert(ModuleId(1), make_module(1, "vco", 0, 0, 12));
    base.modules
        .insert(ModuleId(2), make_module(2, "vcf", 0, 12, 12));
    base.cables
        .insert(CableId(1), make_cable(1, 1, "out", 2, "in", false));

    let same_diff = diff_patches(&base, &base);
    assert!(same_diff.is_empty());

    let mut target = base.clone();
    target.modules.remove(&ModuleId(2));
    target
        .modules
        .insert(ModuleId(3), make_module(3, "vca", 0, 12, 12));
    if let Some(m1) = target.modules.get_mut(&ModuleId(1)) {
        m1.params.insert("cutoff".to_string(), 0.8);
        m1.bypassed = true;
    }
    target.cables.remove(&CableId(1));
    target
        .cables
        .insert(CableId(2), make_cable(2, 1, "out", 3, "in", false));
    target.macros[0].value = 0.4;
    target.macros[0].bindings.push(MacroBinding {
        target_module: ModuleId(1),
        param_key: "cutoff".to_string(),
        min_value: 0.0,
        max_value: 1.0,
        curve: MacroCurve::Linear,
    });

    let diff = diff_patches(&base, &target);
    assert!(!diff.is_empty());
    assert_eq!(diff.added_modules, vec![ModuleId(3)]);
    assert_eq!(diff.removed_modules, vec![ModuleId(2)]);
    assert_eq!(diff.modified_modules.len(), 1);
    assert_eq!(diff.modified_modules[0].module_id, ModuleId(1));
    assert_eq!(
        diff.modified_modules[0].bypassed_changed,
        Some((false, true))
    );
    assert_eq!(diff.modified_modules[0].modified_params.len(), 1);
    assert_eq!(diff.added_cables, vec![CableId(2)]);
    assert_eq!(diff.removed_cables, vec![CableId(1)]);
    assert_eq!(diff.modified_macros.len(), 1);
    assert_eq!(diff.modified_macros[0].slot_index, 0);
    assert!(diff.modified_macros[0].bindings_changed);
}

#[test]
fn project_extension_key_roundtrip() {
    let mut project = Project::new(
        NonEmptyString::new("modular-test").expect("project name"),
        Timebase::new(
            BpmMilli::new(120_000).expect("bpm"),
            TimeSignature::new(4, BeatUnit::Quarter).expect("time signature"),
        ),
    );
    assert!(
        load_project_modular_patch(&project, true)
            .expect("load empty extension")
            .is_none()
    );

    let mut patch = ModularPatch::new();
    patch
        .modules
        .insert(ModuleId(1), make_module(1, "vco", 0, 0, 12));
    store_project_modular_patch(&mut project, Some(&patch)).expect("store extension");
    assert!(project.extra_fields.contains_key(MODULAR_CV_EXTENSION_KEY));

    let loaded = load_project_modular_patch(&project, true)
        .expect("load extension")
        .expect("extension present");
    assert_eq!(loaded.modules, patch.modules);

    store_project_modular_patch(&mut project, None).expect("clear extension");
    assert!(!project.extra_fields.contains_key(MODULAR_CV_EXTENSION_KEY));
}

#[test]
fn source_hygiene_guard() {
    let module_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("modular_patch_graph");
    let entries = std::fs::read_dir(&module_dir).expect("read modular_patch_graph dir");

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
        let content = std::fs::read_to_string(&path).expect("read source file");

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

    assert!(checked_files >= 7);
}
