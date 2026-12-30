use unbound_daw_audio::telemetry_fft::{
    DEFAULT_LOG_MAX_HZ, DEFAULT_LOG_MIN_HZ, LOG_BANDS_64, TelemetryFftSnapshot,
    TrackGainReductionSnapshot,
};
use unbound_daw_dsp::nodes::compressor::CompressorParams;

use crate::views::dsp_curves::biquad_response::EqBandSpec;
use crate::views::dsp_curves::compressor_curve::{
    COMP_MAX_DB, COMP_MIN_DB, evaluate_compressor_output_db, sanitize_compressor_params,
};
use crate::views::dsp_curves::gr_history::{
    GR_DISPLAY_FLOOR_DB, GR_MAX_REDUCTION_DB, GrHistorySample,
};
use crate::views::eq_dynamics_panel::copy::{
    COPY_EQ_SPECTRUM_DUAL, COPY_EQ_SPECTRUM_OFF, COPY_EQ_SPECTRUM_POST, COPY_EQ_SPECTRUM_PRE,
};
use crate::views::eq_dynamics_panel::eq_canvas::evaluate_panel_composite_response_db;

pub const PANEL_SPECTRUM_BAND_COUNT: usize = LOG_BANDS_64;
pub const PANEL_SPECTRUM_FLOOR_DB: f32 = -96.0;
pub const PANEL_SPECTRUM_CEILING_DB: f32 = 0.0;
pub const DEFAULT_SPECTRUM_SMOOTH_ALPHA: f32 = 0.38;
pub const DEFAULT_PEAK_DECAY_DB_PER_FRAME: f32 = 0.35;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SpectrumOverlayMode {
    Off,
    PreEq,
    PostEq,
    #[default]
    DualCompare,
}

impl SpectrumOverlayMode {
    pub const ALL: [Self; 4] = [Self::PreEq, Self::PostEq, Self::DualCompare, Self::Off];

    pub const fn next(self) -> Self {
        match self {
            Self::PreEq => Self::PostEq,
            Self::PostEq => Self::DualCompare,
            Self::DualCompare => Self::Off,
            Self::Off => Self::PreEq,
        }
    }

    pub const fn shows_pre(self) -> bool {
        matches!(self, Self::PreEq | Self::DualCompare)
    }

    pub const fn shows_post(self) -> bool {
        matches!(self, Self::PostEq | Self::DualCompare)
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Off => COPY_EQ_SPECTRUM_OFF,
            Self::PreEq => COPY_EQ_SPECTRUM_PRE,
            Self::PostEq => COPY_EQ_SPECTRUM_POST,
            Self::DualCompare => COPY_EQ_SPECTRUM_DUAL,
        }
    }
}

pub fn sanitize_spectrum_db(db: f32) -> f32 {
    if db.is_finite() {
        db.clamp(PANEL_SPECTRUM_FLOOR_DB, PANEL_SPECTRUM_CEILING_DB)
    } else {
        PANEL_SPECTRUM_FLOOR_DB
    }
}

