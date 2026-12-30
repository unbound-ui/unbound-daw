use crate::views::forensic_custody_audit_view::copy::{
    LABEL_BADGE_PREFIX, LABEL_BROKEN_TAG, LABEL_CASE_PREFIX, LABEL_EMPTY_EVENTS,
    LABEL_HARMONICS_UNIT, LABEL_HASH_PREFIX, LABEL_LAB_PREFIX, LABEL_NOTCH_DISABLED,
    LABEL_NOTCH_ENABLED, LABEL_PRESENCE_UNIT, LABEL_READONLY_UNLOCKED, LABEL_TIMELINE_SECTION,
    LABEL_UNSEALED_STATUS, LABEL_VERIFIED_TAG, copy_text,
};
use crate::views::forensic_custody_audit_view::state::{
    ForensicCustodyAuditRenderStats, ForensicCustodyAuditState, PRESENCE_BOOST_MAX_DB,
    PRESENCE_BOOST_MIN_DB,
};
use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

pub const FORENSIC_CUSTODY_AUDIT_DRAW2D_BUDGET: usize = 950;
pub const FORENSIC_ENF_COMBINED_DRAW2D_BUDGET: usize = 2100;
pub const FORENSIC_CUSTODY_MAX_VISIBLE_EVENTS: usize = 16;

const MAX_HARMONIC_SLOTS: usize = 4;

fn push_status_badge(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    fill: Draw2dColor,
    stroke: Draw2dColor,
    dot_color: Draw2dColor,
    text_color: Draw2dColor,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill,
        stroke,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(rect.origin.x + 12.0, rect.origin.y + rect.height() * 0.5),
        radius: 4.0,
        fill: dot_color,
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 22.0,
            rect.origin.y + 4.0,
            (rect.width() - 28.0).max(8.0),
            (rect.height() - 8.0).max(12.0),
        ),
        label,
        11.0,
        text_color,
    ));
}

fn push_action_button(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    fill: Draw2dColor,
    stroke: Draw2dColor,
    text_color: Draw2dColor,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill,
        stroke,
        stroke_width: 1.2,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 10.0,
            rect.origin.y + 7.0,
            (rect.width() - 20.0).max(16.0),
            (rect.height() - 14.0).max(14.0),
        ),
        label,
        11.5,
        text_color,
    ));
}

