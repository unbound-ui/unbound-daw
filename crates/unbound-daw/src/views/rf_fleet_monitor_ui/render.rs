use crate::views::rf_fleet_monitor_ui::copy::{
    COPY_EMPTY_STATE, COPY_THEME_DARK, COPY_THEME_HIGH_CONTRAST, COPY_THEME_LIGHT, COPY_THEME_WARM,
    format_alert_summary_zh, format_battery_badge_zh, format_card_header_zh,
    format_spare_summary_zh, lookup_copy,
};
use crate::views::rf_fleet_monitor_ui::state::{
    FleetSlotCardVm, RfFleetMonitorViewModel, RfFleetRenderStats, clamp_unit, compute_grid_layout,
    sanitize_extent,
};
use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::Rect;
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

pub type Draw2dScene = Vec<Draw2dCommand>;

pub const RF_FLEET_UI_MAX_PRIMITIVES: usize = 950;
pub const RF_COMBINED_UI_MAX_PRIMITIVES: usize = 2400;

const HEADER_HEIGHT: f32 = 60.0;
const FOOTER_HEIGHT: f32 = 40.0;
const MAX_RENDERED_CARDS: usize = 32;

fn theme_badge_label_zh(theme_id: DawThemeId) -> &'static str {
    match theme_id {
        DawThemeId::Dark => COPY_THEME_DARK,
        DawThemeId::Light => COPY_THEME_LIGHT,
        DawThemeId::WarmAnalog => COPY_THEME_WARM,
        DawThemeId::HighContrast => COPY_THEME_HIGH_CONTRAST,
    }
}

fn push_cmd(scene: &mut Draw2dScene, cmd: Draw2dCommand) -> bool {
    if scene.len() >= RF_FLEET_UI_MAX_PRIMITIVES {
        return false;
    }
    scene.push(cmd);
    true
}

fn push_meter_bar(
    scene: &mut Draw2dScene,
    rect: Rect,
    ratio: f32,
    track_color: Draw2dColor,
    fill_color: Draw2dColor,
) {
    let clamped = clamp_unit(ratio);
    let _ = push_cmd(
        scene,
        Draw2dCommand::RoundedRect {
            rect,
            radii: [2.0; 4],
            fill: track_color,
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        },
    );
    let fill_w = (rect.size.x * clamped).max(0.0);
    if fill_w > 0.5 {
        let _ = push_cmd(
            scene,
            Draw2dCommand::RoundedRect {
                rect: Rect::new(rect.origin.x, rect.origin.y, fill_w, rect.size.y),
                radii: [2.0; 4],
                fill: fill_color,
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 1.0,
            },
        );
    }
}

