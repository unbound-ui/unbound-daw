use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::TAU;
use std::fmt;

const MIN_FREE_HZ: f64 = 0.001;
const MAX_FREE_HZ: f64 = 200.0;
const MIN_BPM: f64 = 1.0;
const MAX_BPM: f64 = 999.0;
const MIN_SYMMETRY_BIAS: f64 = 0.05;
const MAX_SYMMETRY_BIAS: f64 = 0.95;
const MAX_MORPH_POSITION: f64 = 3.0;
const MIN_OUTPUT_SPAN: f64 = 1e-6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BeatDivision {
    Bars8,
    Bars4,
    Bars2,
    Whole,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    SixtyFourth,
    CustomRatio { numerator: u32, denominator: u32 },
}

impl BeatDivision {
    pub fn base_quarter_beats(self) -> Result<f64, LfoValidationError> {
        match self {
            Self::Bars8 => Ok(32.0),
            Self::Bars4 => Ok(16.0),
            Self::Bars2 => Ok(8.0),
            Self::Whole => Ok(4.0),
            Self::Half => Ok(2.0),
            Self::Quarter => Ok(1.0),
            Self::Eighth => Ok(0.5),
            Self::Sixteenth => Ok(0.25),
            Self::ThirtySecond => Ok(0.125),
            Self::SixtyFourth => Ok(0.0625),
            Self::CustomRatio {
                numerator,
                denominator,
            } => {
                if numerator == 0 || denominator == 0 {
                    return Err(LfoValidationError::InvalidBeatRatio {
                        numerator,
                        denominator,
                    });
                }
                Ok(4.0 * f64::from(numerator) / f64::from(denominator))
            }
        }
    }

