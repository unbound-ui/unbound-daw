use std::collections::BTreeMap;

use crate::ddp_package_manifest::checksum::{
    crc16_ccitt, format_checksums_manifest, verify_checksums_manifest,
};
use crate::ddp_package_manifest::ddpid_ddpms::{encode_ddpid, encode_ddpms, verify_ddpid_ddpms};
use crate::ddp_package_manifest::model::{
    DdpEncodedArtifacts, DdpPackageDescriptor, DdpSpecError, frames_to_red_book_time,
    validate_descriptor,
};

pub const CD_TEXT_PACK_BYTES: usize = 18;
const CD_TEXT_PAYLOAD_BYTES: usize = 12;

fn push_pq_line(
    out: &mut Vec<u8>,
    track_code: &str,
    index_code: &str,
    flags: u8,
    frame: u64,
    isrc: &str,
) -> Result<(), DdpSpecError> {
    let time = frames_to_red_book_time(frame)?;
    let line = format!(
        "PQ {track_code} {index_code} {flags:02X} {} {:<12}\n",
        time.format_mm_ss_ff(),
        isrc
    );
    out.extend_from_slice(line.as_bytes());
    Ok(())
}

pub fn encode_ddppq(desc: &DdpPackageDescriptor) -> Result<Vec<u8>, DdpSpecError> {
    validate_descriptor(desc)?;
    let mut out = Vec::new();
    push_pq_line(&mut out, "00", "01", 0x01, 0, "")?;
    for track in &desc.tracks {
        let mut flags = 0x01u8;
        if track.copy_permitted {
            flags |= 0x20;
        }
        if track.pre_emphasis {
            flags |= 0x10;
        }
        let track_code = format!("{:02}", track.track_number);
        let isrc = track.isrc.as_deref().unwrap_or("");
        if track.pre_gap_frames > 0 {
            push_pq_line(&mut out, &track_code, "00", flags, track.index0_frame, isrc)?;
        }
        push_pq_line(&mut out, &track_code, "01", flags, track.index1_frame, isrc)?;
    }
    push_pq_line(&mut out, "AA", "01", 0x01, desc.total_disc_frames, "")?;
    Ok(out)
}

fn push_cd_text_field(
    out: &mut Vec<u8>,
    pack_type: u8,
    track_number: u8,
    sequence: &mut u8,
    text: &str,
) {
    let mut bytes = text.as_bytes().to_vec();
    bytes.push(0);
    let mut offset = 0usize;
    while offset < bytes.len() {
        let mut pack = [0u8; CD_TEXT_PACK_BYTES];
        pack[0] = pack_type;
        pack[1] = track_number;
        pack[2] = *sequence;
        pack[3] = (offset.min(15)) as u8;
        let remain = (bytes.len() - offset).min(CD_TEXT_PAYLOAD_BYTES);
        pack[4..4 + remain].copy_from_slice(&bytes[offset..offset + remain]);
        let crc = crc16_ccitt(&pack[..16]);
        pack[16..18].copy_from_slice(&crc.to_be_bytes());
        out.extend_from_slice(&pack);
        *sequence = sequence.wrapping_add(1);
        offset += remain;
    }
}

pub fn encode_cd_text(desc: &DdpPackageDescriptor) -> Result<Vec<u8>, DdpSpecError> {
    validate_descriptor(desc)?;
    let mut out = Vec::new();
    let mut seq = 0u8;

    push_cd_text_field(&mut out, 0x80, 0, &mut seq, &desc.album_cd_text.title);
    push_cd_text_field(&mut out, 0x81, 0, &mut seq, &desc.album_cd_text.performer);
    push_cd_text_field(&mut out, 0x82, 0, &mut seq, &desc.album_cd_text.songwriter);
    push_cd_text_field(&mut out, 0x83, 0, &mut seq, &desc.album_cd_text.composer);
    push_cd_text_field(&mut out, 0x85, 0, &mut seq, &desc.album_cd_text.message);

    for track in &desc.tracks {
        push_cd_text_field(
            &mut out,
            0x80,
            track.track_number,
            &mut seq,
            &track.cd_text.title,
        );
        push_cd_text_field(
            &mut out,
            0x81,
            track.track_number,
            &mut seq,
            &track.cd_text.performer,
        );
        push_cd_text_field(
            &mut out,
            0x82,
            track.track_number,
            &mut seq,
            &track.cd_text.songwriter,
        );
        push_cd_text_field(
            &mut out,
            0x83,
            track.track_number,
            &mut seq,
            &track.cd_text.composer,
        );
        push_cd_text_field(
            &mut out,
            0x85,
            track.track_number,
            &mut seq,
            &track.cd_text.message,
        );
    }

    Ok(out)
}

