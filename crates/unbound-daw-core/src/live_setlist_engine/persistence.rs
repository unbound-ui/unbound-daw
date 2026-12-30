use std::collections::BTreeMap;
use std::fmt::Write;

use super::error::LiveSetlistError;
use super::model::{LiveSetlistDocument, SetlistSectionCue, SetlistSongEntry, SongTransitionMode};
use super::scheduler::LiveSetlistEngine;

impl LiveSetlistEngine {
    pub fn to_extra_field_json(&self) -> Result<String, LiveSetlistError> {
        encode_document(self.document())
    }

    pub fn from_extra_field_json(raw: &str) -> Result<Self, LiveSetlistError> {
        let doc = decode_document(raw)?;
        Self::new(doc)
    }
}

pub fn encode_document(doc: &LiveSetlistDocument) -> Result<String, LiveSetlistError> {
    doc.validate()?;
    let mut out = String::new();
    let _ = write!(out, "{{\"schema_version\":{}", doc.schema_version);
    out.push_str(",\"setlist_id\":");
    push_json_string(&mut out, &doc.setlist_id);
    out.push_str(",\"display_name\":");
    push_json_string(&mut out, &doc.display_name);
    let _ = write!(out, ",\"show_locked\":{}", doc.show_locked);
    out.push_str(",\"active_index\":");
    push_opt_usize(&mut out, doc.active_index);
    out.push_str(",\"armed_index\":");
    push_opt_usize(&mut out, doc.armed_index);
    out.push_str(",\"songs\":[");
    for (idx, song) in doc.songs.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        push_song(&mut out, song);
    }
    out.push_str("],\"extra_metadata\":{");
    for (idx, (key, value)) in doc.extra_metadata.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        push_json_string(&mut out, key);
        out.push(':');
        push_json_string(&mut out, value);
    }
    out.push_str("}}");
    Ok(out)
}

fn push_opt_usize(out: &mut String, value: Option<usize>) {
    match value {
        Some(v) => {
            let _ = write!(out, "{v}");
        }
        None => out.push_str("null"),
    }
}

fn push_song(out: &mut String, song: &SetlistSongEntry) {
    out.push_str("{\"song_id\":");
    push_json_string(out, &song.song_id);
    out.push_str(",\"title\":");
    push_json_string(out, &song.title);
    let _ = write!(
        out,
        ",\"bpm_millies\":{},\"time_sig_num\":{},\"time_sig_den\":{}",
        song.bpm_millies, song.time_sig_num, song.time_sig_den
    );
    out.push_str(",\"key_signature\":");
    push_json_string(out, &song.key_signature);
    out.push_str(",\"transition_mode\":");
    push_json_string(out, song.transition_mode.as_str());
    let _ = write!(
        out,
        ",\"crossfade_ms\":{},\"preload_lead_ms\":{},\"target_latency_us\":{}",
        song.crossfade_ms, song.preload_lead_ms, song.target_latency_us
    );
    out.push_str(",\"cues\":[");
    for (idx, cue) in song.cues.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        push_cue(out, cue);
    }
    out.push_str("],\"notes\":");
    push_json_string(out, &song.notes);
    out.push('}');
}

fn push_cue(out: &mut String, cue: &SetlistSectionCue) {
    out.push_str("{\"cue_id\":");
    push_json_string(out, &cue.cue_id);
    out.push_str(",\"label\":");
    push_json_string(out, &cue.label);
    let _ = write!(
        out,
        ",\"start_tick\":{},\"end_tick\":{},\"loop_enabled\":{},\"jump_allowed\":{}}}",
        cue.start_tick, cue.end_tick, cue.loop_enabled, cue.jump_allowed
    );
}

