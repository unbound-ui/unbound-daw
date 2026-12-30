use std::collections::BTreeMap;

use crate::autosave::fnv1a_64;
use crate::model::Project;

use super::error::ModFxModelError;
use super::patch::ModFxStudioPatch;
use super::{MODFX_EXTENSION_KEY, MODFX_SCHEMA_VERSION, canonical_zero};

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ModFxProjectState {
    pub schema_version: u32,
    pub active_slot_b: bool,
    pub slot_a: ModFxStudioPatch,
    pub slot_b: ModFxStudioPatch,
    pub track_patches: BTreeMap<u64, ModFxStudioPatch>,
    pub checksum_fnv1a64: u64,
}

impl Default for ModFxProjectState {
    fn default() -> Self {
        let mut state = Self {
            schema_version: MODFX_SCHEMA_VERSION,
            active_slot_b: false,
            slot_a: ModFxStudioPatch::default(),
            slot_b: ModFxStudioPatch::default(),
            track_patches: BTreeMap::new(),
            checksum_fnv1a64: 0,
        };
        state.checksum_fnv1a64 = state.compute_checksum();
        state
    }
}

impl ModFxProjectState {
    pub fn new(
        active_slot_b: bool,
        slot_a: ModFxStudioPatch,
        slot_b: ModFxStudioPatch,
        track_patches: BTreeMap<u64, ModFxStudioPatch>,
    ) -> Self {
        let mut state = Self {
            schema_version: MODFX_SCHEMA_VERSION,
            active_slot_b,
            slot_a,
            slot_b,
            track_patches,
            checksum_fnv1a64: 0,
        };
        state.sanitize();
        state
    }

    pub fn sanitize(&mut self) {
        self.schema_version = MODFX_SCHEMA_VERSION;
        self.slot_a.sanitize();
        self.slot_b.sanitize();
        for patch in self.track_patches.values_mut() {
            patch.sanitize();
        }
        self.checksum_fnv1a64 = self.compute_checksum();
    }

    pub fn validate(&self) -> Result<(), ModFxModelError> {
        if self.schema_version != MODFX_SCHEMA_VERSION {
            return Err(ModFxModelError::UnsupportedSchemaVersion {
                found: self.schema_version,
                expected: MODFX_SCHEMA_VERSION,
            });
        }
        self.slot_a.validate()?;
        self.slot_b.validate()?;
        for patch in self.track_patches.values() {
            patch.validate()?;
        }
        let expected = self.compute_checksum();
        if self.checksum_fnv1a64 != expected {
            return Err(ModFxModelError::ChecksumMismatch {
                expected,
                found: self.checksum_fnv1a64,
            });
        }
        Ok(())
    }

    pub fn compute_checksum(&self) -> u64 {
        let mut buf = Vec::with_capacity(1024 + (self.track_patches.len() + 2) * 1024);
        push_u32(&mut buf, self.schema_version);
        push_bool(&mut buf, self.active_slot_b);
        encode_patch_bytes(&mut buf, &self.slot_a);
        encode_patch_bytes(&mut buf, &self.slot_b);
        push_u64(&mut buf, self.track_patches.len() as u64);
        for (&track_id, patch) in &self.track_patches {
            push_u64(&mut buf, track_id);
            encode_patch_bytes(&mut buf, patch);
        }
        fnv1a_64(&buf)
    }

    pub fn save_to_project(&self, project: &mut Project) -> Result<(), ModFxModelError> {
        if self.schema_version != MODFX_SCHEMA_VERSION {
            return Err(ModFxModelError::UnsupportedSchemaVersion {
                found: self.schema_version,
                expected: MODFX_SCHEMA_VERSION,
            });
        }
        let mut normalized = self.clone();
        normalized.sanitize();
        normalized.validate()?;
        let value = serde_json::to_value(&normalized)
            .map_err(|err| ModFxModelError::InvalidJson(err.to_string()))?;
        project
            .extra_fields
            .insert(MODFX_EXTENSION_KEY.to_owned(), value);
        Ok(())
    }

    pub fn load_from_project(project: &Project) -> Result<Option<Self>, ModFxModelError> {
        let Some(raw) = project.extra_fields.get(MODFX_EXTENSION_KEY) else {
            return Ok(None);
        };
        if let Some(version_u64) = raw
            .get("schema_version")
            .and_then(serde_json::Value::as_u64)
        {
            let found = u32::try_from(version_u64).unwrap_or(u32::MAX);
            if found != MODFX_SCHEMA_VERSION {
                return Err(ModFxModelError::UnsupportedSchemaVersion {
                    found,
                    expected: MODFX_SCHEMA_VERSION,
                });
            }
        }
        let state: Self = serde_json::from_value(raw.clone())
            .map_err(|err| ModFxModelError::InvalidJson(err.to_string()))?;
        if state.schema_version != MODFX_SCHEMA_VERSION {
            return Err(ModFxModelError::UnsupportedSchemaVersion {
                found: state.schema_version,
                expected: MODFX_SCHEMA_VERSION,
            });
        }
        let expected = state.compute_checksum();
        if state.checksum_fnv1a64 != expected {
            return Err(ModFxModelError::ChecksumMismatch {
                expected,
                found: state.checksum_fnv1a64,
            });
        }
        state.validate()?;
        Ok(Some(state))
    }
}

