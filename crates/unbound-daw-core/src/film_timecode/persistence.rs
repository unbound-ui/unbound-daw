use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::film_timecode::error::FilmTimecodeError;
use crate::film_timecode::frame_rate::{FilmFrameRate, SubframeMode};
use crate::film_timecode::timecode::SmpteTimecode;
use crate::model::Project;

pub const FILM_SCORING_EXTENSION_KEY: &str = "film_scoring_v1";
pub const FILM_SCORING_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FilmScoringSettings {
    pub schema_version: u32,
    pub frame_rate: FilmFrameRate,
    pub subframe_mode: SubframeMode,
    pub session_start_tc: SmpteTimecode,
    pub frame_offset: i64,
    pub show_subframes_on_ruler: bool,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub extensions: BTreeMap<String, Value>,
}

impl FilmScoringSettings {
    pub fn new(
        frame_rate: FilmFrameRate,
        subframe_mode: SubframeMode,
        session_start_tc: SmpteTimecode,
        frame_offset: i64,
        show_subframes_on_ruler: bool,
    ) -> Result<Self, FilmTimecodeError> {
        let settings = Self {
            schema_version: FILM_SCORING_SCHEMA_VERSION,
            frame_rate,
            subframe_mode,
            session_start_tc,
            frame_offset,
            show_subframes_on_ruler,
            extensions: BTreeMap::new(),
        };
        settings.validate()?;
        Ok(settings)
    }

    pub fn for_rate(frame_rate: FilmFrameRate, subframe_mode: SubframeMode) -> Self {
        Self {
            schema_version: FILM_SCORING_SCHEMA_VERSION,
            frame_rate,
            subframe_mode,
            session_start_tc: SmpteTimecode::zero(frame_rate, subframe_mode),
            frame_offset: 0,
            show_subframes_on_ruler: false,
            extensions: BTreeMap::new(),
        }
    }

    pub fn validate(&self) -> Result<(), FilmTimecodeError> {
        if self.schema_version != FILM_SCORING_SCHEMA_VERSION {
            return Err(FilmTimecodeError::UnsupportedSchemaVersion {
                found: self.schema_version,
                expected: FILM_SCORING_SCHEMA_VERSION,
            });
        }
        self.session_start_tc.validate()?;
        if self.session_start_tc.rate != self.frame_rate {
            return Err(FilmTimecodeError::FrameRateMismatch {
                expected: self.frame_rate,
                found: self.session_start_tc.rate,
            });
        }
        if self.session_start_tc.subframe_mode != self.subframe_mode {
            return Err(FilmTimecodeError::SubframeModeMismatch {
                expected: self.subframe_mode,
                found: self.session_start_tc.subframe_mode,
            });
        }
        let max_abs = i64::try_from(self.frame_rate.frames_per_day())
            .map_err(|_| FilmTimecodeError::ArithmeticOverflow)?;
        if self.frame_offset.unsigned_abs() > self.frame_rate.frames_per_day() {
            return Err(FilmTimecodeError::InvalidFrameOffset {
                frame_offset: self.frame_offset,
                max_abs,
            });
        }
        Ok(())
    }
}

fn validate_raw_schema_version(raw: &Value) -> Result<(), FilmTimecodeError> {
    let Some(obj) = raw.as_object() else {
        return Err(FilmTimecodeError::PersistenceError {
            message: "film_scoring_v1 payload must be a JSON object".to_string(),
        });
    };
    let Some(version_val) = obj.get("schema_version") else {
        return Err(FilmTimecodeError::MissingSchemaVersion);
    };
    let Some(version_u64) = version_val.as_u64() else {
        return Err(FilmTimecodeError::PersistenceError {
            message: "schema_version must be an unsigned integer".to_string(),
        });
    };
    let version = u32::try_from(version_u64).map_err(|_| FilmTimecodeError::PersistenceError {
        message: "schema_version out of u32 range".to_string(),
    })?;
    if version != FILM_SCORING_SCHEMA_VERSION {
        return Err(FilmTimecodeError::UnsupportedSchemaVersion {
            found: version,
            expected: FILM_SCORING_SCHEMA_VERSION,
        });
    }
    Ok(())
}

fn canonicalize_json_value(value: Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut sorted: BTreeMap<String, Value> = BTreeMap::new();
            for (k, v) in map {
                sorted.insert(k, canonicalize_json_value(v));
            }
            let mut out = serde_json::Map::new();
            for (k, v) in sorted {
                out.insert(k, v);
            }
            Value::Object(out)
        }
        Value::Array(items) => {
            Value::Array(items.into_iter().map(canonicalize_json_value).collect())
        }
        other => other,
    }
}

pub fn encode_film_scoring_value(
    settings: &FilmScoringSettings,
) -> Result<Value, FilmTimecodeError> {
    settings.validate()?;
    let raw =
        serde_json::to_value(settings).map_err(|err| FilmTimecodeError::PersistenceError {
            message: err.to_string(),
        })?;
    Ok(canonicalize_json_value(raw))
}

pub fn decode_film_scoring_value(raw: &Value) -> Result<FilmScoringSettings, FilmTimecodeError> {
    validate_raw_schema_version(raw)?;
    let settings: FilmScoringSettings =
        serde_json::from_value(raw.clone()).map_err(|err| FilmTimecodeError::PersistenceError {
            message: err.to_string(),
        })?;
    settings.validate()?;
    Ok(settings)
}

pub fn encode_film_scoring_json(
    settings: &FilmScoringSettings,
) -> Result<String, FilmTimecodeError> {
    let value = encode_film_scoring_value(settings)?;
    serde_json::to_string(&value).map_err(|err| FilmTimecodeError::PersistenceError {
        message: err.to_string(),
    })
}

pub fn decode_film_scoring_json(json: &str) -> Result<FilmScoringSettings, FilmTimecodeError> {
    let raw: Value =
        serde_json::from_str(json).map_err(|err| FilmTimecodeError::PersistenceError {
            message: err.to_string(),
        })?;
    decode_film_scoring_value(&raw)
}

pub fn load_film_scoring_settings(
    project: &Project,
) -> Result<Option<FilmScoringSettings>, FilmTimecodeError> {
    let Some(raw) = project.extra_fields.get(FILM_SCORING_EXTENSION_KEY) else {
        return Ok(None);
    };
    decode_film_scoring_value(raw).map(Some)
}

pub fn save_film_scoring_settings(
    project: &mut Project,
    settings: &FilmScoringSettings,
) -> Result<(), FilmTimecodeError> {
    let value = encode_film_scoring_value(settings)?;
    project
        .extra_fields
        .insert(FILM_SCORING_EXTENSION_KEY.to_string(), value);
    Ok(())
}

pub fn remove_film_scoring_settings(project: &mut Project) -> bool {
    project
        .extra_fields
        .remove(FILM_SCORING_EXTENSION_KEY)
        .is_some()
}
