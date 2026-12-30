use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_daw_core::channel_vocoder_model::{AbSlot, VocoderStudioState};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_theme::ssot::DawThemeId;
use crate::views::vocoder_carrier_console_ui::{
    KEY_VOCODER_CONSOLE_CANVAS, VocoderConsoleRenderStats, VocoderConsoleViewState,
    W4_W5_COMBINED_BUDGET, W5_MAX_PRIMITIVES, build_vocoder_console_commands_with_stats,
};
use crate::views::vocoder_filterbank_canvas_ui::{
    KEY_VOCODER_CANVAS_DRAW, VocoderCanvasRenderStats, VocoderCanvasViewState, W4_MAX_PRIMITIVES,
    build_vocoder_canvas_commands_with_stats,
};

pub const VOCODER_STUDIO_TARGET_BUDGET: usize = W4_W5_COMBINED_BUDGET;
pub const VOCODER_STUDIO_HARD_CEILING: usize = 2400;
pub const VOCODER_STUDIO_HEADER_HEIGHT_PX: f32 = 44.0;
pub const VOCODER_STUDIO_SPLIT_GAP_PX: f32 = 10.0;

pub const COPY_VOCODER_STUDIO_TITLE_ZH: &str = "声码与话筒管交叉合成工作室";
pub const COPY_VOCODER_STUDIO_SUBTITLE_ZH: &str =
    "多频段实时声码矩阵 · 声道共振峰追踪 · 复音载波与清音保护";
pub const COPY_VOCODER_STUDIO_ACC_ROOT_ZH: &str = "声码与话筒管交叉合成工作室复合工作区";
pub const COPY_VOCODER_STUDIO_ACC_HEADER_ZH: &str = "声码与话筒管交叉合成工作室状态栏";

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

pub const KEY_VOCODER_STUDIO_ROOT: u64 = canvas_key("daw_vocoder_studio_root");
pub const KEY_VOCODER_STUDIO_HEADER: u64 = canvas_key("daw_vocoder_studio_header");
pub const KEY_VOCODER_STUDIO_BODY: u64 = canvas_key("daw_vocoder_studio_body");

#[derive(Debug, Clone, PartialEq)]
pub struct VocoderStudioWorkspaceState {
    pub theme_id: DawThemeId,
    pub studio_state: VocoderStudioState,
    pub canvas_state: VocoderCanvasViewState,
    pub console_state: VocoderConsoleViewState,
}

impl Default for VocoderStudioWorkspaceState {
    fn default() -> Self {
        Self::showcase_for_theme(DawThemeId::Dark)
    }
}

impl VocoderStudioWorkspaceState {
    #[must_use]
    pub fn showcase_for_theme(theme_id: DawThemeId) -> Self {
        let canvas_state = VocoderCanvasViewState::full_load_showcase();
        let console_state = VocoderConsoleViewState::full_load_showcase();
        Self {
            theme_id,
            studio_state: VocoderStudioState::default(),
            canvas_state,
            console_state,
        }
    }

