use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use unbound_ui::math::{Rect, Vec2};

use crate::views::guitar_fretboard_canvas_ui::copy::tuning_preset_label;
use crate::views::studio_theme::ssot::DawThemeId;

pub const MAX_GUITAR_FRETBOARD_PRIMITIVES: usize = 1300;
pub const MAX_GUITAR_STRINGS: usize = 8;
pub const MIN_GUITAR_STRINGS: usize = 4;
pub const MAX_GUITAR_FRETS: u8 = 24;
pub const MAX_CAPO_FRET: u8 = 12;

pub const CONTROL_TUNING_PRESETS: [GuitarTuningPreset; 7] = [
    GuitarTuningPreset::StandardSix,
    GuitarTuningPreset::DropD,
    GuitarTuningPreset::Dadgad,
    GuitarTuningPreset::OpenG,
    GuitarTuningPreset::SevenStringStandard,
    GuitarTuningPreset::EightStringStandard,
    GuitarTuningPreset::BassFourStandard,
];

pub const CONTROL_LABEL_MODES: [FretLabelMode; 4] = [
    FretLabelMode::NoteName,
    FretLabelMode::ScaleDegree,
    FretLabelMode::FingerNumber,
    FretLabelMode::FretNumber,
];

pub const FRET_RANGE_PRESETS: [(u8, u8); 4] = [(0, 24), (0, 12), (5, 17), (12, 24)];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum InstrumentStringKind {
    GuitarSix,
    GuitarSeven,
    GuitarEight,
    BassFour,
    BassFive,
    BassSix,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum GuitarTuningPreset {
    StandardSix,
    DropD,
    Dadgad,
    OpenG,
    OpenD,
    HalfStepDown,
    SevenStringStandard,
    SevenStringDropA,
    EightStringStandard,
    BassFourStandard,
    BassFiveStandard,
    BassSixStandard,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StringTuningProfile {
    pub kind: InstrumentStringKind,
    pub preset: Option<GuitarTuningPreset>,
    pub name_zh: String,
    pub open_midi_pitches: Vec<u8>,
    pub fret_count: u8,
    pub capo_fret: u8,
}

impl StringTuningProfile {
    #[must_use]
    pub fn from_preset(preset: GuitarTuningPreset) -> Self {
        let (kind, pitches): (InstrumentStringKind, &[u8]) = match preset {
            GuitarTuningPreset::StandardSix => {
                (InstrumentStringKind::GuitarSix, &[64, 59, 55, 50, 45, 40])
            }
            GuitarTuningPreset::DropD => {
                (InstrumentStringKind::GuitarSix, &[64, 59, 55, 50, 45, 38])
            }
            GuitarTuningPreset::Dadgad => {
                (InstrumentStringKind::GuitarSix, &[62, 57, 55, 50, 45, 38])
            }
            GuitarTuningPreset::OpenG => {
                (InstrumentStringKind::GuitarSix, &[62, 59, 55, 50, 43, 38])
            }
            GuitarTuningPreset::OpenD => {
                (InstrumentStringKind::GuitarSix, &[62, 57, 54, 50, 45, 38])
            }
            GuitarTuningPreset::HalfStepDown => {
                (InstrumentStringKind::GuitarSix, &[63, 58, 54, 49, 44, 39])
            }
            GuitarTuningPreset::SevenStringStandard => (
                InstrumentStringKind::GuitarSeven,
                &[64, 59, 55, 50, 45, 40, 35],
            ),
            GuitarTuningPreset::SevenStringDropA => (
                InstrumentStringKind::GuitarSeven,
                &[64, 59, 55, 50, 45, 40, 33],
            ),
            GuitarTuningPreset::EightStringStandard => (
                InstrumentStringKind::GuitarEight,
                &[64, 59, 55, 50, 45, 40, 35, 30],
            ),
            GuitarTuningPreset::BassFourStandard => {
                (InstrumentStringKind::BassFour, &[43, 38, 33, 28])
            }
            GuitarTuningPreset::BassFiveStandard => {
                (InstrumentStringKind::BassFive, &[43, 38, 33, 28, 23])
            }
            GuitarTuningPreset::BassSixStandard => {
                (InstrumentStringKind::BassSix, &[48, 43, 38, 33, 28, 23])
            }
        };
        Self {
            kind,
            preset: Some(preset),
            name_zh: tuning_preset_label(preset).to_string(),
            open_midi_pitches: pitches.to_vec(),
            fret_count: MAX_GUITAR_FRETS,
            capo_fret: 0,
        }
    }

    #[must_use]
    pub fn string_count(&self) -> usize {
        self.open_midi_pitches
            .len()
            .clamp(MIN_GUITAR_STRINGS, MAX_GUITAR_STRINGS)
    }

    #[must_use]
    pub fn clamped_fret_count(&self) -> u8 {
        self.fret_count.clamp(12, MAX_GUITAR_FRETS)
    }

    #[must_use]
    pub fn clamped_capo(&self) -> u8 {
        self.capo_fret
            .min(MAX_CAPO_FRET)
            .min(self.clamped_fret_count())
    }

    #[must_use]
    pub fn pitch_at(&self, pos: FretPosition) -> Option<u8> {
        let open = *self.open_midi_pitches.get(usize::from(pos.string_index))?;
        if pos.fret > self.clamped_fret_count() {
            return None;
        }
        let effective_fret = if pos.fret == 0 {
            self.clamped_capo()
        } else {
            pos.fret
        };
        let pitch = open.checked_add(effective_fret)?;
        if pitch <= 127 { Some(pitch) } else { None }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct FretPosition {
    pub string_index: u8,
    pub fret: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Handedness {
    RightHanded,
    LeftHanded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum FretLabelMode {
    NoteName,
    ScaleDegree,
    FingerNumber,
    FretNumber,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GuitarFretboardCanvasState {
    pub tuning: StringTuningProfile,
    pub handedness: Handedness,
    pub label_mode: FretLabelMode,
    pub visible_start_fret: u8,
    pub visible_end_fret: u8,
    pub root_pitch_class: u8,
    pub highlighted_scale_mask: u16,
    pub active_chord_positions: BTreeMap<u8, u8>,
    pub chord_finger_numbers: BTreeMap<u8, u8>,
    pub heatmap_weights: BTreeMap<(u8, u8), f32>,
    pub auditioning_position: Option<FretPosition>,
    pub hovered_position: Option<FretPosition>,
    pub theme: DawThemeId,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GuitarFretboardUiAction {
    AuditionFret {
        pos: FretPosition,
        midi_pitch: u8,
        velocity: f32,
    },
    ToggleHandedness(Handedness),
    SetLabelMode(FretLabelMode),
    SetVisibleFretRange {
        start: u8,
        end: u8,
    },
    SetCapoFret(u8),
    SelectTuningPreset(GuitarTuningPreset),
}

impl GuitarFretboardCanvasState {
    #[must_use]
    pub fn normalized_fret_range(&self) -> (u8, u8) {
        let max_fret = self.tuning.clamped_fret_count();
        let start = self.visible_start_fret.min(max_fret.saturating_sub(1));
        let end = self
            .visible_end_fret
            .max(start.saturating_add(1))
            .min(max_fret);
        (start, end)
    }

    #[must_use]
    pub fn is_pitch_class_in_scale(&self, pitch_class: u8) -> bool {
        let interval = (pitch_class + 12 - (self.root_pitch_class % 12)) % 12;
        (self.highlighted_scale_mask & (1u16 << interval)) != 0
    }

    #[must_use]
    pub fn demo_c_major_six_string(theme: DawThemeId) -> Self {
        let mut tuning = StringTuningProfile::from_preset(GuitarTuningPreset::StandardSix);
        tuning.capo_fret = 2;
        let mut active_chord_positions = BTreeMap::new();
        active_chord_positions.insert(0, 0);
        active_chord_positions.insert(1, 3);
        active_chord_positions.insert(2, 2);
        active_chord_positions.insert(3, 4);
        active_chord_positions.insert(4, 5);

        let mut chord_finger_numbers = BTreeMap::new();
        chord_finger_numbers.insert(1, 1);
        chord_finger_numbers.insert(2, 1);
        chord_finger_numbers.insert(3, 2);
        chord_finger_numbers.insert(4, 3);

        let major_scale_mask: u16 = 0b1010_1011_0101;
        let root_pc = 2u8;
        let mut heatmap_weights = BTreeMap::new();
        for s in 0..tuning.string_count() as u8 {
            for f in 0..=MAX_GUITAR_FRETS {
                if let Some(pitch) = tuning.pitch_at(FretPosition {
                    string_index: s,
                    fret: f,
                }) {
                    let interval = (pitch % 12 + 12 - root_pc) % 12;
                    if (major_scale_mask & (1u16 << interval)) != 0 {
                        let base = if interval == 0 {
                            0.95
                        } else if interval == 4 || interval == 7 {
                            0.72
                        } else {
                            0.38
                        };
                        let fret_decay = 1.0 - (f32::from(f) / 36.0);
                        heatmap_weights.insert((s, f), (base * fret_decay).clamp(0.15, 1.0));
                    }
                }
            }
        }

        Self {
            tuning,
            handedness: Handedness::RightHanded,
            label_mode: FretLabelMode::NoteName,
            visible_start_fret: 0,
            visible_end_fret: 24,
            root_pitch_class: root_pc,
            highlighted_scale_mask: major_scale_mask,
            active_chord_positions,
            chord_finger_numbers,
            heatmap_weights,
            auditioning_position: Some(FretPosition {
                string_index: 2,
                fret: 7,
            }),
            hovered_position: Some(FretPosition {
                string_index: 1,
                fret: 5,
            }),
            theme,
        }
    }

    #[must_use]
    pub fn demo_eight_string_full_load(theme: DawThemeId) -> Self {
        let mut tuning = StringTuningProfile::from_preset(GuitarTuningPreset::EightStringStandard);
        tuning.capo_fret = 3;
        let mut active_chord_positions = BTreeMap::new();
        let mut chord_finger_numbers = BTreeMap::new();
        for s in 0..8u8 {
            let fret = 3 + (s % 4);
            active_chord_positions.insert(s, fret);
            chord_finger_numbers.insert(s, (s % 4) + 1);
        }
        let mut heatmap_weights = BTreeMap::new();
        for s in 0..8u8 {
            for f in 0..=MAX_GUITAR_FRETS {
                let w = ((f32::from(s) * 0.11 + f32::from(f) * 0.035) % 0.85) + 0.15;
                heatmap_weights.insert((s, f), w.clamp(0.1, 1.0));
            }
        }
        Self {
            tuning,
            handedness: Handedness::RightHanded,
            label_mode: FretLabelMode::ScaleDegree,
            visible_start_fret: 0,
            visible_end_fret: 24,
            root_pitch_class: 4,
            highlighted_scale_mask: 0x0FFF,
            active_chord_positions,
            chord_finger_numbers,
            heatmap_weights,
            auditioning_position: Some(FretPosition {
                string_index: 3,
                fret: 12,
            }),
            hovered_position: Some(FretPosition {
                string_index: 0,
                fret: 15,
            }),
            theme,
        }
    }
}

pub fn apply_guitar_fretboard_action(
    state: &mut GuitarFretboardCanvasState,
    action: &GuitarFretboardUiAction,
) {
    match *action {
        GuitarFretboardUiAction::AuditionFret { pos, .. } => {
            state.auditioning_position = Some(pos);
        }
        GuitarFretboardUiAction::ToggleHandedness(handedness) => {
            state.handedness = handedness;
        }
        GuitarFretboardUiAction::SetLabelMode(mode) => {
            state.label_mode = mode;
        }
        GuitarFretboardUiAction::SetVisibleFretRange { start, end } => {
            let max_fret = state.tuning.clamped_fret_count();
            let safe_start = start.min(max_fret.saturating_sub(1));
            let safe_end = end.max(safe_start.saturating_add(1)).min(max_fret);
            state.visible_start_fret = safe_start;
            state.visible_end_fret = safe_end;
        }
        GuitarFretboardUiAction::SetCapoFret(capo) => {
            state.tuning.capo_fret = capo
                .min(MAX_CAPO_FRET)
                .min(state.tuning.clamped_fret_count());
        }
        GuitarFretboardUiAction::SelectTuningPreset(preset) => {
            let prev_capo = state.tuning.capo_fret;
            let mut next = StringTuningProfile::from_preset(preset);
            next.capo_fret = prev_capo.min(MAX_CAPO_FRET);
            state.tuning = next;
            let max_s = state.tuning.string_count() as u8;
            state.active_chord_positions.retain(|&s, _| s < max_s);
            state.chord_finger_numbers.retain(|&s, _| s < max_s);
            state.heatmap_weights.retain(|&(s, _), _| s < max_s);
            if let Some(pos) = state.auditioning_position
                && pos.string_index >= max_s
            {
                state.auditioning_position = None;
            }
            if let Some(pos) = state.hovered_position
                && pos.string_index >= max_s
            {
                state.hovered_position = None;
            }
        }
    }
}

#[must_use]
pub fn fret_scale_position(fret: u8) -> f32 {
    1.0 - 2.0_f32.powf(-(f32::from(fret) / 12.0))
}

#[derive(Debug, Clone, PartialEq)]
pub struct GuitarFretboardLayoutMetrics {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub board_container_rect: Rect,
    pub open_column_rect: Rect,
    pub fretboard_rect: Rect,
    pub footer_rect: Rect,
    pub tuning_btn_rects: [Rect; 7],
    pub label_btn_rects: [Rect; 4],
    pub handedness_btn_rect: Rect,
    pub capo_dec_rect: Rect,
    pub capo_badge_rect: Rect,
    pub capo_inc_rect: Rect,
    pub range_btn_rects: [Rect; 4],
    pub range_track_rect: Rect,
    pub visible_start_fret: u8,
    pub visible_end_fret: u8,
    pub handedness: Handedness,
    pub string_count: usize,
    pub fret_wire_xs: Vec<(u8, f32)>,
    pub string_ys: Vec<f32>,
}

impl GuitarFretboardLayoutMetrics {
    #[must_use]
    pub fn compute(canvas_size: Vec2, state: &GuitarFretboardCanvasState) -> Self {
        let width = canvas_size.x.max(640.0);
        let height = canvas_size.y.max(420.0);
        let pad = 14.0;
        let root_rect = Rect::new(0.0, 0.0, width, height);
        let header_h = 88.0;
        let footer_h = 54.0;
        let gap = 10.0;

        let header_rect = Rect::new(pad, pad, width - pad * 2.0, header_h);
        let footer_y = height - pad - footer_h;
        let footer_rect = Rect::new(pad, footer_y, width - pad * 2.0, footer_h);

        let board_y = header_rect.origin.y + header_rect.size.y + gap;
        let board_h = (footer_y - gap - board_y).max(180.0);
        let board_container_rect = Rect::new(pad, board_y, width - pad * 2.0, board_h);

        let row2_y = header_rect.origin.y + 46.0;
        let row2_h = 30.0;
        let mut cursor_x = header_rect.origin.x + 12.0;
        let compact = width < 1140.0;
        let tuning_w = if compact { 66.0 } else { 78.0 };
        let btn_gap = 6.0;

        let mut tuning_btn_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); 7];
        for slot in &mut tuning_btn_rects {
            *slot = Rect::new(cursor_x, row2_y, tuning_w, row2_h);
            cursor_x += tuning_w + btn_gap;
        }

        cursor_x += 8.0;
        let label_w = if compact { 44.0 } else { 52.0 };
        let mut label_btn_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); 4];
        for slot in &mut label_btn_rects {
            *slot = Rect::new(cursor_x, row2_y, label_w, row2_h);
            cursor_x += label_w + btn_gap;
        }

        let capo_inc_w = 42.0;
        let capo_badge_w = if compact { 88.0 } else { 102.0 };
        let capo_dec_w = 42.0;
        let hand_w = if compact { 72.0 } else { 82.0 };
        let right_edge = header_rect.origin.x + header_rect.size.x - 12.0;

        let capo_inc_rect = Rect::new(right_edge - capo_inc_w, row2_y, capo_inc_w, row2_h);
        let capo_badge_rect = Rect::new(
            capo_inc_rect.origin.x - btn_gap - capo_badge_w,
            row2_y,
            capo_badge_w,
            row2_h,
        );
        let capo_dec_rect = Rect::new(
            capo_badge_rect.origin.x - btn_gap - capo_dec_w,
            row2_y,
            capo_dec_w,
            row2_h,
        );
        let handedness_btn_rect = Rect::new(
            capo_dec_rect.origin.x - 10.0 - hand_w,
            row2_y,
            hand_w,
            row2_h,
        );

        let open_col_w = 56.0;
        let inner_pad_x = 18.0;
        let inner_top_pad = 36.0;
        let inner_bottom_pad = 34.0;
        let usable_w =
            (board_container_rect.size.x - inner_pad_x * 2.0 - open_col_w - 8.0).max(240.0);
        let usable_h = (board_container_rect.size.y - inner_top_pad - inner_bottom_pad).max(110.0);
        let fb_y = board_container_rect.origin.y + inner_top_pad;

        let (open_column_rect, fretboard_rect) = match state.handedness {
            Handedness::RightHanded => {
                let open_x = board_container_rect.origin.x + inner_pad_x;
                let fb_x = open_x + open_col_w + 8.0;
                (
                    Rect::new(open_x, fb_y, open_col_w, usable_h),
                    Rect::new(fb_x, fb_y, usable_w, usable_h),
                )
            }
            Handedness::LeftHanded => {
                let fb_x = board_container_rect.origin.x + inner_pad_x;
                let open_x = fb_x + usable_w + 8.0;
                (
                    Rect::new(open_x, fb_y, open_col_w, usable_h),
                    Rect::new(fb_x, fb_y, usable_w, usable_h),
                )
            }
        };

        let (visible_start_fret, visible_end_fret) = state.normalized_fret_range();
        let p_start = fret_scale_position(visible_start_fret);
        let p_end = fret_scale_position(visible_end_fret);
        let span = (p_end - p_start).max(1e-4);

        let mut fret_wire_xs =
            Vec::with_capacity(usize::from(visible_end_fret - visible_start_fret) + 1);
        for fret in visible_start_fret..=visible_end_fret {
            let norm = ((fret_scale_position(fret) - p_start) / span).clamp(0.0, 1.0);
            let mapped = match state.handedness {
                Handedness::RightHanded => norm,
                Handedness::LeftHanded => 1.0 - norm,
            };
            let x = fretboard_rect.origin.x + fretboard_rect.size.x * mapped;
            fret_wire_xs.push((fret, x));
        }

        let string_count = state.tuning.string_count();
        let mut string_ys = Vec::with_capacity(string_count);
        let v_margin = 20.0;
        let step_y = if string_count > 1 {
            (fretboard_rect.size.y - v_margin * 2.0).max(20.0) / (string_count - 1) as f32
        } else {
            0.0
        };
        for s in 0..string_count {
            string_ys.push(fretboard_rect.origin.y + v_margin + step_y * s as f32);
        }

        let f_btn_y = footer_rect.origin.y + 12.0;
        let f_btn_h = 30.0;
        let mut f_cursor = footer_rect.origin.x + 12.0;
        let mut range_btn_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); 4];
        for (idx, slot) in range_btn_rects.iter_mut().enumerate() {
            let w = if idx == 0 {
                if compact { 108.0 } else { 126.0 }
            } else if compact {
                58.0
            } else {
                68.0
            };
            *slot = Rect::new(f_cursor, f_btn_y, w, f_btn_h);
            f_cursor += w + 6.0;
        }
        let range_track_w = if compact { 120.0 } else { 170.0 };
        let range_track_rect = Rect::new(
            f_cursor + 8.0,
            footer_rect.origin.y + 21.0,
            range_track_w,
            12.0,
        );

        Self {
            root_rect,
            header_rect,
            board_container_rect,
            open_column_rect,
            fretboard_rect,
            footer_rect,
            tuning_btn_rects,
            label_btn_rects,
            handedness_btn_rect,
            capo_dec_rect,
            capo_badge_rect,
            capo_inc_rect,
            range_btn_rects,
            range_track_rect,
            visible_start_fret,
            visible_end_fret,
            handedness: state.handedness,
            string_count,
            fret_wire_xs,
            string_ys,
        }
    }

    #[must_use]
    pub fn wire_x(&self, fret: u8) -> Option<f32> {
        self.fret_wire_xs
            .iter()
            .find_map(|&(f, x)| if f == fret { Some(x) } else { None })
    }

    #[must_use]
    pub fn fret_center_x(&self, fret: u8) -> Option<f32> {
        if fret == 0 {
            return Some(self.open_column_rect.origin.x + self.open_column_rect.size.x * 0.5);
        }
        let x_hi = self.wire_x(fret)?;
        let x_lo = self.wire_x(fret.saturating_sub(1))?;
        Some((x_lo + x_hi) * 0.5)
    }

    #[must_use]
    pub fn fret_slot_width(&self, fret: u8) -> f32 {
        if fret == 0 {
            return self.open_column_rect.size.x;
        }
        if let (Some(x_hi), Some(x_lo)) = (self.wire_x(fret), self.wire_x(fret.saturating_sub(1))) {
            (x_hi - x_lo).abs()
        } else {
            16.0
        }
    }

    #[must_use]
    pub fn hit_test_fret(&self, pointer: Vec2) -> Option<FretPosition> {
        if !pointer.x.is_finite() || !pointer.y.is_finite() {
            return None;
        }
        if self.string_ys.is_empty() {
            return None;
        }
        let mut best_string = 0usize;
        let mut best_dy = f32::INFINITY;
        for (idx, &sy) in self.string_ys.iter().enumerate() {
            let dy = (pointer.y - sy).abs();
            if dy < best_dy {
                best_dy = dy;
                best_string = idx;
            }
        }
        let max_dy = if self.string_ys.len() > 1 {
            ((self.string_ys[1] - self.string_ys[0]).abs() * 0.52).max(12.0)
        } else {
            24.0
        };
        if best_dy > max_dy {
            return None;
        }

        if rect_contains(self.open_column_rect, pointer) {
            return Some(FretPosition {
                string_index: best_string as u8,
                fret: 0,
            });
        }

        if !rect_contains(self.fretboard_rect, pointer) {
            return None;
        }

        for fret in self.visible_start_fret.saturating_add(1)..=self.visible_end_fret {
            if let (Some(a), Some(b)) = (self.wire_x(fret.saturating_sub(1)), self.wire_x(fret)) {
                let lo = a.min(b);
                let hi = a.max(b);
                if pointer.x >= lo && pointer.x <= hi {
                    return Some(FretPosition {
                        string_index: best_string as u8,
                        fret,
                    });
                }
            }
        }
        None
    }
}

#[must_use]
pub fn rect_contains(rect: Rect, p: Vec2) -> bool {
    p.x >= rect.origin.x
        && p.x <= rect.origin.x + rect.size.x
        && p.y >= rect.origin.y
        && p.y <= rect.origin.y + rect.size.y
}
