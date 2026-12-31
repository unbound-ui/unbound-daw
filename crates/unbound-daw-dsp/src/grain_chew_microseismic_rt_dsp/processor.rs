use super::config::{SILO_SPECTRUM_BINS, SiloRtDspConfig, SiloRtDspError, SiloRtTelemetry};
use super::filters::{
    BiquadFilter, DcBlocker, SpectrumFilterBank, flush_state, sanitize_input_sample,
};
use super::pulse_counter::{ChewPulseDetector, WallStickSlipDetector};

const SPECTRUM_POWER_FLOOR: f32 = 1.0e-12;
const SPECTRUM_MIN_DB: f32 = -120.0;
const SPECTRUM_MAX_DB: f32 = 20.0;
const ARCHING_ALERT_EVENT_MIN: u64 = 3;

pub struct GrainChewMicroseismicRtProcessor {
    config: SiloRtDspConfig,
    chew_hp: BiquadFilter,
    chew_lp: BiquadFilter,
    wall_dc: DcBlocker,
    wall_lp: BiquadFilter,
    spectrum_bank: SpectrumFilterBank,
    chew_detector: ChewPulseDetector,
    wall_detector: WallStickSlipDetector,
    rms_ema_alpha: f32,
    peak_decay: f32,
    chew_rms_sq_ema: f32,
    wall_rms_sq_ema: f32,
    wall_peak_accel: f32,
    chew_env: f32,
    chew_noise_floor: f32,
    chew_in_pulse: bool,
    chew_pulse_total: u64,
    wall_lp_state: [f32; 2],
    wall_in_event: bool,
    wall_event_total: u64,
    band_power_ema: [f32; SILO_SPECTRUM_BINS],
    sanitized_sample_count: u32,
    processed_samples: u64,
}

impl GrainChewMicroseismicRtProcessor {
    pub fn new(config: SiloRtDspConfig) -> Result<Self, SiloRtDspError> {
        config.validate()?;
        let chew_hp = BiquadFilter::highpass(config.sample_rate_hz, config.chew_band_low_hz);
        let chew_lp = BiquadFilter::lowpass(config.sample_rate_hz, config.chew_band_high_hz);
        let wall_dc = DcBlocker::new(config.sample_rate_hz, 2.0);
        let wall_lp = BiquadFilter::lowpass(config.sample_rate_hz, config.wall_seismic_high_hz);
        let spectrum_bank = SpectrumFilterBank::new(
            config.sample_rate_hz,
            config.wall_seismic_high_hz,
            config.chew_band_high_hz,
        );
        let chew_detector = ChewPulseDetector::new(config.sample_rate_hz);
        let wall_detector = WallStickSlipDetector::new(config.sample_rate_hz);
        let rms_ema_alpha = 1.0 - (-1.0 / (config.sample_rate_hz * 0.05)).exp();
        let peak_decay = (-1.0 / (config.sample_rate_hz * 1.0)).exp();

        Ok(Self {
            config,
            chew_hp,
            chew_lp,
            wall_dc,
            wall_lp,
            spectrum_bank,
            chew_detector,
            wall_detector,
            rms_ema_alpha,
            peak_decay,
            chew_rms_sq_ema: 0.0,
            wall_rms_sq_ema: 0.0,
            wall_peak_accel: 0.0,
            chew_env: 0.0,
            chew_noise_floor: 1.0e-4,
            chew_in_pulse: false,
            chew_pulse_total: 0,
            wall_lp_state: [0.0; 2],
            wall_in_event: false,
            wall_event_total: 0,
            band_power_ema: [0.0; SILO_SPECTRUM_BINS],
            sanitized_sample_count: 0,
            processed_samples: 0,
        })
    }

    pub fn config(&self) -> SiloRtDspConfig {
        self.config
    }

    pub fn reset(&mut self) {
        self.chew_hp.reset();
        self.chew_lp.reset();
        self.wall_dc.reset();
        self.wall_lp.reset();
        self.spectrum_bank.reset();
        self.chew_detector.reset();
        self.wall_detector.reset();
        self.chew_rms_sq_ema = 0.0;
        self.wall_rms_sq_ema = 0.0;
        self.wall_peak_accel = 0.0;
        self.chew_env = 0.0;
        self.chew_noise_floor = 1.0e-4;
        self.chew_in_pulse = false;
        self.chew_pulse_total = 0;
        self.wall_lp_state = [0.0; 2];
        self.wall_in_event = false;
        self.wall_event_total = 0;
        self.band_power_ema = [0.0; SILO_SPECTRUM_BINS];
        self.sanitized_sample_count = 0;
        self.processed_samples = 0;
    }

