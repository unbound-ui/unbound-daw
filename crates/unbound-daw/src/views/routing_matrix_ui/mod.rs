pub mod copy;

#[cfg(test)]
mod tests;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::routing_matrix_ui::copy::{
    COPY_BTN_CLEAR_ALL, COPY_BTN_CLEAR_LOOPS, COPY_BTN_PRESET, COPY_CELL_LOOP, COPY_CELL_MUTE,
    COPY_CELL_ON, COPY_DEFAULT_BUS_LABELS, COPY_FEEDBACK_ALERT, COPY_FEEDBACK_SAFE,
    COPY_GUARD_OFF, COPY_GUARD_ON, COPY_HEADER_DEST_AXIS, COPY_HEADER_SOURCE_AXIS,
    COPY_INSPECTOR_ACTIVE, COPY_INSPECTOR_GAIN_LABEL, COPY_INSPECTOR_INACTIVE,
    COPY_INSPECTOR_LOOP_BLOCKED, COPY_INSPECTOR_LOOP_OK, COPY_INSPECTOR_LOOP_WARN,
    COPY_INSPECTOR_TITLE, COPY_INSPECTOR_TOGGLE_CONNECT, COPY_INSPECTOR_TOGGLE_MUTE,
    COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE, COPY_TAP_POST, COPY_TAP_PRE,
    format_active_routes_badge, format_gain_db, format_gain_short, format_loop_count_badge,
    format_selected_route_pair,
};
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub const MATRIX_DIM: usize = 8;
pub const MATRIX_CELL_COUNT: usize = MATRIX_DIM * MATRIX_DIM;
pub const MIN_SEND_GAIN_DB: f32 = -60.0;
pub const MAX_SEND_GAIN_DB: f32 = 12.0;
pub const DEFAULT_SEND_GAIN_DB: f32 = 0.0;
pub const SEND_GAIN_STEP_DB: f32 = 3.0;
pub const ROUTING_MATRIX_MAX_PRIMITIVES: usize = 512;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoutingMatrixColors {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub overlay_bg: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
    pub control_border: Rgba8,
    pub divider: Rgba8,
    pub focus_ring: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub text_disabled: Rgba8,
    pub text_on_accent: Rgba8,
    pub accent_primary: Rgba8,
    pub accent_hover: Rgba8,
    pub accent_soft: Rgba8,
    pub accent_selection_fill: Rgba8,
    pub accent_selection_border: Rgba8,
    pub meter_track: Rgba8,
    pub meter_segment_off: Rgba8,
    pub meter_green: Rgba8,
    pub meter_yellow: Rgba8,
    pub meter_red: Rgba8,
    pub meter_clip: Rgba8,
    pub meter_peak_hold: Rgba8,
    pub status_success: Rgba8,
    pub status_success_soft: Rgba8,
    pub status_warning: Rgba8,
    pub status_warning_soft: Rgba8,
    pub status_error: Rgba8,
    pub status_error_soft: Rgba8,
    pub lcd_bg: Rgba8,
    pub lcd_border: Rgba8,
    pub lcd_digits: Rgba8,
    pub lcd_label: Rgba8,
}

impl RoutingMatrixColors {
    #[must_use]
    pub const fn for_theme(theme_id: DawThemeId) -> Self {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        Self {
            theme_id,
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            overlay_bg: tokens.surface.overlay,
            border_subtle: tokens.border.subtle,
            border_strong: tokens.border.strong,
            control_border: tokens.border.control_border,
            divider: tokens.border.divider,
            focus_ring: tokens.border.focus_ring,
            text_primary: tokens.text.primary,
            text_secondary: tokens.text.secondary,
            text_disabled: tokens.text.disabled,
            text_on_accent: tokens.text.on_accent,
            accent_primary: tokens.accent.primary,
            accent_hover: tokens.accent.hover,
            accent_soft: tokens.accent.soft,
            accent_selection_fill: tokens.accent.selection_fill,
            accent_selection_border: tokens.accent.selection_border,
            meter_track: tokens.acoustic_meter.track_bg,
            meter_segment_off: tokens.acoustic_meter.segment_off,
            meter_green: tokens.acoustic_meter.green,
            meter_yellow: tokens.acoustic_meter.yellow,
            meter_red: tokens.acoustic_meter.red,
            meter_clip: tokens.acoustic_meter.clip,
            meter_peak_hold: tokens.acoustic_meter.peak_hold,
            status_success: tokens.status.success,
            status_success_soft: tokens.status.success_soft,
            status_warning: tokens.status.warning,
            status_warning_soft: tokens.status.warning_soft,
            status_error: tokens.status.error,
            status_error_soft: tokens.status.error_soft,
            lcd_bg: tokens.lcd.background,
            lcd_border: tokens.lcd.border,
            lcd_digits: tokens.lcd.primary_digits,
            lcd_label: tokens.lcd.secondary_label,
        }
    }

    #[must_use]
    pub const fn draw2d(color: Rgba8) -> Draw2dColor {
        color.to_draw2d()
    }

