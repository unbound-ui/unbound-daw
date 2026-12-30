use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::orchestral_stage_ui::copy::{
    COPY_AXIS_BACK, COPY_AXIS_FRONT, COPY_AXIS_LEFT, COPY_AXIS_RIGHT, COPY_CONDUCTOR_PODIUM,
    COPY_EMPTY_SELECTION_HINT, COPY_MIC_ARRAY_OFF, COPY_MIC_ARRAY_ON, COPY_RAYS_OFF, COPY_RAYS_ON,
    COPY_STAGE_SUBTITLE, COPY_STAGE_TITLE, format_header_stats, format_section_footer_primary,
    format_section_footer_secondary, layout_mode_label,
};
use crate::views::orchestral_stage_ui::geometry::{
    MIC_ARRAY_SPECS, NODE_HIT_RADIUS_PX, STAGE_MAX_PRIMITIVES, STAGE_MAX_SECTIONS,
    STAGE_X_MAX_METERS, STAGE_X_MIN_METERS, STAGE_Y_MAX_METERS, STAGE_Y_MIN_METERS,
    StageViewportGeometry, rect_contains,
};
use crate::views::orchestral_stage_ui::state::{
    OrchestralStageAction, OrchestralStageUiState, StageLayoutMode, StageSectionNodeVm,
};
use crate::views::orchestral_stage_ui::theme_bridge::OrchestralStageColors;
use crate::views::studio_theme::ssot::DawThemeId;

