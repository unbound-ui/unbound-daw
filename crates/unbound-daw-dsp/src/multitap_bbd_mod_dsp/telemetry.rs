use super::plan_dto::{MODFX_DSP_MAX_TAPS, sanitize_f32, sanitize_f64};

pub const MODFX_LISSAJOUS_POINTS: usize = 64;
pub const MODFX_FREQ_RESPONSE_BINS: usize = 48;

#[derive(Clone, Copy, Debug)]
pub struct ModFxTelemetrySnapshot {
    pub input_peak_l: f32,
    pub input_peak_r: f32,
    pub wet_peak_l: f32,
    pub wet_peak_r: f32,
    pub ducking_gain_reduction_db: f32,
    pub stereo_correlation: f32,
    pub tap_live_levels: [f32; MODFX_DSP_MAX_TAPS],
    pub feedback_filter_mag_db: [f32; MODFX_FREQ_RESPONSE_BINS],
    pub lissajous_x: [f32; MODFX_LISSAJOUS_POINTS],
    pub lissajous_y: [f32; MODFX_LISSAJOUS_POINTS],
    pub lfo_phase_norm: [f32; 2],
}

impl Default for ModFxTelemetrySnapshot {
    fn default() -> Self {
        Self {
            input_peak_l: 0.0,
            input_peak_r: 0.0,
            wet_peak_l: 0.0,
            wet_peak_r: 0.0,
            ducking_gain_reduction_db: 0.0,
            stereo_correlation: 0.0,
            tap_live_levels: [0.0; MODFX_DSP_MAX_TAPS],
            feedback_filter_mag_db: [0.0; MODFX_FREQ_RESPONSE_BINS],
            lissajous_x: [0.0; MODFX_LISSAJOUS_POINTS],
            lissajous_y: [0.0; MODFX_LISSAJOUS_POINTS],
            lfo_phase_norm: [0.0; 2],
        }
    }
}

pub(crate) struct TelemetryCollector {
    peak_decay: f64,
    corr_alpha: f64,
    input_peak_l: f64,
    input_peak_r: f64,
    wet_peak_l: f64,
    wet_peak_r: f64,
    ducking_gr_db: f64,
    corr_lr: f64,
    corr_ll: f64,
    corr_rr: f64,
    tap_levels: [f64; MODFX_DSP_MAX_TAPS],
    filter_mag_db: [f32; MODFX_FREQ_RESPONSE_BINS],
    lissajous_x: [f32; MODFX_LISSAJOUS_POINTS],
    lissajous_y: [f32; MODFX_LISSAJOUS_POINTS],
    lissajous_pos: usize,
    lfo_phase_norm: [f32; 2],
}

impl TelemetryCollector {
    pub(crate) fn new(sample_rate: f64) -> Self {
        let sr = sample_rate.max(1.0);
        let peak_decay = (-1.0 / (0.12 * sr)).exp();
        let corr_alpha = 1.0 - (-1.0 / (0.05 * sr)).exp();
        Self {
            peak_decay,
            corr_alpha,
            input_peak_l: 0.0,
            input_peak_r: 0.0,
            wet_peak_l: 0.0,
            wet_peak_r: 0.0,
            ducking_gr_db: 0.0,
            corr_lr: 0.0,
            corr_ll: 0.0,
            corr_rr: 0.0,
            tap_levels: [0.0; MODFX_DSP_MAX_TAPS],
            filter_mag_db: [0.0; MODFX_FREQ_RESPONSE_BINS],
            lissajous_x: [0.0; MODFX_LISSAJOUS_POINTS],
            lissajous_y: [0.0; MODFX_LISSAJOUS_POINTS],
            lissajous_pos: 0,
            lfo_phase_norm: [0.0; 2],
        }
    }

    pub(crate) fn reset(&mut self) {
        self.input_peak_l = 0.0;
        self.input_peak_r = 0.0;
        self.wet_peak_l = 0.0;
        self.wet_peak_r = 0.0;
        self.ducking_gr_db = 0.0;
        self.corr_lr = 0.0;
        self.corr_ll = 0.0;
        self.corr_rr = 0.0;
        self.tap_levels = [0.0; MODFX_DSP_MAX_TAPS];
        self.lissajous_x = [0.0; MODFX_LISSAJOUS_POINTS];
        self.lissajous_y = [0.0; MODFX_LISSAJOUS_POINTS];
        self.lissajous_pos = 0;
        self.lfo_phase_norm = [0.0; 2];
    }

