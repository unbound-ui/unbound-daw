use std::collections::BTreeMap;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_daw::app::DawAppState;
use unbound_daw::bridge::{
    EngineSnapshot, EngineStatus, ExportState, MeterLevels, SynthParamsSnapshot, TransportState,
};
use unbound_daw::views::audio_to_patch::{
    SOUND_MATCH_SPECTRUM_HEIGHT_PX, build_sound_match_spectrum_commands,
    resolve_candidate_sub_scores, resolve_spectrum_band_pairs,
};
use unbound_daw::views::file_dialog::{
    FileDialogKind, FileDialogOutcome, FileDialogPort, FileDialogRequest, HeadlessFileDialogStub,
};
use unbound_daw::views::layout::{
    HiDpiLayoutMetrics, RECOVERY_BANNER_BUTTON_GAP_PX, RECOVERY_BANNER_NARROW_WIDTH_PX,
    RecoveryBannerLayoutMode, compute_recovery_banner_layout,
};
use unbound_daw::views::shortcuts::{
    DEFAULT_DAW_SHORTCUTS, ShortcutCommand, ShortcutContext, ShortcutKey, ShortcutModifiers,
    resolve_global_shortcut,
};
use unbound_daw::views::timeline::{
    AutomationHit, TIMELINE_RULER_HEIGHT_PX, automation_curve_draw_color,
    build_timeline_draw_commands_full, clamp_capsule_rect, evaluate_fade_envelope,
    hit_test_automation_tension_handle, hit_test_timeline_audio_clip, select_waveform_peak_level,
};
use unbound_daw::views::transport::{format_midi_port_label, format_midi_record_mode_label};
use unbound_daw::views::viewmodel::{
    TimelineViewState, TransientAutomationTensionDrag, WorkspaceAction, compile_workspace_action,
    format_tension_label,
};
use unbound_daw::views::{WorkspaceShellContext, WorkspaceViewState, build_workspace_shell};
use unbound_daw_core::acoustic::{
    AcousticGateProfile, AcousticGateVerdict, AcousticReport, BandEnergies, DetailedAcousticReport,
    GateVerdictStatus, SpectralBandProfile,
};
use unbound_daw_core::audio_clip::{
    AudioAssetRef, AudioClip, AudioFadeCurve, WaveformPeakBucket, WaveformPeakLevel, WaveformPeaks,
};
use unbound_daw_core::audio_to_patch::{
    AudioToPatchCandidateView, AudioToPatchParamDelta, AudioToPatchPreviewMode,
    AudioToPatchProgress, AudioToPatchSessionId, AudioToPatchSessionSnapshot, AudioToPatchStage,
    ReferenceAudioMeta, ReferenceWavSampleFormat,
};
use unbound_daw_core::automation::{AutomationCurve, AutomationTarget};
use unbound_daw_core::automix::{
    AutoMixAdjustmentScope, AutoMixCandidateView, AutoMixProgress, AutoMixSessionSnapshot,
    AutoMixStage, AutoMixTarget, AutoMixTrackAdjustment,
};
use unbound_daw_core::autosave::{AutosaveSlotEntry, RecoveryCandidate};
use unbound_daw_core::bus::{Actor, HistoryConfig, TransactionBus};
use unbound_daw_core::id::{
    AudioAssetId, AudioClipId, AutoMixSessionId, PatchNodeId, ProjectRevision, TrackId,
};
use unbound_daw_core::midi_record::{
    CountInBars, MidiInputDeviceSelection, MidiPortDescriptor, MidiQuantizeGrid, MidiRecordMode,
    MidiRecordSessionState, MidiRecordingSnapshot, RecordedMidiNote,
};
use unbound_daw_core::model::{GainDb, MidiPitch, MidiVelocity, Project};
use unbound_daw_core::patch::{FiniteF64, NonEmptyString, ParamValue};
use unbound_daw_core::timebase::{PPQ, Tick, TickDuration};
use unbound_daw_dsp::{DspNodeRegistry, build_demo_project};
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;
use unbound_ui::widgets::Draw2dCommand;

