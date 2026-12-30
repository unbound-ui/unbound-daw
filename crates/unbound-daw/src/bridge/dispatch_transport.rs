use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use unbound_daw_core::acoustic::ExportAcousticSummary;
use unbound_daw_core::audio_clip::WaveformPeaks;
use unbound_daw_core::audio_record::{AudioInputDeviceInfo, AudioRecordState, MidiHotplugEvent};
use unbound_daw_core::audio_to_patch::{
    AudioToPatchPreviewMode, AudioToPatchSessionSnapshot, ReferenceAudioMeta,
};
use unbound_daw_core::automix::AutoMixSessionSnapshot;
use unbound_daw_core::autosave::{AutosaveSlotEntry, RecoveryAction, RecoveryCandidate};
use unbound_daw_core::bundle::{LoadedProjectBundle, ProjectBundleManifest};
use unbound_daw_core::bus::{Actor, Command, Transaction};
use unbound_daw_core::diff::DiffOverlaySnapshot;
use unbound_daw_core::id::{AudioAssetId, ClipId, PatchNodeId, TrackId};
use unbound_daw_core::midi_record::{MidiQuantizeGrid, MidiRecordMode, MidiRecordingSnapshot};
use unbound_daw_core::model::Project;
use unbound_daw_core::preview::PreviewSlot;
use unbound_daw_core::tempo_map::{AudioStretchMode, StretchRatioMilli};
use unbound_daw_core::tempo_ops::{TempoWriteOp, TimeSignatureWriteOp};
use unbound_daw_dsp::{AcousticReport, DetailedAcousticReport, DspNodeDescriptor};

use crate::bridge::ShellEngineBridge;
use crate::bridge::audio_backend::build_workspace_telemetry;
use crate::bridge::audio_clips::AudioClipImportResult;
use crate::bridge::types::{
    BounceInPlaceUiRequest, BridgeError, CollabStatusSummary, EngineSnapshot,
    FreezeTrackUiSnapshot, SmfExportResult, SmfImportResult, StemTelemetryUiSummary,
    UiEngineBridge, UiEngineCommand,
};
use crate::views::meters::WorkspaceTelemetry;

impl UiEngineBridge for ShellEngineBridge {
    fn snapshot(&self) -> EngineSnapshot {
        self.build_snapshot()
    }

    fn active_project(&self) -> Arc<Project> {
        self.host.active_audio_snapshot()
    }

    fn workspace_telemetry(&self) -> WorkspaceTelemetry {
        build_workspace_telemetry(self.last_audio_snapshot)
    }

    fn dispatch_transaction(&mut self, tx: Transaction) -> Result<EngineSnapshot, BridgeError> {
        self.dispatch_transaction_impl(tx)
    }

    fn collab_status(&self) -> CollabStatusSummary {
        self.build_collab_status()
    }

    fn diff_overlay_snapshot(&self) -> Option<DiffOverlaySnapshot> {
        self.build_diff_overlay()
    }

    fn collab_begin_preview(
        &mut self,
        label: &str,
        commands: Vec<Command>,
    ) -> Result<CollabStatusSummary, BridgeError> {
        self.collab_begin_preview_impl(label, commands)
    }

    fn collab_switch_preview_slot(
        &mut self,
        slot: PreviewSlot,
    ) -> Result<CollabStatusSummary, BridgeError> {
        self.collab_switch_preview_slot_impl(slot)
    }

    fn collab_commit_preview(&mut self) -> Result<CollabStatusSummary, BridgeError> {
        self.collab_commit_preview_impl()
    }

    fn collab_discard_preview(&mut self) -> Result<CollabStatusSummary, BridgeError> {
        self.collab_discard_preview_impl()
    }

    fn collab_rollback_to_revision(
        &mut self,
        target_revision: u64,
    ) -> Result<CollabStatusSummary, BridgeError> {
        self.collab_rollback_to_revision_impl(target_revision)
    }

    fn last_export_report(&self) -> Option<AcousticReport> {
        self.last_export_report
    }

    fn last_detailed_export_report(&self) -> Option<DetailedAcousticReport> {
        self.last_detailed_export_report
    }

    fn active_track_node_descriptors(&self) -> Vec<(PatchNodeId, String, bool, DspNodeDescriptor)> {
        self.active_track_node_descriptors_impl()
    }

    fn dispatch(&mut self, command: UiEngineCommand) -> Result<EngineSnapshot, BridgeError> {
        self.dispatch_command_impl(command)
    }

    fn poll(&mut self, dt_secs: f32) -> EngineSnapshot {
        let snapshot = self.poll_audio_tick(dt_secs);
        self.update_acoustic_telemetry(&snapshot);
        snapshot
    }

    fn export_smf(
        &mut self,
        output_dir: &Path,
        file_name: &str,
    ) -> Result<SmfExportResult, BridgeError> {
        self.export_smf_impl(output_dir, file_name)
    }

    fn import_smf(&mut self, path: &Path) -> Result<SmfImportResult, BridgeError> {
        self.import_smf_impl(path)
    }

