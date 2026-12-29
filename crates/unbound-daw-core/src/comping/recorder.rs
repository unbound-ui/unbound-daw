use std::collections::BTreeMap;

use crate::audio_clip::AudioFadeCurve;
use crate::id::{AudioAssetId, TrackId};
use crate::patch::NonEmptyString;
use crate::timebase::PPQ;

use super::ops::compute_seams;
use super::types::{
    CompRegion, CompingError, DEFAULT_MICRO_CROSSFADE_MS, MAX_MICRO_CROSSFADE_MS,
    MIN_MICRO_CROSSFADE_MS, TakeLane, TakeLaneGroup, TakeLaneGroupId, TakeLaneId, TakeMediaRef,
};

#[derive(Debug, Clone, PartialEq)]
pub struct CycleRecordingInput {
    pub asset_id: AudioAssetId,
    pub total_recorded_ticks: u64,
    pub total_recorded_frames: u64,
    pub sample_rate_hz: u32,
    pub bpm_milli: u32,
    pub base_source_offset_frames: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CycleTakeRecorder {
    group_id: TakeLaneGroupId,
    track_id: TrackId,
    group_name: NonEmptyString,
    cycle_start_tick: u64,
    cycle_end_tick: u64,
    micro_crossfade_ms: f64,
    next_take_id_raw: u64,
    next_take_number: u32,
}

impl CycleTakeRecorder {
    pub fn new(
        group_id: TakeLaneGroupId,
        track_id: TrackId,
        group_name: NonEmptyString,
        cycle_start_tick: u64,
        cycle_end_tick: u64,
        first_take_id_raw: u64,
        micro_crossfade_ms: f64,
    ) -> Result<Self, CompingError> {
        if cycle_start_tick >= cycle_end_tick {
            return Err(CompingError::InvalidCycleRange {
                start_tick: cycle_start_tick,
                end_tick: cycle_end_tick,
            });
        }
        if !micro_crossfade_ms.is_finite()
            || !(MIN_MICRO_CROSSFADE_MS..=MAX_MICRO_CROSSFADE_MS).contains(&micro_crossfade_ms)
        {
            return Err(CompingError::InvalidMicroCrossfadeMs {
                duration_ms: micro_crossfade_ms,
            });
        }
        Ok(Self {
            group_id,
            track_id,
            group_name,
            cycle_start_tick,
            cycle_end_tick,
            micro_crossfade_ms,
            next_take_id_raw: first_take_id_raw.max(1),
            next_take_number: 1,
        })
    }

    pub fn with_default_crossfade(
        group_id: TakeLaneGroupId,
        track_id: TrackId,
        group_name: NonEmptyString,
        cycle_start_tick: u64,
        cycle_end_tick: u64,
        first_take_id_raw: u64,
    ) -> Result<Self, CompingError> {
        Self::new(
            group_id,
            track_id,
            group_name,
            cycle_start_tick,
            cycle_end_tick,
            first_take_id_raw,
            DEFAULT_MICRO_CROSSFADE_MS,
        )
    }

    pub fn cycle_length_ticks(&self) -> u64 {
        self.cycle_end_tick.saturating_sub(self.cycle_start_tick)
    }

