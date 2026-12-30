use assert_no_alloc::assert_no_alloc;
use unbound_daw_core::patch::NodeKindId;
use unbound_daw_dsp::nodes::session_launch_studio::SessionLaunchStudioProcessor;
use unbound_daw_dsp::registry::{DspNodeRegistry, NODE_KIND_FX_SESSION_LAUNCH_STUDIO};
use unbound_daw_dsp::session_launch_engine_dsp::{RtLaunchCommand, SessionQuantizeGrid};
use unbound_daw_dsp::telemetry::node_kind_cpu_weight;

#[test]
fn registry_and_cpu_weight_registered() {
    let registry = DspNodeRegistry::default_registry();
    let kind = NodeKindId::new(NODE_KIND_FX_SESSION_LAUNCH_STUDIO).expect("kind");
    let desc = registry
        .descriptor(&kind)
        .expect("session launch studio descriptor must be registered");
    assert_eq!(desc.display_name, "现场片段发射工作室");
    assert!(desc.params.len() >= 6);
    assert!(node_kind_cpu_weight(NODE_KIND_FX_SESSION_LAUNCH_STUDIO) > 0.5);
}

#[test]
fn rt_128_vs_offline_equivalence_and_legato_tap_tempo() {
    let total_frames = 2048usize;
    let in_l = vec![0.0_f32; total_frames];
    let in_r = vec![0.0_f32; total_frames];

    let mut rt_proc = SessionLaunchStudioProcessor::new(48_000.0);
    let mut off_proc = SessionLaunchStudioProcessor::new(48_000.0);

    let clip_a = rt_proc.builtin_clip_descriptor(0, 101);
    let clip_b = rt_proc.builtin_clip_descriptor(2, 102);

    let launch_cmd = RtLaunchCommand::LaunchClip {
        track_slot: 0,
        clip: clip_a,
        quantize: SessionQuantizeGrid::None,
        legato: false,
        crossfade_samples: 240,
        sample_offset_in_block: 0,
    };
    let legato_cmd = RtLaunchCommand::LaunchClip {
        track_slot: 0,
        clip: clip_b,
        quantize: SessionQuantizeGrid::None,
        legato: true,
        crossfade_samples: 240,
        sample_offset_in_block: 64,
    };

    assert!(rt_proc.push_launch_command(launch_cmd));
    assert!(off_proc.push_launch_command(launch_cmd));

    let mut rt_l = vec![0.0_f32; total_frames];
    let mut rt_r = vec![0.0_f32; total_frames];
    let mut off_l = vec![0.0_f32; total_frames];
    let mut off_r = vec![0.0_f32; total_frames];

    let mut offset = 0;
    assert_no_alloc(|| {
        while offset < total_frames {
            if offset == 512 {
                assert!(rt_proc.push_launch_command(legato_cmd));
            }
            let end = (offset + 128).min(total_frames);
            rt_proc.process_range_f32(&in_l, &in_r, &mut rt_l, &mut rt_r, offset, end);
            offset = end;
        }
    });

    off_proc.process_range_f32(&in_l, &in_r, &mut off_l, &mut off_r, 0, 512);
    assert!(off_proc.push_launch_command(legato_cmd));
    off_proc.process_range_f32(&in_l, &in_r, &mut off_l, &mut off_r, 512, total_frames);

    let mut max_diff = 0.0_f32;
    let mut max_energy = 0.0_f32;
    for i in 0..total_frames {
        assert!(rt_l[i].is_finite() && rt_r[i].is_finite());
        assert!(off_l[i].is_finite() && off_r[i].is_finite());
        max_diff = max_diff
            .max((rt_l[i] - off_l[i]).abs())
            .max((rt_r[i] - off_r[i]).abs());
        max_energy = max_energy.max(rt_l[i].abs()).max(rt_r[i].abs());
    }
    assert!(max_energy > 0.01, "launched clip must produce audio energy");
    assert!(
        max_diff <= 1e-6,
        "RT 128-frame vs offline max_abs_diff={max_diff} exceeded 1e-6"
    );
    assert!(rt_proc.telemetry().active_slot_count >= 1);
}

#[test]
fn nan_inf_and_denormal_immunity() {
    let mut proc = SessionLaunchStudioProcessor::new(48_000.0);
    let clip = proc.builtin_clip_descriptor(1, 201);
    let _ = proc.push_launch_command(RtLaunchCommand::LaunchClip {
        track_slot: 0,
        clip,
        quantize: SessionQuantizeGrid::None,
        legato: false,
        crossfade_samples: 240,
        sample_offset_in_block: 0,
    });

    let in_l = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1e-40_f32].repeat(32);
    let in_r = [f32::NEG_INFINITY, f32::NAN, 1e-42_f32, f32::INFINITY].repeat(32);
    let mut out_l = vec![0.0_f32; 128];
    let mut out_r = vec![0.0_f32; 128];
    proc.process_range_f32(&in_l, &in_r, &mut out_l, &mut out_r, 0, 128);

    for i in 0..128 {
        assert!(out_l[i].is_finite(), "non-finite left sample at {i}");
        assert!(out_r[i].is_finite(), "non-finite right sample at {i}");
    }
}