fn push_json_string(out: &mut String, value: &str) {
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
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

#[derive(Clone, Debug)]
enum JsonValue {
    Null,
    Bool(bool),
    Number(u64),
    String(String),
    Array(Vec<JsonValue>),
    Object(BTreeMap<String, JsonValue>),
}

struct JsonParser<'a> {
    input: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(raw: &'a str) -> Self {
        Self {
            input: raw.as_bytes(),
            pos: 0,
        }
    }

    fn err(&self, message: impl Into<String>) -> LiveSetlistError {
        LiveSetlistError::JsonParse {
            offset: self.pos,
            message: message.into(),
        }
    }

    fn skip_ws(&mut self) {
        while let Some(byte) = self.input.get(self.pos) {
            if matches!(byte, b' ' | b'\n' | b'\r' | b'\t') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn peek(&self) -> Option<u8> {
        self.input.get(self.pos).copied()
    }

    fn expect_byte(&mut self, expected: u8) -> Result<(), LiveSetlistError> {
        match self.peek() {
            Some(byte) if byte == expected => {
                self.pos += 1;
                Ok(())
            }
            _ => Err(self.err(format!("期望字符 '{}'", expected as char))),
        }
    }

    fn parse_root(&mut self) -> Result<JsonValue, LiveSetlistError> {
        self.skip_ws();
        let value = self.parse_value()?;
        self.skip_ws();
        if self.pos != self.input.len() {
            return Err(self.err("数据末尾存在多余内容"));
        }
        Ok(value)
    }

    fn parse_value(&mut self) -> Result<JsonValue, LiveSetlistError> {
        self.skip_ws();
        match self.peek() {
            Some(b'"') => self.parse_string().map(JsonValue::String),
            Some(b'{') => self.parse_object().map(JsonValue::Object),
            Some(b'[') => self.parse_array().map(JsonValue::Array),
            Some(b't') => self.parse_literal(b"true", JsonValue::Bool(true)),
            Some(b'f') => self.parse_literal(b"false", JsonValue::Bool(false)),
            Some(b'n') => self.parse_literal(b"null", JsonValue::Null),
            Some(b'0'..=b'9') => self.parse_u64().map(JsonValue::Number),
            Some(byte) => Err(self.err(format!("意外字符 '{}'", byte as char))),
            None => Err(self.err("数据意外结束")),
        }
    }

    fn parse_literal(
        &mut self,
        literal: &[u8],
        out: JsonValue,
    ) -> Result<JsonValue, LiveSetlistError> {
        let end = self.pos.saturating_add(literal.len());
        if self.input.get(self.pos..end) == Some(literal) {
            self.pos = end;
            Ok(out)
        } else {
            Err(self.err("非法字面量"))
        }
    }

    fn parse_u64(&mut self) -> Result<u64, LiveSetlistError> {
        let start = self.pos;
        while let Some(byte) = self.peek() {
            if byte.is_ascii_digit() {
                self.pos += 1;
            } else {
                break;
            }
        }
        let slice = self
            .input
            .get(start..self.pos)
            .ok_or_else(|| self.err("数字范围越界"))?;
        let text = std::str::from_utf8(slice).map_err(|_| self.err("数字编码无效"))?;
        text.parse::<u64>()
            .map_err(|_| self.err("无符号整数解析失败或溢出"))
    }

    fn parse_string(&mut self) -> Result<String, LiveSetlistError> {
        self.expect_byte(b'"')?;
        let mut out = String::new();
        while let Some(byte) = self.peek() {
            if byte == b'"' {
                self.pos += 1;
                return Ok(out);
            }
            if byte == b'\\' {
                self.pos += 1;
                let esc = self.peek().ok_or_else(|| self.err("转义序列不完整"))?;
                self.pos += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'b' => out.push('\x08'),
                    b'f' => out.push('\x0c'),
                    b'u' => {
                        let code = self.parse_hex_u16()?;
                        let ch = self.parse_unicode_scalar(code)?;
                        out.push(ch);
                    }
                    _ => return Err(self.err("不支持的转义字符")),
                }
            } else if byte < 0x20 {
                return Err(self.err("字符串包含非法控制字符"));
            } else {
                let rest = std::str::from_utf8(&self.input[self.pos..])
                    .map_err(|_| self.err("UTF-8 字符串编码无效"))?;
                let ch = rest
                    .chars()
                    .next()
                    .ok_or_else(|| self.err("字符串意外结束"))?;
                out.push(ch);
                self.pos += ch.len_utf8();
            }
        }
        Err(self.err("字符串缺少结束引号"))
    }

    fn parse_hex_u16(&mut self) -> Result<u16, LiveSetlistError> {
        let end = self.pos.saturating_add(4);
        let slice = self
            .input
            .get(self.pos..end)
            .ok_or_else(|| self.err("Unicode 转义长度不足"))?;
        let text = std::str::from_utf8(slice).map_err(|_| self.err("Unicode 转义无效"))?;
        let value =
            u16::from_str_radix(text, 16).map_err(|_| self.err("Unicode 转义不是十六进制"))?;
        self.pos = end;
        Ok(value)
    }

    fn parse_unicode_scalar(&mut self, first: u16) -> Result<char, LiveSetlistError> {
        if (0xD800..=0xDBFF).contains(&first) {
            self.expect_byte(b'\\')?;
            self.expect_byte(b'u')?;
            let second = self.parse_hex_u16()?;
            if !(0xDC00..=0xDFFF).contains(&second) {
                return Err(self.err("Unicode 代理项配对无效"));
            }
            let combined = 0x10000 + (((first - 0xD800) as u32) << 10) + ((second - 0xDC00) as u32);
            char::from_u32(combined).ok_or_else(|| self.err("Unicode 码点无效"))
        } else {
            char::from_u32(first as u32).ok_or_else(|| self.err("Unicode 码点无效"))
        }
    }

    fn parse_array(&mut self) -> Result<Vec<JsonValue>, LiveSetlistError> {
        self.expect_byte(b'[')?;
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(items);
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
                    return Ok(items);
                }
                _ => return Err(self.err("数组期望 ',' 或 ']'")),
            }
        }
    }

    fn parse_object(&mut self) -> Result<BTreeMap<String, JsonValue>, LiveSetlistError> {
        self.expect_byte(b'{')?;
        let mut map = BTreeMap::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(map);
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.skip_ws();
            self.expect_byte(b':')?;
            let value = self.parse_value()?;
            map.insert(key, value);
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(map);
                }
                _ => return Err(self.err("对象期望 ',' 或 '}'")),
            }
        }
    }
}

