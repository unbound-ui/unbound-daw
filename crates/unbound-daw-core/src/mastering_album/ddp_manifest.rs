use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::bundle::sha256_hex;

use super::cd_text::{build_cd_text_packs, verify_cd_text_packs};
use super::metadata_codes::{validate_album_isrc_uniqueness, validate_upc_ean};
use super::pq_table::build_and_validate_pq_table;
use super::types::{MasteringAlbumError, MasteringAlbumProjectState, PqMarker, PqMarkerKind};

pub const DDP_ID_SIZE: usize = 128;
pub const DDP_MS_RECORD_SIZE: usize = 128;
pub const DDP_PQ_RECORD_SIZE: usize = 64;
pub const DDP_FILE_ID: &str = "DDPID";
pub const DDP_FILE_MS: &str = "DDPMS";
pub const DDP_FILE_PQ: &str = "PQDESCR";
pub const DDP_FILE_CDTEXT: &str = "CDTEXT.BIN";
pub const DDP_FILE_IMAGE: &str = "IMAGE.DAT";

const CRC32_IEEE_POLY: u32 = 0xEDB8_8320;
const CD_SECTOR_BYTES: u64 = 2_352;

mod ddp_id_serde {
    use super::{DDP_ID_SIZE, Deserializer, Serializer};
    use serde::{Deserialize, Serialize};

