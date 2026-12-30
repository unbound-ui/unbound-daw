mod chunk_writer;
mod dither_stream;
mod error;
mod pipeline;
mod preflight;
mod progress;
mod spec;
mod tail_trim;

#[cfg(test)]
mod tests;

pub use chunk_writer::{
    FinalizedWavFile, StreamingWavWriter, hash_file_sha256_streaming, temp_path_for,
};
pub use dither_stream::StreamingDitherState;
pub use error::StreamingStemExportError;
pub use pipeline::{
    ExportPass, StemExportArtifact, StreamingStemExportReport, StreamingStemPipeline,
    StreamingStemSource,
};
pub use preflight::{
    CHECKPOINT_OVERHEAD_BYTES, DiskSpacePrecheck, DiskSpacePrecheckReport, DiskSpaceProbe,
    FixedDiskSpaceProbe, StemByteEstimate, WAV_HEADER_BYTES,
};
pub use progress::{
    ExportCancellationToken, ExportCheckpointEntry, ExportCheckpointJournal, ExportProgressEvent,
    ExportStage,
};
pub use spec::{
    DEFAULT_CHUNK_FRAMES, DEFAULT_DISK_SAFETY_MARGIN_PERCENT, DEFAULT_FADE_OUT_MS,
    DEFAULT_MAX_TAIL_SECS, DEFAULT_SILENCE_HOLD_MS, DEFAULT_TAIL_THRESHOLD_DBFS,
    DEFAULT_TRUE_PEAK_CEILING_DBTP, LoudnessTarget, MAX_ALLOWED_TAIL_SECS, MAX_CHUNK_FRAMES,
    MAX_DISK_SAFETY_MARGIN_PERCENT, MAX_SAMPLE_RATE_HZ, MAX_TARGET_LUFS,
    MAX_TRUE_PEAK_CEILING_DBTP, MIN_CHUNK_FRAMES, MIN_SAMPLE_RATE_HZ, MIN_TARGET_LUFS,
    MIN_TRUE_PEAK_CEILING_DBTP, PEAK_BUFFER_BUDGET_BYTES, RELEASE_TARGET_LUFS,
    STREAMING_TARGET_LUFS, StemTargetDescriptor, StreamDitherMode, StreamingBitDepth,
    StreamingStemExportSpec, TailTrimConfig,
};
pub use tail_trim::{TailTrimDecision, TailTrimScanner, apply_tail_fade_in_place};
