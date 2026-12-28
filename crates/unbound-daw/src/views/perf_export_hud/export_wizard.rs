use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::Rect;
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::perf_export_hud::copy::{
    COPY_ACC_EXPORT_PANEL, COPY_ACC_EXPORT_PROGRESS_CANVAS, COPY_AUDIT_EMPTY, COPY_BACKUP_HEALTHY,
    COPY_BACKUP_IN_PROGRESS, COPY_BACKUP_NEEDS_RECOVERY, COPY_BACKUP_UNAVAILABLE,
    COPY_CEILING_STEP_DOWN, COPY_CEILING_STEP_UP, COPY_EXPORT_BTN_BACKUP_NOW,
    COPY_EXPORT_BTN_CANCEL, COPY_EXPORT_BTN_RECOVER_NOW, COPY_EXPORT_BTN_START,
    COPY_EXPORT_SECTION_BACKUP, COPY_EXPORT_SECTION_FORMAT, COPY_EXPORT_SECTION_LOUDNESS,
    COPY_EXPORT_SECTION_PROGRESS, COPY_EXPORT_SECTION_SCOPE, COPY_EXPORT_STAGE_COMPLETED,
    COPY_EXPORT_STAGE_FAILED, COPY_EXPORT_STAGE_IDLE, COPY_EXPORT_STAGE_RUNNING,
    COPY_EXPORT_SUBTITLE, COPY_EXPORT_TITLE, COPY_FMT_FLAC_16, COPY_FMT_FLAC_24, COPY_FMT_WAV_16,
    COPY_FMT_WAV_24, COPY_FMT_WAV_32F, COPY_LOUDNESS_ORIGINAL, COPY_LOUDNESS_RELEASE,
    COPY_LOUDNESS_STREAMING, COPY_SCOPE_ALL_STEMS_MASTER, COPY_SCOPE_MASTER_ONLY,
    COPY_SCOPE_SELECTED_STEMS, format_audit_summary, format_backup_age, format_backup_recoverable,
    format_ceiling_badge, format_export_progress,
};
use crate::views::perf_export_hud::state::PerfExportHudState;
use crate::views::perf_export_hud::types::{
    CrashBackupStatus, ExportAudioFormat, ExportProgressState, ExportScope, KEY_EXPORT_BACKUP_BTN,
    KEY_EXPORT_CANCEL_BTN, KEY_EXPORT_CEILING_DOWN_BTN, KEY_EXPORT_CEILING_UP_BTN,
    KEY_EXPORT_FORMAT_BTN_BASE, KEY_EXPORT_FORMAT_ROW, KEY_EXPORT_HEADER,
    KEY_EXPORT_LOUDNESS_BTN_BASE, KEY_EXPORT_LOUDNESS_ROW, KEY_EXPORT_PANEL,
    KEY_EXPORT_PROGRESS_CANVAS, KEY_EXPORT_RECOVER_BTN, KEY_EXPORT_SCOPE_BTN_BASE,
    KEY_EXPORT_SCOPE_ROW, KEY_EXPORT_START_BTN, LoudnessTarget, PerfExportHudAction,
    PerfExportViewportMetrics, indexed_perf_key, perf_hud_key,
};
use crate::views::tracks::is_dark_theme;

pub fn export_format_label(format: ExportAudioFormat) -> &'static str {
    match format {
        ExportAudioFormat::Wav16Bit => COPY_FMT_WAV_16,
        ExportAudioFormat::Wav24Bit => COPY_FMT_WAV_24,
        ExportAudioFormat::Wav32BitFloat => COPY_FMT_WAV_32F,
        ExportAudioFormat::Flac16Bit => COPY_FMT_FLAC_16,
        ExportAudioFormat::Flac24Bit => COPY_FMT_FLAC_24,
    }
}

pub fn export_scope_label(scope: ExportScope) -> &'static str {
    match scope {
        ExportScope::MasterMix => COPY_SCOPE_MASTER_ONLY,
        ExportScope::SelectedStems => COPY_SCOPE_SELECTED_STEMS,
        ExportScope::AllStemsAndMaster => COPY_SCOPE_ALL_STEMS_MASTER,
    }
}

pub fn loudness_target_label(target: LoudnessTarget) -> &'static str {
    match target {
        LoudnessTarget::StreamingMinus14 => COPY_LOUDNESS_STREAMING,
        LoudnessTarget::ReleaseMinus9 => COPY_LOUDNESS_RELEASE,
        LoudnessTarget::OriginalDynamics => COPY_LOUDNESS_ORIGINAL,
    }
}

