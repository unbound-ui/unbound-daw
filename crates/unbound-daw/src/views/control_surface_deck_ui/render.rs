use std::f32::consts::PI;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::control_surface_deck_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_BANK_NEXT, COPY_BANK_PREV, COPY_LED_ARM_SHORT,
    COPY_LED_MUTE_SHORT, COPY_LED_SELECT_SHORT, COPY_LED_SOLO_SHORT, COPY_LINK_ACTIVE,
    COPY_LINK_STANDBY, COPY_MASTER_SHORT_NAME, COPY_MASTER_TITLE, COPY_NUDGE_LEFT,
    COPY_NUDGE_RIGHT, COPY_TAKEOVER_DOWN, COPY_TAKEOVER_UP, COPY_TIMECODE_MODE_BEATS,
    COPY_TIMECODE_MODE_SMPTE, COPY_TOUCH_ACTIVE, COPY_TRANSPORT_FORWARD, COPY_TRANSPORT_LOOP,
    COPY_TRANSPORT_PLAY, COPY_TRANSPORT_RECORD, COPY_TRANSPORT_REWIND, COPY_TRANSPORT_STOP,
    COPY_VIEW_SUBTITLE, COPY_VIEW_TITLE, format_bank_window_zh, format_channel_index_zh,
    format_fader_db_with_unit_zh, format_fader_db_zh, format_lcd_channel_label_zh,
    format_pan_value_zh,
};
use crate::views::control_surface_deck_ui::state::{
    ALL_TRANSPORT_BUTTONS, CONTROL_SURFACE_BANK_SIZE, CONTROL_SURFACE_DECK_MAX_PRIMITIVES,
    ChannelStripState, ControlSurfaceDeckAction, ControlSurfaceDeckLayout,
    ControlSurfaceDeckRenderStats, ControlSurfaceDeckState, LedState, PointerPhase, StripLedKind,
    TakeoverHint, TransportButtonKind, VPOT_LED_COUNT,
};
use crate::views::control_surface_deck_ui::theme_bridge::ControlSurfaceColors;
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::DawThemeId;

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

pub const KEY_CONTROL_SURFACE_DECK_ROOT: u64 = canvas_key("daw_control_surface_deck_root");
pub const KEY_CONTROL_SURFACE_DECK_CANVAS: u64 = canvas_key("daw_control_surface_deck_canvas");

const FADER_DB_TICKS: [f32; 5] = [0.98, 0.75, 0.56, 0.37, 0.18];

