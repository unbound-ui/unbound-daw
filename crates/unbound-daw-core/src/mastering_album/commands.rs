use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::model::Project;

use super::metadata_codes::{validate_album_isrc_uniqueness, validate_isrc, validate_upc_ean};
use super::qc_report::AlbumComplianceReport;
use super::timeline::compute_album_layout;
use super::types::{
    AlbumMetadata, AlbumTrackEntry, CrossfadeCurveKind, DeliveryMedium,
    MASTERING_ALBUM_EXTENSION_KEY, MASTERING_ALBUM_SCHEMA_VERSION, MAX_ALBUM_TRACKS,
    MasteringAlbumError, MasteringAlbumProjectState, PqMarker, PqMarkerKind, validate_sample_rate,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum MasteringAlbumCommand {
    SetDeliveryMedium {
        medium: DeliveryMedium,
    },
    SetSampleRate {
        sample_rate_hz: u32,
    },
    UpdateAlbumMetadata {
        metadata: AlbumMetadata,
    },
    AddTrack {
        track: AlbumTrackEntry,
        insert_index: Option<usize>,
    },
    RemoveTrack {
        slot_id: u64,
    },
    MoveTrack {
        from_index: usize,
        to_index: usize,
    },
    UpdateTrackMetadata {
        slot_id: u64,
        title: String,
        performer: String,
        songwriter: String,
        composer: String,
        arranger: String,
        message: String,
    },
    SetTrackIsrc {
        slot_id: u64,
        isrc: Option<String>,
    },
    SetTrackTrim {
        slot_id: u64,
        trim_start_frames: u64,
        trim_end_frames: u64,
        trim_gain_db: f64,
    },
    SetTrackGapOrCrossfade {
        slot_id: u64,
        pre_gap_frames: u64,
        crossfade_overlap_frames: u64,
        crossfade_curve: CrossfadeCurveKind,
    },
    UpsertCustomPqMarker {
        marker: PqMarker,
    },
    RemoveCustomPqMarker {
        sample_frame: u64,
        track_number: u8,
        kind: PqMarkerKind,
    },
    SetComplianceReport {
        report: Option<AlbumComplianceReport>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MasteringAlbumUndoRecord {
    pub before: MasteringAlbumProjectState,
    pub after: MasteringAlbumProjectState,
}

pub fn apply_mastering_album_command(
    state: &mut MasteringAlbumProjectState,
    cmd: MasteringAlbumCommand,
) -> Result<MasteringAlbumUndoRecord, MasteringAlbumError> {
    let before = state.clone();
    let mut candidate = state.clone();

    match cmd {
        MasteringAlbumCommand::SetDeliveryMedium { medium } => {
            candidate.medium = medium;
        }
        MasteringAlbumCommand::SetSampleRate { sample_rate_hz } => {
            validate_sample_rate(sample_rate_hz)?;
            candidate.sample_rate_hz = sample_rate_hz;
        }
        MasteringAlbumCommand::UpdateAlbumMetadata { mut metadata } => {
            if let Some(raw_upc) = metadata.upc_ean.as_deref() {
                if raw_upc.trim().is_empty() {
                    metadata.upc_ean = None;
                } else {
                    metadata.upc_ean = Some(validate_upc_ean(raw_upc)?);
                }
            }
            candidate.metadata = metadata;
        }
        MasteringAlbumCommand::AddTrack {
            mut track,
            insert_index,
        } => {
            if candidate.tracks.len() >= MAX_ALBUM_TRACKS {
                return Err(MasteringAlbumError::TooManyTracks {
                    count: candidate.tracks.len() + 1,
                    max: MAX_ALBUM_TRACKS,
                });
            }
            if candidate.tracks.iter().any(|t| t.slot_id == track.slot_id) {
                return Err(MasteringAlbumError::DuplicateSlotId {
                    slot_id: track.slot_id,
                });
            }
            if let Some(raw_isrc) = track.isrc.as_deref() {
                if raw_isrc.trim().is_empty() {
                    track.isrc = None;
                } else {
                    track.isrc = Some(validate_isrc(raw_isrc)?);
                }
            }
            let idx = match insert_index {
                Some(i) if i <= candidate.tracks.len() => i,
                Some(i) => {
                    return Err(MasteringAlbumError::InvalidTrackIndex {
                        index: i,
                        len: candidate.tracks.len(),
                    });
                }
                None => candidate.tracks.len(),
            };
            candidate.tracks.insert(idx, track);
            renumber_tracks(&mut candidate.tracks);
            validate_album_isrc_uniqueness(&candidate.tracks)?;
            compute_album_layout(&candidate)?;
        }
        MasteringAlbumCommand::RemoveTrack { slot_id } => {
            let Some(pos) = candidate.tracks.iter().position(|t| t.slot_id == slot_id) else {
                return Err(MasteringAlbumError::TrackNotFound { slot_id });
            };
            candidate.tracks.remove(pos);
            renumber_tracks(&mut candidate.tracks);
            if !candidate.tracks.is_empty() {
                if candidate.tracks[0].crossfade_overlap_frames > 0 {
                    candidate.tracks[0].crossfade_overlap_frames = 0;
                }
                compute_album_layout(&candidate)?;
            }
        }
        MasteringAlbumCommand::MoveTrack {
            from_index,
            to_index,
        } => {
            let len = candidate.tracks.len();
            if from_index >= len {
                return Err(MasteringAlbumError::InvalidTrackIndex {
                    index: from_index,
                    len,
                });
            }
            if to_index >= len {
                return Err(MasteringAlbumError::InvalidTrackIndex {
                    index: to_index,
                    len,
                });
            }
            let entry = candidate.tracks.remove(from_index);
            candidate.tracks.insert(to_index, entry);
            renumber_tracks(&mut candidate.tracks);
            compute_album_layout(&candidate)?;
        }
        MasteringAlbumCommand::UpdateTrackMetadata {
            slot_id,
            title,
            performer,
            songwriter,
            composer,
            arranger,
            message,
        } => {
            let Some(track) = candidate.tracks.iter_mut().find(|t| t.slot_id == slot_id) else {
                return Err(MasteringAlbumError::TrackNotFound { slot_id });
            };
            track.title = title;
            track.performer = performer;
            track.songwriter = songwriter;
            track.composer = composer;
            track.arranger = arranger;
            track.message = message;
        }
        MasteringAlbumCommand::SetTrackIsrc { slot_id, isrc } => {
            let normalized = match isrc.as_deref() {
                Some(raw) if !raw.trim().is_empty() => Some(validate_isrc(raw)?),
                _ => None,
            };
            let Some(track) = candidate.tracks.iter_mut().find(|t| t.slot_id == slot_id) else {
                return Err(MasteringAlbumError::TrackNotFound { slot_id });
            };
            track.isrc = normalized;
            validate_album_isrc_uniqueness(&candidate.tracks)?;
        }
        MasteringAlbumCommand::SetTrackTrim {
            slot_id,
            trim_start_frames,
            trim_end_frames,
            trim_gain_db,
        } => {
            let Some(track) = candidate.tracks.iter_mut().find(|t| t.slot_id == slot_id) else {
                return Err(MasteringAlbumError::TrackNotFound { slot_id });
            };
            track.trim_start_frames = trim_start_frames;
            track.trim_end_frames = trim_end_frames;
            track.trim_gain_db = trim_gain_db;
            compute_album_layout(&candidate)?;
        }
        MasteringAlbumCommand::SetTrackGapOrCrossfade {
            slot_id,
            pre_gap_frames,
            crossfade_overlap_frames,
            crossfade_curve,
        } => {
            let Some(track) = candidate.tracks.iter_mut().find(|t| t.slot_id == slot_id) else {
                return Err(MasteringAlbumError::TrackNotFound { slot_id });
            };
            track.pre_gap_frames = pre_gap_frames;
            track.crossfade_overlap_frames = crossfade_overlap_frames;
            track.crossfade_curve = crossfade_curve;
            compute_album_layout(&candidate)?;
        }
        MasteringAlbumCommand::UpsertCustomPqMarker { marker } => {
            if let PqMarkerKind::SubIndex(sub) = marker.kind
                && !(2..=99).contains(&sub)
            {
                return Err(MasteringAlbumError::InvalidSubIndex {
                    track_number: marker.track_number,
                    index_number: sub,
                });
            }
            if let Some(existing) = candidate.custom_pq_markers.iter_mut().find(|m| {
                m.sample_frame == marker.sample_frame
                    && m.track_number == marker.track_number
                    && m.kind == marker.kind
            }) {
                *existing = marker;
            } else {
                candidate.custom_pq_markers.push(marker);
                candidate
                    .custom_pq_markers
                    .sort_by_key(|m| (m.sample_frame, m.track_number, m.index_number));
            }
        }
        MasteringAlbumCommand::RemoveCustomPqMarker {
            sample_frame,
            track_number,
            kind,
        } => {
            candidate.custom_pq_markers.retain(|m| {
                !(m.sample_frame == sample_frame
                    && m.track_number == track_number
                    && m.kind == kind)
            });
        }
        MasteringAlbumCommand::SetComplianceReport { report } => {
            candidate.last_qc_report = report;
        }
    }

    let after = candidate.clone();
    *state = candidate;
    Ok(MasteringAlbumUndoRecord { before, after })
}

pub fn undo_mastering_album_record(
    state: &mut MasteringAlbumProjectState,
    record: &MasteringAlbumUndoRecord,
) {
    *state = record.before.clone();
}

pub fn redo_mastering_album_record(
    state: &mut MasteringAlbumProjectState,
    record: &MasteringAlbumUndoRecord,
) {
    *state = record.after.clone();
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MasteringAlbumEnvelopeV1 {
    pub schema_version: u32,
    pub state: MasteringAlbumProjectState,
    #[serde(flatten)]
    pub unknown_fields: BTreeMap<String, serde_json::Value>,
}

impl Default for MasteringAlbumEnvelopeV1 {
    fn default() -> Self {
        Self {
            schema_version: MASTERING_ALBUM_SCHEMA_VERSION,
            state: MasteringAlbumProjectState::default(),
            unknown_fields: BTreeMap::new(),
        }
    }
}

pub fn load_project_mastering_album(
    project: &Project,
) -> Result<MasteringAlbumProjectState, MasteringAlbumError> {
    let Some(raw) = project.extra_fields.get(MASTERING_ALBUM_EXTENSION_KEY) else {
        return Ok(MasteringAlbumProjectState::default());
    };
    let envelope: MasteringAlbumEnvelopeV1 =
        serde_json::from_value(raw.clone()).map_err(|err| {
            MasteringAlbumError::DeserializationError {
                reason: err.to_string(),
            }
        })?;
    if envelope.schema_version == 0 || envelope.schema_version > MASTERING_ALBUM_SCHEMA_VERSION {
        return Err(MasteringAlbumError::UnsupportedSchemaVersion {
            found: envelope.schema_version,
            supported: MASTERING_ALBUM_SCHEMA_VERSION,
        });
    }
    validate_sample_rate(envelope.state.sample_rate_hz)?;
    Ok(envelope.state)
}

pub fn store_project_mastering_album(
    project: &mut Project,
    state: &MasteringAlbumProjectState,
) -> Result<(), MasteringAlbumError> {
    validate_sample_rate(state.sample_rate_hz)?;
    if let Some(raw_upc) = state.metadata.upc_ean.as_deref()
        && !raw_upc.trim().is_empty()
    {
        validate_upc_ean(raw_upc)?;
    }
    validate_album_isrc_uniqueness(&state.tracks)?;
    if !state.tracks.is_empty() {
        compute_album_layout(state)?;
    }

    let envelope = MasteringAlbumEnvelopeV1 {
        schema_version: MASTERING_ALBUM_SCHEMA_VERSION,
        state: state.clone(),
        unknown_fields: BTreeMap::new(),
    };
    let value =
        serde_json::to_value(&envelope).map_err(|err| MasteringAlbumError::SerializationError {
            reason: err.to_string(),
        })?;
    project
        .extra_fields
        .insert(MASTERING_ALBUM_EXTENSION_KEY.to_string(), value);
    Ok(())
}

fn renumber_tracks(tracks: &mut [AlbumTrackEntry]) {
    for (idx, track) in tracks.iter_mut().enumerate() {
        track.track_number = u8::try_from(idx + 1).unwrap_or(u8::MAX);
    }
}
