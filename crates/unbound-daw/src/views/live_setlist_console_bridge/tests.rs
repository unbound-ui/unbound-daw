use super::{
    COMBINED_LIVE_PRIMITIVE_BUDGET_CAP, CONSOLE_PRIMITIVE_BUDGET_CAP, CorePreloadSlotState,
    CoreSetlistCommand, CoreSetlistSectionCue, CoreSetlistSnapshot, CoreSetlistSongEntry,
    CoreSongTransitionMode, DawThemeKind, LiveSetlistConsoleAction, MAX_BPM_MILLIES,
    MIN_BPM_MILLIES, PreloadSlotState, SetlistConsoleBridgeError, SetlistFilter, TransitionMode,
    WATCHDOG_PRIMITIVE_BUDGET_CAP, estimate_console_primitives, format_preload_badge,
    format_theme_label, format_transition_label, map_core_cue_to_ui, map_core_preload_to_ui,
    map_core_song_to_ui, map_core_transition_to_ui, map_ui_transition_to_core,
    project_console_state, translate_console_action, verify_primitive_budget,
};

fn sample_cue(cue_id: &str, label: &str, start_tick: u64, end_tick: u64) -> CoreSetlistSectionCue {
    CoreSetlistSectionCue {
        cue_id: cue_id.to_string(),
        label: label.to_string(),
        start_tick,
        end_tick,
        loop_enabled: false,
        jump_allowed: true,
    }
}

fn sample_song(song_id: &str, title: &str, mode: CoreSongTransitionMode) -> CoreSetlistSongEntry {
    CoreSetlistSongEntry {
        song_id: song_id.to_string(),
        title: title.to_string(),
        bpm_millies: 120_000,
        time_sig_num: 4,
        time_sig_den: 4,
        key_signature: "C大调".to_string(),
        transition_mode: mode,
        crossfade_ms: 350,
        preload_lead_ms: 2000,
        target_latency_us: 4200,
        cues: vec![
            sample_cue("intro", "前奏", 0, 1920 * 4),
            sample_cue("verse", "主歌", 1920 * 4, 1920 * 12),
            sample_cue("chorus", "副歌", 1920 * 12, 1920 * 20),
        ],
        notes: String::new(),
    }
}

fn sample_50_snapshot() -> CoreSetlistSnapshot {
    let mut songs = Vec::with_capacity(50);
    let mut preload_states = Vec::with_capacity(50);
    for idx in 0..50usize {
        let mode = match idx % 5 {
            0 => CoreSongTransitionMode::Immediate,
            1 => CoreSongTransitionMode::BarQuantized,
            2 => CoreSongTransitionMode::EndOfSection,
            3 => CoreSongTransitionMode::EndOfSong,
            _ => CoreSongTransitionMode::ManualArmOnly,
        };
        songs.push(sample_song(
            &format!("song_{idx:02}"),
            &format!("第 {:02} 首演出曲目", idx + 1),
            mode,
        ));
        let preload = match idx {
            0 => CorePreloadSlotState::Active,
            1 => CorePreloadSlotState::Ready,
            2 => CorePreloadSlotState::Preloading {
                progress_permille: 650,
            },
            3 => CorePreloadSlotState::Cooldown,
            4 => CorePreloadSlotState::Failed { code: 404 },
            _ => CorePreloadSlotState::Empty,
        };
        preload_states.push(preload);
    }
    CoreSetlistSnapshot {
        setlist_id: "tour_2027_night_1".to_string(),
        display_name: "巡演首站".to_string(),
        show_locked: false,
        songs,
        active_index: Some(0),
        armed_index: Some(1),
        active_cue_index: 1,
        cue_progress_permille: 500,
        cue_countdown_bars: 4,
        preload_states,
        effective_latency_us: 3800,
        crossfade_progress_permille: 250,
        bypassed_insert_count: 2,
    }
}

