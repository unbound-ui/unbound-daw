use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_daw_core::expression_map_model::ExpressionMapsStudioState;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::bridge::expression_map_studio_bridge::{
    ExpressionMapTelemetrySnapshot, feed_telemetry_to_views, sync_views_from_studio_state,
};
use crate::views::articulation_lane_canvas_ui::{
    ARTICULATION_LANE_MAX_PRIMITIVES, ArticulationLaneCanvasState, ArticulationLaneCanvasView,
    ArticulationLaneMode, ArticulationLaneRenderStats, KEY_ARTICULATION_LANE_CANVAS,
};
use crate::views::expression_map_matrix_ui::{
    EXPMAP_MATRIX_MAX_PRIMITIVES, EXPMAP_STUDIO_COMBINED_MAX_PRIMITIVES, ExpressionMapMatrixState,
    ExpressionMapRenderStats, KEY_EXPMAP_MATRIX_CANVAS, build_expression_map_matrix_draw_commands,
};
use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};

const fn studio_key(name: &str) -> u64 {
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

pub const KEY_EXPRESSION_MAP_STUDIO_ROOT: u64 = studio_key("daw_expression_map_studio_root");
pub const KEY_EXPRESSION_MAP_STUDIO_HEADER: u64 = studio_key("daw_expression_map_studio_header");
pub const KEY_EXPRESSION_MAP_STUDIO_BODY: u64 = studio_key("daw_expression_map_studio_body");

pub const EXPRESSION_MAP_STUDIO_TARGET_BUDGET: usize = 2350;
pub const EXPRESSION_MAP_STUDIO_HARD_CEILING: usize = EXPMAP_STUDIO_COMBINED_MAX_PRIMITIVES;

pub const COPY_STUDIO_TITLE_ZH: &str = "管弦乐演奏法映射工作室";
pub const COPY_STUDIO_SUBTITLE_ZH: &str = "演奏法泳道画布 · 五声部映射矩阵 · 动态分层与预读取编译";
pub const COPY_STUDIO_ACC_ROOT_ZH: &str = "管弦乐演奏法映射工作室主工作区";
pub const COPY_STUDIO_ACC_HEADER_ZH: &str = "演奏法映射状态与图元预算顶栏";

const STUDIO_HEADER_HEIGHT_PX: f32 = 44.0;
const STUDIO_SPLIT_GAP_PX: f32 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExpressionMapStudioSplitLayout {
    pub root_size: Vec2,
    pub header_size: Vec2,
    pub lane_size: Vec2,
    pub matrix_size: Vec2,
}

impl ExpressionMapStudioSplitLayout {
    #[must_use]
    pub fn compute(viewport_size: Vec2) -> Self {
        let width = if viewport_size.x.is_finite() {
            viewport_size.x.max(1280.0)
        } else {
            1600.0
        };
        let height = if viewport_size.y.is_finite() {
            viewport_size.y.max(820.0)
        } else {
            960.0
        };
        let body_h = (height - STUDIO_HEADER_HEIGHT_PX - STUDIO_SPLIT_GAP_PX * 2.0).max(600.0);
        let lane_h = (body_h * 0.46).round().max(320.0);
        let matrix_h = (body_h - lane_h).max(280.0);
        Self {
            root_size: Vec2::new(width, height),
            header_size: Vec2::new(width, STUDIO_HEADER_HEIGHT_PX),
            lane_size: Vec2::new(width, lane_h),
            matrix_size: Vec2::new(width, matrix_h),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExpressionMapStudioRenderStats {
    pub header_primitives: usize,
    pub lane_stats: ArticulationLaneRenderStats,
    pub matrix_stats: ExpressionMapRenderStats,
    pub total_primitives: usize,
}

#[derive(Debug, Clone)]
pub struct ExpressionMapStudioWorkspaceState {
    pub theme_id: DawThemeId,
    pub studio_state: ExpressionMapsStudioState,
    pub lane_state: ArticulationLaneCanvasState,
    pub matrix_state: ExpressionMapMatrixState,
}

impl Default for ExpressionMapStudioWorkspaceState {
    fn default() -> Self {
        Self::showcase_for_theme(DawThemeId::Dark)
    }
}

impl ExpressionMapStudioWorkspaceState {
    #[must_use]
    pub fn showcase_for_theme(theme_id: DawThemeId) -> Self {
        let studio_state = ExpressionMapsStudioState::default_with_builtin_presets();
        let mut lane_state = ArticulationLaneCanvasState::orchestral_strings_demo(
            ArticulationLaneMode::LinkedOverlay,
        );
        let mut matrix_state = ExpressionMapMatrixState::default_demo(theme_id);
        sync_views_from_studio_state(&studio_state, &mut lane_state, &mut matrix_state);

        let snap = ExpressionMapTelemetrySnapshot {
            active_slot_id: 2,
            active_channel: 0,
            last_keyswitch_pitch: 25,
            cc1_norm: 0.78,
            cc11_norm: 0.88,
            cc21_norm: 0.56,
            emitted_events_total: 12,
            denormal_guard_hits: 0,
            lookahead_enabled: true,
            frame_counter: 1,
        };
        feed_telemetry_to_views(&snap, &mut lane_state, &mut matrix_state);

        Self {
            theme_id,
            studio_state,
            lane_state,
            matrix_state,
        }
    }

    pub fn set_theme(&mut self, theme_id: DawThemeId) {
        self.theme_id = theme_id;
        self.matrix_state.theme_id = theme_id;
    }
}

fn build_studio_header_commands(
    state: &ExpressionMapStudioWorkspaceState,
    header_size: Vec2,
    total_primitives_hint: usize,
) -> Vec<Draw2dCommand> {
    let mut cmds = Vec::with_capacity(6);
    let rect = Rect::new(0.0, 0.0, header_size.x, header_size.y);
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE_RAISED),
        stroke: Draw2dColor::Token(Token::CARD_BORDER),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(16.0, 10.0, 260.0, 24.0),
        COPY_STUDIO_TITLE_ZH,
        16.0,
        Draw2dColor::Token(Token::TEXT_PRIMARY),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(284.0, 14.0, 440.0, 18.0),
        COPY_STUDIO_SUBTITLE_ZH,
        12.0,
        Draw2dColor::Token(Token::TEXT_SECONDARY),
    ));
    let lookahead_label = if state.studio_state.global_lookahead_enabled {
        "预读取开启"
    } else {
        "预读取关闭"
    };
    let summary = format!(
        "{} · 声部库 {} 套 · 图元 {}/{}",
        lookahead_label,
        state.studio_state.presets.len(),
        total_primitives_hint,
        EXPRESSION_MAP_STUDIO_TARGET_BUDGET,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new((header_size.x - 420.0).max(740.0), 14.0, 404.0, 18.0),
        summary,
        12.0,
        Draw2dColor::Token(Token::ACCENT),
    ));
    cmds
}

