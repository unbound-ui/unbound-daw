use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, ScrollViewConfig,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_daw_core::freeze_rollback::AbListenSource;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::{ThemeKind, Token};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::design_system::{
    CanvasSemanticPalette, ElevationCard, RadiusScale, SpacingScale, TypographyRole,
    format_db_tabular, format_lufs_tabular, tabular_text_style, text_style, truncate_with_ellipsis,
};

use super::copy::{
    COPY_AB_LOUDNESS_OFF, COPY_AB_LOUDNESS_ON, COPY_AB_MATCH_OK, COPY_AB_PEAK_WARN,
    COPY_AB_SOURCE_FROZEN, COPY_AB_SOURCE_LIVE, COPY_AB_TAIL_WARN, COPY_AB_TITLE,
    COPY_AB_TOGGLE_BTN, COPY_ACC_AB_CANVAS, COPY_ACC_CACHE_CANVAS, COPY_ACC_PARTIAL_CANVAS,
    COPY_ACC_ROOT, COPY_BATCH_BTN_FREEZE, COPY_BATCH_BTN_UNFREEZE, COPY_BATCH_EMPTY,
    COPY_BATCH_SELECTED, COPY_BATCH_STATE_FULL, COPY_BATCH_STATE_LIVE, COPY_BATCH_STATE_PARTIAL,
    COPY_BATCH_TITLE, COPY_BATCH_UNSELECTED, COPY_CACHE_CLEANUP_BTN, COPY_CACHE_CONFIRM_NO,
    COPY_CACHE_CONFIRM_TITLE, COPY_CACHE_CONFIRM_YES, COPY_CACHE_SAFE_HINT, COPY_PANEL_SUBTITLE,
    COPY_PANEL_TITLE, COPY_PARTIAL_BTN_APPLY, COPY_PARTIAL_BTN_UNFREEZE, COPY_PARTIAL_DESC,
    COPY_PARTIAL_EMPTY, COPY_PARTIAL_SENDS_OPEN, COPY_PARTIAL_SLOT_CUTOFF,
    COPY_PARTIAL_SLOT_FROZEN, COPY_PARTIAL_SLOT_LIVE, COPY_PARTIAL_TITLE,
    COPY_ROLLBACK_CONFIRM_DESC, COPY_ROLLBACK_CONFIRM_NO, COPY_ROLLBACK_CONFIRM_TITLE,
    COPY_ROLLBACK_CONFIRM_YES, COPY_STACK_ACTIVE_BADGE, COPY_STACK_BTN_DERIVE,
    COPY_STACK_BTN_ROLLBACK, COPY_STACK_EMPTY, COPY_STACK_TITLE, COPY_TAB_BATCH, COPY_TAB_PARTIAL,
    COPY_TAB_STACK, COPY_THEME_DARK, COPY_THEME_LIGHT, format_ab_metrics_summary,
    format_bytes_human, format_orphan_summary, format_slot_title, format_snapshot_meta,
};
use super::state::FreezeRollbackViewState;
use super::types::{
    FreezeRollbackAction, FreezeRollbackTab, FreezeRollbackViewportMetrics, KEY_FR_AB_CANVAS,
    KEY_FR_AB_LOUDNESS_BTN, KEY_FR_AB_STRIP, KEY_FR_AB_TOGGLE_BTN, KEY_FR_APPLY_PARTIAL_BTN,
    KEY_FR_BATCH_FREEZE_BTN, KEY_FR_BATCH_PANEL, KEY_FR_BATCH_TRACK_BTN_BASE,
    KEY_FR_BATCH_UNFREEZE_BTN, KEY_FR_CACHE_CANVAS, KEY_FR_CACHE_CLEANUP_BTN,
    KEY_FR_CACHE_CONFIRM_BANNER, KEY_FR_CACHE_CONFIRM_NO_BTN, KEY_FR_CACHE_CONFIRM_YES_BTN,
    KEY_FR_HEADER, KEY_FR_PARTIAL_CANVAS, KEY_FR_PARTIAL_PANEL, KEY_FR_ROLLBACK_CONFIRM_BANNER,
    KEY_FR_ROLLBACK_CONFIRM_NO_BTN, KEY_FR_ROLLBACK_CONFIRM_YES_BTN, KEY_FR_ROOT, KEY_FR_SCROLL,
    KEY_FR_SLOT_BTN_BASE, KEY_FR_STACK_DERIVE_BTN_BASE, KEY_FR_STACK_PANEL,
    KEY_FR_STACK_ROLLBACK_BTN_BASE, KEY_FR_STACK_ROW_BASE, KEY_FR_STATUS_TEXT,
    KEY_FR_TAB_BATCH_BTN, KEY_FR_TAB_PARTIAL_BTN, KEY_FR_TAB_ROW, KEY_FR_TAB_STACK_BTN,
    KEY_FR_UNFREEZE_PARTIAL_BTN, freeze_rollback_key, indexed_freeze_rollback_key,
};

