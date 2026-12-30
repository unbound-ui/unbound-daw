use assert_no_alloc::assert_no_alloc;
use unbound_daw_dsp::nodes::NodeProcessor;
use unbound_daw_dsp::nodes::control_surface_takeover::ControlSurfaceTakeoverProcessor;
use unbound_daw_dsp::surface_takeover_dsp::{HardwareInputEvent, HardwareInputKind, TakeoverMode};
use unbound_daw_dsp::{
    BLOCK_FRAMES, DspNodeRegistry, NODE_KIND_FX_CONTROL_SURFACE_TAKEOVER, param_key_hash,
};

#[test]
fn control_surface_takeover_node_registered_and_zero_alloc_rt() {
    let registry = DspNodeRegistry::default_registry();
    let desc = registry
        .descriptor_by_str(NODE_KIND_FX_CONTROL_SURFACE_TAKEOVER)
        .expect("fx.control_surface_takeover_v1 descriptor must be registered");
    assert_eq!(desc.kind.as_str(), NODE_KIND_FX_CONTROL_SURFACE_TAKEOVER);
    assert_eq!(desc.params.len(), 10);

    let mut processor = NodeProcessor::ControlSurfaceTakeover(Box::new(
        ControlSurfaceTakeoverProcessor::new(48_000.0),
    ));
    assert!(processor.is_fx());
    assert!(processor.set_float_param_by_hash(param_key_hash("smooth_tau_ms"), 10.0));
    assert!(processor.set_float_param_by_hash(param_key_hash("hardware_target"), 0.80));

    let mut in_l = [0.0_f64; BLOCK_FRAMES];
    let mut in_r = [0.0_f64; BLOCK_FRAMES];
    for i in 0..BLOCK_FRAMES {
        let s = 0.5 * (2.0 * std::f64::consts::PI * 440.0 * (i as f64) / 48_000.0).sin();
        in_l[i] = s;
        in_r[i] = s * 0.85;
    }
    let mut out_l = [0.0_f64; BLOCK_FRAMES];
    let mut out_r = [0.0_f64; BLOCK_FRAMES];

    assert_no_alloc(|| {
        for _ in 0..16 {
            processor.process_range(&in_l, &in_r, &mut out_l, &mut out_r, 0..BLOCK_FRAMES, false);
        }
    });

    assert!(out_l.iter().all(|s| s.is_finite()));
    assert!(out_r.iter().all(|s| s.is_finite()));
    let peak = out_l.iter().fold(0.0_f64, |acc, v| acc.max(v.abs()));
    assert!(
        peak > 0.1,
        "expected audible gain-scaled signal, got {peak}"
    );
}

#[test]
fn realtime_128_frame_vs_offline_parity_at_44k1_and_48k_and_nan_immunity() {
    for sample_rate in [44_100.0_f64, 48_000.0_f64] {
        let total_frames = BLOCK_FRAMES * 16;
        let mut in_l = vec![0.0_f64; total_frames];
        let mut in_r = vec![0.0_f64; total_frames];
        for i in 0..total_frames {
            let t = i as f64 / sample_rate;
            in_l[i] = 0.45 * (2.0 * std::f64::consts::PI * 220.0 * t).sin();
            in_r[i] = 0.40 * (2.0 * std::f64::consts::PI * 330.0 * t).sin();
        }

        let mut rt_proc = ControlSurfaceTakeoverProcessor::new(sample_rate);
        rt_proc.set_channel_takeover_mode(0, TakeoverMode::Jump);
        rt_proc.enqueue_hardware_event(
            0,
            HardwareInputEvent::new(0, HardwareInputKind::AbsoluteNormalized(0.45)),
        );
        let mut rt_l = vec![0.0_f64; total_frames];
        let mut rt_r = vec![0.0_f64; total_frames];
        assert_no_alloc(|| {
            for block in 0..(total_frames / BLOCK_FRAMES) {
                let s = block * BLOCK_FRAMES;
                let e = s + BLOCK_FRAMES;
                rt_proc.process_range(&in_l, &in_r, &mut rt_l, &mut rt_r, s, e);
            }
        });

        let mut off_proc = ControlSurfaceTakeoverProcessor::new(sample_rate);
        off_proc.set_channel_takeover_mode(0, TakeoverMode::Jump);
        off_proc.enqueue_hardware_event(
            0,
            HardwareInputEvent::new(0, HardwareInputKind::AbsoluteNormalized(0.45)),
        );
        let mut off_l = vec![0.0_f64; total_frames];
        let mut off_r = vec![0.0_f64; total_frames];
        off_proc.process_offline_stereo(&in_l, &in_r, &mut off_l, &mut off_r);

        let mut max_diff = 0.0_f64;
        for i in 0..total_frames {
            max_diff = max_diff
                .max((rt_l[i] - off_l[i]).abs())
                .max((rt_r[i] - off_r[i]).abs());
        }
        assert!(
            max_diff <= 1e-6,
            "RT vs offline parity exceeded 1e-6 at {sample_rate}Hz: {max_diff}"
        );
    }

    let mut proc = ControlSurfaceTakeoverProcessor::new(48_000.0);
    let mut poisoned_l = [1.0e-315_f64; BLOCK_FRAMES];
    let mut poisoned_r = [1.0e-315_f64; BLOCK_FRAMES];
    poisoned_l[0] = f64::NAN;
    poisoned_l[7] = f64::INFINITY;
    poisoned_l[13] = f64::NEG_INFINITY;
    poisoned_r[2] = f64::NAN;
    let mut clean_l = [0.0_f64; BLOCK_FRAMES];
    let mut clean_r = [0.0_f64; BLOCK_FRAMES];
    assert_no_alloc(|| {
        proc.process_range(
            &poisoned_l,
            &poisoned_r,
            &mut clean_l,
            &mut clean_r,
            0,
            BLOCK_FRAMES,
        );
    });
    assert!(clean_l.iter().all(|s| s.is_finite()));
    assert!(clean_r.iter().all(|s| s.is_finite()));
}

#[test]
fn motorized_fader_touch_lock_and_feedback_loop_guard() {
    let mut proc = ControlSurfaceTakeoverProcessor::new(48_000.0);
    let in_l = [0.25_f64; BLOCK_FRAMES];
    let in_r = [0.25_f64; BLOCK_FRAMES];
    let mut out_l = [0.0_f64; BLOCK_FRAMES];
    let mut out_r = [0.0_f64; BLOCK_FRAMES];

    proc.enqueue_hardware_event(
        0,
        HardwareInputEvent::new(0, HardwareInputKind::TouchChanged(true)),
    );
    proc.enqueue_hardware_event(
        0,
        HardwareInputEvent::new(0, HardwareInputKind::HostTargetChanged(0.25)),
    );
    proc.process_range(&in_l, &in_r, &mut out_l, &mut out_r, 0, BLOCK_FRAMES);
    let fb_while_touched = proc.total_feedback_emitted();
    assert_eq!(
        fb_while_touched, 0,
        "motor feedback must be suppressed while touched"
    );

    proc.enqueue_hardware_event(
        0,
        HardwareInputEvent::new(0, HardwareInputKind::TouchChanged(false)),
    );
    proc.enqueue_hardware_event(
        0,
        HardwareInputEvent::new(0, HardwareInputKind::HostTargetChanged(0.90)),
    );
    for _ in 0..8 {
        proc.process_range(&in_l, &in_r, &mut out_l, &mut out_r, 0, BLOCK_FRAMES);
    }
    assert!(
        proc.total_feedback_emitted() > 0,
        "motor feedback must resume after touch release"
    );
}