    fn autosave_dir(&self) -> PathBuf {
        self.autosave_dir.clone()
    }

    fn set_autosave_dir(&mut self, dir: PathBuf) {
        self.m4.snapshot_dir = dir.join("m4_snapshots");
        self.autosave_dir = dir;
    }

    fn write_autosave_snapshot(&mut self) -> Result<AutosaveSlotEntry, BridgeError> {
        self.write_autosave_snapshot_impl()
    }

    fn mark_autosave_clean_shutdown(&mut self) -> Result<(), BridgeError> {
        self.mark_autosave_clean_shutdown_impl()
    }

    fn detect_startup_recovery(&self) -> Option<RecoveryCandidate> {
        self.detect_startup_recovery_impl()
    }

    fn apply_startup_recovery(
        &mut self,
        action: RecoveryAction,
    ) -> Result<Option<EngineSnapshot>, BridgeError> {
        self.apply_startup_recovery_impl(action)
    }

    fn push_midi_input_bytes(&mut self, bytes: [u8; 3]) -> Result<usize, BridgeError> {
        self.push_midi_input_bytes_impl(bytes)
    }

    fn midi_input_drained_count(&self) -> u64 {
        self.midi_drained_count
    }

    fn import_reference_wav_path(
        &mut self,
        path: &Path,
    ) -> Result<ReferenceAudioMeta, BridgeError> {
        self.import_reference_wav_path_impl(path)
    }

    fn imported_reference_audio(&self) -> Option<ReferenceAudioMeta> {
        self.reference_audio_meta.clone()
    }

    fn audio_to_patch_snapshot(&self) -> Option<AudioToPatchSessionSnapshot> {
        self.host.active_audio_to_patch_snapshot()
    }

    fn audio_to_patch_start(
        &mut self,
        track_id: TrackId,
        reference_path: Option<PathBuf>,
        max_iterations: usize,
        run_immediately: bool,
    ) -> Result<AudioToPatchSessionSnapshot, BridgeError> {
        self.audio_to_patch_start_impl(track_id, reference_path, max_iterations, run_immediately)
    }

    fn audio_to_patch_step(
        &mut self,
        max_steps: usize,
    ) -> Result<Option<AudioToPatchSessionSnapshot>, BridgeError> {
        self.audio_to_patch_step_impl(max_steps)
    }

    fn audio_to_patch_preview(
        &mut self,
        mode: AudioToPatchPreviewMode,
        candidate_index: Option<usize>,
    ) -> Result<AudioToPatchSessionSnapshot, BridgeError> {
        self.audio_to_patch_preview_impl(mode, candidate_index)
    }

    fn audio_to_patch_apply(
        &mut self,
        candidate_index: Option<usize>,
    ) -> Result<EngineSnapshot, BridgeError> {
        self.audio_to_patch_apply_impl(candidate_index)
    }

    fn audio_to_patch_rollback(&mut self) -> Result<EngineSnapshot, BridgeError> {
        self.audio_to_patch_rollback_impl()
    }

    fn waveform_peaks(&self) -> BTreeMap<AudioAssetId, WaveformPeaks> {
        self.waveform_peaks.clone()
    }

    fn import_audio_clip_wav(
        &mut self,
        track_id: TrackId,
        path: &Path,
        start_tick: u64,
    ) -> Result<AudioClipImportResult, BridgeError> {
        self.import_audio_clip_wav_impl(track_id, path, start_tick)
    }

    fn midi_recording_snapshot(&self) -> MidiRecordingSnapshot {
        self.midi_recording_snapshot_impl()
    }

    fn cycle_midi_input_port(&mut self) -> MidiRecordingSnapshot {
        self.cycle_midi_input_port_impl()
    }

    fn set_midi_record_mode(&mut self, mode: MidiRecordMode) -> MidiRecordingSnapshot {
        self.set_midi_record_mode_impl(mode)
    }

    fn set_midi_record_quantize(&mut self, grid: MidiQuantizeGrid) -> MidiRecordingSnapshot {
        self.set_midi_record_quantize_impl(grid)
    }

    fn toggle_midi_record(
        &mut self,
        track_id: TrackId,
    ) -> Result<MidiRecordingSnapshot, BridgeError> {
        self.toggle_midi_record_impl(track_id)
    }

    fn inject_midi_loopback_note(
        &mut self,
        track_id: TrackId,
        pitch: u8,
        velocity: u8,
        start_tick: u64,
        duration_ticks: u64,
    ) -> Result<MidiRecordingSnapshot, BridgeError> {
        self.inject_midi_loopback_note_impl(track_id, pitch, velocity, start_tick, duration_ticks)
    }

    fn automix_snapshot(&self) -> Option<AutoMixSessionSnapshot> {
        self.host.active_automix_snapshot()
    }

    fn automix_start(
        &mut self,
        target_lufs: Option<f64>,
        max_iterations: usize,
        run_immediately: bool,
    ) -> Result<AutoMixSessionSnapshot, BridgeError> {
        self.automix_start_impl(target_lufs, max_iterations, run_immediately)
    }

