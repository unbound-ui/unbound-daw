use std::f32::consts::{PI, TAU};

use unbound_ui::math::{Rect, Vec2};

use crate::views::studio_theme::ssot::DawThemeId;
use crate::views::wavetable_grain_canvas_ui::copy::{
    COPY_MODE_ISOMETRIC, COPY_MODE_OVERLAY, COPY_MODE_SPECTRUM, COPY_WINDOW_BLACKMAN,
    COPY_WINDOW_GAUSSIAN, COPY_WINDOW_HANN, COPY_WINDOW_TUKEY,
};

pub const WAVETABLE_GRAIN_CANVAS_MAX_PRIMITIVES: usize = 1300;
pub const WAVETABLE_TOTAL_FRAMES: usize = 256;
pub const TERRAIN_SLICE_COUNT: usize = 16;
pub const TERRAIN_SEGMENTS_PER_SLICE: usize = 36;
pub const TERRAIN_POINTS_PER_SLICE: usize = TERRAIN_SEGMENTS_PER_SLICE + 1;
pub const SPECTRUM_BAND_COUNT: usize = 32;
pub const MAX_ACTIVE_GRAINS: usize = 64;
pub const FORMANT_SHIFT_MIN_ST: f32 = -24.0;
pub const FORMANT_SHIFT_MAX_ST: f32 = 24.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CanvasViewMode {
    IsometricTerrain,
    SpectrumProfile,
    #[default]
    DualOverlay,
}

