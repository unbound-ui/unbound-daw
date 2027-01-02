use super::*;

fn key_ok(root: u8, mode: KeyMode) -> MusicalKey {
    match MusicalKey::new(root, mode) {
        Ok(key) => key,
        Err(err) => fallback_default_key(err),
    }
}

fn fallback_default_key(err: AuditionError) -> MusicalKey {
    let _ = err;
    MusicalKey {
        root_pitch_class: 0,
        mode: KeyMode::Major,
    }
}

fn sample_context() -> ProjectTransportContext {
    ProjectTransportContext {
        project_bpm_centi: 12_000,
        project_key: key_ok(0, KeyMode::Major),
        beats_per_bar: 4,
        ticks_per_beat: 480,
        playhead_tick: 500,
        playing: true,
    }
}

fn sample_asset(
    id: &str,
    bpm: Option<u32>,
    key: Option<MusicalKey>,
    duration_ms: u64,
) -> AssetMetadata {
    AssetMetadata {
        asset_id: id.to_owned(),
        title: format!("素材-{}", id),
        category: "节奏循环".to_owned(),
        source_bpm_centi: bpm,
        source_key: key,
        duration_ms,
        loopable: true,
        sample_rate_hz: 48_000,
    }
}

#[test]
fn test_key_validation_and_label() {
    assert!(MusicalKey::new(12, KeyMode::Major).is_err());
    let a_minor = MusicalKey::new(9, KeyMode::Minor);
    assert!(a_minor.is_ok());
    if let Ok(key) = a_minor {
        assert_eq!(key.relative_major_root(), 0);
        assert_eq!(key.label_zh(), "A小调");
        assert_eq!(key.harmonic_shift_to(key_ok(0, KeyMode::Major)), 0);
    }
}

#[test]
fn test_smart_tempo_multiplier_and_quantize() -> Result<(), AuditionError> {
    let mut queue = AuditionQueue::new(AuditionPolicy::default(), sample_context())?;
    let plan = queue.enqueue(sample_asset("drum-60", Some(6_000), None, 4_000))?;
    assert_eq!(plan.tempo_multiplier, TempoMultiplier::Double);
    assert_eq!(plan.stretch_ratio_milli, 1_000);
    assert!(plan.tempo_matched);
    assert!(!plan.key_matched);
    assert_eq!(plan.effective_duration_ms, 4_000);
    assert_eq!(plan.launch_tick, 960);
    Ok(())
}

#[test]
fn test_half_time_multiplier_detection() -> Result<(), AuditionError> {
    let mut queue = AuditionQueue::new(AuditionPolicy::default(), sample_context())?;
    let plan = queue.enqueue(sample_asset("fast-240", Some(24_000), None, 2_000))?;
    assert_eq!(plan.tempo_multiplier, TempoMultiplier::Half);
    assert_eq!(plan.stretch_ratio_milli, 1_000);
    assert!(plan.tempo_matched);
    Ok(())
}

#[test]
fn test_exact_vs_relative_key_matching() -> Result<(), AuditionError> {
    let mut policy = AuditionPolicy::default();
    policy.key_mode = KeyMatchMode::ForceExactKey;
    policy.max_semitone_shift = 2;
    policy.allow_harmonic_fallback = true;

    let mut queue = AuditionQueue::new(policy, sample_context())?;
    let a_minor = key_ok(9, KeyMode::Minor);
    let plan = queue.enqueue(sample_asset("pad-am", Some(12_000), Some(a_minor), 8_000))?;
    assert_eq!(plan.semitone_shift, 0);
    assert!(plan.key_matched);
    assert_eq!(plan.warnings.len(), 1);
    Ok(())
}

#[test]
fn test_key_shift_exceeding_limit_keeps_original() -> Result<(), AuditionError> {
    let mut policy = AuditionPolicy::default();
    policy.key_mode = KeyMatchMode::RelativeCompatible;
    policy.max_semitone_shift = 2;

    let mut queue = AuditionQueue::new(policy, sample_context())?;
    let f_sharp = key_ok(6, KeyMode::Major);
    let plan = queue.enqueue(sample_asset("lead-fs", Some(12_000), Some(f_sharp), 3_000))?;
    assert_eq!(plan.semitone_shift, 0);
    assert!(!plan.key_matched);
    assert_eq!(plan.target_key, Some(f_sharp));
    assert_eq!(plan.warnings.len(), 1);
    Ok(())
}

