use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle, ui_key,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_daw_core::id::TrackId;
use unbound_daw_core::model::{MidiClip, Project};
use unbound_ui::math::Rect;
use unbound_ui::theme::ThemeKind;

use crate::views::design_system::SurfaceElevation;
use crate::views::piano_roll_compose::PianoRollComposeState;
use crate::views::piano_roll_compose::copy::{
    COPY_ACC_FOLD_SCALE, COPY_ACC_GHOST_TOGGLE, COPY_ACC_INVERT, COPY_ACC_LEGATO,
    COPY_ACC_PRESERVE_OUT, COPY_ACC_SCALE_HIGHLIGHT, COPY_ACC_STRUM, COPY_ACC_TOOLBAR,
    COPY_ACC_TRANSPOSE, COPY_BTN_CYCLE_SCALE, COPY_BTN_INVERT, COPY_BTN_INVERT_SNAP_OFF,
    COPY_BTN_INVERT_SNAP_ON, COPY_BTN_LEGATO, COPY_BTN_REDO, COPY_BTN_ROOT_NEXT,
    COPY_BTN_ROOT_PREV, COPY_BTN_STRUM, COPY_BTN_STRUM_SLOPE_DEC, COPY_BTN_STRUM_SLOPE_INC,
    COPY_BTN_STRUM_STEP_DEC, COPY_BTN_STRUM_STEP_INC, COPY_BTN_TRANSPOSE_DEGREE_DOWN,
    COPY_BTN_TRANSPOSE_DEGREE_UP, COPY_BTN_TRANSPOSE_OCT_DOWN, COPY_BTN_TRANSPOSE_OCT_UP,
    COPY_BTN_TRANSPOSE_SEMI_DOWN, COPY_BTN_TRANSPOSE_SEMI_UP, COPY_BTN_UNDO, COPY_FOLD_SCALE_OFF,
    COPY_FOLD_SCALE_ON, COPY_GHOST_ALL_OFF, COPY_GHOST_ALL_ON, COPY_GHOST_OFF, COPY_GHOST_ON,
    COPY_PRESERVE_OUT_OFF, COPY_PRESERVE_OUT_ON, COPY_SCALE_HIGHLIGHT_OFF, COPY_SCALE_HIGHLIGHT_ON,
    COPY_TOOLBAR_TITLE, format_fold_rows_badge, format_ghost_count_badge, format_scale_summary,
    format_selection_scope_badge, format_strum_step_badge, invert_pivot_label,
    strum_direction_label,
};
use crate::views::piano_roll_compose::ghost_notes::GhostTrackSwitchTarget;
use crate::views::piano_roll_compose::scale_fold::{ComposeScaleKind, ScaleFoldMap};
use crate::views::studio_theme::ssot::DawThemeId;

pub const COMPOSE_NARROW_VIEWPORT_PX: f32 = 1120.0;
pub const COMPOSE_STRUM_STEP_DELTA: i64 = 10;
pub const COMPOSE_STRUM_SLOPE_DELTA: i8 = 10;
const MAX_GHOST_TRACK_CHIPS: usize = 6;

