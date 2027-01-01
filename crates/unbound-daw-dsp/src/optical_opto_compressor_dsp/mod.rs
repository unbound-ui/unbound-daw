use core::error::Error;
use core::fmt;

const PI: f32 = 3.14159265358979323846;
const TAU: f32 = 6.28318530717958647692;
const LN2: f32 = 0.69314718055994530942;
const INV_LN2: f32 = 1.44269504088896340736;
const LN10_OVER_20: f32 = 0.11512925464970228420;
const TWENTY_OVER_LN10: f32 = 8.68588963806503655302;
const BUTTERWORTH_Q: f32 = 0.70710678118654752440;
const DENORMAL_FLOOR: f32 = 1.0e-18;
const MIN_LIN_LEVEL: f32 = 1.0e-6;
const MIN_DB_FLOOR: f32 = -120.0;
const MIN_SAMPLE_RATE: f32 = 8000.0;
const MAX_SAMPLE_RATE: f32 = 384000.0;
const MIN_SC_HPF_HZ: f32 = 20.0;
const MAX_SC_HPF_HZ: f32 = 600.0;
const MAX_PEAK_REDUCTION: f32 = 100.0;
const MAX_KNEE_DB: f32 = 24.0;
const MIN_ATTACK_MS: f32 = 0.5;
const MAX_ATTACK_MS: f32 = 100.0;
const MIN_FAST_RELEASE_MS: f32 = 10.0;
const MAX_FAST_RELEASE_MS: f32 = 500.0;
const MIN_SLOW_RELEASE_MS: f32 = 100.0;
const MAX_SLOW_RELEASE_MS: f32 = 8000.0;
const MIN_MEMORY_CHARGE_MS: f32 = 20.0;
const MAX_MEMORY_CHARGE_MS: f32 = 2000.0;
const MIN_MAKEUP_DB: f32 = -24.0;
const MAX_MAKEUP_DB: f32 = 36.0;
const MAX_OUTPUT_ABS: f32 = 16.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpticalOptoMode {
    Compress,
    Limit,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OpticalOptoError {
    InvalidSampleRate,
    InvalidPeakReduction,
    InvalidThresholdDb,
    InvalidKneeDb,
    InvalidAttackMs,
    InvalidFastReleaseMs,
    InvalidSlowReleaseMs,
    InvalidReleaseOrder,
    InvalidMemoryAmount,
    InvalidMemoryChargeMs,
    InvalidSidechainHpfHz,
    InvalidStereoLink,
    InvalidMakeupGainDb,
    InvalidMix,
    InvalidBlockLength,
    NonFiniteSample,
}

impl OpticalOptoError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须是 8000 至 384000 Hz 之间的有限正数",
            Self::InvalidPeakReduction => "峰值衰减量必须是 0.0 至 100.0 之间的有限数值",
            Self::InvalidThresholdDb => "压缩阈值必须是 -60.0 至 0.0 dB 之间的有限数值",
            Self::InvalidKneeDb => "软拐点宽度必须是 0.0 至 24.0 dB 之间的有限数值",
            Self::InvalidAttackMs => "启动时间必须是 0.5 至 100.0 ms 之间的有限数值",
            Self::InvalidFastReleaseMs => "快释放时间必须是 10.0 至 500.0 ms 之间的有限数值",
            Self::InvalidSlowReleaseMs => "慢释放时间必须是 100.0 至 8000.0 ms 之间的有限数值",
            Self::InvalidReleaseOrder => "慢释放时间必须大于或等于快释放时间",
            Self::InvalidMemoryAmount => "光敏记忆权重必须是 0.0 至 1.0 之间的有限数值",
            Self::InvalidMemoryChargeMs => {
                "光敏记忆充能时间必须是 20.0 至 2000.0 ms 之间的有限数值"
            }
            Self::InvalidSidechainHpfHz => {
                "侧链高通截止频率必须在 20.0 Hz 至 600.0 Hz 且低于奈奎斯特频率的 0.45 倍"
            }
            Self::InvalidStereoLink => "立体声联动比例必须是 0.0 至 1.0 之间的有限数值",
            Self::InvalidMakeupGainDb => "补偿增益必须是 -24.0 至 36.0 dB 之间的有限数值",
            Self::InvalidMix => "干湿混合比例必须是 0.0 至 1.0 之间的有限数值",
            Self::InvalidBlockLength => "立体声处理缓冲区左右声道长度必须一致",
            Self::NonFiniteSample => "检测到非有限输入采样值",
        }
    }
}

