use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_daw_core::electric_piano_model::ElectricPianoStudioState;
use unbound_daw_core::electric_piano_studio_bridge::{
    apply_commercial_preset_to_state, default_commercial_studio_state,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::bridge::electric_piano_studio_bridge::sync_views_from_core_state;
use crate::views::epno_pickup_action_canvas_ui::state::KEY_EPNO_CANVAS_DRAW;
use crate::views::epno_pickup_action_canvas_ui::{
    EPNO_W4_PRIMITIVE_BUDGET, EpnoCanvasModelKind, EpnoCanvasRenderStats, EpnoPickupCanvasState,
    build_epno_canvas_commands_with_stats,
};
use crate::views::epno_voicing_console_ui::{
    EPNO_W5_PRIMITIVE_BUDGET, EpnoConsoleRenderStats, EpnoConsoleState, KEY_EPNO_CONSOLE_CANVAS,
    build_epno_voicing_console_commands_with_stats, commercial_epno_presets,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const EPNO_STUDIO_COMBINED_MAX_PRIMITIVES: usize = 2350;
pub const EPNO_STUDIO_HARD_CEILING_PRIMITIVES: usize = 2400;
pub const EPNO_STUDIO_HEADER_HEIGHT_PX: f32 = 44.0;
pub const EPNO_STUDIO_SPLIT_GAP_PX: f32 = 10.0;

pub const COPY_STUDIO_TITLE_ZH: &str = "经典机电电钢工作室";
pub const COPY_STUDIO_SUBTITLE_ZH: &str =
    "音叉簧片拾音几何画布 · 非对称偶极谐波曲线 · 电子管前级颤音 · 二十四组商用音色";
pub const COPY_STUDIO_ACC_ROOT_ZH: &str = "经典机电电钢复合工作区";
pub const COPY_STUDIO_ACC_HEADER_ZH: &str = "经典机电电钢状态栏";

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

pub const KEY_ELECTRIC_PIANO_STUDIO_ROOT: u64 = canvas_key("daw_electric_piano_studio_root");
pub const KEY_ELECTRIC_PIANO_STUDIO_HEADER: u64 = canvas_key("daw_electric_piano_studio_header");
pub const KEY_ELECTRIC_PIANO_STUDIO_BODY: u64 = canvas_key("daw_electric_piano_studio_body");

#[derive(Debug, Clone, PartialEq)]
pub struct ElectricPianoStudioWorkspaceState {
    pub theme_id: DawThemeId,
    pub core_state: ElectricPianoStudioState,
    pub canvas_state: EpnoPickupCanvasState,
    pub console_state: EpnoConsoleState,
}

impl Default for ElectricPianoStudioWorkspaceState {
    fn default() -> Self {
        Self::showcase_for_theme(DawThemeId::Dark)
    }
}

impl ElectricPianoStudioWorkspaceState {
    #[must_use]
    pub fn showcase_for_theme(theme_id: DawThemeId) -> Self {
        let mut core_state = default_commercial_studio_state();
        let (preset_id, canvas_model) = match theme_id {
            DawThemeId::Dark => (2_u16, EpnoCanvasModelKind::MarkI1978Bark),
            DawThemeId::Light => (1_u16, EpnoCanvasModelKind::Stage1973Tine),
            DawThemeId::WarmAnalog => (5_u16, EpnoCanvasModelKind::Reed200AClassic),
            DawThemeId::HighContrast => (13_u16, EpnoCanvasModelKind::ClavinetD6Funk),
        };
        let _ = apply_commercial_preset_to_state(&mut core_state, preset_id);
        let mut canvas_state = EpnoPickupCanvasState::for_model(canvas_model);
        canvas_state.theme_id = theme_id;
        let mut console_state = EpnoConsoleState::full_load_showcase(theme_id);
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
        self.canvas_state.theme_id = theme_id;
        self.console_state.theme_id = theme_id;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ElectricPianoStudioRenderStats {
    pub header_primitives: usize,
    pub canvas_stats: EpnoCanvasRenderStats,
    pub console_stats: EpnoConsoleRenderStats,
    pub total_primitives: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElectricPianoStudioLayout {
    pub root_size: Vec2,
    pub header_size: Vec2,
    pub canvas_size: Vec2,
    pub console_size: Vec2,
}

impl ElectricPianoStudioLayout {
    #[must_use]
    pub fn compute(viewport_size: Vec2) -> Self {
        let w = if viewport_size.x.is_finite() {
            viewport_size.x.max(1280.0)
        } else {
            1440.0
        };
        let h = if viewport_size.y.is_finite() {
            viewport_size.y.max(920.0)
        } else {
            1020.0
        };
        let body_h = (h - EPNO_STUDIO_HEADER_HEIGHT_PX - EPNO_STUDIO_SPLIT_GAP_PX * 2.0).max(840.0);
        let canvas_h = (body_h * 0.56).round().max(480.0);
        let console_h = (body_h - canvas_h).max(360.0);
        let total_h =
            EPNO_STUDIO_HEADER_HEIGHT_PX + EPNO_STUDIO_SPLIT_GAP_PX * 2.0 + canvas_h + console_h;
        Self {
            root_size: Vec2::new(w, total_h),
            header_size: Vec2::new(w, EPNO_STUDIO_HEADER_HEIGHT_PX),
            canvas_size: Vec2::new(w, canvas_h),
            console_size: Vec2::new(w, console_h),
        }
    }
}

fn build_studio_header_commands(
    state: &ElectricPianoStudioWorkspaceState,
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
    let presets = commercial_epno_presets();
    let active_idx = state.console_state.active().active_preset_index % presets.len();
    let preset_item = presets[active_idx];
    let summary = format!(
        "当前音色 {} · 分类 {} · 活跃复音 {} · 图元 {}/{}",
        preset_item.name,
        preset_item.category_name,
        state.canvas_state.telemetry.active_voices,
        total_primitives_hint,
        EPNO_STUDIO_COMBINED_MAX_PRIMITIVES,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new((header_size.x - 520.0).max(810.0), 14.0, 504.0, 18.0),
        summary,
        12.0,
        Draw2dColor::Token(Token::ACCENT),
    ));
    cmds
}

#[must_use]
pub fn measure_electric_piano_studio_render_stats(
    state: &ElectricPianoStudioWorkspaceState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> ElectricPianoStudioRenderStats {
    let layout = ElectricPianoStudioLayout::compute(viewport_size);
    let mut canvas_state = state.canvas_state.clone();
    canvas_state.theme_id = theme_id;
    let (_, canvas_stats) =
        build_epno_canvas_commands_with_stats(&canvas_state, layout.canvas_size);

    let mut console_state = state.console_state.clone();
    console_state.theme_id = theme_id;
    let (_, console_stats) =
        build_epno_voicing_console_commands_with_stats(&console_state, layout.console_size);

    let header_cmds = build_studio_header_commands(
        state,
        layout.header_size,
        canvas_stats.total_primitives + console_stats.total_primitives + 4,
    );
    let header_primitives = header_cmds.len();
    let total_primitives =
        header_primitives + canvas_stats.total_primitives + console_stats.total_primitives;

    debug_assert!(canvas_stats.total_primitives <= EPNO_W4_PRIMITIVE_BUDGET);
    debug_assert!(console_stats.total_primitives <= EPNO_W5_PRIMITIVE_BUDGET);
    debug_assert!(total_primitives <= EPNO_STUDIO_HARD_CEILING_PRIMITIVES);

    ElectricPianoStudioRenderStats {
        header_primitives,
        canvas_stats,
        console_stats,
        total_primitives,
    }
}

pub fn build_electric_piano_studio_view(
    state: &ElectricPianoStudioWorkspaceState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> ElectricPianoStudioRenderStats {
    let layout = ElectricPianoStudioLayout::compute(viewport_size);
    let theme_id = state.theme_id;

    let mut canvas_state = state.canvas_state.clone();
    canvas_state.theme_id = theme_id;
    let (mut canvas_cmds, mut canvas_stats) =
        build_epno_canvas_commands_with_stats(&canvas_state, layout.canvas_size);

    let mut console_state = state.console_state.clone();
    console_state.theme_id = theme_id;
    let (mut console_cmds, mut console_stats) =
        build_epno_voicing_console_commands_with_stats(&console_state, layout.console_size);

    let header_budget = 4usize;
    let max_body = EPNO_STUDIO_COMBINED_MAX_PRIMITIVES.saturating_sub(header_budget);
    if canvas_cmds.len() + console_cmds.len() > max_body {
        let console_cap = console_cmds.len().min(EPNO_W5_PRIMITIVE_BUDGET);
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
        .gap(EPNO_STUDIO_SPLIT_GAP_PX)
        .fill(Token::SURFACE_SUNKEN.raw());

    view.container(KEY_ELECTRIC_PIANO_STUDIO_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_ELECTRIC_PIANO_STUDIO_HEADER,
            Some(layout.header_size),
            header_cmds,
        );
        root.declare_semantic(
            KEY_ELECTRIC_PIANO_STUDIO_HEADER,
            Role::Region,
            COPY_STUDIO_ACC_HEADER_ZH,
        );

        let body_desc = RawNodeDesc::container()
            .column()
            .width(Dim::px(layout.root_size.x))
            .height(Dim::px(
                layout.canvas_size.y + EPNO_STUDIO_SPLIT_GAP_PX + layout.console_size.y,
            ))
            .gap(EPNO_STUDIO_SPLIT_GAP_PX);

        root.container(KEY_ELECTRIC_PIANO_STUDIO_BODY, body_desc, |body| {
            body.canvas_draw_list(KEY_EPNO_CANVAS_DRAW, Some(layout.canvas_size), canvas_cmds);
            body.canvas_draw_list(
                KEY_EPNO_CONSOLE_CANVAS,
                Some(layout.console_size),
                console_cmds,
            );
        });
    });

    view.declare_semantic(
        KEY_ELECTRIC_PIANO_STUDIO_ROOT,
        Role::Region,
        COPY_STUDIO_ACC_ROOT_ZH,
    );

    ElectricPianoStudioRenderStats {
        header_primitives,
        canvas_stats,
        console_stats,
        total_primitives,
    }
}
