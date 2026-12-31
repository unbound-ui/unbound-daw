use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::ctrl_mapping_hud_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_BANK_NEXT_BTN, COPY_BANK_PREV_BTN,
    COPY_CHANNEL_PANEL_TITLE, COPY_COL_ADDRESS, COPY_COL_CHANNEL, COPY_COL_CURVE,
    COPY_COL_FEEDBACK, COPY_COL_SOURCE, COPY_COL_TAKEOVER, COPY_COL_TARGET, COPY_COL_VALUE,
    COPY_HUD_SUBTITLE, COPY_HUD_TITLE, COPY_LEARN_CANCEL_BTN, COPY_LEARN_CONFIRM_BTN,
    COPY_LEARN_START_BTN, COPY_MACRO_INVERT_BTN, COPY_MACRO_PANEL_TITLE, COPY_MODE_TOOLBAR_TITLE,
    format_bank_label_zh, format_conflict_footer_zh, format_macro_range_zh,
    format_telemetry_dropped_zh, format_telemetry_echo_zh, format_telemetry_lsb_zh,
    format_telemetry_rate_zh, format_telemetry_touch_return_zh, format_value_percent_zh,
};
use crate::views::ctrl_mapping_hud_ui::state::{
    AutomationMode, CTRL_MAPPING_BANK_SIZE, CTRL_MAPPING_HUD_MAX_PRIMITIVES, CtrlMappingHudAction,
    CtrlMappingHudLayout, CtrlMappingHudRenderStats, CtrlMappingHudState, FeedbackStatus,
    LearnPhase, PointerPhase, evaluate_macro_range,
};
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

