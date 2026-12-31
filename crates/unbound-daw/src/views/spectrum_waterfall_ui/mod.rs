pub mod copy;

#[cfg(test)]
mod tests;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::spectrum_waterfall_ui::copy::{
    COPY_AXIS_FREQ, COPY_AXIS_LEVEL, COPY_AXIS_TIME, COPY_DEMO_TRACK_BASS, COPY_DEMO_TRACK_DRUMS,
    COPY_DEMO_TRACK_MASTER, COPY_DEMO_TRACK_VOCAL, COPY_EMPTY_OVERLAY_HINT,
    COPY_EMPTY_WATERFALL_HINT, COPY_LEGEND_HEADING, COPY_MODE_DUAL, COPY_MODE_OVERLAY,
    COPY_MODE_WATERFALL, COPY_OVERLAY_HEADING, COPY_TOGGLE_FREEZE, COPY_TOGGLE_FROZEN,
    COPY_TOGGLE_GRID, COPY_TOGGLE_PEAK_HOLD, COPY_TRACK_STATE_HIDDEN, COPY_TRACK_STATE_MUTED,
    COPY_TRACK_STATE_SOLO, COPY_TRACK_STATE_VISIBLE, COPY_VIEW_TITLE, COPY_WATERFALL_HEADING,
    format_db_readout, format_freq_readout, format_overlay_summary, format_status_line,
    format_time_readout, format_waterfall_summary,
};
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub use copy::UI_COPY_CATALOG;

pub type Draw2dContext = Vec<Draw2dCommand>;
pub type Draw2dRect = Rect;

pub const WATERFALL_BANDS: usize = 32;
pub const MAX_RENDERED_SLICES: usize = 20;
pub const MAX_OVERLAY_TRACKS: usize = 8;
pub const DEFAULT_MAX_HISTORY_SLICES: usize = 64;
pub const DEFAULT_FLOOR_DB: f32 = -96.0;
pub const DEFAULT_CEILING_DB: f32 = 0.0;

pub const MAX_HEADER_PRIMITIVES: usize = 32;
pub const MAX_WATERFALL_PRIMITIVES: usize = 160;
pub const MAX_OVERLAY_PRIMITIVES: usize = 128;
pub const MAX_LEGEND_PRIMITIVES: usize = 64;
pub const SPECTRUM_WATERFALL_MAX_PRIMITIVES: usize = 384;

const FREQ_MIN_HZ: f32 = 20.0;
const FREQ_MAX_HZ: f32 = 20_000.0;

const FREQ_TICKS: [(f32, f32); 5] = [
    (0.0, 20.0),
    (0.25, 100.0),
    (0.5, 630.0),
    (0.75, 3_500.0),
    (1.0, 20_000.0),
];

const DB_TICKS: [f32; 4] = [0.0, 0.33, 0.66, 1.0];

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

pub const KEY_SPECTRUM_WATERFALL_ROOT: u64 = canvas_key("daw_spectrum_waterfall_root");
pub const KEY_SPECTRUM_WATERFALL_CANVAS: u64 = canvas_key("daw_spectrum_waterfall_canvas");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SpectrumWaterfallViewMode {
    Waterfall,
    MultiTrackOverlay,
    #[default]
    DualSplit,
}

impl SpectrumWaterfallViewMode {
    pub const ALL: [Self; 3] = [Self::Waterfall, Self::MultiTrackOverlay, Self::DualSplit];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Waterfall => COPY_MODE_WATERFALL,
            Self::MultiTrackOverlay => COPY_MODE_OVERLAY,
            Self::DualSplit => COPY_MODE_DUAL,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpectrumBandSlice {
    pub time_ms: f64,
    pub band_db: [f32; WATERFALL_BANDS],
}

impl SpectrumBandSlice {
    #[must_use]
    pub fn new(time_ms: f64, band_db: [f32; WATERFALL_BANDS]) -> Self {
        let safe_time = if time_ms.is_finite() && time_ms >= 0.0 {
            time_ms
        } else {
            0.0
        };
        Self {
            time_ms: safe_time,
            band_db,
        }
    }

