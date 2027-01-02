use super::*;

fn make_clip(
    track_id: u32,
    clip_id: u64,
    length_ticks: u64,
    loop_enabled: bool,
    loop_start_tick: u64,
    loop_end_tick: u64,
    launch_mode: LaunchMode,
) -> ClipTimingSpec {
    ClipTimingSpec {
        clip_id,
        track_id,
        length_ticks,
        loop_enabled,
        loop_start_tick,
        loop_end_tick,
        start_offset_tick: 0,
        launch_mode,
        default_quantization: LaunchQuantization::Bar,
    }
}

#[test]
fn validates_config_and_clip_boundaries() {
    let mut cfg = LegatoLaunchConfig::default();
    cfg.ppq = 0;
    let err = LegatoLaunchEngine::new(cfg).err();
    assert!(matches!(
        err,
        Some(LegatoLaunchError::InvalidPpq { ppq: 0 })
    ));
    assert!(err.as_ref().is_some_and(|e| e.to_string().contains("PPQ")));

    let mut cfg2 = LegatoLaunchConfig::default();
    cfg2.crossfade_frames = 50_000;
    let err2 = LegatoLaunchEngine::new(cfg2).err();
    assert!(matches!(
        err2,
        Some(LegatoLaunchError::InvalidCrossfadeDuration { .. })
    ));

    let mut engine = match LegatoLaunchEngine::new(LegatoLaunchConfig::default()) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    let bad_loop = make_clip(1, 10, 3840, true, 1920, 4800, LaunchMode::Legato);
    let err3 = engine.register_clip(bad_loop).err();
    assert!(matches!(
        err3,
        Some(LegatoLaunchError::InvalidLoopRange { clip_id: 10, .. })
    ));
    assert!(
        err3.as_ref()
            .is_some_and(|e| e.to_string().contains("循环区间非法"))
    );
}

#[test]
fn relative_modulo_legato_launch_aligns_unequal_loops() {
    let mut cfg = LegatoLaunchConfig::default();
    cfg.alignment_policy = PhaseAlignmentPolicy::RelativeModulo;
    cfg.unequal_wrap_mode = UnequalLoopWrapMode::ModuloWrap;
    let mut engine = match LegatoLaunchEngine::new(cfg) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };

    let clip_a = make_clip(1, 101, 15_360, true, 0, 15_360, LaunchMode::Legato);
    let clip_b = make_clip(1, 102, 7_680, true, 0, 7_680, LaunchMode::Legato);
    assert!(engine.register_clip(clip_a).is_ok());
    assert!(engine.register_clip(clip_b).is_ok());

    assert!(
        engine
            .set_active_clip(1, 101, 10_000, 10_000, false)
            .is_ok()
    );
    let req = LegatoSwitchRequest {
        track_id: 1,
        target_clip_id: 102,
        trigger_tick: 10_000,
        quantization_override: Some(LaunchQuantization::Bar),
        alignment_override: None,
    };
    let plan = match engine.queue_switch(&req) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };

    assert_eq!(plan.scheduled_switch_tick, 11_520);
    assert_eq!(plan.wait_ticks, 1_520);
    assert_eq!(plan.inherited_phase_ticks, 11_520);
    assert_eq!(plan.target_start_tick, 3_840);
    assert_eq!(plan.target_loop_cycle_index, 1);
    assert_eq!(plan.target_phase_permille, 500);
    assert!(plan.unequal_loop_folded);
    assert_eq!(plan.phase_continuity_error_ticks, 0);
    assert_eq!(
        plan.transition_kind,
        SwitchTransitionKind::SeamlessCrossfade
    );
    assert_eq!(plan.crossfade_frames, 256);

    let events = match engine.advance_to(11_520) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].target_clip_id, 102);
    assert!(events[0].unequal_loop_folded);

    let summary = engine.audit_summary();
    assert_eq!(summary.executed_switch_count, 1);
    assert_eq!(summary.unequal_loop_fold_count, 1);
    assert_eq!(summary.max_phase_error_ticks, 0);
    assert!(summary.active_track_ids.contains(&1));
}

#[test]
fn loop_relative_normalized_maps_proportions_across_odd_lengths() {
    let mut cfg = LegatoLaunchConfig::default();
    cfg.alignment_policy = PhaseAlignmentPolicy::LoopRelativeNormalized;
    let mut engine = match LegatoLaunchEngine::new(cfg) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };

    let clip_src = make_clip(2, 201, 15_360, true, 0, 15_360, LaunchMode::Legato);
    let clip_dst = make_clip(2, 202, 11_520, true, 1_920, 9_600, LaunchMode::Legato);
    assert!(engine.register_clip(clip_src).is_ok());
    assert!(engine.register_clip(clip_dst).is_ok());

    assert!(engine.set_active_clip(2, 201, 3_840, 3_840, false).is_ok());
    let req = LegatoSwitchRequest {
        track_id: 2,
        target_clip_id: 202,
        trigger_tick: 3_840,
        quantization_override: Some(LaunchQuantization::None),
        alignment_override: None,
    };
    let plan = match engine.plan_switch(&req) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };

    assert_eq!(plan.scheduled_switch_tick, 3_840);
    assert_eq!(plan.inherited_phase_ticks, 1_920);
    assert_eq!(plan.target_start_tick, 3_840);
    assert_eq!(plan.target_phase_permille, 250);
    assert!(!plan.unequal_loop_folded);
}

