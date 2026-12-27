use std::path::PathBuf;
use std::sync::Arc;

use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_daw::app::DawAppState;
use unbound_daw::bridge::{
    BridgeError, CollabStatusSummary, EngineSnapshot, EngineStatus, ExportState, MeterLevels,
    SynthParamsSnapshot, TransportState, UiEngineBridge, UiEngineCommand,
};
use unbound_daw::views::layout::format_export_acoustic_badge;
use unbound_daw::views::meters::{WorkspaceTelemetry, format_status_bar_export_notice};
use unbound_daw::views::shortcuts::{
    NativeFocusEvent, ShortcutCommand, ShortcutContext, ShortcutKey, ShortcutModifiers,
    TextInputFieldKind, TextInputFocusTracker, build_shortcut_context, resolve_global_shortcut,
};
use unbound_daw::views::tempo_track::{
    TEMPO_TRACK_DEFAULT_HEIGHT_PX, TEMPO_TRACK_MAX_BPM_MILLI, TEMPO_TRACK_MIN_BPM_MILLI,
    TEMPO_TRACK_NARROW_HEIGHT_PX, TempoPointDragPreview, TempoTrackAction, TempoTrackViewState,
    bpm_to_y, build_clip_stretch_action, build_tempo_curve_op, build_tempo_remove_op,
    build_tempo_track_draw_commands, build_tempo_upsert_op, build_time_signature_remove_op,
    build_time_signature_upsert_op, clamp_bpm_milli, dispatch_tempo_track_action,
    effective_lane_height_px, format_time_signature_badge, hit_test_tempo_point,
    hit_test_time_signature_marker, lane_x_to_tick, parse_bpm_input_milli, stretch_mode_label,
    tempo_curve_label, tick_to_lane_x, y_to_bpm_milli,
};
use unbound_daw::views::{
    KEY_PARAM_NUMERIC_INPUT, KEY_PLAY_BTN, KEY_PROJECT_TITLE_INPUT, KEY_TEMPO_BPM_INPUT,
    WorkspaceShellContext, WorkspaceViewState, build_workspace_shell, is_track_rename_input_key,
    resolve_text_input_field_kind, track_rename_input_key,
};
use unbound_daw_core::acoustic::{ExportAcousticSummary, GateVerdictStatus, SILENCE_DBFS};
use unbound_daw_core::bus::{Actor, Command, Transaction};
use unbound_daw_core::diff::DiffOverlaySnapshot;
use unbound_daw_core::id::{ClipId, PatchNodeId, TrackId};
use unbound_daw_core::model::Project;
use unbound_daw_core::preview::PreviewSlot;
use unbound_daw_core::tempo_map::{
    AudioStretchMode, StretchRatioMilli, TempoCurve, TempoMap, TempoPoint, TimeSignaturePoint,
};
use unbound_daw_core::tempo_ops::{
    TIME_SIGNATURE_ALLOWED_DENOMINATORS, TempoWriteOp, TimeSignatureWriteOp,
};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, PPQ, Tick, TimeSignature};
use unbound_daw_dsp::{
    AcousticReport, DetailedAcousticReport, DspNodeDescriptor, build_demo_project,
};
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;
use unbound_ui::widgets::Draw2dCommand;

struct E7ShellHarnessApp {
    project: Project,
    workspace: WorkspaceViewState,
    theme: ThemeKind,
    viewport_width: f32,
    viewport_height: f32,
    export_state: ExportState,
}

struct E7ShellHarnessState {
    app_state: DawAppState,
    project: Project,
    workspace: WorkspaceViewState,
}

impl Application for E7ShellHarnessApp {
    type State = E7ShellHarnessState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        let snapshot = make_test_snapshot(self.export_state.clone());
        E7ShellHarnessState {
            app_state: DawAppState {
                snapshot,
                theme: self.theme,
                export_dir: PathBuf::from("."),
                notice_message: None,
            },
            project: self.project.clone(),
            workspace: self.workspace.clone(),
        }
    }

    fn reduce(
        &mut self,
        _state: &mut Self::State,
        _event: AppEvent,
        _ctx: &mut AppContext,
    ) -> EventOutcome {
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, view: &mut ViewBuilder<'_>) {
        let ctx = WorkspaceShellContext {
            app_state: &state.app_state,
            project: &state.project,
            workspace: &state.workspace,
            viewport_width: self.viewport_width,
            viewport_height: self.viewport_height,
        };
        build_workspace_shell(&ctx, view);
    }
}

