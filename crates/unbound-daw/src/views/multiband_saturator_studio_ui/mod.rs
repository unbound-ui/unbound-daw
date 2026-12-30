use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_daw_core::multiband_saturator_bridge::apply_commercial_preset_to_studio;
use unbound_daw_core::multiband_saturator_model::{AbSlot, SaturatorStudioState};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::bridge::multiband_saturator_bridge::sync_views_from_studio_state;
use crate::views::multiband_exciter_canvas_ui::state::KEY_SATEXC_CANVAS_DRAW;
use crate::views::multiband_exciter_canvas_ui::{
    ExciterCanvasRenderStats, ExciterCanvasViewState, W4_MAX_PRIMITIVES,
    build_exciter_canvas_commands_with_stats,
};
use crate::views::saturator_topology_console_ui::{
    KEY_SATURATOR_CONSOLE_CANVAS, SaturatorConsoleRenderStats, SaturatorConsoleViewState,
    W4_W5_COMBINED_BUDGET, W5_MAX_PRIMITIVES, build_saturator_console_commands_with_stats,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const MULTIBAND_SATURATOR_STUDIO_TARGET_BUDGET: usize = W4_W5_COMBINED_BUDGET;
pub const MULTIBAND_SATURATOR_STUDIO_HARD_CEILING: usize = 2400;
pub const STUDIO_HEADER_HEIGHT_PX: f32 = 44.0;
pub const STUDIO_SPLIT_GAP_PX: f32 = 10.0;

pub const COPY_STUDIO_TITLE_ZH: &str = "多段谐波激励与电子管饱和工作室";
pub const COPY_STUDIO_SUBTITLE_ZH: &str = "四段分频频谱画布 · 实时转移曲线 · 六电路拓扑激励控制台";
pub const COPY_STUDIO_ACC_ROOT_ZH: &str = "多段谐波激励与电子管饱和工作室复合工作区";
pub const COPY_STUDIO_ACC_HEADER_ZH: &str = "多段谐波激励与电子管饱和工作室状态栏";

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

pub const KEY_MULTIBAND_SATURATOR_STUDIO_ROOT: u64 =
    canvas_key("daw_multiband_saturator_studio_root");
pub const KEY_MULTIBAND_SATURATOR_STUDIO_HEADER: u64 =
    canvas_key("daw_multiband_saturator_studio_header");
pub const KEY_MULTIBAND_SATURATOR_STUDIO_BODY: u64 =
    canvas_key("daw_multiband_saturator_studio_body");

#[derive(Debug, Clone, PartialEq)]
pub struct MultibandSaturatorStudioWorkspaceState {
    pub theme_id: DawThemeId,
    pub studio_state: SaturatorStudioState,
    pub canvas_state: ExciterCanvasViewState,
    pub console_state: SaturatorConsoleViewState,
}

impl Default for MultibandSaturatorStudioWorkspaceState {
    fn default() -> Self {
        Self::showcase_for_theme(DawThemeId::Dark)
    }
}

impl MultibandSaturatorStudioWorkspaceState {
    #[must_use]
    pub fn showcase_for_theme(theme_id: DawThemeId) -> Self {
        let mut studio_state = SaturatorStudioState::default();
        let preset_id = match theme_id {
            DawThemeId::Dark => 1,
            DawThemeId::Light => 6,
            DawThemeId::WarmAnalog => 10,
            DawThemeId::HighContrast => 17,
        };
        let _ = apply_commercial_preset_to_studio(&mut studio_state, preset_id);
        studio_state.selected_band = 1;
        if matches!(theme_id, DawThemeId::WarmAnalog) {
            studio_state.copy_active_to_inactive();
            studio_state.switch_slot(AbSlot::SlotB);
        }
        let mut canvas_state = ExciterCanvasViewState::full_load_showcase();
        let mut console_state = SaturatorConsoleViewState::full_load_showcase();
        sync_views_from_studio_state(&studio_state, &mut canvas_state, &mut console_state);
        Self {
            theme_id,
            studio_state,
            canvas_state,
            console_state,
        }
    }

    pub fn set_theme(&mut self, theme_id: DawThemeId) {
        self.theme_id = theme_id;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MultibandSaturatorStudioRenderStats {
    pub header_primitives: usize,
    pub canvas_stats: ExciterCanvasRenderStats,
    pub console_stats: SaturatorConsoleRenderStats,
    pub total_primitives: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MultibandSaturatorStudioSplitLayout {
    pub root_size: Vec2,
    pub header_size: Vec2,
    pub canvas_size: Vec2,
    pub console_size: Vec2,
}

impl MultibandSaturatorStudioSplitLayout {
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
        let canvas_h = (body_h * 0.52).max(400.0);
        let console_h = (body_h - canvas_h).max(360.0);
        let total_h = STUDIO_HEADER_HEIGHT_PX + STUDIO_SPLIT_GAP_PX * 2.0 + canvas_h + console_h;
        Self {
            root_size: Vec2::new(w, total_h),
            header_size: Vec2::new(w, STUDIO_HEADER_HEIGHT_PX),
            canvas_size: Vec2::new(w, canvas_h),
            console_size: Vec2::new(w, console_h),
        }
    }
}

fn build_studio_header_commands(
    state: &MultibandSaturatorStudioWorkspaceState,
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
        Rect::new(16.0, 10.0, 290.0, 24.0),
        COPY_STUDIO_TITLE_ZH,
        16.0,
        Draw2dColor::Token(Token::TEXT_PRIMARY),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(314.0, 14.0, 440.0, 18.0),
        COPY_STUDIO_SUBTITLE_ZH,
        12.0,
        Draw2dColor::Token(Token::TEXT_SECONDARY),
    ));
    let slot_label = if state.console_state.active_slot == 1 {
        "槽位 B"
    } else {
        "槽位 A"
    };
    let phase_label = if state.console_state.linear_phase {
        "线性相位"
    } else {
        "最小相位"
    };
    let summary = format!(
        "{} · {} · 谐波失真 {:.1}% · 图元 {}/{}",
        slot_label,
        phase_label,
        state.canvas_state.total_thd_pct.clamp(0.0, 99.9),
        total_primitives_hint,
        MULTIBAND_SATURATOR_STUDIO_TARGET_BUDGET,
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
pub fn measure_multiband_saturator_studio_render_stats(
    state: &MultibandSaturatorStudioWorkspaceState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> MultibandSaturatorStudioRenderStats {
    let layout = MultibandSaturatorStudioSplitLayout::compute(viewport_size);
    let (_, canvas_stats) = build_exciter_canvas_commands_with_stats(
        &state.canvas_state,
        theme_id,
        (layout.canvas_size.x, layout.canvas_size.y),
    );
    let (_, console_stats) = build_saturator_console_commands_with_stats(
        &state.console_state,
        theme_id,
        (layout.console_size.x, layout.console_size.y),
    );
    let header_cmds = build_studio_header_commands(
        state,
        layout.header_size,
        4 + canvas_stats.total_primitives + console_stats.total_primitives,
    );
    let header_primitives = header_cmds.len();
    let total_primitives =
        header_primitives + canvas_stats.total_primitives + console_stats.total_primitives;

    debug_assert!(canvas_stats.total_primitives <= W4_MAX_PRIMITIVES);
    debug_assert!(console_stats.total_primitives <= W5_MAX_PRIMITIVES);
    debug_assert!(total_primitives <= MULTIBAND_SATURATOR_STUDIO_HARD_CEILING);

    MultibandSaturatorStudioRenderStats {
        header_primitives,
        canvas_stats,
        console_stats,
        total_primitives,
    }
}

pub fn build_multiband_saturator_studio_view(
    state: &MultibandSaturatorStudioWorkspaceState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> MultibandSaturatorStudioRenderStats {
    let layout = MultibandSaturatorStudioSplitLayout::compute(viewport_size);
    let theme_id = state.theme_id;

    let (canvas_cmds, canvas_stats) = build_exciter_canvas_commands_with_stats(
        &state.canvas_state,
        theme_id,
        (layout.canvas_size.x, layout.canvas_size.y),
    );
    let (console_cmds, console_stats) = build_saturator_console_commands_with_stats(
        &state.console_state,
        theme_id,
        (layout.console_size.x, layout.console_size.y),
    );

    let total_est = 4 + canvas_stats.total_primitives + console_stats.total_primitives;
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

    view.container(KEY_MULTIBAND_SATURATOR_STUDIO_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_MULTIBAND_SATURATOR_STUDIO_HEADER,
            Some(layout.header_size),
            header_cmds,
        );
        root.declare_semantic(
            KEY_MULTIBAND_SATURATOR_STUDIO_HEADER,
            Role::Region,
            COPY_STUDIO_ACC_HEADER_ZH,
        );

        let body_desc = RawNodeDesc::container()
            .column()
            .width(Dim::px(layout.root_size.x))
            .height(Dim::px(
                layout.canvas_size.y + STUDIO_SPLIT_GAP_PX + layout.console_size.y,
            ))
            .gap(STUDIO_SPLIT_GAP_PX);

        root.container(KEY_MULTIBAND_SATURATOR_STUDIO_BODY, body_desc, |body| {
            body.canvas_draw_list(
                KEY_SATEXC_CANVAS_DRAW,
                Some(layout.canvas_size),
                canvas_cmds,
            );
            body.canvas_draw_list(
                KEY_SATURATOR_CONSOLE_CANVAS,
                Some(layout.console_size),
                console_cmds,
            );
        });
    });

    view.declare_semantic(
        KEY_MULTIBAND_SATURATOR_STUDIO_ROOT,
        Role::Region,
        COPY_STUDIO_ACC_ROOT_ZH,
    );

    MultibandSaturatorStudioRenderStats {
        header_primitives,
        canvas_stats,
        console_stats,
        total_primitives,
    }
}
