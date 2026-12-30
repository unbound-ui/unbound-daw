use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_daw_core::model::Project;
use unbound_daw_core::track_batch::{
    RenameValidationIssue, SequenceStyle, TRACK_BATCH_PALETTE, TrackInstrumentCategory,
    compute_symmetric_pan_spread, interpolate_palette_gradient, palette_spec,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::track_batch::copy::{
    COPY_ACC_GRADIENT_CANVAS, COPY_ACC_PAN_CANVAS, COPY_ACC_PANEL_ROOT, COPY_BTN_APPLY_PAN_SPREAD,
    COPY_BTN_APPLY_RENAME, COPY_BTN_APPLY_VISIBILITY, COPY_BTN_BY_CATEGORY_OFF,
    COPY_BTN_BY_CATEGORY_ON, COPY_BTN_CLEAR_SELECTION, COPY_BTN_COLOR_BY_CATEGORY,
    COPY_BTN_COLOR_GRADIENT, COPY_BTN_GAIN_DOWN, COPY_BTN_GAIN_UP, COPY_BTN_GRADIENT_END_NEXT,
    COPY_BTN_GRADIENT_START_NEXT, COPY_BTN_HIDE_EMPTY_OFF, COPY_BTN_HIDE_EMPTY_ON,
    COPY_BTN_HIDE_FROZEN_OFF, COPY_BTN_HIDE_FROZEN_ON, COPY_BTN_HIDE_MUTED_OFF,
    COPY_BTN_HIDE_MUTED_ON, COPY_BTN_LOAD_PRESET, COPY_BTN_PAN_ALTERNATE_OFF,
    COPY_BTN_PAN_ALTERNATE_ON, COPY_BTN_PAN_NARROW, COPY_BTN_PAN_WIDE, COPY_BTN_REDO,
    COPY_BTN_RESET_FILTER, COPY_BTN_SAVE_PRESET, COPY_BTN_SELECT_ALL, COPY_BTN_SEQ_ALPHA,
    COPY_BTN_SEQ_OFF, COPY_BTN_SEQ_PLAIN, COPY_BTN_SEQ_ZERO_PAD, COPY_BTN_UNDO,
    COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE, COPY_PRESET_EMPTY_HINT, COPY_RENAME_CONFLICT_DUP,
    COPY_RENAME_CONFLICT_EMPTY, COPY_RENAME_CONFLICT_LEN, COPY_SECTION_COLOR_ENGINE,
    COPY_SECTION_MIX_BATCH, COPY_SECTION_PRESET_ACTIONS, COPY_SECTION_PRESET_LIST,
    COPY_SECTION_RENAME_PREVIEW, COPY_SECTION_RENAME_RULES, COPY_SECTION_VISIBILITY_CATEGORIES,
    COPY_SECTION_VISIBILITY_FLAGS, COPY_SECTION_VISIBILITY_RESULT, COPY_TAB_COLOR_MIX,
    COPY_TAB_PRESETS, COPY_TAB_RENAME, COPY_TAB_VISIBILITY, format_gradient_caption,
    format_pan_width_caption, format_preset_meta, format_rename_preview_row, format_selected_badge,
    format_visibility_summary,
};
use crate::views::track_batch::state::TrackBatchPanelState;
use crate::views::track_batch::types::{
    KEY_TRACK_BATCH_APPLY_VIS_BTN, KEY_TRACK_BATCH_BODY, KEY_TRACK_BATCH_CLEAR_SEL_BTN,
    KEY_TRACK_BATCH_COLOR_CAT_BTN, KEY_TRACK_BATCH_COLOR_END_BTN,
    KEY_TRACK_BATCH_COLOR_GRADIENT_BTN, KEY_TRACK_BATCH_COLOR_START_BTN,
    KEY_TRACK_BATCH_GAIN_DOWN_BTN, KEY_TRACK_BATCH_GAIN_UP_BTN, KEY_TRACK_BATCH_GRADIENT_CANVAS,
    KEY_TRACK_BATCH_HEADER, KEY_TRACK_BATCH_HIDE_EMPTY_BTN, KEY_TRACK_BATCH_HIDE_FROZEN_BTN,
    KEY_TRACK_BATCH_HIDE_MUTED_BTN, KEY_TRACK_BATCH_PAN_ALT_BTN, KEY_TRACK_BATCH_PAN_APPLY_BTN,
    KEY_TRACK_BATCH_PAN_CANVAS, KEY_TRACK_BATCH_PAN_NARROW_BTN, KEY_TRACK_BATCH_PAN_WIDE_BTN,
    KEY_TRACK_BATCH_PRESET_LOAD_BASE, KEY_TRACK_BATCH_PRESET_META_BASE,
    KEY_TRACK_BATCH_PRESET_NAME_BASE, KEY_TRACK_BATCH_PRESET_ROW_BASE,
    KEY_TRACK_BATCH_PRESET_SAVE_BTN, KEY_TRACK_BATCH_REDO_BTN, KEY_TRACK_BATCH_RENAME_APPLY_BTN,
    KEY_TRACK_BATCH_RENAME_CAT_BTN, KEY_TRACK_BATCH_RENAME_ROW_BASE,
    KEY_TRACK_BATCH_RENAME_ROW_ISSUE_BASE, KEY_TRACK_BATCH_RENAME_ROW_TEXT_BASE,
    KEY_TRACK_BATCH_RENAME_SEQ_ALPHA_BTN, KEY_TRACK_BATCH_RENAME_SEQ_OFF_BTN,
    KEY_TRACK_BATCH_RENAME_SEQ_PAD_BTN, KEY_TRACK_BATCH_RENAME_SEQ_PLAIN_BTN,
    KEY_TRACK_BATCH_RESET_FILTER_BTN, KEY_TRACK_BATCH_ROOT, KEY_TRACK_BATCH_SELECT_ALL_BTN,
    KEY_TRACK_BATCH_STATUS_BAR, KEY_TRACK_BATCH_TAB_COLOR_MIX, KEY_TRACK_BATCH_TAB_PRESETS,
    KEY_TRACK_BATCH_TAB_RENAME, KEY_TRACK_BATCH_TAB_ROW, KEY_TRACK_BATCH_TAB_VISIBILITY,
    KEY_TRACK_BATCH_UNDO_BTN, KEY_TRACK_BATCH_VIS_CAT_BTN_BASE, TrackBatchAction, TrackBatchTab,
    TrackBatchViewportMetrics, indexed_track_batch_key, track_batch_key,
};
use crate::views::tracks::is_dark_theme;

pub fn build_gradient_preview_commands(
    state: &TrackBatchPanelState,
    canvas_w: f32,
    canvas_h: f32,
) -> Vec<Draw2dCommand> {
    let dark = is_dark_theme(state.theme);
    let bg = if dark {
        Draw2dColor::Rgba([22, 26, 36, 255])
    } else {
        Draw2dColor::Rgba([238, 241, 247, 255])
    };
    let border = if dark {
        Draw2dColor::Rgba([62, 70, 88, 255])
    } else {
        Draw2dColor::Rgba([192, 200, 214, 255])
    };
    let mut cmds = Vec::with_capacity(24);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, canvas_w.max(64.0), canvas_h.max(28.0)),
        radii: [6.0; 4],
        fill: bg,
        stroke: border,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let steps = state.selected_tracks.len().clamp(4, 16);
    let indices =
        interpolate_palette_gradient(state.gradient_start_color, state.gradient_end_color, steps)
            .unwrap_or_else(|_| (0..steps as u8).collect());
    let inner_w = (canvas_w - 16.0).max(32.0);
    let inner_h = (canvas_h - 12.0).max(16.0);
    let cell_w = inner_w / (indices.len().max(1) as f32);
    for (idx, color_idx) in indices.into_iter().enumerate() {
        let swatch = TRACK_BATCH_PALETTE[usize::from(color_idx) % TRACK_BATCH_PALETTE.len()];
        let rgba = if dark {
            swatch.dark_rgba
        } else {
            swatch.light_rgba
        };
        let x = 8.0 + (idx as f32) * cell_w;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(x + 1.0, 6.0, (cell_w - 2.0).max(4.0), inner_h),
            radii: [3.0; 4],
            fill: Draw2dColor::Rgba(rgba),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }
    cmds
}