    #[must_use]
    pub fn peak_db(&self) -> f32 {
        let mut peak = DEFAULT_FLOOR_DB;
        for &db in &self.band_db {
            if db.is_finite() && db > peak {
                peak = db;
            }
        }
        peak
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackSpectrumCurve {
    pub track_id: u32,
    pub label: String,
    pub color_slot: usize,
    pub band_db: [f32; WATERFALL_BANDS],
    pub peak_db: [f32; WATERFALL_BANDS],
    pub visible: bool,
    pub solo: bool,
    pub muted: bool,
}

impl TrackSpectrumCurve {
    #[must_use]
    pub fn new(
        track_id: u32,
        label: String,
        color_slot: usize,
        band_db: [f32; WATERFALL_BANDS],
    ) -> Self {
        Self {
            track_id,
            label,
            color_slot,
            band_db,
            peak_db: band_db,
            visible: true,
            solo: false,
            muted: false,
        }
    }

    pub fn update_bands(&mut self, next_db: [f32; WATERFALL_BANDS], decay_db: f32) {
        let safe_decay = if decay_db.is_finite() && decay_db >= 0.0 {
            decay_db
        } else {
            0.0
        };
        for i in 0..WATERFALL_BANDS {
            let val = if next_db[i].is_finite() {
                next_db[i]
            } else {
                DEFAULT_FLOOR_DB
            };
            self.band_db[i] = val;
            let decayed = self.peak_db[i] - safe_decay;
            self.peak_db[i] = if val > decayed { val } else { decayed };
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpectrumWaterfallState {
    pub mode: SpectrumWaterfallViewMode,
    pub slices: Vec<SpectrumBandSlice>,
    pub tracks: Vec<TrackSpectrumCurve>,
    pub max_history_slices: usize,
    pub floor_db: f32,
    pub ceiling_db: f32,
    pub smoothing: f32,
    pub show_peak_hold: bool,
    pub show_grid: bool,
    pub frozen: bool,
    pub selected_track_id: Option<u32>,
    pub hover_band_index: Option<usize>,
}

impl Default for SpectrumWaterfallState {
    fn default() -> Self {
        Self::new()
    }
}

impl SpectrumWaterfallState {
    #[must_use]
    pub fn new() -> Self {
        Self {
            mode: SpectrumWaterfallViewMode::DualSplit,
            slices: Vec::new(),
            tracks: Vec::new(),
            max_history_slices: DEFAULT_MAX_HISTORY_SLICES,
            floor_db: DEFAULT_FLOOR_DB,
            ceiling_db: DEFAULT_CEILING_DB,
            smoothing: 0.35,
            show_peak_hold: true,
            show_grid: true,
            frozen: false,
            selected_track_id: None,
            hover_band_index: None,
        }
    }

    pub fn push_slice(&mut self, slice: SpectrumBandSlice) {
        if self.frozen {
            return;
        }
        let cap = self.max_history_slices.max(1);
        if self.slices.len() >= cap {
            let overflow = self.slices.len() + 1 - cap;
            self.slices.drain(0..overflow);
        }
        self.slices.push(slice);
    }

    pub fn clear_history(&mut self) {
        self.slices.clear();
    }

    pub fn push_track(&mut self, track: TrackSpectrumCurve) {
        if self.tracks.len() >= MAX_OVERLAY_TRACKS {
            return;
        }
        if let Some(existing) = self
            .tracks
            .iter_mut()
            .find(|t| t.track_id == track.track_id)
        {
            *existing = track;
        } else {
            self.tracks.push(track);
        }
    }

    pub fn toggle_track_visibility(&mut self, track_id: u32) -> Option<bool> {
        let track = self.tracks.iter_mut().find(|t| t.track_id == track_id)?;
        track.visible = !track.visible;
        Some(track.visible)
    }

    pub fn toggle_track_solo(&mut self, track_id: u32) -> Option<bool> {
        let track = self.tracks.iter_mut().find(|t| t.track_id == track_id)?;
        track.solo = !track.solo;
        Some(track.solo)
    }

    pub fn set_mode(&mut self, mode: SpectrumWaterfallViewMode) {
        self.mode = mode;
    }

    pub fn toggle_freeze(&mut self) -> bool {
        self.frozen = !self.frozen;
        self.frozen
    }

    pub fn toggle_peak_hold(&mut self) -> bool {
        self.show_peak_hold = !self.show_peak_hold;
        self.show_peak_hold
    }

    pub fn toggle_grid(&mut self) -> bool {
        self.show_grid = !self.show_grid;
        self.show_grid
    }

    #[must_use]
    pub fn visible_tracks(&self) -> Vec<&TrackSpectrumCurve> {
        let any_solo = self.tracks.iter().any(|t| t.solo && t.visible);
        self.tracks
            .iter()
            .filter(|t| t.visible && !t.muted && (!any_solo || t.solo))
            .collect()
    }

    #[must_use]
    pub fn current_peak_db(&self) -> f32 {
        let mut peak = self.floor_db;
        for slice in self.slices.last().into_iter() {
            let sp = slice.peak_db();
            if sp > peak {
                peak = sp;
            }
        }
        for track in self.visible_tracks() {
            for &db in &track.band_db {
                if db.is_finite() && db > peak {
                    peak = db;
                }
            }
        }
        peak
    }

    #[must_use]
    pub fn demo_state() -> Self {
        let mut state = Self::new();
        for s in 0..16_usize {
            let time_ms = (s as f64) * 120.0;
            let mut bands = [DEFAULT_FLOOR_DB; WATERFALL_BANDS];
            for (b, slot) in bands.iter_mut().enumerate() {
                let fn_idx = b as f32 / (WATERFALL_BANDS - 1) as f32;
                let phase = s as f32 * 0.42 + fn_idx * 4.2;
                let wave = phase.sin() * 14.0 + (phase * 0.5).cos() * 8.0;
                let tilt = -fn_idx * 26.0;
                let decay = -(s as f32) * 1.4;
                *slot = (-26.0 + wave + tilt + decay).clamp(DEFAULT_FLOOR_DB, -1.5);
            }
            state.push_slice(SpectrumBandSlice::new(time_ms, bands));
        }

        let track_defs = [
            (1_u32, COPY_DEMO_TRACK_MASTER, 0_usize, 0.0_f32, 1.0_f32),
            (2_u32, COPY_DEMO_TRACK_DRUMS, 1_usize, 2.2_f32, 0.8_f32),
            (3_u32, COPY_DEMO_TRACK_BASS, 2_usize, 4.4_f32, 0.6_f32),
            (4_u32, COPY_DEMO_TRACK_VOCAL, 3_usize, 6.2_f32, 1.2_f32),
        ];
        for (track_id, label, color_slot, shift, scale) in track_defs {
            let mut bands = [DEFAULT_FLOOR_DB; WATERFALL_BANDS];
            let mut peaks = [DEFAULT_FLOOR_DB; WATERFALL_BANDS];
            for b in 0..WATERFALL_BANDS {
                let fn_idx = b as f32 / (WATERFALL_BANDS - 1) as f32;
                let lobe = (-((fn_idx - (0.2 + shift * 0.08)).powi(2)) * 14.0).exp() * 34.0;
                let ripple = (fn_idx * 9.0 + shift).sin() * 7.0 * scale;
                let val = (-52.0 + lobe + ripple - fn_idx * 18.0).clamp(DEFAULT_FLOOR_DB, -1.0);
                bands[b] = val;
                peaks[b] = (val + 4.5).clamp(DEFAULT_FLOOR_DB, 0.0);
            }
            let mut curve = TrackSpectrumCurve::new(track_id, label.to_string(), color_slot, bands);
            curve.peak_db = peaks;
            state.push_track(curve);
        }
        state.selected_track_id = Some(1);
        state
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpectrumWaterfallEvent {
    SelectMode(SpectrumWaterfallViewMode),
    ToggleFreeze(bool),
    TogglePeakHold(bool),
    ToggleGrid(bool),
    ToggleTrackVisible { track_id: u32, visible: bool },
    SelectTrack(u32),
    HoverBand(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpectrumWaterfallColors {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub header_bg: Rgba8,
    pub plot_bg: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
    pub focus_ring: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub text_disabled: Rgba8,
    pub text_on_accent: Rgba8,
    pub accent_primary: Rgba8,
    pub accent_soft: Rgba8,
    pub selection_fill: Rgba8,
    pub selection_border: Rgba8,
    pub grid_major: Rgba8,
    pub grid_minor: Rgba8,
    pub lcd_bg: Rgba8,
    pub lcd_border: Rgba8,
    pub lcd_digits: Rgba8,
    pub waterfall_low: Rgba8,
    pub waterfall_mid: Rgba8,
    pub waterfall_high: Rgba8,
    pub peak_hold: Rgba8,
    pub meter_track_bg: Rgba8,
    pub meter_segment_off: Rgba8,
    pub status_success: Rgba8,
    pub status_warning: Rgba8,
    pub status_error: Rgba8,
    pub track_swatches: [Rgba8; MAX_OVERLAY_TRACKS],
}

impl SpectrumWaterfallColors {
    #[must_use]
    pub const fn from_tokens(tokens: &StudioThemeTokens) -> Self {
        Self {
            theme_id: tokens.id,
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            header_bg: tokens.surface.panel,
            plot_bg: tokens.surface.canvas,
            border_subtle: tokens.border.subtle,
            border_strong: tokens.border.strong,
            focus_ring: tokens.border.focus_ring,
            text_primary: tokens.text.primary,
            text_secondary: tokens.text.secondary,
            text_disabled: tokens.text.disabled,
            text_on_accent: tokens.text.on_accent,
            accent_primary: tokens.accent.primary,
            accent_soft: tokens.accent.soft,
            selection_fill: tokens.accent.selection_fill,
            selection_border: tokens.accent.selection_border,
            grid_major: tokens.timeline.grid_bar,
            grid_minor: tokens.timeline.grid_beat,
            lcd_bg: tokens.lcd.background,
            lcd_border: tokens.lcd.border,
            lcd_digits: tokens.lcd.primary_digits,
            waterfall_low: tokens.acoustic_meter.green,
            waterfall_mid: tokens.acoustic_meter.yellow,
            waterfall_high: tokens.acoustic_meter.red,
            peak_hold: tokens.acoustic_meter.peak_hold,
            meter_track_bg: tokens.acoustic_meter.track_bg,
            meter_segment_off: tokens.acoustic_meter.segment_off,
            status_success: tokens.status.success,
            status_warning: tokens.status.warning,
            status_error: tokens.status.error,
            track_swatches: [
                tokens.track_swatch(0).accent_bar,
                tokens.track_swatch(1).accent_bar,
                tokens.track_swatch(2).accent_bar,
                tokens.track_swatch(3).accent_bar,
                tokens.track_swatch(4).accent_bar,
                tokens.track_swatch(5).accent_bar,
                tokens.track_swatch(6).accent_bar,
                tokens.track_swatch(7).accent_bar,
            ],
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

    #[must_use]
    pub const fn track_color(&self, slot: usize) -> Rgba8 {
        self.track_swatches[slot % MAX_OVERLAY_TRACKS]
    }

    #[must_use]
    pub fn waterfall_ridge_color(&self, depth_norm: f32, energy_norm: f32) -> Rgba8 {
        let energy = clamp01(energy_norm);
        let energy_color = if energy < 0.5 {
            blend_rgba8(self.waterfall_low, self.waterfall_mid, energy * 2.0)
        } else {
            blend_rgba8(
                self.waterfall_mid,
                self.waterfall_high,
                (energy - 0.5) * 2.0,
            )
        };
        let depth_fade = (1.0 - clamp01(depth_norm)) * 0.35;
        blend_rgba8(energy_color, self.accent_primary, depth_fade)
    }

    #[must_use]
    pub fn waterfall_skirt_color(&self, depth_norm: f32) -> Rgba8 {
        let depth = clamp01(depth_norm);
        blend_rgba8(self.canvas_bg, self.panel_bg, 0.35 + depth * 0.45).with_alpha(228)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpectrumWaterfallLayout {
    pub root_rect: Draw2dRect,
    pub header_rect: Draw2dRect,
    pub mode_tab_rects: [Draw2dRect; 3],
    pub toggle_freeze_rect: Draw2dRect,
    pub toggle_peak_rect: Draw2dRect,
    pub toggle_grid_rect: Draw2dRect,
    pub waterfall_rect: Option<Draw2dRect>,
    pub overlay_rect: Option<Draw2dRect>,
    pub legend_rect: Draw2dRect,
    pub footer_rect: Draw2dRect,
}

impl SpectrumWaterfallLayout {
    #[must_use]
    pub fn compute(rect: Draw2dRect, mode: SpectrumWaterfallViewMode) -> Self {
        let pad = 10.0_f32;
        let header_h = 44.0_f32;
        let footer_h = 28.0_f32;
        let inner_x = rect.origin.x + pad;
        let inner_w = (rect.size.x - pad * 2.0).max(240.0);

        let header_rect = Rect::new(inner_x, rect.origin.y + pad, inner_w, header_h);
        let footer_rect = Rect::new(
            inner_x,
            rect.origin.y + rect.size.y - pad - footer_h,
            inner_w,
            footer_h,
        );

        let tab_w = 78.0_f32;
        let tab_h = 26.0_f32;
        let tab_y = header_rect.origin.y + 9.0;
        let tab_gap = 6.0_f32;
        let toggle_w = 72.0_f32;

        let right_edge = header_rect.origin.x + header_rect.size.x - 10.0;
        let toggle_grid_rect = Rect::new(right_edge - toggle_w, tab_y, toggle_w, tab_h);
        let toggle_peak_rect = Rect::new(
            toggle_grid_rect.origin.x - tab_gap - toggle_w,
            tab_y,
            toggle_w,
            tab_h,
        );
        let toggle_freeze_rect = Rect::new(
            toggle_peak_rect.origin.x - tab_gap - toggle_w,
            tab_y,
            toggle_w,
            tab_h,
        );

        let tabs_right = toggle_freeze_rect.origin.x - 14.0;
        let tabs_start_x =
            (tabs_right - (tab_w * 3.0 + tab_gap * 2.0)).max(header_rect.origin.x + 180.0);
        let mode_tab_rects = [
            Rect::new(tabs_start_x, tab_y, tab_w, tab_h),
            Rect::new(tabs_start_x + tab_w + tab_gap, tab_y, tab_w, tab_h),
            Rect::new(tabs_start_x + (tab_w + tab_gap) * 2.0, tab_y, tab_w, tab_h),
        ];

        let body_y = header_rect.origin.y + header_rect.size.y + 8.0;
        let body_h = (footer_rect.origin.y - body_y - 8.0).max(160.0);
        let legend_w = if inner_w >= 1100.0 { 196.0 } else { 154.0 };
        let main_w = (inner_w - legend_w - 8.0).max(200.0);
        let legend_rect = Rect::new(inner_x + main_w + 8.0, body_y, legend_w, body_h);

        let (waterfall_rect, overlay_rect) = match mode {
            SpectrumWaterfallViewMode::Waterfall => {
                (Some(Rect::new(inner_x, body_y, main_w, body_h)), None)
            }
            SpectrumWaterfallViewMode::MultiTrackOverlay => {
                (None, Some(Rect::new(inner_x, body_y, main_w, body_h)))
            }
            SpectrumWaterfallViewMode::DualSplit => {
                let gap = 8.0_f32;
                let top_h = ((body_h - gap) * 0.56).max(96.0);
                let bot_h = (body_h - gap - top_h).max(80.0);
                (
                    Some(Rect::new(inner_x, body_y, main_w, top_h)),
                    Some(Rect::new(inner_x, body_y + top_h + gap, main_w, bot_h)),
                )
            }
        };

        Self {
            root_rect: rect,
            header_rect,
            mode_tab_rects,
            toggle_freeze_rect,
            toggle_peak_rect,
            toggle_grid_rect,
            waterfall_rect,
            overlay_rect,
            legend_rect,
            footer_rect,
        }
    }

    #[must_use]
    pub fn track_row_rect(&self, index: usize) -> Draw2dRect {
        let row_h = 30.0_f32;
        let row_gap = 6.0_f32;
        Rect::new(
            self.legend_rect.origin.x + 8.0,
            self.legend_rect.origin.y + 32.0 + (index as f32) * (row_h + row_gap),
            (self.legend_rect.size.x - 16.0).max(60.0),
            row_h,
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpectrumWaterfallRenderStats {
    pub total_primitives: usize,
    pub header_primitives: usize,
    pub waterfall_primitives: usize,
    pub overlay_primitives: usize,
    pub legend_primitives: usize,
}

pub struct SpectrumWaterfallView;

impl SpectrumWaterfallView {
    pub fn render(
        ctx: &mut Draw2dContext,
        rect: Draw2dRect,
        theme_id: DawThemeId,
        state: &SpectrumWaterfallState,
    ) -> usize {
        Self::render_with_stats(ctx, rect, theme_id, state).total_primitives
    }

    #[must_use]
    pub fn render_with_stats(
        ctx: &mut Draw2dContext,
        rect: Draw2dRect,
        theme_id: DawThemeId,
        state: &SpectrumWaterfallState,
    ) -> SpectrumWaterfallRenderStats {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        Self::render_with_tokens(ctx, rect, tokens, state)
    }

    #[must_use]
    pub fn render_with_tokens(
        ctx: &mut Draw2dContext,
        rect: Draw2dRect,
        tokens: &StudioThemeTokens,
        state: &SpectrumWaterfallState,
    ) -> SpectrumWaterfallRenderStats {
        let start_len = ctx.len();
        let layout = SpectrumWaterfallLayout::compute(rect, state.mode);
        let colors = SpectrumWaterfallColors::from_tokens(tokens);

        let header_primitives = push_header_and_footer(state, &layout, &colors, ctx);
        let waterfall_primitives = if let Some(wf_rect) = layout.waterfall_rect {
            push_waterfall_commands(wf_rect, state, &colors, ctx)
        } else {
            0
        };
        let overlay_primitives = if let Some(ov_rect) = layout.overlay_rect {
            push_overlay_commands(ov_rect, state, &colors, ctx)
        } else {
            0
        };
        let legend_primitives = push_legend_commands(state, &layout, &colors, ctx);

        let total_drawn = ctx.len().saturating_sub(start_len);
        let capped_total = if total_drawn > SPECTRUM_WATERFALL_MAX_PRIMITIVES {
            ctx.truncate(start_len + SPECTRUM_WATERFALL_MAX_PRIMITIVES);
            SPECTRUM_WATERFALL_MAX_PRIMITIVES
        } else {
            total_drawn
        };

        SpectrumWaterfallRenderStats {
            total_primitives: capped_total,
            header_primitives,
            waterfall_primitives,
            overlay_primitives,
            legend_primitives,
        }
    }

    pub fn handle_pointer_event(
        rect: Draw2dRect,
        pointer_pos: [f32; 2],
        pressed: bool,
        state: &mut SpectrumWaterfallState,
    ) -> Vec<SpectrumWaterfallEvent> {
        let mut events = Vec::new();
        let px = pointer_pos[0];
        let py = pointer_pos[1];
        if !px.is_finite() || !py.is_finite() {
            return events;
        }

        let layout = SpectrumWaterfallLayout::compute(rect, state.mode);
        if let Some(ov_rect) = layout.overlay_rect {
            let plot = overlay_plot_rect(ov_rect);
            if rect_contains(plot, px, py) && plot.size.x > 0.0 {
                let norm = ((px - plot.origin.x) / plot.size.x).clamp(0.0, 1.0);
                let idx = (norm * (WATERFALL_BANDS - 1) as f32).round() as usize;
                let clamped = idx.min(WATERFALL_BANDS - 1);
                if state.hover_band_index != Some(clamped) {
                    state.hover_band_index = Some(clamped);
                    events.push(SpectrumWaterfallEvent::HoverBand(clamped));
                }
            }
        }

        if !pressed {
            return events;
        }

        for (idx, mode) in SpectrumWaterfallViewMode::ALL.iter().copied().enumerate() {
            if rect_contains(layout.mode_tab_rects[idx], px, py) {
                state.set_mode(mode);
                events.push(SpectrumWaterfallEvent::SelectMode(mode));
                return events;
            }
        }

        if rect_contains(layout.toggle_freeze_rect, px, py) {
            let frozen = state.toggle_freeze();
            events.push(SpectrumWaterfallEvent::ToggleFreeze(frozen));
            return events;
        }

        if rect_contains(layout.toggle_peak_rect, px, py) {
            let show_peak = state.toggle_peak_hold();
            events.push(SpectrumWaterfallEvent::TogglePeakHold(show_peak));
            return events;
        }

        if rect_contains(layout.toggle_grid_rect, px, py) {
            let show_grid = state.toggle_grid();
            events.push(SpectrumWaterfallEvent::ToggleGrid(show_grid));
            return events;
        }

        let track_ids: Vec<u32> = state.tracks.iter().map(|t| t.track_id).collect();
        for (idx, track_id) in track_ids.into_iter().enumerate() {
            let row = layout.track_row_rect(idx);
            if row.origin.y + row.size.y > layout.legend_rect.origin.y + layout.legend_rect.size.y {
                break;
            }
            if rect_contains(row, px, py) {
                state.selected_track_id = Some(track_id);
                events.push(SpectrumWaterfallEvent::SelectTrack(track_id));
                if let Some(visible) = state.toggle_track_visibility(track_id) {
                    events.push(SpectrumWaterfallEvent::ToggleTrackVisible { track_id, visible });
                }
                return events;
            }
        }

        events
    }
}

fn push_header_and_footer(
    state: &SpectrumWaterfallState,
    layout: &SpectrumWaterfallLayout,
    colors: &SpectrumWaterfallColors,
    cmds: &mut Draw2dContext,
) -> usize {
    let start_len = cmds.len();

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.root_rect,
        radii: [10.0; 4],
        fill: SpectrumWaterfallColors::draw2d(colors.canvas_bg),
        stroke: SpectrumWaterfallColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.header_rect,
        radii: [8.0; 4],
        fill: SpectrumWaterfallColors::draw2d(colors.header_bg),
        stroke: SpectrumWaterfallColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let title_w =
        (layout.mode_tab_rects[0].origin.x - layout.header_rect.origin.x - 18.0).max(120.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.header_rect.origin.x + 12.0,
            layout.header_rect.origin.y + 13.0,
            title_w,
            18.0,
        ),
        COPY_VIEW_TITLE,
        12.5,
        SpectrumWaterfallColors::draw2d(colors.text_primary),
    ));

    for (idx, mode) in SpectrumWaterfallViewMode::ALL.iter().copied().enumerate() {
        let active = state.mode == mode;
        push_pill_button(
            layout.mode_tab_rects[idx],
            mode.label(),
            active,
            colors.accent_primary,
            colors,
            cmds,
        );
    }

    push_pill_button(
        layout.toggle_freeze_rect,
        if state.frozen {
            COPY_TOGGLE_FROZEN
        } else {
            COPY_TOGGLE_FREEZE
        },
        state.frozen,
        colors.status_warning,
        colors,
        cmds,
    );
    push_pill_button(
        layout.toggle_peak_rect,
        COPY_TOGGLE_PEAK_HOLD,
        state.show_peak_hold,
        colors.accent_primary,
        colors,
        cmds,
    );
    push_pill_button(
        layout.toggle_grid_rect,
        COPY_TOGGLE_GRID,
        state.show_grid,
        colors.accent_primary,
        colors,
        cmds,
    );

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.footer_rect,
        radii: [6.0; 4],
        fill: SpectrumWaterfallColors::draw2d(colors.lcd_bg),
        stroke: SpectrumWaterfallColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let status_text = format_status_line(state.frozen, state.current_peak_db(), WATERFALL_BANDS);
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.footer_rect.origin.x + 10.0,
            layout.footer_rect.origin.y + 6.0,
            (layout.footer_rect.size.x - 20.0).max(120.0),
            16.0,
        ),
        status_text,
        10.0,
        SpectrumWaterfallColors::draw2d(colors.lcd_digits),
    ));

    truncate_to_budget(cmds, start_len, MAX_HEADER_PRIMITIVES)
}

fn push_pill_button(
    rect: Draw2dRect,
    label: &str,
    active: bool,
    active_fill: Rgba8,
    colors: &SpectrumWaterfallColors,
    cmds: &mut Draw2dContext,
) {
    let fill = if active { active_fill } else { colors.card_bg };
    let stroke = if active {
        colors.focus_ring
    } else {
        colors.border_strong
    };
    let text_color = if active {
        colors.text_on_accent
    } else {
        colors.text_secondary
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [6.0; 4],
        fill: SpectrumWaterfallColors::draw2d(fill),
        stroke: SpectrumWaterfallColors::draw2d(stroke),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 6.0,
            rect.origin.y + 6.0,
            rect.size.x - 12.0,
            14.0,
        ),
        label,
        9.5,
        SpectrumWaterfallColors::draw2d(text_color),
    ));
}

fn push_waterfall_commands(
    rect: Draw2dRect,
    state: &SpectrumWaterfallState,
    colors: &SpectrumWaterfallColors,
    cmds: &mut Draw2dContext,
) -> usize {
    let start_len = cmds.len();

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: SpectrumWaterfallColors::draw2d(colors.panel_bg),
        stroke: SpectrumWaterfallColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let span_ms = state.slices.last().map_or(0.0, |s| s.time_ms);
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 8.0, 190.0, 16.0),
        COPY_WATERFALL_HEADING,
        11.0,
        SpectrumWaterfallColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.size.x - 180.0,
            rect.origin.y + 9.0,
            168.0,
            14.0,
        ),
        format_waterfall_summary(state.slices.len(), span_ms),
        9.5,
        SpectrumWaterfallColors::draw2d(colors.text_secondary),
    ));

    let plot = Rect::new(
        rect.origin.x + 54.0,
        rect.origin.y + 28.0,
        (rect.size.x - 76.0).max(120.0),
        (rect.size.y - 52.0).max(64.0),
    );
    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [6.0; 4],
        fill: SpectrumWaterfallColors::draw2d(colors.plot_bg),
        stroke: SpectrumWaterfallColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let proj = WaterfallProjection::new(plot);
    if state.show_grid {
        push_waterfall_grid(
            &proj,
            plot,
            span_ms,
            state.floor_db,
            state.ceiling_db,
            colors,
            cmds,
        );
    }

    if state.slices.is_empty() {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                plot.origin.x + plot.size.x * 0.5 - 76.0,
                plot.origin.y + plot.size.y * 0.5 - 8.0,
                152.0,
                16.0,
            ),
            COPY_EMPTY_WATERFALL_HINT,
            10.5,
            SpectrumWaterfallColors::draw2d(colors.text_secondary),
        ));
    } else {
        let sampled = sample_indices(state.slices.len(), MAX_RENDERED_SLICES);
        let denom = sampled.len().saturating_sub(1).max(1) as f32;
        for (order, &idx) in sampled.iter().enumerate().rev() {
            let depth_norm = (order as f32) / denom;
            push_single_slice(
                &proj,
                &state.slices[idx],
                depth_norm,
                state.floor_db,
                state.ceiling_db,
                colors,
                cmds,
            );
        }
    }

    cmds.push(Draw2dCommand::text(
        Rect::new(
            plot.origin.x + plot.size.x * 0.5 - 24.0,
            rect.origin.y + rect.size.y - 16.0,
            48.0,
            14.0,
        ),
        COPY_AXIS_FREQ,
        8.5,
        SpectrumWaterfallColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 6.0, plot.origin.y + 2.0, 44.0, 14.0),
        COPY_AXIS_LEVEL,
        8.5,
        SpectrumWaterfallColors::draw2d(colors.text_secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            plot.origin.x + plot.size.x - 42.0,
            plot.origin.y + 2.0,
            40.0,
            14.0,
        ),
        COPY_AXIS_TIME,
        8.5,
        SpectrumWaterfallColors::draw2d(colors.text_secondary),
    ));

    truncate_to_budget(cmds, start_len, MAX_WATERFALL_PRIMITIVES)
}

fn push_waterfall_grid(
    proj: &WaterfallProjection,
    plot: Draw2dRect,
    span_ms: f64,
    floor_db: f32,
    ceiling_db: f32,
    colors: &SpectrumWaterfallColors,
    cmds: &mut Draw2dContext,
) {
    let floor_poly = vec![
        proj.project(0.0, 0.0, 0.0),
        proj.project(1.0, 0.0, 0.0),
        proj.project(1.0, 1.0, 0.0),
        proj.project(0.0, 1.0, 0.0),
    ];
    cmds.push(Draw2dCommand::FillPolygon {
        points: floor_poly,
        color: colors.card_bg.with_alpha(92).to_rgba_array(),
        opacity: 1.0,
    });

    for &lvl in &DB_TICKS {
        let p_left = proj.project(0.0, 1.0, lvl);
        let p_right = proj.project(1.0, 1.0, lvl);
        cmds.push(Draw2dCommand::Line {
            start: p_left,
            end: p_right,
            color: SpectrumWaterfallColors::draw2d(colors.grid_minor),
            width: 1.0,
            opacity: 0.65,
        });
        let db = floor_db + (ceiling_db - floor_db) * lvl;
        let p_front = proj.project(0.0, 0.0, lvl);
        cmds.push(Draw2dCommand::text(
            Rect::new(plot.origin.x - 48.0, p_front.y - 6.0, 44.0, 12.0),
            format_db_readout(db),
            7.5,
            SpectrumWaterfallColors::draw2d(colors.text_secondary),
        ));
    }

    for &(freq_norm, freq_hz) in &FREQ_TICKS {
        let p_front = proj.project(freq_norm, 0.0, 0.0);
        let p_back = proj.project(freq_norm, 1.0, 0.0);
        cmds.push(Draw2dCommand::Line {
            start: p_front,
            end: p_back,
            color: SpectrumWaterfallColors::draw2d(colors.grid_minor),
            width: 1.0,
            opacity: 0.55,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                p_front.x - 22.0,
                plot.origin.y + plot.size.y + 2.0,
                46.0,
                12.0,
            ),
            format_freq_readout(freq_hz),
            7.5,
            SpectrumWaterfallColors::draw2d(colors.text_secondary),
        ));
    }

