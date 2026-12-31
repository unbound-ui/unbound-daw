use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::aoip_clock_jitter_hud_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_CURRENT_POLICY, COPY_DRIFT_EMPTY, COPY_FOOTER_DEGRADED,
    COPY_FOOTER_FAULT, COPY_FOOTER_HEALTHY, COPY_HISTOGRAM_EMPTY, COPY_LABEL_GRANDMASTER,
    COPY_SECTION_DRIFT_CURVE, COPY_SECTION_JITTER_WATERMARK, COPY_SECTION_LATENCY_HISTOGRAM,
    COPY_SECTION_REDUNDANCY, COPY_VIEW_SUBTITLE, COPY_VIEW_TITLE, format_domain_zh,
    format_drift_range_zh, format_duplicate_merged_zh, format_jitter_depth_zh,
    format_link_state_zh, format_offset_ns_zh, format_packet_loss_zh,
};
use crate::views::aoip_clock_jitter_hud_ui::state::{
    AOIP_CLOCK_JITTER_HUD_PRIMITIVE_BUDGET, AoipClockJitterHudLayout, AoipClockJitterHudState,
    ClockJitterHudDrawBudget, MAX_VISIBLE_DRIFT_POINTS, MAX_VISIBLE_HISTOGRAM_BARS,
    PtpBadgeStatus, RedundancyControlAction, RedundancySwitchMode, format_ptp_status_zh,
};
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

pub const KEY_AOIP_CLOCK_JITTER_HUD_ROOT: u64 = canvas_key("daw_aoip_clock_jitter_hud_root");
pub const KEY_AOIP_CLOCK_JITTER_HUD_CANVAS: u64 = canvas_key("daw_aoip_clock_jitter_hud_canvas");

const NONE_STROKE: Draw2dColor = Draw2dColor::Token(Token::NONE);

#[must_use]
pub fn build_clock_jitter_hud_commands_with_budget(
    state: &AoipClockJitterHudState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> (Vec<Draw2dCommand>, ClockJitterHudDrawBudget) {
    let layout = AoipClockJitterHudLayout::compute(viewport_size);
    let tokens = StudioThemeTokens::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(256);

    push_header_and_metrics(&mut cmds, state, &layout, tokens);
    push_drift_curve_panel(&mut cmds, state, &layout, tokens);
    push_jitter_watermark_panel(&mut cmds, state, &layout, tokens);
    push_latency_histogram_panel(&mut cmds, state, &layout, tokens);
    push_redundancy_panel(&mut cmds, state, &layout, tokens);
    push_footer(&mut cmds, state, &layout, tokens);

    cmds.truncate(AOIP_CLOCK_JITTER_HUD_PRIMITIVE_BUDGET);
    let budget = ClockJitterHudDrawBudget {
        max_primitives: AOIP_CLOCK_JITTER_HUD_PRIMITIVE_BUDGET,
        estimated_primitives: cmds.len(),
    };
    (cmds, budget)
}

#[must_use]
pub fn build_clock_jitter_hud_commands(
    state: &AoipClockJitterHudState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    build_clock_jitter_hud_commands_with_budget(state, viewport_size, theme_id).0
}

pub fn build_clock_jitter_hud_view(
    state: &AoipClockJitterHudState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
    view: &mut ViewBuilder<'_>,
) -> usize {
    let layout = AoipClockJitterHudLayout::compute(viewport_size);
    let tokens = StudioThemeTokens::for_theme(theme_id);
    let (cmds, budget) = build_clock_jitter_hud_commands_with_budget(state, viewport_size, theme_id);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_rect.size.x))
        .height(Dim::px(layout.root_rect.size.y))
        .fill_rgba(tokens.surface.canvas.to_rgba_array());

    view.container(KEY_AOIP_CLOCK_JITTER_HUD_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_AOIP_CLOCK_JITTER_HUD_CANVAS,
            Some(Vec2::new(layout.root_rect.size.x, layout.root_rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_AOIP_CLOCK_JITTER_HUD_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(
            KEY_AOIP_CLOCK_JITTER_HUD_CANVAS,
            Role::Group,
            COPY_ACC_CANVAS,
        );
    });

    budget.estimated_primitives
}

