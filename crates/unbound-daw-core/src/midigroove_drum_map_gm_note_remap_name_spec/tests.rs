use super::{
    DrumCategory, DrumMap, DrumMapEntry, DrumMapError, DrumMidiEvent, DrumRouteDecision,
    MuteReason, MuteRoutePolicy, default_drum_channel, gm_drum_name_en, gm_drum_name_zh,
    gm_drum_spec, gm_standard_range,
};

#[test]
fn gm_table_covers_all_47_standard_notes() {
    let (low, high) = gm_standard_range();
    assert_eq!(low, 35);
    assert_eq!(high, 81);
    assert_eq!(default_drum_channel(), 10);

    let mut count = 0usize;
    for note in low..=high {
        let spec = gm_drum_spec(note);
        assert!(spec.is_some());
        assert!(gm_drum_name_zh(note).is_some());
        assert!(gm_drum_name_en(note).is_some());
        count += 1;
    }
    assert_eq!(count, 47);
    assert!(gm_drum_spec(34).is_none());
    assert!(gm_drum_spec(82).is_none());
    assert_eq!(gm_drum_name_zh(36), Some("底鼓 1"));
    assert_eq!(gm_drum_name_en(38), Some("Acoustic Snare"));
    assert_eq!(DrumCategory::HiHat.label_zh(), "踩镲");
}

#[test]
fn standard_gm_map_initialization_and_completeness() -> Result<(), DrumMapError> {
    let map = DrumMap::standard_gm()?;
    assert_eq!(map.len(), 47);
    assert!(!map.is_empty());
    assert_eq!(map.default_channel(), 10);
    assert!(map.unmapped_gm_notes().is_empty());
    map.validate_all()?;

    let hihat_group = map.choke_group_members(1);
    assert_eq!(hihat_group, vec![42, 44, 46]);
    assert!(map.choke_group_members(0).is_empty());
    assert!(map.output_note_collisions().is_empty());
    Ok(())
}

