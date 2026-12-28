use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;

use crate::views::perf_export_hud::copy::{
    COPY_STATUS_CEILING_REJECTED, COPY_STATUS_EXPORT_NO_STEMS, UI_COPY_CATALOG,
};
use crate::views::perf_export_hud::export_wizard::build_export_progress_bar_commands;
use crate::views::perf_export_hud::hud_view::{
    build_callback_budget_bar_commands, build_perf_export_hud_workspace,
};
use crate::views::perf_export_hud::preset_row::{
    apply_preset_row_action, handle_preset_row_key_activation,
};
use crate::views::perf_export_hud::state::{
    PerfExportHudState, apply_perf_export_action, default_preset_rows,
};
use crate::views::perf_export_hud::types::{
    A11yNavKey, CrashBackupStatus, ExportAudioFormat, ExportAuditSummary, ExportProgressState,
    ExportScope, HudAlertLevel, HudDisplayMode, KEY_PRESET_LOAD_BTN_BASE, LoudnessTarget,
    PerfExportHudAction, PerfExportHudError, PerfExportHudEvent, PerfExportViewportMetrics,
    PerfTelemetrySnapshot, PresetRowAction, indexed_perf_key,
};

struct PerfExportHudHarnessApp {
    state: PerfExportHudState,
    metrics: PerfExportViewportMetrics,
}

impl PerfExportHudHarnessApp {
    fn new(theme: ThemeKind, width: f32, height: f32, scale: f32) -> Self {
        Self {
            state: PerfExportHudState::new(
                theme,
                HudDisplayMode::ExpandedDetail,
                default_preset_rows(),
            ),
            metrics: PerfExportViewportMetrics::from_viewport(width, height, scale),
        }
    }
}

