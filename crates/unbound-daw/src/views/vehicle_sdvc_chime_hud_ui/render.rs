use std::f32::consts::TAU;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{AlignX, AlignY, Draw2dColor, Draw2dCommand, ElideMode};

use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use crate::views::vehicle_sdvc_chime_hud_ui::copy::{
    COPY_ACTIVE_QUEUE_TITLE, COPY_BADGE_PREEMPTED, COPY_BADGE_WINNING, COPY_BAND_HIGH,
    COPY_BAND_LOW, COPY_BAND_MID, COPY_CABIN_NOISE_LABEL, COPY_CLEAR_ALERTS_ACTION,
    COPY_NO_ACTIVE_ALERTS, UI_COPY_CATALOG, priority_label, sector_label,
};
use crate::views::vehicle_sdvc_chime_hud_ui::state::{
    MAX_ADAS_ALERTS_VISIBLE, MAX_SDVC_CURVE_SAMPLES, MAX_SIMULATED_SPEED_KMH,
    VEHICLE_SDVC_CHIME_HUD_DRAW2D_BUDGET, VehicleSdvcChimeHudRenderStats, VehicleSdvcChimeHudState,
    clamp_speed_kmh, sanitize_finite,
};

const DEFAULT_VIEWPORT_W: f32 = 1280.0;
const DEFAULT_VIEWPORT_H: f32 = 720.0;
const MIN_VIEWPORT_DIM: f32 = 320.0;
const MIN_BORDER_W: f32 = 1.0;
const EMPHASIS_BORDER_W: f32 = 2.0;
const MAX_BOOST_DB: f32 = 18.0;
const MIN_BOOST_DB: f32 = -6.0;
const MAX_DUCK_DISPLAY_DB: f32 = 24.0;
const SPEED_TICK_VALUES: [f32; 5] = [0.0, 60.0, 120.0, 180.0, 260.0];
const DB_TICK_VALUES: [f32; 5] = [-6.0, 0.0, 6.0, 12.0, 18.0];
const RADAR_RING_STEPS: [f32; 3] = [0.34, 0.67, 1.0];
const DUCK_METER_SEGMENTS: usize = 12;

#[derive(Clone, Copy)]
struct HudPalette {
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
    curve_low: Draw2dColor,
    curve_mid: Draw2dColor,
    curve_high: Draw2dColor,
    status_ok: Draw2dColor,
    status_warn: Draw2dColor,
    status_warn_soft: Draw2dColor,
    status_err: Draw2dColor,
    status_err_soft: Draw2dColor,
    meter_track: Draw2dColor,
    meter_green: Draw2dColor,
    meter_yellow: Draw2dColor,
    meter_red: Draw2dColor,
}

impl HudPalette {
    fn from_theme(theme_id: DawThemeId) -> Self {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        Self {
            canvas_bg: tokens.surface.canvas.to_draw2d(),
            panel_bg: tokens.surface.panel.to_draw2d(),
            card_bg: tokens.surface.card.to_draw2d(),
            header_bg: tokens.timeline.ruler_bg.to_draw2d(),
            border_subtle: tokens.border.subtle.to_draw2d(),
            border_strong: tokens.border.strong.to_draw2d(),
            divider: tokens.border.divider.to_draw2d(),
            focus_ring: tokens.border.focus_ring.to_draw2d(),
            text_primary: tokens.text.primary.to_draw2d(),
            text_secondary: tokens.text.secondary.to_draw2d(),
            text_on_accent: tokens.text.on_accent.to_draw2d(),
            accent_primary: tokens.accent.primary.to_draw2d(),
            accent_soft: tokens.accent.soft.to_draw2d(),
            curve_low: tokens.track_swatch(0).accent_bar_draw2d(),
            curve_mid: tokens.track_swatch(3).accent_bar_draw2d(),
            curve_high: tokens.track_swatch(6).accent_bar_draw2d(),
            status_ok: tokens.status.success.to_draw2d(),
            status_warn: tokens.status.warning.to_draw2d(),
            status_warn_soft: tokens.status.warning_soft.to_draw2d(),
            status_err: tokens.status.error.to_draw2d(),
            status_err_soft: tokens.status.error_soft.to_draw2d(),
            meter_track: tokens.acoustic_meter.track_bg.to_draw2d(),
            meter_green: tokens.acoustic_meter.green.to_draw2d(),
            meter_yellow: tokens.acoustic_meter.yellow.to_draw2d(),
            meter_red: tokens.acoustic_meter.red.to_draw2d(),
        }
    }
}

