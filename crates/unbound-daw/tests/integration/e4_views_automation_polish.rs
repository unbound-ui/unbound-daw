use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_daw::app::DawAppState;
use unbound_daw::bridge::{
    EngineSnapshot, EngineStatus, ExportState, MeterLevels, SynthParamsSnapshot, TransportState,
};
use unbound_daw::views::audio_to_patch::{
    audio_to_patch_preview_label, audio_to_patch_stage_label, build_sound_match_progress_commands,
    compute_match_score_pct, format_param_value_display, format_reference_summary,
    sound_match_param_label,
};
use unbound_daw::views::layout::{
    WorkspaceLayoutState, compute_toast_max_chars, elide_middle_preserving_extension,
    format_recovery_timestamp_label,
};
use unbound_daw::views::mixer::{
    MIXER_STRIP_BOTTOM_PADDING_PX, MIXER_STRIP_WIDTH_PX, compute_mixer_fader_canvas_height,
    format_compact_pan_label, format_compact_send_label,
};
use unbound_daw::views::timeline::{
    AutomationHit, TIMELINE_RULER_HEIGHT_PX, build_lane_curve_points,
    build_timeline_draw_commands_with_theme, hit_test_automation_point,
    hit_test_automation_segment,
};
use unbound_daw::views::viewmodel::{
    AutomationTargetPreset, MAX_FRAME_PRIMITIVES_BUDGET, PAD_CYAN_COLOR_INDEX, PAD_CYAN_DARK_RGBA,
    PAD_CYAN_DARK_TOP_RGBA, PAD_CYAN_LIGHT_RGBA, PAD_CYAN_LIGHT_TOP_RGBA, TimelineViewState,
    WorkspaceAction, automation_target_label, automation_value_to_y, compile_workspace_action,
    evaluate_automation_segment, format_automation_value, track_accent_bar_draw, track_color_draw,
    y_to_automation_value,
};
use unbound_daw::views::whitebox::{
    WHITEBOX_DRAWER_PADDING_BOTTOM_PX, WHITEBOX_MIN_BOTTOM_MARGIN_PX,
};
use unbound_daw::views::{WorkspaceShellContext, WorkspaceViewState, build_workspace_shell};
use unbound_daw_core::acoustic::{
    AcousticGateProfile, AcousticGateVerdict, AcousticReport, BandEnergies, DetailedAcousticReport,
    GateVerdictStatus, SpectralBandProfile,
};
use unbound_daw_core::audio_to_patch::{
    AudioToPatchCandidateView, AudioToPatchParamDelta, AudioToPatchPreviewMode,
    AudioToPatchProgress, AudioToPatchSessionId, AudioToPatchSessionSnapshot, AudioToPatchStage,
    ReferenceAudioMeta, ReferenceWavSampleFormat,
};
use unbound_daw_core::automation::{AutomationCurve, AutomationTarget};
use unbound_daw_core::autosave::{AutosaveSlotEntry, RecoveryAction, RecoveryCandidate};
use unbound_daw_core::bus::{Actor, HistoryConfig, TransactionBus};
use unbound_daw_core::id::{PatchNodeId, ProjectRevision, TrackId};
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::{FiniteF64, ParamValue};
use unbound_daw_core::timebase::PPQ;
use unbound_daw_dsp::{DspNodeRegistry, build_demo_project};
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

fn new_demo_bus() -> TransactionBus {
    let project = (*build_demo_project().expect("demo project")).clone();
    let registry = DspNodeRegistry::new();
    TransactionBus::new(project, HistoryConfig::new(64).expect("history"), &registry)
        .expect("init bus")
}

