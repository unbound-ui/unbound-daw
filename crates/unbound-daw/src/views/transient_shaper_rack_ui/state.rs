use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::studio_theme::ssot::DawThemeId;
use crate::views::transient_shaper_rack_ui::copy::{
    COPY_BAND_HIGH, COPY_BAND_HIGH_MID, COPY_BAND_LOW, COPY_BAND_LOW_MID,
    COPY_DEMO_SUGGESTION_1_SUMMARY, COPY_DEMO_SUGGESTION_1_TITLE, COPY_DEMO_SUGGESTION_2_SUMMARY,
    COPY_DEMO_SUGGESTION_2_TITLE, COPY_DEMO_SUGGESTION_3_SUMMARY, COPY_DEMO_SUGGESTION_3_TITLE,
    format_freq_range,
};

pub type Draw2dContext = Vec<Draw2dCommand>;
pub type Draw2dRect = Rect;

pub const TRANSIENT_SHAPER_RACK_MAX_PRIMITIVES: usize = 1050;
pub const SPECTRAL_DYNAMICS_STUDIO_COMBINED_MAX_PRIMITIVES: usize = 2400;
pub const BAND_RACK_BASE_MAX_PRIMITIVES: usize = 160;
pub const BAND_RACK_CONTROLS_MAX_PRIMITIVES: usize = 460;
pub const BAND_RACK_TOTAL_MAX_PRIMITIVES: usize = 620;
pub const CONTROL_BAR_MAX_PRIMITIVES: usize = 410;
pub const MAX_SUGGESTION_CARDS: usize = 3;
pub const LISTEN_MODE_COUNT: u8 = 5;

pub const GAIN_MIN_DB: f32 = -18.0;
pub const GAIN_MAX_DB: f32 = 18.0;
pub const ACTIVITY_MIN_DB: f32 = -24.0;
pub const ACTIVITY_MAX_DB: f32 = 12.0;

