use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::audio_clip::AudioFadeCurve;
use crate::comping::types::{
    CompRegion, TakeLane, TakeLaneGroup, TakeLaneGroupId, TakeLaneId, TakeMediaRef,
};
use crate::id::TrackId;
use crate::patch::NonEmptyString;

use super::RecordingPipelineError;

pub const MIN_SEAM_DURATION_MS: f64 = 0.0;
pub const MAX_SEAM_DURATION_MS: f64 = 100.0;
pub const DEFAULT_SEAM_DURATION_MS: f64 = 10.0;
pub const MAX_UNDO_HISTORY_DEPTH: usize = 128;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct CompPlaylistId(u64);

impl CompPlaylistId {
    #[must_use]
    pub const fn new(raw: u64) -> Self {
        Self(raw)
    }

    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompCrossfadeCurve {
    #[default]
    EqualPower,
    Linear,
    SCurve,
    Logarithmic,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CompSeamConfig {
    pub duration_ms: f64,
    pub offset_ratio: f64,
    pub curve: CompCrossfadeCurve,
    pub zero_cross_snap: bool,
}

impl Default for CompSeamConfig {
    fn default() -> Self {
        Self {
            duration_ms: DEFAULT_SEAM_DURATION_MS,
            offset_ratio: 0.0,
            curve: CompCrossfadeCurve::EqualPower,
            zero_cross_snap: true,
        }
    }
}

impl CompSeamConfig {
    pub fn validate(&self) -> Result<(), RecordingPipelineError> {
        if !self.duration_ms.is_finite()
            || !(MIN_SEAM_DURATION_MS..=MAX_SEAM_DURATION_MS).contains(&self.duration_ms)
        {
            return Err(RecordingPipelineError::InvalidSeamDuration {
                duration_ms: self.duration_ms,
            });
        }
        if !self.offset_ratio.is_finite() || !(-1.0..=1.0).contains(&self.offset_ratio) {
            return Err(RecordingPipelineError::InvalidSeamOffsetRatio {
                offset_ratio: self.offset_ratio,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TakeLaneV2 {
    pub id: TakeLaneId,
    pub take_number: u32,
    pub name: NonEmptyString,
    pub media: TakeMediaRef,
    pub recorded_start_tick: u64,
    pub recorded_end_tick: u64,
    pub pre_handle_frames: u64,
    pub post_handle_frames: u64,
    pub recorded_timestamp_ms: u64,
    pub complete: bool,
    pub peak_dbfs: f64,
    pub clipped: bool,
    pub rating: u8,
    pub favorite: bool,
    pub color_index: u8,
    pub muted: bool,
}

impl TakeLaneV2 {
    #[must_use]
    pub fn from_legacy(lane: &TakeLane) -> Self {
        Self {
            id: lane.id,
            take_number: lane.take_number,
            name: lane.name.clone(),
            media: lane.media.clone(),
            recorded_start_tick: lane.recorded_start_tick,
            recorded_end_tick: lane.recorded_end_tick,
            pre_handle_frames: 0,
            post_handle_frames: 0,
            recorded_timestamp_ms: 0,
            complete: lane.complete,
            peak_dbfs: -6.0,
            clipped: false,
            rating: lane.rating,
            favorite: lane.favorite,
            color_index: lane.color_index,
            muted: lane.muted,
        }
    }

    #[must_use]
    pub fn to_legacy(&self) -> TakeLane {
        TakeLane {
            id: self.id,
            take_number: self.take_number,
            name: self.name.clone(),
            media: self.media.clone(),
            recorded_start_tick: self.recorded_start_tick,
            recorded_end_tick: self.recorded_end_tick,
            complete: self.complete,
            rating: self.rating,
            favorite: self.favorite,
            color_index: self.color_index,
            muted: self.muted,
            extra_fields: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompPlaylist {
    pub id: CompPlaylistId,
    pub label: String,
    pub regions: Vec<CompRegion>,
    pub seam_configs: BTreeMap<usize, CompSeamConfig>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompingV2Snapshot {
    pub active_playlist: CompPlaylistId,
    pub playlists: BTreeMap<CompPlaylistId, CompPlaylist>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompingV2State {
    pub group_id: TakeLaneGroupId,
    pub track_id: TrackId,
    pub name: String,
    pub start_tick: u64,
    pub end_tick: u64,
    pub takes: Vec<TakeLaneV2>,
    pub playlists: BTreeMap<CompPlaylistId, CompPlaylist>,
    pub active_playlist: CompPlaylistId,
    pub default_seam: CompSeamConfig,
    #[serde(skip)]
    undo_stack: Vec<CompingV2Snapshot>,
    #[serde(skip)]
    redo_stack: Vec<CompingV2Snapshot>,
}

impl CompingV2State {
    #[must_use]
    pub fn new(
        group_id: TakeLaneGroupId,
        track_id: TrackId,
        name: String,
        start_tick: u64,
        end_tick: u64,
    ) -> Self {
        let initial_id = CompPlaylistId::new(1);
        let mut playlists = BTreeMap::new();
        playlists.insert(
            initial_id,
            CompPlaylist {
                id: initial_id,
                label: "Comp A".to_string(),
                regions: Vec::new(),
                seam_configs: BTreeMap::new(),
            },
        );
        Self {
            group_id,
            track_id,
            name,
            start_tick,
            end_tick,
            takes: Vec::new(),
            playlists,
            active_playlist: initial_id,
            default_seam: CompSeamConfig::default(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }

    pub fn add_take(&mut self, take: TakeLaneV2) {
        self.takes.push(take);
    }

    #[must_use]
    pub fn active_comp(&self) -> Option<&CompPlaylist> {
        self.playlists.get(&self.active_playlist)
    }

    pub fn create_alternative(
        &mut self,
        playlist_id: CompPlaylistId,
        label: String,
        clone_active: bool,
    ) -> Result<(), RecordingPipelineError> {
        if self.playlists.contains_key(&playlist_id) {
            return Err(RecordingPipelineError::DuplicatePlaylist {
                playlist_id: playlist_id.get(),
            });
        }
        self.push_undo_snapshot();
        let (regions, seam_configs) = if clone_active {
            self.playlists
                .get(&self.active_playlist)
                .map(|p| (p.regions.clone(), p.seam_configs.clone()))
                .unwrap_or_default()
        } else {
            (Vec::new(), BTreeMap::new())
        };
        self.playlists.insert(
            playlist_id,
            CompPlaylist {
                id: playlist_id,
                label,
                regions,
                seam_configs,
            },
        );
        Ok(())
    }

    pub fn switch_alternative(
        &mut self,
        playlist_id: CompPlaylistId,
    ) -> Result<(), RecordingPipelineError> {
        if !self.playlists.contains_key(&playlist_id) {
            return Err(RecordingPipelineError::PlaylistNotFound {
                playlist_id: playlist_id.get(),
            });
        }
        if self.active_playlist != playlist_id {
            self.push_undo_snapshot();
            self.active_playlist = playlist_id;
        }
        Ok(())
    }

    pub fn quick_swipe_select(
        &mut self,
        take_id: TakeLaneId,
        start_tick: u64,
        end_tick: u64,
    ) -> Result<(), RecordingPipelineError> {
        if start_tick >= end_tick {
            return Err(RecordingPipelineError::InvalidCompRange {
                start_tick,
                end_tick,
            });
        }
        if !self.takes.iter().any(|t| t.id == take_id) {
            return Err(RecordingPipelineError::TakeLaneNotFound {
                take_id: take_id.get(),
            });
        }
        self.push_undo_snapshot();
        let default_fade = self.default_seam.duration_ms;
        let playlist = self.playlists.get_mut(&self.active_playlist).ok_or(
            RecordingPipelineError::PlaylistNotFound {
                playlist_id: self.active_playlist.get(),
            },
        )?;

        let mut next_regions = Vec::with_capacity(playlist.regions.len() + 2);
        for existing in &playlist.regions {
            if existing.end_tick <= start_tick || existing.start_tick >= end_tick {
                next_regions.push(existing.clone());
            } else {
                if existing.start_tick < start_tick {
                    let mut left = existing.clone();
                    left.end_tick = start_tick;
                    next_regions.push(left);
                }
                if existing.end_tick > end_tick {
                    let mut right = existing.clone();
                    right.start_tick = end_tick;
                    next_regions.push(right);
                }
            }
        }
        next_regions.push(CompRegion {
            take_id,
            start_tick,
            end_tick,
            fade_in_ms: default_fade,
            fade_out_ms: default_fade,
            fade_curve: AudioFadeCurve::EqualPower,
        });
        next_regions.sort_by_key(|r| (r.start_tick, r.end_tick));

        let mut merged: Vec<CompRegion> = Vec::with_capacity(next_regions.len());
        for region in next_regions {
            if let Some(last) = merged.last_mut()
                && last.take_id == region.take_id
                && last.end_tick == region.start_tick
            {
                last.end_tick = region.end_tick;
                last.fade_out_ms = region.fade_out_ms;
                continue;
            }
            merged.push(region);
        }
        playlist.regions = merged;
        playlist
            .seam_configs
            .retain(|&idx, _| idx + 1 < playlist.regions.len());
        Ok(())
    }

    pub fn slide_seam(
        &mut self,
        seam_index: usize,
        new_boundary_tick: u64,
    ) -> Result<(), RecordingPipelineError> {
        let region_count = self
            .playlists
            .get(&self.active_playlist)
            .map(|p| p.regions.len())
            .ok_or(RecordingPipelineError::PlaylistNotFound {
                playlist_id: self.active_playlist.get(),
            })?;
        if seam_index + 1 >= region_count {
            return Err(RecordingPipelineError::SeamIndexOutOfBounds {
                seam_index,
                region_count,
            });
        }
        let (left_start, right_end) = {
            let playlist = self.playlists.get(&self.active_playlist).ok_or(
                RecordingPipelineError::PlaylistNotFound {
                    playlist_id: self.active_playlist.get(),
                },
            )?;
            (
                playlist.regions[seam_index].start_tick,
                playlist.regions[seam_index + 1].end_tick,
            )
        };
        if new_boundary_tick <= left_start || new_boundary_tick >= right_end {
            return Err(RecordingPipelineError::InvalidCompRange {
                start_tick: left_start,
                end_tick: new_boundary_tick,
            });
        }
        self.push_undo_snapshot();
        let playlist = self.playlists.get_mut(&self.active_playlist).ok_or(
            RecordingPipelineError::PlaylistNotFound {
                playlist_id: self.active_playlist.get(),
            },
        )?;
        playlist.regions[seam_index].end_tick = new_boundary_tick;
        playlist.regions[seam_index + 1].start_tick = new_boundary_tick;
        Ok(())
    }

    pub fn set_seam_config(
        &mut self,
        seam_index: usize,
        config: CompSeamConfig,
    ) -> Result<(), RecordingPipelineError> {
        config.validate()?;
        let region_count = self
            .playlists
            .get(&self.active_playlist)
            .map(|p| p.regions.len())
            .ok_or(RecordingPipelineError::PlaylistNotFound {
                playlist_id: self.active_playlist.get(),
            })?;
        if seam_index + 1 >= region_count {
            return Err(RecordingPipelineError::SeamIndexOutOfBounds {
                seam_index,
                region_count,
            });
        }
        self.push_undo_snapshot();
        let playlist = self.playlists.get_mut(&self.active_playlist).ok_or(
            RecordingPipelineError::PlaylistNotFound {
                playlist_id: self.active_playlist.get(),
            },
        )?;
        playlist.seam_configs.insert(seam_index, config);
        Ok(())
    }

    #[must_use]
    pub fn seam_config_for(&self, seam_index: usize) -> CompSeamConfig {
        self.playlists
            .get(&self.active_playlist)
            .and_then(|p| p.seam_configs.get(&seam_index).copied())
            .unwrap_or(self.default_seam)
    }

    pub fn undo(&mut self) -> bool {
        if let Some(prev) = self.undo_stack.pop() {
            let current = CompingV2Snapshot {
                active_playlist: self.active_playlist,
                playlists: self.playlists.clone(),
            };
            self.redo_stack.push(current);
            self.active_playlist = prev.active_playlist;
            self.playlists = prev.playlists;
            true
        } else {
            false
        }
    }

    pub fn redo(&mut self) -> bool {
        if let Some(next) = self.redo_stack.pop() {
            let current = CompingV2Snapshot {
                active_playlist: self.active_playlist,
                playlists: self.playlists.clone(),
            };
            self.undo_stack.push(current);
            self.active_playlist = next.active_playlist;
            self.playlists = next.playlists;
            true
        } else {
            false
        }
    }

    #[must_use]
    pub fn from_take_lane_group(group: &TakeLaneGroup) -> Self {
        let mut state = Self::new(
            group.id,
            group.track_id,
            group.name.as_str().to_string(),
            group.start_tick,
            group.end_tick,
        );
        state.takes = group.lanes.iter().map(TakeLaneV2::from_legacy).collect();
        state.default_seam.duration_ms = group
            .micro_crossfade_ms
            .clamp(MIN_SEAM_DURATION_MS, MAX_SEAM_DURATION_MS);
        if let Some(playlist) = state.playlists.get_mut(&state.active_playlist) {
            playlist.regions = group.comp_regions.clone();
        }
        state
    }

    pub fn to_take_lane_group(&self) -> Result<TakeLaneGroup, RecordingPipelineError> {
        let trimmed = self.name.trim();
        let fallback_name = if trimmed.is_empty() {
            "Take Group".to_string()
        } else {
            trimmed.to_string()
        };
        let name = NonEmptyString::new(fallback_name).map_err(|_| {
            RecordingPipelineError::SerializationError {
                reason: "empty take group name".to_string(),
            }
        })?;
        let active_regions = self
            .playlists
            .get(&self.active_playlist)
            .map(|p| p.regions.clone())
            .unwrap_or_default();
        let active_take_id = active_regions
            .first()
            .map(|r| r.take_id)
            .or_else(|| self.takes.first().map(|t| t.id));
        Ok(TakeLaneGroup {
            id: self.group_id,
            track_id: self.track_id,
            name,
            start_tick: self.start_tick,
            end_tick: self.end_tick,
            expanded: true,
            lanes: self.takes.iter().map(TakeLaneV2::to_legacy).collect(),
            comp_regions: active_regions,
            seams: Vec::new(),
            micro_crossfade_ms: self.default_seam.duration_ms.min(50.0),
            crossfade_curve: AudioFadeCurve::EqualPower,
            audition_take_id: active_take_id,
            flattened: false,
            extra_fields: BTreeMap::new(),
        })
    }

    fn push_undo_snapshot(&mut self) {
        if self.undo_stack.len() >= MAX_UNDO_HISTORY_DEPTH {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(CompingV2Snapshot {
            active_playlist: self.active_playlist,
            playlists: self.playlists.clone(),
        });
        self.redo_stack.clear();
    }
}
