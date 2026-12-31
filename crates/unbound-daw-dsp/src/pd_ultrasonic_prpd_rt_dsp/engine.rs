use super::bandpass::UltrasonicBandpass;
use super::envelope_detector::{ChannelPulseDetector, TdoaHistoryRing};
use super::params::{
    DSP_MAX_SENSORS, PdDspError, PdTelemetrySnapshot, PdUltrasonicParams, sanitize_finite,
    sanitize_sample, wrap_phase_deg, wrap_phase_deg_f64,
};
use super::prpd_accumulator::PrpdAccumulator;

pub struct PdUltrasonicPrpdDsp {
    sample_rate_hz: f32,
    params: PdUltrasonicParams,
    filters: [UltrasonicBandpass; DSP_MAX_SENSORS],
    detectors: [ChannelPulseDetector; DSP_MAX_SENSORS],
    tdoa: TdoaHistoryRing,
    accumulator: PrpdAccumulator,
    instantaneous_phase_deg: f32,
}

impl PdUltrasonicPrpdDsp {
    pub fn new(sample_rate_hz: f32) -> Self {
        let sr = if sample_rate_hz.is_finite() && sample_rate_hz >= 1_000.0 {
            sample_rate_hz
        } else {
            192_000.0
        };
        let params = PdUltrasonicParams::default().sanitized(sr);
        let filter = UltrasonicBandpass::new(sr, params.highpass_hz, params.lowpass_hz);
        Self {
            sample_rate_hz: sr,
            params,
            filters: [filter; DSP_MAX_SENSORS],
            detectors: [ChannelPulseDetector::default(); DSP_MAX_SENSORS],
            tdoa: TdoaHistoryRing::default(),
            accumulator: PrpdAccumulator::default(),
            instantaneous_phase_deg: 0.0,
        }
    }

    pub fn reset(&mut self) {
        for filter in &mut self.filters {
            filter.reset();
        }
        for detector in &mut self.detectors {
            detector.reset();
        }
        self.tdoa.reset();
        self.accumulator.reset();
        self.instantaneous_phase_deg = 0.0;
    }

    pub fn update_params(&mut self, params: &PdUltrasonicParams) {
        let sanitized = params.sanitized(self.sample_rate_hz);
        self.params = sanitized;
        for filter in &mut self.filters {
            filter.configure(
                self.sample_rate_hz,
                sanitized.highpass_hz,
                sanitized.lowpass_hz,
            );
        }
    }

    pub fn try_update_params(&mut self, params: &PdUltrasonicParams) -> Result<(), PdDspError> {
        params.validate(self.sample_rate_hz)?;
        self.update_params(params);
        Ok(())
    }

    pub fn process_block(&mut self, sensor_channels: &mut [&mut [f32]], sync_phase_deg: f32) {
        let active_channels = sensor_channels.len().min(DSP_MAX_SENSORS);
        if active_channels == 0 {
            return;
        }

        let mut block_len = usize::MAX;
        for ch in sensor_channels.iter().take(active_channels) {
            block_len = block_len.min(ch.len());
        }
        if block_len == 0 || block_len == usize::MAX {
            return;
        }

        let base_phase = sanitize_finite(sync_phase_deg, self.instantaneous_phase_deg) as f64;
        let offset_deg = self.params.phase_offset_deg as f64;
        let deg_per_sample =
            (self.params.grid_freq.hz_f64() * 360.0) / (self.sample_rate_hz as f64);
        let min_sep_samples =
            ((self.params.min_pulse_separation_us as f64) * 1.0e-6 * (self.sample_rate_hz as f64))
                .round()
                .max(1.0) as usize;

        #[allow(clippy::needless_range_loop)]
        for i in 0..block_len {
            let phase_deg =
                wrap_phase_deg_f64(base_phase + (i as f64) * deg_per_sample + offset_deg) as f32;
            self.instantaneous_phase_deg = phase_deg;
            self.accumulator.record_sample();

            let mut frame = [0.0_f32; DSP_MAX_SENSORS];
            for ch in 0..active_channels {
                let raw = sanitize_sample(sensor_channels[ch][i]);
                let filtered = self.filters[ch].process_sample(raw);
                sensor_channels[ch][i] = filtered;
                frame[ch] = filtered;

                if let Some(event) = self.detectors[ch].process_sample(
                    filtered,
                    phase_deg,
                    ch as u8,
                    self.params.noise_gate_mv,
                    self.params.calibration_pc_per_mv,
                    min_sep_samples,
                    self.params.decay_factor,
                ) {
                    self.accumulator
                        .record_pulse(event, self.params.max_charge_pc);
                }
            }
            self.tdoa.push_frame(frame);
        }

        self.tdoa
            .estimate_delays(self.sample_rate_hz, active_channels);
    }

    pub fn process_single_channel(&mut self, samples: &mut [f32], sync_phase_deg: f32) {
        let mut refs = [samples];
        self.process_block(&mut refs, sync_phase_deg);
    }

    pub fn telemetry_snapshot(&self) -> PdTelemetrySnapshot {
        let mut active_sensor_peaks_mv = [0.0_f32; DSP_MAX_SENSORS];
        for (ch, slot) in active_sensor_peaks_mv.iter_mut().enumerate() {
            *slot = sanitize_sample(self.detectors[ch].channel_peak_mv());
        }

        PdTelemetrySnapshot {
            instantaneous_phase_deg: wrap_phase_deg(self.instantaneous_phase_deg),
            noise_floor_mv: sanitize_sample(self.detectors[0].noise_floor_mv()),
            peak_apparent_charge_pc: sanitize_sample(self.accumulator.peak_apparent_charge_pc()),
            pulse_rate_pps: sanitize_sample(self.accumulator.pulse_rate_pps(self.sample_rate_hz)),
            positive_half_peak_pc: sanitize_sample(self.accumulator.positive_half_peak_pc()),
            negative_half_peak_pc: sanitize_sample(self.accumulator.negative_half_peak_pc()),
            active_sensor_peaks_mv,
            sensor_tdoa_us: self.tdoa.last_tdoa_us(),
            prpd_grid: self.accumulator.grid(),
            last_pulse: self.accumulator.last_pulse(),
        }
    }
}
