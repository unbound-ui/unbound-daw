use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy_catalog::{
    COPY_AUDIT_HINT_ERR, COPY_AUDIT_HINT_OK, COPY_COL_CATEGORY, COPY_COL_KEYHOLE_RATIO,
    COPY_COL_SEQ_LAYER, COPY_COL_SEVERITY, COPY_COL_SPATTER, COPY_DIGEST_EMPTY, COPY_DIGEST_PREFIX,
    COPY_DIST_TITLE, COPY_EMPTY_INCIDENTS, COPY_EMPTY_LAYERS, COPY_FOOTER_BUDGET_OK,
    COPY_FOOTER_BUDGET_OVER, COPY_FOOTER_COMBINED, COPY_FOOTER_HEADROOM, COPY_JOB_EMPTY,
    COPY_JOB_PREFIX, COPY_PAUSED_OR_SCRAP, COPY_RELEASE_APPROVED, COPY_RELEASE_BLOCKED,
    COPY_SELECTED_LAYER, COPY_THEME_DARK, COPY_THEME_HC, COPY_THEME_LIGHT, COPY_THEME_WARM,
    COPY_THRESHOLD_LABEL, COPY_UNIT_EVENT, COPY_UNIT_LAYER, UI_COPY_CATALOG,
};
use super::state::{
    LPBF_COMBINED_MAX_DRAW2D_OPS, LPBF_HOST_DRAW2D_LIMIT, LPBF_LEDGER_MAX_DRAW2D_OPS,
    LPBF_MAX_TREND_LAYERS, LPBF_MAX_VISIBLE_INCIDENTS, LpbfDefectCategoryView,
    LpbfLayerDispositionView, LpbfLedgerRenderOutput, LpbfLedgerViewState, StudioThemeKind,
    ViewportRect, sanitize_dimension, sanitize_origin, sanitize_pct, sanitize_ratio,
};

struct LedgerThemeStyle {
    stroke_base: f32,
    stroke_strong: f32,
    theme_label: &'static str,
    canvas_bg: Draw2dColor,
    panel_bg: Draw2dColor,
    card_bg: Draw2dColor,
    sunken_bg: Draw2dColor,
    border_subtle: Draw2dColor,
    divider: Draw2dColor,
    text_primary: Draw2dColor,
    text_secondary: Draw2dColor,
    accent: Draw2dColor,
    accent_soft: Draw2dColor,
    status_ok: Draw2dColor,
    status_ok_soft: Draw2dColor,
    status_warn: Draw2dColor,
    status_warn_soft: Draw2dColor,
    status_error: Draw2dColor,
    status_error_soft: Draw2dColor,
    none: Draw2dColor,
}

fn resolve_theme_style(theme: StudioThemeKind) -> LedgerThemeStyle {
    let tokens = StudioThemeTokens::for_theme(theme);
    let is_hc = tokens.id.is_high_contrast();
    let (stroke_base, stroke_strong, theme_label) = match tokens.id {
        DawThemeId::Dark => (1.0, 1.8, COPY_THEME_DARK),
        DawThemeId::Light => (1.0, 1.8, COPY_THEME_LIGHT),
        DawThemeId::WarmAnalog => (1.1, 1.9, COPY_THEME_WARM),
        DawThemeId::HighContrast => (1.75, 2.6, COPY_THEME_HC),
    };
    let canvas_bg = if is_hc {
        Draw2dColor::Token(Token::SURFACE_SUNKEN)
    } else {
        Draw2dColor::Token(Token::SURFACE)
    };
    let border_subtle = if is_hc {
        Draw2dColor::Token(Token::OUTLINE_STRONG)
    } else {
        Draw2dColor::Token(Token::CARD_BORDER)
    };
    let accent = if matches!(tokens.id, DawThemeId::WarmAnalog) {
        Draw2dColor::Token(Token::WARNING)
    } else {
        Draw2dColor::Token(Token::ACCENT)
    };
    LedgerThemeStyle {
        stroke_base,
        stroke_strong,
        theme_label,
        canvas_bg,
        panel_bg: Draw2dColor::Token(Token::HEADER_BG),
        card_bg: Draw2dColor::Token(Token::SURFACE_RAISED),
        sunken_bg: Draw2dColor::Token(Token::SURFACE_SUNKEN),
        border_subtle,
        divider: Draw2dColor::Token(Token::DIVIDER),
        text_primary: Draw2dColor::Token(Token::TEXT_PRIMARY),
        text_secondary: Draw2dColor::Token(Token::TEXT_SECONDARY),
        accent,
        accent_soft: Draw2dColor::Token(Token::ACCENT_SOFT),
        status_ok: Draw2dColor::Token(Token::SUCCESS),
        status_ok_soft: Draw2dColor::Token(Token::SUCCESS_SOFT),
        status_warn: Draw2dColor::Token(Token::WARNING),
        status_warn_soft: Draw2dColor::Token(Token::WARNING_SOFT),
        status_error: Draw2dColor::Token(Token::ERROR),
        status_error_soft: Draw2dColor::Token(Token::ERROR_SOFT),
        none: Draw2dColor::Token(Token::NONE),
    }
}

