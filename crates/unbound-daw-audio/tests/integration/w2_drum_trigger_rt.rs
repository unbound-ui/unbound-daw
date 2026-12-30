use assert_no_alloc::assert_no_alloc;
use unbound_daw_audio::drum_trigger_rt::create_drum_trigger_rt_channel;
use unbound_daw_dsp::BLOCK_FRAMES;
use unbound_daw_dsp::drum_trigger_engine_dsp::{
    DrumTriggerEngine, DrumTriggerEngineConfig, SampleBuffer,
};

fn make_kick_sample(len: usize) -> SampleBuffer {
    let mut left = vec![0.0_f32; len];
    let mut right = vec![0.0_f32; len];
    for i in 0..len {
        let t = i as f32 / 48_000.0;
        let v = (-t * 22.0).exp() * (2.0 * std::f32::consts::PI * 65.0 * t).sin();
        left[i] = v;
        right[i] = v;
    }
    SampleBuffer::from_stereo(left, right)
}

#[test]
fn w2_drum_trigger_rt_triple_buffer_zero_alloc_and_nan_immunity() {
    let mut engine = DrumTriggerEngine::new(DrumTriggerEngineConfig::default()).expect("engine");
    let _ = engine
        .load_slot_sample(0, 0, 0, make_kick_sample(1024))
        .expect("load sample");

    let (mut rt_proc, mut ui_rx) = create_drum_trigger_rt_channel(engine);

    let mut target = [0.0_f32; BLOCK_FRAMES];
    let mut aux_sc = [0.0_f32; BLOCK_FRAMES];
    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];

    for i in 0..BLOCK_FRAMES {
        let t = i as f32 / 48_000.0;
        target[i] = (-t * 30.0).exp() * (2.0 * std::f32::consts::PI * 120.0 * t).sin() * 0.9;
        aux_sc[i] = 0.02 * (2.0 * std::f32::consts::PI * 900.0 * t).sin();
    }

    assert_no_alloc(|| {
        for _ in 0..128 {
            let aux_refs: [&[f32]; 1] = [&aux_sc];
            let _ = rt_proc.process_rt_block(&target, &aux_refs, &mut out_l, &mut out_r);
        }
    });

    assert_eq!(rt_proc.published_frames(), 128);
    assert!(out_l.iter().all(|s| s.is_finite()));
    assert!(out_r.iter().all(|s| s.is_finite()));

    let tel = ui_rx.pull_latest();
    assert_eq!(tel.sample_cursor, (BLOCK_FRAMES * 128) as u64);
    assert!(tel.phase_correlation.is_finite());
    assert!(tel.bleed_floor_db.is_finite());

    let mut toxic = [0.0_f32; BLOCK_FRAMES];
    toxic[0] = f32::NAN;
    toxic[1] = f32::INFINITY;
    toxic[2] = f32::NEG_INFINITY;
    toxic[3] = 1e-40_f32;
    assert_no_alloc(|| {
        let _ = rt_proc.process_rt_block(&toxic, &[], &mut out_l, &mut out_r);
    });
    assert!(out_l.iter().all(|s| s.is_finite()));
    assert!(out_r.iter().all(|s| s.is_finite()));
}
