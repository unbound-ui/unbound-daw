use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_daw_core::session_launcher_model::{SessionMatrixModel, SlotPlaybackState};
use unbound_daw_core::session_studio_bridge::showcase_live_session_matrix_model;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::bridge::session_studio_bridge::sync_views_from_core_model;
use crate::views::session_clip_matrix_ui::{
    KEY_SESSION_CLIP_MATRIX_CANVAS, SESSION_CLIP_MATRIX_MAX_PRIMITIVES,
    SessionClipMatrixRenderStats, SessionClipMatrixState,
    build_session_clip_matrix_commands_with_stats,
};
use crate::views::session_launch_inspector_ui::{
    KEY_SESSION_LAUNCH_INSPECTOR_CANVAS, SESSION_LAUNCH_INSPECTOR_MAX_PRIMITIVES,
    SESSION_STUDIO_COMBINED_MAX_PRIMITIVES, SessionLaunchInspectorRenderStats,
    SessionLaunchInspectorState, SessionLaunchInspectorView,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub const SESSION_STUDIO_HARD_CEILING_PRIMITIVES: usize = 2400;
pub const STUDIO_HEADER_HEIGHT_PX: f32 = 44.0;
pub const STUDIO_SPLIT_GAP_PX: f32 = 8.0;

pub const COPY_STUDIO_TITLE_ZH: &str = "现场片段发射工作室";
pub const COPY_STUDIO_SUBTITLE_ZH: &str =
    "八轨八场景量化发射矩阵 · 后续动作概率引擎 · 连奏无缝切入 · 演出录制回写编排";
pub const COPY_STUDIO_ACC_ROOT_ZH: &str = "现场片段发射工作室复合工作区";
pub const COPY_STUDIO_ACC_HEADER_ZH: &str = "现场片段发射工作室顶部状态栏";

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

pub const KEY_SESSION_STUDIO_ROOT: u64 = studio_key("daw_session_studio_root");
pub const KEY_SESSION_STUDIO_HEADER: u64 = studio_key("daw_session_studio_header");
pub const KEY_SESSION_STUDIO_BODY: u64 = studio_key("daw_session_studio_body");

#[derive(Debug, Clone, PartialEq)]
pub struct SessionStudioWorkspaceState {
    pub theme_id: DawThemeId,
    pub core_model: SessionMatrixModel,
    pub matrix_state: SessionClipMatrixState,
    pub inspector_state: SessionLaunchInspectorState,
}

impl Default for SessionStudioWorkspaceState {
    fn default() -> Self {
        Self::showcase_for_theme(DawThemeId::Dark)
    }
}

impl SessionStudioWorkspaceState {
    #[must_use]
    pub fn showcase_for_theme(theme_id: DawThemeId) -> Self {
        let core_model = showcase_live_session_matrix_model();
        let mut matrix_state = SessionClipMatrixState::live_performance_showcase(theme_id);
        let mut inspector_state = SessionLaunchInspectorState::demo_full_load(theme_id);
        sync_views_from_core_model(&core_model, &mut matrix_state, &mut inspector_state);
        matrix_state.theme_id = theme_id;
        inspector_state.theme_id = theme_id;
        Self {
            theme_id,
            core_model,
            matrix_state,
            inspector_state,
        }
    }

    #[must_use]
    pub fn full_load_stress_for_theme(theme_id: DawThemeId) -> Self {
        let core_model = showcase_live_session_matrix_model();
        let mut matrix_state = SessionClipMatrixState::full_load_stress_showcase(theme_id);
        let mut inspector_state = SessionLaunchInspectorState::demo_full_load(theme_id);
        sync_views_from_core_model(&core_model, &mut matrix_state, &mut inspector_state);
        matrix_state.theme_id = theme_id;
        inspector_state.theme_id = theme_id;
        Self {
            theme_id,
            core_model,
            matrix_state,
            inspector_state,
        }
    }

    pub fn set_theme(&mut self, theme_id: DawThemeId) {
        self.theme_id = theme_id;
        self.matrix_state.theme_id = theme_id;
        self.inspector_state.theme_id = theme_id;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionStudioRenderStats {
    pub header_primitives: usize,
    pub matrix_stats: SessionClipMatrixRenderStats,
    pub inspector_stats: SessionLaunchInspectorRenderStats,
    pub total_primitives: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SessionStudioSplitLayout {
    pub root_size: Vec2,
    pub header_size: Vec2,
    pub matrix_size: Vec2,
    pub inspector_size: Vec2,
}

impl SessionStudioSplitLayout {
    #[must_use]
    pub fn compute(viewport_size: Vec2) -> Self {
        let w = if viewport_size.x.is_finite() {
            viewport_size.x.max(1280.0)
        } else {
            1280.0
        };
        let h = if viewport_size.y.is_finite() {
            viewport_size.y.max(1040.0)
        } else {
            1040.0
        };
        let body_h = (h - STUDIO_HEADER_HEIGHT_PX - STUDIO_SPLIT_GAP_PX).max(988.0);
        let matrix_h = ((body_h - STUDIO_SPLIT_GAP_PX) * 0.57).round().max(540.0);
        let inspector_h = (body_h - STUDIO_SPLIT_GAP_PX - matrix_h).max(420.0);
        let total_h = STUDIO_HEADER_HEIGHT_PX
            + STUDIO_SPLIT_GAP_PX
            + matrix_h
            + STUDIO_SPLIT_GAP_PX
            + inspector_h;
        Self {
            root_size: Vec2::new(w, total_h),
            header_size: Vec2::new(w, STUDIO_HEADER_HEIGHT_PX),
            matrix_size: Vec2::new(w, matrix_h),
            inspector_size: Vec2::new(w, inspector_h),
        }
    }
}

fn build_studio_header_commands(
    state: &SessionStudioWorkspaceState,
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
        Rect::new(16.0, 10.0, 210.0, 24.0),
        COPY_STUDIO_TITLE_ZH,
        16.0,
        Draw2dColor::Token(Token::TEXT_PRIMARY),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(230.0, 14.0, 580.0, 18.0),
        COPY_STUDIO_SUBTITLE_ZH,
        12.0,
        Draw2dColor::Token(Token::TEXT_SECONDARY),
    ));
    let mut playing_count = 0usize;
    for scene_map in state.core_model.slots.values() {
        for slot in scene_map.values() {
            if slot.playback_state == SlotPlaybackState::Playing {
                playing_count += 1;
            }
        }
    }
    let summary = format!(
        "在播片段 {playing_count} · 曲目 {} · 图元 {total_primitives_hint}/{SESSION_STUDIO_COMBINED_MAX_PRIMITIVES}",
        state.inspector_state.setlist.len()
    );
    cmds.push(Draw2dCommand::text(
        Rect::new((header_size.x - 420.0).max(820.0), 14.0, 404.0, 18.0),
        summary,
        12.0,
        Draw2dColor::Token(Token::ACCENT),
    ));
    cmds
}

fn build_inspector_commands_with_stats(
    state: &SessionLaunchInspectorState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> (Vec<Draw2dCommand>, SessionLaunchInspectorRenderStats) {
    let rect = Rect::new(
        0.0,
        0.0,
        viewport_size.x.max(640.0),
        viewport_size.y.max(420.0),
    );
    let theme = StudioThemeTokens::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(512);
    let stats = SessionLaunchInspectorView::render_with_stats(&mut cmds, rect, theme, state);
    (cmds, stats)
}

#[must_use]
pub fn measure_session_studio_render_stats(
    state: &SessionStudioWorkspaceState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> SessionStudioRenderStats {
    let layout = SessionStudioSplitLayout::compute(viewport_size);
    let (_, matrix_stats) = build_session_clip_matrix_commands_with_stats(
        &state.matrix_state,
        layout.matrix_size,
        theme_id,
    );
    let (_, inspector_stats) = build_inspector_commands_with_stats(
        &state.inspector_state,
        layout.inspector_size,
        theme_id,
    );
    let header_cmds = build_studio_header_commands(
        state,
        layout.header_size,
        matrix_stats.total_primitives + inspector_stats.total_primitives + 4,
    );
    let header_primitives = header_cmds.len();
    let total_primitives =
        header_primitives + matrix_stats.total_primitives + inspector_stats.total_primitives;

    debug_assert!(matrix_stats.total_primitives <= SESSION_CLIP_MATRIX_MAX_PRIMITIVES);
    debug_assert!(inspector_stats.total_primitives <= SESSION_LAUNCH_INSPECTOR_MAX_PRIMITIVES);
    debug_assert!(total_primitives <= SESSION_STUDIO_COMBINED_MAX_PRIMITIVES);
    debug_assert!(total_primitives <= SESSION_STUDIO_HARD_CEILING_PRIMITIVES);

    SessionStudioRenderStats {
        header_primitives,
        matrix_stats,
        inspector_stats,
        total_primitives,
    }
}

pub fn build_session_studio_view(
    state: &SessionStudioWorkspaceState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> SessionStudioRenderStats {
    let layout = SessionStudioSplitLayout::compute(viewport_size);
    let theme_id = state.theme_id;

    let (mut matrix_cmds, mut matrix_stats) = build_session_clip_matrix_commands_with_stats(
        &state.matrix_state,
        layout.matrix_size,
        theme_id,
    );
    let (mut inspector_cmds, mut inspector_stats) = build_inspector_commands_with_stats(
        &state.inspector_state,
        layout.inspector_size,
        theme_id,
    );

    let header_budget = 4usize;
    let max_body = SESSION_STUDIO_COMBINED_MAX_PRIMITIVES.saturating_sub(header_budget);
    if matrix_cmds.len() + inspector_cmds.len() > max_body {
        let inspector_cap = inspector_cmds
            .len()
            .min(SESSION_LAUNCH_INSPECTOR_MAX_PRIMITIVES);
        inspector_cmds.truncate(inspector_cap);
        let matrix_cap = max_body.saturating_sub(inspector_cmds.len());
        matrix_cmds.truncate(matrix_cap);
        matrix_stats.total_primitives = matrix_cmds.len();
        inspector_stats.total_primitives = inspector_cmds.len();
    }

    let total_est =
        header_budget + matrix_stats.total_primitives + inspector_stats.total_primitives;
    let header_cmds = build_studio_header_commands(state, layout.header_size, total_est);
    let header_primitives = header_cmds.len();
    let total_primitives =
        header_primitives + matrix_stats.total_primitives + inspector_stats.total_primitives;

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_size.x))
        .height(Dim::px(layout.root_size.y))
        .gap(STUDIO_SPLIT_GAP_PX)
        .fill(Token::SURFACE_SUNKEN.raw());

    view.container(KEY_SESSION_STUDIO_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_SESSION_STUDIO_HEADER,
            Some(layout.header_size),
            header_cmds,
        );
        root.declare_semantic(
            KEY_SESSION_STUDIO_HEADER,
            Role::Region,
            COPY_STUDIO_ACC_HEADER_ZH,
        );

        let body_desc = RawNodeDesc::container()
            .column()
            .width(Dim::px(layout.root_size.x))
            .height(Dim::px(
                layout.matrix_size.y + STUDIO_SPLIT_GAP_PX + layout.inspector_size.y,
            ))
            .gap(STUDIO_SPLIT_GAP_PX);

        root.container(KEY_SESSION_STUDIO_BODY, body_desc, |body| {
            body.canvas_draw_list(
                KEY_SESSION_CLIP_MATRIX_CANVAS,
                Some(layout.matrix_size),
                matrix_cmds,
            );
            body.canvas_draw_list(
                KEY_SESSION_LAUNCH_INSPECTOR_CANVAS,
                Some(layout.inspector_size),
                inspector_cmds,
            );
        });
    });

    view.declare_semantic(
        KEY_SESSION_STUDIO_ROOT,
        Role::Region,
        COPY_STUDIO_ACC_ROOT_ZH,
    );

    SessionStudioRenderStats {
        header_primitives,
        matrix_stats,
        inspector_stats,
        total_primitives,
    }
}