pub fn build_export_progress_bar_commands(
    state: &PerfExportHudState,
    canvas_w: f32,
    canvas_h: f32,
) -> Vec<Draw2dCommand> {
    let dark = is_dark_theme(state.theme);
    let bg = if dark {
        Draw2dColor::Rgba([22, 26, 36, 255])
    } else {
        Draw2dColor::Rgba([238, 241, 247, 255])
    };
    let border = if dark {
        Draw2dColor::Rgba([58, 66, 84, 255])
    } else {
        Draw2dColor::Rgba([196, 204, 218, 255])
    };
    let (ratio, fill_color) = match &state.export_progress {
        ExportProgressState::Idle => (
            0.0_f32,
            if dark {
                Draw2dColor::Rgba([76, 132, 224, 255])
            } else {
                Draw2dColor::Rgba([38, 98, 198, 255])
            },
        ),
        ExportProgressState::Running {
            progress_percent, ..
        } => (
            (progress_percent / 100.0).clamp(0.0, 1.0),
            if dark {
                Draw2dColor::Rgba([76, 152, 242, 255])
            } else {
                Draw2dColor::Rgba([34, 108, 212, 255])
            },
        ),
        ExportProgressState::Completed => (
            1.0_f32,
            if dark {
                Draw2dColor::Rgba([62, 198, 134, 255])
            } else {
                Draw2dColor::Rgba([28, 148, 92, 255])
            },
        ),
        ExportProgressState::Failed(_) => (
            1.0_f32,
            if dark {
                Draw2dColor::Rgba([236, 82, 82, 255])
            } else {
                Draw2dColor::Rgba([202, 42, 42, 255])
            },
        ),
    };

    let mut cmds = Vec::with_capacity(2);
    cmds.push(Draw2dCommand::Rect {
        rect: Rect::new(0.0, 0.0, canvas_w, canvas_h),
        fill: bg,
        stroke: border,
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let fill_w = (canvas_w - 4.0).max(0.0) * ratio;
    if fill_w > 0.5 {
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(2.0, 2.0, fill_w, (canvas_h - 4.0).max(0.0)),
            fill: fill_color,
            stroke: fill_color,
            stroke_width: 0.0,
            opacity: 0.92,
        });
    }
    cmds
}

