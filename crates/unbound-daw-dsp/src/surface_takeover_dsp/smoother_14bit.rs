use crate::numeric_stability::sanitize_and_clamp_f64;
use crate::smoother::{ParamSmoother, flush_denormal};
use crate::surface_takeover_dsp::types::{
    DEFAULT_SAMPLE_RATE_HZ, SmootherConfig, SmootherMode, sanitize_unit,
};

const MAX_MEDIAN_WINDOW: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HighResSmoother {
    config: SmootherConfig,
    sample_rate_hz: f64,
    median_buf: [f64; MAX_MEDIAN_WINDOW],
    median_len: usize,
    median_write_idx: usize,
    filtered_target: f64,
    one_pole: ParamSmoother,
    cd_pos: f64,
    cd_vel: f64,
    cd_omega: f64,
    cd_dt: f64,
    cd_exp: f64,
    jitter_suppressed_count: u64,
}

impl HighResSmoother {
    pub fn new(config: SmootherConfig, sample_rate_hz: f64, initial: f64) -> Self {
        let sr = if sample_rate_hz.is_finite() && sample_rate_hz >= 1_000.0 {
            sample_rate_hz
        } else {
            DEFAULT_SAMPLE_RATE_HZ
        };
        let cfg = sanitize_smoother_config(config);
        let init = sanitize_unit(initial, 0.0);
        let (cd_omega, cd_dt, cd_exp) = compute_cd_coeffs(cfg.tau_ms, sr);
        Self {
            config: cfg,
            sample_rate_hz: sr,
            median_buf: [init; MAX_MEDIAN_WINDOW],
            median_len: 1,
            median_write_idx: 0,
            filtered_target: init,
            one_pole: ParamSmoother::new(init, cfg.tau_ms, sr),
            cd_pos: init,
            cd_vel: 0.0,
            cd_omega,
            cd_dt,
            cd_exp,
            jitter_suppressed_count: 0,
        }
    }

    pub fn reset(&mut self, value: f64) {
        let init = sanitize_unit(value, 0.0);
        self.median_buf = [init; MAX_MEDIAN_WINDOW];
        self.median_len = 1;
        self.median_write_idx = 0;
        self.filtered_target = init;
        self.one_pole.reset(init);
        self.cd_pos = init;
        self.cd_vel = 0.0;
        self.jitter_suppressed_count = 0;
    }

    pub fn set_config(&mut self, config: SmootherConfig) {
        let cfg = sanitize_smoother_config(config);
        self.config = cfg;
        let current = self.current();
        self.one_pole = ParamSmoother::new(current, cfg.tau_ms, self.sample_rate_hz);
        self.one_pole.set_target(self.filtered_target);
        let (cd_omega, cd_dt, cd_exp) = compute_cd_coeffs(cfg.tau_ms, self.sample_rate_hz);
        self.cd_omega = cd_omega;
        self.cd_dt = cd_dt;
        self.cd_exp = cd_exp;
    }

    pub fn push_target(&mut self, raw_target: f64) -> f64 {
        if !raw_target.is_finite() {
            return self.filtered_target;
        }
        let clamped = sanitize_unit(raw_target, self.filtered_target);
        let delta_from_prev = clamped - self.filtered_target;
        let spike_limited = if delta_from_prev.abs() > self.config.spike_clamp_delta {
            sanitize_unit(
                self.filtered_target + delta_from_prev.signum() * self.config.spike_clamp_delta,
                self.filtered_target,
            )
        } else {
            clamped
        };

        let win = self.config.median_window;
        self.median_buf[self.median_write_idx] = spike_limited;
        self.median_write_idx = (self.median_write_idx + 1) % win;
        if self.median_len < win {
            self.median_len += 1;
        }

        let median_val = if win <= 1 || self.median_len < 3 {
            spike_limited
        } else {
            compute_median_small(&self.median_buf, self.median_len)
        };

        let at_endpoint = (clamped <= 1e-12 && self.filtered_target > 1e-12)
            || (clamped >= 1.0 - 1e-12 && self.filtered_target < 1.0 - 1e-12);
        let candidate = if at_endpoint { clamped } else { median_val };

        if !at_endpoint && (candidate - self.filtered_target).abs() <= self.config.adc_deadband {
            if (clamped - self.filtered_target).abs() > 1e-12 {
                self.jitter_suppressed_count = self.jitter_suppressed_count.saturating_add(1);
            }
            return self.filtered_target;
        }

        self.filtered_target = sanitize_unit(candidate, self.filtered_target);
        self.one_pole.set_target(self.filtered_target);
        self.filtered_target
    }