pub fn decode_document(raw: &str) -> Result<LiveSetlistDocument, LiveSetlistError> {
    let mut parser = JsonParser::new(raw);
    let root = match parser.parse_root()? {
        JsonValue::Object(map) => map,
        _ => {
            return Err(LiveSetlistError::JsonFieldType {
                field: "root",
                expected: "对象",
            });
        }
    };

    let schema_version = take_u16(&root, "schema_version")?;
    let setlist_id = take_string(&root, "setlist_id")?;
    let display_name = take_string(&root, "display_name")?;
    let show_locked = take_bool(&root, "show_locked")?;
    let active_index = take_opt_usize(&root, "active_index")?;
    let armed_index = take_opt_usize(&root, "armed_index")?;

    let songs_raw = match root.get("songs") {
        Some(JsonValue::Array(items)) => items,
        Some(_) => {
            return Err(LiveSetlistError::JsonFieldType {
                field: "songs",
                expected: "数组",
            });
        }
        None => return Err(LiveSetlistError::JsonFieldMissing { field: "songs" }),
    };

    let mut songs = Vec::with_capacity(songs_raw.len());
    for item in songs_raw {
        let obj = match item {
            JsonValue::Object(map) => map,
            _ => {
                return Err(LiveSetlistError::JsonFieldType {
                    field: "songs[]",
                    expected: "对象",
                });
            }
        };
        songs.push(decode_song(obj)?);
    }

    let extra_metadata = match root.get("extra_metadata") {
        Some(JsonValue::Object(map)) => {
            let mut meta = BTreeMap::new();
            for (key, value) in map {
                match value {
                    JsonValue::String(text) => {
                        meta.insert(key.clone(), text.clone());
                    }
                    _ => {
                        return Err(LiveSetlistError::JsonFieldType {
                            field: "extra_metadata",
                            expected: "字符串键值对象",
                        });
                    }
                }
            }
            meta
        }
        Some(_) => {
            return Err(LiveSetlistError::JsonFieldType {
                field: "extra_metadata",
                expected: "对象",
            });
        }
        None => BTreeMap::new(),
    };

    Ok(LiveSetlistDocument {
        schema_version,
        setlist_id,
        display_name,
        show_locked,
        songs,
        active_index,
        armed_index,
        extra_metadata,
    })
}

