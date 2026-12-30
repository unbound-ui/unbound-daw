use crate::views::studio_theme::ssot::DawThemeId;

pub const MODFX_CANVAS_MAX_PRIMITIVES: usize = 1300;
pub const MODFX_CANVAS_TAP_COUNT: usize = 16;
pub const MODFX_CANVAS_FREQ_BINS: usize = 48;
pub const MODFX_CANVAS_LISSAJOUS_POINTS: usize = 64;

pub const MODFX_MAX_DELAY_MS: f32 = 2000.0;
pub const MODFX_MIN_GAIN_DB: f32 = -36.0;
pub const MODFX_MAX_GAIN_DB: f32 = 0.0;
pub const MODFX_MIN_FREQ_HZ: f32 = 20.0;
pub const MODFX_MAX_FREQ_HZ: f32 = 20000.0;
pub const MODFX_MIN_RESONANCE_Q: f32 = 0.5;
pub const MODFX_MAX_RESONANCE_Q: f32 = 12.0;

const fn modfx_canvas_key(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

pub const KEY_MODFX_CANVAS_ROOT: u64 = modfx_canvas_key("daw_multitap_delay_canvas_root");
pub const KEY_MODFX_CANVAS_DRAW: u64 = modfx_canvas_key("daw_multitap_delay_canvas_draw");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CanvasTimeDisplayMode {
    TempoSync,
    Milliseconds,
}

impl CanvasTimeDisplayMode {
    pub const ALL: [Self; 2] = [Self::TempoSync, Self::Milliseconds];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CanvasRhythmPreset {
    StraightGrid,
    DottedSyncopation,
    TripletCascade,
    CrescendoBuild,
    DecrescendoTail,
    GoldenRatioAccelerando,
    GoldenRatioRitardando,
    PingPongPolyrhythm,
}

impl CanvasRhythmPreset {
    pub const ALL: [Self; 8] = [
        Self::StraightGrid,
        Self::DottedSyncopation,
        Self::TripletCascade,
        Self::CrescendoBuild,
        Self::DecrescendoTail,
        Self::GoldenRatioAccelerando,
        Self::GoldenRatioRitardando,
        Self::PingPongPolyrhythm,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CanvasTapNodeState {
    pub tap_index: u8,
    pub enabled: bool,
    pub delay_norm: f32,
    pub delay_ms: f32,
    pub gain_db: f32,
    pub pan: f32,
    pub invert_polarity: bool,
    pub live_level: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MultiTapDelayCanvasState {
    pub theme_id: DawThemeId,
    pub time_mode: CanvasTimeDisplayMode,
    pub active_rhythm: CanvasRhythmPreset,
    pub selected_tap: Option<u8>,
    pub hovered_tap: Option<u8>,
    pub taps: [CanvasTapNodeState; MODFX_CANVAS_TAP_COUNT],
    pub feedback_low_cut_hz: f32,
    pub feedback_high_cut_hz: f32,
    pub feedback_resonance_q: f32,
    pub diffusion_amount: f32,
    pub feedback_filter_mag_db: [f32; MODFX_CANVAS_FREQ_BINS],
    pub lissajous_x: [f32; MODFX_CANVAS_LISSAJOUS_POINTS],
    pub lissajous_y: [f32; MODFX_CANVAS_LISSAJOUS_POINTS],
    pub stereo_correlation: f32,
    pub ducking_gain_reduction_db: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DelayCanvasIntent {
    SelectTap(Option<u8>),
    ToggleTapEnabled(u8),
    ToggleTapPolarity(u8),
    MoveTap {
        tap_index: u8,
        delay_norm: f32,
        gain_db: f32,
    },
    SetTapPan {
        tap_index: u8,
        pan: f32,
    },
    SetTimeDisplayMode(CanvasTimeDisplayMode),
    ApplyRhythmPreset(CanvasRhythmPreset),
    SetFeedbackLowCutHz(f32),
    SetFeedbackHighCutHz(f32),
    SetFeedbackResonanceQ(f32),
}

impl MultiTapDelayCanvasState {
    #[must_use]
    pub fn full_load_showcase(theme_id: DawThemeId) -> Self {
        let mut state = Self {
            theme_id,
            time_mode: CanvasTimeDisplayMode::TempoSync,
            active_rhythm: CanvasRhythmPreset::DottedSyncopation,
            selected_tap: Some(3),
            hovered_tap: Some(7),
            taps: build_rhythm_taps(CanvasRhythmPreset::DottedSyncopation),
            feedback_low_cut_hz: 120.0,
            feedback_high_cut_hz: 6800.0,
            feedback_resonance_q: 2.4,
            diffusion_amount: 0.42,
            feedback_filter_mag_db: [0.0; MODFX_CANVAS_FREQ_BINS],
            lissajous_x: [0.0; MODFX_CANVAS_LISSAJOUS_POINTS],
            lissajous_y: [0.0; MODFX_CANVAS_LISSAJOUS_POINTS],
            stereo_correlation: 0.76,
            ducking_gain_reduction_db: -4.6,
        };
        state.recompute_filter_curve();
        state.populate_showcase_lissajous();
        state
    }

    pub fn recompute_filter_curve(&mut self) {
        let low = clamp_finite(
            self.feedback_low_cut_hz,
            MODFX_MIN_FREQ_HZ,
            MODFX_MAX_FREQ_HZ,
        );
        let high = clamp_finite(
            self.feedback_high_cut_hz,
            low.max(MODFX_MIN_FREQ_HZ),
            MODFX_MAX_FREQ_HZ,
        );
        let q = clamp_finite(
            self.feedback_resonance_q,
            MODFX_MIN_RESONANCE_Q,
            MODFX_MAX_RESONANCE_Q,
        );
        let min_ln = MODFX_MIN_FREQ_HZ.ln();
        let max_ln = MODFX_MAX_FREQ_HZ.ln();
        let res_boost_db = ((q - 0.707).max(0.0) * 1.4).min(11.0);

        for (idx, slot) in self.feedback_filter_mag_db.iter_mut().enumerate() {
            let t = (idx as f32) / ((MODFX_CANVAS_FREQ_BINS - 1) as f32);
            let freq = (min_ln + t * (max_ln - min_ln)).exp();
            let low_ratio = freq / low.max(1.0);
            let hp_db = if low_ratio < 1.0 {
                (24.0 * low_ratio.log10()).max(-24.0)
            } else {
                0.0
            };
            let high_ratio = freq / high.max(1.0);
            let lp_db = if high_ratio > 1.0 {
                (-24.0 * high_ratio.log10()).max(-24.0)
            } else {
                0.0
            };
            let dist_oct = (freq / high.max(1.0)).log2().abs();
            let peak_db = res_boost_db * (-dist_oct * dist_oct * 4.5).exp();
            *slot = (hp_db + lp_db + peak_db).clamp(-24.0, 12.0);
        }
    }

    pub fn populate_showcase_lissajous(&mut self) {
        let tau = core::f32::consts::TAU;
        for idx in 0..MODFX_CANVAS_LISSAJOUS_POINTS {
            let t = (idx as f32) / (MODFX_CANVAS_LISSAJOUS_POINTS as f32);
            let angle = tau * t;
            let env = 0.62 + 0.34 * (angle * 2.0 + 0.4).cos();
            let l = (angle * 3.0 + 0.35).sin() * env;
            let r = (angle * 3.0 - 0.25).sin() * env * 0.92 + (angle * 5.0).cos() * 0.14;
            let mid = (l + r) * 0.5;
            let side = (l - r) * 0.5;
            self.lissajous_x[idx] = (side * 1.35).clamp(-0.95, 0.95);
            self.lissajous_y[idx] = (mid * 0.95).clamp(-0.95, 0.95);
        }
    }
}

#[must_use]
pub fn build_rhythm_taps(
    preset: CanvasRhythmPreset,
) -> [CanvasTapNodeState; MODFX_CANVAS_TAP_COUNT] {
    let mut taps = [CanvasTapNodeState {
        tap_index: 0,
        enabled: true,
        delay_norm: 0.0,
        delay_ms: 0.0,
        gain_db: -6.0,
        pan: 0.0,
        invert_polarity: false,
        live_level: 0.5,
    }; MODFX_CANVAS_TAP_COUNT];

    for (idx, slot) in taps.iter_mut().enumerate() {
        let step = (idx as f32 + 1.0) / (MODFX_CANVAS_TAP_COUNT as f32);
        let alt_sign = if idx % 2 == 0 { -1.0_f32 } else { 1.0_f32 };
        let (delay_norm, gain_db, pan, invert_polarity) = match preset {
            CanvasRhythmPreset::StraightGrid => (
                step * 0.96,
                -2.0 - step * 16.0,
                alt_sign * (0.25 + 0.55 * step),
                idx % 5 == 4,
            ),
            CanvasRhythmPreset::DottedSyncopation => {
                let dotted = ((idx as f32 + 0.75) * 0.061).clamp(0.03, 0.97);
                let gain = -1.5 - (idx as f32) * 1.45 + if idx % 3 == 0 { 1.2 } else { -1.8 };
                (
                    dotted,
                    gain.clamp(MODFX_MIN_GAIN_DB, MODFX_MAX_GAIN_DB),
                    alt_sign * (0.35 + ((idx % 4) as f32) * 0.16),
                    idx == 5 || idx == 11,
                )
            }
            CanvasRhythmPreset::TripletCascade => {
                let triplet = ((idx as f32 + 0.5) / 16.5).powf(0.95).clamp(0.03, 0.97);
                let gain = -2.0 - (idx as f32) * 1.65;
                (
                    triplet,
                    gain.clamp(MODFX_MIN_GAIN_DB, MODFX_MAX_GAIN_DB),
                    ((idx as f32 / 7.5) - 1.0).clamp(-0.9, 0.9),
                    idx % 4 == 3,
                )
            }
            CanvasRhythmPreset::CrescendoBuild => {
                let gain = -22.0 + step * 20.5;
                (
                    step * 0.95,
                    gain.clamp(MODFX_MIN_GAIN_DB, MODFX_MAX_GAIN_DB),
                    alt_sign * (0.15 + 0.70 * step),
                    idx == 8,
                )
            }
            CanvasRhythmPreset::DecrescendoTail => {
                let gain = -1.0 - step.powf(1.2) * 26.0;
                (
                    step * 0.96,
                    gain.clamp(MODFX_MIN_GAIN_DB, MODFX_MAX_GAIN_DB),
                    alt_sign * (0.85 - 0.55 * step),
                    idx == 10,
                )
            }
            CanvasRhythmPreset::GoldenRatioAccelerando => {
                let warped = (1.0 - (1.0 - step).powf(1.618)).clamp(0.03, 0.97);
                let gain = -2.5 - (idx as f32) * 1.35;
                (
                    warped,
                    gain.clamp(MODFX_MIN_GAIN_DB, MODFX_MAX_GAIN_DB),
                    alt_sign * (0.4 + 0.45 * (1.0 - step)),
                    idx % 6 == 5,
                )
            }
            CanvasRhythmPreset::GoldenRatioRitardando => {
                let warped = step.powf(1.618).clamp(0.03, 0.97);
                let gain = -3.0 - (idx as f32) * 1.4;
                (
                    warped,
                    gain.clamp(MODFX_MIN_GAIN_DB, MODFX_MAX_GAIN_DB),
                    alt_sign * (0.2 + 0.65 * step),
                    idx % 6 == 4,
                )
            }
            CanvasRhythmPreset::PingPongPolyrhythm => {
                let poly = ((idx as f32 * 0.062) + if idx % 2 == 0 { 0.02 } else { 0.045 })
                    .clamp(0.03, 0.97);
                let gain = -1.8 - (idx as f32) * 1.3;
                (
                    poly,
                    gain.clamp(MODFX_MIN_GAIN_DB, MODFX_MAX_GAIN_DB),
                    alt_sign * 0.86,
                    idx % 4 == 2,
                )
            }
        };
        let norm_gain = ((gain_db - MODFX_MIN_GAIN_DB) / (MODFX_MAX_GAIN_DB - MODFX_MIN_GAIN_DB))
            .clamp(0.0, 1.0);
        *slot = CanvasTapNodeState {
            tap_index: idx as u8,
            enabled: true,
            delay_norm,
            delay_ms: delay_norm * MODFX_MAX_DELAY_MS,
            gain_db,
            pan: pan.clamp(-1.0, 1.0),
            invert_polarity,
            live_level: (norm_gain * (0.72 + 0.24 * ((idx as f32 * 0.9).sin().abs())))
                .clamp(0.08, 1.0),
        };
    }
    taps
}

pub fn apply_multitap_delay_canvas_intent(
    state: &mut MultiTapDelayCanvasState,
    intent: DelayCanvasIntent,
) {
    match intent {
        DelayCanvasIntent::SelectTap(selected) => {
            state.selected_tap =
                selected.map(|idx| (idx as usize).min(MODFX_CANVAS_TAP_COUNT - 1) as u8);
        }
        DelayCanvasIntent::ToggleTapEnabled(tap_index) => {
            let idx = (tap_index as usize).min(MODFX_CANVAS_TAP_COUNT - 1);
            state.taps[idx].enabled = !state.taps[idx].enabled;
            state.selected_tap = Some(idx as u8);
        }
        DelayCanvasIntent::ToggleTapPolarity(tap_index) => {
            let idx = (tap_index as usize).min(MODFX_CANVAS_TAP_COUNT - 1);
            state.taps[idx].invert_polarity = !state.taps[idx].invert_polarity;
            state.selected_tap = Some(idx as u8);
        }
        DelayCanvasIntent::MoveTap {
            tap_index,
            delay_norm,
            gain_db,
        } => {
            let idx = (tap_index as usize).min(MODFX_CANVAS_TAP_COUNT - 1);
            let clean_norm = clamp_finite(delay_norm, 0.0, 1.0);
            let clean_gain = clamp_finite(gain_db, MODFX_MIN_GAIN_DB, MODFX_MAX_GAIN_DB);
            state.taps[idx].delay_norm = clean_norm;
            state.taps[idx].delay_ms = clean_norm * MODFX_MAX_DELAY_MS;
            state.taps[idx].gain_db = clean_gain;
            state.selected_tap = Some(idx as u8);
        }
        DelayCanvasIntent::SetTapPan { tap_index, pan } => {
            let idx = (tap_index as usize).min(MODFX_CANVAS_TAP_COUNT - 1);
            state.taps[idx].pan = clamp_finite(pan, -1.0, 1.0);
            state.selected_tap = Some(idx as u8);
        }
        DelayCanvasIntent::SetTimeDisplayMode(mode) => {
            state.time_mode = mode;
        }
        DelayCanvasIntent::ApplyRhythmPreset(preset) => {
            state.active_rhythm = preset;
            state.taps = build_rhythm_taps(preset);
        }
        DelayCanvasIntent::SetFeedbackLowCutHz(hz) => {
            let max_low = (state.feedback_high_cut_hz - 40.0).max(MODFX_MIN_FREQ_HZ);
            state.feedback_low_cut_hz = clamp_finite(hz, MODFX_MIN_FREQ_HZ, max_low);
            state.recompute_filter_curve();
        }
        DelayCanvasIntent::SetFeedbackHighCutHz(hz) => {
            let min_high = (state.feedback_low_cut_hz + 40.0).min(MODFX_MAX_FREQ_HZ);
            state.feedback_high_cut_hz = clamp_finite(hz, min_high, MODFX_MAX_FREQ_HZ);
            state.recompute_filter_curve();
        }
        DelayCanvasIntent::SetFeedbackResonanceQ(q) => {
            state.feedback_resonance_q =
                clamp_finite(q, MODFX_MIN_RESONANCE_Q, MODFX_MAX_RESONANCE_Q);
            state.recompute_filter_curve();
        }
    }
}

#[must_use]
pub fn clamp_finite(val: f32, min_v: f32, max_v: f32) -> f32 {
    if val.is_finite() {
        val.clamp(min_v, max_v)
    } else {
        min_v
    }
}
