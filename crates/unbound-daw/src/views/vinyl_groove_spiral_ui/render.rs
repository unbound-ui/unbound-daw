use std::f32::consts::TAU;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};
use crate::views::vinyl_groove_spiral_ui::copy::{GrooveSpiralCopyKey, copy_for};
use crate::views::vinyl_groove_spiral_ui::state::{
    SpiralBandViewItem, SpiralViewError, VinylGrooveSpiralState,
};

pub const GROOVE_SPIRAL_MAX_PRIMITIVES: usize = 1200;

const HEADER_HEIGHT_PX: f32 = 34.0;
const LEGEND_HEIGHT_PX: f32 = 24.0;
const PADDING_PX: f32 = 12.0;
const SECTION_GAP_PX: f32 = 12.0;
const HIGH_RISK_THRESHOLD: f32 = 0.7;
const MEDIUM_RISK_THRESHOLD: f32 = 0.4;
const INNER_RISK_BAND_NORM: f32 = 0.36;
const LABEL_RADIUS_RATIO: f32 = 0.24;
const SPINDLE_RADIUS_RATIO: f32 = 0.04;
const OUTER_GROOVE_RADIUS_RATIO: f32 = 0.94;
const INNER_GROOVE_RADIUS_RATIO: f32 = 0.28;
const MAX_SPIRAL_SEGMENTS_TOTAL: usize = 720;
const MAX_SEGMENTS_PER_BAND: usize = 48;
const MIN_SEGMENTS_PER_BAND: usize = 6;
const GUIDE_SPIRAL_SEGMENTS: usize = 72;
const GUIDE_SPIRAL_TURNS: f32 = 4.0;
const RESERVED_CHART_PRIMITIVES: usize = 20;

