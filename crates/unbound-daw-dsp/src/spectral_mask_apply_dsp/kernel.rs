use super::config::{
    MAX_MEDIAN_WINDOW, MaskEnergyMetrics, SeparationMode, SpectralMaskConfig, SpectralMaskError,
    StemFrameSample, validate_config,
};
use super::math::{
    apply_crossfade, apply_spectral_mask_in_place, clamp_safety_ceiling, compute_mask_pair,
    crossfade_alpha, decompose_mid_side, fft_radix2_in_place, hann_window_sample, median_of_slice,
    reconstruct_stereo, sanitize_sample,
};

pub struct SpectralMaskApplyKernel {
    config: SpectralMaskConfig,
    num_bins: usize,
    window: Vec<f32>,
    fft_re: Vec<f32>,
    fft_im: Vec<f32>,
    history_mag: Vec<f32>,
    current_mag: Vec<f32>,
    mask_harmonic: Vec<f32>,
    mask_percussive: Vec<f32>,
    band_gain_harmonic: Vec<f32>,
    band_gain_percussive: Vec<f32>,
    band_gain_mid: Vec<f32>,
    band_gain_side: Vec<f32>,
    prev_harmonic_l: Vec<f32>,
    prev_harmonic_r: Vec<f32>,
    prev_percussive_l: Vec<f32>,
    prev_percussive_r: Vec<f32>,
    median_scratch: [f32; MAX_MEDIAN_WINDOW],
    temporal_scratch: [f32; MAX_MEDIAN_WINDOW],
    history_write_row: usize,
    history_filled_rows: usize,
    metrics: MaskEnergyMetrics,
}

impl SpectralMaskApplyKernel {
    pub fn new(config: SpectralMaskConfig) -> Result<Self, SpectralMaskError> {
        validate_config(&config)?;

        let fft_size = config.fft_size;
        let num_bins = fft_size / 2 + 1;
        let mut window = vec![0.0f32; fft_size];
        let mut i = 0;
        while i < fft_size {
            window[i] = hann_window_sample(i, fft_size);
            i += 1;
        }

        let mut band_gain_harmonic = vec![1.0f32; num_bins];
        let mut band_gain_percussive = vec![1.0f32; num_bins];
        let mut band_gain_mid = vec![1.0f32; num_bins];
        let mut band_gain_side = vec![1.0f32; num_bins];
        let bin_hz = config.sample_rate_hz / (fft_size as f32);

        let mut bin = 0;
        while bin < num_bins {
            let freq = (bin as f32) * bin_hz;
            let mut r = 0;
            while r < config.band_rule_count {
                let rule = config.band_rules[r];
                if rule.enabled && freq >= rule.low_hz && freq <= rule.high_hz {
                    band_gain_harmonic[bin] = rule.harmonic_gain;
                    band_gain_percussive[bin] = rule.percussive_gain;
                    band_gain_mid[bin] = rule.mid_gain;
                    band_gain_side[bin] = rule.side_gain;
                }
                r += 1;
            }
            bin += 1;
        }

        let crossfade_len = config.crossfade_samples.max(1);
        let history_len = config.harmonic_median_frames * num_bins;

        Ok(Self {
            config,
            num_bins,
            window,
            fft_re: vec![0.0f32; fft_size],
            fft_im: vec![0.0f32; fft_size],
            history_mag: vec![0.0f32; history_len],
            current_mag: vec![0.0f32; num_bins],
            mask_harmonic: vec![0.5f32; num_bins],
            mask_percussive: vec![0.5f32; num_bins],
            band_gain_harmonic,
            band_gain_percussive,
            band_gain_mid,
            band_gain_side,
            prev_harmonic_l: vec![0.0f32; crossfade_len],
            prev_harmonic_r: vec![0.0f32; crossfade_len],
            prev_percussive_l: vec![0.0f32; crossfade_len],
            prev_percussive_r: vec![0.0f32; crossfade_len],
            median_scratch: [0.0f32; MAX_MEDIAN_WINDOW],
            temporal_scratch: [0.0f32; MAX_MEDIAN_WINDOW],
            history_write_row: 0,
            history_filled_rows: 0,
            metrics: MaskEnergyMetrics::default(),
        })
    }

