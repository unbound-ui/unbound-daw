use std::collections::BTreeMap;

use crate::autosave::fnv1a_64;
use crate::model::Project;

use super::error::FmAdditiveModelError;
use super::mseg::MsegTarget;
use super::patch::FmAdditivePatch;
use super::{FM_ADDITIVE_EXTRA_KEY, FM_ADDITIVE_SCHEMA_VERSION, canonical_zero};

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FmAdditiveProjectState {
    pub schema_version: u32,
    pub track_patches: BTreeMap<u64, FmAdditivePatch>,
    pub checksum_fnv1a64: u64,
}

impl Default for FmAdditiveProjectState {
    fn default() -> Self {
        let mut state = Self {
            schema_version: FM_ADDITIVE_SCHEMA_VERSION,
            track_patches: BTreeMap::new(),
            checksum_fnv1a64: 0,
        };
        state.checksum_fnv1a64 = state.compute_checksum();
        state
    }
}

impl FmAdditiveProjectState {
    pub fn new(track_patches: BTreeMap<u64, FmAdditivePatch>) -> Self {
        let mut state = Self {
            schema_version: FM_ADDITIVE_SCHEMA_VERSION,
            track_patches,
            checksum_fnv1a64: 0,
        };
        state.sanitize();
        state
    }

    pub fn sanitize(&mut self) {
        self.schema_version = FM_ADDITIVE_SCHEMA_VERSION;
        for patch in self.track_patches.values_mut() {
            patch.sanitize();
        }
        self.checksum_fnv1a64 = self.compute_checksum();
    }

    pub fn validate(&self) -> Result<(), FmAdditiveModelError> {
        if self.schema_version != FM_ADDITIVE_SCHEMA_VERSION {
            return Err(FmAdditiveModelError::UnsupportedSchemaVersion {
                found: self.schema_version,
                expected: FM_ADDITIVE_SCHEMA_VERSION,
            });
        }
        for patch in self.track_patches.values() {
            patch.validate()?;
        }
        let expected = self.compute_checksum();
        if self.checksum_fnv1a64 != expected {
            return Err(FmAdditiveModelError::ChecksumMismatch {
                expected,
                found: self.checksum_fnv1a64,
            });
        }
        Ok(())
    }

    pub fn compute_checksum(&self) -> u64 {
        let mut buf = Vec::with_capacity(512 + self.track_patches.len() * 2048);
        push_u32(&mut buf, self.schema_version);
        push_u64(&mut buf, self.track_patches.len() as u64);
        for (&track_id, patch) in &self.track_patches {
            push_u64(&mut buf, track_id);
            encode_patch_bytes(&mut buf, patch);
        }
        fnv1a_64(&buf)
    }

    pub fn save_to_project(&self, project: &mut Project) -> Result<(), FmAdditiveModelError> {
        if self.schema_version != FM_ADDITIVE_SCHEMA_VERSION {
            return Err(FmAdditiveModelError::UnsupportedSchemaVersion {
                found: self.schema_version,
                expected: FM_ADDITIVE_SCHEMA_VERSION,
            });
        }
        let mut normalized = self.clone();
        normalized.sanitize();
        normalized.validate()?;
        let value = serde_json::to_value(&normalized)
            .map_err(|err| FmAdditiveModelError::InvalidJson(err.to_string()))?;
        project
            .extra_fields
            .insert(FM_ADDITIVE_EXTRA_KEY.to_owned(), value);
        Ok(())
    }

    pub fn load_from_project(project: &Project) -> Result<Option<Self>, FmAdditiveModelError> {
        let Some(raw) = project.extra_fields.get(FM_ADDITIVE_EXTRA_KEY) else {
            return Ok(None);
        };
        if let Some(version_u64) = raw
            .get("schema_version")
            .and_then(serde_json::Value::as_u64)
        {
            let found = u32::try_from(version_u64).unwrap_or(u32::MAX);
            if found != FM_ADDITIVE_SCHEMA_VERSION {
                return Err(FmAdditiveModelError::UnsupportedSchemaVersion {
                    found,
                    expected: FM_ADDITIVE_SCHEMA_VERSION,
                });
            }
        }
        let state: Self = serde_json::from_value(raw.clone())
            .map_err(|err| FmAdditiveModelError::InvalidJson(err.to_string()))?;
        if state.schema_version != FM_ADDITIVE_SCHEMA_VERSION {
            return Err(FmAdditiveModelError::UnsupportedSchemaVersion {
                found: state.schema_version,
                expected: FM_ADDITIVE_SCHEMA_VERSION,
            });
        }
        let expected = state.compute_checksum();
        if state.checksum_fnv1a64 != expected {
            return Err(FmAdditiveModelError::ChecksumMismatch {
                expected,
                found: state.checksum_fnv1a64,
            });
        }
        state.validate()?;
        Ok(Some(state))
    }
}

