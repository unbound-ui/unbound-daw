pub mod copy;
pub mod hit_test;
pub mod layout;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

use unbound_ui::widgets::Draw2dCommand;

use crate::views::archive_delivery_ui::hit_test::hit_test_archive_delivery;
use crate::views::archive_delivery_ui::layout::ArchiveDeliveryLayout;
use crate::views::archive_delivery_ui::render::render_archive_delivery_frame;
use crate::views::studio_theme::ssot::DawThemeId;

pub use copy::UI_COPY_CATALOG;
pub use state::{
    ARCHIVE_DELIVERY_UI_MAX_PRIMITIVES, ArchiveDeliveryColors, ArchiveDeliveryUiCommand,
    ArchiveDeliveryUiSnapshot, DeliveryWizardStep, MAX_VISIBLE_STEM_ROWS, PassphraseStrengthLevel,
    StemSelectionRowSnapshot,
};

#[derive(Debug, Clone)]
pub struct Draw2dFrameOutput {
    pub commands: Vec<Draw2dCommand>,
    pub primitive_count: usize,
    pub theme_id: DawThemeId,
}

#[derive(Debug, Clone)]
pub struct ArchiveDeliveryWizardView {
    pub state: ArchiveDeliveryUiSnapshot,
}

impl ArchiveDeliveryWizardView {
    #[must_use]
    pub fn new(initial: ArchiveDeliveryUiSnapshot) -> Self {
        Self { state: initial }
    }

    pub fn sync_snapshot(&mut self, snapshot: ArchiveDeliveryUiSnapshot) {
        self.state = snapshot;
    }

    #[must_use]
    pub fn render_draw2d(
        &self,
        theme_id: DawThemeId,
        viewport_w: f32,
        viewport_h: f32,
    ) -> Draw2dFrameOutput {
        let layout = ArchiveDeliveryLayout::compute(viewport_w, viewport_h);
        let colors = ArchiveDeliveryColors::for_theme(theme_id);
        let commands = render_archive_delivery_frame(&self.state, &layout, &colors);
        let primitive_count = commands.len();
        debug_assert!(primitive_count <= ARCHIVE_DELIVERY_UI_MAX_PRIMITIVES);
        Draw2dFrameOutput {
            commands,
            primitive_count,
            theme_id,
        }
    }

    pub fn handle_pointer_down(
        &mut self,
        x: f32,
        y: f32,
        viewport_w: f32,
        viewport_h: f32,
    ) -> Option<ArchiveDeliveryUiCommand> {
        let layout = ArchiveDeliveryLayout::compute(viewport_w, viewport_h);
        hit_test_archive_delivery(&self.state, &layout, x, y)
    }
}
