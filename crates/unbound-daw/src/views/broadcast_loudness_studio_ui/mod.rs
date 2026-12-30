use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_daw_core::broadcast_loudness_spec::BroadcastLoudnessConfig;
use unbound_daw_core::broadcast_loudness_studio_bridge::showcase_broadcast_loudness_config;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::bridge::broadcast_loudness_studio_bridge::sync_views_from_core_config;
use crate::views::delivery_qc_checklist_ui::{
    DELIVERY_QC_MAX_PRIMITIVES, DeliveryQcChecklistState, DeliveryQcChecklistView,
    DeliveryQcRenderStats, KEY_DELIVERY_QC_CANVAS,
};
use crate::views::loudness_radar_canvas_ui::{
    KEY_LOUDNESS_RADAR_CANVAS, LOUDNESS_RADAR_CANVAS_MAX_PRIMITIVES,
    LoudnessRadarCanvasRenderStats, LoudnessRadarCanvasState,
    build_loudness_radar_canvas_commands_with_stats,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub const BROADCAST_LOUDNESS_STUDIO_COMBINED_MAX_PRIMITIVES: usize = 2350;
pub const BROADCAST_LOUDNESS_STUDIO_HARD_CEILING_PRIMITIVES: usize = 2400;
pub const STUDIO_HEADER_HEIGHT_PX: f32 = 44.0;
pub const STUDIO_SPLIT_GAP_PX: f32 = 8.0;
pub const STUDIO_COLUMN_GAP_PX: f32 = 12.0;

pub const COPY_STUDIO_TITLE_ZH: &str = "广播响度与发行质检工作台";
pub const COPY_STUDIO_SUBTITLE_ZH: &str =
    "实时响度雷达监测 · 四倍真峰值砖墙限幅 · 九大平台合规矩阵与证书校验";
pub const COPY_STUDIO_ACC_ROOT_ZH: &str = "广播响度与发行质检复合工作区";
pub const COPY_STUDIO_ACC_HEADER_ZH: &str = "广播响度与发行质检顶部状态栏";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_STUDIO_TITLE_ZH,
    COPY_STUDIO_SUBTITLE_ZH,
    COPY_STUDIO_ACC_ROOT_ZH,
    COPY_STUDIO_ACC_HEADER_ZH,
];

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

pub const KEY_BROADCAST_LOUDNESS_STUDIO_ROOT: u64 =
    studio_key("daw_broadcast_loudness_studio_root");
pub const KEY_BROADCAST_LOUDNESS_STUDIO_HEADER: u64 =
    studio_key("daw_broadcast_loudness_studio_header");
pub const KEY_BROADCAST_LOUDNESS_STUDIO_BODY: u64 =
    studio_key("daw_broadcast_loudness_studio_body");

#[derive(Debug, Clone, PartialEq)]
pub struct BroadcastLoudnessStudioWorkspaceState {
    pub theme_id: DawThemeId,
    pub core_config: BroadcastLoudnessConfig,
    pub radar_state: LoudnessRadarCanvasState,
    pub checklist_state: DeliveryQcChecklistState,
}

impl Default for BroadcastLoudnessStudioWorkspaceState {
    fn default() -> Self {
        Self::showcase_for_theme(DawThemeId::Dark)
    }
}

impl BroadcastLoudnessStudioWorkspaceState {
    #[must_use]
    pub fn showcase_for_theme(theme_id: DawThemeId) -> Self {
        let core_config = showcase_broadcast_loudness_config();
        let mut radar_state = LoudnessRadarCanvasState::streaming_dynamic_showcase(theme_id);
        let mut checklist_state = DeliveryQcChecklistState::demo_full_load(theme_id);
        sync_views_from_core_config(&core_config, &mut radar_state, &mut checklist_state);
        radar_state.theme_id = theme_id;
        checklist_state.theme_id = theme_id;
        Self {
            theme_id,
            core_config,
            radar_state,
            checklist_state,
        }
    }

    #[must_use]
    pub fn broadcast_compliant_for_theme(theme_id: DawThemeId) -> Self {
        let mut core_config = showcase_broadcast_loudness_config();
        let mut radar_state = LoudnessRadarCanvasState::broadcast_compliant_showcase(theme_id);
        let mut checklist_state = DeliveryQcChecklistState::demo_broadcast_compliance(theme_id);
        core_config.limiter_ceiling_dbtp = -2.0;
        core_config.norm_audition_enabled = true;
        radar_state.theme_id = theme_id;
        checklist_state.theme_id = theme_id;
        Self {
            theme_id,
            core_config,
            radar_state,
            checklist_state,
        }
    }

