use std::collections::BTreeMap;

use crate::error::CloudStemSessionError;
use crate::types::{
    CloudStemSession, CollabRole, SessionAuditEvent, StemChunkDescriptor, StemCipherSuite,
    StemKeyEnvelope, StemRenderState,
};
use crate::validator::validate_session;

fn push_json_str(out: &mut String, value: &str) {
    out.push('"');
    for ch in value.chars() {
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

pub fn encode_session_json(session: &CloudStemSession) -> Result<String, CloudStemSessionError> {
    validate_session(session)?;
    let mut out = String::with_capacity(512);
    out.push('{');
    out.push_str("\"schema_version\":");
    out.push_str(&session.schema_version.to_string());
    out.push_str(",\"session_id\":");
    push_json_str(&mut out, &session.session_id);
    out.push_str(",\"project_id\":");
    push_json_str(&mut out, &session.project_id);
    out.push_str(",\"stem_name\":");
    push_json_str(&mut out, &session.stem_name);
    out.push_str(",\"cipher_suite\":");
    push_json_str(&mut out, session.cipher_suite.as_str());
    out.push_str(",\"state\":");
    push_json_str(&mut out, session.state.as_str());
    out.push_str(",\"sample_rate_hz\":");
    out.push_str(&session.sample_rate_hz.to_string());
    out.push_str(",\"channel_count\":");
    out.push_str(&session.channel_count.to_string());
    out.push_str(",\"total_frames\":");
    out.push_str(&session.total_frames.to_string());
    out.push_str(",\"session_revision\":");
    out.push_str(&session.session_revision.to_string());
    out.push_str(",\"created_at_unix_sec\":");
    out.push_str(&session.created_at_unix_sec.to_string());
    out.push_str(",\"updated_at_unix_sec\":");
    out.push_str(&session.updated_at_unix_sec.to_string());

    out.push_str(",\"recipients\":[");
    for (idx, env) in session.recipients.values().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        out.push_str("{\"recipient_id\":");
        push_json_str(&mut out, &env.recipient_id);
        out.push_str(",\"key_id\":");
        push_json_str(&mut out, &env.key_id);
        out.push_str(",\"role\":");
        push_json_str(&mut out, env.role.as_str());
        out.push_str(",\"wrapped_key_hex\":");
        push_json_str(&mut out, &env.wrapped_key_hex);
        out.push_str(",\"expires_at_unix_sec\":");
        out.push_str(&env.expires_at_unix_sec.to_string());
        out.push_str(",\"allow_download_raw\":");
        out.push_str(if env.allow_download_raw {
            "true"
        } else {
            "false"
        });
        out.push_str(",\"allow_export_review_bundle\":");
        out.push_str(if env.allow_export_review_bundle {
            "true"
        } else {
            "false"
        });
        out.push('}');
    }
    out.push(']');

    out.push_str(",\"chunks\":[");
    for (idx, chunk) in session.chunks.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        out.push_str("{\"chunk_index\":");
        out.push_str(&chunk.chunk_index.to_string());
        out.push_str(",\"byte_offset\":");
        out.push_str(&chunk.byte_offset.to_string());
        out.push_str(",\"byte_len\":");
        out.push_str(&chunk.byte_len.to_string());
        out.push_str(",\"frame_start\":");
        out.push_str(&chunk.frame_start.to_string());
        out.push_str(",\"frame_len\":");
        out.push_str(&chunk.frame_len.to_string());
        out.push_str(",\"expected_crc32c\":");
        out.push_str(&chunk.expected_crc32c.to_string());
        out.push_str(",\"expected_digest_hex\":");
        push_json_str(&mut out, &chunk.expected_digest_hex);
        out.push_str(",\"nonce_hex\":");
        push_json_str(&mut out, &chunk.nonce_hex);
        out.push('}');
    }
    out.push(']');

    out.push_str(",\"audit_log\":[");
    for (idx, ev) in session.audit_log.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        out.push_str("{\"sequence\":");
        out.push_str(&ev.sequence.to_string());
        out.push_str(",\"timestamp_unix_sec\":");
        out.push_str(&ev.timestamp_unix_sec.to_string());
        out.push_str(",\"actor_id\":");
        push_json_str(&mut out, &ev.actor_id);
        out.push_str(",\"summary_zh\":");
        push_json_str(&mut out, &ev.summary_zh);
        out.push('}');
    }
    out.push_str("]}");
    Ok(out)
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum JsonValue {
    Bool(bool),
    Number(u64),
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

    fn err(msg: impl Into<String>) -> CloudStemSessionError {
        CloudStemSessionError::CodecError(msg.into())
    }

    fn skip_ws(&mut self) {
        while let Some(&b) = self.bytes.get(self.pos) {
            if matches!(b, b' ' | b'\n' | b'\r' | b'\t') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn next_byte(&mut self) -> Result<u8, CloudStemSessionError> {
        let b = self
            .bytes
            .get(self.pos)
            .copied()
            .ok_or_else(|| Self::err("JSON 输入意外结束"))?;
        self.pos += 1;
        Ok(b)
    }

    fn consume_byte(&mut self, expected: u8) -> Result<(), CloudStemSessionError> {
        let actual = self.next_byte()?;
        if actual != expected {
            return Err(Self::err(format!(
                "位置 {} 期望字符 '{}'",
                self.pos, expected as char
            )));
        }
        Ok(())
    }

    fn parse_hex4(&mut self) -> Result<u16, CloudStemSessionError> {
        let mut value: u16 = 0;
        for _ in 0..4 {
            let b = self.next_byte()?;
            let digit = match b {
                b'0'..=b'9' => u16::from(b - b'0'),
                b'a'..=b'f' => u16::from(b - b'a' + 10),
                b'A'..=b'F' => u16::from(b - b'A' + 10),
                _ => return Err(Self::err("非法的 Unicode 转义序列")),
            };
            value = (value << 4) | digit;
        }
        Ok(value)
    }

    fn parse_string(&mut self) -> Result<String, CloudStemSessionError> {
        self.consume_byte(b'"')?;
        let mut raw_bytes: Vec<u8> = Vec::new();
        let mut out = String::new();
        loop {
            let b = self.next_byte()?;
            if b == b'"' {
                if !raw_bytes.is_empty() {
                    let s = std::str::from_utf8(&raw_bytes)
                        .map_err(|_| Self::err("字符串包含非法 UTF-8 字节"))?;
                    out.push_str(s);
                    raw_bytes.clear();
                }
                return Ok(out);
            }
            if b == b'\\' {
                if !raw_bytes.is_empty() {
                    let s = std::str::from_utf8(&raw_bytes)
                        .map_err(|_| Self::err("字符串包含非法 UTF-8 字节"))?;
                    out.push_str(s);
                    raw_bytes.clear();
                }
                match self.next_byte()? {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let code = self.parse_hex4()?;
                        let ch = char::from_u32(u32::from(code))
                            .ok_or_else(|| Self::err("非法的 Unicode 码点"))?;
                        out.push(ch);
                    }
                    _ => return Err(Self::err("不支持的 JSON 转义字符")),
                }
            } else if b < 0x20 {
                return Err(Self::err("字符串包含未转义的控制字符"));
            } else {
                raw_bytes.push(b);
            }
        }
    }

    fn parse_u64(&mut self) -> Result<u64, CloudStemSessionError> {
        let start = self.pos;
        while let Some(b) = self.peek() {
            if b.is_ascii_digit() {
                self.pos += 1;
            } else {
                break;
            }
        }
        if self.pos == start {
            return Err(Self::err("期望非负整数"));
        }
        let slice = &self.bytes[start..self.pos];
        let text = std::str::from_utf8(slice).map_err(|_| Self::err("数字编码非法"))?;
        text.parse::<u64>()
            .map_err(|_| Self::err(format!("整数解析失败：{text}")))
    }

    fn parse_bool(&mut self) -> Result<bool, CloudStemSessionError> {
        if self.bytes[self.pos..].starts_with(b"true") {
            self.pos += 4;
            Ok(true)
        } else if self.bytes[self.pos..].starts_with(b"false") {
            self.pos += 5;
            Ok(false)
        } else {
            Err(Self::err("期望布尔值 true 或 false"))
        }
    }

    fn parse_array(&mut self) -> Result<Vec<JsonValue>, CloudStemSessionError> {
        self.consume_byte(b'[')?;
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(items);
        }
        loop {
            self.skip_ws();
            items.push(self.parse_value()?);
            self.skip_ws();
            match self.next_byte()? {
                b',' => continue,
                b']' => return Ok(items),
                _ => return Err(Self::err("数组元素后期望 ',' 或 ']'")),
            }
        }
    }

    fn parse_object(&mut self) -> Result<BTreeMap<String, JsonValue>, CloudStemSessionError> {
        self.consume_byte(b'{')?;
        let mut map = BTreeMap::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(map);
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            if map.contains_key(&key) {
                return Err(Self::err(format!("JSON 对象存在重复键：{key}")));
            }
            self.skip_ws();
            self.consume_byte(b':')?;
            self.skip_ws();
            let value = self.parse_value()?;
            map.insert(key, value);
            self.skip_ws();
            match self.next_byte()? {
                b',' => continue,
                b'}' => return Ok(map),
                _ => return Err(Self::err("对象成员后期望 ',' 或 '}'")),
            }
        }
    }

    fn parse_value(&mut self) -> Result<JsonValue, CloudStemSessionError> {
        self.skip_ws();
        match self.peek() {
            Some(b'"') => Ok(JsonValue::String(self.parse_string()?)),
            Some(b'{') => Ok(JsonValue::Object(self.parse_object()?)),
            Some(b'[') => Ok(JsonValue::Array(self.parse_array()?)),
            Some(b't' | b'f') => Ok(JsonValue::Bool(self.parse_bool()?)),
            Some(b'0'..=b'9') => Ok(JsonValue::Number(self.parse_u64()?)),
            _ => Err(Self::err("遇到不支持或非法的 JSON 值")),
        }
    }
}

