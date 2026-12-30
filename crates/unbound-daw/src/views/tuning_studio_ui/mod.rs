use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_daw_core::tuning_system::TuningSystemState;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::bridge::tuning_studio_bridge::TuningStudioLockFreeBridge;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};
use crate::views::tuning_keyboard_panel_ui::{
    KEY_TUNING_KEYBOARD_PANEL_CANVAS, MAX_TUNING_KEYBOARD_PANEL_COMMANDS, TuningKeyboardPanelState,
    render_tuning_keyboard_panel,
};
use crate::views::tuning_wheel_ui::{
    KEY_TUNING_WHEEL_CANVAS, MAX_TUNING_WHEEL_PRIMITIVES, TuningWheelViewState,
    render_tuning_wheel_canvas,
};

pub const TUNING_STUDIO_COMBINED_MAX_PRIMITIVES: usize =
    MAX_TUNING_WHEEL_PRIMITIVES + MAX_TUNING_KEYBOARD_PANEL_COMMANDS;
pub const TUNING_STUDIO_HARD_CEILING_PRIMITIVES: usize = 2400;
pub const STUDIO_HEADER_HEIGHT_PX: f32 = 44.0;
pub const STUDIO_SPLIT_GAP_PX: f32 = 8.0;

pub const COPY_STUDIO_TITLE_ZH: &str = "微分音与传统律制调律工作台";
pub const COPY_STUDIO_SUBTITLE_ZH: &str =
    "千二百音分调律圆环 · 二十四套中西律制 · 音阶交换与动态纯律牵引";
pub const COPY_STUDIO_ACC_ROOT_ZH: &str = "微分音与传统律制调律工作台复合工作区";
pub const COPY_STUDIO_ACC_HEADER_ZH: &str = "微分音调律工作台顶部状态栏";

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

pub const KEY_TUNING_STUDIO_ROOT: u64 = studio_key("daw_tuning_studio_root");
pub const KEY_TUNING_STUDIO_HEADER: u64 = studio_key("daw_tuning_studio_header");
pub const KEY_TUNING_STUDIO_BODY: u64 = studio_key("daw_tuning_studio_body");

#[derive(Debug, Clone, PartialEq)]
pub struct TuningStudioWorkspaceState {
    pub theme_id: DawThemeId,
    pub core_state: TuningSystemState,
    pub wheel_state: TuningWheelViewState,
    pub panel_state: TuningKeyboardPanelState,
}

impl Default for TuningStudioWorkspaceState {
    fn default() -> Self {
        Self::showcase_for_theme(DawThemeId::Dark)
    }
}

impl TuningStudioWorkspaceState {
    #[must_use]
    pub fn showcase_for_theme(theme_id: DawThemeId) -> Self {
        let bridge = TuningStudioLockFreeBridge::showcase();
        Self {
            theme_id,
            core_state: bridge.core_state().clone(),
            wheel_state: bridge.wheel_state().clone(),
            panel_state: bridge.panel_state().clone(),
        }
    }

    #[must_use]
    pub fn full_load_stress_for_theme(theme_id: DawThemeId) -> Self {
        let bridge = TuningStudioLockFreeBridge::showcase();
        Self {
            theme_id,
            core_state: bridge.core_state().clone(),
            wheel_state: TuningWheelViewState::sample_edo31_full_load(),
            panel_state: TuningKeyboardPanelState::full_load_sample(),
        }
    }

