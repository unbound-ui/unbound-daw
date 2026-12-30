use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_daw_core::sound_library_index::SoundLibraryState;
use unbound_daw_core::sound_library_studio_bridge::showcase_sound_library_state;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::bridge::sound_library_studio_bridge::{
    sync_audition_deck_from_selected, sync_browser_from_library,
};
use crate::views::audition_deck_ui::{
    AUDITION_DECK_MAX_FRAME_PRIMITIVES, AuditionDeckState, build_audition_deck_view,
};
use crate::views::sound_library_browser_ui::{
    MAX_BROWSER_FRAME_PRIMITIVES, SoundLibraryBrowserState, build_sound_library_browser_view,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const SOUND_LIBRARY_STUDIO_COMBINED_MAX_PRIMITIVES: usize = 2350;
pub const SOUND_LIBRARY_STUDIO_HARD_CEILING_PRIMITIVES: usize = 2400;
pub const STUDIO_HEADER_HEIGHT_PX: f32 = 44.0;
pub const STUDIO_SPLIT_GAP_PX: f32 = 8.0;
pub const STUDIO_AUDITION_DECK_HEIGHT_PX: f32 = 256.0;

pub const COPY_STUDIO_TITLE_ZH: &str = "采样音色库与同步试听工作台";
pub const COPY_STUDIO_SUBTITLE_ZH: &str =
    "多维倒排检索 · 智能音频特征索引 · 节拍调性同步试听与一键拖轨";
pub const COPY_STUDIO_ACC_ROOT_ZH: &str = "采样音色库与同步试听复合工作区";
pub const COPY_STUDIO_ACC_HEADER_ZH: &str = "采样音色库工作台顶部状态栏";
pub const COPY_STUDIO_ACC_BROWSER_ZH: &str = "采样素材多维浏览器画布";
pub const COPY_STUDIO_ACC_AUDITION_ZH: &str = "底部节拍同步试听波形台";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_STUDIO_TITLE_ZH,
    COPY_STUDIO_SUBTITLE_ZH,
    COPY_STUDIO_ACC_ROOT_ZH,
    COPY_STUDIO_ACC_HEADER_ZH,
    COPY_STUDIO_ACC_BROWSER_ZH,
    COPY_STUDIO_ACC_AUDITION_ZH,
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

pub const KEY_SOUND_LIBRARY_STUDIO_ROOT: u64 = studio_key("daw_sound_library_studio_root");
pub const KEY_SOUND_LIBRARY_STUDIO_HEADER: u64 = studio_key("daw_sound_library_studio_header");
pub const KEY_SOUND_LIBRARY_STUDIO_BODY: u64 = studio_key("daw_sound_library_studio_body");
pub const KEY_SOUND_LIBRARY_BROWSER_CANVAS: u64 = studio_key("daw_sound_library_browser_canvas");
pub const KEY_SOUND_LIBRARY_AUDITION_CANVAS: u64 = studio_key("daw_sound_library_audition_canvas");

#[derive(Debug, Clone, PartialEq)]
pub struct SoundLibraryStudioWorkspaceState {
    pub theme_id: DawThemeId,
    pub library_state: SoundLibraryState,
    pub browser_state: SoundLibraryBrowserState,
    pub deck_state: AuditionDeckState,
}

impl Default for SoundLibraryStudioWorkspaceState {
    fn default() -> Self {
        Self::showcase_for_theme(DawThemeId::Dark)
    }
}

impl SoundLibraryStudioWorkspaceState {
    #[must_use]
    pub fn showcase_for_theme(theme_id: DawThemeId) -> Self {
        let library_state = showcase_sound_library_state();
        let mut browser_state = SoundLibraryBrowserState::default();
        sync_browser_from_library(&library_state, &mut browser_state);

        let mut deck_state = AuditionDeckState::new_full_load_sample();
        sync_audition_deck_from_selected(
            &library_state,
            browser_state.selected_sample_id,
            128.0,
            "C大调",
            &mut deck_state,
        );
        deck_state.is_playing = true;
        deck_state.playhead_norm = 0.36;
        deck_state.peak_meter_l = 0.74;
        deck_state.peak_meter_r = 0.69;
        deck_state.drag_to_track_active = true;

        Self {
            theme_id,
            library_state,
            browser_state,
            deck_state,
        }
    }

    pub fn set_theme(&mut self, theme_id: DawThemeId) {
        self.theme_id = theme_id;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SoundLibraryStudioRenderStats {
    pub header_primitives: usize,
    pub browser_primitives: usize,
    pub audition_deck_primitives: usize,
    pub total_primitives: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoundLibraryStudioLayout {
    pub root_size: Vec2,
    pub header_size: Vec2,
    pub browser_size: Vec2,
    pub audition_size: Vec2,
}

impl SoundLibraryStudioLayout {
    #[must_use]
    pub fn compute(viewport_size: Vec2) -> Self {
        let w = if viewport_size.x.is_finite() {
            viewport_size.x.max(1280.0)
        } else {
            1680.0
        };
        let h = if viewport_size.y.is_finite() {
            viewport_size.y.max(760.0)
        } else {
            880.0
        };
        let audition_h = STUDIO_AUDITION_DECK_HEIGHT_PX.min((h * 0.32).max(200.0));
        let browser_h =
            (h - STUDIO_HEADER_HEIGHT_PX - audition_h - STUDIO_SPLIT_GAP_PX * 2.0).max(420.0);
        let total_h = STUDIO_HEADER_HEIGHT_PX + browser_h + audition_h + STUDIO_SPLIT_GAP_PX * 2.0;
        Self {
            root_size: Vec2::new(w, total_h),
            header_size: Vec2::new(w, STUDIO_HEADER_HEIGHT_PX),
            browser_size: Vec2::new(w, browser_h),
            audition_size: Vec2::new(w, audition_h),
        }
    }
}

fn build_studio_header_commands(
    state: &SoundLibraryStudioWorkspaceState,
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
        Rect::new(16.0, 10.0, 280.0, 24.0),
        COPY_STUDIO_TITLE_ZH,
        16.0,
        Draw2dColor::Token(Token::TEXT_PRIMARY),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(304.0, 14.0, 620.0, 18.0),
        COPY_STUDIO_SUBTITLE_ZH,
        12.0,
        Draw2dColor::Token(Token::TEXT_SECONDARY),
    ));
    let total_samples = state.library_state.records.len();
    let fav_count = state.library_state.favorites.len();
    let col_count = state.library_state.smart_collections.len();
    let summary = format!(
        "素材库 {total_samples} 条 · 收藏 {fav_count} · 智能合集 {col_count} · 宿主 {:.0} 拍/分 · 图元 {total_primitives_hint}/{SOUND_LIBRARY_STUDIO_COMBINED_MAX_PRIMITIVES}",
        state.deck_state.host_bpm
    );
    cmds.push(Draw2dCommand::text(
        Rect::new((header_size.x - 560.0).max(920.0), 14.0, 544.0, 18.0),
        summary,
        12.0,
        Draw2dColor::Token(Token::ACCENT),
    ));
    cmds
}

fn clamp_combined_draw_commands(
    browser_cmds: &mut Vec<Draw2dCommand>,
    audition_cmds: &mut Vec<Draw2dCommand>,
    header_budget: usize,
) {
    let max_body = SOUND_LIBRARY_STUDIO_COMBINED_MAX_PRIMITIVES.saturating_sub(header_budget);
    if browser_cmds.len() > MAX_BROWSER_FRAME_PRIMITIVES {
        browser_cmds.truncate(MAX_BROWSER_FRAME_PRIMITIVES);
    }
    if audition_cmds.len() > AUDITION_DECK_MAX_FRAME_PRIMITIVES {
        audition_cmds.truncate(AUDITION_DECK_MAX_FRAME_PRIMITIVES);
    }
    if browser_cmds.len() + audition_cmds.len() > max_body {
        let audition_cap = audition_cmds.len().min(AUDITION_DECK_MAX_FRAME_PRIMITIVES);
        audition_cmds.truncate(audition_cap);
        let browser_cap = max_body.saturating_sub(audition_cmds.len());
        browser_cmds.truncate(browser_cap);
    }
}

#[must_use]
pub fn measure_sound_library_studio_render_stats(
    state: &SoundLibraryStudioWorkspaceState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> SoundLibraryStudioRenderStats {
    let layout = SoundLibraryStudioLayout::compute(viewport_size);
    let browser_rect = Rect::new(0.0, 0.0, layout.browser_size.x, layout.browser_size.y);
    let audition_rect = Rect::new(0.0, 0.0, layout.audition_size.x, layout.audition_size.y);

    let mut browser_cmds =
        build_sound_library_browser_view(&state.browser_state, browser_rect, theme_id);
    let mut audition_cmds = build_audition_deck_view(&state.deck_state, audition_rect, theme_id);

    let header_budget = 4usize;
    clamp_combined_draw_commands(&mut browser_cmds, &mut audition_cmds, header_budget);

    let browser_primitives = browser_cmds.len();
    let audition_deck_primitives = audition_cmds.len();
    let header_cmds = build_studio_header_commands(
        state,
        layout.header_size,
        header_budget + browser_primitives + audition_deck_primitives,
    );
    let header_primitives = header_cmds.len();
    let total_primitives = header_primitives + browser_primitives + audition_deck_primitives;

    debug_assert!(browser_primitives <= MAX_BROWSER_FRAME_PRIMITIVES);
    debug_assert!(audition_deck_primitives <= AUDITION_DECK_MAX_FRAME_PRIMITIVES);
    debug_assert!(total_primitives <= SOUND_LIBRARY_STUDIO_COMBINED_MAX_PRIMITIVES);
    debug_assert!(total_primitives <= SOUND_LIBRARY_STUDIO_HARD_CEILING_PRIMITIVES);

    SoundLibraryStudioRenderStats {
        header_primitives,
        browser_primitives,
        audition_deck_primitives,
        total_primitives,
    }
}

pub fn build_sound_library_studio_view(
    state: &SoundLibraryStudioWorkspaceState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> SoundLibraryStudioRenderStats {
    let layout = SoundLibraryStudioLayout::compute(viewport_size);
    let theme_id = state.theme_id;
    let browser_rect = Rect::new(0.0, 0.0, layout.browser_size.x, layout.browser_size.y);
    let audition_rect = Rect::new(0.0, 0.0, layout.audition_size.x, layout.audition_size.y);

    let mut browser_cmds =
        build_sound_library_browser_view(&state.browser_state, browser_rect, theme_id);
    let mut audition_cmds = build_audition_deck_view(&state.deck_state, audition_rect, theme_id);

    let header_budget = 4usize;
    clamp_combined_draw_commands(&mut browser_cmds, &mut audition_cmds, header_budget);

    let browser_primitives = browser_cmds.len();
    let audition_deck_primitives = audition_cmds.len();
    let total_est = header_budget + browser_primitives + audition_deck_primitives;
    let header_cmds = build_studio_header_commands(state, layout.header_size, total_est);
    let header_primitives = header_cmds.len();
    let total_primitives = header_primitives + browser_primitives + audition_deck_primitives;

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_size.x))
        .height(Dim::px(layout.root_size.y))
        .gap(STUDIO_SPLIT_GAP_PX)
        .fill(Token::SURFACE_SUNKEN.raw());

    view.container(KEY_SOUND_LIBRARY_STUDIO_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_SOUND_LIBRARY_STUDIO_HEADER,
            Some(layout.header_size),
            header_cmds,
        );
        root.declare_semantic(
            KEY_SOUND_LIBRARY_STUDIO_HEADER,
            Role::Region,
            COPY_STUDIO_ACC_HEADER_ZH,
        );

        let body_h = layout.browser_size.y + STUDIO_SPLIT_GAP_PX + layout.audition_size.y;
        let body_desc = RawNodeDesc::container()
            .column()
            .width(Dim::px(layout.root_size.x))
            .height(Dim::px(body_h))
            .gap(STUDIO_SPLIT_GAP_PX);

        root.container(KEY_SOUND_LIBRARY_STUDIO_BODY, body_desc, |body| {
            body.canvas_draw_list(
                KEY_SOUND_LIBRARY_BROWSER_CANVAS,
                Some(layout.browser_size),
                browser_cmds,
            );
            body.declare_semantic(
                KEY_SOUND_LIBRARY_BROWSER_CANVAS,
                Role::Region,
                COPY_STUDIO_ACC_BROWSER_ZH,
            );
            body.canvas_draw_list(
                KEY_SOUND_LIBRARY_AUDITION_CANVAS,
                Some(layout.audition_size),
                audition_cmds,
            );
            body.declare_semantic(
                KEY_SOUND_LIBRARY_AUDITION_CANVAS,
                Role::Region,
                COPY_STUDIO_ACC_AUDITION_ZH,
            );
        });
    });

    view.declare_semantic(
        KEY_SOUND_LIBRARY_STUDIO_ROOT,
        Role::Region,
        COPY_STUDIO_ACC_ROOT_ZH,
    );

    SoundLibraryStudioRenderStats {
        header_primitives,
        browser_primitives,
        audition_deck_primitives,
        total_primitives,
    }
}
