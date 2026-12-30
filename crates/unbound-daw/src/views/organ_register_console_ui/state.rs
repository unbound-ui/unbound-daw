use unbound_ui::math::Rect;

use crate::views::organ_register_console_ui::copy::preset_name_zh;

pub const W5_MAX_PRIMITIVES: usize = 1050;
pub const W4_W5_COMBINED_BUDGET: usize = 2350;

pub const ORGAN_CATEGORY_COUNT: usize = 6;
pub const ORGAN_PRESET_COUNT: usize = 24;
pub const ORGAN_TONEWHEEL_MODEL_COUNT: usize = 4;
pub const ORGAN_MANUAL_COUNT: usize = 3;
pub const ORGAN_ROTARY_SPEED_COUNT: usize = 3;
pub const ORGAN_PERCUSSION_PADDLE_COUNT: usize = 4;
pub const ORGAN_SCANNER_MODE_COUNT: usize = 7;
pub const ORGAN_KNOB_COUNT: usize = 6;

#[derive(Debug, Clone, PartialEq)]
pub struct OrganConsoleViewState {
    pub active_preset_id: u16,
    pub active_preset_name_zh: String,
    pub active_category_index: u8,
    pub active_ab_slot: u8,
    pub tonewheel_model_index: u8,
    pub active_manual_index: u8,
    pub rotary_speed_index: u8,
    pub percussion_enabled: bool,
    pub percussion_soft: bool,
    pub percussion_fast: bool,
    pub percussion_third: bool,
    pub scanner_mode_index: u8,
    pub scanner_upper_enabled: bool,
    pub scanner_lower_enabled: bool,
    pub tube_drive_db: f32,
    pub key_click_level: f32,
    pub tonewheel_leakage: f32,
    pub horn_accel_sec: f32,
    pub mic_angle_deg: f32,
    pub wet_mix: f32,
}

impl Default for OrganConsoleViewState {
    fn default() -> Self {
        Self {
            active_preset_id: 0,
            active_preset_name_zh: preset_name_zh(0).to_string(),
            active_category_index: 0,
            active_ab_slot: 0,
            tonewheel_model_index: 0,
            active_manual_index: 0,
            rotary_speed_index: 1,
            percussion_enabled: true,
            percussion_soft: false,
            percussion_fast: true,
            percussion_third: true,
            scanner_mode_index: 6,
            scanner_upper_enabled: true,
            scanner_lower_enabled: false,
            tube_drive_db: 6.5,
            key_click_level: 0.38,
            tonewheel_leakage: 0.22,
            horn_accel_sec: 1.2,
            mic_angle_deg: 120.0,
            wet_mix: 0.85,
        }
    }
}

impl OrganConsoleViewState {
    #[must_use]
    pub fn full_load_showcase() -> Self {
        Self {
            active_preset_id: 4,
            active_preset_name_zh: preset_name_zh(4).to_string(),
            active_category_index: 1,
            active_ab_slot: 0,
            tonewheel_model_index: 0,
            active_manual_index: 0,
            rotary_speed_index: 2,
            percussion_enabled: true,
            percussion_soft: false,
            percussion_fast: true,
            percussion_third: true,
            scanner_mode_index: 6,
            scanner_upper_enabled: true,
            scanner_lower_enabled: true,
            tube_drive_db: 12.5,
            key_click_level: 0.56,
            tonewheel_leakage: 0.32,
            horn_accel_sec: 1.1,
            mic_angle_deg: 135.0,
            wet_mix: 0.88,
        }
    }

    #[must_use]
    pub fn knob_value(&self, knob_index: u8) -> f32 {
        match knob_index {
            0 => self.tube_drive_db,
            1 => self.key_click_level,
            2 => self.tonewheel_leakage,
            3 => self.horn_accel_sec,
            4 => self.mic_angle_deg,
            _ => self.wet_mix,
        }
    }

