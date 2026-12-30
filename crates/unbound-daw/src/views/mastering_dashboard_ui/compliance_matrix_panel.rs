use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::mastering_dashboard_ui::copy::{
    COPY_DETAIL_CEILING, COPY_DETAIL_CODEC_TP, COPY_DETAIL_HEADROOM, COPY_DETAIL_NORM_GAIN,
    COPY_DETAIL_TARGET, COPY_QC_JUMP_BTN, COPY_SECTION_PLATFORMS, COPY_SECTION_PLATFORMS_HINT,
    COPY_SECTION_QC_EMPTY, format_db_value, format_dbtp_value, format_issue_count_header,
    format_loudness_target, format_platform_targets,
};
use crate::views::mastering_dashboard_ui::state::{
    COMPLIANCE_MATRIX_MAX_PRIMITIVES, CodecClipRiskBadge, Draw2dContext,
    MasteringDashboardLayoutMetrics, MasteringDashboardUiState, PLATFORM_CARD_COUNT,
    PlatformComplianceStatus, QcIssueSeverity,
};
use crate::views::mastering_dashboard_ui::theme_bridge::MasteringDashboardColors;
use crate::views::studio_theme::palette::Rgba8;

#[must_use]
pub fn push_compliance_matrix_commands(
    state: &MasteringDashboardUiState,
    layout: &MasteringDashboardLayoutMetrics,
    colors: &MasteringDashboardColors,
    cmds: &mut Draw2dContext,
) -> usize {
    let start_len = cmds.len();
    let panel = layout.compliance_panel_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: MasteringDashboardColors::draw2d(colors.panel_bg),
        stroke: MasteringDashboardColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(panel.origin.x + 12.0, panel.origin.y + 8.0, 200.0, 16.0),
        COPY_SECTION_PLATFORMS,
        11.5,
        MasteringDashboardColors::draw2d(colors.text_primary),
    ));

    if !layout.compact {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                panel.origin.x + 188.0,
                panel.origin.y + 9.0,
                (panel.size.x - 202.0).max(80.0),
                14.0,
            ),
            COPY_SECTION_PLATFORMS_HINT,
            9.0,
            MasteringDashboardColors::draw2d(colors.text_secondary),
        ));
    }

    let active_idx = state.clamped_active_platform();
    for idx in 0..PLATFORM_CARD_COUNT {
        let card = &state.platform_cards[idx];
        let rect = layout.platform_card_rects[idx];
        let is_active = idx == active_idx;
        let status_color = status_tone_color(card.status, colors);
        let codec_color = codec_risk_color(card.codec_risk, colors);

        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [6.0; 4],
            fill: MasteringDashboardColors::draw2d(if is_active {
                colors.selection_fill
            } else {
                colors.card_bg
            }),
            stroke: MasteringDashboardColors::draw2d(if is_active {
                colors.selection_border
            } else {
                colors.border_subtle
            }),
            stroke_width: if is_active { 1.6 } else { 1.0 },
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                rect.origin.x + 4.0,
                rect.origin.y + 4.0,
                3.0,
                rect.size.y - 8.0,
            ),
            radii: [1.5; 4],
            fill: MasteringDashboardColors::draw2d(status_color),
            stroke: MasteringDashboardColors::draw2d(status_color),
            stroke_width: 0.4,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 10.0,
                rect.origin.y + 5.0,
                (rect.size.x - 14.0).max(32.0),
                14.0,
            ),
            card.display_name.as_str(),
            9.0,
            MasteringDashboardColors::draw2d(colors.text_primary),
        ));

        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 10.0,
                rect.origin.y + 21.0,
                (rect.size.x - 14.0).max(32.0),
                13.0,
            ),
            format_platform_targets(card.target_loudness_lu, card.true_peak_ceiling_dbtp),
            8.0,
            MasteringDashboardColors::draw2d(colors.text_secondary),
        ));

        if !layout.compact {
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    rect.origin.x + 10.0,
                    rect.origin.y + 37.0,
                    (rect.size.x - 14.0).max(32.0),
                    13.0,
                ),
                format!(
                    "{} {}",
                    COPY_DETAIL_NORM_GAIN,
                    format_db_value(card.applied_gain_db)
                ),
                8.0,
                MasteringDashboardColors::draw2d(colors.text_primary),
            ));
        }

        let badge_y = rect.origin.y + rect.size.y - 18.0;
        let badge_w = (rect.size.x - 14.0).max(36.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(rect.origin.x + 10.0, badge_y, badge_w, 13.0),
            radii: [3.0; 4],
            fill: MasteringDashboardColors::draw2d(colors.panel_bg),
            stroke: MasteringDashboardColors::draw2d(codec_color),
            stroke_width: 0.9,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(rect.origin.x + 13.0, badge_y + 1.0, badge_w - 6.0, 11.0),
            if state.codec_preview_enabled {
                card.codec_risk.label()
            } else {
                card.status.label()
            },
            7.5,
            MasteringDashboardColors::draw2d(colors.text_primary),
        ));
    }

    push_active_platform_detail(state, active_idx, layout, colors, cmds);
    let drawn_issue_rows = push_qc_issues_list(state, layout, colors, cmds);

    let used = cmds.len().saturating_sub(start_len);
    if used > COMPLIANCE_MATRIX_MAX_PRIMITIVES {
        cmds.truncate(start_len + COMPLIANCE_MATRIX_MAX_PRIMITIVES);
    }
    drawn_issue_rows
}