#[must_use]
pub fn build_control_surface_deck_commands_with_stats(
    state: &ControlSurfaceDeckState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> (Vec<Draw2dCommand>, ControlSurfaceDeckRenderStats) {
    let layout = ControlSurfaceDeckLayout::compute(viewport_size);
    let colors = ControlSurfaceColors::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(768);

    let chrome_start = cmds.len();
    push_header_and_footer(&mut cmds, state, &layout, &colors);
    let chrome_primitives = cmds.len().saturating_sub(chrome_start);

    let lcd_start = cmds.len();
    push_lcd_strip(&mut cmds, state, &layout, &colors);
    let lcd_primitives = cmds.len().saturating_sub(lcd_start);

    let strips_start = cmds.len();
    push_channel_strips(&mut cmds, state, &layout, &colors);
    let strip_primitives = cmds.len().saturating_sub(strips_start);

    let master_start = cmds.len();
    push_master_strip(&mut cmds, state, &layout, &colors);
    let master_primitives = cmds.len().saturating_sub(master_start);

    let bottom_start = cmds.len();
    push_bottom_controls(&mut cmds, state, &layout, &colors);
    let bottom_bar_primitives = cmds.len().saturating_sub(bottom_start);

    cmds.truncate(CONTROL_SURFACE_DECK_MAX_PRIMITIVES);
    let total_primitives = cmds.len();

    (
        cmds,
        ControlSurfaceDeckRenderStats {
            chrome_primitives,
            lcd_primitives,
            strip_primitives,
            master_primitives,
            bottom_bar_primitives,
            total_primitives,
        },
    )
}

#[must_use]
pub fn build_control_surface_deck_commands(
    state: &ControlSurfaceDeckState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    build_control_surface_deck_commands_with_stats(state, viewport_size, theme_id).0
}

pub fn build_control_surface_deck_view(
    state: &ControlSurfaceDeckState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> usize {
    let layout = ControlSurfaceDeckLayout::compute(viewport_size);
    let colors = ControlSurfaceColors::for_theme(state.theme_id);
    let (cmds, stats) =
        build_control_surface_deck_commands_with_stats(state, viewport_size, state.theme_id);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_rect.size.x))
        .height(Dim::px(layout.root_rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_CONTROL_SURFACE_DECK_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_CONTROL_SURFACE_DECK_CANVAS,
            Some(Vec2::new(layout.root_rect.size.x, layout.root_rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_CONTROL_SURFACE_DECK_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(
            KEY_CONTROL_SURFACE_DECK_CANVAS,
            Role::Group,
            COPY_ACC_CANVAS,
        );
    });

    stats.total_primitives
}

#[must_use]
pub fn handle_pointer_event(
    viewport_size: Vec2,
    point: Vec2,
    phase: PointerPhase,
) -> Option<ControlSurfaceDeckAction> {
    let layout = ControlSurfaceDeckLayout::compute(viewport_size);

    for (col, &fader_rect) in layout.fader_track_rects.iter().enumerate() {
        if rect_contains(fader_rect, point.x, point.y) {
            let norm = y_to_fader_norm(fader_rect, point.y);
            let touched = !matches!(phase, PointerPhase::Up);
            return Some(ControlSurfaceDeckAction::SetChannelFader {
                slot: col,
                norm,
                touched,
            });
        }
    }

    if rect_contains(layout.master_fader_track_rect, point.x, point.y) {
        let norm = y_to_fader_norm(layout.master_fader_track_rect, point.y);
        let touched = !matches!(phase, PointerPhase::Up);
        return Some(ControlSurfaceDeckAction::SetMasterFader { norm, touched });
    }

    if phase != PointerPhase::Down {
        return None;
    }

    for col in 0..CONTROL_SURFACE_BANK_SIZE {
        if rect_contains(layout.vpot_rects[col], point.x, point.y) {
            let center_x = layout.vpot_rects[col].origin.x + layout.vpot_rects[col].size.x * 0.5;
            let delta = if point.x >= center_x { 0.1 } else { -0.1 };
            return Some(ControlSurfaceDeckAction::StepChannelVPot { slot: col, delta });
        }
        if rect_contains(layout.led_mute_rects[col], point.x, point.y) {
            return Some(ControlSurfaceDeckAction::ToggleChannelLed {
                slot: col,
                kind: StripLedKind::Mute,
            });
        }
        if rect_contains(layout.led_solo_rects[col], point.x, point.y) {
            return Some(ControlSurfaceDeckAction::ToggleChannelLed {
                slot: col,
                kind: StripLedKind::Solo,
            });
        }
        if rect_contains(layout.led_arm_rects[col], point.x, point.y) {
            return Some(ControlSurfaceDeckAction::ToggleChannelLed {
                slot: col,
                kind: StripLedKind::RecArm,
            });
        }
        if rect_contains(layout.led_select_rects[col], point.x, point.y) {
            return Some(ControlSurfaceDeckAction::ToggleChannelLed {
                slot: col,
                kind: StripLedKind::Select,
            });
        }
    }

    if rect_contains(layout.bank_prev_rect, point.x, point.y) {
        return Some(ControlSurfaceDeckAction::ShiftBank { delta_tracks: -8 });
    }
    if rect_contains(layout.nudge_left_rect, point.x, point.y) {
        return Some(ControlSurfaceDeckAction::ShiftBank { delta_tracks: -1 });
    }
    if rect_contains(layout.nudge_right_rect, point.x, point.y) {
        return Some(ControlSurfaceDeckAction::ShiftBank { delta_tracks: 1 });
    }
    if rect_contains(layout.bank_next_rect, point.x, point.y) {
        return Some(ControlSurfaceDeckAction::ShiftBank { delta_tracks: 8 });
    }

    for (idx, rect) in layout.transport_rects.iter().enumerate() {
        if rect_contains(*rect, point.x, point.y) {
            return Some(ControlSurfaceDeckAction::PressTransport(
                ALL_TRANSPORT_BUTTONS[idx],
            ));
        }
    }

    if rect_contains(layout.timecode_rect, point.x, point.y) {
        return Some(ControlSurfaceDeckAction::ToggleTimecodeMode);
    }

    None
}

fn push_header_and_footer(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ControlSurfaceDeckState,
    layout: &ControlSurfaceDeckLayout,
    colors: &ControlSurfaceColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.root_rect,
        radii: [0.0; 4],
        fill: ControlSurfaceColors::draw2d(colors.canvas_bg),
        stroke: ControlSurfaceColors::draw2d(colors.canvas_bg),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.header_rect,
        radii: [8.0; 4],
        fill: ControlSurfaceColors::draw2d(colors.panel_bg),
        stroke: ControlSurfaceColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.header_rect.origin.x + 14.0,
            layout.header_rect.origin.y + 8.0,
            240.0,
            18.0,
        ),
        COPY_VIEW_TITLE,
        14.0,
        ControlSurfaceColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.header_rect.origin.x + 14.0,
            layout.header_rect.origin.y + 30.0,
            420.0,
            15.0,
        ),
        COPY_VIEW_SUBTITLE,
        9.5,
        ControlSurfaceColors::draw2d(colors.text_secondary),
    ));

    let badge_rect = Rect::new(
        layout.header_rect.origin.x + 144.0,
        layout.header_rect.origin.y + 8.0,
        112.0,
        20.0,
    );
    let (badge_fill, badge_stroke, badge_text) = if state.connected {
        (
            colors.status_success_soft,
            colors.status_success,
            COPY_LINK_ACTIVE,
        )
    } else {
        (colors.card_bg, colors.border_subtle, COPY_LINK_STANDBY)
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: badge_rect,
        radii: [4.0; 4],
        fill: ControlSurfaceColors::draw2d(badge_fill),
        stroke: ControlSurfaceColors::draw2d(badge_stroke),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            badge_rect.origin.x + 10.0,
            badge_rect.origin.y + 3.0,
            badge_rect.size.x - 20.0,
            14.0,
        ),
        badge_text,
        9.0,
        ControlSurfaceColors::draw2d(colors.text_primary),
    ));

    push_timecode_display(cmds, state, layout.timecode_rect, colors);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.footer_rect,
        radii: [6.0; 4],
        fill: ControlSurfaceColors::draw2d(colors.panel_bg),
        stroke: ControlSurfaceColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.footer_rect.origin.x + 12.0,
            layout.footer_rect.origin.y + 6.0,
            layout.footer_rect.size.x - 24.0,
            16.0,
        ),
        state.status_message.as_str(),
        9.5,
        ControlSurfaceColors::draw2d(colors.text_secondary),
    ));
}