#[must_use]
pub fn handle_redundancy_click(
    _state: &AoipClockJitterHudState,
    viewport_size: Vec2,
    point: Vec2,
) -> Option<RedundancyControlAction> {
    let layout = AoipClockJitterHudLayout::compute(viewport_size);
    for (idx, rect) in layout.mode_button_rects.iter().enumerate() {
        if rect_contains(*rect, point.x, point.y)
            && let Some(mode) = RedundancySwitchMode::ALL.get(idx).copied()
        {
            return Some(RedundancyControlAction::SwitchMode(mode));
        }
    }
    None
}

fn push_header_and_metrics(
    cmds: &mut Vec<Draw2dCommand>,
    state: &AoipClockJitterHudState,
    layout: &AoipClockJitterHudLayout,
    tokens: &StudioThemeTokens,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.root_rect,
        radii: [0.0; 4],
        fill: tokens.surface.canvas.to_draw2d(),
        stroke: NONE_STROKE,
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.header_rect,
        radii: [8.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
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
        tokens.text.primary.to_draw2d(),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.header_rect.origin.x + 14.0,
            layout.header_rect.origin.y + 30.0,
            400.0,
            15.0,
        ),
        COPY_VIEW_SUBTITLE,
        9.5,
        tokens.text.secondary.to_draw2d(),
    ));

    let (badge_fill, badge_stroke) = status_badge_colors(state.ptp_status, tokens);
    let badge_w = 148.0;
    let badge_rect = Rect::new(
        layout.header_rect.origin.x + layout.header_rect.size.x - badge_w - 14.0,
        layout.header_rect.origin.y + 14.0,
        badge_w,
        26.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: badge_rect,
        radii: [6.0; 4],
        fill: badge_fill,
        stroke: badge_stroke,
        stroke_width: 1.1,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            badge_rect.origin.x + 10.0,
            badge_rect.origin.y + 6.0,
            badge_rect.size.x - 20.0,
            14.0,
        ),
        format!(
            "{} · {}",
            format_domain_zh(state.ptp_domain),
            format_ptp_status_zh(state.ptp_status)
        ),
        9.5,
        tokens.text.primary.to_draw2d(),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.metrics_rect,
        radii: [6.0; 4],
        fill: tokens.surface.card.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let col_w = (layout.metrics_rect.size.x - 24.0) / 4.0;
    let metric_y = layout.metrics_rect.origin.y + 13.0;
    let gm_text = format!("{COPY_LABEL_GRANDMASTER} {}", state.grandmaster_label);
    let offset_text = format_offset_ns_zh(state.offset_ns);
    let loss_text = format_packet_loss_zh(state.packet_loss_permille);
    let merged_text = format_duplicate_merged_zh(state.duplicate_merged_count);

    let items = [gm_text, offset_text, loss_text, merged_text];
    for (idx, text) in items.iter().enumerate() {
        let color = if idx == 2 && state.packet_loss_permille >= 10 {
            tokens.status.error.to_draw2d()
        } else if idx == 2 && state.packet_loss_permille > 0 {
            tokens.status.warning.to_draw2d()
        } else {
            tokens.text.primary.to_draw2d()
        };
        cmds.push(Draw2dCommand::text(
            Rect::new(
                layout.metrics_rect.origin.x + 12.0 + idx as f32 * col_w,
                metric_y,
                (col_w - 8.0).max(40.0),
                16.0,
            ),
            text.clone(),
            9.5,
            color,
        ));
    }
}

