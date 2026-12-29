use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_daw_core::arranger_track::{
    ArrangerSectionKind, ArrangerTrackDocument, load_arranger_track,
};
use unbound_daw_core::model::Project;
use unbound_daw_core::timebase::TickRange;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::{ThemeKind, Token};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{
    COPY_ACC_ARRANGER_CANVAS, COPY_ACC_ARRANGER_PANEL, COPY_ACC_CONTEXT_STRIP, COPY_ARRANGER_EMPTY,
    COPY_ARRANGER_TITLE, COPY_BADGE_LOOP_ACTIVE, COPY_BTN_ADD_SECTION, COPY_BTN_CYCLE_KIND,
    COPY_BTN_DELETE_SECTION, COPY_BTN_DUPLICATE_SECTION, COPY_BTN_LOOP_SECTION, COPY_BTN_REDO,
    COPY_BTN_UNDO, format_section_block_label, format_section_count_badge, section_kind_label,
};
use super::state::ArrangerTrackViewState;
use super::types::{
    ARRANGER_BLOCK_INSET_Y_PX, ARRANGER_LANE_HEIGHT_PX, ArrangerDragState, ArrangerLaneViewport,
    ArrangerTrackAction, KEY_ARRANGER_ADD_BTN, KEY_ARRANGER_CONTEXT_STRIP,
    KEY_ARRANGER_CYCLE_KIND_BTN, KEY_ARRANGER_DELETE_BTN, KEY_ARRANGER_DUPLICATE_BTN,
    KEY_ARRANGER_KIND_BTN_BASE, KEY_ARRANGER_LOOP_BTN, KEY_ARRANGER_REDO_BTN,
    KEY_ARRANGER_TRACK_CANVAS, KEY_ARRANGER_TRACK_HEADER, KEY_ARRANGER_TRACK_PANEL,
    KEY_ARRANGER_UNDO_BTN, arranger_key, indexed_arranger_key, section_block_x_bounds,
    section_palette_accent, section_palette_fill,
};

