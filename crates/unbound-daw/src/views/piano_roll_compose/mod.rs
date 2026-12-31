pub mod copy;
pub mod ghost_notes;
pub mod musical_tools;
pub mod scale_fold;
pub mod toolbar;

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role, TextStyle, ui_key};
use unbound_daw_core::bus::{BusError, CommitOutcome, TransactionBus};
use unbound_daw_core::id::{ClipId, NoteId, TrackId};
use unbound_daw_core::model::{MidiClip, Project};
use unbound_daw_core::patch::NodeRegistry;
use unbound_daw_core::timebase::PPQ;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::{ThemeKind, Token};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

pub use copy::UI_COPY_CATALOG;
pub use ghost_notes::{
    DEFAULT_GHOST_OPACITY, GhostNoteItem, GhostNotesConfig, GhostOverlayGeometry,
    GhostTrackSwitchTarget, MAX_GHOST_OPACITY, MIN_GHOST_OPACITY, collect_cross_track_ghost_notes,
    hit_test_ghost_note_for_double_click, push_cross_track_ghost_draw_commands,
    push_cross_track_ghost_draw_commands_for_theme,
    push_cross_track_ghost_draw_commands_with_tokens,
};
pub use musical_tools::{
    DEFAULT_CHORD_WINDOW_TICKS, DEFAULT_STRUM_STEP_TICKS, InvertConfig, InvertPivotMode,
    LegatoConfig, MAX_STRUM_STEP_TICKS, MAX_VELOCITY_SLOPE_PCT, MIDI_VELOCITY_MAX,
    MIDI_VELOCITY_MIN, MIN_STRUM_STEP_TICKS, MIN_VELOCITY_SLOPE_PCT, StrumConfig, StrumDirection,
    TransposeMode, commit_compose_invert, commit_compose_legato, commit_compose_strum,
    commit_compose_transpose,
};
pub use scale_fold::{
    ComposeScaleKind, MIDI_MAX_PITCH, MIDI_PITCH_COUNT, ScaleFoldConfig, ScaleFoldMap,
    ScaleOverlayGeometry, ScaleSpec, push_scale_highlight_and_fold_commands,
    push_scale_highlight_and_fold_commands_for_theme,
    push_scale_highlight_and_fold_commands_with_tokens,
};
pub use toolbar::{
    COMPOSE_NARROW_VIEWPORT_PX, ComposeToolbarProps, KEY_COMPOSE_CANVAS, KEY_COMPOSE_FOLD_BTN,
    KEY_COMPOSE_GHOST_ALL_OFF_BTN, KEY_COMPOSE_GHOST_ALL_ON_BTN, KEY_COMPOSE_GHOST_TOGGLE_BTN,
    KEY_COMPOSE_HIGHLIGHT_BTN, KEY_COMPOSE_INVERT_APPLY_BTN, KEY_COMPOSE_INVERT_PIVOT_BTN,
    KEY_COMPOSE_INVERT_SNAP_BTN, KEY_COMPOSE_LEGATO_BTN, KEY_COMPOSE_PRESERVE_OUT_BTN,
    KEY_COMPOSE_REDO_BTN, KEY_COMPOSE_ROOT_NEXT_BTN, KEY_COMPOSE_ROOT_PREV_BTN,
    KEY_COMPOSE_STRUM_APPLY_BTN, KEY_COMPOSE_STRUM_DIR_BTN, KEY_COMPOSE_STRUM_SLOPE_DEC_BTN,
    KEY_COMPOSE_STRUM_SLOPE_INC_BTN, KEY_COMPOSE_STRUM_STEP_DEC_BTN,
    KEY_COMPOSE_STRUM_STEP_INC_BTN, KEY_COMPOSE_TOOLBAR_ROOT,
    KEY_COMPOSE_TRANSPOSE_DEGREE_DOWN_BTN, KEY_COMPOSE_TRANSPOSE_DEGREE_UP_BTN,
    KEY_COMPOSE_TRANSPOSE_OCT_DOWN_BTN, KEY_COMPOSE_TRANSPOSE_OCT_UP_BTN,
    KEY_COMPOSE_TRANSPOSE_SEMI_DOWN_BTN, KEY_COMPOSE_TRANSPOSE_SEMI_UP_BTN, KEY_COMPOSE_UNDO_BTN,
    PianoRollComposeAction, build_piano_roll_compose_toolbar,
    build_piano_roll_compose_toolbar_for_theme, ghost_track_chip_key,
    resolve_compose_toolbar_theme_id,
};

