use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_daw_core::tonewheel_organ_model::{OrganStudioState, RotarySpeedMode};
use unbound_daw_core::tonewheel_organ_studio_bridge::showcase_organ_studio_state;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::bridge::tonewheel_organ_studio_bridge::sync_views_from_core_state;
use crate::views::organ_drawbar_rotary_canvas_ui::state::KEY_ORGAN_CANVAS_DRAW;
use crate::views::organ_drawbar_rotary_canvas_ui::{
    OrganCanvasRenderStats, OrganCanvasViewState, W4_MAX_PRIMITIVES,
    build_organ_canvas_commands_with_stats,
};
use crate::views::organ_register_console_ui::{
    KEY_ORGAN_CONSOLE_CANVAS, OrganConsoleRenderStats, OrganConsoleViewState,
    W4_W5_COMBINED_BUDGET, W5_MAX_PRIMITIVES, build_organ_console_commands_with_stats,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const ORGAN_STUDIO_COMBINED_MAX_PRIMITIVES: usize = W4_W5_COMBINED_BUDGET;
pub const ORGAN_STUDIO_HARD_CEILING_PRIMITIVES: usize = 2400;
pub const STUDIO_HEADER_HEIGHT_PX: f32 = 44.0;
pub const STUDIO_SPLIT_GAP_PX: f32 = 8.0;

pub const COPY_STUDIO_TITLE_ZH: &str = "电声音轮风琴与旋转音箱工作室";
pub const COPY_STUDIO_SUBTITLE_ZH: &str =
    "九十一音轮电磁发生器 · 双键盘九拉杆音栓 · 扫描颤音合唱 · 电子管前级与双转子物理旋转箱体";
pub const COPY_STUDIO_ACC_ROOT_ZH: &str = "电声音轮风琴与旋转音箱工作室复合工作区";
pub const COPY_STUDIO_ACC_HEADER_ZH: &str = "电声音轮风琴与旋转音箱工作室顶部状态栏";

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

pub const KEY_TONEWHEEL_ORGAN_STUDIO_ROOT: u64 = canvas_key("daw_tonewheel_organ_studio_root");
pub const KEY_TONEWHEEL_ORGAN_STUDIO_HEADER: u64 = canvas_key("daw_tonewheel_organ_studio_header");
pub const KEY_TONEWHEEL_ORGAN_STUDIO_BODY: u64 = canvas_key("daw_tonewheel_organ_studio_body");

#[derive(Debug, Clone, PartialEq)]
pub struct TonewheelOrganStudioWorkspaceState {
    pub theme_id: DawThemeId,
    pub core_state: OrganStudioState,
    pub canvas_state: OrganCanvasViewState,
    pub console_state: OrganConsoleViewState,
}

impl Default for TonewheelOrganStudioWorkspaceState {
    fn default() -> Self {
        Self::showcase_for_theme(DawThemeId::Dark)
    }
}

impl TonewheelOrganStudioWorkspaceState {
    #[must_use]
    pub fn showcase_for_theme(theme_id: DawThemeId) -> Self {
        let core_state = showcase_organ_studio_state();
        let mut canvas_state = OrganCanvasViewState::full_load_showcase();
        let mut console_state = OrganConsoleViewState::full_load_showcase();
        sync_views_from_core_state(&core_state, &mut canvas_state, &mut console_state);
        Self {
            theme_id,
            core_state,
            canvas_state,
            console_state,
        }
    }

    pub fn set_theme(&mut self, theme_id: DawThemeId) {
        self.theme_id = theme_id;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TonewheelOrganStudioRenderStats {
    pub header_primitives: usize,
    pub canvas_stats: OrganCanvasRenderStats,
    pub console_stats: OrganConsoleRenderStats,
    pub total_primitives: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TonewheelOrganStudioSplitLayout {
    pub root_size: Vec2,
    pub header_size: Vec2,
    pub canvas_size: Vec2,
    pub console_size: Vec2,
}

impl TonewheelOrganStudioSplitLayout {
    #[must_use]
    pub fn compute(viewport_size: Vec2) -> Self {
        let w = if viewport_size.x.is_finite() {
            viewport_size.x.max(1280.0)
        } else {
            1280.0
        };
        let h = if viewport_size.y.is_finite() {
            viewport_size.y.max(1020.0)
        } else {
            1020.0
        };
        let body_h = (h - STUDIO_HEADER_HEIGHT_PX - STUDIO_SPLIT_GAP_PX).max(968.0);
        let canvas_h = ((body_h - STUDIO_SPLIT_GAP_PX) * 0.56).max(540.0);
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
    state: &TonewheelOrganStudioWorkspaceState,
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
        15.0,
        Draw2dColor::Token(Token::TEXT_PRIMARY),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(280.0, 14.0, 560.0, 18.0),
        COPY_STUDIO_SUBTITLE_ZH,
        11.5,
        Draw2dColor::Token(Token::TEXT_SECONDARY),
    ));
    let speed_zh = match state.core_state.active_engine().rotary.speed_mode {
        RotarySpeedMode::BrakeStop => "静止制动",
        RotarySpeedMode::ChoraleSlow => "慢速合唱",
        RotarySpeedMode::TremoloFast => "快速颤音",
    };
    let summary = format!(
        "预设 {} · 旋转 {} · 图元 {}/{}",
        state.console_state.active_preset_name_zh,
        speed_zh,
        total_primitives_hint,
        ORGAN_STUDIO_COMBINED_MAX_PRIMITIVES,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new((header_size.x - 420.0).max(850.0), 14.0, 404.0, 18.0),
        summary,
        11.5,
        Draw2dColor::Token(Token::ACCENT),
    ));
    cmds
}

#[must_use]
pub fn measure_tonewheel_organ_studio_render_stats(
    state: &TonewheelOrganStudioWorkspaceState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> TonewheelOrganStudioRenderStats {
    let layout = TonewheelOrganStudioSplitLayout::compute(viewport_size);
    let (_, canvas_stats) = build_organ_canvas_commands_with_stats(
        &state.canvas_state,
        theme_id,
        (layout.canvas_size.x, layout.canvas_size.y),
    );
    let (_, console_stats) = build_organ_console_commands_with_stats(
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

    debug_assert!(canvas_stats.total_primitives <= W4_MAX_PRIMITIVES);
    debug_assert!(console_stats.total_primitives <= W5_MAX_PRIMITIVES);
    debug_assert!(total_primitives <= ORGAN_STUDIO_HARD_CEILING_PRIMITIVES);

    TonewheelOrganStudioRenderStats {
        header_primitives,
        canvas_stats,
        console_stats,
        total_primitives,
    }
}

pub fn build_tonewheel_organ_studio_view(
    state: &TonewheelOrganStudioWorkspaceState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> TonewheelOrganStudioRenderStats {
    let layout = TonewheelOrganStudioSplitLayout::compute(viewport_size);
    let theme_id = state.theme_id;

    let (mut canvas_cmds, mut canvas_stats) = build_organ_canvas_commands_with_stats(
        &state.canvas_state,
        theme_id,
        (layout.canvas_size.x, layout.canvas_size.y),
    );
    let (mut console_cmds, mut console_stats) = build_organ_console_commands_with_stats(
        &state.console_state,
        theme_id,
        (layout.console_size.x, layout.console_size.y),
    );

    let header_budget = 4usize;
    let max_body = ORGAN_STUDIO_COMBINED_MAX_PRIMITIVES.saturating_sub(header_budget);
    if canvas_cmds.len() + console_cmds.len() > max_body {
        let console_cap = console_cmds.len().min(W5_MAX_PRIMITIVES);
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

    view.container(KEY_TONEWHEEL_ORGAN_STUDIO_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_TONEWHEEL_ORGAN_STUDIO_HEADER,
            Some(layout.header_size),
            header_cmds,
        );
        root.declare_semantic(
            KEY_TONEWHEEL_ORGAN_STUDIO_HEADER,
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

        root.container(KEY_TONEWHEEL_ORGAN_STUDIO_BODY, body_desc, |body| {
            body.canvas_draw_list(KEY_ORGAN_CANVAS_DRAW, Some(layout.canvas_size), canvas_cmds);
            body.canvas_draw_list(
                KEY_ORGAN_CONSOLE_CANVAS,
                Some(layout.console_size),
                console_cmds,
            );
        });
    });

    view.declare_semantic(
        KEY_TONEWHEEL_ORGAN_STUDIO_ROOT,
        Role::Region,
        COPY_STUDIO_ACC_ROOT_ZH,
    );

    TonewheelOrganStudioRenderStats {
        header_primitives,
        canvas_stats,
        console_stats,
        total_primitives,
    }
}
