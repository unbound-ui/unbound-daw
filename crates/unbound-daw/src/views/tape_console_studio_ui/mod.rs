use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_daw_core::analog_calibration_planner::AnalogCalibrationPlan;
use unbound_daw_core::tape_console_model::TapeConsoleStudioState;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::console_bus_rack_ui::{
    CONSOLE_BUS_RACK_MAX_PRIMITIVES, ConsoleBusRackRenderStats, ConsoleBusRackState,
    ConsoleBusRackView, KEY_CONSOLE_BUS_RACK_CANVAS,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};
use crate::views::tape_transport_deck_ui::{
    KEY_TAPE_TRANSPORT_DECK_CANVAS, TAPE_TRANSPORT_DECK_MAX_PRIMITIVES,
    TapeTransportDeckRenderStats, TapeTransportDeckState,
    build_tape_transport_deck_commands_with_stats,
};

pub const TAPE_CONSOLE_STUDIO_COMBINED_MAX_PRIMITIVES: usize = 2350;
pub const TAPE_CONSOLE_STUDIO_HARD_CEILING_PRIMITIVES: usize = 2400;
pub const STUDIO_HEADER_HEIGHT_PX: f32 = 44.0;
pub const STUDIO_SPLIT_GAP_PX: f32 = 10.0;

pub const COPY_STUDIO_TITLE_ZH: &str = "模拟磁带与控台工作室";
pub const COPY_STUDIO_SUBTITLE_ZH: &str = "多轨磁滞饱和 · 模拟控台母线校准 · 实时/离线一致";
pub const COPY_STUDIO_ACC_ROOT_ZH: &str = "模拟磁带与控台工作室复合工作区";
pub const COPY_STUDIO_ACC_HEADER_ZH: &str = "模拟磁带与控台工作室状态栏";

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

pub const KEY_TAPE_CONSOLE_STUDIO_ROOT: u64 = canvas_key("daw_tape_console_studio_root");
pub const KEY_TAPE_CONSOLE_STUDIO_HEADER: u64 = canvas_key("daw_tape_console_studio_header");
pub const KEY_TAPE_CONSOLE_STUDIO_BODY: u64 = canvas_key("daw_tape_console_studio_body");

#[derive(Debug, Clone, PartialEq)]
pub struct TapeConsoleStudioWorkspaceState {
    pub theme_id: DawThemeId,
    pub studio_state: TapeConsoleStudioState,
    pub deck_state: TapeTransportDeckState,
    pub rack_state: ConsoleBusRackState,
    pub last_calibration_plan: Option<AnalogCalibrationPlan>,
}

impl Default for TapeConsoleStudioWorkspaceState {
    fn default() -> Self {
        Self::showcase_for_theme(DawThemeId::Dark)
    }
}

impl TapeConsoleStudioWorkspaceState {
    #[must_use]
    pub fn showcase_for_theme(theme_id: DawThemeId) -> Self {
        let deck_state = match theme_id {
            DawThemeId::WarmAnalog => TapeTransportDeckState::vintage_7_5ips_showcase(theme_id),
            DawThemeId::HighContrast => {
                TapeTransportDeckState::recording_30ips_hot_showcase(theme_id)
            }
            DawThemeId::Dark | DawThemeId::Light => {
                TapeTransportDeckState::playback_15ips_showcase(theme_id)
            }
        };
        let rack_state = match theme_id {
            DawThemeId::WarmAnalog => ConsoleBusRackState::demo_tube_ab_compare(theme_id),
            DawThemeId::Dark | DawThemeId::Light | DawThemeId::HighContrast => {
                ConsoleBusRackState::demo_full_load(theme_id)
            }
        };
        Self {
            theme_id,
            studio_state: TapeConsoleStudioState::default(),
            deck_state,
            rack_state,
            last_calibration_plan: None,
        }
    }

    pub fn set_theme(&mut self, theme_id: DawThemeId) {
        self.theme_id = theme_id;
        self.deck_state.theme_id = theme_id;
        self.rack_state.theme_id = theme_id;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TapeConsoleStudioRenderStats {
    pub header_primitives: usize,
    pub deck_stats: TapeTransportDeckRenderStats,
    pub rack_stats: ConsoleBusRackRenderStats,
    pub total_primitives: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TapeConsoleStudioSplitLayout {
    pub root_size: Vec2,
    pub header_size: Vec2,
    pub deck_size: Vec2,
    pub rack_size: Vec2,
}

impl TapeConsoleStudioSplitLayout {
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
        let deck_w = ((w - STUDIO_SPLIT_GAP_PX) * 0.56).max(900.0);
        let rack_w = (w - STUDIO_SPLIT_GAP_PX - deck_w).max(640.0);
        let total_w = deck_w + STUDIO_SPLIT_GAP_PX + rack_w;
        Self {
            root_size: Vec2::new(
                total_w,
                STUDIO_HEADER_HEIGHT_PX + STUDIO_SPLIT_GAP_PX + body_h,
            ),
            header_size: Vec2::new(total_w, STUDIO_HEADER_HEIGHT_PX),
            deck_size: Vec2::new(deck_w, body_h),
            rack_size: Vec2::new(rack_w, body_h),
        }
    }
}

fn build_studio_header_commands(
    state: &TapeConsoleStudioWorkspaceState,
    header_size: Vec2,
    total_primitives_hint: usize,
) -> Vec<Draw2dCommand> {
    let mut cmds = Vec::with_capacity(12);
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
        Rect::new(240.0, 14.0, 460.0, 18.0),
        COPY_STUDIO_SUBTITLE_ZH,
        12.0,
        Draw2dColor::Token(Token::TEXT_SECONDARY),
    ));
    let summary = format!(
        "配方 {} · 带速 {} · 联动 {} 组 · 图元 {}/{}",
        state.deck_state.formula.code(),
        state.deck_state.speed.label(),
        state.rack_state.active_linked_group_count(),
        total_primitives_hint,
        TAPE_CONSOLE_STUDIO_COMBINED_MAX_PRIMITIVES,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new((header_size.x - 420.0).max(710.0), 14.0, 404.0, 18.0),
        summary,
        12.0,
        Draw2dColor::Token(Token::ACCENT),
    ));
    cmds
}

