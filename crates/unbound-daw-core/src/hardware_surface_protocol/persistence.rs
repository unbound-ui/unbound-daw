use std::collections::BTreeMap;

use crate::hardware_surface_protocol::calibration::validate_curve;
use crate::hardware_surface_protocol::types::{
    FaderCalibrationCurve, SurfaceProtocolConfig, SurfaceProtocolError, SurfaceProtocolKind,
};

fn escape_json_string(input: &str, out: &mut String) {
    out.push('"');
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn protocol_to_str(kind: SurfaceProtocolKind) -> &'static str {
    match kind {
        SurfaceProtocolKind::MackieControlUniversal => "mcu",
        SurfaceProtocolKind::ProToolsHui => "hui",
        SurfaceProtocolKind::OpenSoundControl11 => "osc_1_1",
    }
}

fn protocol_from_str(text: &str) -> Result<SurfaceProtocolKind, SurfaceProtocolError> {
    match text {
        "mcu" => Ok(SurfaceProtocolKind::MackieControlUniversal),
        "hui" => Ok(SurfaceProtocolKind::ProToolsHui),
        "osc_1_1" => Ok(SurfaceProtocolKind::OpenSoundControl11),
        other => Err(SurfaceProtocolError::SerializationFailed(format!(
            "unknown protocol: {other}"
        ))),
    }
}

fn format_f32_canonical(val: f32) -> Result<String, SurfaceProtocolError> {
    if !val.is_finite() {
        return Err(SurfaceProtocolError::CalibrationOutOfRange);
    }
    Ok(format!("{val:.6}"))
}

pub fn export_config_json(config: &SurfaceProtocolConfig) -> Result<String, SurfaceProtocolError> {
    let mut out = String::from("{");
    out.push_str("\"bank_offset\":");
    out.push_str(&config.bank_offset.to_string());
    out.push_str(",\"bank_size\":");
    out.push_str(&config.bank_size.to_string());
    out.push_str(",\"calibrations\":{");
    for (idx, (strip, curve)) in config.calibrations.iter().enumerate() {
        validate_curve(curve)?;
        if idx > 0 {
            out.push(',');
        }
        escape_json_string(&strip.to_string(), &mut out);
        out.push_str(":{\"deadband_raw\":");
        out.push_str(&curve.deadband_raw.to_string());
        out.push_str(",\"raw_max\":");
        out.push_str(&curve.raw_max.to_string());
        out.push_str(",\"raw_min\":");
        out.push_str(&curve.raw_min.to_string());
        out.push_str(",\"raw_unity_0db\":");
        out.push_str(&curve.raw_unity_0db.to_string());
        out.push_str(",\"taper_exponent\":");
        out.push_str(&format_f32_canonical(curve.taper_exponent)?);
        out.push('}');
    }
    out.push_str("},\"echo_suppression_ms\":");
    out.push_str(&config.echo_suppression_ms.to_string());
    out.push_str(",\"hui_ping_interval_ms\":");
    out.push_str(&config.hui_ping_interval_ms.to_string());
    out.push_str(",\"osc_address_prefix\":");
    escape_json_string(&config.osc_address_prefix, &mut out);
    out.push_str(",\"protocol\":");
    escape_json_string(protocol_to_str(config.protocol), &mut out);
    out.push('}');
    Ok(out)
}

