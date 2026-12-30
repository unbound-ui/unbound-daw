use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::mastering_dashboard_ui::copy::{
    COPY_LEGEND_CURRENT, COPY_LEGEND_MATCH_CURVE, COPY_LEGEND_REFERENCE, COPY_MATCH_AMOUNT_LABEL,
    COPY_METRIC_CORRELATION, COPY_METRIC_CUR_SHORT, COPY_METRIC_LRA, COPY_METRIC_PLR,
    COPY_METRIC_REF_SHORT, COPY_METRIC_WIDTH, COPY_SECTION_SPECTRUM, COPY_SECTION_SPECTRUM_HINT,
    format_correlation, format_db_value, format_freq_tick, format_lu_value, format_percent,
    format_reference_label, format_width_percent,
};
use crate::views::mastering_dashboard_ui::state::{
    Draw2dContext, MasteringDashboardLayoutMetrics, MasteringDashboardUiState,
    SPECTRUM_MATCH_MAX_PRIMITIVES, THIRD_OCTAVE_BAND_COUNT, THIRD_OCTAVE_CENTERS_HZ,
};
use crate::views::mastering_dashboard_ui::theme_bridge::MasteringDashboardColors;

const SPECTRUM_DB_MIN: f32 = -48.0;
const SPECTRUM_DB_MAX: f32 = 0.0;
const MATCH_EQ_DB_RANGE: f32 = 12.0;

#[must_use]
pub fn push_spectrum_match_commands(
    state: &MasteringDashboardUiState,
    layout: &MasteringDashboardLayoutMetrics,
    colors: &MasteringDashboardColors,
    cmds: &mut Draw2dContext,
) -> usize {
    let start_len = cmds.len();
    let panel = layout.spectrum_panel_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: MasteringDashboardColors::draw2d(colors.panel_bg),
        stroke: MasteringDashboardColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 12.0, panel.origin.y + 8.0, 240.0, 16.0),
        COPY_SECTION_SPECTRUM,
        11.5,
        MasteringDashboardColors::draw2d(colors.text_primary),
    ));

    if !layout.compact {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                panel.origin.x + 242.0,
                panel.origin.y + 9.0,
                (panel.size.x - 452.0).max(80.0),
                14.0,
            ),
            format_reference_label(state.reference_track_name.as_deref()),
            9.0,
            MasteringDashboardColors::draw2d(colors.text_secondary),
        ));
    }

    let legend_items = [
        (colors.curve_current, COPY_LEGEND_CURRENT),
        (colors.curve_reference, COPY_LEGEND_REFERENCE),
        (colors.curve_match_eq, COPY_LEGEND_MATCH_CURVE),
    ];
    let mut lx = (panel.origin.x + panel.size.x - 204.0).max(panel.origin.x + 220.0);
    let ly = panel.origin.y + 9.0;
    for (swatch, label) in legend_items {
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(lx, ly + 6.0),
            end: Vec2::new(lx + 10.0, ly + 6.0),
            color: MasteringDashboardColors::draw2d(swatch),
            width: 2.2,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(lx + 13.0, ly, 52.0, 14.0),
            label,
            8.5,
            MasteringDashboardColors::draw2d(colors.text_secondary),
        ));
        lx += 66.0;
    }

    let plot = layout.spectrum_plot_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [6.0; 4],
        fill: MasteringDashboardColors::draw2d(colors.plot_bg),
        stroke: MasteringDashboardColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let db_ticks = [0.0_f32, -12.0, -24.0, -36.0, -48.0];
    for db in db_ticks {
        let y = spectrum_db_to_y(db, plot);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot.origin.x + 1.0, y),
            end: Vec2::new(plot.origin.x + plot.size.x - 1.0, y),
            color: MasteringDashboardColors::draw2d_alpha(colors.grid_line, 110),
            width: if (db - (-24.0)).abs() < 0.1 { 1.2 } else { 0.8 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(panel.origin.x + 6.0, y - 6.0, 34.0, 12.0),
            format!("{db:.0}"),
            8.5,
            MasteringDashboardColors::draw2d(colors.text_secondary),
        ));
    }

    let freq_tick_indices = [0_usize, 6, 10, 16, 22, 26, 29];
    for idx in freq_tick_indices {
        let x = band_index_to_x(idx, plot);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, plot.origin.y + 1.0),
            end: Vec2::new(x, plot.origin.y + plot.size.y - 1.0),
            color: MasteringDashboardColors::draw2d_alpha(colors.grid_line, 90),
            width: 0.8,
            opacity: 1.0,
        });
        let label_x = (x - 18.0)
            .max(plot.origin.x)
            .min(plot.origin.x + plot.size.x - 42.0);
        cmds.push(Draw2dCommand::text(
            Rect::new(label_x, plot.origin.y + plot.size.y + 3.0, 44.0, 12.0),
            format_freq_tick(THIRD_OCTAVE_CENTERS_HZ[idx]),
            8.5,
            MasteringDashboardColors::draw2d(colors.text_secondary),
        ));
    }

    let bar_w = (plot.size.x / (THIRD_OCTAVE_BAND_COUNT as f32) * 0.56).clamp(3.0, 14.0);
    let mut drawn_bands = 0_usize;
    for i in 0..THIRD_OCTAVE_BAND_COUNT {
        let x = band_index_to_x(i, plot);
        let y = spectrum_db_to_y(state.current_band_db[i], plot);
        let bar_h = (plot.origin.y + plot.size.y - y).max(1.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(x - bar_w * 0.5, y, bar_w, bar_h),
            radii: [2.0, 2.0, 0.0, 0.0],
            fill: MasteringDashboardColors::draw2d_alpha(colors.band_fill, 95),
            stroke: MasteringDashboardColors::draw2d_alpha(colors.curve_current, 120),
            stroke_width: 0.6,
            opacity: 1.0,
        });
        drawn_bands += 1;
    }

    let match_scale = if state.match_eq_enabled {
        state.clamped_match_amount()
    } else {
        0.0
    };

    for i in 0..(THIRD_OCTAVE_BAND_COUNT - 1) {
        let x0 = band_index_to_x(i, plot);
        let x1 = band_index_to_x(i + 1, plot);

        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x0, spectrum_db_to_y(state.current_band_db[i], plot)),
            end: Vec2::new(x1, spectrum_db_to_y(state.current_band_db[i + 1], plot)),
            color: MasteringDashboardColors::draw2d(colors.curve_current),
            width: 2.0,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x0, spectrum_db_to_y(state.reference_band_db[i], plot)),
            end: Vec2::new(x1, spectrum_db_to_y(state.reference_band_db[i + 1], plot)),
            color: MasteringDashboardColors::draw2d(colors.curve_reference),
            width: 1.8,
            opacity: 0.95,
        });

        let eq0 = sanitize_db(state.match_eq_curve_db[i]) * match_scale;
        let eq1 = sanitize_db(state.match_eq_curve_db[i + 1]) * match_scale;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x0, match_eq_db_to_y(eq0, plot)),
            end: Vec2::new(x1, match_eq_db_to_y(eq1, plot)),
            color: MasteringDashboardColors::draw2d(colors.curve_match_eq),
            width: if state.match_eq_enabled { 2.1 } else { 1.1 },
            opacity: if state.match_eq_enabled { 1.0 } else { 0.45 },
        });
    }

    push_match_amount_slider(state, layout, colors, cmds);
    push_stereo_dynamics_cards(state, layout, colors, cmds);

    let used = cmds.len().saturating_sub(start_len);
    if used > SPECTRUM_MATCH_MAX_PRIMITIVES {
        cmds.truncate(start_len + SPECTRUM_MATCH_MAX_PRIMITIVES);
    }
    drawn_bands
}