#[test]
fn transition_mode_exhaustive_mapping_matches_contract() {
    let cases = [
        (CoreSongTransitionMode::Immediate, TransitionMode::Immediate),
        (
            CoreSongTransitionMode::BarQuantized,
            TransitionMode::BarQuantized,
        ),
        (
            CoreSongTransitionMode::EndOfSection,
            TransitionMode::BarQuantized,
        ),
        (
            CoreSongTransitionMode::EndOfSong,
            TransitionMode::BarQuantized,
        ),
        (
            CoreSongTransitionMode::ManualArmOnly,
            TransitionMode::BeatQuantized,
        ),
    ];
    for (core_mode, expected_ui) in cases {
        let (ui_mode, label) = map_core_transition_to_ui(core_mode);
        assert_eq!(ui_mode, expected_ui);
        assert!(!label.is_empty());
        assert!(!format_transition_label(core_mode).is_empty());
    }
    assert_eq!(
        map_ui_transition_to_core(TransitionMode::Immediate),
        CoreSongTransitionMode::Immediate
    );
    assert_eq!(
        map_ui_transition_to_core(TransitionMode::BarQuantized),
        CoreSongTransitionMode::BarQuantized
    );
    assert_eq!(
        map_ui_transition_to_core(TransitionMode::BeatQuantized),
        CoreSongTransitionMode::ManualArmOnly
    );
}

#[test]
fn preload_slot_state_mapping_and_bounds() {
    let empty = map_core_preload_to_ui(CorePreloadSlotState::Empty);
    assert_eq!(
        empty,
        Ok((PreloadSlotState::Idle, 0.0, "待加载".to_string()))
    );

    let loading = map_core_preload_to_ui(CorePreloadSlotState::Preloading {
        progress_permille: 750,
    });
    assert_eq!(
        loading,
        Ok((PreloadSlotState::Loading, 0.75, "预载中 75%".to_string()))
    );

    let ready = map_core_preload_to_ui(CorePreloadSlotState::Ready);
    assert_eq!(
        ready,
        Ok((PreloadSlotState::Ready, 1.0, "已就绪".to_string()))
    );

    let active = map_core_preload_to_ui(CorePreloadSlotState::Active);
    assert_eq!(
        active,
        Ok((PreloadSlotState::Ready, 1.0, "演出中".to_string()))
    );

    let cooldown = map_core_preload_to_ui(CorePreloadSlotState::Cooldown);
    assert_eq!(
        cooldown,
        Ok((PreloadSlotState::Idle, 0.0, "冷却回收".to_string()))
    );

    let failed = map_core_preload_to_ui(CorePreloadSlotState::Failed { code: 503 });
    assert_eq!(
        failed,
        Ok((
            PreloadSlotState::Degraded,
            0.0,
            "加载失败（错误码 503）".to_string()
        ))
    );

    let invalid = map_core_preload_to_ui(CorePreloadSlotState::Preloading {
        progress_permille: 1001,
    });
    assert_eq!(
        invalid,
        Err(SetlistConsoleBridgeError::InvalidPreloadProgress {
            progress_permille: 1001
        })
    );
    let badge_err = format_preload_badge(CorePreloadSlotState::Preloading {
        progress_permille: 1500,
    });
    assert!(badge_err.is_err());
}

#[test]
fn cue_mapping_computes_bars_and_rejects_invalid_ranges() {
    let cue = sample_cue("chorus", "副歌", 0, 1920 * 8);
    let mapped = map_core_cue_to_ui("song_01", &cue, 4, 4);
    assert!(mapped.is_ok());
    if let Ok(item) = mapped {
        assert_eq!(item.bars_total, 8);
        assert!(item.summary_line.contains("8 小节"));
    }

    let bad_range = sample_cue("bad", "异常", 500, 500);
    assert_eq!(
        map_core_cue_to_ui("song_01", &bad_range, 4, 4),
        Err(SetlistConsoleBridgeError::InvalidCueRange {
            song_id: "song_01".to_string(),
            cue_id: "bad".to_string(),
            start_tick: 500,
            end_tick: 500,
        })
    );

    let bad_meter = map_core_cue_to_ui("song_01", &cue, 4, 3);
    assert_eq!(
        bad_meter,
        Err(SetlistConsoleBridgeError::InvalidTimeSignature {
            song_id: "song_01".to_string(),
            numerator: 4,
            denominator: 3,
        })
    );
}