#[derive(Debug, Clone, PartialEq)]
pub struct TransientBandCardVm {
    pub band_index: u8,
    pub label_zh: &'static str,
    pub freq_range_zh: String,
    pub enabled: bool,
    pub solo: bool,
    pub mute: bool,
    pub transient_gain_db: f32,
    pub sustain_gain_db: f32,
    pub sensitivity_norm: f32,
    pub live_transient_activity_db: f32,
    pub live_sustain_activity_db: f32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmartSuggestionCardVm {
    pub suggestion_id: u8,
    pub title_zh: String,
    pub summary_zh: String,
    pub confidence_percent: u8,
    pub applied: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransientShaperRackUiState {
    pub theme_id: DawThemeId,
    pub shaper_enabled: bool,
    pub crossover_hz: [f32; 3],
    pub bands: [TransientBandCardVm; 4],
    pub listen_mode_index: u8,
    pub sidechain_hpf_hz: f32,
    pub sidechain_lpf_hz: f32,
    pub active_slot_b: bool,
    pub auto_gain_match: bool,
    pub live_auto_gain_comp_db: f32,
    pub bypass: bool,
    pub clarity_score_percent: u8,
    pub suggestions: Vec<SmartSuggestionCardVm>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TransientShaperRackRenderStats {
    pub total_primitives: usize,
    pub band_rack_primitives: usize,
    pub control_bar_primitives: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransientShaperRackLayout {
    pub root_rect: Rect,
    pub top_bar_rect: Rect,
    pub band_rack_rect: Rect,
    pub listen_bar_rect: Rect,
    pub suggestions_rect: Rect,
}

impl TransientShaperRackLayout {
    #[must_use]
    pub fn compute(rect: Rect) -> Self {
        let pad = if rect.size.x < 760.0 { 8.0 } else { 12.0 };
        let gap = if rect.size.y < 540.0 { 6.0 } else { 10.0 };
        let inner_x = rect.origin.x + pad;
        let inner_w = (rect.size.x - pad * 2.0).max(200.0);
        let avail_h = (rect.size.y - pad * 2.0 - gap * 3.0).max(240.0);

        let top_h = (avail_h * 0.085).clamp(44.0, 56.0);
        let listen_h = (avail_h * 0.095).clamp(48.0, 62.0);
        let remaining_h = (avail_h - top_h - listen_h).max(140.0);
        let rack_h = (remaining_h * 0.56).max(120.0);
        let suggestions_h = (remaining_h - rack_h).max(80.0);

        let top_y = rect.origin.y + pad;
        let rack_y = top_y + top_h + gap;
        let listen_y = rack_y + rack_h + gap;
        let suggestions_y = listen_y + listen_h + gap;

        Self {
            root_rect: rect,
            top_bar_rect: Rect::new(inner_x, top_y, inner_w, top_h),
            band_rack_rect: Rect::new(inner_x, rack_y, inner_w, rack_h),
            listen_bar_rect: Rect::new(inner_x, listen_y, inner_w, listen_h),
            suggestions_rect: Rect::new(inner_x, suggestions_y, inner_w, suggestions_h),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RackSlotSnapshot {
    pub shaper_enabled: bool,
    pub crossover_hz: [f32; 3],
    pub bands: [TransientBandCardVm; 4],
    pub sidechain_hpf_hz: f32,
    pub sidechain_lpf_hz: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SuggestionUndoEntry {
    pub suggestion_id: u8,
    pub band_index: usize,
    pub prev_transient_gain_db: f32,
    pub prev_sustain_gain_db: f32,
    pub prev_clarity_score: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TransientShaperRackAction {
    SetBandTransientGain {
        band_index: usize,
        gain_db: f32,
    },
    SetBandSustainGain {
        band_index: usize,
        gain_db: f32,
    },
    SetBandSensitivity {
        band_index: usize,
        sensitivity_norm: f32,
    },
    ToggleBandSolo(usize),
    ToggleBandMute(usize),
    ToggleBandEnabled(usize),
    SetCrossoverHz {
        crossover_index: usize,
        freq_hz: f32,
    },
    SetListenMode(u8),
    CycleListenMode,
    SetSidechainHpfHz(f32),
    SetSidechainLpfHz(f32),
    ToggleShaperEnabled,
    ToggleAutoGainMatch,
    ToggleBypass,
    SwitchAbSlot(bool),
    ToggleAbSlot,
    CopyActiveSlotToOther,
    ApplySuggestion(u8),
    UndoSuggestion(u8),
    SetTheme(DawThemeId),
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransientShaperRackController {
    pub state: TransientShaperRackUiState,
    pub slot_a_snapshot: RackSlotSnapshot,
    pub slot_b_snapshot: RackSlotSnapshot,
    pub undo_entries: Vec<SuggestionUndoEntry>,
}

impl TransientShaperRackUiState {
    #[must_use]
    pub fn demo_full_load(theme_id: DawThemeId) -> Self {
        let crossover_hz = [140.0, 920.0, 4_800.0];
        let bands = [
            TransientBandCardVm {
                band_index: 0,
                label_zh: COPY_BAND_LOW,
                freq_range_zh: format_freq_range(20.0, crossover_hz[0]),
                enabled: true,
                solo: false,
                mute: false,
                transient_gain_db: 3.5,
                sustain_gain_db: -4.2,
                sensitivity_norm: 0.68,
                live_transient_activity_db: 5.4,
                live_sustain_activity_db: -3.1,
            },
            TransientBandCardVm {
                band_index: 1,
                label_zh: COPY_BAND_LOW_MID,
                freq_range_zh: format_freq_range(crossover_hz[0], crossover_hz[1]),
                enabled: true,
                solo: false,
                mute: false,
                transient_gain_db: 5.2,
                sustain_gain_db: 1.4,
                sensitivity_norm: 0.74,
                live_transient_activity_db: 7.2,
                live_sustain_activity_db: 1.8,
            },
            TransientBandCardVm {
                band_index: 2,
                label_zh: COPY_BAND_HIGH_MID,
                freq_range_zh: format_freq_range(crossover_hz[1], crossover_hz[2]),
                enabled: true,
                solo: true,
                mute: false,
                transient_gain_db: -2.8,
                sustain_gain_db: 2.6,
                sensitivity_norm: 0.56,
                live_transient_activity_db: -4.6,
                live_sustain_activity_db: 3.4,
            },
            TransientBandCardVm {
                band_index: 3,
                label_zh: COPY_BAND_HIGH,
                freq_range_zh: format_freq_range(crossover_hz[2], 20_000.0),
                enabled: true,
                solo: false,
                mute: false,
                transient_gain_db: 2.1,
                sustain_gain_db: -1.5,
                sensitivity_norm: 0.62,
                live_transient_activity_db: 3.8,
                live_sustain_activity_db: -2.2,
            },
        ];

        Self {
            theme_id,
            shaper_enabled: true,
            crossover_hz,
            bands,
            listen_mode_index: 2,
            sidechain_hpf_hz: 90.0,
            sidechain_lpf_hz: 8_500.0,
            active_slot_b: false,
            auto_gain_match: true,
            live_auto_gain_comp_db: -0.9,
            bypass: false,
            clarity_score_percent: 84,
            suggestions: vec![
                SmartSuggestionCardVm {
                    suggestion_id: 1,
                    title_zh: String::from(COPY_DEMO_SUGGESTION_1_TITLE),
                    summary_zh: String::from(COPY_DEMO_SUGGESTION_1_SUMMARY),
                    confidence_percent: 93,
                    applied: true,
                },
                SmartSuggestionCardVm {
                    suggestion_id: 2,
                    title_zh: String::from(COPY_DEMO_SUGGESTION_2_TITLE),
                    summary_zh: String::from(COPY_DEMO_SUGGESTION_2_SUMMARY),
                    confidence_percent: 87,
                    applied: false,
                },
                SmartSuggestionCardVm {
                    suggestion_id: 3,
                    title_zh: String::from(COPY_DEMO_SUGGESTION_3_TITLE),
                    summary_zh: String::from(COPY_DEMO_SUGGESTION_3_SUMMARY),
                    confidence_percent: 79,
                    applied: false,
                },
            ],
        }
    }

    #[must_use]
    pub fn demo_slot_b_sidechain(theme_id: DawThemeId) -> Self {
        let mut state = Self::demo_full_load(theme_id);
        state.active_slot_b = true;
        state.listen_mode_index = 4;
        state.sidechain_hpf_hz = 120.0;
        state.sidechain_lpf_hz = 6_400.0;
        state.live_auto_gain_comp_db = 1.3;
        state.clarity_score_percent = 91;
        state.bands[0].transient_gain_db = 6.0;
        state.bands[0].sustain_gain_db = -6.5;
        state.bands[2].solo = false;
        state.bands[3].mute = true;
        if let Some(s) = state.suggestions.get_mut(1) {
            s.applied = true;
        }
        state
    }

    #[must_use]
    pub fn capture_slot_snapshot(&self) -> RackSlotSnapshot {
        RackSlotSnapshot {
            shaper_enabled: self.shaper_enabled,
            crossover_hz: self.crossover_hz,
            bands: self.bands.clone(),
            sidechain_hpf_hz: self.sidechain_hpf_hz,
            sidechain_lpf_hz: self.sidechain_lpf_hz,
        }
    }

    pub fn restore_slot_snapshot(&mut self, snap: &RackSlotSnapshot) {
        self.shaper_enabled = snap.shaper_enabled;
        self.crossover_hz = snap.crossover_hz;
        self.bands = snap.bands.clone();
        self.sidechain_hpf_hz = snap.sidechain_hpf_hz;
        self.sidechain_lpf_hz = snap.sidechain_lpf_hz;
        self.refresh_band_freq_labels();
        self.recompute_auto_gain_comp();
    }

    pub fn refresh_band_freq_labels(&mut self) {
        self.bands[0].freq_range_zh = format_freq_range(20.0, self.crossover_hz[0]);
        self.bands[1].freq_range_zh = format_freq_range(self.crossover_hz[0], self.crossover_hz[1]);
        self.bands[2].freq_range_zh = format_freq_range(self.crossover_hz[1], self.crossover_hz[2]);
        self.bands[3].freq_range_zh = format_freq_range(self.crossover_hz[2], 20_000.0);
    }

    pub fn recompute_auto_gain_comp(&mut self) {
        if self.bypass || !self.shaper_enabled || !self.auto_gain_match {
            self.live_auto_gain_comp_db = 0.0;
            return;
        }
        let mut net = 0.0f32;
        for band in &self.bands {
            if band.enabled && !band.mute {
                net += band.transient_gain_db * 0.14 + band.sustain_gain_db * 0.18;
            }
        }
        self.live_auto_gain_comp_db = (-net * 0.5).clamp(-12.0, 12.0);
    }
}

fn clamp_finite(value: f32, min_val: f32, max_val: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min_val, max_val)
    } else {
        fallback
    }
}

fn suggestion_delta(suggestion_id: u8) -> (usize, f32, f32) {
    match suggestion_id {
        1 => (0, 0.0, -3.5),
        2 => (1, 3.0, 0.0),
        _ => (2, -2.5, 0.0),
    }
}

pub fn apply_transient_shaper_action(
    state: &mut TransientShaperRackUiState,
    action: &TransientShaperRackAction,
) {
    match *action {
        TransientShaperRackAction::SetBandTransientGain {
            band_index,
            gain_db,
        } => {
            if let Some(band) = state.bands.get_mut(band_index) {
                band.transient_gain_db = clamp_finite(gain_db, GAIN_MIN_DB, GAIN_MAX_DB, 0.0);
            }
            state.recompute_auto_gain_comp();
        }
        TransientShaperRackAction::SetBandSustainGain {
            band_index,
            gain_db,
        } => {
            if let Some(band) = state.bands.get_mut(band_index) {
                band.sustain_gain_db = clamp_finite(gain_db, GAIN_MIN_DB, GAIN_MAX_DB, 0.0);
            }
            state.recompute_auto_gain_comp();
        }
        TransientShaperRackAction::SetBandSensitivity {
            band_index,
            sensitivity_norm,
        } => {
            if let Some(band) = state.bands.get_mut(band_index) {
                band.sensitivity_norm = clamp_finite(sensitivity_norm, 0.0, 1.0, 0.5);
            }
        }
        TransientShaperRackAction::ToggleBandSolo(band_index) => {
            if let Some(band) = state.bands.get_mut(band_index) {
                band.solo = !band.solo;
                if band.solo {
                    band.mute = false;
                }
            }
        }
        TransientShaperRackAction::ToggleBandMute(band_index) => {
            if let Some(band) = state.bands.get_mut(band_index) {
                band.mute = !band.mute;
                if band.mute {
                    band.solo = false;
                }
            }
            state.recompute_auto_gain_comp();
        }
        TransientShaperRackAction::ToggleBandEnabled(band_index) => {
            if let Some(band) = state.bands.get_mut(band_index) {
                band.enabled = !band.enabled;
            }
            state.recompute_auto_gain_comp();
        }
        TransientShaperRackAction::SetCrossoverHz {
            crossover_index,
            freq_hz,
        } => {
            match crossover_index {
                0 => {
                    let upper = (state.crossover_hz[1] - 40.0).clamp(80.0, 400.0);
                    state.crossover_hz[0] = clamp_finite(freq_hz, 60.0, upper, 140.0);
                }
                1 => {
                    let lower = (state.crossover_hz[0] + 40.0).max(400.0);
                    let upper = (state.crossover_hz[2] - 200.0).clamp(lower, 3_000.0);
                    state.crossover_hz[1] = clamp_finite(freq_hz, lower, upper, 920.0);
                }
                2 => {
                    let lower = (state.crossover_hz[1] + 200.0).max(3_000.0);
                    state.crossover_hz[2] = clamp_finite(freq_hz, lower, 12_000.0, 4_800.0);
                }
                _ => {}
            }
            state.refresh_band_freq_labels();
        }
        TransientShaperRackAction::SetListenMode(mode_index) => {
            state.listen_mode_index = mode_index.min(LISTEN_MODE_COUNT.saturating_sub(1));
        }
        TransientShaperRackAction::CycleListenMode => {
            state.listen_mode_index = (state.listen_mode_index + 1) % LISTEN_MODE_COUNT;
        }
        TransientShaperRackAction::SetSidechainHpfHz(freq_hz) => {
            let max_hpf = (state.sidechain_lpf_hz - 100.0).max(20.0);
            state.sidechain_hpf_hz = clamp_finite(freq_hz, 20.0, max_hpf, 90.0);
        }
        TransientShaperRackAction::SetSidechainLpfHz(freq_hz) => {
            let min_lpf = (state.sidechain_hpf_hz + 100.0).min(20_000.0);
            state.sidechain_lpf_hz = clamp_finite(freq_hz, min_lpf, 20_000.0, 8_500.0);
        }
        TransientShaperRackAction::ToggleShaperEnabled => {
            state.shaper_enabled = !state.shaper_enabled;
            state.recompute_auto_gain_comp();
        }
        TransientShaperRackAction::ToggleAutoGainMatch => {
            state.auto_gain_match = !state.auto_gain_match;
            state.recompute_auto_gain_comp();
        }
        TransientShaperRackAction::ToggleBypass => {
            state.bypass = !state.bypass;
            state.recompute_auto_gain_comp();
        }
        TransientShaperRackAction::SwitchAbSlot(use_slot_b) => {
            state.active_slot_b = use_slot_b;
        }
        TransientShaperRackAction::ToggleAbSlot => {
            state.active_slot_b = !state.active_slot_b;
        }
        TransientShaperRackAction::CopyActiveSlotToOther => {}
        TransientShaperRackAction::ApplySuggestion(suggestion_id) => {
            if let Some(card) = state
                .suggestions
                .iter_mut()
                .find(|s| s.suggestion_id == suggestion_id && !s.applied)
            {
                card.applied = true;
                let (band_idx, dt, ds) = suggestion_delta(suggestion_id);
                if let Some(band) = state.bands.get_mut(band_idx) {
                    band.transient_gain_db =
                        (band.transient_gain_db + dt).clamp(GAIN_MIN_DB, GAIN_MAX_DB);
                    band.sustain_gain_db =
                        (band.sustain_gain_db + ds).clamp(GAIN_MIN_DB, GAIN_MAX_DB);
                }
                state.clarity_score_percent = state.clarity_score_percent.saturating_add(4).min(99);
                state.recompute_auto_gain_comp();
            }
        }
        TransientShaperRackAction::UndoSuggestion(suggestion_id) => {
            if let Some(card) = state
                .suggestions
                .iter_mut()
                .find(|s| s.suggestion_id == suggestion_id && s.applied)
            {
                card.applied = false;
                let (band_idx, dt, ds) = suggestion_delta(suggestion_id);
                if let Some(band) = state.bands.get_mut(band_idx) {
                    band.transient_gain_db =
                        (band.transient_gain_db - dt).clamp(GAIN_MIN_DB, GAIN_MAX_DB);
                    band.sustain_gain_db =
                        (band.sustain_gain_db - ds).clamp(GAIN_MIN_DB, GAIN_MAX_DB);
                }
                state.clarity_score_percent = state.clarity_score_percent.saturating_sub(4);
                state.recompute_auto_gain_comp();
            }
        }
        TransientShaperRackAction::SetTheme(theme_id) => {
            state.theme_id = theme_id;
        }
    }
}

impl TransientShaperRackController {
    #[must_use]
    pub fn new(state: TransientShaperRackUiState) -> Self {
        let initial_snap = state.capture_slot_snapshot();
        Self {
            state,
            slot_a_snapshot: initial_snap.clone(),
            slot_b_snapshot: initial_snap,
            undo_entries: Vec::new(),
        }
    }

    pub fn apply(&mut self, action: &TransientShaperRackAction) {
        match *action {
            TransientShaperRackAction::SwitchAbSlot(use_slot_b) => {
                if self.state.active_slot_b != use_slot_b {
                    let current = self.state.capture_slot_snapshot();
                    if self.state.active_slot_b {
                        self.slot_b_snapshot = current;
                        let target = self.slot_a_snapshot.clone();
                        self.state.active_slot_b = false;
                        self.state.restore_slot_snapshot(&target);
                    } else {
                        self.slot_a_snapshot = current;
                        let target = self.slot_b_snapshot.clone();
                        self.state.active_slot_b = true;
                        self.state.restore_slot_snapshot(&target);
                    }
                }
            }
            TransientShaperRackAction::ToggleAbSlot => {
                let target_b = !self.state.active_slot_b;
                self.apply(&TransientShaperRackAction::SwitchAbSlot(target_b));
            }
            TransientShaperRackAction::CopyActiveSlotToOther => {
                let current = self.state.capture_slot_snapshot();
                if self.state.active_slot_b {
                    self.slot_b_snapshot = current.clone();
                    self.slot_a_snapshot = current;
                } else {
                    self.slot_a_snapshot = current.clone();
                    self.slot_b_snapshot = current;
                }
            }
            TransientShaperRackAction::ApplySuggestion(suggestion_id) => {
                let already_applied = self
                    .state
                    .suggestions
                    .iter()
                    .find(|s| s.suggestion_id == suggestion_id)
                    .is_none_or(|s| s.applied);
                if !already_applied {
                    let (band_idx, _, _) = suggestion_delta(suggestion_id);
                    if let Some(band) = self.state.bands.get(band_idx) {
                        self.undo_entries.push(SuggestionUndoEntry {
                            suggestion_id,
                            band_index: band_idx,
                            prev_transient_gain_db: band.transient_gain_db,
                            prev_sustain_gain_db: band.sustain_gain_db,
                            prev_clarity_score: self.state.clarity_score_percent,
                        });
                    }
                    apply_transient_shaper_action(&mut self.state, action);
                }
            }
            TransientShaperRackAction::UndoSuggestion(suggestion_id) => {
                if let Some(pos) = self
                    .undo_entries
                    .iter()
                    .rposition(|e| e.suggestion_id == suggestion_id)
                {
                    let entry = self.undo_entries.remove(pos);
                    if let Some(card) = self
                        .state
                        .suggestions
                        .iter_mut()
                        .find(|s| s.suggestion_id == suggestion_id)
                    {
                        card.applied = false;
                    }
                    if let Some(band) = self.state.bands.get_mut(entry.band_index) {
                        band.transient_gain_db = entry.prev_transient_gain_db;
                        band.sustain_gain_db = entry.prev_sustain_gain_db;
                    }
                    self.state.clarity_score_percent = entry.prev_clarity_score;
                    self.state.recompute_auto_gain_comp();
                } else {
                    apply_transient_shaper_action(&mut self.state, action);
                }
            }
            _ => {
                apply_transient_shaper_action(&mut self.state, action);
                let current = self.state.capture_slot_snapshot();
                if self.state.active_slot_b {
                    self.slot_b_snapshot = current;
                } else {
                    self.slot_a_snapshot = current;
                }
            }
        }
    }
}
