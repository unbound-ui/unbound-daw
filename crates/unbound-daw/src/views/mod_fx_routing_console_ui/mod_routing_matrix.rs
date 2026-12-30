use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::mod_fx_routing_console_ui::color_section::push_param_bar;
use crate::views::mod_fx_routing_console_ui::copy::{
    COPY_FLOW_DELAY_CORE, COPY_FLOW_INPUT, COPY_FLOW_OUTPUT, COPY_INS_IN_FEEDBACK,
    COPY_INS_POST_DELAY, COPY_INS_PRE_DELAY, COPY_PARAM_MOD_DEPTH, COPY_PARAM_MOD_FEEDBACK,
    COPY_SECTION_MOD_MATRIX, COPY_STAGE_OFF, COPY_STAGE_ON, COPY_STAGE_ONE, COPY_STAGE_TWO,
    COPY_SYNC_FREE, COPY_SYNC_TEMPO, COPY_THRU_ZERO_OFF, COPY_THRU_ZERO_ON, format_percent_zh,
    format_phaser_stages_zh, format_stage_telemetry_zh, mod_insertion_zh, mod_kind_zh,
};
use crate::views::mod_fx_routing_console_ui::state::{
    ConsoleModInsertion, ConsoleModKind, MODFX_CONSOLE_MOD_STAGES, ModConsoleIntent,
    ModFxConsoleLayout, ModFxRoutingConsoleState, ModStageCardLayout, normalized_x_in_rect,
    rect_contains,
};
use crate::views::mod_fx_routing_console_ui::theme_bridge::ModFxThemeColors;

pub fn push_mod_routing_matrix(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ModFxRoutingConsoleState,
    layout: &ModFxConsoleLayout,
    colors: &ModFxThemeColors,
) {
    let panel = layout.mod_matrix_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: ModFxThemeColors::draw2d(colors.panel_bg),
        stroke: ModFxThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 12.0, panel.origin.y + 8.0, 240.0, 18.0),
        COPY_SECTION_MOD_MATRIX,
        12.5,
        ModFxThemeColors::draw2d(colors.text_primary),
    ));

    push_signal_flow_diagram(cmds, state, layout.flow_diagram_rect, colors);

    for stage_idx in 0..MODFX_CONSOLE_MOD_STAGES {
        push_stage_card(
            cmds,
            stage_idx,
            &state.mod_stages[stage_idx],
            &layout.stage_cards[stage_idx],
            colors,
        );
    }
}