    pub fn serialize<S>(bytes: &[u8; DDP_ID_SIZE], serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        bytes.as_slice().serialize(serializer)
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<[u8; DDP_ID_SIZE], D::Error>
    where
        D: Deserializer<'de>,
    {
        let vec = Vec::<u8>::deserialize(deserializer)?;
        if vec.len() != DDP_ID_SIZE {
            return Err(serde::de::Error::invalid_length(vec.len(), &"128 字节"));
        }
        let mut out = [0_u8; DDP_ID_SIZE];
        out.copy_from_slice(&vec);
        Ok(out)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DdpImageManifest {
    #[serde(with = "ddp_id_serde")]
    pub ddp_id_bytes: [u8; DDP_ID_SIZE],
    pub ddp_ms_records: Vec<String>,
    pub pq_descr_records: Vec<String>,
    pub cd_text_bytes: Vec<u8>,
    pub crc32_map: BTreeMap<String, u32>,
    pub sha256_map: BTreeMap<String, String>,
}

#[must_use]
pub fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ CRC32_IEEE_POLY;
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}

pub fn build_ddp_manifest(
    state: &MasteringAlbumProjectState,
    audio_image_sha256: &str,
    audio_image_crc32: u32,
    audio_image_bytes: u64,
) -> Result<DdpImageManifest, MasteringAlbumError> {
    let normalized_image_sha = validate_sha256_hex(audio_image_sha256)?;
    if audio_image_bytes == 0 {
        return Err(MasteringAlbumError::InvalidAudioImageDigest {
            reason: "音频镜像字节数必须大于 0".to_string(),
        });
    }

    let normalized_upc = match state.metadata.upc_ean.as_deref() {
        Some(raw) if !raw.trim().is_empty() => Some(validate_upc_ean(raw)?),
        _ => None,
    };
    let normalized_isrcs = validate_album_isrc_uniqueness(&state.tracks)?;
    let pq_markers = build_and_validate_pq_table(state)?;
    let cd_text_bytes = build_cd_text_packs(state)?;

    let ddp_id_bytes = build_ddp_id_block(
        normalized_upc.as_deref().unwrap_or(""),
        &state.metadata.catalog_number,
        state.tracks.len(),
    );

    let pq_descr_records = build_pq_descr_records(
        &pq_markers,
        normalized_upc.as_deref().unwrap_or(""),
        &normalized_isrcs,
    );
    let pq_bytes = concat_records_bytes(&pq_descr_records);

    let ddp_ms_records = build_ddp_ms_records(
        audio_image_bytes,
        pq_bytes.len() as u64,
        cd_text_bytes.len() as u64,
    );
    let ms_bytes = concat_records_bytes(&ddp_ms_records);

    let mut crc32_map = BTreeMap::new();
    crc32_map.insert(DDP_FILE_ID.to_string(), crc32_ieee(&ddp_id_bytes));
    crc32_map.insert(DDP_FILE_MS.to_string(), crc32_ieee(&ms_bytes));
    crc32_map.insert(DDP_FILE_PQ.to_string(), crc32_ieee(&pq_bytes));
    crc32_map.insert(DDP_FILE_CDTEXT.to_string(), crc32_ieee(&cd_text_bytes));
    crc32_map.insert(DDP_FILE_IMAGE.to_string(), audio_image_crc32);

    let mut sha256_map = BTreeMap::new();
    sha256_map.insert(DDP_FILE_ID.to_string(), sha256_hex(&ddp_id_bytes));
    sha256_map.insert(DDP_FILE_MS.to_string(), sha256_hex(&ms_bytes));
    sha256_map.insert(DDP_FILE_PQ.to_string(), sha256_hex(&pq_bytes));
    sha256_map.insert(DDP_FILE_CDTEXT.to_string(), sha256_hex(&cd_text_bytes));
    sha256_map.insert(DDP_FILE_IMAGE.to_string(), normalized_image_sha);

    Ok(DdpImageManifest {
        ddp_id_bytes,
        ddp_ms_records,
        pq_descr_records,
        cd_text_bytes,
        crc32_map,
        sha256_map,
    })
}

pub fn verify_ddp_manifest(manifest: &DdpImageManifest) -> Result<(), MasteringAlbumError> {
    if !manifest.ddp_id_bytes.starts_with(b"DDP 2.00") {
        return Err(MasteringAlbumError::DdpVerificationFailed {
            reason: "标头缺少 DDP 2.00 版本签名".to_string(),
        });
    }

    verify_cd_text_packs(&manifest.cd_text_bytes)?;

    let ms_bytes = concat_records_bytes(&manifest.ddp_ms_records);
    let pq_bytes = concat_records_bytes(&manifest.pq_descr_records);

    verify_entry(
        DDP_FILE_ID,
        &manifest.ddp_id_bytes,
        &manifest.crc32_map,
        &manifest.sha256_map,
    )?;
    verify_entry(
        DDP_FILE_MS,
        &ms_bytes,
        &manifest.crc32_map,
        &manifest.sha256_map,
    )?;
    verify_entry(
        DDP_FILE_PQ,
        &pq_bytes,
        &manifest.crc32_map,
        &manifest.sha256_map,
    )?;
    verify_entry(
        DDP_FILE_CDTEXT,
        &manifest.cd_text_bytes,
        &manifest.crc32_map,
        &manifest.sha256_map,
    )?;

    let Some(image_sha) = manifest.sha256_map.get(DDP_FILE_IMAGE) else {
        return Err(MasteringAlbumError::DdpVerificationFailed {
            reason: "缺少音频镜像文件摘要记录".to_string(),
        });
    };
    validate_sha256_hex(image_sha)?;
    if !manifest.crc32_map.contains_key(DDP_FILE_IMAGE) {
        return Err(MasteringAlbumError::DdpVerificationFailed {
            reason: "缺少音频镜像文件循环冗余校验记录".to_string(),
        });
    }

    Ok(())
}

#[must_use]
pub fn format_checksum_sha256_file(manifest: &DdpImageManifest) -> String {
    let mut out = String::new();
    for (name, digest) in &manifest.sha256_map {
        out.push_str(digest);
        out.push_str("  ");
        out.push_str(name);
        out.push('\n');
    }
    out
}

fn validate_sha256_hex(raw: &str) -> Result<String, MasteringAlbumError> {
    let trimmed = raw.trim();
    if trimmed.len() != 64 || !trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(MasteringAlbumError::InvalidAudioImageDigest {
            reason: "摘要必须为 64 位十六进制字符串".to_string(),
        });
    }
    Ok(trimmed.to_ascii_lowercase())
}

fn verify_entry(
    name: &str,
    bytes: &[u8],
    crc32_map: &BTreeMap<String, u32>,
    sha256_map: &BTreeMap<String, String>,
) -> Result<(), MasteringAlbumError> {
    let actual_crc = crc32_ieee(bytes);
    let Some(&stored_crc) = crc32_map.get(name) else {
        return Err(MasteringAlbumError::DdpVerificationFailed {
            reason: format!("缺少 {name} 的循环冗余校验值"),
        });
    };
    if actual_crc != stored_crc {
        return Err(MasteringAlbumError::DdpVerificationFailed {
            reason: format!("{name} 循环冗余校验不匹配"),
        });
    }

    let actual_sha = sha256_hex(bytes);
    let Some(stored_sha) = sha256_map.get(name) else {
        return Err(MasteringAlbumError::DdpVerificationFailed {
            reason: format!("缺少 {name} 的摘要值"),
        });
    };
    if actual_sha != *stored_sha {
        return Err(MasteringAlbumError::DdpVerificationFailed {
            reason: format!("{name} 内容摘要不匹配"),
        });
    }

    Ok(())
}

fn build_ddp_id_block(
    upc_ean: &str,
    catalog_number: &str,
    track_count: usize,
) -> [u8; DDP_ID_SIZE] {
    let mut block = [b' '; DDP_ID_SIZE];
    write_ascii_slice(&mut block, 0, b"DDP 2.00");
    write_ascii_slice(&mut block, 8, upc_ean.as_bytes());
    let mid = format!("TRK{:02}", track_count.min(99));
    write_ascii_slice(&mut block, 24, mid.as_bytes());
    write_ascii_slice(&mut block, 38, catalog_number.as_bytes());
    write_ascii_slice(&mut block, 95, b"UNBOUND-DAW-MASTER");
    block
}

fn build_ddp_ms_records(
    audio_image_bytes: u64,
    pq_bytes_len: u64,
    cd_text_bytes_len: u64,
) -> Vec<String> {
    let audio_sectors = audio_image_bytes.div_ceil(CD_SECTOR_BYTES);
    let pq_records = pq_bytes_len.div_ceil(DDP_PQ_RECORD_SIZE as u64);
    let cd_text_packs = cd_text_bytes_len.div_ceil(18);

    vec![
        format_ddp_ms_record("VVVM", "DA", audio_sectors, DDP_FILE_IMAGE),
        format_ddp_ms_record("VVVM", "PQ", pq_records, DDP_FILE_PQ),
        format_ddp_ms_record("VVVM", "CD", cd_text_packs, DDP_FILE_CDTEXT),
    ]
}

fn format_ddp_ms_record(mpv: &str, dst: &str, length: u64, filename: &str) -> String {
    let raw = format!("{mpv:<4}{dst:<2}{length:08}00000000{filename:<17}");
    pad_or_truncate_ascii(&raw, DDP_MS_RECORD_SIZE)
}

fn build_pq_descr_records(
    markers: &[PqMarker],
    upc_ean: &str,
    isrc_by_track: &BTreeMap<u8, String>,
) -> Vec<String> {
    let mut records = Vec::with_capacity(markers.len() + 1);
    let header_raw = format!("0000000000000000{upc_ean:<13}");
    records.push(pad_or_truncate_ascii(&header_raw, DDP_PQ_RECORD_SIZE));

    for marker in markers {
        let code = match marker.kind {
            PqMarkerKind::AlbumStart => "AS",
            PqMarkerKind::TrackPreGapStart => "PG",
            PqMarkerKind::TrackStart => "TS",
            PqMarkerKind::SubIndex(_) => "SI",
            PqMarkerKind::TrackEnd => "TE",
            PqMarkerKind::AlbumEnd => "AE",
            PqMarkerKind::HiddenTrackSplit => "HT",
        };
        let isrc = isrc_by_track
            .get(&marker.track_number)
            .map(String::as_str)
            .unwrap_or("");
        let raw = format!(
            "{:02}{:02}{:02}{:02}{:02}{}{:<12}",
            marker.track_number,
            marker.index_number,
            marker.timecode.minutes.min(99),
            marker.timecode.seconds,
            marker.timecode.frames,
            code,
            isrc
        );
        records.push(pad_or_truncate_ascii(&raw, DDP_PQ_RECORD_SIZE));
    }

    records
}

fn concat_records_bytes(records: &[String]) -> Vec<u8> {
    let total_len: usize = records.iter().map(String::len).sum();
    let mut out = Vec::with_capacity(total_len);
    for rec in records {
        out.extend_from_slice(rec.as_bytes());
    }
    out
}

fn write_ascii_slice(dest: &mut [u8], offset: usize, src: &[u8]) {
    if offset >= dest.len() {
        return;
    }
    let available = dest.len() - offset;
    let copy_len = src.len().min(available);
    for (idx, &byte) in src.iter().take(copy_len).enumerate() {
        dest[offset + idx] = if byte.is_ascii_graphic() || byte == b' ' {
            byte
        } else {
            b'?'
        };
    }
}

fn pad_or_truncate_ascii(input: &str, width: usize) -> String {
    let mut buf = vec![b' '; width];
    write_ascii_slice(&mut buf, 0, input.as_bytes());
    String::from_utf8(buf).unwrap_or_else(|_| " ".repeat(width))
}
