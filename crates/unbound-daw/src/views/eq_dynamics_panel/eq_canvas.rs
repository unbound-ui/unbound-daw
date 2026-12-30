use std::f64::consts::{PI, SQRT_2};

use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle, ui_key,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::{ThemeKind, Token};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::dsp_curves::biquad_response::{
    BiquadCoeffs, DEFAULT_SAMPLE_RATE_HZ, EQ_MAX_FREQ_HZ, EQ_MAX_Q, EQ_MIN_FREQ_HZ, EQ_MIN_Q,
    EqBandKind, EqBandSpec, freq_hz_to_x, sanitize_frequency_hz, sanitize_q,
    sanitize_sample_rate_hz, x_to_freq_hz,
};
use crate::views::eq_dynamics_panel::copy::{
    COPY_EQ_ACC_CANVAS, COPY_EQ_ACC_TOOLBAR, COPY_EQ_BAND_ACTIVE, COPY_EQ_BAND_BYPASSED,
    COPY_EQ_BAND_PREFIX, COPY_EQ_BAND_SOLO, COPY_EQ_BAND_SOLO_ACTIVE, COPY_EQ_CLEAR_SOLO,
    COPY_EQ_INTERACTION_HINT, COPY_EQ_LABEL_FREQ, COPY_EQ_LABEL_GAIN, COPY_EQ_LABEL_Q,
    COPY_EQ_LABEL_TYPE, COPY_EQ_LEGEND_PEAK, COPY_EQ_LEGEND_POST, COPY_EQ_LEGEND_PRE,
    COPY_EQ_LEGEND_RESPONSE, COPY_EQ_PEAK_HOLD_OFF, COPY_EQ_PEAK_HOLD_ON, COPY_EQ_RESET_ALL,
    COPY_EQ_RESET_BAND, COPY_EQ_RESET_PEAK_HOLD, COPY_EQ_SPECTRUM_MODE_PREFIX, COPY_EQ_TITLE,
    eq_panel_band_kind_label, format_panel_freq_label, format_panel_gain_label,
    format_panel_q_label,
};
use crate::views::eq_dynamics_panel::eq_dynamics_key;
use crate::views::eq_dynamics_panel::telemetry::{
    DualSpectrumTelemetryState, PANEL_SPECTRUM_BAND_COUNT, PANEL_SPECTRUM_CEILING_DB,
    PANEL_SPECTRUM_FLOOR_DB, SpectrumOverlayMode, log_band_center_freq_hz, sanitize_spectrum_db,
};
use crate::views::tracks::is_dark_theme;

pub const PANEL_EQ_MIN_GAIN_DB: f64 = -24.0;
pub const PANEL_EQ_MAX_GAIN_DB: f64 = 24.0;
pub const PANEL_EQ_MIN_RESPONSE_DB: f64 = -48.0;
pub const PANEL_EQ_MAX_RESPONSE_DB: f64 = 48.0;
pub const PANEL_EQ_DEFAULT_Q: f64 = 1.0;
pub const PANEL_EQ_HANDLE_HIT_RADIUS_PX: f32 = 14.0;
pub const PANEL_EQ_SHIFT_FINE_DIVISOR: f64 = 10.0;
pub const PANEL_EQ_WHEEL_LOG_Q_STEP: f64 = 0.18;

pub const PANEL_EQ_GRID_FREQS_HZ: [f64; 10] = [
    20.0, 50.0, 100.0, 200.0, 500.0, 1_000.0, 2_000.0, 5_000.0, 10_000.0, 20_000.0,
];
pub const PANEL_EQ_GRID_GAINS_DB: [f64; 9] =
    [-24.0, -18.0, -12.0, -6.0, 0.0, 6.0, 12.0, 18.0, 24.0];

pub const KEY_EQ_DYN_EQ_ROOT: u64 = eq_dynamics_key("daw_m9_eq_dyn_eq_root");
pub const KEY_EQ_DYN_EQ_CANVAS: u64 = eq_dynamics_key("daw_m9_eq_dyn_eq_canvas");
pub const KEY_EQ_DYN_EQ_TOOLBAR: u64 = eq_dynamics_key("daw_m9_eq_dyn_eq_toolbar");
pub const KEY_EQ_DYN_SPECTRUM_MODE_BTN: u64 = eq_dynamics_key("daw_m9_eq_dyn_spectrum_mode_btn");
pub const KEY_EQ_DYN_PEAK_HOLD_BTN: u64 = eq_dynamics_key("daw_m9_eq_dyn_peak_hold_btn");
pub const KEY_EQ_DYN_RESET_PEAK_BTN: u64 = eq_dynamics_key("daw_m9_eq_dyn_reset_peak_btn");
pub const KEY_EQ_DYN_RESET_ALL_BTN: u64 = eq_dynamics_key("daw_m9_eq_dyn_reset_all_btn");
pub const KEY_EQ_DYN_BAND_SOLO_BTN: u64 = eq_dynamics_key("daw_m9_eq_dyn_band_solo_btn");
pub const KEY_EQ_DYN_BAND_BYPASS_BTN: u64 = eq_dynamics_key("daw_m9_eq_dyn_band_bypass_btn");
pub const KEY_EQ_DYN_BAND_RESET_BTN: u64 = eq_dynamics_key("daw_m9_eq_dyn_band_reset_btn");

pub fn sanitize_panel_gain_db(gain_db: f64) -> f64 {
    if gain_db.is_finite() {
        gain_db.clamp(PANEL_EQ_MIN_GAIN_DB, PANEL_EQ_MAX_GAIN_DB)
    } else {
        0.0
    }
}

pub fn panel_gain_db_to_y(gain_db: f64, plot_top: f32, plot_height: f32) -> f32 {
    let h = if plot_height.is_finite() {
        plot_height.max(1.0)
    } else {
        1.0
    };
    let top = if plot_top.is_finite() { plot_top } else { 0.0 };
    let clamped = sanitize_panel_gain_db(gain_db);
    let norm = ((PANEL_EQ_MAX_GAIN_DB - clamped) / (PANEL_EQ_MAX_GAIN_DB - PANEL_EQ_MIN_GAIN_DB))
        .clamp(0.0, 1.0) as f32;
    top + norm * h
}

pub fn panel_y_to_gain_db(y: f32, plot_top: f32, plot_height: f32) -> f64 {
    let h = if plot_height.is_finite() {
        plot_height.max(1.0)
    } else {
        1.0
    };
    let top = if plot_top.is_finite() { plot_top } else { 0.0 };
    let norm = if y.is_finite() {
        ((y - top) / h).clamp(0.0, 1.0) as f64
    } else {
        0.5
    };
    (PANEL_EQ_MAX_GAIN_DB - norm * (PANEL_EQ_MAX_GAIN_DB - PANEL_EQ_MIN_GAIN_DB))
        .clamp(PANEL_EQ_MIN_GAIN_DB, PANEL_EQ_MAX_GAIN_DB)
}

fn normalized_biquad(b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) -> BiquadCoeffs {
    if !a0.is_finite() || a0.abs() < 1e-12 {
        return BiquadCoeffs::UNITY;
    }
    let inv = 1.0 / a0;
    let c = BiquadCoeffs {
        b0: b0 * inv,
        b1: b1 * inv,
        b2: b2 * inv,
        a1: a1 * inv,
        a2: a2 * inv,
    };
    if c.b0.is_finite()
        && c.b1.is_finite()
        && c.b2.is_finite()
        && c.a1.is_finite()
        && c.a2.is_finite()
    {
        c
    } else {
        BiquadCoeffs::UNITY
    }
}