#[must_use]
pub fn render_orchestral_stage_view(
    state: &OrchestralStageUiState,
    theme_id: DawThemeId,
    viewport_width: f32,
    viewport_height: f32,
) -> Vec<Draw2dCommand> {
    let colors = OrchestralStageColors::for_theme(theme_id);
    let geom = StageViewportGeometry::from_viewport(viewport_width, viewport_height);
    let mut cmds = Vec::with_capacity(256);

    cmds.push(Draw2dCommand::Rect {
        rect: geom.viewport_rect,
        fill: OrchestralStageColors::draw2d(colors.canvas_bg),
        stroke: OrchestralStageColors::draw2d(colors.canvas_bg.with_alpha(0)),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    push_header(&geom, state, &colors, &mut cmds);
    push_stage_backdrop(&geom, &colors, &mut cmds);
    if state.show_reflection_rays {
        push_reflection_rays(&geom, state, &colors, &mut cmds);
    }
    if state.show_mic_array {
        push_mic_array(&geom, &colors, &mut cmds);
    }
    push_conductor_podium(&geom, &colors, &mut cmds);
    push_section_nodes(&geom, state, &colors, &mut cmds);
    push_footer(&geom, state, &colors, &mut cmds);

    if cmds.len() > STAGE_MAX_PRIMITIVES {
        cmds.truncate(STAGE_MAX_PRIMITIVES);
    }
    cmds
}

#[must_use]
pub fn handle_stage_pointer_down(
    state: &mut OrchestralStageUiState,
    canvas_x: f32,
    canvas_y: f32,
    viewport_width: f32,
    viewport_height: f32,
) -> Option<OrchestralStageAction> {
    if !canvas_x.is_finite() || !canvas_y.is_finite() {
        return None;
    }
    let geom = StageViewportGeometry::from_viewport(viewport_width, viewport_height);
    if rect_contains(geom.layout_btn_rect, canvas_x, canvas_y) {
        let next_mode = match state.layout_mode {
            StageLayoutMode::American => StageLayoutMode::German,
            StageLayoutMode::German => StageLayoutMode::American,
        };
        state.switch_layout(next_mode);
        return Some(OrchestralStageAction::SwitchLayout(next_mode));
    }
    if rect_contains(geom.mic_btn_rect, canvas_x, canvas_y) {
        let next_val = !state.show_mic_array;
        state.show_mic_array = next_val;
        return Some(OrchestralStageAction::ToggleMicArray(next_val));
    }
    if rect_contains(geom.rays_btn_rect, canvas_x, canvas_y) {
        let next_val = !state.show_reflection_rays;
        state.show_reflection_rays = next_val;
        return Some(OrchestralStageAction::ToggleReflectionRays(next_val));
    }

    if let Some(hit_id) = hit_test_section(state, &geom, canvas_x, canvas_y) {
        state.selected_section_id = Some(hit_id.clone());
        state.dragging_section_id = Some(hit_id.clone());
        return Some(OrchestralStageAction::SelectSection(hit_id));
    }
    None
}

#[must_use]
pub fn handle_stage_pointer_drag(
    state: &mut OrchestralStageUiState,
    canvas_x: f32,
    canvas_y: f32,
    viewport_width: f32,
    viewport_height: f32,
) -> Option<OrchestralStageAction> {
    if !canvas_x.is_finite() || !canvas_y.is_finite() {
        return None;
    }
    let geom = StageViewportGeometry::from_viewport(viewport_width, viewport_height);
    let active_id = if let Some(dragging) = &state.dragging_section_id {
        dragging.clone()
    } else {
        let hit_id = hit_test_section(state, &geom, canvas_x, canvas_y)?;
        state.dragging_section_id = Some(hit_id.clone());
        state.selected_section_id = Some(hit_id.clone());
        hit_id
    };

    let (stage_x_meters, stage_y_meters) = geom.canvas_to_stage_meters(canvas_x, canvas_y);
    if let Some(section) = state
        .sections
        .iter_mut()
        .find(|s| s.section_id == active_id)
    {
        section.set_position(stage_x_meters, stage_y_meters);
        state.selected_section_id = Some(active_id.clone());
        return Some(OrchestralStageAction::MoveSection {
            section_id: active_id,
            stage_x_meters: section.stage_x_meters,
            stage_y_meters: section.stage_y_meters,
        });
    }
    None
}

pub fn handle_stage_pointer_up(state: &mut OrchestralStageUiState) {
    state.dragging_section_id = None;
}

fn hit_test_section(
    state: &OrchestralStageUiState,
    geom: &StageViewportGeometry,
    canvas_x: f32,
    canvas_y: f32,
) -> Option<String> {
    let mut best_id: Option<&str> = None;
    let mut best_dist_sq = NODE_HIT_RADIUS_PX * NODE_HIT_RADIUS_PX;
    for section in state.sections.iter().take(STAGE_MAX_SECTIONS) {
        let pos = geom.stage_meters_to_canvas(section.stage_x_meters, section.stage_y_meters);
        let dx = canvas_x - pos.x;
        let dy = canvas_y - pos.y;
        let dist_sq = dx * dx + dy * dy;
        if dist_sq <= best_dist_sq {
            best_dist_sq = dist_sq;
            best_id = Some(section.section_id.as_str());
        }
    }
    best_id.map(str::to_string)
}

fn push_header(
    geom: &StageViewportGeometry,
    state: &OrchestralStageUiState,
    colors: &OrchestralStageColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: geom.header_rect,
        radii: [8.0; 4],
        fill: OrchestralStageColors::draw2d(colors.header_bg),
        stroke: OrchestralStageColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            geom.header_rect.origin.x + 14.0,
            geom.header_rect.origin.y + 8.0,
            240.0,
            18.0,
        ),
        COPY_STAGE_TITLE,
        13.5,
        OrchestralStageColors::draw2d(colors.text_primary),
    ));

    let subtitle = format!(
        "{} · {}",
        COPY_STAGE_SUBTITLE,
        format_header_stats(
            state.sections.len().min(STAGE_MAX_SECTIONS),
            state.total_players()
        )
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            geom.header_rect.origin.x + 14.0,
            geom.header_rect.origin.y + 30.0,
            (geom.layout_btn_rect.origin.x - geom.header_rect.origin.x - 24.0).max(120.0),
            15.0,
        ),
        subtitle,
        10.0,
        OrchestralStageColors::draw2d(colors.text_secondary),
    ));

    push_header_pill(
        geom.layout_btn_rect,
        layout_mode_label(state.layout_mode),
        true,
        colors,
        cmds,
    );
    push_header_pill(
        geom.mic_btn_rect,
        if state.show_mic_array {
            COPY_MIC_ARRAY_ON
        } else {
            COPY_MIC_ARRAY_OFF
        },
        state.show_mic_array,
        colors,
        cmds,
    );
    push_header_pill(
        geom.rays_btn_rect,
        if state.show_reflection_rays {
            COPY_RAYS_ON
        } else {
            COPY_RAYS_OFF
        },
        state.show_reflection_rays,
        colors,
        cmds,
    );
}

