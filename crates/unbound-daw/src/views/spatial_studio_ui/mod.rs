use unbound_app::prelude::{BadgeDesc, Dim, RawNodeDesc, Role, TextStyle};
use unbound_app::{Edges, ViewBuilder};
use unbound_daw_core::spatial_bed_model::{BedLayoutKind, SpatialStudioProjectState};
use unbound_daw_core::spatial_studio_bridge::build_showcase_spatial_studio_state;
use unbound_ui::math::{Rect, Vec2};

use crate::bridge::spatial_studio_bridge::sync_views_from_spatial_project_state;
use crate::views::spatial_dome_ui::{
    KEY_SPATIAL_DOME_CANVAS, KEY_SPATIAL_DOME_ROOT, SPATIAL_DOME_MAX_PRIMITIVES,
    SpatialDomeRenderStats, SpatialDomeUiState, SpatialDomeView, build_spatial_dome_view,
};
use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};
use crate::views::surround_matrix_ui::binaural_panel::build_binaural_panel_draw_commands;
use crate::views::surround_matrix_ui::lfe_panel::build_lfe_panel_draw_commands;
use crate::views::surround_matrix_ui::speaker_matrix::build_speaker_matrix_draw_commands;
use crate::views::surround_matrix_ui::{
    KEY_SURROUND_BINAURAL_CANVAS, KEY_SURROUND_LFE_CANVAS, KEY_SURROUND_SPEAKER_CANVAS,
    SURROUND_MATRIX_MAX_PRIMITIVES, SurroundMatrixColors, SurroundMatrixRenderStats,
    SurroundMatrixState,
};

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

pub const KEY_SPATIAL_STUDIO_ROOT: u64 = studio_key("daw_spatial_studio_root");
pub const KEY_SPATIAL_STUDIO_HEADER: u64 = studio_key("daw_spatial_studio_header");
pub const KEY_SPATIAL_STUDIO_BODY: u64 = studio_key("daw_spatial_studio_body");
pub const KEY_SPATIAL_STUDIO_RIGHT_COL: u64 = studio_key("daw_spatial_studio_right_col");

pub const SPATIAL_STUDIO_COMBINED_MAX_PRIMITIVES: usize = 2350;
pub const SPATIAL_STUDIO_HARD_CEILING_PRIMITIVES: usize = 2400;

pub const COPY_SPATIAL_STUDIO_TITLE: &str = "全景声工作台";
pub const COPY_SPATIAL_STUDIO_SUBTITLE: &str =
    "全景声床拓扑 · 三维穹顶声像轨迹 · 扬声器矩阵与双耳监听";
pub const COPY_SPATIAL_STUDIO_ACC_ROOT: &str = "全景声空间音频复合工作台";
pub const COPY_SPATIAL_STUDIO_ACC_HEADER: &str = "全景声工作台状态顶栏";
pub const COPY_SPATIAL_STUDIO_ACC_BODY: &str = "三维声像穹顶与扬声器监听双栏区";
pub const COPY_SPATIAL_STUDIO_ACC_RIGHT: &str = "扬声器矩阵、双耳监听与低音管理区";
pub const COPY_SPATIAL_STUDIO_BADGE_LAYOUT: &str = "7.1.4 全景声床";
pub const COPY_SPATIAL_STUDIO_BADGE_MONITOR: &str = "解析双耳监听";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_SPATIAL_STUDIO_TITLE,
    COPY_SPATIAL_STUDIO_SUBTITLE,
    COPY_SPATIAL_STUDIO_ACC_ROOT,
    COPY_SPATIAL_STUDIO_ACC_HEADER,
    COPY_SPATIAL_STUDIO_ACC_BODY,
    COPY_SPATIAL_STUDIO_ACC_RIGHT,
    COPY_SPATIAL_STUDIO_BADGE_LAYOUT,
    COPY_SPATIAL_STUDIO_BADGE_MONITOR,
];

const HEADER_HEIGHT_PX: f32 = 40.0;
const OUTER_PAD_PX: f32 = 8.0;
const SPLIT_GAP_PX: f32 = 8.0;
const LFE_HEIGHT_PX: f32 = 88.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialStudioSplitLayout {
    pub root_size: Vec2,
    pub left_dome_size: Vec2,
    pub right_col_size: Vec2,
    pub speaker_size: Vec2,
    pub binaural_size: Vec2,
    pub lfe_size: Vec2,
}