use crate::views::piano_roll_compose::copy::{
    COPY_ACC_CANVAS, COPY_EMPTY_CLIP_HINT, COPY_STATUS_FOLD_DISABLED, COPY_STATUS_FOLD_ENABLED,
    COPY_STATUS_GHOST_UPDATED, COPY_STATUS_INVERT_APPLIED, COPY_STATUS_LEGATO_APPLIED,
    COPY_STATUS_NO_CHANGE, COPY_STATUS_REDONE, COPY_STATUS_STRUM_APPLIED,
    COPY_STATUS_TRACK_SWITCHED, COPY_STATUS_TRANSPOSE_APPLIED, COPY_STATUS_UNDONE,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};
use crate::views::tracks::is_dark_theme;
use crate::views::viewmodel::{
    DEFAULT_PIANO_KEY_WIDTH_PX, MAX_FRAME_PRIMITIVES_BUDGET, PianoRollViewState,
};

#[derive(Debug, Clone, PartialEq)]
pub struct PianoRollComposeState {
    pub scale_fold: ScaleFoldConfig,
    pub ghost_notes: GhostNotesConfig,
    pub legato: LegatoConfig,
    pub strum: StrumConfig,
    pub invert: InvertConfig,
    pub scroll_top_row: usize,
    pub last_status: Option<String>,
}