fn new_demo_bus() -> TransactionBus {
    let project = (*build_demo_project().expect("demo project")).clone();
    let registry = DspNodeRegistry::new();
    TransactionBus::new(project, HistoryConfig::new(64).expect("history"), &registry).expect("bus")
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

fn sample_peaks(sample_rate_hz: u32, frame_count: u64) -> WaveformPeaks {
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
                            min_r: -amp,
                            max_r: amp,
                        }
                    })
                    .collect(),
            },
        ],
    }
}

fn sample_audio_to_patch_snapshot(track_id: TrackId) -> AudioToPatchSessionSnapshot {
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

fn sample_recovery_candidate() -> RecoveryCandidate {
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

struct E5ShellHarnessApp {
    project: Project,
    workspace: WorkspaceViewState,
    theme: ThemeKind,
    viewport_width: f32,
    viewport_height: f32,
}

struct E5ShellHarnessState {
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
        };
        build_workspace_shell(&ctx, view);
    }
}

#[test]
fn waveform_pyramid_fade_envelope_and_audio_clip_hit_test() {
    let peaks = sample_peaks(48_000, 96_000);
    let coarse = select_waveform_peak_level(&peaks, 800.0).expect("coarse level");
    let fine = select_waveform_peak_level(&peaks, 40.0).expect("fine level");
    assert_eq!(coarse.frames_per_bucket, 512);
    assert_eq!(fine.frames_per_bucket, 64);

    assert!((evaluate_fade_envelope(AudioFadeCurve::Linear, 0.5) - 0.5).abs() < 1e-6);
    assert!(evaluate_fade_envelope(AudioFadeCurve::EqualPower, 0.5) > 0.70);
    assert!(evaluate_fade_envelope(AudioFadeCurve::Exponential, 0.5) < 0.30);

    let mut project = (*build_demo_project().expect("demo")).clone();
    let track_id = *project.tracks.keys().next().expect("track");
    let asset_id = AudioAssetId::new(1);
    let clip_id = AudioClipId::new(1);
    let clip = AudioClip {
        id: clip_id,
        asset_id,
        name: NonEmptyString::new("人声干声").expect("name"),
        start: Tick::new(0),
        duration: TickDuration::new(PPQ * 8).expect("dur"),
        source_offset_frames: 0,
        gain_db: GainDb::new(0.0).expect("gain"),
        fade_in_ticks: PPQ,
        fade_out_ticks: PPQ,
        fade_curve: AudioFadeCurve::EqualPower,
        muted: false,
        stretch_mode: Default::default(),
        stretch_ratio_milli: Default::default(),
        source_bpm_milli: None,
        extra_fields: BTreeMap::new(),
    };
    project
        .tracks
        .get_mut(&track_id)
        .expect("track")
        .audio_clips
        .insert(clip_id, clip);

    let mut cache = BTreeMap::new();
    cache.insert(asset_id, peaks);
    let view_state = TimelineViewState::default();

    let cmds = build_timeline_draw_commands_full(
        &project,
        &view_state,
        0,
        960.0,
        420.0,
        None,
        Some(&cache),
        None,
        None,
        true,
    );
    let line_count = cmds
        .iter()
        .filter(|c| matches!(c, Draw2dCommand::Line { .. }))
        .count();
    assert!(line_count > 20);

    let hit_mid = hit_test_timeline_audio_clip(
        &project,
        &view_state,
        120.0,
        TIMELINE_RULER_HEIGHT_PX + 24.0,
    );
    assert!(hit_mid.is_some());
    let (hit_track, hit_clip, _) = hit_mid.expect("audio clip hit");
    assert_eq!(hit_track, track_id);
    assert_eq!(hit_clip, clip_id);
}

