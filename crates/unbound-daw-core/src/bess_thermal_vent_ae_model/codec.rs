use std::collections::BTreeMap;

use serde_json::Value;

use crate::bess_thermal_vent_ae_model::eval::fnv1a_64;
use crate::bess_thermal_vent_ae_model::types::{
    BessModelError, BessThermalAssessment, EXTRA_FIELDS_KEY,
};

const CHECKSUM_HEADER_LEN: usize = 8;

fn hex_encode(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(char::from(DIGITS[usize::from(*byte >> 4)]));
        out.push(char::from(DIGITS[usize::from(*byte & 0x0f)]));
    }
    out
}

fn hex_nibble(byte: u8) -> Result<u8, BessModelError> {
    match byte {
        b'0'..=b'9' => Ok(byte - b'0'),
        b'a'..=b'f' => Ok(byte - b'a' + 10),
        b'A'..=b'F' => Ok(byte - b'A' + 10),
        _ => Err(BessModelError::CodecFailed),
    }
}

fn hex_decode(text: &str) -> Result<Vec<u8>, BessModelError> {
    let raw = text.as_bytes();
    if raw.len() % 2 != 0 {
        return Err(BessModelError::CodecFailed);
    }
    let mut out = Vec::with_capacity(raw.len() / 2);
    let mut index = 0_usize;
    while index < raw.len() {
        let high = hex_nibble(raw[index])?;
        let low = hex_nibble(raw[index + 1])?;
        out.push((high << 4) | low);
        index += 2;
    }
    Ok(out)
}

pub fn encode_extra_fields(assessment: &BessThermalAssessment) -> Result<Vec<u8>, BessModelError> {
    let body = serde_json::to_vec(assessment).map_err(|_| BessModelError::CodecFailed)?;
    let checksum = fnv1a_64(&body);
    let mut payload = Vec::with_capacity(CHECKSUM_HEADER_LEN + body.len());
    payload.extend_from_slice(&checksum.to_le_bytes());
    payload.extend_from_slice(&body);
    Ok(payload)
}

pub fn decode_extra_fields(payload: &[u8]) -> Result<BessThermalAssessment, BessModelError> {
    if payload.len() < CHECKSUM_HEADER_LEN {
        return Err(BessModelError::CodecFailed);
    }
    let (head, body) = payload.split_at(CHECKSUM_HEADER_LEN);
    let stored_checksum = u64::from_le_bytes([
        head[0], head[1], head[2], head[3], head[4], head[5], head[6], head[7],
    ]);
    let actual = fnv1a_64(body);
    if stored_checksum != actual {
        return Err(BessModelError::ChecksumMismatch);
    }
    serde_json::from_slice(body).map_err(|_| BessModelError::CodecFailed)
}

pub fn save_to_extra_fields(
    extra_fields: &mut BTreeMap<String, Value>,
    assessment: &BessThermalAssessment,
) -> Result<(), BessModelError> {
    let encoded = encode_extra_fields(assessment)?;
    extra_fields.insert(
        EXTRA_FIELDS_KEY.to_owned(),
        Value::String(hex_encode(&encoded)),
    );
    Ok(())
}

pub fn load_from_extra_fields(
    extra_fields: &BTreeMap<String, Value>,
) -> Result<Option<BessThermalAssessment>, BessModelError> {
    let Some(value) = extra_fields.get(EXTRA_FIELDS_KEY) else {
        return Ok(None);
    };
    let text = value.as_str().ok_or(BessModelError::CodecFailed)?;
    let bytes = hex_decode(text)?;
    let assessment = decode_extra_fields(&bytes)?;
    Ok(Some(assessment))
}
