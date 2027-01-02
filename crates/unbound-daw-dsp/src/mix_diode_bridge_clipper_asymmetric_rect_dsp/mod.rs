#![cfg_attr(not(test), no_std)]

use core::fmt;

const PI_F64: f64 = core::f64::consts::PI;
const LN_2_F64: f64 = core::f64::consts::LN_2;
const LN_10_F64: f64 = core::f64::consts::LN_10;
const ADAA_EPS: f64 = 1.0e-5;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_DRIVE_DB: f64 = -12.0;
const MAX_DRIVE_DB: f64 = 36.0;
const MIN_OUTPUT_DB: f64 = -24.0;
const MAX_OUTPUT_DB: f64 = 12.0;
const MIN_THRESHOLD_V: f64 = 0.05;
const MAX_THRESHOLD_V: f64 = 2.0;
const MIN_KNEE_HARDNESS: f64 = 0.25;
const MAX_KNEE_HARDNESS: f64 = 4.0;
const MIN_BIAS: f64 = -0.8;
const MAX_BIAS: f64 = 0.8;
const MIN_DC_BLOCK_HZ: f64 = 5.0;
const MAX_DC_BLOCK_HZ: f64 = 120.0;
const MIN_RECT_BLEND: f64 = 0.0;
const MAX_RECT_BLEND: f64 = 1.0;
const MIN_MIX: f64 = 0.0;
const MAX_MIX: f64 = 1.0;
const MIN_SMOOTH_MS: f64 = 0.5;
const MAX_SMOOTH_MS: f64 = 200.0;
const SOFT_ABS_EPS: f64 = 0.02;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BridgeTopology {
    FullWaveSilicon,
    GermaniumSoft,
    SchottkyFast,
    LedHard,
    AsymmetricHybrid,
}

