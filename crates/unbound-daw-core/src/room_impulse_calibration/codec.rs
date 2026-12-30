use std::collections::BTreeMap;

use super::model::{
    FrequencyBin, MeasurementPoint, ROOM_IR_CALIBRATION_EXTRA_KEY, RoomIrCalibrationError,
    RoomIrCalibrationProfile, RoomTargetProfile, SmoothingOctave, TargetCurvePoint,
    validate_room_profile,
};

fn codec_err(message: impl Into<String>) -> RoomIrCalibrationError {
    RoomIrCalibrationError::CodecError(message.into())
}

fn push_escaped_str(out: &mut String, value: &str) {
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let code = c as u32;
                out.push_str(&format!("\\u{code:04x}"));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn format_f64(out: &mut String, value: f64) -> Result<(), RoomIrCalibrationError> {
    if !value.is_finite() {
        return Err(RoomIrCalibrationError::NonFiniteValue);
    }
    let normalized = if value == 0.0 { 0.0 } else { value };
    out.push_str(&format!("{normalized}"));
    if !normalized.to_string().contains(['.', 'e', 'E']) {
        out.push_str(".0");
    }
    Ok(())
}

pub fn encode_room_profile_json(
    profile: &RoomIrCalibrationProfile,
) -> Result<String, RoomIrCalibrationError> {
    validate_room_profile(profile)?;
    let mut out = String::with_capacity(512);
    out.push('{');

    out.push_str("\"display_name\":");
    push_escaped_str(&mut out, &profile.display_name);

    out.push_str(",\"enabled\":");
    out.push_str(if profile.enabled { "true" } else { "false" });

    out.push_str(",\"max_boost_db\":");
    format_f64(&mut out, profile.max_boost_db)?;

    out.push_str(",\"max_cut_db\":");
    format_f64(&mut out, profile.max_cut_db)?;

    out.push_str(",\"measurements\":[");
    for (idx, m) in profile.measurements.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        out.push_str("{\"bins\":[");
        for (b_idx, bin) in m.bins.iter().enumerate() {
            if b_idx > 0 {
                out.push(',');
            }
            out.push_str("{\"freq_hz\":");
            format_f64(&mut out, bin.freq_hz)?;
            out.push_str(",\"magnitude_db\":");
            format_f64(&mut out, bin.magnitude_db)?;
            out.push_str(",\"phase_rad\":");
            format_f64(&mut out, bin.phase_rad)?;
            out.push('}');
        }
        out.push_str("],\"id\":");
        push_escaped_str(&mut out, &m.id);
        out.push_str(",\"impulse_delay_ms\":");
        format_f64(&mut out, m.impulse_delay_ms)?;
        out.push_str(",\"label\":");
        push_escaped_str(&mut out, &m.label);
        out.push_str(",\"position_m\":[");
        format_f64(&mut out, m.position_m[0])?;
        out.push(',');
        format_f64(&mut out, m.position_m[1])?;
        out.push(',');
        format_f64(&mut out, m.position_m[2])?;
        out.push_str("],\"weight\":");
        format_f64(&mut out, m.weight)?;
        out.push('}');
    }
    out.push(']');

    out.push_str(",\"profile_id\":");
    push_escaped_str(&mut out, &profile.profile_id);

    out.push_str(",\"sample_rate_hz\":");
    out.push_str(&profile.sample_rate_hz.to_string());

    out.push_str(",\"schema_version\":");
    out.push_str(&profile.schema_version.to_string());

    out.push_str(",\"smoothing\":");
    push_escaped_str(&mut out, profile.smoothing.as_id());

    out.push_str(",\"target_points\":[");
    for (idx, pt) in profile.target_points.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        out.push_str("{\"freq_hz\":");
        format_f64(&mut out, pt.freq_hz)?;
        out.push_str(",\"target_db\":");
        format_f64(&mut out, pt.target_db)?;
        out.push('}');
    }
    out.push(']');

    out.push_str(",\"target_profile\":");
    push_escaped_str(&mut out, profile.target_profile.as_id());

    out.push('}');
    Ok(out)
}

