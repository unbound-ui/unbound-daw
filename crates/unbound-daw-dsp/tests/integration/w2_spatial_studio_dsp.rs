use assert_no_alloc::assert_no_alloc;
use unbound_daw_core::patch::NodeKindId;
use unbound_daw_dsp::ambisonics_hoa_dsp::{HoaRotationAngles, HoaSourceParams, SphericalDirection};
use unbound_daw_dsp::binaural_hrtf_dsp::BinauralMonitorMode;
use unbound_daw_dsp::nodes::spatial_studio_adapter::SpatialStudioNode;
use unbound_daw_dsp::{
    BLOCK_FRAMES, DspNodeRegistry, NODE_KIND_FX_SPATIAL_STUDIO, NodeCategory, node_kind_cpu_weight,
};

fn build_test_stereo(frames: usize, sample_rate: f64) -> (Vec<f32>, Vec<f32>) {
    let mut left = vec![0.0_f32; frames];
    let mut right = vec![0.0_f32; frames];
    for i in 0..frames {
        let t = i as f64 / sample_rate;
        let sig = 0.35 * (std::f64::consts::TAU * 440.0 * t).sin()
            + 0.15 * (std::f64::consts::TAU * 3_500.0 * t).sin()
            + 0.20 * (std::f64::consts::TAU * 60.0 * t).sin();
        left[i] = sig as f32;
        right[i] = (sig * 0.94) as f32;
    }
    (left, right)
}

#[test]
fn spatial_studio_registry_descriptor_and_cpu_weight() {
    let registry = DspNodeRegistry::new();
    let id = NodeKindId::new(NODE_KIND_FX_SPATIAL_STUDIO).expect("valid node kind id");
    let desc = registry.descriptor(&id).expect("spatial studio descriptor");
    assert_eq!(desc.category, NodeCategory::Fx);
    assert_eq!(desc.display_name, "全景声环绕与双耳渲染工作台");
    assert!(desc.params.len() >= 13);
    assert!(node_kind_cpu_weight(NODE_KIND_FX_SPATIAL_STUDIO) > 0.5);
}

#[test]
fn spatial_studio_rt_zero_alloc_and_offline_parity_44k1_48k() {
    for sample_rate in [44_100.0_f64, 48_000.0_f64] {
        let total_frames = BLOCK_FRAMES * 16;
        let (in_l, in_r) = build_test_stereo(total_frames, sample_rate);

        let src = HoaSourceParams {
            direction: SphericalDirection::new(45.0, 25.0),
            spread: 0.18,
            gain: 1.0,
        };
        let rot = HoaRotationAngles::new(15.0, -5.0, 0.0);

        let mut offline_node = SpatialStudioNode::new(sample_rate);
        offline_node.set_source_params(src);
        offline_node.set_rotation_angles(rot);
        let mut off_l = vec![0.0_f32; total_frames];
        let mut off_r = vec![0.0_f32; total_frames];
        offline_node.process_range_f32(&in_l, &in_r, &mut off_l, &mut off_r, 0, total_frames);

        let mut rt_node = SpatialStudioNode::new(sample_rate);
        rt_node.set_source_params(src);
        rt_node.set_rotation_angles(rot);
        let mut rt_l = vec![0.0_f32; total_frames];
        let mut rt_r = vec![0.0_f32; total_frames];

        assert_no_alloc(|| {
            for block_idx in 0..16 {
                let start = block_idx * BLOCK_FRAMES;
                let end = start + BLOCK_FRAMES;
                rt_node.process_range_f32(&in_l, &in_r, &mut rt_l, &mut rt_r, start, end);
            }
        });

        let mut max_abs_diff = 0.0_f32;
        for i in 0..total_frames {
            assert!(rt_l[i].is_finite() && rt_r[i].is_finite());
            let dl = (rt_l[i] - off_l[i]).abs();
            let dr = (rt_r[i] - off_r[i]).abs();
            max_abs_diff = max_abs_diff.max(dl).max(dr);
        }
        assert!(
            max_abs_diff <= 1e-6,
            "RT vs offline max_abs_diff={max_abs_diff} exceeded 1e-6 at {sample_rate}Hz"
        );

        let telemetry = rt_node.last_telemetry();
        assert!(telemetry.total_hoa_energy > 0.0);
        assert!(telemetry.binaural.binaural_rms_l > 0.0);
        assert!(telemetry.binaural.binaural_rms_r > 0.0);
        assert!(telemetry.binaural.lfe_rms > 0.0);
    }
}

#[test]
fn spatial_studio_nan_inf_denormal_immunity_and_downmix_toggle() {
    let mut node = SpatialStudioNode::new(48_000.0);
    node.set_source_params(HoaSourceParams {
        direction: SphericalDirection::new(-60.0, 15.0),
        spread: 0.1,
        gain: 1.0,
    });

    let mut in_l = [0.0_f64; BLOCK_FRAMES];
    let mut in_r = [0.0_f64; BLOCK_FRAMES];
    in_l[0] = f64::NAN;
    in_r[0] = f64::INFINITY;
    in_l[1] = f64::NEG_INFINITY;
    in_r[1] = 1e-310;
    for i in 2..BLOCK_FRAMES {
        in_l[i] = 0.3 * (i as f64 * 0.25).sin();
        in_r[i] = 0.3 * (i as f64 * 0.25).cos();
    }

    let mut out_l = [0.0_f64; BLOCK_FRAMES];
    let mut out_r = [0.0_f64; BLOCK_FRAMES];
    node.process_range(&in_l, &in_r, &mut out_l, &mut out_r, 0, BLOCK_FRAMES);
    for i in 0..BLOCK_FRAMES {
        assert!(out_l[i].is_finite() && out_r[i].is_finite());
    }

    node.set_monitor_mode(BinauralMonitorMode::DownmixStereo);
    assert_eq!(node.monitor_mode(), BinauralMonitorMode::DownmixStereo);
    node.process_range(&in_l, &in_r, &mut out_l, &mut out_r, 0, BLOCK_FRAMES);
    for i in 0..BLOCK_FRAMES {
        assert!(out_l[i].is_finite() && out_r[i].is_finite());
    }
    let snap = node.last_telemetry();
    assert!(snap.binaural.downmix_rms_l.is_finite());
    assert!(snap.binaural.phase_correlation.is_finite());
}
