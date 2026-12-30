use unbound_daw_audio::create_acoustic_drum_rt_channel;
use unbound_daw_core::acoustic_drum_studio_bridge::showcase_acoustic_drum_studio_state;
use unbound_daw_dsp::nodes::acoustic_drum_studio::{
    AcousticDrumStudioProcessor, map_core_studio_to_dsp_params,
};

#[test]
fn acoustic_drum_lockfree_rt_telemetry_channel_publishes_and_resets() {
    let core_state = showcase_acoustic_drum_studio_state();
    let mut processor = AcousticDrumStudioProcessor::new(48_000.0);
    processor.update_dsp_params(&map_core_studio_to_dsp_params(&core_state));

    let (mut rt_proc, mut ui_consumer) = create_acoustic_drum_rt_channel(processor);
    rt_proc.note_on(36, 0.95);
    rt_proc.note_on(38, 0.90);

    let mut out_l = [0.0_f32; 128];
    let mut out_r = [0.0_f32; 128];
    for _ in 0..4 {
        rt_proc.process_rt_block(&mut out_l, &mut out_r);
    }

    assert_eq!(rt_proc.published_frames(), 4);
    let snap = ui_consumer.pull_latest();
    assert!(snap.output_peak_l.is_finite() && snap.output_peak_r.is_finite());
    assert!(snap.output_peak_l > 0.0 || snap.output_peak_r > 0.0);
    assert!(snap.piece_levels[0] > 0.0 || snap.piece_levels[1] > 0.0);

    rt_proc.reset();
    let after_reset = ui_consumer.pull_latest();
    assert_eq!(after_reset.active_voices, 0);
}
