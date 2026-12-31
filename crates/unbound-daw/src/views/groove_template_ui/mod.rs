pub mod copy;

#[cfg(test)]
mod tests;

use unbound_app::ViewBuilder;
use unbound_app::prelude::{Dim, RawNodeDesc, Role};
use unbound_daw_core::groove_pool::GrooveGrid;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::groove_template_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_AXIS_EARLY, COPY_AXIS_LATE, COPY_AXIS_ON_GRID,
    COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE, COPY_PRESET_HEAVY_SWING, COPY_PRESET_LIGHT_SWING,
    COPY_PRESET_MEDIUM_SWING, COPY_PRESET_SHUFFLE, COPY_PRESET_STRAIGHT, COPY_PRESET_VINTAGE_DRUM,
    COPY_SECTION_GRID, COPY_SECTION_OFFSETS, COPY_SECTION_PRESETS, COPY_SECTION_SWING,
    COPY_SECTION_TIMING, COPY_STATUS_GRID_CHANGED, COPY_STATUS_PRESET_APPLIED, COPY_STATUS_READY,
    COPY_STATUS_STEP_DRAG, COPY_STATUS_SWING_DRAG, COPY_STATUS_TIMING_DRAG,
    format_step_offset_badge, format_swing_percent, format_timing_percent, groove_grid_label,
};
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub const GROOVE_STEP_COUNT: usize = 16;
pub const GROOVE_GRID_COUNT: usize = 4;
pub const GROOVE_PRESET_COUNT: usize = 6;
pub const MIN_SWING_PERCENT: f32 = 50.0;
pub const MAX_SWING_PERCENT: f32 = 75.0;
pub const MAX_MICRO_OFFSET_TICKS: i16 = 60;
pub const MIN_VIEW_WIDTH_PX: f32 = 320.0;
pub const MIN_VIEW_HEIGHT_PX: f32 = 240.0;

const GROOVE_GRIDS: [GrooveGrid; GROOVE_GRID_COUNT] = [
    GrooveGrid::Eighth,
    GrooveGrid::Sixteenth,
    GrooveGrid::SixteenthTriplet,
    GrooveGrid::ThirtySecond,
];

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

pub const KEY_GROOVE_TEMPLATE_ROOT: u64 = canvas_key("daw_groove_template_ui_root");
pub const KEY_GROOVE_TEMPLATE_CANVAS: u64 = canvas_key("daw_groove_template_ui_canvas");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GrooveThemeColors {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
    pub control_border: Rgba8,
    pub focus_ring: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub text_on_accent: Rgba8,
    pub accent_primary: Rgba8,
    pub accent_soft: Rgba8,
    pub selection_fill: Rgba8,
    pub selection_border: Rgba8,
    pub grid_major: Rgba8,
    pub grid_minor: Rgba8,
    pub early_bar: Rgba8,
    pub late_bar: Rgba8,
    pub neutral_bar: Rgba8,
    pub lcd_bg: Rgba8,
    pub lcd_border: Rgba8,
    pub lcd_digits: Rgba8,
}

impl GrooveThemeColors {
    #[must_use]
    pub const fn from_tokens(tokens: &StudioThemeTokens) -> Self {
        Self {
            theme_id: tokens.id,
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            border_subtle: tokens.border.subtle,
            border_strong: tokens.border.strong,
            control_border: tokens.border.control_border,
            focus_ring: tokens.border.focus_ring,
            text_primary: tokens.text.primary,
            text_secondary: tokens.text.secondary,
            text_on_accent: tokens.text.on_accent,
            accent_primary: tokens.accent.primary,
            accent_soft: tokens.accent.soft,
            selection_fill: tokens.accent.selection_fill,
            selection_border: tokens.accent.selection_border,
            grid_major: tokens.timeline.grid_bar,
            grid_minor: tokens.timeline.grid_beat,
            early_bar: tokens.waveform.envelope_line,
            late_bar: tokens.timeline.playhead,
            neutral_bar: tokens.border.strong,
            lcd_bg: tokens.lcd.background,
            lcd_border: tokens.lcd.border,
            lcd_digits: tokens.lcd.primary_digits,
        }
    }

    #[must_use]
    pub const fn for_theme(theme_id: DawThemeId) -> Self {
        Self::from_tokens(StudioThemeTokens::for_theme(theme_id))
    }

