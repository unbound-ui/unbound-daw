use std::collections::BTreeMap;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_daw::app::DawAppState;
use unbound_daw::bridge::{
    EngineSnapshot, EngineStatus, ExportState, MeterLevels, SynthParamsSnapshot, TransportState,
};
use unbound_daw::views::layout::{
    COLLAB_NARROW_WIDTH_PX, TOAST_MIN_WIDTH_NARROW_PX, TOAST_MIN_WIDTH_STANDARD_PX,
    build_export_toast_notice, compute_collab_and_toast_budgets, elide_middle_preserving_extension,
    format_collab_automix_label, format_collab_diff_label, format_collab_status_label,
    format_export_acoustic_badge,
};
use unbound_daw::views::project_ux::{
    MidiHotplugNotice, ProjectBundleUiSummary, build_audio_record_failed_toast,
    build_bundle_loaded_toast, build_bundle_saved_toast, format_audio_input_device_label,
    format_audio_record_status_badge, format_missing_assets_detail, track_audio_record_badges,
};
use unbound_daw::views::shortcuts::{
    ShortcutCommand, ShortcutKey, ShortcutModifiers, TextInputFieldKind, TextInputFocusTracker,
    build_shortcut_context, resolve_global_shortcut,
};
use unbound_daw::views::transport::{
    TRANSPORT_NARROW_GAP_PX, TRANSPORT_NARROW_WIDTH_PX, TRANSPORT_PORT_NARROW_MAX_CHARS,
    TRANSPORT_PORT_STANDARD_MAX_CHARS, TRANSPORT_STANDARD_GAP_PX, compute_transport_bar_layout,
    elide_transport_port_label, format_midi_count_in_badge, format_midi_pulse_badge,
};
use unbound_daw::views::{WorkspaceShellContext, WorkspaceViewState, build_workspace_shell};
use unbound_daw_core::acoustic::{ExportAcousticSummary, GateVerdictStatus, SILENCE_DBFS};
use unbound_daw_core::audio_record::{AudioInputDeviceInfo, AudioRecordState, MidiHotplugEvent};
use unbound_daw_core::automix::{
    AutoMixProgress, AutoMixSessionSnapshot, AutoMixStage, AutoMixTarget,
};
use unbound_daw_core::bundle::{
    BundledAssetEntry, LoadedProjectBundle, MissingBundledAsset, ProjectBundleManifest,
};
use unbound_daw_core::id::{AudioAssetId, AutoMixSessionId, ProjectRevision, TrackId};
use unbound_daw_core::midi_record::{
    CountInBars, MidiInputDeviceSelection, MidiPortDescriptor, MidiQuantizeGrid, MidiRecordMode,
    MidiRecordSessionState, MidiRecordingSnapshot,
};
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::{FiniteF64, NonEmptyString};
use unbound_daw_core::persistence::LoadOutcome;
use unbound_daw_core::preview::PreviewSlot;
use unbound_daw_core::timebase::Tick;
use unbound_daw_dsp::build_demo_project;
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;

struct E6ShellHarnessApp {
    project: Project,
    workspace: WorkspaceViewState,
    theme: ThemeKind,
    viewport_width: f32,
    viewport_height: f32,
}

struct E6ShellHarnessState {
    app_state: DawAppState,
    project: Project,
    workspace: WorkspaceViewState,
}

