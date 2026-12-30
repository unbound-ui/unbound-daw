use std::f64::consts::PI;

use crate::streaming_loudness_gate_dsp::MAX_PREFLIGHT_CHANNELS;

const HIST_MIN_LUFS: f64 = -70.0;
const HIST_STEP_LU: f64 = 0.05;
const HIST_BINS: usize = 1600;
const HOP_RING_LEN: usize = 30;
const MOMENTARY_HOPS: usize = 4;
const SHORT_TERM_HOPS: usize = 30;
const ABSOLUTE_GATE_LUFS: f64 = -70.0;
const ABSOLUTE_GATE_POWER: f64 = 1.0e-7 * 1.476_044_685_219_238_8;
const SILENCE_THRESHOLD_LINEAR: f32 = 1.0e-3;

#[derive(Clone, Copy, Debug)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    fn high_shelf(sample_rate_hz: f64, fc: f64, q: f64, gain_db: f64) -> Self {
        let k = (PI * fc / sample_rate_hz).tan();
        let vh = 10.0_f64.powf(gain_db / 20.0);
        let vb = vh.powf(0.499_666_774_154_541_6);
        let a0 = 1.0 + k / q + k * k;
        let b0 = (vh + vb * k / q + k * k) / a0;
        let b1 = 2.0 * (k * k - vh) / a0;
        let b2 = (vh - vb * k / q + k * k) / a0;
        let a1 = 2.0 * (k * k - 1.0) / a0;
        let a2 = (1.0 - k / q + k * k) / a0;
        Self { b0, b1, b2, a1, a2 }
    }

    fn high_pass(sample_rate_hz: f64, fc: f64, q: f64) -> Self {
        let k = (PI * fc / sample_rate_hz).tan();
        let a0 = 1.0 + k / q + k * k;
        let b0 = 1.0 / a0;
        let b1 = -2.0 / a0;
        let b2 = 1.0 / a0;
        let a1 = 2.0 * (k * k - 1.0) / a0;
        let a2 = (1.0 - k / q + k * k) / a0;
        Self { b0, b1, b2, a1, a2 }
    }
}

#[derive(Clone, Copy, Debug)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    const fn new() -> Self {
        Self { z1: 0.0, z2: 0.0 }
    }

    fn process(&mut self, coeffs: BiquadCoeffs, input: f64) -> f64 {
        let out = coeffs.b0 * input + self.z1;
        self.z1 = coeffs.b1 * input - coeffs.a1 * out + self.z2;
        self.z2 = coeffs.b2 * input - coeffs.a2 * out;
        out
    }
}

#[derive(Clone, Debug)]
pub struct Bs1770LoudnessAnalyzer {
    sample_rate_hz: f32,
    channels: usize,
    stage1_coeffs: BiquadCoeffs,
    stage2_coeffs: BiquadCoeffs,
    stage1_state: [BiquadState; MAX_PREFLIGHT_CHANNELS],
    stage2_state: [BiquadState; MAX_PREFLIGHT_CHANNELS],
    channel_weights: [f64; MAX_PREFLIGHT_CHANNELS],
    hop_frames: usize,
    hop_cursor: usize,
    hop_energy_accum: [f64; MAX_PREFLIGHT_CHANNELS],
    hop_weighted_ring: [f64; HOP_RING_LEN],
    hop_ring_write: usize,
    hops_completed: u64,
    momentary_max_lufs: f32,
    short_term_max_lufs: f32,
    m_hist_count: [u64; HIST_BINS],
    m_hist_power_sum: [f64; HIST_BINS],
    st_hist_count: [u64; HIST_BINS],
    first_active_frame: Option<u64>,
    last_active_frame: Option<u64>,
}

