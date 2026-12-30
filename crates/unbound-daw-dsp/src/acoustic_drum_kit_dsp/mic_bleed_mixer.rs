use std::f32::consts::{PI, TAU};

use super::{
    ACDRUM_DELAY_RING_LEN, ACDRUM_MIC_CHANNELS, AcousticDrumDspParams, flush_denormal,
    sanitize_range,
};

const SPEED_OF_SOUND_MPS: f32 = 343.0;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const DELAY_MASK: usize = ACDRUM_DELAY_RING_LEN - 1;
const MAX_DELAY_SAMPLES: f32 = (ACDRUM_DELAY_RING_LEN - 2) as f32;
const FDN_ORDER: usize = 4;
const FDN_MAX_FEEDBACK: f32 = 0.88;
const OUTPUT_LIMIT: f32 = 4.0;

const MIC_TO_BUS: [usize; ACDRUM_MIC_CHANNELS] = [0, 1, 2, 3, 4, 5, 6, 6, 7, 7];

const PIECE_POSITIONS_M: [[f32; 3]; 8] = [
    [0.0, 0.0, 0.35],
    [-0.28, 0.25, 0.78],
    [-0.62, 0.2, 0.95],
    [-0.2, -0.05, 1.05],
    [0.22, -0.05, 1.02],
    [0.65, 0.32, 0.72],
    [-0.78, -0.25, 1.48],
    [0.82, -0.1, 1.38],
];

const BASE_MIC_POSITIONS_M: [[f32; 3]; ACDRUM_MIC_CHANNELS] = [
    [0.0, -0.45, 0.34],
    [-0.28, 0.25, 0.92],
    [-0.28, 0.25, 0.64],
    [-0.66, 0.22, 1.16],
    [0.1, -0.12, 1.18],
    [0.65, -0.18, 1.58],
    [-0.55, 0.05, 1.85],
    [0.55, 0.05, 1.85],
    [-1.3, 3.8, 1.85],
    [1.3, 3.8, 1.85],
];

const ROOM_DELAYS_MS: [[f32; FDN_ORDER]; 4] = [
    [4.1, 5.7, 7.3, 8.9],
    [9.7, 13.1, 16.3, 19.9],
    [17.3, 22.9, 28.1, 34.7],
    [24.1, 31.3, 37.9, 41.9],
];

const ROOM_LP_COEFFS: [f32; 4] = [0.45, 0.32, 0.16, 0.24];

pub(crate) struct MultiMicBleedMixer {
    sample_rate_hz: f32,
    piece_rings: [[f32; ACDRUM_DELAY_RING_LEN]; 8],
    snare_bottom_ring: [f32; ACDRUM_DELAY_RING_LEN],
    write_pos: usize,
    delays_samples: [[f32; ACDRUM_MIC_CHANNELS]; 8],
    dist_attenuation: [[f32; ACDRUM_MIC_CHANNELS]; 8],
    snare_aligned_delay: f32,
    hpf_prev_in: [f32; ACDRUM_MIC_CHANNELS],
    hpf_prev_out: [f32; ACDRUM_MIC_CHANNELS],
    fdn_lines: [[f32; ACDRUM_DELAY_RING_LEN]; FDN_ORDER],
    fdn_write_pos: [usize; FDN_ORDER],
    fdn_delays_samples: [usize; FDN_ORDER],
    fdn_feedback_gain: f32,
    fdn_lp_coeff: f32,
    fdn_lp_state: [f32; FDN_ORDER],
}

impl MultiMicBleedMixer {
    pub(crate) fn new(sample_rate_hz: f32) -> Self {
        let sr = sanitize_range(
            sample_rate_hz,
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
            48_000.0,
        );
        let mut mixer = Self {
            sample_rate_hz: sr,
            piece_rings: [[0.0; ACDRUM_DELAY_RING_LEN]; 8],
            snare_bottom_ring: [0.0; ACDRUM_DELAY_RING_LEN],
            write_pos: 0,
            delays_samples: [[0.0; ACDRUM_MIC_CHANNELS]; 8],
            dist_attenuation: [[1.0; ACDRUM_MIC_CHANNELS]; 8],
            snare_aligned_delay: 1.0,
            hpf_prev_in: [0.0; ACDRUM_MIC_CHANNELS],
            hpf_prev_out: [0.0; ACDRUM_MIC_CHANNELS],
            fdn_lines: [[0.0; ACDRUM_DELAY_RING_LEN]; FDN_ORDER],
            fdn_write_pos: [0; FDN_ORDER],
            fdn_delays_samples: [251, 353, 479, 613],
            fdn_feedback_gain: 0.45,
            fdn_lp_coeff: 0.32,
            fdn_lp_state: [0.0; FDN_ORDER],
        };
        mixer.update_geometry(&AcousticDrumDspParams::default());
        mixer
    }

