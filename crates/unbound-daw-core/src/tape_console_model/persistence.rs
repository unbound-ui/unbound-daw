use crate::autosave::fnv1a_64;
use crate::model::Project;

use super::{TapeConsoleModelError, TapeConsoleStudioState, normalize_signed_zero};

pub const TAPE_CONSOLE_STUDIO_EXTENSION_KEY: &str = "tape_console_studio_v1";
pub const TAPE_CONSOLE_STUDIO_SCHEMA_VERSION: u32 = 1;

fn push_u8(buf: &mut Vec<u8>, value: u8) {
    buf.push(value);
}

fn push_bool(buf: &mut Vec<u8>, value: bool) {
    buf.push(u8::from(value));
}

fn push_u32(buf: &mut Vec<u8>, value: u32) {
    buf.extend_from_slice(&value.to_le_bytes());
}

fn push_f32(buf: &mut Vec<u8>, value: f32) {
    let normalized = if value.is_finite() {
        normalize_signed_zero(value)
    } else {
        0.0
    };
    buf.extend_from_slice(&normalized.to_bits().to_le_bytes());
}

fn push_str(buf: &mut Vec<u8>, value: &str) {
    push_u32(buf, value.len() as u32);
    buf.extend_from_slice(value.as_bytes());
}

fn push_opt_u8(buf: &mut Vec<u8>, value: Option<u8>) {
    match value {
        Some(tag) => {
            buf.push(1);
            buf.push(tag);
        }
        None => {
            buf.push(0);
        }
    }
}

impl TapeConsoleStudioState {
    #[must_use]
    pub fn compute_deterministic_digest(&self) -> u64 {
        let mut bytes = Vec::with_capacity(512);
        push_str(&mut bytes, TAPE_CONSOLE_STUDIO_EXTENSION_KEY);
        push_u32(&mut bytes, self.schema_version);
        push_u8(&mut bytes, self.tape_formula.tag());
        push_u8(&mut bytes, self.tape_speed.tag());
        push_f32(&mut bytes, self.bias_calibration.bias_trim_db);
        push_f32(&mut bytes, self.bias_calibration.head_gap_um);
        push_u8(&mut bytes, self.bias_calibration.calibration_eq_curve.tag());
        push_u8(&mut bytes, self.console_topology.tag());
        push_f32(&mut bytes, self.drive_db);
        push_f32(&mut bytes, self.output_trim_db);
        push_f32(&mut bytes, self.crosstalk_amount);
        push_bool(&mut bytes, self.noise_enabled);
        push_f32(&mut bytes, self.wow_flutter_amount);
        push_bool(&mut bytes, self.bypass);

        for (slot_idx, group) in self.groups.iter().enumerate() {
            push_u32(&mut bytes, slot_idx as u32);
            push_bool(&mut bytes, group.enabled);
            push_str(&mut bytes, &group.label_zh);
            push_opt_u8(&mut bytes, group.linked_tape_formula.map(|v| v.tag()));
            push_opt_u8(&mut bytes, group.linked_speed.map(|v| v.tag()));
            push_opt_u8(&mut bytes, group.linked_topology.map(|v| v.tag()));
            push_f32(&mut bytes, group.drive_trim_db);
            push_f32(&mut bytes, group.crosstalk_amount);
            push_bool(&mut bytes, group.noise_enabled);
            push_u32(&mut bytes, group.member_tracks.len() as u32);
            for track_id in &group.member_tracks {
                push_u32(&mut bytes, *track_id);
            }
        }

        push_u32(&mut bytes, self.track_overrides.len() as u32);
        for (track_id, override_cfg) in &self.track_overrides {
            push_u32(&mut bytes, *track_id);
            push_u8(&mut bytes, override_cfg.tape_formula.tag());
            push_u8(&mut bytes, override_cfg.tape_speed.tag());
            push_u8(&mut bytes, override_cfg.console_topology.tag());
            push_f32(&mut bytes, override_cfg.drive_trim_db);
            push_f32(&mut bytes, override_cfg.crosstalk_amount);
            push_bool(&mut bytes, override_cfg.noise_enabled);
        }

        fnv1a_64(&bytes)
    }

    pub fn to_extra_field_value(&self) -> Result<serde_json::Value, TapeConsoleModelError> {
        let clean = self.sanitized();
        clean.validate()?;
        serde_json::to_value(&clean).map_err(|err| TapeConsoleModelError::Serialization {
            message: err.to_string(),
        })
    }

    pub fn from_extra_field_value(
        value: &serde_json::Value,
    ) -> Result<Self, TapeConsoleModelError> {
        let version = value
            .get("schema_version")
            .and_then(serde_json::Value::as_u64)
            .ok_or(TapeConsoleModelError::MissingSchemaVersion)?;
        let version_u32 = u32::try_from(version).map_err(|_| {
            TapeConsoleModelError::UnsupportedSchemaVersion {
                found: u32::MAX,
                max_supported: TAPE_CONSOLE_STUDIO_SCHEMA_VERSION,
            }
        })?;
        if version_u32 == 0 || version_u32 > TAPE_CONSOLE_STUDIO_SCHEMA_VERSION {
            return Err(TapeConsoleModelError::UnsupportedSchemaVersion {
                found: version_u32,
                max_supported: TAPE_CONSOLE_STUDIO_SCHEMA_VERSION,
            });
        }

        let parsed: Self = serde_json::from_value(value.clone()).map_err(|err| {
            TapeConsoleModelError::Deserialization {
                message: err.to_string(),
            }
        })?;
        let clean = parsed.sanitized();
        clean.validate()?;
        Ok(clean)
    }
}

pub fn save_tape_console_to_project(
    project: &mut Project,
    state: &TapeConsoleStudioState,
) -> Result<(), TapeConsoleModelError> {
    let value = state.to_extra_field_value()?;
    project
        .extra_fields
        .insert(TAPE_CONSOLE_STUDIO_EXTENSION_KEY.to_owned(), value);
    Ok(())
}

pub fn load_tape_console_from_project(
    project: &Project,
) -> Result<Option<TapeConsoleStudioState>, TapeConsoleModelError> {
    let Some(value) = project.extra_fields.get(TAPE_CONSOLE_STUDIO_EXTENSION_KEY) else {
        return Ok(None);
    };
    TapeConsoleStudioState::from_extra_field_value(value).map(Some)
}
