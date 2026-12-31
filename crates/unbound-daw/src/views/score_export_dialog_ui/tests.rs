use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::score_export_dialog_ui::copy::{
    COPY_BTN_CANCEL_EXPORT, COPY_BTN_EXPORT_SCORE, COPY_DIALOG_TITLE, COPY_PREFLIGHT_PASSED,
    COPY_PREFLIGHT_WARNING, COPY_SECTION_FORMAT, COPY_SECTION_ORIENTATION, COPY_SECTION_PAPER,
    COPY_TOGGLE_BATCH_PARTS, UI_COPY_CATALOG, format_label, format_progress_percent, paper_label,
};
use crate::views::score_export_dialog_ui::render::{
    build_score_export_dialog_commands, build_score_export_dialog_commands_with_report,
    handle_score_export_dialog_pointer_event,
};
use crate::views::score_export_dialog_ui::state::{
    ExportPreflightItem, ExportPreflightSeverity, MAX_COMBINED_SCORE_EXPORT_PRIMITIVES,
    MAX_EXPORT_DIALOG_DRAW2D_PRIMITIVES, REF_SCORE_PREVIEW_BUDGET_PRIMITIVES,
    ScoreExportDialogAction, ScoreExportDialogLayout, ScoreExportDialogState,
    apply_score_export_dialog_action, clamp_progress_ratio,
};
use crate::views::studio_theme::ssot::DawThemeId;

fn assert_no_hardcoded_rgba_in_commands(cmds: &[Draw2dCommand]) {
    let forbidden_prefix = concat!("Rg", "ba(");
    for cmd in cmds {
        match cmd {
            Draw2dCommand::Rect { fill, stroke, .. }
            | Draw2dCommand::RoundedRect { fill, stroke, .. } => {
                assert!(!format!("{fill:?}").starts_with(forbidden_prefix));
                assert!(!format!("{stroke:?}").starts_with(forbidden_prefix));
            }
            Draw2dCommand::Text { color, .. } => {
                assert!(!format!("{color:?}").starts_with(forbidden_prefix));
            }
            _ => {}
        }
    }
}

#[test]
fn ui_copy_catalog_contains_required_chinese_strings() {
    let required = [
        COPY_DIALOG_TITLE,
        COPY_SECTION_FORMAT,
        COPY_SECTION_PAPER,
        COPY_SECTION_ORIENTATION,
        COPY_BTN_EXPORT_SCORE,
        COPY_TOGGLE_BATCH_PARTS,
        COPY_PREFLIGHT_PASSED,
        COPY_PREFLIGHT_WARNING,
        COPY_BTN_CANCEL_EXPORT,
    ];
    for needle in required {
        assert!(UI_COPY_CATALOG.contains(&needle));
    }
}

#[test]
fn ui_copy_catalog_is_100_percent_simplified_chinese_without_ascii_letters() {
    assert!(!UI_COPY_CATALOG.is_empty());
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(entry.chars().all(|ch| !ch.is_ascii_alphabetic()));
    }
}

#[test]
fn all_four_daw_themes_render_without_rgba_and_within_budget() {
    let state = ScoreExportDialogState::default();
    let viewport = Vec2::new(920.0, 560.0);
    for theme_id in DawThemeId::ALL {
        let (cmds, report) =
            build_score_export_dialog_commands_with_report(&state, viewport, theme_id);
        assert!(report.within_budget);
        assert!(report.primitives_emitted > 0);
        assert!(report.primitives_emitted <= MAX_EXPORT_DIALOG_DRAW2D_PRIMITIVES);
        assert_eq!(cmds.len(), report.primitives_emitted);
        assert_no_hardcoded_rgba_in_commands(&cmds);
    }
}

#[test]
fn combined_w4_and_w5_budget_stays_within_2400_limit() {
    let combined = REF_SCORE_PREVIEW_BUDGET_PRIMITIVES + MAX_EXPORT_DIALOG_DRAW2D_PRIMITIVES;
    assert_eq!(combined, 2100);
    assert!(combined <= MAX_COMBINED_SCORE_EXPORT_PRIMITIVES);
}

