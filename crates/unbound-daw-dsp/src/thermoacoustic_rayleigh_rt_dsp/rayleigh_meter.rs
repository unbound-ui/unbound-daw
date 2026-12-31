use super::config::{COMBUSTOR_SPECTRUM_BINS, MAX_RT_COMBUSTOR_MODES, ThermoacousticRtConfig};
use super::modal_iq::ModalIqBank;

const SQRT_2: f32 = core::f32::consts::SQRT_2;
const EPS_MAG_SQ: f32 = 1.0e-18;
const DB_FLOOR: f32 = -120.0;
const DB_CEIL: f32 = 60.0;
const AMP_FLOOR: f32 = 1.0e-6;

#[derive(Debug, Clone, Copy)]
pub(crate) struct RayleighMetricsSnapshot {
    pub(crate) broadband_pressure_kpa_rms: f32,
    pub(crate) dominant_mode_index: usize,
    pub(crate) dominant_mode_kpa_rms: f32,
    pub(crate) mode_amplitudes_kpa_rms: [f32; MAX_RT_COMBUSTOR_MODES],
    pub(crate) mode_rayleigh_index: [f32; MAX_RT_COMBUSTOR_MODES],
    pub(crate) mode_phase_lag_deg: [f32; MAX_RT_COMBUSTOR_MODES],
    pub(crate) global_rayleigh_index: f32,
    pub(crate) spectrum_bins_db: [f32; COMBUSTOR_SPECTRUM_BINS],
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct RayleighMeter {
    cross_pq_s1: f32,
    power_p_s1: f32,
    power_q_s1: f32,
    pub(crate) cross_pq_ema: f32,
    pub(crate) power_p_ema: f32,
    pub(crate) power_q_ema: f32,
}

impl RayleighMeter {
    pub(crate) fn new() -> Self {
        Self {
            cross_pq_s1: 0.0,
            power_p_s1: 0.0,
            power_q_s1: 0.0,
            cross_pq_ema: 0.0,
            power_p_ema: 0.0,
            power_q_ema: 0.0,
        }
    }

    pub(crate) fn reset(&mut self) {
        self.cross_pq_s1 = 0.0;
        self.power_p_s1 = 0.0;
        self.power_q_s1 = 0.0;
        self.cross_pq_ema = 0.0;
        self.power_p_ema = 0.0;
        self.power_q_ema = 0.0;
    }

    #[inline]
    pub(crate) fn step_sample(&mut self, alpha: f32, p: f32, q: f32) {
        let pq = p * q;
        let pp = p * p;
        let qq = q * q;
        self.cross_pq_s1 += alpha * (pq - self.cross_pq_s1);
        self.power_p_s1 += alpha * (pp - self.power_p_s1);
        self.power_q_s1 += alpha * (qq - self.power_q_s1);
        self.cross_pq_ema += alpha * (self.cross_pq_s1 - self.cross_pq_ema);
        self.power_p_ema += alpha * (self.power_p_s1 - self.power_p_ema);
        self.power_q_ema += alpha * (self.power_q_s1 - self.power_q_ema);
    }

    pub(crate) fn snapshot(
        &self,
        config: &ThermoacousticRtConfig,
        iq: &ModalIqBank,
    ) -> RayleighMetricsSnapshot {
        let broadband_rms = self.power_p_ema.max(0.0).sqrt();
        let denom = (self.power_p_ema.max(0.0) * self.power_q_ema.max(0.0)).sqrt();
        let global_rayleigh_index = if denom > EPS_MAG_SQ {
            (self.cross_pq_ema / denom).clamp(-1.0, 1.0)
        } else {
            0.0
        };

        let mut mode_amplitudes_kpa_rms = [0.0_f32; MAX_RT_COMBUSTOR_MODES];
        let mut mode_rayleigh_index = [0.0_f32; MAX_RT_COMBUSTOR_MODES];
        let mut mode_phase_lag_deg = [0.0_f32; MAX_RT_COMBUSTOR_MODES];
        let mut dominant_mode_index = 0_usize;
        let mut dominant_mode_kpa_rms = 0.0_f32;

        let noise_db = amplitude_to_db(broadband_rms * 0.05);
        let mut spectrum_bins_db = [noise_db; COMBUSTOR_SPECTRUM_BINS];
        let mut bin_populated = [false; COMBUSTOR_SPECTRUM_BINS];
        let nyquist = config.sample_rate_hz * 0.5;

        for idx in 0..config.active_mode_count {
            let pr = iq.p_iq_re[idx];
            let pi = iq.p_iq_im[idx];
            let qr = iq.q_iq_re[idx];
            let qi = iq.q_iq_im[idx];

            let p_mag_sq = pr * pr + pi * pi;
            let q_mag_sq = qr * qr + qi * qi;
            let p_mag = p_mag_sq.sqrt();
            let mode_rms = p_mag * SQRT_2;
            mode_amplitudes_kpa_rms[idx] = mode_rms;

            let cross_denom = (p_mag_sq * q_mag_sq).sqrt();
            if cross_denom > EPS_MAG_SQ {
                let cross_re = pr * qr + pi * qi;
                let cross_im = pi * qr - pr * qi;
                mode_rayleigh_index[idx] = (cross_re / cross_denom).clamp(-1.0, 1.0);
                mode_phase_lag_deg[idx] = cross_im.atan2(cross_re).to_degrees();
            }

            if mode_rms > dominant_mode_kpa_rms {
                dominant_mode_kpa_rms = mode_rms;
                dominant_mode_index = idx;
            }

            let norm_bin = ((config.mode_center_freqs_hz[idx] / nyquist)
                * COMBUSTOR_SPECTRUM_BINS as f32)
                .floor();
            let bin = (norm_bin as usize).min(COMBUSTOR_SPECTRUM_BINS - 1);
            let mode_db = amplitude_to_db(mode_rms);
            if !bin_populated[bin] || mode_db > spectrum_bins_db[bin] {
                spectrum_bins_db[bin] = mode_db;
                bin_populated[bin] = true;
            }
        }

        RayleighMetricsSnapshot {
            broadband_pressure_kpa_rms: broadband_rms,
            dominant_mode_index,
            dominant_mode_kpa_rms,
            mode_amplitudes_kpa_rms,
            mode_rayleigh_index,
            mode_phase_lag_deg,
            global_rayleigh_index,
            spectrum_bins_db,
        }
    }
}

#[inline]
fn amplitude_to_db(amp: f32) -> f32 {
    (20.0 * amp.max(AMP_FLOOR).log10()).clamp(DB_FLOOR, DB_CEIL)
}