    #[must_use]
    pub const fn draw2d(color: Rgba8) -> Draw2dColor {
        color.to_draw2d()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GroovePresetId {
    Straight16,
    #[default]
    LightSwing,
    MediumSwing,
    HeavySwing,
    ShuffleTriplet,
    VintageDrum,
}

impl GroovePresetId {
    pub const ALL: [Self; GROOVE_PRESET_COUNT] = [
        Self::Straight16,
        Self::LightSwing,
        Self::MediumSwing,
        Self::HeavySwing,
        Self::ShuffleTriplet,
        Self::VintageDrum,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Straight16 => COPY_PRESET_STRAIGHT,
            Self::LightSwing => COPY_PRESET_LIGHT_SWING,
            Self::MediumSwing => COPY_PRESET_MEDIUM_SWING,
            Self::HeavySwing => COPY_PRESET_HEAVY_SWING,
            Self::ShuffleTriplet => COPY_PRESET_SHUFFLE,
            Self::VintageDrum => COPY_PRESET_VINTAGE_DRUM,
        }
    }

    #[must_use]
    pub const fn default_grid(self) -> GrooveGrid {
        match self {
            Self::ShuffleTriplet => GrooveGrid::SixteenthTriplet,
            Self::Straight16
            | Self::LightSwing
            | Self::MediumSwing
            | Self::HeavySwing
            | Self::VintageDrum => GrooveGrid::Sixteenth,
        }
    }

    #[must_use]
    pub const fn default_swing_percent(self) -> f32 {
        match self {
            Self::Straight16 => 50.0,
            Self::LightSwing => 54.0,
            Self::MediumSwing => 60.0,
            Self::HeavySwing => 66.0,
            Self::ShuffleTriplet => 62.0,
            Self::VintageDrum => 58.0,
        }
    }

    #[must_use]
    pub const fn default_offsets(self) -> [i16; GROOVE_STEP_COUNT] {
        match self {
            Self::Straight16 => [0; GROOVE_STEP_COUNT],
            Self::LightSwing => [0, 10, 0, 10, 0, 10, 0, 10, 0, 10, 0, 10, 0, 10, 0, 10],
            Self::MediumSwing => [0, 24, 0, 24, 0, 24, 0, 24, 0, 24, 0, 24, 0, 24, 0, 24],
            Self::HeavySwing => [0, 38, 0, 38, 0, 38, 0, 38, 0, 38, 0, 38, 0, 38, 0, 38],
            Self::ShuffleTriplet => [0, 14, -8, 0, 16, -6, 0, 14, -8, 4, 18, -6, 0, 14, -8, 4],
            Self::VintageDrum => [0, 32, -4, 36, 2, 34, -2, 38, 0, 32, -4, 36, 3, 33, -2, 40],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GrooveDragTarget {
    #[default]
    None,
    SwingSlider,
    TimingSlider,
    StepBar(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GrooveHitTarget {
    GridButton(GrooveGrid),
    SwingSlider,
    TimingSlider,
    PresetChip(GroovePresetId),
    StepBar(usize),
}

#[derive(Debug, Clone, PartialEq)]
pub enum GrooveTemplateIntent {
    SetGrid(GrooveGrid),
    SetSwingPercent(f32),
    SetTimingAmount(f32),
    ApplyPreset(GroovePresetId),
    SetStepOffset { step: usize, offset_ticks: i16 },
    SelectStep(Option<usize>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct GrooveTemplateState {
    pub grid: GrooveGrid,
    pub swing_percent: f32,
    pub timing_amount: f32,
    pub active_preset: GroovePresetId,
    pub selected_step: Option<usize>,
    pub step_offsets: [i16; GROOVE_STEP_COUNT],
    pub drag_target: GrooveDragTarget,
    pub status_message: String,
}

impl Default for GrooveTemplateState {
    fn default() -> Self {
        Self::from_preset(GroovePresetId::default())
    }
}

impl GrooveTemplateState {
    #[must_use]
    pub fn from_preset(preset: GroovePresetId) -> Self {
        Self {
            grid: preset.default_grid(),
            swing_percent: preset.default_swing_percent(),
            timing_amount: 0.75,
            active_preset: preset,
            selected_step: Some(1),
            step_offsets: preset.default_offsets(),
            drag_target: GrooveDragTarget::None,
            status_message: COPY_STATUS_READY.to_string(),
        }
    }

    pub fn apply_intent(&mut self, intent: &GrooveTemplateIntent) {
        match *intent {
            GrooveTemplateIntent::SetGrid(grid) => {
                self.grid = grid;
                self.status_message = COPY_STATUS_GRID_CHANGED.to_string();
            }
            GrooveTemplateIntent::SetSwingPercent(percent) => {
                if percent.is_finite() {
                    let clamped = percent.clamp(MIN_SWING_PERCENT, MAX_SWING_PERCENT);
                    self.swing_percent = clamped;
                    let offbeat = swing_percent_to_ticks(clamped);
                    let mut idx = 1;
                    while idx < GROOVE_STEP_COUNT {
                        self.step_offsets[idx] = offbeat;
                        idx += 2;
                    }
                }
            }
            GrooveTemplateIntent::SetTimingAmount(ratio) => {
                if ratio.is_finite() {
                    self.timing_amount = ratio.clamp(0.0, 1.0);
                }
            }
            GrooveTemplateIntent::ApplyPreset(preset) => {
                self.active_preset = preset;
                self.grid = preset.default_grid();
                self.swing_percent = preset.default_swing_percent();
                self.step_offsets = preset.default_offsets();
                self.status_message = COPY_STATUS_PRESET_APPLIED.to_string();
            }
            GrooveTemplateIntent::SetStepOffset { step, offset_ticks } => {
                if step < GROOVE_STEP_COUNT {
                    self.selected_step = Some(step);
                    self.step_offsets[step] =
                        offset_ticks.clamp(-MAX_MICRO_OFFSET_TICKS, MAX_MICRO_OFFSET_TICKS);
                    self.status_message = format_step_offset_badge(step, self.step_offsets[step]);
                }
            }
            GrooveTemplateIntent::SelectStep(step) => {
                self.selected_step = step.filter(|idx| *idx < GROOVE_STEP_COUNT);
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GrooveTemplateRenderStats {
    pub header_primitives: usize,
    pub control_primitives: usize,
    pub preset_primitives: usize,
    pub bar_chart_primitives: usize,
    pub footer_primitives: usize,
    pub total_primitives: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GrooveTemplateLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub controls_rect: Rect,
    pub grid_button_rects: [Rect; GROOVE_GRID_COUNT],
    pub swing_track_rect: Rect,
    pub timing_track_rect: Rect,
    pub preset_strip_rect: Rect,
    pub preset_chip_rects: [Rect; GROOVE_PRESET_COUNT],
    pub chart_rect: Rect,
    pub step_bar_rects: [Rect; GROOVE_STEP_COUNT],
    pub zero_line_y: f32,
    pub footer_rect: Rect,
}

impl GrooveTemplateLayout {
    #[must_use]
    pub fn compute(rect: Rect) -> Self {
        let width = if rect.size.x.is_finite() {
            rect.size.x.max(MIN_VIEW_WIDTH_PX)
        } else {
            MIN_VIEW_WIDTH_PX
        };
        let height = if rect.size.y.is_finite() {
            rect.size.y.max(MIN_VIEW_HEIGHT_PX)
        } else {
            MIN_VIEW_HEIGHT_PX
        };
        let x0 = if rect.origin.x.is_finite() {
            rect.origin.x
        } else {
            0.0
        };
        let y0 = if rect.origin.y.is_finite() {
            rect.origin.y
        } else {
            0.0
        };
        let root_rect = Rect::new(x0, y0, width, height);
        let pad = 12.0;
        let inner_x = x0 + pad;
        let inner_w = (width - pad * 2.0).max(160.0);

        let header_h = 46.0;
        let controls_h = 54.0;
        let preset_h = 40.0;
        let footer_h = 30.0;
        let gap = 8.0;

        let header_rect = Rect::new(inner_x, y0 + pad, inner_w, header_h);
        let controls_y = header_rect.origin.y + header_h + gap;
        let controls_rect = Rect::new(inner_x, controls_y, inner_w, controls_h);

        let grid_area_w = (inner_w * 0.42).max(120.0);
        let grid_gap = 6.0;
        let grid_btn_w = ((grid_area_w - 16.0 - grid_gap * (GROOVE_GRID_COUNT as f32 - 1.0))
            / GROOVE_GRID_COUNT as f32)
            .max(24.0);
        let mut grid_button_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); GROOVE_GRID_COUNT];
        let mut gi = 0;
        while gi < GROOVE_GRID_COUNT {
            grid_button_rects[gi] = Rect::new(
                inner_x + 10.0 + gi as f32 * (grid_btn_w + grid_gap),
                controls_y + 22.0,
                grid_btn_w,
                24.0,
            );
            gi += 1;
        }

        let sliders_x = inner_x + grid_area_w + 14.0;
        let sliders_w = (inner_w - grid_area_w - 24.0).max(80.0);
        let single_slider_w = ((sliders_w - 16.0) * 0.5).max(36.0);
        let swing_track_rect = Rect::new(sliders_x, controls_y + 28.0, single_slider_w, 12.0);
        let timing_track_rect = Rect::new(
            sliders_x + single_slider_w + 16.0,
            controls_y + 28.0,
            single_slider_w,
            12.0,
        );

        let preset_y = controls_y + controls_h + gap;
        let preset_strip_rect = Rect::new(inner_x, preset_y, inner_w, preset_h);
        let chip_gap = 6.0;
        let chip_label_w = 72.0;
        let chips_avail_w = (inner_w - chip_label_w - 18.0).max(120.0);
        let chip_w = ((chips_avail_w - chip_gap * (GROOVE_PRESET_COUNT as f32 - 1.0))
            / GROOVE_PRESET_COUNT as f32)
            .max(18.0);
        let mut preset_chip_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); GROOVE_PRESET_COUNT];
        let mut pi = 0;
        while pi < GROOVE_PRESET_COUNT {
            preset_chip_rects[pi] = Rect::new(
                inner_x + chip_label_w + pi as f32 * (chip_w + chip_gap),
                preset_y + 8.0,
                chip_w,
                24.0,
            );
            pi += 1;
        }

        let chart_y = preset_y + preset_h + gap;
        let footer_y = y0 + height - pad - footer_h;
        let chart_h = (footer_y - gap - chart_y).max(60.0);
        let chart_rect = Rect::new(inner_x, chart_y, inner_w, chart_h);
        let footer_rect = Rect::new(inner_x, footer_y, inner_w, footer_h);

        let plot_left = chart_rect.origin.x + 48.0;
        let plot_right = chart_rect.origin.x + chart_rect.size.x - 16.0;
        let plot_w = (plot_right - plot_left).max(64.0);
        let plot_top = chart_rect.origin.y + 26.0;
        let plot_bottom = chart_rect.origin.y + chart_rect.size.y - 24.0;
        let plot_h = (plot_bottom - plot_top).max(24.0);
        let zero_line_y = plot_top + plot_h * 0.5;

        let slot_w = plot_w / GROOVE_STEP_COUNT as f32;
        let bar_gap = (slot_w * 0.22).clamp(2.0, 8.0);
        let bar_w = (slot_w - bar_gap).max(4.0);
        let mut step_bar_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); GROOVE_STEP_COUNT];
        let mut si = 0;
        while si < GROOVE_STEP_COUNT {
            step_bar_rects[si] = Rect::new(
                plot_left + si as f32 * slot_w + bar_gap * 0.5,
                plot_top,
                bar_w,
                plot_h,
            );
            si += 1;
        }

        Self {
            root_rect,
            header_rect,
            controls_rect,
            grid_button_rects,
            swing_track_rect,
            timing_track_rect,
            preset_strip_rect,
            preset_chip_rects,
            chart_rect,
            step_bar_rects,
            zero_line_y,
            footer_rect,
        }
    }

    #[must_use]
    pub fn swing_percent_from_x(&self, x: f32) -> f32 {
        let ratio = normalized_ratio_x(self.swing_track_rect, x);
        MIN_SWING_PERCENT + ratio * (MAX_SWING_PERCENT - MIN_SWING_PERCENT)
    }

    #[must_use]
    pub fn timing_ratio_from_x(&self, x: f32) -> f32 {
        normalized_ratio_x(self.timing_track_rect, x)
    }

    #[must_use]
    pub fn offset_ticks_from_y(&self, step: usize, y: f32) -> i16 {
        let bar = self.step_bar_rects[step.min(GROOVE_STEP_COUNT - 1)];
        let half_h = (bar.size.y * 0.5).max(1.0);
        let raw = ((y - self.zero_line_y) / half_h).clamp(-1.0, 1.0);
        (raw * MAX_MICRO_OFFSET_TICKS as f32).round() as i16
    }
}

pub struct GrooveTemplateView;

impl GrooveTemplateView {
    #[must_use]
    pub fn hit_test(rect: Rect, pos: [f32; 2]) -> Option<GrooveHitTarget> {
        if !pos[0].is_finite() || !pos[1].is_finite() {
            return None;
        }
        let layout = GrooveTemplateLayout::compute(rect);

        let mut gi = 0;
        while gi < GROOVE_GRID_COUNT {
            if rect_contains(layout.grid_button_rects[gi], pos[0], pos[1]) {
                return Some(GrooveHitTarget::GridButton(GROOVE_GRIDS[gi]));
            }
            gi += 1;
        }

        if rect_contains_padded(layout.swing_track_rect, pos[0], pos[1], 6.0, 10.0) {
            return Some(GrooveHitTarget::SwingSlider);
        }

        if rect_contains_padded(layout.timing_track_rect, pos[0], pos[1], 6.0, 10.0) {
            return Some(GrooveHitTarget::TimingSlider);
        }

        let mut pi = 0;
        while pi < GROOVE_PRESET_COUNT {
            if rect_contains(layout.preset_chip_rects[pi], pos[0], pos[1]) {
                return Some(GrooveHitTarget::PresetChip(GroovePresetId::ALL[pi]));
            }
            pi += 1;
        }

        let mut si = 0;
        while si < GROOVE_STEP_COUNT {
            if rect_contains(layout.step_bar_rects[si], pos[0], pos[1]) {
                return Some(GrooveHitTarget::StepBar(si));
            }
            si += 1;
        }

        None
    }

    pub fn handle_pointer_down(
        rect: Rect,
        pos: [f32; 2],
        state: &mut GrooveTemplateState,
    ) -> Vec<GrooveTemplateIntent> {
        let mut intents = Vec::new();
        let Some(target) = Self::hit_test(rect, pos) else {
            return intents;
        };
        let layout = GrooveTemplateLayout::compute(rect);

        match target {
            GrooveHitTarget::GridButton(grid) => {
                let intent = GrooveTemplateIntent::SetGrid(grid);
                state.apply_intent(&intent);
                intents.push(intent);
            }
            GrooveHitTarget::SwingSlider => {
                state.drag_target = GrooveDragTarget::SwingSlider;
                state.status_message = COPY_STATUS_SWING_DRAG.to_string();
                let percent = layout.swing_percent_from_x(pos[0]);
                let intent = GrooveTemplateIntent::SetSwingPercent(percent);
                state.apply_intent(&intent);
                intents.push(intent);
            }
            GrooveHitTarget::TimingSlider => {
                state.drag_target = GrooveDragTarget::TimingSlider;
                state.status_message = COPY_STATUS_TIMING_DRAG.to_string();
                let ratio = layout.timing_ratio_from_x(pos[0]);
                let intent = GrooveTemplateIntent::SetTimingAmount(ratio);
                state.apply_intent(&intent);
                intents.push(intent);
            }
            GrooveHitTarget::PresetChip(preset) => {
                let intent = GrooveTemplateIntent::ApplyPreset(preset);
                state.apply_intent(&intent);
                intents.push(intent);
            }
            GrooveHitTarget::StepBar(step) => {
                state.drag_target = GrooveDragTarget::StepBar(step);
                state.status_message = COPY_STATUS_STEP_DRAG.to_string();
                let offset_ticks = layout.offset_ticks_from_y(step, pos[1]);
                let intent = GrooveTemplateIntent::SetStepOffset { step, offset_ticks };
                state.apply_intent(&intent);
                intents.push(intent);
            }
        }

        intents
    }

    pub fn handle_pointer_move(
        rect: Rect,
        pos: [f32; 2],
        state: &mut GrooveTemplateState,
    ) -> Vec<GrooveTemplateIntent> {
        if !pos[0].is_finite() || !pos[1].is_finite() {
            return Vec::new();
        }
        let layout = GrooveTemplateLayout::compute(rect);
        let mut intents = Vec::new();

        match state.drag_target {
            GrooveDragTarget::None => {}
            GrooveDragTarget::SwingSlider => {
                let percent = layout.swing_percent_from_x(pos[0]);
                let intent = GrooveTemplateIntent::SetSwingPercent(percent);
                state.apply_intent(&intent);
                intents.push(intent);
            }
            GrooveDragTarget::TimingSlider => {
                let ratio = layout.timing_ratio_from_x(pos[0]);
                let intent = GrooveTemplateIntent::SetTimingAmount(ratio);
                state.apply_intent(&intent);
                intents.push(intent);
            }
            GrooveDragTarget::StepBar(step) => {
                let offset_ticks = layout.offset_ticks_from_y(step, pos[1]);
                let intent = GrooveTemplateIntent::SetStepOffset { step, offset_ticks };
                state.apply_intent(&intent);
                intents.push(intent);
            }
        }

        intents
    }

    pub fn handle_pointer_up(state: &mut GrooveTemplateState) {
        if state.drag_target != GrooveDragTarget::None {
            state.drag_target = GrooveDragTarget::None;
            state.status_message = COPY_STATUS_READY.to_string();
        }
    }

    pub fn render_with_stats(
        cmds: &mut Vec<Draw2dCommand>,
        rect: Rect,
        theme: &StudioThemeTokens,
        state: &GrooveTemplateState,
    ) -> GrooveTemplateRenderStats {
        let start_len = cmds.len();
        let layout = GrooveTemplateLayout::compute(rect);
        let colors = GrooveThemeColors::from_tokens(theme);

        let header_primitives = push_header(&layout, &colors, state, cmds);
        let control_primitives = push_controls(&layout, &colors, state, cmds);
        let preset_primitives = push_presets(&layout, &colors, state, cmds);
        let bar_chart_primitives = push_bar_chart(&layout, &colors, state, cmds);
        let footer_primitives = push_footer(&layout, &colors, state, cmds);

        GrooveTemplateRenderStats {
            header_primitives,
            control_primitives,
            preset_primitives,
            bar_chart_primitives,
            footer_primitives,
            total_primitives: cmds.len().saturating_sub(start_len),
        }
    }
}

#[must_use]
pub fn build_groove_template_commands(
    rect: Rect,
    theme_id: DawThemeId,
    state: &GrooveTemplateState,
) -> Vec<Draw2dCommand> {
    let theme = StudioThemeTokens::for_theme(theme_id);
    let mut cmds = Vec::with_capacity(220);
    let _ = GrooveTemplateView::render_with_stats(&mut cmds, rect, theme, state);
    cmds
}

pub fn build_groove_template_view(
    theme: &StudioThemeTokens,
    state: &GrooveTemplateState,
    width_px: f32,
    height_px: f32,
    view: &mut ViewBuilder<'_>,
) -> GrooveTemplateRenderStats {
    let rect = Rect::new(
        0.0,
        0.0,
        width_px.max(MIN_VIEW_WIDTH_PX),
        height_px.max(MIN_VIEW_HEIGHT_PX),
    );
    let colors = GrooveThemeColors::from_tokens(theme);
    let mut cmds = Vec::with_capacity(220);
    let stats = GrooveTemplateView::render_with_stats(&mut cmds, rect, theme, state);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(rect.size.x))
        .height(Dim::px(rect.size.y))
        .fill_rgba(colors.canvas_bg.to_rgba_array());

    view.container(KEY_GROOVE_TEMPLATE_ROOT, root_desc, |root| {
        root.canvas_draw_list(
            KEY_GROOVE_TEMPLATE_CANVAS,
            Some(Vec2::new(rect.size.x, rect.size.y)),
            cmds,
        );
        root.declare_semantic(KEY_GROOVE_TEMPLATE_ROOT, Role::Group, COPY_ACC_ROOT);
        root.declare_semantic(KEY_GROOVE_TEMPLATE_CANVAS, Role::Group, COPY_ACC_CANVAS);
    });

    stats
}

fn push_header(
    layout: &GrooveTemplateLayout,
    colors: &GrooveThemeColors,
    state: &GrooveTemplateState,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.root_rect,
        radii: [0.0; 4],
        fill: GrooveThemeColors::draw2d(colors.canvas_bg),
        stroke: GrooveThemeColors::draw2d(colors.canvas_bg),
        stroke_width: 0.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.header_rect,
        radii: [8.0; 4],
        fill: GrooveThemeColors::draw2d(colors.panel_bg),
        stroke: GrooveThemeColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.header_rect.origin.x + 12.0,
            layout.header_rect.origin.y + 6.0,
            240.0,
            18.0,
        ),
        COPY_PANEL_TITLE,
        14.0,
        GrooveThemeColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.header_rect.origin.x + 12.0,
            layout.header_rect.origin.y + 25.0,
            320.0,
            14.0,
        ),
        COPY_PANEL_SUBTITLE,
        10.0,
        GrooveThemeColors::draw2d(colors.text_secondary),
    ));

    let badge_w = 136.0;
    let badge_rect = Rect::new(
        layout.header_rect.origin.x + layout.header_rect.size.x - badge_w - 12.0,
        layout.header_rect.origin.y + 10.0,
        badge_w,
        26.0,
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: badge_rect,
        radii: [5.0; 4],
        fill: GrooveThemeColors::draw2d(colors.lcd_bg),
        stroke: GrooveThemeColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let readout = format!(
        "{} · {}",
        groove_grid_label(state.grid),
        format_swing_percent(state.swing_percent)
    );
    cmds.push(Draw2dCommand::text(
        Rect::new(
            badge_rect.origin.x + 8.0,
            badge_rect.origin.y + 6.0,
            badge_w - 16.0,
            14.0,
        ),
        readout,
        10.5,
        GrooveThemeColors::draw2d(colors.lcd_digits),
    ));
    cmds.len().saturating_sub(start)
}

fn push_controls(
    layout: &GrooveTemplateLayout,
    colors: &GrooveThemeColors,
    state: &GrooveTemplateState,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.controls_rect,
        radii: [8.0; 4],
        fill: GrooveThemeColors::draw2d(colors.panel_bg),
        stroke: GrooveThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.controls_rect.origin.x + 12.0,
            layout.controls_rect.origin.y + 6.0,
            120.0,
            14.0,
        ),
        COPY_SECTION_GRID,
        10.0,
        GrooveThemeColors::draw2d(colors.text_secondary),
    ));

    let mut gi = 0;
    while gi < GROOVE_GRID_COUNT {
        let grid = GROOVE_GRIDS[gi];
        let btn = layout.grid_button_rects[gi];
        let active = state.grid == grid;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: btn,
            radii: [5.0; 4],
            fill: GrooveThemeColors::draw2d(if active {
                colors.accent_primary
            } else {
                colors.card_bg
            }),
            stroke: GrooveThemeColors::draw2d(if active {
                colors.focus_ring
            } else {
                colors.control_border
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(btn.origin.x + 4.0, btn.origin.y + 5.0, btn.size.x - 8.0, 14.0),
            groove_grid_label(grid),
            10.0,
            GrooveThemeColors::draw2d(if active {
                colors.text_on_accent
            } else {
                colors.text_primary
            }),
        ));
        gi += 1;
    }

    let swing_ratio = ((state.swing_percent - MIN_SWING_PERCENT)
        / (MAX_SWING_PERCENT - MIN_SWING_PERCENT))
        .clamp(0.0, 1.0);
    push_slider(
        layout.swing_track_rect,
        swing_ratio,
        COPY_SECTION_SWING,
        &format_swing_percent(state.swing_percent),
        colors,
        cmds,
    );

    push_slider(
        layout.timing_track_rect,
        state.timing_amount.clamp(0.0, 1.0),
        COPY_SECTION_TIMING,
        &format_timing_percent(state.timing_amount),
        colors,
        cmds,
    );

    cmds.len().saturating_sub(start)
}

