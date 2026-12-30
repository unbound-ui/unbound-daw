pub const W4_MAX_PRIMITIVES: usize = 1300;
pub const EXCITER_CANVAS_BAND_COUNT: usize = 4;
pub const EXCITER_CANVAS_SPLIT_COUNT: usize = 3;
pub const EXCITER_CANVAS_SPECTRUM_BINS: usize = 64;
pub const EXCITER_CANVAS_HARMONIC_BINS: usize = 16;
pub const EXCITER_CANVAS_CURVE_POINTS: usize = 65;

pub const EXCITER_MIN_FREQ_HZ: f32 = 20.0;
pub const EXCITER_MAX_FREQ_HZ: f32 = 20_000.0;
pub const EXCITER_MIN_SPLIT_RATIO: f32 = 1.25;
pub const EXCITER_MIN_DB: f32 = -60.0;
pub const EXCITER_MAX_DB: f32 = 0.0;

pub const KEY_SATEXC_CANVAS_ROOT: u64 = 0x5341_5445_5843_0001;
pub const KEY_SATEXC_CANVAS_DRAW: u64 = 0x5341_5445_5843_0002;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExciterBandOverlayState {
    pub drive_db: f32,
    pub bias_dc: f32,
    pub in_db: f32,
    pub out_db: f32,
    pub env_mod: f32,
    pub solo: bool,
    pub mute: bool,
    pub bypass: bool,
}