fn push_drift_curve_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &AoipClockJitterHudState,
    layout: &AoipClockJitterHudLayout,
    tokens: &StudioThemeTokens,
) {
    let rect = layout.drift_panel_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 8.0, 220.0, 16.0),
        COPY_SECTION_DRIFT_CURVE,
        11.0,
        tokens.text.primary.to_draw2d(),
    ));

    let chart_rect = Rect::new(
        rect.origin.x + 14.0,
        rect.origin.y + 30.0,
        (rect.size.x - 28.0).max(80.0),
        (rect.size.y - 44.0).max(48.0),
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: chart_rect,
        radii: [5.0; 4],
        fill: tokens.surface.canvas.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 0.8,
        opacity: 1.0,
    });

    for step in 1..4 {
        let gy = chart_rect.origin.y + chart_rect.size.y * (step as f32 / 4.0);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(chart_rect.origin.x, gy),
            end: Vec2::new(chart_rect.origin.x + chart_rect.size.x, gy),
            color: if step == 2 {
                tokens.border.strong.to_draw2d()
            } else {
                tokens.border.divider.to_draw2d()
            },
            width: if step == 2 { 1.1 } else { 0.7 },
            opacity: 0.9,
        });
    }

    if state.drift_history_ppb.is_empty() {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                chart_rect.origin.x + 12.0,
                chart_rect.origin.y + chart_rect.size.y * 0.5 - 8.0,
                200.0,
                16.0,
            ),
            COPY_DRIFT_EMPTY,
            9.5,
            tokens.text.disabled.to_draw2d(),
        ));
        return;
    }

    let start_idx = state
        .drift_history_ppb
        .len()
        .saturating_sub(MAX_VISIBLE_DRIFT_POINTS);
    let visible = &state.drift_history_ppb[start_idx..];

    let mut min_ppb = i32::MAX;
    let mut max_ppb = i32::MIN;
    let mut abs_max: i32 = 10;
    for &sample in visible {
        if sample < min_ppb {
            min_ppb = sample;
        }
        if sample > max_ppb {
            max_ppb = sample;
        }
        let abs_val = sample.saturating_abs();
        if abs_val > abs_max {
            abs_max = abs_val;
        }
    }

    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.size.x - 240.0,
            rect.origin.y + 8.0,
            226.0,
            16.0,
        ),
        format_drift_range_zh(min_ppb, max_ppb),
        9.0,
        tokens.text.secondary.to_draw2d(),
    ));

    let denom = (abs_max as f32).max(1.0);
    let pad_x = 10.0;
    let pad_y = 10.0;
    let usable_w = (chart_rect.size.x - pad_x * 2.0).max(10.0);
    let usable_h = (chart_rect.size.y - pad_y * 2.0).max(10.0);
    let center_y = chart_rect.origin.y + pad_y + usable_h * 0.5;
    let step_x = if visible.len() > 1 {
        usable_w / (visible.len() - 1) as f32
    } else {
        0.0
    };

    let curve_color = match state.ptp_status {
        PtpBadgeStatus::Locked => tokens.status.success.to_draw2d(),
        PtpBadgeStatus::Acquiring | PtpBadgeStatus::Holdover => tokens.status.warning.to_draw2d(),
        PtpBadgeStatus::FreeRun => tokens.accent.primary.to_draw2d(),
        PtpBadgeStatus::Fault => tokens.status.error.to_draw2d(),
    };

    let mut prev_pt: Option<Vec2> = None;
    for (idx, &sample) in visible.iter().enumerate() {
        let norm = (sample as f32 / denom).clamp(-1.0, 1.0);
        let px = if visible.len() > 1 {
            chart_rect.origin.x + pad_x + idx as f32 * step_x
        } else {
            chart_rect.origin.x + chart_rect.size.x * 0.5
        };
        let py = center_y - norm * (usable_h * 0.45);
        let pt = Vec2::new(px, py);

        if let Some(prev) = prev_pt {
            cmds.push(Draw2dCommand::Line {
                start: prev,
                end: pt,
                color: curve_color,
                width: 1.8,
                opacity: 1.0,
            });
        }
        cmds.push(Draw2dCommand::Circle {
            center: pt,
            radius: 2.2,
            fill: curve_color,
            stroke: NONE_STROKE,
            stroke_width: 0.0,
            opacity: 1.0,
        });
        prev_pt = Some(pt);
    }
}

fn push_jitter_watermark_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &AoipClockJitterHudState,
    layout: &AoipClockJitterHudLayout,
    tokens: &StudioThemeTokens,
) {
    let rect = layout.jitter_panel_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 8.0, 160.0, 16.0),
        COPY_SECTION_JITTER_WATERMARK,
        11.0,
        tokens.text.primary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 12.0,
            rect.origin.y + rect.size.y - 20.0,
            (rect.size.x - 24.0).max(80.0),
            14.0,
        ),
        format_jitter_depth_zh(
            state.jitter_depth_packets,
            state.jitter_target_packets,
            state.jitter_max_packets,
        ),
        9.0,
        tokens.text.secondary.to_draw2d(),
    ));

    let bar_rect = Rect::new(
        rect.origin.x + 12.0,
        rect.origin.y + 30.0,
        (rect.size.x - 24.0).max(60.0),
        14.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: bar_rect,
        radii: [5.0; 4],
        fill: tokens.acoustic_meter.track_bg.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 0.8,
        opacity: 1.0,
    });

    let max_d = state.jitter_max_packets.max(1) as f32;
    let fill_ratio = (state.jitter_depth_packets as f32 / max_d).clamp(0.0, 1.0);
    let target_ratio = (state.jitter_target_packets as f32 / max_d).clamp(0.0, 1.0);

    let fill_color = if fill_ratio > 0.85 {
        tokens.acoustic_meter.red.to_draw2d()
    } else if fill_ratio > 0.65 || fill_ratio < 0.12 {
        tokens.acoustic_meter.yellow.to_draw2d()
    } else {
        tokens.acoustic_meter.green.to_draw2d()
    };

    if fill_ratio > 0.01 {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                bar_rect.origin.x + 1.0,
                bar_rect.origin.y + 1.0,
                ((bar_rect.size.x - 2.0) * fill_ratio).max(4.0),
                bar_rect.size.y - 2.0,
            ),
            radii: [4.0; 4],
            fill: fill_color,
            stroke: NONE_STROKE,
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    let marker_x = bar_rect.origin.x + bar_rect.size.x * target_ratio;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(marker_x, bar_rect.origin.y - 2.0),
        end: Vec2::new(marker_x, bar_rect.origin.y + bar_rect.size.y + 2.0),
        color: tokens.text.primary.to_draw2d(),
        width: 2.0,
        opacity: 1.0,
    });
}

