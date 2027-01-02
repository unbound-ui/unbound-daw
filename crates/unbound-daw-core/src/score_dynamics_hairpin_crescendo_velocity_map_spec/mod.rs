use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const SPEC_SCHEMA_VERSION: u32 = 1;
const MIN_MIDI_VELOCITY: u8 = 1;
const MAX_MIDI_VELOCITY: u8 = 127;
const MAX_CC11_VALUE: u8 = 127;
const DEFAULT_TICKS_PER_QUARTER: u32 = 960;
const DEFAULT_CC11_SAMPLE_STEP_TICKS: u32 = 60;
const MIN_CURVE_GAMMA: f64 = 0.25;
const MAX_CURVE_GAMMA: f64 = 4.0;
const MAX_HUMANIZE_SIGMA: f64 = 12.0;
const DEFAULT_SFORZANDO_ACCENT_BOOST: u8 = 24;
const DEFAULT_SFORZATO_PIANO_DROP: f64 = 0.48;
const DEFAULT_SUBITO_RAMP_TICKS: u32 = 15;
const DEFAULT_CC11_HYSTERESIS: u8 = 1;
const MAX_CC11_EVENTS_PER_HAIRPIN: usize = 2048;
const MAX_MARKS_PER_VOICE: usize = 4096;
const MAX_HAIRPINS_PER_VOICE: usize = 2048;
const MIDI_CC_EXPRESSION: u8 = 11;
const MIDI_CC_MODULATION: u8 = 1;
const MIDI_CC_VOLUME: u8 = 7;

#[derive(Debug, Clone, PartialEq)]
pub enum DynamicsMapError {
    InvalidTicksPerQuarter {
        value: u32,
    },
    InvalidSampleStepTicks {
        value: u32,
    },
    InvalidTickRange {
        start_tick: u64,
        end_tick: u64,
    },
    InvalidMidiVelocity {
        value: u8,
        field: String,
    },
    InvalidCc11Value {
        value: u8,
        field: String,
    },
    InvalidCurveGamma {
        value: f64,
    },
    InvalidPeakRatio {
        value: f64,
    },
    InvalidWeightPair {
        velocity_weight: f64,
        cc11_weight: f64,
    },
    InvalidHumanizeSigma {
        value: f64,
    },
    InvalidFloorCeiling {
        floor: u8,
        ceiling: u8,
        field: String,
    },
    InvalidDropRatio {
        value: f64,
    },
    InvalidVelocityLayer {
        layer_index: usize,
        min_velocity: u8,
        max_velocity: u8,
    },
    NonContiguousVelocityLayers {
        previous_max: u8,
        next_min: u8,
    },
    EmptyVelocityLayers,
    DuplicateMarkId {
        id: u64,
    },
    DuplicateHairpinId {
        id: u64,
    },
    DuplicateNoteId {
        id: u64,
    },
    OverlappingHairpins {
        voice_id: u32,
        first_id: u64,
        second_id: u64,
        overlap_tick: u64,
    },
    VoiceMarkLimitExceeded {
        voice_id: u32,
        count: usize,
        limit: usize,
    },
    VoiceHairpinLimitExceeded {
        voice_id: u32,
        count: usize,
        limit: usize,
    },
    HairpinEventBudgetExceeded {
        hairpin_id: u64,
        estimated: usize,
        limit: usize,
    },
    NonFiniteFloat {
        field: String,
        value: f64,
    },
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    InvalidScorePosition {
        measure: u32,
        beat: u32,
    },
    UnknownDynamicSymbol {
        symbol: String,
    },
    MismatchedVoiceId {
        wanted: u32,
        actual: u32,
    },
    InvalidDropTicks {
        value: u32,
    },
    MissingVoiceTimeline {
        voice_id: u32,
    },
    InvalidSplitTick {
        split_tick: u64,
        start_tick: u64,
        end_tick: u64,
    },
}

impl fmt::Display for DynamicsMapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTicksPerQuarter { value } => write!(
                f,
                "每四分音符刻度数无效：{value}，必须大于 0 且不超过 15360"
            ),
            Self::InvalidSampleStepTicks { value } => {
                write!(f, "CC11 采样步长无效：{value}，必须大于 0")
            }
            Self::InvalidTickRange {
                start_tick,
                end_tick,
            } => write!(
                f,
                "刻度区间无效：起始 {start_tick} 必须严格小于结束 {end_tick}"
            ),
            Self::InvalidMidiVelocity { value, field } => write!(
                f,
                "字段 {field} 的 MIDI 力度越界：{value}，合法范围为 1 至 127"
            ),
            Self::InvalidCc11Value { value, field } => write!(
                f,
                "字段 {field} 的 CC11 数值越界：{value}，合法范围为 0 至 127"
            ),
            Self::InvalidCurveGamma { value } => write!(
                f,
                "曲线伽马系数无效：{value}，合法范围为 {MIN_CURVE_GAMMA} 至 {MAX_CURVE_GAMMA}"
            ),
            Self::InvalidPeakRatio { value } => write!(
                f,
                "复合发夹线峰值比例无效：{value}，合法范围为 0.05 至 0.95"
            ),
            Self::InvalidWeightPair {
                velocity_weight,
                cc11_weight,
            } => write!(
                f,
                "力度与 CC11 权重无效：velocity_weight={velocity_weight}, cc11_weight={cc11_weight}"
            ),
            Self::InvalidHumanizeSigma { value } => write!(
                f,
                "人性化标准差无效：{value}，合法范围为 0 至 {MAX_HUMANIZE_SIGMA}"
            ),
            Self::InvalidFloorCeiling {
                floor,
                ceiling,
                field,
            } => write!(
                f,
                "字段 {field} 的上下限倒置：下限 {floor} 大于上限 {ceiling}"
            ),
            Self::InvalidDropRatio { value } => {
                write!(f, "突弱衰减比例无效：{value}，合法范围为 0.05 至 0.95")
            }
            Self::InvalidVelocityLayer {
                layer_index,
                min_velocity,
                max_velocity,
            } => write!(
                f,
                "力度分层 #{layer_index} 区间无效：{min_velocity}..={max_velocity}"
            ),
            Self::NonContiguousVelocityLayers {
                previous_max,
                next_min,
            } => write!(
                f,
                "力度分层不连续或存在重叠：前一层上限 {previous_max}，后一层下限 {next_min}"
            ),
            Self::EmptyVelocityLayers => write!(f, "力度分层配置不能为空"),
            Self::DuplicateMarkId { id } => write!(f, "存在重复的力度记号编号：{id}"),
            Self::DuplicateHairpinId { id } => write!(f, "存在重复的发夹线编号：{id}"),
            Self::DuplicateNoteId { id } => write!(f, "存在重复的音符编号：{id}"),
            Self::OverlappingHairpins {
                voice_id,
                first_id,
                second_id,
                overlap_tick,
            } => write!(
                f,
                "声部 {voice_id} 存在重叠发夹线：#{first_id} 与 #{second_id} 在刻度 {overlap_tick} 重叠"
            ),
            Self::VoiceMarkLimitExceeded {
                voice_id,
                count,
                limit,
            } => write!(f, "声部 {voice_id} 的力度记号数量 {count} 超过上限 {limit}"),
            Self::VoiceHairpinLimitExceeded {
                voice_id,
                count,
                limit,
            } => write!(f, "声部 {voice_id} 的发夹线数量 {count} 超过上限 {limit}"),
            Self::HairpinEventBudgetExceeded {
                hairpin_id,
                estimated,
                limit,
            } => write!(
                f,
                "发夹线 #{hairpin_id} 预计采样事件数 {estimated} 超过预算上限 {limit}"
            ),
            Self::NonFiniteFloat { field, value } => {
                write!(f, "字段 {field} 包含非有限浮点数：{value}")
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => write!(f, "拍号无效：{numerator}/{denominator}"),
            Self::InvalidScorePosition { measure, beat } => write!(
                f,
                "乐谱位置无效：小节 {measure}，拍号 {beat}，均需从 1 开始"
            ),
            Self::UnknownDynamicSymbol { symbol } => write!(f, "无法识别的力度记号文本：{symbol}"),
            Self::MismatchedVoiceId { wanted, actual } => {
                write!(f, "声部编号不匹配：目标 {wanted}，实际 {actual}")
            }
            Self::InvalidDropTicks { value } => {
                write!(f, "突弱过渡刻度数无效：{value}，必须大于 0")
            }
            Self::MissingVoiceTimeline { voice_id } => {
                write!(f, "未找到声部 {voice_id} 的动态时间线")
            }
            Self::InvalidSplitTick {
                split_tick,
                start_tick,
                end_tick,
            } => write!(
                f,
                "切分刻度 {split_tick} 不在区间 ({start_tick}, {end_tick}) 内"
            ),
        }
    }
}

impl Error for DynamicsMapError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DynamicLevel {
    Niente,
    Ppp,
    Pp,
    P,
    Mp,
    Mf,
    F,
    Ff,
    Fff,
    SubitoP,
    SubitoF,
    Fp,
    Sf,
    Sfz,
    Sffz,
    Rf,
    Rfz,
    Fz,
}

