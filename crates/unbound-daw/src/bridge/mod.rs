pub mod audio_backend;
pub mod audio_capture;
pub mod audio_clips;
pub mod automix;
pub mod collab;
pub mod dispatch;
pub mod export;
pub mod file_dialog;
pub mod midi_record;
pub mod port;
pub mod project_bundle;
pub mod smf_autosave;
pub mod sound_match;
pub mod types;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use unbound_daw_audio::{
    AudioEngineController, BridgeConfig, EngineSnapshot as AudioEngineSnapshot, MidiInputConsumer,
    MidiInputProducer, create_audio_bridge, create_midi_input_queue,
};
use unbound_daw_core::audio_clip::WaveformPeaks;
use unbound_daw_core::audio_record::{AudioInputDeviceInfo, AudioRecordState, MidiHotplugEvent};
use unbound_daw_core::audio_to_patch::{
    AudioToPatchPreviewMode, AudioToPatchSessionSnapshot, ReferenceAudioMeta,
};
use unbound_daw_core::automix::AutoMixSessionSnapshot;
use unbound_daw_core::autosave::{
    AutosavePolicy, AutosaveSlotEntry, RecoveryAction, RecoveryCandidate,
};
use unbound_daw_core::bundle::{LoadedProjectBundle, ProjectBundleManifest};
use unbound_daw_core::bus::{Actor, Command, HistoryConfig, Transaction};
use unbound_daw_core::diff::{DetailedProjectDiff, DiffOverlaySnapshot};
use unbound_daw_core::id::{AudioAssetId, IdAllocator, PatchNodeId, TrackId};
use unbound_daw_core::midi_record::{MidiQuantizeGrid, MidiRecordMode, MidiRecordingSnapshot};
use unbound_daw_core::model::Project;
use unbound_daw_core::preview::PreviewSlot;
use unbound_daw_core::timebase::SampleRate;
use unbound_daw_dsp::{
    AcousticReport, AudioAssetStore, DetailedAcousticReport, DspNodeDescriptor, NODE_KIND_OUTPUT,
    build_demo_project,
};
use unbound_daw_mcp::McpSessionHost;

use crate::bridge::audio_backend::{ActiveAudioBackend, build_workspace_telemetry, init_backend};
use crate::bridge::audio_capture::AudioCaptureBridgeState;
use crate::bridge::midi_record::MidiRecordBridgeState;
use crate::bridge::smf_autosave::default_autosave_dir;
use crate::views::meters::WorkspaceTelemetry;

pub use crate::bridge::audio_clips::AudioClipImportResult;
pub use crate::bridge::automix::DEFAULT_AUTOMIX_ITERATIONS;
pub use crate::bridge::export::{
    ACOUSTIC_REPORT_FILE_NAME, ExportAcousticArtifact, format_export_toast_detail,
};
#[cfg(feature = "native-file-dialog")]
pub use crate::bridge::file_dialog::NativeRfdFileDialogAdapter;
pub use crate::bridge::file_dialog::default_file_dialog_port;
pub use crate::bridge::smf_autosave::{DEFAULT_AUTOSAVE_PROJECT_KEY, DEFAULT_SMF_FILE_NAME};
pub use crate::bridge::sound_match::DEFAULT_SOUND_MATCH_ITERATIONS;
pub use crate::bridge::types::{
    BridgeError, CollabStatusSummary, DEFAULT_BPM_MILLI, DEFAULT_RENDER_SEED,
    DEFAULT_SAMPLE_RATE_HZ, EXPORT_DURATION_SECS, EngineSnapshot, EngineStatus, ExportState,
    LOOP_LENGTH_BARS, LOOP_LENGTH_TICKS, MeterLevels, NotePreview, SmfExportResult,
    SmfImportResult, SynthParamKey, SynthParamsSnapshot, TrackSummary, TransportState,
    UiEngineBridge, UiEngineCommand,
};

pub struct ShellEngineBridge {
    pub(crate) host: McpSessionHost,
    pub(crate) allocator: IdAllocator,
    pub(crate) sample_rate: SampleRate,
    pub(crate) controller: AudioEngineController,
    pub(crate) backend: ActiveAudioBackend,
    pub(crate) last_audio_snapshot: AudioEngineSnapshot,
    pub(crate) loop_enabled: bool,
    pub(crate) status: EngineStatus,
    pub(crate) active_track_index: usize,
    pub(crate) export_state: ExportState,
    pub(crate) last_export_report: Option<AcousticReport>,
    pub(crate) last_detailed_export_report: Option<DetailedAcousticReport>,
    pub(crate) last_actor: Option<Actor>,
    pub(crate) last_collab_diff: Option<DetailedProjectDiff>,
    pub(crate) autosave_dir: PathBuf,
    pub(crate) autosave_policy: AutosavePolicy,
    pub(crate) last_autosaved_revision: u64,
    pub(crate) midi_producer: MidiInputProducer,
    pub(crate) midi_consumer: MidiInputConsumer,
    pub(crate) midi_drained_count: u64,
    pub(crate) reference_wav_path: Option<PathBuf>,
    pub(crate) reference_audio_meta: Option<ReferenceAudioMeta>,
    pub(crate) audio_to_patch_paused: bool,
    pub(crate) audio_assets: AudioAssetStore,
    pub(crate) audio_asset_raw_bytes: BTreeMap<AudioAssetId, Vec<u8>>,
    pub(crate) waveform_peaks: BTreeMap<AudioAssetId, WaveformPeaks>,
    pub(crate) midi_record: MidiRecordBridgeState,
    pub(crate) audio_capture: AudioCaptureBridgeState,
}