    pub fn set_theme(&mut self, theme_id: DawThemeId) {
        self.theme_id = theme_id;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VocoderStudioRenderStats {
    pub header_primitives: usize,
    pub canvas_stats: VocoderCanvasRenderStats,
    pub console_stats: VocoderConsoleRenderStats,
    pub total_primitives: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VocoderStudioSplitLayout {
    pub root_size: Vec2,
    pub header_size: Vec2,
    pub canvas_size: Vec2,
    pub console_size: Vec2,
}

impl VocoderStudioSplitLayout {
    #[must_use]
    pub fn compute(viewport_size: Vec2) -> Self {
        let w = if viewport_size.x.is_finite() {
            viewport_size.x.max(1280.0)
        } else {
            1600.0
        };
        let h = if viewport_size.y.is_finite() {
            viewport_size.y.max(1064.0)
        } else {
            1080.0
        };
        let body_h =
            (h - VOCODER_STUDIO_HEADER_HEIGHT_PX - VOCODER_STUDIO_SPLIT_GAP_PX * 2.0).max(1000.0);
        let canvas_h = (body_h * 0.54).max(520.0);
        let console_h = (body_h - canvas_h).max(440.0);
        let total_h = VOCODER_STUDIO_HEADER_HEIGHT_PX
            + VOCODER_STUDIO_SPLIT_GAP_PX * 2.0
            + canvas_h
            + console_h;
        Self {
            root_size: Vec2::new(w, total_h),
            header_size: Vec2::new(w, VOCODER_STUDIO_HEADER_HEIGHT_PX),
            canvas_size: Vec2::new(w, canvas_h),
            console_size: Vec2::new(w, console_h),
        }
    }
}

fn build_studio_header_commands(
    state: &VocoderStudioWorkspaceState,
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
        Rect::new(16.0, 10.0, 260.0, 24.0),
        COPY_VOCODER_STUDIO_TITLE_ZH,
        16.0,
        Draw2dColor::Token(Token::TEXT_PRIMARY),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(284.0, 14.0, 440.0, 18.0),
        COPY_VOCODER_STUDIO_SUBTITLE_ZH,
        12.0,
        Draw2dColor::Token(Token::TEXT_SECONDARY),
    ));
    let slot_label = match state.studio_state.active_slot {
        AbSlot::SlotA => "方案甲",
        AbSlot::SlotB => "方案乙",
    };
    let summary = format!(
        "{}频段 · {} · 预设「{}」 · 图元 {}/{}",
        state.canvas_state.clamped_active_bands(),
        slot_label,
        state.console_state.active_preset_name_zh,
        total_primitives_hint,
        VOCODER_STUDIO_TARGET_BUDGET,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new((header_size.x - 450.0).max(760.0), 14.0, 434.0, 18.0),
        summary,
        12.0,
        Draw2dColor::Token(Token::ACCENT),
    ));
    cmds
}

#[must_use]
pub fn measure_vocoder_studio_render_stats(
    state: &VocoderStudioWorkspaceState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> VocoderStudioRenderStats {
    let layout = VocoderStudioSplitLayout::compute(viewport_size);
    let (_, canvas_stats) = build_vocoder_canvas_commands_with_stats(
        &state.canvas_state,
        theme_id,
        (layout.canvas_size.x, layout.canvas_size.y),
    );
    let (_, console_stats) = build_vocoder_console_commands_with_stats(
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
    debug_assert!(total_primitives <= VOCODER_STUDIO_HARD_CEILING);

    VocoderStudioRenderStats {
        header_primitives,
        canvas_stats,
        console_stats,
        total_primitives,
    }
}

pub fn build_vocoder_studio_view(
    state: &VocoderStudioWorkspaceState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> VocoderStudioRenderStats {
    let layout = VocoderStudioSplitLayout::compute(viewport_size);
    let theme_id = state.theme_id;

    let (canvas_cmds, canvas_stats) = build_vocoder_canvas_commands_with_stats(
        &state.canvas_state,
        theme_id,
        (layout.canvas_size.x, layout.canvas_size.y),
    );
    let (console_cmds, console_stats) = build_vocoder_console_commands_with_stats(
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
        .gap(VOCODER_STUDIO_SPLIT_GAP_PX)
        .fill(Token::SURFACE_SUNKEN.raw());

    view.container(KEY_VOCODER_STUDIO_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_VOCODER_STUDIO_HEADER,
            Some(layout.header_size),
            header_cmds,
        );
        root.declare_semantic(
            KEY_VOCODER_STUDIO_HEADER,
            Role::Region,
            COPY_VOCODER_STUDIO_ACC_HEADER_ZH,
        );

        let body_desc = RawNodeDesc::container()
            .column()
            .width(Dim::px(layout.root_size.x))
            .height(Dim::px(
                layout.canvas_size.y + VOCODER_STUDIO_SPLIT_GAP_PX + layout.console_size.y,
            ))
            .gap(VOCODER_STUDIO_SPLIT_GAP_PX);

        root.container(KEY_VOCODER_STUDIO_BODY, body_desc, |body| {
            body.canvas_draw_list(
                KEY_VOCODER_CANVAS_DRAW,
                Some(layout.canvas_size),
                canvas_cmds,
            );
            body.canvas_draw_list(
                KEY_VOCODER_CONSOLE_CANVAS,
                Some(layout.console_size),
                console_cmds,
            );
        });
    });

    view.declare_semantic(
        KEY_VOCODER_STUDIO_ROOT,
        Role::Region,
        COPY_VOCODER_STUDIO_ACC_ROOT_ZH,
    );

    VocoderStudioRenderStats {
        header_primitives,
        canvas_stats,
        console_stats,
        total_primitives,
    }
}
