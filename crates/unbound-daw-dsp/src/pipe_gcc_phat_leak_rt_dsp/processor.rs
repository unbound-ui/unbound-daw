use crate::pipe_gcc_phat_leak_rt_dsp::bandpass::{
    BandpassCoeffs, design_butterworth_bandpass, process_bandpass_sample, sanitize_sample,
};
use crate::pipe_gcc_phat_leak_rt_dsp::config::{
    GCC_PHAT_FFT_SIZE, PipeCorrelatorDspError, PipeGccPhatDspConfig, PipeLeakCorrelatorTelemetry,
    validate_config,
};
use crate::pipe_gcc_phat_leak_rt_dsp::gcc_phat::{GccPhatBuffers, compute_gcc_phat_estimate};

const HOP_SIZE_SAMPLES: usize = 128;

pub struct PipeGccPhatLeakRtProcessor {
    config: PipeGccPhatDspConfig,
    bandpass: BandpassCoeffs,
    ring_upstream: [f32; GCC_PHAT_FFT_SIZE],
    ring_downstream: [f32; GCC_PHAT_FFT_SIZE],
    ring_write_pos: usize,
    fft_re_a: [f32; GCC_PHAT_FFT_SIZE],
    fft_im_a: [f32; GCC_PHAT_FFT_SIZE],
    fft_re_b: [f32; GCC_PHAT_FFT_SIZE],
    fft_im_b: [f32; GCC_PHAT_FFT_SIZE],
    cross_re_ema: [f32; GCC_PHAT_FFT_SIZE],
    cross_im_ema: [f32; GCC_PHAT_FFT_SIZE],
    psd_a_ema: [f32; GCC_PHAT_FFT_SIZE],
    psd_b_ema: [f32; GCC_PHAT_FFT_SIZE],
    bp_a_state: [f32; 4],
    bp_b_state: [f32; 4],
    hop_counter: usize,
    last_telemetry: PipeLeakCorrelatorTelemetry,
    processed_samples: u64,
    sanitized_sample_count: u32,
}

impl PipeGccPhatLeakRtProcessor {
    pub fn new(config: PipeGccPhatDspConfig) -> Result<Self, PipeCorrelatorDspError> {
        validate_config(&config)?;
        let bandpass = design_butterworth_bandpass(
            config.sample_rate_hz,
            config.bandpass_low_hz,
            config.bandpass_high_hz,
        );
        Ok(Self {
            config,
            bandpass,
            ring_upstream: [0.0; GCC_PHAT_FFT_SIZE],
            ring_downstream: [0.0; GCC_PHAT_FFT_SIZE],
            ring_write_pos: 0,
            fft_re_a: [0.0; GCC_PHAT_FFT_SIZE],
            fft_im_a: [0.0; GCC_PHAT_FFT_SIZE],
            fft_re_b: [0.0; GCC_PHAT_FFT_SIZE],
            fft_im_b: [0.0; GCC_PHAT_FFT_SIZE],
            cross_re_ema: [0.0; GCC_PHAT_FFT_SIZE],
            cross_im_ema: [0.0; GCC_PHAT_FFT_SIZE],
            psd_a_ema: [0.0; GCC_PHAT_FFT_SIZE],
            psd_b_ema: [0.0; GCC_PHAT_FFT_SIZE],
            bp_a_state: [0.0; 4],
            bp_b_state: [0.0; 4],
            hop_counter: 0,
            last_telemetry: PipeLeakCorrelatorTelemetry::default(),
            processed_samples: 0,
            sanitized_sample_count: 0,
        })
    }

    pub fn reset(&mut self) {
        self.ring_upstream = [0.0; GCC_PHAT_FFT_SIZE];
        self.ring_downstream = [0.0; GCC_PHAT_FFT_SIZE];
        self.ring_write_pos = 0;
        self.fft_re_a = [0.0; GCC_PHAT_FFT_SIZE];
        self.fft_im_a = [0.0; GCC_PHAT_FFT_SIZE];
        self.fft_re_b = [0.0; GCC_PHAT_FFT_SIZE];
        self.fft_im_b = [0.0; GCC_PHAT_FFT_SIZE];
        self.cross_re_ema = [0.0; GCC_PHAT_FFT_SIZE];
        self.cross_im_ema = [0.0; GCC_PHAT_FFT_SIZE];
        self.psd_a_ema = [0.0; GCC_PHAT_FFT_SIZE];
        self.psd_b_ema = [0.0; GCC_PHAT_FFT_SIZE];
        self.bp_a_state = [0.0; 4];
        self.bp_b_state = [0.0; 4];
        self.hop_counter = 0;
        self.last_telemetry = PipeLeakCorrelatorTelemetry::default();
        self.processed_samples = 0;
        self.sanitized_sample_count = 0;
    }

