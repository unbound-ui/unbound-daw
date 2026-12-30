use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::keymap_matrix::conflict::KeymapMatrix;
use crate::keymap_matrix::types::{
    DeltaOverrideAction, KEYMAP_MATRIX_SCHEMA_VERSION, KeymapMatrixError, MatrixCommandId,
    MatrixPresetId,
};
use crate::persistence::write_bytes_atomic;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeymapMatrixPatchDocument {
    pub schema_version: u32,
    pub preset: MatrixPresetId,
    #[serde(default)]
    pub overrides: BTreeMap<MatrixCommandId, DeltaOverrideAction>,
    pub checksum: String,
}

#[derive(Serialize)]
struct CanonicalPatchPayload<'a> {
    schema_version: u32,
    preset: MatrixPresetId,
    overrides: &'a BTreeMap<MatrixCommandId, DeltaOverrideAction>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatrixLoadStatus {
    Loaded,
    MissingUsedDefault,
    CorruptedFellBack,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatrixLoadOutcome {
    pub matrix: KeymapMatrix,
    pub status: MatrixLoadStatus,
    pub warning_zh: Option<String>,
}

pub fn compute_patch_checksum(
    schema_version: u32,
    preset: MatrixPresetId,
    overrides: &BTreeMap<MatrixCommandId, DeltaOverrideAction>,
) -> Result<String, KeymapMatrixError> {
    let payload = CanonicalPatchPayload {
        schema_version,
        preset,
        overrides,
    };
    let canonical =
        serde_json::to_string(&payload).map_err(|err| KeymapMatrixError::CorruptedPayload {
            reason: err.to_string(),
        })?;
    Ok(fnv1a_64_hex(canonical.as_bytes()))
}

pub fn build_patch_document(
    matrix: &KeymapMatrix,
) -> Result<KeymapMatrixPatchDocument, KeymapMatrixError> {
    let schema_version = KEYMAP_MATRIX_SCHEMA_VERSION;
    let preset = matrix.active_preset();
    let overrides = matrix.overrides().clone();
    let checksum = compute_patch_checksum(schema_version, preset, &overrides)?;
    Ok(KeymapMatrixPatchDocument {
        schema_version,
        preset,
        overrides,
        checksum,
    })
}

pub fn encode_matrix_patch_json(matrix: &KeymapMatrix) -> Result<String, KeymapMatrixError> {
    let doc = build_patch_document(matrix)?;
    serde_json::to_string_pretty(&doc).map_err(|err| KeymapMatrixError::CorruptedPayload {
        reason: err.to_string(),
    })
}

pub fn decode_matrix_patch_json_strict(raw: &str) -> Result<KeymapMatrix, KeymapMatrixError> {
    let doc: KeymapMatrixPatchDocument =
        serde_json::from_str(raw).map_err(|err| KeymapMatrixError::CorruptedPayload {
            reason: err.to_string(),
        })?;

    if doc.schema_version != KEYMAP_MATRIX_SCHEMA_VERSION {
        return Err(KeymapMatrixError::UnknownSchemaVersion {
            found: doc.schema_version,
            supported: KEYMAP_MATRIX_SCHEMA_VERSION,
        });
    }

    let expected = compute_patch_checksum(doc.schema_version, doc.preset, &doc.overrides)?;
    if doc.checksum != expected {
        return Err(KeymapMatrixError::ChecksumMismatch {
            expected,
            actual: doc.checksum,
        });
    }

    let mut matrix = KeymapMatrix::from_preset(doc.preset);
    matrix.apply_delta_overrides_checked(doc.overrides)?;
    Ok(matrix)
}

pub fn decode_matrix_patch_json_with_fallback(raw: &str) -> MatrixLoadOutcome {
    match decode_matrix_patch_json_strict(raw) {
        Ok(matrix) => MatrixLoadOutcome {
            matrix,
            status: MatrixLoadStatus::Loaded,
            warning_zh: None,
        },
        Err(err) => MatrixLoadOutcome {
            matrix: KeymapMatrix::from_preset(MatrixPresetId::Standard),
            status: MatrixLoadStatus::CorruptedFellBack,
            warning_zh: Some(format!("快捷键配置无效，已安全回退至标准默认方案：{err}")),
        },
    }
}

pub fn save_matrix_atomic(path: &Path, matrix: &KeymapMatrix) -> Result<(), KeymapMatrixError> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|err| KeymapMatrixError::IoError {
            path: path.display().to_string(),
            reason: err.to_string(),
        })?;
    }
    let payload = encode_matrix_patch_json(matrix)?;
    write_bytes_atomic(path, payload.as_bytes()).map_err(|err| KeymapMatrixError::IoError {
        path: path.display().to_string(),
        reason: err.to_string(),
    })
}

pub fn load_matrix_file_with_fallback(path: &Path) -> MatrixLoadOutcome {
    if !path.exists() {
        return MatrixLoadOutcome {
            matrix: KeymapMatrix::from_preset(MatrixPresetId::Standard),
            status: MatrixLoadStatus::MissingUsedDefault,
            warning_zh: None,
        };
    }

    match fs::read_to_string(path) {
        Ok(raw) => decode_matrix_patch_json_with_fallback(&raw),
        Err(err) => MatrixLoadOutcome {
            matrix: KeymapMatrix::from_preset(MatrixPresetId::Standard),
            status: MatrixLoadStatus::CorruptedFellBack,
            warning_zh: Some(format!(
                "读取快捷键配置文件失败，已安全回退至标准默认方案：{err}"
            )),
        },
    }
}

fn fnv1a_64_hex(bytes: &[u8]) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}")
}
