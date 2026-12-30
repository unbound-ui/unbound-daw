use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::restoration_rack_ui::copy;
use crate::views::restoration_rack_ui::state::{
    MAX_VISIBLE_HISTORY_ROWS, MAX_VISIBLE_PRESETS, RestorationRackLayout, RestorationRackUiState,
    clamp_rect, clamp_vec,
};
use crate::views::restoration_rack_ui::theme_bridge::RestorationRackTheme;

pub fn push_history_and_chain_commands(
    state: &RestorationRackUiState,
    theme: &RestorationRackTheme,
    layout: &RestorationRackLayout,
    canvas_w: f32,
    canvas_h: f32,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let panel = clamp_rect(layout.history_panel, canvas_w, canvas_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: theme.panel_bg.to_draw2d(),
        stroke: theme.border_subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    push_metric_badge(
        layout.snr_badge,
        copy::METRIC_SNR_IMPROVEMENT,
        copy::format_db_signed(state.snr_improvement_db),
        theme,
        canvas_w,
        canvas_h,
        cmds,
    );
    push_metric_badge(
        layout.transient_badge,
        copy::METRIC_TRANSIENT_PRESERVATION,
        copy::format_percent_zh(state.transient_preservation_pct),
        theme,
        canvas_w,
        canvas_h,
        cmds,
    );

    let chain_title_y = layout.run_batch_btn.origin.y + 4.0;
    let chain_title_w = (layout.run_batch_btn.origin.x - panel.origin.x - 16.0).max(60.0);
    cmds.push(Draw2dCommand::text(
        clamp_rect(
            Rect::new(panel.origin.x + 10.0, chain_title_y, chain_title_w, 18.0),
            canvas_w,
            canvas_h,
        ),
        copy::SECTION_BATCH_CHAIN,
        12.5,
        theme.text_primary.to_draw2d(),
    ));

    let run_btn = clamp_rect(layout.run_batch_btn, canvas_w, canvas_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: run_btn,
        radii: [6.0; 4],
        fill: theme.card_active_bg.to_draw2d(),
        stroke: theme.accent_primary.to_draw2d(),
        stroke_width: 1.2,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamp_rect(
            Rect::new(
                run_btn.origin.x + 8.0,
                run_btn.origin.y + 5.0,
                (run_btn.size.x - 12.0).max(16.0),
                14.0,
            ),
            canvas_w,
            canvas_h,
        ),
        copy::ACTION_RUN_BATCH,
        10.5,
        theme.text_primary.to_draw2d(),
    ));

    for (idx, preset_name) in state
        .preset_names_zh
        .iter()
        .take(MAX_VISIBLE_PRESETS)
        .enumerate()
    {
        let pill = clamp_rect(layout.preset_rects[idx], canvas_w, canvas_h);
        let active = *preset_name == state.active_preset_name_zh;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: pill,
            radii: [5.0; 4],
            fill: if active {
                theme.card_active_bg.to_draw2d()
            } else {
                theme.card_bg.to_draw2d()
            },
            stroke: if active {
                theme.accent_primary.to_draw2d()
            } else {
                theme.border_subtle.to_draw2d()
            },
            stroke_width: if active { 1.3 } else { 0.9 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            clamp_rect(
                Rect::new(
                    pill.origin.x + 6.0,
                    pill.origin.y + 5.0,
                    (pill.size.x - 10.0).max(16.0),
                    14.0,
                ),
                canvas_w,
                canvas_h,
            ),
            preset_name.clone(),
            10.0,
            if active {
                theme.text_primary.to_draw2d()
            } else {
                theme.text_secondary.to_draw2d()
            },
        ));
    }

    let divider_y = (layout.undo_btn.origin.y - 6.0).max(panel.origin.y + 10.0);
    cmds.push(Draw2dCommand::Line {
        start: clamp_vec(
            Vec2::new(panel.origin.x + 10.0, divider_y),
            canvas_w,
            canvas_h,
        ),
        end: clamp_vec(
            Vec2::new(panel.origin.x + panel.size.x - 10.0, divider_y),
            canvas_w,
            canvas_h,
        ),
        color: theme.border_subtle.to_draw2d(),
        width: 1.0,
        opacity: 1.0,
    });

    let hist_title_w = (layout.undo_btn.origin.x - panel.origin.x - 14.0).max(60.0);
    cmds.push(Draw2dCommand::text(
        clamp_rect(
            Rect::new(
                panel.origin.x + 10.0,
                layout.undo_btn.origin.y + 4.0,
                hist_title_w,
                18.0,
            ),
            canvas_w,
            canvas_h,
        ),
        copy::SECTION_HISTORY_STACK,
        12.5,
        theme.text_primary.to_draw2d(),
    ));

    push_small_action_btn(
        layout.undo_btn,
        copy::ACTION_UNDO,
        state.can_undo,
        theme,
        canvas_w,
        canvas_h,
        cmds,
    );
    push_small_action_btn(
        layout.redo_btn,
        copy::ACTION_REDO,
        state.can_redo,
        theme,
        canvas_w,
        canvas_h,
        cmds,
    );

    if state.history_rows.is_empty() {
        let empty_rect = clamp_rect(layout.history_row_rects[0], canvas_w, canvas_h);
        cmds.push(Draw2dCommand::text(
            empty_rect,
            copy::LABEL_EMPTY_HISTORY,
            11.0,
            theme.text_muted.to_draw2d(),
        ));
    } else {
        let total = state.history_rows.len();
        let start = total.saturating_sub(MAX_VISIBLE_HISTORY_ROWS);
        for (visible_idx, row) in state.history_rows[start..].iter().enumerate() {
            let rect = clamp_rect(layout.history_row_rects[visible_idx], canvas_w, canvas_h);
            if rect.size.y < 8.0 {
                continue;
            }
            cmds.push(Draw2dCommand::RoundedRect {
                rect,
                radii: [4.0; 4],
                fill: if row.is_current {
                    theme.card_active_bg.to_draw2d()
                } else {
                    theme.card_bg.to_draw2d()
                },
                stroke: if row.is_current {
                    theme.accent_primary.to_draw2d()
                } else {
                    theme.border_subtle.to_draw2d()
                },
                stroke_width: if row.is_current { 1.2 } else { 0.8 },
                opacity: 1.0,
            });

            cmds.push(Draw2dCommand::Circle {
                center: clamp_vec(
                    Vec2::new(rect.origin.x + 10.0, rect.origin.y + rect.size.y * 0.5),
                    canvas_w,
                    canvas_h,
                ),
                radius: 3.2,
                fill: if row.is_current {
                    theme.accent_primary.to_draw2d()
                } else if row.enabled {
                    theme.status_enabled.to_draw2d()
                } else {
                    theme.status_bypassed.to_draw2d()
                },
                stroke: theme.border_subtle.with_alpha(0).to_draw2d(),
                stroke_width: 0.0,
                opacity: 1.0,
            });

            let tag_w = 34.0;
            let text_w = (rect.size.x - 22.0 - tag_w).max(32.0);
            cmds.push(Draw2dCommand::text(
                clamp_rect(
                    Rect::new(
                        rect.origin.x + 18.0,
                        rect.origin.y + (rect.size.y - 13.0).max(0.0) * 0.5,
                        text_w,
                        13.0,
                    ),
                    canvas_w,
                    canvas_h,
                ),
                format!("{}. {}", row.step_index + 1, row.label_zh),
                10.5,
                if row.enabled {
                    theme.text_primary.to_draw2d()
                } else {
                    theme.text_muted.to_draw2d()
                },
            ));

            let status_str = if row.is_current {
                copy::LABEL_CURRENT_STEP
            } else if row.enabled {
                copy::STATUS_ENABLED
            } else {
                copy::STATUS_BYPASSED
            };
            cmds.push(Draw2dCommand::text(
                clamp_rect(
                    Rect::new(
                        rect.origin.x + rect.size.x - tag_w - 4.0,
                        rect.origin.y + (rect.size.y - 12.0).max(0.0) * 0.5,
                        tag_w,
                        12.0,
                    ),
                    canvas_w,
                    canvas_h,
                ),
                status_str,
                9.5,
                if row.is_current {
                    theme.accent_primary.to_draw2d()
                } else {
                    theme.text_secondary.to_draw2d()
                },
            ));
        }
    }

    cmds.len().saturating_sub(start_len)
}