#[test]
fn midi_recording_and_automix_ghost_overlays_render_and_compile() {
    let mut bus = new_demo_bus();
    let registry = DspNodeRegistry::new();
    let track_id = *bus.snapshot().tracks.keys().next().expect("track");

    let arm_tx = compile_workspace_action(
        &bus.snapshot(),
        &WorkspaceAction::ToggleTrackRecordArm { track_id },
        Actor::Human,
    )
    .expect("compile arm")
    .expect("arm tx");
    bus.dispatch(arm_tx, &registry).expect("commit arm");
    assert!(bus.snapshot().tracks[&track_id].record_arm.armed);

    let asset_id = AudioAssetId::new(10);
    let reg_tx = compile_workspace_action(
        &bus.snapshot(),
        &WorkspaceAction::RegisterAudioAsset {
            asset: AudioAssetRef {
                id: asset_id,
                name: NonEmptyString::new("吉他录音").expect("name"),
                relative_path: "audio/guitar.wav".to_string(),
                sample_rate_hz: 48_000,
                channels: 2,
                frame_count: 96_000,
                content_fnv1a_64: 0xDEAD_BEEF,
                extra_fields: BTreeMap::new(),
            },
        },
        Actor::Human,
    )
    .expect("compile reg")
    .expect("reg tx");
    bus.dispatch(reg_tx, &registry).expect("commit asset");

    let add_clip_tx = compile_workspace_action(
        &bus.snapshot(),
        &WorkspaceAction::AddAudioClip {
            track_id,
            asset_id,
            name: "吉他录音".to_string(),
            start_tick: 0,
            duration_ticks: PPQ * 4,
            source_offset_frames: 0,
            gain_db: -1.5,
            fade_in_ticks: 240,
            fade_out_ticks: 240,
            fade_curve: AudioFadeCurve::Linear,
        },
        Actor::Human,
    )
    .expect("compile add clip")
    .expect("add clip tx");
    bus.dispatch(add_clip_tx, &registry)
        .expect("commit audio clip");
    assert_eq!(bus.snapshot().tracks[&track_id].audio_clips.len(), 1);

    let commit_midi_tx = compile_workspace_action(
        &bus.snapshot(),
        &WorkspaceAction::CommitRecordedMidiTake {
            track_id,
            start_tick: 0,
            end_tick: PPQ * 4,
            mode: MidiRecordMode::Overdub,
            quantize: MidiQuantizeGrid::Sixteenth,
            notes: vec![RecordedMidiNote {
                pitch: MidiPitch::new(60).expect("pitch"),
                velocity: MidiVelocity::new(100).expect("vel"),
                abs_start_tick: Tick::new(0),
                duration: TickDuration::new(480).expect("dur"),
            }],
            clip_name: "实录片段".to_string(),
        },
        Actor::Human,
    )
    .expect("compile midi")
    .expect("commit midi tx");
    bus.dispatch(commit_midi_tx, &registry)
        .expect("commit midi take");

    let midi_rec = MidiRecordingSnapshot {
        selected_device: MidiInputDeviceSelection::default(),
        active_port: Some(MidiPortDescriptor {
            port_id: NonEmptyString::new("usb-01").expect("id"),
            name: NonEmptyString::new("主控键盘 61").expect("name"),
            is_virtual: false,
            connected: true,
        }),
        available_ports: Vec::new(),
        state: MidiRecordSessionState::Recording {
            start_tick: Tick::new(0),
            active_note_count: 2,
            recorded_note_count: 8,
        },
        mode: MidiRecordMode::Overdub,
        quantize: MidiQuantizeGrid::Sixteenth,
        count_in_bars: CountInBars::new(1).expect("bars"),
        count_in_remaining_beats: 0,
        count_in_total_beats: 4,
        input_pulse_counter: 5,
        active_note_count: 2,
        recorded_note_count: 8,
    };
    assert_eq!(format_midi_record_mode_label(midi_rec.mode), "过录");
    assert_eq!(format_midi_port_label(&midi_rec), "主控键盘 61");

    let report = sample_detailed_report();
    let verdict = AcousticGateVerdict {
        status: GateVerdictStatus::Pass,
        profile: AcousticGateProfile::CleanMix,
        findings: Vec::new(),
    };
    let automix = AutoMixSessionSnapshot {
        session_id: AutoMixSessionId::new(1),
        base_revision: ProjectRevision::new(1),
        stage: AutoMixStage::ReadyForReview,
        target: AutoMixTarget::default(),
        active_slot: None,
        preview_session_id: None,
        progress: AutoMixProgress::default(),
        baseline_report: None,
        baseline_masking_findings: Vec::new(),
        track_stems: Vec::new(),
        best_candidate: Some(AutoMixCandidateView {
            candidate_index: 0,
            iteration: 8,
            loss: 0.12,
            baseline_loss: 0.45,
            improvement_ratio: 0.73,
            confidence: 0.92,
            total_masking_score: 0.08,
            baseline_masking_score: 0.31,
            gate_status: GateVerdictStatus::Pass,
            feasible: true,
            adjustments: vec![AutoMixTrackAdjustment {
                scope: AutoMixAdjustmentScope::TrackGain,
                track_id: Some(track_id),
                bus_id: None,
                send_id: None,
                node_id: None,
                param_key: "gain_db".to_string(),
                before: ParamValue::Float(FiniteF64::new(0.0).expect("f64")),
                after: ParamValue::Float(FiniteF64::new(-2.4).expect("f64")),
                reason_code: "masking_relief".to_string(),
            }],
            masking_findings: Vec::new(),
            report,
            verdict,
        }),
        candidates: Vec::new(),
        diff_overlay: None,
        stop_reason: None,
        error_code: None,
        error_message: None,
        applied_revision: None,
        rolled_back_to_revision: None,
    };

    let cmds = build_timeline_draw_commands_full(
        &bus.snapshot(),
        &TimelineViewState::default(),
        PPQ * 4,
        960.0,
        420.0,
        None,
        None,
        Some(&midi_rec),
        Some(&automix),
        true,
    );
    assert!(cmds.len() > 25);
}

