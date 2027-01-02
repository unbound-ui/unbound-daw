use super::*;

fn sample_transport(current_tick: u64) -> TransportSnapshot {
    TransportSnapshot {
        current_tick,
        current_bpm: 120.0,
        current_time_sig: TimeSignature::default(),
        ppq: 480,
        is_playing: true,
        is_external_sync_locked: false,
    }
}

fn sample_spec(
    scene_id: &str,
    target_bpm: Option<f64>,
    target_time_sig: Option<TimeSignature>,
    quantization: LaunchQuantization,
    source: ConflictSource,
    issued_seq: u64,
) -> SceneTempoTimeSigSpec {
    SceneTempoTimeSigSpec {
        scene_id: scene_id.to_string(),
        scene_name: format!("场景 {}", scene_id),
        target_bpm,
        target_time_sig,
        quantization,
        curve: TempoChangeCurve::Step,
        source,
        priority_override: None,
        issued_at_tick: 0,
        issued_seq,
        allow_mid_bar_meter_change: false,
    }
}

#[test]
fn time_signature_validation_and_tick_math() {
    let sig_4_4 = TimeSignature::new(4, 4);
    assert!(sig_4_4.is_ok());
    if let Ok(sig) = sig_4_4 {
        assert_eq!(sig.bar_ticks(480), Ok(1920));
        assert_eq!(sig.beat_ticks(480), Ok(480));
        assert_eq!(sig.to_string(), "4/4");
    }

    let sig_7_8 = TimeSignature::new(7, 8);
    assert!(sig_7_8.is_ok());
    if let Ok(sig) = sig_7_8 {
        assert_eq!(sig.bar_ticks(480), Ok(1680));
        assert_eq!(sig.beat_ticks(480), Ok(240));
    }

    assert!(matches!(
        TimeSignature::new(0, 4),
        Err(SceneTempoLaunchError::InvalidTimeSignature { .. })
    ));
    assert!(matches!(
        TimeSignature::new(4, 6),
        Err(SceneTempoLaunchError::InvalidTimeSignature { .. })
    ));
    assert!(matches!(
        TimeSignature::new(33, 4),
        Err(SceneTempoLaunchError::InvalidTimeSignature { .. })
    ));
}

#[test]
fn quantization_boundary_alignment() {
    let sig = TimeSignature::default();
    assert_eq!(
        LaunchQuantization::None.boundary_tick(123, sig, 480),
        Ok(123)
    );
    assert_eq!(
        LaunchQuantization::Sixteenth.boundary_tick(121, sig, 480),
        Ok(240)
    );
    assert_eq!(
        LaunchQuantization::Eighth.boundary_tick(240, sig, 480),
        Ok(240)
    );
    assert_eq!(
        LaunchQuantization::Quarter.boundary_tick(241, sig, 480),
        Ok(480)
    );
    assert_eq!(
        LaunchQuantization::Half.boundary_tick(500, sig, 480),
        Ok(960)
    );
    assert_eq!(
        LaunchQuantization::NextDownbeat.boundary_tick(500, sig, 480),
        Ok(1920)
    );
    assert_eq!(
        LaunchQuantization::Bar(2).boundary_tick(1921, sig, 480),
        Ok(3840)
    );
    assert!(matches!(
        LaunchQuantization::Bar(0).validate(),
        Err(SceneTempoLaunchError::InvalidQuantization(_))
    ));
}

