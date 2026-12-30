use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_daw_core::fm_additive_studio_bridge::factory_fm_additive_preset_by_index;
use unbound_daw_core::fm_additive_synth_model::FmAdditivePatch;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::bridge::fm_additive_bridge::sync_views_from_core_patch;
use crate::views::fm_matrix_harmonic_canvas_ui::{
    FM_CANVAS_MAX_PRIMITIVES, FmCanvasRenderStats, FmMatrixHarmonicCanvasState, KEY_FM_CANVAS_DRAW,
    render_fm_matrix_harmonic_canvas_with_stats,
};
use crate::views::fm_mseg_operator_console_ui::{
    FM_CONSOLE_MAX_PRIMITIVES, FmConsoleRenderStats, FmMsegOperatorConsoleState,
    KEY_FM_CONSOLE_CANVAS, render_fm_mseg_operator_console_with_stats,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const FM_ADDITIVE_STUDIO_COMBINED_MAX_PRIMITIVES: usize = 2350;
pub const FM_ADDITIVE_STUDIO_HARD_CEILING_PRIMITIVES: usize = 2400;
pub const STUDIO_HEADER_HEIGHT_PX: f32 = 44.0;
pub const STUDIO_SPLIT_GAP_PX: f32 = 10.0;

pub const COPY_STUDIO_TITLE_ZH: &str = "通零调频与加性合成工作室";
pub const COPY_STUDIO_SUBTITLE_ZH: &str =
    "八算子拓扑矩阵 · 百二十八谐波共振峰 · 八通道多段包络 · 三十二组出厂音色";
pub const COPY_STUDIO_ACC_ROOT_ZH: &str = "通零调频与加性合成复合工作区";
pub const COPY_STUDIO_ACC_HEADER_ZH: &str = "通零调频与加性合成状态栏";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_STUDIO_TITLE_ZH,
    COPY_STUDIO_SUBTITLE_ZH,
    COPY_STUDIO_ACC_ROOT_ZH,
    COPY_STUDIO_ACC_HEADER_ZH,
];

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

pub const KEY_FM_ADDITIVE_STUDIO_ROOT: u64 = canvas_key("daw_fm_additive_studio_root");
pub const KEY_FM_ADDITIVE_STUDIO_HEADER: u64 = canvas_key("daw_fm_additive_studio_header");
pub const KEY_FM_ADDITIVE_STUDIO_BODY: u64 = canvas_key("daw_fm_additive_studio_body");

#[derive(Debug, Clone, PartialEq)]
pub struct FmAdditiveStudioWorkspaceState {
    pub theme_id: DawThemeId,
    pub core_patch: FmAdditivePatch,
    pub canvas_state: FmMatrixHarmonicCanvasState,
    pub console_state: FmMsegOperatorConsoleState,
}

impl Default for FmAdditiveStudioWorkspaceState {
    fn default() -> Self {
        Self::showcase_for_theme(DawThemeId::Dark)
    }
}

impl FmAdditiveStudioWorkspaceState {
    #[must_use]
    pub fn showcase_for_theme(theme_id: DawThemeId) -> Self {
        let preset_idx = match theme_id {
            DawThemeId::Dark => 4,
            DawThemeId::Light => 0,
            DawThemeId::WarmAnalog => 12,
            DawThemeId::HighContrast => 28,
        };
        let core_patch = factory_fm_additive_preset_by_index(preset_idx);
        let mut canvas_state = FmMatrixHarmonicCanvasState::full_load_showcase(theme_id);
        let mut console_state = FmMsegOperatorConsoleState::full_load_showcase(theme_id);
        sync_views_from_core_patch(&core_patch, &mut canvas_state, &mut console_state);
        canvas_state.active_voices = 12;
        canvas_state.peak_db_l = -3.4;
        canvas_state.peak_db_r = -2.9;
        Self {
            theme_id,
            core_patch,
            canvas_state,
            console_state,
        }
    }

