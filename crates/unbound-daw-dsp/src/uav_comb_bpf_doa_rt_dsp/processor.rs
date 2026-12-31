use super::comb_bpf::{BiquadCoeffs, build_hann_window, detect_bpf_comb, sanitize_sample};
use super::config::{
    UAV_RT_FFT_SIZE, UavCombDoaDspConfig, UavCombDoaDspError, UavCombDoaTelemetry, validate_config,
};
use super::gcc_doa::{estimate_gcc_phat_tdoa_doa, fft_radix2};

pub struct UavCombBpfDoaRtProcessor {
    config: UavCombDoaDspConfig,
    hp_coeffs: BiquadCoeffs,
    lp_coeffs: BiquadCoeffs,
    hann_window: [f32; UAV_RT_FFT_SIZE],
    ring_ch0: [f32; UAV_RT_FFT_SIZE],
    ring_ch1: [f32; UAV_RT_FFT_SIZE],
    ring_pos: usize,
    fft_re_0: [f32; UAV_RT_FFT_SIZE],
    fft_im_0: [f32; UAV_RT_FFT_SIZE],
    fft_re_1: [f32; UAV_RT_FFT_SIZE],
    fft_im_1: [f32; UAV_RT_FFT_SIZE],
    bp_state_0: [f32; 4],
    bp_state_1: [f32; 4],
    smoothed_azimuth_deg: f32,
    has_azimuth_seed: bool,
    hop_counter: usize,
    last_telemetry: UavCombDoaTelemetry,
    processed_samples: u64,
    sanitized_sample_count: u32,
}

impl UavCombBpfDoaRtProcessor {
    pub fn new(config: UavCombDoaDspConfig) -> Result<Self, UavCombDoaDspError> {
        validate_config(&config)?;
        let hp_coeffs = BiquadCoeffs::highpass(config.sample_rate_hz, config.bandpass_low_hz);
        let lp_coeffs = BiquadCoeffs::lowpass(config.sample_rate_hz, config.bandpass_high_hz);
        Ok(Self {
            config,
            hp_coeffs,
            lp_coeffs,
            hann_window: build_hann_window(),
            ring_ch0: [0.0; UAV_RT_FFT_SIZE],
            ring_ch1: [0.0; UAV_RT_FFT_SIZE],
            ring_pos: 0,
            fft_re_0: [0.0; UAV_RT_FFT_SIZE],
            fft_im_0: [0.0; UAV_RT_FFT_SIZE],
            fft_re_1: [0.0; UAV_RT_FFT_SIZE],
            fft_im_1: [0.0; UAV_RT_FFT_SIZE],
            bp_state_0: [0.0; 4],
            bp_state_1: [0.0; 4],
            smoothed_azimuth_deg: 0.0,
            has_azimuth_seed: false,
            hop_counter: 0,
            last_telemetry: UavCombDoaTelemetry::default(),
            processed_samples: 0,
            sanitized_sample_count: 0,
        })
    }

    pub fn reset(&mut self) {
        self.ring_ch0 = [0.0; UAV_RT_FFT_SIZE];
        self.ring_ch1 = [0.0; UAV_RT_FFT_SIZE];
        self.ring_pos = 0;
        self.fft_re_0 = [0.0; UAV_RT_FFT_SIZE];
        self.fft_im_0 = [0.0; UAV_RT_FFT_SIZE];
        self.fft_re_1 = [0.0; UAV_RT_FFT_SIZE];
        self.fft_im_1 = [0.0; UAV_RT_FFT_SIZE];
        self.bp_state_0 = [0.0; 4];
        self.bp_state_1 = [0.0; 4];
        self.smoothed_azimuth_deg = 0.0;
        self.has_azimuth_seed = false;
        self.hop_counter = 0;
        self.last_telemetry = UavCombDoaTelemetry::default();
        self.processed_samples = 0;
        self.sanitized_sample_count = 0;
    }

