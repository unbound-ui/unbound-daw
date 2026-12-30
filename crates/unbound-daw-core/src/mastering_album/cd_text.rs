use super::metadata_codes::{validate_album_isrc_uniqueness, validate_upc_ean};
use super::types::{MAX_ALBUM_TRACKS, MasteringAlbumError, MasteringAlbumProjectState};

pub const CD_TEXT_PACK_SIZE: usize = 18;
pub const CD_TEXT_PAYLOAD_SIZE: usize = 12;
pub const CD_TEXT_MAX_PACKS: usize = 256;

pub const PACK_TYPE_TITLE: u8 = 0x80;
pub const PACK_TYPE_PERFORMER: u8 = 0x81;
pub const PACK_TYPE_SONGWRITER: u8 = 0x82;
pub const PACK_TYPE_COMPOSER: u8 = 0x83;
pub const PACK_TYPE_ARRANGER: u8 = 0x84;
pub const PACK_TYPE_MESSAGE: u8 = 0x85;
pub const PACK_TYPE_UPC_ISRC: u8 = 0x8E;
pub const PACK_TYPE_SIZE_INFO: u8 = 0x8F;

#[must_use]
pub fn crc16_ccitt(data: &[u8]) -> u16 {
    let mut crc: u16 = 0x0000;
    for &byte in data {
        crc ^= u16::from(byte) << 8;
        for _ in 0..8 {
            if (crc & 0x8000) != 0 {
                crc = (crc << 1) ^ 0x1021;
            } else {
                crc <<= 1;
            }
        }
    }
    crc ^ 0xFFFF
}

pub fn build_cd_text_packs(
    state: &MasteringAlbumProjectState,
) -> Result<Vec<u8>, MasteringAlbumError> {
    if state.tracks.is_empty() {
        return Err(MasteringAlbumError::EmptyAlbum);
    }
    if state.tracks.len() > MAX_ALBUM_TRACKS {
        return Err(MasteringAlbumError::TooManyTracks {
            count: state.tracks.len(),
            max: MAX_ALBUM_TRACKS,
        });
    }

    let normalized_upc = match state.metadata.upc_ean.as_deref() {
        Some(raw) if !raw.trim().is_empty() => Some(validate_upc_ean(raw)?),
        _ => None,
    };
    let normalized_isrcs = validate_album_isrc_uniqueness(&state.tracks)?;

    let mut packs: Vec<[u8; CD_TEXT_PACK_SIZE]> = Vec::new();
    let mut type_counts = [0_u8; 16];

    let titles = collect_strings(&state.metadata.album_title, &state.tracks, |t| &t.title);
    append_text_group(PACK_TYPE_TITLE, &titles, &mut packs, &mut type_counts)?;

    let performers = collect_strings(&state.metadata.album_artist, &state.tracks, |t| {
        &t.performer
    });
    append_text_group(
        PACK_TYPE_PERFORMER,
        &performers,
        &mut packs,
        &mut type_counts,
    )?;

    let songwriters = collect_strings("", &state.tracks, |t| &t.songwriter);
    if songwriters.iter().any(|s| !s.is_empty()) {
        append_text_group(
            PACK_TYPE_SONGWRITER,
            &songwriters,
            &mut packs,
            &mut type_counts,
        )?;
    }

    let composers = collect_strings("", &state.tracks, |t| &t.composer);
    if composers.iter().any(|s| !s.is_empty()) {
        append_text_group(PACK_TYPE_COMPOSER, &composers, &mut packs, &mut type_counts)?;
    }

    let arrangers = collect_strings("", &state.tracks, |t| &t.arranger);
    if arrangers.iter().any(|s| !s.is_empty()) {
        append_text_group(PACK_TYPE_ARRANGER, &arrangers, &mut packs, &mut type_counts)?;
    }

    let messages = collect_strings(&state.metadata.copyright_notice, &state.tracks, |t| {
        &t.message
    });
    if messages.iter().any(|s| !s.is_empty()) {
        append_text_group(PACK_TYPE_MESSAGE, &messages, &mut packs, &mut type_counts)?;
    }

    let mut upc_isrc_entries = Vec::with_capacity(state.tracks.len() + 1);
    upc_isrc_entries.push(normalized_upc.unwrap_or_default());
    for idx in 0..state.tracks.len() {
        let track_num = u8::try_from(idx + 1).unwrap_or(u8::MAX);
        upc_isrc_entries.push(
            normalized_isrcs
                .get(&track_num)
                .cloned()
                .unwrap_or_default(),
        );
    }
    if upc_isrc_entries.iter().any(|s| !s.is_empty()) {
        append_text_group(
            PACK_TYPE_UPC_ISRC,
            &upc_isrc_entries,
            &mut packs,
            &mut type_counts,
        )?;
    }

    append_size_info_packs(
        state.tracks.len() as u8,
        state.metadata.language_code,
        &mut packs,
        &mut type_counts,
    )?;

    let mut out = Vec::with_capacity(packs.len() * CD_TEXT_PACK_SIZE);
    for pack in packs {
        out.extend_from_slice(&pack);
    }
    Ok(out)
}

