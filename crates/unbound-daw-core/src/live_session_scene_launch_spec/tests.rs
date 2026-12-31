use super::*;

fn default_clock() -> TransportClock {
    match TransportClock::new(48_000, 480, 4, 4, 120.0) {
        Ok(clock) => clock,
        Err(_) => TransportClock {
            sample_rate: 48_000,
            ppq: 480,
            beats_per_bar: 4,
            beat_unit: 4,
            bpm: 120.0,
        },
    }
}

fn sample_scene(scene_id: u32, name: &str, track_id: u16, clip_id: u32) -> SceneSpec {
    SceneSpec {
        scene_id,
        name: name.to_string(),
        quantization: LaunchQuantization::Bar1,
        priority: LaunchPriority::Normal,
        slots: vec![SceneSlotSpec::new(
            track_id,
            SlotAction::TriggerClip { clip_id },
        )],
        tempo_override_bpm: None,
    }
}

#[test]
fn clock_validation_rejects_invalid_inputs() {
    assert!(matches!(
        TransportClock::new(48_000, 480, 4, 4, f64::NAN),
        Err(SceneLaunchError::InvalidTempo { .. })
    ));
    assert!(matches!(
        TransportClock::new(48_000, 480, 4, 4, 10.0),
        Err(SceneLaunchError::InvalidTempo { .. })
    ));
    assert!(matches!(
        TransportClock::new(48_000, 480, 4, 3, 120.0),
        Err(SceneLaunchError::InvalidTimeSignature { .. })
    ));
    assert!(matches!(
        TransportClock::new(1000, 480, 4, 4, 120.0),
        Err(SceneLaunchError::InvalidSampleRate { .. })
    ));
    assert!(matches!(
        TransportClock::new(48_000, 12, 4, 4, 120.0),
        Err(SceneLaunchError::InvalidPpq { .. })
    ));
}

#[test]
fn quantization_boundaries_match_bar_and_beat_grid() {
    assert_eq!(
        LaunchQuantization::None.next_boundary(123, 480, 4, 4),
        Ok(123)
    );
    assert_eq!(
        LaunchQuantization::QuarterNote.next_boundary(0, 480, 4, 4),
        Ok(0)
    );
    assert_eq!(
        LaunchQuantization::QuarterNote.next_boundary(1, 480, 4, 4),
        Ok(480)
    );
    assert_eq!(
        LaunchQuantization::Bar1.next_boundary(500, 480, 4, 4),
        Ok(1920)
    );
    assert_eq!(
        LaunchQuantization::Bar2.next_boundary(1921, 480, 4, 4),
        Ok(3840)
    );
    assert_eq!(
        LaunchQuantization::Bar1.next_boundary(100, 480, 6, 8),
        Ok(1440)
    );
}

#[test]
fn tick_frame_conversion_is_consistent_at_120_bpm() {
    let clock = default_clock();
    assert_eq!(clock.tick_to_frames(0), 0);
    assert_eq!(clock.tick_to_frames(480), 24_000);
    assert_eq!(clock.tick_to_frames(1920), 96_000);
    assert_eq!(clock.frames_to_tick(24_000), 480);
    assert_eq!(clock.frames_to_tick(96_000), 1920);
    assert_eq!(clock.bar_and_beat(2400), Ok((2, 2, 0)));
}

#[test]
fn register_and_unregister_scene_lifecycle() {
    let mut spec = match SessionSceneLaunchSpec::with_default_capacity(
        default_clock(),
        ConflictPolicy::LatestWins,
    ) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let s1 = sample_scene(1, "主歌", 1, 101);
    assert!(spec.register_scene(s1.clone()).is_ok());
    assert_eq!(spec.scene_count(), 1);
    assert_eq!(spec.scene(1), Some(&s1));
    assert!(matches!(
        spec.register_scene(s1),
        Err(SceneLaunchError::DuplicateSceneRegistration { scene_id: 1 })
    ));
    let removed = spec.unregister_scene(1);
    assert!(removed.is_ok());
    assert_eq!(spec.scene_count(), 0);
}

