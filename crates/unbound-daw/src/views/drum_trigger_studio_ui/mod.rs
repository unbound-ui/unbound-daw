use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_daw_core::drum_trigger_model::DrumTriggerStudioState;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::drum_trigger_mixer_ui::{
    DRUM_TRIGGER_COMBINED_MAX_PRIMITIVES, DRUM_TRIGGER_MIXER_MAX_PRIMITIVES,
    DrumTriggerMixerRenderStats, DrumTriggerMixerState, DrumTriggerMixerView,
    KEY_DRUM_TRIGGER_MIXER_CANVAS,
};
use crate::views::drum_trigger_waveform_ui::{
    DRUM_TRIGGER_WAVEFORM_MAX_PRIMITIVES, DrumTriggerWaveformRenderStats,
    DrumTriggerWaveformUiState, KEY_DRUM_TRIGGER_WAVEFORM_CANVAS,
    build_drum_trigger_waveform_commands_with_stats,
};
use crate::views::studio_theme::ssot::{DawThemeId, tokens_for};

pub const DRUM_TRIGGER_STUDIO_TARGET_BUDGET: usize = 2350;
pub const DRUM_TRIGGER_STUDIO_HARD_CEILING: usize = DRUM_TRIGGER_COMBINED_MAX_PRIMITIVES;
pub const DRUM_TRIGGER_STUDIO_HEADER_HEIGHT_PX: f32 = 40.0;
pub const DRUM_TRIGGER_STUDIO_SPLIT_GAP_PX: f32 = 8.0;
pub const DRUM_TRIGGER_WAVEFORM_MIN_RENDER_WIDTH_PX: f32 = 800.0;
pub const DRUM_TRIGGER_MIXER_MIN_RENDER_WIDTH_PX: f32 = 760.0;

pub const COPY_DRUM_TRIGGER_STUDIO_TITLE_ZH: &str = "鼓组瞬态触发与多麦相位替换工作室";
pub const COPY_DRUM_TRIGGER_STUDIO_SUBTITLE_ZH: &str =
    "三频段瞬态与串音门控 · 多麦相位对齐 · 八槽位多层轮询采样混音台";
pub const COPY_DRUM_TRIGGER_STUDIO_ACC_ROOT_ZH: &str = "鼓组瞬态触发与替换工作室复合工作区";
pub const COPY_DRUM_TRIGGER_STUDIO_ACC_HEADER_ZH: &str = "鼓组瞬态触发与替换工作室状态栏";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_DRUM_TRIGGER_STUDIO_TITLE_ZH,
    COPY_DRUM_TRIGGER_STUDIO_SUBTITLE_ZH,
    COPY_DRUM_TRIGGER_STUDIO_ACC_ROOT_ZH,
    COPY_DRUM_TRIGGER_STUDIO_ACC_HEADER_ZH,
    "串音抑制已启用",
    "串音抑制已旁通",
    "鼓组触发",
    "主壳鼓组触发抽屉",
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

pub const KEY_DRUM_TRIGGER_STUDIO_ROOT: u64 = canvas_key("daw_drum_trigger_studio_root");
pub const KEY_DRUM_TRIGGER_STUDIO_HEADER: u64 = canvas_key("daw_drum_trigger_studio_header");
pub const KEY_DRUM_TRIGGER_STUDIO_BODY: u64 = canvas_key("daw_drum_trigger_studio_body");

#[derive(Debug, Clone, PartialEq)]
pub struct DrumTriggerStudioWorkspaceState {
    pub theme_id: DawThemeId,
    pub project_state: DrumTriggerStudioState,
    pub waveform_state: DrumTriggerWaveformUiState,
    pub mixer_state: DrumTriggerMixerState,
}

impl Default for DrumTriggerStudioWorkspaceState {
    fn default() -> Self {
        Self::showcase_for_theme(DawThemeId::Dark)
    }
}

impl DrumTriggerStudioWorkspaceState {
    #[must_use]
    pub fn showcase_for_theme(theme_id: DawThemeId) -> Self {
        let project_state = DrumTriggerStudioState::with_standard_kit_preset();
        let waveform_state = DrumTriggerWaveformUiState::snare_bleed_showcase(theme_id);
        let mixer_state = DrumTriggerMixerState::demo_full_load(theme_id);
        Self {
            theme_id,
            project_state,
            waveform_state,
            mixer_state,
        }
    }

