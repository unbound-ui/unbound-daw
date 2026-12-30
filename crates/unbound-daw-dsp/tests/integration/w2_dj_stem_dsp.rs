use std::f32::consts::TAU;

use assert_no_alloc::assert_no_alloc;
use unbound_daw_core::dj_stem_studio_bridge::showcase_dj_stem_studio_state;
use unbound_daw_core::patch::NodeKindId;
use unbound_daw_dsp::dj_stem_remix_dsp::{
    BeatFxKind, BeatFxParams, CrossfaderCurve, DeckPlaybackMode, DjDeckConfig, MAX_DJ_DSP_DECKS,
    StemGains, StereoAudioBufferView, WhiteboxStemSplitter, WhiteboxStemSplitterConfig,
};
use unbound_daw_dsp::nodes::dj_stem_studio::DjStemStudioProcessor;
use unbound_daw_dsp::registry::{DspNodeRegistry, NODE_KIND_FX_DJ_STEM_STUDIO};
use unbound_daw_dsp::{BLOCK_FRAMES, node_kind_cpu_weight};

fn generate_test_deck_audio(freq_hz: f32, frames: usize) -> (Vec<f32>, Vec<f32>) {
    let mut left = vec![0.0_f32; frames];
    let mut right = vec![0.0_f32; frames];
    for i in 0..frames {
        let t = i as f32 / 48_000.0;
        let bass = 0.35 * (TAU * 90.0 * t).sin();
        let vocal = 0.25 * (TAU * freq_hz * t).sin();
        let hi = 0.15 * (TAU * 3200.0 * t).sin();
        left[i] = bass + vocal + hi;
        right[i] = bass + vocal - hi * 0.5;
    }
    (left, right)
}

#[test]
fn registry_contains_dj_stem_studio_and_cpu_weight() {
    let reg = DspNodeRegistry::default_registry();
    let kind = NodeKindId::new(NODE_KIND_FX_DJ_STEM_STUDIO).expect("valid kind id");
    let desc = reg
        .descriptor(&kind)
        .expect("dj stem studio descriptor registered");
    assert_eq!(desc.display_name, "DJ 分轨演出工作室");
    assert!(desc.params.len() >= 10);
    assert!(node_kind_cpu_weight(NODE_KIND_FX_DJ_STEM_STUDIO) > 0.5);
}

#[test]
fn rt_zero_alloc_dual_bus_and_offline_parity_within_1e6() {
    let total_frames = BLOCK_FRAMES * 16;
    let (a_l, a_r) = generate_test_deck_audio(440.0, total_frames);
    let (b_l, b_r) = generate_test_deck_audio(660.0, total_frames);
    let (c_l, c_r) = generate_test_deck_audio(880.0, total_frames);
    let (d_l, d_r) = generate_test_deck_audio(1100.0, total_frames);

    let sources: [Option<StereoAudioBufferView<'_>>; MAX_DJ_DSP_DECKS] = [
        Some(StereoAudioBufferView::new(&a_l, &a_r)),
        Some(StereoAudioBufferView::new(&b_l, &b_r)),
        Some(StereoAudioBufferView::new(&c_l, &c_r)),
        Some(StereoAudioBufferView::new(&d_l, &d_r)),
    ];

    let core_state = showcase_dj_stem_studio_state();
    let mut rt_proc = DjStemStudioProcessor::from_core_state(48_000.0, &core_state);
    let mut off_proc = DjStemStudioProcessor::from_core_state(48_000.0, &core_state);

    let mut cfg_a = rt_proc.deck_config(0).expect("deck a cfg");
    cfg_a.transport.mode = DeckPlaybackMode::KeyLock;
    cfg_a.transport.playing = true;
    cfg_a.beat_fx = BeatFxParams {
        kind: BeatFxKind::BeatEcho,
        wet_mix: 0.25,
        beat_division: 0.5,
        feedback: 0.35,
        bpm: 128.0,
    };
    rt_proc.set_deck_config(0, cfg_a);
    off_proc.set_deck_config(0, cfg_a);
    rt_proc.set_crossfader(0.45, CrossfaderCurve::ConstantPower);
    off_proc.set_crossfader(0.45, CrossfaderCurve::ConstantPower);
    rt_proc.set_cue_master_mix(0.3);
    off_proc.set_cue_master_mix(0.3);

    let mut rt_master_l = vec![0.0_f32; total_frames];
    let mut rt_master_r = vec![0.0_f32; total_frames];
    let mut rt_cue_l = vec![0.0_f32; total_frames];
    let mut rt_cue_r = vec![0.0_f32; total_frames];

    assert_no_alloc(|| {
        for block_idx in 0..(total_frames / BLOCK_FRAMES) {
            let start = block_idx * BLOCK_FRAMES;
            let end = start + BLOCK_FRAMES;
            let _ = rt_proc.process_dual_bus_block(
                &sources,
                &mut rt_master_l[start..end],
                &mut rt_master_r[start..end],
                &mut rt_cue_l[start..end],
                &mut rt_cue_r[start..end],
            );
        }
    });

    let off = off_proc.render_offline_dual_bus(&sources, total_frames);
    let mut max_abs_diff = 0.0_f32;
    let mut master_energy = 0.0_f32;
    let mut cue_energy = 0.0_f32;
    for i in 0..total_frames {
        assert!(rt_master_l[i].is_finite() && rt_master_r[i].is_finite());
        assert!(rt_cue_l[i].is_finite() && rt_cue_r[i].is_finite());
        max_abs_diff = max_abs_diff
            .max((rt_master_l[i] - off.master_l[i]).abs())
            .max((rt_master_r[i] - off.master_r[i]).abs())
            .max((rt_cue_l[i] - off.cue_l[i]).abs())
            .max((rt_cue_r[i] - off.cue_r[i]).abs());
        master_energy += rt_master_l[i].abs() + rt_master_r[i].abs();
        cue_energy += rt_cue_l[i].abs() + rt_cue_r[i].abs();
    }

    assert!(master_energy > 1e-2, "expected master audio energy");
    assert!(cue_energy > 1e-2, "expected cue PFL audio energy");
    assert!(
        max_abs_diff <= 1e-6,
        "RT vs offline parity exceeded 1e-6: {max_abs_diff}"
    );
}