fn push_timecode_display(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ControlSurfaceDeckState,
    rect: Rect,
    colors: &ControlSurfaceColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: ControlSurfaceColors::draw2d(colors.lcd_bg),
        stroke: ControlSurfaceColors::draw2d(colors.border_strong),
        stroke_width: 1.2,
        opacity: 1.0,
    });

    let mode_w = 58.0;
    let mode_rect = Rect::new(
        rect.origin.x + 6.0,
        rect.origin.y + 7.0,
        mode_w,
        rect.size.y - 14.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: mode_rect,
        radii: [4.0; 4],
        fill: ControlSurfaceColors::draw2d(colors.card_bg),
        stroke: ControlSurfaceColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            mode_rect.origin.x + 6.0,
            mode_rect.origin.y + 6.0,
            mode_rect.size.x - 10.0,
            14.0,
        ),
        if state.timecode.smpte_mode {
            COPY_TIMECODE_MODE_SMPTE
        } else {
            COPY_TIMECODE_MODE_BEATS
        },
        8.5,
        ControlSurfaceColors::draw2d(colors.text_secondary),
    ));

    let digits_x = mode_rect.origin.x + mode_rect.size.x + 8.0;
    let digits_avail_w = (rect.origin.x + rect.size.x - 8.0 - digits_x).max(160.0);
    let sep_extra = 6.0;
    let cell_gap = 3.0;
    let cell_w = ((digits_avail_w - cell_gap * 9.0 - sep_extra * 3.0) / 10.0).max(14.0);
    let cell_h = rect.size.y - 10.0;
    let cell_y = rect.origin.y + 5.0;

    let mut cur_x = digits_x;
    for (idx, &digit) in state.timecode.digits.iter().enumerate() {
        let cell = Rect::new(cur_x, cell_y, cell_w, cell_h);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: cell,
            radii: [3.0; 4],
            fill: ControlSurfaceColors::draw2d(colors.lcd_cell_bg),
            stroke: ControlSurfaceColors::draw2d(colors.border_subtle),
            stroke_width: 0.8,
            opacity: 1.0,
        });
        let clamped_digit = digit % 10;
        cmds.push(Draw2dCommand::text(
            Rect::new(
                cell.origin.x + (cell.size.x - 9.0) * 0.5,
                cell.origin.y + (cell.size.y - 16.0) * 0.5,
                12.0,
                16.0,
            ),
            format!("{clamped_digit}"),
            13.0,
            ControlSurfaceColors::draw2d(if state.transport.recording {
                colors.status_error
            } else {
                colors.lcd_text_value
            }),
        ));

        cur_x += cell_w + cell_gap;
        if idx == 2 || idx == 4 || idx == 6 {
            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(cur_x + 1.5, cell_y + cell_h * 0.36),
                radius: 1.4,
                fill: ControlSurfaceColors::draw2d(colors.accent_primary),
                stroke: ControlSurfaceColors::draw2d(colors.accent_primary),
                stroke_width: 0.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(cur_x + 1.5, cell_y + cell_h * 0.66),
                radius: 1.4,
                fill: ControlSurfaceColors::draw2d(colors.accent_primary),
                stroke: ControlSurfaceColors::draw2d(colors.accent_primary),
                stroke_width: 0.0,
                opacity: 1.0,
            });
            cur_x += sep_extra;
        }
    }
}