fn push_slider(
    track: Rect,
    ratio: f32,
    label: &str,
    value_text: &str,
    colors: &GrooveThemeColors,
    cmds: &mut Vec<Draw2dCommand>,
) {
    cmds.push(Draw2dCommand::text(
        Rect::new(track.origin.x, track.origin.y - 20.0, track.size.x * 0.65, 14.0),
        label,
        10.0,
        GrooveThemeColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            track.origin.x + track.size.x * 0.65,
            track.origin.y - 20.0,
            track.size.x * 0.35,
            14.0,
        ),
        value_text,
        10.0,
        GrooveThemeColors::draw2d(colors.lcd_digits),
    ));
    cmds.push(Draw2dCommand::RoundedRect {
        rect: track,
        radii: [6.0; 4],
        fill: GrooveThemeColors::draw2d(colors.card_bg),
        stroke: GrooveThemeColors::draw2d(colors.control_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let fill_w = (track.size.x * ratio.clamp(0.0, 1.0)).max(6.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(track.origin.x, track.origin.y, fill_w, track.size.y),
        radii: [6.0; 4],
        fill: GrooveThemeColors::draw2d(colors.accent_primary),
        stroke: GrooveThemeColors::draw2d(colors.selection_border),
        stroke_width: 0.5,
        opacity: 1.0,
    });
    let thumb_x = track.origin.x + track.size.x * ratio.clamp(0.0, 1.0);
    cmds.push(Draw2dCommand::Circle {
        center: Vec2::new(thumb_x, track.origin.y + track.size.y * 0.5),
        radius: 7.0,
        fill: GrooveThemeColors::draw2d(colors.focus_ring),
        stroke: GrooveThemeColors::draw2d(colors.panel_bg),
        stroke_width: 1.5,
        opacity: 1.0,
    });
}

fn push_presets(
    layout: &GrooveTemplateLayout,
    colors: &GrooveThemeColors,
    state: &GrooveTemplateState,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.preset_strip_rect,
        radii: [8.0; 4],
        fill: GrooveThemeColors::draw2d(colors.panel_bg),
        stroke: GrooveThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.preset_strip_rect.origin.x + 12.0,
            layout.preset_strip_rect.origin.y + 13.0,
            56.0,
            14.0,
        ),
        COPY_SECTION_PRESETS,
        10.0,
        GrooveThemeColors::draw2d(colors.text_secondary),
    ));

    let mut pi = 0;
    while pi < GROOVE_PRESET_COUNT {
        let preset = GroovePresetId::ALL[pi];
        let chip = layout.preset_chip_rects[pi];
        let active = state.active_preset == preset;
        cmds.push(Draw2dCommand::RoundedRect {
            rect: chip,
            radii: [5.0; 4],
            fill: GrooveThemeColors::draw2d(if active {
                colors.selection_fill
            } else {
                colors.card_bg
            }),
            stroke: GrooveThemeColors::draw2d(if active {
                colors.selection_border
            } else {
                colors.control_border
            }),
            stroke_width: 1.0,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(chip.origin.x + 4.0, chip.origin.y + 5.0, chip.size.x - 8.0, 14.0),
            preset.label(),
            9.5,
            GrooveThemeColors::draw2d(if active {
                colors.accent_primary
            } else {
                colors.text_primary
            }),
        ));
        pi += 1;
    }

    cmds.len().saturating_sub(start)
}

