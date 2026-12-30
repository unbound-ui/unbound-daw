use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};
use crate::views::vinyl_cut_qc_panel_ui::copy::{
    COPY_ACCEL_LABEL, COPY_CHECKLIST_EMPTY, COPY_PANEL_SUBTITLE, COPY_PHASE_LEGEND,
    COPY_SUMMARY_CRIT, COPY_SUMMARY_SAFE, COPY_SUMMARY_WARN, COPY_VELOCITY_LABEL,
    CutQcCopyKey, RIAA_BAND_LABELS_ZH, copy_text, format_db_offset, format_norm_percent,
    format_phase_correlation, level_label_zh,
};
use crate::views::vinyl_cut_qc_panel_ui::state::{
    CUT_QC_PANEL_MAX_PRIMITIVES, CutQcChecklistRow, CutQcViewError, VinylCutQcPanelState,
};

fn borderless_rect(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    radius: f32,
    fill: Draw2dColor,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [radius; 4],
        fill,
        stroke: fill,
        stroke_width: 0.0,
        opacity: 1.0,
    });
}

fn bordered_rect(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    radius: f32,
    fill: Draw2dColor,
    stroke: Draw2dColor,
    stroke_width: f32,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [radius; 4],
        fill,
        stroke,
        stroke_width,
        opacity: 1.0,
    });
}

fn level_colors(level: u8, tokens: &StudioThemeTokens) -> (Rgba8, Rgba8) {
    match level {
        0 => (tokens.status.success, tokens.status.success_soft),
        1 => (tokens.status.warning, tokens.status.warning_soft),
        _ => (tokens.status.error, tokens.status.error_soft),
    }
}

fn norm_status_color(norm: f32, tokens: &StudioThemeTokens) -> Rgba8 {
    if norm >= 0.92 {
        tokens.acoustic_meter.red
    } else if norm >= 0.75 {
        tokens.acoustic_meter.yellow
    } else {
        tokens.acoustic_meter.green
    }
}

fn correlation_status_color(corr: f32, tokens: &StudioThemeTokens) -> Rgba8 {
    if corr < 0.2 {
        tokens.status.error
    } else if corr < 0.65 {
        tokens.status.warning
    } else {
        tokens.status.success
    }
}

fn push_header(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    ready: bool,
    tokens: &StudioThemeTokens,
) {
    bordered_rect(
        cmds,
        rect,
        8.0,
        tokens.surface.card.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );

    let title_w = (rect.size.x - 160.0).max(120.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 8.0, title_w, 18.0),
        copy_text(CutQcCopyKey::PanelTitle),
        14.0,
        tokens.text.primary.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 28.0, title_w, 14.0),
        COPY_PANEL_SUBTITLE,
        9.5,
        tokens.text.secondary.to_draw2d(),
    ));

    let badge_w = 122.0;
    let badge_h = 26.0;
    let badge_x = rect.origin.x + rect.size.x - badge_w - 14.0;
    let badge_y = rect.origin.y + (rect.size.y - badge_h) * 0.5;
    let (badge_fg, badge_bg, badge_label) = if ready {
        (
            tokens.status.success,
            tokens.status.success_soft,
            copy_text(CutQcCopyKey::ReadyBadge),
        )
    } else {
        (
            tokens.status.error,
            tokens.status.error_soft,
            copy_text(CutQcCopyKey::BlockedBadge),
        )
    };
    bordered_rect(
        cmds,
        Rect::new(badge_x, badge_y, badge_w, badge_h),
        13.0,
        badge_bg.to_draw2d(),
        badge_fg.to_draw2d(),
        1.0,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(badge_x + 12.0, badge_y + 6.0, badge_w - 24.0, 14.0),
        badge_label,
        10.0,
        badge_fg.to_draw2d(),
    ));
}

