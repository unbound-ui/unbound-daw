use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_daw_core::film_scoring_studio_bridge::{
    FilmScoringStudioState, showcase_film_scoring_studio_state,
};
use unbound_daw_core::film_timecode::FilmFrameRate;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::bridge::film_scoring_bridge::sync_film_views_from_studio_state;
use crate::views::film_conformer_cuesheet_ui::{
    FILM_CONFORMER_CUESHEET_MAX_PRIMITIVES, FILM_STUDIO_COMBINED_MAX_PRIMITIVES,
    FilmConformerCuesheetState, FilmConformerRenderStats, build_film_conformer_cuesheet_view,
    count_film_conformer_cuesheet_primitives,
};
use crate::views::film_timeline_ruler_ui::{
    FILM_TIMELINE_RULER_MAX_PRIMITIVES, FilmTimelineRenderStats, FilmTimelineRulerState,
    build_film_timeline_ruler_draw_commands, build_film_timeline_ruler_view,
};
use crate::views::studio_theme::DawThemeId;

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

pub const KEY_FILM_SCORING_STUDIO_ROOT: u64 = studio_key("daw_film_scoring_studio_root");
pub const KEY_FILM_SCORING_STUDIO_HEADER: u64 = studio_key("daw_film_scoring_studio_header");
pub const KEY_FILM_SCORING_STUDIO_BODY: u64 = studio_key("daw_film_scoring_studio_body");

pub const FILM_SCORING_STUDIO_TARGET_BUDGET: usize =
    FILM_TIMELINE_RULER_MAX_PRIMITIVES + FILM_CONFORMER_CUESHEET_MAX_PRIMITIVES;
pub const FILM_SCORING_STUDIO_HARD_CEILING: usize = FILM_STUDIO_COMBINED_MAX_PRIMITIVES;

pub const COPY_STUDIO_TITLE_ZH: &str = "影视配乐与时间码工作室";
pub const COPY_STUDIO_SUBTITLE_ZH: &str =
    "多帧率时间码标尺 · 切点自动配速 · 流光打点提示与场记配乐单";
pub const COPY_STUDIO_ACC_ROOT_ZH: &str = "影视配乐与时间码工作室主工作区";
pub const COPY_STUDIO_ACC_HEADER_ZH: &str = "影视配乐状态与同步顶栏";
pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_STUDIO_TITLE_ZH,
    COPY_STUDIO_SUBTITLE_ZH,
    COPY_STUDIO_ACC_ROOT_ZH,
    COPY_STUDIO_ACC_HEADER_ZH,
];

const STUDIO_HEADER_HEIGHT_PX: f32 = 44.0;
const STUDIO_SPLIT_GAP_PX: f32 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FilmScoringStudioSplitLayout {
    pub root_size: Vec2,
    pub header_size: Vec2,
    pub timeline_size: Vec2,
    pub conformer_size: Vec2,
}

impl FilmScoringStudioSplitLayout {
    #[must_use]
    pub fn compute(viewport_size: Vec2) -> Self {
        let width = if viewport_size.x.is_finite() {
            viewport_size.x.max(1280.0)
        } else {
            1600.0
        };
        let height = if viewport_size.y.is_finite() {
            viewport_size.y.max(960.0)
        } else {
            1040.0
        };
        let body_h = (height - STUDIO_HEADER_HEIGHT_PX - STUDIO_SPLIT_GAP_PX * 2.0).max(880.0);
        let conformer_h = (body_h * 0.62).round().max(600.0);
        let timeline_h = (body_h - conformer_h).max(280.0);
        Self {
            root_size: Vec2::new(width, height),
            header_size: Vec2::new(width, STUDIO_HEADER_HEIGHT_PX),
            timeline_size: Vec2::new(width, timeline_h),
            conformer_size: Vec2::new(width, conformer_h),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FilmScoringStudioRenderStats {
    pub header_primitives: usize,
    pub timeline_stats: FilmTimelineRenderStats,
    pub conformer_stats: FilmConformerRenderStats,
    pub total_primitives: usize,
}

#[derive(Debug, Clone)]
pub struct FilmScoringStudioWorkspaceState {
    pub theme_id: DawThemeId,
    pub studio_state: FilmScoringStudioState,
    pub timeline_state: FilmTimelineRulerState,
    pub conformer_state: FilmConformerCuesheetState,
}

impl Default for FilmScoringStudioWorkspaceState {
    fn default() -> Self {
        Self::showcase_for_theme(DawThemeId::Dark)
    }
}

impl FilmScoringStudioWorkspaceState {
    #[must_use]
    pub fn showcase_for_theme(theme_id: DawThemeId) -> Self {
        let studio_state = showcase_film_scoring_studio_state();
        let mut timeline_state =
            FilmTimelineRulerState::full_load_demo(theme_id, FilmFrameRate::Fps24);
        let mut conformer_state = FilmConformerCuesheetState::default_demo(theme_id);
        sync_film_views_from_studio_state(&studio_state, &mut timeline_state, &mut conformer_state);
        timeline_state.theme_id = theme_id;
        conformer_state.theme_id = theme_id;
        Self {
            theme_id,
            studio_state,
            timeline_state,
            conformer_state,
        }
    }

    pub fn set_theme(&mut self, theme_id: DawThemeId) {
        self.theme_id = theme_id;
        self.timeline_state.theme_id = theme_id;
        self.conformer_state.theme_id = theme_id;
    }
}

fn build_studio_header_commands(
    state: &FilmScoringStudioWorkspaceState,
    size: Vec2,
) -> Vec<Draw2dCommand> {
    let mut cmds = Vec::with_capacity(5);
    let bg = Rect::new(0.0, 0.0, size.x, size.y);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: bg,
        radii: [6.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE_RAISED),
        stroke: Draw2dColor::Token(Token::CARD_BORDER),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(16.0, 10.0, 220.0, 22.0),
        COPY_STUDIO_TITLE_ZH,
        15.0,
        Draw2dColor::Token(Token::TEXT_PRIMARY),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(236.0, 12.0, 520.0, 18.0),
        COPY_STUDIO_SUBTITLE_ZH,
        11.5,
        Draw2dColor::Token(Token::TEXT_SECONDARY),
    ));

    let status_text = format!(
        "帧率 {}  |  速度 {:.1} 拍/分  |  切点 {} 处  |  配乐段 {} 条",
        state.studio_state.settings.frame_rate.label(),
        state.studio_state.active_bpm,
        state.studio_state.hitpoints.len(),
        state.studio_state.cue_sheet.entries.len()
    );
    let pill_w = 430.0_f32.min((size.x * 0.34).max(260.0));
    let pill_x = (size.x - pill_w - 14.0).max(16.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(pill_x, 7.0, pill_w, 30.0),
        radii: [6.0; 4],
        fill: Draw2dColor::Token(Token::SURFACE_RAISED),
        stroke: Draw2dColor::Token(Token::CARD_BORDER),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(pill_x + 12.0, 13.0, (pill_w - 24.0).max(120.0), 18.0),
        status_text,
        11.5,
        Draw2dColor::Token(Token::TEXT_PRIMARY),
    ));
    cmds
}

