use std::f32::consts::{FRAC_PI_2, TAU};

use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle,
};
use unbound_app::{
    AppContext, AppEvent, Application, DirtyFlags, Edges, EventOutcome, ViewBuilder,
};
use unbound_daw_core::model::Project;
use unbound_daw_core::session_launcher::{SessionDocument, load_session_document};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::{ThemeKind, Token};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{
    COPY_ACC_MASTER_COLUMN, COPY_ACC_MATRIX_CANVAS, COPY_ACC_MODE_SWITCHER, COPY_ACC_QUANTIZE_BAR,
    COPY_ACC_RECORDING_BAR, COPY_ACC_SESSION_ROOT, COPY_ARRANGEMENT_HANDOFF_HINT,
    COPY_BTN_ADD_SCENE, COPY_BTN_ARM, COPY_BTN_MUTE, COPY_BTN_RECORD_TO_ARRANGEMENT, COPY_BTN_REDO,
    COPY_BTN_SOLO, COPY_BTN_STOP_ALL, COPY_BTN_STOP_RECORD_TO_ARRANGEMENT, COPY_BTN_STOP_TRACK,
    COPY_BTN_TRIGGER_SCENE, COPY_BTN_UNDO, COPY_EMPTY_MATRIX_HINT, COPY_EMPTY_TRACKS_HINT,
    COPY_GLOBAL_QUANTIZE_LABEL, COPY_MASTER_COLUMN_HEADER, COPY_MODE_ARRANGEMENT,
    COPY_MODE_SESSION, COPY_SESSION_TITLE, COPY_SLOT_QUANTIZE_LABEL, format_recording_badge,
    format_scene_count_badge, format_scene_meta_label, quantize_label, slot_state_label,
};
use super::state::{SessionViewController, SessionViewState};
use super::types::{
    GLOBAL_QUANTIZE_OPTIONS, KEY_SESSION_ADD_SCENE_BTN, KEY_SESSION_ARRANGEMENT_HANDOFF,
    KEY_SESSION_MASTER_COLUMN, KEY_SESSION_MATRIX_CANVAS, KEY_SESSION_MODE_ARRANGEMENT_BTN,
    KEY_SESSION_MODE_SESSION_BTN, KEY_SESSION_MODE_SWITCHER, KEY_SESSION_QUANTIZE_BAR,
    KEY_SESSION_QUANTIZE_BTN_BASE, KEY_SESSION_RECORD_ARRANGEMENT_BTN, KEY_SESSION_RECORD_BADGE,
    KEY_SESSION_RECORD_BAR, KEY_SESSION_REDO_BTN, KEY_SESSION_SCENE_TRIGGER_BASE,
    KEY_SESSION_SLOT_QUANTIZE_BTN_BASE, KEY_SESSION_STATUS_BAR, KEY_SESSION_STOP_ALL_BTN,
    KEY_SESSION_TOOLBAR, KEY_SESSION_TRACK_ARM_BASE, KEY_SESSION_TRACK_HEADER_STRIP,
    KEY_SESSION_TRACK_MUTE_BASE, KEY_SESSION_TRACK_SOLO_BASE, KEY_SESSION_TRACK_STOP_BASE,
    KEY_SESSION_UNDO_BTN, KEY_SESSION_VIEW_ROOT, SESSION_PROGRESS_RING_RADIUS_PX,
    SLOT_QUANTIZE_OPTIONS, SessionGridLayout, SessionViewAction, SlotRenderSnapshot,
    SlotVisualState, WorkspaceViewMode, collect_slot_render_snapshots, indexed_session_key,
    session_key, slot_palette_accent, slot_palette_fill,
};

const PROGRESS_RING_SEGMENTS: usize = 32;

pub struct SessionViewPanelProps<'a> {
    pub project: &'a Project,
    pub session_doc: &'a SessionDocument,
    pub view_state: &'a SessionViewState,
    pub is_recording_arrangement: bool,
    pub recorded_segment_count: usize,
    pub can_undo: bool,
    pub can_redo: bool,
    pub viewport: Vec2,
}

