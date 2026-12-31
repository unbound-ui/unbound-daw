use std::collections::BTreeMap;
use std::fmt::Write;

use super::planner::{normalize_zero, validate_binaural_plan};
use super::types::{
    AnthropometricProfile, BinauralDistanceMode, BinauralHrtfPlan, BinauralPlannerError,
    SpeakerCalibrationEntry,
};

fn escape_json_string(value: &str, out: &mut String) {
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn push_f32(value: f32, out: &mut String) -> Result<(), BinauralPlannerError> {
    if !value.is_finite() {
        return Err(BinauralPlannerError::CodecError(
            "无法序列化非有限浮点数".to_string(),
        ));
    }
    let normalized = normalize_zero(value);
    let _ = write!(out, "{normalized}");
    Ok(())
}

pub fn encode_binaural_plan_json(plan: &BinauralHrtfPlan) -> Result<String, BinauralPlannerError> {
    validate_binaural_plan(plan)?;

    let mut out = String::with_capacity(256);
    out.push('{');

    out.push_str("\"schema_version\":");
    let _ = write!(out, "{}", plan.schema_version);

    out.push_str(",\"sample_rate_hz\":");
    let _ = write!(out, "{}", plan.sample_rate_hz);

    out.push_str(",\"head_tracking_enabled\":");
    out.push_str(if plan.head_tracking_enabled {
        "true"
    } else {
        "false"
    });

    out.push_str(",\"profile\":{");
    out.push_str("\"head_radius_cm\":");
    push_f32(plan.profile.head_radius_cm, &mut out)?;
    out.push_str(",\"ear_tilt_deg\":");
    push_f32(plan.profile.ear_tilt_deg, &mut out)?;
    out.push_str(",\"crossfeed_trim_db\":");
    push_f32(plan.profile.crossfeed_trim_db, &mut out)?;
    out.push('}');

    out.push_str(",\"object_distance_modes\":{");
    for (idx, (object_id, mode)) in plan.object_distance_modes.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        escape_json_string(object_id, &mut out);
        out.push(':');
        escape_json_string(mode.as_str(), &mut out);
    }
    out.push('}');

    out.push_str(",\"speaker_calibrations\":{");
    for (idx, (channel_id, entry)) in plan.speaker_calibrations.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        escape_json_string(channel_id, &mut out);
        out.push_str(":{\"channel_id\":");
        escape_json_string(&entry.channel_id, &mut out);
        out.push_str(",\"trim_gain_db\":");
        push_f32(entry.trim_gain_db, &mut out)?;
        out.push_str(",\"delay_ms\":");
        push_f32(entry.delay_ms, &mut out)?;
        out.push_str(",\"invert_polarity\":");
        out.push_str(if entry.invert_polarity {
            "true"
        } else {
            "false"
        });
        out.push_str(",\"muted\":");
        out.push_str(if entry.muted { "true" } else { "false" });
        out.push('}');
    }
    out.push('}');

    out.push_str(",\"target_loudness_lkfs\":");
    push_f32(plan.target_loudness_lkfs, &mut out)?;

    out.push_str(",\"true_peak_ceiling_dbtp\":");
    push_f32(plan.true_peak_ceiling_dbtp, &mut out)?;

    out.push('}');
    Ok(out)
}

#[derive(Debug, Clone, PartialEq)]
enum JsonValue {
    Null,
    Bool(bool),
    Number(String),
    Str(String),
    Array(Vec<JsonValue>),
    Object(BTreeMap<String, JsonValue>),
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(raw: &'a str) -> Self {
        Self {
            bytes: raw.as_bytes(),
            pos: 0,
        }
    }

