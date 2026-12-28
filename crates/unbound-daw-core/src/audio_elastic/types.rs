use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize};
use thiserror::Error;

use crate::audio_clip::AudioFadeCurve;
use crate::id::{AudioAssetId, AudioClipId, ProjectRevision, TrackId};
use crate::patch::FiniteF64;
use crate::timebase::{Tick, TickDuration};

pub const AUDIO_ELASTIC_EXTENSION_KEY: &str = "audio_elastic_v1";
pub const MIN_ELASTIC_STRETCH_RATIO: f64 = 0.25;
pub const MAX_ELASTIC_STRETCH_RATIO: f64 = 4.0;
pub const MIN_FADE_CURVATURE: f64 = -1.0;
pub const MAX_FADE_CURVATURE: f64 = 1.0;
pub const MIN_TRANSIENT_CONFIDENCE: f64 = 0.0;
pub const MAX_TRANSIENT_CONFIDENCE: f64 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct WarpMarkerId(u64);

impl WarpMarkerId {
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    pub const fn get(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(transparent)]
pub struct FadeCurvature(FiniteF64);

impl FadeCurvature {
    pub fn new(value: f64) -> Result<Self, AudioElasticError> {
        if !value.is_finite() || !(MIN_FADE_CURVATURE..=MAX_FADE_CURVATURE).contains(&value) {
            return Err(AudioElasticError::InvalidCurvature { value });
        }
        let finite =
            FiniteF64::new(value).map_err(|_| AudioElasticError::InvalidCurvature { value })?;
        Ok(Self(finite))
    }