pub const KEY_COMPOSE_TOOLBAR_ROOT: u64 = 0xD5C0_0001;
pub const KEY_COMPOSE_SCALE_ROW: u64 = 0xD5C0_0002;
pub const KEY_COMPOSE_TOOLS_ROW: u64 = 0xD5C0_0003;
pub const KEY_COMPOSE_CANVAS: u64 = 0xD5C0_0004;
pub const KEY_COMPOSE_ROOT_PREV_BTN: u64 = 0xD5C0_0010;
pub const KEY_COMPOSE_ROOT_NEXT_BTN: u64 = 0xD5C0_0011;
pub const KEY_COMPOSE_CYCLE_SCALE_BTN: u64 = 0xD5C0_0012;
pub const KEY_COMPOSE_HIGHLIGHT_BTN: u64 = 0xD5C0_0013;
pub const KEY_COMPOSE_FOLD_BTN: u64 = 0xD5C0_0014;
pub const KEY_COMPOSE_PRESERVE_OUT_BTN: u64 = 0xD5C0_0015;
pub const KEY_COMPOSE_GHOST_TOGGLE_BTN: u64 = 0xD5C0_0020;
pub const KEY_COMPOSE_GHOST_ALL_ON_BTN: u64 = 0xD5C0_0021;
pub const KEY_COMPOSE_GHOST_ALL_OFF_BTN: u64 = 0xD5C0_0022;
pub const KEY_COMPOSE_GHOST_TRACK_BASE: u64 = 0xD5C0_1000;
pub const KEY_COMPOSE_LEGATO_BTN: u64 = 0xD5C0_0030;
pub const KEY_COMPOSE_STRUM_DIR_BTN: u64 = 0xD5C0_0031;
pub const KEY_COMPOSE_STRUM_STEP_DEC_BTN: u64 = 0xD5C0_0032;
pub const KEY_COMPOSE_STRUM_STEP_INC_BTN: u64 = 0xD5C0_0033;
pub const KEY_COMPOSE_STRUM_SLOPE_DEC_BTN: u64 = 0xD5C0_0034;
pub const KEY_COMPOSE_STRUM_SLOPE_INC_BTN: u64 = 0xD5C0_0035;
pub const KEY_COMPOSE_STRUM_APPLY_BTN: u64 = 0xD5C0_0036;
pub const KEY_COMPOSE_TRANSPOSE_OCT_DOWN_BTN: u64 = 0xD5C0_0040;
pub const KEY_COMPOSE_TRANSPOSE_SEMI_DOWN_BTN: u64 = 0xD5C0_0041;
pub const KEY_COMPOSE_TRANSPOSE_SEMI_UP_BTN: u64 = 0xD5C0_0042;
pub const KEY_COMPOSE_TRANSPOSE_OCT_UP_BTN: u64 = 0xD5C0_0043;
pub const KEY_COMPOSE_TRANSPOSE_DEGREE_DOWN_BTN: u64 = 0xD5C0_0044;
pub const KEY_COMPOSE_TRANSPOSE_DEGREE_UP_BTN: u64 = 0xD5C0_0045;
pub const KEY_COMPOSE_INVERT_PIVOT_BTN: u64 = 0xD5C0_0050;
pub const KEY_COMPOSE_INVERT_SNAP_BTN: u64 = 0xD5C0_0051;
pub const KEY_COMPOSE_INVERT_APPLY_BTN: u64 = 0xD5C0_0052;
pub const KEY_COMPOSE_UNDO_BTN: u64 = 0xD5C0_0060;
pub const KEY_COMPOSE_REDO_BTN: u64 = 0xD5C0_0061;

pub const fn ghost_track_chip_key(track_id: TrackId) -> u64 {
    KEY_COMPOSE_GHOST_TRACK_BASE ^ track_id.get()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PianoRollComposeAction {
    ToggleScaleHighlight,
    ToggleFoldToScale,
    TogglePreserveOutOfScale,
    StepScaleRoot(i8),
    CycleScaleKind,
    SetScaleKind(ComposeScaleKind),
    ToggleGhostNotes,
    SetGhostAllTracks(bool),
    ToggleGhostTrack(TrackId),
    SwitchToGhostTrack(GhostTrackSwitchTarget),
    ApplyLegato,
    CycleStrumDirection,
    AdjustStrumStep(i64),
    AdjustStrumVelocitySlope(i8),
    ApplyStrum,
    TransposeSemitones(i8),
    TransposeOctaves(i8),
    TransposeScaleDegrees(i8),
    CycleInvertPivot,
    ToggleInvertSnap,
    ApplyInvert,
    Undo,
    Redo,
}

pub struct ComposeToolbarProps<'a> {
    pub project: &'a Project,
    pub active_track_id: Option<TrackId>,
    pub active_clip: Option<&'a MidiClip>,
    pub selected_note_count: usize,
    pub visible_ghost_count: usize,
    pub can_undo: bool,
    pub can_redo: bool,
    pub viewport_width: f32,
    pub theme: ThemeKind,
}

#[must_use]
pub const fn resolve_compose_toolbar_theme_id(props: &ComposeToolbarProps<'_>) -> DawThemeId {
    DawThemeId::from_theme_kind(props.theme)
}

pub fn build_piano_roll_compose_toolbar_for_theme(
    state: &PianoRollComposeState,
    props: &ComposeToolbarProps<'_>,
    theme_id: DawThemeId,
    view: &mut ViewBuilder<'_>,
) {
    let themed_props = ComposeToolbarProps {
        project: props.project,
        active_track_id: props.active_track_id,
        active_clip: props.active_clip,
        selected_note_count: props.selected_note_count,
        visible_ghost_count: props.visible_ghost_count,
        can_undo: props.can_undo,
        can_redo: props.can_redo,
        viewport_width: props.viewport_width,
        theme: theme_id.theme_kind(),
    };
    build_piano_roll_compose_toolbar(state, &themed_props, view);
}

