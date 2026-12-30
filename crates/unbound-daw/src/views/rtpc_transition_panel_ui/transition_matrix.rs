use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::rtpc_transition_panel_ui::copy::{
    COPY_BTN_EXPORT_DATA, COPY_BTN_EXPORT_TABLE, COPY_BTN_REPLAY_START, COPY_BTN_REPLAY_STOP,
    COPY_COL_BRIDGE, COPY_COL_DEST, COPY_COL_FADE, COPY_COL_SOURCE, COPY_COL_SYNC,
    COPY_EMPTY_RULES, COPY_REGION_C_TITLE, format_diag_badge,
};
use crate::views::rtpc_transition_panel_ui::state::{
    MAX_VISIBLE_RULE_ROWS, REGION_C_MAX_PRIMITIVES, RtpcPanelLayoutMetrics,
    RtpcTransitionPanelState,
};
use crate::views::rtpc_transition_panel_ui::theme_bridge::RtpcPanelColors;

pub fn push_transition_matrix_commands(
    state: &RtpcTransitionPanelState,
    layout: &RtpcPanelLayoutMetrics,
    colors: &RtpcPanelColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let rect = layout.region_c_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: RtpcPanelColors::draw2d(colors.panel_bg),
        stroke: RtpcPanelColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 11.0, 220.0, 18.0),
        COPY_REGION_C_TITLE,
        12.5,
        RtpcPanelColors::draw2d(colors.text_primary),
    ));

    let diag_text = format_diag_badge(state.diagnostic_warning_count);
    let diag_color = if state.diagnostic_warning_count == 0 {
        colors.status_success
    } else {
        colors.status_warning
    };
    let diag_rect = Rect::new(
        layout.replay_btn_rect.origin.x - 96.0,
        rect.origin.y + 8.0,
        88.0,
        24.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: diag_rect,
        radii: [4.0; 4],
        fill: RtpcPanelColors::draw2d(colors.card_bg),
        stroke: RtpcPanelColors::draw2d(diag_color),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(diag_rect.origin.x + 10.0, diag_rect.origin.y + 12.0),
        radius: 3.0,
        fill: RtpcPanelColors::draw2d(diag_color),
        stroke: RtpcPanelColors::draw2d(diag_color),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            diag_rect.origin.x + 18.0,
            diag_rect.origin.y + 5.0,
            66.0,
            14.0,
        ),
        &diag_text,
        10.0,
        RtpcPanelColors::draw2d(colors.text_primary),
    ));

    let replay_label = if state.scenario_replaying {
        COPY_BTN_REPLAY_STOP
    } else {
        COPY_BTN_REPLAY_START
    };
    for (btn_rect, label, active) in [
        (
            layout.replay_btn_rect,
            replay_label,
            state.scenario_replaying,
        ),
        (layout.export_data_btn_rect, COPY_BTN_EXPORT_DATA, false),
        (layout.export_table_btn_rect, COPY_BTN_EXPORT_TABLE, false),
    ] {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: btn_rect,
            radii: [4.0; 4],
            fill: RtpcPanelColors::draw2d(if active {
                colors.selection_fill
            } else {
                colors.card_bg
            }),
            stroke: RtpcPanelColors::draw2d(if active {
                colors.selection_border
            } else {
                colors.border_strong
            }),
            stroke_width: if active { 1.3 } else { 0.9 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                btn_rect.origin.x + 12.0,
                btn_rect.origin.y + 5.0,
                btn_rect.size.x - 16.0,
                14.0,
            ),
            label,
            10.5,
            RtpcPanelColors::draw2d(colors.text_primary),
        ));
    }

    let hdr = layout.rules_header_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: hdr,
        radii: [4.0; 4],
        fill: RtpcPanelColors::draw2d(colors.card_bg),
        stroke: RtpcPanelColors::draw2d(colors.border_subtle),
        stroke_width: 0.8,
        opacity: 1.0,
    });

    let col_fracs = [0.0f32, 0.16, 0.32, 0.46, 0.78];
    let col_widths = [0.16f32, 0.16, 0.14, 0.32, 0.22];
    let col_titles = [
        COPY_COL_SOURCE,
        COPY_COL_DEST,
        COPY_COL_SYNC,
        COPY_COL_FADE,
        COPY_COL_BRIDGE,
    ];
    for i in 0..5 {
        let cx = hdr.origin.x + hdr.size.x * col_fracs[i] + 8.0;
        let cw = (hdr.size.x * col_widths[i] - 12.0).max(40.0);
        cmds.push(Draw2dCommand::text(
            Rect::new(cx, hdr.origin.y + 4.0, cw, 14.0),
            col_titles[i],
            10.5,
            RtpcPanelColors::draw2d(colors.text_secondary),
        ));
    }

    let body = layout.rules_body_rect;
    let row_count = state.rule_rows.len().min(MAX_VISIBLE_RULE_ROWS);
    if row_count == 0 {
        cmds.push(Draw2dCommand::text(
            Rect::new(body.origin.x + 12.0, body.origin.y + 18.0, 260.0, 16.0),
            COPY_EMPTY_RULES,
            11.0,
            RtpcPanelColors::draw2d(colors.text_secondary),
        ));
    } else {
        let row_h = (body.size.y / (row_count as f32)).clamp(18.0, 28.0);
        for (idx, row) in state.rule_rows.iter().take(row_count).enumerate() {
            let ry = body.origin.y + (idx as f32) * row_h;
            let row_rect = Rect::new(body.origin.x, ry, body.size.x, (row_h - 2.0).max(16.0));
            let row_bg = if row.selected {
                colors.selection_fill
            } else if idx % 2 == 1 {
                colors.row_alt_bg
            } else {
                colors.card_bg
            };
            let row_border = if row.selected {
                colors.selection_border
            } else {
                colors.border_subtle
            };

            cmds.push(Draw2dCommand::RoundedRect {
                rect: row_rect,
                radii: [3.0; 4],
                fill: RtpcPanelColors::draw2d(row_bg),
                stroke: RtpcPanelColors::draw2d(row_border),
                stroke_width: if row.selected { 1.2 } else { 0.6 },
                opacity: 1.0,
            });

            if row.selected {
                cmds.push(Draw2dCommand::RoundedRect {
                    rect: Rect::new(
                        row_rect.origin.x + 1.0,
                        row_rect.origin.y + 2.0,
                        3.0,
                        row_rect.size.y - 4.0,
                    ),
                    radii: [1.5; 4],
                    fill: RtpcPanelColors::draw2d(colors.accent_primary),
                    stroke: RtpcPanelColors::draw2d(colors.accent_primary),
                    stroke_width: 0.0,
                    opacity: 1.0,
                });
            }

            let vals = [
                row.source_label_zh.as_str(),
                row.dest_label_zh.as_str(),
                row.sync_label_zh.as_str(),
                row.fade_summary_zh.as_str(),
                row.bridge_label_zh.as_str(),
            ];
            for i in 0..5 {
                let cx = row_rect.origin.x + row_rect.size.x * col_fracs[i] + 8.0;
                let cw = (row_rect.size.x * col_widths[i] - 12.0).max(40.0);
                let text_color = if i == 2 {
                    colors.accent_primary
                } else if i == 4 {
                    colors.bridge_badge
                } else {
                    colors.text_primary
                };
                cmds.push(Draw2dCommand::text(
                    Rect::new(
                        cx,
                        row_rect.origin.y + (row_rect.size.y - 14.0) * 0.5,
                        cw,
                        14.0,
                    ),
                    vals[i],
                    10.5,
                    RtpcPanelColors::draw2d(text_color),
                ));
            }
        }
    }

    let foot = layout.footer_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: foot,
        radii: [4.0; 4],
        fill: RtpcPanelColors::draw2d(colors.lcd_bg),
        stroke: RtpcPanelColors::draw2d(colors.lcd_border),
        stroke_width: 0.8,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            foot.origin.x + 10.0,
            foot.origin.y + 5.0,
            (foot.size.x - 140.0).max(160.0),
            14.0,
        ),
        &state.status_summary_zh,
        10.5,
        RtpcPanelColors::draw2d(colors.lcd_digits),
    ));

    if state.scenario_replaying {
        let bar_w = 100.0;
        let bar_x = foot.origin.x + foot.size.x - bar_w - 10.0;
        let bar_y = foot.origin.y + 9.0;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(bar_x, bar_y, bar_w, 6.0),
            radii: [3.0; 4],
            fill: RtpcPanelColors::draw2d(colors.fader_track),
            stroke: RtpcPanelColors::draw2d(colors.border_subtle),
            stroke_width: 0.5,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(bar_x + 1.0, bar_y + 1.0, 62.0, 4.0),
            radii: [2.0; 4],
            fill: RtpcPanelColors::draw2d(colors.status_success),
            stroke: RtpcPanelColors::draw2d(colors.status_success),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    let emitted = cmds.len().saturating_sub(start_len);
    debug_assert!(emitted <= REGION_C_MAX_PRIMITIVES);
    emitted
}
