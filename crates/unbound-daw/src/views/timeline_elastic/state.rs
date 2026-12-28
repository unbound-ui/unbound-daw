use unbound_daw_core::audio_clip::AudioFadeCurve;
use unbound_daw_core::bus::TransactionBus;
use unbound_daw_core::patch::NodeRegistry;
use unbound_ui::theme::ThemeKind;

use crate::views::timeline_elastic::copy::{
    COPY_STATUS_ALL_RESET, COPY_STATUS_ANCHOR_RESET, COPY_STATUS_FADE_COMMITTED,
    COPY_STATUS_FADE_REJECTED, COPY_STATUS_RATIO_REJECTED, COPY_STATUS_READY, COPY_STATUS_REDONE,
    COPY_STATUS_UNDONE, COPY_STATUS_WARP_COMMITTED,
};
use crate::views::timeline_elastic::fade_handles::{
    preview_curvature_drag, preview_fade_in_drag, preview_fade_out_drag,
};
use crate::views::timeline_elastic::hit_test::ElasticHitTarget;
use crate::views::timeline_elastic::ops::{
    ElasticCommitError, ElasticEditIntent, apply_elastic_edit_intent,
};
use crate::views::timeline_elastic::warp_markers::{
    WarpDragPreviewResult, preview_warp_anchor_drag,
};
use crate::views::timeline_elastic::{ElasticClipOverlayModel, ElasticOverlayError};
use crate::views::viewmodel::{FrameInvalidationTracker, TimelineViewState};