fn clamp_norm(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn command_primitive_cost(cmd: &Draw2dCommand) -> usize {
    match cmd {
        Draw2dCommand::Polyline { points, closed, .. } => {
            if points.len() < 2 {
                0
            } else {
                points.len() - 1 + usize::from(*closed && points.len() >= 3)
            }
        }
        _ => 1,
    }
}

fn push_cmd(
    commands: &mut Vec<Draw2dCommand>,
    used: &mut usize,
    cmd: Draw2dCommand,
) -> Result<(), SpiralViewError> {
    let cost = command_primitive_cost(&cmd);
    let next = used.saturating_add(cost);
    if next > GROOVE_SPIRAL_MAX_PRIMITIVES {
        return Err(SpiralViewError::PrimitiveBudgetExceeded {
            used: next,
            limit: GROOVE_SPIRAL_MAX_PRIMITIVES,
        });
    }
    *used = next;
    commands.push(cmd);
    Ok(())
}

fn side_matches(active_side_key: &str, target: &str) -> bool {
    active_side_key.trim().eq_ignore_ascii_case(target)
}

fn band_color(
    tokens: &StudioThemeTokens,
    band: &SpiralBandViewItem,
    index: usize,
    is_selected: bool,
) -> Draw2dColor {
    if is_selected {
        return tokens.accent.primary.to_draw2d();
    }
    let risk = clamp_norm(band.inner_risk_score);
    if risk >= HIGH_RISK_THRESHOLD {
        tokens.status.error.to_draw2d()
    } else if risk >= MEDIUM_RISK_THRESHOLD {
        tokens.status.warning.to_draw2d()
    } else {
        tokens.track_swatch(index).accent_bar_draw2d()
    }
}

fn spiral_point(center: Vec2, radius_px: f32, angle_rad: f32) -> Vec2 {
    Vec2::new(
        center.x + radius_px * angle_rad.cos(),
        center.y + radius_px * angle_rad.sin(),
    )
}

fn render_header(
    commands: &mut Vec<Draw2dCommand>,
    used: &mut usize,
    state: &VinylGrooveSpiralState,
    tokens: &StudioThemeTokens,
    width: f32,
) -> Result<(), SpiralViewError> {
    let header_h = HEADER_HEIGHT_PX.min(width.max(HEADER_HEIGHT_PX));
    push_cmd(
        commands,
        used,
        Draw2dCommand::rect(
            Rect::new(0.0, 0.0, width, header_h),
            tokens.timeline.ruler_bg.to_draw2d(),
        )
        .with_stroke(Draw2dColor::Token(Token::NONE), 0.0),
    )?;
    push_cmd(
        commands,
        used,
        Draw2dCommand::line(
            Vec2::new(0.0, header_h),
            Vec2::new(width, header_h),
            tokens.border.divider.to_draw2d(),
            1.0,
        ),
    )?;
    let title_w = (width * 0.44).max(80.0);
    push_cmd(
        commands,
        used,
        Draw2dCommand::text(
            Rect::new(PADDING_PX, 6.0, title_w, header_h - 12.0),
            copy_for(GrooveSpiralCopyKey::PanelTitle),
            13.0,
            tokens.text.primary.to_draw2d(),
        ),
    )?;

    let pill_w = 44.0;
    let pill_h = 20.0;
    let pill_y = (header_h - pill_h) * 0.5;
    let pill_gap = 6.0;
    let side_a_x = (PADDING_PX + title_w + 8.0).min((width - pill_w * 2.0 - pill_gap - PADDING_PX).max(PADDING_PX));
    let side_b_x = side_a_x + pill_w + pill_gap;

    for (target, key, x) in [
        ("A", GrooveSpiralCopyKey::SideALabel, side_a_x),
        ("B", GrooveSpiralCopyKey::SideBLabel, side_b_x),
    ] {
        let active = side_matches(&state.active_side_key, target);
        let fill = if active {
            tokens.accent.selection_fill.to_draw2d()
        } else {
            tokens.surface.card.to_draw2d()
        };
        let stroke = if active {
            tokens.accent.selection_border.to_draw2d()
        } else {
            Draw2dColor::Token(Token::NONE)
        };
        let stroke_w = if active { 1.0 } else { 0.0 };
        let text_color = if active {
            tokens.text.primary.to_draw2d()
        } else {
            tokens.text.secondary.to_draw2d()
        };
        push_cmd(
            commands,
            used,
            Draw2dCommand::rounded_rect(Rect::new(x, pill_y, pill_w, pill_h), [4.0; 4], fill)
                .with_stroke(stroke, stroke_w),
        )?;
        push_cmd(
            commands,
            used,
            Draw2dCommand::text(
                Rect::new(x + 6.0, pill_y, pill_w - 12.0, pill_h),
                copy_for(key),
                11.0,
                text_color,
            ),
        )?;
    }

    if state.has_capacity_warning && width >= 260.0 {
        let badge_w = 68.0;
        let badge_x = (width - PADDING_PX - badge_w).max(side_b_x + pill_w + 6.0);
        if badge_x + badge_w <= width {
            push_cmd(
                commands,
                used,
                Draw2dCommand::rounded_rect(
                    Rect::new(badge_x, pill_y, badge_w, pill_h),
                    [4.0; 4],
                    tokens.status.warning_soft.to_draw2d(),
                )
                .with_stroke(tokens.status.warning.to_draw2d(), 1.0),
            )?;
            push_cmd(
                commands,
                used,
                Draw2dCommand::text(
                    Rect::new(badge_x + 6.0, pill_y, badge_w - 12.0, pill_h),
                    copy_for(GrooveSpiralCopyKey::CapacityWarningBadge),
                    11.0,
                    tokens.status.warning.to_draw2d(),
                ),
            )?;
        }
    }

    Ok(())
}

fn render_spiral_disc(
    commands: &mut Vec<Draw2dCommand>,
    used: &mut usize,
    state: &VinylGrooveSpiralState,
    tokens: &StudioThemeTokens,
    area: Rect,
) -> Result<(), SpiralViewError> {
    let min_dim = area.width().min(area.height());
    if min_dim <= 4.0 {
        return Ok(());
    }
    let center = Vec2::new(
        area.origin.x + area.width() * 0.5,
        area.origin.y + area.height() * 0.5,
    );
    let disc_r = min_dim * 0.46;

    push_cmd(
        commands,
        used,
        Draw2dCommand::circle(center, disc_r, tokens.surface.canvas.to_draw2d())
            .with_stroke(tokens.border.strong.to_draw2d(), 1.5),
    )?;

    let outer_groove_r = disc_r * OUTER_GROOVE_RADIUS_RATIO;
    let inner_groove_r = disc_r * INNER_GROOVE_RADIUS_RATIO;
    let risk_ring_r = inner_groove_r + (outer_groove_r - inner_groove_r) * INNER_RISK_BAND_NORM;

    push_cmd(
        commands,
        used,
        Draw2dCommand::circle(center, risk_ring_r, tokens.status.error_soft.to_draw2d())
            .with_stroke(tokens.status.error.to_draw2d(), 1.0)
            .with_opacity(0.45),
    )?;

    let label_r = disc_r * LABEL_RADIUS_RATIO;
    push_cmd(
        commands,
        used,
        Draw2dCommand::circle(center, label_r, tokens.surface.card.to_draw2d())
            .with_stroke(tokens.border.subtle.to_draw2d(), 1.0),
    )?;

    let spindle_r = (disc_r * SPINDLE_RADIUS_RATIO).max(2.0);
    push_cmd(
        commands,
        used,
        Draw2dCommand::circle(center, spindle_r, tokens.surface.canvas.to_draw2d())
            .with_stroke(Draw2dColor::Token(Token::NONE), 0.0),
    )?;

    let bands = state.active_bands();
    let available = GROOVE_SPIRAL_MAX_PRIMITIVES
        .saturating_sub(*used)
        .saturating_sub(RESERVED_CHART_PRIMITIVES)
        .min(MAX_SPIRAL_SEGMENTS_TOTAL);

    if bands.is_empty() {
        let segs = GUIDE_SPIRAL_SEGMENTS.min(available);
        if segs >= 2 {
            let mut points = Vec::with_capacity(segs + 1);
            for step in 0..=segs {
                let t = step as f32 / segs as f32;
                let r = outer_groove_r + (inner_groove_r - outer_groove_r) * t;
                let angle = t * GUIDE_SPIRAL_TURNS * TAU;
                points.push(spiral_point(center, r, angle));
            }
            push_cmd(
                commands,
                used,
                Draw2dCommand::polyline(points, tokens.border.subtle.to_draw2d(), 1.0, false)
                    .with_opacity(0.65),
            )?;
        }
        return Ok(());
    }

    let max_bands = (available / MIN_SEGMENTS_PER_BAND).max(1);
    let draw_count = bands.len().min(max_bands);
    let segs_per_band = (available / draw_count).clamp(2, MAX_SEGMENTS_PER_BAND);
    let groove_span = outer_groove_r - inner_groove_r;

    for (idx, band) in bands.iter().take(draw_count).enumerate() {
        let remaining_now = GROOVE_SPIRAL_MAX_PRIMITIVES
            .saturating_sub(*used)
            .saturating_sub(RESERVED_CHART_PRIMITIVES);
        if remaining_now < 2 {
            break;
        }
        let segs = segs_per_band.min(remaining_now);
        let r0_norm = clamp_norm(band.start_radius_norm);
        let r1_norm = clamp_norm(band.end_radius_norm);
        let r_start = inner_groove_r + groove_span * r0_norm.max(r1_norm);
        let r_end = inner_groove_r + groove_span * r0_norm.min(r1_norm);
        let is_selected = state
            .selected_track_id
            .as_deref()
            .is_some_and(|sel| sel == band.track_id);
        let color = band_color(tokens, band, idx, is_selected);
        let line_w = if is_selected { 2.2 } else { 1.4 };
        let turns = 1.2 + clamp_norm(band.pitch_lpi_norm) * 1.8;
        let phase_offset = (idx as f32) * 0.65;

        let mut points = Vec::with_capacity(segs + 1);
        for step in 0..=segs {
            let t = step as f32 / segs as f32;
            let r = r_start + (r_end - r_start) * t;
            let angle = phase_offset + t * turns * TAU;
            points.push(spiral_point(center, r, angle));
        }
        push_cmd(
            commands,
            used,
            Draw2dCommand::polyline(points, color, line_w, false),
        )?;
    }

    Ok(())
}

fn render_pitch_curve_panel(
    commands: &mut Vec<Draw2dCommand>,
    used: &mut usize,
    state: &VinylGrooveSpiralState,
    tokens: &StudioThemeTokens,
    area: Rect,
) -> Result<(), SpiralViewError> {
    if area.width() <= 16.0 || area.height() <= 16.0 {
        return Ok(());
    }
    push_cmd(
        commands,
        used,
        Draw2dCommand::rounded_rect(area, [6.0; 4], tokens.surface.card.to_draw2d())
            .with_stroke(tokens.border.subtle.to_draw2d(), 1.0),
    )?;

    let inner_pad = 10.0;
    let plot = Rect::new(
        area.origin.x + inner_pad,
        area.origin.y + inner_pad,
        (area.width() - inner_pad * 2.0).max(1.0),
        (area.height() - inner_pad * 2.0 - 16.0).max(1.0),
    );

    for step in 1..4 {
        let y = plot.origin.y + plot.height() * (step as f32 / 4.0);
        push_cmd(
            commands,
            used,
            Draw2dCommand::line(
                Vec2::new(plot.origin.x, y),
                Vec2::new(plot.origin.x + plot.width(), y),
                tokens.timeline.grid_beat.to_draw2d(),
                1.0,
            ),
        )?;
    }

    let bands = state.active_bands();
    if bands.is_empty() {
        return Ok(());
    }

    let mut curve_points = Vec::with_capacity(bands.len().min(64));
    let sample_limit = bands
        .len()
        .min(GROOVE_SPIRAL_MAX_PRIMITIVES.saturating_sub(*used).saturating_sub(8));
    if sample_limit == 0 {
        return Ok(());
    }

    for (idx, band) in bands.iter().take(sample_limit).enumerate() {
        let x_ratio = if sample_limit == 1 {
            0.5
        } else {
            idx as f32 / (sample_limit - 1) as f32
        };
        let pitch_norm = clamp_norm(band.pitch_lpi_norm);
        let x = plot.origin.x + plot.width() * x_ratio;
        let y = plot.origin.y + plot.height() * (1.0 - pitch_norm);
        curve_points.push(Vec2::new(x, y));

        if state
            .selected_track_id
            .as_deref()
            .is_some_and(|sel| sel == band.track_id)
        {
            push_cmd(
                commands,
                used,
                Draw2dCommand::line(
                    Vec2::new(x, plot.origin.y),
                    Vec2::new(x, plot.origin.y + plot.height()),
                    tokens.timeline.playhead.to_draw2d(),
                    1.2,
                ),
            )?;
        }
    }

    if curve_points.len() >= 2 {
        push_cmd(
            commands,
            used,
            Draw2dCommand::polyline(
                curve_points.clone(),
                tokens.waveform.envelope_line.to_draw2d(),
                1.6,
                false,
            ),
        )?;
    }

    let max_nodes = 16usize;
    let remaining_for_nodes = GROOVE_SPIRAL_MAX_PRIMITIVES.saturating_sub(*used).saturating_sub(6);
    let node_budget = max_nodes.min(remaining_for_nodes);
    for (idx, point) in curve_points.iter().take(node_budget).enumerate() {
        let risk = clamp_norm(bands[idx].inner_risk_score);
        let node_color = if risk >= HIGH_RISK_THRESHOLD {
            tokens.status.error.to_draw2d()
        } else {
            tokens.waveform.envelope_node.to_draw2d()
        };
        push_cmd(
            commands,
            used,
            Draw2dCommand::circle(*point, 3.0, node_color)
                .with_stroke(Draw2dColor::Token(Token::NONE), 0.0),
        )?;
    }

    let bar_y = area.origin.y + area.height() - 12.0;
    let bar_w = plot.width();
    push_cmd(
        commands,
        used,
        Draw2dCommand::rounded_rect(
            Rect::new(plot.origin.x, bar_y, bar_w, 5.0),
            [2.0; 4],
            tokens.acoustic_meter.track_bg.to_draw2d(),
        )
        .with_stroke(Draw2dColor::Token(Token::NONE), 0.0),
    )?;
    let util = state.clamped_utilization();
    if util > 0.0 {
        let util_color = if state.has_capacity_warning || util >= 0.92 {
            tokens.status.warning.to_draw2d()
        } else {
            tokens.accent.primary.to_draw2d()
        };
        push_cmd(
            commands,
            used,
            Draw2dCommand::rounded_rect(
                Rect::new(plot.origin.x, bar_y, (bar_w * util).max(2.0), 5.0),
                [2.0; 4],
                util_color,
            )
            .with_stroke(Draw2dColor::Token(Token::NONE), 0.0),
        )?;
    }

    Ok(())
}

fn render_legend(
    commands: &mut Vec<Draw2dCommand>,
    used: &mut usize,
    tokens: &StudioThemeTokens,
    width: f32,
    height: f32,
) -> Result<(), SpiralViewError> {
    let y = (height - LEGEND_HEIGHT_PX).max(0.0);
    let item_y = y + 6.0;
    push_cmd(
        commands,
        used,
        Draw2dCommand::rounded_rect(
            Rect::new(PADDING_PX, item_y + 2.0, 10.0, 8.0),
            [2.0; 4],
            tokens.status.error.to_draw2d(),
        )
        .with_stroke(Draw2dColor::Token(Token::NONE), 0.0),
    )?;
    push_cmd(
        commands,
        used,
        Draw2dCommand::text(
            Rect::new(PADDING_PX + 15.0, item_y, 110.0, 12.0),
            copy_for(GrooveSpiralCopyKey::InnerRiskLegend),
            11.0,
            tokens.text.secondary.to_draw2d(),
        ),
    )?;

    let second_x = (PADDING_PX + 132.0).min((width - 120.0).max(PADDING_PX));
    if second_x + 110.0 <= width {
        push_cmd(
            commands,
            used,
            Draw2dCommand::rounded_rect(
                Rect::new(second_x, item_y + 2.0, 10.0, 8.0),
                [2.0; 4],
                tokens.waveform.envelope_line.to_draw2d(),
            )
            .with_stroke(Draw2dColor::Token(Token::NONE), 0.0),
        )?;
        push_cmd(
            commands,
            used,
            Draw2dCommand::text(
                Rect::new(second_x + 15.0, item_y, 120.0, 12.0),
                copy_for(GrooveSpiralCopyKey::PitchCurveLegend),
                11.0,
                tokens.text.secondary.to_draw2d(),
            ),
        )?;
    }

    Ok(())
}

pub fn build_groove_spiral_draw_commands(
    state: &VinylGrooveSpiralState,
    theme_id: DawThemeId,
    viewport_width_px: f32,
    viewport_height_px: f32,
) -> Result<Vec<Draw2dCommand>, SpiralViewError> {
    if !viewport_width_px.is_finite()
        || !viewport_height_px.is_finite()
        || viewport_width_px <= 0.0
        || viewport_height_px <= 0.0
    {
        return Err(SpiralViewError::EmptyCanvas);
    }

    let tokens = StudioThemeTokens::for_theme(theme_id);
    let mut commands = Vec::with_capacity(64);
    let mut used = 0usize;

    push_cmd(
        &mut commands,
        &mut used,
        Draw2dCommand::rect(
            Rect::new(0.0, 0.0, viewport_width_px, viewport_height_px),
            tokens.surface.panel.to_draw2d(),
        )
        .with_stroke(Draw2dColor::Token(Token::NONE), 0.0),
    )?;

    render_header(&mut commands, &mut used, state, tokens, viewport_width_px)?;

    let body_top = HEADER_HEIGHT_PX + PADDING_PX;
    let body_bottom = (viewport_height_px - LEGEND_HEIGHT_PX - PADDING_PX).max(body_top);
    let body_h = (body_bottom - body_top).max(0.0);
    let body_w = (viewport_width_px - PADDING_PX * 2.0).max(0.0);

    if body_h > 8.0 && body_w > 8.0 {
        if body_w >= 420.0 {
            let spiral_w = body_w * 0.52;
            let curve_x = PADDING_PX + spiral_w + SECTION_GAP_PX;
            let curve_w = (body_w - spiral_w - SECTION_GAP_PX).max(1.0);
            render_spiral_disc(
                &mut commands,
                &mut used,
                state,
                tokens,
                Rect::new(PADDING_PX, body_top, spiral_w, body_h),
            )?;
            render_pitch_curve_panel(
                &mut commands,
                &mut used,
                state,
                tokens,
                Rect::new(curve_x, body_top, curve_w, body_h),
            )?;
        } else {
            let spiral_h = body_h * 0.58;
            let curve_y = body_top + spiral_h + SECTION_GAP_PX;
            let curve_h = (body_h - spiral_h - SECTION_GAP_PX).max(1.0);
            render_spiral_disc(
                &mut commands,
                &mut used,
                state,
                tokens,
                Rect::new(PADDING_PX, body_top, body_w, spiral_h),
            )?;
            render_pitch_curve_panel(
                &mut commands,
                &mut used,
                state,
                tokens,
                Rect::new(PADDING_PX, curve_y, body_w, curve_h),
            )?;
        }
    }

    if viewport_height_px >= HEADER_HEIGHT_PX + LEGEND_HEIGHT_PX {
        render_legend(
            &mut commands,
            &mut used,
            tokens,
            viewport_width_px,
            viewport_height_px,
        )?;
    }

    Ok(commands)
}
