pub mod copy;
pub mod mseg_editor;
pub mod operator_inspector;
pub mod preset_morph_bar;
pub mod state;
pub mod theme_binding;

#[cfg(test)]
mod tests;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    AppContext, AppEvent, Application, Dim, DirtyFlags, EventOutcome, RawNodeDesc, Role,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::fm_mseg_operator_console_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_VIEW_SUBTITLE, COPY_VIEW_TITLE, format_header_summary_zh,
    theme_name_zh,
};
use crate::views::fm_mseg_operator_console_ui::mseg_editor::{
    hit_test_mseg_editor, push_mseg_editor,
};
use crate::views::fm_mseg_operator_console_ui::operator_inspector::{
    hit_test_operator_inspector, push_operator_inspector,
};
use crate::views::fm_mseg_operator_console_ui::preset_morph_bar::{
    hit_test_preset_morph_bar, push_preset_morph_bar,
};

pub use state::{
    ConsoleLoopMode, ConsoleModMode, ConsoleMsegPoint, ConsoleMsegViewState,
    ConsoleOperatorInspectorState, ConsoleOversample, FM_CONSOLE_MAX_PRIMITIVES,
    FM_CONSOLE_MSEG_CHANNELS, FM_CONSOLE_MSEG_MAX_POINTS, FM_CONSOLE_PRESET_COUNT, FmConsoleIntent,
    FmConsoleLayout, FmMsegOperatorConsoleState, apply_fm_console_intent,
};
pub use theme_binding::FmConsoleThemeColors;

const fn console_key(name: &str) -> u64 {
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

pub const KEY_FM_CONSOLE_ROOT: u64 = console_key("daw_fm_mseg_operator_console_root");
pub const KEY_FM_CONSOLE_CANVAS: u64 = console_key("daw_fm_mseg_operator_console_canvas");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FmConsoleRenderStats {
    pub header_primitives: usize,
    pub preset_bar_primitives: usize,
    pub mseg_primitives: usize,
    pub operator_primitives: usize,
    pub total_primitives: usize,
}

pub struct FmConsoleHarnessApp {
    pub state: FmMsegOperatorConsoleState,
    pub width: f32,
    pub height: f32,
}

impl FmConsoleHarnessApp {
    #[must_use]
    pub fn new(state: FmMsegOperatorConsoleState, width: f32, height: f32) -> Self {
        Self {
            state,
            width,
            height,
        }
    }
}

impl Application for FmConsoleHarnessApp {
    type State = FmMsegOperatorConsoleState;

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

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        let _ = build_fm_mseg_operator_console_view(state, self.width, self.height, builder);
    }
}

#[must_use]
pub fn render_fm_mseg_operator_console_with_stats(
    state: &FmMsegOperatorConsoleState,
    width: f32,
    height: f32,
) -> (Vec<Draw2dCommand>, FmConsoleRenderStats) {
    let layout = FmConsoleLayout::compute(width, height);
    let colors = FmConsoleThemeColors::for_theme(state.theme_id);
    let mut cmds = Vec::with_capacity(FM_CONSOLE_MAX_PRIMITIVES);

    let header_start = cmds.len();
    push_header(&mut cmds, state, &layout, &colors);
    let header_primitives = cmds.len().saturating_sub(header_start);

    let preset_start = cmds.len();
    push_preset_morph_bar(&mut cmds, state, &layout, &colors);
    let preset_bar_primitives = cmds.len().saturating_sub(preset_start);

    let mseg_start = cmds.len();
    push_mseg_editor(&mut cmds, state, &layout, &colors);
    let mseg_primitives = cmds.len().saturating_sub(mseg_start);

    let op_start = cmds.len();
    push_operator_inspector(&mut cmds, state, &layout, &colors);
    let operator_primitives = cmds.len().saturating_sub(op_start);

    cmds.truncate(FM_CONSOLE_MAX_PRIMITIVES);
    let total_primitives = cmds.len();

    (
        cmds,
        FmConsoleRenderStats {
            header_primitives,
            preset_bar_primitives,
            mseg_primitives,
            operator_primitives,
            total_primitives,
        },
    )
}