fn push_lcd_strip(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ControlSurfaceDeckState,
    layout: &ControlSurfaceDeckLayout,
    colors: &ControlSurfaceColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.lcd_bar_rect,
        radii: [8.0; 4],
        fill: ControlSurfaceColors::draw2d(colors.lcd_bg),
        stroke: ControlSurfaceColors::draw2d(colors.border_strong),
        stroke_width: 1.2,
        opacity: 1.0,
    });

    for (col, &cell_rect) in layout.lcd_channel_rects.iter().enumerate() {
        let logical_idx = state.bank_offset.saturating_add(col);
        let Some(strip) = state.visible_strip(col) else {
            continue;
        };
        let swatch = colors.track_swatch(strip.swatch_index);
        let is_selected = strip.select.is_lit(state.blink_phase);

        cmds.push(Draw2dCommand::RoundedRect {
            rect: cell_rect,
            radii: [5.0; 4],
            fill: ControlSurfaceColors::draw2d(colors.lcd_cell_bg),
            stroke: ControlSurfaceColors::draw2d(if is_selected {
                colors.selection_border
            } else {
                colors.border_subtle
            }),
            stroke_width: if is_selected { 1.4 } else { 0.9 },
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                cell_rect.origin.x + 1.0,
                cell_rect.origin.y + 1.0,
                cell_rect.size.x - 2.0,
                3.0,
            ),
            radii: [2.0; 4],
            fill: ControlSurfaceColors::draw2d(swatch.accent_bar),
            stroke: ControlSurfaceColors::draw2d(swatch.accent_bar),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let row1 = format_lcd_channel_label_zh(logical_idx, strip.name.as_str());
        cmds.push(Draw2dCommand::text(
            Rect::new(
                cell_rect.origin.x + 7.0,
                cell_rect.origin.y + 8.0,
                cell_rect.size.x - 14.0,
                15.0,
            ),
            row1,
            10.5,
            ControlSurfaceColors::draw2d(colors.lcd_text_primary),
        ));

        let (row2, row2_color) = match strip.takeover {
            TakeoverHint::MoveUp { .. } => (COPY_TAKEOVER_UP.to_string(), colors.status_warning),
            TakeoverHint::MoveDown { .. } => {
                (COPY_TAKEOVER_DOWN.to_string(), colors.status_warning)
            }
            TakeoverHint::Synced => {
                if strip.fader_touched {
                    (
                        format!(
                            "{COPY_TOUCH_ACTIVE} {}",
                            format_fader_db_zh(strip.fader_norm)
                        ),
                        colors.status_success,
                    )
                } else {
                    (
                        format!(
                            "{} · {}",
                            format_fader_db_zh(strip.fader_norm),
                            format_pan_value_zh(strip.vpot_norm)
                        ),
                        colors.lcd_text_value,
                    )
                }
            }
        };

        cmds.push(Draw2dCommand::text(
            Rect::new(
                cell_rect.origin.x + 7.0,
                cell_rect.origin.y + 28.0,
                cell_rect.size.x - 14.0,
                15.0,
            ),
            row2,
            9.5,
            ControlSurfaceColors::draw2d(row2_color),
        ));
    }

    let mrect = layout.lcd_master_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: mrect,
        radii: [5.0; 4],
        fill: ControlSurfaceColors::draw2d(colors.lcd_cell_bg),
        stroke: ControlSurfaceColors::draw2d(colors.accent_primary),
        stroke_width: 1.2,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            mrect.origin.x + 8.0,
            mrect.origin.y + 8.0,
            mrect.size.x - 16.0,
            15.0,
        ),
        COPY_MASTER_SHORT_NAME,
        10.5,
        ControlSurfaceColors::draw2d(colors.lcd_text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            mrect.origin.x + 8.0,
            mrect.origin.y + 28.0,
            mrect.size.x - 16.0,
            15.0,
        ),
        format_fader_db_with_unit_zh(state.master.fader_norm),
        9.5,
        ControlSurfaceColors::draw2d(colors.lcd_text_value),
    ));
}