impl Default for PianoRollComposeState {
    fn default() -> Self {
        Self {
            scale_fold: ScaleFoldConfig::default(),
            ghost_notes: GhostNotesConfig::default(),
            legato: LegatoConfig::default(),
            strum: StrumConfig::default(),
            invert: InvertConfig::default(),
            scroll_top_row: 36,
            last_status: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComposeActionOutcome {
    pub committed: Option<CommitOutcome>,
    pub switched_track: Option<GhostTrackSwitchTarget>,
    pub state_changed: bool,
}

impl PianoRollComposeState {
    pub fn build_fold_map(&self, active_clip: Option<&MidiClip>) -> ScaleFoldMap {
        ScaleFoldMap::build(self.scale_fold, active_clip)
    }

    pub fn sync_scroll_top_for_pitch(&mut self, pitch: u8, active_clip: Option<&MidiClip>) {
        let map = self.build_fold_map(active_clip);
        self.scroll_top_row = map.nearest_row_for_pitch(pitch);
    }

    pub fn apply_action(
        &mut self,
        action: &PianoRollComposeAction,
        bus: &mut TransactionBus,
        registry: &dyn NodeRegistry,
        track_id: TrackId,
        clip_id: ClipId,
        selected_notes: &BTreeSet<NoteId>,
    ) -> Result<ComposeActionOutcome, BusError> {
        let mut outcome = ComposeActionOutcome {
            committed: None,
            switched_track: None,
            state_changed: false,
        };

        match action {
            PianoRollComposeAction::ToggleScaleHighlight => {
                self.scale_fold.highlight_enabled = !self.scale_fold.highlight_enabled;
                outcome.state_changed = true;
            }
            PianoRollComposeAction::ToggleFoldToScale => {
                let project = bus.snapshot();
                let clip = project
                    .tracks
                    .get(&track_id)
                    .and_then(|t| t.clips.get(&clip_id));
                let prev_map = self.build_fold_map(clip);
                let anchor_pitch = prev_map.row_to_pitch(self.scroll_top_row).unwrap_or(84);
                self.scale_fold.fold_enabled = !self.scale_fold.fold_enabled;
                let next_map = self.build_fold_map(clip);
                self.scroll_top_row = next_map.nearest_row_for_pitch(anchor_pitch);
                self.last_status = Some(
                    if self.scale_fold.fold_enabled {
                        COPY_STATUS_FOLD_ENABLED
                    } else {
                        COPY_STATUS_FOLD_DISABLED
                    }
                    .to_string(),
                );
                outcome.state_changed = true;
            }
            PianoRollComposeAction::TogglePreserveOutOfScale => {
                self.scale_fold.preserve_out_of_scale_notes =
                    !self.scale_fold.preserve_out_of_scale_notes;
                outcome.state_changed = true;
            }
            PianoRollComposeAction::StepScaleRoot(delta) => {
                self.scale_fold.spec.step_root(*delta);
                if self.invert.snap_to_scale.is_some() {
                    self.invert.snap_to_scale = Some(self.scale_fold.spec);
                }
                outcome.state_changed = true;
            }
            PianoRollComposeAction::CycleScaleKind => {
                self.scale_fold.spec.kind = self.scale_fold.spec.kind.next();
                if self.invert.snap_to_scale.is_some() {
                    self.invert.snap_to_scale = Some(self.scale_fold.spec);
                }
                outcome.state_changed = true;
            }
            PianoRollComposeAction::SetScaleKind(kind) => {
                if self.scale_fold.spec.kind != *kind {
                    self.scale_fold.spec.kind = *kind;
                    if self.invert.snap_to_scale.is_some() {
                        self.invert.snap_to_scale = Some(self.scale_fold.spec);
                    }
                    outcome.state_changed = true;
                }
            }
            PianoRollComposeAction::ToggleGhostNotes => {
                self.ghost_notes.enabled = !self.ghost_notes.enabled;
                self.last_status = Some(COPY_STATUS_GHOST_UPDATED.to_string());
                outcome.state_changed = true;
            }
            PianoRollComposeAction::SetGhostAllTracks(visible) => {
                self.ghost_notes.set_all_tracks(*visible);
                self.last_status = Some(COPY_STATUS_GHOST_UPDATED.to_string());
                outcome.state_changed = true;
            }
            PianoRollComposeAction::ToggleGhostTrack(target_tid) => {
                let project = bus.snapshot();
                self.ghost_notes
                    .toggle_track(&project, track_id, *target_tid);
                self.last_status = Some(COPY_STATUS_GHOST_UPDATED.to_string());
                outcome.state_changed = true;
            }
            PianoRollComposeAction::SwitchToGhostTrack(target) => {
                self.last_status = Some(COPY_STATUS_TRACK_SWITCHED.to_string());
                outcome.switched_track = Some(*target);
                outcome.state_changed = true;
            }
            PianoRollComposeAction::ApplyLegato => {
                let committed = commit_compose_legato(
                    bus,
                    registry,
                    track_id,
                    clip_id,
                    selected_notes,
                    self.legato,
                )?;
                self.last_status = Some(
                    if committed.is_some() {
                        COPY_STATUS_LEGATO_APPLIED
                    } else {
                        COPY_STATUS_NO_CHANGE
                    }
                    .to_string(),
                );
                outcome.state_changed = committed.is_some();
                outcome.committed = committed;
            }
            PianoRollComposeAction::CycleStrumDirection => {
                self.strum.direction = self.strum.direction.next();
                outcome.state_changed = true;
            }
            PianoRollComposeAction::AdjustStrumStep(delta) => {
                outcome.state_changed = self.strum.adjust_step(*delta);
            }
            PianoRollComposeAction::AdjustStrumVelocitySlope(delta) => {
                outcome.state_changed = self.strum.adjust_velocity_slope(*delta);
            }
            PianoRollComposeAction::ApplyStrum => {
                let committed = commit_compose_strum(
                    bus,
                    registry,
                    track_id,
                    clip_id,
                    selected_notes,
                    self.strum,
                )?;
                self.last_status = Some(
                    if committed.is_some() {
                        COPY_STATUS_STRUM_APPLIED
                    } else {
                        COPY_STATUS_NO_CHANGE
                    }
                    .to_string(),
                );
                outcome.state_changed = committed.is_some();
                outcome.committed = committed;
            }
            PianoRollComposeAction::TransposeSemitones(delta) => {
                let committed = commit_compose_transpose(
                    bus,
                    registry,
                    track_id,
                    clip_id,
                    selected_notes,
                    TransposeMode::Semitones(*delta),
                )?;
                self.last_status = Some(
                    if committed.is_some() {
                        COPY_STATUS_TRANSPOSE_APPLIED
                    } else {
                        COPY_STATUS_NO_CHANGE
                    }
                    .to_string(),
                );
                outcome.state_changed = committed.is_some();
                outcome.committed = committed;
            }
            PianoRollComposeAction::TransposeOctaves(octaves) => {
                let committed = commit_compose_transpose(
                    bus,
                    registry,
                    track_id,
                    clip_id,
                    selected_notes,
                    TransposeMode::Octaves(*octaves),
                )?;
                self.last_status = Some(
                    if committed.is_some() {
                        COPY_STATUS_TRANSPOSE_APPLIED
                    } else {
                        COPY_STATUS_NO_CHANGE
                    }
                    .to_string(),
                );
                outcome.state_changed = committed.is_some();
                outcome.committed = committed;
            }
            PianoRollComposeAction::TransposeScaleDegrees(degrees) => {
                let committed = commit_compose_transpose(
                    bus,
                    registry,
                    track_id,
                    clip_id,
                    selected_notes,
                    TransposeMode::ScaleDegrees {
                        spec: self.scale_fold.spec,
                        degrees: *degrees,
                    },
                )?;
                self.last_status = Some(
                    if committed.is_some() {
                        COPY_STATUS_TRANSPOSE_APPLIED
                    } else {
                        COPY_STATUS_NO_CHANGE
                    }
                    .to_string(),
                );
                outcome.state_changed = committed.is_some();
                outcome.committed = committed;
            }
            PianoRollComposeAction::CycleInvertPivot => {
                self.invert.pivot = self.invert.pivot.cycle();
                outcome.state_changed = true;
            }
            PianoRollComposeAction::ToggleInvertSnap => {
                self.invert.snap_to_scale = if self.invert.snap_to_scale.is_some() {
                    None
                } else {
                    Some(self.scale_fold.spec)
                };
                outcome.state_changed = true;
            }
            PianoRollComposeAction::ApplyInvert => {
                let mut config = self.invert;
                if config.snap_to_scale.is_some() {
                    config.snap_to_scale = Some(self.scale_fold.spec);
                }
                let committed = commit_compose_invert(
                    bus,
                    registry,
                    track_id,
                    clip_id,
                    selected_notes,
                    config,
                )?;
                self.last_status = Some(
                    if committed.is_some() {
                        COPY_STATUS_INVERT_APPLIED
                    } else {
                        COPY_STATUS_NO_CHANGE
                    }
                    .to_string(),
                );
                outcome.state_changed = committed.is_some();
                outcome.committed = committed;
            }
            PianoRollComposeAction::Undo => {
                if bus.can_undo() {
                    let undone = bus.undo()?;
                    self.last_status = Some(COPY_STATUS_UNDONE.to_string());
                    outcome.state_changed = true;
                    outcome.committed = Some(undone);
                } else {
                    self.last_status = Some(COPY_STATUS_NO_CHANGE.to_string());
                }
            }
            PianoRollComposeAction::Redo => {
                if bus.can_redo() {
                    let redone = bus.redo()?;
                    self.last_status = Some(COPY_STATUS_REDONE.to_string());
                    outcome.state_changed = true;
                    outcome.committed = Some(redone);
                } else {
                    self.last_status = Some(COPY_STATUS_NO_CHANGE.to_string());
                }
            }
        }

        Ok(outcome)
    }
}

pub struct ComposeCanvasProps<'a> {
    pub project: &'a Project,
    pub active_track_id: Option<TrackId>,
    pub active_clip: Option<&'a MidiClip>,
    pub view_state: &'a PianoRollViewState,
    pub playhead_tick: u64,
    pub time_sig_numerator: u8,
    pub canvas_size: Vec2,
    pub theme: ThemeKind,
}

pub fn build_piano_roll_compose_canvas_commands_for_theme(
    state: &PianoRollComposeState,
    props: &ComposeCanvasProps<'_>,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    let tokens = StudioThemeTokens::for_theme(theme_id);
    build_piano_roll_compose_canvas_commands_with_tokens(state, props, tokens)
}

pub fn build_piano_roll_compose_canvas_commands_with_tokens(
    state: &PianoRollComposeState,
    props: &ComposeCanvasProps<'_>,
    tokens: &StudioThemeTokens,
) -> Vec<Draw2dCommand> {
    build_piano_roll_compose_canvas_commands_inner(state, props, Some(tokens))
}

pub fn build_piano_roll_compose_canvas_commands(
    state: &PianoRollComposeState,
    props: &ComposeCanvasProps<'_>,
) -> Vec<Draw2dCommand> {
    build_piano_roll_compose_canvas_commands_inner(state, props, None)
}

fn build_piano_roll_compose_canvas_commands_inner(
    state: &PianoRollComposeState,
    props: &ComposeCanvasProps<'_>,
    tokens: Option<&StudioThemeTokens>,
) -> Vec<Draw2dCommand> {
    let w = props.canvas_size.x.max(160.0);
    let h = props.canvas_size.y.max(120.0);
    let key_w = DEFAULT_PIANO_KEY_WIDTH_PX.min(w * 0.25);
    let grid_x = key_w;
    let grid_w = (w - key_w).max(40.0);
    let grid_h = (h - 2.0).max(48.0);
    let row_h = props.view_state.row_height_px.max(6.0);
    let is_dark = tokens.map_or_else(|| is_dark_theme(props.theme), |t| t.id.is_dark());

    let fold_map = state.build_fold_map(props.active_clip);
    let mut cmds = Vec::with_capacity(384);

    let bg_fill = tokens.map_or(Draw2dColor::Token(Token::SURFACE), |t| {
        t.surface.panel.to_draw2d()
    });
    let bg_stroke = tokens.map_or(Draw2dColor::Token(Token::OUTLINE), |t| {
        t.border.subtle.to_draw2d()
    });
    let outline_strong = tokens.map_or(Draw2dColor::Token(Token::OUTLINE_STRONG), |t| {
        t.border.strong.to_draw2d()
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [4.0; 4],
        fill: bg_fill,
        stroke: bg_stroke,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let scale_budget = MAX_FRAME_PRIMITIVES_BUDGET.saturating_sub(512);
    let scale_geom = ScaleOverlayGeometry {
        canvas_width: w,
        key_width: key_w,
        grid_height: grid_h,
        row_height_px: row_h,
        scroll_top_row: state.scroll_top_row,
        is_dark,
    };
    if let Some(t) = tokens {
        push_scale_highlight_and_fold_commands_with_tokens(
            &mut cmds,
            &fold_map,
            state.scale_fold,
            scale_geom,
            t,
            scale_budget,
        );
    } else {
        push_scale_highlight_and_fold_commands(
            &mut cmds,
            &fold_map,
            state.scale_fold,
            scale_geom,
            scale_budget,
        );
    }

    let (vis_start, vis_end) = props.view_state.visible_tick_range(grid_w);
    let q_step = props.view_state.quantize_grid.ticks().max(1);
    let bar_ticks = PPQ.saturating_mul(u64::from(props.time_sig_numerator.max(1)));
    let first_tick = (vis_start / q_step) * q_step;
    let grid_budget = MAX_FRAME_PRIMITIVES_BUDGET.saturating_sub(384);

    let mut tick = first_tick;
    while tick <= vis_end && cmds.len() < grid_budget {
        let x = grid_x + props.view_state.tick_to_x(tick);
        if x >= grid_x && x <= w {
            let is_bar = tick.is_multiple_of(bar_ticks);
            let is_beat = tick.is_multiple_of(PPQ);
            let line_color = tokens.map_or(Draw2dColor::Token(Token::GRID), |t| {
                if is_bar {
                    t.timeline.grid_bar.to_draw2d()
                } else if is_beat {
                    t.timeline.grid_beat.to_draw2d()
                } else {
                    t.timeline.grid_subdivision.to_draw2d()
                }
            });
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(x, 1.0),
                end: Vec2::new(x, h - 1.0),
                color: line_color,
                width: if is_bar {
                    1.1
                } else if is_beat {
                    0.8
                } else {
                    0.5
                },
                opacity: if is_bar {
                    0.85
                } else if is_beat {
                    0.48
                } else {
                    0.22
                },
            });
        }
        tick = tick.saturating_add(q_step);
    }

    if cmds.len() < MAX_FRAME_PRIMITIVES_BUDGET {
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(grid_x, 1.0),
            end: Vec2::new(grid_x, h - 1.0),
            color: outline_strong,
            width: 1.0,
            opacity: 0.9,
        });
    }