    for &depth in &[0.0_f32, 1.0_f32] {
        let p_right = proj.project(1.0, depth, 0.0);
        cmds.push(Draw2dCommand::text(
            Rect::new(p_right.x - 36.0, p_right.y - 12.0, 40.0, 12.0),
            format_time_readout(span_ms * f64::from(depth)),
            7.5,
            SpectrumWaterfallColors::draw2d(colors.text_secondary),
        ));
    }
}

fn push_single_slice(
    proj: &WaterfallProjection,
    slice: &SpectrumBandSlice,
    depth_norm: f32,
    floor_db: f32,
    ceiling_db: f32,
    colors: &SpectrumWaterfallColors,
    cmds: &mut Draw2dContext,
) {
    let mut ridge = Vec::with_capacity(WATERFALL_BANDS);
    let mut peak_norm = 0.0_f32;
    for (idx, &db) in slice.band_db.iter().enumerate() {
        let freq_norm = (idx as f32) / ((WATERFALL_BANDS - 1) as f32);
        let lvl = db_to_norm(db, floor_db, ceiling_db);
        if lvl > peak_norm {
            peak_norm = lvl;
        }
        ridge.push(proj.project(freq_norm, depth_norm, lvl));
    }

    let mut skirt = Vec::with_capacity(WATERFALL_BANDS + 2);
    skirt.push(proj.project(0.0, depth_norm, 0.0));
    skirt.extend_from_slice(&ridge);
    skirt.push(proj.project(1.0, depth_norm, 0.0));

    cmds.push(Draw2dCommand::FillPolygon {
        points: skirt,
        color: colors.waterfall_skirt_color(depth_norm).to_rgba_array(),
        opacity: 1.0,
    });

    let stroke_color = colors.waterfall_ridge_color(depth_norm, peak_norm);
    cmds.push(Draw2dCommand::Polyline {
        points: ridge,
        color: SpectrumWaterfallColors::draw2d(stroke_color),
        width: if depth_norm < 0.25 { 1.8 } else { 1.2 },
        closed: false,
        opacity: 0.94 - depth_norm * 0.28,
    });
}

fn push_overlay_commands(
    rect: Draw2dRect,
    state: &SpectrumWaterfallState,
    colors: &SpectrumWaterfallColors,
    cmds: &mut Draw2dContext,
) -> usize {
    let start_len = cmds.len();
    let visible = state.visible_tracks();

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: SpectrumWaterfallColors::draw2d(colors.panel_bg),
        stroke: SpectrumWaterfallColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 12.0, rect.origin.y + 8.0, 200.0, 16.0),
        COPY_OVERLAY_HEADING,
        11.0,
        SpectrumWaterfallColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + rect.size.x - 140.0,
            rect.origin.y + 9.0,
            128.0,
            14.0,
        ),
        format_overlay_summary(visible.len(), state.tracks.len()),
        9.5,
        SpectrumWaterfallColors::draw2d(colors.text_secondary),
    ));

    let plot = overlay_plot_rect(rect);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [6.0; 4],
        fill: SpectrumWaterfallColors::draw2d(colors.plot_bg),
        stroke: SpectrumWaterfallColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    if state.show_grid {
        for &lvl in &DB_TICKS {
            let y = plot.origin.y + plot.size.y * (1.0 - lvl);
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(plot.origin.x, y),
                end: Vec2::new(plot.origin.x + plot.size.x, y),
                color: SpectrumWaterfallColors::draw2d(colors.grid_minor),
                width: 1.0,
                opacity: 0.6,
            });
            let db = state.floor_db + (state.ceiling_db - state.floor_db) * lvl;
            cmds.push(Draw2dCommand::text(
                Rect::new(plot.origin.x - 48.0, y - 6.0, 44.0, 12.0),
                format_db_readout(db),
                7.5,
                SpectrumWaterfallColors::draw2d(colors.text_secondary),
            ));
        }
        for &(freq_norm, freq_hz) in &FREQ_TICKS {
            let x = plot.origin.x + plot.size.x * freq_norm;
            cmds.push(Draw2dCommand::Line {
                start: Vec2::new(x, plot.origin.y),
                end: Vec2::new(x, plot.origin.y + plot.size.y),
                color: SpectrumWaterfallColors::draw2d(colors.grid_major),
                width: 1.0,
                opacity: 0.45,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(x - 22.0, plot.origin.y + plot.size.y + 3.0, 46.0, 12.0),
                format_freq_readout(freq_hz),
                7.5,
                SpectrumWaterfallColors::draw2d(colors.text_secondary),
            ));
        }
    }

    if visible.is_empty() {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                plot.origin.x + plot.size.x * 0.5 - 82.0,
                plot.origin.y + plot.size.y * 0.5 - 8.0,
                164.0,
                16.0,
            ),
            COPY_EMPTY_OVERLAY_HINT,
            10.5,
            SpectrumWaterfallColors::draw2d(colors.text_secondary),
        ));
    } else {
        for track in visible {
            let color = colors.track_color(track.color_slot);
            let is_selected = state.selected_track_id == Some(track.track_id);
            let mut curve = Vec::with_capacity(WATERFALL_BANDS);
            for (i, &db) in track.band_db.iter().enumerate() {
                let x = plot.origin.x + plot.size.x * (i as f32) / ((WATERFALL_BANDS - 1) as f32);
                let y = plot.origin.y
                    + plot.size.y * (1.0 - db_to_norm(db, state.floor_db, state.ceiling_db));
                curve.push(Vec2::new(x, y));
            }

            if is_selected {
                let mut fill_poly = Vec::with_capacity(WATERFALL_BANDS + 2);
                fill_poly.push(Vec2::new(plot.origin.x, plot.origin.y + plot.size.y));
                fill_poly.extend_from_slice(&curve);
                fill_poly.push(Vec2::new(
                    plot.origin.x + plot.size.x,
                    plot.origin.y + plot.size.y,
                ));
                cmds.push(Draw2dCommand::FillPolygon {
                    points: fill_poly,
                    color: color.with_alpha(52).to_rgba_array(),
                    opacity: 1.0,
                });
            }

            cmds.push(Draw2dCommand::Polyline {
                points: curve,
                color: SpectrumWaterfallColors::draw2d(color),
                width: if is_selected { 2.4 } else { 1.6 },
                closed: false,
                opacity: if is_selected { 1.0 } else { 0.85 },
            });

            if state.show_peak_hold {
                let mut peak_curve = Vec::with_capacity(WATERFALL_BANDS);
                for (i, &db) in track.peak_db.iter().enumerate() {
                    let x =
                        plot.origin.x + plot.size.x * (i as f32) / ((WATERFALL_BANDS - 1) as f32);
                    let y = plot.origin.y
                        + plot.size.y * (1.0 - db_to_norm(db, state.floor_db, state.ceiling_db));
                    peak_curve.push(Vec2::new(x, y));
                }
                cmds.push(Draw2dCommand::Polyline {
                    points: peak_curve,
                    color: SpectrumWaterfallColors::draw2d(blend_rgba8(
                        color,
                        colors.peak_hold,
                        0.45,
                    )),
                    width: 1.0,
                    closed: false,
                    opacity: 0.72,
                });
            }
        }
    }

    if let Some(band_idx) = state.hover_band_index {
        let clamped = band_idx.min(WATERFALL_BANDS - 1);
        let norm = (clamped as f32) / ((WATERFALL_BANDS - 1) as f32);
        let x = plot.origin.x + plot.size.x * norm;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, plot.origin.y),
            end: Vec2::new(x, plot.origin.y + plot.size.y),
            color: SpectrumWaterfallColors::draw2d(colors.focus_ring),
            width: 1.0,
            opacity: 0.85,
        });
        let hz = FREQ_MIN_HZ * (FREQ_MAX_HZ / FREQ_MIN_HZ).powf(norm);
        cmds.push(Draw2dCommand::text(
            Rect::new(
                (x + 4.0).min(plot.origin.x + plot.size.x - 68.0),
                plot.origin.y + 4.0,
                64.0,
                14.0,
            ),
            format_freq_readout(hz),
            8.5,
            SpectrumWaterfallColors::draw2d(colors.text_primary),
        ));
    }

    truncate_to_budget(cmds, start_len, MAX_OVERLAY_PRIMITIVES)
}

