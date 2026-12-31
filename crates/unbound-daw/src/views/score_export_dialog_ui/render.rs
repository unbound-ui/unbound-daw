use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::score_export_dialog_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_BTN_CANCEL_EXPORT, COPY_BTN_EXPORT_SCORE,
    COPY_DIALOG_SUBTITLE, COPY_DIALOG_TITLE, COPY_HINT_EXPORT_BLOCKED, COPY_HINT_EXPORT_DONE,
    COPY_HINT_EXPORT_READY, COPY_HINT_EXPORT_RUNNING, COPY_LABEL_PART_MODE_OFF,
    COPY_LABEL_PART_MODE_ON, COPY_LABEL_PROGRESS, COPY_LABEL_SCOPE_BOTH,
    COPY_LABEL_SCOPE_FULL_ONLY, COPY_LABEL_SCOPE_NONE, COPY_LABEL_SCOPE_PARTS_ONLY,
    COPY_ORIENT_LANDSCAPE, COPY_ORIENT_PORTRAIT, COPY_PREFLIGHT_EMPTY, COPY_SECTION_FORMAT,
    COPY_SECTION_ORIENTATION, COPY_SECTION_PAPER, COPY_SECTION_PREFLIGHT, COPY_SECTION_SCOPE,
    COPY_SEVERITY_ERR, COPY_SEVERITY_PASS, COPY_SEVERITY_WARN, COPY_TOGGLE_BATCH_PARTS,
    COPY_TOGGLE_FULL_SCORE, FORMAT_LABELS, PAPER_LABELS, format_progress_percent,
};
use crate::views::score_export_dialog_ui::state::{
    ExportPreflightSeverity, MAX_EXPORT_DIALOG_DRAW2D_PRIMITIVES, MAX_VISIBLE_PREFLIGHT_ROWS,
    ScoreExportDialogAction, ScoreExportDialogBudgetReport, ScoreExportDialogLayout,
    ScoreExportDialogState,
};
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

