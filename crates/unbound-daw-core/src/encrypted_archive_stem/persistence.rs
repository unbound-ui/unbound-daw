use std::collections::BTreeMap;

use crate::encrypted_archive_stem::container::{ArchiveCryptoError, EncryptedContainerHeader};
use crate::encrypted_archive_stem::crypto_primitives::{hex_decode_fixed, hex_encode_lower};
use crate::encrypted_archive_stem::stem_manifest::{
    DeterministicStemManifest, StemDescriptor, StemRole,
};

pub const EXTRA_FIELD_KEY: &str = "encrypted_archive_stem_v1";

fn escape_json_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

pub fn export_header_extra_field_json(header: &EncryptedContainerHeader) -> String {
    format!(
        "{{\"magic\":{},\"format_version\":{},\"kdf_iterations\":{},\"salt\":{},\"base_nonce\":{},\"chunk_size_bytes\":{},\"entry_count\":{},\"plaintext_merkle_root\":{}}}",
        escape_json_string(&hex_encode_lower(&header.magic)),
        header.format_version,
        header.kdf_iterations,
        escape_json_string(&hex_encode_lower(&header.salt)),
        escape_json_string(&hex_encode_lower(&header.base_nonce)),
        header.chunk_size_bytes,
        header.entry_count,
        escape_json_string(&hex_encode_lower(&header.plaintext_merkle_root)),
    )
}

pub fn export_manifest_extra_field_json(manifest: &DeterministicStemManifest) -> String {
    let mut out = String::new();
    out.push('{');
    out.push_str(&format!("\"schema_version\":{},", manifest.schema_version));
    out.push_str(&format!(
        "\"project_title\":{},",
        escape_json_string(&manifest.project_title)
    ));
    out.push_str(&format!(
        "\"client_reference_code\":{},",
        escape_json_string(&manifest.client_reference_code)
    ));
    out.push_str(&format!(
        "\"delivery_timestamp_unix_s\":{},",
        manifest.delivery_timestamp_unix_s
    ));
    out.push_str("\"stems\":[");
    for (idx, stem) in manifest.stems.values().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        let (role_tag, role_custom) = stem.role.as_tag();
        out.push_str(&format!(
            "{{\"stem_id\":{},\"display_name\":{},\"role_tag\":{},\"role_custom\":{},\"relative_path\":{},\"sample_rate_hz\":{},\"bit_depth\":{},\"channel_count\":{},\"duration_frames\":{},\"integrated_lufs_bits\":{},\"true_peak_dbtp_bits\":{},\"payload_sha256\":{},\"payload_byte_len\":{}}}",
            escape_json_string(&stem.stem_id),
            escape_json_string(&stem.display_name),
            role_tag,
            role_custom,
            escape_json_string(&stem.relative_path),
            stem.sample_rate_hz,
            stem.bit_depth,
            stem.channel_count,
            stem.duration_frames,
            stem.integrated_lufs.to_bits(),
            stem.true_peak_dbtp.to_bits(),
            escape_json_string(&hex_encode_lower(&stem.payload_sha256)),
            stem.payload_byte_len,
        ));
    }
    out.push_str("],\"extra_metadata\":{");
    for (idx, (k, v)) in manifest.extra_metadata.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        out.push_str(&escape_json_string(k));
        out.push(':');
        out.push_str(&escape_json_string(v));
    }
    out.push_str(&format!(
        "}},\"manifest_merkle_root\":{}}}",
        escape_json_string(&hex_encode_lower(&manifest.manifest_merkle_root))
    ));
    out
}

