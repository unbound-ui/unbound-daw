use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::markov_lsystem_studio_ui::copy::{
    COPY_LSYSTEM_ADD_RULE, COPY_LSYSTEM_AXIOM, COPY_LSYSTEM_CONTOUR_TITLE,
    COPY_LSYSTEM_CURSOR_LABEL, COPY_LSYSTEM_DEPTH, COPY_LSYSTEM_REMOVE_RULE, COPY_LSYSTEM_RULE_OFF,
    COPY_LSYSTEM_RULE_ON, COPY_LSYSTEM_TITLE, COPY_LSYSTEM_TURTLE_CHORD,
    COPY_LSYSTEM_TURTLE_DURATION, COPY_LSYSTEM_TURTLE_FIFTHS, COPY_LSYSTEM_TURTLE_INTERVAL,
    COPY_LSYSTEM_TURTLE_LABEL, format_depth, format_percent,
};
use crate::views::markov_lsystem_studio_ui::theme_adapter::MarkovLSystemColors;
use crate::views::markov_lsystem_studio_ui::{
    LSYSTEM_EDITOR_MAX_PRIMITIVES, MAX_VISIBLE_LSYSTEM_RULES, MarkovLSystemProps, TurtleMappingMode,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LSystemEditorLayout {
    pub panel_rect: Rect,
    pub axiom_rect: Rect,
    pub depth_dec_rect: Rect,
    pub depth_inc_rect: Rect,
    pub add_rule_rect: Rect,
    pub turtle_mode_rects: [Rect; 4],
    pub rule_list_rect: Rect,
    pub rule_row_height: f32,
    pub contour_rect: Rect,
}

impl LSystemEditorLayout {
    #[must_use]
    pub fn compute(rect: Rect) -> Self {
        let pad = 12.0;
        let inner_x = rect.origin.x + pad;
        let inner_w = (rect.size.x - pad * 2.0).max(200.0);

        let top_row_y = rect.origin.y + 34.0;
        let axiom_w = (inner_w * 0.44).clamp(130.0, 240.0);
        let axiom_rect = Rect::new(inner_x, top_row_y, axiom_w, 26.0);

        let depth_x = axiom_rect.origin.x + axiom_w + 8.0;
        let depth_dec_rect = Rect::new(depth_x + 56.0, top_row_y + 1.0, 22.0, 24.0);
        let depth_inc_rect = Rect::new(depth_x + 114.0, top_row_y + 1.0, 22.0, 24.0);

        let add_w = 70.0;
        let add_rule_rect = Rect::new(
            (inner_x + inner_w - add_w).max(depth_inc_rect.origin.x + 26.0),
            top_row_y + 1.0,
            add_w,
            24.0,
        );

        let turtle_y = top_row_y + 32.0;
        let turtle_label_w = 56.0;
        let mode_gap = 6.0;
        let mode_w = ((inner_w - turtle_label_w - mode_gap * 3.0) / 4.0).max(60.0);
        let mut turtle_mode_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); 4];
        for (idx, slot) in turtle_mode_rects.iter_mut().enumerate() {
            *slot = Rect::new(
                inner_x + turtle_label_w + idx as f32 * (mode_w + mode_gap),
                turtle_y,
                mode_w,
                22.0,
            );
        }

        let contour_h = 96.0;
        let contour_y = rect.origin.y + rect.size.y - pad - contour_h;
        let contour_rect = Rect::new(inner_x, contour_y, inner_w, contour_h);

        let list_y = turtle_y + 30.0;
        let list_h = (contour_y - 10.0 - list_y).max(160.0);
        let rule_list_rect = Rect::new(inner_x, list_y, inner_w, list_h);
        let rule_row_height = list_h / MAX_VISIBLE_LSYSTEM_RULES as f32;

        Self {
            panel_rect: rect,
            axiom_rect,
            depth_dec_rect,
            depth_inc_rect,
            add_rule_rect,
            turtle_mode_rects,
            rule_list_rect,
            rule_row_height,
            contour_rect,
        }
    }

    #[must_use]
    pub fn rule_card_rect(&self, index: usize) -> Rect {
        let gap = 3.0;
        Rect::new(
            self.rule_list_rect.origin.x,
            self.rule_list_rect.origin.y + index as f32 * self.rule_row_height,
            self.rule_list_rect.size.x,
            (self.rule_row_height - gap).max(18.0),
        )
    }

    #[must_use]
    pub fn rule_toggle_rect(&self, index: usize) -> Rect {
        let card = self.rule_card_rect(index);
        Rect::new(
            card.origin.x + 6.0,
            card.origin.y + 3.0,
            44.0,
            (card.size.y - 6.0).max(14.0),
        )
    }

    #[must_use]
    pub fn rule_remove_rect(&self, index: usize) -> Rect {
        let card = self.rule_card_rect(index);
        Rect::new(
            card.origin.x + card.size.x - 46.0,
            card.origin.y + 3.0,
            40.0,
            (card.size.y - 6.0).max(14.0),
        )
    }
}

