use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::cinema_xcurve_analyzer_ui::copy::{
    COPY_BAND_FAIL, COPY_BAND_PASS, COPY_BYPASS_ACTIVE, COPY_BYPASS_INACTIVE,
    COPY_MAX_ERROR_PREFIX, COPY_SELECTED_BAND_PREFIX, COPY_UNIT_CUBIC_METER, COPY_UNIT_DB,
    format_freq_label_zh, lookup_copy, theme_label_zh,
};
use crate::views::cinema_xcurve_analyzer_ui::state::{
    CINEMA_XCURVE_UI_BAND_COUNT, CINEMA_XCURVE_UI_DRAW2D_BUDGET, CinemaXCurveAnalyzerState,
    CinemaXCurveRenderStats, MAX_SCREEN_HF_COMP_DB, MIN_SCREEN_HF_COMP_DB,
};
use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};

const DB_MIN: f32 = -20.0;
const DB_MAX: f32 = 8.0;
const GRID_DB_TICKS: [f32; 7] = [6.0, 3.0, 0.0, -3.0, -6.0, -12.0, -18.0];

struct AnalyzerPalette {
    canvas_bg: Draw2dColor,
    panel_bg: Draw2dColor,
    card_bg: Draw2dColor,
    plot_bg: Draw2dColor,
    border_subtle: Draw2dColor,
    border_strong: Draw2dColor,
    focus_ring: Draw2dColor,
    text_primary: Draw2dColor,
    text_secondary: Draw2dColor,
    text_on_accent: Draw2dColor,
    accent_primary: Draw2dColor,
    accent_soft: Draw2dColor,
    grid_line: Draw2dColor,
    grid_zero: Draw2dColor,
    target_line: Draw2dColor,
    tolerance_line: Draw2dColor,
    measured_line: Draw2dColor,
    predicted_line: Draw2dColor,
    bar_ok: Draw2dColor,
    bar_err: Draw2dColor,
    bar_selected: Draw2dColor,
    status_ok: Draw2dColor,
    status_err: Draw2dColor,
    status_warn: Draw2dColor,
    transparent: Draw2dColor,
}

impl AnalyzerPalette {
    fn from_theme(theme_id: DawThemeId) -> Self {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        Self {
            canvas_bg: tokens.surface.canvas.to_draw2d(),
            panel_bg: tokens.surface.panel.to_draw2d(),
            card_bg: tokens.surface.card.to_draw2d(),
            plot_bg: tokens.acoustic_meter.track_bg.to_draw2d(),
            border_subtle: tokens.border.subtle.to_draw2d(),
            border_strong: tokens.border.strong.to_draw2d(),
            focus_ring: tokens.border.focus_ring.to_draw2d(),
            text_primary: tokens.text.primary.to_draw2d(),
            text_secondary: tokens.text.secondary.to_draw2d(),
            text_on_accent: tokens.text.on_accent.to_draw2d(),
            accent_primary: tokens.accent.primary.to_draw2d(),
            accent_soft: tokens.accent.soft.to_draw2d(),
            grid_line: tokens.timeline.grid_beat.with_alpha(120).to_draw2d(),
            grid_zero: tokens.border.strong.to_draw2d(),
            target_line: tokens.waveform.envelope_line.to_draw2d(),
            tolerance_line: tokens.timeline.grid_bar.with_alpha(190).to_draw2d(),
            measured_line: tokens.status.warning.to_draw2d(),
            predicted_line: tokens.accent.primary.to_draw2d(),
            bar_ok: tokens.tracks[0].fill.with_alpha(125).to_draw2d(),
            bar_err: tokens.status.error.with_alpha(180).to_draw2d(),
            bar_selected: tokens.accent.primary.with_alpha(220).to_draw2d(),
            status_ok: tokens.status.success.to_draw2d(),
            status_err: tokens.status.error.to_draw2d(),
            status_warn: tokens.status.warning.to_draw2d(),
            transparent: Draw2dColor::Token(Token::NONE),
        }
    }
}

fn db_to_y(db: f32, plot_rect: Rect) -> f32 {
    let clamped = if db.is_finite() {
        db.clamp(DB_MIN, DB_MAX)
    } else {
        0.0
    };
    let ratio = (clamped - DB_MIN) / (DB_MAX - DB_MIN);
    plot_rect.origin.y + plot_rect.size.y * (1.0 - ratio)
}

