use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_daw_core::spectral_dynamics_model::SpectralDynamicsStudioState;
use unbound_daw_core::spectral_masking_planner::MaskingDiagnosisReport;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::spectral_eq_resonance_ui::{
    KEY_SPECTRAL_EQ_RESONANCE_CANVAS, SPECTRAL_EQ_RESONANCE_MAX_PRIMITIVES,
    SpectralEqResonanceRenderStats, SpectralEqResonanceUiState,
    build_spectral_eq_resonance_commands_with_stats,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};
use crate::views::transient_shaper_rack_ui::{
    KEY_TRANSIENT_SHAPER_RACK_CANVAS, SPECTRAL_DYNAMICS_STUDIO_COMBINED_MAX_PRIMITIVES,
    TRANSIENT_SHAPER_RACK_MAX_PRIMITIVES, TransientShaperRackRenderStats,
    TransientShaperRackUiState, TransientShaperRackView,
};

pub const SPECTRAL_DYNAMICS_STUDIO_TARGET_BUDGET: usize = 2350;
pub const SPECTRAL_DYNAMICS_STUDIO_HARD_CEILING: usize =
    SPECTRAL_DYNAMICS_STUDIO_COMBINED_MAX_PRIMITIVES;
pub const STUDIO_HEADER_HEIGHT_PX: f32 = 44.0;
pub const STUDIO_SPLIT_GAP_PX: f32 = 10.0;

pub const COPY_STUDIO_TITLE_ZH: &str = "多频段动态均衡与频谱工作室";
pub const COPY_STUDIO_SUBTITLE_ZH: &str = "12 节点动态均衡 · 实时频谱共振抑制 · 4 频段瞬态延音整形";
pub const COPY_STUDIO_ACC_ROOT_ZH: &str = "多频段动态均衡与频谱工作室复合工作区";
pub const COPY_STUDIO_ACC_HEADER_ZH: &str = "多频段动态均衡与频谱工作室状态栏";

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

pub const KEY_SPECTRAL_DYNAMICS_STUDIO_ROOT: u64 = canvas_key("daw_spectral_dynamics_studio_root");
pub const KEY_SPECTRAL_DYNAMICS_STUDIO_HEADER: u64 =
    canvas_key("daw_spectral_dynamics_studio_header");
pub const KEY_SPECTRAL_DYNAMICS_STUDIO_BODY: u64 = canvas_key("daw_spectral_dynamics_studio_body");

#[derive(Debug, Clone, PartialEq)]
pub struct SpectralDynamicsStudioWorkspaceState {
    pub theme_id: DawThemeId,
    pub studio_state: SpectralDynamicsStudioState,
    pub eq_state: SpectralEqResonanceUiState,
    pub rack_state: TransientShaperRackUiState,
    pub last_diagnosis: Option<MaskingDiagnosisReport>,
}

impl Default for SpectralDynamicsStudioWorkspaceState {
    fn default() -> Self {
        Self::showcase_for_theme(DawThemeId::Dark)
    }
}

impl SpectralDynamicsStudioWorkspaceState {
    #[must_use]
    pub fn showcase_for_theme(theme_id: DawThemeId) -> Self {
        let eq_state = SpectralEqResonanceUiState::studio_showcase(theme_id);
        let rack_state = match theme_id {
            DawThemeId::WarmAnalog => TransientShaperRackUiState::demo_slot_b_sidechain(theme_id),
            DawThemeId::Dark | DawThemeId::Light | DawThemeId::HighContrast => {
                TransientShaperRackUiState::demo_full_load(theme_id)
            }
        };
        Self {
            theme_id,
            studio_state: SpectralDynamicsStudioState::default(),
            eq_state,
            rack_state,
            last_diagnosis: None,
        }
    }

    pub fn set_theme(&mut self, theme_id: DawThemeId) {
        self.theme_id = theme_id;
        self.eq_state.theme_id = theme_id;
        self.rack_state.theme_id = theme_id;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpectralDynamicsStudioRenderStats {
    pub header_primitives: usize,
    pub eq_stats: SpectralEqResonanceRenderStats,
    pub rack_stats: TransientShaperRackRenderStats,
    pub total_primitives: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpectralDynamicsStudioSplitLayout {
    pub root_size: Vec2,
    pub header_size: Vec2,
    pub eq_size: Vec2,
    pub rack_size: Vec2,
}

impl SpectralDynamicsStudioSplitLayout {
    #[must_use]
    pub fn compute(viewport_size: Vec2) -> Self {
        let w = if viewport_size.x.is_finite() {
            viewport_size.x.max(1280.0)
        } else {
            1600.0
        };
        let h = if viewport_size.y.is_finite() {
            viewport_size.y.max(860.0)
        } else {
            960.0
        };
        let body_h = (h - STUDIO_HEADER_HEIGHT_PX - STUDIO_SPLIT_GAP_PX * 2.0).max(780.0);
        let eq_h = (body_h * 0.50).max(380.0);
        let rack_h = (body_h - eq_h).max(380.0);
        let total_h = STUDIO_HEADER_HEIGHT_PX + STUDIO_SPLIT_GAP_PX * 2.0 + eq_h + rack_h;
        Self {
            root_size: Vec2::new(w, total_h),
            header_size: Vec2::new(w, STUDIO_HEADER_HEIGHT_PX),
            eq_size: Vec2::new(w, eq_h),
            rack_size: Vec2::new(w, rack_h),
        }
    }
}

fn build_studio_header_commands(
    state: &SpectralDynamicsStudioWorkspaceState,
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
        Rect::new(16.0, 10.0, 260.0, 24.0),
        COPY_STUDIO_TITLE_ZH,
        16.0,
        Draw2dColor::Token(Token::TEXT_PRIMARY),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(284.0, 14.0, 480.0, 18.0),
        COPY_STUDIO_SUBTITLE_ZH,
        12.0,
        Draw2dColor::Token(Token::TEXT_SECONDARY),
    ));
    let slot_label = if state.rack_state.active_slot_b {
        "槽位 B"
    } else {
        "槽位 A"
    };
    let summary = format!(
        "{} · 清晰度 {}% · 节点 {} · 图元 {}/{}",
        slot_label,
        state.rack_state.clarity_score_percent,
        state.eq_state.eq_nodes.len(),
        total_primitives_hint,
        SPECTRAL_DYNAMICS_STUDIO_TARGET_BUDGET,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new((header_size.x - 420.0).max(780.0), 14.0, 404.0, 18.0),
        summary,
        12.0,
        Draw2dColor::Token(Token::ACCENT),
    ));
    cmds
}