#[test]
fn shortcuts_and_file_dialog_stub_work_deterministically() {
    assert!(!DEFAULT_DAW_SHORTCUTS.is_empty());
    let ctx = ShortcutContext::default();
    assert_eq!(
        resolve_global_shortcut(ShortcutKey::Space, ShortcutModifiers::NONE, ctx),
        Some(ShortcutCommand::TogglePlayStop)
    );
    assert_eq!(
        resolve_global_shortcut(ShortcutKey::KeyR, ShortcutModifiers::NONE, ctx),
        Some(ShortcutCommand::ToggleRecord)
    );
    assert_eq!(
        resolve_global_shortcut(ShortcutKey::KeyZ, ShortcutModifiers::PRIMARY, ctx),
        Some(ShortcutCommand::Undo)
    );
    assert_eq!(
        resolve_global_shortcut(ShortcutKey::KeyZ, ShortcutModifiers::PRIMARY_SHIFT, ctx),
        Some(ShortcutCommand::Redo)
    );
    let text_ctx = ShortcutContext {
        text_input_focused: true,
        ..ShortcutContext::default()
    };
    assert_eq!(
        resolve_global_shortcut(ShortcutKey::Space, ShortcutModifiers::NONE, text_ctx),
        None
    );

    let mut stub = HeadlessFileDialogStub::new();
    stub.push_selected("/tmp/sample.wav");
    stub.push_selected("/tmp/mixdown.wav");

    let open = stub.pick_file(&FileDialogRequest::for_kind(FileDialogKind::ImportAudio));
    assert_eq!(
        open,
        FileDialogOutcome::Selected(PathBuf::from("/tmp/sample.wav"))
    );
    let save = stub.pick_file(
        &FileDialogRequest::for_kind(FileDialogKind::ExportWav).with_default_file_name("mix.wav"),
    );
    assert_eq!(
        save,
        FileDialogOutcome::Selected(PathBuf::from("/tmp/mixdown.wav"))
    );
    assert_eq!(stub.history().len(), 2);
}

