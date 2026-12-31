use super::config::{
    BoreholeDspError, BoreholeRtTelemetry, MudPulseEncodingMode, MudPulseSonicDspConfig,
    VDL_TRACE_BINS, sanitize_sample, validate_config,
};
use super::mud_demod::{BiquadCoeffs, decode_symbol_bit, is_preamble_locked, process_biquad_df2t};
use super::stc_cbl::{build_vdl_envelope_bins, compute_stc_semblance, estimate_bond_index};
use std::f32::consts::TAU;

pub struct MudPulseMwdSonicRtProcessor {
    config: MudPulseSonicDspConfig,
    hp_coeffs: BiquadCoeffs,
    lp_coeffs: BiquadCoeffs,
    notch_coeffs: BiquadCoeffs,
    mud_bp_state: [f32; 4],
    pump_notch_state: [f32; 4],
    symbol_phase: f32,
    bpsk_carrier_phase: f32,
    symbol_acc_early: f32,
    symbol_acc_late: f32,
    shift_register: u16,
    decoded_bit_count: u32,
    mud_frame_locked: bool,
    sonic_ring: [f32; VDL_TRACE_BINS],
    sonic_write_pos: usize,
    sanitized_sample_count: u32,
    processed_samples: u64,
}

impl MudPulseMwdSonicRtProcessor {
    pub fn new(config: MudPulseSonicDspConfig) -> Result<Self, BoreholeDspError> {
        validate_config(&config)?;
        let q_butterworth = 0.707_106_77_f32;
        let hp_coeffs = BiquadCoeffs::highpass(
            config.sample_rate_hz,
            config.mud_bandpass_low_hz,
            q_butterworth,
        );
        let lp_coeffs = BiquadCoeffs::lowpass(
            config.sample_rate_hz,
            config.mud_bandpass_high_hz,
            q_butterworth,
        );
        let notch_coeffs =
            BiquadCoeffs::notch(config.sample_rate_hz, config.pump_stroke_notch_hz, 8.0);
        Ok(Self {
            config,
            hp_coeffs,
            lp_coeffs,
            notch_coeffs,
            mud_bp_state: [0.0; 4],
            pump_notch_state: [0.0; 4],
            symbol_phase: 0.0,
            bpsk_carrier_phase: 0.0,
            symbol_acc_early: 0.0,
            symbol_acc_late: 0.0,
            shift_register: 0,
            decoded_bit_count: 0,
            mud_frame_locked: false,
            sonic_ring: [0.0; VDL_TRACE_BINS],
            sonic_write_pos: 0,
            sanitized_sample_count: 0,
            processed_samples: 0,
        })
    }

    pub fn reset(&mut self) {
        self.mud_bp_state = [0.0; 4];
        self.pump_notch_state = [0.0; 4];
        self.symbol_phase = 0.0;
        self.bpsk_carrier_phase = 0.0;
        self.symbol_acc_early = 0.0;
        self.symbol_acc_late = 0.0;
        self.shift_register = 0;
        self.decoded_bit_count = 0;
        self.mud_frame_locked = false;
        self.sonic_ring = [0.0; VDL_TRACE_BINS];
        self.sonic_write_pos = 0;
        self.sanitized_sample_count = 0;
        self.processed_samples = 0;
    }

