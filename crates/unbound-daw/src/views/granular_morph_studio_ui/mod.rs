use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_daw_core::granular_wavetable_model::GranularMorphPatch;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::granular_mod_matrix_ui::{
    GRANULAR_MOD_MATRIX_MAX_PRIMITIVES, GranularModMatrixRenderStats, GranularModMatrixState,
    GranularModMatrixView, KEY_GRANULAR_MOD_MATRIX_CANVAS,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};
use crate::views::wavetable_grain_canvas_ui::{
    CanvasViewMode, KEY_WAVETABLE_GRAIN_CANVAS, WAVETABLE_GRAIN_CANVAS_MAX_PRIMITIVES,
    WavetableGrainCanvasState, WavetableGrainRenderStats,
    build_wavetable_grain_canvas_commands_with_stats,
};

pub const GRANULAR_MORPH_STUDIO_COMBINED_MAX_PRIMITIVES: usize = 2350;
pub const GRANULAR_MORPH_STUDIO_HARD_CEILING_PRIMITIVES: usize = 2400;
pub const STUDIO_HEADER_HEIGHT_PX: f32 = 44.0;
pub const STUDIO_SPLIT_GAP_PX: f32 = 10.0;

pub const COPY_STUDIO_TITLE_ZH: &str = "频谱波表粒子合成器工作室";
pub const COPY_STUDIO_SUBTITLE_ZH: &str = "256 帧频谱变形 · 64 粒子云共振峰保持 · 16 槽双向调制";
pub const COPY_STUDIO_ACC_ROOT_ZH: &str = "频谱波表粒子合成器复合工作区";
pub const COPY_STUDIO_ACC_HEADER_ZH: &str = "频谱波表粒子合成器状态栏";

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

pub const KEY_GRANULAR_MORPH_STUDIO_ROOT: u64 = canvas_key("daw_granular_morph_studio_root");
pub const KEY_GRANULAR_MORPH_STUDIO_HEADER: u64 = canvas_key("daw_granular_morph_studio_header");
pub const KEY_GRANULAR_MORPH_STUDIO_BODY: u64 = canvas_key("daw_granular_morph_studio_body");

#[derive(Debug, Clone, PartialEq)]
pub struct GranularMorphStudioWorkspaceState {
    pub theme_id: DawThemeId,
    pub patch: GranularMorphPatch,
    pub canvas_state: WavetableGrainCanvasState,
    pub matrix_state: GranularModMatrixState,
    pub compiled_bank_hash: u64,
}

impl Default for GranularMorphStudioWorkspaceState {
    fn default() -> Self {
        Self::showcase_for_theme(DawThemeId::Dark)
    }
}

impl GranularMorphStudioWorkspaceState {
    #[must_use]
    pub fn showcase_for_theme(theme_id: DawThemeId) -> Self {
        let view_mode = match theme_id {
            DawThemeId::WarmAnalog => CanvasViewMode::IsometricTerrain,
            DawThemeId::Dark | DawThemeId::Light | DawThemeId::HighContrast => {
                CanvasViewMode::DualOverlay
            }
        };
        let canvas_state = WavetableGrainCanvasState::full_load_showcase(theme_id, view_mode);
        let matrix_state = GranularModMatrixState::demo_full_load(theme_id);
        let patch = GranularMorphPatch::default();
        let compiled_bank_hash = patch.content_hash_fnv1a64();
        Self {
            theme_id,
            patch,
            canvas_state,
            matrix_state,
            compiled_bank_hash,
        }
    }