fn make_test_snapshot(export_state: ExportState) -> EngineSnapshot {
    EngineSnapshot {
        project_name: "测试工程".to_string(),
        project_revision: 1,
        transport: TransportState::Stopped,
        bpm_milli: 120_000,
        loop_enabled: false,
        playhead_tick: PPQ,
        bar: 1,
        beat: 1,
        tick_in_beat: 0,
        sample_rate_hz: 48_000,
        meters: MeterLevels::default(),
        can_undo: true,
        can_redo: false,
        undo_depth: 1,
        redo_depth: 0,
        status: EngineStatus::Ready,
        active_track_index: 0,
        tracks: Vec::new(),
        synth_params: SynthParamsSnapshot::default(),
        export_state,
        last_actor: None,
    }
}

struct RecordingTempoBridge {
    project: Arc<Project>,
    tempo_ops: Vec<TempoWriteOp>,
    ts_ops: Vec<TimeSignatureWriteOp>,
    stretch_calls: Vec<(TrackId, ClipId, AudioStretchMode, Option<StretchRatioMilli>)>,
    export_summary: Option<ExportAcousticSummary>,
}

impl RecordingTempoBridge {
    fn new(project: Arc<Project>, export_summary: Option<ExportAcousticSummary>) -> Self {
        Self {
            project,
            tempo_ops: Vec::new(),
            ts_ops: Vec::new(),
            stretch_calls: Vec::new(),
            export_summary,
        }
    }

    fn dummy_snapshot() -> EngineSnapshot {
        make_test_snapshot(ExportState::Idle)
    }
}

impl UiEngineBridge for RecordingTempoBridge {
    fn snapshot(&self) -> EngineSnapshot {
        Self::dummy_snapshot()
    }

    fn dispatch(&mut self, _command: UiEngineCommand) -> Result<EngineSnapshot, BridgeError> {
        Ok(Self::dummy_snapshot())
    }

    fn poll(&mut self, _dt_secs: f32) -> EngineSnapshot {
        Self::dummy_snapshot()
    }

    fn active_project(&self) -> Arc<Project> {
        Arc::clone(&self.project)
    }

    fn workspace_telemetry(&self) -> WorkspaceTelemetry {
        WorkspaceTelemetry::default()
    }

    fn dispatch_transaction(&mut self, _tx: Transaction) -> Result<EngineSnapshot, BridgeError> {
        Ok(Self::dummy_snapshot())
    }

    fn collab_status(&self) -> CollabStatusSummary {
        CollabStatusSummary::default()
    }

    fn diff_overlay_snapshot(&self) -> Option<DiffOverlaySnapshot> {
        None
    }

    fn collab_begin_preview(
        &mut self,
        _label: &str,
        _commands: Vec<Command>,
    ) -> Result<CollabStatusSummary, BridgeError> {
        Ok(CollabStatusSummary::default())
    }

    fn collab_switch_preview_slot(
        &mut self,
        _slot: PreviewSlot,
    ) -> Result<CollabStatusSummary, BridgeError> {
        Ok(CollabStatusSummary::default())
    }

    fn collab_commit_preview(&mut self) -> Result<CollabStatusSummary, BridgeError> {
        Ok(CollabStatusSummary::default())
    }

    fn collab_discard_preview(&mut self) -> Result<CollabStatusSummary, BridgeError> {
        Ok(CollabStatusSummary::default())
    }

    fn collab_rollback_to_revision(
        &mut self,
        _target_revision: u64,
    ) -> Result<CollabStatusSummary, BridgeError> {
        Ok(CollabStatusSummary::default())
    }

    fn last_export_report(&self) -> Option<AcousticReport> {
        None
    }

    fn last_detailed_export_report(&self) -> Option<DetailedAcousticReport> {
        None
    }

    fn active_track_node_descriptors(&self) -> Vec<(PatchNodeId, String, bool, DspNodeDescriptor)> {
        Vec::new()
    }

