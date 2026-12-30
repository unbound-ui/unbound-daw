use std::collections::{BTreeMap, BTreeSet};

use crate::bundle::sha256_hex;
use crate::content_pack::crypto_ed25519::{
    compute_merkle_root_sha256, compute_pack_signing_message, ed25519_sign, ed25519_verify,
};
use crate::content_pack::sandbox::{validate_pack_rel_path, validate_svg_asset};
use crate::content_pack::types::{
    ContentPackError, MAX_KEY_ID_LEN, MAX_MANIFEST_BYTES, PACK_FORMAT_VERSION,
    PACK_HEADER_FIXED_LEN, PACK_MAGIC, PackAssetEntry, PackAssetInput, PackAssetKind,
    PackManifestV1, PackMetadataDraft, PackPayloadEncoding, PackUnpackLimits, SignatureTrustLevel,
    TrustedKeyring, VerifiedPackArchive,
};

#[must_use]
pub fn rle_encode(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len());
    let mut idx = 0;
    while idx < input.len() {
        let byte = input[idx];
        let mut run = 1_usize;
        while idx + run < input.len() && input[idx + run] == byte && run < 128 {
            run += 1;
        }
        if run >= 3 {
            out.push(0x80 | ((run - 1) as u8));
            out.push(byte);
            idx += run;
        } else {
            let start = idx;
            let mut lit = 0_usize;
            while idx < input.len() && lit < 128 {
                let mut ahead = 1_usize;
                while idx + ahead < input.len() && input[idx + ahead] == input[idx] && ahead < 3 {
                    ahead += 1;
                }
                if ahead >= 3 && lit > 0 {
                    break;
                }
                idx += 1;
                lit += 1;
            }
            out.push((lit - 1) as u8);
            out.extend_from_slice(&input[start..start + lit]);
        }
    }
    out
}

pub fn rle_decode_bounded(
    encoded: &[u8],
    expected_len: usize,
    max_single_entry: usize,
    max_expansion_ratio: usize,
    path: &str,
) -> Result<Vec<u8>, ContentPackError> {
    if expected_len > max_single_entry {
        return Err(ContentPackError::SingleEntryTooLarge {
            path: path.to_string(),
            actual: expected_len,
            limit: max_single_entry,
        });
    }
    if encoded.is_empty() && expected_len > 0 {
        return Err(ContentPackError::InvalidCompressedPayload {
            path: path.to_string(),
            reason: "empty encoded stream",
        });
    }
    if !encoded.is_empty() && expected_len > encoded.len().saturating_mul(max_expansion_ratio) {
        return Err(ContentPackError::ExpansionRatioExceeded {
            path: path.to_string(),
            max_ratio: max_expansion_ratio,
        });
    }

    let mut out = Vec::with_capacity(expected_len.min(64 * 1024));
    let mut idx = 0_usize;
    while idx < encoded.len() {
        let ctrl = encoded[idx];
        idx += 1;
        if (ctrl & 0x80) != 0 {
            let run = usize::from(ctrl & 0x7f) + 1;
            if idx >= encoded.len() {
                return Err(ContentPackError::InvalidCompressedPayload {
                    path: path.to_string(),
                    reason: "truncated run byte",
                });
            }
            let val = encoded[idx];
            idx += 1;
            let next_len = out.len().saturating_add(run);
            if next_len > max_single_entry {
                return Err(ContentPackError::SingleEntryTooLarge {
                    path: path.to_string(),
                    actual: next_len,
                    limit: max_single_entry,
                });
            }
            if !encoded.is_empty() && next_len > encoded.len().saturating_mul(max_expansion_ratio) {
                return Err(ContentPackError::ExpansionRatioExceeded {
                    path: path.to_string(),
                    max_ratio: max_expansion_ratio,
                });
            }
            out.resize(next_len, val);
        } else {
            let lit = usize::from(ctrl & 0x7f) + 1;
            if idx.saturating_add(lit) > encoded.len() {
                return Err(ContentPackError::InvalidCompressedPayload {
                    path: path.to_string(),
                    reason: "truncated literal run",
                });
            }
            let next_len = out.len().saturating_add(lit);
            if next_len > max_single_entry {
                return Err(ContentPackError::SingleEntryTooLarge {
                    path: path.to_string(),
                    actual: next_len,
                    limit: max_single_entry,
                });
            }
            out.extend_from_slice(&encoded[idx..idx + lit]);
            idx += lit;
        }
    }

    if out.len() != expected_len {
        return Err(ContentPackError::InvalidCompressedPayload {
            path: path.to_string(),
            reason: "decoded length mismatch",
        });
    }
    Ok(out)
}

