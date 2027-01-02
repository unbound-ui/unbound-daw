use super::{
    ChokeScope, DrumEventKind, DrumInputEvent, DrumMapConfig, DrumMapEntry, DrumMapError,
    DrumMapSpec, DrumVoiceScheduler, UnmappedKeyPolicy, VelocityCurve, VelocityScaleSpec,
};

#[test]
fn standard_gm_kit_contains_default_choke_groups() -> Result<(), String> {
    let spec = DrumMapSpec::standard_gm_kit().map_err(|e| e.to_string())?;
    let groups = spec.active_choke_groups();
    assert!(groups.contains(&1));
    assert!(groups.contains(&2));
    assert!(groups.contains(&3));
    let hihat_members = spec.choke_group_members(1);
    assert_eq!(hihat_members.len(), 3);
    assert!(hihat_members.contains(&42));
    assert!(hihat_members.contains(&44));
    assert!(hihat_members.contains(&46));
    assert_eq!(
        spec.remap_key(36).map_err(|e| e.to_string())?,
        Some((36, 9))
    );
    assert_eq!(spec.remap_key(127).map_err(|e| e.to_string())?, None);
    Ok(())
}

#[test]
fn velocity_scale_curves_and_clamping() -> Result<(), String> {
    let linear = VelocityScaleSpec::new(15_000, 10, 20, 120, VelocityCurve::Linear)
        .map_err(|e| e.to_string())?;
    assert_eq!(linear.apply(0).map_err(|e| e.to_string())?, 0);
    assert_eq!(linear.apply(5).map_err(|e| e.to_string())?, 20);
    assert_eq!(linear.apply(100).map_err(|e| e.to_string())?, 120);

    let soft = VelocityScaleSpec::new(10_000, 0, 1, 127, VelocityCurve::Soft)
        .map_err(|e| e.to_string())?;
    let hard = VelocityScaleSpec::new(10_000, 0, 1, 127, VelocityCurve::Hard)
        .map_err(|e| e.to_string())?;
    let soft_mid = soft.apply(64).map_err(|e| e.to_string())?;
    let hard_mid = hard.apply(64).map_err(|e| e.to_string())?;
    assert!(soft_mid > 64);
    assert!(hard_mid < 64);

    assert_eq!(
        soft.apply(128),
        Err(DrumMapError::InvalidVelocity { velocity: 128 })
    );
    Ok(())
}

#[test]
fn open_hihat_is_choked_by_closed_hihat() -> Result<(), String> {
    let spec = DrumMapSpec::standard_gm_kit().map_err(|e| e.to_string())?;
    let mut scheduler = DrumVoiceScheduler::new(spec);

    let open_events = scheduler
        .process_event(&DrumInputEvent::note_on(0, 46, 100, 9))
        .map_err(|e| e.to_string())?;
    assert_eq!(open_events.len(), 1);
    assert!(matches!(
        open_events[0].kind,
        DrumEventKind::NoteOn {
            key: 46,
            velocity: 100,
            channel: 9,
            choke_group: Some(1),
            source_key: 46,
        }
    ));

    let closed_events = scheduler
        .process_event(&DrumInputEvent::note_on(120, 42, 95, 9))
        .map_err(|e| e.to_string())?;
    assert_eq!(closed_events.len(), 2);
    assert_eq!(
        closed_events[0].kind,
        DrumEventKind::ChokeNoteOff {
            key: 46,
            channel: 9,
            choke_group: 1,
            triggered_by_key: 42,
            triggered_by_channel: 9,
        }
    );
    assert_eq!(
        closed_events[1].kind,
        DrumEventKind::NoteOn {
            key: 42,
            velocity: 95,
            channel: 9,
            choke_group: Some(1),
            source_key: 42,
        }
    );
    assert_eq!(scheduler.active_voices().len(), 1);
    assert!(scheduler.active_voices().contains_key(&(9, 42)));
    assert_eq!(scheduler.summary().choked_voices, 1);
    Ok(())
}

