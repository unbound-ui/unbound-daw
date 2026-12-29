use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle, ui_key,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_daw_dsp::nodes::parametric_eq::ParametricEqParams;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::{ThemeKind, Token};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::dsp_curves::biquad_response::{
    DEFAULT_SAMPLE_RATE_HZ, EQ_MAX_FREQ_HZ, EQ_MAX_GAIN_DB, EQ_MAX_Q, EQ_MIN_FREQ_HZ,
    EQ_MIN_GAIN_DB, EQ_MIN_Q, EqBandKind, EqBandSpec, bands_from_parametric_eq_params,
    freq_hz_to_x, gain_db_to_y, sample_band_curve, sample_composite_curve, sanitize_frequency_hz,
    sanitize_gain_db, sanitize_q, sanitize_sample_rate_hz, x_to_freq_hz, y_to_gain_db,
};
use crate::views::dsp_curves::copy::{
    COPY_EQ_ACC_CANVAS, COPY_EQ_ACC_FLOATING_BAR, COPY_EQ_BAND_BYPASSED, COPY_EQ_BAND_ENABLED,
    COPY_EQ_BAND_KIND_HIGH_PASS, COPY_EQ_BAND_KIND_HIGH_SHELF, COPY_EQ_BAND_KIND_LOW_PASS,
    COPY_EQ_BAND_KIND_LOW_SHELF, COPY_EQ_BAND_KIND_PEAK, COPY_EQ_FINE_TUNE_HINT,
    COPY_EQ_LABEL_BAND, COPY_EQ_LABEL_FREQ, COPY_EQ_LABEL_GAIN, COPY_EQ_LABEL_Q,
    COPY_EQ_LABEL_TYPE, COPY_EQ_RESET_ALL, COPY_EQ_RESET_GAIN, COPY_EQ_SECTION_TITLE,
    COPY_EQ_SPECTRUM_OFF, COPY_EQ_SPECTRUM_ON,
};
use crate::views::dsp_curves::dsp_curve_key;
use crate::views::tracks::is_dark_theme;

pub const KEY_EQ_CURVE_ROOT: u64 = dsp_curve_key("daw_dsp_eq_curve_root");
pub const KEY_EQ_CURVE_CANVAS: u64 = dsp_curve_key("daw_dsp_eq_curve_canvas");
pub const KEY_EQ_FLOATING_BAR: u64 = dsp_curve_key("daw_dsp_eq_floating_bar");
pub const KEY_EQ_SPECTRUM_TOGGLE: u64 = dsp_curve_key("daw_dsp_eq_spectrum_toggle");
pub const KEY_EQ_RESET_ALL_BTN: u64 = dsp_curve_key("daw_dsp_eq_reset_all_btn");

pub const EQ_GRID_FREQS_HZ: [f64; 10] = [
    20.0, 50.0, 100.0, 200.0, 500.0, 1_000.0, 2_000.0, 5_000.0, 10_000.0, 20_000.0,
];
pub const EQ_GRID_GAINS_DB: [f64; 7] = [-18.0, -12.0, -6.0, 0.0, 6.0, 12.0, 18.0];
pub const EQ_HANDLE_HIT_RADIUS_PX: f32 = 14.0;
pub const EQ_FINE_TUNE_SCALE: f64 = 0.2;
pub const EQ_SPECTRUM_FLOOR_DB: f32 = -96.0;
pub const EQ_SPECTRUM_CEILING_DB: f32 = 0.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EqPlotBounds {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
}