fn push_signal_flow_diagram(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ModFxRoutingConsoleState,
    rect: Rect,
    colors: &ModFxThemeColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: ModFxThemeColors::draw2d(colors.canvas_bg),
        stroke: ModFxThemeColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let pad_x = 12.0_f32;
    let usable_w = (rect.size.x - pad_x * 2.0).max(200.0);
    let top_y = rect.origin.y + 8.0;
    let node_h = 24.0_f32;
    let gap = 14.0_f32;
    let small_w = (usable_w * 0.11).clamp(44.0, 66.0);
    let core_w = (usable_w * 0.24).clamp(96.0, 140.0);
    let slot_w = ((usable_w - small_w * 2.0 - core_w - gap * 4.0) * 0.5).max(58.0);

    let in_rect = Rect::new(rect.origin.x + pad_x, top_y, small_w, node_h);
    let pre_rect = Rect::new(in_rect.origin.x + small_w + gap, top_y, slot_w, node_h);
    let core_rect = Rect::new(pre_rect.origin.x + slot_w + gap, top_y, core_w, node_h);
    let post_rect = Rect::new(core_rect.origin.x + core_w + gap, top_y, slot_w, node_h);
    let out_rect = Rect::new(post_rect.origin.x + slot_w + gap, top_y, small_w, node_h);

    let fb_y = (top_y + node_h + 8.0).min(rect.origin.y + rect.size.y - node_h - 4.0);
    let fb_rect = Rect::new(core_rect.origin.x, fb_y, core_w, node_h);

    let line_y = top_y + node_h * 0.5;
    let links = [
        (
            Vec2::new(in_rect.origin.x + in_rect.size.x, line_y),
            Vec2::new(pre_rect.origin.x, line_y),
        ),
        (
            Vec2::new(pre_rect.origin.x + pre_rect.size.x, line_y),
            Vec2::new(core_rect.origin.x, line_y),
        ),
        (
            Vec2::new(core_rect.origin.x + core_rect.size.x, line_y),
            Vec2::new(post_rect.origin.x, line_y),
        ),
        (
            Vec2::new(post_rect.origin.x + post_rect.size.x, line_y),
            Vec2::new(out_rect.origin.x, line_y),
        ),
    ];
    for (start, end) in links {
        cmds.push(Draw2dCommand::Line {
            start,
            end,
            color: ModFxThemeColors::draw2d(colors.accent_primary),
            width: 1.8,
            opacity: 0.9,
        });
    }

    let fb_cx = core_rect.origin.x + core_rect.size.x * 0.5;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(fb_cx - 18.0, core_rect.origin.y + node_h),
        end: Vec2::new(fb_cx - 18.0, fb_rect.origin.y),
        color: ModFxThemeColors::draw2d(colors.status_warning),
        width: 1.4,
        opacity: 0.85,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(fb_cx + 18.0, fb_rect.origin.y),
        end: Vec2::new(fb_cx + 18.0, core_rect.origin.y + node_h),
        color: ModFxThemeColors::draw2d(colors.status_warning),
        width: 1.4,
        opacity: 0.85,
    });

    push_flow_node(
        cmds,
        in_rect,
        COPY_FLOW_INPUT,
        false,
        colors.card_bg,
        colors,
    );
    push_flow_node(
        cmds,
        core_rect,
        COPY_FLOW_DELAY_CORE,
        true,
        colors.lcd_bg,
        colors,
    );
    push_flow_node(
        cmds,
        out_rect,
        COPY_FLOW_OUTPUT,
        false,
        colors.card_bg,
        colors,
    );

    let insertion_nodes = [
        (ConsoleModInsertion::PreDelay, pre_rect, COPY_INS_PRE_DELAY),
        (
            ConsoleModInsertion::InFeedback,
            fb_rect,
            COPY_INS_IN_FEEDBACK,
        ),
        (
            ConsoleModInsertion::PostDelay,
            post_rect,
            COPY_INS_POST_DELAY,
        ),
    ];
    for (ins, node_rect, label) in insertion_nodes {
        let active_stage = state
            .mod_stages
            .iter()
            .enumerate()
            .find(|(_, s)| s.enabled && s.kind != ConsoleModKind::Bypass && s.insertion == ins)
            .map(|(i, _)| i);
        let (is_active, fill) = match active_stage {
            Some(idx) => (true, colors.stage_accents[idx]),
            None => (false, colors.card_bg),
        };
        push_flow_node(cmds, node_rect, label, is_active, fill, colors);

        let mut dot_offset = 0.0_f32;
        for (stage_idx, stage) in state.mod_stages.iter().enumerate() {
            if stage.enabled && stage.kind != ConsoleModKind::Bypass && stage.insertion == ins {
                cmds.push(Draw2dCommand::Circle {
                    center: Vec2::new(
                        node_rect.origin.x + node_rect.size.x - 9.0 - dot_offset,
                        node_rect.origin.y + 7.0,
                    ),
                    radius: 3.5,
                    fill: ModFxThemeColors::draw2d(colors.best_readable_text_on(fill)),
                    stroke: ModFxThemeColors::draw2d(colors.stage_accents[stage_idx]),
                    stroke_width: 1.0,
                    opacity: 1.0,
                });
                dot_offset += 10.0;
            }
        }
    }
}

fn push_flow_node(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    highlighted: bool,
    fill: crate::views::studio_theme::palette::Rgba8,
    colors: &ModFxThemeColors,
) {
    let text_color = if highlighted {
        colors.best_readable_text_on(fill)
    } else {
        colors.text_primary
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill: ModFxThemeColors::draw2d(fill),
        stroke: ModFxThemeColors::draw2d(if highlighted {
            colors.focus_ring
        } else {
            colors.control_border
        }),
        stroke_width: if highlighted { 1.3 } else { 0.9 },
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 6.0,
            rect.origin.y + 4.0,
            (rect.size.x - 12.0).max(16.0),
            16.0,
        ),
        label,
        10.0,
        ModFxThemeColors::draw2d(text_color),
    ));
}

