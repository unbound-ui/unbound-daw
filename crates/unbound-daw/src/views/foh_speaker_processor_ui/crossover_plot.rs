use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::foh_speaker_processor_ui::copy::{
    COPY_AIR_SHELF_PREFIX, COPY_COMPOSITE_LABEL, COPY_MASTER_LIVE, COPY_MASTER_MUTE,
    COPY_PLOT_HINT, COPY_PLOT_TITLE, COPY_SUBTITLE, COPY_TITLE, format_freq_hz, format_signed_db,
    preset_label, way_role_label,
};
use crate::views::foh_speaker_processor_ui::state::{
    FOH_MAX_FREQ_HZ, FOH_MIN_FREQ_HZ, FOH_PLOT_MAX_DB, FOH_PLOT_MIN_DB, FOH_PRESET_COUNT,
    FOH_RESPONSE_POINTS, FOH_WAY_COUNT, FohProcessorAction, FohProcessorLayoutMetrics,
    FohProcessorViewState, evaluate_way_magnitude_db, response_bin_freq_hz,
};
use crate::views::foh_speaker_processor_ui::theme_bridge::FohProcessorColors;

const FREQ_GRID_HZ: [f32; 8] = [31.5, 63.0, 125.0, 250.0, 500.0, 1_000.0, 4_000.0, 16_000.0];
const DB_GRID: [f32; 5] = [-24.0, -18.0, -12.0, -6.0, 0.0];

fn rect_contains(rect: Rect, point: Vec2) -> bool {
    point.x >= rect.origin.x
        && point.x <= rect.origin.x + rect.size.x
        && point.y >= rect.origin.y
        && point.y <= rect.origin.y + rect.size.y
}

#[must_use]
pub fn plot_freq_to_x(freq_hz: f32, plot: Rect) -> f32 {
    let clamped = if freq_hz.is_finite() {
        freq_hz.clamp(FOH_MIN_FREQ_HZ, FOH_MAX_FREQ_HZ)
    } else {
        FOH_MIN_FREQ_HZ
    };
    let min_ln = FOH_MIN_FREQ_HZ.ln();
    let max_ln = FOH_MAX_FREQ_HZ.ln();
    let t = ((clamped.ln() - min_ln) / (max_ln - min_ln)).clamp(0.0, 1.0);
    plot.origin.x + t * plot.size.x
}

#[must_use]
pub fn plot_db_to_y(db: f32, plot: Rect) -> f32 {
    let clamped = if db.is_finite() {
        db.clamp(FOH_PLOT_MIN_DB, FOH_PLOT_MAX_DB)
    } else {
        0.0
    };
    let t = ((clamped - FOH_PLOT_MIN_DB) / (FOH_PLOT_MAX_DB - FOH_PLOT_MIN_DB)).clamp(0.0, 1.0);
    plot.origin.y + (1.0 - t) * plot.size.y
}

