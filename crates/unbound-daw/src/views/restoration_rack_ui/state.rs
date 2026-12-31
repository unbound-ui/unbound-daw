use unbound_ui::math::{Rect, Vec2};

use crate::views::restoration_rack_ui::copy;
use crate::views::studio_theme::ssot::DawThemeId;

pub const RESTORATION_RACK_MAX_PRIMITIVES: usize = 1000;
pub const SPECTRAL_WORKBENCH_COMBINED_MAX_PRIMITIVES: usize = 2400;
pub const NOISE_PROFILE_BARS: usize = 32;
pub const MAX_VISIBLE_PRESETS: usize = 6;
pub const MAX_VISIBLE_HISTORY_ROWS: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FingerprintCapturePhase {
    Idle,
    SelectingNoiseRegion,
    Learning,
    Ready,
}

impl FingerprintCapturePhase {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Idle => copy::PHASE_IDLE,
            Self::SelectingNoiseRegion => copy::PHASE_SELECTING,
            Self::Learning => copy::PHASE_LEARNING,
            Self::Ready => copy::PHASE_READY,
        }
    }

    pub const fn hint_zh(self) -> &'static str {
        match self {
            Self::Idle => copy::HINT_IDLE,
            Self::SelectingNoiseRegion => copy::HINT_SELECTING,
            Self::Learning => copy::HINT_LEARNING,
            Self::Ready => copy::HINT_READY,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RestorationModuleCardVm {
    pub module_index: u8,
    pub title_zh: String,
    pub enabled: bool,
    pub primary_param_label_zh: String,
    pub primary_param_norm: f32,
    pub secondary_param_label_zh: String,
    pub secondary_param_norm: f32,
    pub live_reduction_db: f32,
    pub activity_count: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RepairHistoryRowVm {
    pub step_index: usize,
    pub label_zh: String,
    pub is_current: bool,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RestorationRackUiState {
    pub theme_id: DawThemeId,
    pub modules: [RestorationModuleCardVm; 4],
    pub fingerprint_phase: FingerprintCapturePhase,
    pub fingerprint_progress: f32,
    pub noise_profile_preview: [f32; 32],
    pub snr_improvement_db: f32,
    pub transient_preservation_pct: f32,
    pub active_preset_name_zh: String,
    pub preset_names_zh: Vec<String>,
    pub history_rows: Vec<RepairHistoryRowVm>,
    pub can_undo: bool,
    pub can_redo: bool,
}

impl Default for RestorationRackUiState {
    fn default() -> Self {
        Self::studio_showcase(DawThemeId::Dark)
    }
}

impl RestorationRackUiState {
    pub fn studio_showcase(theme_id: DawThemeId) -> Self {
        let modules = [
            RestorationModuleCardVm {
                module_index: 0,
                title_zh: copy::MODULE_DECLICK_TITLE.to_string(),
                enabled: true,
                primary_param_label_zh: copy::PARAM_SENSITIVITY.to_string(),
                primary_param_norm: 0.62,
                secondary_param_label_zh: copy::PARAM_TRANSIENT_PROTECT.to_string(),
                secondary_param_norm: 0.78,
                live_reduction_db: 4.8,
                activity_count: 14,
            },
            RestorationModuleCardVm {
                module_index: 1,
                title_zh: copy::MODULE_DECLIP_TITLE.to_string(),
                enabled: true,
                primary_param_label_zh: copy::PARAM_CLIP_THRESHOLD.to_string(),
                primary_param_norm: 0.85,
                secondary_param_label_zh: copy::PARAM_HEADROOM.to_string(),
                secondary_param_norm: 0.45,
                live_reduction_db: 3.2,
                activity_count: 6,
            },
            RestorationModuleCardVm {
                module_index: 2,
                title_zh: copy::MODULE_DEHUM_TITLE.to_string(),
                enabled: true,
                primary_param_label_zh: copy::PARAM_HUM_BASE_FREQ.to_string(),
                primary_param_norm: 0.50,
                secondary_param_label_zh: copy::PARAM_HUM_DEPTH.to_string(),
                secondary_param_norm: 0.74,
                live_reduction_db: 11.4,
                activity_count: 8,
            },
            RestorationModuleCardVm {
                module_index: 3,
                title_zh: copy::MODULE_DENOISE_TITLE.to_string(),
                enabled: true,
                primary_param_label_zh: copy::PARAM_DENOISE_REDUCTION.to_string(),
                primary_param_norm: 0.68,
                secondary_param_label_zh: copy::PARAM_FREQ_SMOOTH.to_string(),
                secondary_param_norm: 0.54,
                live_reduction_db: 15.6,
                activity_count: 32,
            },
        ];

        let mut noise_profile_preview = [0.0_f32; NOISE_PROFILE_BARS];
        for (idx, slot) in noise_profile_preview.iter_mut().enumerate() {
            let t = idx as f32 / (NOISE_PROFILE_BARS as f32 - 1.0);
            let low_hum = (-((t - 0.12) * 14.0).powi(2)).exp() * 0.48;
            let hiss = 0.22 + 0.35 * (1.0 - t * 0.55);
            let ripple = ((idx as f32 * 0.75).sin() * 0.08).abs();
            *slot = (low_hum + hiss + ripple).clamp(0.08, 0.96);
        }

        let preset_names_zh = vec![
            copy::PRESET_VINYL_CLEANUP.to_string(),
            copy::PRESET_CLIP_RESCUE.to_string(),
            copy::PRESET_HUM_50HZ.to_string(),
            copy::PRESET_DIALOGUE_CLEAN.to_string(),
            copy::PRESET_LIVE_TRANSIENT.to_string(),
            copy::PRESET_FEEDBACK_NOTCH.to_string(),
        ];

        let history_labels = [
            copy::HISTORY_STEP_INIT,
            copy::HISTORY_STEP_LEARN_NOISE,
            copy::HISTORY_STEP_DECLICK_PASS,
            copy::HISTORY_STEP_DEHUM_PASS,
            copy::HISTORY_STEP_DENOISE_PASS,
            copy::HISTORY_STEP_BATCH_RUN,
        ];
        let mut history_rows = Vec::with_capacity(MAX_VISIBLE_HISTORY_ROWS);
        for step in 0..MAX_VISIBLE_HISTORY_ROWS {
            let base_label = history_labels[step % history_labels.len()];
            let label_zh = if step < history_labels.len() {
                base_label.to_string()
            } else {
                format!("{base_label} · 细化{}", step - history_labels.len() + 1)
            };
            history_rows.push(RepairHistoryRowVm {
                step_index: step,
                label_zh,
                is_current: step == MAX_VISIBLE_HISTORY_ROWS - 2,
                enabled: step <= MAX_VISIBLE_HISTORY_ROWS - 2,
            });
        }

        Self {
            theme_id,
            modules,
            fingerprint_phase: FingerprintCapturePhase::Ready,
            fingerprint_progress: 1.0,
            noise_profile_preview,
            snr_improvement_db: 14.8,
            transient_preservation_pct: 96.4,
            active_preset_name_zh: copy::PRESET_VINYL_CLEANUP.to_string(),
            preset_names_zh,
            history_rows,
            can_undo: true,
            can_redo: true,
        }
    }

    pub fn current_history_index(&self) -> Option<usize> {
        self.history_rows.iter().position(|row| row.is_current)
    }

    pub fn sync_history_flags(&mut self) {
        let len = self.history_rows.len();
        if len == 0 {
            self.can_undo = false;
            self.can_redo = false;
            return;
        }
        let cur = self.current_history_index().unwrap_or(len - 1);
        for (idx, row) in self.history_rows.iter_mut().enumerate() {
            row.is_current = idx == cur;
            row.enabled = idx <= cur;
        }
        self.can_undo = cur > 0;
        self.can_redo = cur + 1 < len;
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum RestorationRackAction {
    ToggleModule(u8),
    SetModuleParam {
        module_index: u8,
        param_slot: u8,
        value_norm: f32,
    },
    StartNoiseFingerprintLearn,
    StopNoiseFingerprintLearn,
    ClearNoiseFingerprint,
    SelectChainPreset(usize),
    RunBatchChain,
    UndoRepair,
    RedoRepair,
    JumpHistoryStep(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RestorationRackRenderStats {
    pub total_primitives: usize,
    pub rack_primitives: usize,
    pub fingerprint_primitives: usize,
    pub history_primitives: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerPhase {
    Down,
    Move,
    Up,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RestorationRackHitTarget {
    ModuleToggle(u8),
    ModuleSlider {
        module_index: u8,
        param_slot: u8,
        value_norm: f32,
    },
    FingerprintLearnButton,
    FingerprintClearButton,
    PresetPill(usize),
    RunBatchButton,
    UndoButton,
    RedoButton,
    HistoryRow(usize),
    None,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModuleCardLayout {
    pub card: Rect,
    pub toggle_btn: Rect,
    pub primary_slider: Rect,
    pub secondary_slider: Rect,
    pub meter_bar: Rect,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RestorationRackLayout {
    pub header: Rect,
    pub rack_area: Rect,
    pub module_cards: [ModuleCardLayout; 4],
    pub fingerprint_bar: Rect,
    pub fingerprint_learn_btn: Rect,
    pub fingerprint_clear_btn: Rect,
    pub fingerprint_progress_bar: Rect,
    pub fingerprint_profile_area: Rect,
    pub history_panel: Rect,
    pub snr_badge: Rect,
    pub transient_badge: Rect,
    pub run_batch_btn: Rect,
    pub preset_rects: [Rect; MAX_VISIBLE_PRESETS],
    pub undo_btn: Rect,
    pub redo_btn: Rect,
    pub history_row_rects: [Rect; MAX_VISIBLE_HISTORY_ROWS],
}

impl RestorationRackLayout {
    pub fn compute(width_px: f32, height_px: f32) -> Self {
        let w = sanitize_dim(width_px, 1280.0).max(480.0);
        let h = sanitize_dim(height_px, 800.0).max(420.0);
        let pad = 12.0;
        let gap = 10.0;
        let header_h = 40.0;
        let header = Rect::new(pad, pad, (w - pad * 2.0).max(120.0), header_h);

        let body_y = header.origin.y + header.size.y + gap;
        let body_h = (h - body_y - pad).max(260.0);
        let body_w = (w - pad * 2.0).max(400.0);

        let right_w = (body_w * 0.34).clamp(240.0, 420.0).min(body_w * 0.45);
        let left_w = (body_w - right_w - gap).max(220.0);

        let fp_h = (body_h * 0.25).clamp(116.0, 168.0);
        let rack_h = (body_h - fp_h - gap).max(140.0);

        let rack_area = Rect::new(pad, body_y, left_w, rack_h);
        let fingerprint_bar = Rect::new(pad, body_y + rack_h + gap, left_w, fp_h);
        let history_panel = Rect::new(pad + left_w + gap, body_y, right_w, body_h);

        let card_pad = 10.0;
        let card_gap = 8.0;
        let inner_rack_y = rack_area.origin.y + 28.0;
        let inner_rack_h = (rack_area.size.y - 38.0).max(100.0);
        let inner_rack_w = (rack_area.size.x - card_pad * 2.0).max(180.0);
        let card_w = ((inner_rack_w - card_gap) * 0.5).max(80.0);
        let card_h = ((inner_rack_h - card_gap) * 0.5).max(60.0);

        let mut module_cards = [ModuleCardLayout {
            card: Rect::ZERO,
            toggle_btn: Rect::ZERO,
            primary_slider: Rect::ZERO,
            secondary_slider: Rect::ZERO,
            meter_bar: Rect::ZERO,
        }; 4];

        for (idx, slot) in module_cards.iter_mut().enumerate() {
            let col = (idx % 2) as f32;
            let row = (idx / 2) as f32;
            let cx = rack_area.origin.x + card_pad + col * (card_w + card_gap);
            let cy = inner_rack_y + row * (card_h + card_gap);
            let card = Rect::new(cx, cy, card_w, card_h);
            let toggle_w = 54.0_f32.min((card_w * 0.30).max(36.0));
            let toggle_btn = Rect::new(cx + card_w - toggle_w - 8.0, cy + 8.0, toggle_w, 22.0);
            let slider_x = cx + 10.0;
            let slider_w = (card_w - 20.0).max(40.0);
            let primary_y = cy + (card_h * 0.42).max(42.0);
            let secondary_y = cy + (card_h * 0.64).max(68.0);
            let meter_y = cy + (card_h - 18.0).max(secondary_y + 18.0);
            *slot = ModuleCardLayout {
                card,
                toggle_btn,
                primary_slider: Rect::new(slider_x, primary_y, slider_w, 12.0),
                secondary_slider: Rect::new(slider_x, secondary_y, slider_w, 12.0),
                meter_bar: Rect::new(slider_x, meter_y, slider_w, 8.0),
            };
        }

        let fp_x = fingerprint_bar.origin.x + 12.0;
        let fp_y = fingerprint_bar.origin.y + 10.0;
        let fp_inner_w = (fingerprint_bar.size.x - 24.0).max(160.0);
        let btn_clear_w = 78.0;
        let btn_learn_w = 104.0;
        let fingerprint_clear_btn =
            Rect::new(fp_x + fp_inner_w - btn_clear_w, fp_y, btn_clear_w, 26.0);
        let fingerprint_learn_btn = Rect::new(
            (fingerprint_clear_btn.origin.x - btn_learn_w - 8.0).max(fp_x),
            fp_y,
            btn_learn_w,
            26.0,
        );
        let fingerprint_progress_bar = Rect::new(fp_x, fp_y + 46.0, fp_inner_w, 8.0);
        let profile_y = fp_y + 62.0;
        let profile_h =
            (fingerprint_bar.origin.y + fingerprint_bar.size.y - profile_y - 10.0).max(24.0);
        let fingerprint_profile_area = Rect::new(fp_x, profile_y, fp_inner_w, profile_h);

        let hp_x = history_panel.origin.x + 10.0;
        let hp_y = history_panel.origin.y + 10.0;
        let hp_w = (history_panel.size.x - 20.0).max(160.0);
        let badge_w = ((hp_w - 8.0) * 0.5).max(70.0);
        let snr_badge = Rect::new(hp_x, hp_y, badge_w, 42.0);
        let transient_badge = Rect::new(hp_x + badge_w + 8.0, hp_y, badge_w, 42.0);

        let chain_y = hp_y + 52.0;
        let run_w = 102.0_f32.min((hp_w * 0.44).max(74.0));
        let run_batch_btn = Rect::new(hp_x + hp_w - run_w, chain_y, run_w, 24.0);

        let preset_top = chain_y + 32.0;
        let pill_gap = 6.0;
        let pill_w = ((hp_w - pill_gap) * 0.5).max(60.0);
        let pill_h = 24.0;
        let mut preset_rects = [Rect::ZERO; MAX_VISIBLE_PRESETS];
        for (idx, rect) in preset_rects.iter_mut().enumerate() {
            let col = (idx % 2) as f32;
            let row = (idx / 2) as f32;
            *rect = Rect::new(
                hp_x + col * (pill_w + pill_gap),
                preset_top + row * (pill_h + pill_gap),
                pill_w,
                pill_h,
            );
        }

        let hist_header_y = preset_top + 3.0 * (pill_h + pill_gap) + 10.0;
        let ur_w = 54.0;
        let redo_btn = Rect::new(hp_x + hp_w - ur_w, hist_header_y, ur_w, 24.0);
        let undo_btn = Rect::new(
            (redo_btn.origin.x - ur_w - 6.0).max(hp_x),
            hist_header_y,
            ur_w,
            24.0,
        );

        let rows_top = hist_header_y + 32.0;
        let rows_avail_h =
            (history_panel.origin.y + history_panel.size.y - rows_top - 10.0).max(120.0);
        let row_gap = 4.0;
        let row_h = ((rows_avail_h - row_gap * (MAX_VISIBLE_HISTORY_ROWS as f32 - 1.0))
            / MAX_VISIBLE_HISTORY_ROWS as f32)
            .clamp(16.0, 28.0);

        let mut history_row_rects = [Rect::ZERO; MAX_VISIBLE_HISTORY_ROWS];
        for (idx, rect) in history_row_rects.iter_mut().enumerate() {
            let ry = rows_top + idx as f32 * (row_h + row_gap);
            let max_y = history_panel.origin.y + history_panel.size.y - 8.0;
            let clipped_h = (max_y - ry).clamp(0.0, row_h);
            *rect = Rect::new(hp_x, ry, hp_w, clipped_h);
        }

        Self {
            header,
            rack_area,
            module_cards,
            fingerprint_bar,
            fingerprint_learn_btn,
            fingerprint_clear_btn,
            fingerprint_progress_bar,
            fingerprint_profile_area,
            history_panel,
            snr_badge,
            transient_badge,
            run_batch_btn,
            preset_rects,
            undo_btn,
            redo_btn,
            history_row_rects,
        }
    }
}

pub fn sanitize_dim(value: f32, fallback: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        fallback
    }
}

pub fn clamp_unit(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

pub fn clamp_rect(rect: Rect, max_w: f32, max_h: f32) -> Rect {
    let x = if rect.origin.x.is_finite() {
        rect.origin.x.clamp(0.0, max_w)
    } else {
        0.0
    };
    let y = if rect.origin.y.is_finite() {
        rect.origin.y.clamp(0.0, max_h)
    } else {
        0.0
    };
    let rw = if rect.size.x.is_finite() {
        rect.size.x.max(0.0).min((max_w - x).max(0.0))
    } else {
        0.0
    };
    let rh = if rect.size.y.is_finite() {
        rect.size.y.max(0.0).min((max_h - y).max(0.0))
    } else {
        0.0
    };
    Rect::new(x, y, rw, rh)
}

pub fn clamp_vec(pt: Vec2, max_w: f32, max_h: f32) -> Vec2 {
    let x = if pt.x.is_finite() {
        pt.x.clamp(0.0, max_w)
    } else {
        0.0
    };
    let y = if pt.y.is_finite() {
        pt.y.clamp(0.0, max_h)
    } else {
        0.0
    };
    Vec2::new(x, y)
}

fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
    rect.size.x > 0.0
        && rect.size.y > 0.0
        && x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}

pub fn hit_test_restoration_rack(
    layout: &RestorationRackLayout,
    x: f32,
    y: f32,
) -> RestorationRackHitTarget {
    if !x.is_finite() || !y.is_finite() {
        return RestorationRackHitTarget::None;
    }

    for (idx, card) in layout.module_cards.iter().enumerate() {
        if rect_contains(card.toggle_btn, x, y) {
            return RestorationRackHitTarget::ModuleToggle(idx as u8);
        }
        let primary_hit = Rect::new(
            card.primary_slider.origin.x,
            card.primary_slider.origin.y - 4.0,
            card.primary_slider.size.x,
            card.primary_slider.size.y + 8.0,
        );
        if rect_contains(primary_hit, x, y) {
            let norm = clamp_unit(
                (x - card.primary_slider.origin.x) / card.primary_slider.size.x.max(1.0),
            );
            return RestorationRackHitTarget::ModuleSlider {
                module_index: idx as u8,
                param_slot: 0,
                value_norm: norm,
            };
        }
        let secondary_hit = Rect::new(
            card.secondary_slider.origin.x,
            card.secondary_slider.origin.y - 4.0,
            card.secondary_slider.size.x,
            card.secondary_slider.size.y + 8.0,
        );
        if rect_contains(secondary_hit, x, y) {
            let norm = clamp_unit(
                (x - card.secondary_slider.origin.x) / card.secondary_slider.size.x.max(1.0),
            );
            return RestorationRackHitTarget::ModuleSlider {
                module_index: idx as u8,
                param_slot: 1,
                value_norm: norm,
            };
        }
    }

    if rect_contains(layout.fingerprint_learn_btn, x, y) {
        return RestorationRackHitTarget::FingerprintLearnButton;
    }
    if rect_contains(layout.fingerprint_clear_btn, x, y) {
        return RestorationRackHitTarget::FingerprintClearButton;
    }
    if rect_contains(layout.run_batch_btn, x, y) {
        return RestorationRackHitTarget::RunBatchButton;
    }
    for (idx, rect) in layout.preset_rects.iter().enumerate() {
        if rect_contains(*rect, x, y) {
            return RestorationRackHitTarget::PresetPill(idx);
        }
    }
    if rect_contains(layout.undo_btn, x, y) {
        return RestorationRackHitTarget::UndoButton;
    }
    if rect_contains(layout.redo_btn, x, y) {
        return RestorationRackHitTarget::RedoButton;
    }
    for (idx, rect) in layout.history_row_rects.iter().enumerate() {
        if rect_contains(*rect, x, y) {
            return RestorationRackHitTarget::HistoryRow(idx);
        }
    }

    RestorationRackHitTarget::None
}

pub fn apply_restoration_rack_action(
    state: &mut RestorationRackUiState,
    action: RestorationRackAction,
) {
    match action {
        RestorationRackAction::ToggleModule(index) => {
            if let Some(module) = state.modules.get_mut(index as usize) {
                module.enabled = !module.enabled;
                if !module.enabled {
                    module.live_reduction_db = 0.0;
                } else if module.live_reduction_db <= 0.0 {
                    module.live_reduction_db = 3.5 + f32::from(index) * 2.0;
                }
            }
        }
        RestorationRackAction::SetModuleParam {
            module_index,
            param_slot,
            value_norm,
        } => {
            let safe = clamp_unit(value_norm);
            if let Some(module) = state.modules.get_mut(module_index as usize) {
                if param_slot == 0 {
                    module.primary_param_norm = safe;
                } else {
                    module.secondary_param_norm = safe;
                }
                if module.enabled {
                    module.live_reduction_db = (safe * 18.0).clamp(0.0, 24.0);
                }
            }
        }
        RestorationRackAction::StartNoiseFingerprintLearn => {
            state.fingerprint_phase = FingerprintCapturePhase::Learning;
            state.fingerprint_progress = 0.35;
        }
        RestorationRackAction::StopNoiseFingerprintLearn => {
            state.fingerprint_phase = FingerprintCapturePhase::Ready;
            state.fingerprint_progress = 1.0;
        }
        RestorationRackAction::ClearNoiseFingerprint => {
            state.fingerprint_phase = FingerprintCapturePhase::Idle;
            state.fingerprint_progress = 0.0;
            state.noise_profile_preview = [0.0; NOISE_PROFILE_BARS];
        }
        RestorationRackAction::SelectChainPreset(index) => {
            if let Some(name) = state.preset_names_zh.get(index) {
                state.active_preset_name_zh = name.clone();
            }
        }
        RestorationRackAction::RunBatchChain => {
            let next_step = state.history_rows.len();
            let label = format!(
                "{} · {}",
                copy::HISTORY_STEP_BATCH_RUN,
                state.active_preset_name_zh
            );
            for row in &mut state.history_rows {
                row.is_current = false;
                row.enabled = true;
            }
            state.history_rows.push(RepairHistoryRowVm {
                step_index: next_step,
                label_zh: label,
                is_current: true,
                enabled: true,
            });
            state.snr_improvement_db = (state.snr_improvement_db + 0.6).min(30.0);
            state.sync_history_flags();
        }
        RestorationRackAction::UndoRepair => {
            if let Some(cur) = state.current_history_index()
                && cur > 0
            {
                let target = cur - 1;
                for (idx, row) in state.history_rows.iter_mut().enumerate() {
                    row.is_current = idx == target;
                    row.enabled = idx <= target;
                }
                state.sync_history_flags();
            }
        }
        RestorationRackAction::RedoRepair => {
            if let Some(cur) = state.current_history_index()
                && cur + 1 < state.history_rows.len()
            {
                let target = cur + 1;
                for (idx, row) in state.history_rows.iter_mut().enumerate() {
                    row.is_current = idx == target;
                    row.enabled = idx <= target;
                }
                state.sync_history_flags();
            }
        }
        RestorationRackAction::JumpHistoryStep(step_idx) => {
            if step_idx < state.history_rows.len() {
                for (idx, row) in state.history_rows.iter_mut().enumerate() {
                    row.is_current = idx == step_idx;
                    row.enabled = idx <= step_idx;
                }
                state.sync_history_flags();
            }
        }
    }
}

pub fn handle_pointer_event(
    state: &mut RestorationRackUiState,
    layout: &RestorationRackLayout,
    phase: PointerPhase,
    x: f32,
    y: f32,
) -> Option<RestorationRackAction> {
    if !x.is_finite() || !y.is_finite() {
        return None;
    }

    let target = hit_test_restoration_rack(layout, x, y);
    let action = match (phase, target) {
        (PointerPhase::Down, RestorationRackHitTarget::ModuleToggle(idx)) => {
            Some(RestorationRackAction::ToggleModule(idx))
        }
        (
            PointerPhase::Down | PointerPhase::Move,
            RestorationRackHitTarget::ModuleSlider {
                module_index,
                param_slot,
                value_norm,
            },
        ) => Some(RestorationRackAction::SetModuleParam {
            module_index,
            param_slot,
            value_norm,
        }),
        (PointerPhase::Down, RestorationRackHitTarget::FingerprintLearnButton) => {
            if state.fingerprint_phase == FingerprintCapturePhase::Learning {
                Some(RestorationRackAction::StopNoiseFingerprintLearn)
            } else {
                Some(RestorationRackAction::StartNoiseFingerprintLearn)
            }
        }
        (PointerPhase::Down, RestorationRackHitTarget::FingerprintClearButton) => {
            Some(RestorationRackAction::ClearNoiseFingerprint)
        }
        (PointerPhase::Down, RestorationRackHitTarget::PresetPill(idx)) => {
            if idx < state.preset_names_zh.len() {
                Some(RestorationRackAction::SelectChainPreset(idx))
            } else {
                None
            }
        }
        (PointerPhase::Down, RestorationRackHitTarget::RunBatchButton) => {
            Some(RestorationRackAction::RunBatchChain)
        }
        (PointerPhase::Down, RestorationRackHitTarget::UndoButton) => {
            if state.can_undo {
                Some(RestorationRackAction::UndoRepair)
            } else {
                None
            }
        }
        (PointerPhase::Down, RestorationRackHitTarget::RedoButton) => {
            if state.can_redo {
                Some(RestorationRackAction::RedoRepair)
            } else {
                None
            }
        }
        (PointerPhase::Down, RestorationRackHitTarget::HistoryRow(row_idx)) => {
            let total = state.history_rows.len();
            let start = total.saturating_sub(MAX_VISIBLE_HISTORY_ROWS);
            let actual = start + row_idx;
            if actual < total {
                Some(RestorationRackAction::JumpHistoryStep(actual))
            } else {
                None
            }
        }
        _ => None,
    };

    if let Some(act) = action.clone() {
        apply_restoration_rack_action(state, act);
    }

    action
}