#[derive(Debug, Clone)]
enum JsonValue {
    Object(BTreeMap<String, JsonValue>),
    String(String),
    Number(String),
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            bytes: input.as_bytes(),
            pos: 0,
        }
    }

    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() {
            match self.bytes[self.pos] {
                b' ' | b'\t' | b'\r' | b'\n' => self.pos += 1,
                _ => break,
            }
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.skip_ws();
        self.bytes.get(self.pos).copied()
    }

    fn expect_byte(&mut self, expected: u8) -> Result<(), SurfaceProtocolError> {
        match self.peek() {
            Some(b) if b == expected => {
                self.pos += 1;
                Ok(())
            }
            _ => Err(SurfaceProtocolError::SerializationFailed(format!(
                "expected byte {} at offset {}",
                expected as char, self.pos
            ))),
        }
    }

    fn parse_string(&mut self) -> Result<String, SurfaceProtocolError> {
        self.expect_byte(b'"')?;
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            self.pos += 1;
            match b {
                b'"' => return Ok(out),
                b'\\' => {
                    if self.pos >= self.bytes.len() {
                        return Err(SurfaceProtocolError::SerializationFailed(String::from(
                            "unterminated escape",
                        )));
                    }
                    let esc = self.bytes[self.pos];
                    self.pos += 1;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            if self.pos + 4 > self.bytes.len() {
                                return Err(SurfaceProtocolError::SerializationFailed(
                                    String::from("truncated unicode escape"),
                                ));
                            }
                            let hex = std::str::from_utf8(&self.bytes[self.pos..self.pos + 4])
                                .map_err(|_| {
                                    SurfaceProtocolError::SerializationFailed(String::from(
                                        "invalid unicode escape",
                                    ))
                                })?;
                            let code = u32::from_str_radix(hex, 16).map_err(|_| {
                                SurfaceProtocolError::SerializationFailed(String::from(
                                    "invalid unicode hex",
                                ))
                            })?;
                            let ch = char::from_u32(code).ok_or_else(|| {
                                SurfaceProtocolError::SerializationFailed(String::from(
                                    "invalid unicode scalar",
                                ))
                            })?;
                            out.push(ch);
                            self.pos += 4;
                        }
                        _ => {
                            return Err(SurfaceProtocolError::SerializationFailed(String::from(
                                "unsupported escape sequence",
                            )));
                        }
                    }
                }
                _ => {
                    let start = self.pos - 1;
                    let remaining = std::str::from_utf8(&self.bytes[start..]).map_err(|_| {
                        SurfaceProtocolError::SerializationFailed(String::from("invalid utf-8"))
                    })?;
                    let ch = remaining.chars().next().ok_or_else(|| {
                        SurfaceProtocolError::SerializationFailed(String::from("unexpected eof"))
                    })?;
                    out.push(ch);
                    self.pos = start + ch.len_utf8();
                }
            }
        }
        Err(SurfaceProtocolError::SerializationFailed(String::from(
            "unterminated string",
        )))
    }

    fn parse_number(&mut self) -> Result<String, SurfaceProtocolError> {
        self.skip_ws();
        let start = self.pos;
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b.is_ascii_digit() || matches!(b, b'-' | b'+' | b'.' | b'e' | b'E') {
                self.pos += 1;
            } else {
                break;
            }
        }
        if start == self.pos {
            return Err(SurfaceProtocolError::SerializationFailed(String::from(
                "expected number",
            )));
        }
        let text = std::str::from_utf8(&self.bytes[start..self.pos]).map_err(|_| {
            SurfaceProtocolError::SerializationFailed(String::from("invalid number"))
        })?;
        Ok(text.to_owned())
    }

    fn parse_value(&mut self) -> Result<JsonValue, SurfaceProtocolError> {
        match self.peek() {
            Some(b'{') => Ok(JsonValue::Object(self.parse_object()?)),
            Some(b'"') => Ok(JsonValue::String(self.parse_string()?)),
            Some(b) if b.is_ascii_digit() || b == b'-' => {
                Ok(JsonValue::Number(self.parse_number()?))
            }
            _ => Err(SurfaceProtocolError::SerializationFailed(String::from(
                "unexpected json token",
            ))),
        }
    }

    fn parse_object(&mut self) -> Result<BTreeMap<String, JsonValue>, SurfaceProtocolError> {
        self.expect_byte(b'{')?;
        let mut map = BTreeMap::new();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(map);
        }
        loop {
            let key = self.parse_string()?;
            self.expect_byte(b':')?;
            let val = self.parse_value()?;
            map.insert(key, val);
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(map);
                }
                _ => {
                    return Err(SurfaceProtocolError::SerializationFailed(String::from(
                        "expected ',' or '}' in object",
                    )));
                }
            }
        }
    }
}

fn require_string(
    map: &BTreeMap<String, JsonValue>,
    key: &str,
) -> Result<String, SurfaceProtocolError> {
    match map.get(key) {
        Some(JsonValue::String(s)) => Ok(s.clone()),
        _ => Err(SurfaceProtocolError::SerializationFailed(format!(
            "missing or invalid string field: {key}"
        ))),
    }
}

