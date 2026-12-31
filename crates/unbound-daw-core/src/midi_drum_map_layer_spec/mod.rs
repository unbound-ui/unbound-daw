use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

pub fn min_midi_note() -> u8 {
    0
}

pub fn max_midi_note() -> u8 {
    127
}

pub fn min_velocity() -> u8 {
    1
}

pub fn max_velocity() -> u8 {
    127
}

pub fn min_midi_channel() -> u8 {
    0
}

pub fn max_midi_channel() -> u8 {
    15
}

pub fn gm_drum_channel() -> u8 {
    9
}

pub fn max_layers_per_piece() -> usize {
    16
}

pub fn max_pieces_per_map() -> usize {
    128
}

pub fn max_round_robin_count() -> u8 {
    16
}

pub fn max_crossfade_width() -> u8 {
    32
}

pub fn max_choke_groups() -> u8 {
    16
}

pub fn neutral_gain_permille() -> u16 {
    1000
}

pub fn max_gain_permille() -> u16 {
    2000
}

pub fn min_pan_permille() -> i16 {
    -1000
}

pub fn max_pan_permille() -> i16 {
    1000
}

pub fn max_transpose_semitones() -> i8 {
    24
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DrumMapLayerError {
    InvalidNotePitch {
        pitch: u8,
    },
    InvalidVelocity {
        velocity: u8,
    },
    InvalidVelocityRange {
        min: u8,
        max: u8,
    },
    InvalidChannel {
        channel: u8,
    },
    InvalidGainPermille {
        actual: u16,
        max: u16,
    },
    InvalidPanPermille {
        actual: i16,
        min: i16,
        max: i16,
    },
    InvalidTranspose {
        semitones: i8,
        limit: i8,
    },
    InvalidRoundRobinCount {
        actual: u8,
        max: u8,
    },
    InvalidCrossfadeWidth {
        actual: u8,
        max: u8,
    },
    InvalidChokeGroup {
        group_id: u8,
        max: u8,
    },
    EmptyLayerList {
        piece_code: String,
    },
    TooManyLayers {
        piece_code: String,
        actual: usize,
        max: usize,
    },
    TooManyPieces {
        actual: usize,
        max: usize,
    },
    EmptyPieceCode,
    EmptyPieceName,
    EmptySampleKey,
    DuplicateInputNote {
        note: u8,
    },
    DuplicatePieceCode {
        piece_code: String,
    },
    DuplicateLayerId {
        layer_id: u32,
    },
    VelocityGap {
        piece_code: String,
        velocity: u8,
    },
    VelocityOverlap {
        piece_code: String,
        velocity: u8,
    },
    EmptyEventList,
    UnmappedNote {
        note: u8,
    },
    PresetNotFound {
        code: String,
    },
    MapKeyMismatch {
        key_note: u8,
        piece_note: u8,
    },
    EmptyMapCode,
    EmptyMapName,
}

impl fmt::Display for DrumMapLayerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidNotePitch { pitch } => {
                write!(f, "MIDI 音高编号非法：{pitch}（允许范围 0..=127）")
            }
            Self::InvalidVelocity { velocity } => {
                write!(f, "MIDI 力度值非法：{velocity}（允许范围 1..=127）")
            }
            Self::InvalidVelocityRange { min, max } => {
                write!(
                    f,
                    "力度区间非法：{min}..={max}（必须满足 1 <= 最小值 <= 最大值 <= 127）"
                )
            }
            Self::InvalidChannel { channel } => {
                write!(f, "MIDI 通道编号非法：{channel}（允许范围 0..=15）")
            }
            Self::InvalidGainPermille { actual, max } => {
                write!(f, "增益缩放超出范围：{actual}‰（允许范围 0..={max}‰）")
            }
            Self::InvalidPanPermille { actual, min, max } => {
                write!(f, "声像参数超出范围：{actual}‰（允许范围 {min}..={max}‰）")
            }
            Self::InvalidTranspose { semitones, limit } => {
                write!(
                    f,
                    "音高偏移超出范围：{semitones} 半音（允许绝对值不超过 {limit} 半音）"
                )
            }
            Self::InvalidRoundRobinCount { actual, max } => {
                write!(f, "轮询采样槽位数量非法：{actual}（允许范围 1..={max}）")
            }
            Self::InvalidCrossfadeWidth { actual, max } => {
                write!(f, "力度交叉淡化宽度非法：{actual}（允许范围 0..={max}）")
            }
            Self::InvalidChokeGroup { group_id, max } => {
                write!(f, "止音组编号非法：{group_id}（允许范围 1..={max}）")
            }
            Self::EmptyLayerList { piece_code } => {
                write!(f, "鼓件 {piece_code} 的力度分层列表不能为空")
            }
            Self::TooManyLayers {
                piece_code,
                actual,
                max,
            } => {
                write!(
                    f,
                    "鼓件 {piece_code} 的力度分层数量超出上限：{actual}（最大值 {max}）"
                )
            }
            Self::TooManyPieces { actual, max } => {
                write!(f, "鼓组映射条目数量超出上限：{actual}（最大值 {max}）")
            }
            Self::EmptyPieceCode => write!(f, "鼓件编码不能为空"),
            Self::EmptyPieceName => write!(f, "鼓件显示名称不能为空"),
            Self::EmptySampleKey => write!(f, "力度分层的采样键不能为空"),
            Self::DuplicateInputNote { note } => {
                write!(f, "存在重复的输入音高映射：{note}")
            }
            Self::DuplicatePieceCode { piece_code } => {
                write!(f, "存在重复的鼓件编码：{piece_code}")
            }
            Self::DuplicateLayerId { layer_id } => {
                write!(f, "存在重复的力度分层编号：{layer_id}")
            }
            Self::VelocityGap {
                piece_code,
                velocity,
            } => {
                write!(f, "鼓件 {piece_code} 在力度值 {velocity} 处存在未覆盖空隙")
            }
            Self::VelocityOverlap {
                piece_code,
                velocity,
            } => {
                write!(f, "鼓件 {piece_code} 在力度值 {velocity} 处存在分层重叠")
            }
            Self::EmptyEventList => write!(f, "鼓组触发事件列表不能为空"),
            Self::UnmappedNote { note } => {
                write!(f, "输入音高 {note} 未在当前鼓组映射中定义")
            }
            Self::PresetNotFound { code } => {
                write!(f, "未找到对应的鼓组映射预设：{code}")
            }
            Self::MapKeyMismatch {
                key_note,
                piece_note,
            } => {
                write!(
                    f,
                    "鼓组映射键 {key_note} 与鼓件输入音高 {piece_note} 不一致"
                )
            }
            Self::EmptyMapCode => write!(f, "鼓组映射编码不能为空"),
            Self::EmptyMapName => write!(f, "鼓组映射名称不能为空"),
        }
    }
}

impl Error for DrumMapLayerError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DrumKitFamily {
    Kick,
    Snare,
    HiHat,
    Tom,
    Cymbal,
    Percussion,
    Clap,
    Rimshot,
    Shaker,
    Cowbell,
    ElectronicFx,
}

