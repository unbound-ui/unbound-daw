use std::collections::{BTreeMap, BTreeSet};

use super::types::{
    DEFAULT_ISRC_LEN, MANIFEST_VERSION, MAX_PAYLOAD_BYTES, WatermarkAuditManifest,
    WatermarkIdentity, WatermarkPayloadError, WatermarkPayloadFrame, WatermarkScheme,
};

const PAYLOAD_MAGIC: [u8; 4] = [b'U', b'W', b'M', 1];
const CRC32_POLY_REFLECTED: u32 = 0xEDB8_8320;

fn crc32_update(mut crc: u32, bytes: &[u8]) -> u32 {
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (CRC32_POLY_REFLECTED & mask);
        }
    }
    crc
}

pub fn compute_frame_crc32(frame_index: u32, scheme: WatermarkScheme, payload_bits: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFF_u32;
    crc = crc32_update(crc, &frame_index.to_be_bytes());
    crc = crc32_update(crc, &[scheme.tag_byte()]);
    let bit_len = u32::try_from(payload_bits.len()).unwrap_or(u32::MAX);
    crc = crc32_update(crc, &bit_len.to_be_bytes());
    crc = crc32_update(crc, payload_bits);
    !crc
}

fn is_valid_isrc(isrc: &str) -> bool {
    let bytes = isrc.as_bytes();
    if bytes.len() != DEFAULT_ISRC_LEN {
        return false;
    }
    for (idx, &b) in bytes.iter().enumerate() {
        let ok = match idx {
            0..=1 => b.is_ascii_uppercase(),
            2..=4 => b.is_ascii_uppercase() || b.is_ascii_digit(),
            5..=11 => b.is_ascii_digit(),
            _ => false,
        };
        if !ok {
            return false;
        }
    }
    true
}

pub fn validate_identity(identity: &WatermarkIdentity) -> Result<(), WatermarkPayloadError> {
    if identity.owner_id.trim().is_empty() {
        return Err(WatermarkPayloadError::EmptyOwnerId);
    }
    if !is_valid_isrc(&identity.isrc) {
        return Err(WatermarkPayloadError::InvalidIsrcFormat);
    }
    Ok(())
}

fn encode_identity_bytes(
    identity: &WatermarkIdentity,
    scheme: WatermarkScheme,
) -> Result<Vec<u8>, WatermarkPayloadError> {
    validate_identity(identity)?;

    let owner_bytes = identity.owner_id.as_bytes();
    let license_bytes = identity.license_id.as_bytes();
    let estimated = PAYLOAD_MAGIC
        .len()
        .saturating_add(1)
        .saturating_add(DEFAULT_ISRC_LEN)
        .saturating_add(4)
        .saturating_add(owner_bytes.len())
        .saturating_add(4)
        .saturating_add(license_bytes.len())
        .saturating_add(8);

    if estimated > MAX_PAYLOAD_BYTES {
        return Err(WatermarkPayloadError::PayloadTooLarge {
            actual: estimated,
            max: MAX_PAYLOAD_BYTES,
        });
    }

    let owner_len =
        u32::try_from(owner_bytes.len()).map_err(|_| WatermarkPayloadError::PayloadTooLarge {
            actual: estimated,
            max: MAX_PAYLOAD_BYTES,
        })?;
    let license_len =
        u32::try_from(license_bytes.len()).map_err(|_| WatermarkPayloadError::PayloadTooLarge {
            actual: estimated,
            max: MAX_PAYLOAD_BYTES,
        })?;

    let mut out = Vec::with_capacity(estimated);
    out.extend_from_slice(&PAYLOAD_MAGIC);
    out.push(scheme.tag_byte());
    out.extend_from_slice(identity.isrc.as_bytes());
    out.extend_from_slice(&owner_len.to_be_bytes());
    out.extend_from_slice(owner_bytes);
    out.extend_from_slice(&license_len.to_be_bytes());
    out.extend_from_slice(license_bytes);
    out.extend_from_slice(&identity.issued_epoch_sec.to_be_bytes());
    Ok(out)
}

fn bytes_to_bits(bytes: &[u8]) -> Vec<u8> {
    let mut bits = Vec::with_capacity(bytes.len().saturating_mul(8));
    for &byte in bytes {
        for shift in (0..8).rev() {
            bits.push((byte >> shift) & 1);
        }
    }
    bits
}

fn bits_to_bytes(bits: &[u8]) -> Result<Vec<u8>, WatermarkPayloadError> {
    if !bits.len().is_multiple_of(8) {
        return Err(WatermarkPayloadError::SerdeError(
            "水印比特流长度不是 8 的整数倍".to_string(),
        ));
    }
    let mut bytes = Vec::with_capacity(bits.len() / 8);
    for chunk in bits.as_chunks::<8>().0 {
        let mut value = 0_u8;
        for &bit in chunk {
            if bit > 1 {
                return Err(WatermarkPayloadError::SerdeError(
                    "水印比特流包含非法非二值元素".to_string(),
                ));
            }
            value = (value << 1) | bit;
        }
        bytes.push(value);
    }
    Ok(bytes)
}