    fn automix_step(
        &mut self,
        max_steps: usize,
    ) -> Result<Option<AutoMixSessionSnapshot>, BridgeError> {
        self.automix_step_impl(max_steps)
    }

    fn automix_preview(
        &mut self,
        slot: PreviewSlot,
        candidate_index: Option<usize>,
    ) -> Result<AutoMixSessionSnapshot, BridgeError> {
        self.automix_preview_impl(slot, candidate_index)
    }

    fn automix_apply(
        &mut self,
        candidate_index: Option<usize>,
    ) -> Result<EngineSnapshot, BridgeError> {
        self.automix_apply_impl(candidate_index)
    }

    fn automix_rollback(&mut self) -> Result<EngineSnapshot, BridgeError> {
        self.automix_rollback_impl()
    }

    fn save_project_bundle(
        &mut self,
        path: &Path,
    ) -> Result<(PathBuf, ProjectBundleManifest), BridgeError> {
        self.save_project_bundle_impl(path)
    }

    fn load_project_bundle(&mut self, path: &Path) -> Result<LoadedProjectBundle, BridgeError> {
        self.load_project_bundle_impl(path)
    }

    fn audio_input_devices(&self) -> Vec<AudioInputDeviceInfo> {
        self.audio_input_devices_impl()
    }

    fn selected_audio_input_id(&self) -> Option<String> {
        self.selected_audio_input_id_impl()
    }

    fn cycle_audio_input_device(&mut self) -> (Vec<AudioInputDeviceInfo>, Option<String>) {
        self.cycle_audio_input_device_impl()
    }

    fn audio_record_state(&self) -> AudioRecordState {
        self.audio_record_state_impl()
    }

    fn audio_record_arm(
        &mut self,
        track_id: TrackId,
        monitor_input: bool,
    ) -> Result<AudioRecordState, BridgeError> {
        self.audio_record_arm_impl(track_id, monitor_input)
    }

    fn audio_record_start(&mut self, start_tick: u64) -> Result<AudioRecordState, BridgeError> {
        self.audio_record_start_impl(start_tick)
    }

    fn audio_record_inject_sine(
        &mut self,
        freq_hz: f32,
        frames: usize,
        amplitude: f32,
    ) -> Result<AudioRecordState, BridgeError> {
        self.audio_record_inject_sine_impl(freq_hz, frames, amplitude)
    }

    fn audio_record_stop_and_commit(&mut self) -> Result<AudioRecordState, BridgeError> {
        self.audio_record_stop_and_commit_impl()
    }

    fn audio_record_reset(&mut self) -> AudioRecordState {
        self.audio_record_reset_impl()
    }

    fn poll_midi_hotplug_events(&mut self) -> Vec<MidiHotplugEvent> {
        self.poll_midi_hotplug_events_impl()
    }

    fn simulate_midi_hotplug(
        &mut self,
        action: &str,
        port_id: &str,
        name: &str,
    ) -> Result<Vec<MidiHotplugEvent>, BridgeError> {
        self.simulate_midi_hotplug_impl(action, port_id, name)
    }

    fn apply_tempo_write_op(
        &mut self,
        op: TempoWriteOp,
        actor: Actor,
    ) -> Result<EngineSnapshot, BridgeError> {
        self.apply_tempo_write_op_impl(op, actor)
    }

    fn apply_time_signature_write_op(
        &mut self,
        op: TimeSignatureWriteOp,
        actor: Actor,
    ) -> Result<EngineSnapshot, BridgeError> {
        self.apply_time_signature_write_op_impl(op, actor)
    }

    fn set_audio_clip_stretch_mode(
        &mut self,
        track_id: TrackId,
        clip_id: ClipId,
        mode: AudioStretchMode,
        ratio_milli: Option<StretchRatioMilli>,
        actor: Actor,
    ) -> Result<EngineSnapshot, BridgeError> {
        self.set_audio_clip_stretch_mode_impl(track_id, clip_id, mode, ratio_milli, actor)
    }

    fn last_export_summary(&self) -> Option<ExportAcousticSummary> {
        self.last_export_summary_impl()
    }

    fn freeze_track(&mut self, track_id: TrackId) -> Result<FreezeTrackUiSnapshot, String> {
        self.freeze_track_impl(track_id)
    }

    fn unfreeze_track(&mut self, track_id: TrackId) -> Result<(), String> {
        self.unfreeze_track_impl(track_id)
    }

    fn bounce_track_in_place(&mut self, req: BounceInPlaceUiRequest) -> Result<TrackId, String> {
        self.bounce_track_in_place_impl(req)
    }

    fn analyze_track_stems(&self) -> Vec<StemTelemetryUiSummary> {
        self.analyze_track_stems_impl()
    }

    fn analyze_track_stems_recommended(
        &self,
    ) -> Vec<unbound_daw_core::freeze::StemTelemetryReport> {
        self.analyze_track_stems_recommended_impl()
    }

