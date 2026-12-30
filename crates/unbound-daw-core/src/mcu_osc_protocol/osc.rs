use serde::{Deserialize, Serialize};

use super::error::OscProtocolError;

pub const OSC_BUNDLE_HEADER: &[u8; 8] = b"#bundle\0";
pub const DEFAULT_MAX_OSC_PACKET_BYTES: usize = 65_536;
pub const DEFAULT_MAX_OSC_BUNDLE_DEPTH: usize = 16;
pub const DEFAULT_MAX_OSC_BUNDLE_ELEMENTS: usize = 1_024;
pub const HARD_MAX_OSC_BUNDLE_DEPTH: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct OscCodecConfig {
    pub max_packet_bytes: usize,
    pub max_bundle_depth: usize,
    pub max_bundle_elements: usize,
    pub osc_1_1_compat: bool,
}

impl Default for OscCodecConfig {
    fn default() -> Self {
        Self {
            max_packet_bytes: DEFAULT_MAX_OSC_PACKET_BYTES,
            max_bundle_depth: DEFAULT_MAX_OSC_BUNDLE_DEPTH,
            max_bundle_elements: DEFAULT_MAX_OSC_BUNDLE_ELEMENTS,
            osc_1_1_compat: false,
        }
    }
}

impl OscCodecConfig {
    pub fn osc_1_1() -> Self {
        Self {
            osc_1_1_compat: true,
            ..Self::default()
        }
    }