impl ShellEngineBridge {
    pub fn new() -> Result<Self, BridgeError> {
        Self::build_with_backend(false)
    }

    #[cfg(feature = "cpal-backend")]
    pub fn new_cpal() -> Result<Self, BridgeError> {
        Self::build_with_backend(true)
    }

    pub fn last_export_report(&self) -> Option<AcousticReport> {
        self.last_export_report
    }

    pub fn audio_snapshot(&self) -> AudioEngineSnapshot {
        self.last_audio_snapshot
    }

    pub fn session_host(&self) -> &McpSessionHost {
        &self.host
    }

    pub fn session_host_mut(&mut self) -> &mut McpSessionHost {
        &mut self.host
    }

    fn build_with_backend(use_cpal: bool) -> Result<Self, BridgeError> {
        let sample_rate = SampleRate::new(DEFAULT_SAMPLE_RATE_HZ)
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        let demo_project = (*build_demo_project()?).clone();
        let allocator = demo_project.id_allocator.clone();
        let history = HistoryConfig::new(128)?;
        let host = McpSessionHost::from_project(demo_project, history)?;

        let (controller, processor) = create_audio_bridge(sample_rate, BridgeConfig::standard());
        let backend = init_backend(use_cpal, sample_rate, processor)?;
        let (midi_producer, midi_consumer) = create_midi_input_queue(256);

        let mut bridge = Self {
            host,
            allocator,
            sample_rate,
            controller,
            backend,
            last_audio_snapshot: AudioEngineSnapshot::initial(),
            loop_enabled: true,
            status: EngineStatus::Ready,
            active_track_index: 0,
            export_state: ExportState::Idle,
            last_export_report: None,
            last_detailed_export_report: None,
            last_actor: None,
            last_collab_diff: None,
            autosave_dir: default_autosave_dir(),
            autosave_policy: AutosavePolicy::default(),
            last_autosaved_revision: 0,
            midi_producer,
            midi_consumer,
            midi_drained_count: 0,
            reference_wav_path: None,
            reference_audio_meta: None,
            audio_to_patch_paused: false,
            audio_assets: AudioAssetStore::new(),
            audio_asset_raw_bytes: BTreeMap::new(),
            waveform_peaks: BTreeMap::new(),
            midi_record: MidiRecordBridgeState::new(),
            audio_capture: AudioCaptureBridgeState::new(),
        };
        bridge.sync_after_mutation(true, true)?;
        Ok(bridge)
    }
}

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
        let actor = tx.actor;
        let loop_override = tx.commands.iter().rev().find_map(|cmd| match cmd {
            Command::SetLoopRegion { enabled, .. } => Some(*enabled),
            _ => None,
        });
        let registry = self.host.registry().clone();
        let _ = self.host.bus_mut().dispatch(tx, &registry)?;
        if let Some(enabled) = loop_override {
            self.loop_enabled = enabled;
        }
        self.last_actor = Some(actor);
        self.sync_after_mutation(true, true)?;
        Ok(self.build_snapshot())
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
        let project = self.host.active_audio_snapshot();
        let Some(track_id) = self
            .ordered_track_ids()
            .get(self.active_track_index)
            .copied()
        else {
            return Vec::new();
        };
        let Some(track) = project.tracks.get(&track_id) else {
            return Vec::new();
        };
        let registry = self.host.registry();
        track
            .patch
            .nodes
            .values()
            .filter(|node| node.kind.as_str() != NODE_KIND_OUTPUT)
            .filter_map(|node| {
                registry.descriptor(&node.kind).map(|desc| {
                    (
                        node.id,
                        node.kind.as_str().to_string(),
                        node.bypass,
                        desc.clone(),
                    )
                })
            })
            .collect()
    }

    fn dispatch(&mut self, command: UiEngineCommand) -> Result<EngineSnapshot, BridgeError> {
        self.dispatch_command_impl(command)
    }

    fn poll(&mut self, dt_secs: f32) -> EngineSnapshot {
        self.poll_audio_tick(dt_secs)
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
}