    pub fn process_well_block(
        &mut self,
        mud_pressure_in: &[f32],
        sonic_receiver_in: &[f32],
    ) -> Result<BoreholeRtTelemetry, BoreholeDspError> {
        if mud_pressure_in.is_empty() || mud_pressure_in.len() != sonic_receiver_in.len() {
            return Err(BoreholeDspError::InvalidInputBuffer);
        }

        let block_len = mud_pressure_in.len();
        let phase_step = self.config.symbol_rate_baud / self.config.sample_rate_hz;
        let bpsk_carrier_hz = (self.config.symbol_rate_baud * 2.0).clamp(
            self.config.mud_bandpass_low_hz,
            self.config.mud_bandpass_high_hz,
        );
        let carrier_phase_step = bpsk_carrier_hz / self.config.sample_rate_hz;

        let gate_start = self
            .config
            .cbl_gate_start_samples
            .min(block_len.saturating_sub(1));
        let gate_end = self
            .config
            .cbl_gate_start_samples
            .saturating_add(self.config.cbl_gate_len_samples)
            .min(block_len);

        let mut cbl_peak = 0.0_f32;
        let mut mud_energy_sum = 0.0_f32;
        let mut noise_energy_sum = 0.0_f32;
        let mut last_symbol_energy = 0.0_f32;
        let mut symbol_events = 0_u32;

        for idx in 0..block_len {
            let mud_clean = sanitize_sample(mud_pressure_in[idx], &mut self.sanitized_sample_count);
            let sonic_clean =
                sanitize_sample(sonic_receiver_in[idx], &mut self.sanitized_sample_count);

            let [bp_s0, bp_s1, bp_s2, bp_s3] = &mut self.mud_bp_state;
            let hp_out = process_biquad_df2t(mud_clean, &self.hp_coeffs, bp_s0, bp_s1);
            let bp_out = process_biquad_df2t(hp_out, &self.lp_coeffs, bp_s2, bp_s3);
            let [n_s0, n_s1, n_s2, n_s3] = &mut self.pump_notch_state;
            let notch1 = process_biquad_df2t(bp_out, &self.notch_coeffs, n_s0, n_s1);
            let mud_filtered = process_biquad_df2t(notch1, &self.notch_coeffs, n_s2, n_s3);

            mud_energy_sum += mud_filtered * mud_filtered;
            let residual = mud_clean - mud_filtered;
            noise_energy_sum += residual * residual;

            let demod_input = match self.config.mud_encoding {
                MudPulseEncodingMode::ContinuousWaveBpsk => {
                    let ref_sin = (self.bpsk_carrier_phase * TAU).sin();
                    self.bpsk_carrier_phase += carrier_phase_step;
                    if self.bpsk_carrier_phase >= 1.0 {
                        self.bpsk_carrier_phase -= 1.0;
                    }
                    mud_filtered * ref_sin * 2.0
                }
                MudPulseEncodingMode::PositivePulseManchester
                | MudPulseEncodingMode::NegativePulseManchester => mud_filtered,
            };

            if self.symbol_phase < 0.5 {
                self.symbol_acc_early += demod_input;
            } else {
                self.symbol_acc_late += demod_input;
            }
            self.symbol_phase += phase_step;

            if self.symbol_phase >= 1.0 - (phase_step * 0.25) {
                self.symbol_phase = (self.symbol_phase - 1.0).max(0.0);
                let (bit, metric) = decode_symbol_bit(
                    self.config.mud_encoding,
                    self.symbol_acc_early,
                    self.symbol_acc_late,
                );
                self.shift_register = (self.shift_register << 1) | bit;
                self.decoded_bit_count = self.decoded_bit_count.saturating_add(1);
                if is_preamble_locked(self.shift_register, self.decoded_bit_count) {
                    self.mud_frame_locked = true;
                }
                last_symbol_energy = metric * phase_step;
                symbol_events = symbol_events.saturating_add(1);
                self.symbol_acc_early = 0.0;
                self.symbol_acc_late = 0.0;
            }

            if idx >= gate_start && idx < gate_end {
                let amp = sonic_clean.abs();
                if amp > cbl_peak {
                    cbl_peak = amp;
                }
            }

            self.sonic_ring[self.sonic_write_pos] = sonic_clean;
            self.sonic_write_pos = (self.sonic_write_pos + 1) % VDL_TRACE_BINS;
            self.processed_samples = self.processed_samples.saturating_add(1);
        }

        let inv_len = 1.0 / (block_len as f32);
        let mud_rms_sq = mud_energy_sum * inv_len;
        let noise_rms_sq = (noise_energy_sum * inv_len).max(1.0e-12);
        let mud_symbol_energy = if symbol_events > 0 {
            last_symbol_energy
        } else {
            mud_rms_sq.sqrt()
        };
        let mud_carrier_snr_db = if mud_rms_sq > 1.0e-12 {
            (10.0 * (mud_rms_sq / noise_rms_sq).log10()).clamp(-60.0, 90.0)
        } else {
            -60.0
        };

        let cbl_estimated_bond_index =
            estimate_bond_index(cbl_peak, self.config.free_pipe_ref_amplitude);
        let vdl_envelope_bins = build_vdl_envelope_bins(&self.sonic_ring, self.sonic_write_pos);
        let (stc_semblance_profile, stc_peak_slowness_us_m, stc_peak_coherence) =
            compute_stc_semblance(
                &self.sonic_ring,
                self.sonic_write_pos,
                self.config.stc_min_slowness_us_m,
                self.config.stc_max_slowness_us_m,
            );

        Ok(BoreholeRtTelemetry {
            mud_symbol_energy,
            mud_carrier_snr_db,
            mud_frame_locked: self.mud_frame_locked,
            decoded_bit_count: self.decoded_bit_count,
            last_decoded_word: self.shift_register,
            cbl_first_arrival_mv: cbl_peak,
            cbl_estimated_bond_index,
            stc_peak_slowness_us_m,
            stc_peak_coherence,
            stc_semblance_profile,
            vdl_envelope_bins,
            sanitized_sample_count: self.sanitized_sample_count,
            processed_samples: self.processed_samples,
        })
    }
}