const fn canvas_key(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

pub const KEY_SCORE_EXPORT_DIALOG_ROOT: u64 = canvas_key("daw_score_export_dialog_root");
pub const KEY_SCORE_EXPORT_DIALOG_CANVAS: u64 = canvas_key("daw_score_export_dialog_canvas");

const fn to_draw2d(color: Rgba8) -> Draw2dColor {
    color.to_draw2d()
}

const fn transparent() -> Draw2dColor {
    Draw2dColor::Token(Token::NONE)
}

#[must_use]
pub fn build_score_export_dialog_commands(
    state: &ScoreExportDialogState,
    canvas_size: Vec2,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    let (cmds, _) = build_score_export_dialog_commands_with_report(state, canvas_size, theme_id);
    cmds
}

#[must_use]
pub fn build_score_export_dialog_commands_with_report(
    state: &ScoreExportDialogState,
    canvas_size: Vec2,
    theme_id: DawThemeId,
) -> (Vec<Draw2dCommand>, ScoreExportDialogBudgetReport) {
    let width = if canvas_size.x.is_finite() {
        canvas_size.x.max(560.0)
    } else {
        920.0
    };
    let height = if canvas_size.y.is_finite() {
        canvas_size.y.max(420.0)
    } else {
        560.0
    };
    let tokens = StudioThemeTokens::for_theme(theme_id);
    let root_rect = Rect::new(0.0, 0.0, width, height);
    let layout = ScoreExportDialogLayout::compute(root_rect);

    let mut cmds = Vec::with_capacity(192);
    cmds.push(Draw2dCommand::Rect {
        rect: root_rect,
        fill: to_draw2d(tokens.surface.canvas),
        stroke: transparent(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    render_header(state, &layout, tokens, &mut cmds);
    render_config_panel(state, &layout, tokens, &mut cmds);
    render_preflight_panel(state, &layout, tokens, &mut cmds);
    render_footer(state, &layout, tokens, &mut cmds);

    let emitted = cmds.len();
    if cmds.len() > MAX_EXPORT_DIALOG_DRAW2D_PRIMITIVES {
        cmds.truncate(MAX_EXPORT_DIALOG_DRAW2D_PRIMITIVES);
    }

    let report = ScoreExportDialogBudgetReport {
        primitives_emitted: emitted,
        within_budget: emitted <= MAX_EXPORT_DIALOG_DRAW2D_PRIMITIVES,
    };
    (cmds, report)
}

pub fn build_score_export_dialog_view(
    state: &ScoreExportDialogState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
    view: &mut ViewBuilder<'_>,
) {
    let width = if viewport_size.x.is_finite() {
        viewport_size.x.max(560.0)
    } else {
        920.0
    };
    let height = if viewport_size.y.is_finite() {
        viewport_size.y.max(420.0)
    } else {
        560.0
    };
    let tokens = StudioThemeTokens::for_theme(theme_id);
    let cmds = build_score_export_dialog_commands(state, Vec2::new(width, height), theme_id);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(width))
        .height(Dim::px(height))
        .fill_rgba(tokens.surface.canvas.to_rgba_array());

    view.container(KEY_SCORE_EXPORT_DIALOG_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_SCORE_EXPORT_DIALOG_CANVAS,
            Some(Vec2::new(width, height)),
            cmds,
        );
        root.declare_semantic(KEY_SCORE_EXPORT_DIALOG_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(
            KEY_SCORE_EXPORT_DIALOG_CANVAS,
            Role::Group,
            COPY_ACC_CANVAS,
        );
    });
}

#[must_use]
pub fn handle_score_export_dialog_pointer_event(
    viewport_size: Vec2,
    pointer_xy: [f32; 2],
    is_pressed: bool,
) -> Option<ScoreExportDialogAction> {
    if !is_pressed || !pointer_xy[0].is_finite() || !pointer_xy[1].is_finite() {
        return None;
    }
    let width = if viewport_size.x.is_finite() {
        viewport_size.x.max(560.0)
    } else {
        920.0
    };
    let height = if viewport_size.y.is_finite() {
        viewport_size.y.max(420.0)
    } else {
        560.0
    };
    let layout = ScoreExportDialogLayout::compute(Rect::new(0.0, 0.0, width, height));
    let x = pointer_xy[0];
    let y = pointer_xy[1];

    for (index, rect) in layout.format_rects.iter().enumerate() {
        if rect_contains(*rect, x, y) {
            return Some(ScoreExportDialogAction::SelectFormat(index));
        }
    }
    for (index, rect) in layout.paper_rects.iter().enumerate() {
        if rect_contains(*rect, x, y) {
            return Some(ScoreExportDialogAction::SelectPaper(index));
        }
    }
    if rect_contains(layout.portrait_rect, x, y) {
        return Some(ScoreExportDialogAction::SetLandscape(false));
    }
    if rect_contains(layout.landscape_rect, x, y) {
        return Some(ScoreExportDialogAction::SetLandscape(true));
    }
    if rect_contains(layout.full_score_toggle_rect, x, y) {
        return Some(ScoreExportDialogAction::ToggleIncludeFullScore);
    }
    if rect_contains(layout.batch_parts_toggle_rect, x, y) {
        return Some(ScoreExportDialogAction::ToggleBatchExportParts);
    }
    if rect_contains(layout.cancel_button_rect, x, y) {
        return Some(ScoreExportDialogAction::CancelExport);
    }
    if rect_contains(layout.export_button_rect, x, y) {
        return Some(ScoreExportDialogAction::StartExport);
    }
    None
}

fn render_header(
    state: &ScoreExportDialogState,
    layout: &ScoreExportDialogLayout,
    tokens: &StudioThemeTokens,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let rect = layout.header;
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: to_draw2d(tokens.surface.panel),
        stroke: to_draw2d(tokens.border.subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 8.0, 260.0, 22.0),
        COPY_DIALOG_TITLE,
        15.0,
        to_draw2d(tokens.text.primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 14.0,
            rect.origin.y + 32.0,
            (rect.size.x - 190.0).max(160.0),
            18.0,
        ),
        COPY_DIALOG_SUBTITLE,
        11.0,
        to_draw2d(tokens.text.secondary),
    ));

    let summary = state.preflight_summary();
    let (badge_fill, badge_text) = match summary.overall_severity() {
        ExportPreflightSeverity::Passed => (tokens.status.success_soft, tokens.status.success),
        ExportPreflightSeverity::Warning => (tokens.status.warning_soft, tokens.status.warning),
        ExportPreflightSeverity::Error => (tokens.status.error_soft, tokens.status.error),
    };
    let badge_w = 118.0;
    let badge_rect = Rect::new(
        rect.origin.x + rect.size.x - 14.0 - badge_w,
        rect.origin.y + 15.0,
        badge_w,
        28.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: badge_rect,
        radii: [6.0; 4],
        fill: to_draw2d(badge_fill),
        stroke: to_draw2d(badge_text),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            badge_rect.origin.x + 8.0,
            badge_rect.origin.y + 7.0,
            badge_rect.size.x - 16.0,
            16.0,
        ),
        summary.overall_label(),
        11.0,
        to_draw2d(badge_text),
    ));
}

