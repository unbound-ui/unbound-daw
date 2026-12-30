use assert_no_alloc::assert_no_alloc;
use unbound_daw_core::analog_filterbank_model::{
    FilterCircuitModel, FilterResponseMode, FilterRoutingTopology,
};
use unbound_daw_core::analog_filterbank_studio_bridge::showcase_analog_filterbank_studio_state;
use unbound_daw_dsp::nodes::analog_filterbank_studio::AnalogFilterbankStudioProcessor;
use unbound_daw_dsp::{
    BLOCK_FRAMES, DspNodeRegistry, NODE_KIND_FX_ANALOG_FILTERBANK_STUDIO, NodeCategory,
    param_key_hash,
};

fn make_rich_input(frames: usize, sr: f32) -> (Vec<f32>, Vec<f32>) {
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    for i in 0..frames {
        let t = i as f32 / sr;
        let saw = (t * 110.0).fract() * 2.0 - 1.0;
        let mid = (std::f32::consts::TAU * 440.0 * t).sin();
        let hi = (std::f32::consts::TAU * 3_120.0 * t).sin();
        left.push((saw * 0.4 + mid * 0.35 + hi * 0.25) * 0.6);
        right.push((saw * 0.35 - mid * 0.3 + hi * 0.35) * 0.6);
    }
    (left, right)
}

#[test]
fn registry_contains_analog_filterbank_studio_fx_node() {
    let reg = DspNodeRegistry::default_registry();
    let kind = unbound_daw_core::patch::NodeKindId::new(NODE_KIND_FX_ANALOG_FILTERBANK_STUDIO)
        .expect("valid kind id");
    let desc = reg
        .descriptor(&kind)
        .expect("analog filterbank studio registered");
    assert_eq!(desc.category, NodeCategory::Fx);
    assert!(desc.params.len() >= 10);
    assert!(desc.params.iter().any(|p| p.key.as_str() == "cutoff_hz"));
    assert!(desc.params.iter().any(|p| p.key.as_str() == "resonance"));
    assert!(desc.params.iter().any(|p| p.key.as_str() == "routing"));
}

#[test]
fn rt_128_vs_offline_exact_parity_at_44k1_and_48k() {
    let state = showcase_analog_filterbank_studio_state();
    let total_frames = BLOCK_FRAMES * 16;

    for sr in [44_100.0_f64, 48_000.0_f64] {
        let (in_l, in_r) = make_rich_input(total_frames, sr as f32);

        let mut rt_proc = AnalogFilterbankStudioProcessor::from_core_state(sr, &state, 128.0);
        let mut rt_out_l = vec![0.0_f32; total_frames];
        let mut rt_out_r = vec![0.0_f32; total_frames];
        assert_no_alloc(|| {
            let mut offset = 0;
            while offset < total_frames {
                let end = (offset + BLOCK_FRAMES).min(total_frames);
                rt_proc.process_range_f32(&in_l, &in_r, &mut rt_out_l, &mut rt_out_r, offset, end);
                offset = end;
            }
        });

        let mut off_proc = AnalogFilterbankStudioProcessor::from_core_state(sr, &state, 128.0);
        let mut off_out_l = vec![0.0_f32; total_frames];
        let mut off_out_r = vec![0.0_f32; total_frames];
        off_proc.process_offline_stereo(&in_l, &in_r, &mut off_out_l, &mut off_out_r);

        let mut max_abs_diff = 0.0_f32;
        for i in 0..total_frames {
            assert!(rt_out_l[i].is_finite() && rt_out_r[i].is_finite());
            assert!(off_out_l[i].is_finite() && off_out_r[i].is_finite());
            max_abs_diff = max_abs_diff
                .max((rt_out_l[i] - off_out_l[i]).abs())
                .max((rt_out_r[i] - off_out_r[i]).abs());
        }
        assert!(
            max_abs_diff <= 1e-6,
            "RT vs offline max_abs_diff exceeded 1e-6 at {sr} Hz: {max_abs_diff}"
        );
    }
}

#[test]
fn five_zdf_circuits_extreme_resonance_feedback_and_nan_inf_denormal_immunity() {
    let circuits = [
        FilterCircuitModel::MoogLadder24,
        FilterCircuitModel::Ms20SallenKey,
        FilterCircuitModel::SemStateVariable,
        FilterCircuitModel::DiodeLadder303,
        FilterCircuitModel::TripleFormantVowel,
    ];
    let routings = [
        FilterRoutingTopology::Serial,
        FilterRoutingTopology::Parallel,
        FilterRoutingTopology::DualStereoSplit,
        FilterRoutingTopology::MidSideMatrix,
    ];

    let frames = BLOCK_FRAMES * 4;
    let (mut in_l, mut in_r) = make_rich_input(frames, 48_000.0);
    in_l[7] = f32::NAN;
    in_r[11] = f32::INFINITY;
    in_l[19] = f32::NEG_INFINITY;
    in_r[23] = 1e-38_f32;

    for circuit in circuits {
        for routing in routings {
            let mut state = showcase_analog_filterbank_studio_state();
            let engine = state.active_engine_mut();
            engine.routing = routing;
            engine.feedback_amount = 0.85;
            for node in &mut engine.nodes {
                node.enabled = true;
                node.circuit = circuit;
                node.response = FilterResponseMode::BandPass;
                node.resonance = 0.99;
                node.drive_db = 24.0;
                node.vowel_morph = 2.5;
            }
            let mut proc =
                AnalogFilterbankStudioProcessor::from_core_state(48_000.0, &state, 130.0);
            let mut out_l = vec![0.0_f32; frames];
            let mut out_r = vec![0.0_f32; frames];
            assert_no_alloc(|| {
                proc.process_range_f32(&in_l, &in_r, &mut out_l, &mut out_r, 0, frames);
            });
            for i in 0..frames {
                assert!(out_l[i].is_finite() && out_l[i].abs() < 16.0);
                assert!(out_r[i].is_finite() && out_r[i].abs() < 16.0);
            }
            let snap = proc.meter_snapshot();
            assert!(snap.response_curve_db.iter().all(|v| v.is_finite()));
            assert!(snap.envelope_level.is_finite());
        }
    }
}

#[test]
fn host_tempo_sync_and_hash_param_updates() {
    let mut proc = AnalogFilterbankStudioProcessor::new(48_000.0);
    assert!(proc.set_float_param_by_hash(param_key_hash("cutoff_hz"), 2_400.0));
    assert!(proc.set_float_param_by_hash(param_key_hash("resonance"), 0.72));
    assert!(proc.set_float_param_by_hash(param_key_hash("env_mod_depth"), 0.6));
    assert!(proc.set_float_param_by_hash(param_key_hash("step_mod_depth"), 0.5));
    assert!(proc.set_enum_index_by_hash(param_key_hash("circuit_model"), 4));
    assert!(proc.set_enum_index_by_hash(param_key_hash("routing"), 3));
    proc.set_tempo_bpm(140.0);
    assert!((proc.params().nodes[0].cutoff_hz - 2_400.0).abs() < 1e-3);
    assert!(proc.params().env_enabled);
    assert!(proc.params().step_enabled);
}
