pub const W4_MAX_PRIMITIVES: usize = 1300;
pub const VOCODER_CANVAS_MAX_BANDS: usize = 32;
pub const VOCODER_CANVAS_LPC_BINS: usize = 64;

pub const VOCODER_MIN_FREQ_HZ: f32 = 80.0;
pub const VOCODER_MAX_FREQ_HZ: f32 = 10_000.0;
pub const VOCODER_MIN_DB: f32 = -60.0;
pub const VOCODER_MAX_DB: f32 = 0.0;
pub const VOCODER_GAIN_MIN_DB: f32 = -24.0;
pub const VOCODER_GAIN_MAX_DB: f32 = 12.0;
pub const VOCODER_FORMANT_SHIFT_MIN_ST: f32 = -12.0;
pub const VOCODER_FORMANT_SHIFT_MAX_ST: f32 = 12.0;
pub const VOCODER_BANDWIDTH_SCALE_MIN: f32 = 0.4;
pub const VOCODER_BANDWIDTH_SCALE_MAX: f32 = 2.0;

pub const KEY_VOCODER_CANVAS_ROOT: u64 = 0x564F_434F_4445_0001;
pub const KEY_VOCODER_CANVAS_DRAW: u64 = 0x564F_434F_4445_0002;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VocoderCanvasBandState {
    pub center_hz: f32,
    pub gain_db: f32,
    pub modulator_db: f32,
    pub carrier_db: f32,
    pub output_db: f32,
    pub mute: bool,
    pub solo: bool,
}

