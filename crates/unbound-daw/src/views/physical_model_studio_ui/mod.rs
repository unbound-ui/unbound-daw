use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_daw_core::physical_model_patch::{
    PhysicalModelPatch as CorePhysicalModelPatch, factory_physical_preset_by_id,
};
use unbound_daw_core::physical_model_studio_bridge::default_factory_physical_patch;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::bridge::physical_model_bridge::sync_views_from_core_patch;
use crate::views::physical_exciter_panel_ui::{
    KEY_PHYSICAL_EXCITER_PANEL_CANVAS, MAX_COMBINED_PHYSICAL_STUDIO_PRIMITIVES,
    MAX_PHYSICAL_EXCITER_PRIMITIVES, PhysicalExciterPanelRenderStats, PhysicalExciterPanelState,
    PhysicalExciterPanelView,
};
use crate::views::physical_resonator_ui::{
    KEY_PHYSICAL_RESONATOR_CANVAS, MAX_PHYSICAL_RESONATOR_PRIMITIVES, PhysicalResonatorRenderStats,
    PhysicalResonatorUiState, build_physical_resonator_canvas_commands_with_stats,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub const PHYSICAL_MODEL_STUDIO_COMBINED_MAX_PRIMITIVES: usize =
    MAX_COMBINED_PHYSICAL_STUDIO_PRIMITIVES;
pub const PHYSICAL_MODEL_STUDIO_HARD_CEILING_PRIMITIVES: usize = 2400;
pub const STUDIO_HEADER_HEIGHT_PX: f32 = 44.0;
pub const STUDIO_SPLIT_GAP_PX: f32 = 10.0;

pub const COPY_STUDIO_TITLE_ZH: &str = "物理建模声学合成工作室";
pub const COPY_STUDIO_SUBTITLE_ZH: &str = "波导琴弦 · 模态谐振体 · 十二套声学预置一键切换";
pub const COPY_STUDIO_ACC_ROOT_ZH: &str = "物理建模声学合成复合工作区";
pub const COPY_STUDIO_ACC_HEADER_ZH: &str = "物理建模声学合成状态栏";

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

pub const KEY_PHYSICAL_MODEL_STUDIO_ROOT: u64 = canvas_key("daw_physical_model_studio_root");
pub const KEY_PHYSICAL_MODEL_STUDIO_HEADER: u64 = canvas_key("daw_physical_model_studio_header");
pub const KEY_PHYSICAL_MODEL_STUDIO_BODY: u64 = canvas_key("daw_physical_model_studio_body");

#[derive(Debug, Clone, PartialEq)]
pub struct PhysicalModelStudioWorkspaceState {
    pub theme_id: DawThemeId,
    pub core_patch: CorePhysicalModelPatch,
    pub resonator_state: PhysicalResonatorUiState,
    pub exciter_state: PhysicalExciterPanelState,
}

impl Default for PhysicalModelStudioWorkspaceState {
    fn default() -> Self {
        Self::showcase_for_theme(DawThemeId::Dark)
    }
}

impl PhysicalModelStudioWorkspaceState {
    #[must_use]
    pub fn showcase_for_theme(theme_id: DawThemeId) -> Self {
        let preset_id = match theme_id {
            DawThemeId::Dark => "guzheng_pluck",
            DawThemeId::Light => "marimba_wood",
            DawThemeId::WarmAnalog => "erhu_bow",
            DawThemeId::HighContrast => "timpani_membrane",
        };
        let core_patch =
            factory_physical_preset_by_id(preset_id).unwrap_or_else(default_factory_physical_patch);
        let mut resonator_state = PhysicalResonatorUiState::acoustic_showcase(theme_id);
        let mut exciter_state = PhysicalExciterPanelState::demo_full_load(theme_id);
        sync_views_from_core_patch(&core_patch, &mut resonator_state, &mut exciter_state);
        resonator_state.recompute_modal_spectrum(0.94, true);
        Self {
            theme_id,
            core_patch,
            resonator_state,
            exciter_state,
        }
    }

    pub fn set_theme(&mut self, theme_id: DawThemeId) {
        self.theme_id = theme_id;
        self.resonator_state.theme_id = theme_id;
        self.exciter_state.theme = theme_id;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PhysicalModelStudioRenderStats {
    pub header_primitives: usize,
    pub resonator_stats: PhysicalResonatorRenderStats,
    pub exciter_stats: PhysicalExciterPanelRenderStats,
    pub total_primitives: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhysicalModelStudioSplitLayout {
    pub root_size: Vec2,
    pub header_size: Vec2,
    pub resonator_size: Vec2,
    pub exciter_size: Vec2,
}

impl PhysicalModelStudioSplitLayout {
    #[must_use]
    pub fn compute(viewport_size: Vec2) -> Self {
        let w = if viewport_size.x.is_finite() {
            viewport_size.x.max(1600.0)
        } else {
            1600.0
        };
        let h = if viewport_size.y.is_finite() {
            viewport_size.y.max(740.0)
        } else {
            860.0
        };
        let body_h = (h - STUDIO_HEADER_HEIGHT_PX - STUDIO_SPLIT_GAP_PX).max(680.0);
        let resonator_w = ((w - STUDIO_SPLIT_GAP_PX) * 0.60).max(960.0);
        let exciter_w = (w - STUDIO_SPLIT_GAP_PX - resonator_w).max(630.0);
        let total_w = resonator_w + STUDIO_SPLIT_GAP_PX + exciter_w;
        Self {
            root_size: Vec2::new(
                total_w,
                STUDIO_HEADER_HEIGHT_PX + STUDIO_SPLIT_GAP_PX + body_h,
            ),
            header_size: Vec2::new(total_w, STUDIO_HEADER_HEIGHT_PX),
            resonator_size: Vec2::new(resonator_w, body_h),
            exciter_size: Vec2::new(exciter_w, body_h),
        }
    }
}

fn build_studio_header_commands(
    state: &PhysicalModelStudioWorkspaceState,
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
    let summary = format!(
        "当前音色 {} · 谐振体 {} · 活跃模态 {} · 图元 {}/{}",
        state.core_patch.name_zh,
        state.resonator_state.geometry.label_zh(),
        state.resonator_state.active_mode_count(),
        total_primitives_hint,
        PHYSICAL_MODEL_STUDIO_COMBINED_MAX_PRIMITIVES,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new((header_size.x - 480.0).max(730.0), 14.0, 464.0, 18.0),
        summary,
        12.0,
        Draw2dColor::Token(Token::ACCENT),
    ));
    cmds
}

#[must_use]
pub fn measure_physical_model_studio_render_stats(
    state: &PhysicalModelStudioWorkspaceState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> PhysicalModelStudioRenderStats {
    let layout = PhysicalModelStudioSplitLayout::compute(viewport_size);
    let mut resonator_state = state.resonator_state.clone();
    resonator_state.theme_id = theme_id;
    let (_, resonator_stats) = build_physical_resonator_canvas_commands_with_stats(
        &resonator_state,
        layout.resonator_size,
        theme_id,
    );

    let mut exciter_state = state.exciter_state.clone();
    exciter_state.theme = theme_id;
    let theme = StudioThemeTokens::for_theme(theme_id);
    let exciter_rect = Rect::new(0.0, 0.0, layout.exciter_size.x, layout.exciter_size.y);
    let mut exciter_cmds = Vec::with_capacity(512);
    let exciter_stats = PhysicalExciterPanelView::render_with_stats(
        &mut exciter_cmds,
        exciter_rect,
        theme,
        &exciter_state,
    );

    let header_cmds = build_studio_header_commands(
        state,
        layout.header_size,
        resonator_stats.total_primitives + exciter_stats.total_primitives + 4,
    );
    let header_primitives = header_cmds.len();
    let total_primitives =
        header_primitives + resonator_stats.total_primitives + exciter_stats.total_primitives;

    debug_assert!(resonator_stats.total_primitives <= MAX_PHYSICAL_RESONATOR_PRIMITIVES);
    debug_assert!(exciter_stats.total_primitives <= MAX_PHYSICAL_EXCITER_PRIMITIVES);
    debug_assert!(total_primitives <= PHYSICAL_MODEL_STUDIO_COMBINED_MAX_PRIMITIVES);
    debug_assert!(total_primitives <= PHYSICAL_MODEL_STUDIO_HARD_CEILING_PRIMITIVES);

    PhysicalModelStudioRenderStats {
        header_primitives,
        resonator_stats,
        exciter_stats,
        total_primitives,
    }
}

pub fn build_physical_model_studio_view(
    state: &PhysicalModelStudioWorkspaceState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> PhysicalModelStudioRenderStats {
    let layout = PhysicalModelStudioSplitLayout::compute(viewport_size);
    let theme_id = state.theme_id;
    let theme = StudioThemeTokens::for_theme(theme_id);

    let mut resonator_state = state.resonator_state.clone();
    resonator_state.theme_id = theme_id;
    let (resonator_cmds, resonator_stats) = build_physical_resonator_canvas_commands_with_stats(
        &resonator_state,
        layout.resonator_size,
        theme_id,
    );

    let mut exciter_state = state.exciter_state.clone();
    exciter_state.theme = theme_id;
    let exciter_rect = Rect::new(0.0, 0.0, layout.exciter_size.x, layout.exciter_size.y);
    let mut exciter_cmds = Vec::with_capacity(512);
    let exciter_stats = PhysicalExciterPanelView::render_with_stats(
        &mut exciter_cmds,
        exciter_rect,
        theme,
        &exciter_state,
    );

    let header_primitives_est = 4usize;
    let total_primitives_est =
        header_primitives_est + resonator_stats.total_primitives + exciter_stats.total_primitives;
    let header_cmds = build_studio_header_commands(state, layout.header_size, total_primitives_est);
    let header_primitives = header_cmds.len();
    let total_primitives =
        header_primitives + resonator_stats.total_primitives + exciter_stats.total_primitives;

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_size.x))
        .height(Dim::px(layout.root_size.y))
        .gap(STUDIO_SPLIT_GAP_PX)
        .fill(Token::SURFACE_SUNKEN.raw());

    view.container(KEY_PHYSICAL_MODEL_STUDIO_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_PHYSICAL_MODEL_STUDIO_HEADER,
            Some(layout.header_size),
            header_cmds,
        );
        root.declare_semantic(
            KEY_PHYSICAL_MODEL_STUDIO_HEADER,
            Role::Region,
            COPY_STUDIO_ACC_HEADER_ZH,
        );

        let body_desc = RawNodeDesc::container()
            .row()
            .width(Dim::px(layout.root_size.x))
            .height(Dim::px(layout.resonator_size.y))
            .gap(STUDIO_SPLIT_GAP_PX);

        root.container(KEY_PHYSICAL_MODEL_STUDIO_BODY, body_desc, |body| {
            body.canvas_draw_list(
                KEY_PHYSICAL_RESONATOR_CANVAS,
                Some(layout.resonator_size),
                resonator_cmds,
            );
            body.canvas_draw_list(
                KEY_PHYSICAL_EXCITER_PANEL_CANVAS,
                Some(layout.exciter_size),
                exciter_cmds,
            );
        });
    });

    view.declare_semantic(
        KEY_PHYSICAL_MODEL_STUDIO_ROOT,
        Role::Region,
        COPY_STUDIO_ACC_ROOT_ZH,
    );

    PhysicalModelStudioRenderStats {
        header_primitives,
        resonator_stats,
        exciter_stats,
        total_primitives,
    }
}
