use super::filter::{BiquadCoeffs, estimate_ring_peak, third_octave_q};
use super::types::{
    ISO_THIRD_OCTAVE_CENTERS_HZ, MIN_LEVEL_DB, RT_ENVELOPE_BANDS, RT_ISO_BANDS,
    RT_MAX_BLOCK_FRAMES, RT_MAX_CHANNELS, SubseaRtConfig, SubseaRtTelemetry, one_pole_coeff,
    power_to_db, sanitize_config, sanitize_sample,
};

const VIV_RING_LEN: usize = 256;

pub struct SubseaCavitationVivProcessor {
    config: SubseaRtConfig,
    bp_state: [[f32; 4]; RT_ENVELOPE_BANDS],
    bp_coeffs: [BiquadCoeffs; RT_ENVELOPE_BANDS],
    env_state: [f32; RT_ENVELOPE_BANDS],
    env_lp_coeff: f32,
    env_ring: [f32; RT_MAX_BLOCK_FRAMES],
    env_ring_pos: usize,
    env_ring_len: usize,
    env_decim_factor: usize,
    env_decim_counter: usize,
    env_decim_accum: f32,
    viv_ring: [f32; VIV_RING_LEN],
    viv_ring_pos: usize,
    viv_ring_len: usize,
    viv_decim_factor: usize,
    viv_decim_counter: usize,
    viv_decim_accum: f32,
    iso_accum: [f32; RT_ISO_BANDS],
    iso_bp_state: [[f32; 4]; RT_ISO_BANDS],
    iso_bp_coeffs: [BiquadCoeffs; RT_ISO_BANDS],
    scratch_mono: [f32; RT_MAX_BLOCK_FRAMES],
    broadband_power: f32,
    cavitation_power: f32,
    overrun_count: u64,
}

impl SubseaCavitationVivProcessor {
    pub fn new(config: SubseaRtConfig) -> Self {
        let cfg = sanitize_config(config);
        let bp_coeffs = build_envelope_band_coeffs(&cfg);
        let iso_bp_coeffs = build_iso_coeffs(cfg.sample_rate_hz);
        let env_lp_coeff = one_pole_coeff(cfg.envelope_lp_hz, cfg.sample_rate_hz);

        let target_env_fs = (cfg.envelope_lp_hz * 4.0)
            .clamp(250.0, 2_000.0)
            .min(cfg.sample_rate_hz);
        let env_decim_factor = (cfg.sample_rate_hz / target_env_fs).round().max(1.0) as usize;

        let target_viv_fs = (cfg.viv_track_max_hz * 4.0)
            .clamp(40.0, 1_000.0)
            .min(cfg.sample_rate_hz);
        let viv_decim_factor = (cfg.sample_rate_hz / target_viv_fs).round().max(1.0) as usize;

        Self {
            config: cfg,
            bp_state: [[0.0; 4]; RT_ENVELOPE_BANDS],
            bp_coeffs,
            env_state: [0.0; RT_ENVELOPE_BANDS],
            env_lp_coeff,
            env_ring: [0.0; RT_MAX_BLOCK_FRAMES],
            env_ring_pos: 0,
            env_ring_len: 0,
            env_decim_factor,
            env_decim_counter: 0,
            env_decim_accum: 0.0,
            viv_ring: [0.0; VIV_RING_LEN],
            viv_ring_pos: 0,
            viv_ring_len: 0,
            viv_decim_factor,
            viv_decim_counter: 0,
            viv_decim_accum: 0.0,
            iso_accum: [0.0; RT_ISO_BANDS],
            iso_bp_state: [[0.0; 4]; RT_ISO_BANDS],
            iso_bp_coeffs,
            scratch_mono: [0.0; RT_MAX_BLOCK_FRAMES],
            broadband_power: 0.0,
            cavitation_power: 0.0,
            overrun_count: 0,
        }
    }