fn push_latency_histogram_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &AoipClockJitterHudState,
    layout: &AoipClockJitterHudLayout,
    tokens: &StudioThemeTokens,
) {
    let rect = layout.histogram_panel_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 8.0, 200.0, 16.0),
        COPY_SECTION_LATENCY_HISTOGRAM,
        11.0,
        tokens.text.primary.to_draw2d(),
    ));

    let plot_rect = Rect::new(
        rect.origin.x + 12.0,
        rect.origin.y + 28.0,
        (rect.size.x - 24.0).max(60.0),
        (rect.size.y - 42.0).max(36.0),
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot_rect,
        radii: [5.0; 4],
        fill: tokens.surface.canvas.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 0.7,
        opacity: 1.0,
    });

    if state.latency_histogram.is_empty() {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                plot_rect.origin.x + 12.0,
                plot_rect.origin.y + plot_rect.size.y * 0.5 - 8.0,
                180.0,
                16.0,
            ),
            COPY_HISTOGRAM_EMPTY,
            9.0,
            tokens.text.disabled.to_draw2d(),
        ));
        return;
    }

    let count = state.latency_histogram.len().min(MAX_VISIBLE_HISTOGRAM_BARS);
    let visible = &state.latency_histogram[..count];
    let mut max_count = 1u32;
    for bar in visible {
        if bar.count > max_count {
            max_count = bar.count;
        }
    }

    let gap = 6.0;
    let bar_w = ((plot_rect.size.x - gap * (count as f32 + 1.0)) / count as f32).max(12.0);
    let max_bar_h = (plot_rect.size.y - 24.0).max(12.0);
    let base_y = plot_rect.origin.y + plot_rect.size.y - 16.0;

    for (idx, bar) in visible.iter().enumerate() {
        let ratio = (bar.count as f32 / max_count as f32).clamp(0.0, 1.0);
        let bh = (ratio * max_bar_h).max(2.0);
        let bx = plot_rect.origin.x + gap + idx as f32 * (bar_w + gap);
        let bar_fill = if idx >= count.saturating_sub(1) && ratio > 0.2 {
            tokens.status.warning.to_draw2d()
        } else {
            tokens.accent.primary.to_draw2d()
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(bx, base_y - bh, bar_w, bh),
            radii: [3.0; 4],
            fill: bar_fill,
            stroke: NONE_STROKE,
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(bx, base_y + 2.0, bar_w, 12.0),
            bar.bucket_label_ms,
            8.0,
            tokens.text.secondary.to_draw2d(),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(bx, (base_y - bh - 12.0).max(plot_rect.origin.y + 1.0), bar_w, 11.0),
            format!("{}", bar.count),
            7.5,
            tokens.text.primary.to_draw2d(),
        ));
    }
}