fn push_metric_badge(
    badge_rect: Rect,
    label_zh: &str,
    value_zh: String,
    theme: &RestorationRackTheme,
    canvas_w: f32,
    canvas_h: f32,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let rect = clamp_rect(badge_rect, canvas_w, canvas_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: theme.lcd_bg.to_draw2d(),
        stroke: theme.border_subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamp_rect(
            Rect::new(
                rect.origin.x + 8.0,
                rect.origin.y + 5.0,
                (rect.size.x - 14.0).max(24.0),
                13.0,
            ),
            canvas_w,
            canvas_h,
        ),
        label_zh,
        10.0,
        theme.text_secondary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        clamp_rect(
            Rect::new(
                rect.origin.x + 8.0,
                rect.origin.y + 20.0,
                (rect.size.x - 14.0).max(24.0),
                16.0,
            ),
            canvas_w,
            canvas_h,
        ),
        value_zh,
        13.0,
        theme.lcd_digits.to_draw2d(),
    ));
}

fn push_small_action_btn(
    rect_raw: Rect,
    label_zh: &str,
    enabled: bool,
    theme: &RestorationRackTheme,
    canvas_w: f32,
    canvas_h: f32,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let rect = clamp_rect(rect_raw, canvas_w, canvas_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill: if enabled {
            theme.card_bg.to_draw2d()
        } else {
            theme.canvas_bg.to_draw2d()
        },
        stroke: if enabled {
            theme.border_strong.to_draw2d()
        } else {
            theme.border_subtle.to_draw2d()
        },
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamp_rect(
            Rect::new(
                rect.origin.x + 12.0,
                rect.origin.y + 5.0,
                (rect.size.x - 16.0).max(16.0),
                14.0,
            ),
            canvas_w,
            canvas_h,
        ),
        label_zh,
        10.5,
        if enabled {
            theme.text_primary.to_draw2d()
        } else {
            theme.text_muted.to_draw2d()
        },
    ));
}