fn push_legend_commands(
    state: &SpectrumWaterfallState,
    layout: &SpectrumWaterfallLayout,
    colors: &SpectrumWaterfallColors,
    cmds: &mut Draw2dContext,
) -> usize {
    let start_len = cmds.len();
    let rect = layout.legend_rect;

    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [8.0; 4],
        fill: SpectrumWaterfallColors::draw2d(colors.panel_bg),
        stroke: SpectrumWaterfallColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 10.0,
            rect.origin.y + 8.0,
            rect.size.x - 20.0,
            16.0,
        ),
        COPY_LEGEND_HEADING,
        11.0,
        SpectrumWaterfallColors::draw2d(colors.text_primary),
    ));

    for (idx, track) in state.tracks.iter().enumerate() {
        let row = layout.track_row_rect(idx);
        if row.origin.y + row.size.y > rect.origin.y + rect.size.y - 6.0 {
            break;
        }
        let selected = state.selected_track_id == Some(track.track_id);
        let swatch = colors.track_color(track.color_slot);
        let bg = if selected {
            colors.selection_fill
        } else {
            colors.card_bg
        };
        let border = if selected {
            colors.selection_border
        } else {
            colors.border_subtle
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect: row,
            radii: [5.0; 4],
            fill: SpectrumWaterfallColors::draw2d(bg),
            stroke: SpectrumWaterfallColors::draw2d(border),
            stroke_width: 1.0,
            opacity: if track.visible { 1.0 } else { 0.55 },
        });
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                row.origin.x + 6.0,
                row.origin.y + 6.0,
                6.0,
                row.size.y - 12.0,
            ),
            radii: [3.0; 4],
            fill: SpectrumWaterfallColors::draw2d(if track.visible {
                swatch
            } else {
                colors.meter_segment_off
            }),
            stroke: SpectrumWaterfallColors::draw2d(colors.border_subtle),
            stroke_width: 0.5,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                row.origin.x + 18.0,
                row.origin.y + 7.0,
                row.size.x - 62.0,
                16.0,
            ),
            track.label.clone(),
            9.5,
            SpectrumWaterfallColors::draw2d(if track.visible {
                colors.text_primary
            } else {
                colors.text_disabled
            }),
        ));

        let badge = if track.solo {
            COPY_TRACK_STATE_SOLO
        } else if track.muted {
            COPY_TRACK_STATE_MUTED
        } else if track.visible {
            COPY_TRACK_STATE_VISIBLE
        } else {
            COPY_TRACK_STATE_HIDDEN
        };
        let badge_color = if track.solo {
            colors.status_warning
        } else if track.muted {
            colors.status_error
        } else if track.visible {
            colors.status_success
        } else {
            colors.text_disabled
        };
        cmds.push(Draw2dCommand::text(
            Rect::new(
                row.origin.x + row.size.x - 42.0,
                row.origin.y + 8.0,
                36.0,
                14.0,
            ),
            badge,
            8.5,
            SpectrumWaterfallColors::draw2d(badge_color),
        ));
    }

    truncate_to_budget(cmds, start_len, MAX_LEGEND_PRIMITIVES)
}

