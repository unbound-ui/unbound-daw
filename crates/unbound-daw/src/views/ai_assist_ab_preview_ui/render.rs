use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::ai_assist_ab_preview_ui::copy::{
    COPY_BTN_COMMIT_DRAFT, COPY_BTN_RESTORE_SELECTED, COPY_COL_AFTER, COPY_COL_BEFORE,
    COPY_COL_DELTA, COPY_COL_PARAM, COPY_COL_TRACK, COPY_DIFF_EMPTY, COPY_LOUDNESS_MATCH_LABEL,
    COPY_LOUDNESS_MATCH_OFF, COPY_LOUDNESS_MATCH_ON, COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE,
    COPY_SECTION_DIFF_TABLE, COPY_SECTION_TIMELINE, COPY_SLOT_ACTIVE_BADGE_A,
    COPY_SLOT_ACTIVE_BADGE_B, COPY_SLOT_BASELINE_A, COPY_SLOT_TWEAKED_B,
    COPY_SNAPSHOT_CURRENT_BADGE, COPY_SNAPSHOT_SELECTED_BADGE, COPY_TIMELINE_EMPTY,
    format_diff_count_badge, format_diff_overflow, format_snapshot_count_badge,
    format_snapshot_param_count, format_snapshot_sequence, format_trim_db,
};
use crate::views::ai_assist_ab_preview_ui::layout::AiAssistAbLayout;
use crate::views::ai_assist_ab_preview_ui::model::{
    AB_SWITCH_BAR_BUDGET, ACTION_BAR_BUDGET, AiAssistAbRenderStats, DIFF_TABLE_BUDGET,
    MIX_AB_ROLLBACK_UI_PRIMITIVE_BUDGET, MixAbRollbackViewModel, MixAbSlotDisplay, TIMELINE_BUDGET,
};
use crate::views::ai_assist_ab_preview_ui::theme_bridge::AiAssistAbColors;
use crate::views::studio_theme::ssot::StudioThemeTokens;

pub fn render_panel_commands(
    vm: &MixAbRollbackViewModel,
    theme: &StudioThemeTokens,
    viewport: Rect,
    cmds: &mut Vec<Draw2dCommand>,
) -> AiAssistAbRenderStats {
    let start_len = cmds.len();
    let colors = AiAssistAbColors::from_tokens(theme);
    let layout = AiAssistAbLayout::compute(
        viewport,
        vm.visible_diff_count(),
        vm.visible_snapshot_count(),
    );

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.root_rect,
        radii: [10.0; 4],
        fill: AiAssistAbColors::draw2d(colors.canvas_bg),
        stroke: AiAssistAbColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let switch_bar_primitives = push_switch_bar_commands(vm, &layout, &colors, cmds);
    let diff_table_primitives = push_diff_table_commands(vm, &layout, &colors, cmds);
    let timeline_primitives = push_timeline_commands(vm, &layout, &colors, cmds);
    let action_bar_primitives = push_action_bar_commands(vm, &layout, &colors, cmds);

    let total_primitives = cmds.len().saturating_sub(start_len);
    debug_assert!(switch_bar_primitives <= AB_SWITCH_BAR_BUDGET);
    debug_assert!(diff_table_primitives <= DIFF_TABLE_BUDGET);
    debug_assert!(timeline_primitives <= TIMELINE_BUDGET);
    debug_assert!(action_bar_primitives <= ACTION_BAR_BUDGET);
    debug_assert!(total_primitives <= MIX_AB_ROLLBACK_UI_PRIMITIVE_BUDGET);

    AiAssistAbRenderStats {
        switch_bar_primitives,
        diff_table_primitives,
        timeline_primitives,
        action_bar_primitives,
        total_primitives,
    }
}

