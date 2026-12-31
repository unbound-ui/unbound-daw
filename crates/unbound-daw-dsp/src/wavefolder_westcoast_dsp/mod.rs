use core::error::Error;
use core::f32::consts::{FRAC_PI_2, LN_2, PI, TAU};
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 192_000.0;
const MIN_DRIVE_DB: f32 = -24.0;
const MAX_DRIVE_DB: f32 = 36.0;
const MIN_FOLD_AMOUNT: f32 = 0.0;
const MAX_FOLD_AMOUNT: f32 = 12.0;
const MIN_STAGES: u8 = 1;
const MAX_STAGES: u8 = 8;
const MIN_BIAS: f32 = -1.0;
const MAX_BIAS: f32 = 1.0;
const MIN_STEREO_OFFSET: f32 = -0.5;
const MAX_STEREO_OFFSET: f32 = 0.5;
const MIN_OUTPUT_TRIM_DB: f32 = -36.0;
const MAX_OUTPUT_TRIM_DB: f32 = 24.0;
const MIN_POST_LPF_HZ: f32 = 200.0;
const MIN_DC_BLOCK_HZ: f32 = 5.0;
const MAX_DC_BLOCK_HZ: f32 = 200.0;
const MIN_SMOOTHING_MS: f32 = 0.0;
const MAX_SMOOTHING_MS: f32 = 200.0;
const DENORMAL_THRESHOLD: f32 = 1.0e-20;
const INV_LN_2: f32 = 1.4426950408889634;
const LN_10: f32 = 2.302585092994046;
const INV_LN_10: f32 = 0.4342944819032518;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WavefolderError {
    InvalidSampleRate,
    InvalidDriveDb,
    InvalidFoldAmount,
    InvalidStages,
    InvalidSymmetryBias,
    InvalidStereoOffset,
    InvalidMix,
    InvalidOutputTrimDb,
    InvalidPostLowpassHz,
    InvalidDcBlockHz,
    InvalidSmoothingMs,
    InvalidStereoBufferLength,
    InvalidInterleavedBufferLength,
}

impl WavefolderError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限值且位于 8000 Hz 至 192000 Hz 之间",
            Self::InvalidDriveDb => "驱动增益必须为有限值且位于 -24 dB 至 +36 dB 之间",
            Self::InvalidFoldAmount => "折叠强度必须为有限值且位于 0.0 至 12.0 之间",
            Self::InvalidStages => "折叠级数必须位于 1 至 8 之间",
            Self::InvalidSymmetryBias => "对称偏置必须为有限值且位于 -1.0 至 1.0 之间",
            Self::InvalidStereoOffset => "立体声偏置差值必须为有限值且位于 -0.5 至 0.5 之间",
            Self::InvalidMix => "干湿混合比必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidOutputTrimDb => "输出微调增益必须为有限值且位于 -36 dB 至 +24 dB 之间",
            Self::InvalidPostLowpassHz => {
                "后置低通截止频率必须为有限值且位于 200 Hz 至奈奎斯特频率之间"
            }
            Self::InvalidDcBlockHz => "直流阻断截止频率必须为有限值且位于 5 Hz 至 200 Hz 之间",
            Self::InvalidSmoothingMs => "参数平滑时间必须为有限值且位于 0 ms 至 200 ms 之间",
            Self::InvalidStereoBufferLength => "左右声道缓冲长度不一致",
            Self::InvalidInterleavedBufferLength => "交错立体声缓冲长度必须为偶数",
        }
    }
}