#[must_use]
pub fn measure_film_scoring_studio_render_stats(
    state: &FilmScoringStudioWorkspaceState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> FilmScoringStudioRenderStats {
    let layout = FilmScoringStudioSplitLayout::compute(viewport_size);
    let mut themed = state.clone();
    themed.set_theme(theme_id);
    let header_primitives = build_studio_header_commands(&themed, layout.header_size).len();
    let (_, timeline_stats) = build_film_timeline_ruler_draw_commands(
        &themed.timeline_state,
        layout.timeline_size.x,
        layout.timeline_size.y,
    );
    let conformer_stats = count_film_conformer_cuesheet_primitives(
        &themed.conformer_state,
        layout.conformer_size.x,
        layout.conformer_size.y,
    );
    FilmScoringStudioRenderStats {
        header_primitives,
        timeline_stats,
        conformer_stats,
        total_primitives: header_primitives
            + timeline_stats.total_primitives
            + conformer_stats.total_primitives,
    }
}

pub fn build_film_scoring_studio_view(
    state: &FilmScoringStudioWorkspaceState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> FilmScoringStudioRenderStats {
    let layout = FilmScoringStudioSplitLayout::compute(viewport_size);
    let header_cmds = build_studio_header_commands(state, layout.header_size);
    let header_primitives = header_cmds.len();

    let mut timeline_stats = FilmTimelineRenderStats::default();
    let mut conformer_stats = FilmConformerRenderStats {
        total_primitives: 0,
        conformer_table_primitives: 0,
        cuesheet_panel_primitives: 0,
    };

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_size.x))
        .height(Dim::px(layout.root_size.y))
        .gap(STUDIO_SPLIT_GAP_PX);

    view.container(KEY_FILM_SCORING_STUDIO_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_FILM_SCORING_STUDIO_HEADER,
            Some(layout.header_size),
            header_cmds,
        );
        root.declare_semantic(
            KEY_FILM_SCORING_STUDIO_HEADER,
            Role::Group,
            COPY_STUDIO_ACC_HEADER_ZH,
        );

        let body_desc = RawNodeDesc::container()
            .column()
            .width(Dim::px(layout.root_size.x))
            .height(Dim::px(
                layout.timeline_size.y + layout.conformer_size.y + STUDIO_SPLIT_GAP_PX,
            ))
            .gap(STUDIO_SPLIT_GAP_PX);

        root.container(KEY_FILM_SCORING_STUDIO_BODY, body_desc, |body| {
            timeline_stats = build_film_timeline_ruler_view(
                &state.timeline_state,
                layout.timeline_size.x,
                layout.timeline_size.y,
                body,
            );
            conformer_stats = build_film_conformer_cuesheet_view(
                &state.conformer_state,
                layout.conformer_size.x,
                layout.conformer_size.y,
                body,
            );
        });

        root.declare_semantic(
            KEY_FILM_SCORING_STUDIO_ROOT,
            Role::Group,
            COPY_STUDIO_ACC_ROOT_ZH,
        );
    });

    FilmScoringStudioRenderStats {
        header_primitives,
        timeline_stats,
        conformer_stats,
        total_primitives: header_primitives
            + timeline_stats.total_primitives
            + conformer_stats.total_primitives,
    }
}
