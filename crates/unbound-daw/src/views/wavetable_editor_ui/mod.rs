pub mod copy;

#[cfg(test)]
mod tests;

use std::f32::consts::TAU;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub use copy::UI_COPY_CATALOG;

pub const WAVETABLE_FRAME_COUNT: usize = 8;
pub const WAVETABLE_PRESET_COUNT: usize = 5;
pub const WAVETABLE_PREVIEW_SAMPLES: usize = 64;
pub const WAVETABLE_THUMB_SAMPLES: usize = 24;
pub const WAVETABLE_EDITOR_MAX_PRIMITIVES: usize = 2048;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WavetablePresetKind {
    #[default]
    BasicAnalog,
    PwmSync,
    Formant,
    DigitalBell,
    HarmonicSeries,
}

impl WavetablePresetKind {
    pub const ALL: [Self; WAVETABLE_PRESET_COUNT] = [
        Self::BasicAnalog,
        Self::PwmSync,
        Self::Formant,
        Self::DigitalBell,
        Self::HarmonicSeries,
    ];

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::BasicAnalog => 0,
            Self::PwmSync => 1,
            Self::Formant => 2,
            Self::DigitalBell => 3,
            Self::HarmonicSeries => 4,
        }
    }

    #[must_use]
    pub const fn from_index(index: usize) -> Self {
        match index % WAVETABLE_PRESET_COUNT {
            0 => Self::BasicAnalog,
            1 => Self::PwmSync,
            2 => Self::Formant,
            3 => Self::DigitalBell,
            _ => Self::HarmonicSeries,
        }
    }

    #[must_use]
    pub const fn next(self) -> Self {
        Self::from_index((self.index() + 1) % WAVETABLE_PRESET_COUNT)
    }

    #[must_use]
    pub const fn previous(self) -> Self {
        Self::from_index((self.index() + WAVETABLE_PRESET_COUNT - 1) % WAVETABLE_PRESET_COUNT)
    }

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::BasicAnalog => copy::COPY_PRESET_BASIC_ANALOG,
            Self::PwmSync => copy::COPY_PRESET_PWM_SYNC,
            Self::Formant => copy::COPY_PRESET_FORMANT,
            Self::DigitalBell => copy::COPY_PRESET_DIGITAL_BELL,
            Self::HarmonicSeries => copy::COPY_PRESET_HARMONIC_SERIES,
        }
    }

    #[must_use]
    pub fn sample(self, frame_index: usize, phase_norm: f32) -> f32 {
        let clamped_frame = frame_index.min(WAVETABLE_FRAME_COUNT.saturating_sub(1));
        let t = if WAVETABLE_FRAME_COUNT > 1 {
            clamped_frame as f32 / (WAVETABLE_FRAME_COUNT - 1) as f32
        } else {
            0.0
        };
        let p = if phase_norm.is_finite() {
            phase_norm.rem_euclid(1.0)
        } else {
            0.0
        };
        let raw = match self {
            Self::BasicAnalog => {
                let sine = (TAU * p).sin();
                let tri = 1.0 - 4.0 * (p - 0.5).abs();
                let saw = 2.0 * p - 1.0;
                if t < 0.5 {
                    let k = t * 2.0;
                    sine * (1.0 - k) + tri * k
                } else {
                    let k = (t - 0.5) * 2.0;
                    tri * (1.0 - k) + saw * k
                }
            }
            Self::PwmSync => {
                let duty = 0.15 + 0.70 * t;
                let pulse = if p < duty { 0.85 } else { -0.85 };
                let sync_ratio = 1.0 + 3.0 * t;
                let sync_wave = (TAU * p * sync_ratio).sin();
                pulse * 0.6 + sync_wave * 0.4
            }
            Self::Formant => {
                let f1 = 2.0 + 3.0 * t;
                let f2 = 4.0 + 5.0 * (1.0 - t);
                let carrier = (TAU * p * f1).sin() * 0.6 + (TAU * p * f2).sin() * 0.4;
                let window = (std::f32::consts::PI * p).sin().max(0.0);
                carrier * (0.25 + 0.75 * window)
            }
            Self::DigitalBell => {
                let mod_index = 0.5 + 3.5 * t;
                let ratio = 2.0 + t * 2.0;
                let modulator = (TAU * p * ratio).sin() * mod_index;
                (TAU * p + modulator).sin() * 0.9
            }
            Self::HarmonicSeries => {
                let max_h = 1 + (t * 6.0).round() as usize;
                let mut acc = 0.0_f32;
                let mut norm = 0.0_f32;
                for h in 1..=max_h {
                    let w = 1.0 / h as f32;
                    acc += (TAU * p * h as f32).sin() * w;
                    norm += w;
                }
                if norm > 0.0 { acc / norm } else { 0.0 }
            }
        };
        if raw.is_finite() {
            raw.clamp(-1.0, 1.0)
        } else {
            0.0
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WavetableEditorColors {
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
    pub selection_fill: Rgba8,
    pub selection_border: Rgba8,
    pub waveform_fill: Rgba8,
    pub waveform_stroke: Rgba8,
    pub waveform_grid: Rgba8,
    pub playhead: Rgba8,
    pub lcd_bg: Rgba8,
    pub lcd_border: Rgba8,
    pub lcd_digits: Rgba8,
    pub frame_accent_even: Rgba8,
    pub frame_accent_odd: Rgba8,
}

impl WavetableEditorColors {
    #[must_use]
    pub const fn from_tokens(tokens: &StudioThemeTokens) -> Self {
        Self {
            theme_id: tokens.id,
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
            selection_fill: tokens.accent.selection_fill,
            selection_border: tokens.accent.selection_border,
            waveform_fill: tokens.waveform.fill,
            waveform_stroke: tokens.waveform.peak_stroke,
            waveform_grid: tokens.timeline.grid_subdivision,
            playhead: tokens.timeline.playhead,
            lcd_bg: tokens.lcd.background,
            lcd_border: tokens.lcd.border,
            lcd_digits: tokens.lcd.primary_digits,
            frame_accent_even: tokens.tracks[2].accent_bar,
            frame_accent_odd: tokens.tracks[5].accent_bar,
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
    pub const fn draw2d_alpha(color: Rgba8, alpha: u8) -> Draw2dColor {
        color.with_alpha(alpha).to_draw2d()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WavetableEditorHitTarget {
    #[default]
    None,
    FrameSlot(usize),
    MorphThumb,
    MorphTrack,
    PresetPill(usize),
    PresetPrev,
    PresetNext,
    ThemePill(usize),
    PreviewPlot,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WavetableEditorAction {
    SelectFrame(usize),
    SetMorph(f32),
    SelectPreset(WavetablePresetKind),
    NextPreset,
    PreviousPreset,
    SelectTheme(DawThemeId),
    HoverChanged(WavetableEditorHitTarget),
    BeginMorphDrag(f32),
    EndMorphDrag,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WavetableEditorState {
    pub theme_id: DawThemeId,
    pub preset: WavetablePresetKind,
    pub active_frame: usize,
    pub morph: f32,
    pub hovered: WavetableEditorHitTarget,
    pub dragging_morph: bool,
}

impl Default for WavetableEditorState {
    fn default() -> Self {
        Self {
            theme_id: DawThemeId::Dark,
            preset: WavetablePresetKind::BasicAnalog,
            active_frame: 0,
            morph: 0.0,
            hovered: WavetableEditorHitTarget::None,
            dragging_morph: false,
        }
    }
}

impl WavetableEditorState {
    #[must_use]
    pub fn new(theme_id: DawThemeId) -> Self {
        Self {
            theme_id,
            ..Self::default()
        }
    }

    pub fn select_frame(&mut self, frame_index: usize) {
        let clamped = frame_index.min(WAVETABLE_FRAME_COUNT.saturating_sub(1));
        self.active_frame = clamped;
        if WAVETABLE_FRAME_COUNT > 1 {
            self.morph = clamped as f32 / (WAVETABLE_FRAME_COUNT - 1) as f32;
        } else {
            self.morph = 0.0;
        }
    }

    pub fn set_morph(&mut self, morph: f32) {
        let safe = if morph.is_finite() {
            morph.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.morph = safe;
        if WAVETABLE_FRAME_COUNT > 1 {
            let max_idx = WAVETABLE_FRAME_COUNT - 1;
            self.active_frame = (safe * max_idx as f32).round() as usize;
            if self.active_frame > max_idx {
                self.active_frame = max_idx;
            }
        } else {
            self.active_frame = 0;
        }
    }

    pub fn select_preset(&mut self, preset: WavetablePresetKind) {
        self.preset = preset;
    }

    pub fn next_preset(&mut self) {
        self.preset = self.preset.next();
    }

    pub fn previous_preset(&mut self) {
        self.preset = self.preset.previous();
    }

    pub fn set_theme(&mut self, theme_id: DawThemeId) {
        self.theme_id = theme_id;
    }

    #[must_use]
    pub fn sample_morphed(&self, phase_norm: f32) -> f32 {
        let max_idx = WAVETABLE_FRAME_COUNT.saturating_sub(1);
        if max_idx == 0 {
            return self.preset.sample(0, phase_norm);
        }
        let safe_morph = if self.morph.is_finite() {
            self.morph.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let scaled = safe_morph * max_idx as f32;
        let left = (scaled.floor() as usize).min(max_idx);
        let right = (left + 1).min(max_idx);
        let frac = (scaled - left as f32).clamp(0.0, 1.0);
        let s0 = self.preset.sample(left, phase_norm);
        let s1 = self.preset.sample(right, phase_norm);
        (s0 * (1.0 - frac) + s1 * frac).clamp(-1.0, 1.0)
    }

    pub fn apply_action(&mut self, action: WavetableEditorAction) {
        match action {
            WavetableEditorAction::SelectFrame(idx) => self.select_frame(idx),
            WavetableEditorAction::SetMorph(m) => self.set_morph(m),
            WavetableEditorAction::SelectPreset(p) => self.select_preset(p),
            WavetableEditorAction::NextPreset => self.next_preset(),
            WavetableEditorAction::PreviousPreset => self.previous_preset(),
            WavetableEditorAction::SelectTheme(t) => self.set_theme(t),
            WavetableEditorAction::HoverChanged(target) => self.hovered = target,
            WavetableEditorAction::BeginMorphDrag(m) => {
                self.dragging_morph = true;
                self.set_morph(m);
            }
            WavetableEditorAction::EndMorphDrag => {
                self.dragging_morph = false;
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WavetableEditorLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub preset_bar_rect: Rect,
    pub preset_prev_rect: Rect,
    pub preset_next_rect: Rect,
    pub preset_pill_rects: [Rect; WAVETABLE_PRESET_COUNT],
    pub preview_card_rect: Rect,
    pub preview_plot_rect: Rect,
    pub frame_strip_rect: Rect,
    pub frame_slot_rects: [Rect; WAVETABLE_FRAME_COUNT],
    pub morph_card_rect: Rect,
    pub morph_track_rect: Rect,
    pub footer_rect: Rect,
    pub theme_pill_rects: [Rect; 4],
}

impl WavetableEditorLayout {
    #[must_use]
    pub fn compute(viewport: Rect) -> Self {
        let ox = viewport.origin.x;
        let oy = viewport.origin.y;
        let w = viewport.size.x.max(360.0);
        let h = viewport.size.y.max(320.0);
        let pad = 12.0_f32;
        let gap = 8.0_f32;
        let inner_w = (w - pad * 2.0).max(320.0);

        let root_rect = Rect::new(ox, oy, w, h);
        let header_h = 48.0_f32;
        let preset_h = 36.0_f32;
        let footer_h = 36.0_f32;
        let morph_h = 54.0_f32;

        let header_rect = Rect::new(ox + pad, oy + pad, inner_w, header_h);
        let preset_y = header_rect.origin.y + header_h + gap;
        let preset_bar_rect = Rect::new(ox + pad, preset_y, inner_w, preset_h);

        let nav_w = 70.0_f32;
        let inner_pad = 6.0_f32;
        let pill_y = preset_y + 5.0;
        let pill_h = preset_h - 10.0;
        let preset_prev_rect = Rect::new(ox + pad + inner_pad, pill_y, nav_w, pill_h);
        let preset_next_rect = Rect::new(
            ox + pad + inner_w - inner_pad - nav_w,
            pill_y,
            nav_w,
            pill_h,
        );
        let pills_left = preset_prev_rect.origin.x + nav_w + gap;
        let pills_right = preset_next_rect.origin.x - gap;
        let pills_avail = (pills_right - pills_left).max(120.0);
        let pill_gap = 6.0_f32;
        let pill_w = ((pills_avail - pill_gap * (WAVETABLE_PRESET_COUNT as f32 - 1.0))
            / WAVETABLE_PRESET_COUNT as f32)
            .max(20.0);
        let mut preset_pill_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); WAVETABLE_PRESET_COUNT];
        for (i, slot) in preset_pill_rects.iter_mut().enumerate() {
            *slot = Rect::new(pills_left + i as f32 * (pill_w + pill_gap), pill_y, pill_w, pill_h);
        }

        let footer_y = oy + h - pad - footer_h;
        let footer_rect = Rect::new(ox + pad, footer_y, inner_w, footer_h);

        let morph_y = footer_y - gap - morph_h;
        let morph_card_rect = Rect::new(ox + pad, morph_y, inner_w, morph_h);
        let morph_track_rect = Rect::new(
            morph_card_rect.origin.x + 14.0,
            morph_card_rect.origin.y + 30.0,
            (morph_card_rect.size.x - 28.0).max(80.0),
            12.0,
        );

        let remaining_top = preset_y + preset_h + gap;
        let remaining_h = (morph_y - gap - remaining_top).max(120.0);
        let strip_h = (remaining_h * 0.34).clamp(64.0, 108.0);
        let preview_h = (remaining_h - strip_h - gap).max(52.0);

        let preview_card_rect = Rect::new(ox + pad, remaining_top, inner_w, preview_h);
        let preview_plot_rect = Rect::new(
            preview_card_rect.origin.x + 12.0,
            preview_card_rect.origin.y + 26.0,
            (preview_card_rect.size.x - 24.0).max(80.0),
            (preview_card_rect.size.y - 36.0).max(24.0),
        );

        let strip_y = preview_card_rect.origin.y + preview_h + gap;
        let frame_strip_rect = Rect::new(ox + pad, strip_y, inner_w, strip_h);
        let slot_gap = 6.0_f32;
        let slot_area_x = frame_strip_rect.origin.x + 10.0;
        let slot_area_y = frame_strip_rect.origin.y + 22.0;
        let slot_area_w = (frame_strip_rect.size.x - 20.0).max(80.0);
        let slot_area_h = (frame_strip_rect.size.y - 30.0).max(28.0);
        let slot_w = ((slot_area_w - slot_gap * (WAVETABLE_FRAME_COUNT as f32 - 1.0))
            / WAVETABLE_FRAME_COUNT as f32)
            .max(12.0);
        let mut frame_slot_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); WAVETABLE_FRAME_COUNT];
        for (i, slot) in frame_slot_rects.iter_mut().enumerate() {
            *slot = Rect::new(
                slot_area_x + i as f32 * (slot_w + slot_gap),
                slot_area_y,
                slot_w,
                slot_area_h,
            );
        }

        let theme_pill_w = 52.0_f32;
        let theme_pill_h = 22.0_f32;
        let theme_gap = 5.0_f32;
        let theme_y = footer_rect.origin.y + (footer_h - theme_pill_h) * 0.5;
        let theme_x0 = footer_rect.origin.x + 8.0;
        let mut theme_pill_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); 4];
        for (i, slot) in theme_pill_rects.iter_mut().enumerate() {
            *slot = Rect::new(
                theme_x0 + i as f32 * (theme_pill_w + theme_gap),
                theme_y,
                theme_pill_w,
                theme_pill_h,
            );
        }

        Self {
            root_rect,
            header_rect,
            preset_bar_rect,
            preset_prev_rect,
            preset_next_rect,
            preset_pill_rects,
            preview_card_rect,
            preview_plot_rect,
            frame_strip_rect,
            frame_slot_rects,
            morph_card_rect,
            morph_track_rect,
            footer_rect,
            theme_pill_rects,
        }
    }

    #[must_use]
    pub fn morph_thumb_center(&self, morph: f32) -> Vec2 {
        let clamped = if morph.is_finite() {
            morph.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let x = self.morph_track_rect.origin.x + self.morph_track_rect.size.x * clamped;
        let y = self.morph_track_rect.origin.y + self.morph_track_rect.size.y * 0.5;
        Vec2::new(x, y)
    }

    #[must_use]
    pub fn morph_from_x(&self, x: f32) -> f32 {
        let width = self.morph_track_rect.size.x.max(1.0);
        if !x.is_finite() {
            return 0.0;
        }
        ((x - self.morph_track_rect.origin.x) / width).clamp(0.0, 1.0)
    }

    #[must_use]
    pub fn hit_test(&self, point: Vec2, current_morph: f32) -> WavetableEditorHitTarget {
        if !point.x.is_finite() || !point.y.is_finite() {
            return WavetableEditorHitTarget::None;
        }
        let thumb_center = self.morph_thumb_center(current_morph);
        let dx = point.x - thumb_center.x;
        let dy = point.y - thumb_center.y;
        if dx * dx + dy * dy <= 14.0 * 14.0 {
            return WavetableEditorHitTarget::MorphThumb;
        }
        let expanded_track = Rect::new(
            self.morph_track_rect.origin.x - 4.0,
            self.morph_track_rect.origin.y - 8.0,
            self.morph_track_rect.size.x + 8.0,
            self.morph_track_rect.size.y + 16.0,
        );
        if rect_contains(expanded_track, point) {
            return WavetableEditorHitTarget::MorphTrack;
        }
        for (i, rect) in self.frame_slot_rects.iter().enumerate() {
            if rect_contains(*rect, point) {
                return WavetableEditorHitTarget::FrameSlot(i);
            }
        }
        if rect_contains(self.preset_prev_rect, point) {
            return WavetableEditorHitTarget::PresetPrev;
        }
        if rect_contains(self.preset_next_rect, point) {
            return WavetableEditorHitTarget::PresetNext;
        }
        for (i, rect) in self.preset_pill_rects.iter().enumerate() {
            if rect_contains(*rect, point) {
                return WavetableEditorHitTarget::PresetPill(i);
            }
        }
        for (i, rect) in self.theme_pill_rects.iter().enumerate() {
            if rect_contains(*rect, point) {
                return WavetableEditorHitTarget::ThemePill(i);
            }
        }
        if rect_contains(self.preview_plot_rect, point) {
            return WavetableEditorHitTarget::PreviewPlot;
        }
        WavetableEditorHitTarget::None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WavetableEditorRenderStats {
    pub total_commands: usize,
    pub frame_slots_drawn: usize,
    pub preview_segments_drawn: usize,
    pub capped: bool,
}

#[must_use]
pub fn rect_contains(rect: Rect, point: Vec2) -> bool {
    let x0 = rect.origin.x;
    let y0 = rect.origin.y;
    let x1 = x0 + rect.size.x;
    let y1 = y0 + rect.size.y;
    point.x >= x0 && point.x <= x1 && point.y >= y0 && point.y <= y1
}

#[must_use]
pub const fn theme_label_zh(theme_id: DawThemeId) -> &'static str {
    match theme_id {
        DawThemeId::Dark => copy::COPY_THEME_DARK,
        DawThemeId::Light => copy::COPY_THEME_LIGHT,
        DawThemeId::WarmAnalog => copy::COPY_THEME_WARM,
        DawThemeId::HighContrast => copy::COPY_THEME_HIGH_CONTRAST,
    }
}

#[must_use]
pub fn handle_pointer_down(
    state: &mut WavetableEditorState,
    layout: &WavetableEditorLayout,
    point: Vec2,
) -> Option<WavetableEditorAction> {
    let target = layout.hit_test(point, state.morph);
    let action = match target {
        WavetableEditorHitTarget::FrameSlot(idx) => {
            Some(WavetableEditorAction::SelectFrame(idx))
        }
        WavetableEditorHitTarget::MorphThumb | WavetableEditorHitTarget::MorphTrack => {
            Some(WavetableEditorAction::BeginMorphDrag(
                layout.morph_from_x(point.x),
            ))
        }
        WavetableEditorHitTarget::PresetPill(idx) => {
            Some(WavetableEditorAction::SelectPreset(WavetablePresetKind::from_index(idx)))
        }
        WavetableEditorHitTarget::PresetPrev => Some(WavetableEditorAction::PreviousPreset),
        WavetableEditorHitTarget::PresetNext => Some(WavetableEditorAction::NextPreset),
        WavetableEditorHitTarget::ThemePill(idx) => {
            DawThemeId::from_index(idx).map(WavetableEditorAction::SelectTheme)
        }
        WavetableEditorHitTarget::PreviewPlot | WavetableEditorHitTarget::None => None,
    };
    if let Some(act) = action {
        state.apply_action(act);
    }
    action
}

#[must_use]
pub fn handle_pointer_move(
    state: &mut WavetableEditorState,
    layout: &WavetableEditorLayout,
    point: Vec2,
) -> Option<WavetableEditorAction> {
    if state.dragging_morph {
        let next_morph = layout.morph_from_x(point.x);
        let action = WavetableEditorAction::SetMorph(next_morph);
        state.apply_action(action);
        return Some(action);
    }
    let next_hover = layout.hit_test(point, state.morph);
    if next_hover != state.hovered {
        let action = WavetableEditorAction::HoverChanged(next_hover);
        state.apply_action(action);
        Some(action)
    } else {
        None
    }
}

#[must_use]
pub fn handle_pointer_up(state: &mut WavetableEditorState) -> Option<WavetableEditorAction> {
    if state.dragging_morph {
        let action = WavetableEditorAction::EndMorphDrag;
        state.apply_action(action);
        Some(action)
    } else {
        None
    }
}

#[must_use]
pub fn build_wavetable_editor_commands(
    state: &WavetableEditorState,
    viewport: Rect,
) -> Vec<Draw2dCommand> {
    let (cmds, _stats) = build_wavetable_editor_commands_with_stats(state, viewport);
    cmds
}

#[must_use]
pub fn build_wavetable_editor_commands_with_stats(
    state: &WavetableEditorState,
    viewport: Rect,
) -> (Vec<Draw2dCommand>, WavetableEditorRenderStats) {
    let layout = WavetableEditorLayout::compute(viewport);
    let colors = WavetableEditorColors::for_theme(state.theme_id);
    let mut cmds = Vec::with_capacity(256);
    let mut stats = WavetableEditorRenderStats::default();

    push_header_and_presets(&mut cmds, state, &layout, &colors);
    let preview_segments = push_preview_card(&mut cmds, state, &layout, &colors);
    stats.preview_segments_drawn = preview_segments;
    let frame_slots = push_frame_strip(&mut cmds, state, &layout, &colors);
    stats.frame_slots_drawn = frame_slots;
    push_morph_slider(&mut cmds, state, &layout, &colors);
    push_footer(&mut cmds, state, &layout, &colors);

    if cmds.len() > WAVETABLE_EDITOR_MAX_PRIMITIVES {
        cmds.truncate(WAVETABLE_EDITOR_MAX_PRIMITIVES);
        stats.capped = true;
    }
    stats.total_commands = cmds.len();
    (cmds, stats)
}

fn push_header_and_presets(
    cmds: &mut Vec<Draw2dCommand>,
    state: &WavetableEditorState,
    layout: &WavetableEditorLayout,
    colors: &WavetableEditorColors,
) {
    cmds.push(Draw2dCommand::Rect {
        rect: layout.root_rect,
        fill: WavetableEditorColors::draw2d(colors.canvas_bg),
        stroke: WavetableEditorColors::draw2d(colors.canvas_bg),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.header_rect,
        radii: [8.0; 4],
        fill: WavetableEditorColors::draw2d(colors.panel_bg),
        stroke: WavetableEditorColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let title_x = layout.header_rect.origin.x + 14.0;
    cmds.push(Draw2dCommand::text(
        Rect::new(title_x, layout.header_rect.origin.y + 8.0, 180.0, 18.0),
        copy::COPY_EDITOR_TITLE,
        14.0,
        WavetableEditorColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(title_x, layout.header_rect.origin.y + 27.0, 260.0, 14.0),
        copy::COPY_EDITOR_SUBTITLE,
        10.0,
        WavetableEditorColors::draw2d(colors.text_secondary),
    ));

    let badge_w = 104.0_f32;
    let badge_h = 26.0_f32;
    let badge_x = layout.header_rect.origin.x + layout.header_rect.size.x - badge_w - 12.0;
    let badge_y = layout.header_rect.origin.y + (layout.header_rect.size.y - badge_h) * 0.5;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(badge_x, badge_y, badge_w, badge_h),
        radii: [6.0; 4],
        fill: WavetableEditorColors::draw2d(colors.lcd_bg),
        stroke: WavetableEditorColors::draw2d(colors.lcd_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(badge_x + 8.0, badge_y + 6.0, badge_w - 16.0, 14.0),
        copy::format_frame_badge_zh(state.active_frame, WAVETABLE_FRAME_COUNT),
        10.5,
        WavetableEditorColors::draw2d(colors.lcd_digits),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.preset_bar_rect,
        radii: [6.0; 4],
        fill: WavetableEditorColors::draw2d(colors.panel_bg),
        stroke: WavetableEditorColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    push_pill_button(
        cmds,
        layout.preset_prev_rect,
        copy::COPY_BTN_PRESET_PREV,
        false,
        state.hovered == WavetableEditorHitTarget::PresetPrev,
        colors,
    );
    push_pill_button(
        cmds,
        layout.preset_next_rect,
        copy::COPY_BTN_PRESET_NEXT,
        false,
        state.hovered == WavetableEditorHitTarget::PresetNext,
        colors,
    );
    for (i, preset) in WavetablePresetKind::ALL.iter().enumerate() {
        let is_active = *preset == state.preset;
        let is_hovered = state.hovered == WavetableEditorHitTarget::PresetPill(i);
        push_pill_button(
            cmds,
            layout.preset_pill_rects[i],
            preset.label_zh(),
            is_active,
            is_hovered,
            colors,
        );
    }
}

fn push_pill_button(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    active: bool,
    hovered: bool,
    colors: &WavetableEditorColors,
) {
    let (fill, stroke, text_color) = if active {
        (colors.accent_primary, colors.focus_ring, colors.text_on_accent)
    } else if hovered {
        (colors.accent_soft, colors.selection_border, colors.text_primary)
    } else {
        (colors.card_bg, colors.control_border, colors.text_secondary)
    };
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill: WavetableEditorColors::draw2d(fill),
        stroke: WavetableEditorColors::draw2d(stroke),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(rect.origin.x + 6.0, rect.origin.y + 6.0, (rect.size.x - 12.0).max(8.0), 14.0),
        label,
        10.0,
        WavetableEditorColors::draw2d(text_color),
    ));
}

fn push_preview_card(
    cmds: &mut Vec<Draw2dCommand>,
    state: &WavetableEditorState,
    layout: &WavetableEditorLayout,
    colors: &WavetableEditorColors,
) -> usize {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.preview_card_rect,
        radii: [8.0; 4],
        fill: WavetableEditorColors::draw2d(colors.panel_bg),
        stroke: WavetableEditorColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.preview_card_rect.origin.x + 12.0,
            layout.preview_card_rect.origin.y + 7.0,
            180.0,
            15.0,
        ),
        copy::COPY_SECTION_PREVIEW,
        11.0,
        WavetableEditorColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.preview_card_rect.origin.x + layout.preview_card_rect.size.x - 180.0,
            layout.preview_card_rect.origin.y + 8.0,
            168.0,
            14.0,
        ),
        copy::format_morph_blend_zh(state.morph, WAVETABLE_FRAME_COUNT),
        10.0,
        WavetableEditorColors::draw2d(colors.text_secondary),
    ));

    let plot = layout.preview_plot_rect;
    cmds.push(Draw2dCommand::RoundedRect {
        rect: plot,
        radii: [6.0; 4],
        fill: WavetableEditorColors::draw2d(colors.canvas_bg),
        stroke: WavetableEditorColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let mid_y = plot.origin.y + plot.size.y * 0.5;
    cmds.push(Draw2dCommand::Line {
        start: Vec2::new(plot.origin.x + 6.0, mid_y),
        end: Vec2::new(plot.origin.x + plot.size.x - 6.0, mid_y),
        color: WavetableEditorColors::draw2d(colors.waveform_grid),
        width: 1.0,
        opacity: 0.75,
    });

    let amp = (plot.size.y * 0.40).max(4.0);
    let draw_w = (plot.size.x - 12.0).max(16.0);
    let start_x = plot.origin.x + 6.0;
    let mut prev = Vec2::new(start_x, mid_y - state.sample_morphed(0.0) * amp);
    let mut segments = 0usize;
    for i in 1..WAVETABLE_PREVIEW_SAMPLES {
        let phase = i as f32 / (WAVETABLE_PREVIEW_SAMPLES - 1) as f32;
        let x = start_x + phase * draw_w;
        let y = mid_y - state.sample_morphed(phase) * amp;
        let cur = Vec2::new(x, y);
        cmds.push(Draw2dCommand::Line {
            start: prev,
            end: cur,
            color: WavetableEditorColors::draw2d(colors.waveform_stroke),
            width: 2.0,
            opacity: 1.0,
        });
        prev = cur;
        segments += 1;
    }
    segments
}

fn push_frame_strip(
    cmds: &mut Vec<Draw2dCommand>,
    state: &WavetableEditorState,
    layout: &WavetableEditorLayout,
    colors: &WavetableEditorColors,
) -> usize {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.frame_strip_rect,
        radii: [8.0; 4],
        fill: WavetableEditorColors::draw2d(colors.panel_bg),
        stroke: WavetableEditorColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.frame_strip_rect.origin.x + 12.0,
            layout.frame_strip_rect.origin.y + 5.0,
            140.0,
            14.0,
        ),
        copy::COPY_SECTION_FRAME_STRIP,
        10.5,
        WavetableEditorColors::draw2d(colors.text_primary),
    ));

    let mut drawn = 0usize;
    for (idx, rect) in layout.frame_slot_rects.iter().enumerate() {
        let is_active = idx == state.active_frame;
        let is_hovered = state.hovered == WavetableEditorHitTarget::FrameSlot(idx);
        let fill = if is_active {
            colors.selection_fill
        } else if is_hovered {
            colors.overlay_bg
        } else {
            colors.card_bg
        };
        let stroke = if is_active {
            colors.selection_border
        } else if is_hovered {
            colors.border_strong
        } else {
            colors.border_subtle
        };
        let wave_color = if is_active {
            colors.accent_primary
        } else if idx % 2 == 0 {
            colors.frame_accent_even
        } else {
            colors.frame_accent_odd
        };

        cmds.push(Draw2dCommand::RoundedRect {
            rect: *rect,
            radii: [5.0; 4],
            fill: WavetableEditorColors::draw2d(fill),
            stroke: WavetableEditorColors::draw2d(stroke),
            stroke_width: if is_active { 1.6 } else { 1.0 },
            opacity: 1.0,
        });

        let pad_x = 5.0_f32;
        let mid_y = rect.origin.y + rect.size.y * 0.44;
        let amp = (rect.size.y * 0.28).max(3.0);
        let wave_w = (rect.size.x - pad_x * 2.0).max(6.0);
        let x0 = rect.origin.x + pad_x;
        let mut prev = Vec2::new(x0, mid_y - state.preset.sample(idx, 0.0) * amp);
        for s in 1..WAVETABLE_THUMB_SAMPLES {
            let phase = s as f32 / (WAVETABLE_THUMB_SAMPLES - 1) as f32;
            let cur = Vec2::new(x0 + phase * wave_w, mid_y - state.preset.sample(idx, phase) * amp);
            cmds.push(Draw2dCommand::Line {
                start: prev,
                end: cur,
                color: WavetableEditorColors::draw2d(wave_color),
                width: if is_active { 1.6 } else { 1.1 },
                opacity: if is_active { 1.0 } else { 0.85 },
            });
            prev = cur;
        }

        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 4.0,
                rect.origin.y + rect.size.y - 15.0,
                (rect.size.x - 8.0).max(8.0),
                12.0,
            ),
            copy::format_frame_slot_label_zh(idx),
            9.0,
            WavetableEditorColors::draw2d(if is_active {
                colors.text_primary
            } else {
                colors.text_secondary
            }),
        ));
        drawn += 1;
    }
    drawn
}

fn push_morph_slider(
    cmds: &mut Vec<Draw2dCommand>,
    state: &WavetableEditorState,
    layout: &WavetableEditorLayout,
    colors: &WavetableEditorColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.morph_card_rect,
        radii: [8.0; 4],
        fill: WavetableEditorColors::draw2d(colors.panel_bg),
        stroke: WavetableEditorColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.morph_card_rect.origin.x + 14.0,
            layout.morph_card_rect.origin.y + 8.0,
            120.0,
            14.0,
        ),
        copy::COPY_SECTION_MORPH,
        10.5,
        WavetableEditorColors::draw2d(colors.text_primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.morph_card_rect.origin.x + layout.morph_card_rect.size.x - 134.0,
            layout.morph_card_rect.origin.y + 8.0,
            120.0,
            14.0,
        ),
        copy::format_morph_percent_zh(state.morph),
        10.0,
        WavetableEditorColors::draw2d(colors.lcd_digits),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.morph_track_rect,
        radii: [6.0; 4],
        fill: WavetableEditorColors::draw2d(colors.card_bg),
        stroke: WavetableEditorColors::draw2d(colors.control_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let safe_morph = if state.morph.is_finite() {
        state.morph.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let fill_w = (layout.morph_track_rect.size.x * safe_morph).max(0.0);
    if fill_w > 1.0 {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: Rect::new(
                layout.morph_track_rect.origin.x,
                layout.morph_track_rect.origin.y,
                fill_w,
                layout.morph_track_rect.size.y,
            ),
            radii: [6.0; 4],
            fill: WavetableEditorColors::draw2d(colors.accent_primary),
            stroke: WavetableEditorColors::draw2d(colors.accent_primary),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    let thumb_center = layout.morph_thumb_center(safe_morph);
    let thumb_active = state.dragging_morph
        || state.hovered == WavetableEditorHitTarget::MorphThumb
        || state.hovered == WavetableEditorHitTarget::MorphTrack;
    cmds.push(Draw2dCommand::Circle {
        center: thumb_center,
        radius: if thumb_active { 10.5 } else { 9.0 },
        fill: WavetableEditorColors::draw2d(if thumb_active {
            colors.accent_hover
        } else {
            colors.playhead
        }),
        stroke: WavetableEditorColors::draw2d(colors.focus_ring),
        stroke_width: if thumb_active { 2.0 } else { 1.4 },
        opacity: 1.0,
    });
}

fn push_footer(
    cmds: &mut Vec<Draw2dCommand>,
    state: &WavetableEditorState,
    layout: &WavetableEditorLayout,
    colors: &WavetableEditorColors,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.footer_rect,
        radii: [6.0; 4],
        fill: WavetableEditorColors::draw2d(colors.panel_bg),
        stroke: WavetableEditorColors::draw2d(colors.border_subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    for (i, theme_id) in DawThemeId::ALL.iter().enumerate() {
        let is_active = *theme_id == state.theme_id;
        let is_hovered = state.hovered == WavetableEditorHitTarget::ThemePill(i);
        push_pill_button(
            cmds,
            layout.theme_pill_rects[i],
            theme_label_zh(*theme_id),
            is_active,
            is_hovered,
            colors,
        );
    }

    let hint_x = layout.theme_pill_rects[3].origin.x + layout.theme_pill_rects[3].size.x + 16.0;
    let hint_w = (layout.footer_rect.origin.x + layout.footer_rect.size.x - hint_x - 10.0).max(0.0);
    if hint_w >= 80.0 {
        cmds.push(Draw2dCommand::text(
            Rect::new(hint_x, layout.footer_rect.origin.y + 11.0, hint_w, 14.0),
            copy::COPY_FOOTER_HINT,
            9.5,
            WavetableEditorColors::draw2d(colors.text_secondary),
        ));
    }
}