impl DrumKitFamily {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Kick => "底鼓",
            Self::Snare => "军鼓",
            Self::HiHat => "踩镲",
            Self::Tom => "通鼓",
            Self::Cymbal => "吊镲",
            Self::Percussion => "打击乐",
            Self::Clap => "拍手",
            Self::Rimshot => "边击",
            Self::Shaker => "沙锤",
            Self::Cowbell => "牛铃",
            Self::ElectronicFx => "电子音效",
        }
    }

    pub fn default_choke_group(self) -> Option<u8> {
        match self {
            Self::HiHat => Some(1),
            _ => None,
        }
    }

    pub fn all() -> [DrumKitFamily; 11] {
        [
            Self::Kick,
            Self::Snare,
            Self::HiHat,
            Self::Tom,
            Self::Cymbal,
            Self::Percussion,
            Self::Clap,
            Self::Rimshot,
            Self::Shaker,
            Self::Cowbell,
            Self::ElectronicFx,
        ]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VelocityCurveMode {
    Linear,
    Soft,
    Hard,
    Logarithmic,
    Exponential,
    Fixed,
}

impl VelocityCurveMode {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Linear => "线性响应",
            Self::Soft => "柔和曲线",
            Self::Hard => "硬朗曲线",
            Self::Logarithmic => "对数曲线",
            Self::Exponential => "指数曲线",
            Self::Fixed => "固定力度",
        }
    }

    pub fn apply(self, velocity: u8, fixed_velocity: u8) -> u8 {
        let v = u32::from(velocity.clamp(min_velocity(), max_velocity()));
        let max_v = 127_u32;
        let mapped = match self {
            Self::Linear => v,
            Self::Soft => {
                let norm = f64::from(v) / f64::from(max_v);
                (norm.sqrt() * f64::from(max_v)).round() as u32
            }
            Self::Hard => (v * v + max_v / 2) / max_v,
            Self::Logarithmic => {
                let num = (1.0 + f64::from(v) * 9.0 / f64::from(max_v)).ln();
                let den = 10.0_f64.ln();
                (num / den * f64::from(max_v)).round() as u32
            }
            Self::Exponential => {
                let norm = f64::from(v) / f64::from(max_v);
                let num = (norm * 3.0).exp() - 1.0;
                let den = 3.0_f64.exp() - 1.0;
                (num / den * f64::from(max_v)).round() as u32
            }
            Self::Fixed => u32::from(fixed_velocity.clamp(min_velocity(), max_velocity())),
        };
        u8::try_from(mapped.clamp(1, 127)).unwrap_or(127)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VelocityLayerMode {
    HardSplit,
    Crossfade,
    Stacked,
}

impl VelocityLayerMode {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::HardSplit => "硬切分层",
            Self::Crossfade => "交叉淡化",
            Self::Stacked => "多层叠加",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RoundRobinMode {
    Cycle,
    Alternating,
    DeterministicRandom,
    NoRepeatRandom,
}

impl RoundRobinMode {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Cycle => "顺序循环",
            Self::Alternating => "往返交替",
            Self::DeterministicRandom => "确定性随机",
            Self::NoRepeatRandom => "不重复随机",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ChokePolicy {
    None,
    MuteSameGroup,
    MuteTargetNote { target_note: u8 },
}

impl ChokePolicy {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::None => "无止音",
            Self::MuteSameGroup => "同组互斥止音",
            Self::MuteTargetNote { .. } => "指定音高止音",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DrumMapPresetId {
    GeneralMidiAcoustic,
    StudioRockTight,
    JazzBrushKit,
    Tr808Classic,
    Tr909Punch,
    TrapSubKit,
    BoomBapVinyl,
    LatinPercussion,
}

impl DrumMapPresetId {
    pub fn code(self) -> &'static str {
        match self {
            Self::GeneralMidiAcoustic => "gm_acoustic",
            Self::StudioRockTight => "studio_rock_tight",
            Self::JazzBrushKit => "jazz_brush_kit",
            Self::Tr808Classic => "tr808_classic",
            Self::Tr909Punch => "tr909_punch",
            Self::TrapSubKit => "trap_sub_kit",
            Self::BoomBapVinyl => "boom_bap_vinyl",
            Self::LatinPercussion => "latin_percussion",
        }
    }

    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::GeneralMidiAcoustic => "通用 MIDI 原声鼓组",
            Self::StudioRockTight => "棚录摇滚紧凑鼓组",
            Self::JazzBrushKit => "爵士鼓刷套组",
            Self::Tr808Classic => "TR-808 经典电子鼓",
            Self::Tr909Punch => "TR-909 冲击电子鼓",
            Self::TrapSubKit => "陷阱音乐低频鼓组",
            Self::BoomBapVinyl => "复古嘻哈黑胶鼓组",
            Self::LatinPercussion => "拉丁打击乐套组",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        for preset in Self::all() {
            if preset.code() == code {
                return Some(preset);
            }
        }
        None
    }

    pub fn all() -> [DrumMapPresetId; 8] {
        [
            Self::GeneralMidiAcoustic,
            Self::StudioRockTight,
            Self::JazzBrushKit,
            Self::Tr808Classic,
            Self::Tr909Punch,
            Self::TrapSubKit,
            Self::BoomBapVinyl,
            Self::LatinPercussion,
        ]
    }

    pub fn build_map(self) -> DrumMapSpec {
        let mut pieces = BTreeMap::new();
        match self {
            Self::GeneralMidiAcoustic => {
                insert_piece(
                    &mut pieces,
                    make_three_layer_piece(
                        "kick",
                        "底鼓",
                        DrumKitFamily::Kick,
                        36,
                        36,
                        None,
                        ChokePolicy::None,
                        VelocityCurveMode::Linear,
                        VelocityLayerMode::HardSplit,
                        RoundRobinMode::Cycle,
                        4,
                        0,
                        "gm_kick",
                    ),
                );
                insert_piece(
                    &mut pieces,
                    make_three_layer_piece(
                        "snare",
                        "军鼓",
                        DrumKitFamily::Snare,
                        38,
                        38,
                        None,
                        ChokePolicy::None,
                        VelocityCurveMode::Linear,
                        VelocityLayerMode::HardSplit,
                        RoundRobinMode::Cycle,
                        4,
                        0,
                        "gm_snare",
                    ),
                );
                insert_piece(
                    &mut pieces,
                    make_two_layer_piece(
                        "rim",
                        "边击",
                        DrumKitFamily::Rimshot,
                        37,
                        37,
                        None,
                        ChokePolicy::None,
                        VelocityCurveMode::Linear,
                        VelocityLayerMode::HardSplit,
                        RoundRobinMode::Cycle,
                        2,
                        -60,
                        "gm_rim",
                    ),
                );
                insert_piece(
                    &mut pieces,
                    make_two_layer_piece(
                        "clap",
                        "拍手",
                        DrumKitFamily::Clap,
                        39,
                        39,
                        None,
                        ChokePolicy::None,
                        VelocityCurveMode::Linear,
                        VelocityLayerMode::HardSplit,
                        RoundRobinMode::Alternating,
                        2,
                        40,
                        "gm_clap",
                    ),
                );
                insert_piece(
                    &mut pieces,
                    make_two_layer_piece(
                        "hh_closed",
                        "闭镲",
                        DrumKitFamily::HiHat,
                        42,
                        42,
                        Some(1),
                        ChokePolicy::MuteSameGroup,
                        VelocityCurveMode::Linear,
                        VelocityLayerMode::HardSplit,
                        RoundRobinMode::Cycle,
                        4,
                        240,
                        "gm_hh_closed",
                    ),
                );
                insert_piece(
                    &mut pieces,
                    make_two_layer_piece(
                        "hh_pedal",
                        "脚踩镲",
                        DrumKitFamily::HiHat,
                        44,
                        44,
                        Some(1),
                        ChokePolicy::MuteSameGroup,
                        VelocityCurveMode::Soft,
                        VelocityLayerMode::HardSplit,
                        RoundRobinMode::Cycle,
                        2,
                        240,
                        "gm_hh_pedal",
                    ),
                );
                insert_piece(
                    &mut pieces,
                    make_two_layer_piece(
                        "hh_open",
                        "开镲",
                        DrumKitFamily::HiHat,
                        46,
                        46,
                        Some(1),
                        ChokePolicy::MuteSameGroup,
                        VelocityCurveMode::Linear,
                        VelocityLayerMode::HardSplit,
                        RoundRobinMode::Cycle,
                        3,
                        240,
                        "gm_hh_open",
                    ),
                );
                insert_piece(
                    &mut pieces,
                    make_two_layer_piece(
                        "tom_low",
                        "低通鼓",
                        DrumKitFamily::Tom,
                        45,
                        45,
                        None,
                        ChokePolicy::None,
                        VelocityCurveMode::Linear,
                        VelocityLayerMode::HardSplit,
                        RoundRobinMode::Cycle,
                        2,
                        300,
                        "gm_tom_low",
                    ),
                );
                insert_piece(
                    &mut pieces,
                    make_two_layer_piece(
                        "tom_mid",
                        "中通鼓",
                        DrumKitFamily::Tom,
                        47,
                        47,
                        None,
                        ChokePolicy::None,
                        VelocityCurveMode::Linear,
                        VelocityLayerMode::HardSplit,
                        RoundRobinMode::Cycle,
                        2,
                        -120,
                        "gm_tom_mid",
                    ),
                );
                insert_piece(
                    &mut pieces,
                    make_two_layer_piece(
                        "tom_high",
                        "高通鼓",
                        DrumKitFamily::Tom,
                        50,
                        50,
                        None,
                        ChokePolicy::None,
                        VelocityCurveMode::Linear,
                        VelocityLayerMode::HardSplit,
                        RoundRobinMode::Cycle,
                        2,
                        -260,
                        "gm_tom_high",
                    ),
                );
                insert_piece(
                    &mut pieces,
                    make_two_layer_piece(
                        "crash_l",
                        "左吊镲",
                        DrumKitFamily::Cymbal,
                        49,
                        49,
                        None,
                        ChokePolicy::None,
                        VelocityCurveMode::Linear,
                        VelocityLayerMode::HardSplit,
                        RoundRobinMode::Cycle,
                        2,
                        -450,
                        "gm_crash_l",
                    ),
                );
                insert_piece(
                    &mut pieces,
                    make_two_layer_piece(
                        "ride",
                        "叮叮镲",
                        DrumKitFamily::Cymbal,
                        51,
                        51,
                        None,
                        ChokePolicy::None,
                        VelocityCurveMode::Soft,
                        VelocityLayerMode::HardSplit,
                        RoundRobinMode::Cycle,
                        3,
                        400,
                        "gm_ride",
                    ),
                );
            }
            Self::StudioRockTight => {
                insert_piece(
                    &mut pieces,
                    make_four_layer_piece(
                        "kick_tight",
                        "紧致底鼓",
                        DrumKitFamily::Kick,
                        36,
                        36,
                        None,
                        ChokePolicy::None,
                        VelocityCurveMode::Hard,
                        VelocityLayerMode::Crossfade,
                        RoundRobinMode::NoRepeatRandom,
                        6,
                        0,
                        "rock_kick",
                    ),
                );
                insert_piece(
                    &mut pieces,
                    make_four_layer_piece(
                        "snare_crack",
                        "穿透军鼓",
                        DrumKitFamily::Snare,
                        38,
                        38,
                        None,
                        ChokePolicy::None,
                        VelocityCurveMode::Hard,
                        VelocityLayerMode::Crossfade,
                        RoundRobinMode::NoRepeatRandom,
                        6,
                        0,
                        "rock_snare",
                    ),
                );
                insert_piece(
                    &mut pieces,
                    make_three_layer_piece(
                        "hh_closed",
                        "闭镲",
                        DrumKitFamily::HiHat,
                        42,
                        42,
                        Some(1),
                        ChokePolicy::MuteSameGroup,
                        VelocityCurveMode::Linear,
                        VelocityLayerMode::Crossfade,
                        RoundRobinMode::Alternating,
                        4,
                        280,
                        "rock_hh_closed",
                    ),
                );
                insert_piece(
                    &mut pieces,
                    make_three_layer_piece(
                        "hh_open",
                        "开镲",
                        DrumKitFamily::HiHat,
                        46,
                        46,
                        Some(1),
                        ChokePolicy::MuteSameGroup,
                        VelocityCurveMode::Linear,
                        VelocityLayerMode::Crossfade,
                        RoundRobinMode::Alternating,
                        4,
                        280,
                        "rock_hh_open",
                    ),
                );
                insert_piece(
                    &mut pieces,
                    make_two_layer_piece(
                        "crash",
                        "爆发吊镲",
                        DrumKitFamily::Cymbal,
                        49,
                        49,
                        None,
                        ChokePolicy::None,
                        VelocityCurveMode::Hard,
                        VelocityLayerMode::Crossfade,
                        RoundRobinMode::Cycle,
                        3,
                        -520,
                        "rock_crash",
                    ),
                );
                insert_piece(
                    &mut pieces,
                    make_two_layer_piece(
                        "ride_bell",
                        "叮叮镲帽",
                        DrumKitFamily::Cymbal,
                        53,
                        53,
                        None,
                        ChokePolicy::None,
                        VelocityCurveMode::Hard,
                        VelocityLayerMode::HardSplit,
                        RoundRobinMode::Cycle,
                        3,
                        420,
                        "rock_ride_bell",
                    ),
                );
            }
            Self::JazzBrushKit => {
                insert_piece(
                    &mut pieces,
                    make_three_layer_piece(
                        "kick_warm",
                        "温暖底鼓",
                        DrumKitFamily::Kick,
                        36,
                        36,
                        None,
                        ChokePolicy::None,
                        VelocityCurveMode::Soft,
                        VelocityLayerMode::Crossfade,
                        RoundRobinMode::DeterministicRandom,
                        4,
                        0,
                        "jazz_kick",
                    ),
                );
                insert_piece(
                    &mut pieces,
                    make_four_layer_piece(
                        "snare_brush",
                        "鼓刷军鼓",
                        DrumKitFamily::Snare,
                        38,
                        38,
                        None,
                        ChokePolicy::None,
                        VelocityCurveMode::Logarithmic,
                        VelocityLayerMode::Crossfade,
                        RoundRobinMode::NoRepeatRandom,
                        8,
                        -40,
                        "jazz_snare_brush",
                    ),
                );
                insert_piece(
                    &mut pieces,
                    make_three_layer_piece(
                        "hh_chick",
                        "脚踏踩镲",
                        DrumKitFamily::HiHat,
                        44,
                        44,
                        Some(1),
                        ChokePolicy::MuteSameGroup,
                        VelocityCurveMode::Soft,
                        VelocityLayerMode::Crossfade,
                        RoundRobinMode::Cycle,
                        4,
                        220,
                        "jazz_hh_chick",
                    ),
                );
                insert_piece(
                    &mut pieces,
                    make_three_layer_piece(
                        "hh_open",
                        "松弛开镲",
                        DrumKitFamily::HiHat,
                        46,
                        46,
                        Some(1),
                        ChokePolicy::MuteSameGroup,
                        VelocityCurveMode::Soft,
                        VelocityLayerMode::Crossfade,
                        RoundRobinMode::Cycle,
                        4,
                        220,
                        "jazz_hh_open",
                    ),
                );
                insert_piece(
                    &mut pieces,
                    make_four_layer_piece(
                        "ride_sizzle",
                        "爵士叮叮镲",
                        DrumKitFamily::Cymbal,
                        51,
                        51,
                        None,
                        ChokePolicy::None,
                        VelocityCurveMode::Logarithmic,
                        VelocityLayerMode::Crossfade,
                        RoundRobinMode::NoRepeatRandom,
                        6,
                        360,
                        "jazz_ride",
                    ),
                );
            }
            Self::Tr808Classic => {
                insert_piece(
                    &mut pieces,
                    make_two_layer_piece(
                        "bd_808",
                        "808 低频底鼓",
                        DrumKitFamily::Kick,
                        36,
                        36,
                        Some(2),
                        ChokePolicy::MuteSameGroup,
                        VelocityCurveMode::Linear,
                        VelocityLayerMode::HardSplit,
                        RoundRobinMode::Cycle,
                        1,
                        0,
                        "tr808_bd",
                    ),
                );
                insert_piece(
                    &mut pieces,
                    make_two_layer_piece(
                        "sd_808",
                        "808 军鼓",
                        DrumKitFamily::Snare,
                        38,
                        38,
                        None,
                        ChokePolicy::None,
                        VelocityCurveMode::Linear,
                        VelocityLayerMode::HardSplit,
                        RoundRobinMode::Cycle,
                        1,
                        0,
                        "tr808_sd",
                    ),
                );
                insert_piece(
                    &mut pieces,
                    make_two_layer_piece(
                        "cp_808",
                        "808 拍手",
                        DrumKitFamily::Clap,
                        39,
                        39,
                        None,
                        ChokePolicy::None,
                        VelocityCurveMode::Linear,
                        VelocityLayerMode::Stacked,
                        RoundRobinMode::Cycle,
                        1,
                        0,
                        "tr808_cp",
                    ),
                );
                insert_piece(
                    &mut pieces,
                    make_two_layer_piece(
                        "ch_808",
                        "808 闭镲",
                        DrumKitFamily::HiHat,
                        42,
                        42,
                        Some(1),
                        ChokePolicy::MuteSameGroup,
                        VelocityCurveMode::Linear,
                        VelocityLayerMode::HardSplit,
                        RoundRobinMode::Cycle,
                        1,
                        180,
                        "tr808_ch",
                    ),
                );
                insert_piece(
                    &mut pieces,
                    make_two_layer_piece(
                        "oh_808",
                        "808 开镲",
                        DrumKitFamily::HiHat,
                        46,
                        46,
                        Some(1),
                        ChokePolicy::MuteSameGroup,
                        VelocityCurveMode::Linear,
                        VelocityLayerMode::HardSplit,
                        RoundRobinMode::Cycle,
                        1,
                        180,
                        "tr808_oh",
                    ),
                );
                insert_piece(
                    &mut pieces,
                    make_two_layer_piece(
                        "cb_808",
                        "808 牛铃",
                        DrumKitFamily::Cowbell,
                        56,
                        56,
                        None,
                        ChokePolicy::None,
                        VelocityCurveMode::Hard,
                        VelocityLayerMode::HardSplit,
                        RoundRobinMode::Cycle,
                        1,
                        -200,
                        "tr808_cb",
                    ),
                );
            }
            Self::Tr909Punch => {
                insert_piece(
                    &mut pieces,
                    make_three_layer_piece(
                        "bd_909",
                        "909 冲击底鼓",
                        DrumKitFamily::Kick,
                        36,
                        36,
                        None,
                        ChokePolicy::None,
                        VelocityCurveMode::Hard,
                        VelocityLayerMode::HardSplit,
                        RoundRobinMode::Cycle,
                        2,
                        0,
                        "tr909_bd",
                    ),
                );
                insert_piece(
                    &mut pieces,
                    make_two_layer_piece(
                        "sd_909",
                        "909 军鼓",
                        DrumKitFamily::Snare,
                        38,
                        38,
                        None,
                        ChokePolicy::None,
                        VelocityCurveMode::Hard,
                        VelocityLayerMode::HardSplit,
                        RoundRobinMode::Cycle,
                        2,
                        0,
                        "tr909_sd",
                    ),
                );
                insert_piece(
                    &mut pieces,
                    make_two_layer_piece(
                        "rs_909",
                        "909 边击",
                        DrumKitFamily::Rimshot,
                        37,
                        37,
                        None,
                        ChokePolicy::None,
                        VelocityCurveMode::Linear,
                        VelocityLayerMode::HardSplit,
                        RoundRobinMode::Cycle,
                        1,
                        -120,
                        "tr909_rs",
                    ),
                );
                insert_piece(
                    &mut pieces,
                    make_two_layer_piece(
                        "ch_909",
                        "909 闭镲",
                        DrumKitFamily::HiHat,
                        42,
                        42,
                        Some(1),
                        ChokePolicy::MuteSameGroup,
                        VelocityCurveMode::Linear,
                        VelocityLayerMode::HardSplit,
                        RoundRobinMode::Alternating,
                        2,
                        200,
                        "tr909_ch",
                    ),
                );
                insert_piece(
                    &mut pieces,
                    make_two_layer_piece(
                        "oh_909",
                        "909 开镲",
                        DrumKitFamily::HiHat,
                        46,
                        46,
                        Some(1),
                        ChokePolicy::MuteSameGroup,
                        VelocityCurveMode::Linear,
                        VelocityLayerMode::HardSplit,
                        RoundRobinMode::Alternating,
                        2,
                        200,
                        "tr909_oh",
                    ),
                );
                insert_piece(
                    &mut pieces,
                    make_two_layer_piece(
                        "cr_909",
                        "909 吊镲",
                        DrumKitFamily::Cymbal,
                        49,
                        49,
                        None,
                        ChokePolicy::None,
                        VelocityCurveMode::Linear,
                        VelocityLayerMode::HardSplit,
                        RoundRobinMode::Cycle,
                        1,
                        -380,
                        "tr909_cr",
                    ),
                );
            }
            Self::TrapSubKit => {
                insert_piece(
                    &mut pieces,
                    make_two_layer_piece(
                        "sub_kick",
                        "陷阱超低底鼓",
                        DrumKitFamily::Kick,
                        36,
                        36,
                        Some(2),
                        ChokePolicy::MuteSameGroup,
                        VelocityCurveMode::Exponential,
                        VelocityLayerMode::Stacked,
                        RoundRobinMode::Cycle,
                        1,
                        0,
                        "trap_sub",
                    ),
                );
                insert_piece(
                    &mut pieces,
                    make_two_layer_piece(
                        "snap_snare",
                        "陷阱脆军鼓",
                        DrumKitFamily::Snare,
                        38,
                        38,
                        None,
                        ChokePolicy::None,
                        VelocityCurveMode::Hard,
                        VelocityLayerMode::Stacked,
                        RoundRobinMode::Cycle,
                        2,
                        0,
                        "trap_snare",
                    ),
                );
                insert_piece(
                    &mut pieces,
                    make_two_layer_piece(
                        "clap_stack",
                        "叠加拍手",
                        DrumKitFamily::Clap,
                        39,
                        39,
                        None,
                        ChokePolicy::None,
                        VelocityCurveMode::Hard,
                        VelocityLayerMode::Stacked,
                        RoundRobinMode::Cycle,
                        2,
                        120,
                        "trap_clap",
                    ),
                );
                insert_piece(
                    &mut pieces,
                    make_two_layer_piece(
                        "hh_roll",
                        "滚奏闭镲",
                        DrumKitFamily::HiHat,
                        42,
                        42,
                        Some(1),
                        ChokePolicy::MuteSameGroup,
                        VelocityCurveMode::Linear,
                        VelocityLayerMode::HardSplit,
                        RoundRobinMode::Alternating,
                        4,
                        240,
                        "trap_hh",
                    ),
                );
                insert_piece(
                    &mut pieces,
                    make_two_layer_piece(
                        "hh_open",
                        "短开镲",
                        DrumKitFamily::HiHat,
                        46,
                        46,
                        Some(1),
                        ChokePolicy::MuteSameGroup,
                        VelocityCurveMode::Linear,
                        VelocityLayerMode::HardSplit,
                        RoundRobinMode::Cycle,
                        2,
                        240,
                        "trap_oh",
                    ),
                );
                insert_piece(
                    &mut pieces,
                    make_two_layer_piece(
                        "fx_riser",
                        "电子过渡音效",
                        DrumKitFamily::ElectronicFx,
                        60,
                        60,
                        None,
                        ChokePolicy::None,
                        VelocityCurveMode::Fixed,
                        VelocityLayerMode::HardSplit,
                        RoundRobinMode::Cycle,
                        1,
                        0,
                        "trap_fx",
                    ),
                );
            }
            Self::BoomBapVinyl => {
                insert_piece(
                    &mut pieces,
                    make_three_layer_piece(
                        "vinyl_kick",
                        "黑胶厚底鼓",
                        DrumKitFamily::Kick,
                        36,
                        36,
                        None,
                        ChokePolicy::None,
                        VelocityCurveMode::Soft,
                        VelocityLayerMode::HardSplit,
                        RoundRobinMode::Cycle,
                        3,
                        0,
                        "bb_kick",
                    ),
                );
                insert_piece(
                    &mut pieces,
                    make_three_layer_piece(
                        "vinyl_snare",
                        "黑胶脆军鼓",
                        DrumKitFamily::Snare,
                        38,
                        38,
                        None,
                        ChokePolicy::None,
                        VelocityCurveMode::Linear,
                        VelocityLayerMode::HardSplit,
                        RoundRobinMode::Cycle,
                        3,
                        -30,
                        "bb_snare",
                    ),
                );
                insert_piece(
                    &mut pieces,
                    make_two_layer_piece(
                        "vinyl_hh_c",
                        "黑胶闭镲",
                        DrumKitFamily::HiHat,
                        42,
                        42,
                        Some(1),
                        ChokePolicy::MuteSameGroup,
                        VelocityCurveMode::Soft,
                        VelocityLayerMode::HardSplit,
                        RoundRobinMode::Alternating,
                        3,
                        210,
                        "bb_hh_c",
                    ),
                );
                insert_piece(
                    &mut pieces,
                    make_two_layer_piece(
                        "vinyl_hh_o",
                        "黑胶开镲",
                        DrumKitFamily::HiHat,
                        46,
                        46,
                        Some(1),
                        ChokePolicy::MuteSameGroup,
                        VelocityCurveMode::Soft,
                        VelocityLayerMode::HardSplit,
                        RoundRobinMode::Alternating,
                        2,
                        210,
                        "bb_hh_o",
                    ),
                );
                insert_piece(
                    &mut pieces,
                    make_two_layer_piece(
                        "vinyl_shaker",
                        "沙锤",
                        DrumKitFamily::Shaker,
                        70,
                        70,
                        None,
                        ChokePolicy::None,
                        VelocityCurveMode::Soft,
                        VelocityLayerMode::HardSplit,
                        RoundRobinMode::Alternating,
                        4,
                        -220,
                        "bb_shaker",
                    ),
                );
            }
            Self::LatinPercussion => {
                insert_piece(
                    &mut pieces,
                    make_three_layer_piece(
                        "conga_hi",
                        "高音康加鼓",
                        DrumKitFamily::Percussion,
                        62,
                        62,
                        Some(3),
                        ChokePolicy::MuteSameGroup,
                        VelocityCurveMode::Linear,
                        VelocityLayerMode::Crossfade,
                        RoundRobinMode::Alternating,
                        4,
                        -240,
                        "lat_conga_hi",
                    ),
                );
                insert_piece(
                    &mut pieces,
                    make_three_layer_piece(
                        "conga_lo",
                        "低音康加鼓",
                        DrumKitFamily::Percussion,
                        64,
                        64,
                        Some(3),
                        ChokePolicy::MuteSameGroup,
                        VelocityCurveMode::Linear,
                        VelocityLayerMode::Crossfade,
                        RoundRobinMode::Alternating,
                        4,
                        -180,
                        "lat_conga_lo",
                    ),
                );
                insert_piece(
                    &mut pieces,
                    make_two_layer_piece(
                        "bongo_hi",
                        "高音邦戈鼓",
                        DrumKitFamily::Percussion,
                        60,
                        60,
                        None,
                        ChokePolicy::None,
                        VelocityCurveMode::Hard,
                        VelocityLayerMode::Crossfade,
                        RoundRobinMode::Alternating,
                        3,
                        260,
                        "lat_bongo_hi",
                    ),
                );
                insert_piece(
                    &mut pieces,
                    make_two_layer_piece(
                        "timbale",
                        "廷巴尔鼓",
                        DrumKitFamily::Percussion,
                        65,
                        65,
                        None,
                        ChokePolicy::None,
                        VelocityCurveMode::Hard,
                        VelocityLayerMode::HardSplit,
                        RoundRobinMode::Cycle,
                        3,
                        320,
                        "lat_timbale",
                    ),
                );
                insert_piece(
                    &mut pieces,
                    make_two_layer_piece(
                        "cowbell",
                        "拉丁牛铃",
                        DrumKitFamily::Cowbell,
                        56,
                        56,
                        None,
                        ChokePolicy::None,
                        VelocityCurveMode::Linear,
                        VelocityLayerMode::HardSplit,
                        RoundRobinMode::Alternating,
                        2,
                        180,
                        "lat_cowbell",
                    ),
                );
                insert_piece(
                    &mut pieces,
                    make_two_layer_piece(
                        "shaker",
                        "拉丁沙锤",
                        DrumKitFamily::Shaker,
                        70,
                        70,
                        None,
                        ChokePolicy::None,
                        VelocityCurveMode::Soft,
                        VelocityLayerMode::Crossfade,
                        RoundRobinMode::Alternating,
                        4,
                        -300,
                        "lat_shaker",
                    ),
                );
            }
        }
        DrumMapSpec {
            code: self.code().to_owned(),
            name_zh: self.display_name_zh().to_owned(),
            default_channel: gm_drum_channel(),
            pieces,
        }
    }
}

fn insert_piece(pieces: &mut BTreeMap<u8, DrumPieceMapping>, piece: DrumPieceMapping) {
    pieces.insert(piece.input_note, piece);
}

#[allow(clippy::too_many_arguments)]
fn make_two_layer_piece(
    code: &str,
    name_zh: &str,
    family: DrumKitFamily,
    input_note: u8,
    output_note: u8,
    choke_group: Option<u8>,
    choke_policy: ChokePolicy,
    velocity_curve: VelocityCurveMode,
    layer_mode: VelocityLayerMode,
    round_robin_mode: RoundRobinMode,
    rr: u8,
    pan: i16,
    sample_prefix: &str,
) -> DrumPieceMapping {
    let base_id = u32::from(input_note) * 100;
    let xfade = if layer_mode == VelocityLayerMode::Crossfade {
        8
    } else {
        0
    };
    let layers = vec![
        VelocityLayer {
            layer_id: base_id + 1,
            name_zh: "轻击层".to_owned(),
            min_velocity: 1,
            max_velocity: if layer_mode == VelocityLayerMode::Stacked {
                127
            } else {
                72
            },
            gain_permille: 860,
            pan_permille: 0,
            pitch_offset_semitones: 0,
            round_robin_count: rr,
            crossfade_width: xfade,
            sample_key: format!("{sample_prefix}_soft"),
        },
        VelocityLayer {
            layer_id: base_id + 2,
            name_zh: "重击层".to_owned(),
            min_velocity: if layer_mode == VelocityLayerMode::Stacked {
                1
            } else {
                73
            },
            max_velocity: 127,
            gain_permille: 1000,
            pan_permille: 0,
            pitch_offset_semitones: 0,
            round_robin_count: rr,
            crossfade_width: xfade,
            sample_key: format!("{sample_prefix}_hard"),
        },
    ];
    DrumPieceMapping {
        piece_code: code.to_owned(),
        display_name_zh: name_zh.to_owned(),
        family,
        input_note,
        output_note,
        channel: gm_drum_channel(),
        choke_group,
        choke_policy,
        velocity_curve,
        fixed_velocity: 100,
        layer_mode,
        round_robin_mode,
        gain_permille: neutral_gain_permille(),
        pan_permille: pan,
        muted: false,
        solo: false,
        layers,
    }
}

#[allow(clippy::too_many_arguments)]
fn make_three_layer_piece(
    code: &str,
    name_zh: &str,
    family: DrumKitFamily,
    input_note: u8,
    output_note: u8,
    choke_group: Option<u8>,
    choke_policy: ChokePolicy,
    velocity_curve: VelocityCurveMode,
    layer_mode: VelocityLayerMode,
    round_robin_mode: RoundRobinMode,
    rr: u8,
    pan: i16,
    sample_prefix: &str,
) -> DrumPieceMapping {
    let base_id = u32::from(input_note) * 100;
    let xfade = if layer_mode == VelocityLayerMode::Crossfade {
        8
    } else {
        0
    };
    let layers = vec![
        VelocityLayer {
            layer_id: base_id + 1,
            name_zh: "弱音层".to_owned(),
            min_velocity: 1,
            max_velocity: 48,
            gain_permille: 760,
            pan_permille: 0,
            pitch_offset_semitones: 0,
            round_robin_count: rr,
            crossfade_width: xfade,
            sample_key: format!("{sample_prefix}_p"),
        },
        VelocityLayer {
            layer_id: base_id + 2,
            name_zh: "中强层".to_owned(),
            min_velocity: 49,
            max_velocity: 92,
            gain_permille: 920,
            pan_permille: 0,
            pitch_offset_semitones: 0,
            round_robin_count: rr,
            crossfade_width: xfade,
            sample_key: format!("{sample_prefix}_mf"),
        },
        VelocityLayer {
            layer_id: base_id + 3,
            name_zh: "强击层".to_owned(),
            min_velocity: 93,
            max_velocity: 127,
            gain_permille: 1050,
            pan_permille: 0,
            pitch_offset_semitones: 0,
            round_robin_count: rr,
            crossfade_width: xfade,
            sample_key: format!("{sample_prefix}_ff"),
        },
    ];
    DrumPieceMapping {
        piece_code: code.to_owned(),
        display_name_zh: name_zh.to_owned(),
        family,
        input_note,
        output_note,
        channel: gm_drum_channel(),
        choke_group,
        choke_policy,
        velocity_curve,
        fixed_velocity: 100,
        layer_mode,
        round_robin_mode,
        gain_permille: neutral_gain_permille(),
        pan_permille: pan,
        muted: false,
        solo: false,
        layers,
    }
}

#[allow(clippy::too_many_arguments)]
fn make_four_layer_piece(
    code: &str,
    name_zh: &str,
    family: DrumKitFamily,
    input_note: u8,
    output_note: u8,
    choke_group: Option<u8>,
    choke_policy: ChokePolicy,
    velocity_curve: VelocityCurveMode,
    layer_mode: VelocityLayerMode,
    round_robin_mode: RoundRobinMode,
    rr: u8,
    pan: i16,
    sample_prefix: &str,
) -> DrumPieceMapping {
    let base_id = u32::from(input_note) * 100;
    let xfade = if layer_mode == VelocityLayerMode::Crossfade {
        6
    } else {
        0
    };
    let layers = vec![
        VelocityLayer {
            layer_id: base_id + 1,
            name_zh: "幽灵层".to_owned(),
            min_velocity: 1,
            max_velocity: 32,
            gain_permille: 680,
            pan_permille: 0,
            pitch_offset_semitones: 0,
            round_robin_count: rr,
            crossfade_width: xfade,
            sample_key: format!("{sample_prefix}_ghost"),
        },
        VelocityLayer {
            layer_id: base_id + 2,
            name_zh: "轻击层".to_owned(),
            min_velocity: 33,
            max_velocity: 68,
            gain_permille: 840,
            pan_permille: 0,
            pitch_offset_semitones: 0,
            round_robin_count: rr,
            crossfade_width: xfade,
            sample_key: format!("{sample_prefix}_soft"),
        },
        VelocityLayer {
            layer_id: base_id + 3,
            name_zh: "中击层".to_owned(),
            min_velocity: 69,
            max_velocity: 100,
            gain_permille: 980,
            pan_permille: 0,
            pitch_offset_semitones: 0,
            round_robin_count: rr,
            crossfade_width: xfade,
            sample_key: format!("{sample_prefix}_med"),
        },
        VelocityLayer {
            layer_id: base_id + 4,
            name_zh: "强击层".to_owned(),
            min_velocity: 101,
            max_velocity: 127,
            gain_permille: 1120,
            pan_permille: 0,
            pitch_offset_semitones: 0,
            round_robin_count: rr,
            crossfade_width: xfade,
            sample_key: format!("{sample_prefix}_hard"),
        },
    ];
    DrumPieceMapping {
        piece_code: code.to_owned(),
        display_name_zh: name_zh.to_owned(),
        family,
        input_note,
        output_note,
        channel: gm_drum_channel(),
        choke_group,
        choke_policy,
        velocity_curve,
        fixed_velocity: 100,
        layer_mode,
        round_robin_mode,
        gain_permille: neutral_gain_permille(),
        pan_permille: pan,
        muted: false,
        solo: false,
        layers,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VelocityLayer {
    pub layer_id: u32,
    pub name_zh: String,
    pub min_velocity: u8,
    pub max_velocity: u8,
    pub gain_permille: u16,
    pub pan_permille: i16,
    pub pitch_offset_semitones: i8,
    pub round_robin_count: u8,
    pub crossfade_width: u8,
    pub sample_key: String,
}

impl VelocityLayer {
    pub fn validate(&self) -> Result<(), DrumMapLayerError> {
        if self.min_velocity < min_velocity()
            || self.max_velocity > max_velocity()
            || self.min_velocity > self.max_velocity
        {
            return Err(DrumMapLayerError::InvalidVelocityRange {
                min: self.min_velocity,
                max: self.max_velocity,
            });
        }
        if self.gain_permille > max_gain_permille() {
            return Err(DrumMapLayerError::InvalidGainPermille {
                actual: self.gain_permille,
                max: max_gain_permille(),
            });
        }
        if self.pan_permille < min_pan_permille() || self.pan_permille > max_pan_permille() {
            return Err(DrumMapLayerError::InvalidPanPermille {
                actual: self.pan_permille,
                min: min_pan_permille(),
                max: max_pan_permille(),
            });
        }
        let limit = max_transpose_semitones();
        if self.pitch_offset_semitones < -limit || self.pitch_offset_semitones > limit {
            return Err(DrumMapLayerError::InvalidTranspose {
                semitones: self.pitch_offset_semitones,
                limit,
            });
        }
        if self.round_robin_count == 0 || self.round_robin_count > max_round_robin_count() {
            return Err(DrumMapLayerError::InvalidRoundRobinCount {
                actual: self.round_robin_count,
                max: max_round_robin_count(),
            });
        }
        if self.crossfade_width > max_crossfade_width() {
            return Err(DrumMapLayerError::InvalidCrossfadeWidth {
                actual: self.crossfade_width,
                max: max_crossfade_width(),
            });
        }
        if self.sample_key.trim().is_empty() {
            return Err(DrumMapLayerError::EmptySampleKey);
        }
        Ok(())
    }

    pub fn contains_velocity(&self, velocity: u8) -> bool {
        velocity >= self.min_velocity && velocity <= self.max_velocity
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DrumPieceMapping {
    pub piece_code: String,
    pub display_name_zh: String,
    pub family: DrumKitFamily,
    pub input_note: u8,
    pub output_note: u8,
    pub channel: u8,
    pub choke_group: Option<u8>,
    pub choke_policy: ChokePolicy,
    pub velocity_curve: VelocityCurveMode,
    pub fixed_velocity: u8,
    pub layer_mode: VelocityLayerMode,
    pub round_robin_mode: RoundRobinMode,
    pub gain_permille: u16,
    pub pan_permille: i16,
    pub muted: bool,
    pub solo: bool,
    pub layers: Vec<VelocityLayer>,
}

impl DrumPieceMapping {
    pub fn validate(&self) -> Result<(), DrumMapLayerError> {
        if self.piece_code.trim().is_empty() {
            return Err(DrumMapLayerError::EmptyPieceCode);
        }
        if self.display_name_zh.trim().is_empty() {
            return Err(DrumMapLayerError::EmptyPieceName);
        }
        if self.input_note > max_midi_note() {
            return Err(DrumMapLayerError::InvalidNotePitch {
                pitch: self.input_note,
            });
        }
        if self.output_note > max_midi_note() {
            return Err(DrumMapLayerError::InvalidNotePitch {
                pitch: self.output_note,
            });
        }
        if self.channel > max_midi_channel() {
            return Err(DrumMapLayerError::InvalidChannel {
                channel: self.channel,
            });
        }
        if let Some(group_id) = self.choke_group
            && (group_id == 0 || group_id > max_choke_groups())
        {
            return Err(DrumMapLayerError::InvalidChokeGroup {
                group_id,
                max: max_choke_groups(),
            });
        }
        if let ChokePolicy::MuteTargetNote { target_note } = self.choke_policy
            && target_note > max_midi_note()
        {
            return Err(DrumMapLayerError::InvalidNotePitch { pitch: target_note });
        }
        if self.fixed_velocity < min_velocity() || self.fixed_velocity > max_velocity() {
            return Err(DrumMapLayerError::InvalidVelocity {
                velocity: self.fixed_velocity,
            });
        }
        if self.gain_permille > max_gain_permille() {
            return Err(DrumMapLayerError::InvalidGainPermille {
                actual: self.gain_permille,
                max: max_gain_permille(),
            });
        }
        if self.pan_permille < min_pan_permille() || self.pan_permille > max_pan_permille() {
            return Err(DrumMapLayerError::InvalidPanPermille {
                actual: self.pan_permille,
                min: min_pan_permille(),
                max: max_pan_permille(),
            });
        }
        if self.layers.is_empty() {
            return Err(DrumMapLayerError::EmptyLayerList {
                piece_code: self.piece_code.clone(),
            });
        }
        if self.layers.len() > max_layers_per_piece() {
            return Err(DrumMapLayerError::TooManyLayers {
                piece_code: self.piece_code.clone(),
                actual: self.layers.len(),
                max: max_layers_per_piece(),
            });
        }
        let mut seen_layer_ids = BTreeSet::new();
        for layer in &self.layers {
            layer.validate()?;
            if !seen_layer_ids.insert(layer.layer_id) {
                return Err(DrumMapLayerError::DuplicateLayerId {
                    layer_id: layer.layer_id,
                });
            }
        }
        self.validate_coverage()
    }

    pub fn validate_coverage(&self) -> Result<(), DrumMapLayerError> {
        let (gaps, overlaps) = find_velocity_gaps_and_overlaps(self);
        if let Some(&vel) = gaps.first() {
            return Err(DrumMapLayerError::VelocityGap {
                piece_code: self.piece_code.clone(),
                velocity: vel,
            });
        }
        if self.layer_mode == VelocityLayerMode::HardSplit
            && let Some(&vel) = overlaps.first()
        {
            return Err(DrumMapLayerError::VelocityOverlap {
                piece_code: self.piece_code.clone(),
                velocity: vel,
            });
        }
        Ok(())
    }

    pub fn remap_velocity(&self, raw_velocity: u8) -> Result<u8, DrumMapLayerError> {
        if raw_velocity < min_velocity() || raw_velocity > max_velocity() {
            return Err(DrumMapLayerError::InvalidVelocity {
                velocity: raw_velocity,
            });
        }
        Ok(self.velocity_curve.apply(raw_velocity, self.fixed_velocity))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DrumMapSpec {
    pub code: String,
    pub name_zh: String,
    pub default_channel: u8,
    pub pieces: BTreeMap<u8, DrumPieceMapping>,
}

impl DrumMapSpec {
    pub fn validate(&self) -> Result<(), DrumMapLayerError> {
        if self.code.trim().is_empty() {
            return Err(DrumMapLayerError::EmptyMapCode);
        }
        if self.name_zh.trim().is_empty() {
            return Err(DrumMapLayerError::EmptyMapName);
        }
        if self.default_channel > max_midi_channel() {
            return Err(DrumMapLayerError::InvalidChannel {
                channel: self.default_channel,
            });
        }
        if self.pieces.len() > max_pieces_per_map() {
            return Err(DrumMapLayerError::TooManyPieces {
                actual: self.pieces.len(),
                max: max_pieces_per_map(),
            });
        }
        let mut seen_codes = BTreeSet::new();
        for (&key_note, piece) in &self.pieces {
            if key_note != piece.input_note {
                return Err(DrumMapLayerError::MapKeyMismatch {
                    key_note,
                    piece_note: piece.input_note,
                });
            }
            piece.validate()?;
            if !seen_codes.insert(piece.piece_code.as_str()) {
                return Err(DrumMapLayerError::DuplicatePieceCode {
                    piece_code: piece.piece_code.clone(),
                });
            }
        }
        Ok(())
    }

    pub fn lookup_by_input_note(&self, note: u8) -> Option<&DrumPieceMapping> {
        self.pieces.get(&note)
    }

    pub fn remap_note(&self, input_note: u8) -> Result<u8, DrumMapLayerError> {
        if input_note > max_midi_note() {
            return Err(DrumMapLayerError::InvalidNotePitch { pitch: input_note });
        }
        self.pieces
            .get(&input_note)
            .map(|piece| piece.output_note)
            .ok_or(DrumMapLayerError::UnmappedNote { note: input_note })
    }

    pub fn coverage_report(&self) -> DrumMapCoverageReport {
        let mut total_layer_count = 0usize;
        let mut max_layers_on_single_piece = 0usize;
        let mut fully_covered_pieces = 0usize;
        let mut choke_group_usage: BTreeMap<u8, usize> = BTreeMap::new();
        for piece in self.pieces.values() {
            total_layer_count += piece.layers.len();
            if piece.layers.len() > max_layers_on_single_piece {
                max_layers_on_single_piece = piece.layers.len();
            }
            if let Some(group_id) = piece.choke_group {
                *choke_group_usage.entry(group_id).or_insert(0) += 1;
            }
            if piece.validate_coverage().is_ok() {
                fully_covered_pieces += 1;
            }
        }
        DrumMapCoverageReport {
            piece_count: self.pieces.len(),
            total_layer_count,
            choke_group_usage,
            max_layers_on_single_piece,
            fully_covered_pieces,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DrumMapCoverageReport {
    pub piece_count: usize,
    pub total_layer_count: usize,
    pub choke_group_usage: BTreeMap<u8, usize>,
    pub max_layers_on_single_piece: usize,
    pub fully_covered_pieces: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DrumTriggerInput {
    pub event_id: u64,
    pub start_tick: u64,
    pub input_note: u8,
    pub velocity: u8,
    pub channel: u8,
}

impl DrumTriggerInput {
    pub fn validate(&self) -> Result<(), DrumMapLayerError> {
        if self.input_note > max_midi_note() {
            return Err(DrumMapLayerError::InvalidNotePitch {
                pitch: self.input_note,
            });
        }
        if self.velocity < min_velocity() || self.velocity > max_velocity() {
            return Err(DrumMapLayerError::InvalidVelocity {
                velocity: self.velocity,
            });
        }
        if self.channel > max_midi_channel() {
            return Err(DrumMapLayerError::InvalidChannel {
                channel: self.channel,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedLayerHit {
    pub layer_id: u32,
    pub sample_key: String,
    pub weight_permille: u16,
    pub effective_velocity: u8,
    pub round_robin_index: u8,
    pub effective_gain_permille: u16,
    pub effective_pan_permille: i16,
    pub pitch_offset_semitones: i8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedDrumHit {
    pub event_id: u64,
    pub start_tick: u64,
    pub piece_code: String,
    pub input_note: u8,
    pub output_note: u8,
    pub channel: u8,
    pub mapped_velocity: u8,
    pub choke_group: Option<u8>,
    pub choked_event_ids: Vec<u64>,
    pub layer_hits: Vec<ResolvedLayerHit>,
    pub is_muted: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LayerResolutionReport {
    pub input_count: usize,
    pub resolved_count: usize,
    pub muted_count: usize,
    pub choke_trigger_count: usize,
    pub crossfade_hit_count: usize,
    pub unmapped_count: usize,
    pub layer_distribution: BTreeMap<u32, usize>,
}

pub fn build_preset_map(code: &str) -> Result<DrumMapSpec, DrumMapLayerError> {
    DrumMapPresetId::from_code(code)
        .map(DrumMapPresetId::build_map)
        .ok_or_else(|| DrumMapLayerError::PresetNotFound {
            code: code.to_owned(),
        })
}

pub fn remap_note_table(map: &DrumMapSpec) -> BTreeMap<u8, u8> {
    let mut table = BTreeMap::new();
    for (&input_note, piece) in &map.pieces {
        table.insert(input_note, piece.output_note);
    }
    table
}

pub fn find_velocity_gaps_and_overlaps(piece: &DrumPieceMapping) -> (Vec<u8>, Vec<u8>) {
    let mut gaps = Vec::new();
    let mut overlaps = Vec::new();
    for velocity in min_velocity()..=max_velocity() {
        let mut count = 0usize;
        for layer in &piece.layers {
            if layer.contains_velocity(velocity) {
                count += 1;
            }
        }
        if count == 0 {
            gaps.push(velocity);
        } else if count > 1 {
            overlaps.push(velocity);
        }
    }
    (gaps, overlaps)
}

pub fn splitmix64(input: u64) -> u64 {
    let mut z = input.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

fn select_round_robin_index(
    mode: RoundRobinMode,
    count: u8,
    hit_counter: u64,
    last_index: Option<u8>,
    seed: u64,
    event_id: u64,
    layer_id: u32,
) -> u8 {
    if count <= 1 {
        return 0;
    }
    let span = u64::from(count);
    match mode {
        RoundRobinMode::Cycle => u8::try_from(hit_counter % span).unwrap_or(0),
        RoundRobinMode::Alternating => {
            let period = span * 2 - 2;
            let pos = hit_counter % period;
            let idx = if pos < span { pos } else { period - pos };
            u8::try_from(idx).unwrap_or(0)
        }
        RoundRobinMode::DeterministicRandom => {
            let hash = splitmix64(
                seed ^ event_id.rotate_left(19)
                    ^ u64::from(layer_id).wrapping_mul(0x517c_c1b7_2722_0a95),
            );
            u8::try_from(hash % span).unwrap_or(0)
        }
        RoundRobinMode::NoRepeatRandom => {
            let hash = splitmix64(
                seed ^ event_id.rotate_left(23)
                    ^ u64::from(layer_id).wrapping_mul(0x2545_f491_4f6c_dd1d),
            );
            let mut idx = u8::try_from(hash % span).unwrap_or(0);
            if let Some(prev) = last_index
                && idx == prev
            {
                idx = (idx + 1) % count;
            }
            idx
        }
    }
}

fn combine_gain_permille(piece_gain: u16, layer_gain: u16, weight_permille: u16) -> u16 {
    let product = u64::from(piece_gain) * u64::from(layer_gain) * u64::from(weight_permille);
    let scaled = (product + 500_000) / 1_000_000;
    u16::try_from(scaled.min(u64::from(max_gain_permille()))).unwrap_or(max_gain_permille())
}

fn combine_pan_permille(piece_pan: i16, layer_pan: i16) -> i16 {
    let sum = i32::from(piece_pan) + i32::from(layer_pan);
    let clamped = sum.clamp(i32::from(min_pan_permille()), i32::from(max_pan_permille()));
    i16::try_from(clamped).unwrap_or(0)
}

fn select_layer_weights(piece: &DrumPieceMapping, velocity: u8) -> Vec<(&VelocityLayer, u16)> {
    match piece.layer_mode {
        VelocityLayerMode::HardSplit => {
            for layer in &piece.layers {
                if layer.contains_velocity(velocity) {
                    return vec![(layer, 1000)];
                }
            }
            Vec::new()
        }
        VelocityLayerMode::Stacked => {
            let matching: Vec<&VelocityLayer> = piece
                .layers
                .iter()
                .filter(|layer| layer.contains_velocity(velocity))
                .collect();
            if matching.is_empty() {
                return Vec::new();
            }
            let n = matching.len();
            let base = u16::try_from(1000 / n).unwrap_or(0);
            let mut rem = 1000_u16.saturating_sub(base * u16::try_from(n).unwrap_or(1));
            matching
                .into_iter()
                .map(|layer| {
                    let bonus = if rem > 0 {
                        rem -= 1;
                        1
                    } else {
                        0
                    };
                    (layer, base + bonus)
                })
                .collect()
        }
        VelocityLayerMode::Crossfade => {
            let mut weighted: Vec<(&VelocityLayer, u32)> = Vec::new();
            for layer in &piece.layers {
                let width = i32::from(layer.crossfade_width);
                let min_v = i32::from(layer.min_velocity);
                let max_v = i32::from(layer.max_velocity);
                let v = i32::from(velocity);
                if layer.contains_velocity(velocity) {
                    let w = if width > 0 && v - min_v < width && min_v > 1 {
                        let dist = v - (min_v - width);
                        let span = width * 2;
                        ((dist * 1000 + span / 2) / span).clamp(1, 1000) as u32
                    } else if width > 0 && max_v - v < width && max_v < 127 {
                        let dist = (max_v + width) - v;
                        let span = width * 2;
                        ((dist * 1000 + span / 2) / span).clamp(1, 1000) as u32
                    } else {
                        1000
                    };
                    weighted.push((layer, w));
                } else if width > 0 {
                    if v < min_v && min_v - v <= width {
                        let dist = width - (min_v - v);
                        let span = width * 2;
                        let w = ((dist * 1000 + span / 2) / span).clamp(0, 1000) as u32;
                        if w > 0 {
                            weighted.push((layer, w));
                        }
                    } else if v > max_v && v - max_v <= width {
                        let dist = width - (v - max_v);
                        let span = width * 2;
                        let w = ((dist * 1000 + span / 2) / span).clamp(0, 1000) as u32;
                        if w > 0 {
                            weighted.push((layer, w));
                        }
                    }
                }
            }
            if weighted.is_empty() {
                return Vec::new();
            }
            let total: u32 = weighted.iter().map(|&(_, w)| w).sum();
            if total == 0 {
                return Vec::new();
            }
            let mut result: Vec<(&VelocityLayer, u16)> = Vec::with_capacity(weighted.len());
            let mut allocated = 0_u16;
            for (idx, (layer, raw_w)) in weighted.iter().enumerate() {
                let norm_w = if idx + 1 == weighted.len() {
                    1000_u16.saturating_sub(allocated)
                } else {
                    let computed = u16::try_from((*raw_w * 1000 + total / 2) / total).unwrap_or(0);
                    let capped = computed.min(1000_u16.saturating_sub(allocated));
                    allocated += capped;
                    capped
                };
                if norm_w > 0 {
                    result.push((*layer, norm_w));
                }
            }
            result
        }
    }
}

pub fn resolve_drum_events(
    events: &[DrumTriggerInput],
    map: &DrumMapSpec,
    seed: u64,
    strict_unmapped: bool,
) -> Result<(Vec<ResolvedDrumHit>, LayerResolutionReport), DrumMapLayerError> {
    if events.is_empty() {
        return Err(DrumMapLayerError::EmptyEventList);
    }
    map.validate()?;

    let any_solo = map.pieces.values().any(|piece| piece.solo);
    let mut hits = Vec::with_capacity(events.len());
    let mut layer_counters: BTreeMap<u32, u64> = BTreeMap::new();
    let mut layer_last_rr: BTreeMap<u32, u8> = BTreeMap::new();
    let mut layer_distribution: BTreeMap<u32, usize> = BTreeMap::new();
    let mut active_by_group: BTreeMap<u8, Vec<u64>> = BTreeMap::new();
    let mut active_by_note: BTreeMap<u8, Vec<u64>> = BTreeMap::new();

    let mut muted_count = 0usize;
    let mut choke_trigger_count = 0usize;
    let mut crossfade_hit_count = 0usize;
    let mut unmapped_count = 0usize;

    let mut ordered: Vec<&DrumTriggerInput> = events.iter().collect();
    ordered.sort_by_key(|event| (event.start_tick, event.event_id));

    for event in ordered {
        event.validate()?;
        let Some(piece) = map.lookup_by_input_note(event.input_note) else {
            unmapped_count += 1;
            if strict_unmapped {
                return Err(DrumMapLayerError::UnmappedNote {
                    note: event.input_note,
                });
            }
            continue;
        };

        let is_muted = piece.muted || (any_solo && !piece.solo);
        let mapped_velocity = piece.remap_velocity(event.velocity)?;

        let mut choked_event_ids = Vec::new();
        if !is_muted {
            match piece.choke_policy {
                ChokePolicy::None => {}
                ChokePolicy::MuteSameGroup => {
                    if let Some(group_id) = piece.choke_group
                        && let Some(prev) = active_by_group.get_mut(&group_id)
                        && !prev.is_empty()
                    {
                        choked_event_ids.extend(prev.drain(..));
                        choke_trigger_count += 1;
                    }
                }
                ChokePolicy::MuteTargetNote { target_note } => {
                    if let Some(prev) = active_by_note.get_mut(&target_note)
                        && !prev.is_empty()
                    {
                        choked_event_ids.extend(prev.drain(..));
                        choke_trigger_count += 1;
                    }
                }
            }
            if let Some(group_id) = piece.choke_group {
                active_by_group
                    .entry(group_id)
                    .or_default()
                    .push(event.event_id);
            }
            active_by_note
                .entry(piece.output_note)
                .or_default()
                .push(event.event_id);
        } else {
            muted_count += 1;
        }

        let weighted_layers = select_layer_weights(piece, mapped_velocity);
        if weighted_layers.len() > 1 && piece.layer_mode == VelocityLayerMode::Crossfade {
            crossfade_hit_count += 1;
        }

        let mut layer_hits = Vec::with_capacity(weighted_layers.len());
        for (layer, weight_permille) in weighted_layers {
            let counter_entry = layer_counters.entry(layer.layer_id).or_insert(0);
            let last_rr = layer_last_rr.get(&layer.layer_id).copied();
            let rr_index = select_round_robin_index(
                piece.round_robin_mode,
                layer.round_robin_count,
                *counter_entry,
                last_rr,
                seed,
                event.event_id,
                layer.layer_id,
            );
            *counter_entry += 1;
            layer_last_rr.insert(layer.layer_id, rr_index);
            *layer_distribution.entry(layer.layer_id).or_insert(0) += 1;

            let eff_vel_u32 =
                (u32::from(mapped_velocity) * u32::from(weight_permille) + 500) / 1000;
            let eff_vel = u8::try_from(eff_vel_u32.clamp(1, 127)).unwrap_or(1);

            layer_hits.push(ResolvedLayerHit {
                layer_id: layer.layer_id,
                sample_key: layer.sample_key.clone(),
                weight_permille,
                effective_velocity: eff_vel,
                round_robin_index: rr_index,
                effective_gain_permille: combine_gain_permille(
                    piece.gain_permille,
                    layer.gain_permille,
                    weight_permille,
                ),
                effective_pan_permille: combine_pan_permille(
                    piece.pan_permille,
                    layer.pan_permille,
                ),
                pitch_offset_semitones: layer.pitch_offset_semitones,
            });
        }

        hits.push(ResolvedDrumHit {
            event_id: event.event_id,
            start_tick: event.start_tick,
            piece_code: piece.piece_code.clone(),
            input_note: event.input_note,
            output_note: piece.output_note,
            channel: piece.channel,
            mapped_velocity,
            choke_group: piece.choke_group,
            choked_event_ids,
            layer_hits,
            is_muted,
        });
    }

    let report = LayerResolutionReport {
        input_count: events.len(),
        resolved_count: hits.len(),
        muted_count,
        choke_trigger_count,
        crossfade_hit_count,
        unmapped_count,
        layer_distribution,
    };
    Ok((hits, report))
}

#[cfg(test)]
mod tests;
