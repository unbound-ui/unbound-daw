use core::error::Error;
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_GAIN_DB: f32 = -24.0;
const MAX_GAIN_DB: f32 = 24.0;
const MIN_THRESHOLD_DB: f32 = -60.0;
const MAX_THRESHOLD_DB: f32 = 0.0;
const MAX_KNEE_WIDTH_DB: f32 = 24.0;
const MIN_RATIO: f32 = 1.0;
const MAX_RATIO: f32 = 30.0;
const MIN_ATTACK_MS: f32 = 0.5;
const MAX_ATTACK_MS: f32 = 100.0;
const MIN_FAST_RELEASE_MS: f32 = 10.0;
const MAX_FAST_RELEASE_MS: f32 = 500.0;
const MIN_SLOW_RELEASE_MS: f32 = 200.0;
const MAX_SLOW_RELEASE_MS: f32 = 8_000.0;
const MIN_MEMORY_DECAY_MS: f32 = 100.0;
const MAX_MEMORY_DECAY_MS: f32 = 10_000.0;
const MAX_SIDECHAIN_HPF_HZ: f32 = 1_000.0;
const FLOOR_LINEAR: f32 = 1.0e-7;
const FLOOR_DB: f32 = -140.0;
const DENORMAL_THRESHOLD: f32 = 1.0e-20;
const LN_2: f32 = 0.693_147_2;
const LN_10: f32 = 2.302_585_1;
const INV_LN_2: f32 = 1.442_695;
const INV_LN_10: f32 = 0.434_294_5;
const TWO_PI: f32 = 6.283_185_5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LevelerMode {
    Compress,
    Limit,
}

impl LevelerMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Compress => "光学压缩",
            Self::Limit => "光学限幅",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TubeStageMode {
    Clean,
    TriodeEven,
    PushPullWarm,
}

impl TubeStageMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Clean => "纯净电子管",
            Self::TriodeEven => "三极管偶次谐波",
            Self::PushPullWarm => "推挽温润染色",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OptoTubeError {
    InvalidSampleRate,
    InvalidPeakReduction,
    InvalidGainDb,
    InvalidThresholdDb,
    InvalidKneeWidthDb,
    InvalidRatio,
    InvalidAttackMs,
    InvalidFastReleaseMs,
    InvalidSlowReleaseMs,
    InvalidMemoryChargeRate,
    InvalidMemoryDecayMs,
    InvalidTubeDrive,
    InvalidEvenHarmonicBias,
    InvalidSidechainHpfHz,
    InvalidMix,
    InvalidStereoLink,
    BufferLengthMismatch,
}

impl OptoTubeError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须是 8000 到 384000 Hz 之间的有限数值",
            Self::InvalidPeakReduction => "峰值衰减量必须是 0.0 到 1.0 之间的有限数值",
            Self::InvalidGainDb => "输出增益必须是 -24.0 到 24.0 dB 之间的有限数值",
            Self::InvalidThresholdDb => "压缩阈值必须是 -60.0 到 0.0 dB 之间的有限数值",
            Self::InvalidKneeWidthDb => "软拐点宽度必须是 0.0 到 24.0 dB 之间的有限数值",
            Self::InvalidRatio => "压缩比率必须是 1.0 到 30.0 之间的有限数值",
            Self::InvalidAttackMs => "启动时间必须是 0.5 到 100.0 ms 之间的有限数值",
            Self::InvalidFastReleaseMs => "快释放时间必须是 10.0 到 500.0 ms 之间的有限数值",
            Self::InvalidSlowReleaseMs => "慢释放时间必须是 200.0 到 8000.0 ms 之间的有限数值",
            Self::InvalidMemoryChargeRate => "光敏记忆累积速率必须是 0.0 到 1.0 之间的有限数值",
            Self::InvalidMemoryDecayMs => {
                "光敏记忆衰减时间必须是 100.0 到 10000.0 ms 之间的有限数值"
            }
            Self::InvalidTubeDrive => "电子管驱动量必须是 0.0 到 1.0 之间的有限数值",
            Self::InvalidEvenHarmonicBias => "偶次谐波偏置量必须是 0.0 到 1.0 之间的有限数值",
            Self::InvalidSidechainHpfHz => {
                "侧链高通截止频率必须大于等于 0 且小于奈奎斯特频率与 1000 Hz"
            }
            Self::InvalidMix => "干湿混合比必须是 0.0 到 1.0 之间的有限数值",
            Self::InvalidStereoLink => "立体声联动度必须是 0.0 到 1.0 之间的有限数值",
            Self::BufferLengthMismatch => "左右声道缓冲区长度不一致",
        }
    }
}

