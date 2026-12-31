use unbound_app::Edges;
use unbound_app::prelude::{
    AppContext, AppEvent, Application, BadgeDesc, ButtonDesc, ButtonVariant, Dim, DirtyFlags,
    EventOutcome, RawNodeDesc, Role, TextStyle, ViewBuilder,
};
use unbound_daw_core::timebase::PPQ;
use unbound_daw_core::workspace_ergonomics::{
    AdaptiveDensityPreset, CanvasSurface, GridLineKind, GridMode, PrimaryWorkspaceMode,
    generate_visible_grid_lines,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::workspace_ergonomics::copy::{
    COPY_ACC_DOCK_PANEL, COPY_ACC_GESTURE_PANEL, COPY_ACC_GRID_CANVAS, COPY_ACC_ROOT,
    COPY_ACC_STATUS_BAR, COPY_ACC_TOP_TOOLBAR, COPY_BADGE_ADAPTIVE_GRID, COPY_BADGE_FIXED_GRID,
    COPY_BTN_MODE_ADAPTIVE, COPY_BTN_MODE_FIXED, COPY_BTN_RETURN_ARRANGEMENT,
    COPY_BTN_TOGGLE_SESSION, COPY_BTN_TRIPLET, COPY_BTN_ZOOM_FIT_ALL, COPY_BTN_ZOOM_IN,
    COPY_BTN_ZOOM_OUT, COPY_BTN_ZOOM_REDO, COPY_BTN_ZOOM_SELECTION, COPY_BTN_ZOOM_UNDO,
    COPY_CLIP_BASS_LINE, COPY_CLIP_DRUM_GROOVE, COPY_CLIP_MAIN_LEAD, COPY_DOCK_STATE_CLOSED,
    COPY_DOCK_STATE_COMPACT, COPY_DOCK_STATE_OPEN, COPY_SECTION_DOCK_REGISTRY,
    COPY_SECTION_GESTURE_CHEATSHEET, COPY_SECTION_GRID_PREVIEW, COPY_SELECTION_LABEL,
    COPY_STATUS_MODIFIER_PREFIX, COPY_TITLE_WORKBENCH, format_bar_label, format_grid_spacing_badge,
    format_relative_offset_tag, format_zoom_history_step, format_zoom_scale_readout,
};
use crate::views::workspace_ergonomics::state::WorkspaceErgonomicsState;
use crate::views::workspace_ergonomics::types::{
    KEY_ERGO_BODY_ROW, KEY_ERGO_DENSITY_BTN_BASE, KEY_ERGO_DOCK_PANEL, KEY_ERGO_DOCK_VIEW_BTN_BASE,
    KEY_ERGO_GESTURE_MATRIX, KEY_ERGO_GESTURE_ROW_BASE, KEY_ERGO_GRID_CAPSULE,
    KEY_ERGO_MAIN_CANVAS, KEY_ERGO_MAIN_CANVAS_PANEL, KEY_ERGO_MOD_ALT_BTN, KEY_ERGO_MOD_CTRL_BTN,
    KEY_ERGO_MOD_SHIFT_BTN, KEY_ERGO_MODE_TOGGLE_BTN, KEY_ERGO_PRIMARY_MODE_BTN, KEY_ERGO_ROOT,
    KEY_ERGO_SIDE_PANEL, KEY_ERGO_SNAP_CYCLE_BTN, KEY_ERGO_STATUS_BAR, KEY_ERGO_SURFACE_TAB_BASE,
    KEY_ERGO_THEME_BTN, KEY_ERGO_TOP_TOOLBAR, KEY_ERGO_TRIPLET_BTN, KEY_ERGO_ZOOM_BAR,
    KEY_ERGO_ZOOM_FIT_BTN, KEY_ERGO_ZOOM_IN_BTN, KEY_ERGO_ZOOM_OUT_BTN, KEY_ERGO_ZOOM_REDO_BTN,
    KEY_ERGO_ZOOM_SEL_BTN, KEY_ERGO_ZOOM_UNDO_BTN, WorkspaceErgonomicsAction,
    WorkspaceErgonomicsPalette, WorkspaceErgonomicsViewportMetrics, ergo_key, indexed_ergo_key,
};

pub fn build_ergonomics_grid_canvas_commands(
    state: &WorkspaceErgonomicsState,
    canvas_size: Vec2,
) -> Vec<Draw2dCommand> {
    let palette = WorkspaceErgonomicsPalette::for_theme(state.visual_theme);
    let w = canvas_size.x.max(420.0);
    let h = canvas_size.y.max(240.0);
    let ruler_h = 34.0_f32;
    let footer_h = 26.0_f32;
    let track_area_y = ruler_h + 2.0;
    let track_area_h = (h - track_area_y - footer_h - 6.0).max(160.0);
    let snap = state.zoom_history.current();
    let resolved = state.resolved_grid();
    let lines = state
        .time_signature
        .map(|time_signature| {
            generate_visible_grid_lines(
                snap.scroll_x_ticks,
                w as f64,
                snap.pixels_per_tick,
                time_signature,
                &resolved,
            )
        })
        .unwrap_or_default();

    let mut cmds = Vec::with_capacity(lines.len() * 2 + 40);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [8.0; 4],
        fill: WorkspaceErgonomicsPalette::to_draw2d(palette.canvas_bg),
        stroke: WorkspaceErgonomicsPalette::to_draw2d(palette.border),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(1.0, 1.0, w - 2.0, ruler_h),
        radii: [7.0, 7.0, 0.0, 0.0],
        fill: WorkspaceErgonomicsPalette::to_draw2d(palette.ruler_bg),
        stroke: Draw2dColor::Rgba([0, 0, 0, 0]),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let (sel_start, sel_end) = state.selection_range;
    let sel_x0 = (((sel_start.get() as f64) - snap.scroll_x_ticks) * snap.pixels_per_tick)
        .clamp(0.0, w as f64) as f32;
    let sel_x1 = (((sel_end.get() as f64) - snap.scroll_x_ticks) * snap.pixels_per_tick)
        .clamp(0.0, w as f64) as f32;
    if sel_x1 > sel_x0 + 2.0 {
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(sel_x0, track_area_y, sel_x1 - sel_x0, track_area_h),
            fill: WorkspaceErgonomicsPalette::to_draw2d(palette.selection_fill),
            stroke: WorkspaceErgonomicsPalette::to_draw2d(palette.accent),
            stroke_width: 1.0,
            opacity: 0.22,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(sel_x0 + 6.0, track_area_y + 4.0, 110.0, 16.0),
            COPY_SELECTION_LABEL,
            11.0,
            WorkspaceErgonomicsPalette::to_draw2d(palette.accent),
        ));
    }

    for line in &lines {
        let x = line.x_px as f32;
        if x < 2.0 || x > w - 2.0 {
            continue;
        }
        let (color, width, opacity) = match line.kind {
            GridLineKind::Bar => (palette.grid_bar, 1.5, 0.92),
            GridLineKind::Beat => (palette.grid_beat, 1.0, 0.72),
            GridLineKind::Subdivision => (palette.grid_sub, 1.0, 0.52),
        };
        let top_y = match line.kind {
            GridLineKind::Bar => 4.0,
            GridLineKind::Beat => ruler_h * 0.5,
            GridLineKind::Subdivision => ruler_h,
        };
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, top_y),
            end: Vec2::new(x, h - footer_h - 2.0),
            color: WorkspaceErgonomicsPalette::to_draw2d(color),
            width,
            opacity,
        });
        if line.kind == GridLineKind::Bar && x + 68.0 < w {
            cmds.push(Draw2dCommand::text(
                Rect::new(x + 4.0, 6.0, 68.0, 18.0),
                format_bar_label(line.bar_number),
                11.0,
                WorkspaceErgonomicsPalette::to_draw2d(palette.text_primary),
            ));
        }
    }

    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(1.0, ruler_h),
        end: Vec2::new(w - 1.0, ruler_h),
        color: WorkspaceErgonomicsPalette::to_draw2d(palette.border),
        width: 1.0,
        opacity: 1.0,
    });

    let lane_h = ((track_area_h - 26.0) / 3.0).clamp(48.0, 88.0);
    let clips = [
        (
            0usize,
            PPQ * 2,
            PPQ * 4,
            COPY_CLIP_MAIN_LEAD,
            palette.clip_primary,
        ),
        (
            1usize,
            state.preview_clip_origin_tick.get(),
            PPQ * 4,
            COPY_CLIP_DRUM_GROOVE,
            palette.clip_secondary,
        ),
        (
            2usize,
            PPQ * 6,
            PPQ * 4,
            COPY_CLIP_BASS_LINE,
            palette.clip_tertiary,
        ),
    ];

    let snap_sample = state.preview_relative_snap_sample();
    for (lane_idx, start_t, dur_t, title, fill_color) in clips {
        let lane_y = track_area_y + 22.0 + (lane_idx as f32) * lane_h;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(1.0, lane_y + lane_h - 2.0),
            end: Vec2::new(w - 1.0, lane_y + lane_h - 2.0),
            color: WorkspaceErgonomicsPalette::to_draw2d(palette.grid_sub),
            width: 1.0,
            opacity: 0.7,
        });

        let raw_x0 = (((start_t as f64) - snap.scroll_x_ticks) * snap.pixels_per_tick) as f32;
        let raw_x1 =
            ((((start_t + dur_t) as f64) - snap.scroll_x_ticks) * snap.pixels_per_tick) as f32;
        let x0 = raw_x0.clamp(4.0, w - 12.0);
        let x1 = raw_x1.clamp(x0 + 24.0, w - 4.0);
        let clip_rect = Rect::new(
            x0,
            lane_y + 6.0,
            (x1 - x0).max(24.0),
            (lane_h - 14.0).max(28.0),
        );

        cmds.push(Draw2dCommand::RoundedRect {
            rect: clip_rect,
            radii: [6.0; 4],
            fill: WorkspaceErgonomicsPalette::to_draw2d(fill_color),
            stroke: WorkspaceErgonomicsPalette::to_draw2d(palette.text_primary),
            stroke_width: 1.0,
            opacity: 0.88,
        });

        let clip_text_color = WorkspaceErgonomicsPalette::to_draw2d(
            crate::views::studio_theme::palette::Rgba8::rgb(248, 250, 254),
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(
                clip_rect.origin.x + 8.0,
                clip_rect.origin.y + 6.0,
                clip_rect.size.x - 12.0,
                18.0,
            ),
            title,
            12.0,
            clip_text_color,
        ));

        if lane_idx == 1 {
            let tag = format_relative_offset_tag(snap_sample.preserved_offset_ticks);
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    clip_rect.origin.x + 8.0,
                    clip_rect.origin.y + 24.0,
                    clip_rect.size.x - 12.0,
                    16.0,
                ),
                tag,
                10.5,
                clip_text_color,
            ));
        }
    }

    let playhead_x = (((state.playhead_tick.get() as f64) - snap.scroll_x_ticks)
        * snap.pixels_per_tick)
        .clamp(4.0, (w - 4.0) as f64) as f32;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(playhead_x, 2.0),
        end: Vec2::new(playhead_x, h - footer_h - 2.0),
        color: WorkspaceErgonomicsPalette::to_draw2d(palette.playhead),
        width: 2.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(1.0, h - footer_h, w - 2.0, footer_h - 1.0),
        radii: [0.0, 0.0, 7.0, 7.0],
        fill: WorkspaceErgonomicsPalette::to_draw2d(palette.ruler_bg),
        stroke: Draw2dColor::Rgba([0, 0, 0, 0]),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(10.0, h - footer_h + 5.0, w - 20.0, 16.0),
        format!(
            "{} · 吸附模式：{} · {}",
            format_zoom_scale_readout(snap.pixels_per_beat(), snap.track_height_px),
            state.grid_config.snap_mode.label_zh(),
            snap.label
        ),
        11.0,
        WorkspaceErgonomicsPalette::to_draw2d(palette.text_secondary),
    ));

    cmds
}

