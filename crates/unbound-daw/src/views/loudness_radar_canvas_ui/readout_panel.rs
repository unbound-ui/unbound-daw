use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::loudness_radar_canvas_ui::copy::{
    COPY_LATCH_BOTH_ALERT, COPY_LATCH_LOUDNESS_ALERT, COPY_LATCH_NORMAL, COPY_LATCH_PEAK_ALERT,
    COPY_READOUT_INTEGRATED, COPY_READOUT_LRA, COPY_READOUT_MOMENTARY, COPY_READOUT_PANEL_TITLE,
    COPY_READOUT_PHASE, COPY_READOUT_SHORT_TERM, COPY_READOUT_TRUE_PEAK, format_lra_readout,
    format_lufs_readout, format_phase_readout, format_phase_status_zh, format_true_peak_readout,
};
use crate::views::loudness_radar_canvas_ui::state::{
    LoudnessRadarCanvasLayout, LoudnessRadarCanvasState, READOUT_PANEL_MAX_PRIMITIVES,
    normalize_lufs,
};
use crate::views::loudness_radar_canvas_ui::theme_bridge::LoudnessRadarColors;

#[must_use]
pub fn push_readout_panel_commands(
    state: &LoudnessRadarCanvasState,
    layout: &LoudnessRadarCanvasLayout,
    colors: &LoudnessRadarColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let panel = layout.readout_panel_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: LoudnessRadarColors::draw2d(colors.panel_bg),
        stroke: LoudnessRadarColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 14.0, panel.origin.y + 10.0, 220.0, 18.0),
        COPY_READOUT_PANEL_TITLE,
        13.0,
        LoudnessRadarColors::draw2d(colors.text_primary),
    ));

    let r = state.readout;

    push_level_card(
        cmds,
        layout.readout_card_rects[0],
        COPY_READOUT_MOMENTARY,
        format_lufs_readout(r.momentary_lufs),
        normalize_lufs(r.momentary_lufs),
        colors.curve_momentary,
        false,
        colors,
    );

    push_level_card(
        cmds,
        layout.readout_card_rects[1],
        COPY_READOUT_SHORT_TERM,
        format_lufs_readout(r.short_term_lufs),
        normalize_lufs(r.short_term_lufs),
        colors.curve_short_term,
        r.short_term_lufs > r.target_lufs + r.comfort_band_half_lu,
        colors,
    );

    push_level_card(
        cmds,
        layout.readout_card_rects[2],
        COPY_READOUT_INTEGRATED,
        format_lufs_readout(r.integrated_lufs),
        normalize_lufs(r.integrated_lufs),
        colors.curve_integrated,
        r.loudness_over_latched,
        colors,
    );

    let lra_norm = (r.loudness_range_lu.clamp(0.0, 20.0)) / 20.0;
    push_level_card(
        cmds,
        layout.readout_card_rects[3],
        COPY_READOUT_LRA,
        format_lra_readout(r.loudness_range_lu),
        lra_norm,
        colors.accent_primary,
        false,
        colors,
    );

    let tp_norm = ((r.true_peak_dbtp + 36.0) / 39.0).clamp(0.0, 1.0);
    push_level_card(
        cmds,
        layout.readout_card_rects[4],
        COPY_READOUT_TRUE_PEAK,
        format_true_peak_readout(r.true_peak_dbtp),
        tp_norm,
        if r.true_peak_latched {
            colors.status_error
        } else {
            colors.radar_warn
        },
        r.true_peak_latched,
        colors,
    );

    push_phase_card(
        cmds,
        layout.readout_card_rects[5],
        r.phase_correlation,
        colors,
    );

    let banner = layout.latch_banner_rect;
    let any_alert = r.true_peak_latched || r.loudness_over_latched;
    let banner_text = match (r.true_peak_latched, r.loudness_over_latched) {
        (true, true) => COPY_LATCH_BOTH_ALERT,
        (true, false) => COPY_LATCH_PEAK_ALERT,
        (false, true) => COPY_LATCH_LOUDNESS_ALERT,
        (false, false) => COPY_LATCH_NORMAL,
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: banner,
        radii: [6.0; 4],
        fill: LoudnessRadarColors::draw2d(if any_alert {
            colors.status_error_soft
        } else {
            colors.status_success_soft
        }),
        stroke: LoudnessRadarColors::draw2d(if any_alert {
            colors.status_error
        } else {
            colors.status_success
        }),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(
            banner.origin.x + 14.0,
            banner.origin.y + banner.size.y * 0.5,
        ),
        radius: 4.5,
        fill: LoudnessRadarColors::draw2d(if any_alert {
            colors.status_error
        } else {
            colors.status_success
        }),
        stroke: LoudnessRadarColors::draw2d(colors.panel_bg),
        stroke_width: 0.8,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            banner.origin.x + 26.0,
            banner.origin.y + 6.0,
            banner.size.x - 36.0,
            14.0,
        ),
        banner_text,
        10.0,
        LoudnessRadarColors::draw2d(colors.text_primary),
    ));

    let used = cmds.len().saturating_sub(start_len);
    if used > READOUT_PANEL_MAX_PRIMITIVES {
        cmds.truncate(start_len + READOUT_PANEL_MAX_PRIMITIVES);
        READOUT_PANEL_MAX_PRIMITIVES
    } else {
        used
    }
}

