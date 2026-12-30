pub mod load_stage_strip;
pub mod queue_list;
pub mod state;

#[cfg(test)]
mod tests;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    AppContext, AppEvent, Application, Dim, DirtyFlags, EventOutcome, RawNodeDesc, Role,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

pub use load_stage_strip::append_load_stage_strip_commands;
pub use queue_list::append_bounce_queue_list_commands;
pub use state::{
    BOUNCE_QUEUE_CONSOLE_MAX_PRIMITIVES, BounceQueueConsoleAction, BounceQueueConsoleState,
    BounceQueueRowItem, UI_COPY_CATALOG,
};

const fn console_key(name: &str) -> u64 {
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

pub const KEY_BOUNCE_CONSOLE_ROOT: u64 = console_key("daw_bounce_queue_console_root");
pub const KEY_BOUNCE_CONSOLE_CANVAS: u64 = console_key("daw_bounce_queue_console_canvas");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BounceQueueConsoleRenderStats {
    pub total_primitives: usize,
    pub rendered_rows: usize,
}

pub(crate) fn bounded_rect(x: f32, y: f32, w: f32, h: f32, bounds: Rect) -> Rect {
    let cx = x.clamp(bounds.origin.x, bounds.origin.x + bounds.size.x);
    let cy = y.clamp(bounds.origin.y, bounds.origin.y + bounds.size.y);
    let max_w = (bounds.origin.x + bounds.size.x - cx).max(0.0);
    let max_h = (bounds.origin.y + bounds.size.y - cy).max(0.0);
    Rect::new(cx, cy, w.clamp(0.0, max_w), h.clamp(0.0, max_h))
}

#[must_use]
pub fn build_bounce_queue_console_commands_with_stats(
    state: &BounceQueueConsoleState,
    bounds: Rect,
) -> (Vec<Draw2dCommand>, BounceQueueConsoleRenderStats) {
    let mut cmds = Vec::with_capacity(256);
    let safe_w = bounds.size.x.max(320.0);
    let safe_h = bounds.size.y.max(220.0);
    let root = Rect::new(bounds.origin.x, bounds.origin.y, safe_w, safe_h);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: root,
        radii: [0.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE_SUNKEN),
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let strip_h = 108.0;
    let strip_rect = bounded_rect(
        root.origin.x + 10.0,
        root.origin.y + 10.0,
        safe_w - 20.0,
        strip_h,
        root,
    );
    append_load_stage_strip_commands(state, strip_rect, &mut cmds);

    let list_top = strip_rect.origin.y + strip_rect.size.y + 8.0;
    let list_h = (root.origin.y + safe_h - list_top - 10.0).max(80.0);
    let list_rect = bounded_rect(root.origin.x + 10.0, list_top, safe_w - 20.0, list_h, root);
    let rendered_rows = append_bounce_queue_list_commands(state, list_rect, &mut cmds);

    cmds.truncate(BOUNCE_QUEUE_CONSOLE_MAX_PRIMITIVES);
    let stats = BounceQueueConsoleRenderStats {
        total_primitives: cmds.len(),
        rendered_rows,
    };
    (cmds, stats)
}

pub fn build_bounce_queue_console_view(
    state: &BounceQueueConsoleState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> BounceQueueConsoleRenderStats {
    let bounds = Rect::new(
        0.0,
        0.0,
        viewport_size.x.max(320.0),
        viewport_size.y.max(220.0),
    );
    let (cmds, stats) = build_bounce_queue_console_commands_with_stats(state, bounds);
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(bounds.size.x))
        .height(Dim::px(bounds.size.y))
        .fill(Token::SURFACE_SUNKEN.raw());

    view.container(KEY_BOUNCE_CONSOLE_ROOT, root_desc, |root| {
        root.canvas_draw_list(KEY_BOUNCE_CONSOLE_CANVAS, Some(bounds.size), cmds);
        root.declare_semantic(
            KEY_BOUNCE_CONSOLE_CANVAS,
            Role::Region,
            "后台离线并轨队列与极速加载控制台",
        );
    });
    view.declare_semantic(KEY_BOUNCE_CONSOLE_ROOT, Role::Region, "离线并轨控制台");
    stats
}

#[derive(Debug, Clone)]
pub struct BounceQueueConsoleHarnessApp {
    pub initial_state: BounceQueueConsoleState,
    pub viewport_size: Vec2,
}

impl BounceQueueConsoleHarnessApp {
    #[must_use]
    pub fn new(state: BounceQueueConsoleState, width: f32, height: f32) -> Self {
        Self {
            initial_state: state,
            viewport_size: Vec2::new(width, height),
        }
    }
}

impl Application for BounceQueueConsoleHarnessApp {
    type State = BounceQueueConsoleState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.initial_state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<BounceQueueConsoleAction>(ctx)
            && state.apply_action(action)
        {
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        let _ = build_bounce_queue_console_view(state, self.viewport_size, builder);
    }
}