    if let (Some(active_tid), Some(active_clip)) = (props.active_track_id, props.active_clip) {
        let ghosts = collect_cross_track_ghost_notes(
            props.project,
            active_tid,
            active_clip,
            &state.ghost_notes,
            vis_start,
            vis_end,
        );
        let ghost_budget = MAX_FRAME_PRIMITIVES_BUDGET.saturating_sub(192);
        let ghost_geom = GhostOverlayGeometry {
            grid_x,
            canvas_width: w,
            grid_height: grid_h,
            row_height_px: row_h,
            scroll_top_row: state.scroll_top_row,
            is_dark,
        };
        if let Some(t) = tokens {
            push_cross_track_ghost_draw_commands_with_tokens(
                &mut cmds,
                &ghosts,
                &fold_map,
                props.view_state,
                ghost_geom,
                &state.ghost_notes,
                t,
                ghost_budget,
            );
        } else {
            push_cross_track_ghost_draw_commands(
                &mut cmds,
                &ghosts,
                &fold_map,
                props.view_state,
                ghost_geom,
                &state.ghost_notes,
                ghost_budget,
            );
        }

        let selected_fill = tokens.map_or(Draw2dColor::Token(Token::PRIMARY), |t| {
            t.waveform.midi_note_selected.to_draw2d()
        });
        let normal_fill = tokens.map_or(Draw2dColor::Token(Token::ACCENT), |t| {
            t.waveform.midi_note_fill.to_draw2d()
        });
        let selected_stroke = tokens.map_or(Draw2dColor::Token(Token::ON_PRIMARY), |t| {
            t.text.on_accent.to_draw2d()
        });
        let normal_stroke = tokens.map_or(Draw2dColor::Token(Token::OUTLINE), |t| {
            t.waveform.midi_note_border.to_draw2d()
        });

        let note_budget = MAX_FRAME_PRIMITIVES_BUDGET.saturating_sub(4);
        for (&note_id, note) in &active_clip.notes {
            if cmds.len() >= note_budget {
                break;
            }
            let start_t = note.start_offset.get();
            let end_t = start_t.saturating_add(note.duration.get());
            if end_t <= vis_start || start_t >= vis_end {
                continue;
            }
            let Some(ny_raw) = fold_map.pitch_to_y(note.pitch.get(), state.scroll_top_row, row_h)
            else {
                continue;
            };
            let ny = ny_raw + 1.0;
            if ny + row_h < 0.0 || ny > grid_h {
                continue;
            }
            let nx0 = (grid_x + props.view_state.tick_to_x(start_t)).max(grid_x + 1.0);
            let nx1 = (grid_x + props.view_state.tick_to_x(end_t)).min(w - 1.0);
            let nw = (nx1 - nx0).max(4.0);
            let is_selected = props.view_state.selected_notes.contains(&note_id);
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(nx0, ny, nw, (row_h - 2.0).max(4.0)),
                radii: [2.0; 4],
                fill: if is_selected {
                    selected_fill
                } else {
                    normal_fill
                },
                stroke: if is_selected {
                    selected_stroke
                } else {
                    normal_stroke
                },
                stroke_width: if is_selected { 1.5 } else { 0.6 },
                opacity: 0.96,
            });
        }
    }

    let local_playhead = props.active_clip.map_or(props.playhead_tick, |c| {
        props.playhead_tick.saturating_sub(c.start.get())
    });
    if local_playhead >= vis_start
        && local_playhead <= vis_end
        && cmds.len() < MAX_FRAME_PRIMITIVES_BUDGET
    {
        let px = (grid_x + props.view_state.tick_to_x(local_playhead)).clamp(grid_x, w - 1.0);
        let playhead_color = tokens.map_or(Draw2dColor::Token(Token::WARNING), |t| {
            t.timeline.playhead.to_draw2d()
        });
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(px, 1.0),
            end: Vec2::new(px, h - 1.0),
            color: playhead_color,
            width: 2.0,
            opacity: 1.0,
        });
    }

    cmds
}

