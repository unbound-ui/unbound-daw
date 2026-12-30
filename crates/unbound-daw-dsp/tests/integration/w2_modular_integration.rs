use std::collections::BTreeMap;
use std::sync::Arc;

use assert_no_alloc::assert_no_alloc;
use unbound_daw_core::model::Project;
use unbound_daw_core::modular_patch_graph::{
    CableId, MacroBinding, MacroCurve, ModularPatch, ModuleId, ModuleInstance, PatchCable,
    PortDirection, PortSpec, RackPosition, SignalDomain, compile_patch_plan,
    store_project_modular_patch,
};
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::timebase::{
    BeatUnit, BpmMilli, SampleFrame, SampleRate, TimeSignature, Timebase,
};
use unbound_daw_dsp::modular_rack_engine_dsp::ModularRackEngine;
use unbound_daw_dsp::plan::build_plan_layout_from_core;
use unbound_daw_dsp::{
    BLOCK_FRAMES, BlockOutput, CompiledRenderPlan, DspNodeRegistry, RenderKernel, RenderSeed,
};

fn build_synth_modular_patch(with_feedback: bool) -> ModularPatch {
    let mut patch = ModularPatch::new();

    let mut vco_ports = BTreeMap::new();
    vco_ports.insert(
        "out".to_string(),
        PortSpec {
            id: "out".to_string(),
            name: "锯齿输出".to_string(),
            direction: PortDirection::Output,
            domain: SignalDomain::Audio,
            default_value: 0.0,
        },
    );
    let mut vco_params = BTreeMap::new();
    vco_params.insert("p0_freq".to_string(), 220.0);
    patch.modules.insert(
        ModuleId(1),
        ModuleInstance {
            id: ModuleId(1),
            module_type: "vco".to_string(),
            display_name: "主振荡器".to_string(),
            position: RackPosition {
                row: 0,
                hp_offset: 0,
                hp_width: 12,
            },
            ports: vco_ports,
            params: vco_params,
            bypassed: false,
        },
    );

    let mut vcf_ports = BTreeMap::new();
    vcf_ports.insert(
        "in".to_string(),
        PortSpec {
            id: "in".to_string(),
            name: "音频输入".to_string(),
            direction: PortDirection::Input,
            domain: SignalDomain::Audio,
            default_value: 0.0,
        },
    );
    vcf_ports.insert(
        "out".to_string(),
        PortSpec {
            id: "out".to_string(),
            name: "滤波输出".to_string(),
            direction: PortDirection::Output,
            domain: SignalDomain::Audio,
            default_value: 0.0,
        },
    );
    let mut vcf_params = BTreeMap::new();
    vcf_params.insert("p0_cutoff".to_string(), 1400.0);
    vcf_params.insert("p1_res".to_string(), 0.35);
    patch.modules.insert(
        ModuleId(2),
        ModuleInstance {
            id: ModuleId(2),
            module_type: "vcf".to_string(),
            display_name: "多模滤波器".to_string(),
            position: RackPosition {
                row: 0,
                hp_offset: 12,
                hp_width: 12,
            },
            ports: vcf_ports,
            params: vcf_params,
            bypassed: false,
        },
    );

    let mut sink_ports = BTreeMap::new();
    sink_ports.insert(
        "in_l".to_string(),
        PortSpec {
            id: "in_l".to_string(),
            name: "左声道".to_string(),
            direction: PortDirection::Input,
            domain: SignalDomain::Audio,
            default_value: 0.0,
        },
    );
    sink_ports.insert(
        "in_r".to_string(),
        PortSpec {
            id: "in_r".to_string(),
            name: "右声道".to_string(),
            direction: PortDirection::Input,
            domain: SignalDomain::Audio,
            default_value: 0.0,
        },
    );
    patch.modules.insert(
        ModuleId(3),
        ModuleInstance {
            id: ModuleId(3),
            module_type: "output_sink".to_string(),
            display_name: "立体声输出".to_string(),
            position: RackPosition {
                row: 0,
                hp_offset: 24,
                hp_width: 10,
            },
            ports: sink_ports,
            params: BTreeMap::new(),
            bypassed: false,
        },
    );

    patch.cables.insert(
        CableId(1),
        PatchCable {
            id: CableId(1),
            source_module: ModuleId(1),
            source_port: "out".to_string(),
            target_module: ModuleId(2),
            target_port: "in".to_string(),
            attenuverter: 0.8,
            explicit_feedback_delay: false,
            muted: false,
        },
    );
    patch.cables.insert(
        CableId(2),
        PatchCable {
            id: CableId(2),
            source_module: ModuleId(2),
            source_port: "out".to_string(),
            target_module: ModuleId(3),
            target_port: "in_l".to_string(),
            attenuverter: 0.75,
            explicit_feedback_delay: false,
            muted: false,
        },
    );
    patch.cables.insert(
        CableId(3),
        PatchCable {
            id: CableId(3),
            source_module: ModuleId(2),
            source_port: "out".to_string(),
            target_module: ModuleId(3),
            target_port: "in_r".to_string(),
            attenuverter: 0.75,
            explicit_feedback_delay: false,
            muted: false,
        },
    );
    if with_feedback {
        patch.cables.insert(
            CableId(4),
            PatchCable {
                id: CableId(4),
                source_module: ModuleId(2),
                source_port: "out".to_string(),
                target_module: ModuleId(2),
                target_port: "in".to_string(),
                attenuverter: 0.25,
                explicit_feedback_delay: true,
                muted: false,
            },
        );
    }

    patch.macros[0].value = 0.5;
    patch.macros[0].bindings.push(MacroBinding {
        target_module: ModuleId(2),
        param_key: "p0_cutoff".to_string(),
        min_value: 400.0,
        max_value: 4200.0,
        curve: MacroCurve::Exponential,
    });

    patch
}