pub fn load_from_project(
    project: &Project,
) -> Result<Option<FmAdditiveProjectState>, FmAdditiveModelError> {
    FmAdditiveProjectState::load_from_project(project)
}

fn push_u8(buf: &mut Vec<u8>, v: u8) {
    buf.push(v);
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

fn encode_patch_bytes(buf: &mut Vec<u8>, patch: &FmAdditivePatch) {
    push_u32(buf, patch.schema_version);
    push_str(buf, &patch.patch_id);
    push_str(buf, &patch.patch_name);
    push_str(buf, &patch.category);
    push_u8(buf, patch.oversample.discriminant_u8());
    push_u8(buf, patch.polyphony_limit);
    push_f32(buf, patch.master_gain_db);
    for op in &patch.operators {
        push_bool(buf, op.enabled);
        push_u8(buf, op.waveform.discriminant_u8());
        push_u8(buf, op.mod_mode.discriminant_u8());
        push_u8(buf, op.freq_mode.discriminant_u8());
        push_f32(buf, op.ratio);
        push_f32(buf, op.fixed_hz);
        push_f32(buf, op.detune_cents);
        push_f32(buf, op.phase_offset_norm);
        push_f32(buf, op.output_level);
        push_f32(buf, op.pan);
        push_f32(buf, op.self_feedback);
        push_f32(buf, op.feedback_damping);
        push_f32(buf, op.velocity_sensitivity);
        push_f32(buf, op.key_tracking);
    }
    for row in &patch.matrix.mod_depths {
        for &depth in row {
            push_f32(buf, depth);
        }
    }
    for &mix in &patch.matrix.carrier_mix {
        push_f32(buf, mix);
    }
    push_bool(buf, patch.additive.enabled);
    push_f32(buf, patch.additive.mix_level);
    for &amp in &patch.additive.amplitudes {
        push_f32(buf, amp);
    }
    for &phase in &patch.additive.phases_norm {
        push_f32(buf, phase);
    }
    push_f32(buf, patch.additive.prism_amount);
    push_f32(buf, patch.additive.inharmonicity);
    push_f32(buf, patch.additive.formant_shift_semitones);
    push_f32(buf, patch.additive.formant_q);
    push_f32(buf, patch.additive.tilt_db_per_oct);
    push_f32(buf, patch.additive.odd_even_balance);
    for ch in &patch.mseg_channels {
        push_bool(buf, ch.enabled);
        push_u8(buf, ch.loop_mode.discriminant_u8());
        push_bool(buf, ch.tempo_sync);
        push_u8(buf, ch.point_count);
        push_u8(buf, ch.loop_start_idx);
        push_u8(buf, ch.loop_end_idx);
        push_u8(buf, ch.release_idx);
        for pt in &ch.points {
            push_f32(buf, pt.time_sec);
            push_f32(buf, pt.level);
            push_f32(buf, pt.tension);
        }
        encode_mseg_target(buf, ch.target);
        push_f32(buf, ch.depth);
    }
    push_f32(buf, patch.morph_position);
}

fn encode_mseg_target(buf: &mut Vec<u8>, target: MsegTarget) {
    match target {
        MsegTarget::OperatorLevel(idx) => {
            push_u8(buf, 0);
            push_u8(buf, idx);
        }
        MsegTarget::OperatorPitch(idx) => {
            push_u8(buf, 1);
            push_u8(buf, idx);
        }
        MsegTarget::MatrixDepth { src, dst } => {
            push_u8(buf, 2);
            push_u8(buf, src);
            push_u8(buf, dst);
        }
        MsegTarget::AdditiveMix => push_u8(buf, 3),
        MsegTarget::HarmonicPrism => push_u8(buf, 4),
        MsegTarget::FormantShift => push_u8(buf, 5),
        MsegTarget::MasterGain => push_u8(buf, 6),
    }
}