#[test]
fn progress_ratio_is_clamped_to_unit_interval_and_sanitizes_non_finite() {
    assert_eq!(clamp_progress_ratio(-0.5), 0.0);
    assert_eq!(clamp_progress_ratio(0.42), 0.42);
    assert_eq!(clamp_progress_ratio(1.8), 1.0);
    assert_eq!(clamp_progress_ratio(f32::NAN), 0.0);
    assert_eq!(clamp_progress_ratio(f32::INFINITY), 0.0);
    assert_eq!(clamp_progress_ratio(f32::NEG_INFINITY), 0.0);

    let mut state = ScoreExportDialogState::default();
    state.set_progress_ratio(2.5);
    assert_eq!(state.clamped_progress(), 1.0);
    state.set_progress_ratio(-3.0);
    assert_eq!(state.clamped_progress(), 0.0);
    assert_eq!(format_progress_percent(0.75), "75%");
}

#[test]
fn transparent_strokes_use_token_none() {
    let mut state = ScoreExportDialogState::default();
    state.set_progress_ratio(0.6);
    let cmds =
        build_score_export_dialog_commands(&state, Vec2::new(920.0, 560.0), DawThemeId::Dark);
    let has_token_none = cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Rect { stroke, .. } | Draw2dCommand::RoundedRect { stroke, .. } => {
            matches!(stroke, Draw2dColor::Token(Token::NONE))
        }
        _ => false,
    });
    assert!(has_token_none);
}

#[test]
fn preflight_summary_switches_severity_and_blocks_on_error() {
    let mut state = ScoreExportDialogState {
        selected_format_index: 0,
        selected_paper_index: 0,
        landscape: false,
        include_full_score: true,
        batch_export_parts: false,
        export_progress_ratio: 0.0,
        preflight_items: vec![ExportPreflightItem {
            code: String::from("PRE-100"),
            severity: ExportPreflightSeverity::Passed,
            message_zh: String::from("检查通过"),
        }],
    };
    assert_eq!(
        state.preflight_summary().overall_severity(),
        ExportPreflightSeverity::Passed
    );
    assert!(state.can_start_export());

    state.preflight_items.push(ExportPreflightItem {
        code: String::from("PRE-200"),
        severity: ExportPreflightSeverity::Warning,
        message_zh: String::from("存在轻度告警"),
    });
    assert_eq!(
        state.preflight_summary().overall_severity(),
        ExportPreflightSeverity::Warning
    );
    assert!(state.can_start_export());

    state.preflight_items.push(ExportPreflightItem {
        code: String::from("PRE-300"),
        severity: ExportPreflightSeverity::Error,
        message_zh: String::from("存在阻断错误"),
    });
    assert_eq!(
        state.preflight_summary().overall_severity(),
        ExportPreflightSeverity::Error
    );
    assert!(!state.can_start_export());
}

#[test]
fn actions_update_format_paper_orientation_and_scope() {
    let mut state = ScoreExportDialogState::default();
    apply_score_export_dialog_action(&mut state, &ScoreExportDialogAction::SelectFormat(99));
    assert_eq!(state.selected_format_index, 2);
    apply_score_export_dialog_action(&mut state, &ScoreExportDialogAction::SelectPaper(99));
    assert_eq!(state.selected_paper_index, 4);
    apply_score_export_dialog_action(&mut state, &ScoreExportDialogAction::ToggleLandscape);
    assert!(state.landscape);
    apply_score_export_dialog_action(
        &mut state,
        &ScoreExportDialogAction::ToggleBatchExportParts,
    );
    assert!(state.batch_export_parts);
    apply_score_export_dialog_action(
        &mut state,
        &ScoreExportDialogAction::ToggleIncludeFullScore,
    );
    assert!(!state.include_full_score);
    assert!(state.can_start_export());
    apply_score_export_dialog_action(
        &mut state,
        &ScoreExportDialogAction::ToggleBatchExportParts,
    );
    assert!(!state.can_start_export());
}