    pub fn set_theme(&mut self, theme_id: DawThemeId) {
        self.theme_id = theme_id;
        self.waveform_state.theme_id = theme_id;
        self.mixer_state.theme_id = theme_id;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrumTriggerStudioRenderStats {
    pub header_primitives: usize,
    pub waveform_stats: DrumTriggerWaveformRenderStats,
    pub mixer_stats: DrumTriggerMixerRenderStats,
    pub total_primitives: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrumTriggerStudioSplitLayout {
    pub root_size: Vec2,
    pub header_size: Vec2,
    pub body_size: Vec2,
    pub waveform_size: Vec2,
    pub mixer_size: Vec2,
}

impl DrumTriggerStudioSplitLayout {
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
        let header_h = DRUM_TRIGGER_STUDIO_HEADER_HEIGHT_PX;
        let gap = DRUM_TRIGGER_STUDIO_SPLIT_GAP_PX;
        let body_h = (h - header_h - gap).max(600.0);
        let waveform_w = (w * 0.515_625).round().max(640.0);
        let mixer_w = (w - waveform_w - gap).max(560.0);
        let root_w = waveform_w + gap + mixer_w;
        let root_h = header_h + gap + body_h;
        Self {
            root_size: Vec2::new(root_w, root_h),
            header_size: Vec2::new(root_w, header_h),
            body_size: Vec2::new(root_w, body_h),
            waveform_size: Vec2::new(waveform_w, body_h),
            mixer_size: Vec2::new(mixer_w, body_h),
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
    state: &DrumTriggerStudioWorkspaceState,
    header_size: Vec2,
    total_primitives_hint: usize,
) -> Vec<Draw2dCommand> {
    let mut cmds = Vec::with_capacity(4);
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
        Rect::new(14.0, 9.0, 290.0, 22.0),
        COPY_DRUM_TRIGGER_STUDIO_TITLE_ZH,
        15.0,
        Draw2dColor::Token(Token::TEXT_PRIMARY),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(308.0, 12.0, 460.0, 18.0),
        COPY_DRUM_TRIGGER_STUDIO_SUBTITLE_ZH,
        11.5,
        Draw2dColor::Token(Token::TEXT_SECONDARY),
    ));
    let bleed_label = if state.waveform_state.bleed.enabled {
        "串音抑制已启用"
    } else {
        "串音抑制已旁通"
    };
    let active_slots = state.mixer_state.slots.iter().filter(|s| s.enabled).count();
    let summary = format!(
        "{} · 启用槽位 {}/8 · 图元 {}/{}",
        bleed_label, active_slots, total_primitives_hint, DRUM_TRIGGER_STUDIO_TARGET_BUDGET,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new((header_size.x - 420.0).max(780.0), 12.0, 406.0, 18.0),
        summary,
        11.5,
        Draw2dColor::Token(Token::ACCENT),
    ));
    cmds
}

fn render_waveform_fitted(
    waveform_state: &DrumTriggerWaveformUiState,
    target_size: Vec2,
    theme_id: DawThemeId,
) -> (Vec<Draw2dCommand>, DrumTriggerWaveformRenderStats) {
    let render_w = target_size.x.max(DRUM_TRIGGER_WAVEFORM_MIN_RENDER_WIDTH_PX);
    let (mut cmds, stats) = build_drum_trigger_waveform_commands_with_stats(
        waveform_state,
        Vec2::new(render_w, target_size.y),
        theme_id,
    );
    if target_size.x < render_w {
        let sx = target_size.x / render_w;
        scale_draw_commands_x(&mut cmds, sx);
    }
    (cmds, stats)
}

fn render_mixer_fitted(
    mixer_state: &DrumTriggerMixerState,
    target_size: Vec2,
    theme_id: DawThemeId,
) -> (Vec<Draw2dCommand>, DrumTriggerMixerRenderStats) {
    let render_w = target_size.x.max(DRUM_TRIGGER_MIXER_MIN_RENDER_WIDTH_PX);
    let rect = Rect::new(0.0, 0.0, render_w, target_size.y);
    let mut cmds = Vec::with_capacity(DRUM_TRIGGER_MIXER_MAX_PRIMITIVES);
    let tokens = tokens_for(theme_id);
    let stats = DrumTriggerMixerView::render_with_stats(&mut cmds, rect, tokens, mixer_state);
    if target_size.x < render_w {
        let sx = target_size.x / render_w;
        scale_draw_commands_x(&mut cmds, sx);
    }
    (cmds, stats)
}

#[must_use]
pub fn measure_drum_trigger_studio_render_stats(
    state: &DrumTriggerStudioWorkspaceState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> DrumTriggerStudioRenderStats {
    let layout = DrumTriggerStudioSplitLayout::compute(viewport_size);

    let mut waveform_state = state.waveform_state.clone();
    waveform_state.theme_id = theme_id;
    let (_, waveform_stats) =
        render_waveform_fitted(&waveform_state, layout.waveform_size, theme_id);

    let mut mixer_state = state.mixer_state.clone();
    mixer_state.theme_id = theme_id;
    let (_, mixer_stats) = render_mixer_fitted(&mixer_state, layout.mixer_size, theme_id);

    let header_cmds = build_studio_header_commands(
        state,
        layout.header_size,
        4 + waveform_stats.total_primitives + mixer_stats.total_primitives,
    );
    let header_primitives = header_cmds.len();
    let total_primitives =
        header_primitives + waveform_stats.total_primitives + mixer_stats.total_primitives;

    debug_assert!(waveform_stats.total_primitives <= DRUM_TRIGGER_WAVEFORM_MAX_PRIMITIVES);
    debug_assert!(mixer_stats.total_primitives <= DRUM_TRIGGER_MIXER_MAX_PRIMITIVES);
    debug_assert!(total_primitives <= DRUM_TRIGGER_STUDIO_HARD_CEILING);

    DrumTriggerStudioRenderStats {
        header_primitives,
        waveform_stats,
        mixer_stats,
        total_primitives,
    }
}

pub fn build_drum_trigger_studio_view(
    state: &DrumTriggerStudioWorkspaceState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> DrumTriggerStudioRenderStats {
    let layout = DrumTriggerStudioSplitLayout::compute(viewport_size);
    let theme_id = state.theme_id;

    let mut waveform_state = state.waveform_state.clone();
    waveform_state.theme_id = theme_id;
    let (waveform_cmds, waveform_stats) =
        render_waveform_fitted(&waveform_state, layout.waveform_size, theme_id);

    let mut mixer_state = state.mixer_state.clone();
    mixer_state.theme_id = theme_id;
    let (mixer_cmds, mixer_stats) = render_mixer_fitted(&mixer_state, layout.mixer_size, theme_id);

    let total_est = 4 + waveform_stats.total_primitives + mixer_stats.total_primitives;
    let header_cmds = build_studio_header_commands(state, layout.header_size, total_est);
    let header_primitives = header_cmds.len();
    let total_primitives =
        header_primitives + waveform_stats.total_primitives + mixer_stats.total_primitives;

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_size.x))
        .height(Dim::px(layout.root_size.y))
        .gap(DRUM_TRIGGER_STUDIO_SPLIT_GAP_PX)
        .fill(Token::SURFACE_SUNKEN.raw());

    view.container(KEY_DRUM_TRIGGER_STUDIO_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_DRUM_TRIGGER_STUDIO_HEADER,
            Some(layout.header_size),
            header_cmds,
        );
        root.declare_semantic(
            KEY_DRUM_TRIGGER_STUDIO_HEADER,
            Role::Region,
            COPY_DRUM_TRIGGER_STUDIO_ACC_HEADER_ZH,
        );

        let body_desc = RawNodeDesc::container()
            .row()
            .width(Dim::px(layout.body_size.x))
            .height(Dim::px(layout.body_size.y))
            .gap(DRUM_TRIGGER_STUDIO_SPLIT_GAP_PX);

        root.container(KEY_DRUM_TRIGGER_STUDIO_BODY, body_desc, |body| {
            body.canvas_draw_list(
                KEY_DRUM_TRIGGER_WAVEFORM_CANVAS,
                Some(layout.waveform_size),
                waveform_cmds,
            );
            body.canvas_draw_list(
                KEY_DRUM_TRIGGER_MIXER_CANVAS,
                Some(layout.mixer_size),
                mixer_cmds,
            );
        });
    });

    view.declare_semantic(
        KEY_DRUM_TRIGGER_STUDIO_ROOT,
        Role::Region,
        COPY_DRUM_TRIGGER_STUDIO_ACC_ROOT_ZH,
    );

    DrumTriggerStudioRenderStats {
        header_primitives,
        waveform_stats,
        mixer_stats,
        total_primitives,
    }
}
