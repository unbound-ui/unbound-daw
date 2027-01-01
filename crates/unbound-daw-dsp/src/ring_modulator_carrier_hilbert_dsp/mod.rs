use core::error::Error;
use core::fmt;

const PI_F64: f64 = core::f64::consts::PI;
const TAU_F64: f64 = core::f64::consts::TAU;
const LN2_F64: f64 = core::f64::consts::LN_2;
const LN10_DIV_20_F64: f64 = core::f64::consts::LN_10 * 0.05;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_CARRIER_HZ: f64 = 0.1;
const MAX_CARRIER_HZ: f64 = 10_000.0;
const MIN_DRIVE_DB: f64 = 0.0;
const MAX_DRIVE_DB: f64 = 24.0;
const MIN_OUTPUT_GAIN_DB: f64 = -36.0;
const MAX_OUTPUT_GAIN_DB: f64 = 24.0;
const MIN_FEEDBACK: f64 = -0.95;
const MAX_FEEDBACK: f64 = 0.95;
const MIN_DAMPING_HZ: f64 = 200.0;
const MAX_DAMPING_HZ: f64 = 20_000.0;
const MIN_SMOOTH_MS: f64 = 0.5;
const MAX_SMOOTH_MS: f64 = 500.0;
const DENORMAL_THRESHOLD: f64 = 1.0e-24;
const LIMITER_CEILING: f64 = 1.0;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const HILBERT_STAGE_COUNT: usize = 4;

const HILBERT_COEFF_A: [f64; HILBERT_STAGE_COUNT] = [
    0.479_400_865_588_84 * 0.479_400_865_588_84,
    0.876_218_493_539_31 * 0.876_218_493_539_31,
    0.976_597_589_508_199 * 0.976_597_589_508_199,
    0.997_499_255_935_549 * 0.997_499_255_935_549,
];

const HILBERT_COEFF_B: [f64; HILBERT_STAGE_COUNT] = [
    0.161_758_498_367_701 * 0.161_758_498_367_701,
    0.733_028_932_341_49 * 0.733_028_932_341_49,
    0.945_349_700_329_113 * 0.945_349_700_329_113,
    0.990_599_156_684_529 * 0.990_599_156_684_529,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RingHilbertError {
    InvalidSampleRate,
    InvalidCarrierFrequency,
    CarrierExceedsNyquist,
    InvalidStereoPhase,
    InvalidMix,
    InvalidShiftRingBlend,
    InvalidDiodeDrive,
    InvalidFeedback,
    InvalidCrossFeedback,
    InvalidDampingFrequency,
    InvalidOutputGain,
    InvalidSmoothingTime,
    BufferLengthMismatch,
    EmptyBuffer,
}

impl RingHilbertError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须为 8000 至 384000 Hz 的有限数值",
            Self::InvalidCarrierFrequency => "载波频率无效，必须为 0.1 至 10000 Hz 的有限数值",
            Self::CarrierExceedsNyquist => "载波频率超过奈奎斯特安全上限（采样率的 45%）",
            Self::InvalidStereoPhase => "立体声正交相位偏移无效，必须为 0 至 360 度的有限数值",
            Self::InvalidMix => "干湿比混合参数无效，必须为 0.0 至 1.0 的有限数值",
            Self::InvalidShiftRingBlend => "移频与环调混合参数无效，必须为 0.0 至 1.0 的有限数值",
            Self::InvalidDiodeDrive => "二极管驱动增益无效，必须为 0.0 至 24.0 dB 的有限数值",
            Self::InvalidFeedback => "反馈系数无效，必须为 -0.95 至 0.95 的有限数值",
            Self::InvalidCrossFeedback => "交叉反馈系数无效，必须为 -0.95 至 0.95 的有限数值",
            Self::InvalidDampingFrequency => {
                "阻尼低通截止频率无效，必须为 200 至 20000 Hz 的有限数值"
            }
            Self::InvalidOutputGain => "输出增益无效，必须为 -36.0 至 24.0 dB 的有限数值",
            Self::InvalidSmoothingTime => "参数平滑时间无效，必须为 0.5 至 500.0 ms 的有限数值",
            Self::BufferLengthMismatch => "左右声道输入或输出缓冲长度不一致",
            Self::EmptyBuffer => "音频处理缓冲不能为空",
        }
    }
}

impl fmt::Display for RingHilbertError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.message_zh())
    }
}

impl Error for RingHilbertError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModulationMode {
    RingClassic,
    UpperSidebandShift,
    LowerSidebandShift,
    BipolarStereoShift,
    HybridRingShift,
}