fn push_header_pill(
    rect: Rect,
    label: &str,
    active: bool,
    colors: &OrchestralStageColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let fill = if active {
        colors.accent_soft
    } else {
        colors.card_bg
    };
    let stroke = if active {
        colors.accent_primary
    } else {
        colors.border_subtle
    };
    let text_color = if active {
        colors.text_primary
    } else {
        colors.text_secondary
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: OrchestralStageColors::draw2d(fill),
        stroke: OrchestralStageColors::draw2d(stroke),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 8.0,
            rect.origin.y + 6.0,
            (rect.size.x - 16.0).max(20.0),
            14.0,
        ),
        label,
        10.0,
        OrchestralStageColors::draw2d(text_color),
    ));
}

fn push_stage_backdrop(
    geom: &StageViewportGeometry,
    colors: &OrchestralStageColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: geom.stage_rect,
        radii: [8.0; 4],
        fill: OrchestralStageColors::draw2d(colors.panel_bg),
        stroke: OrchestralStageColors::draw2d(colors.border_strong),
        stroke_width: 1.2,
        opacity: 1.0,
    });

    let stage_tl = geom.stage_meters_to_canvas(STAGE_X_MIN_METERS, STAGE_Y_MAX_METERS);
    let stage_br = geom.stage_meters_to_canvas(STAGE_X_MAX_METERS, STAGE_Y_MIN_METERS);
    let floor_rect = Rect::new(
        stage_tl.x,
        stage_tl.y,
        (stage_br.x - stage_tl.x).max(20.0),
        (stage_br.y - stage_tl.y).max(20.0),
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: floor_rect,
        radii: [10.0; 4],
        fill: OrchestralStageColors::draw2d(colors.stage_bg),
        stroke: OrchestralStageColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let x_grid = [-8.0_f32, -4.0, 0.0, 4.0, 8.0];
    for gx in x_grid {
        let top = geom.stage_meters_to_canvas(gx, STAGE_Y_MAX_METERS);
        let bot = geom.stage_meters_to_canvas(gx, STAGE_Y_MIN_METERS);
        let is_center = gx.abs() < 0.01;
        cmds.push(Draw2dCommand::Line {
            start: top,
            end: bot,
            color: OrchestralStageColors::draw2d(if is_center {
                colors.grid_major
            } else {
                colors.grid_minor
            }),
            width: if is_center { 1.2 } else { 0.8 },
            opacity: if is_center { 0.72 } else { 0.45 },
        });
    }

    let y_grid = [0.0_f32, 3.5, 7.0, 10.5, 14.0];
    for gy in y_grid {
        let left = geom.stage_meters_to_canvas(STAGE_X_MIN_METERS, gy);
        let right = geom.stage_meters_to_canvas(STAGE_X_MAX_METERS, gy);
        let is_front = gy.abs() < 0.01;
        cmds.push(Draw2dCommand::Line {
            start: left,
            end: right,
            color: OrchestralStageColors::draw2d(if is_front {
                colors.grid_major
            } else {
                colors.grid_minor
            }),
            width: if is_front { 1.4 } else { 0.8 },
            opacity: if is_front { 0.8 } else { 0.45 },
        });
    }

    let podium = geom.podium_canvas_pos();
    let ring_radii_m = [4.0_f32, 8.0, 12.0];
    for rm in ring_radii_m {
        let edge = geom.stage_meters_to_canvas(rm, 0.0);
        let r_px = (edge.x - podium.x).abs().max(12.0);
        cmds.push(Draw2dCommand::Circle {
            center: podium,
            radius: r_px,
            fill: OrchestralStageColors::draw2d(colors.stage_bg.with_alpha(0)),
            stroke: OrchestralStageColors::draw2d(colors.grid_minor),
            stroke_width: 0.9,
            opacity: 0.35,
        });
    }

    cmds.push(Draw2dCommand::text(
        Rect::new(floor_rect.origin.x + 6.0, podium.y - 16.0, 48.0, 13.0),
        COPY_AXIS_LEFT,
        9.5,
        OrchestralStageColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            floor_rect.origin.x + floor_rect.size.x - 52.0,
            podium.y - 16.0,
            48.0,
            13.0,
        ),
        COPY_AXIS_RIGHT,
        9.5,
        OrchestralStageColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(podium.x - 26.0, floor_rect.origin.y + 4.0, 56.0, 13.0),
        COPY_AXIS_BACK,
        9.5,
        OrchestralStageColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(podium.x - 26.0, podium.y + 16.0, 56.0, 13.0),
        COPY_AXIS_FRONT,
        9.5,
        OrchestralStageColors::draw2d(colors.text_secondary),
    ));
}

