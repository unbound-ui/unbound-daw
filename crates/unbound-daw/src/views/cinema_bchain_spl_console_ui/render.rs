use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::cinema_bchain_spl_console_ui::copy::{
    COPY_CHANNEL_OK, COPY_CHANNEL_WARN, COPY_EMPTY_STRIPS, COPY_LFE_BADGE, COPY_MEASURED_LABEL,
    COPY_NOISE_IDLE, COPY_NOISE_OFF, COPY_NOISE_ON, COPY_REF_SCREEN_VALUE,
    COPY_REF_SURROUND_VALUE, COPY_TRIM_LABEL, COPY_UNIT_DB_OFFSET, COPY_UNIT_DBC, COPY_UNIT_MS,
    lookup_copy,
};
use crate::views::cinema_bchain_spl_console_ui::state::{
    CinemaBChainSplConsoleState, CinemaSplChannelStripVm, MAX_CINEMA_SPL_STRIPS, MAX_TRIM_DB,
    MIN_TRIM_DB,
};
use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};

pub const CINEMA_SPL_CONSOLE_DRAW2D_BUDGET: usize = 950;
pub const CINEMA_BCHAIN_COMBINED_DRAW2D_BUDGET: usize = 2100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CinemaSplConsoleRenderStats {
    pub primitive_count: usize,
    pub rendered_strips: usize,
    pub within_budget: bool,
}

const fn transparent_color() -> Draw2dColor {
    Draw2dColor::Token(Token::NONE)
}

fn sanitize_dim(value: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        0.0
    }
}

fn norm_spl(spl_dbc: f32, is_lfe: bool) -> f32 {
    if !spl_dbc.is_finite() {
        return 0.0;
    }
    let (low, high) = if is_lfe { (75.0, 105.0) } else { (65.0, 95.0) };
    ((spl_dbc - low) / (high - low)).clamp(0.0, 1.0)
}

fn norm_trim(trim_db: f32) -> f32 {
    if !trim_db.is_finite() {
        return 0.5;
    }
    ((trim_db - MIN_TRIM_DB) / (MAX_TRIM_DB - MIN_TRIM_DB)).clamp(0.0, 1.0)
}

fn norm_delay(delay_ms: f32) -> f32 {
    if !delay_ms.is_finite() {
        return 0.0;
    }
    (delay_ms / 100.0).clamp(0.0, 1.0)
}

fn push_kpi_card(
    cmds: &mut Vec<Draw2dCommand>,
    tokens: &StudioThemeTokens,
    rect: Rect,
    label: &str,
    value: &str,
    accent: Draw2dColor,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: tokens.surface.card.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(
            rect.origin.x + 1.0,
            rect.origin.y + 6.0,
            3.0,
            (rect.size.y - 12.0).max(0.0),
        ),
        fill: accent,
        stroke: transparent_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 10.0,
            rect.origin.y + 6.0,
            (rect.size.x - 16.0).max(0.0),
            14.0,
        ),
        label,
        10.0,
        tokens.text.secondary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 10.0,
            rect.origin.y + 22.0,
            (rect.size.x - 16.0).max(0.0),
            18.0,
        ),
        value,
        12.0,
        tokens.text.primary.to_draw2d(),
    ));
}

fn push_action_button(
    cmds: &mut Vec<Draw2dCommand>,
    tokens: &StudioThemeTokens,
    rect: Rect,
    label: &str,
    emphasized: bool,
) {
    let fill = if emphasized {
        tokens.accent.selection_fill.to_draw2d()
    } else {
        tokens.surface.card.to_draw2d()
    };
    let stroke = if emphasized {
        tokens.accent.primary.to_draw2d()
    } else {
        tokens.border.control_border.to_draw2d()
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill,
        stroke,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 8.0,
            rect.origin.y + 6.0,
            (rect.size.x - 16.0).max(0.0),
            16.0,
        ),
        label,
        11.0,
        tokens.text.primary.to_draw2d(),
    ));
}

