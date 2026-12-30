use crate::hardware_surface_protocol::calibration::MCU_FADER_MAX_RAW;
use crate::hardware_surface_protocol::types::{
    SurfaceInboundEvent, SurfaceOutboundFrame, SurfaceProtocolError,
};

const OSC_BUNDLE_HEADER: &[u8; 8] = b"#bundle\0";

fn push_padded_osc_string(buf: &mut Vec<u8>, value: &str) {
    buf.extend_from_slice(value.as_bytes());
    buf.push(0);
    while !buf.len().is_multiple_of(4) {
        buf.push(0);
    }
}

fn read_padded_osc_string(
    bytes: &[u8],
    cursor: &mut usize,
) -> Result<String, SurfaceProtocolError> {
    if *cursor >= bytes.len() {
        return Err(SurfaceProtocolError::InvalidOscAlignment {
            byte_len: bytes.len(),
        });
    }
    let slice = &bytes[*cursor..];
    let Some(nul_pos) = slice.iter().position(|&b| b == 0) else {
        return Err(SurfaceProtocolError::InvalidOscAlignment {
            byte_len: bytes.len(),
        });
    };
    let text = std::str::from_utf8(&slice[..nul_pos])
        .map_err(|_| SurfaceProtocolError::InvalidOscTypeTag(String::from("utf8")))?;
    let padded_len = (nul_pos + 1).div_ceil(4) * 4;
    if *cursor + padded_len > bytes.len() {
        return Err(SurfaceProtocolError::InvalidOscAlignment {
            byte_len: bytes.len(),
        });
    }
    *cursor += padded_len;
    Ok(text.to_owned())
}

pub fn encode_osc_message_f32(address: &str, value: f32) -> SurfaceOutboundFrame {
    let mut buf = Vec::with_capacity(address.len() + 16);
    push_padded_osc_string(&mut buf, address);
    push_padded_osc_string(&mut buf, ",f");
    buf.extend_from_slice(&value.to_be_bytes());
    SurfaceOutboundFrame::OscDatagram(buf)
}

pub fn encode_osc_message_i32(address: &str, value: i32) -> SurfaceOutboundFrame {
    let mut buf = Vec::with_capacity(address.len() + 16);
    push_padded_osc_string(&mut buf, address);
    push_padded_osc_string(&mut buf, ",i");
    buf.extend_from_slice(&value.to_be_bytes());
    SurfaceOutboundFrame::OscDatagram(buf)
}

pub fn encode_osc_message_str(address: &str, value: &str) -> SurfaceOutboundFrame {
    let mut buf = Vec::with_capacity(address.len() + value.len() + 16);
    push_padded_osc_string(&mut buf, address);
    push_padded_osc_string(&mut buf, ",s");
    push_padded_osc_string(&mut buf, value);
    SurfaceOutboundFrame::OscDatagram(buf)
}

pub fn encode_osc_bundle(timetag_ntp: u64, elements: &[Vec<u8>]) -> SurfaceOutboundFrame {
    let mut buf = Vec::with_capacity(16);
    buf.extend_from_slice(OSC_BUNDLE_HEADER);
    buf.extend_from_slice(&timetag_ntp.to_be_bytes());
    for elem in elements {
        let len_u32 = elem.len() as u32;
        buf.extend_from_slice(&len_u32.to_be_bytes());
        buf.extend_from_slice(elem);
    }
    SurfaceOutboundFrame::OscDatagram(buf)
}

pub fn decode_osc_datagram(
    bytes: &[u8],
    address_prefix: &str,
) -> Result<Vec<SurfaceInboundEvent>, SurfaceProtocolError> {
    if bytes.is_empty() || !bytes.len().is_multiple_of(4) {
        return Err(SurfaceProtocolError::InvalidOscAlignment {
            byte_len: bytes.len(),
        });
    }
    let mut events = Vec::new();
    decode_osc_packet(bytes, None, address_prefix, &mut events)?;
    Ok(events)
}

