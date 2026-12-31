use super::config::{
    ThermoacousticDspError, ThermoacousticRtConfig, ThermoacousticRtTelemetry, sanitize_sample,
    validate_config,
};
use super::modal_iq::ModalIqBank;
use super::rayleigh_meter::RayleighMeter;

const GROWTH_RATE_AMP_FLOOR: f32 = 1.0e-6;
const GROWTH_RATE_CLAMP: f32 = 100.0;

pub struct ThermoacousticRayleighRtProcessor {
    config: ThermoacousticRtConfig,
    modal_iq: ModalIqBank,
    rayleigh_meter: RayleighMeter,
    prev_dominant_rms: f32,
    sanitized_sample_count: u32,
    processed_samples: u64,
}

impl ThermoacousticRayleighRtProcessor {
    pub fn new(config: ThermoacousticRtConfig) -> Result<Self, ThermoacousticDspError> {
        validate_config(&config)?;
        Ok(Self {
            config,
            modal_iq: ModalIqBank::new(),
            rayleigh_meter: RayleighMeter::new(),
            prev_dominant_rms: 0.0,
            sanitized_sample_count: 0,
            processed_samples: 0,
        })
    }

    pub fn reset(&mut self) {
        self.modal_iq.reset();
        self.rayleigh_meter.reset();
        self.prev_dominant_rms = 0.0;
        self.sanitized_sample_count = 0;
        self.processed_samples = 0;
    }

    pub fn process_dual_block(
        &mut self,
        pressure_kpa_in: &[f32],
        heat_release_in: &[f32],
    ) -> Result<ThermoacousticRtTelemetry, ThermoacousticDspError> {
        if pressure_kpa_in.is_empty() || pressure_kpa_in.len() != heat_release_in.len() {
            return Err(ThermoacousticDspError::InvalidDualChannelBuffer);
        }

        let rayleigh_alpha = self.config.rayleigh_window_alpha;
        for (&raw_p, &raw_q) in pressure_kpa_in.iter().zip(heat_release_in.iter()) {
            let (p, p_sanitized) = sanitize_sample(raw_p);
            let (q, q_sanitized) = sanitize_sample(raw_q);
            if p_sanitized {
                self.sanitized_sample_count = self.sanitized_sample_count.saturating_add(1);
            }
            if q_sanitized {
                self.sanitized_sample_count = self.sanitized_sample_count.saturating_add(1);
            }
            self.modal_iq.step_sample(&self.config, p, q);
            self.rayleigh_meter.step_sample(rayleigh_alpha, p, q);
            self.processed_samples = self.processed_samples.saturating_add(1);
        }

        let snap = self.rayleigh_meter.snapshot(&self.config, &self.modal_iq);
        let dt = pressure_kpa_in.len() as f32 / self.config.sample_rate_hz;
        let lco_growth_rate_per_s = if self.prev_dominant_rms > GROWTH_RATE_AMP_FLOOR
            && snap.dominant_mode_kpa_rms > GROWTH_RATE_AMP_FLOOR
            && dt > 0.0
        {
            ((snap.dominant_mode_kpa_rms / self.prev_dominant_rms).ln() / dt)
                .clamp(-GROWTH_RATE_CLAMP, GROWTH_RATE_CLAMP)
        } else {
            0.0
        };
        self.prev_dominant_rms = snap.dominant_mode_kpa_rms;

        let dom_rayleigh = snap.mode_rayleigh_index[snap.dominant_mode_index];
        let rayleigh_high = snap.global_rayleigh_index >= self.config.rayleigh_alert_threshold
            || dom_rayleigh >= self.config.rayleigh_alert_threshold;
        let pressure_warn = snap.broadband_pressure_kpa_rms >= self.config.pressure_warn_kpa_rms
            || snap.dominant_mode_kpa_rms >= self.config.pressure_warn_kpa_rms;
        let pressure_trip = snap.broadband_pressure_kpa_rms >= self.config.pressure_trip_kpa_rms
            || snap.dominant_mode_kpa_rms >= self.config.pressure_trip_kpa_rms;

        let trip_alert_active = pressure_trip && rayleigh_high;
        let precursor_alert_active = (pressure_warn && rayleigh_high) || trip_alert_active;

        Ok(ThermoacousticRtTelemetry {
            broadband_pressure_kpa_rms: snap.broadband_pressure_kpa_rms,
            dominant_mode_index: snap.dominant_mode_index,
            dominant_mode_kpa_rms: snap.dominant_mode_kpa_rms,
            mode_amplitudes_kpa_rms: snap.mode_amplitudes_kpa_rms,
            mode_rayleigh_index: snap.mode_rayleigh_index,
            mode_phase_lag_deg: snap.mode_phase_lag_deg,
            global_rayleigh_index: snap.global_rayleigh_index,
            lco_growth_rate_per_s,
            precursor_alert_active,
            trip_alert_active,
            spectrum_bins_db: snap.spectrum_bins_db,
            sanitized_sample_count: self.sanitized_sample_count,
            processed_samples: self.processed_samples,
        })
    }
}
