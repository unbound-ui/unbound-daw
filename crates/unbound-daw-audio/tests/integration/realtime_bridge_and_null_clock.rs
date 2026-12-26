use std::sync::Arc;
use std::thread;
use std::time::Duration;

use assert_no_alloc::assert_no_alloc;
use unbound_daw_audio::{
    AudioBackend, AudioEngineSnapshot, BridgeConfig, EngineCommand, NullClockBackend,
    NullClockMode, create_audio_bridge,
};
use unbound_daw_core::id::{BusId, PatchNodeId, ProjectRevision};
use unbound_daw_core::model::{MidiPitch, MidiVelocity};
use unbound_daw_core::timebase::{RoundingMode, SampleFrame, SampleRate, Tick};
use unbound_daw_dsp::{
    BLOCK_FRAMES, BlockOutput, CompiledRenderPlan, DEMO_TOTAL_TICKS, DspNodeRegistry,
    OfflineRenderer, RenderSeed, build_demo_project, param_key_hash,
};

#[test]
fn manual_step_null_clock_matches_offline_renderer_bit_for_bit() {
    let project = build_demo_project().unwrap();
    let registry = DspNodeRegistry::new();
    let sr = SampleRate::new(48_000).unwrap();
    let seed = RenderSeed::new(0x1357_2468);
    let end_frame = project
        .timebase
        .tick_to_sample(Tick::new(DEMO_TOTAL_TICKS / 2), sr, RoundingMode::Nearest)
        .unwrap();

    let offline =
        OfflineRenderer::render_buffer(&project, sr, seed, SampleFrame::ZERO, end_frame, &registry)
            .unwrap();

    let plan = Box::new(CompiledRenderPlan::compile(&project, sr, seed, &registry).unwrap());
    let (mut controller, processor) = create_audio_bridge(sr, BridgeConfig::standard());
    let mut backend = NullClockBackend::new(NullClockMode::ManualStep, processor);
    backend.start().unwrap();
    controller.push_plan(plan).unwrap();
    controller.send_command(EngineCommand::Play).unwrap();

    let total_frames = end_frame.get() as usize;
    let mut rt_left = Vec::with_capacity(total_frames);
    let mut rt_right = Vec::with_capacity(total_frames);
    let mut block = BlockOutput::zeroed();

    while rt_left.len() < total_frames {
        backend.step_block(&mut block).unwrap();
        let take = (total_frames - rt_left.len()).min(BLOCK_FRAMES);
        rt_left.extend_from_slice(&block.left[..take]);
        rt_right.extend_from_slice(&block.right[..take]);
    }

    let mut max_abs_diff = 0.0_f32;
    for i in 0..total_frames {
        max_abs_diff = max_abs_diff
            .max((rt_left[i] - offline.left[i]).abs())
            .max((rt_right[i] - offline.right[i]).abs());
    }
    assert_eq!(max_abs_diff, 0.0);

    let snap: AudioEngineSnapshot = controller.latest_snapshot();
    assert!(snap.is_playing);
    assert!(snap.block_counter > 0);
    assert_eq!(snap.nan_inf_count, 0);
    assert_eq!(snap.clip_count, 0);
    assert_eq!(snap.track_meter_count, 5);
    assert_eq!(snap.bus_meter_count, 3);
    assert_eq!(snap.cpu_load_ratio, 0.0);
    assert_eq!(snap.cpu_load_peak_ratio, 0.0);
    backend.stop().unwrap();
}