pub fn build_export_wizard_panel(
    state: &PerfExportHudState,
    metrics: PerfExportViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let panel_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(
            if metrics.narrow { 8.0 } else { 12.0 },
            if metrics.narrow { 6.0 } else { 10.0 },
            if metrics.narrow { 8.0 } else { 12.0 },
            if metrics.narrow { 6.0 } else { 10.0 },
        ))
        .gap(if metrics.narrow { 5.0 } else { 8.0 });

    view.container(KEY_EXPORT_PANEL, panel_desc, |panel| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        panel.container(KEY_EXPORT_HEADER, header_desc, |header| {
            header.text(
                perf_hud_key("daw_export_title_text"),
                COPY_EXPORT_TITLE,
                TextStyle::sized(if metrics.narrow { 13.0 } else { 15.0 }),
            );
            let stage_label = match &state.export_progress {
                ExportProgressState::Idle => COPY_EXPORT_STAGE_IDLE,
                ExportProgressState::Running { .. } => COPY_EXPORT_STAGE_RUNNING,
                ExportProgressState::Completed => COPY_EXPORT_STAGE_COMPLETED,
                ExportProgressState::Failed(_) => COPY_EXPORT_STAGE_FAILED,
            };
            header.badge(
                perf_hud_key("daw_export_stage_badge"),
                BadgeDesc::label(stage_label),
            );
        });

        if !metrics.narrow {
            panel.text(
                perf_hud_key("daw_export_subtitle_text"),
                COPY_EXPORT_SUBTITLE,
                TextStyle::sized(11.0),
            );
        }

        panel.text(
            perf_hud_key("daw_export_format_label"),
            COPY_EXPORT_SECTION_FORMAT,
            TextStyle::sized(12.0),
        );
        let format_row_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        panel.container(KEY_EXPORT_FORMAT_ROW, format_row_desc, |row| {
            for (idx, format) in ExportAudioFormat::ALL.iter().copied().enumerate() {
                let active = state.export_config.format == format;
                let label = export_format_label(format);
                let key = indexed_perf_key(KEY_EXPORT_FORMAT_BTN_BASE, idx);
                let btn = ButtonDesc::new(Rect::ZERO, label)
                    .with_variant(if active {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(label);
                row.button_action(key, btn, PerfExportHudAction::SelectExportFormat(format));
                row.declare_semantic(key, Role::Button, label);
            }
        });

        panel.text(
            perf_hud_key("daw_export_scope_label"),
            COPY_EXPORT_SECTION_SCOPE,
            TextStyle::sized(12.0),
        );
        let scope_row_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        panel.container(KEY_EXPORT_SCOPE_ROW, scope_row_desc, |row| {
            for (idx, scope) in ExportScope::ALL.iter().copied().enumerate() {
                let active = state.export_config.scope == scope;
                let label = export_scope_label(scope);
                let key = indexed_perf_key(KEY_EXPORT_SCOPE_BTN_BASE, idx);
                let btn = ButtonDesc::new(Rect::ZERO, label)
                    .with_variant(if active {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(label);
                row.button_action(key, btn, PerfExportHudAction::SelectExportScope(scope));
                row.declare_semantic(key, Role::Button, label);
            }
        });

        panel.text(
            perf_hud_key("daw_export_loudness_label"),
            COPY_EXPORT_SECTION_LOUDNESS,
            TextStyle::sized(12.0),
        );
        let loudness_row_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        panel.container(KEY_EXPORT_LOUDNESS_ROW, loudness_row_desc, |row| {
            for (idx, target) in LoudnessTarget::ALL.iter().copied().enumerate() {
                let active = state.export_config.loudness_target == target;
                let label = loudness_target_label(target);
                let key = indexed_perf_key(KEY_EXPORT_LOUDNESS_BTN_BASE, idx);
                let btn = ButtonDesc::new(Rect::ZERO, label)
                    .with_variant(if active {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(label);
                row.button_action(key, btn, PerfExportHudAction::SelectLoudnessTarget(target));
                row.declare_semantic(key, Role::Button, label);
            }
        });

        let ceiling_row_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        panel.container(
            perf_hud_key("daw_export_ceiling_row"),
            ceiling_row_desc,
            |row| {
                row.badge(
                    perf_hud_key("daw_export_ceiling_badge"),
                    BadgeDesc::label(format_ceiling_badge(
                        state.export_config.true_peak_ceiling_dbtp,
                    )),
                );
                let down_btn = ButtonDesc::new(Rect::ZERO, COPY_CEILING_STEP_DOWN)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(COPY_CEILING_STEP_DOWN);
                row.button_action(
                    KEY_EXPORT_CEILING_DOWN_BTN,
                    down_btn,
                    PerfExportHudAction::StepTruePeakCeiling(-0.5),
                );
                row.declare_semantic(
                    KEY_EXPORT_CEILING_DOWN_BTN,
                    Role::Button,
                    COPY_CEILING_STEP_DOWN,
                );

                let up_btn = ButtonDesc::new(Rect::ZERO, COPY_CEILING_STEP_UP)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(COPY_CEILING_STEP_UP);
                row.button_action(
                    KEY_EXPORT_CEILING_UP_BTN,
                    up_btn,
                    PerfExportHudAction::StepTruePeakCeiling(0.5),
                );
                row.declare_semantic(
                    KEY_EXPORT_CEILING_UP_BTN,
                    Role::Button,
                    COPY_CEILING_STEP_UP,
                );

                let start_btn = ButtonDesc::new(Rect::ZERO, COPY_EXPORT_BTN_START)
                    .with_variant(ButtonVariant::Primary)
                    .compact()
                    .with_accessible_name(COPY_EXPORT_BTN_START);
                row.button_action(
                    KEY_EXPORT_START_BTN,
                    start_btn,
                    PerfExportHudAction::StartExport,
                );
                row.declare_semantic(KEY_EXPORT_START_BTN, Role::Button, COPY_EXPORT_BTN_START);

                if matches!(state.export_progress, ExportProgressState::Running { .. }) {
                    let cancel_btn = ButtonDesc::new(Rect::ZERO, COPY_EXPORT_BTN_CANCEL)
                        .with_variant(ButtonVariant::Subtle)
                        .compact()
                        .with_accessible_name(COPY_EXPORT_BTN_CANCEL);
                    row.button_action(
                        KEY_EXPORT_CANCEL_BTN,
                        cancel_btn,
                        PerfExportHudAction::CancelExport,
                    );
                    row.declare_semantic(
                        KEY_EXPORT_CANCEL_BTN,
                        Role::Button,
                        COPY_EXPORT_BTN_CANCEL,
                    );
                }
            },
        );

        panel.text(
            perf_hud_key("daw_export_progress_section_title"),
            COPY_EXPORT_SECTION_PROGRESS,
            TextStyle::sized(12.0),
        );
        let progress_cmds = build_export_progress_bar_commands(
            state,
            metrics.progress_bar_size.x,
            metrics.progress_bar_size.y,
        );
        panel.canvas_draw_list(
            KEY_EXPORT_PROGRESS_CANVAS,
            Some(metrics.progress_bar_size),
            progress_cmds,
        );
        panel.declare_semantic(
            KEY_EXPORT_PROGRESS_CANVAS,
            Role::Canvas,
            COPY_ACC_EXPORT_PROGRESS_CANVAS,
        );

        let progress_caption = match &state.export_progress {
            ExportProgressState::Idle => COPY_EXPORT_STAGE_IDLE.to_string(),
            ExportProgressState::Running {
                progress_percent,
                current_item,
            } => format_export_progress(*progress_percent, current_item),
            ExportProgressState::Completed => COPY_EXPORT_STAGE_COMPLETED.to_string(),
            ExportProgressState::Failed(reason) => {
                format!("{COPY_EXPORT_STAGE_FAILED}：{reason}")
            }
        };
        panel.text(
            perf_hud_key("daw_export_progress_caption"),
            progress_caption,
            TextStyle::sized(11.0),
        );

        let audit_text = match &state.last_audit_summary {
            Some(summary) => format_audit_summary(
                summary.exported_file_count,
                summary.measured_lufs,
                summary.measured_true_peak_dbtp,
                summary.clipped,
            ),
            None => COPY_AUDIT_EMPTY.to_string(),
        };
        panel.text(
            perf_hud_key("daw_export_audit_text"),
            audit_text,
            TextStyle::sized(11.0),
        );

        let backup_row_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill(Token::SURFACE_SUNKEN.raw())
            .padding(Edges::ltrb(8.0, 4.0, 8.0, 4.0))
            .gap(8.0);
        panel.container(
            perf_hud_key("daw_export_backup_row"),
            backup_row_desc,
            |row| {
                row.text(
                    perf_hud_key("daw_export_backup_section_title"),
                    COPY_EXPORT_SECTION_BACKUP,
                    TextStyle::sized(11.0),
                );
                let (backup_badge, backup_detail) = match &state.backup_status {
                    CrashBackupStatus::Healthy { minutes_since_last } => {
                        (COPY_BACKUP_HEALTHY, format_backup_age(*minutes_since_last))
                    }
                    CrashBackupStatus::BackupInProgress => {
                        (COPY_BACKUP_IN_PROGRESS, COPY_BACKUP_IN_PROGRESS.to_string())
                    }
                    CrashBackupStatus::NeedsRecovery {
                        recoverable_snapshots,
                    } => (
                        COPY_BACKUP_NEEDS_RECOVERY,
                        format_backup_recoverable(*recoverable_snapshots),
                    ),
                    CrashBackupStatus::Unavailable => {
                        (COPY_BACKUP_UNAVAILABLE, COPY_BACKUP_UNAVAILABLE.to_string())
                    }
                };
                row.badge(
                    perf_hud_key("daw_export_backup_badge"),
                    BadgeDesc::label(backup_badge),
                );
                row.text(
                    perf_hud_key("daw_export_backup_detail"),
                    backup_detail,
                    TextStyle::sized(11.0),
                );
                let backup_btn = ButtonDesc::new(Rect::ZERO, COPY_EXPORT_BTN_BACKUP_NOW)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(COPY_EXPORT_BTN_BACKUP_NOW);
                row.button_action(
                    KEY_EXPORT_BACKUP_BTN,
                    backup_btn,
                    PerfExportHudAction::RequestManualBackup,
                );
                row.declare_semantic(
                    KEY_EXPORT_BACKUP_BTN,
                    Role::Button,
                    COPY_EXPORT_BTN_BACKUP_NOW,
                );
                let recover_btn = ButtonDesc::new(Rect::ZERO, COPY_EXPORT_BTN_RECOVER_NOW)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(COPY_EXPORT_BTN_RECOVER_NOW);
                row.button_action(
                    KEY_EXPORT_RECOVER_BTN,
                    recover_btn,
                    PerfExportHudAction::RecoverLatestSnapshot,
                );
                row.declare_semantic(
                    KEY_EXPORT_RECOVER_BTN,
                    Role::Button,
                    COPY_EXPORT_BTN_RECOVER_NOW,
                );
            },
        );
    });
    view.declare_semantic(KEY_EXPORT_PANEL, Role::Group, COPY_ACC_EXPORT_PANEL);
}
