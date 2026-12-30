use std::collections::{BTreeMap, BTreeSet};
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
use unbound_daw_core::freeze::StemTelemetryReport;
use unbound_daw_core::id::{AudioAssetId, ClipId, NoteId, PatchNodeId, TrackId};
use unbound_daw_core::midi_record::{MidiQuantizeGrid, MidiRecordMode, MidiRecordingSnapshot};
use unbound_daw_core::model::Project;
use unbound_daw_core::preview::PreviewSlot;
use unbound_daw_core::tempo_map::{AudioStretchMode, StretchRatioMilli};
use unbound_daw_core::tempo_ops::{TempoWriteOp, TimeSignatureWriteOp};
use unbound_daw_dsp::{AcousticReport, DetailedAcousticReport, DspNodeDescriptor};

use crate::bridge::audio_clips::AudioClipImportResult;
use crate::bridge::types::{
    BounceInPlaceUiRequest, BridgeError, CollabStatusSummary, EngineSnapshot,
    FreezeTrackUiSnapshot, SmfExportResult, SmfImportResult, StemTelemetryUiSummary,
    UiEngineCommand,
};
use crate::views::meters::WorkspaceTelemetry;
use crate::views::piano_roll_expr::{PianoRollExprAction, PianoRollExprState};
use crate::views::timeline_elastic::{
    ElasticClipOverlayModel, TimelineElasticAction, TimelineElasticState,
};
use crate::views::viewmodel::FrameInvalidationTracker;

pub trait UiEngineBridge: Send {
    fn snapshot(&self) -> EngineSnapshot;
    fn dispatch(&mut self, command: UiEngineCommand) -> Result<EngineSnapshot, BridgeError>;
    fn poll(&mut self, dt_secs: f32) -> EngineSnapshot;

    fn active_project(&self) -> Arc<Project>;
    fn workspace_telemetry(&self) -> WorkspaceTelemetry;
    fn dispatch_transaction(&mut self, tx: Transaction) -> Result<EngineSnapshot, BridgeError>;
    fn collab_status(&self) -> CollabStatusSummary;
    fn diff_overlay_snapshot(&self) -> Option<DiffOverlaySnapshot>;
    fn collab_begin_preview(
        &mut self,
        label: &str,
        commands: Vec<Command>,
    ) -> Result<CollabStatusSummary, BridgeError>;
    fn collab_switch_preview_slot(
        &mut self,
        slot: PreviewSlot,
    ) -> Result<CollabStatusSummary, BridgeError>;
    fn collab_commit_preview(&mut self) -> Result<CollabStatusSummary, BridgeError>;
    fn collab_discard_preview(&mut self) -> Result<CollabStatusSummary, BridgeError>;
    fn collab_rollback_to_revision(
        &mut self,
        target_revision: u64,
    ) -> Result<CollabStatusSummary, BridgeError>;
    fn last_export_report(&self) -> Option<AcousticReport>;
    fn last_detailed_export_report(&self) -> Option<DetailedAcousticReport>;
    fn active_track_node_descriptors(&self) -> Vec<(PatchNodeId, String, bool, DspNodeDescriptor)>;