#[allow(clippy::too_many_arguments)]
pub fn build_arranger_track_draw_commands(
    document: &ArrangerTrackDocument,
    state: &ArrangerTrackViewState,
    viewport: ArrangerLaneViewport,
    playhead_tick: u64,
    loop_enabled: bool,
    loop_region: Option<TickRange>,
    dark: bool,
) -> Vec<Draw2dCommand> {
    let w = viewport.canvas_width.max(160.0);
    let h = viewport.canvas_height.max(ARRANGER_LANE_HEIGHT_PX);
    let mut cmds = Vec::with_capacity(document.len() * 6 + 12);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [6.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE_SUNKEN),
        stroke: Draw2dColor::Token(Token::OUTLINE),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    if document.is_empty() {
        cmds.push(
            Draw2dCommand::text(
                Rect::new(12.0, (h - 16.0) * 0.5, (w - 24.0).max(40.0), 16.0),
                COPY_ARRANGER_EMPTY,
                11.0,
                Draw2dColor::Token(Token::ON_SURFACE),
            )
            .with_opacity(0.68),
        );
    }

    let block_y = ARRANGER_BLOCK_INSET_Y_PX;
    let block_h = (h - ARRANGER_BLOCK_INSET_Y_PX * 2.0).max(20.0);

    for section in &document.sections {
        let (raw_x0, raw_x1) = match state.drag_state {
            Some(ArrangerDragState::ResizeLeft {
                section_id,
                preview_start_tick,
                preview_duration_ticks,
                ..
            }) if section_id == section.id => {
                let x0 = viewport.tick_to_x(preview_start_tick.get());
                let x1 = viewport.tick_to_x(
                    preview_start_tick
                        .get()
                        .saturating_add(preview_duration_ticks.get()),
                );
                (x0, x1.max(x0 + 24.0))
            }
            Some(ArrangerDragState::ResizeRight {
                section_id,
                origin_start_tick,
                preview_duration_ticks,
                ..
            }) if section_id == section.id => {
                let x0 = viewport.tick_to_x(origin_start_tick.get());
                let x1 = viewport.tick_to_x(
                    origin_start_tick
                        .get()
                        .saturating_add(preview_duration_ticks.get()),
                );
                (x0, x1.max(x0 + 24.0))
            }
            _ => section_block_x_bounds(section, viewport),
        };

        if raw_x1 < 0.0 || raw_x0 > w {
            continue;
        }
        let x0 = raw_x0.max(2.0);
        let x1 = raw_x1.min(w - 2.0);
        let bw = (x1 - x0).max(8.0);

        let is_selected = state.selected_section_id == Some(section.id);
        let is_hovered = state.hovered_section_id == Some(section.id);
        let is_dragged = matches!(
            state.drag_state,
            Some(ArrangerDragState::Reorder { section_id, .. }) if section_id == section.id
        );
        let is_looped = loop_enabled
            && loop_region.is_some_and(|range| section.tick_range().ok() == Some(range));

        let fill = section_palette_fill(section.color_index, dark);
        let accent = section_palette_accent(section.color_index);
        let stroke = if is_selected {
            Draw2dColor::Rgba([255, 255, 255, 245])
        } else if is_looped {
            Draw2dColor::Token(Token::WARNING)
        } else {
            accent
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(x0, block_y, bw, block_h),
            radii: [5.0; 4],
            fill,
            stroke,
            stroke_width: if is_selected || is_looped { 2.0 } else { 1.0 },
            opacity: if is_dragged { 0.45 } else { 1.0 },
        });

        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(x0 + 1.0, block_y + 1.0, 4.0, (block_h - 2.0).max(4.0)),
            fill: accent,
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: if is_dragged { 0.55 } else { 0.96 },
        });

        if is_selected || is_hovered {
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(x0 + 6.0, block_y + 6.0),
                end: Vec2::new(x0 + 6.0, block_y + block_h - 6.0),
                color: Draw2dColor::Rgba([255, 255, 255, 190]),
                width: 1.5,
                opacity: 0.9,
            });
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(x1 - 4.0, block_y + 6.0),
                end: Vec2::new(x1 - 4.0, block_y + block_h - 6.0),
                color: Draw2dColor::Rgba([255, 255, 255, 190]),
                width: 1.5,
                opacity: 0.9,
            });
        }

        let label = format_section_block_label(
            section.name.as_str(),
            section.duration_ticks.get(),
            viewport.ticks_per_bar,
        );
        let text_w = (bw - 14.0).max(16.0);
        cmds.push(Draw2dCommand::text(
            Rect::new(x0 + 9.0, block_y + (block_h - 14.0) * 0.5, text_w, 15.0),
            label,
            11.0,
            Draw2dColor::Rgba([255, 255, 255, 250]),
        ));

        if is_looped && bw >= 76.0 {
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(x1 - 46.0, block_y + 5.0, 40.0, 16.0),
                radii: [3.0; 4],
                fill: Draw2dColor::Rgba([20, 24, 30, 190]),
                stroke: Draw2dColor::Token(Token::WARNING),
                stroke_width: 1.0,
                opacity: 0.95,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(x1 - 43.0, block_y + 7.0, 34.0, 12.0),
                COPY_BADGE_LOOP_ACTIVE,
                9.5,
                Draw2dColor::Token(Token::WARNING),
            ));
        }
    }

    if let Some(ArrangerDragState::Reorder {
        section_id,
        pointer_x,
        preview_insert_x,
        ..
    }) = state.drag_state
    {
        if let Some(sec) = document.section(section_id) {
            let (orig_x0, orig_x1) = section_block_x_bounds(sec, viewport);
            let ghost_w = (orig_x1 - orig_x0).clamp(48.0, 220.0);
            let ghost_x = (pointer_x - ghost_w * 0.5).clamp(2.0, (w - ghost_w - 2.0).max(2.0));
            cmds.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(ghost_x, block_y, ghost_w, block_h),
                radii: [5.0; 4],
                fill: section_palette_fill(sec.color_index, dark),
                stroke: Draw2dColor::Rgba([255, 255, 255, 240]),
                stroke_width: 1.5,
                opacity: 0.72,
            });
        }

        let insert_x = preview_insert_x.clamp(2.0, (w - 2.0).max(2.0));
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(insert_x, 1.0),
            end: Vec2::new(insert_x, h - 1.0),
            color: Draw2dColor::Rgba([255, 224, 92, 255]),
            width: 3.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(insert_x, 5.0),
            radius: 4.0,
            fill: Draw2dColor::Rgba([255, 224, 92, 255]),
            stroke: Draw2dColor::Rgba([28, 30, 36, 255]),
            stroke_width: 1.0,
            opacity: 1.0,
        });
    }

    let playhead_x = viewport.tick_to_x(playhead_tick);
    if playhead_x >= 0.0 && playhead_x <= w {
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(playhead_x, 0.0),
            end: Vec2::new(playhead_x, h),
            color: Draw2dColor::Token(Token::ERROR),
            width: 1.5,
            opacity: 0.9,
        });
    }

    cmds
}