pub fn build_piano_roll_compose_panel_for_theme(
    state: &PianoRollComposeState,
    canvas_props: &ComposeCanvasProps<'_>,
    can_undo: bool,
    can_redo: bool,
    viewport_width: f32,
    theme_id: DawThemeId,
    view: &mut ViewBuilder<'_>,
) {
    let tokens = StudioThemeTokens::for_theme(theme_id);
    build_piano_roll_compose_panel_inner(
        state,
        canvas_props,
        can_undo,
        can_redo,
        viewport_width,
        Some((theme_id, tokens)),
        view,
    );
}

pub fn build_piano_roll_compose_panel(
    state: &PianoRollComposeState,
    canvas_props: &ComposeCanvasProps<'_>,
    can_undo: bool,
    can_redo: bool,
    viewport_width: f32,
    view: &mut ViewBuilder<'_>,
) {
    build_piano_roll_compose_panel_inner(
        state,
        canvas_props,
        can_undo,
        can_redo,
        viewport_width,
        None,
        view,
    );
}

fn build_piano_roll_compose_panel_inner(
    state: &PianoRollComposeState,
    canvas_props: &ComposeCanvasProps<'_>,
    can_undo: bool,
    can_redo: bool,
    viewport_width: f32,
    theme_override: Option<(DawThemeId, &StudioThemeTokens)>,
    view: &mut ViewBuilder<'_>,
) {
    let visible_ghost_count = match (canvas_props.active_track_id, canvas_props.active_clip) {
        (Some(tid), Some(clip)) => {
            let key_w =
                DEFAULT_PIANO_KEY_WIDTH_PX.min(canvas_props.canvas_size.x.max(160.0) * 0.25);
            let grid_w = (canvas_props.canvas_size.x.max(160.0) - key_w).max(40.0);
            let (vis_start, vis_end) = canvas_props.view_state.visible_tick_range(grid_w);
            collect_cross_track_ghost_notes(
                canvas_props.project,
                tid,
                clip,
                &state.ghost_notes,
                vis_start,
                vis_end,
            )
            .len()
        }
        _ => 0,
    };

    let toolbar_props = ComposeToolbarProps {
        project: canvas_props.project,
        active_track_id: canvas_props.active_track_id,
        active_clip: canvas_props.active_clip,
        selected_note_count: canvas_props.view_state.selected_notes.len(),
        visible_ghost_count,
        can_undo,
        can_redo,
        viewport_width,
        theme: theme_override.map_or(canvas_props.theme, |(id, _)| id.theme_kind()),
    };

    let panel_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .gap(4.0);
    view.container(ui_key!("daw_compose_panel_root"), panel_desc, |panel| {
        if let Some((theme_id, _)) = theme_override {
            build_piano_roll_compose_toolbar_for_theme(state, &toolbar_props, theme_id, panel);
        } else {
            build_piano_roll_compose_toolbar(state, &toolbar_props, panel);
        }

        if canvas_props.active_clip.is_none() {
            panel.text(
                ui_key!("daw_compose_empty_clip_hint"),
                COPY_EMPTY_CLIP_HINT,
                TextStyle::sized(12.0),
            );
            return;
        }

        let cmds = match theme_override {
            Some((_, tokens)) => {
                build_piano_roll_compose_canvas_commands_with_tokens(state, canvas_props, tokens)
            }
            None => build_piano_roll_compose_canvas_commands(state, canvas_props),
        };
        let size = Vec2::new(
            canvas_props.canvas_size.x.max(160.0),
            canvas_props.canvas_size.y.max(120.0),
        );
        panel.canvas_draw_list(KEY_COMPOSE_CANVAS, Some(size), cmds);
        panel.declare_semantic(KEY_COMPOSE_CANVAS, Role::Canvas, COPY_ACC_CANVAS);
    });
}