#[test]
fn j5_automation_capsule_tension_handles_light_and_hidpi_metrics() {
    let m100 = HiDpiLayoutMetrics::for_scale(1.0);
    let m125 = HiDpiLayoutMetrics::for_scale(1.25);
    let m150 = HiDpiLayoutMetrics::for_scale(1.5);
    assert!(m150.effective_progress_width(900.0) <= m100.effective_progress_width(900.0));
    assert!(m150.effective_progress_width(900.0) >= 140.0);
    assert!(m125.recovery_button_gap_px >= RECOVERY_BANNER_BUTTON_GAP_PX);

    let dark_c = automation_curve_draw_color(true, true);
    let light_c = automation_curve_draw_color(true, false);
    assert_ne!(dark_c, light_c);

    let clamped = clamp_capsule_rect(
        Vec2::new(2.0, 4.0),
        Vec2::new(90.0, 22.0),
        400.0,
        200.0,
        TIMELINE_RULER_HEIGHT_PX,
    );
    assert!(clamped.origin.x >= 4.0);
    assert!(clamped.origin.y >= TIMELINE_RULER_HEIGHT_PX + 2.0);
    assert!(clamped.origin.x + clamped.width() <= 396.0);
    assert!(clamped.origin.y + clamped.height() <= 196.0);

    assert_eq!(format_tension_label(0.01), "张力 0.00");
    assert!(format_tension_label(0.45).contains("+0.45"));

    let mut bus = new_demo_bus();
    let registry = DspNodeRegistry::new();
    let track_id = *bus.snapshot().tracks.keys().next().expect("track");
    let target = AutomationTarget::TrackGainDb { track_id };

    let create_lane = compile_workspace_action(
        &bus.snapshot(),
        &WorkspaceAction::EnsureTrackAutomationLane {
            track_id,
            target: target.clone(),
        },
        Actor::Human,
    )
    .expect("compile lane")
    .expect("create lane");
    bus.dispatch(create_lane, &registry).expect("commit lane");

    let lane_id = *bus.snapshot().automation_lanes.keys().next().expect("lane");
    for (tick, val) in [(0, -12.0), (PPQ * 4, 0.0)] {
        let tx = compile_workspace_action(
            &bus.snapshot(),
            &WorkspaceAction::UpsertAutomationPoint {
                lane_id,
                point_id: None,
                tick,
                value: val,
                curve: AutomationCurve::Linear,
            },
            Actor::Human,
        )
        .expect("compile point")
        .expect("upsert point");
        bus.dispatch(tx, &registry).expect("commit point");
    }

    let first_point = bus.snapshot().automation_lanes[&lane_id]
        .points
        .values()
        .next()
        .cloned()
        .expect("first point");
    let first_point_id = first_point.id;

    let mut view_state = TimelineViewState::default();
    view_state
        .automation
        .begin_tension_drag(lane_id, &first_point);
    view_state.automation.update_tension_drag_by_dy(28.0, 56.0);
    let tension_action = view_state
        .automation
        .commit_tension_drag()
        .expect("tension action");
    let bezier_tx = compile_workspace_action(&bus.snapshot(), &tension_action, Actor::Human)
        .expect("compile bezier")
        .expect("bezier tx");
    bus.dispatch(bezier_tx, &registry).expect("commit bezier");
    assert!(matches!(
        bus.snapshot().automation_lanes[&lane_id].points[&first_point_id].curve,
        AutomationCurve::Exponential { .. }
    ));

    let updated_first = bus.snapshot().automation_lanes[&lane_id].points[&first_point_id].clone();
    view_state
        .automation
        .begin_tension_drag(lane_id, &updated_first);
    if let Some(drag) = view_state.automation.active_tension_drag.as_mut() {
        drag.preview_tension = 0.01;
    }
    let snap_linear_action = view_state
        .automation
        .commit_tension_drag()
        .expect("snap linear action");
    let snap_linear_tx =
        compile_workspace_action(&bus.snapshot(), &snap_linear_action, Actor::Human)
            .expect("compile snap linear")
            .expect("snap linear");
    bus.dispatch(snap_linear_tx, &registry)
        .expect("commit snap linear");
    assert_eq!(
        bus.snapshot().automation_lanes[&lane_id].points[&first_point_id].curve,
        AutomationCurve::Linear
    );

    view_state.automation.visible = true;
    view_state.automation.selected_lane_id = Some(lane_id);
    view_state.automation.active_tension_drag = Some(TransientAutomationTensionDrag {
        lane_id,
        left_point_id: first_point_id,
        left_tick: 0,
        left_value: -12.0,
        origin_tension: 0.0,
        preview_tension: 0.55,
    });

    let cmds = build_timeline_draw_commands_full(
        &bus.snapshot(),
        &view_state,
        0,
        960.0,
        420.0,
        None,
        None,
        None,
        None,
        false,
    );
    assert!(cmds.iter().any(|c| matches!(c, Draw2dCommand::Text { .. })));

    let hit = hit_test_automation_tension_handle(
        &bus.snapshot(),
        &view_state,
        160.0,
        TIMELINE_RULER_HEIGHT_PX + 28.0,
    );
    if let Some(h) = hit {
        assert!(matches!(h, AutomationHit::TensionHandle { .. }));
    }
}