pub fn push_lsystem_editor_commands(
    state: &MarkovLSystemProps,
    rect: Rect,
    colors: &MarkovLSystemColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let layout = LSystemEditorLayout::compute(rect);

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: MarkovLSystemColors::draw2d(colors.panel_bg),
        stroke: MarkovLSystemColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 8.0, 220.0, 18.0),
        COPY_LSYSTEM_TITLE,
        13.0,
        MarkovLSystemColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.axiom_rect,
        radii: [5.0; 4],
        fill: MarkovLSystemColors::draw2d(colors.lcd_bg),
        stroke: MarkovLSystemColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let axiom_line = format!("{COPY_LSYSTEM_AXIOM}: {}", state.lsystem_axiom);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.axiom_rect.origin.x + 8.0,
            layout.axiom_rect.origin.y + 5.0,
            (layout.axiom_rect.size.x - 16.0).max(60.0),
            16.0,
        ),
        &axiom_line,
        10.5,
        MarkovLSystemColors::draw2d(colors.lcd_digits),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.axiom_rect.origin.x + layout.axiom_rect.size.x + 8.0,
            layout.axiom_rect.origin.y + 6.0,
            52.0,
            15.0,
        ),
        COPY_LSYSTEM_DEPTH,
        10.0,
        MarkovLSystemColors::draw2d(colors.text_secondary),
    ));

    push_small_button(cmds, layout.depth_dec_rect, "-", false, colors);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.depth_dec_rect.origin.x + layout.depth_dec_rect.size.x + 4.0,
            layout.axiom_rect.origin.y + 6.0,
            32.0,
            15.0,
        ),
        format_depth(state.lsystem_depth),
        10.5,
        MarkovLSystemColors::draw2d(colors.text_primary),
    ));
    push_small_button(cmds, layout.depth_inc_rect, "+", false, colors);
    push_small_button(
        cmds,
        layout.add_rule_rect,
        COPY_LSYSTEM_ADD_RULE,
        false,
        colors,
    );

    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 12.0,
            layout.turtle_mode_rects[0].origin.y + 4.0,
            54.0,
            15.0,
        ),
        COPY_LSYSTEM_TURTLE_LABEL,
        9.5,
        MarkovLSystemColors::draw2d(colors.text_secondary),
    ));

    let turtle_modes = [
        (
            TurtleMappingMode::IntervalStep,
            COPY_LSYSTEM_TURTLE_INTERVAL,
        ),
        (
            TurtleMappingMode::CircleOfFifths,
            COPY_LSYSTEM_TURTLE_FIFTHS,
        ),
        (TurtleMappingMode::ChordArpeggio, COPY_LSYSTEM_TURTLE_CHORD),
        (
            TurtleMappingMode::RhythmicDuration,
            COPY_LSYSTEM_TURTLE_DURATION,
        ),
    ];
    for (idx, (mode, label)) in turtle_modes.iter().enumerate() {
        let active = state.turtle_mapping == *mode;
        push_small_button(cmds, layout.turtle_mode_rects[idx], label, active, colors);
    }

    let visible_rules = state.lsystem_rules.len().min(MAX_VISIBLE_LSYSTEM_RULES);
    for (idx, rule) in state.lsystem_rules.iter().enumerate().take(visible_rules) {
        let card = layout.rule_card_rect(idx);
        let toggle_rect = layout.rule_toggle_rect(idx);
        let remove_rect = layout.rule_remove_rect(idx);

        cmds.push(Draw2dCommand::RoundedRect {
            rect: card,
            radii: [5.0; 4],
            fill: MarkovLSystemColors::draw2d(if rule.enabled {
                colors.card_bg
            } else {
                colors.overlay_bg
            }),
            stroke: MarkovLSystemColors::draw2d(if rule.enabled {
                colors.control_border
            } else {
                colors.border_subtle
            }),
            stroke_width: 0.9,
            opacity: 1.0,
        });

        let toggle_fill = if rule.enabled {
            colors.status_success
        } else {
            colors.meter_off
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: toggle_rect,
            radii: [4.0; 4],
            fill: MarkovLSystemColors::draw2d(toggle_fill),
            stroke: MarkovLSystemColors::draw2d(colors.border_subtle),
            stroke_width: 0.7,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                toggle_rect.origin.x + 6.0,
                toggle_rect.origin.y + (toggle_rect.size.y * 0.5 - 6.0).max(1.0),
                32.0,
                13.0,
            ),
            if rule.enabled {
                COPY_LSYSTEM_RULE_ON
            } else {
                COPY_LSYSTEM_RULE_OFF
            },
            9.0,
            MarkovLSystemColors::draw2d(colors.readable_text_on(toggle_fill)),
        ));

        let rule_expr = format!("{} -> {}", rule.predecessor, rule.successor);
        let expr_x = toggle_rect.origin.x + toggle_rect.size.x + 8.0;
        let prob_w = 42.0;
        let expr_w = (remove_rect.origin.x - prob_w - 10.0 - expr_x).max(60.0);
        cmds.push(Draw2dCommand::text(
            Rect::new(
                expr_x,
                card.origin.y + (card.size.y * 0.5 - 6.0).max(2.0),
                expr_w,
                14.0,
            ),
            &rule_expr,
            10.0,
            MarkovLSystemColors::draw2d(if rule.enabled {
                colors.text_primary
            } else {
                colors.text_disabled
            }),
        ));

        cmds.push(Draw2dCommand::text(
            Rect::new(
                remove_rect.origin.x - prob_w - 4.0,
                card.origin.y + (card.size.y * 0.5 - 6.0).max(2.0),
                prob_w,
                14.0,
            ),
            format_percent(rule.probability),
            9.5,
            MarkovLSystemColors::draw2d(colors.text_secondary),
        ));

        cmds.push(Draw2dCommand::RoundedRect {
            rect: remove_rect,
            radii: [4.0; 4],
            fill: MarkovLSystemColors::draw2d(colors.panel_bg),
            stroke: MarkovLSystemColors::draw2d(colors.control_border),
            stroke_width: 0.7,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                remove_rect.origin.x + 8.0,
                remove_rect.origin.y + (remove_rect.size.y * 0.5 - 6.0).max(1.0),
                28.0,
                13.0,
            ),
            COPY_LSYSTEM_REMOVE_RULE,
            9.0,
            MarkovLSystemColors::draw2d(colors.text_secondary),
        ));
    }

    push_contour_preview(state, layout.contour_rect, colors, cmds);

    let count = cmds.len().saturating_sub(start_len);
    debug_assert!(count <= LSYSTEM_EDITOR_MAX_PRIMITIVES);
    count
}

