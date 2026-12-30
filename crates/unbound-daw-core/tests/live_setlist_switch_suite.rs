use std::collections::BTreeMap;

#[allow(dead_code)]
#[path = "../src/live_setlist_engine/mod.rs"]
mod live_setlist_engine;

use live_setlist_engine::model::{MAX_BPM_MILLIES, MIN_BPM_MILLIES};
use live_setlist_engine::{
    LIVE_SETLIST_EXT_KEY, LIVE_SETLIST_SCHEMA_VERSION, LiveSetlistDocument, LiveSetlistEngine,
    LiveSetlistError, PreloadSlotState, SetlistSectionCue, SetlistSongEntry,
    SetlistTransitionEvent, SongTransitionMode, decode_document, encode_document,
};

fn build_song(index: usize, mode: SongTransitionMode, crossfade_ms: u32) -> SetlistSongEntry {
    SetlistSongEntry {
        song_id: format!("song_{index:03}"),
        title: format!("巡演曲目 {index:03}"),
        bpm_millies: MIN_BPM_MILLIES + ((index as u32 % 10) * 15_000),
        time_sig_num: 4,
        time_sig_den: 4,
        key_signature: "C大调".to_owned(),
        transition_mode: mode,
        crossfade_ms,
        preload_lead_ms: 4_000,
        target_latency_us: 2_000,
        cues: vec![
            SetlistSectionCue {
                cue_id: format!("cue_{index:03}_intro"),
                label: "前奏".to_owned(),
                start_tick: 0,
                end_tick: 1_920,
                loop_enabled: false,
                jump_allowed: true,
            },
            SetlistSectionCue {
                cue_id: format!("cue_{index:03}_verse"),
                label: "主歌".to_owned(),
                start_tick: 1_920,
                end_tick: 3_840,
                loop_enabled: true,
                jump_allowed: true,
            },
            SetlistSectionCue {
                cue_id: format!("cue_{index:03}_chorus"),
                label: "副歌".to_owned(),
                start_tick: 3_840,
                end_tick: 7_680,
                loop_enabled: false,
                jump_allowed: false,
            },
        ],
        notes: format!("舞台提示 {index:03}"),
    }
}

fn build_document(
    songs: Vec<SetlistSongEntry>,
    active_index: Option<usize>,
    armed_index: Option<usize>,
    show_locked: bool,
) -> LiveSetlistDocument {
    LiveSetlistDocument {
        schema_version: LIVE_SETLIST_SCHEMA_VERSION,
        setlist_id: "liveperf_stress_setlist".to_owned(),
        display_name: "大型巡演无缝切换压测曲目表".to_owned(),
        show_locked,
        songs,
        active_index,
        armed_index,
        extra_metadata: BTreeMap::from([
            ("stage".to_owned(), "主舞台".to_owned()),
            ("rig".to_owned(), "双机热备".to_owned()),
        ]),
    }
}

fn all_modes() -> [SongTransitionMode; 5] {
    [
        SongTransitionMode::Immediate,
        SongTransitionMode::BarQuantized,
        SongTransitionMode::EndOfSection,
        SongTransitionMode::EndOfSong,
        SongTransitionMode::ManualArmOnly,
    ]
}

fn assert_contains_cjk(text: &str) {
    assert!(!text.trim().is_empty());
    assert!(
        text.chars()
            .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
    );
}