pub fn verify_cd_text_packs(bytes: &[u8]) -> Result<usize, MasteringAlbumError> {
    if bytes.is_empty() || !bytes.len().is_multiple_of(CD_TEXT_PACK_SIZE) {
        return Err(MasteringAlbumError::CdTextVerificationFailed {
            reason: format!("字节长度 {} 不是 18 的正整数倍", bytes.len()),
        });
    }

    let pack_count = bytes.len() / CD_TEXT_PACK_SIZE;
    if pack_count > CD_TEXT_MAX_PACKS {
        return Err(MasteringAlbumError::CdTextOverflow {
            pack_count,
            max_packs: CD_TEXT_MAX_PACKS,
        });
    }

    for (idx, chunk) in bytes.as_chunks::<CD_TEXT_PACK_SIZE>().0.iter().enumerate() {
        let expected_crc = crc16_ccitt(&chunk[..16]);
        let stored_crc = u16::from_be_bytes([chunk[16], chunk[17]]);
        if expected_crc != stored_crc {
            return Err(MasteringAlbumError::CdTextVerificationFailed {
                reason: format!("第 {idx} 个数据包校验值不匹配"),
            });
        }
        if usize::from(chunk[2]) != idx {
            return Err(MasteringAlbumError::CdTextVerificationFailed {
                reason: format!("第 {idx} 个数据包序号不连续"),
            });
        }
    }

    Ok(pack_count)
}