fn lufs_to_ratio(lufs: f32) -> f32 {
    if !lufs.is_finite() {
        return 0.0;
    }
    ((lufs + 48.0) / 48.0).clamp(0.0, 1.0)
}

pub fn build_ab_meter_comparison_commands(
    state: &FreezeRollbackViewState,
    canvas_w: f32,
    canvas_h: f32,
) -> Vec<Draw2dCommand> {
    let palette = CanvasSemanticPalette::from_theme_kind(state.theme);
    let bg = palette.meter_track_bg.to_draw2d();
    let border = palette.border_strong.to_draw2d();
    let frozen_bar = palette.eq_channel_draw2d(1);
    let live_bar = palette.meter_green.to_draw2d();
    let active_marker = palette.playhead.to_draw2d();
    let peak_hold_color = palette.meter_peak_hold.to_draw2d();

    let inner_w = (canvas_w - 8.0).max(12.0);
    let half_h = ((canvas_h - 10.0) * 0.5).max(4.0);
    let frozen_w = (inner_w * lufs_to_ratio(state.ab_state.frozen_lufs)).max(4.0);
    let live_w = (inner_w * lufs_to_ratio(state.ab_state.live_lufs)).max(4.0);
    let frozen_peak_x = 4.0 + inner_w * state.frozen_peak_hold.normalized_level(-48.0, 0.0);
    let live_peak_x = 4.0 + inner_w * state.live_peak_hold.normalized_level(-48.0, 0.0);

    let mut cmds = Vec::with_capacity(7);
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, canvas_w, canvas_h),
        fill: bg,
        stroke: border,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(4.0, 3.0, frozen_w, half_h),
        fill: frozen_bar,
        stroke: frozen_bar,
        stroke_width: 0.0,
        opacity: if state.ab_state.active_source == AbListenSource::FrozenAudio {
            0.98
        } else {
            0.52
        },
    });
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(4.0, 6.0 + half_h, live_w, half_h),
        fill: live_bar,
        stroke: live_bar,
        stroke_width: 0.0,
        opacity: if state.ab_state.active_source == AbListenSource::LiveSource {
            0.98
        } else {
            0.52
        },
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(frozen_peak_x, 3.0),
        end: Vec2::new(frozen_peak_x, 3.0 + half_h),
        color: peak_hold_color,
        width: 2.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(live_peak_x, 6.0 + half_h),
        end: Vec2::new(live_peak_x, 6.0 + half_h * 2.0),
        color: peak_hold_color,
        width: 2.0,
        opacity: 1.0,
    });
    let marker_x = match state.ab_state.active_source {
        AbListenSource::FrozenAudio => 4.0 + frozen_w,
        AbListenSource::LiveSource => 4.0 + live_w,
    };
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(marker_x, 2.0),
        end: Vec2::new(marker_x, (canvas_h - 2.0).max(2.0)),
        color: active_marker,
        width: 2.0,
        opacity: 0.95,
    });
    cmds
}

pub fn build_slot_freeze_chain_commands(
    state: &FreezeRollbackViewState,
    canvas_w: f32,
    canvas_h: f32,
) -> Vec<Draw2dCommand> {
    let palette = CanvasSemanticPalette::from_theme_kind(state.theme);
    let bg = palette.canvas_bg.to_draw2d();
    let border = palette.border_strong.to_draw2d();
    let frozen_fill = palette.eq_channel_draw2d(1);
    let live_fill = palette.status_success.to_draw2d();
    let divider_color = palette.status_warning.to_draw2d();

    let mut cmds = Vec::with_capacity(state.fx_slots.len() + 3);
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, canvas_w, canvas_h),
        fill: bg,
        stroke: border,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    if state.fx_slots.is_empty() {
        return cmds;
    }

    let count = state.fx_slots.len() as f32;
    let gap = 6.0;
    let slot_w = ((canvas_w - 12.0 - gap * (count - 1.0)) / count).max(16.0);
    let slot_h = (canvas_h - 10.0).max(10.0);
    let cutoff = state.selected_freeze_slot;

    for (idx, slot) in state.fx_slots.iter().enumerate() {
        let x = 6.0 + idx as f32 * (slot_w + gap);
        let is_in_freeze = state
            .active_freeze_up_to_slot
            .map_or(idx <= cutoff, |active| slot.slot_index <= active);
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(x, 5.0, slot_w, slot_h),
            fill: if is_in_freeze { frozen_fill } else { live_fill },
            stroke: border,
            stroke_width: 1.0,
            opacity: if slot.is_bypassed { 0.45 } else { 0.92 },
        });
        if idx == cutoff && idx + 1 < state.fx_slots.len() {
            let cut_x = x + slot_w + gap * 0.5;
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(cut_x, 2.0),
                end: Vec2::new(cut_x, (canvas_h - 2.0).max(2.0)),
                color: divider_color,
                width: 2.0,
                opacity: 1.0,
            });
        }
    }
    cmds
}

