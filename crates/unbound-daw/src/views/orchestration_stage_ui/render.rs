use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::orchestration_stage_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_AXIS_BACK, COPY_AXIS_LEFT, COPY_AXIS_RIGHT,
    COPY_CONDUCTOR_PODIUM, COPY_EMPTY_HINT, COPY_FAMILY_BRASS, COPY_FAMILY_PERCUSSION,
    COPY_FAMILY_STRINGS, COPY_FAMILY_WOODWINDS, COPY_STAGE_SUBTITLE, COPY_TOGGLE_MIC_OFF,
    COPY_TOGGLE_MIC_ON, COPY_TOGGLE_RAYS_OFF, COPY_TOGGLE_RAYS_ON, COPY_VIEW_TITLE,
    format_depth_label, format_header_badge, format_players_badge, format_selected_section_status,
};
use crate::views::orchestration_stage_ui::geometry::stage_to_canvas;
use crate::views::orchestration_stage_ui::state::{
    HallMicKind, MAX_ORCHESTRAL_STAGE_SECTIONS, ORCHESTRATION_STAGE_MAX_PRIMITIVES,
    OrchestrationStageLayout, OrchestrationStageRenderStats, OrchestrationStageUiState,
    SectionFamilyKind, StageSectionNodeVm,
};
use crate::views::orchestration_stage_ui::theme_bridge::OrchestrationStageColors;
use crate::views::studio_theme::ssot::DawThemeId;

const fn canvas_key(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

pub const KEY_ORCHESTRATION_STAGE_ROOT: u64 = canvas_key("daw_orchestration_stage_root");
pub const KEY_ORCHESTRATION_STAGE_CANVAS: u64 = canvas_key("daw_orchestration_stage_canvas");

#[must_use]
pub fn build_orchestration_stage_commands_with_stats(
    state: &OrchestrationStageUiState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> (Vec<Draw2dCommand>, OrchestrationStageRenderStats) {
    let layout = OrchestrationStageLayout::compute(viewport_size);
    let colors = OrchestrationStageColors::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(320);

    let chrome_start = cmds.len();
    push_chrome(&mut cmds, state, &layout, &colors);
    let chrome_primitives = cmds.len().saturating_sub(chrome_start);

    let stage_start = cmds.len();
    push_stage_floor(&mut cmds, &layout, &colors);
    let stage_floor_primitives = cmds.len().saturating_sub(stage_start);

    let ray_start = cmds.len();
    if state.show_reflection_rays {
        push_reflection_rays(&mut cmds, state, &layout, &colors);
    }
    let reflection_primitives = cmds.len().saturating_sub(ray_start);

    let mic_start = cmds.len();
    if state.show_mic_array {
        push_mic_array(&mut cmds, state, &layout, &colors);
    }
    let mic_primitives = cmds.len().saturating_sub(mic_start);

    let sections_start = cmds.len();
    push_section_nodes(&mut cmds, state, &layout, &colors);
    let section_primitives = cmds.len().saturating_sub(sections_start);

    let legend_start = cmds.len();
    push_footer_legend(&mut cmds, state, &layout, &colors);
    let legend_primitives = cmds.len().saturating_sub(legend_start);

    cmds.truncate(ORCHESTRATION_STAGE_MAX_PRIMITIVES);
    let total_primitives = cmds.len();

    (
        cmds,
        OrchestrationStageRenderStats {
            chrome_primitives,
            stage_primitives: stage_floor_primitives.saturating_add(section_primitives),
            mic_primitives,
            reflection_primitives,
            legend_primitives,
            total_primitives,
        },
    )
}

#[must_use]
pub fn build_orchestration_stage_commands(
    state: &OrchestrationStageUiState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    build_orchestration_stage_commands_with_stats(state, viewport_size, theme_id).0
}

pub fn build_orchestration_stage_view(
    state: &OrchestrationStageUiState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
    theme_id: DawThemeId,
) {
    let cmds = build_orchestration_stage_commands(state, viewport_size, theme_id);
    let root_desc = RawNodeDesc::new(Role::Region)
        .with_label(COPY_ACC_ROOT)
        .with_size(
            Dim::Px(viewport_size.x.max(360.0)),
            Dim::Px(viewport_size.y.max(280.0)),
        );
    view.raw_node(KEY_ORCHESTRATION_STAGE_ROOT, root_desc, |v| {
        let canvas_desc = RawNodeDesc::new(Role::Image)
            .with_label(COPY_ACC_CANVAS)
            .with_size(Dim::Percent(1.0), Dim::Percent(1.0));
        v.canvas(KEY_ORCHESTRATION_STAGE_CANVAS, canvas_desc, cmds);
    });
}

fn push_chrome(
    cmds: &mut Vec<Draw2dCommand>,
    state: &OrchestrationStageUiState,
    layout: &OrchestrationStageLayout,
    colors: &OrchestrationStageColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.root_rect,
        radii: [0.0; 4],
        fill: OrchestrationStageColors::draw2d(colors.canvas_bg),
        stroke: OrchestrationStageColors::draw2d(colors.canvas_bg),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    let hdr = layout.header_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: hdr,
        radii: [8.0; 4],
        fill: OrchestrationStageColors::draw2d(colors.panel_bg),
        stroke: OrchestrationStageColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(hdr.origin.x + 14.0, hdr.origin.y + 8.0, 220.0, 16.0),
        COPY_VIEW_TITLE,
        14.0,
        OrchestrationStageColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(hdr.origin.x + 14.0, hdr.origin.y + 24.0, 320.0, 13.0),
        COPY_STAGE_SUBTITLE,
        10.0,
        OrchestrationStageColors::draw2d(colors.text_secondary),
    ));
    let badge = format_header_badge(state.sections.len(), state.layout_mode.label_zh());
    cmds.push(Draw2dCommand::text(
        Rect::new(
            hdr.origin.x + hdr.size.x - 180.0,
            hdr.origin.y + 8.0,
            166.0,
            14.0,
        ),
        badge,
        11.0,
        OrchestrationStageColors::draw2d(colors.accent_primary),
    ));
    let toggle_label = format!(
        "{} · {}",
        if state.show_mic_array {
            COPY_TOGGLE_MIC_ON
        } else {
            COPY_TOGGLE_MIC_OFF
        },
        if state.show_reflection_rays {
            COPY_TOGGLE_RAYS_ON
        } else {
            COPY_TOGGLE_RAYS_OFF
        }
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            hdr.origin.x + hdr.size.x - 240.0,
            hdr.origin.y + 24.0,
            226.0,
            13.0,
        ),
        toggle_label,
        9.5,
        OrchestrationStageColors::draw2d(colors.text_secondary),
    ));
}