fn push_channel_strips(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ControlSurfaceDeckState,
    layout: &ControlSurfaceDeckLayout,
    colors: &ControlSurfaceColors,
) {
    for col in 0..CONTROL_SURFACE_BANK_SIZE {
        let Some(strip) = state.visible_strip(col) else {
            continue;
        };
        let srect = layout.strip_rects[col];
        let swatch = colors.track_swatch(strip.swatch_index);
        let selected = strip.select.is_lit(state.blink_phase);

        cmds.push(Draw2dCommand::RoundedRect {
            rect: srect,
            radii: [7.0; 4],
            fill: ControlSurfaceColors::draw2d(if selected {
                colors.card_bg
            } else {
                colors.panel_bg
            }),
            stroke: ControlSurfaceColors::draw2d(if selected {
                colors.selection_border
            } else {
                colors.border_subtle
            }),
            stroke_width: if selected { 1.5 } else { 1.0 },
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                srect.origin.x + 1.0,
                srect.origin.y + 1.0,
                srect.size.x - 2.0,
                4.0,
            ),
            radii: [3.0; 4],
            fill: ControlSurfaceColors::draw2d(swatch.accent_bar),
            stroke: ControlSurfaceColors::draw2d(swatch.accent_bar),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let logical_idx = state.bank_offset.saturating_add(col);
        cmds.push(Draw2dCommand::text(
            Rect::new(
                srect.origin.x + 8.0,
                srect.origin.y + 8.0,
                srect.size.x - 16.0,
                14.0,
            ),
            format!("{} {}", format_channel_index_zh(logical_idx), strip.name),
            9.0,
            ControlSurfaceColors::draw2d(colors.text_secondary),
        ));

        push_vpot_encoder(cmds, strip, layout.vpot_rects[col], colors);

        push_status_led_button(
            cmds,
            layout.led_mute_rects[col],
            COPY_LED_MUTE_SHORT,
            strip.mute,
            colors.status_warning,
            colors.status_warning_soft,
            state.blink_phase,
            colors,
        );
        push_status_led_button(
            cmds,
            layout.led_solo_rects[col],
            COPY_LED_SOLO_SHORT,
            strip.solo,
            colors.accent_primary,
            colors.accent_soft,
            state.blink_phase,
            colors,
        );
        push_status_led_button(
            cmds,
            layout.led_arm_rects[col],
            COPY_LED_ARM_SHORT,
            strip.rec_arm,
            colors.status_error,
            colors.status_error_soft,
            state.blink_phase,
            colors,
        );
        push_status_led_button(
            cmds,
            layout.led_select_rects[col],
            COPY_LED_SELECT_SHORT,
            strip.select,
            colors.status_success,
            colors.status_success_soft,
            state.blink_phase,
            colors,
        );

        push_motorized_fader(
            cmds,
            layout.fader_track_rects[col],
            strip.fader_norm,
            strip.fader_touched,
            strip.takeover,
            strip.meter_peak,
            swatch.accent_bar,
            colors,
        );

        cmds.push(Draw2dCommand::text(
            Rect::new(
                srect.origin.x + 6.0,
                srect.origin.y + srect.size.y - 22.0,
                srect.size.x - 12.0,
                15.0,
            ),
            format_fader_db_with_unit_zh(strip.fader_norm),
            9.0,
            ControlSurfaceColors::draw2d(if strip.fader_touched {
                colors.status_success
            } else {
                colors.text_primary
            }),
        ));
    }
}

fn push_vpot_encoder(
    cmds: &mut Vec<Draw2dCommand>,
    strip: &ChannelStripState,
    rect: Rect,
    colors: &ControlSurfaceColors,
) {
    let center = Vec2::new(rect.origin.x + rect.size.x * 0.5, rect.origin.y + 34.0);
    let knob_r = 15.0;
    let ring_r = 23.0;
    let led_r = 2.4;

    let mask = strip.vpot_mode.active_led_mask(strip.vpot_norm);
    let start_angle = -1.25 * PI;
    let sweep = 1.5 * PI;
    for (idx, &lit) in mask.iter().enumerate() {
        let t = idx as f32 / (VPOT_LED_COUNT - 1) as f32;
        let angle = start_angle + t * sweep;
        let pos = Vec2::new(
            center.x + angle.cos() * ring_r,
            center.y + angle.sin() * ring_r,
        );
        let fill = if lit {
            if idx == VPOT_LED_COUNT / 2 {
                colors.status_success
            } else {
                colors.accent_primary
            }
        } else {
            colors.led_inactive
        };
        cmds.push(Draw2dCommand::Circle {
            center: pos,
            radius: led_r,
            fill: ControlSurfaceColors::draw2d(fill),
            stroke: ControlSurfaceColors::draw2d(fill),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    cmds.push(Draw2dCommand::Circle {
        center,
        radius: knob_r,
        fill: ControlSurfaceColors::draw2d(colors.card_bg),
        stroke: ControlSurfaceColors::draw2d(colors.border_strong),
        stroke_width: 1.5,
        opacity: 1.0,
    });

    let norm = if strip.vpot_norm.is_finite() {
        strip.vpot_norm.clamp(0.0, 1.0)
    } else {
        0.5
    };
    let pointer_angle = start_angle + norm * sweep;
    let p_start = Vec2::new(
        center.x + pointer_angle.cos() * 4.0,
        center.y + pointer_angle.sin() * 4.0,
    );
    let p_end = Vec2::new(
        center.x + pointer_angle.cos() * (knob_r - 2.5),
        center.y + pointer_angle.sin() * (knob_r - 2.5),
    );
    cmds.push(Draw2dCommand::Line {
        start: p_start,
        end: p_end,
        color: ControlSurfaceColors::draw2d(colors.accent_primary),
        width: 2.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 2.0,
            rect.origin.y + rect.size.y - 16.0,
            rect.size.x - 4.0,
            14.0,
        ),
        format!(
            "{} · {}",
            strip.vpot_mode.label_zh(),
            format_pan_value_zh(strip.vpot_norm)
        ),
        8.5,
        ControlSurfaceColors::draw2d(colors.text_secondary),
    ));
}

#[allow(clippy::too_many_arguments)]
fn push_status_led_button(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    led: LedState,
    active_color: Rgba8,
    soft_color: Rgba8,
    blink_phase: f32,
    colors: &ControlSurfaceColors,
) {
    let lit = led.is_lit(blink_phase);
    let (fill, stroke, stroke_w, text_color) = match led {
        LedState::Off => (
            colors.canvas_bg,
            colors.control_border,
            0.9,
            colors.text_secondary,
        ),
        LedState::On => (active_color, active_color, 1.2, colors.text_on_accent),
        LedState::Blinking => {
            if lit {
                (active_color, colors.focus_ring, 1.8, colors.text_on_accent)
            } else {
                (soft_color, active_color, 1.4, colors.text_primary)
            }
        }
    };

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [4.0; 4],
        fill: ControlSurfaceColors::draw2d(fill),
        stroke: ControlSurfaceColors::draw2d(stroke),
        stroke_width: stroke_w,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + (rect.size.x - 14.0) * 0.5,
            rect.origin.y + (rect.size.y - 13.0) * 0.5,
            18.0,
            13.0,
        ),
        label,
        9.0,
        ControlSurfaceColors::draw2d(text_color),
    ));
}