    fn execute_piano_roll_expr_action(
        &mut self,
        expr_state: &mut crate::views::piano_roll_expr::PianoRollExprState,
        track_id: TrackId,
        clip_id: ClipId,
        selected_notes: &mut std::collections::BTreeSet<unbound_daw_core::id::NoteId>,
        action: crate::views::piano_roll_expr::PianoRollExprAction,
    ) -> Result<bool, BridgeError> {
        self.execute_piano_roll_expr_action_impl(
            expr_state,
            track_id,
            clip_id,
            selected_notes,
            action,
        )
    }

    fn execute_timeline_elastic_action(
        &mut self,
        elastic_state: &mut crate::views::timeline_elastic::TimelineElasticState,
        model: &crate::views::timeline_elastic::ElasticClipOverlayModel,
        action: crate::views::timeline_elastic::TimelineElasticAction,
        invalidation: &mut crate::views::viewmodel::FrameInvalidationTracker,
    ) -> Result<bool, BridgeError> {
        self.execute_timeline_elastic_action_impl(elastic_state, model, action, invalidation)
    }

    fn seed_elastic_demo_clip(
        &mut self,
        track_id: TrackId,
        actor: Actor,
    ) -> Result<EngineSnapshot, BridgeError> {
        self.seed_elastic_demo_clip_impl(track_id, actor)
    }

    fn execute_sampler_matrix_action(
        &mut self,
        sampler_state: &mut crate::views::sampler_matrix::SamplerMatrixViewState,
        action: crate::views::sampler_matrix::SamplerMatrixAction,
    ) -> Result<bool, BridgeError> {
        self.execute_sampler_matrix_action_impl(sampler_state, action)
    }

    fn execute_mastering_rack_action(
        &mut self,
        mastering_state: &mut crate::views::mastering_rack::MasteringRackViewState,
        action: crate::views::mastering_rack::MasteringRackAction,
    ) -> Result<bool, BridgeError> {
        self.execute_mastering_rack_action_impl(mastering_state, action)
    }

    fn load_m3_preset(
        &mut self,
        preset_id: &str,
        mastering_state: &mut crate::views::mastering_rack::MasteringRackViewState,
        sampler_state: &mut crate::views::sampler_matrix::SamplerMatrixViewState,
    ) -> Result<String, BridgeError> {
        self.load_m3_preset_impl(preset_id, mastering_state, sampler_state)
    }

    fn undo_m3(&mut self) -> Result<bool, BridgeError> {
        self.undo_m3_impl()
    }

    fn redo_m3(&mut self) -> Result<bool, BridgeError> {
        self.redo_m3_impl()
    }

    fn m3_state_snapshot(&self) -> crate::bridge::m3_ops::M3BridgeState {
        self.m3_state_snapshot_impl()
    }

    fn run_m3_parity(&self) -> Result<crate::bridge::m3_ops::M3ParityReport, BridgeError> {
        self.run_m3_parity_impl()
    }

    fn m4_sample_telemetry(&mut self, hud: &mut crate::views::perf_export_hud::PerfExportHudState) {
        self.sync_m4_telemetry_to_hud(hud);
    }

    fn m4_reset_xrun_counter(
        &mut self,
        hud: &mut crate::views::perf_export_hud::PerfExportHudState,
    ) {
        self.m4_reset_xrun(hud);
    }

    fn m4_run_perf_bench(
        &mut self,
        hud: &mut crate::views::perf_export_hud::PerfExportHudState,
        block_count: usize,
    ) -> Result<unbound_daw_dsp::perf_bench::PerfBenchReport, BridgeError> {
        self.m4_run_perf_bench_impl(hud, block_count)
    }

    fn m4_execute_delivery_export(
        &mut self,
        output_dir: &std::path::Path,
        hud: &mut crate::views::perf_export_hud::PerfExportHudState,
        request: &crate::views::perf_export_hud::ExportJobRequest,
    ) -> Result<unbound_daw_dsp::delivery_export::DeliveryExportReport, BridgeError> {
        self.m4_execute_delivery_export_impl(output_dir, hud, request)
    }

    fn m4_create_snapshot(
        &mut self,
        hud: &mut crate::views::perf_export_hud::PerfExportHudState,
    ) -> Result<u64, BridgeError> {
        self.m4_create_snapshot_impl(hud)
    }

    fn m4_recover_snapshot(
        &mut self,
        hud: &mut crate::views::perf_export_hud::PerfExportHudState,
    ) -> Result<String, BridgeError> {
        self.m4_recover_snapshot_impl(hud)
    }

