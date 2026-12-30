use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::autosave::fnv1a_64;
use crate::id::TrackId;
use crate::model::Project;

use super::alignment::MultitrackAlignConfig;
use super::error::VocalPitchBlobModelError;
use super::harmony::{
    HarmonyVoiceSlotConfig, default_harmony_voices, effective_voice_audible_in_slots,
};
use super::types::{
    MAX_ROOT_PC, SCALE_MASK_12_BITS, ScaleCorrectionMacro, VOCAL_HARMONY_VOICE_COUNT,
    VOCAL_PITCH_HARMONY_SCHEMA_KEY, VOCAL_PITCH_HARMONY_SCHEMA_VERSION, VocalPitchBlob,
};

const FINGERPRINT_DOMAIN_TAG: &[u8] = b"unbound-daw::vocal_pitch_harmony_v1";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VocalPitchHarmonyDocument {
    pub schema_version: u16,
    pub macro_ctrl: ScaleCorrectionMacro,
    pub voices: [HarmonyVoiceSlotConfig; VOCAL_HARMONY_VOICE_COUNT],
    pub blobs_by_track: BTreeMap<TrackId, Vec<VocalPitchBlob>>,
    pub align_cfg: MultitrackAlignConfig,
}

impl Default for VocalPitchHarmonyDocument {
    fn default() -> Self {
        Self {
            schema_version: VOCAL_PITCH_HARMONY_SCHEMA_VERSION,
            macro_ctrl: ScaleCorrectionMacro::default(),
            voices: default_harmony_voices(),
            blobs_by_track: BTreeMap::new(),
            align_cfg: MultitrackAlignConfig::default(),
        }
    }
}

impl VocalPitchHarmonyDocument {
    pub fn clamp_valid(&mut self) {
        self.macro_ctrl.clamp_valid();
        for voice in &mut self.voices {
            voice.clamp_valid();
        }
        for blobs in self.blobs_by_track.values_mut() {
            for blob in blobs.iter_mut() {
                blob.clamp_valid();
            }
        }
        self.align_cfg.clamp_valid();
    }

    pub fn validate(&self) -> Result<(), VocalPitchBlobModelError> {
        if self.schema_version != VOCAL_PITCH_HARMONY_SCHEMA_VERSION {
            return Err(VocalPitchBlobModelError::UnsupportedVersion {
                found: self.schema_version,
                expected: VOCAL_PITCH_HARMONY_SCHEMA_VERSION,
            });
        }
        if self.macro_ctrl.root_pc > MAX_ROOT_PC {
            return Err(VocalPitchBlobModelError::OutOfRange {
                field: "root_pc",
                value: i64::from(self.macro_ctrl.root_pc),
                min: 0,
                max: i64::from(MAX_ROOT_PC),
            });
        }
        if self.macro_ctrl.scale_mask_12 == 0
            || (self.macro_ctrl.scale_mask_12 & !SCALE_MASK_12_BITS) != 0
        {
            return Err(VocalPitchBlobModelError::InvalidScaleMask {
                mask: self.macro_ctrl.scale_mask_12,
            });
        }
        let mut seen_blob_ids = BTreeSet::new();
        for blobs in self.blobs_by_track.values() {
            for blob in blobs {
                if !seen_blob_ids.insert(blob.blob_id) {
                    return Err(VocalPitchBlobModelError::DuplicateBlobId {
                        blob_id: blob.blob_id,
                    });
                }
                if blob.end_frame.get() < blob.start_frame.get() {
                    return Err(VocalPitchBlobModelError::InvalidFrameRange {
                        blob_id: blob.blob_id,
                        start_frame: blob.start_frame.get(),
                        end_frame: blob.end_frame.get(),
                    });
                }
                let duration = blob.end_frame.get() - blob.start_frame.get();
                let split_total = u64::from(blob.breath_sibilance_split.leading_unvoiced_frames)
                    + u64::from(blob.breath_sibilance_split.trailing_breath_frames);
                if split_total > duration {
                    return Err(VocalPitchBlobModelError::InvalidBreathMask {
                        blob_id: blob.blob_id,
                        leading: blob.breath_sibilance_split.leading_unvoiced_frames,
                        trailing: blob.breath_sibilance_split.trailing_breath_frames,
                        duration,
                    });
                }
            }
        }
        self.align_cfg.validate()?;
        Ok(())
    }