#[derive(Debug, Clone, PartialEq)]
enum JsonValue {
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<JsonValue>),
    Object(BTreeMap<String, JsonValue>),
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
        while let Some(&b) = self.bytes.get(self.pos) {
            if b.is_ascii_whitespace() {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn expect_byte(&mut self, expected: u8) -> Result<(), RoomIrCalibrationError> {
        self.skip_ws();
        match self.peek() {
            Some(b) if b == expected => {
                self.pos += 1;
                Ok(())
            }
            _ => Err(codec_err(format!("期望字符 '{}'", expected as char))),
        }
    }

    fn parse_value(&mut self) -> Result<JsonValue, RoomIrCalibrationError> {
        self.skip_ws();
        match self.peek() {
            Some(b'{') => self.parse_object(),
            Some(b'[') => self.parse_array(),
            Some(b'"') => self.parse_string().map(JsonValue::String),
            Some(b't') => self.parse_literal(b"true", JsonValue::Bool(true)),
            Some(b'f') => self.parse_literal(b"false", JsonValue::Bool(false)),
            Some(b'-' | b'0'..=b'9') => self.parse_number().map(JsonValue::Number),
            _ => Err(codec_err("无效的 JSON 值")),
        }
    }

    fn parse_literal(
        &mut self,
        literal: &[u8],
        value: JsonValue,
    ) -> Result<JsonValue, RoomIrCalibrationError> {
        let end = self.pos + literal.len();
        if self.bytes.get(self.pos..end) == Some(literal) {
            self.pos = end;
            Ok(value)
        } else {
            Err(codec_err("无效的布尔字面量"))
        }
    }

    fn parse_string(&mut self) -> Result<String, RoomIrCalibrationError> {
        self.expect_byte(b'"')?;
        let mut out = String::new();
        while let Some(&b) = self.bytes.get(self.pos) {
            self.pos += 1;
            match b {
                b'"' => return Ok(out),
                b'\\' => {
                    let esc = self
                        .bytes
                        .get(self.pos)
                        .copied()
                        .ok_or_else(|| codec_err("字符串转义不完整"))?;
                    self.pos += 1;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let hex_end = self.pos + 4;
                            let hex_bytes = self
                                .bytes
                                .get(self.pos..hex_end)
                                .ok_or_else(|| codec_err("Unicode 转义不完整"))?;
                            let hex_str = std::str::from_utf8(hex_bytes)
                                .map_err(|_| codec_err("Unicode 转义不是合法 UTF-8"))?;
                            let code = u32::from_str_radix(hex_str, 16)
                                .map_err(|_| codec_err("Unicode 转义十六进制非法"))?;
                            let ch = char::from_u32(code)
                                .ok_or_else(|| codec_err("Unicode 码位非法"))?;
                            out.push(ch);
                            self.pos = hex_end;
                        }
                        _ => return Err(codec_err("不支持的转义序列")),
                    }
                }
                _ => {
                    self.pos -= 1;
                    let rest = std::str::from_utf8(&self.bytes[self.pos..])
                        .map_err(|_| codec_err("字符串包含非法 UTF-8"))?;
                    let ch = rest
                        .chars()
                        .next()
                        .ok_or_else(|| codec_err("字符串提前结束"))?;
                    out.push(ch);
                    self.pos += ch.len_utf8();
                }
            }
        }
        Err(codec_err("字符串缺少闭合引号"))
    }

    fn parse_number(&mut self) -> Result<f64, RoomIrCalibrationError> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        while let Some(b) = self.peek() {
            if b.is_ascii_digit() || matches!(b, b'.' | b'e' | b'E' | b'+' | b'-') {
                self.pos += 1;
            } else {
                break;
            }
        }
        let slice = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| codec_err("数值编码非法"))?;
        let val = slice
            .parse::<f64>()
            .map_err(|_| codec_err(format!("无法解析数值：{slice}")))?;
        if !val.is_finite() {
            return Err(RoomIrCalibrationError::NonFiniteValue);
        }
        Ok(val)
    }

    fn parse_array(&mut self) -> Result<JsonValue, RoomIrCalibrationError> {
        self.expect_byte(b'[')?;
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(JsonValue::Array(items));
        }
        loop {
            items.push(self.parse_value()?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b']') => {
                    self.pos += 1;
                    return Ok(JsonValue::Array(items));
                }
                _ => return Err(codec_err("数组缺少逗号或闭合括号")),
            }
        }
    }

    fn parse_object(&mut self) -> Result<JsonValue, RoomIrCalibrationError> {
        self.expect_byte(b'{')?;
        let mut map = BTreeMap::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsonValue::Object(map));
        }
        loop {
            let key = self.parse_string()?;
            self.expect_byte(b':')?;
            let val = self.parse_value()?;
            map.insert(key, val);
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(JsonValue::Object(map));
                }
                _ => return Err(codec_err("对象缺少逗号或闭合花括号")),
            }
        }
    }
}

