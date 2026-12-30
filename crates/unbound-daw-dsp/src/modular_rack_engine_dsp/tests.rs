use std::fs;
use std::path::Path;

use assert_no_alloc::assert_no_alloc;

use crate::RenderSeed;
use crate::smoother::DENORMAL_FLUSH_THRESHOLD;

use super::{
    CompiledCableEdge, CompiledNodeSpec, CompiledPlanLayout, ExecutionSegment,
    ExecutionSegmentKind, MAX_MACROS, MacroBindingSpec, MacroCurve, ModularNodeKind,
    ModularRackEngine, ModularTelemetrySnapshot, PlanValidationError, SCOPE_CAPACITY,
    SoftLimiterConfig,
};

fn build_acyclic_patch() -> CompiledPlanLayout {
    CompiledPlanLayout {
        sample_rate_hz: 48000.0,
        nodes: vec![
            CompiledNodeSpec::new(1, ModularNodeKind::Vco, [220.0, 2.0, 0.0, 0.8]),
            CompiledNodeSpec::new(2, ModularNodeKind::Vcf, [1200.0, 0.4, 1.2, 0.0]),
            CompiledNodeSpec::new(3, ModularNodeKind::OutputSink, [0.8, 0.0, 0.0, 0.0]),
        ],
        edges: vec![
            CompiledCableEdge {
                cable_id: 10,
                src_node_idx: 0,
                src_port: 0,
                dst_node_idx: 1,
                dst_port: 0,
                gain: 1.0,
                feedback_delay_edge: false,
            },
            CompiledCableEdge {
                cable_id: 11,
                src_node_idx: 1,
                src_port: 0,
                dst_node_idx: 2,
                dst_port: 0,
                gain: 1.0,
                feedback_delay_edge: false,
            },
            CompiledCableEdge {
                cable_id: 12,
                src_node_idx: 1,
                src_port: 0,
                dst_node_idx: 2,
                dst_port: 1,
                gain: 0.9,
                feedback_delay_edge: false,
            },
        ],
        macro_bindings: vec![MacroBindingSpec {
            macro_index: 0,
            target_node_idx: 1,
            target_param_idx: 0,
            min_val: 300.0,
            max_val: 4000.0,
            curve: MacroCurve::Exponential,
        }],
        segments: vec![ExecutionSegment {
            kind: ExecutionSegmentKind::AcyclicDag,
            node_indices: vec![0, 1, 2],
        }],
        master_limiter: SoftLimiterConfig {
            threshold: 0.95,
            drive: 1.0,
            enabled: true,
        },
        feedback_limiter: SoftLimiterConfig {
            threshold: 1.0,
            drive: 1.0,
            enabled: true,
        },
        macro_smoothing_tau_ms: 8.0,
        telemetry_ports: vec![(0, 0), (1, 0), (2, 0)],
    }
}