impl CanvasViewMode {
    pub const ALL: [Self; 3] = [
        Self::IsometricTerrain,
        Self::SpectrumProfile,
        Self::DualOverlay,
    ];

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::IsometricTerrain => COPY_MODE_ISOMETRIC,
            Self::SpectrumProfile => COPY_MODE_SPECTRUM,
            Self::DualOverlay => COPY_MODE_OVERLAY,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GrainWindowKindMirror {
    #[default]
    Hann,
    Tukey,
    Blackman,
    Gaussian,
}

impl GrainWindowKindMirror {
    pub const ALL: [Self; 4] = [Self::Hann, Self::Tukey, Self::Blackman, Self::Gaussian];

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Hann => COPY_WINDOW_HANN,
            Self::Tukey => COPY_WINDOW_TUKEY,
            Self::Blackman => COPY_WINDOW_BLACKMAN,
            Self::Gaussian => COPY_WINDOW_GAUSSIAN,
        }
    }

    #[must_use]
    pub fn evaluate(self, u: f32) -> f32 {
        let t = u.clamp(0.0, 1.0);
        match self {
            Self::Hann => 0.5 * (1.0 - (TAU * t).cos()),
            Self::Tukey => {
                let alpha = 0.5_f32;
                let half_alpha = alpha * 0.5;
                if t < half_alpha {
                    0.5 * (1.0 + (PI * (2.0 * t / alpha - 1.0)).cos())
                } else if t <= 1.0 - half_alpha {
                    1.0
                } else {
                    0.5 * (1.0 + (PI * (2.0 * t / alpha - 2.0 / alpha + 1.0)).cos())
                }
            }
            Self::Blackman => 0.42 - 0.5 * (TAU * t).cos() + 0.08 * (2.0 * TAU * t).cos(),
            Self::Gaussian => {
                let centered = (t - 0.5) / 0.22;
                let raw = (-0.5 * centered * centered).exp();
                let edge = (-0.5 * (0.5_f32 / 0.22).powi(2)).exp();
                ((raw - edge) / (1.0 - edge)).clamp(0.0, 1.0)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerPhase {
    Down,
    Move,
    Up,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CanvasDragTarget {
    #[default]
    None,
    TerrainMorph,
    FormantHandle,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WavetableGrainCanvasAction {
    SetMorphPosition { position_norm: f32 },
    SetFormantShift { semitones: f32 },
    SelectViewMode(CanvasViewMode),
    SelectWindowKind(GrainWindowKindMirror),
    SetTheme(DawThemeId),
    BeginDrag(CanvasDragTarget),
    EndDrag,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GrainPlayheadTelemetry {
    pub active: bool,
    pub frame_pos_norm: f32,
    pub phase_norm: f32,
    pub life_progress: f32,
    pub window_amp: f32,
    pub pitch_offset_st: f32,
    pub pan: f32,
    pub reverse: bool,
}

impl Default for GrainPlayheadTelemetry {
    fn default() -> Self {
        Self {
            active: false,
            frame_pos_norm: 0.5,
            phase_norm: 0.5,
            life_progress: 0.5,
            window_amp: 0.0,
            pitch_offset_st: 0.0,
            pan: 0.0,
            reverse: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WavetableGrainRenderStats {
    pub chrome_primitives: usize,
    pub terrain_primitives: usize,
    pub spectrum_primitives: usize,
    pub grain_primitives: usize,
    pub interaction_primitives: usize,
    pub total_primitives: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WavetableGrainCanvasLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub view_mode_rects: [Rect; 3],
    pub theme_badge_rect: Rect,
    pub terrain_card_rect: Rect,
    pub terrain_plot_rect: Rect,
    pub spectrum_card_rect: Rect,
    pub spectrum_plot_rect: Rect,
    pub formant_rail_rect: Rect,
    pub footer_rect: Rect,
    pub window_pill_rects: [Rect; 4],
}

impl WavetableGrainCanvasLayout {
    #[must_use]
    pub fn compute(viewport: Vec2) -> Self {
        let w = viewport.x.max(640.0);
        let h = viewport.y.max(480.0);
        let pad = 14.0_f32;
        let gap = 10.0_f32;
        let header_h = 56.0_f32;
        let footer_h = 44.0_f32;

        let root_rect = Rect::new(0.0, 0.0, w, h);
        let header_rect = Rect::new(pad, pad, w - pad * 2.0, header_h);

        let theme_w = 94.0_f32;
        let theme_h = 28.0_f32;
        let theme_x = header_rect.origin.x + header_rect.size.x - theme_w - 10.0;
        let theme_y = header_rect.origin.y + (header_h - theme_h) * 0.5;
        let theme_badge_rect = Rect::new(theme_x, theme_y, theme_w, theme_h);

        let mode_w = 88.0_f32;
        let mode_h = 28.0_f32;
        let mode_gap = 6.0_f32;
        let modes_total_w = mode_w * 3.0 + mode_gap * 2.0;
        let modes_start_x = theme_x - modes_total_w - 12.0;
        let modes_y = theme_y;
        let view_mode_rects = [
            Rect::new(modes_start_x, modes_y, mode_w, mode_h),
            Rect::new(modes_start_x + mode_w + mode_gap, modes_y, mode_w, mode_h),
            Rect::new(
                modes_start_x + (mode_w + mode_gap) * 2.0,
                modes_y,
                mode_w,
                mode_h,
            ),
        ];

        let footer_y = h - pad - footer_h;
        let footer_rect = Rect::new(pad, footer_y, w - pad * 2.0, footer_h);

        let pill_w = 84.0_f32;
        let pill_h = 26.0_f32;
        let pill_gap = 6.0_f32;
        let pill_start_x = footer_rect.origin.x + 12.0;
        let pill_y = footer_rect.origin.y + (footer_h - pill_h) * 0.5;
        let window_pill_rects = [
            Rect::new(pill_start_x, pill_y, pill_w, pill_h),
            Rect::new(pill_start_x + pill_w + pill_gap, pill_y, pill_w, pill_h),
            Rect::new(
                pill_start_x + (pill_w + pill_gap) * 2.0,
                pill_y,
                pill_w,
                pill_h,
            ),
            Rect::new(
                pill_start_x + (pill_w + pill_gap) * 3.0,
                pill_y,
                pill_w,
                pill_h,
            ),
        ];

        let body_top = header_rect.origin.y + header_rect.size.y + gap;
        let body_bottom = footer_rect.origin.y - gap;
        let body_h = (body_bottom - body_top).max(200.0);

        let terrain_h = ((body_h - gap) * 0.65).max(120.0);
        let spectrum_h = (body_h - gap - terrain_h).max(80.0);

        let terrain_card_rect = Rect::new(pad, body_top, w - pad * 2.0, terrain_h);
        let terrain_plot_rect = Rect::new(
            terrain_card_rect.origin.x + 14.0,
            terrain_card_rect.origin.y + 32.0,
            (terrain_card_rect.size.x - 28.0).max(120.0),
            (terrain_card_rect.size.y - 44.0).max(60.0),
        );

        let spectrum_card_rect =
            Rect::new(pad, body_top + terrain_h + gap, w - pad * 2.0, spectrum_h);
        let spectrum_plot_rect = Rect::new(
            spectrum_card_rect.origin.x + 14.0,
            spectrum_card_rect.origin.y + 30.0,
            (spectrum_card_rect.size.x - 28.0).max(120.0),
            (spectrum_card_rect.size.y - 54.0).max(40.0),
        );

        let formant_rail_rect = Rect::new(
            spectrum_plot_rect.origin.x,
            spectrum_plot_rect.origin.y + spectrum_plot_rect.size.y + 6.0,
            spectrum_plot_rect.size.x,
            14.0,
        );

        Self {
            root_rect,
            header_rect,
            view_mode_rects,
            theme_badge_rect,
            terrain_card_rect,
            terrain_plot_rect,
            spectrum_card_rect,
            spectrum_plot_rect,
            formant_rail_rect,
            footer_rect,
            window_pill_rects,
        }
    }

    #[must_use]
    pub fn formant_handle_center(&self, semitones: f32) -> Vec2 {
        let safe = if semitones.is_finite() {
            semitones.clamp(FORMANT_SHIFT_MIN_ST, FORMANT_SHIFT_MAX_ST)
        } else {
            0.0
        };
        let norm = (safe - FORMANT_SHIFT_MIN_ST) / (FORMANT_SHIFT_MAX_ST - FORMANT_SHIFT_MIN_ST);
        let x = self.formant_rail_rect.origin.x + norm * self.formant_rail_rect.size.x;
        let y = self.formant_rail_rect.origin.y + self.formant_rail_rect.size.y * 0.5;
        Vec2::new(x, y)
    }

    #[must_use]
    pub fn rect_contains(rect: Rect, pt: Vec2) -> bool {
        pt.x >= rect.origin.x
            && pt.x <= rect.origin.x + rect.size.x
            && pt.y >= rect.origin.y
            && pt.y <= rect.origin.y + rect.size.y
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WavetableGrainCanvasState {
    pub theme_id: DawThemeId,
    pub view_mode: CanvasViewMode,
    pub window_kind: GrainWindowKindMirror,
    pub morph_position: f32,
    pub formant_shift_st: f32,
    pub harmonic_tilt: f32,
    pub active_drag: CanvasDragTarget,
    pub terrain_slices: [[f32; TERRAIN_POINTS_PER_SLICE]; TERRAIN_SLICE_COUNT],
    pub spectrum_bands: [f32; SPECTRUM_BAND_COUNT],
    pub formant_envelope: [f32; SPECTRUM_BAND_COUNT],
    pub grains: [GrainPlayheadTelemetry; MAX_ACTIVE_GRAINS],
    pub active_grain_count: usize,
}

impl WavetableGrainCanvasState {
    #[must_use]
    pub fn full_load_showcase(theme_id: DawThemeId, view_mode: CanvasViewMode) -> Self {
        let mut state = Self {
            theme_id,
            view_mode,
            window_kind: GrainWindowKindMirror::Hann,
            morph_position: 0.498,
            formant_shift_st: 3.5,
            harmonic_tilt: 0.35,
            active_drag: CanvasDragTarget::None,
            terrain_slices: [[0.0; TERRAIN_POINTS_PER_SLICE]; TERRAIN_SLICE_COUNT],
            spectrum_bands: [0.0; SPECTRUM_BAND_COUNT],
            formant_envelope: [0.0; SPECTRUM_BAND_COUNT],
            grains: [GrainPlayheadTelemetry::default(); MAX_ACTIVE_GRAINS],
            active_grain_count: MAX_ACTIVE_GRAINS,
        };
        state.rebuild_terrain_slices();
        state.rebuild_spectrum_and_formant();
        state.rebuild_full_grain_swarm();
        state
    }

    #[must_use]
    pub fn active_frame_one_based(&self) -> usize {
        let norm = self.morph_position.clamp(0.0, 1.0);
        let idx = (norm * (WAVETABLE_TOTAL_FRAMES.saturating_sub(1)) as f32).round() as usize;
        (idx + 1).clamp(1, WAVETABLE_TOTAL_FRAMES)
    }

    #[must_use]
    pub fn active_slice_index(&self) -> usize {
        let norm = self.morph_position.clamp(0.0, 1.0);
        let idx = (norm * (TERRAIN_SLICE_COUNT.saturating_sub(1)) as f32).round() as usize;
        idx.min(TERRAIN_SLICE_COUNT.saturating_sub(1))
    }

    pub fn rebuild_terrain_slices(&mut self) {
        for (slice_idx, slice) in self.terrain_slices.iter_mut().enumerate() {
            let depth = slice_idx as f32 / (TERRAIN_SLICE_COUNT.saturating_sub(1)) as f32;
            for (pt_idx, sample) in slice.iter_mut().enumerate() {
                let phase = pt_idx as f32 / TERRAIN_SEGMENTS_PER_SLICE as f32;
                let fundamental = (TAU * phase).sin();
                let second = (2.0 * TAU * phase + depth * 1.4).sin() * (0.25 + 0.35 * depth);
                let third = (3.0 * TAU * phase - depth * 2.1).sin() * (0.12 + 0.28 * depth * depth);
                let fifth = (5.0 * TAU * phase + depth * 3.2).sin() * (0.18 * (depth * PI).sin());
                let envelope = (PI * phase).sin().max(0.0).powf(0.45);
                let val = (fundamental * 0.56 + second * 0.28 + third * 0.16 + fifth) * envelope;
                *sample = val.clamp(-1.0, 1.0);
            }
        }
    }

    pub fn rebuild_spectrum_and_formant(&mut self) {
        let morph = self.morph_position.clamp(0.0, 1.0);
        let shift_norm = (self.formant_shift_st / 24.0).clamp(-1.0, 1.0);
        let f1_center = (0.22 + shift_norm * 0.14).clamp(0.06, 0.88);
        let f2_center = (0.56 + shift_norm * 0.18).clamp(0.18, 0.94);

        for band in 0..SPECTRUM_BAND_COUNT {
            let x = band as f32 / (SPECTRUM_BAND_COUNT.saturating_sub(1)) as f32;
            let d1 = (x - f1_center) / 0.11;
            let d2 = (x - f2_center) / 0.14;
            let formant = (0.88 * (-0.5 * d1 * d1).exp() + 0.62 * (-0.5 * d2 * d2).exp() + 0.12)
                .clamp(0.08, 1.0);
            self.formant_envelope[band] = formant;

            let harmonic_decay = (1.0 - x * 0.68).max(0.14);
            let tilt_gain = (1.0 + self.harmonic_tilt * (x - 0.45) * 0.35).clamp(0.4, 1.45);
            let ripple = 0.72 + 0.28 * ((x * 14.0 + morph * 5.2).cos());
            let energy = (formant * harmonic_decay * tilt_gain * ripple).clamp(0.05, 1.0);
            self.spectrum_bands[band] = energy;
        }
    }

    pub fn rebuild_full_grain_swarm(&mut self) {
        let center_morph = self.morph_position.clamp(0.0, 1.0);
        for (idx, grain) in self.grains.iter_mut().enumerate() {
            let h1 = splitmix_unit(idx as u64 + 17);
            let h2 = splitmix_unit(idx as u64 * 31 + 103);
            let h3 = splitmix_unit(idx as u64 * 67 + 251);
            let spread = (h1 - 0.5) * 0.52;
            let frame_pos_norm = (center_morph + spread).clamp(0.04, 0.96);
            let phase_norm = (0.06 + h2 * 0.88).clamp(0.05, 0.95);
            let life_progress = (0.08 + h3 * 0.84).clamp(0.05, 0.95);
            let window_amp = self.window_kind.evaluate(life_progress);
            let reverse = idx % 4 == 3;
            let pan = (h2 * 2.0 - 1.0).clamp(-1.0, 1.0);
            let pitch_offset_st = ((h3 - 0.5) * 6.0).clamp(-12.0, 12.0);
            *grain = GrainPlayheadTelemetry {
                active: true,
                frame_pos_norm,
                phase_norm,
                life_progress,
                window_amp,
                pitch_offset_st,
                pan,
                reverse,
            };
        }
        self.active_grain_count = MAX_ACTIVE_GRAINS;
    }
}

fn splitmix_unit(mut x: u64) -> f32 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^= x >> 31;
    let mantissa = (x >> 40) as u32;
    mantissa as f32 / ((1_u32 << 24) as f32)
}

pub fn apply_canvas_action(
    state: &mut WavetableGrainCanvasState,
    action: &WavetableGrainCanvasAction,
) {
    match *action {
        WavetableGrainCanvasAction::SetMorphPosition { position_norm } => {
            if position_norm.is_finite() {
                state.morph_position = position_norm.clamp(0.0, 1.0);
                state.rebuild_spectrum_and_formant();
                state.rebuild_full_grain_swarm();
            }
        }
        WavetableGrainCanvasAction::SetFormantShift { semitones } => {
            if semitones.is_finite() {
                state.formant_shift_st =
                    semitones.clamp(FORMANT_SHIFT_MIN_ST, FORMANT_SHIFT_MAX_ST);
                state.rebuild_spectrum_and_formant();
            }
        }
        WavetableGrainCanvasAction::SelectViewMode(mode) => {
            state.view_mode = mode;
        }
        WavetableGrainCanvasAction::SelectWindowKind(kind) => {
            state.window_kind = kind;
            for grain in &mut state.grains {
                if grain.active {
                    grain.window_amp = kind.evaluate(grain.life_progress);
                }
            }
        }
        WavetableGrainCanvasAction::SetTheme(theme_id) => {
            state.theme_id = theme_id;
        }
        WavetableGrainCanvasAction::BeginDrag(target) => {
            state.active_drag = target;
        }
        WavetableGrainCanvasAction::EndDrag => {
            state.active_drag = CanvasDragTarget::None;
        }
    }
}