    fn apply_tempo_write_op(
        &mut self,
        op: TempoWriteOp,
        _actor: Actor,
    ) -> Result<EngineSnapshot, BridgeError> {
        self.tempo_ops.push(op);
        Ok(Self::dummy_snapshot())
    }

    fn apply_time_signature_write_op(
        &mut self,
        op: TimeSignatureWriteOp,
        _actor: Actor,
    ) -> Result<EngineSnapshot, BridgeError> {
        self.ts_ops.push(op);
        Ok(Self::dummy_snapshot())
    }

    fn set_audio_clip_stretch_mode(
        &mut self,
        track_id: TrackId,
        clip_id: ClipId,
        mode: AudioStretchMode,
        ratio_milli: Option<StretchRatioMilli>,
        _actor: Actor,
    ) -> Result<EngineSnapshot, BridgeError> {
        self.stretch_calls
            .push((track_id, clip_id, mode, ratio_milli));
        Ok(Self::dummy_snapshot())
    }

    fn last_export_summary(&self) -> Option<ExportAcousticSummary> {
        self.export_summary
    }
}

fn sample_export_summary(clipped: bool) -> ExportAcousticSummary {
    ExportAcousticSummary {
        sample_rate_hz: 48_000,
        frame_count: 96_000,
        integrated_lufs: -14.2,
        lufs_gated: true,
        true_peak_dbtp: if clipped { 0.3 } else { -1.4 },
        sample_peak_dbfs: if clipped { 0.0 } else { -1.5 },
        rms_dbfs: -16.8,
        clip_sample_count: if clipped { 4 } else { 0 },
        nan_inf_count: 0,
        gate_status: if clipped {
            GateVerdictStatus::Fail
        } else {
            GateVerdictStatus::Pass
        },
    }
}

