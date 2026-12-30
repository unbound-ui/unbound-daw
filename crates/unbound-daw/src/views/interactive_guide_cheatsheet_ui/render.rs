use unbound_ui::math::Vec2;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::interactive_guide_cheatsheet_ui::cheatsheet_modal::{
    hit_test_cheatsheet_modal, render_cheatsheet_modal,
};
use crate::views::interactive_guide_cheatsheet_ui::guide_overlay::{
    hit_test_guide_overlay, render_guide_overlay,
};
use crate::views::interactive_guide_cheatsheet_ui::state::{
    GUIDE_CHEATSHEET_MAX_PRIMITIVES, GuideCheatsheetAction, InteractiveGuideCheatsheetState,
};
use crate::views::interactive_guide_cheatsheet_ui::theme_bridge::GuideCheatsheetColors;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuideCheatsheetRenderStats {
    pub guide_primitives: usize,
    pub cheatsheet_primitives: usize,
    pub total_primitives: usize,
    pub highlighted_shortcut_cards: usize,
}

#[must_use]
pub fn build_interactive_guide_cheatsheet_commands(
    state: &InteractiveGuideCheatsheetState,
    viewport_size: Vec2,
) -> Vec<Draw2dCommand> {
    build_interactive_guide_cheatsheet_commands_with_stats(state, viewport_size).0
}

#[must_use]
pub fn build_interactive_guide_cheatsheet_commands_with_stats(
    state: &InteractiveGuideCheatsheetState,
    viewport_size: Vec2,
) -> (Vec<Draw2dCommand>, GuideCheatsheetRenderStats) {
    let colors = GuideCheatsheetColors::for_theme(state.theme_id);
    let mut cmds = Vec::with_capacity(320);

    let guide_primitives = render_guide_overlay(state, viewport_size, &colors, &mut cmds);
    let (cheatsheet_primitives, highlighted_shortcut_cards) =
        render_cheatsheet_modal(state, viewport_size, &colors, &mut cmds);

    if cmds.len() > GUIDE_CHEATSHEET_MAX_PRIMITIVES {
        cmds.truncate(GUIDE_CHEATSHEET_MAX_PRIMITIVES);
    }

    let stats = GuideCheatsheetRenderStats {
        guide_primitives,
        cheatsheet_primitives,
        total_primitives: cmds.len(),
        highlighted_shortcut_cards,
    };
    (cmds, stats)
}

#[must_use]
pub fn hit_test_interactive_guide_cheatsheet(
    state: &InteractiveGuideCheatsheetState,
    viewport_size: Vec2,
    point: Vec2,
) -> Option<GuideCheatsheetAction> {
    if state.cheatsheet_visible {
        return hit_test_cheatsheet_modal(state, viewport_size, point);
    }
    hit_test_guide_overlay(state, viewport_size, point)
}
