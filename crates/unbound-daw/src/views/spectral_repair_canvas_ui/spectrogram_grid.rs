use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::spectral_repair_canvas_ui::copy;
use crate::views::spectral_repair_canvas_ui::state::{
    HEATMAP_BANDS, HEATMAP_MAX_COLS, MIN_DIFF_DISPLAY_DB, SILENT_FLOOR_DB, SpectralCanvasLayout,
    SpectralRepairCanvasState, SpectrogramPreviewMode, clamp_f32, freq_to_y,
};
use crate::views::spectral_repair_canvas_ui::theme_bridge::SpectralRepairCanvasTheme;

const FREQ_TICKS_HZ: &[(f32, &str)] = &[
    (50.0, "50 Hz"),
    (100.0, "100 Hz"),
    (200.0, "200 Hz"),
    (500.0, "500 Hz"),
    (1_000.0, "1k Hz"),
    (2_000.0, "2k Hz"),
    (5_000.0, "5k Hz"),
    (10_000.0, "10k Hz"),
    (20_000.0, "20k Hz"),
];

pub(crate) fn clamp_rect(rect: Rect, max_w: f32, max_h: f32) -> Rect {
    let x = clamp_f32(rect.origin.x, 0.0, max_w);
    let y = clamp_f32(rect.origin.y, 0.0, max_h);
    let w = clamp_f32(rect.size.x, 0.0, (max_w - x).max(0.0));
    let h = clamp_f32(rect.size.y, 0.0, (max_h - y).max(0.0));
    Rect::new(x, y, w, h)
}

pub(crate) fn clamp_vec(pos: Vec2, max_w: f32, max_h: f32) -> Vec2 {
    Vec2::new(clamp_f32(pos.x, 0.0, max_w), clamp_f32(pos.y, 0.0, max_h))
}