pub fn render_header_and_presets(
    state: &FohProcessorViewState,
    layout: &FohProcessorLayoutMetrics,
    colors: &FohProcessorColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let hdr = layout.header_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: hdr,
        radii: [8.0; 4],
        fill: FohProcessorColors::draw2d(colors.panel_bg),
        stroke: FohProcessorColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(hdr.origin.x + 12.0, hdr.origin.y + 9.0, 224.0, 20.0),
        COPY_TITLE,
        14.0,
        FohProcessorColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(hdr.origin.x + 12.0, hdr.origin.y + 30.0, 224.0, 16.0),
        COPY_SUBTITLE,
        10.5,
        FohProcessorColors::draw2d(colors.text_secondary),
    ));

    let mut idx = 0;
    while idx < FOH_PRESET_COUNT {
        let p_rect = layout.preset_rects[idx];
        let active = state.active_preset_index as usize == idx;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: p_rect,
            radii: [5.0; 4],
            fill: FohProcessorColors::draw2d(if active {
                colors.selection_fill
            } else {
                colors.card_bg
            }),
            stroke: FohProcessorColors::draw2d(if active {
                colors.selection_border
            } else {
                colors.control_border
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                p_rect.origin.x + 8.0,
                p_rect.origin.y + 6.0,
                (p_rect.size.x - 16.0).max(20.0),
                16.0,
            ),
            preset_label(idx as u8),
            10.5,
            FohProcessorColors::draw2d(if active {
                colors.text_primary
            } else {
                colors.text_secondary
            }),
        ));
        idx += 1;
    }

    let air_rect = layout.air_shelf_rect;
    let air_text = format!(
        "{} {}",
        COPY_AIR_SHELF_PREFIX,
        format_signed_db(state.air_absorption_shelf_db)
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: air_rect,
        radii: [5.0; 4],
        fill: FohProcessorColors::draw2d(colors.lcd_bg),
        stroke: FohProcessorColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            air_rect.origin.x + 8.0,
            air_rect.origin.y + 6.0,
            (air_rect.size.x - 12.0).max(20.0),
            16.0,
        ),
        &air_text,
        10.5,
        FohProcessorColors::draw2d(colors.lcd_digits),
    ));

    let master_rect = layout.master_mute_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: master_rect,
        radii: [5.0; 4],
        fill: FohProcessorColors::draw2d(if state.master_mute {
            colors.status_error
        } else {
            colors.card_bg
        }),
        stroke: FohProcessorColors::draw2d(if state.master_mute {
            colors.status_error
        } else {
            colors.status_success
        }),
        stroke_width: 1.2,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            master_rect.origin.x + 12.0,
            master_rect.origin.y + 6.0,
            (master_rect.size.x - 20.0).max(20.0),
            16.0,
        ),
        if state.master_mute {
            COPY_MASTER_MUTE
        } else {
            COPY_MASTER_LIVE
        },
        11.0,
        FohProcessorColors::draw2d(if state.master_mute {
            colors.text_on_accent
        } else {
            colors.text_primary
        }),
    ));

    cmds.len() - start_len
}

