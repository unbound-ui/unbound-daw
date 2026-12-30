use std::f64::consts::{PI, TAU};

use crate::smoother::{ParamSmoother, flush_denormal};

pub const KEYLOCK_FFT_SIZE: usize = 512;
pub const KEYLOCK_HOP_SIZE: usize = 128;
pub const KEYLOCK_BINS: usize = KEYLOCK_FFT_SIZE / 2 + 1;
const KEYLOCK_COLA_NORM: f64 = 1.5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeckPlaybackMode {
    VinylVarispeed,
    KeyLock,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeckLoopRange {
    pub start_sample: f64,
    pub end_sample: f64,
    pub active: bool,
}

impl Default for DeckLoopRange {
    fn default() -> Self {
        Self {
            start_sample: 0.0,
            end_sample: 0.0,
            active: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeckTransportParams {
    pub playing: bool,
    pub reverse: bool,
    pub mode: DeckPlaybackMode,
    pub tempo_ratio: f64,
    pub jog_nudge_delta: f64,
    pub vinyl_brake_enabled: bool,
    pub vinyl_brake_tau_ms: f64,
    pub slip_mode: bool,
    pub base_bpm: f32,
    pub phase_error_beats: f32,
    pub loop_range: DeckLoopRange,
}

impl Default for DeckTransportParams {
    fn default() -> Self {
        Self {
            playing: false,
            reverse: false,
            mode: DeckPlaybackMode::VinylVarispeed,
            tempo_ratio: 1.0,
            jog_nudge_delta: 0.0,
            vinyl_brake_enabled: true,
            vinyl_brake_tau_ms: 180.0,
            slip_mode: false,
            base_bpm: 128.0,
            phase_error_beats: 0.0,
            loop_range: DeckLoopRange::default(),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct StereoAudioBufferView<'a> {
    pub left: &'a [f32],
    pub right: &'a [f32],
}

impl<'a> StereoAudioBufferView<'a> {
    pub const fn new(left: &'a [f32], right: &'a [f32]) -> Self {
        Self { left, right }
    }

    pub fn len(&self) -> usize {
        self.left.len().min(self.right.len())
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[inline]
fn sanitize_sample_f64(value: f32, anomaly_count: &mut u64) -> f64 {
    if value.is_finite() {
        flush_denormal(f64::from(value))
    } else {
        *anomaly_count = anomaly_count.saturating_add(1);
        0.0
    }
}

#[inline]
fn sanitize_scalar_f64(value: f64, fallback: f64, min_v: f64, max_v: f64) -> f64 {
    if value.is_finite() {
        value.clamp(min_v, max_v)
    } else {
        fallback
    }
}

#[inline]
fn wrap_phase_pi(mut phase: f64) -> f64 {
    while phase > PI {
        phase -= TAU;
    }
    while phase < -PI {
        phase += TAU;
    }
    phase
}

#[inline]
fn hermite_4pt(y0: f64, y1: f64, y2: f64, y3: f64, t: f64) -> f64 {
    let c0 = y1;
    let c1 = 0.5 * (y2 - y0);
    let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
    let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
    flush_denormal(((c3 * t + c2) * t + c1) * t + c0)
}

#[inline]
fn sample_clamped(slice: &[f32], idx: isize, len: usize, anomaly_count: &mut u64) -> f64 {
    if len == 0 {
        return 0.0;
    }
    let clamped = idx.clamp(0, len.saturating_sub(1) as isize) as usize;
    sanitize_sample_f64(slice[clamped], anomaly_count)
}

#[inline]
fn read_hermite_stereo(
    source: StereoAudioBufferView<'_>,
    position: f64,
    anomaly_count: &mut u64,
) -> (f64, f64) {
    let len = source.len();
    if len == 0 || !position.is_finite() {
        return (0.0, 0.0);
    }
    let max_pos = len.saturating_sub(1) as f64;
    if position < 0.0 || position > max_pos {
        return (0.0, 0.0);
    }
    let base = position.floor() as isize;
    let frac = position - (base as f64);

    let l0 = sample_clamped(source.left, base - 1, len, anomaly_count);
    let l1 = sample_clamped(source.left, base, len, anomaly_count);
    let l2 = sample_clamped(source.left, base + 1, len, anomaly_count);
    let l3 = sample_clamped(source.left, base + 2, len, anomaly_count);

    let r0 = sample_clamped(source.right, base - 1, len, anomaly_count);
    let r1 = sample_clamped(source.right, base, len, anomaly_count);
    let r2 = sample_clamped(source.right, base + 1, len, anomaly_count);
    let r3 = sample_clamped(source.right, base + 2, len, anomaly_count);

    (
        hermite_4pt(l0, l1, l2, l3, frac),
        hermite_4pt(r0, r1, r2, r3, frac),
    )
}

fn radix2_fft_in_place(re: &mut [f64], im: &mut [f64], inverse: bool) {
    let n = re.len();
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }

    let sign = if inverse { 1.0 } else { -1.0 };
    let mut len = 2usize;
    while len <= n {
        let half = len >> 1;
        let angle_step = sign * TAU / (len as f64);
        let w_len_re = angle_step.cos();
        let w_len_im = angle_step.sin();
        let mut start = 0usize;
        while start < n {
            let mut w_re = 1.0;
            let mut w_im = 0.0;
            for offset in 0..half {
                let u_idx = start + offset;
                let v_idx = u_idx + half;
                let v_re = re[v_idx] * w_re - im[v_idx] * w_im;
                let v_im = re[v_idx] * w_im + im[v_idx] * w_re;
                let u_re = re[u_idx];
                let u_im = im[u_idx];
                re[u_idx] = u_re + v_re;
                im[u_idx] = u_im + v_im;
                re[v_idx] = u_re - v_re;
                im[v_idx] = u_im - v_im;
                let next_w_re = w_re * w_len_re - w_im * w_len_im;
                let next_w_im = w_re * w_len_im + w_im * w_len_re;
                w_re = next_w_re;
                w_im = next_w_im;
            }
            start += len;
        }
        len <<= 1;
    }

    if inverse {
        let inv_n = 1.0 / (n as f64);
        for i in 0..n {
            re[i] = flush_denormal(re[i] * inv_n);
            im[i] = flush_denormal(im[i] * inv_n);
        }
    }
}

#[derive(Debug, Clone)]
struct KeylockChannelState {
    fft_re: Vec<f64>,
    fft_im: Vec<f64>,
    mag: Vec<f64>,
    phase: Vec<f64>,
    prev_analysis_phase: Vec<f64>,
    synth_phase: Vec<f64>,
    phase_delta: Vec<f64>,
    ola_buf: Vec<f64>,
}

impl KeylockChannelState {
    fn new() -> Self {
        Self {
            fft_re: vec![0.0; KEYLOCK_FFT_SIZE],
            fft_im: vec![0.0; KEYLOCK_FFT_SIZE],
            mag: vec![0.0; KEYLOCK_BINS],
            phase: vec![0.0; KEYLOCK_BINS],
            prev_analysis_phase: vec![0.0; KEYLOCK_BINS],
            synth_phase: vec![0.0; KEYLOCK_BINS],
            phase_delta: vec![0.0; KEYLOCK_BINS],
            ola_buf: vec![0.0; KEYLOCK_FFT_SIZE],
        }
    }

    fn reset(&mut self) {
        self.fft_re.fill(0.0);
        self.fft_im.fill(0.0);
        self.mag.fill(0.0);
        self.phase.fill(0.0);
        self.prev_analysis_phase.fill(0.0);
        self.synth_phase.fill(0.0);
        self.phase_delta.fill(0.0);
        self.ola_buf.fill(0.0);
    }

    fn synthesize_hop(&mut self, window: &[f64], analysis_hop: f64, primed: bool) {
        radix2_fft_in_place(&mut self.fft_re, &mut self.fft_im, false);

        for k in 0..KEYLOCK_BINS {
            let re = self.fft_re[k];
            let im = self.fft_im[k];
            self.mag[k] = re.hypot(im);
            self.phase[k] = im.atan2(re);
        }

        let safe_hop = if analysis_hop.abs() < 1e-4 {
            if analysis_hop.is_sign_negative() {
                -1e-4
            } else {
                1e-4
            }
        } else {
            analysis_hop
        };

        let hop_s = KEYLOCK_HOP_SIZE as f64;
        let fft_n = KEYLOCK_FFT_SIZE as f64;

        for k in 0..KEYLOCK_BINS {
            if !primed {
                self.synth_phase[k] = self.phase[k];
                self.phase_delta[k] = 0.0;
            } else {
                let omega = TAU * (k as f64) / fft_n;
                let expected = omega * safe_hop;
                let deviation =
                    wrap_phase_pi(self.phase[k] - self.prev_analysis_phase[k] - expected);
                let true_freq = omega + deviation / safe_hop;
                let next_synth = wrap_phase_pi(self.synth_phase[k] + true_freq * hop_s);
                self.phase_delta[k] = wrap_phase_pi(next_synth - self.phase[k]);
                self.synth_phase[k] = next_synth;
            }
            self.prev_analysis_phase[k] = self.phase[k];
        }

        if primed {
            for k in 1..(KEYLOCK_BINS - 1) {
                let m_prev = self.mag[k - 1];
                let m_curr = self.mag[k];
                let m_next = self.mag[k + 1];
                if m_curr > m_prev && m_curr >= m_next {
                    let peak_rotation = self.phase_delta[k];
                    self.synth_phase[k - 1] = wrap_phase_pi(self.phase[k - 1] + peak_rotation);
                    self.synth_phase[k + 1] = wrap_phase_pi(self.phase[k + 1] + peak_rotation);
                }
            }
        }

        for k in 0..KEYLOCK_BINS {
            let m = self.mag[k];
            let p = self.synth_phase[k];
            let re = flush_denormal(m * p.cos());
            let im = flush_denormal(m * p.sin());
            self.fft_re[k] = re;
            self.fft_im[k] = im;
            if k > 0 && k < KEYLOCK_BINS - 1 {
                let mirror = KEYLOCK_FFT_SIZE - k;
                self.fft_re[mirror] = re;
                self.fft_im[mirror] = -im;
            }
        }

        radix2_fft_in_place(&mut self.fft_re, &mut self.fft_im, true);

        let inv_cola = 1.0 / KEYLOCK_COLA_NORM;
        for i in 0..KEYLOCK_FFT_SIZE {
            self.ola_buf[i] =
                flush_denormal(self.ola_buf[i] + self.fft_re[i] * window[i] * inv_cola);
        }
    }

    fn shift_hop(&mut self) {
        self.ola_buf
            .copy_within(KEYLOCK_HOP_SIZE..KEYLOCK_FFT_SIZE, 0);
        for slot in &mut self.ola_buf[(KEYLOCK_FFT_SIZE - KEYLOCK_HOP_SIZE)..KEYLOCK_FFT_SIZE] {
            *slot = 0.0;
        }
    }
}

#[derive(Debug, Clone)]
pub struct VarispeedKeylockDeck {
    sample_rate_hz: f64,
    params: DeckTransportParams,
    playhead_sample: f64,
    slip_sample: f64,
    rate_smoother: ParamSmoother,
    vinyl_velocity: f64,
    hann_window: Vec<f64>,
    keylock_l: KeylockChannelState,
    keylock_r: KeylockChannelState,
    keylock_out_pos: usize,
    keylock_primed: bool,
    was_keylock: bool,
    was_slip_active: bool,
}

impl VarispeedKeylockDeck {
    pub fn new(sample_rate_hz: f64) -> Self {
        let safe_sr = sanitize_scalar_f64(sample_rate_hz, 48_000.0, 8_000.0, 384_000.0);
        let mut hann_window = vec![0.0; KEYLOCK_FFT_SIZE];
        let inv_n = TAU / (KEYLOCK_FFT_SIZE as f64);
        for (i, slot) in hann_window.iter_mut().enumerate() {
            *slot = 0.5 * (1.0 - (inv_n * (i as f64)).cos());
        }
        Self {
            sample_rate_hz: safe_sr,
            params: DeckTransportParams::default(),
            playhead_sample: 0.0,
            slip_sample: 0.0,
            rate_smoother: ParamSmoother::new(1.0, 8.0, safe_sr),
            vinyl_velocity: 0.0,
            hann_window,
            keylock_l: KeylockChannelState::new(),
            keylock_r: KeylockChannelState::new(),
            keylock_out_pos: KEYLOCK_HOP_SIZE,
            keylock_primed: false,
            was_keylock: false,
            was_slip_active: false,
        }
    }

    pub fn reset(&mut self) {
        self.playhead_sample = 0.0;
        self.slip_sample = 0.0;
        self.rate_smoother.reset(1.0);
        self.vinyl_velocity = 0.0;
        self.keylock_l.reset();
        self.keylock_r.reset();
        self.keylock_out_pos = KEYLOCK_HOP_SIZE;
        self.keylock_primed = false;
        self.was_keylock = false;
        self.was_slip_active = false;
    }

    pub fn seek(&mut self, sample_position: f64) {
        let safe_pos = sanitize_scalar_f64(sample_position, 0.0, 0.0, 1e12);
        self.playhead_sample = safe_pos;
        if !self.params.slip_mode {
            self.slip_sample = safe_pos;
        }
        self.keylock_l.reset();
        self.keylock_r.reset();
        self.keylock_out_pos = KEYLOCK_HOP_SIZE;
        self.keylock_primed = false;
    }

    pub fn set_params(&mut self, params: DeckTransportParams) {
        if self.was_slip_active && !params.slip_mode {
            self.playhead_sample = self.slip_sample;
        }
        self.was_slip_active = params.slip_mode;
        self.params = params;
        let target_ratio = sanitize_scalar_f64(params.tempo_ratio, 1.0, 0.06, 4.0);
        let target_nudge = sanitize_scalar_f64(params.jog_nudge_delta, 0.0, -0.5, 0.5);
        self.rate_smoother
            .set_target((target_ratio + target_nudge).clamp(0.05, 4.5));
    }

    pub const fn params(&self) -> &DeckTransportParams {
        &self.params
    }

    pub const fn playhead_sample(&self) -> f64 {
        self.playhead_sample
    }

    pub const fn slip_sample(&self) -> f64 {
        self.slip_sample
    }

    pub fn effective_bpm(&self) -> f32 {
        let base = if self.params.base_bpm.is_finite() {
            self.params.base_bpm.clamp(20.0, 300.0)
        } else {
            128.0
        };
        let speed = self.vinyl_velocity.abs() * self.rate_smoother.current();
        (f64::from(base) * speed) as f32
    }

    fn apply_loop_wrap(&mut self) {
        let lr = self.params.loop_range;
        if !lr.active || !lr.start_sample.is_finite() || !lr.end_sample.is_finite() {
            return;
        }
        let span = lr.end_sample - lr.start_sample;
        if span <= 1.0 {
            return;
        }
        while self.playhead_sample >= lr.end_sample {
            self.playhead_sample -= span;
        }
        while self.playhead_sample < lr.start_sample {
            self.playhead_sample += span;
        }
    }

    fn step_vinyl_velocity(&mut self) -> f64 {
        let target_vel = if self.params.playing {
            if self.params.reverse { -1.0 } else { 1.0 }
        } else {
            0.0
        };
        if self.params.vinyl_brake_enabled {
            let tau_ms = sanitize_scalar_f64(self.params.vinyl_brake_tau_ms, 180.0, 1.0, 5_000.0);
            let coeff = 1.0 - (-1.0 / (tau_ms * 0.001 * self.sample_rate_hz)).exp();
            self.vinyl_velocity =
                flush_denormal(self.vinyl_velocity + (target_vel - self.vinyl_velocity) * coeff);
            if (self.vinyl_velocity - target_vel).abs() < 1e-6 {
                self.vinyl_velocity = target_vel;
            }
        } else {
            self.vinyl_velocity = target_vel;
        }
        self.vinyl_velocity
    }

    pub fn process_sample(
        &mut self,
        source: Option<StereoAudioBufferView<'_>>,
        anomaly_count: &mut u64,
    ) -> (f64, f64) {
        let smoothed_rate = self.rate_smoother.next();
        let velocity = self.step_vinyl_velocity();
        let effective_step = velocity * smoothed_rate;

        let Some(audio) = source else {
            return (0.0, 0.0);
        };
        if audio.is_empty() {
            return (0.0, 0.0);
        }

        if self.params.playing {
            let nominal = sanitize_scalar_f64(self.params.tempo_ratio, 1.0, 0.06, 4.0);
            self.slip_sample = (self.slip_sample + nominal).clamp(0.0, audio.len() as f64);
        }

        let use_keylock =
            matches!(self.params.mode, DeckPlaybackMode::KeyLock) && effective_step.abs() > 0.05;

        if use_keylock {
            if !self.was_keylock {
                self.keylock_l.reset();
                self.keylock_r.reset();
                self.keylock_out_pos = KEYLOCK_HOP_SIZE;
                self.keylock_primed = false;
                self.was_keylock = true;
            }

            if self.keylock_out_pos >= KEYLOCK_HOP_SIZE {
                self.keylock_l.shift_hop();
                self.keylock_r.shift_hop();

                for i in 0..KEYLOCK_FFT_SIZE {
                    let tap_pos = self.playhead_sample + (i as f64);
                    let (sl, sr) = read_hermite_stereo(audio, tap_pos, anomaly_count);
                    let w = self.hann_window[i];
                    self.keylock_l.fft_re[i] = flush_denormal(sl * w);
                    self.keylock_l.fft_im[i] = 0.0;
                    self.keylock_r.fft_re[i] = flush_denormal(sr * w);
                    self.keylock_r.fft_im[i] = 0.0;
                }

                let analysis_hop = effective_step * (KEYLOCK_HOP_SIZE as f64);
                self.keylock_l
                    .synthesize_hop(&self.hann_window, analysis_hop, self.keylock_primed);
                self.keylock_r
                    .synthesize_hop(&self.hann_window, analysis_hop, self.keylock_primed);
                self.keylock_primed = true;
                self.keylock_out_pos = 0;
            }

            let out_l = flush_denormal(self.keylock_l.ola_buf[self.keylock_out_pos]);
            let out_r = flush_denormal(self.keylock_r.ola_buf[self.keylock_out_pos]);
            self.keylock_out_pos += 1;

            self.playhead_sample += effective_step;
            self.apply_loop_wrap();
            self.playhead_sample = self.playhead_sample.clamp(0.0, audio.len() as f64);
            if !self.params.slip_mode {
                self.slip_sample = self.playhead_sample;
            }

            (out_l, out_r)
        } else {
            self.was_keylock = false;
            let (out_l, out_r) = if effective_step.abs() <= 1e-6 {
                (0.0, 0.0)
            } else {
                read_hermite_stereo(audio, self.playhead_sample, anomaly_count)
            };

            self.playhead_sample += effective_step;
            self.apply_loop_wrap();
            self.playhead_sample = self.playhead_sample.clamp(0.0, audio.len() as f64);
            if !self.params.slip_mode {
                self.slip_sample = self.playhead_sample;
            }

            (flush_denormal(out_l), flush_denormal(out_r))
        }
    }
}
