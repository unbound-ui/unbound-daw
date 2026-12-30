use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_daw_core::analog_filterbank_model::{AbSlot, AnalogFilterbankStudioState};
use unbound_daw_core::analog_filterbank_studio_bridge::showcase_analog_filterbank_studio_state;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::bridge::analog_filterbank_studio_bridge::sync_views_from_core_state;
use crate::views::analog_filter_mod_console_ui::{
    ANAFILT_W4_W5_COMBINED_BUDGET, ANAFILT_W5_MAX_PRIMITIVES, AnalogFilterConsoleRenderStats,
    AnalogFilterConsoleViewState, KEY_ANAFILT_CONSOLE_CANVAS,
    build_analog_filter_console_commands_with_stats,
};
use crate::views::analog_filter_response_canvas_ui::{
    ANAFILT_W4_MAX_PRIMITIVES, AnalogFilterCanvasRenderStats, AnalogFilterCanvasViewState,
    KEY_ANAFILT_CANVAS_DRAW, build_analog_filter_canvas_commands_with_stats,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const ANAFILT_STUDIO_COMBINED_MAX_PRIMITIVES: usize = ANAFILT_W4_W5_COMBINED_BUDGET;
pub const ANAFILT_STUDIO_HARD_CEILING_PRIMITIVES: usize = 2400;
pub const STUDIO_HEADER_HEIGHT_PX: f32 = 44.0;
pub const STUDIO_SPLIT_GAP_PX: f32 = 8.0;

pub const COPY_STUDIO_TITLE_ZH: &str = "模拟滤波器组工作室";
pub const COPY_STUDIO_SUBTITLE_ZH: &str =
    "四节点经典电路建模 · 十六步律动调制 · 五元音共振峰变形 · 立体声与中侧拓扑";
pub const COPY_STUDIO_ACC_ROOT_ZH: &str = "模拟滤波器组工作室复合工作区";
pub const COPY_STUDIO_ACC_HEADER_ZH: &str = "模拟滤波器组工作室顶部状态栏";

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

pub const KEY_ANAFILT_STUDIO_ROOT: u64 = studio_key("daw_analog_filterbank_studio_root");
pub const KEY_ANAFILT_STUDIO_HEADER: u64 = studio_key("daw_analog_filterbank_studio_header");
pub const KEY_ANAFILT_STUDIO_BODY: u64 = studio_key("daw_analog_filterbank_studio_body");

#[derive(Debug, Clone, PartialEq)]
pub struct AnalogFilterbankStudioWorkspaceState {
    pub theme_id: DawThemeId,
    pub core_state: AnalogFilterbankStudioState,
    pub canvas_state: AnalogFilterCanvasViewState,
    pub console_state: AnalogFilterConsoleViewState,
}

impl Default for AnalogFilterbankStudioWorkspaceState {
    fn default() -> Self {
        Self::showcase_for_theme(DawThemeId::Dark)
    }
}

impl AnalogFilterbankStudioWorkspaceState {
    #[must_use]
    pub fn showcase_for_theme(theme_id: DawThemeId) -> Self {
        let core_state = showcase_analog_filterbank_studio_state();
        let mut canvas_state = AnalogFilterCanvasViewState::full_load_showcase();
        let mut console_state = AnalogFilterConsoleViewState::full_load_showcase();
        sync_views_from_core_state(&core_state, &mut canvas_state, &mut console_state, 48_000.0);
        canvas_state.envelope_level = 0.68;
        canvas_state.lfo_value = 0.42;
        canvas_state.active_step = 4;
        canvas_state.input_peak_l = 0.74;
        canvas_state.input_peak_r = 0.69;
        canvas_state.output_peak_l = 0.86;
        canvas_state.output_peak_r = 0.81;
        canvas_state.nodes[0].effective_cutoff_hz = 145.0;
        canvas_state.nodes[1].effective_cutoff_hz = 1_680.0;
        canvas_state.nodes[2].effective_cutoff_hz = 2_050.0;
        canvas_state.nodes[3].effective_cutoff_hz = 9_400.0;
        Self {
            theme_id,
            core_state,
            canvas_state,
            console_state,
        }
    }

    #[must_use]
    pub fn full_load_stress_for_theme(theme_id: DawThemeId) -> Self {
        Self::showcase_for_theme(theme_id)
    }

    pub fn set_theme(&mut self, theme_id: DawThemeId) {
        self.theme_id = theme_id;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnalogFilterbankStudioRenderStats {
    pub header_primitives: usize,
    pub canvas_stats: AnalogFilterCanvasRenderStats,
    pub console_stats: AnalogFilterConsoleRenderStats,
    pub total_primitives: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnalogFilterbankStudioSplitLayout {
    pub root_size: Vec2,
    pub header_size: Vec2,
    pub canvas_size: Vec2,
    pub console_size: Vec2,
}

impl AnalogFilterbankStudioSplitLayout {
    #[must_use]
    pub fn compute(viewport_size: Vec2) -> Self {
        let w = if viewport_size.x.is_finite() {
            viewport_size.x.max(1280.0)
        } else {
            1280.0
        };
        let h = if viewport_size.y.is_finite() {
            viewport_size.y.max(1040.0)
        } else {
            1040.0
        };
        let body_h = (h - STUDIO_HEADER_HEIGHT_PX - STUDIO_SPLIT_GAP_PX).max(988.0);
        let canvas_h = ((body_h - STUDIO_SPLIT_GAP_PX) * 0.57).round().max(540.0);
        let console_h = (body_h - STUDIO_SPLIT_GAP_PX - canvas_h).max(420.0);
        let total_h = STUDIO_HEADER_HEIGHT_PX
            + STUDIO_SPLIT_GAP_PX
            + canvas_h
            + STUDIO_SPLIT_GAP_PX
            + console_h;
        Self {
            root_size: Vec2::new(w, total_h),
            header_size: Vec2::new(w, STUDIO_HEADER_HEIGHT_PX),
            canvas_size: Vec2::new(w, canvas_h),
            console_size: Vec2::new(w, console_h),
        }
    }
}

fn build_studio_header_commands(
    state: &AnalogFilterbankStudioWorkspaceState,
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
        Rect::new(16.0, 10.0, 210.0, 24.0),
        COPY_STUDIO_TITLE_ZH,
        16.0,
        Draw2dColor::Token(Token::TEXT_PRIMARY),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(230.0, 14.0, 560.0, 18.0),
        COPY_STUDIO_SUBTITLE_ZH,
        12.0,
        Draw2dColor::Token(Token::TEXT_SECONDARY),
    ));
    let slot_label = match state.core_state.active_slot {
        AbSlot::SlotA => "槽位甲",
        AbSlot::SlotB => "槽位乙",
    };
    let active_nodes = state
        .core_state
        .active_engine()
        .nodes
        .iter()
        .filter(|n| n.enabled)
        .count();
    let summary = format!(
        "当前 {slot_label} · 启用节点 {active_nodes}/4 · 图元 {total_primitives_hint}/{ANAFILT_STUDIO_COMBINED_MAX_PRIMITIVES}"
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
pub fn measure_analog_filterbank_studio_render_stats(
    state: &AnalogFilterbankStudioWorkspaceState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> AnalogFilterbankStudioRenderStats {
    let layout = AnalogFilterbankStudioSplitLayout::compute(viewport_size);
    let (_, canvas_stats) = build_analog_filter_canvas_commands_with_stats(
        &state.canvas_state,
        theme_id,
        (layout.canvas_size.x, layout.canvas_size.y),
    );
    let (_, console_stats) = build_analog_filter_console_commands_with_stats(
        &state.console_state,
        theme_id,
        (layout.console_size.x, layout.console_size.y),
    );
    let header_cmds = build_studio_header_commands(
        state,
        layout.header_size,
        canvas_stats.total_primitives + console_stats.total_primitives + 4,
    );
    let header_primitives = header_cmds.len();
    let total_primitives =
        header_primitives + canvas_stats.total_primitives + console_stats.total_primitives;

    debug_assert!(canvas_stats.total_primitives <= ANAFILT_W4_MAX_PRIMITIVES);
    debug_assert!(console_stats.total_primitives <= ANAFILT_W5_MAX_PRIMITIVES);
    debug_assert!(total_primitives <= ANAFILT_STUDIO_COMBINED_MAX_PRIMITIVES);
    debug_assert!(total_primitives <= ANAFILT_STUDIO_HARD_CEILING_PRIMITIVES);

    AnalogFilterbankStudioRenderStats {
        header_primitives,
        canvas_stats,
        console_stats,
        total_primitives,
    }
}

pub fn build_analog_filterbank_studio_view(
    state: &AnalogFilterbankStudioWorkspaceState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> AnalogFilterbankStudioRenderStats {
    let layout = AnalogFilterbankStudioSplitLayout::compute(viewport_size);
    let theme_id = state.theme_id;

    let (mut canvas_cmds, mut canvas_stats) = build_analog_filter_canvas_commands_with_stats(
        &state.canvas_state,
        theme_id,
        (layout.canvas_size.x, layout.canvas_size.y),
    );
    let (mut console_cmds, mut console_stats) = build_analog_filter_console_commands_with_stats(
        &state.console_state,
        theme_id,
        (layout.console_size.x, layout.console_size.y),
    );

    let header_budget = 4usize;
    let max_body = ANAFILT_STUDIO_COMBINED_MAX_PRIMITIVES.saturating_sub(header_budget);
    if canvas_cmds.len() + console_cmds.len() > max_body {
        let console_cap = console_cmds.len().min(ANAFILT_W5_MAX_PRIMITIVES);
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

    view.container(KEY_ANAFILT_STUDIO_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_ANAFILT_STUDIO_HEADER,
            Some(layout.header_size),
            header_cmds,
        );
        root.declare_semantic(
            KEY_ANAFILT_STUDIO_HEADER,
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

        root.container(KEY_ANAFILT_STUDIO_BODY, body_desc, |body| {
            body.canvas_draw_list(
                KEY_ANAFILT_CANVAS_DRAW,
                Some(layout.canvas_size),
                canvas_cmds,
            );
            body.canvas_draw_list(
                KEY_ANAFILT_CONSOLE_CANVAS,
                Some(layout.console_size),
                console_cmds,
            );
        });
    });

    view.declare_semantic(
        KEY_ANAFILT_STUDIO_ROOT,
        Role::Region,
        COPY_STUDIO_ACC_ROOT_ZH,
    );

    AnalogFilterbankStudioRenderStats {
        header_primitives,
        canvas_stats,
        console_stats,
        total_primitives,
    }
}
