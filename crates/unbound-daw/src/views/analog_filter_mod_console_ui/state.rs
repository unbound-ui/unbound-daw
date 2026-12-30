use unbound_ui::math::Rect;

pub const ANAFILT_W5_MAX_PRIMITIVES: usize = 1050;
pub const ANAFILT_W4_W5_COMBINED_BUDGET: usize = 2350;
pub const ANAFILT_CONSOLE_PRESET_COUNT: usize = 24;
pub const ANAFILT_CONSOLE_CATEGORY_COUNT: usize = 6;
pub const ANAFILT_CONSOLE_ROUTING_COUNT: usize = 4;
pub const ANAFILT_CONSOLE_NODE_COUNT: usize = 4;
pub const ANAFILT_CONSOLE_CIRCUIT_COUNT: usize = 5;
pub const ANAFILT_CONSOLE_RESPONSE_COUNT: usize = 4;
pub const ANAFILT_CONSOLE_MOD_TOGGLE_COUNT: usize = 3;
pub const ANAFILT_CONSOLE_KNOB_COUNT: usize = 6;

pub const CUTOFF_HZ_MIN: f32 = 20.0;
pub const CUTOFF_HZ_MAX: f32 = 20000.0;
pub const CUTOFF_HZ_DEFAULT: f32 = 1250.0;
pub const RESONANCE_MIN: f32 = 0.0;
pub const RESONANCE_MAX: f32 = 0.99;
pub const RESONANCE_DEFAULT: f32 = 0.42;
pub const DRIVE_DB_MIN: f32 = 0.0;
pub const DRIVE_DB_MAX: f32 = 24.0;
pub const DRIVE_DB_DEFAULT: f32 = 6.0;
pub const FEEDBACK_MIN: f32 = -0.85;
pub const FEEDBACK_MAX: f32 = 0.85;
pub const FEEDBACK_DEFAULT: f32 = 0.0;
pub const ENV_DEPTH_MIN: f32 = -1.0;
pub const ENV_DEPTH_MAX: f32 = 1.0;
pub const ENV_DEPTH_DEFAULT: f32 = 0.35;
pub const DRY_WET_MIN: f32 = 0.0;
pub const DRY_WET_MAX: f32 = 1.0;
pub const DRY_WET_DEFAULT: f32 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsoleCircuitKind {
    MoogLadder24,
    Ms20SallenKey,
    SemStateVariable,
    DiodeLadder303,
    TripleFormantVowel,
}

impl ConsoleCircuitKind {
    pub const ALL: [Self; ANAFILT_CONSOLE_CIRCUIT_COUNT] = [
        Self::MoogLadder24,
        Self::Ms20SallenKey,
        Self::SemStateVariable,
        Self::DiodeLadder303,
        Self::TripleFormantVowel,
    ];

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::MoogLadder24 => 0,
            Self::Ms20SallenKey => 1,
            Self::SemStateVariable => 2,
            Self::DiodeLadder303 => 3,
            Self::TripleFormantVowel => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsoleResponseKind {
    LowPass,
    HighPass,
    BandPass,
    Notch,
}

impl ConsoleResponseKind {
    pub const ALL: [Self; ANAFILT_CONSOLE_RESPONSE_COUNT] =
        [Self::LowPass, Self::HighPass, Self::BandPass, Self::Notch];

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::LowPass => 0,
            Self::HighPass => 1,
            Self::BandPass => 2,
            Self::Notch => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsoleRoutingKind {
    Serial,
    Parallel,
    DualStereoSplit,
    MidSideMatrix,
}

impl ConsoleRoutingKind {
    pub const ALL: [Self; ANAFILT_CONSOLE_ROUTING_COUNT] = [
        Self::Serial,
        Self::Parallel,
        Self::DualStereoSplit,
        Self::MidSideMatrix,
    ];

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Serial => 0,
            Self::Parallel => 1,
            Self::DualStereoSplit => 2,
            Self::MidSideMatrix => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsoleAbSlot {
    SlotA,
    SlotB,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsoleKnobId {
    CutoffHz,
    Resonance,
    AnalogDriveDb,
    FeedbackAmount,
    EnvelopeDepth,
    DryWetMix,
}

impl ConsoleKnobId {
    pub const ALL: [Self; ANAFILT_CONSOLE_KNOB_COUNT] = [
        Self::CutoffHz,
        Self::Resonance,
        Self::AnalogDriveDb,
        Self::FeedbackAmount,
        Self::EnvelopeDepth,
        Self::DryWetMix,
    ];

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::CutoffHz => 0,
            Self::Resonance => 1,
            Self::AnalogDriveDb => 2,
            Self::FeedbackAmount => 3,
            Self::EnvelopeDepth => 4,
            Self::DryWetMix => 5,
        }
    }