pub fn log_band_center_freq_hz(band_index: usize) -> f64 {
    let clamped = band_index.min(PANEL_SPECTRUM_BAND_COUNT.saturating_sub(1));
    let t = (clamped as f64 + 0.5) / (PANEL_SPECTRUM_BAND_COUNT as f64);
    let ratio = DEFAULT_LOG_MAX_HZ / DEFAULT_LOG_MIN_HZ;
    DEFAULT_LOG_MIN_HZ * ratio.powf(t)
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpectrumTrace64 {
    pub smoothed_db: [f32; PANEL_SPECTRUM_BAND_COUNT],
    pub peak_hold_db: [f32; PANEL_SPECTRUM_BAND_COUNT],
    pub smoothing_alpha: f32,
    pub peak_decay_db: f32,
    pub has_signal: bool,
    pub last_sequence: u64,
}

impl Default for SpectrumTrace64 {
    fn default() -> Self {
        Self {
            smoothed_db: [PANEL_SPECTRUM_FLOOR_DB; PANEL_SPECTRUM_BAND_COUNT],
            peak_hold_db: [PANEL_SPECTRUM_FLOOR_DB; PANEL_SPECTRUM_BAND_COUNT],
            smoothing_alpha: DEFAULT_SPECTRUM_SMOOTH_ALPHA,
            peak_decay_db: DEFAULT_PEAK_DECAY_DB_PER_FRAME,
            has_signal: false,
            last_sequence: 0,
        }
    }
}

impl SpectrumTrace64 {
    pub fn ingest_raw_bands(
        &mut self,
        current_db: &[f32; PANEL_SPECTRUM_BAND_COUNT],
        peak_db: Option<&[f32; PANEL_SPECTRUM_BAND_COUNT]>,
        sequence: u64,
    ) {
        let alpha = if self.smoothing_alpha.is_finite() {
            self.smoothing_alpha.clamp(0.05, 1.0)
        } else {
            DEFAULT_SPECTRUM_SMOOTH_ALPHA
        };
        let decay = if self.peak_decay_db.is_finite() {
            self.peak_decay_db.clamp(0.0, 6.0)
        } else {
            DEFAULT_PEAK_DECAY_DB_PER_FRAME
        };

        let mut any_above_floor = false;
        for idx in 0..PANEL_SPECTRUM_BAND_COUNT {
            let incoming = sanitize_spectrum_db(current_db[idx]);
            let next_smooth = if !self.has_signal {
                incoming
            } else {
                sanitize_spectrum_db(
                    self.smoothed_db[idx] + alpha * (incoming - self.smoothed_db[idx]),
                )
            };
            self.smoothed_db[idx] = next_smooth;

            let decayed_peak = (self.peak_hold_db[idx] - decay).max(PANEL_SPECTRUM_FLOOR_DB);
            let incoming_peak = peak_db.map_or(incoming, |peaks| sanitize_spectrum_db(peaks[idx]));
            self.peak_hold_db[idx] = decayed_peak.max(next_smooth).max(incoming_peak);

            if next_smooth > PANEL_SPECTRUM_FLOOR_DB + 1.0 {
                any_above_floor = true;
            }
        }

        self.has_signal = self.has_signal || any_above_floor;
        self.last_sequence = sequence;
    }

    pub fn ingest_fft_snapshot(&mut self, snapshot: &TelemetryFftSnapshot) {
        let bands = snapshot.compress_log_bands_64();
        let peaks = snapshot.compress_peak_hold_log_bands::<PANEL_SPECTRUM_BAND_COUNT>(
            DEFAULT_LOG_MIN_HZ,
            DEFAULT_LOG_MAX_HZ,
        );
        self.ingest_raw_bands(&bands, Some(&peaks), snapshot.sequence);
    }

    pub fn reset_peak_hold(&mut self) {
        self.peak_hold_db = self.smoothed_db;
    }

    pub fn clear(&mut self) {
        self.smoothed_db = [PANEL_SPECTRUM_FLOOR_DB; PANEL_SPECTRUM_BAND_COUNT];
        self.peak_hold_db = [PANEL_SPECTRUM_FLOOR_DB; PANEL_SPECTRUM_BAND_COUNT];
        self.has_signal = false;
        self.last_sequence = 0;
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DualSpectrumTelemetryState {
    pub mode: SpectrumOverlayMode,
    pub show_peak_hold: bool,
    pub pre_eq: SpectrumTrace64,
    pub post_eq: SpectrumTrace64,
}

impl Default for DualSpectrumTelemetryState {
    fn default() -> Self {
        Self {
            mode: SpectrumOverlayMode::DualCompare,
            show_peak_hold: true,
            pre_eq: SpectrumTrace64::default(),
            post_eq: SpectrumTrace64::default(),
        }
    }
}

impl DualSpectrumTelemetryState {
    pub fn ingest_pre_and_post(
        &mut self,
        pre_snapshot: &TelemetryFftSnapshot,
        post_snapshot: &TelemetryFftSnapshot,
    ) {
        self.pre_eq.ingest_fft_snapshot(pre_snapshot);
        self.post_eq.ingest_fft_snapshot(post_snapshot);
    }

    pub fn ingest_pre_with_eq_projection(
        &mut self,
        pre_snapshot: &TelemetryFftSnapshot,
        bands: &[EqBandSpec],
        sample_rate_hz: f64,
    ) {
        let pre_bands = pre_snapshot.compress_log_bands_64();
        let pre_peaks = pre_snapshot.compress_peak_hold_log_bands::<PANEL_SPECTRUM_BAND_COUNT>(
            DEFAULT_LOG_MIN_HZ,
            DEFAULT_LOG_MAX_HZ,
        );
        self.pre_eq
            .ingest_raw_bands(&pre_bands, Some(&pre_peaks), pre_snapshot.sequence);

        let mut post_bands = [PANEL_SPECTRUM_FLOOR_DB; PANEL_SPECTRUM_BAND_COUNT];
        let mut post_peaks = [PANEL_SPECTRUM_FLOOR_DB; PANEL_SPECTRUM_BAND_COUNT];
        for idx in 0..PANEL_SPECTRUM_BAND_COUNT {
            let freq = log_band_center_freq_hz(idx);
            let eq_delta_db =
                evaluate_panel_composite_response_db(bands, freq, sample_rate_hz) as f32;
            post_bands[idx] =
                sanitize_spectrum_db(sanitize_spectrum_db(pre_bands[idx]) + eq_delta_db);
            post_peaks[idx] =
                sanitize_spectrum_db(sanitize_spectrum_db(pre_peaks[idx]) + eq_delta_db);
        }
        self.post_eq
            .ingest_raw_bands(&post_bands, Some(&post_peaks), pre_snapshot.sequence);
    }

    pub fn reset_peak_hold(&mut self) {
        self.pre_eq.reset_peak_hold();
        self.post_eq.reset_peak_hold();
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynamicsOperatingPoint {
    pub input_db: f64,
    pub output_db: f64,
    pub gain_reduction_db: f32,
    pub peak_hold_db: f32,
    pub active: bool,
}

impl Default for DynamicsOperatingPoint {
    fn default() -> Self {
        Self {
            input_db: COMP_MIN_DB,
            output_db: COMP_MIN_DB,
            gain_reduction_db: 0.0,
            peak_hold_db: 0.0,
            active: false,
        }
    }
}

pub fn derive_operating_point_from_track_gr(
    snapshot: TrackGainReductionSnapshot,
    params: CompressorParams,
    measured_input_db: Option<f64>,
) -> (DynamicsOperatingPoint, GrHistorySample) {
    let clean = sanitize_compressor_params(params);
    let raw_gr = if snapshot.gain_reduction_db.is_finite() {
        snapshot
            .gain_reduction_db
            .abs()
            .clamp(0.0, GR_MAX_REDUCTION_DB)
    } else {
        0.0
    };
    let raw_peak = if snapshot.peak_hold_db.is_finite() {
        snapshot.peak_hold_db.abs().clamp(0.0, GR_MAX_REDUCTION_DB)
    } else {
        0.0
    };
    let peak_hold_db = raw_peak.max(raw_gr);

    let input_db = if let Some(measured) = measured_input_db
        && measured.is_finite()
    {
        measured.clamp(COMP_MIN_DB, COMP_MAX_DB)
    } else if snapshot.active && raw_gr > 0.01 {
        let slope = (1.0 - 1.0 / clean.ratio.max(1.01)).max(0.05);
        (clean.threshold_db + f64::from(raw_gr) / slope).clamp(COMP_MIN_DB, COMP_MAX_DB)
    } else if snapshot.active {
        (clean.threshold_db - 6.0).clamp(COMP_MIN_DB, COMP_MAX_DB)
    } else {
        COMP_MIN_DB
    };

    let output_db = if snapshot.active {
        let modeled = evaluate_compressor_output_db(input_db, clean);
        if raw_gr > 0.01 {
            (input_db - f64::from(raw_gr) + clean.makeup_gain_db).clamp(COMP_MIN_DB, COMP_MAX_DB)
        } else {
            modeled
        }
    } else {
        COMP_MIN_DB
    };

    let point = DynamicsOperatingPoint {
        input_db,
        output_db,
        gain_reduction_db: raw_gr,
        peak_hold_db,
        active: snapshot.active,
    };
    let sample = GrHistorySample::sanitized(
        (input_db as f32).max(GR_DISPLAY_FLOOR_DB),
        (output_db as f32).max(GR_DISPLAY_FLOOR_DB),
        raw_gr,
    );
    (point, sample)
}
