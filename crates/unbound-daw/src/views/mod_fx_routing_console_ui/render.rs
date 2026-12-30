use unbound_app::ViewBuilder;
use unbound_app::prelude::{
    AppContext, AppEvent, Application, Dim, DirtyFlags, EventOutcome, RawNodeDesc, Role,
};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::mod_fx_routing_console_ui::color_section::{
    hit_test_color_section, push_color_section,
};
use crate::views::mod_fx_routing_console_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_VIEW_SUBTITLE, COPY_VIEW_TITLE, format_header_summary_zh,
    theme_name_zh,
};
use crate::views::mod_fx_routing_console_ui::ducking_preset_bar::{
    hit_test_ducking_bar, hit_test_preset_ab_bar, push_ducking_bar, push_preset_ab_bar,
};
use crate::views::mod_fx_routing_console_ui::mod_routing_matrix::{
    hit_test_mod_routing_matrix, push_mod_routing_matrix,
};
use crate::views::mod_fx_routing_console_ui::state::{
    MODFX_CONSOLE_MAX_PRIMITIVES, ModConsoleIntent, ModFxConsoleLayout, ModFxRoutingConsoleState,
};
use crate::views::mod_fx_routing_console_ui::theme_bridge::ModFxThemeColors;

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

pub const KEY_MODFX_CONSOLE_ROOT: u64 = console_key("daw_mod_fx_routing_console_root");
pub const KEY_MODFX_CONSOLE_CANVAS: u64 = console_key("daw_mod_fx_routing_console_canvas");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModFxConsoleRenderStats {
    pub header_primitives: usize,
    pub preset_bar_primitives: usize,
    pub color_section_primitives: usize,
    pub mod_matrix_primitives: usize,
    pub ducking_bar_primitives: usize,
    pub total_primitives: usize,
}

pub struct ModFxConsoleHarnessApp {
    pub state: ModFxRoutingConsoleState,
    pub width: f32,
    pub height: f32,
}

impl ModFxConsoleHarnessApp {
    #[must_use]
    pub fn new(state: ModFxRoutingConsoleState, width: f32, height: f32) -> Self {
        Self {
            state,
            width,
            height,
        }
    }
}

impl Application for ModFxConsoleHarnessApp {
    type State = ModFxRoutingConsoleState;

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
        let _ = build_mod_fx_routing_console_view(state, self.width, self.height, builder);
    }
}

#[must_use]
pub fn render_mod_fx_routing_console_with_stats(
    state: &ModFxRoutingConsoleState,
    width: f32,
    height: f32,
) -> (Vec<Draw2dCommand>, ModFxConsoleRenderStats) {
    let layout = ModFxConsoleLayout::compute(width, height);
    let colors = ModFxThemeColors::for_theme(state.theme_id);
    let mut cmds = Vec::with_capacity(MODFX_CONSOLE_MAX_PRIMITIVES);

    let h_start = cmds.len();
    push_header(&mut cmds, state, &layout, &colors);
    let header_primitives = cmds.len().saturating_sub(h_start);

    let p_start = cmds.len();
    push_preset_ab_bar(&mut cmds, state, &layout, &colors);
    let preset_bar_primitives = cmds.len().saturating_sub(p_start);

    let c_start = cmds.len();
    push_color_section(&mut cmds, state, &layout, &colors);
    let color_section_primitives = cmds.len().saturating_sub(c_start);

    let m_start = cmds.len();
    push_mod_routing_matrix(&mut cmds, state, &layout, &colors);
    let mod_matrix_primitives = cmds.len().saturating_sub(m_start);

    let d_start = cmds.len();
    push_ducking_bar(&mut cmds, state, &layout, &colors);
    let ducking_bar_primitives = cmds.len().saturating_sub(d_start);

    cmds.truncate(MODFX_CONSOLE_MAX_PRIMITIVES);
    let total_primitives = cmds.len();

    (
        cmds,
        ModFxConsoleRenderStats {
            header_primitives,
            preset_bar_primitives,
            color_section_primitives,
            mod_matrix_primitives,
            ducking_bar_primitives,
            total_primitives,
        },
    )
}

