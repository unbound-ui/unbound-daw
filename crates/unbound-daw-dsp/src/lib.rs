pub mod demo;
pub mod kernel;
pub mod nodes;
pub mod offline;
pub mod plan;
pub mod registry;
pub mod telemetry;

use thiserror::Error;
use unbound_daw_core::id::PatchNodeId;
use unbound_daw_core::model::ModelError;
use unbound_daw_core::patch::{PatchError, ValueError};
use unbound_daw_core::timebase::TimebaseError;

pub use demo::{DEMO_BARS, DEMO_TOTAL_TICKS, build_demo_project};
pub use kernel::{BlockOutput, KernelEvent, LoopRegion, RenderKernel, SEEK_HARD_FADE_FRAMES};
pub use nodes::{
    DrumKit, DrumKitParams, NodeProcessor, NoteSource, POLY_MAX_VOICES, SoftLimiter,
    SoftLimiterParams, SvfFilter, SvfMode, SvfParams, SynthBass, SynthBassParams, SynthPoly,
    SynthPolyParams, Waveform,
};
pub use offline::{
    OfflineRenderConfig, OfflineRenderer, RenderedStereoBuffer, WavFormat, read_wav_stereo,
};
pub use plan::{
    CompiledNode, CompiledRenderPlan, CompiledTrack, MasterDcBlocker, MidiEventKind,
    ScheduledMidiEvent, equal_power_pan_gains,
};
pub use registry::{
    DspNodeRegistry, NODE_KIND_DRUM_KIT, NODE_KIND_FX_SOFT_LIMITER, NODE_KIND_FX_SVF_FILTER,
    NODE_KIND_OUTPUT, NODE_KIND_SYNTH_BASS, NODE_KIND_SYNTH_POLY, PORT_AUDIO_IN, PORT_AUDIO_OUT,
    PORT_MIDI_IN,
};
pub use telemetry::{
    AcousticReport, BandEnergies, KWeightingFilter, SILENCE_DBFS, ThreeBandCrossover,
    analyze_interleaved_stereo, analyze_stereo_slices, linear_to_dbfs,
};

pub const BLOCK_FRAMES: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RenderSeed(u64);

impl RenderSeed {
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    pub const fn get(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeterministicRng {
    state: u64,
}

impl DeterministicRng {
    pub const fn from_seed(seed: RenderSeed) -> Self {
        Self {
            state: seed.0 ^ 0x9E37_79B9_7F4A_7C15,
        }
    }

    pub const fn derive(seed: RenderSeed, salt: u64) -> Self {
        Self {
            state: seed.0 ^ salt.wrapping_mul(0xBF58_476D_1CE4_E5B9),
        }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn next_f64_unit(&mut self) -> f64 {
        let bits = self.next_u64() >> 11;
        (bits as f64) * (1.0 / ((1_u64 << 53) as f64))
    }

    pub fn next_f64_bipolar(&mut self) -> f64 {
        self.next_f64_unit() * 2.0 - 1.0
    }
}

#[derive(Debug, Error)]
pub enum DspError {
    #[error(transparent)]
    Model(#[from] ModelError),
    #[error(transparent)]
    Patch(#[from] PatchError),
    #[error(transparent)]
    Timebase(#[from] TimebaseError),
    #[error(transparent)]
    Value(#[from] ValueError),
    #[error("unsupported node kind '{0}'")]
    UnsupportedNodeKind(String),
    #[error("invalid parameter '{param}' on node {}", node_id.get())]
    InvalidParamValue { node_id: PatchNodeId, param: String },
    #[error("invalid loop range: start {start} must be strictly less than end {end}")]
    InvalidLoopRange { start: u64, end: u64 },
    #[error("invalid render range: start {start} must be strictly less than end {end}")]
    InvalidRenderRange { start: u64, end: u64 },
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("wav error: {0}")]
    Wav(String),
}