impl DynamicLevel {
    pub fn symbol(&self) -> &'static str {
        match self {
            Self::Niente => "n",
            Self::Ppp => "ppp",
            Self::Pp => "pp",
            Self::P => "p",
            Self::Mp => "mp",
            Self::Mf => "mf",
            Self::F => "f",
            Self::Ff => "ff",
            Self::Fff => "fff",
            Self::SubitoP => "sub. p",
            Self::SubitoF => "sub. f",
            Self::Fp => "fp",
            Self::Sf => "sf",
            Self::Sfz => "sfz",
            Self::Sffz => "sffz",
            Self::Rf => "rf",
            Self::Rfz => "rfz",
            Self::Fz => "fz",
        }
    }

    pub fn chinese_label(&self) -> &'static str {
        match self {
            Self::Niente => "无声",
            Self::Ppp => "极弱",
            Self::Pp => "很弱",
            Self::P => "弱",
            Self::Mp => "中弱",
            Self::Mf => "中强",
            Self::F => "强",
            Self::Ff => "很强",
            Self::Fff => "极强",
            Self::SubitoP => "突弱",
            Self::SubitoF => "突强",
            Self::Fp => "强后突弱",
            Self::Sf => "特强",
            Self::Sfz => "突强重音",
            Self::Sffz => "极突强重音",
            Self::Rf => "渐突强",
            Self::Rfz => "加强重音",
            Self::Fz => "强音记号",
        }
    }

    pub fn base_velocity(&self) -> u8 {
        match self {
            Self::Niente => 1,
            Self::Ppp => 20,
            Self::Pp => 33,
            Self::P => 49,
            Self::Mp => 64,
            Self::Mf => 80,
            Self::F => 96,
            Self::Ff => 112,
            Self::Fff => 126,
            Self::SubitoP => 46,
            Self::SubitoF => 100,
            Self::Fp => 96,
            Self::Sf => 110,
            Self::Sfz => 116,
            Self::Sffz => 126,
            Self::Rf => 104,
            Self::Rfz => 108,
            Self::Fz => 106,
        }
    }

    pub fn base_cc11(&self) -> u8 {
        match self {
            Self::Niente => 0,
            Self::Ppp => 18,
            Self::Pp => 32,
            Self::P => 48,
            Self::Mp => 64,
            Self::Mf => 80,
            Self::F => 98,
            Self::Ff => 114,
            Self::Fff => 127,
            Self::SubitoP => 44,
            Self::SubitoF => 100,
            Self::Fp => 98,
            Self::Sf => 108,
            Self::Sfz => 114,
            Self::Sffz => 126,
            Self::Rf => 102,
            Self::Rfz => 106,
            Self::Fz => 104,
        }
    }

    pub fn rank(&self) -> i32 {
        match self {
            Self::Niente => 0,
            Self::Ppp => 10,
            Self::Pp => 20,
            Self::P | Self::SubitoP => 30,
            Self::Mp => 40,
            Self::Mf => 50,
            Self::F | Self::SubitoF | Self::Fp => 60,
            Self::Rf => 65,
            Self::Fz => 66,
            Self::Rfz => 68,
            Self::Sf => 70,
            Self::Ff => 75,
            Self::Sfz => 78,
            Self::Fff => 90,
            Self::Sffz => 92,
        }
    }

    pub fn is_instantaneous_accent(&self) -> bool {
        matches!(
            self,
            Self::Sf | Self::Sfz | Self::Sffz | Self::Rf | Self::Rfz | Self::Fz
        )
    }

    pub fn is_subito(&self) -> bool {
        matches!(self, Self::SubitoP | Self::SubitoF | Self::Fp)
    }

    pub fn is_sustained_state(&self) -> bool {
        !self.is_instantaneous_accent()
    }

    pub fn settle_level(&self) -> Self {
        match self {
            Self::Fp | Self::SubitoP => Self::P,
            Self::SubitoF => Self::F,
            other => *other,
        }
    }

    pub fn from_symbol(symbol: &str) -> Result<Self, DynamicsMapError> {
        let compact: String = symbol
            .trim()
            .to_ascii_lowercase()
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect();
        match compact.as_str() {
            "n" | "niente" => Ok(Self::Niente),
            "ppp" => Ok(Self::Ppp),
            "pp" => Ok(Self::Pp),
            "p" => Ok(Self::P),
            "mp" => Ok(Self::Mp),
            "mf" => Ok(Self::Mf),
            "f" => Ok(Self::F),
            "ff" => Ok(Self::Ff),
            "fff" => Ok(Self::Fff),
            "sub.p" | "subp" | "subitop" => Ok(Self::SubitoP),
            "sub.f" | "subf" | "subitof" => Ok(Self::SubitoF),
            "fp" => Ok(Self::Fp),
            "sf" => Ok(Self::Sf),
            "sfz" => Ok(Self::Sfz),
            "sffz" => Ok(Self::Sffz),
            "rf" => Ok(Self::Rf),
            "rfz" => Ok(Self::Rfz),
            "fz" => Ok(Self::Fz),
            _ => Err(DynamicsMapError::UnknownDynamicSymbol {
                symbol: symbol.to_string(),
            }),
        }
    }

    pub fn all_levels() -> &'static [Self] {
        &[
            Self::Niente,
            Self::Ppp,
            Self::Pp,
            Self::P,
            Self::Mp,
            Self::Mf,
            Self::F,
            Self::Ff,
            Self::Fff,
            Self::SubitoP,
            Self::SubitoF,
            Self::Fp,
            Self::Sf,
            Self::Sfz,
            Self::Sffz,
            Self::Rf,
            Self::Rfz,
            Self::Fz,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HairpinKind {
    Crescendo,
    Diminuendo,
    Decrescendo,
    MessaDiVoce,
    CrescendoPocoAPoco,
    DiminuendoAlNiente,
    Morendo,
    Calando,
    Smorzando,
    Perdendosi,
}

impl HairpinKind {
    pub fn chinese_label(&self) -> &'static str {
        match self {
            Self::Crescendo => "渐强",
            Self::Diminuendo => "渐弱",
            Self::Decrescendo => "减弱",
            Self::MessaDiVoce => "先渐强后渐弱",
            Self::CrescendoPocoAPoco => "逐步渐强",
            Self::DiminuendoAlNiente => "渐弱至无声",
            Self::Morendo => "渐逝",
            Self::Calando => "渐弱并渐慢",
            Self::Smorzando => "渐消隐",
            Self::Perdendosi => "渐弱至消失",
        }
    }

    pub fn is_increasing(&self) -> bool {
        matches!(self, Self::Crescendo | Self::CrescendoPocoAPoco)
    }

    pub fn is_decreasing(&self) -> bool {
        matches!(
            self,
            Self::Diminuendo
                | Self::Decrescendo
                | Self::DiminuendoAlNiente
                | Self::Morendo
                | Self::Calando
                | Self::Smorzando
                | Self::Perdendosi
        )
    }

    pub fn is_compound(&self) -> bool {
        matches!(self, Self::MessaDiVoce)
    }

    pub fn is_to_silence(&self) -> bool {
        matches!(
            self,
            Self::DiminuendoAlNiente | Self::Morendo | Self::Smorzando | Self::Perdendosi
        )
    }

    pub fn default_curve(&self) -> DynamicCurveShape {
        match self {
            Self::Crescendo => DynamicCurveShape::EaseIn,
            Self::CrescendoPocoAPoco => DynamicCurveShape::Linear,
            Self::Diminuendo | Self::Decrescendo => DynamicCurveShape::EaseOut,
            Self::MessaDiVoce => DynamicCurveShape::EqualPower,
            Self::DiminuendoAlNiente | Self::Morendo | Self::Smorzando | Self::Perdendosi => {
                DynamicCurveShape::Exponential
            }
            Self::Calando => DynamicCurveShape::SCurve,
        }
    }

    pub fn target_delta_sign(&self) -> i8 {
        if self.is_increasing() {
            1
        } else if self.is_decreasing() {
            -1
        } else {
            0
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DynamicCurveShape {
    Linear,
    Exponential,
    Logarithmic,
    SCurve,
    EaseIn,
    EaseOut,
    Parabolic,
    EqualPower,
    StepSubito,
}

impl DynamicCurveShape {
    pub fn chinese_label(&self) -> &'static str {
        match self {
            Self::Linear => "线性",
            Self::Exponential => "指数",
            Self::Logarithmic => "对数",
            Self::SCurve => "S型平滑",
            Self::EaseIn => "缓入",
            Self::EaseOut => "缓出",
            Self::Parabolic => "抛物线",
            Self::EqualPower => "等功率",
            Self::StepSubito => "突变阶跃",
        }
    }

    pub fn is_monotonic(&self) -> bool {
        !matches!(self, Self::EqualPower)
    }

    pub fn evaluate(&self, raw_t: f64, gamma: f64) -> Result<f64, DynamicsMapError> {
        if !raw_t.is_finite() {
            return Err(DynamicsMapError::NonFiniteFloat {
                field: "raw_t".to_string(),
                value: raw_t,
            });
        }
        if !gamma.is_finite() || !(MIN_CURVE_GAMMA..=MAX_CURVE_GAMMA).contains(&gamma) {
            return Err(DynamicsMapError::InvalidCurveGamma { value: gamma });
        }
        let t = raw_t.clamp(0.0, 1.0);
        let value = match self {
            Self::Linear => t,
            Self::Exponential => {
                let k = (gamma * 2.2).max(0.5);
                let denom = k.exp() - 1.0;
                if denom.abs() < f64::EPSILON {
                    t
                } else {
                    ((k * t).exp() - 1.0) / denom
                }
            }
            Self::Logarithmic => {
                let k = (gamma * 6.0).max(1.0);
                let denom = (1.0 + k).ln();
                if denom.abs() < f64::EPSILON {
                    t
                } else {
                    (1.0 + k * t).ln() / denom
                }
            }
            Self::SCurve => (t * t * (3.0 - 2.0 * t)).powf(gamma),
            Self::EaseIn => t.powf(1.0 + gamma),
            Self::EaseOut => 1.0 - (1.0 - t).powf(1.0 + gamma),
            Self::Parabolic => (t * t).powf(0.5 * gamma + 0.5),
            Self::EqualPower => (t * std::f64::consts::PI).sin().powf(gamma.max(0.5)),
            Self::StepSubito => {
                if t >= 1.0 {
                    1.0
                } else {
                    0.0
                }
            }
        };
        Ok(value.clamp(0.0, 1.0))
    }

    pub fn inverse_approx(&self, target_y: f64, gamma: f64) -> Result<f64, DynamicsMapError> {
        if !target_y.is_finite() {
            return Err(DynamicsMapError::NonFiniteFloat {
                field: "target_y".to_string(),
                value: target_y,
            });
        }
        let y = target_y.clamp(0.0, 1.0);
        if matches!(self, Self::Linear) {
            return Ok(y);
        }
        if matches!(self, Self::StepSubito) {
            return Ok(if y >= 0.5 { 1.0 } else { 0.0 });
        }
        let (mut low, mut high) = (0.0_f64, 1.0_f64);
        for _ in 0..32 {
            let mid = 0.5 * (low + high);
            if self.evaluate(mid, gamma)? < y {
                low = mid;
            } else {
                high = mid;
            }
        }
        Ok(0.5 * (low + high))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum InstrumentResponseProfile {
    PianoPercussive,
    BowedStringSustained,
    WoodwindBreath,
    BrassFlare,
    VocalLyric,
    OrganTerraced,
    HarpPlucked,
    ChoirBlend,
    SynthPad,
}

impl InstrumentResponseProfile {
    pub fn chinese_label(&self) -> &'static str {
        match self {
            Self::PianoPercussive => "钢琴打击响应",
            Self::BowedStringSustained => "拉弦持续响应",
            Self::WoodwindBreath => "木管气息响应",
            Self::BrassFlare => "铜管爆发响应",
            Self::VocalLyric => "人声抒情响应",
            Self::OrganTerraced => "管风琴阶梯响应",
            Self::HarpPlucked => "竖琴拨弦响应",
            Self::ChoirBlend => "合唱融合响应",
            Self::SynthPad => "合成器铺底响应",
        }
    }

    pub fn velocity_weight(&self) -> f64 {
        match self {
            Self::PianoPercussive => 0.90,
            Self::HarpPlucked => 0.85,
            Self::BrassFlare => 0.65,
            Self::OrganTerraced => 0.50,
            Self::WoodwindBreath => 0.40,
            Self::SynthPad => 0.35,
            Self::BowedStringSustained => 0.30,
            Self::VocalLyric | Self::ChoirBlend => 0.25,
        }
    }

    pub fn cc11_weight(&self) -> f64 {
        1.0 - self.velocity_weight()
    }

    pub fn attack_accent_scale(&self) -> f64 {
        match self {
            Self::BrassFlare => 1.25,
            Self::PianoPercussive => 1.15,
            Self::HarpPlucked => 1.05,
            Self::BowedStringSustained => 1.0,
            Self::WoodwindBreath => 0.90,
            Self::VocalLyric => 0.80,
            Self::ChoirBlend => 0.70,
            Self::SynthPad => 0.60,
            Self::OrganTerraced => 0.35,
        }
    }

    pub fn default_cc11_floor(&self) -> u8 {
        match self {
            Self::PianoPercussive | Self::HarpPlucked => 24,
            Self::OrganTerraced => 16,
            Self::BrassFlare => 12,
            Self::WoodwindBreath => 8,
            Self::BowedStringSustained | Self::VocalLyric | Self::ChoirBlend | Self::SynthPad => 0,
        }
    }

    pub fn supports_intra_note_cc11(&self) -> bool {
        !matches!(
            self,
            Self::PianoPercussive | Self::HarpPlucked | Self::OrganTerraced
        )
    }

    pub fn preferred_curve(&self) -> DynamicCurveShape {
        match self {
            Self::PianoPercussive | Self::HarpPlucked => DynamicCurveShape::Linear,
            Self::BowedStringSustained | Self::VocalLyric => DynamicCurveShape::SCurve,
            Self::BrassFlare => DynamicCurveShape::Exponential,
            Self::WoodwindBreath | Self::ChoirBlend => DynamicCurveShape::Logarithmic,
            Self::OrganTerraced => DynamicCurveShape::StepSubito,
            Self::SynthPad => DynamicCurveShape::EaseIn,
        }
    }

    pub fn recommended_step_ticks(&self) -> u32 {
        match self {
            Self::OrganTerraced => 240,
            Self::PianoPercussive | Self::HarpPlucked => 120,
            Self::ChoirBlend | Self::SynthPad => 60,
            Self::BowedStringSustained | Self::WoodwindBreath | Self::BrassFlare => 40,
            Self::VocalLyric => 30,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VelocityMappingMode {
    VelocityOnly,
    Cc11Only,
    HybridWeighted,
    TerracedLayerSwitch,
}

impl VelocityMappingMode {
    pub fn chinese_label(&self) -> &'static str {
        match self {
            Self::VelocityOnly => "仅映射力度",
            Self::Cc11Only => "仅映射表情CC11",
            Self::HybridWeighted => "力度与CC11混合加权",
            Self::TerracedLayerSwitch => "阶梯分层切换",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AccentArticulation {
    None,
    Accent,
    Marcato,
    Tenuto,
    Staccato,
    Sforzando,
    Rinfortzando,
    Portato,
}

impl AccentArticulation {
    pub fn chinese_label(&self) -> &'static str {
        match self {
            Self::None => "无",
            Self::Accent => "重音",
            Self::Marcato => "强重音",
            Self::Tenuto => "保持音",
            Self::Staccato => "断音",
            Self::Sforzando => "突强音",
            Self::Rinfortzando => "加强音",
            Self::Portato => "半连音",
        }
    }

    pub fn velocity_delta(&self) -> i16 {
        match self {
            Self::None => 0,
            Self::Accent => 14,
            Self::Marcato => 22,
            Self::Tenuto => 4,
            Self::Staccato => -2,
            Self::Sforzando => 26,
            Self::Rinfortzando => 18,
            Self::Portato => 2,
        }
    }

    pub fn cc11_attack_boost(&self) -> i16 {
        match self {
            Self::None => 0,
            Self::Accent => 10,
            Self::Marcato => 16,
            Self::Tenuto => 6,
            Self::Staccato => 0,
            Self::Sforzando => 22,
            Self::Rinfortzando => 14,
            Self::Portato => 4,
        }
    }

    pub fn duration_factor(&self) -> f64 {
        match self {
            Self::None | Self::Tenuto => 1.0,
            Self::Accent => 0.95,
            Self::Marcato => 0.80,
            Self::Staccato => 0.50,
            Self::Sforzando => 0.92,
            Self::Rinfortzando => 0.98,
            Self::Portato => 0.78,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ScoreTickPos {
    pub measure: u32,
    pub beat: u32,
    pub tick_in_beat: u32,
    pub absolute_tick: u64,
}

impl ScoreTickPos {
    pub fn from_measure_beat(
        measure: u32,
        beat: u32,
        tick_in_beat: u32,
        numerator: u8,
        denominator: u8,
        ticks_per_quarter: u32,
    ) -> Result<Self, DynamicsMapError> {
        validate_ppq(ticks_per_quarter)?;
        if numerator == 0 || !matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32) {
            return Err(DynamicsMapError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        if measure == 0 || beat == 0 || beat > u32::from(numerator) {
            return Err(DynamicsMapError::InvalidScorePosition { measure, beat });
        }
        let ticks_per_beat = u64::from(ticks_per_quarter) * 4 / u64::from(denominator);
        let ticks_per_measure = ticks_per_beat * u64::from(numerator);
        let absolute_tick = u64::from(measure - 1) * ticks_per_measure
            + u64::from(beat - 1) * ticks_per_beat
            + u64::from(tick_in_beat);
        Ok(Self {
            measure,
            beat,
            tick_in_beat,
            absolute_tick,
        })
    }

    pub fn from_absolute_tick(
        absolute_tick: u64,
        numerator: u8,
        denominator: u8,
        ticks_per_quarter: u32,
    ) -> Result<Self, DynamicsMapError> {
        validate_ppq(ticks_per_quarter)?;
        if numerator == 0 || !matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32) {
            return Err(DynamicsMapError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        let ticks_per_beat = u64::from(ticks_per_quarter) * 4 / u64::from(denominator);
        let ticks_per_measure = ticks_per_beat * u64::from(numerator);
        let measure = (absolute_tick / ticks_per_measure + 1) as u32;
        let rem = absolute_tick % ticks_per_measure;
        let beat = (rem / ticks_per_beat + 1) as u32;
        let tick_in_beat = (rem % ticks_per_beat) as u32;
        Ok(Self {
            measure,
            beat,
            tick_in_beat,
            absolute_tick,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TickRange {
    pub start_tick: u64,
    pub end_tick: u64,
}

impl TickRange {
    pub fn new(start_tick: u64, end_tick: u64) -> Result<Self, DynamicsMapError> {
        if end_tick <= start_tick {
            return Err(DynamicsMapError::InvalidTickRange {
                start_tick,
                end_tick,
            });
        }
        Ok(Self {
            start_tick,
            end_tick,
        })
    }

    pub fn len_ticks(&self) -> u64 {
        self.end_tick.saturating_sub(self.start_tick)
    }

    pub fn contains(&self, tick: u64) -> bool {
        tick >= self.start_tick && tick <= self.end_tick
    }

    pub fn contains_half_open(&self, tick: u64) -> bool {
        tick >= self.start_tick && tick < self.end_tick
    }

    pub fn overlaps(&self, other: &Self) -> bool {
        self.start_tick < other.end_tick && other.start_tick < self.end_tick
    }

    pub fn overlap_start(&self, other: &Self) -> Option<u64> {
        if self.overlaps(other) {
            Some(self.start_tick.max(other.start_tick))
        } else {
            None
        }
    }

    pub fn intersect(&self, other: &Self) -> Option<Self> {
        let start_tick = self.start_tick.max(other.start_tick);
        let end_tick = self.end_tick.min(other.end_tick);
        if end_tick > start_tick {
            Some(Self {
                start_tick,
                end_tick,
            })
        } else {
            None
        }
    }

    pub fn progress(&self, tick: u64) -> f64 {
        if tick <= self.start_tick {
            return 0.0;
        }
        if tick >= self.end_tick {
            return 1.0;
        }
        let span = self.len_ticks() as f64;
        if span <= 0.0 {
            1.0
        } else {
            ((tick - self.start_tick) as f64 / span).clamp(0.0, 1.0)
        }
    }

    pub fn clamp_tick(&self, tick: u64) -> u64 {
        tick.clamp(self.start_tick, self.end_tick)
    }

    pub fn split_at(&self, split_tick: u64) -> Result<(Self, Self), DynamicsMapError> {
        if split_tick <= self.start_tick || split_tick >= self.end_tick {
            return Err(DynamicsMapError::InvalidSplitTick {
                split_tick,
                start_tick: self.start_tick,
                end_tick: self.end_tick,
            });
        }
        Ok((
            Self {
                start_tick: self.start_tick,
                end_tick: split_tick,
            },
            Self {
                start_tick: split_tick,
                end_tick: self.end_tick,
            },
        ))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DynamicMark {
    pub id: u64,
    pub voice_id: u32,
    pub staff_index: u16,
    pub tick: u64,
    pub level: DynamicLevel,
    pub explicit_velocity: Option<u8>,
    pub explicit_cc11: Option<u8>,
    pub subito_ramp_ticks: Option<u32>,
    pub accent: AccentArticulation,
    pub text_override: Option<String>,
}

impl DynamicMark {
    pub fn new(id: u64, voice_id: u32, staff_index: u16, tick: u64, level: DynamicLevel) -> Self {
        Self {
            id,
            voice_id,
            staff_index,
            tick,
            level,
            explicit_velocity: None,
            explicit_cc11: None,
            subito_ramp_ticks: None,
            accent: AccentArticulation::None,
            text_override: None,
        }
    }

    pub fn with_explicit_velocity(mut self, velocity: u8) -> Self {
        self.explicit_velocity = Some(velocity);
        self
    }

    pub fn with_explicit_cc11(mut self, cc11: u8) -> Self {
        self.explicit_cc11 = Some(cc11);
        self
    }

    pub fn with_accent(mut self, accent: AccentArticulation) -> Self {
        self.accent = accent;
        self
    }

    pub fn with_subito_ramp(mut self, ramp_ticks: u32) -> Self {
        self.subito_ramp_ticks = Some(ramp_ticks);
        self
    }

    pub fn with_text_override(mut self, text: impl Into<String>) -> Self {
        self.text_override = Some(text.into());
        self
    }

    pub fn validate(&self) -> Result<(), DynamicsMapError> {
        if let Some(v) = self.explicit_velocity {
            validate_velocity(v, "explicit_velocity")?;
        }
        if let Some(c) = self.explicit_cc11 {
            validate_cc11(c, "explicit_cc11")?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HairpinSpan {
    pub id: u64,
    pub voice_id: u32,
    pub staff_index: u16,
    pub range: TickRange,
    pub kind: HairpinKind,
    pub curve: DynamicCurveShape,
    pub gamma: f64,
    pub start_level: Option<DynamicLevel>,
    pub end_level: Option<DynamicLevel>,
    pub peak_level: Option<DynamicLevel>,
    pub peak_ratio: f64,
    pub start_velocity: Option<u8>,
    pub end_velocity: Option<u8>,
    pub start_cc11: Option<u8>,
    pub end_cc11: Option<u8>,
    pub is_dashed: bool,
    pub label_text: Option<String>,
}

impl HairpinSpan {
    pub fn new(
        id: u64,
        voice_id: u32,
        staff_index: u16,
        range: TickRange,
        kind: HairpinKind,
    ) -> Self {
        Self {
            id,
            voice_id,
            staff_index,
            range,
            kind,
            curve: kind.default_curve(),
            gamma: 1.0,
            start_level: None,
            end_level: None,
            peak_level: None,
            peak_ratio: 0.5,
            start_velocity: None,
            end_velocity: None,
            start_cc11: None,
            end_cc11: None,
            is_dashed: false,
            label_text: None,
        }
    }

    pub fn with_curve(mut self, curve: DynamicCurveShape, gamma: f64) -> Self {
        self.curve = curve;
        self.gamma = gamma;
        self
    }

    pub fn with_levels(mut self, start_level: DynamicLevel, end_level: DynamicLevel) -> Self {
        self.start_level = Some(start_level);
        self.end_level = Some(end_level);
        self
    }

    pub fn with_peak(mut self, peak_level: DynamicLevel, peak_ratio: f64) -> Self {
        self.peak_level = Some(peak_level);
        self.peak_ratio = peak_ratio;
        self
    }

    pub fn with_velocity_bounds(mut self, start_velocity: u8, end_velocity: u8) -> Self {
        self.start_velocity = Some(start_velocity);
        self.end_velocity = Some(end_velocity);
        self
    }

    pub fn with_cc11_bounds(mut self, start_cc11: u8, end_cc11: u8) -> Self {
        self.start_cc11 = Some(start_cc11);
        self.end_cc11 = Some(end_cc11);
        self
    }

    pub fn with_dashed(mut self, is_dashed: bool) -> Self {
        self.is_dashed = is_dashed;
        self
    }

    pub fn validate(&self) -> Result<(), DynamicsMapError> {
        if !self.gamma.is_finite() || !(MIN_CURVE_GAMMA..=MAX_CURVE_GAMMA).contains(&self.gamma) {
            return Err(DynamicsMapError::InvalidCurveGamma { value: self.gamma });
        }
        if !self.peak_ratio.is_finite() || !(0.05..=0.95).contains(&self.peak_ratio) {
            return Err(DynamicsMapError::InvalidPeakRatio {
                value: self.peak_ratio,
            });
        }
        if let Some(v) = self.start_velocity {
            validate_velocity(v, "start_velocity")?;
        }
        if let Some(v) = self.end_velocity {
            validate_velocity(v, "end_velocity")?;
        }
        if let Some(c) = self.start_cc11 {
            validate_cc11(c, "start_cc11")?;
        }
        if let Some(c) = self.end_cc11 {
            validate_cc11(c, "end_cc11")?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VelocityLayerBoundary {
    pub layer_index: usize,
    pub min_velocity: u8,
    pub max_velocity: u8,
    pub cc11_base: u8,
    pub timbre_label: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DynamicMappingConfig {
    pub ticks_per_quarter: u32,
    pub cc11_sample_step_ticks: u32,
    pub mapping_mode: VelocityMappingMode,
    pub instrument_profile: InstrumentResponseProfile,
    pub velocity_weight: f64,
    pub cc11_weight: f64,
    pub cc11_floor: u8,
    pub cc11_ceiling: u8,
    pub velocity_floor: u8,
    pub velocity_ceiling: u8,
    pub cc11_hysteresis: u8,
    pub subito_ramp_ticks: u32,
    pub sforzando_boost: u8,
    pub fp_drop_ratio: f64,
    pub humanize_sigma: f64,
    pub humanize_seed: u64,
    pub global_velocity_offset: i16,
    pub global_cc11_offset: i16,
    pub max_events_per_hairpin: usize,
    pub allow_overlapping_hairpins: bool,
    pub clamp_inverted_hairpins: bool,
    pub level_table: BTreeMap<DynamicLevel, (u8, u8)>,
    pub velocity_layers: Vec<VelocityLayerBoundary>,
}

impl DynamicMappingConfig {
    pub fn from_profile(profile: InstrumentResponseProfile) -> Self {
        let mut level_table = BTreeMap::new();
        for level in DynamicLevel::all_levels() {
            level_table.insert(*level, (level.base_velocity(), level.base_cc11()));
        }
        Self {
            ticks_per_quarter: DEFAULT_TICKS_PER_QUARTER,
            cc11_sample_step_ticks: profile
                .recommended_step_ticks()
                .max(DEFAULT_CC11_SAMPLE_STEP_TICKS / 2),
            mapping_mode: VelocityMappingMode::HybridWeighted,
            instrument_profile: profile,
            velocity_weight: profile.velocity_weight(),
            cc11_weight: profile.cc11_weight(),
            cc11_floor: profile.default_cc11_floor(),
            cc11_ceiling: MAX_CC11_VALUE,
            velocity_floor: MIN_MIDI_VELOCITY,
            velocity_ceiling: MAX_MIDI_VELOCITY,
            cc11_hysteresis: DEFAULT_CC11_HYSTERESIS,
            subito_ramp_ticks: DEFAULT_SUBITO_RAMP_TICKS,
            sforzando_boost: DEFAULT_SFORZANDO_ACCENT_BOOST,
            fp_drop_ratio: DEFAULT_SFORZATO_PIANO_DROP,
            humanize_sigma: 0.0,
            humanize_seed: 0x51A7_9E37_79B9_7F4A,
            global_velocity_offset: 0,
            global_cc11_offset: 0,
            max_events_per_hairpin: MAX_CC11_EVENTS_PER_HAIRPIN,
            allow_overlapping_hairpins: false,
            clamp_inverted_hairpins: false,
            level_table,
            velocity_layers: default_four_layers(),
        }
    }

    pub fn default_piano() -> Self {
        Self::from_profile(InstrumentResponseProfile::PianoPercussive)
    }

    pub fn default_strings() -> Self {
        Self::from_profile(InstrumentResponseProfile::BowedStringSustained)
    }

    pub fn default_woodwinds() -> Self {
        Self::from_profile(InstrumentResponseProfile::WoodwindBreath)
    }

    pub fn default_brass() -> Self {
        Self::from_profile(InstrumentResponseProfile::BrassFlare)
    }

    pub fn default_vocal() -> Self {
        Self::from_profile(InstrumentResponseProfile::VocalLyric)
    }

    pub fn default_organ() -> Self {
        let mut cfg = Self::from_profile(InstrumentResponseProfile::OrganTerraced);
        cfg.mapping_mode = VelocityMappingMode::TerracedLayerSwitch;
        cfg
    }

    pub fn validate(&self) -> Result<(), DynamicsMapError> {
        validate_ppq(self.ticks_per_quarter)?;
        if self.cc11_sample_step_ticks == 0 {
            return Err(DynamicsMapError::InvalidSampleStepTicks { value: 0 });
        }
        if !self.velocity_weight.is_finite()
            || !self.cc11_weight.is_finite()
            || self.velocity_weight < 0.0
            || self.cc11_weight < 0.0
            || (self.velocity_weight + self.cc11_weight) <= f64::EPSILON
        {
            return Err(DynamicsMapError::InvalidWeightPair {
                velocity_weight: self.velocity_weight,
                cc11_weight: self.cc11_weight,
            });
        }
        validate_velocity(self.velocity_floor, "velocity_floor")?;
        validate_velocity(self.velocity_ceiling, "velocity_ceiling")?;
        if self.velocity_floor > self.velocity_ceiling {
            return Err(DynamicsMapError::InvalidFloorCeiling {
                floor: self.velocity_floor,
                ceiling: self.velocity_ceiling,
                field: "velocity".to_string(),
            });
        }
        validate_cc11(self.cc11_floor, "cc11_floor")?;
        validate_cc11(self.cc11_ceiling, "cc11_ceiling")?;
        if self.cc11_floor > self.cc11_ceiling {
            return Err(DynamicsMapError::InvalidFloorCeiling {
                floor: self.cc11_floor,
                ceiling: self.cc11_ceiling,
                field: "cc11".to_string(),
            });
        }
        if !self.fp_drop_ratio.is_finite() || !(0.05..=0.95).contains(&self.fp_drop_ratio) {
            return Err(DynamicsMapError::InvalidDropRatio {
                value: self.fp_drop_ratio,
            });
        }
        if !self.humanize_sigma.is_finite()
            || !(0.0..=MAX_HUMANIZE_SIGMA).contains(&self.humanize_sigma)
        {
            return Err(DynamicsMapError::InvalidHumanizeSigma {
                value: self.humanize_sigma,
            });
        }
        if self.max_events_per_hairpin == 0 {
            return Err(DynamicsMapError::HairpinEventBudgetExceeded {
                hairpin_id: 0,
                estimated: 1,
                limit: 0,
            });
        }
        for (level, &(vel, cc11)) in &self.level_table {
            validate_velocity(vel, &format!("level_table[{}].velocity", level.symbol()))?;
            validate_cc11(cc11, &format!("level_table[{}].cc11", level.symbol()))?;
        }
        validate_velocity_layers(&self.velocity_layers)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MidiVelocityPoint {
    pub tick: u64,
    pub voice_id: u32,
    pub velocity: u8,
    pub raw_velocity: f64,
    pub layer_index: usize,
    pub source_id: Option<u64>,
    pub source_label: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Cc11AutomationEvent {
    pub tick: u64,
    pub voice_id: u32,
    pub controller: u8,
    pub value: u8,
    pub raw_value: f64,
    pub curve_progress: f64,
    pub hairpin_id: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Error,
}

impl DiagnosticSeverity {
    pub fn chinese_label(&self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
            Self::Error => "错误",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DynamicConflictKind {
    OverlappingHairpins,
    InvertedCrescendo,
    InvertedDiminuendo,
    SimultaneousMarks,
    RedundantRestatement,
    OutOfRangeClamp,
    ExtremeJump,
    OrphanEndLevel,
}

impl DynamicConflictKind {
    pub fn chinese_label(&self) -> &'static str {
        match self {
            Self::OverlappingHairpins => "发夹线重叠",
            Self::InvertedCrescendo => "渐强方向倒置",
            Self::InvertedDiminuendo => "渐弱方向倒置",
            Self::SimultaneousMarks => "同刻多记号冲突",
            Self::RedundantRestatement => "冗余重复记号",
            Self::OutOfRangeClamp => "数值越界裁剪",
            Self::ExtremeJump => "相邻突变过大",
            Self::OrphanEndLevel => "孤立终止力度",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DynamicDiagnostic {
    pub severity: DiagnosticSeverity,
    pub kind: DynamicConflictKind,
    pub voice_id: u32,
    pub tick: u64,
    pub message: String,
    pub primary_id: Option<u64>,
    pub secondary_id: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteDynamicInput {
    pub note_id: u64,
    pub voice_id: u32,
    pub staff_index: u16,
    pub start_tick: u64,
    pub duration_ticks: u32,
    pub midi_pitch: u8,
    pub accent: AccentArticulation,
    pub base_velocity_bias: i16,
}

impl NoteDynamicInput {
    pub fn new(
        note_id: u64,
        voice_id: u32,
        staff_index: u16,
        start_tick: u64,
        duration_ticks: u32,
        midi_pitch: u8,
    ) -> Self {
        Self {
            note_id,
            voice_id,
            staff_index,
            start_tick,
            duration_ticks,
            midi_pitch,
            accent: AccentArticulation::None,
            base_velocity_bias: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MappedNoteDynamic {
    pub note_id: u64,
    pub voice_id: u32,
    pub start_tick: u64,
    pub duration_ticks: u32,
    pub velocity: u8,
    pub attack_cc11: u8,
    pub release_cc11: u8,
    pub layer_index: usize,
    pub active_level: DynamicLevel,
    pub active_hairpin_id: Option<u64>,
    pub humanize_delta: i8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VoiceDynamicTimeline {
    pub voice_id: u32,
    pub marks: Vec<DynamicMark>,
    pub hairpins: Vec<HairpinSpan>,
    pub velocity_points: Vec<MidiVelocityPoint>,
    pub cc11_events: Vec<Cc11AutomationEvent>,
    pub diagnostics: Vec<DynamicDiagnostic>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScoreDynamicsReport {
    pub schema_version: u32,
    pub voices: BTreeMap<u32, VoiceDynamicTimeline>,
    pub mapped_notes: Vec<MappedNoteDynamic>,
    pub total_marks: usize,
    pub total_hairpins: usize,
    pub total_cc11_events: usize,
    pub total_diagnostics: usize,
    pub min_velocity_seen: u8,
    pub max_velocity_seen: u8,
    pub min_cc11_seen: u8,
    pub max_cc11_seen: u8,
    pub mean_velocity: f64,
    pub mean_cc11: f64,
    pub dynamic_range_ratio: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DynamicSummaryStats {
    pub velocity_histogram: BTreeMap<u8, usize>,
    pub cc11_histogram: BTreeMap<u8, usize>,
    pub level_usage_counts: BTreeMap<DynamicLevel, usize>,
    pub hairpin_kind_counts: BTreeMap<HairpinKind, usize>,
    pub layer_usage_counts: BTreeMap<usize, usize>,
}

impl DynamicSummaryStats {
    pub fn from_report(report: &ScoreDynamicsReport) -> Self {
        let mut velocity_histogram = BTreeMap::new();
        let mut cc11_histogram = BTreeMap::new();
        let mut level_usage_counts = BTreeMap::new();
        let mut hairpin_kind_counts = BTreeMap::new();
        let mut layer_usage_counts = BTreeMap::new();
        for timeline in report.voices.values() {
            for mark in &timeline.marks {
                *level_usage_counts.entry(mark.level).or_insert(0) += 1;
            }
            for hairpin in &timeline.hairpins {
                *hairpin_kind_counts.entry(hairpin.kind).or_insert(0) += 1;
            }
            for pt in &timeline.velocity_points {
                *velocity_histogram.entry(pt.velocity).or_insert(0) += 1;
                *layer_usage_counts.entry(pt.layer_index).or_insert(0) += 1;
            }
            for ev in &timeline.cc11_events {
                *cc11_histogram.entry(ev.value).or_insert(0) += 1;
            }
        }
        Self {
            velocity_histogram,
            cc11_histogram,
            level_usage_counts,
            hairpin_kind_counts,
            layer_usage_counts,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoreDynamicsAuditResult {
    pub passed: bool,
    pub error_count: usize,
    pub warning_count: usize,
    pub info_count: usize,
    pub max_single_step_cc11_jump: u8,
    pub max_single_step_velocity_jump: u8,
    pub issues: Vec<DynamicDiagnostic>,
}

#[derive(Debug, Clone)]
pub struct DynamicsHairpinMapper {
    config: DynamicMappingConfig,
}

impl DynamicsHairpinMapper {
    pub fn new(config: DynamicMappingConfig) -> Result<Self, DynamicsMapError> {
        config.validate()?;
        Ok(Self { config })
    }

    pub fn config(&self) -> &DynamicMappingConfig {
        &self.config
    }

    pub fn resolve_level_values(&self, level: DynamicLevel) -> (u8, u8) {
        let (base_vel, base_cc11) = match self.config.level_table.get(&level) {
            Some(&pair) => pair,
            None => (level.base_velocity(), level.base_cc11()),
        };
        (
            apply_signed_offset(
                base_vel,
                self.config.global_velocity_offset,
                self.config.velocity_floor,
                self.config.velocity_ceiling,
            ),
            apply_signed_offset(
                base_cc11,
                self.config.global_cc11_offset,
                self.config.cc11_floor,
                self.config.cc11_ceiling,
            ),
        )
    }

    pub fn resolve_velocity_layer(&self, velocity: u8) -> usize {
        for layer in &self.config.velocity_layers {
            if velocity >= layer.min_velocity && velocity <= layer.max_velocity {
                return layer.layer_index;
            }
        }
        if let Some(first) = self.config.velocity_layers.first() {
            if velocity < first.min_velocity {
                return first.layer_index;
            }
        }
        match self.config.velocity_layers.last() {
            Some(last) => last.layer_index,
            None => 0,
        }
    }

    pub fn infer_hairpin_endpoints(
        &self,
        hairpin: &HairpinSpan,
        prev_level: DynamicLevel,
        next_mark: Option<&DynamicMark>,
    ) -> Result<(u8, u8, u8, u8), DynamicsMapError> {
        hairpin.validate()?;
        let default_start = match hairpin.start_level {
            Some(lvl) => self.resolve_level_values(lvl),
            None => self.resolve_level_values(prev_level),
        };
        let start_vel = option_u8_or(hairpin.start_velocity, default_start.0)
            .clamp(self.config.velocity_floor, self.config.velocity_ceiling);
        let start_cc11 = option_u8_or(hairpin.start_cc11, default_start.1)
            .clamp(self.config.cc11_floor, self.config.cc11_ceiling);
        let fallback_end = if hairpin.kind.is_to_silence() {
            (self.config.velocity_floor, self.config.cc11_floor)
        } else if hairpin.kind.is_increasing() {
            (
                start_vel
                    .saturating_add(24)
                    .min(self.config.velocity_ceiling),
                start_cc11.saturating_add(26).min(self.config.cc11_ceiling),
            )
        } else if hairpin.kind.is_decreasing() {
            (
                start_vel.saturating_sub(24).max(self.config.velocity_floor),
                start_cc11.saturating_sub(26).max(self.config.cc11_floor),
            )
        } else {
            (start_vel, start_cc11)
        };
        let end_from_level = match hairpin.end_level {
            Some(lvl) => self.resolve_level_values(lvl),
            None => match next_mark {
                Some(m) => self.resolve_level_values(m.level),
                None => fallback_end,
            },
        };
        let mut end_vel = option_u8_or(hairpin.end_velocity, end_from_level.0)
            .clamp(self.config.velocity_floor, self.config.velocity_ceiling);
        let mut end_cc11 = option_u8_or(hairpin.end_cc11, end_from_level.1)
            .clamp(self.config.cc11_floor, self.config.cc11_ceiling);
        if self.config.clamp_inverted_hairpins {
            if hairpin.kind.is_increasing() {
                end_vel = end_vel.max(start_vel);
                end_cc11 = end_cc11.max(start_cc11);
            } else if hairpin.kind.is_decreasing() {
                end_vel = end_vel.min(start_vel);
                end_cc11 = end_cc11.min(start_cc11);
            }
        }
        Ok((start_vel, end_vel, start_cc11, end_cc11))
    }

    pub fn sample_hairpin_at(
        &self,
        hairpin: &HairpinSpan,
        tick: u64,
        start_vel: u8,
        end_vel: u8,
        start_cc11: u8,
        end_cc11: u8,
    ) -> Result<(f64, f64, f64), DynamicsMapError> {
        let linear_t = hairpin.range.progress(tick);
        if hairpin.kind.is_compound() {
            let (peak_vel, peak_cc11) = match hairpin.peak_level {
                Some(lvl) => self.resolve_level_values(lvl),
                None => (
                    start_vel
                        .saturating_add(28)
                        .min(self.config.velocity_ceiling),
                    start_cc11.saturating_add(30).min(self.config.cc11_ceiling),
                ),
            };
            let ratio = hairpin.peak_ratio.clamp(0.05, 0.95);
            if linear_t <= ratio {
                let eased = hairpin.curve.evaluate(linear_t / ratio, hairpin.gamma)?;
                return Ok((
                    lerp_f64(f64::from(start_vel), f64::from(peak_vel), eased),
                    lerp_f64(f64::from(start_cc11), f64::from(peak_cc11), eased),
                    eased,
                ));
            }
            let eased = hairpin
                .curve
                .evaluate((linear_t - ratio) / (1.0 - ratio), hairpin.gamma)?;
            return Ok((
                lerp_f64(f64::from(peak_vel), f64::from(end_vel), eased),
                lerp_f64(f64::from(peak_cc11), f64::from(end_cc11), eased),
                eased,
            ));
        }
        let shaped = hairpin.curve.evaluate(linear_t, hairpin.gamma)?;
        Ok((
            lerp_f64(f64::from(start_vel), f64::from(end_vel), shaped),
            lerp_f64(f64::from(start_cc11), f64::from(end_cc11), shaped),
            shaped,
        ))
    }

    pub fn validate_voice_events(
        &self,
        voice_id: u32,
        marks: &[DynamicMark],
        hairpins: &[HairpinSpan],
    ) -> Vec<DynamicDiagnostic> {
        let mut diagnostics = Vec::new();
        let mut mark_by_tick: BTreeMap<u64, Vec<&DynamicMark>> = BTreeMap::new();
        for mark in marks {
            mark_by_tick.entry(mark.tick).or_default().push(mark);
        }
        for (&tick, group) in &mark_by_tick {
            if group.len() > 1 {
                diagnostics.push(DynamicDiagnostic {
                    severity: DiagnosticSeverity::Warning,
                    kind: DynamicConflictKind::SimultaneousMarks,
                    voice_id,
                    tick,
                    message: format!(
                        "声部 {voice_id} 在刻度 {tick} 存在 {} 个同时生效的力度记号",
                        group.len()
                    ),
                    primary_id: Some(group[0].id),
                    secondary_id: Some(group[1].id),
                });
            }
        }
        let mut prev_mark: Option<&DynamicMark> = None;
        for mark in marks {
            if let Some(prev) = prev_mark {
                if prev.level == mark.level
                    && prev.explicit_velocity == mark.explicit_velocity
                    && prev.explicit_cc11 == mark.explicit_cc11
                    && mark.level.is_sustained_state()
                {
                    diagnostics.push(DynamicDiagnostic {
                        severity: DiagnosticSeverity::Info,
                        kind: DynamicConflictKind::RedundantRestatement,
                        voice_id,
                        tick: mark.tick,
                        message: format!(
                            "声部 {voice_id} 在刻度 {} 重复标注了相同的力度记号 {}",
                            mark.tick,
                            mark.level.symbol()
                        ),
                        primary_id: Some(prev.id),
                        secondary_id: Some(mark.id),
                    });
                }
            }
            prev_mark = Some(mark);
        }
        for i in 0..hairpins.len() {
            for j in (i + 1)..hairpins.len() {
                if let Some(overlap_tick) = hairpins[i].range.overlap_start(&hairpins[j].range) {
                    diagnostics.push(DynamicDiagnostic {
                        severity: if self.config.allow_overlapping_hairpins {
                            DiagnosticSeverity::Warning
                        } else {
                            DiagnosticSeverity::Error
                        },
                        kind: DynamicConflictKind::OverlappingHairpins,
                        voice_id,
                        tick: overlap_tick,
                        message: format!(
                            "声部 {voice_id} 的发夹线 #{} 与 #{} 在刻度 {overlap_tick} 存在重叠",
                            hairpins[i].id, hairpins[j].id
                        ),
                        primary_id: Some(hairpins[i].id),
                        secondary_id: Some(hairpins[j].id),
                    });
                }
            }
            let hp = &hairpins[i];
            if let (Some(sl), Some(el)) = (hp.start_level, hp.end_level) {
                if hp.kind.is_increasing() && el.rank() < sl.rank() {
                    diagnostics.push(DynamicDiagnostic {
                        severity: DiagnosticSeverity::Warning,
                        kind: DynamicConflictKind::InvertedCrescendo,
                        voice_id,
                        tick: hp.range.start_tick,
                        message: format!(
                            "发夹线 #{} 标记为{}，但起始力度 {} 高于终止力度 {}",
                            hp.id,
                            hp.kind.chinese_label(),
                            sl.symbol(),
                            el.symbol()
                        ),
                        primary_id: Some(hp.id),
                        secondary_id: None,
                    });
                } else if hp.kind.is_decreasing() && el.rank() > sl.rank() {
                    diagnostics.push(DynamicDiagnostic {
                        severity: DiagnosticSeverity::Warning,
                        kind: DynamicConflictKind::InvertedDiminuendo,
                        voice_id,
                        tick: hp.range.start_tick,
                        message: format!(
                            "发夹线 #{} 标记为{}，但起始力度 {} 低于终止力度 {}",
                            hp.id,
                            hp.kind.chinese_label(),
                            sl.symbol(),
                            el.symbol()
                        ),
                        primary_id: Some(hp.id),
                        secondary_id: None,
                    });
                }
            }
        }
        diagnostics
    }

    pub fn compile_voice(
        &self,
        voice_id: u32,
        marks: &[DynamicMark],
        hairpins: &[HairpinSpan],
    ) -> Result<VoiceDynamicTimeline, DynamicsMapError> {
        if marks.len() > MAX_MARKS_PER_VOICE {
            return Err(DynamicsMapError::VoiceMarkLimitExceeded {
                voice_id,
                count: marks.len(),
                limit: MAX_MARKS_PER_VOICE,
            });
        }
        if hairpins.len() > MAX_HAIRPINS_PER_VOICE {
            return Err(DynamicsMapError::VoiceHairpinLimitExceeded {
                voice_id,
                count: hairpins.len(),
                limit: MAX_HAIRPINS_PER_VOICE,
            });
        }
        let mut seen_mark_ids = BTreeSet::new();
        let mut sorted_marks = Vec::with_capacity(marks.len());
        for mark in marks {
            if mark.voice_id != voice_id {
                return Err(DynamicsMapError::MismatchedVoiceId {
                    wanted: voice_id,
                    actual: mark.voice_id,
                });
            }
            mark.validate()?;
            if !seen_mark_ids.insert(mark.id) {
                return Err(DynamicsMapError::DuplicateMarkId { id: mark.id });
            }
            sorted_marks.push(mark.clone());
        }
        sorted_marks.sort_by_key(|m| (m.tick, m.id));

        let mut seen_hp_ids = BTreeSet::new();
        let mut sorted_hairpins = Vec::with_capacity(hairpins.len());
        for hp in hairpins {
            if hp.voice_id != voice_id {
                return Err(DynamicsMapError::MismatchedVoiceId {
                    wanted: voice_id,
                    actual: hp.voice_id,
                });
            }
            hp.validate()?;
            if !seen_hp_ids.insert(hp.id) {
                return Err(DynamicsMapError::DuplicateHairpinId { id: hp.id });
            }
            sorted_hairpins.push(hp.clone());
        }
        sorted_hairpins.sort_by_key(|h| (h.range.start_tick, h.range.end_tick, h.id));

        if !self.config.allow_overlapping_hairpins {
            for i in 0..sorted_hairpins.len() {
                for j in (i + 1)..sorted_hairpins.len() {
                    if let Some(overlap_tick) = sorted_hairpins[i]
                        .range
                        .overlap_start(&sorted_hairpins[j].range)
                    {
                        return Err(DynamicsMapError::OverlappingHairpins {
                            voice_id,
                            first_id: sorted_hairpins[i].id,
                            second_id: sorted_hairpins[j].id,
                            overlap_tick,
                        });
                    }
                }
            }
        }

        let mut diagnostics = self.validate_voice_events(voice_id, &sorted_marks, &sorted_hairpins);
        let mut velocity_points = Vec::new();
        let mut raw_cc11_events = Vec::new();
        for mark in &sorted_marks {
            let (default_vel, default_cc11) = self.resolve_level_values(mark.level);
            let raw_vel = f64::from(option_u8_or(mark.explicit_velocity, default_vel))
                + f64::from(mark.accent.velocity_delta())
                    * self.config.instrument_profile.attack_accent_scale();
            let clamped_vel = clamp_f64_to_u8(
                raw_vel,
                self.config.velocity_floor,
                self.config.velocity_ceiling,
            );
            let raw_cc11 = f64::from(option_u8_or(mark.explicit_cc11, default_cc11))
                + f64::from(mark.accent.cc11_attack_boost());
            let clamped_cc11 =
                clamp_f64_to_u8(raw_cc11, self.config.cc11_floor, self.config.cc11_ceiling);
            velocity_points.push(MidiVelocityPoint {
                tick: mark.tick,
                voice_id,
                velocity: clamped_vel,
                raw_velocity: raw_vel,
                layer_index: self.resolve_velocity_layer(clamped_vel),
                source_id: Some(mark.id),
                source_label: mark.level.symbol().to_string(),
            });
            if mark.level == DynamicLevel::Fp {
                let drop_ticks = match mark.subito_ramp_ticks {
                    Some(v) if v > 0 => v,
                    _ => self.config.subito_ramp_ticks.max(1),
                };
                raw_cc11_events.extend(self.build_fp_envelope(
                    voice_id,
                    mark.tick,
                    mark.level,
                    mark.level.settle_level(),
                    drop_ticks,
                )?);
            } else if mark.level.is_instantaneous_accent() {
                raw_cc11_events.extend(self.build_sfz_envelope(
                    voice_id,
                    mark.tick,
                    mark.level,
                    (self.config.ticks_per_quarter / 4).max(1),
                )?);
            } else {
                raw_cc11_events.push(Cc11AutomationEvent {
                    tick: mark.tick,
                    voice_id,
                    controller: MIDI_CC_EXPRESSION,
                    value: clamped_cc11,
                    raw_value: raw_cc11,
                    curve_progress: 0.0,
                    hairpin_id: None,
                });
            }
        }

        let mut active_level = DynamicLevel::Mf;
        for hp in &sorted_hairpins {
            if let Some(prev) = sorted_marks
                .iter()
                .rev()
                .find(|m| m.tick <= hp.range.start_tick)
            {
                active_level = prev.level.settle_level();
            }
            let next_mark = sorted_marks.iter().find(|m| m.tick >= hp.range.end_tick);
            if hp.end_level.is_none() && next_mark.is_none() && !hp.kind.is_to_silence() {
                diagnostics.push(DynamicDiagnostic {
                    severity: DiagnosticSeverity::Info,
                    kind: DynamicConflictKind::OrphanEndLevel,
                    voice_id,
                    tick: hp.range.end_tick,
                    message: format!("发夹线 #{} 缺乏明确终止力度记号，已按默认跨度估算", hp.id),
                    primary_id: Some(hp.id),
                    secondary_id: None,
                });
            }
            let (sv, ev, sc, ec) = self.infer_hairpin_endpoints(hp, active_level, next_mark)?;
            let step = u64::from(self.config.cc11_sample_step_ticks);
            let estimated = (hp.range.len_ticks() / step).saturating_add(2) as usize;
            if estimated > self.config.max_events_per_hairpin {
                return Err(DynamicsMapError::HairpinEventBudgetExceeded {
                    hairpin_id: hp.id,
                    estimated,
                    limit: self.config.max_events_per_hairpin,
                });
            }
            let mut tick = hp.range.start_tick;
            loop {
                let (rv, rc, progress) = self.sample_hairpin_at(hp, tick, sv, ev, sc, ec)?;
                let mapped_vel = self.apply_mapping_mode_velocity(rv, rc);
                let mapped_cc11 = self.apply_mapping_mode_cc11(rv, rc);
                if tick == hp.range.start_tick || tick == hp.range.end_tick {
                    velocity_points.push(MidiVelocityPoint {
                        tick,
                        voice_id,
                        velocity: mapped_vel,
                        raw_velocity: rv,
                        layer_index: self.resolve_velocity_layer(mapped_vel),
                        source_id: Some(hp.id),
                        source_label: hp.kind.chinese_label().to_string(),
                    });
                }
                raw_cc11_events.push(Cc11AutomationEvent {
                    tick,
                    voice_id,
                    controller: MIDI_CC_EXPRESSION,
                    value: mapped_cc11,
                    raw_value: rc,
                    curve_progress: progress,
                    hairpin_id: Some(hp.id),
                });
                if tick >= hp.range.end_tick {
                    break;
                }
                tick = tick.saturating_add(step).min(hp.range.end_tick);
            }
        }
        velocity_points.sort_by_key(|p| (p.tick, option_u64_or_zero(p.source_id)));
        raw_cc11_events.sort_by_key(|e| (e.tick, option_u64_or_zero(e.hairpin_id)));
        let cc11_events = self.apply_hysteresis_thinning(&raw_cc11_events);
        Ok(VoiceDynamicTimeline {
            voice_id,
            marks: sorted_marks,
            hairpins: sorted_hairpins,
            velocity_points,
            cc11_events,
            diagnostics,
        })
    }

    pub fn apply_hysteresis_thinning(
        &self,
        events: &[Cc11AutomationEvent],
    ) -> Vec<Cc11AutomationEvent> {
        if events.len() <= 2 || self.config.cc11_hysteresis == 0 {
            return events.to_vec();
        }
        let mut out = Vec::with_capacity(events.len());
        let last_idx = events.len() - 1;
        for (idx, ev) in events.iter().enumerate() {
            if idx == 0 || idx == last_idx {
                out.push(ev.clone());
                continue;
            }
            if let Some(prev) = out.last() {
                if prev.hairpin_id != ev.hairpin_id
                    || ev.value.abs_diff(prev.value) >= self.config.cc11_hysteresis
                {
                    out.push(ev.clone());
                }
            }
        }
        out
    }

    pub fn evaluate_at_tick(
        &self,
        timeline: &VoiceDynamicTimeline,
        tick: u64,
    ) -> (u8, u8, DynamicLevel, Option<u64>) {
        let mut active_level = DynamicLevel::Mf;
        let (mut vel, mut cc11) = self.resolve_level_values(active_level);
        for mark in &timeline.marks {
            if mark.tick <= tick {
                active_level = mark.level.settle_level();
                let (lvl_vel, lvl_cc11) = self.resolve_level_values(active_level);
                vel = option_u8_or(mark.explicit_velocity, lvl_vel);
                cc11 = option_u8_or(mark.explicit_cc11, lvl_cc11);
            } else {
                break;
            }
        }
        let mut active_hairpin_id = None;
        for hp in &timeline.hairpins {
            if hp.range.contains(tick) {
                active_hairpin_id = Some(hp.id);
                let next_mark = timeline.marks.iter().find(|m| m.tick >= hp.range.end_tick);
                if let Ok((sv, ev, sc, ec)) =
                    self.infer_hairpin_endpoints(hp, active_level, next_mark)
                {
                    if let Ok((rv, rc, _)) = self.sample_hairpin_at(hp, tick, sv, ev, sc, ec) {
                        vel = self.apply_mapping_mode_velocity(rv, rc);
                        cc11 = self.apply_mapping_mode_cc11(rv, rc);
                    }
                }
                break;
            }
        }
        (
            vel.clamp(self.config.velocity_floor, self.config.velocity_ceiling),
            cc11.clamp(self.config.cc11_floor, self.config.cc11_ceiling),
            active_level,
            active_hairpin_id,
        )
    }

    pub fn map_notes(
        &self,
        timelines: &BTreeMap<u32, VoiceDynamicTimeline>,
        notes: &[NoteDynamicInput],
    ) -> Result<Vec<MappedNoteDynamic>, DynamicsMapError> {
        let mut seen_note_ids = BTreeSet::new();
        let mut mapped = Vec::with_capacity(notes.len());
        for note in notes {
            if !seen_note_ids.insert(note.note_id) {
                return Err(DynamicsMapError::DuplicateNoteId { id: note.note_id });
            }
            let timeline =
                timelines
                    .get(&note.voice_id)
                    .ok_or(DynamicsMapError::MissingVoiceTimeline {
                        voice_id: note.voice_id,
                    })?;
            let (base_vel, attack_cc11, active_level, active_hairpin_id) =
                self.evaluate_at_tick(timeline, note.start_tick);
            let release_tick = note
                .start_tick
                .saturating_add(u64::from(note.duration_ticks));
            let (_, release_cc11, _, _) = self.evaluate_at_tick(timeline, release_tick);
            let humanize_delta = if self.config.humanize_sigma > 0.0 {
                let sample = deterministic_normal_approx(
                    self.config.humanize_seed,
                    note.note_id,
                    note.start_tick,
                );
                (sample * self.config.humanize_sigma)
                    .round()
                    .clamp(-18.0, 18.0) as i8
            } else {
                0
            };
            let total_offset = note
                .accent
                .velocity_delta()
                .saturating_add(note.base_velocity_bias)
                .saturating_add(i16::from(humanize_delta));
            let final_vel = apply_signed_offset(
                base_vel,
                total_offset,
                self.config.velocity_floor,
                self.config.velocity_ceiling,
            );
            let scaled_duration =
                (f64::from(note.duration_ticks) * note.accent.duration_factor()).round() as u32;
            mapped.push(MappedNoteDynamic {
                note_id: note.note_id,
                voice_id: note.voice_id,
                start_tick: note.start_tick,
                duration_ticks: scaled_duration.max(1),
                velocity: final_vel,
                attack_cc11: apply_signed_offset(
                    attack_cc11,
                    note.accent.cc11_attack_boost(),
                    self.config.cc11_floor,
                    self.config.cc11_ceiling,
                ),
                release_cc11,
                layer_index: self.resolve_velocity_layer(final_vel),
                active_level,
                active_hairpin_id,
                humanize_delta,
            });
        }
        mapped.sort_by_key(|n| (n.start_tick, n.voice_id, n.note_id));
        Ok(mapped)
    }

    pub fn compile_score(
        &self,
        marks: &[DynamicMark],
        hairpins: &[HairpinSpan],
        notes: &[NoteDynamicInput],
    ) -> Result<ScoreDynamicsReport, DynamicsMapError> {
        let mut voice_ids = BTreeSet::new();
        let mut marks_by_voice: BTreeMap<u32, Vec<DynamicMark>> = BTreeMap::new();
        let mut hairpins_by_voice: BTreeMap<u32, Vec<HairpinSpan>> = BTreeMap::new();
        for mark in marks {
            voice_ids.insert(mark.voice_id);
            marks_by_voice
                .entry(mark.voice_id)
                .or_default()
                .push(mark.clone());
        }
        for hp in hairpins {
            voice_ids.insert(hp.voice_id);
            hairpins_by_voice
                .entry(hp.voice_id)
                .or_default()
                .push(hp.clone());
        }
        for note in notes {
            voice_ids.insert(note.voice_id);
        }
        let mut voices = BTreeMap::new();
        for voice_id in voice_ids {
            let v_marks = match marks_by_voice.remove(&voice_id) {
                Some(v) => v,
                None => Vec::new(),
            };
            let v_hairpins = match hairpins_by_voice.remove(&voice_id) {
                Some(v) => v,
                None => Vec::new(),
            };
            voices.insert(
                voice_id,
                self.compile_voice(voice_id, &v_marks, &v_hairpins)?,
            );
        }
        let mapped_notes = self.map_notes(&voices, notes)?;
        let (mut total_marks, mut total_hairpins, mut total_cc11_events, mut total_diagnostics) =
            (0usize, 0usize, 0usize, 0usize);
        let (mut min_vel, mut max_vel) = (MAX_MIDI_VELOCITY, MIN_MIDI_VELOCITY);
        let (mut min_cc11, mut max_cc11) = (MAX_CC11_VALUE, 0_u8);
        let (mut vel_sum, mut vel_count, mut cc11_sum, mut cc11_count) =
            (0_u64, 0_u64, 0_u64, 0_u64);
        for timeline in voices.values() {
            total_marks += timeline.marks.len();
            total_hairpins += timeline.hairpins.len();
            total_cc11_events += timeline.cc11_events.len();
            total_diagnostics += timeline.diagnostics.len();
            for pt in &timeline.velocity_points {
                min_vel = min_vel.min(pt.velocity);
                max_vel = max_vel.max(pt.velocity);
                vel_sum += u64::from(pt.velocity);
                vel_count += 1;
            }
            for ev in &timeline.cc11_events {
                min_cc11 = min_cc11.min(ev.value);
                max_cc11 = max_cc11.max(ev.value);
                cc11_sum += u64::from(ev.value);
                cc11_count += 1;
            }
        }
        for note in &mapped_notes {
            min_vel = min_vel.min(note.velocity);
            max_vel = max_vel.max(note.velocity);
            vel_sum += u64::from(note.velocity);
            vel_count += 1;
        }
        if vel_count == 0 {
            min_vel = 0;
            max_vel = 0;
        }
        if cc11_count == 0 {
            min_cc11 = 0;
            max_cc11 = 0;
        }
        let mean_velocity = if vel_count > 0 {
            vel_sum as f64 / vel_count as f64
        } else {
            0.0
        };
        let mean_cc11 = if cc11_count > 0 {
            cc11_sum as f64 / cc11_count as f64
        } else {
            0.0
        };
        let dynamic_range_ratio = if max_vel > 0 && min_vel > 0 {
            f64::from(max_vel) / f64::from(min_vel)
        } else {
            0.0
        };
        Ok(ScoreDynamicsReport {
            schema_version: SPEC_SCHEMA_VERSION,
            voices,
            mapped_notes,
            total_marks,
            total_hairpins,
            total_cc11_events,
            total_diagnostics,
            min_velocity_seen: min_vel,
            max_velocity_seen: max_vel,
            min_cc11_seen: min_cc11,
            max_cc11_seen: max_cc11,
            mean_velocity,
            mean_cc11,
            dynamic_range_ratio,
        })
    }

    pub fn build_fp_envelope(
        &self,
        voice_id: u32,
        tick: u64,
        peak_level: DynamicLevel,
        target_level: DynamicLevel,
        drop_ticks: u32,
    ) -> Result<Vec<Cc11AutomationEvent>, DynamicsMapError> {
        if drop_ticks == 0 {
            return Err(DynamicsMapError::InvalidDropTicks { value: 0 });
        }
        let (_, peak_cc11) = self.resolve_level_values(peak_level);
        let (_, target_cc11) = self.resolve_level_values(target_level);
        let ratio_floor = ((f64::from(peak_cc11) * (1.0 - self.config.fp_drop_ratio)).round()
            as u8)
            .max(self.config.cc11_floor);
        let clamped_target = target_cc11.min(ratio_floor);
        let mut events = Vec::with_capacity(5);
        for i in 0..=4_u64 {
            let t = i as f64 / 4.0;
            let raw = lerp_f64(f64::from(peak_cc11), f64::from(clamped_target), t);
            events.push(Cc11AutomationEvent {
                tick: tick.saturating_add((u64::from(drop_ticks) * i) / 4),
                voice_id,
                controller: MIDI_CC_EXPRESSION,
                value: clamp_f64_to_u8(raw, self.config.cc11_floor, self.config.cc11_ceiling),
                raw_value: raw,
                curve_progress: t,
                hairpin_id: None,
            });
        }
        Ok(events)
    }

    pub fn build_sfz_envelope(
        &self,
        voice_id: u32,
        tick: u64,
        base_level: DynamicLevel,
        hold_ticks: u32,
    ) -> Result<Vec<Cc11AutomationEvent>, DynamicsMapError> {
        if hold_ticks == 0 {
            return Err(DynamicsMapError::InvalidDropTicks { value: 0 });
        }
        let (_, base_cc11) = self.resolve_level_values(base_level);
        let boost = (f64::from(self.config.sforzando_boost)
            * self.config.instrument_profile.attack_accent_scale())
        .round() as u8;
        let peak_cc11 = base_cc11
            .saturating_add(boost)
            .min(self.config.cc11_ceiling);
        let settle_cc11 = base_cc11.max(self.config.cc11_floor);
        let mid_tick = tick.saturating_add((u64::from(hold_ticks) / 4).max(1));
        Ok(vec![
            Cc11AutomationEvent {
                tick,
                voice_id,
                controller: MIDI_CC_EXPRESSION,
                value: peak_cc11,
                raw_value: f64::from(peak_cc11),
                curve_progress: 0.0,
                hairpin_id: None,
            },
            Cc11AutomationEvent {
                tick: mid_tick,
                voice_id,
                controller: MIDI_CC_EXPRESSION,
                value: ((u16::from(peak_cc11) + u16::from(settle_cc11)) / 2) as u8,
                raw_value: 0.5 * (f64::from(peak_cc11) + f64::from(settle_cc11)),
                curve_progress: 0.5,
                hairpin_id: None,
            },
            Cc11AutomationEvent {
                tick: tick.saturating_add(u64::from(hold_ticks)),
                voice_id,
                controller: MIDI_CC_EXPRESSION,
                value: settle_cc11,
                raw_value: f64::from(settle_cc11),
                curve_progress: 1.0,
                hairpin_id: None,
            },
        ])
    }

    pub fn compute_continuity_score(&self, timeline: &VoiceDynamicTimeline) -> f64 {
        if timeline.cc11_events.len() < 2 {
            return 1.0;
        }
        let (mut max_jump, mut total_jump) = (0_u8, 0_u64);
        for pair in timeline.cc11_events.windows(2) {
            let diff = pair[1].value.abs_diff(pair[0].value);
            max_jump = max_jump.max(diff);
            total_jump += u64::from(diff);
        }
        let mean_jump = total_jump as f64 / (timeline.cc11_events.len() - 1) as f64;
        (1.0 - ((f64::from(max_jump) / 127.0) * 0.6 + (mean_jump / 32.0) * 0.4)).clamp(0.0, 1.0)
    }

    pub fn verify_monotonicity(
        &self,
        events: &[Cc11AutomationEvent],
        non_decreasing: bool,
    ) -> bool {
        events.windows(2).all(|pair| {
            if non_decreasing {
                pair[1].value >= pair[0].value
            } else {
                pair[1].value <= pair[0].value
            }
        })
    }

    pub fn audit_report(
        &self,
        report: &ScoreDynamicsReport,
        max_allowed_cc11_jump: u8,
        max_allowed_velocity_jump: u8,
    ) -> ScoreDynamicsAuditResult {
        let mut issues = Vec::new();
        let (mut max_cc11_jump, mut max_vel_jump) = (0_u8, 0_u8);
        for timeline in report.voices.values() {
            issues.extend(timeline.diagnostics.clone());
            for pair in timeline.cc11_events.windows(2) {
                let jump = pair[1].value.abs_diff(pair[0].value);
                max_cc11_jump = max_cc11_jump.max(jump);
                if jump > max_allowed_cc11_jump {
                    issues.push(DynamicDiagnostic {
                        severity: DiagnosticSeverity::Warning,
                        kind: DynamicConflictKind::ExtremeJump,
                        voice_id: timeline.voice_id,
                        tick: pair[1].tick,
                        message: format!("声部 {} 在刻度 {} 的 CC11 跳变达到 {jump}，超过阈值 {max_allowed_cc11_jump}", timeline.voice_id, pair[1].tick),
                        primary_id: pair[0].hairpin_id,
                        secondary_id: pair[1].hairpin_id,
                    });
                }
            }
            for pair in timeline.velocity_points.windows(2) {
                let jump = pair[1].velocity.abs_diff(pair[0].velocity);
                max_vel_jump = max_vel_jump.max(jump);
                if jump > max_allowed_velocity_jump {
                    issues.push(DynamicDiagnostic {
                        severity: DiagnosticSeverity::Warning,
                        kind: DynamicConflictKind::ExtremeJump,
                        voice_id: timeline.voice_id,
                        tick: pair[1].tick,
                        message: format!("声部 {} 在刻度 {} 的 MIDI 力度跳变达到 {jump}，超过阈值 {max_allowed_velocity_jump}", timeline.voice_id, pair[1].tick),
                        primary_id: pair[0].source_id,
                        secondary_id: pair[1].source_id,
                    });
                }
            }
        }
        let error_count = issues
            .iter()
            .filter(|d| d.severity == DiagnosticSeverity::Error)
            .count();
        let warning_count = issues
            .iter()
            .filter(|d| d.severity == DiagnosticSeverity::Warning)
            .count();
        let info_count = issues
            .iter()
            .filter(|d| d.severity == DiagnosticSeverity::Info)
            .count();
        ScoreDynamicsAuditResult {
            passed: error_count == 0,
            error_count,
            warning_count,
            info_count,
            max_single_step_cc11_jump: max_cc11_jump,
            max_single_step_velocity_jump: max_vel_jump,
            issues,
        }
    }

    pub fn export_csv_summary(&self, report: &ScoreDynamicsReport) -> String {
        let mut out =
            String::from("voice_id,marks,hairpins,cc11_events,diagnostics,continuity_score\n");
        for (&voice_id, timeline) in &report.voices {
            let score = self.compute_continuity_score(timeline);
            out.push_str(&format!(
                "{voice_id},{},{},{},{},{score:.4}\n",
                timeline.marks.len(),
                timeline.hairpins.len(),
                timeline.cc11_events.len(),
                timeline.diagnostics.len()
            ));
        }
        out
    }

    pub fn export_cc11_timeline_tsv(&self, timeline: &VoiceDynamicTimeline) -> String {
        let mut out =
            String::from("tick\tvoice_id\tcontroller\tvalue\traw_value\tprogress\thairpin_id\n");
        for ev in &timeline.cc11_events {
            let hp = match ev.hairpin_id {
                Some(id) => id.to_string(),
                None => "-".to_string(),
            };
            out.push_str(&format!(
                "{}\t{}\t{}\t{}\t{:.2}\t{:.4}\t{hp}\n",
                ev.tick, ev.voice_id, ev.controller, ev.value, ev.raw_value, ev.curve_progress
            ));
        }
        out
    }

    pub fn supported_controller_numbers() -> [u8; 3] {
        [MIDI_CC_EXPRESSION, MIDI_CC_MODULATION, MIDI_CC_VOLUME]
    }

    fn apply_mapping_mode_velocity(&self, raw_vel: f64, raw_cc11: f64) -> u8 {
        let blended = match self.config.mapping_mode {
            VelocityMappingMode::VelocityOnly => raw_vel,
            VelocityMappingMode::Cc11Only => f64::from(
                self.config.velocity_floor
                    + (self.config.velocity_ceiling - self.config.velocity_floor) / 2,
            ),
            VelocityMappingMode::HybridWeighted => {
                let total = self.config.velocity_weight + self.config.cc11_weight;
                raw_vel * (0.5 + 0.5 * (self.config.velocity_weight / total))
                    + raw_cc11 * (0.5 * (self.config.cc11_weight / total))
            }
            VelocityMappingMode::TerracedLayerSwitch => {
                let idx = self.resolve_velocity_layer(clamp_f64_to_u8(
                    raw_vel,
                    self.config.velocity_floor,
                    self.config.velocity_ceiling,
                ));
                match self
                    .config
                    .velocity_layers
                    .iter()
                    .find(|l| l.layer_index == idx)
                {
                    Some(l) => 0.5 * (f64::from(l.min_velocity) + f64::from(l.max_velocity)),
                    None => raw_vel,
                }
            }
        };
        clamp_f64_to_u8(
            blended,
            self.config.velocity_floor,
            self.config.velocity_ceiling,
        )
    }

    fn apply_mapping_mode_cc11(&self, raw_vel: f64, raw_cc11: f64) -> u8 {
        let blended = match self.config.mapping_mode {
            VelocityMappingMode::VelocityOnly => f64::from(self.config.cc11_ceiling),
            VelocityMappingMode::Cc11Only | VelocityMappingMode::TerracedLayerSwitch => raw_cc11,
            VelocityMappingMode::HybridWeighted => {
                let total = self.config.velocity_weight + self.config.cc11_weight;
                raw_cc11 * (0.5 + 0.5 * (self.config.cc11_weight / total))
                    + raw_vel * (0.5 * (self.config.velocity_weight / total))
            }
        };
        clamp_f64_to_u8(blended, self.config.cc11_floor, self.config.cc11_ceiling)
    }
}

pub fn default_four_layers() -> Vec<VelocityLayerBoundary> {
    vec![
        VelocityLayerBoundary {
            layer_index: 0,
            min_velocity: 1,
            max_velocity: 36,
            cc11_base: 32,
            timbre_label: "轻柔层".to_string(),
        },
        VelocityLayerBoundary {
            layer_index: 1,
            min_velocity: 37,
            max_velocity: 72,
            cc11_base: 64,
            timbre_label: "中弱层".to_string(),
        },
        VelocityLayerBoundary {
            layer_index: 2,
            min_velocity: 73,
            max_velocity: 104,
            cc11_base: 96,
            timbre_label: "中强层".to_string(),
        },
        VelocityLayerBoundary {
            layer_index: 3,
            min_velocity: 105,
            max_velocity: 127,
            cc11_base: 122,
            timbre_label: "爆发层".to_string(),
        },
    ]
}

pub fn validate_velocity_layers(layers: &[VelocityLayerBoundary]) -> Result<(), DynamicsMapError> {
    if layers.is_empty() {
        return Err(DynamicsMapError::EmptyVelocityLayers);
    }
    let mut prev_max: Option<u8> = None;
    for layer in layers {
        validate_velocity(layer.min_velocity, "velocity_layer.min_velocity")?;
        validate_velocity(layer.max_velocity, "velocity_layer.max_velocity")?;
        validate_cc11(layer.cc11_base, "velocity_layer.cc11_base")?;
        if layer.min_velocity > layer.max_velocity {
            return Err(DynamicsMapError::InvalidVelocityLayer {
                layer_index: layer.layer_index,
                min_velocity: layer.min_velocity,
                max_velocity: layer.max_velocity,
            });
        }
        if let Some(pm) = prev_max {
            if layer.min_velocity != pm.saturating_add(1) {
                return Err(DynamicsMapError::NonContiguousVelocityLayers {
                    previous_max: pm,
                    next_min: layer.min_velocity,
                });
            }
        }
        prev_max = Some(layer.max_velocity);
    }
    Ok(())
}

fn option_u8_or(opt: Option<u8>, fallback: u8) -> u8 {
    match opt {
        Some(v) => v,
        None => fallback,
    }
}

fn option_u64_or_zero(opt: Option<u64>) -> u64 {
    match opt {
        Some(v) => v,
        None => 0,
    }
}

fn validate_ppq(ticks_per_quarter: u32) -> Result<(), DynamicsMapError> {
    if ticks_per_quarter == 0 || ticks_per_quarter > 15360 {
        return Err(DynamicsMapError::InvalidTicksPerQuarter {
            value: ticks_per_quarter,
        });
    }
    Ok(())
}

fn validate_velocity(value: u8, field: &str) -> Result<(), DynamicsMapError> {
    if !(MIN_MIDI_VELOCITY..=MAX_MIDI_VELOCITY).contains(&value) {
        return Err(DynamicsMapError::InvalidMidiVelocity {
            value,
            field: field.to_string(),
        });
    }
    Ok(())
}

fn validate_cc11(value: u8, field: &str) -> Result<(), DynamicsMapError> {
    if value > MAX_CC11_VALUE {
        return Err(DynamicsMapError::InvalidCc11Value {
            value,
            field: field.to_string(),
        });
    }
    Ok(())
}

fn apply_signed_offset(base: u8, offset: i16, floor: u8, ceiling: u8) -> u8 {
    i16::from(base)
        .saturating_add(offset)
        .clamp(i16::from(floor), i16::from(ceiling)) as u8
}

fn lerp_f64(start: f64, end: f64, t: f64) -> f64 {
    start + (end - start) * t
}

fn clamp_f64_to_u8(value: f64, floor: u8, ceiling: u8) -> u8 {
    if !value.is_finite() {
        floor
    } else {
        value.round().clamp(f64::from(floor), f64::from(ceiling)) as u8
    }
}

fn splitmix64(state: u64) -> u64 {
    let mut z = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn deterministic_normal_approx(seed: u64, note_id: u64, tick: u64) -> f64 {
    let mut acc = 0.0_f64;
    let base = seed
        .wrapping_add(note_id.wrapping_mul(0x9E37_79B9))
        .wrapping_add(tick.wrapping_mul(0x517C_C1B7));
    for i in 0..4_u64 {
        let bits = splitmix64(base.wrapping_add(i.wrapping_mul(1013)));
        acc += (bits >> 11) as f64 / ((1_u64 << 53) as f64);
    }
    (acc - 2.0) * 1.732_050_8
}

#[cfg(test)]
mod tests;
