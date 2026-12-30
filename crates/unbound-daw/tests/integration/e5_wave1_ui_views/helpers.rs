use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_daw::app::DawAppState;
use unbound_daw::bridge::{
    EngineSnapshot, EngineStatus, ExportState, MeterLevels, SynthParamsSnapshot, TransportState,
};
use unbound_daw::views::{WorkspaceShellContext, WorkspaceViewState, build_workspace_shell};
use unbound_daw_core::acoustic::{
    AcousticGateProfile, AcousticGateVerdict, AcousticReport, BandEnergies, DetailedAcousticReport,
    GateVerdictStatus, SpectralBandProfile,
};
use unbound_daw_core::audio_clip::{WaveformPeakBucket, WaveformPeakLevel, WaveformPeaks};
use unbound_daw_core::audio_to_patch::{
    AudioToPatchCandidateView, AudioToPatchParamDelta, AudioToPatchPreviewMode,
    AudioToPatchProgress, AudioToPatchSessionId, AudioToPatchSessionSnapshot, AudioToPatchStage,
    ReferenceAudioMeta, ReferenceWavSampleFormat,
};
use unbound_daw_core::autosave::{AutosaveSlotEntry, RecoveryCandidate};
use unbound_daw_core::bus::{HistoryConfig, TransactionBus};
use unbound_daw_core::id::{PatchNodeId, ProjectRevision, TrackId};
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::{FiniteF64, ParamValue};
use unbound_daw_dsp::{DspNodeRegistry, build_demo_project};
use unbound_ui::theme::ThemeKind;

pub(super) fn new_demo_bus() -> TransactionBus {
    let project = (*build_demo_project().expect("demo project")).clone();
    let registry = DspNodeRegistry::new();
    TransactionBus::new(project, HistoryConfig::new(64).expect("history"), &registry).expect("bus")
}

pub(super) fn sample_detailed_report() -> DetailedAcousticReport {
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

pub(super) fn sample_peaks(sample_rate_hz: u32, frame_count: u64) -> WaveformPeaks {
    WaveformPeaks {
        source_sample_rate_hz: sample_rate_hz,
        source_frame_count: frame_count,
        channels: 2,
        levels: vec![
            WaveformPeakLevel {
                frames_per_bucket: 64,
                buckets: (0..256)
                    .map(|i| {
                        let amp = ((i as f32 * 0.17).sin().abs()).clamp(0.15, 0.95);
                        WaveformPeakBucket {
                            min_l: -amp,
                            max_l: amp,
                            min_r: -amp * 0.9,
                            max_r: amp * 0.9,
                        }
                    })
                    .collect(),
            },
            WaveformPeakLevel {
                frames_per_bucket: 512,
                buckets: (0..32)
                    .map(|i| {
                        let amp = ((i as f32 * 0.35).cos().abs()).clamp(0.2, 0.9);
                        WaveformPeakBucket {
                            min_l: -amp,
                            max_l: amp,
                            min_r: -amp * 0.9,
                            max_r: amp * 0.9,
                        }
                    })
                    .collect(),
            },
        ],
    }
}

pub(super) fn sample_audio_to_patch_snapshot(track_id: TrackId) -> AudioToPatchSessionSnapshot {
    let report = sample_detailed_report();
    let verdict = AcousticGateVerdict {
        status: GateVerdictStatus::Pass,
        profile: AcousticGateProfile::CleanMix,
        findings: Vec::new(),
    };
    let candidate = AudioToPatchCandidateView {
        candidate_index: 0,
        iteration: 16,
        distance: 0.11,
        baseline_distance: 0.62,
        improvement_ratio: 0.82,
        confidence: 0.91,
        gate_status: GateVerdictStatus::Pass,
        feasible: true,
        param_changes: vec![AudioToPatchParamDelta {
            node_id: PatchNodeId::new(1),
            param_key: "cutoff_hz".to_string(),
            before: ParamValue::Float(FiniteF64::new(1_200.0).expect("f64")),
            after: ParamValue::Float(FiniteF64::new(3_400.0).expect("f64")),
        }],
        reference_band_levels: vec![0.42, 0.68, 0.85, 0.72, 0.54, 0.40, 0.30, 0.22],
        candidate_band_levels: vec![0.40, 0.64, 0.82, 0.70, 0.52, 0.43, 0.28, 0.24],
        pitch_match_pct: Some(94.5),
        brightness_match_pct: Some(88.0),
        loudness_match_pct: Some(91.2),
        report,
        verdict,
    };
    AudioToPatchSessionSnapshot {
        session_id: AudioToPatchSessionId::new(1),
        track_id,
        base_revision: ProjectRevision::new(1),
        stage: AudioToPatchStage::ReadyForReview,
        preview_mode: AudioToPatchPreviewMode::CandidatePatch,
        preview_session_id: None,
        reference: Some(ReferenceAudioMeta {
            file_name: "lead_ref.wav".to_string(),
            source_path: None,
            original_sample_rate_hz: 48_000,
            analysis_sample_rate_hz: 48_000,
            original_channels: 2,
            sample_format: ReferenceWavSampleFormat::Float32,
            bits_per_sample: 32,
            file_size_bytes: 384_000,
            frame_count: 96_000,
            duration_secs: 2.0,
            peak_dbfs: -3.0,
            rms_dbfs: -13.0,
            resampled: false,
            downmixed_to_mono: false,
            truncated: false,
            detailed_report: report,
        }),
        progress: AudioToPatchProgress {
            completed_iterations: 16,
            max_iterations: 16,
            elapsed_render_secs: 1.5,
            max_total_render_secs: 8.0,
            current_distance: Some(0.11),
            best_distance: Some(0.11),
            best_confidence: Some(0.91),
        },
        best_candidate: Some(candidate.clone()),
        candidates: vec![candidate],
        diff_overlay: None,
        stop_reason: None,
        error_code: None,
        error_message: None,
        applied_revision: None,
        rolled_back_to_revision: None,
    }
}

pub(super) fn sample_recovery_candidate() -> RecoveryCandidate {
    RecoveryCandidate {
        slot_id: 3,
        sequence: 7,
        project_key: "demo".to_string(),
        project_name: "超长示例工程名_编曲终版_v2.udaw".to_string(),
        project_revision: ProjectRevision::new(12),
        saved_at_unix_ms: 1_735_300_200_000,
        slot_path: PathBuf::from("slot-003.udaw"),
        skipped_corrupt_slots: 0,
        slot: AutosaveSlotEntry {
            slot_id: 3,
            sequence: 7,
            project_revision: ProjectRevision::new(12),
            saved_at_unix_ms: 1_735_300_200_000,
            byte_len: 4096,
            fnv1a_64_checksum: 0x1234_5678,
            relative_file_name: "slot-003.udaw".to_string(),
        },
    }
}

pub(super) struct E5ShellHarnessApp {
    pub(super) project: Project,
    pub(super) workspace: WorkspaceViewState,
    pub(super) theme: ThemeKind,
    pub(super) viewport_width: f32,
    pub(super) viewport_height: f32,
}

pub(super) struct E5ShellHarnessState {
    app_state: DawAppState,
    project: Project,
    workspace: WorkspaceViewState,
}

impl Application for E5ShellHarnessApp {
    type State = E5ShellHarnessState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        let snapshot = EngineSnapshot {
            project_name: "测试工程".to_string(),
            project_revision: 1,
            transport: TransportState::Stopped,
            bpm_milli: 120_000,
            loop_enabled: true,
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
        E5ShellHarnessState {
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
            effective_scale: 1.0,
        };
        build_workspace_shell(&ctx, view);
    }
}
