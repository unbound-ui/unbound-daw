use unbound_daw_audio::create_spatial_studio_rt_channel;
use unbound_daw_dsp::BLOCK_FRAMES;
use unbound_daw_dsp::ambisonics_hoa_dsp::{HoaSourceParams, SphericalDirection};
use unbound_daw_dsp::nodes::spatial_studio_adapter::SpatialStudioNode;

#[test]
fn spatial_studio_rt_triple_buffer_publishes_telemetry_and_resets() {
    let mut node = Box::new(SpatialStudioNode::new(48_000.0));
    node.set_source_params(HoaSourceParams {
        direction: SphericalDirection::new(35.0, 20.0),
        spread: 0.15,
        gain: 1.0,
    });
    let (mut rt_proc, mut ui_consumer) = create_spatial_studio_rt_channel(node);

    let mut in_l = [0.0_f32; BLOCK_FRAMES];
    let mut in_r = [0.0_f32; BLOCK_FRAMES];
    for i in 0..BLOCK_FRAMES {
        let s = (i as f32 * 0.14).sin() * 0.45;
        in_l[i] = s;
        in_r[i] = s * 0.92;
    }
    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];

    rt_proc.process_rt_block(&in_l, &in_r, &mut out_l, &mut out_r);
    assert_eq!(rt_proc.published_frames(), 1);
    let snap = ui_consumer.pull_latest();
    assert!(snap.total_hoa_energy > 0.0);
    assert!(snap.binaural.binaural_rms_l > 0.0);
    assert!(snap.speaker_rms.iter().all(|v| v.is_finite()));

    rt_proc.reset();
    let after_reset = ui_consumer.pull_latest();
    assert_eq!(after_reset.total_hoa_energy, 0.0);
    assert_eq!(after_reset.binaural.processed_frames, 0);
}