struct WaterfallProjection {
    front_x: f32,
    front_y: f32,
    front_w: f32,
    back_x: f32,
    back_y: f32,
    back_w: f32,
    peak_height: f32,
}

impl WaterfallProjection {
    fn new(plot: Draw2dRect) -> Self {
        let front_w = plot.size.x * 0.90;
        let back_w = plot.size.x * 0.72;
        Self {
            front_x: plot.origin.x + (plot.size.x - front_w) * 0.25,
            front_y: plot.origin.y + plot.size.y * 0.92,
            front_w,
            back_x: plot.origin.x + (plot.size.x - back_w) * 0.85,
            back_y: plot.origin.y + plot.size.y * 0.42,
            back_w,
            peak_height: plot.size.y * 0.40,
        }
    }

    fn project(&self, freq_norm: f32, depth_norm: f32, level_norm: f32) -> Vec2 {
        let f = clamp01(freq_norm);
        let d = clamp01(depth_norm);
        let l = clamp01(level_norm);
        let x_left = self.front_x + (self.back_x - self.front_x) * d;
        let w = self.front_w + (self.back_w - self.front_w) * d;
        let base_y = self.front_y + (self.back_y - self.front_y) * d;
        let x = x_left + w * f;
        let y = base_y - l * self.peak_height * (1.0 - d * 0.28);
        Vec2::new(x, y)
    }
}

