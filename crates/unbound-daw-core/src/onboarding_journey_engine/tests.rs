use std::collections::{BTreeMap, BTreeSet};

use crate::onboarding_journey_engine::{
    ONBOARDING_JOURNEY_EXT_KEY, ONBOARDING_SCHEMA_V1, OnboardingJourneyEngine,
    OnboardingJourneyError, OnboardingJourneyState, OnboardingTrackKind, ShortcutCategory,
    StepCompletionState, default_onboarding_steps, default_shortcut_cheatsheet,
    load_onboarding_state, reset_onboarding_in_extra_fields, save_onboarding_state,
    search_shortcut_cheatsheet, steps_for_track, validate_onboarding_state,
};

#[test]
fn test_default_steps_count_and_distribution() {
    let steps = default_onboarding_steps();
    assert_eq!(steps.len(), 20);
    for track in OnboardingTrackKind::ALL {
        let track_steps = steps_for_track(&steps, track);
        assert_eq!(track_steps.len(), 5);
    }
}

#[test]
fn test_default_steps_have_unique_ids_and_events() {
    let steps = default_onboarding_steps();
    let mut ids = BTreeSet::new();
    let mut events = BTreeSet::new();
    for spec in &steps {
        assert!(ids.insert(spec.step_id.as_str()));
        assert!(events.insert(spec.trigger_event_key.as_str()));
        assert!(!spec.title_zh.trim().is_empty());
        assert!(!spec.instruction_zh.trim().is_empty());
        assert!(!spec.target_anchor_id.trim().is_empty());
        assert!(!spec.shortcut_hint.trim().is_empty());
    }
}

#[test]
fn test_onboarding_track_labels_non_empty() {
    for track in OnboardingTrackKind::ALL {
        assert!(!track.label_zh().trim().is_empty());
    }
}

#[test]
fn test_engine_new_default_initial_state() {
    let engine = OnboardingJourneyEngine::new_default();
    assert_eq!(engine.state.schema_version, ONBOARDING_SCHEMA_V1);
    assert!(engine.state.show_launchpad_on_startup);
    assert_eq!(engine.state.active_track, None);
    assert_eq!(engine.state.completed_milestone_count, 0);
    assert!(!engine.state.dismissed_forever);
    assert_eq!(engine.state.step_states.len(), 20);
    assert!(
        engine
            .state
            .step_states
            .values()
            .all(|state| *state == StepCompletionState::Pending)
    );
    assert!(engine.active_step().is_none());
}

#[test]
fn test_start_track_activates_first_step_idempotently() {
    let mut engine = OnboardingJourneyEngine::new_default();
    let first_id = engine
        .start_track(OnboardingTrackKind::FirstSound5Min)
        .map(|spec| spec.step_id.clone());
    assert_eq!(first_id.as_deref(), Some("first_sound_01_open_demo"));
    assert_eq!(
        engine.step_state("first_sound_01_open_demo"),
        Some(StepCompletionState::Active)
    );

    let repeated_id = engine
        .start_track(OnboardingTrackKind::FirstSound5Min)
        .map(|spec| spec.step_id.clone());
    assert_eq!(repeated_id, first_id);
    assert_eq!(engine.state.completed_milestone_count, 0);
}

#[test]
fn test_switching_track_deactivates_previous_active_step() {
    let mut engine = OnboardingJourneyEngine::new_default();
    engine.start_track(OnboardingTrackKind::FirstSound5Min);
    let active_second = engine
        .start_track(OnboardingTrackKind::ArrangementBasics)
        .map(|spec| spec.step_id.clone());
    assert_eq!(
        active_second.as_deref(),
        Some("arrangement_01_create_midi_track")
    );
    assert_eq!(
        engine.step_state("first_sound_01_open_demo"),
        Some(StepCompletionState::Pending)
    );
    assert_eq!(
        engine.step_state("arrangement_01_create_midi_track"),
        Some(StepCompletionState::Active)
    );
    assert_eq!(
        engine.state.active_track,
        Some(OnboardingTrackKind::ArrangementBasics)
    );
}

#[test]
fn test_report_user_event_ignores_pending_step() {
    let mut engine = OnboardingJourneyEngine::new_default();
    let completed = engine.report_user_event("demo_project_opened");
    assert!(completed.is_empty());
    assert_eq!(engine.state.completed_milestone_count, 0);
    assert_eq!(
        engine.step_state("first_sound_01_open_demo"),
        Some(StepCompletionState::Pending)
    );
}

#[test]
fn test_report_user_event_completes_active_and_advances() {
    let mut engine = OnboardingJourneyEngine::new_default();
    engine.start_track(OnboardingTrackKind::FirstSound5Min);
    let completed = engine.report_user_event("demo_project_opened");
    assert_eq!(completed, vec!["first_sound_01_open_demo".to_owned()]);
    assert_eq!(engine.state.completed_milestone_count, 1);
    assert_eq!(
        engine.step_state("first_sound_01_open_demo"),
        Some(StepCompletionState::Completed)
    );
    assert_eq!(
        engine.step_state("first_sound_02_start_playback"),
        Some(StepCompletionState::Active)
    );
}