pub fn build_forensic_custody_audit_commands(
    state: &ForensicCustodyAuditState,
    theme_id: DawThemeId,
    viewport_w: f32,
    viewport_h: f32,
) -> (Vec<Draw2dCommand>, ForensicCustodyAuditRenderStats) {
    if !viewport_w.is_finite() || !viewport_h.is_finite() || viewport_w <= 0.0 || viewport_h <= 0.0
    {
        return (
            Vec::new(),
            ForensicCustodyAuditRenderStats {
                primitive_count: 0,
                rendered_events: 0,
                within_budget: true,
            },
        );
    }

    let tokens = StudioThemeTokens::for_theme(theme_id);
    let w = viewport_w.max(320.0);
    let h = viewport_h.max(240.0);
    let pad = 12.0;
    let inner_w = (w - pad * 2.0).max(120.0);

    let mut cmds = Vec::with_capacity(160);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [8.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.strong.to_draw2d(),
        stroke_width: 1.2,
        opacity: 1.0,
    });

    let header_h = 50.0;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(pad, pad, inner_w, header_h),
        radii: [6.0; 4],
        fill: tokens.surface.card.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(pad + 12.0, pad + 6.0, (inner_w - 24.0).max(60.0), 20.0),
        copy_text("panel_title"),
        14.0,
        tokens.text.primary.to_draw2d(),
    ));
    let meta_line = format!(
        "{}：{}  |  {}：{}",
        LABEL_CASE_PREFIX, state.case_number, LABEL_LAB_PREFIX, state.laboratory_name
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(pad + 12.0, pad + 28.0, (inner_w - 24.0).max(60.0), 16.0),
        meta_line,
        10.5,
        tokens.text.secondary.to_draw2d(),
    ));

    let badge_y = pad + header_h + 8.0;
    let badge_h = 26.0;
    let badge_gap = 8.0;
    let badge_w = ((inner_w - badge_gap * 2.0) / 3.0).max(72.0);

    let (ro_label, ro_fill, ro_stroke, ro_dot) = if state.exhibit_readonly_locked {
        (
            copy_text("readonly_badge"),
            tokens.status.success_soft.to_draw2d(),
            tokens.status.success.to_draw2d(),
            tokens.status.success.to_draw2d(),
        )
    } else {
        (
            LABEL_READONLY_UNLOCKED,
            tokens.status.error_soft.to_draw2d(),
            tokens.status.error.to_draw2d(),
            tokens.status.error.to_draw2d(),
        )
    };
    push_status_badge(
        &mut cmds,
        Rect::new(pad, badge_y, badge_w, badge_h),
        ro_label,
        ro_fill,
        ro_stroke,
        ro_dot,
        tokens.text.primary.to_draw2d(),
    );

    let (chain_label, chain_fill, chain_stroke, chain_dot) = if state.chain_intact {
        (
            copy_text("chain_intact_badge"),
            tokens.status.success_soft.to_draw2d(),
            tokens.status.success.to_draw2d(),
            tokens.status.success.to_draw2d(),
        )
    } else {
        (
            copy_text("chain_broken_badge"),
            tokens.status.error_soft.to_draw2d(),
            tokens.status.error.to_draw2d(),
            tokens.status.error.to_draw2d(),
        )
    };
    push_status_badge(
        &mut cmds,
        Rect::new(pad + badge_w + badge_gap, badge_y, badge_w, badge_h),
        chain_label,
        chain_fill,
        chain_stroke,
        chain_dot,
        tokens.text.primary.to_draw2d(),
    );

    let (seal_label, seal_fill, seal_stroke, seal_dot) = if state.sealed {
        (
            copy_text("sealed_badge"),
            tokens.accent.selection_fill.to_draw2d(),
            tokens.accent.primary.to_draw2d(),
            tokens.accent.primary.to_draw2d(),
        )
    } else {
        (
            LABEL_UNSEALED_STATUS,
            tokens.surface.card.to_draw2d(),
            tokens.border.subtle.to_draw2d(),
            tokens.status.warning.to_draw2d(),
        )
    };
    push_status_badge(
        &mut cmds,
        Rect::new(pad + (badge_w + badge_gap) * 2.0, badge_y, badge_w, badge_h),
        seal_label,
        seal_fill,
        seal_stroke,
        seal_dot,
        tokens.text.primary.to_draw2d(),
    );

    let action_bar_h = 34.0;
    let controls_h = 62.0;
    let section_y = badge_y + badge_h + 10.0;
    let bottom_reserved = controls_h + action_bar_h + pad + 16.0;
    let timeline_h = (h - section_y - bottom_reserved).max(76.0);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(pad, section_y, inner_w, timeline_h),
        radii: [6.0; 4],
        fill: tokens.surface.canvas.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            pad + 10.0,
            section_y + 6.0,
            (inner_w - 20.0).max(60.0),
            16.0,
        ),
        LABEL_TIMELINE_SECTION,
        11.5,
        tokens.text.primary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(pad + 8.0, section_y + 25.0),
        end: Vec2::new(pad + inner_w - 8.0, section_y + 25.0),
        color: tokens.border.divider.to_draw2d(),
        width: 1.0,
        opacity: 1.0,
    });

    let visible_events: Vec<_> = state
        .events
        .iter()
        .take(FORENSIC_CUSTODY_MAX_VISIBLE_EVENTS)
        .enumerate()
        .collect();
    let rendered_events = visible_events.len();

    if rendered_events == 0 {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                pad + 12.0,
                section_y + 34.0,
                (inner_w - 24.0).max(60.0),
                18.0,
            ),
            LABEL_EMPTY_EVENTS,
            11.0,
            tokens.text.secondary.to_draw2d(),
        ));
    } else {
        let rows_top = section_y + 29.0;
        let avail_h = (timeline_h - 34.0).max(20.0);
        let row_gap = 2.0;
        let row_h = ((avail_h - row_gap * (FORENSIC_CUSTODY_MAX_VISIBLE_EVENTS as f32 - 1.0))
            / FORENSIC_CUSTODY_MAX_VISIBLE_EVENTS as f32)
            .clamp(12.0, 26.0);
        let row_w = (inner_w - 16.0).max(80.0);

        for (idx, row) in visible_events {
            let y = rows_top + idx as f32 * (row_h + row_gap);
            if y + row_h > section_y + timeline_h - 2.0 {
                break;
            }
            let selected = state.selected_event_index == Some(idx);
            let row_fill = if selected {
                tokens.accent.selection_fill.to_draw2d()
            } else if idx % 2 == 0 {
                tokens.surface.card.to_draw2d()
            } else {
                tokens.surface.panel.to_draw2d()
            };
            let row_stroke = if selected {
                tokens.border.focus_ring.to_draw2d()
            } else {
                Draw2dColor::Token(Token::NONE)
            };
            let dot_color = if row.verified {
                tokens.status.success.to_draw2d()
            } else {
                tokens.status.error.to_draw2d()
            };
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(pad + 8.0, y, row_w, row_h),
                radii: [3.0; 4],
                fill: row_fill,
                stroke: row_stroke,
                stroke_width: if selected { 1.2 } else { 0.0 },
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(pad + 18.0, y + row_h * 0.5),
                radius: 3.0,
                fill: dot_color,
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 1.0,
            });

            let status_tag = if row.verified {
                LABEL_VERIFIED_TAG
            } else {
                LABEL_BROKEN_TAG
            };
            let left_text = format!(
                "#{} {} · {}",
                row.seq_index, row.action_label_zh, row.summary_zh
            );
            let right_text = format!(
                "{} {} · {} {} · {}",
                LABEL_BADGE_PREFIX,
                row.operator_badge_id,
                LABEL_HASH_PREFIX,
                row.link_hash_short_hex,
                status_tag
            );
            let left_w = (row_w * 0.56).max(40.0);
            let right_x = pad + 26.0 + left_w + 6.0;
            let right_w = (pad + 8.0 + row_w - right_x - 6.0).max(24.0);
            cmds.push(Draw2dCommand::text(
                Rect::new(pad + 26.0, y + 1.0, left_w, (row_h - 2.0).max(10.0)),
                left_text,
                10.0,
                tokens.text.primary.to_draw2d(),
            ));
            cmds.push(Draw2dCommand::text(
                Rect::new(right_x, y + 1.0, right_w, (row_h - 2.0).max(10.0)),
                right_text,
                9.5,
                tokens.text.secondary.to_draw2d(),
            ));
        }
    }

    let controls_y = section_y + timeline_h + 8.0;
    let ctrl_gap = 8.0;
    let ctrl_w = ((inner_w - ctrl_gap) * 0.5).max(80.0);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(pad, controls_y, ctrl_w, controls_h),
        radii: [6.0; 4],
        fill: tokens.surface.card.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let active_harmonics = (state.notch_harmonics as usize).min(MAX_HARMONIC_SLOTS);
    let notch_state_label = if state.notch_enabled {
        LABEL_NOTCH_ENABLED
    } else {
        LABEL_NOTCH_DISABLED
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(
            pad + 10.0,
            controls_y + 7.0,
            (ctrl_w - 20.0).max(40.0),
            16.0,
        ),
        format!(
            "{} · {}（{}{}）",
            copy_text("notch_control_label"),
            notch_state_label,
            active_harmonics,
            LABEL_HARMONICS_UNIT
        ),
        11.0,
        tokens.text.primary.to_draw2d(),
    ));
    let seg_gap = 6.0;
    let seg_w = ((ctrl_w - 20.0 - seg_gap * (MAX_HARMONIC_SLOTS as f32 - 1.0))
        / MAX_HARMONIC_SLOTS as f32)
        .max(12.0);
    for slot in 0..MAX_HARMONIC_SLOTS {
        let active = state.notch_enabled && slot < active_harmonics;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                pad + 10.0 + slot as f32 * (seg_w + seg_gap),
                controls_y + 34.0,
                seg_w,
                14.0,
            ),
            radii: [3.0; 4],
            fill: if active {
                tokens.accent.primary.to_draw2d()
            } else {
                tokens.acoustic_meter.segment_off.to_draw2d()
            },
            stroke: tokens.border.subtle.to_draw2d(),
            stroke_width: 0.8,
            opacity: 1.0,
        });
    }

    let bp_x = pad + ctrl_w + ctrl_gap;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(bp_x, controls_y, ctrl_w, controls_h),
        radii: [6.0; 4],
        fill: tokens.surface.card.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let clamped_boost = if state.presence_boost_db.is_finite() {
        state
            .presence_boost_db
            .clamp(PRESENCE_BOOST_MIN_DB, PRESENCE_BOOST_MAX_DB)
    } else {
        0.0
    };
    let boost_ratio =
        (clamped_boost - PRESENCE_BOOST_MIN_DB) / (PRESENCE_BOOST_MAX_DB - PRESENCE_BOOST_MIN_DB);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            bp_x + 10.0,
            controls_y + 7.0,
            (ctrl_w - 20.0).max(40.0),
            16.0,
        ),
        format!(
            "{} · {:+.1} {}",
            copy_text("bandpass_control_label"),
            clamped_boost,
            LABEL_PRESENCE_UNIT
        ),
        11.0,
        tokens.text.primary.to_draw2d(),
    ));
    let track_w = (ctrl_w - 20.0).max(24.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(bp_x + 10.0, controls_y + 34.0, track_w, 14.0),
        radii: [4.0; 4],
        fill: tokens.acoustic_meter.track_bg.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 0.8,
        opacity: 1.0,
    });
    let fill_w = (track_w * boost_ratio).clamp(2.0, track_w);
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(bp_x + 10.0, controls_y + 34.0, fill_w, 14.0),
        fill: tokens.accent.primary.to_draw2d(),
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let action_y = controls_y + controls_h + 8.0;
    let btn_gap = 8.0;
    let btn_w = ((inner_w - btn_gap * 2.0) / 3.0).max(72.0);
    push_action_button(
        &mut cmds,
        Rect::new(pad, action_y, btn_w, action_bar_h),
        copy_text("action_verify_hash"),
        tokens.surface.card.to_draw2d(),
        tokens.border.control_border.to_draw2d(),
        tokens.text.primary.to_draw2d(),
    );

    let seal_enabled = !state.sealed && state.chain_intact && state.exhibit_readonly_locked;
    push_action_button(
        &mut cmds,
        Rect::new(pad + btn_w + btn_gap, action_y, btn_w, action_bar_h),
        copy_text("action_seal_case"),
        if seal_enabled {
            tokens.accent.soft.to_draw2d()
        } else {
            tokens.surface.canvas.to_draw2d()
        },
        if seal_enabled {
            tokens.accent.primary.to_draw2d()
        } else {
            tokens.border.subtle.to_draw2d()
        },
        if seal_enabled {
            tokens.text.primary.to_draw2d()
        } else {
            tokens.text.disabled.to_draw2d()
        },
    );

    push_action_button(
        &mut cmds,
        Rect::new(pad + (btn_w + btn_gap) * 2.0, action_y, btn_w, action_bar_h),
        copy_text("action_export_court_report"),
        tokens.accent.primary.to_draw2d(),
        tokens.accent.selection_border.to_draw2d(),
        tokens.text.on_accent.to_draw2d(),
    );

    let primitive_count = cmds.len();
    let stats = ForensicCustodyAuditRenderStats {
        primitive_count,
        rendered_events,
        within_budget: primitive_count <= FORENSIC_CUSTODY_AUDIT_DRAW2D_BUDGET,
    };
    (cmds, stats)
}
