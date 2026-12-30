use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::drum_trigger_mixer_ui::copy::{COPY_ACC_CANVAS, COPY_ACC_ROOT};
use crate::views::drum_trigger_mixer_ui::master_phase_bar::push_master_phase_bar_commands;
use crate::views::drum_trigger_mixer_ui::slot_mixer_strips::push_slot_mixer_strips_commands;
use crate::views::drum_trigger_mixer_ui::state::{
    DRUM_TRIGGER_MIXER_MAX_PRIMITIVES, Draw2dContext, Draw2dRect, DrumTriggerMixerLayoutMetrics,
    DrumTriggerMixerRenderStats, DrumTriggerMixerState,
};
use crate::views::drum_trigger_mixer_ui::theme_bridge::DrumTriggerMixerColors;
use crate::views::drum_trigger_mixer_ui::velocity_rr_matrix::push_velocity_rr_matrix_commands;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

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

pub const KEY_DRUM_TRIGGER_MIXER_ROOT: u64 = canvas_key("daw_drum_trigger_mixer_root");
pub const KEY_DRUM_TRIGGER_MIXER_CANVAS: u64 = canvas_key("daw_drum_trigger_mixer_canvas");

pub struct DrumTriggerMixerView;

impl DrumTriggerMixerView {
    pub fn render_with_stats(
        ctx: &mut Draw2dContext,
        rect: Draw2dRect,
        theme: &StudioThemeTokens,
        state: &DrumTriggerMixerState,
    ) -> DrumTriggerMixerRenderStats {
        let start_len = ctx.len();
        let layout = DrumTriggerMixerLayoutMetrics::compute(rect);
        let colors = DrumTriggerMixerColors::from_tokens(theme);

        ctx.push(Draw2dCommand::RoundedRect {
            rect: layout.root_rect,
            radii: [10.0; 4],
            fill: DrumTriggerMixerColors::draw2d(colors.canvas_bg),
            stroke: DrumTriggerMixerColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        let master_bar_primitives =
            push_master_phase_bar_commands(state, layout.master_bar_rect, &colors, ctx);
        let slot_strips_primitives =
            push_slot_mixer_strips_commands(state, layout.strips_panel_rect, &colors, ctx);
        let velocity_rr_matrix_primitives =
            push_velocity_rr_matrix_commands(state, layout.matrix_panel_rect, &colors, ctx);

        let total_primitives = ctx.len().saturating_sub(start_len);
        debug_assert!(total_primitives <= DRUM_TRIGGER_MIXER_MAX_PRIMITIVES);

        DrumTriggerMixerRenderStats {
            master_bar_primitives,
            slot_strips_primitives,
            velocity_rr_matrix_primitives,
            total_primitives,
        }
    }
}

#[must_use]
pub fn build_drum_trigger_mixer_commands(
    state: &DrumTriggerMixerState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    let rect = Rect::new(
        0.0,
        0.0,
        viewport_size.x.max(480.0),
        viewport_size.y.max(420.0),
    );
    let theme = StudioThemeTokens::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(512);
    let _ = DrumTriggerMixerView::render_with_stats(&mut cmds, rect, theme, state);
    cmds
}

pub fn build_drum_trigger_mixer_view(
    state: &DrumTriggerMixerState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> usize {
    let rect = Rect::new(
        0.0,
        0.0,
        viewport_size.x.max(480.0),
        viewport_size.y.max(420.0),
    );
    let theme = StudioThemeTokens::for_theme(state.theme_id);
    let colors = DrumTriggerMixerColors::from_tokens(theme);
    let mut cmds = Vec::with_capacity(512);
    let stats = DrumTriggerMixerView::render_with_stats(&mut cmds, rect, theme, state);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(rect.size.x))
        .height(Dim::px(rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_DRUM_TRIGGER_MIXER_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_DRUM_TRIGGER_MIXER_CANVAS,
            Some(Vec2::new(rect.size.x, rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_DRUM_TRIGGER_MIXER_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_DRUM_TRIGGER_MIXER_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats.total_primitives
}