    pub fn config(&self) -> &SpectralMaskConfig {
        &self.config
    }

    pub fn num_bins(&self) -> usize {
        self.num_bins
    }

    pub fn latency_samples(&self) -> usize {
        self.config.fft_size
    }

    pub fn last_metrics(&self) -> MaskEnergyMetrics {
        self.metrics
    }

    pub fn band_gains_at_bin(&self, bin: usize) -> (f32, f32, f32, f32) {
        if bin >= self.num_bins {
            return (1.0, 1.0, 1.0, 1.0);
        }
        (
            self.band_gain_harmonic[bin],
            self.band_gain_percussive[bin],
            self.band_gain_mid[bin],
            self.band_gain_side[bin],
        )
    }

    pub fn reset(&mut self) {
        self.fft_re.fill(0.0);
        self.fft_im.fill(0.0);
        self.history_mag.fill(0.0);
        self.current_mag.fill(0.0);
        self.mask_harmonic.fill(0.5);
        self.mask_percussive.fill(0.5);
        self.prev_harmonic_l.fill(0.0);
        self.prev_harmonic_r.fill(0.0);
        self.prev_percussive_l.fill(0.0);
        self.prev_percussive_r.fill(0.0);
        self.median_scratch = [0.0; MAX_MEDIAN_WINDOW];
        self.temporal_scratch = [0.0; MAX_MEDIAN_WINDOW];
        self.history_write_row = 0;
        self.history_filled_rows = 0;
        self.metrics = MaskEnergyMetrics::default();
    }

    pub fn process_four_stem_sample(
        &mut self,
        left: f32,
        right: f32,
        harmonic_energy: f32,
        percussive_energy: f32,
    ) -> StemFrameSample {
        let (clean_l, bad_l) = sanitize_sample(left);
        let (clean_r, bad_r) = sanitize_sample(right);
        if bad_l {
            self.metrics.sanitized_sample_count += 1;
        }
        if bad_r {
            self.metrics.sanitized_sample_count += 1;
        }

        let (mid, side) = decompose_mid_side(clean_l, clean_r);
        let (m_h, m_p) = match self.config.mode {
            SeparationMode::HpssOnly | SeparationMode::HpssAndMidSide => compute_mask_pair(
                harmonic_energy,
                percussive_energy,
                self.config.mask_curve,
                self.config.mask_exponent,
                self.config.residual_floor_linear,
                self.config.binary_threshold,
            ),
            SeparationMode::MidSideOnly => (1.0, 0.0),
        };

        let (hm, hm_c) = clamp_safety_ceiling(mid * m_h);
        let (hs, hs_c) = clamp_safety_ceiling(side * m_h);
        let (pm, pm_c) = clamp_safety_ceiling(mid * m_p);
        let (ps, ps_c) = clamp_safety_ceiling(side * m_p);
        self.metrics.clamped_sample_count +=
            u64::from(hm_c) + u64::from(hs_c) + u64::from(pm_c) + u64::from(ps_c);

        StemFrameSample {
            harmonic_mid: hm,
            harmonic_side: hs,
            percussive_mid: pm,
            percussive_side: ps,
        }
    }