pub fn build_piano_roll_compose_toolbar(
    state: &PianoRollComposeState,
    props: &ComposeToolbarProps<'_>,
    view: &mut ViewBuilder<'_>,
) {
    let compact = props.viewport_width < COMPOSE_NARROW_VIEWPORT_PX;
    let surface = SurfaceElevation::L2Raised.fill_token();
    let fold_map = ScaleFoldMap::build(state.scale_fold, props.active_clip);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .padding(Edges::ltrb(8.0, 5.0, 8.0, 5.0))
        .fill(surface.raw())
        .gap(5.0);

    view.container(KEY_COMPOSE_TOOLBAR_ROOT, root_desc, |root| {
        build_scale_and_ghost_row(state, props, &fold_map, compact, root);
        build_musical_tools_row(state, props, compact, root);
        root.declare_semantic(KEY_COMPOSE_TOOLBAR_ROOT, Role::Toolbar, COPY_ACC_TOOLBAR);
    });
}

fn build_scale_and_ghost_row(
    state: &PianoRollComposeState,
    props: &ComposeToolbarProps<'_>,
    fold_map: &ScaleFoldMap,
    compact: bool,
    root: &mut ViewBuilder<'_>,
) {
    let row_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .gap(if compact { 4.0 } else { 6.0 });

    root.container(KEY_COMPOSE_SCALE_ROW, row_desc, |bar| {
        if !compact {
            bar.text(
                ui_key!("daw_compose_title"),
                COPY_TOOLBAR_TITLE,
                TextStyle::sized(12.5),
            );
        }

        bar.button_action(
            KEY_COMPOSE_ROOT_PREV_BTN,
            ButtonDesc::new(Rect::ZERO, "-")
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_BTN_ROOT_PREV),
            PianoRollComposeAction::StepScaleRoot(-1),
        );
        bar.badge(
            ui_key!("daw_compose_scale_summary"),
            BadgeDesc::label(format_scale_summary(
                state.scale_fold.spec.root_pitch_class,
                state.scale_fold.spec.kind,
            )),
        );
        bar.button_action(
            KEY_COMPOSE_ROOT_NEXT_BTN,
            ButtonDesc::new(Rect::ZERO, "+")
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_BTN_ROOT_NEXT),
            PianoRollComposeAction::StepScaleRoot(1),
        );
        bar.button_action(
            KEY_COMPOSE_CYCLE_SCALE_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_CYCLE_SCALE)
                .with_variant(ButtonVariant::Subtle)
                .compact(),
            PianoRollComposeAction::CycleScaleKind,
        );

        let highlight_label = if state.scale_fold.highlight_enabled {
            COPY_SCALE_HIGHLIGHT_ON
        } else {
            COPY_SCALE_HIGHLIGHT_OFF
        };
        bar.button_action(
            KEY_COMPOSE_HIGHLIGHT_BTN,
            ButtonDesc::new(Rect::ZERO, highlight_label)
                .with_variant(if state.scale_fold.highlight_enabled {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(COPY_ACC_SCALE_HIGHLIGHT),
            PianoRollComposeAction::ToggleScaleHighlight,
        );

        let fold_label = if state.scale_fold.fold_enabled {
            COPY_FOLD_SCALE_ON
        } else {
            COPY_FOLD_SCALE_OFF
        };
        bar.button_action(
            KEY_COMPOSE_FOLD_BTN,
            ButtonDesc::new(Rect::ZERO, fold_label)
                .with_variant(if state.scale_fold.fold_enabled {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(COPY_ACC_FOLD_SCALE),
            PianoRollComposeAction::ToggleFoldToScale,
        );

        if state.scale_fold.fold_enabled {
            let preserve_label = if state.scale_fold.preserve_out_of_scale_notes {
                COPY_PRESERVE_OUT_ON
            } else {
                COPY_PRESERVE_OUT_OFF
            };
            bar.button_action(
                KEY_COMPOSE_PRESERVE_OUT_BTN,
                ButtonDesc::new(Rect::ZERO, preserve_label)
                    .with_variant(if state.scale_fold.preserve_out_of_scale_notes {
                        ButtonVariant::Secondary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(COPY_ACC_PRESERVE_OUT),
                PianoRollComposeAction::TogglePreserveOutOfScale,
            );
        }

        bar.badge(
            ui_key!("daw_compose_fold_rows_badge"),
            BadgeDesc::label(format_fold_rows_badge(
                fold_map.row_count(),
                fold_map.is_folded(),
            )),
        );

        let ghost_label = if state.ghost_notes.enabled {
            COPY_GHOST_ON
        } else {
            COPY_GHOST_OFF
        };
        bar.button_action(
            KEY_COMPOSE_GHOST_TOGGLE_BTN,
            ButtonDesc::new(Rect::ZERO, ghost_label)
                .with_variant(if state.ghost_notes.enabled {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(COPY_ACC_GHOST_TOGGLE),
            PianoRollComposeAction::ToggleGhostNotes,
        );

        if state.ghost_notes.enabled {
            bar.button_action(
                KEY_COMPOSE_GHOST_ALL_ON_BTN,
                ButtonDesc::new(Rect::ZERO, COPY_GHOST_ALL_ON)
                    .with_variant(if state.ghost_notes.show_all_tracks {
                        ButtonVariant::Secondary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact(),
                PianoRollComposeAction::SetGhostAllTracks(true),
            );
            bar.button_action(
                KEY_COMPOSE_GHOST_ALL_OFF_BTN,
                ButtonDesc::new(Rect::ZERO, COPY_GHOST_ALL_OFF)
                    .with_variant(
                        if !state.ghost_notes.show_all_tracks
                            && state.ghost_notes.enabled_tracks.is_empty()
                        {
                            ButtonVariant::Secondary
                        } else {
                            ButtonVariant::Subtle
                        },
                    )
                    .compact(),
                PianoRollComposeAction::SetGhostAllTracks(false),
            );

            if let Some(active_tid) = props.active_track_id {
                for (&tid, track) in props
                    .project
                    .tracks
                    .iter()
                    .filter(|&(&tid, _)| tid != active_tid)
                    .take(if compact { 3 } else { MAX_GHOST_TRACK_CHIPS })
                {
                    let visible = state.ghost_notes.is_track_visible(tid, active_tid);
                    bar.button_action(
                        ghost_track_chip_key(tid),
                        ButtonDesc::new(Rect::ZERO, track.name.as_str().to_string())
                            .with_variant(if visible {
                                ButtonVariant::Secondary
                            } else {
                                ButtonVariant::Subtle
                            })
                            .compact()
                            .with_accessible_name(format!("切换幽灵音轨 {}", track.name.as_str())),
                        PianoRollComposeAction::ToggleGhostTrack(tid),
                    );
                }
            }

            bar.badge(
                ui_key!("daw_compose_ghost_count_badge"),
                BadgeDesc::label(format_ghost_count_badge(props.visible_ghost_count)),
            );
        }
    });
}

fn build_musical_tools_row(
    state: &PianoRollComposeState,
    props: &ComposeToolbarProps<'_>,
    compact: bool,
    root: &mut ViewBuilder<'_>,
) {
    let row_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .gap(if compact { 4.0 } else { 6.0 });

    let total_notes = props.active_clip.map_or(0, |c| c.notes.len());

    root.container(KEY_COMPOSE_TOOLS_ROW, row_desc, |bar| {
        bar.button_action(
            KEY_COMPOSE_LEGATO_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_LEGATO)
                .with_variant(ButtonVariant::Secondary)
                .compact()
                .with_accessible_name(COPY_ACC_LEGATO),
            PianoRollComposeAction::ApplyLegato,
        );

        bar.button_action(
            KEY_COMPOSE_STRUM_DIR_BTN,
            ButtonDesc::new(Rect::ZERO, strum_direction_label(state.strum.direction))
                .with_variant(ButtonVariant::Subtle)
                .compact(),
            PianoRollComposeAction::CycleStrumDirection,
        );
        bar.button_action(
            KEY_COMPOSE_STRUM_STEP_DEC_BTN,
            ButtonDesc::new(Rect::ZERO, "-")
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_BTN_STRUM_STEP_DEC),
            PianoRollComposeAction::AdjustStrumStep(-COMPOSE_STRUM_STEP_DELTA),
        );
        bar.badge(
            ui_key!("daw_compose_strum_badge"),
            BadgeDesc::label(format_strum_step_badge(
                state.strum.step_ticks,
                state.strum.velocity_slope_pct,
            )),
        );
        bar.button_action(
            KEY_COMPOSE_STRUM_STEP_INC_BTN,
            ButtonDesc::new(Rect::ZERO, "+")
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_BTN_STRUM_STEP_INC),
            PianoRollComposeAction::AdjustStrumStep(COMPOSE_STRUM_STEP_DELTA),
        );
        if !compact {
            bar.button_action(
                KEY_COMPOSE_STRUM_SLOPE_DEC_BTN,
                ButtonDesc::new(Rect::ZERO, COPY_BTN_STRUM_SLOPE_DEC)
                    .with_variant(ButtonVariant::Subtle)
                    .compact(),
                PianoRollComposeAction::AdjustStrumVelocitySlope(-COMPOSE_STRUM_SLOPE_DELTA),
            );
            bar.button_action(
                KEY_COMPOSE_STRUM_SLOPE_INC_BTN,
                ButtonDesc::new(Rect::ZERO, COPY_BTN_STRUM_SLOPE_INC)
                    .with_variant(ButtonVariant::Subtle)
                    .compact(),
                PianoRollComposeAction::AdjustStrumVelocitySlope(COMPOSE_STRUM_SLOPE_DELTA),
            );
        }
        bar.button_action(
            KEY_COMPOSE_STRUM_APPLY_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_STRUM)
                .with_variant(ButtonVariant::Secondary)
                .compact()
                .with_accessible_name(COPY_ACC_STRUM),
            PianoRollComposeAction::ApplyStrum,
        );

        bar.button_action(
            KEY_COMPOSE_TRANSPOSE_OCT_DOWN_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_TRANSPOSE_OCT_DOWN)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_ACC_TRANSPOSE),
            PianoRollComposeAction::TransposeOctaves(-1),
        );
        bar.button_action(
            KEY_COMPOSE_TRANSPOSE_SEMI_DOWN_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_TRANSPOSE_SEMI_DOWN)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_ACC_TRANSPOSE),
            PianoRollComposeAction::TransposeSemitones(-1),
        );
        bar.button_action(
            KEY_COMPOSE_TRANSPOSE_SEMI_UP_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_TRANSPOSE_SEMI_UP)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_ACC_TRANSPOSE),
            PianoRollComposeAction::TransposeSemitones(1),
        );
        bar.button_action(
            KEY_COMPOSE_TRANSPOSE_OCT_UP_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_TRANSPOSE_OCT_UP)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_ACC_TRANSPOSE),
            PianoRollComposeAction::TransposeOctaves(1),
        );
        bar.button_action(
            KEY_COMPOSE_TRANSPOSE_DEGREE_DOWN_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_TRANSPOSE_DEGREE_DOWN)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_ACC_TRANSPOSE),
            PianoRollComposeAction::TransposeScaleDegrees(-1),
        );
        bar.button_action(
            KEY_COMPOSE_TRANSPOSE_DEGREE_UP_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_TRANSPOSE_DEGREE_UP)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_ACC_TRANSPOSE),
            PianoRollComposeAction::TransposeScaleDegrees(1),
        );

        bar.button_action(
            KEY_COMPOSE_INVERT_PIVOT_BTN,
            ButtonDesc::new(Rect::ZERO, invert_pivot_label(state.invert.pivot))
                .with_variant(ButtonVariant::Subtle)
                .compact(),
            PianoRollComposeAction::CycleInvertPivot,
        );
        let snap_enabled = state.invert.snap_to_scale.is_some();
        bar.button_action(
            KEY_COMPOSE_INVERT_SNAP_BTN,
            ButtonDesc::new(
                Rect::ZERO,
                if snap_enabled {
                    COPY_BTN_INVERT_SNAP_ON
                } else {
                    COPY_BTN_INVERT_SNAP_OFF
                },
            )
            .with_variant(if snap_enabled {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Subtle
            })
            .compact(),
            PianoRollComposeAction::ToggleInvertSnap,
        );
        bar.button_action(
            KEY_COMPOSE_INVERT_APPLY_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_INVERT)
                .with_variant(ButtonVariant::Secondary)
                .compact()
                .with_accessible_name(COPY_ACC_INVERT),
            PianoRollComposeAction::ApplyInvert,
        );

        bar.button_action(
            KEY_COMPOSE_UNDO_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_UNDO)
                .with_variant(if props.can_undo {
                    ButtonVariant::Secondary
                } else {
                    ButtonVariant::Subtle
                })
                .compact(),
            PianoRollComposeAction::Undo,
        );
        bar.button_action(
            KEY_COMPOSE_REDO_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_REDO)
                .with_variant(if props.can_redo {
                    ButtonVariant::Secondary
                } else {
                    ButtonVariant::Subtle
                })
                .compact(),
            PianoRollComposeAction::Redo,
        );

        bar.badge(
            ui_key!("daw_compose_scope_badge"),
            BadgeDesc::label(format_selection_scope_badge(
                props.selected_note_count,
                total_notes,
            )),
        );

        if let Some(status) = &state.last_status
            && !compact
        {
            bar.badge(
                ui_key!("daw_compose_status_badge"),
                BadgeDesc::label(status.clone()),
            );
        }
    });
}