    pub fn set_theme(&mut self, theme_id: DawThemeId) {
        self.theme_id = theme_id;
        self.canvas_state.theme_id = theme_id;
        self.matrix_state.theme_id = theme_id;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GranularMorphStudioRenderStats {
    pub header_primitives: usize,
    pub canvas_stats: WavetableGrainRenderStats,
    pub matrix_stats: GranularModMatrixRenderStats,
    pub total_primitives: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GranularMorphStudioSplitLayout {
    pub root_size: Vec2,
    pub header_size: Vec2,
    pub canvas_size: Vec2,
    pub matrix_size: Vec2,
}

impl GranularMorphStudioSplitLayout {
    #[must_use]
    pub fn compute(viewport_size: Vec2) -> Self {
        let w = if viewport_size.x.is_finite() {
            viewport_size.x.max(1560.0)
        } else {
            1600.0
        };
        let h = if viewport_size.y.is_finite() {
            viewport_size.y.max(700.0)
        } else {
            860.0
        };
        let body_h = (h - STUDIO_HEADER_HEIGHT_PX - STUDIO_SPLIT_GAP_PX).max(600.0);
        let canvas_w = ((w - STUDIO_SPLIT_GAP_PX) * 0.55).max(860.0);
        let matrix_w = (w - STUDIO_SPLIT_GAP_PX - canvas_w).max(680.0);
        let total_w = canvas_w + STUDIO_SPLIT_GAP_PX + matrix_w;
        Self {
            root_size: Vec2::new(
                total_w,
                STUDIO_HEADER_HEIGHT_PX + STUDIO_SPLIT_GAP_PX + body_h,
            ),
            header_size: Vec2::new(total_w, STUDIO_HEADER_HEIGHT_PX),
            canvas_size: Vec2::new(canvas_w, body_h),
            matrix_size: Vec2::new(matrix_w, body_h),
        }
    }
}

fn build_studio_header_commands(
    state: &GranularMorphStudioWorkspaceState,
    header_size: Vec2,
    total_primitives_hint: usize,
) -> Vec<Draw2dCommand> {
    let mut cmds = Vec::with_capacity(8);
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
        Rect::new(260.0, 14.0, 460.0, 18.0),
        COPY_STUDIO_SUBTITLE_ZH,
        12.0,
        Draw2dColor::Token(Token::TEXT_SECONDARY),
    ));
    let frame_num = ((state.canvas_state.morph_position.clamp(0.0, 1.0) * 255.0).round() as usize)
        .saturating_add(1);
    let summary = format!(
        "第 {frame_num}/256 帧 · 活跃粒子 {} · 调制 {} 槽 · 图元 {}/{}",
        state.canvas_state.active_grain_count,
        state.matrix_state.active_slot_count(),
        total_primitives_hint,
        GRANULAR_MORPH_STUDIO_COMBINED_MAX_PRIMITIVES,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new((header_size.x - 450.0).max(730.0), 14.0, 434.0, 18.0),
        summary,
        12.0,
        Draw2dColor::Token(Token::ACCENT),
    ));
    cmds
}

fn clamp_combined_commands(
    header_len: usize,
    canvas_cmds: &mut Vec<Draw2dCommand>,
    matrix_cmds: &mut Vec<Draw2dCommand>,
) {
    let budget = GRANULAR_MORPH_STUDIO_COMBINED_MAX_PRIMITIVES.saturating_sub(header_len);
    let total = canvas_cmds.len() + matrix_cmds.len();
    if total > budget {
        let max_canvas = budget.min(WAVETABLE_GRAIN_CANVAS_MAX_PRIMITIVES);
        if canvas_cmds.len() > max_canvas {
            canvas_cmds.truncate(max_canvas);
        }
        let rem = budget.saturating_sub(canvas_cmds.len());
        if matrix_cmds.len() > rem {
            matrix_cmds.truncate(rem);
        }
    }
}