    #[must_use]
    pub fn gain_color(&self, gain_db: f32) -> Rgba8 {
        if !gain_db.is_finite() || gain_db < -18.0 {
            self.meter_green
        } else if gain_db < -3.0 {
            self.accent_primary
        } else if gain_db <= 0.0 {
            self.meter_yellow
        } else if gain_db <= 6.0 {
            self.meter_red
        } else {
            self.meter_clip
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SendTapMode {
    PreFader,
    #[default]
    PostFader,
}

impl SendTapMode {
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            Self::PreFader => Self::PostFader,
            Self::PostFader => Self::PreFader,
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::PreFader => COPY_TAP_PRE,
            Self::PostFader => COPY_TAP_POST,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoutingCrosspoint {
    pub active: bool,
    pub muted: bool,
    pub gain_db: f32,
    pub tap_mode: SendTapMode,
    pub in_feedback_loop: bool,
}

impl Default for RoutingCrosspoint {
    fn default() -> Self {
        Self {
            active: false,
            muted: false,
            gain_db: DEFAULT_SEND_GAIN_DB,
            tap_mode: SendTapMode::PostFader,
            in_feedback_loop: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RoutingFeedbackReport {
    pub has_loop: bool,
    pub loop_cell_count: usize,
    pub affected_buses: [bool; MATRIX_DIM],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoutingMatrixState {
    pub cells: [[RoutingCrosspoint; MATRIX_DIM]; MATRIX_DIM],
    pub row_muted: [bool; MATRIX_DIM],
    pub col_muted: [bool; MATRIX_DIM],
    pub selected_row: usize,
    pub selected_col: usize,
    pub block_feedback_loops: bool,
    pub last_feedback_warning: bool,
    pub bus_labels: [&'static str; MATRIX_DIM],
}

impl Default for RoutingMatrixState {
    fn default() -> Self {
        let mut state = Self::empty();
        state.apply_default_studio_preset();
        state
    }
}

impl RoutingMatrixState {
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            cells: [[RoutingCrosspoint {
                active: false,
                muted: false,
                gain_db: DEFAULT_SEND_GAIN_DB,
                tap_mode: SendTapMode::PostFader,
                in_feedback_loop: false,
            }; MATRIX_DIM]; MATRIX_DIM],
            row_muted: [false; MATRIX_DIM],
            col_muted: [false; MATRIX_DIM],
            selected_row: 0,
            selected_col: 4,
            block_feedback_loops: true,
            last_feedback_warning: false,
            bus_labels: COPY_DEFAULT_BUS_LABELS,
        }
    }

    pub fn apply_default_studio_preset(&mut self) {
        self.clear_all_routes();
        let presets: [(usize, usize, f32, SendTapMode); 8] = [
            (0, 4, -6.0, SendTapMode::PostFader),
            (0, 5, -12.0, SendTapMode::PostFader),
            (0, 7, 0.0, SendTapMode::PostFader),
            (1, 6, -3.0, SendTapMode::PreFader),
            (1, 7, 0.0, SendTapMode::PostFader),
            (2, 7, -1.5, SendTapMode::PostFader),
            (3, 4, -9.0, SendTapMode::PostFader),
            (4, 7, 0.0, SendTapMode::PostFader),
        ];
        for (row, col, gain_db, tap_mode) in presets {
            if row < MATRIX_DIM && col < MATRIX_DIM {
                self.cells[row][col] = RoutingCrosspoint {
                    active: true,
                    muted: false,
                    gain_db: sanitize_gain_db(gain_db),
                    tap_mode,
                    in_feedback_loop: false,
                };
            }
        }
        self.selected_row = 0;
        self.selected_col = 4;
        self.last_feedback_warning = false;
        let _ = self.recompute_feedback_loops();
    }

    pub fn clear_all_routes(&mut self) {
        for row in 0..MATRIX_DIM {
            self.row_muted[row] = false;
            self.col_muted[row] = false;
            for col in 0..MATRIX_DIM {
                self.cells[row][col] = RoutingCrosspoint::default();
            }
        }
        self.last_feedback_warning = false;
    }

    #[must_use]
    pub fn is_effective_edge(&self, row: usize, col: usize) -> bool {
        if row >= MATRIX_DIM || col >= MATRIX_DIM {
            return false;
        }
        let cell = self.cells[row][col];
        cell.active && !cell.muted && !self.row_muted[row] && !self.col_muted[col]
    }

    pub fn recompute_feedback_loops(&mut self) -> RoutingFeedbackReport {
        let mut reach = [[false; MATRIX_DIM]; MATRIX_DIM];
        for row in 0..MATRIX_DIM {
            for col in 0..MATRIX_DIM {
                if self.is_effective_edge(row, col) {
                    reach[row][col] = true;
                }
            }
        }
        for mid in 0..MATRIX_DIM {
            for src in 0..MATRIX_DIM {
                if reach[src][mid] {
                    for dst in 0..MATRIX_DIM {
                        if reach[mid][dst] {
                            reach[src][dst] = true;
                        }
                    }
                }
            }
        }
        let mut report = RoutingFeedbackReport::default();
        for row in 0..MATRIX_DIM {
            for col in 0..MATRIX_DIM {
                let in_loop = self.is_effective_edge(row, col) && (row == col || reach[col][row]);
                self.cells[row][col].in_feedback_loop = in_loop;
                if in_loop {
                    report.has_loop = true;
                    report.loop_cell_count += 1;
                    report.affected_buses[row] = true;
                    report.affected_buses[col] = true;
                }
            }
        }
        report
    }

    #[must_use]
    pub fn feedback_report(&self) -> RoutingFeedbackReport {
        let mut report = RoutingFeedbackReport::default();
        for row in 0..MATRIX_DIM {
            for col in 0..MATRIX_DIM {
                if self.cells[row][col].in_feedback_loop {
                    report.has_loop = true;
                    report.loop_cell_count += 1;
                    report.affected_buses[row] = true;
                    report.affected_buses[col] = true;
                }
            }
        }
        report
    }

    #[must_use]
    pub fn active_route_count(&self) -> usize {
        let mut count = 0usize;
        for row in 0..MATRIX_DIM {
            for col in 0..MATRIX_DIM {
                if self.cells[row][col].active {
                    count += 1;
                }
            }
        }
        count
    }

    #[must_use]
    pub fn would_create_loop(&self, row: usize, col: usize) -> bool {
        if row >= MATRIX_DIM || col >= MATRIX_DIM {
            return false;
        }
        if row == col {
            return true;
        }
        let mut probe = *self;
        probe.cells[row][col].active = true;
        probe.cells[row][col].muted = false;
        probe.row_muted[row] = false;
        probe.col_muted[col] = false;
        let report = probe.recompute_feedback_loops();
        report.has_loop
    }

    pub fn select_crosspoint(&mut self, row: usize, col: usize) {
        if row < MATRIX_DIM && col < MATRIX_DIM {
            self.selected_row = row;
            self.selected_col = col;
        }
    }

    pub fn toggle_crosspoint(&mut self, row: usize, col: usize) -> bool {
        if row >= MATRIX_DIM || col >= MATRIX_DIM {
            return false;
        }
        self.selected_row = row;
        self.selected_col = col;
        if self.cells[row][col].active {
            self.cells[row][col].active = false;
            self.cells[row][col].in_feedback_loop = false;
            self.last_feedback_warning = false;
            let _ = self.recompute_feedback_loops();
            return true;
        }
        if self.block_feedback_loops && self.would_create_loop(row, col) {
            self.last_feedback_warning = true;
            return false;
        }
        self.cells[row][col].active = true;
        self.cells[row][col].gain_db = sanitize_gain_db(self.cells[row][col].gain_db);
        let report = self.recompute_feedback_loops();
        self.last_feedback_warning = report.has_loop;
        true
    }

    pub fn set_crosspoint_gain_db(&mut self, row: usize, col: usize, gain_db: f32) {
        if row < MATRIX_DIM && col < MATRIX_DIM {
            self.cells[row][col].gain_db = sanitize_gain_db(gain_db);
        }
    }

    pub fn nudge_selected_gain_db(&mut self, delta_db: f32) {
        if !delta_db.is_finite() {
            return;
        }
        let current = self.cells[self.selected_row][self.selected_col].gain_db;
        self.set_crosspoint_gain_db(self.selected_row, self.selected_col, current + delta_db);
    }

    pub fn toggle_crosspoint_mute(&mut self, row: usize, col: usize) {
        if row < MATRIX_DIM && col < MATRIX_DIM {
            self.cells[row][col].muted = !self.cells[row][col].muted;
            let _ = self.recompute_feedback_loops();
        }
    }

    pub fn toggle_crosspoint_tap_mode(&mut self, row: usize, col: usize) {
        if row < MATRIX_DIM && col < MATRIX_DIM {
            self.cells[row][col].tap_mode = self.cells[row][col].tap_mode.toggled();
        }
    }

    pub fn toggle_row_mute(&mut self, row: usize) {
        if row < MATRIX_DIM {
            self.row_muted[row] = !self.row_muted[row];
            let _ = self.recompute_feedback_loops();
        }
    }

    pub fn toggle_col_mute(&mut self, col: usize) {
        if col < MATRIX_DIM {
            self.col_muted[col] = !self.col_muted[col];
            let _ = self.recompute_feedback_loops();
        }
    }

    pub fn clear_feedback_loops(&mut self) -> usize {
        let _ = self.recompute_feedback_loops();
        let mut removed = 0usize;
        for row in 0..MATRIX_DIM {
            for col in 0..MATRIX_DIM {
                if self.cells[row][col].in_feedback_loop {
                    self.cells[row][col].active = false;
                    self.cells[row][col].in_feedback_loop = false;
                    removed += 1;
                }
            }
        }
        let _ = self.recompute_feedback_loops();
        self.last_feedback_warning = false;
        removed
    }

    #[must_use]
    pub fn selected_cell(&self) -> RoutingCrosspoint {
        self.cells[self.selected_row][self.selected_col]
    }
}

#[must_use]
pub fn sanitize_gain_db(gain_db: f32) -> f32 {
    if !gain_db.is_finite() {
        return MIN_SEND_GAIN_DB;
    }
    gain_db.clamp(MIN_SEND_GAIN_DB, MAX_SEND_GAIN_DB)
}

#[must_use]
pub fn gain_db_to_normalized(gain_db: f32) -> f32 {
    let clamped = sanitize_gain_db(gain_db);
    let span = MAX_SEND_GAIN_DB - MIN_SEND_GAIN_DB;
    ((clamped - MIN_SEND_GAIN_DB) / span).clamp(0.0, 1.0)
}

#[must_use]
pub fn normalized_to_gain_db(norm: f32) -> f32 {
    if !norm.is_finite() {
        return MIN_SEND_GAIN_DB;
    }
    let clamped = norm.clamp(0.0, 1.0);
    let span = MAX_SEND_GAIN_DB - MIN_SEND_GAIN_DB;
    sanitize_gain_db(MIN_SEND_GAIN_DB + clamped * span)
}

const fn index_to_f32(index: usize) -> f32 {
    match index {
        0 => 0.0,
        1 => 1.0,
        2 => 2.0,
        3 => 3.0,
        4 => 4.0,
        5 => 5.0,
        6 => 6.0,
        7 => 7.0,
        _ => 8.0,
    }
}

fn contains(rect: Rect, x: f32, y: f32) -> bool {
    if !x.is_finite() || !y.is_finite() || rect.size.x <= 0.0 || rect.size.y <= 0.0 {
        return false;
    }
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoutingMatrixLayoutMetrics {
    pub width: f32,
    pub height: f32,
    pub valid: bool,
    pub header_rect: Rect,
    pub feedback_led_rect: Rect,
    pub guard_toggle_rect: Rect,
    pub clear_loops_rect: Rect,
    pub preset_rect: Rect,
    pub clear_all_rect: Rect,
    pub row_header_rects: [Rect; MATRIX_DIM],
    pub col_header_rects: [Rect; MATRIX_DIM],
    pub cell_rects: [[Rect; MATRIX_DIM]; MATRIX_DIM],
    pub inspector_rect: Rect,
    pub inspector_toggle_rect: Rect,
    pub inspector_tap_rect: Rect,
    pub inspector_mute_rect: Rect,
    pub gain_dec_rect: Rect,
    pub gain_slider_rect: Rect,
    pub gain_inc_rect: Rect,
}

impl RoutingMatrixLayoutMetrics {
    #[must_use]
    pub fn empty() -> Self {
        let z = Rect::new(0.0, 0.0, 0.0, 0.0);
        Self {
            width: 0.0,
            height: 0.0,
            valid: false,
            header_rect: z,
            feedback_led_rect: z,
            guard_toggle_rect: z,
            clear_loops_rect: z,
            preset_rect: z,
            clear_all_rect: z,
            row_header_rects: [z; MATRIX_DIM],
            col_header_rects: [z; MATRIX_DIM],
            cell_rects: [[z; MATRIX_DIM]; MATRIX_DIM],
            inspector_rect: z,
            inspector_toggle_rect: z,
            inspector_tap_rect: z,
            inspector_mute_rect: z,
            gain_dec_rect: z,
            gain_slider_rect: z,
            gain_inc_rect: z,
        }
    }

    #[must_use]
    pub fn new(width: f32, height: f32) -> Self {
        if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
            return Self::empty();
        }
        let w = width.max(640.0);
        let h = height.max(460.0);
        let pad = 12.0;
        let header_h = 46.0;
        let inspector_h = 74.0;
        let header_rect = Rect::new(pad, pad, w - pad * 2.0, header_h);

        let btn_h = 26.0;
        let btn_y = header_rect.origin.y + 10.0;
        let clear_all_w = 68.0;
        let preset_w = 68.0;
        let clear_loops_w = 80.0;
        let guard_w = 72.0;
        let led_w = 96.0;
        let gap = 6.0;

        let clear_all_x = header_rect.origin.x + header_rect.size.x - clear_all_w - 8.0;
        let preset_x = clear_all_x - gap - preset_w;
        let clear_loops_x = preset_x - gap - clear_loops_w;
        let guard_x = clear_loops_x - gap - guard_w;
        let led_x = guard_x - gap - led_w;

        let clear_all_rect = Rect::new(clear_all_x, btn_y, clear_all_w, btn_h);
        let preset_rect = Rect::new(preset_x, btn_y, preset_w, btn_h);
        let clear_loops_rect = Rect::new(clear_loops_x, btn_y, clear_loops_w, btn_h);
        let guard_toggle_rect = Rect::new(guard_x, btn_y, guard_w, btn_h);
        let feedback_led_rect = Rect::new(led_x, btn_y, led_w, btn_h);

        let grid_top = header_rect.origin.y + header_rect.size.y + 10.0;
        let inspector_y = h - pad - inspector_h;
        let grid_total_h = (inspector_y - grid_top - 10.0).max(240.0);
        let row_hdr_w = 92.0;
        let col_hdr_h = 30.0;
        let cell_gap = 4.0;
        let dim_f = index_to_f32(MATRIX_DIM);
        let grid_cells_w = (w - pad * 2.0 - row_hdr_w - 10.0).max(280.0);
        let grid_cells_h = (grid_total_h - col_hdr_h - 6.0).max(200.0);
        let cell_w = ((grid_cells_w - cell_gap * (dim_f - 1.0)) / dim_f).max(28.0);
        let cell_h = ((grid_cells_h - cell_gap * (dim_f - 1.0)) / dim_f).max(22.0);
        let cells_x0 = pad + row_hdr_w + 6.0;
        let cells_y0 = grid_top + col_hdr_h + 6.0;

        let mut row_header_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); MATRIX_DIM];
        let mut col_header_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); MATRIX_DIM];
        let mut cell_rects = [[Rect::new(0.0, 0.0, 0.0, 0.0); MATRIX_DIM]; MATRIX_DIM];

        for idx in 0..MATRIX_DIM {
            let i_f = index_to_f32(idx);
            let col_x = cells_x0 + i_f * (cell_w + cell_gap);
            let row_y = cells_y0 + i_f * (cell_h + cell_gap);
            col_header_rects[idx] = Rect::new(col_x, grid_top, cell_w, col_hdr_h);
            row_header_rects[idx] = Rect::new(pad, row_y, row_hdr_w, cell_h);
        }

        for row in 0..MATRIX_DIM {
            let y = cells_y0 + index_to_f32(row) * (cell_h + cell_gap);
            for col in 0..MATRIX_DIM {
                let x = cells_x0 + index_to_f32(col) * (cell_w + cell_gap);
                cell_rects[row][col] = Rect::new(x, y, cell_w, cell_h);
            }
        }

        let inspector_rect = Rect::new(pad, inspector_y, w - pad * 2.0, inspector_h);
        let ins_btn_y = inspector_y + 34.0;
        let ins_btn_h = 28.0;
        let inspector_toggle_rect = Rect::new(pad + 12.0, ins_btn_y, 76.0, ins_btn_h);
        let inspector_tap_rect = Rect::new(pad + 96.0, ins_btn_y, 58.0, ins_btn_h);
        let inspector_mute_rect = Rect::new(pad + 162.0, ins_btn_y, 76.0, ins_btn_h);

        let dec_x = pad + 260.0;
        let dec_rect = Rect::new(dec_x, ins_btn_y, 28.0, ins_btn_h);
        let inc_rect = Rect::new(
            inspector_rect.origin.x + inspector_rect.size.x - 102.0,
            ins_btn_y,
            28.0,
            ins_btn_h,
        );
        let slider_x = dec_x + 36.0;
        let slider_w = (inc_rect.origin.x - slider_x - 8.0).max(80.0);
        let gain_slider_rect = Rect::new(slider_x, ins_btn_y + 6.0, slider_w, 16.0);

        Self {
            width: w,
            height: h,
            valid: true,
            header_rect,
            feedback_led_rect,
            guard_toggle_rect,
            clear_loops_rect,
            preset_rect,
            clear_all_rect,
            row_header_rects,
            col_header_rects,
            cell_rects,
            inspector_rect,
            inspector_toggle_rect,
            inspector_tap_rect,
            inspector_mute_rect,
            gain_dec_rect: dec_rect,
            gain_slider_rect,
            gain_inc_rect: inc_rect,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RoutingMatrixHitTarget {
    None,
    FeedbackLed,
    FeedbackGuardToggle,
    ClearLoopsButton,
    PresetButton,
    ClearAllButton,
    RowHeader(usize),
    ColHeader(usize),
    Crosspoint { row: usize, col: usize },
    InspectorToggleActive,
    InspectorTapMode,
    InspectorMute,
    GainDecrement,
    GainSlider(f32),
    GainIncrement,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RoutingMatrixRenderStats {
    pub theme_id: DawThemeId,
    pub primitive_count: usize,
    pub active_routes: usize,
    pub loop_cells: usize,
    pub has_feedback_loop: bool,
}

#[must_use]
pub fn hit_test_routing_matrix(
    metrics: &RoutingMatrixLayoutMetrics,
    x: f32,
    y: f32,
) -> RoutingMatrixHitTarget {
    if !metrics.valid || !x.is_finite() || !y.is_finite() {
        return RoutingMatrixHitTarget::None;
    }
    if x < 0.0 || y < 0.0 || x > metrics.width || y > metrics.height {
        return RoutingMatrixHitTarget::None;
    }
    if contains(metrics.feedback_led_rect, x, y) {
        return RoutingMatrixHitTarget::FeedbackLed;
    }
    if contains(metrics.guard_toggle_rect, x, y) {
        return RoutingMatrixHitTarget::FeedbackGuardToggle;
    }
    if contains(metrics.clear_loops_rect, x, y) {
        return RoutingMatrixHitTarget::ClearLoopsButton;
    }
    if contains(metrics.preset_rect, x, y) {
        return RoutingMatrixHitTarget::PresetButton;
    }
    if contains(metrics.clear_all_rect, x, y) {
        return RoutingMatrixHitTarget::ClearAllButton;
    }
    for row in 0..MATRIX_DIM {
        if contains(metrics.row_header_rects[row], x, y) {
            return RoutingMatrixHitTarget::RowHeader(row);
        }
    }
    for col in 0..MATRIX_DIM {
        if contains(metrics.col_header_rects[col], x, y) {
            return RoutingMatrixHitTarget::ColHeader(col);
        }
    }
    for row in 0..MATRIX_DIM {
        for col in 0..MATRIX_DIM {
            if contains(metrics.cell_rects[row][col], x, y) {
                return RoutingMatrixHitTarget::Crosspoint { row, col };
            }
        }
    }
    if contains(metrics.inspector_toggle_rect, x, y) {
        return RoutingMatrixHitTarget::InspectorToggleActive;
    }
    if contains(metrics.inspector_tap_rect, x, y) {
        return RoutingMatrixHitTarget::InspectorTapMode;
    }
    if contains(metrics.inspector_mute_rect, x, y) {
        return RoutingMatrixHitTarget::InspectorMute;
    }
    if contains(metrics.gain_dec_rect, x, y) {
        return RoutingMatrixHitTarget::GainDecrement;
    }
    if contains(metrics.gain_inc_rect, x, y) {
        return RoutingMatrixHitTarget::GainIncrement;
    }
    if contains(metrics.gain_slider_rect, x, y) {
        let norm = ((x - metrics.gain_slider_rect.origin.x) / metrics.gain_slider_rect.size.x)
            .clamp(0.0, 1.0);
        return RoutingMatrixHitTarget::GainSlider(norm);
    }
    RoutingMatrixHitTarget::None
}

pub fn apply_routing_matrix_pointer(
    state: &mut RoutingMatrixState,
    metrics: &RoutingMatrixLayoutMetrics,
    x: f32,
    y: f32,
) -> RoutingMatrixHitTarget {
    let target = hit_test_routing_matrix(metrics, x, y);
    match target {
        RoutingMatrixHitTarget::None => {}
        RoutingMatrixHitTarget::FeedbackLed => {
            let report = state.recompute_feedback_loops();
            state.last_feedback_warning = report.has_loop;
        }
        RoutingMatrixHitTarget::FeedbackGuardToggle => {
            state.block_feedback_loops = !state.block_feedback_loops;
        }
        RoutingMatrixHitTarget::ClearLoopsButton => {
            let _ = state.clear_feedback_loops();
        }
        RoutingMatrixHitTarget::PresetButton => {
            state.apply_default_studio_preset();
        }
        RoutingMatrixHitTarget::ClearAllButton => {
            state.clear_all_routes();
        }
        RoutingMatrixHitTarget::RowHeader(row) => {
            state.toggle_row_mute(row);
        }
        RoutingMatrixHitTarget::ColHeader(col) => {
            state.toggle_col_mute(col);
        }
        RoutingMatrixHitTarget::Crosspoint { row, col } => {
            let _ = state.toggle_crosspoint(row, col);
        }
        RoutingMatrixHitTarget::InspectorToggleActive => {
            let _ = state.toggle_crosspoint(state.selected_row, state.selected_col);
        }
        RoutingMatrixHitTarget::InspectorTapMode => {
            state.toggle_crosspoint_tap_mode(state.selected_row, state.selected_col);
        }
        RoutingMatrixHitTarget::InspectorMute => {
            state.toggle_crosspoint_mute(state.selected_row, state.selected_col);
        }
        RoutingMatrixHitTarget::GainDecrement => {
            state.nudge_selected_gain_db(-SEND_GAIN_STEP_DB);
        }
        RoutingMatrixHitTarget::GainSlider(norm) => {
            let gain_db = normalized_to_gain_db(norm);
            state.set_crosspoint_gain_db(state.selected_row, state.selected_col, gain_db);
        }
        RoutingMatrixHitTarget::GainIncrement => {
            state.nudge_selected_gain_db(SEND_GAIN_STEP_DB);
        }
    }
    target
}

fn push_pill(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    fill: Rgba8,
    stroke: Rgba8,
    text_color: Rgba8,
    font_size: f32,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill: RoutingMatrixColors::draw2d(fill),
        stroke: RoutingMatrixColors::draw2d(stroke),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 6.0,
            rect.origin.y + (rect.size.y - font_size) * 0.5 - 1.0,
            (rect.size.x - 12.0).max(8.0),
            font_size + 2.0,
        ),
        label,
        font_size,
        RoutingMatrixColors::draw2d(text_color),
    ));
}

#[must_use]
pub fn build_routing_matrix_draw_commands(
    state: &RoutingMatrixState,
    theme_id: DawThemeId,
    width: f32,
    height: f32,
) -> (Vec<Draw2dCommand>, RoutingMatrixRenderStats) {
    let metrics = RoutingMatrixLayoutMetrics::new(width, height);
    if !metrics.valid {
        return (
            Vec::new(),
            RoutingMatrixRenderStats {
                theme_id,
                primitive_count: 0,
                active_routes: state.active_route_count(),
                loop_cells: state.feedback_report().loop_cell_count,
                has_feedback_loop: state.feedback_report().has_loop,
            },
        );
    }
    let colors = RoutingMatrixColors::for_theme(theme_id);
    let report = state.feedback_report();
    let active_routes = state.active_route_count();
    let mut cmds = Vec::with_capacity(384);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, metrics.width, metrics.height),
        radii: [8.0; 4],
        fill: RoutingMatrixColors::draw2d(colors.canvas_bg),
        stroke: RoutingMatrixColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.header_rect,
        radii: [6.0; 4],
        fill: RoutingMatrixColors::draw2d(colors.panel_bg),
        stroke: RoutingMatrixColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.header_rect.origin.x + 12.0,
            metrics.header_rect.origin.y + 7.0,
            136.0,
            18.0,
        ),
        COPY_PANEL_TITLE,
        14.0,
        RoutingMatrixColors::draw2d(colors.text_primary),
    ));