    pub fn set_theme(&mut self, theme_id: DawThemeId) {
        self.theme_id = theme_id;
        self.canvas_state.theme_id = theme_id;
        self.console_state.theme_id = theme_id;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FmAdditiveStudioRenderStats {
    pub header_primitives: usize,
    pub canvas_stats: FmCanvasRenderStats,
    pub console_stats: FmConsoleRenderStats,
    pub total_primitives: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FmAdditiveStudioSplitLayout {
    pub root_size: Vec2,
    pub header_size: Vec2,
    pub canvas_size: Vec2,
    pub console_size: Vec2,
}

impl FmAdditiveStudioSplitLayout {
    #[must_use]
    pub fn compute(viewport_size: Vec2) -> Self {
        let w = if viewport_size.x.is_finite() {
            viewport_size.x.max(1640.0)
        } else {
            1640.0
        };
        let h = if viewport_size.y.is_finite() {
            viewport_size.y.max(760.0)
        } else {
            860.0
        };
        let body_h = (h - STUDIO_HEADER_HEIGHT_PX - STUDIO_SPLIT_GAP_PX).max(680.0);
        let canvas_w = ((w - STUDIO_SPLIT_GAP_PX) * 0.41).max(660.0);
        let console_w = (w - STUDIO_SPLIT_GAP_PX - canvas_w).max(970.0);
        let total_w = canvas_w + STUDIO_SPLIT_GAP_PX + console_w;
        Self {
            root_size: Vec2::new(
                total_w,
                STUDIO_HEADER_HEIGHT_PX + STUDIO_SPLIT_GAP_PX + body_h,
            ),
            header_size: Vec2::new(total_w, STUDIO_HEADER_HEIGHT_PX),
            canvas_size: Vec2::new(canvas_w, body_h),
            console_size: Vec2::new(console_w, body_h),
        }
    }
}

fn build_studio_header_commands(
    state: &FmAdditiveStudioWorkspaceState,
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
        Rect::new(16.0, 10.0, 240.0, 24.0),
        COPY_STUDIO_TITLE_ZH,
        16.0,
        Draw2dColor::Token(Token::TEXT_PRIMARY),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(260.0, 14.0, 560.0, 18.0),
        COPY_STUDIO_SUBTITLE_ZH,
        12.0,
        Draw2dColor::Token(Token::TEXT_SECONDARY),
    ));
    let summary = format!(
        "当前音色 {} · 分类 {} · 活跃复音 {} · 图元 {}/{}",
        state.core_patch.patch_name,
        state.core_patch.category,
        state.canvas_state.active_voices,
        total_primitives_hint,
        FM_ADDITIVE_STUDIO_COMBINED_MAX_PRIMITIVES,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new((header_size.x - 520.0).max(830.0), 14.0, 504.0, 18.0),
        summary,
        12.0,
        Draw2dColor::Token(Token::ACCENT),
    ));
    cmds
}