fn render_header(
    scene: &mut Draw2dScene,
    width: f32,
    theme_id: DawThemeId,
    tokens: &StudioThemeTokens,
    vm: &RfFleetMonitorViewModel,
) {
    let _ = push_cmd(
        scene,
        Draw2dCommand::RoundedRect {
            rect: Rect::new(8.0, 8.0, (width - 16.0).max(0.0), HEADER_HEIGHT - 12.0),
            radii: [8.0; 4],
            fill: tokens.surface.panel.to_draw2d(),
            stroke: tokens.border.subtle.to_draw2d(),
            stroke_width: 1.0,
            opacity: 1.0,
        },
    );
    let title = lookup_copy("panel_title");
    let _ = push_cmd(
        scene,
        Draw2dCommand::text(
            Rect::new(20.0, 14.0, (width * 0.35).max(80.0), 18.0),
            title,
            13.0,
            tokens.text.primary.to_draw2d(),
        ),
    );
    let legend = format!(
        "{} / {} / {} / {}",
        lookup_copy("antenna_a_label"),
        lookup_copy("antenna_b_label"),
        lookup_copy("audio_peak_label"),
        lookup_copy("battery_label"),
    );
    let _ = push_cmd(
        scene,
        Draw2dCommand::text(
            Rect::new(20.0, 34.0, (width * 0.52).max(120.0), 14.0),
            legend,
            9.5,
            tokens.text.secondary.to_draw2d(),
        ),
    );
    let spare_text = format_spare_summary_zh(vm.available_spares);
    let spare_x = (width - 280.0).max(20.0);
    let _ = push_cmd(
        scene,
        Draw2dCommand::text(
            Rect::new(spare_x, 16.0, 160.0, 16.0),
            spare_text,
            10.5,
            tokens.accent.primary.to_draw2d(),
        ),
    );
    let badge_x = (width - 108.0).max(20.0);
    let _ = push_cmd(
        scene,
        Draw2dCommand::RoundedRect {
            rect: Rect::new(badge_x, 14.0, 88.0, 24.0),
            radii: [5.0; 4],
            fill: tokens.surface.card.to_draw2d(),
            stroke: tokens.border.control_border.to_draw2d(),
            stroke_width: 1.0,
            opacity: 1.0,
        },
    );
    let _ = push_cmd(
        scene,
        Draw2dCommand::text(
            Rect::new(badge_x + 8.0, 19.0, 72.0, 14.0),
            theme_badge_label_zh(theme_id),
            9.5,
            tokens.text.primary.to_draw2d(),
        ),
    );
    let alert_text = format_alert_summary_zh(vm.critical_count, vm.warning_count);
    let alert_color = if vm.has_critical_alert() {
        tokens.status.error.to_draw2d()
    } else if vm.warning_count > 0 {
        tokens.status.warning.to_draw2d()
    } else {
        tokens.status.success.to_draw2d()
    };
    let _ = push_cmd(
        scene,
        Draw2dCommand::text(
            Rect::new(spare_x, 34.0, 250.0, 14.0),
            alert_text,
            9.5,
            alert_color,
        ),
    );
}

fn render_footer(
    scene: &mut Draw2dScene,
    width: f32,
    height: f32,
    tokens: &StudioThemeTokens,
    vm: &RfFleetMonitorViewModel,
) {
    let footer_y = (height - FOOTER_HEIGHT).max(HEADER_HEIGHT);
    let _ = push_cmd(
        scene,
        Draw2dCommand::RoundedRect {
            rect: Rect::new(
                8.0,
                footer_y + 4.0,
                (width - 16.0).max(0.0),
                FOOTER_HEIGHT - 12.0,
            ),
            radii: [6.0; 4],
            fill: tokens.surface.panel.to_draw2d(),
            stroke: tokens.border.subtle.to_draw2d(),
            stroke_width: 1.0,
            opacity: 1.0,
        },
    );
    let venue_label = if vm.venue_name.is_empty() {
        lookup_copy("panel_title").to_string()
    } else {
        vm.venue_name.clone()
    };
    let _ = push_cmd(
        scene,
        Draw2dCommand::text(
            Rect::new(20.0, footer_y + 11.0, (width * 0.4).max(100.0), 14.0),
            venue_label,
            10.0,
            tokens.text.secondary.to_draw2d(),
        ),
    );
    let deploy_w = 136.0;
    let export_w = 116.0;
    let export_x = (width - export_w - 20.0).max(20.0);
    let deploy_x = (export_x - deploy_w - 10.0).max(20.0);
    let _ = push_cmd(
        scene,
        Draw2dCommand::RoundedRect {
            rect: Rect::new(deploy_x, footer_y + 8.0, deploy_w, 20.0),
            radii: [4.0; 4],
            fill: tokens.accent.primary.to_draw2d(),
            stroke: tokens.accent.selection_border.to_draw2d(),
            stroke_width: 1.0,
            opacity: 1.0,
        },
    );
    let _ = push_cmd(
        scene,
        Draw2dCommand::text(
            Rect::new(deploy_x + 10.0, footer_y + 11.0, deploy_w - 20.0, 14.0),
            lookup_copy("action_deploy_backup"),
            9.5,
            tokens.text.on_accent.to_draw2d(),
        ),
    );
    let _ = push_cmd(
        scene,
        Draw2dCommand::RoundedRect {
            rect: Rect::new(export_x, footer_y + 8.0, export_w, 20.0),
            radii: [4.0; 4],
            fill: tokens.surface.card.to_draw2d(),
            stroke: tokens.border.control_border.to_draw2d(),
            stroke_width: 1.0,
            opacity: 1.0,
        },
    );
    let _ = push_cmd(
        scene,
        Draw2dCommand::text(
            Rect::new(export_x + 10.0, footer_y + 11.0, export_w - 20.0, 14.0),
            lookup_copy("action_export_cue"),
            9.5,
            tokens.text.primary.to_draw2d(),
        ),
    );
}

