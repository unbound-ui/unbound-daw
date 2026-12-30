use unbound_ui::math::Rect;

pub const W5_MAX_PRIMITIVES: usize = 1050;
pub const W4_W5_COMBINED_BUDGET: usize = 2350;
pub const CONSOLE_BAND_COUNT: usize = 4;
pub const CONSOLE_TOPOLOGY_COUNT: usize = 6;
pub const CONSOLE_PRESET_COUNT: usize = 24;
pub const CONSOLE_CATEGORY_COUNT: usize = 6;
pub const CONSOLE_KNOB_COUNT: usize = 6;

pub const DRIVE_DB_MIN: f32 = 0.0;
pub const DRIVE_DB_MAX: f32 = 36.0;
pub const DRIVE_DB_DEFAULT: f32 = 6.0;
pub const BIAS_DC_MIN: f32 = -1.0;
pub const BIAS_DC_MAX: f32 = 1.0;
pub const BIAS_DC_DEFAULT: f32 = 0.0;
pub const DYNAMICS_DEPTH_MIN: f32 = -1.0;
pub const DYNAMICS_DEPTH_MAX: f32 = 1.0;
pub const DYNAMICS_DEPTH_DEFAULT: f32 = 0.0;
pub const MS_RATIO_MIN: f32 = -1.0;
pub const MS_RATIO_MAX: f32 = 1.0;
pub const MS_RATIO_DEFAULT: f32 = 0.0;
pub const BAND_MIX_MIN: f32 = 0.0;
pub const BAND_MIX_MAX: f32 = 1.0;
pub const BAND_MIX_DEFAULT: f32 = 1.0;
pub const OUTPUT_TRIM_MIN: f32 = -18.0;
pub const OUTPUT_TRIM_MAX: f32 = 18.0;
pub const OUTPUT_TRIM_DEFAULT: f32 = 0.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsoleKnobKind {
    DriveDb,
    BiasDc,
    DynamicsDepth,
    MsRatio,
    BandMix,
    OutputTrimDb,
}

