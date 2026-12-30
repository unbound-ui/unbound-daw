use assert_no_alloc::assert_no_alloc;
use unbound_daw_core::drum_trigger_model::DrumTriggerStudioState;
use unbound_daw_dsp::drum_trigger_engine_dsp::{DrumTriggerEngine, SampleBuffer};
use unbound_daw_dsp::nodes::NodeProcessor;
use unbound_daw_dsp::nodes::drum_trigger_studio_adapter::{
    DrumTriggerStudioNode, apply_core_channel_to_engine, core_channel_to_dsp_config,
    run_offline_channel_replacement,
};
use unbound_daw_dsp::{
    BLOCK_FRAMES, DspNodeRegistry, NODE_KIND_FX_DRUM_TRIGGER_STUDIO, RenderSeed, param_key_hash,
};

fn synth_snare_sample(len: usize) -> SampleBuffer {
    let mut left = vec![0.0_f32; len];
    let mut right = vec![0.0_f32; len];
    for i in 0..len {
        let t = i as f32 / 48_000.0;
        let env = (-t * 28.0).exp();
        let body = (2.0 * std::f32::consts::PI * 195.0 * t).sin();
        let snap = (2.0 * std::f32::consts::PI * 1850.0 * t).sin() * 0.35;
        let v = env * (body * 0.7 + snap);
        left[i] = v;
        right[i] = v * 0.96;
    }
    SampleBuffer::from_stereo(left, right)
}

#[test]
fn w2_drum_trigger_dsp_node_registered_zero_alloc_and_nan_immune() {
    let registry = DspNodeRegistry::default_registry();
    let desc = registry
        .descriptor_by_str(NODE_KIND_FX_DRUM_TRIGGER_STUDIO)
        .expect("fx.drum_trigger_studio_v1 descriptor must be registered");
    assert_eq!(desc.kind.as_str(), NODE_KIND_FX_DRUM_TRIGGER_STUDIO);
    assert!(desc.params.len() >= 12);

    let studio = DrumTriggerStudioState::with_standard_kit_preset();
    let snare_ch = studio.channels.get(&2).expect("snare channel");
    let mut node =
        DrumTriggerStudioNode::from_core_channel(snare_ch, 48_000.0, RenderSeed::new(0x0695_2026))
            .expect("create drum trigger node");
    let _ = node
        .load_slot_sample(0, 0, 0, synth_snare_sample(2048))
        .expect("load slot sample");

    let mut processor = NodeProcessor::DrumTriggerStudio(Box::new(node));
    assert!(processor.is_fx());
    assert!(processor.set_float_param_by_hash(param_key_hash("dry_wet_mix"), 0.65));
    assert!(processor.set_enum_index_by_hash(param_key_hash("phase_align_mode"), 0));

    let mut in_l = [0.0_f64; BLOCK_FRAMES];
    let mut in_r = [0.0_f64; BLOCK_FRAMES];
    let mut out_l = [0.0_f64; BLOCK_FRAMES];
    let mut out_r = [0.0_f64; BLOCK_FRAMES];

    for i in 0..BLOCK_FRAMES {
        let t = i as f64 / 48_000.0;
        let hit = if i < 64 {
            (-t * 35.0).exp() * (2.0 * std::f64::consts::PI * 200.0 * t).sin() * 0.85
        } else {
            0.0
        };
        in_l[i] = hit;
        in_r[i] = hit;
    }

    assert_no_alloc(|| {
        for _ in 0..64 {
            processor.process_range(&in_l, &in_r, &mut out_l, &mut out_r, 0..BLOCK_FRAMES, false);
        }
    });
    assert!(out_l.iter().all(|s| s.is_finite()));
    assert!(out_r.iter().all(|s| s.is_finite()));

    let mut poison_l = [0.0_f64; BLOCK_FRAMES];
    let mut poison_r = [0.0_f64; BLOCK_FRAMES];
    poison_l[0] = f64::NAN;
    poison_l[1] = f64::INFINITY;
    poison_l[2] = f64::NEG_INFINITY;
    poison_l[3] = 1e-39;
    poison_r[0] = f64::NAN;
    assert_no_alloc(|| {
        processor.process_range(
            &poison_l,
            &poison_r,
            &mut out_l,
            &mut out_r,
            0..BLOCK_FRAMES,
            false,
        );
    });
    assert!(out_l.iter().all(|s| s.is_finite()));
    assert!(out_r.iter().all(|s| s.is_finite()));
    assert!(processor.drum_trigger_studio_telemetry().is_some());
}

#[test]
fn w2_drum_trigger_rt_chunked_vs_offline_batch_parity_and_sidechain_bleed() {
    let studio = DrumTriggerStudioState::with_standard_kit_preset();
    let snare_ch = studio.channels.get(&2).expect("snare channel");
    let seed = RenderSeed::new(0x0695_A110);
    let sample = synth_snare_sample(2048);

    let total_frames = BLOCK_FRAMES * 64;
    let mut target = vec![0.0_f32; total_frames];
    let mut aux_kick = vec![0.0_f32; total_frames];
    for hit_idx in 0..4usize {
        let start = hit_idx * 1920 + 128;
        for k in 0..256 {
            let idx = start + k;
            if idx < total_frames {
                let t = k as f32 / 48_000.0;
                let env = (-t * 40.0).exp();
                target[idx] = env * 0.85 * (2.0 * std::f32::consts::PI * 200.0 * t).sin();
            }
        }
        let bleed_start = start + 960;
        for k in 0..256 {
            let idx = bleed_start + k;
            if idx < total_frames {
                let t = k as f32 / 48_000.0;
                let env = (-t * 35.0).exp();
                let sig = env * (2.0 * std::f32::consts::PI * 75.0 * t).sin();
                target[idx] += sig * 0.12;
                aux_kick[idx] += sig * 0.90;
            }
        }
    }

    let cfg = core_channel_to_dsp_config(snare_ch, 48_000.0, seed);
    let mut rt_engine = DrumTriggerEngine::new(cfg).expect("rt engine");
    apply_core_channel_to_engine(snare_ch, &mut rt_engine, seed);
    let _ = rt_engine
        .load_slot_sample(0, 0, 0, sample.clone())
        .expect("load rt sample");

    let mut rt_l = vec![0.0_f32; total_frames];
    let mut rt_r = vec![0.0_f32; total_frames];
    assert_no_alloc(|| {
        for blk in 0..(total_frames / BLOCK_FRAMES) {
            let s = blk * BLOCK_FRAMES;
            let e = s + BLOCK_FRAMES;
            let aux_slice: [&[f32]; 1] = [&aux_kick[s..e]];
            let _ = rt_engine.process_block(
                &target[s..e],
                &aux_slice,
                &mut rt_l[s..e],
                &mut rt_r[s..e],
            );
        }
    });

    let off = run_offline_channel_replacement(
        snare_ch,
        48_000.0,
        seed,
        &[(0, 0, 0, sample)],
        &target,
        &[&aux_kick],
    )
    .expect("offline batch");

    let mut max_abs_diff = 0.0_f32;
    for i in 0..total_frames {
        assert!(rt_l[i].is_finite() && rt_r[i].is_finite());
        max_abs_diff = max_abs_diff
            .max((rt_l[i] - off.out_l[i]).abs())
            .max((rt_r[i] - off.out_r[i]).abs());
    }
    assert!(
        max_abs_diff <= 1e-6,
        "RT vs offline max_abs_diff {max_abs_diff} exceeded 1e-6"
    );
    assert!(off.telemetry.hit_total_count >= 1);
}