#[must_use]
pub fn measure_granular_morph_studio_render_stats(
    state: &GranularMorphStudioWorkspaceState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> GranularMorphStudioRenderStats {
    let layout = GranularMorphStudioSplitLayout::compute(viewport_size);
    let mut canvas_state = state.canvas_state.clone();
    canvas_state.theme_id = theme_id;
    let (mut canvas_cmds, mut canvas_stats) = build_wavetable_grain_canvas_commands_with_stats(
        &canvas_state,
        layout.canvas_size,
        theme_id,
    );

    let mut matrix_state = state.matrix_state.clone();
    matrix_state.theme_id = theme_id;
    let theme = StudioThemeTokens::for_theme(theme_id);
    let matrix_rect = Rect::new(0.0, 0.0, layout.matrix_size.x, layout.matrix_size.y);
    let mut matrix_cmds = Vec::with_capacity(GRANULAR_MOD_MATRIX_MAX_PRIMITIVES);
    let mut matrix_stats = GranularModMatrixView::render_with_stats(
        &mut matrix_cmds,
        matrix_rect,
        theme,
        &matrix_state,
    );

    let header_est = 4usize;
    clamp_combined_commands(header_est, &mut canvas_cmds, &mut matrix_cmds);
    canvas_stats.total_primitives = canvas_cmds.len();
    matrix_stats.total_primitives = matrix_cmds.len();

    let header_cmds = build_studio_header_commands(
        state,
        layout.header_size,
        header_est + canvas_stats.total_primitives + matrix_stats.total_primitives,
    );
    let header_primitives = header_cmds.len();
    let total_primitives =
        header_primitives + canvas_stats.total_primitives + matrix_stats.total_primitives;

    debug_assert!(canvas_stats.total_primitives <= WAVETABLE_GRAIN_CANVAS_MAX_PRIMITIVES);
    debug_assert!(matrix_stats.total_primitives <= GRANULAR_MOD_MATRIX_MAX_PRIMITIVES);
    debug_assert!(total_primitives <= GRANULAR_MORPH_STUDIO_COMBINED_MAX_PRIMITIVES);
    debug_assert!(total_primitives <= GRANULAR_MORPH_STUDIO_HARD_CEILING_PRIMITIVES);

    GranularMorphStudioRenderStats {
        header_primitives,
        canvas_stats,
        matrix_stats,
        total_primitives,
    }
}

pub fn build_granular_morph_studio_view(
    state: &GranularMorphStudioWorkspaceState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> GranularMorphStudioRenderStats {
    let layout = GranularMorphStudioSplitLayout::compute(viewport_size);
    let theme_id = state.theme_id;
    let theme = StudioThemeTokens::for_theme(theme_id);

    let mut canvas_state = state.canvas_state.clone();
    canvas_state.theme_id = theme_id;
    let (mut canvas_cmds, mut canvas_stats) = build_wavetable_grain_canvas_commands_with_stats(
        &canvas_state,
        layout.canvas_size,
        theme_id,
    );

    let mut matrix_state = state.matrix_state.clone();
    matrix_state.theme_id = theme_id;
    let matrix_rect = Rect::new(0.0, 0.0, layout.matrix_size.x, layout.matrix_size.y);
    let mut matrix_cmds = Vec::with_capacity(GRANULAR_MOD_MATRIX_MAX_PRIMITIVES);
    let mut matrix_stats = GranularModMatrixView::render_with_stats(
        &mut matrix_cmds,
        matrix_rect,
        theme,
        &matrix_state,
    );

    let header_est = 4usize;
    clamp_combined_commands(header_est, &mut canvas_cmds, &mut matrix_cmds);
    canvas_stats.total_primitives = canvas_cmds.len();
    matrix_stats.total_primitives = matrix_cmds.len();

    let total_primitives_est =
        header_est + canvas_stats.total_primitives + matrix_stats.total_primitives;
    let header_cmds = build_studio_header_commands(state, layout.header_size, total_primitives_est);
    let header_primitives = header_cmds.len();
    let total_primitives =
        header_primitives + canvas_stats.total_primitives + matrix_stats.total_primitives;

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_size.x))
        .height(Dim::px(layout.root_size.y))
        .gap(STUDIO_SPLIT_GAP_PX)
        .fill(Token::SURFACE_SUNKEN.raw());

    view.container(KEY_GRANULAR_MORPH_STUDIO_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_GRANULAR_MORPH_STUDIO_HEADER,
            Some(layout.header_size),
            header_cmds,
        );
        root.declare_semantic(
            KEY_GRANULAR_MORPH_STUDIO_HEADER,
            Role::Region,
            COPY_STUDIO_ACC_HEADER_ZH,
        );

        let body_desc = RawNodeDesc::container()
            .row()
            .width(Dim::px(layout.root_size.x))
            .height(Dim::px(layout.canvas_size.y))
            .gap(STUDIO_SPLIT_GAP_PX);

        root.container(KEY_GRANULAR_MORPH_STUDIO_BODY, body_desc, |body| {
            body.canvas_draw_list(
                KEY_WAVETABLE_GRAIN_CANVAS,
                Some(layout.canvas_size),
                canvas_cmds,
            );
            body.canvas_draw_list(
                KEY_GRANULAR_MOD_MATRIX_CANVAS,
                Some(layout.matrix_size),
                matrix_cmds,
            );
        });
    });

    view.declare_semantic(
        KEY_GRANULAR_MORPH_STUDIO_ROOT,
        Role::Region,
        COPY_STUDIO_ACC_ROOT_ZH,
    );

    GranularMorphStudioRenderStats {
        header_primitives,
        canvas_stats,
        matrix_stats,
        total_primitives,
    }
}