#[test]
fn song_mapping_validates_bpm_crossfade_and_duplicate_cues() {
    let mut song = sample_song("s1", "开场曲", CoreSongTransitionMode::BarQuantized);
    song.bpm_millies = MIN_BPM_MILLIES - 1;
    assert_eq!(
        map_core_song_to_ui(1, &song, CorePreloadSlotState::Ready),
        Err(SetlistConsoleBridgeError::InvalidBpm {
            song_id: "s1".to_string(),
            bpm_millies: MIN_BPM_MILLIES - 1,
        })
    );

    song.bpm_millies = MAX_BPM_MILLIES + 1;
    assert!(map_core_song_to_ui(1, &song, CorePreloadSlotState::Ready).is_err());

    song.bpm_millies = 128_000;
    song.crossfade_ms = 20_000;
    assert_eq!(
        map_core_song_to_ui(1, &song, CorePreloadSlotState::Ready),
        Err(SetlistConsoleBridgeError::CrossfadeOutOfRange {
            song_id: "s1".to_string(),
            crossfade_ms: 20_000,
        })
    );

    song.crossfade_ms = 350;
    song.cues.push(sample_cue("intro", "重复前奏", 0, 1920));
    assert_eq!(
        map_core_song_to_ui(1, &song, CorePreloadSlotState::Ready),
        Err(SetlistConsoleBridgeError::DuplicateCueId {
            song_id: "s1".to_string(),
            cue_id: "intro".to_string(),
        })
    );
}

#[test]
fn projection_supports_all_themes_and_keeps_combined_budget_in_bounds() {
    let snapshot = sample_50_snapshot();
    for theme in DawThemeKind::ALL {
        let projected = project_console_state(&snapshot, SetlistFilter::All, theme, 950);
        assert!(projected.is_ok());
        if let Ok(view) = projected {
            assert_eq!(view.songs.len(), 50);
            assert_eq!(view.theme_label, format_theme_label(theme));
            assert!(view.budget.console_primitives <= CONSOLE_PRIMITIVE_BUDGET_CAP);
            assert!(view.budget.watchdog_primitives <= WATCHDOG_PRIMITIVE_BUDGET_CAP);
            assert!(view.budget.combined_primitives <= COMBINED_LIVE_PRIMITIVE_BUDGET_CAP);
            assert!(view.budget.headroom >= 300);
        }
    }
}

#[test]
fn budget_verification_rejects_overflow_and_insufficient_headroom() {
    let overflow_console = verify_primitive_budget(CONSOLE_PRIMITIVE_BUDGET_CAP + 1, 500);
    assert!(matches!(
        overflow_console,
        Err(SetlistConsoleBridgeError::PrimitiveBudgetExceeded {
            scope: "曲目表控制台",
            ..
        })
    ));

    let overflow_watchdog = verify_primitive_budget(800, WATCHDOG_PRIMITIVE_BUDGET_CAP + 1);
    assert!(matches!(
        overflow_watchdog,
        Err(SetlistConsoleBridgeError::PrimitiveBudgetExceeded {
            scope: "冗余热备看门狗",
            ..
        })
    ));

    let exact_cap =
        verify_primitive_budget(CONSOLE_PRIMITIVE_BUDGET_CAP, WATCHDOG_PRIMITIVE_BUDGET_CAP);
    assert!(exact_cap.is_ok());
    if let Ok(report) = exact_cap {
        assert_eq!(report.combined_primitives, 2100);
        assert_eq!(report.headroom, 300);
    }

    let worst_console = estimate_console_primitives(50, 12, true, true);
    assert!(worst_console <= CONSOLE_PRIMITIVE_BUDGET_CAP);
}