#[test]
fn schedule_immediate_and_quantized_changes() {
    let validator_res = SceneTempoLaunchValidator::new(ValidationPolicy::default());
    assert!(validator_res.is_ok());
    let Ok(mut validator) = validator_res else {
        return;
    };

    let t0 = sample_transport(0);
    let immediate = sample_spec(
        "s1",
        Some(128.0),
        TimeSignature::new(3, 4).ok(),
        LaunchQuantization::None,
        ConflictSource::SceneLaunch,
        1,
    );
    let out1 = validator.validate_and_schedule(&immediate, &t0);
    assert!(out1.is_ok());
    if let Ok(outcome) = out1 {
        assert_eq!(outcome.status, LaunchDecisionStatus::ScheduledImmediate);
        assert!(outcome.effective.is_some());
        if let Some(eff) = outcome.effective {
            assert_eq!(eff.effective_tick, 0);
            assert_eq!(eff.effective_bar, 1);
            assert_eq!(eff.effective_beat, 1);
        }
    }

    let t_mid = sample_transport(600);
    let quantized = sample_spec(
        "s2",
        Some(132.0),
        None,
        LaunchQuantization::NextDownbeat,
        ConflictSource::SceneLaunch,
        2,
    );
    let out2 = validator.validate_and_schedule(&quantized, &t_mid);
    assert!(out2.is_ok());
    if let Ok(outcome) = out2 {
        assert_eq!(outcome.status, LaunchDecisionStatus::Scheduled);
        if let Some(eff) = outcome.effective {
            assert_eq!(eff.effective_tick, 1920);
            assert_eq!(eff.effective_bar, 2);
            assert_eq!(eff.effective_beat, 1);
        }
    }

    assert_eq!(validator.pending_count(), 2);
    let due = validator.pop_due(1000);
    assert_eq!(due.len(), 1);
    assert_eq!(due[0].scene_id, "s1");
    assert_eq!(validator.pending_count(), 1);
}

#[test]
fn conflict_higher_priority_wins_and_supersedes() {
    let validator_res = SceneTempoLaunchValidator::new(ValidationPolicy::default());
    assert!(validator_res.is_ok());
    let Ok(mut validator) = validator_res else {
        return;
    };

    let t = sample_transport(500);
    let low = sample_spec(
        "setlist-1",
        Some(110.0),
        None,
        LaunchQuantization::NextDownbeat,
        ConflictSource::SetlistCue,
        1,
    );
    assert!(validator.validate_and_schedule(&low, &t).is_ok());

    let high = sample_spec(
        "manual-1",
        Some(140.0),
        None,
        LaunchQuantization::NextDownbeat,
        ConflictSource::ManualOverride,
        2,
    );
    let out_high = validator.validate_and_schedule(&high, &t);
    assert!(out_high.is_ok());
    if let Ok(outcome) = out_high {
        assert_eq!(outcome.status, LaunchDecisionStatus::Scheduled);
        assert_eq!(outcome.superseded_scene_ids, vec!["setlist-1".to_string()]);
        if let Some(eff) = outcome.effective {
            assert_eq!(eff.scene_id, "manual-1");
            assert_eq!(eff.target_bpm, Some(140.0));
        }
    }

    let mid = sample_spec(
        "scene-1",
        Some(125.0),
        None,
        LaunchQuantization::NextDownbeat,
        ConflictSource::SceneLaunch,
        3,
    );
    let out_mid = validator.validate_and_schedule(&mid, &t);
    assert!(out_mid.is_ok());
    if let Ok(outcome) = out_mid {
        assert_eq!(outcome.status, LaunchDecisionStatus::Superseded);
        assert_eq!(outcome.superseded_scene_ids, vec!["scene-1".to_string()]);
        if let Some(eff) = outcome.effective {
            assert_eq!(eff.scene_id, "manual-1");
        }
    }
}

#[test]
fn conflict_merge_independent_fields() {
    let policy = ValidationPolicy {
        conflict_strategy: ConflictResolutionStrategy::MergeIndependentFields,
        ..ValidationPolicy::default()
    };
    let validator_res = SceneTempoLaunchValidator::new(policy);
    assert!(validator_res.is_ok());
    let Ok(mut validator) = validator_res else {
        return;
    };

    let t = sample_transport(1920);
    let tempo_only = sample_spec(
        "tempo-scene",
        Some(135.0),
        None,
        LaunchQuantization::NextDownbeat,
        ConflictSource::ArrangementMarker,
        1,
    );
    assert!(validator.validate_and_schedule(&tempo_only, &t).is_ok());

    let meter_only = sample_spec(
        "meter-scene",
        None,
        TimeSignature::new(6, 8).ok(),
        LaunchQuantization::NextDownbeat,
        ConflictSource::SceneLaunch,
        2,
    );
    let merged_res = validator.validate_and_schedule(&meter_only, &t);
    assert!(merged_res.is_ok());
    if let Ok(outcome) = merged_res {
        assert_eq!(outcome.status, LaunchDecisionStatus::Merged);
        assert!(!outcome.warnings.is_empty());
        if let Some(eff) = outcome.effective {
            assert_eq!(eff.scene_id, "meter-scene");
            assert_eq!(eff.target_bpm, Some(135.0));
            assert_eq!(eff.target_time_sig, TimeSignature::new(6, 8).ok());
        }
    }
}

