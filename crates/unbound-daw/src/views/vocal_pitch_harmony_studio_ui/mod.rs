use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_daw_core::vocal_harmony_model::VocalHarmonyStudioState;
use unbound_daw_core::vocal_pitch_blob_model::VocalPitchHarmonyDocument;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_theme::ssot::DawThemeId;
use crate::views::vocal_choir_stage_ui::{
    KEY_VOCAL_CHOIR_STAGE_CANVAS, VOCAL_CHOIR_STAGE_MAX_PRIMITIVES, VocalChoirStageRenderStats,
    VocalChoirStageUiState, build_vocal_choir_stage_commands_with_stats,
};
use crate::views::vocal_harmony_console_ui::{
    KEY_VOCAL_CONSOLE_CANVAS, VOCAL_CONSOLE_MAX_PRIMITIVES, VocalHarmonyConsoleRenderStats,
    VocalHarmonyConsoleState, render_vocal_harmony_console_with_stats,
};
use crate::views::vocal_harmony_mixer_ui::{
    KEY_VOCAL_HARMONY_MIXER_CANVAS, VOCALHARM_MIXER_MAX_PRIMITIVES, VocalHarmonyMixerRenderStats,
    VocalHarmonyMixerState, build_vocal_harmony_mixer_draw_commands,
};
use crate::views::vocal_pitch_blob_canvas_ui::{
    KEY_VOCAL_BLOB_CANVAS, VOCAL_BLOB_CANVAS_MAX_PRIMITIVES, VocalPitchBlobCanvasState,
    VocalPitchBlobRenderStats, render_vocal_pitch_blob_canvas_with_stats,
};

pub const VOCAL_PITCH_HARMONY_STUDIO_HEADER_BUDGET: usize = 24;
pub const VOCAL_PITCH_HARMONY_STUDIO_TARGET_BUDGET: usize = 2350;
pub const VOCAL_PITCH_HARMONY_STUDIO_CHOIR_TARGET_BUDGET: usize = 2374;
pub const VOCAL_PITCH_HARMONY_STUDIO_HARD_CEILING: usize = 2400;
pub const STUDIO_HEADER_HEIGHT_PX: f32 = 44.0;
pub const STUDIO_SPLIT_GAP_PX: f32 = 10.0;

pub const COPY_STUDIO_TITLE_ZH: &str = "多轨人声修音与和声工作台";
pub const COPY_STUDIO_SUBTITLE_ZH: &str = "液滴音高对齐 · 倒谱共振峰保持 · 八声部合唱舞台";
pub const COPY_STUDIO_ACC_ROOT_ZH: &str = "多轨人声修音与和声工作台复合工作区";
pub const COPY_STUDIO_ACC_HEADER_ZH: &str = "多轨人声修音与和声工作台状态栏";
pub const COPY_SUBTAB_PITCH_BLOB_ZH: &str = "液滴修音与对齐";
pub const COPY_SUBTAB_CHOIR_STAGE_ZH: &str = "八声部合唱舞台";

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

pub const KEY_VOCAL_PITCH_HARMONY_STUDIO_ROOT: u64 =
    canvas_key("daw_vocal_pitch_harmony_studio_root");
pub const KEY_VOCAL_PITCH_HARMONY_STUDIO_HEADER: u64 =
    canvas_key("daw_vocal_pitch_harmony_studio_header");
pub const KEY_VOCAL_PITCH_HARMONY_STUDIO_BODY: u64 =
    canvas_key("daw_vocal_pitch_harmony_studio_body");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VocalStudioSubTab {
    #[default]
    PitchBlobAndAlign,
    ChoirHarmonyStage,
}