fn push_switch_bar_commands(
    vm: &MixAbRollbackViewModel,
    layout: &AiAssistAbLayout,
    colors: &AiAssistAbColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let bar = layout.switch_bar_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: bar,
        radii: [8.0; 4],
        fill: AiAssistAbColors::draw2d(colors.panel_bg),
        stroke: AiAssistAbColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let title_w = (layout.slot_a_rect.origin.x - bar.origin.x - 24.0).max(120.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(bar.origin.x + 14.0, bar.origin.y + 10.0, title_w, 22.0),
        COPY_PANEL_TITLE,
        15.0,
        AiAssistAbColors::draw2d(colors.text_primary),
    ));

    let subtitle_text = match vm.active_slot {
        MixAbSlotDisplay::BaselineA => COPY_SLOT_ACTIVE_BADGE_A,
        MixAbSlotDisplay::TweakedB => COPY_SLOT_ACTIVE_BADGE_B,
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(bar.origin.x + 14.0, bar.origin.y + 34.0, title_w, 16.0),
        &format!("{subtitle_text}  ·  {COPY_PANEL_SUBTITLE}"),
        10.5,
        AiAssistAbColors::draw2d(colors.text_secondary),
    ));

    let is_a = vm.active_slot == MixAbSlotDisplay::BaselineA;
    push_slot_button(layout.slot_a_rect, COPY_SLOT_BASELINE_A, is_a, colors, cmds);
    push_slot_button(layout.slot_b_rect, COPY_SLOT_TWEAKED_B, !is_a, colors, cmds);

    let match_fill = if vm.loudness_match_enabled {
        colors.selection_fill
    } else {
        colors.card_bg
    };
    let match_stroke = if vm.loudness_match_enabled {
        colors.selection_border
    } else {
        colors.control_border
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.loudness_toggle_rect,
        radii: [6.0; 4],
        fill: AiAssistAbColors::draw2d(match_fill),
        stroke: AiAssistAbColors::draw2d(match_stroke),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let match_state = if vm.loudness_match_enabled {
        COPY_LOUDNESS_MATCH_ON
    } else {
        COPY_LOUDNESS_MATCH_OFF
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.loudness_toggle_rect.origin.x + 8.0,
            layout.loudness_toggle_rect.origin.y + 7.0,
            layout.loudness_toggle_rect.size.x - 16.0,
            16.0,
        ),
        &format!("{COPY_LOUDNESS_MATCH_LABEL} {match_state}"),
        10.5,
        AiAssistAbColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.loudness_readout_rect,
        radii: [6.0; 4],
        fill: AiAssistAbColors::draw2d(colors.lcd_bg),
        stroke: AiAssistAbColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.loudness_readout_rect.origin.x + 8.0,
            layout.loudness_readout_rect.origin.y + 7.0,
            layout.loudness_readout_rect.size.x - 16.0,
            16.0,
        ),
        &format_trim_db(vm.loudness_trim_db),
        10.5,
        AiAssistAbColors::draw2d(colors.lcd_digits),
    ));

    cmds.len().saturating_sub(start_len)
}

fn push_slot_button(
    rect: Rect,
    label: &str,
    active: bool,
    colors: &AiAssistAbColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let fill = if active {
        colors.accent_primary
    } else {
        colors.card_bg
    };
    let stroke = if active {
        colors.focus_ring
    } else {
        colors.control_border
    };
    let text_color = if active {
        colors.text_on_accent
    } else {
        colors.text_primary
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: AiAssistAbColors::draw2d(fill),
        stroke: AiAssistAbColors::draw2d(stroke),
        stroke_width: if active { 1.4 } else { 1.0 },
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 10.0,
            rect.origin.y + 7.0,
            rect.size.x - 20.0,
            16.0,
        ),
        label,
        11.0,
        AiAssistAbColors::draw2d(text_color),
    ));
}