#[test]
fn stress_200_song_mixed_mode_sequential_seamless_switching() -> Result<(), LiveSetlistError> {
    let modes = all_modes();
    let count = 200;
    let songs = (0..count)
        .map(|idx| build_song(idx, modes[idx % modes.len()], 100 + (idx as u32 % 5) * 50))
        .collect();
    let mut engine = LiveSetlistEngine::new(build_document(songs, Some(0), None, false))?;
    assert_eq!(engine.song_count(), count);
    assert_eq!(engine.preload_state(0)?, PreloadSlotState::Active);

    let mut tick: u64 = 0;
    for current in 0..(count - 1) {
        let next = current + 1;
        let mode = modes[current % modes.len()];
        assert_eq!(engine.active_index(), Some(current));
        assert_eq!(engine.arm_next()?, Some(next));
        assert_eq!(
            engine.preload_state(next)?,
            PreloadSlotState::Preloading {
                progress_permille: 0
            }
        );
        engine.update_preload_state(
            next,
            PreloadSlotState::Preloading {
                progress_permille: 500,
            },
        )?;
        engine.update_preload_state(next, PreloadSlotState::Ready)?;
        assert_eq!(engine.preload_state(next)?, PreloadSlotState::Ready);

        let expected_crossfade = 100 + (next as u32 % 5) * 50;
        let expected_song_id = format!("song_{next:03}");
        let event = match mode {
            SongTransitionMode::Immediate => {
                tick += 120;
                engine.advance_tick(tick, false, false)
            }
            SongTransitionMode::BarQuantized => {
                tick += 240;
                let waiting = engine.advance_tick(tick, false, false);
                assert_eq!(
                    waiting,
                    SetlistTransitionEvent::WaitingForBoundary {
                        armed_index: next,
                        mode,
                    }
                );
                tick += 240;
                engine.advance_tick(tick, true, false)
            }
            SongTransitionMode::EndOfSection => {
                tick = 1_500;
                let waiting = engine.advance_tick(tick, true, false);
                assert_eq!(
                    waiting,
                    SetlistTransitionEvent::WaitingForBoundary {
                        armed_index: next,
                        mode,
                    }
                );
                tick = 1_920;
                engine.advance_tick(tick, false, false)
            }
            SongTransitionMode::EndOfSong => {
                tick = 3_840;
                let waiting = engine.advance_tick(tick, true, false);
                assert_eq!(
                    waiting,
                    SetlistTransitionEvent::WaitingForBoundary {
                        armed_index: next,
                        mode,
                    }
                );
                tick = 7_680;
                engine.advance_tick(tick, false, true)
            }
            SongTransitionMode::ManualArmOnly => {
                tick = 8_000;
                let waiting = engine.advance_tick(tick, true, true);
                assert_eq!(
                    waiting,
                    SetlistTransitionEvent::WaitingForBoundary {
                        armed_index: next,
                        mode,
                    }
                );
                tick = 8_120;
                engine.trigger_manual_switch(tick)
            }
        };

        assert_eq!(
            event,
            SetlistTransitionEvent::Switched {
                from_index: Some(current),
                to_index: next,
                song_id: expected_song_id,
                crossfade_ms: expected_crossfade,
                at_tick: tick,
            }
        );
        assert_eq!(engine.preload_state(current)?, PreloadSlotState::Cooldown);
        assert_eq!(engine.preload_state(next)?, PreloadSlotState::Active);
        assert_eq!(engine.armed_index(), None);
        if mode != SongTransitionMode::Immediate && mode != SongTransitionMode::BarQuantized {
            tick = 0;
            let _ = engine.jump_to_cue(&format!("cue_{next:03}_intro"))?;
        }
    }

    assert_eq!(engine.active_index(), Some(count - 1));
    assert_eq!(engine.arm_next()?, None);
    assert_eq!(
        engine.advance_tick(tick + 1_000, true, true),
        SetlistTransitionEvent::ReachedEndOfSetlist {
            last_index: count - 1,
            at_tick: tick + 1_000,
        }
    );
    Ok(())
}

#[test]
fn stress_1000_rapid_switches_and_rearm_consistency() -> Result<(), LiveSetlistError> {
    let songs = (0..50)
        .map(|idx| build_song(idx, SongTransitionMode::Immediate, 80))
        .collect();
    let mut engine = LiveSetlistEngine::new(build_document(songs, None, None, false))?;
    assert_eq!(
        engine.trigger_manual_switch(0),
        SetlistTransitionEvent::None
    );
    assert_eq!(engine.arm_next()?, Some(0));

    let first = engine.advance_tick(10, false, false);
    assert_eq!(
        first,
        SetlistTransitionEvent::Switched {
            from_index: None,
            to_index: 0,
            song_id: "song_000".to_owned(),
            crossfade_ms: 80,
            at_tick: 10,
        }
    );

    for step in 1..=1_000usize {
        let decoy = (step + 7) % 50;
        let target = step % 50;
        engine.arm_song(decoy)?;
        engine.clear_arm();
        assert_eq!(engine.armed_index(), None);
        assert_eq!(
            engine.advance_tick(10 + step as u64, true, false),
            SetlistTransitionEvent::None
        );

        engine.arm_song(decoy)?;
        engine.arm_song(target)?;
        let prev = engine.active_index();
        let event = engine.advance_tick(20 + step as u64, false, false);
        assert_eq!(
            event,
            SetlistTransitionEvent::Switched {
                from_index: prev,
                to_index: target,
                song_id: format!("song_{target:03}"),
                crossfade_ms: 80,
                at_tick: 20 + step as u64,
            }
        );
        assert_eq!(engine.preload_state(target)?, PreloadSlotState::Active);
        if let Some(prev_idx) = prev
            && prev_idx != target
        {
            assert_eq!(engine.preload_state(prev_idx)?, PreloadSlotState::Cooldown);
        }
    }

    assert_eq!(engine.active_index(), Some(1_000 % 50));
    let first_json = engine.to_extra_field_json()?;
    let second_json = engine.to_extra_field_json()?;
    assert_eq!(first_json, second_json);
    Ok(())
}