#[must_use]
pub fn render_fm_mseg_operator_console(
    state: &FmMsegOperatorConsoleState,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    render_fm_mseg_operator_console_with_stats(state, width, height).0
}

pub fn build_fm_mseg_operator_console_view(
    state: &FmMsegOperatorConsoleState,
    width: f32,
    height: f32,
    view: &mut ViewBuilder<'_>,
) -> usize {
    let layout = FmConsoleLayout::compute(width, height);
    let colors = FmConsoleThemeColors::for_theme(state.theme_id);
    let (cmds, stats) = render_fm_mseg_operator_console_with_stats(state, width, height);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_rect.size.x))
        .height(Dim::px(layout.root_rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_FM_CONSOLE_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_FM_CONSOLE_CANVAS,
            Some(Vec2::new(layout.root_rect.size.x, layout.root_rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_FM_CONSOLE_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_FM_CONSOLE_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats.total_primitives
}

#[must_use]
pub fn hit_test_fm_console(
    state: &FmMsegOperatorConsoleState,
    width: f32,
    height: f32,
    x: f32,
    y: f32,
) -> Option<FmConsoleIntent> {
    let layout = FmConsoleLayout::compute(width, height);
    let pos = Vec2::new(x, y);
    if let Some(intent) = hit_test_preset_morph_bar(&layout, pos) {
        return Some(intent);
    }
    if let Some(intent) = hit_test_mseg_editor(state, &layout, pos) {
        return Some(intent);
    }
    hit_test_operator_inspector(&layout, pos)
}

fn push_header(
    cmds: &mut Vec<Draw2dCommand>,
    state: &FmMsegOperatorConsoleState,
    layout: &FmConsoleLayout,
    colors: &FmConsoleThemeColors,
) {
    cmds.push(Draw2dCommand::Rect {
        rect: layout.root_rect,
        fill: FmConsoleThemeColors::draw2d(colors.canvas_bg),
        stroke: FmConsoleThemeColors::draw2d(colors.canvas_bg),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let hdr = layout.header_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: hdr,
        radii: [8.0; 4],
        fill: FmConsoleThemeColors::draw2d(colors.panel_bg),
        stroke: FmConsoleThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(hdr.origin.x + 14.0, hdr.origin.y + 8.0, 260.0, 18.0),
        COPY_VIEW_TITLE,
        14.0,
        FmConsoleThemeColors::draw2d(colors.text_primary),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(hdr.origin.x + 14.0, hdr.origin.y + 29.0, 380.0, 14.0),
        COPY_VIEW_SUBTITLE,
        10.5,
        FmConsoleThemeColors::draw2d(colors.text_secondary),
    ));

    let theme_badge_w = 114.0_f32;
    let theme_badge = Rect::new(
        hdr.origin.x + hdr.size.x - 14.0 - theme_badge_w,
        hdr.origin.y + 14.0,
        theme_badge_w,
        26.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: theme_badge,
        radii: [5.0; 4],
        fill: FmConsoleThemeColors::draw2d(colors.accent_primary),
        stroke: FmConsoleThemeColors::draw2d(colors.focus_ring),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            theme_badge.origin.x + 10.0,
            theme_badge.origin.y + 5.0,
            theme_badge_w - 20.0,
            16.0,
        ),
        theme_name_zh(state.theme_id),
        10.5,
        FmConsoleThemeColors::draw2d(colors.best_readable_text_on(colors.accent_primary)),
    ));

    let summary_w = 320.0_f32;
    let summary_badge = Rect::new(
        theme_badge.origin.x - 10.0 - summary_w,
        hdr.origin.y + 14.0,
        summary_w,
        26.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: summary_badge,
        radii: [5.0; 4],
        fill: FmConsoleThemeColors::draw2d(colors.card_bg),
        stroke: FmConsoleThemeColors::draw2d(colors.border_subtle),
        stroke_width: 0.9,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            summary_badge.origin.x + 10.0,
            summary_badge.origin.y + 5.0,
            summary_w - 20.0,
            16.0,
        ),
        format_header_summary_zh(
            state.active_mseg_channel,
            state.preset_index,
            state.oversample,
        ),
        10.5,
        FmConsoleThemeColors::draw2d(colors.text_primary),
    ));
}
