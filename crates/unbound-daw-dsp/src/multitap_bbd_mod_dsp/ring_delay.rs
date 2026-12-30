use std::f64::consts::{FRAC_1_SQRT_2, TAU};

use super::plan_dto::{
    DelayInterpolationMode, FeedbackMatrixSnapshot, FeedbackTopology, MODFX_DSP_MAX_TAPS,
    MODFX_MAX_DELAY_SECS, MODFX_MIN_DELAY_SAMPLES, PlannedTapRuntime, clamp_finite_f64,
    sanitize_f64,
};

#[derive(Clone, Copy, Default)]
struct ThiranState {
    x_prev: f64,
    y_prev: f64,
}

impl ThiranState {
    fn reset(&mut self) {
        self.x_prev = 0.0;
        self.y_prev = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f64, delta: f64) -> f64 {
        let a1 = (1.0 - delta) / (1.0 + delta);
        let y = sanitize_f64(a1 * (x - self.y_prev) + self.x_prev);
        self.x_prev = x;
        self.y_prev = y;
        y
    }
}

#[derive(Clone, Copy, Default)]
struct OnePoleTone {
    lp_state: f64,
    hp_prev_in: f64,
    hp_state: f64,
}

impl OnePoleTone {
    fn reset(&mut self) {
        self.lp_state = 0.0;
        self.hp_prev_in = 0.0;
        self.hp_state = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f64, lp_alpha: f64, hp_alpha: f64) -> f64 {
        let lp = sanitize_f64(self.lp_state + lp_alpha * (x - self.lp_state));
        self.lp_state = lp;
        let hp = sanitize_f64(hp_alpha * (self.hp_state + lp - self.hp_prev_in));
        self.hp_prev_in = lp;
        self.hp_state = hp;
        hp
    }
}

#[derive(Clone, Copy)]
struct TapRuntimeCache {
    enabled: bool,
    delay_samples: f64,
    gain_signed: f64,
    pan_l: f64,
    pan_r: f64,
    feedback_send: f64,
    lp_alpha: f64,
    hp_alpha: f64,
}

impl Default for TapRuntimeCache {
    fn default() -> Self {
        Self {
            enabled: false,
            delay_samples: 4800.0,
            gain_signed: 1.0,
            pan_l: FRAC_1_SQRT_2,
            pan_r: FRAC_1_SQRT_2,
            feedback_send: 1.0,
            lp_alpha: 1.0,
            hp_alpha: 0.999,
        }
    }
}

pub(crate) struct MultiTapRingDelay {
    sample_rate: f64,
    buf_l: Vec<f64>,
    buf_r: Vec<f64>,
    mask: usize,
    max_delay_samples: f64,
    write_pos: usize,
    interp_mode: DelayInterpolationMode,
    taps: [TapRuntimeCache; MODFX_DSP_MAX_TAPS],
    thiran_l: [ThiranState; MODFX_DSP_MAX_TAPS],
    thiran_r: [ThiranState; MODFX_DSP_MAX_TAPS],
    tone_l: [OnePoleTone; MODFX_DSP_MAX_TAPS],
    tone_r: [OnePoleTone; MODFX_DSP_MAX_TAPS],
    any_tap_enabled: bool,
    primary_delay_ms: f64,
    fb_ll: f64,
    fb_lr: f64,
    fb_rl: f64,
    fb_rr: f64,
    is_ping_pong: bool,
}