fn decode_osc_packet(
    bytes: &[u8],
    inherited_timetag: Option<u64>,
    address_prefix: &str,
    out: &mut Vec<SurfaceInboundEvent>,
) -> Result<(), SurfaceProtocolError> {
    if bytes.is_empty() || !bytes.len().is_multiple_of(4) {
        return Err(SurfaceProtocolError::InvalidOscAlignment {
            byte_len: bytes.len(),
        });
    }
    if bytes.len() >= 16 && &bytes[..8] == OSC_BUNDLE_HEADER {
        let tag_bytes: [u8; 8] =
            bytes[8..16]
                .try_into()
                .map_err(|_| SurfaceProtocolError::InvalidOscAlignment {
                    byte_len: bytes.len(),
                })?;
        let timetag = u64::from_be_bytes(tag_bytes);
        let mut cursor = 16usize;
        while cursor < bytes.len() {
            if cursor + 4 > bytes.len() {
                return Err(SurfaceProtocolError::InvalidOscAlignment {
                    byte_len: bytes.len(),
                });
            }
            let len_bytes: [u8; 4] = bytes[cursor..cursor + 4].try_into().map_err(|_| {
                SurfaceProtocolError::InvalidOscAlignment {
                    byte_len: bytes.len(),
                }
            })?;
            let elem_len = u32::from_be_bytes(len_bytes) as usize;
            cursor += 4;
            if elem_len == 0 || !elem_len.is_multiple_of(4) || cursor + elem_len > bytes.len() {
                return Err(SurfaceProtocolError::InvalidOscAlignment { byte_len: elem_len });
            }
            let elem = &bytes[cursor..cursor + elem_len];
            decode_osc_packet(elem, Some(timetag), address_prefix, out)?;
            cursor += elem_len;
        }
        return Ok(());
    }
    let mut cursor = 0usize;
    let address = read_padded_osc_string(bytes, &mut cursor)?;
    let type_tag = read_padded_osc_string(bytes, &mut cursor)?;
    if !type_tag.starts_with(',') {
        return Err(SurfaceProtocolError::InvalidOscTypeTag(type_tag));
    }
    let mut normalized = 0.0f32;
    let mut has_arg = false;
    for tag_ch in type_tag.chars().skip(1) {
        match tag_ch {
            'f' => {
                if cursor + 4 > bytes.len() {
                    return Err(SurfaceProtocolError::InvalidOscAlignment {
                        byte_len: bytes.len(),
                    });
                }
                let raw: [u8; 4] = bytes[cursor..cursor + 4].try_into().map_err(|_| {
                    SurfaceProtocolError::InvalidOscAlignment {
                        byte_len: bytes.len(),
                    }
                })?;
                let val = f32::from_be_bytes(raw);
                if val.is_finite() {
                    normalized = val.clamp(0.0, 1.0);
                }
                cursor += 4;
                has_arg = true;
            }
            'i' => {
                if cursor + 4 > bytes.len() {
                    return Err(SurfaceProtocolError::InvalidOscAlignment {
                        byte_len: bytes.len(),
                    });
                }
                let raw: [u8; 4] = bytes[cursor..cursor + 4].try_into().map_err(|_| {
                    SurfaceProtocolError::InvalidOscAlignment {
                        byte_len: bytes.len(),
                    }
                })?;
                let val = i32::from_be_bytes(raw);
                normalized = (val as f32 / f32::from(MCU_FADER_MAX_RAW)).clamp(0.0, 1.0);
                cursor += 4;
                has_arg = true;
            }
            's' => {
                let text = read_padded_osc_string(bytes, &mut cursor)?;
                if let Ok(parsed) = text.parse::<f32>()
                    && parsed.is_finite()
                {
                    normalized = parsed.clamp(0.0, 1.0);
                }
                has_arg = true;
            }
            other => {
                return Err(SurfaceProtocolError::InvalidOscTypeTag(other.to_string()));
            }
        }
    }
    if has_arg && (address_prefix.is_empty() || address.starts_with(address_prefix)) {
        out.push(SurfaceInboundEvent::OscParameterWrite {
            address,
            normalized,
            bundle_timetag_ntp: inherited_timetag,
        });
    }
    Ok(())
}
