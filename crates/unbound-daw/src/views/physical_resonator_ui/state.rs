use std::f32::consts::PI;

use unbound_ui::math::{Rect, Vec2};

use crate::views::physical_resonator_ui::copy::{
    COPY_GEO_BAR, COPY_GEO_MEMBRANE, COPY_GEO_STRING, COPY_GEO_TUBE, COPY_MATERIAL_GLASS,
    COPY_MATERIAL_NYLON, COPY_MATERIAL_STEEL, COPY_MATERIAL_VELLUM, COPY_MATERIAL_WOOD,
    COPY_STATUS_EXCITED, COPY_STATUS_GEOMETRY_CHANGED, COPY_STATUS_HANDLE_MOVED,
    COPY_STATUS_MORPH_UPDATED, COPY_STATUS_READY,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const MAX_PHYSICAL_RESONATOR_PRIMITIVES: usize = 1350;
pub const MODAL_PARTIAL_COUNT: usize = 32;
pub const MATERIAL_ANCHOR_COUNT: usize = 5;

const MIN_HANDLE_POS: f32 = 0.05;
const MAX_HANDLE_POS: f32 = 0.95;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PointerPhase {
    #[default]
    Down,
    Move,
    Up,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ResonatorDragTarget {
    #[default]
    None,
    MaterialMorphPad,
    ExciterPosition,
    PickupLeft,
    PickupRight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ResonatorGeometryKind {
    #[default]
    WaveguideString,
    ModalBar,
    CircularMembrane,
    CylindricalTube,
}

impl ResonatorGeometryKind {
    pub const ALL: [Self; 4] = [
        Self::WaveguideString,
        Self::ModalBar,
        Self::CircularMembrane,
        Self::CylindricalTube,
    ];

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::WaveguideString => 0,
            Self::ModalBar => 1,
            Self::CircularMembrane => 2,
            Self::CylindricalTube => 3,
        }
    }

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::WaveguideString => COPY_GEO_STRING,
            Self::ModalBar => COPY_GEO_BAR,
            Self::CircularMembrane => COPY_GEO_MEMBRANE,
            Self::CylindricalTube => COPY_GEO_TUBE,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaterialAnchorKind {
    Nylon,
    Wood,
    Vellum,
    Glass,
    Steel,
}

impl MaterialAnchorKind {
    pub const ALL: [Self; MATERIAL_ANCHOR_COUNT] = [
        Self::Nylon,
        Self::Wood,
        Self::Vellum,
        Self::Glass,
        Self::Steel,
    ];

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Nylon => 0,
            Self::Wood => 1,
            Self::Vellum => 2,
            Self::Glass => 3,
            Self::Steel => 4,
        }
    }

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Nylon => COPY_MATERIAL_NYLON,
            Self::Wood => COPY_MATERIAL_WOOD,
            Self::Vellum => COPY_MATERIAL_VELLUM,
            Self::Glass => COPY_MATERIAL_GLASS,
            Self::Steel => COPY_MATERIAL_STEEL,
        }
    }

    #[must_use]
    pub const fn coordinates(self) -> (f32, f32) {
        match self {
            Self::Nylon => (0.18, 0.28),
            Self::Wood => (0.44, 0.56),
            Self::Vellum => (0.20, 0.78),
            Self::Glass => (0.82, 0.18),
            Self::Steel => (0.84, 0.48),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ResonatorStatusNotice {
    #[default]
    Ready,
    MorphUpdated,
    GeometryChanged,
    HandleMoved,
    Excited,
}

impl ResonatorStatusNotice {
    #[must_use]
    pub const fn message_zh(self) -> &'static str {
        match self {
            Self::Ready => COPY_STATUS_READY,
            Self::MorphUpdated => COPY_STATUS_MORPH_UPDATED,
            Self::GeometryChanged => COPY_STATUS_GEOMETRY_CHANGED,
            Self::HandleMoved => COPY_STATUS_HANDLE_MOVED,
            Self::Excited => COPY_STATUS_EXCITED,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PhysicalResonatorUiAction {
    SelectGeometry(ResonatorGeometryKind),
    SelectMaterialAnchor(MaterialAnchorKind),
    BeginDrag(ResonatorDragTarget),
    UpdateMaterialMorph { stiffness: f32, damping: f32 },
    SetExciterPosition(f32),
    SetPickupLeft(f32),
    SetPickupRight(f32),
    EndDrag,
    TriggerExcitation { velocity: f32 },
    AdvanceSpectrum { dt_sec: f32 },
    SetTheme(DawThemeId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PhysicalResonatorRenderStats {
    pub chrome_primitives: usize,
    pub morph_pad_primitives: usize,
    pub geometry_primitives: usize,
    pub spectrum_primitives: usize,
    pub total_primitives: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhysicalResonatorUiState {
    pub theme_id: DawThemeId,
    pub geometry: ResonatorGeometryKind,
    pub stiffness: f32,
    pub damping: f32,
    pub inharmonicity: f32,
    pub exciter_position: f32,
    pub pickup_left: f32,
    pub pickup_right: f32,
    pub active_drag: ResonatorDragTarget,
    pub selected_anchor: Option<MaterialAnchorKind>,
    pub modal_ratios: [f32; MODAL_PARTIAL_COUNT],
    pub modal_energies: [f32; MODAL_PARTIAL_COUNT],
    pub modal_peaks: [f32; MODAL_PARTIAL_COUNT],
    pub excitation_phase: f32,
    pub status_notice: ResonatorStatusNotice,
}

impl Default for PhysicalResonatorUiState {
    fn default() -> Self {
        Self::default_idle(DawThemeId::Dark)
    }
}

impl PhysicalResonatorUiState {
    #[must_use]
    pub fn default_idle(theme_id: DawThemeId) -> Self {
        let mut state = Self {
            theme_id,
            geometry: ResonatorGeometryKind::WaveguideString,
            stiffness: 0.44,
            damping: 0.56,
            inharmonicity: 0.22,
            exciter_position: 0.26,
            pickup_left: 0.62,
            pickup_right: 0.80,
            active_drag: ResonatorDragTarget::None,
            selected_anchor: Some(MaterialAnchorKind::Wood),
            modal_ratios: [1.0; MODAL_PARTIAL_COUNT],
            modal_energies: [0.0; MODAL_PARTIAL_COUNT],
            modal_peaks: [0.0; MODAL_PARTIAL_COUNT],
            excitation_phase: 0.35,
            status_notice: ResonatorStatusNotice::Ready,
        };
        state.recompute_modal_ratios();
        state.recompute_modal_spectrum(0.45, true);
        state
    }

    #[must_use]
    pub fn acoustic_showcase(theme_id: DawThemeId) -> Self {
        let mut state = Self::default_idle(theme_id);
        state.geometry = ResonatorGeometryKind::WaveguideString;
        state.stiffness = 0.64;
        state.damping = 0.34;
        state.inharmonicity = compute_inharmonicity(state.geometry, state.stiffness);
        state.exciter_position = 0.24;
        state.pickup_left = 0.56;
        state.pickup_right = 0.78;
        state.selected_anchor = None;
        state.excitation_phase = 0.72;
        state.recompute_modal_ratios();
        state.recompute_modal_spectrum(0.95, true);
        state.advance_spectrum(0.08);
        state
    }

    #[must_use]
    pub fn full_load_showcase(theme_id: DawThemeId, geometry: ResonatorGeometryKind) -> Self {
        let mut state = Self::acoustic_showcase(theme_id);
        state.geometry = geometry;
        state.active_drag = ResonatorDragTarget::ExciterPosition;
        state.inharmonicity = compute_inharmonicity(geometry, state.stiffness);
        state.recompute_modal_ratios();
        state.recompute_modal_spectrum(1.0, true);
        state
    }

    #[must_use]
    pub fn active_mode_count(&self) -> usize {
        self.modal_energies
            .iter()
            .filter(|&&energy| energy >= 0.02)
            .count()
    }

    pub fn recompute_modal_ratios(&mut self) {
        self.inharmonicity = compute_inharmonicity(self.geometry, self.stiffness);
        let disp = self.inharmonicity;
        let mut idx = 0;
        while idx < MODAL_PARTIAL_COUNT {
            let n = (idx + 1) as f32;
            let ratio = match self.geometry {
                ResonatorGeometryKind::WaveguideString => {
                    let b = 0.00045 + disp * 0.0038;
                    n * (1.0 + b * n * n).sqrt()
                }
                ResonatorGeometryKind::ModalBar => {
                    let base = (2.0 * n + 1.0) / 3.0;
                    base * base * (1.0 + disp * 0.04 * (n - 1.0)) * 0.55 + 0.45
                }
                ResonatorGeometryKind::CircularMembrane => {
                    let radial = 1.0 + (n - 1.0) * (0.58 + disp * 0.14);
                    let ripple = 0.09 * (n * 1.37).sin().abs();
                    radial + ripple
                }
                ResonatorGeometryKind::CylindricalTube => {
                    let odd_shift = if idx % 2 == 0 {
                        1.0
                    } else {
                        1.02 + disp * 0.06
                    };
                    n * odd_shift * (1.0 + disp * 0.012 * (n - 1.0))
                }
            };
            self.modal_ratios[idx] = ratio.max(1.0);
            idx += 1;
        }
    }

    pub fn recompute_modal_spectrum(&mut self, velocity: f32, reset_peaks: bool) {
        let vel = velocity.clamp(0.05, 1.0);
        let brightness = 0.45 + self.stiffness * 0.55;
        let damp_slope = 0.045 + self.damping * 0.14;
        let mut idx = 0;
        while idx < MODAL_PARTIAL_COUNT {
            let n = (idx + 1) as f32;
            let exc_coupling = (n * PI * self.exciter_position).sin().abs().max(0.18);
            let pick_l = (n * PI * self.pickup_left).sin().abs();
            let pick_r = (n * PI * self.pickup_right).sin().abs();
            let pickup_mix = ((pick_l + pick_r) * 0.5).max(0.22);
            let decay_env = (-damp_slope * (n - 1.0) / brightness).exp();
            let raw = (vel * decay_env * (0.35 + 0.65 * exc_coupling) * (0.4 + 0.6 * pickup_mix))
                .clamp(0.03, 1.0);
            self.modal_energies[idx] = raw;
            if reset_peaks || raw > self.modal_peaks[idx] {
                self.modal_peaks[idx] = raw;
            }
            idx += 1;
        }
    }

    pub fn advance_spectrum(&mut self, dt_sec: f32) {
        let dt = dt_sec.clamp(0.0, 1.0);
        self.excitation_phase = (self.excitation_phase + dt * 4.2) % 1.0;
        let mut idx = 0;
        while idx < MODAL_PARTIAL_COUNT {
            let n = (idx + 1) as f32;
            let rate = 0.45 + self.damping * 2.2 + n * 0.06;
            let decayed = (self.modal_energies[idx] * (-rate * dt).exp()).max(0.02);
            self.modal_energies[idx] = decayed;
            let peak_drop = dt * (0.28 + self.damping * 0.35);
            let next_peak = (self.modal_peaks[idx] - peak_drop).max(decayed);
            self.modal_peaks[idx] = next_peak.clamp(0.0, 1.0);
            idx += 1;
        }
    }
}

#[must_use]
fn compute_inharmonicity(geometry: ResonatorGeometryKind, stiffness: f32) -> f32 {
    let base = match geometry {
        ResonatorGeometryKind::WaveguideString => 0.14,
        ResonatorGeometryKind::ModalBar => 0.58,
        ResonatorGeometryKind::CircularMembrane => 0.46,
        ResonatorGeometryKind::CylindricalTube => 0.22,
    };
    (base + stiffness * 0.38).clamp(0.0, 1.0)
}

#[must_use]
fn nearest_anchor(stiffness: f32, damping: f32) -> Option<MaterialAnchorKind> {
    let mut best: Option<(MaterialAnchorKind, f32)> = None;
    for anchor in MaterialAnchorKind::ALL {
        let (ax, ay) = anchor.coordinates();
        let dx = stiffness - ax;
        let dy = damping - ay;
        let dist_sq = dx * dx + dy * dy;
        if dist_sq <= 0.0036 {
            let replace = match best {
                None => true,
                Some((_, prev)) => dist_sq < prev,
            };
            if replace {
                best = Some((anchor, dist_sq));
            }
        }
    }
    best.map(|(kind, _)| kind)
}

pub fn apply_resonator_action(
    state: &mut PhysicalResonatorUiState,
    action: &PhysicalResonatorUiAction,
) {
    match *action {
        PhysicalResonatorUiAction::SelectGeometry(geometry) => {
            state.geometry = geometry;
            state.recompute_modal_ratios();
            state.recompute_modal_spectrum(0.92, true);
            state.status_notice = ResonatorStatusNotice::GeometryChanged;
        }
        PhysicalResonatorUiAction::SelectMaterialAnchor(anchor) => {
            let (stiffness, damping) = anchor.coordinates();
            state.stiffness = stiffness.clamp(0.0, 1.0);
            state.damping = damping.clamp(0.0, 1.0);
            state.selected_anchor = Some(anchor);
            state.recompute_modal_ratios();
            state.recompute_modal_spectrum(0.88, false);
            state.status_notice = ResonatorStatusNotice::MorphUpdated;
        }
        PhysicalResonatorUiAction::BeginDrag(target) => {
            state.active_drag = target;
        }
        PhysicalResonatorUiAction::UpdateMaterialMorph { stiffness, damping } => {
            state.stiffness = stiffness.clamp(0.0, 1.0);
            state.damping = damping.clamp(0.0, 1.0);
            state.selected_anchor = nearest_anchor(state.stiffness, state.damping);
            state.recompute_modal_ratios();
            state.recompute_modal_spectrum(0.85, false);
            state.status_notice = ResonatorStatusNotice::MorphUpdated;
        }
        PhysicalResonatorUiAction::SetExciterPosition(pos) => {
            state.exciter_position = pos.clamp(MIN_HANDLE_POS, MAX_HANDLE_POS);
            state.recompute_modal_spectrum(0.88, false);
            state.status_notice = ResonatorStatusNotice::HandleMoved;
        }
        PhysicalResonatorUiAction::SetPickupLeft(pos) => {
            state.pickup_left = pos.clamp(MIN_HANDLE_POS, MAX_HANDLE_POS);
            state.recompute_modal_spectrum(0.84, false);
            state.status_notice = ResonatorStatusNotice::HandleMoved;
        }
        PhysicalResonatorUiAction::SetPickupRight(pos) => {
            state.pickup_right = pos.clamp(MIN_HANDLE_POS, MAX_HANDLE_POS);
            state.recompute_modal_spectrum(0.84, false);
            state.status_notice = ResonatorStatusNotice::HandleMoved;
        }
        PhysicalResonatorUiAction::EndDrag => {
            state.active_drag = ResonatorDragTarget::None;
        }
        PhysicalResonatorUiAction::TriggerExcitation { velocity } => {
            state.excitation_phase = (state.excitation_phase + 0.19) % 1.0;
            state.recompute_modal_spectrum(velocity, true);
            state.status_notice = ResonatorStatusNotice::Excited;
        }
        PhysicalResonatorUiAction::AdvanceSpectrum { dt_sec } => {
            state.advance_spectrum(dt_sec);
        }
        PhysicalResonatorUiAction::SetTheme(theme_id) => {
            state.theme_id = theme_id;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhysicalResonatorLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub geometry_tab_rects: [Rect; 4],
    pub theme_badge_rect: Rect,
    pub morph_card_rect: Rect,
    pub morph_plot_rect: Rect,
    pub geometry_card_rect: Rect,
    pub geometry_stage_rect: Rect,
    pub handle_rail_rect: Rect,
    pub spectrum_card_rect: Rect,
    pub spectrum_plot_rect: Rect,
    pub footer_rect: Rect,
}

impl PhysicalResonatorLayout {
    #[must_use]
    pub fn compute(viewport_size: Vec2) -> Self {
        let width = viewport_size.x.max(960.0);
        let height = viewport_size.y.max(680.0);
        let pad = 14.0;
        let gap = 12.0;

        let root_rect = Rect::new(0.0, 0.0, width, height);
        let header_h = 52.0;
        let footer_h = 30.0;
        let header_rect = Rect::new(pad, pad, width - pad * 2.0, header_h);
        let footer_rect = Rect::new(pad, height - pad - footer_h, width - pad * 2.0, footer_h);

        let theme_w = 78.0;
        let theme_badge_rect = Rect::new(
            header_rect.origin.x + header_rect.size.x - theme_w - 10.0,
            header_rect.origin.y + 12.0,
            theme_w,
            28.0,
        );

        let tab_w = if width >= 1160.0 { 88.0 } else { 76.0 };
        let tab_gap = 6.0;
        let tabs_total_w = tab_w * 4.0 + tab_gap * 3.0;
        let tabs_start_x = theme_badge_rect.origin.x - 14.0 - tabs_total_w;
        let geometry_tab_rects = [
            Rect::new(tabs_start_x, header_rect.origin.y + 12.0, tab_w, 28.0),
            Rect::new(
                tabs_start_x + (tab_w + tab_gap),
                header_rect.origin.y + 12.0,
                tab_w,
                28.0,
            ),
            Rect::new(
                tabs_start_x + (tab_w + tab_gap) * 2.0,
                header_rect.origin.y + 12.0,
                tab_w,
                28.0,
            ),
            Rect::new(
                tabs_start_x + (tab_w + tab_gap) * 3.0,
                header_rect.origin.y + 12.0,
                tab_w,
                28.0,
            ),
        ];

        let content_top = header_rect.origin.y + header_rect.size.y + gap;
        let content_bottom = footer_rect.origin.y - gap;
        let content_h = (content_bottom - content_top).max(460.0);
        let content_w = width - pad * 2.0;

        let top_row_h = (content_h * 0.56).floor();
        let bottom_row_h = (content_h - top_row_h - gap).max(190.0);

        let morph_w = ((content_w - gap) * 0.41).floor();
        let geom_w = (content_w - gap - morph_w).max(360.0);

        let morph_card_rect = Rect::new(pad, content_top, morph_w, top_row_h);
        let geometry_card_rect = Rect::new(pad + morph_w + gap, content_top, geom_w, top_row_h);
        let spectrum_card_rect =
            Rect::new(pad, content_top + top_row_h + gap, content_w, bottom_row_h);

        let morph_plot_rect = Rect::new(
            morph_card_rect.origin.x + 42.0,
            morph_card_rect.origin.y + 44.0,
            (morph_card_rect.size.x - 58.0).max(180.0),
            (morph_card_rect.size.y - 76.0).max(140.0),
        );

        let geometry_stage_rect = Rect::new(
            geometry_card_rect.origin.x + 18.0,
            geometry_card_rect.origin.y + 44.0,
            (geometry_card_rect.size.x - 36.0).max(260.0),
            (geometry_card_rect.size.y - 102.0).max(120.0),
        );

        let handle_rail_rect = Rect::new(
            geometry_stage_rect.origin.x + 18.0,
            geometry_stage_rect.origin.y + geometry_stage_rect.size.y + 8.0,
            (geometry_stage_rect.size.x - 36.0).max(220.0),
            36.0,
        );

        let spectrum_plot_rect = Rect::new(
            spectrum_card_rect.origin.x + 44.0,
            spectrum_card_rect.origin.y + 40.0,
            (spectrum_card_rect.size.x - 62.0).max(360.0),
            (spectrum_card_rect.size.y - 74.0).max(110.0),
        );

        Self {
            root_rect,
            header_rect,
            geometry_tab_rects,
            theme_badge_rect,
            morph_card_rect,
            morph_plot_rect,
            geometry_card_rect,
            geometry_stage_rect,
            handle_rail_rect,
            spectrum_card_rect,
            spectrum_plot_rect,
            footer_rect,
        }
    }

    #[must_use]
    pub fn morph_point(&self, stiffness: f32, damping: f32) -> Vec2 {
        let sx = stiffness.clamp(0.0, 1.0);
        let dy = damping.clamp(0.0, 1.0);
        Vec2::new(
            self.morph_plot_rect.origin.x + sx * self.morph_plot_rect.size.x,
            self.morph_plot_rect.origin.y + (1.0 - dy) * self.morph_plot_rect.size.y,
        )
    }

    #[must_use]
    pub fn handle_x(&self, normalized_pos: f32) -> f32 {
        self.handle_rail_rect.origin.x
            + normalized_pos.clamp(MIN_HANDLE_POS, MAX_HANDLE_POS) * self.handle_rail_rect.size.x
    }

    #[must_use]
    pub fn handle_center(&self, normalized_pos: f32, row_offset: f32) -> Vec2 {
        Vec2::new(
            self.handle_x(normalized_pos),
            self.geometry_stage_rect.origin.y + self.geometry_stage_rect.size.y * row_offset,
        )
    }

    #[must_use]
    pub fn normalize_morph_pointer(&self, pos: Vec2) -> (f32, f32) {
        let sx = ((pos.x - self.morph_plot_rect.origin.x) / self.morph_plot_rect.size.x.max(1.0))
            .clamp(0.0, 1.0);
        let dy = (1.0
            - (pos.y - self.morph_plot_rect.origin.y) / self.morph_plot_rect.size.y.max(1.0))
        .clamp(0.0, 1.0);
        (sx, dy)
    }

    #[must_use]
    pub fn normalize_handle_pointer(&self, pos: Vec2) -> f32 {
        ((pos.x - self.handle_rail_rect.origin.x) / self.handle_rail_rect.size.x.max(1.0))
            .clamp(MIN_HANDLE_POS, MAX_HANDLE_POS)
    }
}