fn require_field<'a>(
    obj: &'a BTreeMap<String, JsonValue>,
    key: &str,
) -> Result<&'a JsonValue, RoomIrCalibrationError> {
    obj.get(key)
        .ok_or_else(|| codec_err(format!("缺少必填字段：{key}")))
}

fn require_string(
    obj: &BTreeMap<String, JsonValue>,
    key: &str,
) -> Result<String, RoomIrCalibrationError> {
    match require_field(obj, key)? {
        JsonValue::String(s) => Ok(s.clone()),
        _ => Err(codec_err(format!("字段 {key} 必须为字符串"))),
    }
}

fn require_bool(
    obj: &BTreeMap<String, JsonValue>,
    key: &str,
) -> Result<bool, RoomIrCalibrationError> {
    match require_field(obj, key)? {
        JsonValue::Bool(b) => Ok(*b),
        _ => Err(codec_err(format!("字段 {key} 必须为布尔值"))),
    }
}

fn require_f64(
    obj: &BTreeMap<String, JsonValue>,
    key: &str,
) -> Result<f64, RoomIrCalibrationError> {
    match require_field(obj, key)? {
        JsonValue::Number(n) if n.is_finite() => Ok(*n),
        JsonValue::Number(_) => Err(RoomIrCalibrationError::NonFiniteValue),
        _ => Err(codec_err(format!("字段 {key} 必须为有限数值"))),
    }
}

fn require_u32(
    obj: &BTreeMap<String, JsonValue>,
    key: &str,
) -> Result<u32, RoomIrCalibrationError> {
    let val = require_f64(obj, key)?;
    if val < 0.0 || val > u32::MAX as f64 || val.fract() != 0.0 {
        return Err(codec_err(format!("字段 {key} 必须为非负整数")));
    }
    Ok(val as u32)
}

fn require_array<'a>(
    obj: &'a BTreeMap<String, JsonValue>,
    key: &str,
) -> Result<&'a [JsonValue], RoomIrCalibrationError> {
    match require_field(obj, key)? {
        JsonValue::Array(items) => Ok(items.as_slice()),
        _ => Err(codec_err(format!("字段 {key} 必须为数组"))),
    }
}

fn as_object(value: &JsonValue) -> Result<&BTreeMap<String, JsonValue>, RoomIrCalibrationError> {
    match value {
        JsonValue::Object(map) => Ok(map),
        _ => Err(codec_err("期望 JSON 对象")),
    }
}

