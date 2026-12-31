use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::loudness_compliance_hud_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_BADGE_EMPTY_FILTER, COPY_BADGE_NO_PENALTY,
    COPY_BADGE_PENALTY, COPY_BTN_RESET, COPY_COL_GAIN, COPY_COL_PLATFORM, COPY_COL_PROJECTED,
    COPY_COL_STATUS, COPY_COL_TARGET, COPY_METRIC_CLIPPED, COPY_METRIC_DC_OFFSET,
    COPY_METRIC_HEAD_SILENCE, COPY_METRIC_INTEGRATED, COPY_METRIC_ISP, COPY_METRIC_LRA,
    COPY_METRIC_MOMENTARY, COPY_METRIC_SANITIZED, COPY_METRIC_SHORT_TERM, COPY_METRIC_TAIL_SILENCE,
    COPY_METRIC_TRUE_PEAK, COPY_SECTION_DIAGNOSTICS, COPY_SECTION_METRICS,
    COPY_SECTION_NORMALIZATION, COPY_SECTION_PLATFORMS, COPY_VIEW_SUBTITLE, COPY_VIEW_TITLE,
    density_label, filter_label, format_count_label, format_db_delta, format_dbtp,
    format_dc_offset, format_lra, format_lufs, format_silence_ms, format_summary_badge,
    platform_label, verdict_label,
};
use crate::views::loudness_compliance_hud_ui::layout::HudLayout;
use crate::views::loudness_compliance_hud_ui::state::{
    ComplianceFilter, ComplianceVerdict, HudDensityMode, HudRenderStats,
    LoudnessComplianceHudState, PRIMITIVE_BUDGET_CAP,
};
use crate::views::loudness_compliance_hud_ui::theme_bridge::LoudnessComplianceColors;
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::DawThemeId;

const fn canvas_key(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

pub const KEY_LOUDNESS_COMPLIANCE_ROOT: u64 = canvas_key("daw_loudness_compliance_hud_root");
pub const KEY_LOUDNESS_COMPLIANCE_CANVAS: u64 = canvas_key("daw_loudness_compliance_hud_canvas");

fn verdict_color(verdict: ComplianceVerdict, colors: &LoudnessComplianceColors) -> Rgba8 {
    match verdict {
        ComplianceVerdict::Passed => colors.status_success,
        ComplianceVerdict::Warning => colors.status_warning,
        ComplianceVerdict::Failed => colors.status_error,
    }
}

fn push_header(
    cmds: &mut Vec<Draw2dCommand>,
    state: &LoudnessComplianceHudState,
    layout: &HudLayout,
    colors: &LoudnessComplianceColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.header_rect,
        radii: [8.0; 4],
        fill: LoudnessComplianceColors::draw2d(colors.panel_bg),
        stroke: LoudnessComplianceColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.header_rect.origin.x + 14.0,
            layout.header_rect.origin.y + 8.0,
            220.0,
            20.0,
        ),
        COPY_VIEW_TITLE,
        15.0,
        LoudnessComplianceColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.header_rect.origin.x + 14.0,
            layout.header_rect.origin.y + 30.0,
            340.0,
            16.0,
        ),
        COPY_VIEW_SUBTITLE,
        10.0,
        LoudnessComplianceColors::draw2d(colors.text_secondary),
    ));

    let filters = [
        ComplianceFilter::All,
        ComplianceFilter::Passed,
        ComplianceFilter::Warning,
        ComplianceFilter::Failed,
    ];
    for (idx, rect) in layout.filter_rects.iter().enumerate() {
        let active = state.filter == filters[idx];
        let fill = if active {
            colors.accent_soft
        } else {
            colors.card_bg
        };
        let stroke = if active {
            colors.accent_primary
        } else {
            colors.border_subtle
        };
        let text_color = if active {
            colors.text_primary
        } else {
            colors.text_secondary
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: *rect,
            radii: [5.0; 4],
            fill: LoudnessComplianceColors::draw2d(fill),
            stroke: LoudnessComplianceColors::draw2d(stroke),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 6.0,
                rect.origin.y + 5.0,
                rect.size.x - 12.0,
                16.0,
            ),
            filter_label(filters[idx]),
            10.0,
            LoudnessComplianceColors::draw2d(text_color),
        ));
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.density_button_rect,
        radii: [5.0; 4],
        fill: LoudnessComplianceColors::draw2d(colors.card_bg),
        stroke: LoudnessComplianceColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.density_button_rect.origin.x + 8.0,
            layout.density_button_rect.origin.y + 6.0,
            layout.density_button_rect.size.x - 16.0,
            16.0,
        ),
        density_label(state.density_mode),
        10.0,
        LoudnessComplianceColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.reset_button_rect,
        radii: [5.0; 4],
        fill: LoudnessComplianceColors::draw2d(colors.card_bg),
        stroke: LoudnessComplianceColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.reset_button_rect.origin.x + 8.0,
            layout.reset_button_rect.origin.y + 6.0,
            layout.reset_button_rect.size.x - 16.0,
            16.0,
        ),
        COPY_BTN_RESET,
        10.0,
        LoudnessComplianceColors::draw2d(colors.text_primary),
    ));
}

