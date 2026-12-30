use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::spectral_eq_resonance_ui::copy::{
    COPY_LEGEND_COLLISION, COPY_LEGEND_DYNAMIC_EQ, COPY_LEGEND_MAIN_SPEC, COPY_LEGEND_RESONANCE,
    COPY_LEGEND_SIDECHAIN, COPY_LEGEND_STATIC_EQ,
};
use crate::views::spectral_eq_resonance_ui::state::{
    COLLISION_BAND_COUNT, EQ_DB_TICKS, LOG_FREQ_TICK_LABELS, LOG_FREQ_TICKS_HZ, SPECTRUM_BIN_COUNT,
    SpectralEqResonanceLayout, SpectralEqResonanceUiState, bin_index_to_freq, eq_db_to_y,
    freq_to_x, sanitize_f32, spectrum_db_to_y,
};
use crate::views::spectral_eq_resonance_ui::theme_bridge::SpectralEqResonanceTheme;

pub fn push_spectrum_canvas_commands(
    cmds: &mut Vec<Draw2dCommand>,
    state: &SpectralEqResonanceUiState,
    layout: &SpectralEqResonanceLayout,
    theme: &SpectralEqResonanceTheme,
) {
    let frame = layout.canvas_frame_rect;
    let plot = layout.plot_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: frame,
        radii: [8.0; 4],
        fill: SpectralEqResonanceTheme::draw2d(theme.panel_bg),
        stroke: SpectralEqResonanceTheme::draw2d(theme.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [6.0; 4],
        fill: SpectralEqResonanceTheme::draw2d(theme.canvas_bg),
        stroke: SpectralEqResonanceTheme::draw2d(theme.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    push_legend_strip(cmds, frame, theme);
    push_frequency_and_db_grid(cmds, frame, plot, theme);

    if state.show_collision_heatmap {
        push_collision_heatmap(cmds, state, plot, theme);
    }

    push_main_spectrum(cmds, state, plot, theme);

    if state.show_sidechain_overlay {
        push_sidechain_contour(cmds, state, plot, theme);
    }
}

fn push_legend_strip(cmds: &mut Vec<Draw2dCommand>, frame: Rect, theme: &SpectralEqResonanceTheme) {
    let items = [
        (COPY_LEGEND_MAIN_SPEC, theme.main_spectrum_peak),
        (COPY_LEGEND_SIDECHAIN, theme.sidechain_curve),
        (COPY_LEGEND_STATIC_EQ, theme.static_eq_curve),
        (COPY_LEGEND_DYNAMIC_EQ, theme.dynamic_eq_curve),
        (COPY_LEGEND_RESONANCE, theme.resonance_curve),
        (COPY_LEGEND_COLLISION, theme.collision_hot),
    ];

    let mut x = frame.origin.x + 50.0;
    let y = frame.origin.y + 7.0;
    let item_step = ((frame.size.x - 68.0) / items.len() as f32).clamp(96.0, 146.0);

    for (label, color) in items {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(x, y + 3.0, 10.0, 6.0),
            radii: [2.0; 4],
            fill: SpectralEqResonanceTheme::draw2d(color),
            stroke: SpectralEqResonanceTheme::draw2d(color),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(x + 14.0, y, item_step - 18.0, 14.0),
            label,
            9.5,
            SpectralEqResonanceTheme::draw2d(theme.text_secondary),
        ));
        x += item_step;
    }
}

fn push_frequency_and_db_grid(
    cmds: &mut Vec<Draw2dCommand>,
    frame: Rect,
    plot: Rect,
    theme: &SpectralEqResonanceTheme,
) {
    for (idx, &freq_hz) in LOG_FREQ_TICKS_HZ.iter().enumerate() {
        let x = freq_to_x(freq_hz, plot);
        let is_major = matches!(idx, 2 | 4 | 5 | 7 | 8);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, plot.origin.y),
            end: Vec2::new(x, plot.origin.y + plot.size.y),
            color: SpectralEqResonanceTheme::draw2d(if is_major {
                theme.grid_major
            } else {
                theme.grid_minor
            }),
            width: if is_major { 1.0 } else { 0.7 },
            opacity: if is_major { 0.68 } else { 0.44 },
        });
        let label_x = (x - 16.0).clamp(plot.origin.x, plot.origin.x + plot.size.x - 32.0);
        cmds.push(Draw2dCommand::text(
            Rect::new(label_x, plot.origin.y + plot.size.y + 5.0, 34.0, 14.0),
            LOG_FREQ_TICK_LABELS[idx],
            9.5,
            SpectralEqResonanceTheme::draw2d(theme.text_secondary),
        ));
    }

    for &db in &EQ_DB_TICKS {
        let y = eq_db_to_y(db, plot);
        let is_zero = db.abs() < 0.01;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot.origin.x, y),
            end: Vec2::new(plot.origin.x + plot.size.x, y),
            color: SpectralEqResonanceTheme::draw2d(if is_zero {
                theme.grid_zero_db
            } else {
                theme.grid_minor
            }),
            width: if is_zero { 1.4 } else { 0.75 },
            opacity: if is_zero { 0.9 } else { 0.48 },
        });
        let label = if is_zero {
            "0 dB".to_string()
        } else if db > 0.0 {
            format!("+{}", db as i32)
        } else {
            format!("{}", db as i32)
        };
        let text_y = (y - 6.0).clamp(frame.origin.y + 2.0, frame.origin.y + frame.size.y - 16.0);
        cmds.push(Draw2dCommand::text(
            Rect::new(frame.origin.x + 6.0, text_y, 36.0, 13.0),
            label,
            9.0,
            SpectralEqResonanceTheme::draw2d(if is_zero {
                theme.text_primary
            } else {
                theme.text_secondary
            }),
        ));
    }
}