fn push_diff_table_commands(
    vm: &MixAbRollbackViewModel,
    layout: &AiAssistAbLayout,
    colors: &AiAssistAbColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let panel = layout.diff_table_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: AiAssistAbColors::draw2d(colors.panel_bg),
        stroke: AiAssistAbColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 12.0, panel.origin.y + 10.0, 180.0, 18.0),
        COPY_SECTION_DIFF_TABLE,
        13.0,
        AiAssistAbColors::draw2d(colors.text_primary),
    ));

    let badge_text = format_diff_count_badge(layout.diff_row_rects.len(), vm.diff_entries.len());
    let badge_w = 132.0;
    let badge_rect = Rect::new(
        panel.origin.x + panel.size.x - 12.0 - badge_w,
        panel.origin.y + 8.0,
        badge_w,
        20.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: badge_rect,
        radii: [5.0; 4],
        fill: AiAssistAbColors::draw2d(colors.accent_soft),
        stroke: AiAssistAbColors::none(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            badge_rect.origin.x + 8.0,
            badge_rect.origin.y + 3.0,
            badge_rect.size.x - 16.0,
            14.0,
        ),
        &badge_text,
        10.0,
        AiAssistAbColors::draw2d(colors.text_primary),
    ));

    let col_y = panel.origin.y + 34.0;
    let inner_x = panel.origin.x + 14.0;
    let inner_w = (panel.size.x - 28.0).max(200.0);
    let track_x = inner_x;
    let param_x = inner_x + inner_w * 0.18;
    let before_x = inner_x + inner_w * 0.44;
    let after_x = inner_x + inner_w * 0.63;
    let delta_x = inner_x + inner_w * 0.82;

    for (x, label, w) in [
        (track_x, COPY_COL_TRACK, inner_w * 0.17),
        (param_x, COPY_COL_PARAM, inner_w * 0.25),
        (before_x, COPY_COL_BEFORE, inner_w * 0.18),
        (after_x, COPY_COL_AFTER, inner_w * 0.18),
        (delta_x, COPY_COL_DELTA, inner_w * 0.18),
    ] {
        cmds.push(Draw2dCommand::text(
            Rect::new(x, col_y, w, 16.0),
            label,
            10.0,
            AiAssistAbColors::draw2d(colors.text_secondary),
        ));
    }

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(panel.origin.x + 10.0, panel.origin.y + 52.0),
        end: Vec2::new(panel.origin.x + panel.size.x - 10.0, panel.origin.y + 52.0),
        color: AiAssistAbColors::draw2d(colors.divider),
        width: 1.0,
        opacity: 1.0,
    });

    if layout.diff_row_rects.is_empty() {
        cmds.push(Draw2dCommand::text(
            Rect::new(panel.origin.x + 16.0, panel.origin.y + 72.0, inner_w, 20.0),
            COPY_DIFF_EMPTY,
            11.0,
            AiAssistAbColors::draw2d(colors.text_secondary),
        ));
    } else {
        for (idx, row_rect) in layout.diff_row_rects.iter().enumerate() {
            if let Some(entry) = vm.diff_entries.get(idx) {
                let row_fill = if idx % 2 == 0 {
                    colors.card_bg
                } else {
                    colors.overlay_bg
                };
                cmds.push(Draw2dCommand::RoundedRect {
                    rect: *row_rect,
                    radii: [4.0; 4],
                    fill: AiAssistAbColors::draw2d(row_fill),
                    stroke: AiAssistAbColors::none(),
                    stroke_width: 0.0,
                    opacity: 1.0,
                });

                let text_y = row_rect.origin.y + (row_rect.size.y - 14.0).max(0.0) * 0.5;
                let delta_color = if entry.delta_text.starts_with('+') {
                    colors.status_warning
                } else if entry.delta_text.starts_with('-') {
                    colors.status_success
                } else {
                    colors.text_secondary
                };

                cmds.push(Draw2dCommand::text(
                    Rect::new(track_x, text_y, inner_w * 0.17, 14.0),
                    &entry.track_label,
                    10.0,
                    AiAssistAbColors::draw2d(colors.text_primary),
                ));
                cmds.push(Draw2dCommand::text(
                    Rect::new(param_x, text_y, inner_w * 0.25, 14.0),
                    &entry.param_label,
                    10.0,
                    AiAssistAbColors::draw2d(colors.text_primary),
                ));
                cmds.push(Draw2dCommand::text(
                    Rect::new(before_x, text_y, inner_w * 0.18, 14.0),
                    &entry.before_text,
                    10.0,
                    AiAssistAbColors::draw2d(colors.text_secondary),
                ));
                cmds.push(Draw2dCommand::text(
                    Rect::new(after_x, text_y, inner_w * 0.18, 14.0),
                    &entry.after_text,
                    10.0,
                    AiAssistAbColors::draw2d(colors.text_primary),
                ));
                cmds.push(Draw2dCommand::text(
                    Rect::new(delta_x, text_y, inner_w * 0.18, 14.0),
                    &entry.delta_text,
                    10.0,
                    AiAssistAbColors::draw2d(delta_color),
                ));
            }
        }
    }

    let overflow = vm.overflow_diff_count();
    if overflow > 0 {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                panel.origin.x + 12.0,
                panel.origin.y + panel.size.y - 20.0,
                inner_w,
                16.0,
            ),
            &format_diff_overflow(overflow),
            10.0,
            AiAssistAbColors::draw2d(colors.text_secondary),
        ));
    }

    cmds.len().saturating_sub(start_len)
}