fn none_color() -> Draw2dColor {
    Draw2dColor::Token(Token::NONE)
}

fn push_cmd(commands: &mut Vec<Draw2dCommand>, cmd: Draw2dCommand) {
    if commands.len() < VEHICLE_SDVC_CHIME_HUD_DRAW2D_BUDGET {
        commands.push(cmd);
    }
}

fn push_rect(
    commands: &mut Vec<Draw2dCommand>,
    rect: Rect,
    fill: Draw2dColor,
    stroke: Draw2dColor,
    stroke_width: f32,
) {
    push_cmd(
        commands,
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
    commands: &mut Vec<Draw2dCommand>,
    rect: Rect,
    radius: f32,
    fill: Draw2dColor,
    stroke: Draw2dColor,
    stroke_width: f32,
) {
    push_cmd(
        commands,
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
    commands: &mut Vec<Draw2dCommand>,
    start: Vec2,
    end: Vec2,
    color: Draw2dColor,
    width: f32,
) {
    push_cmd(
        commands,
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
    commands: &mut Vec<Draw2dCommand>,
    bounds: Rect,
    text: String,
    font_size: f32,
    color: Draw2dColor,
    weight: u16,
    align_x: AlignX,
) {
    push_cmd(
        commands,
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

fn safe_viewport(viewport_w: f32, viewport_h: f32) -> (f32, f32) {
    let w = sanitize_finite(viewport_w, DEFAULT_VIEWPORT_W).max(MIN_VIEWPORT_DIM);
    let h = sanitize_finite(viewport_h, DEFAULT_VIEWPORT_H).max(MIN_VIEWPORT_DIM);
    (w, h)
}

fn boost_db_to_norm_y(db: f32) -> f32 {
    let clamped = sanitize_finite(db, 0.0).clamp(MIN_BOOST_DB, MAX_BOOST_DB);
    1.0 - (clamped - MIN_BOOST_DB) / (MAX_BOOST_DB - MIN_BOOST_DB)
}

fn sector_angle_rad(sector_index: u8) -> f32 {
    let idx = (sector_index % 8) as f32;
    idx * (TAU / 8.0) - TAU / 4.0
}

fn render_header(
    commands: &mut Vec<Draw2dCommand>,
    palette: HudPalette,
    state: &VehicleSdvcChimeHudState,
    w: f32,
) {
    let pad = 12.0;
    let header_h = 52.0;
    push_rounded_rect(
        commands,
        Rect::new(pad, pad, w - pad * 2.0, header_h),
        8.0,
        palette.header_bg,
        palette.border_subtle,
        MIN_BORDER_W,
    );
    push_text(
        commands,
        Rect::new(pad + 14.0, pad + 8.0, 340.0, 36.0),
        UI_COPY_CATALOG.panel_title.to_owned(),
        16.0,
        palette.text_primary,
        600,
        AlignX::Left,
    );

    let speed_kmh = clamp_speed_kmh(state.simulated_speed_kmh);
    let noise_dba = sanitize_finite(state.estimated_cabin_noise_dba, 0.0).clamp(20.0, 120.0);
    let surface_text = format!(
        "{}：{}",
        UI_COPY_CATALOG.road_surface_label, state.road_surface_label
    );
    let noise_text = format!("{COPY_CABIN_NOISE_LABEL}：{noise_dba:.1} dBA");
    let speed_text = format!("{speed_kmh:.0} km/h");

    let surface_w = 180.0;
    let noise_w = 188.0;
    let speed_w = 96.0;
    let action_w = 148.0;
    let right_x = w - pad - 12.0;

    push_rounded_rect(
        commands,
        Rect::new(right_x - action_w, pad + 10.0, action_w, 32.0),
        6.0,
        palette.accent_primary,
        none_color(),
        0.0,
    );
    push_text(
        commands,
        Rect::new(right_x - action_w + 4.0, pad + 10.0, action_w - 8.0, 32.0),
        UI_COPY_CATALOG.trigger_test_chime_action.to_owned(),
        12.0,
        palette.text_on_accent,
        600,
        AlignX::Center,
    );

    let speed_x = right_x - action_w - 10.0 - speed_w;
    push_rounded_rect(
        commands,
        Rect::new(speed_x, pad + 10.0, speed_w, 32.0),
        6.0,
        palette.accent_soft,
        palette.accent_primary,
        MIN_BORDER_W,
    );
    push_text(
        commands,
        Rect::new(speed_x + 4.0, pad + 10.0, speed_w - 8.0, 32.0),
        speed_text,
        12.0,
        palette.text_primary,
        600,
        AlignX::Center,
    );

    let noise_x = speed_x - 10.0 - noise_w;
    push_rounded_rect(
        commands,
        Rect::new(noise_x, pad + 10.0, noise_w, 32.0),
        6.0,
        palette.card_bg,
        palette.border_subtle,
        MIN_BORDER_W,
    );
    push_text(
        commands,
        Rect::new(noise_x + 8.0, pad + 10.0, noise_w - 16.0, 32.0),
        noise_text,
        12.0,
        palette.text_secondary,
        500,
        AlignX::Center,
    );

    let surface_x = noise_x - 10.0 - surface_w;
    if surface_x > pad + 300.0 {
        push_rounded_rect(
            commands,
            Rect::new(surface_x, pad + 10.0, surface_w, 32.0),
            6.0,
            palette.card_bg,
            palette.border_subtle,
            MIN_BORDER_W,
        );
        push_text(
            commands,
            Rect::new(surface_x + 8.0, pad + 10.0, surface_w - 16.0, 32.0),
            surface_text,
            12.0,
            palette.text_secondary,
            500,
            AlignX::Center,
        );
    }
}

fn render_speed_slider(
    commands: &mut Vec<Draw2dCommand>,
    palette: HudPalette,
    state: &VehicleSdvcChimeHudState,
    rect: Rect,
) {
    push_rounded_rect(
        commands,
        rect,
        8.0,
        palette.panel_bg,
        palette.border_subtle,
        MIN_BORDER_W,
    );
    push_text(
        commands,
        Rect::new(rect.x + 14.0, rect.y + 8.0, 220.0, 20.0),
        UI_COPY_CATALOG.speed_slider_label.to_owned(),
        13.0,
        palette.text_primary,
        600,
        AlignX::Left,
    );

    let speed_kmh = clamp_speed_kmh(state.simulated_speed_kmh);
    let track_x = rect.x + 16.0;
    let track_w = (rect.w - 32.0).max(80.0);
    let track_y = rect.y + 38.0;
    let track_h = 8.0;
    let ratio = speed_kmh / MAX_SIMULATED_SPEED_KMH;

    push_rounded_rect(
        commands,
        Rect::new(track_x, track_y, track_w, track_h),
        4.0,
        palette.meter_track,
        palette.border_subtle,
        MIN_BORDER_W,
    );
    push_rounded_rect(
        commands,
        Rect::new(track_x, track_y, (track_w * ratio).max(4.0), track_h),
        4.0,
        palette.accent_primary,
        none_color(),
        0.0,
    );

    let thumb_x = track_x + track_w * ratio - 8.0;
    push_rounded_rect(
        commands,
        Rect::new(thumb_x, track_y - 6.0, 16.0, 20.0),
        5.0,
        palette.card_bg,
        palette.focus_ring,
        EMPHASIS_BORDER_W,
    );

    for tick in SPEED_TICK_VALUES {
        let tx = track_x + track_w * (tick / MAX_SIMULATED_SPEED_KMH);
        push_line(
            commands,
            Vec2::new(tx, track_y + track_h + 2.0),
            Vec2::new(tx, track_y + track_h + 7.0),
            palette.divider,
            MIN_BORDER_W,
        );
        push_text(
            commands,
            Rect::new(tx - 24.0, track_y + track_h + 7.0, 48.0, 14.0),
            format!("{tick:.0}"),
            10.0,
            palette.text_secondary,
            400,
            AlignX::Center,
        );
    }
}

fn render_sdvc_curve_panel(
    commands: &mut Vec<Draw2dCommand>,
    palette: HudPalette,
    state: &VehicleSdvcChimeHudState,
    rect: Rect,
) {
    push_rounded_rect(
        commands,
        rect,
        8.0,
        palette.panel_bg,
        palette.border_subtle,
        MIN_BORDER_W,
    );
    push_text(
        commands,
        Rect::new(rect.x + 14.0, rect.y + 10.0, rect.w - 220.0, 22.0),
        UI_COPY_CATALOG.sdvc_curve_title.to_owned(),
        14.0,
        palette.text_primary,
        600,
        AlignX::Left,
    );

    let legend_items = [
        (COPY_BAND_LOW, palette.curve_low),
        (COPY_BAND_MID, palette.curve_mid),
        (COPY_BAND_HIGH, palette.curve_high),
    ];
    for (idx, (label, color)) in legend_items.iter().enumerate() {
        let lx = rect.x + rect.w - 240.0 + (idx as f32) * 76.0;
        let ly = rect.y + 17.0;
        push_rect(
            commands,
            Rect::new(lx, ly, 12.0, 6.0),
            *color,
            none_color(),
            0.0,
        );
        push_text(
            commands,
            Rect::new(lx + 15.0, rect.y + 10.0, 58.0, 20.0),
            (*label).to_owned(),
            10.0,
            palette.text_secondary,
            500,
            AlignX::Left,
        );
    }

    let plot_x = rect.x + 44.0;
    let plot_y = rect.y + 42.0;
    let plot_w = (rect.w - 60.0).max(120.0);
    let plot_h = (rect.h - 72.0).max(100.0);
    let plot_rect = Rect::new(plot_x, plot_y, plot_w, plot_h);
    push_rect(
        commands,
        plot_rect,
        palette.canvas_bg,
        palette.border_subtle,
        MIN_BORDER_W,
    );

    for db_tick in DB_TICK_VALUES {
        let ny = boost_db_to_norm_y(db_tick);
        let y = plot_y + ny * plot_h;
        push_line(
            commands,
            Vec2::new(plot_x, y),
            Vec2::new(plot_x + plot_w, y),
            palette.divider,
            MIN_BORDER_W,
        );
        push_text(
            commands,
            Rect::new(rect.x + 4.0, y - 8.0, 36.0, 16.0),
            format!("{db_tick:+.0}"),
            10.0,
            palette.text_secondary,
            400,
            AlignX::Right,
        );
    }

    for speed_tick in SPEED_TICK_VALUES {
        let x = plot_x + (speed_tick / MAX_SIMULATED_SPEED_KMH) * plot_w;
        push_line(
            commands,
            Vec2::new(x, plot_y),
            Vec2::new(x, plot_y + plot_h),
            palette.divider,
            MIN_BORDER_W,
        );
        push_text(
            commands,
            Rect::new(x - 20.0, plot_y + plot_h + 4.0, 40.0, 16.0),
            format!("{speed_tick:.0}"),
            10.0,
            palette.text_secondary,
            400,
            AlignX::Center,
        );
    }

    let sample_limit = state.curve_samples.len().min(MAX_SDVC_CURVE_SAMPLES);
    if sample_limit > 0 {
        let samples = &state.curve_samples[..sample_limit];
        for pair in samples.windows(2) {
            let a = pair[0];
            let b = pair[1];
            let ax = plot_x + (clamp_speed_kmh(a.speed_kmh) / MAX_SIMULATED_SPEED_KMH) * plot_w;
            let bx = plot_x + (clamp_speed_kmh(b.speed_kmh) / MAX_SIMULATED_SPEED_KMH) * plot_w;

            push_line(
                commands,
                Vec2::new(ax, plot_y + boost_db_to_norm_y(a.low_boost_db) * plot_h),
                Vec2::new(bx, plot_y + boost_db_to_norm_y(b.low_boost_db) * plot_h),
                palette.curve_low,
                EMPHASIS_BORDER_W,
            );
            push_line(
                commands,
                Vec2::new(ax, plot_y + boost_db_to_norm_y(a.mid_boost_db) * plot_h),
                Vec2::new(bx, plot_y + boost_db_to_norm_y(b.mid_boost_db) * plot_h),
                palette.curve_mid,
                EMPHASIS_BORDER_W,
            );
            push_line(
                commands,
                Vec2::new(ax, plot_y + boost_db_to_norm_y(a.high_boost_db) * plot_h),
                Vec2::new(bx, plot_y + boost_db_to_norm_y(b.high_boost_db) * plot_h),
                palette.curve_high,
                EMPHASIS_BORDER_W,
            );
        }

        for sample in samples {
            let sx =
                plot_x + (clamp_speed_kmh(sample.speed_kmh) / MAX_SIMULATED_SPEED_KMH) * plot_w;
            let ly = plot_y + boost_db_to_norm_y(sample.low_boost_db) * plot_h;
            let my = plot_y + boost_db_to_norm_y(sample.mid_boost_db) * plot_h;
            let hy = plot_y + boost_db_to_norm_y(sample.high_boost_db) * plot_h;

            push_rounded_rect(
                commands,
                Rect::new(sx - 3.0, ly - 3.0, 6.0, 6.0),
                3.0,
                palette.curve_low,
                palette.canvas_bg,
                MIN_BORDER_W,
            );
            push_rounded_rect(
                commands,
                Rect::new(sx - 3.0, my - 3.0, 6.0, 6.0),
                3.0,
                palette.curve_mid,
                palette.canvas_bg,
                MIN_BORDER_W,
            );
            push_rounded_rect(
                commands,
                Rect::new(sx - 3.0, hy - 3.0, 6.0, 6.0),
                3.0,
                palette.curve_high,
                palette.canvas_bg,
                MIN_BORDER_W,
            );
        }
    }

    let cursor_x =
        plot_x + (clamp_speed_kmh(state.simulated_speed_kmh) / MAX_SIMULATED_SPEED_KMH) * plot_w;
    push_line(
        commands,
        Vec2::new(cursor_x, plot_y),
        Vec2::new(cursor_x, plot_y + plot_h),
        palette.focus_ring,
        EMPHASIS_BORDER_W,
    );
}

fn render_adas_radar_panel(
    commands: &mut Vec<Draw2dCommand>,
    palette: HudPalette,
    state: &VehicleSdvcChimeHudState,
    rect: Rect,
) {
    push_rounded_rect(
        commands,
        rect,
        8.0,
        palette.panel_bg,
        palette.border_subtle,
        MIN_BORDER_W,
    );
    push_text(
        commands,
        Rect::new(rect.x + 14.0, rect.y + 10.0, rect.w - 28.0, 22.0),
        UI_COPY_CATALOG.adas_radar_title.to_owned(),
        14.0,
        palette.text_primary,
        600,
        AlignX::Left,
    );

    let cx = rect.x + rect.w * 0.5;
    let cy = rect.y + 42.0 + (rect.h - 56.0) * 0.5;
    let radius = ((rect.w.min(rect.h - 60.0)) * 0.38).max(48.0);

    for step in RADAR_RING_STEPS {
        let r = radius * step;
        push_rounded_rect(
            commands,
            Rect::new(cx - r, cy - r, r * 2.0, r * 2.0),
            r,
            none_color(),
            palette.divider,
            MIN_BORDER_W,
        );
    }

    for sector in 0..8_u8 {
        let angle = sector_angle_rad(sector);
        let end_x = cx + angle.cos() * radius;
        let end_y = cy + angle.sin() * radius;
        push_line(
            commands,
            Vec2::new(cx, cy),
            Vec2::new(end_x, end_y),
            palette.divider,
            MIN_BORDER_W,
        );

        let lx = cx + angle.cos() * (radius + 22.0);
        let ly = cy + angle.sin() * (radius + 22.0);
        let active_alert = state
            .active_alerts
            .iter()
            .take(MAX_ADAS_ALERTS_VISIBLE)
            .find(|a| (a.sector_index % 8) == sector);

        let (bg, border, fg) = match active_alert {
            Some(alert) if alert.is_winning => (
                palette.status_err_soft,
                palette.status_err,
                palette.text_primary,
            ),
            Some(_) => (
                palette.status_warn_soft,
                palette.status_warn,
                palette.text_primary,
            ),
            None => (
                palette.card_bg,
                palette.border_subtle,
                palette.text_secondary,
            ),
        };

        if let Some(alert) = active_alert {
            let beam_color = if alert.is_winning {
                palette.status_err
            } else {
                palette.status_warn
            };
            push_line(
                commands,
                Vec2::new(cx, cy),
                Vec2::new(end_x, end_y),
                beam_color,
                if alert.is_winning { 3.0 } else { 1.8 },
            );
        }

        push_rounded_rect(
            commands,
            Rect::new(lx - 24.0, ly - 11.0, 48.0, 22.0),
            6.0,
            bg,
            border,
            MIN_BORDER_W,
        );
        push_text(
            commands,
            Rect::new(lx - 22.0, ly - 11.0, 44.0, 22.0),
            sector_label(sector).to_owned(),
            10.0,
            fg,
            if active_alert.is_some() { 600 } else { 400 },
            AlignX::Center,
        );
    }

    push_rounded_rect(
        commands,
        Rect::new(cx - 8.0, cy - 8.0, 16.0, 16.0),
        8.0,
        palette.accent_primary,
        palette.card_bg,
        EMPHASIS_BORDER_W,
    );
}

fn render_duck_meter(
    commands: &mut Vec<Draw2dCommand>,
    palette: HudPalette,
    state: &VehicleSdvcChimeHudState,
    rect: Rect,
) {
    push_rounded_rect(
        commands,
        rect,
        8.0,
        palette.panel_bg,
        palette.border_subtle,
        MIN_BORDER_W,
    );
    let duck_db = sanitize_finite(state.current_music_duck_db, 0.0).min(0.0);
    let mag = (-duck_db).clamp(0.0, MAX_DUCK_DISPLAY_DB);
    let ratio = mag / MAX_DUCK_DISPLAY_DB;

    push_text(
        commands,
        Rect::new(rect.x + 14.0, rect.y + 8.0, 200.0, 20.0),
        UI_COPY_CATALOG.music_duck_meter_label.to_owned(),
        13.0,
        palette.text_primary,
        600,
        AlignX::Left,
    );
    push_text(
        commands,
        Rect::new(rect.x + rect.w - 110.0, rect.y + 8.0, 96.0, 20.0),
        format!("{duck_db:.1} dB"),
        13.0,
        if mag > 0.1 {
            palette.status_warn
        } else {
            palette.status_ok
        },
        600,
        AlignX::Right,
    );

    let bar_x = rect.x + 14.0;
    let bar_y = rect.y + 34.0;
    let bar_w = (rect.w - 28.0).max(80.0);
    let seg_gap = 4.0;
    let seg_w = ((bar_w - seg_gap * (DUCK_METER_SEGMENTS as f32 - 1.0))
        / DUCK_METER_SEGMENTS as f32)
        .max(4.0);
    let active_segs = (ratio * DUCK_METER_SEGMENTS as f32).ceil() as usize;

    for idx in 0..DUCK_METER_SEGMENTS {
        let sx = bar_x + idx as f32 * (seg_w + seg_gap);
        let fill = if idx < active_segs {
            if idx >= 9 {
                palette.meter_red
            } else if idx >= 5 {
                palette.meter_yellow
            } else {
                palette.meter_green
            }
        } else {
            palette.meter_track
        };
        push_rounded_rect(
            commands,
            Rect::new(sx, bar_y, seg_w, 18.0),
            3.0,
            fill,
            none_color(),
            0.0,
        );
    }
}

fn render_alert_queue_panel(
    commands: &mut Vec<Draw2dCommand>,
    palette: HudPalette,
    state: &VehicleSdvcChimeHudState,
    rect: Rect,
) {
    push_rounded_rect(
        commands,
        rect,
        8.0,
        palette.panel_bg,
        palette.border_subtle,
        MIN_BORDER_W,
    );
    push_text(
        commands,
        Rect::new(rect.x + 14.0, rect.y + 10.0, rect.w - 150.0, 22.0),
        COPY_ACTIVE_QUEUE_TITLE.to_owned(),
        14.0,
        palette.text_primary,
        600,
        AlignX::Left,
    );
    push_rounded_rect(
        commands,
        Rect::new(rect.x + rect.w - 122.0, rect.y + 9.0, 108.0, 24.0),
        5.0,
        palette.card_bg,
        palette.border_strong,
        MIN_BORDER_W,
    );
    push_text(
        commands,
        Rect::new(rect.x + rect.w - 120.0, rect.y + 9.0, 104.0, 24.0),
        COPY_CLEAR_ALERTS_ACTION.to_owned(),
        11.0,
        palette.text_secondary,
        500,
        AlignX::Center,
    );

    if state.active_alerts.is_empty() {
        push_text(
            commands,
            Rect::new(rect.x + 14.0, rect.y + 54.0, rect.w - 28.0, 28.0),
            COPY_NO_ACTIVE_ALERTS.to_owned(),
            12.0,
            palette.text_secondary,
            400,
            AlignX::Center,
        );
        return;
    }

    let row_h = 34.0;
    let row_gap = 6.0;
    let start_y = rect.y + 42.0;

    for (idx, alert) in state
        .active_alerts
        .iter()
        .take(MAX_ADAS_ALERTS_VISIBLE)
        .enumerate()
    {
        let ry = start_y + idx as f32 * (row_h + row_gap);
        if ry + row_h > rect.y + rect.h - 6.0 {
            break;
        }
        let (card_bg, card_border, badge_text, badge_color) = if alert.is_winning {
            (
                palette.status_err_soft,
                palette.status_err,
                COPY_BADGE_WINNING,
                palette.status_err,
            )
        } else {
            (
                palette.card_bg,
                palette.border_subtle,
                COPY_BADGE_PREEMPTED,
                palette.status_warn,
            )
        };

        push_rounded_rect(
            commands,
            Rect::new(rect.x + 12.0, ry, rect.w - 24.0, row_h),
            6.0,
            card_bg,
            card_border,
            MIN_BORDER_W,
        );
        push_text(
            commands,
            Rect::new(rect.x + 22.0, ry + 6.0, 175.0, 22.0),
            alert.display_name.clone(),
            12.0,
            palette.text_primary,
            if alert.is_winning { 600 } else { 500 },
            AlignX::Left,
        );
        push_text(
            commands,
            Rect::new(rect.x + 200.0, ry + 6.0, 84.0, 22.0),
            priority_label(alert.priority_rank).to_owned(),
            11.0,
            palette.text_secondary,
            500,
            AlignX::Left,
        );
        push_text(
            commands,
            Rect::new(rect.x + 286.0, ry + 6.0, 48.0, 22.0),
            sector_label(alert.sector_index).to_owned(),
            11.0,
            palette.text_secondary,
            500,
            AlignX::Center,
        );
        push_text(
            commands,
            Rect::new(rect.x + 336.0, ry + 6.0, 66.0, 22.0),
            format!("{:.1} dB", sanitize_finite(alert.duck_db, 0.0)),
            11.0,
            palette.text_primary,
            500,
            AlignX::Right,
        );
        push_text(
            commands,
            Rect::new(rect.x + rect.w - 90.0, ry + 6.0, 68.0, 22.0),
            badge_text.to_owned(),
            11.0,
            badge_color,
            600,
            AlignX::Center,
        );
    }
}

pub fn render_vehicle_sdvc_chime_hud_commands(
    state: &VehicleSdvcChimeHudState,
    theme_id: DawThemeId,
    viewport_w: f32,
    viewport_h: f32,
) -> (Vec<Draw2dCommand>, VehicleSdvcChimeHudRenderStats) {
    let (w, h) = safe_viewport(viewport_w, viewport_h);
    let palette = HudPalette::from_theme(theme_id);
    let mut commands = Vec::with_capacity(320);

    push_rect(
        &mut commands,
        Rect::new(0.0, 0.0, w, h),
        palette.canvas_bg,
        none_color(),
        0.0,
    );

    render_header(&mut commands, palette, state, w);

    let pad = 12.0;
    let gap = 12.0;
    let top_y = 76.0;
    let slider_h = 72.0;
    render_speed_slider(
        &mut commands,
        palette,
        state,
        Rect::new(pad, top_y, w - pad * 2.0, slider_h),
    );

    let main_y = top_y + slider_h + gap;
    let main_h = (h - main_y - pad).max(200.0);
    let left_w = ((w - pad * 2.0 - gap) * 0.56).max(200.0);
    let right_x = pad + left_w + gap;
    let right_w = (w - right_x - pad).max(200.0);

    let curve_h = (main_h * 0.56).max(150.0);
    let duck_h = 68.0;
    let queue_y = main_y + curve_h + gap;
    let queue_h = (main_h - curve_h - duck_h - gap * 2.0).max(96.0);

    render_sdvc_curve_panel(
        &mut commands,
        palette,
        state,
        Rect::new(pad, main_y, left_w, curve_h),
    );
    render_duck_meter(
        &mut commands,
        palette,
        state,
        Rect::new(pad, queue_y + queue_h + gap, left_w, duck_h),
    );
    render_alert_queue_panel(
        &mut commands,
        palette,
        state,
        Rect::new(pad, queue_y, left_w, queue_h),
    );
    render_adas_radar_panel(
        &mut commands,
        palette,
        state,
        Rect::new(right_x, main_y, right_w, main_h),
    );

    let primitive_count = commands.len();
    let stats = VehicleSdvcChimeHudRenderStats {
        primitive_count,
        within_budget: primitive_count <= VEHICLE_SDVC_CHIME_HUD_DRAW2D_BUDGET,
    };
    (commands, stats)
}

pub fn render_vehicle_sdvc_chime_hud_primitives(
    state: &VehicleSdvcChimeHudState,
    theme_id: DawThemeId,
    viewport_w: f32,
    viewport_h: f32,
) -> VehicleSdvcChimeHudRenderStats {
    let (_commands, stats) =
        render_vehicle_sdvc_chime_hud_commands(state, theme_id, viewport_w, viewport_h);
    stats
}
