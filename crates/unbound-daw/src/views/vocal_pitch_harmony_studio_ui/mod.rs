use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_daw_core::vocal_pitch_blob_model::VocalPitchHarmonyDocument;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_theme::ssot::DawThemeId;
use crate::views::vocal_harmony_console_ui::{
    KEY_VOCAL_CONSOLE_CANVAS, VOCAL_CONSOLE_MAX_PRIMITIVES, VocalHarmonyConsoleRenderStats,
    VocalHarmonyConsoleState, render_vocal_harmony_console_with_stats,
};
use crate::views::vocal_pitch_blob_canvas_ui::{
    KEY_VOCAL_BLOB_CANVAS, VOCAL_BLOB_CANVAS_MAX_PRIMITIVES, VocalPitchBlobCanvasState,
    VocalPitchBlobRenderStats, render_vocal_pitch_blob_canvas_with_stats,
};

pub const VOCAL_PITCH_HARMONY_STUDIO_TARGET_BUDGET: usize = 2350;
pub const VOCAL_PITCH_HARMONY_STUDIO_HARD_CEILING: usize = 2400;
pub const STUDIO_HEADER_HEIGHT_PX: f32 = 44.0;
pub const STUDIO_SPLIT_GAP_PX: f32 = 10.0;

pub const COPY_STUDIO_TITLE_ZH: &str = "多轨人声修音与四声部和声工作室";
pub const COPY_STUDIO_SUBTITLE_ZH: &str = "液滴音高编辑 · 倒谱共振峰保持 · 四声部和声与多轨对齐";
pub const COPY_STUDIO_ACC_ROOT_ZH: &str = "多轨人声修音与四声部和声工作室复合工作区";
pub const COPY_STUDIO_ACC_HEADER_ZH: &str = "多轨人声修音与四声部和声工作室状态栏";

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

#[derive(Debug, Clone, PartialEq)]
pub struct VocalPitchHarmonyStudioWorkspaceState {
    pub theme_id: DawThemeId,
    pub document: VocalPitchHarmonyDocument,
    pub canvas_state: VocalPitchBlobCanvasState,
    pub console_state: VocalHarmonyConsoleState,
}

impl Default for VocalPitchHarmonyStudioWorkspaceState {
    fn default() -> Self {
        Self::showcase_for_theme(DawThemeId::Dark)
    }
}

impl VocalPitchHarmonyStudioWorkspaceState {
    #[must_use]
    pub fn showcase_for_theme(theme_id: DawThemeId) -> Self {
        let canvas_state = VocalPitchBlobCanvasState::full_load_showcase(theme_id);
        let console_state = VocalHarmonyConsoleState::full_load_showcase(theme_id);
        Self {
            theme_id,
            document: VocalPitchHarmonyDocument::default(),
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
pub struct VocalPitchHarmonyStudioRenderStats {
    pub header_primitives: usize,
    pub canvas_stats: VocalPitchBlobRenderStats,
    pub console_stats: VocalHarmonyConsoleRenderStats,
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

fn build_studio_header_commands(
    state: &VocalPitchHarmonyStudioWorkspaceState,
    header_size: Vec2,
    total_primitives_hint: usize,
) -> Vec<Draw2dCommand> {
    let mut cmds = Vec::with_capacity(8);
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
        16.0,
        Draw2dColor::Token(Token::TEXT_PRIMARY),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(314.0, 14.0, 440.0, 18.0),
        COPY_STUDIO_SUBTITLE_ZH,
        12.0,
        Draw2dColor::Token(Token::TEXT_SECONDARY),
    ));
    let enabled_voices = state
        .console_state
        .voices
        .iter()
        .filter(|v| v.enabled && !v.mute)
        .count();
    let summary = format!(
        "液滴 {} · 活跃和声 {} 声部 · 修正 {}% · 图元 {}/{}",
        state.canvas_state.blobs.len(),
        enabled_voices,
        state.console_state.correction_strength_pct,
        total_primitives_hint,
        VOCAL_PITCH_HARMONY_STUDIO_TARGET_BUDGET,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new((header_size.x - 430.0).max(780.0), 14.0, 414.0, 18.0),
        summary,
        12.0,
        Draw2dColor::Token(Token::ACCENT),
    ));
    cmds
}

#[must_use]
pub fn measure_vocal_pitch_harmony_studio_render_stats(
    state: &VocalPitchHarmonyStudioWorkspaceState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> VocalPitchHarmonyStudioRenderStats {
    let layout = VocalPitchHarmonyStudioSplitLayout::compute(viewport_size);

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

    let header_cmds = build_studio_header_commands(
        state,
        layout.header_size,
        canvas_stats.total_primitives + console_stats.total_primitives + 4,
    );
    let header_primitives = header_cmds.len();
    let total_primitives =
        header_primitives + canvas_stats.total_primitives + console_stats.total_primitives;

    debug_assert!(canvas_stats.total_primitives <= VOCAL_BLOB_CANVAS_MAX_PRIMITIVES);
    debug_assert!(console_stats.total_primitives <= VOCAL_CONSOLE_MAX_PRIMITIVES);
    debug_assert!(total_primitives <= VOCAL_PITCH_HARMONY_STUDIO_HARD_CEILING);

    VocalPitchHarmonyStudioRenderStats {
        header_primitives,
        canvas_stats,
        console_stats,
        total_primitives,
    }
}

pub fn build_vocal_pitch_harmony_studio_view(
    state: &VocalPitchHarmonyStudioWorkspaceState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> VocalPitchHarmonyStudioRenderStats {
    let layout = VocalPitchHarmonyStudioSplitLayout::compute(viewport_size);
    let theme_id = state.theme_id;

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

    let total_est = 4 + canvas_stats.total_primitives + console_stats.total_primitives;
    let header_cmds = build_studio_header_commands(state, layout.header_size, total_est);
    let header_primitives = header_cmds.len();
    let total_primitives =
        header_primitives + canvas_stats.total_primitives + console_stats.total_primitives;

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
            body.canvas_draw_list(KEY_VOCAL_BLOB_CANVAS, Some(layout.canvas_size), canvas_cmds);
            body.canvas_draw_list(
                KEY_VOCAL_CONSOLE_CANVAS,
                Some(layout.console_size),
                console_cmds,
            );
        });
    });

    view.declare_semantic(
        KEY_VOCAL_PITCH_HARMONY_STUDIO_ROOT,
        Role::Region,
        COPY_STUDIO_ACC_ROOT_ZH,
    );

    VocalPitchHarmonyStudioRenderStats {
        header_primitives,
        canvas_stats,
        console_stats,
        total_primitives,
    }
}
