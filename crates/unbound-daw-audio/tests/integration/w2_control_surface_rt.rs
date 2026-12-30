use assert_no_alloc::assert_no_alloc;
use unbound_daw_audio::create_control_surface_rt_channel;
use unbound_daw_dsp::BLOCK_FRAMES;
use unbound_daw_dsp::nodes::control_surface_takeover::{
    CONTROL_SURFACE_ACTIVE_CHANNELS, ControlSurfaceTakeoverProcessor,
};
use unbound_daw_dsp::surface_takeover_dsp::{HardwareInputEvent, HardwareInputKind};

#[test]
fn rt_lock_free_triple_buffer_zero_alloc_and_control_surface_telemetry() {
    let mut proc = ControlSurfaceTakeoverProcessor::new(48_000.0);
    proc.enqueue_hardware_event(
        0,
        HardwareInputEvent::new(0, HardwareInputKind::HostTargetChanged(0.62)),
    );
    let (mut rt, mut ui_rx) = create_control_surface_rt_channel(proc);

    let mut in_l = [0.0_f32; BLOCK_FRAMES];
    let mut in_r = [0.0_f32; BLOCK_FRAMES];
    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];
    for i in 0..BLOCK_FRAMES {
        let s = (std::f32::consts::TAU * 440.0 * (i as f32) / 48_000.0).sin() * 0.5;
        in_l[i] = s;
        in_r[i] = s * 0.9;
    }

    assert_no_alloc(|| {
        for _ in 0..16 {
            rt.process_rt_block(&in_l, &in_r, &mut out_l, &mut out_r);
        }
    });

    assert_eq!(rt.published_frames(), 16);
    let snap = ui_rx.pull_latest();
    assert_eq!(snap.active_channels, CONTROL_SURFACE_ACTIVE_CHANNELS);
    assert_eq!(snap.published_frames, 16);
    for tel in snap.channels.iter().take(CONTROL_SURFACE_ACTIVE_CHANNELS) {
        assert!(tel.smoothed_output.is_finite());
        assert!(tel.software_target.is_finite());
    }
    assert!(out_l.iter().all(|s| s.is_finite()));
    assert!(out_r.iter().all(|s| s.is_finite()));
}
