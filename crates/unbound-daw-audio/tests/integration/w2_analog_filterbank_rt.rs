use assert_no_alloc::assert_no_alloc;
use unbound_daw_audio::create_analog_filterbank_rt_channel;
use unbound_daw_core::analog_filterbank_studio_bridge::showcase_analog_filterbank_studio_state;
use unbound_daw_dsp::BLOCK_FRAMES;
use unbound_daw_dsp::nodes::analog_filterbank_studio::AnalogFilterbankStudioProcessor;

#[test]
fn rt_lock_free_triple_buffer_zero_alloc_and_telemetry_delivery() {
    let state = showcase_analog_filterbank_studio_state();
    let proc = AnalogFilterbankStudioProcessor::from_core_state(48_000.0, &state, 128.0);
    let (mut rt, mut ui_rx) = create_analog_filterbank_rt_channel(proc);

    let mut in_l = [0.0_f32; BLOCK_FRAMES];
    let mut in_r = [0.0_f32; BLOCK_FRAMES];
    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];
    for i in 0..BLOCK_FRAMES {
        let s = (std::f32::consts::TAU * 330.0 * (i as f32) / 48_000.0).sin() * 0.7;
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
    assert!(snap.response_curve_db.iter().all(|v| v.is_finite()));
    assert!(snap.input_peak_l > 0.1);
    assert!(snap.output_peak_l.is_finite());
    assert!(snap.envelope_level.is_finite());
}
