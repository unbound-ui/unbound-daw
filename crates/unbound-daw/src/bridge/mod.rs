pub mod acoustic_drum_studio_bridge;
pub mod acoustic_drum_studio_ops;
pub mod adaptive_music_bridge;
pub mod adaptive_music_studio_ops;
pub mod analog_filterbank_studio_bridge;
pub mod audio_backend;
pub mod audio_capture;
pub mod audio_clips;
pub mod automix;
pub mod broadcast_loudness_studio_bridge;
pub mod collab;
pub mod control_room_studio_bridge;
pub mod control_surface_studio_bridge;
pub mod disk_stream_bridge;
pub mod dispatch;
pub mod dispatch_tempo;
pub mod dispatch_tracks;
pub mod dispatch_transport;
pub mod dj_stem_studio_bridge;
pub mod drum_trigger_studio_bridge;
pub mod electric_piano_studio_bridge;
pub mod export;
pub mod expression_map_studio_bridge;
pub mod expression_map_studio_ops;
pub mod file_dialog;
pub mod film_scoring_bridge;
pub mod film_scoring_ops;
pub mod fm_additive_bridge;
pub mod freeze_ops;
pub mod granular_morph_bridge;
pub mod guitar_tab_studio_bridge;
pub mod guitar_tab_studio_ops;
pub mod instrument_builder_bridge;
pub mod m2_ops;
pub mod m3_ops;
pub mod m4_ops;
pub mod m6_ops;
pub mod midi_record;
pub mod modfx_studio_bridge;
pub mod modular_ops;
pub mod multiband_saturator_bridge;
pub mod multiband_saturator_ops;
pub mod navigation_shell_bridge;
pub mod onboarding_launcher_bridge;
pub mod physical_model_bridge;
pub mod polyrhythm_bridge;
pub mod port;
pub mod project_archive;
pub mod project_bundle;
pub mod project_health_heatmap_bridge;
pub mod recording_take_bridge;
pub mod session_studio_bridge;
pub mod smf_autosave;
pub mod sound_library_studio_bridge;
pub mod sound_match;
pub mod spatial_reverb_ops;
pub mod spatial_studio_bridge;
pub mod spectral_dynamics_bridge;
pub mod streaming_delivery;
pub mod tape_console_bridge;
pub mod tonewheel_organ_studio_bridge;
pub mod tuning_studio_bridge;
pub mod types;
pub mod vocal_pitch_harmony_bridge;
pub mod vocoder_studio_bridge;

use std::collections::BTreeMap;
use std::path::PathBuf;

use unbound_daw_audio::{
    AudioEngineController, EngineSnapshot as AudioEngineSnapshot, MidiInputConsumer,
    MidiInputProducer, create_midi_input_queue,
};
use unbound_daw_core::audio_clip::WaveformPeaks;
use unbound_daw_core::audio_to_patch::ReferenceAudioMeta;
use unbound_daw_core::autosave::AutosavePolicy;
use unbound_daw_core::bus::{Actor, HistoryConfig};
use unbound_daw_core::diff::DetailedProjectDiff;
use unbound_daw_core::id::{AudioAssetId, IdAllocator};
use unbound_daw_core::timebase::SampleRate;
use unbound_daw_dsp::{
    AcousticReport, AudioAssetStore, DetailedAcousticReport, build_demo_project,
};
use unbound_daw_mcp::McpSessionHost;

use crate::bridge::audio_backend::hardware_prefs::ActiveHardwarePrefsBridge;
use crate::bridge::audio_backend::{ActiveAudioBackend, init_audio_engine};
use crate::bridge::audio_capture::AudioCaptureBridgeState;
use crate::bridge::midi_record::MidiRecordBridgeState;
use crate::bridge::smf_autosave::default_autosave_dir;
use crate::config::AudioOutputMode;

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
    BounceInPlaceUiRequest, BridgeError, CollabStatusSummary, DEFAULT_BPM_MILLI,
    DEFAULT_RENDER_SEED, DEFAULT_SAMPLE_RATE_HZ, EXPORT_DURATION_SECS, EngineSnapshot,
    EngineStatus, ExportState, FreezeTrackUiSnapshot, LOOP_LENGTH_BARS, LOOP_LENGTH_TICKS,
    MeterLevels, NotePreview, SmfExportResult, SmfImportResult, StemTelemetryUiSummary,
    SynthParamKey, SynthParamsSnapshot, TrackSummary, TransportState, UiEngineBridge,
    UiEngineCommand,
};

