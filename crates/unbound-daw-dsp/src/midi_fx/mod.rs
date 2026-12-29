pub mod arpeggiator;
pub mod chord_trigger;
pub mod note_repeat;
pub mod rack;
pub mod scale_quantizer;
pub mod types;
pub mod velocity_curve;

pub use arpeggiator::ArpeggiatorProcessor;
pub use chord_trigger::ChordTriggerProcessor;
pub use note_repeat::NoteRepeatProcessor;
pub use rack::{MidiFxRackEngine, OFFLINE_CHUNK_FRAMES};
pub use scale_quantizer::{ScaleQuantizerProcessor, quantize_pitch_to_scale};
pub use types::{
    AbsoluteMidiFxEvent, MIDI_FX_EVENT_CAPACITY, MidiFxEngineError, MidiFxEvent, MidiFxEventBuffer,
    MidiFxEventKind, MidiFxTransportContext,
};
pub use velocity_curve::{VelocityCurveProcessor, transform_velocity_curve};