const fn canvas_key(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

pub const KEY_CTRL_MAPPING_HUD_ROOT: u64 = canvas_key("daw_ctrl_mapping_hud_root");
pub const KEY_CTRL_MAPPING_HUD_CANVAS: u64 = canvas_key("daw_ctrl_mapping_hud_canvas");

const fn none_color() -> Draw2dColor {
    Draw2dColor::Token(Token::NONE)
}

const fn token_color(color: Rgba8) -> Draw2dColor {
    color.to_draw2d()
}

#[must_use]
pub fn build_ctrl_mapping_hud_commands_with_stats(
    state: &CtrlMappingHudState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> (Vec<Draw2dCommand>, CtrlMappingHudRenderStats) {
    let layout = CtrlMappingHudLayout::compute(viewport_size);
    let tokens = StudioThemeTokens::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(384);

    let header_start = cmds.len();
    push_header(&mut cmds, state, &layout, tokens);
    let header_primitives = cmds.len().saturating_sub(header_start);

    let mode_start = cmds.len();
    push_mode_bar(&mut cmds, state, &layout, tokens);
    let mode_bar_primitives = cmds.len().saturating_sub(mode_start);

    let telemetry_start = cmds.len();
    push_telemetry_strip(&mut cmds, state, &layout, tokens);
    let telemetry_primitives = cmds.len().saturating_sub(telemetry_start);

    let channel_start = cmds.len();
    push_channel_table(&mut cmds, state, &layout, tokens);
    let channel_table_primitives = cmds.len().saturating_sub(channel_start);

    let macro_start = cmds.len();
    push_macro_panel(&mut cmds, state, &layout, tokens);
    let macro_panel_primitives = cmds.len().saturating_sub(macro_start);

    let footer_start = cmds.len();
    push_footer(&mut cmds, state, &layout, tokens);
    let footer_primitives = cmds.len().saturating_sub(footer_start);

    cmds.truncate(CTRL_MAPPING_HUD_MAX_PRIMITIVES);
    let total_primitives = cmds.len();

    (
        cmds,
        CtrlMappingHudRenderStats {
            header_primitives,
            mode_bar_primitives,
            telemetry_primitives,
            channel_table_primitives,
            macro_panel_primitives,
            footer_primitives,
            total_primitives,
        },
    )
}

#[must_use]
pub fn build_ctrl_mapping_hud_commands(
    state: &CtrlMappingHudState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    build_ctrl_mapping_hud_commands_with_stats(state, viewport_size, theme_id).0
}

pub fn build_ctrl_mapping_hud_view(
    state: &CtrlMappingHudState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> usize {
    let layout = CtrlMappingHudLayout::compute(viewport_size);
    let tokens = StudioThemeTokens::for_theme(state.theme_id);
    let (cmds, stats) =
        build_ctrl_mapping_hud_commands_with_stats(state, viewport_size, state.theme_id);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_rect.size.x))
        .height(Dim::px(layout.root_rect.size.y))
        .fill_rgba(tokens.surface.canvas.to_rgba_array());

    view.container(KEY_CTRL_MAPPING_HUD_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_CTRL_MAPPING_HUD_CANVAS,
            Some(Vec2::new(layout.root_rect.size.x, layout.root_rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_CTRL_MAPPING_HUD_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_CTRL_MAPPING_HUD_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats.total_primitives
}

#[must_use]
pub fn handle_pointer_event(
    viewport_size: Vec2,
    pointer_pos: Vec2,
    phase: PointerPhase,
    bank_offset: usize,
) -> Option<CtrlMappingHudAction> {
    if phase != PointerPhase::Down {
        return None;
    }
    let layout = CtrlMappingHudLayout::compute(viewport_size);
    let px = pointer_pos.x;
    let py = pointer_pos.y;

    if rect_contains(layout.learn_toggle_btn_rect, px, py) {
        return Some(CtrlMappingHudAction::ToggleLearn);
    }
    if rect_contains(layout.learn_confirm_btn_rect, px, py) {
        return Some(CtrlMappingHudAction::ConfirmLearn);
    }
    if rect_contains(layout.learn_cancel_btn_rect, px, py) {
        return Some(CtrlMappingHudAction::CancelLearn);
    }
    if rect_contains(layout.bank_prev_rect, px, py) {
        return Some(CtrlMappingHudAction::BankPrev);
    }
    if rect_contains(layout.bank_next_rect, px, py) {
        return Some(CtrlMappingHudAction::BankNext);
    }
    if rect_contains(layout.macro_invert_btn_rect, px, py) {
        return Some(CtrlMappingHudAction::InvertMacroRange(0));
    }

    for (idx, rect) in layout.mode_btn_rects.iter().enumerate() {
        if rect_contains(*rect, px, py) {
            return Some(CtrlMappingHudAction::SetAutomationMode(
                AutomationMode::ALL[idx],
            ));
        }
    }

    for (idx, rect) in layout.channel_row_rects.iter().enumerate() {
        if rect_contains(*rect, px, py) {
            return Some(CtrlMappingHudAction::SelectChannel(
                bank_offset.saturating_add(idx),
            ));
        }
    }

    for (idx, rect) in layout.macro_slot_rects.iter().enumerate() {
        if rect_contains(*rect, px, py) {
            return Some(CtrlMappingHudAction::SelectMacroSlot(idx));
        }
    }

    None
}

fn push_header(
    cmds: &mut Vec<Draw2dCommand>,
    state: &CtrlMappingHudState,
    layout: &CtrlMappingHudLayout,
    tokens: &StudioThemeTokens,
) {
    cmds.push(Draw2dCommand::Rect {
        rect: layout.root_rect,
        fill: token_color(tokens.surface.canvas),
        stroke: none_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let h = layout.header_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: h,
        radii: [8.0; 4],
        fill: token_color(tokens.surface.panel),
        stroke: token_color(tokens.border.strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(h.origin.x + 12.0, h.origin.y + 7.0, 260.0, 18.0),
        COPY_HUD_TITLE,
        14.0,
        token_color(tokens.text.primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(h.origin.x + 12.0, h.origin.y + 26.0, 320.0, 14.0),
        COPY_HUD_SUBTITLE,
        10.0,
        token_color(tokens.text.secondary),
    ));

    let (badge_fill, badge_stroke) = match state.learn_phase {
        LearnPhase::Idle => (tokens.surface.card, tokens.border.subtle),
        LearnPhase::Listening => (tokens.accent.soft, tokens.accent.primary),
        LearnPhase::Captured => (tokens.status.success_soft, tokens.status.success),
        LearnPhase::Conflict => (tokens.status.error_soft, tokens.status.error),
    };
    let badge_rect = Rect::new(
        layout.learn_toggle_btn_rect.origin.x - 108.0,
        h.origin.y + 11.0,
        98.0,
        26.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: badge_rect,
        radii: [13.0; 4],
        fill: token_color(badge_fill),
        stroke: token_color(badge_stroke),
        stroke_width: 1.2,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(badge_rect.origin.x + 13.0, badge_rect.origin.y + 13.0),
        radius: 4.0,
        fill: token_color(badge_stroke),
        stroke: none_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            badge_rect.origin.x + 22.0,
            badge_rect.origin.y + 6.0,
            72.0,
            14.0,
        ),
        state.learn_phase.label_zh(),
        10.0,
        token_color(tokens.text.primary),
    ));

    let toggle_active = state.learn_phase == LearnPhase::Listening;
    push_button(
        cmds,
        layout.learn_toggle_btn_rect,
        COPY_LEARN_START_BTN,
        if toggle_active {
            tokens.accent.primary
        } else {
            tokens.surface.card
        },
        if toggle_active {
            tokens.accent.primary
        } else {
            tokens.border.control_border
        },
        if toggle_active {
            tokens.text.on_accent
        } else {
            tokens.text.primary
        },
    );

    let confirm_enabled = matches!(
        state.learn_phase,
        LearnPhase::Captured | LearnPhase::Conflict
    );
    push_button(
        cmds,
        layout.learn_confirm_btn_rect,
        COPY_LEARN_CONFIRM_BTN,
        if confirm_enabled {
            tokens.status.success_soft
        } else {
            tokens.surface.card
        },
        if confirm_enabled {
            tokens.status.success
        } else {
            tokens.border.subtle
        },
        if confirm_enabled {
            tokens.text.primary
        } else {
            tokens.text.disabled
        },
    );

    push_button(
        cmds,
        layout.learn_cancel_btn_rect,
        COPY_LEARN_CANCEL_BTN,
        tokens.surface.card,
        tokens.border.control_border,
        tokens.text.secondary,
    );
}

fn push_mode_bar(
    cmds: &mut Vec<Draw2dCommand>,
    state: &CtrlMappingHudState,
    layout: &CtrlMappingHudLayout,
    tokens: &StudioThemeTokens,
) {
    let m = layout.mode_bar_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: m,
        radii: [6.0; 4],
        fill: token_color(tokens.surface.panel),
        stroke: token_color(tokens.border.subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(m.origin.x + 12.0, m.origin.y + 11.0, 80.0, 15.0),
        COPY_MODE_TOOLBAR_TITLE,
        11.0,
        token_color(tokens.text.primary),
    ));

    for (idx, mode) in AutomationMode::ALL.iter().enumerate() {
        let active = state.automation_mode == *mode;
        let (fill, stroke, text_col) = if active {
            match mode {
                AutomationMode::Write => (
                    tokens.status.error,
                    tokens.status.error,
                    tokens.text.on_accent,
                ),
                AutomationMode::Touch | AutomationMode::Latch => (
                    tokens.status.warning,
                    tokens.status.warning,
                    tokens.text.on_accent,
                ),
                AutomationMode::Read | AutomationMode::Trim => (
                    tokens.accent.primary,
                    tokens.accent.primary,
                    tokens.text.on_accent,
                ),
            }
        } else {
            (
                tokens.surface.card,
                tokens.border.control_border,
                tokens.text.primary,
            )
        };
        push_button(
            cmds,
            layout.mode_btn_rects[idx],
            mode.label_zh(),
            fill,
            stroke,
            text_col,
        );
    }

    let bank_text = format_bank_label_zh(
        state.bank_offset,
        CTRL_MAPPING_BANK_SIZE,
        state.channels.len(),
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.bank_prev_rect.origin.x - 134.0,
            m.origin.y + 11.0,
            126.0,
            15.0,
        ),
        bank_text,
        10.0,
        token_color(tokens.text.secondary),
    ));

    push_button(
        cmds,
        layout.bank_prev_rect,
        COPY_BANK_PREV_BTN,
        tokens.surface.card,
        tokens.border.control_border,
        if state.bank_offset > 0 {
            tokens.text.primary
        } else {
            tokens.text.disabled
        },
    );
    let has_next = state.bank_offset.saturating_add(CTRL_MAPPING_BANK_SIZE) < state.channels.len();
    push_button(
        cmds,
        layout.bank_next_rect,
        COPY_BANK_NEXT_BTN,
        tokens.surface.card,
        tokens.border.control_border,
        if has_next {
            tokens.text.primary
        } else {
            tokens.text.disabled
        },
    );
}

fn push_telemetry_strip(
    cmds: &mut Vec<Draw2dCommand>,
    state: &CtrlMappingHudState,
    layout: &CtrlMappingHudLayout,
    tokens: &StudioThemeTokens,
) {
    let t = layout.telemetry_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: t,
        radii: [6.0; 4],
        fill: token_color(tokens.lcd.background),
        stroke: token_color(tokens.lcd.border),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let items = [
        format_telemetry_echo_zh(state.telemetry.echo_suppression_ms),
        format_telemetry_touch_return_zh(state.telemetry.touch_return_ms),
        format_telemetry_rate_zh(
            state.telemetry.fader_feedback_hz,
            state.telemetry.scribble_refresh_hz,
        ),
        format_telemetry_lsb_zh(state.telemetry.mcu_roundtrip_lsb_err),
        format_telemetry_dropped_zh(state.telemetry.dropped_auto_events),
    ];
    let seg_w = (t.size.x - 20.0) / (items.len() as f32);
    for (idx, text) in items.iter().enumerate() {
        let color = if idx == 4 && state.telemetry.dropped_auto_events > 0 {
            tokens.status.error
        } else {
            tokens.lcd.primary_digits
        };
        cmds.push(Draw2dCommand::text(
            Rect::new(
                t.origin.x + 10.0 + (idx as f32) * seg_w,
                t.origin.y + 8.0,
                seg_w - 8.0,
                14.0,
            ),
            text.clone(),
            9.5,
            token_color(color),
        ));
    }
}

fn push_channel_table(
    cmds: &mut Vec<Draw2dCommand>,
    state: &CtrlMappingHudState,
    layout: &CtrlMappingHudLayout,
    tokens: &StudioThemeTokens,
) {
    let p = layout.channel_panel_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: p,
        radii: [8.0; 4],
        fill: token_color(tokens.surface.panel),
        stroke: token_color(tokens.border.subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(p.origin.x + 12.0, p.origin.y + 8.0, 220.0, 16.0),
        COPY_CHANNEL_PANEL_TITLE,
        12.0,
        token_color(tokens.text.primary),
    ));

    let hdr = layout.channel_header_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: hdr,
        radii: [4.0; 4],
        fill: token_color(tokens.surface.card),
        stroke: token_color(tokens.border.subtle),
        stroke_width: 0.8,
        opacity: 1.0,
    });

    let cols = compute_channel_columns(hdr);
    let titles = [
        COPY_COL_CHANNEL,
        COPY_COL_SOURCE,
        COPY_COL_ADDRESS,
        COPY_COL_TARGET,
        COPY_COL_CURVE,
        COPY_COL_TAKEOVER,
        COPY_COL_VALUE,
        COPY_COL_FEEDBACK,
    ];
    for (idx, title) in titles.iter().enumerate() {
        let (cx, cw) = cols[idx];
        cmds.push(Draw2dCommand::text(
            Rect::new(cx, hdr.origin.y + 5.0, cw, 14.0),
            *title,
            9.5,
            token_color(tokens.text.secondary),
        ));
    }

    let visible = state.visible_channels();
    for (row_idx, entry) in visible.iter().enumerate() {
        let Some(row_rect) = layout.channel_row_rects.get(row_idx) else {
            break;
        };
        let selected = entry.channel_index == state.selected_channel;
        let fill = if entry.has_conflict {
            tokens.status.error_soft
        } else if selected {
            tokens.accent.selection_fill
        } else {
            tokens.surface.card
        };
        let stroke = if entry.has_conflict {
            tokens.status.error
        } else if selected {
            tokens.accent.selection_border
        } else {
            tokens.border.subtle
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect: *row_rect,
            radii: [4.0; 4],
            fill: token_color(fill),
            stroke: token_color(stroke),
            stroke_width: if selected || entry.has_conflict {
                1.3
            } else {
                0.7
            },
            opacity: 1.0,
        });

        let swatch = tokens.track_swatch(entry.channel_index);
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(
                row_rect.origin.x + 2.0,
                row_rect.origin.y + 3.0,
                3.0,
                (row_rect.size.y - 6.0).max(4.0),
            ),
            fill: swatch.accent_bar_draw2d(),
            stroke: none_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let ty = row_rect.origin.y + (row_rect.size.y - 13.0) * 0.5;
        let ch_text = format!("{:02}", entry.channel_index + 1);
        let fb_color = match entry.feedback_status {
            FeedbackStatus::Synced => tokens.status.success,
            FeedbackStatus::TouchSuppressed => tokens.status.warning,
            FeedbackStatus::EchoSuppressed => tokens.accent.primary,
            FeedbackStatus::Disconnected => tokens.status.error,
        };

        let values = [
            ch_text,
            entry.source_kind.label_zh().to_string(),
            entry.address.clone(),
            entry.target_param.clone(),
            entry.curve.label_zh().to_string(),
            entry.takeover.label_zh().to_string(),
            format_value_percent_zh(entry.value_norm),
            entry.feedback_status.label_zh().to_string(),
        ];

        for (col_idx, text) in values.iter().enumerate() {
            let (cx, cw) = cols[col_idx];
            let text_col = if col_idx == 7 {
                fb_color
            } else if col_idx == 3 || selected {
                tokens.text.primary
            } else {
                tokens.text.secondary
            };
            cmds.push(Draw2dCommand::text(
                Rect::new(cx, ty, cw, 13.0),
                text.clone(),
                9.5,
                token_color(text_col),
            ));
        }

        let (vx, vw) = cols[6];
        let bar_y = row_rect.origin.y + row_rect.size.y - 4.0;
        let bar_w = (vw - 8.0).max(16.0);
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(vx, bar_y, bar_w, 2.5),
            fill: token_color(tokens.acoustic_meter.track_bg),
            stroke: none_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        let filled = (bar_w * entry.value_norm.clamp(0.0, 1.0)).max(2.0);
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(vx, bar_y, filled, 2.5),
            fill: token_color(if entry.is_touched {
                tokens.status.warning
            } else {
                tokens.accent.primary
            }),
            stroke: none_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }
}