#[must_use]
pub fn measure_expression_map_studio_render_stats(
    state: &ExpressionMapStudioWorkspaceState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> ExpressionMapStudioRenderStats {
    let layout = ExpressionMapStudioSplitLayout::compute(viewport_size);
    let tokens = StudioThemeTokens::for_theme(theme_id);

    let mut lane_cmds = Vec::with_capacity(512);
    let lane_rect = Rect::new(0.0, 0.0, layout.lane_size.x, layout.lane_size.y);
    let lane_stats = ArticulationLaneCanvasView::render_with_stats(
        &mut lane_cmds,
        lane_rect,
        tokens,
        &state.lane_state,
    );

    let mut matrix_state = state.matrix_state.clone();
    matrix_state.theme_id = theme_id;
    let (_matrix_cmds, matrix_stats) = build_expression_map_matrix_draw_commands(
        &matrix_state,
        layout.matrix_size.x,
        layout.matrix_size.y,
    );

    let header_cmds = build_studio_header_commands(
        state,
        layout.header_size,
        4 + lane_stats.total_primitives + matrix_stats.total_primitives,
    );
    let header_primitives = header_cmds.len();
    let total_primitives =
        header_primitives + lane_stats.total_primitives + matrix_stats.total_primitives;

    debug_assert!(lane_stats.total_primitives <= ARTICULATION_LANE_MAX_PRIMITIVES);
    debug_assert!(matrix_stats.total_primitives <= EXPMAP_MATRIX_MAX_PRIMITIVES);
    debug_assert!(total_primitives <= EXPRESSION_MAP_STUDIO_HARD_CEILING);

    ExpressionMapStudioRenderStats {
        header_primitives,
        lane_stats,
        matrix_stats,
        total_primitives,
    }
}

pub fn build_expression_map_studio_view(
    state: &ExpressionMapStudioWorkspaceState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> ExpressionMapStudioRenderStats {
    let layout = ExpressionMapStudioSplitLayout::compute(viewport_size);
    let theme_id = state.theme_id;
    let tokens = StudioThemeTokens::for_theme(theme_id);

    let mut lane_cmds = Vec::with_capacity(512);
    let lane_rect = Rect::new(0.0, 0.0, layout.lane_size.x, layout.lane_size.y);
    let lane_stats = ArticulationLaneCanvasView::render_with_stats(
        &mut lane_cmds,
        lane_rect,
        tokens,
        &state.lane_state,
    );

    let mut matrix_state = state.matrix_state.clone();
    matrix_state.theme_id = theme_id;
    let (matrix_cmds, matrix_stats) = build_expression_map_matrix_draw_commands(
        &matrix_state,
        layout.matrix_size.x,
        layout.matrix_size.y,
    );

    let total_est = 4 + lane_stats.total_primitives + matrix_stats.total_primitives;
    let header_cmds = build_studio_header_commands(state, layout.header_size, total_est);
    let header_primitives = header_cmds.len();
    let total_primitives =
        header_primitives + lane_stats.total_primitives + matrix_stats.total_primitives;

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_size.x))
        .height(Dim::px(layout.root_size.y))
        .gap(STUDIO_SPLIT_GAP_PX)
        .fill(Token::SURFACE_SUNKEN.raw());

    view.container(KEY_EXPRESSION_MAP_STUDIO_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_EXPRESSION_MAP_STUDIO_HEADER,
            Some(layout.header_size),
            header_cmds,
        );
        root.declare_semantic(
            KEY_EXPRESSION_MAP_STUDIO_HEADER,
            Role::Region,
            COPY_STUDIO_ACC_HEADER_ZH,
        );

        let body_desc = RawNodeDesc::container()
            .column()
            .width(Dim::px(layout.root_size.x))
            .height(Dim::px(
                layout.lane_size.y + STUDIO_SPLIT_GAP_PX + layout.matrix_size.y,
            ))
            .gap(STUDIO_SPLIT_GAP_PX);

        root.container(KEY_EXPRESSION_MAP_STUDIO_BODY, body_desc, |body| {
            body.canvas_draw_list(
                KEY_ARTICULATION_LANE_CANVAS,
                Some(layout.lane_size),
                lane_cmds,
            );
            body.canvas_draw_list(
                KEY_EXPMAP_MATRIX_CANVAS,
                Some(layout.matrix_size),
                matrix_cmds,
            );
        });
    });

    view.declare_semantic(
        KEY_EXPRESSION_MAP_STUDIO_ROOT,
        Role::Region,
        COPY_STUDIO_ACC_ROOT_ZH,
    );

    ExpressionMapStudioRenderStats {
        header_primitives,
        lane_stats,
        matrix_stats,
        total_primitives,
    }
}
