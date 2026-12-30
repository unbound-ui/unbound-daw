use assert_no_alloc::assert_no_alloc;
use unbound_daw_audio::create_broadcast_loudness_rt_channel;
use unbound_daw_core::broadcast_loudness_studio_bridge::showcase_broadcast_loudness_config;
use unbound_daw_dsp::BLOCK_FRAMES;
use unbound_daw_dsp::nodes::broadcast_loudness_qc::BroadcastLoudnessQcProcessor;

#[test]
fn rt_lock_free_triple_buffer_zero_alloc_and_telemetry_delivery() {
    let cfg = showcase_broadcast_loudness_config();
    let proc = BroadcastLoudnessQcProcessor::from_core_config(48_000.0, &cfg);
    let (mut rt, mut ui_rx) = create_broadcast_loudness_rt_channel(proc);

    let mut in_l = [0.0_f32; BLOCK_FRAMES];
    let mut in_r = [0.0_f32; BLOCK_FRAMES];
    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];
    for i in 0..BLOCK_FRAMES {
        let s = (std::f32::consts::TAU * 997.0 * (i as f32) / 48_000.0).sin() * 0.65;
        in_l[i] = s;
        in_r[i] = s * 0.95;
    }

    assert_no_alloc(|| {
        for _ in 0..24 {
            rt.process_rt_block(&in_l, &in_r, &mut out_l, &mut out_r);
        }
    });

    assert_eq!(rt.published_frames(), 24);
    assert!(rt.latency_samples() > 0);
    let snap = ui_rx.pull_latest();
    assert!(snap.meter.true_peak_dbtp.is_finite());
    assert!(snap.meter.momentary_lufs.is_finite());
    assert!(snap.limiter.output_true_peak_dbtp.is_finite());
    assert!(snap.limiter.gain_reduction_db.is_finite());
}
