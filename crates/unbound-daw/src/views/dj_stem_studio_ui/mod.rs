use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_daw_core::dj_deck_model::DjStemStudioState;
use unbound_daw_core::dj_stem_studio_bridge::showcase_dj_stem_studio_state;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::bridge::dj_stem_studio_bridge::sync_views_from_core_state;
use crate::views::dj_stem_mixer_ui::{
    DJ_STEM_MIXER_MAX_PRIMITIVES, DJ_STUDIO_COMBINED_MAX_PRIMITIVES, DjStemMixerRenderStats,
    DjStemMixerState, KEY_DJ_STEM_MIXER_CANVAS, build_dj_stem_mixer_commands_with_stats,
};
use crate::views::dj_turntable_deck_ui::{
    DJ_TURNTABLE_DECK_MAX_PRIMITIVES, DeckViewMode, DjTurntableDeckState, DjTurntableRenderStats,
    KEY_DJ_TURNTABLE_DECK_CANVAS, build_dj_turntable_deck_commands_with_stats,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const DJ_STEM_STUDIO_COMBINED_MAX_PRIMITIVES: usize = 2350;
pub const DJ_STEM_STUDIO_HARD_CEILING_PRIMITIVES: usize = DJ_STUDIO_COMBINED_MAX_PRIMITIVES;
pub const STUDIO_HEADER_HEIGHT_PX: f32 = 44.0;
pub const STUDIO_SPLIT_GAP_PX: f32 = 8.0;

pub const COPY_STUDIO_TITLE_ZH: &str = "DJ 分轨演出工作室";
pub const COPY_STUDIO_SUBTITLE_ZH: &str =
    "四唱盘黑胶转盘 · 实时四分轨隔离 · 相位对齐与和声同步 · 节拍效果与双路监听";
pub const COPY_STUDIO_ACC_ROOT_ZH: &str = "DJ 分轨演出工作室复合工作区";
pub const COPY_STUDIO_ACC_HEADER_ZH: &str = "DJ 分轨演出工作室顶部状态栏";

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

pub const KEY_DJ_STEM_STUDIO_ROOT: u64 = canvas_key("daw_dj_stem_studio_root");
pub const KEY_DJ_STEM_STUDIO_HEADER: u64 = canvas_key("daw_dj_stem_studio_header");
pub const KEY_DJ_STEM_STUDIO_BODY: u64 = canvas_key("daw_dj_stem_studio_body");

#[derive(Debug, Clone, PartialEq)]
pub struct DjStemStudioWorkspaceState {
    pub theme_id: DawThemeId,
    pub core_state: DjStemStudioState,
    pub turntable_state: DjTurntableDeckState,
    pub mixer_state: DjStemMixerState,
}

impl Default for DjStemStudioWorkspaceState {
    fn default() -> Self {
        Self::showcase_for_theme(DawThemeId::Dark)
    }
}

impl DjStemStudioWorkspaceState {
    #[must_use]
    pub fn showcase_for_theme(theme_id: DawThemeId) -> Self {
        let core_state = showcase_dj_stem_studio_state();
        let view_mode = match theme_id {
            DawThemeId::Dark | DawThemeId::HighContrast => DeckViewMode::FourDeck,
            DawThemeId::Light | DawThemeId::WarmAnalog => DeckViewMode::TwoDeck,
        };
        let mut turntable_state = DjTurntableDeckState::performance_showcase(theme_id, view_mode);
        let mut mixer_state = DjStemMixerState::live_performance_showcase(theme_id);
        sync_views_from_core_state(&core_state, &mut turntable_state, &mut mixer_state);
        Self {
            theme_id,
            core_state,
            turntable_state,
            mixer_state,
        }
    }

    #[must_use]
    pub fn full_load_stress_for_theme(theme_id: DawThemeId) -> Self {
        let core_state = showcase_dj_stem_studio_state();
        let mut turntable_state =
            DjTurntableDeckState::full_load_stress_showcase(theme_id, DeckViewMode::FourDeck);
        let mut mixer_state = DjStemMixerState::full_load_stress_showcase(theme_id);
        sync_views_from_core_state(&core_state, &mut turntable_state, &mut mixer_state);
        Self {
            theme_id,
            core_state,
            turntable_state,
            mixer_state,
        }
    }

    pub fn set_theme(&mut self, theme_id: DawThemeId) {
        self.theme_id = theme_id;
        self.turntable_state.theme_id = theme_id;
        self.mixer_state.theme_id = theme_id;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DjStemStudioRenderStats {
    pub header_primitives: usize,
    pub turntable_stats: DjTurntableRenderStats,
    pub mixer_stats: DjStemMixerRenderStats,
    pub total_primitives: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DjStemStudioSplitLayout {
    pub root_size: Vec2,
    pub header_size: Vec2,
    pub turntable_size: Vec2,
    pub mixer_size: Vec2,
}

impl DjStemStudioSplitLayout {
    #[must_use]
    pub fn compute(viewport_size: Vec2) -> Self {
        let w = if viewport_size.x.is_finite() {
            viewport_size.x.max(1640.0)
        } else {
            1640.0
        };
        let h = if viewport_size.y.is_finite() {
            viewport_size.y.max(1360.0)
        } else {
            1360.0
        };
        let body_h = (h - STUDIO_HEADER_HEIGHT_PX - STUDIO_SPLIT_GAP_PX).max(1308.0);
        let turntable_h = ((body_h - STUDIO_SPLIT_GAP_PX) * 0.49).max(640.0);
        let mixer_h = (body_h - STUDIO_SPLIT_GAP_PX - turntable_h).max(660.0);
        let total_h = STUDIO_HEADER_HEIGHT_PX
            + STUDIO_SPLIT_GAP_PX
            + turntable_h
            + STUDIO_SPLIT_GAP_PX
            + mixer_h;
        Self {
            root_size: Vec2::new(w, total_h),
            header_size: Vec2::new(w, STUDIO_HEADER_HEIGHT_PX),
            turntable_size: Vec2::new(w, turntable_h),
            mixer_size: Vec2::new(w, mixer_h),
        }
    }
}

fn build_studio_header_commands(
    state: &DjStemStudioWorkspaceState,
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
        Rect::new(240.0, 14.0, 620.0, 18.0),
        COPY_STUDIO_SUBTITLE_ZH,
        12.0,
        Draw2dColor::Token(Token::TEXT_SECONDARY),
    ));
    let bpm_whole = state.core_state.master_bpm_milli / 1000;
    let bpm_frac = (state.core_state.master_bpm_milli % 1000) / 10;
    let mode_label = match state.turntable_state.view_mode {
        DeckViewMode::TwoDeck => "双唱盘",
        DeckViewMode::FourDeck => "四唱盘",
    };
    let summary = format!(
        "主时钟 {bpm_whole}.{bpm_frac:02} BPM · 模式 {mode_label} · 图元 {total_primitives_hint}/{DJ_STEM_STUDIO_COMBINED_MAX_PRIMITIVES}",
    );
    cmds.push(Draw2dCommand::text(
        Rect::new((header_size.x - 460.0).max(880.0), 14.0, 444.0, 18.0),
        summary,
        12.0,
        Draw2dColor::Token(Token::ACCENT),
    ));
    cmds
}

#[must_use]
pub fn measure_dj_stem_studio_render_stats(
    state: &DjStemStudioWorkspaceState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> DjStemStudioRenderStats {
    let layout = DjStemStudioSplitLayout::compute(viewport_size);
    let mut turntable_state = state.turntable_state.clone();
    turntable_state.theme_id = theme_id;
    let (_, turntable_stats) = build_dj_turntable_deck_commands_with_stats(
        &turntable_state,
        layout.turntable_size,
        theme_id,
    );

    let mut mixer_state = state.mixer_state.clone();
    mixer_state.theme_id = theme_id;
    let (_, mixer_stats) =
        build_dj_stem_mixer_commands_with_stats(&mixer_state, layout.mixer_size, theme_id);

    let header_cmds = build_studio_header_commands(
        state,
        layout.header_size,
        turntable_stats.total_primitives + mixer_stats.total_primitives + 4,
    );
    let header_primitives = header_cmds.len();
    let total_primitives =
        header_primitives + turntable_stats.total_primitives + mixer_stats.total_primitives;

    debug_assert!(turntable_stats.total_primitives <= DJ_TURNTABLE_DECK_MAX_PRIMITIVES);
    debug_assert!(mixer_stats.total_primitives <= DJ_STEM_MIXER_MAX_PRIMITIVES);
    debug_assert!(total_primitives <= DJ_STEM_STUDIO_HARD_CEILING_PRIMITIVES);

    DjStemStudioRenderStats {
        header_primitives,
        turntable_stats,
        mixer_stats,
        total_primitives,
    }
}

pub fn build_dj_stem_studio_view(
    state: &DjStemStudioWorkspaceState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> DjStemStudioRenderStats {
    let layout = DjStemStudioSplitLayout::compute(viewport_size);
    let theme_id = state.theme_id;

    let mut turntable_state = state.turntable_state.clone();
    turntable_state.theme_id = theme_id;
    let (mut turntable_cmds, mut turntable_stats) = build_dj_turntable_deck_commands_with_stats(
        &turntable_state,
        layout.turntable_size,
        theme_id,
    );

    let mut mixer_state = state.mixer_state.clone();
    mixer_state.theme_id = theme_id;
    let (mut mixer_cmds, mut mixer_stats) =
        build_dj_stem_mixer_commands_with_stats(&mixer_state, layout.mixer_size, theme_id);

    let header_budget = 4usize;
    let max_body = DJ_STEM_STUDIO_COMBINED_MAX_PRIMITIVES.saturating_sub(header_budget);
    if turntable_cmds.len() + mixer_cmds.len() > max_body {
        let mixer_cap = mixer_cmds.len().min(DJ_STEM_MIXER_MAX_PRIMITIVES);
        mixer_cmds.truncate(mixer_cap);
        let turntable_cap = max_body.saturating_sub(mixer_cmds.len());
        turntable_cmds.truncate(turntable_cap);
        turntable_stats.total_primitives = turntable_cmds.len();
        mixer_stats.total_primitives = mixer_cmds.len();
    }

    let total_est = header_budget + turntable_stats.total_primitives + mixer_stats.total_primitives;
    let header_cmds = build_studio_header_commands(state, layout.header_size, total_est);
    let header_primitives = header_cmds.len();
    let total_primitives =
        header_primitives + turntable_stats.total_primitives + mixer_stats.total_primitives;

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_size.x))
        .height(Dim::px(layout.root_size.y))
        .gap(STUDIO_SPLIT_GAP_PX)
        .fill(Token::SURFACE_SUNKEN.raw());

    view.container(KEY_DJ_STEM_STUDIO_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_DJ_STEM_STUDIO_HEADER,
            Some(layout.header_size),
            header_cmds,
        );
        root.declare_semantic(
            KEY_DJ_STEM_STUDIO_HEADER,
            Role::Region,
            COPY_STUDIO_ACC_HEADER_ZH,
        );

        let body_desc = RawNodeDesc::container()
            .column()
            .width(Dim::px(layout.root_size.x))
            .height(Dim::px(
                layout.turntable_size.y + STUDIO_SPLIT_GAP_PX + layout.mixer_size.y,
            ))
            .gap(STUDIO_SPLIT_GAP_PX);

        root.container(KEY_DJ_STEM_STUDIO_BODY, body_desc, |body| {
            body.canvas_draw_list(
                KEY_DJ_TURNTABLE_DECK_CANVAS,
                Some(layout.turntable_size),
                turntable_cmds,
            );
            body.canvas_draw_list(
                KEY_DJ_STEM_MIXER_CANVAS,
                Some(layout.mixer_size),
                mixer_cmds,
            );
        });
    });

    view.declare_semantic(
        KEY_DJ_STEM_STUDIO_ROOT,
        Role::Region,
        COPY_STUDIO_ACC_ROOT_ZH,
    );

    DjStemStudioRenderStats {
        header_primitives,
        turntable_stats,
        mixer_stats,
        total_primitives,
    }
}
