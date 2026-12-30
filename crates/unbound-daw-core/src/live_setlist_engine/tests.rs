use std::collections::BTreeMap;

use super::{
    LIVE_SETLIST_EXT_KEY, LIVE_SETLIST_SCHEMA_VERSION, LiveSetlistDocument, LiveSetlistEngine,
    LiveSetlistError, PreloadSlotState, SetlistSectionCue, SetlistSongEntry,
    SetlistTransitionEvent, SongTransitionMode,
};

fn sample_song(index: usize, mode: SongTransitionMode) -> SetlistSongEntry {
    SetlistSongEntry {
        song_id: format!("song_{index:02}"),
        title: format!("现场曲目 {index}"),
        bpm_millies: 120_000,
        time_sig_num: 4,
        time_sig_den: 4,
        key_signature: "C大调".to_owned(),
        transition_mode: mode,
        crossfade_ms: 250,
        preload_lead_ms: 4_000,
        target_latency_us: 2_000,
        cues: vec![
            SetlistSectionCue {
                cue_id: format!("cue_{index:02}_a"),
                label: "前奏".to_owned(),
                start_tick: 0,
                end_tick: 1_920,
                loop_enabled: false,
                jump_allowed: true,
            },
            SetlistSectionCue {
                cue_id: format!("cue_{index:02}_b"),
                label: "副歌".to_owned(),
                start_tick: 1_920,
                end_tick: 5_760,
                loop_enabled: true,
                jump_allowed: false,
            },
        ],
        notes: "舞台灯光同步".to_owned(),
    }
}

fn sample_doc(count: usize, mode: SongTransitionMode) -> LiveSetlistDocument {
    LiveSetlistDocument {
        schema_version: LIVE_SETLIST_SCHEMA_VERSION,
        setlist_id: "tour_taipei_2026".to_owned(),
        display_name: "巡演首站曲目表".to_owned(),
        show_locked: false,
        songs: (0..count).map(|idx| sample_song(idx, mode)).collect(),
        active_index: if count > 0 { Some(0) } else { None },
        armed_index: None,
        extra_metadata: BTreeMap::from([("venue".to_owned(), "主舞台".to_owned())]),
    }
}

#[test]
fn ext_key_matches_contract() {
    assert_eq!(LIVE_SETLIST_EXT_KEY, "live_setlist_engine_v1");
}

#[test]
fn new_sets_active_preload_slot() -> Result<(), LiveSetlistError> {
    let engine = LiveSetlistEngine::new(sample_doc(3, SongTransitionMode::BarQuantized))?;
    assert_eq!(engine.preload_state(0)?, PreloadSlotState::Active);
    assert_eq!(engine.preload_state(1)?, PreloadSlotState::Empty);
    assert_eq!(engine.active_index(), Some(0));
    Ok(())
}

#[test]
fn rejects_unsupported_schema_version() {
    let mut doc = sample_doc(1, SongTransitionMode::Immediate);
    doc.schema_version = 99;
    assert_eq!(
        LiveSetlistEngine::new(doc),
        Err(LiveSetlistError::UnsupportedSchemaVersion {
            found: 99,
            expected: 1
        })
    );
}

#[test]
fn rejects_duplicate_song_id() {
    let mut doc = sample_doc(2, SongTransitionMode::Immediate);
    doc.songs[1].song_id = doc.songs[0].song_id.clone();
    assert_eq!(
        LiveSetlistEngine::new(doc),
        Err(LiveSetlistError::DuplicateSongId {
            song_id: "song_00".to_owned()
        })
    );
}

#[test]
fn rejects_invalid_bpm_and_time_signature() {
    let mut doc = sample_doc(1, SongTransitionMode::Immediate);
    doc.songs[0].bpm_millies = 10_000;
    assert!(matches!(
        LiveSetlistEngine::new(doc),
        Err(LiveSetlistError::InvalidBpm { .. })
    ));

    let mut bad_sig = sample_doc(1, SongTransitionMode::Immediate);
    bad_sig.songs[0].time_sig_den = 3;
    assert!(matches!(
        LiveSetlistEngine::new(bad_sig),
        Err(LiveSetlistError::InvalidTimeSignature { .. })
    ));
}

#[test]
fn rejects_invalid_cue_range_and_duplicate_cue() {
    let mut doc = sample_doc(1, SongTransitionMode::Immediate);
    doc.songs[0].cues[0].end_tick = 0;
    assert!(matches!(
        LiveSetlistEngine::new(doc),
        Err(LiveSetlistError::InvalidCueRange { .. })
    ));

    let mut dup = sample_doc(1, SongTransitionMode::Immediate);
    dup.songs[0].cues[1].cue_id = dup.songs[0].cues[0].cue_id.clone();
    assert!(matches!(
        LiveSetlistEngine::new(dup),
        Err(LiveSetlistError::DuplicateCueId { .. })
    ));
}