fn build_feedback_fm_patch(feedback_gain: f32) -> CompiledPlanLayout {
    CompiledPlanLayout {
        sample_rate_hz: 48000.0,
        nodes: vec![
            CompiledNodeSpec::new(1, ModularNodeKind::Vco, [180.0, 0.0, 2.5, 1.0]),
            CompiledNodeSpec::new(2, ModularNodeKind::Vcf, [900.0, 0.85, 2.0, 1.0]),
            CompiledNodeSpec::new(3, ModularNodeKind::Mixer, [0.9, feedback_gain, 0.0, 0.0]),
            CompiledNodeSpec::new(4, ModularNodeKind::OutputSink, [0.9, 0.0, 0.0, 0.0]),
        ],
        edges: vec![
            CompiledCableEdge {
                cable_id: 20,
                src_node_idx: 0,
                src_port: 0,
                dst_node_idx: 2,
                dst_port: 0,
                gain: 1.0,
                feedback_delay_edge: false,
            },
            CompiledCableEdge {
                cable_id: 21,
                src_node_idx: 2,
                src_port: 0,
                dst_node_idx: 1,
                dst_port: 0,
                gain: 1.0,
                feedback_delay_edge: false,
            },
            CompiledCableEdge {
                cable_id: 22,
                src_node_idx: 1,
                src_port: 0,
                dst_node_idx: 2,
                dst_port: 1,
                gain: feedback_gain,
                feedback_delay_edge: true,
            },
            CompiledCableEdge {
                cable_id: 23,
                src_node_idx: 1,
                src_port: 0,
                dst_node_idx: 0,
                dst_port: 1,
                gain: 1.2,
                feedback_delay_edge: true,
            },
            CompiledCableEdge {
                cable_id: 24,
                src_node_idx: 2,
                src_port: 0,
                dst_node_idx: 3,
                dst_port: 0,
                gain: 1.0,
                feedback_delay_edge: false,
            },
            CompiledCableEdge {
                cable_id: 25,
                src_node_idx: 2,
                src_port: 0,
                dst_node_idx: 3,
                dst_port: 1,
                gain: 1.0,
                feedback_delay_edge: false,
            },
        ],
        macro_bindings: vec![
            MacroBindingSpec {
                macro_index: 0,
                target_node_idx: 0,
                target_param_idx: 2,
                min_val: 0.2,
                max_val: 4.0,
                curve: MacroCurve::Linear,
            },
            MacroBindingSpec {
                macro_index: 1,
                target_node_idx: 1,
                target_param_idx: 0,
                min_val: 200.0,
                max_val: 3500.0,
                curve: MacroCurve::Logarithmic,
            },
        ],
        segments: vec![
            ExecutionSegment {
                kind: ExecutionSegmentKind::FeedbackDomain,
                node_indices: vec![0, 2, 1],
            },
            ExecutionSegment {
                kind: ExecutionSegmentKind::AcyclicDag,
                node_indices: vec![3],
            },
        ],
        master_limiter: SoftLimiterConfig {
            threshold: 0.92,
            drive: 1.2,
            enabled: true,
        },
        feedback_limiter: SoftLimiterConfig {
            threshold: 1.0,
            drive: 1.5,
            enabled: true,
        },
        macro_smoothing_tau_ms: 5.0,
        telemetry_ports: vec![(0, 0), (1, 0), (2, 0), (3, 0)],
    }
}

#[test]
fn rt_process_block_zero_alloc_acyclic_and_feedback() {
    let seed = RenderSeed::new(42);
    let macros = [0.5_f32; MAX_MACROS];
    let mut left = [0.0_f32; 128];
    let mut right = [0.0_f32; 128];
    let mut telemetry = ModularTelemetrySnapshot::new();

    let mut acyclic_engine = ModularRackEngine::new();
    acyclic_engine
        .load_compiled_plan(&build_acyclic_patch(), seed)
        .expect("acyclic plan valid");

    assert_no_alloc(|| {
        for _ in 0..8 {
            acyclic_engine.process_block(128, &macros, &mut left, &mut right, &mut telemetry);
        }
    });

    let mut fb_engine = ModularRackEngine::new();
    fb_engine
        .load_compiled_plan(&build_feedback_fm_patch(1.8), seed)
        .expect("feedback plan valid");

    assert_no_alloc(|| {
        for _ in 0..8 {
            fb_engine.process_block(128, &macros, &mut left, &mut right, &mut telemetry);
        }
    });
}

#[test]
fn rt_vs_offline_determinism_within_1e6() {
    let seed = RenderSeed::new(20261230);
    let total_frames = 1024;
    let macros = [0.35, 0.7, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];

    for plan in [build_acyclic_patch(), build_feedback_fm_patch(1.4)] {
        let mut offline_engine = ModularRackEngine::new();
        offline_engine
            .load_compiled_plan(&plan, seed)
            .expect("offline plan valid");
        let mut offline_tel = ModularTelemetrySnapshot::new();
        let (off_l, off_r) = offline_engine.render_offline(total_frames, &macros, &mut offline_tel);

        let mut rt_engine = ModularRackEngine::new();
        rt_engine
            .load_compiled_plan(&plan, seed)
            .expect("rt plan valid");
        let mut rt_tel = ModularTelemetrySnapshot::new();
        let mut rt_l = vec![0.0_f32; total_frames];
        let mut rt_r = vec![0.0_f32; total_frames];

        let chunks = [17_usize, 64, 128, 31, 96, 128, 53, 128, 128, 128, 128, 128];
        let mut offset = 0_usize;
        let mut c_idx = 0_usize;
        while offset < total_frames {
            let chunk = chunks[c_idx % chunks.len()].min(total_frames - offset);
            rt_engine.process_block(
                chunk,
                &macros,
                &mut rt_l[offset..offset + chunk],
                &mut rt_r[offset..offset + chunk],
                &mut rt_tel,
            );
            offset += chunk;
            c_idx += 1;
        }

        let mut max_abs_diff = 0.0_f32;
        for i in 0..total_frames {
            max_abs_diff = max_abs_diff.max((off_l[i] - rt_l[i]).abs());
            max_abs_diff = max_abs_diff.max((off_r[i] - rt_r[i]).abs());
        }
        assert!(
            max_abs_diff <= 1e-6,
            "expected max_abs_diff <= 1e-6, got {max_abs_diff}"
        );
    }
}

