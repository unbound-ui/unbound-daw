use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::ai_assist_diagnostics_ui::copy::{
    COPY_BADGE_STAGED, COPY_BADGE_UNSTAGED, COPY_BTN_CLEAR_STAGED, COPY_BTN_STAGE_ALL,
    COPY_DELTA_ARROW, COPY_EMPTY_DELTAS, COPY_EMPTY_EVIDENCE, COPY_EMPTY_FINDINGS,
    COPY_EMPTY_SELECTION, COPY_EVIDENCE_COLLAPSED, COPY_EVIDENCE_EXPANDED, COPY_FILTER_CRITICAL,
    COPY_FILTER_INFO, COPY_FILTER_WARN, COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE, COPY_SECTION_DELTAS,
    COPY_SECTION_EVIDENCE, COPY_SECTION_FINDINGS, format_confidence_text, format_delta_count_text,
    format_footer_summary, format_hidden_more, format_ruleset_badge, format_suppressed_badge,
    severity_label,
};
use crate::views::ai_assist_diagnostics_ui::layout::AiAssistLayoutMetrics;
use crate::views::ai_assist_diagnostics_ui::model::{
    AiAssistRenderStats, CARD_LIST_MAX_PRIMITIVES, EVIDENCE_MAX_PRIMITIVES, FOOTER_MAX_PRIMITIVES,
    HEADER_MAX_PRIMITIVES, MAX_DELTAS_RENDERED, MAX_EVIDENCE_LINES_RENDERED,
    MIX_ADVISOR_UI_PRIMITIVE_BUDGET, MixAdvisorConsoleViewModel, SEVERITY_MASK_CRITICAL,
    SEVERITY_MASK_INFO, SEVERITY_MASK_WARN,
};
use crate::views::ai_assist_diagnostics_ui::theme_bridge::AiAssistDiagnosticsColors;

pub fn render_header_bar(
    vm: &MixAdvisorConsoleViewModel,
    rect: Rect,
    colors: &AiAssistDiagnosticsColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: AiAssistDiagnosticsColors::draw2d(colors.panel_bg),
        stroke: AiAssistDiagnosticsColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 14.0, rect.origin.y + 10.0, 260.0, 22.0),
        COPY_PANEL_TITLE,
        15.0,
        AiAssistDiagnosticsColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 14.0,
            rect.origin.y + 36.0,
            (rect.size.x * 0.52).max(260.0),
            16.0,
        ),
        COPY_PANEL_SUBTITLE,
        10.5,
        AiAssistDiagnosticsColors::draw2d(colors.text_secondary),
    ));

    let ruleset_text = format_ruleset_badge(&vm.ruleset_version);
    let suppressed_text = format_suppressed_badge(vm.suppressed_count);
    let right_edge = rect.origin.x + rect.size.x - 14.0;
    let badge_h = 24.0;
    let badge_y = rect.origin.y + 11.0;

    let pills = [
        (
            COPY_FILTER_CRITICAL,
            SEVERITY_MASK_CRITICAL,
            vm.count_by_severity(SEVERITY_MASK_CRITICAL),
            colors.status_error,
        ),
        (
            COPY_FILTER_WARN,
            SEVERITY_MASK_WARN,
            vm.count_by_severity(SEVERITY_MASK_WARN),
            colors.status_warning,
        ),
        (
            COPY_FILTER_INFO,
            SEVERITY_MASK_INFO,
            vm.count_by_severity(SEVERITY_MASK_INFO),
            colors.accent_primary,
        ),
    ];

    let pill_w = 78.0;
    let pill_gap = 6.0;
    let mut px = right_edge - (pill_w * 3.0 + pill_gap * 2.0);
    for (label, bit, count, accent) in pills {
        let active = (vm.severity_filter_mask & bit) != 0;
        let fill = if active {
            colors.selection_fill
        } else {
            colors.card_bg
        };
        let stroke = if active { accent } else { colors.border_subtle };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(px, badge_y + 22.0, pill_w, 22.0),
            radii: [5.0; 4],
            fill: AiAssistDiagnosticsColors::draw2d(fill),
            stroke: AiAssistDiagnosticsColors::draw2d(stroke),
            stroke_width: if active { 1.4 } else { 1.0 },
            opacity: if active { 1.0 } else { 0.72 },
        });
        let pill_text = format!("{label} {count}");
        cmds.push(Draw2dCommand::text(
            Rect::new(px + 8.0, badge_y + 25.0, pill_w - 16.0, 16.0),
            &pill_text,
            10.0,
            AiAssistDiagnosticsColors::draw2d(if active {
                colors.text_primary
            } else {
                colors.text_secondary
            }),
        ));
        px += pill_w + pill_gap;
    }

    let suppressed_w = 104.0;
    let ruleset_w = 118.0;
    let suppressed_rect = Rect::new(right_edge - suppressed_w, badge_y, suppressed_w, badge_h);
    let ruleset_rect = Rect::new(
        suppressed_rect.origin.x - 8.0 - ruleset_w,
        badge_y,
        ruleset_w,
        badge_h,
    );

    cmds.push(Draw2dCommand::RoundedRect {
        rect: ruleset_rect,
        radii: [4.0; 4],
        fill: AiAssistDiagnosticsColors::draw2d(colors.card_bg),
        stroke: AiAssistDiagnosticsColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            ruleset_rect.origin.x + 8.0,
            ruleset_rect.origin.y + 4.0,
            ruleset_w - 16.0,
            16.0,
        ),
        &ruleset_text,
        10.0,
        AiAssistDiagnosticsColors::draw2d(colors.text_secondary),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: suppressed_rect,
        radii: [4.0; 4],
        fill: AiAssistDiagnosticsColors::draw2d(colors.card_bg),
        stroke: AiAssistDiagnosticsColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            suppressed_rect.origin.x + 8.0,
            suppressed_rect.origin.y + 4.0,
            suppressed_w - 16.0,
            16.0,
        ),
        &suppressed_text,
        10.0,
        AiAssistDiagnosticsColors::draw2d(colors.text_secondary),
    ));

    let count = cmds.len().saturating_sub(start_len);
    debug_assert!(count <= HEADER_MAX_PRIMITIVES);
    count
}