fn push_match_amount_slider(
    state: &MasteringDashboardUiState,
    layout: &MasteringDashboardLayoutMetrics,
    colors: &MasteringDashboardColors,
    cmds: &mut Draw2dContext,
) {
    let slider = layout.match_amount_slider_rect;
    let amount = state.clamped_match_amount();

    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.spectrum_panel_rect.origin.x + 12.0,
            slider.origin.y + 1.0,
            72.0,
            14.0,
        ),
        COPY_MATCH_AMOUNT_LABEL,
        9.5,
        MasteringDashboardColors::draw2d(colors.text_primary),
    ));

    let track_h = 6.0;
    let track_y = slider.origin.y + (slider.size.y - track_h) * 0.5;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(slider.origin.x, track_y, slider.size.x, track_h),
        radii: [3.0; 4],
        fill: MasteringDashboardColors::draw2d(colors.meter_track),
        stroke: MasteringDashboardColors::draw2d(colors.control_border),
        stroke_width: 0.8,
        opacity: 1.0,
    });

    let fill_w = (slider.size.x * amount).max(2.0);
    let active_color = if state.match_eq_enabled {
        colors.curve_match_eq
    } else {
        colors.text_disabled
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(slider.origin.x, track_y, fill_w, track_h),
        radii: [3.0; 4],
        fill: MasteringDashboardColors::draw2d(active_color),
        stroke: MasteringDashboardColors::draw2d(active_color),
        stroke_width: 0.5,
        opacity: 1.0,
    });

    let thumb_x = slider.origin.x + slider.size.x * amount;
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(thumb_x, track_y + track_h * 0.5),
        radius: 5.5,
        fill: MasteringDashboardColors::draw2d(colors.accent_primary),
        stroke: MasteringDashboardColors::draw2d(colors.canvas_bg),
        stroke_width: 1.2,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            slider.origin.x + slider.size.x + 8.0,
            slider.origin.y + 1.0,
            54.0,
            14.0,
        ),
        format_percent(amount * 100.0),
        9.5,
        MasteringDashboardColors::draw2d(colors.text_primary),
    ));

    let _ = COPY_SECTION_SPECTRUM_HINT;
}