fn clamped_rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(x, y, w.max(0.0), h.max(0.0))
}

fn push_card(cmds: &mut Vec<Draw2dCommand>, rect: Rect, style: &LedgerThemeStyle) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [7.0; 4],
        fill: style.card_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });
}

fn push_badge(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    fill: Draw2dColor,
    stroke: Draw2dColor,
    text_color: Draw2dColor,
    stroke_width: f32,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill,
        stroke,
        stroke_width,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            rect.origin.x + 8.0,
            rect.origin.y + 4.0,
            (rect.width() - 16.0).max(0.0),
            (rect.height() - 6.0).max(0.0),
        ),
        label,
        10.5,
        text_color,
    ));
}

fn disposition_label(disposition: LpbfLayerDispositionView) -> &'static str {
    match disposition {
        LpbfLayerDispositionView::PassNominal => UI_COPY_CATALOG.status_pass,
        LpbfLayerDispositionView::HoldForCtInspection => UI_COPY_CATALOG.status_hold_ct,
        LpbfLayerDispositionView::AutoPausedRecoaterFault => UI_COPY_CATALOG.status_paused_fault,
        LpbfLayerDispositionView::ScrapLayerExceeded => UI_COPY_CATALOG.status_scrap,
    }
}

fn disposition_colors(
    disposition: LpbfLayerDispositionView,
    style: &LedgerThemeStyle,
) -> (Draw2dColor, Draw2dColor) {
    match disposition {
        LpbfLayerDispositionView::PassNominal => (style.status_ok, style.status_ok_soft),
        LpbfLayerDispositionView::HoldForCtInspection => {
            (style.status_warn, style.status_warn_soft)
        }
        LpbfLayerDispositionView::AutoPausedRecoaterFault
        | LpbfLayerDispositionView::ScrapLayerExceeded => {
            (style.status_error, style.status_error_soft)
        }
    }
}

fn category_label(category: LpbfDefectCategoryView) -> &'static str {
    match category {
        LpbfDefectCategoryView::KeyholePorosityCluster => UI_COPY_CATALOG.category_keyhole,
        LpbfDefectCategoryView::LackOfFusionZone => UI_COPY_CATALOG.category_lof,
        LpbfDefectCategoryView::ExcessiveSpatterPlume => UI_COPY_CATALOG.category_spatter,
        LpbfDefectCategoryView::RecoaterBladeImpact => UI_COPY_CATALOG.category_recoater,
        LpbfDefectCategoryView::ArgonShieldDrop => UI_COPY_CATALOG.category_argon,
    }
}

fn severity_colors(score: u8, style: &LedgerThemeStyle) -> (Draw2dColor, Draw2dColor) {
    if score >= 75 {
        (style.status_error, style.status_error_soft)
    } else if score >= 45 {
        (style.status_warn, style.status_warn_soft)
    } else {
        (style.accent, style.accent_soft)
    }
}