    pub fn reset(&mut self) {
        self.bp_state = [[0.0; 4]; RT_ENVELOPE_BANDS];
        self.env_state = [0.0; RT_ENVELOPE_BANDS];
        self.env_ring = [0.0; RT_MAX_BLOCK_FRAMES];
        self.env_ring_pos = 0;
        self.env_ring_len = 0;
        self.env_decim_counter = 0;
        self.env_decim_accum = 0.0;
        self.viv_ring = [0.0; VIV_RING_LEN];
        self.viv_ring_pos = 0;
        self.viv_ring_len = 0;
        self.viv_decim_counter = 0;
        self.viv_decim_accum = 0.0;
        self.iso_accum = [0.0; RT_ISO_BANDS];
        self.iso_bp_state = [[0.0; 4]; RT_ISO_BANDS];
        self.scratch_mono = [0.0; RT_MAX_BLOCK_FRAMES];
        self.broadband_power = 0.0;
        self.cavitation_power = 0.0;
        self.overrun_count = 0;
    }

    pub fn process_block(
        &mut self,
        input_interleaved: &[f32],
        channels: usize,
        frames: usize,
    ) -> SubseaRtTelemetry {
        if channels == 0 || channels > RT_MAX_CHANNELS {
            self.overrun_count = self.overrun_count.saturating_add(1);
            return self.current_telemetry(0.0, 0.0, 0.0, false);
        }

        if frames > RT_MAX_BLOCK_FRAMES {
            self.overrun_count = self.overrun_count.saturating_add(1);
        }

        let max_available_frames = input_interleaved.len() / channels;
        if frames > max_available_frames {
            self.overrun_count = self.overrun_count.saturating_add(1);
        }

        let proc_frames = frames.min(RT_MAX_BLOCK_FRAMES).min(max_available_frames);
        if proc_frames == 0 {
            return self.current_telemetry(0.0, 0.0, 0.0, false);
        }

        let inv_ch = 1.0 / (channels as f32);
        let mut block_bb_pow = 0.0_f32;
        let mut block_cav_pow = 0.0_f32;
        let alpha = self.config.rms_smoothing_alpha;
        let one_minus_alpha = 1.0 - alpha;

        for frame_idx in 0..proc_frames {
            let base = frame_idx * channels;
            let mut mono = 0.0_f32;
            for ch in 0..channels {
                mono += sanitize_sample(input_interleaved[base + ch]);
            }
            mono = sanitize_sample(mono * inv_ch);
            self.scratch_mono[frame_idx] = mono;
            block_bb_pow += mono * mono;

            let mut env_sum = 0.0_f32;
            for b in 0..RT_ENVELOPE_BANDS {
                let y = self.bp_coeffs[b].process(&mut self.bp_state[b], mono);
                let rect = y.abs();
                let smoothed = sanitize_sample(
                    self.env_state[b] + self.env_lp_coeff * (rect - self.env_state[b]),
                );
                self.env_state[b] = smoothed;
                env_sum += smoothed;
                block_cav_pow += y * y;
            }
            let env_sample = sanitize_sample(env_sum / (RT_ENVELOPE_BANDS as f32));

            self.env_decim_accum += env_sample;
            self.env_decim_counter += 1;
            if self.env_decim_counter >= self.env_decim_factor {
                let avg = sanitize_sample(self.env_decim_accum / (self.env_decim_counter as f32));
                self.env_ring[self.env_ring_pos] = avg;
                self.env_ring_pos = (self.env_ring_pos + 1) % RT_MAX_BLOCK_FRAMES;
                if self.env_ring_len < RT_MAX_BLOCK_FRAMES {
                    self.env_ring_len += 1;
                }
                self.env_decim_accum = 0.0;
                self.env_decim_counter = 0;
            }

            self.viv_decim_accum += mono;
            self.viv_decim_counter += 1;
            if self.viv_decim_counter >= self.viv_decim_factor {
                let avg = sanitize_sample(self.viv_decim_accum / (self.viv_decim_counter as f32));
                self.viv_ring[self.viv_ring_pos] = avg;
                self.viv_ring_pos = (self.viv_ring_pos + 1) % VIV_RING_LEN;
                if self.viv_ring_len < VIV_RING_LEN {
                    self.viv_ring_len += 1;
                }
                self.viv_decim_accum = 0.0;
                self.viv_decim_counter = 0;
            }

            for band in 0..RT_ISO_BANDS {
                let y = self.iso_bp_coeffs[band].process(&mut self.iso_bp_state[band], mono);
                let p = y * y;
                self.iso_accum[band] = sanitize_sample(self.iso_accum[band] * 0.999 + p * 0.001);
            }
        }

        let inv_frames = 1.0 / (proc_frames as f32);
        let bb_mean = sanitize_sample(block_bb_pow * inv_frames);
        let cav_mean = sanitize_sample(block_cav_pow * inv_frames / (RT_ENVELOPE_BANDS as f32));
        self.broadband_power =
            sanitize_sample(one_minus_alpha * self.broadband_power + alpha * bb_mean);
        self.cavitation_power =
            sanitize_sample(one_minus_alpha * self.cavitation_power + alpha * cav_mean);

        let env_ring_fs = self.config.sample_rate_hz / (self.env_decim_factor as f32);
        let bpf_min = 5.0_f32.min(self.config.envelope_lp_hz * 0.5);
        let bpf_max = self
            .config
            .envelope_lp_hz
            .min(env_ring_fs * 0.45)
            .max(bpf_min + 1.0);
        let (bpf_hz, mod_index, _bpf_prom) = estimate_ring_peak(
            &self.env_ring,
            self.env_ring_pos,
            self.env_ring_len,
            env_ring_fs,
            bpf_min,
            bpf_max,
        );

        let viv_ring_fs = self.config.sample_rate_hz / (self.viv_decim_factor as f32);
        let (viv_hz, _viv_mod, viv_prom) = estimate_ring_peak(
            &self.viv_ring,
            self.viv_ring_pos,
            self.viv_ring_len,
            viv_ring_fs,
            self.config.viv_track_min_hz,
            self.config.viv_track_max_hz,
        );
        let viv_lock_in = viv_hz > 0.0 && viv_prom >= 3.5;

        self.current_telemetry(bpf_hz, mod_index, viv_hz, viv_lock_in)
    }