    pub fn apply_external_mask_stereo(
        &mut self,
        in_left: &[f32],
        in_right: &[f32],
        mask_gains: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<MaskEnergyMetrics, SpectralMaskError> {
        let len = in_left.len();
        if in_right.len() != len || out_left.len() != len || out_right.len() != len {
            return Err(SpectralMaskError::BufferLengthMismatch);
        }
        if mask_gains.len() != self.num_bins {
            return Err(SpectralMaskError::MaskLengthMismatch);
        }

        let fft_size = self.config.fft_size;
        let wet = self.config.wet_mix;
        let dry = 1.0 - wet;
        let mut sanitized = 0u64;
        let mut clamped = 0u64;
        let mut in_sq = 0.0f64;
        let mut out_sq = 0.0f64;
        let mut peak = 0.0f32;

        if len == 0 {
            self.metrics = MaskEnergyMetrics::default();
            return Ok(self.metrics);
        }

        let mut offset = 0usize;
        while offset < len {
            let chunk = (len - offset).min(fft_size);

            self.process_single_channel_masked(
                &in_left[offset..offset + chunk],
                mask_gains,
                &mut out_left[offset..offset + chunk],
                wet,
                dry,
                &mut sanitized,
                &mut clamped,
                &mut in_sq,
                &mut out_sq,
                &mut peak,
            )?;

            self.process_single_channel_masked(
                &in_right[offset..offset + chunk],
                mask_gains,
                &mut out_right[offset..offset + chunk],
                wet,
                dry,
                &mut sanitized,
                &mut clamped,
                &mut in_sq,
                &mut out_sq,
                &mut peak,
            )?;

            offset += chunk;
        }

        let denom = (len as f64) * 2.0;
        let metrics = MaskEnergyMetrics {
            harmonic_mid_rms: 0.0,
            harmonic_side_rms: 0.0,
            percussive_mid_rms: 0.0,
            percussive_side_rms: 0.0,
            input_rms: (in_sq / denom).sqrt() as f32,
            output_rms: (out_sq / denom).sqrt() as f32,
            peak_output_abs: peak,
            sanitized_sample_count: sanitized,
            clamped_sample_count: clamped,
            frames_processed: len as u64,
        };
        self.metrics = metrics;
        Ok(metrics)
    }

    #[allow(clippy::too_many_arguments)]
    fn process_single_channel_masked(
        &mut self,
        input: &[f32],
        mask_gains: &[f32],
        output: &mut [f32],
        wet: f32,
        dry: f32,
        sanitized: &mut u64,
        clamped: &mut u64,
        in_sq: &mut f64,
        out_sq: &mut f64,
        peak: &mut f32,
    ) -> Result<(), SpectralMaskError> {
        let fft_size = self.config.fft_size;
        let chunk = input.len();
        self.fft_re.fill(0.0);
        self.fft_im.fill(0.0);

        let mut i = 0;
        while i < chunk {
            let (s, bad) = sanitize_sample(input[i]);
            if bad {
                *sanitized += 1;
            }
            *in_sq += (s as f64) * (s as f64);
            self.fft_re[i] = s;
            i += 1;
        }

        fft_radix2_in_place(&mut self.fft_re, &mut self.fft_im, false);
        *sanitized += apply_spectral_mask_in_place(
            &mut self.fft_re,
            &mut self.fft_im,
            mask_gains,
            self.config.residual_floor_linear,
        )?;
        fft_radix2_in_place(&mut self.fft_re, &mut self.fft_im, true);

        let mut j = 0;
        while j < chunk && j < fft_size {
            let (raw_in, _) = sanitize_sample(input[j]);
            let mixed = self.fft_re[j] * wet + raw_in * dry;
            let (out_s, did_clamp) = clamp_safety_ceiling(mixed);
            if did_clamp {
                *clamped += 1;
            }
            output[j] = out_s;
            let abs_s = out_s.abs();
            if abs_s > *peak {
                *peak = abs_s;
            }
            *out_sq += (out_s as f64) * (out_s as f64);
            j += 1;
        }
        Ok(())
    }

    pub fn process_stereo_block(
        &mut self,
        in_left: &[f32],
        in_right: &[f32],
        out_harmonic_l: &mut [f32],
        out_harmonic_r: &mut [f32],
        out_percussive_l: &mut [f32],
        out_percussive_r: &mut [f32],
    ) -> Result<MaskEnergyMetrics, SpectralMaskError> {
        let len = in_left.len();
        if in_right.len() != len
            || out_harmonic_l.len() != len
            || out_harmonic_r.len() != len
            || out_percussive_l.len() != len
            || out_percussive_r.len() != len
        {
            return Err(SpectralMaskError::BufferLengthMismatch);
        }

        if len == 0 {
            self.metrics = MaskEnergyMetrics::default();
            return Ok(self.metrics);
        }

        let fft_size = self.config.fft_size;
        let sample_count = len.min(fft_size);
        let mut sanitized = 0u64;
        let mut clamped = 0u64;

        self.fft_re.fill(0.0);
        self.fft_im.fill(0.0);
        let mut i = 0;
        while i < sample_count {
            let (sl, bad_l) = sanitize_sample(in_left[i]);
            let (sr, bad_r) = sanitize_sample(in_right[i]);
            if bad_l {
                sanitized += 1;
            }
            if bad_r {
                sanitized += 1;
            }
            let (mid, _) = decompose_mid_side(sl, sr);
            self.fft_re[i] = mid * self.window[i];
            i += 1;
        }

        fft_radix2_in_place(&mut self.fft_re, &mut self.fft_im, false);
        self.update_hpss_masks();

        let mut hm_sq = 0.0f64;
        let mut hs_sq = 0.0f64;
        let mut pm_sq = 0.0f64;
        let mut ps_sq = 0.0f64;
        let mut in_sq = 0.0f64;
        let mut out_sq = 0.0f64;
        let mut peak = 0.0f32;

        let mean_h = self.weighted_mean_mask(true);
        let mean_p = self.weighted_mean_mask(false);
        let cf_len = self.config.crossfade_samples.min(len);

        let mut idx = 0;
        while idx < len {
            let (sl, _) = sanitize_sample(in_left[idx]);
            let (sr, _) = sanitize_sample(in_right[idx]);
            in_sq += 0.5 * ((sl as f64) * (sl as f64) + (sr as f64) * (sr as f64));
            let (mid, side) = decompose_mid_side(sl, sr);

            let (h_m, h_s, p_m, p_s) = match self.config.mode {
                SeparationMode::HpssOnly => {
                    (mid * mean_h, side * mean_h, mid * mean_p, side * mean_p)
                }
                SeparationMode::MidSideOnly => (mid, 0.0, 0.0, side),
                SeparationMode::HpssAndMidSide => {
                    (mid * mean_h, side * mean_h, mid * mean_p, side * mean_p)
                }
            };

            let (raw_hl, raw_hr) = reconstruct_stereo(h_m, h_s);
            let (raw_pl, raw_pr) = reconstruct_stereo(p_m, p_s);

            let (hl_cf, hr_cf, pl_cf, pr_cf) = if idx < cf_len && cf_len > 0 {
                let alpha = crossfade_alpha(idx, cf_len);
                (
                    apply_crossfade(self.prev_harmonic_l[idx], raw_hl, alpha),
                    apply_crossfade(self.prev_harmonic_r[idx], raw_hr, alpha),
                    apply_crossfade(self.prev_percussive_l[idx], raw_pl, alpha),
                    apply_crossfade(self.prev_percussive_r[idx], raw_pr, alpha),
                )
            } else {
                (raw_hl, raw_hr, raw_pl, raw_pr)
            };

            let (hl, hl_c) = clamp_safety_ceiling(hl_cf);
            let (hr, hr_c) = clamp_safety_ceiling(hr_cf);
            let (pl, pl_c) = clamp_safety_ceiling(pl_cf);
            let (pr, pr_c) = clamp_safety_ceiling(pr_cf);
            clamped += u64::from(hl_c) + u64::from(hr_c) + u64::from(pl_c) + u64::from(pr_c);

            out_harmonic_l[idx] = hl;
            out_harmonic_r[idx] = hr;
            out_percussive_l[idx] = pl;
            out_percussive_r[idx] = pr;

            let (chm, chs) = decompose_mid_side(hl, hr);
            let (cpm, cps) = decompose_mid_side(pl, pr);
            hm_sq += (chm as f64) * (chm as f64);
            hs_sq += (chs as f64) * (chs as f64);
            pm_sq += (cpm as f64) * (cpm as f64);
            ps_sq += (cps as f64) * (cps as f64);

            let sum_l = hl + pl;
            let sum_r = hr + pr;
            out_sq += 0.5 * ((sum_l as f64) * (sum_l as f64) + (sum_r as f64) * (sum_r as f64));

            peak = peak.max(hl.abs()).max(hr.abs()).max(pl.abs()).max(pr.abs());
            idx += 1;
        }

        if cf_len > 0 {
            let tail_start = len.saturating_sub(cf_len);
            let mut k = 0;
            while k < cf_len && tail_start + k < len {
                self.prev_harmonic_l[k] = out_harmonic_l[tail_start + k];
                self.prev_harmonic_r[k] = out_harmonic_r[tail_start + k];
                self.prev_percussive_l[k] = out_percussive_l[tail_start + k];
                self.prev_percussive_r[k] = out_percussive_r[tail_start + k];
                k += 1;
            }
        }

        let inv_len = 1.0 / (len as f64);
        let metrics = MaskEnergyMetrics {
            harmonic_mid_rms: (hm_sq * inv_len).sqrt() as f32,
            harmonic_side_rms: (hs_sq * inv_len).sqrt() as f32,
            percussive_mid_rms: (pm_sq * inv_len).sqrt() as f32,
            percussive_side_rms: (ps_sq * inv_len).sqrt() as f32,
            input_rms: (in_sq * inv_len).sqrt() as f32,
            output_rms: (out_sq * inv_len).sqrt() as f32,
            peak_output_abs: peak,
            sanitized_sample_count: sanitized,
            clamped_sample_count: clamped,
            frames_processed: len as u64,
        };
        self.metrics = metrics;
        Ok(metrics)
    }

    fn update_hpss_masks(&mut self) {
        let num_bins = self.num_bins;
        let row_offset = self.history_write_row * num_bins;

        let mut bin = 0;
        while bin < num_bins {
            let re = self.fft_re[bin];
            let im = self.fft_im[bin];
            let mag = (re * re + im * im).sqrt();
            let clean_mag = sanitize_sample(mag).0;
            self.current_mag[bin] = clean_mag;
            self.history_mag[row_offset + bin] = clean_mag;
            bin += 1;
        }

        self.history_write_row = (self.history_write_row + 1) % self.config.harmonic_median_frames;
        if self.history_filled_rows < self.config.harmonic_median_frames {
            self.history_filled_rows += 1;
        }

        let half_p = self.config.percussive_median_bins / 2;
        let filled = self.history_filled_rows;

        let mut k = 0;
        while k < num_bins {
            let mut r = 0;
            while r < filled {
                self.temporal_scratch[r] = self.history_mag[r * num_bins + k];
                r += 1;
            }
            let h_energy =
                median_of_slice(&self.temporal_scratch[..filled], &mut self.median_scratch);

            let start = k.saturating_sub(half_p);
            let end = (k + half_p + 1).min(num_bins);
            let p_energy = median_of_slice(&self.current_mag[start..end], &mut self.median_scratch);

            let (m_h, m_p) = compute_mask_pair(
                h_energy,
                p_energy,
                self.config.mask_curve,
                self.config.mask_exponent,
                self.config.residual_floor_linear,
                self.config.binary_threshold,
            );
            self.mask_harmonic[k] = (m_h * self.band_gain_harmonic[k]).clamp(0.0, 2.0);
            self.mask_percussive[k] = (m_p * self.band_gain_percussive[k]).clamp(0.0, 2.0);
            k += 1;
        }
    }

    fn weighted_mean_mask(&self, harmonic: bool) -> f32 {
        let mut weighted = 0.0f64;
        let mut weight_sum = 0.0f64;
        let mask = if harmonic {
            &self.mask_harmonic
        } else {
            &self.mask_percussive
        };
        let mut k = 0;
        while k < self.num_bins {
            let w = (self.current_mag[k] as f64) + 1.0e-9;
            weighted += (mask[k] as f64) * w;
            weight_sum += w;
            k += 1;
        }
        if weight_sum <= 0.0 {
            0.5
        } else {
            (weighted / weight_sum) as f32
        }
    }
}