pub fn save_to_project(
    state: &ModFxProjectState,
    project: &mut Project,
) -> Result<(), ModFxModelError> {
    state.save_to_project(project)
}

pub fn load_from_project(project: &Project) -> Result<Option<ModFxProjectState>, ModFxModelError> {
    ModFxProjectState::load_from_project(project)
}

fn push_u8(buf: &mut Vec<u8>, v: u8) {
    buf.push(v);
}

fn push_u16(buf: &mut Vec<u8>, v: u16) {
    buf.extend_from_slice(&v.to_le_bytes());
}

fn push_bool(buf: &mut Vec<u8>, v: bool) {
    buf.push(u8::from(v));
}

fn push_u32(buf: &mut Vec<u8>, v: u32) {
    buf.extend_from_slice(&v.to_le_bytes());
}

fn push_u64(buf: &mut Vec<u8>, v: u64) {
    buf.extend_from_slice(&v.to_le_bytes());
}

fn push_f32(buf: &mut Vec<u8>, v: f32) {
    let canonical = if v.is_nan() {
        0.0_f32
    } else {
        canonical_zero(v)
    };
    buf.extend_from_slice(&canonical.to_le_bytes());
}

fn push_str(buf: &mut Vec<u8>, s: &str) {
    push_u64(buf, s.len() as u64);
    buf.extend_from_slice(s.as_bytes());
}

fn encode_patch_bytes(buf: &mut Vec<u8>, patch: &ModFxStudioPatch) {
    push_u32(buf, patch.schema_version);
    push_str(buf, &patch.patch_id);
    push_str(buf, &patch.patch_name_zh);
    push_str(buf, &patch.category_zh);
    push_u8(buf, patch.interp_mode.discriminant_u8());
    for tap in &patch.taps {
        push_u8(buf, tap.tap_index);
        push_bool(buf, tap.enabled);
        push_u8(buf, tap.time_mode.discriminant_u8());
        push_f32(buf, tap.delay_ms);
        push_u8(buf, tap.sync_division.discriminant_u8());
        push_f32(buf, tap.groove_offset_pct);
        push_f32(buf, tap.gain_db);
        push_f32(buf, tap.pan);
        push_bool(buf, tap.invert_polarity);
        push_f32(buf, tap.feedback_send);
        push_f32(buf, tap.high_cut_hz);
        push_f32(buf, tap.low_cut_hz);
    }
    push_u8(buf, patch.feedback.topology.discriminant_u8());
    push_f32(buf, patch.feedback.matrix_ll);
    push_f32(buf, patch.feedback.matrix_lr);
    push_f32(buf, patch.feedback.matrix_rl);
    push_f32(buf, patch.feedback.matrix_rr);
    push_f32(buf, patch.feedback.feedback_high_cut_hz);
    push_f32(buf, patch.feedback.feedback_low_cut_hz);
    push_f32(buf, patch.feedback.feedback_resonance_q);
    push_f32(buf, patch.feedback.diffusion_amount);
    push_f32(buf, patch.feedback.diffusion_size_ms);

    push_u8(buf, patch.color.mode.discriminant_u8());
    push_f32(buf, patch.color.drive_db);
    push_u16(buf, patch.color.bbd_stages);
    push_f32(buf, patch.color.tape_wow_depth);
    push_f32(buf, patch.color.tape_flutter_depth);
    push_f32(buf, patch.color.tape_age_damping);
    push_f32(buf, patch.color.noise_floor_db);

    for stage in &patch.mod_stages {
        push_bool(buf, stage.enabled);
        push_u8(buf, stage.kind.discriminant_u8());
        push_u8(buf, stage.insertion.discriminant_u8());
        push_u8(buf, stage.lfo_waveform.discriminant_u8());
        push_bool(buf, stage.tempo_sync);
        push_f32(buf, stage.rate_hz);
        push_u8(buf, stage.sync_division.discriminant_u8());
        push_f32(buf, stage.depth);
        push_f32(buf, stage.feedback);
        push_f32(buf, stage.stereo_phase_deg);
        push_u8(buf, stage.phaser_stages);
        push_u8(buf, stage.chorus_voices);
        push_f32(buf, stage.dimension_cross_mix);
        push_bool(buf, stage.thru_zero_flange);
        push_f32(buf, stage.mix);
    }

    push_bool(buf, patch.ducking.enabled);
    push_bool(buf, patch.ducking.use_external_sidechain);
    push_f32(buf, patch.ducking.threshold_db);
    push_f32(buf, patch.ducking.ratio);
    push_f32(buf, patch.ducking.max_depth_db);
    push_f32(buf, patch.ducking.attack_ms);
    push_f32(buf, patch.ducking.release_ms);
    push_f32(buf, patch.ducking.sidechain_hpf_hz);

    push_f32(buf, patch.stereo_width);
    push_f32(buf, patch.dry_wet_mix);
    push_f32(buf, patch.output_trim_db);
}
