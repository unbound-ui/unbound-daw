use assert_no_alloc::assert_no_alloc;
use unbound_daw_core::patch::NodeKindId;
use unbound_daw_dsp::adaptive_music_rt_dsp::{CrossfadeCurveKind, RtAdaptiveCommand};
use unbound_daw_dsp::nodes::AdaptiveMusicStudioNode;
use unbound_daw_dsp::telemetry::node_kind_cpu_weight;
use unbound_daw_dsp::{
    BLOCK_FRAMES, DspNodeRegistry, NODE_KIND_FX_ADAPTIVE_MUSIC_STUDIO, RenderSeed, param_key_hash,
};

#[test]
fn adaptive_music_studio_node_registered_with_expected_cpu_weight() {
    let registry = DspNodeRegistry::new();
    let kind_id = NodeKindId::new(NODE_KIND_FX_ADAPTIVE_MUSIC_STUDIO).expect("valid kind id");
    let descriptor = registry
        .descriptor(&kind_id)
        .expect("adaptive music studio descriptor registered");
    assert_eq!(descriptor.display_name, "游戏交互音乐工作室");
    assert!(descriptor.params.len() >= 10);
    let weight = node_kind_cpu_weight(NODE_KIND_FX_ADAPTIVE_MUSIC_STUDIO);
    assert!((weight - 0.52).abs() < 1e-9);
}

#[test]
fn adaptive_music_studio_rt_zero_alloc_and_offline_equivalence() {
    for &sample_rate in &[44_100.0_f64, 48_000.0_f64] {
        let seed = RenderSeed::new(0xAD49_0650);
        let mut rt_node = AdaptiveMusicStudioNode::new(
            sample_rate,
            seed,
            CrossfadeCurveKind::EqualPowerCosSin,
            24.0,
            18.0,
            -6.0,
            false,
        )
        .expect("create rt node");
        let mut offline_node = AdaptiveMusicStudioNode::new(
            sample_rate,
            seed,
            CrossfadeCurveKind::EqualPowerCosSin,
            24.0,
            18.0,
            -6.0,
            false,
        )
        .expect("create offline node");

        let commands = [
            RtAdaptiveCommand::set_rtpc(0, 0.85, 64),
            RtAdaptiveCommand::schedule_transition(2, 160, 128),
            RtAdaptiveCommand::trigger_stinger(0, 1.0, 224),
        ];

        let total_frames = BLOCK_FRAMES * 6;
        let (off_l, off_r, off_tel) = offline_node
            .render_offline_reference(&commands, total_frames)
            .expect("render offline");

        for &cmd in &commands {
            assert!(rt_node.push_rt_command(cmd));
        }

        let in_l = [0.0_f64; BLOCK_FRAMES];
        let in_r = [0.0_f64; BLOCK_FRAMES];
        let mut out_l = [0.0_f64; BLOCK_FRAMES];
        let mut out_r = [0.0_f64; BLOCK_FRAMES];
        let mut rt_l = Vec::with_capacity(total_frames);
        let mut rt_r = Vec::with_capacity(total_frames);

        for _ in 0..6 {
            assert_no_alloc(|| {
                rt_node.process_range(&in_l, &in_r, &mut out_l, &mut out_r, 0..BLOCK_FRAMES);
            });
            for i in 0..BLOCK_FRAMES {
                rt_l.push(out_l[i] as f32);
                rt_r.push(out_r[i] as f32);
            }
        }

        let mut max_diff = 0.0_f32;
        for i in 0..total_frames {
            assert!(rt_l[i].is_finite());
            assert!(rt_r[i].is_finite());
            max_diff = max_diff.max((rt_l[i] - off_l[i]).abs());
            max_diff = max_diff.max((rt_r[i] - off_r[i]).abs());
        }
        assert!(
            max_diff <= 1e-6,
            "RT vs offline mismatch at {sample_rate} Hz: {max_diff}"
        );
        let rt_tel = rt_node.last_telemetry();
        assert_eq!(rt_tel.active_segment_id, off_tel.active_segment_id);
        assert!(rt_tel.master_peak_l > 0.0);
    }
}

#[test]
fn adaptive_music_studio_nan_inf_denormal_immunity_and_bypass() {
    let mut node = AdaptiveMusicStudioNode::new(
        48_000.0,
        RenderSeed::new(0xAD49_0651),
        CrossfadeCurveKind::EqualPowerCosSin,
        24.0,
        18.0,
        -6.0,
        false,
    )
    .expect("create node");

    assert!(!node.set_float_param_by_hash(param_key_hash("rtpc_combat"), f64::NAN));
    assert!(!node.set_float_param_by_hash(param_key_hash("rtpc_danger"), f64::INFINITY));
    assert!(node.set_float_param_by_hash(param_key_hash("rtpc_combat"), 0.9));
    assert!(node.set_enum_index_by_hash(param_key_hash("crossfade_curve"), 3));

    let mut in_l = [1.0e-35_f64; BLOCK_FRAMES];
    let mut in_r = [-1.0e-35_f64; BLOCK_FRAMES];
    in_l[0] = f64::NAN;
    in_r[1] = f64::INFINITY;
    in_l[2] = f64::NEG_INFINITY;

    let mut out_l = [0.0_f64; BLOCK_FRAMES];
    let mut out_r = [0.0_f64; BLOCK_FRAMES];

    assert_no_alloc(|| {
        node.process_range(&in_l, &in_r, &mut out_l, &mut out_r, 0..BLOCK_FRAMES);
    });
    for i in 0..BLOCK_FRAMES {
        assert!(out_l[i].is_finite());
        assert!(out_r[i].is_finite());
    }

    assert!(node.set_float_param_by_hash(param_key_hash("bypass"), 1.0));
    assert_no_alloc(|| {
        node.process_range(&in_l, &in_r, &mut out_l, &mut out_r, 0..BLOCK_FRAMES);
    });
    assert_eq!(out_l[0], 0.0);
    assert_eq!(out_r[1], 0.0);
    assert_eq!(out_l[2], 0.0);
}