fn push_header_bar(
    cmds: &mut Vec<Draw2dCommand>,
    ox: f32,
    oy: f32,
    width: f32,
    pad: f32,
    state: &LpbfLedgerViewState,
    style: &LedgerThemeStyle,
) {
    let header_h = 58.0;
    cmds.push(Draw2dCommand::Rect {
        rect: clamped_rect(ox, oy, width, header_h),
        fill: style.panel_bg,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(ox, oy + header_h),
        end: Vec2::new(ox + width, oy + header_h),
        color: style.divider,
        width: style.stroke_base,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(ox + pad, oy + 13.0, 5.0, 32.0),
        radii: [2.5; 4],
        fill: style.accent,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(ox + pad + 14.0, oy + 9.0, (width * 0.42).max(160.0), 22.0),
        UI_COPY_CATALOG.panel_title,
        16.0,
        style.text_primary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(ox + pad + 14.0, oy + 32.0, (width * 0.48).max(180.0), 16.0),
        UI_COPY_CATALOG.panel_subtitle,
        10.5,
        style.text_secondary,
    ));

    let export_w = 104.0;
    let export_x = ox + width - pad - export_w;
    push_badge(
        cmds,
        clamped_rect(export_x, oy + 15.0, export_w, 28.0),
        UI_COPY_CATALOG.action_export_report,
        style.accent_soft,
        style.accent,
        style.accent,
        style.stroke_base,
    );

    let theme_w = 68.0;
    let theme_x = export_x - 8.0 - theme_w;
    push_badge(
        cmds,
        clamped_rect(theme_x, oy + 15.0, theme_w, 28.0),
        style.theme_label,
        style.sunken_bg,
        style.border_subtle,
        style.text_secondary,
        style.stroke_base,
    );

    let job_w = 196.0;
    let job_x = theme_x - 10.0 - job_w;
    if job_x > ox + pad + 260.0 {
        let job_name = if state.build_job_label.trim().is_empty() {
            COPY_JOB_EMPTY
        } else {
            state.build_job_label.trim()
        };
        let job_text = format!("{COPY_JOB_PREFIX}: {job_name}");
        push_badge(
            cmds,
            clamped_rect(job_x, oy + 15.0, job_w, 28.0),
            &job_text,
            style.card_bg,
            style.border_subtle,
            style.text_primary,
            style.stroke_base,
        );
    }
}

fn push_kpi_card(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    value: &str,
    accent_color: Draw2dColor,
    style: &LedgerThemeStyle,
) {
    push_card(cmds, rect, style);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(
            rect.origin.x,
            rect.origin.y + 10.0,
            3.5,
            (rect.height() - 20.0).max(0.0),
        ),
        radii: [1.5; 4],
        fill: accent_color,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            rect.origin.x + 14.0,
            rect.origin.y + 11.0,
            (rect.width() - 24.0).max(0.0),
            16.0,
        ),
        label,
        10.5,
        style.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            rect.origin.x + 14.0,
            rect.origin.y + 33.0,
            (rect.width() - 24.0).max(0.0),
            26.0,
        ),
        value,
        19.0,
        accent_color,
    ));
}

fn push_summary_row(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &LpbfLedgerViewState,
    style: &LedgerThemeStyle,
) {
    let gap = 10.0;
    let mean_density = sanitize_pct(state.mean_estimated_density_pct, 0.0);
    let min_density = sanitize_pct(state.min_estimated_density_pct, 0.0);
    let threshold = sanitize_pct(state.density_pass_threshold_pct, 99.5);
    let card_w = ((rect.width() - gap * 3.0) / 4.0).max(40.0);

    let mean_color = if mean_density >= threshold {
        style.status_ok
    } else {
        style.status_warn
    };
    let min_color = if min_density >= threshold {
        style.status_ok
    } else {
        style.status_error
    };
    let hold_color = if state.hold_layers > 0 {
        style.status_warn
    } else {
        style.text_primary
    };

    let mean_text = format!("{mean_density:.2}%");
    let min_text = format!("{min_density:.2}%");
    let pass_text = format!("{} {COPY_UNIT_LAYER}", state.pass_layers);
    let hold_text = format!("{} {COPY_UNIT_LAYER}", state.hold_layers);

    push_kpi_card(
        cmds,
        clamped_rect(rect.origin.x, rect.origin.y, card_w, rect.height()),
        UI_COPY_CATALOG.label_mean_density,
        &mean_text,
        mean_color,
        style,
    );
    push_kpi_card(
        cmds,
        clamped_rect(
            rect.origin.x + card_w + gap,
            rect.origin.y,
            card_w,
            rect.height(),
        ),
        UI_COPY_CATALOG.label_min_density,
        &min_text,
        min_color,
        style,
    );
    push_kpi_card(
        cmds,
        clamped_rect(
            rect.origin.x + (card_w + gap) * 2.0,
            rect.origin.y,
            card_w,
            rect.height(),
        ),
        UI_COPY_CATALOG.label_pass_layers,
        &pass_text,
        style.status_ok,
        style,
    );
    push_kpi_card(
        cmds,
        clamped_rect(
            rect.origin.x + (card_w + gap) * 3.0,
            rect.origin.y,
            card_w,
            rect.height(),
        ),
        UI_COPY_CATALOG.label_hold_layers,
        &hold_text,
        hold_color,
        style,
    );
}