impl Bs1770LoudnessAnalyzer {
    pub fn new(sample_rate_hz: f32, channels: usize) -> Self {
        let sr = sample_rate_hz as f64;
        let stage1_coeffs =
            BiquadCoeffs::high_shelf(sr, 1681.974_450_955_533, 0.707_175_236_955_419_6, 4.0);
        let stage2_coeffs =
            BiquadCoeffs::high_pass(sr, 38.135_470_876_024_44, 0.500_327_037_323_877_3);
        let hop_frames = ((sr * 0.1).round() as usize).max(1);
        let channel_weights = default_channel_weights(channels);
        Self {
            sample_rate_hz,
            channels,
            stage1_coeffs,
            stage2_coeffs,
            stage1_state: [BiquadState::new(); MAX_PREFLIGHT_CHANNELS],
            stage2_state: [BiquadState::new(); MAX_PREFLIGHT_CHANNELS],
            channel_weights,
            hop_frames,
            hop_cursor: 0,
            hop_energy_accum: [0.0; MAX_PREFLIGHT_CHANNELS],
            hop_weighted_ring: [0.0; HOP_RING_LEN],
            hop_ring_write: 0,
            hops_completed: 0,
            momentary_max_lufs: -120.0,
            short_term_max_lufs: -120.0,
            m_hist_count: [0; HIST_BINS],
            m_hist_power_sum: [0.0; HIST_BINS],
            st_hist_count: [0; HIST_BINS],
            first_active_frame: None,
            last_active_frame: None,
        }
    }

    pub fn reset(&mut self) {
        self.stage1_state = [BiquadState::new(); MAX_PREFLIGHT_CHANNELS];
        self.stage2_state = [BiquadState::new(); MAX_PREFLIGHT_CHANNELS];
        self.hop_cursor = 0;
        self.hop_energy_accum = [0.0; MAX_PREFLIGHT_CHANNELS];
        self.hop_weighted_ring = [0.0; HOP_RING_LEN];
        self.hop_ring_write = 0;
        self.hops_completed = 0;
        self.momentary_max_lufs = -120.0;
        self.short_term_max_lufs = -120.0;
        self.m_hist_count = [0; HIST_BINS];
        self.m_hist_power_sum = [0.0; HIST_BINS];
        self.st_hist_count = [0; HIST_BINS];
        self.first_active_frame = None;
        self.last_active_frame = None;
    }

    pub fn process_frame(&mut self, frame: &[f32], frame_index: u64) {
        let active_channels = self.channels.min(MAX_PREFLIGHT_CHANNELS).min(frame.len());
        let mut frame_active = false;
        for ch in 0..active_channels {
            let x = frame[ch];
            if x.abs() >= SILENCE_THRESHOLD_LINEAR {
                frame_active = true;
            }
            let s1 = self.stage1_state[ch].process(self.stage1_coeffs, x as f64);
            let s2 = self.stage2_state[ch].process(self.stage2_coeffs, s1);
            self.hop_energy_accum[ch] += s2 * s2;
        }
        if frame_active {
            if self.first_active_frame.is_none() {
                self.first_active_frame = Some(frame_index);
            }
            self.last_active_frame = Some(frame_index);
        }
        self.hop_cursor += 1;
        if self.hop_cursor >= self.hop_frames {
            self.finalize_hop();
        }
    }