fn push_contour_preview(
    state: &MarkovLSystemProps,
    rect: Rect,
    colors: &MarkovLSystemColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: MarkovLSystemColors::draw2d(colors.lcd_bg),
        stroke: MarkovLSystemColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 8.0, rect.origin.y + 6.0, 180.0, 15.0),
        COPY_LSYSTEM_CONTOUR_TITLE,
        10.0,
        MarkovLSystemColors::draw2d(colors.text_primary),
    ));

    let total_steps = state.expanded_contour.len().max(1);
    let cursor_display = state.lsystem_cursor_index.min(total_steps - 1) + 1;
    let cursor_badge = format!("{COPY_LSYSTEM_CURSOR_LABEL} {cursor_display}/{total_steps}");
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.size.x - 124.0,
            rect.origin.y + 6.0,
            116.0,
            15.0,
        ),
        &cursor_badge,
        9.5,
        MarkovLSystemColors::draw2d(colors.lcd_digits),
    ));

    let plot_x = rect.origin.x + 8.0;
    let plot_y = rect.origin.y + 26.0;
    let plot_w = (rect.size.x - 16.0).max(120.0);
    let plot_h = (rect.size.y - 34.0).max(32.0);

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(plot_x, plot_y + plot_h * 0.5),
        end: Vec2::new(plot_x + plot_w, plot_y + plot_h * 0.5),
        color: MarkovLSystemColors::draw2d(colors.divider),
        width: 0.8,
        opacity: 0.7,
    });

    let max_bars = state.expanded_contour.len().min(32);
    if max_bars > 0 {
        let step_w = plot_w / max_bars as f32;
        let bar_w = (step_w - 2.0).max(2.0);
        let active_idx = state.lsystem_cursor_index % max_bars;

        for (idx, step) in state
            .expanded_contour
            .iter()
            .copied()
            .enumerate()
            .take(max_bars)
        {
            let norm_pitch = ((step.pitch.clamp(36, 96) - 36) as f32 / 60.0).clamp(0.08, 1.0);
            let bar_h = (plot_h * norm_pitch).max(4.0);
            let bx = plot_x + idx as f32 * step_w + 1.0;
            let by = plot_y + plot_h - bar_h;
            let is_cursor = idx == active_idx;
            let bar_fill = if step.is_rest {
                colors.meter_off
            } else if is_cursor {
                colors.contour_cursor
            } else if step.accent {
                colors.accent_primary
            } else {
                colors.contour_bar
            };

            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(bx, by, bar_w, bar_h),
                radii: [2.0; 4],
                fill: MarkovLSystemColors::draw2d(bar_fill),
                stroke: MarkovLSystemColors::draw2d(if is_cursor {
                    colors.border_strong
                } else {
                    bar_fill
                }),
                stroke_width: if is_cursor { 1.0 } else { 0.0 },
                opacity: 1.0,
            });
        }

        let cursor_x = plot_x + active_idx as f32 * step_w + step_w * 0.5;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(cursor_x, plot_y),
            end: Vec2::new(cursor_x, plot_y + plot_h),
            color: MarkovLSystemColors::draw2d(colors.contour_cursor),
            width: 1.5,
            opacity: 0.95,
        });
    }
}

fn push_small_button(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    active: bool,
    colors: &MarkovLSystemColors,
) {
    let fill = if active {
        colors.selection_fill
    } else {
        colors.card_bg
    };
    let stroke = if active {
        colors.selection_border
    } else {
        colors.control_border
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [4.0; 4],
        fill: MarkovLSystemColors::draw2d(fill),
        stroke: MarkovLSystemColors::draw2d(stroke),
        stroke_width: if active { 1.2 } else { 0.8 },
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 6.0,
            rect.origin.y + 4.0,
            (rect.size.x - 10.0).max(12.0),
            14.0,
        ),
        label,
        9.5,
        MarkovLSystemColors::draw2d(colors.readable_text_on(fill)),
    ));
}