    pub const fn get(self) -> f64 {
        self.0.get()
    }
}

impl<'de> Deserialize<'de> for FadeCurvature {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = f64::deserialize(deserializer)?;
        Self::new(raw).map_err(serde::de::Error::custom)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClipFadeEnvelope {
    pub fade_in_ticks: u64,
    pub fade_out_ticks: u64,
    pub fade_in_curve: AudioFadeCurve,
    pub fade_out_curve: AudioFadeCurve,
    pub fade_in_curvature: FadeCurvature,
    pub fade_out_curvature: FadeCurvature,
}

impl ClipFadeEnvelope {
    pub fn new(
        fade_in_ticks: u64,
        fade_out_ticks: u64,
        fade_in_curve: AudioFadeCurve,
        fade_out_curve: AudioFadeCurve,
        fade_in_curvature: FadeCurvature,
        fade_out_curvature: FadeCurvature,
    ) -> Self {
        Self {
            fade_in_ticks,
            fade_out_ticks,
            fade_in_curve,
            fade_out_curve,
            fade_in_curvature,
            fade_out_curvature,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrossfadeOverlap {
    pub leading_clip_id: AudioClipId,
    pub trailing_clip_id: AudioClipId,
    pub overlap_start: Tick,
    pub overlap_duration: TickDuration,
    pub curve: AudioFadeCurve,
    pub curvature: FadeCurvature,
}

impl CrossfadeOverlap {
    pub fn new(
        leading_clip_id: AudioClipId,
        trailing_clip_id: AudioClipId,
        overlap_start: Tick,
        overlap_duration: TickDuration,
        curve: AudioFadeCurve,
        curvature: FadeCurvature,
    ) -> Self {
        Self {
            leading_clip_id,
            trailing_clip_id,
            overlap_start,
            overlap_duration,
            curve,
            curvature,
        }
    }

    pub const fn pair_key(&self) -> (AudioClipId, AudioClipId) {
        (self.leading_clip_id, self.trailing_clip_id)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransientMarker {
    pub source_frame: u64,
    pub confidence: FiniteF64,
    pub locked: bool,
}

impl TransientMarker {
    pub fn new(
        source_frame: u64,
        confidence: f64,
        locked: bool,
    ) -> Result<Self, AudioElasticError> {
        if !confidence.is_finite()
            || !(MIN_TRANSIENT_CONFIDENCE..=MAX_TRANSIENT_CONFIDENCE).contains(&confidence)
        {
            return Err(AudioElasticError::InvalidTransientConfidence { value: confidence });
        }
        let finite = FiniteF64::new(confidence)
            .map_err(|_| AudioElasticError::InvalidTransientConfidence { value: confidence })?;
        Ok(Self {
            source_frame,
            confidence: finite,
            locked,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WarpMarker {
    pub id: WarpMarkerId,
    pub source_frame: u64,
    pub target_tick: Tick,
    pub target_frame: u64,
}

impl WarpMarker {
    pub const fn new(
        id: WarpMarkerId,
        source_frame: u64,
        target_tick: Tick,
        target_frame: u64,
    ) -> Self {
        Self {
            id,
            source_frame,
            target_tick,
            target_frame,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ClipElasticState {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fade_envelope: Option<ClipFadeEnvelope>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub transients: Vec<TransientMarker>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warp_markers: Vec<WarpMarker>,
}

impl ClipElasticState {
    pub fn is_empty(&self) -> bool {
        self.fade_envelope.is_none() && self.transients.is_empty() && self.warp_markers.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ProjectAudioElasticState {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub clip_states: BTreeMap<AudioClipId, ClipElasticState>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub crossfades: Vec<CrossfadeOverlap>,
}

impl ProjectAudioElasticState {
    pub fn is_empty(&self) -> bool {
        self.clip_states.is_empty() && self.crossfades.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AudioElasticCommand {
    SetClipFade {
        track_id: TrackId,
        clip_id: AudioClipId,
        envelope: ClipFadeEnvelope,
    },
    SetCrossfade {
        track_id: TrackId,
        crossfade: CrossfadeOverlap,
    },
    UpsertWarpMarker {
        track_id: TrackId,
        clip_id: AudioClipId,
        marker: WarpMarker,
    },
    RemoveWarpMarker {
        track_id: TrackId,
        clip_id: AudioClipId,
        marker_id: WarpMarkerId,
    },
    ResetClipElastic {
        track_id: TrackId,
        clip_id: AudioClipId,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClipFadeMirror {
    pub track_id: TrackId,
    pub clip_id: AudioClipId,
    pub fade_in_ticks: u64,
    pub fade_out_ticks: u64,
    pub fade_curve: AudioFadeCurve,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioElasticUndoRecord {
    pub track_id: TrackId,
    pub command: AudioElasticCommand,
    pub previous_revision: ProjectRevision,
    pub next_revision: ProjectRevision,
    pub before_state: ProjectAudioElasticState,
    pub after_state: ProjectAudioElasticState,
    pub before_clip_fade: Option<ClipFadeMirror>,
    pub after_clip_fade: Option<ClipFadeMirror>,
}

#[derive(Debug, Clone, PartialEq, Error)]
pub enum AudioElasticError {
    #[error("track {} not found", .0.get())]
    TrackNotFound(TrackId),
    #[error("audio clip {} not found on track {}", clip_id.get(), track_id.get())]
    ClipNotFound {
        track_id: TrackId,
        clip_id: AudioClipId,
    },
    #[error("audio asset {} referenced by clip {} not found", asset_id.get(), clip_id.get())]
    AudioAssetNotFound {
        clip_id: AudioClipId,
        asset_id: AudioAssetId,
    },
    #[error("track {} is frozen and write-protected", track_id.get())]
    TrackFrozenWriteProtected { track_id: TrackId },
    #[error(
        "invalid fade curvature {value}; expected finite value within {MIN_FADE_CURVATURE}..={MAX_FADE_CURVATURE}"
    )]
    InvalidCurvature { value: f64 },
    #[error("clip {} fades ({fade_in_ticks} + {fade_out_ticks}) exceed duration {clip_duration_ticks}", clip_id.get())]
    FadeExceedsClipDuration {
        clip_id: AudioClipId,
        fade_in_ticks: u64,
        fade_out_ticks: u64,
        clip_duration_ticks: u64,
    },
    #[error("crossfade cannot reference the same clip {}", clip_id.get())]
    InvalidCrossfadeSameClip { clip_id: AudioClipId },
    #[error("crossfade leading clip {} must not start after trailing clip {}", leading_clip_id.get(), trailing_clip_id.get())]
    InvalidCrossfadeOrder {
        leading_clip_id: AudioClipId,
        trailing_clip_id: AudioClipId,
    },
    #[error("crossfade ({overlap_start}..{overlap_end}) for clips {} -> {} lies outside valid overlap ({valid_start}..{valid_end})", leading_clip_id.get(), trailing_clip_id.get())]
    CrossfadeOutOfOverlapBounds {
        leading_clip_id: AudioClipId,
        trailing_clip_id: AudioClipId,
        overlap_start: u64,
        overlap_end: u64,
        valid_start: u64,
        valid_end: u64,
    },
    #[error("duplicate crossfade for clips {} -> {}", leading_clip_id.get(), trailing_clip_id.get())]
    DuplicateCrossfade {
        leading_clip_id: AudioClipId,
        trailing_clip_id: AudioClipId,
    },
    #[error(
        "invalid transient confidence {value}; expected finite value within {MIN_TRANSIENT_CONFIDENCE}..={MAX_TRANSIENT_CONFIDENCE}"
    )]
    InvalidTransientConfidence { value: f64 },
    #[error("transient frame {source_frame} on clip {} exceeds asset length {asset_frame_count}", clip_id.get())]
    TransientOutOfBounds {
        clip_id: AudioClipId,
        source_frame: u64,
        asset_frame_count: u64,
    },
    #[error("transient frames on clip {} must strictly increase ({previous_frame} -> {current_frame})", clip_id.get())]
    NonMonotonicTransients {
        clip_id: AudioClipId,
        previous_frame: u64,
        current_frame: u64,
    },
    #[error("duplicate warp marker {} on clip {}", marker_id.get(), clip_id.get())]
    DuplicateWarpMarkerId {
        clip_id: AudioClipId,
        marker_id: WarpMarkerId,
    },
    #[error("warp marker {} not found on clip {}", marker_id.get(), clip_id.get())]
    WarpMarkerNotFound {
        clip_id: AudioClipId,
        marker_id: WarpMarkerId,
    },
    #[error("warp marker {} source frame {source_frame} on clip {} exceeds asset length {asset_frame_count}", marker_id.get(), clip_id.get())]
    WarpMarkerSourceOutOfBounds {
        clip_id: AudioClipId,
        marker_id: WarpMarkerId,
        source_frame: u64,
        asset_frame_count: u64,
    },
    #[error("warp marker {} target tick {target_tick} on clip {} exceeds clip duration {clip_duration_ticks}", marker_id.get(), clip_id.get())]
    WarpMarkerTargetOutOfBounds {
        clip_id: AudioClipId,
        marker_id: WarpMarkerId,
        target_tick: u64,
        clip_duration_ticks: u64,
    },
    #[error("warp markers on clip {} must have strictly increasing source frames ({previous_source_frame} -> {current_source_frame})", clip_id.get())]
    NonMonotonicWarpSource {
        clip_id: AudioClipId,
        previous_source_frame: u64,
        current_source_frame: u64,
    },
    #[error("warp markers on clip {} must have strictly increasing target ticks ({previous_target_tick} -> {current_target_tick})", clip_id.get())]
    NonMonotonicWarpTargetTick {
        clip_id: AudioClipId,
        previous_target_tick: u64,
        current_target_tick: u64,
    },
    #[error("warp markers on clip {} must have strictly increasing target frames ({previous_target_frame} -> {current_target_frame})", clip_id.get())]
    NonMonotonicWarpTargetFrame {
        clip_id: AudioClipId,
        previous_target_frame: u64,
        current_target_frame: u64,
    },
    #[error("warp segment {} -> {} on clip {} has stretch ratio {ratio} outside {min_ratio}..={max_ratio}", from_marker.get(), to_marker.get(), clip_id.get())]
    StretchRatioOutOfRange {
        clip_id: AudioClipId,
        from_marker: WarpMarkerId,
        to_marker: WarpMarkerId,
        ratio: f64,
        min_ratio: f64,
        max_ratio: f64,
    },
    #[error("project revision overflow")]
    RevisionOverflow,
    #[error("invalid audio_elastic extension payload: {reason}")]
    InvalidExtensionPayload { reason: String },
    #[error("invalid M2 audio elastic baseline scenario: {reason}")]
    InvalidBaselineScenario { reason: String },
}