#[test]
fn transition_mode_round_trip_and_boundary_overrides() -> Result<(), LiveSetlistError> {
    for mode in all_modes() {
        assert_eq!(SongTransitionMode::parse(mode.as_str()), Some(mode));
        assert_contains_cjk(mode.display_name());
    }
    assert_eq!(SongTransitionMode::parse("invalid_mode"), None);
    assert_eq!(SongTransitionMode::parse(""), None);

    let bar_song = build_song(0, SongTransitionMode::BarQuantized, 120);
    let sec_song = build_song(1, SongTransitionMode::EndOfSection, 120);
    let end_song = build_song(2, SongTransitionMode::EndOfSong, 120);
    let mut engine = LiveSetlistEngine::new(build_document(
        vec![bar_song, sec_song, end_song],
        Some(0),
        None,
        false,
    ))?;

    engine.arm_song(1)?;
    assert!(matches!(
        engine.advance_tick(100, false, true),
        SetlistTransitionEvent::Switched { to_index: 1, .. }
    ));

    engine.arm_song(2)?;
    assert!(matches!(
        engine.advance_tick(200, false, true),
        SetlistTransitionEvent::Switched { to_index: 2, .. }
    ));

    engine.arm_song(0)?;
    assert!(matches!(
        engine.advance_tick(300, true, false),
        SetlistTransitionEvent::WaitingForBoundary {
            mode: SongTransitionMode::EndOfSong,
            ..
        }
    ));
    assert!(matches!(
        engine.trigger_manual_switch(350),
        SetlistTransitionEvent::Switched {
            from_index: Some(2),
            to_index: 0,
            at_tick: 350,
            ..
        }
    ));
    Ok(())
}

#[test]
fn preload_slot_states_and_non_downgrade_on_rearm() -> Result<(), LiveSetlistError> {
    let songs = (0..4)
        .map(|idx| build_song(idx, SongTransitionMode::BarQuantized, 150))
        .collect();
    let mut engine = LiveSetlistEngine::new(build_document(songs, Some(0), None, false))?;

    for state in [
        PreloadSlotState::Empty,
        PreloadSlotState::Preloading {
            progress_permille: 0,
        },
        PreloadSlotState::Preloading {
            progress_permille: 1_000,
        },
        PreloadSlotState::Ready,
        PreloadSlotState::Active,
        PreloadSlotState::Cooldown,
        PreloadSlotState::Failed { code: 404 },
    ] {
        assert_contains_cjk(state.display_name());
        state.validate()?;
    }

    engine.update_preload_state(1, PreloadSlotState::Ready)?;
    engine.arm_song(1)?;
    assert_eq!(engine.preload_state(1)?, PreloadSlotState::Ready);

    engine.update_preload_state(2, PreloadSlotState::Failed { code: 503 })?;
    engine.arm_song(2)?;
    assert_eq!(
        engine.preload_state(2)?,
        PreloadSlotState::Failed { code: 503 }
    );

    engine.update_preload_state(3, PreloadSlotState::Cooldown)?;
    engine.arm_song(3)?;
    assert_eq!(engine.preload_state(3)?, PreloadSlotState::Cooldown);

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
    assert_eq!(
        engine.update_preload_state(
            1,
            PreloadSlotState::Preloading {
                progress_permille: u16::MAX
            }
        ),
        Err(LiveSetlistError::InvalidPreloadProgress {
            progress_permille: u16::MAX
        })
    );
    Ok(())
}