fn push_timeline_commands(
    vm: &MixAbRollbackViewModel,
    layout: &AiAssistAbLayout,
    colors: &AiAssistAbColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let panel = layout.timeline_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: AiAssistAbColors::draw2d(colors.panel_bg),
        stroke: AiAssistAbColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 12.0, panel.origin.y + 10.0, 150.0, 18.0),
        COPY_SECTION_TIMELINE,
        13.0,
        AiAssistAbColors::draw2d(colors.text_primary),
    ));

    let badge_text =
        format_snapshot_count_badge(layout.snapshot_node_rects.len(), vm.rollback_entries.len());
    cmds.push(Draw2dCommand::text(
        Rect::new(
            panel.origin.x + panel.size.x - 134.0,
            panel.origin.y + 12.0,
            122.0,
            14.0,
        ),
        &badge_text,
        10.0,
        AiAssistAbColors::draw2d(colors.text_secondary),
    ));

    if layout.snapshot_node_rects.is_empty() {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                panel.origin.x + 14.0,
                panel.origin.y + 52.0,
                (panel.size.x - 28.0).max(120.0),
                20.0,
            ),
            COPY_TIMELINE_EMPTY,
            11.0,
            AiAssistAbColors::draw2d(colors.text_secondary),
        ));
        return cmds.len().saturating_sub(start_len);
    }

    if let (Some(first), Some(last)) = (
        layout.snapshot_node_rects.first(),
        layout.snapshot_node_rects.last(),
    ) {
        let rail_x = first.origin.x + 12.0;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(rail_x, first.origin.y + first.size.y * 0.5),
            end: Vec2::new(rail_x, last.origin.y + last.size.y * 0.5),
            color: AiAssistAbColors::draw2d(colors.border_strong),
            width: 2.0,
            opacity: 1.0,
        });
    }

    for (idx, node_rect) in layout.snapshot_node_rects.iter().enumerate() {
        if let Some(entry) = vm.rollback_entries.get(idx) {
            let is_selected =
                vm.selected_snapshot_id.as_deref() == Some(entry.snapshot_id.as_str());
            let fill = if is_selected {
                colors.selection_fill
            } else {
                colors.card_bg
            };
            let stroke = if is_selected {
                colors.focus_ring
            } else if entry.is_current {
                colors.status_success
            } else {
                colors.border_subtle
            };

            cmds.push(Draw2dCommand::RoundedRect {
                rect: *node_rect,
                radii: [6.0; 4],
                fill: AiAssistAbColors::draw2d(fill),
                stroke: AiAssistAbColors::draw2d(stroke),
                stroke_width: if is_selected { 1.5 } else { 1.0 },
                opacity: 1.0,
            });

            let dot_size = 10.0;
            let dot_rect = Rect::new(
                node_rect.origin.x + 7.0,
                node_rect.origin.y + (node_rect.size.y - dot_size) * 0.5,
                dot_size,
                dot_size,
            );
            let dot_fill = if entry.is_current {
                colors.status_success
            } else if is_selected {
                colors.accent_primary
            } else {
                colors.border_strong
            };
            cmds.push(Draw2dCommand::RoundedRect {
                rect: dot_rect,
                radii: [5.0; 4],
                fill: AiAssistAbColors::draw2d(dot_fill),
                stroke: AiAssistAbColors::none(),
                stroke_width: 0.0,
                opacity: 1.0,
            });

            let text_x = node_rect.origin.x + 24.0;
            let text_w = (node_rect.size.x - 102.0).max(80.0);
            let text_y = node_rect.origin.y + (node_rect.size.y - 14.0).max(0.0) * 0.5;
            let seq_text = format_snapshot_sequence(entry.sequence_no);
            let count_text = format_snapshot_param_count(entry.param_count);

            cmds.push(Draw2dCommand::text(
                Rect::new(text_x, text_y, text_w, 14.0),
                &format!("{seq_text}  {}  ({count_text})", entry.label),
                10.0,
                AiAssistAbColors::draw2d(colors.text_primary),
            ));

            if entry.is_current || is_selected {
                let tag_label = if entry.is_current {
                    COPY_SNAPSHOT_CURRENT_BADGE
                } else {
                    COPY_SNAPSHOT_SELECTED_BADGE
                };
                let tag_w = 56.0;
                let tag_rect = Rect::new(
                    node_rect.origin.x + node_rect.size.x - 8.0 - tag_w,
                    node_rect.origin.y + (node_rect.size.y - 16.0).max(0.0) * 0.5,
                    tag_w,
                    16.0,
                );
                let tag_fill = if entry.is_current {
                    colors.status_success
                } else {
                    colors.accent_primary
                };
                cmds.push(Draw2dCommand::RoundedRect {
                    rect: tag_rect,
                    radii: [4.0; 4],
                    fill: AiAssistAbColors::draw2d(tag_fill),
                    stroke: AiAssistAbColors::none(),
                    stroke_width: 0.0,
                    opacity: 1.0,
                });
                cmds.push(Draw2dCommand::text(
                    Rect::new(
                        tag_rect.origin.x + 6.0,
                        tag_rect.origin.y + 1.0,
                        tag_w - 12.0,
                        14.0,
                    ),
                    tag_label,
                    9.0,
                    AiAssistAbColors::draw2d(colors.text_on_accent),
                ));
            }
        }
    }

    cmds.len().saturating_sub(start_len)
}