pub fn render_card_list(
    vm: &MixAdvisorConsoleViewModel,
    rect: Rect,
    colors: &AiAssistDiagnosticsColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: AiAssistDiagnosticsColors::draw2d(colors.panel_bg),
        stroke: AiAssistDiagnosticsColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 10.0, 180.0, 18.0),
        COPY_SECTION_FINDINGS,
        12.0,
        AiAssistDiagnosticsColors::draw2d(colors.text_primary),
    ));

    let visible = vm.visible_rows_capped();
    if visible.is_empty() {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                rect.origin.x + 12.0,
                rect.origin.y + 38.0,
                rect.size.x - 24.0,
                64.0,
            ),
            radii: [6.0; 4],
            fill: AiAssistDiagnosticsColors::draw2d(colors.card_bg),
            stroke: AiAssistDiagnosticsColors::draw2d(colors.divider),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 24.0,
                rect.origin.y + 60.0,
                rect.size.x - 48.0,
                20.0,
            ),
            COPY_EMPTY_FINDINGS,
            11.0,
            AiAssistDiagnosticsColors::draw2d(colors.text_secondary),
        ));
        return cmds.len().saturating_sub(start_len);
    }

    let selected_id = vm.selected_row().map(|row| row.finding_id.as_str());
    let list_top = rect.origin.y + 36.0;
    let hidden_count = vm.hidden_visible_count();
    let reserve_more = if hidden_count > 0 { 26.0 } else { 8.0 };
    let avail_h = (rect.size.y - 44.0 - reserve_more).max(120.0);
    let card_gap = 6.0;
    let slot_count = visible.len().max(1) as f32;
    let card_h = ((avail_h - card_gap * (slot_count - 1.0)) / slot_count).clamp(42.0, 68.0);

    let mut cy = list_top;
    for (_, row) in visible {
        let is_selected = selected_id == Some(row.finding_id.as_str());
        let severity_color = colors.severity_color(row.severity_rank);
        let card_rect = Rect::new(rect.origin.x + 10.0, cy, rect.size.x - 20.0, card_h);

        cmds.push(Draw2dCommand::RoundedRect {
            rect: card_rect,
            radii: [6.0; 4],
            fill: AiAssistDiagnosticsColors::draw2d(if is_selected {
                colors.selection_fill
            } else {
                colors.card_bg
            }),
            stroke: AiAssistDiagnosticsColors::draw2d(if is_selected {
                colors.selection_border
            } else {
                colors.border_subtle
            }),
            stroke_width: if is_selected { 1.5 } else { 1.0 },
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(card_rect.origin.x + 4.0, cy + 6.0, 4.0, card_h - 12.0),
            radii: [2.0; 4],
            fill: AiAssistDiagnosticsColors::draw2d(severity_color),
            stroke: AiAssistDiagnosticsColors::transparent(),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let header_line = format!(
            "[{}] {} · {}",
            severity_label(row.severity_rank),
            row.track_label,
            row.title
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(
                card_rect.origin.x + 14.0,
                cy + 6.0,
                (card_rect.size.x - 108.0).max(120.0),
                16.0,
            ),
            &header_line,
            11.0,
            AiAssistDiagnosticsColors::draw2d(colors.text_primary),
        ));

        let stage_rect = Rect::new(
            card_rect.origin.x + card_rect.size.x - 66.0,
            cy + 6.0,
            56.0,
            18.0,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: stage_rect,
            radii: [4.0; 4],
            fill: AiAssistDiagnosticsColors::draw2d(if row.is_staged {
                colors.accent_soft
            } else {
                colors.overlay_bg
            }),
            stroke: AiAssistDiagnosticsColors::draw2d(if row.is_staged {
                colors.status_success
            } else {
                colors.border_subtle
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                stage_rect.origin.x + 6.0,
                stage_rect.origin.y + 2.0,
                44.0,
                14.0,
            ),
            if row.is_staged {
                COPY_BADGE_STAGED
            } else {
                COPY_BADGE_UNSTAGED
            },
            9.0,
            AiAssistDiagnosticsColors::draw2d(if row.is_staged {
                colors.status_success
            } else {
                colors.text_secondary
            }),
        ));

        let confidence = row.confidence_percent.min(100);
        let meta_y = cy + card_h - 17.0;
        let bar_w = 88.0;
        let bar_rect = Rect::new(card_rect.origin.x + 14.0, meta_y + 4.0, bar_w, 6.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: bar_rect,
            radii: [3.0; 4],
            fill: AiAssistDiagnosticsColors::draw2d(colors.meter_track),
            stroke: AiAssistDiagnosticsColors::transparent(),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        let fill_w = (bar_w * (confidence as f32 / 100.0)).max(4.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(bar_rect.origin.x, bar_rect.origin.y, fill_w, 6.0),
            radii: [3.0; 4],
            fill: AiAssistDiagnosticsColors::draw2d(severity_color),
            stroke: AiAssistDiagnosticsColors::transparent(),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let conf_text = format!(
            "{} · {}",
            format_confidence_text(confidence),
            format_delta_count_text(row.delta_count)
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(
                bar_rect.origin.x + bar_w + 10.0,
                meta_y - 1.0,
                (card_rect.size.x - bar_w - 40.0).max(100.0),
                14.0,
            ),
            &conf_text,
            9.5,
            AiAssistDiagnosticsColors::draw2d(colors.text_secondary),
        ));

        cy += card_h + card_gap;
    }

    if hidden_count > 0 {
        let more_text = format_hidden_more(hidden_count);
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 14.0,
                rect.origin.y + rect.size.y - 22.0,
                rect.size.x - 28.0,
                16.0,
            ),
            &more_text,
            9.5,
            AiAssistDiagnosticsColors::draw2d(colors.text_secondary),
        ));
    }

    let count = cmds.len().saturating_sub(start_len);
    debug_assert!(count <= CARD_LIST_MAX_PRIMITIVES);
    count
}