    fn skip_ws(&mut self) {
        while let Some(&b) = self.bytes.get(self.pos) {
            if matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn next_byte(&mut self) -> Option<u8> {
        let b = self.bytes.get(self.pos).copied()?;
        self.pos += 1;
        Some(b)
    }

    fn require_byte(&mut self, target: u8) -> Result<(), BinauralPlannerError> {
        match self.next_byte() {
            Some(b) if b == target => Ok(()),
            _ => Err(BinauralPlannerError::CodecError(format!(
                "位置 {} 处缺少期望字符 '{}'",
                self.pos, target as char
            ))),
        }
    }

    fn parse_root(&mut self) -> Result<JsonValue, BinauralPlannerError> {
        self.skip_ws();
        let value = self.parse_value()?;
        self.skip_ws();
        if self.pos != self.bytes.len() {
            return Err(BinauralPlannerError::CodecError(format!(
                "位置 {} 处存在多余尾部内容",
                self.pos
            )));
        }
        Ok(value)
    }

    fn parse_value(&mut self) -> Result<JsonValue, BinauralPlannerError> {
        self.skip_ws();
        match self.peek() {
            Some(b'{') => self.parse_object(),
            Some(b'[') => self.parse_array(),
            Some(b'"') => self.parse_string().map(JsonValue::Str),
            Some(b't') => {
                self.consume_literal(b"true")?;
                Ok(JsonValue::Bool(true))
            }
            Some(b'f') => {
                self.consume_literal(b"false")?;
                Ok(JsonValue::Bool(false))
            }
            Some(b'n') => {
                self.consume_literal(b"null")?;
                Ok(JsonValue::Null)
            }
            Some(b'-') | Some(b'0'..=b'9') => self.parse_number().map(JsonValue::Number),
            _ => Err(BinauralPlannerError::CodecError(format!(
                "位置 {} 处无法解析 JSON 值",
                self.pos
            ))),
        }
    }

    fn consume_literal(&mut self, literal: &[u8]) -> Result<(), BinauralPlannerError> {
        let end = self.pos + literal.len();
        if self.bytes.get(self.pos..end) == Some(literal) {
            self.pos = end;
            Ok(())
        } else {
            Err(BinauralPlannerError::CodecError(format!(
                "位置 {} 处字面量非法",
                self.pos
            )))
        }
    }

    fn parse_hex4(&mut self) -> Result<u16, BinauralPlannerError> {
        let mut value = 0_u16;
        for _ in 0..4 {
            let b = self.next_byte().ok_or_else(|| {
                BinauralPlannerError::CodecError("Unicode 转义不完整".to_string())
            })?;
            let digit = match b {
                b'0'..=b'9' => (b - b'0') as u16,
                b'a'..=b'f' => (b - b'a' + 10) as u16,
                b'A'..=b'F' => (b - b'A' + 10) as u16,
                _ => {
                    return Err(BinauralPlannerError::CodecError(
                        "Unicode 转义包含非法十六进制字符".to_string(),
                    ));
                }
            };
            value = (value << 4) | digit;
        }
        Ok(value)
    }

    fn parse_string(&mut self) -> Result<String, BinauralPlannerError> {
        self.require_byte(b'"')?;
        let mut out = String::new();
        while let Some(b) = self.next_byte() {
            match b {
                b'"' => return Ok(out),
                b'\\' => match self.next_byte() {
                    Some(b'"') => out.push('"'),
                    Some(b'\\') => out.push('\\'),
                    Some(b'/') => out.push('/'),
                    Some(b'b') => out.push('\u{08}'),
                    Some(b'f') => out.push('\u{0c}'),
                    Some(b'n') => out.push('\n'),
                    Some(b'r') => out.push('\r'),
                    Some(b't') => out.push('\t'),
                    Some(b'u') => {
                        let code = self.parse_hex4()?;
                        let ch = if (0xD800..=0xDBFF).contains(&code) {
                            if self.next_byte() != Some(b'\\') || self.next_byte() != Some(b'u') {
                                return Err(BinauralPlannerError::CodecError(
                                    "Unicode 高代理项缺少低代理项".to_string(),
                                ));
                            }
                            let low = self.parse_hex4()?;
                            if !(0xDC00..=0xDFFF).contains(&low) {
                                return Err(BinauralPlannerError::CodecError(
                                    "Unicode 低代理项范围非法".to_string(),
                                ));
                            }
                            let combined = 0x10000
                                + (((code - 0xD800) as u32) << 10)
                                + ((low - 0xDC00) as u32);
                            char::from_u32(combined).ok_or_else(|| {
                                BinauralPlannerError::CodecError("Unicode 码点无效".to_string())
                            })?
                        } else {
                            char::from_u32(code as u32).ok_or_else(|| {
                                BinauralPlannerError::CodecError("Unicode 码点无效".to_string())
                            })?
                        };
                        out.push(ch);
                    }
                    _ => {
                        return Err(BinauralPlannerError::CodecError(
                            "字符串包含非法转义序列".to_string(),
                        ));
                    }
                },
                0x00..=0x1F => {
                    return Err(BinauralPlannerError::CodecError(
                        "字符串包含未转义的控制字符".to_string(),
                    ));
                }
                _ => {
                    self.pos -= 1;
                    let rest = std::str::from_utf8(&self.bytes[self.pos..]).map_err(|_| {
                        BinauralPlannerError::CodecError("字符串包含无效 UTF-8 字节".to_string())
                    })?;
                    let ch = rest.chars().next().ok_or_else(|| {
                        BinauralPlannerError::CodecError("字符串意外结束".to_string())
                    })?;
                    out.push(ch);
                    self.pos += ch.len_utf8();
                }
            }
        }
        Err(BinauralPlannerError::CodecError(
            "字符串缺少结束引号".to_string(),
        ))
    }

    fn parse_number(&mut self) -> Result<String, BinauralPlannerError> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        match self.peek() {
            Some(b'0') => self.pos += 1,
            Some(b'1'..=b'9') => {
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.pos += 1;
                }
            }
            _ => {
                return Err(BinauralPlannerError::CodecError(format!(
                    "位置 {} 处数字格式非法",
                    self.pos
                )));
            }
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(BinauralPlannerError::CodecError(format!(
                    "位置 {} 处小数部分缺少数字",
                    self.pos
                )));
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e') | Some(b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+') | Some(b'-')) {
                self.pos += 1;
            }
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(BinauralPlannerError::CodecError(format!(
                    "位置 {} 处指数部分缺少数字",
                    self.pos
                )));
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        let slice = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| BinauralPlannerError::CodecError("数字文本 UTF-8 无效".to_string()))?;
        Ok(slice.to_string())
    }

    fn parse_array(&mut self) -> Result<JsonValue, BinauralPlannerError> {
        self.require_byte(b'[')?;
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(JsonValue::Array(items));
        }
        loop {
            items.push(self.parse_value()?);
            self.skip_ws();
            match self.next_byte() {
                Some(b',') => continue,
                Some(b']') => break,
                _ => {
                    return Err(BinauralPlannerError::CodecError(
                        "数组缺少逗号或闭合括号".to_string(),
                    ));
                }
            }
        }
        Ok(JsonValue::Array(items))
    }

    fn parse_object(&mut self) -> Result<JsonValue, BinauralPlannerError> {
        self.require_byte(b'{')?;
        let mut map = BTreeMap::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsonValue::Object(map));
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.skip_ws();
            self.require_byte(b':')?;
            let value = self.parse_value()?;
            map.insert(key, value);
            self.skip_ws();
            match self.next_byte() {
                Some(b',') => continue,
                Some(b'}') => break,
                _ => {
                    return Err(BinauralPlannerError::CodecError(
                        "对象缺少逗号或闭合花括号".to_string(),
                    ));
                }
            }
        }
        Ok(JsonValue::Object(map))
    }
}