pub fn build_progress_ring_draw_commands(
    center: Vec2,
    radius: f32,
    phase: f32,
    accent_color: Draw2dColor,
    is_recording: bool,
) -> Vec<Draw2dCommand> {
    let clamped_phase = phase.clamp(0.0, 1.0);
    let r = radius.max(4.0);
    let mut cmds = Vec::with_capacity(4);

    cmds.push(Draw2dCommand::Circle {
        center,
        radius: r,
        fill: Draw2dColor::Rgba([16, 20, 26, 210]),
        stroke: Draw2dColor::Rgba([255, 255, 255, 68]),
        stroke_width: 1.5,
        opacity: 1.0,
    });

    let active_segments = ((clamped_phase * PROGRESS_RING_SEGMENTS as f32).ceil() as usize)
        .clamp(1, PROGRESS_RING_SEGMENTS);
    let mut arc_points = Vec::with_capacity(active_segments + 1);
    for step in 0..=active_segments {
        let ratio = if clamped_phase <= 0.000_1 {
            0.02 * (step as f32 / active_segments as f32)
        } else {
            clamped_phase * (step as f32 / active_segments as f32)
        };
        let angle = -FRAC_PI_2 + ratio * TAU;
        arc_points.push(Vec2::new(
            center.x + r * angle.cos(),
            center.y + r * angle.sin(),
        ));
    }

    let ring_color = if is_recording {
        Draw2dColor::Rgba([244, 78, 86, 255])
    } else {
        accent_color
    };
    cmds.push(Draw2dCommand::Polyline {
        points: arc_points,
        color: ring_color,
        width: 2.4,
        closed: false,
        opacity: 0.98,
    });

    cmds.push(Draw2dCommand::Circle {
        center,
        radius: (r * 0.32).max(2.0),
        fill: ring_color,
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 0.95,
    });

    cmds
}