fn sample_detailed_report() -> DetailedAcousticReport {
    DetailedAcousticReport {
        core: AcousticReport {
            frame_count: 48_000,
            peak_abs: 0.5,
            peak_dbfs: -6.0,
            rms_abs: 0.18,
            rms_dbfs: -14.9,
            dc_offset_l: 0.0,
            dc_offset_r: 0.0,
            clip_sample_count: 0,
            nan_inf_count: 0,
            band_energies: BandEnergies {
                low_dbfs: -18.0,
                mid_dbfs: -15.0,
                high_dbfs: -21.0,
            },
            approx_lufs: -14.2,
            max_step_delta: 0.08,
        },
        sample_rate_hz: 48_000,
        integrated_lufs: -14.0,
        lufs_gated: false,
        true_peak_abs: 0.52,
        true_peak_dbtp: -5.6,
        clip_ratio: 0.0,
        spectral_bands: SpectralBandProfile::silence(),
        acoustic_features: None,
    }
}

fn sample_sound_match_snapshot(
    track_id: TrackId,
    stage: AudioToPatchStage,
) -> AudioToPatchSessionSnapshot {
    let report = sample_detailed_report();
    let verdict = AcousticGateVerdict {
        status: GateVerdictStatus::Pass,
        profile: AcousticGateProfile::CleanMix,
        findings: Vec::new(),
    };
    let candidate = AudioToPatchCandidateView {
        candidate_index: 0,
        iteration: 12,
        distance: 0.142,
        baseline_distance: 0.620,
        improvement_ratio: 0.77,
        confidence: 0.88,
        gate_status: GateVerdictStatus::Pass,
        feasible: true,
        param_changes: vec![AudioToPatchParamDelta {
            node_id: PatchNodeId::new(1),
            param_key: "cutoff_hz".to_string(),
            before: ParamValue::Float(FiniteF64::new(1_200.0).expect("f64")),
            after: ParamValue::Float(FiniteF64::new(3_400.0).expect("f64")),
        }],
        reference_band_levels: Vec::new(),
        candidate_band_levels: Vec::new(),
        pitch_match_pct: None,
        brightness_match_pct: None,
        loudness_match_pct: None,
        report,
        verdict,
    };
    AudioToPatchSessionSnapshot {
        session_id: AudioToPatchSessionId::new(1),
        track_id,
        base_revision: ProjectRevision::new(1),
        stage,
        preview_mode: AudioToPatchPreviewMode::CandidatePatch,
        preview_session_id: None,
        reference: Some(ReferenceAudioMeta {
            file_name: "warm-pad-ref.wav".to_string(),
            source_path: None,
            original_sample_rate_hz: 48_000,
            analysis_sample_rate_hz: 48_000,
            original_channels: 2,
            sample_format: ReferenceWavSampleFormat::Float32,
            bits_per_sample: 32,
            file_size_bytes: 384_000,
            frame_count: 48_000,
            duration_secs: 2.0,
            peak_dbfs: -3.2,
            rms_dbfs: -14.1,
            resampled: false,
            downmixed_to_mono: false,
            truncated: false,
            detailed_report: report,
        }),
        progress: AudioToPatchProgress {
            completed_iterations: 12,
            max_iterations: 16,
            elapsed_render_secs: 1.8,
            max_total_render_secs: 8.0,
            current_distance: Some(0.142),
            best_distance: Some(0.142),
            best_confidence: Some(0.88),
        },
        best_candidate: Some(candidate.clone()),
        candidates: vec![candidate],
        diff_overlay: None,
        stop_reason: None,
        error_code: None,
        error_message: None,
        applied_revision: if stage == AudioToPatchStage::Applied {
            Some(ProjectRevision::new(2))
        } else {
            None
        },
        rolled_back_to_revision: None,
    }
}

fn sample_recovery_candidate() -> RecoveryCandidate {
    RecoveryCandidate {
        slot_id: 3,
        sequence: 7,
        project_key: "demo".to_string(),
        project_name: "午夜合成器草稿".to_string(),
        project_revision: ProjectRevision::new(9),
        saved_at_unix_ms: 1_735_300_200_000,
        slot_path: PathBuf::from("slot-003.udaw"),
        skipped_corrupt_slots: 0,
        slot: AutosaveSlotEntry {
            slot_id: 3,
            sequence: 7,
            project_revision: ProjectRevision::new(9),
            saved_at_unix_ms: 1_735_300_200_000,
            byte_len: 4096,
            fnv1a_64_checksum: 0x1234_5678,
            relative_file_name: "slot-003.udaw".to_string(),
        },
    }
}

