use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::acoustic_room_floorplan_ui::{
    AcousticFloorplanColors, build_acoustic_room_floorplan_view,
};
use crate::views::ir_envelope_waterfall_ui::build_ir_envelope_waterfall_view;
use crate::views::reverb_decay_console_ui::{build_reverb_decay_console_view, compute_fnv1a_64};
use crate::views::reverb_room_designer_ui::build_reverb_room_designer_view;
use crate::views::spatial_reverb_studio_view::state::{
    SpatialReverbEngineTab, SpatialReverbStudioState,
};
use crate::views::studio_theme::ssot::{StudioThemeTokens, tokens_for};

pub const KEY_SPATIAL_REVERB_STUDIO_ROOT: u64 =
    compute_fnv1a_64(b"daw_spatial_reverb_studio_joint_root");
pub const KEY_SPATIAL_REVERB_MODE_BAR: u64 =
    compute_fnv1a_64(b"daw_spatial_reverb_studio_mode_switch_bar");
pub const KEY_SPATIAL_REVERB_STUDIO_BODY: u64 =
    compute_fnv1a_64(b"daw_spatial_reverb_studio_joint_body");

pub const MODE_SWITCH_BAR_HEIGHT_PX: f32 = 36.0;
pub const MAX_MODE_SWITCH_BAR_PRIMITIVES: usize = 24;

const SPLIT_GAP_PX: f32 = 8.0;
const TAB_PADDING_X_PX: f32 = 12.0;
const TAB_Y_PX: f32 = 5.0;
const TAB_HEIGHT_PX: f32 = 26.0;
const TAB_GAP_PX: f32 = 8.0;
const HYBRID_TAB_WIDTH_PX: f32 = 156.0;
const CONVRV_TAB_WIDTH_PX: f32 = 216.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SpatialReverbStudioRenderStats {
    pub active_tab: SpatialReverbEngineTab,
    pub mode_bar_primitives: usize,
    pub floorplan_primitives: usize,
    pub decay_console_primitives: usize,
    pub conv_waterfall_primitives: usize,
    pub conv_room_designer_primitives: usize,
    pub total_primitives: usize,
}

#[must_use]
fn mode_tab_rects(bar_width: f32) -> [Rect; 2] {
    let title_w = 188.0_f32.min((bar_width * 0.25).max(120.0));
    let x0 = TAB_PADDING_X_PX + title_w + 10.0;
    let hybrid_rect = Rect::new(x0, TAB_Y_PX, HYBRID_TAB_WIDTH_PX, TAB_HEIGHT_PX);
    let conv_rect = Rect::new(
        x0 + HYBRID_TAB_WIDTH_PX + TAB_GAP_PX,
        TAB_Y_PX,
        CONVRV_TAB_WIDTH_PX,
        TAB_HEIGHT_PX,
    );
    [hybrid_rect, conv_rect]
}

#[must_use]
pub fn hit_test_mode_switch_bar(bar_width: f32, local_pos: Vec2) -> Option<SpatialReverbEngineTab> {
    if local_pos.y < 0.0 || local_pos.y > MODE_SWITCH_BAR_HEIGHT_PX {
        return None;
    }
    let [hybrid_rect, conv_rect] = mode_tab_rects(bar_width);
    if rect_contains(hybrid_rect, local_pos) {
        Some(SpatialReverbEngineTab::HybridSpatialRoom)
    } else if rect_contains(conv_rect, local_pos) {
        Some(SpatialReverbEngineTab::TrueStereoConvIr)
    } else {
        None
    }
}