    pub(crate) fn set_filter_mag_db(&mut self, bins: [f32; MODFX_FREQ_RESPONSE_BINS]) {
        self.filter_mag_db = bins;
    }

    #[inline]
    pub(crate) fn observe_sample(
        &mut self,
        in_lr: (f64, f64),
        wet_lr: (f64, f64),
        ducking_gr_db: f64,
        tap_abs: &[f64; MODFX_DSP_MAX_TAPS],
        lfo_phase_norm: [f32; 2],
    ) {
        let (in_l, in_r) = in_lr;
        let (wet_l, wet_r) = wet_lr;
        self.input_peak_l = sanitize_f64((self.input_peak_l * self.peak_decay).max(in_l.abs()));
        self.input_peak_r = sanitize_f64((self.input_peak_r * self.peak_decay).max(in_r.abs()));
        self.wet_peak_l = sanitize_f64((self.wet_peak_l * self.peak_decay).max(wet_l.abs()));
        self.wet_peak_r = sanitize_f64((self.wet_peak_r * self.peak_decay).max(wet_r.abs()));
        self.ducking_gr_db = sanitize_f64(ducking_gr_db);

        let a = self.corr_alpha;
        self.corr_lr = sanitize_f64(self.corr_lr + a * (wet_l * wet_r - self.corr_lr));
        self.corr_ll = sanitize_f64(self.corr_ll + a * (wet_l * wet_l - self.corr_ll));
        self.corr_rr = sanitize_f64(self.corr_rr + a * (wet_r * wet_r - self.corr_rr));

        for (slot, &val) in self.tap_levels.iter_mut().zip(tap_abs.iter()) {
            *slot = sanitize_f64((*slot * self.peak_decay).max(val));
        }

        self.lissajous_x[self.lissajous_pos] = sanitize_f32(wet_l as f32);
        self.lissajous_y[self.lissajous_pos] = sanitize_f32(wet_r as f32);
        self.lissajous_pos = (self.lissajous_pos + 1) & (MODFX_LISSAJOUS_POINTS - 1);
        self.lfo_phase_norm = [
            sanitize_f32(lfo_phase_norm[0]),
            sanitize_f32(lfo_phase_norm[1]),
        ];
    }

    pub(crate) fn snapshot(&self) -> ModFxTelemetrySnapshot {
        let denom = (self.corr_ll * self.corr_rr).sqrt();
        let stereo_correlation = if denom > 1e-12 {
            (self.corr_lr / denom).clamp(-1.0, 1.0) as f32
        } else {
            0.0
        };

        let mut tap_live_levels = [0.0_f32; MODFX_DSP_MAX_TAPS];
        for (dst, &src) in tap_live_levels.iter_mut().zip(self.tap_levels.iter()) {
            *dst = sanitize_f32(src as f32);
        }

        let mut lx = [0.0_f32; MODFX_LISSAJOUS_POINTS];
        let mut ly = [0.0_f32; MODFX_LISSAJOUS_POINTS];
        for i in 0..MODFX_LISSAJOUS_POINTS {
            let idx = (self.lissajous_pos + i) & (MODFX_LISSAJOUS_POINTS - 1);
            lx[i] = self.lissajous_x[idx];
            ly[i] = self.lissajous_y[idx];
        }

        ModFxTelemetrySnapshot {
            input_peak_l: sanitize_f32(self.input_peak_l as f32),
            input_peak_r: sanitize_f32(self.input_peak_r as f32),
            wet_peak_l: sanitize_f32(self.wet_peak_l as f32),
            wet_peak_r: sanitize_f32(self.wet_peak_r as f32),
            ducking_gain_reduction_db: sanitize_f32(self.ducking_gr_db as f32),
            stereo_correlation: sanitize_f32(stereo_correlation),
            tap_live_levels,
            feedback_filter_mag_db: self.filter_mag_db,
            lissajous_x: lx,
            lissajous_y: ly,
            lfo_phase_norm: self.lfo_phase_norm,
        }
    }
}