pub fn build_workspace_ergonomics_view(
    state: &WorkspaceErgonomicsState,
    metrics: WorkspaceErgonomicsViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.width_px))
        .height(Dim::px(metrics.height_px))
        .fill(Token::SURFACE.raw())
        .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
        .gap(8.0);

    view.container(KEY_ERGO_ROOT, root_desc, |root| {
        root.declare_semantic(KEY_ERGO_ROOT, Role::Group, COPY_ACC_ROOT);
        build_top_toolbar(state, metrics, root);

        let body_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .flex_grow(1.0)
            .gap(8.0);
        root.container(KEY_ERGO_BODY_ROW, body_desc, |body| {
            build_main_canvas_panel(state, metrics, body);
            build_side_panel(state, metrics, body);
        });

        build_modifier_status_bar(state, metrics, root);
    });
}

fn build_top_toolbar(
    state: &WorkspaceErgonomicsState,
    metrics: WorkspaceErgonomicsViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let resolved = state.resolved_grid();
    let toolbar_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .height(Dim::px(metrics.toolbar_height_px))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(10.0, 6.0, 10.0, 6.0))
        .gap(8.0);

    view.container(KEY_ERGO_TOP_TOOLBAR, toolbar_desc, |bar| {
        bar.declare_semantic(KEY_ERGO_TOP_TOOLBAR, Role::Group, COPY_ACC_TOP_TOOLBAR);

        let grid_desc = RawNodeDesc::container().row().flex_grow(1.0).gap(6.0);
        bar.container(KEY_ERGO_GRID_CAPSULE, grid_desc, |capsule| {
            capsule.badge(
                ergo_key("daw_ergo_mode_badge"),
                BadgeDesc::label(if resolved.is_adaptive {
                    COPY_BADGE_ADAPTIVE_GRID
                } else {
                    COPY_BADGE_FIXED_GRID
                }),
            );

            let spacing_text = format_grid_spacing_badge(
                resolved.division.short_label(resolved.triplet),
                resolved.spacing_px,
            );
            capsule.badge(
                ergo_key("daw_ergo_grid_readout"),
                BadgeDesc::label(spacing_text),
            );

            let mode_btn = ButtonDesc::new(
                Rect::ZERO,
                if resolved.is_adaptive {
                    COPY_BTN_MODE_ADAPTIVE
                } else {
                    COPY_BTN_MODE_FIXED
                },
            )
            .with_variant(if resolved.is_adaptive {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Subtle
            })
            .compact()
            .with_accessible_name(COPY_BADGE_ADAPTIVE_GRID);
            capsule.button_action(
                KEY_ERGO_MODE_TOGGLE_BTN,
                mode_btn,
                WorkspaceErgonomicsAction::ToggleAdaptiveMode,
            );

            if !metrics.compact {
                for (idx, preset) in AdaptiveDensityPreset::ALL.iter().enumerate() {
                    let active = matches!(
                        state.grid_config.mode,
                        GridMode::Adaptive(current) if current == *preset
                    );
                    let btn = ButtonDesc::new(Rect::ZERO, preset.label_zh())
                        .with_variant(if active {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Subtle
                        })
                        .compact()
                        .with_accessible_name(preset.label_zh());
                    capsule.button_action(
                        indexed_ergo_key(KEY_ERGO_DENSITY_BTN_BASE, idx),
                        btn,
                        WorkspaceErgonomicsAction::SelectDensityPreset(*preset),
                    );
                }
            }

            let snap_btn = ButtonDesc::new(Rect::ZERO, state.grid_config.snap_mode.label_zh())
                .with_variant(ButtonVariant::Primary)
                .compact()
                .with_accessible_name(state.grid_config.snap_mode.label_zh());
            capsule.button_action(
                KEY_ERGO_SNAP_CYCLE_BTN,
                snap_btn,
                WorkspaceErgonomicsAction::CycleSnapMode,
            );

            let triplet_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_TRIPLET)
                .with_variant(if state.grid_config.triplet {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(COPY_BTN_TRIPLET);
            capsule.button_action(
                KEY_ERGO_TRIPLET_BTN,
                triplet_btn,
                WorkspaceErgonomicsAction::ToggleTriplet,
            );
        });

        let zoom_desc = RawNodeDesc::container().row().gap(5.0);
        bar.container(KEY_ERGO_ZOOM_BAR, zoom_desc, |zoom| {
            let undo_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_ZOOM_UNDO)
                .with_variant(if state.zoom_history.can_undo() {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(COPY_BTN_ZOOM_UNDO);
            zoom.button_action(
                KEY_ERGO_ZOOM_UNDO_BTN,
                undo_btn,
                WorkspaceErgonomicsAction::ZoomUndo,
            );

            let redo_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_ZOOM_REDO)
                .with_variant(if state.zoom_history.can_redo() {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(COPY_BTN_ZOOM_REDO);
            zoom.button_action(
                KEY_ERGO_ZOOM_REDO_BTN,
                redo_btn,
                WorkspaceErgonomicsAction::ZoomRedo,
            );

            zoom.badge(
                ergo_key("daw_ergo_zoom_step_badge"),
                BadgeDesc::label(format_zoom_history_step(
                    state.zoom_history.cursor_index(),
                    state.zoom_history.len(),
                )),
            );

            let sel_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_ZOOM_SELECTION)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_BTN_ZOOM_SELECTION);
            zoom.button_action(
                KEY_ERGO_ZOOM_SEL_BTN,
                sel_btn,
                WorkspaceErgonomicsAction::ZoomToSelection,
            );

            let fit_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_ZOOM_FIT_ALL)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_BTN_ZOOM_FIT_ALL);
            zoom.button_action(
                KEY_ERGO_ZOOM_FIT_BTN,
                fit_btn,
                WorkspaceErgonomicsAction::FitFullProject,
            );

            let zoom_out_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_ZOOM_OUT)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_BTN_ZOOM_OUT);
            zoom.button_action(
                KEY_ERGO_ZOOM_OUT_BTN,
                zoom_out_btn,
                WorkspaceErgonomicsAction::ZoomOut,
            );

            let zoom_in_btn = ButtonDesc::new(Rect::ZERO, COPY_BTN_ZOOM_IN)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_BTN_ZOOM_IN);
            zoom.button_action(
                KEY_ERGO_ZOOM_IN_BTN,
                zoom_in_btn,
                WorkspaceErgonomicsAction::ZoomIn,
            );

            let theme_btn = ButtonDesc::new(Rect::ZERO, state.visual_theme.toggled().label_zh())
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(state.visual_theme.toggled().label_zh());
            zoom.button_action(
                KEY_ERGO_THEME_BTN,
                theme_btn,
                WorkspaceErgonomicsAction::ToggleTheme,
            );
        });
    });
}