#[test]
fn conflict_reject_and_latest_issue_modes() {
    let reject_policy = ValidationPolicy {
        conflict_strategy: ConflictResolutionStrategy::RejectOnConflict,
        ..ValidationPolicy::default()
    };
    let Ok(mut reject_v) = SceneTempoLaunchValidator::new(reject_policy) else {
        return;
    };
    let t = sample_transport(1920);
    let a = sample_spec(
        "a",
        Some(124.0),
        None,
        LaunchQuantization::NextDownbeat,
        ConflictSource::SceneLaunch,
        1,
    );
    let b = sample_spec(
        "b",
        Some(126.0),
        None,
        LaunchQuantization::NextDownbeat,
        ConflictSource::ManualOverride,
        2,
    );
    assert!(reject_v.validate_and_schedule(&a, &t).is_ok());
    assert!(matches!(
        reject_v.validate_and_schedule(&b, &t),
        Err(SceneTempoLaunchError::ConflictRejected { .. })
    ));

    let latest_policy = ValidationPolicy {
        conflict_strategy: ConflictResolutionStrategy::LatestIssueWins,
        ..ValidationPolicy::default()
    };
    let Ok(mut latest_v) = SceneTempoLaunchValidator::new(latest_policy) else {
        return;
    };
    let high_old = sample_spec(
        "high-old",
        Some(140.0),
        None,
        LaunchQuantization::NextDownbeat,
        ConflictSource::ManualOverride,
        1,
    );
    let low_new = sample_spec(
        "low-new",
        Some(118.0),
        None,
        LaunchQuantization::NextDownbeat,
        ConflictSource::SetlistCue,
        2,
    );
    assert!(latest_v.validate_and_schedule(&high_old, &t).is_ok());
    let out = latest_v.validate_and_schedule(&low_new, &t);
    assert!(out.is_ok());
    if let Ok(outcome) = out {
        assert_eq!(outcome.superseded_scene_ids, vec!["high-old".to_string()]);
        if let Some(eff) = outcome.effective {
            assert_eq!(eff.scene_id, "low-new");
        }
    }
}

#[test]
fn mid_bar_meter_change_and_external_sync_guards() {
    let Ok(mut validator) = SceneTempoLaunchValidator::new(ValidationPolicy::default()) else {
        return;
    };
    let t_mid = sample_transport(480);
    let bad_meter = sample_spec(
        "bad-meter",
        None,
        TimeSignature::new(5, 4).ok(),
        LaunchQuantization::Quarter,
        ConflictSource::SceneLaunch,
        1,
    );
    assert!(matches!(
        validator.validate_and_schedule(&bad_meter, &t_mid),
        Err(SceneTempoLaunchError::MidBarMeterChangeForbidden { .. })
    ));

    let mut allowed_meter = bad_meter;
    allowed_meter.allow_mid_bar_meter_change = true;
    let allowed_out = validator.validate_and_schedule(&allowed_meter, &t_mid);
    assert!(allowed_out.is_ok());
    if let Ok(outcome) = allowed_out {
        assert!(!outcome.warnings.is_empty());
    }

    let mut locked_t = sample_transport(0);
    locked_t.is_external_sync_locked = true;
    let blocked_tempo = sample_spec(
        "blocked",
        Some(130.0),
        None,
        LaunchQuantization::None,
        ConflictSource::SceneLaunch,
        2,
    );
    assert!(matches!(
        validator.validate_and_schedule(&blocked_tempo, &locked_t),
        Err(SceneTempoLaunchError::ExternalSyncLocked(_))
    ));

    let ext_tempo = sample_spec(
        "ext-ok",
        Some(130.0),
        None,
        LaunchQuantization::None,
        ConflictSource::MidiClockFollower,
        3,
    );
    assert!(
        validator
            .validate_and_schedule(&ext_tempo, &locked_t)
            .is_ok()
    );
}