pub fn build_session_matrix_draw_commands(
    project: &Project,
    doc: &SessionDocument,
    view_state: &SessionViewState,
    layout: SessionGridLayout,
    dark: bool,
) -> Vec<Draw2dCommand> {
    let track_count = project.tracks.len();
    let scene_count = doc.scenes.len();
    let total_w = layout.total_width(track_count);
    let total_h = layout.total_height(scene_count);
    let mut cmds = Vec::with_capacity(track_count * scene_count.max(1) * 8 + 24);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, total_w, total_h),
        radii: [8.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE_SUNKEN),
        stroke: Draw2dColor::Token(Token::OUTLINE),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for (track_idx, (&track_id, track)) in project.tracks.iter().enumerate() {
        let header_rect = layout.track_header_rect(track_idx);
        let accent = slot_palette_accent(track.color_index);
        let selected_track = view_state.selected_track_id == Some(track_id);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: header_rect,
            radii: [5.0; 4],
            fill: Draw2dColor::Token(Token::SURFACE_RAISED),
            stroke: if selected_track {
                accent
            } else {
                Draw2dColor::Token(Token::OUTLINE)
            },
            stroke_width: if selected_track { 1.8 } else { 1.0 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(
                header_rect.origin.x + 1.0,
                header_rect.origin.y + 1.0,
                (header_rect.size.x - 2.0).max(8.0),
                4.0,
            ),
            fill: accent,
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 0.96,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                header_rect.origin.x + 8.0,
                header_rect.origin.y + 10.0,
                (header_rect.size.x - 16.0).max(20.0),
                16.0,
            ),
            track.name.as_str(),
            12.0,
            Draw2dColor::Token(Token::ON_SURFACE),
        ));

        let stop_rect = layout.track_stop_rect(track_idx);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: stop_rect,
            radii: [4.0; 4],
            fill: Draw2dColor::Token(Token::SURFACE_RAISED),
            stroke: Draw2dColor::Token(Token::OUTLINE),
            stroke_width: 1.0,
            opacity: 0.92,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                stop_rect.origin.x + 8.0,
                stop_rect.origin.y + 6.0,
                (stop_rect.size.x - 16.0).max(20.0),
                15.0,
            ),
            COPY_BTN_STOP_TRACK,
            11.0,
            Draw2dColor::Token(Token::ON_SURFACE),
        ));
    }

    let master_stop_rect = layout.master_stop_all_rect(track_count);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: master_stop_rect,
        radii: [4.0; 4],
        fill: Draw2dColor::Rgba(if dark {
            [116, 42, 46, 232]
        } else {
            [184, 68, 72, 224]
        }),
        stroke: Draw2dColor::Rgba([244, 108, 114, 240]),
        stroke_width: 1.2,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            master_stop_rect.origin.x + 10.0,
            master_stop_rect.origin.y + 6.0,
            (master_stop_rect.size.x - 20.0).max(24.0),
            15.0,
        ),
        COPY_BTN_STOP_ALL,
        11.0,
        Draw2dColor::Rgba([255, 255, 255, 250]),
    ));

    if track_count == 0 {
        cmds.push(
            Draw2dCommand::text(
                Rect::new(
                    16.0,
                    layout.grid_origin_y() + 14.0,
                    (total_w - 32.0).max(80.0),
                    18.0,
                ),
                COPY_EMPTY_TRACKS_HINT,
                12.0,
                Draw2dColor::Token(Token::ON_SURFACE),
            )
            .with_opacity(0.75),
        );
        return cmds;
    }

    if scene_count == 0 {
        cmds.push(
            Draw2dCommand::text(
                Rect::new(
                    16.0,
                    layout.grid_origin_y() + 14.0,
                    (total_w - 32.0).max(80.0),
                    18.0,
                ),
                COPY_EMPTY_MATRIX_HINT,
                12.0,
                Draw2dColor::Token(Token::ON_SURFACE),
            )
            .with_opacity(0.75),
        );
        return cmds;
    }

    let snapshots = collect_slot_render_snapshots(
        project,
        doc,
        view_state.selected_slot,
        view_state.hovered_slot,
        view_state.current_tick,
    );

    for snap in &snapshots {
        let rect = layout.slot_rect(snap.track_index, snap.scene_index);
        push_slot_draw_commands(&mut cmds, snap, rect, dark);
    }

    for (scene_idx, scene) in doc.scenes.iter().enumerate() {
        let rect = layout.master_scene_rect(track_count, scene_idx);
        let selected_scene = view_state.selected_scene_id == Some(scene.id);
        let accent = slot_palette_accent(scene.color_index);
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [5.0; 4],
            fill: Draw2dColor::Token(Token::SURFACE_RAISED),
            stroke: if selected_scene {
                accent
            } else {
                Draw2dColor::Token(Token::OUTLINE)
            },
            stroke_width: if selected_scene { 1.8 } else { 1.0 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(
                rect.origin.x + 1.0,
                rect.origin.y + 1.0,
                4.0,
                (rect.size.y - 2.0).max(8.0),
            ),
            fill: accent,
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 0.96,
        });
        let meta = format_scene_meta_label(
            scene.bpm_override,
            scene
                .time_signature_override
                .map(|ts| (ts.numerator(), ts.beat_unit().denominator())),
        );
        let caption = if meta.is_empty() {
            scene.name.as_str().to_string()
        } else {
            format!("{} · {meta}", scene.name.as_str())
        };
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 10.0,
                rect.origin.y + (rect.size.y - 16.0) * 0.5,
                (rect.size.x - 18.0).max(24.0),
                16.0,
            ),
            caption,
            11.0,
            Draw2dColor::Token(Token::ON_SURFACE),
        ));
    }

    cmds
}

