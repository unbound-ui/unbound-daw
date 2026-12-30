use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_daw_core::algorithmic_polyrhythm_model::AlgorithmicPolyrhythmStudioState;
use unbound_daw_dsp::polyrhythm_midi_gen_dsp::PolyrhythmTelemetryFrame;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::euclidean_polyrhythm_wheel_ui::{
    EUCLIDEAN_POLYRHYTHM_WHEEL_MAX_PRIMITIVES, EuclideanWheelProps, KEY_EUCLIDEAN_WHEEL_CANVAS,
    render_euclidean_wheel_canvas,
};
use crate::views::markov_lsystem_studio_ui::{
    KEY_MARKOV_LSYSTEM_CANVAS, MARKOV_LSYSTEM_STUDIO_MAX_PRIMITIVES, MarkovLSystemProps,
    MarkovLSystemRenderStats, MarkovLSystemStudioView, VariationSlotId,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub const POLYRHYTHM_STUDIO_COMBINED_MAX_PRIMITIVES: usize = 2350;
pub const POLYRHYTHM_STUDIO_HARD_CEILING_PRIMITIVES: usize = 2400;
pub const STUDIO_HEADER_HEIGHT_PX: f32 = 44.0;
pub const STUDIO_SPLIT_GAP_PX: f32 = 10.0;

pub const COPY_STUDIO_TITLE_ZH: &str = "欧几里得复节奏与算法作曲工作室";
pub const COPY_STUDIO_SUBTITLE_ZH: &str =
    "同心复节奏圆盘 · 马尔可夫热力矩阵 · 分形L系统 · 零分配64复音MIDI引擎";
pub const COPY_STUDIO_ACC_ROOT_ZH: &str = "欧几里得复节奏与算法作曲工作室复合工作区";
pub const COPY_STUDIO_ACC_HEADER_ZH: &str = "算法复节奏工作室状态栏";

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

pub const KEY_POLYRHYTHM_STUDIO_ROOT: u64 = canvas_key("daw_polyrhythm_studio_root");
pub const KEY_POLYRHYTHM_STUDIO_HEADER: u64 = canvas_key("daw_polyrhythm_studio_header");
pub const KEY_POLYRHYTHM_STUDIO_BODY: u64 = canvas_key("daw_polyrhythm_studio_body");

#[derive(Debug, Clone, PartialEq)]
pub struct PolyrhythmStudioWorkspaceState {
    pub theme_id: DawThemeId,
    pub studio_state: AlgorithmicPolyrhythmStudioState,
    pub wheel_props: EuclideanWheelProps,
    pub markov_props: MarkovLSystemProps,
    pub last_telemetry: PolyrhythmTelemetryFrame,
    pub last_baked_clip_notes: usize,
}

impl Default for PolyrhythmStudioWorkspaceState {
    fn default() -> Self {
        Self::showcase_for_theme(DawThemeId::Dark)
    }
}

impl PolyrhythmStudioWorkspaceState {
    #[must_use]
    pub fn showcase_for_theme(theme_id: DawThemeId) -> Self {
        let mut wheel_props = EuclideanWheelProps::demo_studio(theme_id);
        let mut markov_props = MarkovLSystemProps::demo_full_load(theme_id);
        match theme_id {
            DawThemeId::Dark => {
                wheel_props.variation_slot = 0;
                markov_props.variation_slot = VariationSlotId::A;
            }
            DawThemeId::Light => {
                wheel_props.variation_slot = 1;
                wheel_props.bpm = 120.0;
                markov_props.variation_slot = VariationSlotId::B;
            }
            DawThemeId::WarmAnalog => {
                wheel_props.variation_slot = 2;
                wheel_props.bpm = 116.0;
                markov_props.variation_slot = VariationSlotId::C;
            }
            DawThemeId::HighContrast => {
                wheel_props.variation_slot = 3;
                wheel_props.bpm = 128.0;
                markov_props.variation_slot = VariationSlotId::D;
            }
        }
        Self {
            theme_id,
            studio_state: AlgorithmicPolyrhythmStudioState::default(),
            wheel_props,
            markov_props,
            last_telemetry: PolyrhythmTelemetryFrame::default(),
            last_baked_clip_notes: 0,
        }
    }

    pub fn set_theme(&mut self, theme_id: DawThemeId) {
        self.theme_id = theme_id;
        self.wheel_props.theme_id = theme_id;
        self.markov_props.theme_id = theme_id;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PolyrhythmStudioRenderStats {
    pub header_primitives: usize,
    pub wheel_primitives: usize,
    pub markov_stats: MarkovLSystemRenderStats,
    pub total_primitives: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PolyrhythmStudioSplitLayout {
    pub root_size: Vec2,
    pub header_size: Vec2,
    pub wheel_size: Vec2,
    pub markov_size: Vec2,
}

impl PolyrhythmStudioSplitLayout {
    #[must_use]
    pub fn compute(viewport_size: Vec2) -> Self {
        let w = if viewport_size.x.is_finite() {
            viewport_size.x.max(1560.0)
        } else {
            1600.0
        };
        let h = if viewport_size.y.is_finite() {
            viewport_size.y.max(760.0)
        } else {
            860.0
        };
        let body_h = (h - STUDIO_HEADER_HEIGHT_PX - STUDIO_SPLIT_GAP_PX).max(640.0);
        let wheel_w = ((w - STUDIO_SPLIT_GAP_PX) * 0.50).max(760.0);
        let markov_w = (w - STUDIO_SPLIT_GAP_PX - wheel_w).max(760.0);
        let total_w = wheel_w + STUDIO_SPLIT_GAP_PX + markov_w;
        Self {
            root_size: Vec2::new(
                total_w,
                STUDIO_HEADER_HEIGHT_PX + STUDIO_SPLIT_GAP_PX + body_h,
            ),
            header_size: Vec2::new(total_w, STUDIO_HEADER_HEIGHT_PX),
            wheel_size: Vec2::new(wheel_w, body_h),
            markov_size: Vec2::new(markov_w, body_h),
        }
    }
}

fn slot_label(slot: VariationSlotId) -> &'static str {
    match slot {
        VariationSlotId::A => "A",
        VariationSlotId::B => "B",
        VariationSlotId::C => "C",
        VariationSlotId::D => "D",
    }
}

fn build_studio_header_commands(
    state: &PolyrhythmStudioWorkspaceState,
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
        15.5,
        Draw2dColor::Token(Token::TEXT_PRIMARY),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(312.0, 14.0, 560.0, 18.0),
        COPY_STUDIO_SUBTITLE_ZH,
        11.5,
        Draw2dColor::Token(Token::TEXT_SECONDARY),
    ));
    let summary = format!(
        "变体 {} · 声轨 {} · 活跃复音 {} · 图元 {}/{}",
        slot_label(state.markov_props.variation_slot),
        state.wheel_props.lanes.len(),
        state.wheel_props.active_note_count,
        total_primitives_hint,
        POLYRHYTHM_STUDIO_COMBINED_MAX_PRIMITIVES,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new((header_size.x - 420.0).max(880.0), 14.0, 404.0, 18.0),
        summary,
        12.0,
        Draw2dColor::Token(Token::ACCENT),
    ));
    cmds
}