fn push_reflection_rays(
    geom: &StageViewportGeometry,
    state: &OrchestralStageUiState,
    colors: &OrchestralStageColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let mic_center = geom.stage_meters_to_canvas(0.0, -1.7);
    let selected_id = state.selected_section_id.as_deref();
    for section in state.sections.iter().take(STAGE_MAX_SECTIONS) {
        let pos = geom.stage_meters_to_canvas(section.stage_x_meters, section.stage_y_meters);
        let is_selected = selected_id == Some(section.section_id.as_str());
        cmds.push(Draw2dCommand::Line {
            start: pos,
            end: mic_center,
            color: OrchestralStageColors::draw2d(if is_selected {
                colors.accent_primary
            } else {
                colors.reflection_ray
            }),
            width: if is_selected { 1.6 } else { 0.8 },
            opacity: if is_selected { 0.82 } else { 0.24 },
        });
        if is_selected {
            let wall_x = if section.stage_x_meters < 0.0 {
                STAGE_X_MIN_METERS
            } else {
                STAGE_X_MAX_METERS
            };
            let bounce_pt = geom.stage_meters_to_canvas(wall_x, section.stage_y_meters * 0.55);
            cmds.push(Draw2dCommand::Line {
                start: pos,
                end: bounce_pt,
                color: OrchestralStageColors::draw2d(colors.reflection_ray),
                width: 1.2,
                opacity: 0.65,
            });
            cmds.push(Draw2dCommand::Line {
                start: bounce_pt,
                end: mic_center,
                color: OrchestralStageColors::draw2d(colors.reflection_ray),
                width: 1.2,
                opacity: 0.65,
            });
        }
    }
}

fn push_mic_array(
    geom: &StageViewportGeometry,
    colors: &OrchestralStageColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let left =
        geom.stage_meters_to_canvas(MIC_ARRAY_SPECS[0].x_meters, MIC_ARRAY_SPECS[0].y_meters);
    let center =
        geom.stage_meters_to_canvas(MIC_ARRAY_SPECS[1].x_meters, MIC_ARRAY_SPECS[1].y_meters);
    let right =
        geom.stage_meters_to_canvas(MIC_ARRAY_SPECS[2].x_meters, MIC_ARRAY_SPECS[2].y_meters);

    cmds.push(Draw2dCommand::Line {
        start: left,
        end: center,
        color: OrchestralStageColors::draw2d(colors.mic_primary),
        width: 1.1,
        opacity: 0.72,
    });
    cmds.push(Draw2dCommand::Line {
        start: center,
        end: right,
        color: OrchestralStageColors::draw2d(colors.mic_primary),
        width: 1.1,
        opacity: 0.72,
    });
    cmds.push(Draw2dCommand::Line {
        start: left,
        end: right,
        color: OrchestralStageColors::draw2d(colors.mic_primary),
        width: 1.0,
        opacity: 0.55,
    });

    for mic in MIC_ARRAY_SPECS {
        let pos = geom.stage_meters_to_canvas(mic.x_meters, mic.y_meters);
        let accent = if mic.is_primary_tree {
            colors.mic_primary
        } else {
            colors.mic_secondary
        };
        cmds.push(Draw2dCommand::Circle {
            center: pos,
            radius: if mic.is_primary_tree { 6.5 } else { 5.5 },
            fill: OrchestralStageColors::draw2d(accent),
            stroke: OrchestralStageColors::draw2d(colors.text_on_accent),
            stroke_width: 1.1,
            opacity: 0.95,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(pos.x - 18.0, pos.y + 7.0, 36.0, 11.0),
            mic.label_zh,
            8.5,
            OrchestralStageColors::draw2d(colors.text_secondary),
        ));
    }
}

fn push_conductor_podium(
    geom: &StageViewportGeometry,
    colors: &OrchestralStageColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let podium = geom.podium_canvas_pos();
    let rect = Rect::new(podium.x - 24.0, podium.y - 10.0, 48.0, 20.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill: OrchestralStageColors::draw2d(colors.podium_accent),
        stroke: OrchestralStageColors::draw2d(colors.text_on_accent),
        stroke_width: 1.2,
        opacity: 0.95,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 6.0, rect.origin.y + 4.0, 36.0, 12.0),
        COPY_CONDUCTOR_PODIUM,
        9.0,
        OrchestralStageColors::draw2d(colors.text_on_accent),
    ));
}

