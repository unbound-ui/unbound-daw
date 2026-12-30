use assert_no_alloc::assert_no_alloc;
use unbound_daw_audio::{MicrotonalTuningRtSnapshot, create_microtonal_tuning_rt_channel};
use unbound_daw_dsp::BLOCK_FRAMES;
use unbound_daw_dsp::nodes::MicrotonalTuningStudioProcessor;

#[test]
fn microtonal_tuning_rt_channel_zero_alloc_and_telemetry_delivery() {
    let processor = MicrotonalTuningStudioProcessor::new(48_000.0);
    let (mut rt_proc, mut ui_rx) = create_microtonal_tuning_rt_channel(processor);

    let initial: MicrotonalTuningRtSnapshot = ui_rx.pull_latest();
    assert_eq!(initial.published_frames, 0);
    assert_eq!(initial.active_voice_count, 0);

    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];

    assert_no_alloc(|| {
        rt_proc.note_on(60, 100);
        rt_proc.note_on(64, 96);
        rt_proc.note_on(67, 96);
        for _ in 0..16 {
            rt_proc.process_rt_block(&mut out_l, &mut out_r);
        }
    });

    let latest = ui_rx.pull_latest();
    assert_eq!(latest.published_frames, 16);
    assert_eq!(latest.active_voice_count, 3);
    assert!(latest.beat_monitor.mean_purity_score.is_finite());
    assert!(latest.beat_monitor.max_beat_freq_hz.is_finite());
    assert!(out_l.iter().all(|s| s.is_finite()));
    assert!(out_r.iter().all(|s| s.is_finite()));
}