#[test]
fn reorder_add_remove_index_remapping_and_preload_lockstep() -> Result<(), LiveSetlistError> {
    let songs = (0..5)
        .map(|idx| build_song(idx, SongTransitionMode::BarQuantized, 100))
        .collect();
    let mut engine = LiveSetlistEngine::new(build_document(songs, Some(1), Some(3), false))?;
    engine.update_preload_state(2, PreloadSlotState::Ready)?;
    engine.update_preload_state(3, PreloadSlotState::Failed { code: 7 })?;
    engine.update_preload_state(4, PreloadSlotState::Cooldown)?;

    engine.reorder_song(2, 2)?;
    assert_eq!(engine.active_index(), Some(1));
    assert_eq!(engine.armed_index(), Some(3));

    engine.reorder_song(1, 4)?;
    assert_eq!(engine.active_index(), Some(4));
    assert_eq!(engine.armed_index(), Some(2));
    assert_eq!(engine.document().songs[4].song_id, "song_001");
    assert_eq!(engine.preload_state(4)?, PreloadSlotState::Active);
    assert_eq!(
        engine.preload_state(2)?,
        PreloadSlotState::Failed { code: 7 }
    );

    engine.reorder_song(4, 0)?;
    assert_eq!(engine.active_index(), Some(0));
    assert_eq!(engine.armed_index(), Some(3));
    assert_eq!(engine.preload_state(0)?, PreloadSlotState::Active);
    assert_eq!(
        engine.preload_state(3)?,
        PreloadSlotState::Failed { code: 7 }
    );

    let added_idx = engine.add_song(build_song(99, SongTransitionMode::Immediate, 50))?;
    assert_eq!(added_idx, 5);
    assert_eq!(engine.preload_state(5)?, PreloadSlotState::Empty);

    assert_eq!(
        engine.add_song(build_song(99, SongTransitionMode::Immediate, 50)),
        Err(LiveSetlistError::DuplicateSongId {
            song_id: "song_099".to_owned()
        })
    );

    let removed_middle = engine.remove_song(1)?;
    assert_eq!(removed_middle.song_id, "song_000");
    assert_eq!(engine.active_index(), Some(0));
    assert_eq!(engine.armed_index(), Some(2));

    let removed_armed = engine.remove_song(2)?;
    assert_eq!(removed_armed.song_id, "song_003");
    assert_eq!(engine.armed_index(), None);

    let removed_active = engine.remove_song(0)?;
    assert_eq!(removed_active.song_id, "song_001");
    assert_eq!(engine.active_index(), None);
    Ok(())
}

#[test]
fn show_locked_blocks_structural_edits_while_allowing_live_switches() -> Result<(), LiveSetlistError>
{
    let songs = (0..3)
        .map(|idx| build_song(idx, SongTransitionMode::Immediate, 100))
        .collect();
    let mut engine = LiveSetlistEngine::new(build_document(songs, Some(0), None, true))?;
    assert!(engine.is_show_locked());
    let snapshot = engine.document().clone();

    assert_eq!(engine.reorder_song(0, 1), Err(LiveSetlistError::ShowLocked));
    assert_eq!(engine.remove_song(0), Err(LiveSetlistError::ShowLocked));
    assert_eq!(
        engine.add_song(build_song(10, SongTransitionMode::Immediate, 100)),
        Err(LiveSetlistError::ShowLocked)
    );
    assert_eq!(engine.document(), &snapshot);

    assert_eq!(engine.arm_next()?, Some(1));
    engine.update_preload_state(1, PreloadSlotState::Ready)?;
    assert!(matches!(
        engine.advance_tick(50, false, false),
        SetlistTransitionEvent::Switched { to_index: 1, .. }
    ));
    let jumped = engine.jump_to_cue("cue_001_verse")?;
    assert_eq!(jumped.start_tick, 1_920);
    Ok(())
}

