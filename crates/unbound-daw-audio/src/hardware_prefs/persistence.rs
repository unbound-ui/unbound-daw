use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::hardware_prefs::config::{
    AudioBackendDriverKind, HARDWARE_PREFS_SCHEMA_VERSION, HardwareAudioPrefs,
    HardwareBufferFrames, HardwareMidiPrefs, HardwarePrefsConfig, HardwarePrefsError,
    HardwareSampleRate,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecoveryNotice {
    MissingCreatedDefault,
    CorruptedResetToDefault { reason: String },
    InvalidValuesResetToDefault { reason: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadedHardwarePrefs {
    pub config: HardwarePrefsConfig,
    pub recovery: Option<RecoveryNotice>,
}

fn escape_json_str(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 2);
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
    out
}

pub fn encode_prefs_json(config: &HardwarePrefsConfig) -> String {
    let mut out = String::with_capacity(512);
    out.push_str("{\n");
    out.push_str(&format!(
        "  \"schema_version\": {},\n",
        config.schema_version
    ));
    out.push_str(&format!(
        "  \"backend_kind\": {},\n",
        escape_json_str(config.audio.backend_kind.as_str())
    ));
    out.push_str(&format!(
        "  \"output_device_id\": {},\n",
        escape_json_str(&config.audio.output_device_id)
    ));
    match &config.audio.input_device_id {
        Some(id) => out.push_str(&format!(
            "  \"input_device_id\": {},\n",
            escape_json_str(id)
        )),
        None => out.push_str("  \"input_device_id\": null,\n"),
    }
    out.push_str(&format!(
        "  \"sample_rate_hz\": {},\n",
        config.audio.sample_rate.as_hz()
    ));
    out.push_str(&format!(
        "  \"buffer_frames\": {},\n",
        config.audio.buffer_frames.as_frames()
    ));
    out.push_str("  \"enabled_midi_ports\": [");
    for (idx, port_id) in config.midi.enabled_port_ids.iter().enumerate() {
        if idx > 0 {
            out.push_str(", ");
        }
        out.push_str(&escape_json_str(port_id));
    }
    out.push_str("]\n}\n");
    out
}

struct JsonCursor<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonCursor<'a> {
    fn new(src: &'a str) -> Self {
        Self {
            bytes: src.as_bytes(),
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

    fn expect_byte(&mut self, expected: u8) -> Result<(), HardwarePrefsError> {
        self.skip_ws();
        match self.bytes.get(self.pos).copied() {
            Some(b) if b == expected => {
                self.pos += 1;
                Ok(())
            }
            _ => Err(HardwarePrefsError::InvalidConfig(format!(
                "expected '{}' at byte {}",
                expected as char, self.pos
            ))),
        }
    }

    fn parse_string(&mut self) -> Result<String, HardwarePrefsError> {
        self.expect_byte(b'"')?;
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            self.pos += 1;
            if b == b'"' {
                return Ok(out);
            }
            if b == b'\\' {
                let esc = *self.bytes.get(self.pos).ok_or_else(|| {
                    HardwarePrefsError::InvalidConfig("unterminated escape".to_owned())
                })?;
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
                            return Err(HardwarePrefsError::InvalidConfig(
                                "incomplete unicode escape".to_owned(),
                            ));
                        }
                        let hex = std::str::from_utf8(&self.bytes[self.pos..self.pos + 4])
                            .map_err(|_| {
                                HardwarePrefsError::InvalidConfig(
                                    "invalid unicode escape".to_owned(),
                                )
                            })?;
                        let code = u32::from_str_radix(hex, 16).map_err(|_| {
                            HardwarePrefsError::InvalidConfig(
                                "invalid hex in unicode escape".to_owned(),
                            )
                        })?;
                        let ch = char::from_u32(code).ok_or_else(|| {
                            HardwarePrefsError::InvalidConfig("invalid unicode scalar".to_owned())
                        })?;
                        out.push(ch);
                        self.pos += 4;
                    }
                    _ => {
                        return Err(HardwarePrefsError::InvalidConfig(
                            "unsupported escape sequence".to_owned(),
                        ));
                    }
                }
            } else {
                let slice_start = self.pos - 1;
                let rest = std::str::from_utf8(&self.bytes[slice_start..]).map_err(|_| {
                    HardwarePrefsError::InvalidConfig("invalid utf-8 in json string".to_owned())
                })?;
                let ch = rest.chars().next().ok_or_else(|| {
                    HardwarePrefsError::InvalidConfig("unexpected eof in string".to_owned())
                })?;
                out.push(ch);
                self.pos = slice_start + ch.len_utf8();
            }
        }
        Err(HardwarePrefsError::InvalidConfig(
            "unterminated json string".to_owned(),
        ))
    }

    fn parse_u32(&mut self) -> Result<u32, HardwarePrefsError> {
        self.skip_ws();
        let start = self.pos;
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
            self.pos += 1;
        }
        if start == self.pos {
            return Err(HardwarePrefsError::InvalidConfig(format!(
                "expected unsigned integer at byte {}",
                self.pos
            )));
        }
        let raw = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| HardwarePrefsError::InvalidConfig("invalid integer bytes".to_owned()))?;
        raw.parse::<u32>()
            .map_err(|_| HardwarePrefsError::InvalidConfig(format!("integer out of range: {raw}")))
    }

    fn parse_opt_string(&mut self) -> Result<Option<String>, HardwarePrefsError> {
        self.skip_ws();
        if self.bytes[self.pos..].starts_with(b"null") {
            self.pos += 4;
            return Ok(None);
        }
        self.parse_string().map(Some)
    }

    fn parse_string_array(&mut self) -> Result<Vec<String>, HardwarePrefsError> {
        self.expect_byte(b'[')?;
        let mut items = Vec::new();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(items);
        }
        loop {
            items.push(self.parse_string()?);
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b']') => {
                    self.pos += 1;
                    return Ok(items);
                }
                _ => {
                    return Err(HardwarePrefsError::InvalidConfig(format!(
                        "expected ',' or ']' at byte {}",
                        self.pos
                    )));
                }
            }
        }
    }
}