#[expect(clippy::too_many_arguments)]
fn push_level_card(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &'static str,
    value_text: String,
    fill_ratio: f32,
    bar_color: crate::views::studio_theme::palette::Rgba8,
    alert: bool,
    colors: &LoudnessRadarColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: LoudnessRadarColors::draw2d(if alert {
            colors.status_error_soft
        } else {
            colors.card_bg
        }),
        stroke: LoudnessRadarColors::draw2d(if alert {
            colors.status_error
        } else {
            colors.border_subtle
        }),
        stroke_width: if alert { 1.4 } else { 1.0 },
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 10.0,
            rect.origin.y + 8.0,
            rect.size.x - 20.0,
            14.0,
        ),
        label,
        10.5,
        LoudnessRadarColors::draw2d(colors.text_secondary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 10.0,
            rect.origin.y + 26.0,
            rect.size.x - 20.0,
            26.0,
        ),
        value_text,
        18.0,
        LoudnessRadarColors::draw2d(if alert {
            colors.status_error
        } else {
            colors.text_primary
        }),
    ));

    let bar_h = 6.0;
    let bar_rect = Rect::new(
        rect.origin.x + 10.0,
        rect.origin.y + rect.size.y - 14.0,
        (rect.size.x - 20.0).max(20.0),
        bar_h,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: bar_rect,
        radii: [3.0; 4],
        fill: LoudnessRadarColors::draw2d(colors.phase_track),
        stroke: LoudnessRadarColors::draw2d(colors.border_subtle),
        stroke_width: 0.5,
        opacity: 1.0,
    });

    let active_w = (bar_rect.size.x * fill_ratio.clamp(0.0, 1.0)).max(2.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(bar_rect.origin.x, bar_rect.origin.y, active_w, bar_h),
        radii: [3.0; 4],
        fill: LoudnessRadarColors::draw2d(bar_color),
        stroke: LoudnessRadarColors::draw2d(bar_color),
        stroke_width: 0.0,
        opacity: 1.0,
    });
}

fn push_phase_card(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    phase_correlation: f32,
    colors: &LoudnessRadarColors,
) {
    let clamped = if phase_correlation.is_finite() {
        phase_correlation.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    let alert = clamped < 0.0;

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: LoudnessRadarColors::draw2d(if alert {
            colors.status_warning_soft
        } else {
            colors.card_bg
        }),
        stroke: LoudnessRadarColors::draw2d(if alert {
            colors.status_warning
        } else {
            colors.border_subtle
        }),
        stroke_width: if alert { 1.3 } else { 1.0 },
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 10.0,
            rect.origin.y + 8.0,
            rect.size.x - 80.0,
            14.0,
        ),
        COPY_READOUT_PHASE,
        10.5,
        LoudnessRadarColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.size.x - 74.0,
            rect.origin.y + 8.0,
            64.0,
            14.0,
        ),
        format_phase_status_zh(clamped),
        9.5,
        LoudnessRadarColors::draw2d(if alert {
            colors.status_warning
        } else {
            colors.status_success
        }),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 10.0,
            rect.origin.y + 26.0,
            rect.size.x - 20.0,
            26.0,
        ),
        format_phase_readout(clamped),
        18.0,
        LoudnessRadarColors::draw2d(colors.text_primary),
    ));

    let bar_h = 6.0;
    let bar_rect = Rect::new(
        rect.origin.x + 10.0,
        rect.origin.y + rect.size.y - 14.0,
        (rect.size.x - 20.0).max(20.0),
        bar_h,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: bar_rect,
        radii: [3.0; 4],
        fill: LoudnessRadarColors::draw2d(colors.phase_track),
        stroke: LoudnessRadarColors::draw2d(colors.border_subtle),
        stroke_width: 0.5,
        opacity: 1.0,
    });

    let mid_x = bar_rect.origin.x + bar_rect.size.x * 0.5;
    let pos_x = bar_rect.origin.x + ((clamped + 1.0) * 0.5) * bar_rect.size.x;
    let seg_x = mid_x.min(pos_x);
    let seg_w = (pos_x - mid_x).abs().max(2.0);
    let seg_color = if clamped < 0.0 {
        colors.status_error
    } else if clamped < 0.35 {
        colors.status_warning
    } else {
        colors.status_success
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(seg_x, bar_rect.origin.y, seg_w, bar_h),
        radii: [2.0; 4],
        fill: LoudnessRadarColors::draw2d(seg_color),
        stroke: LoudnessRadarColors::draw2d(seg_color),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(mid_x, bar_rect.origin.y - 2.0),
        end: Vec2::new(mid_x, bar_rect.origin.y + bar_h + 2.0),
        color: LoudnessRadarColors::draw2d(colors.text_secondary),
        width: 1.2,
        opacity: 0.9,
    });
}