fn read_u32_be(bytes: &[u8], cursor: &mut usize) -> Result<u32, WatermarkPayloadError> {
    let end = cursor
        .checked_add(4)
        .ok_or_else(|| WatermarkPayloadError::SerdeError("载荷长度字段越界".to_string()))?;
    let slice = bytes
        .get(*cursor..end)
        .ok_or_else(|| WatermarkPayloadError::SerdeError("载荷数据截断".to_string()))?;
    let array: [u8; 4] = slice
        .try_into()
        .map_err(|_| WatermarkPayloadError::SerdeError("载荷整数解码失败".to_string()))?;
    *cursor = end;
    Ok(u32::from_be_bytes(array))
}

fn read_u64_be(bytes: &[u8], cursor: &mut usize) -> Result<u64, WatermarkPayloadError> {
    let end = cursor
        .checked_add(8)
        .ok_or_else(|| WatermarkPayloadError::SerdeError("载荷时间戳字段越界".to_string()))?;
    let slice = bytes
        .get(*cursor..end)
        .ok_or_else(|| WatermarkPayloadError::SerdeError("载荷时间戳数据截断".to_string()))?;
    let array: [u8; 8] = slice
        .try_into()
        .map_err(|_| WatermarkPayloadError::SerdeError("载荷时间戳解码失败".to_string()))?;
    *cursor = end;
    Ok(u64::from_be_bytes(array))
}

fn read_utf8_len_prefixed(
    bytes: &[u8],
    cursor: &mut usize,
    field_name: &str,
) -> Result<String, WatermarkPayloadError> {
    let len = usize::try_from(read_u32_be(bytes, cursor)?)
        .map_err(|_| WatermarkPayloadError::SerdeError(format!("{field_name} 长度超出平台范围")))?;
    let end = cursor
        .checked_add(len)
        .ok_or_else(|| WatermarkPayloadError::SerdeError(format!("{field_name} 数据范围越界")))?;
    let slice = bytes
        .get(*cursor..end)
        .ok_or_else(|| WatermarkPayloadError::SerdeError(format!("{field_name} 数据截断")))?;
    *cursor = end;
    String::from_utf8(slice.to_vec())
        .map_err(|e| WatermarkPayloadError::SerdeError(format!("{field_name} 非合法 UTF-8：{e}")))
}

fn decode_identity_bytes(
    bytes: &[u8],
) -> Result<(WatermarkIdentity, WatermarkScheme), WatermarkPayloadError> {
    if bytes.len()
        < PAYLOAD_MAGIC
            .len()
            .saturating_add(1)
            .saturating_add(DEFAULT_ISRC_LEN)
    {
        return Err(WatermarkPayloadError::SerdeError(
            "载荷字节长度不足".to_string(),
        ));
    }
    let magic = bytes
        .get(..PAYLOAD_MAGIC.len())
        .ok_or_else(|| WatermarkPayloadError::SerdeError("载荷魔数缺失".to_string()))?;
    if magic != PAYLOAD_MAGIC {
        return Err(WatermarkPayloadError::SerdeError(
            "载荷魔数或版本不匹配".to_string(),
        ));
    }
    let mut cursor = PAYLOAD_MAGIC.len();
    let scheme_tag = *bytes
        .get(cursor)
        .ok_or_else(|| WatermarkPayloadError::SerdeError("载荷方案标识缺失".to_string()))?;
    let scheme = WatermarkScheme::from_tag_byte(scheme_tag)
        .ok_or_else(|| WatermarkPayloadError::SerdeError("未知水印方案标识".to_string()))?;
    cursor = cursor.saturating_add(1);

    let isrc_end = cursor.saturating_add(DEFAULT_ISRC_LEN);
    let isrc_bytes = bytes
        .get(cursor..isrc_end)
        .ok_or_else(|| WatermarkPayloadError::SerdeError("载荷 ISRC 字段截断".to_string()))?;
    let isrc = String::from_utf8(isrc_bytes.to_vec())
        .map_err(|e| WatermarkPayloadError::SerdeError(format!("ISRC 非合法 UTF-8：{e}")))?;
    cursor = isrc_end;

    let owner_id = read_utf8_len_prefixed(bytes, &mut cursor, "owner_id")?;
    let license_id = read_utf8_len_prefixed(bytes, &mut cursor, "license_id")?;
    let issued_epoch_sec = read_u64_be(bytes, &mut cursor)?;

    if cursor != bytes.len() {
        return Err(WatermarkPayloadError::SerdeError(
            "载荷尾部存在未解析字节".to_string(),
        ));
    }

    let identity = WatermarkIdentity {
        isrc,
        owner_id,
        license_id,
        issued_epoch_sec,
    };
    validate_identity(&identity)?;
    Ok((identity, scheme))
}