fn push_stage_floor(
    cmds: &mut Vec<Draw2dCommand>,
    layout: &OrchestrationStageLayout,
    colors: &OrchestrationStageColors,
) {
    let panel = layout.stage_panel_rect;
    let plot = layout.stage_plot_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: panel,
        radii: [8.0; 4],
        fill: OrchestrationStageColors::draw2d(colors.panel_bg),
        stroke: OrchestrationStageColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [12.0, 12.0, 6.0, 6.0],
        fill: OrchestrationStageColors::draw2d(colors.stage_bg),
        stroke: OrchestrationStageColors::draw2d(colors.border_strong),
        stroke_width: 1.2,
        opacity: 1.0,
    });
    let center_x = plot.origin.x + plot.size.x * 0.5;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(center_x, plot.origin.y),
        end: Vec2::new(center_x, plot.origin.y + plot.size.y),
        color: OrchestrationStageColors::draw2d(colors.grid_major),
        width: 1.0,
        opacity: 0.65,
    });
    let depth_marks: [f32; 3] = [3.5, 7.0, 10.5];
    for meters in depth_marks {
        let p_left = stage_to_canvas(plot, -10.0, meters);
        let p_right = stage_to_canvas(plot, 10.0, meters);
        cmds.push(Draw2dCommand::Line {
            start: p_left,
            end: p_right,
            color: OrchestrationStageColors::draw2d(colors.grid_minor),
            width: 0.8,
            opacity: 0.55,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(plot.origin.x + 4.0, p_left.y - 12.0, 36.0, 11.0),
            format_depth_label(meters),
            9.0,
            OrchestrationStageColors::draw2d(colors.text_secondary),
        ));
    }
    cmds.push(Draw2dCommand::text(
        Rect::new(
            plot.origin.x + 6.0,
            plot.origin.y + plot.size.y - 15.0,
            56.0,
            12.0,
        ),
        COPY_AXIS_LEFT,
        9.0,
        OrchestrationStageColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            plot.origin.x + plot.size.x - 62.0,
            plot.origin.y + plot.size.y - 15.0,
            56.0,
            12.0,
        ),
        COPY_AXIS_RIGHT,
        9.0,
        OrchestrationStageColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(center_x - 28.0, plot.origin.y + 4.0, 56.0, 12.0),
        COPY_AXIS_BACK,
        9.0,
        OrchestrationStageColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.podium_rect,
        radii: [4.0; 4],
        fill: OrchestrationStageColors::draw2d(colors.accent_soft),
        stroke: OrchestrationStageColors::draw2d(colors.podium_fill),
        stroke_width: 1.2,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.podium_rect.origin.x + 8.0,
            layout.podium_rect.origin.y + 3.0,
            40.0,
            12.0,
        ),
        COPY_CONDUCTOR_PODIUM,
        9.5,
        OrchestrationStageColors::draw2d(colors.text_primary),
    ));
}