pub fn build_pan_spread_commands(
    state: &TrackBatchPanelState,
    canvas_w: f32,
    canvas_h: f32,
) -> Vec<Draw2dCommand> {
    let dark = is_dark_theme(state.theme);
    let bg = if dark {
        Draw2dColor::Rgba([22, 26, 36, 255])
    } else {
        Draw2dColor::Rgba([238, 241, 247, 255])
    };
    let border = if dark {
        Draw2dColor::Rgba([62, 70, 88, 255])
    } else {
        Draw2dColor::Rgba([192, 200, 214, 255])
    };
    let guide = if dark {
        Draw2dColor::Rgba([92, 102, 124, 255])
    } else {
        Draw2dColor::Rgba([148, 158, 176, 255])
    };
    let dot_fill = if dark {
        Draw2dColor::Rgba([64, 148, 255, 255])
    } else {
        Draw2dColor::Rgba([18, 92, 196, 255])
    };

    let w = canvas_w.max(80.0);
    let h = canvas_h.max(40.0);
    let mut cmds = Vec::with_capacity(24);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [6.0; 4],
        fill: bg,
        stroke: border,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let center_x = w * 0.5;
    let base_y = h - 8.0;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(center_x, 8.0),
        end: Vec2::new(center_x, base_y),
        color: guide,
        width: 1.0,
        opacity: 0.7,
    });

    let count = state.selected_tracks.len().clamp(1, 16);
    let pans = compute_symmetric_pan_spread(count, state.pan_spread).unwrap_or_default();
    let span = (w * 0.42).max(16.0);
    let radius_y = (h - 20.0).max(12.0);
    for pan in pans {
        let p = pan as f32;
        let x = center_x + p * span;
        let y = base_y - (1.0 - p.abs() * 0.35) * radius_y;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(center_x, base_y),
            end: Vec2::new(x, y),
            color: dot_fill,
            width: 1.5,
            opacity: 0.75,
        });
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(x - 4.0, y - 4.0, 8.0, 8.0),
            radii: [4.0; 4],
            fill: dot_fill,
            stroke: Draw2dColor::Token(Token::ON_SURFACE),
            stroke_width: 0.75,
            opacity: 1.0,
        });
    }
    cmds
}

