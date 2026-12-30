use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

mod views {
    pub use unbound_daw::views::studio_theme;

    #[path = "../src/views/score_export_dialog_ui/mod.rs"]
    pub mod score_export_dialog_ui;
}

use views::score_export_dialog_ui::copy::{
    COPY_BTN_CANCEL_EXPORT, COPY_BTN_EXPORT_SCORE, COPY_DIALOG_SUBTITLE, COPY_DIALOG_TITLE,
    COPY_HINT_EXPORT_BLOCKED, COPY_HINT_EXPORT_DONE, COPY_HINT_EXPORT_READY,
    COPY_HINT_EXPORT_RUNNING, COPY_PREFLIGHT_EMPTY, COPY_PREFLIGHT_ERROR, COPY_PREFLIGHT_PASSED,
    COPY_PREFLIGHT_WARNING, COPY_SECTION_FORMAT, COPY_SECTION_ORIENTATION, COPY_SECTION_PAPER,
    COPY_SECTION_PREFLIGHT, COPY_SECTION_PROGRESS, COPY_SECTION_SCOPE, COPY_TOGGLE_BATCH_PARTS,
    COPY_TOGGLE_FULL_SCORE, format_label, format_progress_percent, paper_label,
};
use views::score_export_dialog_ui::{
    ExportPreflightItem, ExportPreflightSeverity, FORMAT_OPTION_COUNT,
    KEY_SCORE_EXPORT_DIALOG_CANVAS, KEY_SCORE_EXPORT_DIALOG_ROOT,
    MAX_COMBINED_SCORE_EXPORT_PRIMITIVES, MAX_EXPORT_DIALOG_DRAW2D_PRIMITIVES,
    MAX_VISIBLE_PREFLIGHT_ROWS, PAPER_OPTION_COUNT, REF_SCORE_PREVIEW_BUDGET_PRIMITIVES,
    ScoreExportDialogAction, ScoreExportDialogLayout, ScoreExportDialogState, UI_COPY_CATALOG,
    apply_score_export_dialog_action, build_score_export_dialog_commands,
    build_score_export_dialog_commands_with_report, clamp_progress_ratio,
    handle_score_export_dialog_pointer_event,
};
use views::studio_theme::ssot::DawThemeId;

fn assert_no_hardcoded_rgba(cmds: &[Draw2dCommand]) {
    let forbidden = concat!("Rg", "ba(");
    for cmd in cmds {
        match cmd {
            Draw2dCommand::Rect { fill, stroke, .. }
            | Draw2dCommand::RoundedRect { fill, stroke, .. } => {
                assert!(!format!("{fill:?}").starts_with(forbidden));
                assert!(!format!("{stroke:?}").starts_with(forbidden));
            }
            Draw2dCommand::Text { color, .. } => {
                assert!(!format!("{color:?}").starts_with(forbidden));
            }
            _ => {}
        }
    }
}

fn color_signature(cmds: &[Draw2dCommand]) -> Vec<String> {
    let mut sig = Vec::new();
    for cmd in cmds {
        match cmd {
            Draw2dCommand::Rect { fill, stroke, .. }
            | Draw2dCommand::RoundedRect { fill, stroke, .. } => {
                sig.push(format!("{fill:?}|{stroke:?}"));
            }
            Draw2dCommand::Text { color, .. } => {
                sig.push(format!("{color:?}"));
            }
            _ => {}
        }
    }
    sig
}

fn rect_center(rect: Rect) -> [f32; 2] {
    [
        rect.origin.x + rect.size.x * 0.5,
        rect.origin.y + rect.size.y * 0.5,
    ]
}

fn is_cjk_ideograph(ch: char) -> bool {
    ('\u{4E00}'..='\u{9FFF}').contains(&ch)
}

#[test]
fn keys_are_distinct_and_nonzero() {
    assert_ne!(KEY_SCORE_EXPORT_DIALOG_ROOT, 0);
    assert_ne!(KEY_SCORE_EXPORT_DIALOG_CANVAS, 0);
    assert_ne!(KEY_SCORE_EXPORT_DIALOG_ROOT, KEY_SCORE_EXPORT_DIALOG_CANVAS);
}