#[test]
fn judge_j1_j2_j3_j4_layout_and_color_invariants() {
    let default_export = "导出完成：unbound-daw-mixdown.wav";
    let win_budget = compute_toast_max_chars(460.0);
    assert!(win_budget >= default_export.chars().count());
    assert_eq!(
        elide_middle_preserving_extension(default_export, win_budget),
        default_export
    );

    let long_mid = "导出完成：extremely-long-orchestral-arrangement-session-final-take.mid";
    let elided_mid = elide_middle_preserving_extension(long_mid, 28);
    assert!(elided_mid.ends_with(".mid"));
    assert!(elided_mid.chars().count() <= 28);

    const { assert!(MIXER_STRIP_WIDTH_PX >= 138.0) };
    const { assert!(MIXER_STRIP_BOTTOM_PADDING_PX >= 8.0) };
    assert_eq!(format_compact_pan_label(0.0), "像 C");
    assert_eq!(format_compact_pan_label(-0.2), "像 L20");
    assert_eq!(format_compact_pan_label(0.35), "像 R35");
    assert_eq!(format_compact_send_label(Some(-10.0), true), "送 -10");
    assert_eq!(format_compact_send_label(Some(-10.0), false), "送 关");
    assert_eq!(format_compact_send_label(None, false), "送 -∞");
    assert_eq!(compute_mixer_fader_canvas_height(0), 88.0);
    assert_eq!(compute_mixer_fader_canvas_height(1), 72.0);
    assert_eq!(compute_mixer_fader_canvas_height(2), 72.0);
    assert_eq!(compute_mixer_fader_canvas_height(3), 60.0);
    assert_eq!(compute_mixer_fader_canvas_height(4), 60.0);

    const { assert!(WHITEBOX_DRAWER_PADDING_BOTTOM_PX >= 16.0) };
    const { assert!(WHITEBOX_DRAWER_PADDING_BOTTOM_PX >= WHITEBOX_MIN_BOTTOM_MARGIN_PX) };

    assert_eq!(
        track_color_draw(PAD_CYAN_COLOR_INDEX, true),
        Draw2dColor::Rgba(PAD_CYAN_DARK_RGBA)
    );
    assert_eq!(
        track_accent_bar_draw(PAD_CYAN_COLOR_INDEX, true),
        Draw2dColor::Rgba(PAD_CYAN_DARK_TOP_RGBA)
    );
    assert_eq!(
        track_color_draw(PAD_CYAN_COLOR_INDEX, false),
        Draw2dColor::Rgba(PAD_CYAN_LIGHT_RGBA)
    );
    assert_eq!(
        track_accent_bar_draw(PAD_CYAN_COLOR_INDEX, false),
        Draw2dColor::Rgba(PAD_CYAN_LIGHT_TOP_RGBA)
    );
}