impl fmt::Display for OpticalOptoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for OpticalOptoError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OpticalOptoConfig {
    pub sample_rate: f32,
    pub mode: OpticalOptoMode,
    pub peak_reduction: f32,
    pub threshold_db: f32,
    pub knee_db: f32,
    pub attack_ms: f32,
    pub fast_release_ms: f32,
    pub slow_release_ms: f32,
    pub memory_amount: f32,
    pub memory_charge_ms: f32,
    pub sidechain_hpf_enabled: bool,
    pub sidechain_hpf_hz: f32,
    pub stereo_link: f32,
    pub makeup_gain_db: f32,
    pub mix: f32,
    pub bypass: bool,
}

impl Default for OpticalOptoConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48000.0,
            mode: OpticalOptoMode::Compress,
            peak_reduction: 45.0,
            threshold_db: -18.0,
            knee_db: 10.0,
            attack_ms: 10.0,
            fast_release_ms: 60.0,
            slow_release_ms: 1200.0,
            memory_amount: 0.65,
            memory_charge_ms: 250.0,
            sidechain_hpf_enabled: true,
            sidechain_hpf_hz: 110.0,
            stereo_link: 1.0,
            makeup_gain_db: 0.0,
            mix: 1.0,
            bypass: false,
        }
    }
}

