#![cfg_attr(not(test), no_std)]

use core::fmt;

const LN_2: f64 = 0.693_147_180_559_945_3;
const LN_10: f64 = 2.302_585_092_994_046;
const LOG10_E: f64 = 0.434_294_481_903_251_8;
const PI_F64: f64 = 3.141_592_653_589_793;
const MIN_LINEAR_LEVEL: f64 = 1.0e-12;
const DENORMAL_FLOOR: f64 = 1.0e-20;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MAX_GR_DB: f64 = 36.0;
const DEFAULT_FAST_ATTACK_MS: f64 = 10.0;
const DEFAULT_FAST_RELEASE_MS: f64 = 60.0;
const DEFAULT_SLOW_RELEASE_MS: f64 = 1_200.0;
const DEFAULT_MEMORY_TAU_SEC: f64 = 4.5;
const DEFAULT_EMPHASIS_HZ: f64 = 1_200.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OptoMode {
    Compress,
    Limit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OptoError {
    InvalidSampleRate,
    InvalidPeakReduction,
    InvalidMakeupGainDb,
    InvalidEmphasis,
    InvalidStereoLink,
    InvalidMix,
    InvalidTubeDrive,
    InvalidMemoryAmount,
    InvalidFastAttackMs,
    InvalidFastReleaseMs,
    InvalidSlowReleaseMs,
    InvalidMemoryTauSec,
    InvalidThresholdDb,
    InvalidKneeWidthDb,
    BufferLengthMismatch,
    OddInterleavedLength,
}

impl fmt::Display for OptoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self {
            Self::InvalidSampleRate => "采样率必须是 8000 到 384000 Hz 之间的有限数值",
            Self::InvalidPeakReduction => "峰值衰减量必须是 0 到 100 之间的有限数值",
            Self::InvalidMakeupGainDb => "补偿增益必须是 -24 到 40 dB 之间的有限数值",
            Self::InvalidEmphasis => "高频侧链加重必须是 0 到 100 之间的有限数值",
            Self::InvalidStereoLink => "立体声联动系数必须是 0 到 1 之间的有限数值",
            Self::InvalidMix => "干湿混合比必须是 0 到 1 之间的有限数值",
            Self::InvalidTubeDrive => "电子管驱动度必须是 0 到 1 之间的有限数值",
            Self::InvalidMemoryAmount => "光耦记忆效应强度必须是 0 到 1 之间的有限数值",
            Self::InvalidFastAttackMs => "快启动时间必须是 0.5 到 100 毫秒之间的有限数值",
            Self::InvalidFastReleaseMs => "快释放时间必须是 10 到 500 毫秒之间的有限数值",
            Self::InvalidSlowReleaseMs => "慢释放时间必须是 100 到 10000 毫秒之间的有限数值",
            Self::InvalidMemoryTauSec => "记忆时间常数必须是 0.5 到 30 秒之间的有限数值",
            Self::InvalidThresholdDb => "阈值必须是 -60 到 0 dB 之间的有限数值",
            Self::InvalidKneeWidthDb => "拐点宽度必须是 0.5 到 24 dB 之间的有限数值",
            Self::BufferLengthMismatch => "左右声道缓冲区长度不一致",
            Self::OddInterleavedLength => "交错立体声缓冲区长度必须为偶数",
        };
        f.write_str(msg)
    }
}

impl core::error::Error for OptoError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OptoConfig {
    pub sample_rate_hz: f64,
    pub mode: OptoMode,
    pub peak_reduction: f64,
    pub makeup_gain_db: f64,
    pub emphasis: f64,
    pub stereo_link: f64,
    pub mix: f64,
    pub tube_drive: f64,
    pub memory_amount: f64,
    pub fast_attack_ms: f64,
    pub fast_release_ms: f64,
    pub slow_release_ms: f64,
    pub memory_tau_sec: f64,
    pub threshold_db: f64,
    pub knee_width_db: f64,
    pub bypass: bool,
}

