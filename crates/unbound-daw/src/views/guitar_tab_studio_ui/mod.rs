use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    AppContext, AppEvent, Application, Dim, DirtyFlags, EventOutcome, RawNodeDesc, Role,
};
use unbound_daw_core::guitar_fretboard_model::{
    GuitarTabStudioProjectState, GuitarTuningPreset, StringTuningProfile,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::bridge::guitar_tab_studio_bridge::sync_views_from_guitar_project_state;
use crate::views::guitar_fretboard_canvas_ui::{
    GuitarFretboardCanvasState, GuitarFretboardRenderStats, KEY_GUITAR_FRETBOARD_CANVAS,
    MAX_GUITAR_FRETBOARD_PRIMITIVES, build_guitar_fretboard_canvas_commands_with_stats,
};
use crate::views::guitar_tablature_editor_ui::{
    GuitarTablatureEditorState, GuitarTablatureRenderStats, KEY_GUITAR_TAB_CANVAS,
    MAX_COMBINED_GUITAR_STUDIO_PRIMITIVES, MAX_GUITAR_TABLATURE_PRIMITIVES,
    build_guitar_tablature_editor_commands_with_stats,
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

pub const KEY_GUITAR_TAB_STUDIO_ROOT: u64 = studio_key("daw_guitar_tab_studio_root");
pub const KEY_GUITAR_TAB_STUDIO_HEADER: u64 = studio_key("daw_guitar_tab_studio_header");
pub const KEY_GUITAR_TAB_STUDIO_BODY: u64 = studio_key("daw_guitar_tab_studio_body");

pub const GUITAR_TAB_STUDIO_TARGET_BUDGET: usize = MAX_COMBINED_GUITAR_STUDIO_PRIMITIVES;
pub const GUITAR_TAB_STUDIO_HARD_CEILING: usize = 2400;

pub const COPY_STUDIO_TITLE_ZH: &str = "吉他指板与六线谱工作台";
pub const COPY_STUDIO_SUBTITLE_ZH: &str =
    "交互式二十四品指板 · 自动指法优化 · 滚动六线谱与扫弦技法";
pub const COPY_STUDIO_ACC_ROOT_ZH: &str = "吉他指板与六线谱工作台主工作区";
pub const COPY_STUDIO_ACC_HEADER_ZH: &str = "吉他谱棚状态与图元预算顶栏";

const STUDIO_HEADER_HEIGHT_PX: f32 = 44.0;
const STUDIO_SPLIT_GAP_PX: f32 = 8.0;
const DEFAULT_TRACK_KEY: &str = "track_guitar_main";

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GuitarTabStudioSplitLayout {
    pub root_size: Vec2,
    pub header_size: Vec2,
    pub fretboard_size: Vec2,
    pub tablature_size: Vec2,
}

impl GuitarTabStudioSplitLayout {
    #[must_use]
    pub fn compute(viewport_size: Vec2) -> Self {
        let width = if viewport_size.x.is_finite() {
            viewport_size.x.max(1024.0)
        } else {
            1600.0
        };
        let height = if viewport_size.y.is_finite() {
            viewport_size.y.max(720.0)
        } else {
            960.0
        };
        let body_h = (height - STUDIO_HEADER_HEIGHT_PX - STUDIO_SPLIT_GAP_PX * 2.0).max(580.0);
        let fretboard_h = (body_h * 0.44).round().max(260.0);
        let tablature_h = (body_h - fretboard_h).max(320.0);
        Self {
            root_size: Vec2::new(width, height),
            header_size: Vec2::new(width, STUDIO_HEADER_HEIGHT_PX),
            fretboard_size: Vec2::new(width, fretboard_h),
            tablature_size: Vec2::new(width, tablature_h),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GuitarTabStudioRenderStats {
    pub header_primitives: usize,
    pub fretboard_stats: GuitarFretboardRenderStats,
    pub tablature_stats: GuitarTablatureRenderStats,
    pub total_primitives: usize,
}

#[derive(Debug, Clone)]
pub struct GuitarTabStudioWorkspaceState {
    pub theme_id: DawThemeId,
    pub active_track_key: String,
    pub project_state: GuitarTabStudioProjectState,
    pub fretboard_state: GuitarFretboardCanvasState,
    pub tablature_state: GuitarTablatureEditorState,
}

impl Default for GuitarTabStudioWorkspaceState {
    fn default() -> Self {
        Self::showcase_for_theme(DawThemeId::Dark)
    }
}

impl GuitarTabStudioWorkspaceState {
    #[must_use]
    pub fn showcase_for_theme(theme_id: DawThemeId) -> Self {
        let mut project_state = GuitarTabStudioProjectState::default();
        let profile = StringTuningProfile::from_preset(GuitarTuningPreset::StandardSix);
        project_state
            .track_configs
            .insert(DEFAULT_TRACK_KEY.to_string(), profile);

        let mut fretboard_state = GuitarFretboardCanvasState::demo_c_major_six_string(theme_id);
        let mut tablature_state = GuitarTablatureEditorState::studio_demo(theme_id);
        sync_views_from_guitar_project_state(
            &project_state,
            DEFAULT_TRACK_KEY,
            &mut fretboard_state,
            &mut tablature_state,
        );

        Self {
            theme_id,
            active_track_key: DEFAULT_TRACK_KEY.to_string(),
            project_state,
            fretboard_state,
            tablature_state,
        }
    }

    pub fn set_theme(&mut self, theme_id: DawThemeId) {
        self.theme_id = theme_id;
        self.fretboard_state.theme = theme_id;
        self.tablature_state.theme = theme_id;
    }
}

fn build_studio_header_commands(
    state: &GuitarTabStudioWorkspaceState,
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
        Rect::new(16.0, 10.0, 260.0, 24.0),
        COPY_STUDIO_TITLE_ZH,
        16.0,
        Draw2dColor::Token(Token::TEXT_PRIMARY),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(284.0, 14.0, 440.0, 18.0),
        COPY_STUDIO_SUBTITLE_ZH,
        12.0,
        Draw2dColor::Token(Token::TEXT_SECONDARY),
    ));
    let capo_label = if state.fretboard_state.tuning.capo_fret == 0 {
        "无变调夹".to_string()
    } else {
        format!("变调夹第{}品", state.fretboard_state.tuning.capo_fret)
    };
    let summary = format!(
        "{} · {} · 图元 {}/{}",
        state.fretboard_state.tuning.name_zh,
        capo_label,
        total_primitives_hint,
        GUITAR_TAB_STUDIO_TARGET_BUDGET,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new((header_size.x - 420.0).max(740.0), 14.0, 404.0, 18.0),
        summary,
        12.0,
        Draw2dColor::Token(Token::ACCENT),
    ));
    cmds
}

fn clamp_combined_commands(
    header_len: usize,
    fretboard_cmds: &mut Vec<Draw2dCommand>,
    tablature_cmds: &mut Vec<Draw2dCommand>,
) {
    if fretboard_cmds.len() > MAX_GUITAR_FRETBOARD_PRIMITIVES {
        fretboard_cmds.truncate(MAX_GUITAR_FRETBOARD_PRIMITIVES);
    }
    if tablature_cmds.len() > MAX_GUITAR_TABLATURE_PRIMITIVES {
        tablature_cmds.truncate(MAX_GUITAR_TABLATURE_PRIMITIVES);
    }
    let total = header_len + fretboard_cmds.len() + tablature_cmds.len();
    if total > GUITAR_TAB_STUDIO_TARGET_BUDGET {
        let excess = total - GUITAR_TAB_STUDIO_TARGET_BUDGET;
        let trim_tab = excess.min(tablature_cmds.len());
        tablature_cmds.truncate(tablature_cmds.len().saturating_sub(trim_tab));
        let remaining = excess.saturating_sub(trim_tab);
        if remaining > 0 {
            fretboard_cmds.truncate(fretboard_cmds.len().saturating_sub(remaining));
        }
    }
}

#[must_use]
pub fn measure_guitar_tab_studio_render_stats(
    state: &GuitarTabStudioWorkspaceState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> GuitarTabStudioRenderStats {
    let layout = GuitarTabStudioSplitLayout::compute(viewport_size);
    let (mut fretboard_cmds, mut fretboard_stats) =
        build_guitar_fretboard_canvas_commands_with_stats(
            &state.fretboard_state,
            layout.fretboard_size,
            theme_id,
        );
    let (mut tablature_cmds, mut tablature_stats) =
        build_guitar_tablature_editor_commands_with_stats(
            &state.tablature_state,
            layout.tablature_size,
            theme_id,
        );
    clamp_combined_commands(4, &mut fretboard_cmds, &mut tablature_cmds);
    fretboard_stats.total_primitives = fretboard_cmds.len();
    tablature_stats.total_primitives = tablature_cmds.len();

    let total_est = 4 + fretboard_cmds.len() + tablature_cmds.len();
    let header_cmds = build_studio_header_commands(state, layout.header_size, total_est);
    let header_primitives = header_cmds.len();
    let total_primitives = header_primitives + fretboard_cmds.len() + tablature_cmds.len();

    debug_assert!(fretboard_stats.total_primitives <= MAX_GUITAR_FRETBOARD_PRIMITIVES);
    debug_assert!(tablature_stats.total_primitives <= MAX_GUITAR_TABLATURE_PRIMITIVES);
    debug_assert!(total_primitives <= GUITAR_TAB_STUDIO_TARGET_BUDGET);
    debug_assert!(total_primitives <= GUITAR_TAB_STUDIO_HARD_CEILING);

    GuitarTabStudioRenderStats {
        header_primitives,
        fretboard_stats,
        tablature_stats,
        total_primitives,
    }
}

pub fn build_guitar_tab_studio_view(
    state: &GuitarTabStudioWorkspaceState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> GuitarTabStudioRenderStats {
    let layout = GuitarTabStudioSplitLayout::compute(viewport_size);
    let theme_id = state.theme_id;

    let (mut fretboard_cmds, mut fretboard_stats) =
        build_guitar_fretboard_canvas_commands_with_stats(
            &state.fretboard_state,
            layout.fretboard_size,
            theme_id,
        );
    let (mut tablature_cmds, mut tablature_stats) =
        build_guitar_tablature_editor_commands_with_stats(
            &state.tablature_state,
            layout.tablature_size,
            theme_id,
        );
    clamp_combined_commands(4, &mut fretboard_cmds, &mut tablature_cmds);
    fretboard_stats.total_primitives = fretboard_cmds.len();
    tablature_stats.total_primitives = tablature_cmds.len();

    let total_est = 4 + fretboard_cmds.len() + tablature_cmds.len();
    let header_cmds = build_studio_header_commands(state, layout.header_size, total_est);
    let header_primitives = header_cmds.len();
    let total_primitives = header_primitives + fretboard_cmds.len() + tablature_cmds.len();

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_size.x))
        .height(Dim::px(layout.root_size.y))
        .gap(STUDIO_SPLIT_GAP_PX)
        .fill(Token::SURFACE_SUNKEN.raw());

    view.container(KEY_GUITAR_TAB_STUDIO_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_GUITAR_TAB_STUDIO_HEADER,
            Some(layout.header_size),
            header_cmds,
        );
        root.declare_semantic(
            KEY_GUITAR_TAB_STUDIO_HEADER,
            Role::Region,
            COPY_STUDIO_ACC_HEADER_ZH,
        );

        let body_desc = RawNodeDesc::container()
            .column()
            .width(Dim::px(layout.root_size.x))
            .height(Dim::px(
                layout.fretboard_size.y + STUDIO_SPLIT_GAP_PX + layout.tablature_size.y,
            ))
            .gap(STUDIO_SPLIT_GAP_PX);

        root.container(KEY_GUITAR_TAB_STUDIO_BODY, body_desc, |body| {
            body.canvas_draw_list(
                KEY_GUITAR_FRETBOARD_CANVAS,
                Some(layout.fretboard_size),
                fretboard_cmds,
            );
            body.canvas_draw_list(
                KEY_GUITAR_TAB_CANVAS,
                Some(layout.tablature_size),
                tablature_cmds,
            );
        });
    });

    view.declare_semantic(
        KEY_GUITAR_TAB_STUDIO_ROOT,
        Role::Region,
        COPY_STUDIO_ACC_ROOT_ZH,
    );

    GuitarTabStudioRenderStats {
        header_primitives,
        fretboard_stats,
        tablature_stats,
        total_primitives,
    }
}

pub struct GuitarTabStudioHarnessApp {
    initial_state: GuitarTabStudioWorkspaceState,
    viewport_size: Vec2,
}

impl GuitarTabStudioHarnessApp {
    #[must_use]
    pub fn new(initial_state: GuitarTabStudioWorkspaceState, width: f32, height: f32) -> Self {
        Self {
            initial_state,
            viewport_size: Vec2::new(width, height),
        }
    }
}

impl Application for GuitarTabStudioHarnessApp {
    type State = GuitarTabStudioWorkspaceState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.initial_state.clone()
    }

    fn reduce(
        &mut self,
        _state: &mut Self::State,
        _event: AppEvent,
        _ctx: &mut AppContext,
    ) -> EventOutcome {
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        let _ = build_guitar_tab_studio_view(state, self.viewport_size, builder);
    }
}