#[test]
fn all_four_themes_produce_distinct_color_signatures_within_budget() {
    let state = ScoreExportDialogState::default();
    let viewport = Vec2::new(920.0, 560.0);
    let mut signatures: Vec<(DawThemeId, Vec<String>)> = Vec::with_capacity(DawThemeId::ALL.len());

    for theme_id in DawThemeId::ALL {
        let (cmds, report) =
            build_score_export_dialog_commands_with_report(&state, viewport, theme_id);
        assert!(report.within_budget);
        assert!(report.primitives_emitted > 0);
        assert!(report.primitives_emitted <= MAX_EXPORT_DIALOG_DRAW2D_PRIMITIVES);
        assert_eq!(cmds.len(), report.primitives_emitted);
        assert_no_hardcoded_rgba(&cmds);
        signatures.push((theme_id, color_signature(&cmds)));
    }

    assert_eq!(signatures.len(), 4);
    for i in 0..signatures.len() {
        for j in (i + 1)..signatures.len() {
            assert_ne!(
                signatures[i].1, signatures[j].1,
                "themes {:?} and {:?} should emit distinct colors",
                signatures[i].0, signatures[j].0
            );
        }
    }
}

#[test]
fn single_frame_primitives_stay_within_950_across_states() {
    assert_eq!(MAX_EXPORT_DIALOG_DRAW2D_PRIMITIVES, 950);
    assert!(
        REF_SCORE_PREVIEW_BUDGET_PRIMITIVES + MAX_EXPORT_DIALOG_DRAW2D_PRIMITIVES
            <= MAX_COMBINED_SCORE_EXPORT_PRIMITIVES
    );

    let viewport = Vec2::new(1280.0, 720.0);
    let mut empty_state = ScoreExportDialogState::default();
    empty_state.preflight_items.clear();

    let mut active_state = ScoreExportDialogState::default();
    active_state.include_full_score = true;
    active_state.batch_export_parts = true;
    active_state.set_progress_ratio(0.5);

    let mut done_state = ScoreExportDialogState::default();
    done_state.set_progress_ratio(1.0);

    let mut crowded_state = ScoreExportDialogState::default();
    crowded_state.preflight_items = (0..50)
        .map(|idx| ExportPreflightItem {
            code: format!("PRE-{idx:03}"),
            severity: match idx % 3 {
                0 => ExportPreflightSeverity::Passed,
                1 => ExportPreflightSeverity::Warning,
                _ => ExportPreflightSeverity::Error,
            },
            message_zh: format!("预检条目编号 {idx}"),
        })
        .collect();
    assert!(crowded_state.preflight_items.len() > MAX_VISIBLE_PREFLIGHT_ROWS);

    for state in [&empty_state, &active_state, &done_state, &crowded_state] {
        for theme_id in DawThemeId::ALL {
            let (cmds, report) =
                build_score_export_dialog_commands_with_report(state, viewport, theme_id);
            assert!(report.within_budget);
            assert!(report.primitives_emitted <= 950);
            assert_eq!(cmds.len(), report.primitives_emitted);
            assert_no_hardcoded_rgba(&cmds);
        }
    }

    let progress_cmds =
        build_score_export_dialog_commands(&active_state, viewport, DawThemeId::Dark);
    let has_transparent_token = progress_cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Rect { stroke, .. } | Draw2dCommand::RoundedRect { stroke, .. } => {
            matches!(stroke, Draw2dColor::Token(Token::NONE))
        }
        _ => false,
    });
    assert!(has_transparent_token);
}

