use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::rtpc_transition_panel_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_PANEL_TITLE, COPY_STATUS_IDLE, COPY_STATUS_REPLAYING,
    format_diag_badge, format_ducking_readout,
};
use crate::views::rtpc_transition_panel_ui::rtpc_faders::push_rtpc_faders_commands;
use crate::views::rtpc_transition_panel_ui::state::{
    Draw2dContext, Draw2dRect, RTPC_PANEL_UI_MAX_PRIMITIVES, RtpcPanelLayoutMetrics,
    RtpcPanelRenderStats, RtpcTransitionPanelState,
};
use crate::views::rtpc_transition_panel_ui::state_matrix::push_state_matrix_commands;
use crate::views::rtpc_transition_panel_ui::theme_bridge::RtpcPanelColors;
use crate::views::rtpc_transition_panel_ui::transition_matrix::push_transition_matrix_commands;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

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

pub const KEY_RTPC_PANEL_ROOT: u64 = canvas_key("daw_rtpc_transition_panel_root");
pub const KEY_RTPC_PANEL_CANVAS: u64 = canvas_key("daw_rtpc_transition_panel_canvas");

pub struct RtpcTransitionPanelView;

impl RtpcTransitionPanelView {
    pub fn render_with_stats(
        ctx: &mut Draw2dContext,
        rect: Draw2dRect,
        theme: &StudioThemeTokens,
        state: &RtpcTransitionPanelState,
    ) -> RtpcPanelRenderStats {
        let start_len = ctx.len();
        let layout = RtpcPanelLayoutMetrics::compute(rect);
        let colors = RtpcPanelColors::from_tokens(theme);

        let header_start = ctx.len();
        ctx.push(Draw2dCommand::RoundedRect {
            rect: layout.root_rect,
            radii: [10.0; 4],
            fill: RtpcPanelColors::draw2d(colors.canvas_bg),
            stroke: RtpcPanelColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        ctx.push(Draw2dCommand::RoundedRect {
            rect: layout.header_rect,
            radii: [8.0; 4],
            fill: RtpcPanelColors::draw2d(colors.header_bg),
            stroke: RtpcPanelColors::draw2d(colors.border_subtle),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        ctx.push(Draw2dCommand::text(
            Rect::new(
                layout.header_rect.origin.x + 14.0,
                layout.header_rect.origin.y + 13.0,
                300.0,
                20.0,
            ),
            COPY_PANEL_TITLE,
            13.5,
            RtpcPanelColors::draw2d(colors.text_primary),
        ));

        let status_label = if state.scenario_replaying {
            COPY_STATUS_REPLAYING
        } else {
            COPY_STATUS_IDLE
        };
        let status_color = if state.scenario_replaying {
            colors.status_success
        } else {
            colors.accent_primary
        };
        let status_pill_w = 78.0;
        let status_pill = Rect::new(
            layout.header_rect.origin.x + layout.header_rect.size.x - status_pill_w - 12.0,
            layout.header_rect.origin.y + 10.0,
            status_pill_w,
            24.0,
        );
        ctx.push(Draw2dCommand::RoundedRect {
            rect: status_pill,
            radii: [12.0; 4],
            fill: RtpcPanelColors::draw2d(colors.card_bg),
            stroke: RtpcPanelColors::draw2d(status_color),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        ctx.push(Draw2dCommand::Circle {
            center: Vec2::new(status_pill.origin.x + 12.0, status_pill.origin.y + 12.0),
            radius: 3.5,
            fill: RtpcPanelColors::draw2d(status_color),
            stroke: RtpcPanelColors::draw2d(status_color),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        ctx.push(Draw2dCommand::text(
            Rect::new(
                status_pill.origin.x + 20.0,
                status_pill.origin.y + 5.0,
                52.0,
                14.0,
            ),
            status_label,
            10.5,
            RtpcPanelColors::draw2d(colors.text_primary),
        ));

        let duck_pill_w = 96.0;
        let duck_pill = Rect::new(
            status_pill.origin.x - duck_pill_w - 8.0,
            layout.header_rect.origin.y + 10.0,
            duck_pill_w,
            24.0,
        );
        let duck_db = if state.stingers.iter().any(|s| s.is_playing) {
            -3.5
        } else {
            0.0
        };
        let duck_text = format_ducking_readout(duck_db);
        ctx.push(Draw2dCommand::RoundedRect {
            rect: duck_pill,
            radii: [4.0; 4],
            fill: RtpcPanelColors::draw2d(colors.lcd_bg),
            stroke: RtpcPanelColors::draw2d(colors.lcd_border),
            stroke_width: 0.8,
            opacity: 1.0,
        });
        ctx.push(Draw2dCommand::text(
            Rect::new(
                duck_pill.origin.x + 10.0,
                duck_pill.origin.y + 5.0,
                duck_pill_w - 16.0,
                14.0,
            ),
            &duck_text,
            10.0,
            RtpcPanelColors::draw2d(colors.lcd_digits),
        ));

        let diag_pill_w = 82.0;
        let diag_pill = Rect::new(
            duck_pill.origin.x - diag_pill_w - 8.0,
            layout.header_rect.origin.y + 10.0,
            diag_pill_w,
            24.0,
        );
        let diag_text = format_diag_badge(state.diagnostic_warning_count);
        let diag_color = if state.diagnostic_warning_count == 0 {
            colors.status_success
        } else {
            colors.status_warning
        };
        ctx.push(Draw2dCommand::RoundedRect {
            rect: diag_pill,
            radii: [4.0; 4],
            fill: RtpcPanelColors::draw2d(colors.card_bg),
            stroke: RtpcPanelColors::draw2d(diag_color),
            stroke_width: 0.9,
            opacity: 1.0,
        });
        ctx.push(Draw2dCommand::text(
            Rect::new(
                diag_pill.origin.x + 12.0,
                diag_pill.origin.y + 5.0,
                diag_pill_w - 16.0,
                14.0,
            ),
            &diag_text,
            10.0,
            RtpcPanelColors::draw2d(colors.text_primary),
        ));
        let header_primitives = ctx.len().saturating_sub(header_start);

        let region_a_primitives =
            push_rtpc_faders_commands(state, layout.region_a_rect, &colors, ctx);
        let region_b_primitives = push_state_matrix_commands(
            state,
            layout.states_box_rect,
            layout.stingers_box_rect,
            &colors,
            ctx,
        );
        let region_c_primitives = push_transition_matrix_commands(state, &layout, &colors, ctx);

        let total_primitives = ctx.len().saturating_sub(start_len);
        debug_assert!(total_primitives <= RTPC_PANEL_UI_MAX_PRIMITIVES);

        RtpcPanelRenderStats {
            header_primitives,
            region_a_primitives,
            region_b_primitives,
            region_c_primitives,
            total_primitives,
        }
    }
}

#[must_use]
pub fn build_rtpc_transition_panel_commands(
    state: &RtpcTransitionPanelState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    let rect = Rect::new(
        0.0,
        0.0,
        viewport_size.x.max(480.0),
        viewport_size.y.max(420.0),
    );
    let theme = StudioThemeTokens::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(512);
    let _ = RtpcTransitionPanelView::render_with_stats(&mut cmds, rect, theme, state);
    cmds
}

pub fn build_rtpc_transition_panel_view(
    state: &RtpcTransitionPanelState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> usize {
    let rect = Rect::new(
        0.0,
        0.0,
        viewport_size.x.max(480.0),
        viewport_size.y.max(420.0),
    );
    let theme = StudioThemeTokens::for_theme(state.theme_id);
    let colors = RtpcPanelColors::from_tokens(theme);
    let mut cmds = Vec::with_capacity(512);
    let stats = RtpcTransitionPanelView::render_with_stats(&mut cmds, rect, theme, state);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(rect.size.x))
        .height(Dim::px(rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_RTPC_PANEL_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_RTPC_PANEL_CANVAS,
            Some(Vec2::new(rect.size.x, rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_RTPC_PANEL_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_RTPC_PANEL_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats.total_primitives
}