fn require_field<'a>(
    map: &'a BTreeMap<String, JsonValue>,
    key: &str,
) -> Result<&'a JsonValue, BinauralPlannerError> {
    map.get(key)
        .ok_or_else(|| BinauralPlannerError::CodecError(format!("缺少必需字段: {key}")))
}

fn as_object<'a>(
    value: &'a JsonValue,
    name: &str,
) -> Result<&'a BTreeMap<String, JsonValue>, BinauralPlannerError> {
    match value {
        JsonValue::Object(map) => Ok(map),
        _ => Err(BinauralPlannerError::CodecError(format!(
            "字段 {name} 必须是 JSON 对象"
        ))),
    }
}

fn as_str<'a>(value: &'a JsonValue, name: &str) -> Result<&'a str, BinauralPlannerError> {
    match value {
        JsonValue::Str(s) => Ok(s.as_str()),
        _ => Err(BinauralPlannerError::CodecError(format!(
            "字段 {name} 必须是字符串"
        ))),
    }
}

fn as_bool(value: &JsonValue, name: &str) -> Result<bool, BinauralPlannerError> {
    match value {
        JsonValue::Bool(b) => Ok(*b),
        _ => Err(BinauralPlannerError::CodecError(format!(
            "字段 {name} 必须是布尔值"
        ))),
    }
}

fn as_u16(value: &JsonValue, name: &str) -> Result<u16, BinauralPlannerError> {
    match value {
        JsonValue::Number(raw) => raw.parse::<u16>().map_err(|_| {
            BinauralPlannerError::CodecError(format!("字段 {name} 不是有效的 u16 整数: {raw}"))
        }),
        _ => Err(BinauralPlannerError::CodecError(format!(
            "字段 {name} 必须是整数"
        ))),
    }
}

