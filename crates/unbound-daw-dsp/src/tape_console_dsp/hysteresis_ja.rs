use crate::smoother::flush_denormal;
use std::f64::consts::PI;

pub const LANGEVIN_TAYLOR_THRESHOLD: f64 = 1e-4;
pub const MIN_BIAS_TRIM_DB: f64 = -3.0;
pub const MAX_BIAS_TRIM_DB: f64 = 3.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TapeFormula {
    Formula456,
    Formula900,
    FormulaGp9,
    Formula250,
}

impl TapeFormula {
    pub const ALL: [Self; 4] = [
        Self::Formula456,
        Self::Formula900,
        Self::FormulaGp9,
        Self::Formula250,
    ];

    pub const fn physics(self) -> TapeFormulaPhysics {
        match self {
            Self::Formula456 => TapeFormulaPhysics {
                saturation_magnetization_ms: 1.00,
                domain_density_a: 0.25,
                pinning_k: 0.30,
                reversibility_c: 0.28,
                coupling_alpha: 0.0016,
                nominal_flux_nwb_m: 250.0,
                high_freq_rolloff_hz: 18_500.0,
                noise_floor_dbfs: -74.0,
                head_bump_gain_trim_db: 0.3,
                head_bump_q_trim: 0.0,
                drive_calibration_gain: 1.0,
            },
            Self::Formula900 => TapeFormulaPhysics {
                saturation_magnetization_ms: 1.32,
                domain_density_a: 0.34,
                pinning_k: 0.24,
                reversibility_c: 0.38,
                coupling_alpha: 0.0012,
                nominal_flux_nwb_m: 355.0,
                high_freq_rolloff_hz: 20_000.0,
                noise_floor_dbfs: -78.0,
                head_bump_gain_trim_db: 0.0,
                head_bump_q_trim: 0.1,
                drive_calibration_gain: 0.85,
            },
            Self::FormulaGp9 => TapeFormulaPhysics {
                saturation_magnetization_ms: 1.65,
                domain_density_a: 0.44,
                pinning_k: 0.19,
                reversibility_c: 0.46,
                coupling_alpha: 0.0009,
                nominal_flux_nwb_m: 500.0,
                high_freq_rolloff_hz: 22_000.0,
                noise_floor_dbfs: -82.0,
                head_bump_gain_trim_db: -0.3,
                head_bump_q_trim: 0.15,
                drive_calibration_gain: 0.72,
            },
            Self::Formula250 => TapeFormulaPhysics {
                saturation_magnetization_ms: 0.78,
                domain_density_a: 0.18,
                pinning_k: 0.38,
                reversibility_c: 0.20,
                coupling_alpha: 0.0022,
                nominal_flux_nwb_m: 185.0,
                high_freq_rolloff_hz: 15_500.0,
                noise_floor_dbfs: -68.0,
                head_bump_gain_trim_db: 0.7,
                head_bump_q_trim: -0.1,
                drive_calibration_gain: 1.18,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TapeFormulaPhysics {
    pub saturation_magnetization_ms: f64,
    pub domain_density_a: f64,
    pub pinning_k: f64,
    pub reversibility_c: f64,
    pub coupling_alpha: f64,
    pub nominal_flux_nwb_m: f64,
    pub high_freq_rolloff_hz: f64,
    pub noise_floor_dbfs: f64,
    pub head_bump_gain_trim_db: f64,
    pub head_bump_q_trim: f64,
    pub drive_calibration_gain: f64,
}

#[inline]
pub fn sanitize_f64(value: f64) -> f64 {
    if value.is_finite() {
        flush_denormal(value)
    } else {
        0.0
    }
}

#[inline]
pub fn sanitize_f32(value: f32) -> f64 {
    if value.is_finite() {
        flush_denormal(f64::from(value))
    } else {
        0.0
    }
}

#[inline]
pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        return 1.0;
    }
    10.0_f64.powf(db.clamp(-120.0, 48.0) * 0.05)
}

#[inline]
pub fn linear_to_db(linear: f64) -> f64 {
    let mag = if linear.is_finite() {
        linear.abs()
    } else {
        0.0
    };
    if mag <= 1e-6 {
        -120.0
    } else {
        20.0 * mag.log10()
    }
}

#[inline]
pub fn langevin(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let ax = x.abs();
    if ax < LANGEVIN_TAYLOR_THRESHOLD {
        let x2 = x * x;
        x * (1.0 / 3.0 - x2 / 45.0)
    } else if ax > 20.0 {
        x.signum() - 1.0 / x
    } else {
        1.0 / x.tanh() - 1.0 / x
    }
}

#[inline]
pub fn langevin_derivative(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let ax = x.abs();
    if ax < LANGEVIN_TAYLOR_THRESHOLD {
        let x2 = x * x;
        (1.0 / 3.0 - x2 / 15.0 + (2.0 * x2 * x2) / 189.0).clamp(0.0, 1.0 / 3.0)
    } else if ax > 20.0 {
        (1.0 / (x * x)).clamp(0.0, 1.0 / 3.0)
    } else {
        let inv_x2 = 1.0 / (x * x);
        let sh = x.sinh();
        let inv_sh2 = 1.0 / (sh * sh);
        (inv_x2 - inv_sh2).clamp(0.0, 1.0 / 3.0)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct BiasShelfFilter {
    b0: f64,
    b1: f64,
    a1: f64,
    z1: f64,
}

impl BiasShelfFilter {
    pub fn new(sample_rate_hz: f64, corner_hz: f64, high_gain_db: f64) -> Self {
        let mut filter = Self {
            b0: 1.0,
            b1: 0.0,
            a1: 0.0,
            z1: 0.0,
        };
        filter.update(sample_rate_hz, corner_hz, high_gain_db);
        filter
    }

    pub fn update(&mut self, sample_rate_hz: f64, corner_hz: f64, high_gain_db: f64) {
        let sr = sample_rate_hz.max(8_000.0);
        let fc = corner_hz.clamp(500.0, sr * 0.42);
        let g = db_to_linear(high_gain_db.clamp(-12.0, 12.0));
        let k = (PI * fc / sr).tan();
        let norm = 1.0 / (1.0 + k);
        self.b0 = (g + k) * norm;
        self.b1 = (k - g) * norm;
        self.a1 = (k - 1.0) * norm;
    }

    #[inline]
    pub fn process_sample(&mut self, input: f64) -> f64 {
        let x = sanitize_f64(input);
        let y = self.b0 * x + self.z1;
        self.z1 = flush_denormal(self.b1 * x - self.a1 * y);
        flush_denormal(y)
    }

    pub fn flush_state(&mut self) {
        self.z1 = flush_denormal(self.z1);
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
    }
}

#[derive(Debug, Clone, Copy)]
pub struct JilesAthertonSolver {
    physics: TapeFormulaPhysics,
    bias_trim_db: f64,
    effective_a: f64,
    effective_k: f64,
    m_state: f64,
    h_prev: f64,
    pre_emphasis: BiasShelfFilter,
    de_emphasis: BiasShelfFilter,
    sample_rate_hz: f64,
}

impl JilesAthertonSolver {
    pub fn new(formula: TapeFormula, bias_trim_db: f64, sample_rate_hz: f64) -> Self {
        let sr = sample_rate_hz.max(8_000.0);
        let physics = formula.physics();
        let clamped_bias = sanitize_f64(bias_trim_db).clamp(MIN_BIAS_TRIM_DB, MAX_BIAS_TRIM_DB);
        let pre_gain_db = 2.4 - clamped_bias * 0.45;
        let mut solver = Self {
            physics,
            bias_trim_db: clamped_bias,
            effective_a: physics.domain_density_a,
            effective_k: physics.pinning_k,
            m_state: 0.0,
            h_prev: 0.0,
            pre_emphasis: BiasShelfFilter::new(sr, 4_200.0, pre_gain_db),
            de_emphasis: BiasShelfFilter::new(sr, 4_200.0, -pre_gain_db - clamped_bias * 0.35),
            sample_rate_hz: sr,
        };
        solver.recompute_effective_params();
        solver
    }

    pub fn set_formula(&mut self, formula: TapeFormula) {
        self.physics = formula.physics();
        self.recompute_effective_params();
    }

    pub fn set_bias_trim_db(&mut self, bias_trim_db: f64) {
        let clamped = sanitize_f64(bias_trim_db).clamp(MIN_BIAS_TRIM_DB, MAX_BIAS_TRIM_DB);
        if (clamped - self.bias_trim_db).abs() > 1e-9 {
            self.bias_trim_db = clamped;
            self.recompute_effective_params();
        }
    }

    pub fn physics(&self) -> TapeFormulaPhysics {
        self.physics
    }

    fn recompute_effective_params(&mut self) {
        let bias_factor = 10.0_f64.powf(-self.bias_trim_db * 0.045);
        self.effective_k = (self.physics.pinning_k * bias_factor).clamp(0.05, 1.5);
        self.effective_a =
            (self.physics.domain_density_a * (1.0 + 0.08 * self.bias_trim_db)).clamp(0.08, 1.5);
        let pre_gain_db = 2.4 - self.bias_trim_db * 0.45;
        self.pre_emphasis
            .update(self.sample_rate_hz, 4_200.0, pre_gain_db);
        self.de_emphasis.update(
            self.sample_rate_hz,
            4_200.0,
            -pre_gain_db - self.bias_trim_db * 0.35,
        );
    }

    #[inline]
    fn dm_dh(&self, h: f64, m: f64, delta: f64) -> f64 {
        let ms = self.physics.saturation_magnetization_ms;
        let a = self.effective_a;
        let k = self.effective_k;
        let c = self.physics.reversibility_c;
        let alpha = self.physics.coupling_alpha;

        let h_e = h + alpha * m;
        let x = h_e / a;
        let m_an = ms * langevin(x);
        let dm_an_dhe = (ms / a) * langevin_derivative(x);

        let diff = m_an - m;
        let aligned = delta * diff;
        let sigma = 0.14;
        let soft_pos = 0.5 * (aligned + (aligned * aligned + sigma * sigma).sqrt());
        let denom = (k - alpha * soft_pos).max(0.05);
        let irr_term = (1.0 - c) * soft_pos / denom;

        let num = irr_term + c * dm_an_dhe;
        let denom_total = (1.0 - alpha * num).max(0.18);
        (num / denom_total).clamp(0.0, 6.0)
    }

    #[inline]
    fn rk4_substep(&mut self, h_start: f64, dh: f64) {
        let delta = (dh / 0.08).tanh();
        let m0 = self.m_state;
        let k1 = self.dm_dh(h_start, m0, delta);
        let k2 = self.dm_dh(h_start + 0.5 * dh, m0 + 0.5 * dh * k1, delta);
        let k3 = self.dm_dh(h_start + 0.5 * dh, m0 + 0.5 * dh * k2, delta);
        let k4 = self.dm_dh(h_start + dh, m0 + dh * k3, delta);
        let m_next = m0 + (dh / 6.0) * (k1 + 2.0 * k2 + 2.0 * k3 + k4);

        let limit = self.physics.saturation_magnetization_ms * 1.6;
        let soft_clamped = if m_next.abs() > limit {
            let excess = m_next.abs() - limit;
            m_next.signum() * (limit + 0.25 * limit * (excess / (0.25 * limit)).tanh())
        } else {
            m_next
        };
        self.m_state = sanitize_f64(soft_clamped);
    }

    #[inline]
    pub fn process_raw_field(&mut self, h_target: f64) -> f64 {
        let h_clamped = sanitize_f64(h_target).clamp(-16.0, 16.0);
        let dh_total = h_clamped - self.h_prev;
        if dh_total.abs() > 1e-15 {
            let dh = 0.5 * dh_total;
            self.rk4_substep(self.h_prev, dh);
            self.rk4_substep(self.h_prev + dh, dh);
            self.h_prev = h_clamped;
        }
        let norm_out = self.m_state / self.physics.saturation_magnetization_ms.max(0.1);
        flush_denormal(norm_out)
    }

    #[inline]
    pub fn process_sample(&mut self, input: f64) -> f64 {
        let pre = self.pre_emphasis.process_sample(input);
        let h_in = pre * self.physics.drive_calibration_gain;
        let mag = self.process_raw_field(h_in);
        let linear_gain_comp = 1.0 / self.physics.drive_calibration_gain.max(0.1);
        self.de_emphasis.process_sample(mag * linear_gain_comp)
    }

    pub fn flush_state(&mut self) {
        self.m_state = flush_denormal(self.m_state);
        self.h_prev = flush_denormal(self.h_prev);
        self.pre_emphasis.flush_state();
        self.de_emphasis.flush_state();
    }

    pub fn reset(&mut self) {
        self.m_state = 0.0;
        self.h_prev = 0.0;
        self.pre_emphasis.reset();
        self.de_emphasis.reset();
    }

    pub fn sample_bh_loop(
        formula: TapeFormula,
        bias_trim_db: f64,
        drive_linear: f64,
        out_h: &mut [f32],
        out_b: &mut [f32],
    ) {
        let count = out_h.len().min(out_b.len());
        if count == 0 {
            return;
        }
        let amp = sanitize_f64(drive_linear).clamp(0.1, 8.0);
        let mut probe = Self::new(formula, bias_trim_db, 192_000.0);
        let warmup_steps = count * 2;
        for i in 0..warmup_steps {
            let phase = 2.0 * PI * (i as f64) / (count as f64);
            let _ = probe.process_raw_field(amp * phase.sin());
        }
        for i in 0..count {
            let phase = 2.0 * PI * (i as f64) / (count as f64);
            let h = amp * phase.sin();
            let b = probe.process_raw_field(h);
            out_h[i] = (h / amp) as f32;
            out_b[i] = b as f32;
        }
    }
}