    pub fn effective_voice_audible(&self, voice_idx: usize) -> bool {
        effective_voice_audible_in_slots(&self.voices, voice_idx)
    }

    pub fn canonical_fingerprint(&self) -> u64 {
        let mut buf = Vec::with_capacity(256);
        buf.extend_from_slice(FINGERPRINT_DOMAIN_TAG);
        buf.extend_from_slice(&self.schema_version.to_le_bytes());

        buf.push(self.macro_ctrl.root_pc);
        buf.extend_from_slice(&self.macro_ctrl.scale_mask_12.to_le_bytes());
        buf.extend_from_slice(&self.macro_ctrl.correction_strength_q12.to_le_bytes());
        buf.extend_from_slice(&self.macro_ctrl.retune_speed_ms.to_le_bytes());
        buf.extend_from_slice(&self.macro_ctrl.vibrato_preserve_q12.to_le_bytes());
        buf.extend_from_slice(&self.macro_ctrl.natural_drift_q12.to_le_bytes());
        buf.extend_from_slice(&self.macro_ctrl.sibilance_sensitivity_q12.to_le_bytes());

        for voice in &self.voices {
            buf.push(u8::from(voice.enabled));
            buf.push(voice.role.discriminant_u8());
            buf.extend_from_slice(&voice.interval_semitones.to_le_bytes());
            buf.extend_from_slice(&voice.scale_degree_offset.to_le_bytes());
            buf.extend_from_slice(&voice.formant_shift_cents.to_le_bytes());
            buf.extend_from_slice(&voice.gain_db_q8.to_le_bytes());
            buf.extend_from_slice(&voice.pan_q12.to_le_bytes());
            buf.extend_from_slice(&voice.micro_delay_ms_q4.to_le_bytes());
            buf.push(u8::from(voice.mute));
            buf.push(u8::from(voice.solo));
        }

        buf.extend_from_slice(&(self.blobs_by_track.len() as u64).to_le_bytes());
        for (track_id, blobs) in &self.blobs_by_track {
            buf.extend_from_slice(&track_id.get().to_le_bytes());
            buf.extend_from_slice(&(blobs.len() as u64).to_le_bytes());
            for blob in blobs {
                buf.extend_from_slice(&blob.blob_id.to_le_bytes());
                buf.extend_from_slice(&blob.track_id.get().to_le_bytes());
                buf.extend_from_slice(&blob.start_frame.get().to_le_bytes());
                buf.extend_from_slice(&blob.end_frame.get().to_le_bytes());
                buf.extend_from_slice(&blob.detected_midi_cents.to_le_bytes());
                buf.extend_from_slice(&blob.target_midi_cents.to_le_bytes());
                buf.extend_from_slice(&blob.pitch_drift_cents.to_le_bytes());
                buf.extend_from_slice(&blob.vibrato_depth_pct.to_le_bytes());
                buf.extend_from_slice(&blob.vibrato_rate_mhz.to_le_bytes());
                buf.extend_from_slice(&blob.formant_shift_cents.to_le_bytes());
                buf.extend_from_slice(&blob.gain_db_q8.to_le_bytes());
                buf.extend_from_slice(
                    &blob
                        .breath_sibilance_split
                        .leading_unvoiced_frames
                        .to_le_bytes(),
                );
                buf.extend_from_slice(
                    &blob
                        .breath_sibilance_split
                        .trailing_breath_frames
                        .to_le_bytes(),
                );
                buf.push(blob.breath_sibilance_split.passthrough_weight_u8);
                buf.push(u8::from(blob.locked));
            }
        }

        match self.align_cfg.guide_track_id {
            Some(track_id) => {
                buf.push(1);
                buf.extend_from_slice(&track_id.get().to_le_bytes());
            }
            None => {
                buf.push(0);
            }
        }
        buf.extend_from_slice(&(self.align_cfg.follow_track_ids.len() as u64).to_le_bytes());
        for track_id in &self.align_cfg.follow_track_ids {
            buf.extend_from_slice(&track_id.get().to_le_bytes());
        }
        buf.extend_from_slice(&self.align_cfg.time_tightness_q12.to_le_bytes());
        buf.extend_from_slice(&self.align_cfg.pitch_tightness_q12.to_le_bytes());
        buf.extend_from_slice(&self.align_cfg.max_warp_ms.to_le_bytes());
        buf.extend_from_slice(&(self.align_cfg.warp_anchors_by_track.len() as u64).to_le_bytes());
        for (track_id, anchors) in &self.align_cfg.warp_anchors_by_track {
            buf.extend_from_slice(&track_id.get().to_le_bytes());
            buf.extend_from_slice(&(anchors.len() as u64).to_le_bytes());
            for anchor in anchors {
                buf.extend_from_slice(&anchor.source_frame.get().to_le_bytes());
                buf.extend_from_slice(&anchor.target_frame.get().to_le_bytes());
                buf.extend_from_slice(&anchor.pitch_offset_cents.to_le_bytes());
            }
        }

        fnv1a_64(&buf)
    }