#[allow(clippy::too_many_arguments)]
pub fn build_arranger_track_panel(
    project: &Project,
    state: &ArrangerTrackViewState,
    scroll_x_ticks: u64,
    pixels_per_tick: f32,
    playhead_tick: u64,
    viewport_width: f32,
    view: &mut ViewBuilder<'_>,
) {
    let document = load_arranger_track(project).unwrap_or_default();
    let dark = matches!(state.theme, ThemeKind::Dark);
    let ticks_per_bar = ArrangerTrackViewState::ticks_per_bar(project);
    let panel_w = viewport_width.max(360.0);
    let canvas_w = (panel_w - 16.0).max(240.0);
    let viewport = ArrangerLaneViewport {
        scroll_x_ticks,
        pixels_per_tick,
        ticks_per_bar,
        canvas_width: canvas_w,
        canvas_height: ARRANGER_LANE_HEIGHT_PX,
    };

    let selected_id = state
        .selected_section_id
        .filter(|id| document.section(*id).is_some())
        .or_else(|| document.sections.first().map(|s| s.id));

    let panel_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(panel_w))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(8.0, 6.0, 8.0, 6.0))
        .gap(6.0);

    view.container(KEY_ARRANGER_TRACK_PANEL, panel_desc, |panel| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);

        panel.container(KEY_ARRANGER_TRACK_HEADER, header_desc, |row| {
            row.text(
                arranger_key("daw_arranger_title"),
                COPY_ARRANGER_TITLE,
                TextStyle::sized(13.0),
            );
            row.badge(
                arranger_key("daw_arranger_count_badge"),
                BadgeDesc::label(format_section_count_badge(document.len())),
            );

            row.button_action(
                KEY_ARRANGER_ADD_BTN,
                ButtonDesc::new(Rect::ZERO, COPY_BTN_ADD_SECTION)
                    .with_variant(ButtonVariant::Primary)
                    .compact()
                    .with_accessible_name(COPY_BTN_ADD_SECTION),
                ArrangerTrackAction::AddSection {
                    kind: ArrangerSectionKind::Chorus,
                    duration_bars: 4,
                },
            );

            if let Some(target_id) = selected_id {
                row.button_action(
                    KEY_ARRANGER_LOOP_BTN,
                    ButtonDesc::new(Rect::ZERO, COPY_BTN_LOOP_SECTION)
                        .with_variant(ButtonVariant::Subtle)
                        .compact()
                        .with_accessible_name(COPY_BTN_LOOP_SECTION),
                    ArrangerTrackAction::LoopSection(target_id),
                );
                row.button_action(
                    KEY_ARRANGER_DUPLICATE_BTN,
                    ButtonDesc::new(Rect::ZERO, COPY_BTN_DUPLICATE_SECTION)
                        .with_variant(ButtonVariant::Subtle)
                        .compact()
                        .with_accessible_name(COPY_BTN_DUPLICATE_SECTION),
                    ArrangerTrackAction::DuplicateSection(target_id),
                );
                row.button_action(
                    KEY_ARRANGER_CYCLE_KIND_BTN,
                    ButtonDesc::new(Rect::ZERO, COPY_BTN_CYCLE_KIND)
                        .with_variant(ButtonVariant::Subtle)
                        .compact()
                        .with_accessible_name(COPY_BTN_CYCLE_KIND),
                    ArrangerTrackAction::CycleSectionKind(target_id),
                );
                row.button_action(
                    KEY_ARRANGER_DELETE_BTN,
                    ButtonDesc::new(Rect::ZERO, COPY_BTN_DELETE_SECTION)
                        .with_variant(ButtonVariant::Subtle)
                        .compact()
                        .with_accessible_name(COPY_BTN_DELETE_SECTION),
                    ArrangerTrackAction::DeleteSection(target_id),
                );
            }

            row.button_action(
                KEY_ARRANGER_UNDO_BTN,
                ButtonDesc::new(Rect::ZERO, COPY_BTN_UNDO)
                    .with_variant(if state.can_undo() {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(COPY_BTN_UNDO),
                ArrangerTrackAction::Undo,
            );
            row.button_action(
                KEY_ARRANGER_REDO_BTN,
                ButtonDesc::new(Rect::ZERO, COPY_BTN_REDO)
                    .with_variant(if state.can_redo() {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(COPY_BTN_REDO),
                ArrangerTrackAction::Redo,
            );

            row.badge(
                arranger_key("daw_arranger_status_badge"),
                BadgeDesc::label(state.status_message.clone()),
            );
        });

        let commands = build_arranger_track_draw_commands(
            &document,
            state,
            viewport,
            playhead_tick,
            project.loop_enabled,
            project.loop_region,
            dark,
        );
        panel.canvas_draw_list(
            KEY_ARRANGER_TRACK_CANVAS,
            Some(Vec2::new(canvas_w, ARRANGER_LANE_HEIGHT_PX)),
            commands,
        );
        panel.declare_semantic(
            KEY_ARRANGER_TRACK_CANVAS,
            Role::Canvas,
            COPY_ACC_ARRANGER_CANVAS,
        );

        if let Some(menu_id) = state
            .context_menu_section_id
            .filter(|id| document.section(*id).is_some())
        {
            let current_kind = document.section(menu_id).map(|s| s.kind);
            let strip_desc = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .fill(Token::SURFACE.raw())
                .padding(Edges::ltrb(6.0, 4.0, 6.0, 4.0))
                .gap(4.0);
            panel.container(KEY_ARRANGER_CONTEXT_STRIP, strip_desc, |strip| {
                for (idx, kind) in ArrangerSectionKind::ALL.iter().copied().enumerate() {
                    let is_active = current_kind == Some(kind);
                    let label = section_kind_label(kind);
                    strip.button_action(
                        indexed_arranger_key(KEY_ARRANGER_KIND_BTN_BASE, idx),
                        ButtonDesc::new(Rect::ZERO, label)
                            .with_variant(if is_active {
                                ButtonVariant::Primary
                            } else {
                                ButtonVariant::Subtle
                            })
                            .compact()
                            .with_accessible_name(format!("切换为{label}")),
                        ArrangerTrackAction::SetSectionKind {
                            section_id: menu_id,
                            kind,
                        },
                    );
                }
            });
            panel.declare_semantic(
                KEY_ARRANGER_CONTEXT_STRIP,
                Role::Group,
                COPY_ACC_CONTEXT_STRIP,
            );
        }
    });

    view.declare_semantic(
        KEY_ARRANGER_TRACK_PANEL,
        Role::Group,
        COPY_ACC_ARRANGER_PANEL,
    );
}
