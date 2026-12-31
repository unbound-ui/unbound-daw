use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::comping_lane_hud_ui::copy::{
    COPY_BTN_AUDITION_OFF, COPY_BTN_AUDITION_ON, COPY_BTN_CLONE_SCHEME, COPY_BTN_EDITABLE,
    COPY_BTN_FAVORITE_ON, COPY_BTN_MUTE_ON, COPY_BTN_PROTECTED, COPY_EMPTY_LANES, COPY_HUD_TITLE,
    COPY_SECTION_LANES, COPY_SECTION_SCHEMES, COPY_SECTION_SEAM, format_seam_readout,
    format_take_title, format_undo_depth_badge, format_version_badge,
};
use crate::views::comping_lane_hud_ui::state::{
    COMPING_LANE_HUD_MAX_PRIMITIVES, CompingHudLayoutMetrics, CompingHudRenderStats,
    CompingLaneHudState, Draw2dContext, EditGroupLockMode, SeamCurveKind, TimelineHudEditMode,
};
use crate::views::studio_theme::ssot::StudioThemeTokens;

const LANE_HEADER_WIDTH: f32 = 216.0;
const LANE_ROW_GAP: f32 = 6.0;
const LANE_ROW_MAX_H: f32 = 46.0;
const LANE_ROW_MIN_H: f32 = 30.0;

fn none_color() -> Draw2dColor {
    Draw2dColor::Token(Token::NONE)
}

fn clamped_rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(x, y, w.max(0.0), h.max(0.0))
}

fn push_card(
    ctx: &mut Draw2dContext,
    rect: Rect,
    radius: f32,
    fill: Draw2dColor,
    stroke: Draw2dColor,
    stroke_width: f32,
) {
    ctx.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [radius; 4],
        fill,
        stroke,
        stroke_width,
        opacity: 1.0,
    });
}

