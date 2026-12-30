use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_daw_core::spatial_bed_model::SpatialStudioProjectState;
use unbound_daw_core::spatial_studio_bridge::showcase_spatial_studio_state;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::bridge::spatial_studio_bridge::sync_views_from_core_state;
use crate::views::spatial_dome_ui::{SpatialDomeUiState, SpatialDomeView};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};
use crate::views::surround_matrix_ui::binaural_panel::build_binaural_panel_draw_commands;
use crate::views::surround_matrix_ui::lfe_panel::build_lfe_panel_draw_commands;
use crate::views::surround_matrix_ui::speaker_matrix::build_speaker_matrix_draw_commands;
use crate::views::surround_matrix_ui::{BedLayoutMode, MonitorOutputMode, SurroundMatrixState};

pub const SPATIAL_STUDIO_COMBINED_MAX_PRIMITIVES: usize = 2350;
pub const SPATIAL_STUDIO_HARD_CEILING_PRIMITIVES: usize = 2400;
pub const STUDIO_HEADER_HEIGHT_PX: f32 = 44.0;
pub const STUDIO_SPLIT_GAP_PX: f32 = 8.0;
pub const STUDIO_COLUMN_GAP_PX: f32 = 12.0;

pub const COPY_STUDIO_TITLE_ZH: &str = "全景声与双耳监听工作台";
pub const COPY_STUDIO_SUBTITLE_ZH: &str =
    "三维穹顶声像仪 · 轨迹关键帧自动化 · 多声道扬声器矩阵 · 解析双耳监听与低频管理";
pub const COPY_STUDIO_ACC_ROOT_ZH: &str = "全景声与双耳监听复合工作区";
pub const COPY_STUDIO_ACC_HEADER_ZH: &str = "全景声与双耳监听顶部状态栏";
pub const COPY_STUDIO_ACC_DOME_ZH: &str = "三维穹顶声像仪与轨迹动画面板";
pub const COPY_STUDIO_ACC_MATRIX_ZH: &str = "扬声器矩阵与双耳低频管理面板";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_STUDIO_TITLE_ZH,
    COPY_STUDIO_SUBTITLE_ZH,
    COPY_STUDIO_ACC_ROOT_ZH,
    COPY_STUDIO_ACC_HEADER_ZH,
    COPY_STUDIO_ACC_DOME_ZH,
    COPY_STUDIO_ACC_MATRIX_ZH,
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

pub const KEY_SPATIAL_STUDIO_ROOT: u64 = studio_key("daw_spatial_studio_root");
pub const KEY_SPATIAL_STUDIO_HEADER: u64 = studio_key("daw_spatial_studio_header");
pub const KEY_SPATIAL_STUDIO_BODY: u64 = studio_key("daw_spatial_studio_body");
pub const KEY_SPATIAL_STUDIO_DOME_COL: u64 = studio_key("daw_spatial_studio_dome_col");
pub const KEY_SPATIAL_STUDIO_MATRIX_COL: u64 = studio_key("daw_spatial_studio_matrix_col");
pub const KEY_SPATIAL_STUDIO_DOME_CANVAS: u64 = studio_key("daw_spatial_studio_dome_canvas");
pub const KEY_SPATIAL_STUDIO_SPEAKER_CANVAS: u64 = studio_key("daw_spatial_studio_speaker_canvas");
pub const KEY_SPATIAL_STUDIO_BINAURAL_CANVAS: u64 =
    studio_key("daw_spatial_studio_binaural_canvas");
pub const KEY_SPATIAL_STUDIO_LFE_CANVAS: u64 = studio_key("daw_spatial_studio_lfe_canvas");