#[test]
fn native_focus_reducer_covers_all_three_field_kinds_and_stale_blur_idempotency() {
    let track_key = track_rename_input_key(7);
    assert!(is_track_rename_input_key(track_key));
    assert!(!is_track_rename_input_key(KEY_PLAY_BTN));
    assert_eq!(
        resolve_text_input_field_kind(track_key),
        Some(TextInputFieldKind::TrackRename)
    );
    assert_eq!(
        resolve_text_input_field_kind(KEY_PROJECT_TITLE_INPUT),
        Some(TextInputFieldKind::ProjectTitle)
    );
    assert_eq!(
        resolve_text_input_field_kind(KEY_PARAM_NUMERIC_INPUT),
        Some(TextInputFieldKind::ParamNumericInput)
    );
    assert_eq!(
        resolve_text_input_field_kind(KEY_TEMPO_BPM_INPUT),
        Some(TextInputFieldKind::ParamNumericInput)
    );
    assert_eq!(resolve_text_input_field_kind(KEY_PLAY_BTN), None);

    let mut tracker = TextInputFocusTracker::default();

    let out_focus = tracker.reduce_daw_focus_event(NativeFocusEvent::Focus {
        widget_key: track_key,
    });
    assert!(out_focus.changed);
    assert!(out_focus.text_input_focused);
    assert_eq!(
        out_focus.active_field_kind,
        Some(TextInputFieldKind::TrackRename)
    );
    assert!(!out_focus.should_restore_global_shortcuts);

    let ctx_focused = build_shortcut_context(&tracker, true, false, false);
    assert!(ctx_focused.text_input_focused);
    assert_eq!(
        resolve_global_shortcut(ShortcutKey::Space, ShortcutModifiers::NONE, ctx_focused),
        None
    );
    assert_eq!(
        resolve_global_shortcut(ShortcutKey::KeyR, ShortcutModifiers::NONE, ctx_focused),
        None
    );
    assert_eq!(
        resolve_global_shortcut(ShortcutKey::KeyS, ShortcutModifiers::PRIMARY, ctx_focused),
        Some(ShortcutCommand::SaveProjectDialog)
    );
    assert_eq!(
        resolve_global_shortcut(ShortcutKey::Escape, ShortcutModifiers::NONE, ctx_focused),
        Some(ShortcutCommand::CancelActiveEdit)
    );

    let out_switch = tracker.reduce_daw_focus_event(NativeFocusEvent::Focus {
        widget_key: KEY_PROJECT_TITLE_INPUT,
    });
    assert!(out_switch.changed);
    assert!(out_switch.text_input_focused);
    assert_eq!(
        out_switch.active_field_kind,
        Some(TextInputFieldKind::ProjectTitle)
    );
    assert!(!out_switch.should_restore_global_shortcuts);

    let out_stale_blur = tracker.reduce_daw_focus_event(NativeFocusEvent::Blur {
        widget_key: track_key,
    });
    assert!(!out_stale_blur.changed);
    assert!(out_stale_blur.text_input_focused);
    assert_eq!(
        out_stale_blur.active_field_kind,
        Some(TextInputFieldKind::ProjectTitle)
    );
    assert!(!out_stale_blur.should_restore_global_shortcuts);

    let out_commit = tracker.reduce_daw_focus_event(NativeFocusEvent::Commit {
        widget_key: KEY_PROJECT_TITLE_INPUT,
    });
    assert!(out_commit.changed);
    assert!(!out_commit.text_input_focused);
    assert_eq!(out_commit.active_field_kind, None);
    assert!(out_commit.should_restore_global_shortcuts);

    let out_dup_blur = tracker.reduce_daw_focus_event(NativeFocusEvent::Blur {
        widget_key: KEY_PROJECT_TITLE_INPUT,
    });
    assert!(!out_dup_blur.changed);
    assert!(!out_dup_blur.should_restore_global_shortcuts);

    let ctx_restored = build_shortcut_context(&tracker, false, false, false);
    assert!(!ctx_restored.text_input_focused);
    assert_eq!(
        resolve_global_shortcut(ShortcutKey::Space, ShortcutModifiers::NONE, ctx_restored),
        Some(ShortcutCommand::TogglePlayStop)
    );

    let _ = tracker.reduce_daw_focus_event(NativeFocusEvent::Focus {
        widget_key: KEY_TEMPO_BPM_INPUT,
    });
    let out_cancel = tracker.reduce_daw_focus_event(NativeFocusEvent::Cancel {
        widget_key: KEY_TEMPO_BPM_INPUT,
    });
    assert!(out_cancel.changed);
    assert!(!out_cancel.text_input_focused);
    assert!(out_cancel.should_restore_global_shortcuts);

    let _ = tracker.reduce_daw_focus_event(NativeFocusEvent::Focus {
        widget_key: KEY_PARAM_NUMERIC_INPUT,
    });
    let out_outside = tracker.reduce_daw_focus_event(NativeFocusEvent::PointerDownOutside);
    assert!(out_outside.changed);
    assert!(!out_outside.text_input_focused);
    assert!(out_outside.should_restore_global_shortcuts);

    let _ = tracker.reduce_daw_focus_event(NativeFocusEvent::Focus {
        widget_key: KEY_PARAM_NUMERIC_INPUT,
    });
    let out_non_text = tracker.reduce_daw_focus_event(NativeFocusEvent::Focus {
        widget_key: KEY_PLAY_BTN,
    });
    assert!(out_non_text.changed);
    assert!(!out_non_text.text_input_focused);
    assert!(out_non_text.should_restore_global_shortcuts);
}

