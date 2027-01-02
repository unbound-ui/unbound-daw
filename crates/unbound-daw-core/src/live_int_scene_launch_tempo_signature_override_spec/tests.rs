use super::{
    LaunchOrigin, LaunchQuantization, OverrideConflictPolicy, SceneId, SceneLaunchDescriptor,
    SceneLaunchEngine, SceneLaunchEngineConfig, SceneTempoSigError, SignatureBoundaryPolicy,
    TempoBpm, TempoSigOverrideSpec, TempoTransitionMode, TimeSignature,
};

fn default_config(
    policy: OverrideConflictPolicy,
) -> Result<SceneLaunchEngineConfig, SceneTempoSigError> {
    Ok(SceneLaunchEngineConfig {
        ppq: 480,
        sample_rate_hz: 48_000,
        default_tempo: TempoBpm::from_bpm_int(120)?,
        default_signature: TimeSignature::new(4, 4)?,
        conflict_policy: policy,
        max_queue_depth: 8,
        max_audit_entries: 64,
    })
}

#[test]
fn test_tempo_and_signature_validation() -> Result<(), SceneTempoSigError> {
    assert!(SceneId::new(0).is_err());
    assert!(TempoBpm::from_millis(19_999).is_err());
    assert!(TempoBpm::from_millis(400_001).is_err());
    let bpm = TempoBpm::from_bpm_int(120)?;
    assert_eq!(bpm.samples_per_beat(48_000)?, 24_000);
    let sig_4_4 = TimeSignature::new(4, 4)?;
    assert_eq!(bpm.samples_per_bar(48_000, sig_4_4)?, 96_000);
    assert!(TimeSignature::new(0, 4).is_err());
    assert!(TimeSignature::new(33, 4).is_err());
    assert!(TimeSignature::new(4, 3).is_err());
    let sig_7_8 = TimeSignature::new(7, 8)?;
    assert_eq!(sig_7_8.ticks_per_beat(480)?, 240);
    assert_eq!(sig_7_8.ticks_per_bar(480)?, 1_680);
    Ok(())
}

#[test]
fn test_quantization_boundaries() -> Result<(), SceneTempoSigError> {
    let config = default_config(OverrideConflictPolicy::ReplacePending)?;
    let mut engine = SceneLaunchEngine::new(config)?;
    engine.advance_to_tick(300)?;
    assert_eq!(
        engine.compute_launch_boundary(LaunchQuantization::Immediate)?,
        300
    );
    assert_eq!(
        engine.compute_launch_boundary(LaunchQuantization::Beat(1))?,
        480
    );
    assert_eq!(
        engine.compute_launch_boundary(LaunchQuantization::Subdivision { denominator: 8 })?,
        480
    );
    assert_eq!(
        engine.compute_launch_boundary(LaunchQuantization::Bar(1))?,
        1_920
    );
    assert_eq!(
        engine.compute_signature_boundary(480, SignatureBoundaryPolicy::DeferToNextBar)?,
        1_920
    );
    assert_eq!(
        engine
            .compute_signature_boundary(480, SignatureBoundaryPolicy::CutAtQuantizationBoundary)?,
        480
    );
    assert_eq!(
        engine.compute_signature_boundary(1_920, SignatureBoundaryPolicy::WaitForDownbeatOnly)?,
        1_920
    );
    Ok(())
}

#[test]
fn test_decoupled_tempo_and_signature_switch() -> Result<(), SceneTempoSigError> {
    let config = default_config(OverrideConflictPolicy::ReplacePending)?;
    let mut engine = SceneLaunchEngine::new(config)?;
    let scene_id = SceneId::new(10)?;
    engine.register_scene(SceneLaunchDescriptor {
        scene_id,
        label: String::from("副歌切拍"),
        quantization: LaunchQuantization::Beat(1),
        override_spec: TempoSigOverrideSpec {
            tempo: Some(TempoBpm::from_bpm_int(140)?),
            time_signature: Some(TimeSignature::new(3, 4)?),
            transition_mode: TempoTransitionMode::Instant,
            signature_boundary_policy: SignatureBoundaryPolicy::DeferToNextBar,
        },
        priority: 5,
    })?;

    engine.advance_to_tick(100)?;
    let scheduled = engine.trigger_scene(scene_id, LaunchOrigin::ControllerPad)?;
    assert_eq!(scheduled.effective_tick, 480);
    assert_eq!(scheduled.signature_effective_tick, Some(1_920));

    let mid = engine.advance_to_tick(960)?;
    assert!(mid.tempo_changed);
    assert!(!mid.signature_changed);
    assert_eq!(mid.active_tempo.as_millis(), 140_000);
    assert_eq!(mid.active_signature, TimeSignature::new(4, 4)?);

    let after = engine.advance_to_tick(2_400)?;
    assert!(!after.tempo_changed);
    assert!(after.signature_changed);
    assert_eq!(after.active_signature, TimeSignature::new(3, 4)?);
    assert_eq!(after.active_bar, 1);
    assert_eq!(after.active_beat_in_bar, 1);
    engine.verify_invariants()?;
    Ok(())
}