fn band_center_x(index: usize, count: usize, plot_rect: Rect) -> f32 {
    if count <= 1 {
        return plot_rect.origin.x + plot_rect.size.x * 0.5;
    }
    let step = plot_rect.size.x / count as f32;
    plot_rect.origin.x + step * (index as f32 + 0.5)
}

fn push_polyline(
    cmds: &mut Vec<Draw2dCommand>,
    points: &[Vec2],
    color: Draw2dColor,
    width: f32,
    opacity: f32,
) {
    for pair in points.windows(2) {
        cmds.push(Draw2dCommand::Line {
            start: pair[0],
            end: pair[1],
            color,
            width,
            opacity,
        });
    }
}

fn push_header(
    cmds: &mut Vec<Draw2dCommand>,
    state: &CinemaXCurveAnalyzerState,
    theme_id: DawThemeId,
    header_rect: Rect,
    palette: &AnalyzerPalette,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: header_rect,
        radii: [8.0; 4],
        fill: palette.panel_bg,
        stroke: palette.border_subtle,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let title_text = format!("{} · {}", lookup_copy("panel_title"), state.hall_name);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            header_rect.origin.x + 14.0,
            header_rect.origin.y + 8.0,
            (header_rect.size.x - 280.0).max(160.0),
            20.0,
        ),
        title_text,
        14.0,
        palette.text_primary,
    ));

    let meta_text = format!(
        "{}: {}  |  {}: {}  |  {}: {:.0} {COPY_UNIT_CUBIC_METER}  |  {}",
        lookup_copy("standard_label"),
        state.standard_label_zh,
        lookup_copy("screen_kind_label"),
        state.screen_kind_label_zh,
        lookup_copy("volume_label"),
        if state.volume_m3.is_finite() {
            state.volume_m3.max(0.0)
        } else {
            0.0
        },
        theme_label_zh(theme_id),
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            header_rect.origin.x + 14.0,
            header_rect.origin.y + 30.0,
            (header_rect.size.x - 280.0).max(160.0),
            16.0,
        ),
        meta_text,
        11.0,
        palette.text_secondary,
    ));

    let badge_w = 236.0_f32.min((header_rect.size.x * 0.36).max(120.0));
    let badge_rect = Rect::new(
        header_rect.origin.x + header_rect.size.x - badge_w - 12.0,
        header_rect.origin.y + 12.0,
        badge_w,
        28.0,
    );
    let badge_color = if state.overall_compliant {
        palette.status_ok
    } else {
        palette.status_err
    };
    let badge_copy = if state.overall_compliant {
        lookup_copy("status_compliant")
    } else {
        lookup_copy("status_non_compliant")
    };

    cmds.push(Draw2dCommand::RoundedRect {
        rect: badge_rect,
        radii: [6.0; 4],
        fill: badge_color,
        stroke: palette.transparent,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            badge_rect.origin.x + 10.0,
            badge_rect.origin.y + 6.0,
            (badge_rect.size.x - 20.0).max(80.0),
            16.0,
        ),
        badge_copy,
        11.0,
        palette.text_on_accent,
    ));
}

fn push_legend_row(cmds: &mut Vec<Draw2dCommand>, legend_rect: Rect, palette: &AnalyzerPalette) {
    let entries = [
        (lookup_copy("target_curve_legend"), palette.target_line),
        (lookup_copy("tolerance_band_legend"), palette.tolerance_line),
        (lookup_copy("measured_curve_legend"), palette.measured_line),
        (
            lookup_copy("predicted_curve_legend"),
            palette.predicted_line,
        ),
    ];
    let slot_w = (legend_rect.size.x / entries.len() as f32).max(90.0);
    for (idx, (label, swatch)) in entries.iter().enumerate() {
        let x = legend_rect.origin.x + idx as f32 * slot_w;
        let y = legend_rect.origin.y + legend_rect.size.y * 0.5;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, y),
            end: Vec2::new(x + 18.0, y),
            color: *swatch,
            width: 2.5,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(x + 24.0, legend_rect.origin.y + 2.0, slot_w - 28.0, 16.0),
            *label,
            11.0,
            palette.text_secondary,
        ));
    }
}