#[test]
fn show_locked_blocks_reorder_add_and_remove() -> Result<(), LiveSetlistError> {
    let mut engine = LiveSetlistEngine::new(sample_doc(3, SongTransitionMode::Immediate))?;
    engine.set_show_locked(true);
    let snapshot = engine.document().clone();

    assert_eq!(engine.reorder_song(0, 2), Err(LiveSetlistError::ShowLocked));
    assert_eq!(engine.remove_song(1), Err(LiveSetlistError::ShowLocked));
    assert_eq!(
        engine.add_song(sample_song(9, SongTransitionMode::Immediate)),
        Err(LiveSetlistError::ShowLocked)
    );
    assert_eq!(engine.document(), &snapshot);
    Ok(())
}

#[test]
fn reorder_remaps_active_and_armed_indices() -> Result<(), LiveSetlistError> {
    let mut engine = LiveSetlistEngine::new(sample_doc(4, SongTransitionMode::BarQuantized))?;
    engine.arm_song(2)?;
    engine.reorder_song(0, 3)?;
    assert_eq!(engine.active_index(), Some(3));
    assert_eq!(engine.armed_index(), Some(1));
    assert_eq!(engine.document().songs[3].song_id, "song_00");
    assert_eq!(engine.document().songs[1].song_id, "song_02");
    Ok(())
}

#[test]
fn arm_next_stops_at_end_of_setlist() -> Result<(), LiveSetlistError> {
    let mut engine = LiveSetlistEngine::new(sample_doc(2, SongTransitionMode::Immediate))?;
    assert_eq!(engine.arm_next()?, Some(1));
    assert_eq!(
        engine.preload_state(1)?,
        PreloadSlotState::Preloading {
            progress_permille: 0
        }
    );
    let _ = engine.advance_tick(100, false, false);
    assert_eq!(engine.active_index(), Some(1));
    assert_eq!(engine.arm_next()?, None);
    Ok(())
}

#[test]
fn arm_song_out_of_bounds_errors() -> Result<(), LiveSetlistError> {
    let mut engine = LiveSetlistEngine::new(sample_doc(2, SongTransitionMode::Immediate))?;
    assert_eq!(
        engine.arm_song(5),
        Err(LiveSetlistError::IndexOutOfBounds { index: 5, len: 2 })
    );
    Ok(())
}

#[test]
fn immediate_mode_switches_on_any_tick() -> Result<(), LiveSetlistError> {
    let mut engine = LiveSetlistEngine::new(sample_doc(2, SongTransitionMode::Immediate))?;
    engine.arm_song(1)?;
    let event = engine.advance_tick(128, false, false);
    assert_eq!(
        event,
        SetlistTransitionEvent::Switched {
            from_index: Some(0),
            to_index: 1,
            song_id: "song_01".to_owned(),
            crossfade_ms: 250,
            at_tick: 128,
        }
    );
    assert_eq!(engine.preload_state(0)?, PreloadSlotState::Cooldown);
    assert_eq!(engine.preload_state(1)?, PreloadSlotState::Active);
    Ok(())
}

#[test]
fn bar_quantized_waits_for_bar_boundary() -> Result<(), LiveSetlistError> {
    let mut engine = LiveSetlistEngine::new(sample_doc(2, SongTransitionMode::BarQuantized))?;
    engine.arm_song(1)?;
    assert_eq!(
        engine.advance_tick(480, false, false),
        SetlistTransitionEvent::WaitingForBoundary {
            armed_index: 1,
            mode: SongTransitionMode::BarQuantized,
        }
    );
    assert!(matches!(
        engine.advance_tick(1_920, true, false),
        SetlistTransitionEvent::Switched {
            to_index: 1,
            at_tick: 1_920,
            ..
        }
    ));
    Ok(())
}

#[test]
fn end_of_section_switches_when_crossing_cue_end() -> Result<(), LiveSetlistError> {
    let mut engine = LiveSetlistEngine::new(sample_doc(2, SongTransitionMode::EndOfSection))?;
    engine.arm_song(1)?;
    assert!(matches!(
        engine.advance_tick(1_200, false, false),
        SetlistTransitionEvent::WaitingForBoundary { .. }
    ));
    assert!(matches!(
        engine.advance_tick(1_920, false, false),
        SetlistTransitionEvent::Switched { to_index: 1, .. }
    ));
    Ok(())
}

#[test]
fn end_of_song_ignores_bar_boundary() -> Result<(), LiveSetlistError> {
    let mut engine = LiveSetlistEngine::new(sample_doc(2, SongTransitionMode::EndOfSong))?;
    engine.arm_song(1)?;
    assert!(matches!(
        engine.advance_tick(1_920, true, false),
        SetlistTransitionEvent::WaitingForBoundary { .. }
    ));
    assert!(matches!(
        engine.advance_tick(5_760, false, true),
        SetlistTransitionEvent::Switched { to_index: 1, .. }
    ));
    Ok(())
}

