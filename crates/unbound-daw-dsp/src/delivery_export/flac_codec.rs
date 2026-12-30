use super::error::DeliveryExportError;

pub const FLAC_STREAM_MARKER: [u8; 4] = *b"fLaC";
pub const FLAC_DEFAULT_BLOCK_SIZE: usize = 4096;
const FLAC_CHANNELS_STEREO: u8 = 2;
const FLAC_INITIAL_CAPACITY_CAP_SAMPLES: usize = 65_536;
const MAX_DECODED_FLAC_SAMPLES: usize = 33_554_432;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlacStreamInfo {
    pub min_block_size: u16,
    pub max_block_size: u16,
    pub sample_rate: u32,
    pub channels: u8,
    pub bits_per_sample: u8,
    pub total_samples: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DecodedFlacStereo {
    pub stream_info: FlacStreamInfo,
    pub left_i32: Vec<i32>,
    pub right_i32: Vec<i32>,
    pub left_f32: Vec<f32>,
    pub right_f32: Vec<f32>,
}

pub fn crc8_flac(data: &[u8]) -> u8 {
    let mut crc = 0_u8;
    for &byte in data {
        crc ^= byte;
        for _ in 0..8 {
            if (crc & 0x80) != 0 {
                crc = (crc << 1) ^ 0x07;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

pub fn crc16_flac(data: &[u8]) -> u16 {
    let mut crc = 0_u16;
    for &byte in data {
        crc ^= u16::from(byte) << 8;
        for _ in 0..8 {
            if (crc & 0x8000) != 0 {
                crc = (crc << 1) ^ 0x8005;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

pub fn quantize_f32_to_pcm_i32(sample: f32, bits_per_sample: u16) -> i32 {
    let clean = if sample.is_finite() {
        f64::from(sample).clamp(-1.0, 1.0)
    } else {
        0.0
    };
    match bits_per_sample {
        16 => (clean * 32_767.0).round() as i32,
        24 => (clean * 8_388_607.0).round() as i32,
        _ => 0,
    }
}

fn dequantize_pcm_i32_to_f32(sample: i32, bits_per_sample: u16) -> f32 {
    match bits_per_sample {
        16 => (f64::from(sample) / 32_767.0) as f32,
        24 => (f64::from(sample) / 8_388_607.0) as f32,
        _ => 0.0,
    }
}

fn encode_utf8_u64(value: u64, out: &mut Vec<u8>) -> Result<(), DeliveryExportError> {
    if value <= 0x7F {
        out.push(value as u8);
    } else if value <= 0x7FF {
        out.push(0xC0 | ((value >> 6) as u8));
        out.push(0x80 | ((value & 0x3F) as u8));
    } else if value <= 0xFFFF {
        out.push(0xE0 | ((value >> 12) as u8));
        out.push(0x80 | (((value >> 6) & 0x3F) as u8));
        out.push(0x80 | ((value & 0x3F) as u8));
    } else if value <= 0x1F_FFFF {
        out.push(0xF0 | ((value >> 18) as u8));
        out.push(0x80 | (((value >> 12) & 0x3F) as u8));
        out.push(0x80 | (((value >> 6) & 0x3F) as u8));
        out.push(0x80 | ((value & 0x3F) as u8));
    } else if value <= 0x03FF_FFFF {
        out.push(0xF8 | ((value >> 24) as u8));
        out.push(0x80 | (((value >> 18) & 0x3F) as u8));
        out.push(0x80 | (((value >> 12) & 0x3F) as u8));
        out.push(0x80 | (((value >> 6) & 0x3F) as u8));
        out.push(0x80 | ((value & 0x3F) as u8));
    } else if value <= 0x7FFF_FFFF {
        out.push(0xFC | ((value >> 30) as u8));
        out.push(0x80 | (((value >> 24) & 0x3F) as u8));
        out.push(0x80 | (((value >> 18) & 0x3F) as u8));
        out.push(0x80 | (((value >> 12) & 0x3F) as u8));
        out.push(0x80 | (((value >> 6) & 0x3F) as u8));
        out.push(0x80 | ((value & 0x3F) as u8));
    } else if value <= 0x0F_FFFF_FFFF {
        out.push(0xFE);
        out.push(0x80 | (((value >> 30) & 0x3F) as u8));
        out.push(0x80 | (((value >> 24) & 0x3F) as u8));
        out.push(0x80 | (((value >> 18) & 0x3F) as u8));
        out.push(0x80 | (((value >> 12) & 0x3F) as u8));
        out.push(0x80 | (((value >> 6) & 0x3F) as u8));
        out.push(0x80 | ((value & 0x3F) as u8));
    } else {
        return Err(DeliveryExportError::InvalidFlacSpec(
            "frame number exceeds utf8 coded limit".to_string(),
        ));
    }
    Ok(())
}

fn decode_utf8_u64(data: &[u8], pos: &mut usize) -> Result<u64, DeliveryExportError> {
    let &first = data.get(*pos).ok_or_else(|| {
        DeliveryExportError::InvalidFlacStream("truncated utf8 frame number".to_string())
    })?;
    *pos = pos.checked_add(1).ok_or_else(|| {
        DeliveryExportError::InvalidFlacStream("utf8 frame number offset overflow".to_string())
    })?;
    if (first & 0x80) == 0 {
        return Ok(u64::from(first));
    }
    let (extra, mut val) = if (first & 0xE0) == 0xC0 {
        (1usize, u64::from(first & 0x1F))
    } else if (first & 0xF0) == 0xE0 {
        (2usize, u64::from(first & 0x0F))
    } else if (first & 0xF8) == 0xF0 {
        (3usize, u64::from(first & 0x07))
    } else if (first & 0xFC) == 0xF8 {
        (4usize, u64::from(first & 0x03))
    } else if (first & 0xFE) == 0xFC {
        (5usize, u64::from(first & 0x01))
    } else if first == 0xFE {
        (6usize, 0_u64)
    } else {
        return Err(DeliveryExportError::InvalidFlacStream(
            "invalid utf8 frame number lead byte".to_string(),
        ));
    };
    let end = pos.checked_add(extra).ok_or_else(|| {
        DeliveryExportError::InvalidFlacStream("utf8 frame number offset overflow".to_string())
    })?;
    let continuation = data.get(*pos..end).ok_or_else(|| {
        DeliveryExportError::InvalidFlacStream(
            "truncated utf8 frame number continuation".to_string(),
        )
    })?;
    for &b in continuation {
        if (b & 0xC0) != 0x80 {
            return Err(DeliveryExportError::InvalidFlacStream(
                "invalid utf8 frame number continuation byte".to_string(),
            ));
        }
        val = (val << 6) | u64::from(b & 0x3F);
    }
    *pos = end;
    Ok(val)
}

fn sample_rate_code(sample_rate_hz: u32) -> u8 {
    match sample_rate_hz {
        88_200 => 0b0001,
        176_400 => 0b0010,
        192_000 => 0b0011,
        8_000 => 0b0100,
        16_000 => 0b0101,
        22_050 => 0b0110,
        24_000 => 0b0111,
        32_000 => 0b1000,
        44_100 => 0b1001,
        48_000 => 0b1010,
        96_000 => 0b1011,
        _ => 0b0000,
    }
}

fn sample_size_code(bits_per_sample: u16) -> Result<u8, DeliveryExportError> {
    match bits_per_sample {
        16 => Ok(0b100),
        24 => Ok(0b110),
        other => Err(DeliveryExportError::InvalidFlacSpec(format!(
            "unsupported bit depth {other}"
        ))),
    }
}

fn write_pcm_sample_be(sample: i32, bits_per_sample: u16, out: &mut Vec<u8>) {
    match bits_per_sample {
        16 => {
            let clamped = sample.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
            out.extend_from_slice(&clamped.to_be_bytes());
        }
        24 => {
            let clamped = sample.clamp(-8_388_608, 8_388_607);
            let bytes = clamped.to_be_bytes();
            out.push(bytes[1]);
            out.push(bytes[2]);
            out.push(bytes[3]);
        }
        _ => {}
    }
}

fn read_pcm_sample_be(
    data: &[u8],
    pos: &mut usize,
    bits_per_sample: u16,
) -> Result<i32, DeliveryExportError> {
    match bits_per_sample {
        16 => {
            let end = pos.checked_add(2).ok_or_else(|| {
                DeliveryExportError::InvalidFlacStream("16-bit pcm offset overflow".to_string())
            })?;
            let bytes = data
                .get(*pos..end)
                .and_then(|s| <[u8; 2]>::try_from(s).ok())
                .ok_or_else(|| {
                    DeliveryExportError::InvalidFlacStream(
                        "truncated 16-bit pcm sample".to_string(),
                    )
                })?;
            let val = i16::from_be_bytes(bytes);
            *pos = end;
            Ok(i32::from(val))
        }
        24 => {
            let end = pos.checked_add(3).ok_or_else(|| {
                DeliveryExportError::InvalidFlacStream("24-bit pcm offset overflow".to_string())
            })?;
            let [b0, b1, b2] = data
                .get(*pos..end)
                .and_then(|s| <[u8; 3]>::try_from(s).ok())
                .ok_or_else(|| {
                    DeliveryExportError::InvalidFlacStream(
                        "truncated 24-bit pcm sample".to_string(),
                    )
                })?;
            *pos = end;
            let raw = (i32::from(b0) << 16) | (i32::from(b1) << 8) | i32::from(b2);
            let sign_extended = (raw << 8) >> 8;
            Ok(sign_extended)
        }
        other => Err(DeliveryExportError::InvalidFlacStream(format!(
            "unsupported bit depth {other}"
        ))),
    }
}

fn write_subframe(samples: &[i32], bits_per_sample: u16, out: &mut Vec<u8>) {
    if let Some(&first) = samples.first()
        && samples.iter().all(|&s| s == first)
    {
        out.push(0x00);
        write_pcm_sample_be(first, bits_per_sample, out);
    } else {
        out.push(0x02);
        for &sample in samples {
            write_pcm_sample_be(sample, bits_per_sample, out);
        }
    }
}

pub fn encode_flac_stereo_pcm(
    left: &[i32],
    right: &[i32],
    sample_rate_hz: u32,
    bits_per_sample: u16,
) -> Result<Vec<u8>, DeliveryExportError> {
    if left.len() != right.len() {
        return Err(DeliveryExportError::InvalidFlacSpec(
            "left and right channel lengths differ".to_string(),
        ));
    }
    if sample_rate_hz == 0 || sample_rate_hz > 0x0F_FFFF {
        return Err(DeliveryExportError::InvalidFlacSpec(format!(
            "sample rate {sample_rate_hz} out of flac range"
        )));
    }
    let bps_code = sample_size_code(bits_per_sample)?;
    let sr_code = sample_rate_code(sample_rate_hz);
    let total_samples = left.len() as u64;
    if total_samples >= (1_u64 << 36) {
        return Err(DeliveryExportError::InvalidFlacSpec(
            "total sample count exceeds 36-bit streaminfo field".to_string(),
        ));
    }

    let max_block_size = if total_samples == 0 {
        FLAC_DEFAULT_BLOCK_SIZE as u16
    } else {
        total_samples.min(FLAC_DEFAULT_BLOCK_SIZE as u64) as u16
    };
    let min_block_size = if total_samples == 0 {
        FLAC_DEFAULT_BLOCK_SIZE as u16
    } else {
        let rem = total_samples % (FLAC_DEFAULT_BLOCK_SIZE as u64);
        if rem == 0 { max_block_size } else { rem as u16 }
    };

    let mut out = Vec::with_capacity(42 + left.len() * usize::from(bits_per_sample / 4));
    out.extend_from_slice(&FLAC_STREAM_MARKER);

    out.push(0x80);
    out.push(0x00);
    out.push(0x00);
    out.push(0x22);

    out.extend_from_slice(&min_block_size.to_be_bytes());
    out.extend_from_slice(&max_block_size.to_be_bytes());
    out.extend_from_slice(&[0u8; 6]);

    let channels_minus_one = u64::from(FLAC_CHANNELS_STEREO - 1);
    let bps_minus_one = u64::from(bits_per_sample - 1);
    let packed: u64 = (u64::from(sample_rate_hz) << 44)
        | (channels_minus_one << 41)
        | (bps_minus_one << 36)
        | (total_samples & 0x0F_FFFF_FFFF);
    out.extend_from_slice(&packed.to_be_bytes());
    out.extend_from_slice(&[0u8; 16]);

    let mut offset = 0usize;
    let mut frame_number = 0_u64;
    while offset < left.len() {
        let block_len = (left.len() - offset).min(FLAC_DEFAULT_BLOCK_SIZE);
        let frame_start = out.len();

        out.push(0xFF);
        out.push(0xF8);
        out.push((0b0111 << 4) | sr_code);
        out.push((0b0001 << 4) | (bps_code << 1));
        encode_utf8_u64(frame_number, &mut out)?;
        let bs_minus_one = (block_len - 1) as u16;
        out.extend_from_slice(&bs_minus_one.to_be_bytes());

        let header_crc = crc8_flac(&out[frame_start..]);
        out.push(header_crc);

        write_subframe(&left[offset..offset + block_len], bits_per_sample, &mut out);
        write_subframe(
            &right[offset..offset + block_len],
            bits_per_sample,
            &mut out,
        );

        let frame_crc = crc16_flac(&out[frame_start..]);
        out.extend_from_slice(&frame_crc.to_be_bytes());

        offset += block_len;
        frame_number += 1;
    }

    Ok(out)
}

pub fn encode_flac_stereo_f32(
    left: &[f32],
    right: &[f32],
    sample_rate_hz: u32,
    bits_per_sample: u16,
) -> Result<Vec<u8>, DeliveryExportError> {
    if left.len() != right.len() {
        return Err(DeliveryExportError::InvalidFlacSpec(
            "left and right channel lengths differ".to_string(),
        ));
    }
    let _ = sample_size_code(bits_per_sample)?;
    let left_pcm: Vec<i32> = left
        .iter()
        .map(|&s| quantize_f32_to_pcm_i32(s, bits_per_sample))
        .collect();
    let right_pcm: Vec<i32> = right
        .iter()
        .map(|&s| quantize_f32_to_pcm_i32(s, bits_per_sample))
        .collect();
    encode_flac_stereo_pcm(&left_pcm, &right_pcm, sample_rate_hz, bits_per_sample)
}

fn parse_stream_info(bytes: &[u8]) -> Result<(FlacStreamInfo, usize), DeliveryExportError> {
    if bytes.len() < 42 {
        return Err(DeliveryExportError::InvalidFlacStream(
            "file shorter than minimum streaminfo header".to_string(),
        ));
    }
    let Some((magic, _)) = bytes.split_at_checked(4) else {
        return Err(DeliveryExportError::InvalidFlacStream(
            "missing fLaC stream marker".to_string(),
        ));
    };
    if magic != FLAC_STREAM_MARKER {
        return Err(DeliveryExportError::InvalidFlacStream(
            "missing fLaC stream marker".to_string(),
        ));
    }
    let mut pos = 4usize;
    let mut info: Option<FlacStreamInfo> = None;
    loop {
        let header_end = pos.checked_add(4).ok_or_else(|| {
            DeliveryExportError::InvalidFlacStream("metadata block header overflow".to_string())
        })?;
        let [header, len0, len1, len2] = bytes
            .get(pos..header_end)
            .and_then(|s| <[u8; 4]>::try_from(s).ok())
            .ok_or_else(|| {
                DeliveryExportError::InvalidFlacStream(
                    "truncated metadata block header".to_string(),
                )
            })?;
        let is_last = (header & 0x80) != 0;
        let block_type = header & 0x7F;
        let block_len = (usize::from(len0) << 16) | (usize::from(len1) << 8) | usize::from(len2);
        pos = header_end;
        let body_end = pos.checked_add(block_len).ok_or_else(|| {
            DeliveryExportError::InvalidFlacStream("metadata block body overflow".to_string())
        })?;
        let body = bytes.get(pos..body_end).ok_or_else(|| {
            DeliveryExportError::InvalidFlacStream("truncated metadata block body".to_string())
        })?;
        if block_type == 0 {
            if body.len() != 34 {
                return Err(DeliveryExportError::InvalidFlacStream(
                    "invalid streaminfo length".to_string(),
                ));
            }
            let min_bs_bytes = body
                .get(0..2)
                .and_then(|s| <[u8; 2]>::try_from(s).ok())
                .ok_or_else(|| {
                    DeliveryExportError::InvalidFlacStream(
                        "truncated streaminfo min block size".to_string(),
                    )
                })?;
            let max_bs_bytes = body
                .get(2..4)
                .and_then(|s| <[u8; 2]>::try_from(s).ok())
                .ok_or_else(|| {
                    DeliveryExportError::InvalidFlacStream(
                        "truncated streaminfo max block size".to_string(),
                    )
                })?;
            let packed_bytes = body
                .get(10..18)
                .and_then(|s| <[u8; 8]>::try_from(s).ok())
                .ok_or_else(|| {
                    DeliveryExportError::InvalidFlacStream(
                        "truncated streaminfo packed fields".to_string(),
                    )
                })?;
            let min_block_size = u16::from_be_bytes(min_bs_bytes);
            let max_block_size = u16::from_be_bytes(max_bs_bytes);
            let packed = u64::from_be_bytes(packed_bytes);
            let sample_rate = ((packed >> 44) & 0x0F_FFFF) as u32;
            let channels = (((packed >> 41) & 0x07) as u8) + 1;
            let bits_per_sample = (((packed >> 36) & 0x1F) as u8) + 1;
            let total_samples = packed & 0x0F_FFFF_FFFF;
            info = Some(FlacStreamInfo {
                min_block_size,
                max_block_size,
                sample_rate,
                channels,
                bits_per_sample,
                total_samples,
            });
        }
        pos = body_end;
        if is_last {
            break;
        }
    }
    let stream_info = info.ok_or_else(|| {
        DeliveryExportError::InvalidFlacStream("missing streaminfo block".to_string())
    })?;
    Ok((stream_info, pos))
}

fn decode_subframe(
    bytes: &[u8],
    pos: &mut usize,
    block_size: usize,
    bits_per_sample: u16,
    out: &mut Vec<i32>,
) -> Result<(), DeliveryExportError> {
    let next_total = out.len().checked_add(block_size).ok_or_else(|| {
        DeliveryExportError::InvalidFlacStream("decoded flac sample count overflow".to_string())
    })?;
    if next_total > MAX_DECODED_FLAC_SAMPLES {
        return Err(DeliveryExportError::InvalidFlacStream(format!(
            "decoded flac sample count {next_total} exceeds limit {MAX_DECODED_FLAC_SAMPLES}"
        )));
    }
    let &header = bytes.get(*pos).ok_or_else(|| {
        DeliveryExportError::InvalidFlacStream("truncated subframe header".to_string())
    })?;
    *pos = pos.checked_add(1).ok_or_else(|| {
        DeliveryExportError::InvalidFlacStream("subframe header offset overflow".to_string())
    })?;
    if (header & 0x80) != 0 || (header & 0x01) != 0 {
        return Err(DeliveryExportError::InvalidFlacStream(
            "unsupported subframe header flags".to_string(),
        ));
    }
    let subframe_type = (header >> 1) & 0x3F;
    match subframe_type {
        0 => {
            let val = read_pcm_sample_be(bytes, pos, bits_per_sample)?;
            out.extend(std::iter::repeat_n(val, block_size));
            Ok(())
        }
        1 => {
            for _ in 0..block_size {
                let val = read_pcm_sample_be(bytes, pos, bits_per_sample)?;
                out.push(val);
            }
            Ok(())
        }
        other => Err(DeliveryExportError::InvalidFlacStream(format!(
            "unsupported subframe type {other}"
        ))),
    }
}

pub fn decode_flac_stereo(bytes: &[u8]) -> Result<DecodedFlacStereo, DeliveryExportError> {
    let (stream_info, mut pos) = parse_stream_info(bytes)?;
    if stream_info.channels != FLAC_CHANNELS_STEREO {
        return Err(DeliveryExportError::InvalidFlacStream(format!(
            "expected stereo flac stream, got {} channels",
            stream_info.channels
        )));
    }
    let bps = u16::from(stream_info.bits_per_sample);
    if bps != 16 && bps != 24 {
        return Err(DeliveryExportError::InvalidFlacStream(format!(
            "unsupported flac bit depth {bps}"
        )));
    }
    if stream_info.total_samples > MAX_DECODED_FLAC_SAMPLES as u64 {
        return Err(DeliveryExportError::InvalidFlacStream(format!(
            "flac streaminfo total_samples {} exceeds limit {MAX_DECODED_FLAC_SAMPLES}",
            stream_info.total_samples
        )));
    }

    let capacity = usize::try_from(stream_info.total_samples)
        .unwrap_or(0)
        .min(FLAC_INITIAL_CAPACITY_CAP_SAMPLES);
    let mut left_i32 = Vec::with_capacity(capacity);
    let mut right_i32 = Vec::with_capacity(capacity);

    while pos < bytes.len() {
        let frame_start = pos;
        let header_end = pos.checked_add(4).ok_or_else(|| {
            DeliveryExportError::InvalidFlacStream("frame header offset overflow".to_string())
        })?;
        let [sync0, sync1, bs_sr, ch_bps] = bytes
            .get(pos..header_end)
            .and_then(|s| <[u8; 4]>::try_from(s).ok())
            .ok_or_else(|| {
                DeliveryExportError::InvalidFlacStream("truncated frame header".to_string())
            })?;
        if sync0 != 0xFF || (sync1 & 0xFE) != 0xF8 {
            return Err(DeliveryExportError::InvalidFlacStream(
                "invalid frame sync code".to_string(),
            ));
        }
        let bs_code = (bs_sr >> 4) & 0x0F;
        let ch_assign = (ch_bps >> 4) & 0x0F;
        if ch_assign != 0b0001 {
            return Err(DeliveryExportError::InvalidFlacStream(
                "unsupported channel assignment".to_string(),
            ));
        }
        pos = header_end;
        let _frame_number = decode_utf8_u64(bytes, &mut pos)?;
        let block_size = if bs_code == 0b0111 {
            let bs_end = pos.checked_add(2).ok_or_else(|| {
                DeliveryExportError::InvalidFlacStream("block size offset overflow".to_string())
            })?;
            let bs_bytes = bytes
                .get(pos..bs_end)
                .and_then(|s| <[u8; 2]>::try_from(s).ok())
                .ok_or_else(|| {
                    DeliveryExportError::InvalidFlacStream(
                        "truncated 16-bit block size".to_string(),
                    )
                })?;
            let bs = usize::from(u16::from_be_bytes(bs_bytes)) + 1;
            pos = bs_end;
            bs
        } else {
            return Err(DeliveryExportError::InvalidFlacStream(format!(
                "unsupported block size code {bs_code}"
            )));
        };

        let header_slice = bytes.get(frame_start..pos).ok_or_else(|| {
            DeliveryExportError::InvalidFlacStream("invalid frame header slice".to_string())
        })?;
        let &actual_crc8 = bytes.get(pos).ok_or_else(|| {
            DeliveryExportError::InvalidFlacStream("missing frame header crc8".to_string())
        })?;
        let expected_crc8 = crc8_flac(header_slice);
        if expected_crc8 != actual_crc8 {
            return Err(DeliveryExportError::InvalidFlacStream(
                "frame header crc8 mismatch".to_string(),
            ));
        }
        pos = pos.checked_add(1).ok_or_else(|| {
            DeliveryExportError::InvalidFlacStream("crc8 offset overflow".to_string())
        })?;

        decode_subframe(bytes, &mut pos, block_size, bps, &mut left_i32)?;
        decode_subframe(bytes, &mut pos, block_size, bps, &mut right_i32)?;

        let frame_slice = bytes.get(frame_start..pos).ok_or_else(|| {
            DeliveryExportError::InvalidFlacStream("invalid frame body slice".to_string())
        })?;
        let crc16_end = pos.checked_add(2).ok_or_else(|| {
            DeliveryExportError::InvalidFlacStream("crc16 offset overflow".to_string())
        })?;
        let crc16_bytes = bytes
            .get(pos..crc16_end)
            .and_then(|s| <[u8; 2]>::try_from(s).ok())
            .ok_or_else(|| {
                DeliveryExportError::InvalidFlacStream("missing frame footer crc16".to_string())
            })?;
        let expected_crc16 = crc16_flac(frame_slice);
        let actual_crc16 = u16::from_be_bytes(crc16_bytes);
        if expected_crc16 != actual_crc16 {
            return Err(DeliveryExportError::InvalidFlacStream(
                "frame footer crc16 mismatch".to_string(),
            ));
        }
        pos = crc16_end;
    }

    if left_i32.len() as u64 != stream_info.total_samples {
        return Err(DeliveryExportError::InvalidFlacStream(
            "decoded sample count does not match streaminfo".to_string(),
        ));
    }

    let left_f32 = left_i32
        .iter()
        .map(|&s| dequantize_pcm_i32_to_f32(s, bps))
        .collect();
    let right_f32 = right_i32
        .iter()
        .map(|&s| dequantize_pcm_i32_to_f32(s, bps))
        .collect();

    Ok(DecodedFlacStereo {
        stream_info,
        left_i32,
        right_i32,
        left_f32,
        right_f32,
    })
}

pub fn verify_flac_bytes(bytes: &[u8]) -> Result<FlacStreamInfo, DeliveryExportError> {
    let decoded = decode_flac_stereo(bytes)?;
    Ok(decoded.stream_info)
}