#[test]
fn entry_validation_rejects_invalid_fields_in_chinese() {
    let mut bad_input = match DrumMapEntry::from_gm(36) {
        Ok(entry) => entry,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    bad_input.input_note = 128;
    let err = bad_input.validate().err();
    assert_eq!(err, Some(DrumMapError::InvalidInputNote { note: 128 }));
    if let Some(e) = err {
        assert!(e.to_string().contains("输入音高超出 MIDI 范围"));
    }

    let mut bad_channel = match DrumMapEntry::from_gm(38) {
        Ok(entry) => entry,
        Err(_) => return,
    };
    bad_channel.channel = 17;
    let err = bad_channel.validate().err();
    assert_eq!(err, Some(DrumMapError::InvalidChannel { channel: 17 }));
    if let Some(e) = err {
        assert!(e.to_string().contains("MIDI 通道超出有效范围"));
    }

    let mut bad_name = match DrumMapEntry::from_gm(38) {
        Ok(entry) => entry,
        Err(_) => return,
    };
    bad_name.name = String::from("   ");
    assert_eq!(
        bad_name.validate(),
        Err(DrumMapError::EmptyEntryName { input_note: 38 })
    );

    bad_name.name = String::from("a").repeat(65);
    assert_eq!(
        bad_name.validate(),
        Err(DrumMapError::EntryNameTooLong {
            input_note: 38,
            len: 65,
            max: 64
        })
    );

    bad_name.name = String::from("军鼓\n1");
    assert_eq!(
        bad_name.validate(),
        Err(DrumMapError::EntryNameControlChar { input_note: 38 })
    );

    let mut bad_vel_range = match DrumMapEntry::from_gm(38) {
        Ok(entry) => entry,
        Err(_) => return,
    };
    bad_vel_range.velocity_min = 100;
    bad_vel_range.velocity_max = 80;
    assert_eq!(
        bad_vel_range.validate(),
        Err(DrumMapError::InvalidVelocityRange { min: 100, max: 80 })
    );
}

#[test]
fn duplicate_insert_and_upsert_semantics() -> Result<(), DrumMapError> {
    let mut map = DrumMap::new(10)?;
    let kick = DrumMapEntry::from_gm(36)?;
    map.insert(kick.clone())?;
    assert_eq!(
        map.insert(kick.clone()),
        Err(DrumMapError::DuplicateInputNote { input_note: 36 })
    );

    let mut remapped = kick;
    remapped.output_note = 60;
    remapped.display_note = 48;
    let prev = map.upsert(remapped)?;
    assert!(prev.is_some());
    assert_eq!(map.get(36).map(|e| e.output_note), Some(60));
    assert_eq!(map.get(36).map(|e| e.display_note), Some(48));
    Ok(())
}

#[test]
fn reverse_lookup_and_output_collision_detection() -> Result<(), DrumMapError> {
    let mut map = DrumMap::standard_gm()?;
    map.set_output_note(40, 38)?;
    assert_eq!(map.reverse_lookup_inputs(38), vec![38, 40]);

    let collisions = map.output_note_collisions();
    assert_eq!(collisions.len(), 1);
    assert_eq!(collisions.get(&38), Some(&vec![38, 40]));

    let table = map.remap_input_note_table();
    assert_eq!(table.get(&40), Some(&38));
    assert_eq!(table.get(&36), Some(&36));
    Ok(())
}

#[test]
fn mute_solo_and_redirect_routing_policies() -> Result<(), DrumMapError> {
    let mut map = DrumMap::standard_gm()?;
    map.set_channel(38, 11)?;
    map.set_mute(36, true)?;

    let kick_event = DrumMidiEvent {
        input_note: 36,
        input_channel: 10,
        velocity: 100,
        tick: 0,
    };
    let snare_event = DrumMidiEvent {
        input_note: 38,
        input_channel: 10,
        velocity: 110,
        tick: 240,
    };

    assert_eq!(
        map.route_event(kick_event)?,
        DrumRouteDecision::Muted {
            input_note: 36,
            reason: MuteReason::EntryMuted,
        }
    );

    map.set_mute_policy(MuteRoutePolicy::RedirectToChannel(15))?;
    assert_eq!(
        map.route_event(kick_event)?,
        DrumRouteDecision::Emit {
            output_note: 36,
            output_channel: 15,
            velocity: 100,
            choke_group: 0,
            tick: 0,
        }
    );

    map.set_mute_policy(MuteRoutePolicy::Drop)?;
    map.set_solo(38, true)?;
    assert!(map.has_any_solo());
    assert_eq!(
        map.route_event(snare_event)?,
        DrumRouteDecision::Emit {
            output_note: 38,
            output_channel: 11,
            velocity: 110,
            choke_group: 0,
            tick: 240,
        }
    );
    let hat_event = DrumMidiEvent {
        input_note: 42,
        input_channel: 10,
        velocity: 90,
        tick: 480,
    };
    assert_eq!(
        map.route_event(hat_event)?,
        DrumRouteDecision::Muted {
            input_note: 42,
            reason: MuteReason::OtherEntrySoloed,
        }
    );

    let active = map.active_channels();
    assert_eq!(active.len(), 1);
    assert!(active.contains(&11));
    Ok(())
}

#[test]
fn strict_channel_lock_and_zero_velocity_mute() -> Result<(), DrumMapError> {
    let mut map = DrumMap::standard_gm()?;
    map.set_strict_channel_lock(true);

    let wrong_ch = DrumMidiEvent {
        input_note: 36,
        input_channel: 1,
        velocity: 100,
        tick: 0,
    };
    assert_eq!(
        map.route_event(wrong_ch)?,
        DrumRouteDecision::ChannelFiltered {
            input_note: 36,
            input_channel: 1,
            expected_channel: 10,
        }
    );

    let zero_vel = DrumMidiEvent {
        input_note: 36,
        input_channel: 10,
        velocity: 0,
        tick: 120,
    };
    assert_eq!(
        map.route_event(zero_vel)?,
        DrumRouteDecision::Muted {
            input_note: 36,
            reason: MuteReason::ZeroVelocity,
        }
    );
    Ok(())
}

#[test]
fn batch_routing_triggers_choke_group_and_counts() -> Result<(), DrumMapError> {
    let mut map = DrumMap::standard_gm()?;
    map.set_mute(36, true)?;
    map.set_strict_channel_lock(true);

    let events = [
        DrumMidiEvent {
            input_note: 46,
            input_channel: 10,
            velocity: 100,
            tick: 0,
        },
        DrumMidiEvent {
            input_note: 42,
            input_channel: 10,
            velocity: 90,
            tick: 480,
        },
        DrumMidiEvent {
            input_note: 36,
            input_channel: 10,
            velocity: 120,
            tick: 960,
        },
        DrumMidiEvent {
            input_note: 38,
            input_channel: 2,
            velocity: 100,
            tick: 1440,
        },
    ];

    let report = map.route_batch(&events)?;
    assert_eq!(report.emitted.len(), 2);
    assert_eq!(report.muted_count, 1);
    assert_eq!(report.filtered_count, 1);
    assert_eq!(report.choke_triggers.len(), 1);
    assert_eq!(report.choke_triggers[0].choke_group, 1);
    assert_eq!(report.choke_triggers[0].choked_note, 46);
    assert_eq!(report.choke_triggers[0].new_note, 42);
    assert!(report.used_channels.contains(&10));
    Ok(())
}

#[test]
fn transpose_output_all_is_atomic_on_overflow() -> Result<(), DrumMapError> {
    let mut map = DrumMap::standard_gm()?;
    let before = map.remap_input_note_table();
    let err = map.transpose_output_all(50);
    assert_eq!(
        err,
        Err(DrumMapError::OutputNoteOverflow {
            input_note: 78,
            base_output: 78,
            transpose: 50,
        })
    );
    assert_eq!(map.remap_input_note_table(), before);

    map.transpose_output_all(-12)?;
    assert_eq!(map.get(36).map(|e| e.output_note), Some(24));
    assert_eq!(map.get(81).map(|e| e.output_note), Some(69));
    Ok(())
}