#[test]
fn test_report_user_event_replay_is_idempotent() {
    let mut engine = OnboardingJourneyEngine::new_default();
    engine.start_track(OnboardingTrackKind::FirstSound5Min);
    let first = engine.report_user_event("demo_project_opened");
    let second = engine.report_user_event("demo_project_opened");
    let third = engine.report_user_event("  demo_project_opened  ");
    assert_eq!(first.len(), 1);
    assert!(second.is_empty());
    assert!(third.is_empty());
    assert_eq!(engine.state.completed_milestone_count, 1);
}

#[test]
fn test_report_blank_or_unknown_event_is_noop() {
    let mut engine = OnboardingJourneyEngine::new_default();
    engine.start_track(OnboardingTrackKind::FirstSound5Min);
    assert!(engine.report_user_event("").is_empty());
    assert!(engine.report_user_event("   ").is_empty());
    assert!(engine.report_user_event("nonexistent_event").is_empty());
    assert_eq!(engine.state.completed_milestone_count, 0);
}

#[test]
fn test_complete_entire_track_reaches_full_ratio_bps() {
    let mut engine = OnboardingJourneyEngine::new_default();
    engine.start_track(OnboardingTrackKind::FirstSound5Min);
    let events = [
        "demo_project_opened",
        "transport_play_started",
        "transport_loop_toggled",
        "track_solo_enabled",
        "master_fader_adjusted",
    ];
    for (idx, event_key) in events.iter().enumerate() {
        let completed = engine.report_user_event(event_key);
        assert_eq!(completed.len(), 1);
        let expected_bps = u16::try_from((idx + 1) * 2000).unwrap_or(10_000);
        assert_eq!(
            engine.completion_ratio_bps(OnboardingTrackKind::FirstSound5Min),
            expected_bps
        );
    }
    assert_eq!(engine.state.active_track, None);
    assert!(engine.active_step().is_none());
    assert!(
        engine
            .start_track(OnboardingTrackKind::FirstSound5Min)
            .is_none()
    );
}

#[test]
fn test_skip_active_step_advances_without_incrementing_milestones() {
    let mut engine = OnboardingJourneyEngine::new_default();
    engine.start_track(OnboardingTrackKind::MixingAndBuses);
    let next_id = engine.skip_active_step().map(|spec| spec.step_id.clone());
    assert_eq!(next_id.as_deref(), Some("mixing_02_balance_faders"));
    assert_eq!(
        engine.step_state("mixing_01_open_mixer"),
        Some(StepCompletionState::Skipped)
    );
    assert_eq!(
        engine.step_state("mixing_02_balance_faders"),
        Some(StepCompletionState::Active)
    );
    assert_eq!(engine.state.completed_milestone_count, 0);
    assert_eq!(
        engine.completion_ratio_bps(OnboardingTrackKind::MixingAndBuses),
        0
    );
}

#[test]
fn test_skip_all_steps_in_track_clears_active_track() {
    let mut engine = OnboardingJourneyEngine::new_default();
    engine.start_track(OnboardingTrackKind::ExportAndDelivery);
    for _ in 0..4 {
        assert!(engine.skip_active_step().is_some());
    }
    assert!(engine.skip_active_step().is_none());
    assert_eq!(engine.state.active_track, None);
    assert_eq!(
        engine.completion_ratio_bps(OnboardingTrackKind::ExportAndDelivery),
        0
    );
}

#[test]
fn test_skip_when_no_active_step_returns_none() {
    let mut engine = OnboardingJourneyEngine::new_default();
    assert!(engine.skip_active_step().is_none());
}

#[test]
fn test_dismiss_and_reset_progress() {
    let mut engine = OnboardingJourneyEngine::new_default();
    engine.start_track(OnboardingTrackKind::FirstSound5Min);
    engine.report_user_event("demo_project_opened");
    engine.set_show_launchpad_on_startup(false);
    engine.dismiss_forever();
    assert!(engine.state.dismissed_forever);
    assert!(!engine.state.show_launchpad_on_startup);
    assert_eq!(engine.state.active_track, None);
    assert_eq!(
        engine.step_state("first_sound_02_start_playback"),
        Some(StepCompletionState::Pending)
    );

    engine.reset_progress();
    assert!(!engine.state.dismissed_forever);
    assert!(engine.state.show_launchpad_on_startup);
    assert_eq!(engine.state.completed_milestone_count, 0);
    assert_eq!(
        engine.step_state("first_sound_01_open_demo"),
        Some(StepCompletionState::Pending)
    );
}