pub fn build_cache_usage_bar_commands(
    state: &FreezeRollbackViewState,
    canvas_w: f32,
    canvas_h: f32,
) -> Vec<Draw2dCommand> {
    let palette = CanvasSemanticPalette::from_theme_kind(state.theme);
    let bg = palette.canvas_bg.to_draw2d();
    let border = palette.border_strong.to_draw2d();
    let active_color = palette.eq_channel_draw2d(1);
    let orphan_color = palette.status_warning.to_draw2d();

    let inner_w = (canvas_w - 4.0).max(0.0);
    let inner_h = (canvas_h - 4.0).max(0.0);
    let total = state.total_cache_bytes.max(1) as f32;
    let orphan_ratio = (state.reclaimable_orphan_bytes as f32 / total).clamp(0.0, 1.0);
    let active_ratio = (1.0 - orphan_ratio).clamp(0.0, 1.0);
    let active_w = inner_w * active_ratio;
    let orphan_w = inner_w * orphan_ratio;

    let mut cmds = Vec::with_capacity(4);
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, canvas_w, canvas_h),
        fill: bg,
        stroke: border,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    if active_w > 0.5 && state.total_cache_bytes > 0 {
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(2.0, 2.0, active_w, inner_h),
            fill: active_color,
            stroke: active_color,
            stroke_width: 0.0,
            opacity: 0.92,
        });
    }
    if orphan_w > 0.5 && state.reclaimable_orphan_bytes > 0 {
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(2.0 + active_w, 2.0, orphan_w, inner_h),
            fill: orphan_color,
            stroke: orphan_color,
            stroke_width: 0.0,
            opacity: 0.92,
        });
    }
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(2.0 + active_w, 1.0),
        end: Vec2::new(2.0 + active_w, (canvas_h - 1.0).max(1.0)),
        color: border,
        width: 1.0,
        opacity: 0.85,
    });
    cmds
}

fn build_ab_comparison_strip(
    state: &FreezeRollbackViewState,
    metrics: FreezeRollbackViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let summary = state.ab_state.difference_summary();
    let strip_card = ElevationCard::raised()
        .with_width(Dim::percent(100.0))
        .with_spacing(SpacingScale::Card)
        .with_radius(RadiusScale::Card);
    strip_card.build(KEY_FR_AB_STRIP, view, |strip| {
        let top_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(SpacingScale::Card.gap_px());
        strip.container(freeze_rollback_key("daw_fr_ab_top_row"), top_row, |row| {
            row.text(
                freeze_rollback_key("daw_fr_ab_title"),
                COPY_AB_TITLE,
                text_style(TypographyRole::SectionTitle),
            );
            let source_text = match state.ab_state.active_source {
                AbListenSource::FrozenAudio => COPY_AB_SOURCE_FROZEN,
                AbListenSource::LiveSource => COPY_AB_SOURCE_LIVE,
            };
            row.badge(
                freeze_rollback_key("daw_fr_ab_source_badge"),
                BadgeDesc::label(source_text),
            );
            let toggle_btn = ButtonDesc::new(Rect::ZERO, COPY_AB_TOGGLE_BTN)
                .with_variant(ButtonVariant::Primary)
                .compact()
                .with_accessible_name(COPY_AB_TOGGLE_BTN);
            row.button_action(
                KEY_FR_AB_TOGGLE_BTN,
                toggle_btn,
                FreezeRollbackAction::ToggleAbSource,
            );
            let loudness_label = if state.ab_state.loudness_match_enabled {
                COPY_AB_LOUDNESS_ON
            } else {
                COPY_AB_LOUDNESS_OFF
            };
            let loudness_btn = ButtonDesc::new(Rect::ZERO, loudness_label)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(loudness_label);
            row.button_action(
                KEY_FR_AB_LOUDNESS_BTN,
                loudness_btn,
                FreezeRollbackAction::ToggleLoudnessMatch,
            );
        });

        let canvas_w = (metrics.width_px - 44.0).max(260.0);
        let canvas_h = 26.0;
        let cmds = build_ab_meter_comparison_commands(state, canvas_w, canvas_h);
        strip.canvas_draw_list(KEY_FR_AB_CANVAS, Some(Vec2::new(canvas_w, canvas_h)), cmds);
        strip.declare_semantic(KEY_FR_AB_CANVAS, Role::Canvas, COPY_ACC_AB_CANVAS);

        let info_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(SpacingScale::Card.gap_px());
        strip.container(freeze_rollback_key("daw_fr_ab_info_row"), info_row, |row| {
            row.text(
                freeze_rollback_key("daw_fr_ab_lufs_readout"),
                format!(
                    "冻结 {} / 峰值 {} · 实时 {} / 峰值 {}",
                    format_lufs_tabular(state.ab_state.frozen_lufs),
                    format_db_tabular(state.frozen_peak_hold.peak_db()),
                    format_lufs_tabular(state.ab_state.live_lufs),
                    format_db_tabular(state.live_peak_hold.peak_db()),
                ),
                tabular_text_style(TypographyRole::MicroReadout),
            );
            row.text(
                freeze_rollback_key("daw_fr_ab_metrics"),
                format_ab_metrics_summary(
                    summary.loudness_delta_lu,
                    summary.peak_delta_db,
                    summary.tail_delta_ms,
                    summary.compensation_gain_db,
                ),
                tabular_text_style(TypographyRole::MicroReadout),
            );
            if summary.peak_warning {
                row.badge(
                    freeze_rollback_key("daw_fr_ab_peak_warn"),
                    BadgeDesc::label(COPY_AB_PEAK_WARN),
                );
            }
            if summary.tail_truncated_warning {
                row.badge(
                    freeze_rollback_key("daw_fr_ab_tail_warn"),
                    BadgeDesc::label(COPY_AB_TAIL_WARN),
                );
            }
            if !summary.peak_warning && !summary.tail_truncated_warning {
                row.badge(
                    freeze_rollback_key("daw_fr_ab_ok"),
                    BadgeDesc::label(COPY_AB_MATCH_OK),
                );
            }
        });
    });
}