#[must_use]
pub fn render_mod_fx_routing_console(
    state: &ModFxRoutingConsoleState,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    render_mod_fx_routing_console_with_stats(state, width, height).0
}

pub fn build_mod_fx_routing_console_view(
    state: &ModFxRoutingConsoleState,
    width: f32,
    height: f32,
    view: &mut ViewBuilder<'_>,
) -> usize {
    let layout = ModFxConsoleLayout::compute(width, height);
    let colors = ModFxThemeColors::for_theme(state.theme_id);
    let (cmds, stats) = render_mod_fx_routing_console_with_stats(state, width, height);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(layout.root_rect.size.x))
        .height(Dim::px(layout.root_rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_MODFX_CONSOLE_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_MODFX_CONSOLE_CANVAS,
            Some(Vec2::new(layout.root_rect.size.x, layout.root_rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_MODFX_CONSOLE_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_MODFX_CONSOLE_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats.total_primitives
}

#[must_use]
pub fn hit_test_mod_fx_routing_console(
    _state: &ModFxRoutingConsoleState,
    width: f32,
    height: f32,
    x: f32,
    y: f32,
) -> Option<ModConsoleIntent> {
    let layout = ModFxConsoleLayout::compute(width, height);
    if let Some(intent) = hit_test_preset_ab_bar(&layout, x, y) {
        return Some(intent);
    }
    if let Some(intent) = hit_test_color_section(&layout, x, y) {
        return Some(intent);
    }
    if let Some(intent) = hit_test_mod_routing_matrix(&layout, x, y) {
        return Some(intent);
    }
    hit_test_ducking_bar(&layout, x, y)
}

fn push_header(
    cmds: &mut Vec<Draw2dCommand>,
    state: &ModFxRoutingConsoleState,
    layout: &ModFxConsoleLayout,
    colors: &ModFxThemeColors,
) {
    cmds.push(Draw2dCommand::Rect {
        rect: layout.root_rect,
        fill: ModFxThemeColors::draw2d(colors.canvas_bg),
        stroke: ModFxThemeColors::draw2d(colors.canvas_bg),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    let hdr = layout.header_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: hdr,
        radii: [8.0; 4],
        fill: ModFxThemeColors::draw2d(colors.panel_bg),
        stroke: ModFxThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(hdr.origin.x + 14.0, hdr.origin.y + 6.0, 280.0, 18.0),
        COPY_VIEW_TITLE,
        14.0,
        ModFxThemeColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(hdr.origin.x + 14.0, hdr.origin.y + 27.0, 420.0, 14.0),
        COPY_VIEW_SUBTITLE,
        10.0,
        ModFxThemeColors::draw2d(colors.text_secondary),
    ));

    let theme_w = 104.0_f32;
    let theme_badge = Rect::new(
        hdr.origin.x + hdr.size.x - 12.0 - theme_w,
        hdr.origin.y + 12.0,
        theme_w,
        26.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: theme_badge,
        radii: [5.0; 4],
        fill: ModFxThemeColors::draw2d(colors.accent_primary),
        stroke: ModFxThemeColors::draw2d(colors.focus_ring),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            theme_badge.origin.x + 10.0,
            theme_badge.origin.y + 5.0,
            theme_w - 20.0,
            16.0,
        ),
        theme_name_zh(state.theme_id),
        10.5,
        ModFxThemeColors::draw2d(colors.best_readable_text_on(colors.accent_primary)),
    ));

    let summary_w = 248.0_f32;
    let summary_badge = Rect::new(
        theme_badge.origin.x - 10.0 - summary_w,
        hdr.origin.y + 12.0,
        summary_w,
        26.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: summary_badge,
        radii: [5.0; 4],
        fill: ModFxThemeColors::draw2d(colors.card_bg),
        stroke: ModFxThemeColors::draw2d(colors.border_subtle),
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
            state.preset_index,
            state.active_slot_b,
            state.color_mode,
            state.bypassed,
        ),
        10.5,
        ModFxThemeColors::draw2d(colors.text_primary),
    ));
}
