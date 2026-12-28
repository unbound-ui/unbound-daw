use unbound_app::prelude::DirtyFlags;

use crate::app::{DawApp, DawAppState};
use crate::views::layout::ToastNotice;
use crate::views::piano_roll_expr::PianoRollExprAction;
use crate::views::timeline_elastic::{ElasticClipOverlayModel, TimelineElasticAction};

impl DawApp {
    pub fn apply_piano_roll_expr_action(
        &mut self,
        state: &mut DawAppState,
        action: PianoRollExprAction,
    ) -> DirtyFlags {
        state.notice_message = None;
        let project = self.bridge.active_project();
        let selected_track = self
            .workspace
            .timeline
            .selected_track_id
            .or_else(|| project.tracks.keys().next().copied());
        let active_clip = selected_track.and_then(|tid| {
            let track = project.tracks.get(&tid)?;
            self.workspace
                .timeline
                .selected_clip_id
                .and_then(|cid| track.clips.get(&cid).map(|c| (tid, c.id)))
                .or_else(|| track.clips.values().next().map(|c| (tid, c.id)))
        });
        let Some((track_id, clip_id)) = active_clip else {
            return DirtyFlags::NONE;
        };
        let result = self.bridge.execute_piano_roll_expr_action(
            &mut self.workspace.piano_roll_expr,
            track_id,
            clip_id,
            &mut self.workspace.piano_roll.selected_notes,
            action,
        );
        match result {
            Ok(_) => {
                state.snapshot = self.bridge.snapshot();
                self.sync_workspace_from_bridge();
                if let Some(status) = self.workspace.piano_roll_expr.last_status.clone() {
                    self.workspace.layout.toast_notice = Some(ToastNotice {
                        message: status,
                        detail: None,
                        is_error: false,
                    });
                }
            }
            Err(err) => {
                state.notice_message = Some(err.to_string());
                self.workspace.layout.toast_notice = Some(ToastNotice {
                    message: err.to_string(),
                    detail: None,
                    is_error: true,
                });
            }
        }
        DirtyFlags::PAINT | DirtyFlags::LAYOUT
    }

    pub fn apply_timeline_elastic_action(
        &mut self,
        state: &mut DawAppState,
        action: TimelineElasticAction,
    ) -> DirtyFlags {
        state.notice_message = None;
        let project = self.bridge.active_project();
        let selected_track = self
            .workspace
            .timeline
            .selected_track_id
            .or_else(|| project.tracks.keys().next().copied());
        let active_audio = selected_track
            .and_then(|tid| {
                project
                    .tracks
                    .get(&tid)
                    .and_then(|t| t.audio_clips.values().next().map(|c| (tid, c)))
            })
            .or_else(|| {
                project
                    .tracks
                    .iter()
                    .find_map(|(&tid, t)| t.audio_clips.values().next().map(|c| (tid, c)))
            });
        let Some((track_id, clip)) = active_audio else {
            return DirtyFlags::NONE;
        };
        let Ok(model) =
            ElasticClipOverlayModel::from_audio_clip_persisted(track_id, clip, Vec::new())
        else {
            return DirtyFlags::NONE;
        };
        let result = self.bridge.execute_timeline_elastic_action(
            &mut self.workspace.timeline_elastic,
            &model,
            action,
            &mut self.workspace.invalidation,
        );
        match result {
            Ok(_) => {
                state.snapshot = self.bridge.snapshot();
                self.sync_workspace_from_bridge();
                let status = self.workspace.timeline_elastic.last_status.clone();
                if !status.is_empty() {
                    self.workspace.layout.toast_notice = Some(ToastNotice {
                        message: status,
                        detail: None,
                        is_error: false,
                    });
                }
            }
            Err(err) => {
                state.notice_message = Some(err.to_string());
                self.workspace.layout.toast_notice = Some(ToastNotice {
                    message: err.to_string(),
                    detail: None,
                    is_error: true,
                });
            }
        }
        DirtyFlags::PAINT | DirtyFlags::LAYOUT
    }
}
