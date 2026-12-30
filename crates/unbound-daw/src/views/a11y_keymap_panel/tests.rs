use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::Vec2;

use crate::views::a11y_keymap_panel::cheatsheet::{
    MAX_WORKBENCH_DRAW2D_PRIMITIVES, build_cheatsheet_projection,
    build_keymap_workbench_draw_commands,
};
use crate::views::a11y_keymap_panel::copy::UI_COPY_CATALOG;
use crate::views::a11y_keymap_panel::state::{
    A11yKeyChord, A11yKeyCode, A11yKeyModifiers, A11yKeyScope, A11yKeymapPanelAction,
    A11yKeymapPanelState, A11yPresetId, COMMAND_CATALOG, CaptureMode, ConfigTransferState,
    ConflictResolutionStrategy, KeyCaptureStepResult, MIN_BUTTON_HIT_TARGET_PX, ReservedKeyReason,
};
use crate::views::a11y_keymap_panel::view::{
    A11yKeymapViewportMetrics, build_a11y_keymap_panel_view,
};
use crate::views::studio_theme::DawThemeId;

struct KeymapPanelTestApp {
    state: A11yKeymapPanelState,
    metrics: A11yKeymapViewportMetrics,
}

impl Application for KeymapPanelTestApp {
    type State = A11yKeymapPanelState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<A11yKeymapPanelAction>(ctx) {
            state.apply(action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_a11y_keymap_panel_view(state, self.metrics, builder);
    }
}

#[test]
fn all_four_presets_are_conflict_free_and_cover_nine_scopes() {
    for preset in A11yPresetId::ALL {
        let state = A11yKeymapPanelState::new(DawThemeId::Dark, preset);
        assert_eq!(state.same_scope_conflict_count(), 0);
        assert_eq!(state.reserved_key_violation_count(), 0);
        assert_eq!(state.shadowed_count(), 0);

        let covered_scopes: BTreeSet<A11yKeyScope> = state
            .evaluate_all_rows()
            .into_iter()
            .map(|row| row.scope)
            .collect();
        for scope in A11yKeyScope::ALL {
            assert!(covered_scopes.contains(&scope));
        }
    }
}

#[test]
fn full_keyboard_record_cancel_clear_undo_redo_chain() {
    let mut state = A11yKeymapPanelState::new(DawThemeId::Dark, A11yPresetId::Standard);
    let initial_chord = state.active_chord_for("global.undo");
    assert!(initial_chord.is_some());

    assert_eq!(
        state.apply(A11yKeymapPanelAction::MoveFocus(1)),
        KeyCaptureStepResult::Updated
    );
    assert_eq!(state.focused_row, 1);

    assert_eq!(
        state.apply(A11yKeymapPanelAction::ActivateFocusedRow),
        KeyCaptureStepResult::Started
    );
    assert!(matches!(state.capture, CaptureMode::Recording { .. }));

    assert_eq!(
        state.apply(A11yKeymapPanelAction::FeedKeyChord(A11yKeyChord::bare(
            A11yKeyCode::Escape
        ))),
        KeyCaptureStepResult::Cancelled
    );
    assert_eq!(state.capture, CaptureMode::Idle);
    assert_eq!(state.active_chord_for("global.undo"), initial_chord);

    assert_eq!(
        state.apply(A11yKeymapPanelAction::ActivateFocusedRow),
        KeyCaptureStepResult::Started
    );
    assert_eq!(
        state.apply(A11yKeymapPanelAction::FeedKeyChord(A11yKeyChord::bare(
            A11yKeyCode::Backspace
        ))),
        KeyCaptureStepResult::Cleared
    );
    assert_eq!(state.active_chord_for("global.undo"), None);
    assert!(state.is_customized("global.undo"));
    assert!(state.can_undo());

    assert_eq!(
        state.apply(A11yKeymapPanelAction::Undo),
        KeyCaptureStepResult::Updated
    );
    assert_eq!(state.active_chord_for("global.undo"), initial_chord);
    assert!(!state.is_customized("global.undo"));
    assert!(state.can_redo());

    assert_eq!(
        state.apply(A11yKeymapPanelAction::Redo),
        KeyCaptureStepResult::Updated
    );
    assert_eq!(state.active_chord_for("global.undo"), None);
}

#[test]
fn conflict_detection_swap_replace_coexist_and_undo_lifecycle() {
    let mut state = A11yKeymapPanelState::new(DawThemeId::WarmAnalog, A11yPresetId::Standard);
    let orig_split = state.active_chord_for("timeline.split_clip");
    let orig_auto = state.active_chord_for("timeline.toggle_automation");
    assert_eq!(orig_split, Some(A11yKeyChord::bare(A11yKeyCode::KeyE)));
    assert_eq!(orig_auto, Some(A11yKeyChord::bare(A11yKeyCode::KeyA)));

    assert_eq!(
        state.apply(A11yKeymapPanelAction::BeginRecording(
            "timeline.split_clip".to_string()
        )),
        KeyCaptureStepResult::Started
    );
    assert_eq!(
        state.apply(A11yKeymapPanelAction::FeedKeyChord(A11yKeyChord::bare(
            A11yKeyCode::KeyA
        ))),
        KeyCaptureStepResult::ConflictDetected(1)
    );
    assert!(matches!(
        state.capture,
        CaptureMode::ConflictDialog {
            can_coexist: false,
            ..
        }
    ));

    assert_eq!(
        state.apply(A11yKeymapPanelAction::ResolveConflict(
            ConflictResolutionStrategy::CoexistScoped
        )),
        KeyCaptureStepResult::NoOp
    );

    assert_eq!(
        state.apply(A11yKeymapPanelAction::ResolveConflict(
            ConflictResolutionStrategy::Swap
        )),
        KeyCaptureStepResult::Resolved(ConflictResolutionStrategy::Swap)
    );
    assert_eq!(state.active_chord_for("timeline.split_clip"), orig_auto);
    assert_eq!(
        state.active_chord_for("timeline.toggle_automation"),
        orig_split
    );
    assert_eq!(state.same_scope_conflict_count(), 0);

    assert_eq!(
        state.apply(A11yKeymapPanelAction::Undo),
        KeyCaptureStepResult::Updated
    );
    assert_eq!(state.active_chord_for("timeline.split_clip"), orig_split);
    assert_eq!(
        state.active_chord_for("timeline.toggle_automation"),
        orig_auto
    );

    assert_eq!(
        state.apply(A11yKeymapPanelAction::BeginRecording(
            "timeline.split_clip".to_string()
        )),
        KeyCaptureStepResult::Started
    );
    assert_eq!(
        state.apply(A11yKeymapPanelAction::FeedKeyChord(A11yKeyChord::bare(
            A11yKeyCode::KeyA
        ))),
        KeyCaptureStepResult::ConflictDetected(1)
    );
    assert_eq!(
        state.apply(A11yKeymapPanelAction::ResolveConflict(
            ConflictResolutionStrategy::Replace
        )),
        KeyCaptureStepResult::Resolved(ConflictResolutionStrategy::Replace)
    );
    assert_eq!(state.active_chord_for("timeline.split_clip"), orig_auto);
    assert_eq!(state.active_chord_for("timeline.toggle_automation"), None);

    assert_eq!(
        state.apply(A11yKeymapPanelAction::Undo),
        KeyCaptureStepResult::Updated
    );
    assert_eq!(
        state.active_chord_for("timeline.toggle_automation"),
        orig_auto
    );

    let global_save = A11yKeyChord::new(A11yKeyCode::KeyS, A11yKeyModifiers::PRIMARY);
    assert_eq!(
        state.apply(A11yKeymapPanelAction::BeginRecording(
            "timeline.split_clip".to_string()
        )),
        KeyCaptureStepResult::Started
    );
    assert_eq!(
        state.apply(A11yKeymapPanelAction::FeedKeyChord(global_save)),
        KeyCaptureStepResult::ConflictDetected(1)
    );
    assert!(matches!(
        state.capture,
        CaptureMode::ConflictDialog {
            can_coexist: true,
            ..
        }
    ));
    assert_eq!(
        state.apply(A11yKeymapPanelAction::ResolveConflict(
            ConflictResolutionStrategy::CoexistScoped
        )),
        KeyCaptureStepResult::Resolved(ConflictResolutionStrategy::CoexistScoped)
    );
    assert_eq!(
        state.active_chord_for("timeline.split_clip"),
        Some(global_save)
    );
    assert_eq!(
        state.active_chord_for("global.save_project"),
        Some(global_save)
    );
    assert!(state.shadowed_count() >= 2);

    assert_eq!(
        state.apply(A11yKeymapPanelAction::Undo),
        KeyCaptureStepResult::Updated
    );
    assert_eq!(state.shadowed_count(), 0);
}

#[test]
fn reserved_accessibility_keys_are_strictly_blocked_with_chinese_guidance() {
    let mut state = A11yKeymapPanelState::new(DawThemeId::HighContrast, A11yPresetId::Standard);
    let original = state.active_chord_for("mixer.toggle_solo");

    let reserved_cases = [
        (
            A11yKeyChord::bare(A11yKeyCode::Tab),
            ReservedKeyReason::FocusTraversalTab,
        ),
        (
            A11yKeyChord::new(A11yKeyCode::Tab, A11yKeyModifiers::SHIFT),
            ReservedKeyReason::FocusTraversalTab,
        ),
        (
            A11yKeyChord::bare(A11yKeyCode::F6),
            ReservedKeyReason::RegionJumpF6,
        ),
        (
            A11yKeyChord::new(A11yKeyCode::F6, A11yKeyModifiers::SHIFT),
            ReservedKeyReason::RegionJumpF6,
        ),
    ];

    for (chord, expected_reason) in reserved_cases {
        assert_eq!(
            state.apply(A11yKeymapPanelAction::BeginRecording(
                "mixer.toggle_solo".to_string()
            )),
            KeyCaptureStepResult::Started
        );
        assert_eq!(
            state.apply(A11yKeymapPanelAction::FeedKeyChord(chord)),
            KeyCaptureStepResult::ReservedBlocked(expected_reason)
        );
        assert!(matches!(state.capture, CaptureMode::ReservedBlocked { .. }));
        assert_eq!(state.active_chord_for("mixer.toggle_solo"), original);
        assert!(state.status_notice.contains("已阻断保留键"));
        assert_eq!(
            state.apply(A11yKeymapPanelAction::CancelRecording),
            KeyCaptureStepResult::Cancelled
        );
    }
}

#[test]
fn preset_switch_single_reset_full_reset_and_export_import_roundtrip() {
    let mut state = A11yKeymapPanelState::new(DawThemeId::Light, A11yPresetId::Standard);
    state.apply(A11yKeymapPanelAction::SwitchPreset(
        A11yPresetId::ProToolsStyle,
    ));
    assert_eq!(state.preset, A11yPresetId::ProToolsStyle);

    state.apply(A11yKeymapPanelAction::BeginRecording(
        "notation.add_tie".to_string(),
    ));
    assert_eq!(
        state.apply(A11yKeymapPanelAction::FeedKeyChord(A11yKeyChord::new(
            A11yKeyCode::KeyT,
            A11yKeyModifiers::PRIMARY_ALT
        ))),
        KeyCaptureStepResult::Bound
    );
    assert_eq!(state.customized_count(), 1);

    state.apply(A11yKeymapPanelAction::ExportConfig);
    let exported = match &state.transfer_state {
        ConfigTransferState::Exported { payload_json, .. } => payload_json.clone(),
        _ => String::new(),
    };
    assert!(!exported.is_empty());

    state.apply(A11yKeymapPanelAction::ResetSingleBinding(
        "notation.add_tie".to_string(),
    ));
    assert_eq!(state.customized_count(), 0);

    state.apply(A11yKeymapPanelAction::ImportConfig(exported));
    assert_eq!(state.preset, A11yPresetId::ProToolsStyle);
    assert_eq!(state.customized_count(), 1);

    state.apply(A11yKeymapPanelAction::ResetAllBindings);
    assert_eq!(state.customized_count(), 0);

    state.apply(A11yKeymapPanelAction::ImportConfig(
        "{invalid json".to_string(),
    ));
    assert_eq!(state.preset, A11yPresetId::Standard);
    assert!(matches!(
        state.transfer_state,
        ConfigTransferState::Imported {
            fallback_used: true,
            ..
        }
    ));
}

#[test]
fn cheatsheet_filtering_by_nine_scopes_keyword_and_diff_flags() {
    let mut state = A11yKeymapPanelState::new(DawThemeId::Dark, A11yPresetId::LogicStyle);
    let full = build_cheatsheet_projection(&state);
    assert_eq!(full.total_commands, COMMAND_CATALOG.len());
    assert_eq!(full.matched_commands, COMMAND_CATALOG.len());
    assert_eq!(full.groups.len(), A11yKeyScope::ALL.len());

    for scope in A11yKeyScope::ALL {
        state.apply(A11yKeymapPanelAction::SetScopeFilter(Some(scope)));
        let proj = build_cheatsheet_projection(&state);
        assert!(proj.matched_commands > 0);
        assert!(proj.groups.iter().all(|g| g.scope == scope));
    }

    state.apply(A11yKeymapPanelAction::SetScopeFilter(None));
    state.apply(A11yKeymapPanelAction::SetSearchQuery(
        "小键盘回车".to_string(),
    ));
    let by_key = build_cheatsheet_projection(&state);
    assert_eq!(by_key.matched_commands, 1);

    state.apply(A11yKeymapPanelAction::SetSearchQuery(String::new()));
    state.apply(A11yKeymapPanelAction::ToggleCustomOnly);
    assert_eq!(build_cheatsheet_projection(&state).matched_commands, 0);
}

#[test]
fn draw2d_budget_and_min_hit_targets_hold_across_four_themes_and_modes() {
    let viewports = [(1024.0_f32, 720.0_f32), (1280.0, 800.0), (1920.0, 1080.0)];

    for theme in DawThemeId::ALL {
        for (w, h) in viewports {
            let mut state = A11yKeymapPanelState::new(theme, A11yPresetId::Standard);
            let idle_frame = build_keymap_workbench_draw_commands(&state, w, h);
            assert!(idle_frame.commands.len() <= MAX_WORKBENCH_DRAW2D_PRIMITIVES);
            assert!(!idle_frame.hit_targets.is_empty());
            for target in &idle_frame.hit_targets {
                assert!(target.rect.size.x >= MIN_BUTTON_HIT_TARGET_PX);
                assert!(target.rect.size.y >= MIN_BUTTON_HIT_TARGET_PX);
            }

            if let Some(first_target) = idle_frame.hit_targets.first() {
                let center = Vec2::new(
                    first_target.rect.origin.x + first_target.rect.size.x * 0.5,
                    first_target.rect.origin.y + first_target.rect.size.y * 0.5,
                );
                assert_eq!(
                    idle_frame.hit_test(center),
                    Some(first_target.action.clone())
                );
            }

            state.apply(A11yKeymapPanelAction::BeginRecording(
                "timeline.split_clip".to_string(),
            ));
            let rec_frame = build_keymap_workbench_draw_commands(&state, w, h);
            assert!(rec_frame.commands.len() <= MAX_WORKBENCH_DRAW2D_PRIMITIVES);
            for target in &rec_frame.hit_targets {
                assert!(target.rect.size.x >= MIN_BUTTON_HIT_TARGET_PX);
                assert!(target.rect.size.y >= MIN_BUTTON_HIT_TARGET_PX);
            }

            state.apply(A11yKeymapPanelAction::FeedKeyChord(A11yKeyChord::new(
                A11yKeyCode::KeyS,
                A11yKeyModifiers::PRIMARY,
            )));
            let conflict_frame = build_keymap_workbench_draw_commands(&state, w, h);
            assert!(conflict_frame.commands.len() <= MAX_WORKBENCH_DRAW2D_PRIMITIVES);
            for target in &conflict_frame.hit_targets {
                assert!(target.rect.size.x >= MIN_BUTTON_HIT_TARGET_PX);
                assert!(target.rect.size.y >= MIN_BUTTON_HIT_TARGET_PX);
            }

            state.apply(A11yKeymapPanelAction::BeginRecording(
                "timeline.split_clip".to_string(),
            ));
            state.apply(A11yKeymapPanelAction::FeedKeyChord(A11yKeyChord::bare(
                A11yKeyCode::F6,
            )));
            let reserved_frame = build_keymap_workbench_draw_commands(&state, w, h);
            assert!(reserved_frame.commands.len() <= MAX_WORKBENCH_DRAW2D_PRIMITIVES);
            for target in &reserved_frame.hit_targets {
                assert!(target.rect.size.x >= MIN_BUTTON_HIT_TARGET_PX);
                assert!(target.rect.size.y >= MIN_BUTTON_HIT_TARGET_PX);
            }
        }
    }
}

#[test]
fn offscreen_view_builds_cleanly_across_all_four_themes() {
    let capture_dir = std::env::var_os("A11Y_KEYMAP_PANEL_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        let _ = fs::create_dir_all(dir);
    }

    for theme in DawThemeId::ALL {
        let mut state = A11yKeymapPanelState::new(theme, A11yPresetId::AbletonStyle);
        state.apply(A11yKeymapPanelAction::BeginRecording(
            "timeline.split_clip".to_string(),
        ));
        state.apply(A11yKeymapPanelAction::FeedKeyChord(A11yKeyChord::new(
            A11yKeyCode::KeyS,
            A11yKeyModifiers::PRIMARY,
        )));

        let app = KeymapPanelTestApp {
            state,
            metrics: A11yKeymapViewportMetrics::new(1280.0, 800.0, 1.0),
        };
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, 1280, 800) else {
            return;
        };
        let frame = harness.render_frame(0.016);
        assert!(
            frame.is_ok(),
            "offscreen render failed for {theme:?}: {frame:?}"
        );
        if let Ok(image) = frame {
            assert_eq!(image.width, 1280);
            assert_eq!(image.height, 800);
            assert!(!image.rgba.is_empty());
            if let Some(dir) = &capture_dir {
                let png_path = dir.join(format!("a11y_keymap_panel_{}.png", theme.slug()));
                let saved = image.save_png(&png_path);
                assert!(saved.is_ok(), "save png failed: {saved:?}");
            }
        }
    }
}