    fn m4_dispatch_mcp_tool(
        &mut self,
        name: &str,
        arguments: serde_json::Value,
    ) -> Result<serde_json::Value, BridgeError> {
        unbound_daw_mcp::tools::dispatch_tool(&mut self.host, name, arguments)
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))
    }

    fn m4_snapshot_count(&self) -> usize {
        self.m4.snapshot_count
    }

    fn latest_acoustic_frame(
        &self,
    ) -> crate::views::visualizers::telemetry_feed::RealtimeAcousticFrame {
        self.latest_acoustic_frame
    }

    fn channel_gr_telemetry(&self) -> BTreeMap<TrackId, crate::views::mixer::ChannelGrTelemetry> {
        let project = self.host.active_audio_snapshot();
        let telemetry = build_workspace_telemetry(self.last_audio_snapshot);
        let mut map = BTreeMap::new();
        for (&tid, track) in &project.tracks {
            let (present, bypassed) = crate::views::mixer::detect_track_compressor_state(track);
            let meter = telemetry.track_meter(tid.get());
            let peak = meter.peak_l.max(meter.peak_r);
            let gr_db = if present && !bypassed && peak > 0.25 {
                -((peak - 0.25) * 18.0).clamp(0.0, 24.0)
            } else {
                0.0
            };
            map.insert(
                tid,
                crate::views::mixer::ChannelGrTelemetry::from_sample(gr_db, present, bypassed),
            );
        }
        map
    }

    fn master_gr_telemetry(&self) -> crate::views::mixer::ChannelGrTelemetry {
        let peak = self
            .last_audio_snapshot
            .peak_l
            .max(self.last_audio_snapshot.peak_r);
        let gr_db = if peak > 0.3 {
            -((peak - 0.3) * 16.0).clamp(0.0, 24.0)
        } else {
            0.0
        };
        crate::views::mixer::ChannelGrTelemetry::from_sample(gr_db, true, false)
    }

    fn execute_piano_roll_compose_action(
        &mut self,
        compose: &mut crate::views::piano_roll_compose::PianoRollComposeState,
        track_id: TrackId,
        clip_id: ClipId,
        selected_notes: &std::collections::BTreeSet<unbound_daw_core::id::NoteId>,
        action: &crate::views::piano_roll_compose::PianoRollComposeAction,
    ) -> Result<crate::views::piano_roll_compose::ComposeActionOutcome, BridgeError> {
        let registry = unbound_daw_dsp::DspNodeRegistry::new();
        let outcome = compose.apply_action(
            action,
            self.host.bus_mut(),
            &registry,
            track_id,
            clip_id,
            selected_notes,
        )?;
        if outcome.committed.is_some() {
            self.sync_after_mutation(true, false)?;
        }
        Ok(outcome)
    }

    fn execute_piano_roll_lanes_action(
        &mut self,
        lanes: &mut crate::views::piano_roll_lanes::MultiChannelExprState,
        track_id: TrackId,
        clip_id: ClipId,
        selected_notes: &std::collections::BTreeSet<unbound_daw_core::id::NoteId>,
        action: &crate::views::piano_roll_lanes::PianoRollLanesAction,
    ) -> Result<bool, BridgeError> {
        let registry = unbound_daw_dsp::DspNodeRegistry::new();
        let changed = lanes.execute_action_on_bus(
            self.host.bus_mut(),
            &registry,
            track_id,
            clip_id,
            selected_notes,
            action,
        )?;
        if changed {
            self.sync_after_mutation(true, false)?;
        }
        Ok(changed)
    }

    fn load_generated_project(&mut self, project: Project) -> Result<EngineSnapshot, BridgeError> {
        let allocator = project.id_allocator.clone();
        let history = unbound_daw_core::bus::HistoryConfig::new(128)?;
        let next_host = unbound_daw_mcp::McpSessionHost::from_project(project, history)?;
        self.host = next_host;
        self.allocator = allocator;
        self.active_track_index = 0;
        self.last_collab_diff = None;
        self.sync_after_mutation(true, true)?;
        Ok(self.build_snapshot())
    }

    fn m6_dispatch_command(
        &mut self,
        label: &str,
        command: Command,
    ) -> Result<EngineSnapshot, BridgeError> {
        self.m6_dispatch_command_impl(label, command)
    }

    fn m6_send_rt_command(
        &mut self,
        command: unbound_daw_audio::EngineCommand,
    ) -> Result<unbound_daw_audio::M6EngineTelemetry, BridgeError> {
        self.m6_send_rt_command_impl(command)
    }

    fn m6_telemetry(&mut self) -> unbound_daw_audio::M6EngineTelemetry {
        self.m6_telemetry_impl()
    }

    fn m6_print_midi_fx_to_clip(
        &mut self,
        track_id: TrackId,
        source_clip_id: Option<ClipId>,
        bypass_rack_after_print: bool,
    ) -> Result<EngineSnapshot, BridgeError> {
        self.m6_print_midi_fx_to_clip_impl(track_id, source_clip_id, bypass_rack_after_print)
    }

    fn m6_auto_slice_clip(
        &mut self,
        track_id: TrackId,
        clip_id: unbound_daw_core::id::AudioClipId,
        mode: unbound_daw_core::audio_slicing::SliceMode,
        zero_crossing_snap: bool,
    ) -> Result<unbound_daw_core::audio_slicing::AudioSlicePlan, BridgeError> {
        self.m6_auto_slice_clip_impl(track_id, clip_id, mode, zero_crossing_snap)
    }

    fn m6_slice_audio_to_drum_pad(
        &mut self,
        source_track_id: TrackId,
        source_clip_id: unbound_daw_core::id::AudioClipId,
        target_track_id: TrackId,
        mode: unbound_daw_core::audio_slicing::SliceMode,
        zero_crossing_snap: bool,
        base_midi_key: u8,
    ) -> Result<EngineSnapshot, BridgeError> {
        self.m6_slice_audio_to_drum_pad_impl(
            source_track_id,
            source_clip_id,
            target_track_id,
            mode,
            zero_crossing_snap,
            base_midi_key,
        )
    }

    fn m6_sync_step_sequencer_view(
        &mut self,
        track_id: TrackId,
        view: &crate::views::step_sequencer::StepSequencerViewState,
    ) -> Result<
        (
            unbound_daw_core::step_sequencer::StepPatternId,
            EngineSnapshot,
        ),
        BridgeError,
    > {
        self.m6_sync_step_sequencer_view_impl(track_id, view)
    }

    fn m6_bake_step_sequencer_view(
        &mut self,
        track_id: TrackId,
        view: &crate::views::step_sequencer::StepSequencerViewState,
        start_tick: u64,
        target_bars: u32,
    ) -> Result<EngineSnapshot, BridgeError> {
        self.m6_bake_step_sequencer_view_impl(track_id, view, start_tick, target_bars)
    }

    fn hardware_prefs_snapshot(
        &self,
    ) -> Option<unbound_daw_audio::hardware_prefs::HardwarePrefsSnapshot> {
        Some(self.hardware_prefs.snapshot(0))
    }

    fn execute_hardware_prefs_ctl(
        &mut self,
        name: &str,
        params: &serde_json::Value,
    ) -> Result<serde_json::Value, BridgeError> {
        let was_playing = self
            .pending_transport_playing
            .unwrap_or(self.last_audio_snapshot.is_playing);
        let transport = unbound_daw_audio::hardware_prefs::TransportStateSnapshot {
            playing: was_playing,
            loop_enabled: self.loop_enabled,
            playhead_frame: self.last_audio_snapshot.playhead_frame,
        };
        let result = self
            .hardware_prefs
            .execute_control_command(name, params, transport, 0)?;
        let target_sr = self
            .hardware_prefs
            .snapshot(0)
            .config
            .audio
            .sample_rate
            .as_hz();
        if target_sr != self.sample_rate.get()
            && let Ok(next_sr) = unbound_daw_core::timebase::SampleRate::new(target_sr)
            && let Ok(initialized) =
                crate::bridge::audio_backend::init_audio_engine(self.audio_output_mode, next_sr)
        {
            self.sample_rate = initialized.sample_rate;
            self.controller = initialized.controller;
            self.backend = initialized.backend;
            self.acoustic_analyzer =
                crate::views::visualizers::telemetry_feed::AcousticTelemetryAnalyzer::new(
                    self.sample_rate.get(),
                );
            let _ = self.sync_after_mutation(true, true);
        }
        Ok(result)
    }

    fn project_archive_metadata(
        &self,
    ) -> Result<unbound_daw_core::project_archive::ProjectArchiveMetadata, BridgeError> {
        ShellEngineBridge::project_archive_metadata(self)
    }

    fn update_project_archive_metadata(
        &mut self,
        metadata: &unbound_daw_core::project_archive::ProjectArchiveMetadata,
    ) -> Result<unbound_daw_core::project_archive::ProjectArchiveMetadata, BridgeError> {
        ShellEngineBridge::update_project_archive_metadata(self, metadata)
    }

    fn collect_all_and_save_archive(
        &mut self,
        path: &std::path::Path,
        options: &unbound_daw_core::project_archive::ArchiveOptions,
    ) -> Result<crate::bridge::project_archive::BridgeArchiveSaveResult, BridgeError> {
        ShellEngineBridge::collect_all_and_save_archive(self, path, options)
    }

    fn load_project_archive(
        &mut self,
        path: &std::path::Path,
        lenient: bool,
    ) -> Result<crate::bridge::project_archive::BridgeArchiveLoadResult, BridgeError> {
        ShellEngineBridge::load_project_archive(self, path, lenient)
    }

    fn scan_missing_asset_candidates(
        &self,
        missing: &[unbound_daw_core::project_archive::MissingAssetDescriptor],
        search_dirs: &[std::path::PathBuf],
    ) -> Result<unbound_daw_core::project_archive::RelocationScanReport, BridgeError> {
        ShellEngineBridge::scan_missing_asset_candidates(self, missing, search_dirs)
    }

    fn apply_missing_asset_relocations(
        &mut self,
        missing: &[unbound_daw_core::project_archive::MissingAssetDescriptor],
        scan_report: Option<&unbound_daw_core::project_archive::RelocationScanReport>,
        resolutions: &BTreeMap<
            AudioAssetId,
            unbound_daw_core::project_archive::RelocationResolution,
        >,
    ) -> Result<unbound_daw_core::project_archive::RelocationApplyReport, BridgeError> {
        ShellEngineBridge::apply_missing_asset_relocations(self, missing, scan_report, resolutions)
    }

    fn modular_patch_load(
        &self,
    ) -> Result<Option<unbound_daw_core::modular_patch_graph::ModularPatch>, BridgeError> {
        self.modular_patch_load_impl()
    }

    fn modular_commit_patch(
        &mut self,
        label: &str,
        patch: Option<unbound_daw_core::modular_patch_graph::ModularPatch>,
    ) -> Result<EngineSnapshot, BridgeError> {
        self.modular_commit_patch_impl(label, patch)
    }

    fn modular_set_macro_rt(
        &mut self,
        slot: u8,
        value: f32,
    ) -> Result<unbound_daw_audio::ModularEngineTelemetry, BridgeError> {
        self.modular_set_macro_rt_impl(slot, value)
    }

    fn modular_telemetry(&mut self) -> unbound_daw_audio::ModularEngineTelemetry {
        self.modular_telemetry_impl()
    }

    fn modular_health_check(
        &self,
    ) -> unbound_daw_core::modular_patch_graph::ModularExtensionHealth {
        self.modular_health_check_impl()
    }

    fn spatial_reverb_load(
        &self,
    ) -> Result<
        Option<unbound_daw_core::spatial_reverb_model::SpatialReverbProjectState>,
        BridgeError,
    > {
        self.spatial_reverb_load_impl()
    }

    fn spatial_reverb_commit(
        &mut self,
        label: &str,
        state: Option<unbound_daw_core::spatial_reverb_model::SpatialReverbProjectState>,
    ) -> Result<EngineSnapshot, BridgeError> {
        self.spatial_reverb_commit_impl(label, state)
    }

    fn spatial_reverb_update_tail_rt(
        &mut self,
        params: unbound_daw_dsp::SpatialReverbRtParams,
    ) -> Result<unbound_daw_audio::SpatialReverbEngineTelemetry, BridgeError> {
        self.spatial_reverb_update_tail_rt_impl(params)
    }

    fn spatial_reverb_telemetry(&mut self) -> unbound_daw_audio::SpatialReverbEngineTelemetry {
        self.spatial_reverb_telemetry_impl()
    }

    fn spatial_reverb_health_check(
        &self,
    ) -> unbound_daw_core::spatial_reverb_model::SpatialReverbExtensionHealth {
        self.spatial_reverb_health_check_impl()
    }

    fn multiband_saturator_load(
        &self,
    ) -> Result<
        Option<unbound_daw_core::multiband_saturator_model::SaturatorStudioState>,
        BridgeError,
    > {
        self.multiband_saturator_load_impl()
    }

    fn multiband_saturator_commit(
        &mut self,
        label: &str,
        state: Option<unbound_daw_core::multiband_saturator_model::SaturatorStudioState>,
    ) -> Result<EngineSnapshot, BridgeError> {
        self.multiband_saturator_commit_impl(label, state)
    }

    fn multiband_saturator_health_check(
        &self,
    ) -> unbound_daw_core::multiband_saturator_bridge::SaturatorExtensionHealth {
        self.multiband_saturator_health_check_impl()
    }

    fn multiband_saturator_undo(&mut self) -> Result<EngineSnapshot, BridgeError> {
        self.multiband_saturator_undo_impl()
    }

    fn multiband_saturator_redo(&mut self) -> Result<EngineSnapshot, BridgeError> {
        self.multiband_saturator_redo_impl()
    }

    fn acoustic_drum_studio_load(
        &self,
    ) -> Result<Option<unbound_daw_core::acoustic_drum_model::AcousticDrumStudioState>, BridgeError>
    {
        self.acoustic_drum_studio_load_impl()
    }

    fn acoustic_drum_studio_commit(
        &mut self,
        label: &str,
        state: Option<unbound_daw_core::acoustic_drum_model::AcousticDrumStudioState>,
    ) -> Result<EngineSnapshot, BridgeError> {
        self.acoustic_drum_studio_commit_impl(label, state)
    }

    fn acoustic_drum_studio_health_check(
        &self,
    ) -> unbound_daw_core::acoustic_drum_studio_bridge::AcousticDrumExtensionHealth {
        self.acoustic_drum_studio_health_check_impl()
    }

    fn acoustic_drum_studio_undo(&mut self) -> Result<EngineSnapshot, BridgeError> {
        self.acoustic_drum_studio_undo_impl()
    }

    fn acoustic_drum_studio_redo(&mut self) -> Result<EngineSnapshot, BridgeError> {
        self.acoustic_drum_studio_redo_impl()
    }

    fn guitar_tab_studio_load(
        &self,
    ) -> Result<
        Option<unbound_daw_core::guitar_fretboard_model::GuitarTabStudioProjectState>,
        BridgeError,
    > {
        self.guitar_tab_studio_load_impl()
    }

    fn guitar_tab_studio_commit(
        &mut self,
        label: &str,
        state: Option<unbound_daw_core::guitar_fretboard_model::GuitarTabStudioProjectState>,
    ) -> Result<EngineSnapshot, BridgeError> {
        self.guitar_tab_studio_commit_impl(label, state)
    }

    fn guitar_tab_studio_health_check(
        &self,
    ) -> unbound_daw_core::guitar_tab_studio_bridge::GuitarTabExtensionHealth {
        self.guitar_tab_studio_health_check_impl()
    }

    fn guitar_tab_studio_undo(&mut self) -> Result<EngineSnapshot, BridgeError> {
        self.guitar_tab_studio_undo_impl()
    }

    fn guitar_tab_studio_redo(&mut self) -> Result<EngineSnapshot, BridgeError> {
        self.guitar_tab_studio_redo_impl()
    }

    fn expression_map_studio_load(
        &self,
    ) -> Result<
        Option<unbound_daw_core::expression_map_model::ExpressionMapsStudioState>,
        BridgeError,
    > {
        self.expression_map_studio_load_impl()
    }

    fn expression_map_studio_commit(
        &mut self,
        label: &str,
        state: Option<unbound_daw_core::expression_map_model::ExpressionMapsStudioState>,
    ) -> Result<EngineSnapshot, BridgeError> {
        self.expression_map_studio_commit_impl(label, state)
    }

    fn expression_map_studio_health_check(
        &self,
    ) -> unbound_daw_core::expression_map_studio_bridge::ExpressionMapExtensionHealth {
        self.expression_map_studio_health_check_impl()
    }

    fn expression_map_studio_undo(&mut self) -> Result<EngineSnapshot, BridgeError> {
        self.expression_map_studio_undo_impl()
    }

    fn expression_map_studio_redo(&mut self) -> Result<EngineSnapshot, BridgeError> {
        self.expression_map_studio_redo_impl()
    }

    fn film_scoring_studio_load(
        &self,
    ) -> Result<
        Option<unbound_daw_core::film_scoring_studio_bridge::FilmScoringStudioState>,
        BridgeError,
    > {
        self.film_scoring_studio_load_impl()
    }

    fn film_scoring_studio_commit(
        &mut self,
        label: &str,
        state: Option<unbound_daw_core::film_scoring_studio_bridge::FilmScoringStudioState>,
    ) -> Result<EngineSnapshot, BridgeError> {
        self.film_scoring_studio_commit_impl(label, state)
    }

    fn film_scoring_studio_health_check(
        &self,
    ) -> unbound_daw_core::film_scoring_studio_bridge::FilmScoringExtensionHealth {
        self.film_scoring_studio_health_check_impl()
    }

    fn film_scoring_studio_undo(&mut self) -> Result<EngineSnapshot, BridgeError> {
        self.film_scoring_studio_undo_impl()
    }

    fn film_scoring_studio_redo(&mut self) -> Result<EngineSnapshot, BridgeError> {
        self.film_scoring_studio_redo_impl()
    }

    fn harmony_studio_load(
        &self,
    ) -> Result<Option<unbound_daw_core::harmony_assistant::HarmonyAssistantState>, BridgeError>
    {
        self.harmony_studio_load_impl()
    }

    fn harmony_studio_commit(
        &mut self,
        label: &str,
        state: Option<unbound_daw_core::harmony_assistant::HarmonyAssistantState>,
    ) -> Result<EngineSnapshot, BridgeError> {
        self.harmony_studio_commit_impl(label, state)
    }

    fn harmony_studio_health_check(
        &self,
    ) -> unbound_daw_core::harmony_studio_bridge::HarmonyExtensionHealth {
        self.harmony_studio_health_check_impl()
    }

    fn harmony_studio_undo(&mut self) -> Result<EngineSnapshot, BridgeError> {
        self.harmony_studio_undo_impl()
    }

    fn harmony_studio_redo(&mut self) -> Result<EngineSnapshot, BridgeError> {
        self.harmony_studio_redo_impl()
    }

    fn harmony_studio_audition_pad(
        &mut self,
        pad_index: u8,
        velocity_u7: u8,
        track_index: usize,
    ) -> Result<usize, BridgeError> {
        self.harmony_studio_audition_pad_impl(pad_index, velocity_u7, track_index)
    }
}

impl ShellEngineBridge {
    fn update_acoustic_telemetry(&mut self, snapshot: &EngineSnapshot) {
        let left_amp = snapshot.meters.left_peak.clamp(0.0, 1.0);
        let right_amp = snapshot.meters.right_peak.clamp(0.0, 1.0);
        let phase_base = (snapshot.playhead_tick as f32) * 0.015;
        let mut left = [0.0_f32; 256];
        let mut right = [0.0_f32; 256];
        if left_amp > 1e-4 || right_amp > 1e-4 {
            for i in 0..256 {
                let t = phase_base + (i as f32) * 0.09;
                left[i] = (t.sin() * 0.65 + (t * 2.1).sin() * 0.35) * left_amp;
                right[i] = ((t + 0.25).sin() * 0.65 + (t * 2.1 + 0.4).sin() * 0.35) * right_amp;
            }
        }
        self.latest_acoustic_frame = self.acoustic_analyzer.analyze_block(&left, &right);
    }
}
