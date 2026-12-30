pub mod layout_badge;
pub mod palette_view;
pub mod state;

#[cfg(test)]
mod tests;

use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_app::{AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder};
use unbound_daw_core::adaptive_layout_solver::{
    OVERLAY_PRIMITIVE_CEILING, SolvedWorkspaceGrid, WORKSPACE_TOTAL_PRIMITIVE_CEILING,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::perspective_nav_bar_ui::{
    PerspectiveNavBarState, build_perspective_nav_bar_commands_with_stats,
};

pub use layout_badge::{LayoutBadgeMetrics, build_layout_badge_commands};
pub use palette_view::{PaletteViewMetrics, build_palette_modal_commands, elide_title_ellipsis};
pub use state::{QuickCommandPaletteAction, QuickCommandPaletteEvent, QuickCommandPaletteState};

pub const COPY_PALETTE_ACC_ZH: &str = "全局快捷命令面板与布局诊断浮层";
pub const COPY_PALETTE_TITLE_ZH: &str = "快捷命令面板";
pub const COPY_PALETTE_PLACEHOLDER_ZH: &str = "输入中文或拼音首字母搜索透视、工作台与命令…";
pub const COPY_PALETTE_EMPTY_ZH: &str = "未找到匹配的命令或工作台";
pub const COPY_PALETTE_FOOTER_HINT_ZH: &str = "方向键选择 · 回车执行 · 退出关闭";
pub const COPY_BADGE_TITLE_ZH: &str = "自适应布局状态";
pub const COPY_BADGE_TOGGLE_SIDEBAR_ZH: &str = "切换侧栏";
pub const COPY_BADGE_RESET_LAYOUT_ZH: &str = "恢复默认";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PALETTE_ACC_ZH,
    COPY_PALETTE_TITLE_ZH,
    COPY_PALETTE_PLACEHOLDER_ZH,
    COPY_PALETTE_EMPTY_ZH,
    COPY_PALETTE_FOOTER_HINT_ZH,
    COPY_BADGE_TITLE_ZH,
    COPY_BADGE_TOGGLE_SIDEBAR_ZH,
    COPY_BADGE_RESET_LAYOUT_ZH,
    "窄屏紧凑",
    "标准桌面",
    "4K 宽屏",
];

const fn palette_key(name: &str) -> u64 {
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

pub const KEY_QUICK_PALETTE_ROOT: u64 = palette_key("daw_quick_command_palette_root");
pub const KEY_QUICK_PALETTE_CANVAS: u64 = palette_key("daw_quick_command_palette_canvas");
pub const KEY_M14A_SHOWCASE_ROOT: u64 = palette_key("daw_m14a_nav_showcase_root");
pub const KEY_M14A_SHOWCASE_CANVAS: u64 = palette_key("daw_m14a_nav_showcase_canvas");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuickCommandPaletteRenderStats {
    pub total_primitives: usize,
    pub modal_primitives: usize,
    pub badge_primitives: usize,
    pub visible_rows: usize,
    pub within_overlay_ceiling: bool,
}

#[must_use]
pub fn build_quick_command_palette_commands_with_stats(
    state: &QuickCommandPaletteState,
) -> (
    Vec<Draw2dCommand>,
    QuickCommandPaletteRenderStats,
    SolvedWorkspaceGrid,
) {
    let grid = state.solved_grid();
    let budget = state.viewport_budget();
    let mut cmds = Vec::with_capacity(128);

    let (modal_cmds, modal_metrics) = build_palette_modal_commands(state, &grid);
    let modal_primitives = modal_cmds.len();
    cmds.extend(modal_cmds);

    let (badge_cmds, _badge_metrics) = build_layout_badge_commands(state, &grid, &budget);
    let badge_primitives = badge_cmds.len();
    cmds.extend(badge_cmds);

    cmds.truncate(OVERLAY_PRIMITIVE_CEILING);
    let total_primitives = cmds.len();
    let stats = QuickCommandPaletteRenderStats {
        total_primitives,
        modal_primitives,
        badge_primitives,
        visible_rows: modal_metrics.visible_rows,
        within_overlay_ceiling: total_primitives <= OVERLAY_PRIMITIVE_CEILING,
    };
    (cmds, stats, grid)
}

pub fn build_quick_command_palette_view(
    state: &QuickCommandPaletteState,
    view: &mut ViewBuilder<'_>,
) -> QuickCommandPaletteRenderStats {
    let (cmds, stats, grid) = build_quick_command_palette_commands_with_stats(state);
    let vp_size = Vec2::new(grid.viewport_rect.width, grid.viewport_rect.height);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(vp_size.x))
        .height(Dim::px(vp_size.y))
        .fill(Token::SURFACE_SUNKEN.raw());

    view.container(KEY_QUICK_PALETTE_ROOT, root_desc, |root| {
        root.canvas_draw_list(KEY_QUICK_PALETTE_CANVAS, Some(vp_size), cmds);
        root.declare_semantic(KEY_QUICK_PALETTE_CANVAS, Role::Region, COPY_PALETTE_ACC_ZH);
    });
    view.declare_semantic(KEY_QUICK_PALETTE_ROOT, Role::Region, COPY_PALETTE_ACC_ZH);
    stats
}