fn push_density_trend_card(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &LpbfLedgerViewState,
    style: &LedgerThemeStyle,
) {
    push_card(cmds, rect, style);
    let pad = 14.0;
    cmds.push(Draw2dCommand::text(
        clamped_rect(rect.origin.x + pad, rect.origin.y + 10.0, 180.0, 18.0),
        UI_COPY_CATALOG.section_density_trend,
        12.5,
        style.text_primary,
    ));

    let threshold = sanitize_pct(state.density_pass_threshold_pct, 99.5);
    let threshold_label = format!("{COPY_THRESHOLD_LABEL} {threshold:.1}%");
    push_badge(
        cmds,
        clamped_rect(
            rect.origin.x + rect.width() - pad - 122.0,
            rect.origin.y + 8.0,
            122.0,
            22.0,
        ),
        &threshold_label,
        style.status_ok_soft,
        style.status_ok,
        style.status_ok,
        style.stroke_base,
    );

    if let Some(selected_layer) = state.selected_layer_index {
        let sel_label = format!("{COPY_SELECTED_LAYER} {selected_layer}");
        push_badge(
            cmds,
            clamped_rect(
                rect.origin.x + rect.width() - pad - 244.0,
                rect.origin.y + 8.0,
                114.0,
                22.0,
            ),
            &sel_label,
            style.accent_soft,
            style.accent,
            style.accent,
            style.stroke_base,
        );
    }

    let plot_x = rect.origin.x + 54.0;
    let plot_y = rect.origin.y + 42.0;
    let plot_w = (rect.width() - 54.0 - pad).max(40.0);
    let plot_h = (rect.height() - 84.0).max(40.0);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(plot_x, plot_y, plot_w, plot_h),
        radii: [4.0; 4],
        fill: style.sunken_bg,
        stroke: style.border_subtle,
        stroke_width: style.stroke_base,
        opacity: 1.0,
    });

    let scale_min = 95.0_f32;
    let scale_max = 100.0_f32;
    let ticks = [100.0_f32, 99.0_f32, 98.0_f32, 97.0_f32, 96.0_f32, 95.0_f32];
    for tick in ticks {
        let t = ((scale_max - tick) / (scale_max - scale_min)).clamp(0.0, 1.0);
        let gy = plot_y + plot_h * t;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(plot_x, gy),
            end: Vec2::new(plot_x + plot_w, gy),
            color: style.divider,
            width: 0.75,
            opacity: 0.55,
        });
        let tick_text = format!("{tick:.0}%");
        cmds.push(Draw2dCommand::text(
            clamped_rect(rect.origin.x + pad, gy - 7.0, 36.0, 14.0),
            &tick_text,
            9.5,
            style.text_secondary,
        ));
    }

    let th_t = ((scale_max - threshold) / (scale_max - scale_min)).clamp(0.0, 1.0);
    let th_y = plot_y + plot_h * th_t;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(plot_x, th_y),
        end: Vec2::new(plot_x + plot_w, th_y),
        color: style.status_ok,
        width: style.stroke_strong,
        opacity: 0.9,
    });

    let start_idx = state
        .recent_layers
        .len()
        .saturating_sub(LPBF_MAX_TREND_LAYERS);
    let visible = &state.recent_layers[start_idx..];

    if visible.is_empty() {
        cmds.push(Draw2dCommand::text(
            clamped_rect(
                plot_x + 16.0,
                plot_y + plot_h * 0.45,
                (plot_w - 32.0).max(0.0),
                18.0,
            ),
            COPY_EMPTY_LAYERS,
            11.5,
            style.text_secondary,
        ));
    } else {
        let slot_w = plot_w / (visible.len() as f32);
        let bar_gap = (slot_w * 0.22).clamp(1.5, 4.0);
        let bar_w = (slot_w - bar_gap).max(2.0);
        for (idx, point) in visible.iter().enumerate() {
            let density = sanitize_pct(point.estimated_density_pct, scale_min);
            let norm = ((density - scale_min) / (scale_max - scale_min)).clamp(0.05, 1.0);
            let bar_h = plot_h * norm;
            let bx = plot_x + (idx as f32) * slot_w + bar_gap * 0.5;
            let by = plot_y + plot_h - bar_h;
            let is_selected = state.selected_layer_index == Some(point.layer_index);
            let (fg, _) = disposition_colors(point.disposition, style);
            let stroke = if is_selected {
                style.text_primary
            } else {
                style.none
            };
            let stroke_width = if is_selected {
                style.stroke_strong
            } else {
                0.0
            };
            cmds.push(Draw2dCommand::RoundedRect {
                rect: clamped_rect(bx, by, bar_w, bar_h),
                radii: [2.0, 2.0, 0.0, 0.0],
                fill: fg,
                stroke,
                stroke_width,
                opacity: 1.0,
            });
            if !matches!(point.disposition, LpbfLayerDispositionView::PassNominal) {
                cmds.push(Draw2dCommand::Circle {
                    center: Vec2::new(bx + bar_w * 0.5, (by - 6.0).max(plot_y + 4.0)),
                    radius: 2.5,
                    fill: fg,
                    stroke: style.none,
                    stroke_width: 0.0,
                    opacity: 1.0,
                });
            }
        }
    }

    let legend_y = rect.origin.y + rect.height() - 28.0;
    let items = [
        (LpbfLayerDispositionView::PassNominal, style.status_ok),
        (
            LpbfLayerDispositionView::HoldForCtInspection,
            style.status_warn,
        ),
        (
            LpbfLayerDispositionView::AutoPausedRecoaterFault,
            style.status_error,
        ),
        (
            LpbfLayerDispositionView::ScrapLayerExceeded,
            style.status_error,
        ),
    ];
    let mut lx = plot_x;
    for (disp, color) in items {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(lx, legend_y + 4.0, 10.0, 10.0),
            radii: [2.0; 4],
            fill: color,
            stroke: style.none,
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            clamped_rect(lx + 14.0, legend_y + 1.0, 96.0, 16.0),
            disposition_label(disp),
            10.0,
            style.text_secondary,
        ));
        lx += 116.0;
    }
}

