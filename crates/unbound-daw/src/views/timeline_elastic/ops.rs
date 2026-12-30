use thiserror::Error;
use unbound_daw_core::audio_clip::AudioFadeCurve;
use unbound_daw_core::bus::{Actor, BusError, Command, CommitOutcome, Transaction, TransactionBus};
use unbound_daw_core::id::{AudioClipId, TrackId, TransactionId};
use unbound_daw_core::patch::{NodeRegistry, NonEmptyString};
use unbound_daw_core::tempo_map::{AudioStretchMode, StretchRatioMilli};

use crate::views::timeline_elastic::fade_handles::preview_curvature_drag;
use crate::views::timeline_elastic::{
    EXTRA_FIELD_FADE_IN_CURVATURE, EXTRA_FIELD_FADE_OUT_CURVATURE, EXTRA_FIELD_WARP_ANCHORS,
    ElasticOverlayError, WarpAnchorPoint,
};

#[derive(Debug, Error)]
pub enum ElasticCommitError {
    #[error(transparent)]
    Validation(#[from] ElasticOverlayError),
    #[error(transparent)]
    Bus(#[from] BusError),
    #[error("未找到对应的音频片段")]
    ClipNotFound {
        track_id: TrackId,
        clip_id: AudioClipId,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum ElasticEditIntent {
    UpdateFade {
        track_id: TrackId,
        clip_id: AudioClipId,
        fade_in_ticks: u64,
        fade_out_ticks: u64,
        fade_curve: AudioFadeCurve,
        fade_in_curvature: f32,
        fade_out_curvature: f32,
    },
    MoveWarpAnchor {
        track_id: TrackId,
        clip_id: AudioClipId,
        anchor_id: u32,
        target_tick: u64,
        local_ratio_milli: u32,
        snapped_to_grid: bool,
    },
    ResetWarpAnchor {
        track_id: TrackId,
        clip_id: AudioClipId,
        anchor_id: u32,
    },
    ResetAllWarpAnchors {
        track_id: TrackId,
        clip_id: AudioClipId,
    },
}

pub fn apply_elastic_edit_intent(
    bus: &mut TransactionBus,
    registry: &dyn NodeRegistry,
    intent: &ElasticEditIntent,
) -> Result<CommitOutcome, ElasticCommitError> {
    let snapshot = bus.snapshot();
    let (track_id, clip_id) = match intent {
        ElasticEditIntent::UpdateFade {
            track_id, clip_id, ..
        }
        | ElasticEditIntent::MoveWarpAnchor {
            track_id, clip_id, ..
        }
        | ElasticEditIntent::ResetWarpAnchor {
            track_id, clip_id, ..
        }
        | ElasticEditIntent::ResetAllWarpAnchors {
            track_id, clip_id, ..
        } => (*track_id, *clip_id),
    };

    let mut updated_clip = snapshot
        .tracks
        .get(&track_id)
        .and_then(|t| t.audio_clips.get(&clip_id))
        .cloned()
        .ok_or(ElasticCommitError::ClipNotFound { track_id, clip_id })?;

    let label_text = match intent {
        ElasticEditIntent::UpdateFade {
            fade_in_ticks,
            fade_out_ticks,
            fade_curve,
            fade_in_curvature,
            fade_out_curvature,
            ..
        } => {
            if fade_in_ticks.saturating_add(*fade_out_ticks) > updated_clip.duration.get() {
                return Err(ElasticCommitError::Validation(
                    ElasticOverlayError::FadeExceedsClipDuration {
                        fade_in_ticks: *fade_in_ticks,
                        fade_out_ticks: *fade_out_ticks,
                        clip_duration_ticks: updated_clip.duration.get(),
                    },
                ));
            }
            let c_in = preview_curvature_drag(*fade_in_curvature)?;
            let c_out = preview_curvature_drag(*fade_out_curvature)?;
            updated_clip.fade_in_ticks = *fade_in_ticks;
            updated_clip.fade_out_ticks = *fade_out_ticks;
            updated_clip.fade_curve = *fade_curve;
            updated_clip.extra_fields.insert(
                EXTRA_FIELD_FADE_IN_CURVATURE.to_string(),
                serde_json::json!(c_in),
            );
            updated_clip.extra_fields.insert(
                EXTRA_FIELD_FADE_OUT_CURVATURE.to_string(),
                serde_json::json!(c_out),
            );
            "调节音频淡入淡出"
        }
        ElasticEditIntent::MoveWarpAnchor {
            anchor_id,
            target_tick,
            local_ratio_milli,
            ..
        } => {
            let mut anchors: Vec<WarpAnchorPoint> = updated_clip
                .extra_fields
                .get(EXTRA_FIELD_WARP_ANCHORS)
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or_default();
            let Some(anchor) = anchors.iter_mut().find(|a| a.id == *anchor_id) else {
                return Err(ElasticCommitError::Validation(
                    ElasticOverlayError::WarpAnchorNotFound(*anchor_id),
                ));
            };
            anchor.target_tick = *target_tick;
            updated_clip.extra_fields.insert(
                EXTRA_FIELD_WARP_ANCHORS.to_string(),
                serde_json::to_value(&anchors).unwrap_or_default(),
            );
            if updated_clip.stretch_mode == AudioStretchMode::Off {
                updated_clip.stretch_mode = AudioStretchMode::TransientPhaseVocoder;
            }
            if let Ok(ratio) = StretchRatioMilli::new(*local_ratio_milli) {
                updated_clip.stretch_ratio_milli = ratio;
            }
            "调整弹性节拍锚点"
        }
        ElasticEditIntent::ResetWarpAnchor { anchor_id, .. } => {
            let mut anchors: Vec<WarpAnchorPoint> = updated_clip
                .extra_fields
                .get(EXTRA_FIELD_WARP_ANCHORS)
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or_default();
            let Some(anchor) = anchors.iter_mut().find(|a| a.id == *anchor_id) else {
                return Err(ElasticCommitError::Validation(
                    ElasticOverlayError::WarpAnchorNotFound(*anchor_id),
                ));
            };
            anchor.target_tick = updated_clip.start.get().saturating_add(anchor.source_tick);
            updated_clip.extra_fields.insert(
                EXTRA_FIELD_WARP_ANCHORS.to_string(),
                serde_json::to_value(&anchors).unwrap_or_default(),
            );
            "复位单个弹性锚点"
        }
        ElasticEditIntent::ResetAllWarpAnchors { .. } => {
            let mut anchors: Vec<WarpAnchorPoint> = updated_clip
                .extra_fields
                .get(EXTRA_FIELD_WARP_ANCHORS)
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or_default();
            let clip_start = updated_clip.start.get();
            for anchor in &mut anchors {
                anchor.target_tick = clip_start.saturating_add(anchor.source_tick);
            }
            updated_clip.extra_fields.insert(
                EXTRA_FIELD_WARP_ANCHORS.to_string(),
                serde_json::to_value(&anchors).unwrap_or_default(),
            );
            updated_clip.stretch_ratio_milli = StretchRatioMilli::UNITY;
            "复位全部弹性锚点"
        }
    };

    let tx_id = TransactionId::new(snapshot.id_allocator.peek_next().saturating_add(1));
    let label = NonEmptyString::new(label_text)
        .or_else(|_| NonEmptyString::new("音频弹性编辑"))
        .map_err(|_| BusError::EmptyTransaction)?;
    let outcome = bus.dispatch(
        Transaction {
            id: tx_id,
            actor: Actor::Human,
            label,
            commands: vec![Command::UpdateAudioClip {
                track_id,
                clip: updated_clip,
            }],
        },
        registry,
    )?;
    Ok(outcome)
}
