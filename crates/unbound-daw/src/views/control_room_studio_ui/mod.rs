use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_daw_core::control_room::MonitorControllerState;
use unbound_daw_core::control_room_studio_bridge::showcase_control_room_state;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::bridge::control_room_studio_bridge::sync_views_from_core_state;
use crate::views::control_room_ui::big_knob::build_big_knob_draw_commands;
use crate::views::control_room_ui::k_meter_view::build_k_meter_draw_commands;
use crate::views::control_room_ui::layout::ControlRoomViewportMetrics;
use crate::views::control_room_ui::monitor_matrix::build_monitor_matrix_draw_commands;
use crate::views::control_room_ui::view_model::ControlRoomViewState;
use crate::views::headphone_cue_ui::cue_fader_strip::build_cue_matrix_draw_commands;
use crate::views::headphone_cue_ui::head_stage_viz::build_head_stage_draw_commands;
use crate::views::headphone_cue_ui::layout::HeadphoneCueViewportMetrics;
use crate::views::headphone_cue_ui::speaker_curve_viz::build_speaker_curve_draw_commands;
use crate::views::headphone_cue_ui::view_model::HeadphoneCueState;
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::ssot::DawThemeId;

pub const CONTROL_ROOM_STUDIO_COMBINED_MAX_PRIMITIVES: usize = 2350;
pub const CONTROL_ROOM_STUDIO_HARD_CEILING_PRIMITIVES: usize = 2400;
pub const STUDIO_HEADER_HEIGHT_PX: f32 = 44.0;
pub const STUDIO_SPLIT_GAP_PX: f32 = 8.0;
pub const STUDIO_COLUMN_GAP_PX: f32 = 12.0;

pub const COPY_STUDIO_TITLE_ZH: &str = "控制室监听与耳机声场工作台";
pub const COPY_STUDIO_SUBTITLE_ZH: &str =
    "四路切听等响度配平 · 无咔嗒压低静音 · 响度标尺 · 耳机虚拟声场与四路乐手返听";
pub const COPY_STUDIO_ACC_ROOT_ZH: &str = "控制室监听与耳机声场复合工作区";
pub const COPY_STUDIO_ACC_HEADER_ZH: &str = "控制室监听与耳机声场顶部状态栏";
pub const COPY_STUDIO_ACC_MATRIX_ZH: &str = "控制室大旋钮与切听矩阵面板";
pub const COPY_STUDIO_ACC_CUE_ZH: &str = "耳机虚拟声场与乐手返听面板";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_STUDIO_TITLE_ZH,
    COPY_STUDIO_SUBTITLE_ZH,
    COPY_STUDIO_ACC_ROOT_ZH,
    COPY_STUDIO_ACC_HEADER_ZH,
    COPY_STUDIO_ACC_MATRIX_ZH,
    COPY_STUDIO_ACC_CUE_ZH,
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

pub const KEY_CONTROL_ROOM_STUDIO_ROOT: u64 = studio_key("daw_control_room_studio_root");
pub const KEY_CONTROL_ROOM_STUDIO_HEADER: u64 = studio_key("daw_control_room_studio_header");
pub const KEY_CONTROL_ROOM_STUDIO_BODY: u64 = studio_key("daw_control_room_studio_body");
pub const KEY_CONTROL_ROOM_STUDIO_MATRIX_COL: u64 =
    studio_key("daw_control_room_studio_matrix_col");
pub const KEY_CONTROL_ROOM_STUDIO_CUE_COL: u64 = studio_key("daw_control_room_studio_cue_col");
pub const KEY_CONTROL_ROOM_STUDIO_KNOB: u64 = studio_key("daw_control_room_studio_knob");
pub const KEY_CONTROL_ROOM_STUDIO_MATRIX: u64 = studio_key("daw_control_room_studio_matrix");
pub const KEY_CONTROL_ROOM_STUDIO_METER: u64 = studio_key("daw_control_room_studio_meter");
pub const KEY_CONTROL_ROOM_STUDIO_CUE_LIST: u64 = studio_key("daw_control_room_studio_cue_list");
pub const KEY_CONTROL_ROOM_STUDIO_STAGE: u64 = studio_key("daw_control_room_studio_stage");
pub const KEY_CONTROL_ROOM_STUDIO_CURVE: u64 = studio_key("daw_control_room_studio_curve");

