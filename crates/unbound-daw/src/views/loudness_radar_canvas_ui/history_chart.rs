use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::loudness_radar_canvas_ui::copy::{
    COPY_HISTORY_LEGEND_INTEGRATED, COPY_HISTORY_LEGEND_MOMENTARY, COPY_HISTORY_LEGEND_PEAK_EVENT,
    COPY_HISTORY_LEGEND_SHORT_TERM, COPY_HISTORY_LEGEND_TARGET, COPY_HISTORY_PANEL_SUBTITLE,
    COPY_HISTORY_PANEL_TITLE, COPY_HISTORY_TIME_MID, COPY_HISTORY_TIME_NOW, COPY_HISTORY_TIME_OLD,
    format_scale_lufs_tick,
};
use crate::views::loudness_radar_canvas_ui::state::{
    HISTORY_CHART_MAX_PRIMITIVES, LoudnessRadarCanvasLayout, LoudnessRadarCanvasState,
    normalize_lufs,
};
use crate::views::loudness_radar_canvas_ui::theme_bridge::LoudnessRadarColors;

#[must_use]
pub fn push_history_chart_commands(
    state: &LoudnessRadarCanvasState,
    layout: &LoudnessRadarCanvasLayout,
    colors: &LoudnessRadarColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let panel = layout.history_panel_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: LoudnessRadarColors::draw2d(colors.panel_bg),
        stroke: LoudnessRadarColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 14.0, panel.origin.y + 10.0, 180.0, 18.0),
        COPY_HISTORY_PANEL_TITLE,
        13.0,
        LoudnessRadarColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            panel.origin.x + 14.0,
            panel.origin.y + 28.0,
            panel.size.x - 28.0,
            14.0,
        ),
        COPY_HISTORY_PANEL_SUBTITLE,
        9.5,
        LoudnessRadarColors::draw2d(colors.text_secondary),
    ));

    let legend_items = [
        (colors.curve_momentary, COPY_HISTORY_LEGEND_MOMENTARY),
        (colors.curve_short_term, COPY_HISTORY_LEGEND_SHORT_TERM),
        (colors.curve_integrated, COPY_HISTORY_LEGEND_INTEGRATED),
        (colors.target_baseline, COPY_HISTORY_LEGEND_TARGET),
        (colors.peak_event_marker, COPY_HISTORY_LEGEND_PEAK_EVENT),
    ];
    let mut lx = panel.origin.x + panel.size.x - 372.0;
    let ly = panel.origin.y + 11.0;
    for (swatch, text) in legend_items {
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(lx, ly + 6.0),
            end: Vec2::new(lx + 10.0, ly + 6.0),
            color: LoudnessRadarColors::draw2d(swatch),
            width: 2.2,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(lx + 14.0, ly, 58.0, 14.0),
            text,
            9.0,
            LoudnessRadarColors::draw2d(colors.text_secondary),
        ));
        lx += 72.0;
    }

    let plot = Rect::new(
        panel.origin.x + 42.0,
        panel.origin.y + 48.0,
        (panel.size.x - 56.0).max(160.0),
        (panel.size.y - 74.0).max(80.0),
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [4.0; 4],
        fill: LoudnessRadarColors::draw2d(colors.plot_bg),
        stroke: LoudnessRadarColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let target = state.readout.target_lufs;
    let band = state.readout.comfort_band_half_lu;
    let band_top_y = lufs_to_y(target + band, plot);
    let band_bot_y = lufs_to_y(target - band, plot);
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(
            plot.origin.x + 1.0,
            band_top_y,
            plot.size.x - 2.0,
            (band_bot_y - band_top_y).max(2.0),
        ),
        fill: LoudnessRadarColors::draw2d(colors.accent_soft),
        stroke: LoudnessRadarColors::draw2d(colors.accent_soft),
        stroke_width: 0.0,
        opacity: 0.25,
    });

    let y_ticks = [-42.0_f32, -33.0, -24.0, -15.0, -6.0];
    for tick in y_ticks {
        let y = lufs_to_y(tick, plot);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot.origin.x, y),
            end: Vec2::new(plot.origin.x + plot.size.x, y),
            color: LoudnessRadarColors::draw2d(colors.grid_minor),
            width: 0.8,
            opacity: 0.45,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(panel.origin.x + 8.0, y - 6.0, 30.0, 12.0),
            format_scale_lufs_tick(tick),
            9.0,
            LoudnessRadarColors::draw2d(colors.scale_text),
        ));
    }

    for col in 1..4 {
        let x = plot.origin.x + plot.size.x * (col as f32 / 4.0);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, plot.origin.y),
            end: Vec2::new(x, plot.origin.y + plot.size.y),
            color: LoudnessRadarColors::draw2d(colors.grid_minor),
            width: 0.7,
            opacity: 0.35,
        });
    }

    let target_y = lufs_to_y(target, plot);
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(plot.origin.x, target_y),
        end: Vec2::new(plot.origin.x + plot.size.x, target_y),
        color: LoudnessRadarColors::draw2d(colors.target_baseline),
        width: 1.6,
        opacity: 0.92,
    });

    let n = state.history.len();
    if n >= 2 {
        let denom = (n - 1) as f32;
        for i in 0..(n - 1) {
            let x0 = plot.origin.x + (i as f32 / denom) * plot.size.x;
            let x1 = plot.origin.x + ((i + 1) as f32 / denom) * plot.size.x;
            let s0 = state.history[i];
            let s1 = state.history[i + 1];

            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(x0, lufs_to_y(s0.momentary_lufs, plot)),
                end: Vec2::new(x1, lufs_to_y(s1.momentary_lufs, plot)),
                color: LoudnessRadarColors::draw2d(colors.curve_momentary),
                width: 1.3,
                opacity: 0.78,
            });
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(x0, lufs_to_y(s0.short_term_lufs, plot)),
                end: Vec2::new(x1, lufs_to_y(s1.short_term_lufs, plot)),
                color: LoudnessRadarColors::draw2d(colors.curve_short_term),
                width: 2.0,
                opacity: 0.95,
            });
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(x0, lufs_to_y(s0.integrated_lufs, plot)),
                end: Vec2::new(x1, lufs_to_y(s1.integrated_lufs, plot)),
                color: LoudnessRadarColors::draw2d(colors.curve_integrated),
                width: 2.2,
                opacity: 1.0,
            });
        }

        for (i, sample) in state.history.iter().enumerate() {
            if sample.true_peak_exceeded {
                let x = plot.origin.x + (i as f32 / denom) * plot.size.x;
                cmds.push(Draw2dCommand::Line {
                    start: Vec2::new(x, plot.origin.y + 2.0),
                    end: Vec2::new(x, plot.origin.y + plot.size.y - 2.0),
                    color: LoudnessRadarColors::draw2d(colors.peak_event_marker),
                    width: 1.6,
                    opacity: 0.85,
                });
                cmds.push(Draw2dCommand::Circle {
                    center: Vec2::new(x, plot.origin.y + 7.0),
                    radius: 3.2,
                    fill: LoudnessRadarColors::draw2d(colors.peak_event_marker),
                    stroke: LoudnessRadarColors::draw2d(colors.plot_bg),
                    stroke_width: 0.8,
                    opacity: 1.0,
                });
            }
        }
    }

    let axis_y = plot.origin.y + plot.size.y + 5.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(plot.origin.x, axis_y, 64.0, 14.0),
        COPY_HISTORY_TIME_OLD,
        9.0,
        LoudnessRadarColors::draw2d(colors.scale_text),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(plot.origin.x + plot.size.x * 0.5 - 24.0, axis_y, 64.0, 14.0),
        COPY_HISTORY_TIME_MID,
        9.0,
        LoudnessRadarColors::draw2d(colors.scale_text),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(plot.origin.x + plot.size.x - 32.0, axis_y, 36.0, 14.0),
        COPY_HISTORY_TIME_NOW,
        9.0,
        LoudnessRadarColors::draw2d(colors.scale_text),
    ));

    let used = cmds.len().saturating_sub(start_len);
    if used > HISTORY_CHART_MAX_PRIMITIVES {
        cmds.truncate(start_len + HISTORY_CHART_MAX_PRIMITIVES);
        HISTORY_CHART_MAX_PRIMITIVES
    } else {
        used
    }
}

#[must_use]
fn lufs_to_y(lufs: f32, plot: Rect) -> f32 {
    let norm = normalize_lufs(lufs);
    plot.origin.y + (1.0 - norm) * plot.size.y
}
