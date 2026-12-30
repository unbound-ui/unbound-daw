use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::adaptive_music_graph_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_VIEW_TITLE, format_crossfade_badge, format_header_summary,
};
use crate::views::adaptive_music_graph_ui::graph_canvas::push_graph_canvas_commands;
use crate::views::adaptive_music_graph_ui::state::{
    ADAPTIVE_GRAPH_UI_MAX_PRIMITIVES, AdaptiveMusicGraphAction, AdaptiveMusicGraphLayout,
    AdaptiveMusicGraphRenderStats, AdaptiveMusicGraphUiState, MAX_VISIBLE_VERTICAL_LAYERS,
};
use crate::views::adaptive_music_graph_ui::theme_bridge::AdaptiveGraphColors;
use crate::views::adaptive_music_graph_ui::transition_preview::push_transition_preview_commands;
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

pub const KEY_ADAPTIVE_GRAPH_ROOT: u64 = canvas_key("daw_adaptive_music_graph_root");
pub const KEY_ADAPTIVE_GRAPH_CANVAS: u64 = canvas_key("daw_adaptive_music_graph_canvas");

#[must_use]
pub fn build_adaptive_music_graph_commands_with_stats(
    state: &AdaptiveMusicGraphUiState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> (Vec<Draw2dCommand>, AdaptiveMusicGraphRenderStats) {
    let layout = AdaptiveMusicGraphLayout::compute(viewport_size);
    let colors = AdaptiveGraphColors::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(512);

    let chrome_start = cmds.len();
    push_header_and_root(&mut cmds, state, &layout, &colors);
    let chrome_primitives = cmds.len() - chrome_start;

    let graph_primitives = push_graph_canvas_commands(state, &layout, &colors, &mut cmds);
    let preview_primitives = push_transition_preview_commands(state, &layout, &colors, &mut cmds);

    cmds.truncate(ADAPTIVE_GRAPH_UI_MAX_PRIMITIVES);
    let total_primitives = cmds.len();

    (
        cmds,
        AdaptiveMusicGraphRenderStats {
            chrome_primitives,
            graph_primitives,
            preview_primitives,
            total_primitives,
        },
    )
}

#[must_use]
pub fn build_adaptive_music_graph_commands(
    state: &AdaptiveMusicGraphUiState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    build_adaptive_music_graph_commands_with_stats(state, viewport_size, theme_id).0
}

pub fn build_adaptive_music_graph_view(
    state: &AdaptiveMusicGraphUiState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> usize {
    let layout = AdaptiveMusicGraphLayout::compute(viewport_size);
    let colors = AdaptiveGraphColors::for_theme(state.theme_id);
    let (cmds, stats) =
        build_adaptive_music_graph_commands_with_stats(state, viewport_size, state.theme_id);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_rect.size.x))
        .height(Dim::px(layout.root_rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_ADAPTIVE_GRAPH_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_ADAPTIVE_GRAPH_CANVAS,
            Some(Vec2::new(layout.root_rect.size.x, layout.root_rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_ADAPTIVE_GRAPH_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_ADAPTIVE_GRAPH_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats.total_primitives
}

#[must_use]
pub fn handle_pointer_event(
    state: &AdaptiveMusicGraphUiState,
    viewport_size: Vec2,
    pointer_pos: Vec2,
) -> Option<AdaptiveMusicGraphAction> {
    let layout = AdaptiveMusicGraphLayout::compute(viewport_size);

    for (idx, layer) in state
        .layers
        .iter()
        .take(MAX_VISIBLE_VERTICAL_LAYERS)
        .enumerate()
    {
        let row_rect = layout.layer_row_rect(idx);
        if rect_contains(
            layout.layer_mute_rect(row_rect),
            pointer_pos.x,
            pointer_pos.y,
        ) {
            return Some(AdaptiveMusicGraphAction::ToggleVerticalLayerMute(
                layer.layer_id,
            ));
        }
        if rect_contains(
            layout.layer_solo_rect(row_rect),
            pointer_pos.x,
            pointer_pos.y,
        ) {
            return Some(AdaptiveMusicGraphAction::ToggleVerticalLayerSolo(
                layer.layer_id,
            ));
        }
    }

    for node in &state.nodes {
        if rect_contains(
            layout.node_rect(node.pos_norm),
            pointer_pos.x,
            pointer_pos.y,
        ) {
            return Some(AdaptiveMusicGraphAction::SelectSegment(node.segment_id));
        }
    }

    let track = layout.timeline_track_rect();
    if rect_contains(track, pointer_pos.x, pointer_pos.y) {
        let norm = ((pointer_pos.x - track.origin.x) / track.size.x.max(1.0)).clamp(0.05, 0.95);
        let dist_entry = (norm - state.preview_entry_cue_norm).abs();
        let dist_exit = (norm - state.preview_exit_cue_norm).abs();
        return Some(AdaptiveMusicGraphAction::DragCueMarker {
            is_exit_cue: dist_exit <= dist_entry,
            norm_pos: norm,
        });
    }

    None
}

fn push_header_and_root(
    cmds: &mut Vec<Draw2dCommand>,
    state: &AdaptiveMusicGraphUiState,
    layout: &AdaptiveMusicGraphLayout,
    colors: &AdaptiveGraphColors,
) {
    cmds.push(Draw2dCommand::Rect {
        rect: layout.root_rect,
        fill: AdaptiveGraphColors::draw2d(colors.canvas_bg),
        stroke: AdaptiveGraphColors::draw2d(colors.canvas_bg),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let header = layout.header_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: header,
        radii: [8.0; 4],
        fill: AdaptiveGraphColors::draw2d(colors.header_bg),
        stroke: AdaptiveGraphColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(header.origin.x + 14.0, header.origin.y + 12.0, 260.0, 20.0),
        COPY_VIEW_TITLE,
        14.0,
        AdaptiveGraphColors::draw2d(colors.text_primary),
    ));

    let warnings = state.warning_count();
    let summary = format_header_summary(state.nodes.len(), state.edges.len(), warnings);
    let summary_rect = Rect::new(
        header.origin.x + header.size.x - 214.0,
        header.origin.y + 11.0,
        200.0,
        22.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: summary_rect,
        radii: [11.0; 4],
        fill: AdaptiveGraphColors::draw2d(if warnings > 0 {
            colors.status_error_soft
        } else {
            colors.panel_bg
        }),
        stroke: AdaptiveGraphColors::draw2d(if warnings > 0 {
            colors.status_error
        } else {
            colors.border_subtle
        }),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            summary_rect.origin.x + 10.0,
            summary_rect.origin.y + 4.0,
            summary_rect.size.x - 20.0,
            14.0,
        ),
        summary,
        10.5,
        AdaptiveGraphColors::draw2d(if warnings > 0 {
            colors.status_error
        } else {
            colors.text_secondary
        }),
    ));

    if let Some(xfade_norm) = state.preview_crossfade_norm {
        let badge_rect = Rect::new(
            summary_rect.origin.x - 108.0,
            header.origin.y + 11.0,
            98.0,
            22.0,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: badge_rect,
            radii: [11.0; 4],
            fill: AdaptiveGraphColors::draw2d(colors.selection_fill),
            stroke: AdaptiveGraphColors::draw2d(colors.accent_primary),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                badge_rect.origin.x + 10.0,
                badge_rect.origin.y + 4.0,
                badge_rect.size.x - 20.0,
                14.0,
            ),
            format_crossfade_badge(xfade_norm),
            10.5,
            AdaptiveGraphColors::draw2d(colors.accent_primary),
        ));
    }
}

#[must_use]
fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}