pub fn push_spectrogram_grid_commands(
    state: &SpectralRepairCanvasState,
    theme: &SpectralRepairCanvasTheme,
    layout: &SpectralCanvasLayout,
    canvas_w: f32,
    canvas_h: f32,
    cmds: &mut Vec<Draw2dCommand>,
) -> (usize, usize) {
    let mut panel_count = 0usize;
    let mut heatmap_count = 0usize;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamp_rect(layout.canvas, canvas_w, canvas_h),
        radii: [0.0; 4],
        fill: theme.canvas_bg.to_draw2d(),
        stroke: theme.canvas_bg.to_draw2d(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    panel_count += 1;

    let plot = clamp_rect(layout.plot, canvas_w, canvas_h);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [6.0; 4],
        fill: theme.panel_bg.to_draw2d(),
        stroke: theme.border_strong.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    panel_count += 1;

    let col_w = plot.size.x / HEATMAP_MAX_COLS as f32;
    let band_h = plot.size.y / HEATMAP_BANDS as f32;
    let cell_pad = 0.5_f32.min(col_w * 0.1).min(band_h * 0.1);

    for col in 0..HEATMAP_MAX_COLS {
        let cx = plot.origin.x + col as f32 * col_w;
        for band in 0..HEATMAP_BANDS {
            let cy = plot.origin.y + (HEATMAP_BANDS - 1 - band) as f32 * band_h;
            let cell_rect = clamp_rect(
                Rect::new(
                    cx + cell_pad,
                    cy + cell_pad,
                    (col_w - cell_pad * 2.0).max(0.5),
                    (band_h - cell_pad * 2.0).max(0.5),
                ),
                canvas_w,
                canvas_h,
            );
            let before = state.before_db[col][band];
            let after = state.after_db[col][band];
            match state.preview_mode {
                SpectrogramPreviewMode::Repaired => {
                    if !after.is_finite() || after <= SILENT_FLOOR_DB {
                        continue;
                    }
                    let norm = ((after - SILENT_FLOOR_DB) / (-SILENT_FLOOR_DB)).clamp(0.0, 1.0);
                    let color = theme.heatmap_color(norm).to_draw2d();
                    cmds.push(Draw2dCommand::RoundedRect {
                        rect: cell_rect,
                        radii: [1.0; 4],
                        fill: color,
                        stroke: color,
                        stroke_width: 0.0,
                        opacity: 0.92,
                    });
                    heatmap_count += 1;
                }
                SpectrogramPreviewMode::Original => {
                    if !before.is_finite() || before <= SILENT_FLOOR_DB {
                        continue;
                    }
                    let norm = ((before - SILENT_FLOOR_DB) / (-SILENT_FLOOR_DB)).clamp(0.0, 1.0);
                    let color = theme.heatmap_color(norm).to_draw2d();
                    cmds.push(Draw2dCommand::RoundedRect {
                        rect: cell_rect,
                        radii: [1.0; 4],
                        fill: color,
                        stroke: color,
                        stroke_width: 0.0,
                        opacity: 0.92,
                    });
                    heatmap_count += 1;
                }
                SpectrogramPreviewMode::DifferenceHeatmap => {
                    if !before.is_finite() || !after.is_finite() {
                        continue;
                    }
                    let delta = (before - after).abs();
                    if delta <= MIN_DIFF_DISPLAY_DB {
                        continue;
                    }
                    let color = theme.difference_color(delta).to_draw2d();
                    let opacity = (0.35 + (delta / 20.0).clamp(0.0, 0.65)).min(1.0);
                    cmds.push(Draw2dCommand::RoundedRect {
                        rect: cell_rect,
                        radii: [1.0; 4],
                        fill: color,
                        stroke: color,
                        stroke_width: 0.0,
                        opacity,
                    });
                    heatmap_count += 1;
                }
            }
        }
    }

    for &(freq_hz, label) in FREQ_TICKS_HZ {
        let y = freq_to_y(freq_hz, state.min_freq_hz, state.max_freq_hz, plot);
        cmds.push(Draw2dCommand::Line {
            start: clamp_vec(Vec2::new(plot.origin.x, y), canvas_w, canvas_h),
            end: clamp_vec(
                Vec2::new(plot.origin.x + plot.size.x, y),
                canvas_w,
                canvas_h,
            ),
            color: theme.grid_line.with_alpha(96).to_draw2d(),
            width: 1.0,
            opacity: 0.7,
        });
        let label_rect = clamp_rect(
            Rect::new(
                layout.axis_left.origin.x,
                (y - 7.0).max(layout.axis_left.origin.y),
                (layout.axis_left.size.x - 4.0).max(16.0),
                14.0,
            ),
            canvas_w,
            canvas_h,
        );
        cmds.push(Draw2dCommand::text(
            label_rect,
            label,
            10.0,
            theme.text_secondary.to_draw2d(),
        ));
        panel_count += 2;
    }

    let time_ticks = 6usize;
    let dur = if state.duration_secs.is_finite() && state.duration_secs > 0.0 {
        state.duration_secs
    } else {
        1.0
    };
    for idx in 0..=time_ticks {
        let frac = idx as f32 / time_ticks as f32;
        let x = plot.origin.x + frac * plot.size.x;
        cmds.push(Draw2dCommand::Line {
            start: clamp_vec(Vec2::new(x, plot.origin.y), canvas_w, canvas_h),
            end: clamp_vec(
                Vec2::new(x, plot.origin.y + plot.size.y),
                canvas_w,
                canvas_h,
            ),
            color: theme.grid_line.with_alpha(76).to_draw2d(),
            width: 1.0,
            opacity: 0.6,
        });
        let label = copy::format_time_secs_zh(dur * frac);
        let label_rect = clamp_rect(
            Rect::new(
                (x - 20.0).max(plot.origin.x),
                layout.axis_bottom.origin.y + 6.0,
                46.0,
                16.0,
            ),
            canvas_w,
            canvas_h,
        );
        cmds.push(Draw2dCommand::text(
            label_rect,
            &label,
            10.0,
            theme.text_secondary.to_draw2d(),
        ));
        panel_count += 2;
    }

    (heatmap_count, panel_count)
}