impl MultiTapRingDelay {
    pub(crate) fn new(sample_rate: f64) -> Self {
        let sr = sample_rate.max(1.0);
        let required = ((sr * MODFX_MAX_DELAY_SECS).ceil() as usize) + 256;
        let cap = required.next_power_of_two();
        let max_delay_samples = (cap - 8) as f64;
        Self {
            sample_rate: sr,
            buf_l: vec![0.0; cap],
            buf_r: vec![0.0; cap],
            mask: cap - 1,
            max_delay_samples,
            write_pos: 0,
            interp_mode: DelayInterpolationMode::LagrangeCubic,
            taps: [TapRuntimeCache::default(); MODFX_DSP_MAX_TAPS],
            thiran_l: [ThiranState::default(); MODFX_DSP_MAX_TAPS],
            thiran_r: [ThiranState::default(); MODFX_DSP_MAX_TAPS],
            tone_l: [OnePoleTone::default(); MODFX_DSP_MAX_TAPS],
            tone_r: [OnePoleTone::default(); MODFX_DSP_MAX_TAPS],
            any_tap_enabled: false,
            primary_delay_ms: 100.0,
            fb_ll: 0.35,
            fb_lr: 0.0,
            fb_rl: 0.0,
            fb_rr: 0.35,
            is_ping_pong: false,
        }
    }

    pub(crate) fn reset(&mut self) {
        self.buf_l.fill(0.0);
        self.buf_r.fill(0.0);
        self.write_pos = 0;
        for state in &mut self.thiran_l {
            state.reset();
        }
        for state in &mut self.thiran_r {
            state.reset();
        }
        for tone in &mut self.tone_l {
            tone.reset();
        }
        for tone in &mut self.tone_r {
            tone.reset();
        }
    }

    pub(crate) fn configure(
        &mut self,
        interp_mode: DelayInterpolationMode,
        taps: &[PlannedTapRuntime; MODFX_DSP_MAX_TAPS],
        feedback: &FeedbackMatrixSnapshot,
    ) {
        self.interp_mode = interp_mode;
        let mut any_enabled = false;
        let mut max_active_samples = 0.0_f64;

        for (i, tap) in taps.iter().enumerate() {
            let delay = clamp_finite_f64(
                tap.delay_samples,
                MODFX_MIN_DELAY_SAMPLES,
                self.max_delay_samples,
                4800.0,
            );
            let gain = clamp_finite_f64(f64::from(tap.gain_linear), 0.0, 4.0, 0.0);
            let polarity = if tap.polarity_sign < 0.0 { -1.0 } else { 1.0 };
            let pan_l = clamp_finite_f64(f64::from(tap.pan_l), 0.0, 2.0, FRAC_1_SQRT_2);
            let pan_r = clamp_finite_f64(f64::from(tap.pan_r), 0.0, 2.0, FRAC_1_SQRT_2);
            let fb_send = clamp_finite_f64(f64::from(tap.feedback_send), 0.0, 1.5, 0.0);

            let hi_hz = clamp_finite_f64(
                f64::from(tap.high_cut_hz),
                200.0,
                self.sample_rate * 0.48,
                18_000.0,
            );
            let lo_hz = clamp_finite_f64(
                f64::from(tap.low_cut_hz),
                10.0,
                (hi_hz * 0.9).max(20.0),
                20.0,
            );

            let lp_alpha = if hi_hz >= self.sample_rate * 0.45 {
                1.0
            } else {
                (1.0 - (-TAU * hi_hz / self.sample_rate).exp()).clamp(1e-4, 1.0)
            };
            let hp_alpha = if lo_hz <= 20.5 {
                1.0
            } else {
                (1.0 / (1.0 + TAU * lo_hz / self.sample_rate)).clamp(0.05, 1.0)
            };

            if tap.enabled {
                any_enabled = true;
                max_active_samples = max_active_samples.max(delay);
            }

            self.taps[i] = TapRuntimeCache {
                enabled: tap.enabled,
                delay_samples: delay,
                gain_signed: gain * polarity,
                pan_l,
                pan_r,
                feedback_send: fb_send,
                lp_alpha,
                hp_alpha,
            };
        }

        self.any_tap_enabled = any_enabled;
        if max_active_samples > 0.0 {
            self.primary_delay_ms = (max_active_samples / self.sample_rate) * 1000.0;
        }

        let raw_ll = clamp_finite_f64(f64::from(feedback.matrix_ll), -1.10, 1.10, 0.0);
        let raw_lr = clamp_finite_f64(f64::from(feedback.matrix_lr), -1.10, 1.10, 0.0);
        let raw_rl = clamp_finite_f64(f64::from(feedback.matrix_rl), -1.10, 1.10, 0.0);
        let raw_rr = clamp_finite_f64(f64::from(feedback.matrix_rr), -1.10, 1.10, 0.0);

        let (mut ll, mut lr, mut rl, mut rr) = match feedback.topology {
            FeedbackTopology::StereoDual => {
                self.is_ping_pong = false;
                (raw_ll, 0.0, 0.0, raw_rr)
            }
            FeedbackTopology::PingPong => {
                self.is_ping_pong = true;
                let eff_lr = if raw_lr.abs() > 1e-9 { raw_lr } else { raw_ll };
                let eff_rl = if raw_rl.abs() > 1e-9 { raw_rl } else { raw_rr };
                (0.0, eff_lr, eff_rl, 0.0)
            }
            FeedbackTopology::CrossMatrix => {
                self.is_ping_pong = false;
                (raw_ll, raw_lr, raw_rl, raw_rr)
            }
        };

        let radius = spectral_radius_2x2(ll, lr, rl, rr);
        if radius > 1.10 {
            let scale = 1.10 / radius;
            ll *= scale;
            lr *= scale;
            rl *= scale;
            rr *= scale;
        }

        self.fb_ll = ll;
        self.fb_lr = lr;
        self.fb_rl = rl;
        self.fb_rr = rr;
    }