#[test]
fn bpm_delta_and_capacity_and_error_messages_zh() {
    let policy = ValidationPolicy {
        min_bpm: 60.0,
        max_bpm: 200.0,
        max_bpm_step_delta: Some(15.0),
        max_pending_launches: 1,
        ..ValidationPolicy::default()
    };
    let Ok(mut validator) = SceneTempoLaunchValidator::new(policy) else {
        return;
    };
    let t = sample_transport(0);
    let too_fast = sample_spec(
        "jump",
        Some(150.0),
        None,
        LaunchQuantization::None,
        ConflictSource::SceneLaunch,
        1,
    );
    let err = validator.validate_and_schedule(&too_fast, &t);
    assert!(matches!(
        err,
        Err(SceneTempoLaunchError::BpmStepTooLarge { .. })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("速度跳变"));
    }

    let ok_1 = sample_spec(
        "ok-1",
        Some(128.0),
        None,
        LaunchQuantization::None,
        ConflictSource::SceneLaunch,
        2,
    );
    assert!(validator.validate_and_schedule(&ok_1, &t).is_ok());
    let ok_2 = sample_spec(
        "ok-2",
        Some(130.0),
        None,
        LaunchQuantization::NextDownbeat,
        ConflictSource::SceneLaunch,
        3,
    );
    let t2 = sample_transport(480);
    assert!(matches!(
        validator.validate_and_schedule(&ok_2, &t2),
        Err(SceneTempoLaunchError::QueueCapacityExceeded { limit: 1 })
    ));

    assert!(validator.cancel_scene("ok-1").is_ok());
    assert!(matches!(
        validator.cancel_scene("missing"),
        Err(SceneTempoLaunchError::SceneNotFound(_))
    ));
}

#[test]
fn noop_and_batch_resolution_and_curve_validation() {
    let Ok(validator) = SceneTempoLaunchValidator::new(ValidationPolicy::default()) else {
        return;
    };
    let t = sample_transport(480);
    let noop = sample_spec(
        "empty",
        None,
        None,
        LaunchQuantization::NextDownbeat,
        ConflictSource::SceneLaunch,
        1,
    );
    let noop_out = validator.evaluate_preview(&noop, &t);
    assert!(noop_out.is_ok());
    if let Ok(outcome) = noop_out {
        assert_eq!(outcome.status, LaunchDecisionStatus::NoOp);
    }

    let mut bad_curve = sample_spec(
        "bad-curve",
        Some(126.0),
        None,
        LaunchQuantization::NextDownbeat,
        ConflictSource::SceneLaunch,
        2,
    );
    bad_curve.curve = TempoChangeCurve::LinearRamp { duration_beats: 0 };
    assert!(matches!(
        validator.evaluate_preview(&bad_curve, &t),
        Err(SceneTempoLaunchError::InvalidCurve(_))
    ));

    let batch = vec![
        sample_spec(
            "b1",
            Some(115.0),
            None,
            LaunchQuantization::NextDownbeat,
            ConflictSource::SetlistCue,
            1,
        ),
        sample_spec(
            "b2",
            Some(132.0),
            TimeSignature::new(4, 4).ok(),
            LaunchQuantization::NextDownbeat,
            ConflictSource::SceneLaunch,
            2,
        ),
        sample_spec(
            "b3",
            Some(128.0),
            None,
            LaunchQuantization::Quarter,
            ConflictSource::ManualOverride,
            3,
        ),
    ];
    let resolved = validator.resolve_batch_at_boundaries(&batch, &t);
    assert!(resolved.is_ok());
    if let Ok(list) = resolved {
        assert_eq!(list.len(), 2);
        assert_eq!(
            list[0].effective.as_ref().map(|e| e.scene_id.as_str()),
            Some("b3")
        );
        assert_eq!(
            list[1].effective.as_ref().map(|e| e.scene_id.as_str()),
            Some("b2")
        );
        assert_eq!(list[1].superseded_scene_ids, vec!["b1".to_string()]);
    }
}
