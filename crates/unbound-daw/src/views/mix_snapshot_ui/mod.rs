pub mod copy;

#[cfg(test)]
mod tests;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::mix_snapshot_ui::copy::{
    COPY_ACTIVE_BADGE, COPY_DIFF_TITLE, COPY_EMPTY_SLOT, COPY_GRID_TITLE, COPY_MODIFIED_BADGE,
    COPY_MORPH_TITLE, COPY_SOURCE_LABEL, COPY_TARGET_BADGE, COPY_TARGET_LABEL, COPY_VIEW_SUBTITLE,
    COPY_VIEW_TITLE, format_diff_count_zh, format_diff_param_zh, format_morph_percent_zh,
    format_slot_label_zh, theme_name_zh,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub const SNAPSHOT_COLS: usize = 4;
pub const SNAPSHOT_ROWS: usize = 2;
pub const SNAPSHOT_COUNT: usize = SNAPSHOT_COLS * SNAPSHOT_ROWS;
pub const DIFF_PARAM_COUNT: usize = 6;
pub const MIX_SNAPSHOT_PRIMITIVE_BUDGET: usize = 512;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SnapshotSlot {
    pub occupied: bool,
    pub diff_count: u16,
    pub param_diffs: [f32; DIFF_PARAM_COUNT],
}

impl Default for SnapshotSlot {
    fn default() -> Self {
        Self {
            occupied: false,
            diff_count: 0,
            param_diffs: [0.0; DIFF_PARAM_COUNT],
        }
    }
}

impl SnapshotSlot {
    #[must_use]
    pub fn sanitized(self) -> Self {
        let mut diffs = [0.0_f32; DIFF_PARAM_COUNT];
        let mut idx = 0usize;
        while idx < DIFF_PARAM_COUNT {
            let value = self.param_diffs[idx];
            diffs[idx] = if value.is_finite() {
                value.clamp(0.0, 1.0)
            } else {
                0.0
            };
            idx += 1;
        }
        Self {
            occupied: self.occupied,
            diff_count: self.diff_count,
            param_diffs: diffs,
        }
    }

