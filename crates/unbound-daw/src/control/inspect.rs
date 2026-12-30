use serde::{Deserialize, Serialize};
use unbound_daw_core::acoustic::{AcousticGatePolicy, ExportAcousticSummary, GateVerdictStatus};
use unbound_daw_core::audio_to_patch::{AudioToPatchPreviewMode, AudioToPatchStage};
use unbound_daw_core::automix::AutoMixStage;
use unbound_daw_core::model::{BusKind, Project};
use unbound_daw_core::preview::PreviewSlot;
use unbound_daw_core::tempo_map::AudioStretchMode;
use unbound_daw_dsp::DetailedAcousticReport;
use unbound_ui::theme::ThemeKind;

use crate::bridge::{
    CollabStatusSummary, EngineSnapshot, EngineStatus, ExportState, MeterLevels,
    SynthParamsSnapshot, TransportState,
};
use crate::control::{drawer_tab_slug, sanitize_dbfs, theme_label};
use crate::views::WorkspaceViewState;
use crate::views::layout::{BottomDrawerTab, DEFAULT_BOTTOM_DRAWER_HEIGHT_PX};
use crate::views::meters::{WorkspaceTelemetry, linear_to_dbfs};
use crate::views::shortcuts::TextInputFieldKind;

fn stage_slug(stage: AudioToPatchStage) -> &'static str {
    match stage {
        AudioToPatchStage::Idle => "idle",
        AudioToPatchStage::AnalyzingReference => "analyzing_reference",
        AudioToPatchStage::Optimizing => "optimizing",
        AudioToPatchStage::ReadyForReview => "ready_for_review",
        AudioToPatchStage::PreviewingCandidate => "previewing_candidate",
        AudioToPatchStage::Applied => "applied",
        AudioToPatchStage::RolledBack => "rolled_back",
        AudioToPatchStage::Failed => "failed",
    }
}

fn preview_mode_slug(mode: AudioToPatchPreviewMode) -> &'static str {
    match mode {
        AudioToPatchPreviewMode::OriginalPatch => "original_patch",
        AudioToPatchPreviewMode::CandidatePatch => "candidate_patch",
        AudioToPatchPreviewMode::ReferenceAudio => "reference_audio",
    }
}