impl fmt::Display for OptoTubeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for OptoTubeError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OptoTubeConfig {
    pub sample_rate_hz: f32,
    pub mode: LevelerMode,
    pub tube_mode: TubeStageMode,
    pub peak_reduction: f32,
    pub threshold_db: f32,
    pub knee_width_db: f32,
    pub ratio: f32,
    pub attack_ms: f32,
    pub fast_release_ms: f32,
    pub slow_release_ms: f32,
    pub memory_charge_rate: f32,
    pub memory_decay_ms: f32,
    pub output_gain_db: f32,
    pub tube_drive: f32,
    pub even_harmonic_bias: f32,
    pub sidechain_hpf_hz: f32,
    pub stereo_link: f32,
    pub mix: f32,
    pub bypass: bool,
}

impl Default for OptoTubeConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            mode: LevelerMode::Compress,
            tube_mode: TubeStageMode::TriodeEven,
            peak_reduction: 0.35,
            threshold_db: -18.0,
            knee_width_db: 6.0,
            ratio: 3.5,
            attack_ms: 10.0,
            fast_release_ms: 60.0,
            slow_release_ms: 1_200.0,
            memory_charge_rate: 0.45,
            memory_decay_ms: 1_800.0,
            output_gain_db: 0.0,
            tube_drive: 0.25,
            even_harmonic_bias: 0.18,
            sidechain_hpf_hz: 90.0,
            stereo_link: 1.0,
            mix: 1.0,
            bypass: false,
        }
    }
}