impl Default for OptoConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            mode: OptoMode::Compress,
            peak_reduction: 50.0,
            makeup_gain_db: 0.0,
            emphasis: 35.0,
            stereo_link: 1.0,
            mix: 1.0,
            tube_drive: 0.15,
            memory_amount: 0.75,
            fast_attack_ms: DEFAULT_FAST_ATTACK_MS,
            fast_release_ms: DEFAULT_FAST_RELEASE_MS,
            slow_release_ms: DEFAULT_SLOW_RELEASE_MS,
            memory_tau_sec: DEFAULT_MEMORY_TAU_SEC,
            threshold_db: -18.0,
            knee_width_db: 8.0,
            bypass: false,
        }
    }
}

impl OptoConfig {
    pub fn validate(&self) -> Result<(), OptoError> {
        if !in_range(self.sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ) {
            return Err(OptoError::InvalidSampleRate);
        }
        if !in_range(self.peak_reduction, 0.0, 100.0) {
            return Err(OptoError::InvalidPeakReduction);
        }
        if !in_range(self.makeup_gain_db, -24.0, 40.0) {
            return Err(OptoError::InvalidMakeupGainDb);
        }
        if !in_range(self.emphasis, 0.0, 100.0) {
            return Err(OptoError::InvalidEmphasis);
        }
        if !in_range(self.stereo_link, 0.0, 1.0) {
            return Err(OptoError::InvalidStereoLink);
        }
        if !in_range(self.mix, 0.0, 1.0) {
            return Err(OptoError::InvalidMix);
        }
        if !in_range(self.tube_drive, 0.0, 1.0) {
            return Err(OptoError::InvalidTubeDrive);
        }
        if !in_range(self.memory_amount, 0.0, 1.0) {
            return Err(OptoError::InvalidMemoryAmount);
        }
        if !in_range(self.fast_attack_ms, 0.5, 100.0) {
            return Err(OptoError::InvalidFastAttackMs);
        }
        if !in_range(self.fast_release_ms, 10.0, 500.0) {
            return Err(OptoError::InvalidFastReleaseMs);
        }
        if !in_range(self.slow_release_ms, 100.0, 10_000.0) {
            return Err(OptoError::InvalidSlowReleaseMs);
        }
        if !in_range(self.memory_tau_sec, 0.5, 30.0) {
            return Err(OptoError::InvalidMemoryTauSec);
        }
        if !in_range(self.threshold_db, -60.0, 0.0) {
            return Err(OptoError::InvalidThresholdDb);
        }
        if !in_range(self.knee_width_db, 0.5, 24.0) {
            return Err(OptoError::InvalidKneeWidthDb);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OptoTelemetry {
    pub gain_reduction_db: f64,
    pub left_gain_reduction_db: f64,
    pub right_gain_reduction_db: f64,
    pub fast_cell_state: f64,
    pub slow_cell_state: f64,
    pub memory_charge: f64,
    pub el_drive: f64,
    pub input_peak_db: f64,
    pub output_peak_db: f64,
    pub processed_frames: u64,
}

#[derive(Clone, Copy, Debug)]
struct EmphasisFilterState {
    hp_prev_in: f64,
    hp_prev_out: f64,
    hp_coeff: f64,
}

impl EmphasisFilterState {
    fn new(sample_rate_hz: f64, cutoff_hz: f64) -> Self {
        let rc = 1.0 / (2.0 * PI_F64 * cutoff_hz);
        let dt = 1.0 / sample_rate_hz;
        let hp_coeff = rc / (rc + dt);
        Self {
            hp_prev_in: 0.0,
            hp_prev_out: 0.0,
            hp_coeff,
        }
    }

    fn reset(&mut self) {
        self.hp_prev_in = 0.0;
        self.hp_prev_out = 0.0;
    }

    fn process(&mut self, input: f64, amount_norm: f64) -> f64 {
        let hp = self.hp_coeff * (self.hp_prev_out + input - self.hp_prev_in);
        let clean_hp = flush_denormal(hp);
        self.hp_prev_in = input;
        self.hp_prev_out = clean_hp;
        input + clean_hp * amount_norm * 1.8
    }
}

#[derive(Clone, Copy, Debug)]
struct T4bCellState {
    fast_env: f64,
    slow_env: f64,
    memory_charge: f64,
    el_drive: f64,
    current_gr_db: f64,
}

impl T4bCellState {
    fn new() -> Self {
        Self {
            fast_env: 0.0,
            slow_env: 0.0,
            memory_charge: 0.0,
            el_drive: 0.0,
            current_gr_db: 0.0,
        }
    }

    fn reset(&mut self) {
        self.fast_env = 0.0;
        self.slow_env = 0.0;
        self.memory_charge = 0.0;
        self.el_drive = 0.0;
        self.current_gr_db = 0.0;
    }
}

#[derive(Clone, Copy, Debug)]
pub struct OptoCompressor {
    config: OptoConfig,
    makeup_linear: f64,
    attack_coeff: f64,
    fast_release_coeff: f64,
    slow_release_base_coeff: f64,
    memory_charge_coeff: f64,
    memory_discharge_coeff: f64,
    emphasis_left: EmphasisFilterState,
    emphasis_right: EmphasisFilterState,
    cell_left: T4bCellState,
    cell_right: T4bCellState,
    peak_in_linear: f64,
    peak_out_linear: f64,
    processed_frames: u64,
}

impl OptoCompressor {
    pub fn new(config: OptoConfig) -> Result<Self, OptoError> {
        config.validate()?;
        let makeup_linear = db_to_linear(config.makeup_gain_db);
        let attack_coeff = one_pole_coeff(config.fast_attack_ms * 0.001, config.sample_rate_hz);
        let fast_release_coeff =
            one_pole_coeff(config.fast_release_ms * 0.001, config.sample_rate_hz);
        let slow_release_base_coeff =
            one_pole_coeff(config.slow_release_ms * 0.001, config.sample_rate_hz);
        let memory_charge_coeff =
            one_pole_coeff(config.memory_tau_sec * 0.35, config.sample_rate_hz);
        let memory_discharge_coeff = one_pole_coeff(config.memory_tau_sec, config.sample_rate_hz);
        let emphasis_left = EmphasisFilterState::new(config.sample_rate_hz, DEFAULT_EMPHASIS_HZ);
        let emphasis_right = EmphasisFilterState::new(config.sample_rate_hz, DEFAULT_EMPHASIS_HZ);

        Ok(Self {
            config,
            makeup_linear,
            attack_coeff,
            fast_release_coeff,
            slow_release_base_coeff,
            memory_charge_coeff,
            memory_discharge_coeff,
            emphasis_left,
            emphasis_right,
            cell_left: T4bCellState::new(),
            cell_right: T4bCellState::new(),
            peak_in_linear: 0.0,
            peak_out_linear: 0.0,
            processed_frames: 0,
        })
    }

    pub fn config(&self) -> OptoConfig {
        self.config
    }

    pub fn set_config(&mut self, config: OptoConfig) -> Result<(), OptoError> {
        config.validate()?;
        let sr_changed = abs_f64(config.sample_rate_hz - self.config.sample_rate_hz) > 1.0e-6;
        self.config = config;
        self.makeup_linear = db_to_linear(config.makeup_gain_db);
        self.attack_coeff = one_pole_coeff(config.fast_attack_ms * 0.001, config.sample_rate_hz);
        self.fast_release_coeff =
            one_pole_coeff(config.fast_release_ms * 0.001, config.sample_rate_hz);
        self.slow_release_base_coeff =
            one_pole_coeff(config.slow_release_ms * 0.001, config.sample_rate_hz);
        self.memory_charge_coeff =
            one_pole_coeff(config.memory_tau_sec * 0.35, config.sample_rate_hz);
        self.memory_discharge_coeff = one_pole_coeff(config.memory_tau_sec, config.sample_rate_hz);
        if sr_changed {
            self.emphasis_left =
                EmphasisFilterState::new(config.sample_rate_hz, DEFAULT_EMPHASIS_HZ);
            self.emphasis_right =
                EmphasisFilterState::new(config.sample_rate_hz, DEFAULT_EMPHASIS_HZ);
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        self.emphasis_left.reset();
        self.emphasis_right.reset();
        self.cell_left.reset();
        self.cell_right.reset();
        self.peak_in_linear = 0.0;
        self.peak_out_linear = 0.0;
        self.processed_frames = 0;
    }

    pub fn telemetry(&self) -> OptoTelemetry {
        let max_gr = max_f64(self.cell_left.current_gr_db, self.cell_right.current_gr_db);
        let fast_cell = max_f64(self.cell_left.fast_env, self.cell_right.fast_env);
        let slow_cell = max_f64(self.cell_left.slow_env, self.cell_right.slow_env);
        let memory = max_f64(self.cell_left.memory_charge, self.cell_right.memory_charge);
        let el_drive = max_f64(self.cell_left.el_drive, self.cell_right.el_drive);
        OptoTelemetry {
            gain_reduction_db: max_gr,
            left_gain_reduction_db: self.cell_left.current_gr_db,
            right_gain_reduction_db: self.cell_right.current_gr_db,
            fast_cell_state: fast_cell,
            slow_cell_state: slow_cell,
            memory_charge: memory,
            el_drive,
            input_peak_db: linear_to_db(self.peak_in_linear),
            output_peak_db: linear_to_db(self.peak_out_linear),
            processed_frames: self.processed_frames,
        }
    }

    pub fn process_mono_sample(&mut self, sample: f32) -> f32 {
        let clean = sanitize_sample(sample as f64);
        let in_abs = abs_f64(clean);
        if in_abs > self.peak_in_linear {
            self.peak_in_linear = in_abs;
        }
        self.processed_frames = self.processed_frames.saturating_add(1);
        if self.config.bypass {
            if in_abs > self.peak_out_linear {
                self.peak_out_linear = in_abs;
            }
            return clean as f32;
        }

        let emphasis_norm = self.config.emphasis * 0.01;
        let sc = self.emphasis_left.process(clean, emphasis_norm);
        let target_gr_db = self.compute_target_gr_db(abs_f64(sc));
        let applied_gr_db = Self::step_cell(
            &mut self.cell_left,
            target_gr_db,
            self.attack_coeff,
            self.fast_release_coeff,
            self.slow_release_base_coeff,
            self.memory_charge_coeff,
            self.memory_discharge_coeff,
            self.config.memory_amount,
            self.config.slow_release_ms,
            self.config.sample_rate_hz,
        );
        self.cell_right = self.cell_left;

        let out = self.apply_output_stage(clean, applied_gr_db);
        let out_abs = abs_f64(out);
        if out_abs > self.peak_out_linear {
            self.peak_out_linear = out_abs;
        }
        out as f32
    }

    pub fn process_stereo_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let clean_l = sanitize_sample(left as f64);
        let clean_r = sanitize_sample(right as f64);
        let in_peak = max_f64(abs_f64(clean_l), abs_f64(clean_r));
        if in_peak > self.peak_in_linear {
            self.peak_in_linear = in_peak;
        }
        self.processed_frames = self.processed_frames.saturating_add(1);

        if self.config.bypass {
            if in_peak > self.peak_out_linear {
                self.peak_out_linear = in_peak;
            }
            return (clean_l as f32, clean_r as f32);
        }

        let emphasis_norm = self.config.emphasis * 0.01;
        let sc_l = abs_f64(self.emphasis_left.process(clean_l, emphasis_norm));
        let sc_r = abs_f64(self.emphasis_right.process(clean_r, emphasis_norm));
        let sc_max = max_f64(sc_l, sc_r);
        let link = self.config.stereo_link;
        let det_l = sc_l * (1.0 - link) + sc_max * link;
        let det_r = sc_r * (1.0 - link) + sc_max * link;

        let target_l = self.compute_target_gr_db(det_l);
        let target_r = self.compute_target_gr_db(det_r);

        let gr_l = Self::step_cell(
            &mut self.cell_left,
            target_l,
            self.attack_coeff,
            self.fast_release_coeff,
            self.slow_release_base_coeff,
            self.memory_charge_coeff,
            self.memory_discharge_coeff,
            self.config.memory_amount,
            self.config.slow_release_ms,
            self.config.sample_rate_hz,
        );
        let gr_r = Self::step_cell(
            &mut self.cell_right,
            target_r,
            self.attack_coeff,
            self.fast_release_coeff,
            self.slow_release_base_coeff,
            self.memory_charge_coeff,
            self.memory_discharge_coeff,
            self.config.memory_amount,
            self.config.slow_release_ms,
            self.config.sample_rate_hz,
        );

        let out_l = self.apply_output_stage(clean_l, gr_l);
        let out_r = self.apply_output_stage(clean_r, gr_r);
        let out_peak = max_f64(abs_f64(out_l), abs_f64(out_r));
        if out_peak > self.peak_out_linear {
            self.peak_out_linear = out_peak;
        }
        (out_l as f32, out_r as f32)
    }

    pub fn process_mono_slice(&mut self, samples: &mut [f32]) {
        for sample in samples.iter_mut() {
            *sample = self.process_mono_sample(*sample);
        }
    }

    pub fn process_stereo_slice(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), OptoError> {
        if left.len() != right.len() {
            return Err(OptoError::BufferLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_stereo_frame(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    pub fn process_interleaved_stereo(&mut self, samples: &mut [f32]) -> Result<(), OptoError> {
        if !samples.len().is_multiple_of(2) {
            return Err(OptoError::OddInterleavedLength);
        }
        for frame in samples.chunks_exact_mut(2) {
            let (out_l, out_r) = self.process_stereo_frame(frame[0], frame[1]);
            frame[0] = out_l;
            frame[1] = out_r;
        }
        Ok(())
    }

    fn compute_target_gr_db(&self, detector_abs: f64) -> f64 {
        let reduction_drive_db = (self.config.peak_reduction * 0.01) * 24.0;
        let det_db = linear_to_db(detector_abs) + reduction_drive_db;
        let threshold = self.config.threshold_db;
        let knee = self.config.knee_width_db;
        let ratio = match self.config.mode {
            OptoMode::Compress => 3.5,
            OptoMode::Limit => 12.0,
        };
        let slope = 1.0 - 1.0 / ratio;
        let over = det_db - threshold;

        let raw_gr = if over <= -knee * 0.5 {
            0.0
        } else if over >= knee * 0.5 {
            over * slope
        } else {
            let x = over + knee * 0.5;
            slope * (x * x) / (2.0 * knee)
        };
        clamp_f64(raw_gr, 0.0, MAX_GR_DB)
    }

    #[allow(clippy::too_many_arguments)]
    fn step_cell(
        cell: &mut T4bCellState,
        target_gr_db: f64,
        attack_coeff: f64,
        fast_release_coeff: f64,
        slow_release_base_coeff: f64,
        memory_charge_coeff: f64,
        memory_discharge_coeff: f64,
        memory_amount: f64,
        slow_release_ms: f64,
        sample_rate_hz: f64,
    ) -> f64 {
        let el_norm = clamp_f64(target_gr_db / 18.0, 0.0, 1.5);
        cell.el_drive = flush_denormal(el_norm);

        let target_norm = clamp_f64(target_gr_db / MAX_GR_DB, 0.0, 1.0);
        if target_norm > cell.fast_env {
            let shaped_attack = attack_coeff * (0.65 + 0.7 * el_norm);
            let k = clamp_f64(shaped_attack, 0.0, 1.0);
            cell.fast_env += (target_norm - cell.fast_env) * k;
        } else {
            cell.fast_env += (target_norm - cell.fast_env) * fast_release_coeff;
        }

        if target_norm > cell.memory_charge {
            cell.memory_charge +=
                (target_norm - cell.memory_charge) * memory_charge_coeff * memory_amount;
        } else {
            cell.memory_charge += (target_norm - cell.memory_charge) * memory_discharge_coeff;
        }
        cell.memory_charge = clamp_f64(flush_denormal(cell.memory_charge), 0.0, 1.0);

        let memory_stretch = 1.0 + cell.memory_charge * memory_amount * 4.0;
        let adaptive_slow_coeff = if memory_stretch > 1.000_1 {
            one_pole_coeff(slow_release_ms * 0.001 * memory_stretch, sample_rate_hz)
        } else {
            slow_release_base_coeff
        };

        if target_norm > cell.slow_env {
            let slow_attack = clamp_f64(attack_coeff * 0.35, 0.0, 1.0);
            cell.slow_env += (target_norm - cell.slow_env) * slow_attack;
        } else {
            cell.slow_env += (target_norm - cell.slow_env) * adaptive_slow_coeff;
        }

        cell.fast_env = clamp_f64(flush_denormal(cell.fast_env), 0.0, 1.0);
        cell.slow_env = clamp_f64(flush_denormal(cell.slow_env), 0.0, 1.0);

        let slow_weight = clamp_f64(0.25 + 0.55 * cell.memory_charge * memory_amount, 0.0, 0.8);
        let blended = cell.fast_env * (1.0 - slow_weight) + cell.slow_env * slow_weight;
        let gr_db = clamp_f64(blended * MAX_GR_DB, 0.0, MAX_GR_DB);
        cell.current_gr_db = gr_db;
        gr_db
    }

    fn apply_output_stage(&self, dry: f64, gr_db: f64) -> f64 {
        let comp_gain = db_to_linear(-gr_db);
        let mut wet = dry * comp_gain * self.makeup_linear;
        let drive = self.config.tube_drive;
        if drive > 1.0e-5 {
            let gain = 1.0 + drive * 2.5;
            let asym = wet * gain + drive * 0.08 * wet * wet;
            wet = tanh_approx(asym) / tanh_approx(gain);
        }
        let mix = self.config.mix;
        sanitize_sample(dry * (1.0 - mix) + wet * mix)
    }
}

fn in_range(value: f64, min_val: f64, max_val: f64) -> bool {
    value.is_finite() && value >= min_val && value <= max_val
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn max_f64(a: f64, b: f64) -> f64 {
    if a >= b { a } else { b }
}

fn clamp_f64(x: f64, min_val: f64, max_val: f64) -> f64 {
    if x < min_val {
        min_val
    } else if x > max_val {
        max_val
    } else {
        x
    }
}

fn flush_denormal(x: f64) -> f64 {
    if abs_f64(x) < DENORMAL_FLOOR { 0.0 } else { x }
}

fn sanitize_sample(x: f64) -> f64 {
    if x.is_finite() {
        clamp_f64(flush_denormal(x), -16.0, 16.0)
    } else {
        0.0
    }
}

fn one_pole_coeff(time_sec: f64, sample_rate_hz: f64) -> f64 {
    let denom = max_f64(time_sec * sample_rate_hz, 1.0);
    clamp_f64(1.0 - exp_approx(-1.0 / denom), 0.0, 1.0)
}

fn exp_approx(x: f64) -> f64 {
    if x <= -700.0 {
        return 0.0;
    }
    if x >= 700.0 {
        return f64::from_bits(0x7fe0_0000_0000_0000);
    }
    let k_f = x / LN_2;
    let k = if k_f >= 0.0 {
        (k_f + 0.5) as i64
    } else {
        (k_f - 0.5) as i64
    };
    let r = x - (k as f64) * LN_2;
    let r2 = r * r;
    let p = 1.0
        + r
        + r2 * (0.5 + r * (1.0 / 6.0 + r * (1.0 / 24.0 + r * (1.0 / 120.0 + r * (1.0 / 720.0)))));
    let exp_bits = ((k + 1023) as u64) << 52;
    p * f64::from_bits(exp_bits)
}

fn ln_approx(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return -700.0;
    }
    let bits = x.to_bits();
    let exp_raw = ((bits >> 52) & 0x7ff) as i64 - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let mut m = f64::from_bits(mant_bits);
    let mut k = exp_raw;
    if m > 1.414_213_562_373_095_1 {
        m *= 0.5;
        k += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let series = t
        * (1.0
            + t2 * (1.0 / 3.0
                + t2 * (1.0 / 5.0
                    + t2 * (1.0 / 7.0
                        + t2 * (1.0 / 9.0 + t2 * (1.0 / 11.0 + t2 * (1.0 / 13.0)))))));
    (k as f64) * LN_2 + 2.0 * series
}

fn db_to_linear(db: f64) -> f64 {
    exp_approx(db * (LN_10 / 20.0))
}

fn linear_to_db(linear: f64) -> f64 {
    let clamped = max_f64(linear, MIN_LINEAR_LEVEL);
    20.0 * ln_approx(clamped) * LOG10_E
}

fn tanh_approx(x: f64) -> f64 {
    if x > 10.0 {
        1.0
    } else if x < -10.0 {
        -1.0
    } else {
        let e2x = exp_approx(2.0 * x);
        (e2x - 1.0) / (e2x + 1.0)
    }
}

#[cfg(test)]
mod tests;