fn issue_label(issue: &RenameValidationIssue) -> &'static str {
    match issue {
        RenameValidationIssue::EmptyResult => COPY_RENAME_CONFLICT_EMPTY,
        RenameValidationIssue::DuplicateName { .. } => COPY_RENAME_CONFLICT_DUP,
        RenameValidationIssue::ExceedsMaxLength { .. } => COPY_RENAME_CONFLICT_LEN,
    }
}

pub fn build_track_batch_panel(
    state: &TrackBatchPanelState,
    project: &Project,
    metrics: TrackBatchViewportMetrics,
    builder: &mut ViewBuilder<'_>,
) {
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.width))
        .height(Dim::px(metrics.height))
        .padding(Edges::all(14.0))
        .gap(10.0)
        .fill(Token::SURFACE_RAISED.raw())
        .border(Token::OUTLINE_STRONG.raw(), 1.0)
        .radius(10.0);

    builder.container(KEY_TRACK_BATCH_ROOT, root_desc, |panel| {
        panel.declare_semantic(KEY_TRACK_BATCH_ROOT, Role::Region, COPY_ACC_PANEL_ROOT);

        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        panel.container(KEY_TRACK_BATCH_HEADER, header_desc, |header| {
            header.text(
                track_batch_key("track_batch.title"),
                COPY_PANEL_TITLE,
                TextStyle::sized(16.0),
            );
            header.badge(
                track_batch_key("track_batch.selected_badge"),
                BadgeDesc::label(format_selected_badge(
                    state.selected_tracks.len(),
                    project.tracks.len(),
                )),
            );

            let select_all_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_SELECT_ALL)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_BTN_SELECT_ALL);
            header.button_action(
                KEY_TRACK_BATCH_SELECT_ALL_BTN,
                select_all_btn,
                TrackBatchAction::SelectAllTracks,
            );
            header.declare_semantic(
                KEY_TRACK_BATCH_SELECT_ALL_BTN,
                Role::Button,
                COPY_BTN_SELECT_ALL,
            );

            let clear_sel_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_CLEAR_SELECTION)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_BTN_CLEAR_SELECTION);
            header.button_action(
                KEY_TRACK_BATCH_CLEAR_SEL_BTN,
                clear_sel_btn,
                TrackBatchAction::ClearSelection,
            );
            header.declare_semantic(
                KEY_TRACK_BATCH_CLEAR_SEL_BTN,
                Role::Button,
                COPY_BTN_CLEAR_SELECTION,
            );

            let undo_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_UNDO)
                .with_variant(if state.history.can_undo() {
                    ButtonVariant::Secondary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(COPY_BTN_UNDO);
            header.button_action(KEY_TRACK_BATCH_UNDO_BTN, undo_btn, TrackBatchAction::Undo);
            header.declare_semantic(KEY_TRACK_BATCH_UNDO_BTN, Role::Button, COPY_BTN_UNDO);

            let redo_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_REDO)
                .with_variant(if state.history.can_redo() {
                    ButtonVariant::Secondary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(COPY_BTN_REDO);
            header.button_action(KEY_TRACK_BATCH_REDO_BTN, redo_btn, TrackBatchAction::Redo);
            header.declare_semantic(KEY_TRACK_BATCH_REDO_BTN, Role::Button, COPY_BTN_REDO);
        });

        if !metrics.is_compact() {
            panel.text(
                track_batch_key("track_batch.subtitle"),
                COPY_PANEL_SUBTITLE,
                TextStyle::sized(12.0),
            );
        }

        let tab_row_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        panel.container(KEY_TRACK_BATCH_TAB_ROW, tab_row_desc, |tabs| {
            let defs = [
                (
                    KEY_TRACK_BATCH_TAB_RENAME,
                    TrackBatchTab::BatchRename,
                    COPY_TAB_RENAME,
                ),
                (
                    KEY_TRACK_BATCH_TAB_COLOR_MIX,
                    TrackBatchTab::ColorAndMix,
                    COPY_TAB_COLOR_MIX,
                ),
                (
                    KEY_TRACK_BATCH_TAB_VISIBILITY,
                    TrackBatchTab::VisibilityFilter,
                    COPY_TAB_VISIBILITY,
                ),
                (
                    KEY_TRACK_BATCH_TAB_PRESETS,
                    TrackBatchTab::TrackPresets,
                    COPY_TAB_PRESETS,
                ),
            ];
            for (key, tab, label) in defs {
                let active = state.active_tab == tab;
                let btn = ButtonDesc::new(Rect::ZERO, label)
                    .with_variant(if active {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(label);
                tabs.button_action(key, btn, TrackBatchAction::SelectTab(tab));
                tabs.declare_semantic(key, Role::Button, label);
            }
        });

        let body_desc = RawNodeDesc::container()
            .column()
            .width(Dim::percent(100.0))
            .padding(Edges::all(10.0))
            .gap(8.0)
            .fill(Token::SURFACE.raw())
            .border(Token::OUTLINE_STRONG.raw(), 1.0)
            .radius(8.0);
        panel.container(KEY_TRACK_BATCH_BODY, body_desc, |body| {
            match state.active_tab {
                TrackBatchTab::BatchRename => build_rename_section(state, body),
                TrackBatchTab::ColorAndMix => build_color_mix_section(state, metrics, body),
                TrackBatchTab::VisibilityFilter => build_visibility_section(state, body),
                TrackBatchTab::TrackPresets => build_presets_section(state, body),
            }
        });

        let status_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .padding(Edges::xy(8.0, 6.0))
            .fill(Token::SURFACE.raw())
            .radius(6.0);
        panel.container(KEY_TRACK_BATCH_STATUS_BAR, status_desc, |bar| {
            bar.text(
                track_batch_key("track_batch.status_text"),
                &state.status_message,
                TextStyle::sized(12.0),
            );
        });
    });
}