fn push_riaa_section(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    offsets_db: &[f32; 8],
    tokens: &StudioThemeTokens,
) {
    bordered_rect(
        cmds,
        rect,
        8.0,
        tokens.surface.card.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 8.0, 220.0, 16.0),
        copy_text(CutQcCopyKey::RiaaMeterHeader),
        11.5,
        tokens.text.primary.to_draw2d(),
    ));

    let pad_x = 14.0;
    let chart_x = rect.origin.x + pad_x;
    let chart_w = (rect.size.x - pad_x * 2.0).max(160.0);
    let chart_top = rect.origin.y + 34.0;
    let chart_h = (rect.size.y - 68.0).max(40.0);
    let mid_y = chart_top + chart_h * 0.5;

    borderless_rect(
        cmds,
        Rect::new(chart_x, mid_y - 0.5, chart_w, 1.0),
        0.5,
        tokens.border.divider.to_draw2d(),
    );

    let gap = 8.0;
    let band_w = ((chart_w - gap * 7.0) / 8.0).max(12.0);
    let max_half_h = (chart_h * 0.5 - 2.0).max(8.0);

    for (i, raw_db) in offsets_db.iter().enumerate() {
        let db = VinylCutQcPanelState::sanitize_offset_db(*raw_db);
        let bx = chart_x + i as f32 * (band_w + gap);

        borderless_rect(
            cmds,
            Rect::new(bx, chart_top, band_w, chart_h),
            3.0,
            tokens.acoustic_meter.track_bg.to_draw2d(),
        );

        let ratio = (db.abs() / 3.0).clamp(0.0, 1.0);
        let bar_h = (ratio * max_half_h).max(3.0);
        let bar_y = if db >= 0.0 { mid_y - bar_h } else { mid_y };
        let bar_color = if db.abs() >= 1.5 {
            tokens.acoustic_meter.red
        } else if db.abs() >= 0.8 {
            tokens.acoustic_meter.yellow
        } else {
            tokens.acoustic_meter.green
        };
        borderless_rect(
            cmds,
            Rect::new(bx + 2.0, bar_y, (band_w - 4.0).max(4.0), bar_h),
            2.0,
            bar_color.to_draw2d(),
        );

        let val_text = format_db_offset(db);
        cmds.push(Draw2dCommand::text(
            Rect::new(bx - 2.0, chart_top + chart_h + 3.0, band_w + 4.0, 12.0),
            &val_text,
            8.0,
            tokens.lcd.primary_digits.to_draw2d(),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(bx - 2.0, chart_top + chart_h + 16.0, band_w + 4.0, 12.0),
            RIAA_BAND_LABELS_ZH[i],
            8.0,
            tokens.acoustic_meter.scale_text.to_draw2d(),
        ));
    }
}

fn push_gauge_row(
    cmds: &mut Vec<Draw2dCommand>,
    x: f32,
    y: f32,
    w: f32,
    label: &str,
    raw_norm: f32,
    tokens: &StudioThemeTokens,
) {
    let norm = VinylCutQcPanelState::sanitize_unit_norm(raw_norm);
    let accent = norm_status_color(norm, tokens);

    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(x + 5.0, y + 7.0),
        radius: 4.0,
        fill: accent.to_draw2d(),
        stroke: accent.to_draw2d(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(x + 14.0, y, (w - 86.0).max(80.0), 14.0),
        label,
        9.5,
        tokens.text.secondary.to_draw2d(),
    ));
    let pct_text = format_norm_percent(norm);
    cmds.push(Draw2dCommand::text(
        Rect::new(x + w - 58.0, y, 58.0, 14.0),
        &pct_text,
        9.5,
        tokens.lcd.primary_digits.to_draw2d(),
    ));

    let bar_y = y + 18.0;
    borderless_rect(
        cmds,
        Rect::new(x, bar_y, w, 9.0),
        4.5,
        tokens.acoustic_meter.track_bg.to_draw2d(),
    );
    let fill_w = (w * norm).max(4.0);
    borderless_rect(
        cmds,
        Rect::new(x, bar_y, fill_w, 9.0),
        4.5,
        accent.to_draw2d(),
    );
    let warn_x = x + w * 0.75;
    borderless_rect(
        cmds,
        Rect::new(warn_x, bar_y - 2.0, 2.0, 13.0),
        1.0,
        tokens.acoustic_meter.peak_hold.to_draw2d(),
    );
}