    fn effective_max_depth(self) -> usize {
        self.max_bundle_depth.min(HARD_MAX_OSC_BUNDLE_DEPTH)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct OscTimetag {
    pub seconds: u32,
    pub fractional: u32,
}

impl OscTimetag {
    pub const IMMEDIATE: Self = Self {
        seconds: 0,
        fractional: 1,
    };

    pub const fn new(seconds: u32, fractional: u32) -> Self {
        Self {
            seconds,
            fractional,
        }
    }

    pub const fn is_immediate(self) -> bool {
        self.seconds == 0 && self.fractional == 1
    }

    pub const fn to_u64(self) -> u64 {
        ((self.seconds as u64) << 32) | (self.fractional as u64)
    }

    pub const fn from_u64(raw: u64) -> Self {
        Self {
            seconds: (raw >> 32) as u32,
            fractional: (raw & 0xFFFF_FFFF) as u32,
        }
    }

    pub fn to_be_bytes(self) -> [u8; 8] {
        self.to_u64().to_be_bytes()
    }

    pub fn from_be_bytes(bytes: [u8; 8]) -> Self {
        Self::from_u64(u64::from_be_bytes(bytes))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum OscArg {
    Int32(i32),
    Float32(f32),
    String(String),
    Blob(Vec<u8>),
    True,
    False,
    Nil,
    Impulse,
}

impl OscArg {
    pub fn type_tag(&self) -> char {
        match self {
            Self::Int32(_) => 'i',
            Self::Float32(_) => 'f',
            Self::String(_) => 's',
            Self::Blob(_) => 'b',
            Self::True => 'T',
            Self::False => 'F',
            Self::Nil => 'N',
            Self::Impulse => 'I',
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OscMessage {
    pub address: String,
    pub args: Vec<OscArg>,
}

impl OscMessage {
    pub fn new(address: impl Into<String>, args: Vec<OscArg>) -> Self {
        Self {
            address: address.into(),
            args,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OscBundle {
    pub timetag: OscTimetag,
    pub elements: Vec<OscPacket>,
}

impl OscBundle {
    pub fn new(timetag: OscTimetag, elements: Vec<OscPacket>) -> Self {
        Self { timetag, elements }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum OscPacket {
    Message(OscMessage),
    Bundle(OscBundle),
}

pub fn encode_osc_packet(packet: &OscPacket) -> Result<Vec<u8>, OscProtocolError> {
    encode_osc_packet_with_config(packet, OscCodecConfig::default())
}

pub fn encode_osc_packet_with_config(
    packet: &OscPacket,
    config: OscCodecConfig,
) -> Result<Vec<u8>, OscProtocolError> {
    let bytes = encode_packet_iter(packet, config)?;
    if bytes.len() > config.max_packet_bytes {
        return Err(OscProtocolError::PacketTooLarge {
            max: config.max_packet_bytes,
            actual: bytes.len(),
        });
    }
    Ok(bytes)
}

pub fn decode_osc_packet(bytes: &[u8]) -> Result<OscPacket, OscProtocolError> {
    decode_osc_packet_with_config(bytes, OscCodecConfig::default())
}

pub fn decode_osc_packet_with_config(
    bytes: &[u8],
    config: OscCodecConfig,
) -> Result<OscPacket, OscProtocolError> {
    if bytes.is_empty() {
        return Err(OscProtocolError::EmptyPacket);
    }
    if bytes.len() > config.max_packet_bytes {
        return Err(OscProtocolError::PacketTooLarge {
            max: config.max_packet_bytes,
            actual: bytes.len(),
        });
    }
    if !bytes.len().is_multiple_of(4) {
        return Err(OscProtocolError::UnalignedPacket(bytes.len()));
    }
    decode_packet_iter(bytes, config)
}

enum EncodeFrame<'a> {
    Bundle {
        bundle: &'a OscBundle,
        next_index: usize,
        buf: Vec<u8>,
    },
}

fn encode_packet_iter(
    root: &OscPacket,
    config: OscCodecConfig,
) -> Result<Vec<u8>, OscProtocolError> {
    let max_depth = config.effective_max_depth();
    let mut stack: Vec<EncodeFrame<'_>> = Vec::new();
    let mut current: Option<&OscPacket> = Some(root);

    loop {
        if let Some(pkt) = current.take() {
            match pkt {
                OscPacket::Message(msg) => {
                    let encoded = encode_message_bytes(msg, config)?;
                    if let Some(frame) = stack.last_mut() {
                        append_bundle_element(frame, &encoded, config)?;
                    } else {
                        return Ok(encoded);
                    }
                }
                OscPacket::Bundle(bundle) => {
                    let depth = stack.len() + 1;
                    if depth > max_depth {
                        return Err(OscProtocolError::BundleDepthExceeded(max_depth));
                    }
                    if bundle.elements.len() > config.max_bundle_elements {
                        return Err(OscProtocolError::BundleElementCountExceeded(
                            config.max_bundle_elements,
                        ));
                    }
                    let mut buf = Vec::with_capacity(16);
                    buf.extend_from_slice(OSC_BUNDLE_HEADER);
                    buf.extend_from_slice(&bundle.timetag.to_be_bytes());
                    stack.push(EncodeFrame::Bundle {
                        bundle,
                        next_index: 0,
                        buf,
                    });
                }
            }
        } else if let Some(EncodeFrame::Bundle {
            bundle,
            next_index,
            buf: _,
        }) = stack.last_mut()
        {
            if *next_index < bundle.elements.len() {
                let elem = &bundle.elements[*next_index];
                *next_index += 1;
                current = Some(elem);
            } else if let Some(EncodeFrame::Bundle { buf, .. }) = stack.pop() {
                if buf.len() > config.max_packet_bytes {
                    return Err(OscProtocolError::PacketTooLarge {
                        max: config.max_packet_bytes,
                        actual: buf.len(),
                    });
                }
                if let Some(parent) = stack.last_mut() {
                    append_bundle_element(parent, &buf, config)?;
                } else {
                    return Ok(buf);
                }
            }
        } else {
            return Err(OscProtocolError::EmptyPacket);
        }
    }
}

fn append_bundle_element(
    frame: &mut EncodeFrame<'_>,
    encoded: &[u8],
    config: OscCodecConfig,
) -> Result<(), OscProtocolError> {
    let EncodeFrame::Bundle { buf, .. } = frame;
    let elem_len =
        i32::try_from(encoded.len()).map_err(|_| OscProtocolError::ArithmeticOverflow)?;
    let new_len = buf
        .len()
        .checked_add(4)
        .and_then(|v| v.checked_add(encoded.len()))
        .ok_or(OscProtocolError::ArithmeticOverflow)?;
    if new_len > config.max_packet_bytes {
        return Err(OscProtocolError::PacketTooLarge {
            max: config.max_packet_bytes,
            actual: new_len,
        });
    }
    buf.extend_from_slice(&elem_len.to_be_bytes());
    buf.extend_from_slice(encoded);
    Ok(())
}

fn encode_message_bytes(
    msg: &OscMessage,
    config: OscCodecConfig,
) -> Result<Vec<u8>, OscProtocolError> {
    validate_osc_address(&msg.address)?;
    let mut buf = Vec::new();
    write_osc_string(&mut buf, &msg.address)?;

    let mut type_tags = String::with_capacity(msg.args.len() + 1);
    type_tags.push(',');
    for arg in &msg.args {
        if matches!(arg, OscArg::Impulse) && !config.osc_1_1_compat {
            return Err(OscProtocolError::UnsupportedTypeTag('I'));
        }
        type_tags.push(arg.type_tag());
    }
    write_osc_string(&mut buf, &type_tags)?;

    for arg in &msg.args {
        match arg {
            OscArg::Int32(v) => buf.extend_from_slice(&v.to_be_bytes()),
            OscArg::Float32(v) => buf.extend_from_slice(&v.to_bits().to_be_bytes()),
            OscArg::String(s) => write_osc_string(&mut buf, s)?,
            OscArg::Blob(data) => {
                let len =
                    i32::try_from(data.len()).map_err(|_| OscProtocolError::ArithmeticOverflow)?;
                buf.extend_from_slice(&len.to_be_bytes());
                buf.extend_from_slice(data);
                let pad = (4 - (data.len() % 4)) % 4;
                buf.extend(std::iter::repeat_n(0u8, pad));
            }
            OscArg::True | OscArg::False | OscArg::Nil | OscArg::Impulse => {}
        }
        if buf.len() > config.max_packet_bytes {
            return Err(OscProtocolError::PacketTooLarge {
                max: config.max_packet_bytes,
                actual: buf.len(),
            });
        }
    }
    Ok(buf)
}

struct DecodeFrame<'a> {
    slice: &'a [u8],
    cursor: usize,
    timetag: OscTimetag,
    elements: Vec<OscPacket>,
}

fn decode_packet_iter(root: &[u8], config: OscCodecConfig) -> Result<OscPacket, OscProtocolError> {
    let max_depth = config.effective_max_depth();
    let mut stack: Vec<DecodeFrame<'_>> = Vec::new();
    let mut current: Option<&[u8]> = Some(root);

    loop {
        if let Some(slice) = current.take() {
            if slice.is_empty() {
                return Err(OscProtocolError::EmptyPacket);
            }
            if !slice.len().is_multiple_of(4) {
                return Err(OscProtocolError::UnalignedPacket(slice.len()));
            }
            if slice.starts_with(b"#") {
                if slice.len() < 16 || !slice.starts_with(OSC_BUNDLE_HEADER) {
                    return Err(OscProtocolError::InvalidBundleHeader);
                }
                let depth = stack.len() + 1;
                if depth > max_depth {
                    return Err(OscProtocolError::BundleDepthExceeded(max_depth));
                }
                let mut tt_bytes = [0u8; 8];
                tt_bytes.copy_from_slice(&slice[8..16]);
                let timetag = OscTimetag::from_be_bytes(tt_bytes);
                stack.push(DecodeFrame {
                    slice,
                    cursor: 16,
                    timetag,
                    elements: Vec::new(),
                });
            } else {
                let msg = decode_message_bytes(slice, config)?;
                let pkt = OscPacket::Message(msg);
                if let Some(parent) = stack.last_mut() {
                    parent.elements.push(pkt);
                } else {
                    return Ok(pkt);
                }
            }
        } else if let Some(top) = stack.last_mut() {
            if top.cursor < top.slice.len() {
                if top.elements.len() >= config.max_bundle_elements {
                    return Err(OscProtocolError::BundleElementCountExceeded(
                        config.max_bundle_elements,
                    ));
                }
                let remaining = top.slice.len() - top.cursor;
                if remaining < 4 {
                    return Err(OscProtocolError::TruncatedBuffer {
                        offset: top.cursor,
                        needed: 4,
                        remaining,
                    });
                }
                let mut size_bytes = [0u8; 4];
                size_bytes.copy_from_slice(&top.slice[top.cursor..top.cursor + 4]);
                let signed_size = i32::from_be_bytes(size_bytes);
                if signed_size <= 0 {
                    return Err(OscProtocolError::InvalidSignedLength(signed_size));
                }
                let elem_size = usize::try_from(signed_size)
                    .map_err(|_| OscProtocolError::InvalidSignedLength(signed_size))?;
                if !elem_size.is_multiple_of(4) {
                    return Err(OscProtocolError::InvalidBundleElementSize(elem_size));
                }
                let start = top
                    .cursor
                    .checked_add(4)
                    .ok_or(OscProtocolError::ArithmeticOverflow)?;
                let end = start
                    .checked_add(elem_size)
                    .ok_or(OscProtocolError::ArithmeticOverflow)?;
                if end > top.slice.len() {
                    return Err(OscProtocolError::TruncatedBuffer {
                        offset: start,
                        needed: elem_size,
                        remaining: top.slice.len().saturating_sub(start),
                    });
                }
                top.cursor = end;
                current = Some(&top.slice[start..end]);
            } else if let Some(done) = stack.pop() {
                let pkt = OscPacket::Bundle(OscBundle {
                    timetag: done.timetag,
                    elements: done.elements,
                });
                if let Some(parent) = stack.last_mut() {
                    parent.elements.push(pkt);
                } else {
                    return Ok(pkt);
                }
            }
        } else {
            return Err(OscProtocolError::EmptyPacket);
        }
    }
}

fn decode_message_bytes(
    bytes: &[u8],
    config: OscCodecConfig,
) -> Result<OscMessage, OscProtocolError> {
    let mut cursor = 0usize;
    let address = read_osc_string(bytes, &mut cursor)?;
    validate_osc_address(&address)?;

    if cursor == bytes.len() {
        return Ok(OscMessage {
            address,
            args: Vec::new(),
        });
    }

    let type_tags = read_osc_string(bytes, &mut cursor)?;
    let mut tag_chars = type_tags.chars();
    if tag_chars.next() != Some(',') {
        return Err(OscProtocolError::InvalidTypeTagPrefix);
    }

    let mut args = Vec::new();
    for tag in tag_chars {
        let arg = match tag {
            'i' => {
                let raw = read_exact_4(bytes, &mut cursor)?;
                OscArg::Int32(i32::from_be_bytes(raw))
            }
            'f' => {
                let raw = read_exact_4(bytes, &mut cursor)?;
                OscArg::Float32(f32::from_bits(u32::from_be_bytes(raw)))
            }
            's' => {
                let s = read_osc_string(bytes, &mut cursor)?;
                OscArg::String(s)
            }
            'b' => {
                let raw_len = read_exact_4(bytes, &mut cursor)?;
                let signed_len = i32::from_be_bytes(raw_len);
                if signed_len < 0 {
                    return Err(OscProtocolError::InvalidSignedLength(signed_len));
                }
                let blob_len = usize::try_from(signed_len)
                    .map_err(|_| OscProtocolError::InvalidSignedLength(signed_len))?;
                let pad = (4 - (blob_len % 4)) % 4;
                let total = blob_len
                    .checked_add(pad)
                    .ok_or(OscProtocolError::ArithmeticOverflow)?;
                let end = cursor
                    .checked_add(total)
                    .ok_or(OscProtocolError::ArithmeticOverflow)?;
                if end > bytes.len() {
                    return Err(OscProtocolError::TruncatedBuffer {
                        offset: cursor,
                        needed: total,
                        remaining: bytes.len().saturating_sub(cursor),
                    });
                }
                let data_end = cursor + blob_len;
                for (pad_idx, &b) in bytes.iter().enumerate().take(end).skip(data_end) {
                    if b != 0 {
                        return Err(OscProtocolError::NonZeroPadding {
                            offset: pad_idx,
                            byte: b,
                        });
                    }
                }
                let blob = bytes[cursor..data_end].to_vec();
                cursor = end;
                OscArg::Blob(blob)
            }
            'T' => OscArg::True,
            'F' => OscArg::False,
            'N' => OscArg::Nil,
            'I' if config.osc_1_1_compat => OscArg::Impulse,
            other => return Err(OscProtocolError::UnsupportedTypeTag(other)),
        };
        args.push(arg);
    }

    if cursor != bytes.len() {
        return Err(OscProtocolError::TrailingBytes(bytes.len() - cursor));
    }

    Ok(OscMessage { address, args })
}

fn validate_osc_address(address: &str) -> Result<(), OscProtocolError> {
    if address.is_empty() || !address.starts_with('/') {
        return Err(OscProtocolError::InvalidAddress(address.to_string()));
    }
    if address.as_bytes().contains(&0) {
        return Err(OscProtocolError::InteriorNulByte);
    }
    Ok(())
}

fn write_osc_string(buf: &mut Vec<u8>, s: &str) -> Result<(), OscProtocolError> {
    let bytes = s.as_bytes();
    if bytes.contains(&0) {
        return Err(OscProtocolError::InteriorNulByte);
    }
    buf.extend_from_slice(bytes);
    buf.push(0);
    let pad = (4 - (buf.len() % 4)) % 4;
    buf.extend(std::iter::repeat_n(0u8, pad));
    Ok(())
}

fn read_osc_string(bytes: &[u8], cursor: &mut usize) -> Result<String, OscProtocolError> {
    let start = *cursor;
    if start >= bytes.len() {
        return Err(OscProtocolError::TruncatedBuffer {
            offset: start,
            needed: 4,
            remaining: 0,
        });
    }
    let rel_nul = bytes[start..]
        .iter()
        .position(|&b| b == 0)
        .ok_or(OscProtocolError::UnterminatedString(start))?;
    let nul_pos = start + rel_nul;
    let raw_len = rel_nul + 1;
    let pad = (4 - (raw_len % 4)) % 4;
    let end = start
        .checked_add(raw_len)
        .and_then(|v| v.checked_add(pad))
        .ok_or(OscProtocolError::ArithmeticOverflow)?;
    if end > bytes.len() {
        return Err(OscProtocolError::TruncatedBuffer {
            offset: start,
            needed: raw_len + pad,
            remaining: bytes.len().saturating_sub(start),
        });
    }
    for (pad_idx, &b) in bytes.iter().enumerate().take(end).skip(nul_pos + 1) {
        if b != 0 {
            return Err(OscProtocolError::NonZeroPadding {
                offset: pad_idx,
                byte: b,
            });
        }
    }
    let text = std::str::from_utf8(&bytes[start..nul_pos])
        .map_err(|_| OscProtocolError::InvalidUtf8(start))?;
    *cursor = end;
    Ok(text.to_string())
}

fn read_exact_4(bytes: &[u8], cursor: &mut usize) -> Result<[u8; 4], OscProtocolError> {
    let start = *cursor;
    let end = start
        .checked_add(4)
        .ok_or(OscProtocolError::ArithmeticOverflow)?;
    if end > bytes.len() {
        return Err(OscProtocolError::TruncatedBuffer {
            offset: start,
            needed: 4,
            remaining: bytes.len().saturating_sub(start),
        });
    }
    let mut out = [0u8; 4];
    out.copy_from_slice(&bytes[start..end]);
    *cursor = end;
    Ok(out)
}
