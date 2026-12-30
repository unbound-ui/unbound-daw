use assert_no_alloc::assert_no_alloc;
use unbound_daw_core::multitap_mod_fx_studio_bridge::{
    compile_model_patch_plan, factory_preset_model_patches_24,
};
use unbound_daw_dsp::multitap_bbd_mod_dsp::MultiTapBbdModDspEngine;
use unbound_daw_dsp::nodes::NodeProcessor;
use unbound_daw_dsp::nodes::multitap_bbd_mod_adapter::{
    MultiTapBbdModNode, core_patch_to_dsp_snapshot, core_plan_to_dsp_plan,
};
use unbound_daw_dsp::{
    BLOCK_FRAMES, DspNodeRegistry, NODE_KIND_FX_MULTITAP_BBD_MOD, RenderSeed, param_key_hash,
};

#[test]
fn w2_modfx_dsp_node_registered_tempo_sync_aux_send_and_zero_alloc() {
    let registry = DspNodeRegistry::default_registry();
    let desc = registry
        .descriptor_by_str(NODE_KIND_FX_MULTITAP_BBD_MOD)
        .expect("fx.multitap_bbd_mod_v1 descriptor must be registered");
    assert_eq!(desc.kind.as_str(), NODE_KIND_FX_MULTITAP_BBD_MOD);
    assert!(desc.params.len() >= 25);

    let presets = factory_preset_model_patches_24();
    let preset = &presets[0];
    let plan = compile_model_patch_plan(preset, 128.0, 48_000, 0.0).expect("compile preset plan");
    let node = MultiTapBbdModNode::from_core_patch_and_plan(
        48_000,
        RenderSeed::new(0x0855_2026),
        preset,
        &plan,
    )
    .expect("create multitap bbd mod node");
    let mut processor = NodeProcessor::MultiTapBbdMod(Box::new(node));
    assert!(processor.is_fx());

    processor.set_tempo_bpm(140.0);
    assert!(processor.set_float_param_by_hash(param_key_hash("aux_send_mode"), 1.0));
    assert!(processor.set_enum_index_by_hash(param_key_hash("color_mode"), 2));

    let mut in_l = [0.0_f64; BLOCK_FRAMES];
    let mut in_r = [0.0_f64; BLOCK_FRAMES];
    for i in 0..BLOCK_FRAMES {
        let t = i as f64 / 48_000.0;
        in_l[i] = 0.4 * (2.0 * std::f64::consts::PI * 440.0 * t).sin();
        in_r[i] = 0.35 * (2.0 * std::f64::consts::PI * 660.0 * t).cos();
    }
    let mut out_l = [0.0_f64; BLOCK_FRAMES];
    let mut out_r = [0.0_f64; BLOCK_FRAMES];

    assert_no_alloc(|| {
        for _ in 0..48 {
            processor.process_range(&in_l, &in_r, &mut out_l, &mut out_r, 0..BLOCK_FRAMES, false);
        }
    });

    assert!(out_l.iter().all(|s| s.is_finite()));
    assert!(out_r.iter().all(|s| s.is_finite()));
    let tel = processor
        .multitap_bbd_mod_telemetry()
        .expect("multitap bbd mod telemetry must be present");
    assert!(tel.input_peak_l.is_finite());
    assert!(tel.wet_peak_l.is_finite());
}

#[test]
fn w2_modfx_dsp_all_24_presets_rt_vs_offline_parity_and_external_sidechain() {
    let presets = factory_preset_model_patches_24();
    let total_frames = BLOCK_FRAMES * 16;
    let mut src_l = vec![0.0_f32; total_frames];
    let mut src_r = vec![0.0_f32; total_frames];
    let mut sc_l = vec![0.0_f32; total_frames];
    let mut sc_r = vec![0.0_f32; total_frames];
    for i in 0..total_frames {
        let t = i as f32 / 48_000.0;
        let env = if i < 256 { 1.0 } else { 0.15 };
        src_l[i] = env * 0.45 * (2.0 * std::f32::consts::PI * 330.0 * t).sin();
        src_r[i] = env * 0.40 * (2.0 * std::f32::consts::PI * 495.0 * t).cos();
        sc_l[i] = 0.75 * (2.0 * std::f32::consts::PI * 180.0 * t).sin();
        sc_r[i] = sc_l[i];
    }

    let seed = RenderSeed::new(0x0855_A110);
    for preset in &presets {
        let plan = compile_model_patch_plan(preset, 120.0, 48_000, 0.0).expect("compile plan");
        let dsp_patch = core_patch_to_dsp_snapshot(preset);
        let dsp_plan = core_plan_to_dsp_plan(&plan);

        let mut rt_engine = MultiTapBbdModDspEngine::new(48_000, seed).expect("rt engine");
        rt_engine.apply_plan_and_params(&dsp_patch, &dsp_plan);
        let mut rt_l = vec![0.0_f32; total_frames];
        let mut rt_r = vec![0.0_f32; total_frames];
        assert_no_alloc(|| {
            for blk in 0..(total_frames / BLOCK_FRAMES) {
                let s = blk * BLOCK_FRAMES;
                let e = s + BLOCK_FRAMES;
                let _ = rt_engine.process_block(
                    &src_l[s..e],
                    &src_r[s..e],
                    Some(&sc_l[s..e]),
                    Some(&sc_r[s..e]),
                    &mut rt_l[s..e],
                    &mut rt_r[s..e],
                );
            }
        });

        let mut off_engine = MultiTapBbdModDspEngine::new(48_000, seed).expect("off engine");
        off_engine.apply_plan_and_params(&dsp_patch, &dsp_plan);
        let (off_l, off_r, _) = off_engine
            .process_offline_stereo(&src_l, &src_r, Some(&sc_l), Some(&sc_r))
            .expect("offline process");

        let mut max_abs_diff = 0.0_f32;
        for i in 0..total_frames {
            assert!(rt_l[i].is_finite() && rt_r[i].is_finite());
            max_abs_diff = max_abs_diff
                .max((rt_l[i] - off_l[i]).abs())
                .max((rt_r[i] - off_r[i]).abs());
        }
        assert!(
            max_abs_diff <= 1e-6,
            "RT vs offline max_abs_diff {} exceeded 1e-6 for preset {}",
            max_abs_diff,
            preset.patch_id
        );
    }
}