fn push_reflection_rays(
    cmds: &mut Vec<Draw2dCommand>,
    state: &OrchestrationStageUiState,
    layout: &OrchestrationStageLayout,
    colors: &OrchestrationStageColors,
) {
    let plot = layout.stage_plot_rect;
    let target = state.selected_section().or_else(|| state.sections.first());
    let Some(section) = target else {
        return;
    };
    let origin = stage_to_canvas(plot, section.stage_x_meters, section.stage_y_meters);
    let tree_center = stage_to_canvas(plot, 0.0, 0.4);
    let left_wall = Vec2::new(plot.origin.x, (origin.y + tree_center.y) * 0.5);
    let right_wall = Vec2::new(
        plot.origin.x + plot.size.x,
        (origin.y + tree_center.y) * 0.5,
    );
    let back_wall = Vec2::new(origin.x, plot.origin.y);
    let rays = [tree_center, left_wall, right_wall, back_wall];
    for end in rays {
        cmds.push(Draw2dCommand::Line {
            start: origin,
            end,
            color: OrchestrationStageColors::draw2d(colors.ray_color),
            width: 1.0,
            opacity: 0.45,
        });
    }
    cmds.push(Draw2dCommand::Line {
        start: left_wall,
        end: tree_center,
        color: OrchestrationStageColors::draw2d(colors.ray_color),
        width: 0.8,
        opacity: 0.30,
    });
    cmds.push(Draw2dCommand::Line {
        start: right_wall,
        end: tree_center,
        color: OrchestrationStageColors::draw2d(colors.ray_color),
        width: 0.8,
        opacity: 0.30,
    });
}

fn push_mic_array(
    cmds: &mut Vec<Draw2dCommand>,
    state: &OrchestrationStageUiState,
    layout: &OrchestrationStageLayout,
    colors: &OrchestrationStageColors,
) {
    let plot = layout.stage_plot_rect;
    for mic in state.mic_nodes.iter().take(12) {
        let pos = stage_to_canvas(plot, mic.x_meters, mic.y_meters);
        let radius = match mic.kind {
            HallMicKind::DeccaTree => 5.5,
            HallMicKind::Outrigger => 5.0,
            HallMicKind::Close => 4.5,
            HallMicKind::Ambient => 4.5,
        };
        let fill = match mic.kind {
            HallMicKind::DeccaTree => colors.mic_marker,
            HallMicKind::Outrigger => colors.accent_primary,
            HallMicKind::Close => colors.status_success,
            HallMicKind::Ambient => colors.text_secondary,
        };
        cmds.push(Draw2dCommand::Circle {
            center: pos,
            radius,
            fill: OrchestrationStageColors::draw2d(fill.with_alpha(210)),
            stroke: OrchestrationStageColors::draw2d(colors.border_strong),
            stroke_width: 1.0,
            opacity: 0.95,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(pos.x - 18.0, pos.y - 16.0, 36.0, 11.0),
            mic.label_zh.as_str(),
            8.5,
            OrchestrationStageColors::draw2d(colors.text_secondary),
        ));
    }
}

fn push_section_nodes(
    cmds: &mut Vec<Draw2dCommand>,
    state: &OrchestrationStageUiState,
    layout: &OrchestrationStageLayout,
    colors: &OrchestrationStageColors,
) {
    let plot = layout.stage_plot_rect;
    if state.sections.is_empty() {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                plot.origin.x + 24.0,
                plot.origin.y + plot.size.y * 0.45,
                plot.size.x - 48.0,
                20.0,
            ),
            COPY_EMPTY_HINT,
            11.0,
            OrchestrationStageColors::draw2d(colors.text_secondary),
        ));
        return;
    }
    let selected_id = state.selected_section_id.as_deref();
    for section in state.sections.iter().take(MAX_ORCHESTRAL_STAGE_SECTIONS) {
        push_single_section(cmds, section, selected_id, plot, colors);
    }
}