#[test]
fn one_shot_tail_stop_and_clamp_wrap_modes() {
    let clip = make_clip(3, 301, 7_680, true, 0, 3_840, LaunchMode::Legato);
    let clamped = clip.resolve_position(5_000, UnequalLoopWrapMode::ClampToLoopStart);
    assert_eq!(clamped.clip_tick, 0);
    assert!(clamped.wrapped_around);
    assert!(!clamped.ended_one_shot);

    let stopped = clip.resolve_position(5_000, UnequalLoopWrapMode::OneShotTailStop);
    assert_eq!(stopped.clip_tick, 3_840);
    assert!(stopped.ended_one_shot);
    assert_eq!(stopped.phase_permille, 1_000);

    let one_shot = make_clip(3, 302, 2_000, false, 0, 0, LaunchMode::Legato);
    let ended = one_shot.resolve_position(2_500, UnequalLoopWrapMode::ModuloWrap);
    assert!(ended.ended_one_shot);
    assert_eq!(ended.clip_tick, 2_000);
}

#[test]
fn global_bar_phase_and_muted_phase_preservation() {
    let mut cfg = LegatoLaunchConfig::default();
    cfg.alignment_policy = PhaseAlignmentPolicy::GlobalBarPhase;
    cfg.preserve_muted_phase = false;
    let mut engine = match LegatoLaunchEngine::new(cfg) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };

    let clip_a = make_clip(4, 401, 7_680, true, 0, 7_680, LaunchMode::Legato);
    let clip_b = make_clip(4, 402, 7_680, true, 0, 7_680, LaunchMode::Legato);
    assert!(engine.register_clip(clip_a).is_ok());
    assert!(engine.register_clip(clip_b).is_ok());

    assert!(engine.set_active_clip(4, 401, 2_880, 2_880, true).is_ok());
    let req = LegatoSwitchRequest {
        track_id: 4,
        target_clip_id: 402,
        trigger_tick: 2_880,
        quantization_override: Some(LaunchQuantization::Quarter),
        alignment_override: None,
    };
    let plan = match engine.plan_switch(&req) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    assert_eq!(plan.scheduled_switch_tick, 2_880);
    assert_eq!(plan.inherited_phase_ticks, 2_880);
    assert_eq!(plan.target_start_tick, 2_880);

    let req_preserve = LegatoSwitchRequest {
        track_id: 4,
        target_clip_id: 402,
        trigger_tick: 2_880,
        quantization_override: Some(LaunchQuantization::None),
        alignment_override: Some(PhaseAlignmentPolicy::PreserveStartOffset),
    };
    let plan2 = match engine.plan_switch(&req_preserve) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    assert_eq!(plan2.target_start_tick, 0);
}

#[test]
fn equal_power_crossfade_preserves_unit_energy() {
    let cfg = LegatoLaunchConfig::default();
    let (out_start, in_start) = cfg.equal_power_gains(0);
    let (out_mid, in_mid) = cfg.equal_power_gains(cfg.crossfade_frames / 2);
    let (out_end, in_end) = cfg.equal_power_gains(cfg.crossfade_frames);

    assert!((out_start - 1.0).abs() < 1e-9);
    assert!(in_start.abs() < 1e-9);
    assert!((out_mid * out_mid + in_mid * in_mid - 1.0).abs() < 1e-9);
    assert!(out_end.abs() < 1e-9);
    assert!((in_end - 1.0).abs() < 1e-9);

    let frames_per_beat = cfg.ticks_to_frames(960);
    assert_eq!(frames_per_beat, 24_000);
}

#[test]
fn duplicate_clip_cancel_and_stop_track_behave_deterministically() {
    let mut engine = match LegatoLaunchEngine::new(LegatoLaunchConfig::default()) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    let clip = make_clip(5, 501, 3_840, true, 0, 3_840, LaunchMode::Legato);
    assert!(engine.register_clip(clip.clone()).is_ok());
    let dup = engine.register_clip(clip).err();
    assert!(matches!(
        dup,
        Some(LegatoLaunchError::DuplicateClip {
            track_id: 5,
            clip_id: 501
        })
    ));

    let req = LegatoSwitchRequest {
        track_id: 5,
        target_clip_id: 501,
        trigger_tick: 100,
        quantization_override: Some(LaunchQuantization::Bar),
        alignment_override: None,
    };
    assert!(engine.queue_switch(&req).is_ok());
    assert!(engine.queued_plan(5).is_some());
    assert!(engine.cancel_queued_switch(5).is_some());
    assert!(engine.queued_plan(5).is_none());

    assert!(engine.set_active_clip(5, 501, 0, 0, false).is_ok());
    assert!(engine.stop_track(5).is_ok());
    assert_eq!(
        engine.active_clip(5).map(|s| s.playback_state),
        Some(ClipPlaybackState::Stopped)
    );
}
