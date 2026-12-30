use std::collections::BTreeMap;

use serde_json::Value;

use crate::workflow_macro_model::error::WorkflowMacroError;
use crate::workflow_macro_model::model::{
    MacroParamValue, MacroStep, WORKFLOW_MACRO_STORAGE_KEY, WorkflowMacro, WorkflowMacroLibrary,
};
use crate::workflow_macro_model::validation::validate_library;

const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

pub fn fnv1a64_hex(bytes: &[u8]) -> String {
    let mut hash = FNV1A_OFFSET_BASIS;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    format!("{hash:016x}")
}

fn canonical_macro_payload(macro_def: &WorkflowMacro) -> Result<Value, WorkflowMacroError> {
    let mut steps_json = Vec::with_capacity(macro_def.steps.len());
    for step in &macro_def.steps {
        steps_json.push(canonical_step_payload(step)?);
    }

    let mut guards_sorted = macro_def.guards.clone();
    guards_sorted.sort();
    let guards_value =
        serde_json::to_value(guards_sorted).map_err(|err| WorkflowMacroError::JsonCodec {
            reason: err.to_string(),
        })?;
    let scope_value =
        serde_json::to_value(macro_def.scope).map_err(|err| WorkflowMacroError::JsonCodec {
            reason: err.to_string(),
        })?;

    let mut map = BTreeMap::new();
    map.insert(
        "description".to_string(),
        Value::String(macro_def.description.clone()),
    );
    map.insert("enabled".to_string(), Value::Bool(macro_def.enabled));
    map.insert("guards".to_string(), guards_value);
    map.insert(
        "id".to_string(),
        Value::String(macro_def.id.as_str().to_string()),
    );
    map.insert("name".to_string(), Value::String(macro_def.name.clone()));
    map.insert("scope".to_string(), scope_value);
    map.insert("steps".to_string(), Value::Array(steps_json));

    serde_json::to_value(map).map_err(|err| WorkflowMacroError::JsonCodec {
        reason: err.to_string(),
    })
}

fn canonical_step_payload(step: &MacroStep) -> Result<Value, WorkflowMacroError> {
    let mut params_map = BTreeMap::new();
    for (k, v) in &step.params {
        let normalized = match v {
            MacroParamValue::Float(f) if !f.is_finite() => {
                return Err(WorkflowMacroError::NonFiniteFloatParam {
                    macro_id: String::new(),
                    step_id: step.step_id.clone(),
                    param_key: k.clone(),
                });
            }
            other => other.normalized()?,
        };
        let value =
            serde_json::to_value(normalized).map_err(|err| WorkflowMacroError::JsonCodec {
                reason: err.to_string(),
            })?;
        params_map.insert(k.clone(), value);
    }

    let mut deps_sorted = step.depends_on.clone();
    deps_sorted.sort();
    let deps_value =
        serde_json::to_value(deps_sorted).map_err(|err| WorkflowMacroError::JsonCodec {
            reason: err.to_string(),
        })?;
    let params_value =
        serde_json::to_value(params_map).map_err(|err| WorkflowMacroError::JsonCodec {
            reason: err.to_string(),
        })?;

    let mut map = BTreeMap::new();
    map.insert(
        "command_id".to_string(),
        Value::String(step.command_id.clone()),
    );
    map.insert(
        "continue_on_error".to_string(),
        Value::Bool(step.continue_on_error),
    );
    map.insert("depends_on".to_string(), deps_value);
    map.insert("label".to_string(), Value::String(step.label.clone()));
    map.insert("params".to_string(), params_value);
    map.insert("step_id".to_string(), Value::String(step.step_id.clone()));

    serde_json::to_value(map).map_err(|err| WorkflowMacroError::JsonCodec {
        reason: err.to_string(),
    })
}