impl EqPlotBounds {
    pub fn from_canvas_size(canvas_size: Vec2) -> Self {
        let w = if canvas_size.x.is_finite() {
            canvas_size.x.max(220.0)
        } else {
            480.0
        };
        let h = if canvas_size.y.is_finite() {
            canvas_size.y.max(140.0)
        } else {
            220.0
        };
        let left = 42.0_f32;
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
pub enum EqParamField {
    FrequencyHz,
    GainDb,
    Q,
    Kind,
    Enabled,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EqParamTransactionEvent {
    pub band_id: u8,
    pub field: EqParamField,
    pub before_value: f64,
    pub after_value: f64,
    pub gesture_active: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EqDragSession {
    pub band_id: u8,
    pub start_pos: Vec2,
    pub start_freq_hz: f64,
    pub start_gain_db: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EqKeyboardNudge {
    FreqDown,
    FreqUp,
    GainDown,
    GainUp,
    QDown,
    QUp,
    SelectPrevBand,
    SelectNextBand,
    ToggleBypass,
    ResetGain,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EqCurveAction {
    SelectBand(u8),
    ToggleBand(u8),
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
        fine_tune: bool,
    },
    ResetBandGain(u8),
    ResetAllGains,
    ToggleSpectrumOverlay,
    PointerDown {
        pos: Vec2,
        canvas_size: Vec2,
    },
    PointerMove {
        pos: Vec2,
        canvas_size: Vec2,
        fine_tune: bool,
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
        fine_tune: bool,
    },
    KeyboardNudge {
        nudge: EqKeyboardNudge,
        fine_tune: bool,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct EqCurveState {
    pub bands: Vec<EqBandSpec>,
    pub selected_band_id: u8,
    pub hovered_band_id: Option<u8>,
    pub active_drag: Option<EqDragSession>,
    pub sample_rate_hz: f64,
    pub show_spectrum_overlay: bool,
    pub pending_events: Vec<EqParamTransactionEvent>,
    pub revision: u64,
}

impl Default for EqCurveState {
    fn default() -> Self {
        let mut high_pass = EqBandSpec::new(1, EqBandKind::HighPass, 32.0, 0.0, 0.707);
        high_pass.enabled = false;
        let bands = vec![
            high_pass,
            EqBandSpec::new(2, EqBandKind::LowShelf, 100.0, 0.0, 0.707),
            EqBandSpec::new(3, EqBandKind::Peak, 1_000.0, 0.0, 1.0),
            EqBandSpec::new(4, EqBandKind::Peak, 3_500.0, 0.0, 1.4),
            EqBandSpec::new(5, EqBandKind::HighShelf, 8_000.0, 0.0, 0.707),
        ];
        Self {
            bands,
            selected_band_id: 3,
            hovered_band_id: None,
            active_drag: None,
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            show_spectrum_overlay: true,
            pending_events: Vec::new(),
            revision: 0,
        }
    }
}

impl EqCurveState {
    pub fn from_parametric_eq_params(params: ParametricEqParams, sample_rate_hz: f64) -> Self {
        let sr = sanitize_sample_rate_hz(sample_rate_hz);
        let bands = bands_from_parametric_eq_params(params)
            .into_iter()
            .map(|b| b.sanitized(sr))
            .collect();
        Self {
            bands,
            selected_band_id: 2,
            hovered_band_id: None,
            active_drag: None,
            sample_rate_hz: sr,
            show_spectrum_overlay: true,
            pending_events: Vec::new(),
            revision: 0,
        }
    }

    pub fn selected_band(&self) -> Option<&EqBandSpec> {
        self.bands.iter().find(|b| b.id == self.selected_band_id)
    }

    pub fn band_by_id_mut(&mut self, band_id: u8) -> Option<&mut EqBandSpec> {
        self.bands.iter_mut().find(|b| b.id == band_id)
    }

    pub fn drain_transaction_events(&mut self) -> Vec<EqParamTransactionEvent> {
        std::mem::take(&mut self.pending_events)
    }

    pub fn band_handle_position(&self, band: EqBandSpec, bounds: EqPlotBounds) -> Vec2 {
        let x = freq_hz_to_x(band.frequency_hz, bounds.left, bounds.width);
        let display_gain = if band.kind.supports_gain() {
            band.gain_db
        } else {
            0.0
        };
        let y = gain_db_to_y(display_gain, bounds.top, bounds.height);
        Vec2::new(x, y)
    }

    pub fn hit_test_band(&self, pos: Vec2, canvas_size: Vec2) -> Option<u8> {
        if !pos.x.is_finite() || !pos.y.is_finite() {
            return None;
        }
        let bounds = EqPlotBounds::from_canvas_size(canvas_size);
        let mut best: Option<(u8, f32)> = None;
        for &band in &self.bands {
            let center = self.band_handle_position(band, bounds);
            let dx = pos.x - center.x;
            let dy = pos.y - center.y;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist <= EQ_HANDLE_HIT_RADIUS_PX && best.is_none_or(|(_, d)| dist < d) {
                best = Some((band.id, dist));
            }
        }
        best.map(|(id, _)| id)
    }

    pub fn apply_action(&mut self, action: EqCurveAction) -> bool {
        let sr = sanitize_sample_rate_hz(self.sample_rate_hz);
        self.sample_rate_hz = sr;
        match action {
            EqCurveAction::SelectBand(band_id) => {
                if self.bands.iter().any(|b| b.id == band_id) && self.selected_band_id != band_id {
                    self.selected_band_id = band_id;
                    self.revision = self.revision.saturating_add(1);
                    return true;
                }
                false
            }
            EqCurveAction::ToggleBand(band_id) => {
                if let Some(band) = self.band_by_id_mut(band_id) {
                    let before = if band.enabled { 1.0 } else { 0.0 };
                    band.enabled = !band.enabled;
                    let after = if band.enabled { 1.0 } else { 0.0 };
                    self.pending_events.push(EqParamTransactionEvent {
                        band_id,
                        field: EqParamField::Enabled,
                        before_value: before,
                        after_value: after,
                        gesture_active: false,
                    });
                    self.revision = self.revision.saturating_add(1);
                    return true;
                }
                false
            }
            EqCurveAction::CycleBandKind(band_id) => {
                if let Some(band) = self.band_by_id_mut(band_id) {
                    let before = band_kind_index(band.kind) as f64;
                    band.kind = band.kind.next();
                    let after = band_kind_index(band.kind) as f64;
                    self.pending_events.push(EqParamTransactionEvent {
                        band_id,
                        field: EqParamField::Kind,
                        before_value: before,
                        after_value: after,
                        gesture_active: false,
                    });
                    self.revision = self.revision.saturating_add(1);
                    return true;
                }
                false
            }
            EqCurveAction::SetBandKind { band_id, kind } => {
                if let Some(band) = self.band_by_id_mut(band_id)
                    && band.kind != kind
                {
                    let before = band_kind_index(band.kind) as f64;
                    band.kind = kind;
                    let after = band_kind_index(kind) as f64;
                    self.pending_events.push(EqParamTransactionEvent {
                        band_id,
                        field: EqParamField::Kind,
                        before_value: before,
                        after_value: after,
                        gesture_active: false,
                    });
                    self.revision = self.revision.saturating_add(1);
                    return true;
                }
                false
            }
            EqCurveAction::SetBandFreqGain {
                band_id,
                frequency_hz,
                gain_db,
            } => self.set_band_freq_gain_internal(band_id, frequency_hz, gain_db, false),
            EqCurveAction::AdjustBandQ {
                band_id,
                wheel_steps,
                fine_tune,
            } => self.adjust_band_q_internal(band_id, wheel_steps, fine_tune),
            EqCurveAction::ResetBandGain(band_id) => self.reset_band_gain_internal(band_id),
            EqCurveAction::ResetAllGains => {
                let mut changed = false;
                for band in &mut self.bands {
                    if band.gain_db.abs() > 1e-6 {
                        let before = band.gain_db;
                        band.gain_db = 0.0;
                        self.pending_events.push(EqParamTransactionEvent {
                            band_id: band.id,
                            field: EqParamField::GainDb,
                            before_value: before,
                            after_value: 0.0,
                            gesture_active: false,
                        });
                        changed = true;
                    }
                }
                if changed {
                    self.revision = self.revision.saturating_add(1);
                }
                changed
            }
            EqCurveAction::ToggleSpectrumOverlay => {
                self.show_spectrum_overlay = !self.show_spectrum_overlay;
                self.revision = self.revision.saturating_add(1);
                true
            }
            EqCurveAction::PointerDown { pos, canvas_size } => {
                if let Some(band_id) = self.hit_test_band(pos, canvas_size) {
                    self.selected_band_id = band_id;
                    self.hovered_band_id = Some(band_id);
                    if let Some(band) = self.bands.iter().find(|b| b.id == band_id).copied() {
                        self.active_drag = Some(EqDragSession {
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
            EqCurveAction::PointerMove {
                pos,
                canvas_size,
                fine_tune,
            } => {
                if !pos.x.is_finite() || !pos.y.is_finite() {
                    return false;
                }
                if let Some(drag) = self.active_drag {
                    let bounds = EqPlotBounds::from_canvas_size(canvas_size);
                    let target_pos = if fine_tune {
                        Vec2::new(
                            drag.start_pos.x
                                + (pos.x - drag.start_pos.x) * EQ_FINE_TUNE_SCALE as f32,
                            drag.start_pos.y
                                + (pos.y - drag.start_pos.y) * EQ_FINE_TUNE_SCALE as f32,
                        )
                    } else {
                        pos
                    };
                    let target_freq = x_to_freq_hz(target_pos.x, bounds.left, bounds.width);
                    let target_gain = y_to_gain_db(target_pos.y, bounds.top, bounds.height);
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
            EqCurveAction::PointerUp => {
                if let Some(drag) = self.active_drag.take() {
                    if let Some(band) = self.bands.iter().find(|b| b.id == drag.band_id).copied() {
                        if (band.frequency_hz - drag.start_freq_hz).abs() > 1e-6 {
                            self.pending_events.push(EqParamTransactionEvent {
                                band_id: band.id,
                                field: EqParamField::FrequencyHz,
                                before_value: drag.start_freq_hz,
                                after_value: band.frequency_hz,
                                gesture_active: false,
                            });
                        }
                        if band.kind.supports_gain()
                            && (band.gain_db - drag.start_gain_db).abs() > 1e-6
                        {
                            self.pending_events.push(EqParamTransactionEvent {
                                band_id: band.id,
                                field: EqParamField::GainDb,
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
            EqCurveAction::PointerDoubleClick { pos, canvas_size } => {
                if let Some(band_id) = self.hit_test_band(pos, canvas_size) {
                    self.selected_band_id = band_id;
                    return self.reset_band_gain_internal(band_id);
                }
                false
            }
            EqCurveAction::PointerWheel {
                pos,
                canvas_size,
                delta_steps,
                fine_tune,
            } => {
                let target = self
                    .hit_test_band(pos, canvas_size)
                    .or(self.hovered_band_id)
                    .unwrap_or(self.selected_band_id);
                self.selected_band_id = target;
                self.adjust_band_q_internal(target, delta_steps, fine_tune)
            }
            EqCurveAction::KeyboardNudge { nudge, fine_tune } => {
                self.apply_keyboard_nudge(nudge, fine_tune)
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
        let next_gain = sanitize_gain_db(gain_db);
        let Some(band) = self.bands.iter_mut().find(|b| b.id == band_id) else {
            return false;
        };
        let mut changed = false;
        if (band.frequency_hz - next_freq).abs() > 1e-6 {
            let before = band.frequency_hz;
            band.frequency_hz = next_freq;
            self.pending_events.push(EqParamTransactionEvent {
                band_id,
                field: EqParamField::FrequencyHz,
                before_value: before,
                after_value: next_freq,
                gesture_active,
            });
            changed = true;
        }
        if band.kind.supports_gain() && (band.gain_db - next_gain).abs() > 1e-6 {
            let before = band.gain_db;
            band.gain_db = next_gain;
            self.pending_events.push(EqParamTransactionEvent {
                band_id,
                field: EqParamField::GainDb,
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

    fn adjust_band_q_internal(&mut self, band_id: u8, wheel_steps: f64, fine_tune: bool) -> bool {
        if !wheel_steps.is_finite() || wheel_steps.abs() < 1e-6 {
            return false;
        }
        let Some(band) = self.bands.iter_mut().find(|b| b.id == band_id) else {
            return false;
        };
        let factor_per_step = if fine_tune { 1.03_f64 } else { 1.15_f64 };
        let scaled = band.q * factor_per_step.powf(wheel_steps.clamp(-32.0, 32.0));
        let next_q = sanitize_q(scaled);
        if (band.q - next_q).abs() <= 1e-6 {
            return false;
        }
        let before = band.q;
        band.q = next_q;
        self.pending_events.push(EqParamTransactionEvent {
            band_id,
            field: EqParamField::Q,
            before_value: before,
            after_value: next_q,
            gesture_active: false,
        });
        self.revision = self.revision.saturating_add(1);
        true
    }

    fn reset_band_gain_internal(&mut self, band_id: u8) -> bool {
        let Some(band) = self.bands.iter_mut().find(|b| b.id == band_id) else {
            return false;
        };
        if band.gain_db.abs() <= 1e-6 {
            return false;
        }
        let before = band.gain_db;
        band.gain_db = 0.0;
        self.pending_events.push(EqParamTransactionEvent {
            band_id,
            field: EqParamField::GainDb,
            before_value: before,
            after_value: 0.0,
            gesture_active: false,
        });
        self.revision = self.revision.saturating_add(1);
        true
    }

    fn apply_keyboard_nudge(&mut self, nudge: EqKeyboardNudge, fine_tune: bool) -> bool {
        if self.bands.is_empty() {
            return false;
        }
        match nudge {
            EqKeyboardNudge::SelectPrevBand => {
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
            EqKeyboardNudge::SelectNextBand => {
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
            EqKeyboardNudge::ToggleBypass => {
                self.apply_action(EqCurveAction::ToggleBand(self.selected_band_id))
            }
            EqKeyboardNudge::ResetGain => self.reset_band_gain_internal(self.selected_band_id),
            EqKeyboardNudge::QDown => {
                self.adjust_band_q_internal(self.selected_band_id, -1.0, fine_tune)
            }
            EqKeyboardNudge::QUp => {
                self.adjust_band_q_internal(self.selected_band_id, 1.0, fine_tune)
            }
            EqKeyboardNudge::FreqDown | EqKeyboardNudge::FreqUp => {
                let Some(band) = self.selected_band().copied() else {
                    return false;
                };
                let ratio = if fine_tune { 1.015_f64 } else { 1.08_f64 };
                let target_freq = if matches!(nudge, EqKeyboardNudge::FreqUp) {
                    band.frequency_hz * ratio
                } else {
                    band.frequency_hz / ratio
                };
                self.set_band_freq_gain_internal(band.id, target_freq, band.gain_db, false)
            }
            EqKeyboardNudge::GainDown | EqKeyboardNudge::GainUp => {
                let Some(band) = self.selected_band().copied() else {
                    return false;
                };
                let step = if fine_tune { 0.1_f64 } else { 0.5_f64 };
                let target_gain = if matches!(nudge, EqKeyboardNudge::GainUp) {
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
pub struct EqCurveViewProps<'a> {
    pub spectrum_bins_db: Option<&'a [f32]>,
    pub theme: ThemeKind,
    pub canvas_size: Vec2,
    pub scale_factor: f32,
}

pub fn eq_band_kind_label(kind: EqBandKind) -> &'static str {
    match kind {
        EqBandKind::HighPass => COPY_EQ_BAND_KIND_HIGH_PASS,
        EqBandKind::LowShelf => COPY_EQ_BAND_KIND_LOW_SHELF,
        EqBandKind::Peak => COPY_EQ_BAND_KIND_PEAK,
        EqBandKind::HighShelf => COPY_EQ_BAND_KIND_HIGH_SHELF,
        EqBandKind::LowPass => COPY_EQ_BAND_KIND_LOW_PASS,
    }
}

pub fn format_frequency_label(freq_hz: f64) -> String {
    let f = if freq_hz.is_finite() {
        freq_hz.clamp(EQ_MIN_FREQ_HZ, EQ_MAX_FREQ_HZ)
    } else {
        1_000.0
    };
    if f >= 1_000.0 {
        format!("{:.2} kHz", f / 1_000.0)
    } else {
        format!("{f:.0} Hz")
    }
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

fn band_accent_color(band_id: u8, dark: bool) -> Draw2dColor {
    match (band_id.saturating_sub(1) % 5, dark) {
        (0, true) => Draw2dColor::Rgba([244, 114, 182, 245]),
        (0, false) => Draw2dColor::Rgba([219, 39, 119, 245]),
        (1, true) => Draw2dColor::Rgba([251, 146, 60, 245]),
        (1, false) => Draw2dColor::Rgba([234, 88, 12, 245]),
        (2, true) => Draw2dColor::Rgba([56, 189, 248, 250]),
        (2, false) => Draw2dColor::Rgba([2, 132, 199, 250]),
        (3, true) => Draw2dColor::Rgba([74, 222, 128, 245]),
        (3, false) => Draw2dColor::Rgba([22, 163, 74, 245]),
        (_, true) => Draw2dColor::Rgba([167, 139, 250, 245]),
        (_, false) => Draw2dColor::Rgba([124, 58, 237, 245]),
    }
}

pub fn build_eq_curve_canvas_commands(
    state: &EqCurveState,
    props: &EqCurveViewProps<'_>,
) -> Vec<Draw2dCommand> {
    let w = if props.canvas_size.x.is_finite() {
        props.canvas_size.x.max(220.0)
    } else {
        480.0
    };
    let h = if props.canvas_size.y.is_finite() {
        props.canvas_size.y.max(140.0)
    } else {
        220.0
    };
    let bounds = EqPlotBounds::from_canvas_size(Vec2::new(w, h));
    let dark = is_dark_theme(props.theme);
    let bg = if dark {
        Draw2dColor::Rgba([16, 20, 29, 255])
    } else {
        Draw2dColor::Rgba([246, 248, 252, 255])
    };
    let border = if dark {
        Draw2dColor::Rgba([46, 56, 74, 255])
    } else {
        Draw2dColor::Rgba([206, 214, 226, 255])
    };
    let grid = if dark {
        Draw2dColor::Rgba([38, 46, 62, 255])
    } else {
        Draw2dColor::Rgba([220, 226, 236, 255])
    };
    let zero_axis = if dark {
        Draw2dColor::Rgba([92, 108, 136, 255])
    } else {
        Draw2dColor::Rgba([144, 156, 176, 255])
    };
    let label_color = if dark {
        Draw2dColor::Rgba([168, 180, 202, 255])
    } else {
        Draw2dColor::Rgba([76, 88, 108, 255])
    };
    let composite_color = if dark {
        Draw2dColor::Rgba([240, 248, 255, 255])
    } else {
        Draw2dColor::Rgba([15, 23, 42, 255])
    };
    let spectrum_fill = if dark {
        Draw2dColor::Rgba([56, 189, 248, 44])
    } else {
        Draw2dColor::Rgba([14, 116, 144, 34])
    };
    let spectrum_stroke = if dark {
        Draw2dColor::Rgba([125, 211, 252, 95])
    } else {
        Draw2dColor::Rgba([14, 116, 144, 82])
    };

    let mut cmds = Vec::with_capacity(256);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [6.0; 4],
        fill: bg,
        stroke: border,
        stroke_width: 1.0,
        opacity: 1.0,
    });

    if state.show_spectrum_overlay
        && let Some(bins) = props.spectrum_bins_db
        && bins.len() >= 2
    {
        let bin_count = bins.len().min(128);
        let step_x = bounds.width / (bin_count - 1) as f32;
        let bar_w = step_x.max(1.5);
        let bottom_y = bounds.top + bounds.height;
        let mut contour = Vec::with_capacity(bin_count);
        for i in 0..bin_count {
            let src_idx = i * (bins.len() - 1) / (bin_count - 1);
            let raw_db = bins[src_idx];
            let clamped = if raw_db.is_finite() {
                raw_db.clamp(EQ_SPECTRUM_FLOOR_DB, EQ_SPECTRUM_CEILING_DB)
            } else {
                EQ_SPECTRUM_FLOOR_DB
            };
            let norm = ((clamped - EQ_SPECTRUM_FLOOR_DB)
                / (EQ_SPECTRUM_CEILING_DB - EQ_SPECTRUM_FLOOR_DB))
                .clamp(0.0, 1.0);
            let x = bounds.left + i as f32 * step_x;
            let bar_h = norm * bounds.height;
            let y = bottom_y - bar_h;
            contour.push(Vec2::new(x, y));
            if bar_h > 0.5 {
                cmds.push(Draw2dCommand::Rect {
                    rect: Rect::new((x - bar_w * 0.5).max(bounds.left), y, bar_w, bar_h),
                    fill: spectrum_fill,
                    stroke: Draw2dColor::Token(Token::NONE),
                    stroke_width: 0.0,
                    opacity: 0.72,
                });
            }
        }
        cmds.push(Draw2dCommand::Polyline {
            points: contour,
            color: spectrum_stroke,
            width: 1.2,
            closed: false,
            opacity: 0.75,
        });
    }

    for gain_db in EQ_GRID_GAINS_DB {
        let y = gain_db_to_y(gain_db, bounds.top, bounds.height);
        let is_zero = gain_db.abs() < 0.01;
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(bounds.left, y),
            end: Vec2::new(bounds.left + bounds.width, y),
            color: if is_zero { zero_axis } else { grid },
            width: if is_zero { 1.3 } else { 1.0 },
            opacity: if is_zero { 0.9 } else { 0.65 },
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
                Rect::new(4.0, (y - 6.0).max(2.0), 34.0, 12.0),
                label,
                9.5,
                label_color,
            )
            .with_opacity(0.85),
        );
    }

    for freq_hz in EQ_GRID_FREQS_HZ {
        let x = freq_hz_to_x(freq_hz, bounds.left, bounds.width);
        cmds.push(Draw2dCommand::Line {
            start: Vec2::new(x, bounds.top),
            end: Vec2::new(x, bounds.top + bounds.height),
            color: grid,
            width: 1.0,
            opacity: 0.65,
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

    let zero_y = gain_db_to_y(0.0, bounds.top, bounds.height);
    let sample_count = 72_usize;
    let slice_w = (bounds.width / (sample_count - 1) as f32).max(1.5);
    for &band in &state.bands {
        if !band.enabled {
            continue;
        }
        let accent = band_accent_color(band.id, dark);
        let is_selected = band.id == state.selected_band_id;
        let samples = sample_band_curve(band, sample_count, state.sample_rate_hz);
        let fill_opacity = if is_selected { 0.24 } else { 0.11 };
        let mut pts = Vec::with_capacity(samples.len());
        for (freq, db) in samples {
            let x = freq_hz_to_x(freq, bounds.left, bounds.width);
            let y = gain_db_to_y(db, bounds.top, bounds.height);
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
            width: if is_selected { 1.6 } else { 1.0 },
            closed: false,
            opacity: if is_selected { 0.85 } else { 0.48 },
        });
    }

    let composite_samples = sample_composite_curve(&state.bands, 128, state.sample_rate_hz);
    let composite_pts: Vec<Vec2> = composite_samples
        .into_iter()
        .map(|(freq, db)| {
            Vec2::new(
                freq_hz_to_x(freq, bounds.left, bounds.width),
                gain_db_to_y(db, bounds.top, bounds.height),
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
        let accent = if band.enabled {
            band_accent_color(band.id, dark)
        } else {
            Draw2dColor::Rgba([128, 136, 150, 210])
        };

        if is_selected || is_hovered {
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
            stroke: if is_selected { composite_color } else { accent },
            stroke_width: if is_selected { 2.0 } else { 1.4 },
            opacity: 0.98,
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

pub fn build_eq_curve_panel(
    state: &EqCurveState,
    props: &EqCurveViewProps<'_>,
    view: &mut ViewBuilder<'_>,
) {
    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::percent(100.0))
        .fill(Token::SURFACE_RAISED.raw())
        .padding(Edges::ltrb(10.0, 8.0, 10.0, 8.0))
        .gap(6.0);
    view.container(KEY_EQ_CURVE_ROOT, root_desc, |panel| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(8.0);
        panel.container(ui_key!("daw_dsp_eq_header"), header_desc, |row| {
            row.text(
                ui_key!("daw_dsp_eq_title"),
                COPY_EQ_SECTION_TITLE,
                TextStyle::sized(13.0),
            );
            let spec_label = if state.show_spectrum_overlay {
                COPY_EQ_SPECTRUM_ON
            } else {
                COPY_EQ_SPECTRUM_OFF
            };
            let spec_btn = ButtonDesc::new(Rect::ZERO, spec_label)
                .with_variant(if state.show_spectrum_overlay {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(spec_label);
            row.button_action(
                KEY_EQ_SPECTRUM_TOGGLE,
                spec_btn,
                EqCurveAction::ToggleSpectrumOverlay,
            );
            let reset_all_btn = ButtonDesc::new(Rect::ZERO, COPY_EQ_RESET_ALL)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_EQ_RESET_ALL);
            row.button_action(
                KEY_EQ_RESET_ALL_BTN,
                reset_all_btn,
                EqCurveAction::ResetAllGains,
            );
        });

        let cmds = build_eq_curve_canvas_commands(state, props);
        let canvas_w = props.canvas_size.x.max(220.0);
        let canvas_h = props.canvas_size.y.max(140.0);
        panel.canvas_draw_list(
            KEY_EQ_CURVE_CANVAS,
            Some(Vec2::new(canvas_w, canvas_h)),
            cmds,
        );
        panel.declare_semantic(KEY_EQ_CURVE_CANVAS, Role::Canvas, COPY_EQ_ACC_CANVAS);

        let bar_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill(Token::SURFACE_SUNKEN.raw())
            .padding(Edges::ltrb(8.0, 5.0, 8.0, 5.0))
            .gap(8.0);
        panel.container(KEY_EQ_FLOATING_BAR, bar_desc, |bar| {
            for &band in &state.bands {
                let selected = band.id == state.selected_band_id;
                let btn = ButtonDesc::new(Rect::ZERO, format!("{COPY_EQ_LABEL_BAND} {}", band.id))
                    .with_variant(if selected {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(format!("选择{COPY_EQ_LABEL_BAND} {}", band.id));
                bar.button_action(
                    ui_key!("daw_dsp_eq_band_select") ^ u64::from(band.id),
                    btn,
                    EqCurveAction::SelectBand(band.id),
                );
            }

            if let Some(band) = state.selected_band().copied() {
                let kind_text = eq_band_kind_label(band.kind);
                let kind_btn =
                    ButtonDesc::new(Rect::ZERO, format!("{COPY_EQ_LABEL_TYPE}：{kind_text}"))
                        .with_variant(ButtonVariant::Subtle)
                        .compact()
                        .with_accessible_name(format!(
                            "切换{COPY_EQ_LABEL_TYPE}，当前为{kind_text}"
                        ));
                bar.button_action(
                    ui_key!("daw_dsp_eq_band_kind"),
                    kind_btn,
                    EqCurveAction::CycleBandKind(band.id),
                );

                bar.badge(
                    ui_key!("daw_dsp_eq_band_freq"),
                    BadgeDesc::label(format!(
                        "{COPY_EQ_LABEL_FREQ} {}",
                        format_frequency_label(band.frequency_hz)
                    )),
                );
                bar.badge(
                    ui_key!("daw_dsp_eq_band_gain"),
                    BadgeDesc::label(format!("{COPY_EQ_LABEL_GAIN} {:+.1} dB", band.gain_db)),
                );
                bar.badge(
                    ui_key!("daw_dsp_eq_band_q"),
                    BadgeDesc::label(format!("{COPY_EQ_LABEL_Q} {:.2}", band.q)),
                );

                let toggle_label = if band.enabled {
                    COPY_EQ_BAND_ENABLED
                } else {
                    COPY_EQ_BAND_BYPASSED
                };
                let toggle_btn = ButtonDesc::new(Rect::ZERO, toggle_label)
                    .with_variant(if band.enabled {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(format!(
                        "切换{COPY_EQ_LABEL_BAND} {} 状态，当前{toggle_label}",
                        band.id
                    ));
                bar.button_action(
                    ui_key!("daw_dsp_eq_band_toggle"),
                    toggle_btn,
                    EqCurveAction::ToggleBand(band.id),
                );

                let reset_btn = ButtonDesc::new(Rect::ZERO, COPY_EQ_RESET_GAIN)
                    .with_variant(ButtonVariant::Subtle)
                    .compact()
                    .with_accessible_name(format!("复位{COPY_EQ_LABEL_BAND} {} 增益为零", band.id));
                bar.button_action(
                    ui_key!("daw_dsp_eq_band_reset"),
                    reset_btn,
                    EqCurveAction::ResetBandGain(band.id),
                );
            }
        });
        panel.declare_semantic(KEY_EQ_FLOATING_BAR, Role::Group, COPY_EQ_ACC_FLOATING_BAR);

        panel.text(
            ui_key!("daw_dsp_eq_hint"),
            COPY_EQ_FINE_TUNE_HINT,
            TextStyle::sized(11.0),
        );
    });
}

pub fn clamp_q_value(q: f64) -> f64 {
    if q.is_finite() {
        q.clamp(EQ_MIN_Q, EQ_MAX_Q)
    } else {
        1.0
    }
}

pub fn clamp_gain_value(gain_db: f64) -> f64 {
    if gain_db.is_finite() {
        gain_db.clamp(EQ_MIN_GAIN_DB, EQ_MAX_GAIN_DB)
    } else {
        0.0
    }
}