fn as_u32(value: &JsonValue, name: &str) -> Result<u32, BinauralPlannerError> {
    match value {
        JsonValue::Number(raw) => raw.parse::<u32>().map_err(|_| {
            BinauralPlannerError::CodecError(format!("字段 {name} 不是有效的 u32 整数: {raw}"))
        }),
        _ => Err(BinauralPlannerError::CodecError(format!(
            "字段 {name} 必须是整数"
        ))),
    }
}

fn as_f32(value: &JsonValue, name: &str) -> Result<f32, BinauralPlannerError> {
    match value {
        JsonValue::Number(raw) => {
            let parsed = raw.parse::<f32>().map_err(|_| {
                BinauralPlannerError::CodecError(format!("字段 {name} 不是有效的浮点数: {raw}"))
            })?;
            if !parsed.is_finite() {
                return Err(BinauralPlannerError::NonFiniteParameter(name.to_string()));
            }
            Ok(normalize_zero(parsed))
        }
        _ => Err(BinauralPlannerError::CodecError(format!(
            "字段 {name} 必须是数值"
        ))),
    }
}

pub fn decode_binaural_plan_json(raw: &str) -> Result<BinauralHrtfPlan, BinauralPlannerError> {
    let mut parser = JsonParser::new(raw);
    let root_value = parser.parse_root()?;
    let root = as_object(&root_value, "root")?;

    let schema_version = as_u16(require_field(root, "schema_version")?, "schema_version")?;
    let sample_rate_hz = as_u32(require_field(root, "sample_rate_hz")?, "sample_rate_hz")?;
    let head_tracking_enabled = as_bool(
        require_field(root, "head_tracking_enabled")?,
        "head_tracking_enabled",
    )?;

    let profile_obj = as_object(require_field(root, "profile")?, "profile")?;
    let profile = AnthropometricProfile {
        head_radius_cm: as_f32(
            require_field(profile_obj, "head_radius_cm")?,
            "profile.head_radius_cm",
        )?,
        ear_tilt_deg: as_f32(
            require_field(profile_obj, "ear_tilt_deg")?,
            "profile.ear_tilt_deg",
        )?,
        crossfeed_trim_db: as_f32(
            require_field(profile_obj, "crossfeed_trim_db")?,
            "profile.crossfeed_trim_db",
        )?,
    };

    let distance_obj = as_object(
        require_field(root, "object_distance_modes")?,
        "object_distance_modes",
    )?;
    let mut object_distance_modes = BTreeMap::new();
    for (object_id, mode_value) in distance_obj {
        let mode_str = as_str(mode_value, object_id)?;
        object_distance_modes.insert(
            object_id.clone(),
            BinauralDistanceMode::from_str_value(mode_str)?,
        );
    }

    let cal_obj = as_object(
        require_field(root, "speaker_calibrations")?,
        "speaker_calibrations",
    )?;
    let mut speaker_calibrations = BTreeMap::new();
    for (channel_id, entry_value) in cal_obj {
        let entry_map = as_object(entry_value, channel_id)?;
        let entry = SpeakerCalibrationEntry {
            channel_id: as_str(require_field(entry_map, "channel_id")?, "channel_id")?.to_string(),
            trim_gain_db: as_f32(require_field(entry_map, "trim_gain_db")?, "trim_gain_db")?,
            delay_ms: as_f32(require_field(entry_map, "delay_ms")?, "delay_ms")?,
            invert_polarity: as_bool(
                require_field(entry_map, "invert_polarity")?,
                "invert_polarity",
            )?,
            muted: as_bool(require_field(entry_map, "muted")?, "muted")?,
        };
        speaker_calibrations.insert(channel_id.clone(), entry);
    }

    let target_loudness_lkfs = as_f32(
        require_field(root, "target_loudness_lkfs")?,
        "target_loudness_lkfs",
    )?;
    let true_peak_ceiling_dbtp = as_f32(
        require_field(root, "true_peak_ceiling_dbtp")?,
        "true_peak_ceiling_dbtp",
    )?;

    let plan = BinauralHrtfPlan {
        schema_version,
        sample_rate_hz,
        head_tracking_enabled,
        profile,
        object_distance_modes,
        speaker_calibrations,
        target_loudness_lkfs,
        true_peak_ceiling_dbtp,
    };
    validate_binaural_plan(&plan)?;
    Ok(plan)
}