fn require_u64(map: &BTreeMap<String, JsonValue>, key: &str) -> Result<u64, SurfaceProtocolError> {
    match map.get(key) {
        Some(JsonValue::Number(s)) => s.parse::<u64>().map_err(|_| {
            SurfaceProtocolError::SerializationFailed(format!("invalid u64 field: {key}"))
        }),
        _ => Err(SurfaceProtocolError::SerializationFailed(format!(
            "missing or invalid integer field: {key}"
        ))),
    }
}

fn require_f32(map: &BTreeMap<String, JsonValue>, key: &str) -> Result<f32, SurfaceProtocolError> {
    match map.get(key) {
        Some(JsonValue::Number(s)) => s.parse::<f32>().map_err(|_| {
            SurfaceProtocolError::SerializationFailed(format!("invalid f32 field: {key}"))
        }),
        _ => Err(SurfaceProtocolError::SerializationFailed(format!(
            "missing or invalid float field: {key}"
        ))),
    }
}

pub fn import_config_json(raw: &str) -> Result<SurfaceProtocolConfig, SurfaceProtocolError> {
    let mut parser = JsonParser::new(raw);
    let root = parser.parse_object()?;
    parser.skip_ws();
    if parser.pos != parser.bytes.len() {
        return Err(SurfaceProtocolError::SerializationFailed(String::from(
            "trailing characters after json object",
        )));
    }
    let protocol = protocol_from_str(&require_string(&root, "protocol")?)?;
    let bank_size = u8::try_from(require_u64(&root, "bank_size")?).map_err(|_| {
        SurfaceProtocolError::SerializationFailed(String::from("bank_size out of range"))
    })?;
    let bank_offset = u16::try_from(require_u64(&root, "bank_offset")?).map_err(|_| {
        SurfaceProtocolError::SerializationFailed(String::from("bank_offset out of range"))
    })?;
    let echo_suppression_ms = require_u64(&root, "echo_suppression_ms")?;
    let hui_ping_interval_ms = require_u64(&root, "hui_ping_interval_ms")?;
    let osc_address_prefix = require_string(&root, "osc_address_prefix")?;
    let mut calibrations = BTreeMap::new();
    let Some(JsonValue::Object(cal_obj)) = root.get("calibrations") else {
        return Err(SurfaceProtocolError::SerializationFailed(String::from(
            "missing calibrations object",
        )));
    };
    for (strip_key, curve_val) in cal_obj {
        let strip = strip_key.parse::<u8>().map_err(|_| {
            SurfaceProtocolError::SerializationFailed(format!("invalid strip index: {strip_key}"))
        })?;
        let JsonValue::Object(curve_map) = curve_val else {
            return Err(SurfaceProtocolError::SerializationFailed(String::from(
                "calibration entry must be object",
            )));
        };
        let raw_min = u16::try_from(require_u64(curve_map, "raw_min")?).map_err(|_| {
            SurfaceProtocolError::SerializationFailed(String::from("raw_min out of range"))
        })?;
        let raw_unity_0db =
            u16::try_from(require_u64(curve_map, "raw_unity_0db")?).map_err(|_| {
                SurfaceProtocolError::SerializationFailed(String::from(
                    "raw_unity_0db out of range",
                ))
            })?;
        let raw_max = u16::try_from(require_u64(curve_map, "raw_max")?).map_err(|_| {
            SurfaceProtocolError::SerializationFailed(String::from("raw_max out of range"))
        })?;
        let deadband_raw =
            u16::try_from(require_u64(curve_map, "deadband_raw")?).map_err(|_| {
                SurfaceProtocolError::SerializationFailed(String::from("deadband_raw out of range"))
            })?;
        let taper_exponent = require_f32(curve_map, "taper_exponent")?;
        let curve = FaderCalibrationCurve {
            raw_min,
            raw_unity_0db,
            raw_max,
            deadband_raw,
            taper_exponent,
        };
        validate_curve(&curve)?;
        calibrations.insert(strip, curve);
    }
    Ok(SurfaceProtocolConfig {
        protocol,
        bank_size,
        bank_offset,
        echo_suppression_ms,
        hui_ping_interval_ms,
        osc_address_prefix,
        calibrations,
    })
}