pub fn build_signed_pack(
    draft: &PackMetadataDraft,
    inputs: &[PackAssetInput],
    key_id: &str,
    signing_seed: &[u8; 32],
    limits: &PackUnpackLimits,
) -> Result<Vec<u8>, ContentPackError> {
    if draft.pack_id.trim().is_empty() || draft.display_name_zh.trim().is_empty() {
        return Err(ContentPackError::InvalidManifest(
            "pack_id and display_name_zh must be non-empty",
        ));
    }
    if key_id.is_empty() || key_id.len() > MAX_KEY_ID_LEN {
        return Err(ContentPackError::InvalidManifest("invalid key_id length"));
    }
    if inputs.len() > limits.max_entry_count {
        return Err(ContentPackError::TooManyEntries {
            actual: inputs.len(),
            limit: limits.max_entry_count,
        });
    }

    let mut sorted: Vec<&PackAssetInput> = inputs.iter().collect();
    sorted.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));

    let mut seen_lower = BTreeSet::new();
    let mut entries = Vec::with_capacity(sorted.len());
    let mut leaf_hashes = Vec::with_capacity(sorted.len());
    let mut encoded_frames = Vec::with_capacity(sorted.len());
    let mut total_uncompressed = 0_usize;

    for item in sorted {
        validate_pack_rel_path(&item.rel_path, limits)?;
        let lowered = item.rel_path.to_ascii_lowercase();
        if !seen_lower.insert(lowered) {
            return Err(ContentPackError::DuplicatePath(item.rel_path.clone()));
        }
        if item.kind == PackAssetKind::PackIconSvg {
            validate_svg_asset(&item.rel_path, &item.payload)?;
        }
        if item.payload.len() > limits.max_single_entry_bytes {
            return Err(ContentPackError::SingleEntryTooLarge {
                path: item.rel_path.clone(),
                actual: item.payload.len(),
                limit: limits.max_single_entry_bytes,
            });
        }
        total_uncompressed = total_uncompressed.saturating_add(item.payload.len());
        if total_uncompressed > limits.max_uncompressed_total_bytes {
            return Err(ContentPackError::TotalUncompressedTooLarge {
                actual: total_uncompressed,
                limit: limits.max_uncompressed_total_bytes,
            });
        }

        let digest_hex = sha256_hex(&item.payload);
        let stored_bytes = match item.encoding {
            PackPayloadEncoding::RawJson => item.payload.clone(),
            PackPayloadEncoding::RleBounded => {
                let compressed = rle_encode(&item.payload);
                if !compressed.is_empty()
                    && item.payload.len()
                        > compressed.len().saturating_mul(limits.max_expansion_ratio)
                {
                    return Err(ContentPackError::ExpansionRatioExceeded {
                        path: item.rel_path.clone(),
                        max_ratio: limits.max_expansion_ratio,
                    });
                }
                compressed
            }
        };

        leaf_hashes.push((item.rel_path.clone(), digest_hex.clone()));
        entries.push(PackAssetEntry {
            asset_id: item.asset_id.clone(),
            rel_path: item.rel_path.clone(),
            kind: item.kind,
            encoding: item.encoding,
            uncompressed_len: u32::try_from(item.payload.len()).map_err(|_| {
                ContentPackError::SingleEntryTooLarge {
                    path: item.rel_path.clone(),
                    actual: item.payload.len(),
                    limit: limits.max_single_entry_bytes,
                }
            })?,
            sha256_hex: digest_hex.clone(),
        });
        encoded_frames.push((
            item.rel_path.clone(),
            item.encoding,
            stored_bytes,
            item.payload.len(),
            hex_to_sha256_bytes(&digest_hex)?,
        ));
    }

    let merkle_root_sha256 = compute_merkle_root_sha256(&leaf_hashes);
    let manifest = PackManifestV1 {
        pack_id: draft.pack_id.clone(),
        semver: draft.semver,
        display_name_zh: draft.display_name_zh.clone(),
        publisher_zh: draft.publisher_zh.clone(),
        description_zh: draft.description_zh.clone(),
        category: draft.category,
        tags_zh: draft.tags_zh.clone(),
        min_daw_version: draft.min_daw_version,
        license_notice_zh: draft.license_notice_zh.clone(),
        entries,
        merkle_root_sha256: merkle_root_sha256.clone(),
    };

    let manifest_bytes = serde_json::to_vec(&manifest)?;
    if manifest_bytes.len() > MAX_MANIFEST_BYTES {
        return Err(ContentPackError::InvalidManifest("manifest exceeds limit"));
    }

    let sign_msg = compute_pack_signing_message(&manifest_bytes, &merkle_root_sha256);
    let signature = ed25519_sign(signing_seed, &sign_msg);

    let mut out = Vec::with_capacity(
        PACK_HEADER_FIXED_LEN + key_id.len() + manifest_bytes.len() + total_uncompressed,
    );
    out.extend_from_slice(&PACK_MAGIC);
    out.extend_from_slice(&PACK_FORMAT_VERSION.to_le_bytes());
    out.extend_from_slice(&0_u16.to_le_bytes());
    let key_id_len = u16::try_from(key_id.len())
        .map_err(|_| ContentPackError::InvalidManifest("key_id too long"))?;
    out.extend_from_slice(&key_id_len.to_le_bytes());
    out.extend_from_slice(&signature);
    let manifest_len = u32::try_from(manifest_bytes.len())
        .map_err(|_| ContentPackError::InvalidManifest("manifest too long"))?;
    out.extend_from_slice(&manifest_len.to_le_bytes());
    let entry_count = u32::try_from(encoded_frames.len())
        .map_err(|_| ContentPackError::InvalidManifest("entry_count overflow"))?;
    out.extend_from_slice(&entry_count.to_le_bytes());
    out.extend_from_slice(key_id.as_bytes());
    out.extend_from_slice(&manifest_bytes);

    for (rel_path, encoding, stored_bytes, uncompressed_len, sha_bytes) in encoded_frames {
        let path_len = u16::try_from(rel_path.len()).map_err(|_| ContentPackError::UnsafePath {
            path: rel_path.clone(),
            reason: "path length overflow",
        })?;
        let stored_len = u32::try_from(stored_bytes.len()).map_err(|_| {
            ContentPackError::SingleEntryTooLarge {
                path: rel_path.clone(),
                actual: stored_bytes.len(),
                limit: limits.max_single_entry_bytes,
            }
        })?;
        let uncomp_u32 =
            u32::try_from(uncompressed_len).map_err(|_| ContentPackError::SingleEntryTooLarge {
                path: rel_path.clone(),
                actual: uncompressed_len,
                limit: limits.max_single_entry_bytes,
            })?;
        out.extend_from_slice(&path_len.to_le_bytes());
        out.push(encoding.to_wire());
        out.extend_from_slice(&stored_len.to_le_bytes());
        out.extend_from_slice(&uncomp_u32.to_le_bytes());
        out.extend_from_slice(&sha_bytes);
        out.extend_from_slice(rel_path.as_bytes());
        out.extend_from_slice(&stored_bytes);
    }

    if out.len() > limits.max_archive_bytes {
        return Err(ContentPackError::ArchiveTooLarge {
            actual: out.len(),
            limit: limits.max_archive_bytes,
        });
    }
    Ok(out)
}

