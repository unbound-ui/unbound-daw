use super::beamformer::delay_and_sum_step;
use super::config::{
    MAX_PAUT_DELAY_SAMPLES, MAX_PAUT_RT_CHANNELS, PautAscanDspConfig, PautDspError, validate_config,
};
use super::gate_detector::{GatePeakReading, PautAscanTelemetry, update_gate_peak};
use super::tcg_envelope::apply_tcg_and_envelope;

pub struct UltrasonicPautAscanProcessor {
    config: PautAscanDspConfig,
    delay_lines: [[f32; MAX_PAUT_DELAY_SAMPLES]; MAX_PAUT_RT_CHANNELS],
    write_pos: usize,
    envelope_state: f32,
    sample_cursor: u64,
}

impl UltrasonicPautAscanProcessor {
    pub fn new(config: PautAscanDspConfig) -> Result<Self, PautDspError> {
        validate_config(&config)?;
        Ok(Self {
            config,
            delay_lines: [[0.0; MAX_PAUT_DELAY_SAMPLES]; MAX_PAUT_RT_CHANNELS],
            write_pos: 0,
            envelope_state: 0.0,
            sample_cursor: 0,
        })
    }

    pub fn reset(&mut self) {
        self.delay_lines = [[0.0; MAX_PAUT_DELAY_SAMPLES]; MAX_PAUT_RT_CHANNELS];
        self.write_pos = 0;
        self.envelope_state = 0.0;
        self.sample_cursor = 0;
    }

    pub fn process_ascan_block(
        &mut self,
        channel_rf_inputs: &[&[f32]],
        ascan_envelope_out: &mut [f32],
    ) -> Result<PautAscanTelemetry, PautDspError> {
        if channel_rf_inputs.len() != self.config.channel_count {
            return Err(PautDspError::BufferLengthMismatch);
        }
        let len = ascan_envelope_out.len();
        if channel_rf_inputs.iter().any(|ch| ch.len() != len) {
            return Err(PautDspError::BufferLengthMismatch);
        }

        let mut gate_a = GatePeakReading::default();
        let mut gate_b = GatePeakReading::default();
        let mut max_ascan_amplitude = 0.0_f32;
        let mut sanitized_sample_count: u32 = 0;

        for (local_idx, env_slot) in ascan_envelope_out.iter_mut().enumerate() {
            let global_idx = self.sample_cursor.saturating_add(local_idx as u64) as usize;
            let (beam_sample, sanitized) = delay_and_sum_step(
                &mut self.delay_lines,
                &mut self.write_pos,
                channel_rf_inputs,
                local_idx,
                self.config.channel_count,
                &self.config.element_delay_samples,
                &self.config.element_weights,
            );
            sanitized_sample_count = sanitized_sample_count.saturating_add(sanitized);

            let env_value = apply_tcg_and_envelope(
                beam_sample,
                global_idx,
                &self.config.tcg_nodes,
                self.config.tcg_node_count,
                self.config.envelope_smoothing_alpha,
                &mut self.envelope_state,
            );
            *env_slot = env_value;
            if env_value > max_ascan_amplitude {
                max_ascan_amplitude = env_value;
            }

            update_gate_peak(
                &self.config.gate_a_flaw,
                &mut gate_a,
                global_idx,
                env_value,
                self.config.sample_rate_mhz,
            );
            update_gate_peak(
                &self.config.gate_b_backwall,
                &mut gate_b,
                global_idx,
                env_value,
                self.config.sample_rate_mhz,
            );
        }

        self.sample_cursor = self.sample_cursor.saturating_add(len as u64);
        let coupling_lost = self.config.gate_b_backwall.enabled && !gate_b.triggered;

        Ok(PautAscanTelemetry {
            gate_a,
            gate_b,
            coupling_lost,
            max_ascan_amplitude,
            sanitized_sample_count,
            processed_samples: self.sample_cursor,
        })
    }
}