    pub(crate) fn set_sample_rate(&mut self, sample_rate_hz: f32) {
        self.sample_rate_hz = sanitize_range(
            sample_rate_hz,
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
            48_000.0,
        );
        self.reset();
    }

    pub(crate) fn reset(&mut self) {
        self.piece_rings = [[0.0; ACDRUM_DELAY_RING_LEN]; 8];
        self.snare_bottom_ring = [0.0; ACDRUM_DELAY_RING_LEN];
        self.write_pos = 0;
        self.hpf_prev_in = [0.0; ACDRUM_MIC_CHANNELS];
        self.hpf_prev_out = [0.0; ACDRUM_MIC_CHANNELS];
        self.fdn_lines = [[0.0; ACDRUM_DELAY_RING_LEN]; FDN_ORDER];
        self.fdn_write_pos = [0; FDN_ORDER];
        self.fdn_lp_state = [0.0; FDN_ORDER];
    }

    pub(crate) fn update_geometry(&mut self, params: &AcousticDrumDspParams) {
        let oh_height = sanitize_range(params.overhead_height_m, 0.8, 4.5, 1.85);
        let oh_spread = sanitize_range(params.overhead_spread_m, 0.2, 3.5, 1.1);
        let room_dist = sanitize_range(params.room_distance_m, 1.2, 12.0, 3.8);
        let room_width = sanitize_range(params.room_width_m, 0.4, 8.0, 2.6);

        let mut mic_positions = BASE_MIC_POSITIONS_M;
        mic_positions[6] = [-oh_spread * 0.5, 0.05, oh_height];
        mic_positions[7] = [oh_spread * 0.5, 0.05, oh_height];
        mic_positions[8] = [-room_width * 0.5, room_dist, 1.85];
        mic_positions[9] = [room_width * 0.5, room_dist, 1.85];

        for (piece_idx, piece_pos) in PIECE_POSITIONS_M.iter().enumerate() {
            for (mic_idx, mic_pos) in mic_positions.iter().enumerate() {
                let dist = distance_3d(*piece_pos, *mic_pos);
                let delay = (dist / SPEED_OF_SOUND_MPS) * self.sample_rate_hz;
                self.delays_samples[piece_idx][mic_idx] = delay.clamp(0.0, MAX_DELAY_SAMPLES);
                let atten = 1.0 / (1.0 + dist * 0.65);
                self.dist_attenuation[piece_idx][mic_idx] = atten.clamp(0.05, 1.0);
            }
        }

        let snare_dist = distance_3d(PIECE_POSITIONS_M[1], mic_positions[1]);
        self.snare_aligned_delay = ((snare_dist / SPEED_OF_SOUND_MPS) * self.sample_rate_hz)
            .clamp(0.0, 32.0_f32.min(MAX_DELAY_SAMPLES));

        let profile_idx = (params.room_profile_index as usize).min(3);
        let decay_s = sanitize_range(params.room_decay_s, 0.08, 4.0, 0.55);
        let profile_delays = ROOM_DELAYS_MS[profile_idx];
        let mut delay_sum_s = 0.0_f32;
        for (i, ms) in profile_delays.iter().enumerate() {
            let samples = ((ms * 0.001) * self.sample_rate_hz)
                .round()
                .clamp(8.0, MAX_DELAY_SAMPLES) as usize;
            self.fdn_delays_samples[i] = samples;
            delay_sum_s += samples as f32 / self.sample_rate_hz;
        }
        let avg_delay_s = (delay_sum_s * 0.25).max(0.001);
        let raw_feedback = 10.0_f32.powf((-3.0 * avg_delay_s) / decay_s);
        self.fdn_feedback_gain = sanitize_range(raw_feedback, 0.0, FDN_MAX_FEEDBACK, 0.45);
        self.fdn_lp_coeff = ROOM_LP_COEFFS[profile_idx];
    }