enum JsonValue {
    String(String),
    Number(String),
    Object(BTreeMap<String, JsonValue>),
    Array(Vec<JsonValue>),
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
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.skip_ws();
        self.bytes.get(self.pos).copied()
    }

    fn expect_byte(&mut self, expected: u8) -> Result<(), ArchiveCryptoError> {
        self.skip_ws();
        if self.bytes.get(self.pos).copied() == Some(expected) {
            self.pos += 1;
            Ok(())
        } else {
            Err(ArchiveCryptoError::TruncatedContainer)
        }
    }

    fn parse_string(&mut self) -> Result<String, ArchiveCryptoError> {
        self.expect_byte(b'"')?;
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            self.pos += 1;
            if b == b'"' {
                return Ok(out);
            }
            if b == b'\\' {
                let esc = *self
                    .bytes
                    .get(self.pos)
                    .ok_or(ArchiveCryptoError::TruncatedContainer)?;
                self.pos += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        if self.pos + 4 > self.bytes.len() {
                            return Err(ArchiveCryptoError::TruncatedContainer);
                        }
                        let hex = std::str::from_utf8(&self.bytes[self.pos..self.pos + 4])
                            .map_err(|_| ArchiveCryptoError::TruncatedContainer)?;
                        let code = u32::from_str_radix(hex, 16)
                            .map_err(|_| ArchiveCryptoError::TruncatedContainer)?;
                        let ch =
                            char::from_u32(code).ok_or(ArchiveCryptoError::TruncatedContainer)?;
                        out.push(ch);
                        self.pos += 4;
                    }
                    _ => return Err(ArchiveCryptoError::TruncatedContainer),
                }
            } else {
                let start = self.pos - 1;
                while self.pos < self.bytes.len()
                    && self.bytes[self.pos] != b'"'
                    && self.bytes[self.pos] != b'\\'
                {
                    self.pos += 1;
                }
                let slice = std::str::from_utf8(&self.bytes[start..self.pos])
                    .map_err(|_| ArchiveCryptoError::TruncatedContainer)?;
                out.push_str(slice);
            }
        }
        Err(ArchiveCryptoError::TruncatedContainer)
    }

    fn parse_number(&mut self) -> Result<String, ArchiveCryptoError> {
        self.skip_ws();
        let start = self.pos;
        while self.pos < self.bytes.len()
            && (self.bytes[self.pos].is_ascii_digit() || self.bytes[self.pos] == b'-')
        {
            self.pos += 1;
        }
        if start == self.pos {
            return Err(ArchiveCryptoError::TruncatedContainer);
        }
        let slice = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| ArchiveCryptoError::TruncatedContainer)?;
        Ok(slice.to_string())
    }

    fn parse_array(&mut self) -> Result<Vec<JsonValue>, ArchiveCryptoError> {
        self.expect_byte(b'[')?;
        let mut items = Vec::new();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(items);
        }
        loop {
            items.push(self.parse_value()?);
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    break;
                }
                _ => return Err(ArchiveCryptoError::TruncatedContainer),
            }
        }
        Ok(items)
    }

    fn parse_object(&mut self) -> Result<BTreeMap<String, JsonValue>, ArchiveCryptoError> {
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
                    break;
                }
                _ => return Err(ArchiveCryptoError::TruncatedContainer),
            }
        }
        Ok(map)
    }

    fn parse_value(&mut self) -> Result<JsonValue, ArchiveCryptoError> {
        match self.peek() {
            Some(b'"') => Ok(JsonValue::String(self.parse_string()?)),
            Some(b'{') => Ok(JsonValue::Object(self.parse_object()?)),
            Some(b'[') => Ok(JsonValue::Array(self.parse_array()?)),
            Some(b'0'..=b'9') | Some(b'-') => Ok(JsonValue::Number(self.parse_number()?)),
            _ => Err(ArchiveCryptoError::TruncatedContainer),
        }
    }
}

fn req_str<'a>(
    obj: &'a BTreeMap<String, JsonValue>,
    key: &str,
) -> Result<&'a str, ArchiveCryptoError> {
    match obj.get(key) {
        Some(JsonValue::String(s)) => Ok(s.as_str()),
        _ => Err(ArchiveCryptoError::TruncatedContainer),
    }
}

fn req_u64(obj: &BTreeMap<String, JsonValue>, key: &str) -> Result<u64, ArchiveCryptoError> {
    match obj.get(key) {
        Some(JsonValue::Number(s)) => s
            .parse::<u64>()
            .map_err(|_| ArchiveCryptoError::TruncatedContainer),
        _ => Err(ArchiveCryptoError::TruncatedContainer),
    }
}

