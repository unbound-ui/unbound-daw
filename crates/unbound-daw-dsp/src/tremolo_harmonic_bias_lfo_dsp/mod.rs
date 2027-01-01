use core::error::Error;
use core::fmt;

const PI_F64: f64 = core::f64::consts::PI;
const TAU_F64: f64 = core::f64::consts::TAU;
const FRAC_PI_2_F64: f64 = core::f64::consts::FRAC_PI_2;
const LN_2_F64: f64 = core::f64::consts::LN_2;
const INV_LN_2_F64: f64 = core::f64::consts::LOG2_E;
const DENORMAL_FLOOR: f64 = 1.0e-30;
const MIN_SAMPLE_RATE: f64 = 8_000.0;
const MAX_SAMPLE_RATE: f64 = 384_000.0;
const MIN_CROSSOVER_HZ: f64 = 80.0;
const MAX_CROSSOVER_HZ: f64 = 8_000.0;
const MIN_LFO_RATE_HZ: f64 = 0.05;
const MAX_LFO_RATE_HZ: f64 = 40.0;
const MIN_TEMPO_BPM: f64 = 20.0;
const MAX_TEMPO_BPM: f64 = 300.0;
const MIN_PULSE_WIDTH: f64 = 0.05;
const MAX_PULSE_WIDTH: f64 = 0.95;
const MIN_BAND_BALANCE_DB: f64 = -12.0;
const MAX_BAND_BALANCE_DB: f64 = 12.0;
const MIN_OUTPUT_TRIM_DB: f64 = -24.0;
const MAX_OUTPUT_TRIM_DB: f64 = 12.0;
const MIN_SMOOTHING_MS: f64 = 0.5;
const MAX_SMOOTHING_MS: f64 = 200.0;
const DEFAULT_SH_SEED: u32 = 0x5EED_CAFE;

#[inline]
fn clamp_f64(value: f64, low: f64, high: f64) -> f64 {
    if value < low {
        low
    } else if value > high {
        high
    } else {
        value
    }
}

#[inline]
fn abs_f64(value: f64) -> f64 {
    if value < 0.0 { -value } else { value }
}

#[inline]
fn sanitize_f64(value: f64, sanitized_count: &mut u64) -> f64 {
    if !value.is_finite() {
        *sanitized_count = sanitized_count.saturating_add(1);
        0.0
    } else if abs_f64(value) < DENORMAL_FLOOR {
        0.0
    } else {
        value
    }
}

#[inline]
fn flush_denormal(value: f64) -> f64 {
    if abs_f64(value) < DENORMAL_FLOOR || !value.is_finite() {
        0.0
    } else {
        value
    }
}

#[inline]
fn floor_f64(value: f64) -> f64 {
    let truncated = value as i64;
    let as_f64 = truncated as f64;
    if as_f64 > value { as_f64 - 1.0 } else { as_f64 }
}

#[inline]
fn wrap_unit_phase(phase: f64) -> f64 {
    if !phase.is_finite() {
        return 0.0;
    }
    let wrapped = phase - floor_f64(phase);
    if wrapped >= 1.0 {
        0.0
    } else if wrapped < 0.0 {
        wrapped + 1.0
    } else {
        wrapped
    }
}

#[inline]
fn sqrt_f64(value: f64) -> f64 {
    if value <= 0.0 || !value.is_finite() {
        return 0.0;
    }
    let bits = value.to_bits();
    let approx_bits = (bits >> 1) + (0x3FF0_0000_0000_0000_u64 >> 1);
    let mut x = f64::from_bits(approx_bits);
    let mut idx = 0;
    while idx < 5 {
        x = 0.5 * (x + value / x);
        idx += 1;
    }
    x
}

#[inline]
fn sin_reduced(x: f64) -> f64 {
    let x2 = x * x;
    let x3 = x2 * x;
    let x5 = x3 * x2;
    let x7 = x5 * x2;
    let x9 = x7 * x2;
    let x11 = x9 * x2;
    x - x3 / 6.0 + x5 / 120.0 - x7 / 5_040.0 + x9 / 362_880.0 - x11 / 39_916_800.0
}

#[inline]
fn cos_reduced(x: f64) -> f64 {
    let x2 = x * x;
    let x4 = x2 * x2;
    let x6 = x4 * x2;
    let x8 = x6 * x2;
    let x10 = x8 * x2;
    1.0 - x2 / 2.0 + x4 / 24.0 - x6 / 720.0 + x8 / 40_320.0 - x10 / 3_628_800.0
}

#[inline]
fn sin_cos_f64(angle: f64) -> (f64, f64) {
    let turns = floor_f64(angle / TAU_F64);
    let mut r = angle - turns * TAU_F64;
    if r > PI_F64 {
        r -= TAU_F64;
    }
    if r > FRAC_PI_2_F64 {
        let m = PI_F64 - r;
        (sin_reduced(m), -cos_reduced(m))
    } else if r < -FRAC_PI_2_F64 {
        let m = -PI_F64 - r;
        (sin_reduced(m), -cos_reduced(m))
    } else {
        (sin_reduced(r), cos_reduced(r))
    }
}

#[inline]
fn tan_f64(angle: f64) -> f64 {
    let (s, c) = sin_cos_f64(angle);
    let safe_c = if abs_f64(c) < 1.0e-9 {
        if c < 0.0 { -1.0e-9 } else { 1.0e-9 }
    } else {
        c
    };
    s / safe_c
}

#[inline]
fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let clamped = clamp_f64(x, -700.0, 700.0);
    let k_f = floor_f64(clamped * INV_LN_2_F64 + 0.5);
    let k = k_f as i64;
    let r = clamped - k_f * LN_2_F64;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r3 * r;
    let r5 = r4 * r;
    let r6 = r5 * r;
    let poly = 1.0 + r + r2 * 0.5 + r3 / 6.0 + r4 / 24.0 + r5 / 120.0 + r6 / 720.0;
    let exp_bits = ((k + 1023) as u64) << 52;
    poly * f64::from_bits(exp_bits)
}

#[inline]
fn tanh_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x > 4.5 {
        1.0
    } else if x < -4.5 {
        -1.0
    } else {
        let x2 = x * x;
        let num = x * (135_135.0 + x2 * (17_325.0 + x2 * (378.0 + x2)));
        let den = 135_135.0 + x2 * (62_370.0 + x2 * (3_150.0 + x2 * 28.0));
        num / den
    }
}