#[test]
fn manual_arm_only_requires_explicit_trigger() -> Result<(), LiveSetlistError> {
    let mut engine = LiveSetlistEngine::new(sample_doc(2, SongTransitionMode::ManualArmOnly))?;
    engine.arm_song(1)?;
    assert!(matches!(
        engine.advance_tick(9_999, true, true),
        SetlistTransitionEvent::WaitingForBoundary {
            mode: SongTransitionMode::ManualArmOnly,
            ..
        }
    ));
    assert!(matches!(
        engine.trigger_manual_switch(10_000),
        SetlistTransitionEvent::Switched {
            to_index: 1,
            at_tick: 10_000,
            ..
        }
    ));
    Ok(())
}

#[test]
fn preload_progress_validation_and_transitions() -> Result<(), LiveSetlistError> {
    let mut engine = LiveSetlistEngine::new(sample_doc(2, SongTransitionMode::Immediate))?;
    engine.update_preload_state(
        1,
        PreloadSlotState::Preloading {
            progress_permille: 750,
        },
    )?;
    engine.update_preload_state(1, PreloadSlotState::Ready)?;
    assert_eq!(engine.preload_state(1)?, PreloadSlotState::Ready);
    assert_eq!(
        engine.update_preload_state(
            1,
            PreloadSlotState::Preloading {
                progress_permille: 1_001
            }
        ),
        Err(LiveSetlistError::InvalidPreloadProgress {
            progress_permille: 1_001
        })
    );
    Ok(())
}

#[test]
fn cue_lookup_and_jump_permission() -> Result<(), LiveSetlistError> {
    let mut engine = LiveSetlistEngine::new(sample_doc(2, SongTransitionMode::Immediate))?;
    let current = engine.current_cue_at_tick(2_000);
    assert_eq!(
        current.map(|(idx, cue)| (idx, cue.cue_id.as_str())),
        Some((1, "cue_00_b"))
    );
    assert_eq!(
        engine.jump_to_cue("cue_00_b"),
        Err(LiveSetlistError::CueJumpNotAllowed {
            cue_id: "cue_00_b".to_owned()
        })
    );
    let jumped = engine.jump_to_cue("cue_00_a")?;
    assert_eq!(jumped.start_tick, 0);
    Ok(())
}

#[test]
fn round_trip_50_songs_json_lossless() -> Result<(), LiveSetlistError> {
    let mut doc = sample_doc(50, SongTransitionMode::BarQuantized);
    doc.songs[3].title = "夜曲 \"特别版\" \\ 第一章\n现场".to_owned();
    doc.songs[7].notes = "制表符\t换行\r\n测试".to_owned();
    doc.armed_index = Some(12);
    doc.extra_metadata
        .insert("rig".to_owned(), "主备双机".to_owned());

    let engine = LiveSetlistEngine::new(doc.clone())?;
    let raw = engine.to_extra_field_json()?;
    let restored = LiveSetlistEngine::from_extra_field_json(&raw)?;
    assert_eq!(restored.document(), &doc);
    Ok(())
}

#[test]
fn json_rejects_bad_schema_and_oob_index_and_trailing_garbage() -> Result<(), LiveSetlistError> {
    let engine = LiveSetlistEngine::new(sample_doc(2, SongTransitionMode::Immediate))?;
    let raw = engine.to_extra_field_json()?;

    let bad_schema = raw.replace("\"schema_version\":1", "\"schema_version\":2");
    assert_eq!(
        LiveSetlistEngine::from_extra_field_json(&bad_schema),
        Err(LiveSetlistError::UnsupportedSchemaVersion {
            found: 2,
            expected: 1
        })
    );

    let bad_index = raw.replace("\"active_index\":0", "\"active_index\":99");
    assert_eq!(
        LiveSetlistEngine::from_extra_field_json(&bad_index),
        Err(LiveSetlistError::IndexOutOfBounds { index: 99, len: 2 })
    );

    let trailing = format!("{raw} {{}}");
    assert!(matches!(
        LiveSetlistEngine::from_extra_field_json(&trailing),
        Err(LiveSetlistError::JsonParse { .. })
    ));
    Ok(())
}

#[test]
fn song_ended_without_arm_reports_end_of_setlist() -> Result<(), LiveSetlistError> {
    let mut engine = LiveSetlistEngine::new(sample_doc(1, SongTransitionMode::EndOfSong))?;
    assert_eq!(
        engine.advance_tick(6_000, false, true),
        SetlistTransitionEvent::ReachedEndOfSetlist {
            last_index: 0,
            at_tick: 6_000
        }
    );
    Ok(())
}
