use crate::lpbf_keyhole_spatter_rt_dsp::goertzel_bank::{
    MIN_DB_FLOOR, compute_goertzel_coeffs, finalize_band_energies, sanitize_positive,
    sanitize_sample, step_goertzel,
};
use crate::lpbf_keyhole_spatter_rt_dsp::spatter_recoater::{
    compute_envelope_kurtosis, count_spatter_bursts, detect_recoater_impact,
};

pub const LPBF_DSP_NUM_BANDS: usize = 4;
pub const LPBF_DSP_FRAME_SIZE: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RtMeltRegimeFlag {
    Conduction,
    Transition,
    KeyholeAlert,
    LackOfFusionAlert,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LpbfDspConfig {
    pub sample_rate_hz: f32,
    pub band_center_hz: [f32; LPBF_DSP_NUM_BANDS],
    pub keyhole_ratio_threshold: f32,
    pub lof_energy_floor_db: f32,
    pub spatter_kurtosis_threshold: f32,
    pub recoater_impact_threshold: f32,
    pub smoothing_alpha: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LpbfRtTelemetryFrame {
    pub airborne_rms: f32,
    pub substrate_ae_rms: f32,
    pub band_energies_db: [f32; LPBF_DSP_NUM_BANDS],
    pub keyhole_band_ratio: f32,
    pub envelope_kurtosis: f32,
    pub spatter_burst_count: u32,
    pub recoater_impact_detected: bool,
    pub keyhole_probability: f32,
    pub regime_flag: RtMeltRegimeFlag,
}

#[derive(Debug, Clone, Copy)]
pub struct LpbfKeyholeSpatterRtProcessor {
    config: LpbfDspConfig,
    goertzel_coeff: [f32; LPBF_DSP_NUM_BANDS],
    s_prev1: [f32; LPBF_DSP_NUM_BANDS],
    s_prev2: [f32; LPBF_DSP_NUM_BANDS],
    sample_counter: usize,
    smoothed_airborne_rms: f32,
    smoothed_ae_rms: f32,
    smoothed_keyhole_ratio: f32,
    spatter_cooldown_samples: u32,
    last_frame: LpbfRtTelemetryFrame,
}

fn empty_telemetry_frame() -> LpbfRtTelemetryFrame {
    LpbfRtTelemetryFrame {
        airborne_rms: 0.0,
        substrate_ae_rms: 0.0,
        band_energies_db: [MIN_DB_FLOOR; LPBF_DSP_NUM_BANDS],
        keyhole_band_ratio: 0.0,
        envelope_kurtosis: 0.0,
        spatter_burst_count: 0,
        recoater_impact_detected: false,
        keyhole_probability: 0.0,
        regime_flag: RtMeltRegimeFlag::Conduction,
    }
}

fn sanitize_config(mut config: LpbfDspConfig) -> LpbfDspConfig {
    config.sample_rate_hz = sanitize_positive(config.sample_rate_hz, 48_000.0);
    config.keyhole_ratio_threshold = if config.keyhole_ratio_threshold.is_finite() {
        config.keyhole_ratio_threshold.clamp(0.05, 0.99)
    } else {
        0.55
    };
    config.lof_energy_floor_db = if config.lof_energy_floor_db.is_finite() {
        config.lof_energy_floor_db.clamp(MIN_DB_FLOOR, 60.0)
    } else {
        -60.0
    };
    config.spatter_kurtosis_threshold =
        sanitize_positive(config.spatter_kurtosis_threshold, 6.0).clamp(1.5, 200.0);
    config.recoater_impact_threshold =
        sanitize_positive(config.recoater_impact_threshold, 0.45).clamp(1.0e-4, 1.0e4);
    config.smoothing_alpha = if config.smoothing_alpha.is_finite() {
        config.smoothing_alpha.clamp(0.0, 1.0)
    } else {
        0.5
    };
    config
}

fn ema(prev: f32, current: f32, alpha: f32) -> f32 {
    let next = alpha * current + (1.0 - alpha) * prev;
    if next.is_finite() { next } else { current }
}

impl LpbfKeyholeSpatterRtProcessor {
    pub fn new(config: LpbfDspConfig) -> Self {
        let clean_config = sanitize_config(config);
        let goertzel_coeff =
            compute_goertzel_coeffs(clean_config.sample_rate_hz, clean_config.band_center_hz);
        Self {
            config: clean_config,
            goertzel_coeff,
            s_prev1: [0.0; LPBF_DSP_NUM_BANDS],
            s_prev2: [0.0; LPBF_DSP_NUM_BANDS],
            sample_counter: 0,
            smoothed_airborne_rms: 0.0,
            smoothed_ae_rms: 0.0,
            smoothed_keyhole_ratio: 0.0,
            spatter_cooldown_samples: 0,
            last_frame: empty_telemetry_frame(),
        }
    }

    pub fn reset(&mut self) {
        self.s_prev1 = [0.0; LPBF_DSP_NUM_BANDS];
        self.s_prev2 = [0.0; LPBF_DSP_NUM_BANDS];
        self.sample_counter = 0;
        self.smoothed_airborne_rms = 0.0;
        self.smoothed_ae_rms = 0.0;
        self.smoothed_keyhole_ratio = 0.0;
        self.spatter_cooldown_samples = 0;
        self.last_frame = empty_telemetry_frame();
    }

    pub fn process_block(
        &mut self,
        airborne_ultrasound: &[f32],
        substrate_ae: &[f32],
    ) -> LpbfRtTelemetryFrame {
        let len = airborne_ultrasound.len().min(substrate_ae.len());
        if len == 0 {
            return self.last_frame;
        }

        self.s_prev1 = [0.0; LPBF_DSP_NUM_BANDS];
        self.s_prev2 = [0.0; LPBF_DSP_NUM_BANDS];

        let mut airborne_sum_sq = 0.0_f32;
        let mut ae_sum_sq = 0.0_f32;

        let mut idx = 0;
        while idx < len {
            let air = sanitize_sample(airborne_ultrasound[idx]);
            let ae = sanitize_sample(substrate_ae[idx]);
            airborne_sum_sq += air * air;
            ae_sum_sq += ae * ae;
            let combined = 0.5 * (air + ae);
            step_goertzel(
                &self.goertzel_coeff,
                &mut self.s_prev1,
                &mut self.s_prev2,
                combined,
            );
            idx += 1;
        }

        self.sample_counter = self.sample_counter.wrapping_add(len);

        let inv_n = 1.0 / (len as f32);
        let raw_air_rms = (airborne_sum_sq * inv_n).max(0.0).sqrt();
        let raw_ae_rms = (ae_sum_sq * inv_n).max(0.0).sqrt();

        let (band_energies_db, raw_keyhole_ratio, total_db) =
            finalize_band_energies(&self.goertzel_coeff, &self.s_prev1, &self.s_prev2, len);

        let alpha = self.config.smoothing_alpha;
        self.smoothed_airborne_rms = ema(self.smoothed_airborne_rms, raw_air_rms, alpha);
        self.smoothed_ae_rms = ema(self.smoothed_ae_rms, raw_ae_rms, alpha);
        self.smoothed_keyhole_ratio = ema(self.smoothed_keyhole_ratio, raw_keyhole_ratio, alpha);

        let (envelope_kurtosis, spike_threshold, peak_env) =
            compute_envelope_kurtosis(airborne_ultrasound, len);

        let spatter_burst_count =
            if envelope_kurtosis >= self.config.spatter_kurtosis_threshold && peak_env > 1.0e-4 {
                count_spatter_bursts(
                    airborne_ultrasound,
                    len,
                    self.config.sample_rate_hz,
                    spike_threshold,
                    &mut self.spatter_cooldown_samples,
                )
            } else {
                let dec = (len as u32).min(self.spatter_cooldown_samples);
                self.spatter_cooldown_samples -= dec;
                0
            };

        let recoater_impact_detected = detect_recoater_impact(
            substrate_ae,
            len,
            self.config.sample_rate_hz,
            self.config.recoater_impact_threshold,
        );

        let kh_thresh = self.config.keyhole_ratio_threshold;
        let keyhole_probability = (self.smoothed_keyhole_ratio / kh_thresh).clamp(0.0, 1.0);
        let regime_flag = if total_db < self.config.lof_energy_floor_db {
            RtMeltRegimeFlag::LackOfFusionAlert
        } else if self.smoothed_keyhole_ratio >= kh_thresh {
            RtMeltRegimeFlag::KeyholeAlert
        } else if self.smoothed_keyhole_ratio >= kh_thresh * 0.6 {
            RtMeltRegimeFlag::Transition
        } else {
            RtMeltRegimeFlag::Conduction
        };

        let frame = LpbfRtTelemetryFrame {
            airborne_rms: if self.smoothed_airborne_rms.is_finite() {
                self.smoothed_airborne_rms
            } else {
                0.0
            },
            substrate_ae_rms: if self.smoothed_ae_rms.is_finite() {
                self.smoothed_ae_rms
            } else {
                0.0
            },
            band_energies_db,
            keyhole_band_ratio: if self.smoothed_keyhole_ratio.is_finite() {
                self.smoothed_keyhole_ratio.clamp(0.0, 1.0)
            } else {
                0.0
            },
            envelope_kurtosis: if envelope_kurtosis.is_finite() {
                envelope_kurtosis
            } else {
                0.0
            },
            spatter_burst_count,
            recoater_impact_detected,
            keyhole_probability: if keyhole_probability.is_finite() {
                keyhole_probability
            } else {
                0.0
            },
            regime_flag,
        };

        self.last_frame = frame;
        frame
    }

    pub fn last_telemetry(&self) -> LpbfRtTelemetryFrame {
        self.last_frame
    }
}
