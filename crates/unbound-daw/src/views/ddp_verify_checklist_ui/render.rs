use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::Rect;
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{
    COPY_ACTION_APPROVE_RELEASE, COPY_ACTION_SEAL_PACKAGE, COPY_ACTION_TOGGLE_MD5,
    COPY_ACTION_VERIFY_ALL, COPY_APPROVED_STATE, COPY_EMPTY_FINDINGS, COPY_GATE_BLOCKED,
    COPY_GATE_READY, COPY_HASH_BAD, COPY_HASH_OK, COPY_KPI_BLOCKERS, COPY_KPI_DDP_FILES,
    COPY_KPI_HASH_SEAL, COPY_KPI_PLATFORM_PASS, COPY_MD5_SIDECAR_OFF, COPY_MD5_SIDECAR_ON,
    COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE, COPY_READY_SEAL, COPY_SECTION_DDP_FILES,
    COPY_SECTION_FINDINGS, COPY_SECTION_PLATFORMS, COPY_UNSEALED, COPY_WAITING_SIGN_OFF,
    format_blocker_count_zh, format_crc32_zh, format_finding_location_zh, format_lufs_tp_zh,
    format_ratio_zh, format_sha256_short_zh, format_size_bytes_zh,
};
use super::layout::compute_ddp_verify_layout;
use super::state::{
    ChecklistIssueSeverity, ChecklistVerdict, DDP_VERIFY_CHECKLIST_MAX_PRIMITIVES,
    DdpIntegrityStatus, DdpVerifyChecklistState,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DdpVerifyRenderStats {
    pub command_count: usize,
    pub files_drawn: usize,
    pub platforms_drawn: usize,
    pub findings_drawn: usize,
    pub truncated: bool,
}

fn none_color() -> Draw2dColor {
    Draw2dColor::Token(Token::NONE)
}

fn push_card(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    radius: f32,
    fill: Draw2dColor,
    stroke: Draw2dColor,
    stroke_width: f32,
    truncated: &mut bool,
) {
    if cmds.len() >= DDP_VERIFY_CHECKLIST_MAX_PRIMITIVES {
        *truncated = true;
        return;
    }
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [radius; 4],
        fill,
        stroke,
        stroke_width,
        opacity: 1.0,
    });
}

fn push_text(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    text: impl Into<String>,
    font_size: f32,
    color: Draw2dColor,
    truncated: &mut bool,
) {
    if cmds.len() >= DDP_VERIFY_CHECKLIST_MAX_PRIMITIVES {
        *truncated = true;
        return;
    }
    cmds.push(Draw2dCommand::text(rect, text, font_size, color));
}

fn file_status_colors(
    status: DdpIntegrityStatus,
    tokens: &StudioThemeTokens,
) -> (Draw2dColor, Draw2dColor) {
    match status {
        DdpIntegrityStatus::Verified => (
            tokens.status.success_soft.to_draw2d(),
            tokens.status.success.to_draw2d(),
        ),
        DdpIntegrityStatus::Pending => (
            tokens.status.warning_soft.to_draw2d(),
            tokens.status.warning.to_draw2d(),
        ),
        DdpIntegrityStatus::Mismatch | DdpIntegrityStatus::Missing => (
            tokens.status.error_soft.to_draw2d(),
            tokens.status.error.to_draw2d(),
        ),
    }
}

fn verdict_colors(
    verdict: ChecklistVerdict,
    tokens: &StudioThemeTokens,
) -> (Draw2dColor, Draw2dColor) {
    match verdict {
        ChecklistVerdict::Pass => (
            tokens.status.success_soft.to_draw2d(),
            tokens.status.success.to_draw2d(),
        ),
        ChecklistVerdict::Warn => (
            tokens.status.warning_soft.to_draw2d(),
            tokens.status.warning.to_draw2d(),
        ),
        ChecklistVerdict::Fail => (
            tokens.status.error_soft.to_draw2d(),
            tokens.status.error.to_draw2d(),
        ),
    }
}

