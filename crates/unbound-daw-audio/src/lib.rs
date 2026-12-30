pub mod analog_filterbank_rt;
pub mod audio_capture_virtual;
pub mod audio_input;
pub mod backend;
pub mod bridge;
pub mod broadcast_loudness_rt;
pub mod command;
pub mod control_room_rt;
pub mod control_surface_rt;
#[cfg(feature = "cpal-backend")]
pub mod cpal_backend;
#[cfg(feature = "cpal-backend")]
pub mod cpal_input;
pub mod direct_monitor;
pub mod disk_stream_rt;
pub mod drum_trigger_rt;
pub mod film_scoring_rt;
pub mod guitar_tab_rt;
pub mod hardware_prefs;
pub mod hotplug;
pub mod instrument_builder_rt;
pub mod microtonal_tuning_rt;
pub mod midi_input;
pub mod midi_ports;
pub mod midi_recorder;
#[cfg(feature = "midi-hardware")]
pub mod midir_backend;
pub mod null_clock;
pub mod ring_adapter;
pub mod rt_budget;
pub mod rt_safety;
pub mod session_launch_rt;
pub mod snapshot;
pub mod sound_library_rt;
pub mod spatial_studio_rt;
pub mod telemetry_fft;
pub mod tonewheel_organ_rt;

pub use analog_filterbank_rt::{
    AnalogFilterbankRtProcessor, AnalogFilterbankUiTelemetryConsumer,
    create_analog_filterbank_rt_channel,
};
pub use audio_capture_virtual::{
    AudioCaptureStateMachine, DEFAULT_VIRTUAL_AUDIO_INPUT_ID, DEFAULT_VIRTUAL_AUDIO_INPUT_NAME,
    VirtualAudioInjectHandle, VirtualAudioInputStream, VirtualLoopbackAudioInputBackend,
};
pub use audio_input::{
    AudioCaptureConsumer, AudioCaptureCounters, AudioCaptureTelemetry, AudioInputBackend,
    AudioInputBackendKind, AudioInputConfig, AudioInputStream, AudioRecorderTap,
    DEFAULT_AUDIO_CAPTURE_RING_FRAMES, create_audio_capture_ring,
};
pub use backend::{AudioBackend, AudioError};
pub use bridge::{
    AudioEngineController, AudioRenderProcessor, BridgeConfig, PLAN_CROSSFADE_FRAMES,
    create_audio_bridge,
};
pub use broadcast_loudness_rt::{
    BroadcastLoudnessRtProcessor, BroadcastLoudnessUiTelemetryConsumer,
    create_broadcast_loudness_rt_channel,
};
pub use command::EngineCommand;
pub use control_room_rt::{
    ControlRoomRtProcessor, ControlRoomUiTelemetryConsumer, create_control_room_rt_channel,
};
pub use control_surface_rt::{
    ControlSurfaceRtProcessor, ControlSurfaceRtSnapshot, ControlSurfaceUiTelemetryConsumer,
    create_control_surface_rt_channel,
};
#[cfg(feature = "cpal-backend")]
pub use cpal_backend::{
    CpalBackend, CpalOutputDeviceConfig, CpalOutputSampleFormat, OutputConfigRangeSpec,
    select_best_output_range,
};
#[cfg(feature = "cpal-backend")]
pub use cpal_input::{CpalAudioInputBackend, CpalAudioInputStream};
pub use disk_stream_rt::{
    DiskStreamRtProcessor, DiskStreamUiTelemetryConsumer, create_disk_stream_rt_channel,
};
pub use drum_trigger_rt::{
    DrumTriggerRtProcessor, DrumTriggerUiTelemetryConsumer, create_drum_trigger_rt_channel,
};
pub use film_scoring_rt::{
    FilmScoringRtProcessor, FilmScoringUiTelemetryConsumer, create_film_scoring_rt_channel,
};
pub use guitar_tab_rt::{
    GuitarTabRtProcessor, GuitarTabUiTelemetryConsumer, create_guitar_tab_rt_channel,
};
pub use instrument_builder_rt::{
    DEFAULT_INSTRUMENT_BUILDER_CMD_CAPACITY, InstrumentBuilderRtCommand,
    InstrumentBuilderRtProcessor, InstrumentBuilderRtTelemetry, InstrumentBuilderUiControlHandle,
    create_instrument_builder_rt_channel,
};
pub use microtonal_tuning_rt::{
    MicrotonalTuningRtProcessor, MicrotonalTuningRtSnapshot, MicrotonalTuningUiTelemetryConsumer,
    create_microtonal_tuning_rt_channel,
};
pub use midi_input::{
    MidiChannelFilter, MidiDrainStats, MidiInputConsumer, MidiInputEvent, MidiInputProducer,
    MidiInputRoute, create_midi_input_queue,
};
pub use midi_ports::{
    DEFAULT_VIRTUAL_MIDI_PORT_ID, DEFAULT_VIRTUAL_MIDI_PORT_NAME, MidiBackendKind, MidiInputPort,
    MidiPortBackend, MidiPortDelta, MidiPortError, MidiPortWatcher, VirtualLoopbackMidiBackend,
    VirtualMidiInjectHandle, VirtualMidiInputPort,
};
pub use midi_recorder::{
    CountInSchedule, DEFAULT_MIDI_RECORD_RING_CAPACITY, MidiRecordConsumer, MidiRecordProducer,
    MidiRecordTapStats, MidiRecorderTap, TimestampedMidiEvent, assemble_recorded_notes,
    build_commit_recorded_midi_take_command, compute_count_in_schedule, create_midi_record_ring,
    handle_midi_port_disconnect,
};
#[cfg(feature = "midi-hardware")]
pub use midir_backend::{MidirBackend, MidirInputPort};
pub use null_clock::{NullClockBackend, NullClockMode};
pub use ring_adapter::{
    VariableBlockAdapter, f32_to_f64_sample, f32_to_i16_sample, f32_to_i32_sample,
    f32_to_u16_sample,
};
pub use session_launch_rt::{
    SessionLaunchRtProcessor, SessionLaunchUiTelemetryConsumer, create_session_launch_rt_channel,
};
pub use snapshot::{
    AudioEngineSnapshot, ChannelMeterSnapshot, EngineSnapshot, M6EngineTelemetry, MAX_METER_BUSES,
    MAX_METER_TRACKS, ModularEngineTelemetry, SpatialReverbEngineTelemetry, TrackPerfSnapshot,
};
pub use sound_library_rt::{
    SoundLibraryAuditionRtProcessor, SoundLibraryAuditionUiTelemetryConsumer,
    create_sound_library_audition_rt_channel,
};
pub use spatial_studio_rt::{
    SpatialStudioRtProcessor, SpatialStudioUiTelemetryConsumer, create_spatial_studio_rt_channel,
};
pub use telemetry_fft::{
    FftSize, LoudnessSnapshot, TelemetryFftConfig, TelemetryFftConsumer, TelemetryFftError,
    TelemetryFftProducer, TelemetryFftSnapshot, TrackGainReductionSnapshot,
    create_telemetry_fft_channel,
};
pub use tonewheel_organ_rt::{
    TonewheelOrganRtProcessor, TonewheelOrganUiTelemetryConsumer, create_tonewheel_organ_rt_channel,
};
pub mod driver_self_heal;
pub mod recording_engine;