impl Application for PerfExportHudHarnessApp {
    type State = PerfExportHudState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<PerfExportHudAction>(ctx) {
            let _ = state.apply_action(action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_perf_export_hud_workspace(state, self.metrics, builder);
    }
}

#[test]
fn hud_xrun_and_true_peak_alerts_emit_freeze_hotspot_action() {
    let mut state = PerfExportHudState::default();
    assert_eq!(state.telemetry.alert_level(), HudAlertLevel::Normal);

    let telemetry = PerfTelemetrySnapshot {
        xrun_count: 3,
        ..PerfTelemetrySnapshot::default()
    };
    state
        .apply_action(PerfExportHudAction::UpdateTelemetry(telemetry))
        .expect("update xrun telemetry");
    assert_eq!(state.telemetry.alert_level(), HudAlertLevel::Critical);
    assert!(state.telemetry.has_xrun_alert());

    state
        .apply_action(PerfExportHudAction::TriggerFreezeHotspotSuggestion)
        .expect("emit freeze hotspot");
    let events = state.drain_events();
    assert_eq!(
        events,
        vec![PerfExportHudEvent::SuggestFreezeHotspotTrack {
            track_id: 1,
            track_name: "主合成器铺底".to_string(),
        }]
    );

    state
        .apply_action(PerfExportHudAction::ResetXrunCounter)
        .expect("reset xrun");
    assert_eq!(state.telemetry.xrun_count, 0);
    assert_eq!(state.telemetry.alert_level(), HudAlertLevel::Normal);

    let mut peak_telemetry = state.telemetry.clone();
    peak_telemetry.master_true_peak_dbtp = -0.3;
    state
        .apply_action(PerfExportHudAction::UpdateTelemetry(peak_telemetry))
        .expect("update peak telemetry");
    assert!(state.telemetry.has_true_peak_alert());
    assert_eq!(state.telemetry.alert_level(), HudAlertLevel::Critical);

    state
        .apply_action(PerfExportHudAction::ToggleHudDisplayMode)
        .expect("toggle compact");
    assert_eq!(state.hud_mode, HudDisplayMode::CompactTopBar);
}

#[test]
fn export_wizard_validates_params_and_emits_export_and_audit_states() {
    let mut state = PerfExportHudState::default();

    let err = state
        .apply_action(PerfExportHudAction::SetTruePeakCeiling(-0.4))
        .expect_err("must reject ceiling above -1.0");
    assert!(matches!(
        err,
        PerfExportHudError::TruePeakCeilingAboveLimit { .. }
    ));
    assert_eq!(state.status_message, COPY_STATUS_CEILING_REJECTED);

    state
        .apply_action(PerfExportHudAction::SelectExportFormat(
            ExportAudioFormat::Flac24Bit,
        ))
        .expect("select flac 24");
    state
        .apply_action(PerfExportHudAction::SelectExportScope(
            ExportScope::SelectedStems,
        ))
        .expect("select stems");
    state
        .apply_action(PerfExportHudAction::SetSelectedStemIds(Vec::new()))
        .expect("clear stems");

    let no_stems = state
        .apply_action(PerfExportHudAction::StartExport)
        .expect_err("selected stems requires non-empty selection");
    assert_eq!(no_stems, PerfExportHudError::NoSelectedStemsForScope);
    assert_eq!(state.status_message, COPY_STATUS_EXPORT_NO_STEMS);

    state
        .apply_action(PerfExportHudAction::SetSelectedStemIds(vec![1, 2]))
        .expect("restore stems");
    state
        .apply_action(PerfExportHudAction::SelectLoudnessTarget(
            LoudnessTarget::ReleaseMinus9,
        ))
        .expect("select -9 loudness");
    state
        .apply_action(PerfExportHudAction::SetTruePeakCeiling(-1.2))
        .expect("set -1.2 ceiling");

    state
        .apply_action(PerfExportHudAction::StartExport)
        .expect("start export");
    let events = state.drain_events();
    assert_eq!(events.len(), 1);
    match &events[0] {
        PerfExportHudEvent::ExportRequested(req) => {
            assert_eq!(req.format, ExportAudioFormat::Flac24Bit);
            assert_eq!(req.scope, ExportScope::SelectedStems);
            assert_eq!(req.loudness_target, LoudnessTarget::ReleaseMinus9);
            assert!((req.true_peak_ceiling_dbtp - (-1.2)).abs() < 1e-6);
            assert_eq!(req.selected_stem_ids, vec![1, 2]);
        }
        other => panic!("unexpected event: {other:?}"),
    }

    state
        .apply_action(PerfExportHudAction::RecordExportAudit(ExportAuditSummary {
            exported_file_count: 2,
            measured_lufs: -9.1,
            measured_true_peak_dbtp: -1.3,
            clipped: false,
            output_folder_label: "导出目录".to_string(),
        }))
        .expect("record audit");
    assert_eq!(state.export_progress, ExportProgressState::Completed);
    assert!(state.last_audit_summary.is_some());

    state
        .apply_action(PerfExportHudAction::SetBackupStatus(
            CrashBackupStatus::NeedsRecovery {
                recoverable_snapshots: 2,
            },
        ))
        .expect("set backup status");
    state
        .apply_action(PerfExportHudAction::RequestManualBackup)
        .expect("request backup");
    assert_eq!(state.backup_status, CrashBackupStatus::BackupInProgress);
    assert_eq!(
        state.drain_events(),
        vec![PerfExportHudEvent::BackupSnapshotRequested]
    );
}

#[test]
fn preset_row_click_and_keyboard_activation_emit_load_callback_and_invalidate() {
    let app = PerfExportHudHarnessApp::new(ThemeKind::Dark, 1280.0, 800.0, 1.5);
    let mut runtime = AppRuntime::new(app, Vec2::new(1280.0, 800.0));
    let mut rows = default_preset_rows();

    let key_action = handle_preset_row_key_activation(Some("drum-punch-kit"), A11yNavKey::Enter)
        .expect("enter activates focused preset row");
    assert_eq!(
        key_action,
        PresetRowAction::LoadPreset("drum-punch-kit".to_string())
    );
    let space_action =
        handle_preset_row_key_activation(Some("master-streaming-clean"), A11yNavKey::Space)
            .expect("space activates focused preset row");
    assert_eq!(
        space_action,
        PresetRowAction::LoadPreset("master-streaming-clean".to_string())
    );
    assert!(handle_preset_row_key_activation(Some("drum-punch-kit"), A11yNavKey::Tab).is_none());

    let mut received_ids = Vec::new();
    let applied = apply_preset_row_action(&mut rows, &mut runtime, key_action, |id| {
        received_ids.push(id);
    });
    assert!(applied);
    assert_eq!(received_ids, vec!["drum-punch-kit".to_string()]);
    assert!(rows[1].is_loaded);
    assert!(!rows[0].is_loaded);

    let mut state = PerfExportHudState::default();
    let second_preset_key = indexed_perf_key(KEY_PRESET_LOAD_BTN_BASE, 1);
    assert!(
        apply_perf_export_action(
            &mut state,
            &mut runtime,
            PerfExportHudAction::FocusWidget(second_preset_key),
        )
        .expect("focus preset row")
    );
    assert!(
        apply_perf_export_action(
            &mut state,
            &mut runtime,
            PerfExportHudAction::NavigateFocus(A11yNavKey::Space),
        )
        .expect("space loads focused preset")
    );
    assert_eq!(
        state.drain_events(),
        vec![PerfExportHudEvent::LoadPresetRequested(
            "drum-punch-kit".to_string()
        )]
    );
}

#[test]
fn offscreen_views_render_dark_and_light_at_1280x800_and_1024x720_hidpi() {
    let viewports = [(1280.0_f32, 800.0_f32, 1.5_f32), (1024.0, 720.0, 1.5)];
    for theme in [ThemeKind::Dark, ThemeKind::Light] {
        for (width, height, scale) in viewports {
            let app = PerfExportHudHarnessApp::new(theme, width, height, scale);
            let mut runtime = AppRuntime::new(app, Vec2::new(width, height));
            let metrics = PerfExportViewportMetrics::from_viewport(width, height, scale);
            let mut state = PerfExportHudState::new(
                theme,
                HudDisplayMode::ExpandedDetail,
                default_preset_rows(),
            );

            let budget_cmds = build_callback_budget_bar_commands(
                &state,
                metrics.budget_bar_size.x,
                metrics.budget_bar_size.y,
            );
            assert!(!budget_cmds.is_empty());

            let progress_cmds = build_export_progress_bar_commands(
                &state,
                metrics.progress_bar_size.x,
                metrics.progress_bar_size.y,
            );
            assert!(!progress_cmds.is_empty());

            let rev_before = state.revision;
            assert!(
                apply_perf_export_action(
                    &mut state,
                    &mut runtime,
                    PerfExportHudAction::NavigateFocus(A11yNavKey::Tab),
                )
                .expect("tab navigation invalidates")
            );
            assert!(state.revision > rev_before);

            let err = apply_perf_export_action(
                &mut state,
                &mut runtime,
                PerfExportHudAction::SetTruePeakCeiling(-0.1),
            );
            assert!(matches!(
                err,
                Err(PerfExportHudError::TruePeakCeilingAboveLimit { .. })
            ));
        }
    }
}

#[test]
fn ui_copy_catalog_is_pure_natural_chinese_without_internal_tokens() {
    let forbidden = [
        concat!("Vul", "kan"),
        concat!("unbound-", "ui"),
        concat!("unbound-", "webview"),
        concat!("View", "Builder"),
        concat!("Engine", "Snapshot"),
        concat!("Offscreen", "TestHarness"),
        concat!("Patch", "Graph"),
        concat!("Sample", "Frame"),
        concat!("Bpm", "Milli"),
        "runtime.invalidate",
        "dBTP",
        "LUFS",
        "XRUN",
        "CPU",
        "p99",
        "HUD",
        concat!("A", "DR"),
        concat!("Iss", "ue"),
        concat!("P", "R"),
        concat!("F", "FI"),
        concat!("M", "CP"),
    ];
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch)),
            "copy entry must contain Chinese characters: {entry}"
        );
        for token in forbidden {
            assert!(
                !entry.contains(token),
                "unexpected internal token {token} in copy: {entry}"
            );
        }
    }
}