fn build_main_canvas_panel(
    state: &WorkspaceErgonomicsState,
    metrics: WorkspaceErgonomicsViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let panel_desc = RawNodeDesc::container()
        .column()
        .flex_grow(1.0)
        .height(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
        .gap(8.0);

    view.container(KEY_ERGO_MAIN_CANVAS_PANEL, panel_desc, |panel| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        panel.container(ergo_key("daw_ergo_canvas_header"), header_desc, |hdr| {
            hdr.text(
                ergo_key("daw_ergo_workbench_title"),
                COPY_TITLE_WORKBENCH,
                TextStyle::sized(14.0),
            );
            hdr.badge(
                ergo_key("daw_ergo_section_preview_badge"),
                BadgeDesc::label(COPY_SECTION_GRID_PREVIEW),
            );
            hdr.badge(
                ergo_key("daw_ergo_primary_mode_badge"),
                BadgeDesc::label(state.dock_registry.primary_mode.label_zh()),
            );
        });

        let cmds = build_ergonomics_grid_canvas_commands(state, metrics.canvas_size);
        panel.canvas_draw_list(KEY_ERGO_MAIN_CANVAS, Some(metrics.canvas_size), cmds);
        panel.declare_semantic(KEY_ERGO_MAIN_CANVAS, Role::Group, COPY_ACC_GRID_CANVAS);
    });
}

