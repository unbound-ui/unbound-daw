use std::path::PathBuf;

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
use unbound_daw::views::layout::{WorkspaceLayoutState, format_recovery_timestamp_label};
use unbound_daw::views::viewmodel::{WorkspaceAction, compile_workspace_action};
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
use unbound_daw_core::autosave::{AutosaveSlotEntry, RecoveryAction, RecoveryCandidate};
use unbound_daw_core::bus::Actor;
use unbound_daw_core::id::{PatchNodeId, ProjectRevision, TrackId};
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::{FiniteF64, ParamValue};
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;

use super::new_demo_bus;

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
            effective_scale: 1.0,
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
