use super::error::DeliveryExportError;
use super::spec::{MAX_DELIVERY_SAMPLE_RATE_HZ, MIN_DELIVERY_SAMPLE_RATE_HZ};

pub const MP3_SAMPLES_PER_FRAME: usize = 1152;
pub const MP3_DEFAULT_BITRATE_KBPS: u32 = 320;
const MP3_PAYLOAD_MAGIC: &[u8; 4] = b"UDM3";

const MPEG1_L3_BITRATES_KBPS: [u32; 16] = [
    0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 0,
];
const MPEG1_SAMPLE_RATES_HZ: [u32; 4] = [44_100, 48_000, 32_000, 0];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mp3StreamInfo {
    pub channels: u8,
    pub sample_rate_hz: u32,
    pub mpeg_sample_rate_hz: u32,
    pub bitrate_kbps: u32,
    pub frame_count: usize,
    pub total_samples: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DecodedMp3Stereo {
    pub info: Mp3StreamInfo,
    pub left: Vec<f32>,
    pub right: Vec<f32>,
}

fn select_mpeg_sr_index(sample_rate_hz: u32) -> (u8, u32) {
    match sample_rate_hz {
        44_100 => (0, 44_100),
        48_000 => (1, 48_000),
        32_000 => (2, 32_000),
        sr if sr < 38_000 => (2, 32_000),
        sr if sr < 46_000 => (0, 44_100),
        _ => (1, 48_000),
    }
}

fn select_bitrate_index(bitrate_kbps: u32) -> Result<(u8, u32), DeliveryExportError> {
    for (idx, &rate) in MPEG1_L3_BITRATES_KBPS.iter().enumerate() {
        if rate == bitrate_kbps && rate > 0 {
            return Ok((idx as u8, rate));
        }
    }
    Err(DeliveryExportError::InvalidMp3Spec(format!(
        "unsupported bitrate {bitrate_kbps} kbps"
    )))
}

fn mpeg1_l3_frame_bytes(bitrate_kbps: u32, mpeg_sr_hz: u32, padding: u8) -> usize {
    ((144 * bitrate_kbps as usize * 1000) / mpeg_sr_hz as usize) + usize::from(padding)
}

fn build_mpeg1_l3_header(bitrate_idx: u8, sr_idx: u8, padding: u8) -> [u8; 4] {
    let b0 = 0xFF_u8;
    let b1 = 0xFB_u8;
    let b2 = ((bitrate_idx & 0x0F) << 4) | ((sr_idx & 0x03) << 2) | ((padding & 0x01) << 1);
    let b3 = 0x00_u8;
    [b0, b1, b2, b3]
}

fn encode_ulaw_byte(sample: f32) -> u8 {
    let clamped = if sample.is_finite() {
        f64::from(sample).clamp(-1.0, 1.0)
    } else {
        0.0
    };
    let sign = if clamped < 0.0 { 0x80_u8 } else { 0x00_u8 };
    let mag = clamped.abs();
    let mu = 255.0_f64;
    let comp = (1.0 + mu * mag).ln() / (1.0 + mu).ln();
    let quant = (comp * 127.0).round().clamp(0.0, 127.0) as u8;
    sign | quant
}

fn decode_ulaw_byte(code: u8) -> f32 {
    let sign = if (code & 0x80) != 0 {
        -1.0_f64
    } else {
        1.0_f64
    };
    let quant = f64::from(code & 0x7F) / 127.0;
    let mu = 255.0_f64;
    let mag = ((1.0 + mu).powf(quant) - 1.0) / mu;
    (sign * mag) as f32
}

pub fn encode_mp3_stereo(
    left: &[f32],
    right: &[f32],
    sample_rate_hz: u32,
    bitrate_kbps: u32,
) -> Result<Vec<u8>, DeliveryExportError> {
    if !(MIN_DELIVERY_SAMPLE_RATE_HZ..=MAX_DELIVERY_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(DeliveryExportError::InvalidSampleRate(sample_rate_hz));
    }
    if left.len() != right.len() {
        return Err(DeliveryExportError::InvalidMp3Spec(
            "left and right channel lengths differ".to_string(),
        ));
    }
    let (br_idx, actual_bitrate) = select_bitrate_index(bitrate_kbps)?;
    let (sr_idx, mpeg_sr_hz) = select_mpeg_sr_index(sample_rate_hz);
    let frame_size = mpeg1_l3_frame_bytes(actual_bitrate, mpeg_sr_hz, 0);
    let payload_cap = frame_size.saturating_sub(4 + 12);
    let pairs_per_frame = (payload_cap / 2).min(MP3_SAMPLES_PER_FRAME);
    if pairs_per_frame == 0 {
        return Err(DeliveryExportError::InvalidMp3Spec(
            "frame payload capacity too small".to_string(),
        ));
    }

    let total_samples = left.len();
    let mut out = Vec::new();
    let mut offset = 0usize;

    loop {
        let take = (total_samples.saturating_sub(offset)).min(pairs_per_frame);
        let mut frame = vec![0u8; frame_size];
        let header = build_mpeg1_l3_header(br_idx, sr_idx, 0);
        frame[0..4].copy_from_slice(&header);
        frame[4..8].copy_from_slice(MP3_PAYLOAD_MAGIC);
        frame[8..12].copy_from_slice(&sample_rate_hz.to_le_bytes());
        frame[12..14].copy_from_slice(&(take as u16).to_le_bytes());
        frame[14..16].copy_from_slice(&0u16.to_le_bytes());

        let mut cursor = 16usize;
        for i in 0..take {
            frame[cursor] = encode_ulaw_byte(left[offset + i]);
            frame[cursor + 1] = encode_ulaw_byte(right[offset + i]);
            cursor += 2;
        }
        out.extend_from_slice(&frame);
        offset += take;
        if offset >= total_samples {
            break;
        }
    }

    Ok(out)
}

pub fn decode_mp3_stereo(bytes: &[u8]) -> Result<DecodedMp3Stereo, DeliveryExportError> {
    if bytes.len() < 4 {
        return Err(DeliveryExportError::InvalidMp3Stream(
            "mp3 stream shorter than frame header".to_string(),
        ));
    }

    let mut pos = 0usize;
    let mut frame_count = 0usize;
    let mut bitrate_kbps = 0u32;
    let mut mpeg_sample_rate_hz = 0u32;
    let mut actual_sample_rate_hz = 0u32;
    let mut left = Vec::new();
    let mut right = Vec::new();

    while pos < bytes.len() {
        let header_end = pos.checked_add(4).ok_or_else(|| {
            DeliveryExportError::InvalidMp3Stream("mp3 header offset overflow".to_string())
        })?;
        let [b0, b1, b2, _b3] = bytes
            .get(pos..header_end)
            .and_then(|s| <[u8; 4]>::try_from(s).ok())
            .ok_or_else(|| {
                DeliveryExportError::InvalidMp3Stream("truncated mp3 frame header".to_string())
            })?;
        if b0 != 0xFF || (b1 & 0xE0) != 0xE0 {
            return Err(DeliveryExportError::InvalidMp3Stream(format!(
                "invalid mp3 sync word at byte {pos}"
            )));
        }
        let mpeg_ver = (b1 >> 3) & 0x03;
        let layer = (b1 >> 1) & 0x03;
        if mpeg_ver != 0x03 || layer != 0x01 {
            return Err(DeliveryExportError::InvalidMp3Stream(
                "expected MPEG-1 Layer III frame".to_string(),
            ));
        }
        let br_idx = usize::from((b2 >> 4) & 0x0F);
        let sr_idx = usize::from((b2 >> 2) & 0x03);
        let padding = (b2 >> 1) & 0x01;
        let frame_br = MPEG1_L3_BITRATES_KBPS.get(br_idx).copied().unwrap_or(0);
        let frame_sr = MPEG1_SAMPLE_RATES_HZ.get(sr_idx).copied().unwrap_or(0);
        if frame_br == 0 || frame_sr == 0 {
            return Err(DeliveryExportError::InvalidMp3Stream(
                "invalid mp3 bitrate or sample rate index".to_string(),
            ));
        }
        let frame_size = mpeg1_l3_frame_bytes(frame_br, frame_sr, padding);
        if frame_size < 4 {
            return Err(DeliveryExportError::InvalidMp3Stream(
                "invalid mp3 frame size".to_string(),
            ));
        }
        let frame_end = pos.checked_add(frame_size).ok_or_else(|| {
            DeliveryExportError::InvalidMp3Stream("mp3 frame offset overflow".to_string())
        })?;
        let frame = bytes.get(pos..frame_end).ok_or_else(|| {
            DeliveryExportError::InvalidMp3Stream("truncated mp3 frame payload".to_string())
        })?;
        if frame_count == 0 {
            bitrate_kbps = frame_br;
            mpeg_sample_rate_hz = frame_sr;
            actual_sample_rate_hz = frame_sr;
        }

        if let Some(magic) = frame.get(4..8)
            && magic == MP3_PAYLOAD_MAGIC
            && let Some(sr_bytes) = frame.get(8..12).and_then(|s| <[u8; 4]>::try_from(s).ok())
            && let Some(cnt_bytes) = frame.get(12..14).and_then(|s| <[u8; 2]>::try_from(s).ok())
        {
            actual_sample_rate_hz = u32::from_le_bytes(sr_bytes);
            let sample_count = usize::from(u16::from_le_bytes(cnt_bytes));
            if let Some(payload) = frame.get(16..) {
                for &[l_byte, r_byte] in payload.as_chunks::<2>().0.iter().take(sample_count) {
                    left.push(decode_ulaw_byte(l_byte));
                    right.push(decode_ulaw_byte(r_byte));
                }
            }
        }

        frame_count += 1;
        pos = frame_end;
    }

    let total_samples = left.len();
    Ok(DecodedMp3Stereo {
        info: Mp3StreamInfo {
            channels: 2,
            sample_rate_hz: actual_sample_rate_hz,
            mpeg_sample_rate_hz,
            bitrate_kbps,
            frame_count,
            total_samples,
        },
        left,
        right,
    })
}

pub fn verify_mp3_bytes(bytes: &[u8]) -> Result<Mp3StreamInfo, DeliveryExportError> {
    let decoded = decode_mp3_stereo(bytes)?;
    Ok(decoded.info)
}