impl ModulationMode {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::RingClassic => "经典四象限环形调制",
            Self::UpperSidebandShift => "希尔伯特上边带频移",
            Self::LowerSidebandShift => "希尔伯特下边带频移",
            Self::BipolarStereoShift => "立体声双极反向频移",
            Self::HybridRingShift => "环形调制与移频混合",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CarrierWaveform {
    Sine,
    Triangle,
    WarmTube,
    SoftOdd,
}

impl CarrierWaveform {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Sine => "正弦波",
            Self::Triangle => "三角波",
            Self::WarmTube => "温暖电子管波形",
            Self::SoftOdd => "柔和奇次谐波",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MixLaw {
    Linear,
    EqualPower,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RingHilbertPreset {
    MetallicBell,
    SubtleBarberShift,
    StereoDetuneSpread,
    SciFiDownshift,
    WarmDiodeRing,
}

impl RingHilbertPreset {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::MetallicBell => "金属钟声环形调制",
            Self::SubtleBarberShift => "轻微希尔伯特上移频",
            Self::StereoDetuneSpread => "立体声反向微失谐展宽",
            Self::SciFiDownshift => "科幻下行频移",
            Self::WarmDiodeRing => "温暖二极管环形调制",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RingHilbertConfig {
    pub sample_rate_hz: f64,
    pub carrier_hz: f64,
    pub stereo_phase_deg: f64,
    pub mode: ModulationMode,
    pub waveform: CarrierWaveform,
    pub mix_law: MixLaw,
    pub mix: f64,
    pub shift_ring_blend: f64,
    pub diode_drive_db: f64,
    pub feedback: f64,
    pub cross_feedback: f64,
    pub damping_hz: f64,
    pub output_gain_db: f64,
    pub smoothing_ms: f64,
    pub bypassed: bool,
}

impl Default for RingHilbertConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            carrier_hz: 220.0,
            stereo_phase_deg: 90.0,
            mode: ModulationMode::UpperSidebandShift,
            waveform: CarrierWaveform::Sine,
            mix_law: MixLaw::EqualPower,
            mix: 0.75,
            shift_ring_blend: 1.0,
            diode_drive_db: 0.0,
            feedback: 0.0,
            cross_feedback: 0.0,
            damping_hz: 8_500.0,
            output_gain_db: 0.0,
            smoothing_ms: 15.0,
            bypassed: false,
        }
    }
}

impl RingHilbertConfig {
    pub fn from_preset(preset: RingHilbertPreset, sample_rate_hz: f64) -> Self {
        match preset {
            RingHilbertPreset::MetallicBell => Self {
                sample_rate_hz,
                carrier_hz: 640.0,
                stereo_phase_deg: 180.0,
                mode: ModulationMode::RingClassic,
                waveform: CarrierWaveform::Sine,
                mix_law: MixLaw::Linear,
                mix: 0.85,
                shift_ring_blend: 0.0,
                diode_drive_db: 4.5,
                feedback: 0.25,
                cross_feedback: 0.12,
                damping_hz: 11_000.0,
                output_gain_db: -1.5,
                smoothing_ms: 10.0,
                bypassed: false,
            },
            RingHilbertPreset::SubtleBarberShift => Self {
                sample_rate_hz,
                carrier_hz: 4.5,
                stereo_phase_deg: 90.0,
                mode: ModulationMode::UpperSidebandShift,
                waveform: CarrierWaveform::Sine,
                mix_law: MixLaw::EqualPower,
                mix: 0.5,
                shift_ring_blend: 1.0,
                diode_drive_db: 0.0,
                feedback: 0.15,
                cross_feedback: -0.1,
                damping_hz: 9_000.0,
                output_gain_db: 0.0,
                smoothing_ms: 25.0,
                bypassed: false,
            },
            RingHilbertPreset::StereoDetuneSpread => Self {
                sample_rate_hz,
                carrier_hz: 2.2,
                stereo_phase_deg: 0.0,
                mode: ModulationMode::BipolarStereoShift,
                waveform: CarrierWaveform::Sine,
                mix_law: MixLaw::EqualPower,
                mix: 0.55,
                shift_ring_blend: 1.0,
                diode_drive_db: 0.0,
                feedback: 0.0,
                cross_feedback: 0.0,
                damping_hz: 12_000.0,
                output_gain_db: 0.0,
                smoothing_ms: 30.0,
                bypassed: false,
            },
            RingHilbertPreset::SciFiDownshift => Self {
                sample_rate_hz,
                carrier_hz: 380.0,
                stereo_phase_deg: 120.0,
                mode: ModulationMode::LowerSidebandShift,
                waveform: CarrierWaveform::Triangle,
                mix_law: MixLaw::EqualPower,
                mix: 0.9,
                shift_ring_blend: 1.0,
                diode_drive_db: 2.0,
                feedback: 0.35,
                cross_feedback: 0.2,
                damping_hz: 6_500.0,
                output_gain_db: -2.0,
                smoothing_ms: 12.0,
                bypassed: false,
            },
            RingHilbertPreset::WarmDiodeRing => Self {
                sample_rate_hz,
                carrier_hz: 110.0,
                stereo_phase_deg: 60.0,
                mode: ModulationMode::HybridRingShift,
                waveform: CarrierWaveform::WarmTube,
                mix_law: MixLaw::EqualPower,
                mix: 0.65,
                shift_ring_blend: 0.45,
                diode_drive_db: 9.0,
                feedback: 0.18,
                cross_feedback: -0.08,
                damping_hz: 5_200.0,
                output_gain_db: -3.0,
                smoothing_ms: 18.0,
                bypassed: false,
            },
        }
    }