    pub fn process_array_block(
        &mut self,
        ch0_in: &[f32],
        ch1_in: &[f32],
    ) -> Result<UavCombDoaTelemetry, UavCombDoaDspError> {
        if ch0_in.is_empty() || ch0_in.len() != ch1_in.len() {
            return Err(UavCombDoaDspError::InvalidDualChannelBuffer);
        }

        let len = ch0_in.len();
        let mut idx = 0_usize;
        while idx < len {
            let (s0, bad0) = sanitize_sample(ch0_in[idx]);
            let (s1, bad1) = sanitize_sample(ch1_in[idx]);
            if bad0 {
                self.sanitized_sample_count = self.sanitized_sample_count.saturating_add(1);
            }
            if bad1 {
                self.sanitized_sample_count = self.sanitized_sample_count.saturating_add(1);
            }

            let [z0_0, z0_1, z0_2, z0_3] = &mut self.bp_state_0;
            let hp0 = self.hp_coeffs.process(s0, z0_0, z0_1);
            let bp0 = self.lp_coeffs.process(hp0, z0_2, z0_3);

            let [z1_0, z1_1, z1_2, z1_3] = &mut self.bp_state_1;
            let hp1 = self.hp_coeffs.process(s1, z1_0, z1_1);
            let bp1 = self.lp_coeffs.process(hp1, z1_2, z1_3);

            self.ring_ch0[self.ring_pos] = bp0;
            self.ring_ch1[self.ring_pos] = bp1;
            self.ring_pos = (self.ring_pos + 1) & (UAV_RT_FFT_SIZE - 1);
            self.processed_samples = self.processed_samples.saturating_add(1);
            self.hop_counter += 1;

            if self.hop_counter == UAV_RT_FFT_SIZE {
                self.hop_counter = 0;
                self.analyze_frame();
            }
            idx += 1;
        }

        self.last_telemetry.sanitized_sample_count = self.sanitized_sample_count;
        self.last_telemetry.processed_samples = self.processed_samples;
        Ok(self.last_telemetry)
    }

    fn analyze_frame(&mut self) {
        let mut windowed_0 = [0.0_f32; UAV_RT_FFT_SIZE];
        let mut i = 0_usize;
        while i < UAV_RT_FFT_SIZE {
            let src_idx = (self.ring_pos + i) & (UAV_RT_FFT_SIZE - 1);
            let w = self.hann_window[i];
            let v0 = self.ring_ch0[src_idx] * w;
            let v1 = self.ring_ch1[src_idx] * w;
            windowed_0[i] = v0;
            self.fft_re_0[i] = v0;
            self.fft_im_0[i] = 0.0;
            self.fft_re_1[i] = v1;
            self.fft_im_1[i] = 0.0;
            i += 1;
        }

        fft_radix2(&mut self.fft_re_0, &mut self.fft_im_0, false);
        fft_radix2(&mut self.fft_re_1, &mut self.fft_im_1, false);

        let comb = detect_bpf_comb(&windowed_0, &self.fft_re_0, &self.fft_im_0, &self.config);

        let mut cross_re = [0.0_f32; UAV_RT_FFT_SIZE];
        let mut cross_im = [0.0_f32; UAV_RT_FFT_SIZE];
        let (tdoa_samples, raw_azimuth_deg) = estimate_gcc_phat_tdoa_doa(
            &self.fft_re_0,
            &self.fft_im_0,
            &self.fft_re_1,
            &self.fft_im_1,
            &mut cross_re,
            &mut cross_im,
            &self.config,
        );

        let alpha = self.config.doa_smoothing_alpha;
        if !self.has_azimuth_seed || !self.smoothed_azimuth_deg.is_finite() {
            self.smoothed_azimuth_deg = raw_azimuth_deg;
            self.has_azimuth_seed = true;
        } else {
            self.smoothed_azimuth_deg =
                (1.0 - alpha) * self.smoothed_azimuth_deg + alpha * raw_azimuth_deg;
        }

        self.last_telemetry = UavCombDoaTelemetry {
            detected_bpf_hz: comb.detected_bpf_hz,
            comb_snr_db: comb.comb_snr_db,
            matched_harmonics: comb.matched_harmonics,
            estimated_tdoa_samples: tdoa_samples,
            estimated_azimuth_deg: self.smoothed_azimuth_deg,
            uav_alert_active: comb.uav_alert_active,
            harmonic_levels_db: comb.harmonic_levels_db,
            spectrum_preview_norm: comb.spectrum_preview_norm,
            sanitized_sample_count: self.sanitized_sample_count,
            processed_samples: self.processed_samples,
        };
    }
}