pub fn compute_macro_digest_hex(macro_def: &WorkflowMacro) -> Result<String, WorkflowMacroError> {
    let payload = canonical_macro_payload(macro_def)?;
    let bytes = serde_json::to_vec(&payload).map_err(|err| WorkflowMacroError::JsonCodec {
        reason: err.to_string(),
    })?;
    Ok(fnv1a64_hex(&bytes))
}

pub fn compute_library_digest_hex(
    library: &WorkflowMacroLibrary,
) -> Result<String, WorkflowMacroError> {
    let mut macros_map = BTreeMap::new();
    for (id, macro_def) in &library.macros {
        macros_map.insert(id.as_str().to_string(), canonical_macro_payload(macro_def)?);
    }
    let mut root = BTreeMap::new();
    root.insert(
        "schema_version".to_string(),
        Value::from(library.schema_version),
    );
    root.insert(
        "macros".to_string(),
        serde_json::to_value(macros_map).map_err(|err| WorkflowMacroError::JsonCodec {
            reason: err.to_string(),
        })?,
    );
    let bytes = serde_json::to_vec(&root).map_err(|err| WorkflowMacroError::JsonCodec {
        reason: err.to_string(),
    })?;
    Ok(fnv1a64_hex(&bytes))
}

pub fn to_json(library: &WorkflowMacroLibrary) -> Result<String, WorkflowMacroError> {
    validate_library(library)?;
    let mut canonical_macros = BTreeMap::new();
    for (id, macro_def) in &library.macros {
        let mut copy = macro_def.clone();
        copy.digest_hex = compute_macro_digest_hex(&copy)?;
        canonical_macros.insert(id.as_str().to_string(), copy);
    }
    let mut root = BTreeMap::new();
    root.insert(
        "schema_version".to_string(),
        Value::from(library.schema_version),
    );
    root.insert(
        "macros".to_string(),
        serde_json::to_value(canonical_macros).map_err(|err| WorkflowMacroError::JsonCodec {
            reason: err.to_string(),
        })?,
    );
    serde_json::to_string(&root).map_err(|err| WorkflowMacroError::JsonCodec {
        reason: err.to_string(),
    })
}

pub fn from_json(raw: &str) -> Result<WorkflowMacroLibrary, WorkflowMacroError> {
    let mut library: WorkflowMacroLibrary =
        serde_json::from_str(raw).map_err(|err| WorkflowMacroError::JsonCodec {
            reason: err.to_string(),
        })?;
    validate_library(&library)?;
    for macro_def in library.macros.values_mut() {
        let actual = compute_macro_digest_hex(macro_def)?;
        if !macro_def.digest_hex.is_empty() && macro_def.digest_hex != actual {
            return Err(WorkflowMacroError::DigestMismatch {
                macro_id: macro_def.id.as_str().to_string(),
                expected: macro_def.digest_hex.clone(),
                actual,
            });
        }
        macro_def.digest_hex = actual;
    }
    Ok(library)
}

pub fn to_storage_envelope(
    library: &WorkflowMacroLibrary,
) -> Result<BTreeMap<String, Value>, WorkflowMacroError> {
    let encoded = to_json(library)?;
    let value: Value =
        serde_json::from_str(&encoded).map_err(|err| WorkflowMacroError::JsonCodec {
            reason: err.to_string(),
        })?;
    let mut envelope = BTreeMap::new();
    envelope.insert(WORKFLOW_MACRO_STORAGE_KEY.to_string(), value);
    Ok(envelope)
}

pub fn from_storage_envelope(
    envelope: &BTreeMap<String, Value>,
) -> Result<WorkflowMacroLibrary, WorkflowMacroError> {
    let value = match envelope.get(WORKFLOW_MACRO_STORAGE_KEY) {
        Some(v) => v,
        None => {
            return Err(WorkflowMacroError::MissingStorageKey {
                key: WORKFLOW_MACRO_STORAGE_KEY.to_string(),
            });
        }
    };
    let raw = serde_json::to_string(value).map_err(|err| WorkflowMacroError::JsonCodec {
        reason: err.to_string(),
    })?;
    from_json(&raw)
}