fn push_plot(
    cmds: &mut Vec<Draw2dCommand>,
    state: &CinemaXCurveAnalyzerState,
    plot_card: Rect,
    palette: &AnalyzerPalette,
) -> usize {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot_card,
        radii: [8.0; 4],
        fill: palette.card_bg,
        stroke: palette.border_subtle,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let legend_rect = Rect::new(
        plot_card.origin.x + 16.0,
        plot_card.origin.y + 8.0,
        (plot_card.size.x - 32.0).max(200.0),
        20.0,
    );
    push_legend_row(cmds, legend_rect, palette);

    let plot_rect = Rect::new(
        plot_card.origin.x + 52.0,
        plot_card.origin.y + 34.0,
        (plot_card.size.x - 68.0).max(160.0),
        (plot_card.size.y - 62.0).max(120.0),
    );
    cmds.push(Draw2dCommand::Rect {
        rect: plot_rect,
        fill: palette.plot_bg,
        stroke: palette.border_strong,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for &db in &GRID_DB_TICKS {
        let y = db_to_y(db, plot_rect);
        let is_zero = db.abs() < 0.01;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot_rect.origin.x, y),
            end: Vec2::new(plot_rect.origin.x + plot_rect.size.x, y),
            color: if is_zero {
                palette.grid_zero
            } else {
                palette.grid_line
            },
            width: if is_zero { 1.25 } else { 0.75 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(plot_card.origin.x + 8.0, y - 7.0, 40.0, 14.0),
            format!("{db:+.0}"),
            10.0,
            palette.text_secondary,
        ));
    }

    let rendered_bands = state.bands.len().min(CINEMA_XCURVE_UI_BAND_COUNT);
    if rendered_bands == 0 {
        return 0;
    }

    let step = plot_rect.size.x / rendered_bands as f32;
    let bar_w = (step * 0.52).clamp(2.0, 22.0);
    let zero_y = db_to_y(0.0, plot_rect);

    let mut upper_pts = Vec::with_capacity(rendered_bands);
    let mut lower_pts = Vec::with_capacity(rendered_bands);
    let mut target_pts = Vec::with_capacity(rendered_bands);
    let mut measured_pts = Vec::with_capacity(rendered_bands);
    let mut predicted_pts = Vec::with_capacity(rendered_bands);

    for (idx, band) in state.bands.iter().take(rendered_bands).enumerate() {
        let cx = band_center_x(idx, rendered_bands, plot_rect);
        if idx % 5 == 0 || idx == rendered_bands - 1 {
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(cx, plot_rect.origin.y),
                end: Vec2::new(cx, plot_rect.origin.y + plot_rect.size.y),
                color: palette.grid_line,
                width: 0.75,
                opacity: 0.85,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    cx - 22.0,
                    plot_rect.origin.y + plot_rect.size.y + 5.0,
                    44.0,
                    14.0,
                ),
                format_freq_label_zh(band.center_hz),
                9.5,
                palette.text_secondary,
            ));
        }

        let active_db = if state.bypass_eq {
            band.measured_db
        } else {
            band.predicted_db
        };
        let bar_y = db_to_y(active_db, plot_rect);
        let top_y = bar_y.min(zero_y);
        let bar_h = (bar_y - zero_y).abs().max(2.0);
        let is_selected = state.selected_band == Some(band.band_index);
        let fill = if is_selected {
            palette.bar_selected
        } else if band.within_tolerance {
            palette.bar_ok
        } else {
            palette.bar_err
        };
        let stroke = if is_selected {
            palette.focus_ring
        } else {
            palette.transparent
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(cx - bar_w * 0.5, top_y, bar_w, bar_h),
            radii: [2.0; 4],
            fill,
            stroke,
            stroke_width: if is_selected { 1.5 } else { 0.0 },
            opacity: 1.0,
        });

        upper_pts.push(Vec2::new(cx, db_to_y(band.upper_tol_db, plot_rect)));
        lower_pts.push(Vec2::new(cx, db_to_y(band.lower_tol_db, plot_rect)));
        target_pts.push(Vec2::new(cx, db_to_y(band.target_db, plot_rect)));
        measured_pts.push(Vec2::new(cx, db_to_y(band.measured_db, plot_rect)));
        predicted_pts.push(Vec2::new(cx, db_to_y(band.predicted_db, plot_rect)));
    }

    push_polyline(cmds, &upper_pts, palette.tolerance_line, 1.25, 0.85);
    push_polyline(cmds, &lower_pts, palette.tolerance_line, 1.25, 0.85);
    push_polyline(cmds, &target_pts, palette.target_line, 2.0, 1.0);
    push_polyline(cmds, &measured_pts, palette.measured_line, 1.75, 0.92);
    push_polyline(
        cmds,
        &predicted_pts,
        palette.predicted_line,
        if state.bypass_eq { 1.0 } else { 2.25 },
        if state.bypass_eq { 0.35 } else { 1.0 },
    );

    if let Some(selected_idx) = state.selected_band
        && let Some(band) = state
            .bands
            .iter()
            .take(rendered_bands)
            .find(|b| b.band_index == selected_idx)
        && let Some(pos) = state
            .bands
            .iter()
            .take(rendered_bands)
            .position(|b| b.band_index == selected_idx)
    {
        let cx = band_center_x(pos, rendered_bands, plot_rect);
        let active_db = if state.bypass_eq {
            band.measured_db
        } else {
            band.predicted_db
        };
        let cy = db_to_y(active_db, plot_rect);
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(cx, cy),
            radius: 5.5,
            fill: if band.within_tolerance {
                palette.accent_primary
            } else {
                palette.status_err
            },
            stroke: palette.focus_ring,
            stroke_width: 1.5,
            opacity: 1.0,
        });
    }

    rendered_bands
}

