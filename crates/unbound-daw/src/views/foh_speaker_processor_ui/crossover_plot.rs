use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::foh_speaker_processor_ui::copy::{
    COPY_ALLPASS_LABEL, COPY_SUBTITLE, COPY_SUM_CURVE_LEGEND, format_air_shelf, format_db,
    format_freq_hz, way_name,
};
use crate::views::foh_speaker_processor_ui::state::{
    FOH_MAX_DB, FOH_MAX_FREQ_HZ, FOH_MIN_DB, FOH_MIN_FREQ_HZ, FOH_RESPONSE_POINT_COUNT,
    FohProcessorLayoutMetrics, FohProcessorViewState, evaluate_way_lr4_magnitude_db,
    freq_at_curve_bin,
};
use crate::views::foh_speaker_processor_ui::theme_bridge::FohProcessorColors;

const FREQ_TICKS_HZ: [f32; 9] = [
    31.5, 63.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 16_000.0,
];
const DB_TICKS: [f32; 5] = [-18.0, -12.0, -6.0, 0.0, 6.0];
const CROSSOVER_MARKERS_HZ: [f32; 3] = [80.0, 500.0, 2500.0];

#[must_use]
pub fn freq_to_x(freq_hz: f32, plot: Rect) -> f32 {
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
pub fn x_to_freq(x: f32, plot: Rect) -> f32 {
    let safe_x = if x.is_finite() { x } else { plot.origin.x };
    let t = ((safe_x - plot.origin.x) / plot.size.x.max(1.0)).clamp(0.0, 1.0);
    let min_ln = FOH_MIN_FREQ_HZ.ln();
    let max_ln = FOH_MAX_FREQ_HZ.ln();
    (min_ln + t * (max_ln - min_ln)).exp()
}

#[must_use]
pub fn db_to_y(db: f32, plot: Rect) -> f32 {
    let clamped = if db.is_finite() {
        db.clamp(FOH_MIN_DB, FOH_MAX_DB)
    } else {
        0.0
    };
    let t = ((clamped - FOH_MIN_DB) / (FOH_MAX_DB - FOH_MIN_DB)).clamp(0.0, 1.0);
    plot.origin.y + (1.0 - t) * plot.size.y
}

#[must_use]
pub fn y_to_db(y: f32, plot: Rect) -> f32 {
    let safe_y = if y.is_finite() { y } else { plot.origin.y };
    let t = (1.0 - ((safe_y - plot.origin.y) / plot.size.y.max(1.0))).clamp(0.0, 1.0);
    FOH_MIN_DB + t * (FOH_MAX_DB - FOH_MIN_DB)
}

pub fn render_crossover_plot(
    state: &FohProcessorViewState,
    layout: &FohProcessorLayoutMetrics,
    colors: &FohProcessorColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let panel = layout.plot_panel_rect;
    let plot = layout.plot_area_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: FohProcessorColors::draw2d(colors.panel_bg),
        stroke: FohProcessorColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 12.0, panel.origin.y + 8.0, 200.0, 18.0),
        COPY_SUBTITLE,
        12.0,
        FohProcessorColors::draw2d(colors.text_primary),
    ));

    let shelf_label = format_air_shelf(state.air_absorption_shelf_db);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            panel.origin.x + panel.size.x - 190.0,
            panel.origin.y + 9.0,
            178.0,
            16.0,
        ),
        &shelf_label,
        10.5,
        FohProcessorColors::draw2d(colors.text_secondary),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [4.0; 4],
        fill: FohProcessorColors::draw2d(colors.lcd_bg),
        stroke: FohProcessorColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for &tick_db in &DB_TICKS {
        let y = db_to_y(tick_db, plot);
        let line_color = if tick_db.abs() < 0.1 {
            colors.border_strong
        } else {
            colors.divider
        };
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot.origin.x + 1.0, y),
            end: Vec2::new(plot.origin.x + plot.size.x - 1.0, y),
            color: FohProcessorColors::draw2d(line_color),
            width: if tick_db.abs() < 0.1 { 1.2 } else { 0.8 },
            opacity: 1.0,
        });
        let label = format_db(tick_db);
        cmds.push(Draw2dCommand::text(
            Rect::new(panel.origin.x + 8.0, y - 7.0, 42.0, 14.0),
            &label,
            9.5,
            FohProcessorColors::draw2d(colors.text_secondary),
        ));
    }

    for &tick_hz in &FREQ_TICKS_HZ {
        let x = freq_to_x(tick_hz, plot);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, plot.origin.y + 1.0),
            end: Vec2::new(x, plot.origin.y + plot.size.y - 1.0),
            color: FohProcessorColors::draw2d(colors.divider),
            width: 0.8,
            opacity: 1.0,
        });
        let label = format_freq_hz(tick_hz);
        cmds.push(Draw2dCommand::text(
            Rect::new(x - 18.0, plot.origin.y + plot.size.y + 4.0, 40.0, 14.0),
            &label,
            9.5,
            FohProcessorColors::draw2d(colors.text_secondary),
        ));
    }

    for &xover_hz in &CROSSOVER_MARKERS_HZ {
        let x = freq_to_x(xover_hz, plot);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, plot.origin.y + 2.0),
            end: Vec2::new(x, plot.origin.y + plot.size.y - 2.0),
            color: FohProcessorColors::draw2d(colors.status_warning),
            width: 1.0,
            opacity: 0.65,
        });
        let y_minus6 = db_to_y(-6.0, plot);
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(x, y_minus6),
            radius: 3.5,
            fill: FohProcessorColors::draw2d(colors.status_warning),
            stroke: FohProcessorColors::transparent(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    for way in &state.ways {
        let is_selected = state.selected_way == way.way_index;
        let accent = colors.way_accent(way.way_index);
        let width = if is_selected { 2.1 } else { 1.3 };
        let opacity = if way.muted || state.master_mute {
            0.25
        } else if is_selected {
            0.95
        } else {
            0.72
        };
        let mut prev_x = freq_to_x(freq_at_curve_bin(0), plot);
        let mut prev_y = db_to_y(
            evaluate_way_lr4_magnitude_db(way, freq_at_curve_bin(0)),
            plot,
        );
        for bin in 1..FOH_RESPONSE_POINT_COUNT {
            let freq = freq_at_curve_bin(bin);
            let x = freq_to_x(freq, plot);
            let y = db_to_y(evaluate_way_lr4_magnitude_db(way, freq), plot);
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(prev_x, prev_y),
                end: Vec2::new(x, y),
                color: FohProcessorColors::draw2d(accent),
                width,
                opacity,
            });
            prev_x = x;
            prev_y = y;
        }
    }

    let sum_color = if state.master_mute {
        colors.status_error
    } else {
        colors.text_primary
    };
    let mut prev_sum_x = freq_to_x(freq_at_curve_bin(0), plot);
    let mut prev_sum_y = db_to_y(state.response_curve_db[0], plot);
    for bin in 1..FOH_RESPONSE_POINT_COUNT {
        let freq = freq_at_curve_bin(bin);
        let x = freq_to_x(freq, plot);
        let y = db_to_y(state.response_curve_db[bin], plot);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(prev_sum_x, prev_sum_y),
            end: Vec2::new(x, y),
            color: FohProcessorColors::draw2d(sum_color),
            width: 2.3,
            opacity: 1.0,
        });
        prev_sum_x = x;
        prev_sum_y = y;
    }

    let legend_y = panel.origin.y + panel.size.y - 16.0;
    let mut lx = plot.origin.x;
    for way in &state.ways {
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(lx + 4.0, legend_y + 5.0),
            radius: 3.5,
            fill: FohProcessorColors::draw2d(colors.way_accent(way.way_index)),
            stroke: FohProcessorColors::transparent(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(lx + 11.0, legend_y - 2.0, 68.0, 14.0),
            way_name(way.way_index),
            9.5,
            FohProcessorColors::draw2d(colors.text_secondary),
        ));
        lx += 82.0;
    }
    cmds.push(Draw2dCommand::text(
        Rect::new(lx, legend_y - 2.0, 82.0, 14.0),
        COPY_SUM_CURVE_LEGEND,
        9.5,
        FohProcessorColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            panel.origin.x + panel.size.x - 108.0,
            legend_y - 2.0,
            96.0,
            14.0,
        ),
        COPY_ALLPASS_LABEL,
        9.5,
        FohProcessorColors::draw2d(colors.lcd_digits),
    ));

    cmds.len() - start_len
}
