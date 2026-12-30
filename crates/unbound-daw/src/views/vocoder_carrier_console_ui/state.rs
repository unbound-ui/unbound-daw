use unbound_ui::math::Rect;

use crate::views::vocoder_carrier_console_ui::copy::preset_name_zh;

pub const W5_MAX_PRIMITIVES: usize = 1050;
pub const W4_W5_COMBINED_BUDGET: usize = 2350;

pub const CONSOLE_PRESET_COUNT: usize = 24;
pub const CONSOLE_CATEGORY_COUNT: usize = 6;
pub const CONSOLE_MODE_COUNT: usize = 4;
pub const CONSOLE_BAND_PRESET_COUNT: usize = 4;
pub const CONSOLE_CARRIER_COUNT: usize = 5;
pub const CONSOLE_SIBILANCE_COUNT: usize = 3;
pub const CONSOLE_OCTAVE_COUNT: usize = 5;
pub const CONSOLE_KNOB_COUNT: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VocoderKnobKind {
    EnvAttackMs,
    EnvReleaseMs,
    FormantShiftSemitones,
    BandwidthScale,
    SibilanceSensitivity,
    DryWetMix,
}

impl VocoderKnobKind {
    pub const ALL: [Self; CONSOLE_KNOB_COUNT] = [
        Self::EnvAttackMs,
        Self::EnvReleaseMs,
        Self::FormantShiftSemitones,
        Self::BandwidthScale,
        Self::SibilanceSensitivity,
        Self::DryWetMix,
    ];

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::EnvAttackMs => 0,
            Self::EnvReleaseMs => 1,
            Self::FormantShiftSemitones => 2,
            Self::BandwidthScale => 3,
            Self::SibilanceSensitivity => 4,
            Self::DryWetMix => 5,
        }
    }

    #[must_use]
    pub const fn bounds(self) -> (f32, f32) {
        match self {
            Self::EnvAttackMs => (0.5, 80.0),
            Self::EnvReleaseMs => (5.0, 400.0),
            Self::FormantShiftSemitones => (-12.0, 12.0),
            Self::BandwidthScale => (0.25, 2.0),
            Self::SibilanceSensitivity => (0.0, 1.0),
            Self::DryWetMix => (0.0, 1.0),
        }
    }

    #[must_use]
    pub const fn default_value(self) -> f32 {
        match self {
            Self::EnvAttackMs => 12.0,
            Self::EnvReleaseMs => 85.0,
            Self::FormantShiftSemitones => 0.0,
            Self::BandwidthScale => 1.0,
            Self::SibilanceSensitivity => 0.48,
            Self::DryWetMix => 0.65,
        }
    }

    #[must_use]
    pub const fn is_bipolar(self) -> bool {
        matches!(self, Self::FormantShiftSemitones)
    }

    #[must_use]
    pub fn normalize(self, value: f32) -> f32 {
        let (min_v, max_v) = self.bounds();
        let span = (max_v - min_v).max(1e-6);
        let safe = if value.is_finite() {
            value
        } else {
            self.default_value()
        };
        ((safe - min_v) / span).clamp(0.0, 1.0)
    }

    #[must_use]
    pub fn from_normalized(self, norm: f32) -> f32 {
        let (min_v, max_v) = self.bounds();
        let n = if norm.is_finite() {
            norm.clamp(0.0, 1.0)
        } else {
            0.5
        };
        min_v + (max_v - min_v) * n
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VocoderConsoleViewState {
    pub active_mode_index: u8,
    pub active_band_preset_index: u8,
    pub active_carrier_index: u8,
    pub active_sibilance_index: u8,
    pub active_ab_slot: u8,
    pub active_category_index: u8,
    pub active_preset_id: u16,
    pub active_preset_name_zh: String,
    pub carrier_octave_shift: i8,
    pub chord_hold_enabled: bool,
    pub freeze_enabled: bool,
    pub env_attack_ms: f32,
    pub env_release_ms: f32,
    pub formant_shift_semitones: f32,
    pub bandwidth_scale: f32,
    pub sibilance_sensitivity: f32,
    pub dry_wet_mix: f32,
}

impl Default for VocoderConsoleViewState {
    fn default() -> Self {
        Self::full_load_showcase()
    }
}

impl VocoderConsoleViewState {
    #[must_use]
    pub fn full_load_showcase() -> Self {
        Self {
            active_mode_index: 0,
            active_band_preset_index: 2,
            active_carrier_index: 2,
            active_sibilance_index: 1,
            active_ab_slot: 0,
            active_category_index: 0,
            active_preset_id: 0,
            active_preset_name_zh: preset_name_zh(0).to_string(),
            carrier_octave_shift: 0,
            chord_hold_enabled: true,
            freeze_enabled: false,
            env_attack_ms: 12.0,
            env_release_ms: 85.0,
            formant_shift_semitones: 3.5,
            bandwidth_scale: 1.15,
            sibilance_sensitivity: 0.56,
            dry_wet_mix: 0.72,
        }
    }

    #[must_use]
    pub fn knob_value(&self, kind: VocoderKnobKind) -> f32 {
        match kind {
            VocoderKnobKind::EnvAttackMs => self.env_attack_ms,
            VocoderKnobKind::EnvReleaseMs => self.env_release_ms,
            VocoderKnobKind::FormantShiftSemitones => self.formant_shift_semitones,
            VocoderKnobKind::BandwidthScale => self.bandwidth_scale,
            VocoderKnobKind::SibilanceSensitivity => self.sibilance_sensitivity,
            VocoderKnobKind::DryWetMix => self.dry_wet_mix,
        }
    }

    pub fn set_knob_value(&mut self, kind: VocoderKnobKind, value: f32) {
        let (min_v, max_v) = kind.bounds();
        let clamped = if value.is_finite() {
            value.clamp(min_v, max_v)
        } else {
            kind.default_value()
        };
        match kind {
            VocoderKnobKind::EnvAttackMs => self.env_attack_ms = clamped,
            VocoderKnobKind::EnvReleaseMs => self.env_release_ms = clamped,
            VocoderKnobKind::FormantShiftSemitones => self.formant_shift_semitones = clamped,
            VocoderKnobKind::BandwidthScale => self.bandwidth_scale = clamped,
            VocoderKnobKind::SibilanceSensitivity => self.sibilance_sensitivity = clamped,
            VocoderKnobKind::DryWetMix => self.dry_wet_mix = clamped,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum VocoderConsoleAction {
    SetEngineMode(u8),
    SetBandCountPreset(u8),
    SetCarrierSource(u8),
    SetSibilanceMode(u8),
    SetCarrierOctave(i8),
    ToggleChordHold,
    ToggleFreeze,
    ResetBandMatrix,
    SetEnvAttackMs(f32),
    SetEnvReleaseMs(f32),
    SetFormantShiftSemitones(f32),
    SetBandwidthScale(f32),
    SetSibilanceSensitivity(f32),
    SetDryWetMix(f32),
    SwitchAbSlot(u8),
    CopyActiveSlotToOther,
    SelectCategory(u8),
    SelectPreset(u16),
    StepPreset(i8),
}

#[must_use]
pub fn knob_action_for(kind: VocoderKnobKind, value: f32) -> VocoderConsoleAction {
    let (min_v, max_v) = kind.bounds();
    let clamped = if value.is_finite() {
        value.clamp(min_v, max_v)
    } else {
        kind.default_value()
    };
    match kind {
        VocoderKnobKind::EnvAttackMs => VocoderConsoleAction::SetEnvAttackMs(clamped),
        VocoderKnobKind::EnvReleaseMs => VocoderConsoleAction::SetEnvReleaseMs(clamped),
        VocoderKnobKind::FormantShiftSemitones => {
            VocoderConsoleAction::SetFormantShiftSemitones(clamped)
        }
        VocoderKnobKind::BandwidthScale => VocoderConsoleAction::SetBandwidthScale(clamped),
        VocoderKnobKind::SibilanceSensitivity => {
            VocoderConsoleAction::SetSibilanceSensitivity(clamped)
        }
        VocoderKnobKind::DryWetMix => VocoderConsoleAction::SetDryWetMix(clamped),
    }
}

#[must_use]
pub fn knob_drag_action(
    state: &VocoderConsoleViewState,
    kind: VocoderKnobKind,
    delta_y_px: f32,
) -> VocoderConsoleAction {
    let cur_norm = kind.normalize(state.knob_value(kind));
    let next_norm = (cur_norm - delta_y_px / 180.0).clamp(0.0, 1.0);
    knob_action_for(kind, kind.from_normalized(next_norm))
}

#[must_use]
pub fn knob_double_click_reset_action(kind: VocoderKnobKind) -> VocoderConsoleAction {
    knob_action_for(kind, kind.default_value())
}

pub fn apply_vocoder_console_action(
    state: &mut VocoderConsoleViewState,
    action: VocoderConsoleAction,
) {
    match action {
        VocoderConsoleAction::SetEngineMode(mode) => {
            state.active_mode_index = mode % (CONSOLE_MODE_COUNT as u8);
        }
        VocoderConsoleAction::SetBandCountPreset(band) => {
            state.active_band_preset_index = band % (CONSOLE_BAND_PRESET_COUNT as u8);
        }
        VocoderConsoleAction::SetCarrierSource(carrier) => {
            state.active_carrier_index = carrier % (CONSOLE_CARRIER_COUNT as u8);
        }
        VocoderConsoleAction::SetSibilanceMode(sib) => {
            state.active_sibilance_index = sib % (CONSOLE_SIBILANCE_COUNT as u8);
        }
        VocoderConsoleAction::SetCarrierOctave(oct) => {
            state.carrier_octave_shift = oct.clamp(-2, 2);
        }
        VocoderConsoleAction::ToggleChordHold => {
            state.chord_hold_enabled = !state.chord_hold_enabled;
        }
        VocoderConsoleAction::ToggleFreeze => {
            state.freeze_enabled = !state.freeze_enabled;
        }
        VocoderConsoleAction::ResetBandMatrix => {
            state.freeze_enabled = false;
            state.formant_shift_semitones = VocoderKnobKind::FormantShiftSemitones.default_value();
            state.bandwidth_scale = VocoderKnobKind::BandwidthScale.default_value();
        }
        VocoderConsoleAction::SetEnvAttackMs(v) => {
            state.set_knob_value(VocoderKnobKind::EnvAttackMs, v);
        }
        VocoderConsoleAction::SetEnvReleaseMs(v) => {
            state.set_knob_value(VocoderKnobKind::EnvReleaseMs, v);
        }
        VocoderConsoleAction::SetFormantShiftSemitones(v) => {
            state.set_knob_value(VocoderKnobKind::FormantShiftSemitones, v);
        }
        VocoderConsoleAction::SetBandwidthScale(v) => {
            state.set_knob_value(VocoderKnobKind::BandwidthScale, v);
        }
        VocoderConsoleAction::SetSibilanceSensitivity(v) => {
            state.set_knob_value(VocoderKnobKind::SibilanceSensitivity, v);
        }
        VocoderConsoleAction::SetDryWetMix(v) => {
            state.set_knob_value(VocoderKnobKind::DryWetMix, v);
        }
        VocoderConsoleAction::SwitchAbSlot(slot) => {
            state.active_ab_slot = slot % 2;
        }
        VocoderConsoleAction::CopyActiveSlotToOther => {
            state.active_ab_slot = (state.active_ab_slot + 1) % 2;
        }
        VocoderConsoleAction::SelectCategory(cat) => {
            let clamped = cat % (CONSOLE_CATEGORY_COUNT as u8);
            state.active_category_index = clamped;
            let preset_id = u16::from(clamped) * 4;
            apply_preset_profile(state, preset_id);
        }
        VocoderConsoleAction::SelectPreset(preset_id) => {
            apply_preset_profile(state, preset_id);
        }
        VocoderConsoleAction::StepPreset(delta) => {
            let count = CONSOLE_PRESET_COUNT as i32;
            let cur = (state.active_preset_id as i32).rem_euclid(count);
            let next = (cur + i32::from(delta)).rem_euclid(count) as u16;
            apply_preset_profile(state, next);
        }
    }
}

fn apply_preset_profile(state: &mut VocoderConsoleViewState, preset_id: u16) {
    let idx = (preset_id as usize) % CONSOLE_PRESET_COUNT;
    let cat = (idx / 4) as u8;
    let sub = (idx % 4) as u8;
    state.active_preset_id = idx as u16;
    state.active_category_index = cat;
    state.active_preset_name_zh = preset_name_zh(idx as u16).to_string();
    state.active_mode_index = match cat {
        0 => 0,
        1 => 2,
        2 => 1,
        3 => 0,
        4 => 1,
        _ => 3,
    };
    state.active_band_preset_index = match sub {
        0 => 1,
        1 => 2,
        2 => 3,
        _ => 0,
    };
    state.active_carrier_index = (cat as usize % CONSOLE_CARRIER_COUNT) as u8;
    state.active_sibilance_index = if cat == 1 || cat == 2 { 2 } else { 1 };
    state.carrier_octave_shift = match cat {
        1 => -1,
        3 => -2,
        4 => 1,
        _ => 0,
    };
    state.env_attack_ms = 6.0 + f32::from(sub) * 6.5;
    state.env_release_ms = 55.0 + f32::from(cat) * 18.0 + f32::from(sub) * 12.0;
    state.formant_shift_semitones = match cat {
        0 => 0.0,
        1 => -1.5,
        2 => 2.5,
        3 => -4.0,
        4 => 3.5,
        _ => 1.0,
    };
    state.bandwidth_scale = (0.85 + f32::from(sub) * 0.15).clamp(0.25, 2.0);
    state.sibilance_sensitivity = (0.35 + f32::from(sub) * 0.12).clamp(0.0, 1.0);
    state.dry_wet_mix = (0.62 + f32::from(sub) * 0.08).clamp(0.0, 1.0);
}

#[derive(Debug, Clone)]
pub struct VocoderConsoleLayout {
    pub root_rect: Rect,
    pub preset_bar_rect: Rect,
    pub title_rect: Rect,
    pub category_pills: [Rect; CONSOLE_CATEGORY_COUNT],
    pub prev_preset_btn: Rect,
    pub preset_lcd_rect: Rect,
    pub next_preset_btn: Rect,
    pub slot_a_btn: Rect,
    pub slot_b_btn: Rect,
    pub copy_slot_btn: Rect,
    pub theme_badge_rect: Rect,
    pub mode_label_rect: Rect,
    pub mode_btns: [Rect; CONSOLE_MODE_COUNT],
    pub band_label_rect: Rect,
    pub band_btns: [Rect; CONSOLE_BAND_PRESET_COUNT],
    pub mid_panel_rect: Rect,
    pub carrier_cards: [Rect; CONSOLE_CARRIER_COUNT],
    pub octave_label_rect: Rect,
    pub octave_btns: [Rect; CONSOLE_OCTAVE_COUNT],
    pub chord_hold_btn: Rect,
    pub sibilance_label_rect: Rect,
    pub sibilance_btns: [Rect; CONSOLE_SIBILANCE_COUNT],
    pub freeze_btn: Rect,
    pub reset_matrix_btn: Rect,
    pub knob_panel_rect: Rect,
    pub knob_cards: [Rect; CONSOLE_KNOB_COUNT],
    pub knob_dial_rects: [Rect; CONSOLE_KNOB_COUNT],
}

impl VocoderConsoleLayout {
    #[must_use]
    pub fn compute(viewport: (f32, f32)) -> Self {
        let width = viewport.0.max(640.0);
        let height = viewport.1.max(300.0);
        let root_rect = Rect::new(0.0, 0.0, width, height);

        let pad = 8.0_f32;
        let gap = 6.0_f32;
        let inner_w = (width - pad * 2.0).max(320.0);
        let inner_h = (height - pad * 2.0).max(260.0);

        let top_h = (inner_h * 0.235).clamp(78.0, 94.0);
        let mid_h = (inner_h * 0.285).clamp(92.0, 114.0);
        let knob_h = (inner_h - top_h - mid_h - gap * 2.0).max(110.0);

        let preset_bar_rect = Rect::new(pad, pad, inner_w, top_h);
        let mid_panel_rect = Rect::new(pad, preset_bar_rect.origin.y + top_h + gap, inner_w, mid_h);
        let knob_panel_rect =
            Rect::new(pad, mid_panel_rect.origin.y + mid_h + gap, inner_w, knob_h);

        let bar_pad = 6.0_f32;
        let row_gap = 5.0_f32;
        let top_row_h = ((top_h - bar_pad * 2.0 - row_gap) * 0.52).max(28.0);
        let bot_row_h = (top_h - bar_pad * 2.0 - row_gap - top_row_h).max(24.0);
        let r1_y = preset_bar_rect.origin.y + bar_pad;
        let r2_y = r1_y + top_row_h + row_gap;
        let row_w = inner_w - bar_pad * 2.0;

        let compact = width < 1120.0;
        let title_w = if compact { 148.0 } else { 184.0 };
        let theme_w = if compact { 76.0 } else { 88.0 };
        let slot_w = if compact { 38.0 } else { 44.0 };
        let copy_w = if compact { 58.0 } else { 66.0 };
        let step_w = if compact { 44.0 } else { 52.0 };
        let lcd_w = if compact { 138.0 } else { 176.0 };
        let h_gap = 4.0_f32;

        let fixed_r1 = title_w
            + theme_w
            + slot_w * 2.0
            + copy_w
            + step_w * 2.0
            + lcd_w
            + h_gap * (CONSOLE_CATEGORY_COUNT as f32 + 7.0);
        let cat_total = (row_w - fixed_r1).max(210.0);
        let cat_w = cat_total / (CONSOLE_CATEGORY_COUNT as f32);

        let mut x = preset_bar_rect.origin.x + bar_pad;
        let title_rect = Rect::new(x, r1_y, title_w, top_row_h);
        x += title_w + h_gap;

        let mut category_pills = [Rect::ZERO; CONSOLE_CATEGORY_COUNT];
        for pill in &mut category_pills {
            *pill = Rect::new(x, r1_y, cat_w, top_row_h);
            x += cat_w + h_gap;
        }

        let prev_preset_btn = Rect::new(x, r1_y, step_w, top_row_h);
        x += step_w + h_gap;
        let preset_lcd_rect = Rect::new(x, r1_y, lcd_w, top_row_h);
        x += lcd_w + h_gap;
        let next_preset_btn = Rect::new(x, r1_y, step_w, top_row_h);
        x += step_w + h_gap;
        let slot_a_btn = Rect::new(x, r1_y, slot_w, top_row_h);
        x += slot_w + h_gap;
        let slot_b_btn = Rect::new(x, r1_y, slot_w, top_row_h);
        x += slot_w + h_gap;
        let copy_slot_btn = Rect::new(x, r1_y, copy_w, top_row_h);
        x += copy_w + h_gap;
        let theme_badge_rect = Rect::new(
            x,
            r1_y,
            (preset_bar_rect.origin.x + inner_w - bar_pad - x).max(48.0),
            top_row_h,
        );

        let mut rx = preset_bar_rect.origin.x + bar_pad;
        let mode_label_w = 60.0_f32;
        let band_label_w = 50.0_f32;
        let section_gap = 12.0_f32;
        let mode_label_rect = Rect::new(rx, r2_y, mode_label_w, bot_row_h);
        rx += mode_label_w + h_gap;

        let mode_area_w = (row_w * 0.52 - mode_label_w - h_gap).max(260.0);
        let mode_btn_w =
            (mode_area_w - h_gap * ((CONSOLE_MODE_COUNT - 1) as f32)) / (CONSOLE_MODE_COUNT as f32);
        let mut mode_btns = [Rect::ZERO; CONSOLE_MODE_COUNT];
        for btn in &mut mode_btns {
            *btn = Rect::new(rx, r2_y, mode_btn_w, bot_row_h);
            rx += mode_btn_w + h_gap;
        }

        rx += section_gap - h_gap;
        let band_label_rect = Rect::new(rx, r2_y, band_label_w, bot_row_h);
        rx += band_label_w + h_gap;

        let band_rem_w = (preset_bar_rect.origin.x + inner_w - bar_pad - rx).max(160.0);
        let band_btn_w = (band_rem_w - h_gap * ((CONSOLE_BAND_PRESET_COUNT - 1) as f32))
            / (CONSOLE_BAND_PRESET_COUNT as f32);
        let mut band_btns = [Rect::ZERO; CONSOLE_BAND_PRESET_COUNT];
        for btn in &mut band_btns {
            *btn = Rect::new(rx, r2_y, band_btn_w, bot_row_h);
            rx += band_btn_w + h_gap;
        }

        let mid_pad = 6.0_f32;
        let mid_gap = 5.0_f32;
        let mid_inner_w = inner_w - mid_pad * 2.0;
        let carrier_h = ((mid_h - mid_pad * 2.0 - mid_gap) * 0.58).max(44.0);
        let ctrl_h = (mid_h - mid_pad * 2.0 - mid_gap - carrier_h).max(26.0);
        let cy1 = mid_panel_rect.origin.y + mid_pad;
        let cy2 = cy1 + carrier_h + mid_gap;

        let carrier_gap = 6.0_f32;
        let carrier_w = (mid_inner_w - carrier_gap * ((CONSOLE_CARRIER_COUNT - 1) as f32))
            / (CONSOLE_CARRIER_COUNT as f32);
        let mut carrier_cards = [Rect::ZERO; CONSOLE_CARRIER_COUNT];
        for (i, card) in carrier_cards.iter_mut().enumerate() {
            *card = Rect::new(
                mid_panel_rect.origin.x + mid_pad + (i as f32) * (carrier_w + carrier_gap),
                cy1,
                carrier_w,
                carrier_h,
            );
        }

        let mut cx = mid_panel_rect.origin.x + mid_pad;
        let oct_lbl_w = 58.0_f32;
        let oct_btn_w = if compact { 38.0 } else { 44.0 };
        let chord_w = if compact { 76.0 } else { 88.0 };
        let sib_lbl_w = 58.0_f32;
        let action_btn_w = if compact { 78.0 } else { 90.0 };

        let octave_label_rect = Rect::new(cx, cy2, oct_lbl_w, ctrl_h);
        cx += oct_lbl_w + h_gap;

        let mut octave_btns = [Rect::ZERO; CONSOLE_OCTAVE_COUNT];
        for btn in &mut octave_btns {
            *btn = Rect::new(cx, cy2, oct_btn_w, ctrl_h);
            cx += oct_btn_w + h_gap;
        }

        let chord_hold_btn = Rect::new(cx + 4.0, cy2, chord_w, ctrl_h);
        cx += 4.0 + chord_w + 12.0;

        let sibilance_label_rect = Rect::new(cx, cy2, sib_lbl_w, ctrl_h);
        cx += sib_lbl_w + h_gap;

        let right_edge = mid_panel_rect.origin.x + inner_w - mid_pad;
        let reserved_actions = action_btn_w * 2.0 + h_gap * 2.0 + 8.0;
        let sib_area_w = (right_edge - reserved_actions - cx).max(168.0);
        let sib_btn_w = (sib_area_w - h_gap * ((CONSOLE_SIBILANCE_COUNT - 1) as f32))
            / (CONSOLE_SIBILANCE_COUNT as f32);
        let mut sibilance_btns = [Rect::ZERO; CONSOLE_SIBILANCE_COUNT];
        for btn in &mut sibilance_btns {
            *btn = Rect::new(cx, cy2, sib_btn_w, ctrl_h);
            cx += sib_btn_w + h_gap;
        }

        cx += 8.0 - h_gap;
        let freeze_btn = Rect::new(cx, cy2, action_btn_w, ctrl_h);
        cx += action_btn_w + h_gap;
        let reset_matrix_btn = Rect::new(cx, cy2, (right_edge - cx).max(64.0), ctrl_h);

        let k_pad = 6.0_f32;
        let k_gap = 6.0_f32;
        let k_inner_w = inner_w - k_pad * 2.0;
        let k_inner_h = knob_h - k_pad * 2.0;
        let card_w =
            (k_inner_w - k_gap * ((CONSOLE_KNOB_COUNT - 1) as f32)) / (CONSOLE_KNOB_COUNT as f32);

        let mut knob_cards = [Rect::ZERO; CONSOLE_KNOB_COUNT];
        let mut knob_dial_rects = [Rect::ZERO; CONSOLE_KNOB_COUNT];
        for i in 0..CONSOLE_KNOB_COUNT {
            let card = Rect::new(
                knob_panel_rect.origin.x + k_pad + (i as f32) * (card_w + k_gap),
                knob_panel_rect.origin.y + k_pad,
                card_w,
                k_inner_h,
            );
            let dial_top = card.origin.y + 24.0;
            let dial_h = (card.size.y - 56.0).max(36.0);
            let dial_rect = Rect::new(card.origin.x + 8.0, dial_top, card.size.x - 16.0, dial_h);
            knob_cards[i] = card;
            knob_dial_rects[i] = dial_rect;
        }

        Self {
            root_rect,
            preset_bar_rect,
            title_rect,
            category_pills,
            prev_preset_btn,
            preset_lcd_rect,
            next_preset_btn,
            slot_a_btn,
            slot_b_btn,
            copy_slot_btn,
            theme_badge_rect,
            mode_label_rect,
            mode_btns,
            band_label_rect,
            band_btns,
            mid_panel_rect,
            carrier_cards,
            octave_label_rect,
            octave_btns,
            chord_hold_btn,
            sibilance_label_rect,
            sibilance_btns,
            freeze_btn,
            reset_matrix_btn,
            knob_panel_rect,
            knob_cards,
            knob_dial_rects,
        }
    }
}

#[must_use]
pub fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}