#[test]
fn test_conflict_policies() -> Result<(), SceneTempoSigError> {
    let s1 = SceneId::new(1)?;
    let s2 = SceneId::new(2)?;
    let make_desc =
        |id: SceneId, label: &str| -> Result<SceneLaunchDescriptor, SceneTempoSigError> {
            Ok(SceneLaunchDescriptor {
                scene_id: id,
                label: String::from(label),
                quantization: LaunchQuantization::Bar(1),
                override_spec: TempoSigOverrideSpec::none(),
                priority: 1,
            })
        };

    let mut reject_engine =
        SceneLaunchEngine::new(default_config(OverrideConflictPolicy::Reject)?)?;
    reject_engine.register_scene(make_desc(s1, "场景一")?)?;
    reject_engine.register_scene(make_desc(s2, "场景二")?)?;
    reject_engine.advance_to_tick(100)?;
    let _ = reject_engine.trigger_scene(s1, LaunchOrigin::ControllerPad)?;
    let err = reject_engine.trigger_scene(s2, LaunchOrigin::KeyboardShortcut);
    assert!(matches!(
        err,
        Err(SceneTempoSigError::PendingSwitchConflict { .. })
    ));

    let mut queue_engine =
        SceneLaunchEngine::new(default_config(OverrideConflictPolicy::QueueAfterCurrent)?)?;
    queue_engine.register_scene(make_desc(s1, "场景一")?)?;
    queue_engine.register_scene(make_desc(s2, "场景二")?)?;
    queue_engine.advance_to_tick(100)?;
    let _ = queue_engine.trigger_scene(s1, LaunchOrigin::FollowAction)?;
    let _ = queue_engine.trigger_scene(s2, LaunchOrigin::TimelineCue)?;
    assert_eq!(queue_engine.pending_switches().len(), 2);
    Ok(())
}

#[test]
fn test_tempo_ramps_and_fingerprint_determinism() -> Result<(), SceneTempoSigError> {
    let mut engine =
        SceneLaunchEngine::new(default_config(OverrideConflictPolicy::ReplacePending)?)?;
    let linear_id = SceneId::new(20)?;
    engine.register_scene(SceneLaunchDescriptor {
        scene_id: linear_id,
        label: String::from("线性加速"),
        quantization: LaunchQuantization::Immediate,
        override_spec: TempoSigOverrideSpec {
            tempo: Some(TempoBpm::from_bpm_int(160)?),
            time_signature: None,
            transition_mode: TempoTransitionMode::LinearRamp { beats: 4 },
            signature_boundary_policy: SignatureBoundaryPolicy::DeferToNextBar,
        },
        priority: 3,
    })?;

    let _ = engine.trigger_scene(linear_id, LaunchOrigin::ControllerPad)?;
    let half = engine.advance_to_tick(960)?;
    assert!(half.tempo_changed);
    assert_eq!(half.active_tempo.as_millis(), 140_000);
    let done = engine.advance_to_tick(1_920)?;
    assert_eq!(done.active_tempo.as_millis(), 160_000);
    let snap1 = engine.snapshot();
    let snap2 = engine.snapshot();
    assert_eq!(snap1.state_fingerprint, snap2.state_fingerprint);
    assert!(snap1.active_ramp.is_none());
    engine.verify_invariants()?;
    Ok(())
}

#[test]
fn test_exponential_ramp_and_cancel_and_backward_seek() -> Result<(), SceneTempoSigError> {
    let mut engine =
        SceneLaunchEngine::new(default_config(OverrideConflictPolicy::ReplacePending)?)?;
    let exp_id = SceneId::new(30)?;
    engine.register_scene(SceneLaunchDescriptor {
        scene_id: exp_id,
        label: String::from("指数渐变"),
        quantization: LaunchQuantization::Beat(1),
        override_spec: TempoSigOverrideSpec {
            tempo: Some(TempoBpm::from_bpm_int(240)?),
            time_signature: None,
            transition_mode: TempoTransitionMode::ExponentialRamp { beats: 2 },
            signature_boundary_policy: SignatureBoundaryPolicy::DeferToNextBar,
        },
        priority: 4,
    })?;

    let scheduled = engine.trigger_scene(exp_id, LaunchOrigin::TimelineCue)?;
    assert_eq!(engine.cancel_pending(scheduled.sequence_id), Ok(()));
    assert!(engine.pending_switches().is_empty());

    let _ = engine.trigger_scene(exp_id, LaunchOrigin::ControllerPad)?;
    let _ = engine.advance_to_tick(480)?;
    let expected_mid = engine.tempo_at_tick(480);
    assert!(expected_mid.as_millis() > 160_000 && expected_mid.as_millis() < 180_000);
    let err = engine.advance_to_tick(100);
    assert!(matches!(
        err,
        Err(SceneTempoSigError::BackwardTickSeek { .. })
    ));
    Ok(())
}

#[test]
fn test_error_messages_are_chinese() -> Result<(), SceneTempoSigError> {
    let errs = vec![
        SceneTempoSigError::InvalidSceneId,
        SceneTempoSigError::InvalidSceneLabel,
        SceneTempoSigError::NumericOverflow,
        SceneTempoSigError::DuplicateScene { scene_id: 1 },
        SceneTempoSigError::SceneNotFound { scene_id: 2 },
        SceneTempoSigError::PendingQueueFull { limit: 8 },
    ];
    for err in errs {
        let text = err.to_string();
        assert!(text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
    Ok(())
}