pub fn push_mode_switch_bar_commands(
    theme: &StudioThemeTokens,
    state: &SpatialReverbStudioState,
    bar_width: f32,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let colors = AcousticFloorplanColors::from_tokens(theme);
    let bar_rect = Rect::new(0.0, 0.0, bar_width, MODE_SWITCH_BAR_HEIGHT_PX);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: bar_rect,
        radii: [6.0, 6.0, 0.0, 0.0],
        fill: AcousticFloorplanColors::draw2d(colors.panel_bg),
        stroke: AcousticFloorplanColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let title_w = 188.0_f32.min((bar_width * 0.25).max(120.0));
    cmds.push(Draw2dCommand::text(
        Rect::new(TAB_PADDING_X_PX, 9.0, title_w, 18.0),
        "空间混响声学工作室",
        13.0,
        AcousticFloorplanColors::draw2d(colors.text_primary),
    ));

    let [hybrid_rect, conv_rect] = mode_tab_rects(bar_width);
    let tabs = [
        (SpatialReverbEngineTab::HybridSpatialRoom, hybrid_rect),
        (SpatialReverbEngineTab::TrueStereoConvIr, conv_rect),
    ];

    for (tab, tab_rect) in tabs {
        let selected = state.active_tab == tab;
        let fill = if selected {
            colors.accent_primary
        } else {
            colors.card_bg
        };
        let stroke = if selected {
            colors.accent_primary
        } else {
            colors.border_subtle
        };
        let text_color = if selected {
            colors.canvas_bg
        } else {
            colors.text_primary
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect: tab_rect,
            radii: [6.0; 4],
            fill: AcousticFloorplanColors::draw2d(fill),
            stroke: AcousticFloorplanColors::draw2d(stroke),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                tab_rect.origin.x + 12.0,
                tab_rect.origin.y + 5.0,
                (tab_rect.size.x - 24.0).max(40.0),
                16.0,
            ),
            tab.label_zh(),
            12.0,
            AcousticFloorplanColors::draw2d(text_color),
        ));
    }

    let badge_x = conv_rect.origin.x + conv_rect.size.x + 16.0;
    let badge_w = (bar_width - badge_x - TAB_PADDING_X_PX).max(0.0);
    if badge_w >= 140.0 {
        let badge_text = match state.active_tab {
            SpatialReverbEngineTab::HybridSpatialRoom => format!(
                "混合双引擎 · RT60 {:.2}s · C80 {:.1}dB",
                state.floorplan.telemetry.effective_rt60_mid_s, state.conv_iso3382.clarity_c80_db
            ),
            SpatialReverbEngineTab::TrueStereoConvIr => format!(
                "真立体声四通道 · T30 {:.2}s · EDT {:.2}s · D50 {:.0}%",
                state.conv_iso3382.rt60_t30_s,
                state.conv_iso3382.edt_s,
                state.conv_iso3382.definition_d50_pct
            ),
        };
        cmds.push(Draw2dCommand::text(
            Rect::new(badge_x, 10.0, badge_w, 16.0),
            badge_text,
            11.0,
            AcousticFloorplanColors::draw2d(colors.text_secondary),
        ));
    }

    let drawn = cmds.len().saturating_sub(start_len);
    if drawn > MAX_MODE_SWITCH_BAR_PRIMITIVES {
        cmds.truncate(start_len + MAX_MODE_SWITCH_BAR_PRIMITIVES);
        MAX_MODE_SWITCH_BAR_PRIMITIVES
    } else {
        drawn
    }
}

