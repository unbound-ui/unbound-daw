use unbound_daw_audio::create_guitar_tab_rt_channel;
use unbound_daw_dsp::BLOCK_FRAMES;
use unbound_daw_dsp::guitar_strum_articulation_dsp::{
    ArticulationModulatorParams, StrumHumanizeParams,
};
use unbound_daw_dsp::nodes::guitar_tab_studio_adapter::GuitarTabStudioNode;

#[test]
fn guitar_tab_rt_triple_buffer_publishes_telemetry_and_resets() {
    let node = Box::new(GuitarTabStudioNode::new(
        48_000.0,
        StrumHumanizeParams::default(),
        ArticulationModulatorParams::default(),
        false,
    ));
    let (mut rt_proc, mut ui_consumer) = create_guitar_tab_rt_channel(node);

    let mut in_l = [0.0_f32; BLOCK_FRAMES];
    let mut in_r = [0.0_f32; BLOCK_FRAMES];
    for i in 0..BLOCK_FRAMES {
        let s = (i as f32 * 0.12).sin() * 0.4;
        in_l[i] = s;
        in_r[i] = s * 0.9;
    }
    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];

    rt_proc.process_rt_block(&in_l, &in_r, &mut out_l, &mut out_r);
    assert_eq!(rt_proc.published_frames(), 1);
    let snap = ui_consumer.pull_latest();
    assert!(snap.peak_level.is_finite());
    assert!(snap.peak_level > 0.0);

    rt_proc.reset();
    let after_reset = ui_consumer.pull_latest();
    assert_eq!(after_reset.peak_level, 0.0);
}
