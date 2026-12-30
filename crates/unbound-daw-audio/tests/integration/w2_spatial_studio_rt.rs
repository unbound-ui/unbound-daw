use unbound_daw_audio::spatial_studio_rt::create_spatial_studio_rt_channel;
use unbound_daw_dsp::BLOCK_FRAMES;
use unbound_daw_dsp::nodes::spatial_studio_processor::SpatialStudioProcessor;

#[test]
fn spatial_studio_rt_triple_buffer_telemetry_roundtrip() {
    let processor = SpatialStudioProcessor::new(48_000.0);
    let (mut rt, mut ui_rx) = create_spatial_studio_rt_channel(processor);

    let in_l: Vec<f32> = (0..BLOCK_FRAMES)
        .map(|i| (std::f32::consts::TAU * 440.0 * i as f32 / 48_000.0).sin() * 0.5)
        .collect();
    let in_r = in_l.clone();
    let mut out_l = vec![0.0_f32; BLOCK_FRAMES];
    let mut out_r = vec![0.0_f32; BLOCK_FRAMES];

    for _ in 0..4 {
        rt.process_rt_block(&in_l, &in_r, &mut out_l, &mut out_r);
    }

    assert_eq!(rt.published_frames(), 4);
    let snap = ui_rx.pull_latest();
    assert_eq!(snap.processed_frames, (BLOCK_FRAMES * 4) as u64);
    assert!(snap.binaural_rms_l.is_finite() && snap.binaural_rms_l > 0.0);
    assert!(snap.binaural_rms_r.is_finite() && snap.binaural_rms_r > 0.0);
}
