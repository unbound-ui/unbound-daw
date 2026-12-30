use assert_no_alloc::assert_no_alloc;
use unbound_daw_dsp::channel_vocoder_talkbox_dsp::{
    ChannelVocoderTalkboxDsp, DspCarrierSource, DspSibilanceMode, DspVocoderMode, DspVocoderParams,
};
use unbound_daw_dsp::nodes::NodeProcessor;
use unbound_daw_dsp::nodes::channel_vocoder_studio_adapter::ChannelVocoderStudioNodeState;
use unbound_daw_dsp::{
    BLOCK_FRAMES, DspNodeRegistry, NODE_KIND_FX_CHANNEL_VOCODER_STUDIO, param_key_hash,
};

fn synth_modulator(sample_rate: f32, frames: usize) -> Vec<f32> {
    let mut out = vec![0.0_f32; frames];
    for (i, slot) in out.iter_mut().enumerate() {
        let t = i as f32 / sample_rate;
        let syllable = 0.5 + 0.5 * (2.0 * std::f32::consts::PI * 3.5 * t).sin();
        *slot = syllable
            * (0.42 * (2.0 * std::f32::consts::PI * 190.0 * t).sin()
                + 0.25 * (2.0 * std::f32::consts::PI * 540.0 * t).sin()
                + 0.16 * (2.0 * std::f32::consts::PI * 1450.0 * t).sin()
                + 0.08 * (2.0 * std::f32::consts::PI * 3200.0 * t).sin());
    }
    out
}

fn synth_ext_carrier(sample_rate: f32, frames: usize) -> Vec<f32> {
    let mut out = vec![0.0_f32; frames];
    for (i, slot) in out.iter_mut().enumerate() {
        let t = i as f32 / sample_rate;
        let phase = (t * 110.0) % 1.0;
        *slot = (phase * 2.0 - 1.0) * 0.45;
    }
    out
}

#[test]
fn channel_vocoder_studio_node_registered_and_zero_alloc_rt() {
    let registry = DspNodeRegistry::default_registry();
    let desc = registry
        .descriptor_by_str(NODE_KIND_FX_CHANNEL_VOCODER_STUDIO)
        .expect("fx.channel_vocoder_studio descriptor must be registered");
    assert_eq!(desc.kind.as_str(), NODE_KIND_FX_CHANNEL_VOCODER_STUDIO);
    assert!(desc.params.len() >= 20);

    let params = DspVocoderParams {
        mode: DspVocoderMode::ModernErbBank,
        active_bands: 24,
        carrier_source: DspCarrierSource::SuperSaw,
        ..DspVocoderParams::default()
    };
    let mut state = ChannelVocoderStudioNodeState::new(48_000.0, params, false);
    state.note_on(48, 0.9);
    state.note_on(55, 0.85);
    state.note_on(60, 0.85);

    let mut processor = NodeProcessor::ChannelVocoderStudio(Box::new(state));
    assert!(processor.is_fx());
    assert!(processor.set_float_param_by_hash(param_key_hash("formant_shift_semitones"), 2.5));
    assert!(processor.set_float_param_by_hash(param_key_hash("bandwidth_scale"), 1.1));
    assert!(processor.set_float_param_by_hash(param_key_hash("dry_wet"), 1.0));

    let mod_src = synth_modulator(48_000.0, BLOCK_FRAMES);
    let mut in_l = [0.0_f64; BLOCK_FRAMES];
    let mut in_r = [0.0_f64; BLOCK_FRAMES];
    for i in 0..BLOCK_FRAMES {
        in_l[i] = f64::from(mod_src[i]);
        in_r[i] = f64::from(mod_src[i]);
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
        "expected non-silent vocoder output, got {peak}"
    );

    let telemetry = processor
        .channel_vocoder_studio_telemetry()
        .expect("vocoder telemetry must be available");
    assert!(telemetry.output_peak_l.is_finite());
    assert!(telemetry.output_peak_r.is_finite());
    assert!(telemetry.sibilance_activity.is_finite());
}