fn push_collision_heatmap(
    cmds: &mut Vec<Draw2dCommand>,
    state: &SpectralEqResonanceUiState,
    plot: Rect,
    theme: &SpectralEqResonanceTheme,
) {
    let col_w = (plot.size.x / COLLISION_BAND_COUNT as f32).max(2.0);
    for (idx, &raw_sev) in state.collision_severity.iter().enumerate() {
        let sev = sanitize_f32(raw_sev, 0.0, 0.0, 1.0);
        if sev <= 0.08 {
            continue;
        }
        let x = plot.origin.x + idx as f32 * col_w;
        let band_h = (plot.size.y * (0.28 + 0.68 * sev)).min(plot.size.y);
        let y = plot.origin.y + plot.size.y - band_h;

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(x + 1.0, y, (col_w - 2.0).max(1.5), band_h),
            radii: [2.0; 4],
            fill: SpectralEqResonanceTheme::draw2d(theme.collision_hot),
            stroke: SpectralEqResonanceTheme::draw2d(theme.collision_hot),
            stroke_width: 0.0,
            opacity: (0.12 + 0.24 * sev).clamp(0.12, 0.36),
        });

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(x + 1.0, plot.origin.y + 1.0, (col_w - 2.0).max(1.5), 4.0),
            radii: [1.5; 4],
            fill: SpectralEqResonanceTheme::draw2d(theme.collision_hot),
            stroke: SpectralEqResonanceTheme::draw2d(theme.collision_hot),
            stroke_width: 0.0,
            opacity: (0.45 + 0.5 * sev).clamp(0.45, 0.95),
        });
    }
}

fn push_main_spectrum(
    cmds: &mut Vec<Draw2dCommand>,
    state: &SpectralEqResonanceUiState,
    plot: Rect,
    theme: &SpectralEqResonanceTheme,
) {
    let bottom_y = plot.origin.y + plot.size.y;
    let bar_w = (plot.size.x / SPECTRUM_BIN_COUNT as f32).max(2.0);
    let mut prev_pt: Option<Vec2> = None;

    for (idx, &raw_db) in state.main_spectrum_db.iter().enumerate() {
        let freq = bin_index_to_freq(idx, SPECTRUM_BIN_COUNT);
        let cx = freq_to_x(freq, plot);
        let y = spectrum_db_to_y(raw_db, plot);
        let h = (bottom_y - y).max(1.0);
        let bar_x = (cx - bar_w * 0.44).clamp(plot.origin.x, plot.origin.x + plot.size.x - 1.5);
        let clamped_w = (bar_w * 0.88)
            .min(plot.origin.x + plot.size.x - bar_x)
            .max(1.0);

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(bar_x, y, clamped_w, h),
            radii: [1.0; 4],
            fill: SpectralEqResonanceTheme::draw2d(theme.main_spectrum_fill),
            stroke: SpectralEqResonanceTheme::draw2d(theme.main_spectrum_fill),
            stroke_width: 0.0,
            opacity: 0.32,
        });

        let pt = Vec2::new(cx, y);
        if let Some(prev) = prev_pt {
            cmds.push(Draw2dCommand::Line {
                start: prev,
                end: pt,
                color: SpectralEqResonanceTheme::draw2d(theme.main_spectrum_peak),
                width: 1.5,
                opacity: 0.88,
            });
        }
        prev_pt = Some(pt);
    }
}

fn push_sidechain_contour(
    cmds: &mut Vec<Draw2dCommand>,
    state: &SpectralEqResonanceUiState,
    plot: Rect,
    theme: &SpectralEqResonanceTheme,
) {
    let mut prev_pt: Option<Vec2> = None;
    for (idx, &raw_db) in state.sidechain_spectrum_db.iter().enumerate() {
        let freq = bin_index_to_freq(idx, SPECTRUM_BIN_COUNT);
        let cx = freq_to_x(freq, plot);
        let y = spectrum_db_to_y(raw_db, plot);
        let pt = Vec2::new(cx, y);
        if let Some(prev) = prev_pt {
            cmds.push(Draw2dCommand::Line {
                start: prev,
                end: pt,
                color: SpectralEqResonanceTheme::draw2d(theme.sidechain_curve),
                width: 1.4,
                opacity: 0.86,
            });
        }
        prev_pt = Some(pt);
    }
}