pub fn encode_identity_frames(
    identity: &WatermarkIdentity,
    scheme: WatermarkScheme,
    max_bits_per_frame: usize,
) -> Result<WatermarkAuditManifest, WatermarkPayloadError> {
    let raw_bytes = encode_identity_bytes(identity, scheme)?;
    let all_bits = bytes_to_bits(&raw_bytes);

    if max_bits_per_frame == 0 {
        return Err(WatermarkPayloadError::PayloadTooLarge {
            actual: all_bits.len(),
            max: 0,
        });
    }

    let mut frames = BTreeMap::new();
    for (idx, chunk) in all_bits.chunks(max_bits_per_frame).enumerate() {
        let frame_index =
            u32::try_from(idx).map_err(|_| WatermarkPayloadError::PayloadTooLarge {
                actual: all_bits.len(),
                max: MAX_PAYLOAD_BYTES.saturating_mul(8),
            })?;
        let payload_bits = chunk.to_vec();
        let checksum_crc32 = compute_frame_crc32(frame_index, scheme, &payload_bits);
        frames.insert(
            frame_index,
            WatermarkPayloadFrame {
                frame_index,
                scheme,
                payload_bits,
                checksum_crc32,
            },
        );
    }

    let mut tags = BTreeSet::new();
    tags.insert(format!("scheme:{}", scheme.label_zh()));
    tags.insert(format!("version:v{MANIFEST_VERSION}"));

    Ok(WatermarkAuditManifest {
        version: MANIFEST_VERSION,
        identity: identity.clone(),
        frames,
        tags,
    })
}

pub fn verify_manifest_integrity(
    manifest: &WatermarkAuditManifest,
) -> Result<(), WatermarkPayloadError> {
    validate_identity(&manifest.identity)?;
    if manifest.frames.is_empty() {
        return Err(WatermarkPayloadError::SerdeError(
            "清单不包含任何水印帧".to_string(),
        ));
    }

    let mut scheme_seen: Option<WatermarkScheme> = None;
    let mut all_bits = Vec::new();
    let mut expected_index = 0_u32;

    for (&key_idx, frame) in &manifest.frames {
        if key_idx != expected_index || frame.frame_index != key_idx {
            let actual = compute_frame_crc32(key_idx, frame.scheme, &frame.payload_bits);
            return Err(WatermarkPayloadError::ChecksumMismatch {
                expected: frame.checksum_crc32,
                actual,
            });
        }
        let actual_crc = compute_frame_crc32(frame.frame_index, frame.scheme, &frame.payload_bits);
        if actual_crc != frame.checksum_crc32 {
            return Err(WatermarkPayloadError::ChecksumMismatch {
                expected: frame.checksum_crc32,
                actual: actual_crc,
            });
        }
        if let Some(prev) = scheme_seen {
            if prev != frame.scheme {
                return Err(WatermarkPayloadError::SerdeError(
                    "清单内存在不一致的水印方案帧".to_string(),
                ));
            }
        } else {
            scheme_seen = Some(frame.scheme);
        }
        all_bits.extend_from_slice(&frame.payload_bits);
        expected_index = expected_index.saturating_add(1);
    }

    let scheme = scheme_seen
        .ok_or_else(|| WatermarkPayloadError::SerdeError("清单缺少水印方案信息".to_string()))?;
    let decoded_bytes = bits_to_bytes(&all_bits)?;
    let expected_bytes = encode_identity_bytes(&manifest.identity, scheme)?;
    if decoded_bytes != expected_bytes {
        let expected_crc = compute_frame_crc32(0, scheme, &bytes_to_bits(&expected_bytes));
        let actual_crc = compute_frame_crc32(0, scheme, &all_bits);
        return Err(WatermarkPayloadError::ChecksumMismatch {
            expected: expected_crc,
            actual: actual_crc,
        });
    }

    Ok(())
}

pub fn decode_identity_frames(
    manifest: &WatermarkAuditManifest,
) -> Result<(WatermarkIdentity, WatermarkScheme), WatermarkPayloadError> {
    verify_manifest_integrity(manifest)?;
    let mut all_bits = Vec::new();
    for frame in manifest.frames.values() {
        all_bits.extend_from_slice(&frame.payload_bits);
    }
    let raw_bytes = bits_to_bytes(&all_bits)?;
    decode_identity_bytes(&raw_bytes)
}

pub fn serialize_manifest_json(
    manifest: &WatermarkAuditManifest,
) -> Result<String, WatermarkPayloadError> {
    serde_json::to_string_pretty(manifest)
        .map_err(|e| WatermarkPayloadError::SerdeError(e.to_string()))
}

pub fn deserialize_manifest_json(
    raw: &str,
) -> Result<WatermarkAuditManifest, WatermarkPayloadError> {
    let manifest: WatermarkAuditManifest =
        serde_json::from_str(raw).map_err(|e| WatermarkPayloadError::SerdeError(e.to_string()))?;
    Ok(manifest)
}
