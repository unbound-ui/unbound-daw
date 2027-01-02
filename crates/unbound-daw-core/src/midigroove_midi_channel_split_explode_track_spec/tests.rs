use super::*;

fn ch(value: u8) -> Result<MidiChannel, SplitError> {
    MidiChannel::new(value)
}

fn note_on(
    tick: u64,
    channel: u8,
    seq: u32,
    pitch: u8,
    velocity: u8,
) -> Result<MidiEvent, SplitError> {
    Ok(MidiEvent {
        tick,
        channel: ch(channel)?,
        sequence: seq,
        kind: MidiEventKind::NoteOn { pitch, velocity },
    })
}

fn note_off(tick: u64, channel: u8, seq: u32, pitch: u8) -> Result<MidiEvent, SplitError> {
    Ok(MidiEvent {
        tick,
        channel: ch(channel)?,
        sequence: seq,
        kind: MidiEventKind::NoteOff { pitch, velocity: 0 },
    })
}

fn cc_event(
    tick: u64,
    channel: u8,
    seq: u32,
    controller: u8,
    value: u8,
) -> Result<MidiEvent, SplitError> {
    Ok(MidiEvent {
        tick,
        channel: ch(channel)?,
        sequence: seq,
        kind: MidiEventKind::ControlChange { controller, value },
    })
}

fn sys_cc(
    tick: u64,
    channel: u8,
    seq: u32,
    controller: u8,
    value: u8,
) -> Result<MidiEvent, SplitError> {
    Ok(MidiEvent {
        tick,
        channel: ch(channel)?,
        sequence: seq,
        kind: MidiEventKind::SystemCommonCc { controller, value },
    })
}

fn build_sample_clip() -> Result<MidiClip, SplitError> {
    Ok(MidiClip {
        clip_id: String::from("clip-001"),
        clip_name: String::from("主律动"),
        ppq: 480,
        length_ticks: 3840,
        events: vec![
            cc_event(0, 1, 0, 64, 127)?,
            cc_event(0, 1, 1, 1, 80)?,
            note_on(0, 1, 2, 60, 100)?,
            note_off(240, 1, 3, 60)?,
            note_on(0, 10, 4, 36, 118)?,
            note_off(120, 10, 5, 36)?,
            note_on(240, 10, 6, 38, 110)?,
            note_off(360, 10, 7, 38)?,
            note_on(480, 2, 8, 48, 92)?,
            note_off(960, 2, 9, 48)?,
        ],
    })
}

#[test]
fn channel_bounds_validation() -> Result<(), SplitError> {
    assert!(MidiChannel::new(0).is_err());
    assert!(MidiChannel::new(17).is_err());
    assert_eq!(MidiChannel::new(1)?.zero_based(), 0);
    assert_eq!(MidiChannel::new(16)?.zero_based(), 15);
    assert!(MidiChannel::new(10)?.is_drum_channel());
    assert!(!MidiChannel::new(9)?.is_drum_channel());
    assert_eq!(MidiChannel::all_channels().len(), 16);
    Ok(())
}

#[test]
fn split_by_channel_copy_common_cc_to_all_tracks() -> Result<(), SplitError> {
    let clip = build_sample_clip()?;
    let config = SplitConfig {
        mode: SplitMode::ByChannel,
        common_cc_policy: CommonCcPolicy::CopyToAllTracks,
        ..SplitConfig::default()
    };

    let plan = split_midi_clip(&clip, &config)?;
    assert_eq!(plan.tracks.len(), 3);
    assert_eq!(plan.stats.distinct_channels, 3);
    assert_eq!(plan.stats.replicated_common_cc_count, 3);
    assert_eq!(plan.stats.active_note_pairs_preserved, 4);
    assert_eq!(plan.stats.orphan_note_off_count, 0);
    assert!(plan.source_residual_events.is_empty());
    assert_eq!(verify_note_integrity(&clip, &plan)?, 4);

    assert_eq!(plan.tracks[0].target_key, SplitTargetKey::Channel(ch(1)?));
    assert_eq!(plan.tracks[0].common_cc_count, 1);
    assert_eq!(plan.tracks[0].channel_cc_count, 1);
    assert_eq!(plan.tracks[1].target_key, SplitTargetKey::Channel(ch(2)?));
    assert_eq!(plan.tracks[1].common_cc_count, 1);
    assert_eq!(plan.tracks[2].target_key, SplitTargetKey::Channel(ch(10)?));
    assert!(plan.tracks[2].track_name.contains("鼓组"));
    Ok(())
}

