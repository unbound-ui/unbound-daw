use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role, TextStyle};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::harmony_studio_ui::copy::{
    COPY_ACC_CHORD_PADS_CANVAS, COPY_FUNC_BORROWED, COPY_FUNC_DOMINANT, COPY_FUNC_SUBDOMINANT,
    COPY_FUNC_TONIC, COPY_SECTION_CHORD_PADS, format_pad_distance_label,
};
use crate::views::harmony_studio_ui::state::{
    CHORD_PAD_COUNT, HarmonicFunction, HarmonyStudioState,
};
use crate::views::harmony_studio_ui::theme_bridge::HarmonyStudioColors;

pub const CHORD_PAD_GRID_DIM: usize = 4;
pub const MAX_CHORD_PADS_PRIMITIVES: usize = 320;

const fn pads_key(name: &str) -> u64 {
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

pub const KEY_HARMONY_PADS_PANEL: u64 = pads_key("daw_harmony_pads_panel");
pub const KEY_HARMONY_PADS_CANVAS: u64 = pads_key("daw_harmony_pads_canvas");

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChordPadsCanvasMetrics {
    pub width: f32,
    pub height: f32,
    pub padding: f32,
    pub legend_height: f32,
    pub gap: f32,
}

impl ChordPadsCanvasMetrics {
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            width: width.max(360.0),
            height: height.max(320.0),
            padding: 12.0,
            legend_height: 28.0,
            gap: 8.0,
        }
    }

    pub fn pad_rect(&self, index: usize) -> Option<Rect> {
        if index >= CHORD_PAD_COUNT {
            return None;
        }
        let row = index / CHORD_PAD_GRID_DIM;
        let col = index % CHORD_PAD_GRID_DIM;
        let grid_x = self.padding;
        let grid_y = self.padding + self.legend_height + self.gap;
        let grid_w = (self.width - self.padding * 2.0).max(200.0);
        let grid_h = (self.height - grid_y - self.padding).max(200.0);
        let cell_w =
            (grid_w - self.gap * (CHORD_PAD_GRID_DIM as f32 - 1.0)) / CHORD_PAD_GRID_DIM as f32;
        let cell_h =
            (grid_h - self.gap * (CHORD_PAD_GRID_DIM as f32 - 1.0)) / CHORD_PAD_GRID_DIM as f32;
        let x = grid_x + col as f32 * (cell_w + self.gap);
        let y = grid_y + row as f32 * (cell_h + self.gap);
        Some(Rect::new(x, y, cell_w.max(40.0), cell_h.max(40.0)))
    }
}

pub fn hit_test_chord_pad(metrics: ChordPadsCanvasMetrics, pos: Vec2) -> Option<usize> {
    for idx in 0..CHORD_PAD_COUNT {
        if let Some(rect) = metrics.pad_rect(idx) {
            let inside_x = pos.x >= rect.origin.x && pos.x <= rect.origin.x + rect.size.x;
            let inside_y = pos.y >= rect.origin.y && pos.y <= rect.origin.y + rect.size.y;
            if inside_x && inside_y {
                return Some(idx);
            }
        }
    }
    None
}