fn push_incident_timeline_card(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &LpbfLedgerViewState,
    style: &LedgerThemeStyle,
) {
    push_card(cmds, rect, style);
    let pad = 14.0;
    cmds.push(Draw2dCommand::text(
        clamped_rect(rect.origin.x + pad, rect.origin.y + 10.0, 200.0, 18.0),
        UI_COPY_CATALOG.section_incident_timeline,
        12.5,
        style.text_primary,
    ));

    let count_badge = format!("{} {COPY_UNIT_EVENT}", state.incidents.len());
    push_badge(
        cmds,
        clamped_rect(
            rect.origin.x + rect.width() - pad - 76.0,
            rect.origin.y + 8.0,
            76.0,
            22.0,
        ),
        &count_badge,
        style.sunken_bg,
        style.border_subtle,
        style.text_secondary,
        style.stroke_base,
    );

    let header_y = rect.origin.y + 38.0;
    let header_h = 26.0;
    let inner_x = rect.origin.x + pad;
    let inner_w = (rect.width() - pad * 2.0).max(40.0);

    cmds.push(Draw2dCommand::Rect {
        rect: clamped_rect(inner_x, header_y, inner_w, header_h),
        fill: style.sunken_bg,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    let col_seq_x = inner_x + 8.0;
    let col_cat_x = inner_x + inner_w * 0.21;
    let col_sev_x = inner_x + inner_w * 0.45;
    let col_kh_x = inner_x + inner_w * 0.69;
    let col_sp_x = inner_x + inner_w * 0.85;

    cmds.push(Draw2dCommand::text(
        clamped_rect(col_seq_x, header_y + 6.0, 88.0, 14.0),
        COPY_COL_SEQ_LAYER,
        10.0,
        style.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(col_cat_x, header_y + 6.0, 96.0, 14.0),
        COPY_COL_CATEGORY,
        10.0,
        style.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(col_sev_x, header_y + 6.0, 96.0, 14.0),
        COPY_COL_SEVERITY,
        10.0,
        style.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(col_kh_x, header_y + 6.0, 76.0, 14.0),
        COPY_COL_KEYHOLE_RATIO,
        10.0,
        style.text_secondary,
    ));
    cmds.push(Draw2dCommand::text(
        clamped_rect(col_sp_x, header_y + 6.0, 68.0, 14.0),
        COPY_COL_SPATTER,
        10.0,
        style.text_secondary,
    ));

    let body_y = header_y + header_h + 2.0;
    let row_h = ((rect.height() - (body_y - rect.origin.y) - 10.0)
        / (LPBF_MAX_VISIBLE_INCIDENTS as f32))
        .clamp(22.0, 32.0);
    let visible_count = state.incidents.len().min(LPBF_MAX_VISIBLE_INCIDENTS);

    if visible_count == 0 {
        cmds.push(Draw2dCommand::text(
            clamped_rect(
                inner_x + 12.0,
                body_y + 34.0,
                (inner_w - 24.0).max(0.0),
                18.0,
            ),
            COPY_EMPTY_INCIDENTS,
            11.0,
            style.text_secondary,
        ));
        return;
    }

    for (idx, row) in state.incidents.iter().take(visible_count).enumerate() {
        let ry = body_y + (idx as f32) * row_h;
        if idx % 2 == 1 {
            cmds.push(Draw2dCommand::Rect {
                rect: clamped_rect(inner_x, ry, inner_w, row_h),
                fill: style.sunken_bg,
                stroke: style.none,
                stroke_width: 0.0,
                opacity: 0.5,
            });
        } else {
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(inner_x, ry + row_h),
                end: Vec2::new(inner_x + inner_w, ry + row_h),
                color: style.divider,
                width: 0.75,
                opacity: 0.55,
            });
        }

        let (sev_fg, sev_bg) = severity_colors(row.severity_score, style);
        cmds.push(Draw2dCommand::Rect {
            rect: clamped_rect(inner_x, ry + 4.0, 3.0, (row_h - 8.0).max(0.0)),
            fill: sev_fg,
            stroke: style.none,
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let seq_text = format!(
            "#{} / {}{COPY_UNIT_LAYER}",
            row.incident_seq, row.layer_index
        );
        cmds.push(Draw2dCommand::text(
            clamped_rect(col_seq_x, ry + (row_h - 14.0) * 0.5, 96.0, 14.0),
            &seq_text,
            10.5,
            style.text_primary,
        ));

        push_badge(
            cmds,
            clamped_rect(
                col_cat_x,
                ry + 3.0,
                (inner_w * 0.21).min(116.0),
                (row_h - 6.0).max(16.0),
            ),
            category_label(row.category),
            sev_bg,
            sev_fg,
            sev_fg,
            0.85,
        );

        let bar_track_w = (inner_w * 0.14).clamp(44.0, 90.0);
        let bar_y = ry + (row_h - 7.0) * 0.5;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(col_sev_x, bar_y, bar_track_w, 7.0),
            radii: [3.5; 4],
            fill: style.sunken_bg,
            stroke: style.border_subtle,
            stroke_width: 0.6,
            opacity: 1.0,
        });
        let sev_ratio = (f32::from(row.severity_score.min(100))) / 100.0;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(col_sev_x, bar_y, (bar_track_w * sev_ratio).max(3.0), 7.0),
            radii: [3.5; 4],
            fill: sev_fg,
            stroke: style.none,
            stroke_width: 0.0,
            opacity: 1.0,
        });
        let sev_text = format!("{}", row.severity_score.min(100));
        cmds.push(Draw2dCommand::text(
            clamped_rect(
                col_sev_x + bar_track_w + 6.0,
                ry + (row_h - 14.0) * 0.5,
                32.0,
                14.0,
            ),
            &sev_text,
            10.0,
            sev_fg,
        ));

        let kh_text = format!("{:.2}", sanitize_ratio(row.peak_keyhole_ratio));
        cmds.push(Draw2dCommand::text(
            clamped_rect(col_kh_x, ry + (row_h - 14.0) * 0.5, 64.0, 14.0),
            &kh_text,
            10.5,
            style.text_primary,
        ));

        let sp_text = format!("{}", row.spatter_count);
        cmds.push(Draw2dCommand::text(
            clamped_rect(col_sp_x, ry + (row_h - 14.0) * 0.5, 60.0, 14.0),
            &sp_text,
            10.5,
            style.text_primary,
        ));
    }
}