fn push_metrics_strip(
    cmds: &mut Vec<Draw2dCommand>,
    state: &LoudnessComplianceHudState,
    layout: &HudLayout,
    colors: &LoudnessComplianceColors,
) {
    let r = layout.metrics_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: r,
        radii: [8.0; 4],
        fill: LoudnessComplianceColors::draw2d(colors.panel_bg),
        stroke: LoudnessComplianceColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(r.origin.x + 12.0, r.origin.y + 8.0, 220.0, 16.0),
        COPY_SECTION_METRICS,
        12.0,
        LoudnessComplianceColors::draw2d(colors.text_primary),
    ));

    let (passed, warning, failed) = state.verdict_counts();
    cmds.push(Draw2dCommand::text(
        Rect::new(r.origin.x + r.size.x - 240.0, r.origin.y + 8.0, 228.0, 16.0),
        format_summary_badge(passed, warning, failed),
        11.0,
        LoudnessComplianceColors::draw2d(colors.text_secondary),
    ));

    let m = state.metrics;
    let items: [(&str, String, Rgba8, f32); 5] = [
        (
            COPY_METRIC_INTEGRATED,
            format_lufs(m.integrated_lufs),
            colors.meter_green,
            ((m.integrated_lufs + 36.0) / 36.0).clamp(0.0, 1.0),
        ),
        (
            COPY_METRIC_SHORT_TERM,
            format_lufs(m.short_term_max_lufs),
            colors.accent_primary,
            ((m.short_term_max_lufs + 36.0) / 36.0).clamp(0.0, 1.0),
        ),
        (
            COPY_METRIC_MOMENTARY,
            format_lufs(m.momentary_max_lufs),
            colors.meter_yellow,
            ((m.momentary_max_lufs + 36.0) / 36.0).clamp(0.0, 1.0),
        ),
        (
            COPY_METRIC_TRUE_PEAK,
            format_dbtp(m.true_peak_dbtp),
            if m.true_peak_dbtp > -1.0 {
                colors.status_error
            } else {
                colors.status_success
            },
            ((m.true_peak_dbtp + 18.0) / 18.0).clamp(0.0, 1.0),
        ),
        (
            COPY_METRIC_LRA,
            format_lra(m.lra_lu),
            colors.lcd_digits,
            (m.lra_lu / 24.0).clamp(0.0, 1.0),
        ),
    ];

    for (idx, (label, value, accent, ratio)) in items.into_iter().enumerate() {
        let card = layout.metric_card_rects[idx];
        cmds.push(Draw2dCommand::RoundedRect {
            rect: card,
            radii: [6.0; 4],
            fill: LoudnessComplianceColors::draw2d(colors.card_bg),
            stroke: LoudnessComplianceColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                card.origin.x + 10.0,
                card.origin.y + 6.0,
                card.size.x - 20.0,
                14.0,
            ),
            label,
            10.0,
            LoudnessComplianceColors::draw2d(colors.text_secondary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                card.origin.x + 10.0,
                card.origin.y + 22.0,
                card.size.x - 20.0,
                18.0,
            ),
            value,
            13.0,
            LoudnessComplianceColors::draw2d(accent),
        ));
        if state.density_mode == HudDensityMode::Expanded {
            let bar_rect = Rect::new(
                card.origin.x + 10.0,
                card.origin.y + card.size.y - 12.0,
                (card.size.x - 20.0).max(20.0),
                6.0,
            );
            cmds.push(Draw2dCommand::RoundedRect {
                rect: bar_rect,
                radii: [3.0; 4],
                fill: LoudnessComplianceColors::draw2d(colors.meter_track),
                stroke: LoudnessComplianceColors::draw2d(colors.meter_track),
                stroke_width: 0.5,
                opacity: 1.0,
            });
            let fill_w = (bar_rect.size.x * ratio).max(2.0);
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(
                    bar_rect.origin.x,
                    bar_rect.origin.y,
                    fill_w,
                    bar_rect.size.y,
                ),
                radii: [3.0; 4],
                fill: LoudnessComplianceColors::draw2d(accent),
                stroke: LoudnessComplianceColors::draw2d(accent),
                stroke_width: 0.5,
                opacity: 1.0,
            });
        }
    }
}