#[derive(Debug, Clone, PartialEq)]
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
        let core_state = showcase_spatial_studio_state();
        let mut dome_state = SpatialDomeUiState::default_demo();
        let mut matrix_state = SurroundMatrixState::default_demo(theme_id);
        sync_views_from_core_state(&core_state, &mut dome_state, &mut matrix_state);
        matrix_state.theme_id = theme_id;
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpatialStudioRenderStats {
    pub header_primitives: usize,
    pub dome_primitives: usize,
    pub matrix_primitives: usize,
    pub total_primitives: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialStudioSplitLayout {
    pub root_size: Vec2,
    pub header_size: Vec2,
    pub dome_size: Vec2,
    pub matrix_col_size: Vec2,
    pub speaker_size: Vec2,
    pub binaural_size: Vec2,
    pub lfe_size: Vec2,
}

impl SpatialStudioSplitLayout {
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
        let avail_w = (w - STUDIO_COLUMN_GAP_PX).max(1640.0);
        let dome_w = (avail_w * 0.60).round().max(960.0);
        let matrix_w = (avail_w - dome_w).max(660.0);
        let total_w = dome_w + STUDIO_COLUMN_GAP_PX + matrix_w;
        let total_h = STUDIO_HEADER_HEIGHT_PX + STUDIO_SPLIT_GAP_PX + body_h;

        let lfe_h = 92.0;
        let rem_h = (body_h - lfe_h - STUDIO_SPLIT_GAP_PX * 2.0).max(520.0);
        let speaker_h = (rem_h * 0.52).round();
        let binaural_h = (rem_h - speaker_h).max(240.0);

        Self {
            root_size: Vec2::new(total_w, total_h),
            header_size: Vec2::new(total_w, STUDIO_HEADER_HEIGHT_PX),
            dome_size: Vec2::new(dome_w, body_h),
            matrix_col_size: Vec2::new(matrix_w, body_h),
            speaker_size: Vec2::new(matrix_w, speaker_h),
            binaural_size: Vec2::new(matrix_w, binaural_h),
            lfe_size: Vec2::new(matrix_w, lfe_h),
        }
    }
}

const fn layout_label_zh(layout: BedLayoutMode) -> &'static str {
    match layout {
        BedLayoutMode::Stereo20 => "立体声 2.0",
        BedLayoutMode::Surround51 => "环绕声 5.1",
        BedLayoutMode::Atmos714 => "全景声 7.1.4",
    }
}

const fn monitor_label_zh(mode: MonitorOutputMode) -> &'static str {
    match mode {
        MonitorOutputMode::BinauralHrtf => "双耳空间监听",
        MonitorOutputMode::DownmixReference => "立体声参考下混",
    }
}

fn build_studio_header_commands(
    state: &SpatialStudioWorkspaceState,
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
        Rect::new(284.0, 14.0, 620.0, 18.0),
        COPY_STUDIO_SUBTITLE_ZH,
        12.0,
        Draw2dColor::Token(Token::TEXT_SECONDARY),
    ));
    let summary = format!(
        "布局 {} · 监听 {} · 对象 {} 个 · 图元 {total_primitives_hint}/{SPATIAL_STUDIO_COMBINED_MAX_PRIMITIVES}",
        layout_label_zh(state.matrix_state.bed_layout),
        monitor_label_zh(state.matrix_state.binaural.monitor_mode),
        state.dome_state.objects.len(),
    );
    cmds.push(Draw2dCommand::text(
        Rect::new((header_size.x - 560.0).max(920.0), 14.0, 544.0, 18.0),
        summary,
        12.0,
        Draw2dColor::Token(Token::ACCENT),
    ));
    cmds
}

struct PanelCommandBundle {
    dome_cmds: Vec<Draw2dCommand>,
    speaker_cmds: Vec<Draw2dCommand>,
    binaural_cmds: Vec<Draw2dCommand>,
    lfe_cmds: Vec<Draw2dCommand>,
    stats: SpatialStudioRenderStats,
}

fn build_panel_command_bundle(
    state: &SpatialStudioWorkspaceState,
    layout: &SpatialStudioSplitLayout,
    theme_id: DawThemeId,
) -> PanelCommandBundle {
    let tokens = StudioThemeTokens::for_theme(theme_id);
    let mut dome_cmds = Vec::with_capacity(512);
    let dome_rect = Rect::new(0.0, 0.0, layout.dome_size.x, layout.dome_size.y);
    let dome_stats =
        SpatialDomeView::render_with_stats(&mut dome_cmds, dome_rect, tokens, &state.dome_state);

    let mut matrix_state = state.matrix_state.clone();
    matrix_state.theme_id = theme_id;
    let speaker_cmds = build_speaker_matrix_draw_commands(
        &matrix_state,
        layout.speaker_size.x,
        layout.speaker_size.y,
    );
    let binaural_cmds = build_binaural_panel_draw_commands(
        &matrix_state,
        layout.binaural_size.x,
        layout.binaural_size.y,
    );
    let lfe_cmds =
        build_lfe_panel_draw_commands(&matrix_state, layout.lfe_size.x, layout.lfe_size.y);

    let header_primitives = 4;
    let dome_primitives = dome_stats.total_primitives;
    let matrix_primitives = speaker_cmds.len() + binaural_cmds.len() + lfe_cmds.len();
    let total_primitives = header_primitives + dome_primitives + matrix_primitives;

    PanelCommandBundle {
        dome_cmds,
        speaker_cmds,
        binaural_cmds,
        lfe_cmds,
        stats: SpatialStudioRenderStats {
            header_primitives,
            dome_primitives,
            matrix_primitives,
            total_primitives,
        },
    }
}