#[test]
fn automation_curve_coordinates_rendering_hit_test_and_transactions() {
    let mut bus = new_demo_bus();
    let track_id = *bus.snapshot().tracks.keys().next().expect("track");
    let target = AutomationTarget::TrackGainDb { track_id };

    assert_eq!(automation_target_label(&target), "音量");
    assert_eq!(AutomationTargetPreset::TrackGainDb.label(), "音量");
    assert!(format_automation_value(&target, -3.2).contains("dB"));

    let lane_top = TIMELINE_RULER_HEIGHT_PX;
    let lane_h = 52.0;
    for val in [-60.0, -24.0, -6.0, 0.0, 6.0] {
        let y = automation_value_to_y(val, &target, lane_top, lane_h);
        let back = y_to_automation_value(y, &target, lane_top, lane_h);
        assert!((back - val).abs() < 0.15);
    }

    let linear_mid = evaluate_automation_segment(0, -12.0, 960, 0.0, AutomationCurve::Linear, 480);
    assert!((linear_mid - (-6.0)).abs() < 1e-6);
    let step_mid = evaluate_automation_segment(0, -12.0, 960, 0.0, AutomationCurve::Step, 480);
    assert!((step_mid - (-12.0)).abs() < 1e-6);
    let exp_mid = evaluate_automation_segment(
        0,
        0.0,
        960,
        1.0,
        AutomationCurve::Exponential {
            tension: FiniteF64::new(0.5).expect("tension"),
        },
        480,
    );
    assert!(exp_mid > 0.0 && exp_mid < 0.5);

    let create_lane_tx = compile_workspace_action(
        &bus.snapshot(),
        &WorkspaceAction::EnsureTrackAutomationLane {
            track_id,
            target: target.clone(),
        },
        Actor::Human,
    )
    .expect("compile lane")
    .expect("tx");
    bus.dispatch(create_lane_tx, &DspNodeRegistry::new())
        .expect("commit lane");
    let lane_id = *bus.snapshot().automation_lanes.keys().next().expect("lane");

    for (tick, val, curve) in [
        (0_u64, -18.0_f64, AutomationCurve::Linear),
        (
            2 * PPQ,
            -3.0,
            AutomationCurve::Exponential {
                tension: FiniteF64::new(0.4).expect("t"),
            },
        ),
        (4 * PPQ, -12.0, AutomationCurve::Step),
    ] {
        let tx = compile_workspace_action(
            &bus.snapshot(),
            &WorkspaceAction::UpsertAutomationPoint {
                lane_id,
                point_id: None,
                tick,
                value: val,
                curve,
            },
            Actor::Human,
        )
        .expect("compile pt")
        .expect("tx");
        bus.dispatch(tx, &DspNodeRegistry::new())
            .expect("commit pt");
    }

    let snap = bus.snapshot();
    let lane = snap.automation_lanes.get(&lane_id).expect("lane");
    assert_eq!(lane.points.len(), 3);

    let mut tl = TimelineViewState {
        selected_track_id: Some(track_id),
        ..TimelineViewState::default()
    };
    tl.automation.visible = true;
    tl.automation.selected_lane_id = Some(lane_id);

    let curve_pts = build_lane_curve_points(lane, &tl, lane_top, lane_h, 0, 4 * PPQ, 640.0);
    assert!(curve_pts.len() >= 10);

    let cmds =
        build_timeline_draw_commands_with_theme(&bus.snapshot(), &tl, 0, 640.0, 240.0, None, true);
    assert!(cmds.len() <= MAX_FRAME_PRIMITIVES_BUDGET);
    assert!(
        cmds.iter()
            .any(|c| matches!(c, Draw2dCommand::Polyline { .. }))
    );
    assert!(
        cmds.iter()
            .any(|c| matches!(c, Draw2dCommand::Circle { .. }))
    );

    let first_pt = lane.points.values().next().expect("pt");
    let px = tl.tick_to_x(first_pt.tick.get());
    let py = automation_value_to_y(first_pt.value.get(), &lane.target, lane_top, lane_h);
    let hit_pt = hit_test_automation_point(&bus.snapshot(), &tl, px, py);
    assert_eq!(hit_pt, Some((lane_id, first_pt.id)));

    let mid_x = tl.tick_to_x(PPQ);
    let mid_y = automation_value_to_y(-10.5, &lane.target, lane_top, lane_h);
    let seg_hit = hit_test_automation_segment(&bus.snapshot(), &tl, mid_x, mid_y);
    assert!(matches!(seg_hit, Some(AutomationHit::Segment { .. })));

    tl.automation.begin_point_drag(lane_id, first_pt);
    tl.automation.update_point_drag(PPQ, -6.0, &lane.target);
    let drag_action = tl.automation.commit_point_drag().expect("commit drag");
    let drag_tx = compile_workspace_action(&bus.snapshot(), &drag_action, Actor::Human)
        .expect("compile drag")
        .expect("tx");
    bus.dispatch(drag_tx, &DspNodeRegistry::new())
        .expect("commit drag tx");
    let snap_after = bus.snapshot();
    let updated_pt = snap_after
        .automation_lanes
        .get(&lane_id)
        .expect("lane")
        .points
        .get(&first_pt.id)
        .expect("pt");
    assert_eq!(updated_pt.tick.get(), PPQ);
    assert!((updated_pt.value.get() - (-6.0)).abs() < 1e-6);

    let rm_tx = compile_workspace_action(
        &bus.snapshot(),
        &WorkspaceAction::RemoveAutomationPoint {
            lane_id,
            point_id: first_pt.id,
        },
        Actor::Human,
    )
    .expect("compile rm")
    .expect("tx");
    bus.dispatch(rm_tx, &DspNodeRegistry::new())
        .expect("commit rm");
    assert_eq!(
        bus.snapshot()
            .automation_lanes
            .get(&lane_id)
            .expect("lane")
            .points
            .len(),
        2
    );
}