#[test]
fn non_finite_viewport_and_progress_fall_back_safely() {
    let state = ScoreExportDialogState::default();
    let viewports = [
        Vec2::new(f32::NAN, f32::INFINITY),
        Vec2::new(f32::NEG_INFINITY, f32::NAN),
        Vec2::new(f32::INFINITY, 560.0),
        Vec2::new(920.0, f32::NEG_INFINITY),
        Vec2::new(-100.0, 0.0),
    ];

    for viewport in viewports {
        for theme_id in DawThemeId::ALL {
            let (cmds, report) =
                build_score_export_dialog_commands_with_report(&state, viewport, theme_id);
            assert!(report.within_budget);
            assert!(!cmds.is_empty());
            assert!(report.primitives_emitted <= MAX_EXPORT_DIALOG_DRAW2D_PRIMITIVES);
            assert_no_hardcoded_rgba(&cmds);
        }
    }

    assert_eq!(clamp_progress_ratio(f32::NAN), 0.0);
    assert_eq!(clamp_progress_ratio(f32::INFINITY), 0.0);
    assert_eq!(clamp_progress_ratio(f32::NEG_INFINITY), 0.0);
    assert_eq!(clamp_progress_ratio(-0.25), 0.0);
    assert_eq!(clamp_progress_ratio(1.75), 1.0);
    assert_eq!(format_progress_percent(f32::NAN), "0%");
    assert_eq!(format_progress_percent(f32::INFINITY), "0%");
    assert_eq!(format_progress_percent(1.0), "100%");
}

#[test]
fn ui_copy_catalog_is_valid_simplified_chinese() {
    assert_eq!(UI_COPY_CATALOG.len(), 45);
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(entry.chars().any(is_cjk_ideograph));
        assert!(entry.chars().all(|ch| !ch.is_ascii_alphabetic()));
    }

    let required = [
        COPY_DIALOG_TITLE,
        COPY_DIALOG_SUBTITLE,
        COPY_SECTION_FORMAT,
        COPY_SECTION_PAPER,
        COPY_SECTION_ORIENTATION,
        COPY_SECTION_SCOPE,
        COPY_SECTION_PREFLIGHT,
        COPY_SECTION_PROGRESS,
        COPY_TOGGLE_FULL_SCORE,
        COPY_TOGGLE_BATCH_PARTS,
        COPY_BTN_EXPORT_SCORE,
        COPY_BTN_CANCEL_EXPORT,
        COPY_PREFLIGHT_PASSED,
        COPY_PREFLIGHT_WARNING,
        COPY_PREFLIGHT_ERROR,
        COPY_PREFLIGHT_EMPTY,
        COPY_HINT_EXPORT_READY,
        COPY_HINT_EXPORT_RUNNING,
        COPY_HINT_EXPORT_DONE,
        COPY_HINT_EXPORT_BLOCKED,
    ];
    for needle in required {
        assert!(UI_COPY_CATALOG.contains(&needle));
    }

    assert_eq!(FORMAT_OPTION_COUNT, 3);
    assert_eq!(PAPER_OPTION_COUNT, 5);
    for idx in 0..10 {
        assert!(!format_label(idx).is_empty());
        assert!(!paper_label(idx).is_empty());
    }
}

