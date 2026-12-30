use assert_no_alloc::assert_no_alloc;
use unbound_daw_core::patch::NodeKindId;
use unbound_daw_dsp::expression_map_rt_dsp::{
    CC_EXPRESSION, CC_MODULATION, ExpressionMapRtConfig, RemoteKeyswitchPad,
};
use unbound_daw_dsp::nodes::ExpressionMapStudioNode;
use unbound_daw_dsp::registry::{DspNodeRegistry, NodeCategory};
use unbound_daw_dsp::telemetry::node_kind_cpu_weight;
use unbound_daw_dsp::{BLOCK_FRAMES, NODE_KIND_FX_EXPRESSION_MAP_STUDIO};

#[test]
fn expression_map_studio_node_registered_with_metadata_and_cpu_weight() {
    let registry = DspNodeRegistry::new();
    let kind_id = NodeKindId::new(NODE_KIND_FX_EXPRESSION_MAP_STUDIO).expect("valid kind id");
    let desc = registry
        .descriptor(&kind_id)
        .expect("expression map studio descriptor registered");
    assert_eq!(desc.category, NodeCategory::Fx);
    assert_eq!(desc.display_name, "管弦乐演奏法映射工作室");
    assert!(desc.params.len() >= 10);

    let weight = node_kind_cpu_weight(NODE_KIND_FX_EXPRESSION_MAP_STUDIO);
    assert!(weight > 0.1 && weight < 1.0);
}

#[test]
fn expression_map_studio_rt_zero_alloc_and_offline_equivalence_44k1_and_48k() {
    for sample_rate in [44_100.0_f64, 48_000.0_f64] {
        let config = ExpressionMapRtConfig {
            sample_rate_hz: sample_rate,
            ..ExpressionMapRtConfig::default()
        };
        let mut rt_node = ExpressionMapStudioNode::new(sample_rate, config, false);
        rt_node.set_channel_cc_target_norm(0, CC_MODULATION, 0.80);
        rt_node.set_channel_cc_target_norm(0, CC_EXPRESSION, 0.90);

        let total_frames = BLOCK_FRAMES * 8;
        let in_l: Vec<f64> = (0..total_frames)
            .map(|i| (i as f64 * 0.045).sin() * 0.5)
            .collect();
        let in_r: Vec<f64> = (0..total_frames)
            .map(|i| (i as f64 * 0.037).cos() * 0.5)
            .collect();

        let mut offline_l = vec![0.0_f64; total_frames];
        let mut offline_r = vec![0.0_f64; total_frames];
        rt_node.render_offline_equivalent(&in_l, &in_r, &mut offline_l, &mut offline_r);

        rt_node.reset();
        let mut rt_l = vec![0.0_f64; total_frames];
        let mut rt_r = vec![0.0_f64; total_frames];

        assert_no_alloc(|| {
            for block_idx in 0..8 {
                let start = block_idx * BLOCK_FRAMES;
                let end = start + BLOCK_FRAMES;
                rt_node.process_range(&in_l, &in_r, &mut rt_l, &mut rt_r, start..end);
            }
        });

        let mut max_abs_diff = 0.0_f64;
        for i in 0..total_frames {
            max_abs_diff = max_abs_diff.max((rt_l[i] - offline_l[i]).abs());
            max_abs_diff = max_abs_diff.max((rt_r[i] - offline_r[i]).abs());
            assert!(rt_l[i].is_finite());
            assert!(rt_r[i].is_finite());
        }
        assert!(
            max_abs_diff <= 1.0e-6,
            "RT vs offline diff exceeded 1e-6 at {sample_rate} Hz: {max_abs_diff}"
        );
    }
}

#[test]
fn expression_map_studio_remote_pad_and_nan_inf_denormal_immunity() {
    let config = ExpressionMapRtConfig::default();
    let mut node = ExpressionMapStudioNode::new(48_000.0, config, false);

    let _ = node.trigger_remote_pad(RemoteKeyswitchPad {
        slot_id: 42,
        channel: 0,
        keyswitch_pitch: 25,
        keyswitch_velocity: 100,
        program_change: None,
        cc1_override: None,
        cc11_override: None,
        cc21_override: None,
    });

    let mut in_l = [0.25_f64; BLOCK_FRAMES];
    let mut in_r = [-0.25_f64; BLOCK_FRAMES];
    in_l[0] = f64::NAN;
    in_l[1] = f64::INFINITY;
    in_l[2] = f64::NEG_INFINITY;
    in_l[3] = 1.0e-35_f64;
    in_r[4] = f64::NAN;
    in_r[5] = -1.0e-35_f64;

    let mut out_l = [0.0_f64; BLOCK_FRAMES];
    let mut out_r = [0.0_f64; BLOCK_FRAMES];

    assert_no_alloc(|| {
        node.process_range(&in_l, &in_r, &mut out_l, &mut out_r, 0..BLOCK_FRAMES);
    });

    assert!(node.denormal_guard_hits() >= 5);
    assert_eq!(node.last_telemetry().active_slots[0], 42);
    assert_eq!(node.last_keyswitch_pitch(), 25);
    for i in 0..BLOCK_FRAMES {
        assert!(out_l[i].is_finite());
        assert!(out_r[i].is_finite());
    }
}