#[test]
fn test_batch_enqueue_is_atomic_on_duplicate() -> Result<(), AuditionError> {
    let mut queue = AuditionQueue::new(AuditionPolicy::default(), sample_context())?;
    let res = queue.enqueue_batch(vec![
        sample_asset("a1", Some(12_000), None, 1_000),
        sample_asset("a1", Some(12_000), None, 1_000),
    ]);
    assert!(matches!(res, Err(AuditionError::DuplicateEntry { .. })));
    assert!(queue.is_empty());
    Ok(())
}

#[test]
fn test_pin_priority_and_lifecycle_transitions() -> Result<(), AuditionError> {
    let mut queue = AuditionQueue::new(AuditionPolicy::default(), sample_context())?;
    queue.enqueue(sample_asset("first", Some(12_000), None, 1_000))?;
    queue.enqueue(sample_asset("second", Some(12_000), None, 1_000))?;
    assert!(queue.toggle_pin("second")?);
    assert!(queue.is_pinned("second"));

    let scheduled = queue.schedule_next()?;
    assert_eq!(
        scheduled.as_ref().map(|p| p.asset_id.as_str()),
        Some("second")
    );

    let playing = queue.start_playing("second", 960)?;
    assert_eq!(playing.asset_id, "second");
    let next_id = queue.complete_current(1_920)?;
    assert_eq!(next_id.as_deref(), Some("first"));

    let invalid = queue.start_playing("second", 2_000);
    assert!(matches!(
        invalid,
        Err(AuditionError::InvalidStateTransition { .. })
    ));

    let cleared = queue.clear_finished();
    assert_eq!(cleared, 1);
    assert_eq!(queue.len(), 1);
    Ok(())
}

#[test]
fn test_context_update_recomputes_pending_plans() -> Result<(), AuditionError> {
    let mut queue = AuditionQueue::new(AuditionPolicy::default(), sample_context())?;
    queue.enqueue(sample_asset(
        "loop-1",
        Some(10_000),
        Some(key_ok(2, KeyMode::Major)),
        4_000,
    ))?;

    let mut next_ctx = sample_context();
    next_ctx.project_bpm_centi = 15_000;
    next_ctx.playhead_tick = 1_920;
    next_ctx.project_key = key_ok(4, KeyMode::Major);

    let updated = queue.update_context(next_ctx)?;
    assert_eq!(updated, 1);

    let entry = queue.get("loop-1");
    assert!(entry.is_some());
    if let Some(item) = entry {
        assert_eq!(item.plan.effective_bpm_centi, 15_000);
        assert_eq!(item.plan.tempo_multiplier, TempoMultiplier::Double);
        assert_eq!(item.plan.stretch_ratio_milli, 750);
        assert_eq!(item.plan.semitone_shift, 2);
        assert_eq!(item.plan.launch_tick, 1_920);
    }
    Ok(())
}

#[test]
fn test_error_messages_are_simplified_chinese() {
    let err = AuditionError::QueueFull { capacity: 4 };
    assert!(err.to_string().contains("试听队列已满"));
    let err2 = AuditionError::InvalidBpm {
        field: "工程速度",
        value_centi: 100,
    };
    assert!(err2.to_string().contains("超出允许范围"));
    let err3 = AuditionError::InvalidStateTransition {
        from: AuditionItemState::Completed,
        to: AuditionItemState::Playing,
    };
    assert!(err3.to_string().contains("非法试听状态转换"));
}

#[test]
fn test_policy_and_summary_metrics() -> Result<(), AuditionError> {
    let mut policy = AuditionPolicy::default();
    policy.max_queue_len = 2;
    policy.launch_quantize = LaunchQuantize::Bar;
    let mut queue = AuditionQueue::new(policy, sample_context())?;
    let p1 = queue.enqueue(sample_asset(
        "s1",
        Some(12_000),
        Some(key_ok(0, KeyMode::Major)),
        2_000,
    ))?;
    assert_eq!(p1.launch_tick, 1_920);
    queue.enqueue(sample_asset("s2", None, None, 2_000))?;
    let overflow = queue.enqueue(sample_asset("s3", Some(12_000), None, 2_000));
    assert!(matches!(
        overflow,
        Err(AuditionError::QueueFull { capacity: 2 })
    ));

    let summary = queue.summary();
    assert_eq!(summary.total, 2);
    assert_eq!(summary.queued, 2);
    assert_eq!(summary.tempo_matched_count, 1);
    assert_eq!(summary.key_matched_count, 1);
    assert_eq!(summary.next_asset_id.as_deref(), Some("s1"));
    Ok(())
}