pub fn decode_prefs_json(raw: &str) -> Result<HardwarePrefsConfig, HardwarePrefsError> {
    let mut cursor = JsonCursor::new(raw);
    cursor.expect_byte(b'{')?;

    let mut schema_version: Option<u32> = None;
    let mut backend_kind: Option<AudioBackendDriverKind> = None;
    let mut output_device_id: Option<String> = None;
    let mut input_device_id: Option<Option<String>> = None;
    let mut sample_rate: Option<HardwareSampleRate> = None;
    let mut buffer_frames: Option<HardwareBufferFrames> = None;
    let mut enabled_midi_ports: Option<Vec<String>> = None;

    if cursor.peek() != Some(b'}') {
        loop {
            let key = cursor.parse_string()?;
            cursor.expect_byte(b':')?;
            match key.as_str() {
                "schema_version" => schema_version = Some(cursor.parse_u32()?),
                "backend_kind" => {
                    let s = cursor.parse_string()?;
                    backend_kind = Some(AudioBackendDriverKind::parse_str(&s)?);
                }
                "output_device_id" => output_device_id = Some(cursor.parse_string()?),
                "input_device_id" => input_device_id = Some(cursor.parse_opt_string()?),
                "sample_rate_hz" => {
                    let hz = cursor.parse_u32()?;
                    sample_rate = Some(HardwareSampleRate::from_hz(hz)?);
                }
                "buffer_frames" => {
                    let frames = cursor.parse_u32()?;
                    buffer_frames = Some(HardwareBufferFrames::from_frames(frames)?);
                }
                "enabled_midi_ports" => enabled_midi_ports = Some(cursor.parse_string_array()?),
                other => {
                    return Err(HardwarePrefsError::InvalidConfig(format!(
                        "unknown hardware prefs key: {other}"
                    )));
                }
            }
            match cursor.peek() {
                Some(b',') => {
                    cursor.pos += 1;
                }
                Some(b'}') => {
                    cursor.pos += 1;
                    break;
                }
                _ => {
                    return Err(HardwarePrefsError::InvalidConfig(format!(
                        "expected ',' or '}}' at byte {}",
                        cursor.pos
                    )));
                }
            }
        }
    } else {
        cursor.pos += 1;
    }

    cursor.skip_ws();
    if cursor.pos != cursor.bytes.len() {
        return Err(HardwarePrefsError::InvalidConfig(
            "unexpected trailing characters in hardware prefs json".to_owned(),
        ));
    }

    let config = HardwarePrefsConfig {
        schema_version: schema_version.unwrap_or(HARDWARE_PREFS_SCHEMA_VERSION),
        audio: HardwareAudioPrefs {
            backend_kind: backend_kind.ok_or_else(|| {
                HardwarePrefsError::InvalidConfig("missing backend_kind".to_owned())
            })?,
            output_device_id: output_device_id.ok_or_else(|| {
                HardwarePrefsError::InvalidConfig("missing output_device_id".to_owned())
            })?,
            input_device_id: input_device_id.unwrap_or(None),
            sample_rate: sample_rate.ok_or_else(|| {
                HardwarePrefsError::InvalidConfig("missing sample_rate_hz".to_owned())
            })?,
            buffer_frames: buffer_frames.ok_or_else(|| {
                HardwarePrefsError::InvalidConfig("missing buffer_frames".to_owned())
            })?,
        },
        midi: HardwareMidiPrefs {
            enabled_port_ids: enabled_midi_ports.unwrap_or_default(),
        },
    };
    config.validate()?;
    Ok(config)
}