    #[must_use]
    pub const fn bounds(self) -> (f32, f32) {
        match self {
            Self::CutoffHz => (CUTOFF_HZ_MIN, CUTOFF_HZ_MAX),
            Self::Resonance => (RESONANCE_MIN, RESONANCE_MAX),
            Self::AnalogDriveDb => (DRIVE_DB_MIN, DRIVE_DB_MAX),
            Self::FeedbackAmount => (FEEDBACK_MIN, FEEDBACK_MAX),
            Self::EnvelopeDepth => (ENV_DEPTH_MIN, ENV_DEPTH_MAX),
            Self::DryWetMix => (DRY_WET_MIN, DRY_WET_MAX),
        }
    }

    #[must_use]
    pub const fn default_value(self) -> f32 {
        match self {
            Self::CutoffHz => CUTOFF_HZ_DEFAULT,
            Self::Resonance => RESONANCE_DEFAULT,
            Self::AnalogDriveDb => DRIVE_DB_DEFAULT,
            Self::FeedbackAmount => FEEDBACK_DEFAULT,
            Self::EnvelopeDepth => ENV_DEPTH_DEFAULT,
            Self::DryWetMix => DRY_WET_DEFAULT,
        }
    }

    #[must_use]
    pub const fn is_bipolar(self) -> bool {
        matches!(self, Self::FeedbackAmount | Self::EnvelopeDepth)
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
        let clamped = self.clamp(value);
        match self {
            Self::CutoffHz => {
                let ratio = (clamped / CUTOFF_HZ_MIN).max(1.0);
                let span = (CUTOFF_HZ_MAX / CUTOFF_HZ_MIN).ln();
                (ratio.ln() / span).clamp(0.0, 1.0)
            }
            _ => {
                let (min_v, max_v) = self.bounds();
                ((clamped - min_v) / (max_v - min_v)).clamp(0.0, 1.0)
            }
        }
    }