pub struct ShellEngineBridge {
    pub(crate) host: McpSessionHost,
    pub(crate) allocator: IdAllocator,
    pub(crate) sample_rate: SampleRate,
    pub(crate) controller: AudioEngineController,
    pub(crate) backend: ActiveAudioBackend,
    pub(crate) startup_audio_notice: Option<String>,
    pub(crate) pending_transport_playing: Option<bool>,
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
    pub(crate) m3: crate::bridge::m3_ops::M3BridgeState,
    pub(crate) m4: crate::bridge::m4_ops::M4BridgeState,
    pub(crate) metronome_enabled: bool,
    pub(crate) metronome_volume_percent: u8,
    pub(crate) metronome_count_in_bars: u8,
    pub(crate) acoustic_analyzer:
        crate::views::visualizers::telemetry_feed::AcousticTelemetryAnalyzer,
    pub(crate) latest_acoustic_frame:
        crate::views::visualizers::telemetry_feed::RealtimeAcousticFrame,
    pub(crate) m6: crate::bridge::m6_ops::M6BridgeState,
    pub(crate) hardware_prefs: ActiveHardwarePrefsBridge,
    pub(crate) audio_output_mode: AudioOutputMode,
}

impl ShellEngineBridge {
    pub fn new() -> Result<Self, BridgeError> {
        Self::new_with_mode(AudioOutputMode::NullManual)
    }

    pub fn new_with_mode(mode: AudioOutputMode) -> Result<Self, BridgeError> {
        Self::build_with_mode(mode)
    }

    #[cfg(feature = "cpal-backend")]
    pub fn new_cpal() -> Result<Self, BridgeError> {
        Self::new_with_mode(AudioOutputMode::Hardware)
    }

    pub fn startup_audio_notice(&self) -> Option<&str> {
        self.startup_audio_notice.as_deref()
    }

    pub fn is_hardware_audio_output(&self) -> bool {
        self.backend.is_hardware()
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

    fn build_with_mode(mode: AudioOutputMode) -> Result<Self, BridgeError> {
        let preferred_sample_rate = SampleRate::new(DEFAULT_SAMPLE_RATE_HZ)
            .map_err(|err| BridgeError::InvalidParam(err.to_string()))?;
        let demo_project = (*build_demo_project()?).clone();
        let allocator = demo_project.id_allocator.clone();
        let history = HistoryConfig::new(128)?;
        let host = McpSessionHost::from_project(demo_project, history)?;

        let initialized = init_audio_engine(mode, preferred_sample_rate)?;
        let (midi_producer, midi_consumer) = create_midi_input_queue(256);

        let autosave_dir = default_autosave_dir();
        let snapshot_dir = autosave_dir.join("m4_snapshots");
        let hw_config_path = autosave_dir.join("hardware_prefs.json");
        let hardware_prefs = ActiveHardwarePrefsBridge::new_for_mode(mode, Some(hw_config_path))?;
        let mut bridge = Self {
            host,
            allocator,
            sample_rate: initialized.sample_rate,
            controller: initialized.controller,
            backend: initialized.backend,
            startup_audio_notice: initialized.notice,
            pending_transport_playing: None,
            last_audio_snapshot: AudioEngineSnapshot::initial(),
            loop_enabled: true,
            status: EngineStatus::Ready,
            active_track_index: 0,
            export_state: ExportState::Idle,
            last_export_report: None,
            last_detailed_export_report: None,
            last_actor: None,
            last_collab_diff: None,
            autosave_dir,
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
            m3: crate::bridge::m3_ops::M3BridgeState::default(),
            m4: crate::bridge::m4_ops::M4BridgeState::new(snapshot_dir),
            metronome_enabled: false,
            metronome_volume_percent: 70,
            metronome_count_in_bars: 0,
            acoustic_analyzer:
                crate::views::visualizers::telemetry_feed::AcousticTelemetryAnalyzer::new(
                    initialized.sample_rate.get(),
                ),
            latest_acoustic_frame:
                crate::views::visualizers::telemetry_feed::RealtimeAcousticFrame::default(),
            m6: crate::bridge::m6_ops::M6BridgeState::default(),
            hardware_prefs,
            audio_output_mode: mode,
        };
        bridge.sync_after_mutation(true, true)?;
        Ok(bridge)
    }
}