    pub fn process_dual_block(
        &mut self,
        upstream_in: &[f32],
        downstream_in: &[f32],
    ) -> Result<PipeLeakCorrelatorTelemetry, PipeCorrelatorDspError> {
        if upstream_in.is_empty() || upstream_in.len() != downstream_in.len() {
            return Err(PipeCorrelatorDspError::InvalidDualChannelBuffer);
        }

        let mut up_sq_sum = 0.0_f32;
        let mut down_sq_sum = 0.0_f32;
        let len = upstream_in.len();

        for i in 0..len {
            let clean_a = sanitize_sample(upstream_in[i], &mut self.sanitized_sample_count);
            let clean_b = sanitize_sample(downstream_in[i], &mut self.sanitized_sample_count);

            let filt_a = process_bandpass_sample(&self.bandpass, &mut self.bp_a_state, clean_a);
            let filt_b = process_bandpass_sample(&self.bandpass, &mut self.bp_b_state, clean_b);

            up_sq_sum += filt_a * filt_a;
            down_sq_sum += filt_b * filt_b;

            self.ring_upstream[self.ring_write_pos] = filt_a;
            self.ring_downstream[self.ring_write_pos] = filt_b;
            self.ring_write_pos = (self.ring_write_pos + 1) & (GCC_PHAT_FFT_SIZE - 1);
            self.processed_samples = self.processed_samples.saturating_add(1);
            self.hop_counter += 1;

            if self.hop_counter >= HOP_SIZE_SAMPLES {
                self.hop_counter = 0;
                let est = compute_gcc_phat_estimate(
                    &self.config,
                    &self.ring_upstream,
                    &self.ring_downstream,
                    self.ring_write_pos,
                    GccPhatBuffers {
                        fft_re_a: &mut self.fft_re_a,
                        fft_im_a: &mut self.fft_im_a,
                        fft_re_b: &mut self.fft_re_b,
                        fft_im_b: &mut self.fft_im_b,
                        cross_re_ema: &mut self.cross_re_ema,
                        cross_im_ema: &mut self.cross_im_ema,
                        psd_a_ema: &mut self.psd_a_ema,
                        psd_b_ema: &mut self.psd_b_ema,
                    },
                );
                self.last_telemetry.estimated_lag_samples = est.estimated_lag_samples;
                self.last_telemetry.estimated_tdoa_ms =
                    est.estimated_lag_samples * 1000.0_f32 / self.config.sample_rate_hz;
                self.last_telemetry.peak_correlation_norm = est.peak_correlation_norm;
                self.last_telemetry.peak_to_sidelobe_db = est.peak_to_sidelobe_db;
                self.last_telemetry.mean_band_coherence = est.mean_band_coherence;
                self.last_telemetry.leak_alert_active = est.mean_band_coherence
                    >= self.config.coherence_alert_threshold
                    && est.peak_to_sidelobe_db >= self.config.psr_alert_threshold_db;
                self.last_telemetry.correlation_curve_norm = est.correlation_curve_norm;
            }
        }

        let inv_len = 1.0_f32 / (len as f32);
        let up_rms = (up_sq_sum * inv_len).sqrt().max(1.0e-6);
        let down_rms = (down_sq_sum * inv_len).sqrt().max(1.0e-6);
        self.last_telemetry.upstream_rms_dbfs = 20.0_f32 * up_rms.log10();
        self.last_telemetry.downstream_rms_dbfs = 20.0_f32 * down_rms.log10();
        self.last_telemetry.sanitized_sample_count = self.sanitized_sample_count;
        self.last_telemetry.processed_samples = self.processed_samples;

        Ok(self.last_telemetry)
    }
}
