pub mod chord_diagram_draw2d;
pub mod copy;
pub mod export_preview_bar;
pub mod guitar_chord_db;
pub mod state;
pub mod symbol_palette;
pub mod theme_map;

#[cfg(test)]
mod tests;

use unbound_app::prelude::{Dim, RawNodeDesc, Role, TextStyle};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::notation_toolbox_ui::chord_diagram_draw2d::{
    render_guitar_chord_diagram, render_piano_chord_diagram,
};
use crate::views::notation_toolbox_ui::copy::{
    COPY_ACC_PANEL_ROOT, COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE,
};
use crate::views::notation_toolbox_ui::export_preview_bar::{
    ExportPreviewBarLayout, render_export_preview_bar,
};
use crate::views::notation_toolbox_ui::state::{
    ChordInstrumentMode, NotationToolboxIntent, NotationToolboxState,
};
use crate::views::notation_toolbox_ui::symbol_palette::{
    SymbolPaletteLayout, render_symbol_palette,
};
use crate::views::notation_toolbox_ui::theme_map::NotationToolboxPalette;

pub const MAX_TOOLBOX_DRAW2D_COMMANDS: usize = 900;

const fn toolbox_key(name: &str) -> u64 {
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

pub const KEY_NOTATION_TOOLBOX_ROOT: u64 = toolbox_key("daw_notation_toolbox_root");
pub const KEY_NOTATION_TOOLBOX_HEADER: u64 = toolbox_key("daw_notation_toolbox_header");
pub const KEY_NOTATION_TOOLBOX_CANVAS: u64 = toolbox_key("daw_notation_toolbox_canvas");

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NotationToolboxViewportMetrics {
    pub width: f32,
    pub height: f32,
    pub guitar_rect: Rect,
    pub piano_rect: Rect,
    pub symbol_palette_rect: Rect,
    pub export_bar_rect: Rect,
}

impl NotationToolboxViewportMetrics {
    #[must_use]
    pub fn from_viewport(width: f32, height: f32, mode: ChordInstrumentMode) -> Self {
        let w = width.max(560.0);
        let h = height.max(420.0);
        let pad = 10.0;
        let gap = 10.0;
        let inner_w = (w - pad * 2.0).max(520.0);
        let export_h = 122.0;
        let top_h = (h - pad * 2.0 - gap - export_h).max(220.0);

        let left_w = (inner_w * 0.44).clamp(220.0, 380.0);
        let right_w = (inner_w - left_w - gap).max(240.0);

        let (guitar_rect, piano_rect) = match mode {
            ChordInstrumentMode::Guitar => (
                Rect::new(pad, pad, left_w, top_h),
                Rect::new(pad, pad, 0.0, 0.0),
            ),
            ChordInstrumentMode::Piano => (
                Rect::new(pad, pad, 0.0, 0.0),
                Rect::new(pad, pad, left_w, top_h),
            ),
            ChordInstrumentMode::Both => {
                let guitar_h = (top_h * 0.56).max(120.0);
                let piano_h = (top_h - guitar_h - gap).max(90.0);
                (
                    Rect::new(pad, pad, left_w, guitar_h),
                    Rect::new(pad, pad + guitar_h + gap, left_w, piano_h),
                )
            }
        };

        let symbol_palette_rect = Rect::new(pad + left_w + gap, pad, right_w, top_h);
        let export_bar_rect = Rect::new(pad, pad + top_h + gap, inner_w, export_h);

        Self {
            width: w,
            height: h,
            guitar_rect,
            piano_rect,
            symbol_palette_rect,
            export_bar_rect,
        }
    }
}

#[derive(Debug, Clone)]
pub struct NotationToolboxFrame {
    pub commands: Vec<Draw2dCommand>,
    pub metrics: NotationToolboxViewportMetrics,
    pub symbol_layout: SymbolPaletteLayout,
    pub export_layout: ExportPreviewBarLayout,
}

#[must_use]
pub fn render_notation_toolbox_frame(
    state: &NotationToolboxState,
    width: f32,
    height: f32,
) -> NotationToolboxFrame {
    let metrics = NotationToolboxViewportMetrics::from_viewport(width, height, state.chord_mode);
    let palette = NotationToolboxPalette::from_theme(state.theme_id);
    let mut cmds = Vec::with_capacity(320);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, metrics.width, metrics.height),
        radii: [10.0; 4],
        fill: NotationToolboxPalette::draw2d(palette.panel_bg),
        stroke: NotationToolboxPalette::draw2d(palette.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    if matches!(
        state.chord_mode,
        ChordInstrumentMode::Guitar | ChordInstrumentMode::Both
    ) {
        let guitar_voicing = state.active_guitar_voicing();
        render_guitar_chord_diagram(&guitar_voicing, &palette, metrics.guitar_rect, &mut cmds);
    }

    if matches!(
        state.chord_mode,
        ChordInstrumentMode::Piano | ChordInstrumentMode::Both
    ) {
        let piano_voicing = state.active_piano_voicing();
        render_piano_chord_diagram(&piano_voicing, &palette, metrics.piano_rect, &mut cmds);
    }

    let symbol_layout =
        render_symbol_palette(state, &palette, metrics.symbol_palette_rect, &mut cmds);
    let export_layout =
        render_export_preview_bar(state, &palette, metrics.export_bar_rect, &mut cmds);

    if cmds.len() > MAX_TOOLBOX_DRAW2D_COMMANDS {
        cmds.truncate(MAX_TOOLBOX_DRAW2D_COMMANDS);
    }

    NotationToolboxFrame {
        commands: cmds,
        metrics,
        symbol_layout,
        export_layout,
    }
}

#[must_use]
fn rect_contains(rect: Rect, point: Vec2) -> bool {
    point.x >= rect.origin.x
        && point.x <= rect.origin.x + rect.size.x
        && point.y >= rect.origin.y
        && point.y <= rect.origin.y + rect.size.y
}

pub fn handle_toolbox_click(
    state: &mut NotationToolboxState,
    frame: &NotationToolboxFrame,
    point: Vec2,
) -> Option<NotationToolboxIntent> {
    for tab in &frame.symbol_layout.tabs {
        if rect_contains(tab.rect, point) {
            state.set_symbol_category(tab.category);
            return None;
        }
    }
    for cell in &frame.symbol_layout.cells {
        if rect_contains(cell.rect, point) {
            return state.click_symbol(cell.symbol_id);
        }
    }
    for tpl in &frame.export_layout.template_targets {
        if rect_contains(tpl.rect, point) {
            return Some(state.set_export_template(tpl.template));
        }
    }
    for paper in &frame.export_layout.paper_targets {
        if rect_contains(paper.rect, point) {
            return Some(state.set_export_page_size(paper.page_size));
        }
    }
    for page in &frame.export_layout.page_targets {
        if rect_contains(page.rect, point) {
            return Some(state.select_preview_page(page.page_number));
        }
    }
    if rect_contains(frame.export_layout.export_button_rect, point) {
        return Some(state.request_svg_export());
    }
    None
}

pub fn handle_toolbox_hover(
    state: &mut NotationToolboxState,
    frame: &NotationToolboxFrame,
    point: Vec2,
) {
    let hovered = frame
        .symbol_layout
        .cells
        .iter()
        .find(|cell| rect_contains(cell.rect, point))
        .map(|cell| cell.symbol_id);
    state.set_hovered_symbol(hovered);
}

pub fn build_notation_toolbox_panel(
    state: &NotationToolboxState,
    width: f32,
    height: f32,
    view: &mut ViewBuilder<'_>,
) {
    let palette = NotationToolboxPalette::from_theme(state.theme_id);
    let panel_w = width.max(560.0);
    let panel_h = height.max(460.0);
    let canvas_h = (panel_h - 46.0).max(400.0);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(panel_w))
        .height(Dim::px(panel_h))
        .fill_rgba(palette.panel_bg.to_rgba_array())
        .padding(Edges::ltrb(8.0, 6.0, 8.0, 6.0))
        .gap(6.0);

    view.container(KEY_NOTATION_TOOLBOX_ROOT, root_desc, |root| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill_rgba(palette.card_bg.to_rgba_array())
            .padding(Edges::ltrb(10.0, 5.0, 10.0, 5.0))
            .gap(10.0);
        root.container(KEY_NOTATION_TOOLBOX_HEADER, header_desc, |header| {
            header.text(
                toolbox_key("daw_notation_toolbox_title"),
                COPY_PANEL_TITLE,
                TextStyle::sized(14.0),
            );
            header.text(
                toolbox_key("daw_notation_toolbox_subtitle"),
                COPY_PANEL_SUBTITLE,
                TextStyle::sized(11.0),
            );
        });

        let frame = render_notation_toolbox_frame(state, panel_w - 16.0, canvas_h);
        root.canvas_draw_list(
            KEY_NOTATION_TOOLBOX_CANVAS,
            Some(Vec2::new(panel_w - 16.0, canvas_h)),
            frame.commands,
        );
        root.declare_semantic(KEY_NOTATION_TOOLBOX_ROOT, Role::Group, COPY_ACC_PANEL_ROOT);
    });
}