#[must_use]
pub fn measure_fm_additive_studio_render_stats(
    state: &FmAdditiveStudioWorkspaceState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> FmAdditiveStudioRenderStats {
    let layout = FmAdditiveStudioSplitLayout::compute(viewport_size);
    let mut canvas_state = state.canvas_state.clone();
    canvas_state.theme_id = theme_id;
    let (_, canvas_stats) = render_fm_matrix_harmonic_canvas_with_stats(
        &canvas_state,
        layout.canvas_size.x,
        layout.canvas_size.y,
    );

    let mut console_state = state.console_state.clone();
    console_state.theme_id = theme_id;
    let (_, console_stats) = render_fm_mseg_operator_console_with_stats(
        &console_state,
        layout.console_size.x,
        layout.console_size.y,
    );

    let header_cmds = build_studio_header_commands(
        state,
        layout.header_size,
        canvas_stats.total_primitives + console_stats.total_primitives + 4,
    );
    let header_primitives = header_cmds.len();
    let total_primitives =
        header_primitives + canvas_stats.total_primitives + console_stats.total_primitives;

    debug_assert!(canvas_stats.total_primitives <= FM_CANVAS_MAX_PRIMITIVES);
    debug_assert!(console_stats.total_primitives <= FM_CONSOLE_MAX_PRIMITIVES);
    debug_assert!(total_primitives <= FM_ADDITIVE_STUDIO_HARD_CEILING_PRIMITIVES);

    FmAdditiveStudioRenderStats {
        header_primitives,
        canvas_stats,
        console_stats,
        total_primitives,
    }
}

pub fn build_fm_additive_studio_view(
    state: &FmAdditiveStudioWorkspaceState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> FmAdditiveStudioRenderStats {
    let layout = FmAdditiveStudioSplitLayout::compute(viewport_size);
    let theme_id = state.theme_id;

    let mut canvas_state = state.canvas_state.clone();
    canvas_state.theme_id = theme_id;
    let (mut canvas_cmds, mut canvas_stats) = render_fm_matrix_harmonic_canvas_with_stats(
        &canvas_state,
        layout.canvas_size.x,
        layout.canvas_size.y,
    );

    let mut console_state = state.console_state.clone();
    console_state.theme_id = theme_id;
    let (mut console_cmds, mut console_stats) = render_fm_mseg_operator_console_with_stats(
        &console_state,
        layout.console_size.x,
        layout.console_size.y,
    );

    let header_budget = 4usize;
    let max_body = FM_ADDITIVE_STUDIO_COMBINED_MAX_PRIMITIVES.saturating_sub(header_budget);
    if canvas_cmds.len() + console_cmds.len() > max_body {
        let console_cap = console_cmds.len().min(FM_CONSOLE_MAX_PRIMITIVES);
        console_cmds.truncate(console_cap);
        let canvas_cap = max_body.saturating_sub(console_cmds.len());
        canvas_cmds.truncate(canvas_cap);
        canvas_stats.total_primitives = canvas_cmds.len();
        console_stats.total_primitives = console_cmds.len();
    }

    let total_est = header_budget + canvas_stats.total_primitives + console_stats.total_primitives;
    let header_cmds = build_studio_header_commands(state, layout.header_size, total_est);
    let header_primitives = header_cmds.len();
    let total_primitives =
        header_primitives + canvas_stats.total_primitives + console_stats.total_primitives;

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_size.x))
        .height(Dim::px(layout.root_size.y))
        .gap(STUDIO_SPLIT_GAP_PX)
        .fill(Token::SURFACE_SUNKEN.raw());

    view.container(KEY_FM_ADDITIVE_STUDIO_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_FM_ADDITIVE_STUDIO_HEADER,
            Some(layout.header_size),
            header_cmds,
        );
        root.declare_semantic(
            KEY_FM_ADDITIVE_STUDIO_HEADER,
            Role::Region,
            COPY_STUDIO_ACC_HEADER_ZH,
        );

        let body_desc = RawNodeDesc::container()
            .row()
            .width(Dim::px(layout.root_size.x))
            .height(Dim::px(layout.canvas_size.y))
            .gap(STUDIO_SPLIT_GAP_PX);

        root.container(KEY_FM_ADDITIVE_STUDIO_BODY, body_desc, |body| {
            body.canvas_draw_list(KEY_FM_CANVAS_DRAW, Some(layout.canvas_size), canvas_cmds);
            body.canvas_draw_list(
                KEY_FM_CONSOLE_CANVAS,
                Some(layout.console_size),
                console_cmds,
            );
        });
    });

    view.declare_semantic(
        KEY_FM_ADDITIVE_STUDIO_ROOT,
        Role::Region,
        COPY_STUDIO_ACC_ROOT_ZH,
    );

    FmAdditiveStudioRenderStats {
        header_primitives,
        canvas_stats,
        console_stats,
        total_primitives,
    }
}