pub fn build_chord_pads_draw_commands(
    state: &HarmonyStudioState,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    let metrics = ChordPadsCanvasMetrics::new(width, height);
    let colors = HarmonyStudioColors::for_theme(state.theme_id);
    let mut cmds = Vec::with_capacity(192);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, metrics.width, metrics.height),
        radii: [10.0; 4],
        fill: HarmonyStudioColors::draw2d(colors.canvas_bg),
        stroke: HarmonyStudioColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let legend_items = [
        (HarmonicFunction::Tonic, COPY_FUNC_TONIC),
        (HarmonicFunction::Subdominant, COPY_FUNC_SUBDOMINANT),
        (HarmonicFunction::Dominant, COPY_FUNC_DOMINANT),
        (HarmonicFunction::Borrowed, COPY_FUNC_BORROWED),
    ];
    let legend_slot_w = ((metrics.width - metrics.padding * 2.0) / 4.0).max(72.0);
    let legend_y = metrics.padding + 12.0;
    for (idx, (func, label)) in legend_items.into_iter().enumerate() {
        let fc = colors.function_colors(func);
        let lx = metrics.padding + idx as f32 * legend_slot_w;
        cmds.push(Draw2dCommand::Circle {
            center: Vec2::new(lx + 7.0, legend_y),
            radius: 4.5,
            fill: HarmonyStudioColors::draw2d(fc.accent),
            stroke: HarmonyStudioColors::draw2d(colors.canvas_bg),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(lx + 16.0, metrics.padding + 4.0, legend_slot_w - 20.0, 16.0),
            label,
            11.0,
            HarmonyStudioColors::draw2d(colors.text_secondary),
        ));
    }

    for pad in &state.pads {
        let Some(rect) = metrics.pad_rect(pad.index) else {
            continue;
        };
        let is_active = state.active_pad_index == Some(pad.index);
        let is_hovered = state.hovered_pad_index == Some(pad.index);
        let fc = colors.function_colors(pad.function);

        let fill_color = if is_active { fc.active_fill } else { fc.fill };
        let border_color = if is_active {
            colors.focus_ring
        } else if is_hovered {
            colors.border_strong
        } else {
            fc.border
        };
        let stroke_w = if is_active { 2.0 } else { 1.0 };

        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [8.0; 4],
            fill: HarmonyStudioColors::draw2d(fill_color),
            stroke: HarmonyStudioColors::draw2d(border_color),
            stroke_width: stroke_w,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(
                rect.origin.x + 8.0,
                rect.origin.y + 3.0,
                (rect.size.x - 16.0).max(16.0),
                3.5,
            ),
            fill: HarmonyStudioColors::draw2d(fc.accent),
            stroke: HarmonyStudioColors::draw2d(fc.accent),
            stroke_width: 0.0,
            opacity: 1.0,
        });

        let badge_w = (rect.size.x * 0.36).clamp(34.0, 56.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(rect.origin.x + 8.0, rect.origin.y + 11.0, badge_w, 16.0),
            radii: [4.0; 4],
            fill: HarmonyStudioColors::draw2d(fc.badge_bg),
            stroke: HarmonyStudioColors::draw2d(colors.border_subtle),
            stroke_width: 0.75,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 12.0,
                rect.origin.y + 12.0,
                badge_w - 6.0,
                14.0,
            ),
            pad.roman_numeral.clone(),
            10.0,
            HarmonyStudioColors::draw2d(fc.text_primary),
        ));

        let mode_w = 34.0f32.min(rect.size.x * 0.32);
        let mode_x = rect.origin.x + rect.size.x - mode_w - 8.0;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(mode_x, rect.origin.y + 11.0, mode_w, 16.0),
            radii: [4.0; 4],
            fill: HarmonyStudioColors::draw2d(fc.badge_bg),
            stroke: HarmonyStudioColors::draw2d(fc.border),
            stroke_width: 0.75,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(mode_x + 4.0, rect.origin.y + 12.0, mode_w - 6.0, 14.0),
            pad.play_mode.label_zh(),
            9.5,
            HarmonyStudioColors::draw2d(fc.text_secondary),
        ));

        let symbol_y = rect.origin.y + (rect.size.y * 0.34).max(30.0);
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 10.0,
                symbol_y,
                (rect.size.x - 20.0).max(24.0),
                22.0,
            ),
            pad.chord.symbol(),
            17.0,
            HarmonyStudioColors::draw2d(fc.text_primary),
        ));

        let zh_y = symbol_y + 22.0;
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 10.0,
                zh_y,
                (rect.size.x - 20.0).max(24.0),
                14.0,
            ),
            pad.chord.zh_subtitle(),
            10.5,
            HarmonyStudioColors::draw2d(fc.text_secondary),
        ));

        let footer_y = (rect.origin.y + rect.size.y - 18.0).max(zh_y + 14.0);
        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 10.0,
                footer_y,
                (rect.size.x - 20.0).max(24.0),
                14.0,
            ),
            format_pad_distance_label(pad.last_semitone_distance, pad.function.label_zh()),
            9.5,
            HarmonyStudioColors::draw2d(fc.text_secondary),
        ));

        if is_active {
            cmds.push(Draw2dCommand::Circle {
                center: Vec2::new(
                    rect.origin.x + rect.size.x - 12.0,
                    rect.origin.y + rect.size.y - 12.0,
                ),
                radius: 3.5,
                fill: HarmonyStudioColors::draw2d(fc.accent),
                stroke: HarmonyStudioColors::draw2d(colors.focus_ring),
                stroke_width: 1.0,
                opacity: 1.0,
            });
        }
    }

    cmds
}

pub fn build_chord_pads_panel(
    state: &HarmonyStudioState,
    width: f32,
    height: f32,
    view: &mut ViewBuilder<'_>,
) {
    let colors = HarmonyStudioColors::for_theme(state.theme_id);
    let panel_w = width.max(360.0);
    let panel_h = height.max(340.0);
    let canvas_h = (panel_h - 32.0).max(300.0);

    let panel_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(panel_w))
        .height(Dim::px(panel_h))
        .fill_rgba(colors.card_bg.to_rgba_array())
        .gap(6.0);

    view.container(KEY_HARMONY_PADS_PANEL, panel_desc, |panel| {
        panel.text(
            pads_key("daw_harmony_pads_heading"),
            COPY_SECTION_CHORD_PADS,
            TextStyle::sized(14.0),
        );
        let cmds = build_chord_pads_draw_commands(state, panel_w, canvas_h);
        panel.canvas_draw_list(
            KEY_HARMONY_PADS_CANVAS,
            Some(Vec2::new(panel_w, canvas_h)),
            cmds,
        );
        panel.declare_semantic(
            KEY_HARMONY_PADS_CANVAS,
            Role::Group,
            COPY_ACC_CHORD_PADS_CANVAS,
        );
    });
}