fn push_stereo_dynamics_cards(
    state: &MasteringDashboardUiState,
    layout: &MasteringDashboardLayoutMetrics,
    colors: &MasteringDashboardColors,
    cmds: &mut Draw2dContext,
) {
    let cards = [
        (
            COPY_METRIC_WIDTH,
            format_width_percent(state.width_current),
            format_width_percent(state.width_reference),
            state.width_current.clamp(0.0, 1.0),
            state.width_reference.clamp(0.0, 1.0),
            colors.curve_current,
        ),
        (
            COPY_METRIC_CORRELATION,
            format_correlation(state.correlation_current),
            format_correlation(state.correlation_reference),
            ((state.correlation_current.clamp(-1.0, 1.0) + 1.0) * 0.5),
            ((state.correlation_reference.clamp(-1.0, 1.0) + 1.0) * 0.5),
            if state.correlation_current < 0.0 {
                colors.status_error
            } else {
                colors.status_success
            },
        ),
        (
            COPY_METRIC_PLR,
            format_db_value(state.plr_current_db),
            format_db_value(state.plr_reference_db),
            (state.plr_current_db / 20.0).clamp(0.0, 1.0),
            (state.plr_reference_db / 20.0).clamp(0.0, 1.0),
            colors.accent_primary,
        ),
        (
            COPY_METRIC_LRA,
            format_lu_value(state.lra_current_lu),
            format_lu_value(state.lra_reference_lu),
            (state.lra_current_lu / 18.0).clamp(0.0, 1.0),
            (state.lra_reference_lu / 18.0).clamp(0.0, 1.0),
            colors.curve_reference,
        ),
    ];

    for (idx, (title, cur_text, ref_text, cur_norm, ref_norm, bar_color)) in
        cards.into_iter().enumerate()
    {
        let rect = layout.metric_cards_rects[idx];
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [6.0; 4],
            fill: MasteringDashboardColors::draw2d(colors.card_bg),
            stroke: MasteringDashboardColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 8.0,
                rect.origin.y + 4.0,
                (rect.size.x - 16.0).max(40.0),
                13.0,
            ),
            title,
            8.5,
            MasteringDashboardColors::draw2d(colors.text_secondary),
        ));

        let values_line =
            format!("{COPY_METRIC_CUR_SHORT} {cur_text}  {COPY_METRIC_REF_SHORT} {ref_text}");
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 8.0,
                rect.origin.y + 18.0,
                (rect.size.x - 16.0).max(40.0),
                14.0,
            ),
            values_line,
            8.5,
            MasteringDashboardColors::draw2d(colors.text_primary),
        ));

        let bar_y = rect.origin.y + rect.size.y - 10.0;
        let bar_w = (rect.size.x - 16.0).max(32.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(rect.origin.x + 8.0, bar_y, bar_w, 4.0),
            radii: [2.0; 4],
            fill: MasteringDashboardColors::draw2d(colors.meter_track),
            stroke: MasteringDashboardColors::draw2d(colors.border_subtle),
            stroke_width: 0.5,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(rect.origin.x + 8.0, bar_y, (bar_w * cur_norm).max(2.0), 4.0),
            radii: [2.0; 4],
            fill: MasteringDashboardColors::draw2d(bar_color),
            stroke: MasteringDashboardColors::draw2d(bar_color),
            stroke_width: 0.5,
            opacity: 1.0,
        });
        let ref_x = rect.origin.x + 8.0 + bar_w * ref_norm;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(ref_x, bar_y - 2.0),
            end: Vec2::new(ref_x, bar_y + 6.0),
            color: MasteringDashboardColors::draw2d(colors.curve_reference),
            width: 1.5,
            opacity: 1.0,
        });
    }
}

#[must_use]
fn sanitize_db(db: f32) -> f32 {
    if db.is_finite() { db } else { 0.0 }
}

#[must_use]
fn band_index_to_x(index: usize, plot: Rect) -> f32 {
    let denom = (THIRD_OCTAVE_BAND_COUNT.saturating_sub(1)) as f32;
    let t = (index as f32 / denom).clamp(0.0, 1.0);
    plot.origin.x + 10.0 + t * (plot.size.x - 20.0).max(10.0)
}

#[must_use]
fn spectrum_db_to_y(db: f32, plot: Rect) -> f32 {
    let clamped = sanitize_db(db).clamp(SPECTRUM_DB_MIN, SPECTRUM_DB_MAX);
    let norm = (clamped - SPECTRUM_DB_MIN) / (SPECTRUM_DB_MAX - SPECTRUM_DB_MIN);
    plot.origin.y + 6.0 + (1.0 - norm) * (plot.size.y - 12.0).max(10.0)
}

#[must_use]
fn match_eq_db_to_y(delta_db: f32, plot: Rect) -> f32 {
    let clamped = sanitize_db(delta_db).clamp(-MATCH_EQ_DB_RANGE, MATCH_EQ_DB_RANGE);
    let norm = (clamped + MATCH_EQ_DB_RANGE) / (MATCH_EQ_DB_RANGE * 2.0);
    plot.origin.y + 6.0 + (1.0 - norm) * (plot.size.y - 12.0).max(10.0)
}