#[must_use]
pub fn measure_polyrhythm_studio_render_stats(
    state: &PolyrhythmStudioWorkspaceState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> PolyrhythmStudioRenderStats {
    let layout = PolyrhythmStudioSplitLayout::compute(viewport_size);
    let theme = StudioThemeTokens::for_theme(theme_id);

    let mut wheel_props = state.wheel_props.clone();
    wheel_props.theme_id = theme_id;
    let wheel_cmds = render_euclidean_wheel_canvas(
        &wheel_props,
        theme,
        layout.wheel_size.x,
        layout.wheel_size.y,
    );
    let wheel_primitives = wheel_cmds.len();

    let mut markov_props = state.markov_props.clone();
    markov_props.theme_id = theme_id;
    let markov_rect = Rect::new(0.0, 0.0, layout.markov_size.x, layout.markov_size.y);
    let mut markov_cmds = Vec::with_capacity(512);
    let markov_stats = MarkovLSystemStudioView::render_with_stats(
        &mut markov_cmds,
        markov_rect,
        theme,
        &markov_props,
    );

    let header_cmds = build_studio_header_commands(
        state,
        layout.header_size,
        wheel_primitives + markov_stats.total_primitives + 4,
    );
    let header_primitives = header_cmds.len();
    let total_primitives = header_primitives + wheel_primitives + markov_stats.total_primitives;

    debug_assert!(wheel_primitives <= EUCLIDEAN_POLYRHYTHM_WHEEL_MAX_PRIMITIVES);
    debug_assert!(markov_stats.total_primitives <= MARKOV_LSYSTEM_STUDIO_MAX_PRIMITIVES);
    debug_assert!(total_primitives <= POLYRHYTHM_STUDIO_COMBINED_MAX_PRIMITIVES);
    debug_assert!(total_primitives <= POLYRHYTHM_STUDIO_HARD_CEILING_PRIMITIVES);

    PolyrhythmStudioRenderStats {
        header_primitives,
        wheel_primitives,
        markov_stats,
        total_primitives,
    }
}

pub fn build_polyrhythm_studio_view(
    state: &PolyrhythmStudioWorkspaceState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> PolyrhythmStudioRenderStats {
    let layout = PolyrhythmStudioSplitLayout::compute(viewport_size);
    let theme_id = state.theme_id;
    let theme = StudioThemeTokens::for_theme(theme_id);

    let mut wheel_props = state.wheel_props.clone();
    wheel_props.theme_id = theme_id;
    let wheel_cmds = render_euclidean_wheel_canvas(
        &wheel_props,
        theme,
        layout.wheel_size.x,
        layout.wheel_size.y,
    );
    let wheel_primitives = wheel_cmds.len();

    let mut markov_props = state.markov_props.clone();
    markov_props.theme_id = theme_id;
    let markov_rect = Rect::new(0.0, 0.0, layout.markov_size.x, layout.markov_size.y);
    let mut markov_cmds = Vec::with_capacity(512);
    let markov_stats = MarkovLSystemStudioView::render_with_stats(
        &mut markov_cmds,
        markov_rect,
        theme,
        &markov_props,
    );

    let header_cmds = build_studio_header_commands(
        state,
        layout.header_size,
        wheel_primitives + markov_stats.total_primitives + 4,
    );
    let header_primitives = header_cmds.len();
    let total_primitives = header_primitives + wheel_primitives + markov_stats.total_primitives;

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_size.x))
        .height(Dim::px(layout.root_size.y))
        .gap(STUDIO_SPLIT_GAP_PX)
        .fill(Token::SURFACE_SUNKEN.raw());

    view.container(KEY_POLYRHYTHM_STUDIO_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_POLYRHYTHM_STUDIO_HEADER,
            Some(layout.header_size),
            header_cmds,
        );
        root.declare_semantic(
            KEY_POLYRHYTHM_STUDIO_HEADER,
            Role::Region,
            COPY_STUDIO_ACC_HEADER_ZH,
        );

        let body_desc = RawNodeDesc::container()
            .row()
            .width(Dim::px(layout.root_size.x))
            .height(Dim::px(layout.wheel_size.y))
            .gap(STUDIO_SPLIT_GAP_PX);

        root.container(KEY_POLYRHYTHM_STUDIO_BODY, body_desc, |body| {
            body.canvas_draw_list(
                KEY_EUCLIDEAN_WHEEL_CANVAS,
                Some(layout.wheel_size),
                wheel_cmds,
            );
            body.canvas_draw_list(
                KEY_MARKOV_LSYSTEM_CANVAS,
                Some(layout.markov_size),
                markov_cmds,
            );
        });
    });

    view.declare_semantic(
        KEY_POLYRHYTHM_STUDIO_ROOT,
        Role::Region,
        COPY_STUDIO_ACC_ROOT_ZH,
    );

    PolyrhythmStudioRenderStats {
        header_primitives,
        wheel_primitives,
        markov_stats,
        total_primitives,
    }
}
