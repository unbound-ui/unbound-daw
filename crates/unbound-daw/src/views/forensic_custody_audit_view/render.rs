use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{
    COPY_ACTIVE_STATE_LABEL, COPY_CASE_PREFIX, COPY_COL_ACTION, COPY_COL_HASH, COPY_COL_OPERATOR,
    COPY_COL_SEQ, COPY_COL_SUMMARY, COPY_DB_UNIT, COPY_EMPTY_LEDGER, COPY_HARMONIC_UNIT,
    COPY_LAB_PREFIX, COPY_NOTCH_DISABLED, COPY_NOTCH_ENABLED, COPY_READONLY_UNLOCKED,
    COPY_STATUS_ALERT, COPY_STATUS_VERIFIED, copy_value,
};
use super::state::{
    FORENSIC_CUSTODY_AUDIT_DRAW2D_BUDGET, FORENSIC_CUSTODY_MAX_VISIBLE_EVENTS,
    ForensicCustodyAuditRenderStats, ForensicCustodyAuditState, MAX_PRESENCE_BOOST_DB,
    MIN_PRESENCE_BOOST_DB,
};

fn clamped_rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(x, y, w.max(0.0), h.max(0.0))
}

fn push_badge(
    cmds: &mut Vec<Draw2dCommand>,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    label: &str,
    bg: Draw2dColor,
    border: Draw2dColor,
    fg: Draw2dColor,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(x, y, w, h),
        radii: [6.0; 4],
        fill: bg,
        stroke: border,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(x + 12.0, y + h * 0.5),
        radius: 3.5,
        fill: fg,
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(x + 22.0, y + (h - 14.0) * 0.5, w - 28.0, 16.0),
        label,
        11.0,
        fg,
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
    let color_none = Draw2dColor::Token(Token::NONE);
    let color_canvas = tokens.surface.canvas.to_draw2d();
    let color_panel = tokens.surface.panel.to_draw2d();
    let color_card = tokens.surface.card.to_draw2d();
    let color_overlay = tokens.surface.overlay.to_draw2d();
    let color_border_subtle = tokens.border.subtle.to_draw2d();
    let color_border_strong = tokens.border.strong.to_draw2d();
    let color_divider = tokens.border.divider.to_draw2d();
    let color_focus = tokens.border.focus_ring.to_draw2d();
    let color_text_primary = tokens.text.primary.to_draw2d();
    let color_text_secondary = tokens.text.secondary.to_draw2d();
    let color_text_disabled = tokens.text.disabled.to_draw2d();
    let color_on_accent = tokens.text.on_accent.to_draw2d();
    let color_accent = tokens.accent.primary.to_draw2d();
    let color_accent_soft = tokens.accent.soft.to_draw2d();
    let color_sel_fill = tokens.accent.selection_fill.to_draw2d();
    let color_sel_border = tokens.accent.selection_border.to_draw2d();
    let color_success = tokens.status.success.to_draw2d();
    let color_success_soft = tokens.status.success_soft.to_draw2d();
    let color_warning = tokens.status.warning.to_draw2d();
    let color_warning_soft = tokens.status.warning_soft.to_draw2d();
    let color_error = tokens.status.error.to_draw2d();
    let color_error_soft = tokens.status.error_soft.to_draw2d();
    let color_lcd_bg = tokens.lcd.background.to_draw2d();
    let color_lcd_digits = tokens.lcd.primary_digits.to_draw2d();

    let mut cmds = Vec::with_capacity(224);
    let pad = 12.0_f32;
    let inner_w = (viewport_w - pad * 2.0).max(0.0);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(0.0, 0.0, viewport_w, viewport_h),
        radii: [8.0; 4],
        fill: color_canvas,
        stroke: color_border_subtle,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let header_h = 44.0_f32;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(pad, pad, inner_w, header_h),
        radii: [6.0; 4],
        fill: color_panel,
        stroke: color_border_subtle,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(pad + 12.0, pad + 8.0, inner_w * 0.52, 20.0),
        copy_value("panel_title"),
        14.0,
        color_text_primary,
    ));
    let meta = format!(
        "{}：{}  |  {}：{}",
        COPY_CASE_PREFIX, state.case_number, COPY_LAB_PREFIX, state.laboratory_name
    );
    cmds.push(Draw2dCommand::text(
        clamped_rect(pad + 12.0, pad + 26.0, inner_w - 24.0, 14.0),
        meta,
        10.5,
        color_text_secondary,
    ));

    let badge_y = pad + header_h + 8.0;
    let badge_h = 26.0_f32;
    let badge_gap = 8.0_f32;
    let badge_w = ((inner_w - badge_gap * 2.0) / 3.0).max(0.0);

    if state.exhibit_readonly_locked {
        push_badge(
            &mut cmds,
            pad,
            badge_y,
            badge_w,
            badge_h,
            copy_value("readonly_badge"),
            color_success_soft,
            color_success,
            color_success,
        );
    } else {
        push_badge(
            &mut cmds,
            pad,
            badge_y,
            badge_w,
            badge_h,
            COPY_READONLY_UNLOCKED,
            color_warning_soft,
            color_warning,
            color_warning,
        );
    }

    if state.chain_intact {
        push_badge(
            &mut cmds,
            pad + badge_w + badge_gap,
            badge_y,
            badge_w,
            badge_h,
            copy_value("chain_intact_badge"),
            color_success_soft,
            color_success,
            color_success,
        );
    } else {
        push_badge(
            &mut cmds,
            pad + badge_w + badge_gap,
            badge_y,
            badge_w,
            badge_h,
            copy_value("chain_broken_badge"),
            color_error_soft,
            color_error,
            color_error,
        );
    }

    if state.sealed {
        push_badge(
            &mut cmds,
            pad + (badge_w + badge_gap) * 2.0,
            badge_y,
            badge_w,
            badge_h,
            copy_value("sealed_badge"),
            color_accent_soft,
            color_accent,
            color_accent,
        );
    } else {
        push_badge(
            &mut cmds,
            pad + (badge_w + badge_gap) * 2.0,
            badge_y,
            badge_w,
            badge_h,
            COPY_ACTIVE_STATE_LABEL,
            color_card,
            color_border_subtle,
            color_text_secondary,
        );
    }

    let ctrl_y = badge_y + badge_h + 8.0;
    let ctrl_h = 54.0_f32;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(pad, ctrl_y, inner_w, ctrl_h),
        radii: [6.0; 4],
        fill: color_panel,
        stroke: color_border_subtle,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let half_w = ((inner_w - 24.0) * 0.5).max(0.0);
    cmds.push(Draw2dCommand::text(
        clamped_rect(pad + 10.0, ctrl_y + 8.0, half_w * 0.65, 16.0),
        copy_value("notch_control_label"),
        11.0,
        color_text_primary,
    ));
    let notch_status = if state.notch_enabled {
        COPY_NOTCH_ENABLED
    } else {
        COPY_NOTCH_DISABLED
    };
    let notch_readout = format!(
        "{} · {}{}",
        notch_status,
        state.notch_harmonics.min(4),
        COPY_HARMONIC_UNIT
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(pad + 10.0, ctrl_y + 28.0, 96.0, 18.0),
        radii: [4.0; 4],
        fill: if state.notch_enabled {
            color_accent
        } else {
            color_overlay
        },
        stroke: color_border_strong,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(pad + 16.0, ctrl_y + 30.0, 84.0, 14.0),
        notch_readout,
        10.0,
        if state.notch_enabled {
            color_on_accent
        } else {
            color_text_secondary
        },
    ));

    let pip_start_x = pad + 118.0;
    let active_harmonics = usize::from(state.notch_harmonics.min(4));
    for idx in 0..4_usize {
        let pip_color = if state.notch_enabled && idx < active_harmonics {
            color_accent
        } else {
            color_overlay
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(pip_start_x + (idx as f32) * 20.0, ctrl_y + 31.0, 14.0, 12.0),
            radii: [3.0; 4],
            fill: pip_color,
            stroke: color_border_subtle,
            stroke_width: 0.75,
            opacity: 1.0,
        });
    }

    let right_x = pad + half_w + 16.0;
    cmds.push(Draw2dCommand::text(
        clamped_rect(right_x, ctrl_y + 8.0, half_w * 0.65, 16.0),
        copy_value("bandpass_control_label"),
        11.0,
        color_text_primary,
    ));

    let boost_clamped = if state.presence_boost_db.is_finite() {
        state
            .presence_boost_db
            .clamp(MIN_PRESENCE_BOOST_DB, MAX_PRESENCE_BOOST_DB)
    } else {
        0.0
    };
    let boost_ratio =
        (boost_clamped - MIN_PRESENCE_BOOST_DB) / (MAX_PRESENCE_BOOST_DB - MIN_PRESENCE_BOOST_DB);
    let track_w = (half_w - 86.0).max(40.0);
    let track_y = ctrl_y + 34.0;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(right_x, track_y, track_w, 6.0),
        radii: [3.0; 4],
        fill: color_overlay,
        stroke: color_none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(right_x, track_y, track_w * boost_ratio, 6.0),
        radii: [3.0; 4],
        fill: color_accent,
        stroke: color_none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(right_x + track_w * boost_ratio, track_y + 3.0),
        radius: 5.5,
        fill: color_text_primary,
        stroke: color_focus,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(right_x + track_w + 10.0, ctrl_y + 27.0, 68.0, 19.0),
        radii: [4.0; 4],
        fill: color_lcd_bg,
        stroke: color_border_subtle,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(right_x + track_w + 14.0, ctrl_y + 29.0, 60.0, 15.0),
        format!("{boost_clamped:+.1}{COPY_DB_UNIT}"),
        10.0,
        color_lcd_digits,
    ));

    let btn_y = ctrl_y + ctrl_h + 8.0;
    let btn_h = 28.0_f32;
    let btn_gap = 8.0_f32;
    let btn_w = ((inner_w - btn_gap * 2.0) / 3.0).max(0.0);
    let action_defs = [
        (copy_value("action_verify_hash"), true),
        (
            copy_value("action_seal_case"),
            !state.sealed && state.chain_intact,
        ),
        (copy_value("action_export_court_report"), true),
    ];
    for (idx, (label, enabled)) in action_defs.into_iter().enumerate() {
        let bx = pad + (btn_w + btn_gap) * (idx as f32);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(bx, btn_y, btn_w, btn_h),
            radii: [5.0; 4],
            fill: if idx == 2 {
                color_accent
            } else if enabled {
                color_card
            } else {
                color_overlay
            },
            stroke: if enabled {
                color_border_strong
            } else {
                color_border_subtle
            },
            stroke_width: 1.0,
            opacity: if enabled { 1.0 } else { 0.6 },
        });
        cmds.push(Draw2dCommand::text(
            clamped_rect(bx + 10.0, btn_y + 6.0, btn_w - 20.0, 16.0),
            label,
            11.0,
            if idx == 2 {
                color_on_accent
            } else if enabled {
                color_text_primary
            } else {
                color_text_disabled
            },
        ));
    }

    let list_y = btn_y + btn_h + 10.0;
    let list_h = (viewport_h - list_y - pad).max(0.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(pad, list_y, inner_w, list_h),
        radii: [6.0; 4],
        fill: color_panel,
        stroke: color_border_subtle,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let tbl_hdr_h = 24.0_f32;
    let col_seq_x = pad + 26.0;
    let col_act_x = pad + 72.0;
    let col_op_x = pad + 188.0;
    let col_sum_x = pad + 286.0;
    let col_hash_x = (pad + inner_w - 118.0).max(col_sum_x + 40.0);

    cmds.push(Draw2dCommand::text(
        clamped_rect(col_seq_x, list_y + 5.0, 40.0, 14.0),
        COPY_COL_SEQ,
        10.0,
        color_text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(col_act_x, list_y + 5.0, 108.0, 14.0),
        COPY_COL_ACTION,
        10.0,
        color_text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(col_op_x, list_y + 5.0, 90.0, 14.0),
        COPY_COL_OPERATOR,
        10.0,
        color_text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            col_sum_x,
            list_y + 5.0,
            (col_hash_x - col_sum_x - 8.0).max(0.0),
            14.0,
        ),
        COPY_COL_SUMMARY,
        10.0,
        color_text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(col_hash_x, list_y + 5.0, 106.0, 14.0),
        COPY_COL_HASH,
        10.0,
        color_text_secondary,
    ));
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(pad + 6.0, list_y + tbl_hdr_h),
        end: Vec2::new(pad + inner_w - 6.0, list_y + tbl_hdr_h),
        color: color_divider,
        width: 1.0,
        opacity: 1.0,
    });

    let visible_events = state.events.len().min(FORENSIC_CUSTODY_MAX_VISIBLE_EVENTS);
    if visible_events == 0 {
        cmds.push(Draw2dCommand::text(
            clamped_rect(pad + 16.0, list_y + tbl_hdr_h + 16.0, inner_w - 32.0, 18.0),
            COPY_EMPTY_LEDGER,
            11.5,
            color_text_secondary,
        ));
    } else {
        let row_h = 26.0_f32;
        let row_gap = 3.0_f32;
        for (idx, event) in state.events.iter().take(visible_events).enumerate() {
            let ry = list_y + tbl_hdr_h + 4.0 + (idx as f32) * (row_h + row_gap);
            let is_selected = state.selected_event_index == Some(idx);
            let row_fill = if is_selected {
                color_sel_fill
            } else {
                color_card
            };
            let row_stroke = if is_selected {
                color_sel_border
            } else if event.verified {
                color_border_subtle
            } else {
                color_error
            };
            cmds.push(Draw2dCommand::RoundedRect {
                rect: clamped_rect(pad + 6.0, ry, inner_w - 12.0, row_h),
                radii: [4.0; 4],
                fill: row_fill,
                stroke: row_stroke,
                stroke_width: if is_selected || !event.verified {
                    1.25
                } else {
                    0.75
                },
                opacity: 1.0,
            });

            if idx + 1 < visible_events {
                cmds.push(Draw2dCommand::Line {
                    start: Vec2::new(pad + 16.0, ry + row_h * 0.5 + 4.0),
                    end: Vec2::new(pad + 16.0, ry + row_h + row_gap + row_h * 0.5 - 4.0),
                    color: if event.verified {
                        color_divider
                    } else {
                        color_error
                    },
                    width: 1.25,
                    opacity: 1.0,
                });
            }

            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(pad + 16.0, ry + row_h * 0.5),
                radius: 3.5,
                fill: if event.verified {
                    color_success
                } else {
                    color_error
                },
                stroke: color_none,
                stroke_width: 0.0,
                opacity: 1.0,
            });

            cmds.push(Draw2dCommand::text(
                clamped_rect(col_seq_x, ry + 6.0, 40.0, 14.0),
                format!("#{:03}", event.seq_index),
                10.5,
                color_text_secondary,
            ));
            cmds.push(Draw2dCommand::text(
                clamped_rect(col_act_x, ry + 6.0, 110.0, 14.0),
                event.action_label_zh.as_str(),
                10.5,
                color_text_primary,
            ));
            cmds.push(Draw2dCommand::text(
                clamped_rect(col_op_x, ry + 6.0, 92.0, 14.0),
                event.operator_badge_id.as_str(),
                10.0,
                color_text_secondary,
            ));
            let sum_w = (col_hash_x - col_sum_x - 8.0).max(0.0);
            cmds.push(Draw2dCommand::text(
                clamped_rect(col_sum_x, ry + 6.0, sum_w, 14.0),
                event.summary_zh.as_str(),
                10.0,
                color_text_primary,
            ));
            let hash_status = if event.verified {
                COPY_STATUS_VERIFIED
            } else {
                COPY_STATUS_ALERT
            };
            cmds.push(Draw2dCommand::text(
                clamped_rect(col_hash_x, ry + 6.0, 108.0, 14.0),
                format!("{} · {}", event.link_hash_short_hex, hash_status),
                9.5,
                if event.verified {
                    color_success
                } else {
                    color_error
                },
            ));
        }
    }

    let primitive_count = cmds.len();
    let within_budget = primitive_count <= FORENSIC_CUSTODY_AUDIT_DRAW2D_BUDGET;
    cmds.truncate(FORENSIC_CUSTODY_AUDIT_DRAW2D_BUDGET);
    let stats = ForensicCustodyAuditRenderStats {
        primitive_count,
        rendered_events: visible_events,
        within_budget,
    };
    (cmds, stats)
}