#[test]
fn projection_rejects_mismatched_preload_and_out_of_bounds_indices() {
    let mut snapshot = sample_50_snapshot();
    snapshot.preload_states.pop();
    assert_eq!(
        project_console_state(&snapshot, SetlistFilter::All, DawThemeKind::Dark, 800),
        Err(SetlistConsoleBridgeError::PreloadCountMismatch {
            songs_len: 50,
            preload_len: 49,
        })
    );

    let mut bad_idx = sample_50_snapshot();
    bad_idx.armed_index = Some(50);
    assert_eq!(
        project_console_state(&bad_idx, SetlistFilter::All, DawThemeKind::Dark, 800),
        Err(SetlistConsoleBridgeError::IndexOutOfBounds {
            field: "armed_index",
            index: 50,
            len: 50,
        })
    );
}

#[test]
fn action_forwarding_enforces_show_lock_and_bounds() {
    let cues = vec![
        "intro".to_string(),
        "verse".to_string(),
        "chorus".to_string(),
    ];

    assert_eq!(
        translate_console_action(
            LiveSetlistConsoleAction::ToggleShowLock,
            true,
            10,
            "s0",
            &cues,
            Some(1),
        ),
        Ok(CoreSetlistCommand::ToggleShowLock)
    );
    assert_eq!(
        translate_console_action(
            LiveSetlistConsoleAction::SelectFilter(SetlistFilter::ReadyOnly),
            true,
            10,
            "s0",
            &cues,
            Some(1),
        ),
        Ok(CoreSetlistCommand::UpdateFilter {
            filter: SetlistFilter::ReadyOnly,
        })
    );
    assert!(matches!(
        translate_console_action(
            LiveSetlistConsoleAction::ArmSong(2),
            true,
            10,
            "s0",
            &cues,
            Some(1),
        ),
        Err(SetlistConsoleBridgeError::ShowLockedActionRejected { .. })
    ));
    assert_eq!(
        translate_console_action(
            LiveSetlistConsoleAction::ArmSong(2),
            false,
            10,
            "s0",
            &cues,
            Some(1),
        ),
        Ok(CoreSetlistCommand::ArmSong { index: 2 })
    );
    assert_eq!(
        translate_console_action(
            LiveSetlistConsoleAction::TriggerSwitchNow,
            false,
            10,
            "s0",
            &cues,
            None,
        ),
        Err(SetlistConsoleBridgeError::NoArmedSong)
    );
    assert_eq!(
        translate_console_action(
            LiveSetlistConsoleAction::JumpCue("missing".to_string()),
            false,
            10,
            "s0",
            &cues,
            Some(1),
        ),
        Err(SetlistConsoleBridgeError::UnknownCueId {
            song_id: "s0".to_string(),
            cue_id: "missing".to_string(),
        })
    );
    assert_eq!(
        translate_console_action(
            LiveSetlistConsoleAction::JumpCue("chorus".to_string()),
            false,
            10,
            "s0",
            &cues,
            Some(1),
        ),
        Ok(CoreSetlistCommand::JumpToCue {
            cue_id: "chorus".to_string(),
        })
    );
}

#[test]
fn all_error_messages_are_chinese_and_non_empty() {
    let errors = [
        SetlistConsoleBridgeError::EmptyIdentifier { field: "song_id" },
        SetlistConsoleBridgeError::InvalidBpm {
            song_id: "s1".to_string(),
            bpm_millies: 100,
        },
        SetlistConsoleBridgeError::InvalidTimeSignature {
            song_id: "s1".to_string(),
            numerator: 0,
            denominator: 4,
        },
        SetlistConsoleBridgeError::InvalidCueRange {
            song_id: "s1".to_string(),
            cue_id: "c1".to_string(),
            start_tick: 10,
            end_tick: 10,
        },
        SetlistConsoleBridgeError::InvalidPreloadProgress {
            progress_permille: 1200,
        },
        SetlistConsoleBridgeError::NoArmedSong,
        SetlistConsoleBridgeError::SongListEmpty,
    ];
    for err in &errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(
            msg.chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }
}
