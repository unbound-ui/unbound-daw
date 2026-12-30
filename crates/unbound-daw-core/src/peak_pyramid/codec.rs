use crate::peak_pyramid::model::{
    PeakContentFingerprint, PeakLodBucket, PeakLodLevel, PeakPyramid, PeakPyramidError,
};
use crate::peak_pyramid::{
    MAX_BUCKETS_PER_LEVEL, PEAK_LOD_BUCKET_SIZES, PEAK_LOD_LEVELS, UDPEAK_MAGIC, UDPEAK_VERSION_V1,
};

const HEADER_BYTES: usize = 4 + 2 + 2 + 8 + 8 + 8 + 4 + 2 + 2 + 8 + PEAK_LOD_LEVELS * 8;
const BUCKET_WIRE_BYTES: usize = 24;
const TRAILER_CRC_BYTES: usize = 4;

#[must_use]
pub fn crc32_ieee(bytes: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

pub fn encode_udpeak_v1(pyramid: &PeakPyramid) -> Result<Vec<u8>, PeakPyramidError> {
    pyramid.validate()?;
    let total_buckets = pyramid.total_bucket_count();
    let payload_bytes = total_buckets
        .checked_mul(BUCKET_WIRE_BYTES)
        .and_then(|v| v.checked_add(HEADER_BYTES + TRAILER_CRC_BYTES))
        .ok_or(PeakPyramidError::PayloadTooLarge {
            actual_bytes: usize::MAX,
            max_bytes: usize::MAX,
        })?;

    let mut out = Vec::with_capacity(payload_bytes);
    out.extend_from_slice(&UDPEAK_MAGIC);
    out.extend_from_slice(&UDPEAK_VERSION_V1.to_le_bytes());
    out.extend_from_slice(&0_u16.to_le_bytes());
    out.extend_from_slice(&pyramid.fingerprint.content_hash_fnv1a.to_le_bytes());
    out.extend_from_slice(&pyramid.fingerprint.source_file_bytes.to_le_bytes());
    out.extend_from_slice(&pyramid.fingerprint.source_mtime_secs.to_le_bytes());
    out.extend_from_slice(&pyramid.sample_rate_hz.to_le_bytes());
    out.extend_from_slice(&pyramid.channels.to_le_bytes());
    out.extend_from_slice(&(PEAK_LOD_LEVELS as u16).to_le_bytes());
    out.extend_from_slice(&pyramid.total_frames.to_le_bytes());

    for level in &pyramid.levels {
        out.extend_from_slice(&level.bucket_frames.to_le_bytes());
        out.extend_from_slice(&(level.buckets.len() as u32).to_le_bytes());
    }

    for level in &pyramid.levels {
        for bucket in &level.buckets {
            out.extend_from_slice(&bucket.min_l.to_le_bytes());
            out.extend_from_slice(&bucket.max_l.to_le_bytes());
            out.extend_from_slice(&bucket.rms_l.to_le_bytes());
            out.extend_from_slice(&bucket.min_r.to_le_bytes());
            out.extend_from_slice(&bucket.max_r.to_le_bytes());
            out.extend_from_slice(&bucket.rms_r.to_le_bytes());
        }
    }

    let checksum = crc32_ieee(&out);
    out.extend_from_slice(&checksum.to_le_bytes());
    Ok(out)
}

pub fn decode_udpeak_v1(bytes: &[u8], max_bytes: usize) -> Result<PeakPyramid, PeakPyramidError> {
    if bytes.len() > max_bytes {
        return Err(PeakPyramidError::PayloadTooLarge {
            actual_bytes: bytes.len(),
            max_bytes,
        });
    }
    if bytes.len() < HEADER_BYTES + TRAILER_CRC_BYTES {
        return Err(PeakPyramidError::TruncatedPayload);
    }

    let body_len = bytes.len() - TRAILER_CRC_BYTES;
    let body = &bytes[..body_len];
    let expected_crc = read_u32_le(bytes, body_len)?;
    let actual_crc = crc32_ieee(body);
    if expected_crc != actual_crc {
        return Err(PeakPyramidError::ChecksumMismatch {
            expected: expected_crc,
            actual: actual_crc,
        });
    }

    if body[..4] != UDPEAK_MAGIC {
        return Err(PeakPyramidError::InvalidMagic);
    }
    let version = read_u16_le(body, 4)?;
    if version != UDPEAK_VERSION_V1 {
        return Err(PeakPyramidError::UnsupportedVersion { version });
    }

    let fingerprint = PeakContentFingerprint {
        content_hash_fnv1a: read_u64_le(body, 8)?,
        source_file_bytes: read_u64_le(body, 16)?,
        source_mtime_secs: read_u64_le(body, 24)?,
    };
    let sample_rate_hz = read_u32_le(body, 32)?;
    let channels = read_u16_le(body, 36)?;
    let level_count = usize::from(read_u16_le(body, 38)?);
    if level_count != PEAK_LOD_LEVELS {
        return Err(PeakPyramidError::InvalidLevelCount {
            expected: PEAK_LOD_LEVELS,
            actual: level_count,
        });
    }
    let total_frames = read_u64_le(body, 40)?;

    let mut level_specs = [(0_u32, 0_usize); PEAK_LOD_LEVELS];
    let mut cursor = 48usize;
    let mut expected_bucket_bytes = 0usize;
    for (idx, spec) in level_specs.iter_mut().enumerate() {
        let bucket_frames = read_u32_le(body, cursor)?;
        let bucket_count = read_u32_le(body, cursor + 4)? as usize;
        cursor += 8;

        if bucket_frames != PEAK_LOD_BUCKET_SIZES[idx] {
            return Err(PeakPyramidError::InvalidBucketSize {
                level_index: idx,
                expected: PEAK_LOD_BUCKET_SIZES[idx],
                actual: bucket_frames,
            });
        }
        if bucket_count > MAX_BUCKETS_PER_LEVEL {
            return Err(PeakPyramidError::BucketCountExceeded {
                level_index: idx,
                count: bucket_count,
                max_allowed: MAX_BUCKETS_PER_LEVEL,
            });
        }
        let level_bytes = bucket_count
            .checked_mul(BUCKET_WIRE_BYTES)
            .ok_or(PeakPyramidError::TruncatedPayload)?;
        expected_bucket_bytes = expected_bucket_bytes
            .checked_add(level_bytes)
            .ok_or(PeakPyramidError::TruncatedPayload)?;
        *spec = (bucket_frames, bucket_count);
    }

    if cursor.saturating_add(expected_bucket_bytes) != body.len() {
        return Err(PeakPyramidError::TruncatedPayload);
    }

    let mut levels_vec: Vec<PeakLodLevel> = Vec::with_capacity(PEAK_LOD_LEVELS);
    for (bucket_frames, bucket_count) in level_specs {
        let mut buckets = Vec::with_capacity(bucket_count);
        for _ in 0..bucket_count {
            let bucket = PeakLodBucket {
                min_l: read_f32_le(body, cursor)?,
                max_l: read_f32_le(body, cursor + 4)?,
                rms_l: read_f32_le(body, cursor + 8)?,
                min_r: read_f32_le(body, cursor + 12)?,
                max_r: read_f32_le(body, cursor + 16)?,
                rms_r: read_f32_le(body, cursor + 20)?,
            };
            cursor += BUCKET_WIRE_BYTES;
            if !bucket.is_valid() {
                return Err(PeakPyramidError::NonFiniteOrInvalidBucket);
            }
            buckets.push(bucket);
        }
        levels_vec.push(PeakLodLevel {
            bucket_frames,
            buckets,
        });
    }

    let levels: [PeakLodLevel; PEAK_LOD_LEVELS] =
        levels_vec
            .try_into()
            .map_err(|_| PeakPyramidError::InvalidLevelCount {
                expected: PEAK_LOD_LEVELS,
                actual: 0,
            })?;

    PeakPyramid::new(fingerprint, sample_rate_hz, channels, total_frames, levels)
}

fn read_u16_le(bytes: &[u8], offset: usize) -> Result<u16, PeakPyramidError> {
    let slice = bytes
        .get(offset..offset + 2)
        .ok_or(PeakPyramidError::TruncatedPayload)?;
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32_le(bytes: &[u8], offset: usize) -> Result<u32, PeakPyramidError> {
    let slice = bytes
        .get(offset..offset + 4)
        .ok_or(PeakPyramidError::TruncatedPayload)?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_u64_le(bytes: &[u8], offset: usize) -> Result<u64, PeakPyramidError> {
    let slice = bytes
        .get(offset..offset + 8)
        .ok_or(PeakPyramidError::TruncatedPayload)?;
    Ok(u64::from_le_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

fn read_f32_le(bytes: &[u8], offset: usize) -> Result<f32, PeakPyramidError> {
    let slice = bytes
        .get(offset..offset + 4)
        .ok_or(PeakPyramidError::TruncatedPayload)?;
    Ok(f32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}