fn push_dynamics_section(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    state: &VinylCutQcPanelState,
    tokens: &StudioThemeTokens,
) {
    bordered_rect(
        cmds,
        rect,
        8.0,
        tokens.surface.card.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 8.0, 220.0, 16.0),
        copy_text(CutQcCopyKey::AccelWarningHeader),
        11.5,
        tokens.text.primary.to_draw2d(),
    ));

    let inner_x = rect.origin.x + 14.0;
    let inner_w = (rect.size.x - 28.0).max(160.0);

    push_gauge_row(
        cmds,
        inner_x,
        rect.origin.y + 34.0,
        inner_w,
        COPY_VELOCITY_LABEL,
        state.peak_velocity_norm,
        tokens,
    );
    push_gauge_row(
        cmds,
        inner_x,
        rect.origin.y + 72.0,
        inner_w,
        COPY_ACCEL_LABEL,
        state.peak_acceleration_norm,
        tokens,
    );

    let (summary_text, summary_color) = if state.has_critical_blocker() {
        (COPY_SUMMARY_CRIT, tokens.status.error)
    } else if state.has_warning() {
        (COPY_SUMMARY_WARN, tokens.status.warning)
    } else {
        (COPY_SUMMARY_SAFE, tokens.status.success)
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(inner_x, rect.origin.y + 108.0, inner_w, 14.0),
        summary_text,
        9.0,
        summary_color.to_draw2d(),
    ));
}

fn push_phase_section(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    raw_corr: f32,
    tokens: &StudioThemeTokens,
) {
    bordered_rect(
        cmds,
        rect,
        8.0,
        tokens.surface.card.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 8.0, 220.0, 16.0),
        copy_text(CutQcCopyKey::PhaseCorrHeader),
        11.5,
        tokens.text.primary.to_draw2d(),
    ));

    let corr = VinylCutQcPanelState::sanitize_correlation(raw_corr);
    let color = correlation_status_color(corr, tokens);
    let corr_text = format_phase_correlation(corr);
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + rect.size.x - 68.0, rect.origin.y + 8.0, 56.0, 16.0),
        &corr_text,
        11.5,
        color.to_draw2d(),
    ));

    let bar_x = rect.origin.x + 14.0;
    let bar_w = (rect.size.x - 28.0).max(160.0);
    let bar_y = rect.origin.y + 36.0;
    let bar_h = 12.0;

    borderless_rect(
        cmds,
        Rect::new(bar_x, bar_y, bar_w, bar_h),
        6.0,
        tokens.acoustic_meter.track_bg.to_draw2d(),
    );

    let safe_x = bar_x + bar_w * 0.825;
    let safe_w = bar_w * 0.175;
    borderless_rect(
        cmds,
        Rect::new(safe_x, bar_y, safe_w, bar_h),
        4.0,
        tokens.status.success_soft.to_draw2d(),
    );

    let center_x = bar_x + bar_w * 0.5;
    let norm_pos = (corr + 1.0) * 0.5;
    let marker_x = bar_x + bar_w * norm_pos;
    let fill_x = center_x.min(marker_x);
    let fill_w = (marker_x - center_x).abs().max(3.0);
    borderless_rect(
        cmds,
        Rect::new(fill_x, bar_y + 1.5, fill_w, bar_h - 3.0),
        3.0,
        color.to_draw2d(),
    );

    borderless_rect(
        cmds,
        Rect::new(center_x - 1.0, bar_y - 3.0, 2.0, bar_h + 6.0),
        1.0,
        tokens.border.strong.to_draw2d(),
    );
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(marker_x, bar_y + bar_h * 0.5),
        radius: 6.0,
        fill: color.to_draw2d(),
        stroke: tokens.surface.card.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(bar_x, bar_y + 18.0, bar_w, 13.0),
        COPY_PHASE_LEGEND,
        8.5,
        tokens.text.secondary.to_draw2d(),
    ));
}

fn push_checklist_row(
    cmds: &mut Vec<Draw2dCommand>,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    row: &CutQcChecklistRow,
    tokens: &StudioThemeTokens,
) {
    let (fg, bg) = level_colors(row.level, tokens);
    bordered_rect(
        cmds,
        Rect::new(x, y, w, h),
        5.0,
        tokens.surface.panel.to_draw2d(),
        tokens.border.divider.to_draw2d(),
        0.6,
    );
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(x + 12.0, y + h * 0.5),
        radius: 4.0,
        fill: fg.to_draw2d(),
        stroke: fg.to_draw2d(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(x + 24.0, y + (h - 13.0) * 0.5, 58.0, 13.0),
        &row.code,
        9.0,
        tokens.lcd.secondary_label.to_draw2d(),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(x + 86.0, y + (h - 13.0) * 0.5, (w - 160.0).max(80.0), 13.0),
        &row.label_zh,
        9.5,
        tokens.text.primary.to_draw2d(),
    ));
    let pill_w = 54.0;
    let pill_h = 18.0;
    let pill_x = x + w - pill_w - 8.0;
    let pill_y = y + (h - pill_h) * 0.5;
    bordered_rect(
        cmds,
        Rect::new(pill_x, pill_y, pill_w, pill_h),
        9.0,
        bg.to_draw2d(),
        fg.to_draw2d(),
        0.8,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(pill_x + 12.0, pill_y + 3.0, pill_w - 24.0, 12.0),
        level_label_zh(row.level),
        8.5,
        fg.to_draw2d(),
    ));
}