fn render_config_panel(
    state: &ScoreExportDialogState,
    layout: &ScoreExportDialogLayout,
    tokens: &StudioThemeTokens,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let panel = layout.config_panel;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: to_draw2d(tokens.surface.panel),
        stroke: to_draw2d(tokens.border.subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let lx = panel.origin.x + 14.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(lx, panel.origin.y + 14.0, 180.0, 18.0),
        COPY_SECTION_FORMAT,
        12.0,
        to_draw2d(tokens.text.primary),
    ));
    let selected_format = state
        .selected_format_index
        .min(FORMAT_LABELS.len().saturating_sub(1));
    for (index, rect) in layout.format_rects.iter().enumerate() {
        push_pill(cmds, *rect, FORMAT_LABELS[index], index == selected_format, tokens);
    }

    cmds.push(Draw2dCommand::text(
        Rect::new(lx, layout.paper_rects[0].origin.y - 22.0, 180.0, 18.0),
        COPY_SECTION_PAPER,
        12.0,
        to_draw2d(tokens.text.primary),
    ));
    let selected_paper = state
        .selected_paper_index
        .min(PAPER_LABELS.len().saturating_sub(1));
    for (index, rect) in layout.paper_rects.iter().enumerate() {
        push_pill(cmds, *rect, PAPER_LABELS[index], index == selected_paper, tokens);
    }

    cmds.push(Draw2dCommand::text(
        Rect::new(lx, layout.portrait_rect.origin.y - 22.0, 180.0, 18.0),
        COPY_SECTION_ORIENTATION,
        12.0,
        to_draw2d(tokens.text.primary),
    ));
    push_pill(cmds, layout.portrait_rect, COPY_ORIENT_PORTRAIT, !state.landscape, tokens);
    push_pill(cmds, layout.landscape_rect, COPY_ORIENT_LANDSCAPE, state.landscape, tokens);

    cmds.push(Draw2dCommand::text(
        Rect::new(lx, layout.full_score_toggle_rect.origin.y - 22.0, 220.0, 18.0),
        COPY_SECTION_SCOPE,
        12.0,
        to_draw2d(tokens.text.primary),
    ));
    push_pill(
        cmds,
        layout.full_score_toggle_rect,
        COPY_TOGGLE_FULL_SCORE,
        state.include_full_score,
        tokens,
    );
    push_pill(
        cmds,
        layout.batch_parts_toggle_rect,
        COPY_TOGGLE_BATCH_PARTS,
        state.batch_export_parts,
        tokens,
    );

    let scope_note = match (state.include_full_score, state.batch_export_parts) {
        (true, true) => COPY_LABEL_SCOPE_BOTH,
        (true, false) => COPY_LABEL_SCOPE_FULL_ONLY,
        (false, true) => COPY_LABEL_SCOPE_PARTS_ONLY,
        (false, false) => COPY_LABEL_SCOPE_NONE,
    };
    let note_y = layout.full_score_toggle_rect.origin.y + 40.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(lx, note_y, (panel.size.x - 28.0).max(160.0), 18.0),
        scope_note,
        11.0,
        to_draw2d(tokens.text.secondary),
    ));
    let part_hint = if state.batch_export_parts {
        COPY_LABEL_PART_MODE_ON
    } else {
        COPY_LABEL_PART_MODE_OFF
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(lx, note_y + 20.0, (panel.size.x - 28.0).max(160.0), 18.0),
        part_hint,
        10.5,
        to_draw2d(tokens.text.disabled),
    ));
}