    fn finalize_hop(&mut self) {
        let inv_hop = 1.0 / (self.hop_frames as f64);
        let mut weighted_power = 0.0;
        for ch in 0..self.channels.min(MAX_PREFLIGHT_CHANNELS) {
            let mean_sq = self.hop_energy_accum[ch] * inv_hop;
            weighted_power += self.channel_weights[ch] * mean_sq;
            self.hop_energy_accum[ch] = 0.0;
        }
        self.hop_cursor = 0;
        self.hop_weighted_ring[self.hop_ring_write] = weighted_power;
        self.hop_ring_write = (self.hop_ring_write + 1) % HOP_RING_LEN;
        self.hops_completed = self.hops_completed.saturating_add(1);

        if self.hops_completed >= MOMENTARY_HOPS as u64 {
            let m_power = self.average_recent_hops(MOMENTARY_HOPS);
            let m_lufs = power_to_lufs(m_power);
            if (m_lufs as f32) > self.momentary_max_lufs {
                self.momentary_max_lufs = m_lufs as f32;
            }
            if m_power >= ABSOLUTE_GATE_POWER && m_lufs >= ABSOLUTE_GATE_LUFS {
                let bin = lufs_to_bin(m_lufs);
                self.m_hist_count[bin] = self.m_hist_count[bin].saturating_add(1);
                self.m_hist_power_sum[bin] += m_power;
            }
        }

        if self.hops_completed >= SHORT_TERM_HOPS as u64 {
            let st_power = self.average_recent_hops(SHORT_TERM_HOPS);
            let st_lufs = power_to_lufs(st_power);
            if (st_lufs as f32) > self.short_term_max_lufs {
                self.short_term_max_lufs = st_lufs as f32;
            }
            if st_power >= ABSOLUTE_GATE_POWER && st_lufs >= ABSOLUTE_GATE_LUFS {
                let bin = lufs_to_bin(st_lufs);
                self.st_hist_count[bin] = self.st_hist_count[bin].saturating_add(1);
            }
        }
    }

    fn average_recent_hops(&self, count: usize) -> f64 {
        let mut sum = 0.0;
        let mut idx = self.hop_ring_write;
        for _ in 0..count {
            idx = if idx == 0 { HOP_RING_LEN - 1 } else { idx - 1 };
            sum += self.hop_weighted_ring[idx];
        }
        sum / (count as f64)
    }

    pub fn integrated_lufs(&self) -> f32 {
        let mut abs_count: u64 = 0;
        let mut abs_sum = 0.0;
        for i in 0..HIST_BINS {
            abs_count = abs_count.saturating_add(self.m_hist_count[i]);
            abs_sum += self.m_hist_power_sum[i];
        }
        if abs_count == 0 {
            if self.hops_completed >= MOMENTARY_HOPS as u64 {
                return self.momentary_max_lufs;
            }
            return -120.0;
        }
        let abs_lufs = power_to_lufs(abs_sum / (abs_count as f64));
        let rel_gate_lufs = abs_lufs - 10.0;
        let rel_bin = lufs_to_bin(rel_gate_lufs);
        let mut rel_count: u64 = 0;
        let mut rel_sum = 0.0;
        for i in rel_bin..HIST_BINS {
            rel_count = rel_count.saturating_add(self.m_hist_count[i]);
            rel_sum += self.m_hist_power_sum[i];
        }
        if rel_count == 0 {
            abs_lufs as f32
        } else {
            power_to_lufs(rel_sum / (rel_count as f64)) as f32
        }
    }

    pub fn momentary_max_lufs(&self) -> f32 {
        self.momentary_max_lufs
    }

    pub fn short_term_max_lufs(&self) -> f32 {
        self.short_term_max_lufs
    }

    pub fn lra_lu(&self) -> f32 {
        let mut total_count: u64 = 0;
        let mut power_sum = 0.0;
        for (i, &cnt) in self.st_hist_count.iter().enumerate() {
            if cnt > 0 {
                total_count = total_count.saturating_add(cnt);
                let lufs = bin_to_lufs(i);
                power_sum += (cnt as f64) * lufs_to_power(lufs);
            }
        }
        if total_count < 2 {
            return 0.0;
        }
        let mean_lufs = power_to_lufs(power_sum / (total_count as f64));
        let rel_bin = lufs_to_bin(mean_lufs - 20.0);
        let mut gated_count: u64 = 0;
        for &cnt in &self.st_hist_count[rel_bin..] {
            gated_count = gated_count.saturating_add(cnt);
        }
        if gated_count < 2 {
            return 0.0;
        }
        let p10_target = ((gated_count as f64) * 0.10).ceil() as u64;
        let p95_target = ((gated_count as f64) * 0.95).ceil() as u64;
        let mut accum: u64 = 0;
        let mut p10_lufs = bin_to_lufs(rel_bin);
        let mut p95_lufs = bin_to_lufs(rel_bin);
        let mut got_p10 = false;
        for (offset, &cnt) in self.st_hist_count[rel_bin..].iter().enumerate() {
            accum = accum.saturating_add(cnt);
            let bin_lufs = bin_to_lufs(rel_bin + offset);
            if !got_p10 && accum >= p10_target {
                p10_lufs = bin_lufs;
                got_p10 = true;
            }
            if accum >= p95_target {
                p95_lufs = bin_lufs;
                break;
            }
        }
        (p95_lufs - p10_lufs).max(0.0) as f32
    }