    fn current_telemetry(
        &self,
        estimated_bpf_hz: f32,
        envelope_modulation_index: f32,
        dominant_viv_freq_hz: f32,
        viv_lock_in_flag: bool,
    ) -> SubseaRtTelemetry {
        let mut iso_db = [MIN_LEVEL_DB; RT_ISO_BANDS];
        for (slot, &power) in iso_db.iter_mut().zip(self.iso_accum.iter()) {
            *slot = power_to_db(power);
        }
        SubseaRtTelemetry {
            broadband_rms_db: power_to_db(self.broadband_power),
            cavitation_band_db: power_to_db(self.cavitation_power),
            envelope_modulation_index: sanitize_sample(envelope_modulation_index),
            estimated_bpf_hz: sanitize_sample(estimated_bpf_hz),
            dominant_viv_freq_hz: sanitize_sample(dominant_viv_freq_hz),
            viv_lock_in_flag,
            iso_third_octave_db: iso_db,
            overrun_count: self.overrun_count,
        }
    }
}

fn build_envelope_band_coeffs(cfg: &SubseaRtConfig) -> [BiquadCoeffs; RT_ENVELOPE_BANDS] {
    let mut coeffs = [BiquadCoeffs::INACTIVE; RT_ENVELOPE_BANDS];
    let log_low = cfg.cavitation_bp_low_hz.ln();
    let log_high = cfg.cavitation_bp_high_hz.ln();
    let step = (log_high - log_low) / (RT_ENVELOPE_BANDS as f32);
    for (i, slot) in coeffs.iter_mut().enumerate() {
        let center = (log_low + step * ((i as f32) + 0.5)).exp();
        let low = (log_low + step * (i as f32)).exp();
        let high = (log_low + step * ((i as f32) + 1.0)).exp();
        let bw = (high - low).max(1.0);
        let q = (center / bw).clamp(0.7, 8.0);
        *slot = BiquadCoeffs::bandpass(cfg.sample_rate_hz, center, q);
    }
    coeffs
}

fn build_iso_coeffs(sample_rate_hz: f32) -> [BiquadCoeffs; RT_ISO_BANDS] {
    let q = third_octave_q();
    let mut coeffs = [BiquadCoeffs::INACTIVE; RT_ISO_BANDS];
    for (i, slot) in coeffs.iter_mut().enumerate() {
        *slot = BiquadCoeffs::bandpass(sample_rate_hz, ISO_THIRD_OCTAVE_CENTERS_HZ[i], q);
    }
    coeffs
}