    pub(crate) fn process_frame(
        &mut self,
        piece_signals: &[f32; 8],
        snare_bottom_signal: f32,
        params: &AcousticDrumDspParams,
    ) -> (f32, f32, [f32; 8], [[f32; 8]; 8]) {
        let wp = self.write_pos;
        for (ring, sig) in self.piece_rings.iter_mut().zip(piece_signals.iter()) {
            ring[wp] = flush_denormal(*sig);
        }
        self.snare_bottom_ring[wp] = flush_denormal(snare_bottom_signal);

        let global_bleed = sanitize_range(params.global_bleed_scale, 0.0, 2.0, 0.5);
        let mut mic_raw = [0.0_f32; ACDRUM_MIC_CHANNELS];
        let mut bleed_matrix = [[0.0_f32; 8]; 8];

        for (mic_ch, mic_out) in mic_raw.iter_mut().enumerate() {
            let bus_idx = MIC_TO_BUS[mic_ch];
            let mic_bleed = sanitize_range(params.mics[bus_idx].bleed_amount, 0.0, 2.0, 0.4);
            let mut sum = 0.0_f32;

            for piece_idx in 0..8 {
                let is_direct = is_direct_piece_for_bus(piece_idx, bus_idx);
                let delayed = if piece_idx == 1 && mic_ch == 1 {
                    read_ring_linear(&self.piece_rings[1], wp, self.snare_aligned_delay)
                } else if piece_idx == 1 && mic_ch == 2 {
                    read_ring_linear(&self.snare_bottom_ring, wp, self.snare_aligned_delay)
                } else {
                    read_ring_linear(
                        &self.piece_rings[piece_idx],
                        wp,
                        self.delays_samples[piece_idx][mic_ch],
                    )
                };
                let atten = self.dist_attenuation[piece_idx][mic_ch];

                if is_direct {
                    let contrib = if bus_idx == 1 || bus_idx == 2 {
                        delayed
                    } else {
                        delayed * atten
                    };
                    sum += contrib;
                    if piece_idx == bus_idx {
                        bleed_matrix[piece_idx][bus_idx] =
                            bleed_matrix[piece_idx][bus_idx].max(contrib.abs());
                    } else if global_bleed > 0.0 {
                        let bleed_level = (delayed * global_bleed * mic_bleed * atten).abs();
                        bleed_matrix[piece_idx][bus_idx] =
                            bleed_matrix[piece_idx][bus_idx].max(bleed_level);
                    }
                } else if global_bleed > 0.0 {
                    let bleed_gain = global_bleed * mic_bleed * atten;
                    let contrib = delayed * bleed_gain;
                    sum += contrib;
                    bleed_matrix[piece_idx][bus_idx] =
                        bleed_matrix[piece_idx][bus_idx].max(contrib.abs());
                }
            }

            *mic_out = flush_denormal(sum);
        }

        if global_bleed <= 0.0 {
            for (piece_idx, row) in bleed_matrix.iter_mut().enumerate() {
                for (bus_idx, cell) in row.iter_mut().enumerate() {
                    if piece_idx != bus_idx {
                        *cell = 0.0;
                    }
                }
            }
        }

        let (fdn_l, fdn_r) = self.process_fdn(mic_raw[8], mic_raw[9]);
        mic_raw[8] = flush_denormal(mic_raw[8] * 0.45 + fdn_l * 0.85);
        mic_raw[9] = flush_denormal(mic_raw[9] * 0.45 + fdn_r * 0.85);

        let any_solo = params.mics.iter().any(|m| m.solo);
        let mut bus_peaks = [0.0_f32; 8];
        let mut out_l = 0.0_f32;
        let mut out_r = 0.0_f32;

        for (mic_ch, raw_sig) in mic_raw.iter().enumerate() {
            let bus_idx = MIC_TO_BUS[mic_ch];
            let mic_params = &params.mics[bus_idx];
            let hpf_hz = sanitize_range(mic_params.hpf_hz, 10.0, 2_000.0, 80.0);
            let alpha = (-TAU * hpf_hz / self.sample_rate_hz)
                .exp()
                .clamp(0.0, 0.9999);
            let y = flush_denormal(
                alpha * (self.hpf_prev_out[mic_ch] + *raw_sig - self.hpf_prev_in[mic_ch]),
            );
            self.hpf_prev_in[mic_ch] = flush_denormal(*raw_sig);
            self.hpf_prev_out[mic_ch] = y;

            let audible = !mic_params.muted && (!any_solo || mic_params.solo);
            if !audible {
                continue;
            }

            let gain = sanitize_range(mic_params.gain_linear, 0.0, 4.0, 0.8);
            let polarity = if mic_params.phase_invert { -1.0 } else { 1.0 };
            let processed = y * gain * polarity;
            let abs_val = processed.abs();
            if abs_val > bus_peaks[bus_idx] {
                bus_peaks[bus_idx] = abs_val;
            }

            if mic_ch == 6 || mic_ch == 8 {
                let width_pan = sanitize_range(mic_params.pan, -1.0, 1.0, 0.0);
                let l_weight = (1.0 - width_pan * 0.5).clamp(0.0, 1.0);
                let r_weight = (width_pan * 0.5).max(0.0);
                out_l += processed * l_weight;
                out_r += processed * r_weight;
            } else if mic_ch == 7 || mic_ch == 9 {
                let width_pan = sanitize_range(mic_params.pan, -1.0, 1.0, 0.0);
                let r_weight = (1.0 + width_pan * 0.5).clamp(0.0, 1.0);
                let l_weight = (-width_pan * 0.5).max(0.0);
                out_l += processed * l_weight;
                out_r += processed * r_weight;
            } else {
                let (pan_l, pan_r) = equal_power_pan(mic_params.pan);
                out_l += processed * pan_l;
                out_r += processed * pan_r;
            }
        }

        self.write_pos = (wp + 1) & DELAY_MASK;

        let drive = sanitize_range(params.master_drive, 0.1, 8.0, 1.0);
        let drive_norm = drive.tanh().max(0.05);
        let out_gain = sanitize_range(params.master_output_linear, 0.0, 4.0, 0.9);
        let sat_l = ((out_l * drive).tanh() / drive_norm) * out_gain;
        let sat_r = ((out_r * drive).tanh() / drive_norm) * out_gain;

        let final_l = flush_denormal(sat_l.clamp(-OUTPUT_LIMIT, OUTPUT_LIMIT));
        let final_r = flush_denormal(sat_r.clamp(-OUTPUT_LIMIT, OUTPUT_LIMIT));
        (final_l, final_r, bus_peaks, bleed_matrix)
    }