fn push_controls(
    cmds: &mut Vec<Draw2dCommand>,
    state: &CinemaXCurveAnalyzerState,
    ctrl_rect: Rect,
    palette: &AnalyzerPalette,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: ctrl_rect,
        radii: [8.0; 4],
        fill: palette.panel_bg,
        stroke: palette.border_subtle,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let comp_val = if state.screen_hf_comp_db.is_finite() {
        state
            .screen_hf_comp_db
            .clamp(MIN_SCREEN_HF_COMP_DB, MAX_SCREEN_HF_COMP_DB)
    } else {
        0.0
    };
    let ratio =
        (comp_val - MIN_SCREEN_HF_COMP_DB) / (MAX_SCREEN_HF_COMP_DB - MIN_SCREEN_HF_COMP_DB);

    cmds.push(Draw2dCommand::text(
        Rect::new(
            ctrl_rect.origin.x + 14.0,
            ctrl_rect.origin.y + 9.0,
            220.0,
            16.0,
        ),
        format!(
            "{}: {:+.1} {COPY_UNIT_DB}",
            lookup_copy("screen_comp_label"),
            comp_val
        ),
        11.5,
        palette.text_primary,
    ));

    let slider_x = ctrl_rect.origin.x + 14.0;
    let slider_y = ctrl_rect.origin.y + 32.0;
    let slider_w = (ctrl_rect.size.x * 0.32).clamp(120.0, 280.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(slider_x, slider_y, slider_w, 8.0),
        radii: [4.0; 4],
        fill: palette.plot_bg,
        stroke: palette.border_subtle,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(slider_x, slider_y, (slider_w * ratio).max(4.0), 8.0),
        radii: [4.0; 4],
        fill: palette.accent_primary,
        stroke: palette.transparent,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(slider_x + slider_w * ratio, slider_y + 4.0),
        radius: 6.5,
        fill: palette.accent_primary,
        stroke: palette.focus_ring,
        stroke_width: 1.5,
        opacity: 1.0,
    });

    let err_info = if let Some(sel) = state.selected_band
        && let Some(band) = state.bands.iter().find(|b| b.band_index == sel)
    {
        let status = if band.within_tolerance {
            COPY_BAND_PASS
        } else {
            COPY_BAND_FAIL
        };
        format!(
            "{COPY_SELECTED_BAND_PREFIX}: {} ({status})  |  {COPY_MAX_ERROR_PREFIX}: {:.1} {COPY_UNIT_DB}",
            format_freq_label_zh(band.center_hz),
            state.max_abs_error_db
        )
    } else {
        format!(
            "{COPY_MAX_ERROR_PREFIX}: {:.1} {COPY_UNIT_DB}",
            state.max_abs_error_db
        )
    };
    let info_x = slider_x + slider_w + 18.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(info_x, ctrl_rect.origin.y + 18.0, 260.0, 18.0),
        err_info,
        11.0,
        palette.text_secondary,
    ));

    let btn_h = 28.0_f32;
    let btn_y = ctrl_rect.origin.y + (ctrl_rect.size.y - btn_h) * 0.5;
    let auto_eq_w = 138.0_f32;
    let bypass_w = 112.0_f32;
    let auto_eq_rect = Rect::new(
        ctrl_rect.origin.x + ctrl_rect.size.x - auto_eq_w - 14.0,
        btn_y,
        auto_eq_w,
        btn_h,
    );
    let bypass_rect = Rect::new(
        auto_eq_rect.origin.x - bypass_w - 10.0,
        btn_y,
        bypass_w,
        btn_h,
    );

    cmds.push(Draw2dCommand::RoundedRect {
        rect: bypass_rect,
        radii: [6.0; 4],
        fill: if state.bypass_eq {
            palette.status_warn
        } else {
            palette.accent_soft
        },
        stroke: palette.border_strong,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            bypass_rect.origin.x + 8.0,
            bypass_rect.origin.y + 6.0,
            bypass_rect.size.x - 16.0,
            16.0,
        ),
        if state.bypass_eq {
            COPY_BYPASS_ACTIVE
        } else {
            COPY_BYPASS_INACTIVE
        },
        10.5,
        palette.text_primary,
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: auto_eq_rect,
        radii: [6.0; 4],
        fill: palette.accent_primary,
        stroke: palette.transparent,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            auto_eq_rect.origin.x + 12.0,
            auto_eq_rect.origin.y + 6.0,
            auto_eq_rect.size.x - 24.0,
            16.0,
        ),
        lookup_copy("action_apply_auto_eq"),
        11.0,
        palette.text_on_accent,
    ));
}