fn push_platform_table(
    cmds: &mut Vec<Draw2dCommand>,
    state: &LoudnessComplianceHudState,
    layout: &HudLayout,
    colors: &LoudnessComplianceColors,
) {
    let table = layout.platform_table_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: table,
        radii: [8.0; 4],
        fill: LoudnessComplianceColors::draw2d(colors.panel_bg),
        stroke: LoudnessComplianceColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(table.origin.x + 12.0, table.origin.y + 10.0, 240.0, 18.0),
        COPY_SECTION_PLATFORMS,
        12.0,
        LoudnessComplianceColors::draw2d(colors.text_primary),
    ));

    let hdr_y = table.origin.y + 34.0;
    let x0 = table.origin.x + 18.0;
    let col_target = x0 + (table.size.x * 0.28);
    let col_gain = x0 + (table.size.x * 0.48);
    let col_proj = x0 + (table.size.x * 0.66);
    let col_status = x0 + (table.size.x * 0.84);

    cmds.push(Draw2dCommand::text(
        Rect::new(x0, hdr_y, 120.0, 14.0),
        COPY_COL_PLATFORM,
        10.0,
        LoudnessComplianceColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(col_target, hdr_y, 100.0, 14.0),
        COPY_COL_TARGET,
        10.0,
        LoudnessComplianceColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(col_gain, hdr_y, 100.0, 14.0),
        COPY_COL_GAIN,
        10.0,
        LoudnessComplianceColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(col_proj, hdr_y, 100.0, 14.0),
        COPY_COL_PROJECTED,
        10.0,
        LoudnessComplianceColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(col_status, hdr_y, 80.0, 14.0),
        COPY_COL_STATUS,
        10.0,
        LoudnessComplianceColors::draw2d(colors.text_secondary),
    ));

    let rows = state.filtered_evaluations();
    if rows.is_empty() {
        cmds.push(Draw2dCommand::text(
            Rect::new(x0, hdr_y + 36.0, table.size.x - 40.0, 20.0),
            COPY_BADGE_EMPTY_FILTER,
            12.0,
            LoudnessComplianceColors::draw2d(colors.text_secondary),
        ));
        return;
    }

    for (idx, eval) in rows.iter().enumerate() {
        let Some(row_rect) = layout.platform_row_rects.get(idx).copied() else {
            break;
        };
        let selected = eval.target == state.selected_platform;
        let fill = if selected {
            colors.selection_fill
        } else {
            colors.card_bg
        };
        let stroke = if selected {
            colors.selection_border
        } else {
            colors.border_subtle
        };
        let v_color = verdict_color(eval.verdict, colors);

        cmds.push(Draw2dCommand::RoundedRect {
            rect: row_rect,
            radii: [5.0; 4],
            fill: LoudnessComplianceColors::draw2d(fill),
            stroke: LoudnessComplianceColors::draw2d(stroke),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        let text_y = row_rect.origin.y + (row_rect.size.y - 16.0) * 0.5;
        cmds.push(Draw2dCommand::text(
            Rect::new(x0, text_y, 160.0, 16.0),
            platform_label(eval.target),
            11.0,
            LoudnessComplianceColors::draw2d(colors.text_primary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(col_target, text_y, 120.0, 16.0),
            format_lufs(eval.target.spec().target_lufs),
            10.0,
            LoudnessComplianceColors::draw2d(colors.text_secondary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(col_gain, text_y, 110.0, 16.0),
            format_db_delta(eval.gain_adjustment_db),
            10.0,
            LoudnessComplianceColors::draw2d(if eval.dynamic_penalty_applied {
                colors.status_warning
            } else {
                colors.text_primary
            }),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(col_proj, text_y, 110.0, 16.0),
            format_dbtp(eval.projected_true_peak_dbtp),
            10.0,
            LoudnessComplianceColors::draw2d(if eval.passes_true_peak {
                colors.status_success
            } else {
                colors.status_error
            }),
        ));
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                col_status - 4.0,
                row_rect.origin.y + 6.0,
                58.0,
                row_rect.size.y - 12.0,
            ),
            radii: [4.0; 4],
            fill: LoudnessComplianceColors::draw2d(v_color),
            stroke: LoudnessComplianceColors::draw2d(v_color),
            stroke_width: 0.5,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(col_status + 4.0, text_y, 46.0, 16.0),
            verdict_label(eval.verdict),
            10.0,
            LoudnessComplianceColors::draw2d(colors.text_on_accent),
        ));
    }
}

