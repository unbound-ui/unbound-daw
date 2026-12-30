use assert_no_alloc::assert_no_alloc;
use unbound_daw_core::NodeKindId;
use unbound_daw_core::physical_model_patch::{FACTORY_PRESET_COUNT, factory_physical_presets};
use unbound_daw_dsp::nodes::physical_model_studio::{
    PhysicalModelEngineRoute, PhysicalModelStudioProcessor, route_for_patch,
};
use unbound_daw_dsp::registry::{DspNodeRegistry, NODE_KIND_SYNTH_PHYS_MODEL_STUDIO};
use unbound_daw_dsp::smoother::param_key_hash;
use unbound_daw_dsp::{BLOCK_FRAMES, RenderSeed};

#[test]
fn w2_physical_model_dsp_all_12_presets_rt_vs_offline_parity() {
    let presets = factory_physical_presets();
    assert_eq!(presets.len(), FACTORY_PRESET_COUNT);

    let total_frames = BLOCK_FRAMES * 12;
    let sr = 48_000.0_f64;
    let seed = RenderSeed::new(0x5820_2026);

    for preset in &presets {
        let mut rt_proc = PhysicalModelStudioProcessor::from_core_patch(sr, seed, preset);
        let mut off_proc = PhysicalModelStudioProcessor::from_core_patch(sr, seed, preset);
        assert_eq!(rt_proc.route(), route_for_patch(preset));

        rt_proc.note_on(60, 108);
        off_proc.note_on(60, 108);

        let mut rt_l = vec![0.0_f32; total_frames];
        let mut rt_r = vec![0.0_f32; total_frames];
        let mut off_l = vec![0.0_f32; total_frames];
        let mut off_r = vec![0.0_f32; total_frames];

        let mut cursor = 0usize;
        while cursor < total_frames {
            let end = (cursor + BLOCK_FRAMES).min(total_frames);
            let _ = rt_proc.process_block_f32(&mut rt_l[cursor..end], &mut rt_r[cursor..end]);
            cursor = end;
        }
        let tel_off = off_proc.process_block_f32(&mut off_l, &mut off_r);

        let mut max_abs_diff = 0.0_f32;
        let mut max_abs_signal = 0.0_f32;
        for i in 0..total_frames {
            assert!(rt_l[i].is_finite(), "non-finite rt_l for {}", preset.id);
            assert!(rt_r[i].is_finite(), "non-finite rt_r for {}", preset.id);
            assert!(off_l[i].is_finite(), "non-finite off_l for {}", preset.id);
            assert!(off_r[i].is_finite(), "non-finite off_r for {}", preset.id);
            max_abs_diff = max_abs_diff
                .max((rt_l[i] - off_l[i]).abs())
                .max((rt_r[i] - off_r[i]).abs());
            max_abs_signal = max_abs_signal.max(rt_l[i].abs()).max(rt_r[i].abs());
        }

        assert!(
            max_abs_diff <= 1e-6,
            "RT vs offline max_abs_diff {} exceeded 1e-6 for preset {}",
            max_abs_diff,
            preset.id
        );
        assert!(
            max_abs_signal > 1e-4,
            "silent output for preset {}",
            preset.id
        );
        assert!(tel_off.peak_level.is_finite());
    }
}

#[test]
fn w2_physical_model_dsp_rt_param_update_and_process_zero_alloc() {
    let presets = factory_physical_presets();
    let waveguide_preset = presets
        .iter()
        .find(|p| route_for_patch(p) == PhysicalModelEngineRoute::Waveguide)
        .expect("waveguide factory preset");
    let modal_preset = presets
        .iter()
        .find(|p| route_for_patch(p) == PhysicalModelEngineRoute::Modal)
        .expect("modal factory preset");

    let mut wg_proc = PhysicalModelStudioProcessor::from_core_patch(
        48_000.0,
        RenderSeed::new(11),
        waveguide_preset,
    );
    let mut modal_proc =
        PhysicalModelStudioProcessor::from_core_patch(48_000.0, RenderSeed::new(22), modal_preset);

    let mut out_l = [0.0_f64; BLOCK_FRAMES];
    let mut out_r = [0.0_f64; BLOCK_FRAMES];

    let h_stiff = param_key_hash("stiffness_x");
    let h_damp = param_key_hash("damping_y");
    let h_exc = param_key_hash("excitation_position");
    let h_pl = param_key_hash("pickup_left_pos");
    let h_pr = param_key_hash("pickup_right_pos");

    assert_no_alloc(|| {
        wg_proc.note_on(64, 100);
        assert!(wg_proc.set_float_param_by_hash(h_stiff, 0.72));
        assert!(wg_proc.set_float_param_by_hash(h_damp, 0.31));
        assert!(wg_proc.set_float_param_by_hash(h_exc, 0.28));
        assert!(wg_proc.set_float_param_by_hash(h_pl, 0.30));
        assert!(wg_proc.set_float_param_by_hash(h_pr, 0.74));
        wg_proc.process_range(&mut out_l, &mut out_r, 0..BLOCK_FRAMES);
        wg_proc.note_off(64);

        modal_proc.note_on(67, 112);
        assert!(modal_proc.set_float_param_by_hash(h_stiff, 0.65));
        assert!(modal_proc.set_float_param_by_hash(h_damp, 0.25));
        assert!(modal_proc.set_float_param_by_hash(h_exc, 0.35));
        modal_proc.process_range(&mut out_l, &mut out_r, 0..BLOCK_FRAMES);
        modal_proc.note_off(67);
    });

    assert!(out_l.iter().all(|v| v.is_finite()));
    assert!(out_r.iter().all(|v| v.is_finite()));
}

#[test]
fn w2_physical_model_dsp_registry_contains_commercial_studio_node() {
    let registry = DspNodeRegistry::default_registry();
    let kind_id = NodeKindId::new(NODE_KIND_SYNTH_PHYS_MODEL_STUDIO).expect("kind id");
    let desc = registry
        .descriptor(&kind_id)
        .expect("physical model studio descriptor registered");
    assert_eq!(desc.kind.as_str(), NODE_KIND_SYNTH_PHYS_MODEL_STUDIO);
    assert!(desc.params.len() >= 18);
}