fn push_bar_chart(
    layout: &GrooveTemplateLayout,
    colors: &GrooveThemeColors,
    state: &GrooveTemplateState,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.chart_rect,
        radii: [8.0; 4],
        fill: GrooveThemeColors::draw2d(colors.panel_bg),
        stroke: GrooveThemeColors::draw2d(colors.border_strong),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.chart_rect.origin.x + 12.0,
            layout.chart_rect.origin.y + 7.0,
            140.0,
            14.0,
        ),
        COPY_SECTION_OFFSETS,
        10.5,
        GrooveThemeColors::draw2d(colors.text_primary),
    ));

    let axis_x = layout.chart_rect.origin.x + 12.0;
    let top_y = layout.step_bar_rects[0].origin.y;
    let bottom_y = top_y + layout.step_bar_rects[0].size.y;
    cmds.push(Draw2dCommand::text(
        Rect::new(axis_x, top_y, 32.0, 12.0),
        COPY_AXIS_EARLY,
        9.0,
        GrooveThemeColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(axis_x, layout.zero_line_y - 6.0, 32.0, 12.0),
        COPY_AXIS_ON_GRID,
        9.0,
        GrooveThemeColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(axis_x, bottom_y - 12.0, 32.0, 12.0),
        COPY_AXIS_LATE,
        9.0,
        GrooveThemeColors::draw2d(colors.text_secondary),
    ));

    let line_x0 = layout.step_bar_rects[0].origin.x - 4.0;
    let line_x1 = layout.step_bar_rects[GROOVE_STEP_COUNT - 1].origin.x
        + layout.step_bar_rects[GROOVE_STEP_COUNT - 1].size.x
        + 4.0;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(line_x0, layout.zero_line_y),
        end: Vec2::new(line_x1, layout.zero_line_y),
        color: GrooveThemeColors::draw2d(colors.grid_major),
        width: 1.5,
        opacity: 0.9,
    });

    let mut si = 0;
    while si < GROOVE_STEP_COUNT {
        let slot = layout.step_bar_rects[si];
        let offset = state.step_offsets[si];
        let selected = state.selected_step == Some(si);
        let beat_marker = si % 4 == 0;

        cmds.push(Draw2dCommand::RoundedRect {
            rect: slot,
            radii: [3.0; 4],
            fill: GrooveThemeColors::draw2d(if selected {
                colors.accent_soft
            } else {
                colors.card_bg
            }),
            stroke: GrooveThemeColors::draw2d(if selected {
                colors.focus_ring
            } else if beat_marker {
                colors.border_strong
            } else {
                colors.border_subtle
            }),
            stroke_width: if selected { 1.5 } else { 0.8 },
            opacity: 1.0,
        });

        let half_h = (slot.size.y * 0.5).max(1.0);
        let norm = (offset as f32 / MAX_MICRO_OFFSET_TICKS as f32).clamp(-1.0, 1.0);
        let mag_h = (norm.abs() * half_h).max(3.0);
        let bar_y = if norm < 0.0 {
            layout.zero_line_y - mag_h
        } else if norm > 0.0 {
            layout.zero_line_y
        } else {
            layout.zero_line_y - 1.5
        };
        let bar_color = if offset < 0 {
            colors.early_bar
        } else if offset > 0 {
            colors.late_bar
        } else {
            colors.neutral_bar
        };
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(slot.origin.x + 2.0, bar_y, (slot.size.x - 4.0).max(2.0), mag_h),
            radii: [2.0; 4],
            fill: GrooveThemeColors::draw2d(bar_color),
            stroke: GrooveThemeColors::draw2d(if selected {
                colors.focus_ring
            } else {
                bar_color
            }),
            stroke_width: if selected { 1.0 } else { 0.0 },
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(slot.origin.x, bottom_y + 4.0, slot.size.x, 12.0),
            format!("{}", si + 1),
            8.5,
            GrooveThemeColors::draw2d(if selected {
                colors.accent_primary
            } else if beat_marker {
                colors.text_primary
            } else {
                colors.text_secondary
            }),
        ));
        si += 1;
    }

    cmds.len().saturating_sub(start)
}