pub fn build_rollback_stack_section(
    state: &FreezeRollbackViewState,
    metrics: FreezeRollbackViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let panel_spacing = if metrics.narrow {
        SpacingScale::Standard
    } else {
        SpacingScale::Modal
    };
    let panel_card = ElevationCard::raised()
        .with_width(Dim::percent(100.0))
        .with_spacing(panel_spacing)
        .with_radius(RadiusScale::Card);
    panel_card.build(KEY_FR_STACK_PANEL, view, |panel| {
        panel.text(
            freeze_rollback_key("daw_fr_stack_title"),
            COPY_STACK_TITLE,
            text_style(TypographyRole::PanelTitle),
        );

        if state.pending_rollback_confirm.is_some() {
            let banner_desc = ElevationCard::overlay()
                .with_width(Dim::percent(100.0))
                .with_spacing(SpacingScale::Card)
                .with_radius(RadiusScale::Control)
                .to_raw_node_desc()
                .fill(Token::ACCENT_SOFT.raw());
            panel.container(KEY_FR_ROLLBACK_CONFIRM_BANNER, banner_desc, |banner| {
                banner.text(
                    freeze_rollback_key("daw_fr_confirm_title"),
                    COPY_ROLLBACK_CONFIRM_TITLE,
                    text_style(TypographyRole::SectionTitle),
                );
                banner.text(
                    freeze_rollback_key("daw_fr_confirm_desc"),
                    COPY_ROLLBACK_CONFIRM_DESC,
                    text_style(TypographyRole::CaptionLabel),
                );
                let btn_row = RawNodeDesc::container().row().gap(8.0);
                banner.container(freeze_rollback_key("daw_fr_confirm_btns"), btn_row, |row| {
                    let yes_btn = ButtonDesc::new(Rect::ZERO, COPY_ROLLBACK_CONFIRM_YES)
                        .with_variant(ButtonVariant::Primary)
                        .compact()
                        .with_accessible_name(COPY_ROLLBACK_CONFIRM_YES);
                    row.button_action(
                        KEY_FR_ROLLBACK_CONFIRM_YES_BTN,
                        yes_btn,
                        FreezeRollbackAction::ConfirmRollback,
                    );
                    let no_btn = ButtonDesc::new(Rect::ZERO, COPY_ROLLBACK_CONFIRM_NO)
                        .with_variant(ButtonVariant::Subtle)
                        .compact()
                        .with_accessible_name(COPY_ROLLBACK_CONFIRM_NO);
                    row.button_action(
                        KEY_FR_ROLLBACK_CONFIRM_NO_BTN,
                        no_btn,
                        FreezeRollbackAction::CancelRollbackConfirm,
                    );
                });
            });
        }

        if state.rollback_rows.is_empty() {
            panel.text(
                freeze_rollback_key("daw_fr_stack_empty"),
                COPY_STACK_EMPTY,
                text_style(TypographyRole::Body),
            );
            return;
        }

        for (idx, row_item) in state.rollback_rows.iter().enumerate() {
            let row_key = indexed_freeze_rollback_key(KEY_FR_STACK_ROW_BASE, idx);
            let mut row_desc = ElevationCard::sunken()
                .row()
                .with_width(Dim::percent(100.0))
                .with_spacing(SpacingScale::Standard)
                .with_radius(RadiusScale::Control)
                .to_raw_node_desc();
            if row_item.is_active {
                row_desc = row_desc.fill(Token::ACCENT_SOFT.raw());
            }
            panel.container(row_key, row_desc, |row| {
                let info_col = RawNodeDesc::container()
                    .column()
                    .flex_grow(1.0)
                    .gap(SpacingScale::Compact.gap_px());
                row.container(
                    indexed_freeze_rollback_key(freeze_rollback_key("daw_fr_stack_info"), idx),
                    info_col,
                    |col| {
                        col.text(
                            indexed_freeze_rollback_key(
                                freeze_rollback_key("daw_fr_stack_label"),
                                idx,
                            ),
                            if metrics.narrow {
                                truncate_with_ellipsis(&row_item.label, 24)
                            } else {
                                row_item.label.clone()
                            },
                            text_style(TypographyRole::Body),
                        );
                        col.text(
                            indexed_freeze_rollback_key(
                                freeze_rollback_key("daw_fr_stack_meta"),
                                idx,
                            ),
                            format_snapshot_meta(
                                row_item.version_number,
                                row_item.midi_clip_count,
                                row_item.automation_lane_count,
                            ),
                            text_style(TypographyRole::CaptionLabel),
                        );
                    },
                );
                if row_item.is_active {
                    row.badge(
                        indexed_freeze_rollback_key(
                            freeze_rollback_key("daw_fr_stack_active"),
                            idx,
                        ),
                        BadgeDesc::label(COPY_STACK_ACTIVE_BADGE),
                    );
                }
                let rollback_btn = ButtonDesc::new(Rect::ZERO, COPY_STACK_BTN_ROLLBACK)
                    .with_variant(ButtonVariant::Primary)
                    .compact()
                    .with_accessible_name(format!("回滚至 {}", row_item.label));
                row.button_action(
                    indexed_freeze_rollback_key(KEY_FR_STACK_ROLLBACK_BTN_BASE, idx),
                    rollback_btn,
                    FreezeRollbackAction::RequestRollback(row_item.snapshot_id),
                );
                let derive_btn = ButtonDesc::new(Rect::ZERO, COPY_STACK_BTN_DERIVE)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(format!("从 {} 派生对照轨", row_item.label));
                row.button_action(
                    indexed_freeze_rollback_key(KEY_FR_STACK_DERIVE_BTN_BASE, idx),
                    derive_btn,
                    FreezeRollbackAction::RequestDeriveComparisonTrack(row_item.snapshot_id),
                );
            });
        }
    });
}

