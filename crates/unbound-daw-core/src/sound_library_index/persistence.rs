use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::persistence::write_bytes_atomic;

use super::index::SoundLibraryState;
use super::types::{SOUND_LIBRARY_EXTRA_KEY, SOUND_LIBRARY_SCHEMA_VERSION, SoundLibraryError};

impl SoundLibraryState {
    pub fn save_to_project_extra(
        &self,
        extra_fields: &mut BTreeMap<String, serde_json::Value>,
    ) -> Result<(), SoundLibraryError> {
        self.validate()?;
        let value = serde_json::to_value(self)?;
        extra_fields.insert(SOUND_LIBRARY_EXTRA_KEY.to_owned(), value);
        Ok(())
    }

    pub fn load_from_project_extra(
        extra_fields: &BTreeMap<String, serde_json::Value>,
    ) -> Result<Self, SoundLibraryError> {
        let Some(raw) = extra_fields.get(SOUND_LIBRARY_EXTRA_KEY) else {
            return Ok(Self::new());
        };
        decode_state_value(raw.clone())
    }

    pub fn save_atomic_json(&self, path: &Path) -> Result<(), SoundLibraryError> {
        self.validate()?;
        let mut json = serde_json::to_string_pretty(self)?;
        json.push('\n');
        write_bytes_atomic(path, json.as_bytes()).map_err(|source| SoundLibraryError::AtomicWrite {
            target: path.to_path_buf(),
            source,
        })
    }

    pub fn load_atomic_json(path: &Path) -> Result<Self, SoundLibraryError> {
        let content = fs::read_to_string(path).map_err(|source| SoundLibraryError::ReadFile {
            path: path.to_path_buf(),
            source,
        })?;
        let raw_value: serde_json::Value = serde_json::from_str(&content)?;
        decode_state_value(raw_value)
    }
}

fn decode_state_value(
    raw_value: serde_json::Value,
) -> Result<SoundLibraryState, SoundLibraryError> {
    let root_obj = raw_value
        .as_object()
        .ok_or_else(|| SoundLibraryError::InvalidPayload {
            reason: "sound library root must be a JSON object".to_owned(),
        })?;

    let version_val =
        root_obj
            .get("schema_version")
            .ok_or(SoundLibraryError::UnsupportedSchemaVersion {
                found: None,
                supported: SOUND_LIBRARY_SCHEMA_VERSION,
            })?;

    let parsed_version = version_val.as_u64().and_then(|v| u32::try_from(v).ok());
    if parsed_version != Some(SOUND_LIBRARY_SCHEMA_VERSION) {
        return Err(SoundLibraryError::UnsupportedSchemaVersion {
            found: parsed_version,
            supported: SOUND_LIBRARY_SCHEMA_VERSION,
        });
    }

    let mut state: SoundLibraryState = serde_json::from_value(raw_value)?;
    state.validate()?;
    state.rebuild_indices();
    Ok(state)
}