pub fn decode_room_profile_json(
    raw: &str,
) -> Result<RoomIrCalibrationProfile, RoomIrCalibrationError> {
    let mut parser = JsonParser::new(raw);
    let root_value = parser.parse_value()?;
    parser.skip_ws();
    if parser.pos != parser.bytes.len() {
        return Err(codec_err("JSON 末尾存在多余内容"));
    }
    let root = as_object(&root_value)?;

    let schema_version = require_u32(root, "schema_version")?;
    let profile_id = require_string(root, "profile_id")?;
    let display_name = require_string(root, "display_name")?;
    let sample_rate_hz = require_u32(root, "sample_rate_hz")?;
    let smoothing_raw = require_string(root, "smoothing")?;
    let smoothing = SmoothingOctave::from_id(&smoothing_raw)
        .ok_or_else(|| codec_err(format!("未知平滑倍频程：{smoothing_raw}")))?;
    let target_raw = require_string(root, "target_profile")?;
    let target_profile = RoomTargetProfile::from_id(&target_raw)
        .ok_or_else(|| codec_err(format!("未知目标曲线类型：{target_raw}")))?;
    let max_boost_db = require_f64(root, "max_boost_db")?;
    let max_cut_db = require_f64(root, "max_cut_db")?;
    let enabled = require_bool(root, "enabled")?;

    let target_items = require_array(root, "target_points")?;
    let mut target_points = Vec::with_capacity(target_items.len());
    for item in target_items {
        let obj = as_object(item)?;
        target_points.push(TargetCurvePoint {
            freq_hz: require_f64(obj, "freq_hz")?,
            target_db: require_f64(obj, "target_db")?,
        });
    }

    let measurement_items = require_array(root, "measurements")?;
    let mut measurements = Vec::with_capacity(measurement_items.len());
    for item in measurement_items {
        let obj = as_object(item)?;
        let pos_items = require_array(obj, "position_m")?;
        if pos_items.len() != 3 {
            return Err(codec_err("position_m 必须包含恰好 3 个坐标值"));
        }
        let mut position_m = [0.0; 3];
        for (idx, coord) in pos_items.iter().enumerate() {
            match coord {
                JsonValue::Number(n) if n.is_finite() => position_m[idx] = *n,
                _ => return Err(codec_err("position_m 坐标必须为有限数值")),
            }
        }
        let bin_items = require_array(obj, "bins")?;
        let mut bins = Vec::with_capacity(bin_items.len());
        for bin_item in bin_items {
            let b_obj = as_object(bin_item)?;
            bins.push(FrequencyBin {
                freq_hz: require_f64(b_obj, "freq_hz")?,
                magnitude_db: require_f64(b_obj, "magnitude_db")?,
                phase_rad: require_f64(b_obj, "phase_rad")?,
            });
        }
        measurements.push(MeasurementPoint {
            id: require_string(obj, "id")?,
            label: require_string(obj, "label")?,
            position_m,
            weight: require_f64(obj, "weight")?,
            impulse_delay_ms: require_f64(obj, "impulse_delay_ms")?,
            bins,
        });
    }

    let profile = RoomIrCalibrationProfile {
        schema_version,
        profile_id,
        display_name,
        sample_rate_hz,
        smoothing,
        target_profile,
        max_boost_db,
        max_cut_db,
        target_points,
        measurements,
        enabled,
    };
    validate_room_profile(&profile)?;
    Ok(profile)
}

pub fn write_room_profile_extra(
    extra_fields: &mut BTreeMap<String, String>,
    profile: &RoomIrCalibrationProfile,
) -> Result<(), RoomIrCalibrationError> {
    let encoded = encode_room_profile_json(profile)?;
    extra_fields.insert(ROOM_IR_CALIBRATION_EXTRA_KEY.to_string(), encoded);
    Ok(())
}

pub fn read_room_profile_extra(
    extra_fields: &BTreeMap<String, String>,
) -> Result<Option<RoomIrCalibrationProfile>, RoomIrCalibrationError> {
    match extra_fields.get(ROOM_IR_CALIBRATION_EXTRA_KEY) {
        Some(raw) => decode_room_profile_json(raw).map(Some),
        None => Ok(None),
    }
}