#[test]
fn j5_sound_match_spectrum_and_narrow_recovery_banner_render_cleanly() {
    let project = (*build_demo_project().expect("demo")).clone();
    let track_id = *project.tracks.keys().next().expect("track");
    let snap = sample_audio_to_patch_snapshot(track_id);
    let cand = &snap.candidates[0];
    let pairs = resolve_spectrum_band_pairs(cand);
    assert_eq!(pairs.len(), 8);
    let sub = resolve_candidate_sub_scores(cand);
    assert!((sub.pitch_pct - 94.5).abs() < 0.01);
    assert!((sub.brightness_pct - 88.0).abs() < 0.01);
    assert!((sub.loudness_pct - 91.2).abs() < 0.01);

    let spec_cmds =
        build_sound_match_spectrum_commands(cand, 360.0, SOUND_MATCH_SPECTRUM_HEIGHT_PX, false);
    assert!(spec_cmds.len() >= 16);

    let (narrow_mode, narrow_gap, _) =
        compute_recovery_banner_layout(RECOVERY_BANNER_NARROW_WIDTH_PX - 120.0, 1.0);
    assert_eq!(narrow_mode, RecoveryBannerLayoutMode::NarrowTwoRow);
    assert!(narrow_gap >= RECOVERY_BANNER_BUTTON_GAP_PX);

    let (wide_mode, wide_gap, _) =
        compute_recovery_banner_layout(RECOVERY_BANNER_NARROW_WIDTH_PX + 100.0, 1.0);
    assert_eq!(wide_mode, RecoveryBannerLayoutMode::WideSingleRow);
    assert!(wide_gap >= RECOVERY_BANNER_BUTTON_GAP_PX);

    let mut workspace = WorkspaceViewState::default();
    workspace.layout.bottom_drawer_open = true;
    workspace.layout.sound_match_drawer_active = true;
    workspace.audio_to_patch = Some(snap);
    workspace.recovery_candidate = Some(sample_recovery_candidate());

    for (theme, width, height) in [
        (ThemeKind::Dark, 1440.0, 900.0),
        (ThemeKind::Light, 960.0, 720.0),
    ] {
        let mut runtime = AppRuntime::new(
            E5ShellHarnessApp {
                project: project.clone(),
                workspace: workspace.clone(),
                theme,
                viewport_width: width,
                viewport_height: height,
            },
            Vec2::new(width, height),
        );
        runtime.set_theme(theme);
        let report = runtime.frame(0.0);
        assert!(report.primitives > 0);
    }
}