    pub(crate) const fn any_tap_enabled(&self) -> bool {
        self.any_tap_enabled
    }

    pub(crate) const fn is_ping_pong(&self) -> bool {
        self.is_ping_pong
    }

    pub(crate) const fn primary_delay_ms(&self) -> f64 {
        self.primary_delay_ms
    }

    #[inline]
    fn read_lagrange(buf: &[f64], mask: usize, write_pos: usize, delay: f64) -> f64 {
        let i = delay.floor() as usize;
        let d = delay - (i as f64);

        let xm1 = buf[write_pos.wrapping_sub(i.saturating_sub(1)) & mask];
        let x0 = buf[write_pos.wrapping_sub(i) & mask];
        let x1 = buf[write_pos.wrapping_sub(i + 1) & mask];
        let x2 = buf[write_pos.wrapping_sub(i + 2) & mask];

        let dm1 = d - 1.0;
        let dm2 = d - 2.0;
        let dp1 = d + 1.0;

        let c_m1 = -d * dm1 * dm2 * (1.0 / 6.0);
        let c_0 = dp1 * dm1 * dm2 * 0.5;
        let c_1 = -dp1 * d * dm2 * 0.5;
        let c_2 = dp1 * d * dm1 * (1.0 / 6.0);

        sanitize_f64(c_m1 * xm1 + c_0 * x0 + c_1 * x1 + c_2 * x2)
    }

    #[inline]
    fn read_thiran(
        buf: &[f64],
        mask: usize,
        write_pos: usize,
        delay: f64,
        state: &mut ThiranState,
    ) -> f64 {
        let i_ap = (delay - 0.5).floor().max(0.0) as usize;
        let delta = (delay - (i_ap as f64)).clamp(0.15, 1.85);
        let x = buf[write_pos.wrapping_sub(i_ap) & mask];
        state.process(x, delta)
    }