pub fn import_header_extra_field_json(
    raw: &str,
) -> Result<EncryptedContainerHeader, ArchiveCryptoError> {
    let mut parser = JsonParser::new(raw);
    let obj = parser.parse_object()?;
    let magic: [u8; 8] =
        hex_decode_fixed(req_str(&obj, "magic")?).ok_or(ArchiveCryptoError::InvalidMagic)?;
    let salt: [u8; 16] =
        hex_decode_fixed(req_str(&obj, "salt")?).ok_or(ArchiveCryptoError::TruncatedContainer)?;
    let base_nonce: [u8; 12] = hex_decode_fixed(req_str(&obj, "base_nonce")?)
        .ok_or(ArchiveCryptoError::TruncatedContainer)?;
    let plaintext_merkle_root: [u8; 32] = hex_decode_fixed(req_str(&obj, "plaintext_merkle_root")?)
        .ok_or(ArchiveCryptoError::MerkleRootMismatch)?;
    Ok(EncryptedContainerHeader {
        magic,
        format_version: req_u64(&obj, "format_version")? as u16,
        kdf_iterations: req_u64(&obj, "kdf_iterations")? as u32,
        salt,
        base_nonce,
        chunk_size_bytes: req_u64(&obj, "chunk_size_bytes")? as u32,
        entry_count: req_u64(&obj, "entry_count")? as u32,
        plaintext_merkle_root,
    })
}

pub fn import_manifest_extra_field_json(
    raw: &str,
) -> Result<DeterministicStemManifest, ArchiveCryptoError> {
    let mut parser = JsonParser::new(raw);
    let obj = parser.parse_object()?;
    let schema_version = req_u64(&obj, "schema_version")? as u32;
    let project_title = req_str(&obj, "project_title")?.to_string();
    let client_reference_code = req_str(&obj, "client_reference_code")?.to_string();
    let delivery_timestamp_unix_s = req_u64(&obj, "delivery_timestamp_unix_s")?;
    let manifest_merkle_root: [u8; 32] = hex_decode_fixed(req_str(&obj, "manifest_merkle_root")?)
        .ok_or(ArchiveCryptoError::MerkleRootMismatch)?;

    let mut stems = BTreeMap::new();
    let stems_arr = match obj.get("stems") {
        Some(JsonValue::Array(arr)) => arr,
        _ => return Err(ArchiveCryptoError::TruncatedContainer),
    };
    for item in stems_arr {
        let stem_obj = match item {
            JsonValue::Object(m) => m,
            _ => return Err(ArchiveCryptoError::TruncatedContainer),
        };
        let role_tag = req_u64(stem_obj, "role_tag")? as u8;
        let role_custom = req_u64(stem_obj, "role_custom")? as u16;
        let role = StemRole::from_code(role_tag, role_custom)
            .ok_or(ArchiveCryptoError::TruncatedContainer)?;
        let payload_sha256: [u8; 32] = hex_decode_fixed(req_str(stem_obj, "payload_sha256")?)
            .ok_or(ArchiveCryptoError::MerkleRootMismatch)?;
        let stem_id = req_str(stem_obj, "stem_id")?.to_string();
        let descriptor = StemDescriptor {
            stem_id: stem_id.clone(),
            display_name: req_str(stem_obj, "display_name")?.to_string(),
            role,
            relative_path: req_str(stem_obj, "relative_path")?.to_string(),
            sample_rate_hz: req_u64(stem_obj, "sample_rate_hz")? as u32,
            bit_depth: req_u64(stem_obj, "bit_depth")? as u16,
            channel_count: req_u64(stem_obj, "channel_count")? as u8,
            duration_frames: req_u64(stem_obj, "duration_frames")?,
            integrated_lufs: f32::from_bits(req_u64(stem_obj, "integrated_lufs_bits")? as u32),
            true_peak_dbtp: f32::from_bits(req_u64(stem_obj, "true_peak_dbtp_bits")? as u32),
            payload_sha256,
            payload_byte_len: req_u64(stem_obj, "payload_byte_len")?,
        };
        stems.insert(stem_id, descriptor);
    }

    let mut extra_metadata = BTreeMap::new();
    let extra_obj = match obj.get("extra_metadata") {
        Some(JsonValue::Object(m)) => m,
        _ => return Err(ArchiveCryptoError::TruncatedContainer),
    };
    for (k, v) in extra_obj {
        match v {
            JsonValue::String(s) => {
                extra_metadata.insert(k.clone(), s.clone());
            }
            _ => return Err(ArchiveCryptoError::TruncatedContainer),
        }
    }

    Ok(DeterministicStemManifest {
        schema_version,
        project_title,
        client_reference_code,
        delivery_timestamp_unix_s,
        stems,
        extra_metadata,
        manifest_merkle_root,
    })
}