pub fn build_spatial_reverb_studio_view_with_stats(
    state: &SpatialReverbStudioState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> SpatialReverbStudioRenderStats {
    let total_w = viewport_size.x.max(1288.0);
    let total_h = viewport_size.y.max(480.0);
    let body_h = (total_h - MODE_SWITCH_BAR_HEIGHT_PX).max(444.0);
    let left_w =
        ((total_w - SPLIT_GAP_PX) * 0.55).clamp(640.0, (total_w - SPLIT_GAP_PX - 640.0).max(640.0));
    let right_w = (total_w - left_w - SPLIT_GAP_PX).max(640.0);

    let theme = tokens_for(state.theme_id);
    let colors = AcousticFloorplanColors::from_tokens(theme);
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(total_w))
        .height(Dim::px(total_h))
        .fill_rgba(colors.canvas_bg.to_rgba_array());
    let body_desc = RawNodeDesc::container()
        .row()
        .width(Dim::px(total_w))
        .height(Dim::px(body_h))
        .gap(SPLIT_GAP_PX)
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    let mut mode_bar_cmds = Vec::with_capacity(MAX_MODE_SWITCH_BAR_PRIMITIVES);
    let mode_bar_primitives =
        push_mode_switch_bar_commands(theme, state, total_w, &mut mode_bar_cmds);

    let mut floorplan_primitives = 0usize;
    let mut decay_console_primitives = 0usize;
    let mut conv_waterfall_primitives = 0usize;
    let mut conv_room_designer_primitives = 0usize;

    view.container(KEY_SPATIAL_REVERB_STUDIO_ROOT, root_desc, |col| {
        col.canvas_draw_list(
            KEY_SPATIAL_REVERB_MODE_BAR,
            Some(Vec2::new(total_w, MODE_SWITCH_BAR_HEIGHT_PX)),
            mode_bar_cmds,
        );
        col.declare_semantic(
            KEY_SPATIAL_REVERB_MODE_BAR,
            Role::Group,
            "空间混响引擎模式切换条",
        );

        col.container(
            KEY_SPATIAL_REVERB_STUDIO_BODY,
            body_desc,
            |row| match state.active_tab {
                SpatialReverbEngineTab::HybridSpatialRoom => {
                    let fp_stats = build_acoustic_room_floorplan_view(
                        theme,
                        &state.floorplan,
                        left_w,
                        body_h,
                        row,
                    );
                    floorplan_primitives = fp_stats.total_primitives;
                    decay_console_primitives = build_reverb_decay_console_view(
                        &state.decay_console,
                        Vec2::new(right_w, body_h),
                        row,
                    );
                }
                SpatialReverbEngineTab::TrueStereoConvIr => {
                    let ui_telemetry = state.ui_conv_telemetry();
                    let wf_stats = build_ir_envelope_waterfall_view(
                        theme,
                        &state.conv_state,
                        &state.conv_waterfall_slices,
                        &state.conv_ir_preview_peaks,
                        &ui_telemetry,
                        &state.conv_waterfall_ui,
                        left_w,
                        body_h,
                        row,
                    );
                    conv_waterfall_primitives = wf_stats.total_primitives;
                    let rd_stats = build_reverb_room_designer_view(
                        theme,
                        &state.conv_state,
                        &state.conv_iso3382,
                        &state.conv_telemetry,
                        &state.conv_room_designer_ui,
                        right_w,
                        body_h,
                        row,
                    );
                    conv_room_designer_primitives = rd_stats.total_primitives;
                }
            },
        );

        col.declare_semantic(
            KEY_SPATIAL_REVERB_STUDIO_ROOT,
            Role::Group,
            "空间混响与声学房间设计联合工作室",
        );
    });

    let body_primitives = match state.active_tab {
        SpatialReverbEngineTab::HybridSpatialRoom => {
            floorplan_primitives.saturating_add(decay_console_primitives)
        }
        SpatialReverbEngineTab::TrueStereoConvIr => {
            conv_waterfall_primitives.saturating_add(conv_room_designer_primitives)
        }
    };

    SpatialReverbStudioRenderStats {
        active_tab: state.active_tab,
        mode_bar_primitives,
        floorplan_primitives,
        decay_console_primitives,
        conv_waterfall_primitives,
        conv_room_designer_primitives,
        total_primitives: mode_bar_primitives.saturating_add(body_primitives),
    }
}

pub fn build_spatial_reverb_studio_view(
    state: &SpatialReverbStudioState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> usize {
    build_spatial_reverb_studio_view_with_stats(state, viewport_size, view).total_primitives
}

#[must_use]
fn rect_contains(rect: Rect, p: Vec2) -> bool {
    p.x >= rect.origin.x
        && p.x <= rect.origin.x + rect.size.x
        && p.y >= rect.origin.y
        && p.y <= rect.origin.y + rect.size.y
}