fn push_diagnostics_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &LoudnessComplianceHudState,
    layout: &HudLayout,
    colors: &LoudnessComplianceColors,
) {
    let panel = layout.diagnostics_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: LoudnessComplianceColors::draw2d(colors.panel_bg),
        stroke: LoudnessComplianceColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 12.0, panel.origin.y + 10.0, 220.0, 16.0),
        COPY_SECTION_DIAGNOSTICS,
        12.0,
        LoudnessComplianceColors::draw2d(colors.text_primary),
    ));

    let m = state.metrics;
    let rows: [(&str, String, Rgba8); 6] = [
        (
            COPY_METRIC_DC_OFFSET,
            format_dc_offset(m.dc_offset_max_abs),
            if state.dc_offset_exceeded() {
                colors.status_error
            } else {
                colors.status_success
            },
        ),
        (
            COPY_METRIC_CLIPPED,
            format_count_label(m.clipped_samples),
            if m.clipped_samples > 0 {
                colors.status_error
            } else {
                colors.status_success
            },
        ),
        (
            COPY_METRIC_ISP,
            format_count_label(m.intersample_peak_events),
            if m.intersample_peak_events > 2 {
                colors.status_warning
            } else {
                colors.status_success
            },
        ),
        (
            COPY_METRIC_HEAD_SILENCE,
            format_silence_ms(m.head_silence_ms),
            if state.head_silence_exceeded() {
                colors.status_warning
            } else {
                colors.text_primary
            },
        ),
        (
            COPY_METRIC_TAIL_SILENCE,
            format_silence_ms(m.tail_silence_ms),
            if state.tail_silence_exceeded() {
                colors.status_warning
            } else {
                colors.text_primary
            },
        ),
        (
            COPY_METRIC_SANITIZED,
            format_count_label(m.sanitized_non_finite_count),
            if m.sanitized_non_finite_count > 0 {
                colors.status_warning
            } else {
                colors.status_success
            },
        ),
    ];

    let row_count = rows.len();
    let step = ((panel.size.y - 40.0) / row_count as f32).min(28.0);
    for (idx, (label, value, color)) in rows.into_iter().enumerate() {
        let y = panel.origin.y + 34.0 + idx as f32 * step;
        cmds.push(Draw2dCommand::text(
            Rect::new(panel.origin.x + 14.0, y, 140.0, 16.0),
            label,
            10.0,
            LoudnessComplianceColors::draw2d(colors.text_secondary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(panel.origin.x + panel.size.x - 134.0, y, 120.0, 16.0),
            value,
            10.0,
            LoudnessComplianceColors::draw2d(color),
        ));
        if idx + 1 < row_count {
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(panel.origin.x + 12.0, y + step - 4.0),
                end: Vec2::new(panel.origin.x + panel.size.x - 12.0, y + step - 4.0),
                color: LoudnessComplianceColors::draw2d(colors.divider),
                width: 1.0,
                opacity: 0.6,
            });
        }
    }
}

