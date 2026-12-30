use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    AppContext, AppEvent, Application, Dim, DirtyFlags, EventOutcome, RawNodeDesc, Role,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::reverb_decay_console_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_FOOTER_LOCK_BADGE, COPY_FOOTER_MODE_BINAURAL,
    COPY_FOOTER_MODE_STEREO, compare_slot_label, format_overview_badge,
};
use crate::views::reverb_decay_console_ui::fader_console::{
    hit_test_fader_console, render_fader_console,
};
use crate::views::reverb_decay_console_ui::preset_bar::{hit_test_preset_bar, render_preset_bar};
use crate::views::reverb_decay_console_ui::rt60_curve::{hit_test_rt60_curve, render_rt60_curve};
use crate::views::reverb_decay_console_ui::state::{
    MAX_REVERB_DECAY_CONSOLE_PRIMITIVES, ReverbDecayConsoleAction, ReverbDecayConsoleLayoutMetrics,
    ReverbDecayConsoleRenderStats, ReverbDecayConsoleState, apply_reverb_decay_console_action,
    compute_fnv1a_64,
};
use crate::views::reverb_decay_console_ui::theme_bridge::ReverbDecayConsoleColors;
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens, tokens_for};

pub const KEY_REVERB_DECAY_CONSOLE_ROOT: u64 =
    compute_fnv1a_64(b"daw_reverb_decay_console_ui_root");
pub const KEY_REVERB_DECAY_CONSOLE_CANVAS: u64 =
    compute_fnv1a_64(b"daw_reverb_decay_console_ui_canvas");

fn push_footer_badge(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    text: &str,
    fill: Rgba8,
    stroke: Rgba8,
    text_color: Rgba8,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [4.0; 4],
        fill: ReverbDecayConsoleColors::draw2d(fill),
        stroke: ReverbDecayConsoleColors::draw2d(stroke),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 6.0,
            rect.origin.y + 4.0,
            (rect.size.x - 10.0).max(16.0),
            16.0,
        ),
        text,
        10.5,
        ReverbDecayConsoleColors::draw2d(text_color),
    ));
}

fn render_footer_bar(
    state: &ReverbDecayConsoleState,
    layout: &ReverbDecayConsoleLayoutMetrics,
    colors: &ReverbDecayConsoleColors,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start_len = cmds.len();
    let rect = layout.footer_rect;
    let params = &state.active_snapshot().params;

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: ReverbDecayConsoleColors::draw2d(colors.panel_bg),
        stroke: ReverbDecayConsoleColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let badge_h = 22.0f32;
    let badge_y = rect.origin.y + (rect.size.y - badge_h) * 0.5;

    let overview_rect = Rect::new(rect.origin.x + 10.0, badge_y, 286.0, badge_h);
    let overview_text = format_overview_badge(
        params.rt60_mid_s,
        params.pre_delay_ms(),
        params.dry_wet_pct(),
    );
    push_footer_badge(
        cmds,
        overview_rect,
        &overview_text,
        colors.lcd_bg,
        colors.lcd_border,
        colors.lcd_digits,
    );

    let slot_rect = Rect::new(
        overview_rect.origin.x + overview_rect.size.x + 8.0,
        badge_y,
        68.0,
        badge_h,
    );
    push_footer_badge(
        cmds,
        slot_rect,
        compare_slot_label(state.active_slot),
        colors.accent_primary,
        colors.selection_border,
        colors.text_on_accent,
    );

    let mode_rect = Rect::new(
        slot_rect.origin.x + slot_rect.size.x + 8.0,
        badge_y,
        94.0,
        badge_h,
    );
    push_footer_badge(
        cmds,
        mode_rect,
        if state.binaural_monitor {
            COPY_FOOTER_MODE_BINAURAL
        } else {
            COPY_FOOTER_MODE_STEREO
        },
        colors.card_bg,
        colors.control_border,
        colors.text_primary,
    );

    let mut status_x = mode_rect.origin.x + mode_rect.size.x + 10.0;
    if state.lock_dry_wet {
        let lock_rect = Rect::new(status_x, badge_y, 68.0, badge_h);
        push_footer_badge(
            cmds,
            lock_rect,
            COPY_FOOTER_LOCK_BADGE,
            colors.selection_fill,
            colors.selection_border,
            colors.text_primary,
        );
        status_x = lock_rect.origin.x + lock_rect.size.x + 10.0;
    }

    let status_w = (rect.origin.x + rect.size.x - status_x - 10.0).max(80.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(status_x, rect.origin.y + 11.0, status_w, 18.0),
        &state.status_message,
        11.0,
        ReverbDecayConsoleColors::draw2d(colors.text_secondary),
    ));

    cmds.len().saturating_sub(start_len)
}