struct E4ViewsHarnessApp {
    project: Project,
    workspace: WorkspaceViewState,
}

struct E4ViewsHarnessState {
    app_state: DawAppState,
    project: Project,
    workspace: WorkspaceViewState,
}

impl Application for E4ViewsHarnessApp {
    type State = E4ViewsHarnessState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        let snapshot = EngineSnapshot {
            project_name: "测试工程".to_string(),
            project_revision: 1,
            transport: TransportState::Stopped,
            loop_enabled: true,
            bpm_milli: 120_000,
            playhead_tick: 480,
            bar: 1,
            beat: 1,
            tick_in_beat: 480,
            sample_rate_hz: 48_000,
            meters: MeterLevels {
                left_peak: 0.4,
                right_peak: 0.35,
                left_rms: 0.25,
                right_rms: 0.22,
            },
            can_undo: true,
            can_redo: false,
            undo_depth: 1,
            redo_depth: 0,
            status: EngineStatus::Ready,
            active_track_index: 0,
            tracks: Vec::new(),
            synth_params: SynthParamsSnapshot::default(),
            export_state: ExportState::Idle,
            last_actor: None,
        };
        E4ViewsHarnessState {
            app_state: DawAppState {
                snapshot,
                theme: ThemeKind::Dark,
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
            viewport_width: 1280.0,
            viewport_height: 800.0,
        };
        build_workspace_shell(&ctx, view);
    }
}