#[must_use]
pub fn measure_spectral_dynamics_studio_render_stats(
    state: &SpectralDynamicsStudioWorkspaceState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> SpectralDynamicsStudioRenderStats {
    let layout = SpectralDynamicsStudioSplitLayout::compute(viewport_size);

    let mut eq_state = state.eq_state.clone();
    eq_state.theme_id = theme_id;
    let (_, eq_stats) = build_spectral_eq_resonance_commands_with_stats(
        &eq_state,
        layout.eq_size.x,
        layout.eq_size.y,
    );

    let mut rack_state = state.rack_state.clone();
    rack_state.theme_id = theme_id;
    let theme = StudioThemeTokens::for_theme(theme_id);
    let rack_rect = Rect::new(0.0, 0.0, layout.rack_size.x, layout.rack_size.y);
    let mut rack_cmds = Vec::with_capacity(512);
    let rack_stats =
        TransientShaperRackView::render_with_stats(&mut rack_cmds, rack_rect, theme, &rack_state);

    let header_cmds = build_studio_header_commands(
        state,
        layout.header_size,
        eq_stats.total_primitives + rack_stats.total_primitives + 4,
    );
    let header_primitives = header_cmds.len();
    let total_primitives =
        header_primitives + eq_stats.total_primitives + rack_stats.total_primitives;

    debug_assert!(eq_stats.total_primitives <= SPECTRAL_EQ_RESONANCE_MAX_PRIMITIVES);
    debug_assert!(rack_stats.total_primitives <= TRANSIENT_SHAPER_RACK_MAX_PRIMITIVES);
    debug_assert!(total_primitives <= SPECTRAL_DYNAMICS_STUDIO_HARD_CEILING);

    SpectralDynamicsStudioRenderStats {
        header_primitives,
        eq_stats,
        rack_stats,
        total_primitives,
    }
}

pub fn build_spectral_dynamics_studio_view(
    state: &SpectralDynamicsStudioWorkspaceState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> SpectralDynamicsStudioRenderStats {
    let layout = SpectralDynamicsStudioSplitLayout::compute(viewport_size);
    let theme_id = state.theme_id;
    let theme = StudioThemeTokens::for_theme(theme_id);

    let mut eq_state = state.eq_state.clone();
    eq_state.theme_id = theme_id;
    let (eq_cmds, eq_stats) = build_spectral_eq_resonance_commands_with_stats(
        &eq_state,
        layout.eq_size.x,
        layout.eq_size.y,
    );

    let mut rack_state = state.rack_state.clone();
    rack_state.theme_id = theme_id;
    let rack_rect = Rect::new(0.0, 0.0, layout.rack_size.x, layout.rack_size.y);
    let mut rack_cmds = Vec::with_capacity(512);
    let rack_stats =
        TransientShaperRackView::render_with_stats(&mut rack_cmds, rack_rect, theme, &rack_state);

    let total_est = 4 + eq_stats.total_primitives + rack_stats.total_primitives;
    let header_cmds = build_studio_header_commands(state, layout.header_size, total_est);
    let header_primitives = header_cmds.len();
    let total_primitives =
        header_primitives + eq_stats.total_primitives + rack_stats.total_primitives;

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_size.x))
        .height(Dim::px(layout.root_size.y))
        .gap(STUDIO_SPLIT_GAP_PX)
        .fill(Token::SURFACE_SUNKEN.raw());

    view.container(KEY_SPECTRAL_DYNAMICS_STUDIO_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_SPECTRAL_DYNAMICS_STUDIO_HEADER,
            Some(layout.header_size),
            header_cmds,
        );
        root.declare_semantic(
            KEY_SPECTRAL_DYNAMICS_STUDIO_HEADER,
            Role::Region,
            COPY_STUDIO_ACC_HEADER_ZH,
        );

        let body_desc = RawNodeDesc::container()
            .column()
            .width(Dim::px(layout.root_size.x))
            .height(Dim::px(
                layout.eq_size.y + STUDIO_SPLIT_GAP_PX + layout.rack_size.y,
            ))
            .gap(STUDIO_SPLIT_GAP_PX);

        root.container(KEY_SPECTRAL_DYNAMICS_STUDIO_BODY, body_desc, |body| {
            body.canvas_draw_list(
                KEY_SPECTRAL_EQ_RESONANCE_CANVAS,
                Some(layout.eq_size),
                eq_cmds,
            );
            body.canvas_draw_list(
                KEY_TRANSIENT_SHAPER_RACK_CANVAS,
                Some(layout.rack_size),
                rack_cmds,
            );
        });
    });

    view.declare_semantic(
        KEY_SPECTRAL_DYNAMICS_STUDIO_ROOT,
        Role::Region,
        COPY_STUDIO_ACC_ROOT_ZH,
    );

    SpectralDynamicsStudioRenderStats {
        header_primitives,
        eq_stats,
        rack_stats,
        total_primitives,
    }
}