fn push_action_bar_commands(
    vm: &MixAbRollbackViewModel,
    layout: &AiAssistAbLayout,
    colors: &AiAssistAbColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let bar = layout.action_bar_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: bar,
        radii: [8.0; 4],
        fill: AiAssistAbColors::draw2d(colors.panel_bg),
        stroke: AiAssistAbColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let status_w = (layout.commit_button_rect.origin.x - bar.origin.x - 24.0).max(120.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(bar.origin.x + 14.0, bar.origin.y + 18.0, status_w, 16.0),
        vm.status_message(),
        10.5,
        AiAssistAbColors::draw2d(colors.text_secondary),
    ));

    push_action_button(
        layout.commit_button_rect,
        COPY_BTN_COMMIT_DRAFT,
        vm.can_commit_draft,
        true,
        colors,
        cmds,
    );
    push_action_button(
        layout.restore_button_rect,
        COPY_BTN_RESTORE_SELECTED,
        vm.can_restore_selected(),
        false,
        colors,
        cmds,
    );

    cmds.len().saturating_sub(start_len)
}

fn push_action_button(
    rect: Rect,
    label: &str,
    enabled: bool,
    primary: bool,
    colors: &AiAssistAbColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let fill = if !enabled {
        colors.overlay_bg
    } else if primary {
        colors.accent_primary
    } else {
        colors.card_bg
    };
    let stroke = if !enabled {
        colors.border_subtle
    } else if primary {
        colors.focus_ring
    } else {
        colors.status_warning
    };
    let text_color = if !enabled {
        colors.text_disabled
    } else if primary {
        colors.text_on_accent
    } else {
        colors.text_primary
    };

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: AiAssistAbColors::draw2d(fill),
        stroke: AiAssistAbColors::draw2d(stroke),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 10.0,
            rect.origin.y + 8.0,
            rect.size.x - 20.0,
            16.0,
        ),
        label,
        11.0,
        AiAssistAbColors::draw2d(text_color),
    ));
}