fn push_normalization_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &LoudnessComplianceHudState,
    layout: &HudLayout,
    colors: &LoudnessComplianceColors,
) {
    let panel = layout.normalization_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: LoudnessComplianceColors::draw2d(colors.panel_bg),
        stroke: LoudnessComplianceColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 12.0, panel.origin.y + 10.0, 220.0, 16.0),
        COPY_SECTION_NORMALIZATION,
        12.0,
        LoudnessComplianceColors::draw2d(colors.text_primary),
    ));

    let Some(selected) = state.selected_evaluation() else {
        return;
    };

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            panel.origin.x + 12.0,
            panel.origin.y + 34.0,
            panel.size.x - 24.0,
            44.0,
        ),
        radii: [6.0; 4],
        fill: LoudnessComplianceColors::draw2d(colors.lcd_bg),
        stroke: LoudnessComplianceColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            panel.origin.x + 22.0,
            panel.origin.y + 40.0,
            panel.size.x - 44.0,
            14.0,
        ),
        platform_label(selected.target),
        10.0,
        LoudnessComplianceColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            panel.origin.x + 22.0,
            panel.origin.y + 56.0,
            panel.size.x - 44.0,
            18.0,
        ),
        format_db_delta(selected.gain_adjustment_db),
        13.0,
        LoudnessComplianceColors::draw2d(colors.lcd_digits),
    ));

    let badge_text = if selected.dynamic_penalty_applied {
        COPY_BADGE_PENALTY
    } else {
        COPY_BADGE_NO_PENALTY
    };
    let badge_color = if selected.dynamic_penalty_applied {
        colors.status_warning
    } else {
        colors.status_success
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            panel.origin.x + panel.size.x - 96.0,
            panel.origin.y + 46.0,
            74.0,
            20.0,
        ),
        radii: [4.0; 4],
        fill: LoudnessComplianceColors::draw2d(badge_color),
        stroke: LoudnessComplianceColors::draw2d(badge_color),
        stroke_width: 0.5,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            panel.origin.x + panel.size.x - 88.0,
            panel.origin.y + 49.0,
            58.0,
            14.0,
        ),
        badge_text,
        10.0,
        LoudnessComplianceColors::draw2d(colors.text_on_accent),
    ));

    let chart_top = panel.origin.y + 88.0;
    let bar_w = (panel.size.x - 28.0).max(80.0);
    let step = ((panel.size.y - 98.0) / 8.0).max(14.0).min(24.0);
    let zero_x = panel.origin.x + 14.0 + bar_w * 0.65;

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(zero_x, chart_top),
        end: Vec2::new(zero_x, chart_top + step * 8.0),
        color: LoudnessComplianceColors::draw2d(colors.border_strong),
        width: 1.0,
        opacity: 0.8,
    });

    for (idx, eval) in state.evaluations.values().enumerate() {
        let y = chart_top + idx as f32 * step;
        let track_rect = Rect::new(panel.origin.x + 14.0, y + 3.0, bar_w, (step - 6.0).max(6.0));
        cmds.push(Draw2dCommand::RoundedRect {
            rect: track_rect,
            radii: [3.0; 4],
            fill: LoudnessComplianceColors::draw2d(colors.meter_track),
            stroke: LoudnessComplianceColors::draw2d(colors.meter_track),
            stroke_width: 0.5,
            opacity: 1.0,
        });

        let gain = eval.gain_adjustment_db.clamp(-24.0, 12.0);
        let fill_color = verdict_color(eval.verdict, colors);
        let (fx, fw) = if gain >= 0.0 {
            let w = (gain / 12.0) * (bar_w * 0.35);
            (zero_x, w.max(2.0))
        } else {
            let w = (-gain / 24.0) * (bar_w * 0.65);
            (zero_x - w, w.max(2.0))
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(fx, y + 3.0, fw, (step - 6.0).max(6.0)),
            radii: [3.0; 4],
            fill: LoudnessComplianceColors::draw2d(fill_color),
            stroke: LoudnessComplianceColors::draw2d(fill_color),
            stroke_width: 0.5,
            opacity: 1.0,
        });
    }
}