fn render_preflight_panel(
    state: &ScoreExportDialogState,
    layout: &ScoreExportDialogLayout,
    tokens: &StudioThemeTokens,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let panel = layout.preflight_panel;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: to_draw2d(tokens.surface.panel),
        stroke: to_draw2d(tokens.border.subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 14.0, panel.origin.y + 14.0, 200.0, 18.0),
        COPY_SECTION_PREFLIGHT,
        12.0,
        to_draw2d(tokens.text.primary),
    ));

    let row_x = panel.origin.x + 12.0;
    let row_w = (panel.size.x - 24.0).max(160.0);
    let mut row_y = panel.origin.y + 42.0;

    if state.preflight_items.is_empty() {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(row_x, row_y, row_w, 34.0),
            radii: [6.0; 4],
            fill: to_draw2d(tokens.surface.card),
            stroke: to_draw2d(tokens.border.divider),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(row_x + 10.0, row_y + 10.0, row_w - 20.0, 16.0),
            COPY_PREFLIGHT_EMPTY,
            11.0,
            to_draw2d(tokens.text.secondary),
        ));
        return;
    }

    let row_h = 34.0;
    let row_gap = 6.0;
    for item in state.preflight_items.iter().take(MAX_VISIBLE_PREFLIGHT_ROWS) {
        let (tag_label, tag_bg, tag_fg) = match item.severity {
            ExportPreflightSeverity::Passed => (
                COPY_SEVERITY_PASS,
                tokens.status.success_soft,
                tokens.status.success,
            ),
            ExportPreflightSeverity::Warning => (
                COPY_SEVERITY_WARN,
                tokens.status.warning_soft,
                tokens.status.warning,
            ),
            ExportPreflightSeverity::Error => (
                COPY_SEVERITY_ERR,
                tokens.status.error_soft,
                tokens.status.error,
            ),
        };
        let row_rect = Rect::new(row_x, row_y, row_w, row_h);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: row_rect,
            radii: [6.0; 4],
            fill: to_draw2d(tokens.surface.card),
            stroke: to_draw2d(tokens.border.divider),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        let tag_rect = Rect::new(row_x + 8.0, row_y + 7.0, 42.0, 20.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: tag_rect,
            radii: [4.0; 4],
            fill: to_draw2d(tag_bg),
            stroke: to_draw2d(tag_fg),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(tag_rect.origin.x + 8.0, tag_rect.origin.y + 4.0, 30.0, 14.0),
            tag_label,
            10.0,
            to_draw2d(tag_fg),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(row_x + 58.0, row_y + 10.0, (row_w - 66.0).max(80.0), 16.0),
            &item.message_zh,
            10.5,
            to_draw2d(tokens.text.primary),
        ));

        row_y += row_h + row_gap;
        if row_y + row_h > panel.origin.y + panel.size.y - 8.0 {
            break;
        }
    }
}

fn render_footer(
    state: &ScoreExportDialogState,
    layout: &ScoreExportDialogLayout,
    tokens: &StudioThemeTokens,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let footer = layout.footer;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: footer,
        radii: [8.0; 4],
        fill: to_draw2d(tokens.surface.panel),
        stroke: to_draw2d(tokens.border.subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let progress = state.clamped_progress();
    let status_hint = if !state.preflight_summary().can_export() {
        COPY_HINT_EXPORT_BLOCKED
    } else if progress >= 0.999 {
        COPY_HINT_EXPORT_DONE
    } else if progress > 0.001 {
        COPY_HINT_EXPORT_RUNNING
    } else {
        COPY_HINT_EXPORT_READY
    };
    let progress_text = format!("{COPY_LABEL_PROGRESS} {}", format_progress_percent(progress));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            footer.origin.x + 14.0,
            footer.origin.y + 12.0,
            layout.progress_track_rect.size.x,
            18.0,
        ),
        status_hint,
        11.0,
        to_draw2d(tokens.text.secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            footer.origin.x + 14.0,
            footer.origin.y + 50.0,
            layout.progress_track_rect.size.x,
            16.0,
        ),
        &progress_text,
        10.5,
        to_draw2d(tokens.text.primary),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.progress_track_rect,
        radii: [5.0; 4],
        fill: to_draw2d(tokens.acoustic_meter.track_bg),
        stroke: to_draw2d(tokens.border.divider),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    if progress > 0.0 {
        let fill_w = (layout.progress_track_rect.size.x * progress).max(6.0);
        let fill_color = if progress >= 0.999 {
            tokens.status.success
        } else {
            tokens.accent.primary
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                layout.progress_track_rect.origin.x,
                layout.progress_track_rect.origin.y,
                fill_w.min(layout.progress_track_rect.size.x),
                layout.progress_track_rect.size.y,
            ),
            radii: [5.0; 4],
            fill: to_draw2d(fill_color),
            stroke: transparent(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    push_pill(cmds, layout.cancel_button_rect, COPY_BTN_CANCEL_EXPORT, false, tokens);
    push_pill(
        cmds,
        layout.export_button_rect,
        COPY_BTN_EXPORT_SCORE,
        state.can_start_export(),
        tokens,
    );
}

fn push_pill(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    active: bool,
    tokens: &StudioThemeTokens,
) {
    let (fill, stroke, text_color) = if active {
        (tokens.accent.primary, tokens.accent.primary, tokens.text.on_accent)
    } else {
        (tokens.surface.card, tokens.border.control_border, tokens.text.primary)
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: to_draw2d(fill),
        stroke: to_draw2d(stroke),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 8.0,
            rect.origin.y + ((rect.size.y - 14.0) * 0.5).max(2.0),
            (rect.size.x - 16.0).max(16.0),
            16.0,
        ),
        label,
        11.0,
        to_draw2d(text_color),
    ));
}

#[must_use]
fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}
