use std::sync::Arc;

use assert_no_alloc::assert_no_alloc;
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::spatial_reverb_model::{
    SpatialReverbProjectState, WallFace, WallMaterialPreset, WallMaterialSpec,
    store_project_spatial_reverb, synthesize_spatial_reverb_ir_package,
};
use unbound_daw_core::timebase::{
    BeatUnit, BpmMilli, SampleFrame, SampleRate, TimeSignature, Timebase,
};
use unbound_daw_dsp::hybrid_spatial_reverb_dsp::{
    DEFAULT_CROSSFADE_FRAMES, HybridSpatialReverbEngine,
};
use unbound_daw_dsp::plan::{
    map_core_early_to_dsp, map_core_partitions_to_dsp, map_core_tail_to_dsp,
};
use unbound_daw_dsp::{
    BLOCK_FRAMES, BlockOutput, CompiledRenderPlan, DspNodeRegistry, RenderKernel, RenderSeed,
    SpatialReverbRtParams,
};

#[test]
fn w2_spatial_reverb_kernel_rt_zero_alloc_and_hot_swap() {
    let mut project = Project::new(
        NonEmptyString::new("空间混响实时零分配渲染").expect("name"),
        Timebase::new(
            BpmMilli::new(120_000).expect("bpm"),
            TimeSignature::new(4, BeatUnit::Quarter).expect("time sig"),
        ),
    );
    let mut state = SpatialReverbProjectState::default_concert_hall();
    state.tail.dry_wet_pct = 55.0;
    store_project_spatial_reverb(&mut project, &state).expect("store spatial reverb");

    let mut alt_state = state.clone();
    alt_state.room.length_m = 34.0;
    alt_state.room.wall_materials[WallFace::Back.index()] =
        WallMaterialSpec::from_preset(WallMaterialPreset::AcousticFoam);
    let alt_pkg = synthesize_spatial_reverb_ir_package(&alt_state, 48_000, 12)
        .expect("synthesize alternate ir package");
    let alt_partitions = map_core_partitions_to_dsp(&alt_pkg.partitions);

    let registry = DspNodeRegistry::default_registry();
    let sample_rate = SampleRate::new(48_000).expect("sample rate");
    let seed = RenderSeed::new(0x0788_2026);
    let mut plan = CompiledRenderPlan::compile(&Arc::new(project), sample_rate, seed, &registry)
        .expect("compile plan");
    assert!(plan.spatial_reverb_state().active);

    let mut kernel = RenderKernel::new(SampleFrame::ZERO);
    let mut out = BlockOutput::zeroed();
    let mut updated_rt = SpatialReverbRtParams::from_core(&state.early, &state.tail);
    updated_rt.rt60_mid_s = 3.1;
    updated_rt.dry_wet_pct = 65.0;

    assert_no_alloc(|| {
        plan.update_spatial_reverb_rt_params(updated_rt);
        plan.spatial_reverb_state_mut()
            .stage_partition_set(&alt_partitions, DEFAULT_CROSSFADE_FRAMES);
        for _ in 0..16 {
            kernel.process_block(&mut plan, true, &[], &mut out);
        }
        let _ = plan.spatial_reverb_dsp_telemetry();
    });

    let telemetry = plan.spatial_reverb_dsp_telemetry();
    assert!(telemetry.active);
    assert_eq!(telemetry.total_frames_processed, (BLOCK_FRAMES * 16) as u64);
    assert!(telemetry.active_partitions > 0);
    assert!(
        plan.spatial_reverb_state()
            .all_internal_states_denormal_free()
    );
    for i in 0..BLOCK_FRAMES {
        assert!(out.left[i].is_finite());
        assert!(out.right[i].is_finite());
    }
}

#[test]
fn w2_spatial_reverb_rt_vs_offline_parity_within_1e6() {
    let state = SpatialReverbProjectState::default_concert_hall();
    let sample_rate = 48_000_u32;
    let pkg = synthesize_spatial_reverb_ir_package(&state, sample_rate, 12)
        .expect("synthesize ir package");
    let partitions = map_core_partitions_to_dsp(&pkg.partitions);
    let early = map_core_early_to_dsp(&state.early);
    let tail = map_core_tail_to_dsp(&state.tail);
    let max_partitions = partitions.partition_count.max(16);

    let total_frames = BLOCK_FRAMES * 8;
    let mut in_l = vec![0.0_f32; total_frames];
    let mut in_r = vec![0.0_f32; total_frames];
    in_l[0] = 0.85;
    in_r[0] = -0.65;
    in_l[137] = 0.4;
    in_r[137] = 0.35;

    let mut rt_engine = HybridSpatialReverbEngine::new(sample_rate, max_partitions, 0x7880_0001)
        .expect("rt engine");
    rt_engine
        .stage_partition_set(&partitions, 0)
        .expect("stage rt partitions");
    rt_engine.update_tail_params(&early, &tail);
    rt_engine.snap_params_to_targets();

    let mut rt_l = vec![0.0_f32; total_frames];
    let mut rt_r = vec![0.0_f32; total_frames];
    for block in 0..8 {
        let start = block * BLOCK_FRAMES;
        let end = start + BLOCK_FRAMES;
        rt_engine.process_block(
            &in_l[start..end],
            &in_r[start..end],
            &mut rt_l[start..end],
            &mut rt_r[start..end],
        );
    }

    let mut off_engine = HybridSpatialReverbEngine::new(sample_rate, max_partitions, 0x7880_0001)
        .expect("offline engine");
    off_engine
        .stage_partition_set(&partitions, 0)
        .expect("stage offline partitions");
    off_engine.update_tail_params(&early, &tail);
    off_engine.snap_params_to_targets();
    let (off_l, off_r) = off_engine
        .process_offline(&in_l, &in_r)
        .expect("offline render");

    let mut max_err = 0.0_f32;
    let mut wet_energy = 0.0_f32;
    for i in 0..total_frames {
        max_err = max_err.max((rt_l[i] - off_l[i]).abs());
        max_err = max_err.max((rt_r[i] - off_r[i]).abs());
        wet_energy += rt_l[i].abs() + rt_r[i].abs();
    }
    assert!(wet_energy > 0.1);
    assert!(
        max_err <= 1e-6,
        "RT vs offline max absolute error exceeded 1e-6: {max_err}"
    );
}
