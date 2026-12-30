use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    AppContext, AppEvent, Application, Dim, DirtyFlags, EventOutcome, RawNodeDesc, Role,
};
use unbound_daw_core::acoustic_drum_model::{AcousticDrumStudioState, RoomProfileKind};
use unbound_daw_core::acoustic_drum_studio_bridge::showcase_acoustic_drum_studio_state;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::bridge::acoustic_drum_studio_bridge::{
    active_preset_display_name_zh, sync_views_from_core_state,
};
use crate::views::acoustic_drum_bleed_console_ui::{
    ACDRUM_W4_W5_COMBINED_BUDGET, ACDRUM_W5_MAX_PRIMITIVES, AcousticDrumConsoleRenderReport,
    AcousticDrumConsoleViewState, KEY_ACDRUM_CONSOLE_CANVAS,
    build_acoustic_drum_console_commands_with_report,
};
use crate::views::acoustic_drum_kit_stage_ui::state::{
    ACDRUM_STAGE_TOTAL_BUDGET, AcousticDrumStageViewState, KEY_ACDRUM_STAGE_CANVAS,
};
use crate::views::acoustic_drum_kit_stage_ui::{
    AcousticDrumStageRenderReport, render_acoustic_drum_stage,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const ACDRUM_STUDIO_COMBINED_MAX_PRIMITIVES: usize = ACDRUM_W4_W5_COMBINED_BUDGET;
pub const ACDRUM_STUDIO_HARD_CEILING_PRIMITIVES: usize = 2400;
pub const STUDIO_HEADER_HEIGHT_PX: f32 = 44.0;
pub const STUDIO_SPLIT_GAP_PX: f32 = 8.0;

pub const COPY_STUDIO_TITLE_ZH: &str = "原声鼓腔与串音工作室";
pub const COPY_STUDIO_SUBTITLE_ZH: &str =
    "八件套鼓腔物理建模 · 军鼓响弦交感耦合 · 十通道立体声话筒与房间串音混音";
pub const COPY_STUDIO_ACC_ROOT_ZH: &str = "原声鼓腔与串音工作室复合工作区";
pub const COPY_STUDIO_ACC_HEADER_ZH: &str = "原声鼓腔与串音工作室顶部状态栏";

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

pub const KEY_ACOUSTIC_DRUM_STUDIO_ROOT: u64 = studio_key("daw_acoustic_drum_studio_root");
pub const KEY_ACOUSTIC_DRUM_STUDIO_HEADER: u64 = studio_key("daw_acoustic_drum_studio_header");
pub const KEY_ACOUSTIC_DRUM_STUDIO_BODY: u64 = studio_key("daw_acoustic_drum_studio_body");

#[derive(Debug, Clone, PartialEq)]
pub struct AcousticDrumStudioWorkspaceState {
    pub theme_id: DawThemeId,
    pub core_state: AcousticDrumStudioState,
    pub stage_state: AcousticDrumStageViewState,
    pub console_state: AcousticDrumConsoleViewState,
}

impl Default for AcousticDrumStudioWorkspaceState {
    fn default() -> Self {
        Self::showcase_for_theme(DawThemeId::Dark)
    }
}

impl AcousticDrumStudioWorkspaceState {
    #[must_use]
    pub fn showcase_for_theme(theme_id: DawThemeId) -> Self {
        let core_state = showcase_acoustic_drum_studio_state();
        let mut stage_state = AcousticDrumStageViewState::full_load_showcase();
        let mut console_state = AcousticDrumConsoleViewState::full_load_showcase();
        sync_views_from_core_state(&core_state, &mut stage_state, &mut console_state);
        stage_state.theme_id = theme_id;
        Self {
            theme_id,
            core_state,
            stage_state,
            console_state,
        }
    }

    pub fn set_theme(&mut self, theme_id: DawThemeId) {
        self.theme_id = theme_id;
        self.stage_state.theme_id = theme_id;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AcousticDrumStudioRenderStats {
    pub header_primitives: usize,
    pub stage_report: AcousticDrumStageRenderReport,
    pub console_report: AcousticDrumConsoleRenderReport,
    pub total_primitives: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AcousticDrumStudioSplitLayout {
    pub root_size: Vec2,
    pub header_size: Vec2,
    pub stage_size: Vec2,
    pub console_size: Vec2,
}

impl AcousticDrumStudioSplitLayout {
    #[must_use]
    pub fn compute(viewport_size: Vec2) -> Self {
        let w = if viewport_size.x.is_finite() {
            viewport_size.x.max(1280.0)
        } else {
            1280.0
        };
        let h = if viewport_size.y.is_finite() {
            viewport_size.y.max(1140.0)
        } else {
            1140.0
        };
        let body_h = (h - STUDIO_HEADER_HEIGHT_PX - STUDIO_SPLIT_GAP_PX).max(1088.0);
        let console_h = ((body_h - STUDIO_SPLIT_GAP_PX) * 0.55).max(600.0);
        let stage_h = (body_h - STUDIO_SPLIT_GAP_PX - console_h).max(480.0);
        let total_h = STUDIO_HEADER_HEIGHT_PX
            + STUDIO_SPLIT_GAP_PX
            + stage_h
            + STUDIO_SPLIT_GAP_PX
            + console_h;
        Self {
            root_size: Vec2::new(w, total_h),
            header_size: Vec2::new(w, STUDIO_HEADER_HEIGHT_PX),
            stage_size: Vec2::new(w, stage_h),
            console_size: Vec2::new(w, console_h),
        }
    }
}

fn room_profile_name_zh(profile: RoomProfileKind) -> &'static str {
    match profile {
        RoomProfileKind::DryBooth => "干声录音棚",
        RoomProfileKind::WoodStudio => "木质录音室",
        RoomProfileKind::StoneLiveRoom => "石墙现场厅",
        RoomProfileKind::ConcertHall => "交响音乐厅",
    }
}

fn build_studio_header_commands(
    state: &AcousticDrumStudioWorkspaceState,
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
        15.0,
        Draw2dColor::Token(Token::TEXT_PRIMARY),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(240.0, 14.0, 560.0, 18.0),
        COPY_STUDIO_SUBTITLE_ZH,
        11.5,
        Draw2dColor::Token(Token::TEXT_SECONDARY),
    ));
    let preset_name = active_preset_display_name_zh(&state.core_state);
    let room_zh = room_profile_name_zh(state.core_state.active_engine().geometry.room_profile);
    let summary = format!(
        "预设 {} · 空间 {} · 图元 {}/{}",
        preset_name, room_zh, total_primitives_hint, ACDRUM_STUDIO_COMBINED_MAX_PRIMITIVES,
    );
    cmds.push(Draw2dCommand::text(
        Rect::new((header_size.x - 440.0).max(820.0), 14.0, 424.0, 18.0),
        summary,
        11.5,
        Draw2dColor::Token(Token::ACCENT),
    ));
    cmds
}

#[must_use]
pub fn measure_acoustic_drum_studio_render_stats(
    state: &AcousticDrumStudioWorkspaceState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> AcousticDrumStudioRenderStats {
    let layout = AcousticDrumStudioSplitLayout::compute(viewport_size);
    let mut stage_cmds = Vec::with_capacity(ACDRUM_STAGE_TOTAL_BUDGET);
    let stage_bounds = Rect::new(0.0, 0.0, layout.stage_size.x, layout.stage_size.y);
    let stage_report =
        render_acoustic_drum_stage(&mut stage_cmds, stage_bounds, &state.stage_state, theme_id);

    let console_bounds = Rect::new(0.0, 0.0, layout.console_size.x, layout.console_size.y);
    let (_, console_report) = build_acoustic_drum_console_commands_with_report(
        &state.console_state,
        theme_id,
        console_bounds,
    );

    let header_cmds = build_studio_header_commands(
        state,
        layout.header_size,
        stage_report.total_primitives + console_report.total_primitives + 4,
    );
    let header_primitives = header_cmds.len();
    let total_primitives =
        header_primitives + stage_report.total_primitives + console_report.total_primitives;

    debug_assert!(stage_report.total_primitives <= ACDRUM_STAGE_TOTAL_BUDGET);
    debug_assert!(console_report.total_primitives <= ACDRUM_W5_MAX_PRIMITIVES);
    debug_assert!(total_primitives <= ACDRUM_STUDIO_HARD_CEILING_PRIMITIVES);

    AcousticDrumStudioRenderStats {
        header_primitives,
        stage_report,
        console_report,
        total_primitives,
    }
}

pub fn build_acoustic_drum_studio_view(
    state: &AcousticDrumStudioWorkspaceState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> AcousticDrumStudioRenderStats {
    let layout = AcousticDrumStudioSplitLayout::compute(viewport_size);
    let theme_id = state.theme_id;

    let mut stage_cmds = Vec::with_capacity(ACDRUM_STAGE_TOTAL_BUDGET);
    let stage_bounds = Rect::new(0.0, 0.0, layout.stage_size.x, layout.stage_size.y);
    let mut stage_report =
        render_acoustic_drum_stage(&mut stage_cmds, stage_bounds, &state.stage_state, theme_id);

    let console_bounds = Rect::new(0.0, 0.0, layout.console_size.x, layout.console_size.y);
    let (mut console_cmds, mut console_report) = build_acoustic_drum_console_commands_with_report(
        &state.console_state,
        theme_id,
        console_bounds,
    );

    let header_budget = 4usize;
    let max_body = ACDRUM_STUDIO_COMBINED_MAX_PRIMITIVES.saturating_sub(header_budget);
    if stage_cmds.len() + console_cmds.len() > max_body {
        let console_cap = console_cmds.len().min(ACDRUM_W5_MAX_PRIMITIVES);
        console_cmds.truncate(console_cap);
        let stage_cap = max_body.saturating_sub(console_cmds.len());
        stage_cmds.truncate(stage_cap);
        stage_report.total_primitives = stage_cmds.len();
        console_report.total_primitives = console_cmds.len();
    }

    let total_est = header_budget + stage_report.total_primitives + console_report.total_primitives;
    let header_cmds = build_studio_header_commands(state, layout.header_size, total_est);
    let header_primitives = header_cmds.len();
    let total_primitives =
        header_primitives + stage_report.total_primitives + console_report.total_primitives;

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_size.x))
        .height(Dim::px(layout.root_size.y))
        .gap(STUDIO_SPLIT_GAP_PX)
        .fill(Token::SURFACE_SUNKEN.raw());

    view.container(KEY_ACOUSTIC_DRUM_STUDIO_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_ACOUSTIC_DRUM_STUDIO_HEADER,
            Some(layout.header_size),
            header_cmds,
        );
        root.declare_semantic(
            KEY_ACOUSTIC_DRUM_STUDIO_HEADER,
            Role::Region,
            COPY_STUDIO_ACC_HEADER_ZH,
        );

        let body_desc = RawNodeDesc::container()
            .column()
            .width(Dim::px(layout.root_size.x))
            .height(Dim::px(
                layout.stage_size.y + STUDIO_SPLIT_GAP_PX + layout.console_size.y,
            ))
            .gap(STUDIO_SPLIT_GAP_PX);

        root.container(KEY_ACOUSTIC_DRUM_STUDIO_BODY, body_desc, |body| {
            body.canvas_draw_list(KEY_ACDRUM_STAGE_CANVAS, Some(layout.stage_size), stage_cmds);
            body.canvas_draw_list(
                KEY_ACDRUM_CONSOLE_CANVAS,
                Some(layout.console_size),
                console_cmds,
            );
        });
    });

    view.declare_semantic(
        KEY_ACOUSTIC_DRUM_STUDIO_ROOT,
        Role::Region,
        COPY_STUDIO_ACC_ROOT_ZH,
    );

    AcousticDrumStudioRenderStats {
        header_primitives,
        stage_report,
        console_report,
        total_primitives,
    }
}

pub struct AcousticDrumStudioHarnessApp {
    pub state: AcousticDrumStudioWorkspaceState,
    pub viewport_size: Vec2,
}

impl AcousticDrumStudioHarnessApp {
    #[must_use]
    pub fn new(state: AcousticDrumStudioWorkspaceState, width: f32, height: f32) -> Self {
        Self {
            state,
            viewport_size: Vec2::new(width, height),
        }
    }
}

impl Application for AcousticDrumStudioHarnessApp {
    type State = AcousticDrumStudioWorkspaceState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        _state: &mut Self::State,
        _event: AppEvent,
        _ctx: &mut AppContext,
    ) -> EventOutcome {
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, view: &mut ViewBuilder<'_>) {
        let _ = build_acoustic_drum_studio_view(state, self.viewport_size, view);
    }
}