    pub fn set_theme(&mut self, theme_id: DawThemeId) {
        self.theme_id = theme_id;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TuningStudioRenderStats {
    pub header_primitives: usize,
    pub wheel_primitives: usize,
    pub panel_primitives: usize,
    pub total_primitives: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TuningStudioSplitLayout {
    pub root_size: Vec2,
    pub header_size: Vec2,
    pub wheel_size: Vec2,
    pub panel_size: Vec2,
}

impl TuningStudioSplitLayout {
    #[must_use]
    pub fn compute(viewport_size: Vec2) -> Self {
        let w = if viewport_size.x.is_finite() {
            viewport_size.x.max(1440.0)
        } else {
            1440.0
        };
        let h = if viewport_size.y.is_finite() {
            viewport_size.y.max(820.0)
        } else {
            820.0
        };
        let body_h = (h - STUDIO_HEADER_HEIGHT_PX - STUDIO_SPLIT_GAP_PX).max(768.0);
        let wheel_w = ((w - STUDIO_SPLIT_GAP_PX) * 0.48).round().max(640.0);
        let panel_w = (w - STUDIO_SPLIT_GAP_PX - wheel_w).max(680.0);
        let total_w = wheel_w + STUDIO_SPLIT_GAP_PX + panel_w;
        let total_h = STUDIO_HEADER_HEIGHT_PX + STUDIO_SPLIT_GAP_PX + body_h;
        Self {
            root_size: Vec2::new(total_w, total_h),
            header_size: Vec2::new(total_w, STUDIO_HEADER_HEIGHT_PX),
            wheel_size: Vec2::new(wheel_w, body_h),
            panel_size: Vec2::new(panel_w, body_h),
        }
    }
}

fn build_studio_header_commands(
    state: &TuningStudioWorkspaceState,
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
        16.0,
        Draw2dColor::Token(Token::TEXT_PRIMARY),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(280.0, 14.0, 620.0, 18.0),
        COPY_STUDIO_SUBTITLE_ZH,
        12.0,
        Draw2dColor::Token(Token::TEXT_SECONDARY),
    ));
    let pull_label = if state.core_state.adaptive_just_enabled {
        "动态纯律已开启"
    } else {
        "静态律制模式"
    };
    let summary = format!(
        "{} · A4 {:.1} Hz · 渲染 {total_primitives_hint}/{TUNING_STUDIO_COMBINED_MAX_PRIMITIVES}",
        pull_label, state.wheel_state.reference_a4_hz
    );
    cmds.push(Draw2dCommand::text(
        Rect::new((header_size.x - 420.0).max(900.0), 14.0, 404.0, 18.0),
        summary,
        12.0,
        Draw2dColor::Token(Token::ACCENT),
    ));
    cmds
}

#[must_use]
pub fn measure_tuning_studio_render_stats(
    state: &TuningStudioWorkspaceState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> TuningStudioRenderStats {
    let layout = TuningStudioSplitLayout::compute(viewport_size);
    let tokens = StudioThemeTokens::for_theme(theme_id);
    let wheel_cmds = render_tuning_wheel_canvas(
        &state.wheel_state,
        tokens,
        layout.wheel_size.x,
        layout.wheel_size.y,
    );
    let panel_cmds = render_tuning_keyboard_panel(
        &state.panel_state,
        tokens,
        layout.panel_size.x,
        layout.panel_size.y,
    );
    let header_cmds = build_studio_header_commands(
        state,
        layout.header_size,
        wheel_cmds.len() + panel_cmds.len() + 4,
    );
    let header_primitives = header_cmds.len();
    let wheel_primitives = wheel_cmds.len();
    let panel_primitives = panel_cmds.len();
    let total_primitives = header_primitives + wheel_primitives + panel_primitives;

    debug_assert!(wheel_primitives <= MAX_TUNING_WHEEL_PRIMITIVES);
    debug_assert!(panel_primitives <= MAX_TUNING_KEYBOARD_PANEL_COMMANDS);
    debug_assert!(total_primitives <= TUNING_STUDIO_COMBINED_MAX_PRIMITIVES);
    debug_assert!(total_primitives <= TUNING_STUDIO_HARD_CEILING_PRIMITIVES);

    TuningStudioRenderStats {
        header_primitives,
        wheel_primitives,
        panel_primitives,
        total_primitives,
    }
}

pub fn build_tuning_studio_view(
    state: &TuningStudioWorkspaceState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> TuningStudioRenderStats {
    let layout = TuningStudioSplitLayout::compute(viewport_size);
    let tokens = StudioThemeTokens::for_theme(state.theme_id);

    let mut wheel_cmds = render_tuning_wheel_canvas(
        &state.wheel_state,
        tokens,
        layout.wheel_size.x,
        layout.wheel_size.y,
    );
    let mut panel_cmds = render_tuning_keyboard_panel(
        &state.panel_state,
        tokens,
        layout.panel_size.x,
        layout.panel_size.y,
    );

    let header_budget = 4_usize;
    if wheel_cmds.len() > MAX_TUNING_WHEEL_PRIMITIVES {
        wheel_cmds.truncate(MAX_TUNING_WHEEL_PRIMITIVES);
    }
    let panel_cap = TUNING_STUDIO_COMBINED_MAX_PRIMITIVES
        .saturating_sub(header_budget)
        .saturating_sub(wheel_cmds.len())
        .min(MAX_TUNING_KEYBOARD_PANEL_COMMANDS);
    if panel_cmds.len() > panel_cap {
        panel_cmds.truncate(panel_cap);
    }

    let header_cmds = build_studio_header_commands(
        state,
        layout.header_size,
        header_budget + wheel_cmds.len() + panel_cmds.len(),
    );
    let stats = TuningStudioRenderStats {
        header_primitives: header_cmds.len(),
        wheel_primitives: wheel_cmds.len(),
        panel_primitives: panel_cmds.len(),
        total_primitives: header_cmds.len() + wheel_cmds.len() + panel_cmds.len(),
    };

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_size.x))
        .height(Dim::px(layout.root_size.y))
        .fill_rgba(tokens.surface.panel.to_rgba_array())
        .gap(STUDIO_SPLIT_GAP_PX);

    view.container(KEY_TUNING_STUDIO_ROOT, root_desc, |root| {
        root.declare_semantic(KEY_TUNING_STUDIO_ROOT, Role::Group, COPY_STUDIO_ACC_ROOT_ZH);
        root.canvas_draw_list(
            KEY_TUNING_STUDIO_HEADER,
            Some(layout.header_size),
            header_cmds,
        );
        root.declare_semantic(
            KEY_TUNING_STUDIO_HEADER,
            Role::Group,
            COPY_STUDIO_ACC_HEADER_ZH,
        );

        let body_desc = RawNodeDesc::container()
            .row()
            .width(Dim::px(layout.root_size.x))
            .height(Dim::px(layout.wheel_size.y))
            .gap(STUDIO_SPLIT_GAP_PX);
        root.container(KEY_TUNING_STUDIO_BODY, body_desc, |body| {
            body.canvas_draw_list(KEY_TUNING_WHEEL_CANVAS, Some(layout.wheel_size), wheel_cmds);
            body.canvas_draw_list(
                KEY_TUNING_KEYBOARD_PANEL_CANVAS,
                Some(layout.panel_size),
                panel_cmds,
            );
        });
    });

    stats
}