impl BridgeTopology {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FullWaveSilicon => "全波硅二极管桥",
            Self::GermaniumSoft => "锗管柔膝桥",
            Self::SchottkyFast => "肖特基高速桥",
            Self::LedHard => "发光二极管硬削波",
            Self::AsymmetricHybrid => "非对称硅锗混合桥",
        }
    }

    pub fn default_thresholds(self) -> (f64, f64) {
        match self {
            Self::FullWaveSilicon => (0.68, 0.62),
            Self::GermaniumSoft => (0.36, 0.28),
            Self::SchottkyFast => (0.48, 0.44),
            Self::LedHard => (1.15, 0.95),
            Self::AsymmetricHybrid => (0.72, 0.34),
        }
    }

    pub fn default_knee_hardness(self) -> f64 {
        match self {
            Self::FullWaveSilicon => 1.2,
            Self::GermaniumSoft => 0.75,
            Self::SchottkyFast => 1.65,
            Self::LedHard => 2.4,
            Self::AsymmetricHybrid => 1.35,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BridgeRectMode {
    AsymmetricClip,
    HalfWaveBlend,
    FullWaveDoubler,
}

impl BridgeRectMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AsymmetricClip => "非对称削波",
            Self::HalfWaveBlend => "半波整流混合",
            Self::FullWaveDoubler => "全波整流倍频",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OversampleFactor {
    X1,
    X2,
    X4,
}

impl OversampleFactor {
    pub fn as_usize(self) -> usize {
        match self {
            Self::X1 => 1,
            Self::X2 => 2,
            Self::X4 => 4,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::X1 => "一倍采样",
            Self::X2 => "二倍过采样",
            Self::X4 => "四倍过采样",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiodeBridgePreset {
    WarmSiliconBus,
    GermaniumMojo,
    SchottkyTransient,
    LedHardClip,
    AsymmetricRectifier,
}

impl DiodeBridgePreset {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::WarmSiliconBus => "温暖硅桥总线",
            Self::GermaniumMojo => "锗管染色饱和",
            Self::SchottkyTransient => "肖特基瞬态控制",
            Self::LedHardClip => "发光管硬削波",
            Self::AsymmetricRectifier => "非对称整流激励",
        }
    }

    pub fn config(self) -> DiodeBridgeConfig {
        let mut cfg = DiodeBridgeConfig::default();
        match self {
            Self::WarmSiliconBus => {
                cfg.topology = BridgeTopology::FullWaveSilicon;
                cfg.rect_mode = BridgeRectMode::AsymmetricClip;
                cfg.drive_db = 4.5;
                cfg.pos_threshold_v = 0.72;
                cfg.neg_threshold_v = 0.64;
                cfg.knee_hardness = 1.15;
                cfg.asymmetry_bias = 0.06;
                cfg.rect_blend = 0.0;
                cfg.mix = 0.75;
                cfg.output_db = -1.5;
                cfg.oversample = OversampleFactor::X2;
            }
            Self::GermaniumMojo => {
                cfg.topology = BridgeTopology::GermaniumSoft;
                cfg.rect_mode = BridgeRectMode::HalfWaveBlend;
                cfg.drive_db = 8.0;
                cfg.pos_threshold_v = 0.38;
                cfg.neg_threshold_v = 0.28;
                cfg.knee_hardness = 0.75;
                cfg.asymmetry_bias = 0.14;
                cfg.rect_blend = 0.18;
                cfg.mix = 0.65;
                cfg.output_db = -2.0;
                cfg.oversample = OversampleFactor::X4;
            }
            Self::SchottkyTransient => {
                cfg.topology = BridgeTopology::SchottkyFast;
                cfg.rect_mode = BridgeRectMode::AsymmetricClip;
                cfg.drive_db = 6.0;
                cfg.pos_threshold_v = 0.50;
                cfg.neg_threshold_v = 0.45;
                cfg.knee_hardness = 1.75;
                cfg.asymmetry_bias = 0.03;
                cfg.rect_blend = 0.0;
                cfg.mix = 1.0;
                cfg.output_db = -1.0;
                cfg.oversample = OversampleFactor::X4;
            }
            Self::LedHardClip => {
                cfg.topology = BridgeTopology::LedHard;
                cfg.rect_mode = BridgeRectMode::AsymmetricClip;
                cfg.drive_db = 12.0;
                cfg.pos_threshold_v = 1.15;
                cfg.neg_threshold_v = 0.92;
                cfg.knee_hardness = 2.5;
                cfg.asymmetry_bias = -0.05;
                cfg.rect_blend = 0.0;
                cfg.mix = 1.0;
                cfg.output_db = -3.0;
                cfg.oversample = OversampleFactor::X4;
            }
            Self::AsymmetricRectifier => {
                cfg.topology = BridgeTopology::AsymmetricHybrid;
                cfg.rect_mode = BridgeRectMode::FullWaveDoubler;
                cfg.drive_db = 9.0;
                cfg.pos_threshold_v = 0.74;
                cfg.neg_threshold_v = 0.32;
                cfg.knee_hardness = 1.4;
                cfg.asymmetry_bias = 0.18;
                cfg.rect_blend = 0.32;
                cfg.mix = 0.45;
                cfg.output_db = -2.5;
                cfg.oversample = OversampleFactor::X4;
            }
        }
        cfg
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DiodeBridgeConfig {
    pub topology: BridgeTopology,
    pub rect_mode: BridgeRectMode,
    pub oversample: OversampleFactor,
    pub drive_db: f64,
    pub output_db: f64,
    pub pos_threshold_v: f64,
    pub neg_threshold_v: f64,
    pub knee_hardness: f64,
    pub asymmetry_bias: f64,
    pub rect_blend: f64,
    pub dc_block_hz: f64,
    pub mix: f64,
    pub smoothing_ms: f64,
    pub auto_gain: bool,
    pub dc_block_enabled: bool,
    pub bypassed: bool,
}

impl Default for DiodeBridgeConfig {
    fn default() -> Self {
        let topology = BridgeTopology::FullWaveSilicon;
        let (pos_threshold_v, neg_threshold_v) = topology.default_thresholds();
        Self {
            topology,
            rect_mode: BridgeRectMode::AsymmetricClip,
            oversample: OversampleFactor::X2,
            drive_db: 0.0,
            output_db: 0.0,
            pos_threshold_v,
            neg_threshold_v,
            knee_hardness: topology.default_knee_hardness(),
            asymmetry_bias: 0.0,
            rect_blend: 0.0,
            dc_block_hz: 20.0,
            mix: 1.0,
            smoothing_ms: 8.0,
            auto_gain: false,
            dc_block_enabled: true,
            bypassed: false,
        }
    }
}

impl DiodeBridgeConfig {
    pub fn validate(&self) -> Result<(), DiodeBridgeError> {
        check_range(
            self.drive_db,
            MIN_DRIVE_DB,
            MAX_DRIVE_DB,
            DiodeBridgeError::InvalidDriveDb,
        )?;
        check_range(
            self.output_db,
            MIN_OUTPUT_DB,
            MAX_OUTPUT_DB,
            DiodeBridgeError::InvalidOutputDb,
        )?;
        check_range(
            self.pos_threshold_v,
            MIN_THRESHOLD_V,
            MAX_THRESHOLD_V,
            DiodeBridgeError::InvalidPositiveThreshold,
        )?;
        check_range(
            self.neg_threshold_v,
            MIN_THRESHOLD_V,
            MAX_THRESHOLD_V,
            DiodeBridgeError::InvalidNegativeThreshold,
        )?;
        check_range(
            self.knee_hardness,
            MIN_KNEE_HARDNESS,
            MAX_KNEE_HARDNESS,
            DiodeBridgeError::InvalidKneeHardness,
        )?;
        check_range(
            self.asymmetry_bias,
            MIN_BIAS,
            MAX_BIAS,
            DiodeBridgeError::InvalidAsymmetryBias,
        )?;
        check_range(
            self.rect_blend,
            MIN_RECT_BLEND,
            MAX_RECT_BLEND,
            DiodeBridgeError::InvalidRectBlend,
        )?;
        check_range(
            self.dc_block_hz,
            MIN_DC_BLOCK_HZ,
            MAX_DC_BLOCK_HZ,
            DiodeBridgeError::InvalidDcBlockHz,
        )?;
        check_range(self.mix, MIN_MIX, MAX_MIX, DiodeBridgeError::InvalidMix)?;
        check_range(
            self.smoothing_ms,
            MIN_SMOOTH_MS,
            MAX_SMOOTH_MS,
            DiodeBridgeError::InvalidSmoothingMs,
        )?;
        Ok(())
    }

    pub fn asymmetry_ratio(&self) -> f64 {
        if self.neg_threshold_v <= 0.0 {
            1.0
        } else {
            self.pos_threshold_v / self.neg_threshold_v
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiodeBridgeError {
    InvalidSampleRate,
    InvalidDriveDb,
    InvalidOutputDb,
    InvalidPositiveThreshold,
    InvalidNegativeThreshold,
    InvalidKneeHardness,
    InvalidAsymmetryBias,
    InvalidRectBlend,
    InvalidDcBlockHz,
    InvalidMix,
    InvalidSmoothingMs,
    BufferLengthMismatch,
}

impl DiodeBridgeError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效：必须位于 8000 Hz 至 384000 Hz 的有限范围内",
            Self::InvalidDriveDb => "输入驱动增益无效：必须位于 -12.0 dB 至 36.0 dB 之间",
            Self::InvalidOutputDb => "输出补偿增益无效：必须位于 -24.0 dB 至 12.0 dB 之间",
            Self::InvalidPositiveThreshold => "正半周导通阈值无效：必须位于 0.05 V 至 2.0 V 之间",
            Self::InvalidNegativeThreshold => "负半周导通阈值无效：必须位于 0.05 V 至 2.0 V 之间",
            Self::InvalidKneeHardness => "二极管膝点硬度无效：必须位于 0.25 至 4.0 之间",
            Self::InvalidAsymmetryBias => "非对称偏置电压无效：必须位于 -0.8 至 0.8 之间",
            Self::InvalidRectBlend => "整流混合比例无效：必须位于 0.0 至 1.0 之间",
            Self::InvalidDcBlockHz => "直流阻断截止频率无效：必须位于 5.0 Hz 至 120.0 Hz 之间",
            Self::InvalidMix => "干湿混合比例无效：必须位于 0.0 至 1.0 之间",
            Self::InvalidSmoothingMs => "参数平滑时间无效：必须位于 0.5 ms 至 200.0 ms 之间",
            Self::BufferLengthMismatch => "声道缓冲区长度不一致：无法执行立体声块处理",
        }
    }
}

impl fmt::Display for DiodeBridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DiodeBridgeTelemetry {
    pub input_peak: f64,
    pub output_peak: f64,
    pub pos_conduction_ratio: f64,
    pub neg_conduction_ratio: f64,
    pub dc_offset_estimate: f64,
    pub effective_gain_db: f64,
    pub sanitized_samples: u64,
    pub processed_frames: u64,
}

#[derive(Clone, Copy, Debug)]
struct DcBlocker {
    prev_in: f64,
    prev_out: f64,
    coeff: f64,
}

impl DcBlocker {
    fn new(sample_rate_hz: f64, cutoff_hz: f64) -> Self {
        let mut s = Self {
            prev_in: 0.0,
            prev_out: 0.0,
            coeff: 0.995,
        };
        s.update(sample_rate_hz, cutoff_hz);
        s
    }

    fn update(&mut self, sample_rate_hz: f64, cutoff_hz: f64) {
        let omega = 2.0 * PI_F64 * cutoff_hz / sample_rate_hz;
        self.coeff = exp_f64(-omega).clamp(0.5, 0.9999);
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let out = input - self.prev_in + self.coeff * self.prev_out;
        self.prev_in = input;
        self.prev_out = sanitize_or_zero(out);
        self.prev_out
    }
}

#[derive(Clone, Copy, Debug)]
struct OnePoleLowpass {
    state: f64,
    alpha: f64,
}

impl OnePoleLowpass {
    fn new(sample_rate_hz: f64, cutoff_hz: f64) -> Self {
        let mut f = Self {
            state: 0.0,
            alpha: 0.5,
        };
        f.update(sample_rate_hz, cutoff_hz);
        f
    }

    fn update(&mut self, sample_rate_hz: f64, cutoff_hz: f64) {
        let omega = 2.0 * PI_F64 * cutoff_hz / sample_rate_hz;
        self.alpha = (1.0 - exp_f64(-omega)).clamp(0.01, 1.0);
    }

    fn reset(&mut self) {
        self.state = 0.0;
    }

    fn process(&mut self, input: f64) -> f64 {
        self.state += self.alpha * (input - self.state);
        self.state = sanitize_or_zero(self.state);
        self.state
    }
}

#[derive(Clone, Copy, Debug)]
struct ChannelState {
    prev_driven: f64,
    prev_raw_in: f64,
    dc_blocker: DcBlocker,
    aa_stage_1: OnePoleLowpass,
    aa_stage_2: OnePoleLowpass,
    dc_probe: f64,
}

impl ChannelState {
    fn new(sample_rate_hz: f64, config: &DiodeBridgeConfig) -> Self {
        let sub_rate = sample_rate_hz * config.oversample.as_usize() as f64;
        let aa_cutoff = sample_rate_hz * 0.42;
        Self {
            prev_driven: 0.0,
            prev_raw_in: 0.0,
            dc_blocker: DcBlocker::new(sample_rate_hz, config.dc_block_hz),
            aa_stage_1: OnePoleLowpass::new(sub_rate, aa_cutoff),
            aa_stage_2: OnePoleLowpass::new(sub_rate, aa_cutoff),
            dc_probe: 0.0,
        }
    }

    fn update_filters(&mut self, sample_rate_hz: f64, config: &DiodeBridgeConfig) {
        let sub_rate = sample_rate_hz * config.oversample.as_usize() as f64;
        let aa_cutoff = sample_rate_hz * 0.42;
        self.dc_blocker.update(sample_rate_hz, config.dc_block_hz);
        self.aa_stage_1.update(sub_rate, aa_cutoff);
        self.aa_stage_2.update(sub_rate, aa_cutoff);
    }

    fn reset(&mut self) {
        self.prev_driven = 0.0;
        self.prev_raw_in = 0.0;
        self.dc_blocker.reset();
        self.aa_stage_1.reset();
        self.aa_stage_2.reset();
        self.dc_probe = 0.0;
    }
}

#[derive(Clone, Copy, Debug)]
struct ParamSmoother {
    current: f64,
    target: f64,
    alpha: f64,
}

impl ParamSmoother {
    fn new(initial: f64, sample_rate_hz: f64, smooth_ms: f64) -> Self {
        let mut s = Self {
            current: initial,
            target: initial,
            alpha: 1.0,
        };
        s.set_time_ms(sample_rate_hz, smooth_ms);
        s
    }

    fn set_time_ms(&mut self, sample_rate_hz: f64, smooth_ms: f64) {
        let tau = (smooth_ms * 0.001).max(0.0005);
        self.alpha = (1.0 - exp_f64(-1.0 / (tau * sample_rate_hz))).clamp(1.0e-5, 1.0);
    }

    fn set_target(&mut self, target: f64) {
        self.target = target;
    }

    fn snap(&mut self, value: f64) {
        self.current = value;
        self.target = value;
    }

    fn next(&mut self) -> f64 {
        self.current += self.alpha * (self.target - self.current);
        self.current
    }
}

#[derive(Clone, Debug)]
pub struct DiodeBridgeClipperDsp {
    sample_rate_hz: f64,
    config: DiodeBridgeConfig,
    left: ChannelState,
    right: ChannelState,
    drive_lin: ParamSmoother,
    output_lin: ParamSmoother,
    bias_smooth: ParamSmoother,
    mix_smooth: ParamSmoother,
    rect_smooth: ParamSmoother,
    telemetry: DiodeBridgeTelemetry,
    pos_cond_accum: f64,
    neg_cond_accum: f64,
    sample_counter: u64,
}

impl DiodeBridgeClipperDsp {
    pub fn new(sample_rate_hz: f64, config: DiodeBridgeConfig) -> Result<Self, DiodeBridgeError> {
        check_range(
            sample_rate_hz,
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
            DiodeBridgeError::InvalidSampleRate,
        )?;
        config.validate()?;
        let drive_target = db_to_lin(config.drive_db);
        let output_target = compute_effective_output_lin(&config);
        Ok(Self {
            sample_rate_hz,
            config,
            left: ChannelState::new(sample_rate_hz, &config),
            right: ChannelState::new(sample_rate_hz, &config),
            drive_lin: ParamSmoother::new(drive_target, sample_rate_hz, config.smoothing_ms),
            output_lin: ParamSmoother::new(output_target, sample_rate_hz, config.smoothing_ms),
            bias_smooth: ParamSmoother::new(
                config.asymmetry_bias,
                sample_rate_hz,
                config.smoothing_ms,
            ),
            mix_smooth: ParamSmoother::new(config.mix, sample_rate_hz, config.smoothing_ms),
            rect_smooth: ParamSmoother::new(config.rect_blend, sample_rate_hz, config.smoothing_ms),
            telemetry: DiodeBridgeTelemetry::default(),
            pos_cond_accum: 0.0,
            neg_cond_accum: 0.0,
            sample_counter: 0,
        })
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn config(&self) -> &DiodeBridgeConfig {
        &self.config
    }

    pub fn telemetry(&self) -> DiodeBridgeTelemetry {
        self.telemetry
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f64) -> Result<(), DiodeBridgeError> {
        check_range(
            sample_rate_hz,
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
            DiodeBridgeError::InvalidSampleRate,
        )?;
        self.sample_rate_hz = sample_rate_hz;
        self.left.update_filters(sample_rate_hz, &self.config);
        self.right.update_filters(sample_rate_hz, &self.config);
        self.drive_lin
            .set_time_ms(sample_rate_hz, self.config.smoothing_ms);
        self.output_lin
            .set_time_ms(sample_rate_hz, self.config.smoothing_ms);
        self.bias_smooth
            .set_time_ms(sample_rate_hz, self.config.smoothing_ms);
        self.mix_smooth
            .set_time_ms(sample_rate_hz, self.config.smoothing_ms);
        self.rect_smooth
            .set_time_ms(sample_rate_hz, self.config.smoothing_ms);
        Ok(())
    }

    pub fn set_config(&mut self, config: DiodeBridgeConfig) -> Result<(), DiodeBridgeError> {
        config.validate()?;
        self.config = config;
        self.left.update_filters(self.sample_rate_hz, &self.config);
        self.right.update_filters(self.sample_rate_hz, &self.config);
        self.drive_lin
            .set_time_ms(self.sample_rate_hz, self.config.smoothing_ms);
        self.output_lin
            .set_time_ms(self.sample_rate_hz, self.config.smoothing_ms);
        self.bias_smooth
            .set_time_ms(self.sample_rate_hz, self.config.smoothing_ms);
        self.mix_smooth
            .set_time_ms(self.sample_rate_hz, self.config.smoothing_ms);
        self.rect_smooth
            .set_time_ms(self.sample_rate_hz, self.config.smoothing_ms);
        self.drive_lin.set_target(db_to_lin(self.config.drive_db));
        self.output_lin
            .set_target(compute_effective_output_lin(&self.config));
        self.bias_smooth.set_target(self.config.asymmetry_bias);
        self.mix_smooth.set_target(self.config.mix);
        self.rect_smooth.set_target(self.config.rect_blend);
        Ok(())
    }

    pub fn apply_preset(&mut self, preset: DiodeBridgePreset) -> Result<(), DiodeBridgeError> {
        self.set_config(preset.config())
    }

    pub fn snap_parameters(&mut self) {
        self.drive_lin.snap(db_to_lin(self.config.drive_db));
        self.output_lin
            .snap(compute_effective_output_lin(&self.config));
        self.bias_smooth.snap(self.config.asymmetry_bias);
        self.mix_smooth.snap(self.config.mix);
        self.rect_smooth.snap(self.config.rect_blend);
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        self.snap_parameters();
        self.telemetry = DiodeBridgeTelemetry::default();
        self.pos_cond_accum = 0.0;
        self.neg_cond_accum = 0.0;
        self.sample_counter = 0;
    }

    pub fn reset_telemetry(&mut self) {
        self.telemetry = DiodeBridgeTelemetry::default();
        self.pos_cond_accum = 0.0;
        self.neg_cond_accum = 0.0;
        self.sample_counter = 0;
    }

    pub fn process_mono_sample(&mut self, input: f64) -> f64 {
        let drive = self.drive_lin.next();
        let output_gain = self.output_lin.next();
        let bias = self.bias_smooth.next();
        let mix = self.mix_smooth.next();
        let rect_blend = self.rect_smooth.next();
        let (clean_in, was_bad) = sanitize_flag(input);
        if was_bad {
            self.telemetry.sanitized_samples = self.telemetry.sanitized_samples.saturating_add(1);
        }
        let abs_in = clean_in.abs();
        if abs_in > self.telemetry.input_peak {
            self.telemetry.input_peak = abs_in;
        }
        let out = if self.config.bypassed {
            self.left.prev_raw_in = clean_in;
            clean_in
        } else {
            let (wet, pos_hit, neg_hit, dc_val) = process_channel_sample(
                &mut self.left,
                clean_in,
                drive,
                bias,
                rect_blend,
                &self.config,
            );
            let dry_wet = clean_in + mix * (wet - clean_in);
            let scaled = sanitize_or_zero(dry_wet * output_gain);
            self.pos_cond_accum += pos_hit;
            self.neg_cond_accum += neg_hit;
            self.telemetry.dc_offset_estimate = dc_val;
            scaled
        };
        let abs_out = out.abs();
        if abs_out > self.telemetry.output_peak {
            self.telemetry.output_peak = abs_out;
        }
        self.sample_counter = self.sample_counter.saturating_add(1);
        self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);
        self.telemetry.pos_conduction_ratio = self.pos_cond_accum / self.sample_counter as f64;
        self.telemetry.neg_conduction_ratio = self.neg_cond_accum / self.sample_counter as f64;
        self.telemetry.effective_gain_db = lin_to_db(output_gain);
        out
    }

    pub fn process_stereo_sample(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        let drive = self.drive_lin.next();
        let output_gain = self.output_lin.next();
        let bias = self.bias_smooth.next();
        let mix = self.mix_smooth.next();
        let rect_blend = self.rect_smooth.next();
        let (clean_l, bad_l) = sanitize_flag(in_l);
        let (clean_r, bad_r) = sanitize_flag(in_r);
        if bad_l {
            self.telemetry.sanitized_samples = self.telemetry.sanitized_samples.saturating_add(1);
        }
        if bad_r {
            self.telemetry.sanitized_samples = self.telemetry.sanitized_samples.saturating_add(1);
        }
        let in_peak = max_f64(clean_l.abs(), clean_r.abs());
        if in_peak > self.telemetry.input_peak {
            self.telemetry.input_peak = in_peak;
        }
        let (out_l, out_r) = if self.config.bypassed {
            self.left.prev_raw_in = clean_l;
            self.right.prev_raw_in = clean_r;
            (clean_l, clean_r)
        } else {
            let (wet_l, pos_l, neg_l, dc_l) = process_channel_sample(
                &mut self.left,
                clean_l,
                drive,
                bias,
                rect_blend,
                &self.config,
            );
            let (wet_r, pos_r, neg_r, dc_r) = process_channel_sample(
                &mut self.right,
                clean_r,
                drive,
                bias,
                rect_blend,
                &self.config,
            );
            self.pos_cond_accum += 0.5 * (pos_l + pos_r);
            self.neg_cond_accum += 0.5 * (neg_l + neg_r);
            self.telemetry.dc_offset_estimate = 0.5 * (dc_l + dc_r);
            let mixed_l = clean_l + mix * (wet_l - clean_l);
            let mixed_r = clean_r + mix * (wet_r - clean_r);
            (
                sanitize_or_zero(mixed_l * output_gain),
                sanitize_or_zero(mixed_r * output_gain),
            )
        };
        let out_peak = max_f64(out_l.abs(), out_r.abs());
        if out_peak > self.telemetry.output_peak {
            self.telemetry.output_peak = out_peak;
        }
        self.sample_counter = self.sample_counter.saturating_add(1);
        self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);
        self.telemetry.pos_conduction_ratio = self.pos_cond_accum / self.sample_counter as f64;
        self.telemetry.neg_conduction_ratio = self.neg_cond_accum / self.sample_counter as f64;
        self.telemetry.effective_gain_db = lin_to_db(output_gain);
        (out_l, out_r)
    }

    pub fn process_mono_block(&mut self, samples: &mut [f32]) {
        for s in samples.iter_mut() {
            let y = self.process_mono_sample(f64::from(*s));
            *s = sanitize_or_zero(y) as f32;
        }
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), DiodeBridgeError> {
        if left.len() != right.len() {
            return Err(DiodeBridgeError::BufferLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (yl, yr) = self.process_stereo_sample(f64::from(*l), f64::from(*r));
            *l = sanitize_or_zero(yl) as f32;
            *r = sanitize_or_zero(yr) as f32;
        }
        Ok(())
    }

    pub fn static_transfer(&self, input: f64) -> f64 {
        let drive = db_to_lin(self.config.drive_db);
        let output_gain = compute_effective_output_lin(&self.config);
        let driven = sanitize_or_zero(input) * drive + self.config.asymmetry_bias;
        let shaped = apply_rect_mode(
            evaluate_diode_bridge(driven, &self.config),
            self.config.rect_mode,
            self.config.rect_blend,
        );
        let mixed = input + self.config.mix * (shaped - input);
        sanitize_or_zero(mixed * output_gain)
    }
}

fn process_channel_sample(
    state: &mut ChannelState,
    raw_in: f64,
    drive: f64,
    bias: f64,
    rect_blend: f64,
    config: &DiodeBridgeConfig,
) -> (f64, f64, f64, f64) {
    let os = config.oversample.as_usize();
    let inv_os = 1.0 / os as f64;
    let mut last_out = 0.0;
    let mut pos_hit = 0.0;
    let mut neg_hit = 0.0;
    let mut i = 1usize;
    while i <= os {
        let frac = i as f64 * inv_os;
        let interp = state.prev_raw_in + frac * (raw_in - state.prev_raw_in);
        let driven = interp * drive + bias;
        let shaped_adaa = adaa1_diode_bridge(driven, state.prev_driven, config);
        state.prev_driven = driven;
        if driven >= config.pos_threshold_v {
            pos_hit = 1.0;
        }
        if driven <= -config.neg_threshold_v {
            neg_hit = 1.0;
        }
        let rectified = apply_rect_mode(shaped_adaa, config.rect_mode, rect_blend);
        if os > 1 {
            let s1 = state.aa_stage_1.process(rectified);
            last_out = state.aa_stage_2.process(s1);
        } else {
            last_out = rectified;
        }
        i += 1;
    }
    state.prev_raw_in = raw_in;
    state.dc_probe += 0.005 * (last_out - state.dc_probe);
    let final_out = if config.dc_block_enabled {
        state.dc_blocker.process(last_out)
    } else {
        last_out
    };
    (
        sanitize_or_zero(final_out),
        pos_hit,
        neg_hit,
        state.dc_probe,
    )
}

fn evaluate_diode_bridge(u: f64, config: &DiodeBridgeConfig) -> f64 {
    let k = config.knee_hardness;
    if u >= 0.0 {
        let vp = config.pos_threshold_v / k;
        vp * k * tanh_f64(u / vp)
    } else {
        let vn = config.neg_threshold_v / k;
        vn * k * tanh_f64(u / vn)
    }
}

fn antiderivative_diode_bridge(u: f64, config: &DiodeBridgeConfig) -> f64 {
    let k = config.knee_hardness;
    if u >= 0.0 {
        let vp = config.pos_threshold_v / k;
        vp * vp * k * log_cosh_f64(u / vp)
    } else {
        let vn = config.neg_threshold_v / k;
        vn * vn * k * log_cosh_f64(u / vn)
    }
}

fn adaa1_diode_bridge(u: f64, u_prev: f64, config: &DiodeBridgeConfig) -> f64 {
    let diff = u - u_prev;
    if diff.abs() < ADAA_EPS {
        evaluate_diode_bridge(0.5 * (u + u_prev), config)
    } else {
        let f_now = antiderivative_diode_bridge(u, config);
        let f_prev = antiderivative_diode_bridge(u_prev, config);
        sanitize_or_zero((f_now - f_prev) / diff)
    }
}

fn apply_rect_mode(clipped: f64, mode: BridgeRectMode, blend: f64) -> f64 {
    let b = blend.clamp(0.0, 1.0);
    if b <= 0.0 {
        return clipped;
    }
    match mode {
        BridgeRectMode::AsymmetricClip => clipped,
        BridgeRectMode::HalfWaveBlend => {
            let half_wave = 0.5 * (clipped + soft_abs_f64(clipped));
            clipped + b * (half_wave - clipped)
        }
        BridgeRectMode::FullWaveDoubler => {
            let full_wave = soft_abs_f64(clipped);
            clipped + b * (full_wave - clipped)
        }
    }
}

fn compute_effective_output_lin(config: &DiodeBridgeConfig) -> f64 {
    let base_out = db_to_lin(config.output_db);
    if !config.auto_gain {
        return base_out;
    }
    let avg_thresh = 0.5 * (config.pos_threshold_v + config.neg_threshold_v);
    let drive_comp = 1.0 / (1.0 + 0.12 * config.drive_db.max(0.0));
    let thresh_comp = (0.7 / avg_thresh.max(0.1)).clamp(0.5, 2.0);
    base_out * (drive_comp * thresh_comp).clamp(0.25, 2.5)
}

fn soft_abs_f64(x: f64) -> f64 {
    sqrt_f64(x * x + SOFT_ABS_EPS * SOFT_ABS_EPS) - SOFT_ABS_EPS
}

fn check_range(
    value: f64,
    min_val: f64,
    max_val: f64,
    err: DiodeBridgeError,
) -> Result<(), DiodeBridgeError> {
    if !value.is_finite() || value < min_val || value > max_val {
        Err(err)
    } else {
        Ok(())
    }
}

fn sanitize_flag(x: f64) -> (f64, bool) {
    if x.is_finite() {
        (x, false)
    } else {
        (0.0, true)
    }
}

fn sanitize_or_zero(x: f64) -> f64 {
    if x.is_finite() { x } else { 0.0 }
}

fn max_f64(a: f64, b: f64) -> f64 {
    if a >= b { a } else { b }
}

fn exp_f64(x: f64) -> f64 {
    let clamped = x.clamp(-700.0, 700.0);
    let scaled = clamped / LN_2_F64;
    let k = floor_i64(scaled + 0.5);
    let r = clamped - (k as f64) * LN_2_F64;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 12 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    ldexp_f64(sum, k)
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -700.0;
    }
    let bits = x.to_bits();
    let exp_raw = ((bits >> 52) & 0x7ff) as i64;
    let k = exp_raw - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let m = f64::from_bits(mant_bits);
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut p = t;
    let mut sum = t;
    let mut d = 3;
    while d <= 17 {
        p *= t2;
        sum += p / (d as f64);
        d += 2;
    }
    2.0 * sum + (k as f64) * LN_2_F64
}

fn tanh_f64(x: f64) -> f64 {
    if x >= 18.0 {
        return 1.0;
    }
    if x <= -18.0 {
        return -1.0;
    }
    if x >= 0.0 {
        let e = exp_f64(-2.0 * x);
        (1.0 - e) / (1.0 + e)
    } else {
        let e = exp_f64(2.0 * x);
        (e - 1.0) / (e + 1.0)
    }
}

fn log_cosh_f64(x: f64) -> f64 {
    let ax = x.abs();
    ax + ln_f64(1.0 + exp_f64(-2.0 * ax)) - LN_2_F64
}

fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let exp_raw = ((bits >> 52) & 0x7ff) as i64 - 1023;
    let half_exp = exp_raw / 2;
    let mut y = ldexp_f64(1.0, half_exp);
    let mut i = 0;
    while i < 8 {
        y = 0.5 * (y + x / y);
        i += 1;
    }
    y
}

fn db_to_lin(db: f64) -> f64 {
    exp_f64((db / 20.0) * LN_10_F64)
}

fn lin_to_db(lin: f64) -> f64 {
    if !lin.is_finite() || lin <= 1.0e-12 {
        return -240.0;
    }
    20.0 * ln_f64(lin) / LN_10_F64
}

fn floor_i64(x: f64) -> i64 {
    let t = x as i64;
    if (t as f64) > x { t - 1 } else { t }
}

fn ldexp_f64(mut x: f64, exp: i64) -> f64 {
    let mut e = exp;
    while e >= 64 {
        x *= 18446744073709551616.0;
        e -= 64;
    }
    while e <= -64 {
        x *= 5.421010862427522e-20;
        e += 64;
    }
    if e > 0 {
        let mut factor = 1u64 << (e as u32);
        if e == 63 {
            factor = 1u64 << 63;
        }
        x *= factor as f64;
    } else if e < 0 {
        let factor = 1u64 << ((-e) as u32);
        x /= factor as f64;
    }
    x
}

#[cfg(test)]
mod tests;
