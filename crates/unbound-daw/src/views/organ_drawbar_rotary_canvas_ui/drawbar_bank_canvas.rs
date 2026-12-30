use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::organ_drawbar_rotary_canvas_ui::copy::{
    COPY_DRAWBAR_FOOTAGES, COPY_DRAWBAR_GROUP_BASS, COPY_DRAWBAR_GROUP_FRACTION,
    COPY_DRAWBAR_GROUP_OCTAVE, COPY_DRAWBAR_HARMONICS, COPY_DRAWBAR_PANEL_TITLE,
    COPY_HARMONIC_LEGEND,
};
use crate::views::organ_drawbar_rotary_canvas_ui::state::{
    ORGAN_CANVAS_DRAWBAR_COUNT, OrganCanvasAction, OrganCanvasViewState,
};
use crate::views::organ_drawbar_rotary_canvas_ui::theme_bridge::OrganCanvasColors;

pub const DRAWBAR_PANEL_MAX_PRIMITIVES: usize = 680;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrawbarBankLayout {
    pub panel_rect: Rect,
    pub bars_rect: Rect,
    pub spectrum_rect: Rect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrawbarBankStats {
    pub total_primitives: usize,
    pub drawbar_count: usize,
    pub harmonic_bar_count: usize,
}

impl DrawbarBankLayout {
    #[must_use]
    pub fn compute(panel_rect: Rect) -> Self {
        let pad_x = 18.0_f32;
        let top_header = 34.0_f32;
        let footer_pad = 12.0_f32;
        let inner_w = (panel_rect.size.x - pad_x * 2.0).max(240.0);
        let inner_h = (panel_rect.size.y - top_header - footer_pad).max(120.0);

        let spectrum_h = (inner_h * 0.24).clamp(40.0, 72.0);
        let bars_h = (inner_h - spectrum_h - 10.0).max(70.0);

        let bars_rect = Rect::new(
            panel_rect.origin.x + pad_x,
            panel_rect.origin.y + top_header,
            inner_w,
            bars_h,
        );
        let spectrum_rect = Rect::new(
            panel_rect.origin.x + pad_x,
            bars_rect.origin.y + bars_h + 10.0,
            inner_w,
            spectrum_h,
        );

        Self {
            panel_rect,
            bars_rect,
            spectrum_rect,
        }
    }

    #[must_use]
    pub fn drawbar_slot_rect(&self, index: usize) -> Rect {
        let gap = 8.0_f32;
        let count = ORGAN_CANVAS_DRAWBAR_COUNT as f32;
        let slot_w = ((self.bars_rect.size.x - gap * (count - 1.0)) / count).max(24.0);
        let x = self.bars_rect.origin.x + (index as f32) * (slot_w + gap);
        Rect::new(x, self.bars_rect.origin.y, slot_w, self.bars_rect.size.y)
    }

    #[must_use]
    pub fn track_rect_for_slot(&self, slot: Rect) -> Rect {
        let top_label_h = 22.0_f32;
        let bottom_label_h = 26.0_f32;
        let track_w = (slot.size.x * 0.34).clamp(16.0, 32.0);
        let track_x = slot.origin.x + (slot.size.x - track_w) * 0.5;
        let track_y = slot.origin.y + top_label_h;
        let track_h = (slot.size.y - top_label_h - bottom_label_h).max(40.0);
        Rect::new(track_x, track_y, track_w, track_h)
    }
}

pub fn push_drawbar_bank_panel(
    cmds: &mut Vec<Draw2dCommand>,
    state: &OrganCanvasViewState,
    layout: &DrawbarBankLayout,
    colors: &OrganCanvasColors,
) -> DrawbarBankStats {
    let start_len = cmds.len();
    let pr = layout.panel_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect: pr,
        radii: [8.0; 4],
        fill: OrganCanvasColors::draw2d(colors.panel_bg),
        stroke: OrganCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(pr.origin.x + 14.0, pr.origin.y + 8.0, 260.0, 18.0),
        COPY_DRAWBAR_PANEL_TITLE,
        12.5,
        OrganCanvasColors::draw2d(colors.text_primary),
    ));

    let legend_items = [
        (COPY_DRAWBAR_GROUP_BASS, colors.bass_accent),
        (COPY_DRAWBAR_GROUP_OCTAVE, colors.octave_accent),
        (COPY_DRAWBAR_GROUP_FRACTION, colors.fraction_accent),
        (COPY_HARMONIC_LEGEND, colors.accent_hover),
    ];
    let mut lx = pr.origin.x + pr.size.x - 416.0;
    let ly = pr.origin.y + 10.0;
    for (label, col) in legend_items {
        let clamped_x = lx.max(pr.origin.x + 260.0);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(clamped_x, ly + 2.0, 10.0, 10.0),
            radii: [2.0; 4],
            fill: OrganCanvasColors::draw2d(col),
            stroke: OrganCanvasColors::draw2d_alpha(col, 0),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(clamped_x + 14.0, ly, 82.0, 14.0),
            label,
            9.0,
            OrganCanvasColors::draw2d(colors.text_secondary),
        ));
        lx += 100.0;
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.spectrum_rect,
        radii: [6.0; 4],
        fill: OrganCanvasColors::draw2d(colors.plot_bg),
        stroke: OrganCanvasColors::draw2d(colors.border_subtle),
        stroke_width: 0.9,
        opacity: 1.0,
    });

    let selected = state.selected_drawbar.min(ORGAN_CANVAS_DRAWBAR_COUNT - 1);
    let mut harmonic_bar_count = 0_usize;

    for idx in 0..ORGAN_CANVAS_DRAWBAR_COUNT {
        let slot = layout.drawbar_slot_rect(idx);
        let track = layout.track_rect_for_slot(slot);
        let is_selected = idx == selected;
        let accent = colors.drawbar_accent(idx);
        let group_fill = colors.drawbar_fill(idx);
        let step = state.drawbar_steps[idx].min(8);
        let norm_step = f32::from(step) / 8.0;

        let slot_bg = if is_selected {
            OrganCanvasColors::draw2d_alpha(colors.selection_fill, 200)
        } else {
            OrganCanvasColors::draw2d(colors.card_bg)
        };
        let slot_border = if is_selected {
            OrganCanvasColors::draw2d(colors.focus_ring)
        } else {
            OrganCanvasColors::draw2d(colors.border_subtle)
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: slot,
            radii: [6.0; 4],
            fill: slot_bg,
            stroke: slot_border,
            stroke_width: if is_selected { 1.6 } else { 0.9 },
            opacity: 1.0,
        });

        let step_text = format!("{step}");
        cmds.push(Draw2dCommand::text(
            Rect::new(
                slot.origin.x + 4.0,
                slot.origin.y + 4.0,
                slot.size.x - 8.0,
                15.0,
            ),
            &step_text,
            10.5,
            OrganCanvasColors::draw2d(if is_selected {
                colors.text_primary
            } else {
                colors.text_secondary
            }),
        ));

        cmds.push(Draw2dCommand::RoundedRect {
            rect: track,
            radii: [4.0; 4],
            fill: OrganCanvasColors::draw2d(colors.plot_bg),
            stroke: OrganCanvasColors::draw2d(colors.control_border),
            stroke_width: 0.9,
            opacity: 1.0,
        });

        for tick in 0..=8 {
            let ty = track.origin.y + (tick as f32 / 8.0) * track.size.y;
            let tick_w = if tick % 2 == 0 { 8.0 } else { 5.0 };
            let tick_color = if tick % 4 == 0 {
                OrganCanvasColors::draw2d(colors.grid_major)
            } else {
                OrganCanvasColors::draw2d(colors.grid_minor)
            };
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(track.origin.x - tick_w - 3.0, ty),
                end: Vec2::new(track.origin.x - 3.0, ty),
                color: tick_color,
                width: 1.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(track.origin.x + track.size.x + 3.0, ty),
                end: Vec2::new(track.origin.x + track.size.x + 3.0 + tick_w, ty),
                color: tick_color,
                width: 1.0,
                opacity: 1.0,
            });
        }

        let fill_h = (track.size.y * norm_step).max(0.0);
        if fill_h > 1.0 {
            let fill_rect = Rect::new(
                track.origin.x + 2.0,
                track.origin.y + 2.0,
                (track.size.x - 4.0).max(4.0),
                (fill_h - 2.0).max(2.0),
            );
            cmds.push(Draw2dCommand::RoundedRect {
                rect: fill_rect,
                radii: [3.0; 4],
                fill: OrganCanvasColors::draw2d_alpha(group_fill, 230),
                stroke: OrganCanvasColors::draw2d(accent),
                stroke_width: 0.9,
                opacity: 1.0,
            });
        }

        let cap_h = 14.0_f32;
        let cap_w = (track.size.x + 12.0).min(slot.size.x - 8.0);
        let cap_x = slot.origin.x + (slot.size.x - cap_w) * 0.5;
        let raw_cap_y = track.origin.y + norm_step * track.size.y - cap_h * 0.5;
        let cap_y = raw_cap_y.clamp(
            track.origin.y - 2.0,
            track.origin.y + track.size.y - cap_h + 2.0,
        );
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(cap_x, cap_y, cap_w, cap_h),
            radii: [3.0; 4],
            fill: OrganCanvasColors::draw2d(accent),
            stroke: OrganCanvasColors::draw2d(if is_selected {
                colors.text_primary
            } else {
                colors.border_strong
            }),
            stroke_width: if is_selected { 1.4 } else { 0.9 },
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(cap_x + 4.0, cap_y + cap_h * 0.5),
            end: Vec2::new(cap_x + cap_w - 4.0, cap_y + cap_h * 0.5),
            color: OrganCanvasColors::draw2d(colors.best_readable_text_on(accent)),
            width: 1.2,
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(
                slot.origin.x + 2.0,
                slot.origin.y + slot.size.y - 20.0,
                slot.size.x - 4.0,
                16.0,
            ),
            COPY_DRAWBAR_FOOTAGES[idx],
            9.5,
            OrganCanvasColors::draw2d(colors.text_primary),
        ));

        let energy = if state.harmonic_levels[idx].is_finite() {
            state.harmonic_levels[idx].clamp(0.0, 1.0)
        } else {
            0.0
        };
        let sp = layout.spectrum_rect;
        let bar_pad_x = 8.0_f32;
        let bar_w = (slot.size.x - bar_pad_x * 2.0).max(10.0);
        let bar_x = slot.origin.x + bar_pad_x;
        let usable_h = (sp.size.y - 20.0).max(14.0);
        let bar_h = (usable_h * energy).max(2.0);
        let bar_y = sp.origin.y + sp.size.y - 16.0 - bar_h;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(bar_x, bar_y, bar_w, bar_h),
            radii: [3.0; 4],
            fill: OrganCanvasColors::draw2d_alpha(accent, if is_selected { 255 } else { 200 }),
            stroke: OrganCanvasColors::draw2d(colors.border_strong),
            stroke_width: 0.6,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(bar_x, sp.origin.y + sp.size.y - 14.0, bar_w, 12.0),
            COPY_DRAWBAR_HARMONICS[idx],
            8.5,
            OrganCanvasColors::draw2d(colors.text_secondary),
        ));
        harmonic_bar_count += 1;
    }

    let max_allowed_len = start_len + DRAWBAR_PANEL_MAX_PRIMITIVES;
    if cmds.len() > max_allowed_len {
        cmds.truncate(max_allowed_len);
    }

    DrawbarBankStats {
        total_primitives: cmds.len().saturating_sub(start_len),
        drawbar_count: ORGAN_CANVAS_DRAWBAR_COUNT,
        harmonic_bar_count,
    }
}

fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}

#[must_use]
pub fn hit_test_drawbar_bank(
    layout: &DrawbarBankLayout,
    x: f32,
    y: f32,
) -> Option<OrganCanvasAction> {
    if !rect_contains(layout.bars_rect, x, y) {
        return None;
    }
    for idx in 0..ORGAN_CANVAS_DRAWBAR_COUNT {
        let slot = layout.drawbar_slot_rect(idx);
        if rect_contains(slot, x, y) {
            let track = layout.track_rect_for_slot(slot);
            if y >= track.origin.y && y <= track.origin.y + track.size.y {
                let norm = ((y - track.origin.y) / track.size.y.max(1.0)).clamp(0.0, 1.0);
                let step = (norm * 8.0).round().clamp(0.0, 8.0) as u8;
                return Some(OrganCanvasAction::SetDrawbarStep { index: idx, step });
            }
            return Some(OrganCanvasAction::SelectDrawbar(idx));
        }
    }
    None
}
