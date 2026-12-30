pub mod drawer_rail;
pub mod exclusive_gate;
pub mod state;
pub mod top_bar;

#[cfg(test)]
mod tests;

use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_app::{AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder};
use unbound_daw_core::adaptive_layout_solver::{NAV_CHROME_PRIMITIVE_CEILING, SolvedWorkspaceGrid};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

pub use drawer_rail::{DrawerRailMetrics, build_drawer_rail_commands};
pub use exclusive_gate::{ExclusiveDrawerRenderGate, ExclusiveGateAudit};
pub use state::{PerspectiveNavBarAction, PerspectiveNavBarEvent, PerspectiveNavBarState};
pub use top_bar::{TopBarMetrics, build_top_bar_commands};

pub const COPY_NAV_ROOT_ACC_ZH: &str = "工作区透视与底部抽屉聚合导航";
pub const COPY_NAV_TITLE_ZH: &str = "工作区透视";
pub const COPY_NAV_QUICK_CMD_ZH: &str = "快捷命令";
pub const COPY_NAV_COLLAPSED_ZH: &str = "紧凑折叠";
pub const COPY_NAV_DOMAIN_LABEL_ZH: &str = "工作域";
pub const COPY_NAV_OVERFLOW_PREFIX_ZH: &str = "更多工作台";
pub const COPY_NAV_EXCLUSIVE_ACTIVE_ZH: &str = "当前活跃工作台";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_NAV_ROOT_ACC_ZH,
    COPY_NAV_TITLE_ZH,
    COPY_NAV_QUICK_CMD_ZH,
    COPY_NAV_COLLAPSED_ZH,
    COPY_NAV_DOMAIN_LABEL_ZH,
    COPY_NAV_OVERFLOW_PREFIX_ZH,
    COPY_NAV_EXCLUSIVE_ACTIVE_ZH,
    "编曲制作",
    "专业混音",
    "母带交付",
    "影视配乐",
    "现场演出",
];

const fn nav_key(name: &str) -> u64 {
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

pub const KEY_PERSPECTIVE_NAV_ROOT: u64 = nav_key("daw_perspective_nav_bar_root");
pub const KEY_PERSPECTIVE_NAV_CANVAS: u64 = nav_key("daw_perspective_nav_bar_canvas");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PerspectiveNavBarRenderStats {
    pub total_primitives: usize,
    pub top_bar_primitives: usize,
    pub drawer_rail_primitives: usize,
    pub visible_studio_count: usize,
    pub overflow_studio_count: usize,
    pub within_nav_ceiling: bool,
}

#[must_use]
pub fn build_perspective_nav_bar_commands_with_stats(
    state: &PerspectiveNavBarState,
) -> (
    Vec<Draw2dCommand>,
    PerspectiveNavBarRenderStats,
    SolvedWorkspaceGrid,
) {
    let grid = state.solved_grid();
    let viewport = Rect::new(
        0.0,
        0.0,
        grid.viewport_rect.width,
        grid.viewport_rect.height,
    );
    let mut cmds = Vec::with_capacity(192);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: viewport,
        radii: [0.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE_SUNKEN),
        stroke: Draw2dColor::Token(Token::OUTLINE),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let (top_cmds, _top_metrics) = build_top_bar_commands(state, &grid);
    let top_bar_primitives = top_cmds.len();
    cmds.extend(top_cmds);

    let (rail_cmds, rail_metrics) = build_drawer_rail_commands(state, &grid);
    let drawer_rail_primitives = rail_cmds.len();
    cmds.extend(rail_cmds);

    cmds.truncate(NAV_CHROME_PRIMITIVE_CEILING);
    let total_primitives = cmds.len();
    let stats = PerspectiveNavBarRenderStats {
        total_primitives,
        top_bar_primitives,
        drawer_rail_primitives,
        visible_studio_count: rail_metrics.visible_studio_count,
        overflow_studio_count: rail_metrics.overflow_studio_count,
        within_nav_ceiling: total_primitives <= NAV_CHROME_PRIMITIVE_CEILING,
    };
    (cmds, stats, grid)
}

pub fn build_perspective_nav_bar_view(
    state: &PerspectiveNavBarState,
    view: &mut ViewBuilder<'_>,
) -> PerspectiveNavBarRenderStats {
    let (cmds, stats, grid) = build_perspective_nav_bar_commands_with_stats(state);
    let vp_size = Vec2::new(grid.viewport_rect.width, grid.viewport_rect.height);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(vp_size.x))
        .height(Dim::px(vp_size.y))
        .fill(Token::SURFACE_SUNKEN.raw());

    view.container(KEY_PERSPECTIVE_NAV_ROOT, root_desc, |root| {
        root.canvas_draw_list(KEY_PERSPECTIVE_NAV_CANVAS, Some(vp_size), cmds);
        root.declare_semantic(
            KEY_PERSPECTIVE_NAV_CANVAS,
            Role::Region,
            COPY_NAV_ROOT_ACC_ZH,
        );
    });
    view.declare_semantic(KEY_PERSPECTIVE_NAV_ROOT, Role::Region, COPY_NAV_ROOT_ACC_ZH);
    stats
}

pub struct PerspectiveNavBarHarnessApp {
    pub initial_state: PerspectiveNavBarState,
}

impl PerspectiveNavBarHarnessApp {
    #[must_use]
    pub fn new(initial_state: PerspectiveNavBarState) -> Self {
        Self { initial_state }
    }
}

impl Application for PerspectiveNavBarHarnessApp {
    type State = PerspectiveNavBarState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.initial_state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<PerspectiveNavBarAction>(ctx) {
            let _ = state.apply_action(action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, view: &mut ViewBuilder<'_>) {
        let _ = build_perspective_nav_bar_view(state, view);
    }
}