#[test]
fn cue_lookup_half_open_bounds_and_section_crossing_guard() -> Result<(), LiveSetlistError> {
    let song = build_song(0, SongTransitionMode::EndOfSection, 100);
    let next = build_song(1, SongTransitionMode::EndOfSection, 100);
    let mut engine =
        LiveSetlistEngine::new(build_document(vec![song, next], Some(0), None, false))?;

    assert_eq!(
        engine
            .current_cue_at_tick(0)
            .map(|(i, c)| (i, c.cue_id.as_str())),
        Some((0, "cue_000_intro"))
    );
    assert_eq!(
        engine
            .current_cue_at_tick(1_919)
            .map(|(i, c)| (i, c.cue_id.as_str())),
        Some((0, "cue_000_intro"))
    );
    assert_eq!(
        engine
            .current_cue_at_tick(1_920)
            .map(|(i, c)| (i, c.cue_id.as_str())),
        Some((1, "cue_000_verse"))
    );
    assert!(engine.current_cue_at_tick(7_680).is_none());

    assert_eq!(
        engine.jump_to_cue("missing_cue"),
        Err(LiveSetlistError::CueNotFound {
            cue_id: "missing_cue".to_owned()
        })
    );
    assert_eq!(
        engine.jump_to_cue("cue_000_chorus"),
        Err(LiveSetlistError::CueJumpNotAllowed {
            cue_id: "cue_000_chorus".to_owned()
        })
    );

    let _ = engine.jump_to_cue("cue_000_verse")?;
    engine.arm_song(1)?;
    assert!(matches!(
        engine.advance_tick(2_500, false, false),
        SetlistTransitionEvent::WaitingForBoundary {
            mode: SongTransitionMode::EndOfSection,
            ..
        }
    ));
    assert!(matches!(
        engine.advance_tick(3_840, false, false),
        SetlistTransitionEvent::Switched { to_index: 1, .. }
    ));

    let mut idle_engine = LiveSetlistEngine::new(build_document(
        vec![build_song(0, SongTransitionMode::Immediate, 0)],
        None,
        None,
        false,
    ))?;
    assert!(idle_engine.current_cue_at_tick(0).is_none());
    assert_eq!(
        idle_engine.jump_to_cue("cue_000_intro"),
        Err(LiveSetlistError::NoActiveSong)
    );
    Ok(())
}

#[test]
fn persistence_120_songs_unicode_escapes_and_determinism() -> Result<(), LiveSetlistError> {
    assert_eq!(LIVE_SETLIST_EXT_KEY, "live_setlist_engine_v1");
    let modes = all_modes();
    let mut songs: Vec<SetlistSongEntry> = (0..120)
        .map(|idx| build_song(idx, modes[idx % modes.len()], 200))
        .collect();
    songs[0].title = "引号\"反斜杠\\换行\n回车\r制表\t控制\u{0007}".to_owned();
    songs[1].notes = "多语言 テスト 🎵".to_owned();
    songs[2].bpm_millies = MIN_BPM_MILLIES;
    songs[3].bpm_millies = MAX_BPM_MILLIES;
    songs[4].time_sig_den = 32;

    let mut doc = build_document(songs, Some(5), Some(119), true);
    doc.extra_metadata
        .insert("z_key".to_owned(), "末项".to_owned());
    doc.extra_metadata
        .insert("a_key".to_owned(), "首项".to_owned());

    let encoded_a = encode_document(&doc)?;
    let encoded_b = encode_document(&doc)?;
    assert_eq!(encoded_a, encoded_b);

    let decoded = decode_document(&encoded_a)?;
    assert_eq!(decoded, doc);

    let surrogate_json = encoded_a.replace(
        "\"stage\":\"主舞台\"",
        "\"stage\":\"\\uD83C\\uDFB5\\u0041\\/B\"",
    );
    let surrogate_doc = decode_document(&surrogate_json)?;
    assert_eq!(
        surrogate_doc
            .extra_metadata
            .get("stage")
            .map(String::as_str),
        Some("🎵A/B")
    );
    Ok(())
}