fn build_rename_section(state: &TrackBatchPanelState, body: &mut ViewBuilder<'_>) {
    body.text(
        track_batch_key("track_batch.rename.rules_title"),
        COPY_SECTION_RENAME_RULES,
        TextStyle::sized(13.0),
    );
    let ctrl_row = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .gap(6.0);
    body.container(
        track_batch_key("track_batch.rename.ctrl_row"),
        ctrl_row,
        |row| {
            let active_seq = state.rename_rule.sequence.as_ref().map(|s| s.style);
            let seq_buttons = [
                (KEY_TRACK_BATCH_RENAME_SEQ_OFF_BTN, None, COPY_BTN_SEQ_OFF),
                (
                    KEY_TRACK_BATCH_RENAME_SEQ_PAD_BTN,
                    Some(SequenceStyle::ZeroPaddedTwoDigits),
                    COPY_BTN_SEQ_ZERO_PAD,
                ),
                (
                    KEY_TRACK_BATCH_RENAME_SEQ_PLAIN_BTN,
                    Some(SequenceStyle::PlainNumber),
                    COPY_BTN_SEQ_PLAIN,
                ),
                (
                    KEY_TRACK_BATCH_RENAME_SEQ_ALPHA_BTN,
                    Some(SequenceStyle::UpperAlpha),
                    COPY_BTN_SEQ_ALPHA,
                ),
            ];
            for (key, style, label) in seq_buttons {
                let btn = ButtonDesc::new(Rect::ZERO, label)
                    .with_variant(if active_seq == style {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(label);
                row.button_action(key, btn, TrackBatchAction::SetRenameSequenceStyle(style));
                row.declare_semantic(key, Role::Button, label);
            }

            let cat_label = if state.rename_rule.by_instrument_category {
                COPY_BTN_BY_CATEGORY_ON
            } else {
                COPY_BTN_BY_CATEGORY_OFF
            };
            let cat_btn = ButtonDesc::new(Rect::ZERO, cat_label)
                .with_variant(if state.rename_rule.by_instrument_category {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(cat_label);
            row.button_action(
                KEY_TRACK_BATCH_RENAME_CAT_BTN,
                cat_btn,
                TrackBatchAction::ToggleRenameByCategory,
            );

            let apply_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_APPLY_RENAME)
                .with_variant(ButtonVariant::Primary)
                .compact()
                .with_accessible_name(COPY_BTN_APPLY_RENAME);
            row.button_action(
                KEY_TRACK_BATCH_RENAME_APPLY_BTN,
                apply_btn,
                TrackBatchAction::ApplyBatchRename,
            );
        },
    );

    body.text(
        track_batch_key("track_batch.rename.preview_title"),
        COPY_SECTION_RENAME_PREVIEW,
        TextStyle::sized(13.0),
    );
    if let Some(preview) = &state.rename_preview {
        for (idx, entry) in preview.entries.iter().take(8).enumerate() {
            let row_desc = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .gap(8.0);
            body.container(
                indexed_track_batch_key(KEY_TRACK_BATCH_RENAME_ROW_BASE, idx),
                row_desc,
                |row| {
                    row.text(
                        indexed_track_batch_key(KEY_TRACK_BATCH_RENAME_ROW_TEXT_BASE, idx),
                        format_rename_preview_row(
                            &entry.original_name,
                            &entry.candidate_name,
                            entry.changed,
                        ),
                        TextStyle::sized(12.0),
                    );
                    if let Some(issue) = &entry.issue {
                        row.badge(
                            indexed_track_batch_key(KEY_TRACK_BATCH_RENAME_ROW_ISSUE_BASE, idx),
                            BadgeDesc::label(issue_label(issue)),
                        );
                    }
                },
            );
        }
    }
}

fn build_color_mix_section(
    state: &TrackBatchPanelState,
    metrics: TrackBatchViewportMetrics,
    body: &mut ViewBuilder<'_>,
) {
    body.text(
        track_batch_key("track_batch.color.section_title"),
        COPY_SECTION_COLOR_ENGINE,
        TextStyle::sized(13.0),
    );
    let start_name = palette_spec(state.gradient_start_color)
        .map(|s| s.name)
        .unwrap_or("钴蓝");
    let end_name = palette_spec(state.gradient_end_color)
        .map(|s| s.name)
        .unwrap_or("兰紫");
    body.text(
        track_batch_key("track_batch.color.gradient_caption"),
        format_gradient_caption(start_name, end_name),
        TextStyle::sized(12.0),
    );

    let canvas_w = (metrics.width - 52.0).max(240.0);
    let grad_cmds = build_gradient_preview_commands(state, canvas_w, 34.0);
    body.canvas_draw_list(
        KEY_TRACK_BATCH_GRADIENT_CANVAS,
        Some(Vec2::new(canvas_w, 34.0)),
        grad_cmds,
    );
    body.declare_semantic(
        KEY_TRACK_BATCH_GRADIENT_CANVAS,
        Role::Canvas,
        COPY_ACC_GRADIENT_CANVAS,
    );

    let color_row = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .gap(6.0);
    body.container(
        track_batch_key("track_batch.color.ctrl_row"),
        color_row,
        |row| {
            let btns = [
                (
                    KEY_TRACK_BATCH_COLOR_START_BTN,
                    COPY_BTN_GRADIENT_START_NEXT,
                    ButtonVariant::Subtle,
                    TrackBatchAction::CycleGradientStartColor,
                ),
                (
                    KEY_TRACK_BATCH_COLOR_END_BTN,
                    COPY_BTN_GRADIENT_END_NEXT,
                    ButtonVariant::Subtle,
                    TrackBatchAction::CycleGradientEndColor,
                ),
                (
                    KEY_TRACK_BATCH_COLOR_CAT_BTN,
                    COPY_BTN_COLOR_BY_CATEGORY,
                    ButtonVariant::Secondary,
                    TrackBatchAction::ApplyColorByCategory,
                ),
                (
                    KEY_TRACK_BATCH_COLOR_GRADIENT_BTN,
                    COPY_BTN_COLOR_GRADIENT,
                    ButtonVariant::Primary,
                    TrackBatchAction::ApplyColorGradient,
                ),
            ];
            for (key, label, variant, action) in btns {
                let desc = ButtonDesc::new(Rect::ZERO, label)
                    .with_variant(variant)
                    .compact()
                    .with_accessible_name(label);
                row.button_action(key, desc, action);
                row.declare_semantic(key, Role::Button, label);
            }
        },
    );

    body.text(
        track_batch_key("track_batch.mix.section_title"),
        COPY_SECTION_MIX_BATCH,
        TextStyle::sized(13.0),
    );
    body.text(
        track_batch_key("track_batch.mix.pan_width_caption"),
        format_pan_width_caption(state.pan_spread.width * 100.0),
        TextStyle::sized(12.0),
    );
    let pan_cmds = build_pan_spread_commands(state, canvas_w, 64.0);
    body.canvas_draw_list(
        KEY_TRACK_BATCH_PAN_CANVAS,
        Some(Vec2::new(canvas_w, 64.0)),
        pan_cmds,
    );
    body.declare_semantic(
        KEY_TRACK_BATCH_PAN_CANVAS,
        Role::Canvas,
        COPY_ACC_PAN_CANVAS,
    );

    let mix_row = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .gap(6.0);
    body.container(
        track_batch_key("track_batch.mix.ctrl_row"),
        mix_row,
        |row| {
            let alt_label = if state.pan_spread.alternate_sides {
                COPY_BTN_PAN_ALTERNATE_ON
            } else {
                COPY_BTN_PAN_ALTERNATE_OFF
            };
            let btns = [
                (
                    KEY_TRACK_BATCH_GAIN_DOWN_BTN,
                    COPY_BTN_GAIN_DOWN,
                    ButtonVariant::Subtle,
                    TrackBatchAction::AdjustSelectedGainDb(-1.0),
                ),
                (
                    KEY_TRACK_BATCH_GAIN_UP_BTN,
                    COPY_BTN_GAIN_UP,
                    ButtonVariant::Subtle,
                    TrackBatchAction::AdjustSelectedGainDb(1.0),
                ),
                (
                    KEY_TRACK_BATCH_PAN_NARROW_BTN,
                    COPY_BTN_PAN_NARROW,
                    ButtonVariant::Subtle,
                    TrackBatchAction::AdjustPanSpreadWidth(-0.1),
                ),
                (
                    KEY_TRACK_BATCH_PAN_WIDE_BTN,
                    COPY_BTN_PAN_WIDE,
                    ButtonVariant::Subtle,
                    TrackBatchAction::AdjustPanSpreadWidth(0.1),
                ),
                (
                    KEY_TRACK_BATCH_PAN_ALT_BTN,
                    alt_label,
                    if state.pan_spread.alternate_sides {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    },
                    TrackBatchAction::TogglePanAlternateSides,
                ),
                (
                    KEY_TRACK_BATCH_PAN_APPLY_BTN,
                    COPY_BTN_APPLY_PAN_SPREAD,
                    ButtonVariant::Primary,
                    TrackBatchAction::ApplyPanSpread,
                ),
            ];
            for (key, label, variant, action) in btns {
                let desc = ButtonDesc::new(Rect::ZERO, label)
                    .with_variant(variant)
                    .compact()
                    .with_accessible_name(label);
                row.button_action(key, desc, action);
                row.declare_semantic(key, Role::Button, label);
            }
        },
    );
}

fn build_visibility_section(state: &TrackBatchPanelState, body: &mut ViewBuilder<'_>) {
    body.text(
        track_batch_key("track_batch.vis.flags_title"),
        COPY_SECTION_VISIBILITY_FLAGS,
        TextStyle::sized(13.0),
    );
    let flag_row = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .gap(6.0);
    body.container(
        track_batch_key("track_batch.vis.flag_row"),
        flag_row,
        |row| {
            let flags = [
                (
                    KEY_TRACK_BATCH_HIDE_EMPTY_BTN,
                    state.visibility_filter.hide_empty,
                    if state.visibility_filter.hide_empty {
                        COPY_BTN_HIDE_EMPTY_ON
                    } else {
                        COPY_BTN_HIDE_EMPTY_OFF
                    },
                    TrackBatchAction::ToggleHideEmpty,
                ),
                (
                    KEY_TRACK_BATCH_HIDE_MUTED_BTN,
                    state.visibility_filter.hide_muted,
                    if state.visibility_filter.hide_muted {
                        COPY_BTN_HIDE_MUTED_ON
                    } else {
                        COPY_BTN_HIDE_MUTED_OFF
                    },
                    TrackBatchAction::ToggleHideMuted,
                ),
                (
                    KEY_TRACK_BATCH_HIDE_FROZEN_BTN,
                    state.visibility_filter.hide_frozen,
                    if state.visibility_filter.hide_frozen {
                        COPY_BTN_HIDE_FROZEN_ON
                    } else {
                        COPY_BTN_HIDE_FROZEN_OFF
                    },
                    TrackBatchAction::ToggleHideFrozen,
                ),
            ];
            for (key, active, label, action) in flags {
                let desc = ButtonDesc::new(Rect::ZERO, label)
                    .with_variant(if active {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(label);
                row.button_action(key, desc, action);
                row.declare_semantic(key, Role::Button, label);
            }
            let reset_desc = ButtonDesc::new(Rect::ZERO, COPY_BTN_RESET_FILTER)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_BTN_RESET_FILTER);
            row.button_action(
                KEY_TRACK_BATCH_RESET_FILTER_BTN,
                reset_desc,
                TrackBatchAction::ResetVisibilityFilter,
            );
            let apply_desc = ButtonDesc::new(Rect::ZERO, COPY_BTN_APPLY_VISIBILITY)
                .with_variant(ButtonVariant::Primary)
                .compact()
                .with_accessible_name(COPY_BTN_APPLY_VISIBILITY);
            row.button_action(
                KEY_TRACK_BATCH_APPLY_VIS_BTN,
                apply_desc,
                TrackBatchAction::ApplyVisibilityFilter,
            );
        },
    );

    body.text(
        track_batch_key("track_batch.vis.cat_title"),
        COPY_SECTION_VISIBILITY_CATEGORIES,
        TextStyle::sized(13.0),
    );
    let cat_row = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .gap(6.0);
    body.container(track_batch_key("track_batch.vis.cat_row"), cat_row, |row| {
        for (idx, cat) in TrackInstrumentCategory::ALL.iter().copied().enumerate() {
            let active = state.visibility_filter.categories.contains(&cat);
            let label = cat.chinese_label();
            let key = indexed_track_batch_key(KEY_TRACK_BATCH_VIS_CAT_BTN_BASE, idx);
            let desc = ButtonDesc::new(Rect::ZERO, label)
                .with_variant(if active {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(label);
            row.button_action(key, desc, TrackBatchAction::ToggleVisibilityCategory(cat));
            row.declare_semantic(key, Role::Button, label);
        }
    });

    body.text(
        track_batch_key("track_batch.vis.result_title"),
        COPY_SECTION_VISIBILITY_RESULT,
        TextStyle::sized(13.0),
    );
    body.badge(
        track_batch_key("track_batch.vis.summary_badge"),
        BadgeDesc::label(format_visibility_summary(
            state.visibility_summary.visible_track_ids.len(),
            state.visibility_summary.hidden_track_ids.len(),
            state.visibility_summary.total_tracks,
        )),
    );
}

fn build_presets_section(state: &TrackBatchPanelState, body: &mut ViewBuilder<'_>) {
    body.text(
        track_batch_key("track_batch.preset.actions_title"),
        COPY_SECTION_PRESET_ACTIONS,
        TextStyle::sized(13.0),
    );
    let save_desc = ButtonDesc::new(Rect::ZERO, COPY_BTN_SAVE_PRESET)
        .with_variant(ButtonVariant::Primary)
        .compact()
        .with_accessible_name(COPY_BTN_SAVE_PRESET);
    let next_id = format!("preset_{}", state.preset_library.len() + 1);
    let next_name = format!("通道条模板 {}", state.preset_library.len() + 1);
    body.button_action(
        KEY_TRACK_BATCH_PRESET_SAVE_BTN,
        save_desc,
        TrackBatchAction::SavePrimaryTrackAsPreset {
            preset_id: next_id,
            preset_name: next_name,
            tags: vec!["自定义".to_string()],
        },
    );

    body.text(
        track_batch_key("track_batch.preset.list_title"),
        COPY_SECTION_PRESET_LIST,
        TextStyle::sized(13.0),
    );
    let matched = state
        .preset_library
        .search(&state.preset_search_query, state.preset_category_filter);
    if matched.is_empty() {
        body.text(
            track_batch_key("track_batch.preset.empty_hint"),
            COPY_PRESET_EMPTY_HINT,
            TextStyle::sized(12.0),
        );
    } else {
        for (idx, preset) in matched.into_iter().take(8).enumerate() {
            let row_desc = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .gap(8.0);
            body.container(
                indexed_track_batch_key(KEY_TRACK_BATCH_PRESET_ROW_BASE, idx),
                row_desc,
                |row| {
                    row.text(
                        indexed_track_batch_key(KEY_TRACK_BATCH_PRESET_NAME_BASE, idx),
                        preset.name.as_str(),
                        TextStyle::sized(13.0),
                    );
                    row.badge(
                        indexed_track_batch_key(KEY_TRACK_BATCH_PRESET_META_BASE, idx),
                        BadgeDesc::label(format_preset_meta(
                            preset.category.chinese_label(),
                            preset.patch.nodes.len(),
                            preset.sends.len(),
                        )),
                    );
                    let load_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_LOAD_PRESET)
                        .with_variant(ButtonVariant::Secondary)
                        .compact()
                        .with_accessible_name(COPY_BTN_LOAD_PRESET);
                    row.button_action(
                        indexed_track_batch_key(KEY_TRACK_BATCH_PRESET_LOAD_BASE, idx),
                        load_btn,
                        TrackBatchAction::LoadPresetToSelectedTracks {
                            preset_id: preset.id.clone(),
                        },
                    );
                },
            );
        }
    }
}
