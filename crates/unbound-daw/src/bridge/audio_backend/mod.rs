mod driver;
pub mod hardware_prefs;
mod snapshot;
mod synth_params;
mod telemetry;

pub(crate) use driver::{ActiveAudioBackend, init_audio_engine, step_manual_blocks};
pub(crate) use telemetry::build_workspace_telemetry;
