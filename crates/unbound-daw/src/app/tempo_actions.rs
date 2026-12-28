use unbound_app::prelude::DirtyFlags;
use unbound_daw_core::bus::Actor;
use unbound_daw_core::id::ClipId;
use unbound_daw_core::tempo_map::{AudioStretchMode, TempoCurve};
use unbound_daw_core::tempo_ops::{TempoWriteOp, TimeSignatureWriteOp};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, Tick, TimeSignature};

use crate::app::{DawApp, DawAppState};
use crate::views::layout::ToastNotice;
use crate::views::shortcuts::{FocusTransitionOutcome, NativeFocusEvent};
use crate::views::tempo_track::{
    KEY_TEMPO_ADD_POINT_BTN, KEY_TEMPO_ADD_TS_BTN, KEY_TEMPO_CURVE_LINEAR_BTN,
    KEY_TEMPO_CURVE_STEP_BTN, KEY_TEMPO_REMOVE_POINT_BTN, KEY_TEMPO_STRETCH_OFF_BTN,
    KEY_TEMPO_STRETCH_TRANSIENT_BTN, KEY_TEMPO_STRETCH_WSOLA_BTN, KEY_TEMPO_TRACK_TOGGLE_BTN,
    TempoTrackAction, dispatch_tempo_track_action,
};

impl DawApp {
    pub fn apply_native_focus_event(&mut self, event: NativeFocusEvent) -> FocusTransitionOutcome {
        self.workspace
            .text_input_focus
            .reduce_daw_focus_event(event)
    }

    pub fn apply_tempo_track_action(
        &mut self,
        state: &mut DawAppState,
        action: TempoTrackAction,
    ) -> DirtyFlags {
        match dispatch_tempo_track_action(self.bridge.as_mut(), action, Actor::Human) {
            Ok(snapshot) => {
                state.snapshot = snapshot;
                self.sync_workspace_from_bridge();
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            Err(err) => {
                state.notice_message = Some(err.to_string());
                self.workspace.layout.toast_notice = Some(ToastNotice {
                    message: err.to_string(),
                    detail: None,
                    is_error: true,
                });
                DirtyFlags::PAINT
            }
        }
    }

    pub(crate) fn handle_tempo_track_click(
        &mut self,
        state: &mut DawAppState,
        node: u64,
    ) -> Option<DirtyFlags> {
        match node {
            KEY_TEMPO_TRACK_TOGGLE_BTN => {
                self.workspace.tempo_track.expanded = !self.workspace.tempo_track.expanded;
                Some(DirtyFlags::PAINT | DirtyFlags::LAYOUT)
            }
            KEY_TEMPO_CURVE_STEP_BTN => {
                self.workspace.tempo_track.pending_curve = TempoCurve::Step;
                Some(DirtyFlags::PAINT)
            }
            KEY_TEMPO_CURVE_LINEAR_BTN => {
                self.workspace.tempo_track.pending_curve = TempoCurve::Linear;
                Some(DirtyFlags::PAINT)
            }
            KEY_TEMPO_ADD_POINT_BTN => {
                let bpm_val = self
                    .workspace
                    .tempo_track
                    .bpm_input_text
                    .trim()
                    .parse::<f64>()
                    .unwrap_or(120.0)
                    .clamp(20.0, 300.0);
                let Ok(bpm_milli) = BpmMilli::new((bpm_val * 1000.0).round() as u32)
                    .or_else(|_| BpmMilli::new(120_000))
                else {
                    return Some(DirtyFlags::NONE);
                };
                let tick = Tick::new(state.snapshot.playhead_tick);
                let curve = self.workspace.tempo_track.pending_curve;
                let op = TempoWriteOp::UpsertPoint {
                    tick,
                    bpm_milli,
                    curve,
                };
                self.workspace.tempo_track.selected_tempo_tick = Some(tick.get());
                Some(self.apply_tempo_track_action(state, TempoTrackAction::ApplyTempoOp(op)))
            }
            KEY_TEMPO_REMOVE_POINT_BTN => {
                let tick = self
                    .workspace
                    .tempo_track
                    .selected_tempo_tick
                    .unwrap_or(state.snapshot.playhead_tick);
                if tick == 0 {
                    return Some(DirtyFlags::NONE);
                }
                let op = TempoWriteOp::RemovePoint {
                    tick: Tick::new(tick),
                };
                self.workspace.tempo_track.selected_tempo_tick = None;
                Some(self.apply_tempo_track_action(state, TempoTrackAction::ApplyTempoOp(op)))
            }
            KEY_TEMPO_ADD_TS_BTN => {
                let numerator = self.workspace.tempo_track.pending_ts_numerator.clamp(1, 32);
                let denominator = match self.workspace.tempo_track.pending_ts_denominator {
                    1 => BeatUnit::Whole,
                    2 => BeatUnit::Half,
                    8 => BeatUnit::Eighth,
                    16 => BeatUnit::Sixteenth,
                    _ => BeatUnit::Quarter,
                };
                let Ok(time_signature) = TimeSignature::new(numerator, denominator)
                    .or_else(|_| TimeSignature::new(4, BeatUnit::Quarter))
                else {
                    return Some(DirtyFlags::NONE);
                };
                let tick = Tick::new(state.snapshot.playhead_tick);
                let op = TimeSignatureWriteOp::UpsertPoint {
                    tick,
                    time_signature,
                };
                self.workspace.tempo_track.selected_time_signature_tick = Some(tick.get());
                Some(
                    self.apply_tempo_track_action(
                        state,
                        TempoTrackAction::ApplyTimeSignatureOp(op),
                    ),
                )
            }
            KEY_TEMPO_STRETCH_OFF_BTN => {
                Some(self.apply_stretch_mode_for_selection(state, AudioStretchMode::Off))
            }
            KEY_TEMPO_STRETCH_WSOLA_BTN => {
                Some(self.apply_stretch_mode_for_selection(state, AudioStretchMode::Wsola))
            }
            KEY_TEMPO_STRETCH_TRANSIENT_BTN => {
                Some(self.apply_stretch_mode_for_selection(
                    state,
                    AudioStretchMode::TransientPhaseVocoder,
                ))
            }
            _ => None,
        }
    }

    fn apply_stretch_mode_for_selection(
        &mut self,
        state: &mut DawAppState,
        mode: AudioStretchMode,
    ) -> DirtyFlags {
        self.workspace.tempo_track.selected_stretch_mode = mode;
        let project = self.bridge.active_project();
        let target = self
            .workspace
            .timeline
            .selected_track_id
            .and_then(|tid| {
                project
                    .tracks
                    .get(&tid)
                    .and_then(|t| t.audio_clips.keys().next().copied())
                    .map(|cid| (tid, ClipId::new(cid.get())))
            })
            .or_else(|| {
                project.tracks.iter().find_map(|(tid, t)| {
                    t.audio_clips
                        .keys()
                        .next()
                        .copied()
                        .map(|cid| (*tid, ClipId::new(cid.get())))
                })
            });
        let Some((track_id, clip_id)) = target else {
            return DirtyFlags::PAINT;
        };
        self.apply_tempo_track_action(
            state,
            TempoTrackAction::SetAudioClipStretchMode {
                track_id,
                clip_id,
                mode,
                ratio_milli: None,
            },
        )
    }
}