#[test]
fn realtime_128_frame_vs_offline_parity_44k1_and_48k_and_nan_immunity() {
    for sample_rate in [44_100.0_f32, 48_000.0_f32] {
        for mode in [
            DspVocoderMode::AnalogFilterBank,
            DspVocoderMode::ModernErbBank,
            DspVocoderMode::LpcTalkbox,
            DspVocoderMode::SpectralCrossSynth,
        ] {
            let params = DspVocoderParams {
                mode,
                active_bands: 16,
                sibilance_mode: DspSibilanceMode::NoiseInjection,
                carrier_source: DspCarrierSource::ExternalSidechain,
                formant_shift_semitones: 1.5,
                dry_wet_mix: 1.0,
                ..DspVocoderParams::default()
            };
            let total_frames = BLOCK_FRAMES * 16;
            let mod_sig = synth_modulator(sample_rate, total_frames);
            let ext_sig = synth_ext_carrier(sample_rate, total_frames);

            let mut rt_dsp = ChannelVocoderTalkboxDsp::new(sample_rate);
            rt_dsp.update_params(&params);
            let mut rt_l = vec![0.0_f32; total_frames];
            let mut rt_r = vec![0.0_f32; total_frames];

            assert_no_alloc(|| {
                for chunk in 0..(total_frames / BLOCK_FRAMES) {
                    let s = chunk * BLOCK_FRAMES;
                    let e = s + BLOCK_FRAMES;
                    rt_dsp.process_block(
                        &mod_sig[s..e],
                        &mod_sig[s..e],
                        &ext_sig[s..e],
                        &ext_sig[s..e],
                        &mut rt_l[s..e],
                        &mut rt_r[s..e],
                    );
                }
            });

            let mut off_dsp = ChannelVocoderTalkboxDsp::new(sample_rate);
            off_dsp.update_params(&params);
            let mut off_l = vec![0.0_f32; total_frames];
            let mut off_r = vec![0.0_f32; total_frames];
            off_dsp.process_block(
                &mod_sig, &mod_sig, &ext_sig, &ext_sig, &mut off_l, &mut off_r,
            );

            let mut max_abs_diff = 0.0_f32;
            for i in 0..total_frames {
                assert!(rt_l[i].is_finite() && rt_r[i].is_finite());
                assert!(off_l[i].is_finite() && off_r[i].is_finite());
                max_abs_diff = max_abs_diff
                    .max((rt_l[i] - off_l[i]).abs())
                    .max((rt_r[i] - off_r[i]).abs());
            }
            assert!(
                max_abs_diff <= 1e-6,
                "sr={sample_rate} mode={mode:?} max_abs_diff={max_abs_diff} exceeded 1e-6"
            );
        }
    }

    let mut hazard_node = ChannelVocoderStudioNodeState::new(
        48_000.0,
        DspVocoderParams {
            mode: DspVocoderMode::LpcTalkbox,
            carrier_source: DspCarrierSource::ExternalSidechain,
            ..DspVocoderParams::default()
        },
        false,
    );
    let mut bad_mod = [0.0_f32; BLOCK_FRAMES];
    let mut bad_ext = [0.0_f32; BLOCK_FRAMES];
    bad_mod[0] = f32::NAN;
    bad_mod[1] = f32::INFINITY;
    bad_mod[2] = f32::NEG_INFINITY;
    bad_mod[3] = 1.0e-40_f32;
    bad_ext[0] = f32::NAN;
    bad_ext[1] = -1.0e-42_f32;
    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];
    assert_no_alloc(|| {
        hazard_node.process_dual_input_chunk(
            &bad_mod, &bad_mod, &bad_ext, &bad_ext, &mut out_l, &mut out_r,
        );
    });
    assert!(out_l.iter().all(|s| s.is_finite()));
    assert!(out_r.iter().all(|s| s.is_finite()));
}
