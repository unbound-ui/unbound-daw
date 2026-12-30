use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::foley_timeline_canvas_ui::copy::{
    COPY_COMPOSITE_PREVIEW_TITLE, COPY_SUB_SWEEP_LEGEND, format_limiter_gr_readout,
    format_true_peak_readout,
};
use crate::views::foley_timeline_canvas_ui::state::{
    FOLEY_COMPOSITE_PEAK_COUNT, FoleyTimelineCanvasState, FoleyTimelineLayoutMetrics,
    sanitize_finite,
};
use crate::views::foley_timeline_canvas_ui::theme_bridge::FoleyTimelineColors;

pub const MAX_COMPOSITE_PRIMITIVES: usize = 240;
const SUB_SWEEP_POINT_COUNT: usize = 24;

pub fn push_composite_preview_commands(
    state: &FoleyTimelineCanvasState,
    metrics: &FoleyTimelineLayoutMetrics,
    colors: &FoleyTimelineColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let info = metrics.composite_info_rect;
    let wave = metrics.composite_wave_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: info,
        radii: [7.0; 4],
        fill: FoleyTimelineColors::draw2d(colors.card_bg),
        stroke: FoleyTimelineColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            info.origin.x + 8.0,
            info.origin.y + 6.0,
            info.size.x - 16.0,
            14.0,
        ),
        COPY_COMPOSITE_PREVIEW_TITLE,
        10.5,
        FoleyTimelineColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            info.origin.x + 8.0,
            info.origin.y + 24.0,
            info.size.x - 16.0,
            13.0,
        ),
        format_true_peak_readout(state.composite_true_peak_dbtp),
        9.0,
        FoleyTimelineColors::draw2d(colors.text_secondary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            info.origin.x + 8.0,
            info.origin.y + 40.0,
            info.size.x - 16.0,
            13.0,
        ),
        format_limiter_gr_readout(state.limiter_gr_db),
        9.0,
        FoleyTimelineColors::draw2d(colors.text_secondary),
    ));

    let gr_bar_w = (info.size.x - 16.0).max(40.0);
    let gr_bar_y = info.origin.y + 58.0;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(info.origin.x + 8.0, gr_bar_y, gr_bar_w, 8.0),
        radii: [4.0; 4],
        fill: FoleyTimelineColors::draw2d(colors.meter_bg),
        stroke: FoleyTimelineColors::draw2d(colors.border_subtle),
        stroke_width: 0.75,
        opacity: 1.0,
    });

    let gr_abs = sanitize_finite(state.limiter_gr_db, 0.0)
        .abs()
        .clamp(0.0, 12.0);
    let gr_frac = (gr_abs / 12.0).clamp(0.0, 1.0);
    let gr_fill_w = (gr_bar_w * gr_frac).max(0.0);
    if gr_fill_w > 0.5 {
        let gr_color = if gr_abs > 6.0 {
            colors.meter_hot
        } else if gr_abs > 2.5 {
            colors.meter_warn
        } else {
            colors.meter_safe
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                info.origin.x + 8.0 + (gr_bar_w - gr_fill_w),
                gr_bar_y,
                gr_fill_w,
                8.0,
            ),
            radii: [4.0; 4],
            fill: FoleyTimelineColors::draw2d(gr_color),
            stroke: FoleyTimelineColors::draw2d(gr_color),
            stroke_width: 0.0,
            opacity: 0.95,
        });
    }

    cmds.push(Draw2dCommand::text(
        Rect::new(
            info.origin.x + 8.0,
            info.origin.y + info.size.y - 18.0,
            info.size.x - 16.0,
            12.0,
        ),
        COPY_SUB_SWEEP_LEGEND,
        8.5,
        FoleyTimelineColors::draw2d(colors.sub_sweep_curve),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: wave,
        radii: [7.0; 4],
        fill: FoleyTimelineColors::draw2d(colors.composite_bg),
        stroke: FoleyTimelineColors::draw2d(colors.composite_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let cy = wave.origin.y + wave.size.y * 0.5;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(wave.origin.x + 4.0, cy),
        end: Vec2::new(wave.origin.x + wave.size.x - 4.0, cy),
        color: FoleyTimelineColors::draw2d(colors.grid_minor),
        width: 0.75,
        opacity: 0.5,
    });

    let inner_x = wave.origin.x + 4.0;
    let inner_w = (wave.size.x - 8.0).max(20.0);
    let max_half_h = (wave.size.y * 0.42).max(8.0);
    let step_x = inner_w / FOLEY_COMPOSITE_PEAK_COUNT as f32;

    for (bin, &raw_peak) in state.composite_envelope_peaks.iter().enumerate() {
        let p = sanitize_finite(raw_peak, 0.0).clamp(0.01, 1.0);
        let x = inner_x + (bin as f32 + 0.5) * step_x;
        let half_h = (p * max_half_h).max(1.2);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, cy - half_h),
            end: Vec2::new(x, cy + half_h),
            color: FoleyTimelineColors::draw2d(colors.composite_wave),
            width: (step_x * 0.62).clamp(1.2, 3.6),
            opacity: 0.9,
        });
    }

    if state.is_layer_audible(3) {
        let sub_clip = metrics.clip_rect(state, 3);
        let mut sweep_pts = Vec::with_capacity(SUB_SWEEP_POINT_COUNT);
        let top_y = wave.origin.y + 8.0;
        let bot_y = wave.origin.y + wave.size.y - 8.0;
        for step in 0..SUB_SWEEP_POINT_COUNT {
            let frac = step as f32 / (SUB_SWEEP_POINT_COUNT - 1) as f32;
            let x = sub_clip.origin.x + frac * sub_clip.size.x;
            let freq_norm = (-3.4 * frac).exp();
            let y = bot_y - freq_norm * (bot_y - top_y) * 0.78;
            sweep_pts.push(Vec2::new(x.clamp(inner_x, inner_x + inner_w), y));
        }
        cmds.push(Draw2dCommand::Polyline {
            points: sweep_pts,
            color: FoleyTimelineColors::draw2d(colors.sub_sweep_curve),
            width: 1.75,
            closed: false,
            opacity: 0.9,
        });
    }

    let anchor_x = metrics
        .ms_to_x(state, state.anchor_ms)
        .clamp(wave.origin.x + 2.0, wave.origin.x + wave.size.x - 2.0);
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(anchor_x, wave.origin.y + 2.0),
        end: Vec2::new(anchor_x, wave.origin.y + wave.size.y - 2.0),
        color: FoleyTimelineColors::draw2d(colors.sync_anchor),
        width: 1.6,
        opacity: 0.95,
    });

    if let Some(playhead_ms) = state.playhead_ms {
        let px = metrics.ms_to_x(state, playhead_ms);
        if px >= wave.origin.x && px <= wave.origin.x + wave.size.x {
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(px, wave.origin.y + 2.0),
                end: Vec2::new(px, wave.origin.y + wave.size.y - 2.0),
                color: FoleyTimelineColors::draw2d(colors.playhead),
                width: 1.4,
                opacity: 0.95,
            });
        }
    }

    cmds.len() - start_len
}