#[test]
fn pointer_hit_test_covers_all_controls_and_guards() {
    let viewport = Vec2::new(920.0, 560.0);
    let layout = ScoreExportDialogLayout::compute(Rect::new(0.0, 0.0, viewport.x, viewport.y));

    for idx in 0..FORMAT_OPTION_COUNT {
        let pt = rect_center(layout.format_rects[idx]);
        assert_eq!(
            handle_score_export_dialog_pointer_event(viewport, pt, true),
            Some(ScoreExportDialogAction::SelectFormat(idx))
        );
        assert_eq!(
            handle_score_export_dialog_pointer_event(viewport, pt, false),
            None
        );
    }

    for idx in 0..PAPER_OPTION_COUNT {
        let pt = rect_center(layout.paper_rects[idx]);
        assert_eq!(
            handle_score_export_dialog_pointer_event(viewport, pt, true),
            Some(ScoreExportDialogAction::SelectPaper(idx))
        );
    }

    assert_eq!(
        handle_score_export_dialog_pointer_event(
            viewport,
            rect_center(layout.portrait_rect),
            true
        ),
        Some(ScoreExportDialogAction::SetLandscape(false))
    );
    assert_eq!(
        handle_score_export_dialog_pointer_event(
            viewport,
            rect_center(layout.landscape_rect),
            true
        ),
        Some(ScoreExportDialogAction::SetLandscape(true))
    );
    assert_eq!(
        handle_score_export_dialog_pointer_event(
            viewport,
            rect_center(layout.full_score_toggle_rect),
            true
        ),
        Some(ScoreExportDialogAction::ToggleIncludeFullScore)
    );
    assert_eq!(
        handle_score_export_dialog_pointer_event(
            viewport,
            rect_center(layout.batch_parts_toggle_rect),
            true
        ),
        Some(ScoreExportDialogAction::ToggleBatchExportParts)
    );
    assert_eq!(
        handle_score_export_dialog_pointer_event(
            viewport,
            rect_center(layout.cancel_button_rect),
            true
        ),
        Some(ScoreExportDialogAction::CancelExport)
    );
    assert_eq!(
        handle_score_export_dialog_pointer_event(
            viewport,
            rect_center(layout.export_button_rect),
            true
        ),
        Some(ScoreExportDialogAction::StartExport)
    );

    assert_eq!(
        handle_score_export_dialog_pointer_event(viewport, [2.0, 2.0], true),
        None
    );
    assert_eq!(
        handle_score_export_dialog_pointer_event(viewport, [f32::NAN, 100.0], true),
        None
    );
    assert_eq!(
        handle_score_export_dialog_pointer_event(viewport, [100.0, f32::INFINITY], true),
        None
    );

    let fallback_layout = ScoreExportDialogLayout::compute(Rect::new(0.0, 0.0, 920.0, 560.0));
    assert_eq!(
        handle_score_export_dialog_pointer_event(
            Vec2::new(f32::NAN, f32::INFINITY),
            rect_center(fallback_layout.export_button_rect),
            true
        ),
        Some(ScoreExportDialogAction::StartExport)
    );
}

#[test]
fn pointer_actions_drive_state_and_respect_export_blocking() {
    let viewport = Vec2::new(920.0, 560.0);
    let layout = ScoreExportDialogLayout::compute(Rect::new(0.0, 0.0, viewport.x, viewport.y));
    let mut state = ScoreExportDialogState::default();

    if let Some(action) = handle_score_export_dialog_pointer_event(
        viewport,
        rect_center(layout.format_rects[2]),
        true,
    ) {
        apply_score_export_dialog_action(&mut state, &action);
    }
    assert_eq!(state.selected_format_index, 2);

    if let Some(action) = handle_score_export_dialog_pointer_event(
        viewport,
        rect_center(layout.paper_rects[4]),
        true,
    ) {
        apply_score_export_dialog_action(&mut state, &action);
    }
    assert_eq!(state.selected_paper_index, 4);

    if let Some(action) =
        handle_score_export_dialog_pointer_event(viewport, rect_center(layout.landscape_rect), true)
    {
        apply_score_export_dialog_action(&mut state, &action);
    }
    assert!(state.landscape);

    if let Some(action) = handle_score_export_dialog_pointer_event(
        viewport,
        rect_center(layout.batch_parts_toggle_rect),
        true,
    ) {
        apply_score_export_dialog_action(&mut state, &action);
    }
    assert!(state.batch_export_parts);

    if let Some(action) = handle_score_export_dialog_pointer_event(
        viewport,
        rect_center(layout.export_button_rect),
        true,
    ) {
        apply_score_export_dialog_action(&mut state, &action);
    }
    assert!(state.export_progress_ratio > 0.0);

    if let Some(action) = handle_score_export_dialog_pointer_event(
        viewport,
        rect_center(layout.cancel_button_rect),
        true,
    ) {
        apply_score_export_dialog_action(&mut state, &action);
    }
    assert_eq!(state.export_progress_ratio, 0.0);

    state.preflight_items.push(ExportPreflightItem {
        code: String::from("PRE-ERR"),
        severity: ExportPreflightSeverity::Error,
        message_zh: String::from("存在阻断错误"),
    });
    assert!(!state.can_start_export());
    apply_score_export_dialog_action(&mut state, &ScoreExportDialogAction::StartExport);
    assert_eq!(state.export_progress_ratio, 0.0);
}