    #[inline]
    pub(crate) fn read_all_taps(
        &mut self,
        mod_offset_l: f64,
        mod_offset_r: f64,
        tap_abs_out: &mut [f64; MODFX_DSP_MAX_TAPS],
    ) -> (f64, f64, f64, f64) {
        let mut wet_l = 0.0_f64;
        let mut wet_r = 0.0_f64;
        let mut fb_l = 0.0_f64;
        let mut fb_r = 0.0_f64;
        let mut fb_weight_sum = 0.0_f64;

        let max_d = self.max_delay_samples;
        let use_thiran = matches!(self.interp_mode, DelayInterpolationMode::ThiranAllpass)
            && mod_offset_l.abs() <= 1e-9
            && mod_offset_r.abs() <= 1e-9;

        for i in 0..MODFX_DSP_MAX_TAPS {
            let tap = self.taps[i];
            if !tap.enabled {
                tap_abs_out[i] = 0.0;
                continue;
            }

            let d_l = (tap.delay_samples + mod_offset_l).clamp(MODFX_MIN_DELAY_SAMPLES, max_d);
            let d_r = (tap.delay_samples + mod_offset_r).clamp(MODFX_MIN_DELAY_SAMPLES, max_d);

            let (raw_l, raw_r) = if use_thiran {
                (
                    Self::read_thiran(
                        &self.buf_l,
                        self.mask,
                        self.write_pos,
                        d_l,
                        &mut self.thiran_l[i],
                    ),
                    Self::read_thiran(
                        &self.buf_r,
                        self.mask,
                        self.write_pos,
                        d_r,
                        &mut self.thiran_r[i],
                    ),
                )
            } else {
                (
                    Self::read_lagrange(&self.buf_l, self.mask, self.write_pos, d_l),
                    Self::read_lagrange(&self.buf_r, self.mask, self.write_pos, d_r),
                )
            };

            let filt_l = if tap.lp_alpha >= 0.9999 && tap.hp_alpha >= 0.9999 {
                raw_l
            } else {
                self.tone_l[i].process(raw_l, tap.lp_alpha, tap.hp_alpha)
            };
            let filt_r = if tap.lp_alpha >= 0.9999 && tap.hp_alpha >= 0.9999 {
                raw_r
            } else {
                self.tone_r[i].process(raw_r, tap.lp_alpha, tap.hp_alpha)
            };

            let tl = filt_l * tap.gain_signed * tap.pan_l;
            let tr = filt_r * tap.gain_signed * tap.pan_r;

            wet_l += tl;
            wet_r += tr;
            tap_abs_out[i] = tl.abs().max(tr.abs());

            if tap.feedback_send > 0.0 {
                fb_l += filt_l * tap.feedback_send;
                fb_r += filt_r * tap.feedback_send;
                fb_weight_sum += tap.feedback_send;
            }
        }

        if fb_weight_sum > 1.0 {
            let inv = 1.0 / fb_weight_sum;
            fb_l *= inv;
            fb_r *= inv;
        }

        (
            sanitize_f64(wet_l),
            sanitize_f64(wet_r),
            sanitize_f64(fb_l),
            sanitize_f64(fb_r),
        )
    }

    #[inline]
    pub(crate) fn apply_feedback_matrix(&self, fb_l: f64, fb_r: f64) -> (f64, f64) {
        let m_l = self.fb_ll * fb_l + self.fb_lr * fb_r;
        let m_r = self.fb_rl * fb_l + self.fb_rr * fb_r;
        let ceiling = 1.25;
        let lim_l = ceiling * (m_l / ceiling).tanh();
        let lim_r = ceiling * (m_r / ceiling).tanh();
        (sanitize_f64(lim_l), sanitize_f64(lim_r))
    }

    #[inline]
    pub(crate) fn write_sample(&mut self, in_l: f64, in_r: f64) {
        self.buf_l[self.write_pos] = sanitize_f64(in_l);
        self.buf_r[self.write_pos] = sanitize_f64(in_r);
        self.write_pos = (self.write_pos + 1) & self.mask;
    }
}

fn spectral_radius_2x2(a: f64, b: f64, c: f64, d: f64) -> f64 {
    let trace = a + d;
    let det = a * d - b * c;
    let disc = trace * trace - 4.0 * det;
    if disc >= 0.0 {
        let sq = disc.sqrt();
        let l1 = (0.5 * (trace + sq)).abs();
        let l2 = (0.5 * (trace - sq)).abs();
        l1.max(l2)
    } else {
        det.abs().sqrt()
    }
}