    fn export_smf(
        &mut self,
        _output_dir: &Path,
        _file_name: &str,
    ) -> Result<SmfExportResult, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用标准 MIDI 导出".to_string(),
        ))
    }

    fn import_smf(&mut self, _path: &Path) -> Result<SmfImportResult, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用标准 MIDI 导入".to_string(),
        ))
    }

    fn autosave_dir(&self) -> PathBuf {
        std::env::temp_dir().join("unbound-daw-autosave")
    }

    fn set_autosave_dir(&mut self, _dir: PathBuf) {}

    fn write_autosave_snapshot(&mut self) -> Result<AutosaveSlotEntry, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用自动保存".to_string(),
        ))
    }

    fn mark_autosave_clean_shutdown(&mut self) -> Result<(), BridgeError> {
        Ok(())
    }

    fn detect_startup_recovery(&self) -> Option<RecoveryCandidate> {
        None
    }

    fn apply_startup_recovery(
        &mut self,
        _action: RecoveryAction,
    ) -> Result<Option<EngineSnapshot>, BridgeError> {
        Ok(None)
    }

    fn push_midi_input_bytes(&mut self, _bytes: [u8; 3]) -> Result<usize, BridgeError> {
        Ok(0)
    }

    fn midi_input_drained_count(&self) -> u64 {
        0
    }

    fn import_reference_wav_path(
        &mut self,
        _path: &Path,
    ) -> Result<ReferenceAudioMeta, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用参考音频导入".to_string(),
        ))
    }

    fn imported_reference_audio(&self) -> Option<ReferenceAudioMeta> {
        None
    }

    fn audio_to_patch_snapshot(&self) -> Option<AudioToPatchSessionSnapshot> {
        None
    }

    fn audio_to_patch_start(
        &mut self,
        _track_id: TrackId,
        _reference_path: Option<PathBuf>,
        _max_iterations: usize,
        _run_immediately: bool,
    ) -> Result<AudioToPatchSessionSnapshot, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用音色匹配".to_string(),
        ))
    }

    fn audio_to_patch_step(
        &mut self,
        _max_steps: usize,
    ) -> Result<Option<AudioToPatchSessionSnapshot>, BridgeError> {
        Ok(None)
    }

    fn audio_to_patch_preview(
        &mut self,
        _mode: AudioToPatchPreviewMode,
        _candidate_index: Option<usize>,
    ) -> Result<AudioToPatchSessionSnapshot, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用音色匹配试听".to_string(),
        ))
    }

    fn audio_to_patch_apply(
        &mut self,
        _candidate_index: Option<usize>,
    ) -> Result<EngineSnapshot, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用音色匹配应用".to_string(),
        ))
    }

    fn audio_to_patch_rollback(&mut self) -> Result<EngineSnapshot, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用音色匹配回滚".to_string(),
        ))
    }

    fn waveform_peaks(&self) -> BTreeMap<AudioAssetId, WaveformPeaks> {
        BTreeMap::new()
    }

    fn import_audio_clip_wav(
        &mut self,
        _track_id: TrackId,
        _path: &Path,
        _start_tick: u64,
    ) -> Result<AudioClipImportResult, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用音频片段导入".to_string(),
        ))
    }

    fn midi_recording_snapshot(&self) -> MidiRecordingSnapshot {
        MidiRecordingSnapshot::default()
    }

    fn cycle_midi_input_port(&mut self) -> MidiRecordingSnapshot {
        MidiRecordingSnapshot::default()
    }

    fn set_midi_record_mode(&mut self, _mode: MidiRecordMode) -> MidiRecordingSnapshot {
        MidiRecordingSnapshot::default()
    }

    fn set_midi_record_quantize(&mut self, _grid: MidiQuantizeGrid) -> MidiRecordingSnapshot {
        MidiRecordingSnapshot::default()
    }

    fn toggle_midi_record(
        &mut self,
        _track_id: TrackId,
    ) -> Result<MidiRecordingSnapshot, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用 MIDI 录音".to_string(),
        ))
    }

    fn inject_midi_loopback_note(
        &mut self,
        _track_id: TrackId,
        _pitch: u8,
        _velocity: u8,
        _start_tick: u64,
        _duration_ticks: u64,
    ) -> Result<MidiRecordingSnapshot, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用虚拟回环 MIDI 注入".to_string(),
        ))
    }

    fn automix_snapshot(&self) -> Option<AutoMixSessionSnapshot> {
        None
    }

    fn automix_start(
        &mut self,
        _target_lufs: Option<f64>,
        _max_iterations: usize,
        _run_immediately: bool,
    ) -> Result<AutoMixSessionSnapshot, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用智能混音".to_string(),
        ))
    }

    fn automix_step(
        &mut self,
        _max_steps: usize,
    ) -> Result<Option<AutoMixSessionSnapshot>, BridgeError> {
        Ok(None)
    }

    fn automix_preview(
        &mut self,
        _slot: PreviewSlot,
        _candidate_index: Option<usize>,
    ) -> Result<AutoMixSessionSnapshot, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用智能混音试听".to_string(),
        ))
    }

    fn automix_apply(
        &mut self,
        _candidate_index: Option<usize>,
    ) -> Result<EngineSnapshot, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用智能混音应用".to_string(),
        ))
    }

    fn automix_rollback(&mut self) -> Result<EngineSnapshot, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用智能混音回滚".to_string(),
        ))
    }

    fn save_project_bundle(
        &mut self,
        _path: &Path,
    ) -> Result<(PathBuf, ProjectBundleManifest), BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用工程包保存".to_string(),
        ))
    }

    fn load_project_bundle(&mut self, _path: &Path) -> Result<LoadedProjectBundle, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用工程包打开".to_string(),
        ))
    }

    fn audio_input_devices(&self) -> Vec<AudioInputDeviceInfo> {
        Vec::new()
    }

    fn selected_audio_input_id(&self) -> Option<String> {
        None
    }

    fn cycle_audio_input_device(&mut self) -> (Vec<AudioInputDeviceInfo>, Option<String>) {
        (Vec::new(), None)
    }

    fn audio_record_state(&self) -> AudioRecordState {
        AudioRecordState::Idle
    }

    fn audio_record_arm(
        &mut self,
        _track_id: TrackId,
        _monitor_input: bool,
    ) -> Result<AudioRecordState, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用音频录制武装".to_string(),
        ))
    }

    fn audio_record_start(&mut self, _start_tick: u64) -> Result<AudioRecordState, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用音频录制".to_string(),
        ))
    }

    fn audio_record_inject_sine(
        &mut self,
        _freq_hz: f32,
        _frames: usize,
        _amplitude: f32,
    ) -> Result<AudioRecordState, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用虚拟回环音频注入".to_string(),
        ))
    }

    fn audio_record_stop_and_commit(&mut self) -> Result<AudioRecordState, BridgeError> {
        Ok(AudioRecordState::Idle)
    }

    fn audio_record_reset(&mut self) -> AudioRecordState {
        AudioRecordState::Idle
    }

    fn poll_midi_hotplug_events(&mut self) -> Vec<MidiHotplugEvent> {
        Vec::new()
    }

    fn simulate_midi_hotplug(
        &mut self,
        _action: &str,
        _port_id: &str,
        _name: &str,
    ) -> Result<Vec<MidiHotplugEvent>, BridgeError> {
        Ok(Vec::new())
    }

    fn apply_tempo_write_op(
        &mut self,
        _op: TempoWriteOp,
        _actor: Actor,
    ) -> Result<EngineSnapshot, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用速度轨编辑".to_string(),
        ))
    }

    fn apply_time_signature_write_op(
        &mut self,
        _op: TimeSignatureWriteOp,
        _actor: Actor,
    ) -> Result<EngineSnapshot, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用多拍号编辑".to_string(),
        ))
    }

    fn set_audio_clip_stretch_mode(
        &mut self,
        _track_id: TrackId,
        _clip_id: ClipId,
        _mode: AudioStretchMode,
        _ratio_milli: Option<StretchRatioMilli>,
        _actor: Actor,
    ) -> Result<EngineSnapshot, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用片段时域伸缩模式切换".to_string(),
        ))
    }

    fn last_export_summary(&self) -> Option<ExportAcousticSummary> {
        None
    }

    fn freeze_track(&mut self, _track_id: TrackId) -> Result<FreezeTrackUiSnapshot, String> {
        Err("当前桥接未启用轨道冻结".to_string())
    }

    fn unfreeze_track(&mut self, _track_id: TrackId) -> Result<(), String> {
        Err("当前桥接未启用轨道解冻".to_string())
    }

    fn bounce_track_in_place(&mut self, _req: BounceInPlaceUiRequest) -> Result<TrackId, String> {
        Err("当前桥接未启用原地并轨".to_string())
    }

    fn analyze_track_stems(&self) -> Vec<StemTelemetryUiSummary> {
        Vec::new()
    }

    fn analyze_track_stems_recommended(&self) -> Vec<StemTelemetryReport> {
        Vec::new()
    }

    fn execute_piano_roll_expr_action(
        &mut self,
        _expr_state: &mut PianoRollExprState,
        _track_id: TrackId,
        _clip_id: ClipId,
        _selected_notes: &mut BTreeSet<NoteId>,
        _action: PianoRollExprAction,
    ) -> Result<bool, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用表情轨编辑".to_string(),
        ))
    }

    fn execute_timeline_elastic_action(
        &mut self,
        _elastic_state: &mut TimelineElasticState,
        _model: &ElasticClipOverlayModel,
        _action: TimelineElasticAction,
        _invalidation: &mut FrameInvalidationTracker,
    ) -> Result<bool, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用弹性音频编辑".to_string(),
        ))
    }

    fn seed_elastic_demo_clip(
        &mut self,
        _track_id: TrackId,
        _actor: Actor,
    ) -> Result<EngineSnapshot, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用弹性音频演示片段".to_string(),
        ))
    }

    fn execute_sampler_matrix_action(
        &mut self,
        _sampler_state: &mut crate::views::sampler_matrix::SamplerMatrixViewState,
        _action: crate::views::sampler_matrix::SamplerMatrixAction,
    ) -> Result<bool, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用采样器矩阵".to_string(),
        ))
    }

    fn execute_mastering_rack_action(
        &mut self,
        _mastering_state: &mut crate::views::mastering_rack::MasteringRackViewState,
        _action: crate::views::mastering_rack::MasteringRackAction,
    ) -> Result<bool, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用母带混音链".to_string(),
        ))
    }

    fn load_m3_preset(
        &mut self,
        _preset_id: &str,
        _mastering_state: &mut crate::views::mastering_rack::MasteringRackViewState,
        _sampler_state: &mut crate::views::sampler_matrix::SamplerMatrixViewState,
    ) -> Result<String, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用预设库载入".to_string(),
        ))
    }

    fn undo_m3(&mut self) -> Result<bool, BridgeError> {
        Ok(false)
    }

    fn redo_m3(&mut self) -> Result<bool, BridgeError> {
        Ok(false)
    }

    fn m3_state_snapshot(&self) -> crate::bridge::m3_ops::M3BridgeState {
        crate::bridge::m3_ops::M3BridgeState::default()
    }

    fn run_m3_parity(&self) -> Result<crate::bridge::m3_ops::M3ParityReport, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用双路径一致性校验".to_string(),
        ))
    }

    fn m4_sample_telemetry(
        &mut self,
        _hud: &mut crate::views::perf_export_hud::PerfExportHudState,
    ) {
    }

    fn m4_reset_xrun_counter(
        &mut self,
        _hud: &mut crate::views::perf_export_hud::PerfExportHudState,
    ) {
    }

    fn m4_run_perf_bench(
        &mut self,
        _hud: &mut crate::views::perf_export_hud::PerfExportHudState,
        _block_count: usize,
    ) -> Result<unbound_daw_dsp::perf_bench::PerfBenchReport, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用性能压测套件".to_string(),
        ))
    }

    fn m4_execute_delivery_export(
        &mut self,
        _output_dir: &std::path::Path,
        _hud: &mut crate::views::perf_export_hud::PerfExportHudState,
        _request: &crate::views::perf_export_hud::ExportJobRequest,
    ) -> Result<unbound_daw_dsp::delivery_export::DeliveryExportReport, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用分轨无损导出引擎".to_string(),
        ))
    }

    fn m4_create_snapshot(
        &mut self,
        _hud: &mut crate::views::perf_export_hud::PerfExportHudState,
    ) -> Result<u64, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用增量快照引擎".to_string(),
        ))
    }

    fn m4_recover_snapshot(
        &mut self,
        _hud: &mut crate::views::perf_export_hud::PerfExportHudState,
    ) -> Result<String, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用崩溃恢复引擎".to_string(),
        ))
    }

    fn m4_dispatch_mcp_tool(
        &mut self,
        _name: &str,
        _arguments: serde_json::Value,
    ) -> Result<serde_json::Value, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用 MCP 工具路由".to_string(),
        ))
    }

    fn m4_snapshot_count(&self) -> usize {
        0
    }

    fn latest_acoustic_frame(
        &self,
    ) -> crate::views::visualizers::telemetry_feed::RealtimeAcousticFrame {
        crate::views::visualizers::telemetry_feed::RealtimeAcousticFrame::default()
    }

    fn channel_gr_telemetry(&self) -> BTreeMap<TrackId, crate::views::mixer::ChannelGrTelemetry> {
        BTreeMap::new()
    }

    fn master_gr_telemetry(&self) -> crate::views::mixer::ChannelGrTelemetry {
        crate::views::mixer::ChannelGrTelemetry::inactive()
    }

    fn track_id_to_index(&self, track_id: TrackId) -> Option<usize> {
        self.active_project()
            .tracks
            .keys()
            .position(|&id| id == track_id)
    }

    fn execute_piano_roll_compose_action(
        &mut self,
        _compose: &mut crate::views::piano_roll_compose::PianoRollComposeState,
        _track_id: TrackId,
        _clip_id: ClipId,
        _selected_notes: &BTreeSet<NoteId>,
        _action: &crate::views::piano_roll_compose::PianoRollComposeAction,
    ) -> Result<crate::views::piano_roll_compose::ComposeActionOutcome, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用钢琴卷帘创作辅助".to_string(),
        ))
    }

    fn execute_piano_roll_lanes_action(
        &mut self,
        _lanes: &mut crate::views::piano_roll_lanes::MultiChannelExprState,
        _track_id: TrackId,
        _clip_id: ClipId,
        _selected_notes: &BTreeSet<NoteId>,
        _action: &crate::views::piano_roll_lanes::PianoRollLanesAction,
    ) -> Result<bool, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用多通道表情车道".to_string(),
        ))
    }

    fn load_generated_project(&mut self, _project: Project) -> Result<EngineSnapshot, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用模板工程载入".to_string(),
        ))
    }

    fn m6_dispatch_command(
        &mut self,
        _label: &str,
        _command: Command,
    ) -> Result<EngineSnapshot, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用编排与演奏扩展".to_string(),
        ))
    }

    fn m6_send_rt_command(
        &mut self,
        _command: unbound_daw_audio::EngineCommand,
    ) -> Result<unbound_daw_audio::M6EngineTelemetry, BridgeError> {
        Ok(unbound_daw_audio::M6EngineTelemetry::default())
    }

    fn m6_telemetry(&mut self) -> unbound_daw_audio::M6EngineTelemetry {
        unbound_daw_audio::M6EngineTelemetry::default()
    }

    fn m6_print_midi_fx_to_clip(
        &mut self,
        _track_id: TrackId,
        _source_clip_id: Option<ClipId>,
        _bypass_rack_after_print: bool,
    ) -> Result<EngineSnapshot, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用效果链烘焙".to_string(),
        ))
    }

    fn m6_auto_slice_clip(
        &mut self,
        _track_id: TrackId,
        _clip_id: unbound_daw_core::id::AudioClipId,
        _mode: unbound_daw_core::audio_slicing::SliceMode,
        _zero_crossing_snap: bool,
    ) -> Result<unbound_daw_core::audio_slicing::AudioSlicePlan, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用音频切片".to_string(),
        ))
    }

    fn m6_slice_audio_to_drum_pad(
        &mut self,
        _source_track_id: TrackId,
        _source_clip_id: unbound_daw_core::id::AudioClipId,
        _target_track_id: TrackId,
        _mode: unbound_daw_core::audio_slicing::SliceMode,
        _zero_crossing_snap: bool,
        _base_midi_key: u8,
    ) -> Result<EngineSnapshot, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用切片发送鼓垫".to_string(),
        ))
    }

    fn m6_sync_step_sequencer_view(
        &mut self,
        _track_id: TrackId,
        _view: &crate::views::step_sequencer::StepSequencerViewState,
    ) -> Result<
        (
            unbound_daw_core::step_sequencer::StepPatternId,
            EngineSnapshot,
        ),
        BridgeError,
    > {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用步进音序器同步".to_string(),
        ))
    }

    fn m6_bake_step_sequencer_view(
        &mut self,
        _track_id: TrackId,
        _view: &crate::views::step_sequencer::StepSequencerViewState,
        _start_tick: u64,
        _target_bars: u32,
    ) -> Result<EngineSnapshot, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用步进音序器烘焙".to_string(),
        ))
    }

    fn hardware_prefs_snapshot(
        &self,
    ) -> Option<unbound_daw_audio::hardware_prefs::HardwarePrefsSnapshot> {
        None
    }

    fn execute_hardware_prefs_ctl(
        &mut self,
        _name: &str,
        _params: &serde_json::Value,
    ) -> Result<serde_json::Value, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用硬件偏好设置引擎".to_string(),
        ))
    }

    fn project_archive_metadata(
        &self,
    ) -> Result<unbound_daw_core::project_archive::ProjectArchiveMetadata, BridgeError> {
        Ok(unbound_daw_core::project_archive::ProjectArchiveMetadata::default())
    }

    fn update_project_archive_metadata(
        &mut self,
        _metadata: &unbound_daw_core::project_archive::ProjectArchiveMetadata,
    ) -> Result<unbound_daw_core::project_archive::ProjectArchiveMetadata, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用工程归档元数据编辑".to_string(),
        ))
    }

    fn collect_all_and_save_archive(
        &mut self,
        _path: &std::path::Path,
        _options: &unbound_daw_core::project_archive::ArchiveOptions,
    ) -> Result<crate::bridge::project_archive::BridgeArchiveSaveResult, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用工程归档打包引擎".to_string(),
        ))
    }

    fn load_project_archive(
        &mut self,
        _path: &std::path::Path,
        _lenient: bool,
    ) -> Result<crate::bridge::project_archive::BridgeArchiveLoadResult, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用工程归档加载引擎".to_string(),
        ))
    }

    fn scan_missing_asset_candidates(
        &self,
        _missing: &[unbound_daw_core::project_archive::MissingAssetDescriptor],
        _search_dirs: &[std::path::PathBuf],
    ) -> Result<unbound_daw_core::project_archive::RelocationScanReport, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用缺失素材扫描引擎".to_string(),
        ))
    }

    fn apply_missing_asset_relocations(
        &mut self,
        _missing: &[unbound_daw_core::project_archive::MissingAssetDescriptor],
        _scan_report: Option<&unbound_daw_core::project_archive::RelocationScanReport>,
        _resolutions: &BTreeMap<
            AudioAssetId,
            unbound_daw_core::project_archive::RelocationResolution,
        >,
    ) -> Result<unbound_daw_core::project_archive::RelocationApplyReport, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用缺失素材重定位引擎".to_string(),
        ))
    }

    fn modular_patch_load(
        &self,
    ) -> Result<Option<unbound_daw_core::modular_patch_graph::ModularPatch>, BridgeError> {
        Ok(None)
    }

    fn modular_commit_patch(
        &mut self,
        _label: &str,
        _patch: Option<unbound_daw_core::modular_patch_graph::ModularPatch>,
    ) -> Result<EngineSnapshot, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用模块化补丁提交".to_string(),
        ))
    }

    fn modular_set_macro_rt(
        &mut self,
        _slot: u8,
        _value: f32,
    ) -> Result<unbound_daw_audio::ModularEngineTelemetry, BridgeError> {
        Ok(unbound_daw_audio::ModularEngineTelemetry::default())
    }

    fn modular_telemetry(&mut self) -> unbound_daw_audio::ModularEngineTelemetry {
        unbound_daw_audio::ModularEngineTelemetry::default()
    }

    fn modular_health_check(
        &self,
    ) -> unbound_daw_core::modular_patch_graph::ModularExtensionHealth {
        unbound_daw_core::modular_patch_graph::modular_cv_health_check(&self.active_project())
    }

    fn spatial_reverb_load(
        &self,
    ) -> Result<
        Option<unbound_daw_core::spatial_reverb_model::SpatialReverbProjectState>,
        BridgeError,
    > {
        Ok(None)
    }

    fn spatial_reverb_commit(
        &mut self,
        _label: &str,
        _state: Option<unbound_daw_core::spatial_reverb_model::SpatialReverbProjectState>,
    ) -> Result<EngineSnapshot, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用空间混响状态提交".to_string(),
        ))
    }

    fn spatial_reverb_update_tail_rt(
        &mut self,
        _params: unbound_daw_dsp::SpatialReverbRtParams,
    ) -> Result<unbound_daw_audio::SpatialReverbEngineTelemetry, BridgeError> {
        Ok(unbound_daw_audio::SpatialReverbEngineTelemetry::default())
    }

    fn spatial_reverb_telemetry(&mut self) -> unbound_daw_audio::SpatialReverbEngineTelemetry {
        unbound_daw_audio::SpatialReverbEngineTelemetry::default()
    }

    fn spatial_reverb_health_check(
        &self,
    ) -> unbound_daw_core::spatial_reverb_model::SpatialReverbExtensionHealth {
        unbound_daw_core::spatial_reverb_model::spatial_reverb_health_check(&self.active_project())
    }

    fn multiband_saturator_load(
        &self,
    ) -> Result<
        Option<unbound_daw_core::multiband_saturator_model::SaturatorStudioState>,
        BridgeError,
    > {
        Ok(None)
    }

    fn multiband_saturator_commit(
        &mut self,
        _label: &str,
        _state: Option<unbound_daw_core::multiband_saturator_model::SaturatorStudioState>,
    ) -> Result<EngineSnapshot, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用多段谐波激励与饱和状态提交".to_string(),
        ))
    }

    fn multiband_saturator_health_check(
        &self,
    ) -> unbound_daw_core::multiband_saturator_bridge::SaturatorExtensionHealth {
        unbound_daw_core::multiband_saturator_bridge::saturator_health_check(&self.active_project())
    }

    fn multiband_saturator_undo(&mut self) -> Result<EngineSnapshot, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用多段谐波激励与饱和撤销".to_string(),
        ))
    }

    fn multiband_saturator_redo(&mut self) -> Result<EngineSnapshot, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用多段谐波激励与饱和重做".to_string(),
        ))
    }

    fn acoustic_drum_studio_load(
        &self,
    ) -> Result<Option<unbound_daw_core::acoustic_drum_model::AcousticDrumStudioState>, BridgeError>
    {
        Ok(None)
    }

    fn acoustic_drum_studio_commit(
        &mut self,
        _label: &str,
        _state: Option<unbound_daw_core::acoustic_drum_model::AcousticDrumStudioState>,
    ) -> Result<EngineSnapshot, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用原声鼓腔与串音工作室状态提交".to_string(),
        ))
    }

    fn acoustic_drum_studio_health_check(
        &self,
    ) -> unbound_daw_core::acoustic_drum_studio_bridge::AcousticDrumExtensionHealth {
        unbound_daw_core::acoustic_drum_studio_bridge::acoustic_drum_health_check(
            &self.active_project(),
        )
    }

    fn acoustic_drum_studio_undo(&mut self) -> Result<EngineSnapshot, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用原声鼓腔与串音工作室撤销".to_string(),
        ))
    }

    fn acoustic_drum_studio_redo(&mut self) -> Result<EngineSnapshot, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用原声鼓腔与串音工作室重做".to_string(),
        ))
    }

    fn guitar_tab_studio_load(
        &self,
    ) -> Result<
        Option<unbound_daw_core::guitar_fretboard_model::GuitarTabStudioProjectState>,
        BridgeError,
    > {
        Ok(None)
    }

    fn expression_map_studio_load(
        &self,
    ) -> Result<
        Option<unbound_daw_core::expression_map_model::ExpressionMapsStudioState>,
        BridgeError,
    > {
        Ok(None)
    }

    fn film_scoring_studio_load(
        &self,
    ) -> Result<
        Option<unbound_daw_core::film_scoring_studio_bridge::FilmScoringStudioState>,
        BridgeError,
    > {
        Ok(None)
    }

    fn harmony_studio_load(
        &self,
    ) -> Result<Option<unbound_daw_core::harmony_assistant::HarmonyAssistantState>, BridgeError>
    {
        Ok(None)
    }

    fn guitar_tab_studio_commit(
        &mut self,
        _label: &str,
        _state: Option<unbound_daw_core::guitar_fretboard_model::GuitarTabStudioProjectState>,
    ) -> Result<EngineSnapshot, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用吉他指板与六线谱工作台状态提交".to_string(),
        ))
    }

    fn guitar_tab_studio_health_check(
        &self,
    ) -> unbound_daw_core::guitar_tab_studio_bridge::GuitarTabExtensionHealth {
        unbound_daw_core::guitar_tab_studio_bridge::guitar_tab_health_check(&self.active_project())
    }

    fn guitar_tab_studio_undo(&mut self) -> Result<EngineSnapshot, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用吉他指板与六线谱工作台撤销".to_string(),
        ))
    }

    fn guitar_tab_studio_redo(&mut self) -> Result<EngineSnapshot, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用吉他指板与六线谱工作台重做".to_string(),
        ))
    }

    fn expression_map_studio_commit(
        &mut self,
        _label: &str,
        _state: Option<unbound_daw_core::expression_map_model::ExpressionMapsStudioState>,
    ) -> Result<EngineSnapshot, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用管弦乐演奏法映射工作室状态提交".to_string(),
        ))
    }

    fn expression_map_studio_health_check(
        &self,
    ) -> unbound_daw_core::expression_map_studio_bridge::ExpressionMapExtensionHealth {
        unbound_daw_core::expression_map_studio_bridge::expression_map_health_check(
            &self.active_project(),
        )
    }

    fn film_scoring_studio_commit(
        &mut self,
        _label: &str,
        _state: Option<unbound_daw_core::film_scoring_studio_bridge::FilmScoringStudioState>,
    ) -> Result<EngineSnapshot, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用影视配乐与时间码工作室状态提交".to_string(),
        ))
    }

    fn film_scoring_studio_health_check(
        &self,
    ) -> unbound_daw_core::film_scoring_studio_bridge::FilmScoringExtensionHealth {
        unbound_daw_core::film_scoring_studio_bridge::film_scoring_health_check(
            &self.active_project(),
        )
    }

    fn expression_map_studio_undo(&mut self) -> Result<EngineSnapshot, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用管弦乐演奏法映射工作室撤销".to_string(),
        ))
    }

    fn expression_map_studio_redo(&mut self) -> Result<EngineSnapshot, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用管弦乐演奏法映射工作室重做".to_string(),
        ))
    }

    fn film_scoring_studio_undo(&mut self) -> Result<EngineSnapshot, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用影视配乐与时间码工作室撤销".to_string(),
        ))
    }

    fn film_scoring_studio_redo(&mut self) -> Result<EngineSnapshot, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用影视配乐与时间码工作室重做".to_string(),
        ))
    }

    fn harmony_studio_commit(
        &mut self,
        _label: &str,
        _state: Option<unbound_daw_core::harmony_assistant::HarmonyAssistantState>,
    ) -> Result<EngineSnapshot, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用和声与转谱工作台状态提交".to_string(),
        ))
    }

    fn harmony_studio_health_check(
        &self,
    ) -> unbound_daw_core::harmony_studio_bridge::HarmonyExtensionHealth {
        unbound_daw_core::harmony_studio_bridge::harmony_assistant_health_check(
            &self.active_project(),
        )
    }

    fn harmony_studio_undo(&mut self) -> Result<EngineSnapshot, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用和声与转谱工作台撤销".to_string(),
        ))
    }

    fn harmony_studio_redo(&mut self) -> Result<EngineSnapshot, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用和声与转谱工作台重做".to_string(),
        ))
    }

    fn harmony_studio_audition_pad(
        &mut self,
        _pad_index: u8,
        _velocity_u7: u8,
        _track_index: usize,
    ) -> Result<usize, BridgeError> {
        Err(BridgeError::InvalidParam(
            "当前桥接未启用和声垫实时试听".to_string(),
        ))
    }
}