fn overlay_plot_rect(rect: Draw2dRect) -> Draw2dRect {
    Rect::new(
        rect.origin.x + 54.0,
        rect.origin.y + 28.0,
        (rect.size.x - 72.0).max(120.0),
        (rect.size.y - 52.0).max(60.0),
    )
}

fn rect_contains(rect: Draw2dRect, px: f32, py: f32) -> bool {
    px >= rect.origin.x
        && px <= rect.origin.x + rect.size.x
        && py >= rect.origin.y
        && py <= rect.origin.y + rect.size.y
}

fn sample_indices(total: usize, max_count: usize) -> Vec<usize> {
    if total == 0 || max_count == 0 {
        return Vec::new();
    }
    if total <= max_count {
        return (0..total).collect();
    }
    let denom = (max_count - 1).max(1);
    (0..max_count).map(|i| (i * (total - 1)) / denom).collect()
}

fn db_to_norm(db: f32, floor_db: f32, ceiling_db: f32) -> f32 {
    if !db.is_finite() || !floor_db.is_finite() || !ceiling_db.is_finite() {
        return 0.0;
    }
    let span = ceiling_db - floor_db;
    if span <= 0.0 {
        return 0.0;
    }
    ((db - floor_db) / span).clamp(0.0, 1.0)
}

fn clamp01(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn truncate_to_budget(cmds: &mut Draw2dContext, start_len: usize, budget: usize) -> usize {
    let count = cmds.len().saturating_sub(start_len);
    if count > budget {
        cmds.truncate(start_len + budget);
        budget
    } else {
        count
    }
}

#[must_use]
pub fn blend_rgba8(a: Rgba8, b: Rgba8, t: f32) -> Rgba8 {
    let k = clamp01(t);
    let inv = 1.0 - k;
    let r = (f32::from(a.r) * inv + f32::from(b.r) * k)
        .round()
        .clamp(0.0, 255.0) as u8;
    let g = (f32::from(a.g) * inv + f32::from(b.g) * k)
        .round()
        .clamp(0.0, 255.0) as u8;
    let bl = (f32::from(a.b) * inv + f32::from(b.b) * k)
        .round()
        .clamp(0.0, 255.0) as u8;
    let al = (f32::from(a.a) * inv + f32::from(b.a) * k)
        .round()
        .clamp(0.0, 255.0) as u8;
    Rgba8::new(r, g, bl, al)
}