#[test]
fn persistence_rejects_malformed_and_tampered_json_inputs() -> Result<(), LiveSetlistError> {
    let valid_doc = build_document(
        vec![build_song(0, SongTransitionMode::Immediate, 100)],
        Some(0),
        None,
        false,
    );
    let raw = encode_document(&valid_doc)?;

    for bad_json in [
        "",
        "   ",
        "[]",
        "null",
        "true",
        "123",
        "\"text\"",
        "{",
        "{\"schema_version\":1",
        "{\"schema_version\":1,\"extra\":-5}",
        "{\"schema_version\":1,\"bad\":\"\\q\"}",
        "{\"schema_version\":1,\"bad\":\"\n\"}",
        "{\"schema_version\":1,\"bad\":\"\\u12\"}",
        "{\"schema_version\":1,\"bad\":\"\\uZZZZ\"}",
        "{\"schema_version\":1,\"bad\":\"\\uD83C\"}",
        "{\"schema_version\":1,\"bad\":\"\\uD83C\\u0041\"}",
        "{\"schema_version\":999999999999999999999999999}",
        "{\"schema_version\":1,\"display_name\":\"b\",\"show_locked\":false,\"songs\":[]}",
        "{\"schema_version\":1,\"setlist_id\":\"a\",\"display_name\":\"b\",\"show_locked\":false}",
    ] {
        assert!(decode_document(bad_json).is_err());
    }

    let omitted_indices = decode_document(
        "{\"schema_version\":1,\"setlist_id\":\"a\",\"display_name\":\"b\",\"show_locked\":false,\"songs\":[]}",
    )?;
    assert_eq!(omitted_indices.active_index, None);
    assert_eq!(omitted_indices.armed_index, None);

    let trailing = format!("{raw} 0");
    assert!(matches!(
        LiveSetlistEngine::from_extra_field_json(&trailing),
        Err(LiveSetlistError::JsonParse { .. })
    ));

    let bad_mode = raw.replace(
        "\"transition_mode\":\"immediate\"",
        "\"transition_mode\":\"teleport\"",
    );
    assert!(matches!(
        LiveSetlistEngine::from_extra_field_json(&bad_mode),
        Err(LiveSetlistError::JsonInvalidValue {
            field: "transition_mode",
            ..
        })
    ));

    let bad_meta = raw.replace("\"stage\":\"主舞台\"", "\"stage\":42");
    assert!(matches!(
        LiveSetlistEngine::from_extra_field_json(&bad_meta),
        Err(LiveSetlistError::JsonFieldType {
            field: "extra_metadata",
            ..
        })
    ));

    let bad_active_type = raw.replace("\"active_index\":0", "\"active_index\":\"zero\"");
    assert!(matches!(
        LiveSetlistEngine::from_extra_field_json(&bad_active_type),
        Err(LiveSetlistError::JsonFieldType {
            field: "active_index",
            ..
        })
    ));

    let missing_cues = raw.replace("\"cues\":[", "\"removed_cues\":[");
    assert!(decode_document(&missing_cues).is_err());

    let oob_armed = raw.replace("\"armed_index\":null", "\"armed_index\":10");
    assert_eq!(
        LiveSetlistEngine::from_extra_field_json(&oob_armed),
        Err(LiveSetlistError::IndexOutOfBounds { index: 10, len: 1 })
    );

    let overflow_u8 = raw.replace("\"time_sig_num\":4", "\"time_sig_num\":300");
    assert!(matches!(
        LiveSetlistEngine::from_extra_field_json(&overflow_u8),
        Err(LiveSetlistError::JsonInvalidValue {
            field: "time_sig_num",
            ..
        })
    ));

    let overflow_u16 = raw.replace("\"schema_version\":1", "\"schema_version\":70000");
    assert!(matches!(
        LiveSetlistEngine::from_extra_field_json(&overflow_u16),
        Err(LiveSetlistError::JsonInvalidValue {
            field: "schema_version",
            ..
        })
    ));

    let missing_meta = raw.replace(
        ",\"extra_metadata\":{\"rig\":\"双机热备\",\"stage\":\"主舞台\"}",
        "",
    );
    let restored_without_meta = decode_document(&missing_meta)?;
    assert!(restored_without_meta.extra_metadata.is_empty());
    Ok(())
}