#[test]
fn sound_match_panel_and_autosave_recovery_banner_render_cleanly() {
    let bus = new_demo_bus();
    let project = (*bus.snapshot()).clone();
    let track_id = *project.tracks.keys().next().expect("track");

    for stage in [
        AudioToPatchStage::Idle,
        AudioToPatchStage::AnalyzingReference,
        AudioToPatchStage::Optimizing,
        AudioToPatchStage::ReadyForReview,
        AudioToPatchStage::PreviewingCandidate,
        AudioToPatchStage::Applied,
        AudioToPatchStage::RolledBack,
        AudioToPatchStage::Failed,
    ] {
        assert!(!audio_to_patch_stage_label(stage).is_empty());
        let snap = sample_sound_match_snapshot(track_id, stage);
        let bar_cmds = build_sound_match_progress_commands(Some(&snap), 240.0, 14.0);
        assert!(!bar_cmds.is_empty());
    }

    assert_eq!(
        audio_to_patch_preview_label(AudioToPatchPreviewMode::OriginalPatch),
        "原音色 A"
    );
    assert_eq!(
        audio_to_patch_preview_label(AudioToPatchPreviewMode::CandidatePatch),
        "候选音色 B"
    );
    assert_eq!(sound_match_param_label("cutoff_hz"), "截止频率");
    assert_eq!(format_param_value_display(&ParamValue::Bool(true)), "开");

    let snap = sample_sound_match_snapshot(track_id, AudioToPatchStage::ReadyForReview);
    assert!(
        format_reference_summary(snap.reference.as_ref().expect("ref"))
            .contains("warm-pad-ref.wav")
    );
    let score = compute_match_score_pct(snap.best_candidate.as_ref().expect("cand"));
    assert!((score - 88.0).abs() < 0.1);

    let candidate = sample_recovery_candidate();
    assert_eq!(
        format_recovery_timestamp_label(candidate.saved_at_unix_ms).len(),
        5
    );

    let mut layout = WorkspaceLayoutState::default();
    layout.select_sound_match_tab();
    assert!(layout.sound_match_drawer_active);
    assert!(layout.bottom_drawer_open);

    let mut workspace = WorkspaceViewState {
        layout,
        audio_to_patch: Some(snap.clone()),
        recovery_candidate: Some(candidate.clone()),
        ..WorkspaceViewState::default()
    };
    workspace.timeline.selected_track_id = Some(track_id);
    workspace.timeline.automation.visible = true;

    let mut runtime = AppRuntime::new(
        E4ViewsHarnessApp {
            project: project.clone(),
            workspace,
        },
        Vec2::new(1280.0, 800.0),
    );
    runtime.set_theme(ThemeKind::Dark);
    let dark_report = runtime.frame(0.0);
    assert!(dark_report.primitives > 0);
    runtime.set_theme(ThemeKind::Light);
    let light_report = runtime.frame(1.0 / 60.0);
    assert!(light_report.primitives > 0);

    assert!(
        compile_workspace_action(
            &project,
            &WorkspaceAction::TriggerRecoveryAction(RecoveryAction::Recover),
            Actor::Human
        )
        .expect("recovery action")
        .is_none()
    );
}

fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_rs_files(&path, out);
        } else if path.extension().and_then(|s| s.to_str()) == Some("rs") {
            out.push(path);
        }
    }
}

fn extract_quoted_literals(source: &str) -> Vec<String> {
    let mut result = Vec::new();
    let bytes = source.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            i += 1;
            let start = i;
            let mut escaped = false;
            while i < bytes.len() {
                if escaped {
                    escaped = false;
                } else if bytes[i] == b'\\' {
                    escaped = true;
                } else if bytes[i] == b'"' {
                    result.push(source[start..i].to_string());
                    i += 1;
                    break;
                }
                i += 1;
            }
        } else {
            i += 1;
        }
    }
    result
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir
        .parent()
        .and_then(Path::parent)
        .expect("repo root");
    let gate_toml =
        fs::read_to_string(repo_root.join(".pengj-templates/gate.toml")).expect("gate.toml");

    let forbidden_line = gate_toml
        .lines()
        .find(|line| line.trim_start().starts_with("ui_copy.extra_forbidden"))
        .expect("extra_forbidden line");
    let forbidden_terms = extract_quoted_literals(forbidden_line);
    assert!(!forbidden_terms.is_empty());

    let mut rs_files = Vec::new();
    collect_rs_files(&manifest_dir.join("src/views"), &mut rs_files);
    assert!(!rs_files.is_empty());

    let mut violations = BTreeMap::new();
    for file in rs_files {
        let content = fs::read_to_string(&file).expect("read rs");
        for literal in extract_quoted_literals(&content) {
            if literal.starts_with("daw_") {
                continue;
            }
            for term in &forbidden_terms {
                if literal.contains(term.as_str()) {
                    violations
                        .entry(file.display().to_string())
                        .or_insert_with(Vec::new)
                        .push(format!("{term} in \"{literal}\""));
                }
            }
        }
    }
    assert!(
        violations.is_empty(),
        "ui_copy forbidden terms detected: {violations:?}"
    );
}