#[test]
fn cancel_export_resets_progress_and_start_sets_initial_progress() {
    let mut state = ScoreExportDialogState::default();
    apply_score_export_dialog_action(&mut state, &ScoreExportDialogAction::StartExport);
    assert!(state.export_progress_ratio > 0.0);
    apply_score_export_dialog_action(&mut state, &ScoreExportDialogAction::SetProgress(0.85));
    assert_eq!(state.export_progress_ratio, 0.85);
    apply_score_export_dialog_action(&mut state, &ScoreExportDialogAction::CancelExport);
    assert_eq!(state.export_progress_ratio, 0.0);
}

#[test]
fn pointer_hit_test_dispatches_expected_actions() {
    let viewport = Vec2::new(920.0, 560.0);
    let layout = ScoreExportDialogLayout::compute(Rect::new(0.0, 0.0, viewport.x, viewport.y));
    let fmt_center = [
        layout.format_rects[0].origin.x + 12.0,
        layout.format_rects[0].origin.y + 12.0,
    ];
    assert_eq!(
        handle_score_export_dialog_pointer_event(viewport, fmt_center, true),
        Some(ScoreExportDialogAction::SelectFormat(0))
    );
    assert_eq!(
        handle_score_export_dialog_pointer_event(viewport, fmt_center, false),
        None
    );
    let cancel_center = [
        layout.cancel_button_rect.origin.x + 12.0,
        layout.cancel_button_rect.origin.y + 12.0,
    ];
    assert_eq!(
        handle_score_export_dialog_pointer_event(viewport, cancel_center, true),
        Some(ScoreExportDialogAction::CancelExport)
    );
    let export_center = [
        layout.export_button_rect.origin.x + 12.0,
        layout.export_button_rect.origin.y + 12.0,
    ];
    assert_eq!(
        handle_score_export_dialog_pointer_event(viewport, export_center, true),
        Some(ScoreExportDialogAction::StartExport)
    );
}

#[test]
fn format_and_paper_label_helpers_wrap_safely() {
    assert!(!format_label(0).is_empty());
    assert!(!format_label(100).is_empty());
    assert!(!paper_label(0).is_empty());
    assert!(!paper_label(99).is_empty());
}

#[test]
fn empty_preflight_list_renders_cleanly_within_budget() {
    let mut state = ScoreExportDialogState::default();
    state.preflight_items.clear();
    let (cmds, report) = build_score_export_dialog_commands_with_report(
        &state,
        Vec2::new(720.0, 480.0),
        DawThemeId::HighContrast,
    );
    assert!(report.within_budget);
    assert!(!cmds.is_empty());
    assert_no_hardcoded_rgba_in_commands(&cmds);
}

#[test]
fn large_preflight_list_caps_visible_rows_and_stays_under_budget() {
    let mut state = ScoreExportDialogState::default();
    state.preflight_items = (0..30)
        .map(|i| ExportPreflightItem {
            code: format!("PRE-{i:03}"),
            severity: if i % 3 == 0 {
                ExportPreflightSeverity::Passed
            } else if i % 3 == 1 {
                ExportPreflightSeverity::Warning
            } else {
                ExportPreflightSeverity::Error
            },
            message_zh: format!("预检条目编号 {i}"),
        })
        .collect();
    let (_, report) = build_score_export_dialog_commands_with_report(
        &state,
        Vec2::new(1024.0, 768.0),
        DawThemeId::WarmAnalog,
    );
    assert!(report.within_budget);
    assert!(report.primitives_emitted <= MAX_EXPORT_DIALOG_DRAW2D_PRIMITIVES);
}

#[test]
fn non_finite_viewport_dimensions_fall_back_safely() {
    let state = ScoreExportDialogState::default();
    let (cmds, report) = build_score_export_dialog_commands_with_report(
        &state,
        Vec2::new(f32::NAN, f32::INFINITY),
        DawThemeId::Light,
    );
    assert!(report.within_budget);
    assert!(!cmds.is_empty());
    assert_no_hardcoded_rgba_in_commands(&cmds);
}