fn push_stage_card(
    cmds: &mut Vec<Draw2dCommand>,
    stage_idx: usize,
    stage: &crate::views::mod_fx_routing_console_ui::state::ConsoleModStageState,
    card: &ModStageCardLayout,
    colors: &ModFxThemeColors,
) {
    let accent = colors.stage_accents[stage_idx % colors.stage_accents.len()];
    cmds.push(Draw2dCommand::RoundedRect {
        rect: card.card_rect,
        radii: [6.0; 4],
        fill: ModFxThemeColors::draw2d(colors.card_bg),
        stroke: ModFxThemeColors::draw2d(if stage.enabled {
            accent
        } else {
            colors.border_subtle
        }),
        stroke_width: if stage.enabled { 1.3 } else { 0.9 },
        opacity: 1.0,
    });

    let stage_title = if stage_idx == 0 {
        COPY_STAGE_ONE
    } else {
        COPY_STAGE_TWO
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(
            card.card_rect.origin.x + 10.0,
            card.card_rect.origin.y + 10.0,
            96.0,
            18.0,
        ),
        stage_title,
        11.5,
        ModFxThemeColors::draw2d(colors.text_primary),
    ));

    push_toggle_pill(
        cmds,
        card.enable_btn,
        if stage.enabled {
            COPY_STAGE_ON
        } else {
            COPY_STAGE_OFF
        },
        stage.enabled,
        accent,
        colors,
    );
    push_toggle_pill(
        cmds,
        card.sync_btn,
        if stage.tempo_sync {
            COPY_SYNC_TEMPO
        } else {
            COPY_SYNC_FREE
        },
        stage.tempo_sync,
        colors.accent_primary,
        colors,
    );
    push_toggle_pill(
        cmds,
        card.phaser_stages_btn,
        &format_phaser_stages_zh(stage.phaser_stages),
        stage.kind == ConsoleModKind::PhaserAllpass,
        accent,
        colors,
    );
    push_toggle_pill(
        cmds,
        card.thru_zero_btn,
        if stage.thru_zero_flange {
            COPY_THRU_ZERO_ON
        } else {
            COPY_THRU_ZERO_OFF
        },
        stage.thru_zero_flange,
        colors.status_warning,
        colors,
    );

    for (k_idx, kind) in ConsoleModKind::ALL.iter().enumerate() {
        let active = stage.kind == *kind;
        push_toggle_pill(
            cmds,
            card.kind_btns[k_idx],
            mod_kind_zh(*kind),
            active,
            accent,
            colors,
        );
    }

    for (i_idx, ins) in ConsoleModInsertion::ALL.iter().enumerate() {
        let active = stage.insertion == *ins;
        push_toggle_pill(
            cmds,
            card.insertion_btns[i_idx],
            mod_insertion_zh(*ins),
            active,
            colors.accent_primary,
            colors,
        );
    }

    push_param_bar(
        cmds,
        card.depth_slider,
        COPY_PARAM_MOD_DEPTH,
        &format_percent_zh(stage.depth),
        stage.depth,
        accent,
        colors,
    );
    let fb_norm = ((stage.feedback + 0.95) / 1.90).clamp(0.0, 1.0);
    push_param_bar(
        cmds,
        card.feedback_slider,
        COPY_PARAM_MOD_FEEDBACK,
        &format_percent_zh(stage.feedback),
        fb_norm,
        accent,
        colors,
    );

    cmds.push(Draw2dCommand::text(
        card.telemetry_rect,
        format_stage_telemetry_zh(
            stage.rate_hz,
            stage.stereo_phase_deg,
            stage.dimension_cross_mix,
            stage.mix,
        ),
        9.5,
        ModFxThemeColors::draw2d(colors.text_secondary),
    ));
}

pub fn push_toggle_pill(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    active: bool,
    active_bg: crate::views::studio_theme::palette::Rgba8,
    colors: &ModFxThemeColors,
) {
    let fill = if active { active_bg } else { colors.panel_bg };
    let text_color = if active {
        colors.best_readable_text_on(fill)
    } else {
        colors.text_primary
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [4.0; 4],
        fill: ModFxThemeColors::draw2d(fill),
        stroke: ModFxThemeColors::draw2d(if active {
            colors.focus_ring
        } else {
            colors.control_border
        }),
        stroke_width: if active { 1.2 } else { 0.8 },
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 5.0,
            rect.origin.y + ((rect.size.y - 14.0) * 0.5).max(2.0),
            (rect.size.x - 10.0).max(12.0),
            15.0,
        ),
        label,
        9.5,
        ModFxThemeColors::draw2d(text_color),
    ));
}

#[must_use]
pub fn hit_test_mod_routing_matrix(
    layout: &ModFxConsoleLayout,
    x: f32,
    y: f32,
) -> Option<ModConsoleIntent> {
    for (stage_idx, card) in layout.stage_cards.iter().enumerate() {
        let stage = stage_idx as u8;
        if rect_contains(card.enable_btn, x, y) {
            return Some(ModConsoleIntent::ToggleModStageEnabled(stage));
        }
        if rect_contains(card.sync_btn, x, y) {
            return Some(ModConsoleIntent::ToggleModStageSync(stage));
        }
        if rect_contains(card.phaser_stages_btn, x, y) {
            return Some(ModConsoleIntent::CycleModPhaserStages(stage));
        }
        if rect_contains(card.thru_zero_btn, x, y) {
            return Some(ModConsoleIntent::ToggleModThruZero(stage));
        }
        for (k_idx, kind) in ConsoleModKind::ALL.iter().enumerate() {
            if rect_contains(card.kind_btns[k_idx], x, y) {
                return Some(ModConsoleIntent::SetModStageKind { stage, kind: *kind });
            }
        }
        for (i_idx, ins) in ConsoleModInsertion::ALL.iter().enumerate() {
            if rect_contains(card.insertion_btns[i_idx], x, y) {
                return Some(ModConsoleIntent::SetModStageInsertion {
                    stage,
                    insertion: *ins,
                });
            }
        }
        if rect_contains(card.depth_slider, x, y) {
            let depth = normalized_x_in_rect(card.depth_slider, x);
            return Some(ModConsoleIntent::SetModStageDepth { stage, depth });
        }
        if rect_contains(card.feedback_slider, x, y) {
            let t = normalized_x_in_rect(card.feedback_slider, x);
            let feedback = -0.95 + t * 1.90;
            return Some(ModConsoleIntent::SetModStageFeedback { stage, feedback });
        }
    }
    None
}