impl SpatialStudioSplitLayout {
    #[must_use]
    pub fn compute(viewport_size: Vec2) -> Self {
        let width = if viewport_size.x.is_finite() {
            viewport_size.x.max(1280.0)
        } else {
            1680.0
        };
        let height = if viewport_size.y.is_finite() {
            viewport_size.y.max(680.0)
        } else {
            760.0
        };
        let inner_w = (width - OUTER_PAD_PX * 2.0).max(1264.0);
        let body_h = (height - OUTER_PAD_PX * 2.0 - HEADER_HEIGHT_PX - SPLIT_GAP_PX).max(580.0);
        let left_w = ((inner_w - SPLIT_GAP_PX) * 0.60).floor().max(640.0);
        let right_w = (inner_w - SPLIT_GAP_PX - left_w).max(480.0);
        let upper_h = (body_h - LFE_HEIGHT_PX - SPLIT_GAP_PX * 2.0).max(420.0);
        let speaker_h = (upper_h * 0.54).floor().max(220.0);
        let binaural_h = (upper_h - speaker_h).max(200.0);

        Self {
            root_size: Vec2::new(width, height),
            left_dome_size: Vec2::new(left_w, body_h),
            right_col_size: Vec2::new(right_w, body_h),
            speaker_size: Vec2::new(right_w, speaker_h),
            binaural_size: Vec2::new(right_w, binaural_h),
            lfe_size: Vec2::new(right_w, LFE_HEIGHT_PX),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpatialStudioRenderStats {
    pub dome_stats: SpatialDomeRenderStats,
    pub matrix_stats: SurroundMatrixRenderStats,
    pub total_primitives: usize,
}

#[derive(Debug, Clone)]
pub struct SpatialStudioWorkspaceState {
    pub theme_id: DawThemeId,
    pub core_state: SpatialStudioProjectState,
    pub dome_state: SpatialDomeUiState,
    pub matrix_state: SurroundMatrixState,
}

impl Default for SpatialStudioWorkspaceState {
    fn default() -> Self {
        Self::showcase_for_theme(DawThemeId::Dark)
    }
}

impl SpatialStudioWorkspaceState {
    #[must_use]
    pub fn showcase_for_theme(theme_id: DawThemeId) -> Self {
        let core_state = build_showcase_spatial_studio_state(BedLayoutKind::Atmos714);
        let mut dome_state = SpatialDomeUiState::default_demo();
        let mut matrix_state = SurroundMatrixState::default_demo(theme_id);
        sync_views_from_spatial_project_state(&core_state, &mut dome_state, &mut matrix_state);
        Self {
            theme_id,
            core_state,
            dome_state,
            matrix_state,
        }
    }

    #[must_use]
    pub fn full_load_for_theme(theme_id: DawThemeId) -> Self {
        let core_state = build_showcase_spatial_studio_state(BedLayoutKind::Atmos714);
        let dome_state = SpatialDomeUiState::full_load_demo();
        let matrix_state = SurroundMatrixState::default_demo(theme_id);
        Self {
            theme_id,
            core_state,
            dome_state,
            matrix_state,
        }
    }

    pub fn set_theme(&mut self, theme_id: DawThemeId) {
        self.theme_id = theme_id;
        self.matrix_state.theme_id = theme_id;
    }
}

#[must_use]
pub fn measure_spatial_studio_render_stats(
    state: &SpatialStudioWorkspaceState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> SpatialStudioRenderStats {
    let layout = SpatialStudioSplitLayout::compute(viewport_size);
    let tokens = StudioThemeTokens::for_theme(theme_id);
    let dome_rect = Rect::new(
        0.0,
        0.0,
        layout.left_dome_size.x.max(640.0),
        layout.left_dome_size.y.max(480.0),
    );
    let mut dome_cmds = Vec::with_capacity(512);
    let dome_stats =
        SpatialDomeView::render_with_stats(&mut dome_cmds, dome_rect, tokens, &state.dome_state);

    let mut matrix_view_state = state.matrix_state.clone();
    matrix_view_state.theme_id = theme_id;
    let speaker_count = build_speaker_matrix_draw_commands(
        &matrix_view_state,
        layout.speaker_size.x,
        layout.speaker_size.y,
    )
    .len();
    let binaural_count = build_binaural_panel_draw_commands(
        &matrix_view_state,
        layout.binaural_size.x,
        layout.binaural_size.y,
    )
    .len();
    let lfe_count =
        build_lfe_panel_draw_commands(&matrix_view_state, layout.lfe_size.x, layout.lfe_size.y)
            .len();
    let matrix_total = speaker_count + binaural_count + lfe_count;
    let matrix_stats = SurroundMatrixRenderStats {
        speaker_matrix_primitives: speaker_count,
        binaural_panel_primitives: binaural_count,
        lfe_panel_primitives: lfe_count,
        total_primitives: matrix_total,
    };

    SpatialStudioRenderStats {
        dome_stats,
        matrix_stats,
        total_primitives: dome_stats.total_primitives + matrix_stats.total_primitives,
    }
}

pub fn build_spatial_studio_view(
    state: &SpatialStudioWorkspaceState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> SpatialStudioRenderStats {
    let layout = SpatialStudioSplitLayout::compute(viewport_size);
    let tokens = StudioThemeTokens::for_theme(state.theme_id);
    let colors = SurroundMatrixColors::for_theme(state.theme_id);

    let mut matrix_view_state = state.matrix_state.clone();
    matrix_view_state.theme_id = state.theme_id;

    let speaker_cmds = build_speaker_matrix_draw_commands(
        &matrix_view_state,
        layout.speaker_size.x,
        layout.speaker_size.y,
    );
    let binaural_cmds = build_binaural_panel_draw_commands(
        &matrix_view_state,
        layout.binaural_size.x,
        layout.binaural_size.y,
    );
    let lfe_cmds =
        build_lfe_panel_draw_commands(&matrix_view_state, layout.lfe_size.x, layout.lfe_size.y);

    let matrix_stats = SurroundMatrixRenderStats {
        speaker_matrix_primitives: speaker_cmds.len(),
        binaural_panel_primitives: binaural_cmds.len(),
        lfe_panel_primitives: lfe_cmds.len(),
        total_primitives: speaker_cmds.len() + binaural_cmds.len() + lfe_cmds.len(),
    };

    let mut dome_stats = SpatialDomeRenderStats {
        total_primitives: 0,
        dome_grid_and_anchors_primitives: 0,
        objects_and_drops_primitives: 0,
        trajectory_and_timeline_primitives: 0,
    };

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_size.x))
        .height(Dim::px(layout.root_size.y))
        .fill_rgba(colors.panel_bg.to_rgba_array())
        .padding(Edges::ltrb(
            OUTER_PAD_PX,
            OUTER_PAD_PX,
            OUTER_PAD_PX,
            OUTER_PAD_PX,
        ))
        .gap(SPLIT_GAP_PX);

    view.container(KEY_SPATIAL_STUDIO_ROOT, root_desc, |root| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .height(Dim::px(HEADER_HEIGHT_PX))
            .fill_rgba(colors.card_bg.to_rgba_array())
            .padding(Edges::ltrb(12.0, 6.0, 12.0, 6.0))
            .gap(10.0);

        root.container(KEY_SPATIAL_STUDIO_HEADER, header_desc, |header| {
            header.text(
                studio_key("daw_spatial_studio_title"),
                COPY_SPATIAL_STUDIO_TITLE,
                TextStyle::sized(15.0),
            );
            header.text(
                studio_key("daw_spatial_studio_subtitle"),
                COPY_SPATIAL_STUDIO_SUBTITLE,
                TextStyle::sized(10.5),
            );
            header.badge(
                studio_key("daw_spatial_studio_badge_layout"),
                BadgeDesc::label(COPY_SPATIAL_STUDIO_BADGE_LAYOUT),
            );
            header.badge(
                studio_key("daw_spatial_studio_badge_monitor"),
                BadgeDesc::label(COPY_SPATIAL_STUDIO_BADGE_MONITOR),
            );
            header.badge(
                studio_key("daw_spatial_studio_badge_theme"),
                BadgeDesc::label(state.theme_id.display_name()),
            );
        });
        root.declare_semantic(
            KEY_SPATIAL_STUDIO_HEADER,
            Role::Group,
            COPY_SPATIAL_STUDIO_ACC_HEADER,
        );

        let body_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .height(Dim::px(layout.left_dome_size.y))
            .gap(SPLIT_GAP_PX);

        root.container(KEY_SPATIAL_STUDIO_BODY, body_desc, |body| {
            dome_stats = build_spatial_dome_view(
                tokens,
                &state.dome_state,
                layout.left_dome_size.x,
                layout.left_dome_size.y,
                body,
            );

            let right_col_desc = RawNodeDesc::container()
                .column()
                .width(Dim::px(layout.right_col_size.x))
                .height(Dim::px(layout.right_col_size.y))
                .gap(SPLIT_GAP_PX);

            body.container(KEY_SPATIAL_STUDIO_RIGHT_COL, right_col_desc, |right| {
                right.canvas_draw_list(
                    KEY_SURROUND_SPEAKER_CANVAS,
                    Some(layout.speaker_size),
                    speaker_cmds,
                );
                right.canvas_draw_list(
                    KEY_SURROUND_BINAURAL_CANVAS,
                    Some(layout.binaural_size),
                    binaural_cmds,
                );
                right.canvas_draw_list(KEY_SURROUND_LFE_CANVAS, Some(layout.lfe_size), lfe_cmds);
            });
            body.declare_semantic(
                KEY_SPATIAL_STUDIO_RIGHT_COL,
                Role::Group,
                COPY_SPATIAL_STUDIO_ACC_RIGHT,
            );
        });
        root.declare_semantic(
            KEY_SPATIAL_STUDIO_BODY,
            Role::Group,
            COPY_SPATIAL_STUDIO_ACC_BODY,
        );
        root.declare_semantic(
            KEY_SPATIAL_STUDIO_ROOT,
            Role::Group,
            COPY_SPATIAL_STUDIO_ACC_ROOT,
        );
    });

    let _ = (
        KEY_SPATIAL_DOME_ROOT,
        KEY_SPATIAL_DOME_CANVAS,
        SPATIAL_DOME_MAX_PRIMITIVES,
        SURROUND_MATRIX_MAX_PRIMITIVES,
    );

    SpatialStudioRenderStats {
        dome_stats,
        matrix_stats,
        total_primitives: dome_stats.total_primitives + matrix_stats.total_primitives,
    }
}