#[test]
fn w2_modular_kernel_rt_zero_alloc_and_cv_units() {
    let mut project = Project::new(
        NonEmptyString::new("模块化实时渲染").expect("name"),
        Timebase::new(
            BpmMilli::new(120_000).expect("bpm"),
            TimeSignature::new(4, BeatUnit::Quarter).expect("time sig"),
        ),
    );
    let patch = build_synth_modular_patch(true);
    store_project_modular_patch(&mut project, Some(&patch)).expect("store patch");

    let registry = DspNodeRegistry::default_registry();
    let sample_rate = SampleRate::new(48_000).expect("sample rate");
    let seed = RenderSeed::new(0x0613_2026);
    let mut plan = CompiledRenderPlan::compile(&Arc::new(project), sample_rate, seed, &registry)
        .expect("compile plan");
    assert!(plan.modular_state().active);
    assert_eq!(plan.modular_state().cv_unit_count(), 3);

    let mut kernel = RenderKernel::new(SampleFrame::ZERO);
    let mut out = BlockOutput::zeroed();
    let mut cv_out = [0.0_f32; 4];

    assert_no_alloc(|| {
        plan.set_modular_macro(0, 0.72);
        for _ in 0..8 {
            kernel.process_block(&mut plan, true, &[], &mut out);
        }
        let _ = plan.modular_dsp_telemetry();
        let _ = plan.modular_state_mut().process_cv_unit_sample(
            0,
            &[0.0, 0.0, 0.0, 0.0],
            &[220.0, 0.5, 0.0, 0.0],
            &mut cv_out,
        );
    });

    let telemetry = plan.modular_dsp_telemetry();
    assert!(telemetry.active);
    assert_eq!(telemetry.total_frames_processed, (BLOCK_FRAMES * 8) as u64);
    assert_eq!(telemetry.sanitized_non_finite_count, 0);
    for i in 0..BLOCK_FRAMES {
        assert!(out.left[i].is_finite());
        assert!(out.right[i].is_finite());
    }
}

#[test]
fn w2_modular_rt_vs_offline_parity_within_1e6() {
    let patch = build_synth_modular_patch(false);
    let core_plan = compile_patch_plan(&patch).expect("compile core patch");
    let layout = build_plan_layout_from_core(&patch, &core_plan, 48_000.0);
    let seed = RenderSeed::new(0x6130_0001);
    let macros = [0.5_f32, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
    let total_frames = BLOCK_FRAMES * 4;

    let mut rt_engine = ModularRackEngine::new();
    rt_engine
        .load_compiled_plan(&layout, seed)
        .expect("load rt");
    let mut rt_telemetry =
        unbound_daw_dsp::modular_rack_engine_dsp::ModularTelemetrySnapshot::new();
    let mut rt_l = vec![0.0_f32; total_frames];
    let mut rt_r = vec![0.0_f32; total_frames];
    for block in 0..4 {
        let start = block * BLOCK_FRAMES;
        let end = start + BLOCK_FRAMES;
        rt_engine.process_block(
            BLOCK_FRAMES,
            &macros,
            &mut rt_l[start..end],
            &mut rt_r[start..end],
            &mut rt_telemetry,
        );
    }

    let mut offline_engine = ModularRackEngine::new();
    offline_engine
        .load_compiled_plan(&layout, seed)
        .expect("load offline");
    let mut offline_telemetry =
        unbound_daw_dsp::modular_rack_engine_dsp::ModularTelemetrySnapshot::new();
    let (off_l, off_r) =
        offline_engine.render_offline(total_frames, &macros, &mut offline_telemetry);

    let mut max_err = 0.0_f32;
    for i in 0..total_frames {
        max_err = max_err.max((rt_l[i] - off_l[i]).abs());
        max_err = max_err.max((rt_r[i] - off_r[i]).abs());
    }
    assert!(
        max_err <= 1e-6,
        "RT vs offline max absolute error exceeded 1e-6: {max_err}"
    );
}