fn push_redundancy_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &AoipClockJitterHudState,
    layout: &AoipClockJitterHudLayout,
    tokens: &StudioThemeTokens,
) {
    let rect = layout.redundancy_panel_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 8.0, 180.0, 16.0),
        COPY_SECTION_REDUNDANCY,
        11.0,
        tokens.text.primary.to_draw2d(),
    ));

    let lamp_w = ((rect.size.x - 32.0) * 0.5).max(70.0);
    let lamp_y = rect.origin.y + 30.0;
    push_link_lamp(
        cmds,
        Rect::new(rect.origin.x + 12.0, lamp_y, lamp_w, 24.0),
        format_link_state_zh(true, state.primary_link_up),
        state.primary_link_up,
        tokens,
    );
    push_link_lamp(
        cmds,
        Rect::new(rect.origin.x + 20.0 + lamp_w, lamp_y, lamp_w, 24.0),
        format_link_state_zh(false, state.secondary_link_up),
        state.secondary_link_up,
        tokens,
    );

    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 12.0,
            rect.origin.y + 60.0,
            (rect.size.x - 24.0).max(80.0),
            16.0,
        ),
        format!("{COPY_CURRENT_POLICY}：{}", state.failover_mode_label_zh),
        9.5,
        tokens.text.secondary.to_draw2d(),
    ));

    for (idx, mode) in RedundancySwitchMode::ALL.iter().enumerate() {
        let btn_rect = layout.mode_button_rects[idx];
        let active = state.failover_mode_label_zh == mode.label_zh();
        cmds.push(Draw2dCommand::RoundedRect {
            rect: btn_rect,
            radii: [5.0; 4],
            fill: if active {
                tokens.accent.primary.to_draw2d()
            } else {
                tokens.surface.card.to_draw2d()
            },
            stroke: if active {
                tokens.border.focus_ring.to_draw2d()
            } else {
                tokens.border.control_border.to_draw2d()
            },
            stroke_width: if active { 1.2 } else { 0.9 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                btn_rect.origin.x + 10.0,
                btn_rect.origin.y + (btn_rect.size.y - 14.0) * 0.5,
                (btn_rect.size.x - 20.0).max(40.0),
                14.0,
            ),
            mode.label_zh(),
            9.5,
            if active {
                tokens.text.on_accent.to_draw2d()
            } else {
                tokens.text.primary.to_draw2d()
            },
        ));
    }
}

fn push_link_lamp(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    up: bool,
    tokens: &StudioThemeTokens,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill: if up {
            tokens.status.success_soft.to_draw2d()
        } else {
            tokens.status.error_soft.to_draw2d()
        },
        stroke: if up {
            tokens.status.success.to_draw2d()
        } else {
            tokens.status.error.to_draw2d()
        },
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(rect.origin.x + 11.0, rect.origin.y + rect.size.y * 0.5),
        radius: 3.5,
        fill: if up {
            tokens.status.success.to_draw2d()
        } else {
            tokens.status.error.to_draw2d()
        },
        stroke: NONE_STROKE,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 20.0,
            rect.origin.y + 5.0,
            (rect.size.x - 24.0).max(20.0),
            14.0,
        ),
        label,
        8.5,
        tokens.text.primary.to_draw2d(),
    ));
}

fn push_footer(
    cmds: &mut Vec<Draw2dCommand>,
    state: &AoipClockJitterHudState,
    layout: &AoipClockJitterHudLayout,
    tokens: &StudioThemeTokens,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.footer_rect,
        radii: [6.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let footer_text = if state.ptp_status == PtpBadgeStatus::Fault
        || (!state.primary_link_up && !state.secondary_link_up)
    {
        COPY_FOOTER_FAULT
    } else if state.ptp_status != PtpBadgeStatus::Locked
        || !state.primary_link_up
        || !state.secondary_link_up
        || state.packet_loss_permille > 0
    {
        COPY_FOOTER_DEGRADED
    } else {
        COPY_FOOTER_HEALTHY
    };

    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.footer_rect.origin.x + 12.0,
            layout.footer_rect.origin.y + 8.0,
            (layout.footer_rect.size.x - 24.0).max(80.0),
            14.0,
        ),
        footer_text,
        9.0,
        tokens.text.secondary.to_draw2d(),
    ));
}

fn status_badge_colors(
    status: PtpBadgeStatus,
    tokens: &StudioThemeTokens,
) -> (Draw2dColor, Draw2dColor) {
    match status {
        PtpBadgeStatus::Locked => (
            tokens.status.success_soft.to_draw2d(),
            tokens.status.success.to_draw2d(),
        ),
        PtpBadgeStatus::Acquiring | PtpBadgeStatus::Holdover => (
            tokens.status.warning_soft.to_draw2d(),
            tokens.status.warning.to_draw2d(),
        ),
        PtpBadgeStatus::FreeRun => (
            tokens.accent.soft.to_draw2d(),
            tokens.accent.primary.to_draw2d(),
        ),
        PtpBadgeStatus::Fault => (
            tokens.status.error_soft.to_draw2d(),
            tokens.status.error.to_draw2d(),
        ),
    }
}

#[must_use]
fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}