    #[must_use]
    pub fn has_diff(self) -> bool {
        if self.diff_count > 0 {
            return true;
        }
        let mut idx = 0usize;
        while idx < DIFF_PARAM_COUNT {
            let value = self.param_diffs[idx];
            if value.is_finite() && value > 0.01 {
                return true;
            }
            idx += 1;
        }
        false
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MixSnapshotPanelState {
    pub theme_id: DawThemeId,
    pub active_slot: usize,
    pub target_slot: usize,
    pub morph: f32,
    pub slots: [SnapshotSlot; SNAPSHOT_COUNT],
}

impl Default for MixSnapshotPanelState {
    fn default() -> Self {
        let mut slots = [SnapshotSlot::default(); SNAPSHOT_COUNT];
        slots[0] = SnapshotSlot {
            occupied: true,
            diff_count: 0,
            param_diffs: [0.0; DIFF_PARAM_COUNT],
        };
        slots[1] = SnapshotSlot {
            occupied: true,
            diff_count: 2,
            param_diffs: [0.35, 0.15, 0.0, 0.0, 0.25, 0.10],
        };
        slots[2] = SnapshotSlot {
            occupied: true,
            diff_count: 4,
            param_diffs: [0.82, 0.48, 0.20, 0.0, 0.65, 0.55],
        };
        slots[3] = SnapshotSlot {
            occupied: true,
            diff_count: 3,
            param_diffs: [0.50, 0.30, 0.0, 0.12, 0.40, 0.68],
        };
        slots[4] = SnapshotSlot {
            occupied: true,
            diff_count: 1,
            param_diffs: [0.22, 0.08, 0.0, 0.0, 0.18, 0.05],
        };
        Self {
            theme_id: DawThemeId::Dark,
            active_slot: 0,
            target_slot: 2,
            morph: 0.35,
            slots,
        }
    }
}

impl MixSnapshotPanelState {
    #[must_use]
    pub fn sanitized(&self) -> Self {
        let mut clean_slots = [SnapshotSlot::default(); SNAPSHOT_COUNT];
        let mut idx = 0usize;
        while idx < SNAPSHOT_COUNT {
            clean_slots[idx] = self.slots[idx].sanitized();
            idx += 1;
        }
        let clean_morph = if self.morph.is_finite() {
            self.morph.clamp(0.0, 1.0)
        } else {
            0.0
        };
        Self {
            theme_id: self.theme_id,
            active_slot: self.active_slot % SNAPSHOT_COUNT,
            target_slot: self.target_slot % SNAPSHOT_COUNT,
            morph: clean_morph,
            slots: clean_slots,
        }
    }

    pub fn select_active(&mut self, slot: usize) {
        if slot < SNAPSHOT_COUNT {
            self.active_slot = slot;
        }
    }

    pub fn select_target(&mut self, slot: usize) {
        if slot < SNAPSHOT_COUNT {
            self.target_slot = slot;
        }
    }

    pub fn set_morph(&mut self, norm: f32) {
        self.morph = if norm.is_finite() {
            norm.clamp(0.0, 1.0)
        } else {
            0.0
        };
    }

    #[must_use]
    pub fn total_diff_count(&self) -> usize {
        let mut total = 0usize;
        let mut idx = 0usize;
        while idx < SNAPSHOT_COUNT {
            total = total.saturating_add(self.slots[idx].diff_count as usize);
            idx += 1;
        }
        total
    }

    #[must_use]
    pub fn slot_has_diff(&self, slot: usize) -> bool {
        if slot >= SNAPSHOT_COUNT {
            return false;
        }
        self.slots[slot].has_diff()
    }

    #[must_use]
    pub fn blended_diff(&self, param_index: usize) -> f32 {
        if param_index >= DIFF_PARAM_COUNT {
            return 0.0;
        }
        let clean = self.sanitized();
        let src = clean.slots[clean.active_slot].param_diffs[param_index];
        let dst = clean.slots[clean.target_slot].param_diffs[param_index];
        (src + (dst - src) * clean.morph).clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MixSnapshotColors {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub overlay_bg: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub text_disabled: Rgba8,
    pub text_on_accent: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
    pub border_control: Rgba8,
    pub focus_ring: Rgba8,
    pub accent_primary: Rgba8,
    pub accent_soft: Rgba8,
    pub selection_fill: Rgba8,
    pub selection_border: Rgba8,
    pub status_success: Rgba8,
    pub status_warning: Rgba8,
    pub status_diff: Rgba8,
    pub status_diff_soft: Rgba8,
    pub meter_track_bg: Rgba8,
    pub meter_green: Rgba8,
    pub meter_yellow: Rgba8,
    pub meter_red: Rgba8,
}

impl MixSnapshotColors {
    #[must_use]
    pub fn from_tokens(tokens: &StudioThemeTokens) -> Self {
        Self {
            theme_id: tokens.id,
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            overlay_bg: tokens.surface.overlay,
            text_primary: tokens.text.primary,
            text_secondary: tokens.text.secondary,
            text_disabled: tokens.text.disabled,
            text_on_accent: tokens.text.on_accent,
            border_subtle: tokens.border.subtle,
            border_strong: tokens.border.strong,
            border_control: tokens.border.control_border,
            focus_ring: tokens.border.focus_ring,
            accent_primary: tokens.accent.primary,
            accent_soft: tokens.accent.soft,
            selection_fill: tokens.accent.selection_fill,
            selection_border: tokens.accent.selection_border,
            status_success: tokens.status.success,
            status_warning: tokens.status.warning,
            status_diff: tokens.status.collab_diff,
            status_diff_soft: tokens.status.collab_diff_soft,
            meter_track_bg: tokens.acoustic_meter.track_bg,
            meter_green: tokens.acoustic_meter.green,
            meter_yellow: tokens.acoustic_meter.yellow,
            meter_red: tokens.acoustic_meter.red,
        }
    }

    #[must_use]
    pub fn for_theme(theme_id: DawThemeId) -> Self {
        Self::from_tokens(StudioThemeTokens::for_theme(theme_id))
    }

    #[must_use]
    pub const fn draw2d(color: Rgba8) -> Draw2dColor {
        color.to_draw2d()
    }

    #[must_use]
    pub const fn draw2d_alpha(color: Rgba8, alpha: u8) -> Draw2dColor {
        color.with_alpha(alpha).to_draw2d()
    }

    #[must_use]
    pub fn best_readable_text_on(&self, bg: Rgba8) -> Rgba8 {
        let candidates = [
            self.text_primary,
            self.text_on_accent,
            self.canvas_bg,
            self.panel_bg,
        ];
        let mut best = candidates[0];
        let mut best_ratio = contrast_ratio(best, bg);
        let mut idx = 1usize;
        while idx < candidates.len() {
            let ratio = contrast_ratio(candidates[idx], bg);
            if ratio > best_ratio {
                best = candidates[idx];
                best_ratio = ratio;
            }
            idx += 1;
        }
        best
    }

    #[must_use]
    pub fn diff_severity_color(&self, norm: f32) -> Rgba8 {
        let safe = if norm.is_finite() {
            norm.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if safe < 0.25 {
            self.meter_green
        } else if safe < 0.65 {
            self.meter_yellow
        } else {
            self.meter_red
        }
    }

    #[must_use]
    pub fn audit_contrast(&self) -> bool {
        let body_min = self.theme_id.min_body_contrast_ratio();
        contrast_ratio(self.text_primary, self.panel_bg) >= body_min
            && contrast_ratio(self.text_primary, self.card_bg) >= body_min
            && contrast_ratio(self.text_primary, self.canvas_bg) >= body_min
            && contrast_ratio(
                self.best_readable_text_on(self.accent_primary),
                self.accent_primary,
            ) >= body_min
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MixSnapshotHit {
    SnapshotSlot(usize),
    MorphThumb,
    MorphTrack { norm: f32 },
    DiffIndicator(usize),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MixSnapshotLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub grid_rect: Rect,
    pub slot_rects: [Rect; SNAPSHOT_COUNT],
    pub morph_panel_rect: Rect,
    pub morph_track_rect: Rect,
    pub morph_thumb_rect: Rect,
    pub diff_panel_rect: Rect,
    pub diff_bar_rects: [Rect; DIFF_PARAM_COUNT],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MixSnapshotRenderReport {
    pub chrome_primitives: usize,
    pub grid_primitives: usize,
    pub morph_primitives: usize,
    pub diff_primitives: usize,
    pub total_primitives: usize,
}

#[must_use]
fn safe_dim(v: f32) -> f32 {
    if v.is_finite() { v.max(0.0) } else { 0.0 }
}

#[must_use]
fn safe_origin(v: f32) -> f32 {
    if v.is_finite() { v } else { 0.0 }
}

#[must_use]
fn rect_contains(rect: Rect, point: Vec2) -> bool {
    if rect.size.x <= 0.0 || rect.size.y <= 0.0 {
        return false;
    }
    point.x >= rect.origin.x
        && point.x <= rect.origin.x + rect.size.x
        && point.y >= rect.origin.y
        && point.y <= rect.origin.y + rect.size.y
}

impl MixSnapshotLayout {
    #[must_use]
    pub fn compute(bounds: Rect, state: &MixSnapshotPanelState) -> Self {
        let ox = safe_origin(bounds.origin.x);
        let oy = safe_origin(bounds.origin.y);
        let w = safe_dim(bounds.size.x);
        let h = safe_dim(bounds.size.y);
        let root_rect = Rect::new(ox, oy, w, h);
        if w <= 0.0 || h <= 0.0 {
            let empty = Rect::new(ox, oy, 0.0, 0.0);
            return Self {
                root_rect,
                header_rect: empty,
                grid_rect: empty,
                slot_rects: [empty; SNAPSHOT_COUNT],
                morph_panel_rect: empty,
                morph_track_rect: empty,
                morph_thumb_rect: empty,
                diff_panel_rect: empty,
                diff_bar_rects: [empty; DIFF_PARAM_COUNT],
            };
        }

        let pad = (w.min(h) * 0.02).clamp(0.0, 12.0);
        let gap = (w.min(h) * 0.016).clamp(0.0, 10.0);
        let header_h = if h >= 200.0 {
            (h * 0.11).clamp(26.0, 46.0)
        } else {
            (h * 0.18).clamp(0.0, 24.0)
        };
        let header_rect = Rect::new(ox + pad, oy + pad, (w - pad * 2.0).max(0.0), header_h);

        let body_y = oy + pad + header_h + gap;
        let body_w = (w - pad * 2.0).max(0.0);
        let body_h = (oy + h - pad - body_y).max(0.0);

        let grid_h = ((body_h - gap * 2.0).max(0.0) * 0.44).round();
        let morph_h = ((body_h - gap * 2.0).max(0.0) * 0.24).round();
        let diff_h = (body_h - gap * 2.0 - grid_h - morph_h).max(0.0);

        let grid_rect = Rect::new(ox + pad, body_y, body_w, grid_h);
        let morph_y = body_y + grid_h + gap;
        let morph_panel_rect = Rect::new(ox + pad, morph_y, body_w, morph_h);
        let diff_y = morph_y + morph_h + gap;
        let diff_panel_rect = Rect::new(ox + pad, diff_y, body_w, diff_h);

        let inner_pad = 10.0_f32.min(body_w * 0.04);
        let grid_title_h = 20.0_f32.min(grid_h * 0.28);
        let cell_gap = 8.0_f32.min(body_w * 0.02);
        let cells_x = grid_rect.origin.x + inner_pad;
        let cells_y = grid_rect.origin.y + grid_title_h + 4.0;
        let cells_w = (grid_rect.size.x - inner_pad * 2.0).max(0.0);
        let cells_h = (grid_rect.size.y - grid_title_h - inner_pad).max(0.0);
        let cell_w = ((cells_w - cell_gap * (SNAPSHOT_COLS as f32 - 1.0)) / SNAPSHOT_COLS as f32)
            .max(0.0);
        let cell_h = ((cells_h - cell_gap * (SNAPSHOT_ROWS as f32 - 1.0)) / SNAPSHOT_ROWS as f32)
            .max(0.0);

        let mut slot_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); SNAPSHOT_COUNT];
        let mut idx = 0usize;
        while idx < SNAPSHOT_COUNT {
            let col = idx % SNAPSHOT_COLS;
            let row = idx / SNAPSHOT_COLS;
            slot_rects[idx] = Rect::new(
                cells_x + col as f32 * (cell_w + cell_gap),
                cells_y + row as f32 * (cell_h + cell_gap),
                cell_w,
                cell_h,
            );
            idx += 1;
        }

        let track_w = (morph_panel_rect.size.x - inner_pad * 2.0).max(0.0);
        let track_x = morph_panel_rect.origin.x + inner_pad;
        let (morph_track_rect, morph_thumb_rect) =
            if track_w <= 0.0 || morph_panel_rect.size.y <= 0.0 {
                let empty = Rect::new(track_x, morph_panel_rect.origin.y, 0.0, 0.0);
                (empty, empty)
            } else {
                let track_h = 10.0_f32.min(morph_panel_rect.size.y * 0.3).max(4.0);
                let track_y =
                    morph_panel_rect.origin.y + (morph_panel_rect.size.y - track_h) * 0.62;
                let track_rect = Rect::new(track_x, track_y, track_w, track_h);
                let clean_morph = if state.morph.is_finite() {
                    state.morph.clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let thumb_w = 18.0_f32.min(track_w);
                let thumb_h = (track_h + 12.0).min(morph_panel_rect.size.y);
                let travel = (track_w - thumb_w).max(0.0);
                let thumb_x = track_x + travel * clean_morph;
                let thumb_y = track_y + (track_h - thumb_h) * 0.5;
                (track_rect, Rect::new(thumb_x, thumb_y, thumb_w, thumb_h))
            };

        let diff_title_h = 20.0_f32.min(diff_panel_rect.size.y * 0.3);
        let diff_inner_x = diff_panel_rect.origin.x + inner_pad;
        let diff_inner_y = diff_panel_rect.origin.y + diff_title_h + 4.0;
        let diff_inner_w = (diff_panel_rect.size.x - inner_pad * 2.0).max(0.0);
        let diff_inner_h = (diff_panel_rect.size.y - diff_title_h - inner_pad).max(0.0);
        let row_gap = 4.0_f32.min(diff_inner_h * 0.08);
        let row_h = ((diff_inner_h - row_gap * (DIFF_PARAM_COUNT as f32 - 1.0))
            / DIFF_PARAM_COUNT as f32)
            .max(0.0);

        let mut diff_bar_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); DIFF_PARAM_COUNT];
        let mut p = 0usize;
        while p < DIFF_PARAM_COUNT {
            diff_bar_rects[p] = Rect::new(
                diff_inner_x,
                diff_inner_y + p as f32 * (row_h + row_gap),
                diff_inner_w,
                row_h,
            );
            p += 1;
        }

        Self {
            root_rect,
            header_rect,
            grid_rect,
            slot_rects,
            morph_panel_rect,
            morph_track_rect,
            morph_thumb_rect,
            diff_panel_rect,
            diff_bar_rects,
        }
    }
}

fn push_chrome(
    draw: &mut Vec<Draw2dCommand>,
    layout: &MixSnapshotLayout,
    theme: DawThemeId,
    colors: &MixSnapshotColors,
) -> usize {
    let start_len = draw.len();
    let root = layout.root_rect;
    let hr = layout.header_rect;
    if root.size.x <= 1.0 || root.size.y <= 1.0 {
        return 0;
    }

    draw.push(Draw2dCommand::Rect {
        rect: root,
        fill: MixSnapshotColors::draw2d(colors.canvas_bg),
        stroke: MixSnapshotColors::draw2d_alpha(colors.canvas_bg, 0),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    if hr.size.x >= 40.0 && hr.size.y >= 12.0 {
        draw.push(Draw2dCommand::RoundedRect {
            rect: hr,
            radii: [7.0; 4],
            fill: MixSnapshotColors::draw2d(colors.panel_bg),
            stroke: MixSnapshotColors::draw2d(colors.border_strong),
            stroke_width: 1.0,
            opacity: 1.0,
        });

        draw.push(Draw2dCommand::text(
            Rect::new(
                hr.origin.x + 10.0,
                hr.origin.y + 4.0,
                (hr.size.x - 120.0).max(20.0),
                (hr.size.y * 0.5).max(10.0),
            ),
            COPY_VIEW_TITLE,
            (hr.size.y * 0.34).clamp(9.0, 14.0),
            MixSnapshotColors::draw2d(colors.text_primary),
        ));

        if hr.size.y >= 32.0 && hr.size.x >= 260.0 {
            draw.push(Draw2dCommand::text(
                Rect::new(
                    hr.origin.x + 10.0,
                    hr.origin.y + hr.size.y * 0.54,
                    (hr.size.x - 130.0).max(40.0),
                    (hr.size.y * 0.4).max(10.0),
                ),
                COPY_VIEW_SUBTITLE,
                9.5,
                MixSnapshotColors::draw2d(colors.text_secondary),
            ));
        }

        if hr.size.x >= 180.0 {
            let pill_w = 88.0_f32.min(hr.size.x * 0.32);
            let pill_h = (hr.size.y * 0.62).clamp(14.0, 24.0);
            let pill = Rect::new(
                hr.origin.x + hr.size.x - pill_w - 10.0,
                hr.origin.y + (hr.size.y - pill_h) * 0.5,
                pill_w,
                pill_h,
            );
            let pill_fg = colors.best_readable_text_on(colors.accent_primary);
            draw.push(Draw2dCommand::RoundedRect {
                rect: pill,
                radii: [5.0; 4],
                fill: MixSnapshotColors::draw2d(colors.accent_primary),
                stroke: MixSnapshotColors::draw2d(colors.focus_ring),
                stroke_width: 0.9,
                opacity: 1.0,
            });
            draw.push(Draw2dCommand::text(
                Rect::new(
                    pill.origin.x + 6.0,
                    pill.origin.y + 3.0,
                    (pill_w - 12.0).max(8.0),
                    (pill_h - 6.0).max(8.0),
                ),
                theme_name_zh(theme),
                9.5,
                MixSnapshotColors::draw2d(pill_fg),
            ));
        }
    }

    draw.len().saturating_sub(start_len)
}

fn push_snapshot_grid(
    draw: &mut Vec<Draw2dCommand>,
    layout: &MixSnapshotLayout,
    state: &MixSnapshotPanelState,
    colors: &MixSnapshotColors,
) -> usize {
    let start_len = draw.len();
    let gr = layout.grid_rect;
    if gr.size.x <= 8.0 || gr.size.y <= 8.0 {
        return 0;
    }

    draw.push(Draw2dCommand::RoundedRect {
        rect: gr,
        radii: [8.0; 4],
        fill: MixSnapshotColors::draw2d(colors.panel_bg),
        stroke: MixSnapshotColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    draw.push(Draw2dCommand::text(
        Rect::new(gr.origin.x + 10.0, gr.origin.y + 5.0, 120.0, 16.0),
        COPY_GRID_TITLE,
        11.0,
        MixSnapshotColors::draw2d(colors.text_primary),
    ));

    let summary = format_diff_count_zh(state.total_diff_count());
    draw.push(Draw2dCommand::text(
        Rect::new(
            gr.origin.x + gr.size.x - 104.0,
            gr.origin.y + 6.0,
            94.0,
            14.0,
        ),
        &summary,
        9.5,
        MixSnapshotColors::draw2d(colors.text_secondary),
    ));

    let mut idx = 0usize;
    while idx < SNAPSHOT_COUNT {
        let slot_rect = layout.slot_rects[idx];
        if slot_rect.size.x > 6.0 && slot_rect.size.y > 6.0 {
            let slot = state.slots[idx];
            let is_active = idx == state.active_slot;
            let is_target = idx == state.target_slot;
            let has_diff = slot.has_diff();

            let fill = if is_active {
                colors.selection_fill
            } else if is_target {
                colors.accent_soft
            } else if has_diff {
                colors.status_diff_soft
            } else {
                colors.card_bg
            };

            let stroke = if is_active {
                colors.selection_border
            } else if is_target {
                colors.accent_primary
            } else if has_diff {
                colors.status_diff
            } else {
                colors.border_subtle
            };

            let stroke_w = if is_active || is_target { 1.8 } else { 1.0 };

            draw.push(Draw2dCommand::RoundedRect {
                rect: slot_rect,
                radii: [6.0; 4],
                fill: MixSnapshotColors::draw2d(fill),
                stroke: MixSnapshotColors::draw2d(stroke),
                stroke_width: stroke_w,
                opacity: if slot.occupied || is_active || is_target {
                    1.0
                } else {
                    0.75
                },
            });

            let label = if slot.occupied {
                format_slot_label_zh(idx)
            } else {
                COPY_EMPTY_SLOT
            };
            let label_color = if slot.occupied {
                colors.text_primary
            } else {
                colors.text_disabled
            };

            draw.push(Draw2dCommand::text(
                Rect::new(
                    slot_rect.origin.x + 8.0,
                    slot_rect.origin.y + 6.0,
                    (slot_rect.size.x - 24.0).max(12.0),
                    16.0,
                ),
                label,
                10.5,
                MixSnapshotColors::draw2d(label_color),
            ));

            let badge = if is_active {
                Some((COPY_ACTIVE_BADGE, colors.accent_primary))
            } else if is_target {
                Some((COPY_TARGET_BADGE, colors.status_warning))
            } else if has_diff {
                Some((COPY_MODIFIED_BADGE, colors.status_diff))
            } else {
                None
            };

            if let Some((badge_text, badge_color)) = badge {
                if slot_rect.size.y >= 34.0 {
                    draw.push(Draw2dCommand::text(
                        Rect::new(
                            slot_rect.origin.x + 8.0,
                            slot_rect.origin.y + slot_rect.size.y - 18.0,
                            (slot_rect.size.x - 16.0).max(12.0),
                            13.0,
                        ),
                        badge_text,
                        9.0,
                        MixSnapshotColors::draw2d(badge_color),
                    ));
                }
            }

            if has_diff {
                draw.push(Draw2dCommand::Circle {
                    center: Vec2::new(
                        slot_rect.origin.x + slot_rect.size.x - 10.0,
                        slot_rect.origin.y + 10.0,
                    ),
                    radius: 4.0,
                    fill: MixSnapshotColors::draw2d(colors.status_diff),
                    stroke: MixSnapshotColors::draw2d(colors.card_bg),
                    stroke_width: 1.0,
                    opacity: 1.0,
                });
            }
        }
        idx += 1;
    }

    draw.len().saturating_sub(start_len)
}

fn push_morph_slider(
    draw: &mut Vec<Draw2dCommand>,
    layout: &MixSnapshotLayout,
    state: &MixSnapshotPanelState,
    colors: &MixSnapshotColors,
) -> usize {
    let start_len = draw.len();
    let mr = layout.morph_panel_rect;
    let tr = layout.morph_track_rect;
    let thumb = layout.morph_thumb_rect;
    if mr.size.x <= 8.0 || mr.size.y <= 8.0 {
        return 0;
    }

    draw.push(Draw2dCommand::RoundedRect {
        rect: mr,
        radii: [8.0; 4],
        fill: MixSnapshotColors::draw2d(colors.panel_bg),
        stroke: MixSnapshotColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    draw.push(Draw2dCommand::text(
        Rect::new(mr.origin.x + 10.0, mr.origin.y + 5.0, 90.0, 16.0),
        COPY_MORPH_TITLE,
        11.0,
        MixSnapshotColors::draw2d(colors.text_primary),
    ));

    let src_text = format!("{}：{}", COPY_SOURCE_LABEL, format_slot_label_zh(state.active_slot));
    let dst_text = format!("{}：{}", COPY_TARGET_LABEL, format_slot_label_zh(state.target_slot));
    let pct_text = format_morph_percent_zh(state.morph);

    draw.push(Draw2dCommand::text(
        Rect::new(tr.origin.x, mr.origin.y + 22.0, 120.0, 14.0),
        &src_text,
        9.5,
        MixSnapshotColors::draw2d(colors.text_secondary),
    ));

    draw.push(Draw2dCommand::text(
        Rect::new(
            tr.origin.x + (tr.size.x * 0.5 - 24.0).max(0.0),
            mr.origin.y + 5.0,
            48.0,
            16.0,
        ),
        &pct_text,
        11.0,
        MixSnapshotColors::draw2d(colors.accent_primary),
    ));

    draw.push(Draw2dCommand::text(
        Rect::new(
            tr.origin.x + (tr.size.x - 120.0).max(0.0),
            mr.origin.y + 22.0,
            120.0,
            14.0,
        ),
        &dst_text,
        9.5,
        MixSnapshotColors::draw2d(colors.text_secondary),
    ));

    draw.push(Draw2dCommand::RoundedRect {
        rect: tr,
        radii: [tr.size.y * 0.5; 4],
        fill: MixSnapshotColors::draw2d(colors.meter_track_bg),
        stroke: MixSnapshotColors::draw2d(colors.border_control),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let active_w = (tr.size.x * state.morph.clamp(0.0, 1.0)).max(0.0);
    if active_w > 1.0 {
        draw.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(tr.origin.x, tr.origin.y, active_w, tr.size.y),
            radii: [tr.size.y * 0.5; 4],
            fill: MixSnapshotColors::draw2d(colors.accent_primary),
            stroke: MixSnapshotColors::draw2d_alpha(colors.accent_primary, 0),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    draw.push(Draw2dCommand::RoundedRect {
        rect: thumb,
        radii: [5.0; 4],
        fill: MixSnapshotColors::draw2d(colors.text_on_accent),
        stroke: MixSnapshotColors::draw2d(colors.focus_ring),
        stroke_width: 1.6,
        opacity: 1.0,
    });

    draw.len().saturating_sub(start_len)
}

fn push_diff_panel(
    draw: &mut Vec<Draw2dCommand>,
    layout: &MixSnapshotLayout,
    state: &MixSnapshotPanelState,
    colors: &MixSnapshotColors,
) -> usize {
    let start_len = draw.len();
    let dr = layout.diff_panel_rect;
    if dr.size.x <= 8.0 || dr.size.y <= 8.0 {
        return 0;
    }

    draw.push(Draw2dCommand::RoundedRect {
        rect: dr,
        radii: [8.0; 4],
        fill: MixSnapshotColors::draw2d(colors.panel_bg),
        stroke: MixSnapshotColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    draw.push(Draw2dCommand::text(
        Rect::new(dr.origin.x + 10.0, dr.origin.y + 5.0, 140.0, 16.0),
        COPY_DIFF_TITLE,
        11.0,
        MixSnapshotColors::draw2d(colors.text_primary),
    ));

    let mut p = 0usize;
    while p < DIFF_PARAM_COUNT {
        let row = layout.diff_bar_rects[p];
        if row.size.x > 16.0 && row.size.y > 4.0 {
            let label_w = 54.0_f32.min(row.size.x * 0.3);
            let value = state.blended_diff(p);
            let bar_x = row.origin.x + label_w + 6.0;
            let bar_w = (row.size.x - label_w - 6.0).max(0.0);
            let bar_h = (row.size.y * 0.6).clamp(3.0, 10.0);
            let bar_y = row.origin.y + (row.size.y - bar_h) * 0.5;
            let fill_color = colors.diff_severity_color(value);

            draw.push(Draw2dCommand::text(
                Rect::new(row.origin.x, row.origin.y, label_w, row.size.y),
                format_diff_param_zh(p),
                9.5,
                MixSnapshotColors::draw2d(colors.text_secondary),
            ));

            draw.push(Draw2dCommand::RoundedRect {
                rect: Rect::new(bar_x, bar_y, bar_w, bar_h),
                radii: [bar_h * 0.5; 4],
                fill: MixSnapshotColors::draw2d(colors.meter_track_bg),
                stroke: MixSnapshotColors::draw2d(colors.border_subtle),
                stroke_width: 0.7,
                opacity: 1.0,
            });

            let fill_w = (bar_w * value).max(0.0);
            if fill_w > 1.0 {
                draw.push(Draw2dCommand::RoundedRect {
                    rect: Rect::new(bar_x, bar_y, fill_w, bar_h),
                    radii: [bar_h * 0.5; 4],
                    fill: MixSnapshotColors::draw2d(fill_color),
                    stroke: MixSnapshotColors::draw2d_alpha(fill_color, 0),
                    stroke_width: 0.0,
                    opacity: 1.0,
                });
            }

            if value > 0.05 {
                draw.push(Draw2dCommand::Line {
                    start: Vec2::new(bar_x + fill_w, bar_y - 1.0),
                    end: Vec2::new(bar_x + fill_w, bar_y + bar_h + 1.0),
                    color: MixSnapshotColors::draw2d(colors.status_diff),
                    width: 1.5,
                    opacity: 1.0,
                });
            }
        }
        p += 1;
    }

    draw.len().saturating_sub(start_len)
}

#[must_use]
pub fn render_mix_snapshot_panel(
    draw: &mut Vec<Draw2dCommand>,
    bounds: Rect,
    state: &MixSnapshotPanelState,
    theme: DawThemeId,
) -> MixSnapshotRenderReport {
    let base_len = draw.len();
    let mut clean = state.sanitized();
    clean.theme_id = theme;
    let layout = MixSnapshotLayout::compute(bounds, &clean);
    let colors = MixSnapshotColors::for_theme(theme);

    let chrome_primitives = push_chrome(draw, &layout, theme, &colors);
    let grid_primitives = push_snapshot_grid(draw, &layout, &clean, &colors);
    let morph_primitives = push_morph_slider(draw, &layout, &clean, &colors);
    let diff_primitives = push_diff_panel(draw, &layout, &clean, &colors);

    let written = draw.len().saturating_sub(base_len);
    if written > MIX_SNAPSHOT_PRIMITIVE_BUDGET {
        draw.truncate(base_len + MIX_SNAPSHOT_PRIMITIVE_BUDGET);
    }
    let total_primitives = draw.len().saturating_sub(base_len);

    MixSnapshotRenderReport {
        chrome_primitives,
        grid_primitives,
        morph_primitives,
        diff_primitives,
        total_primitives,
    }
}

#[must_use]
pub fn hit_test_mix_snapshot_panel(
    bounds: Rect,
    point: Vec2,
    state: &MixSnapshotPanelState,
) -> Option<MixSnapshotHit> {
    if !point.x.is_finite()
        || !point.y.is_finite()
        || !bounds.size.x.is_finite()
        || !bounds.size.y.is_finite()
        || bounds.size.x <= 0.0
        || bounds.size.y <= 0.0
    {
        return None;
    }
    let clean = state.sanitized();
    let layout = MixSnapshotLayout::compute(bounds, &clean);

    if rect_contains(layout.morph_thumb_rect, point) {
        return Some(MixSnapshotHit::MorphThumb);
    }
    if rect_contains(layout.morph_track_rect, point) && layout.morph_track_rect.size.x > 0.0 {
        let norm = ((point.x - layout.morph_track_rect.origin.x) / layout.morph_track_rect.size.x)
            .clamp(0.0, 1.0);
        return Some(MixSnapshotHit::MorphTrack { norm });
    }

    let mut idx = 0usize;
    while idx < SNAPSHOT_COUNT {
        if rect_contains(layout.slot_rects[idx], point) {
            return Some(MixSnapshotHit::SnapshotSlot(idx));
        }
        idx += 1;
    }

    let mut p = 0usize;
    while p < DIFF_PARAM_COUNT {
        if rect_contains(layout.diff_bar_rects[p], point) {
            return Some(MixSnapshotHit::DiffIndicator(p));
        }
        p += 1;
    }

    None
}

pub fn apply_mix_snapshot_pointer(
    bounds: Rect,
    point: Vec2,
    state: &mut MixSnapshotPanelState,
) -> Option<MixSnapshotHit> {
    let hit = hit_test_mix_snapshot_panel(bounds, point, state)?;
    match hit {
        MixSnapshotHit::SnapshotSlot(idx) => {
            state.select_active(idx);
        }
        MixSnapshotHit::MorphTrack { norm } => {
            state.set_morph(norm);
        }
        MixSnapshotHit::MorphThumb | MixSnapshotHit::DiffIndicator(_) => {}
    }
    Some(hit)
}