pub fn panel_biquad_from_band(band: EqBandSpec, sample_rate_hz: f64) -> BiquadCoeffs {
    if !band.enabled {
        return BiquadCoeffs::UNITY;
    }
    let sr = sanitize_sample_rate_hz(sample_rate_hz);
    let f = sanitize_frequency_hz(band.frequency_hz, sr);
    let g = sanitize_panel_gain_db(band.gain_db);
    let q = sanitize_q(band.q);
    let w0 = 2.0 * PI * f / sr;
    let cos_w0 = w0.cos();
    let sin_w0 = w0.sin();

    match band.kind {
        EqBandKind::LowShelf => {
            let a = 10.0_f64.powf(g / 40.0);
            let alpha = sin_w0 / SQRT_2;
            let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
            let b0 = a * ((a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
            let b1 = 2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0);
            let b2 = a * ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha);
            let a0 = (a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
            let a1 = -2.0 * ((a - 1.0) + (a + 1.0) * cos_w0);
            let a2 = (a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha;
            normalized_biquad(b0, b1, b2, a0, a1, a2)
        }
        EqBandKind::Peak => {
            let a = 10.0_f64.powf(g / 40.0);
            let alpha = sin_w0 / (2.0 * q);
            let b0 = 1.0 + alpha * a;
            let b1 = -2.0 * cos_w0;
            let b2 = 1.0 - alpha * a;
            let a0 = 1.0 + alpha / a;
            let a1 = -2.0 * cos_w0;
            let a2 = 1.0 - alpha / a;
            normalized_biquad(b0, b1, b2, a0, a1, a2)
        }
        EqBandKind::HighShelf => {
            let a = 10.0_f64.powf(g / 40.0);
            let alpha = sin_w0 / SQRT_2;
            let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
            let b0 = a * ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
            let b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0);
            let b2 = a * ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha);
            let a0 = (a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
            let a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cos_w0);
            let a2 = (a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha;
            normalized_biquad(b0, b1, b2, a0, a1, a2)
        }
        EqBandKind::HighPass => BiquadCoeffs::high_pass(f, q, sr),
        EqBandKind::LowPass => BiquadCoeffs::low_pass(f, q, sr),
    }
}

pub fn evaluate_panel_band_response_db(
    band: EqBandSpec,
    eval_freq_hz: f64,
    sample_rate_hz: f64,
) -> f64 {
    if !band.enabled {
        return 0.0;
    }
    let sr = sanitize_sample_rate_hz(sample_rate_hz);
    let mag = panel_biquad_from_band(band, sr)
        .magnitude_linear(eval_freq_hz, sr)
        .max(1e-6);
    (20.0 * mag.log10()).clamp(PANEL_EQ_MIN_RESPONSE_DB, PANEL_EQ_MAX_RESPONSE_DB)
}

pub fn evaluate_panel_composite_response_db(
    bands: &[EqBandSpec],
    eval_freq_hz: f64,
    sample_rate_hz: f64,
) -> f64 {
    let sr = sanitize_sample_rate_hz(sample_rate_hz);
    let mut total_db = 0.0;
    for &band in bands {
        if band.enabled {
            let mag = panel_biquad_from_band(band, sr)
                .magnitude_linear(eval_freq_hz, sr)
                .max(1e-6);
            total_db +=
                (20.0 * mag.log10()).clamp(PANEL_EQ_MIN_RESPONSE_DB, PANEL_EQ_MAX_RESPONSE_DB);
        }
    }
    total_db.clamp(PANEL_EQ_MIN_RESPONSE_DB, PANEL_EQ_MAX_RESPONSE_DB)
}

pub fn sample_panel_band_curve(
    band: EqBandSpec,
    point_count: usize,
    sample_rate_hz: f64,
) -> Vec<(f64, f64)> {
    let count = point_count.clamp(16, 512);
    let sr = sanitize_sample_rate_hz(sample_rate_hz);
    let coeffs = panel_biquad_from_band(band, sr);
    let log_min = EQ_MIN_FREQ_HZ.ln();
    let log_span = EQ_MAX_FREQ_HZ.ln() - log_min;
    let denom = (count - 1) as f64;
    let mut out = Vec::with_capacity(count);
    for idx in 0..count {
        let t = idx as f64 / denom;
        let freq = (log_min + t * log_span).exp();
        let db = if band.enabled {
            let mag = coeffs.magnitude_linear(freq, sr).max(1e-6);
            (20.0 * mag.log10()).clamp(PANEL_EQ_MIN_RESPONSE_DB, PANEL_EQ_MAX_RESPONSE_DB)
        } else {
            0.0
        };
        out.push((freq, db));
    }
    out
}

pub fn sample_panel_composite_curve(
    bands: &[EqBandSpec],
    solo_band_id: Option<u8>,
    point_count: usize,
    sample_rate_hz: f64,
) -> Vec<(f64, f64)> {
    let count = point_count.clamp(16, 512);
    let sr = sanitize_sample_rate_hz(sample_rate_hz);
    let coeffs: Vec<BiquadCoeffs> = bands
        .iter()
        .copied()
        .filter(|b| b.enabled && solo_band_id.is_none_or(|solo_id| b.id == solo_id))
        .map(|b| panel_biquad_from_band(b, sr))
        .collect();
    let log_min = EQ_MIN_FREQ_HZ.ln();
    let log_span = EQ_MAX_FREQ_HZ.ln() - log_min;
    let denom = (count - 1) as f64;
    let mut out = Vec::with_capacity(count);
    for idx in 0..count {
        let t = idx as f64 / denom;
        let freq = (log_min + t * log_span).exp();
        let mut db = 0.0;
        for c in &coeffs {
            let mag = c.magnitude_linear(freq, sr).max(1e-6);
            db += (20.0 * mag.log10()).clamp(PANEL_EQ_MIN_RESPONSE_DB, PANEL_EQ_MAX_RESPONSE_DB);
        }
        out.push((
            freq,
            db.clamp(PANEL_EQ_MIN_RESPONSE_DB, PANEL_EQ_MAX_RESPONSE_DB),
        ));
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PanelEqPlotBounds {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
}

impl PanelEqPlotBounds {
    pub fn from_canvas_size(canvas_size: Vec2) -> Self {
        let w = if canvas_size.x.is_finite() {
            canvas_size.x.max(240.0)
        } else {
            520.0
        };
        let h = if canvas_size.y.is_finite() {
            canvas_size.y.max(150.0)
        } else {
            240.0
        };
        let left = 44.0_f32;
        let right = 14.0_f32;
        let top = 14.0_f32;
        let bottom = 24.0_f32;
        Self {
            left,
            top,
            width: (w - left - right).max(60.0),
            height: (h - top - bottom).max(60.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelEqParamField {
    FrequencyHz,
    GainDb,
    Q,
    Kind,
    Bypass,
    Solo,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PanelEqTransactionEvent {
    pub band_id: u8,
    pub field: PanelEqParamField,
    pub before_value: f64,
    pub after_value: f64,
    pub gesture_active: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PanelEqDragSession {
    pub band_id: u8,
    pub start_pos: Vec2,
    pub start_freq_hz: f64,
    pub start_gain_db: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelEqKeyboardNudge {
    FreqDown,
    FreqUp,
    GainDown,
    GainUp,
    QDown,
    QUp,
    SelectPrevBand,
    SelectNextBand,
    ToggleBypass,
    ToggleSolo,
    ResetBand,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum InteractiveEqAction {
    SelectBand(u8),
    ToggleBandBypass(u8),
    ToggleBandSolo(u8),
    ClearBandSolo,
    CycleBandKind(u8),
    SetBandKind {
        band_id: u8,
        kind: EqBandKind,
    },
    SetBandFreqGain {
        band_id: u8,
        frequency_hz: f64,
        gain_db: f64,
    },
    AdjustBandQ {
        band_id: u8,
        wheel_steps: f64,
        shift_fine: bool,
    },
    ResetBand(u8),
    ResetAllBands,
    SetSpectrumMode(SpectrumOverlayMode),
    CycleSpectrumMode,
    TogglePeakHold,
    ResetPeakHold,
    PointerDown {
        pos: Vec2,
        canvas_size: Vec2,
    },
    PointerMove {
        pos: Vec2,
        canvas_size: Vec2,
        shift_fine: bool,
    },
    PointerUp,
    PointerDoubleClick {
        pos: Vec2,
        canvas_size: Vec2,
    },
    PointerWheel {
        pos: Vec2,
        canvas_size: Vec2,
        delta_steps: f64,
        shift_fine: bool,
    },
    KeyboardNudge {
        nudge: PanelEqKeyboardNudge,
        shift_fine: bool,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct InteractiveEqState {
    pub bands: Vec<EqBandSpec>,
    pub default_band_qs: Vec<(u8, f64)>,
    pub selected_band_id: u8,
    pub hovered_band_id: Option<u8>,
    pub solo_band_id: Option<u8>,
    pub active_drag: Option<PanelEqDragSession>,
    pub sample_rate_hz: f64,
    pub spectrum: DualSpectrumTelemetryState,
    pub pending_events: Vec<PanelEqTransactionEvent>,
    pub revision: u64,
}

impl Default for InteractiveEqState {
    fn default() -> Self {
        let mut high_pass = EqBandSpec {
            id: 1,
            kind: EqBandKind::HighPass,
            frequency_hz: 32.0,
            gain_db: 0.0,
            q: 0.707,
            enabled: false,
        };
        high_pass.enabled = false;
        let bands = vec![
            high_pass,
            EqBandSpec {
                id: 2,
                kind: EqBandKind::LowShelf,
                frequency_hz: 100.0,
                gain_db: 0.0,
                q: 0.707,
                enabled: true,
            },
            EqBandSpec {
                id: 3,
                kind: EqBandKind::Peak,
                frequency_hz: 500.0,
                gain_db: 0.0,
                q: 1.0,
                enabled: true,
            },
            EqBandSpec {
                id: 4,
                kind: EqBandKind::Peak,
                frequency_hz: 2_500.0,
                gain_db: 0.0,
                q: 1.2,
                enabled: true,
            },
            EqBandSpec {
                id: 5,
                kind: EqBandKind::HighShelf,
                frequency_hz: 8_000.0,
                gain_db: 0.0,
                q: 0.707,
                enabled: true,
            },
            EqBandSpec {
                id: 6,
                kind: EqBandKind::LowPass,
                frequency_hz: 18_000.0,
                gain_db: 0.0,
                q: 0.707,
                enabled: false,
            },
        ];
        let default_band_qs = bands.iter().map(|b| (b.id, b.q)).collect();
        Self {
            bands,
            default_band_qs,
            selected_band_id: 3,
            hovered_band_id: None,
            solo_band_id: None,
            active_drag: None,
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            spectrum: DualSpectrumTelemetryState::default(),
            pending_events: Vec::new(),
            revision: 0,
        }
    }
}

impl InteractiveEqState {
    pub fn selected_band(&self) -> Option<&EqBandSpec> {
        self.bands.iter().find(|b| b.id == self.selected_band_id)
    }

    pub fn band_by_id(&self, band_id: u8) -> Option<&EqBandSpec> {
        self.bands.iter().find(|b| b.id == band_id)
    }

    pub fn band_by_id_mut(&mut self, band_id: u8) -> Option<&mut EqBandSpec> {
        self.bands.iter_mut().find(|b| b.id == band_id)
    }

    pub fn default_q_for_band(&self, band_id: u8) -> f64 {
        self.default_band_qs
            .iter()
            .find(|&&(id, _)| id == band_id)
            .map_or(PANEL_EQ_DEFAULT_Q, |&(_, q)| q)
    }

    pub fn is_band_audible(&self, band_id: u8) -> bool {
        let Some(band) = self.band_by_id(band_id) else {
            return false;
        };
        if !band.enabled {
            return false;
        }
        self.solo_band_id.is_none_or(|solo| solo == band_id)
    }

    pub fn effective_audition_bands(&self) -> Vec<EqBandSpec> {
        self.bands
            .iter()
            .copied()
            .filter(|b| self.is_band_audible(b.id))
            .collect()
    }

    pub fn drain_transaction_events(&mut self) -> Vec<PanelEqTransactionEvent> {
        std::mem::take(&mut self.pending_events)
    }

    pub fn band_handle_position(&self, band: EqBandSpec, bounds: PanelEqPlotBounds) -> Vec2 {
        let x = freq_hz_to_x(band.frequency_hz, bounds.left, bounds.width);
        let display_gain = if band.kind.supports_gain() {
            sanitize_panel_gain_db(band.gain_db)
        } else {
            0.0
        };
        let y = panel_gain_db_to_y(display_gain, bounds.top, bounds.height);
        Vec2::new(x, y)
    }

    pub fn hit_test_band(&self, pos: Vec2, canvas_size: Vec2) -> Option<u8> {
        if !pos.x.is_finite() || !pos.y.is_finite() {
            return None;
        }
        let bounds = PanelEqPlotBounds::from_canvas_size(canvas_size);
        let mut best: Option<(u8, f32)> = None;
        for &band in &self.bands {
            let center = self.band_handle_position(band, bounds);
            let dx = pos.x - center.x;
            let dy = pos.y - center.y;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist <= PANEL_EQ_HANDLE_HIT_RADIUS_PX && best.is_none_or(|(_, d)| dist < d) {
                best = Some((band.id, dist));
            }
        }
        best.map(|(id, _)| id)
    }

    pub fn apply_action(&mut self, action: InteractiveEqAction) -> bool {
        self.sample_rate_hz = sanitize_sample_rate_hz(self.sample_rate_hz);
        match action {
            InteractiveEqAction::SelectBand(band_id) => {
                if self.bands.iter().any(|b| b.id == band_id) && self.selected_band_id != band_id {
                    self.selected_band_id = band_id;
                    self.revision = self.revision.saturating_add(1);
                    return true;
                }
                false
            }
            InteractiveEqAction::ToggleBandBypass(band_id) => {
                if let Some(band) = self.band_by_id_mut(band_id) {
                    let before = if band.enabled { 1.0 } else { 0.0 };
                    band.enabled = !band.enabled;
                    let after = if band.enabled { 1.0 } else { 0.0 };
                    if !band.enabled && self.solo_band_id == Some(band_id) {
                        self.solo_band_id = None;
                    }
                    self.pending_events.push(PanelEqTransactionEvent {
                        band_id,
                        field: PanelEqParamField::Bypass,
                        before_value: before,
                        after_value: after,
                        gesture_active: false,
                    });
                    self.revision = self.revision.saturating_add(1);
                    return true;
                }
                false
            }
            InteractiveEqAction::ToggleBandSolo(band_id) => {
                if !self.bands.iter().any(|b| b.id == band_id) {
                    return false;
                }
                let before = self.solo_band_id.map_or(0.0, f64::from);
                if self.solo_band_id == Some(band_id) {
                    self.solo_band_id = None;
                } else {
                    if let Some(band) = self.band_by_id_mut(band_id) {
                        band.enabled = true;
                    }
                    self.selected_band_id = band_id;
                    self.solo_band_id = Some(band_id);
                }
                let after = self.solo_band_id.map_or(0.0, f64::from);
                self.pending_events.push(PanelEqTransactionEvent {
                    band_id,
                    field: PanelEqParamField::Solo,
                    before_value: before,
                    after_value: after,
                    gesture_active: false,
                });
                self.revision = self.revision.saturating_add(1);
                true
            }
            InteractiveEqAction::ClearBandSolo => {
                if let Some(prev) = self.solo_band_id.take() {
                    self.pending_events.push(PanelEqTransactionEvent {
                        band_id: prev,
                        field: PanelEqParamField::Solo,
                        before_value: f64::from(prev),
                        after_value: 0.0,
                        gesture_active: false,
                    });
                    self.revision = self.revision.saturating_add(1);
                    return true;
                }
                false
            }
            InteractiveEqAction::CycleBandKind(band_id) => {
                if let Some(band) = self.band_by_id_mut(band_id) {
                    let before = band_kind_index(band.kind) as f64;
                    band.kind = band.kind.next();
                    let after = band_kind_index(band.kind) as f64;
                    self.pending_events.push(PanelEqTransactionEvent {
                        band_id,
                        field: PanelEqParamField::Kind,
                        before_value: before,
                        after_value: after,
                        gesture_active: false,
                    });
                    self.revision = self.revision.saturating_add(1);
                    return true;
                }
                false
            }
            InteractiveEqAction::SetBandKind { band_id, kind } => {
                if let Some(band) = self.band_by_id_mut(band_id)
                    && band.kind != kind
                {
                    let before = band_kind_index(band.kind) as f64;
                    band.kind = kind;
                    let after = band_kind_index(kind) as f64;
                    self.pending_events.push(PanelEqTransactionEvent {
                        band_id,
                        field: PanelEqParamField::Kind,
                        before_value: before,
                        after_value: after,
                        gesture_active: false,
                    });
                    self.revision = self.revision.saturating_add(1);
                    return true;
                }
                false
            }
            InteractiveEqAction::SetBandFreqGain {
                band_id,
                frequency_hz,
                gain_db,
            } => self.set_band_freq_gain_internal(band_id, frequency_hz, gain_db, false),
            InteractiveEqAction::AdjustBandQ {
                band_id,
                wheel_steps,
                shift_fine,
            } => self.adjust_band_q_internal(band_id, wheel_steps, shift_fine),
            InteractiveEqAction::ResetBand(band_id) => self.reset_band_internal(band_id),
            InteractiveEqAction::ResetAllBands => {
                let mut changed = false;
                let defaults = self.default_band_qs.clone();
                for band in &mut self.bands {
                    let default_q = defaults
                        .iter()
                        .find(|&&(id, _)| id == band.id)
                        .map_or(PANEL_EQ_DEFAULT_Q, |&(_, q)| q);
                    if band.gain_db.abs() > 1e-6 {
                        let before = band.gain_db;
                        band.gain_db = 0.0;
                        self.pending_events.push(PanelEqTransactionEvent {
                            band_id: band.id,
                            field: PanelEqParamField::GainDb,
                            before_value: before,
                            after_value: 0.0,
                            gesture_active: false,
                        });
                        changed = true;
                    }
                    if (band.q - default_q).abs() > 1e-6 {
                        let before = band.q;
                        band.q = default_q;
                        self.pending_events.push(PanelEqTransactionEvent {
                            band_id: band.id,
                            field: PanelEqParamField::Q,
                            before_value: before,
                            after_value: default_q,
                            gesture_active: false,
                        });
                        changed = true;
                    }
                }
                if self.solo_band_id.take().is_some() {
                    changed = true;
                }
                if changed {
                    self.revision = self.revision.saturating_add(1);
                }
                changed
            }
            InteractiveEqAction::SetSpectrumMode(mode) => {
                if self.spectrum.mode != mode {
                    self.spectrum.mode = mode;
                    self.revision = self.revision.saturating_add(1);
                    return true;
                }
                false
            }
            InteractiveEqAction::CycleSpectrumMode => {
                self.spectrum.mode = self.spectrum.mode.next();
                self.revision = self.revision.saturating_add(1);
                true
            }
            InteractiveEqAction::TogglePeakHold => {
                self.spectrum.show_peak_hold = !self.spectrum.show_peak_hold;
                self.revision = self.revision.saturating_add(1);
                true
            }
            InteractiveEqAction::ResetPeakHold => {
                self.spectrum.reset_peak_hold();
                self.revision = self.revision.saturating_add(1);
                true
            }
            InteractiveEqAction::PointerDown { pos, canvas_size } => {
                if let Some(band_id) = self.hit_test_band(pos, canvas_size) {
                    self.selected_band_id = band_id;
                    self.hovered_band_id = Some(band_id);
                    if let Some(band) = self.band_by_id(band_id).copied() {
                        self.active_drag = Some(PanelEqDragSession {
                            band_id,
                            start_pos: pos,
                            start_freq_hz: band.frequency_hz,
                            start_gain_db: band.gain_db,
                        });
                    }
                    self.revision = self.revision.saturating_add(1);
                    return true;
                }
                false
            }
            InteractiveEqAction::PointerMove {
                pos,
                canvas_size,
                shift_fine,
            } => {
                if !pos.x.is_finite() || !pos.y.is_finite() {
                    return false;
                }
                if let Some(drag) = self.active_drag {
                    let bounds = PanelEqPlotBounds::from_canvas_size(canvas_size);
                    let target_pos = if shift_fine {
                        let scale = (1.0 / PANEL_EQ_SHIFT_FINE_DIVISOR) as f32;
                        Vec2::new(
                            drag.start_pos.x + (pos.x - drag.start_pos.x) * scale,
                            drag.start_pos.y + (pos.y - drag.start_pos.y) * scale,
                        )
                    } else {
                        pos
                    };
                    let target_freq = x_to_freq_hz(target_pos.x, bounds.left, bounds.width);
                    let target_gain = panel_y_to_gain_db(target_pos.y, bounds.top, bounds.height);
                    return self.set_band_freq_gain_internal(
                        drag.band_id,
                        target_freq,
                        target_gain,
                        true,
                    );
                }
                let hit = self.hit_test_band(pos, canvas_size);
                if hit != self.hovered_band_id {
                    self.hovered_band_id = hit;
                    self.revision = self.revision.saturating_add(1);
                    return true;
                }
                false
            }
            InteractiveEqAction::PointerUp => {
                if let Some(drag) = self.active_drag.take() {
                    if let Some(band) = self.band_by_id(drag.band_id).copied() {
                        if (band.frequency_hz - drag.start_freq_hz).abs() > 1e-6 {
                            self.pending_events.push(PanelEqTransactionEvent {
                                band_id: band.id,
                                field: PanelEqParamField::FrequencyHz,
                                before_value: drag.start_freq_hz,
                                after_value: band.frequency_hz,
                                gesture_active: false,
                            });
                        }
                        if band.kind.supports_gain()
                            && (band.gain_db - drag.start_gain_db).abs() > 1e-6
                        {
                            self.pending_events.push(PanelEqTransactionEvent {
                                band_id: band.id,
                                field: PanelEqParamField::GainDb,
                                before_value: drag.start_gain_db,
                                after_value: band.gain_db,
                                gesture_active: false,
                            });
                        }
                    }
                    self.revision = self.revision.saturating_add(1);
                    return true;
                }
                false
            }
            InteractiveEqAction::PointerDoubleClick { pos, canvas_size } => {
                if let Some(band_id) = self.hit_test_band(pos, canvas_size) {
                    self.selected_band_id = band_id;
                    return self.reset_band_internal(band_id);
                }
                false
            }
            InteractiveEqAction::PointerWheel {
                pos,
                canvas_size,
                delta_steps,
                shift_fine,
            } => {
                let target = self
                    .hit_test_band(pos, canvas_size)
                    .or(self.hovered_band_id)
                    .unwrap_or(self.selected_band_id);
                self.selected_band_id = target;
                self.adjust_band_q_internal(target, delta_steps, shift_fine)
            }
            InteractiveEqAction::KeyboardNudge { nudge, shift_fine } => {
                self.apply_keyboard_nudge(nudge, shift_fine)
            }
        }
    }

    fn set_band_freq_gain_internal(
        &mut self,
        band_id: u8,
        frequency_hz: f64,
        gain_db: f64,
        gesture_active: bool,
    ) -> bool {
        let sr = self.sample_rate_hz;
        let next_freq = sanitize_frequency_hz(frequency_hz, sr);
        let next_gain = sanitize_panel_gain_db(gain_db);
        let Some(band) = self.bands.iter_mut().find(|b| b.id == band_id) else {
            return false;
        };
        let mut changed = false;
        if (band.frequency_hz - next_freq).abs() > 1e-6 {
            let before = band.frequency_hz;
            band.frequency_hz = next_freq;
            self.pending_events.push(PanelEqTransactionEvent {
                band_id,
                field: PanelEqParamField::FrequencyHz,
                before_value: before,
                after_value: next_freq,
                gesture_active,
            });
            changed = true;
        }
        if band.kind.supports_gain() && (band.gain_db - next_gain).abs() > 1e-6 {
            let before = band.gain_db;
            band.gain_db = next_gain;
            self.pending_events.push(PanelEqTransactionEvent {
                band_id,
                field: PanelEqParamField::GainDb,
                before_value: before,
                after_value: next_gain,
                gesture_active,
            });
            changed = true;
        }
        if changed {
            self.revision = self.revision.saturating_add(1);
        }
        changed
    }

    fn adjust_band_q_internal(&mut self, band_id: u8, wheel_steps: f64, shift_fine: bool) -> bool {
        if !wheel_steps.is_finite() || wheel_steps.abs() < 1e-6 {
            return false;
        }
        let Some(band) = self.band_by_id_mut(band_id) else {
            return false;
        };
        let step_log = if shift_fine {
            PANEL_EQ_WHEEL_LOG_Q_STEP / PANEL_EQ_SHIFT_FINE_DIVISOR
        } else {
            PANEL_EQ_WHEEL_LOG_Q_STEP
        };
        let delta = wheel_steps.clamp(-32.0, 32.0) * step_log;
        let next_q = sanitize_q(band.q * delta.exp()).clamp(EQ_MIN_Q, EQ_MAX_Q);
        if (band.q - next_q).abs() <= 1e-6 {
            return false;
        }
        let before = band.q;
        band.q = next_q;
        self.pending_events.push(PanelEqTransactionEvent {
            band_id,
            field: PanelEqParamField::Q,
            before_value: before,
            after_value: next_q,
            gesture_active: false,
        });
        self.revision = self.revision.saturating_add(1);
        true
    }

    fn reset_band_internal(&mut self, band_id: u8) -> bool {
        let default_q = self.default_q_for_band(band_id);
        let Some(band) = self.bands.iter_mut().find(|b| b.id == band_id) else {
            return false;
        };
        let mut changed = false;
        if band.gain_db.abs() > 1e-6 {
            let before = band.gain_db;
            band.gain_db = 0.0;
            self.pending_events.push(PanelEqTransactionEvent {
                band_id,
                field: PanelEqParamField::GainDb,
                before_value: before,
                after_value: 0.0,
                gesture_active: false,
            });
            changed = true;
        }
        if (band.q - default_q).abs() > 1e-6 {
            let before = band.q;
            band.q = default_q;
            self.pending_events.push(PanelEqTransactionEvent {
                band_id,
                field: PanelEqParamField::Q,
                before_value: before,
                after_value: default_q,
                gesture_active: false,
            });
            changed = true;
        }
        if changed {
            self.revision = self.revision.saturating_add(1);
        }
        changed
    }

    fn apply_keyboard_nudge(&mut self, nudge: PanelEqKeyboardNudge, shift_fine: bool) -> bool {
        if self.bands.is_empty() {
            return false;
        }
        match nudge {
            PanelEqKeyboardNudge::SelectPrevBand => {
                let idx = self
                    .bands
                    .iter()
                    .position(|b| b.id == self.selected_band_id)
                    .unwrap_or(0);
                let prev = if idx == 0 {
                    self.bands.len() - 1
                } else {
                    idx - 1
                };
                self.selected_band_id = self.bands[prev].id;
                self.revision = self.revision.saturating_add(1);
                true
            }
            PanelEqKeyboardNudge::SelectNextBand => {
                let idx = self
                    .bands
                    .iter()
                    .position(|b| b.id == self.selected_band_id)
                    .unwrap_or(0);
                let next = (idx + 1) % self.bands.len();
                self.selected_band_id = self.bands[next].id;
                self.revision = self.revision.saturating_add(1);
                true
            }
            PanelEqKeyboardNudge::ToggleBypass => {
                self.apply_action(InteractiveEqAction::ToggleBandBypass(self.selected_band_id))
            }
            PanelEqKeyboardNudge::ToggleSolo => {
                self.apply_action(InteractiveEqAction::ToggleBandSolo(self.selected_band_id))
            }
            PanelEqKeyboardNudge::ResetBand => self.reset_band_internal(self.selected_band_id),
            PanelEqKeyboardNudge::QDown => {
                self.adjust_band_q_internal(self.selected_band_id, -1.0, shift_fine)
            }
            PanelEqKeyboardNudge::QUp => {
                self.adjust_band_q_internal(self.selected_band_id, 1.0, shift_fine)
            }
            PanelEqKeyboardNudge::FreqDown | PanelEqKeyboardNudge::FreqUp => {
                let Some(band) = self.selected_band().copied() else {
                    return false;
                };
                let log_step = if shift_fine { 0.008_f64 } else { 0.08_f64 };
                let ratio = log_step.exp();
                let target_freq = if matches!(nudge, PanelEqKeyboardNudge::FreqUp) {
                    band.frequency_hz * ratio
                } else {
                    band.frequency_hz / ratio
                };
                self.set_band_freq_gain_internal(band.id, target_freq, band.gain_db, false)
            }
            PanelEqKeyboardNudge::GainDown | PanelEqKeyboardNudge::GainUp => {
                let Some(band) = self.selected_band().copied() else {
                    return false;
                };
                let step = if shift_fine { 0.1_f64 } else { 1.0_f64 };
                let target_gain = if matches!(nudge, PanelEqKeyboardNudge::GainUp) {
                    band.gain_db + step
                } else {
                    band.gain_db - step
                };
                self.set_band_freq_gain_internal(band.id, band.frequency_hz, target_gain, false)
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct InteractiveEqViewProps {
    pub theme: ThemeKind,
    pub canvas_size: Vec2,
    pub scale_factor: f32,
}

fn band_kind_index(kind: EqBandKind) -> usize {
    match kind {
        EqBandKind::HighPass => 0,
        EqBandKind::LowShelf => 1,
        EqBandKind::Peak => 2,
        EqBandKind::HighShelf => 3,
        EqBandKind::LowPass => 4,
    }
}

fn panel_band_color(band_id: u8, dark: bool) -> Draw2dColor {
    match (band_id.saturating_sub(1) % 6, dark) {
        (0, true) => Draw2dColor::Rgba([244, 114, 182, 245]),
        (0, false) => Draw2dColor::Rgba([219, 39, 119, 245]),
        (1, true) => Draw2dColor::Rgba([251, 146, 60, 245]),
        (1, false) => Draw2dColor::Rgba([234, 88, 12, 245]),
        (2, true) => Draw2dColor::Rgba([56, 189, 248, 250]),
        (2, false) => Draw2dColor::Rgba([2, 132, 199, 250]),
        (3, true) => Draw2dColor::Rgba([74, 222, 128, 245]),
        (3, false) => Draw2dColor::Rgba([22, 163, 74, 245]),
        (4, true) => Draw2dColor::Rgba([167, 139, 250, 245]),
        (4, false) => Draw2dColor::Rgba([124, 58, 237, 245]),
        (_, true) => Draw2dColor::Rgba([250, 204, 21, 245]),
        (_, false) => Draw2dColor::Rgba([202, 138, 4, 245]),
    }
}

#[derive(Clone, Copy)]
struct SpectrumLayerStyle {
    fill_color: Draw2dColor,
    stroke_color: Draw2dColor,
    peak_color: Draw2dColor,
    fill_opacity: f32,
}

fn push_spectrum_layer(
    bins: &[f32; PANEL_SPECTRUM_BAND_COUNT],
    peak_bins: Option<&[f32; PANEL_SPECTRUM_BAND_COUNT]>,
    bounds: PanelEqPlotBounds,
    style: SpectrumLayerStyle,
    cmds: &mut Vec<Draw2dCommand>,
) {
    let bottom_y = bounds.top + bounds.height;
    let bar_w = (bounds.width / PANEL_SPECTRUM_BAND_COUNT as f32).max(1.5);
    let mut contour = Vec::with_capacity(PANEL_SPECTRUM_BAND_COUNT);
    let mut peak_pts = Vec::with_capacity(PANEL_SPECTRUM_BAND_COUNT);

    for (idx, &raw_db) in bins.iter().enumerate() {
        let freq = log_band_center_freq_hz(idx);
        let x = freq_hz_to_x(freq, bounds.left, bounds.width);
        let db = sanitize_spectrum_db(raw_db);
        let norm = ((db - PANEL_SPECTRUM_FLOOR_DB)
            / (PANEL_SPECTRUM_CEILING_DB - PANEL_SPECTRUM_FLOOR_DB))
            .clamp(0.0, 1.0);
        let bar_h = norm * bounds.height;
        let y = bottom_y - bar_h;
        contour.push(Vec2::new(x, y));

        if bar_h > 0.5 {
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new((x - bar_w * 0.5).max(bounds.left), y, bar_w, bar_h),
                fill: style.fill_color,
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: style.fill_opacity,
            });
        }

        if let Some(peaks) = peak_bins {
            let p_db = sanitize_spectrum_db(peaks[idx]);
            let p_norm = ((p_db - PANEL_SPECTRUM_FLOOR_DB)
                / (PANEL_SPECTRUM_CEILING_DB - PANEL_SPECTRUM_FLOOR_DB))
                .clamp(0.0, 1.0);
            let py = bottom_y - p_norm * bounds.height;
            peak_pts.push(Vec2::new(x, py));
        }
    }

    cmds.push(Draw2dCommand::Polyline {
        points: contour,
        color: style.stroke_color,
        width: 1.35,
        closed: false,
        opacity: 0.86,
    });

    if !peak_pts.is_empty() {
        cmds.push(Draw2dCommand::Polyline {
            points: peak_pts,
            color: style.peak_color,
            width: 1.0,
            closed: false,
            opacity: 0.72,
        });
    }
}

pub fn build_interactive_eq_canvas_commands(
    state: &InteractiveEqState,
    props: InteractiveEqViewProps,
) -> Vec<Draw2dCommand> {
    let w = if props.canvas_size.x.is_finite() {
        props.canvas_size.x.max(240.0)
    } else {
        520.0
    };
    let h = if props.canvas_size.y.is_finite() {
        props.canvas_size.y.max(150.0)
    } else {
        240.0
    };
    let bounds = PanelEqPlotBounds::from_canvas_size(Vec2::new(w, h));
    let dark = is_dark_theme(props.theme);

    let bg = if dark {
        Draw2dColor::Rgba([14, 18, 26, 255])
    } else {
        Draw2dColor::Rgba([247, 249, 252, 255])
    };
    let border = if dark {
        Draw2dColor::Rgba([46, 56, 74, 255])
    } else {
        Draw2dColor::Rgba([204, 212, 224, 255])
    };
    let grid = if dark {
        Draw2dColor::Rgba([36, 44, 60, 255])
    } else {
        Draw2dColor::Rgba([218, 224, 235, 255])
    };
    let zero_axis = if dark {
        Draw2dColor::Rgba([92, 108, 136, 255])
    } else {
        Draw2dColor::Rgba([142, 154, 174, 255])
    };
    let label_color = if dark {
        Draw2dColor::Rgba([170, 182, 204, 255])
    } else {
        Draw2dColor::Rgba([72, 84, 104, 255])
    };
    let composite_color = if dark {
        Draw2dColor::Rgba([242, 248, 255, 255])
    } else {
        Draw2dColor::Rgba([15, 23, 42, 255])
    };
    let solo_ring_color = if dark {
        Draw2dColor::Rgba([250, 204, 21, 250])
    } else {
        Draw2dColor::Rgba([202, 138, 4, 250])
    };

    let pre_fill = if dark {
        Draw2dColor::Rgba([148, 163, 184, 40])
    } else {
        Draw2dColor::Rgba([100, 116, 139, 34])
    };
    let pre_stroke = if dark {
        Draw2dColor::Rgba([148, 163, 184, 155])
    } else {
        Draw2dColor::Rgba([71, 85, 105, 145])
    };
    let post_fill = if dark {
        Draw2dColor::Rgba([56, 189, 248, 52])
    } else {
        Draw2dColor::Rgba([14, 116, 144, 42])
    };
    let post_stroke = if dark {
        Draw2dColor::Rgba([125, 211, 252, 210])
    } else {
        Draw2dColor::Rgba([2, 132, 199, 195])
    };
    let peak_stroke = if dark {
        Draw2dColor::Rgba([251, 146, 60, 190])
    } else {
        Draw2dColor::Rgba([234, 88, 12, 180])
    };

    let mut cmds = Vec::with_capacity(384);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [6.0; 4],
        fill: bg,
        stroke: border,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    if state.spectrum.mode.shows_pre() {
        let peak_opt =
            if state.spectrum.show_peak_hold && state.spectrum.mode == SpectrumOverlayMode::PreEq {
                Some(&state.spectrum.pre_eq.peak_hold_db)
            } else {
                None
            };
        push_spectrum_layer(
            &state.spectrum.pre_eq.smoothed_db,
            peak_opt,
            bounds,
            SpectrumLayerStyle {
                fill_color: pre_fill,
                stroke_color: pre_stroke,
                peak_color: peak_stroke,
                fill_opacity: if state.spectrum.mode == SpectrumOverlayMode::DualCompare {
                    0.55
                } else {
                    0.76
                },
            },
            &mut cmds,
        );
    }

    if state.spectrum.mode.shows_post() {
        let peak_opt = if state.spectrum.show_peak_hold {
            Some(&state.spectrum.post_eq.peak_hold_db)
        } else {
            None
        };
        push_spectrum_layer(
            &state.spectrum.post_eq.smoothed_db,
            peak_opt,
            bounds,
            SpectrumLayerStyle {
                fill_color: post_fill,
                stroke_color: post_stroke,
                peak_color: peak_stroke,
                fill_opacity: 0.78,
            },
            &mut cmds,
        );
    }

    for gain_db in PANEL_EQ_GRID_GAINS_DB {
        let y = panel_gain_db_to_y(gain_db, bounds.top, bounds.height);
        let is_zero = gain_db.abs() < 0.01;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(bounds.left, y),
            end: Vec2::new(bounds.left + bounds.width, y),
            color: if is_zero { zero_axis } else { grid },
            width: if is_zero { 1.3 } else { 1.0 },
            opacity: if is_zero { 0.9 } else { 0.62 },
        });
        let label = if is_zero {
            "0 dB".to_string()
        } else if gain_db > 0.0 {
            format!("+{gain_db:.0}")
        } else {
            format!("{gain_db:.0}")
        };
        cmds.push(
            Draw2dCommand::text(
                Rect::new(4.0, (y - 6.0).max(2.0), 36.0, 12.0),
                label,
                9.0,
                label_color,
            )
            .with_opacity(0.85),
        );
    }

    for freq_hz in PANEL_EQ_GRID_FREQS_HZ {
        let x = freq_hz_to_x(freq_hz, bounds.left, bounds.width);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, bounds.top),
            end: Vec2::new(x, bounds.top + bounds.height),
            color: grid,
            width: 1.0,
            opacity: 0.62,
        });
        let label = if freq_hz >= 1_000.0 {
            format!("{:.0}k", freq_hz / 1_000.0)
        } else {
            format!("{freq_hz:.0}")
        };
        cmds.push(
            Draw2dCommand::text(
                Rect::new(
                    (x - 14.0).max(bounds.left - 8.0),
                    bounds.top + bounds.height + 4.0,
                    28.0,
                    14.0,
                ),
                label,
                9.0,
                label_color,
            )
            .with_opacity(0.82),
        );
    }

    let zero_y = panel_gain_db_to_y(0.0, bounds.top, bounds.height);
    let sample_count = 72_usize;
    let slice_w = (bounds.width / (sample_count - 1) as f32).max(1.5);
    for &band in &state.bands {
        if !band.enabled {
            continue;
        }
        let audible = state.is_band_audible(band.id);
        let accent = panel_band_color(band.id, dark);
        let is_selected = band.id == state.selected_band_id;
        let is_solo = state.solo_band_id == Some(band.id);
        let samples = sample_panel_band_curve(band, sample_count, state.sample_rate_hz);
        let fill_opacity = if is_solo {
            0.30
        } else if !audible {
            0.04
        } else if is_selected {
            0.22
        } else {
            0.10
        };
        let mut pts = Vec::with_capacity(samples.len());
        for (freq, db) in samples {
            let x = freq_hz_to_x(freq, bounds.left, bounds.width);
            let y = panel_gain_db_to_y(db, bounds.top, bounds.height);
            pts.push(Vec2::new(x, y));
            let top = y.min(zero_y);
            let bar_h = (y - zero_y).abs();
            if bar_h > 0.75 {
                cmds.push(Draw2dCommand::Rect {
                    rect: Rect::new((x - slice_w * 0.5).max(bounds.left), top, slice_w, bar_h),
                    fill: accent,
                    stroke: Draw2dColor::Token(Token::NONE),
                    stroke_width: 0.0,
                    opacity: fill_opacity,
                });
            }
        }
        cmds.push(Draw2dCommand::Polyline {
            points: pts,
            color: accent,
            width: if is_solo || is_selected { 1.7 } else { 1.0 },
            closed: false,
            opacity: if !audible {
                0.22
            } else if is_solo || is_selected {
                0.90
            } else {
                0.50
            },
        });
    }

    let composite_samples =
        sample_panel_composite_curve(&state.bands, state.solo_band_id, 128, state.sample_rate_hz);
    let composite_pts: Vec<Vec2> = composite_samples
        .into_iter()
        .map(|(freq, db)| {
            Vec2::new(
                freq_hz_to_x(freq, bounds.left, bounds.width),
                panel_gain_db_to_y(db, bounds.top, bounds.height),
            )
        })
        .collect();
    cmds.push(Draw2dCommand::Polyline {
        points: composite_pts,
        color: composite_color,
        width: 2.4,
        closed: false,
        opacity: 0.98,
    });

    for &band in &state.bands {
        let center = state.band_handle_position(band, bounds);
        let is_selected = band.id == state.selected_band_id;
        let is_hovered = state.hovered_band_id == Some(band.id);
        let is_solo = state.solo_band_id == Some(band.id);
        let audible = state.is_band_audible(band.id);
        let accent = if band.enabled {
            panel_band_color(band.id, dark)
        } else {
            Draw2dColor::Rgba([128, 136, 150, 200])
        };

        if is_solo {
            cmds.push(Draw2dCommand::Circle {
                center,
                radius: 13.5,
                fill: Draw2dColor::Token(Token::NONE),
                stroke: solo_ring_color,
                stroke_width: 2.0,
                opacity: 0.95,
            });
        } else if is_selected || is_hovered {
            cmds.push(Draw2dCommand::Circle {
                center,
                radius: if is_selected { 11.5 } else { 9.5 },
                fill: accent,
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: if is_selected { 0.25 } else { 0.16 },
            });
        }

        cmds.push(Draw2dCommand::Circle {
            center,
            radius: if is_selected { 7.0 } else { 5.5 },
            fill: if band.enabled { accent } else { bg },
            stroke: if is_solo {
                solo_ring_color
            } else if is_selected {
                composite_color
            } else {
                accent
            },
            stroke_width: if is_selected || is_solo { 2.0 } else { 1.4 },
            opacity: if audible || !band.enabled { 0.98 } else { 0.45 },
        });

        cmds.push(
            Draw2dCommand::text(
                Rect::new(center.x - 5.0, center.y - 6.0, 12.0, 12.0),
                band.id.to_string(),
                9.0,
                if band.enabled {
                    Draw2dColor::Rgba([12, 16, 24, 255])
                } else {
                    label_color
                },
            )
            .with_opacity(0.95),
        );
    }

    cmds
}

pub fn build_interactive_eq_panel(
    state: &InteractiveEqState,
    props: InteractiveEqViewProps,
    view: &mut ViewBuilder<'_>,
) {
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
        .gap(6.0);
    view.container(KEY_EQ_DYN_EQ_ROOT, root_desc, |panel| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        panel.container(ui_key!("daw_m9_eq_dyn_eq_header"), header_desc, |row| {
            row.text(
                ui_key!("daw_m9_eq_dyn_eq_title"),
                COPY_EQ_TITLE,
                TextStyle::sized(13.0),
            );

            let mode_text = format!(
                "{COPY_EQ_SPECTRUM_MODE_PREFIX}：{}",
                state.spectrum.mode.label()
            );
            let mode_btn = ButtonDesc::new(Rect::ZERO, mode_text.clone())
                .with_variant(if state.spectrum.mode != SpectrumOverlayMode::Off {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(mode_text);
            row.button_action(
                KEY_EQ_DYN_SPECTRUM_MODE_BTN,
                mode_btn,
                InteractiveEqAction::CycleSpectrumMode,
            );

            let peak_label = if state.spectrum.show_peak_hold {
                COPY_EQ_PEAK_HOLD_ON
            } else {
                COPY_EQ_PEAK_HOLD_OFF
            };
            let peak_btn = ButtonDesc::new(Rect::ZERO, peak_label)
                .with_variant(if state.spectrum.show_peak_hold {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(peak_label);
            row.button_action(
                KEY_EQ_DYN_PEAK_HOLD_BTN,
                peak_btn,
                InteractiveEqAction::TogglePeakHold,
            );

            let reset_peak_btn = ButtonDesc::new(Rect::ZERO, COPY_EQ_RESET_PEAK_HOLD)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_EQ_RESET_PEAK_HOLD);
            row.button_action(
                KEY_EQ_DYN_RESET_PEAK_BTN,
                reset_peak_btn,
                InteractiveEqAction::ResetPeakHold,
            );

            let reset_all_btn = ButtonDesc::new(Rect::ZERO, COPY_EQ_RESET_ALL)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_EQ_RESET_ALL);
            row.button_action(
                KEY_EQ_DYN_RESET_ALL_BTN,
                reset_all_btn,
                InteractiveEqAction::ResetAllBands,
            );
        });

        let cmds = build_interactive_eq_canvas_commands(state, props);
        let canvas_w = props.canvas_size.x.max(240.0);
        let canvas_h = props.canvas_size.y.max(150.0);
        panel.canvas_draw_list(
            KEY_EQ_DYN_EQ_CANVAS,
            Some(Vec2::new(canvas_w, canvas_h)),
            cmds,
        );
        panel.declare_semantic(KEY_EQ_DYN_EQ_CANVAS, Role::Canvas, COPY_EQ_ACC_CANVAS);

        let bar_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill(Token::SURFACE_SUNKEN.raw())
            .padding(Edges::ltrb(8.0, 5.0, 8.0, 5.0))
            .gap(6.0);
        panel.container(KEY_EQ_DYN_EQ_TOOLBAR, bar_desc, |bar| {
            for &band in &state.bands {
                let selected = band.id == state.selected_band_id;
                let btn = ButtonDesc::new(Rect::ZERO, format!("{COPY_EQ_BAND_PREFIX} {}", band.id))
                    .with_variant(if selected {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(format!("选择{COPY_EQ_BAND_PREFIX} {}", band.id));
                bar.button_action(
                    ui_key!("daw_m9_eq_dyn_band_btn") ^ u64::from(band.id),
                    btn,
                    InteractiveEqAction::SelectBand(band.id),
                );
            }

            if let Some(band) = state.selected_band().copied() {
                let kind_text = eq_panel_band_kind_label(band.kind);
                let kind_btn =
                    ButtonDesc::new(Rect::ZERO, format!("{COPY_EQ_LABEL_TYPE}：{kind_text}"))
                        .with_variant(ButtonVariant::Subtle)
                        .compact()
                        .with_accessible_name(format!(
                            "切换{COPY_EQ_LABEL_TYPE}，当前为{kind_text}"
                        ));
                bar.button_action(
                    ui_key!("daw_m9_eq_dyn_kind_btn"),
                    kind_btn,
                    InteractiveEqAction::CycleBandKind(band.id),
                );

                bar.badge(
                    ui_key!("daw_m9_eq_dyn_freq_badge"),
                    BadgeDesc::label(format!(
                        "{COPY_EQ_LABEL_FREQ} {}",
                        format_panel_freq_label(band.frequency_hz)
                    )),
                );
                bar.badge(
                    ui_key!("daw_m9_eq_dyn_gain_badge"),
                    BadgeDesc::label(format!(
                        "{COPY_EQ_LABEL_GAIN} {}",
                        format_panel_gain_label(band.gain_db)
                    )),
                );
                bar.badge(
                    ui_key!("daw_m9_eq_dyn_q_badge"),
                    BadgeDesc::label(format!(
                        "{COPY_EQ_LABEL_Q} {}",
                        format_panel_q_label(band.q)
                    )),
                );

                let is_solo = state.solo_band_id == Some(band.id);
                let solo_label = if is_solo {
                    COPY_EQ_BAND_SOLO_ACTIVE
                } else {
                    COPY_EQ_BAND_SOLO
                };
                let solo_btn = ButtonDesc::new(Rect::ZERO, solo_label)
                    .with_variant(if is_solo {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(format!(
                        "切换{COPY_EQ_BAND_PREFIX} {} 独奏状态",
                        band.id
                    ));
                bar.button_action(
                    KEY_EQ_DYN_BAND_SOLO_BTN,
                    solo_btn,
                    InteractiveEqAction::ToggleBandSolo(band.id),
                );

                let bypass_label = if band.enabled {
                    COPY_EQ_BAND_ACTIVE
                } else {
                    COPY_EQ_BAND_BYPASSED
                };
                let bypass_btn = ButtonDesc::new(Rect::ZERO, bypass_label)
                    .with_variant(if band.enabled {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(format!(
                        "切换{COPY_EQ_BAND_PREFIX} {} 旁通状态",
                        band.id
                    ));
                bar.button_action(
                    KEY_EQ_DYN_BAND_BYPASS_BTN,
                    bypass_btn,
                    InteractiveEqAction::ToggleBandBypass(band.id),
                );

                let reset_btn = ButtonDesc::new(Rect::ZERO, COPY_EQ_RESET_BAND)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(format!(
                        "复位{COPY_EQ_BAND_PREFIX} {} 增益与带宽",
                        band.id
                    ));
                bar.button_action(
                    KEY_EQ_DYN_BAND_RESET_BTN,
                    reset_btn,
                    InteractiveEqAction::ResetBand(band.id),
                );
            }

            if state.solo_band_id.is_some() {
                let clear_solo_btn = ButtonDesc::new(Rect::ZERO, COPY_EQ_CLEAR_SOLO)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(COPY_EQ_CLEAR_SOLO);
                bar.button_action(
                    ui_key!("daw_m9_eq_dyn_clear_solo_btn"),
                    clear_solo_btn,
                    InteractiveEqAction::ClearBandSolo,
                );
            }
        });
        panel.declare_semantic(KEY_EQ_DYN_EQ_TOOLBAR, Role::Group, COPY_EQ_ACC_TOOLBAR);

        let legend_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(10.0);
        panel.container(ui_key!("daw_m9_eq_dyn_eq_legend"), legend_desc, |row| {
            row.text(
                ui_key!("daw_m9_eq_dyn_legend_pre"),
                COPY_EQ_LEGEND_PRE,
                TextStyle::sized(10.5),
            );
            row.text(
                ui_key!("daw_m9_eq_dyn_legend_post"),
                COPY_EQ_LEGEND_POST,
                TextStyle::sized(10.5),
            );
            row.text(
                ui_key!("daw_m9_eq_dyn_legend_peak"),
                COPY_EQ_LEGEND_PEAK,
                TextStyle::sized(10.5),
            );
            row.text(
                ui_key!("daw_m9_eq_dyn_legend_resp"),
                COPY_EQ_LEGEND_RESPONSE,
                TextStyle::sized(10.5),
            );
            row.text(
                ui_key!("daw_m9_eq_dyn_hint"),
                COPY_EQ_INTERACTION_HINT,
                TextStyle::sized(10.5),
            );
        });
    });
}