fn push_channel_strip(
    cmds: &mut Vec<Draw2dCommand>,
    tokens: &StudioThemeTokens,
    rect: Rect,
    strip: &CinemaSplChannelStripVm,
    index: usize,
    selected: bool,
) {
    let swatch = tokens.track_swatch(index);
    let fill = if selected {
        tokens.accent.selection_fill.to_draw2d()
    } else {
        tokens.surface.card.to_draw2d()
    };
    let stroke = if selected {
        tokens.accent.selection_border.to_draw2d()
    } else if strip.noise_active {
        tokens.status.warning.to_draw2d()
    } else {
        tokens.border.subtle.to_draw2d()
    };

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill,
        stroke,
        stroke_width: if selected || strip.noise_active {
            1.5
        } else {
            1.0
        },
        opacity: 1.0,
    });

    let inner_x = rect.origin.x + 6.0;
    let inner_w = (rect.size.x - 12.0).max(0.0);

    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(inner_x, rect.origin.y + 6.0, inner_w, 4.0),
        fill: swatch.accent_bar_draw2d(),
        stroke: transparent_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(inner_x, rect.origin.y + 14.0, inner_w, 16.0),
        strip.channel_label_zh.as_str(),
        11.0,
        tokens.text.primary.to_draw2d(),
    ));

    let badge_color = if strip.compliant {
        tokens.status.success.to_draw2d()
    } else {
        tokens.status.error.to_draw2d()
    };
    let badge_text = if strip.is_lfe {
        COPY_LFE_BADGE
    } else if strip.compliant {
        COPY_CHANNEL_OK
    } else {
        COPY_CHANNEL_WARN
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(inner_x, rect.origin.y + 32.0, inner_w, 16.0),
        radii: [4.0; 4],
        fill: tokens.surface.overlay.to_draw2d(),
        stroke: badge_color,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            inner_x + 4.0,
            rect.origin.y + 34.0,
            (inner_w - 8.0).max(0.0),
            12.0,
        ),
        badge_text,
        9.5,
        badge_color,
    ));

    let meter_top = rect.origin.y + 56.0;
    let meter_h = (rect.size.y - 160.0).max(40.0);
    let meter_w = (inner_w * 0.42).clamp(12.0, 26.0);
    let meter_x = rect.origin.x + (rect.size.x - meter_w) * 0.5;
    let meter_rect = Rect::new(meter_x, meter_top, meter_w, meter_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: meter_rect,
        radii: [4.0; 4],
        fill: tokens.acoustic_meter.track_bg.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let measured_ratio = norm_spl(strip.measured_spl_dbc, strip.is_lfe);
    let fill_h = (meter_h * measured_ratio).max(2.0);
    let bar_color = if !strip.compliant {
        tokens.acoustic_meter.red.to_draw2d()
    } else if strip.is_lfe {
        tokens.acoustic_meter.yellow.to_draw2d()
    } else {
        tokens.acoustic_meter.green.to_draw2d()
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            meter_x + 2.0,
            meter_top + meter_h - fill_h,
            (meter_w - 4.0).max(0.0),
            fill_h,
        ),
        radii: [2.0; 4],
        fill: bar_color,
        stroke: transparent_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let target_ratio = norm_spl(strip.target_spl_dbc, strip.is_lfe);
    let target_y = meter_top + meter_h * (1.0 - target_ratio);
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(meter_x - 4.0, target_y),
        end: Vec2::new(meter_x + meter_w + 4.0, target_y),
        color: tokens.acoustic_meter.peak_hold.to_draw2d(),
        width: 2.0,
        opacity: 1.0,
    });

    let readout_y = meter_top + meter_h + 6.0;
    let measured_text = format!("{:.1}", strip.measured_spl_dbc);
    cmds.push(Draw2dCommand::text(
        Rect::new(inner_x, readout_y, inner_w, 14.0),
        measured_text,
        10.5,
        tokens.text.primary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(inner_x, readout_y + 13.0, inner_w, 12.0),
        COPY_MEASURED_LABEL,
        8.5,
        tokens.text.secondary.to_draw2d(),
    ));

    let trim_y = readout_y + 29.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(inner_x, trim_y, inner_w, 12.0),
        COPY_TRIM_LABEL,
        8.5,
        tokens.text.secondary.to_draw2d(),
    ));
    let trim_track = Rect::new(inner_x, trim_y + 14.0, inner_w, 6.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: trim_track,
        radii: [3.0; 4],
        fill: tokens.acoustic_meter.segment_off.to_draw2d(),
        stroke: transparent_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    let trim_ratio = norm_trim(strip.trim_db);
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(
            trim_track.origin.x + trim_track.size.x * trim_ratio,
            trim_track.origin.y + 3.0,
        ),
        radius: 4.0,
        fill: tokens.accent.primary.to_draw2d(),
        stroke: tokens.border.strong.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let trim_text = format!("{:+.1}{COPY_UNIT_DB_OFFSET}", strip.trim_db);
    cmds.push(Draw2dCommand::text(
        Rect::new(inner_x, trim_y + 22.0, inner_w, 12.0),
        trim_text,
        9.0,
        tokens.text.primary.to_draw2d(),
    ));

    let delay_y = trim_y + 38.0;
    let delay_track = Rect::new(inner_x, delay_y, inner_w, 5.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: delay_track,
        radii: [2.5; 4],
        fill: tokens.acoustic_meter.track_bg.to_draw2d(),
        stroke: transparent_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    let delay_fill_w = (delay_track.size.x * norm_delay(strip.total_delay_ms)).max(2.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(delay_track.origin.x, delay_track.origin.y, delay_fill_w, 5.0),
        radii: [2.5; 4],
        fill: tokens.timeline.playhead.to_draw2d(),
        stroke: transparent_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    let delay_text = format!("{:.1}{COPY_UNIT_MS}", strip.total_delay_ms);
    cmds.push(Draw2dCommand::text(
        Rect::new(inner_x, delay_y + 7.0, inner_w, 12.0),
        delay_text,
        9.0,
        tokens.text.secondary.to_draw2d(),
    ));

    let noise_btn_y = rect.origin.y + rect.size.y - 26.0;
    let noise_fill = if strip.noise_active {
        tokens.status.warning_soft.to_draw2d()
    } else {
        tokens.surface.panel.to_draw2d()
    };
    let noise_stroke = if strip.noise_active {
        tokens.status.warning.to_draw2d()
    } else {
        tokens.border.control_border.to_draw2d()
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(inner_x, noise_btn_y, inner_w, 20.0),
        radii: [4.0; 4],
        fill: noise_fill,
        stroke: noise_stroke,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(inner_x + 3.0, noise_btn_y + 4.0, (inner_w - 6.0).max(0.0), 12.0),
        if strip.noise_active {
            COPY_NOISE_ON
        } else {
            COPY_NOISE_OFF
        },
        9.0,
        if strip.noise_active {
            tokens.status.warning.to_draw2d()
        } else {
            tokens.text.secondary.to_draw2d()
        },
    ));
}

#[must_use]
pub fn build_cinema_bchain_spl_console_commands(
    state: &CinemaBChainSplConsoleState,
    theme_id: DawThemeId,
    viewport_w: f32,
    viewport_h: f32,
) -> (Vec<Draw2dCommand>, CinemaSplConsoleRenderStats) {
    let w = sanitize_dim(viewport_w);
    let h = sanitize_dim(viewport_h);
    if w < 1.0 || h < 1.0 {
        return (
            Vec::new(),
            CinemaSplConsoleRenderStats {
                primitive_count: 0,
                rendered_strips: 0,
                within_budget: true,
            },
        );
    }

    let tokens = StudioThemeTokens::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(384);

    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, w, h),
        fill: tokens.surface.canvas.to_draw2d(),
        stroke: transparent_color(),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let pad = 12.0;
    let content_w = (w - pad * 2.0).max(0.0);
    let header_rect = Rect::new(pad, pad, content_w, 46.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: header_rect,
        radii: [8.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(pad + 12.0, pad + 8.0, (content_w * 0.55).max(0.0), 18.0),
        lookup_copy("panel_title"),
        14.0,
        tokens.text.primary.to_draw2d(),
    ));
    let subtitle = format!(
        "{} {} · {}：{}",
        state.theater_name,
        state.hall_number,
        lookup_copy("layout_label"),
        state.layout_label_zh
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(pad + 12.0, pad + 26.0, (content_w * 0.65).max(0.0), 14.0),
        subtitle,
        10.5,
        tokens.text.secondary.to_draw2d(),
    ));

    let badge_w = 96.0;
    let badge_rect = Rect::new((w - pad - badge_w - 10.0).max(pad), pad + 11.0, badge_w, 24.0);
    let badge_color = if state.certified_pass {
        tokens.status.success.to_draw2d()
    } else {
        tokens.status.error.to_draw2d()
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: badge_rect,
        radii: [12.0; 4],
        fill: tokens.surface.overlay.to_draw2d(),
        stroke: badge_color,
        stroke_width: 1.2,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            badge_rect.origin.x + 16.0,
            badge_rect.origin.y + 5.0,
            badge_w - 24.0,
            14.0,
        ),
        if state.certified_pass {
            lookup_copy("badge_pass")
        } else {
            lookup_copy("badge_fail")
        },
        11.0,
        badge_color,
    ));

    let kpi_y = pad + 56.0;
    let kpi_gap = 8.0;
    let kpi_count = 4usize;
    let kpi_w = ((content_w - kpi_gap * (kpi_count as f32 - 1.0)) / kpi_count as f32).max(0.0);
    let lfe_value = format!("{:+.1} {COPY_UNIT_DB_OFFSET}", state.lfe_inband_offset_db);
    let spread_value = format!("{:.1} {COPY_UNIT_DBC}", state.seat_spread_db);
    let noise_status = match state
        .active_noise_channel
        .and_then(|idx| state.strips.get(idx))
    {
        Some(strip) => strip.channel_label_zh.clone(),
        None => COPY_NOISE_IDLE.to_string(),
    };
    let kpi_defs: [(&str, &str, Draw2dColor); 4] = [
        (
            lookup_copy("ref_screen_label"),
            COPY_REF_SCREEN_VALUE,
            tokens.acoustic_meter.green.to_draw2d(),
        ),
        (
            lookup_copy("ref_surround_label"),
            COPY_REF_SURROUND_VALUE,
            tokens.accent.primary.to_draw2d(),
        ),
        (
            lookup_copy("ref_lfe_label"),
            lfe_value.as_str(),
            tokens.acoustic_meter.yellow.to_draw2d(),
        ),
        (
            lookup_copy("seat_spread_label"),
            spread_value.as_str(),
            tokens.timeline.playhead.to_draw2d(),
        ),
    ];
    for (idx, &(label, value, accent)) in kpi_defs.iter().enumerate() {
        let x = pad + idx as f32 * (kpi_w + kpi_gap);
        push_kpi_card(
            &mut cmds,
            tokens,
            Rect::new(x, kpi_y, kpi_w, 46.0),
            label,
            value,
            accent,
        );
    }

    let action_y = kpi_y + 56.0;
    let btn_gap = 8.0;
    let btn_w = ((content_w - btn_gap * 2.0) / 3.0).min(190.0).max(0.0);
    push_action_button(
        &mut cmds,
        tokens,
        Rect::new(pad, action_y, btn_w, 28.0),
        lookup_copy("action_next_channel_noise"),
        state.active_noise_channel.is_some(),
    );
    push_action_button(
        &mut cmds,
        tokens,
        Rect::new(pad + btn_w + btn_gap, action_y, btn_w, 28.0),
        lookup_copy("action_stop_noise"),
        false,
    );
    push_action_button(
        &mut cmds,
        tokens,
        Rect::new(pad + (btn_w + btn_gap) * 2.0, action_y, btn_w, 28.0),
        lookup_copy("action_export_cert"),
        true,
    );

    let noise_readout_x = pad + (btn_w + btn_gap) * 3.0 + 4.0;
    let noise_readout_w = (w - pad - noise_readout_x).max(0.0);
    if noise_readout_w > 60.0 {
        let noise_text = format!("{}：{}", lookup_copy("noise_gen_label"), noise_status);
        cmds.push(Draw2dCommand::text(
            Rect::new(noise_readout_x, action_y + 6.0, noise_readout_w, 16.0),
            noise_text,
            10.5,
            tokens.text.secondary.to_draw2d(),
        ));
    }

    let body_y = action_y + 38.0;
    let footer_h = 26.0;
    let body_h = (h - body_y - footer_h - pad).max(0.0);
    let body_rect = Rect::new(pad, body_y, content_w, body_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: body_rect,
        radii: [8.0; 4],
        fill: tokens.surface.panel.to_draw2d(),
        stroke: tokens.border.subtle.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let strip_count = state.strips.len().min(MAX_CINEMA_SPL_STRIPS);
    if strip_count == 0 {
        cmds.push(Draw2dCommand::text(
            Rect::new(pad + 16.0, body_y + 20.0, (content_w - 32.0).max(0.0), 18.0),
            COPY_EMPTY_STRIPS,
            12.0,
            tokens.text.secondary.to_draw2d(),
        ));
    } else if body_h > 40.0 {
        let inner_pad = 8.0;
        let gap = 6.0;
        let avail_w = (content_w - inner_pad * 2.0 - gap * (strip_count as f32 - 1.0)).max(0.0);
        let strip_w = avail_w / strip_count as f32;
        let strip_h = (body_h - inner_pad * 2.0).max(0.0);
        for (idx, strip) in state.strips.iter().take(strip_count).enumerate() {
            let sx = pad + inner_pad + idx as f32 * (strip_w + gap);
            let sy = body_y + inner_pad;
            push_channel_strip(
                &mut cmds,
                tokens,
                Rect::new(sx, sy, strip_w, strip_h),
                strip,
                idx,
                state.selected_channel == Some(idx),
            );
        }
    }

    let footer_y = h - pad - footer_h;
    cmds.push(Draw2dCommand::text(
        Rect::new(pad + 8.0, footer_y + 6.0, content_w - 16.0, 14.0),
        format!(
            "{} · {}：85.0 / 82.0 / +10.0 {COPY_UNIT_DB_OFFSET}",
            lookup_copy("haas_delay_label"),
            lookup_copy("ref_lfe_label")
        ),
        10.0,
        tokens.text.secondary.to_draw2d(),
    ));

    let within_budget = cmds.len() <= CINEMA_SPL_CONSOLE_DRAW2D_BUDGET;
    cmds.truncate(CINEMA_SPL_CONSOLE_DRAW2D_BUDGET);
    let primitive_count = cmds.len();

    (
        cmds,
        CinemaSplConsoleRenderStats {
            primitive_count,
            rendered_strips: strip_count,
            within_budget,
        },
    )
}