#[test]
fn choke_scope_per_channel_isolates_channels() -> Result<(), String> {
    let mut config = DrumMapConfig::default_gm_config();
    config.choke_scope = ChokeScope::PerChannel;
    let mut spec = DrumMapSpec::new(config).map_err(|e| e.to_string())?;

    spec.insert_entry(
        DrumMapEntry::new(
            46,
            46,
            "开镲通道A",
            Some(9),
            Some(1),
            VelocityScaleSpec::identity(),
        )
        .map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    spec.insert_entry(
        DrumMapEntry::new(
            42,
            42,
            "闭镲通道B",
            Some(10),
            Some(1),
            VelocityScaleSpec::identity(),
        )
        .map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;

    let mut scheduler = DrumVoiceScheduler::new(spec);
    let e1 = scheduler
        .process_event(&DrumInputEvent::note_on(0, 46, 90, 9))
        .map_err(|e| e.to_string())?;
    let e2 = scheduler
        .process_event(&DrumInputEvent::note_on(10, 42, 85, 9))
        .map_err(|e| e.to_string())?;
    assert_eq!(e1.len(), 1);
    assert_eq!(e2.len(), 1);
    assert_eq!(scheduler.active_voices().len(), 2);
    assert_eq!(scheduler.summary().choked_voices, 0);
    Ok(())
}

#[test]
fn key_remapping_channel_routing_and_velocity_scaling_work_together() -> Result<(), String> {
    let config = DrumMapConfig::default_gm_config();
    let mut spec = DrumMapSpec::new(config).map_err(|e| e.to_string())?;
    let scale = VelocityScaleSpec::new(5_000, 10, 15, 110, VelocityCurve::Linear)
        .map_err(|e| e.to_string())?;
    let entry =
        DrumMapEntry::new(60, 36, "自定义底鼓", Some(2), None, scale).map_err(|e| e.to_string())?;
    spec.insert_entry(entry).map_err(|e| e.to_string())?;

    let mut scheduler = DrumVoiceScheduler::new(spec);
    let events = scheduler
        .process_event(&DrumInputEvent::note_on(50, 60, 80, 0))
        .map_err(|e| e.to_string())?;
    assert_eq!(events.len(), 1);
    assert_eq!(
        events[0].kind,
        DrumEventKind::NoteOn {
            key: 36,
            velocity: 50,
            channel: 2,
            choke_group: None,
            source_key: 60,
        }
    );
    assert_eq!(scheduler.summary().channel_usage.get(&2), Some(&1));

    let off = scheduler
        .process_event(&DrumInputEvent::note_on(100, 60, 0, 0))
        .map_err(|e| e.to_string())?;
    assert_eq!(off.len(), 1);
    assert_eq!(
        off[0].kind,
        DrumEventKind::NoteOff {
            key: 36,
            channel: 2,
            source_key: Some(60),
        }
    );
    assert!(scheduler.active_voices().is_empty());
    Ok(())
}

#[test]
fn unmapped_key_policies_drop_passthrough_and_error() -> Result<(), String> {
    let mut drop_spec =
        DrumMapSpec::new(DrumMapConfig::default_gm_config()).map_err(|e| e.to_string())?;
    let mut pass_config = DrumMapConfig::default_gm_config();
    pass_config.unmapped_policy = UnmappedKeyPolicy::PassThrough;
    let pass_spec = DrumMapSpec::new(pass_config).map_err(|e| e.to_string())?;
    let mut err_config = DrumMapConfig::default_gm_config();
    err_config.unmapped_policy = UnmappedKeyPolicy::Error;
    let err_spec = DrumMapSpec::new(err_config).map_err(|e| e.to_string())?;

    let mut disabled = DrumMapEntry::new(
        38,
        38,
        "禁用军鼓",
        None,
        None,
        VelocityScaleSpec::identity(),
    )
    .map_err(|e| e.to_string())?;
    disabled.enabled = false;
    drop_spec
        .insert_entry(disabled)
        .map_err(|e| e.to_string())?;

    let mut drop_sched = DrumVoiceScheduler::new(drop_spec);
    let dropped = drop_sched
        .process_event(&DrumInputEvent::note_on(0, 38, 100, 9))
        .map_err(|e| e.to_string())?;
    assert!(dropped.is_empty());
    assert_eq!(drop_sched.summary().dropped_events, 1);

    let mut pass_sched = DrumVoiceScheduler::new(pass_spec);
    let passed = pass_sched
        .process_event(&DrumInputEvent::note_on(0, 55, 77, 1))
        .map_err(|e| e.to_string())?;
    assert_eq!(passed.len(), 1);
    assert_eq!(
        passed[0].kind,
        DrumEventKind::NoteOn {
            key: 55,
            velocity: 77,
            channel: 9,
            choke_group: None,
            source_key: 55,
        }
    );

    let mut err_sched = DrumVoiceScheduler::new(err_spec);
    let err = err_sched.process_event(&DrumInputEvent::note_on(0, 55, 77, 1));
    assert_eq!(err, Err(DrumMapError::UnmappedInputKey { input_key: 55 }));
    Ok(())
}

#[test]
fn voice_limit_retrigger_choke_group_now_and_reset() -> Result<(), String> {
    let mut config = DrumMapConfig::default_gm_config();
    config.max_active_voices = 2;
    let mut spec = DrumMapSpec::new(config).map_err(|e| e.to_string())?;
    spec.upsert_entry(
        DrumMapEntry::new(36, 36, "底鼓", None, None, VelocityScaleSpec::identity())
            .map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    spec.upsert_entry(
        DrumMapEntry::new(38, 38, "军鼓", None, None, VelocityScaleSpec::identity())
            .map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    spec.upsert_entry(
        DrumMapEntry::new(46, 46, "开镲", None, Some(1), VelocityScaleSpec::identity())
            .map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;

    let mut scheduler = DrumVoiceScheduler::new(spec);
    let batch = [
        DrumInputEvent::note_on(0, 36, 100, 9),
        DrumInputEvent::note_on(10, 38, 100, 9),
        DrumInputEvent::note_on(20, 46, 100, 9),
    ];
    let out = scheduler.process_batch(&batch).map_err(|e| e.to_string())?;
    assert_eq!(out.len(), 4);
    assert_eq!(
        out[2].kind,
        DrumEventKind::NoteOff {
            key: 36,
            channel: 9,
            source_key: Some(36),
        }
    );
    assert_eq!(scheduler.active_voices().len(), 2);
    assert_eq!(scheduler.summary().peak_active_voices, 2);

    let retrigger = scheduler
        .process_event(&DrumInputEvent::note_on(30, 38, 110, 9))
        .map_err(|e| e.to_string())?;
    assert_eq!(retrigger.len(), 2);

    let forced_choke = scheduler
        .choke_group_now(40, 1, Some(9))
        .map_err(|e| e.to_string())?;
    assert_eq!(forced_choke.len(), 1);
    assert!(matches!(
        forced_choke[0].kind,
        DrumEventKind::ChokeNoteOff {
            key: 46,
            channel: 9,
            choke_group: 1,
            ..
        }
    ));

    let all_off = scheduler.all_notes_off(50).map_err(|e| e.to_string())?;
    assert_eq!(all_off.len(), 1);
    assert!(scheduler.active_voices().is_empty());

    scheduler.reset();
    assert_eq!(scheduler.last_tick(), None);
    assert_eq!(scheduler.summary().input_events, 0);
    Ok(())
}

#[test]
fn validation_and_error_messages_are_chinese() -> Result<(), String> {
    let invalid_key = DrumMapEntry::new(
        128,
        36,
        "越界键位",
        None,
        None,
        VelocityScaleSpec::identity(),
    );
    assert!(invalid_key.is_err());
    if let Err(err) = invalid_key {
        assert!(err.to_string().contains("无效的 MIDI 键位"));
    }

    let empty_name = DrumMapEntry::new(36, 36, "   ", None, None, VelocityScaleSpec::identity());
    assert_eq!(
        empty_name,
        Err(DrumMapError::EmptyEntryName { input_key: 36 })
    );

    let bad_channel = DrumMapEntry::new(
        36,
        36,
        "底鼓",
        Some(16),
        None,
        VelocityScaleSpec::identity(),
    );
    assert_eq!(
        bad_channel,
        Err(DrumMapError::InvalidMidiChannel { channel: 16 })
    );

    let bad_group = DrumMapEntry::new(36, 36, "底鼓", None, Some(0), VelocityScaleSpec::identity());
    assert_eq!(
        bad_group,
        Err(DrumMapError::InvalidChokeGroup { group_id: 0 })
    );

    let bad_scale = VelocityScaleSpec::new(40_001, 0, 1, 127, VelocityCurve::Linear);
    assert_eq!(
        bad_scale,
        Err(DrumMapError::InvalidVelocityScale { scale_bps: 40_001 })
    );

    let bad_range = VelocityScaleSpec::new(10_000, 0, 80, 40, VelocityCurve::Linear);
    assert_eq!(
        bad_range,
        Err(DrumMapError::InvalidVelocityRange {
            min_velocity: 80,
            max_velocity: 40,
        })
    );

    let mut zero_cfg = DrumMapConfig::default_gm_config();
    zero_cfg.max_active_voices = 0;
    assert_eq!(DrumMapSpec::new(zero_cfg), Err(DrumMapError::ZeroMaxVoices));

    let mut spec = DrumMapSpec::standard_gm_kit().map_err(|e| e.to_string())?;
    let dup = DrumMapEntry::new(
        36,
        37,
        "重复底鼓",
        None,
        None,
        VelocityScaleSpec::identity(),
    )
    .map_err(|e| e.to_string())?;
    assert_eq!(
        spec.insert_entry(dup),
        Err(DrumMapError::DuplicateInputKey { input_key: 36 })
    );
    let _ = spec.remove_entry(36);
    assert!(spec.get_entry(36).is_none());

    let mut scheduler = DrumVoiceScheduler::new(spec);
    let _ = scheduler
        .process_event(&DrumInputEvent::note_on(100, 38, 90, 9))
        .map_err(|e| e.to_string())?;
    let backwards = scheduler.process_event(&DrumInputEvent::note_off(50, 38, 9));
    assert_eq!(
        backwards,
        Err(DrumMapError::InvalidTimestamp {
            current_tick: 50,
            previous_tick: 100,
        })
    );
    Ok(())
}
