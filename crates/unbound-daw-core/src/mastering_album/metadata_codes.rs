use std::collections::{BTreeMap, BTreeSet};

use super::types::{AlbumTrackEntry, MasteringAlbumError};

pub fn validate_isrc(raw: &str) -> Result<String, MasteringAlbumError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(MasteringAlbumError::InvalidIsrc {
            raw: raw.to_string(),
            reason: "编码为空".to_string(),
        });
    }

    let compact: String = if trimmed.contains('-') {
        let parts: Vec<&str> = trimmed.split('-').collect();
        if parts.len() != 4
            || parts[0].len() != 2
            || parts[1].len() != 3
            || parts[2].len() != 2
            || parts[3].len() != 5
        {
            return Err(MasteringAlbumError::InvalidIsrc {
                raw: raw.to_string(),
                reason: "连字符分段必须符合 2-3-2-5 结构".to_string(),
            });
        }
        parts.concat()
    } else {
        trimmed.to_string()
    };

    if compact.len() != 12 || !compact.is_ascii() {
        return Err(MasteringAlbumError::InvalidIsrc {
            raw: raw.to_string(),
            reason: "去除连字符后长度必须为 12 位有效字符".to_string(),
        });
    }

    let bytes = compact.as_bytes();
    if !bytes[0].is_ascii_uppercase() || !bytes[1].is_ascii_uppercase() {
        return Err(MasteringAlbumError::InvalidIsrc {
            raw: raw.to_string(),
            reason: "前 2 位国家码必须为大写拉丁字母".to_string(),
        });
    }

    for &b in &bytes[2..5] {
        if !(b.is_ascii_uppercase() || b.is_ascii_digit()) {
            return Err(MasteringAlbumError::InvalidIsrc {
                raw: raw.to_string(),
                reason: "第 3 至 5 位注册者码必须为大写字母或数字".to_string(),
            });
        }
    }

    for &b in &bytes[5..7] {
        if !b.is_ascii_digit() {
            return Err(MasteringAlbumError::InvalidIsrc {
                raw: raw.to_string(),
                reason: "第 6 至 7 位年份码必须为数字".to_string(),
            });
        }
    }

    for &b in &bytes[7..12] {
        if !b.is_ascii_digit() {
            return Err(MasteringAlbumError::InvalidIsrc {
                raw: raw.to_string(),
                reason: "后 5 位顺序号必须为数字".to_string(),
            });
        }
    }

    Ok(compact)
}

#[must_use]
pub fn format_isrc_hyphenated(normalized_12: &str) -> String {
    if normalized_12.len() == 12 && normalized_12.is_ascii() {
        format!(
            "{}-{}-{}-{}",
            &normalized_12[0..2],
            &normalized_12[2..5],
            &normalized_12[5..7],
            &normalized_12[7..12]
        )
    } else {
        normalized_12.to_string()
    }
}

pub fn validate_album_isrc_uniqueness(
    tracks: &[AlbumTrackEntry],
) -> Result<BTreeMap<u8, String>, MasteringAlbumError> {
    let mut seen = BTreeSet::new();
    let mut normalized_by_track = BTreeMap::new();

    for (idx, track) in tracks.iter().enumerate() {
        let track_number = u8::try_from(idx + 1).unwrap_or(u8::MAX);
        if let Some(raw_isrc) = track.isrc.as_deref() {
            let normalized = validate_isrc(raw_isrc)?;
            if !seen.insert(normalized.clone()) {
                return Err(MasteringAlbumError::DuplicateIsrc { isrc: normalized });
            }
            normalized_by_track.insert(track_number, normalized);
        }
    }

    Ok(normalized_by_track)
}

pub fn validate_upc_ean(raw: &str) -> Result<String, MasteringAlbumError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(MasteringAlbumError::InvalidUpcEan {
            raw: raw.to_string(),
            reason: "条码为空".to_string(),
        });
    }

    let mut digits = String::with_capacity(trimmed.len());
    for ch in trimmed.chars() {
        if ch.is_ascii_digit() {
            digits.push(ch);
        } else if ch == '-' || ch == ' ' {
            continue;
        } else {
            return Err(MasteringAlbumError::InvalidUpcEan {
                raw: raw.to_string(),
                reason: "仅允许数字及可选分隔符".to_string(),
            });
        }
    }

    if digits.len() != 12 && digits.len() != 13 {
        return Err(MasteringAlbumError::InvalidUpcEan {
            raw: raw.to_string(),
            reason: "长度必须为 12 位或 13 位数字".to_string(),
        });
    }

    let expected_check = if digits.len() == 13 {
        compute_ean13_check_digit(&digits.as_bytes()[..12])
    } else {
        let mut padded = [b'0'; 12];
        padded[1..12].copy_from_slice(&digits.as_bytes()[..11]);
        compute_ean13_check_digit(&padded)
    };

    let actual_check = digits.as_bytes()[digits.len() - 1] - b'0';
    if actual_check != expected_check {
        return Err(MasteringAlbumError::InvalidUpcEan {
            raw: raw.to_string(),
            reason: format!("校验位错误，期望 {expected_check}，实际 {actual_check}"),
        });
    }

    Ok(digits)
}

#[must_use]
pub fn compute_ean13_check_digit(first_12_ascii_digits: &[u8]) -> u8 {
    let mut sum: u32 = 0;
    for (idx, &byte) in first_12_ascii_digits.iter().take(12).enumerate() {
        let digit = u32::from(byte.saturating_sub(b'0'));
        let weight = if idx % 2 == 0 { 1 } else { 3 };
        sum += digit * weight;
    }
    ((10 - (sum % 10)) % 10) as u8
}