pub fn render_evidence_panel(
    vm: &MixAdvisorConsoleViewModel,
    rect: Rect,
    colors: &AiAssistDiagnosticsColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: AiAssistDiagnosticsColors::draw2d(colors.panel_bg),
        stroke: AiAssistDiagnosticsColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 12.0,
            rect.origin.y + 10.0,
            rect.size.x - 24.0,
            18.0,
        ),
        COPY_SECTION_EVIDENCE,
        12.0,
        AiAssistDiagnosticsColors::draw2d(colors.text_primary),
    ));

    let Some(selected) = vm.selected_row() else {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 14.0,
                rect.origin.y + 44.0,
                rect.size.x - 28.0,
                20.0,
            ),
            COPY_EMPTY_SELECTION,
            10.5,
            AiAssistDiagnosticsColors::draw2d(colors.text_secondary),
        ));
        return cmds.len().saturating_sub(start_len);
    };

    let sev_color = colors.severity_color(selected.severity_rank);
    let summary_rect = Rect::new(
        rect.origin.x + 12.0,
        rect.origin.y + 36.0,
        rect.size.x - 24.0,
        62.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: summary_rect,
        radii: [6.0; 4],
        fill: AiAssistDiagnosticsColors::draw2d(colors.card_bg),
        stroke: AiAssistDiagnosticsColors::draw2d(sev_color),
        stroke_width: 1.2,
        opacity: 1.0,
    });

    let title_line = format!(
        "[{}] {} · {}",
        severity_label(selected.severity_rank),
        selected.track_label,
        selected.title
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            summary_rect.origin.x + 10.0,
            summary_rect.origin.y + 8.0,
            summary_rect.size.x - 20.0,
            18.0,
        ),
        &title_line,
        11.5,
        AiAssistDiagnosticsColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            summary_rect.origin.x + 10.0,
            summary_rect.origin.y + 30.0,
            summary_rect.size.x - 20.0,
            24.0,
        ),
        &selected.rationale,
        9.5,
        AiAssistDiagnosticsColors::draw2d(colors.text_secondary),
    ));

    let expanded = vm.is_evidence_expanded(&selected.finding_id);
    let ev_y = summary_rect.origin.y + summary_rect.size.y + 12.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 14.0, ev_y, rect.size.x - 28.0, 16.0),
        if expanded {
            COPY_EVIDENCE_EXPANDED
        } else {
            COPY_EVIDENCE_COLLAPSED
        },
        10.0,
        AiAssistDiagnosticsColors::draw2d(colors.accent_primary),
    ));

    let mut line_y = ev_y + 22.0;
    if expanded {
        if selected.evidence_lines.is_empty() {
            cmds.push(Draw2dCommand::text(
                Rect::new(rect.origin.x + 16.0, line_y, rect.size.x - 32.0, 16.0),
                COPY_EMPTY_EVIDENCE,
                9.5,
                AiAssistDiagnosticsColors::draw2d(colors.text_disabled),
            ));
            line_y += 20.0;
        } else {
            for line in selected
                .evidence_lines
                .iter()
                .take(MAX_EVIDENCE_LINES_RENDERED)
            {
                let row_rect = Rect::new(rect.origin.x + 12.0, line_y, rect.size.x - 24.0, 22.0);
                cmds.push(Draw2dCommand::RoundedRect {
                    rect: row_rect,
                    radii: [4.0; 4],
                    fill: AiAssistDiagnosticsColors::draw2d(colors.overlay_bg),
                    stroke: AiAssistDiagnosticsColors::draw2d(colors.divider),
                    stroke_width: 0.8,
                    opacity: 1.0,
                });
                cmds.push(Draw2dCommand::text(
                    Rect::new(
                        row_rect.origin.x + 8.0,
                        row_rect.origin.y + 4.0,
                        row_rect.size.x - 16.0,
                        14.0,
                    ),
                    line,
                    9.5,
                    AiAssistDiagnosticsColors::draw2d(colors.text_primary),
                ));
                line_y += 26.0;
            }
        }
    }

    let delta_header_y = line_y + 10.0;
    if delta_header_y + 28.0 < rect.origin.y + rect.size.y {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 14.0,
                delta_header_y,
                rect.size.x - 28.0,
                16.0,
            ),
            COPY_SECTION_DELTAS,
            10.5,
            AiAssistDiagnosticsColors::draw2d(colors.text_primary),
        ));

        let mut dy = delta_header_y + 22.0;
        if selected.parameter_deltas.is_empty() {
            cmds.push(Draw2dCommand::text(
                Rect::new(rect.origin.x + 16.0, dy, rect.size.x - 32.0, 16.0),
                COPY_EMPTY_DELTAS,
                9.5,
                AiAssistDiagnosticsColors::draw2d(colors.text_disabled),
            ));
        } else {
            for delta in selected.parameter_deltas.iter().take(MAX_DELTAS_RENDERED) {
                if dy + 24.0 > rect.origin.y + rect.size.y - 8.0 {
                    break;
                }
                let delta_rect = Rect::new(rect.origin.x + 12.0, dy, rect.size.x - 24.0, 24.0);
                cmds.push(Draw2dCommand::RoundedRect {
                    rect: delta_rect,
                    radii: [4.0; 4],
                    fill: AiAssistDiagnosticsColors::draw2d(colors.card_bg),
                    stroke: AiAssistDiagnosticsColors::draw2d(colors.border_subtle),
                    stroke_width: 0.8,
                    opacity: 1.0,
                });
                let delta_text = format!(
                    "{}: {} {} {}",
                    delta.parameter_name, delta.before_value, COPY_DELTA_ARROW, delta.after_value
                );
                cmds.push(Draw2dCommand::text(
                    Rect::new(
                        delta_rect.origin.x + 8.0,
                        delta_rect.origin.y + 5.0,
                        delta_rect.size.x - 16.0,
                        14.0,
                    ),
                    &delta_text,
                    9.5,
                    AiAssistDiagnosticsColors::draw2d(colors.text_primary),
                ));
                dy += 28.0;
            }
        }
    }

    let count = cmds.len().saturating_sub(start_len);
    debug_assert!(count <= EVIDENCE_MAX_PRIMITIVES);
    count
}

