use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::studio_theme::ssot::DawThemeId;
use crate::views::vocal_choir_stage_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_VIEW_TITLE, format_header_voice_badge,
};
use crate::views::vocal_choir_stage_ui::formant_canvas::{
    push_formant_canvas_commands, push_protection_panel_commands,
};
use crate::views::vocal_choir_stage_ui::stage_canvas::push_stage_canvas_commands;
use crate::views::vocal_choir_stage_ui::state::{
    MAX_CHOIR_VOICES, VOCAL_CHOIR_STAGE_MAX_PRIMITIVES, VocalChoirStageAction,
    VocalChoirStageLayout, VocalChoirStageRenderStats, VocalChoirStageUiState,
};
use crate::views::vocal_choir_stage_ui::theme_bridge::VocalChoirStageColors;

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

pub const KEY_VOCAL_CHOIR_STAGE_ROOT: u64 = canvas_key("daw_vocal_choir_stage_root");
pub const KEY_VOCAL_CHOIR_STAGE_CANVAS: u64 = canvas_key("daw_vocal_choir_stage_canvas");

#[must_use]
pub fn build_vocal_choir_stage_commands_with_stats(
    state: &VocalChoirStageUiState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> (Vec<Draw2dCommand>, VocalChoirStageRenderStats) {
    let layout = VocalChoirStageLayout::compute(viewport_size);
    let colors = VocalChoirStageColors::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(512);

    let chrome_start = cmds.len();
    push_header_and_root(&mut cmds, state, &layout, &colors);
    let chrome_primitives = cmds.len().saturating_sub(chrome_start);

    let stage_primitives = push_stage_canvas_commands(state, &layout, &colors, &mut cmds);
    let formant_primitives = push_formant_canvas_commands(state, &layout, &colors, &mut cmds);
    let protection_primitives = push_protection_panel_commands(state, &layout, &colors, &mut cmds);

    cmds.truncate(VOCAL_CHOIR_STAGE_MAX_PRIMITIVES);
    let total_primitives = cmds.len();

    (
        cmds,
        VocalChoirStageRenderStats {
            chrome_primitives,
            stage_primitives,
            formant_primitives,
            protection_primitives,
            total_primitives,
        },
    )
}

#[must_use]
pub fn build_vocal_choir_stage_commands(
    state: &VocalChoirStageUiState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    build_vocal_choir_stage_commands_with_stats(state, viewport_size, theme_id).0
}

pub fn build_vocal_choir_stage_view(
    state: &VocalChoirStageUiState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> usize {
    let layout = VocalChoirStageLayout::compute(viewport_size);
    let colors = VocalChoirStageColors::for_theme(state.theme_id);
    let (cmds, stats) =
        build_vocal_choir_stage_commands_with_stats(state, viewport_size, state.theme_id);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_rect.size.x))
        .height(Dim::px(layout.root_rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_VOCAL_CHOIR_STAGE_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_VOCAL_CHOIR_STAGE_CANVAS,
            Some(Vec2::new(layout.root_rect.size.x, layout.root_rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_VOCAL_CHOIR_STAGE_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_VOCAL_CHOIR_STAGE_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats.total_primitives
}

#[must_use]
pub fn handle_pointer_event(
    state: &VocalChoirStageUiState,
    viewport_size: Vec2,
    pointer_pos: Vec2,
) -> Option<VocalChoirStageAction> {
    let layout = VocalChoirStageLayout::compute(viewport_size);

    if rect_contains(layout.protection_toggle_rect, pointer_pos.x, pointer_pos.y) {
        return Some(VocalChoirStageAction::ToggleBreathProtection);
    }

    for voice in state.voices.iter().take(MAX_CHOIR_VOICES) {
        if !voice.enabled {
            continue;
        }
        let pos = layout.stage_point_for_voice(voice.pan_norm, voice.depth_norm);
        if dist_sq(pos, pointer_pos) <= 20.0 * 20.0 {
            return Some(VocalChoirStageAction::SelectVoice(voice.slot));
        }
    }

    let lead = layout.lead_center_pos();
    if dist_sq(lead, pointer_pos) <= 18.0 * 18.0 {
        return Some(VocalChoirStageAction::SelectLeadCenter);
    }

    let disc_dist_sq = dist_sq(layout.stage_disc_center, pointer_pos);
    if disc_dist_sq <= layout.stage_disc_radius * layout.stage_disc_radius
        && let Some(slot) = state.selected_voice_slot
    {
        let (pan_norm, depth_norm) = layout.stage_point_to_pan_depth(pointer_pos);
        return Some(VocalChoirStageAction::MoveVoiceStage {
            slot,
            pan_norm,
            depth_norm,
        });
    }

    None
}

fn push_header_and_root(
    cmds: &mut Vec<Draw2dCommand>,
    state: &VocalChoirStageUiState,
    layout: &VocalChoirStageLayout,
    colors: &VocalChoirStageColors,
) {
    cmds.push(Draw2dCommand::Rect {
        rect: layout.root_rect,
        fill: VocalChoirStageColors::draw2d(colors.canvas_bg),
        stroke: VocalChoirStageColors::draw2d(colors.canvas_bg),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let header = layout.header_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: header,
        radii: [8.0; 4],
        fill: VocalChoirStageColors::draw2d(colors.header_bg),
        stroke: VocalChoirStageColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(header.origin.x + 14.0, header.origin.y + 12.0, 240.0, 20.0),
        COPY_VIEW_TITLE,
        14.0,
        VocalChoirStageColors::draw2d(colors.text_primary),
    ));

    let voice_badge = format_header_voice_badge(state.enabled_voice_count(), MAX_CHOIR_VOICES);
    let voice_rect = Rect::new(
        header.origin.x + header.size.x - 134.0,
        header.origin.y + 11.0,
        120.0,
        22.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: voice_rect,
        radii: [11.0; 4],
        fill: VocalChoirStageColors::draw2d(colors.selection_fill),
        stroke: VocalChoirStageColors::draw2d(colors.accent_primary),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            voice_rect.origin.x + 12.0,
            voice_rect.origin.y + 4.0,
            voice_rect.size.x - 24.0,
            14.0,
        ),
        voice_badge,
        10.5,
        VocalChoirStageColors::draw2d(colors.text_primary),
    ));

    let mode_text = format!("{} · {}", state.preset_name_zh, state.drive_mode_label_zh);
    let mode_rect = Rect::new(
        voice_rect.origin.x - 238.0,
        header.origin.y + 11.0,
        228.0,
        22.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: mode_rect,
        radii: [11.0; 4],
        fill: VocalChoirStageColors::draw2d(colors.card_bg),
        stroke: VocalChoirStageColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            mode_rect.origin.x + 10.0,
            mode_rect.origin.y + 4.0,
            mode_rect.size.x - 20.0,
            14.0,
        ),
        mode_text,
        10.5,
        VocalChoirStageColors::draw2d(colors.text_secondary),
    ));
}

#[must_use]
fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}

#[must_use]
fn dist_sq(a: Vec2, b: Vec2) -> f32 {
    let dx = a.x - b.x;
    let dy = a.y - b.y;
    dx * dx + dy * dy
}