    pub fn process_dual_block(
        &mut self,
        grain_probe_in: &[f32],
        wall_accel_in: &[f32],
    ) -> Result<SiloRtTelemetry, SiloRtDspError> {
        if grain_probe_in.is_empty() || grain_probe_in.len() != wall_accel_in.len() {
            return Err(SiloRtDspError::InvalidDualChannelBuffer);
        }

        let mut chew_pulse_count_block = 0_u32;
        let rms_alpha = self.rms_ema_alpha;
        let one_minus_rms = 1.0 - rms_alpha;

        let mut idx = 0_usize;
        while idx < grain_probe_in.len() {
            let grain_clean =
                sanitize_input_sample(grain_probe_in[idx], &mut self.sanitized_sample_count);
            let wall_clean =
                sanitize_input_sample(wall_accel_in[idx], &mut self.sanitized_sample_count);

            let chew_hp_out = self.chew_hp.process_sample(grain_clean);
            let chew_band = self.chew_lp.process_sample(chew_hp_out);

            let wall_ac = self.wall_dc.process_sample(wall_clean);
            let wall_filtered = self.wall_lp.process_sample(wall_ac);
            self.wall_lp_state[1] = self.wall_lp_state[0];
            self.wall_lp_state[0] = wall_filtered;

            self.chew_rms_sq_ema = flush_state(
                one_minus_rms * self.chew_rms_sq_ema + rms_alpha * chew_band * chew_band,
            )
            .max(0.0);
            self.wall_rms_sq_ema = flush_state(
                one_minus_rms * self.wall_rms_sq_ema + rms_alpha * wall_filtered * wall_filtered,
            )
            .max(0.0);

            let decayed_peak = flush_state(self.wall_peak_accel * self.peak_decay);
            self.wall_peak_accel = decayed_peak.max(wall_filtered.abs());

            if self.chew_detector.process_sample(
                chew_band,
                self.config.chew_threshold_factor,
                self.config.noise_floor_ema_alpha,
                &mut self.chew_env,
                &mut self.chew_noise_floor,
                &mut self.chew_in_pulse,
            ) {
                self.chew_pulse_total = self.chew_pulse_total.saturating_add(1);
                chew_pulse_count_block = chew_pulse_count_block.saturating_add(1);
            }

            if self.wall_detector.process_sample(
                wall_filtered,
                self.config.stick_slip_accel_threshold,
                &mut self.wall_in_event,
            ) {
                self.wall_event_total = self.wall_event_total.saturating_add(1);
            }

            self.spectrum_bank
                .update_sample(chew_band, wall_filtered, &mut self.band_power_ema);

            self.processed_samples = self.processed_samples.saturating_add(1);
            idx += 1;
        }

        let elapsed_min = (self.processed_samples as f32) / (self.config.sample_rate_hz * 60.0);
        let chew_pulse_rate_per_min = if elapsed_min > 0.0 {
            (self.chew_pulse_total as f32) / elapsed_min
        } else {
            0.0
        };

        let mut spectrum_bins_db = [SPECTRUM_MIN_DB; SILO_SPECTRUM_BINS];
        let mut bin = 0_usize;
        while bin < SILO_SPECTRUM_BINS {
            let power = self.band_power_ema[bin].max(SPECTRUM_POWER_FLOOR);
            let db = (10.0 * power.log10()).clamp(SPECTRUM_MIN_DB, SPECTRUM_MAX_DB);
            spectrum_bins_db[bin] = if db.is_finite() { db } else { SPECTRUM_MIN_DB };
            bin += 1;
        }

        let arching_alert_active = self.wall_event_total >= ARCHING_ALERT_EVENT_MIN
            || self.wall_peak_accel >= self.config.stick_slip_accel_threshold * 1.25;

        let stick_slip_event_count = u32::try_from(self.wall_event_total).unwrap_or(u32::MAX);

        Ok(SiloRtTelemetry {
            chew_band_rms: self.chew_rms_sq_ema.sqrt(),
            chew_noise_floor: self.chew_noise_floor,
            chew_pulse_count_block,
            chew_pulse_rate_per_min,
            wall_microseismic_rms: self.wall_rms_sq_ema.sqrt(),
            wall_peak_accel: self.wall_peak_accel,
            stick_slip_event_count,
            arching_alert_active,
            spectrum_bins_db,
            sanitized_sample_count: self.sanitized_sample_count,
            processed_samples: self.processed_samples,
        })
    }
}