pub fn verify_cd_text_crc(cd_text_bytes: &[u8]) -> Result<(), DdpSpecError> {
    if cd_text_bytes.is_empty() || cd_text_bytes.len() % CD_TEXT_PACK_BYTES != 0 {
        return Err(DdpSpecError::TruncatedRecord("CDTEXT.BIN"));
    }
    let mut offset = 0usize;
    while offset < cd_text_bytes.len() {
        let pack = &cd_text_bytes[offset..offset + CD_TEXT_PACK_BYTES];
        let expected = crc16_ccitt(&pack[..16]);
        let actual = u16::from_be_bytes([pack[16], pack[17]]);
        if actual != expected {
            return Err(DdpSpecError::ChecksumMismatch {
                filename: "CDTEXT.BIN".to_string(),
            });
        }
        offset += CD_TEXT_PACK_BYTES;
    }
    Ok(())
}

pub fn encode_ddp_artifacts(
    desc: &DdpPackageDescriptor,
) -> Result<DdpEncodedArtifacts, DdpSpecError> {
    validate_descriptor(desc)?;
    let ddpid_bytes = encode_ddpid(desc)?;
    let ddppq_bytes = encode_ddppq(desc)?;
    let cd_text_bytes = encode_cd_text(desc)?;
    let ddpms_bytes = encode_ddpms(desc, ddppq_bytes.len(), cd_text_bytes.len())?;

    let mut file_map: BTreeMap<String, &[u8]> = BTreeMap::new();
    file_map.insert("DDPID".to_string(), &ddpid_bytes[..]);
    file_map.insert("DDPMS".to_string(), &ddpms_bytes[..]);
    file_map.insert("DDPPQ".to_string(), &ddppq_bytes[..]);
    file_map.insert("CDTEXT.BIN".to_string(), &cd_text_bytes[..]);
    let checksums_txt = format_checksums_manifest(&file_map);

    Ok(DdpEncodedArtifacts {
        ddpid_bytes,
        ddpms_bytes,
        ddppq_bytes,
        cd_text_bytes,
        checksums_txt,
    })
}

pub fn verify_ddp_artifacts(
    desc: &DdpPackageDescriptor,
    artifacts: &DdpEncodedArtifacts,
) -> Result<(), DdpSpecError> {
    verify_ddpid_ddpms(desc, &artifacts.ddpid_bytes, &artifacts.ddpms_bytes)?;
    verify_cd_text_crc(&artifacts.cd_text_bytes)?;

    let expected_pq = encode_ddppq(desc)?;
    if artifacts.ddppq_bytes != expected_pq {
        return Err(DdpSpecError::ChecksumMismatch {
            filename: "DDPPQ".to_string(),
        });
    }
    let expected_text = encode_cd_text(desc)?;
    if artifacts.cd_text_bytes != expected_text {
        return Err(DdpSpecError::ChecksumMismatch {
            filename: "CDTEXT.BIN".to_string(),
        });
    }
    let expected_ms = encode_ddpms(
        desc,
        artifacts.ddppq_bytes.len(),
        artifacts.cd_text_bytes.len(),
    )?;
    if artifacts.ddpms_bytes != expected_ms {
        return Err(DdpSpecError::ChecksumMismatch {
            filename: "DDPMS".to_string(),
        });
    }

    let mut file_map: BTreeMap<String, &[u8]> = BTreeMap::new();
    file_map.insert("DDPID".to_string(), &artifacts.ddpid_bytes[..]);
    file_map.insert("DDPMS".to_string(), &artifacts.ddpms_bytes[..]);
    file_map.insert("DDPPQ".to_string(), &artifacts.ddppq_bytes[..]);
    file_map.insert("CDTEXT.BIN".to_string(), &artifacts.cd_text_bytes[..]);
    verify_checksums_manifest(&artifacts.checksums_txt, &file_map)?;

    Ok(())
}
