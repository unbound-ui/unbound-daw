pub mod copy;
pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    AppContext, AppEvent, Application, Dim, DirtyFlags, EventOutcome, RawNodeDesc, Role,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::mastering_delivery_ui::copy::{COPY_ACC_CANVAS, COPY_ACC_ROOT};
use crate::views::mastering_delivery_ui::render::render_mastering_delivery;

pub use copy::UI_COPY_CATALOG;
pub use state::{
    COMBINED_MASTERING_DELIVERY_MAX_PRIMITIVES, DeliveryFormat, DeliveryJobStatus,
    DeliveryQueueJob, DeliveryQueueSummary, MASTERING_DELIVERY_MAX_PRIMITIVES, MAX_VISIBLE_JOBS,
    MAX_VISIBLE_TRACKS, MasteringDeliveryAction, MasteringDeliveryLayoutMetrics,
    MasteringDeliveryRenderStats, MasteringDeliveryState, MasteringDeliveryViewTab,
};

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

pub const KEY_MASTERING_DELIVERY_ROOT: u64 = canvas_key("daw_mastering_delivery_ui_root");
pub const KEY_MASTERING_DELIVERY_CANVAS: u64 = canvas_key("daw_mastering_delivery_ui_canvas");

pub struct MasteringDeliveryView;

impl MasteringDeliveryView {
    #[must_use]
    pub fn render_with_stats(
        state: &MasteringDeliveryState,
        bounds: Rect,
    ) -> (Vec<Draw2dCommand>, MasteringDeliveryRenderStats) {
        render_mastering_delivery(state, bounds)
    }
}

#[must_use]
pub fn build_mastering_delivery_commands_with_stats(
    state: &MasteringDeliveryState,
    bounds: Rect,
) -> (Vec<Draw2dCommand>, MasteringDeliveryRenderStats) {
    render_mastering_delivery(state, bounds)
}

#[must_use]
pub fn build_mastering_delivery_commands(
    state: &MasteringDeliveryState,
    bounds: Rect,
) -> Vec<Draw2dCommand> {
    let (cmds, _) = render_mastering_delivery(state, bounds);
    cmds
}

pub fn build_mastering_delivery_view(
    state: &MasteringDeliveryState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> MasteringDeliveryRenderStats {
    let bounds = Rect::new(
        0.0,
        0.0,
        viewport_size.x.max(640.0),
        viewport_size.y.max(420.0),
    );
    let (cmds, stats) = render_mastering_delivery(state, bounds);
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(bounds.size.x))
        .height(Dim::px(bounds.size.y))
        .fill(Token::SURFACE_SUNKEN.raw());

    view.container(KEY_MASTERING_DELIVERY_ROOT, root_desc, |root| {
        root.canvas_draw_list(KEY_MASTERING_DELIVERY_CANVAS, Some(bounds.size), cmds);
        root.declare_semantic(KEY_MASTERING_DELIVERY_CANVAS, Role::Region, COPY_ACC_CANVAS);
    });
    view.declare_semantic(KEY_MASTERING_DELIVERY_ROOT, Role::Region, COPY_ACC_ROOT);
    stats
}

#[derive(Debug, Clone)]
pub struct MasteringDeliveryHarnessApp {
    pub initial_state: MasteringDeliveryState,
    pub viewport_size: Vec2,
}

impl MasteringDeliveryHarnessApp {
    #[must_use]
    pub fn new(state: MasteringDeliveryState, width: f32, height: f32) -> Self {
        Self {
            initial_state: state,
            viewport_size: Vec2::new(width, height),
        }
    }
}

impl Application for MasteringDeliveryHarnessApp {
    type State = MasteringDeliveryState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.initial_state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<MasteringDeliveryAction>(ctx)
            && state.apply_action(action)
        {
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        let _ = build_mastering_delivery_view(state, self.viewport_size, builder);
    }
}