#[test]
fn realtime_callback_zero_alloc_over_1000_blocks_with_plan_swaps_deferral_and_live_notes() {
    let base_project = build_demo_project().unwrap();
    let registry = DspNodeRegistry::new();
    let sr = SampleRate::new(48_000).unwrap();
    let seed = RenderSeed::new(999);
    let first_track_id = *base_project.tracks.keys().next().unwrap();
    let first_bus_id = *base_project.buses.keys().next().unwrap();
    let first_node_id = *base_project
        .tracks
        .values()
        .next()
        .unwrap()
        .patch
        .nodes
        .keys()
        .next()
        .unwrap();

    let mut precompiled_plans = Vec::with_capacity(6);
    for rev in 1_u64..=6 {
        let mut cloned = (*base_project).clone();
        cloned.revision = ProjectRevision::new(rev);
        let plan = CompiledRenderPlan::compile(&Arc::new(cloned), sr, seed, &registry).unwrap();
        precompiled_plans.push(Box::new(plan));
    }

    let config = BridgeConfig::new(8, 1, 256);
    let (mut controller, processor) = create_audio_bridge(sr, config);
    let mut backend = NullClockBackend::new(NullClockMode::ManualStep, processor);
    backend.start().unwrap();

    let initial_plan = precompiled_plans.remove(0);
    controller.push_plan_without_drain(initial_plan).unwrap();
    controller.send_command(EngineCommand::Play).unwrap();

    let mut pending_iter = precompiled_plans.into_iter();
    let plan_rev2 = pending_iter.next().unwrap();
    let plan_rev3 = pending_iter.next().unwrap();
    let plan_rev4 = pending_iter.next().unwrap();
    let plan_rev5 = pending_iter.next().unwrap();
    let plan_rev6 = pending_iter.next().unwrap();

    let mut block = BlockOutput::zeroed();
    let pitch = MidiPitch::new(64).unwrap();
    let velocity = MidiVelocity::new(110).unwrap();
    let hash_kick = param_key_hash("kick_pitch_hz");

    let mut opt_rev2 = Some(plan_rev2);
    let mut opt_rev3 = Some(plan_rev3);
    let mut opt_rev4 = Some(plan_rev4);
    let mut opt_rev5 = Some(plan_rev5);
    let mut opt_rev6 = Some(plan_rev6);

    assert_no_alloc(|| {
        for idx in 0..1024_u32 {
            if idx == 100
                && let Some(p) = opt_rev2.take()
            {
                let _ = controller.push_plan_without_drain(p);
            }
            if idx == 200
                && let Some(p) = opt_rev3.take()
            {
                let _ = controller.push_plan_without_drain(p);
            }
            if idx == 210
                && let Some(p) = opt_rev4.take()
            {
                let _ = controller.push_plan_without_drain(p);
            }
            if idx == 300 {
                let _ = controller.send_command(EngineCommand::SetTrackGainPan {
                    track_id: first_track_id,
                    gain_db: -3.0,
                    pan: 0.15,
                });
                let _ = controller.send_command(EngineCommand::SetBusGainPan {
                    bus_id: first_bus_id,
                    gain_db: -2.0,
                    pan: -0.1,
                });
                let _ = controller.send_command(EngineCommand::SetNodeFloatParam {
                    node_id: first_node_id,
                    param_hash: hash_kick,
                    value: 56.0,
                });
                let _ = controller.send_command(EngineCommand::SetNodeBypass {
                    node_id: PatchNodeId::new(9001),
                    bypass: true,
                });
            }
            if idx == 400 {
                let _ = controller.send_command(EngineCommand::LiveNoteOn {
                    track_id: first_track_id,
                    pitch,
                    velocity,
                });
            }
            if idx == 460 {
                let _ = controller.send_command(EngineCommand::LiveNoteOff {
                    track_id: first_track_id,
                    pitch,
                });
            }
            if idx == 500 {
                let _ = controller.send_command(EngineCommand::SetNodeBypass {
                    node_id: PatchNodeId::new(9001),
                    bypass: false,
                });
            }
            if idx == 700
                && let Some(p) = opt_rev5.take()
            {
                let _ = controller.push_plan_without_drain(p);
            }
            if idx == 900
                && let Some(p) = opt_rev6.take()
            {
                let _ = controller.push_plan_without_drain(p);
            }
            backend.step_block(&mut block).unwrap();
            let _ = controller.latest_snapshot();
        }
    });

    let snap_before_drain = controller.latest_snapshot();
    assert_eq!(snap_before_drain.block_counter, 1024);
    assert!(
        snap_before_drain.swap_deferred_count > 0,
        "expected swap_deferred_count > 0 when retired queue capacity is 1 without draining"
    );
    assert_eq!(snap_before_drain.nan_inf_count, 0);
    assert_eq!(snap_before_drain.track_meter_count, 5);
    assert_eq!(snap_before_drain.bus_meter_count, 3);
    assert_eq!(snap_before_drain.bus_meters[0].id, BusId::new(1).get());

    let drained = controller.drain_retired_plans();
    assert!(drained >= 1);

    for _ in 0..16 {
        backend.step_block(&mut block).unwrap();
        let _ = controller.drain_retired_plans();
    }
    let snap_after = controller.latest_snapshot();
    assert_eq!(snap_after.active_revision, 6);
    backend.stop().unwrap();
}

#[test]
fn wall_clock_null_backend_drives_real_process_block_and_updates_snapshot() {
    let project = build_demo_project().unwrap();
    let registry = DspNodeRegistry::new();
    let sr = SampleRate::new(48_000).unwrap();
    let seed = RenderSeed::new(2026);
    let plan = Box::new(CompiledRenderPlan::compile(&project, sr, seed, &registry).unwrap());

    let (mut controller, processor) = create_audio_bridge(sr, BridgeConfig::standard());
    let mut backend = NullClockBackend::new(NullClockMode::WallClock, processor);
    controller.push_plan(plan).unwrap();
    controller.send_command(EngineCommand::Play).unwrap();

    backend.start().unwrap();
    assert!(backend.is_running());

    thread::sleep(Duration::from_millis(80));
    let snap = controller.latest_snapshot();
    assert!(snap.is_playing);
    assert!(snap.block_counter >= 5);
    assert!(snap.playhead_frame >= (BLOCK_FRAMES as u64) * 5);
    assert!(snap.peak_l > 0.0 || snap.peak_r > 0.0);
    assert_eq!(snap.nan_inf_count, 0);
    assert_eq!(snap.clip_count, 0);
    assert_eq!(snap.track_meter_count, 5);
    assert_eq!(snap.bus_meter_count, 3);

    backend.stop().unwrap();
    assert!(!backend.is_running());
}
