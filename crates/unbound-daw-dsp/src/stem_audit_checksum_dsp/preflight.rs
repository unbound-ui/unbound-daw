use crate::crc32c::ChunkCrc32c;
use crate::digest::{
    SHA256_DIGEST_LEN, SHA256_HEX_LEN, StreamingDigest256, constant_time_eq_bytes,
};

pub const MAX_SAFE_TRUE_PEAK_DBTP: f32 = -0.1;
pub const DEFAULT_DENORMAL_THRESHOLD: f32 = 1.0e-30;
const MIN_DB_FLOOR: f32 = -120.0;
const DC_OFFSET_WARNING_THRESHOLD: f32 = 0.01;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntegrityVerdict {
    Pass,
    Warning,
    Reject,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StemPreflightConfig {
    pub sample_rate_hz: u32,
    pub max_true_peak_dbtp: f32,
    pub denormal_threshold: f32,
    pub reject_on_nan_or_inf: bool,
    pub reject_on_true_peak_exceed: bool,
}

impl Default for StemPreflightConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000,
            max_true_peak_dbtp: MAX_SAFE_TRUE_PEAK_DBTP,
            denormal_threshold: DEFAULT_DENORMAL_THRESHOLD,
            reject_on_nan_or_inf: true,
            reject_on_true_peak_exceed: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RtChunkPreflightSummary {
    pub frame_count: usize,
    pub channel_count: usize,
    pub sample_peak_linear: f32,
    pub sample_peak_dbfs: f32,
    pub rms_dbfs: f32,
    pub nan_sample_count: u64,
    pub inf_sample_count: u64,
    pub denormal_sample_count: u64,
    pub dc_offset: f32,
    pub computed_crc32c: u32,
    pub computed_digest_bytes: [u8; SHA256_DIGEST_LEN],
    pub verdict: IntegrityVerdict,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StemChunkPreflightReport {
    pub frame_count: usize,
    pub channel_count: usize,
    pub sample_peak_linear: f32,
    pub sample_peak_dbfs: f32,
    pub rms_dbfs: f32,
    pub nan_sample_count: u64,
    pub inf_sample_count: u64,
    pub denormal_sample_count: u64,
    pub dc_offset: f32,
    pub computed_crc32c: u32,
    pub computed_digest_hex: String,
    pub verdict: IntegrityVerdict,
}

fn linear_to_dbfs(linear: f32) -> f32 {
    if !linear.is_finite() || linear <= 0.0 {
        return MIN_DB_FLOOR;
    }
    let db = 20.0 * linear.log10();
    if db < MIN_DB_FLOOR { MIN_DB_FLOOR } else { db }
}

fn evaluate_verdict(
    nan_count: u64,
    inf_count: u64,
    denormal_count: u64,
    sample_peak_dbfs: f32,
    dc_offset: f32,
    config: StemPreflightConfig,
) -> IntegrityVerdict {
    let has_non_finite = nan_count > 0 || inf_count > 0;
    let peak_exceeded =
        config.max_true_peak_dbtp.is_finite() && sample_peak_dbfs > config.max_true_peak_dbtp;

    if (has_non_finite && config.reject_on_nan_or_inf)
        || (peak_exceeded && config.reject_on_true_peak_exceed)
    {
        return IntegrityVerdict::Reject;
    }

    if has_non_finite
        || peak_exceeded
        || denormal_count > 0
        || dc_offset.abs() > DC_OFFSET_WARNING_THRESHOLD
    {
        return IntegrityVerdict::Warning;
    }

    IntegrityVerdict::Pass
}

pub fn analyze_interleaved_chunk_rt(
    samples: &[f32],
    channel_count: usize,
    config: StemPreflightConfig,
) -> RtChunkPreflightSummary {
    let mut crc = ChunkCrc32c::new();
    let mut digest = StreamingDigest256::new();

    let mut sample_peak_linear = 0.0f32;
    let mut sum_sq = 0.0f64;
    let mut sum = 0.0f64;
    let mut finite_count = 0u64;
    let mut nan_sample_count = 0u64;
    let mut inf_sample_count = 0u64;
    let mut denormal_sample_count = 0u64;

    let threshold = if config.denormal_threshold.is_finite() && config.denormal_threshold > 0.0 {
        config.denormal_threshold
    } else {
        DEFAULT_DENORMAL_THRESHOLD
    };

    for &sample in samples {
        let bits = sample.to_bits().to_le_bytes();
        crc.update(&bits);
        digest.update(&bits);

        if sample.is_nan() {
            nan_sample_count += 1;
            continue;
        }
        if sample.is_infinite() {
            inf_sample_count += 1;
            continue;
        }

        let abs = sample.abs();
        if abs > 0.0 && abs < threshold {
            denormal_sample_count += 1;
        }
        if abs > sample_peak_linear {
            sample_peak_linear = abs;
        }

        let wide = f64::from(sample);
        sum_sq += wide * wide;
        sum += wide;
        finite_count += 1;
    }

    let frame_count = if channel_count == 0 {
        0
    } else {
        samples.len() / channel_count
    };

    let (rms_linear, dc_offset) = if finite_count == 0 {
        (0.0f32, 0.0f32)
    } else {
        let inv = 1.0 / (finite_count as f64);
        ((sum_sq * inv).sqrt() as f32, (sum * inv) as f32)
    };

    let sample_peak_dbfs = linear_to_dbfs(sample_peak_linear);
    let rms_dbfs = linear_to_dbfs(rms_linear);
    let verdict = evaluate_verdict(
        nan_sample_count,
        inf_sample_count,
        denormal_sample_count,
        sample_peak_dbfs,
        dc_offset,
        config,
    );

    RtChunkPreflightSummary {
        frame_count,
        channel_count,
        sample_peak_linear,
        sample_peak_dbfs,
        rms_dbfs,
        nan_sample_count,
        inf_sample_count,
        denormal_sample_count,
        dc_offset,
        computed_crc32c: crc.finalize(),
        computed_digest_bytes: digest.finalize_bytes(),
        verdict,
    }
}

pub fn analyze_interleaved_chunk(
    samples: &[f32],
    channel_count: usize,
    config: StemPreflightConfig,
) -> StemChunkPreflightReport {
    let summary = analyze_interleaved_chunk_rt(samples, channel_count, config);
    const HEX_LOWER: &[u8; 16] = b"0123456789abcdef";
    let mut hex = [0u8; SHA256_HEX_LEN];
    for (idx, &byte) in summary.computed_digest_bytes.iter().enumerate() {
        hex[idx * 2] = HEX_LOWER[(byte >> 4) as usize];
        hex[idx * 2 + 1] = HEX_LOWER[(byte & 0x0F) as usize];
    }

    StemChunkPreflightReport {
        frame_count: summary.frame_count,
        channel_count: summary.channel_count,
        sample_peak_linear: summary.sample_peak_linear,
        sample_peak_dbfs: summary.sample_peak_dbfs,
        rms_dbfs: summary.rms_dbfs,
        nan_sample_count: summary.nan_sample_count,
        inf_sample_count: summary.inf_sample_count,
        denormal_sample_count: summary.denormal_sample_count,
        dc_offset: summary.dc_offset,
        computed_crc32c: summary.computed_crc32c,
        computed_digest_hex: String::from_utf8_lossy(&hex).into_owned(),
        verdict: summary.verdict,
    }
}

fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn decode_hex_digest(hex: &str) -> Option<[u8; SHA256_DIGEST_LEN]> {
    let raw = hex.as_bytes();
    if raw.len() != SHA256_HEX_LEN {
        return None;
    }
    let mut out = [0u8; SHA256_DIGEST_LEN];
    let mut idx = 0usize;
    while idx < SHA256_DIGEST_LEN {
        let hi = hex_nibble(raw[idx * 2])?;
        let lo = hex_nibble(raw[idx * 2 + 1])?;
        out[idx] = (hi << 4) | lo;
        idx += 1;
    }
    Some(out)
}

pub fn verify_chunk_checksum(
    bytes: &[u8],
    expected_crc32c: u32,
    expected_digest_hex: &str,
) -> bool {
    let Some(expected_digest) = decode_hex_digest(expected_digest_hex) else {
        return false;
    };
    let mut crc = ChunkCrc32c::new();
    crc.update(bytes);
    if crc.finalize() != expected_crc32c {
        return false;
    }
    let mut digest = StreamingDigest256::new();
    digest.update(bytes);
    let actual_digest = digest.finalize_bytes();
    constant_time_eq_bytes(&actual_digest, &expected_digest)
}

pub fn verify_f32_stem_frame(
    samples: &[f32],
    expected_crc32c: u32,
    expected_digest: &[u8; SHA256_DIGEST_LEN],
) -> bool {
    let mut crc = ChunkCrc32c::new();
    let mut digest = StreamingDigest256::new();
    for &sample in samples {
        let bits = sample.to_bits().to_le_bytes();
        crc.update(&bits);
        digest.update(&bits);
    }
    if crc.finalize() != expected_crc32c {
        return false;
    }
    let actual_digest = digest.finalize_bytes();
    constant_time_eq_bytes(&actual_digest, expected_digest)
}