#[inline]
fn db_to_linear(db: f64) -> f64 {
    exp_f64(db * 0.115_129_254_649_702_29)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TremoloBiasError {
    InvalidSampleRate,
    InvalidCrossoverFreq,
    InvalidLfoRateHz,
    InvalidDepth,
    InvalidStereoPhaseDeg,
    InvalidHarmonicSkewDeg,
    InvalidBiasDrive,
    InvalidBiasAsymmetry,
    InvalidWaveformMorph,
    InvalidPulseWidth,
    InvalidBandBalanceDb,
    InvalidMix,
    InvalidOutputTrimDb,
    InvalidSmoothingMs,
    InvalidTempoBpm,
    InvalidChannelCount,
    BufferLengthMismatch,
}

impl TremoloBiasError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 至 384000 Hz 之间。",
            Self::InvalidCrossoverFreq => {
                "分频频率无效，必须在 80 Hz 至 8000 Hz 之间且低于奈奎斯特安全上限。"
            }
            Self::InvalidLfoRateHz => "低频振荡器频率无效，必须在 0.05 Hz 至 40 Hz 之间。",
            Self::InvalidDepth => "颤音调制深度无效，必须在 0.0 至 1.0 之间。",
            Self::InvalidStereoPhaseDeg => "立体声相位偏移无效，必须在 0.0 至 360.0 度之间。",
            Self::InvalidHarmonicSkewDeg => {
                "双频段谐波相位偏斜无效，必须在 -180.0 至 180.0 度之间。"
            }
            Self::InvalidBiasDrive => "电子管偏置驱动量无效，必须在 0.0 至 1.0 之间。",
            Self::InvalidBiasAsymmetry => "偏置非对称系数无效，必须在 -1.0 至 1.0 之间。",
            Self::InvalidWaveformMorph => "波形变形参数无效，必须在 0.0 至 1.0 之间。",
            Self::InvalidPulseWidth => "脉冲宽度无效，必须在 0.05 至 0.95 之间。",
            Self::InvalidBandBalanceDb => "高低频段平衡增益无效，必须在 -12.0 dB 至 12.0 dB 之间。",
            Self::InvalidMix => "干湿比参数无效，必须在 0.0 至 1.0 之间。",
            Self::InvalidOutputTrimDb => "输出微调增益无效，必须在 -24.0 dB 至 12.0 dB 之间。",
            Self::InvalidSmoothingMs => "参数平滑时间无效，必须在 0.5 ms 至 200.0 ms 之间。",
            Self::InvalidTempoBpm => "工程速度无效，必须在 20.0 BPM 至 300.0 BPM 之间。",
            Self::InvalidChannelCount => "交错缓冲区声道数无效，仅支持立体声 2 声道。",
            Self::BufferLengthMismatch => {
                "左右声道缓冲区长度不一致或交错缓冲区长度不是声道数的整数倍。"
            }
        }
    }
}

impl fmt::Display for TremoloBiasError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for TremoloBiasError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TremoloTopology {
    AmplitudeClassic,
    HarmonicDualBand,
    BiasTubeHarmonic,
    CrossPhaseStereo,
    SwirlQuadBand,
}

impl TremoloTopology {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AmplitudeClassic => "经典幅度颤音",
            Self::HarmonicDualBand => "双频段谐波颤音",
            Self::BiasTubeHarmonic => "电子管偏置谐波颤音",
            Self::CrossPhaseStereo => "立体声相位交叉颤音",
            Self::SwirlQuadBand => "四相交错双频旋涡",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LfoShape {
    Sine,
    Triangle,
    SawUp,
    SawDown,
    Pulse,
    VintageOptical,
    SampleHold,
}

impl LfoShape {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Sine => "正弦波",
            Self::Triangle => "三角波",
            Self::SawUp => "上升锯齿波",
            Self::SawDown => "下降锯齿波",
            Self::Pulse => "可变脉宽脉冲波",
            Self::VintageOptical => "复古光电管曲线",
            Self::SampleHold => "确定性采样保持",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TempoSyncDivision {
    Free,
    Whole,
    Half,
    Quarter,
    QuarterDotted,
    Eighth,
    EighthTriplet,
    EighthDotted,
    Sixteenth,
    SixteenthTriplet,
}

impl TempoSyncDivision {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Free => "自由频率",
            Self::Whole => "全音符",
            Self::Half => "二分音符",
            Self::Quarter => "四分音符",
            Self::QuarterDotted => "附点四分音符",
            Self::Eighth => "八分音符",
            Self::EighthTriplet => "八分三连音",
            Self::EighthDotted => "附点八分音符",
            Self::Sixteenth => "十六分音符",
            Self::SixteenthTriplet => "十六分三连音",
        }
    }