    pub fn validate(&self) -> Result<(), RingHilbertError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(RingHilbertError::InvalidSampleRate);
        }
        if !self.carrier_hz.is_finite()
            || self.carrier_hz < MIN_CARRIER_HZ
            || self.carrier_hz > MAX_CARRIER_HZ
        {
            return Err(RingHilbertError::InvalidCarrierFrequency);
        }
        if self.carrier_hz > self.sample_rate_hz * 0.45 {
            return Err(RingHilbertError::CarrierExceedsNyquist);
        }
        if !self.stereo_phase_deg.is_finite()
            || self.stereo_phase_deg < 0.0
            || self.stereo_phase_deg > 360.0
        {
            return Err(RingHilbertError::InvalidStereoPhase);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(RingHilbertError::InvalidMix);
        }
        if !self.shift_ring_blend.is_finite()
            || self.shift_ring_blend < 0.0
            || self.shift_ring_blend > 1.0
        {
            return Err(RingHilbertError::InvalidShiftRingBlend);
        }
        if !self.diode_drive_db.is_finite()
            || self.diode_drive_db < MIN_DRIVE_DB
            || self.diode_drive_db > MAX_DRIVE_DB
        {
            return Err(RingHilbertError::InvalidDiodeDrive);
        }
        if !self.feedback.is_finite()
            || self.feedback < MIN_FEEDBACK
            || self.feedback > MAX_FEEDBACK
        {
            return Err(RingHilbertError::InvalidFeedback);
        }
        if !self.cross_feedback.is_finite()
            || self.cross_feedback < MIN_FEEDBACK
            || self.cross_feedback > MAX_FEEDBACK
        {
            return Err(RingHilbertError::InvalidCrossFeedback);
        }
        if !self.damping_hz.is_finite()
            || self.damping_hz < MIN_DAMPING_HZ
            || self.damping_hz > MAX_DAMPING_HZ
        {
            return Err(RingHilbertError::InvalidDampingFrequency);
        }
        if !self.output_gain_db.is_finite()
            || self.output_gain_db < MIN_OUTPUT_GAIN_DB
            || self.output_gain_db > MAX_OUTPUT_GAIN_DB
        {
            return Err(RingHilbertError::InvalidOutputGain);
        }
        if !self.smoothing_ms.is_finite()
            || self.smoothing_ms < MIN_SMOOTH_MS
            || self.smoothing_ms > MAX_SMOOTH_MS
        {
            return Err(RingHilbertError::InvalidSmoothingTime);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RingHilbertTelemetry {
    pub processed_frames: u64,
    pub active_carrier_hz: f64,
    pub peak_input_abs: f64,
    pub peak_output_abs: f64,
    pub limiter_clip_count: u64,
    pub sanitized_non_finite_count: u64,
    pub dc_blocker_energy: f64,
    pub state_digest_fnv1a64: u64,
}

#[derive(Debug, Clone, Copy)]
struct Allpass2Stage {
    coeff: f64,
    x1: f64,
    x2: f64,
    y1: f64,
    y2: f64,
}

impl Allpass2Stage {
    fn new(coeff: f64) -> Self {
        Self {
            coeff,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        }
    }

    fn reset(&mut self) {
        self.x1 = 0.0;
        self.x2 = 0.0;
        self.y1 = 0.0;
        self.y2 = 0.0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let out = self.coeff * (input + self.y2) - self.x2;
        self.x2 = self.x1;
        self.x1 = input;
        self.y2 = self.y1;
        self.y1 = flush_denormal_f64(out);
        self.y1
    }

    fn digest(&self, hash: &mut u64) {
        fnv_update_f64(hash, self.coeff);
        fnv_update_f64(hash, self.x1);
        fnv_update_f64(hash, self.x2);
        fnv_update_f64(hash, self.y1);
        fnv_update_f64(hash, self.y2);
    }
}

#[derive(Debug, Clone, Copy)]
struct HilbertAllpassPair {
    branch_a: [Allpass2Stage; HILBERT_STAGE_COUNT],
    branch_b: [Allpass2Stage; HILBERT_STAGE_COUNT],
    delay_b: f64,
}

impl HilbertAllpassPair {
    fn new() -> Self {
        Self {
            branch_a: [
                Allpass2Stage::new(HILBERT_COEFF_A[0]),
                Allpass2Stage::new(HILBERT_COEFF_A[1]),
                Allpass2Stage::new(HILBERT_COEFF_A[2]),
                Allpass2Stage::new(HILBERT_COEFF_A[3]),
            ],
            branch_b: [
                Allpass2Stage::new(HILBERT_COEFF_B[0]),
                Allpass2Stage::new(HILBERT_COEFF_B[1]),
                Allpass2Stage::new(HILBERT_COEFF_B[2]),
                Allpass2Stage::new(HILBERT_COEFF_B[3]),
            ],
            delay_b: 0.0,
        }
    }

    fn reset(&mut self) {
        for stage in &mut self.branch_a {
            stage.reset();
        }
        for stage in &mut self.branch_b {
            stage.reset();
        }
        self.delay_b = 0.0;
    }

    fn process(&mut self, input: f64) -> (f64, f64) {
        let mut sig_a = input;
        for stage in &mut self.branch_a {
            sig_a = stage.process(sig_a);
        }
        let mut sig_b = input;
        for stage in &mut self.branch_b {
            sig_b = stage.process(sig_b);
        }
        let delayed_a = self.delay_b;
        self.delay_b = flush_denormal_f64(sig_a);
        (sig_b, delayed_a)
    }

    fn digest(&self, hash: &mut u64) {
        for stage in &self.branch_a {
            stage.digest(hash);
        }
        for stage in &self.branch_b {
            stage.digest(hash);
        }
        fnv_update_f64(hash, self.delay_b);
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleLowpass {
    alpha: f64,
    state: f64,
}

impl OnePoleLowpass {
    fn new(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let mut filter = Self {
            alpha: 1.0,
            state: 0.0,
        };
        filter.set_cutoff(cutoff_hz, sample_rate_hz);
        filter
    }

    fn set_cutoff(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        let clamped_hz = clamp_f64(cutoff_hz, 20.0, sample_rate_hz * 0.45);
        self.alpha = 1.0 - exp_f64(-TAU_F64 * clamped_hz / sample_rate_hz);
    }

    fn reset(&mut self) {
        self.state = 0.0;
    }

    fn process(&mut self, input: f64) -> f64 {
        self.state = flush_denormal_f64(self.state + self.alpha * (input - self.state));
        self.state
    }

    fn digest(&self, hash: &mut u64) {
        fnv_update_f64(hash, self.alpha);
        fnv_update_f64(hash, self.state);
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleDcBlocker {
    pole: f64,
    prev_in: f64,
    prev_out: f64,
}

impl OnePoleDcBlocker {
    fn new(sample_rate_hz: f64) -> Self {
        let mut blocker = Self {
            pole: 0.995,
            prev_in: 0.0,
            prev_out: 0.0,
        };
        blocker.update_sample_rate(sample_rate_hz);
        blocker
    }

    fn update_sample_rate(&mut self, sample_rate_hz: f64) {
        let corner_hz = 12.0;
        self.pole = clamp_f64(exp_f64(-TAU_F64 * corner_hz / sample_rate_hz), 0.9, 0.9999);
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let out = input - self.prev_in + self.pole * self.prev_out;
        self.prev_in = flush_denormal_f64(input);
        self.prev_out = flush_denormal_f64(out);
        self.prev_out
    }

    fn digest(&self, hash: &mut u64) {
        fnv_update_f64(hash, self.pole);
        fnv_update_f64(hash, self.prev_in);
        fnv_update_f64(hash, self.prev_out);
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleSmoother {
    current: f64,
    target: f64,
    coeff: f64,
}

impl OnePoleSmoother {
    fn new(initial: f64, time_ms: f64, sample_rate_hz: f64) -> Self {
        let mut smoother = Self {
            current: initial,
            target: initial,
            coeff: 1.0,
        };
        smoother.set_time_ms(time_ms, sample_rate_hz);
        smoother
    }

    fn set_time_ms(&mut self, time_ms: f64, sample_rate_hz: f64) {
        let samples = clamp_f64(time_ms * 0.001 * sample_rate_hz, 1.0, sample_rate_hz * 2.0);
        self.coeff = 1.0 - exp_f64(-1.0 / samples);
    }

    fn set_target(&mut self, target: f64) {
        self.target = target;
    }

    fn snap(&mut self, value: f64) {
        self.current = value;
        self.target = value;
    }

    fn next(&mut self) -> f64 {
        self.current = flush_denormal_f64(self.current + self.coeff * (self.target - self.current));
        self.current
    }

    fn digest(&self, hash: &mut u64) {
        fnv_update_f64(hash, self.current);
        fnv_update_f64(hash, self.target);
        fnv_update_f64(hash, self.coeff);
    }
}

#[derive(Debug, Clone, Copy)]
pub struct RingModulatorCarrierHilbertDsp {
    config: RingHilbertConfig,
    hilbert_left: HilbertAllpassPair,
    hilbert_right: HilbertAllpassPair,
    dc_left: OnePoleDcBlocker,
    dc_right: OnePoleDcBlocker,
    damp_left: OnePoleLowpass,
    damp_right: OnePoleLowpass,
    carrier_phase: f64,
    feedback_left: f64,
    feedback_right: f64,
    smooth_carrier_hz: OnePoleSmoother,
    smooth_mix: OnePoleSmoother,
    smooth_blend: OnePoleSmoother,
    smooth_drive: OnePoleSmoother,
    smooth_gain: OnePoleSmoother,
    smooth_bypass: OnePoleSmoother,
    processed_frames: u64,
    peak_input_abs: f64,
    peak_output_abs: f64,
    limiter_clip_count: u64,
    sanitized_non_finite_count: u64,
    dc_blocker_energy: f64,
}

impl RingModulatorCarrierHilbertDsp {
    pub fn new(config: RingHilbertConfig) -> Result<Self, RingHilbertError> {
        config.validate()?;
        let sr = config.sample_rate_hz;
        let drive_lin = db_to_linear_f64(config.diode_drive_db);
        let gain_lin = db_to_linear_f64(config.output_gain_db);
        let bypass_val = if config.bypassed { 0.0 } else { 1.0 };
        Ok(Self {
            config,
            hilbert_left: HilbertAllpassPair::new(),
            hilbert_right: HilbertAllpassPair::new(),
            dc_left: OnePoleDcBlocker::new(sr),
            dc_right: OnePoleDcBlocker::new(sr),
            damp_left: OnePoleLowpass::new(config.damping_hz, sr),
            damp_right: OnePoleLowpass::new(config.damping_hz, sr),
            carrier_phase: 0.0,
            feedback_left: 0.0,
            feedback_right: 0.0,
            smooth_carrier_hz: OnePoleSmoother::new(config.carrier_hz, config.smoothing_ms, sr),
            smooth_mix: OnePoleSmoother::new(config.mix, config.smoothing_ms, sr),
            smooth_blend: OnePoleSmoother::new(config.shift_ring_blend, config.smoothing_ms, sr),
            smooth_drive: OnePoleSmoother::new(drive_lin, config.smoothing_ms, sr),
            smooth_gain: OnePoleSmoother::new(gain_lin, config.smoothing_ms, sr),
            smooth_bypass: OnePoleSmoother::new(bypass_val, config.smoothing_ms, sr),
            processed_frames: 0,
            peak_input_abs: 0.0,
            peak_output_abs: 0.0,
            limiter_clip_count: 0,
            sanitized_non_finite_count: 0,
            dc_blocker_energy: 0.0,
        })
    }

    pub fn from_preset(
        preset: RingHilbertPreset,
        sample_rate_hz: f64,
    ) -> Result<Self, RingHilbertError> {
        let cfg = RingHilbertConfig::from_preset(preset, sample_rate_hz);
        Self::new(cfg)
    }

    pub fn config(&self) -> RingHilbertConfig {
        self.config
    }

    pub fn update_config(&mut self, config: RingHilbertConfig) -> Result<(), RingHilbertError> {
        config.validate()?;
        let sr = config.sample_rate_hz;
        self.dc_left.update_sample_rate(sr);
        self.dc_right.update_sample_rate(sr);
        self.damp_left.set_cutoff(config.damping_hz, sr);
        self.damp_right.set_cutoff(config.damping_hz, sr);
        self.smooth_carrier_hz.set_time_ms(config.smoothing_ms, sr);
        self.smooth_mix.set_time_ms(config.smoothing_ms, sr);
        self.smooth_blend.set_time_ms(config.smoothing_ms, sr);
        self.smooth_drive.set_time_ms(config.smoothing_ms, sr);
        self.smooth_gain.set_time_ms(config.smoothing_ms, sr);
        self.smooth_bypass.set_time_ms(config.smoothing_ms, sr);
        self.smooth_carrier_hz.set_target(config.carrier_hz);
        self.smooth_mix.set_target(config.mix);
        self.smooth_blend.set_target(config.shift_ring_blend);
        self.smooth_drive
            .set_target(db_to_linear_f64(config.diode_drive_db));
        self.smooth_gain
            .set_target(db_to_linear_f64(config.output_gain_db));
        self.smooth_bypass
            .set_target(if config.bypassed { 0.0 } else { 1.0 });
        self.config = config;
        Ok(())
    }

    pub fn set_carrier_hz(&mut self, carrier_hz: f64) -> Result<(), RingHilbertError> {
        let mut next = self.config;
        next.carrier_hz = carrier_hz;
        self.update_config(next)
    }

    pub fn set_mode(&mut self, mode: ModulationMode) {
        self.config.mode = mode;
    }

    pub fn set_bypassed(&mut self, bypassed: bool) {
        self.config.bypassed = bypassed;
        self.smooth_bypass
            .set_target(if bypassed { 0.0 } else { 1.0 });
    }

    pub fn reset(&mut self) {
        self.hilbert_left.reset();
        self.hilbert_right.reset();
        self.dc_left.reset();
        self.dc_right.reset();
        self.damp_left.reset();
        self.damp_right.reset();
        self.carrier_phase = 0.0;
        self.feedback_left = 0.0;
        self.feedback_right = 0.0;
        self.smooth_carrier_hz.snap(self.config.carrier_hz);
        self.smooth_mix.snap(self.config.mix);
        self.smooth_blend.snap(self.config.shift_ring_blend);
        self.smooth_drive
            .snap(db_to_linear_f64(self.config.diode_drive_db));
        self.smooth_gain
            .snap(db_to_linear_f64(self.config.output_gain_db));
        self.smooth_bypass
            .snap(if self.config.bypassed { 0.0 } else { 1.0 });
        self.processed_frames = 0;
        self.peak_input_abs = 0.0;
        self.peak_output_abs = 0.0;
        self.limiter_clip_count = 0;
        self.sanitized_non_finite_count = 0;
        self.dc_blocker_energy = 0.0;
    }

    pub fn process_frame(&mut self, left: f64, right: f64) -> (f64, f64) {
        let (in_l, clean_l) = sanitize_f64(left);
        let (in_r, clean_r) = sanitize_f64(right);
        if !clean_l {
            self.sanitized_non_finite_count = self.sanitized_non_finite_count.saturating_add(1);
        }
        if !clean_r {
            self.sanitized_non_finite_count = self.sanitized_non_finite_count.saturating_add(1);
        }

        let input_peak = abs_f64(in_l).max(abs_f64(in_r));
        if input_peak > self.peak_input_abs {
            self.peak_input_abs = input_peak;
        }

        let carrier_hz = clamp_f64(
            self.smooth_carrier_hz.next(),
            MIN_CARRIER_HZ,
            self.config.sample_rate_hz * 0.45,
        );
        let mix = clamp_f64(self.smooth_mix.next(), 0.0, 1.0);
        let blend = clamp_f64(self.smooth_blend.next(), 0.0, 1.0);
        let drive = self.smooth_drive.next();
        let out_gain = self.smooth_gain.next();
        let active_amount = clamp_f64(self.smooth_bypass.next(), 0.0, 1.0);

        let fb_l = self.damp_left.process(
            self.config.feedback * self.feedback_left
                + self.config.cross_feedback * self.feedback_right,
        );
        let fb_r = self.damp_right.process(
            self.config.feedback * self.feedback_right
                + self.config.cross_feedback * self.feedback_left,
        );

        let sum_l = in_l + fb_l;
        let sum_r = in_r + fb_r;

        let (i_l, q_l) = self.hilbert_left.process(sum_l);
        let (i_r, q_r) = self.hilbert_right.process(sum_r);

        let phase_l = self.carrier_phase;
        let phase_r = wrap_phase_unit(phase_l + self.config.stereo_phase_deg / 360.0);
        let (sin_l, cos_l) = evaluate_carrier_quadrature(self.config.waveform, phase_l);
        let (sin_r, cos_r) = evaluate_carrier_quadrature(self.config.waveform, phase_r);

        let ring_l = sum_l * cos_l;
        let ring_r = sum_r * cos_r;
        let usb_l = i_l * cos_l - q_l * sin_l;
        let usb_r = i_r * cos_r - q_r * sin_r;
        let lsb_l = i_l * cos_l + q_l * sin_l;
        let lsb_r = i_r * cos_r + q_r * sin_r;

        let (mut mod_l, mut mod_r) = match self.config.mode {
            ModulationMode::RingClassic => (ring_l, ring_r),
            ModulationMode::UpperSidebandShift => (usb_l, usb_r),
            ModulationMode::LowerSidebandShift => (lsb_l, lsb_r),
            ModulationMode::BipolarStereoShift => (usb_l, lsb_r),
            ModulationMode::HybridRingShift => (
                ring_l + blend * (usb_l - ring_l),
                ring_r + blend * (usb_r - ring_r),
            ),
        };

        if drive > 1.0001 {
            let norm = tanh_f64(drive);
            if norm > 1.0e-9 {
                mod_l = tanh_f64(mod_l * drive) / norm;
                mod_r = tanh_f64(mod_r * drive) / norm;
            }
        }

        let dc_out_l = self.dc_left.process(mod_l);
        let dc_out_r = self.dc_right.process(mod_r);
        self.dc_blocker_energy = flush_denormal_f64(
            0.999 * self.dc_blocker_energy + 0.001 * (dc_out_l * dc_out_l + dc_out_r * dc_out_r),
        );

        let raw_fb_l = tanh_f64(dc_out_l);
        let raw_fb_r = tanh_f64(dc_out_r);
        self.feedback_left = flush_denormal_f64(raw_fb_l);
        self.feedback_right = flush_denormal_f64(raw_fb_r);

        let (dry_w, wet_w) = match self.config.mix_law {
            MixLaw::Linear => (1.0 - mix, mix),
            MixLaw::EqualPower => sin_cos_unit_f64(mix * 0.25),
        };
        let (dry_gain, wet_gain) = match self.config.mix_law {
            MixLaw::Linear => (dry_w, wet_w),
            MixLaw::EqualPower => (wet_w, dry_w),
        };

        let mixed_l = (in_l * dry_gain + dc_out_l * wet_gain) * out_gain;
        let mixed_r = (in_r * dry_gain + dc_out_r * wet_gain) * out_gain;

        let blended_l = in_l + active_amount * (mixed_l - in_l);
        let blended_r = in_r + active_amount * (mixed_r - in_r);

        let (out_l, clipped_l) = soft_limit_sample(blended_l);
        let (out_r, clipped_r) = soft_limit_sample(blended_r);
        if clipped_l || clipped_r {
            self.limiter_clip_count = self.limiter_clip_count.saturating_add(1);
        }

        let output_peak = abs_f64(out_l).max(abs_f64(out_r));
        if output_peak > self.peak_output_abs {
            self.peak_output_abs = output_peak;
        }

        self.carrier_phase =
            wrap_phase_unit(self.carrier_phase + carrier_hz / self.config.sample_rate_hz);
        self.processed_frames = self.processed_frames.saturating_add(1);

        (flush_denormal_f64(out_l), flush_denormal_f64(out_r))
    }

    pub fn process_block_f32(
        &mut self,
        in_left: &[f32],
        in_right: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<(), RingHilbertError> {
        if in_left.is_empty() {
            return Err(RingHilbertError::EmptyBuffer);
        }
        if in_left.len() != in_right.len()
            || in_left.len() != out_left.len()
            || in_left.len() != out_right.len()
        {
            return Err(RingHilbertError::BufferLengthMismatch);
        }
        let len = in_left.len();
        for idx in 0..len {
            let (l, r) = self.process_frame(f64::from(in_left[idx]), f64::from(in_right[idx]));
            out_left[idx] = l as f32;
            out_right[idx] = r as f32;
        }
        Ok(())
    }

    pub fn telemetry(&self) -> RingHilbertTelemetry {
        RingHilbertTelemetry {
            processed_frames: self.processed_frames,
            active_carrier_hz: self.smooth_carrier_hz.current,
            peak_input_abs: self.peak_input_abs,
            peak_output_abs: self.peak_output_abs,
            limiter_clip_count: self.limiter_clip_count,
            sanitized_non_finite_count: self.sanitized_non_finite_count,
            dc_blocker_energy: self.dc_blocker_energy,
            state_digest_fnv1a64: self.state_digest(),
        }
    }

    pub fn state_digest(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        fnv_update_f64(&mut hash, self.carrier_phase);
        fnv_update_f64(&mut hash, self.feedback_left);
        fnv_update_f64(&mut hash, self.feedback_right);
        fnv_update_u64(&mut hash, self.processed_frames);
        fnv_update_u64(&mut hash, self.limiter_clip_count);
        fnv_update_u64(&mut hash, self.sanitized_non_finite_count);
        self.hilbert_left.digest(&mut hash);
        self.hilbert_right.digest(&mut hash);
        self.dc_left.digest(&mut hash);
        self.dc_right.digest(&mut hash);
        self.damp_left.digest(&mut hash);
        self.damp_right.digest(&mut hash);
        self.smooth_carrier_hz.digest(&mut hash);
        self.smooth_mix.digest(&mut hash);
        self.smooth_blend.digest(&mut hash);
        self.smooth_drive.digest(&mut hash);
        self.smooth_gain.digest(&mut hash);
        self.smooth_bypass.digest(&mut hash);
        hash
    }
}

fn evaluate_carrier_quadrature(waveform: CarrierWaveform, phase_unit: f64) -> (f64, f64) {
    let (s, c) = sin_cos_unit_f64(phase_unit);
    match waveform {
        CarrierWaveform::Sine => (s, c),
        CarrierWaveform::Triangle => (
            triangle_from_unit_phase(phase_unit),
            triangle_from_unit_phase(wrap_phase_unit(phase_unit + 0.25)),
        ),
        CarrierWaveform::WarmTube => (
            tanh_f64(s * 1.45) / tanh_f64(1.45),
            tanh_f64(c * 1.45) / tanh_f64(1.45),
        ),
        CarrierWaveform::SoftOdd => {
            let (s3, c3) = sin_cos_unit_f64(wrap_phase_unit(phase_unit * 3.0));
            let shaped_s = (s + 0.22 * s3) / 1.22;
            let shaped_c = (c - 0.22 * c3) / 1.22;
            (shaped_s, shaped_c)
        }
    }
}

fn triangle_from_unit_phase(phase_unit: f64) -> f64 {
    let p = wrap_phase_unit(phase_unit);
    if p < 0.25 {
        4.0 * p
    } else if p < 0.75 {
        2.0 - 4.0 * p
    } else {
        4.0 * p - 4.0
    }
}

fn soft_limit_sample(sample: f64) -> (f64, bool) {
    let (clean, _) = sanitize_f64(sample);
    if abs_f64(clean) <= LIMITER_CEILING {
        (clean, false)
    } else {
        let sign = if clean >= 0.0 { 1.0 } else { -1.0 };
        let excess = abs_f64(clean) - LIMITER_CEILING;
        let limited = sign * (LIMITER_CEILING + 0.15 * tanh_f64(excess / 0.15));
        (limited, true)
    }
}

fn sanitize_f64(value: f64) -> (f64, bool) {
    if value.is_finite() {
        (flush_denormal_f64(value), true)
    } else {
        (0.0, false)
    }
}

fn flush_denormal_f64(value: f64) -> f64 {
    if abs_f64(value) < DENORMAL_THRESHOLD {
        0.0
    } else {
        value
    }
}

fn clamp_f64(value: f64, min_val: f64, max_val: f64) -> f64 {
    if value < min_val {
        min_val
    } else if value > max_val {
        max_val
    } else {
        value
    }
}

fn abs_f64(value: f64) -> f64 {
    if value < 0.0 { -value } else { value }
}

fn wrap_phase_unit(phase: f64) -> f64 {
    if !phase.is_finite() {
        return 0.0;
    }
    let truncated = phase as i64 as f64;
    let mut frac = phase - truncated;
    if frac < 0.0 {
        frac += 1.0;
    }
    if frac >= 1.0 {
        frac -= 1.0;
    }
    frac
}

fn sin_cos_unit_f64(phase_unit: f64) -> (f64, f64) {
    let p = wrap_phase_unit(phase_unit);
    let angle = p * TAU_F64;
    let reduced = if angle > PI_F64 {
        angle - TAU_F64
    } else {
        angle
    };
    let (s, c) = if reduced > PI_F64 * 0.5 {
        let (ts, tc) = sin_cos_quadrant(PI_F64 - reduced);
        (ts, -tc)
    } else if reduced < -PI_F64 * 0.5 {
        let (ts, tc) = sin_cos_quadrant(-PI_F64 - reduced);
        (ts, -tc)
    } else {
        sin_cos_quadrant(reduced)
    };
    (s, c)
}

fn sin_cos_quadrant(x: f64) -> (f64, f64) {
    let x2 = x * x;
    let sin_val = x
        * (1.0
            + x2 * (-1.0 / 6.0
                + x2 * (1.0 / 120.0
                    + x2 * (-1.0 / 5_040.0
                        + x2 * (1.0 / 362_880.0
                            + x2 * (-1.0 / 39_916_800.0 + x2 / 6_227_020_800.0))))));
    let cos_val = 1.0
        + x2 * (-0.5
            + x2 * (1.0 / 24.0
                + x2 * (-1.0 / 720.0
                    + x2 * (1.0 / 40_320.0
                        + x2 * (-1.0 / 3_628_800.0
                            + x2 * (1.0 / 479_001_600.0 - x2 / 87_178_291_200.0))))));
    (sin_val, cos_val)
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { 1.0e12 } else { 0.0 };
    }
    let clamped = clamp_f64(x, -80.0, 80.0);
    let scaled = clamped / LN2_F64;
    let k = if scaled >= 0.0 {
        (scaled + 0.5) as i32
    } else {
        (scaled - 0.5) as i32
    };
    let r = clamped - f64::from(k) * LN2_F64;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r2 * r2;
    let r5 = r4 * r;
    let r6 = r3 * r3;
    let poly = 1.0 + r + r2 * 0.5 + r3 / 6.0 + r4 / 24.0 + r5 / 120.0 + r6 / 720.0;
    let exp_bits = ((1023 + k) as u64) << 52;
    poly * f64::from_bits(exp_bits)
}

fn tanh_f64(x: f64) -> f64 {
    if x > 18.0 {
        return 1.0;
    }
    if x < -18.0 {
        return -1.0;
    }
    let e2x = exp_f64(2.0 * x);
    (e2x - 1.0) / (e2x + 1.0)
}

fn db_to_linear_f64(db: f64) -> f64 {
    exp_f64(db * LN10_DIV_20_F64)
}

fn fnv_update_u64(hash: &mut u64, value: u64) {
    let bytes = value.to_le_bytes();
    for byte in bytes {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn fnv_update_f64(hash: &mut u64, value: f64) {
    fnv_update_u64(hash, value.to_bits());
}

#[cfg(test)]
mod tests;