pub fn render_footer_bar(
    vm: &MixAdvisorConsoleViewModel,
    rect: Rect,
    colors: &AiAssistDiagnosticsColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: AiAssistDiagnosticsColors::draw2d(colors.panel_bg),
        stroke: AiAssistDiagnosticsColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let summary = format_footer_summary(
        vm.staged_finding_ids.len(),
        vm.visible_indices().len(),
        vm.suppressed_count,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 14.0,
            rect.origin.y + 15.0,
            (rect.size.x - 246.0).max(160.0),
            18.0,
        ),
        &summary,
        10.0,
        AiAssistDiagnosticsColors::draw2d(colors.text_secondary),
    ));

    let btn_h = 28.0;
    let btn_y = rect.origin.y + (rect.size.y - btn_h) * 0.5;
    let clear_w = 96.0;
    let stage_w = 108.0;
    let right_edge = rect.origin.x + rect.size.x - 12.0;

    let clear_rect = Rect::new(right_edge - clear_w, btn_y, clear_w, btn_h);
    let stage_rect = Rect::new(clear_rect.origin.x - 8.0 - stage_w, btn_y, stage_w, btn_h);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: stage_rect,
        radii: [5.0; 4],
        fill: AiAssistDiagnosticsColors::draw2d(colors.accent_primary),
        stroke: AiAssistDiagnosticsColors::transparent(),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            stage_rect.origin.x + 10.0,
            stage_rect.origin.y + 6.0,
            stage_w - 20.0,
            16.0,
        ),
        COPY_BTN_STAGE_ALL,
        10.0,
        AiAssistDiagnosticsColors::draw2d(colors.text_on_accent),
    ));

    let has_staged = !vm.staged_finding_ids.is_empty();
    cmds.push(Draw2dCommand::RoundedRect {
        rect: clear_rect,
        radii: [5.0; 4],
        fill: AiAssistDiagnosticsColors::draw2d(colors.card_bg),
        stroke: AiAssistDiagnosticsColors::draw2d(if has_staged {
            colors.control_border
        } else {
            colors.border_subtle
        }),
        stroke_width: 1.0,
        opacity: if has_staged { 1.0 } else { 0.6 },
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            clear_rect.origin.x + 10.0,
            clear_rect.origin.y + 6.0,
            clear_w - 20.0,
            16.0,
        ),
        COPY_BTN_CLEAR_STAGED,
        10.0,
        AiAssistDiagnosticsColors::draw2d(if has_staged {
            colors.text_primary
        } else {
            colors.text_disabled
        }),
    ));

    let count = cmds.len().saturating_sub(start_len);
    debug_assert!(count <= FOOTER_MAX_PRIMITIVES);
    count
}

pub fn render_console_commands(
    vm: &MixAdvisorConsoleViewModel,
    bounds: Rect,
    colors: &AiAssistDiagnosticsColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> AiAssistRenderStats {
    let start_len = cmds.len();
    let layout = AiAssistLayoutMetrics::compute(bounds);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.root_rect,
        radii: [10.0; 4],
        fill: AiAssistDiagnosticsColors::draw2d(colors.canvas_bg),
        stroke: AiAssistDiagnosticsColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let header_primitives = render_header_bar(vm, layout.header_rect, colors, cmds);
    let card_list_primitives = render_card_list(vm, layout.card_list_rect, colors, cmds);
    let evidence_primitives = render_evidence_panel(vm, layout.evidence_rect, colors, cmds);
    let footer_primitives = render_footer_bar(vm, layout.footer_rect, colors, cmds);

    let total_primitives = cmds.len().saturating_sub(start_len);
    debug_assert!(total_primitives <= MIX_ADVISOR_UI_PRIMITIVE_BUDGET);

    AiAssistRenderStats {
        header_primitives,
        card_list_primitives,
        evidence_primitives,
        footer_primitives,
        total_primitives,
    }
}