#[test]
fn test_from_state_rejects_unsupported_schema_version() {
    let bad = OnboardingJourneyState {
        schema_version: 99,
        show_launchpad_on_startup: true,
        active_track: None,
        step_states: BTreeMap::new(),
        completed_milestone_count: 0,
        dismissed_forever: false,
    };
    let result = OnboardingJourneyEngine::from_state(bad);
    assert!(matches!(
        result,
        Err(OnboardingJourneyError::UnsupportedSchemaVersion {
            expected: 1,
            found: 99
        })
    ));
}

#[test]
fn test_from_state_fills_missing_catalog_steps_as_pending() {
    let partial = OnboardingJourneyState {
        schema_version: ONBOARDING_SCHEMA_V1,
        show_launchpad_on_startup: false,
        active_track: None,
        step_states: BTreeMap::new(),
        completed_milestone_count: 0,
        dismissed_forever: false,
    };
    let engine = OnboardingJourneyEngine::from_state(partial);
    assert!(engine.is_ok());
    if let Ok(engine) = engine {
        assert_eq!(engine.state.step_states.len(), 20);
        assert!(!engine.state.show_launchpad_on_startup);
    }
}

#[test]
fn test_persistence_roundtrip_extra_fields() -> Result<(), OnboardingJourneyError> {
    let mut engine = OnboardingJourneyEngine::new_default();
    engine.start_track(OnboardingTrackKind::ArrangementBasics);
    engine.report_user_event("midi_track_created");
    engine.skip_active_step();
    engine.set_show_launchpad_on_startup(false);

    let mut extra_fields = BTreeMap::new();
    save_onboarding_state(&mut extra_fields, &engine.state)?;
    assert!(extra_fields.contains_key(ONBOARDING_JOURNEY_EXT_KEY));

    let loaded = load_onboarding_state(&extra_fields)?;
    assert_eq!(loaded.as_ref(), Some(&engine.state));
    Ok(())
}

#[test]
fn test_persistence_load_missing_key_returns_none() -> Result<(), OnboardingJourneyError> {
    let extra_fields = BTreeMap::new();
    let loaded = load_onboarding_state(&extra_fields)?;
    assert!(loaded.is_none());
    Ok(())
}

#[test]
fn test_persistence_rejects_bad_schema_on_save_and_load() {
    let bad = OnboardingJourneyState {
        schema_version: 2,
        show_launchpad_on_startup: true,
        active_track: None,
        step_states: BTreeMap::new(),
        completed_milestone_count: 0,
        dismissed_forever: false,
    };
    assert!(matches!(
        validate_onboarding_state(&bad),
        Err(OnboardingJourneyError::UnsupportedSchemaVersion {
            expected: 1,
            found: 2
        })
    ));

    let mut extra_fields = BTreeMap::new();
    assert!(save_onboarding_state(&mut extra_fields, &bad).is_err());
    extra_fields.insert(
        ONBOARDING_JOURNEY_EXT_KEY.to_owned(),
        serde_json::json!({
            "schema_version": 2,
            "show_launchpad_on_startup": true,
            "active_track": null,
            "step_states": {},
            "completed_milestone_count": 0,
            "dismissed_forever": false
        }),
    );
    assert!(matches!(
        load_onboarding_state(&extra_fields),
        Err(OnboardingJourneyError::UnsupportedSchemaVersion {
            expected: 1,
            found: 2
        })
    ));
}

#[test]
fn test_persistence_rejects_malformed_json_payload() {
    let mut extra_fields = BTreeMap::new();
    extra_fields.insert(
        ONBOARDING_JOURNEY_EXT_KEY.to_owned(),
        serde_json::json!("not_an_object"),
    );
    assert!(matches!(
        load_onboarding_state(&extra_fields),
        Err(OnboardingJourneyError::Deserialize(_))
    ));
}

#[test]
fn test_persistence_reset_extra_fields() -> Result<(), OnboardingJourneyError> {
    let mut engine = OnboardingJourneyEngine::new_default();
    engine.start_track(OnboardingTrackKind::FirstSound5Min);
    engine.report_user_event("demo_project_opened");
    let mut extra_fields = BTreeMap::new();
    save_onboarding_state(&mut extra_fields, &engine.state)?;

    let reset_state = reset_onboarding_in_extra_fields(&mut extra_fields)?;
    assert_eq!(reset_state.completed_milestone_count, 0);
    assert_eq!(reset_state.active_track, None);
    let reloaded = load_onboarding_state(&extra_fields)?;
    assert_eq!(reloaded, Some(reset_state));
    Ok(())
}

