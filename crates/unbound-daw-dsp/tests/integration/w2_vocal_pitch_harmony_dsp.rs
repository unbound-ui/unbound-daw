use assert_no_alloc::assert_no_alloc;
use unbound_daw_dsp::nodes::NodeProcessor;
use unbound_daw_dsp::nodes::vocal_pitch_harmony_adapter::VocalPitchHarmonyNodeState;
use unbound_daw_dsp::vocal_formant_psola_dsp::{VocalFormantPsolaEngine, VocalFormantPsolaParams};
use unbound_daw_dsp::{
    BLOCK_FRAMES, DspNodeRegistry, NODE_KIND_FX_VOCAL_PITCH_HARMONY_STUDIO, RenderSeed,
    param_key_hash,
};

#[test]
fn vocal_pitch_harmony_studio_node_registered_pdc_and_zero_alloc_rt() {
    let registry = DspNodeRegistry::default_registry();
    let desc = registry
        .descriptor_by_str(NODE_KIND_FX_VOCAL_PITCH_HARMONY_STUDIO)
        .expect("fx.vocal_pitch_harmony_studio descriptor must be registered");
    assert_eq!(desc.kind.as_str(), NODE_KIND_FX_VOCAL_PITCH_HARMONY_STUDIO);
    assert!(desc.params.len() >= 18);

    let mut params = VocalFormantPsolaParams {
        lead_pitch_shift_cents: 100.0,
        lead_formant_shift_cents: 40.0,
        ..VocalFormantPsolaParams::default()
    };
    params.voices[0].enabled = true;
    params.voices[0].pitch_shift_cents = 400.0;
    params.voices[1].enabled = true;
    params.voices[1].pitch_shift_cents = 700.0;

    let state = VocalPitchHarmonyNodeState::new(48_000.0, RenderSeed::new(817), params, false);
    let mut processor = NodeProcessor::VocalPitchHarmonyStudio(Box::new(state));
    assert!(processor.is_fx());
    assert!(processor.latency_samples() > 0);

    assert!(processor.set_float_param_by_hash(param_key_hash("lead_pitch_shift_cents"), 150.0));
    assert!(processor.set_float_param_by_hash(param_key_hash("voice1_enabled"), 1.0));
    assert!(processor.set_float_param_by_hash(param_key_hash("dry_wet"), 1.0));

    let mut in_l = [0.0_f64; BLOCK_FRAMES];
    let mut in_r = [0.0_f64; BLOCK_FRAMES];
    for i in 0..BLOCK_FRAMES {
        let t = i as f64 / 48_000.0;
        let v = 0.40 * (2.0 * std::f64::consts::PI * 220.0 * t).sin()
            + 0.22 * (2.0 * std::f64::consts::PI * 440.0 * t).sin()
            + 0.10 * (2.0 * std::f64::consts::PI * 660.0 * t).sin();
        in_l[i] = v;
        in_r[i] = v;
    }
    let mut out_l = [0.0_f64; BLOCK_FRAMES];
    let mut out_r = [0.0_f64; BLOCK_FRAMES];

    let mut peak = 0.0_f64;
    assert_no_alloc(|| {
        for _ in 0..32 {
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
        "expected non-silent vocal pitch harmony output, got {peak}"
    );
    let telemetry = processor
        .vocal_pitch_harmony_telemetry()
        .expect("vocal pitch harmony telemetry must be available");
    assert!(telemetry.detected_f0_hz.is_finite());
    assert!(telemetry.lead_rms.is_finite());
}

#[test]
fn realtime_128_frame_vs_offline_parity_and_nan_denormal_immunity() {
    let mut params = VocalFormantPsolaParams {
        lead_pitch_shift_cents: 120.0,
        lead_formant_shift_cents: -50.0,
        formant_preserve_amount: 0.9,
        unvoiced_passthrough_amount: 0.85,
        ..VocalFormantPsolaParams::default()
    };
    params.voices[0].enabled = true;
    params.voices[0].pitch_shift_cents = 400.0;
    params.voices[0].gain_linear = 0.55;
    params.voices[1].enabled = true;
    params.voices[1].pitch_shift_cents = 700.0;
    params.voices[1].gain_linear = 0.45;
    params.voices[2].enabled = true;
    params.voices[2].pitch_shift_cents = -500.0;
    params.voices[2].gain_linear = 0.40;
    params.voices[3].enabled = true;
    params.voices[3].pitch_shift_cents = -1200.0;
    params.voices[3].gain_linear = 0.35;

    let total_frames = BLOCK_FRAMES * 32;
    let mut src_mono = vec![0.0_f32; total_frames];
    for (i, sample) in src_mono.iter_mut().enumerate() {
        let t = i as f32 / 48_000.0;
        *sample = 0.38 * (2.0 * std::f32::consts::PI * 240.0 * t).sin()
            + 0.20 * (2.0 * std::f32::consts::PI * 480.0 * t).sin()
            + 0.12 * (2.0 * std::f32::consts::PI * 720.0 * t).sin();
    }

    let seed = RenderSeed::new(817_002);
    let mut rt_engine = VocalFormantPsolaEngine::new(48_000.0, BLOCK_FRAMES, seed);
    rt_engine.set_params(&params);
    let mut rt_l = vec![0.0_f32; total_frames];
    let mut rt_r = vec![0.0_f32; total_frames];

    assert_no_alloc(|| {
        for chunk in 0..(total_frames / BLOCK_FRAMES) {
            let s = chunk * BLOCK_FRAMES;
            let e = s + BLOCK_FRAMES;
            rt_engine.process_block(&src_mono[s..e], &mut rt_l[s..e], &mut rt_r[s..e]);
        }
    });

    let mut off_engine = VocalFormantPsolaEngine::new(48_000.0, BLOCK_FRAMES, seed);
    off_engine.set_params(&params);
    let mut off_l = vec![0.0_f32; total_frames];
    let mut off_r = vec![0.0_f32; total_frames];
    off_engine.process_offline(&src_mono, &mut off_l, &mut off_r);

    let mut max_diff = 0.0_f32;
    for i in 0..total_frames {
        let dl = (rt_l[i] - off_l[i]).abs();
        let dr = (rt_r[i] - off_r[i]).abs();
        max_diff = max_diff.max(dl).max(dr);
    }
    assert!(
        max_diff <= 1e-6,
        "RT vs offline parity exceeded 1e-6: {max_diff}"
    );

    let mut poisoned = [1.0e-42_f32; BLOCK_FRAMES];
    poisoned[0] = f32::NAN;
    poisoned[11] = f32::INFINITY;
    poisoned[23] = f32::NEG_INFINITY;
    let mut clean_l = [0.0_f32; BLOCK_FRAMES];
    let mut clean_r = [0.0_f32; BLOCK_FRAMES];
    assert_no_alloc(|| {
        rt_engine.process_block(&poisoned, &mut clean_l, &mut clean_r);
    });
    assert!(clean_l.iter().all(|s| s.is_finite()));
    assert!(clean_r.iter().all(|s| s.is_finite()));
}