#[test]
fn latest_wins_replaces_same_boundary_request() {
    let mut spec = match SessionSceneLaunchSpec::with_default_capacity(
        default_clock(),
        ConflictPolicy::LatestWins,
    ) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(spec.register_scene(sample_scene(1, "前奏", 1, 10)).is_ok());
    assert!(spec.register_scene(sample_scene(2, "副歌", 1, 20)).is_ok());

    let d1 = spec.submit_launch(LaunchRequest {
        request_id: 1,
        scene_id: 1,
        requested_at_tick: 100,
        quantization_override: None,
        priority_override: None,
        origin: LaunchOrigin::Manual,
    });
    assert!(matches!(
        d1.as_ref().map(|d| d.outcome),
        Ok(ArbitrationOutcome::Scheduled)
    ));

    let d2 = spec.submit_launch(LaunchRequest {
        request_id: 2,
        scene_id: 2,
        requested_at_tick: 200,
        quantization_override: None,
        priority_override: None,
        origin: LaunchOrigin::MidiController,
    });
    assert!(matches!(
        d2.as_ref().map(|d| d.outcome),
        Ok(ArbitrationOutcome::ReplacedPrevious {
            replaced_request_id: 1
        })
    ));
    assert_eq!(spec.pending_launches().len(), 1);
    assert_eq!(spec.pending_launches()[0].scene_id, 2);
}

#[test]
fn highest_priority_keeps_critical_over_low() {
    let mut spec = match SessionSceneLaunchSpec::with_default_capacity(
        default_clock(),
        ConflictPolicy::HighestPriority,
    ) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(
        spec.register_scene(sample_scene(1, "主场景", 1, 10))
            .is_ok()
    );
    assert!(
        spec.register_scene(sample_scene(2, "备用场景", 1, 20))
            .is_ok()
    );

    assert!(
        spec.submit_launch(LaunchRequest {
            request_id: 10,
            scene_id: 1,
            requested_at_tick: 100,
            quantization_override: None,
            priority_override: Some(LaunchPriority::Critical),
            origin: LaunchOrigin::FailoverRecovery,
        })
        .is_ok()
    );

    let d2 = spec.submit_launch(LaunchRequest {
        request_id: 11,
        scene_id: 2,
        requested_at_tick: 150,
        quantization_override: None,
        priority_override: Some(LaunchPriority::Low),
        origin: LaunchOrigin::FollowAction,
    });
    assert!(matches!(
        d2.as_ref().map(|d| d.outcome),
        Ok(ArbitrationOutcome::RejectedByPolicy {
            winner_request_id: 10
        })
    ));
    assert_eq!(spec.pending_launches()[0].request_id, 10);
}

#[test]
fn first_locked_rejects_second_request() {
    let mut spec = match SessionSceneLaunchSpec::with_default_capacity(
        default_clock(),
        ConflictPolicy::FirstLocked,
    ) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(
        spec.register_scene(sample_scene(1, "第一场景", 1, 10))
            .is_ok()
    );
    assert!(
        spec.register_scene(sample_scene(2, "第二场景", 1, 20))
            .is_ok()
    );

    assert!(
        spec.submit_launch(LaunchRequest {
            request_id: 1,
            scene_id: 1,
            requested_at_tick: 100,
            quantization_override: None,
            priority_override: None,
            origin: LaunchOrigin::SetlistCue,
        })
        .is_ok()
    );
    let d2 = spec.submit_launch(LaunchRequest {
        request_id: 2,
        scene_id: 2,
        requested_at_tick: 100,
        quantization_override: None,
        priority_override: Some(LaunchPriority::Critical),
        origin: LaunchOrigin::Manual,
    });
    assert!(matches!(
        d2.as_ref().map(|d| d.outcome),
        Ok(ArbitrationOutcome::RejectedByPolicy {
            winner_request_id: 1
        })
    ));
}

#[test]
fn merge_complement_combines_distinct_tracks() {
    let mut spec = match SessionSceneLaunchSpec::with_default_capacity(
        default_clock(),
        ConflictPolicy::MergeComplement,
    ) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(spec.register_scene(sample_scene(1, "鼓组", 1, 101)).is_ok());
    assert!(spec.register_scene(sample_scene(2, "贝斯", 2, 202)).is_ok());

    assert!(
        spec.submit_launch(LaunchRequest {
            request_id: 1,
            scene_id: 1,
            requested_at_tick: 50,
            quantization_override: None,
            priority_override: None,
            origin: LaunchOrigin::Manual,
        })
        .is_ok()
    );
    let d2 = spec.submit_launch(LaunchRequest {
        request_id: 2,
        scene_id: 2,
        requested_at_tick: 60,
        quantization_override: None,
        priority_override: None,
        origin: LaunchOrigin::Manual,
    });
    assert!(matches!(
        d2.as_ref().map(|d| d.outcome),
        Ok(ArbitrationOutcome::MergedWith {
            partner_request_id: 1
        })
    ));
    let commands = &spec.pending_launches()[0].commands;
    assert_eq!(commands.len(), 2);
    assert_eq!(commands[0].track_id, 1);
    assert_eq!(commands[1].track_id, 2);
}

