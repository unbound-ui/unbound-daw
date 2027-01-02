use super::{
    ChannelOverride, DropReason, DrumCategory, DrumMap, DrumMapEntry, DrumMapError, DrumNoteEvent,
    NoteNameStyle, OctaveConvention, RemapOutcome, UnmappedPolicy, format_note_name,
    parse_note_name,
};

#[test]
fn parse_and_format_note_names_round_trip() {
    assert_eq!(parse_note_name("C3", OctaveConvention::MiddleC3), Ok(60));
    assert_eq!(parse_note_name("C4", OctaveConvention::MiddleC4), Ok(60));
    assert_eq!(parse_note_name("c-2", OctaveConvention::MiddleC3), Ok(0));
    assert_eq!(parse_note_name("C-1", OctaveConvention::MiddleC4), Ok(0));
    assert_eq!(parse_note_name("G8", OctaveConvention::MiddleC3), Ok(127));
    assert_eq!(parse_note_name("F#1", OctaveConvention::MiddleC3), Ok(42));
    assert_eq!(parse_note_name("Gb1", OctaveConvention::MiddleC3), Ok(42));
    assert_eq!(
        format_note_name(60, NoteNameStyle::Sharp, OctaveConvention::MiddleC3),
        Ok("C3".to_owned())
    );
    assert_eq!(
        format_note_name(42, NoteNameStyle::Flat, OctaveConvention::MiddleC3),
        Ok("Gb1".to_owned())
    );
    assert!(parse_note_name("", OctaveConvention::MiddleC3).is_err());
    assert!(parse_note_name("H3", OctaveConvention::MiddleC3).is_err());
    assert!(parse_note_name("C9", OctaveConvention::MiddleC3).is_err());
    assert!(parse_note_name("C", OctaveConvention::MiddleC3).is_err());
}

#[test]
fn validate_boundaries_and_chinese_errors() {
    let err = DrumNoteEvent::new(128, 1, 100).err();
    assert_eq!(err, Some(DrumMapError::InvalidInputPitch(128)));
    if let Some(e) = err {
        assert!(e.to_string().contains("无效的输入音高"));
    }

    assert_eq!(
        DrumNoteEvent::new(36, 0, 100).err(),
        Some(DrumMapError::InvalidChannel(0))
    );
    assert_eq!(
        DrumNoteEvent::new(36, 17, 100).err(),
        Some(DrumMapError::InvalidChannel(17))
    );
    assert_eq!(
        DrumNoteEvent::new(36, 10, 128).err(),
        Some(DrumMapError::InvalidVelocity(128))
    );
    assert_eq!(
        DrumMap::new(
            "   ",
            Some(10),
            OctaveConvention::MiddleC3,
            UnmappedPolicy::PassThrough
        )
        .err(),
        Some(DrumMapError::EmptyMapName)
    );
    assert_eq!(
        DrumMapEntry::new(36, 200, "底鼓", "BD", DrumCategory::Kick).err(),
        Some(DrumMapError::InvalidOutputPitch(200))
    );
    assert_eq!(
        DrumMapEntry::new(36, 36, "  ", "BD", DrumCategory::Kick).err(),
        Some(DrumMapError::EmptyDrumName)
    );
}

#[test]
fn remap_pitch_channel_and_velocity() {
    let map = DrumMap::new(
        "测试映射",
        Some(10),
        OctaveConvention::MiddleC3,
        UnmappedPolicy::PassThrough,
    )
    .ok();
    assert!(map.is_some());
    let Some(mut map) = map else {
        return;
    };
    let entry = DrumMapEntry::new(36, 60, "定制底鼓", "KD", DrumCategory::Kick)
        .and_then(|e| e.with_channel_override(ChannelOverride::Fixed(11)))
        .and_then(|e| e.with_velocity_transform(12_000, 5))
        .ok();
    let Some(entry) = entry else {
        return;
    };
    assert_eq!(map.insert_unique(entry), Ok(()));

    let ev = DrumNoteEvent::new(36, 1, 100).ok();
    let Some(ev) = ev else {
        return;
    };
    let outcome = map.remap_note(ev).ok();
    assert_eq!(
        outcome,
        Some(RemapOutcome::Mapped {
            event: DrumNoteEvent {
                pitch: 60,
                channel: 11,
                velocity: 125,
            },
            drum_name: "定制底鼓".to_owned(),
            choke_group: None,
            category: DrumCategory::Kick,
        })
    );

    let note_off = DrumNoteEvent {
        pitch: 36,
        channel: 1,
        velocity: 0,
    };
    if let Ok(RemapOutcome::Mapped { event, .. }) = map.remap_note(note_off) {
        assert_eq!(event.velocity, 0);
        assert_eq!(event.channel, 11);
    } else {
        assert_eq!(0, 1);
    }
}

