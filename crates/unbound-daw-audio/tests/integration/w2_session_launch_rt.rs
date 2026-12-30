use unbound_daw_audio::create_session_launch_rt_channel;
use unbound_daw_dsp::nodes::session_launch_studio::SessionLaunchStudioProcessor;
use unbound_daw_dsp::session_launch_engine_dsp::{RtLaunchCommand, SessionQuantizeGrid};

#[test]
fn session_launch_rt_channel_publishes_lock_free_telemetry() {
    let processor = SessionLaunchStudioProcessor::new(48_000.0);
    let clip = processor.builtin_clip_descriptor(0, 301);
    let (mut rt, mut consumer) = create_session_launch_rt_channel(processor);

    assert!(rt.push_launch_command(RtLaunchCommand::LaunchClip {
        track_slot: 0,
        clip,
        quantize: SessionQuantizeGrid::None,
        legato: false,
        crossfade_samples: 240,
        sample_offset_in_block: 0,
    }));

    let in_l = [0.0_f32; 128];
    let in_r = [0.0_f32; 128];
    let mut out_l = [0.0_f32; 128];
    let mut out_r = [0.0_f32; 128];

    for _ in 0..8 {
        rt.process_rt_block(&in_l, &in_r, &mut out_l, &mut out_r);
    }

    let snap = consumer.pull_latest();
    assert_eq!(rt.published_frames(), 8);
    assert!(snap.active_slot_count >= 1);
    assert!(snap.abs_sample >= 1024);
    assert!(out_l.iter().all(|v| v.is_finite()));
    assert!(out_r.iter().all(|v| v.is_finite()));
}
