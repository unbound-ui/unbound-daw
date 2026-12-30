use assert_no_alloc::assert_no_alloc;
use unbound_daw_audio::create_film_scoring_rt_channel;
use unbound_daw_core::film_scoring_studio_bridge::showcase_film_scoring_studio_state;
use unbound_daw_dsp::BLOCK_FRAMES;
use unbound_daw_dsp::nodes::film_scoring_cue_adapter::{
    FilmScoringCueNode, cue_config_from_studio_state,
};

#[test]
fn film_scoring_rt_processor_zero_alloc_and_lockfree_telemetry_delivery() {
    let studio = showcase_film_scoring_studio_state();
    let cfg = cue_config_from_studio_state(&studio, 48_000.0);
    let node = FilmScoringCueNode::new(48_000.0, cfg, false);
    let (mut rt_proc, mut ui_rx) = create_film_scoring_rt_channel(node);

    let in_l = [0.0_f32; BLOCK_FRAMES];
    let in_r = [0.0_f32; BLOCK_FRAMES];
    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];

    assert_no_alloc(|| {
        for _ in 0..64 {
            rt_proc.process_rt_block(&in_l, &in_r, &mut out_l, &mut out_r);
        }
    });

    assert_eq!(rt_proc.published_frames(), 64);
    let snap = ui_rx.pull_latest();
    assert!(snap.peak_l.is_finite());
    assert!(snap.peak_r.is_finite());

    rt_proc.set_tempo_bpm(132.0);
    rt_proc.set_transport_sample(48_000);
    assert_no_alloc(|| {
        rt_proc.process_rt_block(&in_l, &in_r, &mut out_l, &mut out_r);
    });
    assert_eq!(rt_proc.published_frames(), 65);

    rt_proc.reset();
    let after_reset = ui_rx.pull_latest();
    assert!(after_reset.peak_l.is_finite());
}