fn push_checklist_section(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    rows: &[CutQcChecklistRow],
    tokens: &StudioThemeTokens,
) {
    bordered_rect(
        cmds,
        rect,
        8.0,
        tokens.surface.card.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 8.0, 220.0, 16.0),
        copy_text(CutQcCopyKey::ChecklistHeader),
        11.5,
        tokens.text.primary.to_draw2d(),
    ));

    let inner_x = rect.origin.x + 12.0;
    let inner_w = (rect.size.x - 24.0).max(160.0);
    let mut row_y = rect.origin.y + 32.0;

    if rows.is_empty() {
        cmds.push(Draw2dCommand::text(
            Rect::new(inner_x, row_y + 4.0, inner_w, 16.0),
            COPY_CHECKLIST_EMPTY,
            9.5,
            tokens.text.disabled.to_draw2d(),
        ));
        return;
    }

    let row_h = 26.0;
    let row_gap = 5.0;
    for row in rows {
        push_checklist_row(cmds, inner_x, row_y, inner_w, row_h, row, tokens);
        row_y += row_h + row_gap;
    }
}

pub fn build_cut_qc_panel_draw_commands(
    state: &VinylCutQcPanelState,
    theme_id: DawThemeId,
    viewport_width_px: f32,
    viewport_height_px: f32,
) -> Result<Vec<Draw2dCommand>, CutQcViewError> {
    if !viewport_width_px.is_finite()
        || !viewport_height_px.is_finite()
        || viewport_width_px <= 0.0
        || viewport_height_px <= 0.0
    {
        return Err(CutQcViewError::EmptyCanvas);
    }

    let tokens = StudioThemeTokens::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(96 + state.checklist_rows.len().saturating_mul(6));

    borderless_rect(
        &mut cmds,
        Rect::new(0.0, 0.0, viewport_width_px, viewport_height_px),
        10.0,
        tokens.surface.panel.to_draw2d(),
    );

    let pad = 12.0;
    let gap = 10.0;
    let inner_x = pad;
    let inner_w = (viewport_width_px - pad * 2.0).max(180.0);

    let header_h = 52.0;
    let header_rect = Rect::new(inner_x, pad, inner_w, header_h);
    push_header(&mut cmds, header_rect, state.ready_for_lacquer_cut, tokens);

    let row2_y = pad + header_h + gap;
    let row2_h = 132.0;
    let half_w = ((inner_w - gap) * 0.5).max(80.0);
    let riaa_rect = Rect::new(inner_x, row2_y, half_w, row2_h);
    let dynamics_rect = Rect::new(inner_x + half_w + gap, row2_y, half_w, row2_h);
    push_riaa_section(&mut cmds, riaa_rect, &state.riaa_curve_offsets_db, tokens);
    push_dynamics_section(&mut cmds, dynamics_rect, state, tokens);

    let phase_y = row2_y + row2_h + gap;
    let phase_h = 74.0;
    let phase_rect = Rect::new(inner_x, phase_y, inner_w, phase_h);
    push_phase_section(&mut cmds, phase_rect, state.sub_bass_correlation, tokens);

    let checklist_y = phase_y + phase_h + gap;
    let min_checklist_h = 44.0 + (state.checklist_rows.len() as f32 * 31.0);
    let avail_h = (viewport_height_px - checklist_y - pad).max(60.0);
    let checklist_rect = Rect::new(
        inner_x,
        checklist_y,
        inner_w,
        avail_h.min(min_checklist_h.max(68.0)),
    );
    push_checklist_section(&mut cmds, checklist_rect, &state.checklist_rows, tokens);

    let used = cmds.len();
    if used > CUT_QC_PANEL_MAX_PRIMITIVES {
        return Err(CutQcViewError::PrimitiveBudgetExceeded {
            used,
            limit: CUT_QC_PANEL_MAX_PRIMITIVES,
        });
    }

    Ok(cmds)
}
