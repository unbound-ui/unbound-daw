#![cfg_attr(not(test), no_std)]

use core::fmt;

const BOLTZMANN_J_PER_K: f64 = 1.380_649e-23;
const ELEMENTARY_CHARGE_C: f64 = 1.602_176_634e-19;
const KELVIN_OFFSET: f64 = 273.15;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const PI: f64 = core::f64::consts::PI;
const TAU: f64 = core::f64::consts::TAU;
const EXP_SAFE_MIN: f64 = -35.0;
const EXP_SAFE_MAX: f64 = 35.0;
const FIR_TAPS: usize = 31;
const FIR_HALF: usize = FIR_TAPS / 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OversamplingFactor {
    X1,
    X2,
    X4,
    X8,
}

impl OversamplingFactor {
    pub fn as_usize(self) -> usize {
        match self {
            Self::X1 => 1,
            Self::X2 => 2,
            Self::X4 => 4,
            Self::X8 => 8,
        }
    }

    pub fn as_f64(self) -> f64 {
        match self {
            Self::X1 => 1.0,
            Self::X2 => 2.0,
            Self::X4 => 4.0,
            Self::X8 => 8.0,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::X1 => "1倍（无过采样）",
            Self::X2 => "2倍过采样",
            Self::X4 => "4倍过采样",
            Self::X8 => "8倍过采样",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiodeMaterial {
    Silicon,
    Germanium,
    Schottky,
    LedRed,
    Custom,
}

impl DiodeMaterial {
    pub fn default_saturation_current_a(self) -> f64 {
        match self {
            Self::Silicon => 2.52e-9,
            Self::Germanium => 1.0e-5,
            Self::Schottky => 2.0e-6,
            Self::LedRed => 1.0e-18,
            Self::Custom => 2.52e-9,
        }
    }

    pub fn default_ideality(self) -> f64 {
        match self {
            Self::Silicon => 1.752,
            Self::Germanium => 1.25,
            Self::Schottky => 1.05,
            Self::LedRed => 2.0,
            Self::Custom => 1.752,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Silicon => "硅二极管",
            Self::Germanium => "锗二极管",
            Self::Schottky => "肖特基二极管",
            Self::LedRed => "红光发光二极管",
            Self::Custom => "自定义二极管",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DiodeBranchParams {
    pub material: DiodeMaterial,
    pub saturation_current_a: f64,
    pub ideality: f64,
    pub series_count: u8,
    pub temp_offset_c: f64,
}

impl DiodeBranchParams {
    pub fn from_material(material: DiodeMaterial, series_count: u8, temp_offset_c: f64) -> Self {
        Self {
            material,
            saturation_current_a: material.default_saturation_current_a(),
            ideality: material.default_ideality(),
            series_count,
            temp_offset_c,
        }
    }

    pub fn effective_thermal_voltage_v(&self, ambient_temp_c: f64) -> f64 {
        let temp_k = clamp_f64(
            ambient_temp_c + self.temp_offset_c + KELVIN_OFFSET,
            150.0,
            500.0,
        );
        let vt = (BOLTZMANN_J_PER_K * temp_k) / ELEMENTARY_CHARGE_C;
        vt * self.ideality * f64::from(self.series_count)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DiodeClipperConfig {
    pub sample_rate_hz: f64,
    pub oversampling: OversamplingFactor,
    pub ambient_temp_c: f64,
    pub series_resistance_ohm: f64,
    pub shunt_resistance_ohm: f64,
    pub parasitic_capacitance_f: f64,
    pub forward: DiodeBranchParams,
    pub reverse: DiodeBranchParams,
    pub drive_db: f64,
    pub output_trim_db: f64,
    pub dc_bias_v: f64,
    pub dry_wet_mix: f64,
    pub dc_block_enabled: bool,
    pub dc_block_cutoff_hz: f64,
    pub newton_max_iterations: usize,
    pub newton_current_tol_a: f64,
    pub newton_voltage_tol_v: f64,
}

impl Default for DiodeClipperConfig {
    fn default() -> Self {
        Self::default_silicon_asymmetric(48_000.0)
    }
}

impl DiodeClipperConfig {
    pub fn default_silicon_asymmetric(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            oversampling: OversamplingFactor::X4,
            ambient_temp_c: 26.85,
            series_resistance_ohm: 2_200.0,
            shunt_resistance_ohm: 1_000_000.0,
            parasitic_capacitance_f: 2.2e-10,
            forward: DiodeBranchParams::from_material(DiodeMaterial::Silicon, 2, 0.0),
            reverse: DiodeBranchParams::from_material(DiodeMaterial::Silicon, 1, 6.0),
            drive_db: 6.0,
            output_trim_db: 0.0,
            dc_bias_v: 0.0,
            dry_wet_mix: 1.0,
            dc_block_enabled: true,
            dc_block_cutoff_hz: 15.0,
            newton_max_iterations: 16,
            newton_current_tol_a: 1.0e-10,
            newton_voltage_tol_v: 1.0e-9,
        }
    }

    pub fn validate(&self) -> Result<(), DiodeClipperError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < 8_000.0
            || self.sample_rate_hz > 384_000.0
        {
            return Err(DiodeClipperError::InvalidSampleRate);
        }
        if !self.ambient_temp_c.is_finite()
            || self.ambient_temp_c < -40.0
            || self.ambient_temp_c > 125.0
        {
            return Err(DiodeClipperError::InvalidTemperature);
        }
        if !self.series_resistance_ohm.is_finite()
            || self.series_resistance_ohm < 10.0
            || self.series_resistance_ohm > 1.0e7
        {
            return Err(DiodeClipperError::InvalidResistance);
        }
        if !self.shunt_resistance_ohm.is_finite()
            || self.shunt_resistance_ohm < 100.0
            || self.shunt_resistance_ohm > 1.0e9
        {
            return Err(DiodeClipperError::InvalidResistance);
        }
        if !self.parasitic_capacitance_f.is_finite()
            || self.parasitic_capacitance_f < 0.0
            || self.parasitic_capacitance_f > 1.0e-5
        {
            return Err(DiodeClipperError::InvalidCapacitance);
        }
        validate_branch(&self.forward, self.ambient_temp_c)?;
        validate_branch(&self.reverse, self.ambient_temp_c)?;
        if !self.drive_db.is_finite() || self.drive_db < -24.0 || self.drive_db > 48.0 {
            return Err(DiodeClipperError::InvalidGain);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < -36.0
            || self.output_trim_db > 24.0
        {
            return Err(DiodeClipperError::InvalidGain);
        }
        if !self.dc_bias_v.is_finite() || self.dc_bias_v < -2.0 || self.dc_bias_v > 2.0 {
            return Err(DiodeClipperError::InvalidBias);
        }
        if !self.dry_wet_mix.is_finite() || self.dry_wet_mix < 0.0 || self.dry_wet_mix > 1.0 {
            return Err(DiodeClipperError::InvalidMix);
        }
        if !self.dc_block_cutoff_hz.is_finite()
            || self.dc_block_cutoff_hz < 1.0
            || self.dc_block_cutoff_hz > 200.0
        {
            return Err(DiodeClipperError::InvalidCutoff);
        }
        if self.newton_max_iterations == 0 || self.newton_max_iterations > 128 {
            return Err(DiodeClipperError::InvalidSolverParams);
        }
        if !self.newton_current_tol_a.is_finite() || self.newton_current_tol_a <= 0.0 {
            return Err(DiodeClipperError::InvalidSolverParams);
        }
        if !self.newton_voltage_tol_v.is_finite() || self.newton_voltage_tol_v <= 0.0 {
            return Err(DiodeClipperError::InvalidSolverParams);
        }
        Ok(())
    }
}

fn validate_branch(
    branch: &DiodeBranchParams,
    ambient_temp_c: f64,
) -> Result<(), DiodeClipperError> {
    if !branch.saturation_current_a.is_finite()
        || branch.saturation_current_a <= 0.0
        || branch.saturation_current_a > 1.0e-1
    {
        return Err(DiodeClipperError::InvalidSaturationCurrent);
    }
    if !branch.ideality.is_finite() || branch.ideality < 0.5 || branch.ideality > 5.0 {
        return Err(DiodeClipperError::InvalidIdeality);
    }
    if branch.series_count == 0 || branch.series_count > 8 {
        return Err(DiodeClipperError::InvalidDiodeCount);
    }
    let total_c = ambient_temp_c + branch.temp_offset_c;
    if !branch.temp_offset_c.is_finite()
        || !total_c.is_finite()
        || total_c < -80.0
        || total_c > 180.0
    {
        return Err(DiodeClipperError::InvalidTemperature);
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiodeClipperError {
    InvalidSampleRate,
    InvalidTemperature,
    InvalidResistance,
    InvalidCapacitance,
    InvalidSaturationCurrent,
    InvalidIdeality,
    InvalidDiodeCount,
    InvalidGain,
    InvalidBias,
    InvalidMix,
    InvalidCutoff,
    InvalidSolverParams,
}

impl DiodeClipperError {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 至 384000 赫兹之间",
            Self::InvalidTemperature => "温度参数无效，超出二极管安全工作温区",
            Self::InvalidResistance => "电阻参数无效，必须为正且在合理电路范围内",
            Self::InvalidCapacitance => "寄生电容参数无效，必须为非负有限数值",
            Self::InvalidSaturationCurrent => "反向饱和电流无效，必须为正且不超过 0.1 安培",
            Self::InvalidIdeality => "理想因子无效，必须在 0.5 至 5.0 之间",
            Self::InvalidDiodeCount => "串联二极管数量无效，必须在 1 至 8 之间",
            Self::InvalidGain => "增益参数无效，超出允许的分贝范围",
            Self::InvalidBias => "直流偏置电压无效，必须在 -2.0 至 2.0 伏之间",
            Self::InvalidMix => "干湿混合比无效，必须在 0.0 至 1.0 之间",
            Self::InvalidCutoff => "隔直截止频率无效，必须在 1 至 200 赫兹之间",
            Self::InvalidSolverParams => "牛顿-拉夫逊求解器参数无效，请检查迭代上限与容差",
        }
    }
}

impl fmt::Display for DiodeClipperError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

impl core::error::Error for DiodeClipperError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SolverDiagnostics {
    pub last_voltage_v: f64,
    pub last_diode_current_a: f64,
    pub last_residual_a: f64,
    pub last_iterations: usize,
    pub max_iterations_seen: usize,
    pub total_fallback_count: u64,
    pub last_converged: bool,
}

impl Default for SolverDiagnostics {
    fn default() -> Self {
        Self {
            last_voltage_v: 0.0,
            last_diode_current_a: 0.0,
            last_residual_a: 0.0,
            last_iterations: 0,
            max_iterations_seen: 0,
            total_fallback_count: 0,
            last_converged: true,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct FirFilter {
    coeffs: [f64; FIR_TAPS],
    ring: [f64; FIR_TAPS],
    write_pos: usize,
}

impl FirFilter {
    fn lowpass(normalized_cutoff: f64) -> Self {
        let fc = clamp_f64(normalized_cutoff, 0.01, 0.49);
        let mut coeffs = [0.0; FIR_TAPS];
        let mut sum = 0.0;
        let m = (FIR_TAPS - 1) as f64;
        let mut i = 0;
        while i < FIR_TAPS {
            let n = i as f64;
            let x = n - m * 0.5;
            let sinc = if abs_f64(x) < 1.0e-12 {
                2.0 * fc
            } else {
                sin_f64(TAU * fc * x) / (PI * x)
            };
            let w_arg = (TAU * n) / m;
            let blackman = 0.42 - 0.5 * cos_f64(w_arg) + 0.08 * cos_f64(2.0 * w_arg);
            let tap = sinc * blackman;
            coeffs[i] = tap;
            sum += tap;
            i += 1;
        }
        let inv_sum = if abs_f64(sum) > 1.0e-15 {
            1.0 / sum
        } else {
            1.0
        };
        let mut j = 0;
        while j < FIR_TAPS {
            coeffs[j] *= inv_sum;
            j += 1;
        }
        Self {
            coeffs,
            ring: [0.0; FIR_TAPS],
            write_pos: 0,
        }
    }

    fn reset(&mut self) {
        self.ring = [0.0; FIR_TAPS];
        self.write_pos = 0;
    }

    fn process(&mut self, input: f64) -> f64 {
        self.ring[self.write_pos] = input;
        let mut acc = 0.0;
        let mut idx = self.write_pos;
        let mut k = 0;
        while k < FIR_TAPS {
            acc += self.coeffs[k] * self.ring[idx];
            if idx == 0 {
                idx = FIR_TAPS - 1;
            } else {
                idx -= 1;
            }
            k += 1;
        }
        self.write_pos += 1;
        if self.write_pos >= FIR_TAPS {
            self.write_pos = 0;
        }
        acc
    }
}

#[derive(Debug, Clone, Copy)]
struct DcBlocker {
    pole: f64,
    prev_in: f64,
    prev_out: f64,
}

impl DcBlocker {
    fn new(sample_rate_hz: f64, cutoff_hz: f64) -> Self {
        let omega = TAU * clamp_f64(cutoff_hz, 1.0, 200.0) / sample_rate_hz;
        let pole = clamp_f64(exp_f64(-omega), 0.90, 0.9999);
        Self {
            pole,
            prev_in: 0.0,
            prev_out: 0.0,
        }
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    fn process(&mut self, x: f64) -> f64 {
        let y = x - self.prev_in + self.pole * self.prev_out;
        self.prev_in = x;
        self.prev_out = if y.is_finite() { y } else { 0.0 };
        self.prev_out
    }
}

#[derive(Debug, Clone, Copy)]
struct ChannelState {
    vd_prev: f64,
    ic_prev: f64,
    upsampler: FirFilter,
    downsampler: FirFilter,
    dc_blocker: DcBlocker,
    diagnostics: SolverDiagnostics,
}

impl ChannelState {
    fn new(factor: OversamplingFactor, sample_rate_hz: f64, dc_cutoff_hz: f64) -> Self {
        let norm_cutoff = 0.44 / factor.as_f64();
        Self {
            vd_prev: 0.0,
            ic_prev: 0.0,
            upsampler: FirFilter::lowpass(norm_cutoff),
            downsampler: FirFilter::lowpass(norm_cutoff),
            dc_blocker: DcBlocker::new(sample_rate_hz, dc_cutoff_hz),
            diagnostics: SolverDiagnostics::default(),
        }
    }

    fn reset(&mut self) {
        self.vd_prev = 0.0;
        self.ic_prev = 0.0;
        self.upsampler.reset();
        self.downsampler.reset();
        self.dc_blocker.reset();
        self.diagnostics = SolverDiagnostics::default();
    }
}

#[derive(Debug, Clone, Copy)]
struct SolverCoeffs {
    g_s: f64,
    g_p: f64,
    g_c: f64,
    is_pos: f64,
    is_neg: f64,
    inv_ve_pos: f64,
    inv_ve_neg: f64,
    step_limit_v: f64,
    voltage_bound_v: f64,
    drive_lin: f64,
    trim_lin: f64,
    ve_pos: f64,
    ve_neg: f64,
}

impl SolverCoeffs {
    fn from_config(cfg: &DiodeClipperConfig) -> Self {
        let fs_os = cfg.sample_rate_hz * cfg.oversampling.as_f64();
        let ts_os = 1.0 / fs_os;
        let g_s = 1.0 / cfg.series_resistance_ohm;
        let g_p = 1.0 / cfg.shunt_resistance_ohm;
        let g_c = (2.0 * cfg.parasitic_capacitance_f) / ts_os;
        let ve_pos = cfg.forward.effective_thermal_voltage_v(cfg.ambient_temp_c);
        let ve_neg = cfg.reverse.effective_thermal_voltage_v(cfg.ambient_temp_c);
        let max_ve = max_f64(ve_pos, ve_neg);
        Self {
            g_s,
            g_p,
            g_c,
            is_pos: cfg.forward.saturation_current_a,
            is_neg: cfg.reverse.saturation_current_a,
            inv_ve_pos: 1.0 / ve_pos,
            inv_ve_neg: 1.0 / ve_neg,
            step_limit_v: max_ve * 2.5,
            voltage_bound_v: max_ve * EXP_SAFE_MAX,
            drive_lin: db_to_linear(cfg.drive_db),
            trim_lin: db_to_linear(cfg.output_trim_db),
            ve_pos,
            ve_neg,
        }
    }

    fn diode_current_and_conductance(&self, vd: f64) -> (f64, f64) {
        let arg_pos = clamp_f64(vd * self.inv_ve_pos, EXP_SAFE_MIN, EXP_SAFE_MAX);
        let arg_neg = clamp_f64(-vd * self.inv_ve_neg, EXP_SAFE_MIN, EXP_SAFE_MAX);
        let e_pos = exp_f64(arg_pos);
        let e_neg = exp_f64(arg_neg);
        let id = self.is_pos * (e_pos - 1.0) - self.is_neg * (e_neg - 1.0);
        let gd = self.is_pos * self.inv_ve_pos * e_pos + self.is_neg * self.inv_ve_neg * e_neg;
        (id, gd)
    }
}

#[derive(Debug, Clone)]
pub struct ShockleyDiodeClipperDsp {
    config: DiodeClipperConfig,
    coeffs: SolverCoeffs,
    left: ChannelState,
    right: ChannelState,
}

impl ShockleyDiodeClipperDsp {
    pub fn new(config: DiodeClipperConfig) -> Result<Self, DiodeClipperError> {
        config.validate()?;
        let coeffs = SolverCoeffs::from_config(&config);
        let left = ChannelState::new(
            config.oversampling,
            config.sample_rate_hz,
            config.dc_block_cutoff_hz,
        );
        let right = ChannelState::new(
            config.oversampling,
            config.sample_rate_hz,
            config.dc_block_cutoff_hz,
        );
        Ok(Self {
            config,
            coeffs,
            left,
            right,
        })
    }

    pub fn config(&self) -> &DiodeClipperConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: DiodeClipperConfig) -> Result<(), DiodeClipperError> {
        config.validate()?;
        let os_changed = config.oversampling != self.config.oversampling;
        let sr_changed = abs_f64(config.sample_rate_hz - self.config.sample_rate_hz) > 1.0e-6;
        let dc_changed =
            abs_f64(config.dc_block_cutoff_hz - self.config.dc_block_cutoff_hz) > 1.0e-6;
        self.config = config;
        self.coeffs = SolverCoeffs::from_config(&self.config);
        if os_changed {
            let norm_cutoff = 0.44 / self.config.oversampling.as_f64();
            self.left.upsampler = FirFilter::lowpass(norm_cutoff);
            self.left.downsampler = FirFilter::lowpass(norm_cutoff);
            self.right.upsampler = FirFilter::lowpass(norm_cutoff);
            self.right.downsampler = FirFilter::lowpass(norm_cutoff);
        }
        if sr_changed || dc_changed {
            self.left.dc_blocker =
                DcBlocker::new(self.config.sample_rate_hz, self.config.dc_block_cutoff_hz);
            self.right.dc_blocker =
                DcBlocker::new(self.config.sample_rate_hz, self.config.dc_block_cutoff_hz);
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn latency_samples(&self) -> usize {
        if self.config.oversampling == OversamplingFactor::X1 {
            0
        } else {
            let factor = self.config.oversampling.as_usize();
            (FIR_HALF * 2) / factor
        }
    }

    pub fn thermal_voltage_v(&self) -> f64 {
        let temp_k = clamp_f64(self.config.ambient_temp_c + KELVIN_OFFSET, 150.0, 500.0);
        (BOLTZMANN_J_PER_K * temp_k) / ELEMENTARY_CHARGE_C
    }

    pub fn effective_forward_thermal_v(&self) -> f64 {
        self.coeffs.ve_pos
    }

    pub fn effective_reverse_thermal_v(&self) -> f64 {
        self.coeffs.ve_neg
    }

    pub fn diagnostics_left(&self) -> SolverDiagnostics {
        self.left.diagnostics
    }

    pub fn diagnostics_right(&self) -> SolverDiagnostics {
        self.right.diagnostics
    }

    pub fn process_sample(&mut self, input: f32) -> f32 {
        process_channel_sample(&self.config, &self.coeffs, &mut self.left, input)
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let out_l = process_channel_sample(&self.config, &self.coeffs, &mut self.left, left);
        let out_r = process_channel_sample(&self.config, &self.coeffs, &mut self.right, right);
        (out_l, out_r)
    }

    pub fn process_block(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }

    pub fn process_stereo_block(&mut self, left: &mut [f32], right: &mut [f32]) {
        let len = left.len().min(right.len());
        let mut i = 0;
        while i < len {
            let (l, r) = self.process_frame(left[i], right[i]);
            left[i] = l;
            right[i] = r;
            i += 1;
        }
    }
}

fn process_channel_sample(
    cfg: &DiodeClipperConfig,
    coeffs: &SolverCoeffs,
    ch: &mut ChannelState,
    input: f32,
) -> f32 {
    let clean_in = if input.is_finite() {
        f64::from(input)
    } else {
        0.0
    };
    let driven_v = clean_in * coeffs.drive_lin + cfg.dc_bias_v;
    let factor = cfg.oversampling.as_usize();
    let wet_v = if factor == 1 {
        solve_diode_node(cfg, coeffs, ch, driven_v)
    } else {
        let gain_comp = cfg.oversampling.as_f64();
        let mut out = 0.0;
        let mut sub = 0;
        while sub < factor {
            let stuffed = if sub == 0 { driven_v * gain_comp } else { 0.0 };
            let interp_v = ch.upsampler.process(stuffed);
            let clipped_v = solve_diode_node(cfg, coeffs, ch, interp_v);
            let filtered = ch.downsampler.process(clipped_v);
            if sub == 0 {
                out = filtered;
            }
            sub += 1;
        }
        out
    };
    let dc_processed = if cfg.dc_block_enabled {
        ch.dc_blocker.process(wet_v)
    } else {
        wet_v
    };
    let mixed =
        clean_in * (1.0 - cfg.dry_wet_mix) + (dc_processed * coeffs.trim_lin) * cfg.dry_wet_mix;
    if mixed.is_finite() { mixed as f32 } else { 0.0 }
}

fn solve_diode_node(
    cfg: &DiodeClipperConfig,
    coeffs: &SolverCoeffs,
    ch: &mut ChannelState,
    v_src: f64,
) -> f64 {
    let g_lin = coeffs.g_s + coeffs.g_p + coeffs.g_c;
    let i_cap_eq = coeffs.g_c * ch.vd_prev + ch.ic_prev;
    let i_src = coeffs.g_s * v_src + i_cap_eq;
    let mut vd = clamp_f64(ch.vd_prev, -coeffs.voltage_bound_v, coeffs.voltage_bound_v);
    let (id0, _) = coeffs.diode_current_and_conductance(vd);
    let mut f_val = g_lin * vd - i_src + id0;
    let v_lin = i_src / g_lin;
    let v_lin_clamped = clamp_f64(v_lin, -coeffs.voltage_bound_v, coeffs.voltage_bound_v);
    let (id_lin, _) = coeffs.diode_current_and_conductance(v_lin_clamped);
    let f_lin = g_lin * v_lin_clamped - i_src + id_lin;
    if abs_f64(f_lin) < abs_f64(f_val) {
        vd = v_lin_clamped;
        f_val = f_lin;
    }

    let mut converged = abs_f64(f_val) <= cfg.newton_current_tol_a;
    let mut iters = 0;
    let mut last_id = if abs_f64(vd - v_lin_clamped) < 1.0e-18 {
        id_lin
    } else {
        id0
    };

    while !converged && iters < cfg.newton_max_iterations {
        iters += 1;
        let (id_cur, gd_cur) = coeffs.diode_current_and_conductance(vd);
        last_id = id_cur;
        f_val = g_lin * vd - i_src + id_cur;
        if abs_f64(f_val) <= cfg.newton_current_tol_a {
            converged = true;
            break;
        }
        let jac = g_lin + gd_cur;
        if !jac.is_finite() || jac <= 1.0e-18 {
            break;
        }
        let raw_step = -f_val / jac;
        let step = clamp_f64(raw_step, -coeffs.step_limit_v, coeffs.step_limit_v);
        let cur_abs = abs_f64(f_val);
        let mut alpha = 1.0;
        let mut best_v = vd;
        let mut best_f = f_val;
        let mut best_id = id_cur;
        let mut ls = 0;
        while ls < 6 {
            let cand_v = clamp_f64(
                vd + alpha * step,
                -coeffs.voltage_bound_v,
                coeffs.voltage_bound_v,
            );
            let (cand_id, _) = coeffs.diode_current_and_conductance(cand_v);
            let cand_f = g_lin * cand_v - i_src + cand_id;
            if cand_f.is_finite() && abs_f64(cand_f) < cur_abs {
                best_v = cand_v;
                best_f = cand_f;
                best_id = cand_id;
                break;
            }
            alpha *= 0.5;
            ls += 1;
        }
        let delta_v = abs_f64(best_v - vd);
        vd = best_v;
        f_val = best_f;
        last_id = best_id;
        if abs_f64(f_val) <= cfg.newton_current_tol_a || delta_v <= cfg.newton_voltage_tol_v {
            converged = true;
            break;
        }
        if delta_v <= 1.0e-15 {
            break;
        }
    }

    if !vd.is_finite() {
        vd = 0.0;
        converged = false;
    }
    if !converged {
        ch.diagnostics.total_fallback_count = ch.diagnostics.total_fallback_count.saturating_add(1);
    }
    let ic_next = coeffs.g_c * (vd - ch.vd_prev) - ch.ic_prev;
    ch.ic_prev = if ic_next.is_finite() { ic_next } else { 0.0 };
    ch.vd_prev = vd;

    ch.diagnostics.last_voltage_v = vd;
    ch.diagnostics.last_diode_current_a = if last_id.is_finite() { last_id } else { 0.0 };
    ch.diagnostics.last_residual_a = if f_val.is_finite() {
        abs_f64(f_val)
    } else {
        0.0
    };
    ch.diagnostics.last_iterations = iters;
    if iters > ch.diagnostics.max_iterations_seen {
        ch.diagnostics.max_iterations_seen = iters;
    }
    ch.diagnostics.last_converged = converged;
    vd
}

fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if !x.is_finite() {
        return lo;
    }
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn max_f64(a: f64, b: f64) -> f64 {
    if a >= b { a } else { b }
}

fn round_i32(x: f64) -> i32 {
    if x >= 0.0 {
        (x + 0.5) as i32
    } else {
        (x - 0.5) as i32
    }
}

fn exp_f64(x: f64) -> f64 {
    let xc = clamp_f64(x, -700.0, 700.0);
    let k = round_i32(xc / LN_2);
    let r = xc - f64::from(k) * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 12 {
        term *= r / f64::from(n);
        sum += term;
        n += 1;
    }
    let scale_bits = ((i64::from(k) + 1023) as u64) << 52;
    let scale = f64::from_bits(scale_bits);
    sum * scale
}

fn db_to_linear(db: f64) -> f64 {
    exp_f64((db / 20.0) * LN_10)
}

fn wrap_pi(angle: f64) -> f64 {
    let mut a = angle % TAU;
    if a > PI {
        a -= TAU;
    } else if a < -PI {
        a += TAU;
    }
    a
}

fn sin_f64(angle: f64) -> f64 {
    let x = wrap_pi(angle);
    let x2 = x * x;
    let mut term = x;
    let mut sum = x;
    let mut n = 1;
    while n <= 9 {
        let denom = f64::from(2 * n) * f64::from(2 * n + 1);
        term *= -x2 / denom;
        sum += term;
        n += 1;
    }
    sum
}

fn cos_f64(angle: f64) -> f64 {
    sin_f64(angle + PI * 0.5)
}

#[cfg(test)]
mod tests;