pub fn parse_and_verify_pack(
    archive_bytes: &[u8],
    keyring: &TrustedKeyring,
    limits: &PackUnpackLimits,
) -> Result<VerifiedPackArchive, ContentPackError> {
    if archive_bytes.len() > limits.max_archive_bytes {
        return Err(ContentPackError::ArchiveTooLarge {
            actual: archive_bytes.len(),
            limit: limits.max_archive_bytes,
        });
    }
    if archive_bytes.len() < PACK_HEADER_FIXED_LEN {
        return Err(ContentPackError::TruncatedArchive("header"));
    }
    if archive_bytes[..8] != PACK_MAGIC {
        return Err(ContentPackError::InvalidMagic);
    }

    let format_version = u16::from_le_bytes([archive_bytes[8], archive_bytes[9]]);
    if format_version != PACK_FORMAT_VERSION {
        return Err(ContentPackError::UnsupportedVersion(format_version));
    }

    let key_id_len = usize::from(u16::from_le_bytes([archive_bytes[12], archive_bytes[13]]));
    if key_id_len == 0 || key_id_len > MAX_KEY_ID_LEN {
        return Err(ContentPackError::UntrustedKey(String::new()));
    }

    let mut signature = [0_u8; 64];
    signature.copy_from_slice(&archive_bytes[14..78]);

    let manifest_len = u32::from_le_bytes([
        archive_bytes[78],
        archive_bytes[79],
        archive_bytes[80],
        archive_bytes[81],
    ]) as usize;
    let entry_count = u32::from_le_bytes([
        archive_bytes[82],
        archive_bytes[83],
        archive_bytes[84],
        archive_bytes[85],
    ]) as usize;

    if manifest_len == 0 || manifest_len > MAX_MANIFEST_BYTES {
        return Err(ContentPackError::InvalidManifest(
            "manifest length out of bounds",
        ));
    }
    if entry_count > limits.max_entry_count {
        return Err(ContentPackError::TooManyEntries {
            actual: entry_count,
            limit: limits.max_entry_count,
        });
    }

    let mut cursor = PACK_HEADER_FIXED_LEN;
    if cursor.saturating_add(key_id_len) > archive_bytes.len() {
        return Err(ContentPackError::TruncatedArchive("key_id"));
    }
    let key_id = std::str::from_utf8(&archive_bytes[cursor..cursor + key_id_len])
        .map_err(|_| ContentPackError::InvalidManifest("non-utf8 key_id"))?
        .to_string();
    cursor += key_id_len;

    if cursor.saturating_add(manifest_len) > archive_bytes.len() {
        return Err(ContentPackError::TruncatedArchive("manifest"));
    }
    let manifest_bytes = &archive_bytes[cursor..cursor + manifest_len];
    cursor += manifest_len;

    let manifest: PackManifestV1 = serde_json::from_slice(manifest_bytes)?;
    if manifest.entries.len() != entry_count {
        return Err(ContentPackError::InvalidManifest(
            "header entry_count differs from manifest entries",
        ));
    }

    let key_entry = keyring
        .get(&key_id)
        .ok_or_else(|| ContentPackError::UntrustedKey(key_id.clone()))?;
    let sign_msg = compute_pack_signing_message(manifest_bytes, &manifest.merkle_root_sha256);
    if !ed25519_verify(&key_entry.public_key, &sign_msg, &signature) {
        return Err(ContentPackError::InvalidSignature);
    }

    let trust_level = if key_entry.is_official {
        SignatureTrustLevel::OfficialVerified
    } else {
        SignatureTrustLevel::UserTrustedPublisher
    };

    let mut seen_lower = BTreeSet::new();
    let mut assets = BTreeMap::new();
    let mut leaf_hashes = Vec::with_capacity(entry_count);
    let mut total_uncompressed = 0_usize;

    for expected_entry in &manifest.entries {
        if cursor.saturating_add(2 + 1 + 4 + 4 + 32) > archive_bytes.len() {
            return Err(ContentPackError::TruncatedArchive("entry header"));
        }
        let path_len = usize::from(u16::from_le_bytes([
            archive_bytes[cursor],
            archive_bytes[cursor + 1],
        ]));
        let encoding = PackPayloadEncoding::from_wire(archive_bytes[cursor + 2])?;
        let stored_len = u32::from_le_bytes([
            archive_bytes[cursor + 3],
            archive_bytes[cursor + 4],
            archive_bytes[cursor + 5],
            archive_bytes[cursor + 6],
        ]) as usize;
        let uncompressed_len = u32::from_le_bytes([
            archive_bytes[cursor + 7],
            archive_bytes[cursor + 8],
            archive_bytes[cursor + 9],
            archive_bytes[cursor + 10],
        ]) as usize;
        let mut frame_sha256 = [0_u8; 32];
        frame_sha256.copy_from_slice(&archive_bytes[cursor + 11..cursor + 43]);
        cursor += 43;

        if cursor.saturating_add(path_len) > archive_bytes.len() {
            return Err(ContentPackError::TruncatedArchive("entry path"));
        }
        let rel_path = std::str::from_utf8(&archive_bytes[cursor..cursor + path_len])
            .map_err(|_| ContentPackError::UnsafePath {
                path: String::new(),
                reason: "non-utf8 path",
            })?
            .to_string();
        cursor += path_len;

        validate_pack_rel_path(&rel_path, limits)?;
        let lowered = rel_path.to_ascii_lowercase();
        if !seen_lower.insert(lowered) {
            return Err(ContentPackError::DuplicatePath(rel_path));
        }
        if rel_path != expected_entry.rel_path
            || encoding != expected_entry.encoding
            || uncompressed_len != expected_entry.uncompressed_len as usize
        {
            return Err(ContentPackError::ManifestEntryMismatch(rel_path));
        }
        if uncompressed_len > limits.max_single_entry_bytes {
            return Err(ContentPackError::SingleEntryTooLarge {
                path: rel_path,
                actual: uncompressed_len,
                limit: limits.max_single_entry_bytes,
            });
        }
        if cursor.saturating_add(stored_len) > archive_bytes.len() {
            return Err(ContentPackError::TruncatedArchive("entry payload"));
        }
        let stored_slice = &archive_bytes[cursor..cursor + stored_len];
        cursor += stored_len;

        let payload = match encoding {
            PackPayloadEncoding::RawJson => {
                if stored_len != uncompressed_len {
                    return Err(ContentPackError::InvalidCompressedPayload {
                        path: rel_path,
                        reason: "raw length mismatch",
                    });
                }
                stored_slice.to_vec()
            }
            PackPayloadEncoding::RleBounded => rle_decode_bounded(
                stored_slice,
                uncompressed_len,
                limits.max_single_entry_bytes,
                limits.max_expansion_ratio,
                &rel_path,
            )?,
        };

        total_uncompressed = total_uncompressed.saturating_add(payload.len());
        if total_uncompressed > limits.max_uncompressed_total_bytes {
            return Err(ContentPackError::TotalUncompressedTooLarge {
                actual: total_uncompressed,
                limit: limits.max_uncompressed_total_bytes,
            });
        }

        if expected_entry.kind == PackAssetKind::PackIconSvg {
            validate_svg_asset(&rel_path, &payload)?;
        }

        let actual_sha = sha256_hex(&payload);
        let frame_sha_hex = sha256_bytes_to_hex(&frame_sha256);
        if actual_sha != expected_entry.sha256_hex || actual_sha != frame_sha_hex {
            return Err(ContentPackError::EntryHashMismatch {
                path: rel_path,
                expected: expected_entry.sha256_hex.clone(),
                actual: actual_sha,
            });
        }

        leaf_hashes.push((rel_path.clone(), actual_sha));
        assets.insert(rel_path, payload);
    }

    if cursor != archive_bytes.len() {
        return Err(ContentPackError::TrailingBytes(
            archive_bytes.len() - cursor,
        ));
    }

    let computed_merkle = compute_merkle_root_sha256(&leaf_hashes);
    if computed_merkle != manifest.merkle_root_sha256 {
        return Err(ContentPackError::MerkleRootMismatch {
            expected: manifest.merkle_root_sha256.clone(),
            actual: computed_merkle,
        });
    }

    Ok(VerifiedPackArchive {
        key_id,
        trust_level,
        manifest,
        manifest_sha256_hex: sha256_hex(manifest_bytes),
        assets,
        total_uncompressed_bytes: total_uncompressed,
    })
}

fn hex_to_sha256_bytes(hex: &str) -> Result<[u8; 32], ContentPackError> {
    if hex.len() != 64 {
        return Err(ContentPackError::InvalidManifest(
            "sha256 hex must be 64 chars",
        ));
    }
    let raw = hex.as_bytes();
    let mut out = [0_u8; 32];
    for i in 0..32 {
        let hi = hex_nibble(raw[2 * i])
            .ok_or(ContentPackError::InvalidManifest("invalid sha256 hex"))?;
        let lo = hex_nibble(raw[2 * i + 1])
            .ok_or(ContentPackError::InvalidManifest("invalid sha256 hex"))?;
        out[i] = (hi << 4) | lo;
    }
    Ok(out)
}

const fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn sha256_bytes_to_hex(bytes: &[u8; 32]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(64);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}
