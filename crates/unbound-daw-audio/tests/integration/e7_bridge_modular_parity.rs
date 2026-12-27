use std::f64::consts::TAU;
use std::sync::Arc;

use assert_no_alloc::assert_no_alloc;
use unbound_daw_audio::{BridgeConfig, EngineCommand, PLAN_CROSSFADE_FRAMES, create_audio_bridge};
use unbound_daw_core::id::{AutomationLaneId, ProjectRevision};
use unbound_daw_core::timebase::{SampleFrame, SampleRate};
use unbound_daw_dsp::{
    BLOCK_FRAMES, BlockOutput, CompiledAutomationLanePatch, CompiledRenderPlan, DspNodeRegistry,
    PhaseVocoderStretcher, RenderKernel, RenderSeed, build_demo_project,
};

#[test]
fn bridge_split_preserves_standard_config_crossfade_metrics_and_retirement() {
    assert_eq!(PLAN_CROSSFADE_FRAMES, 64);
    let std_cfg = BridgeConfig::standard();
    assert_eq!(std_cfg, BridgeConfig::new(8, 8, 256));

    let base_project = build_demo_project().unwrap();
    let registry = DspNodeRegistry::new();
    let sr = SampleRate::new(48_000).unwrap();
    let seed = RenderSeed::new(777);

    let mut proj_a = (*base_project).clone();
    proj_a.revision = ProjectRevision::new(1);
    let mut proj_b = (*base_project).clone();
    proj_b.revision = ProjectRevision::new(2);
    for track in proj_b.tracks.values_mut() {
        track.mute = true;
    }

    let plan_a = Box::new(
        CompiledRenderPlan::compile(&Arc::new(proj_a.clone()), sr, seed, &registry).unwrap(),
    );
    let plan_b = Box::new(
        CompiledRenderPlan::compile(&Arc::new(proj_b.clone()), sr, seed, &registry).unwrap(),
    );

    let (mut controller, mut processor) = create_audio_bridge(sr, std_cfg);
    assert_eq!(processor.sample_rate(), sr);
    controller.push_plan(plan_a).unwrap();
    controller.send_command(EngineCommand::Play).unwrap();

    let mut warmup_block = BlockOutput::zeroed();
    for _ in 0..8 {
        processor.process_block(&mut warmup_block);
    }

    let mut ref_plan_a =
        CompiledRenderPlan::compile(&Arc::new(proj_a), sr, seed, &registry).unwrap();
    let mut ref_plan_b =
        CompiledRenderPlan::compile(&Arc::new(proj_b), sr, seed, &registry).unwrap();
    let mut ref_kernel_a = RenderKernel::new(SampleFrame::ZERO);
    let mut ref_kernel_b = RenderKernel::new(SampleFrame::ZERO);
    let mut ref_tmp = BlockOutput::zeroed();
    for _ in 0..8 {
        ref_kernel_a.process_block(&mut ref_plan_a, true, &[], &mut ref_tmp);
        ref_kernel_b.process_block(&mut ref_plan_b, true, &[], &mut ref_tmp);
    }
    let mut expected_old = BlockOutput::zeroed();
    let mut expected_new = BlockOutput::zeroed();
    ref_kernel_a.process_block(&mut ref_plan_a, true, &[], &mut expected_old);
    ref_kernel_b.process_block(&mut ref_plan_b, true, &[], &mut expected_new);

    controller.push_plan(plan_b).unwrap();
    let mut swapped_block = BlockOutput::zeroed();
    processor.process_block(&mut swapped_block);

    for i in 0..PLAN_CROSSFADE_FRAMES {
        let alpha = ((i + 1) as f32) / (PLAN_CROSSFADE_FRAMES as f32);
        let one_minus = 1.0 - alpha;
        let exp_l = expected_old.left[i] * one_minus + expected_new.left[i] * alpha;
        let exp_r = expected_old.right[i] * one_minus + expected_new.right[i] * alpha;
        assert_eq!(swapped_block.left[i].to_bits(), exp_l.to_bits());
        assert_eq!(swapped_block.right[i].to_bits(), exp_r.to_bits());
    }
    for i in PLAN_CROSSFADE_FRAMES..BLOCK_FRAMES {
        assert_eq!(
            swapped_block.left[i].to_bits(),
            expected_new.left[i].to_bits()
        );
        assert_eq!(
            swapped_block.right[i].to_bits(),
            expected_new.right[i].to_bits()
        );
    }

    assert_eq!(controller.drain_retired_plans(), 1);
    let snap = controller.latest_snapshot();
    assert_eq!(snap.active_revision, 2);
    assert_eq!(snap.block_counter, 9);

    let patch = Box::new(CompiledAutomationLanePatch {
        lane_id: AutomationLaneId::new(999),
        enabled: true,
        segments: Vec::new(),
    });
    controller.push_automation_patch(patch).unwrap();
    processor.process_block(&mut swapped_block);
    assert_eq!(controller.drain_retired_automation_patches(), 1);

    processor.record_callback_metrics(128, 0.001);
    processor.record_callback_metrics(256, 0.010);
    let metrics_snap = controller.latest_snapshot();
    assert_eq!(metrics_snap.last_callback_frames, 256);
    assert_eq!(metrics_snap.callback_frame_min, 128);
    assert_eq!(metrics_snap.callback_frame_max, 256);
    assert!(metrics_snap.cpu_load_ratio > 0.0);
    assert!(metrics_snap.cpu_load_peak_ratio >= metrics_snap.cpu_load_ratio);
    assert_eq!(metrics_snap.xrun_count, 1);
}

#[test]
fn phase_vocoder_and_bridge_zero_alloc_1024_blocks_gate() {
    let sr = SampleRate::new(48_000).unwrap();
    let sr_hz = sr.get();
    let src_len = 24_000usize;
    let mut src_l = Vec::with_capacity(src_len);
    let mut src_r = Vec::with_capacity(src_len);
    for i in 0..src_len {
        let t = (i as f64) / f64::from(sr_hz);
        let l = 0.4 * (TAU * 220.0 * t).sin() + 0.15 * (TAU * 440.0 * t).sin();
        let r = 0.4 * (TAU * 220.0 * t + 0.25).sin() + 0.15 * (TAU * 660.0 * t).sin();
        src_l.push(l as f32);
        src_r.push(r as f32);
    }

    let project = build_demo_project().unwrap();
    let registry = DspNodeRegistry::new();
    let plan = Box::new(
        CompiledRenderPlan::compile(&project, sr, RenderSeed::new(88), &registry).unwrap(),
    );
    let (mut controller, mut processor) = create_audio_bridge(sr, BridgeConfig::standard());
    controller.push_plan(plan).unwrap();
    controller.send_command(EngineCommand::Play).unwrap();

    let mut stretcher = PhaseVocoderStretcher::new(sr_hz, 1.25);
    let mut pv_out_l = [0.0_f32; BLOCK_FRAMES];
    let mut pv_out_r = [0.0_f32; BLOCK_FRAMES];
    let mut bridge_block = BlockOutput::zeroed();

    assert_no_alloc(|| {
        for _ in 0..1024 {
            let written = stretcher.render_block(&src_l, &src_r, &mut pv_out_l, &mut pv_out_r);
            debug_assert_eq!(written, BLOCK_FRAMES);
            processor.process_block(&mut bridge_block);
        }
    });

    let snap = controller.latest_snapshot();
    assert_eq!(snap.block_counter, 1024);
    assert_eq!(snap.nan_inf_count, 0);
    for i in 0..BLOCK_FRAMES {
        assert!(pv_out_l[i].is_finite() && pv_out_r[i].is_finite());
    }
}