#[test]
fn tempo_track_geometry_ops_hit_test_and_bridge_dispatch_work_deterministically() {
    assert_eq!(clamp_bpm_milli(5_000).get(), TEMPO_TRACK_MIN_BPM_MILLI);
    assert_eq!(clamp_bpm_milli(999_000).get(), TEMPO_TRACK_MAX_BPM_MILLI);
    assert_eq!(
        parse_bpm_input_milli("10.0").map(BpmMilli::get),
        Some(20_000)
    );
    assert_eq!(
        parse_bpm_input_milli("420.5").map(BpmMilli::get),
        Some(300_000)
    );
    assert_eq!(
        parse_bpm_input_milli("128.5").map(BpmMilli::get),
        Some(128_500)
    );
    assert_eq!(parse_bpm_input_milli(""), None);
    assert_eq!(parse_bpm_input_milli("abc"), None);

    let y_high = bpm_to_y(240.0, 100.0);
    let y_low = bpm_to_y(60.0, 100.0);
    assert!(y_high < y_low);
    let roundtrip = y_to_bpm_milli(bpm_to_y(135.0, 100.0), 100.0);
    assert!((roundtrip.get() as i32 - 135_000).abs() <= 500);

    let x = tick_to_lane_x(PPQ * 4, 0, 0.05);
    assert_eq!(lane_x_to_tick(x, 0, 0.05), Tick::new(PPQ * 4));

    assert_eq!(build_tempo_remove_op(Tick::ZERO), None);
    assert_eq!(
        build_tempo_remove_op(Tick::new(PPQ * 4)),
        Some(TempoWriteOp::RemovePoint {
            tick: Tick::new(PPQ * 4)
        })
    );
    assert_eq!(
        build_tempo_upsert_op(Tick::new(PPQ * 2), 999_999, TempoCurve::Linear),
        TempoWriteOp::UpsertPoint {
            tick: Tick::new(PPQ * 2),
            bpm_milli: clamp_bpm_milli(TEMPO_TRACK_MAX_BPM_MILLI),
            curve: TempoCurve::Linear,
        }
    );
    assert_eq!(
        build_tempo_curve_op(Tick::ZERO, TempoCurve::Linear),
        TempoWriteOp::SetCurve {
            tick: Tick::ZERO,
            curve: TempoCurve::Linear
        }
    );

    assert_eq!(build_time_signature_upsert_op(0, 4, 4), None);
    assert_eq!(build_time_signature_upsert_op(2, 0, 4), None);
    assert_eq!(build_time_signature_upsert_op(2, 33, 4), None);
    assert_eq!(build_time_signature_upsert_op(2, 4, 3), None);
    assert_eq!(build_time_signature_remove_op(Tick::ZERO), None);
    assert_eq!(
        build_time_signature_remove_op(Tick::new(PPQ * 4)),
        Some(TimeSignatureWriteOp::RemovePoint {
            tick: Tick::new(PPQ * 4)
        })
    );
    for denom in TIME_SIGNATURE_ALLOWED_DENOMINATORS {
        let op = build_time_signature_upsert_op(3, 7, denom);
        assert!(op.is_some());
    }
    let ts_32 = TimeSignature::new(7, BeatUnit::ThirtySecond).expect("valid 7/32");
    assert_eq!(format_time_signature_badge(ts_32), "7/32");

    assert_eq!(stretch_mode_label(AudioStretchMode::Off), "关闭伸缩");
    assert_eq!(stretch_mode_label(AudioStretchMode::Wsola), "时域平滑");
    assert_eq!(
        stretch_mode_label(AudioStretchMode::TransientPhaseVocoder),
        "瞬态保护"
    );
    assert_eq!(tempo_curve_label(TempoCurve::Step), "阶跃");
    assert_eq!(tempo_curve_label(TempoCurve::Linear), "斜坡");

    let map = TempoMap::new(
        vec![
            TempoPoint {
                tick: Tick::ZERO,
                bpm_milli: clamp_bpm_milli(120_000),
                curve: TempoCurve::Linear,
            },
            TempoPoint {
                tick: Tick::new(PPQ * 4),
                bpm_milli: clamp_bpm_milli(148_000),
                curve: TempoCurve::Step,
            },
        ],
        vec![
            TimeSignaturePoint {
                tick: Tick::ZERO,
                time_signature: TimeSignature::new(4, BeatUnit::Quarter).expect("4/4"),
            },
            TimeSignaturePoint {
                tick: Tick::new(PPQ * 4),
                time_signature: TimeSignature::new(6, BeatUnit::Eighth).expect("6/8"),
            },
        ],
    )
    .expect("valid tempo map");

    let pt_x = tick_to_lane_x(PPQ * 4, 0, 0.05);
    let pt_y = bpm_to_y(148.0, 88.0);
    assert_eq!(
        hit_test_tempo_point(&map, Vec2::new(pt_x + 2.0, pt_y - 2.0), 0, 0.05, 88.0),
        Some(Tick::new(PPQ * 4))
    );
    assert_eq!(
        hit_test_tempo_point(&map, Vec2::new(500.0, 80.0), 0, 0.05, 88.0),
        None
    );
    assert_eq!(
        hit_test_time_signature_marker(&map, Vec2::new(pt_x + 6.0, 10.0), 0, 0.05),
        Some(Tick::new(PPQ * 4))
    );
    assert_eq!(
        hit_test_time_signature_marker(&map, Vec2::new(pt_x + 6.0, 40.0), 0, 0.05),
        None
    );

    let mut view_state = TempoTrackViewState {
        expanded: true,
        selected_tempo_tick: Some(PPQ * 4),
        selected_time_signature_tick: Some(PPQ * 4),
        drag_preview: Some(TempoPointDragPreview {
            tick: Tick::new(PPQ * 4),
            bpm_milli: clamp_bpm_milli(152_000),
            curve: TempoCurve::Step,
        }),
        ..TempoTrackViewState::default()
    };
    assert_eq!(
        effective_lane_height_px(1280.0, &view_state),
        TEMPO_TRACK_DEFAULT_HEIGHT_PX
    );
    assert_eq!(
        effective_lane_height_px(1024.0, &view_state),
        TEMPO_TRACK_NARROW_HEIGHT_PX
    );

    let cmds_dark =
        build_tempo_track_draw_commands(&map, &view_state, 0, 0.05, PPQ * 2, 800.0, 88.0, true);
    let cmds_light =
        build_tempo_track_draw_commands(&map, &view_state, 0, 0.05, PPQ * 2, 800.0, 88.0, false);
    assert!(
        cmds_dark
            .iter()
            .any(|c| matches!(c, Draw2dCommand::Polyline { .. }))
    );
    assert!(
        cmds_dark
            .iter()
            .any(|c| matches!(c, Draw2dCommand::Circle { .. }))
    );
    assert_eq!(cmds_dark.len(), cmds_light.len());

    view_state.selected_stretch_mode = AudioStretchMode::TransientPhaseVocoder;
    let project = build_demo_project().expect("demo project");
    let mut bridge = RecordingTempoBridge::new(project, Some(sample_export_summary(false)));
    let tempo_op = build_tempo_upsert_op(Tick::new(PPQ * 4), 132_000, TempoCurve::Linear);
    let ts_op = build_time_signature_upsert_op(2, 7, 8).expect("valid 7/8");
    let stretch_action = build_clip_stretch_action(
        TrackId::new(1),
        ClipId::new(10),
        AudioStretchMode::TransientPhaseVocoder,
        Some(StretchRatioMilli::new(1_250).expect("1.25x")),
    );

    dispatch_tempo_track_action(
        &mut bridge,
        TempoTrackAction::ApplyTempoOp(tempo_op.clone()),
        Actor::Human,
    )
    .expect("tempo op dispatched");
    dispatch_tempo_track_action(
        &mut bridge,
        TempoTrackAction::ApplyTimeSignatureOp(ts_op.clone()),
        Actor::Human,
    )
    .expect("ts op dispatched");
    dispatch_tempo_track_action(&mut bridge, stretch_action, Actor::Human)
        .expect("stretch action dispatched");

    assert_eq!(bridge.tempo_ops, vec![tempo_op]);
    assert_eq!(bridge.ts_ops, vec![ts_op]);
    assert_eq!(bridge.stretch_calls.len(), 1);
    assert_eq!(bridge.stretch_calls[0].0, TrackId::new(1));
    assert_eq!(bridge.stretch_calls[0].1, ClipId::new(10));
    assert_eq!(
        bridge.stretch_calls[0].2,
        AudioStretchMode::TransientPhaseVocoder
    );
    assert!(bridge.last_export_summary().is_some());
}