fn push_footer(
    layout: &GrooveTemplateLayout,
    colors: &GrooveThemeColors,
    state: &GrooveTemplateState,
    cmds: &mut Vec<Draw2dCommand>,
) -> usize {
    let start = cmds.len();
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.footer_rect,
        radii: [6.0; 4],
        fill: GrooveThemeColors::draw2d(colors.panel_bg),
        stroke: GrooveThemeColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.footer_rect.origin.x + 12.0,
            layout.footer_rect.origin.y + 8.0,
            (layout.footer_rect.size.x - 180.0).max(80.0),
            14.0,
        ),
        state.status_message.as_str(),
        10.0,
        GrooveThemeColors::draw2d(colors.text_secondary),
    ));
    if let Some(step) = state.selected_step {
        if step < GROOVE_STEP_COUNT {
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    layout.footer_rect.origin.x + layout.footer_rect.size.x - 156.0,
                    layout.footer_rect.origin.y + 8.0,
                    144.0,
                    14.0,
                ),
                format_step_offset_badge(step, state.step_offsets[step]),
                10.0,
                GrooveThemeColors::draw2d(colors.lcd_digits),
            ));
        }
    }
    cmds.len().saturating_sub(start)
}

fn swing_percent_to_ticks(percent: f32) -> i16 {
    let ratio = ((percent - MIN_SWING_PERCENT) / (MAX_SWING_PERCENT - MIN_SWING_PERCENT))
        .clamp(0.0, 1.0);
    (ratio * MAX_MICRO_OFFSET_TICKS as f32).round() as i16
}

fn normalized_ratio_x(rect: Rect, x: f32) -> f32 {
    if !x.is_finite() || rect.size.x <= 1.0 {
        return 0.0;
    }
    ((x - rect.origin.x) / rect.size.x).clamp(0.0, 1.0)
}

fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}

fn rect_contains_padded(rect: Rect, x: f32, y: f32, pad_x: f32, pad_y: f32) -> bool {
    x >= rect.origin.x - pad_x
        && x <= rect.origin.x + rect.size.x + pad_x
        && y >= rect.origin.y - pad_y
        && y <= rect.origin.y + rect.size.y + pad_y
}