#[allow(clippy::too_many_arguments)]
fn push_motorized_fader(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    fader_norm: f32,
    touched: bool,
    takeover: TakeoverHint,
    meter_peak: f32,
    accent: Rgba8,
    colors: &ControlSurfaceColors,
) {
    let clamped = if fader_norm.is_finite() {
        fader_norm.clamp(0.0, 1.0)
    } else {
        0.75
    };
    let travel_top = rect.origin.y + 18.0;
    let travel_bottom = rect.origin.y + rect.size.y - 12.0;
    let travel_h = (travel_bottom - travel_top).max(60.0);

    let slot_w = 8.0;
    let slot_x = rect.origin.x + rect.size.x * 0.42 - slot_w * 0.5;
    let slot_rect = Rect::new(slot_x, travel_top, slot_w, travel_h);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: slot_rect,
        radii: [4.0; 4],
        fill: ControlSurfaceColors::draw2d(colors.slot_track_bg),
        stroke: ControlSurfaceColors::draw2d(colors.border_subtle),
        stroke_width: 0.9,
        opacity: 1.0,
    });

    let cap_y = travel_bottom - clamped * travel_h;
    let fill_h = (travel_bottom - cap_y).max(2.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(slot_x + 1.5, cap_y, slot_w - 3.0, fill_h),
        radii: [2.5; 4],
        fill: ControlSurfaceColors::draw2d(accent),
        stroke: ControlSurfaceColors::draw2d(accent),
        stroke_width: 0.0,
        opacity: 0.85,
    });

    for &tick_norm in &FADER_DB_TICKS {
        let ty = travel_bottom - tick_norm * travel_h;
        let tick_w = if (tick_norm - 0.75).abs() < 0.02 {
            10.0
        } else {
            6.0
        };
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(slot_x - 4.0 - tick_w, ty),
            end: Vec2::new(slot_x - 4.0, ty),
            color: ControlSurfaceColors::draw2d(if (tick_norm - 0.75).abs() < 0.02 {
                colors.text_secondary
            } else {
                colors.border_strong
            }),
            width: if (tick_norm - 0.75).abs() < 0.02 {
                1.5
            } else {
                1.0
            },
            opacity: 1.0,
        });
    }

    let meter_w = 5.0;
    let meter_x = rect.origin.x + rect.size.x - meter_w - 3.0;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(meter_x, travel_top, meter_w, travel_h),
        radii: [2.5; 4],
        fill: ControlSurfaceColors::draw2d(colors.meter_bg),
        stroke: ControlSurfaceColors::draw2d(colors.border_subtle),
        stroke_width: 0.6,
        opacity: 1.0,
    });
    let peak = if meter_peak.is_finite() {
        meter_peak.clamp(0.0, 1.0)
    } else {
        0.0
    };
    if peak > 0.02 {
        let mh = (peak * travel_h).max(3.0);
        let mcolor = if peak > 0.86 {
            colors.meter_red
        } else if peak > 0.68 {
            colors.meter_yellow
        } else {
            colors.meter_green
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(meter_x + 0.5, travel_bottom - mh, meter_w - 1.0, mh),
            radii: [2.0; 4],
            fill: ControlSurfaceColors::draw2d(mcolor),
            stroke: ControlSurfaceColors::draw2d(mcolor),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    let cap_w = 30.0;
    let cap_h = 18.0;
    let cap_rect = Rect::new(
        slot_x + slot_w * 0.5 - cap_w * 0.5,
        cap_y - cap_h * 0.5,
        cap_w,
        cap_h,
    );

    if let TakeoverHint::MoveUp { target_norm } | TakeoverHint::MoveDown { target_norm } = takeover
    {
        let tn = if target_norm.is_finite() {
            target_norm.clamp(0.0, 1.0)
        } else {
            0.75
        };
        let target_y = travel_bottom - tn * travel_h;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(cap_rect.origin.x - 2.0, target_y),
            end: Vec2::new(cap_rect.origin.x + cap_rect.size.x + 2.0, target_y),
            color: ControlSurfaceColors::draw2d(colors.status_warning),
            width: 2.0,
            opacity: 1.0,
        });

        let is_up = matches!(takeover, TakeoverHint::MoveUp { .. });
        let arrow_cx = slot_x + slot_w * 0.5;
        let arrow_y = if is_up {
            (cap_rect.origin.y - 10.0).max(travel_top + 6.0)
        } else {
            (cap_rect.origin.y + cap_rect.size.y + 10.0).min(travel_bottom - 6.0)
        };
        let tip_y = if is_up { arrow_y - 5.0 } else { arrow_y + 5.0 };
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(arrow_cx - 6.0, arrow_y),
            end: Vec2::new(arrow_cx, tip_y),
            color: ControlSurfaceColors::draw2d(colors.status_warning),
            width: 2.2,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(arrow_cx + 6.0, arrow_y),
            end: Vec2::new(arrow_cx, tip_y),
            color: ControlSurfaceColors::draw2d(colors.status_warning),
            width: 2.2,
            opacity: 1.0,
        });

        let tag_rect = Rect::new(rect.origin.x, rect.origin.y, rect.size.x, 14.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: tag_rect,
            radii: [3.0; 4],
            fill: ControlSurfaceColors::draw2d(colors.status_warning_soft),
            stroke: ControlSurfaceColors::draw2d(colors.status_warning),
            stroke_width: 0.9,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                tag_rect.origin.x + 6.0,
                tag_rect.origin.y + 1.0,
                tag_rect.size.x - 12.0,
                12.0,
            ),
            if is_up {
                COPY_TAKEOVER_UP
            } else {
                COPY_TAKEOVER_DOWN
            },
            8.0,
            ControlSurfaceColors::draw2d(colors.text_primary),
        ));
    }

    if touched {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                cap_rect.origin.x - 3.0,
                cap_rect.origin.y - 3.0,
                cap_rect.size.x + 6.0,
                cap_rect.size.y + 6.0,
            ),
            radii: [6.0; 4],
            fill: ControlSurfaceColors::draw2d(colors.accent_soft),
            stroke: ControlSurfaceColors::draw2d(colors.focus_ring),
            stroke_width: 1.8,
            opacity: 1.0,
        });
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: cap_rect,
        radii: [4.0; 4],
        fill: ControlSurfaceColors::draw2d(colors.fader_cap_bg),
        stroke: ControlSurfaceColors::draw2d(if touched {
            colors.focus_ring
        } else {
            colors.fader_cap_border
        }),
        stroke_width: 1.4,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(cap_rect.origin.x + 5.0, cap_y),
        end: Vec2::new(cap_rect.origin.x + cap_rect.size.x - 5.0, cap_y),
        color: ControlSurfaceColors::draw2d(if touched {
            colors.accent_primary
        } else {
            colors.text_primary
        }),
        width: 2.0,
        opacity: 1.0,
    });
}