#[test]
fn four_stem_unity_sum_reconstruction_and_nan_immunity() {
    let mut splitter = WhiteboxStemSplitter::new(WhiteboxStemSplitterConfig::default());
    let latency = splitter.latency_samples();
    let total = latency + 4096;
    let (in_l, in_r) = generate_test_deck_audio(520.0, total);
    let mut max_err = 0.0_f64;

    for i in 0..total {
        let split = splitter.process_sample(f64::from(in_l[i]), f64::from(in_r[i]));
        if i >= latency + 2048 {
            let sum_l = split.drums_l + split.bass_l + split.vocals_l + split.other_l;
            let sum_r = split.drums_r + split.bass_r + split.vocals_r + split.other_r;
            let ref_l = f64::from(in_l[i - latency]);
            let ref_r = f64::from(in_r[i - latency]);
            max_err = max_err
                .max((sum_l - ref_l).abs())
                .max((sum_r - ref_r).abs());
        }
    }
    assert!(
        max_err <= 1e-5,
        "4-Stem unity sum reconstruction error exceeded 1e-5: {max_err}"
    );

    let mut proc = DjStemStudioProcessor::new(48_000.0);
    assert!(!proc.set_float_param_by_hash(0, f64::NAN));
    assert!(!proc.set_float_param_by_hash(0, f64::INFINITY));
    let mut cfg = DjDeckConfig::default();
    cfg.transport.playing = true;
    cfg.stem_gains = StemGains::default();
    proc.set_deck_config(0, cfg);

    let mut in_l_f64 = [0.0_f64; BLOCK_FRAMES];
    let mut in_r_f64 = [0.0_f64; BLOCK_FRAMES];
    in_l_f64[0] = f64::NAN;
    in_r_f64[1] = f64::INFINITY;
    in_l_f64[2] = f64::NEG_INFINITY;
    in_r_f64[3] = 1e-315_f64;

    let mut out_l_f64 = [0.0_f64; BLOCK_FRAMES];
    let mut out_r_f64 = [0.0_f64; BLOCK_FRAMES];
    assert_no_alloc(|| {
        proc.process_range(
            &in_l_f64,
            &in_r_f64,
            &mut out_l_f64,
            &mut out_r_f64,
            0,
            BLOCK_FRAMES,
        );
    });
    for i in 0..BLOCK_FRAMES {
        assert!(out_l_f64[i].is_finite() && out_r_f64[i].is_finite());
        assert!(out_l_f64[i] == 0.0 || out_l_f64[i].abs() >= 1e-30);
        assert!(out_r_f64[i] == 0.0 || out_r_f64[i].abs() >= 1e-30);
    }
}