impl VocalStudioSubTab {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::PitchBlobAndAlign => COPY_SUBTAB_PITCH_BLOB_ZH,
            Self::ChoirHarmonyStage => COPY_SUBTAB_CHOIR_STAGE_ZH,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VocalPitchHarmonyStudioWorkspaceState {
    pub theme_id: DawThemeId,
    pub active_sub_tab: VocalStudioSubTab,
    pub document: VocalPitchHarmonyDocument,
    pub choir_document: VocalHarmonyStudioState,
    pub canvas_state: VocalPitchBlobCanvasState,
    pub console_state: VocalHarmonyConsoleState,
    pub choir_stage_state: VocalChoirStageUiState,
    pub choir_mixer_state: VocalHarmonyMixerState,
}

impl Default for VocalPitchHarmonyStudioWorkspaceState {
    fn default() -> Self {
        Self::showcase_for_theme(DawThemeId::Dark)
    }
}

impl VocalPitchHarmonyStudioWorkspaceState {
    #[must_use]
    pub fn showcase_for_theme(theme_id: DawThemeId) -> Self {
        Self::showcase_for_theme_and_tab(theme_id, VocalStudioSubTab::PitchBlobAndAlign)
    }

    #[must_use]
    pub fn showcase_for_theme_and_tab(
        theme_id: DawThemeId,
        active_sub_tab: VocalStudioSubTab,
    ) -> Self {
        let canvas_state = VocalPitchBlobCanvasState::full_load_showcase(theme_id);
        let console_state = VocalHarmonyConsoleState::full_load_showcase(theme_id);
        let choir_stage_state = VocalChoirStageUiState::eight_voice_choir_showcase(theme_id);
        let choir_mixer_state = VocalHarmonyMixerState::default_demo(theme_id);
        let choir_document = choir_mixer_state.studio.clone();
        Self {
            theme_id,
            active_sub_tab,
            document: VocalPitchHarmonyDocument::default(),
            choir_document,
            canvas_state,
            console_state,
            choir_stage_state,
            choir_mixer_state,
        }
    }

    pub fn set_active_sub_tab(&mut self, sub_tab: VocalStudioSubTab) {
        self.active_sub_tab = sub_tab;
    }

    pub fn set_theme(&mut self, theme_id: DawThemeId) {
        self.theme_id = theme_id;
        self.canvas_state.theme_id = theme_id;
        self.console_state.theme_id = theme_id;
        self.choir_stage_state.theme_id = theme_id;
        self.choir_mixer_state.theme_id = theme_id;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VocalPitchHarmonyStudioRenderStats {
    pub active_sub_tab: VocalStudioSubTab,
    pub header_primitives: usize,
    pub canvas_stats: VocalPitchBlobRenderStats,
    pub console_stats: VocalHarmonyConsoleRenderStats,
    pub choir_stage_stats: Option<VocalChoirStageRenderStats>,
    pub choir_mixer_stats: Option<VocalHarmonyMixerRenderStats>,
    pub total_primitives: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VocalPitchHarmonyStudioSplitLayout {
    pub root_size: Vec2,
    pub header_size: Vec2,
    pub canvas_size: Vec2,
    pub console_size: Vec2,
}

impl VocalPitchHarmonyStudioSplitLayout {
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
        let body_h = (h - STUDIO_HEADER_HEIGHT_PX - STUDIO_SPLIT_GAP_PX * 2.0).max(1000.0);
        let canvas_h = (body_h * 0.48).max(480.0);
        let console_h = (body_h - canvas_h).max(520.0);
        let total_h = STUDIO_HEADER_HEIGHT_PX + STUDIO_SPLIT_GAP_PX * 2.0 + canvas_h + console_h;
        Self {
            root_size: Vec2::new(w, total_h),
            header_size: Vec2::new(w, STUDIO_HEADER_HEIGHT_PX),
            canvas_size: Vec2::new(w, canvas_h),
            console_size: Vec2::new(w, console_h),
        }
    }
}

#[must_use]
pub fn subtab_capsule_rects(header_size: Vec2) -> (Rect, Rect, Rect) {
    let capsule_w = 276.0;
    let capsule_x = (header_size.x - capsule_w - 14.0).max(760.0);
    let outer = Rect::new(capsule_x, 8.0, capsule_w, 28.0);
    let pitch_pill = Rect::new(capsule_x + 3.0, 11.0, 134.0, 22.0);
    let choir_pill = Rect::new(capsule_x + 139.0, 11.0, 134.0, 22.0);
    (outer, pitch_pill, choir_pill)
}

#[must_use]
pub fn hit_test_studio_header_tab(header_size: Vec2, pointer: Vec2) -> Option<VocalStudioSubTab> {
    let (_, pitch_pill, choir_pill) = subtab_capsule_rects(header_size);
    if rect_contains(pitch_pill, pointer.x, pointer.y) {
        return Some(VocalStudioSubTab::PitchBlobAndAlign);
    }
    if rect_contains(choir_pill, pointer.x, pointer.y) {
        return Some(VocalStudioSubTab::ChoirHarmonyStage);
    }
    None
}

fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}

fn build_studio_header_commands(
    state: &VocalPitchHarmonyStudioWorkspaceState,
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
        Rect::new(16.0, 10.0, 250.0, 24.0),
        COPY_STUDIO_TITLE_ZH,
        16.0,
        Draw2dColor::Token(Token::TEXT_PRIMARY),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(272.0, 14.0, 340.0, 18.0),
        COPY_STUDIO_SUBTITLE_ZH,
        12.0,
        Draw2dColor::Token(Token::TEXT_SECONDARY),
    ));