fn render_slot_card(
    scene: &mut Draw2dScene,
    rect: Rect,
    selected: bool,
    tokens: &StudioThemeTokens,
    card: &FleetSlotCardVm,
) {
    let border_color = if card.critical_alert || card.rf_overload {
        tokens.status.error.to_draw2d()
    } else if selected {
        tokens.accent.selection_border.to_draw2d()
    } else if card.squelch_muted || card.pilot_lost {
        tokens.status.warning.to_draw2d()
    } else {
        tokens.border.subtle.to_draw2d()
    };
    let fill_color = if selected {
        tokens.accent.selection_fill.to_draw2d()
    } else {
        tokens.surface.card.to_draw2d()
    };
    let _ = push_cmd(
        scene,
        Draw2dCommand::RoundedRect {
            rect,
            radii: [6.0; 4],
            fill: fill_color,
            stroke: border_color,
            stroke_width: if selected || card.critical_alert {
                1.5
            } else {
                1.0
            },
            opacity: 1.0,
        },
    );
    let inner_x = rect.origin.x + 8.0;
    let inner_w = (rect.size.x - 16.0).max(0.0);
    let header_text = format_card_header_zh(&card.slot_id, &card.performer_name, card.freq_khz);
    let _ = push_cmd(
        scene,
        Draw2dCommand::text(
            Rect::new(inner_x, rect.origin.y + 6.0, inner_w, 14.0),
            header_text,
            9.5,
            tokens.text.primary.to_draw2d(),
        ),
    );
    let bar_h = ((rect.size.y - 46.0) / 4.0).clamp(4.0, 9.0);
    let track_bg = tokens.acoustic_meter.track_bg.to_draw2d();
    let rssi_a_color = if card.rssi_a_norm < 0.25 {
        tokens.status.warning.to_draw2d()
    } else {
        tokens.acoustic_meter.green.to_draw2d()
    };
    let rssi_b_color = if card.rssi_b_norm < 0.25 {
        tokens.status.warning.to_draw2d()
    } else {
        tokens.acoustic_meter.green.to_draw2d()
    };
    let audio_color = if card.audio_peak_norm > 0.9 {
        tokens.acoustic_meter.clip.to_draw2d()
    } else if card.audio_peak_norm > 0.72 {
        tokens.acoustic_meter.yellow.to_draw2d()
    } else {
        tokens.acoustic_meter.green.to_draw2d()
    };
    let battery_norm = (card.battery_percent.min(100) as f32) / 100.0;
    let battery_color = if card.battery_percent <= 15 {
        tokens.status.error.to_draw2d()
    } else if card.battery_percent <= 30 {
        tokens.status.warning.to_draw2d()
    } else {
        tokens.accent.primary.to_draw2d()
    };
    let y0 = rect.origin.y + 24.0;
    let step = bar_h + 3.0;
    push_meter_bar(
        scene,
        Rect::new(inner_x, y0, inner_w, bar_h),
        card.rssi_a_norm,
        track_bg,
        rssi_a_color,
    );
    push_meter_bar(
        scene,
        Rect::new(inner_x, y0 + step, inner_w, bar_h),
        card.rssi_b_norm,
        track_bg,
        rssi_b_color,
    );
    push_meter_bar(
        scene,
        Rect::new(inner_x, y0 + step * 2.0, inner_w, bar_h),
        card.audio_peak_norm,
        track_bg,
        audio_color,
    );
    push_meter_bar(
        scene,
        Rect::new(inner_x, y0 + step * 3.0, inner_w, bar_h),
        battery_norm,
        track_bg,
        battery_color,
    );
    let badge_y = (y0 + step * 4.0 + 2.0).min(rect.origin.y + rect.size.y - 16.0);
    let (badge_text, badge_bg, badge_fg) = if card.rf_overload {
        (
            lookup_copy("overload_badge").to_string(),
            tokens.status.error_soft.to_draw2d(),
            tokens.status.error.to_draw2d(),
        )
    } else if card.pilot_lost {
        (
            lookup_copy("pilot_lost_badge").to_string(),
            tokens.status.error_soft.to_draw2d(),
            tokens.status.error.to_draw2d(),
        )
    } else if card.squelch_muted {
        (
            lookup_copy("squelch_muted_badge").to_string(),
            tokens.status.warning_soft.to_draw2d(),
            tokens.status.warning.to_draw2d(),
        )
    } else {
        (
            format_battery_badge_zh(card.battery_percent),
            tokens.surface.panel.to_draw2d(),
            tokens.text.secondary.to_draw2d(),
        )
    };
    let _ = push_cmd(
        scene,
        Draw2dCommand::RoundedRect {
            rect: Rect::new(inner_x, badge_y, inner_w, 13.0),
            radii: [3.0; 4],
            fill: badge_bg,
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        },
    );
    let _ = push_cmd(
        scene,
        Draw2dCommand::text(
            Rect::new(inner_x + 4.0, badge_y + 1.0, (inner_w - 8.0).max(0.0), 11.0),
            badge_text,
            8.5,
            badge_fg,
        ),
    );
}