#[must_use]
pub fn build_cinema_xcurve_analyzer_commands(
    state: &CinemaXCurveAnalyzerState,
    theme_id: DawThemeId,
    viewport_w: f32,
    viewport_h: f32,
) -> (Vec<Draw2dCommand>, CinemaXCurveRenderStats) {
    if !viewport_w.is_finite() || !viewport_h.is_finite() || viewport_w <= 0.0 || viewport_h <= 0.0
    {
        return (
            Vec::new(),
            CinemaXCurveRenderStats {
                primitive_count: 0,
                rendered_bands: 0,
                within_budget: true,
            },
        );
    }

    let w = viewport_w.max(640.0);
    let h = viewport_h.max(400.0);
    let pad = 12.0_f32;
    let gap = 10.0_f32;
    let header_h = 54.0_f32;
    let ctrl_h = 54.0_f32;

    let palette = AnalyzerPalette::from_theme(theme_id);
    let mut cmds = Vec::with_capacity(CINEMA_XCURVE_UI_DRAW2D_BUDGET);

    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, w, h),
        fill: palette.canvas_bg,
        stroke: palette.transparent,
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let header_rect = Rect::new(pad, pad, w - pad * 2.0, header_h);
    push_header(&mut cmds, state, theme_id, header_rect, &palette);

    let ctrl_rect = Rect::new(pad, h - pad - ctrl_h, w - pad * 2.0, ctrl_h);
    let plot_y = pad + header_h + gap;
    let plot_h = (ctrl_rect.origin.y - gap - plot_y).max(160.0);
    let plot_card = Rect::new(pad, plot_y, w - pad * 2.0, plot_h);

    let rendered_bands = push_plot(&mut cmds, state, plot_card, &palette);
    push_controls(&mut cmds, state, ctrl_rect, &palette);

    let within_budget = cmds.len() <= CINEMA_XCURVE_UI_DRAW2D_BUDGET;
    cmds.truncate(CINEMA_XCURVE_UI_DRAW2D_BUDGET);
    let primitive_count = cmds.len();

    (
        cmds,
        CinemaXCurveRenderStats {
            primitive_count,
            rendered_bands,
            within_budget,
        },
    )
}