    pub fn set_theme(&mut self, theme_id: DawThemeId) {
        self.theme_id = theme_id;
        self.radar_state.theme_id = theme_id;
        self.checklist_state.theme_id = theme_id;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BroadcastLoudnessStudioRenderStats {
    pub header_primitives: usize,
    pub radar_stats: LoudnessRadarCanvasRenderStats,
    pub checklist_stats: DeliveryQcRenderStats,
    pub total_primitives: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BroadcastLoudnessStudioSplitLayout {
    pub root_size: Vec2,
    pub header_size: Vec2,
    pub radar_size: Vec2,
    pub checklist_size: Vec2,
}

impl BroadcastLoudnessStudioSplitLayout {
    #[must_use]
    pub fn compute(viewport_size: Vec2) -> Self {
        let w = if viewport_size.x.is_finite() {
            viewport_size.x.max(1680.0)
        } else {
            1680.0
        };
        let h = if viewport_size.y.is_finite() {
            viewport_size.y.max(760.0)
        } else {
            760.0
        };
        let body_h = (h - STUDIO_HEADER_HEIGHT_PX - STUDIO_SPLIT_GAP_PX).max(700.0);
        let avail_w = (w - STUDIO_COLUMN_GAP_PX).max(1620.0);
        let radar_w = (avail_w * 0.585).round().max(960.0);
        let checklist_w = (avail_w - radar_w).max(660.0);
        let total_w = radar_w + STUDIO_COLUMN_GAP_PX + checklist_w;
        let total_h = STUDIO_HEADER_HEIGHT_PX + STUDIO_SPLIT_GAP_PX + body_h;
        Self {
            root_size: Vec2::new(total_w, total_h),
            header_size: Vec2::new(total_w, STUDIO_HEADER_HEIGHT_PX),
            radar_size: Vec2::new(radar_w, body_h),
            checklist_size: Vec2::new(checklist_w, body_h),
        }
    }
}

fn build_studio_header_commands(
    state: &BroadcastLoudnessStudioWorkspaceState,
    header_size: Vec2,
    total_primitives_hint: usize,
) -> Vec<Draw2dCommand> {
    let mut cmds = Vec::with_capacity(4);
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
        Rect::new(286.0, 14.0, 620.0, 18.0),
        COPY_STUDIO_SUBTITLE_ZH,
        12.0,
        Draw2dColor::Token(Token::TEXT_SECONDARY),
    ));
    let pass_count = state.checklist_state.pass_count();
    let warn_count = state.checklist_state.warning_count();
    let fail_count = state.checklist_state.fail_count();
    let summary = format!(
        "当前规范 {} · 合规 {pass_count}/9 · 警示 {warn_count} · 超限 {fail_count} · 图元 {total_primitives_hint}/{BROADCAST_LOUDNESS_STUDIO_COMBINED_MAX_PRIMITIVES}",
        state.core_config.primary_standard.display_name_zh()
    );
    cmds.push(Draw2dCommand::text(
        Rect::new((header_size.x - 560.0).max(920.0), 14.0, 544.0, 18.0),
        summary,
        12.0,
        Draw2dColor::Token(Token::ACCENT),
    ));
    cmds
}

#[must_use]
pub fn measure_broadcast_loudness_studio_render_stats(
    state: &BroadcastLoudnessStudioWorkspaceState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> BroadcastLoudnessStudioRenderStats {
    let layout = BroadcastLoudnessStudioSplitLayout::compute(viewport_size);
    let (_, radar_stats) = build_loudness_radar_canvas_commands_with_stats(
        &state.radar_state,
        layout.radar_size,
        theme_id,
    );
    let checklist_rect = Rect::new(0.0, 0.0, layout.checklist_size.x, layout.checklist_size.y);
    let mut checklist_cmds = Vec::with_capacity(512);
    let checklist_stats = DeliveryQcChecklistView::render_with_stats(
        &mut checklist_cmds,
        checklist_rect,
        StudioThemeTokens::for_theme(theme_id),
        &state.checklist_state,
    );
    let header_cmds = build_studio_header_commands(
        state,
        layout.header_size,
        radar_stats.total_primitives + checklist_stats.total_primitives + 4,
    );
    let header_primitives = header_cmds.len();
    let total_primitives =
        header_primitives + radar_stats.total_primitives + checklist_stats.total_primitives;

    debug_assert!(radar_stats.total_primitives <= LOUDNESS_RADAR_CANVAS_MAX_PRIMITIVES);
    debug_assert!(checklist_stats.total_primitives <= DELIVERY_QC_MAX_PRIMITIVES);
    debug_assert!(total_primitives <= BROADCAST_LOUDNESS_STUDIO_COMBINED_MAX_PRIMITIVES);
    debug_assert!(total_primitives <= BROADCAST_LOUDNESS_STUDIO_HARD_CEILING_PRIMITIVES);

    BroadcastLoudnessStudioRenderStats {
        header_primitives,
        radar_stats,
        checklist_stats,
        total_primitives,
    }
}

pub fn build_broadcast_loudness_studio_view(
    state: &BroadcastLoudnessStudioWorkspaceState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> BroadcastLoudnessStudioRenderStats {
    let layout = BroadcastLoudnessStudioSplitLayout::compute(viewport_size);
    let theme_id = state.theme_id;

    let (mut radar_cmds, mut radar_stats) = build_loudness_radar_canvas_commands_with_stats(
        &state.radar_state,
        layout.radar_size,
        theme_id,
    );
    let checklist_rect = Rect::new(0.0, 0.0, layout.checklist_size.x, layout.checklist_size.y);
    let mut checklist_cmds = Vec::with_capacity(512);
    let mut checklist_stats = DeliveryQcChecklistView::render_with_stats(
        &mut checklist_cmds,
        checklist_rect,
        StudioThemeTokens::for_theme(theme_id),
        &state.checklist_state,
    );

    let header_budget = 4usize;
    let max_body = BROADCAST_LOUDNESS_STUDIO_COMBINED_MAX_PRIMITIVES.saturating_sub(header_budget);
    if radar_cmds.len() + checklist_cmds.len() > max_body {
        let checklist_cap = checklist_cmds.len().min(DELIVERY_QC_MAX_PRIMITIVES);
        checklist_cmds.truncate(checklist_cap);
        let radar_cap = max_body.saturating_sub(checklist_cmds.len());
        radar_cmds.truncate(radar_cap);
        radar_stats.total_primitives = radar_cmds.len();
        checklist_stats.total_primitives = checklist_cmds.len();
    }

    let total_est = header_budget + radar_stats.total_primitives + checklist_stats.total_primitives;
    let header_cmds = build_studio_header_commands(state, layout.header_size, total_est);
    let header_primitives = header_cmds.len();
    let total_primitives =
        header_primitives + radar_stats.total_primitives + checklist_stats.total_primitives;

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_size.x))
        .height(Dim::px(layout.root_size.y))
        .gap(STUDIO_SPLIT_GAP_PX)
        .fill(Token::SURFACE_SUNKEN.raw());

    view.container(KEY_BROADCAST_LOUDNESS_STUDIO_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_BROADCAST_LOUDNESS_STUDIO_HEADER,
            Some(layout.header_size),
            header_cmds,
        );
        root.declare_semantic(
            KEY_BROADCAST_LOUDNESS_STUDIO_HEADER,
            Role::Region,
            COPY_STUDIO_ACC_HEADER_ZH,
        );

        let body_desc = RawNodeDesc::container()
            .row()
            .width(Dim::px(layout.root_size.x))
            .height(Dim::px(layout.radar_size.y))
            .gap(STUDIO_COLUMN_GAP_PX);

        root.container(KEY_BROADCAST_LOUDNESS_STUDIO_BODY, body_desc, |body| {
            body.canvas_draw_list(
                KEY_LOUDNESS_RADAR_CANVAS,
                Some(layout.radar_size),
                radar_cmds,
            );
            body.canvas_draw_list(
                KEY_DELIVERY_QC_CANVAS,
                Some(layout.checklist_size),
                checklist_cmds,
            );
        });
    });

    view.declare_semantic(
        KEY_BROADCAST_LOUDNESS_STUDIO_ROOT,
        Role::Region,
        COPY_STUDIO_ACC_ROOT_ZH,
    );

    BroadcastLoudnessStudioRenderStats {
        header_primitives,
        radar_stats,
        checklist_stats,
        total_primitives,
    }
}