pub fn render_rf_fleet_monitor_scene(
    scene: &mut Draw2dScene,
    width: f32,
    height: f32,
    theme_id: DawThemeId,
    tokens: &StudioThemeTokens,
    vm: &RfFleetMonitorViewModel,
) -> RfFleetRenderStats {
    let start_len = scene.len();
    let safe_w = sanitize_extent(width);
    let safe_h = sanitize_extent(height);
    if safe_w <= 0.0 || safe_h <= 0.0 {
        return RfFleetRenderStats {
            primitive_count: 0,
            within_budget: true,
            rendered_cards: 0,
        };
    }
    let _ = push_cmd(
        scene,
        Draw2dCommand::Rect {
            rect: Rect::new(0.0, 0.0, safe_w, safe_h),
            fill: tokens.surface.canvas.to_draw2d(),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        },
    );
    render_header(scene, safe_w, theme_id, tokens, vm);
    render_footer(scene, safe_w, safe_h, tokens, vm);

    let card_limit = vm.cards.len().min(MAX_RENDERED_CARDS);
    let mut rendered_cards = 0usize;
    if card_limit == 0 {
        let _ = push_cmd(
            scene,
            Draw2dCommand::text(
                Rect::new(
                    24.0,
                    (safe_h * 0.5 - 8.0).max(HEADER_HEIGHT + 12.0),
                    (safe_w - 48.0).max(0.0),
                    16.0,
                ),
                COPY_EMPTY_STATE,
                11.0,
                tokens.text.secondary.to_draw2d(),
            ),
        );
    } else {
        let layout = compute_grid_layout(safe_w, safe_h, HEADER_HEIGHT, FOOTER_HEIGHT, card_limit);
        let mut index = 0usize;
        while index < card_limit && layout.columns > 0 {
            if scene.len() + 12 > RF_FLEET_UI_MAX_PRIMITIVES {
                break;
            }
            let col = index % layout.columns;
            let row = index / layout.columns;
            let x = layout.origin_x + (col as f32) * (layout.card_width + layout.gap);
            let y = layout.origin_y + (row as f32) * (layout.card_height + layout.gap);
            let card = &vm.cards[index];
            let selected = vm
                .selected_slot_id
                .as_deref()
                .is_some_and(|sel| sel == card.slot_id);
            render_slot_card(
                scene,
                Rect::new(x, y, layout.card_width, layout.card_height),
                selected,
                tokens,
                card,
            );
            rendered_cards += 1;
            index += 1;
        }
    }

    let primitive_count = scene.len().saturating_sub(start_len);
    RfFleetRenderStats {
        primitive_count,
        within_budget: primitive_count <= RF_FLEET_UI_MAX_PRIMITIVES,
        rendered_cards,
    }
}
