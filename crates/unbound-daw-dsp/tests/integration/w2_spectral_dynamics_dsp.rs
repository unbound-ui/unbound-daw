use assert_no_alloc::assert_no_alloc;
use unbound_daw_dsp::nodes::NodeProcessor;
use unbound_daw_dsp::nodes::spectral_dynamics_adapter::SpectralDynamicsNodeState;
use unbound_daw_dsp::spectral_dynamics_dsp::{
    ResonanceCharacterMode, SPECDYN_FFT_SIZE, SpectralDynamicsDspParams, SpectralDynamicsStudioDsp,
};
use unbound_daw_dsp::{
    BLOCK_FRAMES, DspNodeRegistry, NODE_KIND_FX_SPECTRAL_DYNAMICS_STUDIO, param_key_hash,
};

#[test]
fn spectral_dynamics_studio_node_registered_latency_and_zero_alloc_rt() {
    let registry = DspNodeRegistry::default_registry();
    let desc = registry
        .descriptor_by_str(NODE_KIND_FX_SPECTRAL_DYNAMICS_STUDIO)
        .expect("fx.spectral_dynamics_studio descriptor must be registered");
    assert_eq!(desc.kind.as_str(), NODE_KIND_FX_SPECTRAL_DYNAMICS_STUDIO);
    assert!(desc.params.len() >= 15);

    let mut params = SpectralDynamicsDspParams::default();
    params.slot_a.eq_nodes[0].enabled = true;
    params.slot_a.eq_nodes[0].freq_hz = 2500.0;
    params.slot_a.eq_nodes[0].dynamic_enabled = true;
    params.slot_a.eq_nodes[0].dynamic_range_db = -6.0;
    params.slot_a.resonance.enabled = true;
    params.slot_a.resonance.depth = 4.0;
    params.slot_a.transient.enabled = true;
    params.slot_a.transient.bands[0].transient_gain_db = 4.5;
    params.slot_b = params.slot_a;

    let state = SpectralDynamicsNodeState::new(48_000.0, params)
        .expect("create spectral dynamics node state");
    let mut processor = NodeProcessor::SpectralDynamicsStudio(Box::new(state));
    assert!(processor.is_fx());
    assert_eq!(processor.latency_samples(), SPECDYN_FFT_SIZE);

    let depth_hash = param_key_hash("resonance_depth");
    let char_hash = param_key_hash("resonance_character");
    let listen_hash = param_key_hash("listen_mode");
    assert!(processor.set_float_param_by_hash(depth_hash, 5.5));
    assert!(processor.set_enum_index_by_hash(char_hash, 1));
    assert!(processor.set_enum_index_by_hash(listen_hash, 0));

    let mut in_l = [0.0_f64; BLOCK_FRAMES];
    let mut in_r = [0.0_f64; BLOCK_FRAMES];
    for i in 0..BLOCK_FRAMES {
        let t = i as f64 / 48_000.0;
        in_l[i] = 0.35 * (2.0 * std::f64::consts::PI * 440.0 * t).sin()
            + 0.20 * (2.0 * std::f64::consts::PI * 3500.0 * t).sin();
        in_r[i] = 0.30 * (2.0 * std::f64::consts::PI * 660.0 * t).cos()
            + 0.18 * (2.0 * std::f64::consts::PI * 3500.0 * t).sin();
    }
    let mut out_l = [0.0_f64; BLOCK_FRAMES];
    let mut out_r = [0.0_f64; BLOCK_FRAMES];

    let mut peak = 0.0_f64;
    assert_no_alloc(|| {
        for _ in 0..24 {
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
        "expected non-silent spectral dynamics output, got {peak}"
    );
    let telemetry = processor
        .spectral_dynamics_telemetry()
        .expect("spectral dynamics telemetry must be available");
    assert_eq!(telemetry.total_latency_samples, SPECDYN_FFT_SIZE);
    assert!(telemetry.peak_out_dbfs.is_finite());
}

#[test]
fn realtime_128_frame_vs_offline_parity_and_no_alloc_and_nan_immunity() {
    let mut params = SpectralDynamicsDspParams::default();
    params.slot_a.eq_nodes[0].enabled = true;
    params.slot_a.eq_nodes[0].freq_hz = 1200.0;
    params.slot_a.eq_nodes[0].static_gain_db = -2.0;
    params.slot_a.eq_nodes[0].dynamic_enabled = true;
    params.slot_a.eq_nodes[0].dynamic_range_db = -4.5;
    params.slot_a.resonance.enabled = true;
    params.slot_a.resonance.character = ResonanceCharacterMode::Soft;
    params.slot_a.resonance.depth = 3.5;
    params.slot_a.transient.enabled = true;
    params.slot_a.transient.bands[1].transient_gain_db = 3.0;
    params.slot_a.transient.bands[1].sustain_gain_db = -2.5;
    params.slot_b = params.slot_a;

    let total_frames = BLOCK_FRAMES * 24;
    let mut src_l = vec![0.0_f32; total_frames];
    let mut src_r = vec![0.0_f32; total_frames];
    for i in 0..total_frames {
        let t = i as f32 / 48_000.0;
        src_l[i] = 0.30 * (2.0 * std::f32::consts::PI * 220.0 * t).sin()
            + 0.18 * (2.0 * std::f32::consts::PI * 3200.0 * t).sin();
        src_r[i] = 0.28 * (2.0 * std::f32::consts::PI * 330.0 * t).cos()
            + 0.16 * (2.0 * std::f32::consts::PI * 3200.0 * t).sin();
    }

    let mut rt_dsp = SpectralDynamicsStudioDsp::new(48_000.0).expect("create rt dsp");
    rt_dsp.set_params(&params).expect("set rt params");
    let mut rt_l = src_l.clone();
    let mut rt_r = src_r.clone();

    assert_no_alloc(|| {
        for chunk in 0..(total_frames / BLOCK_FRAMES) {
            let s = chunk * BLOCK_FRAMES;
            let e = s + BLOCK_FRAMES;
            let _ = rt_dsp.process_block(&mut rt_l[s..e], &mut rt_r[s..e], None, None);
        }
    });

    let mut off_dsp = SpectralDynamicsStudioDsp::new(48_000.0).expect("create offline dsp");
    off_dsp.set_params(&params).expect("set offline params");
    let (off_l, off_r, _) = off_dsp
        .process_offline_stereo(&src_l, &src_r, None, None)
        .expect("offline process");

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

    let mut nan_l = [0.1_f32; BLOCK_FRAMES];
    let mut nan_r = [-0.1_f32; BLOCK_FRAMES];
    nan_l[3] = f32::NAN;
    nan_l[19] = f32::INFINITY;
    nan_r[37] = f32::NEG_INFINITY;
    let _ = rt_dsp.process_block(&mut nan_l, &mut nan_r, None, None);
    assert!(nan_l.iter().all(|s| s.is_finite()));
    assert!(nan_r.iter().all(|s| s.is_finite()));
}