fn decode_song(obj: &BTreeMap<String, JsonValue>) -> Result<SetlistSongEntry, LiveSetlistError> {
    let transition_raw = take_string(obj, "transition_mode")?;
    let transition_mode = SongTransitionMode::parse(&transition_raw).ok_or_else(|| {
        LiveSetlistError::JsonInvalidValue {
            field: "transition_mode",
            value: transition_raw,
        }
    })?;
    let cues_raw = match obj.get("cues") {
        Some(JsonValue::Array(items)) => items,
        Some(_) => {
            return Err(LiveSetlistError::JsonFieldType {
                field: "cues",
                expected: "数组",
            });
        }
        None => return Err(LiveSetlistError::JsonFieldMissing { field: "cues" }),
    };
    let mut cues = Vec::with_capacity(cues_raw.len());
    for item in cues_raw {
        let cue_obj = match item {
            JsonValue::Object(map) => map,
            _ => {
                return Err(LiveSetlistError::JsonFieldType {
                    field: "cues[]",
                    expected: "对象",
                });
            }
        };
        cues.push(SetlistSectionCue {
            cue_id: take_string(cue_obj, "cue_id")?,
            label: take_string(cue_obj, "label")?,
            start_tick: take_u64(cue_obj, "start_tick")?,
            end_tick: take_u64(cue_obj, "end_tick")?,
            loop_enabled: take_bool(cue_obj, "loop_enabled")?,
            jump_allowed: take_bool(cue_obj, "jump_allowed")?,
        });
    }
    Ok(SetlistSongEntry {
        song_id: take_string(obj, "song_id")?,
        title: take_string(obj, "title")?,
        bpm_millies: take_u32(obj, "bpm_millies")?,
        time_sig_num: take_u8(obj, "time_sig_num")?,
        time_sig_den: take_u8(obj, "time_sig_den")?,
        key_signature: take_string(obj, "key_signature")?,
        transition_mode,
        crossfade_ms: take_u32(obj, "crossfade_ms")?,
        preload_lead_ms: take_u32(obj, "preload_lead_ms")?,
        target_latency_us: take_u32(obj, "target_latency_us")?,
        cues,
        notes: take_string(obj, "notes")?,
    })
}

fn take_string(
    obj: &BTreeMap<String, JsonValue>,
    field: &'static str,
) -> Result<String, LiveSetlistError> {
    match obj.get(field) {
        Some(JsonValue::String(value)) => Ok(value.clone()),
        Some(_) => Err(LiveSetlistError::JsonFieldType {
            field,
            expected: "字符串",
        }),
        None => Err(LiveSetlistError::JsonFieldMissing { field }),
    }
}

fn take_bool(
    obj: &BTreeMap<String, JsonValue>,
    field: &'static str,
) -> Result<bool, LiveSetlistError> {
    match obj.get(field) {
        Some(JsonValue::Bool(value)) => Ok(*value),
        Some(_) => Err(LiveSetlistError::JsonFieldType {
            field,
            expected: "布尔值",
        }),
        None => Err(LiveSetlistError::JsonFieldMissing { field }),
    }
}

fn take_u64(
    obj: &BTreeMap<String, JsonValue>,
    field: &'static str,
) -> Result<u64, LiveSetlistError> {
    match obj.get(field) {
        Some(JsonValue::Number(value)) => Ok(*value),
        Some(_) => Err(LiveSetlistError::JsonFieldType {
            field,
            expected: "非负整数",
        }),
        None => Err(LiveSetlistError::JsonFieldMissing { field }),
    }
}

fn take_u32(
    obj: &BTreeMap<String, JsonValue>,
    field: &'static str,
) -> Result<u32, LiveSetlistError> {
    let value = take_u64(obj, field)?;
    u32::try_from(value).map_err(|_| LiveSetlistError::JsonInvalidValue {
        field,
        value: value.to_string(),
    })
}

fn take_u16(
    obj: &BTreeMap<String, JsonValue>,
    field: &'static str,
) -> Result<u16, LiveSetlistError> {
    let value = take_u64(obj, field)?;
    u16::try_from(value).map_err(|_| LiveSetlistError::JsonInvalidValue {
        field,
        value: value.to_string(),
    })
}

fn take_u8(obj: &BTreeMap<String, JsonValue>, field: &'static str) -> Result<u8, LiveSetlistError> {
    let value = take_u64(obj, field)?;
    u8::try_from(value).map_err(|_| LiveSetlistError::JsonInvalidValue {
        field,
        value: value.to_string(),
    })
}

fn take_opt_usize(
    obj: &BTreeMap<String, JsonValue>,
    field: &'static str,
) -> Result<Option<usize>, LiveSetlistError> {
    match obj.get(field) {
        Some(JsonValue::Null) | None => Ok(None),
        Some(JsonValue::Number(value)) => {
            usize::try_from(*value)
                .map(Some)
                .map_err(|_| LiveSetlistError::JsonInvalidValue {
                    field,
                    value: value.to_string(),
                })
        }
        Some(_) => Err(LiveSetlistError::JsonFieldType {
            field,
            expected: "非负整数或 null",
        }),
    }
}