fn push_section_nodes(
    geom: &StageViewportGeometry,
    state: &OrchestralStageUiState,
    colors: &OrchestralStageColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    for section in state.sections.iter().take(STAGE_MAX_SECTIONS) {
        push_single_section_node(geom, state, section, colors, cmds);
    }
}

fn push_single_section_node(
    geom: &StageViewportGeometry,
    state: &OrchestralStageUiState,
    section: &StageSectionNodeVm,
    colors: &OrchestralStageColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let pos = geom.stage_meters_to_canvas(section.stage_x_meters, section.stage_y_meters);
    let is_selected = state.selected_section_id.as_deref() == Some(section.section_id.as_str());
    let is_dragging = state.dragging_section_id.as_deref() == Some(section.section_id.as_str());
    let accent = colors.family_accent(section.family_index);
    let base_radius = 10.5 + (f32::from(section.players.min(16)) / 16.0) * 5.0;
    let level_clamped = if section.active_level.is_finite() {
        section.active_level.clamp(0.0, 1.0)
    } else {
        0.0
    };

    if level_clamped > 0.05 {
        cmds.push(Draw2dCommand::Circle {
            center: pos,
            radius: base_radius + 3.0 + level_clamped * 7.0,
            fill: OrchestralStageColors::draw2d(accent.with_alpha(36)),
            stroke: OrchestralStageColors::draw2d(accent),
            stroke_width: 1.0,
            opacity: 0.65,
        });
    }

    if is_selected || is_dragging {
        cmds.push(Draw2dCommand::Circle {
            center: pos,
            radius: base_radius + 4.5,
            fill: OrchestralStageColors::draw2d(colors.selection_fill.with_alpha(52)),
            stroke: OrchestralStageColors::draw2d(colors.focus_ring),
            stroke_width: 2.0,
            opacity: 1.0,
        });
    }

    let stroke_color = if section.warning_level >= 1 {
        colors.warning_accent(section.warning_level)
    } else if is_selected {
        colors.text_on_accent
    } else {
        colors.border_strong
    };

    cmds.push(Draw2dCommand::Circle {
        center: pos,
        radius: base_radius,
        fill: OrchestralStageColors::draw2d(accent),
        stroke: OrchestralStageColors::draw2d(stroke_color),
        stroke_width: if section.warning_level >= 1 || is_selected {
            2.0
        } else {
            1.1
        },
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(pos.x - 10.0, pos.y - 5.5, 20.0, 12.0),
        format!("{}", section.players),
        9.0,
        OrchestralStageColors::draw2d(colors.text_on_accent),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(pos.x - 36.0, pos.y + base_radius + 2.0, 72.0, 12.0),
        section.label_zh.as_str(),
        9.0,
        OrchestralStageColors::draw2d(colors.text_primary),
    ));
}

fn push_footer(
    geom: &StageViewportGeometry,
    state: &OrchestralStageUiState,
    colors: &OrchestralStageColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: geom.footer_rect,
        radii: [8.0; 4],
        fill: OrchestralStageColors::draw2d(colors.card_bg),
        stroke: OrchestralStageColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    if let Some(selected) = state.selected_section() {
        let primary = format_section_footer_primary(
            &selected.label_zh,
            selected.family_index,
            selected.players,
            selected.stage_x_meters,
            selected.stage_y_meters,
        );
        let secondary = format_section_footer_secondary(
            selected.early_reflection_ms,
            selected.active_level,
            selected.warning_level,
            state.layout_mode,
        );
        cmds.push(Draw2dCommand::text(
            Rect::new(
                geom.footer_rect.origin.x + 14.0,
                geom.footer_rect.origin.y + 10.0,
                (geom.footer_rect.size.x - 28.0).max(120.0),
                16.0,
            ),
            primary,
            11.0,
            OrchestralStageColors::draw2d(colors.text_primary),
        ));
        cmds.push(Draw2dCommand::text(
            Rect::new(
                geom.footer_rect.origin.x + 14.0,
                geom.footer_rect.origin.y + 32.0,
                (geom.footer_rect.size.x - 28.0).max(120.0),
                15.0,
            ),
            secondary,
            10.0,
            OrchestralStageColors::draw2d(colors.text_secondary),
        ));
    } else {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                geom.footer_rect.origin.x + 14.0,
                geom.footer_rect.origin.y + 20.0,
                (geom.footer_rect.size.x - 28.0).max(120.0),
                16.0,
            ),
            COPY_EMPTY_SELECTION_HINT,
            10.5,
            OrchestralStageColors::draw2d(colors.text_secondary),
        ));
    }
}
