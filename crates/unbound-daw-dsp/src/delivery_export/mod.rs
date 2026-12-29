mod bundle_exporter;
mod certificate;
mod dither;
mod error;
mod flac_codec;
mod loudness_norm;
mod mp3_codec;
mod presets;
mod report;
mod spec;
mod stem_exporter;
mod true_peak_limiter;
mod vorbis_codec;

pub use bundle_exporter::{
    StreamingBundleResult, encode_streaming_audio_bytes, preset_from_id,
    render_streaming_delivery_bundle,
};
pub use certificate::{
    CertificateFileChecksum, LoudnessComplianceCertificate, LoudnessMetrics,
    PlatformComplianceBadge, compute_loudness_metrics, evaluate_platform_compliance_badges,
};
pub use dither::{
    QuantizationErrorStats, analyze_quantization_error, dequantize_pcm_to_f32,
    quantize_stereo_with_dither,
};
pub use error::DeliveryExportError;
pub use flac_codec::{
    DecodedFlacStereo, FLAC_DEFAULT_BLOCK_SIZE, FLAC_STREAM_MARKER, FlacStreamInfo, crc8_flac,
    crc16_flac, decode_flac_stereo, encode_flac_stereo_f32, encode_flac_stereo_pcm,
    quantize_f32_to_pcm_i32, verify_flac_bytes,
};
pub use loudness_norm::{NormalizedAudioResult, normalize_stereo_loudness};
pub use mp3_codec::{
    DecodedMp3Stereo, MP3_DEFAULT_BITRATE_KBPS, MP3_SAMPLES_PER_FRAME, Mp3StreamInfo,
    decode_mp3_stereo, encode_mp3_stereo, verify_mp3_bytes,
};
pub use presets::{
    APPLE_MUSIC_CEILING_DBTP, APPLE_MUSIC_TARGET_LUFS, CLUB_CEILING_DBTP, CLUB_TARGET_LUFS,
    DitherMode, SPOTIFY_CEILING_DBTP, SPOTIFY_TARGET_LUFS, StreamingDeliveryFormat,
    StreamingDeliverySpec, StreamingPlatformPreset,
};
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
pub use true_peak_limiter::{
    TruePeakLimitResult, TruePeakLimiterConfig, apply_oversampled_lookahead_limiter,
};
pub use vorbis_codec::{
    DecodedOggVorbisStereo, OGG_CAPTURE_PATTERN, OggVorbisInfo, crc32_ogg,
    decode_ogg_vorbis_stereo, encode_ogg_vorbis_stereo, verify_ogg_vorbis_bytes,
};