impl Default for ExciterBandOverlayState {
    fn default() -> Self {
        Self {
            drive_db: 6.0,
            bias_dc: 0.12,
            in_db: -14.0,
            out_db: -13.5,
            env_mod: 0.25,
            solo: false,
            mute: false,
            bypass: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExciterCanvasViewState {
    pub split_hz: [f32; EXCITER_CANVAS_SPLIT_COUNT],
    pub selected_band: u8,
    pub hovered_split: Option<u8>,
    pub bands: [ExciterBandOverlayState; EXCITER_CANVAS_BAND_COUNT],
    pub pre_spectrum_db: [f32; EXCITER_CANVAS_SPECTRUM_BINS],
    pub post_spectrum_db: [f32; EXCITER_CANVAS_SPECTRUM_BINS],
    pub transfer_curve_y: [f32; EXCITER_CANVAS_CURVE_POINTS],
    pub active_point_in: f32,
    pub active_point_out: f32,
    pub harmonic_db: [f32; EXCITER_CANVAS_HARMONIC_BINS],
    pub total_thd_pct: f32,
    pub even_thd_pct: f32,
    pub odd_thd_pct: f32,
    pub auto_level_comp_db: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ExciterCanvasAction {
    SelectBand(u8),
    DragSplitHz { split_index: u8, hz: f32 },
    ToggleBandSolo(u8),
    ToggleBandMute(u8),
}

impl Default for ExciterCanvasViewState {
    fn default() -> Self {
        Self::full_load_showcase()
    }
}

impl ExciterCanvasViewState {
    #[must_use]
    pub fn full_load_showcase() -> Self {
        let split_hz = [160.0_f32, 1_150.0_f32, 5_600.0_f32];
        let bands = [
            ExciterBandOverlayState {
                drive_db: 7.5,
                bias_dc: 0.16,
                in_db: -11.2,
                out_db: -10.4,
                env_mod: 0.32,
                solo: false,
                mute: false,
                bypass: false,
            },
            ExciterBandOverlayState {
                drive_db: 11.4,
                bias_dc: 0.24,
                in_db: -9.8,
                out_db: -9.1,
                env_mod: 0.48,
                solo: false,
                mute: false,
                bypass: false,
            },
            ExciterBandOverlayState {
                drive_db: 9.2,
                bias_dc: -0.14,
                in_db: -12.4,
                out_db: -11.5,
                env_mod: 0.38,
                solo: false,
                mute: false,
                bypass: false,
            },
            ExciterBandOverlayState {
                drive_db: 6.4,
                bias_dc: 0.10,
                in_db: -15.6,
                out_db: -14.2,
                env_mod: 0.28,
                solo: false,
                mute: false,
                bypass: false,
            },
        ];

        let mut pre_spectrum_db = [EXCITER_MIN_DB; EXCITER_CANVAS_SPECTRUM_BINS];
        let mut post_spectrum_db = [EXCITER_MIN_DB; EXCITER_CANVAS_SPECTRUM_BINS];
        for i in 0..EXCITER_CANVAS_SPECTRUM_BINS {
            let t = (i as f32) / ((EXCITER_CANVAS_SPECTRUM_BINS - 1) as f32);
            let low_body = (-((t - 0.16) / 0.14).powi(2)).exp() * 24.0;
            let mid_presence = (-((t - 0.46) / 0.18).powi(2)).exp() * 20.0;
            let air_shelf = (-((t - 0.78) / 0.16).powi(2)).exp() * 14.0;
            let ripple = (t * 21.0).sin() * 2.2 + (t * 37.0).cos() * 1.4;
            let pre = (-44.0 + low_body + mid_presence + air_shelf + ripple)
                .clamp(EXCITER_MIN_DB + 2.0, -4.0);
            let boost = 2.6
                + (-((t - 0.48) / 0.24).powi(2)).exp() * 5.4
                + (-((t - 0.80) / 0.20).powi(2)).exp() * 4.2;
            let post = (pre + boost).clamp(EXCITER_MIN_DB + 2.0, -1.2);
            pre_spectrum_db[i] = pre;
            post_spectrum_db[i] = post;
        }

        let mut transfer_curve_y = [0.0_f32; EXCITER_CANVAS_CURVE_POINTS];
        let drive_gain = 2.25_f32;
        let bias = bands[1].bias_dc;
        let zero_offset = (bias * drive_gain).tanh();
        let norm = ((1.0 + bias) * drive_gain)
            .tanh()
            .abs()
            .max(((-1.0 + bias) * drive_gain).tanh().abs())
            .max(0.1);
        for (idx, slot) in transfer_curve_y.iter_mut().enumerate() {
            let x = -1.0 + 2.0 * (idx as f32) / ((EXCITER_CANVAS_CURVE_POINTS - 1) as f32);
            let asymmetric = ((x + bias) * drive_gain).tanh() - zero_offset * 0.62;
            *slot = (asymmetric / norm).clamp(-1.0, 1.0);
        }

        let active_point_in = 0.46_f32;
        let active_raw = ((active_point_in + bias) * drive_gain).tanh() - zero_offset * 0.62;
        let active_point_out = (active_raw / norm).clamp(-1.0, 1.0);

        let harmonic_db = [
            -2.4, -18.5, -22.0, -26.8, -31.2, -34.5, -38.4, -40.2, -43.5, -45.0, -48.2, -49.6,
            -52.0, -53.8, -55.4, -57.2,
        ];

        Self {
            split_hz,
            selected_band: 1,
            hovered_split: Some(0),
            bands,
            pre_spectrum_db,
            post_spectrum_db,
            transfer_curve_y,
            active_point_in,
            active_point_out,
            harmonic_db,
            total_thd_pct: 4.82,
            even_thd_pct: 3.16,
            odd_thd_pct: 1.66,
            auto_level_comp_db: -2.4,
        }
    }

    #[must_use]
    pub fn sanitized_splits(&self) -> [f32; EXCITER_CANVAS_SPLIT_COUNT] {
        let mut s0 = if self.split_hz[0].is_finite() {
            self.split_hz[0]
        } else {
            160.0
        };
        let mut s1 = if self.split_hz[1].is_finite() {
            self.split_hz[1]
        } else {
            1_150.0
        };
        let mut s2 = if self.split_hz[2].is_finite() {
            self.split_hz[2]
        } else {
            5_600.0
        };

        let min_s0 = EXCITER_MIN_FREQ_HZ * EXCITER_MIN_SPLIT_RATIO;
        let max_s2 = EXCITER_MAX_FREQ_HZ / EXCITER_MIN_SPLIT_RATIO;
        s0 = s0.clamp(
            min_s0,
            max_s2 / (EXCITER_MIN_SPLIT_RATIO * EXCITER_MIN_SPLIT_RATIO),
        );
        s1 = s1.clamp(
            s0 * EXCITER_MIN_SPLIT_RATIO,
            max_s2 / EXCITER_MIN_SPLIT_RATIO,
        );
        s2 = s2.clamp(s1 * EXCITER_MIN_SPLIT_RATIO, max_s2);
        [s0, s1, s2]
    }

    #[must_use]
    pub fn clamped_split_drag_hz(&self, split_index: u8, requested_hz: f32) -> f32 {
        let splits = self.sanitized_splits();
        let req = if requested_hz.is_finite() {
            requested_hz
        } else {
            splits[(split_index as usize).min(EXCITER_CANVAS_SPLIT_COUNT - 1)]
        };
        match split_index {
            0 => {
                let lo = EXCITER_MIN_FREQ_HZ * EXCITER_MIN_SPLIT_RATIO;
                let hi = (splits[1] / EXCITER_MIN_SPLIT_RATIO).max(lo);
                req.clamp(lo, hi)
            }
            1 => {
                let lo = splits[0] * EXCITER_MIN_SPLIT_RATIO;
                let hi = (splits[2] / EXCITER_MIN_SPLIT_RATIO).max(lo);
                req.clamp(lo, hi)
            }
            _ => {
                let lo = splits[1] * EXCITER_MIN_SPLIT_RATIO;
                let hi = (EXCITER_MAX_FREQ_HZ / EXCITER_MIN_SPLIT_RATIO).max(lo);
                req.clamp(lo, hi)
            }
        }
    }

    #[must_use]
    pub fn any_band_solo(&self) -> bool {
        self.bands.iter().any(|b| b.solo)
    }

    #[must_use]
    pub fn is_band_audible(&self, band_index: usize) -> bool {
        let band = self.bands[band_index.min(EXCITER_CANVAS_BAND_COUNT - 1)];
        if band.mute {
            return false;
        }
        if self.any_band_solo() {
            return band.solo;
        }
        true
    }
}

pub fn apply_exciter_canvas_action(
    state: &mut ExciterCanvasViewState,
    action: ExciterCanvasAction,
) {
    match action {
        ExciterCanvasAction::SelectBand(idx) => {
            state.selected_band = idx.min((EXCITER_CANVAS_BAND_COUNT - 1) as u8);
        }
        ExciterCanvasAction::DragSplitHz { split_index, hz } => {
            let clamped_idx = (split_index as usize).min(EXCITER_CANVAS_SPLIT_COUNT - 1);
            let clamped_hz = state.clamped_split_drag_hz(clamped_idx as u8, hz);
            state.split_hz[clamped_idx] = clamped_hz;
            state.hovered_split = Some(clamped_idx as u8);
        }
        ExciterCanvasAction::ToggleBandSolo(idx) => {
            let i = (idx as usize).min(EXCITER_CANVAS_BAND_COUNT - 1);
            state.bands[i].solo = !state.bands[i].solo;
            if state.bands[i].solo {
                state.bands[i].mute = false;
            }
        }
        ExciterCanvasAction::ToggleBandMute(idx) => {
            let i = (idx as usize).min(EXCITER_CANVAS_BAND_COUNT - 1);
            state.bands[i].mute = !state.bands[i].mute;
            if state.bands[i].mute {
                state.bands[i].solo = false;
            }
        }
    }
}

#[must_use]
pub fn freq_hz_to_norm(hz: f32) -> f32 {
    let clamped = if hz.is_finite() {
        hz.clamp(EXCITER_MIN_FREQ_HZ, EXCITER_MAX_FREQ_HZ)
    } else {
        1_000.0
    };
    let ratio = (EXCITER_MAX_FREQ_HZ / EXCITER_MIN_FREQ_HZ).ln();
    ((clamped / EXCITER_MIN_FREQ_HZ).ln() / ratio).clamp(0.0, 1.0)
}

#[must_use]
pub fn norm_to_freq_hz(norm: f32) -> f32 {
    let t = if norm.is_finite() {
        norm.clamp(0.0, 1.0)
    } else {
        0.5
    };
    EXCITER_MIN_FREQ_HZ * (EXCITER_MAX_FREQ_HZ / EXCITER_MIN_FREQ_HZ).powf(t)
}
