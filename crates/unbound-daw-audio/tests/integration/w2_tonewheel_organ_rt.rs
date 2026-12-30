use assert_no_alloc::assert_no_alloc;
use unbound_daw_audio::tonewheel_organ_rt::create_tonewheel_organ_rt_channel;
use unbound_daw_core::tonewheel_organ_studio_bridge::showcase_organ_studio_state;
use unbound_daw_dsp::BLOCK_FRAMES;
use unbound_daw_dsp::nodes::tonewheel_organ_studio::TonewheelOrganStudioProcessor;

#[test]
fn tonewheel_organ_rt_channel_zero_alloc_and_telemetry_roundtrip() {
    let state = showcase_organ_studio_state();
    let processor = TonewheelOrganStudioProcessor::from_core_state(48_000.0, &state);
    let (mut rt_proc, mut ui_rx) = create_tonewheel_organ_rt_channel(processor);

    rt_proc.note_on(60, 0.9);
    rt_proc.note_on(64, 0.85);
    rt_proc.note_on(67, 0.85);

    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];

    assert_no_alloc(|| {
        for block in 0..16 {
            if block == 8 {
                rt_proc.control_change(11, 112);
                rt_proc.control_change(1, 120);
            }
            rt_proc.process_rt_block(&mut out_l, &mut out_r);
        }
    });

    assert_eq!(rt_proc.published_frames(), 16);
    let snap = ui_rx.pull_latest();
    assert!(snap.horn_rpm.is_finite() && snap.drum_rpm.is_finite());
    assert!(snap.output_peak_l.is_finite() && snap.output_peak_r.is_finite());
    assert!(snap.output_peak_l > 0.01 || snap.output_peak_r > 0.01);
    assert!(snap.active_keys >= 3);
}