fn push_active_platform_detail(
    state: &MasteringDashboardUiState,
    active_idx: usize,
    layout: &MasteringDashboardLayoutMetrics,
    colors: &MasteringDashboardColors,
    cmds: &mut Draw2dContext,
) {
    let card = &state.platform_cards[active_idx];
    let rect = layout.platform_detail_rect;
    let risk_color = codec_risk_color(card.codec_risk, colors);

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: MasteringDashboardColors::draw2d(colors.card_bg),
        stroke: MasteringDashboardColors::draw2d(risk_color),
        stroke_width: 1.1,
        opacity: 1.0,
    });

    let summary = format!(
        "{} · {} {} · {} {} · {} {} · {} {}",
        card.display_name,
        COPY_DETAIL_TARGET,
        format_loudness_target(card.target_loudness_lu),
        COPY_DETAIL_CEILING,
        format_dbtp_value(card.true_peak_ceiling_dbtp),
        COPY_DETAIL_CODEC_TP,
        format_dbtp_value(card.predicted_codec_tp_dbtp),
        COPY_DETAIL_HEADROOM,
        format_db_value(card.recommended_extra_headroom_db),
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 10.0,
            rect.origin.y + (rect.size.y - 14.0) * 0.5,
            (rect.size.x - 20.0).max(120.0),
            14.0,
        ),
        summary,
        8.5,
        MasteringDashboardColors::draw2d(colors.text_primary),
    ));
}

fn push_qc_issues_list(
    state: &MasteringDashboardUiState,
    layout: &MasteringDashboardLayoutMetrics,
    colors: &MasteringDashboardColors,
    cmds: &mut Draw2dContext,
) -> usize {
    let list = layout.qc_list_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: list,
        radii: [6.0; 4],
        fill: MasteringDashboardColors::draw2d(colors.plot_bg),
        stroke: MasteringDashboardColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            list.origin.x + 10.0,
            list.origin.y + 6.0,
            (list.size.x - 20.0).max(120.0),
            14.0,
        ),
        format_issue_count_header(state.qc_issues.len()),
        9.5,
        MasteringDashboardColors::draw2d(colors.text_primary),
    ));

    if state.qc_issues.is_empty() {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                list.origin.x + 10.0,
                list.origin.y + 28.0,
                (list.size.x - 20.0).max(120.0),
                16.0,
            ),
            COPY_SECTION_QC_EMPTY,
            9.0,
            MasteringDashboardColors::draw2d(colors.status_success),
        ));
        return 0;
    }

    let mut drawn = 0_usize;
    for (idx, row_rect) in layout.qc_row_rects.iter().enumerate() {
        let Some(issue) = state.qc_issues.get(idx) else {
            break;
        };
        let sev_color = severity_tone_color(issue.severity, colors);

        cmds.push(Draw2dCommand::RoundedRect {
            rect: *row_rect,
            radii: [4.0; 4],
            fill: MasteringDashboardColors::draw2d(colors.card_bg),
            stroke: MasteringDashboardColors::draw2d(colors.border_subtle),
            stroke_width: 0.8,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(
                row_rect.origin.x + 9.0,
                row_rect.origin.y + row_rect.size.y * 0.5,
            ),
            radius: 3.2,
            fill: MasteringDashboardColors::draw2d(sev_color),
            stroke: MasteringDashboardColors::draw2d(sev_color),
            stroke_width: 0.4,
            opacity: 1.0,
        });

        let text_y = row_rect.origin.y + (row_rect.size.y - 12.0).max(0.0) * 0.5;
        let jump_w = 54.0;
        let body_w = (row_rect.size.x - jump_w - 26.0).max(80.0);
        let row_text = format!(
            "[{}] {} · {} · {} — {}",
            issue.severity.label(),
            issue.timecode_label,
            issue.track_title,
            issue.category.label(),
            issue.detail_summary
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(row_rect.origin.x + 18.0, text_y, body_w, 12.0),
            row_text,
            8.5,
            MasteringDashboardColors::draw2d(colors.text_primary),
        ));

        let jump_rect = Rect::new(
            row_rect.origin.x + row_rect.size.x - jump_w - 4.0,
            row_rect.origin.y + 2.0,
            jump_w,
            (row_rect.size.y - 4.0).max(12.0),
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: jump_rect,
            radii: [3.0; 4],
            fill: MasteringDashboardColors::draw2d(colors.panel_bg),
            stroke: MasteringDashboardColors::draw2d(colors.accent_primary),
            stroke_width: 0.8,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                jump_rect.origin.x + 6.0,
                jump_rect.origin.y + (jump_rect.size.y - 11.0).max(0.0) * 0.5,
                jump_w - 12.0,
                11.0,
            ),
            COPY_QC_JUMP_BTN,
            8.0,
            MasteringDashboardColors::draw2d(colors.text_primary),
        ));

        drawn += 1;
    }

    drawn
}

#[must_use]
const fn status_tone_color(
    status: PlatformComplianceStatus,
    colors: &MasteringDashboardColors,
) -> Rgba8 {
    match status {
        PlatformComplianceStatus::Pass => colors.status_success,
        PlatformComplianceStatus::Warn => colors.status_warning,
        PlatformComplianceStatus::Fail => colors.status_error,
    }
}

#[must_use]
const fn codec_risk_color(risk: CodecClipRiskBadge, colors: &MasteringDashboardColors) -> Rgba8 {
    match risk {
        CodecClipRiskBadge::Safe => colors.status_success,
        CodecClipRiskBadge::HeadroomTight => colors.status_warning,
        CodecClipRiskBadge::CodecClipRisk => colors.status_error,
    }
}

#[must_use]
const fn severity_tone_color(
    severity: QcIssueSeverity,
    colors: &MasteringDashboardColors,
) -> Rgba8 {
    match severity {
        QcIssueSeverity::Info => colors.accent_primary,
        QcIssueSeverity::Warn => colors.status_warning,
        QcIssueSeverity::Critical => colors.status_error,
    }
}
