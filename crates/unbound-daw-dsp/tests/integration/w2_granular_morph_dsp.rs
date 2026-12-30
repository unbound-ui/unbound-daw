use assert_no_alloc::assert_no_alloc;
use unbound_daw_core::granular_morph_studio_bridge::compile_wavetable_bank_from_patch;
use unbound_daw_core::granular_wavetable_model::{
    GrainWindowKind as CoreWindowKind, GranularMorphPatch, HarmonicWarpOp,
};
use unbound_daw_dsp::granular_morph_dsp::{
    GrainWindowKind, GranularMorphDspConfig, GranularMorphParamBlock, GranularMorphSynthEngine,
};
use unbound_daw_dsp::nodes::{GranularMorphNode, NodeProcessor, NoteSource};
use unbound_daw_dsp::{
    BLOCK_FRAMES, DspNodeRegistry, NODE_KIND_SYNTH_GRANULAR_MORPH, RenderSeed, param_key_hash,
};

#[test]
fn granular_morph_synth_node_registered_instantiated_and_zero_alloc() {
    let registry = DspNodeRegistry::default_registry();
    let desc = registry
        .descriptor_by_str(NODE_KIND_SYNTH_GRANULAR_MORPH)
        .expect("synth.granular_morph_v1 descriptor must be registered");
    assert_eq!(desc.kind.as_str(), NODE_KIND_SYNTH_GRANULAR_MORPH);
    assert!(desc.params.len() >= 12);

    let mut patch = GranularMorphPatch::default();
    patch.wavetable.warp_op = HarmonicWarpOp::SpectralFold;
    patch.wavetable.warp_amount = 0.25;
    patch.grain_cloud.window_kind = CoreWindowKind::Tukey;
    let bank = compile_wavetable_bank_from_patch(&patch, None).expect("compile bank");

    let cfg = GranularMorphDspConfig {
        sample_rate: 48_000.0,
        seed: RenderSeed::new(0x4752_414E_2026_0787),
        ..GranularMorphDspConfig::default()
    };
    let mut node = GranularMorphNode::new(cfg, GranularMorphParamBlock::default());
    node.load_wavetable_bank(&bank.frames, &bank.formant_envelopes);

    let mut processor = NodeProcessor::GranularMorph(Box::new(node));
    assert!(processor.is_instrument());

    let pos_hash = param_key_hash("wavetable_pos");
    let density_hash = param_key_hash("density_hz");
    let win_hash = param_key_hash("window_kind");
    assert!(processor.set_float_param_by_hash(pos_hash, 0.55));
    assert!(processor.set_float_param_by_hash(density_hash, 64.0));
    assert!(processor.set_enum_index_by_hash(win_hash, 1));

    processor.note_on(60, 110, NoteSource::Sequence);

    let in_l = [0.0_f64; BLOCK_FRAMES];
    let in_r = [0.0_f64; BLOCK_FRAMES];
    let mut out_l = [0.0_f64; BLOCK_FRAMES];
    let mut out_r = [0.0_f64; BLOCK_FRAMES];
    let mut peak = 0.0_f64;

    assert_no_alloc(|| {
        for _ in 0..16 {
            processor.process_range(&in_l, &in_r, &mut out_l, &mut out_r, 0..BLOCK_FRAMES, false);
            for s in out_l.iter().chain(out_r.iter()) {
                peak = peak.max(s.abs());
            }
        }
    });

    assert!(out_l.iter().all(|s| s.is_finite()));
    assert!(out_r.iter().all(|s| s.is_finite()));
    assert!(
        peak > 1e-4,
        "expected non-silent granular morph output, got {peak}"
    );
    let telemetry = processor
        .granular_morph_telemetry()
        .expect("granular morph telemetry must be available");
    assert!(telemetry.active_grain_count > 0);
}

#[test]
fn planned_wavetable_rt_vs_offline_parity_and_nan_immunity() {
    let mut patch = GranularMorphPatch::default();
    patch.wavetable.harmonic_tilt = 0.35;
    patch.wavetable.odd_even_balance = 0.2;
    let bank = compile_wavetable_bank_from_patch(&patch, None).expect("compile bank");

    let seed = RenderSeed::new(0x4752_414E_2026_0788);
    let params = GranularMorphParamBlock {
        wavetable_pos: 0.42,
        density_hz: 72.0,
        grain_size_ms: 95.0,
        position_spray: 0.18,
        pitch_semitones: 0.0,
        pitch_spray_cents: 12.0,
        pan_spread: 0.65,
        window_kind: GrainWindowKind::Hann,
        formant_enabled: true,
        formant_shift_semitones: 3.0,
        ..GranularMorphParamBlock::default()
    };

    let mut rt_engine = GranularMorphSynthEngine::new(48_000.0, seed);
    let mut off_engine = GranularMorphSynthEngine::new(48_000.0, seed);
    for idx in 0..bank.frames.len() {
        rt_engine.load_wavetable_frame(idx, &bank.frames[idx], &bank.formant_envelopes[idx]);
        off_engine.load_wavetable_frame(idx, &bank.frames[idx], &bank.formant_envelopes[idx]);
    }
    rt_engine.note_on(60, 0.9);
    off_engine.note_on(60, 0.9);

    let total_frames = BLOCK_FRAMES * 12;
    let mut rt_l = vec![0.0_f32; total_frames];
    let mut rt_r = vec![0.0_f32; total_frames];
    assert_no_alloc(|| {
        for block in 0..12 {
            let s = block * BLOCK_FRAMES;
            let e = s + BLOCK_FRAMES;
            let _ = rt_engine.process_block(&params, &mut rt_l[s..e], &mut rt_r[s..e]);
        }
    });

    let (off_l, off_r) = off_engine.render_offline_stereo(&params, total_frames);
    let mut max_err = 0.0_f32;
    for i in 0..total_frames {
        max_err = max_err.max((rt_l[i] - off_l[i]).abs());
        max_err = max_err.max((rt_r[i] - off_r[i]).abs());
    }
    assert!(
        max_err <= 1e-6,
        "RT vs offline parity exceeded 1e-6: {max_err}"
    );

    let nan_params = GranularMorphParamBlock {
        wavetable_pos: f32::NAN,
        density_hz: f32::INFINITY,
        grain_size_ms: f32::NEG_INFINITY,
        formant_shift_semitones: f32::NAN,
        output_gain: f32::INFINITY,
        ..params
    };
    let mut nan_l = [0.0_f32; BLOCK_FRAMES];
    let mut nan_r = [0.0_f32; BLOCK_FRAMES];
    let _ = rt_engine.process_block(&nan_params, &mut nan_l, &mut nan_r);
    assert!(nan_l.iter().all(|s| s.is_finite()));
    assert!(nan_r.iter().all(|s| s.is_finite()));
}