fn push_chain_audit_card(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &LpbfLedgerViewState,
    style: &LedgerThemeStyle,
) {
    push_card(cmds, rect, style);
    let pad = 14.0;
    cmds.push(Draw2dCommand::text(
        clamped_rect(rect.origin.x + pad, rect.origin.y + 10.0, 200.0, 18.0),
        UI_COPY_CATALOG.section_chain_audit,
        12.5,
        style.text_primary,
    ));

    let (audit_label, audit_fg, audit_bg, audit_hint) = if state.chain_verified {
        (
            UI_COPY_CATALOG.audit_verified,
            style.status_ok,
            style.status_ok_soft,
            COPY_AUDIT_HINT_OK,
        )
    } else {
        (
            UI_COPY_CATALOG.audit_broken,
            style.status_error,
            style.status_error_soft,
            COPY_AUDIT_HINT_ERR,
        )
    };
    push_badge(
        cmds,
        clamped_rect(
            rect.origin.x + pad,
            rect.origin.y + 38.0,
            (rect.width() - pad * 2.0).max(40.0),
            28.0,
        ),
        audit_label,
        audit_bg,
        audit_fg,
        audit_fg,
        style.stroke_base,
    );

    let (release_label, rel_fg, rel_bg) = if state.overall_release_approved {
        (COPY_RELEASE_APPROVED, style.status_ok, style.status_ok_soft)
    } else {
        (
            COPY_RELEASE_BLOCKED,
            style.status_error,
            style.status_error_soft,
        )
    };
    push_badge(
        cmds,
        clamped_rect(
            rect.origin.x + pad,
            rect.origin.y + 74.0,
            (rect.width() - pad * 2.0).max(40.0),
            26.0,
        ),
        release_label,
        rel_bg,
        rel_fg,
        rel_fg,
        style.stroke_base,
    );

    cmds.push(Draw2dCommand::text(
        clamped_rect(
            rect.origin.x + pad,
            rect.origin.y + 108.0,
            (rect.width() - pad * 2.0).max(40.0),
            32.0,
        ),
        audit_hint,
        10.0,
        style.text_secondary,
    ));

    let digest_value = if state.head_chain_digest_hex.trim().is_empty() {
        COPY_DIGEST_EMPTY
    } else {
        state.head_chain_digest_hex.trim()
    };
    let digest_text = format!("{COPY_DIGEST_PREFIX}: {digest_value}");
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clamped_rect(
            rect.origin.x + pad,
            rect.origin.y + 144.0,
            (rect.width() - pad * 2.0).max(40.0),
            26.0,
        ),
        radii: [4.0; 4],
        fill: style.sunken_bg,
        stroke: style.border_subtle,
        stroke_width: 0.75,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            rect.origin.x + pad + 8.0,
            rect.origin.y + 150.0,
            (rect.width() - pad * 2.0 - 16.0).max(20.0),
            14.0,
        ),
        &digest_text,
        10.0,
        style.text_primary,
    ));

    let dist_y = rect.origin.y + 184.0;
    cmds.push(Draw2dCommand::text(
        clamped_rect(
            rect.origin.x + pad,
            dist_y,
            (rect.width() - pad * 2.0).max(40.0),
            16.0,
        ),
        COPY_DIST_TITLE,
        11.0,
        style.text_primary,
    ));

    let denom = state.total_layers_recorded.max(1) as f32;
    let track_w = (rect.width() - pad * 2.0).max(40.0);
    let dist_items = [
        (
            UI_COPY_CATALOG.status_pass,
            state.pass_layers,
            style.status_ok,
        ),
        (
            UI_COPY_CATALOG.status_hold_ct,
            state.hold_layers,
            style.status_warn,
        ),
        (
            COPY_PAUSED_OR_SCRAP,
            state.paused_or_scrap_layers,
            style.status_error,
        ),
    ];
    for (idx, (label, count, color)) in dist_items.iter().enumerate() {
        let iy = dist_y + 24.0 + (idx as f32) * 32.0;
        if iy + 26.0 > rect.origin.y + rect.height() {
            break;
        }
        let item_text = format!("{label}  {count} {COPY_UNIT_LAYER}");
        cmds.push(Draw2dCommand::text(
            clamped_rect(rect.origin.x + pad, iy, track_w, 14.0),
            &item_text,
            10.0,
            style.text_secondary,
        ));
        cmds.push(Draw2dCommand::RoundedRect {
            rect: clamped_rect(rect.origin.x + pad, iy + 16.0, track_w, 7.0),
            radii: [3.5; 4],
            fill: style.sunken_bg,
            stroke: style.border_subtle,
            stroke_width: 0.6,
            opacity: 1.0,
        });
        let ratio = (*count as f32 / denom).clamp(0.0, 1.0);
        if ratio > 0.0 {
            cmds.push(Draw2dCommand::RoundedRect {
                rect: clamped_rect(
                    rect.origin.x + pad,
                    iy + 16.0,
                    (track_w * ratio).max(3.0),
                    7.0,
                ),
                radii: [3.5; 4],
                fill: *color,
                stroke: style.none,
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
    }
}

fn push_footer_bar(
    cmds: &mut Vec<Draw2dCommand>,
    ox: f32,
    oy: f32,
    width: f32,
    footer_h: f32,
    pad: f32,
    projected_ops: usize,
    style: &LedgerThemeStyle,
) {
    cmds.push(Draw2dCommand::Rect {
        rect: clamped_rect(ox, oy, width, footer_h),
        fill: style.panel_bg,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(ox, oy),
        end: Vec2::new(ox + width, oy),
        color: style.divider,
        width: style.stroke_base,
        opacity: 1.0,
    });
    let within_budget = projected_ops <= LPBF_LEDGER_MAX_DRAW2D_OPS;
    let status_text = if within_budget {
        COPY_FOOTER_BUDGET_OK
    } else {
        COPY_FOOTER_BUDGET_OVER
    };
    let status_color = if within_budget {
        style.status_ok
    } else {
        style.status_error
    };
    cmds.push(Draw2dCommand::text(
        clamped_rect(ox + pad, oy + 10.0, 220.0, 16.0),
        status_text,
        10.5,
        status_color,
    ));
    let budget_summary = format!(
        "{projected_ops}/{LPBF_LEDGER_MAX_DRAW2D_OPS}  |  {COPY_FOOTER_COMBINED} {LPBF_COMBINED_MAX_DRAW2D_OPS}  |  {COPY_FOOTER_HEADROOM} {LPBF_HOST_DRAW2D_LIMIT}"
    );
    cmds.push(Draw2dCommand::text(
        clamped_rect(ox + width - pad - 340.0, oy + 10.0, 340.0, 16.0),
        &budget_summary,
        10.0,
        style.text_secondary,
    ));
}

pub fn render_lpbf_layer_ledger_view(
    state: &LpbfLedgerViewState,
    viewport: ViewportRect,
    theme: StudioThemeKind,
) -> LpbfLedgerRenderOutput {
    let ox = sanitize_origin(viewport.x);
    let oy = sanitize_origin(viewport.y);
    let width = sanitize_dimension(viewport.width, 1280.0);
    let height = sanitize_dimension(viewport.height, 760.0);
    let style = resolve_theme_style(theme);
    let pad = 16.0;
    let gap = 12.0;
    let header_h = 58.0;
    let footer_h = 36.0;
    let summary_h = 72.0;

    let mut commands = Vec::with_capacity(320);

    commands.push(Draw2dCommand::Rect {
        rect: clamped_rect(ox, oy, width, height),
        fill: style.canvas_bg,
        stroke: style.none,
        stroke_width: 0.0,
        opacity: 1.0,
    });

    push_header_bar(&mut commands, ox, oy, width, pad, state, &style);

    let content_x = ox + pad;
    let content_w = (width - pad * 2.0).max(80.0);
    let summary_y = oy + header_h + gap;
    push_summary_row(
        &mut commands,
        clamped_rect(content_x, summary_y, content_w, summary_h),
        state,
        &style,
    );

    let remaining_h = (height - header_h - footer_h - summary_h - gap * 4.0).max(180.0);
    let trend_h = (remaining_h * 0.44).clamp(160.0, 260.0);
    let trend_y = summary_y + summary_h + gap;
    push_density_trend_card(
        &mut commands,
        clamped_rect(content_x, trend_y, content_w, trend_h),
        state,
        &style,
    );

    let bottom_y = trend_y + trend_h + gap;
    let bottom_h = (oy + height - footer_h - gap - bottom_y).max(160.0);
    let audit_w = (content_w * 0.30).clamp(240.0, 360.0);
    let timeline_w = (content_w - audit_w - gap).max(200.0);

    push_incident_timeline_card(
        &mut commands,
        clamped_rect(content_x, bottom_y, timeline_w, bottom_h),
        state,
        &style,
    );
    push_chain_audit_card(
        &mut commands,
        clamped_rect(content_x + timeline_w + gap, bottom_y, audit_w, bottom_h),
        state,
        &style,
    );

    let projected_ops = commands.len().saturating_add(4);
    push_footer_bar(
        &mut commands,
        ox,
        oy + height - footer_h,
        width,
        footer_h,
        pad,
        projected_ops,
        &style,
    );

    let op_count = commands.len();
    LpbfLedgerRenderOutput { commands, op_count }
}