impl ConsoleKnobKind {
    pub const ALL: [Self; CONSOLE_KNOB_COUNT] = [
        Self::DriveDb,
        Self::BiasDc,
        Self::DynamicsDepth,
        Self::MsRatio,
        Self::BandMix,
        Self::OutputTrimDb,
    ];

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::DriveDb => 0,
            Self::BiasDc => 1,
            Self::DynamicsDepth => 2,
            Self::MsRatio => 3,
            Self::BandMix => 4,
            Self::OutputTrimDb => 5,
        }
    }

    #[must_use]
    pub const fn bounds(self) -> (f32, f32) {
        match self {
            Self::DriveDb => (DRIVE_DB_MIN, DRIVE_DB_MAX),
            Self::BiasDc => (BIAS_DC_MIN, BIAS_DC_MAX),
            Self::DynamicsDepth => (DYNAMICS_DEPTH_MIN, DYNAMICS_DEPTH_MAX),
            Self::MsRatio => (MS_RATIO_MIN, MS_RATIO_MAX),
            Self::BandMix => (BAND_MIX_MIN, BAND_MIX_MAX),
            Self::OutputTrimDb => (OUTPUT_TRIM_MIN, OUTPUT_TRIM_MAX),
        }
    }

    #[must_use]
    pub const fn default_value(self) -> f32 {
        match self {
            Self::DriveDb => DRIVE_DB_DEFAULT,
            Self::BiasDc => BIAS_DC_DEFAULT,
            Self::DynamicsDepth => DYNAMICS_DEPTH_DEFAULT,
            Self::MsRatio => MS_RATIO_DEFAULT,
            Self::BandMix => BAND_MIX_DEFAULT,
            Self::OutputTrimDb => OUTPUT_TRIM_DEFAULT,
        }
    }

    #[must_use]
    pub const fn is_bipolar(self) -> bool {
        matches!(
            self,
            Self::BiasDc | Self::DynamicsDepth | Self::MsRatio | Self::OutputTrimDb
        )
    }

    #[must_use]
    pub fn clamp(self, value: f32) -> f32 {
        let (min_v, max_v) = self.bounds();
        if value.is_finite() {
            value.clamp(min_v, max_v)
        } else {
            self.default_value()
        }
    }

    #[must_use]
    pub fn normalize(self, value: f32) -> f32 {
        let (min_v, max_v) = self.bounds();
        let clamped = self.clamp(value);
        ((clamped - min_v) / (max_v - min_v)).clamp(0.0, 1.0)
    }

    #[must_use]
    pub fn from_normalized(self, norm: f32) -> f32 {
        let (min_v, max_v) = self.bounds();
        let t = if norm.is_finite() {
            norm.clamp(0.0, 1.0)
        } else {
            0.5
        };
        min_v + (max_v - min_v) * t
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConsoleBandControlState {
    pub topology_index: u8,
    pub adaa_order_index: u8,
    pub drive_db: f32,
    pub bias_dc: f32,
    pub dynamics_depth: f32,
    pub ms_ratio: f32,
    pub band_mix: f32,
    pub output_trim_db: f32,
    pub solo: bool,
    pub mute: bool,
    pub bypass: bool,
}

impl Default for ConsoleBandControlState {
    fn default() -> Self {
        Self {
            topology_index: 0,
            adaa_order_index: 2,
            drive_db: DRIVE_DB_DEFAULT,
            bias_dc: BIAS_DC_DEFAULT,
            dynamics_depth: DYNAMICS_DEPTH_DEFAULT,
            ms_ratio: MS_RATIO_DEFAULT,
            band_mix: BAND_MIX_DEFAULT,
            output_trim_db: OUTPUT_TRIM_DEFAULT,
            solo: false,
            mute: false,
            bypass: false,
        }
    }
}

impl ConsoleBandControlState {
    #[must_use]
    pub fn knob_value(&self, kind: ConsoleKnobKind) -> f32 {
        match kind {
            ConsoleKnobKind::DriveDb => self.drive_db,
            ConsoleKnobKind::BiasDc => self.bias_dc,
            ConsoleKnobKind::DynamicsDepth => self.dynamics_depth,
            ConsoleKnobKind::MsRatio => self.ms_ratio,
            ConsoleKnobKind::BandMix => self.band_mix,
            ConsoleKnobKind::OutputTrimDb => self.output_trim_db,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SaturatorConsoleViewState {
    pub selected_band: u8,
    pub active_slot: u8,
    pub linear_phase: bool,
    pub auto_level_comp: bool,
    pub active_category_index: u8,
    pub active_preset_id: u16,
    pub bands: [ConsoleBandControlState; CONSOLE_BAND_COUNT],
}

impl Default for SaturatorConsoleViewState {
    fn default() -> Self {
        Self::full_load_showcase()
    }
}

impl SaturatorConsoleViewState {
    #[must_use]
    pub fn full_load_showcase() -> Self {
        Self {
            selected_band: 1,
            active_slot: 0,
            linear_phase: true,
            auto_level_comp: true,
            active_category_index: 0,
            active_preset_id: 0,
            bands: [
                ConsoleBandControlState {
                    topology_index: 3,
                    adaa_order_index: 2,
                    drive_db: 8.5,
                    bias_dc: 0.15,
                    dynamics_depth: -0.25,
                    ms_ratio: -0.45,
                    band_mix: 0.85,
                    output_trim_db: 0.5,
                    solo: false,
                    mute: false,
                    bypass: false,
                },
                ConsoleBandControlState {
                    topology_index: 0,
                    adaa_order_index: 2,
                    drive_db: 12.5,
                    bias_dc: 0.35,
                    dynamics_depth: 0.35,
                    ms_ratio: 0.40,
                    band_mix: 0.78,
                    output_trim_db: -1.2,
                    solo: true,
                    mute: false,
                    bypass: false,
                },
                ConsoleBandControlState {
                    topology_index: 1,
                    adaa_order_index: 1,
                    drive_db: 15.0,
                    bias_dc: -0.20,
                    dynamics_depth: 0.50,
                    ms_ratio: 0.25,
                    band_mix: 0.65,
                    output_trim_db: 1.0,
                    solo: false,
                    mute: true,
                    bypass: false,
                },
                ConsoleBandControlState {
                    topology_index: 4,
                    adaa_order_index: 2,
                    drive_db: 10.0,
                    bias_dc: 0.10,
                    dynamics_depth: 0.20,
                    ms_ratio: 0.65,
                    band_mix: 0.55,
                    output_trim_db: 1.5,
                    solo: false,
                    mute: false,
                    bypass: true,
                },
            ],
        }
    }

    #[must_use]
    pub fn active_band_index(&self) -> usize {
        (self.selected_band as usize).min(CONSOLE_BAND_COUNT - 1)
    }

    #[must_use]
    pub fn active_band(&self) -> &ConsoleBandControlState {
        &self.bands[self.active_band_index()]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SaturatorConsoleAction {
    SelectBand(u8),
    SetTopology(u8, u8),
    SetAdaaOrder(u8, u8),
    SetDriveDb(u8, f32),
    SetBiasDc(u8, f32),
    SetDynamicsDepth(u8, f32),
    SetMsRatio(u8, f32),
    SetBandMix(u8, f32),
    SetOutputTrimDb(u8, f32),
    ToggleAutoLevelComp,
    ToggleLinearPhase,
    SwitchAbSlot(u8),
    CopyActiveSlotToOther,
    SelectPreset(u16),
    StepPreset(i8),
}

#[must_use]
pub fn knob_action_for(band: u8, kind: ConsoleKnobKind, value: f32) -> SaturatorConsoleAction {
    let clamped = kind.clamp(value);
    let safe_band = band.min((CONSOLE_BAND_COUNT - 1) as u8);
    match kind {
        ConsoleKnobKind::DriveDb => SaturatorConsoleAction::SetDriveDb(safe_band, clamped),
        ConsoleKnobKind::BiasDc => SaturatorConsoleAction::SetBiasDc(safe_band, clamped),
        ConsoleKnobKind::DynamicsDepth => {
            SaturatorConsoleAction::SetDynamicsDepth(safe_band, clamped)
        }
        ConsoleKnobKind::MsRatio => SaturatorConsoleAction::SetMsRatio(safe_band, clamped),
        ConsoleKnobKind::BandMix => SaturatorConsoleAction::SetBandMix(safe_band, clamped),
        ConsoleKnobKind::OutputTrimDb => {
            SaturatorConsoleAction::SetOutputTrimDb(safe_band, clamped)
        }
    }
}

#[must_use]
pub fn knob_drag_action(
    state: &SaturatorConsoleViewState,
    band: u8,
    kind: ConsoleKnobKind,
    delta_y: f32,
) -> SaturatorConsoleAction {
    let safe_band = band.min((CONSOLE_BAND_COUNT - 1) as u8);
    let current = state.bands[safe_band as usize].knob_value(kind);
    let current_norm = kind.normalize(current);
    let drag_span_px = 140.0_f32;
    let delta_norm = if delta_y.is_finite() {
        -delta_y / drag_span_px
    } else {
        0.0
    };
    let next_val = kind.from_normalized(current_norm + delta_norm);
    knob_action_for(safe_band, kind, next_val)
}

#[must_use]
pub fn knob_double_click_reset_action(band: u8, kind: ConsoleKnobKind) -> SaturatorConsoleAction {
    knob_action_for(band, kind, kind.default_value())
}

pub fn apply_saturator_console_action(
    state: &mut SaturatorConsoleViewState,
    action: SaturatorConsoleAction,
) {
    match action {
        SaturatorConsoleAction::SelectBand(band) => {
            state.selected_band = band.min((CONSOLE_BAND_COUNT - 1) as u8);
        }
        SaturatorConsoleAction::SetTopology(band, topo) => {
            let b = (band as usize).min(CONSOLE_BAND_COUNT - 1);
            state.bands[b].topology_index = topo % (CONSOLE_TOPOLOGY_COUNT as u8);
        }
        SaturatorConsoleAction::SetAdaaOrder(band, order) => {
            let b = (band as usize).min(CONSOLE_BAND_COUNT - 1);
            state.bands[b].adaa_order_index = order % 3;
        }
        SaturatorConsoleAction::SetDriveDb(band, value) => {
            let b = (band as usize).min(CONSOLE_BAND_COUNT - 1);
            state.bands[b].drive_db = ConsoleKnobKind::DriveDb.clamp(value);
        }
        SaturatorConsoleAction::SetBiasDc(band, value) => {
            let b = (band as usize).min(CONSOLE_BAND_COUNT - 1);
            state.bands[b].bias_dc = ConsoleKnobKind::BiasDc.clamp(value);
        }
        SaturatorConsoleAction::SetDynamicsDepth(band, value) => {
            let b = (band as usize).min(CONSOLE_BAND_COUNT - 1);
            state.bands[b].dynamics_depth = ConsoleKnobKind::DynamicsDepth.clamp(value);
        }
        SaturatorConsoleAction::SetMsRatio(band, value) => {
            let b = (band as usize).min(CONSOLE_BAND_COUNT - 1);
            state.bands[b].ms_ratio = ConsoleKnobKind::MsRatio.clamp(value);
        }
        SaturatorConsoleAction::SetBandMix(band, value) => {
            let b = (band as usize).min(CONSOLE_BAND_COUNT - 1);
            state.bands[b].band_mix = ConsoleKnobKind::BandMix.clamp(value);
        }
        SaturatorConsoleAction::SetOutputTrimDb(band, value) => {
            let b = (band as usize).min(CONSOLE_BAND_COUNT - 1);
            state.bands[b].output_trim_db = ConsoleKnobKind::OutputTrimDb.clamp(value);
        }
        SaturatorConsoleAction::ToggleAutoLevelComp => {
            state.auto_level_comp = !state.auto_level_comp;
        }
        SaturatorConsoleAction::ToggleLinearPhase => {
            state.linear_phase = !state.linear_phase;
        }
        SaturatorConsoleAction::SwitchAbSlot(slot) => {
            state.active_slot = slot % 2;
        }
        SaturatorConsoleAction::CopyActiveSlotToOther => {
            state.active_slot = (state.active_slot + 1) % 2;
        }
        SaturatorConsoleAction::SelectPreset(preset_id) => {
            let pid = preset_id % (CONSOLE_PRESET_COUNT as u16);
            state.active_preset_id = pid;
            state.active_category_index = (pid / 4) as u8;
        }
        SaturatorConsoleAction::StepPreset(delta) => {
            let total = CONSOLE_PRESET_COUNT as i32;
            let next = (i32::from(state.active_preset_id) + i32::from(delta)).rem_euclid(total);
            state.active_preset_id = next as u16;
            state.active_category_index = (next / 4) as u8;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SaturatorConsoleLayout {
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
    pub phase_toggle_btn: Rect,
    pub adaa_label_rect: Rect,
    pub adaa_btns: [Rect; 3],
    pub auto_comp_btn: Rect,
    pub theme_badge_rect: Rect,
    pub mid_panel_rect: Rect,
    pub band_tabs: [Rect; CONSOLE_BAND_COUNT],
    pub topology_btns: [Rect; CONSOLE_TOPOLOGY_COUNT],
    pub knob_panel_rect: Rect,
    pub knob_cards: [Rect; CONSOLE_KNOB_COUNT],
    pub knob_dial_rects: [Rect; CONSOLE_KNOB_COUNT],
}

impl SaturatorConsoleLayout {
    #[must_use]
    pub fn compute(viewport: (f32, f32)) -> Self {
        let w = if viewport.0.is_finite() {
            viewport.0.max(640.0)
        } else {
            1280.0
        };
        let h = if viewport.1.is_finite() {
            viewport.1.max(320.0)
        } else {
            420.0
        };

        let root_rect = Rect::new(0.0, 0.0, w, h);
        let pad = 8.0_f32;
        let gap = 7.0_f32;
        let inner_w = w - pad * 2.0;

        let preset_h = (h * 0.20).clamp(72.0, 82.0);
        let mid_h = (h * 0.29).clamp(104.0, 122.0);
        let knob_h = (h - pad * 2.0 - gap * 2.0 - preset_h - mid_h).max(120.0);

        let preset_bar_rect = Rect::new(pad, pad, inner_w, preset_h);
        let mid_panel_rect = Rect::new(
            pad,
            preset_bar_rect.origin.y + preset_h + gap,
            inner_w,
            mid_h,
        );
        let knob_panel_rect =
            Rect::new(pad, mid_panel_rect.origin.y + mid_h + gap, inner_w, knob_h);

        let p_in_x = preset_bar_rect.origin.x + 8.0;
        let p_in_w = preset_bar_rect.size.x - 16.0;
        let row_gap = 6.0_f32;
        let row_h = ((preset_h - 14.0 - row_gap) * 0.5).max(24.0);
        let row1_y = preset_bar_rect.origin.y + 7.0;
        let row2_y = row1_y + row_h + row_gap;

        let title_w = (p_in_w * 0.13).clamp(112.0, 150.0);
        let title_rect = Rect::new(p_in_x, row1_y, title_w, row_h);

        let step_w = 54.0_f32;
        let lcd_w = (p_in_w * 0.27).clamp(220.0, 320.0);
        let next_preset_btn = Rect::new(p_in_x + p_in_w - step_w, row1_y, step_w, row_h);
        let preset_lcd_rect =
            Rect::new(next_preset_btn.origin.x - 6.0 - lcd_w, row1_y, lcd_w, row_h);
        let prev_preset_btn = Rect::new(
            preset_lcd_rect.origin.x - 6.0 - step_w,
            row1_y,
            step_w,
            row_h,
        );

        let cat_start_x = title_rect.origin.x + title_w + 8.0;
        let cat_avail_w = (prev_preset_btn.origin.x - 10.0 - cat_start_x).max(240.0);
        let cat_gap = 5.0_f32;
        let cat_w = (cat_avail_w - cat_gap * (CONSOLE_CATEGORY_COUNT - 1) as f32)
            / CONSOLE_CATEGORY_COUNT as f32;
        let mut category_pills = [Rect::new(0.0, 0.0, 0.0, 0.0); CONSOLE_CATEGORY_COUNT];
        for (i, pill) in category_pills.iter_mut().enumerate() {
            *pill = Rect::new(
                cat_start_x + (i as f32) * (cat_w + cat_gap),
                row1_y,
                cat_w,
                row_h,
            );
        }

        let slot_w = 64.0_f32;
        let copy_w = 88.0_f32;
        let slot_a_btn = Rect::new(p_in_x, row2_y, slot_w, row_h);
        let slot_b_btn = Rect::new(slot_a_btn.origin.x + slot_w + 5.0, row2_y, slot_w, row_h);
        let copy_slot_btn = Rect::new(slot_b_btn.origin.x + slot_w + 5.0, row2_y, copy_w, row_h);

        let phase_w = (p_in_w * 0.14).clamp(124.0, 160.0);
        let phase_toggle_btn = Rect::new(
            copy_slot_btn.origin.x + copy_w + 10.0,
            row2_y,
            phase_w,
            row_h,
        );

        let theme_w = 88.0_f32;
        let theme_badge_rect = Rect::new(p_in_x + p_in_w - theme_w, row2_y, theme_w, row_h);

        let auto_w = (p_in_w * 0.14).clamp(126.0, 164.0);
        let auto_comp_btn = Rect::new(
            theme_badge_rect.origin.x - 8.0 - auto_w,
            row2_y,
            auto_w,
            row_h,
        );

        let adaa_btn_w = 48.0_f32;
        let adaa_gap = 4.0_f32;
        let adaa_total_btns_w = adaa_btn_w * 3.0 + adaa_gap * 2.0;
        let adaa_start_x = auto_comp_btn.origin.x - 10.0 - adaa_total_btns_w;
        let adaa_label_w = 50.0_f32;
        let adaa_label_rect = Rect::new(
            adaa_start_x - 4.0 - adaa_label_w,
            row2_y,
            adaa_label_w,
            row_h,
        );
        let mut adaa_btns = [Rect::new(0.0, 0.0, 0.0, 0.0); 3];
        for (i, btn) in adaa_btns.iter_mut().enumerate() {
            *btn = Rect::new(
                adaa_start_x + (i as f32) * (adaa_btn_w + adaa_gap),
                row2_y,
                adaa_btn_w,
                row_h,
            );
        }

        let m_in_x = mid_panel_rect.origin.x + 8.0;
        let m_in_w = mid_panel_rect.size.x - 16.0;
        let band_row_y = mid_panel_rect.origin.y + 7.0;
        let band_row_h = (mid_h * 0.28).clamp(26.0, 32.0);
        let band_gap = 8.0_f32;
        let band_w =
            (m_in_w - band_gap * (CONSOLE_BAND_COUNT - 1) as f32) / CONSOLE_BAND_COUNT as f32;
        let mut band_tabs = [Rect::new(0.0, 0.0, 0.0, 0.0); CONSOLE_BAND_COUNT];
        for (i, tab) in band_tabs.iter_mut().enumerate() {
            *tab = Rect::new(
                m_in_x + (i as f32) * (band_w + band_gap),
                band_row_y,
                band_w,
                band_row_h,
            );
        }

        let topo_y = band_row_y + band_row_h + 7.0;
        let topo_h = (mid_panel_rect.origin.y + mid_h - 7.0 - topo_y).max(52.0);
        let topo_gap = 8.0_f32;
        let topo_w = (m_in_w - topo_gap * (CONSOLE_TOPOLOGY_COUNT - 1) as f32)
            / CONSOLE_TOPOLOGY_COUNT as f32;
        let mut topology_btns = [Rect::new(0.0, 0.0, 0.0, 0.0); CONSOLE_TOPOLOGY_COUNT];
        for (i, btn) in topology_btns.iter_mut().enumerate() {
            *btn = Rect::new(
                m_in_x + (i as f32) * (topo_w + topo_gap),
                topo_y,
                topo_w,
                topo_h,
            );
        }

        let k_in_x = knob_panel_rect.origin.x + 8.0;
        let k_in_w = knob_panel_rect.size.x - 16.0;
        let k_in_y = knob_panel_rect.origin.y + 8.0;
        let k_in_h = (knob_panel_rect.size.y - 16.0).max(96.0);
        let k_gap = 8.0_f32;
        let k_w = (k_in_w - k_gap * (CONSOLE_KNOB_COUNT - 1) as f32) / CONSOLE_KNOB_COUNT as f32;
        let mut knob_cards = [Rect::new(0.0, 0.0, 0.0, 0.0); CONSOLE_KNOB_COUNT];
        let mut knob_dial_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); CONSOLE_KNOB_COUNT];
        for i in 0..CONSOLE_KNOB_COUNT {
            let card = Rect::new(k_in_x + (i as f32) * (k_w + k_gap), k_in_y, k_w, k_in_h);
            let dial_top = card.origin.y + 24.0;
            let dial_bottom = card.origin.y + card.size.y - 30.0;
            let dial_h = (dial_bottom - dial_top).max(40.0);
            let dial_d = dial_h.min(card.size.x - 18.0);
            let dial_x = card.origin.x + (card.size.x - dial_d) * 0.5;
            let dial_y = dial_top + (dial_h - dial_d) * 0.5;
            knob_cards[i] = card;
            knob_dial_rects[i] = Rect::new(dial_x, dial_y, dial_d, dial_d);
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
            phase_toggle_btn,
            adaa_label_rect,
            adaa_btns,
            auto_comp_btn,
            theme_badge_rect,
            mid_panel_rect,
            band_tabs,
            topology_btns,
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