#[derive(Debug, Clone, PartialEq)]
pub enum ElasticDragPreview {
    FadeIn {
        origin_ticks: u64,
        preview_ticks: u64,
    },
    FadeOut {
        origin_ticks: u64,
        preview_ticks: u64,
    },
    FadeInCurvature {
        origin_curvature: f32,
        preview_curvature: f32,
    },
    FadeOutCurvature {
        origin_curvature: f32,
        preview_curvature: f32,
    },
    WarpAnchor {
        anchor_id: u32,
        origin_target_tick: u64,
        preview_target_tick: u64,
        local_ratio: f32,
        snapped_to_grid: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimelineElasticAction {
    CycleFadeCurve,
    ToggleGridSnap,
    ResetSelectedAnchor,
    ResetAllAnchors,
    Undo,
    Redo,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimelineElasticState {
    pub theme: ThemeKind,
    pub viewport_width: f32,
    pub scale_factor: f32,
    pub snap_to_grid: bool,
    pub selected_anchor_id: Option<u32>,
    pub hovered_target: Option<ElasticHitTarget>,
    pub active_drag: Option<ElasticDragPreview>,
    pub last_status: String,
    pub last_error: Option<ElasticOverlayError>,
}

impl Default for TimelineElasticState {
    fn default() -> Self {
        Self {
            theme: ThemeKind::Dark,
            viewport_width: 1280.0,
            scale_factor: 1.0,
            snap_to_grid: true,
            selected_anchor_id: None,
            hovered_target: None,
            active_drag: None,
            last_status: COPY_STATUS_READY.to_string(),
            last_error: None,
        }
    }
}

impl TimelineElasticState {
    pub fn with_viewport(viewport_width: f32, scale_factor: f32, theme: ThemeKind) -> Self {
        Self {
            theme,
            viewport_width,
            scale_factor,
            ..Self::default()
        }
    }

    pub fn is_compact_viewport(&self) -> bool {
        self.viewport_width / self.scale_factor.max(1.0) < 960.0
    }

    pub fn begin_drag(
        &mut self,
        model: &ElasticClipOverlayModel,
        target: ElasticHitTarget,
        invalidation: &mut FrameInvalidationTracker,
    ) -> bool {
        self.last_error = None;
        let preview = match target {
            ElasticHitTarget::FadeInHandle => Some(ElasticDragPreview::FadeIn {
                origin_ticks: model.fade_in_ticks,
                preview_ticks: model.fade_in_ticks,
            }),
            ElasticHitTarget::FadeOutHandle => Some(ElasticDragPreview::FadeOut {
                origin_ticks: model.fade_out_ticks,
                preview_ticks: model.fade_out_ticks,
            }),
            ElasticHitTarget::FadeInCurveHandle => Some(ElasticDragPreview::FadeInCurvature {
                origin_curvature: model.fade_in_curvature,
                preview_curvature: model.fade_in_curvature,
            }),
            ElasticHitTarget::FadeOutCurveHandle => Some(ElasticDragPreview::FadeOutCurvature {
                origin_curvature: model.fade_out_curvature,
                preview_curvature: model.fade_out_curvature,
            }),
            ElasticHitTarget::WarpAnchor(anchor_id) => {
                self.selected_anchor_id = Some(anchor_id);
                model
                    .warp_anchors
                    .iter()
                    .find(|a| a.id == anchor_id)
                    .map(|anchor| ElasticDragPreview::WarpAnchor {
                        anchor_id,
                        origin_target_tick: anchor.target_tick,
                        preview_target_tick: anchor.target_tick,
                        local_ratio: 1.0,
                        snapped_to_grid: false,
                    })
            }
            ElasticHitTarget::TransientMarker(_) | ElasticHitTarget::CrossfadeRegion(_) => None,
        };
        if preview.is_some() {
            self.active_drag = preview;
            let _ = invalidation.notify_layout_change();
            true
        } else {
            false
        }
    }

    pub fn update_fade_drag(
        &mut self,
        model: &ElasticClipOverlayModel,
        candidate_ticks: u64,
        invalidation: &mut FrameInvalidationTracker,
    ) -> Result<(), ElasticOverlayError> {
        match &mut self.active_drag {
            Some(ElasticDragPreview::FadeIn { preview_ticks, .. }) => {
                let valid = preview_fade_in_drag(model, candidate_ticks).inspect_err(|err| {
                    self.last_error = Some(err.clone());
                    self.last_status = COPY_STATUS_FADE_REJECTED.to_string();
                })?;
                *preview_ticks = valid;
                self.last_error = None;
                let _ = invalidation.notify_layout_change();
                Ok(())
            }
            Some(ElasticDragPreview::FadeOut { preview_ticks, .. }) => {
                let valid = preview_fade_out_drag(model, candidate_ticks).inspect_err(|err| {
                    self.last_error = Some(err.clone());
                    self.last_status = COPY_STATUS_FADE_REJECTED.to_string();
                })?;
                *preview_ticks = valid;
                self.last_error = None;
                let _ = invalidation.notify_layout_change();
                Ok(())
            }
            _ => Ok(()),
        }
    }

    pub fn update_curvature_drag(
        &mut self,
        candidate_curvature: f32,
        invalidation: &mut FrameInvalidationTracker,
    ) -> Result<(), ElasticOverlayError> {
        let valid = preview_curvature_drag(candidate_curvature)?;
        match &mut self.active_drag {
            Some(ElasticDragPreview::FadeInCurvature {
                preview_curvature, ..
            })
            | Some(ElasticDragPreview::FadeOutCurvature {
                preview_curvature, ..
            }) => {
                *preview_curvature = valid;
                self.last_error = None;
                let _ = invalidation.notify_layout_change();
                Ok(())
            }
            _ => Ok(()),
        }
    }

    pub fn update_warp_drag(
        &mut self,
        model: &ElasticClipOverlayModel,
        raw_target_tick: u64,
        view_state: &TimelineViewState,
        invalidation: &mut FrameInvalidationTracker,
    ) -> Result<WarpDragPreviewResult, ElasticOverlayError> {
        let anchor_id = match self.active_drag {
            Some(ElasticDragPreview::WarpAnchor { anchor_id, .. }) => anchor_id,
            _ => return Err(ElasticOverlayError::WarpAnchorNotFound(0)),
        };
        let result = preview_warp_anchor_drag(
            model,
            anchor_id,
            raw_target_tick,
            view_state,
            self.snap_to_grid,
        )
        .inspect_err(|err| {
            self.last_error = Some(err.clone());
            self.last_status = COPY_STATUS_RATIO_REJECTED.to_string();
        })?;
        if let Some(ElasticDragPreview::WarpAnchor {
            preview_target_tick,
            local_ratio,
            snapped_to_grid,
            ..
        }) = &mut self.active_drag
        {
            *preview_target_tick = result.snapped_target_tick;
            *local_ratio = result.local_ratio;
            *snapped_to_grid = result.snapped_to_grid;
        }
        self.last_error = None;
        let _ = invalidation.notify_layout_change();
        Ok(result)
    }

    pub fn commit_drag(
        &mut self,
        model: &ElasticClipOverlayModel,
        invalidation: &mut FrameInvalidationTracker,
    ) -> Option<ElasticEditIntent> {
        let drag = self.active_drag.take()?;
        let _ = invalidation.notify_layout_change();
        match drag {
            ElasticDragPreview::FadeIn {
                origin_ticks,
                preview_ticks,
            } if preview_ticks != origin_ticks => {
                self.last_status = COPY_STATUS_FADE_COMMITTED.to_string();
                Some(ElasticEditIntent::UpdateFade {
                    track_id: model.track_id,
                    clip_id: model.clip_id,
                    fade_in_ticks: preview_ticks,
                    fade_out_ticks: model.fade_out_ticks,
                    fade_curve: model.fade_curve,
                    fade_in_curvature: model.fade_in_curvature,
                    fade_out_curvature: model.fade_out_curvature,
                })
            }
            ElasticDragPreview::FadeOut {
                origin_ticks,
                preview_ticks,
            } if preview_ticks != origin_ticks => {
                self.last_status = COPY_STATUS_FADE_COMMITTED.to_string();
                Some(ElasticEditIntent::UpdateFade {
                    track_id: model.track_id,
                    clip_id: model.clip_id,
                    fade_in_ticks: model.fade_in_ticks,
                    fade_out_ticks: preview_ticks,
                    fade_curve: model.fade_curve,
                    fade_in_curvature: model.fade_in_curvature,
                    fade_out_curvature: model.fade_out_curvature,
                })
            }
            ElasticDragPreview::FadeInCurvature {
                origin_curvature,
                preview_curvature,
            } if (preview_curvature - origin_curvature).abs() > 1e-4 => {
                self.last_status = COPY_STATUS_FADE_COMMITTED.to_string();
                Some(ElasticEditIntent::UpdateFade {
                    track_id: model.track_id,
                    clip_id: model.clip_id,
                    fade_in_ticks: model.fade_in_ticks,
                    fade_out_ticks: model.fade_out_ticks,
                    fade_curve: model.fade_curve,
                    fade_in_curvature: preview_curvature,
                    fade_out_curvature: model.fade_out_curvature,
                })
            }
            ElasticDragPreview::FadeOutCurvature {
                origin_curvature,
                preview_curvature,
            } if (preview_curvature - origin_curvature).abs() > 1e-4 => {
                self.last_status = COPY_STATUS_FADE_COMMITTED.to_string();
                Some(ElasticEditIntent::UpdateFade {
                    track_id: model.track_id,
                    clip_id: model.clip_id,
                    fade_in_ticks: model.fade_in_ticks,
                    fade_out_ticks: model.fade_out_ticks,
                    fade_curve: model.fade_curve,
                    fade_in_curvature: model.fade_in_curvature,
                    fade_out_curvature: preview_curvature,
                })
            }
            ElasticDragPreview::WarpAnchor {
                anchor_id,
                origin_target_tick,
                preview_target_tick,
                local_ratio,
                snapped_to_grid,
            } if preview_target_tick != origin_target_tick => {
                self.last_status = COPY_STATUS_WARP_COMMITTED.to_string();
                Some(ElasticEditIntent::MoveWarpAnchor {
                    track_id: model.track_id,
                    clip_id: model.clip_id,
                    anchor_id,
                    target_tick: preview_target_tick,
                    local_ratio_milli: (local_ratio * 1000.0).round() as u32,
                    snapped_to_grid,
                })
            }
            _ => None,
        }
    }

    pub fn cancel_drag(&mut self, invalidation: &mut FrameInvalidationTracker) {
        if self.active_drag.take().is_some() {
            let _ = invalidation.notify_layout_change();
        }
    }

    pub fn resolved_preview_model(
        &self,
        model: &ElasticClipOverlayModel,
    ) -> ElasticClipOverlayModel {
        let mut out = model.clone();
        match self.active_drag {
            Some(ElasticDragPreview::FadeIn { preview_ticks, .. }) => {
                out.fade_in_ticks = preview_ticks;
            }
            Some(ElasticDragPreview::FadeOut { preview_ticks, .. }) => {
                out.fade_out_ticks = preview_ticks;
            }
            Some(ElasticDragPreview::FadeInCurvature {
                preview_curvature, ..
            }) => {
                out.fade_in_curvature = preview_curvature;
            }
            Some(ElasticDragPreview::FadeOutCurvature {
                preview_curvature, ..
            }) => {
                out.fade_out_curvature = preview_curvature;
            }
            Some(ElasticDragPreview::WarpAnchor {
                anchor_id,
                preview_target_tick,
                ..
            }) => {
                if let Some(anchor) = out.warp_anchors.iter_mut().find(|a| a.id == anchor_id) {
                    anchor.target_tick = preview_target_tick;
                }
            }
            None => {}
        }
        out
    }

    pub fn execute_action_on_bus(
        &mut self,
        bus: &mut TransactionBus,
        registry: &dyn NodeRegistry,
        model: &ElasticClipOverlayModel,
        action: TimelineElasticAction,
        invalidation: &mut FrameInvalidationTracker,
    ) -> Result<bool, ElasticCommitError> {
        match action {
            TimelineElasticAction::ToggleGridSnap => {
                self.snap_to_grid = !self.snap_to_grid;
                let _ = invalidation.notify_layout_change();
                Ok(true)
            }
            TimelineElasticAction::CycleFadeCurve => {
                let next_curve = match model.fade_curve {
                    AudioFadeCurve::Linear => AudioFadeCurve::EqualPower,
                    AudioFadeCurve::EqualPower => AudioFadeCurve::Exponential,
                    AudioFadeCurve::Exponential => AudioFadeCurve::Linear,
                };
                let intent = ElasticEditIntent::UpdateFade {
                    track_id: model.track_id,
                    clip_id: model.clip_id,
                    fade_in_ticks: model.fade_in_ticks,
                    fade_out_ticks: model.fade_out_ticks,
                    fade_curve: next_curve,
                    fade_in_curvature: model.fade_in_curvature,
                    fade_out_curvature: model.fade_out_curvature,
                };
                apply_elastic_edit_intent(bus, registry, &intent)?;
                self.last_status = COPY_STATUS_FADE_COMMITTED.to_string();
                let _ = invalidation.notify_layout_change();
                Ok(true)
            }
            TimelineElasticAction::ResetSelectedAnchor => {
                let Some(anchor_id) = self
                    .selected_anchor_id
                    .or_else(|| model.warp_anchors.first().map(|a| a.id))
                else {
                    return Ok(false);
                };
                let intent = ElasticEditIntent::ResetWarpAnchor {
                    track_id: model.track_id,
                    clip_id: model.clip_id,
                    anchor_id,
                };
                apply_elastic_edit_intent(bus, registry, &intent)?;
                self.last_status = COPY_STATUS_ANCHOR_RESET.to_string();
                let _ = invalidation.notify_layout_change();
                Ok(true)
            }
            TimelineElasticAction::ResetAllAnchors => {
                let intent = ElasticEditIntent::ResetAllWarpAnchors {
                    track_id: model.track_id,
                    clip_id: model.clip_id,
                };
                apply_elastic_edit_intent(bus, registry, &intent)?;
                self.last_status = COPY_STATUS_ALL_RESET.to_string();
                let _ = invalidation.notify_layout_change();
                Ok(true)
            }
            TimelineElasticAction::Undo => {
                if bus.can_undo() {
                    let _ = bus.undo()?;
                    self.last_status = COPY_STATUS_UNDONE.to_string();
                    let _ = invalidation.notify_layout_change();
                    Ok(true)
                } else {
                    Ok(false)
                }
            }
            TimelineElasticAction::Redo => {
                if bus.can_redo() {
                    let _ = bus.redo()?;
                    self.last_status = COPY_STATUS_REDONE.to_string();
                    let _ = invalidation.notify_layout_change();
                    Ok(true)
                } else {
                    Ok(false)
                }
            }
        }
    }
}