fn build_side_panel(
    state: &WorkspaceErgonomicsState,
    metrics: WorkspaceErgonomicsViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let side_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.side_panel_width_px))
        .height(Dim::percent(100.0))
        .gap(8.0);

    view.container(KEY_ERGO_SIDE_PANEL, side_desc, |side| {
        build_dock_panel(state, side);
        build_gesture_matrix_panel(state, side);
    });
}

fn build_dock_panel(state: &WorkspaceErgonomicsState, view: &mut ViewBuilder<'_>) {
    let dock_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
        .gap(6.0);

    view.container(KEY_ERGO_DOCK_PANEL, dock_desc, |panel| {
        panel.declare_semantic(KEY_ERGO_DOCK_PANEL, Role::Group, COPY_ACC_DOCK_PANEL);

        let hdr_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        panel.container(ergo_key("daw_ergo_dock_hdr"), hdr_desc, |hdr| {
            hdr.text(
                ergo_key("daw_ergo_dock_title"),
                COPY_SECTION_DOCK_REGISTRY,
                TextStyle::sized(13.0),
            );
            let switch_label = match state.dock_registry.primary_mode {
                PrimaryWorkspaceMode::Arrangement => COPY_BTN_TOGGLE_SESSION,
                PrimaryWorkspaceMode::Session => COPY_BTN_RETURN_ARRANGEMENT,
            };
            let switch_btn = ButtonDesc::new(Rect::ZERO, switch_label)
                .with_variant(ButtonVariant::Primary)
                .compact()
                .with_accessible_name(switch_label);
            hdr.button_action(
                KEY_ERGO_PRIMARY_MODE_BTN,
                switch_btn,
                WorkspaceErgonomicsAction::TogglePrimaryMode,
            );
        });

        for (idx, item) in state.dock_registry.states().iter().enumerate() {
            let row_desc = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .fill(Token::SURFACE_SUNKEN.raw())
                .padding(Edges::ltrb(8.0, 4.0, 8.0, 4.0))
                .gap(6.0);
            panel.container(
                indexed_ergo_key(ergo_key("daw_ergo_dock_row"), idx),
                row_desc,
                |row| {
                    let status_text = if item.collapsed_by_compact {
                        COPY_DOCK_STATE_COMPACT
                    } else if item.open {
                        COPY_DOCK_STATE_OPEN
                    } else {
                        COPY_DOCK_STATE_CLOSED
                    };
                    let btn = ButtonDesc::new(Rect::ZERO, item.view.label_zh())
                        .with_variant(if item.open && !item.collapsed_by_compact {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Subtle
                        })
                        .compact()
                        .with_accessible_name(item.view.label_zh());
                    row.button_action(
                        indexed_ergo_key(KEY_ERGO_DOCK_VIEW_BTN_BASE, idx),
                        btn,
                        WorkspaceErgonomicsAction::ToggleDockView(item.view),
                    );
                    row.badge(
                        indexed_ergo_key(ergo_key("daw_ergo_dock_slot"), idx),
                        BadgeDesc::label(item.slot.label_zh()),
                    );
                    row.badge(
                        indexed_ergo_key(ergo_key("daw_ergo_dock_state"), idx),
                        BadgeDesc::label(status_text),
                    );
                },
            );
        }
    });
}