#[test]
fn status_bar_export_notice_reuses_compact_loudness_source_of_truth() {
    assert_eq!(
        format_status_bar_export_notice(&ExportState::Idle, None),
        "就绪：可播放、编曲或导出 WAV"
    );
    assert_eq!(
        format_status_bar_export_notice(
            &ExportState::Failed {
                message: "磁盘已满".to_string()
            },
            None
        ),
        "导出失败：磁盘已满"
    );

    let completed = ExportState::Completed {
        path: PathBuf::from("/tmp/demo_mix.wav"),
        bytes: 204_800,
    };
    assert_eq!(
        format_status_bar_export_notice(&completed, None),
        "已导出 demo_mix.wav（200 KB）"
    );

    let clean = sample_export_summary(false);
    let expected_loudness = clean.format_compact_loudness();
    let status_clean = format_status_bar_export_notice(&completed, Some(&clean));
    assert_eq!(
        status_clean,
        format!("已导出 demo_mix.wav（200 KB · {expected_loudness}）")
    );
    let toast_badge = format_export_acoustic_badge(204_800, &clean);
    assert!(toast_badge.contains(&expected_loudness));

    let clipped = sample_export_summary(true);
    let status_clipped = format_status_bar_export_notice(&completed, Some(&clipped));
    assert!(status_clipped.contains(&clipped.format_compact_loudness()));
    assert!(status_clipped.contains("存在削波"));

    let silent = ExportAcousticSummary {
        integrated_lufs: SILENCE_DBFS,
        lufs_gated: false,
        true_peak_dbtp: -96.0,
        ..clean
    };
    let status_silent = format_status_bar_export_notice(&completed, Some(&silent));
    assert!(status_silent.contains(&silent.format_compact_loudness()));
}