    pub fn split_recording_into_group(
        &mut self,
        input: &CycleRecordingInput,
    ) -> Result<TakeLaneGroup, CompingError> {
        if input.total_recorded_ticks == 0 || input.total_recorded_frames == 0 {
            return Err(CompingError::EmptyRecording);
        }
        if input.sample_rate_hz == 0 {
            return Err(CompingError::InvalidSampleRateHz(input.sample_rate_hz));
        }
        if input.bpm_milli == 0 {
            return Err(CompingError::InvalidBpmMilli(input.bpm_milli));
        }

        let cycle_ticks = self.cycle_length_ticks();
        let frames_per_cycle =
            ticks_to_frames_rounded(cycle_ticks, input.bpm_milli, input.sample_rate_hz).max(1);

        let mut remaining_ticks = input.total_recorded_ticks;
        let mut cursor_frames = input.base_source_offset_frames;
        let end_frames = input
            .base_source_offset_frames
            .saturating_add(input.total_recorded_frames);
        let mut lanes = Vec::new();

        while remaining_ticks > 0 && cursor_frames < end_frames {
            let take_ticks = remaining_ticks.min(cycle_ticks);
            let complete = take_ticks == cycle_ticks;
            let ideal_frames = if complete {
                frames_per_cycle
            } else {
                ticks_to_frames_rounded(take_ticks, input.bpm_milli, input.sample_rate_hz).max(1)
            };
            let available_frames = end_frames.saturating_sub(cursor_frames);
            let take_frames = ideal_frames.min(available_frames).max(1);

            let take_number = self.next_take_number;
            self.next_take_number = self.next_take_number.saturating_add(1);
            let take_id = TakeLaneId::new(self.next_take_id_raw);
            self.next_take_id_raw = self.next_take_id_raw.saturating_add(1);

            let lane_name = NonEmptyString::new(format!("录音 {take_number}"))
                .unwrap_or_else(|_| self.group_name.clone());

            lanes.push(TakeLane {
                id: take_id,
                take_number,
                name: lane_name,
                media: TakeMediaRef::Audio {
                    asset_id: input.asset_id,
                    source_offset_frames: cursor_frames,
                    frame_count: take_frames,
                    sample_rate_hz: input.sample_rate_hz,
                },
                recorded_start_tick: self.cycle_start_tick,
                recorded_end_tick: self.cycle_start_tick.saturating_add(take_ticks),
                complete,
                rating: 0,
                favorite: false,
                color_index: ((take_number.saturating_sub(1)) % 8) as u8,
                muted: false,
                extra_fields: BTreeMap::new(),
            });

            remaining_ticks = remaining_ticks.saturating_sub(take_ticks);
            cursor_frames = cursor_frames.saturating_add(take_frames);
        }

        if lanes.is_empty() {
            return Err(CompingError::EmptyRecording);
        }

        let active_lane = lanes
            .iter()
            .rev()
            .find(|lane| lane.complete)
            .or_else(|| lanes.last());

        let comp_regions = match active_lane {
            Some(lane) => vec![CompRegion {
                take_id: lane.id,
                start_tick: self.cycle_start_tick,
                end_tick: lane.recorded_end_tick.min(self.cycle_end_tick),
                fade_in_ms: 0.0,
                fade_out_ms: 0.0,
                fade_curve: AudioFadeCurve::EqualPower,
            }],
            None => Vec::new(),
        };

        let mut group = TakeLaneGroup {
            id: self.group_id,
            track_id: self.track_id,
            name: self.group_name.clone(),
            start_tick: self.cycle_start_tick,
            end_tick: self.cycle_end_tick,
            expanded: true,
            lanes,
            comp_regions,
            seams: Vec::new(),
            micro_crossfade_ms: self.micro_crossfade_ms,
            crossfade_curve: AudioFadeCurve::EqualPower,
            audition_take_id: None,
            flattened: false,
            extra_fields: BTreeMap::new(),
        };
        group.seams = compute_seams(&mut group, input.bpm_milli)?;
        Ok(group)
    }

    pub fn append_recording_to_group(
        &mut self,
        group: &mut TakeLaneGroup,
        input: &CycleRecordingInput,
    ) -> Result<Vec<TakeLaneId>, CompingError> {
        let fresh = self.split_recording_into_group(input)?;
        let added_ids: Vec<TakeLaneId> = fresh.lanes.iter().map(|lane| lane.id).collect();
        group.lanes.extend(fresh.lanes);
        if let Some(latest_complete) = group.lanes.iter().rev().find(|lane| lane.complete) {
            group.comp_regions = vec![CompRegion {
                take_id: latest_complete.id,
                start_tick: group.start_tick,
                end_tick: group.end_tick,
                fade_in_ms: 0.0,
                fade_out_ms: 0.0,
                fade_curve: group.crossfade_curve,
            }];
            group.seams = compute_seams(group, input.bpm_milli)?;
        }
        Ok(added_ids)
    }
}

pub fn ticks_to_frames_rounded(ticks: u64, bpm_milli: u32, sample_rate_hz: u32) -> u64 {
    if ticks == 0 || bpm_milli == 0 || sample_rate_hz == 0 {
        return 0;
    }
    let numerator = u128::from(ticks) * 60_000_u128 * u128::from(sample_rate_hz);
    let denominator = u128::from(PPQ) * u128::from(bpm_milli);
    ((numerator + denominator / 2) / denominator) as u64
}