#[test]
fn feedback_fm_self_oscillation_stability_and_limiting() {
    let plan = build_feedback_fm_patch(3.5);
    let threshold = plan.master_limiter.threshold;
    let mut engine = ModularRackEngine::new();
    engine
        .load_compiled_plan(&plan, RenderSeed::new(7))
        .expect("plan valid");
    let mut telemetry = ModularTelemetrySnapshot::new();
    let macros = [0.95, 0.85, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];

    let (out_l, out_r) = engine.render_offline(16384, &macros, &mut telemetry);
    for &s in out_l.iter().chain(out_r.iter()) {
        assert!(s.is_finite(), "non-finite sample leaked");
        assert!(
            s.abs() <= threshold + 1e-5,
            "sample {s} exceeded threshold {threshold}"
        );
        if s != 0.0 {
            assert!(
                (s.abs() as f64) >= DENORMAL_FLUSH_THRESHOLD,
                "denormal sample leaked: {s}"
            );
        }
    }
    assert!(telemetry.feedback_clipped_samples > 0);
}

#[test]
fn nan_inf_denormal_firewall_immunity() {
    let mut plan = build_acyclic_patch();
    plan.nodes[0].base_params = [f32::NAN, 0.0, f32::INFINITY, f32::NEG_INFINITY];
    let mut engine = ModularRackEngine::new();
    engine
        .load_compiled_plan(&plan, RenderSeed::new(11))
        .expect("plan valid");

    let macros = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        1e-40,
        0.0,
        0.0,
        0.0,
        0.0,
    ];
    let mut left = [0.0_f32; 128];
    let mut right = [0.0_f32; 128];
    let mut telemetry = ModularTelemetrySnapshot::new();
    engine.process_block(128, &macros, &mut left, &mut right, &mut telemetry);

    for &s in left.iter().chain(right.iter()) {
        assert!(s.is_finite(), "non-finite value escaped firewall");
        if s != 0.0 {
            assert!((s.abs() as f64) >= DENORMAL_FLUSH_THRESHOLD);
        }
    }
    assert!(telemetry.sanitized_non_finite_count > 0);
}

#[test]
fn multi_cable_summing_and_one_sample_delay_exactness() {
    let plan = CompiledPlanLayout {
        sample_rate_hz: 48000.0,
        nodes: vec![
            CompiledNodeSpec::new(1, ModularNodeKind::Vca, [1.0, 0.0, 0.5, 0.0]),
            CompiledNodeSpec::new(2, ModularNodeKind::Mixer, [1.0, 1.0, 0.0, 0.0]),
            CompiledNodeSpec::new(3, ModularNodeKind::OutputSink, [1.0, -1.0, 0.0, 0.0]),
        ],
        edges: vec![
            CompiledCableEdge {
                cable_id: 1,
                src_node_idx: 1,
                src_port: 0,
                dst_node_idx: 1,
                dst_port: 0,
                gain: 0.5,
                feedback_delay_edge: true,
            },
            CompiledCableEdge {
                cable_id: 2,
                src_node_idx: 1,
                src_port: 0,
                dst_node_idx: 2,
                dst_port: 0,
                gain: 1.0,
                feedback_delay_edge: false,
            },
        ],
        macro_bindings: Vec::new(),
        segments: vec![ExecutionSegment {
            kind: ExecutionSegmentKind::FeedbackDomain,
            node_indices: vec![0, 1, 2],
        }],
        master_limiter: SoftLimiterConfig {
            threshold: 10.0,
            drive: 1.0,
            enabled: false,
        },
        feedback_limiter: SoftLimiterConfig {
            threshold: 10.0,
            drive: 1.0,
            enabled: false,
        },
        macro_smoothing_tau_ms: 5.0,
        telemetry_ports: vec![(1, 0)],
    };

    let mut engine = ModularRackEngine::new();
    engine
        .load_compiled_plan(&plan, RenderSeed::new(1))
        .expect("plan valid");
    assert_eq!(engine.feedback_edge_count(), 1);
    let mut left = [0.0_f32; 4];
    let mut right = [0.0_f32; 4];
    let mut tel = ModularTelemetrySnapshot::new();
    engine.process_block(4, &[0.0; MAX_MACROS], &mut left, &mut right, &mut tel);
    assert_eq!(left[0], 0.0);
    assert_eq!(left[1], 0.0);
    assert_eq!(right[0], 0.0);
}