    let (capsule_outer, pitch_pill, choir_pill) = subtab_capsule_rects(header_size);
    let summary = match state.active_sub_tab {
        VocalStudioSubTab::PitchBlobAndAlign => {
            let enabled_voices = state
                .console_state
                .voices
                .iter()
                .filter(|v| v.enabled && !v.mute)
                .count();
            format!(
                "液滴 {} · 和声 {} 声部 · 修正 {}% · 图元 {}/{}",
                state.canvas_state.blobs.len(),
                enabled_voices,
                state.console_state.correction_strength_pct,
                total_primitives_hint,
                VOCAL_PITCH_HARMONY_STUDIO_TARGET_BUDGET,
            )
        }
        VocalStudioSubTab::ChoirHarmonyStage => {
            let active_choir = state.choir_mixer_state.active_voice_count();
            format!(
                "合唱 {} / 8 声部 · {} · 图元 {}/{}",
                active_choir,
                state.choir_mixer_state.studio.drive_mode.label_zh(),
                total_primitives_hint,
                VOCAL_PITCH_HARMONY_STUDIO_CHOIR_TARGET_BUDGET,
            )
        }
    };
    let summary_x = (capsule_outer.origin.x - 368.0).max(620.0);
    let summary_w = (capsule_outer.origin.x - summary_x - 12.0).max(160.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(summary_x, 14.0, summary_w, 18.0),
        summary,
        11.5,
        Draw2dColor::Token(Token::ACCENT),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: capsule_outer,
        radii: [14.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE_SUNKEN),
        stroke: Draw2dColor::Token(Token::CARD_BORDER),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for (tab, pill_rect) in [
        (VocalStudioSubTab::PitchBlobAndAlign, pitch_pill),
        (VocalStudioSubTab::ChoirHarmonyStage, choir_pill),
    ] {
        let is_active = state.active_sub_tab == tab;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: pill_rect,
            radii: [11.0; 4],
            fill: Draw2dColor::Token(if is_active {
                Token::SURFACE_RAISED
            } else {
                Token::SURFACE_SUNKEN
            }),
            stroke: Draw2dColor::Token(if is_active {
                Token::ACCENT
            } else {
                Token::SURFACE_SUNKEN
            }),
            stroke_width: if is_active { 1.5 } else { 0.0 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                pill_rect.origin.x + 12.0,
                pill_rect.origin.y + 4.0,
                pill_rect.size.x - 24.0,
                14.0,
            ),
            tab.label_zh(),
            11.0,
            Draw2dColor::Token(if is_active {
                Token::ACCENT
            } else {
                Token::TEXT_SECONDARY
            }),
        ));
    }

    cmds
}

fn empty_canvas_stats() -> VocalPitchBlobRenderStats {
    VocalPitchBlobRenderStats::default()
}