impl Default for VocoderCanvasBandState {
    fn default() -> Self {
        Self {
            center_hz: 1_000.0,
            gain_db: 0.0,
            modulator_db: -24.0,
            carrier_db: -18.0,
            output_db: -20.0,
            mute: false,
            solo: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VocoderCanvasViewState {
    pub active_bands: usize,
    pub selected_band: u8,
    pub freeze_enabled: bool,
    pub formant_shift_semitones: f32,
    pub bandwidth_scale: f32,
    pub sibilance_activity: f32,
    pub bands: [VocoderCanvasBandState; VOCODER_CANVAS_MAX_BANDS],
    pub formant_map_y: [f32; VOCODER_CANVAS_MAX_BANDS],
    pub lpc_envelope_db: [f32; VOCODER_CANVAS_LPC_BINS],
    pub formant_peaks_hz: [f32; 4],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum VocoderCanvasAction {
    SelectBand(u8),
    SetBandGainDb { band_index: u8, gain_db: f32 },
    ToggleBandMute(u8),
    ToggleBandSolo(u8),
    DragFormantShift(f32),
    ToggleFreeze,
}

impl Default for VocoderCanvasViewState {
    fn default() -> Self {
        Self::full_load_showcase()
    }
}

impl VocoderCanvasViewState {
    #[must_use]
    pub fn full_load_showcase() -> Self {
        let formant_shift_semitones = 2.4_f32;
        let bandwidth_scale = 1.15_f32;
        let formant_peaks_hz = [520.0_f32, 1_480.0_f32, 2_680.0_f32, 3_820.0_f32];
        let mut bands = [VocoderCanvasBandState::default(); VOCODER_CANVAS_MAX_BANDS];
        for (idx, band) in bands.iter_mut().enumerate() {
            let t = (idx as f32) / ((VOCODER_CANVAS_MAX_BANDS - 1) as f32);
            let center_hz = norm_to_freq_hz(t);
            let f1 = (-((t - 0.34) / 0.12).powi(2)).exp() * 24.0;
            let f2 = (-((t - 0.58) / 0.10).powi(2)).exp() * 21.0;
            let f3 = (-((t - 0.74) / 0.09).powi(2)).exp() * 15.0;
            let sib = (-((t - 0.90) / 0.08).powi(2)).exp() * 12.0;
            let gain_db = (2.5 * (t * std::f32::consts::TAU).sin()
                + 3.2 * (-((t - 0.56) / 0.18).powi(2)).exp())
            .clamp(VOCODER_GAIN_MIN_DB, VOCODER_GAIN_MAX_DB);
            let modulator_db = (-46.0 + f1 + f2 + f3 + sib).clamp(VOCODER_MIN_DB + 2.0, -3.0);
            let carrier_db = (-28.0 + 10.0 * (1.0 - t * 0.45) + 4.0 * (t * 14.0).cos())
                .clamp(VOCODER_MIN_DB + 2.0, -2.0);
            let output_db = (modulator_db + gain_db * 0.45 + 3.0)
                .min(carrier_db + 1.5)
                .clamp(VOCODER_MIN_DB + 2.0, -1.5);
            *band = VocoderCanvasBandState {
                center_hz,
                gain_db,
                modulator_db,
                carrier_db,
                output_db,
                mute: idx == 29,
                solo: false,
            };
        }

        let formant_map_y = compute_formant_map_curve(formant_shift_semitones, bandwidth_scale);

        let mut lpc_envelope_db = [VOCODER_MIN_DB; VOCODER_CANVAS_LPC_BINS];
        for (idx, slot) in lpc_envelope_db.iter_mut().enumerate() {
            let t = (idx as f32) / ((VOCODER_CANVAS_LPC_BINS - 1) as f32);
            let hz = tract_norm_to_freq_hz(t);
            let p1 = (-((hz - formant_peaks_hz[0]) / 180.0).powi(2)).exp() * 26.0;
            let p2 = (-((hz - formant_peaks_hz[1]) / 310.0).powi(2)).exp() * 23.0;
            let p3 = (-((hz - formant_peaks_hz[2]) / 420.0).powi(2)).exp() * 18.0;
            let p4 = (-((hz - formant_peaks_hz[3]) / 520.0).powi(2)).exp() * 14.0;
            let slope = -8.0 * t;
            *slot = (-42.0 + p1 + p2 + p3 + p4 + slope).clamp(VOCODER_MIN_DB + 2.0, -2.0);
        }

        Self {
            active_bands: VOCODER_CANVAS_MAX_BANDS,
            selected_band: 12,
            freeze_enabled: true,
            formant_shift_semitones,
            bandwidth_scale,
            sibilance_activity: 0.68,
            bands,
            formant_map_y,
            lpc_envelope_db,
            formant_peaks_hz,
        }
    }

    #[must_use]
    pub fn clamped_active_bands(&self) -> usize {
        self.active_bands.clamp(4, VOCODER_CANVAS_MAX_BANDS)
    }

    #[must_use]
    pub fn clamped_selected_band(&self) -> usize {
        usize::from(self.selected_band).min(self.clamped_active_bands().saturating_sub(1))
    }

    #[must_use]
    pub fn any_band_solo(&self) -> bool {
        let count = self.clamped_active_bands();
        self.bands[..count].iter().any(|b| b.solo)
    }

    #[must_use]
    pub fn is_band_audible(&self, band_index: usize) -> bool {
        let count = self.clamped_active_bands();
        let idx = band_index.min(count.saturating_sub(1));
        let band = self.bands[idx];
        if band.mute {
            return false;
        }
        if self.any_band_solo() {
            return band.solo;
        }
        true
    }
}

#[must_use]
pub fn compute_formant_map_curve(
    shift_semitones: f32,
    bandwidth_scale: f32,
) -> [f32; VOCODER_CANVAS_MAX_BANDS] {
    let st = if shift_semitones.is_finite() {
        shift_semitones.clamp(VOCODER_FORMANT_SHIFT_MIN_ST, VOCODER_FORMANT_SHIFT_MAX_ST)
    } else {
        0.0
    };
    let bw = if bandwidth_scale.is_finite() {
        bandwidth_scale.clamp(VOCODER_BANDWIDTH_SCALE_MIN, VOCODER_BANDWIDTH_SCALE_MAX)
    } else {
        1.0
    };
    let shift_norm = (st / 12.0) * 0.22;
    let mut curve = [0.0_f32; VOCODER_CANVAS_MAX_BANDS];
    for (idx, slot) in curve.iter_mut().enumerate() {
        let x = (idx as f32) / ((VOCODER_CANVAS_MAX_BANDS - 1) as f32);
        let centered = (x - 0.5) * bw + 0.5 + shift_norm;
        *slot = centered.clamp(0.0, 1.0);
    }
    curve
}

pub fn apply_vocoder_canvas_action(
    state: &mut VocoderCanvasViewState,
    action: VocoderCanvasAction,
) {
    let max_idx = state.clamped_active_bands().saturating_sub(1);
    match action {
        VocoderCanvasAction::SelectBand(idx) => {
            state.selected_band = usize::from(idx).min(max_idx) as u8;
        }
        VocoderCanvasAction::SetBandGainDb {
            band_index,
            gain_db,
        } => {
            let idx = usize::from(band_index).min(max_idx);
            let sanitized = if gain_db.is_finite() {
                gain_db.clamp(VOCODER_GAIN_MIN_DB, VOCODER_GAIN_MAX_DB)
            } else {
                0.0
            };
            state.selected_band = idx as u8;
            state.bands[idx].gain_db = sanitized;
            let base = state.bands[idx].modulator_db;
            state.bands[idx].output_db =
                (base + sanitized * 0.45 + 3.0).clamp(VOCODER_MIN_DB, VOCODER_MAX_DB);
        }
        VocoderCanvasAction::ToggleBandMute(idx) => {
            let i = usize::from(idx).min(max_idx);
            state.bands[i].mute = !state.bands[i].mute;
            if state.bands[i].mute {
                state.bands[i].solo = false;
            }
        }
        VocoderCanvasAction::ToggleBandSolo(idx) => {
            let i = usize::from(idx).min(max_idx);
            state.bands[i].solo = !state.bands[i].solo;
            if state.bands[i].solo {
                state.bands[i].mute = false;
            }
        }
        VocoderCanvasAction::DragFormantShift(semitones) => {
            let clamped = if semitones.is_finite() {
                semitones.clamp(VOCODER_FORMANT_SHIFT_MIN_ST, VOCODER_FORMANT_SHIFT_MAX_ST)
            } else {
                0.0
            };
            state.formant_shift_semitones = clamped;
            state.formant_map_y = compute_formant_map_curve(clamped, state.bandwidth_scale);
        }
        VocoderCanvasAction::ToggleFreeze => {
            state.freeze_enabled = !state.freeze_enabled;
        }
    }
}

#[must_use]
pub fn freq_hz_to_norm(hz: f32) -> f32 {
    let clamped = if hz.is_finite() {
        hz.clamp(VOCODER_MIN_FREQ_HZ, VOCODER_MAX_FREQ_HZ)
    } else {
        1_000.0
    };
    let ratio = (VOCODER_MAX_FREQ_HZ / VOCODER_MIN_FREQ_HZ).ln();
    ((clamped / VOCODER_MIN_FREQ_HZ).ln() / ratio).clamp(0.0, 1.0)
}

#[must_use]
pub fn norm_to_freq_hz(norm: f32) -> f32 {
    let t = if norm.is_finite() {
        norm.clamp(0.0, 1.0)
    } else {
        0.5
    };
    VOCODER_MIN_FREQ_HZ * (VOCODER_MAX_FREQ_HZ / VOCODER_MIN_FREQ_HZ).powf(t)
}

#[must_use]
pub fn tract_freq_hz_to_norm(hz: f32) -> f32 {
    let min_hz = 200.0_f32;
    let max_hz = 6_000.0_f32;
    let clamped = if hz.is_finite() {
        hz.clamp(min_hz, max_hz)
    } else {
        1_000.0
    };
    let ratio = (max_hz / min_hz).ln();
    ((clamped / min_hz).ln() / ratio).clamp(0.0, 1.0)
}

#[must_use]
pub fn tract_norm_to_freq_hz(norm: f32) -> f32 {
    let min_hz = 200.0_f32;
    let max_hz = 6_000.0_f32;
    let t = if norm.is_finite() {
        norm.clamp(0.0, 1.0)
    } else {
        0.5
    };
    min_hz * (max_hz / min_hz).powf(t)
}

#[must_use]
pub fn db_to_norm(db: f32) -> f32 {
    let v = if db.is_finite() {
        db.clamp(VOCODER_MIN_DB, VOCODER_MAX_DB)
    } else {
        VOCODER_MIN_DB
    };
    ((v - VOCODER_MIN_DB) / (VOCODER_MAX_DB - VOCODER_MIN_DB)).clamp(0.0, 1.0)
}

#[must_use]
pub fn gain_db_to_norm(gain_db: f32) -> f32 {
    let v = if gain_db.is_finite() {
        gain_db.clamp(VOCODER_GAIN_MIN_DB, VOCODER_GAIN_MAX_DB)
    } else {
        0.0
    };
    ((v - VOCODER_GAIN_MIN_DB) / (VOCODER_GAIN_MAX_DB - VOCODER_GAIN_MIN_DB)).clamp(0.0, 1.0)
}

#[must_use]
pub fn norm_to_gain_db(norm: f32) -> f32 {
    let t = if norm.is_finite() {
        norm.clamp(0.0, 1.0)
    } else {
        0.5
    };
    VOCODER_GAIN_MIN_DB + t * (VOCODER_GAIN_MAX_DB - VOCODER_GAIN_MIN_DB)
}