    fn process_fdn(&mut self, in_l: f32, in_r: f32) -> (f32, f32) {
        let mut taps = [0.0_f32; FDN_ORDER];
        for i in 0..FDN_ORDER {
            let wp = self.fdn_write_pos[i];
            let rp = (wp + ACDRUM_DELAY_RING_LEN - self.fdn_delays_samples[i]) & DELAY_MASK;
            let delayed = self.fdn_lines[i][rp];
            let lp = flush_denormal(
                self.fdn_lp_state[i] * self.fdn_lp_coeff + delayed * (1.0 - self.fdn_lp_coeff),
            );
            self.fdn_lp_state[i] = lp;
            taps[i] = lp;
        }

        let h0 = 0.5 * (taps[0] + taps[1] + taps[2] + taps[3]);
        let h1 = 0.5 * (taps[0] - taps[1] + taps[2] - taps[3]);
        let h2 = 0.5 * (taps[0] + taps[1] - taps[2] - taps[3]);
        let h3 = 0.5 * (taps[0] - taps[1] - taps[2] + taps[3]);
        let mixed = [h0, h1, h2, h3];
        let inputs = [in_l, in_r, in_l * 0.7 + in_r * 0.3, in_r * 0.7 + in_l * 0.3];

        for i in 0..FDN_ORDER {
            let wp = self.fdn_write_pos[i];
            let next_val = flush_denormal(
                (inputs[i] * 0.45 + mixed[i] * self.fdn_feedback_gain).clamp(-4.0, 4.0),
            );
            self.fdn_lines[i][wp] = next_val;
            self.fdn_write_pos[i] = (wp + 1) & DELAY_MASK;
        }

        let out_l = flush_denormal((taps[0] + taps[2]) * 0.5);
        let out_r = flush_denormal((taps[1] + taps[3]) * 0.5);
        (out_l, out_r)
    }
}

#[inline]
fn distance_3d(a: [f32; 3], b: [f32; 3]) -> f32 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    (dx * dx + dy * dy + dz * dz).sqrt()
}

#[inline]
fn read_ring_linear(ring: &[f32; ACDRUM_DELAY_RING_LEN], write_pos: usize, delay: f32) -> f32 {
    let safe_delay = delay.clamp(0.0, MAX_DELAY_SAMPLES);
    let idx_floor = safe_delay.floor() as usize;
    let frac = safe_delay - idx_floor as f32;
    let p0 = (write_pos + ACDRUM_DELAY_RING_LEN - idx_floor) & DELAY_MASK;
    let p1 = (p0 + ACDRUM_DELAY_RING_LEN - 1) & DELAY_MASK;
    ring[p0] + (ring[p1] - ring[p0]) * frac
}

#[inline]
fn is_direct_piece_for_bus(piece_idx: usize, bus_idx: usize) -> bool {
    match bus_idx {
        0 => piece_idx == 0,
        1 | 2 => piece_idx == 1,
        3 => piece_idx == 2,
        4 => matches!(piece_idx, 3..=5),
        5 => matches!(piece_idx, 6 | 7),
        6 | 7 => true,
        _ => false,
    }
}

#[inline]
fn equal_power_pan(pan: f32) -> (f32, f32) {
    let p = sanitize_range(pan, -1.0, 1.0, 0.0);
    let angle = (p + 1.0) * 0.25 * PI;
    (angle.cos(), angle.sin())
}