fn empty_console_stats() -> VocalHarmonyConsoleRenderStats {
    VocalHarmonyConsoleRenderStats {
        header_primitives: 0,
        macro_primitives: 0,
        mixer_primitives: 0,
        align_primitives: 0,
        total_primitives: 0,
    }
}

#[must_use]
pub fn measure_vocal_pitch_harmony_studio_render_stats(
    state: &VocalPitchHarmonyStudioWorkspaceState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> VocalPitchHarmonyStudioRenderStats {
    let layout = VocalPitchHarmonyStudioSplitLayout::compute(viewport_size);

    match state.active_sub_tab {
        VocalStudioSubTab::PitchBlobAndAlign => {
            let mut canvas_state = state.canvas_state.clone();
            canvas_state.theme_id = theme_id;
            let (_, canvas_stats) =
                render_vocal_pitch_blob_canvas_with_stats(&canvas_state, layout.canvas_size);

            let mut console_state = state.console_state.clone();
            console_state.theme_id = theme_id;
            let (_, console_stats) = render_vocal_harmony_console_with_stats(
                &console_state,
                layout.console_size.x,
                layout.console_size.y,
            );

            let body_prims = canvas_stats.total_primitives + console_stats.total_primitives;
            let header_cmds =
                build_studio_header_commands(state, layout.header_size, body_prims + 9);
            let header_primitives = header_cmds.len();
            let total_primitives = header_primitives + body_prims;

            debug_assert!(header_primitives <= VOCAL_PITCH_HARMONY_STUDIO_HEADER_BUDGET);
            debug_assert!(canvas_stats.total_primitives <= VOCAL_BLOB_CANVAS_MAX_PRIMITIVES);
            debug_assert!(console_stats.total_primitives <= VOCAL_CONSOLE_MAX_PRIMITIVES);
            debug_assert!(total_primitives <= VOCAL_PITCH_HARMONY_STUDIO_HARD_CEILING);

            VocalPitchHarmonyStudioRenderStats {
                active_sub_tab: VocalStudioSubTab::PitchBlobAndAlign,
                header_primitives,
                canvas_stats,
                console_stats,
                choir_stage_stats: None,
                choir_mixer_stats: None,
                total_primitives,
            }
        }
        VocalStudioSubTab::ChoirHarmonyStage => {
            let mut stage_state = state.choir_stage_state.clone();
            stage_state.theme_id = theme_id;
            let (_, stage_stats) = build_vocal_choir_stage_commands_with_stats(
                &stage_state,
                layout.canvas_size,
                theme_id,
            );

            let mut mixer_state = state.choir_mixer_state.clone();
            mixer_state.theme_id = theme_id;
            let (_, mixer_stats) = build_vocal_harmony_mixer_draw_commands(
                &mixer_state,
                layout.console_size.x + 20.0,
                layout.console_size.y + 86.0,
            );

            let body_prims = stage_stats.total_primitives + mixer_stats.total_primitives;
            let header_cmds =
                build_studio_header_commands(state, layout.header_size, body_prims + 9);
            let header_primitives = header_cmds.len();
            let total_primitives = header_primitives + body_prims;

            debug_assert!(header_primitives <= VOCAL_PITCH_HARMONY_STUDIO_HEADER_BUDGET);
            debug_assert!(stage_stats.total_primitives <= VOCAL_CHOIR_STAGE_MAX_PRIMITIVES);
            debug_assert!(mixer_stats.total_primitives <= VOCALHARM_MIXER_MAX_PRIMITIVES);
            debug_assert!(total_primitives <= VOCAL_PITCH_HARMONY_STUDIO_CHOIR_TARGET_BUDGET);
            debug_assert!(total_primitives <= VOCAL_PITCH_HARMONY_STUDIO_HARD_CEILING);

            VocalPitchHarmonyStudioRenderStats {
                active_sub_tab: VocalStudioSubTab::ChoirHarmonyStage,
                header_primitives,
                canvas_stats: empty_canvas_stats(),
                console_stats: empty_console_stats(),
                choir_stage_stats: Some(stage_stats),
                choir_mixer_stats: Some(mixer_stats),
                total_primitives,
            }
        }
    }
}

pub fn build_vocal_pitch_harmony_studio_view(
    state: &VocalPitchHarmonyStudioWorkspaceState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> VocalPitchHarmonyStudioRenderStats {
    let layout = VocalPitchHarmonyStudioSplitLayout::compute(viewport_size);
    let theme_id = state.theme_id;

    let (
        top_key,
        top_cmds,
        bottom_key,
        bottom_cmds,
        canvas_stats,
        console_stats,
        choir_stage_stats,
        choir_mixer_stats,
        body_primitives,
    ) = match state.active_sub_tab {
        VocalStudioSubTab::PitchBlobAndAlign => {
            let mut canvas_state = state.canvas_state.clone();
            canvas_state.theme_id = theme_id;
            let (canvas_cmds, canvas_stats) =
                render_vocal_pitch_blob_canvas_with_stats(&canvas_state, layout.canvas_size);

            let mut console_state = state.console_state.clone();
            console_state.theme_id = theme_id;
            let (console_cmds, console_stats) = render_vocal_harmony_console_with_stats(
                &console_state,
                layout.console_size.x,
                layout.console_size.y,
            );
            let body_prims = canvas_stats.total_primitives + console_stats.total_primitives;
            (
                KEY_VOCAL_BLOB_CANVAS,
                canvas_cmds,
                KEY_VOCAL_CONSOLE_CANVAS,
                console_cmds,
                canvas_stats,
                console_stats,
                None,
                None,
                body_prims,
            )
        }
        VocalStudioSubTab::ChoirHarmonyStage => {
            let mut stage_state = state.choir_stage_state.clone();
            stage_state.theme_id = theme_id;
            let (stage_cmds, stage_stats) = build_vocal_choir_stage_commands_with_stats(
                &stage_state,
                layout.canvas_size,
                theme_id,
            );

            let mut mixer_state = state.choir_mixer_state.clone();
            mixer_state.theme_id = theme_id;
            let (mixer_cmds, mixer_stats) = build_vocal_harmony_mixer_draw_commands(
                &mixer_state,
                layout.console_size.x + 20.0,
                layout.console_size.y + 86.0,
            );
            let body_prims = stage_stats.total_primitives + mixer_stats.total_primitives;
            (
                KEY_VOCAL_CHOIR_STAGE_CANVAS,
                stage_cmds,
                KEY_VOCAL_HARMONY_MIXER_CANVAS,
                mixer_cmds,
                empty_canvas_stats(),
                empty_console_stats(),
                Some(stage_stats),
                Some(mixer_stats),
                body_prims,
            )
        }
    };

    let header_cmds = build_studio_header_commands(state, layout.header_size, body_primitives + 9);
    let header_primitives = header_cmds.len();
    let total_primitives = header_primitives + body_primitives;

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_size.x))
        .height(Dim::px(layout.root_size.y))
        .gap(STUDIO_SPLIT_GAP_PX)
        .fill(Token::SURFACE_SUNKEN.raw());

    view.container(KEY_VOCAL_PITCH_HARMONY_STUDIO_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_VOCAL_PITCH_HARMONY_STUDIO_HEADER,
            Some(layout.header_size),
            header_cmds,
        );
        root.declare_semantic(
            KEY_VOCAL_PITCH_HARMONY_STUDIO_HEADER,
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

        root.container(KEY_VOCAL_PITCH_HARMONY_STUDIO_BODY, body_desc, |body| {
            body.canvas_draw_list(top_key, Some(layout.canvas_size), top_cmds);
            body.canvas_draw_list(bottom_key, Some(layout.console_size), bottom_cmds);
        });
    });

    view.declare_semantic(
        KEY_VOCAL_PITCH_HARMONY_STUDIO_ROOT,
        Role::Region,
        COPY_STUDIO_ACC_ROOT_ZH,
    );

    VocalPitchHarmonyStudioRenderStats {
        active_sub_tab: state.active_sub_tab,
        header_primitives,
        canvas_stats,
        console_stats,
        choir_stage_stats,
        choir_mixer_stats,
        total_primitives,
    }
}