    pub fn set_target_direct(&mut self, target: f64) {
        if !target.is_finite() {
            return;
        }
        let unit = sanitize_unit(target, self.filtered_target);
        self.filtered_target = unit;
        self.median_buf = [unit; MAX_MEDIAN_WINDOW];
        self.median_len = self.config.median_window;
        self.median_write_idx = 0;
        self.one_pole.set_target(unit);
    }

    #[inline]
    pub fn next_sample(&mut self) -> f64 {
        let out = match self.config.mode {
            SmootherMode::OnePole => {
                let v = self.one_pole.next();
                self.cd_pos = v;
                self.cd_vel = 0.0;
                v
            }
            SmootherMode::CriticallyDamped => {
                let x0 = self.cd_pos - self.filtered_target;
                let v0 = self.cd_vel;
                if x0.abs() <= 1e-12 && v0.abs() <= 1e-12 {
                    self.cd_pos = self.filtered_target;
                    self.cd_vel = 0.0;
                } else {
                    let temp = v0 + self.cd_omega * x0;
                    let x1 = flush_denormal((x0 + temp * self.cd_dt) * self.cd_exp);
                    let v1 = flush_denormal((v0 - temp * self.cd_omega * self.cd_dt) * self.cd_exp);
                    self.cd_pos = flush_denormal(self.filtered_target + x1);
                    self.cd_vel = v1;
                }
                self.one_pole.reset(self.cd_pos);
                self.one_pole.set_target(self.filtered_target);
                self.cd_pos
            }
        };
        let clean = flush_denormal(sanitize_and_clamp_f64(out, 1.0).max(0.0));
        self.cd_pos = clean;
        clean
    }

    pub const fn current(&self) -> f64 {
        match self.config.mode {
            SmootherMode::OnePole => self.one_pole.current(),
            SmootherMode::CriticallyDamped => self.cd_pos,
        }
    }

    pub const fn filtered_target(&self) -> f64 {
        self.filtered_target
    }

    pub const fn jitter_suppressed_count(&self) -> u64 {
        self.jitter_suppressed_count
    }

    pub const fn config(&self) -> SmootherConfig {
        self.config
    }
}

fn compute_cd_coeffs(tau_ms: f64, sample_rate_hz: f64) -> (f64, f64, f64) {
    let tau_sec = (tau_ms.max(0.1)) * 0.001;
    let omega = 2.0 / tau_sec;
    let dt = 1.0 / sample_rate_hz.max(1.0);
    let exp_term = (-omega * dt).exp();
    (omega, dt, exp_term)
}

fn compute_median_small(buf: &[f64; MAX_MEDIAN_WINDOW], len: usize) -> f64 {
    let n = len.clamp(1, MAX_MEDIAN_WINDOW);
    let mut sorted = [0.0_f64; MAX_MEDIAN_WINDOW];
    let mut i = 0;
    while i < n {
        sorted[i] = buf[i];
        i += 1;
    }
    let mut a = 1;
    while a < n {
        let key = sorted[a];
        let mut b = a;
        while b > 0 && sorted[b - 1] > key {
            sorted[b] = sorted[b - 1];
            b -= 1;
        }
        sorted[b] = key;
        a += 1;
    }
    sorted[n / 2]
}

fn sanitize_smoother_config(config: SmootherConfig) -> SmootherConfig {
    let tau_ms = if config.tau_ms.is_finite() {
        config.tau_ms.clamp(0.1, 500.0)
    } else {
        12.0
    };
    let adc_deadband = if config.adc_deadband.is_finite() {
        config.adc_deadband.clamp(0.0, 0.05)
    } else {
        2.0 / 16_383.0
    };
    let median_window = match config.median_window {
        0 | 1 => 1,
        2 | 3 => 3,
        _ => 5,
    };
    let spike_clamp_delta = if config.spike_clamp_delta.is_finite() {
        config.spike_clamp_delta.clamp(0.01, 1.0)
    } else {
        1.0
    };
    SmootherConfig {
        mode: config.mode,
        tau_ms,
        adc_deadband,
        median_window,
        spike_clamp_delta,
    }
}
