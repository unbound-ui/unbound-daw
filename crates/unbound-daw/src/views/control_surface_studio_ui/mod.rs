use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_daw_core::control_surface_model::ControlSurfaceState;
use unbound_daw_core::control_surface_studio_bridge::showcase_control_surface_state;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::control_surface_deck_ui::{
    CONTROL_SURFACE_DECK_MAX_PRIMITIVES, ControlSurfaceDeckRenderStats, ControlSurfaceDeckState,
    KEY_CONTROL_SURFACE_DECK_CANVAS, build_control_surface_deck_commands_with_stats,
};
use crate::views::midi_learn_matrix_ui::{
    KEY_MIDI_LEARN_MATRIX_CANVAS, MIDI_LEARN_MATRIX_MAX_PRIMITIVES, MidiLearnMatrixRenderStats,
    MidiLearnMatrixState, build_midi_learn_matrix_commands_with_stats,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const CONTROL_SURFACE_STUDIO_COMBINED_MAX_PRIMITIVES: usize =
    CONTROL_SURFACE_DECK_MAX_PRIMITIVES + MIDI_LEARN_MATRIX_MAX_PRIMITIVES;
pub const CONTROL_SURFACE_STUDIO_HARD_CEILING_PRIMITIVES: usize = 2400;
pub const STUDIO_HEADER_HEIGHT_PX: f32 = 44.0;
pub const STUDIO_SPLIT_GAP_PX: f32 = 8.0;

pub const COPY_STUDIO_TITLE_ZH: &str = "硬件控台与映射工作台";
pub const COPY_STUDIO_SUBTITLE_ZH: &str =
    "八通道电动推子甲板 · 实时软接管防回环 · 全局映射矩阵与网络监视";
pub const COPY_STUDIO_ACC_ROOT_ZH: &str = "硬件控台与映射工作台复合工作区";
pub const COPY_STUDIO_ACC_HEADER_ZH: &str = "硬件控台与映射工作台顶部状态栏";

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

pub const KEY_CONTROL_SURFACE_STUDIO_ROOT: u64 = studio_key("daw_control_surface_studio_root");
pub const KEY_CONTROL_SURFACE_STUDIO_HEADER: u64 = studio_key("daw_control_surface_studio_header");
pub const KEY_CONTROL_SURFACE_STUDIO_BODY: u64 = studio_key("daw_control_surface_studio_body");

#[derive(Debug, Clone, PartialEq)]
pub struct ControlSurfaceStudioWorkspaceState {
    pub theme_id: DawThemeId,
    pub core_state: ControlSurfaceState,
    pub deck_state: ControlSurfaceDeckState,
    pub matrix_state: MidiLearnMatrixState,
}

impl Default for ControlSurfaceStudioWorkspaceState {
    fn default() -> Self {
        Self::showcase_for_theme(DawThemeId::Dark)
    }
}

impl ControlSurfaceStudioWorkspaceState {
    #[must_use]
    pub fn showcase_for_theme(theme_id: DawThemeId) -> Self {
        let core_state = showcase_control_surface_state();
        let deck_state = ControlSurfaceDeckState::studio_mix_showcase(theme_id);
        let matrix_state = MidiLearnMatrixState::conflict_workbench_showcase(theme_id);
        Self {
            theme_id,
            core_state,
            deck_state,
            matrix_state,
        }
    }

    #[must_use]
    pub fn full_load_stress_for_theme(theme_id: DawThemeId) -> Self {
        let core_state = showcase_control_surface_state();
        let deck_state = ControlSurfaceDeckState::full_load_stress_showcase(theme_id);
        let matrix_state = MidiLearnMatrixState::full_load_stress_showcase(theme_id);
        Self {
            theme_id,
            core_state,
            deck_state,
            matrix_state,
        }
    }

    pub fn set_theme(&mut self, theme_id: DawThemeId) {
        self.theme_id = theme_id;
        self.deck_state.theme_id = theme_id;
        self.matrix_state.theme_id = theme_id;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ControlSurfaceStudioRenderStats {
    pub header_primitives: usize,
    pub deck_stats: ControlSurfaceDeckRenderStats,
    pub matrix_stats: MidiLearnMatrixRenderStats,
    pub total_primitives: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ControlSurfaceStudioSplitLayout {
    pub root_size: Vec2,
    pub header_size: Vec2,
    pub deck_size: Vec2,
    pub matrix_size: Vec2,
}

impl ControlSurfaceStudioSplitLayout {
    #[must_use]
    pub fn compute(viewport_size: Vec2) -> Self {
        let w = if viewport_size.x.is_finite() {
            viewport_size.x.max(1280.0)
        } else {
            1280.0
        };
        let h = if viewport_size.y.is_finite() {
            viewport_size.y.max(1060.0)
        } else {
            1060.0
        };
        let body_h = (h - STUDIO_HEADER_HEIGHT_PX - STUDIO_SPLIT_GAP_PX).max(1008.0);
        let deck_h = ((body_h - STUDIO_SPLIT_GAP_PX) * 0.54).round().max(540.0);
        let matrix_h = (body_h - STUDIO_SPLIT_GAP_PX - deck_h).max(460.0);
        let total_h =
            STUDIO_HEADER_HEIGHT_PX + STUDIO_SPLIT_GAP_PX + deck_h + STUDIO_SPLIT_GAP_PX + matrix_h;
        Self {
            root_size: Vec2::new(w, total_h),
            header_size: Vec2::new(w, STUDIO_HEADER_HEIGHT_PX),
            deck_size: Vec2::new(w, deck_h),
            matrix_size: Vec2::new(w, matrix_h),
        }
    }
}

fn build_studio_header_commands(
    state: &ControlSurfaceStudioWorkspaceState,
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
        Rect::new(16.0, 10.0, 220.0, 24.0),
        COPY_STUDIO_TITLE_ZH,
        16.0,
        Draw2dColor::Token(Token::TEXT_PRIMARY),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(240.0, 14.0, 560.0, 18.0),
        COPY_STUDIO_SUBTITLE_ZH,
        12.0,
        Draw2dColor::Token(Token::TEXT_SECONDARY),
    ));
    let conn_label = if state.deck_state.connected {
        "已联机"
    } else {
        "待机中"
    };
    let binding_count = state.matrix_state.mappings.len();
    let summary = format!(
        "状态 {conn_label} · 映射 {binding_count} 项 · 渲染 {total_primitives_hint}/{CONTROL_SURFACE_STUDIO_COMBINED_MAX_PRIMITIVES}"
    );
    cmds.push(Draw2dCommand::text(
        Rect::new((header_size.x - 420.0).max(800.0), 14.0, 404.0, 18.0),
        summary,
        12.0,
        Draw2dColor::Token(Token::ACCENT),
    ));
    cmds
}

#[must_use]
pub fn measure_control_surface_studio_render_stats(
    state: &ControlSurfaceStudioWorkspaceState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> ControlSurfaceStudioRenderStats {
    let layout = ControlSurfaceStudioSplitLayout::compute(viewport_size);
    let (_, deck_stats) = build_control_surface_deck_commands_with_stats(
        &state.deck_state,
        layout.deck_size,
        theme_id,
    );
    let (_, matrix_stats) = build_midi_learn_matrix_commands_with_stats(
        &state.matrix_state,
        layout.matrix_size,
        theme_id,
    );
    let header_cmds = build_studio_header_commands(
        state,
        layout.header_size,
        deck_stats.total_primitives + matrix_stats.total_primitives + 4,
    );
    let header_primitives = header_cmds.len();
    let total_primitives =
        header_primitives + deck_stats.total_primitives + matrix_stats.total_primitives;

    debug_assert!(deck_stats.total_primitives <= CONTROL_SURFACE_DECK_MAX_PRIMITIVES);
    debug_assert!(matrix_stats.total_primitives <= MIDI_LEARN_MATRIX_MAX_PRIMITIVES);
    debug_assert!(total_primitives <= CONTROL_SURFACE_STUDIO_COMBINED_MAX_PRIMITIVES);
    debug_assert!(total_primitives <= CONTROL_SURFACE_STUDIO_HARD_CEILING_PRIMITIVES);

    ControlSurfaceStudioRenderStats {
        header_primitives,
        deck_stats,
        matrix_stats,
        total_primitives,
    }
}

pub fn build_control_surface_studio_view(
    state: &ControlSurfaceStudioWorkspaceState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> ControlSurfaceStudioRenderStats {
    let layout = ControlSurfaceStudioSplitLayout::compute(viewport_size);
    let theme_id = state.theme_id;

    let (mut deck_cmds, mut deck_stats) = build_control_surface_deck_commands_with_stats(
        &state.deck_state,
        layout.deck_size,
        theme_id,
    );
    let (mut matrix_cmds, mut matrix_stats) = build_midi_learn_matrix_commands_with_stats(
        &state.matrix_state,
        layout.matrix_size,
        theme_id,
    );

    let header_budget = 4_usize;
    let max_body = CONTROL_SURFACE_STUDIO_COMBINED_MAX_PRIMITIVES.saturating_sub(header_budget);
    if deck_cmds.len() + matrix_cmds.len() > max_body {
        let matrix_cap = matrix_cmds.len().min(MIDI_LEARN_MATRIX_MAX_PRIMITIVES);
        matrix_cmds.truncate(matrix_cap);
        let deck_cap = max_body.saturating_sub(matrix_cmds.len());
        deck_cmds.truncate(deck_cap);
        deck_stats.total_primitives = deck_cmds.len();
        matrix_stats.total_primitives = matrix_cmds.len();
    }

    let total_est = header_budget + deck_stats.total_primitives + matrix_stats.total_primitives;
    let header_cmds = build_studio_header_commands(state, layout.header_size, total_est);
    let header_primitives = header_cmds.len();
    let total_primitives =
        header_primitives + deck_stats.total_primitives + matrix_stats.total_primitives;

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_size.x))
        .height(Dim::px(layout.root_size.y))
        .gap(STUDIO_SPLIT_GAP_PX)
        .fill(Token::SURFACE_SUNKEN.raw());

    view.container(KEY_CONTROL_SURFACE_STUDIO_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_CONTROL_SURFACE_STUDIO_HEADER,
            Some(layout.header_size),
            header_cmds,
        );
        root.declare_semantic(
            KEY_CONTROL_SURFACE_STUDIO_HEADER,
            Role::Region,
            COPY_STUDIO_ACC_HEADER_ZH,
        );

        let body_desc = RawNodeDesc::container()
            .column()
            .width(Dim::px(layout.root_size.x))
            .height(Dim::px(
                layout.deck_size.y + STUDIO_SPLIT_GAP_PX + layout.matrix_size.y,
            ))
            .gap(STUDIO_SPLIT_GAP_PX);

        root.container(KEY_CONTROL_SURFACE_STUDIO_BODY, body_desc, |body| {
            body.canvas_draw_list(
                KEY_CONTROL_SURFACE_DECK_CANVAS,
                Some(layout.deck_size),
                deck_cmds,
            );
            body.canvas_draw_list(
                KEY_MIDI_LEARN_MATRIX_CANVAS,
                Some(layout.matrix_size),
                matrix_cmds,
            );
        });
    });

    view.declare_semantic(
        KEY_CONTROL_SURFACE_STUDIO_ROOT,
        Role::Region,
        COPY_STUDIO_ACC_ROOT_ZH,
    );

    ControlSurfaceStudioRenderStats {
        header_primitives,
        deck_stats,
        matrix_stats,
        total_primitives,
    }
}