    #[must_use]
    pub fn from_normalized(self, normalized: f32) -> f32 {
        let t = if normalized.is_finite() {
            normalized.clamp(0.0, 1.0)
        } else {
            0.5
        };
        match self {
            Self::CutoffHz => {
                let span = (CUTOFF_HZ_MAX / CUTOFF_HZ_MIN).ln();
                (CUTOFF_HZ_MIN * (span * t).exp()).clamp(CUTOFF_HZ_MIN, CUTOFF_HZ_MAX)
            }
            _ => {
                let (min_v, max_v) = self.bounds();
                (min_v + (max_v - min_v) * t).clamp(min_v, max_v)
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AnalogFilterConsoleViewState {
    pub active_preset_id: u16,
    pub active_category_index: u8,
    pub active_slot: ConsoleAbSlot,
    pub routing: ConsoleRoutingKind,
    pub selected_node: u8,
    pub node_enabled: [bool; 4],
    pub circuit: ConsoleCircuitKind,
    pub response: ConsoleResponseKind,
    pub env_enabled: bool,
    pub lfo_enabled: bool,
    pub step_enabled: bool,
    pub cutoff_hz: f32,
    pub resonance: f32,
    pub drive_db: f32,
    pub feedback_amount: f32,
    pub envelope_depth: f32,
    pub dry_wet_mix: f32,
}

impl Default for AnalogFilterConsoleViewState {
    fn default() -> Self {
        Self {
            active_preset_id: 0,
            active_category_index: 0,
            active_slot: ConsoleAbSlot::SlotA,
            routing: ConsoleRoutingKind::Serial,
            selected_node: 0,
            node_enabled: [true, true, true, false],
            circuit: ConsoleCircuitKind::MoogLadder24,
            response: ConsoleResponseKind::LowPass,
            env_enabled: true,
            lfo_enabled: true,
            step_enabled: false,
            cutoff_hz: CUTOFF_HZ_DEFAULT,
            resonance: RESONANCE_DEFAULT,
            drive_db: DRIVE_DB_DEFAULT,
            feedback_amount: FEEDBACK_DEFAULT,
            envelope_depth: ENV_DEPTH_DEFAULT,
            dry_wet_mix: DRY_WET_DEFAULT,
        }
    }
}

impl AnalogFilterConsoleViewState {
    #[must_use]
    pub fn full_load_showcase() -> Self {
        Self {
            active_preset_id: 5,
            active_category_index: 1,
            active_slot: ConsoleAbSlot::SlotA,
            routing: ConsoleRoutingKind::Parallel,
            selected_node: 1,
            node_enabled: [true, true, true, true],
            circuit: ConsoleCircuitKind::Ms20SallenKey,
            response: ConsoleResponseKind::BandPass,
            env_enabled: true,
            lfo_enabled: true,
            step_enabled: true,
            cutoff_hz: 1250.0,
            resonance: 0.68,
            drive_db: 8.5,
            feedback_amount: 0.34,
            envelope_depth: 0.56,
            dry_wet_mix: 0.85,
        }
    }

    #[must_use]
    pub fn selected_node_index(&self) -> usize {
        (self.selected_node as usize) % ANAFILT_CONSOLE_NODE_COUNT
    }

    #[must_use]
    pub fn knob_value(&self, knob: ConsoleKnobId) -> f32 {
        match knob {
            ConsoleKnobId::CutoffHz => self.cutoff_hz,
            ConsoleKnobId::Resonance => self.resonance,
            ConsoleKnobId::AnalogDriveDb => self.drive_db,
            ConsoleKnobId::FeedbackAmount => self.feedback_amount,
            ConsoleKnobId::EnvelopeDepth => self.envelope_depth,
            ConsoleKnobId::DryWetMix => self.dry_wet_mix,
        }
    }

    pub fn set_knob_value(&mut self, knob: ConsoleKnobId, value: f32) {
        let clamped = knob.clamp(value);
        match knob {
            ConsoleKnobId::CutoffHz => self.cutoff_hz = clamped,
            ConsoleKnobId::Resonance => self.resonance = clamped,
            ConsoleKnobId::AnalogDriveDb => self.drive_db = clamped,
            ConsoleKnobId::FeedbackAmount => self.feedback_amount = clamped,
            ConsoleKnobId::EnvelopeDepth => self.envelope_depth = clamped,
            ConsoleKnobId::DryWetMix => self.dry_wet_mix = clamped,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AnalogFilterConsoleAction {
    SelectCategory(u8),
    PrevPreset,
    NextPreset,
    SwitchAbSlot(ConsoleAbSlot),
    CopyActiveSlotToOther,
    SelectRouting(ConsoleRoutingKind),
    SelectNode(u8),
    ToggleNodeEnabled(u8),
    SelectCircuit(ConsoleCircuitKind),
    SelectResponse(ConsoleResponseKind),
    ToggleEnvelopeMod,
    ToggleLfoMod,
    ToggleStepSeqMod,
    AdjustKnob {
        knob: ConsoleKnobId,
        normalized: f32,
    },
    ResetKnob(ConsoleKnobId),
}

pub fn apply_analog_filter_console_action(
    state: &mut AnalogFilterConsoleViewState,
    action: AnalogFilterConsoleAction,
) {
    match action {
        AnalogFilterConsoleAction::SelectCategory(cat) => {
            let cat_idx = cat % (ANAFILT_CONSOLE_CATEGORY_COUNT as u8);
            state.active_category_index = cat_idx;
            state.active_preset_id = u16::from(cat_idx) * 4;
        }
        AnalogFilterConsoleAction::PrevPreset => {
            let total = ANAFILT_CONSOLE_PRESET_COUNT as u16;
            let cur = state.active_preset_id % total;
            let next = (cur + total - 1) % total;
            state.active_preset_id = next;
            state.active_category_index = (next / 4) as u8;
        }
        AnalogFilterConsoleAction::NextPreset => {
            let total = ANAFILT_CONSOLE_PRESET_COUNT as u16;
            let next = (state.active_preset_id + 1) % total;
            state.active_preset_id = next;
            state.active_category_index = (next / 4) as u8;
        }
        AnalogFilterConsoleAction::SwitchAbSlot(slot) => {
            state.active_slot = slot;
        }
        AnalogFilterConsoleAction::CopyActiveSlotToOther => {
            state.active_slot = match state.active_slot {
                ConsoleAbSlot::SlotA => ConsoleAbSlot::SlotB,
                ConsoleAbSlot::SlotB => ConsoleAbSlot::SlotA,
            };
        }
        AnalogFilterConsoleAction::SelectRouting(routing) => {
            state.routing = routing;
        }
        AnalogFilterConsoleAction::SelectNode(idx) => {
            state.selected_node = idx % (ANAFILT_CONSOLE_NODE_COUNT as u8);
        }
        AnalogFilterConsoleAction::ToggleNodeEnabled(idx) => {
            let slot = (idx as usize) % ANAFILT_CONSOLE_NODE_COUNT;
            state.node_enabled[slot] = !state.node_enabled[slot];
        }
        AnalogFilterConsoleAction::SelectCircuit(circuit) => {
            state.circuit = circuit;
        }
        AnalogFilterConsoleAction::SelectResponse(response) => {
            state.response = response;
        }
        AnalogFilterConsoleAction::ToggleEnvelopeMod => {
            state.env_enabled = !state.env_enabled;
        }
        AnalogFilterConsoleAction::ToggleLfoMod => {
            state.lfo_enabled = !state.lfo_enabled;
        }
        AnalogFilterConsoleAction::ToggleStepSeqMod => {
            state.step_enabled = !state.step_enabled;
        }
        AnalogFilterConsoleAction::AdjustKnob { knob, normalized } => {
            let value = knob.from_normalized(normalized);
            state.set_knob_value(knob, value);
        }
        AnalogFilterConsoleAction::ResetKnob(knob) => {
            state.set_knob_value(knob, knob.default_value());
        }
    }
}

#[must_use]
pub fn knob_drag_action(
    state: &AnalogFilterConsoleViewState,
    knob: ConsoleKnobId,
    delta_y_px: f32,
) -> AnalogFilterConsoleAction {
    let cur_norm = knob.normalize(state.knob_value(knob));
    let delta = if delta_y_px.is_finite() {
        -delta_y_px / 180.0
    } else {
        0.0
    };
    AnalogFilterConsoleAction::AdjustKnob {
        knob,
        normalized: (cur_norm + delta).clamp(0.0, 1.0),
    }
}

#[must_use]
pub const fn knob_double_click_reset_action(knob: ConsoleKnobId) -> AnalogFilterConsoleAction {
    AnalogFilterConsoleAction::ResetKnob(knob)
}

#[derive(Debug, Clone)]
pub struct AnalogFilterConsoleLayout {
    pub root_rect: Rect,
    pub preset_bar_rect: Rect,
    pub title_rect: Rect,
    pub category_pills: [Rect; ANAFILT_CONSOLE_CATEGORY_COUNT],
    pub theme_badge_rect: Rect,
    pub prev_preset_btn: Rect,
    pub preset_lcd_rect: Rect,
    pub next_preset_btn: Rect,
    pub slot_a_btn: Rect,
    pub slot_b_btn: Rect,
    pub copy_slot_btn: Rect,
    pub routing_label_rect: Rect,
    pub routing_btns: [Rect; ANAFILT_CONSOLE_ROUTING_COUNT],
    pub mid_panel_rect: Rect,
    pub node_tabs: [Rect; ANAFILT_CONSOLE_NODE_COUNT],
    pub node_enable_pills: [Rect; ANAFILT_CONSOLE_NODE_COUNT],
    pub circuit_btns: [Rect; ANAFILT_CONSOLE_CIRCUIT_COUNT],
    pub response_label_rect: Rect,
    pub response_btns: [Rect; ANAFILT_CONSOLE_RESPONSE_COUNT],
    pub mod_label_rect: Rect,
    pub mod_toggle_btns: [Rect; ANAFILT_CONSOLE_MOD_TOGGLE_COUNT],
    pub knob_panel_rect: Rect,
    pub knob_cards: [Rect; ANAFILT_CONSOLE_KNOB_COUNT],
    pub knob_dial_rects: [Rect; ANAFILT_CONSOLE_KNOB_COUNT],
}

impl AnalogFilterConsoleLayout {
    #[must_use]
    pub fn compute(viewport: (f32, f32)) -> Self {
        let width = if viewport.0.is_finite() {
            viewport.0.max(960.0)
        } else {
            1280.0
        };
        let height = if viewport.1.is_finite() {
            viewport.1.max(380.0)
        } else {
            720.0
        };
        let pad = 12.0_f32;
        let gap = 8.0_f32;
        let inner_w = width - pad * 2.0;
        let usable_h = height - pad * 2.0 - gap * 2.0;

        let preset_h = (usable_h * 0.21).clamp(76.0, 128.0);
        let mid_h = (usable_h * 0.37).clamp(132.0, 240.0);
        let knob_h = (usable_h - preset_h - mid_h).max(120.0);

        let preset_bar_rect = Rect::new(pad, pad, inner_w, preset_h);
        let mid_panel_rect = Rect::new(
            pad,
            preset_bar_rect.origin.y + preset_h + gap,
            inner_w,
            mid_h,
        );
        let knob_panel_rect =
            Rect::new(pad, mid_panel_rect.origin.y + mid_h + gap, inner_w, knob_h);

        let bar_pad = 8.0_f32;
        let bar_row_gap = 6.0_f32;
        let bar_row_h = ((preset_h - bar_pad * 2.0 - bar_row_gap) * 0.5).max(24.0);
        let r1_y = preset_bar_rect.origin.y + bar_pad;
        let r2_y = r1_y + bar_row_h + bar_row_gap;
        let bar_x = preset_bar_rect.origin.x + bar_pad;
        let bar_w = preset_bar_rect.size.x - bar_pad * 2.0;

        let title_w = 136.0_f32;
        let theme_w = 96.0_f32;
        let title_rect = Rect::new(bar_x, r1_y, title_w, bar_row_h);
        let theme_badge_rect = Rect::new(bar_x + bar_w - theme_w, r1_y, theme_w, bar_row_h);
        let cat_x0 = title_rect.origin.x + title_w + 8.0;
        let cat_total_w = (theme_badge_rect.origin.x - cat_x0 - 8.0).max(360.0);
        let cat_gap = 6.0_f32;
        let cat_w = (cat_total_w - cat_gap * ((ANAFILT_CONSOLE_CATEGORY_COUNT - 1) as f32))
            / (ANAFILT_CONSOLE_CATEGORY_COUNT as f32);
        let mut category_pills = [Rect::ZERO; ANAFILT_CONSOLE_CATEGORY_COUNT];
        for (idx, pill) in category_pills.iter_mut().enumerate() {
            *pill = Rect::new(
                cat_x0 + (idx as f32) * (cat_w + cat_gap),
                r1_y,
                cat_w,
                bar_row_h,
            );
        }

        let step_w = 54.0_f32;
        let slot_w = 54.0_f32;
        let copy_w = 78.0_f32;
        let routing_lbl_w = 34.0_f32;
        let routing_btn_w = if width >= 1160.0 { 70.0 } else { 58.0 };
        let routing_gap = 4.0_f32;
        let right_cluster_w = slot_w * 2.0
            + copy_w
            + routing_lbl_w
            + routing_btn_w * (ANAFILT_CONSOLE_ROUTING_COUNT as f32)
            + routing_gap * 6.0
            + 12.0;
        let lcd_w = (bar_w - step_w * 2.0 - right_cluster_w - 16.0).max(176.0);

        let prev_preset_btn = Rect::new(bar_x, r2_y, step_w, bar_row_h);
        let preset_lcd_rect = Rect::new(
            prev_preset_btn.origin.x + step_w + 4.0,
            r2_y,
            lcd_w,
            bar_row_h,
        );
        let next_preset_btn = Rect::new(
            preset_lcd_rect.origin.x + lcd_w + 4.0,
            r2_y,
            step_w,
            bar_row_h,
        );

        let slot_a_btn = Rect::new(
            next_preset_btn.origin.x + step_w + 10.0,
            r2_y,
            slot_w,
            bar_row_h,
        );
        let slot_b_btn = Rect::new(
            slot_a_btn.origin.x + slot_w + routing_gap,
            r2_y,
            slot_w,
            bar_row_h,
        );
        let copy_slot_btn = Rect::new(
            slot_b_btn.origin.x + slot_w + routing_gap,
            r2_y,
            copy_w,
            bar_row_h,
        );

        let routing_label_rect = Rect::new(
            copy_slot_btn.origin.x + copy_w + 8.0,
            r2_y,
            routing_lbl_w,
            bar_row_h,
        );
        let mut routing_btns = [Rect::ZERO; ANAFILT_CONSOLE_ROUTING_COUNT];
        let mut rx = routing_label_rect.origin.x + routing_lbl_w + routing_gap;
        for btn in &mut routing_btns {
            *btn = Rect::new(rx, r2_y, routing_btn_w, bar_row_h);
            rx += routing_btn_w + routing_gap;
        }

        let mid_pad = 8.0_f32;
        let mid_gap = 6.0_f32;
        let mid_x = mid_panel_rect.origin.x + mid_pad;
        let mid_w = mid_panel_rect.size.x - mid_pad * 2.0;
        let mid_inner_h = mid_h - mid_pad * 2.0 - mid_gap * 2.0;
        let node_row_h = (mid_inner_h * 0.24).clamp(26.0, 42.0);
        let resp_row_h = (mid_inner_h * 0.24).clamp(26.0, 42.0);
        let circuit_row_h = (mid_inner_h - node_row_h - resp_row_h).max(52.0);

        let node_y = mid_panel_rect.origin.y + mid_pad;
        let circuit_y = node_y + node_row_h + mid_gap;
        let resp_y = circuit_y + circuit_row_h + mid_gap;

        let node_gap = 8.0_f32;
        let node_w = (mid_w - node_gap * ((ANAFILT_CONSOLE_NODE_COUNT - 1) as f32))
            / (ANAFILT_CONSOLE_NODE_COUNT as f32);
        let mut node_tabs = [Rect::ZERO; ANAFILT_CONSOLE_NODE_COUNT];
        let mut node_enable_pills = [Rect::ZERO; ANAFILT_CONSOLE_NODE_COUNT];
        for idx in 0..ANAFILT_CONSOLE_NODE_COUNT {
            let tab = Rect::new(
                mid_x + (idx as f32) * (node_w + node_gap),
                node_y,
                node_w,
                node_row_h,
            );
            let pill_w = 28.0_f32;
            let pill_h = (node_row_h - 8.0).clamp(16.0, 24.0);
            let pill = Rect::new(
                tab.origin.x + tab.size.x - pill_w - 6.0,
                tab.origin.y + (tab.size.y - pill_h) * 0.5,
                pill_w,
                pill_h,
            );
            node_tabs[idx] = tab;
            node_enable_pills[idx] = pill;
        }

        let circuit_gap = 8.0_f32;
        let circuit_w = (mid_w - circuit_gap * ((ANAFILT_CONSOLE_CIRCUIT_COUNT - 1) as f32))
            / (ANAFILT_CONSOLE_CIRCUIT_COUNT as f32);
        let mut circuit_btns = [Rect::ZERO; ANAFILT_CONSOLE_CIRCUIT_COUNT];
        for (idx, btn) in circuit_btns.iter_mut().enumerate() {
            *btn = Rect::new(
                mid_x + (idx as f32) * (circuit_w + circuit_gap),
                circuit_y,
                circuit_w,
                circuit_row_h,
            );
        }

        let resp_lbl_w = 38.0_f32;
        let mod_lbl_w = 50.0_f32;
        let strip_gap = 6.0_f32;
        let left_half_w = (mid_w * 0.46).max(340.0);
        let right_half_x = mid_x + left_half_w + 14.0;
        let right_half_w = (mid_x + mid_w - right_half_x).max(320.0);

        let response_label_rect = Rect::new(mid_x, resp_y, resp_lbl_w, resp_row_h);
        let resp_btn_area = (left_half_w - resp_lbl_w - strip_gap).max(240.0);
        let resp_btn_w = (resp_btn_area
            - strip_gap * ((ANAFILT_CONSOLE_RESPONSE_COUNT - 1) as f32))
            / (ANAFILT_CONSOLE_RESPONSE_COUNT as f32);
        let mut response_btns = [Rect::ZERO; ANAFILT_CONSOLE_RESPONSE_COUNT];
        for (idx, btn) in response_btns.iter_mut().enumerate() {
            *btn = Rect::new(
                response_label_rect.origin.x
                    + resp_lbl_w
                    + strip_gap
                    + (idx as f32) * (resp_btn_w + strip_gap),
                resp_y,
                resp_btn_w,
                resp_row_h,
            );
        }

        let mod_label_rect = Rect::new(right_half_x, resp_y, mod_lbl_w, resp_row_h);
        let mod_btn_area = (right_half_w - mod_lbl_w - strip_gap).max(240.0);
        let mod_btn_w = (mod_btn_area
            - strip_gap * ((ANAFILT_CONSOLE_MOD_TOGGLE_COUNT - 1) as f32))
            / (ANAFILT_CONSOLE_MOD_TOGGLE_COUNT as f32);
        let mut mod_toggle_btns = [Rect::ZERO; ANAFILT_CONSOLE_MOD_TOGGLE_COUNT];
        for (idx, btn) in mod_toggle_btns.iter_mut().enumerate() {
            *btn = Rect::new(
                mod_label_rect.origin.x
                    + mod_lbl_w
                    + strip_gap
                    + (idx as f32) * (mod_btn_w + strip_gap),
                resp_y,
                mod_btn_w,
                resp_row_h,
            );
        }

        let knob_pad = 10.0_f32;
        let knob_gap = 10.0_f32;
        let knob_inner_w = knob_panel_rect.size.x - knob_pad * 2.0;
        let knob_card_w = (knob_inner_w - knob_gap * ((ANAFILT_CONSOLE_KNOB_COUNT - 1) as f32))
            / (ANAFILT_CONSOLE_KNOB_COUNT as f32);
        let knob_card_h = (knob_panel_rect.size.y - knob_pad * 2.0).max(96.0);
        let mut knob_cards = [Rect::ZERO; ANAFILT_CONSOLE_KNOB_COUNT];
        let mut knob_dial_rects = [Rect::ZERO; ANAFILT_CONSOLE_KNOB_COUNT];
        for idx in 0..ANAFILT_CONSOLE_KNOB_COUNT {
            let card = Rect::new(
                knob_panel_rect.origin.x + knob_pad + (idx as f32) * (knob_card_w + knob_gap),
                knob_panel_rect.origin.y + knob_pad,
                knob_card_w,
                knob_card_h,
            );
            let top_label_h = 24.0_f32;
            let bottom_lcd_h = 30.0_f32;
            let dial_avail_h = (card.size.y - top_label_h - bottom_lcd_h).max(40.0);
            let dial_side = dial_avail_h.min(card.size.x - 18.0).clamp(40.0, 126.0);
            let dial = Rect::new(
                card.origin.x + (card.size.x - dial_side) * 0.5,
                card.origin.y + top_label_h + (dial_avail_h - dial_side) * 0.5,
                dial_side,
                dial_side,
            );
            knob_cards[idx] = card;
            knob_dial_rects[idx] = dial;
        }

        Self {
            root_rect: Rect::new(0.0, 0.0, width, height),
            preset_bar_rect,
            title_rect,
            category_pills,
            theme_badge_rect,
            prev_preset_btn,
            preset_lcd_rect,
            next_preset_btn,
            slot_a_btn,
            slot_b_btn,
            copy_slot_btn,
            routing_label_rect,
            routing_btns,
            mid_panel_rect,
            node_tabs,
            node_enable_pills,
            circuit_btns,
            response_label_rect,
            response_btns,
            mod_label_rect,
            mod_toggle_btns,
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
