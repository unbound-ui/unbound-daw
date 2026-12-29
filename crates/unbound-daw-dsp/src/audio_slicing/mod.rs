pub mod crossfade_renderer;
pub mod drum_pad;
pub mod slicer;
pub mod strip_silence;

pub use crossfade_renderer::{
    CompiledSliceSequence, SlicePlaybackSegment, render_strip_silence_regions_block,
    render_strip_silence_regions_offline,
};
pub use drum_pad::{DrumPadSliceOutput, slice_to_drum_pad};
pub use slicer::{
    AudioSlicingDspError, build_audio_slice_plan, find_nearest_zero_crossing, slice_audio_buffer,
};
pub use strip_silence::strip_silence;