fn severity_colors(
    severity: ChecklistIssueSeverity,
    tokens: &StudioThemeTokens,
) -> (Draw2dColor, Draw2dColor) {
    match severity {
        ChecklistIssueSeverity::Info => (
            tokens.accent.soft.to_draw2d(),
            tokens.accent.primary.to_draw2d(),
        ),
        ChecklistIssueSeverity::Warning => (
            tokens.status.warning_soft.to_draw2d(),
            tokens.status.warning.to_draw2d(),
        ),
        ChecklistIssueSeverity::Blocker => (
            tokens.status.error_soft.to_draw2d(),
            tokens.status.error.to_draw2d(),
        ),
    }
}

#[must_use]
pub fn build_ddp_verify_checklist_commands(
    state: &DdpVerifyChecklistState,
    width: f32,
    height: f32,
    theme: DawThemeId,
) -> Vec<Draw2dCommand> {
    build_ddp_verify_checklist_commands_with_stats(state, width, height, theme).0
}

#[must_use]
pub fn build_ddp_verify_checklist_commands_with_stats(
    state: &DdpVerifyChecklistState,
    width: f32,
    height: f32,
    theme: DawThemeId,
) -> (Vec<Draw2dCommand>, DdpVerifyRenderStats) {
    let tokens = StudioThemeTokens::for_theme(theme);
    let layout = compute_ddp_verify_layout(width, height);
    let mut cmds = Vec::with_capacity(220);
    let mut stats = DdpVerifyRenderStats::default();
    let mut truncated = false;

    push_card(
        &mut cmds,
        layout.bounds,
        0.0,
        tokens.surface.canvas.to_draw2d(),
        none_color(),
        0.0,
        &mut truncated,
    );

    push_card(
        &mut cmds,
        layout.header,
        8.0,
        tokens.surface.panel.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
        &mut truncated,
    );
    push_text(
        &mut cmds,
        Rect::new(
            layout.header.origin.x + 12.0,
            layout.header.origin.y + 8.0,
            layout.header.size.x - 24.0,
            22.0,
        ),
        format!("{COPY_PANEL_TITLE} · {}", state.album_title),
        15.0,
        tokens.text.primary.to_draw2d(),
        &mut truncated,
    );
    push_text(
        &mut cmds,
        Rect::new(
            layout.header.origin.x + 12.0,
            layout.header.origin.y + 30.0,
            layout.header.size.x - 24.0,
            18.0,
        ),
        COPY_PANEL_SUBTITLE,
        11.0,
        tokens.text.secondary.to_draw2d(),
        &mut truncated,
    );

    let counts = state.summary_counts();
    let blockers = state.blocker_count();
    let kpi_items = [
        (
            COPY_KPI_DDP_FILES,
            format_ratio_zh(counts.files_verified, counts.files_total),
            if counts.files_verified == counts.files_total && counts.files_total > 0 {
                tokens.status.success.to_draw2d()
            } else {
                tokens.status.error.to_draw2d()
            },
        ),
        (
            COPY_KPI_HASH_SEAL,
            format_ratio_zh(counts.hash_pair_verified, counts.files_total),
            if counts.hash_pair_verified == counts.files_total && counts.files_total > 0 {
                tokens.status.success.to_draw2d()
            } else {
                tokens.status.warning.to_draw2d()
            },
        ),
        (
            COPY_KPI_PLATFORM_PASS,
            format_ratio_zh(counts.platforms_passed, state.platforms.len()),
            if counts.platforms_failed > 0 {
                tokens.status.error.to_draw2d()
            } else if counts.platforms_warned > 0 {
                tokens.status.warning.to_draw2d()
            } else {
                tokens.status.success.to_draw2d()
            },
        ),
        (
            COPY_KPI_BLOCKERS,
            format_blocker_count_zh(blockers),
            if blockers > 0 {
                tokens.status.error.to_draw2d()
            } else {
                tokens.status.success.to_draw2d()
            },
        ),
    ];

    for (idx, (label, value, accent)) in kpi_items.into_iter().enumerate() {
        let card = layout.kpi_cards[idx];
        push_card(
            &mut cmds,
            card,
            6.0,
            tokens.surface.card.to_draw2d(),
            tokens.border.subtle.to_draw2d(),
            1.0,
            &mut truncated,
        );
        push_text(
            &mut cmds,
            Rect::new(
                card.origin.x + 10.0,
                card.origin.y + 8.0,
                card.size.x - 20.0,
                16.0,
            ),
            label,
            11.0,
            tokens.text.secondary.to_draw2d(),
            &mut truncated,
        );
        push_text(
            &mut cmds,
            Rect::new(
                card.origin.x + 10.0,
                card.origin.y + 28.0,
                card.size.x - 20.0,
                22.0,
            ),
            value,
            16.0,
            accent,
            &mut truncated,
        );
    }

    push_card(
        &mut cmds,
        layout.files_section,
        8.0,
        tokens.surface.panel.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
        &mut truncated,
    );
    push_text(
        &mut cmds,
        Rect::new(
            layout.files_section.origin.x + 10.0,
            layout.files_section.origin.y + 5.0,
            layout.files_section.size.x - 20.0,
            18.0,
        ),
        COPY_SECTION_DDP_FILES,
        12.0,
        tokens.text.primary.to_draw2d(),
        &mut truncated,
    );
    for (idx, row_rect) in layout.file_rows.iter().enumerate() {
        let Some(file) = state.files.get(idx) else {
            break;
        };
        let is_selected = state.selected_file == Some(idx);
        let (soft, strong) = file_status_colors(file.status, tokens);
        push_card(
            &mut cmds,
            *row_rect,
            4.0,
            if is_selected {
                tokens.accent.selection_fill.to_draw2d()
            } else {
                tokens.surface.card.to_draw2d()
            },
            if is_selected {
                tokens.accent.selection_border.to_draw2d()
            } else {
                tokens.border.subtle.to_draw2d()
            },
            1.0,
            &mut truncated,
        );
        let crc_tag = if file.crc32_matches() {
            COPY_HASH_OK
        } else {
            COPY_HASH_BAD
        };
        let sha_tag = if file.sha256_matches() {
            COPY_HASH_OK
        } else {
            COPY_HASH_BAD
        };
        let summary_text = format!(
            "{}  {}  {}  CRC-32:{}({})  SHA-256:{}({})",
            file.kind.file_name(),
            file.kind.role_zh(),
            format_size_bytes_zh(file.size_bytes),
            format_crc32_zh(file.actual_crc32),
            crc_tag,
            format_sha256_short_zh(&file.actual_sha256),
            sha_tag,
        );
        push_text(
            &mut cmds,
            Rect::new(
                row_rect.origin.x + 8.0,
                row_rect.origin.y + 5.0,
                (row_rect.size.x - 96.0).max(0.0),
                18.0,
            ),
            summary_text,
            11.0,
            tokens.text.primary.to_draw2d(),
            &mut truncated,
        );
        let badge = Rect::new(
            row_rect.origin.x + row_rect.size.x - 78.0,
            row_rect.origin.y + 3.0,
            72.0,
            row_rect.size.y - 6.0,
        );
        push_card(&mut cmds, badge, 4.0, soft, strong, 1.0, &mut truncated);
        push_text(
            &mut cmds,
            Rect::new(
                badge.origin.x + 6.0,
                badge.origin.y + 2.0,
                badge.size.x - 12.0,
                16.0,
            ),
            file.status.label_zh(),
            10.0,
            strong,
            &mut truncated,
        );
        stats.files_drawn += 1;
    }

    push_card(
        &mut cmds,
        layout.platforms_section,
        8.0,
        tokens.surface.panel.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
        &mut truncated,
    );
    push_text(
        &mut cmds,
        Rect::new(
            layout.platforms_section.origin.x + 10.0,
            layout.platforms_section.origin.y + 5.0,
            layout.platforms_section.size.x - 20.0,
            18.0,
        ),
        COPY_SECTION_PLATFORMS,
        12.0,
        tokens.text.primary.to_draw2d(),
        &mut truncated,
    );
    for (idx, card) in layout.platform_cards.iter().enumerate() {
        let Some(platform) = state.platforms.get(idx) else {
            break;
        };
        let (soft, strong) = verdict_colors(platform.verdict, tokens);
        let selected = state.selected_platform == Some(idx);
        push_card(
            &mut cmds,
            *card,
            6.0,
            soft,
            if selected {
                tokens.border.focus_ring.to_draw2d()
            } else {
                strong
            },
            if selected { 1.5 } else { 1.0 },
            &mut truncated,
        );
        push_text(
            &mut cmds,
            Rect::new(
                card.origin.x + 8.0,
                card.origin.y + 5.0,
                card.size.x - 54.0,
                16.0,
            ),
            platform.target.label_zh(),
            11.0,
            tokens.text.primary.to_draw2d(),
            &mut truncated,
        );
        push_text(
            &mut cmds,
            Rect::new(
                card.origin.x + card.size.x - 46.0,
                card.origin.y + 5.0,
                40.0,
                16.0,
            ),
            platform.verdict.label_zh(),
            10.0,
            strong,
            &mut truncated,
        );
        push_text(
            &mut cmds,
            Rect::new(
                card.origin.x + 8.0,
                card.origin.y + 24.0,
                card.size.x - 16.0,
                16.0,
            ),
            format_lufs_tp_zh(platform.measured_lufs, platform.measured_true_peak_dbtp),
            10.0,
            tokens.text.secondary.to_draw2d(),
            &mut truncated,
        );
        stats.platforms_drawn += 1;
    }

    push_card(
        &mut cmds,
        layout.findings_section,
        8.0,
        tokens.surface.panel.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
        &mut truncated,
    );
    push_text(
        &mut cmds,
        Rect::new(
            layout.findings_section.origin.x + 10.0,
            layout.findings_section.origin.y + 7.0,
            240.0,
            18.0,
        ),
        COPY_SECTION_FINDINGS,
        12.0,
        tokens.text.primary.to_draw2d(),
        &mut truncated,
    );
    for (mode, rect) in layout.filter_buttons {
        let active = state.filter == mode;
        push_card(
            &mut cmds,
            rect,
            4.0,
            if active {
                tokens.accent.primary.to_draw2d()
            } else {
                tokens.surface.card.to_draw2d()
            },
            if active {
                tokens.accent.selection_border.to_draw2d()
            } else {
                tokens.border.control_border.to_draw2d()
            },
            1.0,
            &mut truncated,
        );
        push_text(
            &mut cmds,
            Rect::new(
                rect.origin.x + 8.0,
                rect.origin.y + 4.0,
                rect.size.x - 16.0,
                16.0,
            ),
            mode.label_zh(),
            10.0,
            if active {
                tokens.text.on_accent.to_draw2d()
            } else {
                tokens.text.primary.to_draw2d()
            },
            &mut truncated,
        );
    }

    let visible = state.visible_findings();
    if visible.is_empty() {
        push_text(
            &mut cmds,
            Rect::new(
                layout.findings_section.origin.x + 12.0,
                layout.findings_section.origin.y + 42.0,
                layout.findings_section.size.x - 24.0,
                20.0,
            ),
            COPY_EMPTY_FINDINGS,
            11.0,
            tokens.text.secondary.to_draw2d(),
            &mut truncated,
        );
    } else {
        for (idx, item) in visible.into_iter().enumerate() {
            let row_rect = layout.finding_rows[idx];
            let (soft, strong) = severity_colors(item.severity, tokens);
            let selected = state.selected_finding_id == Some(item.id);
            push_card(
                &mut cmds,
                row_rect,
                4.0,
                if selected {
                    tokens.accent.selection_fill.to_draw2d()
                } else {
                    soft
                },
                if selected {
                    tokens.accent.selection_border.to_draw2d()
                } else {
                    strong
                },
                1.0,
                &mut truncated,
            );
            let loc = format_finding_location_zh(item.track_index, &item.position_msf);
            push_text(
                &mut cmds,
                Rect::new(
                    row_rect.origin.x + 8.0,
                    row_rect.origin.y + 6.0,
                    (row_rect.size.x - 74.0).max(0.0),
                    16.0,
                ),
                format!(
                    "[{}] {} · {}：{}",
                    item.severity.label_zh(),
                    loc,
                    item.source_label,
                    item.message
                ),
                11.0,
                tokens.text.primary.to_draw2d(),
                &mut truncated,
            );
            push_text(
                &mut cmds,
                Rect::new(
                    row_rect.origin.x + row_rect.size.x - 58.0,
                    row_rect.origin.y + 6.0,
                    50.0,
                    16.0,
                ),
                item.severity.to_verdict().to_gate().label_zh(),
                10.0,
                strong,
                &mut truncated,
            );
            stats.findings_drawn += 1;
        }
    }

    push_card(
        &mut cmds,
        layout.footer,
        8.0,
        tokens.surface.panel.to_draw2d(),
        tokens.border.subtle.to_draw2d(),
        1.0,
        &mut truncated,
    );
    let gate_ok = state.can_approve_release();
    let gate_text = if gate_ok {
        COPY_GATE_READY
    } else {
        COPY_GATE_BLOCKED
    };
    let md5_text = if state.md5_sidecar_enabled {
        COPY_MD5_SIDECAR_ON
    } else {
        COPY_MD5_SIDECAR_OFF
    };
    let seal_text = if state.package_sealed {
        COPY_READY_SEAL
    } else {
        COPY_UNSEALED
    };
    let approve_text = if state.approved_for_release {
        COPY_APPROVED_STATE
    } else {
        COPY_WAITING_SIGN_OFF
    };
    push_text(
        &mut cmds,
        Rect::new(
            layout.footer.origin.x + 10.0,
            layout.footer.origin.y + 6.0,
            (layout.btn_verify_all.origin.x - layout.footer.origin.x - 16.0).max(0.0),
            16.0,
        ),
        format!("{gate_text}（{approve_text} / {seal_text}）"),
        11.0,
        if gate_ok {
            tokens.status.success.to_draw2d()
        } else {
            tokens.status.error.to_draw2d()
        },
        &mut truncated,
    );
    push_text(
        &mut cmds,
        Rect::new(
            layout.footer.origin.x + 10.0,
            layout.footer.origin.y + 24.0,
            (layout.btn_verify_all.origin.x - layout.footer.origin.x - 16.0).max(0.0),
            16.0,
        ),
        md5_text,
        10.0,
        tokens.text.secondary.to_draw2d(),
        &mut truncated,
    );

    let buttons = [
        (layout.btn_verify_all, COPY_ACTION_VERIFY_ALL, true, false),
        (
            layout.btn_toggle_md5,
            COPY_ACTION_TOGGLE_MD5,
            true,
            state.md5_sidecar_enabled,
        ),
        (
            layout.btn_approve,
            COPY_ACTION_APPROVE_RELEASE,
            gate_ok,
            state.approved_for_release,
        ),
        (
            layout.btn_seal,
            COPY_ACTION_SEAL_PACKAGE,
            state.can_seal_package(),
            state.package_sealed,
        ),
    ];
    for (rect, label, enabled, active) in buttons {
        let (fill, stroke, text_color) = if !enabled {
            (
                tokens.surface.card.to_draw2d(),
                tokens.border.subtle.to_draw2d(),
                tokens.text.disabled.to_draw2d(),
            )
        } else if active {
            (
                tokens.accent.primary.to_draw2d(),
                tokens.accent.selection_border.to_draw2d(),
                tokens.text.on_accent.to_draw2d(),
            )
        } else {
            (
                tokens.surface.card.to_draw2d(),
                tokens.border.control_border.to_draw2d(),
                tokens.text.primary.to_draw2d(),
            )
        };
        push_card(&mut cmds, rect, 4.0, fill, stroke, 1.0, &mut truncated);
        push_text(
            &mut cmds,
            Rect::new(
                rect.origin.x + 6.0,
                rect.origin.y + 6.0,
                rect.size.x - 12.0,
                16.0,
            ),
            label,
            10.0,
            text_color,
            &mut truncated,
        );
    }

    stats.command_count = cmds.len();
    stats.truncated = truncated;
    (cmds, stats)
}