pub fn render_crossover_plot(
    state: &FohProcessorViewState,
    layout: &FohProcessorLayoutMetrics,
    colors: &FohProcessorColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let panel = layout.plot_panel_rect;
    let plot = layout.plot_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: FohProcessorColors::draw2d(colors.panel_bg),
        stroke: FohProcessorColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 12.0, panel.origin.y + 9.0, 200.0, 18.0),
        COPY_PLOT_TITLE,
        12.5,
        FohProcessorColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 216.0, panel.origin.y + 11.0, 220.0, 16.0),
        COPY_PLOT_HINT,
        10.5,
        FohProcessorColors::draw2d(colors.text_secondary),
    ));

    let legend_w = 78.0f32;
    let legend_gap = 5.0f32;
    let legend_y = panel.origin.y + 8.0;
    let legend_right = panel.origin.x + panel.size.x - 12.0;
    let comp_legend_rect = Rect::new(legend_right - legend_w, legend_y, legend_w, 20.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: comp_legend_rect,
        radii: [4.0; 4],
        fill: FohProcessorColors::draw2d(colors.card_bg),
        stroke: FohProcessorColors::draw2d(colors.accent_primary),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            comp_legend_rect.origin.x + 6.0,
            comp_legend_rect.origin.y + 3.0,
            legend_w - 8.0,
            14.0,
        ),
        COPY_COMPOSITE_LABEL,
        9.5,
        FohProcessorColors::draw2d(colors.text_primary),
    ));

    let mut l_idx = 0usize;
    while l_idx < FOH_WAY_COUNT {
        let rev = FOH_WAY_COUNT - l_idx;
        let lx = comp_legend_rect.origin.x - (rev as f32) * (legend_w + legend_gap);
        let lr = Rect::new(lx, legend_y, legend_w, 20.0);
        let accent = colors.way_accent(l_idx as u8);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: lr,
            radii: [4.0; 4],
            fill: FohProcessorColors::draw2d(colors.card_bg),
            stroke: FohProcessorColors::draw2d(accent),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(lr.origin.x + 6.0, lr.origin.y + 3.0, legend_w - 8.0, 14.0),
            way_role_label(l_idx as u8),
            9.5,
            FohProcessorColors::draw2d(colors.text_primary),
        ));
        l_idx += 1;
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [4.0; 4],
        fill: FohProcessorColors::draw2d(colors.lcd_bg),
        stroke: FohProcessorColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for &db in &DB_GRID {
        let y = plot_db_to_y(db, plot);
        let is_zero = db.abs() < 0.1;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot.origin.x + 1.0, y),
            end: Vec2::new(plot.origin.x + plot.size.x - 1.0, y),
            color: FohProcessorColors::draw2d(if is_zero {
                colors.border_strong
            } else {
                colors.divider
            }),
            width: if is_zero { 1.2 } else { 0.8 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(plot.origin.x - 40.0, y - 7.0, 36.0, 14.0),
            &format!("{:.0}", db),
            9.5,
            FohProcessorColors::draw2d(colors.text_secondary),
        ));
    }

    for &freq in &FREQ_GRID_HZ {
        let x = plot_freq_to_x(freq, plot);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, plot.origin.y + 1.0),
            end: Vec2::new(x, plot.origin.y + plot.size.y - 1.0),
            color: FohProcessorColors::draw2d(colors.divider),
            width: 0.8,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                (x - 16.0).max(panel.origin.x + 4.0),
                plot.origin.y + plot.size.y + 5.0,
                34.0,
                14.0,
            ),
            &format_freq_hz(freq),
            9.5,
            FohProcessorColors::draw2d(colors.text_secondary),
        ));
    }

    let mut w_idx = 0usize;
    while w_idx < FOH_WAY_COUNT {
        let way = &state.ways[w_idx];
        let is_selected = state.selected_way as usize == w_idx;
        let line_color = if way.muted {
            colors.text_disabled
        } else {
            colors.way_accent(w_idx as u8)
        };
        let line_width = if is_selected { 2.2 } else { 1.4 };
        let line_opacity = if way.muted {
            0.35
        } else if is_selected {
            1.0
        } else {
            0.78
        };

        let mut prev: Option<Vec2> = None;
        let mut p_idx = 0usize;
        while p_idx < FOH_RESPONSE_POINTS {
            let freq = response_bin_freq_hz(p_idx);
            let db = evaluate_way_magnitude_db(way, freq);
            let pt = Vec2::new(plot_freq_to_x(freq, plot), plot_db_to_y(db, plot));
            if let Some(p0) = prev {
                cmds.push(Draw2dCommand::Line {
                    start: p0,
                    end: pt,
                    color: FohProcessorColors::draw2d(line_color),
                    width: line_width,
                    opacity: line_opacity,
                });
            }
            prev = Some(pt);
            p_idx += 2;
        }

        if w_idx < FOH_WAY_COUNT - 1 {
            let xover_x = plot_freq_to_x(way.lpf_hz, plot);
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(xover_x, plot.origin.y + 1.0),
                end: Vec2::new(xover_x, plot.origin.y + plot.size.y - 1.0),
                color: FohProcessorColors::draw2d(colors.status_warning),
                width: 1.0,
                opacity: 0.7,
            });
            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(xover_x, plot_db_to_y(-6.02, plot)),
                radius: 3.5,
                fill: FohProcessorColors::draw2d(colors.status_warning),
                stroke: FohProcessorColors::transparent(),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
        w_idx += 1;
    }

    let comp_color = if state.master_mute {
        colors.status_error
    } else {
        colors.accent_primary
    };
    let mut prev_comp: Option<Vec2> = None;
    let mut i = 0usize;
    while i < FOH_RESPONSE_POINTS {
        let freq = response_bin_freq_hz(i);
        let db = state.response_curve_db[i];
        let pt = Vec2::new(plot_freq_to_x(freq, plot), plot_db_to_y(db, plot));
        if let Some(p0) = prev_comp {
            cmds.push(Draw2dCommand::Line {
                start: p0,
                end: pt,
                color: FohProcessorColors::draw2d(comp_color),
                width: 2.4,
                opacity: 1.0,
            });
        }
        if i % 6 == 0 {
            cmds.push(Draw2dCommand::Circle {
                center: pt,
                radius: 2.8,
                fill: FohProcessorColors::draw2d(comp_color),
                stroke: FohProcessorColors::draw2d(colors.lcd_bg),
                stroke_width: 0.8,
                opacity: 1.0,
            });
        }
        prev_comp = Some(pt);
        i += 1;
    }

    cmds.len() - start_len
}

#[must_use]
pub fn hit_test_header_action(
    point: Vec2,
    layout: &FohProcessorLayoutMetrics,
) -> Option<FohProcessorAction> {
    if rect_contains(layout.master_mute_rect, point) {
        return Some(FohProcessorAction::ToggleMasterMute);
    }
    let mut idx = 0usize;
    while idx < FOH_PRESET_COUNT {
        if rect_contains(layout.preset_rects[idx], point) {
            return Some(FohProcessorAction::ApplyCalibrationPreset {
                preset_index: idx as u8,
            });
        }
        idx += 1;
    }
    None
}
