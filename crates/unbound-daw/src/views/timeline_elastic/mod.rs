pub mod copy;
pub mod fade_handles;
pub mod hit_test;
pub mod ops;
pub mod state;
pub mod view;
pub mod warp_markers;

use serde::{Deserialize, Serialize};
use thiserror::Error;
use unbound_daw_core::audio_clip::{AudioClip, AudioFadeCurve};
use unbound_daw_core::id::{AudioClipId, TrackId};
use unbound_daw_core::tempo_map::{AudioStretchMode, StretchRatioMilli};

pub use copy::*;
pub use fade_handles::*;
pub use hit_test::*;
pub use ops::*;
pub use state::*;
pub use view::*;
pub use warp_markers::*;

pub const EXTRA_FIELD_FADE_IN_CURVATURE: &str = "elastic_fade_in_curvature";
pub const EXTRA_FIELD_FADE_OUT_CURVATURE: &str = "elastic_fade_out_curvature";
pub const EXTRA_FIELD_TRANSIENTS_TICKS: &str = "elastic_transients_ticks";
pub const EXTRA_FIELD_WARP_ANCHORS: &str = "elastic_warp_anchors";

#[derive(Debug, Clone, PartialEq, Error)]
pub enum ElasticOverlayError {
    #[error("音频片段时长必须大于零")]
    ZeroClipDuration,
    #[error("淡入与淡出总时长超过片段长度")]
    FadeExceedsClipDuration {
        fade_in_ticks: u64,
        fade_out_ticks: u64,
        clip_duration_ticks: u64,
    },
    #[error("淡化曲率超出合法范围")]
    InvalidCurvature(f32),
    #[error("交叉淡化区间非法")]
    InvalidCrossfadeRange { start_tick: u64, end_tick: u64 },
    #[error("瞬态标记超出音频片段范围")]
    TransientOutOfBounds {
        transient_offset_tick: u64,
        clip_duration_ticks: u64,
    },
    #[error("弹性锚点编号不存在")]
    WarpAnchorNotFound(u32),
    #[error("弹性锚点位置超出音频片段范围")]
    WarpAnchorOutOfBounds {
        anchor_id: u32,
        target_tick: u64,
        clip_start_tick: u64,
        clip_end_tick: u64,
    },
    #[error("弹性锚点序列未保持严格单调递增")]
    WarpAnchorsNotMonotonic,
    #[error("局部变速倍率超出安全范围")]
    StretchRatioOutOfRange {
        anchor_id: u32,
        ratio: f32,
        min: f32,
        max: f32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrossfadeOverlapRegion {
    pub start_tick: u64,
    pub end_tick: u64,
    pub neighbor_clip_id: AudioClipId,
    pub curve: AudioFadeCurve,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WarpAnchorPoint {
    pub id: u32,
    pub source_tick: u64,
    pub target_tick: u64,
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ElasticClipOverlayModel {
    pub track_id: TrackId,
    pub clip_id: AudioClipId,
    pub clip_start_tick: u64,
    pub clip_duration_ticks: u64,
    pub fade_in_ticks: u64,
    pub fade_out_ticks: u64,
    pub fade_curve: AudioFadeCurve,
    pub fade_in_curvature: f32,
    pub fade_out_curvature: f32,
    pub crossfades: Vec<CrossfadeOverlapRegion>,
    pub transients_ticks: Vec<u64>,
    pub warp_anchors: Vec<WarpAnchorPoint>,
    pub stretch_mode: AudioStretchMode,
    pub stretch_ratio_milli: StretchRatioMilli,
}

impl ElasticClipOverlayModel {
    pub fn from_audio_clip(
        track_id: TrackId,
        clip: &AudioClip,
        fade_in_curvature: f32,
        fade_out_curvature: f32,
        crossfades: Vec<CrossfadeOverlapRegion>,
        transients_ticks: Vec<u64>,
        warp_anchors: Vec<WarpAnchorPoint>,
    ) -> Result<Self, ElasticOverlayError> {
        let model = Self {
            track_id,
            clip_id: clip.id,
            clip_start_tick: clip.start.get(),
            clip_duration_ticks: clip.duration.get(),
            fade_in_ticks: clip.fade_in_ticks,
            fade_out_ticks: clip.fade_out_ticks,
            fade_curve: clip.fade_curve,
            fade_in_curvature,
            fade_out_curvature,
            crossfades,
            transients_ticks,
            warp_anchors,
            stretch_mode: clip.stretch_mode,
            stretch_ratio_milli: clip.stretch_ratio_milli,
        };
        model.validate()?;
        Ok(model)
    }

    pub fn from_audio_clip_persisted(
        track_id: TrackId,
        clip: &AudioClip,
        crossfades: Vec<CrossfadeOverlapRegion>,
    ) -> Result<Self, ElasticOverlayError> {
        let fade_in_curvature = clip
            .extra_fields
            .get(EXTRA_FIELD_FADE_IN_CURVATURE)
            .and_then(serde_json::Value::as_f64)
            .map_or(0.0, |v| v as f32);
        let fade_out_curvature = clip
            .extra_fields
            .get(EXTRA_FIELD_FADE_OUT_CURVATURE)
            .and_then(serde_json::Value::as_f64)
            .map_or(0.0, |v| v as f32);
        let transients_ticks = clip
            .extra_fields
            .get(EXTRA_FIELD_TRANSIENTS_TICKS)
            .and_then(|v| serde_json::from_value::<Vec<u64>>(v.clone()).ok())
            .unwrap_or_default();
        let warp_anchors = clip
            .extra_fields
            .get(EXTRA_FIELD_WARP_ANCHORS)
            .and_then(|v| serde_json::from_value::<Vec<WarpAnchorPoint>>(v.clone()).ok())
            .unwrap_or_default();

        Self::from_audio_clip(
            track_id,
            clip,
            fade_in_curvature,
            fade_out_curvature,
            crossfades,
            transients_ticks,
            warp_anchors,
        )
    }

    pub fn validate(&self) -> Result<(), ElasticOverlayError> {
        if self.clip_duration_ticks == 0 {
            return Err(ElasticOverlayError::ZeroClipDuration);
        }
        if self.fade_in_ticks.saturating_add(self.fade_out_ticks) > self.clip_duration_ticks {
            return Err(ElasticOverlayError::FadeExceedsClipDuration {
                fade_in_ticks: self.fade_in_ticks,
                fade_out_ticks: self.fade_out_ticks,
                clip_duration_ticks: self.clip_duration_ticks,
            });
        }
        if !self.fade_in_curvature.is_finite()
            || !(MIN_CURVATURE..=MAX_CURVATURE).contains(&self.fade_in_curvature)
        {
            return Err(ElasticOverlayError::InvalidCurvature(
                self.fade_in_curvature,
            ));
        }
        if !self.fade_out_curvature.is_finite()
            || !(MIN_CURVATURE..=MAX_CURVATURE).contains(&self.fade_out_curvature)
        {
            return Err(ElasticOverlayError::InvalidCurvature(
                self.fade_out_curvature,
            ));
        }
        let clip_end = self
            .clip_start_tick
            .saturating_add(self.clip_duration_ticks);
        for cf in &self.crossfades {
            if cf.end_tick <= cf.start_tick
                || cf.start_tick < self.clip_start_tick
                || cf.end_tick > clip_end
            {
                return Err(ElasticOverlayError::InvalidCrossfadeRange {
                    start_tick: cf.start_tick,
                    end_tick: cf.end_tick,
                });
            }
        }
        for &offset in &self.transients_ticks {
            if offset > self.clip_duration_ticks {
                return Err(ElasticOverlayError::TransientOutOfBounds {
                    transient_offset_tick: offset,
                    clip_duration_ticks: self.clip_duration_ticks,
                });
            }
        }
        let mut prev_src: Option<u64> = None;
        let mut prev_dst: Option<u64> = None;
        for anchor in &self.warp_anchors {
            if anchor.source_tick > self.clip_duration_ticks
                || anchor.target_tick < self.clip_start_tick
                || anchor.target_tick > clip_end
            {
                return Err(ElasticOverlayError::WarpAnchorOutOfBounds {
                    anchor_id: anchor.id,
                    target_tick: anchor.target_tick,
                    clip_start_tick: self.clip_start_tick,
                    clip_end_tick: clip_end,
                });
            }
            if prev_src.is_some_and(|p| anchor.source_tick <= p)
                || prev_dst.is_some_and(|p| anchor.target_tick <= p)
            {
                return Err(ElasticOverlayError::WarpAnchorsNotMonotonic);
            }
            prev_src = Some(anchor.source_tick);
            prev_dst = Some(anchor.target_tick);
        }
        Ok(())
    }
}
