pub mod diagnostic_bar;
pub mod heatmap_canvas;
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

pub use diagnostic_bar::append_diagnostic_bar_commands;
pub use heatmap_canvas::append_heatmap_grid_commands;
pub use state::{
    DoctorHealthBadge, HeatmapLayoutMode, HeatmapSortMode, HeatmapTrackCell,
    PROJECT_HEALTH_HEATMAP_MAX_PRIMITIVES, ProjectHealthHeatmapAction, ProjectHealthHeatmapState,
    UI_COPY_CATALOG,
};

const fn heatmap_key(name: &str) -> u64 {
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

pub const KEY_HEALTH_HEATMAP_ROOT: u64 = heatmap_key("daw_project_health_heatmap_root");
pub const KEY_HEALTH_HEATMAP_CANVAS: u64 = heatmap_key("daw_project_health_heatmap_canvas");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProjectHealthHeatmapRenderStats {
    pub total_primitives: usize,
    pub rendered_cells: usize,
    pub grid_columns: usize,
}

pub(crate) fn bounded_rect(x: f32, y: f32, w: f32, h: f32, bounds: Rect) -> Rect {
    let cx = x.clamp(bounds.origin.x, bounds.origin.x + bounds.size.x);
    let cy = y.clamp(bounds.origin.y, bounds.origin.y + bounds.size.y);
    let max_w = (bounds.origin.x + bounds.size.x - cx).max(0.0);
    let max_h = (bounds.origin.y + bounds.size.y - cy).max(0.0);
    Rect::new(cx, cy, w.clamp(0.0, max_w), h.clamp(0.0, max_h))
}

#[must_use]
pub fn build_project_health_heatmap_commands_with_stats(
    state: &ProjectHealthHeatmapState,
    bounds: Rect,
) -> (Vec<Draw2dCommand>, ProjectHealthHeatmapRenderStats) {
    let mut cmds = Vec::with_capacity(420);
    let safe_w = bounds.size.x.max(320.0);
    let safe_h = bounds.size.y.max(240.0);
    let root = Rect::new(bounds.origin.x, bounds.origin.y, safe_w, safe_h);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: root,
        radii: [0.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE_SUNKEN),
        stroke: Draw2dColor::Token(Token::NONE),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let header_h = if state.layout_mode == HeatmapLayoutMode::SingleColumnTabbed || safe_w < 960.0 {
        118.0
    } else {
        98.0
    };
    let header_rect = bounded_rect(
        root.origin.x + 10.0,
        root.origin.y + 10.0,
        safe_w - 20.0,
        header_h,
        root,
    );
    append_diagnostic_bar_commands(state, header_rect, &mut cmds);

    let grid_top = header_rect.origin.y + header_rect.size.y + 8.0;
    let footer_h = 46.0;
    let grid_h = (root.origin.y + safe_h - grid_top - footer_h - 14.0).max(80.0);
    let grid_rect = bounded_rect(root.origin.x + 10.0, grid_top, safe_w - 20.0, grid_h, root);
    let (rendered_cells, grid_columns) = append_heatmap_grid_commands(state, grid_rect, &mut cmds);

    let footer_rect = bounded_rect(
        root.origin.x + 10.0,
        grid_rect.origin.y + grid_rect.size.y + 6.0,
        safe_w - 20.0,
        footer_h,
        root,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: footer_rect,
        radii: [6.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE_RAISED),
        stroke: Draw2dColor::Token(Token::CARD_BORDER),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let detail_text = if let Some(cell) = state.selected_cell() {
        let freeze_tag = if cell.frozen {
            "已冻结"
        } else {
            "实时运行"
        };
        format!(
            "当前选中：{}（{}）· 负载 {:.1}% · 内存 {:.1} 兆字节 · 延迟补偿 {} 采样 · {}",
            cell.track_name_zh,
            freeze_tag,
            cell.cpu_share_pct,
            cell.memory_mb,
            cell.pdc_samples,
            state.status_message_zh
        )
    } else {
        state.status_message_zh.clone()
    };
    cmds.push(Draw2dCommand::text(
        bounded_rect(
            footer_rect.origin.x + 12.0,
            footer_rect.origin.y + 13.0,
            (footer_rect.size.x - 24.0).max(0.0),
            20.0,
            footer_rect,
        ),
        detail_text,
        12.0,
        Draw2dColor::Token(Token::TEXT_PRIMARY),
    ));

    cmds.truncate(PROJECT_HEALTH_HEATMAP_MAX_PRIMITIVES);
    let stats = ProjectHealthHeatmapRenderStats {
        total_primitives: cmds.len(),
        rendered_cells,
        grid_columns,
    };
    (cmds, stats)
}

pub fn build_project_health_heatmap_view(
    state: &ProjectHealthHeatmapState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> ProjectHealthHeatmapRenderStats {
    let bounds = Rect::new(
        0.0,
        0.0,
        viewport_size.x.max(320.0),
        viewport_size.y.max(240.0),
    );
    let (cmds, stats) = build_project_health_heatmap_commands_with_stats(state, bounds);
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(bounds.size.x))
        .height(Dim::px(bounds.size.y))
        .fill(Token::SURFACE_SUNKEN.raw());

    view.container(KEY_HEALTH_HEATMAP_ROOT, root_desc, |root| {
        root.canvas_draw_list(KEY_HEALTH_HEATMAP_CANVAS, Some(bounds.size), cmds);
        root.declare_semantic(
            KEY_HEALTH_HEATMAP_CANVAS,
            Role::Region,
            "工程健康诊断与百轨热点热力图",
        );
    });
    view.declare_semantic(KEY_HEALTH_HEATMAP_ROOT, Role::Region, "工程健康诊断工作台");
    stats
}

#[derive(Debug, Clone)]
pub struct ProjectHealthHeatmapHarnessApp {
    pub initial_state: ProjectHealthHeatmapState,
    pub viewport_size: Vec2,
}

impl ProjectHealthHeatmapHarnessApp {
    #[must_use]
    pub fn new(state: ProjectHealthHeatmapState, width: f32, height: f32) -> Self {
        Self {
            initial_state: state,
            viewport_size: Vec2::new(width, height),
        }
    }
}

impl Application for ProjectHealthHeatmapHarnessApp {
    type State = ProjectHealthHeatmapState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.initial_state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<ProjectHealthHeatmapAction>(ctx)
            && state.apply_action(action)
        {
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        let _ = build_project_health_heatmap_view(state, self.viewport_size, builder);
    }
}
