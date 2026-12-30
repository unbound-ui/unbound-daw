pub mod copy;
pub mod piano_keyboard;
pub mod render;
pub mod state;
pub mod theme_bridge;
pub mod zone_matrix_canvas;

#[cfg(test)]
mod tests;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};

pub use crate::views::keyzone_mapper_ui::copy::UI_COPY_CATALOG;
pub use crate::views::keyzone_mapper_ui::piano_keyboard::{
    append_piano_keyboard, hit_test_piano_keyboard, is_black_key, midi_key_to_rect,
};
pub use crate::views::keyzone_mapper_ui::render::{
    KEY_KEYZONE_MAPPER_CANVAS, KEY_KEYZONE_MAPPER_ROOT, build_keyzone_mapper_draw_commands,
    build_keyzone_mapper_view, hit_test_keyzone_mapper,
};
pub use crate::views::keyzone_mapper_ui::state::{
    DEFAULT_VISIBLE_HIGH_KEY, DEFAULT_VISIBLE_LOW_KEY, KEYBOARD_PRIMITIVE_BUDGET,
    KEYZONE_MAPPER_MAX_PRIMITIVES, KeyswitchChipVm, KeyzoneMapperAction, KeyzoneMapperLayout,
    KeyzoneMapperRenderStats, KeyzoneMapperUiState, KeyzoneTileVm, MATRIX_PRIMITIVE_BUDGET,
    MAX_KEYSWITCH_CHIPS, MAX_VISIBLE_ZONE_TILES, TOOLBAR_PRIMITIVE_BUDGET, ZoneEdgeHandle,
};
pub use crate::views::keyzone_mapper_ui::theme_bridge::{
    KeyzoneMapperThemeBridge, KeyzoneThemeContrastAudit, ROUND_ROBIN_COLOR_SLOTS, RoundRobinSwatch,
    audit_keyzone_mapper_theme_contrast, blend_rgba8,
};
pub use crate::views::keyzone_mapper_ui::zone_matrix_canvas::{
    append_zone_matrix, hit_test_zone_matrix, pointer_to_key_vel, zone_to_rect,
};

pub struct KeyzoneMapperHarnessApp {
    pub initial_state: KeyzoneMapperUiState,
    pub width_px: f32,
    pub height_px: f32,
}

impl KeyzoneMapperHarnessApp {
    #[must_use]
    pub const fn new(state: KeyzoneMapperUiState, width_px: f32, height_px: f32) -> Self {
        Self {
            initial_state: state,
            width_px,
            height_px,
        }
    }
}

impl Application for KeyzoneMapperHarnessApp {
    type State = KeyzoneMapperUiState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.initial_state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<KeyzoneMapperAction>(ctx) {
            let _ = state.apply_action(action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        let _ = build_keyzone_mapper_view(state, self.width_px, self.height_px, builder);
    }
}