    pub fn beats_per_cycle(self) -> Option<f64> {
        match self {
            Self::Free => None,
            Self::Whole => Some(4.0),
            Self::Half => Some(2.0),
            Self::Quarter => Some(1.0),
            Self::QuarterDotted => Some(1.5),
            Self::Eighth => Some(0.5),
            Self::EighthTriplet => Some(1.0 / 3.0),
            Self::EighthDotted => Some(0.75),
            Self::Sixteenth => Some(0.25),
            Self::SixteenthTriplet => Some(1.0 / 6.0),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrossoverSlope {
    FirstOrder6dB,
    LinkwitzRiley12dB,
    LinkwitzRiley24dB,
}

impl CrossoverSlope {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FirstOrder6dB => "一阶 6 dB/oct",
            Self::LinkwitzRiley12dB => "二阶 LR 12 dB/oct",
            Self::LinkwitzRiley24dB => "四阶 LR 24 dB/oct",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TremoloPreset {
    ClassicBrownface,
    WideOpticalStereo,
    WarmTubeBias,
    DeepChopperSync,
    SubtleMasteringMotion,
}

impl TremoloPreset {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ClassicBrownface => "经典棕面谐波颤音",
            Self::WideOpticalStereo => "宽声场光电立体声颤音",
            Self::WarmTubeBias => "温暖电子管偏置脉动",
            Self::DeepChopperSync => "节奏切片同步颤音",
            Self::SubtleMasteringMotion => "微动母带呼吸感",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TremoloBiasConfig {
    pub sample_rate: f64,
    pub topology: TremoloTopology,
    pub crossover_slope: CrossoverSlope,
    pub crossover_hz: f64,
    pub lfo_rate_hz: f64,
    pub tempo_sync: TempoSyncDivision,
    pub tempo_bpm: f64,
    pub lfo_shape: LfoShape,
    pub waveform_morph: f64,
    pub pulse_width: f64,
    pub depth_low: f64,
    pub depth_high: f64,
    pub stereo_phase_deg: f64,
    pub harmonic_phase_skew_deg: f64,
    pub bias_drive: f64,
    pub bias_asymmetry: f64,
    pub band_balance_db: f64,
    pub mix: f64,
    pub output_trim_db: f64,
    pub smoothing_ms: f64,
    pub bypassed: bool,
}

impl Default for TremoloBiasConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48_000.0,
            topology: TremoloTopology::HarmonicDualBand,
            crossover_slope: CrossoverSlope::LinkwitzRiley24dB,
            crossover_hz: 650.0,
            lfo_rate_hz: 3.5,
            tempo_sync: TempoSyncDivision::Free,
            tempo_bpm: 120.0,
            lfo_shape: LfoShape::Sine,
            waveform_morph: 0.0,
            pulse_width: 0.5,
            depth_low: 0.65,
            depth_high: 0.75,
            stereo_phase_deg: 90.0,
            harmonic_phase_skew_deg: 0.0,
            bias_drive: 0.25,
            bias_asymmetry: 0.15,
            band_balance_db: 0.0,
            mix: 1.0,
            output_trim_db: 0.0,
            smoothing_ms: 12.0,
            bypassed: false,
        }
    }
}

impl TremoloBiasConfig {
    pub fn from_preset(preset: TremoloPreset, sample_rate: f64) -> Self {
        let mut cfg = Self::default();
        cfg.sample_rate = sample_rate;
        match preset {
            TremoloPreset::ClassicBrownface => {
                cfg.topology = TremoloTopology::HarmonicDualBand;
                cfg.crossover_slope = CrossoverSlope::FirstOrder6dB;
                cfg.crossover_hz = 520.0;
                cfg.lfo_rate_hz = 4.2;
                cfg.lfo_shape = LfoShape::Sine;
                cfg.depth_low = 0.68;
                cfg.depth_high = 0.72;
                cfg.stereo_phase_deg = 0.0;
                cfg.harmonic_phase_skew_deg = 0.0;
                cfg.bias_drive = 0.22;
                cfg.bias_asymmetry = 0.18;
                cfg.band_balance_db = 0.0;
                cfg.mix = 1.0;
            }
            TremoloPreset::WideOpticalStereo => {
                cfg.topology = TremoloTopology::SwirlQuadBand;
                cfg.crossover_slope = CrossoverSlope::LinkwitzRiley24dB;
                cfg.crossover_hz = 780.0;
                cfg.lfo_rate_hz = 2.6;
                cfg.lfo_shape = LfoShape::VintageOptical;
                cfg.waveform_morph = 0.35;
                cfg.depth_low = 0.55;
                cfg.depth_high = 0.85;
                cfg.stereo_phase_deg = 120.0;
                cfg.harmonic_phase_skew_deg = 90.0;
                cfg.bias_drive = 0.18;
                cfg.bias_asymmetry = 0.1;
                cfg.band_balance_db = 0.5;
                cfg.mix = 0.85;
            }
            TremoloPreset::WarmTubeBias => {
                cfg.topology = TremoloTopology::BiasTubeHarmonic;
                cfg.crossover_slope = CrossoverSlope::LinkwitzRiley12dB;
                cfg.crossover_hz = 420.0;
                cfg.lfo_rate_hz = 2.9;
                cfg.lfo_shape = LfoShape::Sine;
                cfg.waveform_morph = 0.2;
                cfg.depth_low = 0.5;
                cfg.depth_high = 0.65;
                cfg.stereo_phase_deg = 45.0;
                cfg.harmonic_phase_skew_deg = 25.0;
                cfg.bias_drive = 0.62;
                cfg.bias_asymmetry = 0.42;
                cfg.band_balance_db = -0.5;
                cfg.mix = 0.9;
            }
            TremoloPreset::DeepChopperSync => {
                cfg.topology = TremoloTopology::CrossPhaseStereo;
                cfg.crossover_slope = CrossoverSlope::LinkwitzRiley24dB;
                cfg.crossover_hz = 950.0;
                cfg.tempo_sync = TempoSyncDivision::Sixteenth;
                cfg.tempo_bpm = 124.0;
                cfg.lfo_shape = LfoShape::Pulse;
                cfg.pulse_width = 0.42;
                cfg.waveform_morph = 0.15;
                cfg.depth_low = 0.85;
                cfg.depth_high = 0.95;
                cfg.stereo_phase_deg = 180.0;
                cfg.harmonic_phase_skew_deg = 0.0;
                cfg.bias_drive = 0.1;
                cfg.bias_asymmetry = 0.0;
                cfg.smoothing_ms = 4.0;
                cfg.mix = 1.0;
            }
            TremoloPreset::SubtleMasteringMotion => {
                cfg.topology = TremoloTopology::HarmonicDualBand;
                cfg.crossover_slope = CrossoverSlope::LinkwitzRiley24dB;
                cfg.crossover_hz = 1_100.0;
                cfg.lfo_rate_hz = 0.85;
                cfg.lfo_shape = LfoShape::Triangle;
                cfg.waveform_morph = 0.6;
                cfg.depth_low = 0.12;
                cfg.depth_high = 0.18;
                cfg.stereo_phase_deg = 180.0;
                cfg.harmonic_phase_skew_deg = 45.0;
                cfg.bias_drive = 0.08;
                cfg.bias_asymmetry = 0.05;
                cfg.band_balance_db = 0.0;
                cfg.mix = 0.45;
            }
        }
        cfg
    }

    pub fn validate(&self) -> Result<(), TremoloBiasError> {
        if !self.sample_rate.is_finite()
            || self.sample_rate < MIN_SAMPLE_RATE
            || self.sample_rate > MAX_SAMPLE_RATE
        {
            return Err(TremoloBiasError::InvalidSampleRate);
        }
        let max_safe_xover = (self.sample_rate * 0.42).min(MAX_CROSSOVER_HZ);
        if !self.crossover_hz.is_finite()
            || self.crossover_hz < MIN_CROSSOVER_HZ
            || self.crossover_hz > max_safe_xover
        {
            return Err(TremoloBiasError::InvalidCrossoverFreq);
        }
        if !self.lfo_rate_hz.is_finite()
            || self.lfo_rate_hz < MIN_LFO_RATE_HZ
            || self.lfo_rate_hz > MAX_LFO_RATE_HZ
        {
            return Err(TremoloBiasError::InvalidLfoRateHz);
        }
        if !self.tempo_bpm.is_finite()
            || self.tempo_bpm < MIN_TEMPO_BPM
            || self.tempo_bpm > MAX_TEMPO_BPM
        {
            return Err(TremoloBiasError::InvalidTempoBpm);
        }
        if !self.depth_low.is_finite()
            || self.depth_low < 0.0
            || self.depth_low > 1.0
            || !self.depth_high.is_finite()
            || self.depth_high < 0.0
            || self.depth_high > 1.0
        {
            return Err(TremoloBiasError::InvalidDepth);
        }
        if !self.stereo_phase_deg.is_finite()
            || self.stereo_phase_deg < 0.0
            || self.stereo_phase_deg > 360.0
        {
            return Err(TremoloBiasError::InvalidStereoPhaseDeg);
        }
        if !self.harmonic_phase_skew_deg.is_finite()
            || self.harmonic_phase_skew_deg < -180.0
            || self.harmonic_phase_skew_deg > 180.0
        {
            return Err(TremoloBiasError::InvalidHarmonicSkewDeg);
        }
        if !self.bias_drive.is_finite() || self.bias_drive < 0.0 || self.bias_drive > 1.0 {
            return Err(TremoloBiasError::InvalidBiasDrive);
        }
        if !self.bias_asymmetry.is_finite()
            || self.bias_asymmetry < -1.0
            || self.bias_asymmetry > 1.0
        {
            return Err(TremoloBiasError::InvalidBiasAsymmetry);
        }
        if !self.waveform_morph.is_finite()
            || self.waveform_morph < 0.0
            || self.waveform_morph > 1.0
        {
            return Err(TremoloBiasError::InvalidWaveformMorph);
        }
        if !self.pulse_width.is_finite()
            || self.pulse_width < MIN_PULSE_WIDTH
            || self.pulse_width > MAX_PULSE_WIDTH
        {
            return Err(TremoloBiasError::InvalidPulseWidth);
        }
        if !self.band_balance_db.is_finite()
            || self.band_balance_db < MIN_BAND_BALANCE_DB
            || self.band_balance_db > MAX_BAND_BALANCE_DB
        {
            return Err(TremoloBiasError::InvalidBandBalanceDb);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(TremoloBiasError::InvalidMix);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < MIN_OUTPUT_TRIM_DB
            || self.output_trim_db > MAX_OUTPUT_TRIM_DB
        {
            return Err(TremoloBiasError::InvalidOutputTrimDb);
        }
        if !self.smoothing_ms.is_finite()
            || self.smoothing_ms < MIN_SMOOTHING_MS
            || self.smoothing_ms > MAX_SMOOTHING_MS
        {
            return Err(TremoloBiasError::InvalidSmoothingMs);
        }
        Ok(())
    }

    pub fn effective_rate_hz(&self) -> f64 {
        match self.tempo_sync.beats_per_cycle() {
            Some(beats) => {
                let hz = (self.tempo_bpm / 60.0) / beats;
                clamp_f64(hz, MIN_LFO_RATE_HZ, MAX_LFO_RATE_HZ)
            }
            None => clamp_f64(self.lfo_rate_hz, MIN_LFO_RATE_HZ, MAX_LFO_RATE_HZ),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct OnePoleSmoother {
    current: f64,
    coeff: f64,
}

impl OnePoleSmoother {
    fn new(initial: f64, smoothing_ms: f64, sample_rate: f64) -> Self {
        let mut s = Self {
            current: initial,
            coeff: 0.0,
        };
        s.update_time(smoothing_ms, sample_rate);
        s
    }

    fn update_time(&mut self, smoothing_ms: f64, sample_rate: f64) {
        let tau = (smoothing_ms * 0.001).max(0.000_1);
        let c = exp_f64(-1.0 / (tau * sample_rate.max(MIN_SAMPLE_RATE)));
        self.coeff = clamp_f64(c, 0.0, 0.999_99);
    }

    #[inline]
    fn next_value(&mut self, target: f64) -> f64 {
        self.current = flush_denormal(target + self.coeff * (self.current - target));
        self.current
    }

    fn reset(&mut self, value: f64) {
        self.current = value;
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct DcBlocker {
    prev_in: f64,
    prev_out: f64,
    pole: f64,
}

impl DcBlocker {
    fn new(sample_rate: f64) -> Self {
        let pole = clamp_f64(
            exp_f64(-TAU_F64 * 12.0 / sample_rate.max(MIN_SAMPLE_RATE)),
            0.9,
            0.999_9,
        );
        Self {
            prev_in: 0.0,
            prev_out: 0.0,
            pole,
        }
    }

    #[inline]
    fn process(&mut self, input: f64) -> f64 {
        let y = flush_denormal(input - self.prev_in + self.pole * self.prev_out);
        self.prev_in = input;
        self.prev_out = y;
        y
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    fn butterworth_lp2(freq_hz: f64, sample_rate: f64) -> Self {
        let omega = PI_F64 * clamp_f64(freq_hz, 20.0, sample_rate * 0.45) / sample_rate;
        let k = tan_f64(omega);
        let k2 = k * k;
        let sqrt2 = sqrt_f64(2.0);
        let norm = 1.0 / (1.0 + sqrt2 * k + k2);
        Self {
            b0: k2 * norm,
            b1: 2.0 * k2 * norm,
            b2: k2 * norm,
            a1: 2.0 * (k2 - 1.0) * norm,
            a2: (1.0 - sqrt2 * k + k2) * norm,
        }
    }

    fn butterworth_hp2(freq_hz: f64, sample_rate: f64) -> Self {
        let omega = PI_F64 * clamp_f64(freq_hz, 20.0, sample_rate * 0.45) / sample_rate;
        let k = tan_f64(omega);
        let k2 = k * k;
        let sqrt2 = sqrt_f64(2.0);
        let norm = 1.0 / (1.0 + sqrt2 * k + k2);
        Self {
            b0: norm,
            b1: -2.0 * norm,
            b2: norm,
            a1: 2.0 * (k2 - 1.0) * norm,
            a2: (1.0 - sqrt2 * k + k2) * norm,
        }
    }

    fn lr2_lp(freq_hz: f64, sample_rate: f64) -> Self {
        let omega = PI_F64 * clamp_f64(freq_hz, 20.0, sample_rate * 0.45) / sample_rate;
        let k = tan_f64(omega);
        let k2 = k * k;
        let norm = 1.0 / (1.0 + 2.0 * k + k2);
        Self {
            b0: k2 * norm,
            b1: 2.0 * k2 * norm,
            b2: k2 * norm,
            a1: 2.0 * (k2 - 1.0) * norm,
            a2: (1.0 - 2.0 * k + k2) * norm,
        }
    }

    fn lr2_hp(freq_hz: f64, sample_rate: f64) -> Self {
        let omega = PI_F64 * clamp_f64(freq_hz, 20.0, sample_rate * 0.45) / sample_rate;
        let k = tan_f64(omega);
        let k2 = k * k;
        let norm = 1.0 / (1.0 + 2.0 * k + k2);
        Self {
            b0: norm,
            b1: -2.0 * norm,
            b2: norm,
            a1: 2.0 * (k2 - 1.0) * norm,
            a2: (1.0 - 2.0 * k + k2) * norm,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn new() -> Self {
        Self { z1: 0.0, z2: 0.0 }
    }

    #[inline]
    fn process(&mut self, input: f64, c: BiquadCoeffs) -> f64 {
        let y = flush_denormal(c.b0 * input + self.z1);
        self.z1 = flush_denormal(c.b1 * input - c.a1 * y + self.z2);
        self.z2 = flush_denormal(c.b2 * input - c.a2 * y);
        y
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct DualBandCrossover {
    slope: CrossoverSlope,
    lp1_a: BiquadCoeffs,
    lp1_b: BiquadCoeffs,
    hp1_a: BiquadCoeffs,
    hp1_b: BiquadCoeffs,
    lp2: BiquadCoeffs,
    hp2: BiquadCoeffs,
    one_pole_a: f64,
    state_lp_a: BiquadState,
    state_lp_b: BiquadState,
    state_hp_a: BiquadState,
    state_hp_b: BiquadState,
    state_one_pole: f64,
}

impl DualBandCrossover {
    fn new(slope: CrossoverSlope, freq_hz: f64, sample_rate: f64) -> Self {
        let lp4 = BiquadCoeffs::butterworth_lp2(freq_hz, sample_rate);
        let hp4 = BiquadCoeffs::butterworth_hp2(freq_hz, sample_rate);
        let lp2 = BiquadCoeffs::lr2_lp(freq_hz, sample_rate);
        let hp2 = BiquadCoeffs::lr2_hp(freq_hz, sample_rate);
        let one_pole_a = exp_f64(-TAU_F64 * freq_hz / sample_rate.max(MIN_SAMPLE_RATE));
        Self {
            slope,
            lp1_a: lp4,
            lp1_b: lp4,
            hp1_a: hp4,
            hp1_b: hp4,
            lp2,
            hp2,
            one_pole_a: clamp_f64(one_pole_a, 0.0, 0.999_9),
            state_lp_a: BiquadState::new(),
            state_lp_b: BiquadState::new(),
            state_hp_a: BiquadState::new(),
            state_hp_b: BiquadState::new(),
            state_one_pole: 0.0,
        }
    }

    fn update(&mut self, slope: CrossoverSlope, freq_hz: f64, sample_rate: f64) {
        self.slope = slope;
        let lp4 = BiquadCoeffs::butterworth_lp2(freq_hz, sample_rate);
        let hp4 = BiquadCoeffs::butterworth_hp2(freq_hz, sample_rate);
        self.lp1_a = lp4;
        self.lp1_b = lp4;
        self.hp1_a = hp4;
        self.hp1_b = hp4;
        self.lp2 = BiquadCoeffs::lr2_lp(freq_hz, sample_rate);
        self.hp2 = BiquadCoeffs::lr2_hp(freq_hz, sample_rate);
        let one_pole_a = exp_f64(-TAU_F64 * freq_hz / sample_rate.max(MIN_SAMPLE_RATE));
        self.one_pole_a = clamp_f64(one_pole_a, 0.0, 0.999_9);
    }

    #[inline]
    fn split(&mut self, input: f64) -> (f64, f64) {
        match self.slope {
            CrossoverSlope::FirstOrder6dB => {
                let low = flush_denormal(
                    (1.0 - self.one_pole_a) * input + self.one_pole_a * self.state_one_pole,
                );
                self.state_one_pole = low;
                (low, input - low)
            }
            CrossoverSlope::LinkwitzRiley12dB => {
                let low = self.state_lp_a.process(input, self.lp2);
                let high = -self.state_hp_a.process(input, self.hp2);
                (low, high)
            }
            CrossoverSlope::LinkwitzRiley24dB => {
                let lp_mid = self.state_lp_a.process(input, self.lp1_a);
                let low = self.state_lp_b.process(lp_mid, self.lp1_b);
                let hp_mid = self.state_hp_a.process(input, self.hp1_a);
                let high = self.state_hp_b.process(hp_mid, self.hp1_b);
                (low, high)
            }
        }
    }

    fn reset(&mut self) {
        self.state_lp_a.reset();
        self.state_lp_b.reset();
        self.state_hp_a.reset();
        self.state_hp_b.reset();
        self.state_one_pole = 0.0;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Xorshift32 {
    state: u32,
}

impl Xorshift32 {
    fn new(seed: u32) -> Self {
        let initial = if seed == 0 { DEFAULT_SH_SEED } else { seed };
        Self { state: initial }
    }

    #[inline]
    fn next_bipolar(&mut self) -> f64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.state = x;
        let normalized = (x as f64) / (u32::MAX as f64);
        normalized * 2.0 - 1.0
    }

    fn reset(&mut self, seed: u32) {
        self.state = if seed == 0 { DEFAULT_SH_SEED } else { seed };
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct LfoEngine {
    phase: f64,
    rng: Xorshift32,
    held_value: f64,
    optical_state: f64,
}

impl LfoEngine {
    fn new() -> Self {
        Self {
            phase: 0.0,
            rng: Xorshift32::new(DEFAULT_SH_SEED),
            held_value: 0.0,
            optical_state: 0.0,
        }
    }

    #[inline]
    fn advance(&mut self, rate_hz: f64, sample_rate: f64) {
        let prev = self.phase;
        let inc = clamp_f64(rate_hz / sample_rate.max(MIN_SAMPLE_RATE), 0.0, 0.25);
        let next = prev + inc;
        if next >= 1.0 {
            self.held_value = self.rng.next_bipolar();
        }
        self.phase = wrap_unit_phase(next);
    }

    #[inline]
    fn evaluate_raw(
        &mut self,
        shape: LfoShape,
        phase_offset: f64,
        pulse_width: f64,
        morph: f64,
    ) -> f64 {
        let p = wrap_unit_phase(self.phase + phase_offset);
        let base = match shape {
            LfoShape::Sine => {
                let (s, _) = sin_cos_f64(p * TAU_F64);
                s
            }
            LfoShape::Triangle => {
                if p < 0.25 {
                    4.0 * p
                } else if p < 0.75 {
                    2.0 - 4.0 * p
                } else {
                    4.0 * p - 4.0
                }
            }
            LfoShape::SawUp => 2.0 * p - 1.0,
            LfoShape::SawDown => 1.0 - 2.0 * p,
            LfoShape::Pulse => {
                let pw = clamp_f64(pulse_width, MIN_PULSE_WIDTH, MAX_PULSE_WIDTH);
                if p < pw { 1.0 } else { -1.0 }
            }
            LfoShape::VintageOptical => {
                let (s, _) = sin_cos_f64(p * TAU_F64);
                let rectified = 0.5 * (s + 1.0);
                let shaped = rectified * rectified * (3.0 - 2.0 * rectified);
                let target = shaped * 2.0 - 1.0;
                let coeff = if target > self.optical_state {
                    0.018
                } else {
                    0.006
                };
                self.optical_state =
                    flush_denormal(self.optical_state + coeff * (target - self.optical_state));
                self.optical_state
            }
            LfoShape::SampleHold => self.held_value,
        };
        let m = clamp_f64(morph, 0.0, 1.0);
        if m <= 0.0 {
            base
        } else {
            let (sine_blend, _) = sin_cos_f64(p * TAU_F64);
            let soft = tanh_f64(base * (1.0 + 2.5 * m));
            soft * (1.0 - 0.35 * m) + sine_blend * (0.35 * m)
        }
    }

    fn set_phase(&mut self, phase_norm: f64) {
        self.phase = wrap_unit_phase(phase_norm);
    }

    fn reset(&mut self) {
        self.phase = 0.0;
        self.rng.reset(DEFAULT_SH_SEED);
        self.held_value = 0.0;
        self.optical_state = 0.0;
    }
}

#[inline]
fn evaluate_bias_tube(sample: f64, drive: f64, asymmetry: f64, lfo_bipolar: f64) -> (f64, f64) {
    let d = clamp_f64(drive, 0.0, 1.0);
    if d <= 1.0e-6 {
        return (sample, 0.0);
    }
    let gain = 1.0 + d * 3.8;
    let bias_offset = asymmetry * 0.45 * (0.5 + 0.5 * lfo_bipolar) * d;
    let driven = sample * gain + bias_offset;
    let shaped = tanh_f64(driven) - tanh_f64(bias_offset);
    let compensated = shaped / tanh_f64(gain);
    (compensated, bias_offset)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TremoloTelemetry {
    pub low_gain_l: f64,
    pub low_gain_r: f64,
    pub high_gain_l: f64,
    pub high_gain_r: f64,
    pub lfo_phase_norm: f64,
    pub bias_offset: f64,
    pub peak_out: f64,
    pub processed_frames: u64,
    pub sanitized_samples: u64,
}

impl Default for TremoloTelemetry {
    fn default() -> Self {
        Self {
            low_gain_l: 1.0,
            low_gain_r: 1.0,
            high_gain_l: 1.0,
            high_gain_r: 1.0,
            lfo_phase_norm: 0.0,
            bias_offset: 0.0,
            peak_out: 0.0,
            processed_frames: 0,
            sanitized_samples: 0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct TremoloHarmonicBiasLfoDsp {
    config: TremoloBiasConfig,
    xover_l: DualBandCrossover,
    xover_r: DualBandCrossover,
    dc_l: DcBlocker,
    dc_r: DcBlocker,
    lfo: LfoEngine,
    smooth_depth_low: OnePoleSmoother,
    smooth_depth_high: OnePoleSmoother,
    smooth_stereo_phase: OnePoleSmoother,
    smooth_skew_phase: OnePoleSmoother,
    smooth_bias_drive: OnePoleSmoother,
    smooth_bias_asym: OnePoleSmoother,
    smooth_balance_lin: OnePoleSmoother,
    smooth_mix: OnePoleSmoother,
    smooth_trim_lin: OnePoleSmoother,
    smooth_active: OnePoleSmoother,
    telemetry: TremoloTelemetry,
}

impl TremoloHarmonicBiasLfoDsp {
    pub fn new(config: TremoloBiasConfig) -> Result<Self, TremoloBiasError> {
        config.validate()?;
        let sr = config.sample_rate;
        let sm = config.smoothing_ms;
        let active_init = if config.bypassed { 0.0 } else { 1.0 };
        let balance_lin = db_to_linear(config.band_balance_db);
        let trim_lin = db_to_linear(config.output_trim_db);
        Ok(Self {
            config,
            xover_l: DualBandCrossover::new(config.crossover_slope, config.crossover_hz, sr),
            xover_r: DualBandCrossover::new(config.crossover_slope, config.crossover_hz, sr),
            dc_l: DcBlocker::new(sr),
            dc_r: DcBlocker::new(sr),
            lfo: LfoEngine::new(),
            smooth_depth_low: OnePoleSmoother::new(config.depth_low, sm, sr),
            smooth_depth_high: OnePoleSmoother::new(config.depth_high, sm, sr),
            smooth_stereo_phase: OnePoleSmoother::new(config.stereo_phase_deg / 360.0, sm, sr),
            smooth_skew_phase: OnePoleSmoother::new(config.harmonic_phase_skew_deg / 360.0, sm, sr),
            smooth_bias_drive: OnePoleSmoother::new(config.bias_drive, sm, sr),
            smooth_bias_asym: OnePoleSmoother::new(config.bias_asymmetry, sm, sr),
            smooth_balance_lin: OnePoleSmoother::new(balance_lin, sm, sr),
            smooth_mix: OnePoleSmoother::new(config.mix, sm, sr),
            smooth_trim_lin: OnePoleSmoother::new(trim_lin, sm, sr),
            smooth_active: OnePoleSmoother::new(active_init, sm, sr),
            telemetry: TremoloTelemetry::default(),
        })
    }

    pub fn from_preset(preset: TremoloPreset, sample_rate: f64) -> Result<Self, TremoloBiasError> {
        Self::new(TremoloBiasConfig::from_preset(preset, sample_rate))
    }

    pub fn set_config(&mut self, config: TremoloBiasConfig) -> Result<(), TremoloBiasError> {
        config.validate()?;
        let sr_changed = abs_f64(config.sample_rate - self.config.sample_rate) > 1.0e-6;
        let xover_changed = sr_changed
            || config.crossover_slope != self.config.crossover_slope
            || abs_f64(config.crossover_hz - self.config.crossover_hz) > 1.0e-6;
        if xover_changed {
            self.xover_l.update(
                config.crossover_slope,
                config.crossover_hz,
                config.sample_rate,
            );
            self.xover_r.update(
                config.crossover_slope,
                config.crossover_hz,
                config.sample_rate,
            );
        }
        if sr_changed {
            self.dc_l = DcBlocker::new(config.sample_rate);
            self.dc_r = DcBlocker::new(config.sample_rate);
        }
        let sm = config.smoothing_ms;
        let sr = config.sample_rate;
        self.smooth_depth_low.update_time(sm, sr);
        self.smooth_depth_high.update_time(sm, sr);
        self.smooth_stereo_phase.update_time(sm, sr);
        self.smooth_skew_phase.update_time(sm, sr);
        self.smooth_bias_drive.update_time(sm, sr);
        self.smooth_bias_asym.update_time(sm, sr);
        self.smooth_balance_lin.update_time(sm, sr);
        self.smooth_mix.update_time(sm, sr);
        self.smooth_trim_lin.update_time(sm, sr);
        self.smooth_active.update_time(sm, sr);
        self.config = config;
        Ok(())
    }

    pub fn set_bypassed(&mut self, bypassed: bool) {
        self.config.bypassed = bypassed;
    }

    pub fn set_lfo_phase(&mut self, phase_norm: f64) {
        self.lfo.set_phase(phase_norm);
        self.telemetry.lfo_phase_norm = self.lfo.phase;
    }

    pub fn reset(&mut self) {
        self.xover_l.reset();
        self.xover_r.reset();
        self.dc_l.reset();
        self.dc_r.reset();
        self.lfo.reset();
        self.smooth_depth_low.reset(self.config.depth_low);
        self.smooth_depth_high.reset(self.config.depth_high);
        self.smooth_stereo_phase
            .reset(self.config.stereo_phase_deg / 360.0);
        self.smooth_skew_phase
            .reset(self.config.harmonic_phase_skew_deg / 360.0);
        self.smooth_bias_drive.reset(self.config.bias_drive);
        self.smooth_bias_asym.reset(self.config.bias_asymmetry);
        self.smooth_balance_lin
            .reset(db_to_linear(self.config.band_balance_db));
        self.smooth_mix.reset(self.config.mix);
        self.smooth_trim_lin
            .reset(db_to_linear(self.config.output_trim_db));
        self.smooth_active
            .reset(if self.config.bypassed { 0.0 } else { 1.0 });
        self.telemetry = TremoloTelemetry::default();
    }

    pub fn config(&self) -> TremoloBiasConfig {
        self.config
    }

    pub fn telemetry(&self) -> TremoloTelemetry {
        self.telemetry
    }

    #[inline]
    pub fn process_sample_stereo(&mut self, left: f64, right: f64) -> (f64, f64) {
        let mut sanitized = 0u64;
        let dry_l = sanitize_f64(left, &mut sanitized);
        let dry_r = sanitize_f64(right, &mut sanitized);

        let depth_low = self.smooth_depth_low.next_value(self.config.depth_low);
        let depth_high = self.smooth_depth_high.next_value(self.config.depth_high);
        let stereo_off = self
            .smooth_stereo_phase
            .next_value(self.config.stereo_phase_deg / 360.0);
        let skew_off = self
            .smooth_skew_phase
            .next_value(self.config.harmonic_phase_skew_deg / 360.0);
        let bias_drive = self.smooth_bias_drive.next_value(self.config.bias_drive);
        let bias_asym = self.smooth_bias_asym.next_value(self.config.bias_asymmetry);
        let balance_lin = self
            .smooth_balance_lin
            .next_value(db_to_linear(self.config.band_balance_db));
        let mix = self.smooth_mix.next_value(self.config.mix);
        let trim_lin = self
            .smooth_trim_lin
            .next_value(db_to_linear(self.config.output_trim_db));
        let active_target = if self.config.bypassed { 0.0 } else { 1.0 };
        let active = self.smooth_active.next_value(active_target);

        let rate_hz = self.config.effective_rate_hz();
        let shape = self.config.lfo_shape;
        let pw = self.config.pulse_width;
        let morph = self.config.waveform_morph;

        let lfo_l_base = self.lfo.evaluate_raw(shape, 0.0, pw, morph);
        let lfo_r_base = self.lfo.evaluate_raw(shape, stereo_off, pw, morph);
        let lfo_l_skew = self.lfo.evaluate_raw(shape, skew_off, pw, morph);
        let lfo_r_skew = self
            .lfo
            .evaluate_raw(shape, stereo_off + skew_off, pw, morph);

        let (low_g_l, high_g_l, low_g_r, high_g_r, bias_mod_l, bias_mod_r) =
            match self.config.topology {
                TremoloTopology::AmplitudeClassic => {
                    let g_l = 1.0 - depth_low * 0.5 * (1.0 - lfo_l_base);
                    let g_r = 1.0 - depth_low * 0.5 * (1.0 - lfo_r_base);
                    (g_l, g_l, g_r, g_r, lfo_l_base, lfo_r_base)
                }
                TremoloTopology::HarmonicDualBand => {
                    let lg_l = 1.0 - depth_low * 0.5 * (1.0 - lfo_l_base);
                    let hg_l = 1.0 - depth_high * 0.5 * (1.0 + lfo_l_skew);
                    let lg_r = 1.0 - depth_low * 0.5 * (1.0 - lfo_r_base);
                    let hg_r = 1.0 - depth_high * 0.5 * (1.0 + lfo_r_skew);
                    (lg_l, hg_l, lg_r, hg_r, lfo_l_base, lfo_r_base)
                }
                TremoloTopology::BiasTubeHarmonic => {
                    let lg_l = 1.0 - depth_low * 0.45 * (1.0 - lfo_l_base);
                    let hg_l = 1.0 - depth_high * 0.55 * (1.0 + lfo_l_skew);
                    let lg_r = 1.0 - depth_low * 0.45 * (1.0 - lfo_r_base);
                    let hg_r = 1.0 - depth_high * 0.55 * (1.0 + lfo_r_skew);
                    (lg_l, hg_l, lg_r, hg_r, lfo_l_base, lfo_r_base)
                }
                TremoloTopology::CrossPhaseStereo => {
                    let lg_l = 1.0 - depth_low * 0.5 * (1.0 - lfo_l_base);
                    let hg_l = 1.0 - depth_high * 0.5 * (1.0 - lfo_r_skew);
                    let lg_r = 1.0 - depth_low * 0.5 * (1.0 - lfo_r_base);
                    let hg_r = 1.0 - depth_high * 0.5 * (1.0 - lfo_l_skew);
                    (lg_l, hg_l, lg_r, hg_r, lfo_l_base, lfo_r_base)
                }
                TremoloTopology::SwirlQuadBand => {
                    let q1 = self.lfo.evaluate_raw(shape, 0.0, pw, morph);
                    let q2 = self.lfo.evaluate_raw(shape, 0.25 + skew_off, pw, morph);
                    let q3 = self.lfo.evaluate_raw(shape, 0.5 + stereo_off, pw, morph);
                    let q4 = self
                        .lfo
                        .evaluate_raw(shape, 0.75 + stereo_off + skew_off, pw, morph);
                    let lg_l = 1.0 - depth_low * 0.5 * (1.0 - q1);
                    let hg_l = 1.0 - depth_high * 0.5 * (1.0 - q2);
                    let lg_r = 1.0 - depth_low * 0.5 * (1.0 - q3);
                    let hg_r = 1.0 - depth_high * 0.5 * (1.0 - q4);
                    (lg_l, hg_l, lg_r, hg_r, q1, q3)
                }
            };

        let inv_bal = 1.0 / sqrt_f64(balance_lin.max(0.01));
        let hi_bal = sqrt_f64(balance_lin.max(0.01));

        let (low_l, high_l) = self.xover_l.split(dry_l);
        let (low_r, high_r) = self.xover_r.split(dry_r);

        let mod_l = low_l * low_g_l * inv_bal + high_l * high_g_l * hi_bal;
        let mod_r = low_r * low_g_r * inv_bal + high_r * high_g_r * hi_bal;

        let (sat_l, bias_off_l) = evaluate_bias_tube(mod_l, bias_drive, bias_asym, bias_mod_l);
        let (sat_r, bias_off_r) = evaluate_bias_tube(mod_r, bias_drive, bias_asym, bias_mod_r);

        let wet_l = if bias_drive > 1.0e-6 {
            self.dc_l.process(sat_l)
        } else {
            sat_l
        };
        let wet_r = if bias_drive > 1.0e-6 {
            self.dc_r.process(sat_r)
        } else {
            sat_r
        };

        let mixed_l = (dry_l * (1.0 - mix) + wet_l * mix) * trim_lin;
        let mixed_r = (dry_r * (1.0 - mix) + wet_r * mix) * trim_lin;

        let out_l = sanitize_f64(dry_l * (1.0 - active) + mixed_l * active, &mut sanitized);
        let out_r = sanitize_f64(dry_r * (1.0 - active) + mixed_r * active, &mut sanitized);

        self.lfo.advance(rate_hz, self.config.sample_rate);

        let peak = abs_f64(out_l).max(abs_f64(out_r));
        self.telemetry.low_gain_l = low_g_l;
        self.telemetry.low_gain_r = low_g_r;
        self.telemetry.high_gain_l = high_g_l;
        self.telemetry.high_gain_r = high_g_r;
        self.telemetry.lfo_phase_norm = self.lfo.phase;
        self.telemetry.bias_offset = 0.5 * (bias_off_l + bias_off_r);
        if peak > self.telemetry.peak_out {
            self.telemetry.peak_out = peak;
        }
        self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);
        self.telemetry.sanitized_samples =
            self.telemetry.sanitized_samples.saturating_add(sanitized);

        (out_l, out_r)
    }

    #[inline]
    pub fn process_sample_stereo_f32(&mut self, left: f32, right: f32) -> (f32, f32) {
        let (ol, or) = self.process_sample_stereo(left as f64, right as f64);
        (ol as f32, or as f32)
    }

    pub fn process_block_stereo_f64(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), TremoloBiasError> {
        if left.len() != right.len() {
            return Err(TremoloBiasError::BufferLengthMismatch);
        }
        let mut idx = 0;
        while idx < left.len() {
            let (ol, or) = self.process_sample_stereo(left[idx], right[idx]);
            left[idx] = ol;
            right[idx] = or;
            idx += 1;
        }
        Ok(())
    }

    pub fn process_block_stereo_f32(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), TremoloBiasError> {
        if left.len() != right.len() {
            return Err(TremoloBiasError::BufferLengthMismatch);
        }
        let mut idx = 0;
        while idx < left.len() {
            let (ol, or) = self.process_sample_stereo_f32(left[idx], right[idx]);
            left[idx] = ol;
            right[idx] = or;
            idx += 1;
        }
        Ok(())
    }

    pub fn process_interleaved_f32(
        &mut self,
        buffer: &mut [f32],
        channels: usize,
    ) -> Result<(), TremoloBiasError> {
        if channels != 2 {
            return Err(TremoloBiasError::InvalidChannelCount);
        }
        if !buffer.len().is_multiple_of(2) {
            return Err(TremoloBiasError::BufferLengthMismatch);
        }
        let mut idx = 0;
        while idx < buffer.len() {
            let (ol, or) = self.process_sample_stereo_f32(buffer[idx], buffer[idx + 1]);
            buffer[idx] = ol;
            buffer[idx + 1] = or;
            idx += 2;
        }
        Ok(())
    }

    pub fn state_fingerprint_fnv1a64(&self) -> u64 {
        let mut hash = 0xCBF2_9CE4_8422_2325_u64;
        let fields = [
            self.lfo.phase.to_bits(),
            self.lfo.optical_state.to_bits(),
            self.lfo.held_value.to_bits(),
            self.telemetry.low_gain_l.to_bits(),
            self.telemetry.low_gain_r.to_bits(),
            self.telemetry.high_gain_l.to_bits(),
            self.telemetry.high_gain_r.to_bits(),
            self.telemetry.bias_offset.to_bits(),
            self.telemetry.processed_frames,
            self.lfo.rng.state as u64,
        ];
        let mut i = 0;
        while i < fields.len() {
            let bytes = fields[i].to_le_bytes();
            let mut j = 0;
            while j < bytes.len() {
                hash ^= bytes[j] as u64;
                hash = hash.wrapping_mul(0x0100_0000_01B3_u64);
                j += 1;
            }
            i += 1;
        }
        hash
    }
}

#[cfg(test)]
mod tests;
