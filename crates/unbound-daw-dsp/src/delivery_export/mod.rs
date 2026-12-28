mod error;
mod flac_codec;
mod loudness_norm;
mod report;
mod spec;
mod stem_exporter;

pub use error::DeliveryExportError;
pub use flac_codec::{
    DecodedFlacStereo, FLAC_DEFAULT_BLOCK_SIZE, FLAC_STREAM_MARKER, FlacStreamInfo, crc8_flac,
    crc16_flac, decode_flac_stereo, encode_flac_stereo_f32, encode_flac_stereo_pcm,
    quantize_f32_to_pcm_i32, verify_flac_bytes,
};
pub use loudness_norm::{NormalizedAudioResult, normalize_stereo_loudness};
pub use report::{DeliveryExportReport, DeliveryFileEntry};
pub use spec::{
    DEFAULT_TRUE_PEAK_CEILING_DBTP, DeliveryAudioFormat, DeliveryExportMode, DeliveryExportSpec,
    LoudnessNormalizationTarget, MAX_DELIVERY_SAMPLE_RATE_HZ, MAX_TARGET_LUFS,
    MAX_TRUE_PEAK_CEILING_DBTP, MIN_DELIVERY_SAMPLE_RATE_HZ, MIN_TARGET_LUFS,
    MIN_TRUE_PEAK_CEILING_DBTP, RELEASE_TARGET_LUFS, STREAMING_TARGET_LUFS,
};
pub use stem_exporter::{
    atomic_write_bytes, encode_wav_stereo_bytes, render_delivery_export, sanitize_file_slug,
};
