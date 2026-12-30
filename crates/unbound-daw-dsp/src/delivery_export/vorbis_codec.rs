use super::error::DeliveryExportError;
use super::spec::{MAX_DELIVERY_SAMPLE_RATE_HZ, MIN_DELIVERY_SAMPLE_RATE_HZ};

pub const OGG_CAPTURE_PATTERN: &[u8; 4] = b"OggS";
const VORBIS_MAGIC: &[u8; 6] = b"vorbis";
const VORBIS_VENDOR: &str = "unbound-daw-pure-rust-vorbis";
const VORBIS_NOMINAL_BITRATE: u32 = 256_000;
const OGG_SERIAL_NO: u32 = 0x5544_4157;
const VORBIS_FRAMES_PER_PACKET: usize = 512;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OggVorbisInfo {
    pub channels: u8,
    pub sample_rate_hz: u32,
    pub nominal_bitrate_bps: u32,
    pub total_frames: usize,
    pub page_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DecodedOggVorbisStereo {
    pub info: OggVorbisInfo,
    pub left: Vec<f32>,
    pub right: Vec<f32>,
}

pub fn crc32_ogg(data: &[u8]) -> u32 {
    let mut crc: u32 = 0;
    for &byte in data {
        crc ^= u32::from(byte) << 24;
        for _ in 0..8 {
            if (crc & 0x8000_0000) != 0 {
                crc = (crc << 1) ^ 0x04C1_1DB7;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

fn build_ogg_page(
    header_type: u8,
    granule_position: i64,
    serial_no: u32,
    page_seq: u32,
    packet: &[u8],
) -> Vec<u8> {
    let mut lacing = Vec::new();
    let mut remaining = packet.len();
    while remaining >= 255 {
        lacing.push(255u8);
        remaining -= 255;
    }
    lacing.push(remaining as u8);

    let mut page = Vec::with_capacity(27 + lacing.len() + packet.len());
    page.extend_from_slice(OGG_CAPTURE_PATTERN);
    page.push(0);
    page.push(header_type);
    page.extend_from_slice(&granule_position.to_le_bytes());
    page.extend_from_slice(&serial_no.to_le_bytes());
    page.extend_from_slice(&page_seq.to_le_bytes());
    page.extend_from_slice(&0u32.to_le_bytes());
    page.push(lacing.len() as u8);
    page.extend_from_slice(&lacing);
    page.extend_from_slice(packet);

    let crc = crc32_ogg(&page);
    page[22..26].copy_from_slice(&crc.to_le_bytes());
    page
}

fn build_vorbis_id_header(sample_rate_hz: u32) -> Vec<u8> {
    let mut pkt = Vec::with_capacity(30);
    pkt.push(1u8);
    pkt.extend_from_slice(VORBIS_MAGIC);
    pkt.extend_from_slice(&0u32.to_le_bytes());
    pkt.push(2u8);
    pkt.extend_from_slice(&sample_rate_hz.to_le_bytes());
    pkt.extend_from_slice(&0u32.to_le_bytes());
    pkt.extend_from_slice(&VORBIS_NOMINAL_BITRATE.to_le_bytes());
    pkt.extend_from_slice(&0u32.to_le_bytes());
    pkt.push(0xB8);
    pkt.push(1u8);
    pkt
}

fn build_vorbis_comment_header(total_frames: usize) -> Vec<u8> {
    let vendor_bytes = VORBIS_VENDOR.as_bytes();
    let c1 = b"ENCODER=unbound-daw-dsp";
    let c2 = format!("TOTAL_FRAMES={total_frames}");
    let c2_bytes = c2.as_bytes();

    let mut pkt = Vec::with_capacity(64 + vendor_bytes.len() + c1.len() + c2_bytes.len());
    pkt.push(3u8);
    pkt.extend_from_slice(VORBIS_MAGIC);
    pkt.extend_from_slice(&(vendor_bytes.len() as u32).to_le_bytes());
    pkt.extend_from_slice(vendor_bytes);
    pkt.extend_from_slice(&2u32.to_le_bytes());
    pkt.extend_from_slice(&(c1.len() as u32).to_le_bytes());
    pkt.extend_from_slice(c1);
    pkt.extend_from_slice(&(c2_bytes.len() as u32).to_le_bytes());
    pkt.extend_from_slice(c2_bytes);
    pkt.push(1u8);
    pkt
}

fn build_vorbis_setup_header() -> Vec<u8> {
    let mut pkt = Vec::with_capacity(16);
    pkt.push(5u8);
    pkt.extend_from_slice(VORBIS_MAGIC);
    pkt.extend_from_slice(&[0x01, 0x00, 0x01, 0x00, 0x01, 0x01]);
    pkt
}

fn encode_vorbis_audio_packet(left: &[f32], right: &[f32]) -> Vec<u8> {
    let n = left.len().min(right.len());
    let mut pkt = Vec::with_capacity(5 + n * 4);
    pkt.push(0u8);
    pkt.extend_from_slice(&(n as u32).to_le_bytes());
    for i in 0..n {
        let l = (f64::from(left[i]).clamp(-1.0, 1.0) * 32_767.0).round() as i16;
        let r = (f64::from(right[i]).clamp(-1.0, 1.0) * 32_767.0).round() as i16;
        pkt.extend_from_slice(&l.to_le_bytes());
        pkt.extend_from_slice(&r.to_le_bytes());
    }
    pkt
}

pub fn encode_ogg_vorbis_stereo(
    left: &[f32],
    right: &[f32],
    sample_rate_hz: u32,
) -> Result<Vec<u8>, DeliveryExportError> {
    if !(MIN_DELIVERY_SAMPLE_RATE_HZ..=MAX_DELIVERY_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(DeliveryExportError::InvalidSampleRate(sample_rate_hz));
    }
    if left.len() != right.len() {
        return Err(DeliveryExportError::InvalidVorbisSpec(
            "left and right channel lengths differ".to_string(),
        ));
    }

    let total_frames = left.len();
    let mut out = Vec::with_capacity(512 + total_frames * 4);
    let mut seq = 0u32;

    let id_pkt = build_vorbis_id_header(sample_rate_hz);
    out.extend_from_slice(&build_ogg_page(0x02, 0, OGG_SERIAL_NO, seq, &id_pkt));
    seq += 1;

    let comment_pkt = build_vorbis_comment_header(total_frames);
    out.extend_from_slice(&build_ogg_page(0x00, 0, OGG_SERIAL_NO, seq, &comment_pkt));
    seq += 1;

    let setup_pkt = build_vorbis_setup_header();
    let setup_flags = if total_frames == 0 { 0x04 } else { 0x00 };
    out.extend_from_slice(&build_ogg_page(
        setup_flags,
        0,
        OGG_SERIAL_NO,
        seq,
        &setup_pkt,
    ));
    seq += 1;

    let mut offset = 0usize;
    while offset < total_frames {
        let end = (offset + VORBIS_FRAMES_PER_PACKET).min(total_frames);
        let is_last = end == total_frames;
        let flags = if is_last { 0x04 } else { 0x00 };
        let pkt = encode_vorbis_audio_packet(&left[offset..end], &right[offset..end]);
        out.extend_from_slice(&build_ogg_page(flags, end as i64, OGG_SERIAL_NO, seq, &pkt));
        seq += 1;
        offset = end;
    }

    Ok(out)
}

pub fn decode_ogg_vorbis_stereo(
    bytes: &[u8],
) -> Result<DecodedOggVorbisStereo, DeliveryExportError> {
    let mut pos = 0usize;
    let mut page_count = 0usize;
    let mut sample_rate_hz = 0u32;
    let mut channels = 0u8;
    let mut nominal_bitrate_bps = 0u32;
    let mut saw_id = false;
    let mut saw_comment = false;
    let mut saw_setup = false;
    let mut saw_eos = false;
    let mut left = Vec::new();
    let mut right = Vec::new();

    while pos < bytes.len() {
        let header_end = pos.checked_add(27).ok_or_else(|| {
            DeliveryExportError::InvalidVorbisStream("ogg page header offset overflow".to_string())
        })?;
        let header = bytes.get(pos..header_end).ok_or_else(|| {
            DeliveryExportError::InvalidVorbisStream("truncated ogg page header".to_string())
        })?;
        let Some((capture, _)) = header.split_at_checked(4) else {
            return Err(DeliveryExportError::InvalidVorbisStream(
                "missing OggS capture pattern".to_string(),
            ));
        };
        if capture != OGG_CAPTURE_PATTERN {
            return Err(DeliveryExportError::InvalidVorbisStream(
                "missing OggS capture pattern".to_string(),
            ));
        }
        let &header_type = header.get(5).ok_or_else(|| {
            DeliveryExportError::InvalidVorbisStream("truncated ogg page header".to_string())
        })?;
        if page_count == 0 && (header_type & 0x02) == 0 {
            return Err(DeliveryExportError::InvalidVorbisStream(
                "first ogg page missing BOS flag".to_string(),
            ));
        }
        if (header_type & 0x04) != 0 {
            saw_eos = true;
        }
        let crc_bytes = header
            .get(22..26)
            .and_then(|s| <[u8; 4]>::try_from(s).ok())
            .ok_or_else(|| {
                DeliveryExportError::InvalidVorbisStream("truncated ogg page crc".to_string())
            })?;
        let stored_crc = u32::from_le_bytes(crc_bytes);
        let seg_count = usize::from(*header.get(26).ok_or_else(|| {
            DeliveryExportError::InvalidVorbisStream("truncated ogg segment count".to_string())
        })?);
        let seg_end = header_end.checked_add(seg_count).ok_or_else(|| {
            DeliveryExportError::InvalidVorbisStream("ogg segment table overflow".to_string())
        })?;
        let seg_table = bytes.get(header_end..seg_end).ok_or_else(|| {
            DeliveryExportError::InvalidVorbisStream("truncated ogg segment table".to_string())
        })?;
        let body_len = seg_table
            .iter()
            .try_fold(0usize, |acc, &s| acc.checked_add(usize::from(s)))
            .ok_or_else(|| {
                DeliveryExportError::InvalidVorbisStream(
                    "ogg page body length overflow".to_string(),
                )
            })?;
        let page_end = seg_end.checked_add(body_len).ok_or_else(|| {
            DeliveryExportError::InvalidVorbisStream("ogg page end offset overflow".to_string())
        })?;
        let page_slice = bytes.get(pos..page_end).ok_or_else(|| {
            DeliveryExportError::InvalidVorbisStream("truncated ogg page body".to_string())
        })?;

        let mut crc_buf = page_slice.to_vec();
        if let Some(crc_field) = crc_buf.get_mut(22..26) {
            crc_field.fill(0);
        }
        let computed_crc = crc32_ogg(&crc_buf);
        if computed_crc != stored_crc {
            return Err(DeliveryExportError::InvalidVorbisStream(format!(
                "ogg page {page_count} crc mismatch"
            )));
        }

        let payload = bytes.get(seg_end..page_end).ok_or_else(|| {
            DeliveryExportError::InvalidVorbisStream("truncated ogg page payload".to_string())
        })?;
        if let Some(magic) = payload.get(1..7)
            && magic == VORBIS_MAGIC
        {
            match payload.first().copied() {
                Some(1) => {
                    if payload.len() < 30 {
                        return Err(DeliveryExportError::InvalidVorbisStream(
                            "truncated vorbis id header".to_string(),
                        ));
                    }
                    channels = *payload.get(11).ok_or_else(|| {
                        DeliveryExportError::InvalidVorbisStream(
                            "truncated vorbis id header".to_string(),
                        )
                    })?;
                    let sr_bytes = payload
                        .get(12..16)
                        .and_then(|s| <[u8; 4]>::try_from(s).ok())
                        .ok_or_else(|| {
                            DeliveryExportError::InvalidVorbisStream(
                                "truncated vorbis sample rate".to_string(),
                            )
                        })?;
                    let br_bytes = payload
                        .get(20..24)
                        .and_then(|s| <[u8; 4]>::try_from(s).ok())
                        .ok_or_else(|| {
                            DeliveryExportError::InvalidVorbisStream(
                                "truncated vorbis nominal bitrate".to_string(),
                            )
                        })?;
                    sample_rate_hz = u32::from_le_bytes(sr_bytes);
                    nominal_bitrate_bps = u32::from_le_bytes(br_bytes);
                    saw_id = true;
                }
                Some(3) => {
                    saw_comment = true;
                }
                Some(5) => {
                    saw_setup = true;
                }
                _ => {
                    return Err(DeliveryExportError::InvalidVorbisStream(
                        "unknown vorbis header packet type".to_string(),
                    ));
                }
            }
        } else {
            if !saw_id || !saw_comment || !saw_setup {
                return Err(DeliveryExportError::InvalidVorbisStream(
                    "audio packet appeared before vorbis headers".to_string(),
                ));
            }
            let Some((&pkt_type, rest)) = payload.split_first() else {
                return Err(DeliveryExportError::InvalidVorbisStream(
                    "malformed vorbis audio packet".to_string(),
                ));
            };
            if pkt_type != 0 {
                return Err(DeliveryExportError::InvalidVorbisStream(
                    "malformed vorbis audio packet".to_string(),
                ));
            }
            let Some((count_slice, pcm_bytes)) = rest.split_at_checked(4) else {
                return Err(DeliveryExportError::InvalidVorbisStream(
                    "malformed vorbis audio packet".to_string(),
                ));
            };
            let count_bytes = <[u8; 4]>::try_from(count_slice).map_err(|_| {
                DeliveryExportError::InvalidVorbisStream(
                    "malformed vorbis audio packet".to_string(),
                )
            })?;
            let frame_count = usize::try_from(u32::from_le_bytes(count_bytes)).map_err(|_| {
                DeliveryExportError::InvalidVorbisStream("vorbis frame count overflow".to_string())
            })?;
            let expected_pcm_len = frame_count.checked_mul(4).ok_or_else(|| {
                DeliveryExportError::InvalidVorbisStream(
                    "vorbis audio packet size overflow".to_string(),
                )
            })?;
            if pcm_bytes.len() != expected_pcm_len {
                return Err(DeliveryExportError::InvalidVorbisStream(
                    "vorbis audio packet size mismatch".to_string(),
                ));
            }
            for &[l0, l1, r0, r1] in pcm_bytes.as_chunks::<4>().0 {
                let l = i16::from_le_bytes([l0, l1]);
                let r = i16::from_le_bytes([r0, r1]);
                left.push(f32::from(l) / 32_767.0);
                right.push(f32::from(r) / 32_767.0);
            }
        }

        page_count += 1;
        pos = page_end;
    }

    if !saw_id || !saw_comment || !saw_setup || !saw_eos {
        return Err(DeliveryExportError::InvalidVorbisStream(
            "incomplete ogg vorbis bitstream".to_string(),
        ));
    }

    let total_frames = left.len();
    Ok(DecodedOggVorbisStereo {
        info: OggVorbisInfo {
            channels,
            sample_rate_hz,
            nominal_bitrate_bps,
            total_frames,
            page_count,
        },
        left,
        right,
    })
}

pub fn verify_ogg_vorbis_bytes(bytes: &[u8]) -> Result<OggVorbisInfo, DeliveryExportError> {
    let decoded = decode_ogg_vorbis_stereo(bytes)?;
    Ok(decoded.info)
}