pub fn build_partial_slot_freeze_section(
    state: &FreezeRollbackViewState,
    metrics: FreezeRollbackViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let panel_spacing = if metrics.narrow {
        SpacingScale::Standard
    } else {
        SpacingScale::Modal
    };
    let panel_card = ElevationCard::raised()
        .with_width(Dim::percent(100.0))
        .with_spacing(panel_spacing)
        .with_radius(RadiusScale::Card);
    panel_card.build(KEY_FR_PARTIAL_PANEL, view, |panel| {
        panel.text(
            freeze_rollback_key("daw_fr_partial_title"),
            COPY_PARTIAL_TITLE,
            text_style(TypographyRole::PanelTitle),
        );
        panel.text(
            freeze_rollback_key("daw_fr_partial_desc"),
            COPY_PARTIAL_DESC,
            text_style(TypographyRole::CaptionLabel),
        );

        let canvas_w = (metrics.width_px - 48.0).max(260.0);
        let canvas_h = 30.0;
        let chain_cmds = build_slot_freeze_chain_commands(state, canvas_w, canvas_h);
        panel.canvas_draw_list(
            KEY_FR_PARTIAL_CANVAS,
            Some(Vec2::new(canvas_w, canvas_h)),
            chain_cmds,
        );
        panel.declare_semantic(KEY_FR_PARTIAL_CANVAS, Role::Canvas, COPY_ACC_PARTIAL_CANVAS);

        if state.fx_slots.is_empty() {
            panel.text(
                freeze_rollback_key("daw_fr_partial_empty"),
                COPY_PARTIAL_EMPTY,
                text_style(TypographyRole::Body),
            );
            return;
        }

        for (idx, slot) in state.fx_slots.iter().enumerate() {
            let mut row_desc = ElevationCard::sunken()
                .row()
                .with_width(Dim::percent(100.0))
                .with_spacing(SpacingScale::Standard)
                .with_radius(RadiusScale::Control)
                .to_raw_node_desc();
            if slot.slot_index == state.selected_freeze_slot {
                row_desc = row_desc.fill(Token::ACCENT_SOFT.raw());
            }
            panel.container(
                indexed_freeze_rollback_key(freeze_rollback_key("daw_fr_slot_row"), idx),
                row_desc,
                |row| {
                    row.text(
                        indexed_freeze_rollback_key(freeze_rollback_key("daw_fr_slot_name"), idx),
                        format_slot_title(slot.slot_index, &slot.display_name),
                        text_style(TypographyRole::Body),
                    );
                    row.badge(
                        indexed_freeze_rollback_key(freeze_rollback_key("daw_fr_slot_state"), idx),
                        BadgeDesc::label(if slot.is_frozen {
                            COPY_PARTIAL_SLOT_FROZEN
                        } else {
                            COPY_PARTIAL_SLOT_LIVE
                        }),
                    );
                    let select_btn = ButtonDesc::new(Rect::ZERO, COPY_PARTIAL_SLOT_CUTOFF)
                        .with_variant(if slot.slot_index == state.selected_freeze_slot {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Subtle
                        })
                        .compact()
                        .with_accessible_name(format!(
                            "选择槽位 {} 为冻结截止点",
                            slot.slot_index + 1
                        ));
                    row.button_action(
                        indexed_freeze_rollback_key(KEY_FR_SLOT_BTN_BASE, idx),
                        select_btn,
                        FreezeRollbackAction::SelectFreezeSlot(slot.slot_index),
                    );
                },
            );
        }

        let action_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        panel.container(
            freeze_rollback_key("daw_fr_partial_actions"),
            action_row,
            |row| {
                let apply_btn = ButtonDesc::new(Rect::ZERO, COPY_PARTIAL_BTN_APPLY)
                    .with_variant(ButtonVariant::Primary)
                    .compact()
                    .with_accessible_name(COPY_PARTIAL_BTN_APPLY);
                row.button_action(
                    KEY_FR_APPLY_PARTIAL_BTN,
                    apply_btn,
                    FreezeRollbackAction::ApplyPartialSlotFreeze,
                );
                let unfreeze_btn = ButtonDesc::new(Rect::ZERO, COPY_PARTIAL_BTN_UNFREEZE)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(COPY_PARTIAL_BTN_UNFREEZE);
                row.button_action(
                    KEY_FR_UNFREEZE_PARTIAL_BTN,
                    unfreeze_btn,
                    FreezeRollbackAction::UnfreezeTrack,
                );
                row.badge(
                    freeze_rollback_key("daw_fr_partial_sends_badge"),
                    BadgeDesc::label(COPY_PARTIAL_SENDS_OPEN),
                );
            },
        );
    });
}