fn push_master_strip(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ControlSurfaceDeckState,
    layout: &ControlSurfaceDeckLayout,
    colors: &ControlSurfaceColors,
) {
    let mrect = layout.master_strip_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: mrect,
        radii: [7.0; 4],
        fill: ControlSurfaceColors::draw2d(colors.panel_bg),
        stroke: ControlSurfaceColors::draw2d(colors.accent_primary),
        stroke_width: 1.3,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            mrect.origin.x + 1.0,
            mrect.origin.y + 1.0,
            mrect.size.x - 2.0,
            4.0,
        ),
        radii: [3.0; 4],
        fill: ControlSurfaceColors::draw2d(colors.accent_primary),
        stroke: ControlSurfaceColors::draw2d(colors.accent_primary),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            mrect.origin.x + 12.0,
            mrect.origin.y + 12.0,
            mrect.size.x - 24.0,
            16.0,
        ),
        COPY_MASTER_SHORT_NAME,
        11.0,
        ControlSurfaceColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            mrect.origin.x + 12.0,
            mrect.origin.y + 32.0,
            mrect.size.x - 24.0,
            14.0,
        ),
        COPY_MASTER_TITLE,
        9.0,
        ControlSurfaceColors::draw2d(colors.text_secondary),
    ));

    let stereo_box = Rect::new(
        mrect.origin.x + 12.0,
        mrect.origin.y + 52.0,
        mrect.size.x - 24.0,
        46.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: stereo_box,
        radii: [5.0; 4],
        fill: ControlSurfaceColors::draw2d(colors.card_bg),
        stroke: ControlSurfaceColors::draw2d(colors.border_subtle),
        stroke_width: 0.9,
        opacity: 1.0,
    });
    let bar_max_w = (stereo_box.size.x - 16.0).max(24.0);
    let levels = [state.master.meter_left, state.master.meter_right];
    for (idx, &lvl) in levels.iter().enumerate() {
        let clamped = if lvl.is_finite() {
            lvl.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let by = stereo_box.origin.y + 10.0 + idx as f32 * 16.0;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(stereo_box.origin.x + 8.0, by, bar_max_w, 8.0),
            radii: [3.0; 4],
            fill: ControlSurfaceColors::draw2d(colors.meter_bg),
            stroke: ControlSurfaceColors::draw2d(colors.border_subtle),
            stroke_width: 0.5,
            opacity: 1.0,
        });
        if clamped > 0.02 {
            let fill_c = if clamped > 0.88 {
                colors.meter_red
            } else if clamped > 0.70 {
                colors.meter_yellow
            } else {
                colors.meter_green
            };
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(
                    stereo_box.origin.x + 8.0,
                    by,
                    (bar_max_w * clamped).max(4.0),
                    8.0,
                ),
                radii: [3.0; 4],
                fill: ControlSurfaceColors::draw2d(fill_c),
                stroke: ControlSurfaceColors::draw2d(fill_c),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
    }

    push_motorized_fader(
        cmds,
        layout.master_fader_track_rect,
        state.master.fader_norm,
        state.master.fader_touched,
        state.master.takeover,
        state.master.meter_left.max(state.master.meter_right),
        colors.accent_primary,
        colors,
    );

    cmds.push(Draw2dCommand::text(
        Rect::new(
            mrect.origin.x + 12.0,
            mrect.origin.y + mrect.size.y - 22.0,
            mrect.size.x - 24.0,
            15.0,
        ),
        format_fader_db_with_unit_zh(state.master.fader_norm),
        9.5,
        ControlSurfaceColors::draw2d(colors.text_primary),
    ));
}

