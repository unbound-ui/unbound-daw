use assert_no_alloc::assert_no_alloc;
use unbound_daw_audio::create_sound_library_audition_rt_channel;
use unbound_daw_dsp::BLOCK_FRAMES;
use unbound_daw_dsp::nodes::sync_audition::SyncAuditionProcessor;
use unbound_daw_dsp::sync_audition_dsp::{LaunchQuantizeMode, SyncAuditionParams};

#[test]
fn rt_lock_free_triple_buffer_zero_alloc_and_audition_telemetry_delivery() {
    let mut proc = SyncAuditionProcessor::new_with_capacity(48_000.0, 8_192);
    let mut src_l = Vec::with_capacity(4_096);
    let mut src_r = Vec::with_capacity(4_096);
    for i in 0..4_096 {
        let s = (std::f32::consts::TAU * 440.0 * (i as f32) / 48_000.0).sin() * 0.6;
        src_l.push(s);
        src_r.push(s * 0.92);
    }
    proc.load_stereo_slice(&src_l, &src_r)
        .expect("load audition slice");
    proc.set_params(SyncAuditionParams {
        sync_bpm_enabled: true,
        source_bpm: 120.0,
        project_bpm: 126.0,
        loop_enabled: true,
        quantize_mode: LaunchQuantizeMode::Immediate,
        ..SyncAuditionParams::default()
    });
    proc.trigger(0.0, 4.0);

    let (mut rt, mut ui_rx) = create_sound_library_audition_rt_channel(proc);

    let in_l = [0.0_f32; BLOCK_FRAMES];
    let in_r = [0.0_f32; BLOCK_FRAMES];
    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];

    assert_no_alloc(|| {
        for _ in 0..20 {
            rt.process_rt_block(&in_l, &in_r, &mut out_l, &mut out_r);
        }
    });

    assert_eq!(rt.published_frames(), 20);
    let snap = ui_rx.pull_latest();
    assert!(snap.is_playing);
    assert!(snap.playhead_norm.is_finite());
    assert!(snap.peak_l.is_finite() && snap.peak_l > 0.0);
    assert!(snap.peak_r.is_finite() && snap.peak_r > 0.0);
}
