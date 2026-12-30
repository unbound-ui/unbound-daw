use assert_no_alloc::assert_no_alloc;
use unbound_daw_core::multiband_saturator_bridge::apply_commercial_preset_to_studio;
use unbound_daw_core::multiband_saturator_model::{CrossoverPhaseMode, SaturatorStudioState};
use unbound_daw_dsp::multiband_adaa_saturator_dsp::{DspCrossoverMode, MultibandAdaaSaturatorDsp};
use unbound_daw_dsp::nodes::multiband_saturator_adapter::{
    MultibandSaturatorNodeState, dsp_params_from_core_state,
};
use unbound_daw_dsp::{
    BLOCK_FRAMES, DspNodeRegistry, NODE_KIND_FX_MULTIBAND_SATURATOR_STUDIO, NodeProcessor,
    node_kind_cpu_weight, param_key_hash,
};

fn build_test_signal(frames: usize, sample_rate_hz: f32) -> (Vec<f32>, Vec<f32>) {
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    for idx in 0..frames {
        let t = (idx as f32) / sample_rate_hz;
        let l = 0.28 * (2.0 * std::f32::consts::PI * 95.0 * t).sin()
            + 0.22 * (2.0 * std::f32::consts::PI * 820.0 * t).sin()
            + 0.14 * (2.0 * std::f32::consts::PI * 4_200.0 * t).sin();
        let r = 0.26 * (2.0 * std::f32::consts::PI * 110.0 * t).cos()
            + 0.20 * (2.0 * std::f32::consts::PI * 1_050.0 * t).sin()
            + 0.15 * (2.0 * std::f32::consts::PI * 6_400.0 * t).cos();
        left.push(l);
        right.push(r);
    }
    (left, right)
}

#[test]
fn registry_and_cpu_weight_include_multiband_saturator_studio() {
    let registry = DspNodeRegistry::default_registry();
    let desc = registry
        .descriptor_by_str(NODE_KIND_FX_MULTIBAND_SATURATOR_STUDIO)
        .expect("multiband saturator studio must be registered");
    assert_eq!(desc.kind.as_str(), "fx.multiband_saturator_studio");
    assert!(desc.param("split_low_hz").is_some());
    assert!(desc.param("band_topology").is_some());
    assert!(desc.param("band_drive_db").is_some());
    assert!(desc.param("auto_level_compensation").is_some());
    assert!(node_kind_cpu_weight(NODE_KIND_FX_MULTIBAND_SATURATOR_STUDIO) >= 0.5);
}

#[test]
fn rt_vs_offline_equivalence_and_zero_alloc_at_48k_and_96k() {
    for &sr in &[48_000.0_f32, 96_000.0_f32] {
        let mut studio = SaturatorStudioState::default();
        apply_commercial_preset_to_studio(&mut studio, 11).expect("preset 11");
        let params = dsp_params_from_core_state(&studio);

        let frames = BLOCK_FRAMES * 16;
        let (src_l, src_r) = build_test_signal(frames, sr);

        let mut rt_l = src_l.clone();
        let mut rt_r = src_r.clone();
        let mut rt_node = MultibandSaturatorNodeState::new(f64::from(sr), params, false);

        assert_no_alloc(|| {
            let mut offset = 0usize;
            while offset < frames {
                let end = (offset + BLOCK_FRAMES).min(frames);
                rt_node.process_chunk_in_place(&mut rt_l[offset..end], &mut rt_r[offset..end]);
                offset = end;
            }
        });

        let mut off_l = src_l;
        let mut off_r = src_r;
        let mut off_dsp = MultibandAdaaSaturatorDsp::new(sr);
        off_dsp.update_params(&params);
        off_dsp.process_block(&mut off_l, &mut off_r);

        let mut max_diff = 0.0_f32;
        for i in 0..frames {
            assert!(rt_l[i].is_finite() && rt_r[i].is_finite());
            max_diff = max_diff.max((rt_l[i] - off_l[i]).abs());
            max_diff = max_diff.max((rt_r[i] - off_r[i]).abs());
        }
        assert!(
            max_diff <= 1e-6,
            "RT vs offline max_abs_diff exceeded 1e-6 at {sr} Hz: {max_diff}"
        );

        let snap = rt_node.telemetry();
        assert!(snap.total_thd_pct.is_finite());
        assert!(snap.band_out_db.iter().all(|v| v.is_finite()));
    }
}

#[test]
fn nan_inf_denormal_immunity_and_latency_contract() {
    let mut studio = SaturatorStudioState::default();
    studio.active_engine_mut().crossover_mode = CrossoverPhaseMode::MinimumPhaseLr4;
    let params_min = dsp_params_from_core_state(&studio);
    let mut node_min = MultibandSaturatorNodeState::new(48_000.0, params_min, false);
    assert_eq!(node_min.latency_samples(), 0);

    let mut params_lin = params_min;
    params_lin.crossover_mode = DspCrossoverMode::LinearPhaseFirLr4;
    node_min.set_full_params(&params_lin);
    assert_eq!(node_min.latency_samples(), 63);

    let mut proc = NodeProcessor::MultibandSaturatorStudio(Box::new(node_min));
    assert!(proc.is_fx());
    assert_eq!(proc.latency_samples(), 63);
    assert!(proc.set_float_param_by_hash(param_key_hash("band_drive_db"), 12.0));
    assert!(proc.set_enum_index_by_hash(param_key_hash("band_topology"), 2));

    let mut in_l = [0.0_f64; BLOCK_FRAMES];
    let mut in_r = [0.0_f64; BLOCK_FRAMES];
    in_l[0] = f64::NAN;
    in_r[0] = f64::INFINITY;
    in_l[1] = f64::NEG_INFINITY;
    in_r[1] = 1e-40;
    in_l[2] = 0.25;
    in_r[2] = -0.25;

    let mut out_l = [0.0_f64; BLOCK_FRAMES];
    let mut out_r = [0.0_f64; BLOCK_FRAMES];
    proc.process_range(&in_l, &in_r, &mut out_l, &mut out_r, 0..BLOCK_FRAMES, false);

    for i in 0..BLOCK_FRAMES {
        assert!(out_l[i].is_finite(), "left sample {i} not finite");
        assert!(out_r[i].is_finite(), "right sample {i} not finite");
        if out_l[i] != 0.0 {
            assert!(out_l[i].abs() >= 1e-30);
        }
        if out_r[i] != 0.0 {
            assert!(out_r[i].abs() >= 1e-30);
        }
    }
    assert!(proc.multiband_saturator_telemetry().is_some());
}