#[must_use]
pub const fn map_daw_theme_to_studio_theme(theme_id: DawThemeId) -> StudioThemeId {
    match theme_id {
        DawThemeId::Dark => StudioThemeId::MidnightStudio,
        DawThemeId::WarmAnalog => StudioThemeId::WarmAnalog,
        DawThemeId::Light | DawThemeId::HighContrast => StudioThemeId::DaylightHighContrast,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ControlRoomStudioWorkspaceState {
    pub theme_id: DawThemeId,
    pub core_state: MonitorControllerState,
    pub matrix_state: ControlRoomViewState,
    pub cue_state: HeadphoneCueState,
}

impl Default for ControlRoomStudioWorkspaceState {
    fn default() -> Self {
        Self::showcase_for_theme(DawThemeId::Dark)
    }
}

impl ControlRoomStudioWorkspaceState {
    #[must_use]
    pub fn showcase_for_theme(theme_id: DawThemeId) -> Self {
        let core_state = showcase_control_room_state();
        let studio_theme = map_daw_theme_to_studio_theme(theme_id);
        let mut matrix_state = ControlRoomViewState::new(studio_theme);
        let mut cue_state = HeadphoneCueState::new(theme_id);
        sync_views_from_core_state(&core_state, &mut matrix_state, &mut cue_state);
        matrix_state.theme_id = studio_theme;
        cue_state.theme_id = theme_id;
        Self {
            theme_id,
            core_state,
            matrix_state,
            cue_state,
        }
    }

    pub fn set_theme(&mut self, theme_id: DawThemeId) {
        self.theme_id = theme_id;
        self.matrix_state.theme_id = map_daw_theme_to_studio_theme(theme_id);
        self.cue_state.theme_id = theme_id;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ControlRoomStudioRenderStats {
    pub header_primitives: usize,
    pub matrix_primitives: usize,
    pub cue_primitives: usize,
    pub total_primitives: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ControlRoomStudioSplitLayout {
    pub root_size: Vec2,
    pub header_size: Vec2,
    pub matrix_size: Vec2,
    pub cue_size: Vec2,
}

impl ControlRoomStudioSplitLayout {
    #[must_use]
    pub fn compute(viewport_size: Vec2) -> Self {
        let w = if viewport_size.x.is_finite() {
            viewport_size.x.max(1680.0)
        } else {
            1680.0
        };
        let h = if viewport_size.y.is_finite() {
            viewport_size.y.max(760.0)
        } else {
            760.0
        };
        let body_h = (h - STUDIO_HEADER_HEIGHT_PX - STUDIO_SPLIT_GAP_PX).max(700.0);
        let avail_w = (w - STUDIO_COLUMN_GAP_PX).max(1620.0);
        let matrix_w = (avail_w * 0.50).round().max(810.0);
        let cue_w = (avail_w - matrix_w).max(810.0);
        let total_w = matrix_w + STUDIO_COLUMN_GAP_PX + cue_w;
        let total_h = STUDIO_HEADER_HEIGHT_PX + STUDIO_SPLIT_GAP_PX + body_h;
        Self {
            root_size: Vec2::new(total_w, total_h),
            header_size: Vec2::new(total_w, STUDIO_HEADER_HEIGHT_PX),
            matrix_size: Vec2::new(matrix_w, body_h),
            cue_size: Vec2::new(cue_w, body_h),
        }
    }
}

fn build_studio_header_commands(
    state: &ControlRoomStudioWorkspaceState,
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
        Rect::new(16.0, 10.0, 290.0, 24.0),
        COPY_STUDIO_TITLE_ZH,
        16.0,
        Draw2dColor::Token(Token::TEXT_PRIMARY),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(314.0, 14.0, 620.0, 18.0),
        COPY_STUDIO_SUBTITLE_ZH,
        12.0,
        Draw2dColor::Token(Token::TEXT_SECONDARY),
    ));
    let summary = format!(
        "当前输出 {} · 标尺 {} · 活跃返听 {} 路 · 图元 {total_primitives_hint}/{CONTROL_ROOM_STUDIO_COMBINED_MAX_PRIMITIVES}",
        state.matrix_state.active_slot.label_zh(),
        state.matrix_state.k_scale.short_label(),
        state.cue_state.active_cue_count(),
    );
    cmds.push(Draw2dCommand::text(
        Rect::new((header_size.x - 540.0).max(940.0), 14.0, 524.0, 18.0),
        summary,
        12.0,
        Draw2dColor::Token(Token::ACCENT),
    ));
    cmds
}

struct PanelCommandBundle {
    knob_cmds: Vec<Draw2dCommand>,
    knob_size: Vec2,
    matrix_cmds: Vec<Draw2dCommand>,
    matrix_size: Vec2,
    meter_cmds: Vec<Draw2dCommand>,
    meter_size: Vec2,
    cue_cmds: Vec<Draw2dCommand>,
    cue_size: Vec2,
    stage_cmds: Vec<Draw2dCommand>,
    stage_size: Vec2,
    curve_cmds: Vec<Draw2dCommand>,
    curve_size: Vec2,
}

fn build_subpanel_commands(
    state: &ControlRoomStudioWorkspaceState,
    layout: ControlRoomStudioSplitLayout,
) -> PanelCommandBundle {
    let cr_metrics =
        ControlRoomViewportMetrics::from_viewport(layout.matrix_size.x, layout.matrix_size.y);
    let knob_h = (cr_metrics.top_row_height - 28.0).max(190.0);
    let matrix_h = (cr_metrics.bottom_row_height - 28.0).max(270.0);
    let meter_h = (cr_metrics.top_row_height - 28.0).max(210.0);

    let knob_cmds =
        build_big_knob_draw_commands(&state.matrix_state, cr_metrics.knob_width, knob_h);
    let matrix_cmds =
        build_monitor_matrix_draw_commands(&state.matrix_state, cr_metrics.matrix_width, matrix_h);
    let meter_cmds =
        build_k_meter_draw_commands(&state.matrix_state, cr_metrics.meter_width, meter_h);

    let cue_metrics =
        HeadphoneCueViewportMetrics::from_viewport(layout.cue_size.x, layout.cue_size.y);
    let cue_h = (cue_metrics.content_height - 30.0).max(320.0);
    let stage_h = (cue_metrics.head_stage_height - 28.0).max(142.0);
    let curve_h = (cue_metrics.speaker_curve_height - 28.0).max(162.0);

    let cue_cmds =
        build_cue_matrix_draw_commands(&state.cue_state, cue_metrics.cue_matrix_width, cue_h);
    let stage_cmds =
        build_head_stage_draw_commands(&state.cue_state, cue_metrics.right_column_width, stage_h);
    let curve_cmds = build_speaker_curve_draw_commands(
        &state.cue_state,
        cue_metrics.right_column_width,
        curve_h,
    );

    PanelCommandBundle {
        knob_cmds,
        knob_size: Vec2::new(cr_metrics.knob_width, knob_h),
        matrix_cmds,
        matrix_size: Vec2::new(cr_metrics.matrix_width, matrix_h),
        meter_cmds,
        meter_size: Vec2::new(cr_metrics.meter_width, meter_h),
        cue_cmds,
        cue_size: Vec2::new(cue_metrics.cue_matrix_width, cue_h),
        stage_cmds,
        stage_size: Vec2::new(cue_metrics.right_column_width, stage_h),
        curve_cmds,
        curve_size: Vec2::new(cue_metrics.right_column_width, curve_h),
    }
}

#[must_use]
pub fn measure_control_room_studio_render_stats(
    state: &ControlRoomStudioWorkspaceState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> ControlRoomStudioRenderStats {
    let mut themed = state.clone();
    themed.set_theme(theme_id);
    let layout = ControlRoomStudioSplitLayout::compute(viewport_size);
    let bundle = build_subpanel_commands(&themed, layout);
    let matrix_primitives =
        bundle.knob_cmds.len() + bundle.matrix_cmds.len() + bundle.meter_cmds.len();
    let cue_primitives = bundle.cue_cmds.len() + bundle.stage_cmds.len() + bundle.curve_cmds.len();
    let header_cmds = build_studio_header_commands(
        &themed,
        layout.header_size,
        matrix_primitives + cue_primitives + 4,
    );
    let header_primitives = header_cmds.len();
    let total_primitives = header_primitives + matrix_primitives + cue_primitives;

    ControlRoomStudioRenderStats {
        header_primitives,
        matrix_primitives,
        cue_primitives,
        total_primitives,
    }
}

pub fn build_control_room_studio_view(
    state: &ControlRoomStudioWorkspaceState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> ControlRoomStudioRenderStats {
    let layout = ControlRoomStudioSplitLayout::compute(viewport_size);
    let bundle = build_subpanel_commands(state, layout);
    let matrix_primitives =
        bundle.knob_cmds.len() + bundle.matrix_cmds.len() + bundle.meter_cmds.len();
    let cue_primitives = bundle.cue_cmds.len() + bundle.stage_cmds.len() + bundle.curve_cmds.len();
    let header_cmds = build_studio_header_commands(
        state,
        layout.header_size,
        matrix_primitives + cue_primitives + 4,
    );
    let header_primitives = header_cmds.len();
    let total_primitives = header_primitives + matrix_primitives + cue_primitives;

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_size.x))
        .height(Dim::px(layout.root_size.y))
        .gap(STUDIO_SPLIT_GAP_PX)
        .fill(Token::SURFACE_SUNKEN.raw());

    view.container(KEY_CONTROL_ROOM_STUDIO_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_CONTROL_ROOM_STUDIO_HEADER,
            Some(layout.header_size),
            header_cmds,
        );
        root.declare_semantic(
            KEY_CONTROL_ROOM_STUDIO_HEADER,
            Role::Region,
            COPY_STUDIO_ACC_HEADER_ZH,
        );

        let body_desc = RawNodeDesc::container()
            .row()
            .width(Dim::px(layout.root_size.x))
            .height(Dim::px(layout.matrix_size.y))
            .gap(STUDIO_COLUMN_GAP_PX);

        root.container(KEY_CONTROL_ROOM_STUDIO_BODY, body_desc, |body| {
            let matrix_col_desc = RawNodeDesc::container()
                .column()
                .width(Dim::px(layout.matrix_size.x))
                .height(Dim::px(layout.matrix_size.y))
                .gap(8.0);
            body.container(KEY_CONTROL_ROOM_STUDIO_MATRIX_COL, matrix_col_desc, |col| {
                let top_row = RawNodeDesc::container()
                    .row()
                    .width(Dim::px(layout.matrix_size.x))
                    .gap(8.0);
                col.container(studio_key("daw_cr_studio_top_row"), top_row, |row| {
                    row.canvas_draw_list(
                        KEY_CONTROL_ROOM_STUDIO_KNOB,
                        Some(bundle.knob_size),
                        bundle.knob_cmds,
                    );
                    row.canvas_draw_list(
                        KEY_CONTROL_ROOM_STUDIO_METER,
                        Some(bundle.meter_size),
                        bundle.meter_cmds,
                    );
                });
                col.canvas_draw_list(
                    KEY_CONTROL_ROOM_STUDIO_MATRIX,
                    Some(bundle.matrix_size),
                    bundle.matrix_cmds,
                );
            });
            body.declare_semantic(
                KEY_CONTROL_ROOM_STUDIO_MATRIX_COL,
                Role::Region,
                COPY_STUDIO_ACC_MATRIX_ZH,
            );

            let cue_col_desc = RawNodeDesc::container()
                .row()
                .width(Dim::px(layout.cue_size.x))
                .height(Dim::px(layout.cue_size.y))
                .gap(8.0);
            body.container(KEY_CONTROL_ROOM_STUDIO_CUE_COL, cue_col_desc, |col| {
                col.canvas_draw_list(
                    KEY_CONTROL_ROOM_STUDIO_CUE_LIST,
                    Some(bundle.cue_size),
                    bundle.cue_cmds,
                );
                let right_col = RawNodeDesc::container()
                    .column()
                    .width(Dim::px(bundle.stage_size.x))
                    .gap(8.0);
                col.container(studio_key("daw_cr_studio_right_col"), right_col, |right| {
                    right.canvas_draw_list(
                        KEY_CONTROL_ROOM_STUDIO_STAGE,
                        Some(bundle.stage_size),
                        bundle.stage_cmds,
                    );
                    right.canvas_draw_list(
                        KEY_CONTROL_ROOM_STUDIO_CURVE,
                        Some(bundle.curve_size),
                        bundle.curve_cmds,
                    );
                });
            });
            body.declare_semantic(
                KEY_CONTROL_ROOM_STUDIO_CUE_COL,
                Role::Region,
                COPY_STUDIO_ACC_CUE_ZH,
            );
        });
    });

    view.declare_semantic(
        KEY_CONTROL_ROOM_STUDIO_ROOT,
        Role::Region,
        COPY_STUDIO_ACC_ROOT_ZH,
    );

    ControlRoomStudioRenderStats {
        header_primitives,
        matrix_primitives,
        cue_primitives,
        total_primitives,
    }
}