pub fn build_batch_and_cache_section(
    state: &FreezeRollbackViewState,
    metrics: FreezeRollbackViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let panel_spacing = if metrics.narrow {
        SpacingScale::Standard
    } else {
        SpacingScale::Modal
    };
    let panel_card = ElevationCard::raised()
        .with_width(Dim::percent(100.0))
        .with_spacing(panel_spacing)
        .with_radius(RadiusScale::Card);
    panel_card.build(KEY_FR_BATCH_PANEL, view, |panel| {
        panel.text(
            freeze_rollback_key("daw_fr_batch_title"),
            COPY_BATCH_TITLE,
            text_style(TypographyRole::PanelTitle),
        );

        let canvas_w = (metrics.width_px - 48.0).max(260.0);
        let canvas_h = 20.0;
        let cache_cmds = build_cache_usage_bar_commands(state, canvas_w, canvas_h);
        panel.canvas_draw_list(
            KEY_FR_CACHE_CANVAS,
            Some(Vec2::new(canvas_w, canvas_h)),
            cache_cmds,
        );
        panel.declare_semantic(KEY_FR_CACHE_CANVAS, Role::Canvas, COPY_ACC_CACHE_CANVAS);

        panel.text(
            freeze_rollback_key("daw_fr_orphan_summary"),
            format_orphan_summary(state.orphan_file_count, state.reclaimable_orphan_bytes),
            text_style(TypographyRole::Body),
        );
        panel.text(
            freeze_rollback_key("daw_fr_cache_safe_hint"),
            COPY_CACHE_SAFE_HINT,
            text_style(TypographyRole::CaptionLabel),
        );

        if state.pending_cleanup_confirm {
            let confirm_desc = ElevationCard::overlay()
                .row()
                .with_width(Dim::percent(100.0))
                .with_spacing(SpacingScale::Standard)
                .with_radius(RadiusScale::Control)
                .to_raw_node_desc()
                .fill(Token::ACCENT_SOFT.raw());
            panel.container(KEY_FR_CACHE_CONFIRM_BANNER, confirm_desc, |row| {
                row.text(
                    freeze_rollback_key("daw_fr_cache_confirm_title"),
                    COPY_CACHE_CONFIRM_TITLE,
                    text_style(TypographyRole::Body),
                );
                let yes_btn = ButtonDesc::new(Rect::ZERO, COPY_CACHE_CONFIRM_YES)
                    .with_variant(ButtonVariant::Primary)
                    .compact()
                    .with_accessible_name(COPY_CACHE_CONFIRM_YES);
                row.button_action(
                    KEY_FR_CACHE_CONFIRM_YES_BTN,
                    yes_btn,
                    FreezeRollbackAction::ConfirmOrphanCacheCleanup,
                );
                let no_btn = ButtonDesc::new(Rect::ZERO, COPY_CACHE_CONFIRM_NO)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(COPY_CACHE_CONFIRM_NO);
                row.button_action(
                    KEY_FR_CACHE_CONFIRM_NO_BTN,
                    no_btn,
                    FreezeRollbackAction::CancelOrphanCacheCleanup,
                );
            });
        }

        let toolbar_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        panel.container(
            freeze_rollback_key("daw_fr_batch_toolbar"),
            toolbar_desc,
            |row| {
                let freeze_btn = ButtonDesc::new(Rect::ZERO, COPY_BATCH_BTN_FREEZE)
                    .with_variant(ButtonVariant::Primary)
                    .compact()
                    .with_accessible_name(COPY_BATCH_BTN_FREEZE);
                row.button_action(
                    KEY_FR_BATCH_FREEZE_BTN,
                    freeze_btn,
                    FreezeRollbackAction::ExecuteBatchFreeze,
                );
                let unfreeze_btn = ButtonDesc::new(Rect::ZERO, COPY_BATCH_BTN_UNFREEZE)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(COPY_BATCH_BTN_UNFREEZE);
                row.button_action(
                    KEY_FR_BATCH_UNFREEZE_BTN,
                    unfreeze_btn,
                    FreezeRollbackAction::ExecuteBatchUnfreeze,
                );
                let cleanup_btn = ButtonDesc::new(Rect::ZERO, COPY_CACHE_CLEANUP_BTN)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(COPY_CACHE_CLEANUP_BTN);
                row.button_action(
                    KEY_FR_CACHE_CLEANUP_BTN,
                    cleanup_btn,
                    FreezeRollbackAction::RequestOrphanCacheCleanup,
                );
            },
        );

        if state.batch_rows.is_empty() {
            panel.text(
                freeze_rollback_key("daw_fr_batch_empty"),
                COPY_BATCH_EMPTY,
                text_style(TypographyRole::Body),
            );
            return;
        }

        for (idx, row_item) in state.batch_rows.iter().enumerate() {
            let mut row_desc = ElevationCard::sunken()
                .row()
                .with_width(Dim::percent(100.0))
                .with_spacing(SpacingScale::Standard)
                .with_radius(RadiusScale::Control)
                .to_raw_node_desc();
            if row_item.selected {
                row_desc = row_desc.fill(Token::ACCENT_SOFT.raw());
            }
            panel.container(
                indexed_freeze_rollback_key(freeze_rollback_key("daw_fr_batch_row"), idx),
                row_desc,
                |row| {
                    let select_btn = ButtonDesc::new(
                        Rect::ZERO,
                        if row_item.selected {
                            COPY_BATCH_SELECTED
                        } else {
                            COPY_BATCH_UNSELECTED
                        },
                    )
                    .with_variant(if row_item.selected {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(format!("切换勾选音轨 {}", row_item.track_name));
                    row.button_action(
                        indexed_freeze_rollback_key(KEY_FR_BATCH_TRACK_BTN_BASE, idx),
                        select_btn,
                        FreezeRollbackAction::ToggleBatchTrackSelection(row_item.track_id),
                    );
                    row.text(
                        indexed_freeze_rollback_key(freeze_rollback_key("daw_fr_batch_name"), idx),
                        if metrics.narrow {
                            truncate_with_ellipsis(&row_item.track_name, 16)
                        } else {
                            row_item.track_name.clone()
                        },
                        text_style(TypographyRole::Body),
                    );
                    let state_label = if row_item.is_frozen {
                        COPY_BATCH_STATE_FULL
                    } else if row_item.partial_freeze_slot.is_some() {
                        COPY_BATCH_STATE_PARTIAL
                    } else {
                        COPY_BATCH_STATE_LIVE
                    };
                    row.badge(
                        indexed_freeze_rollback_key(freeze_rollback_key("daw_fr_batch_state"), idx),
                        BadgeDesc::label(state_label),
                    );
                    row.text(
                        indexed_freeze_rollback_key(freeze_rollback_key("daw_fr_batch_bytes"), idx),
                        format!(
                            "冻结 {} · 快照 {} ({} 版)",
                            format_bytes_human(row_item.active_cache_bytes),
                            format_bytes_human(row_item.rollback_cache_bytes),
                            row_item.snapshot_count
                        ),
                        tabular_text_style(TypographyRole::MicroReadout),
                    );
                },
            );
        }
    });
}

pub fn build_freeze_rollback_panel(
    state: &FreezeRollbackViewState,
    metrics: FreezeRollbackViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let root_spacing = if metrics.narrow {
        SpacingScale::Standard
    } else {
        SpacingScale::Modal
    };
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.width_px))
        .height(Dim::px(metrics.height_px))
        .fill(Token::SURFACE.raw())
        .padding(root_spacing.edges())
        .gap(SpacingScale::Card.gap_px());
    view.container(KEY_FR_ROOT, root_desc, |root| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(SpacingScale::Card.gap_px());
        root.container(KEY_FR_HEADER, header_desc, |header| {
            let title_col = RawNodeDesc::container()
                .column()
                .flex_grow(1.0)
                .gap(SpacingScale::Compact.gap_px());
            header.container(freeze_rollback_key("daw_fr_title_col"), title_col, |col| {
                col.text(
                    freeze_rollback_key("daw_fr_title"),
                    format!("{} · {}", COPY_PANEL_TITLE, state.selected_track_name),
                    text_style(if metrics.narrow {
                        TypographyRole::PanelTitle
                    } else {
                        TypographyRole::DisplayStage
                    }),
                );
                col.text(
                    freeze_rollback_key("daw_fr_subtitle"),
                    COPY_PANEL_SUBTITLE,
                    text_style(TypographyRole::CaptionLabel),
                );
            });
            header.badge(
                freeze_rollback_key("daw_fr_theme_badge"),
                BadgeDesc::label(match state.theme {
                    ThemeKind::Light => COPY_THEME_LIGHT,
                    _ => COPY_THEME_DARK,
                }),
            );
        });

        build_ab_comparison_strip(state, metrics, root);

        let tab_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        root.container(KEY_FR_TAB_ROW, tab_desc, |tabs| {
            let stack_btn = ButtonDesc::new(Rect::ZERO, COPY_TAB_STACK)
                .with_variant(if state.active_tab == FreezeRollbackTab::RollbackStack {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(COPY_TAB_STACK);
            tabs.button_action(
                KEY_FR_TAB_STACK_BTN,
                stack_btn,
                FreezeRollbackAction::SelectTab(FreezeRollbackTab::RollbackStack),
            );
            let partial_btn = ButtonDesc::new(Rect::ZERO, COPY_TAB_PARTIAL)
                .with_variant(
                    if state.active_tab == FreezeRollbackTab::PartialSlotFreeze {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    },
                )
                .compact()
                .with_accessible_name(COPY_TAB_PARTIAL);
            tabs.button_action(
                KEY_FR_TAB_PARTIAL_BTN,
                partial_btn,
                FreezeRollbackAction::SelectTab(FreezeRollbackTab::PartialSlotFreeze),
            );
            let batch_btn = ButtonDesc::new(Rect::ZERO, COPY_TAB_BATCH)
                .with_variant(if state.active_tab == FreezeRollbackTab::BatchAndCache {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(COPY_TAB_BATCH);
            tabs.button_action(
                KEY_FR_TAB_BATCH_BTN,
                batch_btn,
                FreezeRollbackAction::SelectTab(FreezeRollbackTab::BatchAndCache),
            );
        });

        let scroll_cfg = ScrollViewConfig {
            desc: Some(
                RawNodeDesc::container()
                    .width(Dim::percent(100.0))
                    .flex_grow(1.0)
                    .padding(Edges::ltrb(0.0, 0.0, 0.0, 4.0)),
            ),
            ..ScrollViewConfig::vertical()
        };
        root.scroll_view(KEY_FR_SCROLL, scroll_cfg, |sv| match state.active_tab {
            FreezeRollbackTab::RollbackStack => build_rollback_stack_section(state, metrics, sv),
            FreezeRollbackTab::PartialSlotFreeze => {
                build_partial_slot_freeze_section(state, metrics, sv)
            }
            FreezeRollbackTab::BatchAndCache => build_batch_and_cache_section(state, metrics, sv),
        });

        root.text(
            KEY_FR_STATUS_TEXT,
            state.status_message.clone(),
            text_style(TypographyRole::CaptionLabel),
        );
        root.declare_semantic(KEY_FR_ROOT, Role::Group, COPY_ACC_ROOT);
    });
}
