use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::hotkey_chord_resolver::error::HotkeyChordError;
use crate::hotkey_chord_resolver::model::{
    HOTKEY_CHORD_SCHEMA_VERSION, HOTKEY_CHORD_STORAGE_KEY, HotkeyBinding, MAX_BINDINGS,
};
use crate::hotkey_chord_resolver::resolver::HotkeyChordResolver;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct PersistedHotkeyMap {
    schema_version: u32,
    storage_key: String,
    timeout_ms: u32,
    bindings: Vec<HotkeyBinding>,
}

pub fn to_json(resolver: &HotkeyChordResolver) -> Result<String, HotkeyChordError> {
    let payload = PersistedHotkeyMap {
        schema_version: HOTKEY_CHORD_SCHEMA_VERSION,
        storage_key: HOTKEY_CHORD_STORAGE_KEY.to_string(),
        timeout_ms: resolver.timeout_ms,
        bindings: resolver.bindings().values().cloned().collect(),
    };
    serde_json::to_string_pretty(&payload)
        .map_err(|err| HotkeyChordError::Serialization(err.to_string()))
}

pub fn from_json(json: &str) -> Result<HotkeyChordResolver, HotkeyChordError> {
    let payload: PersistedHotkeyMap = serde_json::from_str(json)
        .map_err(|err| HotkeyChordError::Serialization(err.to_string()))?;

    if payload.schema_version != HOTKEY_CHORD_SCHEMA_VERSION {
        return Err(HotkeyChordError::SchemaVersionMismatch {
            expected: HOTKEY_CHORD_SCHEMA_VERSION,
            actual: payload.schema_version,
        });
    }
    if payload.storage_key != HOTKEY_CHORD_STORAGE_KEY {
        return Err(HotkeyChordError::StorageKeyMismatch {
            expected: HOTKEY_CHORD_STORAGE_KEY.to_string(),
            actual: payload.storage_key,
        });
    }
    if payload.bindings.len() > MAX_BINDINGS {
        return Err(HotkeyChordError::TooManyBindings { max: MAX_BINDINGS });
    }

    let mut map = BTreeMap::new();
    for raw in payload.bindings {
        let normalized = raw.normalized()?;
        if map.contains_key(&normalized.id) {
            return Err(HotkeyChordError::DuplicateBindingId(normalized.id));
        }
        map.insert(normalized.id.clone(), normalized);
    }

    HotkeyChordResolver::from_parts(payload.timeout_ms, map)
}
