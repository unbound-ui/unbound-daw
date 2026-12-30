use assert_no_alloc::assert_no_alloc;
use unbound_daw_core::fm_additive_studio_bridge::factory_fm_additive_presets;
use unbound_daw_core::patch::NodeKindId;
use unbound_daw_dsp::fm_additive_synth_dsp::FmSynthEvent;
use unbound_daw_dsp::nodes::fm_additive_studio::FmAdditiveStudioProcessor;
use unbound_daw_dsp::registry::{DspNodeRegistry, NODE_KIND_SYNTH_FM_ADDITIVE_STUDIO};
use unbound_daw_dsp::{BLOCK_FRAMES, RenderSeed, node_kind_cpu_weight};

#[test]
fn registry_contains_fm_additive_studio_and_cpu_weight() {
    let reg = DspNodeRegistry::default_registry();
    let kind = NodeKindId::new(NODE_KIND_SYNTH_FM_ADDITIVE_STUDIO).expect("valid kind id");
    let desc = reg
        .descriptor(&kind)
        .expect("fm additive studio descriptor registered");
    assert_eq!(desc.display_name, "通零调频与加性谐波合成工作室");
    assert!(desc.params.len() >= 10);
    assert!(node_kind_cpu_weight(NODE_KIND_SYNTH_FM_ADDITIVE_STUDIO) > 0.5);
}

#[test]
fn rt_zero_alloc_and_offline_parity_within_1e6() {
    let presets = factory_fm_additive_presets();
    let seed = RenderSeed::new(0x464D_4144_4400_0001);
    let patch = &presets[4];

    let mut rt_proc = FmAdditiveStudioProcessor::from_core_patch(48_000.0, seed, patch);
    let mut off_proc = FmAdditiveStudioProcessor::from_core_patch(48_000.0, seed, patch);

    let mut rt_l = [0.0_f32; BLOCK_FRAMES];
    let mut rt_r = [0.0_f32; BLOCK_FRAMES];
    let mut off_l = [0.0_f32; BLOCK_FRAMES];
    let mut off_r = [0.0_f32; BLOCK_FRAMES];

    let vel = (100.0_f32 / 127.0).clamp(0.01, 1.0);
    let events = [FmSynthEvent::NoteOn {
        note: 60,
        velocity: vel,
        sample_offset: 0,
    }];

    assert_no_alloc(|| {
        rt_proc.note_on(60, 100);
        let tel = rt_proc.process_block_f32(&mut rt_l, &mut rt_r);
        assert!(tel.active_voices >= 1);
    });

    let off_tel = off_proc.process_offline_f32(&events, &mut off_l, &mut off_r);
    assert!(off_tel.active_voices >= 1);

    let mut max_abs_diff = 0.0_f32;
    let mut energy = 0.0_f32;
    for i in 0..BLOCK_FRAMES {
        assert!(rt_l[i].is_finite() && rt_r[i].is_finite());
        assert!(off_l[i].is_finite() && off_r[i].is_finite());
        max_abs_diff = max_abs_diff
            .max((rt_l[i] - off_l[i]).abs())
            .max((rt_r[i] - off_r[i]).abs());
        energy += rt_l[i].abs() + rt_r[i].abs();
    }
    assert!(energy > 1e-3, "expected audible energy, got {energy}");
    assert!(
        max_abs_diff <= 1e-6,
        "RT vs offline parity exceeded 1e-6: {max_abs_diff}"
    );
}

#[test]
fn nan_inf_and_denormal_immunity_on_process_range() {
    let seed = RenderSeed::new(0x464D_4144_4400_0002);
    let mut proc = FmAdditiveStudioProcessor::new(48_000.0, seed);
    assert!(!proc.set_float_param_by_hash(0, f64::NAN));
    assert!(!proc.set_float_param_by_hash(0, f64::INFINITY));
    proc.set_pitch_bend(f32::NAN);
    proc.set_mod_wheel(f32::INFINITY);
    proc.note_on(64, 110);

    let mut out_l = [0.0_f64; BLOCK_FRAMES];
    let mut out_r = [0.0_f64; BLOCK_FRAMES];
    assert_no_alloc(|| {
        proc.process_range(&mut out_l, &mut out_r, 0..BLOCK_FRAMES);
    });
    for i in 0..BLOCK_FRAMES {
        assert!(out_l[i].is_finite() && out_r[i].is_finite());
        assert!(out_l[i] == 0.0 || out_l[i].abs() >= 1e-30);
        assert!(out_r[i] == 0.0 || out_r[i].abs() >= 1e-30);
    }
}