#[test]
fn unmapped_policies_and_mute_solo() {
    let map_res = DrumMap::new(
        "静音独奏测试",
        Some(10),
        OctaveConvention::MiddleC3,
        UnmappedPolicy::Drop,
    );
    let Ok(mut map) = map_res else {
        assert_eq!(0, 1);
        return;
    };
    let kick = DrumMapEntry::new(36, 36, "底鼓", "BD", DrumCategory::Kick)
        .map(|e| e.with_solo(true))
        .ok();
    let snare = DrumMapEntry::new(38, 38, "军鼓", "SD", DrumCategory::Snare)
        .map(|e| e.with_mute(true))
        .ok();
    let hat = DrumMapEntry::new(42, 42, "踩镲", "HH", DrumCategory::HiHat).ok();
    let (Some(kick), Some(snare), Some(hat)) = (kick, snare, hat) else {
        assert_eq!(0, 1);
        return;
    };
    assert_eq!(map.insert_unique(kick), Ok(()));
    assert_eq!(map.insert_unique(snare), Ok(()));
    assert_eq!(map.insert_unique(hat), Ok(()));

    assert_eq!(
        map.remap_note(DrumNoteEvent {
            pitch: 38,
            channel: 1,
            velocity: 90,
        }),
        Ok(RemapOutcome::Dropped {
            input_pitch: 38,
            reason: DropReason::Muted,
        })
    );
    assert_eq!(
        map.remap_note(DrumNoteEvent {
            pitch: 42,
            channel: 1,
            velocity: 90,
        }),
        Ok(RemapOutcome::Dropped {
            input_pitch: 42,
            reason: DropReason::NotSoloed,
        })
    );
    assert_eq!(
        map.remap_note(DrumNoteEvent {
            pitch: 55,
            channel: 1,
            velocity: 90,
        }),
        Ok(RemapOutcome::Dropped {
            input_pitch: 55,
            reason: DropReason::Unmapped,
        })
    );

    let batch = map.remap_batch(&[
        DrumNoteEvent {
            pitch: 36,
            channel: 1,
            velocity: 100,
        },
        DrumNoteEvent {
            pitch: 38,
            channel: 1,
            velocity: 100,
        },
        DrumNoteEvent {
            pitch: 42,
            channel: 1,
            velocity: 100,
        },
    ]);
    assert_eq!(
        batch,
        Ok(vec![DrumNoteEvent {
            pitch: 36,
            channel: 1,
            velocity: 100,
        }])
    );

    map.unmapped_policy = UnmappedPolicy::FallbackPitch {
        pitch: 60,
        channel_override: ChannelOverride::MapDefault,
    };
    if let Ok(RemapOutcome::Mapped { event, .. }) = map.remap_note(DrumNoteEvent {
        pitch: 55,
        channel: 2,
        velocity: 80,
    }) {
        assert_eq!(event.pitch, 60);
        assert_eq!(event.channel, 10);
        assert_eq!(event.velocity, 80);
    } else {
        assert_eq!(0, 1);
    }
}

#[test]
fn collisions_cycles_invert_and_compose() {
    let map_a = DrumMap::new(
        "A",
        Some(10),
        OctaveConvention::MiddleC3,
        UnmappedPolicy::PassThrough,
    );
    let map_b = DrumMap::new(
        "B",
        Some(12),
        OctaveConvention::MiddleC3,
        UnmappedPolicy::PassThrough,
    );
    let (Ok(mut map_a), Ok(mut map_b)) = (map_a, map_b) else {
        assert_eq!(0, 1);
        return;
    };
    let e1 = DrumMapEntry::new(36, 40, "鼓1", "D1", DrumCategory::Kick).ok();
    let e2 = DrumMapEntry::new(40, 36, "鼓2", "D2", DrumCategory::Snare).ok();
    let (Some(e1), Some(e2)) = (e1, e2) else {
        assert_eq!(0, 1);
        return;
    };
    assert_eq!(map_a.insert_unique(e1), Ok(()));
    assert_eq!(map_a.insert_unique(e2), Ok(()));
    assert_eq!(map_a.detect_remap_cycles().len(), 1);
    assert!(map_a.invert().is_ok());

    let c1 = DrumMapEntry::new(40, 50, "目标鼓", "TG", DrumCategory::Tom)
        .and_then(|e| e.with_channel_override(ChannelOverride::Fixed(12)))
        .ok();
    let Some(c1) = c1 else {
        assert_eq!(0, 1);
        return;
    };
    assert_eq!(map_b.insert_unique(c1), Ok(()));
    let composed = map_a.compose(&map_b).ok();
    let Some(composed) = composed else {
        assert_eq!(0, 1);
        return;
    };
    let mapped = composed.get_entry(36);
    assert_eq!(mapped.map(|e| e.output_pitch), Some(50));
    assert_eq!(
        mapped.map(|e| e.channel_override),
        Some(ChannelOverride::Fixed(12))
    );

    let dup = DrumMapEntry::new(38, 40, "冲突鼓", "CF", DrumCategory::Snare).ok();
    let Some(dup) = dup else {
        assert_eq!(0, 1);
        return;
    };
    assert_eq!(map_a.insert_unique(dup), Ok(()));
    assert_eq!(map_a.output_collisions().get(&40), Some(&vec![36, 38]));
    assert!(map_a.invert().is_err());
}

#[test]
fn gm_standard_lookup_and_summary() {
    let gm = DrumMap::gm_standard().ok();
    let Some(gm) = gm else {
        assert_eq!(0, 1);
        return;
    };
    assert_eq!(
        gm.resolve_name(36, NoteNameStyle::Sharp),
        Ok("低音底鼓".to_owned())
    );
    assert_eq!(
        gm.resolve_name(60, NoteNameStyle::Sharp),
        Ok("C3".to_owned())
    );
    assert_eq!(gm.find_by_name("踩镲").len(), 3);
    assert_eq!(gm.find_by_category(DrumCategory::Kick).len(), 2);
    let choke = gm.find_choke_group(1).ok();
    assert_eq!(choke.map(|v| v.len()), Some(3));
    let summary = gm.summary();
    assert_eq!(summary.total_entries, 24);
    assert_eq!(summary.collision_count, 0);
    assert_eq!(summary.cycle_count, 0);
    assert_eq!(summary.muted_count, 0);
    assert_eq!(summary.solo_count, 0);
}