fn build_gesture_matrix_panel(state: &WorkspaceErgonomicsState, view: &mut ViewBuilder<'_>) {
    let matrix_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .flex_grow(1.0)
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
        .gap(6.0);

    view.container(KEY_ERGO_GESTURE_MATRIX, matrix_desc, |panel| {
        panel.declare_semantic(KEY_ERGO_GESTURE_MATRIX, Role::Group, COPY_ACC_GESTURE_PANEL);

        panel.text(
            ergo_key("daw_ergo_gesture_title"),
            COPY_SECTION_GESTURE_CHEATSHEET,
            TextStyle::sized(13.0),
        );

        let tabs_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(4.0);
        panel.container(ergo_key("daw_ergo_surface_tabs"), tabs_desc, |tabs| {
            for (idx, surface) in CanvasSurface::ALL.iter().enumerate() {
                let active = *surface == state.active_surface;
                let btn = ButtonDesc::new(Rect::ZERO, surface.label_zh())
                    .with_variant(if active {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(surface.label_zh());
                tabs.button_action(
                    indexed_ergo_key(KEY_ERGO_SURFACE_TAB_BASE, idx),
                    btn,
                    WorkspaceErgonomicsAction::SelectSurface(*surface),
                );
            }
        });

        let mods_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        panel.container(ergo_key("daw_ergo_mod_toggles"), mods_desc, |mods| {
            let alt_btn = ButtonDesc::new(Rect::ZERO, "Alt")
                .with_variant(if state.held_modifiers.alt {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name("切换 Alt 修饰键预览");
            mods.button_action(
                KEY_ERGO_MOD_ALT_BTN,
                alt_btn,
                WorkspaceErgonomicsAction::ToggleAltModifier,
            );

            let shift_btn = ButtonDesc::new(Rect::ZERO, "Shift")
                .with_variant(if state.held_modifiers.shift {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name("切换 Shift 修饰键预览");
            mods.button_action(
                KEY_ERGO_MOD_SHIFT_BTN,
                shift_btn,
                WorkspaceErgonomicsAction::ToggleShiftModifier,
            );

            let ctrl_btn = ButtonDesc::new(Rect::ZERO, "Ctrl")
                .with_variant(if state.held_modifiers.ctrl {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name("切换 Ctrl 修饰键预览");
            mods.button_action(
                KEY_ERGO_MOD_CTRL_BTN,
                ctrl_btn,
                WorkspaceErgonomicsAction::ToggleCtrlModifier,
            );
        });

        let bindings = state.gesture_bus.bindings_for_surface(state.active_surface);
        for (idx, binding) in bindings
            .iter()
            .filter(|b| !b.modifiers.is_empty())
            .take(6)
            .enumerate()
        {
            let matched = binding.modifiers == state.held_modifiers;
            let row_desc = RawNodeDesc::container()
                .row()
                .width(Dim::percent(100.0))
                .fill(if matched {
                    Token::ACCENT_SOFT.raw()
                } else {
                    Token::SURFACE_SUNKEN.raw()
                })
                .padding(Edges::ltrb(8.0, 4.0, 8.0, 4.0))
                .gap(6.0);
            panel.container(
                indexed_ergo_key(KEY_ERGO_GESTURE_ROW_BASE, idx),
                row_desc,
                |row| {
                    row.badge(
                        indexed_ergo_key(ergo_key("daw_ergo_gesture_combo"), idx),
                        BadgeDesc::label(format!(
                            "{} + {}",
                            binding.modifiers.combo_label(),
                            binding.trigger.label_zh()
                        )),
                    );
                    row.text(
                        indexed_ergo_key(ergo_key("daw_ergo_gesture_label"), idx),
                        binding.label_zh,
                        TextStyle::sized(11.5),
                    );
                },
            );
        }
    });
}

fn build_modifier_status_bar(
    state: &WorkspaceErgonomicsState,
    metrics: WorkspaceErgonomicsViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let hints = state.active_gesture_hints();
    let status_desc = RawNodeDesc::container()
        .row()
        .width(Dim::percent(100.0))
        .height(Dim::px(metrics.status_bar_height_px))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(10.0, 6.0, 10.0, 6.0))
        .gap(8.0);

    view.container(KEY_ERGO_STATUS_BAR, status_desc, |bar| {
        bar.declare_semantic(KEY_ERGO_STATUS_BAR, Role::Group, COPY_ACC_STATUS_BAR);

        bar.badge(
            ergo_key("daw_ergo_status_surface"),
            BadgeDesc::label(state.active_surface.label_zh()),
        );
        bar.badge(
            ergo_key("daw_ergo_status_mods"),
            BadgeDesc::label(format!(
                "{}：{}",
                COPY_STATUS_MODIFIER_PREFIX,
                state.held_modifiers.combo_label()
            )),
        );

        let summary_text = hints
            .iter()
            .take(if metrics.compact { 2 } else { 3 })
            .map(|item| format!("{} → {}", item.combo_zh, item.action_zh))
            .collect::<Vec<_>>()
            .join("  |  ");
        bar.text(
            ergo_key("daw_ergo_status_hints"),
            summary_text,
            TextStyle::sized(12.0),
        );
    });
}

pub struct WorkspaceErgonomicsHarnessApp {
    pub initial_state: WorkspaceErgonomicsState,
    pub metrics: WorkspaceErgonomicsViewportMetrics,
}

impl WorkspaceErgonomicsHarnessApp {
    pub fn new(
        mut state: WorkspaceErgonomicsState,
        width: f32,
        height: f32,
        scale_factor: f32,
    ) -> Self {
        state.apply_viewport_width(width);
        Self {
            initial_state: state,
            metrics: WorkspaceErgonomicsViewportMetrics::from_viewport(width, height, scale_factor),
        }
    }
}

impl Application for WorkspaceErgonomicsHarnessApp {
    type State = WorkspaceErgonomicsState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.initial_state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<WorkspaceErgonomicsAction>(ctx) {
            let _ = state.apply_action(action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_workspace_ergonomics_view(state, self.metrics, builder);
    }
}