#[test]
fn validation_bounds_and_empty_setlist_protection() {
    let mut empty_engine_doc = build_document(Vec::new(), None, None, false);
    assert!(matches!(
        LiveSetlistEngine::new(empty_engine_doc.clone()).and_then(|mut e| e.arm_next()),
        Err(LiveSetlistError::EmptySetlist)
    ));

    empty_engine_doc.active_index = Some(0);
    assert_eq!(
        LiveSetlistEngine::new(empty_engine_doc.clone()),
        Err(LiveSetlistError::IndexOutOfBounds { index: 0, len: 0 })
    );

    empty_engine_doc.active_index = None;
    empty_engine_doc.armed_index = Some(0);
    assert_eq!(
        LiveSetlistEngine::new(empty_engine_doc.clone()),
        Err(LiveSetlistError::IndexOutOfBounds { index: 0, len: 0 })
    );

    let mut blank_id = build_document(Vec::new(), None, None, false);
    blank_id.setlist_id = "   ".to_owned();
    assert_eq!(
        LiveSetlistEngine::new(blank_id),
        Err(LiveSetlistError::EmptyIdentifier {
            field: "setlist_id"
        })
    );

    let mut bad_song = build_song(0, SongTransitionMode::Immediate, 100);
    bad_song.song_id = "".to_owned();
    assert_eq!(
        LiveSetlistEngine::new(build_document(vec![bad_song], None, None, false)),
        Err(LiveSetlistError::EmptyIdentifier { field: "song_id" })
    );

    let mut bad_cue_id = build_song(0, SongTransitionMode::Immediate, 100);
    bad_cue_id.cues[0].cue_id = " \t ".to_owned();
    assert_eq!(
        LiveSetlistEngine::new(build_document(vec![bad_cue_id], None, None, false)),
        Err(LiveSetlistError::EmptyIdentifier { field: "cue_id" })
    );

    let mut low_bpm = build_song(0, SongTransitionMode::Immediate, 100);
    low_bpm.bpm_millies = MIN_BPM_MILLIES - 1;
    assert!(matches!(
        LiveSetlistEngine::new(build_document(vec![low_bpm], None, None, false)),
        Err(LiveSetlistError::InvalidBpm { .. })
    ));

    let mut high_bpm = build_song(0, SongTransitionMode::Immediate, 100);
    high_bpm.bpm_millies = MAX_BPM_MILLIES + 1;
    assert!(matches!(
        LiveSetlistEngine::new(build_document(vec![high_bpm], None, None, false)),
        Err(LiveSetlistError::InvalidBpm { .. })
    ));

    let mut zero_sig = build_song(0, SongTransitionMode::Immediate, 100);
    zero_sig.time_sig_num = 0;
    assert!(matches!(
        LiveSetlistEngine::new(build_document(vec![zero_sig], None, None, false)),
        Err(LiveSetlistError::InvalidTimeSignature { .. })
    ));

    let mut non_pow2_sig = build_song(0, SongTransitionMode::Immediate, 100);
    non_pow2_sig.time_sig_den = 6;
    assert!(matches!(
        LiveSetlistEngine::new(build_document(vec![non_pow2_sig], None, None, false)),
        Err(LiveSetlistError::InvalidTimeSignature { .. })
    ));

    let mut reversed_cue = build_song(0, SongTransitionMode::Immediate, 100);
    reversed_cue.cues[0].start_tick = 2_000;
    reversed_cue.cues[0].end_tick = 1_000;
    assert!(matches!(
        LiveSetlistEngine::new(build_document(vec![reversed_cue], None, None, false)),
        Err(LiveSetlistError::InvalidCueRange { .. })
    ));
}

#[test]
fn error_display_messages_are_non_empty_simplified_chinese() {
    let errors = [
        LiveSetlistError::UnsupportedSchemaVersion {
            found: 2,
            expected: 1,
        },
        LiveSetlistError::EmptyIdentifier { field: "song_id" },
        LiveSetlistError::DuplicateSongId {
            song_id: "s1".to_owned(),
        },
        LiveSetlistError::DuplicateCueId {
            song_id: "s1".to_owned(),
            cue_id: "c1".to_owned(),
        },
        LiveSetlistError::InvalidBpm {
            song_id: "s1".to_owned(),
            bpm_millies: 1,
        },
        LiveSetlistError::InvalidTimeSignature {
            song_id: "s1".to_owned(),
            numerator: 0,
            denominator: 3,
        },
        LiveSetlistError::InvalidCueRange {
            song_id: "s1".to_owned(),
            cue_id: "c1".to_owned(),
            start_tick: 10,
            end_tick: 5,
        },
        LiveSetlistError::InvalidPreloadProgress {
            progress_permille: 1_001,
        },
        LiveSetlistError::IndexOutOfBounds { index: 5, len: 2 },
        LiveSetlistError::ShowLocked,
        LiveSetlistError::EmptySetlist,
        LiveSetlistError::CueNotFound {
            cue_id: "c9".to_owned(),
        },
        LiveSetlistError::CueJumpNotAllowed {
            cue_id: "c2".to_owned(),
        },
        LiveSetlistError::NoActiveSong,
        LiveSetlistError::JsonParse {
            offset: 3,
            message: "语法错误".to_owned(),
        },
        LiveSetlistError::JsonFieldMissing { field: "songs" },
        LiveSetlistError::JsonFieldType {
            field: "songs",
            expected: "数组",
        },
        LiveSetlistError::JsonInvalidValue {
            field: "transition_mode",
            value: "bad".to_owned(),
        },
    ];
    for err in errors {
        let formatted = err.to_string();
        assert_contains_cjk(&formatted);
    }
}