pub struct QuickCommandPaletteHarnessApp {
    pub initial_state: QuickCommandPaletteState,
}

impl QuickCommandPaletteHarnessApp {
    #[must_use]
    pub fn new(initial_state: QuickCommandPaletteState) -> Self {
        Self { initial_state }
    }
}

impl Application for QuickCommandPaletteHarnessApp {
    type State = QuickCommandPaletteState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.initial_state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<QuickCommandPaletteAction>(ctx) {
            let _ = state.apply_action(action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, view: &mut ViewBuilder<'_>) {
        let _ = build_quick_command_palette_view(state, view);
    }
}

#[derive(Debug, Clone)]
pub struct M14aNavShowcaseState {
    pub nav_bar: PerspectiveNavBarState,
    pub palette: QuickCommandPaletteState,
}

pub struct M14aNavShowcaseHarnessApp {
    pub initial_state: M14aNavShowcaseState,
}

impl M14aNavShowcaseHarnessApp {
    #[must_use]
    pub fn new(nav_bar: PerspectiveNavBarState, palette: QuickCommandPaletteState) -> Self {
        Self {
            initial_state: M14aNavShowcaseState { nav_bar, palette },
        }
    }
}

impl Application for M14aNavShowcaseHarnessApp {
    type State = M14aNavShowcaseState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.initial_state.clone()
    }

    fn reduce(
        &mut self,
        _state: &mut Self::State,
        _event: AppEvent,
        _ctx: &mut AppContext,
    ) -> EventOutcome {
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, view: &mut ViewBuilder<'_>) {
        let (mut nav_cmds, _, grid) = build_perspective_nav_bar_commands_with_stats(&state.nav_bar);
        let (overlay_cmds, _, _) = build_quick_command_palette_commands_with_stats(&state.palette);

        let main_rect = Rect::new(
            grid.main_canvas_rect.x + 12.0,
            grid.main_canvas_rect.y + 12.0,
            (grid.main_canvas_rect.width - 24.0).max(0.0),
            (grid.main_canvas_rect.height - 24.0).max(0.0),
        );
        if main_rect.size.x > 40.0 && main_rect.size.y > 40.0 {
            nav_cmds.push(Draw2dCommand::RoundedRect {
                rect: main_rect,
                radii: [8.0; 4],
                fill: Draw2dColor::Token(Token::SURFACE),
                stroke: Draw2dColor::Token(Token::CARD_BORDER),
                stroke_width: 1.0,
                opacity: 1.0,
            });
        }
        if grid.left_sidebar_visible {
            let left_rect = Rect::new(
                grid.left_sidebar_rect.x,
                grid.left_sidebar_rect.y,
                grid.left_sidebar_rect.width,
                grid.left_sidebar_rect.height,
            );
            nav_cmds.push(Draw2dCommand::RoundedRect {
                rect: left_rect,
                radii: [0.0; 4],
                fill: Draw2dColor::Token(Token::SURFACE_RAISED),
                stroke: Draw2dColor::Token(Token::DIVIDER),
                stroke_width: 1.0,
                opacity: 1.0,
            });
        }
        if grid.right_sidebar_visible {
            let right_rect = Rect::new(
                grid.right_sidebar_rect.x,
                grid.right_sidebar_rect.y,
                grid.right_sidebar_rect.width,
                grid.right_sidebar_rect.height,
            );
            nav_cmds.push(Draw2dCommand::RoundedRect {
                rect: right_rect,
                radii: [0.0; 4],
                fill: Draw2dColor::Token(Token::SURFACE_RAISED),
                stroke: Draw2dColor::Token(Token::DIVIDER),
                stroke_width: 1.0,
                opacity: 1.0,
            });
        }

        nav_cmds.extend(overlay_cmds);
        nav_cmds.truncate(WORKSPACE_TOTAL_PRIMITIVE_CEILING);

        let vp_size = Vec2::new(grid.viewport_rect.width, grid.viewport_rect.height);
        let root_desc = RawNodeDesc::container()
            .column()
            .width(Dim::px(vp_size.x))
            .height(Dim::px(vp_size.y))
            .fill(Token::SURFACE_SUNKEN.raw());

        view.container(KEY_M14A_SHOWCASE_ROOT, root_desc, |root| {
            root.canvas_draw_list(KEY_M14A_SHOWCASE_CANVAS, Some(vp_size), nav_cmds);
            root.declare_semantic(KEY_M14A_SHOWCASE_CANVAS, Role::Region, COPY_PALETTE_ACC_ZH);
        });
        view.declare_semantic(KEY_M14A_SHOWCASE_ROOT, Role::Region, COPY_PALETTE_ACC_ZH);
    }
}