fn push_header(
    ctx: &mut Draw2dContext,
    rect: Rect,
    tokens: &StudioThemeTokens,
    state: &CompingLaneHudState,
) -> usize {
    let start = ctx.len();
    push_card(
        ctx,
        rect,
        8.0,
        tokens.surface.card.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );

    let indicator_color = if state.track_protected {
        tokens.status.warning.to_draw2d()
    } else if state.group_lock.is_locked() {
        tokens.accent.primary.to_draw2d()
    } else {
        tokens.status.success.to_draw2d()
    };

    ctx.push(Draw2dCommand::Circle {
        center: Vec2::new(rect.origin.x + 18.0, rect.origin.y + rect.size.y * 0.5),
        radius: 5.0,
        fill: indicator_color,
        stroke: none_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    ctx.push(Draw2dCommand::text(
        clamped_rect(rect.origin.x + 32.0, rect.origin.y + 13.0, 210.0, 22.0),
        COPY_HUD_TITLE,
        14.0,
        tokens.text.primary.to_draw2d(),
    ));

    let badge_h = 26.0;
    let badge_y = rect.origin.y + (rect.size.y - badge_h) * 0.5;
    let mut cursor_x = rect.origin.x + rect.size.x - 10.0;

    let version_text = format_version_badge(
        state.version_badge.version_index,
        state.version_badge.version_count,
        state.version_badge.pinned,
    );
    let version_w = 136.0;
    cursor_x -= version_w;
    push_card(
        ctx,
        clamped_rect(cursor_x, badge_y, version_w, badge_h),
        6.0,
        tokens.surface.overlay.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );
    ctx.push(Draw2dCommand::text(
        clamped_rect(cursor_x + 8.0, badge_y + 5.0, version_w - 16.0, 16.0),
        version_text,
        11.0,
        tokens.text.secondary.to_draw2d(),
    ));

    cursor_x -= 8.0;
    let undo_text = format_undo_depth_badge(state.undo_count(), state.redo_count());
    let undo_w = 132.0;
    cursor_x -= undo_w;
    push_card(
        ctx,
        clamped_rect(cursor_x, badge_y, undo_w, badge_h),
        6.0,
        tokens.surface.panel.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );
    ctx.push(Draw2dCommand::text(
        clamped_rect(cursor_x + 8.0, badge_y + 5.0, undo_w - 16.0, 16.0),
        undo_text,
        11.0,
        tokens.text.secondary.to_draw2d(),
    ));

    cursor_x -= 8.0;
    let lock_text = state.group_lock.label_zh();
    let lock_w = 112.0;
    cursor_x -= lock_w;
    let (lock_fill, lock_stroke, lock_ink) = match state.group_lock {
        EditGroupLockMode::Unlocked => (
            tokens.surface.panel.to_draw2d(),
            tokens.border.subtle.to_draw2d(),
            tokens.text.secondary.to_draw2d(),
        ),
        EditGroupLockMode::LockedGroup { .. } => (
            tokens.accent.soft.to_draw2d(),
            tokens.accent.selection_border.to_draw2d(),
            tokens.text.primary.to_draw2d(),
        ),
        EditGroupLockMode::AllUnlockedTracks => (
            tokens.status.warning_soft.to_draw2d(),
            tokens.status.warning.to_draw2d(),
            tokens.text.primary.to_draw2d(),
        ),
    };
    push_card(
        ctx,
        clamped_rect(cursor_x, badge_y, lock_w, badge_h),
        6.0,
        lock_fill,
        lock_stroke,
        1.0,
    );
    ctx.push(Draw2dCommand::text(
        clamped_rect(cursor_x + 8.0, badge_y + 5.0, lock_w - 16.0, 16.0),
        lock_text,
        11.0,
        lock_ink,
    ));

    cursor_x -= 8.0;
    let protect_text = if state.track_protected {
        COPY_BTN_PROTECTED
    } else {
        COPY_BTN_EDITABLE
    };
    let protect_w = 80.0;
    cursor_x -= protect_w;
    let (protect_fill, protect_stroke) = if state.track_protected {
        (
            tokens.status.error_soft.to_draw2d(),
            tokens.status.error.to_draw2d(),
        )
    } else {
        (
            tokens.status.success_soft.to_draw2d(),
            tokens.status.success.to_draw2d(),
        )
    };
    push_card(
        ctx,
        clamped_rect(cursor_x, badge_y, protect_w, badge_h),
        6.0,
        protect_fill,
        protect_stroke,
        1.0,
    );
    ctx.push(Draw2dCommand::text(
        clamped_rect(cursor_x + 8.0, badge_y + 5.0, protect_w - 16.0, 16.0),
        protect_text,
        11.0,
        tokens.text.primary.to_draw2d(),
    ));

    ctx.len().saturating_sub(start)
}

fn push_scheme_bar(
    ctx: &mut Draw2dContext,
    rect: Rect,
    tokens: &StudioThemeTokens,
    state: &CompingLaneHudState,
) -> usize {
    let start = ctx.len();
    push_card(
        ctx,
        rect,
        6.0,
        tokens.surface.panel.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );

    ctx.push(Draw2dCommand::text(
        clamped_rect(rect.origin.x + 12.0, rect.origin.y + 10.0, 64.0, 16.0),
        COPY_SECTION_SCHEMES,
        11.5,
        tokens.text.secondary.to_draw2d(),
    ));

    let mut chip_x = rect.origin.x + 82.0;
    let chip_h = 24.0;
    let chip_y = rect.origin.y + (rect.size.y - chip_h) * 0.5;
    for scheme in state.schemes.values() {
        let chip_w = 84.0;
        if chip_x + chip_w > rect.origin.x + rect.size.x - 240.0 {
            break;
        }
        let is_active = scheme.scheme_id == state.active_scheme_id;
        let (fill, stroke, ink) = if is_active {
            (
                tokens.accent.selection_fill.to_draw2d(),
                tokens.accent.selection_border.to_draw2d(),
                tokens.text.primary.to_draw2d(),
            )
        } else {
            (
                tokens.surface.card.to_draw2d(),
                tokens.border.subtle.to_draw2d(),
                tokens.text.secondary.to_draw2d(),
            )
        };
        push_card(
            ctx,
            clamped_rect(chip_x, chip_y, chip_w, chip_h),
            5.0,
            fill,
            stroke,
            1.0,
        );
        ctx.push(Draw2dCommand::text(
            clamped_rect(chip_x + 8.0, chip_y + 4.0, chip_w - 16.0, 16.0),
            scheme.label.clone(),
            11.0,
            ink,
        ));
        chip_x += chip_w + 6.0;
    }

    let clone_w = 72.0;
    let clone_x = rect.origin.x + rect.size.x - clone_w - 10.0;
    push_card(
        ctx,
        clamped_rect(clone_x, chip_y, clone_w, chip_h),
        5.0,
        tokens.surface.overlay.to_draw2d(),
        tokens.border.control_border.to_draw2d(),
        1.0,
    );
    ctx.push(Draw2dCommand::text(
        clamped_rect(clone_x + 8.0, chip_y + 4.0, clone_w - 16.0, 16.0),
        COPY_BTN_CLONE_SCHEME,
        11.0,
        tokens.text.primary.to_draw2d(),
    ));

    let mut mode_x = clone_x - 8.0;
    for mode in TimelineHudEditMode::ALL.iter().rev() {
        let mode_w = 58.0;
        mode_x -= mode_w;
        if mode_x < chip_x + 8.0 {
            break;
        }
        let active = *mode == state.edit_mode;
        push_card(
            ctx,
            clamped_rect(mode_x, chip_y, mode_w, chip_h),
            5.0,
            if active {
                tokens.accent.primary.to_draw2d()
            } else {
                tokens.surface.card.to_draw2d()
            },
            if active {
                tokens.accent.hover.to_draw2d()
            } else {
                tokens.border.subtle.to_draw2d()
            },
            1.0,
        );
        ctx.push(Draw2dCommand::text(
            clamped_rect(mode_x + 6.0, chip_y + 4.0, mode_w - 12.0, 16.0),
            mode.label_zh(),
            10.5,
            if active {
                tokens.text.on_accent.to_draw2d()
            } else {
                tokens.text.secondary.to_draw2d()
            },
        ));
        mode_x -= 4.0;
    }

    ctx.len().saturating_sub(start)
}

fn push_lane_rows(
    ctx: &mut Draw2dContext,
    rect: Rect,
    tokens: &StudioThemeTokens,
    state: &CompingLaneHudState,
) -> usize {
    let start = ctx.len();
    push_card(
        ctx,
        rect,
        8.0,
        tokens.surface.panel.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );

    ctx.push(Draw2dCommand::text(
        clamped_rect(rect.origin.x + 12.0, rect.origin.y + 8.0, 120.0, 16.0),
        COPY_SECTION_LANES,
        11.5,
        tokens.text.secondary.to_draw2d(),
    ));

    let lanes = state.visible_lanes();
    if lanes.is_empty() {
        ctx.push(Draw2dCommand::text(
            clamped_rect(
                rect.origin.x + 20.0,
                rect.origin.y + rect.size.y * 0.5 - 8.0,
                (rect.size.x - 40.0).max(0.0),
                20.0,
            ),
            COPY_EMPTY_LANES,
            12.0,
            tokens.text.disabled.to_draw2d(),
        ));
        return ctx.len().saturating_sub(start);
    }

    let list_top = rect.origin.y + 28.0;
    let list_h = (rect.size.y - 36.0).max(0.0);
    let count = lanes.len() as f32;
    let gap_total = LANE_ROW_GAP * (count - 1.0).max(0.0);
    let row_h = ((list_h - gap_total) / count).clamp(LANE_ROW_MIN_H, LANE_ROW_MAX_H);
    let total_ticks = state.total_ticks.max(1) as f32;

    for (idx, lane) in lanes.iter().enumerate() {
        let row_y = list_top + idx as f32 * (row_h + LANE_ROW_GAP);
        if row_y + row_h > rect.origin.y + rect.size.y - 4.0 {
            break;
        }
        let row_x = rect.origin.x + 10.0;
        let row_w = (rect.size.x - 20.0).max(0.0);
        let swatch = tokens.track_swatch(lane.color_index);
        let is_selected_lane = state.active_take_lane_id == Some(lane.take_lane_id);

        push_card(
            ctx,
            clamped_rect(row_x, row_y, row_w, row_h),
            6.0,
            tokens.surface.card.to_draw2d(),
            if is_selected_lane {
                tokens.accent.selection_border.to_draw2d()
            } else {
                tokens.border.subtle.to_draw2d()
            },
            if is_selected_lane { 1.5 } else { 1.0 },
        );

        push_card(
            ctx,
            clamped_rect(row_x + 2.0, row_y + 4.0, 4.0, (row_h - 8.0).max(0.0)),
            2.0,
            swatch.accent_bar.to_draw2d(),
            none_color(),
            0.0,
        );

        let title = format_take_title(lane.take_number, lane.peak_dbfs);
        ctx.push(Draw2dCommand::text(
            clamped_rect(row_x + 14.0, row_y + 5.0, LANE_HEADER_WIDTH - 24.0, 15.0),
            title,
            11.0,
            tokens.text.primary.to_draw2d(),
        ));

        let status_label = if lane.muted {
            COPY_BTN_MUTE_ON
        } else if lane.auditioning {
            COPY_BTN_AUDITION_ON
        } else if lane.favorite {
            COPY_BTN_FAVORITE_ON
        } else {
            COPY_BTN_AUDITION_OFF
        };
        let status_color = if lane.muted {
            tokens.status.error.to_draw2d()
        } else if lane.auditioning {
            tokens.status.success.to_draw2d()
        } else if lane.favorite {
            tokens.accent.primary.to_draw2d()
        } else {
            tokens.text.secondary.to_draw2d()
        };
        ctx.push(Draw2dCommand::text(
            clamped_rect(
                row_x + 14.0,
                row_y + (row_h - 14.0).max(0.0),
                LANE_HEADER_WIDTH - 24.0,
                13.0,
            ),
            format!("{} · {status_label}", lane.label),
            10.0,
            status_color,
        ));

        let track_x = row_x + LANE_HEADER_WIDTH;
        let track_w = (row_w - LANE_HEADER_WIDTH - 10.0).max(0.0);
        let track_y = row_y + 5.0;
        let track_h = (row_h - 10.0).max(0.0);

        push_card(
            ctx,
            clamped_rect(track_x, track_y, track_w, track_h),
            4.0,
            tokens.surface.overlay.to_draw2d(),
            tokens.border.divider.to_draw2d(),
            1.0,
        );

        let meter_w = (track_w * lane.level_norm.clamp(0.08, 1.0)).max(0.0);
        let mid_y = track_y + track_h * 0.5;
        ctx.push(Draw2dCommand::Line {
            start: Vec2::new(track_x + 2.0, mid_y),
            end: Vec2::new((track_x + meter_w - 2.0).max(track_x + 2.0), mid_y),
            color: tokens.waveform.rms_fill.to_draw2d(),
            width: 2.0,
            opacity: 0.85,
        });

        for seg in state.lane_segments(lane.take_lane_id) {
            let x0 = track_x + track_w * (seg.start_tick as f32 / total_ticks).clamp(0.0, 1.0);
            let x1 = track_x + track_w * (seg.end_tick as f32 / total_ticks).clamp(0.0, 1.0);
            let seg_w = (x1 - x0).max(2.0);
            push_card(
                ctx,
                clamped_rect(x0, track_y + 1.0, seg_w, (track_h - 2.0).max(0.0)),
                3.0,
                tokens.accent.selection_fill.to_draw2d(),
                tokens.accent.selection_border.to_draw2d(),
                1.2,
            );
            ctx.push(Draw2dCommand::Line {
                start: Vec2::new(x0, track_y),
                end: Vec2::new(x0, track_y + track_h),
                color: tokens.timeline.playhead.to_draw2d(),
                width: 1.5,
                opacity: 0.9,
            });
            ctx.push(Draw2dCommand::Line {
                start: Vec2::new(x0 + seg_w, track_y),
                end: Vec2::new(x0 + seg_w, track_y + track_h),
                color: tokens.timeline.playhead.to_draw2d(),
                width: 1.5,
                opacity: 0.9,
            });
        }
    }

    ctx.len().saturating_sub(start)
}

fn push_seam_footer(
    ctx: &mut Draw2dContext,
    rect: Rect,
    tokens: &StudioThemeTokens,
    state: &CompingLaneHudState,
) -> usize {
    let start = ctx.len();
    push_card(
        ctx,
        rect,
        8.0,
        tokens.surface.card.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );

    let seam = state.active_seam();
    let readout = format_seam_readout(
        seam.duration_ms,
        seam.curve.label_zh(),
        seam.zero_cross_snap,
    );
    ctx.push(Draw2dCommand::text(
        clamped_rect(rect.origin.x + 12.0, rect.origin.y + 8.0, 290.0, 16.0),
        format!("{COPY_SECTION_SEAM} · {readout}"),
        11.0,
        tokens.text.primary.to_draw2d(),
    ));
    ctx.push(Draw2dCommand::text(
        clamped_rect(rect.origin.x + 12.0, rect.origin.y + 26.0, 320.0, 15.0),
        state.status_message.clone(),
        10.5,
        tokens.text.secondary.to_draw2d(),
    ));

    let chip_h = 24.0;
    let chip_y = rect.origin.y + (rect.size.y - chip_h) * 0.5;
    let mut curve_x = rect.origin.x + rect.size.x - 10.0;
    for curve in SeamCurveKind::ALL.iter().rev() {
        let chip_w = 66.0;
        curve_x -= chip_w;
        let active = *curve == seam.curve;
        push_card(
            ctx,
            clamped_rect(curve_x, chip_y, chip_w, chip_h),
            5.0,
            if active {
                tokens.accent.soft.to_draw2d()
            } else {
                tokens.surface.panel.to_draw2d()
            },
            if active {
                tokens.accent.selection_border.to_draw2d()
            } else {
                tokens.border.subtle.to_draw2d()
            },
            1.0,
        );
        ctx.push(Draw2dCommand::text(
            clamped_rect(curve_x + 6.0, chip_y + 4.0, chip_w - 12.0, 16.0),
            curve.label_zh(),
            10.5,
            if active {
                tokens.text.primary.to_draw2d()
            } else {
                tokens.text.secondary.to_draw2d()
            },
        ));
        curve_x -= 6.0;
    }

    ctx.len().saturating_sub(start)
}

pub fn render_comping_lane_hud_with_stats(
    ctx: &mut Draw2dContext,
    rect: Rect,
    tokens: &StudioThemeTokens,
    state: &CompingLaneHudState,
) -> CompingHudRenderStats {
    let start_len = ctx.len();
    let layout = CompingHudLayoutMetrics::compute(rect);

    push_card(
        ctx,
        layout.root_rect,
        10.0,
        tokens.surface.canvas.to_draw2d(),
        tokens.border.strong.to_draw2d(),
        1.0,
    );

    let header_primitives = push_header(ctx, layout.header_rect, tokens, state);
    let scheme_bar_primitives = push_scheme_bar(ctx, layout.scheme_bar_rect, tokens, state);
    let lane_rows_primitives = push_lane_rows(ctx, layout.lanes_rect, tokens, state);
    let seam_footer_primitives = push_seam_footer(ctx, layout.seam_footer_rect, tokens, state);

    let total_primitives = ctx.len().saturating_sub(start_len);
    debug_assert!(total_primitives <= COMPING_LANE_HUD_MAX_PRIMITIVES);

    CompingHudRenderStats {
        header_primitives,
        scheme_bar_primitives,
        lane_rows_primitives,
        seam_footer_primitives,
        total_primitives,
    }
}