fn req_str<'a>(
    map: &'a BTreeMap<String, JsonValue>,
    key: &str,
) -> Result<&'a str, CloudStemSessionError> {
    match map.get(key) {
        Some(JsonValue::String(s)) => Ok(s.as_str()),
        _ => Err(CloudStemSessionError::CodecError(format!(
            "缺少或无效的字符串字段：{key}"
        ))),
    }
}

fn req_u64(map: &BTreeMap<String, JsonValue>, key: &str) -> Result<u64, CloudStemSessionError> {
    match map.get(key) {
        Some(JsonValue::Number(n)) => Ok(*n),
        _ => Err(CloudStemSessionError::CodecError(format!(
            "缺少或无效的整数字段：{key}"
        ))),
    }
}

fn req_u32(map: &BTreeMap<String, JsonValue>, key: &str) -> Result<u32, CloudStemSessionError> {
    let val = req_u64(map, key)?;
    u32::try_from(val)
        .map_err(|_| CloudStemSessionError::CodecError(format!("字段 {key} 超出 u32 范围")))
}

fn req_u16(map: &BTreeMap<String, JsonValue>, key: &str) -> Result<u16, CloudStemSessionError> {
    let val = req_u64(map, key)?;
    u16::try_from(val)
        .map_err(|_| CloudStemSessionError::CodecError(format!("字段 {key} 超出 u16 范围")))
}

