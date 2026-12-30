use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::types::{
    DeliveryMedium, MAX_ALBUM_TRACKS, MAX_PRE_GAP_MS, MAX_TRACK_TRIM_GAIN_DB,
    MIN_TRACK_TRIM_GAIN_DB, MasteringAlbumError, MasteringAlbumProjectState, MsfTimecode,
    RED_BOOK_MAX_ALBUM_DURATION_CD_FRAMES, ms_to_sample_frames, sample_frames_to_cd_frames,
    validate_sample_rate,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlbumTrackLayout {
    pub slot_id: u64,
    pub track_number: u8,
    pub pre_gap_start_frames: u64,
    pub track_start_frames: u64,
    pub track_end_frames: u64,
    pub duration_frames: u64,
    pub pre_gap_frames: u64,
    pub crossfade_overlap_frames: u64,
    pub pre_gap_start_msf: MsfTimecode,
    pub track_start_msf: MsfTimecode,
    pub track_end_msf: MsfTimecode,
    pub duration_msf: MsfTimecode,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlbumTimelineLayout {
    pub sample_rate_hz: u32,
    pub medium: DeliveryMedium,
    pub tracks: Vec<AlbumTrackLayout>,
    pub total_sample_frames: u64,
    pub total_cd_frames: u64,
    pub total_msf: MsfTimecode,
    pub exceeds_red_book_limit: bool,
}

pub fn compute_album_layout(
    state: &MasteringAlbumProjectState,
) -> Result<AlbumTimelineLayout, MasteringAlbumError> {
    validate_sample_rate(state.sample_rate_hz)?;

    if state.tracks.is_empty() {
        return Err(MasteringAlbumError::EmptyAlbum);
    }
    if state.tracks.len() > MAX_ALBUM_TRACKS {
        return Err(MasteringAlbumError::TooManyTracks {
            count: state.tracks.len(),
            max: MAX_ALBUM_TRACKS,
        });
    }

    let max_pre_gap_frames = ms_to_sample_frames(MAX_PRE_GAP_MS, state.sample_rate_hz)?;
    let mut seen_slots = BTreeSet::new();
    let mut layouts = Vec::with_capacity(state.tracks.len());
    let mut cursor_frames: u64 = 0;
    let mut prev_duration_frames: u64 = 0;

    for (idx, track) in state.tracks.iter().enumerate() {
        let track_number =
            u8::try_from(idx + 1).map_err(|_| MasteringAlbumError::TooManyTracks {
                count: state.tracks.len(),
                max: MAX_ALBUM_TRACKS,
            })?;

        if !seen_slots.insert(track.slot_id) {
            return Err(MasteringAlbumError::DuplicateSlotId {
                slot_id: track.slot_id,
            });
        }

        if track.trim_end_frames <= track.trim_start_frames {
            return Err(MasteringAlbumError::InvalidTrimRange {
                track_number,
                start_frames: track.trim_start_frames,
                end_frames: track.trim_end_frames,
            });
        }

        if !track.trim_gain_db.is_finite()
            || !(MIN_TRACK_TRIM_GAIN_DB..=MAX_TRACK_TRIM_GAIN_DB).contains(&track.trim_gain_db)
        {
            return Err(MasteringAlbumError::InvalidTrimGainDb {
                track_number,
                gain_db: format!("{:.2}", track.trim_gain_db),
            });
        }

        if track.pre_gap_frames > max_pre_gap_frames {
            return Err(MasteringAlbumError::PreGapExceedsLimit {
                track_number,
                pre_gap_frames: track.pre_gap_frames,
                max_frames: max_pre_gap_frames,
            });
        }

        if track.crossfade_overlap_frames > 0 && track.pre_gap_frames > 0 {
            return Err(MasteringAlbumError::PreGapCrossfadeConflict { track_number });
        }

        let duration_frames = track.trim_end_frames - track.trim_start_frames;

        let (pre_gap_start_frames, track_start_frames) = if idx == 0 {
            if track.crossfade_overlap_frames > 0 {
                return Err(MasteringAlbumError::FirstTrackCannotCrossfade);
            }
            (0_u64, track.pre_gap_frames)
        } else if track.crossfade_overlap_frames > 0 {
            let max_overlap = prev_duration_frames.min(duration_frames).saturating_sub(1);
            if track.crossfade_overlap_frames > max_overlap {
                return Err(MasteringAlbumError::CrossfadeExceedsTrackDuration {
                    track_number,
                    overlap_frames: track.crossfade_overlap_frames,
                    max_overlap_frames: max_overlap,
                });
            }
            let start = cursor_frames.saturating_sub(track.crossfade_overlap_frames);
            (start, start)
        } else {
            let pre_start = cursor_frames;
            let trk_start = cursor_frames.saturating_add(track.pre_gap_frames);
            (pre_start, trk_start)
        };

        let track_end_frames = track_start_frames.saturating_add(duration_frames);
        let pre_gap_start_msf =
            MsfTimecode::from_sample_frames(pre_gap_start_frames, state.sample_rate_hz)?;
        let track_start_msf =
            MsfTimecode::from_sample_frames(track_start_frames, state.sample_rate_hz)?;
        let track_end_msf =
            MsfTimecode::from_sample_frames(track_end_frames, state.sample_rate_hz)?;
        let duration_msf = MsfTimecode::from_sample_frames(duration_frames, state.sample_rate_hz)?;

        layouts.push(AlbumTrackLayout {
            slot_id: track.slot_id,
            track_number,
            pre_gap_start_frames,
            track_start_frames,
            track_end_frames,
            duration_frames,
            pre_gap_frames: track.pre_gap_frames,
            crossfade_overlap_frames: track.crossfade_overlap_frames,
            pre_gap_start_msf,
            track_start_msf,
            track_end_msf,
            duration_msf,
        });

        cursor_frames = track_end_frames;
        prev_duration_frames = duration_frames;
    }

    let total_cd_frames = sample_frames_to_cd_frames(cursor_frames, state.sample_rate_hz)?;
    let total_msf = MsfTimecode::from_cd_frames(total_cd_frames)?;
    let exceeds_red_book_limit = total_cd_frames > RED_BOOK_MAX_ALBUM_DURATION_CD_FRAMES;

    Ok(AlbumTimelineLayout {
        sample_rate_hz: state.sample_rate_hz,
        medium: state.medium,
        tracks: layouts,
        total_sample_frames: cursor_frames,
        total_cd_frames,
        total_msf,
        exceeds_red_book_limit,
    })
}
