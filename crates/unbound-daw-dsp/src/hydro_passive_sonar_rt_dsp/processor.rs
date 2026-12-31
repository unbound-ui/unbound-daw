use crate::hydro_passive_sonar_rt_dsp::beamformer::delay_and_sum_frame;
use crate::hydro_passive_sonar_rt_dsp::config::{
    HydroSonarBlockMetrics, HydroSonarDspConfig, HydroSonarDspError, MAX_DELAY_LINE_SAMPLES,
    MAX_HYDRO_RT_CHANNELS,
};
use crate::hydro_passive_sonar_rt_dsp::filters::{
    INITIAL_NOISE_FLOOR_EMA, MIN_NOISE_FLOOR_EMA, compute_highpass_alpha, linear_to_dbfs_clamped,
    step_highpass, update_noise_floor_ema,
};

pub struct HydroPassiveSonarProcessor {
    config: HydroSonarDspConfig,
    delay_lines: [[f32; MAX_DELAY_LINE_SAMPLES]; MAX_HYDRO_RT_CHANNELS],
    write_pos: usize,
    hpf_alpha: f32,
    hpf_x1: f32,
    hpf_z1: f32,
    noise_floor_ema: f32,
    prev_above_threshold: bool,
}

impl HydroPassiveSonarProcessor {
    pub fn new(config: HydroSonarDspConfig) -> Result<Self, HydroSonarDspError> {
        config.validate()?;
        let hpf_alpha = compute_highpass_alpha(config.sample_rate_hz, config.highpass_cutoff_hz);
        Ok(Self {
            config,
            delay_lines: [[0.0; MAX_DELAY_LINE_SAMPLES]; MAX_HYDRO_RT_CHANNELS],
            write_pos: 0,
            hpf_alpha,
            hpf_x1: 0.0,
            hpf_z1: 0.0,
            noise_floor_ema: INITIAL_NOISE_FLOOR_EMA,
            prev_above_threshold: false,
        })
    }

    pub fn reset(&mut self) {
        self.delay_lines = [[0.0; MAX_DELAY_LINE_SAMPLES]; MAX_HYDRO_RT_CHANNELS];
        self.write_pos = 0;
        self.hpf_x1 = 0.0;
        self.hpf_z1 = 0.0;
        self.noise_floor_ema = INITIAL_NOISE_FLOOR_EMA;
        self.prev_above_threshold = false;
    }

    pub fn process_multichannel_block(
        &mut self,
        inputs: &[&[f32]],
        beam_out: &mut [f32],
    ) -> Result<HydroSonarBlockMetrics, HydroSonarDspError> {
        if inputs.len() != self.config.channel_count {
            return Err(HydroSonarDspError::BufferLengthMismatch);
        }
        let frames = beam_out.len();
        if inputs.iter().any(|ch| ch.len() != frames) {
            return Err(HydroSonarDspError::BufferLengthMismatch);
        }
        if frames == 0 {
            return Ok(HydroSonarBlockMetrics::default());
        }

        let mask = MAX_DELAY_LINE_SAMPLES - 1;
        let threshold_enabled = self.config.transient_threshold_linear.is_finite()
            && self.config.transient_threshold_linear > 0.0;
        let threshold = self.config.transient_threshold_linear;
        let mut sum_sq = 0.0_f64;
        let mut peak = 0.0_f32;
        let mut transient_event_count = 0_u32;
        let mut sanitized_sample_count = 0_u32;

        for (frame_idx, out_slot) in beam_out.iter_mut().enumerate() {
            let (beam_raw, sanitized) = delay_and_sum_frame(
                &mut self.delay_lines,
                self.write_pos,
                self.config.channel_count,
                &self.config.delay_samples,
                &self.config.channel_weights,
                inputs,
                frame_idx,
            );
            sanitized_sample_count = sanitized_sample_count.saturating_add(sanitized);
            self.write_pos = (self.write_pos + 1) & mask;

            let filtered =
                step_highpass(beam_raw, self.hpf_alpha, &mut self.hpf_x1, &mut self.hpf_z1);
            *out_slot = filtered;

            let mag = filtered.abs();
            if mag > peak {
                peak = mag;
            }
            sum_sq += f64::from(filtered) * f64::from(filtered);

            update_noise_floor_ema(&mut self.noise_floor_ema, mag);

            let above = threshold_enabled && mag >= threshold;
            if above && !self.prev_above_threshold {
                transient_event_count = transient_event_count.saturating_add(1);
            }
            self.prev_above_threshold = above;
        }

        let rms = (sum_sq / (frames as f64)).sqrt() as f32;
        let beam_rms_dbfs = linear_to_dbfs_clamped(rms);
        let snr_numerator = rms.max(MIN_NOISE_FLOOR_EMA);
        let snr_denominator = self.noise_floor_ema.max(MIN_NOISE_FLOOR_EMA);
        let snr_estimate_db = 20.0 * (snr_numerator / snr_denominator).log10();

        Ok(HydroSonarBlockMetrics {
            beam_rms_linear: rms,
            beam_rms_dbfs,
            beam_peak_linear: peak,
            snr_estimate_db,
            transient_event_count,
            sanitized_sample_count,
        })
    }
}
