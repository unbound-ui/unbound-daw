use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{AlignX, AlignY, Draw2dColor, Draw2dCommand, ElideMode};

use crate::views::rf_fleet_monitor_ui::copy::{
    COPY_ACTION_DEPLOY_BACKUP, COPY_ACTION_EXPORT_CUE, COPY_ALERT_CRITICAL, COPY_ALERT_NORMAL,
    COPY_OVERLOAD_BADGE, COPY_PANEL_TITLE, COPY_PILOT_LOST_BADGE, COPY_SPARE_POOL_LABEL,
    COPY_SQUELCH_MUTED_BADGE,
};
use crate::views::rf_fleet_monitor_ui::state::{
    Draw2dScene, FleetSlotCardVm, RF_FLEET_UI_MAX_PRIMITIVES, RfFleetMonitorViewModel,
    RfFleetRenderStats, format_freq_mhz, sanitize_dimension,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

const MAX_RENDERED_CARDS: usize = 32;
const DEFAULT_WIDTH_PX: f32 = 1280.0;
const DEFAULT_HEIGHT_PX: f32 = 720.0;
const MIN_BORDER_WIDTH: f32 = 1.0;
const SELECTED_BORDER_WIDTH: f32 = 2.0;

#[derive(Clone, Copy)]
struct FleetPalette {
    canvas_bg: Draw2dColor,
    panel_bg: Draw2dColor,
    card_bg: Draw2dColor,
    header_bg: Draw2dColor,
    border_subtle: Draw2dColor,
    border_strong: Draw2dColor,
    divider: Draw2dColor,
    focus_ring: Draw2dColor,
    text_primary: Draw2dColor,
    text_secondary: Draw2dColor,
    text_on_accent: Draw2dColor,
    accent_primary: Draw2dColor,
    accent_soft: Draw2dColor,
    status_ok: Draw2dColor,
    status_ok_soft: Draw2dColor,
    status_warn: Draw2dColor,
    status_warn_soft: Draw2dColor,
    status_err: Draw2dColor,
    status_err_soft: Draw2dColor,
    meter_track: Draw2dColor,
    meter_green: Draw2dColor,
    meter_yellow: Draw2dColor,
    meter_red: Draw2dColor,
    meter_clip: Draw2dColor,
}

impl FleetPalette {
    fn from_tokens(theme_id: DawThemeId, tokens: &StudioThemeTokens) -> Self {
        let active = if tokens.id == theme_id {
            tokens
        } else {
            StudioThemeTokens::for_theme(theme_id)
        };
        Self {
            canvas_bg: active.surface.canvas.to_draw2d(),
            panel_bg: active.surface.panel.to_draw2d(),
            card_bg: active.surface.card.to_draw2d(),
            header_bg: active.timeline.ruler_bg.to_draw2d(),
            border_subtle: active.border.subtle.to_draw2d(),
            border_strong: active.border.strong.to_draw2d(),
            divider: active.border.divider.to_draw2d(),
            focus_ring: active.border.focus_ring.to_draw2d(),
            text_primary: active.text.primary.to_draw2d(),
            text_secondary: active.text.secondary.to_draw2d(),
            text_on_accent: active.text.on_accent.to_draw2d(),
            accent_primary: active.accent.primary.to_draw2d(),
            accent_soft: active.accent.soft.to_draw2d(),
            status_ok: active.status.success.to_draw2d(),
            status_ok_soft: active.status.success_soft.to_draw2d(),
            status_warn: active.status.warning.to_draw2d(),
            status_warn_soft: active.status.warning_soft.to_draw2d(),
            status_err: active.status.error.to_draw2d(),
            status_err_soft: active.status.error_soft.to_draw2d(),
            meter_track: active.acoustic_meter.track_bg.to_draw2d(),
            meter_green: active.acoustic_meter.green.to_draw2d(),
            meter_yellow: active.acoustic_meter.yellow.to_draw2d(),
            meter_red: active.acoustic_meter.red.to_draw2d(),
            meter_clip: active.acoustic_meter.clip.to_draw2d(),
        }
    }
}

fn push_if_budget(scene: &mut Draw2dScene, base_len: usize, command: Draw2dCommand) -> bool {
    if scene.len().saturating_sub(base_len) >= RF_FLEET_UI_MAX_PRIMITIVES {
        return false;
    }
    scene.push(command);
    true
}

fn push_rect(
    scene: &mut Draw2dScene,
    base_len: usize,
    rect: Rect,
    fill: Draw2dColor,
    stroke: Draw2dColor,
    stroke_width: f32,
) {
    let _ = push_if_budget(
        scene,
        base_len,
        Draw2dCommand::Rect {
            rect,
            fill,
            stroke,
            stroke_width,
            opacity: 1.0,
        },
    );
}

fn push_rounded_rect(
    scene: &mut Draw2dScene,
    base_len: usize,
    rect: Rect,
    radius: f32,
    fill: Draw2dColor,
    stroke: Draw2dColor,
    stroke_width: f32,
) {
    let _ = push_if_budget(
        scene,
        base_len,
        Draw2dCommand::RoundedRect {
            rect,
            radii: [radius, radius, radius, radius],
            fill,
            stroke,
            stroke_width,
            opacity: 1.0,
        },
    );
}

fn push_line(
    scene: &mut Draw2dScene,
    base_len: usize,
    start: Vec2,
    end: Vec2,
    color: Draw2dColor,
    width: f32,
) {
    let _ = push_if_budget(
        scene,
        base_len,
        Draw2dCommand::Line {
            start,
            end,
            color,
            width,
            opacity: 1.0,
        },
    );
}

fn push_text(
    scene: &mut Draw2dScene,
    base_len: usize,
    bounds: Rect,
    text: String,
    font_size: f32,
    color: Draw2dColor,
    weight: u16,
    align_x: AlignX,
) {
    let _ = push_if_budget(
        scene,
        base_len,
        Draw2dCommand::Text {
            bounds,
            text,
            font_size,
            color,
            weight,
            align_x,
            align_y: AlignY::Middle,
            elide: Some(ElideMode::End),
            family: None,
            opacity: 1.0,
        },
    );
}

fn none_color() -> Draw2dColor {
    Draw2dColor::Token(Token::NONE)
}

fn rssi_bar_color(palette: &FleetPalette, level: f32) -> Draw2dColor {
    if level >= 0.65 {
        palette.status_ok
    } else if level >= 0.35 {
        palette.status_warn
    } else {
        palette.status_err
    }
}

fn audio_peak_color(palette: &FleetPalette, level: f32, overloaded: bool) -> Draw2dColor {
    if overloaded || level >= 0.95 {
        palette.meter_clip
    } else if level >= 0.80 {
        palette.meter_red
    } else if level >= 0.60 {
        palette.meter_yellow
    } else {
        palette.meter_green
    }
}

fn battery_bar_color(palette: &FleetPalette, battery_percent: u8) -> Draw2dColor {
    if battery_percent >= 40 {
        palette.status_ok
    } else if battery_percent >= 20 {
        palette.status_warn
    } else {
        palette.status_err
    }
}

fn card_grid_dimensions(card_count: usize, width: f32, height: f32) -> (usize, usize) {
    if card_count == 0 {
        return (1, 1);
    }
    let cols = if width >= height * 1.35 {
        8
    } else if width >= height * 0.9 {
        4
    } else {
        2
    };
    let clamped_cols = cols.min(card_count).max(1);
    let rows = card_count.div_ceil(clamped_cols).max(1);
    (clamped_cols, rows)
}

fn render_header(
    scene: &mut Draw2dScene,
    base_len: usize,
    palette: &FleetPalette,
    vm: &RfFleetMonitorViewModel,
    w: f32,
    pad: f32,
    header_h: f32,
) {
    push_rect(
        scene,
        base_len,
        Rect::new(0.0, 0.0, w, header_h),
        palette.header_bg,
        none_color(),
        0.0,
    );
    push_line(
        scene,
        base_len,
        Vec2::new(0.0, header_h),
        Vec2::new(w, header_h),
        palette.divider,
        1.0,
    );

    let title_w = (w * 0.30).max(140.0);
    let title = if vm.venue_name.is_empty() {
        COPY_PANEL_TITLE.to_string()
    } else {
        format!("{COPY_PANEL_TITLE} · {}", vm.venue_name)
    };
    push_text(
        scene,
        base_len,
        Rect::new(pad, 0.0, title_w, header_h),
        title,
        14.0,
        palette.text_primary,
        600,
        AlignX::Left,
    );

    let btn_h = (header_h * 0.62).clamp(20.0, 30.0);
    let btn_y = (header_h - btn_h) * 0.5;
    let export_w = (w * 0.13).clamp(96.0, 148.0);
    let deploy_w = (w * 0.15).clamp(112.0, 168.0);
    let export_x = (w - pad - export_w).max(pad);
    let deploy_x = (export_x - 8.0 - deploy_w).max(pad);

    push_rounded_rect(
        scene,
        base_len,
        Rect::new(deploy_x, btn_y, deploy_w, btn_h),
        4.0,
        palette.accent_primary,
        none_color(),
        0.0,
    );
    push_text(
        scene,
        base_len,
        Rect::new(deploy_x + 4.0, btn_y, (deploy_w - 8.0).max(1.0), btn_h),
        COPY_ACTION_DEPLOY_BACKUP.to_string(),
        11.0,
        palette.text_on_accent,
        600,
        AlignX::Center,
    );

    push_rounded_rect(
        scene,
        base_len,
        Rect::new(export_x, btn_y, export_w, btn_h),
        4.0,
        palette.accent_soft,
        palette.border_subtle,
        1.0,
    );
    push_text(
        scene,
        base_len,
        Rect::new(export_x + 4.0, btn_y, (export_w - 8.0).max(1.0), btn_h),
        COPY_ACTION_EXPORT_CUE.to_string(),
        11.0,
        palette.text_primary,
        500,
        AlignX::Center,
    );

    let spare_w = (w * 0.14).clamp(100.0, 156.0);
    let spare_x = (deploy_x - 10.0 - spare_w).max(pad);
    push_rounded_rect(
        scene,
        base_len,
        Rect::new(spare_x, btn_y, spare_w, btn_h),
        4.0,
        palette.panel_bg,
        palette.border_subtle,
        1.0,
    );
    push_text(
        scene,
        base_len,
        Rect::new(spare_x + 4.0, btn_y, (spare_w - 8.0).max(1.0), btn_h),
        format!("{COPY_SPARE_POOL_LABEL}: {}", vm.available_spares),
        10.5,
        palette.text_secondary,
        500,
        AlignX::Center,
    );

    let has_critical = vm.has_critical_alert();
    let (status_bg, status_border, status_fg, status_text) = if has_critical {
        (
            palette.status_err_soft,
            palette.status_err,
            palette.status_err,
            COPY_ALERT_CRITICAL,
        )
    } else if vm.warning_count > 0 {
        (
            palette.status_warn_soft,
            palette.status_warn,
            palette.status_warn,
            COPY_ALERT_CRITICAL,
        )
    } else {
        (
            palette.status_ok_soft,
            palette.status_ok,
            palette.status_ok,
            COPY_ALERT_NORMAL,
        )
    };
    let status_x = pad + title_w + 8.0;
    let status_w = (spare_x - status_x - 10.0).max(0.0);
    if status_w >= 80.0 {
        push_rounded_rect(
            scene,
            base_len,
            Rect::new(status_x, btn_y, status_w, btn_h),
            4.0,
            status_bg,
            status_border,
            1.0,
        );
        push_text(
            scene,
            base_len,
            Rect::new(status_x + 6.0, btn_y, (status_w - 12.0).max(1.0), btn_h),
            status_text.to_string(),
            10.5,
            status_fg,
            500,
            AlignX::Center,
        );
    }
}

fn render_card(
    scene: &mut Draw2dScene,
    base_len: usize,
    palette: &FleetPalette,
    card: &FleetSlotCardVm,
    is_selected: bool,
    rect: Rect,
) {
    let border_color = if is_selected {
        palette.focus_ring
    } else if card.critical_alert || card.rf_overload || card.pilot_lost {
        palette.status_err
    } else if card.squelch_muted || card.battery_percent < 20 {
        palette.status_warn
    } else {
        palette.border_subtle
    };
    let border_width = if is_selected {
        SELECTED_BORDER_WIDTH
    } else {
        MIN_BORDER_WIDTH
    };

    push_rounded_rect(
        scene,
        base_len,
        rect,
        6.0,
        palette.card_bg,
        border_color,
        border_width,
    );

    let accent_color = if card.critical_alert || card.rf_overload || card.pilot_lost {
        palette.status_err
    } else if card.squelch_muted || card.battery_percent < 20 {
        palette.status_warn
    } else {
        palette.status_ok
    };
    push_rect(
        scene,
        base_len,
        Rect::new(
            rect.origin.x,
            rect.origin.y + 4.0,
            3.0,
            (rect.size.y - 8.0).max(1.0),
        ),
        accent_color,
        none_color(),
        0.0,
    );

    let inner_x = rect.origin.x + 8.0;
    let inner_w = (rect.size.x - 14.0).max(1.0);
    let title_h = (rect.size.y * 0.18).clamp(14.0, 22.0);
    let freq_w = (inner_w * 0.42).max(40.0);
    let name_w = (inner_w - freq_w - 4.0).max(1.0);

    push_text(
        scene,
        base_len,
        Rect::new(inner_x, rect.origin.y + 4.0, name_w, title_h),
        card.performer_name.clone(),
        11.0,
        palette.text_primary,
        600,
        AlignX::Left,
    );
    push_text(
        scene,
        base_len,
        Rect::new(inner_x + name_w + 4.0, rect.origin.y + 4.0, freq_w, title_h),
        format!("{} MHz", format_freq_mhz(card.freq_khz)),
        10.0,
        palette.text_secondary,
        500,
        AlignX::Right,
    );

    let meter_top = rect.origin.y + 4.0 + title_h + 4.0;
    let bar_h = (rect.size.y * 0.08).clamp(5.0, 10.0);
    let bar_gap = (rect.size.y * 0.045).clamp(3.0, 6.0);

    let rssi_a = card.clamped_rssi_a();
    let track_a = Rect::new(inner_x, meter_top, inner_w, bar_h);
    push_rect(
        scene,
        base_len,
        track_a,
        palette.meter_track,
        none_color(),
        0.0,
    );
    push_rect(
        scene,
        base_len,
        Rect::new(inner_x, meter_top, inner_w * rssi_a, bar_h),
        rssi_bar_color(palette, rssi_a),
        none_color(),
        0.0,
    );

    let y_b = meter_top + bar_h + bar_gap;
    let rssi_b = card.clamped_rssi_b();
    push_rect(
        scene,
        base_len,
        Rect::new(inner_x, y_b, inner_w, bar_h),
        palette.meter_track,
        none_color(),
        0.0,
    );
    push_rect(
        scene,
        base_len,
        Rect::new(inner_x, y_b, inner_w * rssi_b, bar_h),
        rssi_bar_color(palette, rssi_b),
        none_color(),
        0.0,
    );

    let y_audio = y_b + bar_h + bar_gap;
    let audio_peak = card.clamped_audio_peak();
    push_rect(
        scene,
        base_len,
        Rect::new(inner_x, y_audio, inner_w, bar_h),
        palette.meter_track,
        none_color(),
        0.0,
    );
    push_rect(
        scene,
        base_len,
        Rect::new(inner_x, y_audio, inner_w * audio_peak, bar_h),
        audio_peak_color(palette, audio_peak, card.rf_overload),
        none_color(),
        0.0,
    );

    let y_bat = y_audio + bar_h + bar_gap;
    let bat_text_w = 34.0_f32.min(inner_w * 0.35);
    let bat_track_w = (inner_w - bat_text_w - 4.0).max(1.0);
    let bat_norm = card.clamped_battery_norm();
    push_rect(
        scene,
        base_len,
        Rect::new(inner_x, y_bat, bat_track_w, bar_h),
        palette.meter_track,
        none_color(),
        0.0,
    );
    push_rect(
        scene,
        base_len,
        Rect::new(inner_x, y_bat, bat_track_w * bat_norm, bar_h),
        battery_bar_color(palette, card.battery_percent),
        none_color(),
        0.0,
    );
    push_text(
        scene,
        base_len,
        Rect::new(
            inner_x + bat_track_w + 4.0,
            y_bat - 3.0,
            bat_text_w,
            bar_h + 6.0,
        ),
        format!("{}%", card.battery_percent.min(100)),
        9.5,
        palette.text_secondary,
        500,
        AlignX::Right,
    );

    let badge_y = y_bat + bar_h + bar_gap + 2.0;
    let badge_h = (rect.size.y + rect.origin.y - badge_y - 4.0).clamp(12.0, 18.0);
    if rect.origin.y + rect.size.y - badge_y < 10.0 {
        return;
    }

    let mut active_badges: Vec<(&str, Draw2dColor, Draw2dColor)> = Vec::with_capacity(3);
    if card.squelch_muted {
        active_badges.push((
            COPY_SQUELCH_MUTED_BADGE,
            palette.status_warn_soft,
            palette.status_warn,
        ));
    }
    if card.pilot_lost {
        active_badges.push((
            COPY_PILOT_LOST_BADGE,
            palette.status_err_soft,
            palette.status_err,
        ));
    }
    if card.rf_overload {
        active_badges.push((
            COPY_OVERLOAD_BADGE,
            palette.status_err_soft,
            palette.meter_clip,
        ));
    }

    let mut cursor_x = inner_x;
    let remaining_w = inner_w;
    if !active_badges.is_empty() {
        let count = active_badges.len() as f32;
        let gap = 3.0;
        let badge_w = ((remaining_w - gap * (count - 1.0)) / count).max(16.0);
        for (label, bg, fg) in active_badges {
            push_rounded_rect(
                scene,
                base_len,
                Rect::new(cursor_x, badge_y, badge_w, badge_h),
                3.0,
                bg,
                fg,
                1.0,
            );
            push_text(
                scene,
                base_len,
                Rect::new(cursor_x + 2.0, badge_y, (badge_w - 4.0).max(1.0), badge_h),
                label.to_string(),
                8.5,
                fg,
                500,
                AlignX::Center,
            );
            cursor_x += badge_w + gap;
        }
    } else if is_selected || card.critical_alert {
        push_rounded_rect(
            scene,
            base_len,
            Rect::new(inner_x, badge_y, inner_w, badge_h),
            3.0,
            palette.accent_soft,
            palette.border_strong,
            1.0,
        );
        push_text(
            scene,
            base_len,
            Rect::new(inner_x + 3.0, badge_y, (inner_w - 6.0).max(1.0), badge_h),
            COPY_ACTION_DEPLOY_BACKUP.to_string(),
            9.0,
            palette.text_primary,
            500,
            AlignX::Center,
        );
    }
}

fn render_footer(
    scene: &mut Draw2dScene,
    base_len: usize,
    palette: &FleetPalette,
    vm: &RfFleetMonitorViewModel,
    w: f32,
    h: f32,
    pad: f32,
    footer_h: f32,
) {
    let footer_y = (h - footer_h).max(0.0);
    push_rect(
        scene,
        base_len,
        Rect::new(0.0, footer_y, w, footer_h),
        palette.panel_bg,
        none_color(),
        0.0,
    );
    push_line(
        scene,
        base_len,
        Vec2::new(0.0, footer_y),
        Vec2::new(w, footer_y),
        palette.divider,
        1.0,
    );
    let summary = format!(
        "{COPY_SPARE_POOL_LABEL}: {}  |  高危: {}  |  警告: {}  |  通道: {}",
        vm.available_spares,
        vm.critical_count,
        vm.warning_count,
        vm.cards.len()
    );
    push_text(
        scene,
        base_len,
        Rect::new(pad, footer_y, (w - pad * 2.0).max(1.0), footer_h),
        summary,
        10.5,
        palette.text_secondary,
        500,
        AlignX::Left,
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
    let base_len = scene.len();
    let palette = FleetPalette::from_tokens(theme_id, tokens);
    let w = sanitize_dimension(width, DEFAULT_WIDTH_PX);
    let h = sanitize_dimension(height, DEFAULT_HEIGHT_PX);
    let pad = (w.min(h) * 0.018).clamp(8.0, 16.0);
    let header_h = (h * 0.09).clamp(38.0, 52.0);
    let footer_h = (h * 0.05).clamp(24.0, 32.0);

    push_rect(
        scene,
        base_len,
        Rect::new(0.0, 0.0, w, h),
        palette.canvas_bg,
        none_color(),
        0.0,
    );

    render_header(scene, base_len, &palette, vm, w, pad, header_h);

    let body_y = header_h + pad;
    let body_h = (h - header_h - footer_h - pad * 2.0).max(40.0);
    let body_w = (w - pad * 2.0).max(80.0);

    let render_count = vm.cards.len().min(MAX_RENDERED_CARDS);
    let (cols, rows) = card_grid_dimensions(render_count, body_w, body_h);
    let gap = 8.0;
    let cell_w = ((body_w - gap * (cols.saturating_sub(1) as f32)) / cols as f32).max(48.0);
    let cell_h = ((body_h - gap * (rows.saturating_sub(1) as f32)) / rows as f32).max(60.0);

    let mut rendered_cards = 0usize;
    for (idx, card) in vm.cards.iter().take(render_count).enumerate() {
        let col = idx % cols;
        let row = idx / cols;
        let x = pad + col as f32 * (cell_w + gap);
        let y = body_y + row as f32 * (cell_h + gap);
        let is_selected = vm.selected_slot_id.as_deref() == Some(card.slot_id.as_str());
        let before = scene.len();
        render_card(
            scene,
            base_len,
            &palette,
            card,
            is_selected,
            Rect::new(x, y, cell_w, cell_h),
        );
        if scene.len() > before {
            rendered_cards += 1;
        }
    }

    render_footer(scene, base_len, &palette, vm, w, h, pad, footer_h);

    let primitive_count = scene.len().saturating_sub(base_len);
    RfFleetRenderStats {
        primitive_count,
        within_budget: primitive_count <= RF_FLEET_UI_MAX_PRIMITIVES,
        rendered_cards,
    }
}