fn push_slot_draw_commands(
    cmds: &mut Vec<Draw2dCommand>,
    snap: &SlotRenderSnapshot,
    rect: Rect,
    dark: bool,
) {
    let accent = slot_palette_accent(snap.color_index);
    let (fill, stroke, stroke_width, opacity) = match snap.visual_state {
        SlotVisualState::Empty => (
            Draw2dColor::Token(Token::SURFACE),
            if snap.is_selected {
                accent
            } else if snap.track_armed {
                Draw2dColor::Rgba([228, 86, 94, 175])
            } else {
                Draw2dColor::Token(Token::OUTLINE)
            },
            if snap.is_selected { 1.6 } else { 1.0 },
            if snap.is_hovered { 0.95 } else { 0.72 },
        ),
        SlotVisualState::Stopped => (
            slot_palette_fill(snap.color_index, dark),
            if snap.is_selected {
                Draw2dColor::Rgba([255, 255, 255, 245])
            } else {
                accent
            },
            if snap.is_selected { 2.0 } else { 1.0 },
            0.94,
        ),
        SlotVisualState::QueuedLaunch => (
            slot_palette_fill(snap.color_index, dark),
            Draw2dColor::Rgba([112, 246, 176, 255]),
            2.2,
            0.55 + 0.45 * snap.pulse_intensity,
        ),
        SlotVisualState::Playing => (
            slot_palette_fill(snap.color_index, dark),
            Draw2dColor::Rgba([108, 242, 168, 255]),
            2.2,
            1.0,
        ),
        SlotVisualState::QueuedStop => (
            slot_palette_fill(snap.color_index, dark),
            Draw2dColor::Rgba([255, 198, 86, 255]),
            2.2,
            0.52 + 0.45 * snap.pulse_intensity,
        ),
        SlotVisualState::Recording => (
            Draw2dColor::Rgba(if dark {
                [146, 36, 44, 238]
            } else {
                [198, 56, 66, 232]
            }),
            Draw2dColor::Rgba([255, 114, 122, 255]),
            2.2,
            0.68 + 0.32 * snap.pulse_intensity,
        ),
    };

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill,
        stroke,
        stroke_width,
        opacity,
    });

    if snap.visual_state != SlotVisualState::Empty {
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(
                rect.origin.x + 1.0,
                rect.origin.y + 1.0,
                4.0,
                (rect.size.y - 2.0).max(6.0),
            ),
            fill: accent,
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 0.96,
        });
    }

    let text_x = match snap.visual_state {
        SlotVisualState::Playing | SlotVisualState::Recording => {
            let center = Vec2::new(rect.origin.x + 19.0, rect.origin.y + rect.size.y * 0.5);
            cmds.extend(build_progress_ring_draw_commands(
                center,
                SESSION_PROGRESS_RING_RADIUS_PX,
                snap.progress_phase,
                accent,
                snap.visual_state == SlotVisualState::Recording,
            ));
            rect.origin.x + 34.0
        }
        SlotVisualState::QueuedLaunch | SlotVisualState::QueuedStop => {
            let indicator_color = if snap.visual_state == SlotVisualState::QueuedLaunch {
                Draw2dColor::Rgba([112, 246, 176, 255])
            } else {
                Draw2dColor::Rgba([255, 198, 86, 255])
            };
            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(rect.origin.x + 16.0, rect.origin.y + rect.size.y * 0.5),
                radius: 4.5 + 1.5 * snap.pulse_intensity,
                fill: indicator_color,
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 0.45 + 0.55 * snap.pulse_intensity,
            });
            rect.origin.x + 28.0
        }
        SlotVisualState::Empty | SlotVisualState::Stopped => rect.origin.x + 10.0,
    };

    let caption = match (&snap.clip_name, snap.visual_state) {
        (Some(name), _) => name.clone(),
        (None, _) => slot_state_label(snap.visual_state).to_string(),
    };
    let text_color = if snap.visual_state == SlotVisualState::Empty {
        Draw2dColor::Token(Token::ON_SURFACE)
    } else {
        Draw2dColor::Rgba([255, 255, 255, 248])
    };
    cmds.push(
        Draw2dCommand::text(
            Rect::new(
                text_x,
                rect.origin.y + (rect.size.y - 15.0) * 0.5,
                (rect.origin.x + rect.size.x - text_x - 6.0).max(18.0),
                15.0,
            ),
            caption,
            11.0,
            text_color,
        )
        .with_opacity(if snap.visual_state == SlotVisualState::Empty {
            0.55
        } else {
            1.0
        }),
    );
}