#[test]
fn telemetry_snapshot_scope_and_port_levels_zero_alloc() {
    let mut engine = ModularRackEngine::new();
    engine
        .load_compiled_plan(&build_acyclic_patch(), RenderSeed::new(99))
        .expect("plan valid");
    let mut left = [0.0_f32; 128];
    let mut right = [0.0_f32; 128];
    let mut tel = ModularTelemetrySnapshot::new().with_downsample_factor(2);
    let macros = [0.6_f32; MAX_MACROS];

    assert_no_alloc(|| {
        engine.process_block(128, &macros, &mut left, &mut right, &mut tel);
    });

    assert_eq!(tel.active_port_count, 3);
    assert_eq!(tel.total_frames_processed, 128);
    assert!(tel.port_levels[0].peak > 0.1);
    assert!(tel.port_levels[0].rms > 0.05);
    let mut ordered_l = [0.0_f32; SCOPE_CAPACITY];
    let mut ordered_r = [0.0_f32; SCOPE_CAPACITY];
    tel.scope_read_ordered(&mut ordered_l, &mut ordered_r);
    let energy: f32 = ordered_l.iter().map(|v| v.abs()).sum();
    assert!(energy > 0.0);
}

#[test]
fn plan_validation_rejects_invalid_indices() {
    let mut bad_edge = build_acyclic_patch();
    bad_edge.edges[0].dst_node_idx = 99;
    let mut engine = ModularRackEngine::new();
    assert!(matches!(
        engine.load_compiled_plan(&bad_edge, RenderSeed::new(1)),
        Err(PlanValidationError::EdgeNodeOutOfBounds { .. })
    ));

    let mut bad_macro = build_acyclic_patch();
    bad_macro.macro_bindings[0].macro_index = 12;
    assert!(matches!(
        engine.load_compiled_plan(&bad_macro, RenderSeed::new(1)),
        Err(PlanValidationError::MacroIndexOutOfBounds { .. })
    ));
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("modular_rack_engine_dsp");
    let entries = fs::read_dir(&dir).expect("read module dir");

    let tok_a = ["/", "/"].concat();
    let tok_b = ["/", "*"].concat();
    let tok_c = ["un", "safe"].concat();
    let tok_d = ["ex", "tern"].concat();
    let tok_e = ["Hash", "Map"].concat();
    let tok_f = ["Hash", "Set"].concat();
    let ban_a = [".un", "wrap("].concat();
    let ban_b = [".ex", "pect("].concat();
    let ban_c = ["pa", "nic!("].concat();
    let ban_d = ["to", "do!("].concat();
    let ban_e = ["unimple", "mented!("].concat();

    let mut checked = 0_usize;
    for entry in entries {
        let entry = entry.expect("dir entry");
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .expect("file name");
        let content = fs::read_to_string(&path).expect("read rs file");
        checked += 1;

        assert!(
            !content.contains(&tok_a),
            "forbidden token {tok_a} in {file_name}"
        );
        assert!(
            !content.contains(&tok_b),
            "forbidden token {tok_b} in {file_name}"
        );
        assert!(
            !content.contains(&tok_c),
            "forbidden token {tok_c} in {file_name}"
        );
        assert!(
            !content.contains(&tok_d),
            "forbidden token {tok_d} in {file_name}"
        );
        assert!(
            !content.contains(&tok_e),
            "forbidden token {tok_e} in {file_name}"
        );
        assert!(
            !content.contains(&tok_f),
            "forbidden token {tok_f} in {file_name}"
        );

        if file_name != "tests.rs" {
            assert!(
                !content.contains(&ban_a),
                "forbidden token {ban_a} in {file_name}"
            );
            assert!(
                !content.contains(&ban_b),
                "forbidden token {ban_b} in {file_name}"
            );
            assert!(
                !content.contains(&ban_c),
                "forbidden token {ban_c} in {file_name}"
            );
            assert!(
                !content.contains(&ban_d),
                "forbidden token {ban_d} in {file_name}"
            );
            assert!(
                !content.contains(&ban_e),
                "forbidden token {ban_e} in {file_name}"
            );
        }
    }
    assert!(
        checked >= 6,
        "expected at least 6 rs files, checked {checked}"
    );
}