impl OptoTubeConfig {
    pub fn validate(&self) -> Result<(), OptoTubeError> {
        if !in_range(self.sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ) {
            return Err(OptoTubeError::InvalidSampleRate);
        }
        if !in_range(self.peak_reduction, 0.0, 1.0) {
            return Err(OptoTubeError::InvalidPeakReduction);
        }
        if !in_range(self.output_gain_db, MIN_GAIN_DB, MAX_GAIN_DB) {
            return Err(OptoTubeError::InvalidGainDb);
        }
        if !in_range(self.threshold_db, MIN_THRESHOLD_DB, MAX_THRESHOLD_DB) {
            return Err(OptoTubeError::InvalidThresholdDb);
        }
        if !in_range(self.knee_width_db, 0.0, MAX_KNEE_WIDTH_DB) {
            return Err(OptoTubeError::InvalidKneeWidthDb);
        }
        if !in_range(self.ratio, MIN_RATIO, MAX_RATIO) {
            return Err(OptoTubeError::InvalidRatio);
        }
        if !in_range(self.attack_ms, MIN_ATTACK_MS, MAX_ATTACK_MS) {
            return Err(OptoTubeError::InvalidAttackMs);
        }
        if !in_range(
            self.fast_release_ms,
            MIN_FAST_RELEASE_MS,
            MAX_FAST_RELEASE_MS,
        ) {
            return Err(OptoTubeError::InvalidFastReleaseMs);
        }
        if !in_range(
            self.slow_release_ms,
            MIN_SLOW_RELEASE_MS,
            MAX_SLOW_RELEASE_MS,
        ) {
            return Err(OptoTubeError::InvalidSlowReleaseMs);
        }
        if !in_range(self.memory_charge_rate, 0.0, 1.0) {
            return Err(OptoTubeError::InvalidMemoryChargeRate);
        }
        if !in_range(
            self.memory_decay_ms,
            MIN_MEMORY_DECAY_MS,
            MAX_MEMORY_DECAY_MS,
        ) {
            return Err(OptoTubeError::InvalidMemoryDecayMs);
        }
        if !in_range(self.tube_drive, 0.0, 1.0) {
            return Err(OptoTubeError::InvalidTubeDrive);
        }
        if !in_range(self.even_harmonic_bias, 0.0, 1.0) {
            return Err(OptoTubeError::InvalidEvenHarmonicBias);
        }
        let max_hpf = min_f32(MAX_SIDECHAIN_HPF_HZ, self.sample_rate_hz * 0.45);
        if !in_range(self.sidechain_hpf_hz, 0.0, max_hpf) {
            return Err(OptoTubeError::InvalidSidechainHpfHz);
        }
        if !in_range(self.mix, 0.0, 1.0) {
            return Err(OptoTubeError::InvalidMix);
        }
        if !in_range(self.stereo_link, 0.0, 1.0) {
            return Err(OptoTubeError::InvalidStereoLink);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct OptoTubeTelemetry {
    pub gain_reduction_db: f32,
    pub memory_charge: f32,
    pub fast_envelope_db: f32,
    pub slow_envelope_db: f32,
    pub peak_output_abs: f32,
    pub non_finite_sanitized_count: u64,
}

#[derive(Clone, Copy, Debug)]
struct OnePoleHpf {
    coeff: f32,
    prev_in: f32,
    prev_out: f32,
}

impl OnePoleHpf {
    fn new(cutoff_hz: f32, sample_rate_hz: f32) -> Self {
        let mut hpf = Self {
            coeff: 0.0,
            prev_in: 0.0,
            prev_out: 0.0,
        };
        hpf.set_cutoff(cutoff_hz, sample_rate_hz);
        hpf
    }

    fn set_cutoff(&mut self, cutoff_hz: f32, sample_rate_hz: f32) {
        if cutoff_hz <= 0.0 || sample_rate_hz <= 0.0 {
            self.coeff = 0.0;
        } else {
            let omega = clamp_f32(TWO_PI * cutoff_hz / sample_rate_hz, 0.0, 3.0);
            self.coeff = exp_approx(-omega);
        }
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    fn process(&mut self, input: f32) -> f32 {
        if self.coeff <= 0.0 {
            return input;
        }
        let out = self.coeff * (self.prev_out + input - self.prev_in);
        self.prev_in = flush_denormal(input);
        self.prev_out = flush_denormal(out);
        self.prev_out
    }
}

#[derive(Clone, Copy, Debug)]
struct PhotoCellState {
    fast_gr_db: f32,
    slow_gr_db: f32,
    memory_charge: f32,
}

impl PhotoCellState {
    fn new() -> Self {
        Self {
            fast_gr_db: 0.0,
            slow_gr_db: 0.0,
            memory_charge: 0.0,
        }
    }

    fn reset(&mut self) {
        self.fast_gr_db = 0.0;
        self.slow_gr_db = 0.0;
        self.memory_charge = 0.0;
    }

    fn step(
        &mut self,
        target_gr_db: f32,
        attack_coeff: f32,
        fast_release_coeff: f32,
        slow_release_coeff: f32,
        memory_charge_rate: f32,
        memory_decay_coeff: f32,
    ) -> f32 {
        if target_gr_db > self.fast_gr_db {
            self.fast_gr_db = attack_coeff * self.fast_gr_db + (1.0 - attack_coeff) * target_gr_db;
        } else {
            self.fast_gr_db =
                fast_release_coeff * self.fast_gr_db + (1.0 - fast_release_coeff) * target_gr_db;
        }

        if target_gr_db > self.slow_gr_db {
            let slow_attack = attack_coeff * 0.5 + 0.5;
            self.slow_gr_db = slow_attack * self.slow_gr_db + (1.0 - slow_attack) * target_gr_db;
        } else {
            self.slow_gr_db =
                slow_release_coeff * self.slow_gr_db + (1.0 - slow_release_coeff) * target_gr_db;
        }

        let excitation = clamp_f32(target_gr_db / 18.0, 0.0, 1.0);
        if excitation > self.memory_charge {
            let charge_step = clamp_f32(memory_charge_rate * 0.015, 0.0, 1.0);
            self.memory_charge =
                self.memory_charge + charge_step * (excitation - self.memory_charge);
        } else {
            self.memory_charge =
                memory_decay_coeff * self.memory_charge + (1.0 - memory_decay_coeff) * excitation;
        }

        self.fast_gr_db = flush_denormal(max_f32(self.fast_gr_db, 0.0));
        self.slow_gr_db = flush_denormal(max_f32(self.slow_gr_db, 0.0));
        self.memory_charge = flush_denormal(clamp_f32(self.memory_charge, 0.0, 1.0));

        let slow_weight = clamp_f32(self.memory_charge * 0.75, 0.0, 0.85);
        self.fast_gr_db * (1.0 - slow_weight) + self.slow_gr_db * slow_weight
    }
}

#[derive(Clone, Copy, Debug)]
struct LevelerCoeffs {
    attack: f32,
    fast_release: f32,
    slow_release: f32,
    memory_decay: f32,
    param_smooth: f32,
    output_gain_lin: f32,
}

impl LevelerCoeffs {
    fn from_config(config: &OptoTubeConfig) -> Self {
        Self {
            attack: coeff_from_ms(config.attack_ms, config.sample_rate_hz),
            fast_release: coeff_from_ms(config.fast_release_ms, config.sample_rate_hz),
            slow_release: coeff_from_ms(config.slow_release_ms, config.sample_rate_hz),
            memory_decay: coeff_from_ms(config.memory_decay_ms, config.sample_rate_hz),
            param_smooth: coeff_from_ms(12.0, config.sample_rate_hz),
            output_gain_lin: db_to_linear(config.output_gain_db),
        }
    }
}

#[derive(Clone, Debug)]
pub struct OptoTubeLeveler {
    config: OptoTubeConfig,
    coeffs: LevelerCoeffs,
    cell_l: PhotoCellState,
    cell_r: PhotoCellState,
    sc_hpf_l: OnePoleHpf,
    sc_hpf_r: OnePoleHpf,
    dc_block_l: OnePoleHpf,
    dc_block_r: OnePoleHpf,
    smooth_gain_lin: f32,
    smooth_mix: f32,
    smooth_bypass_wet: f32,
    telemetry: OptoTubeTelemetry,
}

impl OptoTubeLeveler {
    pub fn new(config: OptoTubeConfig) -> Result<Self, OptoTubeError> {
        config.validate()?;
        let coeffs = LevelerCoeffs::from_config(&config);
        let wet_target = if config.bypass { 0.0 } else { 1.0 };
        Ok(Self {
            coeffs,
            cell_l: PhotoCellState::new(),
            cell_r: PhotoCellState::new(),
            sc_hpf_l: OnePoleHpf::new(config.sidechain_hpf_hz, config.sample_rate_hz),
            sc_hpf_r: OnePoleHpf::new(config.sidechain_hpf_hz, config.sample_rate_hz),
            dc_block_l: OnePoleHpf::new(18.0, config.sample_rate_hz),
            dc_block_r: OnePoleHpf::new(18.0, config.sample_rate_hz),
            smooth_gain_lin: coeffs.output_gain_lin,
            smooth_mix: config.mix,
            smooth_bypass_wet: wet_target,
            telemetry: OptoTubeTelemetry::default(),
            config,
        })
    }

    pub fn config(&self) -> OptoTubeConfig {
        self.config
    }

    pub fn telemetry(&self) -> OptoTubeTelemetry {
        self.telemetry
    }

    pub fn reset(&mut self) {
        self.cell_l.reset();
        self.cell_r.reset();
        self.sc_hpf_l.reset();
        self.sc_hpf_r.reset();
        self.dc_block_l.reset();
        self.dc_block_r.reset();
        self.smooth_gain_lin = self.coeffs.output_gain_lin;
        self.smooth_mix = self.config.mix;
        self.smooth_bypass_wet = if self.config.bypass { 0.0 } else { 1.0 };
        self.telemetry = OptoTubeTelemetry::default();
    }

    pub fn update_config(&mut self, config: OptoTubeConfig) -> Result<(), OptoTubeError> {
        config.validate()?;
        self.config = config;
        self.coeffs = LevelerCoeffs::from_config(&config);
        self.sc_hpf_l
            .set_cutoff(config.sidechain_hpf_hz, config.sample_rate_hz);
        self.sc_hpf_r
            .set_cutoff(config.sidechain_hpf_hz, config.sample_rate_hz);
        self.dc_block_l.set_cutoff(18.0, config.sample_rate_hz);
        self.dc_block_r.set_cutoff(18.0, config.sample_rate_hz);
        Ok(())
    }

    pub fn process_stereo_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let dry_l = sanitize_sample(left, &mut self.telemetry.non_finite_sanitized_count);
        let dry_r = sanitize_sample(right, &mut self.telemetry.non_finite_sanitized_count);

        let sc_l = abs_f32(self.sc_hpf_l.process(dry_l));
        let sc_r = abs_f32(self.sc_hpf_r.process(dry_r));
        let peak_max = max_f32(sc_l, sc_r);
        let link = self.config.stereo_link;
        let det_l = sc_l * (1.0 - link) + peak_max * link;
        let det_r = sc_r * (1.0 - link) + peak_max * link;

        let target_gr_l = compute_knee_gr_db(linear_to_db(det_l), &self.config);
        let target_gr_r = compute_knee_gr_db(linear_to_db(det_r), &self.config);

        let gr_l = self.cell_l.step(
            target_gr_l,
            self.coeffs.attack,
            self.coeffs.fast_release,
            self.coeffs.slow_release,
            self.config.memory_charge_rate,
            self.coeffs.memory_decay,
        );
        let gr_r = self.cell_r.step(
            target_gr_r,
            self.coeffs.attack,
            self.coeffs.fast_release,
            self.coeffs.slow_release,
            self.config.memory_charge_rate,
            self.coeffs.memory_decay,
        );

        let gain_l = db_to_linear(-gr_l);
        let gain_r = db_to_linear(-gr_r);

        let smooth_c = self.coeffs.param_smooth;
        self.smooth_gain_lin =
            smooth_c * self.smooth_gain_lin + (1.0 - smooth_c) * self.coeffs.output_gain_lin;
        self.smooth_mix = smooth_c * self.smooth_mix + (1.0 - smooth_c) * self.config.mix;
        let bypass_target = if self.config.bypass { 0.0 } else { 1.0 };
        self.smooth_bypass_wet =
            smooth_c * self.smooth_bypass_wet + (1.0 - smooth_c) * bypass_target;

        let shaped_l = apply_tube_stage(
            dry_l * gain_l,
            self.config.tube_mode,
            self.config.tube_drive,
            self.config.even_harmonic_bias,
            &mut self.dc_block_l,
        ) * self.smooth_gain_lin;
        let shaped_r = apply_tube_stage(
            dry_r * gain_r,
            self.config.tube_mode,
            self.config.tube_drive,
            self.config.even_harmonic_bias,
            &mut self.dc_block_r,
        ) * self.smooth_gain_lin;

        let effective_wet = self.smooth_mix * self.smooth_bypass_wet;
        let out_l = flush_denormal(dry_l * (1.0 - effective_wet) + shaped_l * effective_wet);
        let out_r = flush_denormal(dry_r * (1.0 - effective_wet) + shaped_r * effective_wet);

        let frame_peak = max_f32(abs_f32(out_l), abs_f32(out_r));
        self.telemetry.gain_reduction_db = max_f32(gr_l, gr_r);
        self.telemetry.memory_charge =
            max_f32(self.cell_l.memory_charge, self.cell_r.memory_charge);
        self.telemetry.fast_envelope_db = max_f32(self.cell_l.fast_gr_db, self.cell_r.fast_gr_db);
        self.telemetry.slow_envelope_db = max_f32(self.cell_l.slow_gr_db, self.cell_r.slow_gr_db);
        self.telemetry.peak_output_abs = max_f32(self.telemetry.peak_output_abs, frame_peak);

        (out_l, out_r)
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), OptoTubeError> {
        if left.len() != right.len() {
            return Err(OptoTubeError::BufferLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_stereo_frame(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    pub fn process_mono_block(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            let (out_l, _) = self.process_stereo_frame(*sample, *sample);
            *sample = out_l;
        }
    }
}

pub fn compute_knee_gr_db(level_db: f32, config: &OptoTubeConfig) -> f32 {
    if !level_db.is_finite() || config.peak_reduction <= 0.0 {
        return 0.0;
    }
    let effective_ratio = match config.mode {
        LevelerMode::Compress => 1.0 + (config.ratio - 1.0) * (0.45 + 0.55 * config.peak_reduction),
        LevelerMode::Limit => {
            max_f32(config.ratio * 2.5, 10.0) * (0.65 + 0.35 * config.peak_reduction)
        }
    };
    let slope = 1.0 - 1.0 / max_f32(effective_ratio, 1.0);
    let threshold = config.threshold_db - config.peak_reduction * 18.0;
    let half_knee = config.knee_width_db * 0.5;
    let diff = level_db - threshold;

    let raw_gr = if config.knee_width_db <= 1.0e-4 {
        if diff > 0.0 { diff * slope } else { 0.0 }
    } else if diff <= -half_knee {
        0.0
    } else if diff >= half_knee {
        diff * slope
    } else {
        let u = diff + half_knee;
        slope * u * u / (2.0 * config.knee_width_db)
    };

    max_f32(raw_gr * config.peak_reduction * 1.15, 0.0)
}

fn apply_tube_stage(
    sample: f32,
    tube_mode: TubeStageMode,
    tube_drive: f32,
    even_bias: f32,
    dc_block: &mut OnePoleHpf,
) -> f32 {
    let drive_gain = match tube_mode {
        TubeStageMode::Clean => 1.0 + tube_drive * 0.45,
        TubeStageMode::TriodeEven => 1.0 + tube_drive * 1.65,
        TubeStageMode::PushPullWarm => 1.0 + tube_drive * 1.1,
    };
    let driven = sample * drive_gain;
    let bias_amount = match tube_mode {
        TubeStageMode::Clean => even_bias * 0.12,
        TubeStageMode::TriodeEven => even_bias * 0.42,
        TubeStageMode::PushPullWarm => even_bias * 0.24,
    };
    let asym = driven + bias_amount * driven * driven;
    let sat = tanh_approx(asym);
    let norm = 1.0 / max_f32(drive_gain, 1.0);
    let shaped = match tube_mode {
        TubeStageMode::Clean => sat * (0.35 + 0.65 * norm),
        TubeStageMode::TriodeEven => sat * (0.45 + 0.55 * norm),
        TubeStageMode::PushPullWarm => sat * (0.5 + 0.5 * norm),
    };
    dc_block.process(shaped)
}

fn in_range(value: f32, min_val: f32, max_val: f32) -> bool {
    value.is_finite() && value >= min_val && value <= max_val
}

fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

fn min_f32(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}

fn max_f32(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}

fn clamp_f32(x: f32, low: f32, high: f32) -> f32 {
    min_f32(max_f32(x, low), high)
}

fn sanitize_sample(value: f32, counter: &mut u64) -> f32 {
    if !value.is_finite() {
        *counter = counter.saturating_add(1);
        return 0.0;
    }
    flush_denormal(value)
}

fn flush_denormal(value: f32) -> f32 {
    if abs_f32(value) < DENORMAL_THRESHOLD {
        0.0
    } else {
        value
    }
}

fn coeff_from_ms(time_ms: f32, sample_rate_hz: f32) -> f32 {
    let samples = max_f32(time_ms * 0.001 * sample_rate_hz, 1.0);
    exp_approx(-1.0 / samples)
}

fn exp_approx(x: f32) -> f32 {
    let clamped = clamp_f32(x, -80.0, 20.0);
    let y = clamped * INV_LN_2;
    let k_f = if y >= 0.0 { y + 0.5 } else { y - 0.5 };
    let k = k_f as i32;
    let r = clamped - (k as f32) * LN_2;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r3 * r;
    let poly = 1.0 + r + r2 * 0.5 + r3 * (1.0 / 6.0) + r4 * (1.0 / 24.0);
    let bits = ((k + 127).clamp(1, 254) as u32) << 23;
    let pow2 = f32::from_bits(bits);
    pow2 * poly
}

fn ln_approx(x: f32) -> f32 {
    if x <= 0.0 || !x.is_finite() {
        return -80.0;
    }
    let bits = x.to_bits();
    let exp = ((bits >> 23) & 0xff) as i32 - 127;
    let mant_bits = (bits & 0x007f_ffff) | 0x3f80_0000;
    let m = f32::from_bits(mant_bits);
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let ln_m = 2.0 * t * (1.0 + t2 * (1.0 / 3.0 + t2 * (1.0 / 5.0 + t2 * (1.0 / 7.0))));
    (exp as f32) * LN_2 + ln_m
}

pub fn db_to_linear(db: f32) -> f32 {
    if !db.is_finite() {
        return 0.0;
    }
    exp_approx(db * (LN_10 / 20.0))
}

pub fn linear_to_db(linear: f32) -> f32 {
    let safe = max_f32(abs_f32(linear), FLOOR_LINEAR);
    max_f32(20.0 * ln_approx(safe) * INV_LN_10, FLOOR_DB)
}

pub fn tanh_approx(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    let c = clamp_f32(x, -3.5, 3.5);
    let c2 = c * c;
    c * (27.0 + c2) / (27.0 + 9.0 * c2)
}

#[cfg(test)]
mod tests;