#[must_use]
pub fn build_loudness_compliance_hud_commands_with_stats(
    state: &LoudnessComplianceHudState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> (Vec<Draw2dCommand>, HudRenderStats) {
    let layout = HudLayout::compute(viewport_size, state.density_mode);
    let colors = LoudnessComplianceColors::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(256);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.root_rect,
        radii: [10.0; 4],
        fill: LoudnessComplianceColors::draw2d(colors.canvas_bg),
        stroke: LoudnessComplianceColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let header_start = cmds.len();
    push_header(&mut cmds, state, &layout, &colors);
    let header_primitives = cmds.len().saturating_sub(header_start);

    let metrics_start = cmds.len();
    push_metrics_strip(&mut cmds, state, &layout, &colors);
    let metrics_primitives = cmds.len().saturating_sub(metrics_start);

    let table_start = cmds.len();
    push_platform_table(&mut cmds, state, &layout, &colors);
    let platform_table_primitives = cmds.len().saturating_sub(table_start);

    let diag_start = cmds.len();
    push_diagnostics_panel(&mut cmds, state, &layout, &colors);
    let diagnostics_primitives = cmds.len().saturating_sub(diag_start);

    let norm_start = cmds.len();
    push_normalization_panel(&mut cmds, state, &layout, &colors);
    let normalization_primitives = cmds.len().saturating_sub(norm_start);

    cmds.truncate(PRIMITIVE_BUDGET_CAP);
    let total_primitives = cmds.len();

    (
        cmds,
        HudRenderStats {
            header_primitives,
            metrics_primitives,
            platform_table_primitives,
            diagnostics_primitives,
            normalization_primitives,
            total_primitives,
        },
    )
}

#[must_use]
pub fn build_loudness_compliance_hud_commands(
    state: &LoudnessComplianceHudState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    build_loudness_compliance_hud_commands_with_stats(state, viewport_size, theme_id).0
}

pub fn build_loudness_compliance_hud_view(
    state: &LoudnessComplianceHudState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> usize {
    let layout = HudLayout::compute(viewport_size, state.density_mode);
    let colors = LoudnessComplianceColors::for_theme(state.theme_id);
    let (cmds, stats) =
        build_loudness_compliance_hud_commands_with_stats(state, viewport_size, state.theme_id);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_rect.size.x))
        .height(Dim::px(layout.root_rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_LOUDNESS_COMPLIANCE_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_LOUDNESS_COMPLIANCE_CANVAS,
            Some(Vec2::new(layout.root_rect.size.x, layout.root_rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_LOUDNESS_COMPLIANCE_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_LOUDNESS_COMPLIANCE_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats.total_primitives
}