#[must_use]
pub fn measure_tape_console_studio_render_stats(
    state: &TapeConsoleStudioWorkspaceState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> TapeConsoleStudioRenderStats {
    let layout = TapeConsoleStudioSplitLayout::compute(viewport_size);
    let mut deck_state = state.deck_state.clone();
    deck_state.theme_id = theme_id;
    let (_, deck_stats) =
        build_tape_transport_deck_commands_with_stats(&deck_state, layout.deck_size, theme_id);

    let mut rack_state = state.rack_state.clone();
    rack_state.theme_id = theme_id;
    let theme = StudioThemeTokens::for_theme(theme_id);
    let rack_rect = Rect::new(0.0, 0.0, layout.rack_size.x, layout.rack_size.y);
    let mut rack_cmds = Vec::with_capacity(512);
    let rack_stats =
        ConsoleBusRackView::render_with_stats(&mut rack_cmds, rack_rect, theme, &rack_state);

    let header_cmds = build_studio_header_commands(
        state,
        layout.header_size,
        deck_stats.total_primitives + rack_stats.total_primitives + 4,
    );
    let header_primitives = header_cmds.len();
    let total_primitives =
        header_primitives + deck_stats.total_primitives + rack_stats.total_primitives;

    debug_assert!(deck_stats.total_primitives <= TAPE_TRANSPORT_DECK_MAX_PRIMITIVES);
    debug_assert!(rack_stats.total_primitives <= CONSOLE_BUS_RACK_MAX_PRIMITIVES);
    debug_assert!(total_primitives <= TAPE_CONSOLE_STUDIO_COMBINED_MAX_PRIMITIVES);
    debug_assert!(total_primitives <= TAPE_CONSOLE_STUDIO_HARD_CEILING_PRIMITIVES);

    TapeConsoleStudioRenderStats {
        header_primitives,
        deck_stats,
        rack_stats,
        total_primitives,
    }
}

pub fn build_tape_console_studio_view(
    state: &TapeConsoleStudioWorkspaceState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> TapeConsoleStudioRenderStats {
    let layout = TapeConsoleStudioSplitLayout::compute(viewport_size);
    let theme_id = state.theme_id;
    let theme = StudioThemeTokens::for_theme(theme_id);

    let mut deck_state = state.deck_state.clone();
    deck_state.theme_id = theme_id;
    let (deck_cmds, deck_stats) =
        build_tape_transport_deck_commands_with_stats(&deck_state, layout.deck_size, theme_id);

    let mut rack_state = state.rack_state.clone();
    rack_state.theme_id = theme_id;
    let rack_rect = Rect::new(0.0, 0.0, layout.rack_size.x, layout.rack_size.y);
    let mut rack_cmds = Vec::with_capacity(512);
    let rack_stats =
        ConsoleBusRackView::render_with_stats(&mut rack_cmds, rack_rect, theme, &rack_state);

    let header_primitives_est = 4usize;
    let total_primitives_est =
        header_primitives_est + deck_stats.total_primitives + rack_stats.total_primitives;
    let header_cmds = build_studio_header_commands(state, layout.header_size, total_primitives_est);
    let header_primitives = header_cmds.len();
    let total_primitives =
        header_primitives + deck_stats.total_primitives + rack_stats.total_primitives;

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_size.x))
        .height(Dim::px(layout.root_size.y))
        .gap(STUDIO_SPLIT_GAP_PX)
        .fill(Token::SURFACE_SUNKEN.raw());

    view.container(KEY_TAPE_CONSOLE_STUDIO_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_TAPE_CONSOLE_STUDIO_HEADER,
            Some(layout.header_size),
            header_cmds,
        );
        root.declare_semantic(
            KEY_TAPE_CONSOLE_STUDIO_HEADER,
            Role::Region,
            COPY_STUDIO_ACC_HEADER_ZH,
        );

        let body_desc = RawNodeDesc::container()
            .row()
            .width(Dim::px(layout.root_size.x))
            .height(Dim::px(layout.deck_size.y))
            .gap(STUDIO_SPLIT_GAP_PX);

        root.container(KEY_TAPE_CONSOLE_STUDIO_BODY, body_desc, |body| {
            body.canvas_draw_list(
                KEY_TAPE_TRANSPORT_DECK_CANVAS,
                Some(layout.deck_size),
                deck_cmds,
            );
            body.canvas_draw_list(
                KEY_CONSOLE_BUS_RACK_CANVAS,
                Some(layout.rack_size),
                rack_cmds,
            );
        });
    });

    view.declare_semantic(
        KEY_TAPE_CONSOLE_STUDIO_ROOT,
        Role::Region,
        COPY_STUDIO_ACC_ROOT_ZH,
    );

    TapeConsoleStudioRenderStats {
        header_primitives,
        deck_stats,
        rack_stats,
        total_primitives,
    }
}