#[test]
fn test_cheatsheet_count_and_category_balance() {
    let entries = default_shortcut_cheatsheet();
    assert_eq!(entries.len(), 48);
    let mut ids = BTreeSet::new();
    for entry in &entries {
        assert!(ids.insert(entry.entry_id.as_str()));
        assert!(!entry.action_title_zh.trim().is_empty());
        assert!(!entry.description_zh.trim().is_empty());
        assert!(!entry.key_combo_win_linux.trim().is_empty());
        assert!(!entry.key_combo_macos.trim().is_empty());
        assert!(!entry.context_scope_zh.trim().is_empty());
    }
    for category in ShortcutCategory::ALL {
        assert!(!category.label_zh().trim().is_empty());
        let count = entries
            .iter()
            .filter(|entry| entry.category == category)
            .count();
        assert_eq!(count, 8);
    }
}

#[test]
fn test_search_cheatsheet_empty_query_sorted_deterministically() {
    let entries = default_shortcut_cheatsheet();
    let first = search_shortcut_cheatsheet(&entries, None, "");
    let second = search_shortcut_cheatsheet(&entries, None, "   ");
    assert_eq!(first.len(), 48);
    assert_eq!(first, second);
    for pair in first.windows(2) {
        let ord = pair[0]
            .category
            .cmp(&pair[1].category)
            .then_with(|| pair[0].entry_id.cmp(&pair[1].entry_id));
        assert!(ord.is_le());
    }
}

#[test]
fn test_search_cheatsheet_category_filter() {
    let entries = default_shortcut_cheatsheet();
    let mixer_entries =
        search_shortcut_cheatsheet(&entries, Some(ShortcutCategory::MixerRouting), "");
    assert_eq!(mixer_entries.len(), 8);
    assert!(
        mixer_entries
            .iter()
            .all(|entry| entry.category == ShortcutCategory::MixerRouting)
    );
}

#[test]
fn test_search_cheatsheet_chinese_keywords() {
    let entries = default_shortcut_cheatsheet();
    let cases = [
        ("量化", "midi_01_quantize"),
        ("循环", "transport_03_loop_toggle"),
        ("撤销", "arrange_01_undo"),
        ("导出", "file_05_export_audio"),
    ];
    for (query, expected_top_id) in cases {
        let hits = search_shortcut_cheatsheet(&entries, None, query);
        assert!(!hits.is_empty());
        assert_eq!(hits[0].entry_id, expected_top_id);
    }
}

#[test]
fn test_search_cheatsheet_key_combos_win_and_macos() {
    let entries = default_shortcut_cheatsheet();
    let ctrl_z = search_shortcut_cheatsheet(&entries, None, "Ctrl+Z");
    assert!(!ctrl_z.is_empty());
    assert_eq!(ctrl_z[0].entry_id, "arrange_01_undo");

    let cmd_z = search_shortcut_cheatsheet(&entries, None, "cmd z");
    assert!(!cmd_z.is_empty());
    assert_eq!(cmd_z[0].entry_id, "arrange_01_undo");

    let space = search_shortcut_cheatsheet(&entries, None, "Space");
    assert!(!space.is_empty());
    assert_eq!(space[0].entry_id, "transport_01_play_stop");

    let mac_symbol = search_shortcut_cheatsheet(&entries, None, "⌘+D");
    assert!(!mac_symbol.is_empty());
    assert_eq!(mac_symbol[0].entry_id, "arrange_03_duplicate_clip");
}

#[test]
fn test_search_cheatsheet_is_deterministic_across_repeated_calls() {
    let entries = default_shortcut_cheatsheet();
    let first: Vec<&str> = search_shortcut_cheatsheet(&entries, None, "轨道")
        .into_iter()
        .map(|entry| entry.entry_id.as_str())
        .collect();
    let second: Vec<&str> = search_shortcut_cheatsheet(&entries, None, "轨道")
        .into_iter()
        .map(|entry| entry.entry_id.as_str())
        .collect();
    assert!(!first.is_empty());
    assert_eq!(first, second);
}

#[test]
fn test_search_cheatsheet_no_match_returns_empty() {
    let entries = default_shortcut_cheatsheet();
    let hits = search_shortcut_cheatsheet(&entries, None, "zzz_no_such_shortcut_999");
    assert!(hits.is_empty());
}

#[test]
fn test_search_cheatsheet_respects_category_with_query() {
    let entries = default_shortcut_cheatsheet();
    let hits = search_shortcut_cheatsheet(&entries, Some(ShortcutCategory::ProjectFile), "Ctrl+Z");
    assert!(hits.is_empty());
    let undo_hits =
        search_shortcut_cheatsheet(&entries, Some(ShortcutCategory::ArrangementEdit), "Ctrl+Z");
    assert!(!undo_hits.is_empty());
    assert_eq!(undo_hits[0].entry_id, "arrange_01_undo");
    assert!(
        undo_hits
            .iter()
            .all(|entry| entry.category == ShortcutCategory::ArrangementEdit)
    );
}
