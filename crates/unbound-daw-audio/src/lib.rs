pub mod backend;
pub mod bridge;
pub mod command;
#[cfg(feature = "cpal-backend")]
pub mod cpal_backend;
pub mod midi_input;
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
pub use null_clock::{NullClockBackend, NullClockMode};
pub use ring_adapter::VariableBlockAdapter;
pub use snapshot::{
    AudioEngineSnapshot, ChannelMeterSnapshot, EngineSnapshot, MAX_METER_BUSES, MAX_METER_TRACKS,
};