#[must_use]
pub fn measure_spatial_studio_render_stats(
    state: &SpatialStudioWorkspaceState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> SpatialStudioRenderStats {
    let layout = SpatialStudioSplitLayout::compute(viewport_size);
    build_panel_command_bundle(state, &layout, theme_id).stats
}

pub fn build_spatial_studio_view(
    state: &SpatialStudioWorkspaceState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> SpatialStudioRenderStats {
    let layout = SpatialStudioSplitLayout::compute(viewport_size);
    let bundle = build_panel_command_bundle(state, &layout, state.theme_id);
    let header_cmds =
        build_studio_header_commands(state, layout.header_size, bundle.stats.total_primitives);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_size.x))
        .height(Dim::px(layout.root_size.y))
        .gap(STUDIO_SPLIT_GAP_PX);

    view.container(KEY_SPATIAL_STUDIO_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_SPATIAL_STUDIO_HEADER,
            Some(layout.header_size),
            header_cmds,
        );
        root.declare_semantic(
            KEY_SPATIAL_STUDIO_HEADER,
            Role::Group,
            COPY_STUDIO_ACC_HEADER_ZH,
        );

        let body_desc = RawNodeDesc::container()
            .row()
            .width(Dim::px(layout.root_size.x))
            .height(Dim::px(layout.dome_size.y))
            .gap(STUDIO_COLUMN_GAP_PX);

        root.container(KEY_SPATIAL_STUDIO_BODY, body_desc, |body| {
            let dome_col_desc = RawNodeDesc::container()
                .column()
                .width(Dim::px(layout.dome_size.x))
                .height(Dim::px(layout.dome_size.y));

            body.container(KEY_SPATIAL_STUDIO_DOME_COL, dome_col_desc, |col| {
                col.canvas_draw_list(
                    KEY_SPATIAL_STUDIO_DOME_CANVAS,
                    Some(layout.dome_size),
                    bundle.dome_cmds,
                );
                col.declare_semantic(
                    KEY_SPATIAL_STUDIO_DOME_COL,
                    Role::Group,
                    COPY_STUDIO_ACC_DOME_ZH,
                );
            });

            let matrix_col_desc = RawNodeDesc::container()
                .column()
                .width(Dim::px(layout.matrix_col_size.x))
                .height(Dim::px(layout.matrix_col_size.y))
                .gap(STUDIO_SPLIT_GAP_PX);

            body.container(KEY_SPATIAL_STUDIO_MATRIX_COL, matrix_col_desc, |col| {
                col.canvas_draw_list(
                    KEY_SPATIAL_STUDIO_SPEAKER_CANVAS,
                    Some(layout.speaker_size),
                    bundle.speaker_cmds,
                );
                col.canvas_draw_list(
                    KEY_SPATIAL_STUDIO_BINAURAL_CANVAS,
                    Some(layout.binaural_size),
                    bundle.binaural_cmds,
                );
                col.canvas_draw_list(
                    KEY_SPATIAL_STUDIO_LFE_CANVAS,
                    Some(layout.lfe_size),
                    bundle.lfe_cmds,
                );
                col.declare_semantic(
                    KEY_SPATIAL_STUDIO_MATRIX_COL,
                    Role::Group,
                    COPY_STUDIO_ACC_MATRIX_ZH,
                );
            });
        });

        root.declare_semantic(
            KEY_SPATIAL_STUDIO_ROOT,
            Role::Group,
            COPY_STUDIO_ACC_ROOT_ZH,
        );
    });

    bundle.stats
}