fn push_bottom_controls(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ControlSurfaceDeckState,
    layout: &ControlSurfaceDeckLayout,
    colors: &ControlSurfaceColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.bottom_bar_rect,
        radii: [8.0; 4],
        fill: ControlSurfaceColors::draw2d(colors.panel_bg),
        stroke: ControlSurfaceColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let can_prev = state.bank_offset > 0;
    let can_next = state.bank_offset < state.max_bank_offset();
    push_action_button(
        cmds,
        layout.bank_prev_rect,
        COPY_BANK_PREV,
        can_prev,
        colors,
    );
    push_action_button(
        cmds,
        layout.nudge_left_rect,
        COPY_NUDGE_LEFT,
        can_prev,
        colors,
    );

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.bank_window_rect,
        radii: [5.0; 4],
        fill: ControlSurfaceColors::draw2d(colors.lcd_bg),
        stroke: ControlSurfaceColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.bank_window_rect.origin.x + 10.0,
            layout.bank_window_rect.origin.y + 11.0,
            layout.bank_window_rect.size.x - 20.0,
            15.0,
        ),
        format_bank_window_zh(state.bank_offset, state.total_tracks),
        9.5,
        ControlSurfaceColors::draw2d(colors.text_primary),
    ));

    push_action_button(
        cmds,
        layout.nudge_right_rect,
        COPY_NUDGE_RIGHT,
        can_next,
        colors,
    );
    push_action_button(
        cmds,
        layout.bank_next_rect,
        COPY_BANK_NEXT,
        can_next,
        colors,
    );

    for (idx, &kind) in ALL_TRANSPORT_BUTTONS.iter().enumerate() {
        let rect = layout.transport_rects[idx];
        let (label, active, active_fill) = match kind {
            TransportButtonKind::Rewind => (
                COPY_TRANSPORT_REWIND,
                state.transport.rewinding,
                colors.accent_primary,
            ),
            TransportButtonKind::FastForward => (
                COPY_TRANSPORT_FORWARD,
                state.transport.forwarding,
                colors.accent_primary,
            ),
            TransportButtonKind::Stop => (
                COPY_TRANSPORT_STOP,
                !state.transport.playing && !state.transport.recording,
                colors.card_bg,
            ),
            TransportButtonKind::Play => (
                COPY_TRANSPORT_PLAY,
                state.transport.playing,
                colors.status_success,
            ),
            TransportButtonKind::Record => (
                COPY_TRANSPORT_RECORD,
                state.transport.recording,
                colors.status_error,
            ),
            TransportButtonKind::Loop => (
                COPY_TRANSPORT_LOOP,
                state.transport.looping,
                colors.accent_primary,
            ),
        };

        let is_highlighted = active && kind != TransportButtonKind::Stop;
        let fill = if is_highlighted {
            active_fill
        } else {
            colors.card_bg
        };
        let stroke = if is_highlighted {
            active_fill
        } else {
            colors.control_border
        };
        let text_c = if is_highlighted {
            colors.text_on_accent
        } else {
            colors.text_primary
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [6.0; 4],
            fill: ControlSurfaceColors::draw2d(fill),
            stroke: ControlSurfaceColors::draw2d(stroke),
            stroke_width: 1.1,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 18.0,
                rect.origin.y + 11.0,
                rect.size.x - 24.0,
                15.0,
            ),
            label,
            10.0,
            ControlSurfaceColors::draw2d(text_c),
        ));
    }
}

fn push_action_button(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    enabled: bool,
    colors: &ControlSurfaceColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill: ControlSurfaceColors::draw2d(if enabled {
            colors.card_bg
        } else {
            colors.canvas_bg
        }),
        stroke: ControlSurfaceColors::draw2d(if enabled {
            colors.control_border
        } else {
            colors.border_subtle
        }),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 10.0,
            rect.origin.y + 11.0,
            rect.size.x - 20.0,
            15.0,
        ),
        label,
        9.5,
        ControlSurfaceColors::draw2d(if enabled {
            colors.text_primary
        } else {
            colors.text_disabled
        }),
    ));
}

#[must_use]
fn y_to_fader_norm(rect: Rect, y: f32) -> f32 {
    let travel_top = rect.origin.y + 18.0;
    let travel_bottom = rect.origin.y + rect.size.y - 12.0;
    let travel_h = (travel_bottom - travel_top).max(1.0);
    ((travel_bottom - y) / travel_h).clamp(0.0, 1.0)
}

#[must_use]
fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}