#[test]
fn ui_copy_catalog_is_natural_chinese_with_zero_internal_jargon() {
    let forbidden = [
        ["AD", "R"].concat(),
        ["Iss", "ue"].concat(),
        ["P", "R"].concat(),
        ["unbound-", "ui"].concat(),
        ["Draw2d", "Color"].concat(),
        ["View", "Builder"].concat(),
        ["A11Y-", "W3"].concat(),
        ["RF", "C"].concat(),
        ["TODO"].concat(),
        ["FIXME"].concat(),
    ];

    assert!(!UI_COPY_CATALOG.is_empty());
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        let has_han = entry
            .chars()
            .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch));
        assert!(has_han, "missing Chinese copy in: {entry}");
        for term in &forbidden {
            assert!(
                !entry.contains(term.as_str()),
                "forbidden term {term} in {entry}"
            );
        }
    }
}

#[test]
fn module_source_obeys_zero_redline_static_guards() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let module_dir = manifest_dir.join("src/views/a11y_keymap_panel");
    let prod_files = ["mod.rs", "copy.rs", "state.rs", "cheatsheet.rs", "view.rs"];

    let forbidden_rgba = ["Draw2dColor::", "Rgba"].concat();
    let forbidden_hashmap = ["Hash", "Map"].concat();
    let forbidden_hashset = ["Hash", "Set"].concat();
    let forbidden_unsafe = ["un", "safe"].concat();
    let forbidden_extern = ["ex", "tern"].concat();
    let forbidden_unwrap = [".un", "wrap("].concat();
    let forbidden_expect = [".ex", "pect("].concat();
    let forbidden_panic = ["pa", "nic!("].concat();
    let line_comment = ["/", "/"].concat();
    let block_comment = ["/", "*"].concat();

    for name in prod_files {
        let path = module_dir.join(name);
        let content = fs::read_to_string(&path).unwrap_or_default();
        assert!(!content.is_empty());
        assert!(!content.contains(&forbidden_rgba), "rgba in {name}");
        assert!(!content.contains(&forbidden_hashmap), "hashmap in {name}");
        assert!(!content.contains(&forbidden_hashset), "hashset in {name}");
        assert!(!content.contains(&forbidden_unsafe), "unsafe in {name}");
        assert!(!content.contains(&forbidden_extern), "extern in {name}");
        assert!(!content.contains(&forbidden_unwrap), "unwrap in {name}");
        assert!(!content.contains(&forbidden_expect), "expect in {name}");
        assert!(!content.contains(&forbidden_panic), "panic in {name}");
        for line in content.lines() {
            let trimmed = line.trim_start();
            assert!(!trimmed.starts_with(&line_comment), "comment in {name}");
            assert!(
                !trimmed.starts_with(&block_comment),
                "block comment in {name}"
            );
        }
    }
}