fn temp_sibling_path(target: &Path) -> PathBuf {
    let file_name = target
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("hardware_prefs.json");
    let pid = std::process::id();
    target.with_file_name(format!(".{file_name}.tmp.{pid}"))
}

pub fn save_prefs_atomic(
    path: &Path,
    config: &HardwarePrefsConfig,
) -> Result<(), HardwarePrefsError> {
    config.validate()?;
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .map_err(|err| HardwarePrefsError::PersistenceFailed(err.to_string()))?;
    }
    let payload = encode_prefs_json(config);
    let tmp_path = temp_sibling_path(path);

    let write_res = (|| -> Result<(), HardwarePrefsError> {
        let mut file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&tmp_path)
            .map_err(|err| HardwarePrefsError::PersistenceFailed(err.to_string()))?;
        file.write_all(payload.as_bytes())
            .map_err(|err| HardwarePrefsError::PersistenceFailed(err.to_string()))?;
        file.sync_all()
            .map_err(|err| HardwarePrefsError::PersistenceFailed(err.to_string()))?;
        Ok(())
    })();

    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }

    if let Err(err) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(HardwarePrefsError::PersistenceFailed(err.to_string()));
    }
    Ok(())
}

pub fn load_prefs_or_recover(path: &Path) -> LoadedHardwarePrefs {
    if !path.exists() {
        return LoadedHardwarePrefs {
            config: HardwarePrefsConfig::default(),
            recovery: Some(RecoveryNotice::MissingCreatedDefault),
        };
    }

    let raw = match fs::read_to_string(path) {
        Ok(content) => content,
        Err(err) => {
            return LoadedHardwarePrefs {
                config: HardwarePrefsConfig::default(),
                recovery: Some(RecoveryNotice::CorruptedResetToDefault {
                    reason: err.to_string(),
                }),
            };
        }
    };

    match decode_prefs_json(&raw) {
        Ok(config) => LoadedHardwarePrefs {
            config,
            recovery: None,
        },
        Err(
            err @ (HardwarePrefsError::UnsupportedSampleRate(_)
            | HardwarePrefsError::UnsupportedBufferFrames(_)),
        ) => LoadedHardwarePrefs {
            config: HardwarePrefsConfig::default(),
            recovery: Some(RecoveryNotice::InvalidValuesResetToDefault {
                reason: err.to_string(),
            }),
        },
        Err(err) => LoadedHardwarePrefs {
            config: HardwarePrefsConfig::default(),
            recovery: Some(RecoveryNotice::CorruptedResetToDefault {
                reason: err.to_string(),
            }),
        },
    }
}