pub fn build_session_view_panel(props: &SessionViewPanelProps<'_>, view: &mut ViewBuilder<'_>) {
    let dark = props.view_state.theme == ThemeKind::Dark;
    let layout = SessionGridLayout::from_viewport(
        (props.viewport.x - 24.0).max(480.0),
        (props.viewport.y - 170.0).max(240.0),
    );

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(props.viewport.x.max(480.0)))
        .height(Dim::px(props.viewport.y.max(320.0)))
        .fill(Token::SURFACE.raw())
        .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
        .gap(8.0);

    view.container(KEY_SESSION_VIEW_ROOT, root_desc, |root| {
        build_top_toolbar(props, root);

        match props.view_state.view_mode {
            WorkspaceViewMode::Session => {
                build_track_header_controls(props, root);
                build_matrix_and_master_row(props, layout, dark, root);
                build_slot_quantize_strip(props, root);
            }
            WorkspaceViewMode::Arrangement => {
                build_arrangement_handoff_banner(props, root);
            }
        }

        build_status_bar(props, root);
        root.declare_semantic(KEY_SESSION_VIEW_ROOT, Role::Group, COPY_ACC_SESSION_ROOT);
    });
}

fn build_top_toolbar(props: &SessionViewPanelProps<'_>, root: &mut ViewBuilder<'_>) {
    let toolbar_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(8.0, 6.0, 8.0, 6.0))
        .gap(8.0);

    root.container(KEY_SESSION_TOOLBAR, toolbar_desc, |bar| {
        bar.text(
            session_key("daw_session_title_text"),
            COPY_SESSION_TITLE,
            TextStyle::sized(14.0),
        );
        bar.badge(
            session_key("daw_session_scene_count_badge"),
            BadgeDesc::label(format_scene_count_badge(props.session_doc.scenes.len())),
        );

        let switcher_desc = RawNodeDesc::container().row().gap(4.0);
        bar.container(KEY_SESSION_MODE_SWITCHER, switcher_desc, |sw| {
            let session_active = props.view_state.view_mode == WorkspaceViewMode::Session;
            sw.button_action(
                KEY_SESSION_MODE_SESSION_BTN,
                ButtonDesc::new(Rect::ZERO, COPY_MODE_SESSION)
                    .with_variant(if session_active {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(COPY_MODE_SESSION),
                SessionViewAction::SetViewMode(WorkspaceViewMode::Session),
            );
            sw.button_action(
                KEY_SESSION_MODE_ARRANGEMENT_BTN,
                ButtonDesc::new(Rect::ZERO, COPY_MODE_ARRANGEMENT)
                    .with_variant(if session_active {
                        ButtonVariant::Subtle
                    } else {
                        ButtonVariant::Primary
                    })
                    .compact()
                    .with_accessible_name(COPY_MODE_ARRANGEMENT),
                SessionViewAction::SetViewMode(WorkspaceViewMode::Arrangement),
            );
            sw.declare_semantic(
                KEY_SESSION_MODE_SWITCHER,
                Role::Group,
                COPY_ACC_MODE_SWITCHER,
            );
        });

        let quantize_desc = RawNodeDesc::container().row().gap(4.0);
        bar.container(KEY_SESSION_QUANTIZE_BAR, quantize_desc, |qbar| {
            qbar.text(
                session_key("daw_session_quantize_label"),
                COPY_GLOBAL_QUANTIZE_LABEL,
                TextStyle::sized(11.0),
            );
            for (idx, quantize) in GLOBAL_QUANTIZE_OPTIONS.iter().copied().enumerate() {
                let active = props.session_doc.global_quantize == quantize;
                let label = quantize_label(quantize);
                qbar.button_action(
                    indexed_session_key(KEY_SESSION_QUANTIZE_BTN_BASE, idx),
                    ButtonDesc::new(Rect::ZERO, label)
                        .with_variant(if active {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Subtle
                        })
                        .compact()
                        .with_accessible_name(format!("{COPY_GLOBAL_QUANTIZE_LABEL} {label}")),
                    SessionViewAction::SetGlobalQuantize(quantize),
                );
            }
            qbar.declare_semantic(KEY_SESSION_QUANTIZE_BAR, Role::Group, COPY_ACC_QUANTIZE_BAR);
        });

        let record_desc = RawNodeDesc::container().row().gap(4.0);
        bar.container(KEY_SESSION_RECORD_BAR, record_desc, |rbar| {
            let rec_label = if props.is_recording_arrangement {
                COPY_BTN_STOP_RECORD_TO_ARRANGEMENT
            } else {
                COPY_BTN_RECORD_TO_ARRANGEMENT
            };
            rbar.button_action(
                KEY_SESSION_RECORD_ARRANGEMENT_BTN,
                ButtonDesc::new(Rect::ZERO, rec_label)
                    .with_variant(if props.is_recording_arrangement {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Secondary
                    })
                    .compact()
                    .with_accessible_name(rec_label),
                SessionViewAction::ToggleRecordToArrangement,
            );
            rbar.badge(
                KEY_SESSION_RECORD_BADGE,
                BadgeDesc::label(format_recording_badge(
                    props.is_recording_arrangement,
                    props.recorded_segment_count,
                )),
            );
            rbar.declare_semantic(KEY_SESSION_RECORD_BAR, Role::Group, COPY_ACC_RECORDING_BAR);
        });

        bar.button_action(
            KEY_SESSION_ADD_SCENE_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_ADD_SCENE)
                .with_variant(ButtonVariant::Secondary)
                .compact()
                .with_accessible_name(COPY_BTN_ADD_SCENE),
            SessionViewAction::AddScene {
                name: None,
                color_index: (props.session_doc.scenes.len() % 12) as u8,
                bpm_override: None,
                time_signature_override: None,
            },
        );

        bar.button_action(
            KEY_SESSION_STOP_ALL_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_STOP_ALL)
                .with_variant(ButtonVariant::Secondary)
                .compact()
                .with_accessible_name(COPY_BTN_STOP_ALL),
            SessionViewAction::StopAllClips,
        );

        bar.button_action(
            KEY_SESSION_UNDO_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_UNDO)
                .with_variant(if props.can_undo {
                    ButtonVariant::Secondary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(COPY_BTN_UNDO),
            SessionViewAction::Undo,
        );
        bar.button_action(
            KEY_SESSION_REDO_BTN,
            ButtonDesc::new(Rect::ZERO, COPY_BTN_REDO)
                .with_variant(if props.can_redo {
                    ButtonVariant::Secondary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(COPY_BTN_REDO),
            SessionViewAction::Redo,
        );
    });
}

fn build_track_header_controls(props: &SessionViewPanelProps<'_>, root: &mut ViewBuilder<'_>) {
    let strip_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .gap(6.0);
    root.container(KEY_SESSION_TRACK_HEADER_STRIP, strip_desc, |strip| {
        for (idx, (&track_id, track)) in props.project.tracks.iter().enumerate() {
            let card_desc = RawNodeDesc::container()
                .row()
                .fill(Token::SURFACE_RAISED.raw())
                .padding(Edges::ltrb(6.0, 4.0, 6.0, 4.0))
                .gap(4.0);
            strip.container(
                indexed_session_key(session_key("daw_session_track_card"), idx),
                card_desc,
                |card| {
                    card.text(
                        indexed_session_key(session_key("daw_session_track_name"), idx),
                        track.name.as_str().to_string(),
                        TextStyle::sized(11.0),
                    );
                    card.button_action(
                        indexed_session_key(KEY_SESSION_TRACK_MUTE_BASE, idx),
                        ButtonDesc::new(Rect::ZERO, COPY_BTN_MUTE)
                            .with_variant(if track.mute {
                                ButtonVariant::Primary
                            } else {
                                ButtonVariant::Subtle
                            })
                            .compact()
                            .with_accessible_name(format!(
                                "{} {}",
                                track.name.as_str(),
                                COPY_BTN_MUTE
                            )),
                        SessionViewAction::ToggleTrackMute(track_id),
                    );
                    card.button_action(
                        indexed_session_key(KEY_SESSION_TRACK_SOLO_BASE, idx),
                        ButtonDesc::new(Rect::ZERO, COPY_BTN_SOLO)
                            .with_variant(if track.solo {
                                ButtonVariant::Primary
                            } else {
                                ButtonVariant::Subtle
                            })
                            .compact()
                            .with_accessible_name(format!(
                                "{} {}",
                                track.name.as_str(),
                                COPY_BTN_SOLO
                            )),
                        SessionViewAction::ToggleTrackSolo(track_id),
                    );
                    card.button_action(
                        indexed_session_key(KEY_SESSION_TRACK_ARM_BASE, idx),
                        ButtonDesc::new(Rect::ZERO, COPY_BTN_ARM)
                            .with_variant(if track.record_arm.armed {
                                ButtonVariant::Primary
                            } else {
                                ButtonVariant::Subtle
                            })
                            .compact()
                            .with_accessible_name(format!(
                                "{} {}",
                                track.name.as_str(),
                                COPY_BTN_ARM
                            )),
                        SessionViewAction::ToggleTrackRecordArm(track_id),
                    );
                    card.button_action(
                        indexed_session_key(KEY_SESSION_TRACK_STOP_BASE, idx),
                        ButtonDesc::new(Rect::ZERO, COPY_BTN_STOP_TRACK)
                            .with_variant(ButtonVariant::Subtle)
                            .compact()
                            .with_accessible_name(format!(
                                "{} {}",
                                track.name.as_str(),
                                COPY_BTN_STOP_TRACK
                            )),
                        SessionViewAction::StopTrack { track_id },
                    );
                },
            );
        }
    });
}

fn build_matrix_and_master_row(
    props: &SessionViewPanelProps<'_>,
    layout: SessionGridLayout,
    dark: bool,
    root: &mut ViewBuilder<'_>,
) {
    let row_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .flex_grow(1.0)
        .gap(8.0);
    root.container(session_key("daw_session_body_row"), row_desc, |row| {
        let canvas_w = layout.total_width(props.project.tracks.len());
        let canvas_h = layout.total_height(props.session_doc.scenes.len());
        let cmds = build_session_matrix_draw_commands(
            props.project,
            props.session_doc,
            props.view_state,
            layout,
            dark,
        );
        row.canvas_draw_list(
            KEY_SESSION_MATRIX_CANVAS,
            Some(Vec2::new(canvas_w, canvas_h)),
            cmds,
        );
        row.declare_semantic(
            KEY_SESSION_MATRIX_CANVAS,
            Role::Canvas,
            COPY_ACC_MATRIX_CANVAS,
        );

        let master_desc = RawNodeDesc::container()
            .column()
            .width(Dim::px(184.0))
            .fill(Token::SURFACE_RAISED.raw())
            .padding(Edges::ltrb(8.0, 6.0, 8.0, 6.0))
            .gap(6.0);
        row.container(KEY_SESSION_MASTER_COLUMN, master_desc, |col| {
            col.text(
                session_key("daw_session_master_title"),
                COPY_MASTER_COLUMN_HEADER,
                TextStyle::sized(12.0),
            );
            for (idx, scene) in props.session_doc.scenes.iter().enumerate() {
                let meta = format_scene_meta_label(
                    scene.bpm_override,
                    scene
                        .time_signature_override
                        .map(|ts| (ts.numerator(), ts.beat_unit().denominator())),
                );
                let label = if meta.is_empty() {
                    format!("{COPY_BTN_TRIGGER_SCENE} · {}", scene.name.as_str())
                } else {
                    format!("{} · {meta}", scene.name.as_str())
                };
                col.button_action(
                    indexed_session_key(KEY_SESSION_SCENE_TRIGGER_BASE, idx),
                    ButtonDesc::new(Rect::ZERO, label)
                        .with_variant(if props.view_state.selected_scene_id == Some(scene.id) {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Secondary
                        })
                        .compact()
                        .with_accessible_name(format!(
                            "{COPY_BTN_TRIGGER_SCENE} {}",
                            scene.name.as_str()
                        )),
                    SessionViewAction::TriggerScene { scene_id: scene.id },
                );
            }
            col.declare_semantic(
                KEY_SESSION_MASTER_COLUMN,
                Role::Group,
                COPY_ACC_MASTER_COLUMN,
            );
        });
    });
}

fn build_slot_quantize_strip(props: &SessionViewPanelProps<'_>, root: &mut ViewBuilder<'_>) {
    let Some(selected) = props.view_state.selected_slot else {
        return;
    };
    let current_q = props
        .session_doc
        .slot(selected.track_id, selected.scene_id)
        .map_or(
            unbound_daw_core::session_launcher::LaunchQuantize::Global,
            |slot| slot.quantize,
        );
    let strip_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(8.0, 4.0, 8.0, 4.0))
        .gap(4.0);
    root.container(session_key("daw_session_slot_q_strip"), strip_desc, |bar| {
        bar.text(
            session_key("daw_session_slot_q_label"),
            COPY_SLOT_QUANTIZE_LABEL,
            TextStyle::sized(11.0),
        );
        for (idx, quantize) in SLOT_QUANTIZE_OPTIONS.iter().copied().enumerate() {
            let label = quantize_label(quantize);
            bar.button_action(
                indexed_session_key(KEY_SESSION_SLOT_QUANTIZE_BTN_BASE, idx),
                ButtonDesc::new(Rect::ZERO, label)
                    .with_variant(if current_q == quantize {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(format!("{COPY_SLOT_QUANTIZE_LABEL} {label}")),
                SessionViewAction::SetSlotQuantize {
                    track_id: selected.track_id,
                    scene_id: selected.scene_id,
                    quantize,
                },
            );
        }
    });
}

fn build_arrangement_handoff_banner(props: &SessionViewPanelProps<'_>, root: &mut ViewBuilder<'_>) {
    let card_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(12.0, 10.0, 12.0, 10.0))
        .gap(10.0);
    root.container(KEY_SESSION_ARRANGEMENT_HANDOFF, card_desc, |banner| {
        banner.text(
            session_key("daw_session_arrangement_hint"),
            COPY_ARRANGEMENT_HANDOFF_HINT,
            TextStyle::sized(12.0),
        );
        banner.button_action(
            session_key("daw_session_return_btn"),
            ButtonDesc::new(Rect::ZERO, COPY_MODE_SESSION)
                .with_variant(ButtonVariant::Primary)
                .compact()
                .with_accessible_name(COPY_MODE_SESSION),
            SessionViewAction::SetViewMode(WorkspaceViewMode::Session),
        );
        if props.is_recording_arrangement {
            banner.badge(
                session_key("daw_session_arr_rec_badge"),
                BadgeDesc::label(format_recording_badge(true, props.recorded_segment_count)),
            );
        }
    });
}

fn build_status_bar(props: &SessionViewPanelProps<'_>, root: &mut ViewBuilder<'_>) {
    let bar_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(8.0, 4.0, 8.0, 4.0))
        .gap(8.0);
    root.container(KEY_SESSION_STATUS_BAR, bar_desc, |bar| {
        bar.badge(
            session_key("daw_session_status_badge"),
            BadgeDesc::label(props.view_state.status_message.clone()),
        );
        if let Some(err) = &props.view_state.last_error {
            bar.badge(
                session_key("daw_session_error_badge"),
                BadgeDesc::label(err.clone()),
            );
        }
    });
}

pub struct SessionViewHarnessApp {
    pub project: Project,
    pub controller: SessionViewController,
    pub viewport: Vec2,
}

impl SessionViewHarnessApp {
    pub fn new(project: Project, viewport: Vec2) -> Self {
        Self {
            project,
            controller: SessionViewController::new(),
            viewport,
        }
    }
}

impl Application for SessionViewHarnessApp {
    type State = ();

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {}

    fn reduce(
        &mut self,
        _state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<SessionViewAction>(ctx) {
            let _ = self.controller.apply_action(&mut self.project, action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, _state: &Self::State, builder: &mut ViewBuilder<'_>) {
        let doc = load_session_document(&self.project).unwrap_or_default();
        let props = SessionViewPanelProps {
            project: &self.project,
            session_doc: &doc,
            view_state: &self.controller.view_state,
            is_recording_arrangement: self.controller.recorder.is_recording(),
            recorded_segment_count: self.controller.recorder.segments().len(),
            can_undo: self.controller.history.can_undo(),
            can_redo: self.controller.history.can_redo(),
            viewport: self.viewport,
        };
        build_session_view_panel(&props, builder);
    }
}