    pub fn encode_json(&self) -> Result<String, VocalPitchBlobModelError> {
        self.validate()?;
        serde_json::to_string(self).map_err(|err| VocalPitchBlobModelError::InvalidJson {
            reason: err.to_string(),
        })
    }

    pub fn decode_json(raw: &str) -> Result<Self, VocalPitchBlobModelError> {
        let value: serde_json::Value =
            serde_json::from_str(raw).map_err(|err| VocalPitchBlobModelError::InvalidJson {
                reason: err.to_string(),
            })?;
        decode_document_value(&value)
    }

    pub fn save_to_project(&self, project: &mut Project) -> Result<(), VocalPitchBlobModelError> {
        self.validate()?;
        let value =
            serde_json::to_value(self).map_err(|err| VocalPitchBlobModelError::InvalidJson {
                reason: err.to_string(),
            })?;
        project
            .extra_fields
            .insert(VOCAL_PITCH_HARMONY_SCHEMA_KEY.to_string(), value);
        Ok(())
    }

    pub fn load_from_project(project: &Project) -> Result<Option<Self>, VocalPitchBlobModelError> {
        load_from_project(project)
    }
}

fn decode_document_value(
    value: &serde_json::Value,
) -> Result<VocalPitchHarmonyDocument, VocalPitchBlobModelError> {
    if let Some(version_num) = value
        .get("schema_version")
        .and_then(serde_json::Value::as_u64)
        && version_num != u64::from(VOCAL_PITCH_HARMONY_SCHEMA_VERSION)
    {
        return Err(VocalPitchBlobModelError::UnsupportedVersion {
            found: version_num.min(u64::from(u16::MAX)) as u16,
            expected: VOCAL_PITCH_HARMONY_SCHEMA_VERSION,
        });
    }
    let doc: VocalPitchHarmonyDocument = serde_json::from_value(value.clone()).map_err(|err| {
        VocalPitchBlobModelError::InvalidJson {
            reason: err.to_string(),
        }
    })?;
    doc.validate()?;
    Ok(doc)
}

pub fn load_from_project(
    project: &Project,
) -> Result<Option<VocalPitchHarmonyDocument>, VocalPitchBlobModelError> {
    let Some(raw_value) = project.extra_fields.get(VOCAL_PITCH_HARMONY_SCHEMA_KEY) else {
        return Ok(None);
    };
    decode_document_value(raw_value).map(Some)
}