#[test]
fn advance_to_tick_executes_due_launches_and_updates_active_clips() {
    let mut spec = match SessionSceneLaunchSpec::with_default_capacity(
        default_clock(),
        ConflictPolicy::LatestWins,
    ) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let s1 = SceneSpec {
        scene_id: 1,
        name: "主歌".to_string(),
        quantization: LaunchQuantization::Bar1,
        priority: LaunchPriority::Normal,
        slots: vec![
            SceneSlotSpec::new(1, SlotAction::TriggerClip { clip_id: 10 }),
            SceneSlotSpec::new(2, SlotAction::TriggerClip { clip_id: 20 }),
        ],
        tempo_override_bpm: None,
    };
    let s2 = SceneSpec {
        scene_id: 2,
        name: "静音段".to_string(),
        quantization: LaunchQuantization::Bar1,
        priority: LaunchPriority::Normal,
        slots: vec![
            SceneSlotSpec::new(1, SlotAction::Continue),
            SceneSlotSpec::new(2, SlotAction::StopClip),
        ],
        tempo_override_bpm: None,
    };
    assert!(spec.register_scene(s1).is_ok());
    assert!(spec.register_scene(s2).is_ok());

    assert!(
        spec.submit_launch(LaunchRequest {
            request_id: 1,
            scene_id: 1,
            requested_at_tick: 10,
            quantization_override: None,
            priority_override: None,
            origin: LaunchOrigin::Manual,
        })
        .is_ok()
    );
    let due1 = spec.advance_to_tick(1920);
    assert_eq!(due1.as_ref().map(Vec::len), Ok(1));
    assert_eq!(spec.active_scene_id(), Some(1));
    assert_eq!(spec.active_clip_for_track(1), Some(10));
    assert_eq!(spec.active_clip_for_track(2), Some(20));

    assert!(
        spec.submit_launch(LaunchRequest {
            request_id: 2,
            scene_id: 2,
            requested_at_tick: 1920,
            quantization_override: None,
            priority_override: None,
            origin: LaunchOrigin::SetlistCue,
        })
        .is_ok()
    );
    let due2 = spec.advance_to_tick(1920);
    assert_eq!(due2.as_ref().map(Vec::len), Ok(1));
    assert_eq!(spec.active_scene_id(), Some(2));
    assert_eq!(spec.active_clip_for_track(1), Some(10));
    assert_eq!(spec.active_clip_for_track(2), None);
}

#[test]
fn locked_track_blocks_mutating_scene_launch() {
    let mut spec = match SessionSceneLaunchSpec::with_default_capacity(
        default_clock(),
        ConflictPolicy::LatestWins,
    ) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(spec.register_scene(sample_scene(1, "主歌", 5, 50)).is_ok());
    spec.set_track_locked(5, true);
    assert!(spec.is_track_locked(5));
    let res = spec.submit_launch(LaunchRequest {
        request_id: 1,
        scene_id: 1,
        requested_at_tick: 0,
        quantization_override: None,
        priority_override: None,
        origin: LaunchOrigin::Manual,
    });
    assert!(matches!(
        res,
        Err(SceneLaunchError::TrackLocked { track_id: 5 })
    ));
}

#[test]
fn cancel_request_removes_pending_entry() {
    let mut spec = match SessionSceneLaunchSpec::with_default_capacity(
        default_clock(),
        ConflictPolicy::LatestWins,
    ) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(spec.register_scene(sample_scene(1, "尾奏", 1, 99)).is_ok());
    assert!(
        spec.submit_launch(LaunchRequest {
            request_id: 7,
            scene_id: 1,
            requested_at_tick: 100,
            quantization_override: None,
            priority_override: None,
            origin: LaunchOrigin::Manual,
        })
        .is_ok()
    );
    let removed = spec.cancel_request(7);
    assert_eq!(removed.map(|item| item.request_id), Some(7));
    assert!(spec.pending_launches().is_empty());
}

#[test]
fn chinese_error_messages_and_diagnostic_summary() {
    let err = SceneLaunchError::TrackLocked { track_id: 3 };
    assert!(err.to_string().contains("轨道 3"));
    let spec = match SessionSceneLaunchSpec::with_default_capacity(
        default_clock(),
        ConflictPolicy::MergeComplement,
    ) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let summary = spec.diagnostic_summary_zh();
    assert!(summary.contains("互补合并"));
    assert!(summary.contains("待触发队列：0"));
}