fn push_macro_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &CtrlMappingHudState,
    layout: &CtrlMappingHudLayout,
    tokens: &StudioThemeTokens,
) {
    let p = layout.macro_panel_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: p,
        radii: [8.0; 4],
        fill: token_color(tokens.surface.panel),
        stroke: token_color(tokens.border.subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(p.origin.x + 12.0, p.origin.y + 8.0, 220.0, 16.0),
        COPY_MACRO_PANEL_TITLE,
        12.0,
        token_color(tokens.text.primary),
    ));

    push_button(
        cmds,
        layout.macro_invert_btn_rect,
        COPY_MACRO_INVERT_BTN,
        tokens.surface.card,
        tokens.border.control_border,
        tokens.text.primary,
    );

    for (idx, slot) in state.macros.iter().enumerate() {
        let rect = layout.macro_slot_rects[idx];
        let selected = idx == state.selected_macro;
        let reversed = slot.range_start > slot.range_end;
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [5.0; 4],
            fill: token_color(if selected {
                tokens.accent.selection_fill
            } else {
                tokens.surface.card
            }),
            stroke: token_color(if selected {
                tokens.accent.selection_border
            } else {
                tokens.border.subtle
            }),
            stroke_width: if selected { 1.3 } else { 0.8 },
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 6.0,
                rect.origin.y + 5.0,
                rect.size.x - 12.0,
                13.0,
            ),
            slot.label.clone(),
            9.0,
            token_color(tokens.text.primary),
        ));

        let track_x = rect.origin.x + 6.0;
        let track_y = rect.origin.y + 24.0;
        let track_w = (rect.size.x - 12.0).max(20.0);
        let track_h = 8.0_f32;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(track_x, track_y, track_w, track_h),
            radii: [3.0; 4],
            fill: token_color(tokens.acoustic_meter.track_bg),
            stroke: none_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let lo = slot.range_start.min(slot.range_end).clamp(0.0, 1.0);
        let hi = slot.range_start.max(slot.range_end).clamp(0.0, 1.0);
        let range_x = track_x + track_w * lo;
        let range_w = (track_w * (hi - lo)).max(3.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(range_x, track_y + 1.0, range_w, track_h - 2.0),
            radii: [2.0; 4],
            fill: token_color(if reversed {
                tokens.status.warning
            } else {
                tokens.accent.primary
            }),
            stroke: none_color(),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let mapped = evaluate_macro_range(slot);
        let knob_x = track_x + track_w * mapped;
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(knob_x, track_y + track_h * 0.5),
            radius: 4.0,
            fill: token_color(tokens.text.primary),
            stroke: token_color(tokens.surface.canvas),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 6.0,
                rect.origin.y + 39.0,
                rect.size.x - 12.0,
                13.0,
            ),
            format_macro_range_zh(slot.range_start, slot.range_end, slot.binding_count),
            8.5,
            token_color(if reversed {
                tokens.status.warning
            } else {
                tokens.text.secondary
            }),
        ));
    }
}