#[test]
fn split_by_channel_route_common_cc_to_dedicated_bus() -> Result<(), SplitError> {
    let clip = build_sample_clip()?;
    let config = SplitConfig {
        mode: SplitMode::ByChannel,
        common_cc_policy: CommonCcPolicy::RouteToDedicatedBus,
        ..SplitConfig::default()
    };

    let plan = split_midi_clip(&clip, &config)?;
    assert_eq!(plan.tracks.len(), 4);
    let bus_track = plan
        .tracks
        .iter()
        .find(|t| t.is_common_cc_bus)
        .ok_or(SplitError::EmptyResultNoTracks)?;
    assert_eq!(bus_track.target_key, SplitTargetKey::CommonControlBus);
    assert_eq!(bus_track.common_cc_count, 1);
    assert_eq!(bus_track.note_on_count, 0);
    assert!(bus_track.track_name.contains("公共控制总线"));
    Ok(())
}

#[test]
fn split_by_channel_keep_common_cc_on_source() -> Result<(), SplitError> {
    let clip = build_sample_clip()?;
    let config = SplitConfig {
        mode: SplitMode::ByChannel,
        common_cc_policy: CommonCcPolicy::KeepOnSourceTrack,
        ..SplitConfig::default()
    };

    let plan = split_midi_clip(&clip, &config)?;
    assert_eq!(plan.tracks.len(), 3);
    assert_eq!(plan.source_residual_events.len(), 1);
    assert_eq!(plan.stats.kept_on_source_cc_count, 1);
    for track in &plan.tracks {
        assert_eq!(track.common_cc_count, 0);
    }
    Ok(())
}

#[test]
fn split_by_channel_drop_common_cc() -> Result<(), SplitError> {
    let clip = build_sample_clip()?;
    let config = SplitConfig {
        mode: SplitMode::ByChannel,
        common_cc_policy: CommonCcPolicy::Drop,
        ..SplitConfig::default()
    };

    let plan = split_midi_clip(&clip, &config)?;
    assert_eq!(plan.stats.dropped_cc_count, 1);
    assert!(plan.source_residual_events.is_empty());
    for track in &plan.tracks {
        assert_eq!(track.common_cc_count, 0);
    }
    Ok(())
}

#[test]
fn split_by_channel_matching_channel_only_policy() -> Result<(), SplitError> {
    let mut clip = build_sample_clip()?;
    clip.events.push(sys_cc(120, 1, 10, 7, 100)?);
    let config = SplitConfig {
        mode: SplitMode::ByChannel,
        common_cc_policy: CommonCcPolicy::CopyToMatchingChannelOnly,
        ..SplitConfig::default()
    };

    let plan = split_midi_clip(&clip, &config)?;
    assert_eq!(plan.tracks.len(), 4);
    assert_eq!(plan.tracks[0].common_cc_count, 1);
    assert_eq!(plan.tracks[1].common_cc_count, 0);
    assert_eq!(plan.tracks[2].common_cc_count, 0);
    assert!(plan.tracks[3].is_common_cc_bus);
    assert_eq!(plan.tracks[3].common_cc_count, 1);
    Ok(())
}

#[test]
fn split_by_pitch_for_drum_explosion() -> Result<(), SplitError> {
    let clip = MidiClip {
        clip_id: String::from("drum-001"),
        clip_name: String::from("鼓组片段"),
        ppq: 480,
        length_ticks: 1920,
        events: vec![
            MidiEvent {
                tick: 0,
                channel: ch(10)?,
                sequence: 0,
                kind: MidiEventKind::ProgramChange { program: 0 },
            },
            cc_event(0, 10, 1, 64, 127)?,
            note_on(0, 10, 2, 36, 120)?,
            note_off(120, 10, 3, 36)?,
            note_on(240, 10, 4, 38, 108)?,
            note_off(360, 10, 5, 38)?,
            note_on(480, 10, 6, 42, 85)?,
            note_off(600, 10, 7, 42)?,
        ],
    };

    let config = SplitConfig {
        mode: SplitMode::ByPitch,
        common_cc_policy: CommonCcPolicy::CopyToAllTracks,
        ..SplitConfig::default()
    };

    let plan = split_midi_clip(&clip, &config)?;
    assert_eq!(plan.tracks.len(), 3);
    assert_eq!(plan.tracks[0].target_key, SplitTargetKey::Pitch(36));
    assert_eq!(plan.tracks[1].target_key, SplitTargetKey::Pitch(38));
    assert_eq!(plan.tracks[2].target_key, SplitTargetKey::Pitch(42));
    assert_eq!(verify_note_integrity(&clip, &plan)?, 3);
    for track in &plan.tracks {
        assert_eq!(track.common_cc_count, 1);
        assert_eq!(track.note_on_count, 1);
        assert_eq!(track.note_off_count, 1);
    }
    Ok(())
}