impl fmt::Display for WavefolderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for WavefolderError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WavefolderTopology {
    SineFold,
    TriangleFold,
    LockhartCell,
    HybridSineTri,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OversampleMode {
    OneX,
    TwoX,
    FourX,
}

impl OversampleMode {
    pub fn factor(self) -> usize {
        match self {
            Self::OneX => 1,
            Self::TwoX => 2,
            Self::FourX => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BiasCompensationMode {
    Off,
    DcBlock,
    DcBlockSoftLimit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WavefolderPreset {
    GentleWarmth,
    BuchlaSine,
    SergeTriangle,
    LockhartBite,
    AsymmetricHarmonic,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WavefolderConfig {
    pub sample_rate_hz: f32,
    pub topology: WavefolderTopology,
    pub oversample: OversampleMode,
    pub bias_compensation: BiasCompensationMode,
    pub drive_db: f32,
    pub fold_amount: f32,
    pub stages: u8,
    pub symmetry_bias: f32,
    pub stereo_bias_offset: f32,
    pub mix: f32,
    pub output_trim_db: f32,
    pub post_lowpass_hz: f32,
    pub dc_block_hz: f32,
    pub smoothing_ms: f32,
    pub bypass: bool,
}

impl WavefolderConfig {
    pub fn from_preset(
        preset: WavefolderPreset,
        sample_rate_hz: f32,
    ) -> Result<Self, WavefolderError> {
        let nyquist = sample_rate_hz * 0.45;
        let max_lpf = if nyquist < 18_000.0 {
            nyquist
        } else {
            18_000.0
        };
        let cfg = match preset {
            WavefolderPreset::GentleWarmth => Self {
                sample_rate_hz,
                topology: WavefolderTopology::SineFold,
                oversample: OversampleMode::TwoX,
                bias_compensation: BiasCompensationMode::DcBlock,
                drive_db: 3.0,
                fold_amount: 0.6,
                stages: 1,
                symmetry_bias: 0.05,
                stereo_bias_offset: 0.0,
                mix: 0.45,
                output_trim_db: -1.5,
                post_lowpass_hz: max_lpf.min(12_000.0),
                dc_block_hz: 18.0,
                smoothing_ms: 8.0,
                bypass: false,
            },
            WavefolderPreset::BuchlaSine => Self {
                sample_rate_hz,
                topology: WavefolderTopology::SineFold,
                oversample: OversampleMode::FourX,
                bias_compensation: BiasCompensationMode::DcBlock,
                drive_db: 9.0,
                fold_amount: 2.2,
                stages: 2,
                symmetry_bias: 0.0,
                stereo_bias_offset: 0.06,
                mix: 1.0,
                output_trim_db: -3.0,
                post_lowpass_hz: max_lpf.min(14_000.0),
                dc_block_hz: 20.0,
                smoothing_ms: 6.0,
                bypass: false,
            },
            WavefolderPreset::SergeTriangle => Self {
                sample_rate_hz,
                topology: WavefolderTopology::TriangleFold,
                oversample: OversampleMode::FourX,
                bias_compensation: BiasCompensationMode::DcBlockSoftLimit,
                drive_db: 10.5,
                fold_amount: 2.8,
                stages: 2,
                symmetry_bias: 0.12,
                stereo_bias_offset: -0.05,
                mix: 0.85,
                output_trim_db: -3.5,
                post_lowpass_hz: max_lpf.min(10_500.0),
                dc_block_hz: 22.0,
                smoothing_ms: 6.0,
                bypass: false,
            },
            WavefolderPreset::LockhartBite => Self {
                sample_rate_hz,
                topology: WavefolderTopology::LockhartCell,
                oversample: OversampleMode::FourX,
                bias_compensation: BiasCompensationMode::DcBlockSoftLimit,
                drive_db: 8.0,
                fold_amount: 1.8,
                stages: 3,
                symmetry_bias: -0.08,
                stereo_bias_offset: 0.04,
                mix: 0.9,
                output_trim_db: -4.0,
                post_lowpass_hz: max_lpf.min(11_500.0),
                dc_block_hz: 20.0,
                smoothing_ms: 5.0,
                bypass: false,
            },
            WavefolderPreset::AsymmetricHarmonic => Self {
                sample_rate_hz,
                topology: WavefolderTopology::HybridSineTri,
                oversample: OversampleMode::FourX,
                bias_compensation: BiasCompensationMode::DcBlock,
                drive_db: 12.0,
                fold_amount: 3.1,
                stages: 2,
                symmetry_bias: 0.42,
                stereo_bias_offset: 0.12,
                mix: 0.9,
                output_trim_db: -3.5,
                post_lowpass_hz: max_lpf.min(13_000.0),
                dc_block_hz: 24.0,
                smoothing_ms: 10.0,
                bypass: false,
            },
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(self) -> Result<(), WavefolderError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(WavefolderError::InvalidSampleRate);
        }
        if !self.drive_db.is_finite()
            || self.drive_db < MIN_DRIVE_DB
            || self.drive_db > MAX_DRIVE_DB
        {
            return Err(WavefolderError::InvalidDriveDb);
        }
        if !self.fold_amount.is_finite()
            || self.fold_amount < MIN_FOLD_AMOUNT
            || self.fold_amount > MAX_FOLD_AMOUNT
        {
            return Err(WavefolderError::InvalidFoldAmount);
        }
        if self.stages < MIN_STAGES || self.stages > MAX_STAGES {
            return Err(WavefolderError::InvalidStages);
        }
        if !self.symmetry_bias.is_finite()
            || self.symmetry_bias < MIN_BIAS
            || self.symmetry_bias > MAX_BIAS
        {
            return Err(WavefolderError::InvalidSymmetryBias);
        }
        if !self.stereo_bias_offset.is_finite()
            || self.stereo_bias_offset < MIN_STEREO_OFFSET
            || self.stereo_bias_offset > MAX_STEREO_OFFSET
        {
            return Err(WavefolderError::InvalidStereoOffset);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(WavefolderError::InvalidMix);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < MIN_OUTPUT_TRIM_DB
            || self.output_trim_db > MAX_OUTPUT_TRIM_DB
        {
            return Err(WavefolderError::InvalidOutputTrimDb);
        }
        let max_lpf = self.sample_rate_hz * 0.49;
        if !self.post_lowpass_hz.is_finite()
            || self.post_lowpass_hz < MIN_POST_LPF_HZ
            || self.post_lowpass_hz > max_lpf
        {
            return Err(WavefolderError::InvalidPostLowpassHz);
        }
        if !self.dc_block_hz.is_finite()
            || self.dc_block_hz < MIN_DC_BLOCK_HZ
            || self.dc_block_hz > MAX_DC_BLOCK_HZ
        {
            return Err(WavefolderError::InvalidDcBlockHz);
        }
        if !self.smoothing_ms.is_finite()
            || self.smoothing_ms < MIN_SMOOTHING_MS
            || self.smoothing_ms > MAX_SMOOTHING_MS
        {
            return Err(WavefolderError::InvalidSmoothingMs);
        }
        Ok(())
    }
}

impl Default for WavefolderConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            topology: WavefolderTopology::SineFold,
            oversample: OversampleMode::FourX,
            bias_compensation: BiasCompensationMode::DcBlock,
            drive_db: 6.0,
            fold_amount: 1.5,
            stages: 2,
            symmetry_bias: 0.0,
            stereo_bias_offset: 0.0,
            mix: 1.0,
            output_trim_db: 0.0,
            post_lowpass_hz: 14_000.0,
            dc_block_hz: 20.0,
            smoothing_ms: 8.0,
            bypass: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct WavefolderTelemetry {
    pub processed_frames: u64,
    pub non_finite_sanitized_count: u64,
    pub peak_input: f32,
    pub peak_output: f32,
    pub max_fold_depth: f32,
    pub estimated_dc_offset: f32,
}

#[derive(Debug, Clone, Copy)]
struct ParamSmoother {
    current: f32,
    target: f32,
    coeff: f32,
}

impl ParamSmoother {
    fn new(initial: f32, sample_rate_hz: f32, smoothing_ms: f32) -> Self {
        let mut smoother = Self {
            current: initial,
            target: initial,
            coeff: 1.0,
        };
        smoother.set_time_ms(sample_rate_hz, smoothing_ms);
        smoother
    }

    fn set_time_ms(&mut self, sample_rate_hz: f32, smoothing_ms: f32) {
        if smoothing_ms <= 0.001 {
            self.coeff = 1.0;
        } else {
            let tau = smoothing_ms * 0.001;
            self.coeff = 1.0 - exp_f32(-1.0 / (tau * sample_rate_hz));
        }
    }

    fn set_target(&mut self, target: f32) {
        self.target = sanitize_f32(target);
    }

    fn snap(&mut self) {
        self.current = self.target;
    }

    fn next(&mut self) -> f32 {
        let delta = self.target - self.current;
        if abs_f32(delta) < 1.0e-7 {
            self.current = self.target;
        } else {
            self.current = flush_denormal(self.current + delta * self.coeff);
        }
        self.current
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct DcBlocker {
    prev_in: f32,
    prev_out: f32,
    pole: f32,
}

impl DcBlocker {
    fn new(sample_rate_hz: f32, cutoff_hz: f32) -> Self {
        let mut blocker = Self {
            prev_in: 0.0,
            prev_out: 0.0,
            pole: 0.995,
        };
        blocker.configure(sample_rate_hz, cutoff_hz);
        blocker
    }

    fn configure(&mut self, sample_rate_hz: f32, cutoff_hz: f32) {
        let w = (TAU * cutoff_hz / sample_rate_hz).min(0.5);
        self.pole = clamp_f32(exp_f32(-w), 0.5, 0.9999);
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    fn process(&mut self, input: f32) -> f32 {
        let x = sanitize_f32(input);
        let y = flush_denormal(x - self.prev_in + self.pole * self.prev_out);
        self.prev_in = x;
        self.prev_out = y;
        y
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct OnePoleLowpass {
    state: f32,
    coeff: f32,
}

impl OnePoleLowpass {
    fn new(sample_rate_hz: f32, cutoff_hz: f32) -> Self {
        let mut lpf = Self {
            state: 0.0,
            coeff: 1.0,
        };
        lpf.configure(sample_rate_hz, cutoff_hz);
        lpf
    }

    fn configure(&mut self, sample_rate_hz: f32, cutoff_hz: f32) {
        let clamped = clamp_f32(cutoff_hz, MIN_POST_LPF_HZ, sample_rate_hz * 0.49);
        self.coeff = clamp_f32(1.0 - exp_f32(-TAU * clamped / sample_rate_hz), 0.001, 1.0);
    }

    fn reset(&mut self) {
        self.state = 0.0;
    }

    fn process(&mut self, input: f32) -> f32 {
        let x = sanitize_f32(input);
        self.state = flush_denormal(self.state + self.coeff * (x - self.state));
        self.state
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct ChannelState {
    prev_input: f32,
    dc_blocker: DcBlocker,
    post_lpf: OnePoleLowpass,
    dc_tracker: f32,
}

impl ChannelState {
    fn new(sample_rate_hz: f32, dc_block_hz: f32, post_lpf_hz: f32) -> Self {
        Self {
            prev_input: 0.0,
            dc_blocker: DcBlocker::new(sample_rate_hz, dc_block_hz),
            post_lpf: OnePoleLowpass::new(sample_rate_hz, post_lpf_hz),
            dc_tracker: 0.0,
        }
    }

    fn configure(&mut self, sample_rate_hz: f32, dc_block_hz: f32, post_lpf_hz: f32) {
        self.dc_blocker.configure(sample_rate_hz, dc_block_hz);
        self.post_lpf.configure(sample_rate_hz, post_lpf_hz);
    }

    fn reset(&mut self) {
        self.prev_input = 0.0;
        self.dc_blocker.reset();
        self.post_lpf.reset();
        self.dc_tracker = 0.0;
    }
}

#[derive(Debug, Clone, Copy)]
pub struct WavefolderWestcoastDsp {
    config: WavefolderConfig,
    drive_smoother: ParamSmoother,
    fold_smoother: ParamSmoother,
    bias_smoother: ParamSmoother,
    mix_smoother: ParamSmoother,
    trim_smoother: ParamSmoother,
    left: ChannelState,
    right: ChannelState,
    telemetry: WavefolderTelemetry,
}

impl WavefolderWestcoastDsp {
    pub fn new(config: WavefolderConfig) -> Result<Self, WavefolderError> {
        config.validate()?;
        let sr = config.sample_rate_hz;
        let ms = config.smoothing_ms;
        Ok(Self {
            config,
            drive_smoother: ParamSmoother::new(db_to_linear(config.drive_db), sr, ms),
            fold_smoother: ParamSmoother::new(config.fold_amount, sr, ms),
            bias_smoother: ParamSmoother::new(config.symmetry_bias, sr, ms),
            mix_smoother: ParamSmoother::new(config.mix, sr, ms),
            trim_smoother: ParamSmoother::new(db_to_linear(config.output_trim_db), sr, ms),
            left: ChannelState::new(sr, config.dc_block_hz, config.post_lowpass_hz),
            right: ChannelState::new(sr, config.dc_block_hz, config.post_lowpass_hz),
            telemetry: WavefolderTelemetry::default(),
        })
    }

    pub fn from_preset(
        preset: WavefolderPreset,
        sample_rate_hz: f32,
    ) -> Result<Self, WavefolderError> {
        let config = WavefolderConfig::from_preset(preset, sample_rate_hz)?;
        Self::new(config)
    }

    pub fn config(&self) -> WavefolderConfig {
        self.config
    }

    pub fn set_config(&mut self, config: WavefolderConfig) -> Result<(), WavefolderError> {
        config.validate()?;
        let sr = config.sample_rate_hz;
        let ms = config.smoothing_ms;
        self.config = config;
        self.drive_smoother.set_time_ms(sr, ms);
        self.fold_smoother.set_time_ms(sr, ms);
        self.bias_smoother.set_time_ms(sr, ms);
        self.mix_smoother.set_time_ms(sr, ms);
        self.trim_smoother.set_time_ms(sr, ms);
        self.drive_smoother
            .set_target(db_to_linear(config.drive_db));
        self.fold_smoother.set_target(config.fold_amount);
        self.bias_smoother.set_target(config.symmetry_bias);
        self.mix_smoother.set_target(config.mix);
        self.trim_smoother
            .set_target(db_to_linear(config.output_trim_db));
        self.left
            .configure(sr, config.dc_block_hz, config.post_lowpass_hz);
        self.right
            .configure(sr, config.dc_block_hz, config.post_lowpass_hz);
        Ok(())
    }

    pub fn set_drive_db(&mut self, drive_db: f32) -> Result<(), WavefolderError> {
        if !drive_db.is_finite() || drive_db < MIN_DRIVE_DB || drive_db > MAX_DRIVE_DB {
            return Err(WavefolderError::InvalidDriveDb);
        }
        self.config.drive_db = drive_db;
        self.drive_smoother.set_target(db_to_linear(drive_db));
        Ok(())
    }

    pub fn set_fold_amount(&mut self, fold_amount: f32) -> Result<(), WavefolderError> {
        if !fold_amount.is_finite()
            || fold_amount < MIN_FOLD_AMOUNT
            || fold_amount > MAX_FOLD_AMOUNT
        {
            return Err(WavefolderError::InvalidFoldAmount);
        }
        self.config.fold_amount = fold_amount;
        self.fold_smoother.set_target(fold_amount);
        Ok(())
    }

    pub fn set_symmetry_bias(&mut self, bias: f32) -> Result<(), WavefolderError> {
        if !bias.is_finite() || bias < MIN_BIAS || bias > MAX_BIAS {
            return Err(WavefolderError::InvalidSymmetryBias);
        }
        self.config.symmetry_bias = bias;
        self.bias_smoother.set_target(bias);
        Ok(())
    }

    pub fn set_mix(&mut self, mix: f32) -> Result<(), WavefolderError> {
        if !mix.is_finite() || mix < 0.0 || mix > 1.0 {
            return Err(WavefolderError::InvalidMix);
        }
        self.config.mix = mix;
        self.mix_smoother.set_target(mix);
        Ok(())
    }

    pub fn set_output_trim_db(&mut self, trim_db: f32) -> Result<(), WavefolderError> {
        if !trim_db.is_finite() || trim_db < MIN_OUTPUT_TRIM_DB || trim_db > MAX_OUTPUT_TRIM_DB {
            return Err(WavefolderError::InvalidOutputTrimDb);
        }
        self.config.output_trim_db = trim_db;
        self.trim_smoother.set_target(db_to_linear(trim_db));
        Ok(())
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.config.bypass = bypass;
    }

    pub fn snap_smoothing(&mut self) {
        self.drive_smoother.snap();
        self.fold_smoother.snap();
        self.bias_smoother.snap();
        self.mix_smoother.snap();
        self.trim_smoother.snap();
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        self.snap_smoothing();
        self.telemetry = WavefolderTelemetry::default();
    }

    pub fn telemetry(&self) -> WavefolderTelemetry {
        self.telemetry
    }

    pub fn process_sample_mono(&mut self, input: f32) -> f32 {
        let drive = self.drive_smoother.next();
        let fold = self.fold_smoother.next();
        let bias = self.bias_smoother.next();
        let mix = self.mix_smoother.next();
        let trim = self.trim_smoother.next();
        let (clean, sanitized) = sanitize_counted(input);
        self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);
        if sanitized {
            self.telemetry.non_finite_sanitized_count =
                self.telemetry.non_finite_sanitized_count.saturating_add(1);
        }
        let abs_in = abs_f32(clean);
        if abs_in > self.telemetry.peak_input {
            self.telemetry.peak_input = abs_in;
        }
        if self.config.bypass {
            self.left.prev_input = clean;
            if abs_in > self.telemetry.peak_output {
                self.telemetry.peak_output = abs_in;
            }
            return clean;
        }
        let out = process_channel(
            &mut self.left,
            clean,
            self.config.topology,
            self.config.oversample,
            self.config.bias_compensation,
            drive,
            fold,
            self.config.stages,
            bias,
            mix,
            trim,
            &mut self.telemetry,
        );
        let abs_out = abs_f32(out);
        if abs_out > self.telemetry.peak_output {
            self.telemetry.peak_output = abs_out;
        }
        out
    }

    pub fn process_frame_stereo(&mut self, left_in: f32, right_in: f32) -> (f32, f32) {
        let drive = self.drive_smoother.next();
        let fold = self.fold_smoother.next();
        let bias = self.bias_smoother.next();
        let mix = self.mix_smoother.next();
        let trim = self.trim_smoother.next();
        let (clean_l, san_l) = sanitize_counted(left_in);
        let (clean_r, san_r) = sanitize_counted(right_in);
        self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);
        if san_l {
            self.telemetry.non_finite_sanitized_count =
                self.telemetry.non_finite_sanitized_count.saturating_add(1);
        }
        if san_r {
            self.telemetry.non_finite_sanitized_count =
                self.telemetry.non_finite_sanitized_count.saturating_add(1);
        }
        let abs_in = max_f32(abs_f32(clean_l), abs_f32(clean_r));
        if abs_in > self.telemetry.peak_input {
            self.telemetry.peak_input = abs_in;
        }
        if self.config.bypass {
            self.left.prev_input = clean_l;
            self.right.prev_input = clean_r;
            if abs_in > self.telemetry.peak_output {
                self.telemetry.peak_output = abs_in;
            }
            return (clean_l, clean_r);
        }
        let bias_l = clamp_f32(bias - self.config.stereo_bias_offset, MIN_BIAS, MAX_BIAS);
        let bias_r = clamp_f32(bias + self.config.stereo_bias_offset, MIN_BIAS, MAX_BIAS);
        let out_l = process_channel(
            &mut self.left,
            clean_l,
            self.config.topology,
            self.config.oversample,
            self.config.bias_compensation,
            drive,
            fold,
            self.config.stages,
            bias_l,
            mix,
            trim,
            &mut self.telemetry,
        );
        let out_r = process_channel(
            &mut self.right,
            clean_r,
            self.config.topology,
            self.config.oversample,
            self.config.bias_compensation,
            drive,
            fold,
            self.config.stages,
            bias_r,
            mix,
            trim,
            &mut self.telemetry,
        );
        let abs_out = max_f32(abs_f32(out_l), abs_f32(out_r));
        if abs_out > self.telemetry.peak_output {
            self.telemetry.peak_output = abs_out;
        }
        (out_l, out_r)
    }

    pub fn process_block_stereo(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), WavefolderError> {
        if left.len() != right.len() {
            return Err(WavefolderError::InvalidStereoBufferLength);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_frame_stereo(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    pub fn process_block_interleaved_stereo(
        &mut self,
        buffer: &mut [f32],
    ) -> Result<(), WavefolderError> {
        if !buffer.len().is_multiple_of(2) {
            return Err(WavefolderError::InvalidInterleavedBufferLength);
        }
        let mut idx = 0usize;
        while idx < buffer.len() {
            let (out_l, out_r) = self.process_frame_stereo(buffer[idx], buffer[idx + 1]);
            buffer[idx] = out_l;
            buffer[idx + 1] = out_r;
            idx += 2;
        }
        Ok(())
    }
}

#[allow(clippy::too_many_arguments)]
fn process_channel(
    state: &mut ChannelState,
    input: f32,
    topology: WavefolderTopology,
    oversample: OversampleMode,
    bias_compensation: BiasCompensationMode,
    drive_linear: f32,
    fold_amount: f32,
    stages: u8,
    bias: f32,
    mix: f32,
    trim_linear: f32,
    telemetry: &mut WavefolderTelemetry,
) -> f32 {
    let prev = state.prev_input;
    state.prev_input = input;
    let depth = abs_f32(input * drive_linear * (1.0 + fold_amount) + bias);
    if depth > telemetry.max_fold_depth {
        telemetry.max_fold_depth = depth;
    }
    let factor = oversample.factor();
    let inv_factor = 1.0 / (factor as f32);
    let mut acc = 0.0;
    let mut step = 1usize;
    while step <= factor {
        let frac = (step as f32) * inv_factor;
        let sub_in = prev + (input - prev) * frac;
        acc += static_transfer(sub_in, topology, drive_linear, fold_amount, stages, bias);
        step += 1;
    }
    let mut wet = acc * inv_factor;
    match bias_compensation {
        BiasCompensationMode::Off => {}
        BiasCompensationMode::DcBlock => {
            wet = state.dc_blocker.process(wet);
        }
        BiasCompensationMode::DcBlockSoftLimit => {
            wet = state.dc_blocker.process(wet);
            wet = tanh_f32(wet);
        }
    }
    wet = state.post_lpf.process(wet);
    wet = sanitize_f32(wet * trim_linear);
    let out = flush_denormal(input * (1.0 - mix) + wet * mix);
    state.dc_tracker = flush_denormal(state.dc_tracker + 0.002 * (out - state.dc_tracker));
    telemetry.estimated_dc_offset = state.dc_tracker;
    out
}

pub fn static_transfer(
    input: f32,
    topology: WavefolderTopology,
    drive_linear: f32,
    fold_amount: f32,
    stages: u8,
    bias: f32,
) -> f32 {
    let mut x = sanitize_f32(input) * sanitize_f32(drive_linear) + sanitize_f32(bias);
    let stage_count = if stages < MIN_STAGES {
        MIN_STAGES
    } else if stages > MAX_STAGES {
        MAX_STAGES
    } else {
        stages
    };
    let fold_gain = 1.0 + clamp_f32(fold_amount, MIN_FOLD_AMOUNT, MAX_FOLD_AMOUNT);
    let mut stage = 0u8;
    while stage < stage_count {
        let driven = x * fold_gain;
        x = match topology {
            WavefolderTopology::SineFold => sine_fold(driven),
            WavefolderTopology::TriangleFold => triangle_fold(driven),
            WavefolderTopology::LockhartCell => lockhart_fold(driven),
            WavefolderTopology::HybridSineTri => {
                0.55 * sine_fold(driven) + 0.45 * triangle_fold(driven)
            }
        };
        stage += 1;
    }
    flush_denormal(sanitize_f32(x))
}

pub fn sine_fold(x: f32) -> f32 {
    sin_f32(clamp_f32(sanitize_f32(x), -64.0, 64.0) * FRAC_PI_2)
}

pub fn triangle_fold(x: f32) -> f32 {
    let v = clamp_f32(sanitize_f32(x), -64.0, 64.0) + 1.0;
    let wrapped = v - 4.0 * floor_f32(v * 0.25);
    if wrapped <= 2.0 {
        wrapped - 1.0
    } else {
        3.0 - wrapped
    }
}

pub fn lockhart_fold(x: f32) -> f32 {
    let v = clamp_f32(sanitize_f32(x), -16.0, 16.0);
    let folded = triangle_fold(v * 0.85);
    let saturated = tanh_f32(v * 0.65);
    clamp_f32(
        0.75 * folded + 0.55 * saturated - 0.3 * tanh_f32(v * 1.35),
        -1.0,
        1.0,
    )
}

fn sanitize_counted(x: f32) -> (f32, bool) {
    if x.is_finite() {
        (flush_denormal(x), false)
    } else {
        (0.0, true)
    }
}

fn sanitize_f32(x: f32) -> f32 {
    if x.is_finite() { x } else { 0.0 }
}

fn flush_denormal(x: f32) -> f32 {
    if abs_f32(x) < DENORMAL_THRESHOLD {
        0.0
    } else {
        x
    }
}

fn abs_f32(x: f32) -> f32 {
    f32::from_bits(x.to_bits() & 0x7fff_ffff)
}

fn max_f32(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}

fn clamp_f32(x: f32, lo: f32, hi: f32) -> f32 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

fn floor_f32(x: f32) -> f32 {
    let i = x as i32;
    let f = i as f32;
    if f > x { f - 1.0 } else { f }
}

fn sin_f32(x: f32) -> f32 {
    let k = floor_f32((x + PI) / TAU);
    let mut r = x - k * TAU;
    if r > FRAC_PI_2 {
        r = PI - r;
    } else if r < -FRAC_PI_2 {
        r = -PI - r;
    }
    let r2 = r * r;
    r * (1.0
        + r2 * (-1.666_666_7e-1
            + r2 * (8.333_333e-3
                + r2 * (-1.984_127e-4 + r2 * (2.755_732e-6 - r2 * 2.505_210_8e-8)))))
}

fn exp_f32(x: f32) -> f32 {
    let clamped = clamp_f32(x, -87.0, 88.0);
    let k_f = floor_f32(clamped * INV_LN_2 + 0.5);
    let k = k_f as i32;
    let r = clamped - k_f * LN_2;
    let r2 = r * r;
    let poly = 1.0
        + r
        + r2 * 0.5
        + r2 * r * 1.666_666_7e-1
        + r2 * r2 * 4.166_666_8e-2
        + r2 * r2 * r * 8.333_334e-3;
    let scale = f32::from_bits(((k + 127) as u32) << 23);
    poly * scale
}

fn db_to_linear(db: f32) -> f32 {
    exp_f32(db * (LN_10 * 0.05))
}

#[allow(dead_code)]
fn ln_f32(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return -87.0;
    }
    let bits = x.to_bits();
    let exp = ((bits >> 23) & 0xff) as i32 - 127;
    let mant = f32::from_bits((bits & 0x007f_ffff) | 0x3f80_0000);
    let t = (mant - 1.0) / (mant + 1.0);
    let t2 = t * t;
    let approx = 2.0 * t * (1.0 + t2 * (0.333_333_34 + t2 * (0.2 + t2 * 0.142_857_15)));
    approx + (exp as f32) * LN_2
}

#[allow(dead_code)]
fn linear_to_db(lin: f32) -> f32 {
    let clamped = max_f32(abs_f32(lin), 1.0e-12);
    20.0 * ln_f32(clamped) * INV_LN_10
}

fn tanh_f32(x: f32) -> f32 {
    let v = clamp_f32(sanitize_f32(x), -10.0, 10.0);
    let e2x = exp_f32(2.0 * v);
    (e2x - 1.0) / (e2x + 1.0)
}

#[cfg(test)]
mod tests;