impl OpticalOptoConfig {
    pub fn validate(&self) -> Result<(), OpticalOptoError> {
        if !self.sample_rate.is_finite()
            || self.sample_rate < MIN_SAMPLE_RATE
            || self.sample_rate > MAX_SAMPLE_RATE
        {
            return Err(OpticalOptoError::InvalidSampleRate);
        }
        if !self.peak_reduction.is_finite()
            || self.peak_reduction < 0.0
            || self.peak_reduction > MAX_PEAK_REDUCTION
        {
            return Err(OpticalOptoError::InvalidPeakReduction);
        }
        if !self.threshold_db.is_finite() || self.threshold_db < -60.0 || self.threshold_db > 0.0 {
            return Err(OpticalOptoError::InvalidThresholdDb);
        }
        if !self.knee_db.is_finite() || self.knee_db < 0.0 || self.knee_db > MAX_KNEE_DB {
            return Err(OpticalOptoError::InvalidKneeDb);
        }
        if !self.attack_ms.is_finite()
            || self.attack_ms < MIN_ATTACK_MS
            || self.attack_ms > MAX_ATTACK_MS
        {
            return Err(OpticalOptoError::InvalidAttackMs);
        }
        if !self.fast_release_ms.is_finite()
            || self.fast_release_ms < MIN_FAST_RELEASE_MS
            || self.fast_release_ms > MAX_FAST_RELEASE_MS
        {
            return Err(OpticalOptoError::InvalidFastReleaseMs);
        }
        if !self.slow_release_ms.is_finite()
            || self.slow_release_ms < MIN_SLOW_RELEASE_MS
            || self.slow_release_ms > MAX_SLOW_RELEASE_MS
        {
            return Err(OpticalOptoError::InvalidSlowReleaseMs);
        }
        if self.slow_release_ms < self.fast_release_ms {
            return Err(OpticalOptoError::InvalidReleaseOrder);
        }
        if !self.memory_amount.is_finite() || self.memory_amount < 0.0 || self.memory_amount > 1.0 {
            return Err(OpticalOptoError::InvalidMemoryAmount);
        }
        if !self.memory_charge_ms.is_finite()
            || self.memory_charge_ms < MIN_MEMORY_CHARGE_MS
            || self.memory_charge_ms > MAX_MEMORY_CHARGE_MS
        {
            return Err(OpticalOptoError::InvalidMemoryChargeMs);
        }
        let max_nyquist_hpf = self.sample_rate * 0.45;
        if !self.sidechain_hpf_hz.is_finite()
            || self.sidechain_hpf_hz < MIN_SC_HPF_HZ
            || self.sidechain_hpf_hz > MAX_SC_HPF_HZ
            || self.sidechain_hpf_hz >= max_nyquist_hpf
        {
            return Err(OpticalOptoError::InvalidSidechainHpfHz);
        }
        if !self.stereo_link.is_finite() || self.stereo_link < 0.0 || self.stereo_link > 1.0 {
            return Err(OpticalOptoError::InvalidStereoLink);
        }
        if !self.makeup_gain_db.is_finite()
            || self.makeup_gain_db < MIN_MAKEUP_DB
            || self.makeup_gain_db > MAX_MAKEUP_DB
        {
            return Err(OpticalOptoError::InvalidMakeupGainDb);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(OpticalOptoError::InvalidMix);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct OpticalOptoTelemetry {
    pub samples_processed: u64,
    pub denormals_flushed: u64,
    pub non_finite_guarded: u64,
    pub current_gr_db: f32,
    pub peak_gr_db: f32,
    pub memory_charge: f32,
    pub sidechain_peak_db: f32,
}

#[derive(Debug, Clone, Copy)]
struct SidechainHpfCoeffs {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
}

impl SidechainHpfCoeffs {
    fn butterworth_highpass(sample_rate: f32, cutoff_hz: f32) -> Self {
        let omega = TAU * cutoff_hz / sample_rate;
        let (sn, cs) = sin_cos_approx(omega);
        let alpha = sn / (2.0 * BUTTERWORTH_Q);
        let inv_a0 = 1.0 / (1.0 + alpha);
        let one_plus_cs = 1.0 + cs;
        Self {
            b0: (one_plus_cs * 0.5) * inv_a0,
            b1: (-one_plus_cs) * inv_a0,
            b2: (one_plus_cs * 0.5) * inv_a0,
            a1: (-2.0 * cs) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct BiquadState {
    z1: f32,
    z2: f32,
}

impl BiquadState {
    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, input: f32, coeffs: &SidechainHpfCoeffs, denormals: &mut u64) -> f32 {
        let y = coeffs.b0 * input + self.z1;
        let z1_next = coeffs.b1 * input - coeffs.a1 * y + self.z2;
        let z2_next = coeffs.b2 * input - coeffs.a2 * y;
        self.z1 = sanitize_state(z1_next, denormals);
        self.z2 = sanitize_state(z2_next, denormals);
        sanitize_state(y, denormals)
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct OptoCellState {
    fast_gr_db: f32,
    slow_gr_db: f32,
    memory_charge: f32,
    current_gr_db: f32,
}

impl OptoCellState {
    fn reset(&mut self) {
        self.fast_gr_db = 0.0;
        self.slow_gr_db = 0.0;
        self.memory_charge = 0.0;
        self.current_gr_db = 0.0;
    }
}

#[derive(Debug, Clone, Copy)]
pub struct OpticalOptoCompressor {
    config: OpticalOptoConfig,
    hpf_coeffs: SidechainHpfCoeffs,
    hpf_left: BiquadState,
    hpf_right: BiquadState,
    cell_left: OptoCellState,
    cell_right: OptoCellState,
    attack_coeff: f32,
    fast_release_coeff: f32,
    slow_release_coeff: f32,
    memory_charge_coeff: f32,
    makeup_gain_lin: f32,
    telemetry: OpticalOptoTelemetry,
}

impl OpticalOptoCompressor {
    pub fn new(config: OpticalOptoConfig) -> Result<Self, OpticalOptoError> {
        config.validate()?;
        let mut instance = Self {
            config,
            hpf_coeffs: SidechainHpfCoeffs::butterworth_highpass(
                config.sample_rate,
                config.sidechain_hpf_hz,
            ),
            hpf_left: BiquadState::default(),
            hpf_right: BiquadState::default(),
            cell_left: OptoCellState::default(),
            cell_right: OptoCellState::default(),
            attack_coeff: 0.0,
            fast_release_coeff: 0.0,
            slow_release_coeff: 0.0,
            memory_charge_coeff: 0.0,
            makeup_gain_lin: 1.0,
            telemetry: OpticalOptoTelemetry::default(),
        };
        instance.recompute_coeffs();
        Ok(instance)
    }

    pub fn config(&self) -> &OpticalOptoConfig {
        &self.config
    }

    pub fn telemetry(&self) -> OpticalOptoTelemetry {
        self.telemetry
    }

    pub fn update_config(&mut self, config: OpticalOptoConfig) -> Result<(), OpticalOptoError> {
        config.validate()?;
        self.config = config;
        self.recompute_coeffs();
        Ok(())
    }

    pub fn reset(&mut self) {
        self.hpf_left.reset();
        self.hpf_right.reset();
        self.cell_left.reset();
        self.cell_right.reset();
        self.telemetry = OpticalOptoTelemetry::default();
    }

    fn recompute_coeffs(&mut self) {
        self.hpf_coeffs = SidechainHpfCoeffs::butterworth_highpass(
            self.config.sample_rate,
            self.config.sidechain_hpf_hz,
        );
        self.attack_coeff = time_ms_to_coeff(self.config.attack_ms, self.config.sample_rate);
        self.fast_release_coeff =
            time_ms_to_coeff(self.config.fast_release_ms, self.config.sample_rate);
        self.slow_release_coeff =
            time_ms_to_coeff(self.config.slow_release_ms, self.config.sample_rate);
        self.memory_charge_coeff =
            time_ms_to_coeff(self.config.memory_charge_ms, self.config.sample_rate);
        self.makeup_gain_lin = db_to_lin(self.config.makeup_gain_db);
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let dry_l = sanitize_input(
            left,
            &mut self.telemetry.denormals_flushed,
            &mut self.telemetry.non_finite_guarded,
        );
        let dry_r = sanitize_input(
            right,
            &mut self.telemetry.denormals_flushed,
            &mut self.telemetry.non_finite_guarded,
        );

        self.telemetry.samples_processed = self.telemetry.samples_processed.saturating_add(1);

        if self.config.bypass {
            self.telemetry.current_gr_db = 0.0;
            return (dry_l, dry_r);
        }

        let (sc_l, sc_r) = if self.config.sidechain_hpf_enabled {
            let fl = self.hpf_left.process(
                dry_l,
                &self.hpf_coeffs,
                &mut self.telemetry.denormals_flushed,
            );
            let fr = self.hpf_right.process(
                dry_r,
                &self.hpf_coeffs,
                &mut self.telemetry.denormals_flushed,
            );
            (fl, fr)
        } else {
            (dry_l, dry_r)
        };

        let abs_l = sc_l.abs();
        let abs_r = sc_r.abs();
        let linked_abs = abs_l.max(abs_r);
        let det_l = lerp(abs_l, linked_abs, self.config.stereo_link);
        let det_r = lerp(abs_r, linked_abs, self.config.stereo_link);
        let sc_peak_db = lin_to_db(linked_abs);
        self.telemetry.sidechain_peak_db = sc_peak_db;

        let gr_l_db = self.step_opto_cell(det_l, true);
        let gr_r_db = if self.config.stereo_link >= 0.9999 {
            self.cell_right = self.cell_left;
            gr_l_db
        } else {
            self.step_opto_cell(det_r, false)
        };

        let combined_gr_db = gr_l_db.max(gr_r_db);
        self.telemetry.current_gr_db = combined_gr_db;
        if combined_gr_db > self.telemetry.peak_gr_db {
            self.telemetry.peak_gr_db = combined_gr_db;
        }
        self.telemetry.memory_charge = self
            .cell_left
            .memory_charge
            .max(self.cell_right.memory_charge);

        let gain_l = db_to_lin(-gr_l_db) * self.makeup_gain_lin;
        let gain_r = db_to_lin(-gr_r_db) * self.makeup_gain_lin;

        let wet_l = clamp_output(
            dry_l * gain_l,
            &mut self.telemetry.denormals_flushed,
            &mut self.telemetry.non_finite_guarded,
        );
        let wet_r = clamp_output(
            dry_r * gain_r,
            &mut self.telemetry.denormals_flushed,
            &mut self.telemetry.non_finite_guarded,
        );

        let out_l = lerp(dry_l, wet_l, self.config.mix);
        let out_r = lerp(dry_r, wet_r, self.config.mix);
        (
            sanitize_state(out_l, &mut self.telemetry.denormals_flushed),
            sanitize_state(out_r, &mut self.telemetry.denormals_flushed),
        )
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), OpticalOptoError> {
        if left.len() != right.len() {
            return Err(OpticalOptoError::InvalidBlockLength);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_frame(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    pub fn process_frame_checked(
        &mut self,
        left: f32,
        right: f32,
    ) -> Result<(f32, f32), OpticalOptoError> {
        if !left.is_finite() || !right.is_finite() {
            return Err(OpticalOptoError::NonFiniteSample);
        }
        Ok(self.process_frame(left, right))
    }

    pub fn compute_static_gain_reduction_db(&self, input_db: f32) -> f32 {
        let cell_mem = self
            .cell_left
            .memory_charge
            .max(self.cell_right.memory_charge);
        compute_soft_knee_gr_db(input_db, &self.config, cell_mem)
    }

    fn step_opto_cell(&mut self, det_abs: f32, is_left: bool) -> f32 {
        let input_db = lin_to_db(det_abs);
        let cell = if is_left {
            &mut self.cell_left
        } else {
            &mut self.cell_right
        };

        let target_gr_db = compute_soft_knee_gr_db(input_db, &self.config, cell.memory_charge);

        if target_gr_db > cell.fast_gr_db {
            let delta = (target_gr_db - cell.fast_gr_db).clamp(0.0, 48.0);
            let accel = 1.0 + delta * 0.04;
            let eff_attack_coeff =
                time_ms_to_coeff(self.config.attack_ms / accel, self.config.sample_rate);
            cell.fast_gr_db =
                eff_attack_coeff * cell.fast_gr_db + (1.0 - eff_attack_coeff) * target_gr_db;
            cell.slow_gr_db =
                self.attack_coeff * cell.slow_gr_db + (1.0 - self.attack_coeff) * target_gr_db;
        } else {
            let memory_stretch = 1.0 + cell.memory_charge * self.config.memory_amount * 2.5;
            let eff_slow_coeff = time_ms_to_coeff(
                (self.config.slow_release_ms * memory_stretch).min(MAX_SLOW_RELEASE_MS * 3.0),
                self.config.sample_rate,
            );
            let fast_drop_ratio = (cell.fast_gr_db - target_gr_db).clamp(0.0, 36.0) / 36.0;
            let eff_fast_ms = self.config.fast_release_ms * (0.75 + 0.5 * (1.0 - fast_drop_ratio));
            let eff_fast_coeff = time_ms_to_coeff(eff_fast_ms, self.config.sample_rate);

            cell.fast_gr_db =
                eff_fast_coeff * cell.fast_gr_db + (1.0 - eff_fast_coeff) * target_gr_db;
            cell.slow_gr_db =
                eff_slow_coeff * cell.slow_gr_db + (1.0 - eff_slow_coeff) * target_gr_db;
        }

        let norm_drive = (cell.fast_gr_db / 24.0).clamp(0.0, 1.0);
        if norm_drive > cell.memory_charge {
            cell.memory_charge = self.memory_charge_coeff * cell.memory_charge
                + (1.0 - self.memory_charge_coeff) * norm_drive;
        } else {
            cell.memory_charge = self.slow_release_coeff * cell.memory_charge
                + (1.0 - self.slow_release_coeff) * norm_drive;
        }

        let mem_weight =
            (self.config.memory_amount * (0.25 + 0.75 * cell.memory_charge)).clamp(0.0, 0.85);
        let blended = lerp(cell.fast_gr_db, cell.slow_gr_db, mem_weight);
        let final_gr = blended.max(0.0);

        cell.fast_gr_db = sanitize_state(cell.fast_gr_db, &mut self.telemetry.denormals_flushed);
        cell.slow_gr_db = sanitize_state(cell.slow_gr_db, &mut self.telemetry.denormals_flushed);
        cell.memory_charge =
            sanitize_state(cell.memory_charge, &mut self.telemetry.denormals_flushed);
        cell.current_gr_db = sanitize_state(final_gr, &mut self.telemetry.denormals_flushed);
        cell.current_gr_db
    }
}

fn compute_soft_knee_gr_db(input_db: f32, config: &OpticalOptoConfig, memory_charge: f32) -> f32 {
    if !input_db.is_finite() || config.peak_reduction <= 0.0 {
        return 0.0;
    }
    let reduction_norm = (config.peak_reduction / MAX_PEAK_REDUCTION).clamp(0.0, 1.0);
    let effective_threshold = config.threshold_db - reduction_norm * 24.0;
    let base_ratio = match config.mode {
        OpticalOptoMode::Compress => 2.2 + reduction_norm * 2.8,
        OpticalOptoMode::Limit => 8.0 + reduction_norm * 12.0,
    };
    let knee = (config.knee_db * (1.0 + 0.35 * memory_charge * config.memory_amount))
        .clamp(0.0, MAX_KNEE_DB * 1.5);
    let over_db = input_db - effective_threshold;
    let slope = 1.0 - 1.0 / base_ratio;

    if knee <= 1.0e-5 {
        if over_db <= 0.0 {
            0.0
        } else {
            (over_db * slope).max(0.0)
        }
    } else if over_db <= -knee * 0.5 {
        0.0
    } else if over_db >= knee * 0.5 {
        (over_db * slope).max(0.0)
    } else {
        let x = over_db + knee * 0.5;
        let curved = (x * x) / (2.0 * knee);
        (curved * slope).max(0.0)
    }
}

fn sanitize_input(x: f32, denormals: &mut u64, non_finite: &mut u64) -> f32 {
    if !x.is_finite() {
        *non_finite = non_finite.saturating_add(1);
        return 0.0;
    }
    if x != 0.0 && (x.is_subnormal() || x.abs() < DENORMAL_FLOOR) {
        *denormals = denormals.saturating_add(1);
        return 0.0;
    }
    x
}

fn sanitize_state(x: f32, denormals: &mut u64) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    if x != 0.0 && (x.is_subnormal() || x.abs() < DENORMAL_FLOOR) {
        *denormals = denormals.saturating_add(1);
        return 0.0;
    }
    x
}

fn clamp_output(x: f32, denormals: &mut u64, non_finite: &mut u64) -> f32 {
    let clean = sanitize_input(x, denormals, non_finite);
    clean.clamp(-MAX_OUTPUT_ABS, MAX_OUTPUT_ABS)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn time_ms_to_coeff(time_ms: f32, sample_rate: f32) -> f32 {
    let clamped_ms = time_ms.max(0.05);
    let samples = clamped_ms * 0.001 * sample_rate;
    exp_approx(-1.0 / samples)
}

fn db_to_lin(db: f32) -> f32 {
    if !db.is_finite() {
        return 0.0;
    }
    if db <= MIN_DB_FLOOR {
        return 0.0;
    }
    exp_approx((db * LN10_OVER_20).clamp(-80.0, 20.0))
}

fn lin_to_db(lin: f32) -> f32 {
    if !lin.is_finite() || lin <= MIN_LIN_LEVEL {
        return MIN_DB_FLOOR;
    }
    (TWENTY_OVER_LN10 * ln_approx(lin)).max(MIN_DB_FLOOR)
}

fn exp_approx(x: f32) -> f32 {
    let clamped = x.clamp(-87.0, 88.0);
    let scaled = clamped * INV_LN2;
    let k = round_to_i32(scaled);
    let r = clamped - (k as f32) * LN2;
    let r2 = r * r;
    let poly = 1.0
        + r
        + r2 * 0.5
        + r2 * r * (1.0 / 6.0)
        + r2 * r2 * (1.0 / 24.0)
        + r2 * r2 * r * (1.0 / 120.0)
        + r2 * r2 * r2 * (1.0 / 720.0);
    let pow2 = pow2_i32(k);
    poly * pow2
}

fn ln_approx(x: f32) -> f32 {
    if x <= 0.0 || !x.is_finite() {
        return MIN_DB_FLOOR;
    }
    let bits = x.to_bits();
    let mut exp = ((bits >> 23) & 0xff) as i32 - 127;
    let mut mant = f32::from_bits((bits & 0x007f_ffff) | 0x3f80_0000);
    if mant > 1.4142135 {
        mant *= 0.5;
        exp += 1;
    }
    let t = (mant - 1.0) / (mant + 1.0);
    let t2 = t * t;
    let series = t
        * (2.0
            + t2 * (2.0 / 3.0
                + t2 * (2.0 / 5.0 + t2 * (2.0 / 7.0 + t2 * (2.0 / 9.0 + t2 * (2.0 / 11.0))))));
    series + (exp as f32) * LN2
}

fn sin_cos_approx(theta: f32) -> (f32, f32) {
    let mut x = theta;
    let k = round_to_i32(x / TAU);
    x -= (k as f32) * TAU;
    let mut sign_cos = 1.0;
    if x > PI * 0.5 {
        x = PI - x;
        sign_cos = -1.0;
    } else if x < -PI * 0.5 {
        x = -PI - x;
        sign_cos = -1.0;
    }
    let x2 = x * x;
    let sn = x * (1.0 - x2 * (1.0 / 6.0 - x2 * (1.0 / 120.0 - x2 * (1.0 / 5040.0))));
    let cs = sign_cos * (1.0 - x2 * (0.5 - x2 * (1.0 / 24.0 - x2 * (1.0 / 720.0))));
    (sn, cs)
}

fn round_to_i32(x: f32) -> i32 {
    if x >= 0.0 {
        (x + 0.5) as i32
    } else {
        (x - 0.5) as i32
    }
}

fn pow2_i32(k: i32) -> f32 {
    let exp = k.clamp(-126, 127);
    let bits = ((exp + 127) as u32) << 23;
    f32::from_bits(bits)
}
