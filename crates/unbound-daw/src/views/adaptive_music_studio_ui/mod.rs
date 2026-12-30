use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_daw_core::adaptive_music_model::AdaptiveMusicDocument;
use unbound_daw_core::adaptive_music_studio_bridge::default_adaptive_music_showcase_document;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::bridge::adaptive_music_bridge::{
    AdaptiveMusicTelemetrySnapshot, feed_adaptive_telemetry_to_views,
    sync_adaptive_views_from_document,
};
use crate::views::adaptive_music_graph_ui::{
    ADAPTIVE_GRAPH_UI_MAX_PRIMITIVES, AdaptiveGraphColors, AdaptiveMusicGraphRenderStats,
    AdaptiveMusicGraphUiState, KEY_ADAPTIVE_GRAPH_CANVAS,
    build_adaptive_music_graph_commands_with_stats,
};
use crate::views::rtpc_transition_panel_ui::{
    ADAPTIVE_STUDIO_COMBINED_MAX_PRIMITIVES, KEY_RTPC_PANEL_CANVAS, RTPC_PANEL_UI_MAX_PRIMITIVES,
    RtpcPanelRenderStats, RtpcTransitionPanelState, RtpcTransitionPanelView,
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

pub const KEY_ADAPTIVE_MUSIC_STUDIO_ROOT: u64 = studio_key("daw_adaptive_music_studio_root");
pub const KEY_ADAPTIVE_MUSIC_STUDIO_HEADER: u64 = studio_key("daw_adaptive_music_studio_header");
pub const KEY_ADAPTIVE_MUSIC_STUDIO_BODY: u64 = studio_key("daw_adaptive_music_studio_body");

pub const ADAPTIVE_MUSIC_STUDIO_TARGET_BUDGET: usize = 2350;
pub const ADAPTIVE_MUSIC_STUDIO_HARD_CEILING: usize = ADAPTIVE_STUDIO_COMBINED_MAX_PRIMITIVES;

pub const COPY_STUDIO_TITLE_ZH: &str = "游戏交互动态音乐工作台";
pub const COPY_STUDIO_SUBTITLE_ZH: &str = "水平重编排拓扑 · 垂直混音分层 · 动态参数与提示音仿真";
pub const COPY_STUDIO_ACC_ROOT_ZH: &str = "游戏交互动态音乐工作台主工作区";
pub const COPY_STUDIO_ACC_HEADER_ZH: &str = "游戏交互动态音乐状态与图元顶栏";

const STUDIO_HEADER_HEIGHT_PX: f32 = 44.0;
const STUDIO_SPLIT_GAP_PX: f32 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AdaptiveMusicStudioSplitLayout {
    pub root_size: Vec2,
    pub header_size: Vec2,
    pub graph_size: Vec2,
    pub panel_size: Vec2,
}

impl AdaptiveMusicStudioSplitLayout {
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
        let graph_w = ((width - STUDIO_SPLIT_GAP_PX) * 0.56).round().max(680.0);
        let panel_w = (width - graph_w - STUDIO_SPLIT_GAP_PX).max(520.0);
        Self {
            root_size: Vec2::new(width, height),
            header_size: Vec2::new(width, STUDIO_HEADER_HEIGHT_PX),
            graph_size: Vec2::new(graph_w, body_h),
            panel_size: Vec2::new(panel_w, body_h),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdaptiveMusicStudioRenderStats {
    pub header_primitives: usize,
    pub graph_stats: AdaptiveMusicGraphRenderStats,
    pub panel_stats: RtpcPanelRenderStats,
    pub total_primitives: usize,
}

#[derive(Debug, Clone)]
pub struct AdaptiveMusicStudioWorkspaceState {
    pub theme_id: DawThemeId,
    pub document: Option<AdaptiveMusicDocument>,
    pub graph_state: AdaptiveMusicGraphUiState,
    pub panel_state: RtpcTransitionPanelState,
}

impl Default for AdaptiveMusicStudioWorkspaceState {
    fn default() -> Self {
        Self::showcase_for_theme(DawThemeId::Dark)
    }
}

impl AdaptiveMusicStudioWorkspaceState {
    #[must_use]
    pub fn showcase_for_theme(theme_id: DawThemeId) -> Self {
        let document = default_adaptive_music_showcase_document().ok();
        let mut graph_state = AdaptiveMusicGraphUiState::demo_showcase(theme_id);
        let mut panel_state = RtpcTransitionPanelState::demo_full_load(theme_id);

        if let Some(doc) = &document {
            sync_adaptive_views_from_document(doc, &mut graph_state, &mut panel_state);
        }

        let snap = AdaptiveMusicTelemetrySnapshot {
            active_segment_id: 0,
            pending_dest_segment_id: 2,
            is_crossfading: true,
            crossfade_progress_norm: 0.42,
            playhead_in_segment_samples: 1_536,
            active_stinger_count: 1,
            stinger_duck_gain_db: -6.0,
            layer_rms_linear: [
                0.78, 0.64, 0.72, 0.56, 0.48, 0.61, 0.38, 0.44, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
                0.0,
            ],
            master_peak_l: 0.82,
            master_peak_r: 0.79,
        };
        feed_adaptive_telemetry_to_views(&snap, &mut graph_state, &mut panel_state);

        Self {
            theme_id,
            document,
            graph_state,
            panel_state,
        }
    }

    pub fn set_theme(&mut self, theme_id: DawThemeId) {
        self.theme_id = theme_id;
        self.graph_state.theme_id = theme_id;
        self.panel_state.theme_id = theme_id;
    }
}

fn build_header_commands(
    state: &AdaptiveMusicStudioWorkspaceState,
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
    let summary = format!(
        "{} · 图元 {}/{}",
        state.panel_state.status_summary_zh,
        total_primitives_hint,
        ADAPTIVE_MUSIC_STUDIO_TARGET_BUDGET,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new((header_size.x - 520.0).max(740.0), 14.0, 504.0, 18.0),
        summary,
        12.0,
        Draw2dColor::Token(Token::ACCENT),
    ));
    cmds
}

#[must_use]
pub fn measure_adaptive_music_studio_render_stats(
    state: &AdaptiveMusicStudioWorkspaceState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> AdaptiveMusicStudioRenderStats {
    let layout = AdaptiveMusicStudioSplitLayout::compute(viewport_size);
    let theme = StudioThemeTokens::for_theme(theme_id);

    let (mut graph_cmds, mut graph_stats) = build_adaptive_music_graph_commands_with_stats(
        &state.graph_state,
        layout.graph_size,
        theme_id,
    );
    let graph_cap = ADAPTIVE_GRAPH_UI_MAX_PRIMITIVES.min(1350);
    if graph_cmds.len() > graph_cap {
        graph_cmds.truncate(graph_cap);
        graph_stats.total_primitives = graph_cmds.len();
    }

    let panel_rect = Rect::new(0.0, 0.0, layout.panel_size.x, layout.panel_size.y);
    let mut panel_cmds = Vec::with_capacity(512);
    let mut panel_stats = RtpcTransitionPanelView::render_with_stats(
        &mut panel_cmds,
        panel_rect,
        theme,
        &state.panel_state,
    );
    let header_primitives = 4_usize;
    let panel_cap = RTPC_PANEL_UI_MAX_PRIMITIVES.min(
        ADAPTIVE_MUSIC_STUDIO_TARGET_BUDGET
            .saturating_sub(header_primitives)
            .saturating_sub(graph_stats.total_primitives),
    );
    if panel_cmds.len() > panel_cap {
        panel_cmds.truncate(panel_cap);
        panel_stats.total_primitives = panel_cmds.len();
    }

    let header_cmds = build_header_commands(
        state,
        layout.header_size,
        header_primitives + graph_stats.total_primitives + panel_stats.total_primitives,
    );
    let header_primitives = header_cmds.len();
    let total_primitives =
        header_primitives + graph_stats.total_primitives + panel_stats.total_primitives;

    AdaptiveMusicStudioRenderStats {
        header_primitives,
        graph_stats,
        panel_stats,
        total_primitives,
    }
}

pub fn build_adaptive_music_studio_view(
    state: &AdaptiveMusicStudioWorkspaceState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> AdaptiveMusicStudioRenderStats {
    let layout = AdaptiveMusicStudioSplitLayout::compute(viewport_size);
    let theme_id = state.theme_id;
    let theme = StudioThemeTokens::for_theme(theme_id);

    let (mut graph_cmds, mut graph_stats) = build_adaptive_music_graph_commands_with_stats(
        &state.graph_state,
        layout.graph_size,
        theme_id,
    );
    let graph_cap = ADAPTIVE_GRAPH_UI_MAX_PRIMITIVES.min(1350);
    if graph_cmds.len() > graph_cap {
        graph_cmds.truncate(graph_cap);
        graph_stats.total_primitives = graph_cmds.len();
    }

    let panel_rect = Rect::new(0.0, 0.0, layout.panel_size.x, layout.panel_size.y);
    let mut panel_cmds = Vec::with_capacity(512);
    let mut panel_stats = RtpcTransitionPanelView::render_with_stats(
        &mut panel_cmds,
        panel_rect,
        theme,
        &state.panel_state,
    );
    let header_primitives = 4_usize;
    let panel_cap = RTPC_PANEL_UI_MAX_PRIMITIVES.min(
        ADAPTIVE_MUSIC_STUDIO_TARGET_BUDGET
            .saturating_sub(header_primitives)
            .saturating_sub(graph_stats.total_primitives),
    );
    if panel_cmds.len() > panel_cap {
        panel_cmds.truncate(panel_cap);
        panel_stats.total_primitives = panel_cmds.len();
    }

    let header_cmds = build_header_commands(
        state,
        layout.header_size,
        header_primitives + graph_stats.total_primitives + panel_stats.total_primitives,
    );
    let header_primitives = header_cmds.len();
    let total_primitives =
        header_primitives + graph_stats.total_primitives + panel_stats.total_primitives;

    let root_bg = AdaptiveGraphColors::for_theme(theme_id)
        .canvas_bg
        .to_rgba_array();
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_size.x))
        .height(Dim::px(layout.root_size.y))
        .fill_rgba(root_bg);

    view.container(KEY_ADAPTIVE_MUSIC_STUDIO_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_ADAPTIVE_MUSIC_STUDIO_HEADER,
            Some(layout.header_size),
            header_cmds,
        );
        let body_desc = RawNodeDesc::container()
            .row()
            .width(Dim::px(layout.root_size.x))
            .height(Dim::px(layout.graph_size.y))
            .gap(STUDIO_SPLIT_GAP_PX)
            .fill_rgba(root_bg);
        root.container(KEY_ADAPTIVE_MUSIC_STUDIO_BODY, body_desc, |body| {
            body.canvas_draw_list(
                KEY_ADAPTIVE_GRAPH_CANVAS,
                Some(layout.graph_size),
                graph_cmds,
            );
            body.canvas_draw_list(KEY_RTPC_PANEL_CANVAS, Some(layout.panel_size), panel_cmds);
        });
        root.declare_semantic(
            KEY_ADAPTIVE_MUSIC_STUDIO_ROOT,
            Role::Group,
            COPY_STUDIO_ACC_ROOT_ZH,
        );
        root.declare_semantic(
            KEY_ADAPTIVE_MUSIC_STUDIO_HEADER,
            Role::Group,
            COPY_STUDIO_ACC_HEADER_ZH,
        );
    });

    AdaptiveMusicStudioRenderStats {
        header_primitives,
        graph_stats,
        panel_stats,
        total_primitives,
    }
}