fn automix_stage_slug(stage: AutoMixStage) -> &'static str {
    match stage {
        AutoMixStage::Idle => "idle",
        AutoMixStage::AnalyzingStems => "analyzing_stems",
        AutoMixStage::Optimizing => "optimizing",
        AutoMixStage::ReadyForReview => "ready_for_review",
        AutoMixStage::PreviewingCandidate => "previewing_candidate",
        AutoMixStage::Applied => "applied",
        AutoMixStage::RolledBack => "rolled_back",
        AutoMixStage::Failed => "failed",
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ControlInspectSummary {
    pub project_name: String,
    pub project_revision: u64,
    pub theme: String,
    pub engine_status: EngineStatus,
    pub transport: TransportState,
    pub loop_enabled: bool,
    pub loop_start_tick: Option<u64>,
    pub loop_end_tick: Option<u64>,
    pub bpm: f32,
    pub position: String,
    pub playhead_tick: u64,
    pub meters: MeterLevels,
    pub master_peak_dbfs_l: f32,
    pub master_peak_dbfs_r: f32,
    pub active_track_index: usize,
    pub track_count: usize,
    pub active_drawer_tab: String,
    pub sound_match_drawer_active: bool,
    pub automix_drawer_active: bool,
    pub bottom_drawer_open: bool,
    pub bottom_drawer_height_px: f32,
    pub right_inspector_open: bool,
    pub dsp_load_percent: f32,
    pub xrun_count: u64,
    pub swap_deferred_count: u64,
    pub track_meter_count: usize,
    pub bus_meter_count: usize,
    pub synth_params: SynthParamsSnapshot,
    pub can_undo: bool,
    pub can_redo: bool,
    pub undo_depth: usize,
    pub redo_depth: usize,
    pub export_state: ExportState,
    pub export_integrated_lufs: Option<f64>,
    pub export_peak_dbfs: Option<f64>,
    pub export_true_peak_dbtp: Option<f64>,
    pub export_toast_detail: Option<String>,
    pub collab_preview_active: bool,
    pub collab_active_slot: Option<String>,
    pub collab_pending_changes: usize,
    pub collab_diff_summary: String,
    pub diff_ghost_active: bool,
    pub diff_ghost_param_count: usize,
    pub diff_ghost_clip_count: usize,
    pub diff_ghost_note_count: usize,
    pub automation_overlay_visible: bool,
    pub automation_lane_count: usize,
    pub automation_point_count: usize,
    pub recovery_banner_visible: bool,
    pub audio_to_patch_stage: Option<String>,
    pub audio_to_patch_preview_mode: Option<String>,
    pub audio_to_patch_candidate_count: usize,
    pub audio_to_patch_best_confidence: Option<f64>,
    pub midi_input_drained_count: u64,
    pub audio_asset_count: usize,
    pub audio_clip_count: usize,
    pub waveform_cache_count: usize,
    pub midi_recording_active: bool,
    pub midi_recorded_note_count: usize,
    pub midi_active_port_name: Option<String>,
    pub automix_stage: Option<String>,
    pub automix_masking_count: usize,
    pub text_input_focused: bool,
    pub project_bundle_unsaved: bool,
    pub project_bundle_asset_count: usize,
    pub project_bundle_missing_asset_count: usize,
    pub audio_record_state: String,
    pub audio_input_device_count: usize,
    pub selected_audio_input_id: Option<String>,
    pub midi_hotplug_last_message: Option<String>,
    pub export_loudness_badge: Option<String>,
    pub export_gate_passed: Option<bool>,
    pub tempo_track_expanded: bool,
    pub tempo_point_count: usize,
    pub time_signature_count: usize,
    pub tempo_stretch_mode: String,
    pub active_text_input_field: Option<String>,
    pub frozen_track_count: usize,
    pub write_guard_active: bool,
    pub bounce_dialog_open: bool,
    pub stem_telemetry_drawer_active: bool,
    pub stem_telemetry_count: usize,
    pub recommended_freeze_count: usize,
    pub expr_drawer_active: bool,
    pub expr_active_lane: String,
    pub expr_scale_snap: bool,
    pub expr_last_status: Option<String>,
    pub elastic_drawer_active: bool,
    pub elastic_snap_to_grid: bool,
    pub elastic_last_status: String,
    pub sampler_drawer_active: bool,
    pub mastering_drawer_active: bool,
    pub tape_console_drawer_active: bool,
    pub polyrhythm_studio_drawer_active: bool,
    pub granular_morph_drawer_active: bool,
    pub spectral_dynamics_drawer_active: bool,
    pub physical_model_drawer_active: bool,
    pub modfx_studio_drawer_active: bool,
    pub fm_additive_drawer_active: bool,
    pub vocal_pitch_harmony_drawer_active: bool,
    pub drum_trigger_studio_drawer_active: bool,
    pub dj_stem_studio_drawer_active: bool,
    pub multiband_saturator_drawer_active: bool,
    pub vocoder_studio_drawer_active: bool,
    pub electric_piano_studio_drawer_active: bool,
    pub tonewheel_organ_studio_drawer_active: bool,
    pub analog_filterbank_studio_drawer_active: bool,
    pub acoustic_drum_studio_drawer_active: bool,
    pub control_surface_studio_drawer_active: bool,
    pub broadcast_loudness_studio_drawer_active: bool,
    pub session_studio_drawer_active: bool,
    pub guitar_tab_studio_drawer_active: bool,
    pub control_room_studio_drawer_active: bool,
    pub sound_library_studio_drawer_active: bool,
    pub expression_map_studio_drawer_active: bool,
    pub film_scoring_studio_drawer_active: bool,
    pub tuning_studio_drawer_active: bool,
    pub spatial_studio_drawer_active: bool,
    pub instrument_builder_studio_drawer_active: bool,
    pub adaptive_music_studio_drawer_active: bool,
    pub preset_browser_active: bool,
    pub perf_export_drawer_active: bool,
    pub perf_cpu_load_pct: f32,
    pub perf_p99_callback_us: u32,
    pub perf_xrun_count: u32,
    pub m4_last_export_count: usize,
    pub sampler_mode: String,
    pub sampler_zone_count: usize,
    pub sampler_last_triggered_zone: Option<u32>,
    pub mastering_preset: String,
    pub mastering_sidechain_source_id: Option<u64>,
    pub mastering_macro_values: [f64; 8],
    pub preset_count: usize,
    pub active_preset_id: Option<String>,
    pub group_bus_count: usize,
    pub last_actor: Option<String>,
    pub hardware_prefs_open: bool,
    pub hardware_output_device_id: Option<String>,
    pub hardware_sample_rate_hz: u32,
    pub hardware_buffer_frames: u32,
    pub project_archive_open: bool,
    pub project_archive_tab: String,
    pub project_archive_missing_count: usize,
    pub streaming_delivery_open: bool,
    pub streaming_delivery_certificate_passed: Option<bool>,
    pub collab_proposal_review_open: bool,
    pub collab_proposal_count: usize,
    pub collab_proposal_active_slot: String,
}

impl ControlInspectSummary {
    pub fn from_snapshot(snapshot: &EngineSnapshot, theme: ThemeKind) -> Self {
        Self {
            project_name: snapshot.project_name.clone(),
            project_revision: snapshot.project_revision,
            theme: theme_label(theme).to_string(),
            engine_status: snapshot.status,
            transport: snapshot.transport,
            loop_enabled: snapshot.loop_enabled,
            loop_start_tick: None,
            loop_end_tick: None,
            bpm: snapshot.bpm(),
            position: snapshot.formatted_position(),
            playhead_tick: snapshot.playhead_tick,
            meters: snapshot.meters,
            master_peak_dbfs_l: sanitize_dbfs(linear_to_dbfs(snapshot.meters.left_peak)),
            master_peak_dbfs_r: sanitize_dbfs(linear_to_dbfs(snapshot.meters.right_peak)),
            active_track_index: snapshot.active_track_index,
            track_count: snapshot.tracks.len(),
            active_drawer_tab: drawer_tab_slug(BottomDrawerTab::PianoRoll).to_string(),
            sound_match_drawer_active: false,
            automix_drawer_active: false,
            bottom_drawer_open: true,
            bottom_drawer_height_px: DEFAULT_BOTTOM_DRAWER_HEIGHT_PX,
            right_inspector_open: true,
            dsp_load_percent: 0.0,
            xrun_count: 0,
            swap_deferred_count: 0,
            track_meter_count: 0,
            bus_meter_count: 0,
            synth_params: snapshot.synth_params,
            can_undo: snapshot.can_undo,
            can_redo: snapshot.can_redo,
            undo_depth: snapshot.undo_depth,
            redo_depth: snapshot.redo_depth,
            export_state: snapshot.export_state.clone(),
            export_integrated_lufs: None,
            export_peak_dbfs: None,
            export_true_peak_dbtp: None,
            export_toast_detail: None,
            collab_preview_active: false,
            collab_active_slot: None,
            collab_pending_changes: 0,
            collab_diff_summary: "智能协同就绪：暂无待审变更".to_string(),
            diff_ghost_active: false,
            diff_ghost_param_count: 0,
            diff_ghost_clip_count: 0,
            diff_ghost_note_count: 0,
            automation_overlay_visible: false,
            automation_lane_count: 0,
            automation_point_count: 0,
            recovery_banner_visible: false,
            audio_to_patch_stage: None,
            audio_to_patch_preview_mode: None,
            audio_to_patch_candidate_count: 0,
            audio_to_patch_best_confidence: None,
            midi_input_drained_count: 0,
            audio_asset_count: 0,
            audio_clip_count: 0,
            waveform_cache_count: 0,
            midi_recording_active: false,
            midi_recorded_note_count: 0,
            midi_active_port_name: None,
            automix_stage: None,
            automix_masking_count: 0,
            text_input_focused: false,
            project_bundle_unsaved: false,
            project_bundle_asset_count: 0,
            project_bundle_missing_asset_count: 0,
            audio_record_state: "idle".to_string(),
            audio_input_device_count: 0,
            selected_audio_input_id: None,
            midi_hotplug_last_message: None,
            export_loudness_badge: None,
            export_gate_passed: None,
            tempo_track_expanded: false,
            tempo_point_count: 1,
            time_signature_count: 1,
            tempo_stretch_mode: "off".to_string(),
            active_text_input_field: None,
            frozen_track_count: 0,
            write_guard_active: false,
            bounce_dialog_open: false,
            stem_telemetry_drawer_active: false,
            stem_telemetry_count: 0,
            recommended_freeze_count: 0,
            expr_drawer_active: false,
            expr_active_lane: "velocity".to_string(),
            expr_scale_snap: false,
            expr_last_status: None,
            elastic_drawer_active: false,
            elastic_snap_to_grid: true,
            elastic_last_status: String::new(),
            sampler_drawer_active: false,
            mastering_drawer_active: false,
            tape_console_drawer_active: false,
            polyrhythm_studio_drawer_active: false,
            granular_morph_drawer_active: false,
            spectral_dynamics_drawer_active: false,
            physical_model_drawer_active: false,
            modfx_studio_drawer_active: false,
            fm_additive_drawer_active: false,
            vocal_pitch_harmony_drawer_active: false,
            drum_trigger_studio_drawer_active: false,
            dj_stem_studio_drawer_active: false,
            multiband_saturator_drawer_active: false,
            vocoder_studio_drawer_active: false,
            electric_piano_studio_drawer_active: false,
            tonewheel_organ_studio_drawer_active: false,
            analog_filterbank_studio_drawer_active: false,
            acoustic_drum_studio_drawer_active: false,
            control_surface_studio_drawer_active: false,
            broadcast_loudness_studio_drawer_active: false,
            session_studio_drawer_active: false,
            guitar_tab_studio_drawer_active: false,
            control_room_studio_drawer_active: false,
            sound_library_studio_drawer_active: false,
            expression_map_studio_drawer_active: false,
            film_scoring_studio_drawer_active: false,
            tuning_studio_drawer_active: false,
            spatial_studio_drawer_active: false,
            instrument_builder_studio_drawer_active: false,
            adaptive_music_studio_drawer_active: false,
            preset_browser_active: false,
            perf_export_drawer_active: false,
            perf_cpu_load_pct: 0.0,
            perf_p99_callback_us: 0,
            perf_xrun_count: 0,
            m4_last_export_count: 0,
            sampler_mode: "multi_sampler".to_string(),
            sampler_zone_count: 0,
            sampler_last_triggered_zone: None,
            mastering_preset: "streaming_balanced".to_string(),
            mastering_sidechain_source_id: Some(101),
            mastering_macro_values: [0.5; 8],
            preset_count: 0,
            active_preset_id: None,
            group_bus_count: 0,
            last_actor: snapshot.last_actor.clone(),
            hardware_prefs_open: false,
            hardware_output_device_id: None,
            hardware_sample_rate_hz: snapshot.sample_rate_hz,
            hardware_buffer_frames: 256,
            project_archive_open: false,
            project_archive_tab: "confirm".to_string(),
            project_archive_missing_count: 0,
            streaming_delivery_open: false,
            streaming_delivery_certificate_passed: None,
            collab_proposal_review_open: false,
            collab_proposal_count: 0,
            collab_proposal_active_slot: "original_a".to_string(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn from_workspace(
        snapshot: &EngineSnapshot,
        project: &Project,
        theme: ThemeKind,
        workspace: &WorkspaceViewState,
        telemetry: &WorkspaceTelemetry,
        collab: &CollabStatusSummary,
        detailed_export: Option<&DetailedAcousticReport>,
        midi_input_drained_count: u64,
    ) -> Self {
        let mut summary = Self::from_snapshot(snapshot, theme);
        summary.loop_start_tick = project.loop_region.map(|r| r.start().get());
        summary.loop_end_tick = project.loop_region.map(|r| r.end().get());
        summary.sound_match_drawer_active = workspace.layout.sound_match_drawer_active;
        summary.automix_drawer_active = workspace.layout.automix_drawer_active;
        summary.stem_telemetry_drawer_active = workspace.layout.stem_telemetry_drawer_active;
        summary.expr_drawer_active = workspace.layout.expr_drawer_active;
        summary.elastic_drawer_active = workspace.layout.elastic_drawer_active;
        summary.sampler_drawer_active = workspace.layout.sampler_drawer_active;
        summary.mastering_drawer_active = workspace.layout.mastering_drawer_active;
        summary.tape_console_drawer_active = workspace.layout.tape_console_drawer_active;
        summary.polyrhythm_studio_drawer_active = workspace.layout.polyrhythm_studio_drawer_active;
        summary.granular_morph_drawer_active = workspace.layout.granular_morph_drawer_active;
        summary.spectral_dynamics_drawer_active = workspace.layout.spectral_dynamics_drawer_active;
        summary.physical_model_drawer_active = workspace.layout.physical_model_drawer_active;
        summary.modfx_studio_drawer_active = workspace.layout.modfx_studio_drawer_active;
        summary.fm_additive_drawer_active = workspace.layout.fm_additive_drawer_active;
        summary.vocal_pitch_harmony_drawer_active =
            workspace.layout.vocal_pitch_harmony_drawer_active;
        summary.drum_trigger_studio_drawer_active =
            workspace.layout.drum_trigger_studio_drawer_active;
        summary.dj_stem_studio_drawer_active = workspace.layout.dj_stem_studio_drawer_active;
        summary.multiband_saturator_drawer_active =
            workspace.layout.multiband_saturator_drawer_active;
        summary.vocoder_studio_drawer_active = workspace.layout.vocoder_studio_drawer_active;
        summary.electric_piano_studio_drawer_active =
            workspace.layout.electric_piano_studio_drawer_active;
        summary.tonewheel_organ_studio_drawer_active =
            workspace.layout.tonewheel_organ_studio_drawer_active;
        summary.analog_filterbank_studio_drawer_active =
            workspace.layout.analog_filterbank_studio_drawer_active;
        summary.acoustic_drum_studio_drawer_active =
            workspace.layout.acoustic_drum_studio_drawer_active;
        summary.control_surface_studio_drawer_active =
            workspace.layout.control_surface_studio_drawer_active;
        summary.broadcast_loudness_studio_drawer_active =
            workspace.layout.broadcast_loudness_studio_drawer_active;
        summary.session_studio_drawer_active = workspace.layout.session_studio_drawer_active;
        summary.guitar_tab_studio_drawer_active = workspace.layout.guitar_tab_studio_drawer_active;
        summary.control_room_studio_drawer_active =
            workspace.layout.control_room_studio_drawer_active;
        summary.sound_library_studio_drawer_active =
            workspace.layout.sound_library_studio_drawer_active;
        summary.expression_map_studio_drawer_active =
            workspace.layout.expression_map_studio_drawer_active;
        summary.film_scoring_studio_drawer_active =
            workspace.layout.film_scoring_studio_drawer_active;
        summary.tuning_studio_drawer_active = workspace.layout.tuning_studio_drawer_active;
        summary.spatial_studio_drawer_active = workspace.layout.spatial_studio_drawer_active;
        summary.instrument_builder_studio_drawer_active =
            workspace.layout.instrument_builder_studio_drawer_active;
        summary.adaptive_music_studio_drawer_active =
            workspace.layout.adaptive_music_studio_drawer_active;
        summary.preset_browser_active = workspace.layout.preset_browser_active;
        summary.perf_export_drawer_active = workspace.layout.perf_export_drawer_active;
        summary.perf_cpu_load_pct = workspace.perf_export_hud.telemetry.cpu_load_percent;
        summary.perf_p99_callback_us = workspace.perf_export_hud.telemetry.callback_p99_us;
        summary.perf_xrun_count = workspace.perf_export_hud.telemetry.xrun_count;
        summary.m4_last_export_count = workspace
            .perf_export_hud
            .last_audit_summary
            .as_ref()
            .map_or(0, |s| s.exported_file_count);
        summary.active_drawer_tab = if workspace.layout.sound_match_drawer_active {
            "sound_match".to_string()
        } else if workspace.layout.automix_drawer_active {
            "automix".to_string()
        } else if workspace.layout.stem_telemetry_drawer_active {
            "stem_telemetry".to_string()
        } else if workspace.layout.expr_drawer_active {
            "midi_expr".to_string()
        } else if workspace.layout.elastic_drawer_active {
            "timeline_elastic".to_string()
        } else if workspace.layout.sampler_drawer_active {
            "sampler_matrix".to_string()
        } else if workspace.layout.mastering_drawer_active {
            "mastering_rack".to_string()
        } else if workspace.layout.tape_console_drawer_active {
            "tape_console_studio".to_string()
        } else if workspace.layout.polyrhythm_studio_drawer_active {
            "polyrhythm_studio".to_string()
        } else if workspace.layout.granular_morph_drawer_active {
            "granular_morph_studio".to_string()
        } else if workspace.layout.spectral_dynamics_drawer_active {
            "spectral_dynamics_studio".to_string()
        } else if workspace.layout.physical_model_drawer_active {
            "physical_model_studio".to_string()
        } else if workspace.layout.modfx_studio_drawer_active {
            "modfx_studio".to_string()
        } else if workspace.layout.fm_additive_drawer_active {
            "fm_additive_studio".to_string()
        } else if workspace.layout.vocal_pitch_harmony_drawer_active {
            "vocal_pitch_harmony_studio".to_string()
        } else if workspace.layout.drum_trigger_studio_drawer_active {
            "drum_trigger_studio".to_string()
        } else if workspace.layout.dj_stem_studio_drawer_active {
            "dj_stem_studio".to_string()
        } else if workspace.layout.multiband_saturator_drawer_active {
            "multiband_saturator_studio".to_string()
        } else if workspace.layout.vocoder_studio_drawer_active {
            "vocoder_studio".to_string()
        } else if workspace.layout.electric_piano_studio_drawer_active {
            "electric_piano_studio".to_string()
        } else if workspace.layout.tonewheel_organ_studio_drawer_active {
            "tonewheel_organ_studio".to_string()
        } else if workspace.layout.analog_filterbank_studio_drawer_active {
            "analog_filterbank_studio".to_string()
        } else if workspace.layout.acoustic_drum_studio_drawer_active {
            "acoustic_drum_studio".to_string()
        } else if workspace.layout.control_surface_studio_drawer_active {
            "control_surface_studio".to_string()
        } else if workspace.layout.broadcast_loudness_studio_drawer_active {
            "broadcast_loudness_studio".to_string()
        } else if workspace.layout.session_studio_drawer_active {
            "session_studio".to_string()
        } else if workspace.layout.guitar_tab_studio_drawer_active {
            "guitar_tab_studio".to_string()
        } else if workspace.layout.control_room_studio_drawer_active {
            "control_room_studio".to_string()
        } else if workspace.layout.sound_library_studio_drawer_active {
            "sound_library_studio".to_string()
        } else if workspace.layout.expression_map_studio_drawer_active {
            "expression_map_studio".to_string()
        } else if workspace.layout.film_scoring_studio_drawer_active {
            "film_scoring_studio".to_string()
        } else if workspace.layout.tuning_studio_drawer_active {
            "tuning_studio".to_string()
        } else if workspace.layout.spatial_studio_drawer_active {
            "spatial_studio".to_string()
        } else if workspace.layout.instrument_builder_studio_drawer_active {
            "instrument_builder_studio".to_string()
        } else if workspace.layout.adaptive_music_studio_drawer_active {
            "adaptive_music_studio".to_string()
        } else if workspace.layout.preset_browser_active {
            "preset_library".to_string()
        } else if workspace.layout.perf_export_drawer_active {
            "perf_export_hud".to_string()
        } else {
            drawer_tab_slug(workspace.layout.bottom_drawer_tab).to_string()
        };
        summary.bottom_drawer_open = workspace.layout.bottom_drawer_open;
        summary.bottom_drawer_height_px = workspace.layout.bottom_drawer_height_px;
        summary.right_inspector_open = workspace.layout.right_inspector_open;
        summary.dsp_load_percent = telemetry.dsp_load_percent;
        summary.xrun_count = telemetry.xrun_count;
        summary.swap_deferred_count = telemetry.swap_deferred_count;
        summary.track_meter_count = telemetry.track_meters.len();
        summary.bus_meter_count = telemetry.bus_meters.len();
        summary.export_integrated_lufs = detailed_export.map(|r| r.integrated_lufs);
        summary.export_peak_dbfs = detailed_export.map(|r| r.core.peak_dbfs);
        summary.export_true_peak_dbtp = detailed_export.map(|r| r.true_peak_dbtp);
        let export_summary = workspace.last_export_summary.or_else(|| {
            detailed_export.map(|r| {
                ExportAcousticSummary::from_detailed_report_with_policy(
                    r,
                    &AcousticGatePolicy::clean_mix(),
                )
            })
        });
        summary.export_loudness_badge = export_summary
            .as_ref()
            .map(ExportAcousticSummary::format_compact_loudness);
        summary.export_gate_passed = export_summary
            .as_ref()
            .map(|s| s.gate_status == GateVerdictStatus::Pass);
        summary.export_toast_detail = workspace
            .layout
            .toast_notice
            .as_ref()
            .and_then(|t| t.detail.clone());
        summary.collab_preview_active = collab.preview_active;
        summary.collab_active_slot = collab.active_slot.map(|slot| match slot {
            PreviewSlot::BaselineA => "baseline_a".to_string(),
            PreviewSlot::CandidateB => "candidate_b".to_string(),
        });
        summary.collab_pending_changes = collab.pending_changes;
        summary.collab_diff_summary = collab.diff_summary_text.clone();
        if let Some(overlay) = &workspace.diff_overlay {
            summary.diff_ghost_active = true;
            summary.diff_ghost_param_count = overlay.param_overlays.len();
            summary.diff_ghost_clip_count = overlay.clip_overlays.len();
            summary.diff_ghost_note_count = overlay.note_overlays.len();
        }
        summary.automation_overlay_visible = workspace.timeline.automation.visible;
        summary.automation_lane_count = project.automation_lanes.len();
        summary.automation_point_count = project
            .automation_lanes
            .values()
            .map(|lane| lane.points.len())
            .sum();
        summary.recovery_banner_visible = workspace.recovery_candidate.is_some();
        if let Some(a2p) = &workspace.audio_to_patch {
            summary.audio_to_patch_stage = Some(stage_slug(a2p.stage).to_string());
            summary.audio_to_patch_preview_mode =
                Some(preview_mode_slug(a2p.preview_mode).to_string());
            summary.audio_to_patch_candidate_count = a2p.candidates.len();
            summary.audio_to_patch_best_confidence =
                a2p.best_candidate.as_ref().map(|c| c.confidence);
        }
        summary.midi_input_drained_count = midi_input_drained_count;
        summary.audio_asset_count = project.audio_assets.len();
        summary.audio_clip_count = project
            .tracks
            .values()
            .map(|track| track.audio_clips.len())
            .sum();
        summary.waveform_cache_count = workspace.waveform_peaks.len();
        if let Some(midi_rec) = &workspace.midi_recording {
            summary.midi_recording_active = midi_rec.is_recording();
            summary.midi_recorded_note_count = midi_rec.recorded_note_count;
            summary.midi_active_port_name = midi_rec
                .active_port
                .as_ref()
                .map(|port| port.name.as_str().to_string());
        }
        if let Some(automix) = &workspace.automix {
            summary.automix_stage = Some(automix_stage_slug(automix.stage).to_string());
            summary.automix_masking_count = automix
                .best_candidate
                .as_ref()
                .map(|c| c.masking_findings.len())
                .unwrap_or_else(|| automix.baseline_masking_findings.len());
        }
        summary.text_input_focused = workspace.text_input_focus.is_text_input_focused();
        summary.active_text_input_field =
            workspace
                .text_input_focus
                .active_field_kind()
                .map(|kind| match kind {
                    TextInputFieldKind::ProjectTitle => "project_title".to_string(),
                    TextInputFieldKind::TrackRename => "track_rename".to_string(),
                    TextInputFieldKind::AutomationValueInput => "automation_value".to_string(),
                    TextInputFieldKind::SearchFilter => "search_filter".to_string(),
                    TextInputFieldKind::ParamNumericInput => "param_numeric".to_string(),
                });
        summary.tempo_track_expanded = workspace.tempo_track.expanded;
        summary.tempo_point_count = project
            .tempo_map
            .as_ref()
            .map_or(1, |m| m.tempo_points.len());
        summary.time_signature_count = project
            .tempo_map
            .as_ref()
            .map_or(1, |m| m.time_signature_points.len());
        summary.tempo_stretch_mode = match workspace.tempo_track.selected_stretch_mode {
            AudioStretchMode::Off => "off".to_string(),
            AudioStretchMode::Wsola => "wsola".to_string(),
            AudioStretchMode::TransientPhaseVocoder => "transient_preserve".to_string(),
        };
        summary.project_bundle_unsaved = workspace.project_bundle.has_unsaved_changes;
        summary.project_bundle_asset_count = workspace.project_bundle.bundled_asset_count;
        summary.project_bundle_missing_asset_count = workspace.project_bundle.missing_asset_count;
        summary.audio_record_state = workspace.audio_record_state.state_name().to_string();
        summary.audio_input_device_count = workspace.audio_input_devices.len();
        summary.selected_audio_input_id = workspace.selected_audio_input_id.clone();
        summary.midi_hotplug_last_message = workspace
            .last_midi_hotplug
            .as_ref()
            .map(|notice| notice.message.clone());
        summary.frozen_track_count = project
            .tracks
            .values()
            .filter(|t| {
                matches!(
                    t.freeze_state,
                    unbound_daw_core::freeze::TrackFreezeState::Frozen(_)
                )
            })
            .count();
        summary.write_guard_active = workspace.freeze_ui.write_guard_track_id.is_some();
        summary.bounce_dialog_open = workspace.freeze_ui.bounce_dialog.is_some();
        summary.stem_telemetry_count = workspace.freeze_ui.stem_reports.len();
        summary.recommended_freeze_count = workspace
            .freeze_ui
            .stem_reports
            .iter()
            .filter(|r| r.freeze_recommended)
            .count();
        summary.expr_active_lane = match workspace.piano_roll_expr.active_lane {
            crate::views::piano_roll_expr::ExpressionLaneKind::Velocity => "velocity".to_string(),
            crate::views::piano_roll_expr::ExpressionLaneKind::ModWheel => "mod_wheel".to_string(),
            crate::views::piano_roll_expr::ExpressionLaneKind::Expression => {
                "expression".to_string()
            }
            crate::views::piano_roll_expr::ExpressionLaneKind::PitchBend => {
                "pitch_bend".to_string()
            }
        };
        summary.expr_scale_snap = workspace.piano_roll_expr.scale.snap_enabled;
        summary.expr_last_status = workspace.piano_roll_expr.last_status.clone();
        summary.elastic_snap_to_grid = workspace.timeline_elastic.snap_to_grid;
        summary.elastic_last_status = workspace.timeline_elastic.last_status.clone();
        summary.sampler_mode = match workspace.sampler_matrix.mode {
            crate::views::sampler_matrix::SamplerMatrixMode::MultiSampler => {
                "multi_sampler".to_string()
            }
            crate::views::sampler_matrix::SamplerMatrixMode::DrumPad16 => "drum_pad_16".to_string(),
        };
        summary.sampler_zone_count = workspace.sampler_matrix.zones.len();
        summary.sampler_last_triggered_zone = workspace.sampler_matrix.last_triggered_zone_id;
        summary.mastering_preset = match workspace.mastering_rack.active_preset {
            crate::views::mastering_rack::MasteringPresetKind::StreamingBalanced => {
                "streaming_balanced".to_string()
            }
            crate::views::mastering_rack::MasteringPresetKind::WarmTape => "warm_tape".to_string(),
            crate::views::mastering_rack::MasteringPresetKind::HighDynamicAcoustic => {
                "high_dynamic_acoustic".to_string()
            }
        };
        summary.mastering_sidechain_source_id = workspace.mastering_rack.sidechain.source_id;
        for (i, slot) in workspace.mastering_rack.macros.iter().enumerate() {
            if i < 8 {
                summary.mastering_macro_values[i] = slot.value;
            }
        }
        summary.preset_count = workspace.preset_browser.preset_count();
        summary.active_preset_id = workspace.preset_browser.selected_preset_id.clone();
        summary.group_bus_count = project
            .buses
            .values()
            .filter(|b| b.kind == BusKind::Group)
            .count();
        summary.hardware_prefs_open = workspace.layout.hardware_prefs_open;
        summary.hardware_output_device_id = Some(
            workspace
                .hardware_prefs
                .snapshot
                .config
                .audio
                .output_device_id
                .clone(),
        );
        summary.hardware_sample_rate_hz = workspace
            .hardware_prefs
            .snapshot
            .config
            .audio
            .sample_rate
            .as_hz();
        summary.hardware_buffer_frames = workspace
            .hardware_prefs
            .snapshot
            .config
            .audio
            .buffer_frames
            .as_frames();
        summary.project_archive_open = workspace.layout.project_archive_open;
        summary.project_archive_tab = match workspace.project_archive.active_tab {
            crate::views::project_archive::ArchiveDialogTab::ArchiveConfirm => {
                "confirm".to_string()
            }
            crate::views::project_archive::ArchiveDialogTab::MetadataEditor => {
                "metadata".to_string()
            }
            crate::views::project_archive::ArchiveDialogTab::MissingAssetRelocator => {
                "relocator".to_string()
            }
        };
        summary.project_archive_missing_count = workspace.project_archive.missing_rows.len();
        summary.streaming_delivery_open = workspace.layout.streaming_delivery_open;
        summary.streaming_delivery_certificate_passed = workspace
            .streaming_delivery
            .certificate_preview
            .as_ref()
            .map(|c| c.all_passed);
        summary.collab_proposal_review_open = workspace.layout.collab_proposal_review_open;
        summary.collab_proposal_count = workspace.collab_proposal_review.proposals.len();
        summary.collab_proposal_active_slot = match workspace.collab_proposal_review.active_slot {
            crate::views::collab_proposal_review::AuditionSlot::Baseline => "baseline".to_string(),
            crate::views::collab_proposal_review::AuditionSlot::ProposalA => {
                "proposal_a".to_string()
            }
            crate::views::collab_proposal_review::AuditionSlot::ProposalB => {
                "proposal_b".to_string()
            }
            crate::views::collab_proposal_review::AuditionSlot::ProposalC => {
                "proposal_c".to_string()
            }
        };
        summary
    }
}