fn push_single_section(
    cmds: &mut Vec<Draw2dCommand>,
    section: &StageSectionNodeVm,
    selected_id: Option<&str>,
    plot: Rect,
    colors: &OrchestrationStageColors,
) {
    let center = stage_to_canvas(plot, section.stage_x_meters, section.stage_y_meters);
    let is_selected = selected_id == Some(section.section_id.as_str());
    let base_radius = 12.0 + (f32::from(section.players).min(16.0) * 0.45);
    let family_color = section.family.color(colors);
    let fill_color = if section.muted {
        colors.text_disabled
    } else if is_selected {
        colors.soft_tint(family_color, colors.accent_primary, 0.35)
    } else {
        family_color
    };
    let stroke_color = if section.warning_level >= 2 {
        colors.status_error
    } else if section.warning_level == 1 {
        colors.status_warning
    } else if is_selected {
        colors.focus_ring
    } else {
        colors.border_strong
    };
    if is_selected || section.solo || section.warning_level > 0 {
        cmds.push(Draw2dCommand::Circle {
            center,
            radius: base_radius + 4.5,
            fill: OrchestrationStageColors::draw2d(stroke_color.with_alpha(48)),
            stroke: OrchestrationStageColors::draw2d(stroke_color),
            stroke_width: 1.5,
            opacity: 0.9,
        });
    }
    cmds.push(Draw2dCommand::Circle {
        center,
        radius: base_radius,
        fill: OrchestrationStageColors::draw2d(fill_color),
        stroke: OrchestrationStageColors::draw2d(stroke_color),
        stroke_width: if is_selected { 2.0 } else { 1.1 },
        opacity: if section.muted { 0.55 } else { 0.96 },
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(center.x - 10.0, center.y - 6.0, 20.0, 12.0),
        format_players_badge(section.players),
        9.5,
        OrchestrationStageColors::draw2d(colors.text_on_accent),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(center.x - 36.0, center.y + base_radius + 2.0, 72.0, 12.0),
        section.label_zh.as_str(),
        9.5,
        OrchestrationStageColors::draw2d(colors.text_primary),
    ));
}

fn push_footer_legend(
    cmds: &mut Vec<Draw2dCommand>,
    state: &OrchestrationStageUiState,
    layout: &OrchestrationStageLayout,
    colors: &OrchestrationStageColors,
) {
    let ftr = layout.footer_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: ftr,
        radii: [6.0; 4],
        fill: OrchestrationStageColors::draw2d(colors.panel_bg),
        stroke: OrchestrationStageColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let legend_items = [
        (SectionFamilyKind::Strings, COPY_FAMILY_STRINGS),
        (SectionFamilyKind::Woodwinds, COPY_FAMILY_WOODWINDS),
        (SectionFamilyKind::Brass, COPY_FAMILY_BRASS),
        (SectionFamilyKind::Percussion, COPY_FAMILY_PERCUSSION),
    ];
    let mut x = ftr.origin.x + 12.0;
    for (family, label) in legend_items {
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(x + 5.0, ftr.origin.y + ftr.size.y * 0.5),
            radius: 4.5,
            fill: OrchestrationStageColors::draw2d(family.color(colors)),
            stroke: OrchestrationStageColors::draw2d(colors.border_subtle),
            stroke_width: 0.6,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(x + 14.0, ftr.origin.y + 10.0, 58.0, 14.0),
            label,
            10.0,
            OrchestrationStageColors::draw2d(colors.text_secondary),
        ));
        x += 78.0;
    }
    if let Some(selected) = state.selected_section() {
        let status = format_selected_section_status(
            &selected.label_zh,
            selected.players,
            selected.stage_x_meters,
            selected.stage_y_meters,
            selected.early_reflection_ms,
        );
        let status_x = (x + 16.0).min(ftr.origin.x + ftr.size.x - 160.0);
        cmds.push(Draw2dCommand::text(
            Rect::new(
                status_x,
                ftr.origin.y + 10.0,
                (ftr.origin.x + ftr.size.x - status_x - 10.0).max(120.0),
                14.0,
            ),
            status,
            10.0,
            OrchestrationStageColors::draw2d(colors.text_primary),
        ));
    }
}
