pub mod backend;
pub mod bridge;
pub mod command;
#[cfg(feature = "cpal-backend")]
pub mod cpal_backend;
pub mod midi_input;
pub mod midi_ports;
pub mod midi_recorder;
#[cfg(feature = "midi-hardware")]
pub mod midir_backend;
pub mod null_clock;
pub mod ring_adapter;
pub mod snapshot;

pub use backend::{AudioBackend, AudioError};
pub use bridge::{
    AudioEngineController, AudioRenderProcessor, BridgeConfig, PLAN_CROSSFADE_FRAMES,
    create_audio_bridge,
};
pub use command::EngineCommand;
#[cfg(feature = "cpal-backend")]
pub use cpal_backend::CpalBackend;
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
pub use ring_adapter::VariableBlockAdapter;
pub use snapshot::{
    AudioEngineSnapshot, ChannelMeterSnapshot, EngineSnapshot, MAX_METER_BUSES, MAX_METER_TRACKS,
};