pub struct ReverbDecayConsoleView;

impl ReverbDecayConsoleView {
    pub fn render_with_stats(
        cmds: &mut Vec<Draw2dCommand>,
        bounds: Rect,
        theme: &StudioThemeTokens,
        state: &ReverbDecayConsoleState,
    ) -> ReverbDecayConsoleRenderStats {
        let start_len = cmds.len();
        let colors = ReverbDecayConsoleColors::from_tokens(theme);
        let layout = ReverbDecayConsoleLayoutMetrics::compute(bounds);

        cmds.push(Draw2dCommand::RoundedRect {
            rect: bounds,
            radii: [0.0; 4],
            fill: ReverbDecayConsoleColors::draw2d(colors.canvas_bg),
            stroke: ReverbDecayConsoleColors::draw2d(colors.canvas_bg),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let preset_bar_primitives = render_preset_bar(state, &layout, &colors, cmds);
        let rt60_curve_primitives = render_rt60_curve(state, &layout, &colors, cmds);
        let fader_console_primitives = render_fader_console(state, &layout, &colors, cmds);
        let footer_primitives = render_footer_bar(state, &layout, &colors, cmds);
        let total_primitives = cmds.len().saturating_sub(start_len);

        debug_assert!(total_primitives <= MAX_REVERB_DECAY_CONSOLE_PRIMITIVES);

        ReverbDecayConsoleRenderStats {
            preset_bar_primitives,
            rt60_curve_primitives,
            fader_console_primitives,
            footer_primitives,
            total_primitives,
        }
    }
}

#[must_use]
pub fn hit_test_action(
    state: &ReverbDecayConsoleState,
    bounds: Rect,
    point: Vec2,
) -> Option<ReverbDecayConsoleAction> {
    let layout = ReverbDecayConsoleLayoutMetrics::compute(bounds);
    if let Some(action) = hit_test_preset_bar(&layout, point) {
        return Some(action);
    }
    if let Some(action) = hit_test_rt60_curve(state, &layout, point) {
        return Some(action);
    }
    hit_test_fader_console(&layout, point)
}

#[must_use]
pub fn build_reverb_decay_console_commands(
    state: &ReverbDecayConsoleState,
    viewport_size: Vec2,
    theme_id: DawThemeId,
) -> Vec<Draw2dCommand> {
    let rect = Rect::new(
        0.0,
        0.0,
        viewport_size.x.max(640.0),
        viewport_size.y.max(480.0),
    );
    let theme = tokens_for(theme_id);
    let mut cmds = Vec::with_capacity(512);
    let _ = ReverbDecayConsoleView::render_with_stats(&mut cmds, rect, theme, state);
    cmds
}

pub fn build_reverb_decay_console_view(
    state: &ReverbDecayConsoleState,
    viewport_size: Vec2,
    view: &mut ViewBuilder<'_>,
) -> usize {
    let rect = Rect::new(
        0.0,
        0.0,
        viewport_size.x.max(640.0),
        viewport_size.y.max(480.0),
    );
    let theme = tokens_for(state.theme_id);
    let colors = ReverbDecayConsoleColors::from_tokens(theme);
    let mut cmds = Vec::with_capacity(512);
    let stats = ReverbDecayConsoleView::render_with_stats(&mut cmds, rect, theme, state);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(rect.size.x))
        .height(Dim::px(rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_REVERB_DECAY_CONSOLE_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_REVERB_DECAY_CONSOLE_CANVAS,
            Some(Vec2::new(rect.size.x, rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_REVERB_DECAY_CONSOLE_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(
            KEY_REVERB_DECAY_CONSOLE_CANVAS,
            Role::Group,
            COPY_ACC_CANVAS,
        );
    });

    stats.total_primitives
}

pub struct ReverbDecayConsoleHarnessApp {
    state: ReverbDecayConsoleState,
    width: f32,
    height: f32,
}

impl ReverbDecayConsoleHarnessApp {
    #[must_use]
    pub fn new(state: ReverbDecayConsoleState, width: f32, height: f32) -> Self {
        Self {
            state,
            width,
            height,
        }
    }
}

impl Application for ReverbDecayConsoleHarnessApp {
    type State = ReverbDecayConsoleState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<ReverbDecayConsoleAction>(ctx) {
            apply_reverb_decay_console_action(state, &action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        let _ = build_reverb_decay_console_view(state, Vec2::new(self.width, self.height), builder);
    }
}