    pub fn label_zh(self) -> String {
        match self {
            Self::Bars8 => String::from("8小节"),
            Self::Bars4 => String::from("4小节"),
            Self::Bars2 => String::from("2小节"),
            Self::Whole => String::from("全音符"),
            Self::Half => String::from("二分音符"),
            Self::Quarter => String::from("四分音符"),
            Self::Eighth => String::from("八分音符"),
            Self::Sixteenth => String::from("十六分音符"),
            Self::ThirtySecond => String::from("三十二分音符"),
            Self::SixtyFourth => String::from("六十四分音符"),
            Self::CustomRatio {
                numerator,
                denominator,
            } => format!("自定义拍值({numerator}/{denominator})"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BeatSubdivisionModifier {
    Straight,
    Dotted,
    DoubleDotted,
    Triplet,
    Quintuplet,
}

impl BeatSubdivisionModifier {
    pub fn duration_multiplier(self) -> f64 {
        match self {
            Self::Straight => 1.0,
            Self::Dotted => 1.5,
            Self::DoubleDotted => 1.75,
            Self::Triplet => 2.0 / 3.0,
            Self::Quintuplet => 0.8,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Straight => "标准均分",
            Self::Dotted => "附点",
            Self::DoubleDotted => "复附点",
            Self::Triplet => "三连音",
            Self::Quintuplet => "五连音",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LfoRateMode {
    FreeHz {
        frequency_hz: f64,
    },
    TempoSync {
        division: BeatDivision,
        modifier: BeatSubdivisionModifier,
    },
}

impl LfoRateMode {
    pub fn validate(self) -> Result<(), LfoValidationError> {
        match self {
            Self::FreeHz { frequency_hz } => {
                if !frequency_hz.is_finite() || !(MIN_FREE_HZ..=MAX_FREE_HZ).contains(&frequency_hz)
                {
                    return Err(LfoValidationError::InvalidFrequencyHz {
                        value: frequency_hz,
                    });
                }
                Ok(())
            }
            Self::TempoSync { division, .. } => {
                let _ = division.base_quarter_beats()?;
                Ok(())
            }
        }
    }

    pub fn cycle_beats(self, bpm: f64) -> Result<f64, LfoValidationError> {
        validate_bpm(bpm)?;
        match self {
            Self::FreeHz { frequency_hz } => {
                self.validate()?;
                let beats_per_sec = bpm / 60.0;
                Ok(beats_per_sec / frequency_hz)
            }
            Self::TempoSync { division, modifier } => {
                let base = division.base_quarter_beats()?;
                Ok(base * modifier.duration_multiplier())
            }
        }
    }

    pub fn effective_hz(self, bpm: f64) -> Result<f64, LfoValidationError> {
        validate_bpm(bpm)?;
        match self {
            Self::FreeHz { frequency_hz } => {
                self.validate()?;
                Ok(frequency_hz)
            }
            Self::TempoSync { division, modifier } => {
                let cycle_beats = division.base_quarter_beats()? * modifier.duration_multiplier();
                let beats_per_sec = bpm / 60.0;
                Ok(beats_per_sec / cycle_beats)
            }
        }
    }

    pub fn label_zh(self) -> String {
        match self {
            Self::FreeHz { frequency_hz } => format!("自由频率({frequency_hz:.3}Hz)"),
            Self::TempoSync { division, modifier } => {
                format!("节拍同步({}-{})", division.label_zh(), modifier.label_zh())
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PhaseSyncPolicy {
    FreeRunning,
    HostBeatLocked,
    RetriggerOnNote,
}

impl PhaseSyncPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FreeRunning => "自由相位累加",
            Self::HostBeatLocked => "宿主机节拍绝对锁相",
            Self::RetriggerOnNote => "音符重触发锁相",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HostTempoContext {
    pub bpm: f64,
    pub time_signature_numerator: u16,
    pub time_signature_denominator: u16,
    pub transport_beat_position: f64,
    pub transport_running: bool,
}

impl HostTempoContext {
    pub fn validate(&self) -> Result<(), LfoValidationError> {
        validate_bpm(self.bpm)?;
        if self.time_signature_numerator == 0
            || self.time_signature_denominator == 0
            || !self.time_signature_denominator.is_power_of_two()
        {
            return Err(LfoValidationError::InvalidTimeSignature {
                numerator: self.time_signature_numerator,
                denominator: self.time_signature_denominator,
            });
        }
        if !self.transport_beat_position.is_finite() || self.transport_beat_position < 0.0 {
            return Err(LfoValidationError::InvalidTransportBeat {
                beat: self.transport_beat_position,
            });
        }
        Ok(())
    }

    pub fn quarter_beats_per_bar(&self) -> f64 {
        f64::from(self.time_signature_numerator)
            * (4.0 / f64::from(self.time_signature_denominator))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WaveformMorphConfig {
    pub morph_position: f64,
    pub symmetry_bias: f64,
    pub shape_tension: f64,
    pub invert_phase: bool,
}

impl WaveformMorphConfig {
    pub fn from_normalized_morph(
        normalized_morph: f64,
        symmetry_bias: f64,
        shape_tension: f64,
        invert_phase: bool,
    ) -> Result<Self, LfoValidationError> {
        if !normalized_morph.is_finite() || !(0.0..=1.0).contains(&normalized_morph) {
            return Err(LfoValidationError::InvalidMorphPosition {
                value: normalized_morph * MAX_MORPH_POSITION,
            });
        }
        let cfg = Self {
            morph_position: normalized_morph * MAX_MORPH_POSITION,
            symmetry_bias,
            shape_tension,
            invert_phase,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), LfoValidationError> {
        if !self.morph_position.is_finite()
            || !(0.0..=MAX_MORPH_POSITION).contains(&self.morph_position)
        {
            return Err(LfoValidationError::InvalidMorphPosition {
                value: self.morph_position,
            });
        }
        if !self.symmetry_bias.is_finite()
            || !(MIN_SYMMETRY_BIAS..=MAX_SYMMETRY_BIAS).contains(&self.symmetry_bias)
        {
            return Err(LfoValidationError::InvalidSymmetryBias {
                value: self.symmetry_bias,
            });
        }
        if !self.shape_tension.is_finite() || !(-1.0..=1.0).contains(&self.shape_tension) {
            return Err(LfoValidationError::InvalidShapeTension {
                value: self.shape_tension,
            });
        }
        Ok(())
    }

    pub fn evaluate_bipolar(&self, phase_unit: f64) -> f64 {
        let p = wrap_unit_phase(phase_unit);
        let warped = warp_phase_with_symmetry(p, self.symmetry_bias);
        let sine = (TAU * warped).sin();
        let triangle = eval_triangle(warped);
        let saw = eval_saw(warped);
        let square = if p < self.symmetry_bias { 1.0 } else { -1.0 };

        let morphed = if self.morph_position <= 1.0 {
            lerp(sine, triangle, self.morph_position)
        } else if self.morph_position <= 2.0 {
            lerp(triangle, saw, self.morph_position - 1.0)
        } else {
            lerp(saw, square, self.morph_position - 2.0)
        };

        let shaped = apply_bipolar_tension(morphed, self.shape_tension);
        let final_val = if self.invert_phase { -shaped } else { shaped };
        final_val.clamp(-1.0, 1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RandomSmoothMode {
    Disabled,
    SampleAndHold,
    SampleAndGlideCubic,
}

impl RandomSmoothMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Disabled => "关闭随机调制",
            Self::SampleAndHold => "阶梯采样保持(S&H)",
            Self::SampleAndGlideCubic => "三次样条平滑随机(S&G)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeterministicRandomSpec {
    pub mode: RandomSmoothMode,
    pub seed: u64,
    pub random_mix: f64,
    pub spline_tension: f64,
    pub steps_per_cycle: u32,
}

impl DeterministicRandomSpec {
    pub fn validate(&self) -> Result<(), LfoValidationError> {
        if !self.random_mix.is_finite() || !(0.0..=1.0).contains(&self.random_mix) {
            return Err(LfoValidationError::InvalidRandomMix {
                value: self.random_mix,
            });
        }
        if !self.spline_tension.is_finite() || !(0.0..=1.0).contains(&self.spline_tension) {
            return Err(LfoValidationError::InvalidSplineTension {
                value: self.spline_tension,
            });
        }
        if self.steps_per_cycle == 0 {
            return Err(LfoValidationError::InvalidStepsPerCycle {
                steps: self.steps_per_cycle,
            });
        }
        Ok(())
    }

    pub fn sample_at_step(&self, step_index: u64) -> f64 {
        let mixed = splitmix64(self.seed ^ step_index.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let unit = (mixed >> 11) as f64 / ((1u64 << 53) as f64);
        (unit * 2.0 - 1.0).clamp(-1.0, 1.0)
    }

    pub fn evaluate_bipolar(&self, total_cycles: f64) -> f64 {
        if self.mode == RandomSmoothMode::Disabled {
            return 0.0;
        }
        let non_neg_cycles = if total_cycles.is_finite() && total_cycles >= 0.0 {
            total_cycles
        } else {
            0.0
        };
        let step_pos = non_neg_cycles * f64::from(self.steps_per_cycle);
        let step_floor = step_pos.floor();
        let step_index = step_floor as u64;
        let frac = (step_pos - step_floor).clamp(0.0, 1.0);

        match self.mode {
            RandomSmoothMode::Disabled => 0.0,
            RandomSmoothMode::SampleAndHold => self.sample_at_step(step_index),
            RandomSmoothMode::SampleAndGlideCubic => {
                let y0 = if step_index == 0 {
                    self.sample_at_step(0)
                } else {
                    self.sample_at_step(step_index - 1)
                };
                let y1 = self.sample_at_step(step_index);
                let y2 = self.sample_at_step(step_index.saturating_add(1));
                let y3 = self.sample_at_step(step_index.saturating_add(2));
                catmull_rom_spline(y0, y1, y2, y3, frac, self.spline_tension).clamp(-1.0, 1.0)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OutputPolarity {
    Bipolar,
    UnipolarPositive,
    UnipolarNegative,
}

impl OutputPolarity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Bipolar => "双极性([-1,1])",
            Self::UnipolarPositive => "正向单极性([0,1])",
            Self::UnipolarNegative => "负向单极性([-1,0])",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OutputMappingSpec {
    pub polarity: OutputPolarity,
    pub depth: f64,
    pub center_offset: f64,
    pub min_bound: f64,
    pub max_bound: f64,
}

impl OutputMappingSpec {
    pub fn validate(&self) -> Result<(), LfoValidationError> {
        if !self.depth.is_finite() || !(0.0..=1.0).contains(&self.depth) {
            return Err(LfoValidationError::InvalidOutputDepth { value: self.depth });
        }
        if !self.center_offset.is_finite() || !(-1.0..=1.0).contains(&self.center_offset) {
            return Err(LfoValidationError::InvalidCenterOffset {
                value: self.center_offset,
            });
        }
        if !self.min_bound.is_finite()
            || !self.max_bound.is_finite()
            || (self.max_bound - self.min_bound) < MIN_OUTPUT_SPAN
        {
            return Err(LfoValidationError::InvalidOutputBounds {
                min_bound: self.min_bound,
                max_bound: self.max_bound,
            });
        }
        Ok(())
    }

    pub fn map_sample(&self, bipolar_raw: f64, fade_gain: f64) -> f64 {
        let clamped_raw = bipolar_raw.clamp(-1.0, 1.0);
        let gain = fade_gain.clamp(0.0, 1.0) * self.depth;
        let mapped = match self.polarity {
            OutputPolarity::Bipolar => self.center_offset + clamped_raw * gain,
            OutputPolarity::UnipolarPositive => {
                let uni = (clamped_raw + 1.0) * 0.5;
                self.center_offset + uni * gain
            }
            OutputPolarity::UnipolarNegative => {
                let uni = (clamped_raw + 1.0) * 0.5;
                self.center_offset - uni * gain
            }
        };
        mapped.clamp(self.min_bound, self.max_bound)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FadeInCurve {
    Linear,
    Exponential { power: f64 },
    SCurve,
}

impl FadeInCurve {
    pub fn validate(self) -> Result<(), LfoValidationError> {
        if let Self::Exponential { power } = self
            && (!power.is_finite() || !(0.1..=8.0).contains(&power))
        {
            return Err(LfoValidationError::InvalidFadeCurvePower { power });
        }
        Ok(())
    }

    pub fn evaluate(self, progress: f64) -> f64 {
        let t = progress.clamp(0.0, 1.0);
        match self {
            Self::Linear => t,
            Self::Exponential { power } => t.powf(power),
            Self::SCurve => t * t * (3.0 - 2.0 * t),
        }
    }

    pub fn label_zh(self) -> String {
        match self {
            Self::Linear => String::from("线性淡入"),
            Self::Exponential { power } => format!("指数淡入(幂={power:.2})"),
            Self::SCurve => String::from("S型平滑淡入"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FadeDurationUnit {
    Seconds(f64),
    Beats(f64),
}

impl FadeDurationUnit {
    pub fn validate(self) -> Result<(), LfoValidationError> {
        let v = match self {
            Self::Seconds(s) => s,
            Self::Beats(b) => b,
        };
        if !v.is_finite() || v < 0.0 {
            return Err(LfoValidationError::InvalidFadeDuration { value: v });
        }
        Ok(())
    }

    pub fn to_seconds(self, bpm: f64) -> Result<f64, LfoValidationError> {
        validate_bpm(bpm)?;
        self.validate()?;
        match self {
            Self::Seconds(s) => Ok(s),
            Self::Beats(b) => Ok(b * 60.0 / bpm),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FadeInSpec {
    pub delay: FadeDurationUnit,
    pub duration: FadeDurationUnit,
    pub curve: FadeInCurve,
}

impl FadeInSpec {
    pub fn validate(&self) -> Result<(), LfoValidationError> {
        self.delay.validate()?;
        self.duration.validate()?;
        self.curve.validate()?;
        Ok(())
    }

    pub fn gain_at_elapsed_seconds(
        &self,
        elapsed_sec: f64,
        bpm: f64,
    ) -> Result<f64, LfoValidationError> {
        let delay_sec = self.delay.to_seconds(bpm)?;
        let dur_sec = self.duration.to_seconds(bpm)?;
        if !elapsed_sec.is_finite() || elapsed_sec < 0.0 {
            return Err(LfoValidationError::InvalidTimeDelta { delta: elapsed_sec });
        }
        if elapsed_sec < delay_sec {
            return Ok(0.0);
        }
        if dur_sec <= 0.0 {
            return Ok(1.0);
        }
        let progress = ((elapsed_sec - delay_sec) / dur_sec).clamp(0.0, 1.0);
        Ok(self.curve.evaluate(progress))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LfoAutomationSpec {
    pub rate_mode: LfoRateMode,
    pub phase_sync: PhaseSyncPolicy,
    pub phase_offset_cycles: f64,
    pub morph: WaveformMorphConfig,
    pub random: DeterministicRandomSpec,
    pub output: OutputMappingSpec,
    pub fade_in: FadeInSpec,
}

impl LfoAutomationSpec {
    pub fn validate(&self) -> Result<(), LfoValidationError> {
        self.rate_mode.validate()?;
        if !self.phase_offset_cycles.is_finite() {
            return Err(LfoValidationError::InvalidPhaseOffset {
                value: self.phase_offset_cycles,
            });
        }
        self.morph.validate()?;
        self.random.validate()?;
        self.output.validate()?;
        self.fade_in.validate()?;
        Ok(())
    }

    pub fn active_capabilities(&self) -> BTreeSet<String> {
        let mut caps = BTreeSet::new();
        match self.rate_mode {
            LfoRateMode::FreeHz { .. } => {
                caps.insert(String::from("自由频率振荡"));
            }
            LfoRateMode::TempoSync { modifier, .. } => {
                caps.insert(String::from("宿主机节拍同步"));
                if modifier != BeatSubdivisionModifier::Straight {
                    caps.insert(format!("节拍细分({})", modifier.label_zh()));
                }
            }
        }
        caps.insert(String::from(self.phase_sync.label_zh()));
        if self.morph.morph_position > 0.0 {
            caps.insert(String::from("连续波形变形"));
        }
        if (self.morph.symmetry_bias - 0.5).abs() > 1e-6 {
            caps.insert(String::from("对称度与脉宽偏置"));
        }
        if self.random.mode != RandomSmoothMode::Disabled && self.random.random_mix > 0.0 {
            caps.insert(String::from(self.random.mode.label_zh()));
        }
        caps.insert(String::from(self.output.polarity.label_zh()));
        let has_fade = match self.fade_in.duration {
            FadeDurationUnit::Seconds(v) | FadeDurationUnit::Beats(v) => v > 0.0,
        };
        if has_fade {
            caps.insert(String::from("淡入包络控制"));
        }
        caps
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LfoEvalSample {
    pub phase_unit: f64,
    pub total_cycles: f64,
    pub periodic_bipolar: f64,
    pub random_bipolar: f64,
    pub blended_bipolar: f64,
    pub fade_gain: f64,
    pub output_value: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModeSwitchReport {
    pub previous_mode_zh: String,
    pub current_mode_zh: String,
    pub phase_before: f64,
    pub phase_after: f64,
    pub phase_jump_abs: f64,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LfoDiagnosticReport {
    pub summary_zh: String,
    pub parameters: BTreeMap<String, String>,
    pub capabilities: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LfoValidationError {
    InvalidFrequencyHz { value: f64 },
    InvalidBpm { bpm: f64 },
    InvalidBeatRatio { numerator: u32, denominator: u32 },
    InvalidTimeSignature { numerator: u16, denominator: u16 },
    InvalidTransportBeat { beat: f64 },
    InvalidPhaseOffset { value: f64 },
    InvalidMorphPosition { value: f64 },
    InvalidSymmetryBias { value: f64 },
    InvalidShapeTension { value: f64 },
    InvalidRandomMix { value: f64 },
    InvalidSplineTension { value: f64 },
    InvalidStepsPerCycle { steps: u32 },
    InvalidOutputDepth { value: f64 },
    InvalidCenterOffset { value: f64 },
    InvalidOutputBounds { min_bound: f64, max_bound: f64 },
    InvalidFadeDuration { value: f64 },
    InvalidFadeCurvePower { power: f64 },
    InvalidTimeDelta { delta: f64 },
    InvalidSampleRate { sample_rate_hz: f64 },
}

impl fmt::Display for LfoValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidFrequencyHz { value } => {
                write!(
                    f,
                    "自由频率非法({value})，允许范围为 {MIN_FREE_HZ}Hz 至 {MAX_FREE_HZ}Hz"
                )
            }
            Self::InvalidBpm { bpm } => {
                write!(
                    f,
                    "宿主机速度 BPM 非法({bpm})，允许范围为 {MIN_BPM} 至 {MAX_BPM}"
                )
            }
            Self::InvalidBeatRatio {
                numerator,
                denominator,
            } => {
                write!(
                    f,
                    "自定义节拍分数非法({numerator}/{denominator})，分子与分母均必须大于 0"
                )
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(
                    f,
                    "拍号非法({numerator}/{denominator})，分子须大于 0 且分母须为 2 的幂"
                )
            }
            Self::InvalidTransportBeat { beat } => {
                write!(f, "宿主机播放头拍位非法({beat})，必须为非负有限数值")
            }
            Self::InvalidPhaseOffset { value } => {
                write!(f, "相位偏移非法({value})，必须为有限数值")
            }
            Self::InvalidMorphPosition { value } => {
                write!(
                    f,
                    "波形变形位置非法({value})，允许范围为 0.0 至 {MAX_MORPH_POSITION}"
                )
            }
            Self::InvalidSymmetryBias { value } => {
                write!(
                    f,
                    "对称度与脉宽偏置非法({value})，允许范围为 {MIN_SYMMETRY_BIAS} 至 {MAX_SYMMETRY_BIAS}"
                )
            }
            Self::InvalidShapeTension { value } => {
                write!(f, "波形张力参数非法({value})，允许范围为 -1.0 至 1.0")
            }
            Self::InvalidRandomMix { value } => {
                write!(f, "随机调制混合比非法({value})，允许范围为 0.0 至 1.0")
            }
            Self::InvalidSplineTension { value } => {
                write!(f, "三次样条张力非法({value})，允许范围为 0.0 至 1.0")
            }
            Self::InvalidStepsPerCycle { steps } => {
                write!(f, "每周期随机采样步数非法({steps})，必须大于 0")
            }
            Self::InvalidOutputDepth { value } => {
                write!(f, "输出调制深度非法({value})，允许范围为 0.0 至 1.0")
            }
            Self::InvalidCenterOffset { value } => {
                write!(f, "输出中心偏置非法({value})，允许范围为 -1.0 至 1.0")
            }
            Self::InvalidOutputBounds {
                min_bound,
                max_bound,
            } => {
                write!(
                    f,
                    "输出限幅区间非法([{min_bound}, {max_bound}])，上界必须严格大于下界"
                )
            }
            Self::InvalidFadeDuration { value } => {
                write!(f, "淡入时长或延迟非法({value})，必须为非负有限数值")
            }
            Self::InvalidFadeCurvePower { power } => {
                write!(f, "指数淡入曲线幂次非法({power})，允许范围为 0.1 至 8.0")
            }
            Self::InvalidTimeDelta { delta } => {
                write!(f, "时间步进增量非法({delta})，必须为非负有限数值")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率非法({sample_rate_hz})，必须为正有限数值")
            }
        }
    }
}

impl Error for LfoValidationError {}

#[derive(Debug, Clone)]
pub struct LfoEngine {
    spec: LfoAutomationSpec,
    accumulated_cycles: f64,
    elapsed_since_trigger_sec: f64,
    retrigger_count: u64,
}

impl LfoEngine {
    pub fn new(spec: LfoAutomationSpec) -> Result<Self, LfoValidationError> {
        spec.validate()?;
        Ok(Self {
            accumulated_cycles: 0.0,
            elapsed_since_trigger_sec: 0.0,
            retrigger_count: 0,
            spec,
        })
    }

    pub fn spec(&self) -> &LfoAutomationSpec {
        &self.spec
    }

    pub fn retrigger_count(&self) -> u64 {
        self.retrigger_count
    }

    pub fn retrigger(&mut self) {
        self.accumulated_cycles = 0.0;
        self.elapsed_since_trigger_sec = 0.0;
        self.retrigger_count = self.retrigger_count.saturating_add(1);
    }

    pub fn switch_rate_mode(
        &mut self,
        new_mode: LfoRateMode,
        host: HostTempoContext,
    ) -> Result<ModeSwitchReport, LfoValidationError> {
        new_mode.validate()?;
        host.validate()?;

        let prev_mode = self.spec.rate_mode;
        let phase_before = self.current_phase_unit(host)?;
        self.spec.rate_mode = new_mode;

        let phase_after = match self.spec.phase_sync {
            PhaseSyncPolicy::HostBeatLocked => self.current_phase_unit(host)?,
            PhaseSyncPolicy::FreeRunning | PhaseSyncPolicy::RetriggerOnNote => {
                let intact_phase = wrap_unit_phase(phase_before);
                let whole_cycles = self.accumulated_cycles.floor();
                let target_cycles =
                    whole_cycles + intact_phase - wrap_unit_phase(self.spec.phase_offset_cycles);
                self.accumulated_cycles = if target_cycles >= 0.0 {
                    target_cycles
                } else {
                    target_cycles + 1.0
                };
                self.current_phase_unit(host)?
            }
        };

        let phase_jump_abs = circular_phase_distance(phase_before, phase_after);
        let summary_zh = format!(
            "已将速率模式从{}切换为{}，相位变化量为{:.6}",
            prev_mode.label_zh(),
            new_mode.label_zh(),
            phase_jump_abs
        );

        Ok(ModeSwitchReport {
            previous_mode_zh: prev_mode.label_zh(),
            current_mode_zh: new_mode.label_zh(),
            phase_before,
            phase_after,
            phase_jump_abs,
            summary_zh,
        })
    }

    pub fn evaluate_at_host(
        &self,
        host: HostTempoContext,
    ) -> Result<LfoEvalSample, LfoValidationError> {
        host.validate()?;
        let total_cycles = self.resolve_total_cycles(host)?;
        let phase_unit = wrap_unit_phase(total_cycles + self.spec.phase_offset_cycles);
        let elapsed_sec = match self.spec.phase_sync {
            PhaseSyncPolicy::HostBeatLocked => host.transport_beat_position * 60.0 / host.bpm,
            PhaseSyncPolicy::FreeRunning | PhaseSyncPolicy::RetriggerOnNote => {
                self.elapsed_since_trigger_sec
            }
        };
        let fade_gain = self
            .spec
            .fade_in
            .gain_at_elapsed_seconds(elapsed_sec, host.bpm)?;
        Ok(self.synthesize_sample(phase_unit, total_cycles, fade_gain))
    }

    pub fn advance_seconds(
        &mut self,
        dt_sec: f64,
        host: HostTempoContext,
    ) -> Result<LfoEvalSample, LfoValidationError> {
        host.validate()?;
        if !dt_sec.is_finite() || dt_sec < 0.0 {
            return Err(LfoValidationError::InvalidTimeDelta { delta: dt_sec });
        }
        let hz = self.spec.rate_mode.effective_hz(host.bpm)?;
        let should_advance = match self.spec.phase_sync {
            PhaseSyncPolicy::HostBeatLocked => host.transport_running,
            PhaseSyncPolicy::FreeRunning | PhaseSyncPolicy::RetriggerOnNote => true,
        };
        if should_advance {
            self.accumulated_cycles += dt_sec * hz;
            self.elapsed_since_trigger_sec += dt_sec;
        }
        let mut effective_host = host;
        if self.spec.phase_sync == PhaseSyncPolicy::HostBeatLocked && host.transport_running {
            effective_host.transport_beat_position += dt_sec * host.bpm / 60.0;
        }
        self.evaluate_at_host(effective_host)
    }

    pub fn render_block_seconds(
        &mut self,
        frame_count: usize,
        sample_rate_hz: f64,
        host: HostTempoContext,
    ) -> Result<Vec<LfoEvalSample>, LfoValidationError> {
        host.validate()?;
        if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
            return Err(LfoValidationError::InvalidSampleRate { sample_rate_hz });
        }
        let dt_sec = 1.0 / sample_rate_hz;
        let mut out = Vec::with_capacity(frame_count);
        let mut cursor_host = host;
        for idx in 0..frame_count {
            if idx == 0 {
                out.push(self.evaluate_at_host(cursor_host)?);
            } else {
                let sample = self.advance_seconds(dt_sec, cursor_host)?;
                if cursor_host.transport_running {
                    cursor_host.transport_beat_position += dt_sec * cursor_host.bpm / 60.0;
                }
                out.push(sample);
            }
        }
        Ok(out)
    }

    pub fn diagnostic_report(
        &self,
        host: HostTempoContext,
    ) -> Result<LfoDiagnosticReport, LfoValidationError> {
        host.validate()?;
        let effective_hz = self.spec.rate_mode.effective_hz(host.bpm)?;
        let cycle_beats = self.spec.rate_mode.cycle_beats(host.bpm)?;
        let current_phase = self.current_phase_unit(host)?;

        let mut parameters = BTreeMap::new();
        parameters.insert(String::from("速率模式"), self.spec.rate_mode.label_zh());
        parameters.insert(String::from("等效频率Hz"), format!("{effective_hz:.4}"));
        parameters.insert(String::from("单周期拍数"), format!("{cycle_beats:.4}"));
        parameters.insert(
            String::from("锁相策略"),
            String::from(self.spec.phase_sync.label_zh()),
        );
        parameters.insert(String::from("当前相位"), format!("{current_phase:.4}"));
        parameters.insert(
            String::from("波形变形位置"),
            format!("{:.3}", self.spec.morph.morph_position),
        );
        parameters.insert(
            String::from("对称脉宽偏置"),
            format!("{:.3}", self.spec.morph.symmetry_bias),
        );
        parameters.insert(
            String::from("随机模式"),
            String::from(self.spec.random.mode.label_zh()),
        );
        parameters.insert(
            String::from("输出极性"),
            String::from(self.spec.output.polarity.label_zh()),
        );
        parameters.insert(String::from("淡入曲线"), self.spec.fade_in.curve.label_zh());
        parameters.insert(
            String::from("每小节四分拍数"),
            format!("{:.2}", host.quarter_beats_per_bar()),
        );

        let capabilities = self.spec.active_capabilities();
        let summary_zh = format!(
            "自动化LFO规格诊断：{}，等效频率{:.3}Hz，锁相策略={}，随机模式={}，输出极性={}",
            self.spec.rate_mode.label_zh(),
            effective_hz,
            self.spec.phase_sync.label_zh(),
            self.spec.random.mode.label_zh(),
            self.spec.output.polarity.label_zh()
        );

        Ok(LfoDiagnosticReport {
            summary_zh,
            parameters,
            capabilities,
        })
    }

    fn current_phase_unit(&self, host: HostTempoContext) -> Result<f64, LfoValidationError> {
        let total = self.resolve_total_cycles(host)?;
        Ok(wrap_unit_phase(total + self.spec.phase_offset_cycles))
    }

    fn resolve_total_cycles(&self, host: HostTempoContext) -> Result<f64, LfoValidationError> {
        match self.spec.phase_sync {
            PhaseSyncPolicy::HostBeatLocked => {
                let cycle_beats = self.spec.rate_mode.cycle_beats(host.bpm)?;
                Ok(host.transport_beat_position / cycle_beats)
            }
            PhaseSyncPolicy::FreeRunning | PhaseSyncPolicy::RetriggerOnNote => {
                Ok(self.accumulated_cycles)
            }
        }
    }

    fn synthesize_sample(
        &self,
        phase_unit: f64,
        total_cycles: f64,
        fade_gain: f64,
    ) -> LfoEvalSample {
        let periodic_bipolar = self.spec.morph.evaluate_bipolar(phase_unit);
        let random_bipolar = self.spec.random.evaluate_bipolar(total_cycles);
        let blended_bipolar = if self.spec.random.mode == RandomSmoothMode::Disabled {
            periodic_bipolar
        } else {
            lerp(
                periodic_bipolar,
                random_bipolar,
                self.spec.random.random_mix,
            )
            .clamp(-1.0, 1.0)
        };
        let output_value = self.spec.output.map_sample(blended_bipolar, fade_gain);
        LfoEvalSample {
            phase_unit,
            total_cycles,
            periodic_bipolar,
            random_bipolar,
            blended_bipolar,
            fade_gain,
            output_value,
        }
    }
}

fn validate_bpm(bpm: f64) -> Result<(), LfoValidationError> {
    if !bpm.is_finite() || !(MIN_BPM..=MAX_BPM).contains(&bpm) {
        return Err(LfoValidationError::InvalidBpm { bpm });
    }
    Ok(())
}

fn wrap_unit_phase(phase: f64) -> f64 {
    let wrapped = phase.rem_euclid(1.0);
    if wrapped >= 1.0 { 0.0 } else { wrapped }
}

fn circular_phase_distance(a: f64, b: f64) -> f64 {
    let diff = (wrap_unit_phase(a) - wrap_unit_phase(b)).abs();
    diff.min(1.0 - diff)
}

fn warp_phase_with_symmetry(phase_unit: f64, symmetry_bias: f64) -> f64 {
    if phase_unit < symmetry_bias {
        0.5 * (phase_unit / symmetry_bias)
    } else {
        0.5 + 0.5 * ((phase_unit - symmetry_bias) / (1.0 - symmetry_bias))
    }
}

fn eval_triangle(phase_unit: f64) -> f64 {
    if phase_unit < 0.25 {
        4.0 * phase_unit
    } else if phase_unit < 0.75 {
        2.0 - 4.0 * phase_unit
    } else {
        4.0 * phase_unit - 4.0
    }
}

fn eval_saw(phase_unit: f64) -> f64 {
    2.0 * phase_unit - 1.0
}

fn apply_bipolar_tension(value: f64, tension: f64) -> f64 {
    if tension.abs() < 1e-9 {
        return value;
    }
    let exp = 2.0_f64.powf(tension * 2.0);
    let mag = value.abs().powf(exp);
    mag.copysign(value)
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

fn splitmix64(mut state: u64) -> u64 {
    state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn catmull_rom_spline(y0: f64, y1: f64, y2: f64, y3: f64, t: f64, tension: f64) -> f64 {
    let t2 = t * t;
    let t3 = t2 * t;
    let m1 = (1.0 - tension) * (y2 - y0);
    let m2 = (1.0 - tension) * (y3 - y1);
    let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
    let h10 = t3 - 2.0 * t2 + t;
    let h01 = -2.0 * t3 + 3.0 * t2;
    let h11 = t3 - t2;
    h00 * y1 + h10 * m1 + h01 * y2 + h11 * m2
}

#[cfg(test)]
mod tests;