    let badge_text = format_active_routes_badge(active_routes, MATRIX_CELL_COUNT);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.header_rect.origin.x + 12.0,
            metrics.header_rect.origin.y + 26.0,
            240.0,
            14.0,
        ),
        format!("{COPY_PANEL_SUBTITLE} · {badge_text}"),
        10.5,
        RoutingMatrixColors::draw2d(colors.text_secondary),
    ));

    let led_active = report.has_loop || state.last_feedback_warning;
    let led_bg = if led_active {
        colors.status_error_soft
    } else {
        colors.status_success_soft
    };
    let led_border = if led_active {
        colors.status_error
    } else {
        colors.status_success
    };
    let led_dot = if led_active {
        colors.status_error
    } else {
        colors.status_success
    };
    let led_text = format_loop_count_badge(report.loop_cell_count);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.feedback_led_rect,
        radii: [13.0; 4],
        fill: RoutingMatrixColors::draw2d(led_bg),
        stroke: RoutingMatrixColors::draw2d(led_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            metrics.feedback_led_rect.origin.x + 8.0,
            metrics.feedback_led_rect.origin.y + 7.0,
            12.0,
            12.0,
        ),
        radii: [6.0; 4],
        fill: RoutingMatrixColors::draw2d(led_dot),
        stroke: RoutingMatrixColors::draw2d(colors.border_strong),
        stroke_width: 0.75,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.feedback_led_rect.origin.x + 24.0,
            metrics.feedback_led_rect.origin.y + 7.0,
            metrics.feedback_led_rect.size.x - 28.0,
            14.0,
        ),
        led_text,
        11.0,
        RoutingMatrixColors::draw2d(colors.text_primary),
    ));

    let guard_fill = if state.block_feedback_loops {
        colors.accent_soft
    } else {
        colors.overlay_bg
    };
    let guard_border = if state.block_feedback_loops {
        colors.accent_primary
    } else {
        colors.control_border
    };
    let guard_label = if state.block_feedback_loops {
        COPY_GUARD_ON
    } else {
        COPY_GUARD_OFF
    };
    push_pill(
        &mut cmds,
        metrics.guard_toggle_rect,
        guard_label,
        guard_fill,
        guard_border,
        colors.text_primary,
        11.0,
    );
    push_pill(
        &mut cmds,
        metrics.clear_loops_rect,
        COPY_BTN_CLEAR_LOOPS,
        if report.has_loop {
            colors.status_warning_soft
        } else {
            colors.overlay_bg
        },
        if report.has_loop {
            colors.status_warning
        } else {
            colors.control_border
        },
        colors.text_primary,
        11.0,
    );
    push_pill(
        &mut cmds,
        metrics.preset_rect,
        COPY_BTN_PRESET,
        colors.overlay_bg,
        colors.control_border,
        colors.text_primary,
        11.0,
    );
    push_pill(
        &mut cmds,
        metrics.clear_all_rect,
        COPY_BTN_CLEAR_ALL,
        colors.overlay_bg,
        colors.control_border,
        colors.text_primary,
        11.0,
    );

    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.header_rect.origin.x + 2.0,
            metrics.col_header_rects[0].origin.y + 8.0,
            92.0,
            16.0,
        ),
        format!("{COPY_HEADER_SOURCE_AXIS}/{COPY_HEADER_DEST_AXIS}"),
        10.5,
        RoutingMatrixColors::draw2d(colors.text_secondary),
    ));

    for idx in 0..MATRIX_DIM {
        let col_rect = metrics.col_header_rects[idx];
        let col_muted = state.col_muted[idx];
        let col_loop = report.affected_buses[idx];
        let col_fill = if col_muted {
            colors.status_warning_soft
        } else if col_loop {
            colors.status_error_soft
        } else {
            colors.card_bg
        };
        let col_stroke = if idx == state.selected_col {
            colors.accent_selection_border
        } else if col_loop {
            colors.status_error
        } else {
            colors.border_subtle
        };
        push_pill(
            &mut cmds,
            col_rect,
            state.bus_labels[idx],
            col_fill,
            col_stroke,
            if col_muted {
                colors.text_disabled
            } else {
                colors.text_primary
            },
            10.5,
        );

        let row_rect = metrics.row_header_rects[idx];
        let row_muted = state.row_muted[idx];
        let row_fill = if row_muted {
            colors.status_warning_soft
        } else if col_loop {
            colors.status_error_soft
        } else {
            colors.card_bg
        };
        let row_stroke = if idx == state.selected_row {
            colors.accent_selection_border
        } else if col_loop {
            colors.status_error
        } else {
            colors.border_subtle
        };
        push_pill(
            &mut cmds,
            row_rect,
            state.bus_labels[idx],
            row_fill,
            row_stroke,
            if row_muted {
                colors.text_disabled
            } else {
                colors.text_primary
            },
            11.0,
        );
    }

    for row in 0..MATRIX_DIM {
        for col in 0..MATRIX_DIM {
            let rect = metrics.cell_rects[row][col];
            let cell = state.cells[row][col];
            let selected = row == state.selected_row && col == state.selected_col;
            let fill = if cell.in_feedback_loop {
                colors.status_error_soft
            } else if cell.active && (cell.muted || state.row_muted[row] || state.col_muted[col]) {
                colors.status_warning_soft
            } else if cell.active {
                colors.accent_soft
            } else if row == col {
                colors.panel_bg
            } else {
                colors.card_bg
            };
            let stroke = if selected {
                colors.focus_ring
            } else if cell.in_feedback_loop {
                colors.status_error
            } else if cell.active {
                colors.accent_primary
            } else {
                colors.border_subtle
            };
            cmds.push(Draw2dCommand::RoundedRect {
                rect,
                radii: [4.0; 4],
                fill: RoutingMatrixColors::draw2d(fill),
                stroke: RoutingMatrixColors::draw2d(stroke),
                stroke_width: if selected { 2.0 } else { 1.0 },
                opacity: 1.0,
            });
            if cell.active {
                let norm = gain_db_to_normalized(cell.gain_db);
                let bar_margin = 4.0;
                let bar_h = 5.0;
                let bar_max_w = (rect.size.x - bar_margin * 2.0).max(4.0);
                let bar_w = (bar_max_w * norm).max(2.0);
                let bar_y = rect.origin.y + rect.size.y - bar_h - 3.0;
                cmds.push(Draw2dCommand::RoundedRect {
                    rect: Rect::new(rect.origin.x + bar_margin, bar_y, bar_max_w, bar_h),
                    radii: [2.0; 4],
                    fill: RoutingMatrixColors::draw2d(colors.meter_track),
                    stroke: RoutingMatrixColors::draw2d(colors.meter_segment_off),
                    stroke_width: 0.5,
                    opacity: 1.0,
                });
                let bar_color = if cell.in_feedback_loop {
                    colors.status_error
                } else {
                    colors.gain_color(cell.gain_db)
                };
                cmds.push(Draw2dCommand::RoundedRect {
                    rect: Rect::new(rect.origin.x + bar_margin, bar_y, bar_w, bar_h),
                    radii: [2.0; 4],
                    fill: RoutingMatrixColors::draw2d(bar_color),
                    stroke: RoutingMatrixColors::draw2d(bar_color),
                    stroke_width: 0.0,
                    opacity: 1.0,
                });
                let tag = if cell.in_feedback_loop {
                    COPY_CELL_LOOP
                } else if cell.muted || state.row_muted[row] || state.col_muted[col] {
                    COPY_CELL_MUTE
                } else {
                    COPY_CELL_ON
                };
                let label = format!("{tag} {}", format_gain_short(cell.gain_db));
                cmds.push(Draw2dCommand::text(
                    Rect::new(
                        rect.origin.x + 4.0,
                        rect.origin.y + 4.0,
                        (rect.size.x - 8.0).max(12.0),
                        14.0,
                    ),
                    label,
                    9.5,
                    RoutingMatrixColors::draw2d(colors.text_primary),
                ));
            }
        }
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.inspector_rect,
        radii: [6.0; 4],
        fill: RoutingMatrixColors::draw2d(colors.panel_bg),
        stroke: RoutingMatrixColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let selected = state.selected_cell();
    let pair_text = format_selected_route_pair(
        state.bus_labels[state.selected_row],
        state.bus_labels[state.selected_col],
    );
    let state_text = if selected.active {
        COPY_INSPECTOR_ACTIVE
    } else {
        COPY_INSPECTOR_INACTIVE
    };
    let loop_hint = if report.has_loop {
        COPY_INSPECTOR_LOOP_WARN
    } else if state.last_feedback_warning {
        COPY_INSPECTOR_LOOP_BLOCKED
    } else {
        COPY_INSPECTOR_LOOP_OK
    };
    let loop_hint_color = if report.has_loop || state.last_feedback_warning {
        colors.status_error
    } else {
        colors.status_success
    };

    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.inspector_rect.origin.x + 12.0,
            metrics.inspector_rect.origin.y + 10.0,
            340.0,
            16.0,
        ),
        format!("{COPY_INSPECTOR_TITLE}: {pair_text} · {state_text}"),
        12.0,
        RoutingMatrixColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.inspector_rect.origin.x + metrics.inspector_rect.size.x - 210.0,
            metrics.inspector_rect.origin.y + 10.0,
            196.0,
            16.0,
        ),
        loop_hint,
        11.0,
        RoutingMatrixColors::draw2d(loop_hint_color),
    ));

    push_pill(
        &mut cmds,
        metrics.inspector_toggle_rect,
        COPY_INSPECTOR_TOGGLE_CONNECT,
        if selected.active {
            colors.accent_primary
        } else {
            colors.overlay_bg
        },
        colors.control_border,
        if selected.active {
            colors.text_on_accent
        } else {
            colors.text_primary
        },
        11.0,
    );
    push_pill(
        &mut cmds,
        metrics.inspector_tap_rect,
        selected.tap_mode.label(),
        colors.overlay_bg,
        colors.control_border,
        colors.text_primary,
        11.0,
    );
    push_pill(
        &mut cmds,
        metrics.inspector_mute_rect,
        COPY_INSPECTOR_TOGGLE_MUTE,
        if selected.muted {
            colors.status_warning_soft
        } else {
            colors.overlay_bg
        },
        if selected.muted {
            colors.status_warning
        } else {
            colors.control_border
        },
        colors.text_primary,
        11.0,
    );
    push_pill(
        &mut cmds,
        metrics.gain_dec_rect,
        "-",
        colors.overlay_bg,
        colors.control_border,
        colors.text_primary,
        12.0,
    );

    cmds.push(Draw2dCommand::RoundedRect {
        rect: metrics.gain_slider_rect,
        radii: [8.0; 4],
        fill: RoutingMatrixColors::draw2d(colors.meter_track),
        stroke: RoutingMatrixColors::draw2d(colors.control_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let gain_norm = gain_db_to_normalized(selected.gain_db);
    let fill_w = (metrics.gain_slider_rect.size.x * gain_norm).max(4.0);
    let fill_color = colors.gain_color(selected.gain_db);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(
            metrics.gain_slider_rect.origin.x,
            metrics.gain_slider_rect.origin.y,
            fill_w,
            metrics.gain_slider_rect.size.y,
        ),
        radii: [8.0; 4],
        fill: RoutingMatrixColors::draw2d(fill_color),
        stroke: RoutingMatrixColors::draw2d(fill_color),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    let knob_x = (metrics.gain_slider_rect.origin.x + fill_w - 6.0).clamp(
        metrics.gain_slider_rect.origin.x,
        metrics.gain_slider_rect.origin.x + metrics.gain_slider_rect.size.x - 12.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(knob_x, metrics.gain_slider_rect.origin.y - 2.0, 12.0, 20.0),
        radii: [6.0; 4],
        fill: RoutingMatrixColors::draw2d(colors.meter_peak_hold),
        stroke: RoutingMatrixColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let unity_x = metrics.gain_slider_rect.origin.x
        + metrics.gain_slider_rect.size.x * gain_db_to_normalized(0.0);
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(unity_x, metrics.gain_slider_rect.origin.y - 2.0),
        end: Vec2::new(
            unity_x,
            metrics.gain_slider_rect.origin.y + metrics.gain_slider_rect.size.y + 2.0,
        ),
        color: RoutingMatrixColors::draw2d(colors.divider),
        width: 1.0,
        opacity: 0.9,
    });

    push_pill(
        &mut cmds,
        metrics.gain_inc_rect,
        "+",
        colors.overlay_bg,
        colors.control_border,
        colors.text_primary,
        12.0,
    );

    let lcd_rect = Rect::new(
        metrics.gain_inc_rect.origin.x + metrics.gain_inc_rect.size.x + 8.0,
        metrics.gain_inc_rect.origin.y,
        64.0,
        metrics.gain_inc_rect.size.y,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: lcd_rect,
        radii: [4.0; 4],
        fill: RoutingMatrixColors::draw2d(colors.lcd_bg),
        stroke: RoutingMatrixColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            lcd_rect.origin.x + 4.0,
            lcd_rect.origin.y + 7.0,
            lcd_rect.size.x - 8.0,
            14.0,
        ),
        format_gain_db(selected.gain_db),
        10.5,
        RoutingMatrixColors::draw2d(colors.lcd_digits),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(
            metrics.gain_slider_rect.origin.x,
            metrics.inspector_rect.origin.y + 10.0,
            72.0,
            14.0,
        ),
        COPY_INSPECTOR_GAIN_LABEL,
        10.5,
        RoutingMatrixColors::draw2d(colors.text_secondary),
    ));

    if cmds.len() > ROUTING_MATRIX_MAX_PRIMITIVES {
        cmds.truncate(ROUTING_MATRIX_MAX_PRIMITIVES);
    }

    let stats = RoutingMatrixRenderStats {
        theme_id,
        primitive_count: cmds.len(),
        active_routes,
        loop_cells: report.loop_cell_count,
        has_feedback_loop: report.has_loop,
    };
    (cmds, stats)
}