fn push_footer(
    cmds: &mut Vec<Draw2dCommand>,
    state: &CtrlMappingHudState,
    layout: &CtrlMappingHudLayout,
    tokens: &StudioThemeTokens,
) {
    let f = layout.footer_rect;
    let conflicts = state.conflict_pair_count();
    let has_conflict = conflicts > 0;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: f,
        radii: [6.0; 4],
        fill: token_color(if has_conflict {
            tokens.status.error_soft
        } else {
            tokens.surface.panel
        }),
        stroke: token_color(if has_conflict {
            tokens.status.error
        } else {
            tokens.border.subtle
        }),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(f.origin.x + 12.0, f.origin.y + 8.0, f.size.x - 24.0, 14.0),
        format_conflict_footer_zh(conflicts),
        9.5,
        token_color(if has_conflict {
            tokens.status.error
        } else {
            tokens.text.secondary
        }),
    ));
}

fn push_button(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    fill: Rgba8,
    stroke: Rgba8,
    text_color: Rgba8,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill: token_color(fill),
        stroke: token_color(stroke),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 6.0,
            rect.origin.y + (rect.size.y - 13.0) * 0.5,
            (rect.size.x - 12.0).max(16.0),
            14.0,
        ),
        label,
        9.5,
        token_color(text_color),
    ));
}

#[must_use]
fn compute_channel_columns(hdr: Rect) -> [(f32, f32); 8] {
    let x = hdr.origin.x + 10.0;
    let w = (hdr.size.x - 20.0).max(480.0);
    let w0 = (w * 0.06).floor();
    let w1 = (w * 0.12).floor();
    let w2 = (w * 0.16).floor();
    let w3 = (w * 0.22).floor();
    let w4 = (w * 0.09).floor();
    let w5 = (w * 0.11).floor();
    let w6 = (w * 0.11).floor();
    let w7 = (w - w0 - w1 - w2 - w3 - w4 - w5 - w6).max(52.0);
    [
        (x, w0),
        (x + w0, w1),
        (x + w0 + w1, w2),
        (x + w0 + w1 + w2, w3),
        (x + w0 + w1 + w2 + w3, w4),
        (x + w0 + w1 + w2 + w3 + w4, w5),
        (x + w0 + w1 + w2 + w3 + w4 + w5, w6),
        (x + w0 + w1 + w2 + w3 + w4 + w5 + w6, w7),
    ]
}

#[must_use]
fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}
