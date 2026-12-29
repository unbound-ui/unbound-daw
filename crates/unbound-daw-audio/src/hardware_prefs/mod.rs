pub mod config;
pub mod devices;
pub mod latency;
pub mod manager;
pub mod midi;
pub mod persistence;
pub mod test_tone;

pub use config::{
    AudioBackendDriverKind, DEFAULT_VIRTUAL_INPUT_DEVICE_ID, DEFAULT_VIRTUAL_INPUT_DEVICE_NAME,
    DEFAULT_VIRTUAL_OUTPUT_DEVICE_ID, DEFAULT_VIRTUAL_OUTPUT_DEVICE_NAME,
    HARDWARE_PREFS_SCHEMA_VERSION, HardwareAudioPrefs, HardwareBufferFrames, HardwareMidiPrefs,
    HardwarePrefsConfig, HardwarePrefsError, HardwareSampleRate, TransportStateSnapshot,
};
pub use devices::{
    AudioDeviceDescriptor, AudioDeviceDirection, AudioDeviceEnumerator, AudioDeviceInventory,
    SystemAudioDeviceEnumerator, VirtualAudioDeviceEnumerator, default_virtual_input_descriptor,
    default_virtual_output_descriptor,
};
pub use latency::{LatencyBreakdown, OverloadRiskLevel, compute_latency_breakdown};
pub use manager::{HardwarePrefsManager, HardwarePrefsSnapshot, SwitchRollbackRecord};
pub use midi::{MIDI_ACTIVITY_HOLD_MS, MidiPortRegistry, MidiPortStatusEntry};
pub use persistence::{
    LoadedHardwarePrefs, RecoveryNotice, decode_prefs_json, encode_prefs_json,
    load_prefs_or_recover, save_prefs_atomic,
};
pub use test_tone::{
    CALIBRATION_TONE_DEFAULT_DURATION_MS, CALIBRATION_TONE_FADE_MS, CALIBRATION_TONE_FREQ_HZ,
    CALIBRATION_TONE_LEVEL_DBFS, CalibrationToneGenerator, CalibrationToneMeasurement,
    measure_calibration_tone,
};