    pub fn set_knob_value(&mut self, knob_index: u8, value: f32) {
        let (min_v, max_v) = knob_bounds(knob_index);
        let safe = if value.is_finite() {
            value.clamp(min_v, max_v)
        } else {
            knob_default(knob_index)
        };
        match knob_index {
            0 => self.tube_drive_db = safe,
            1 => self.key_click_level = safe,
            2 => self.tonewheel_leakage = safe,
            3 => self.horn_accel_sec = safe,
            4 => self.mic_angle_deg = safe,
            _ => self.wet_mix = safe,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum OrganConsoleAction {
    SelectCategory(u8),
    PrevPreset,
    NextPreset,
    SwitchAbSlot(u8),
    CopyActiveSlotToInactive,
    SelectTonewheelModel(u8),
    SelectManual(u8),
    SetRotarySpeed(u8),
    TogglePercussionEnabled,
    TogglePercussionSoft,
    TogglePercussionFast,
    TogglePercussionHarmonic,
    SelectScannerMode(u8),
    ToggleScannerUpper,
    ToggleScannerLower,
    SetKnobNormalized { knob_index: u8, normalized: f32 },
    ResetKnob(u8),
}

#[must_use]
pub const fn knob_bounds(knob_index: u8) -> (f32, f32) {
    match knob_index {
        0 => (0.0, 24.0),
        1 => (0.0, 1.0),
        2 => (0.0, 1.0),
        3 => (0.3, 4.0),
        4 => (30.0, 180.0),
        _ => (0.0, 1.0),
    }
}

#[must_use]
pub const fn knob_default(knob_index: u8) -> f32 {
    match knob_index {
        0 => 6.0,
        1 => 0.35,
        2 => 0.20,
        3 => 1.2,
        4 => 120.0,
        _ => 0.85,
    }
}

#[must_use]
pub fn knob_normalize(knob_index: u8, value: f32) -> f32 {
    let (min_v, max_v) = knob_bounds(knob_index);
    let span = (max_v - min_v).max(1e-6);
    let safe = if value.is_finite() { value } else { min_v };
    ((safe - min_v) / span).clamp(0.0, 1.0)
}

#[must_use]
pub fn knob_from_normalized(knob_index: u8, normalized: f32) -> f32 {
    let (min_v, max_v) = knob_bounds(knob_index);
    let safe = if normalized.is_finite() {
        normalized.clamp(0.0, 1.0)
    } else {
        0.0
    };
    min_v + (max_v - min_v) * safe
}

#[must_use]
pub fn knob_drag_action(
    state: &OrganConsoleViewState,
    knob_index: u8,
    delta_y: f32,
) -> OrganConsoleAction {
    let idx = knob_index % (ORGAN_KNOB_COUNT as u8);
    let current = knob_normalize(idx, state.knob_value(idx));
    let safe_dy = if delta_y.is_finite() { delta_y } else { 0.0 };
    let next_norm = (current - safe_dy / 140.0).clamp(0.0, 1.0);
    OrganConsoleAction::SetKnobNormalized {
        knob_index: idx,
        normalized: next_norm,
    }
}

pub fn apply_organ_console_action(state: &mut OrganConsoleViewState, action: OrganConsoleAction) {
    match action {
        OrganConsoleAction::SelectCategory(cat) => {
            let clamped = (cat as usize) % ORGAN_CATEGORY_COUNT;
            state.active_category_index = clamped as u8;
            let pid = (clamped * 4) as u16;
            state.active_preset_id = pid;
            state.active_preset_name_zh = preset_name_zh(pid).to_string();
        }
        OrganConsoleAction::PrevPreset => {
            let total = ORGAN_PRESET_COUNT as u16;
            let next_id = (state.active_preset_id + total - 1) % total;
            state.active_preset_id = next_id;
            state.active_category_index = (next_id / 4) as u8;
            state.active_preset_name_zh = preset_name_zh(next_id).to_string();
        }
        OrganConsoleAction::NextPreset => {
            let total = ORGAN_PRESET_COUNT as u16;
            let next_id = (state.active_preset_id + 1) % total;
            state.active_preset_id = next_id;
            state.active_category_index = (next_id / 4) as u8;
            state.active_preset_name_zh = preset_name_zh(next_id).to_string();
        }
        OrganConsoleAction::SwitchAbSlot(slot) => {
            state.active_ab_slot = slot % 2;
        }
        OrganConsoleAction::CopyActiveSlotToInactive => {
            state.active_ab_slot = (state.active_ab_slot + 1) % 2;
        }
        OrganConsoleAction::SelectTonewheelModel(model) => {
            state.tonewheel_model_index = (model as usize % ORGAN_TONEWHEEL_MODEL_COUNT) as u8;
        }
        OrganConsoleAction::SelectManual(manual) => {
            state.active_manual_index = (manual as usize % ORGAN_MANUAL_COUNT) as u8;
        }
        OrganConsoleAction::SetRotarySpeed(speed) => {
            state.rotary_speed_index = (speed as usize % ORGAN_ROTARY_SPEED_COUNT) as u8;
        }
        OrganConsoleAction::TogglePercussionEnabled => {
            state.percussion_enabled = !state.percussion_enabled;
        }
        OrganConsoleAction::TogglePercussionSoft => {
            state.percussion_soft = !state.percussion_soft;
        }
        OrganConsoleAction::TogglePercussionFast => {
            state.percussion_fast = !state.percussion_fast;
        }
        OrganConsoleAction::TogglePercussionHarmonic => {
            state.percussion_third = !state.percussion_third;
        }
        OrganConsoleAction::SelectScannerMode(mode) => {
            state.scanner_mode_index = (mode as usize % ORGAN_SCANNER_MODE_COUNT) as u8;
        }
        OrganConsoleAction::ToggleScannerUpper => {
            state.scanner_upper_enabled = !state.scanner_upper_enabled;
        }
        OrganConsoleAction::ToggleScannerLower => {
            state.scanner_lower_enabled = !state.scanner_lower_enabled;
        }
        OrganConsoleAction::SetKnobNormalized {
            knob_index,
            normalized,
        } => {
            let idx = knob_index % (ORGAN_KNOB_COUNT as u8);
            state.set_knob_value(idx, knob_from_normalized(idx, normalized));
        }
        OrganConsoleAction::ResetKnob(knob_index) => {
            let idx = knob_index % (ORGAN_KNOB_COUNT as u8);
            state.set_knob_value(idx, knob_default(idx));
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OrganConsoleLayout {
    pub root_rect: Rect,
    pub preset_bar_rect: Rect,
    pub title_rect: Rect,
    pub category_pills: [Rect; ORGAN_CATEGORY_COUNT],
    pub theme_badge_rect: Rect,
    pub prev_preset_btn: Rect,
    pub preset_lcd_rect: Rect,
    pub next_preset_btn: Rect,
    pub slot_a_btn: Rect,
    pub slot_b_btn: Rect,
    pub copy_slot_btn: Rect,
    pub tonewheel_btns: [Rect; ORGAN_TONEWHEEL_MODEL_COUNT],
    pub manual_btns: [Rect; ORGAN_MANUAL_COUNT],
    pub mid_panel_rect: Rect,
    pub rotary_card_rect: Rect,
    pub rotary_speed_btns: [Rect; ORGAN_ROTARY_SPEED_COUNT],
    pub percussion_card_rect: Rect,
    pub percussion_paddles: [Rect; ORGAN_PERCUSSION_PADDLE_COUNT],
    pub scanner_card_rect: Rect,
    pub scanner_upper_btn: Rect,
    pub scanner_lower_btn: Rect,
    pub scanner_mode_btns: [Rect; ORGAN_SCANNER_MODE_COUNT],
    pub knob_panel_rect: Rect,
    pub knob_cards: [Rect; ORGAN_KNOB_COUNT],
    pub knob_dial_rects: [Rect; ORGAN_KNOB_COUNT],
}

impl OrganConsoleLayout {
    #[must_use]
    pub fn compute(viewport: (f32, f32)) -> Self {
        let width = if viewport.0.is_finite() {
            viewport.0.max(820.0)
        } else {
            1280.0
        };
        let height = if viewport.1.is_finite() {
            viewport.1.max(320.0)
        } else {
            420.0
        };

        let pad = 10.0_f32;
        let gap = 8.0_f32;
        let inner_w = (width - pad * 2.0).max(600.0);

        let top_h = if height >= 400.0 { 88.0 } else { 82.0 };
        let mid_h = if height >= 400.0 { 126.0 } else { 112.0 };
        let knob_y = pad + top_h + gap + mid_h + gap;
        let knob_h = (height - knob_y - pad).max(120.0);

        let root_rect = Rect::new(0.0, 0.0, width, height);
        let preset_bar_rect = Rect::new(pad, pad, inner_w, top_h);
        let mid_panel_rect = Rect::new(pad, pad + top_h + gap, inner_w, mid_h);
        let knob_panel_rect = Rect::new(pad, knob_y, inner_w, knob_h);

        let row_pad_x = 10.0_f32;
        let row_h = ((top_h - 22.0) * 0.5).max(26.0);
        let row1_y = preset_bar_rect.origin.y + 8.0;
        let row2_y = row1_y + row_h + 6.0;
        let row_inner_w = inner_w - row_pad_x * 2.0;

        let title_w = (row_inner_w * 0.19).clamp(154.0, 210.0);
        let theme_w = 64.0_f32;
        let title_rect = Rect::new(preset_bar_rect.origin.x + row_pad_x, row1_y, title_w, row_h);
        let theme_badge_rect = Rect::new(
            preset_bar_rect.origin.x + inner_w - row_pad_x - theme_w,
            row1_y,
            theme_w,
            row_h,
        );

        let cat_start_x = title_rect.origin.x + title_w + 10.0;
        let cat_end_x = theme_badge_rect.origin.x - 10.0;
        let cat_gap = 6.0_f32;
        let cat_w = ((cat_end_x - cat_start_x - cat_gap * ((ORGAN_CATEGORY_COUNT - 1) as f32))
            / (ORGAN_CATEGORY_COUNT as f32))
            .max(58.0);
        let mut category_pills = [Rect::ZERO; ORGAN_CATEGORY_COUNT];
        for (i, pill) in category_pills.iter_mut().enumerate() {
            *pill = Rect::new(
                cat_start_x + (i as f32) * (cat_w + cat_gap),
                row1_y,
                cat_w,
                row_h,
            );
        }

        let r2_x = preset_bar_rect.origin.x + row_pad_x;
        let step_w = 50.0_f32;
        let lcd_w = (row_inner_w * 0.165).clamp(146.0, 200.0);
        let prev_preset_btn = Rect::new(r2_x, row2_y, step_w, row_h);
        let preset_lcd_rect = Rect::new(r2_x + step_w + 4.0, row2_y, lcd_w, row_h);
        let next_preset_btn = Rect::new(
            preset_lcd_rect.origin.x + lcd_w + 4.0,
            row2_y,
            step_w,
            row_h,
        );

        let ab_x = next_preset_btn.origin.x + step_w + 8.0;
        let ab_w = 26.0_f32;
        let copy_w = 40.0_f32;
        let slot_a_btn = Rect::new(ab_x, row2_y, ab_w, row_h);
        let slot_b_btn = Rect::new(ab_x + ab_w + 3.0, row2_y, ab_w, row_h);
        let copy_slot_btn = Rect::new(slot_b_btn.origin.x + ab_w + 3.0, row2_y, copy_w, row_h);

        let right_end = preset_bar_rect.origin.x + inner_w - row_pad_x;
        let remain_x = copy_slot_btn.origin.x + copy_w + 10.0;
        let remain_w = (right_end - remain_x).max(320.0);
        let model_gap = 4.0_f32;
        let group_gap = 10.0_f32;
        let model_group_w = (remain_w - group_gap) * 0.59;
        let manual_group_w = (remain_w - group_gap) - model_group_w;
        let model_w = ((model_group_w - model_gap * ((ORGAN_TONEWHEEL_MODEL_COUNT - 1) as f32))
            / (ORGAN_TONEWHEEL_MODEL_COUNT as f32))
            .max(54.0);
        let mut tonewheel_btns = [Rect::ZERO; ORGAN_TONEWHEEL_MODEL_COUNT];
        for (i, btn) in tonewheel_btns.iter_mut().enumerate() {
            *btn = Rect::new(
                remain_x + (i as f32) * (model_w + model_gap),
                row2_y,
                model_w,
                row_h,
            );
        }

        let manual_start_x = remain_x + model_group_w + group_gap;
        let manual_w = ((manual_group_w - model_gap * ((ORGAN_MANUAL_COUNT - 1) as f32))
            / (ORGAN_MANUAL_COUNT as f32))
            .max(50.0);
        let mut manual_btns = [Rect::ZERO; ORGAN_MANUAL_COUNT];
        for (i, btn) in manual_btns.iter_mut().enumerate() {
            *btn = Rect::new(
                manual_start_x + (i as f32) * (manual_w + model_gap),
                row2_y,
                manual_w,
                row_h,
            );
        }

        let mid_pad = 8.0_f32;
        let mid_gap = 8.0_f32;
        let mid_inner_w = inner_w - mid_pad * 2.0 - mid_gap * 2.0;
        let mid_inner_y = mid_panel_rect.origin.y + mid_pad;
        let mid_inner_h = mid_h - mid_pad * 2.0;

        let rotary_w = mid_inner_w * 0.285;
        let perc_w = mid_inner_w * 0.275;
        let scanner_w = mid_inner_w - rotary_w - perc_w;

        let rotary_card_rect = Rect::new(
            mid_panel_rect.origin.x + mid_pad,
            mid_inner_y,
            rotary_w,
            mid_inner_h,
        );
        let percussion_card_rect = Rect::new(
            rotary_card_rect.origin.x + rotary_w + mid_gap,
            mid_inner_y,
            perc_w,
            mid_inner_h,
        );
        let scanner_card_rect = Rect::new(
            percussion_card_rect.origin.x + perc_w + mid_gap,
            mid_inner_y,
            scanner_w,
            mid_inner_h,
        );

        let rs_gap = 5.0_f32;
        let rs_pad = 8.0_f32;
        let rs_h = 28.0_f32;
        let rs_y = rotary_card_rect.origin.y + rotary_card_rect.size.y - rs_h - 8.0;
        let rs_w = ((rotary_card_rect.size.x - rs_pad * 2.0 - rs_gap * 2.0) / 3.0).max(52.0);
        let mut rotary_speed_btns = [Rect::ZERO; ORGAN_ROTARY_SPEED_COUNT];
        for (i, btn) in rotary_speed_btns.iter_mut().enumerate() {
            *btn = Rect::new(
                rotary_card_rect.origin.x + rs_pad + (i as f32) * (rs_w + rs_gap),
                rs_y,
                rs_w,
                rs_h,
            );
        }

        let pp_pad = 8.0_f32;
        let pp_gap = 6.0_f32;
        let pp_top = percussion_card_rect.origin.y + 28.0;
        let pp_area_h = (percussion_card_rect.size.y - 36.0).max(48.0);
        let pp_w = ((percussion_card_rect.size.x - pp_pad * 2.0 - pp_gap) * 0.5).max(60.0);
        let pp_h = ((pp_area_h - pp_gap) * 0.5).max(22.0);
        let mut percussion_paddles = [Rect::ZERO; ORGAN_PERCUSSION_PADDLE_COUNT];
        for (i, paddle) in percussion_paddles.iter_mut().enumerate() {
            let col = (i % 2) as f32;
            let row = (i / 2) as f32;
            *paddle = Rect::new(
                percussion_card_rect.origin.x + pp_pad + col * (pp_w + pp_gap),
                pp_top + row * (pp_h + pp_gap),
                pp_w,
                pp_h,
            );
        }

        let sc_pad = 8.0_f32;
        let route_w = 70.0_f32;
        let route_h = 22.0_f32;
        let route_y = scanner_card_rect.origin.y + 6.0;
        let scanner_lower_btn = Rect::new(
            scanner_card_rect.origin.x + scanner_card_rect.size.x - sc_pad - route_w,
            route_y,
            route_w,
            route_h,
        );
        let scanner_upper_btn = Rect::new(
            scanner_lower_btn.origin.x - 6.0 - route_w,
            route_y,
            route_w,
            route_h,
        );

        let sc_gap = 4.0_f32;
        let sc_btn_y = scanner_card_rect.origin.y + 34.0;
        let sc_btn_h = (scanner_card_rect.size.y - 44.0).max(36.0);
        let sc_btn_w = ((scanner_card_rect.size.x
            - sc_pad * 2.0
            - sc_gap * ((ORGAN_SCANNER_MODE_COUNT - 1) as f32))
            / (ORGAN_SCANNER_MODE_COUNT as f32))
            .max(38.0);
        let mut scanner_mode_btns = [Rect::ZERO; ORGAN_SCANNER_MODE_COUNT];
        for (i, btn) in scanner_mode_btns.iter_mut().enumerate() {
            *btn = Rect::new(
                scanner_card_rect.origin.x + sc_pad + (i as f32) * (sc_btn_w + sc_gap),
                sc_btn_y,
                sc_btn_w,
                sc_btn_h,
            );
        }

        let k_pad = 10.0_f32;
        let k_gap = 10.0_f32;
        let k_top = knob_panel_rect.origin.y + 8.0;
        let k_h = (knob_panel_rect.size.y - 16.0).max(100.0);
        let k_w =
            ((knob_panel_rect.size.x - k_pad * 2.0 - k_gap * ((ORGAN_KNOB_COUNT - 1) as f32))
                / (ORGAN_KNOB_COUNT as f32))
                .max(96.0);
        let mut knob_cards = [Rect::ZERO; ORGAN_KNOB_COUNT];
        let mut knob_dial_rects = [Rect::ZERO; ORGAN_KNOB_COUNT];
        for i in 0..ORGAN_KNOB_COUNT {
            let cx = knob_panel_rect.origin.x + k_pad + (i as f32) * (k_w + k_gap);
            let card = Rect::new(cx, k_top, k_w, k_h);
            let dial_top = card.origin.y + 24.0;
            let dial_bottom_reserve = 30.0;
            let dial_h = (card.size.y - 24.0 - dial_bottom_reserve).max(46.0);
            let dial_side = dial_h.min(card.size.x - 20.0).max(44.0);
            let dial = Rect::new(
                card.origin.x + (card.size.x - dial_side) * 0.5,
                dial_top + (dial_h - dial_side) * 0.5,
                dial_side,
                dial_side,
            );
            knob_cards[i] = card;
            knob_dial_rects[i] = dial;
        }

        Self {
            root_rect,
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
            tonewheel_btns,
            manual_btns,
            mid_panel_rect,
            rotary_card_rect,
            rotary_speed_btns,
            percussion_card_rect,
            percussion_paddles,
            scanner_card_rect,
            scanner_upper_btn,
            scanner_lower_btn,
            scanner_mode_btns,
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
