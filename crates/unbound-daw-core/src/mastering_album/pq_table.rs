use std::collections::BTreeMap;

use super::timeline::compute_album_layout;
use super::types::{
    DeliveryMedium, MasteringAlbumError, MasteringAlbumProjectState, MsfTimecode, PqMarker,
    PqMarkerKind, RED_BOOK_FIRST_TRACK_MIN_PRE_GAP_CD_FRAMES,
    RED_BOOK_MAX_ALBUM_DURATION_CD_FRAMES, RED_BOOK_MIN_TRACK_DURATION_CD_FRAMES,
    sample_frames_to_cd_frames,
};

pub fn build_and_validate_pq_table(
    state: &MasteringAlbumProjectState,
) -> Result<Vec<PqMarker>, MasteringAlbumError> {
    let layout = compute_album_layout(state)?;

    if let Some(first) = layout.tracks.first() {
        let first_pre_gap_cd =
            sample_frames_to_cd_frames(first.pre_gap_frames, state.sample_rate_hz)?;
        if first_pre_gap_cd < RED_BOOK_FIRST_TRACK_MIN_PRE_GAP_CD_FRAMES {
            return Err(MasteringAlbumError::FirstTrackPreGapTooShort {
                actual_cd_frames: first_pre_gap_cd,
                required_cd_frames: RED_BOOK_FIRST_TRACK_MIN_PRE_GAP_CD_FRAMES,
            });
        }
    }

    for track in &layout.tracks {
        let duration_cd = sample_frames_to_cd_frames(track.duration_frames, state.sample_rate_hz)?;
        if duration_cd < RED_BOOK_MIN_TRACK_DURATION_CD_FRAMES {
            return Err(MasteringAlbumError::TrackDurationTooShort {
                track_number: track.track_number,
                actual_cd_frames: duration_cd,
                required_cd_frames: RED_BOOK_MIN_TRACK_DURATION_CD_FRAMES,
            });
        }
    }

    if state.medium == DeliveryMedium::RedBookCd && layout.exceeds_red_book_limit {
        let max_msf = MsfTimecode::from_cd_frames(RED_BOOK_MAX_ALBUM_DURATION_CD_FRAMES)?;
        return Err(MasteringAlbumError::RedBookDurationExceeded {
            actual: layout.total_msf,
            max: max_msf,
        });
    }

    let mut custom_by_track: BTreeMap<u8, Vec<PqMarker>> = BTreeMap::new();
    let mut prev_custom_frame: Option<u64> = None;
    for marker in &state.custom_pq_markers {
        if let Some(prev) = prev_custom_frame
            && marker.sample_frame < prev
        {
            return Err(MasteringAlbumError::PqMarkersNotMonotonic {
                prev_frame: prev,
                next_frame: marker.sample_frame,
            });
        }
        prev_custom_frame = Some(marker.sample_frame);

        if marker.track_number == 0 || usize::from(marker.track_number) > layout.tracks.len() {
            return Err(MasteringAlbumError::InvalidTrackNumber {
                track_number: marker.track_number,
            });
        }

        if let PqMarkerKind::SubIndex(sub) = marker.kind
            && !(2..=99).contains(&sub)
        {
            return Err(MasteringAlbumError::InvalidSubIndex {
                track_number: marker.track_number,
                index_number: sub,
            });
        }

        let mut normalized = marker.clone();
        normalized.timecode =
            MsfTimecode::from_sample_frames(marker.sample_frame, state.sample_rate_hz)?;
        if let PqMarkerKind::SubIndex(sub) = marker.kind {
            normalized.index_number = sub;
        }
        custom_by_track
            .entry(marker.track_number)
            .or_default()
            .push(normalized);
    }

    let mut markers =
        Vec::with_capacity(layout.tracks.len() * 3 + state.custom_pq_markers.len() + 2);
    markers.push(PqMarker {
        sample_frame: 0,
        timecode: MsfTimecode::default(),
        track_number: 0,
        index_number: 0,
        kind: PqMarkerKind::AlbumStart,
        label: "专辑起始".to_string(),
    });

    for track in &layout.tracks {
        if track.pre_gap_frames > 0 || track.track_number == 1 {
            markers.push(PqMarker {
                sample_frame: track.pre_gap_start_frames,
                timecode: track.pre_gap_start_msf,
                track_number: track.track_number,
                index_number: 0,
                kind: PqMarkerKind::TrackPreGapStart,
                label: format!("第 {} 首前静音起始", track.track_number),
            });
        }

        markers.push(PqMarker {
            sample_frame: track.track_start_frames,
            timecode: track.track_start_msf,
            track_number: track.track_number,
            index_number: 1,
            kind: PqMarkerKind::TrackStart,
            label: format!("第 {} 首曲目起始", track.track_number),
        });

        if let Some(custom_list) = custom_by_track.get(&track.track_number) {
            for custom in custom_list {
                if custom.sample_frame < track.track_start_frames {
                    return Err(MasteringAlbumError::PqMarkersNotMonotonic {
                        prev_frame: track.track_start_frames,
                        next_frame: custom.sample_frame,
                    });
                }
                if custom.sample_frame > track.track_end_frames {
                    return Err(MasteringAlbumError::PqMarkersNotMonotonic {
                        prev_frame: custom.sample_frame,
                        next_frame: track.track_end_frames,
                    });
                }
                markers.push(custom.clone());
            }
        }

        markers.push(PqMarker {
            sample_frame: track.track_end_frames,
            timecode: track.track_end_msf,
            track_number: track.track_number,
            index_number: 1,
            kind: PqMarkerKind::TrackEnd,
            label: format!("第 {} 首曲目结束", track.track_number),
        });
    }

    markers.push(PqMarker {
        sample_frame: layout.total_sample_frames,
        timecode: layout.total_msf,
        track_number: 0,
        index_number: 0,
        kind: PqMarkerKind::AlbumEnd,
        label: "专辑结束".to_string(),
    });

    validate_pq_marker_monotonicity(&markers)?;
    Ok(markers)
}

pub fn validate_pq_marker_monotonicity(markers: &[PqMarker]) -> Result<(), MasteringAlbumError> {
    let mut prev_frame: Option<u64> = None;
    for marker in markers {
        if let Some(prev) = prev_frame
            && marker.sample_frame < prev
        {
            return Err(MasteringAlbumError::PqMarkersNotMonotonic {
                prev_frame: prev,
                next_frame: marker.sample_frame,
            });
        }
        prev_frame = Some(marker.sample_frame);
    }
    Ok(())
}