fn req_bool(map: &BTreeMap<String, JsonValue>, key: &str) -> Result<bool, CloudStemSessionError> {
    match map.get(key) {
        Some(JsonValue::Bool(b)) => Ok(*b),
        _ => Err(CloudStemSessionError::CodecError(format!(
            "缺少或无效的布尔字段：{key}"
        ))),
    }
}

fn req_array<'a>(
    map: &'a BTreeMap<String, JsonValue>,
    key: &str,
) -> Result<&'a [JsonValue], CloudStemSessionError> {
    match map.get(key) {
        Some(JsonValue::Array(items)) => Ok(items.as_slice()),
        _ => Err(CloudStemSessionError::CodecError(format!(
            "缺少或无效的数组字段：{key}"
        ))),
    }
}

pub fn decode_session_json(input: &str) -> Result<CloudStemSession, CloudStemSessionError> {
    let mut parser = JsonParser::new(input);
    let root = match parser.parse_value()? {
        JsonValue::Object(map) => map,
        _ => {
            return Err(CloudStemSessionError::CodecError(
                "根节点必须为 JSON 对象".to_owned(),
            ));
        }
    };
    parser.skip_ws();
    if parser.pos != parser.bytes.len() {
        return Err(CloudStemSessionError::CodecError(
            "JSON 末尾存在多余非法内容".to_owned(),
        ));
    }

    let cipher_raw = req_str(&root, "cipher_suite")?;
    let cipher_suite = StemCipherSuite::from_str_id(cipher_raw).ok_or_else(|| {
        CloudStemSessionError::CodecError(format!("未知的加密套件：{cipher_raw}"))
    })?;

    let state_raw = req_str(&root, "state")?;
    let state = StemRenderState::from_str_id(state_raw)
        .ok_or_else(|| CloudStemSessionError::CodecError(format!("未知的渲染状态：{state_raw}")))?;

    let mut recipients = BTreeMap::new();
    for item in req_array(&root, "recipients")? {
        let obj = match item {
            JsonValue::Object(map) => map,
            _ => {
                return Err(CloudStemSessionError::CodecError(
                    "协作者条目必须为对象".to_owned(),
                ));
            }
        };
        let recipient_id = req_str(obj, "recipient_id")?.to_owned();
        let role_raw = req_str(obj, "role")?;
        let role = CollabRole::from_str_id(role_raw).ok_or_else(|| {
            CloudStemSessionError::CodecError(format!("未知的协作者角色：{role_raw}"))
        })?;
        let env = StemKeyEnvelope {
            recipient_id: recipient_id.clone(),
            key_id: req_str(obj, "key_id")?.to_owned(),
            role,
            wrapped_key_hex: req_str(obj, "wrapped_key_hex")?.to_owned(),
            expires_at_unix_sec: req_u64(obj, "expires_at_unix_sec")?,
            allow_download_raw: req_bool(obj, "allow_download_raw")?,
            allow_export_review_bundle: req_bool(obj, "allow_export_review_bundle")?,
        };
        if recipients.insert(recipient_id.clone(), env).is_some() {
            return Err(CloudStemSessionError::RecipientAlreadyExists(recipient_id));
        }
    }

    let mut chunks = Vec::new();
    for item in req_array(&root, "chunks")? {
        let obj = match item {
            JsonValue::Object(map) => map,
            _ => {
                return Err(CloudStemSessionError::CodecError(
                    "分片描述符必须为对象".to_owned(),
                ));
            }
        };
        chunks.push(StemChunkDescriptor {
            chunk_index: req_u32(obj, "chunk_index")?,
            byte_offset: req_u64(obj, "byte_offset")?,
            byte_len: req_u64(obj, "byte_len")?,
            frame_start: req_u64(obj, "frame_start")?,
            frame_len: req_u64(obj, "frame_len")?,
            expected_crc32c: req_u32(obj, "expected_crc32c")?,
            expected_digest_hex: req_str(obj, "expected_digest_hex")?.to_owned(),
            nonce_hex: req_str(obj, "nonce_hex")?.to_owned(),
        });
    }

    let mut audit_log = Vec::new();
    for item in req_array(&root, "audit_log")? {
        let obj = match item {
            JsonValue::Object(map) => map,
            _ => {
                return Err(CloudStemSessionError::CodecError(
                    "审计日志条目必须为对象".to_owned(),
                ));
            }
        };
        audit_log.push(SessionAuditEvent {
            sequence: req_u64(obj, "sequence")?,
            timestamp_unix_sec: req_u64(obj, "timestamp_unix_sec")?,
            actor_id: req_str(obj, "actor_id")?.to_owned(),
            summary_zh: req_str(obj, "summary_zh")?.to_owned(),
        });
    }

    let session = CloudStemSession {
        schema_version: req_u32(&root, "schema_version")?,
        session_id: req_str(&root, "session_id")?.to_owned(),
        project_id: req_str(&root, "project_id")?.to_owned(),
        stem_name: req_str(&root, "stem_name")?.to_owned(),
        cipher_suite,
        state,
        sample_rate_hz: req_u32(&root, "sample_rate_hz")?,
        channel_count: req_u16(&root, "channel_count")?,
        total_frames: req_u64(&root, "total_frames")?,
        session_revision: req_u64(&root, "session_revision")?,
        created_at_unix_sec: req_u64(&root, "created_at_unix_sec")?,
        updated_at_unix_sec: req_u64(&root, "updated_at_unix_sec")?,
        recipients,
        chunks,
        audit_log,
    };

    validate_session(&session)?;
    Ok(session)
}
