pub mod error;
pub mod fingerprint;
pub mod mock_backend;
pub mod partial_take;
pub mod processor_slot;
pub mod supervisor;

pub use error::{StreamErrorSignal, StreamFaultClass};
pub use fingerprint::{
    AudioInputFingerprintSpec, assign_stable_audio_input_ids, build_stable_audio_input_id,
    convert_f64_to_f32, convert_i32_to_f32, push_interleaved_f64_into_tap,
    push_interleaved_i32_into_tap,
};
pub use mock_backend::{MockHotplugBackend, MockManagedOutputStream, MockStreamController};
pub use partial_take::{
    PartialTakeOutcome, PartialTakeSeal, RecordingHotplugGuard, RecordingInterruptionReason,
};
pub use processor_slot::{ProcessorReturnHandle, ProcessorReturnSlot, ReclaimableProcessor};
pub use supervisor::{
    AudioDeviceSupervisor, BackoffPolicy, FallbackClockMode, FallbackReason, HotplugEvent,
    HotplugOutputDeviceDescriptor, HotplugOutputHost, ManagedOutputStream, OpenStreamFailure,
    OutputStreamRequest, SupervisorState, WatchdogConfig,
};