impl Application for E6ShellHarnessApp {
    type State = E6ShellHarnessState;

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
        E6ShellHarnessState {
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

fn sample_midi_snapshot() -> MidiRecordingSnapshot {
    let port = MidiPortDescriptor {
        port_id: NonEmptyString::new("midi-port-01").expect("port id"),
        name: NonEmptyString::new("Arturia KeyLab Essential 61 MK3").expect("port name"),
        is_virtual: false,
        connected: true,
    };
    MidiRecordingSnapshot {
        state: MidiRecordSessionState::CountIn {
            remaining_ticks: 960,
        },
        mode: MidiRecordMode::Overdub,
        quantize: MidiQuantizeGrid::Sixteenth,
        count_in_bars: CountInBars::new(1).expect("bars"),
        count_in_remaining_beats: 2,
        count_in_total_beats: 4,
        selected_device: MidiInputDeviceSelection::SpecificPort {
            port_id: port.port_id.clone(),
        },
        active_port: Some(port.clone()),
        available_ports: vec![port],
        active_note_count: 3,
        recorded_note_count: 8,
        input_pulse_counter: 5,
    }
}

fn sample_audio_devices() -> Vec<AudioInputDeviceInfo> {
    vec![
        AudioInputDeviceInfo {
            device_id: NonEmptyString::new("aud-in-01").expect("id"),
            name: NonEmptyString::new("Focusrite Scarlett 2i2 USB Gen4").expect("name"),
            channels: 2,
            default_sample_rate_hz: 48_000,
            is_default: true,
            is_virtual: false,
        },
        AudioInputDeviceInfo {
            device_id: NonEmptyString::new("aud-in-02").expect("id"),
            name: NonEmptyString::new("Built-in Microphone").expect("name"),
            channels: 1,
            default_sample_rate_hz: 48_000,
            is_default: false,
            is_virtual: false,
        },
    ]
}

#[test]
fn j6_4_transport_bar_layout_and_port_elision() {
    let standard = compute_transport_bar_layout(1280.0);
    assert!(!standard.narrow);
    assert_eq!(standard.bar_gap_px, TRANSPORT_STANDARD_GAP_PX);
    assert_eq!(
        standard.port_label_max_chars,
        TRANSPORT_PORT_STANDARD_MAX_CHARS
    );

    let narrow = compute_transport_bar_layout(1024.0);
    assert!(narrow.narrow);
    assert_eq!(narrow.bar_gap_px, TRANSPORT_NARROW_GAP_PX);
    assert_eq!(narrow.port_label_max_chars, TRANSPORT_PORT_NARROW_MAX_CHARS);

    let boundary = compute_transport_bar_layout(TRANSPORT_NARROW_WIDTH_PX);
    assert!(boundary.narrow);

    let elided = elide_transport_port_label("USB MIDI Controller 01", 10);
    assert_eq!(elided.chars().count(), 10);
    assert!(elided.starts_with("USB"));
    assert!(elided.ends_with("01"));
    assert!(elided.contains("..."));

    let short = elide_transport_port_label("自动输入", 10);
    assert_eq!(short, "自动输入");

    assert_eq!(format_midi_count_in_badge(2, 4, false), "预备拍 3/4");
    assert_eq!(format_midi_count_in_badge(2, 4, true), "拍 3/4");
    assert_eq!(
        format_midi_pulse_badge(2, 1, false).as_deref(),
        Some("输入中 · 2")
    );
    assert_eq!(
        format_midi_pulse_badge(2, 1, true).as_deref(),
        Some("输入·2")
    );
    assert_eq!(format_midi_pulse_badge(0, 1, true).as_deref(), Some("脉冲"));
    assert_eq!(format_midi_pulse_badge(0, 0, false), None);
}

#[test]
fn j6_5_collab_and_toast_independent_budgets_and_compact_labels() {
    let std_budget = compute_collab_and_toast_budgets(1280.0, true, true, false);
    assert!(!std_budget.compact_collab_badges);
    assert!(std_budget.collab_max_px <= 1280.0 * 0.58 + 0.01);
    assert!(std_budget.toast_max_px >= TOAST_MIN_WIDTH_STANDARD_PX);
    assert!(std_budget.collab_max_px + std_budget.toast_max_px <= 1280.0);

    let narrow_budget = compute_collab_and_toast_budgets(1024.0, true, true, true);
    assert!(narrow_budget.compact_collab_badges);
    assert!(narrow_budget.collab_max_px <= 1024.0 * 0.52 + 0.01);
    assert!(narrow_budget.toast_max_px >= TOAST_MIN_WIDTH_NARROW_PX);

    let very_narrow =
        compute_collab_and_toast_budgets(COLLAB_NARROW_WIDTH_PX - 300.0, true, false, false);
    assert!(very_narrow.compact_collab_badges);
    assert!(very_narrow.toast_max_px >= TOAST_MIN_WIDTH_NARROW_PX);

    let no_toast = compute_collab_and_toast_budgets(1280.0, false, false, false);
    assert_eq!(no_toast.toast_max_px, 0.0);
    assert_eq!(no_toast.toast_max_chars, 0);

    assert_eq!(format_collab_status_label(2, false), "智能协同 · 2 项待审");
    assert_eq!(format_collab_status_label(2, true), "协同 · 2 待审");
    assert_eq!(
        format_collab_diff_label(Some(PreviewSlot::CandidateB), false),
        "差异幽灵层 · 候选 B"
    );
    assert_eq!(
        format_collab_diff_label(Some(PreviewSlot::CandidateB), true),
        "差异 · 候选 B"
    );

    let mix_snap = AutoMixSessionSnapshot {
        session_id: AutoMixSessionId::new(1),
        base_revision: ProjectRevision::new(1),
        stage: AutoMixStage::ReadyForReview,
        target: AutoMixTarget::default(),
        active_slot: Some(PreviewSlot::CandidateB),
        preview_session_id: None,
        progress: AutoMixProgress::default(),
        baseline_report: None,
        baseline_masking_findings: Vec::new(),
        track_stems: Vec::new(),
        best_candidate: None,
        candidates: Vec::new(),
        diff_overlay: None,
        stop_reason: None,
        error_code: None,
        error_message: None,
        applied_revision: None,
        rolled_back_to_revision: None,
    };
    assert_eq!(
        format_collab_automix_label(&mix_snap, false).as_deref(),
        Some("智能混音 · 待对比")
    );
    assert_eq!(
        format_collab_automix_label(&mix_snap, true).as_deref(),
        Some("混音 · 待对比")
    );

    let elided = elide_middle_preserving_extension(
        "导出完成：very_long_orchestral_master_final_mixdown_2026.wav",
        24,
    );
    assert!(elided.ends_with(".wav"));
    assert!(elided.chars().count() <= 24);
}

#[test]
fn j6_8_export_toast_uses_authoritative_compact_loudness() {
    let regular = ExportAcousticSummary {
        sample_rate_hz: 48_000,
        frame_count: 96_000,
        integrated_lufs: -14.24,
        lufs_gated: true,
        true_peak_dbtp: -1.32,
        sample_peak_dbfs: -1.5,
        rms_dbfs: -16.0,
        clip_sample_count: 0,
        nan_inf_count: 0,
        gate_status: GateVerdictStatus::Pass,
    };
    assert_eq!(regular.format_compact_loudness(), "-14.2 LUFS · -1.3 dBTP");
    assert_eq!(
        format_export_acoustic_badge(512 * 1024, &regular),
        "512 KB · -14.2 LUFS · -1.3 dBTP"
    );
    let toast = build_export_toast_notice("master.wav", 512 * 1024, &regular);
    assert_eq!(toast.message, "导出完成：master.wav");
    assert_eq!(
        toast.detail.as_deref(),
        Some("512 KB · -14.2 LUFS · -1.3 dBTP")
    );
    assert!(!toast.is_error);

    let silent = ExportAcousticSummary {
        integrated_lufs: SILENCE_DBFS,
        lufs_gated: false,
        true_peak_dbtp: SILENCE_DBFS,
        ..regular
    };
    assert_eq!(silent.format_compact_loudness(), "-∞ LUFS · -144.0 dBTP");
    assert_eq!(
        format_export_acoustic_badge(64 * 1024, &silent),
        "64 KB · -∞ LUFS · -144.0 dBTP"
    );

    let clipped = ExportAcousticSummary {
        clip_sample_count: 4,
        ..regular
    };
    assert!(format_export_acoustic_badge(128 * 1024, &clipped).ends_with("存在削波"));

    let nan_err = ExportAcousticSummary {
        nan_inf_count: 1,
        ..regular
    };
    let err_toast = build_export_toast_notice("bad.wav", 128 * 1024, &nan_err);
    assert!(err_toast.is_error);
}

#[test]
fn a6_1_text_input_focus_tracker_and_shortcut_suppression_matrix() {
    let mut tracker = TextInputFocusTracker::default();
    assert!(!tracker.is_text_input_focused());
    assert_eq!(tracker.active_input_key(), None);
    assert_eq!(tracker.active_field_kind(), None);

    assert!(tracker.focus(101, TextInputFieldKind::TrackRename));
    assert!(tracker.is_text_input_focused());
    assert_eq!(tracker.active_input_key(), Some(101));
    assert_eq!(
        tracker.active_field_kind(),
        Some(TextInputFieldKind::TrackRename)
    );
    assert!(!tracker.focus(101, TextInputFieldKind::TrackRename));

    let focused_ctx = build_shortcut_context(&tracker, true, true, false);
    assert!(focused_ctx.text_input_focused);
    for blocked_key in [
        ShortcutKey::Space,
        ShortcutKey::KeyR,
        ShortcutKey::KeyL,
        ShortcutKey::KeyA,
        ShortcutKey::KeyS,
        ShortcutKey::Digit1,
        ShortcutKey::Digit2,
        ShortcutKey::Digit3,
        ShortcutKey::Digit4,
        ShortcutKey::Delete,
        ShortcutKey::Backspace,
    ] {
        assert_eq!(
            resolve_global_shortcut(blocked_key, ShortcutModifiers::NONE, focused_ctx),
            None
        );
    }
    assert_eq!(
        resolve_global_shortcut(ShortcutKey::KeyS, ShortcutModifiers::PRIMARY, focused_ctx),
        Some(ShortcutCommand::SaveProjectDialog)
    );
    assert_eq!(
        resolve_global_shortcut(ShortcutKey::KeyO, ShortcutModifiers::PRIMARY, focused_ctx),
        Some(ShortcutCommand::OpenProjectDialog)
    );
    assert_eq!(
        resolve_global_shortcut(ShortcutKey::KeyZ, ShortcutModifiers::PRIMARY, focused_ctx),
        Some(ShortcutCommand::Undo)
    );
    let esc_cmd =
        resolve_global_shortcut(ShortcutKey::Escape, ShortcutModifiers::NONE, focused_ctx);
    assert_eq!(esc_cmd, Some(ShortcutCommand::CancelActiveEdit));

    assert!(tracker.focus(202, TextInputFieldKind::SearchFilter));
    assert!(!tracker.blur(101));
    assert!(tracker.is_text_input_focused());
    assert_eq!(tracker.active_input_key(), Some(202));

    assert!(tracker.apply_shortcut_command(ShortcutCommand::CancelActiveEdit));
    assert!(!tracker.is_text_input_focused());

    let unfocused_ctx = build_shortcut_context(&tracker, true, false, false);
    assert!(!unfocused_ctx.text_input_focused);
    assert_eq!(
        resolve_global_shortcut(ShortcutKey::Space, ShortcutModifiers::NONE, unfocused_ctx),
        Some(ShortcutCommand::TogglePlayStop)
    );
    assert_eq!(
        resolve_global_shortcut(ShortcutKey::Delete, ShortcutModifiers::NONE, unfocused_ctx),
        Some(ShortcutCommand::DeleteSelection)
    );

    assert!(tracker.sync(Some(303), Some(TextInputFieldKind::ProjectTitle)));
    assert_eq!(
        tracker.active_field_kind(),
        Some(TextInputFieldKind::ProjectTitle)
    );
    assert!(tracker.blur(303));
    assert!(!tracker.clear());
}

#[test]
fn a6_1_and_a6_3_project_bundle_audio_record_and_midi_hotplug_views() {
    let mut manifest_assets = BTreeMap::new();
    let asset_id = AudioAssetId::new(1);
    manifest_assets.insert(
        asset_id,
        BundledAssetEntry {
            asset_id,
            original_name: NonEmptyString::new("lead.wav").expect("name"),
            bundle_rel_path: "assets/abc.wav".to_string(),
            sha256_hex: "deadbeef".to_string(),
            byte_len: 1024,
            content_fnv1a_64: 42,
            extra_fields: BTreeMap::new(),
        },
    );
    let manifest = ProjectBundleManifest::v1(manifest_assets);
    let mut summary = ProjectBundleUiSummary::from_saved_manifest("夜景合成器", &manifest);
    assert_eq!(summary.bundled_asset_count, 1);
    assert_eq!(summary.missing_asset_count, 0);
    assert_eq!(summary.unsaved_badge_label(), None);
    assert_eq!(summary.title_bar_label(), "Unbound DAW · 夜景合成器");
    summary.mark_dirty();
    assert_eq!(summary.unsaved_badge_label(), Some("未保存"));
    assert_eq!(summary.title_bar_label(), "Unbound DAW · 夜景合成器 *");

    let saved_toast = build_bundle_saved_toast("night.udaw", &manifest);
    assert_eq!(saved_toast.message, "已保存工程：night.udaw");
    assert_eq!(saved_toast.detail.as_deref(), Some("已打包 1 个音频素材"));
    assert!(!saved_toast.is_error);

    let project = (*build_demo_project().expect("demo")).clone();
    let loaded = LoadedProjectBundle {
        outcome: LoadOutcome {
            project,
            warnings: Vec::new(),
            envelope_extra_fields: BTreeMap::new(),
        },
        manifest: Some(manifest),
        assets: BTreeMap::new(),
        missing_assets: vec![MissingBundledAsset {
            asset_id,
            bundle_rel_path: "assets/vocal_take.wav".to_string(),
            expected_sha256: "deadbeef".to_string(),
        }],
    };
    let loaded_summary = ProjectBundleUiSummary::from_loaded_bundle("夜景合成器", &loaded);
    assert_eq!(loaded_summary.missing_asset_count, 1);
    assert_eq!(
        loaded_summary.missing_assets_badge_label(false).as_deref(),
        Some("缺失 1 个音频素材")
    );
    assert_eq!(
        loaded_summary.missing_assets_badge_label(true).as_deref(),
        Some("缺素材 1")
    );
    assert!(format_missing_assets_detail(&loaded.missing_assets).contains("vocal_take.wav"));
    let loaded_toast = build_bundle_loaded_toast("night.udaw", &loaded);
    assert!(loaded_toast.is_error);

    let devices = sample_audio_devices();
    assert_eq!(
        format_audio_input_device_label(&devices, Some("aud-in-02")),
        "Built-in Microphone"
    );
    assert_eq!(
        format_audio_input_device_label(&devices, None),
        "Focusrite Scarlett 2i2 USB Gen4"
    );

    let rec_state = AudioRecordState::Recording {
        track_id: TrackId::new(1),
        device_id: NonEmptyString::new("aud-in-01").expect("id"),
        start_tick: Tick::new(0),
        captured_frames: 48_000,
        dropped_frames: 2,
        peak_l: FiniteF64::new(0.75).expect("peak"),
        peak_r: FiniteF64::new(0.50).expect("peak"),
    };
    assert_eq!(
        format_audio_record_status_badge(&rec_state, false).as_deref(),
        Some("丢帧 2")
    );
    let badges = track_audio_record_badges(&rec_state, TrackId::new(1));
    assert_eq!(badges, vec!["录中 75%".to_string(), "丢帧 2".to_string()]);
    assert!(track_audio_record_badges(&rec_state, TrackId::new(99)).is_empty());

    let failed = AudioRecordState::Failed {
        reason: "device lost".to_string(),
    };
    let failed_toast = build_audio_record_failed_toast(&failed).expect("failed toast");
    assert!(failed_toast.is_error);

    let port = MidiPortDescriptor {
        port_id: NonEmptyString::new("midi-1").expect("id"),
        name: NonEmptyString::new("Launchkey Mini").expect("name"),
        is_virtual: false,
        connected: true,
    };
    let connected =
        MidiHotplugNotice::from_event(&MidiHotplugEvent::Connected { port: port.clone() });
    assert!(!connected.is_warning);
    assert!(connected.message.contains("已接入 MIDI 设备"));

    let disconnected_active = MidiHotplugNotice::from_event(&MidiHotplugEvent::Disconnected {
        port,
        was_active: true,
    });
    assert!(disconnected_active.is_warning);
    assert!(disconnected_active.message.contains("已切回待机"));
    assert!(disconnected_active.to_toast_notice().is_error);
}

#[test]
fn workspace_shell_renders_transport_groups_on_standard_and_narrow_viewports() {
    let project = (*build_demo_project().expect("demo")).clone();
    let mut workspace = WorkspaceViewState {
        midi_recording: Some(sample_midi_snapshot()),
        audio_input_devices: sample_audio_devices(),
        selected_audio_input_id: Some("aud-in-01".to_string()),
        audio_record_state: AudioRecordState::Armed {
            track_id: TrackId::new(1),
            device_id: NonEmptyString::new("aud-in-01").expect("id"),
            monitor_input: true,
        },
        ..WorkspaceViewState::default()
    };
    workspace.project_bundle.mark_dirty();
    let summary = ExportAcousticSummary {
        sample_rate_hz: 48_000,
        frame_count: 96_000,
        integrated_lufs: -15.4,
        lufs_gated: true,
        true_peak_dbtp: -1.1,
        sample_peak_dbfs: -1.2,
        rms_dbfs: -17.0,
        clip_sample_count: 0,
        nan_inf_count: 0,
        gate_status: GateVerdictStatus::Pass,
    };
    workspace.layout.toast_notice = Some(build_export_toast_notice(
        "long_project_export_master_render.wav",
        1024 * 1024,
        &summary,
    ));

    for (theme, width, height) in [
        (ThemeKind::Dark, 1280.0_f32, 800.0_f32),
        (ThemeKind::Light, 1024.0_f32, 720.0_f32),
    ] {
        let mut runtime = AppRuntime::new(
            E6ShellHarnessApp {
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