    pub fn head_silence_ms(&self, frames_processed: u64) -> u32 {
        let frames = match self.first_active_frame {
            Some(idx) => idx,
            None => frames_processed,
        };
        frames_to_ms(frames, self.sample_rate_hz)
    }

    pub fn tail_silence_ms(&self, frames_processed: u64) -> u32 {
        let frames = match self.last_active_frame {
            Some(idx) => frames_processed.saturating_sub(idx.saturating_add(1)),
            None => frames_processed,
        };
        frames_to_ms(frames, self.sample_rate_hz)
    }
}

fn default_channel_weights(channels: usize) -> [f64; MAX_PREFLIGHT_CHANNELS] {
    let mut w = [0.0; MAX_PREFLIGHT_CHANNELS];
    match channels {
        1 => {
            w[0] = 1.0;
        }
        2 => {
            w[0] = 1.0;
            w[1] = 1.0;
        }
        3 => {
            w[0] = 1.0;
            w[1] = 1.0;
            w[2] = 1.0;
        }
        4 => {
            w[0] = 1.0;
            w[1] = 1.0;
            w[2] = 1.41;
            w[3] = 1.41;
        }
        5 => {
            w[0] = 1.0;
            w[1] = 1.0;
            w[2] = 1.0;
            w[3] = 1.41;
            w[4] = 1.41;
        }
        6 => {
            w[0] = 1.0;
            w[1] = 1.0;
            w[2] = 1.0;
            w[3] = 0.0;
            w[4] = 1.41;
            w[5] = 1.41;
        }
        7 => {
            w[0] = 1.0;
            w[1] = 1.0;
            w[2] = 1.0;
            w[3] = 0.0;
            w[4] = 1.41;
            w[5] = 1.41;
            w[6] = 1.41;
        }
        _ => {
            w[0] = 1.0;
            w[1] = 1.0;
            w[2] = 1.0;
            w[3] = 0.0;
            w[4] = 1.41;
            w[5] = 1.41;
            w[6] = 1.41;
            w[7] = 1.41;
        }
    }
    w
}

fn power_to_lufs(power: f64) -> f64 {
    if power <= 1.0e-12 {
        -120.0
    } else {
        -0.691 + 10.0 * power.log10()
    }
}

fn lufs_to_power(lufs: f64) -> f64 {
    10.0_f64.powf((lufs + 0.691) / 10.0)
}

fn lufs_to_bin(lufs: f64) -> usize {
    let offset = ((lufs - HIST_MIN_LUFS) / HIST_STEP_LU).floor();
    if offset <= 0.0 {
        0
    } else if offset >= (HIST_BINS - 1) as f64 {
        HIST_BINS - 1
    } else {
        offset as usize
    }
}

fn bin_to_lufs(bin: usize) -> f64 {
    HIST_MIN_LUFS + (bin as f64 + 0.5) * HIST_STEP_LU
}

fn frames_to_ms(frames: u64, sample_rate_hz: f32) -> u32 {
    if sample_rate_hz <= 0.0 || !sample_rate_hz.is_finite() {
        return 0;
    }
    let ms = ((frames as f64) * 1000.0 / (sample_rate_hz as f64)).round();
    if ms <= 0.0 {
        0
    } else if ms >= u32::MAX as f64 {
        u32::MAX
    } else {
        ms as u32
    }
}