#[test]
fn split_by_channel_then_pitch_and_filters() -> Result<(), SplitError> {
    let clip = build_sample_clip()?;
    let mut selected = BTreeSet::new();
    selected.insert(ch(10)?);
    let config = SplitConfig {
        mode: SplitMode::ByChannelThenPitch,
        common_cc_policy: CommonCcPolicy::KeepOnSourceTrack,
        selected_channels: Some(selected),
        pitch_filter_range: Some((36, 38)),
        ..SplitConfig::default()
    };

    let plan = split_midi_clip(&clip, &config)?;
    assert_eq!(plan.tracks.len(), 2);
    assert_eq!(
        plan.tracks[0].target_key,
        SplitTargetKey::ChannelPitch {
            channel: ch(10)?,
            pitch: 36
        }
    );
    assert_eq!(
        plan.tracks[1].target_key,
        SplitTargetKey::ChannelPitch {
            channel: ch(10)?,
            pitch: 38
        }
    );
    assert!(plan.stats.filtered_out_event_count > 0);
    Ok(())
}

#[test]
fn deduplicate_replicated_common_cc() -> Result<(), SplitError> {
    let clip = MidiClip {
        clip_id: String::from("dedup-001"),
        clip_name: String::from("去重测试"),
        ppq: 480,
        length_ticks: 960,
        events: vec![
            cc_event(0, 1, 0, 64, 127)?,
            cc_event(0, 1, 1, 64, 127)?,
            note_on(0, 1, 2, 60, 100)?,
            note_off(240, 1, 3, 60)?,
        ],
    };

    let config = SplitConfig {
        mode: SplitMode::ByChannel,
        common_cc_policy: CommonCcPolicy::CopyToAllTracks,
        deduplicate_replicated_cc: true,
        ..SplitConfig::default()
    };

    let plan = split_midi_clip(&clip, &config)?;
    assert_eq!(plan.tracks.len(), 1);
    assert_eq!(plan.tracks[0].common_cc_count, 1);
    assert_eq!(plan.stats.deduplicated_cc_count, 1);
    Ok(())
}

#[test]
fn include_empty_tracks_all_sixteen_channels() -> Result<(), SplitError> {
    let clip = MidiClip {
        clip_id: String::from("empty-ch-001"),
        clip_name: String::from("全通道"),
        ppq: 480,
        length_ticks: 960,
        events: vec![note_on(0, 3, 0, 64, 90)?, note_off(240, 3, 1, 64)?],
    };
    let config = SplitConfig {
        mode: SplitMode::ByChannel,
        include_empty_tracks: true,
        ..SplitConfig::default()
    };

    let plan = split_midi_clip(&clip, &config)?;
    assert_eq!(plan.tracks.len(), 16);
    assert_eq!(plan.tracks[2].note_on_count, 1);
    assert_eq!(plan.tracks[0].note_on_count, 0);
    Ok(())
}

#[test]
fn invalid_inputs_and_chinese_errors() -> Result<(), SplitError> {
    let clip = build_sample_clip()?;
    let bad_limit = SplitConfig {
        max_output_tracks: 2,
        ..SplitConfig::default()
    };
    let err = split_midi_clip(&clip, &bad_limit);
    assert!(matches!(
        err,
        Err(SplitError::MaxTracksExceeded {
            actual: 3,
            limit: 2
        })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("超过上限"));
    }

    let bad_range = SplitConfig {
        pitch_filter_range: Some((80, 40)),
        ..SplitConfig::default()
    };
    assert!(matches!(
        split_midi_clip(&clip, &bad_range),
        Err(SplitError::InvalidPitchRange { min: 80, max: 40 })
    ));

    let bad_clip = MidiClip {
        clip_id: String::from("   "),
        clip_name: String::from("空ID"),
        ppq: 480,
        length_ticks: 960,
        events: Vec::new(),
    };
    assert!(matches!(
        split_midi_clip(&bad_clip, &SplitConfig::default()),
        Err(SplitError::EmptyClipId)
    ));

    let invalid_tick_clip = MidiClip {
        clip_id: String::from("tick-err"),
        clip_name: String::from("越界"),
        ppq: 480,
        length_ticks: 100,
        events: vec![note_on(120, 1, 0, 60, 100)?],
    };
    assert!(matches!(
        split_midi_clip(&invalid_tick_clip, &SplitConfig::default()),
        Err(SplitError::EventTickOutOfBounds {
            tick: 120,
            length_ticks: 100
        })
    ));

    assert_eq!(format_pitch_name(60)?, "C4");
    assert_eq!(format_pitch_name(0)?, "C-1");
    assert_eq!(format_pitch_name(127)?, "G9");
    assert!(format_pitch_name(128).is_err());
    Ok(())
}

#[test]
fn merge_split_plan_events_is_deterministic() -> Result<(), SplitError> {
    let clip = build_sample_clip()?;
    let config = SplitConfig {
        mode: SplitMode::ByChannel,
        common_cc_policy: CommonCcPolicy::KeepOnSourceTrack,
        ..SplitConfig::default()
    };
    let plan = split_midi_clip(&clip, &config)?;
    let merged = merge_split_plan_events(&plan);
    assert_eq!(merged.len(), clip.events.len());
    for pair in merged.windows(2) {
        assert!(pair[0].tick <= pair[1].tick);
    }
    Ok(())
}