#[test]
fn workspace_shell_renders_expanded_tempo_track_and_export_loudness_in_dark_and_light() {
    let project = (*build_demo_project().expect("demo project")).clone();
    for (theme, width, height) in [
        (ThemeKind::Dark, 1280.0, 800.0),
        (ThemeKind::Light, 1280.0, 800.0),
        (ThemeKind::Dark, 1024.0, 720.0),
    ] {
        let mut workspace = WorkspaceViewState::default();
        workspace.tempo_track.expanded = true;
        workspace.tempo_track.selected_stretch_mode = AudioStretchMode::TransientPhaseVocoder;
        workspace.last_export_summary = Some(sample_export_summary(false));

        let app = E7ShellHarnessApp {
            project: project.clone(),
            workspace,
            theme,
            viewport_width: width,
            viewport_height: height,
            export_state: ExportState::Completed {
                path: PathBuf::from("/tmp/final.wav"),
                bytes: 512_000,
            },
        };
        let mut runtime = AppRuntime::new(app, Vec2::new(width, height));
        let _ = runtime.tick(0.016);
    }
}
#[test]
fn shortcuts_baseline_bindings_and_contextual_rules_remain_intact() {
    assert_eq!(
        ShortcutModifiers::from_platform(true, false, false, false),
        ShortcutModifiers::PRIMARY
    );
    assert_eq!(
        ShortcutModifiers::from_platform(false, true, false, false),
        ShortcutModifiers::PRIMARY
    );
    let ctx = ShortcutContext::default();
    assert_eq!(
        resolve_global_shortcut(ShortcutKey::KeyZ, ShortcutModifiers::PRIMARY, ctx),
        Some(ShortcutCommand::Undo)
    );
    assert_eq!(
        resolve_global_shortcut(ShortcutKey::KeyZ, ShortcutModifiers::PRIMARY_SHIFT, ctx),
        Some(ShortcutCommand::Redo)
    );
    assert_eq!(
        resolve_global_shortcut(ShortcutKey::KeyY, ShortcutModifiers::PRIMARY, ctx),
        Some(ShortcutCommand::Redo)
    );
    assert_eq!(
        resolve_global_shortcut(ShortcutKey::Plus, ShortcutModifiers::PRIMARY, ctx),
        Some(ShortcutCommand::ZoomInTimeline)
    );
    assert_eq!(
        resolve_global_shortcut(ShortcutKey::Minus, ShortcutModifiers::PRIMARY, ctx),
        Some(ShortcutCommand::ZoomOutTimeline)
    );
    assert_eq!(
        resolve_global_shortcut(ShortcutKey::Digit4, ShortcutModifiers::NONE, ctx),
        Some(ShortcutCommand::SelectDrawerTab(3))
    );
    assert_eq!(
        resolve_global_shortcut(ShortcutKey::Delete, ShortcutModifiers::NONE, ctx),
        None
    );
    let with_clip = ShortcutContext {
        has_selected_clip: true,
        ..ShortcutContext::default()
    };
    assert_eq!(
        resolve_global_shortcut(ShortcutKey::Delete, ShortcutModifiers::NONE, with_clip),
        Some(ShortcutCommand::DeleteSelection)
    );
    let recording = ShortcutContext {
        recording_active: true,
        ..ShortcutContext::default()
    };
    assert_eq!(
        resolve_global_shortcut(ShortcutKey::Escape, ShortcutModifiers::NONE, recording),
        Some(ShortcutCommand::StopTransport)
    );
}
