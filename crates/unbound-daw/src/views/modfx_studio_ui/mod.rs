use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_daw_core::multitap_delay_mod_model::ModFxProjectState;
use unbound_daw_core::multitap_mod_fx_studio_bridge::{
    DEFAULT_MODFX_BPM, factory_preset_model_patches_24,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::mod_fx_routing_console_ui::{
    KEY_MODFX_CONSOLE_CANVAS, MODFX_CONSOLE_MAX_PRIMITIVES, ModFxConsoleRenderStats,
    ModFxRoutingConsoleState, render_mod_fx_routing_console_with_stats,
};
use crate::views::multitap_delay_canvas_ui::{
    KEY_MODFX_CANVAS_DRAW, MODFX_CANVAS_MAX_PRIMITIVES, MultiTapDelayCanvasRenderStats,
    MultiTapDelayCanvasState, render_multitap_delay_canvas_with_stats,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const MODFX_STUDIO_TARGET_BUDGET: usize = 2350;
pub const MODFX_STUDIO_HARD_CEILING: usize = 2400;
pub const MODFX_STUDIO_HEADER_HEIGHT_PX: f32 = 40.0;
pub const MODFX_STUDIO_SPLIT_GAP_PX: f32 = 8.0;
pub const MODFX_CONSOLE_MIN_RENDER_WIDTH_PX: f32 = 800.0;

pub const COPY_MODFX_STUDIO_TITLE_ZH: &str = "多抽头模拟延迟与调制工作室";
pub const COPY_MODFX_STUDIO_SUBTITLE_ZH: &str =
    "16 抽头节拍延迟画布 · 反馈染色滤波器 · 双级相位与镶边调制台";
pub const COPY_MODFX_STUDIO_ACC_ROOT_ZH: &str = "多抽头模拟延迟与调制工作室复合工作区";
pub const COPY_MODFX_STUDIO_ACC_HEADER_ZH: &str = "多抽头模拟延迟与调制工作室状态栏";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_MODFX_STUDIO_TITLE_ZH,
    COPY_MODFX_STUDIO_SUBTITLE_ZH,
    COPY_MODFX_STUDIO_ACC_ROOT_ZH,
    COPY_MODFX_STUDIO_ACC_HEADER_ZH,
    "槽位 A",
    "槽位 B",
    "主壳延迟调制抽屉",
    "延迟调制",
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

pub const KEY_MODFX_STUDIO_ROOT: u64 = canvas_key("daw_modfx_studio_root");
pub const KEY_MODFX_STUDIO_HEADER: u64 = canvas_key("daw_modfx_studio_header");
pub const KEY_MODFX_STUDIO_BODY: u64 = canvas_key("daw_modfx_studio_body");

#[derive(Debug, Clone, PartialEq)]
pub struct ModFxStudioWorkspaceState {
    pub theme_id: DawThemeId,
    pub host_bpm: f64,
    pub project_state: ModFxProjectState,
    pub canvas_state: MultiTapDelayCanvasState,
    pub console_state: ModFxRoutingConsoleState,
}

impl Default for ModFxStudioWorkspaceState {
    fn default() -> Self {
        Self::showcase_for_theme(DawThemeId::Dark)
    }
}

impl ModFxStudioWorkspaceState {
    #[must_use]
    pub fn showcase_for_theme(theme_id: DawThemeId) -> Self {
        let mut project_state = ModFxProjectState::default();
        let presets = factory_preset_model_patches_24();
        if let Some(first) = presets.get(4).or_else(|| presets.first()) {
            project_state.slot_a = first.clone();
            project_state.slot_b = first.clone();
            project_state.checksum_fnv1a64 = project_state.compute_checksum();
        }
        let canvas_state = MultiTapDelayCanvasState::full_load_showcase(theme_id);
        let console_state = ModFxRoutingConsoleState::full_load_showcase(theme_id);
        Self {
            theme_id,
            host_bpm: DEFAULT_MODFX_BPM,
            project_state,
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
pub struct ModFxStudioRenderStats {
    pub header_primitives: usize,
    pub canvas_stats: MultiTapDelayCanvasRenderStats,
    pub console_stats: ModFxConsoleRenderStats,
    pub total_primitives: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModFxStudioSplitLayout {
    pub root_size: Vec2,
    pub header_size: Vec2,
    pub body_size: Vec2,
    pub canvas_size: Vec2,
    pub console_size: Vec2,
}

impl ModFxStudioSplitLayout {
    #[must_use]
    pub fn compute(viewport_size: Vec2) -> Self {
        let w = if viewport_size.x.is_finite() {
            viewport_size.x.max(1280.0)
        } else {
            1280.0
        };
        let h = if viewport_size.y.is_finite() {
            viewport_size.y.max(760.0)
        } else {
            800.0
        };
        let header_h = MODFX_STUDIO_HEADER_HEIGHT_PX;
        let gap = MODFX_STUDIO_SPLIT_GAP_PX;
        let body_h = (h - header_h - gap).max(600.0);
        let canvas_w = (w * 0.50).round().max(640.0);
        let console_w = (w - canvas_w - gap).max(560.0);
        let root_w = canvas_w + gap + console_w;
        let root_h = header_h + gap + body_h;
        Self {
            root_size: Vec2::new(root_w, root_h),
            header_size: Vec2::new(root_w, header_h),
            body_size: Vec2::new(root_w, body_h),
            canvas_size: Vec2::new(canvas_w, body_h),
            console_size: Vec2::new(console_w, body_h),
        }
    }
}

fn scale_draw_commands_x(cmds: &mut [Draw2dCommand], sx: f32) {
    if (sx - 1.0).abs() < 1e-4 {
        return;
    }
    for cmd in cmds.iter_mut() {
        match cmd {
            Draw2dCommand::Rect { rect, .. } | Draw2dCommand::RoundedRect { rect, .. } => {
                rect.origin.x *= sx;
                rect.size.x *= sx;
            }
            Draw2dCommand::Line { start, end, .. } => {
                start.x *= sx;
                end.x *= sx;
            }
            Draw2dCommand::Polyline { points, .. } => {
                for pt in points.iter_mut() {
                    pt.x *= sx;
                }
            }
            Draw2dCommand::Circle { center, radius, .. } => {
                center.x *= sx;
                *radius *= sx.min(1.0);
            }
            Draw2dCommand::Text {
                bounds, font_size, ..
            } => {
                bounds.origin.x *= sx;
                bounds.size.x *= sx;
                *font_size = (*font_size * sx.clamp(0.84, 1.0)).max(9.5);
            }
            _ => {}
        }
    }
}

fn build_studio_header_commands(
    state: &ModFxStudioWorkspaceState,
    header_size: Vec2,
    total_primitives_hint: usize,
) -> Vec<Draw2dCommand> {
    let mut cmds = Vec::with_capacity(6);
    let rect = Rect::new(0.0, 0.0, header_size.x, header_size.y);
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE_RAISED),
        stroke: Draw2dColor::Token(Token::CARD_BORDER),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(14.0, 9.0, 260.0, 22.0),
        COPY_MODFX_STUDIO_TITLE_ZH,
        15.0,
        Draw2dColor::Token(Token::TEXT_PRIMARY),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(280.0, 12.0, 460.0, 18.0),
        COPY_MODFX_STUDIO_SUBTITLE_ZH,
        11.5,
        Draw2dColor::Token(Token::TEXT_SECONDARY),
    ));
    let slot_label = if state.console_state.active_slot_b {
        "槽位 B"
    } else {
        "槽位 A"
    };
    let active_taps = state.canvas_state.taps.iter().filter(|t| t.enabled).count();
    let summary = format!(
        "{} · {:.0} BPM · 启用抽头 {}/16 · 图元 {}/{}",
        slot_label, state.host_bpm, active_taps, total_primitives_hint, MODFX_STUDIO_TARGET_BUDGET,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new((header_size.x - 420.0).max(760.0), 12.0, 406.0, 18.0),
        summary,
        11.5,
        Draw2dColor::Token(Token::ACCENT),
    ));
    cmds
}

fn render_console_fitted(
    console_state: &ModFxRoutingConsoleState,
    target_size: Vec2,
) -> (Vec<Draw2dCommand>, ModFxConsoleRenderStats) {
    let render_w = target_size.x.max(MODFX_CONSOLE_MIN_RENDER_WIDTH_PX);
    let (mut cmds, stats) =
        render_mod_fx_routing_console_with_stats(console_state, render_w, target_size.y);
    if target_size.x < render_w {
        let sx = target_size.x / render_w;
        scale_draw_commands_x(&mut cmds, sx);
    }
    (cmds, stats)
}

#[must_use]
pub fn measure_modfx_studio_render_stats(
    state: &ModFxStudioWorkspaceState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> ModFxStudioRenderStats {
    let layout = ModFxStudioSplitLayout::compute(viewport_size);

    let mut canvas_state = state.canvas_state.clone();
    canvas_state.theme_id = theme_id;
    let (_, canvas_stats) = render_multitap_delay_canvas_with_stats(
        &canvas_state,
        layout.canvas_size.x,
        layout.canvas_size.y,
    );

    let mut console_state = state.console_state.clone();
    console_state.theme_id = theme_id;
    let (_, console_stats) = render_console_fitted(&console_state, layout.console_size);

    let header_cmds = build_studio_header_commands(
        state,
        layout.header_size,
        4 + canvas_stats.total_primitives + console_stats.total_primitives,
    );
    let header_primitives = header_cmds.len();
    let total_primitives =
        header_primitives + canvas_stats.total_primitives + console_stats.total_primitives;

    debug_assert!(canvas_stats.total_primitives <= MODFX_CANVAS_MAX_PRIMITIVES);
    debug_assert!(console_stats.total_primitives <= MODFX_CONSOLE_MAX_PRIMITIVES);
    debug_assert!(total_primitives <= MODFX_STUDIO_HARD_CEILING);

    ModFxStudioRenderStats {
        header_primitives,
        canvas_stats,
        console_stats,
        total_primitives,
    }
}

pub fn build_modfx_studio_view(
    state: &ModFxStudioWorkspaceState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> ModFxStudioRenderStats {
    let layout = ModFxStudioSplitLayout::compute(viewport_size);
    let theme_id = state.theme_id;

    let mut canvas_state = state.canvas_state.clone();
    canvas_state.theme_id = theme_id;
    let (canvas_cmds, canvas_stats) = render_multitap_delay_canvas_with_stats(
        &canvas_state,
        layout.canvas_size.x,
        layout.canvas_size.y,
    );

    let mut console_state = state.console_state.clone();
    console_state.theme_id = theme_id;
    let (console_cmds, console_stats) = render_console_fitted(&console_state, layout.console_size);

    let total_est = 4 + canvas_stats.total_primitives + console_stats.total_primitives;
    let header_cmds = build_studio_header_commands(state, layout.header_size, total_est);
    let header_primitives = header_cmds.len();
    let total_primitives =
        header_primitives + canvas_stats.total_primitives + console_stats.total_primitives;

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_size.x))
        .height(Dim::px(layout.root_size.y))
        .gap(MODFX_STUDIO_SPLIT_GAP_PX)
        .fill(Token::SURFACE_SUNKEN.raw());

    view.container(KEY_MODFX_STUDIO_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_MODFX_STUDIO_HEADER,
            Some(layout.header_size),
            header_cmds,
        );
        root.declare_semantic(
            KEY_MODFX_STUDIO_HEADER,
            Role::Region,
            COPY_MODFX_STUDIO_ACC_HEADER_ZH,
        );

        let body_desc = RawNodeDesc::container()
            .row()
            .width(Dim::px(layout.body_size.x))
            .height(Dim::px(layout.body_size.y))
            .gap(MODFX_STUDIO_SPLIT_GAP_PX);

        root.container(KEY_MODFX_STUDIO_BODY, body_desc, |body| {
            body.canvas_draw_list(KEY_MODFX_CANVAS_DRAW, Some(layout.canvas_size), canvas_cmds);
            body.canvas_draw_list(
                KEY_MODFX_CONSOLE_CANVAS,
                Some(layout.console_size),
                console_cmds,
            );
        });
    });

    view.declare_semantic(
        KEY_MODFX_STUDIO_ROOT,
        Role::Region,
        COPY_MODFX_STUDIO_ACC_ROOT_ZH,
    );

    ModFxStudioRenderStats {
        header_primitives,
        canvas_stats,
        console_stats,
        total_primitives,
    }
}