fn collect_strings<'a, F>(
    album_value: &'a str,
    tracks: &'a [super::types::AlbumTrackEntry],
    extractor: F,
) -> Vec<String>
where
    F: Fn(&'a super::types::AlbumTrackEntry) -> &'a str,
{
    let mut out = Vec::with_capacity(tracks.len() + 1);
    out.push(album_value.to_string());
    for track in tracks {
        out.push(extractor(track).to_string());
    }
    out
}

fn append_text_group(
    pack_type: u8,
    entries: &[String],
    packs: &mut Vec<[u8; CD_TEXT_PACK_SIZE]>,
    type_counts: &mut [u8; 16],
) -> Result<(), MasteringAlbumError> {
    let mut payload = [0_u8; CD_TEXT_PAYLOAD_SIZE];
    let mut payload_len: usize = 0;
    let mut pack_start_track: u8 = 0;
    let mut pack_start_char_pos: u8 = 0;

    for (track_idx, text) in entries.iter().enumerate() {
        let track_num = u8::try_from(track_idx).unwrap_or(u8::MAX);
        let bytes = text.as_bytes();

        for (char_pos, &byte) in bytes.iter().chain(std::iter::once(&0_u8)).enumerate() {
            if payload_len == 0 {
                pack_start_track = track_num;
                pack_start_char_pos = char_pos.min(15) as u8;
            }
            payload[payload_len] = byte;
            payload_len += 1;

            if payload_len == CD_TEXT_PAYLOAD_SIZE {
                push_pack(
                    pack_type,
                    pack_start_track,
                    pack_start_char_pos,
                    payload,
                    packs,
                    type_counts,
                )?;
                payload = [0_u8; CD_TEXT_PAYLOAD_SIZE];
                payload_len = 0;
            }
        }
    }

    if payload_len > 0 {
        push_pack(
            pack_type,
            pack_start_track,
            pack_start_char_pos,
            payload,
            packs,
            type_counts,
        )?;
    }

    Ok(())
}

fn append_size_info_packs(
    last_track_number: u8,
    language_code: u8,
    packs: &mut Vec<[u8; CD_TEXT_PACK_SIZE]>,
    type_counts: &mut [u8; 16],
) -> Result<(), MasteringAlbumError> {
    let size_idx = usize::from(PACK_TYPE_SIZE_INFO - 0x80);
    type_counts[size_idx] = 3;
    let total_packs_after = packs.len() + 3;
    if total_packs_after > CD_TEXT_MAX_PACKS {
        return Err(MasteringAlbumError::CdTextOverflow {
            pack_count: total_packs_after,
            max_packs: CD_TEXT_MAX_PACKS,
        });
    }
    let last_seq = (total_packs_after - 1) as u8;

    let pack0 = [
        0x00,
        1,
        last_track_number,
        0x00,
        type_counts[0],
        type_counts[1],
        type_counts[2],
        type_counts[3],
        type_counts[4],
        type_counts[5],
        type_counts[6],
        type_counts[7],
    ];
    let pack1 = [
        type_counts[8],
        type_counts[9],
        type_counts[10],
        type_counts[11],
        type_counts[12],
        type_counts[13],
        type_counts[14],
        type_counts[15],
        last_seq,
        0,
        0,
        0,
    ];
    let pack2 = [0, 0, 0, 0, language_code, 0, 0, 0, 0, 0, 0, 0];

    for (sub_idx, payload) in [pack0, pack1, pack2].into_iter().enumerate() {
        let seq = u8::try_from(packs.len()).map_err(|_| MasteringAlbumError::CdTextOverflow {
            pack_count: packs.len() + 1,
            max_packs: CD_TEXT_MAX_PACKS,
        })?;
        let mut raw = [0_u8; CD_TEXT_PACK_SIZE];
        raw[0] = PACK_TYPE_SIZE_INFO;
        raw[1] = sub_idx as u8;
        raw[2] = seq;
        raw[3] = 0;
        raw[4..16].copy_from_slice(&payload);
        let crc = crc16_ccitt(&raw[..16]);
        let crc_bytes = crc.to_be_bytes();
        raw[16] = crc_bytes[0];
        raw[17] = crc_bytes[1];
        packs.push(raw);
    }

    Ok(())
}

fn push_pack(
    pack_type: u8,
    track_number: u8,
    char_pos: u8,
    payload: [u8; CD_TEXT_PAYLOAD_SIZE],
    packs: &mut Vec<[u8; CD_TEXT_PACK_SIZE]>,
    type_counts: &mut [u8; 16],
) -> Result<(), MasteringAlbumError> {
    if packs.len() + 3 >= CD_TEXT_MAX_PACKS {
        return Err(MasteringAlbumError::CdTextOverflow {
            pack_count: packs.len() + 4,
            max_packs: CD_TEXT_MAX_PACKS,
        });
    }
    let seq = u8::try_from(packs.len()).map_err(|_| MasteringAlbumError::CdTextOverflow {
        pack_count: packs.len() + 1,
        max_packs: CD_TEXT_MAX_PACKS,
    })?;
    let mut raw = [0_u8; CD_TEXT_PACK_SIZE];
    raw[0] = pack_type;
    raw[1] = track_number & 0x7F;
    raw[2] = seq;
    raw[3] = char_pos & 0x0F;
    raw[4..16].copy_from_slice(&payload);
    let crc = crc16_ccitt(&raw[..16]);
    let crc_bytes = crc.to_be_bytes();
    raw[16] = crc_bytes[0];
    raw[17] = crc_bytes[1];
    packs.push(raw);

    let type_idx = usize::from(pack_type.saturating_sub(0x80));
    if type_idx < type_counts.len() {
        type_counts[type_idx] = type_counts[type_idx].saturating_add(1);
    }
    Ok(())
}
