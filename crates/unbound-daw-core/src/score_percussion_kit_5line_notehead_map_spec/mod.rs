use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub type KitResult<T> = Result<T, KitMapError>;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KitMapError {
    EmptyKitId,
    EmptyKitName,
    InvalidMidiPitch(u8),
    DuplicatePitchMapping(u8),
    InvalidStaffStep(i8),
    InvalidStaffMetrics(String),
    UnknownPitch(u8),
    UnknownInstrument(String),
    EmptySequence,
    InvalidTickOrder { previous: u64, current: u64 },
    InvalidDuration(u64),
    InvalidVelocity(u8),
    InvalidTimeSignature { numerator: u8, denominator: u8 },
    InvalidTicksPerQuarter(u32),
    InvalidBarIndex(usize),
    ConflictingMapping { pitch: u8, reason: String },
    EmptyPresetName,
    UnsupportedKitStandard(String),
    InvalidAnnotationOffset(String),
    InvalidBeamSubdivision(u32),
    EmptyExportLabel,
    IncompatibleMigration { source: String, target: String },
    InvalidStickingPattern(String),
    InvalidGhostThreshold { ghost_max: u8, accent_min: u8 },
}

impl fmt::Display for KitMapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyKitId => write!(f, "套鼓规范标识不能为空"),
            Self::EmptyKitName => write!(f, "套鼓规范名称不能为空"),
            Self::InvalidMidiPitch(pitch) => {
                write!(f, "MIDI 音高编号超出有效范围：{pitch}（允许 0..=127）")
            }
            Self::DuplicatePitchMapping(pitch) => {
                write!(f, "MIDI 音高 {pitch} 存在重复的五线谱映射定义")
            }
            Self::InvalidStaffStep(step) => {
                write!(f, "五线谱线间位置超出允许范围：{step}（允许 -6..=14）")
            }
            Self::InvalidStaffMetrics(detail) => {
                write!(f, "五线谱排版度量参数无效：{detail}")
            }
            Self::UnknownPitch(pitch) => {
                write!(f, "当前套鼓规范中未找到 MIDI 音高 {pitch} 的映射规则")
            }
            Self::UnknownInstrument(id) => {
                write!(f, "当前套鼓规范中未找到乐器标识：{id}")
            }
            Self::EmptySequence => write!(f, "打击乐事件序列不能为空"),
            Self::InvalidTickOrder { previous, current } => {
                write!(
                    f,
                    "事件时间戳必须非递减：前一位置 {previous}，当前位置 {current}"
                )
            }
            Self::InvalidDuration(duration) => {
                write!(f, "音符时值必须大于零，当前为 {duration}")
            }
            Self::InvalidVelocity(velocity) => {
                write!(f, "MIDI 力度值超出有效范围：{velocity}（允许 1..=127）")
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(f, "拍号无效：{numerator}/{denominator}")
            }
            Self::InvalidTicksPerQuarter(tpq) => {
                write!(f, "四分音符分辨率必须大于零，当前为 {tpq}")
            }
            Self::InvalidBarIndex(index) => {
                write!(f, "小节索引越界：{index}")
            }
            Self::ConflictingMapping { pitch, reason } => {
                write!(f, "MIDI 音高 {pitch} 的映射存在冲突：{reason}")
            }
            Self::EmptyPresetName => write!(f, "预设套鼓名称不能为空"),
            Self::UnsupportedKitStandard(name) => {
                write!(f, "不支持的套鼓标准类型：{name}")
            }
            Self::InvalidAnnotationOffset(detail) => {
                write!(f, "演奏技法标注偏移参数无效：{detail}")
            }
            Self::InvalidBeamSubdivision(subdivision) => {
                write!(f, "符尾连梁细分值无效：{subdivision}")
            }
            Self::EmptyExportLabel => write!(f, "导出规范标签不能为空"),
            Self::IncompatibleMigration { source, target } => {
                write!(
                    f,
                    "无法在套鼓规范 {source} 与 {target} 之间建立完整映射迁移"
                )
            }
            Self::InvalidStickingPattern(detail) => {
                write!(f, "手脚指法标记无效：{detail}")
            }
            Self::InvalidGhostThreshold {
                ghost_max,
                accent_min,
            } => {
                write!(
                    f,
                    "幽灵音与重音力度阈值冲突：幽灵音上限 {ghost_max} 必须小于重音下限 {accent_min}"
                )
            }
        }
    }
}

impl std::error::Error for KitMapError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KitStandard {
    GmLevel1,
    GmLevel2,
    RockModern,
    JazzAcoustic,
    ElectronicClassic,
    OrchestralPercussion,
    Custom,
}

impl KitStandard {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::GmLevel1 => "gm-level-1",
            Self::GmLevel2 => "gm-level-2",
            Self::RockModern => "rock-modern",
            Self::JazzAcoustic => "jazz-acoustic",
            Self::ElectronicClassic => "electronic-classic",
            Self::OrchestralPercussion => "orchestral-percussion",
            Self::Custom => "custom",
        }
    }

    pub fn display_zh(&self) -> &'static str {
        match self {
            Self::GmLevel1 => "GM1 标准套鼓",
            Self::GmLevel2 => "GM2 扩展套鼓",
            Self::RockModern => "现代摇滚套鼓",
            Self::JazzAcoustic => "原声爵士套鼓",
            Self::ElectronicClassic => "经典电子鼓机",
            Self::OrchestralPercussion => "交响打击乐套组",
            Self::Custom => "自定义套鼓",
        }
    }

    pub fn parse_label(label: &str) -> KitResult<Self> {
        let trimmed = label.trim().to_ascii_lowercase();
        match trimmed.as_str() {
            "gm1" | "gm-level-1" | "gm" => Ok(Self::GmLevel1),
            "gm2" | "gm-level-2" => Ok(Self::GmLevel2),
            "rock" | "rock-modern" => Ok(Self::RockModern),
            "jazz" | "jazz-acoustic" => Ok(Self::JazzAcoustic),
            "electronic" | "electronic-classic" | "808" => Ok(Self::ElectronicClassic),
            "orchestral" | "orchestral-percussion" => Ok(Self::OrchestralPercussion),
            "custom" => Ok(Self::Custom),
            _ => Err(KitMapError::UnsupportedKitStandard(label.to_string())),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum InstrumentFamily {
    Kick,
    Snare,
    HiHat,
    Tom,
    RideCymbal,
    CrashCymbal,
    EffectCymbal,
    HandPercussion,
    Auxiliary,
}

impl InstrumentFamily {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Kick => "kick",
            Self::Snare => "snare",
            Self::HiHat => "hi-hat",
            Self::Tom => "tom",
            Self::RideCymbal => "ride-cymbal",
            Self::CrashCymbal => "crash-cymbal",
            Self::EffectCymbal => "effect-cymbal",
            Self::HandPercussion => "hand-percussion",
            Self::Auxiliary => "auxiliary",
        }
    }

    pub fn display_zh(&self) -> &'static str {
        match self {
            Self::Kick => "底鼓",
            Self::Snare => "军鼓",
            Self::HiHat => "踩镲",
            Self::Tom => "通鼓",
            Self::RideCymbal => "叮叮镲",
            Self::CrashCymbal => "吊镲",
            Self::EffectCymbal => "效果镲",
            Self::HandPercussion => "手鼓类打击乐",
            Self::Auxiliary => "辅助打击乐",
        }
    }

    pub fn default_voice(&self) -> PercussionVoice {
        match self {
            Self::Kick => PercussionVoice::Foot,
            _ => PercussionVoice::Hand,
        }
    }

    pub fn is_cymbal_like(&self) -> bool {
        matches!(
            self,
            Self::HiHat | Self::RideCymbal | Self::CrashCymbal | Self::EffectCymbal
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NoteheadShape {
    NormalFilled,
    NormalOpen,
    Cross,
    LargeCross,
    CircledCross,
    DiamondFilled,
    DiamondOpen,
    TriangleFilled,
    TriangleOpen,
    SquareFilled,
    Plus,
    Slash,
    GhostParenthesized,
    MutedBracketed,
}

impl NoteheadShape {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::NormalFilled => "normal-filled",
            Self::NormalOpen => "normal-open",
            Self::Cross => "cross",
            Self::LargeCross => "large-cross",
            Self::CircledCross => "circled-cross",
            Self::DiamondFilled => "diamond-filled",
            Self::DiamondOpen => "diamond-open",
            Self::TriangleFilled => "triangle-filled",
            Self::TriangleOpen => "triangle-open",
            Self::SquareFilled => "square-filled",
            Self::Plus => "plus",
            Self::Slash => "slash",
            Self::GhostParenthesized => "ghost-parenthesized",
            Self::MutedBracketed => "muted-bracketed",
        }
    }

    pub fn display_zh(&self) -> &'static str {
        match self {
            Self::NormalFilled => "实心椭圆符头",
            Self::NormalOpen => "空心椭圆符头",
            Self::Cross => "叉形符头",
            Self::LargeCross => "大叉形符头",
            Self::CircledCross => "圈叉符头",
            Self::DiamondFilled => "实心菱形符头",
            Self::DiamondOpen => "空心菱形符头",
            Self::TriangleFilled => "实心三角符头",
            Self::TriangleOpen => "空心三角符头",
            Self::SquareFilled => "实心方形符头",
            Self::Plus => "十字符头",
            Self::Slash => "斜杠符头",
            Self::GhostParenthesized => "括号幽灵音符头",
            Self::MutedBracketed => "方括号闷音符头",
        }
    }

    pub fn smufl_glyph_name(&self) -> &'static str {
        match self {
            Self::NormalFilled => "noteheadBlack",
            Self::NormalOpen => "noteheadHalf",
            Self::Cross => "noteheadXBlack",
            Self::LargeCross => "noteheadXOrnate",
            Self::CircledCross => "noteheadCircleX",
            Self::DiamondFilled => "noteheadDiamondBlack",
            Self::DiamondOpen => "noteheadDiamondHalf",
            Self::TriangleFilled => "noteheadTriangleUpBlack",
            Self::TriangleOpen => "noteheadTriangleUpHalf",
            Self::SquareFilled => "noteheadSquareBlack",
            Self::Plus => "noteheadPlusBlack",
            Self::Slash => "noteheadSlashVerticalEnds",
            Self::GhostParenthesized => "noteheadParenthesis",
            Self::MutedBracketed => "noteheadBracket",
        }
    }

    pub fn musicxml_value(&self) -> &'static str {
        match self {
            Self::NormalFilled | Self::NormalOpen => "normal",
            Self::Cross | Self::LargeCross => "x",
            Self::CircledCross => "circle-x",
            Self::DiamondFilled | Self::DiamondOpen => "diamond",
            Self::TriangleFilled | Self::TriangleOpen => "triangle",
            Self::SquareFilled => "square",
            Self::Plus => "plus",
            Self::Slash => "slash",
            Self::GhostParenthesized => "normal",
            Self::MutedBracketed => "x",
        }
    }

    pub fn is_open_variant(&self) -> bool {
        matches!(
            self,
            Self::NormalOpen | Self::DiamondOpen | Self::TriangleOpen
        )
    }

    pub fn has_enclosure(&self) -> bool {
        matches!(
            self,
            Self::CircledCross | Self::GhostParenthesized | Self::MutedBracketed
        )
    }

    pub fn with_open_duration(&self, is_open_value: bool) -> Self {
        if !is_open_value {
            return *self;
        }
        match self {
            Self::NormalFilled => Self::NormalOpen,
            Self::DiamondFilled => Self::DiamondOpen,
            Self::TriangleFilled => Self::TriangleOpen,
            other => *other,
        }
    }

    pub fn with_ghost_wrapper(&self) -> Self {
        match self {
            Self::NormalFilled | Self::NormalOpen | Self::Cross | Self::SquareFilled => {
                Self::GhostParenthesized
            }
            other => *other,
        }
    }

    pub fn width_ratio(&self) -> f64 {
        match self {
            Self::NormalFilled | Self::NormalOpen => 1.18,
            Self::Cross => 1.05,
            Self::LargeCross => 1.32,
            Self::CircledCross => 1.38,
            Self::DiamondFilled | Self::DiamondOpen => 1.12,
            Self::TriangleFilled | Self::TriangleOpen => 1.15,
            Self::SquareFilled => 1.08,
            Self::Plus => 1.06,
            Self::Slash => 1.24,
            Self::GhostParenthesized => 1.72,
            Self::MutedBracketed => 1.66,
        }
    }

    pub fn height_ratio(&self) -> f64 {
        match self {
            Self::NormalFilled | Self::NormalOpen => 0.96,
            Self::Cross | Self::Plus | Self::SquareFilled => 0.94,
            Self::LargeCross => 1.18,
            Self::CircledCross => 1.26,
            Self::DiamondFilled | Self::DiamondOpen => 1.08,
            Self::TriangleFilled | Self::TriangleOpen => 1.04,
            Self::Slash => 1.0,
            Self::GhostParenthesized => 1.12,
            Self::MutedBracketed => 1.14,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EnclosureStyle {
    None,
    Parentheses,
    SquareBrackets,
    Circle,
}

impl EnclosureStyle {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Parentheses => "parentheses",
            Self::SquareBrackets => "square-brackets",
            Self::Circle => "circle",
        }
    }

    pub fn padding_spaces(&self) -> f64 {
        match self {
            Self::None => 0.0,
            Self::Parentheses => 0.34,
            Self::SquareBrackets => 0.30,
            Self::Circle => 0.24,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PercussionVoice {
    Hand,
    Foot,
}

impl PercussionVoice {
    pub fn voice_number(&self) -> u8 {
        match self {
            Self::Hand => 1,
            Self::Foot => 2,
        }
    }

    pub fn default_stem_direction(&self) -> StemDirection {
        match self {
            Self::Hand => StemDirection::Up,
            Self::Foot => StemDirection::Down,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Hand => "hand",
            Self::Foot => "foot",
        }
    }

    pub fn display_zh(&self) -> &'static str {
        match self {
            Self::Hand => "手部声部",
            Self::Foot => "脚部声部",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StemDirection {
    Up,
    Down,
}

impl StemDirection {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Up => "up",
            Self::Down => "down",
        }
    }

    pub fn display_zh(&self) -> &'static str {
        match self {
            Self::Up => "符干向上",
            Self::Down => "符干向下",
        }
    }

    pub fn sign(&self) -> f64 {
        match self {
            Self::Up => 1.0,
            Self::Down => -1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PlayingTechnique {
    NormalHit,
    OpenHiHat,
    ClosedHiHat,
    HalfOpenHiHat,
    PedalChick,
    PedalSplash,
    CymbalChoke,
    RimShot,
    CrossStick,
    RideBell,
    RideBow,
    RideEdge,
    GhostNote,
    Flam,
    Drag,
    BuzzRoll,
    BrushSweep,
    BrushTap,
    MuteHand,
    Accent,
    Marcato,
    Tenuto,
    Staccato,
}

impl PlayingTechnique {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::NormalHit => "normal-hit",
            Self::OpenHiHat => "open-hi-hat",
            Self::ClosedHiHat => "closed-hi-hat",
            Self::HalfOpenHiHat => "half-open-hi-hat",
            Self::PedalChick => "pedal-chick",
            Self::PedalSplash => "pedal-splash",
            Self::CymbalChoke => "cymbal-choke",
            Self::RimShot => "rim-shot",
            Self::CrossStick => "cross-stick",
            Self::RideBell => "ride-bell",
            Self::RideBow => "ride-bow",
            Self::RideEdge => "ride-edge",
            Self::GhostNote => "ghost-note",
            Self::Flam => "flam",
            Self::Drag => "drag",
            Self::BuzzRoll => "buzz-roll",
            Self::BrushSweep => "brush-sweep",
            Self::BrushTap => "brush-tap",
            Self::MuteHand => "mute-hand",
            Self::Accent => "accent",
            Self::Marcato => "marcato",
            Self::Tenuto => "tenuto",
            Self::Staccato => "staccato",
        }
    }

    pub fn display_zh(&self) -> &'static str {
        match self {
            Self::NormalHit => "常规击打",
            Self::OpenHiHat => "开镲",
            Self::ClosedHiHat => "闭镲",
            Self::HalfOpenHiHat => "半开镲",
            Self::PedalChick => "踏板闭镲",
            Self::PedalSplash => "踏板泼镲",
            Self::CymbalChoke => "止音抓镲",
            Self::RimShot => "边击",
            Self::CrossStick => "敲鼓边",
            Self::RideBell => "镲帽",
            Self::RideBow => "镲面",
            Self::RideEdge => "镲边",
            Self::GhostNote => "幽灵音",
            Self::Flam => "倚音双击",
            Self::Drag => "拖拽双倚音",
            Self::BuzzRoll => "滚奏",
            Self::BrushSweep => "鼓刷扫奏",
            Self::BrushTap => "鼓刷点奏",
            Self::MuteHand => "手掌闷音",
            Self::Accent => "重音",
            Self::Marcato => "强重音",
            Self::Tenuto => "保持音",
            Self::Staccato => "跳音",
        }
    }

    pub fn symbol_mark(&self) -> &'static str {
        match self {
            Self::NormalHit => "",
            Self::OpenHiHat => "o",
            Self::ClosedHiHat => "+",
            Self::HalfOpenHiHat => "ø",
            Self::PedalChick => "P",
            Self::PedalSplash => "s",
            Self::CymbalChoke => "choke",
            Self::RimShot => "rim",
            Self::CrossStick => "x-stk",
            Self::RideBell => "bell",
            Self::RideBow => "bow",
            Self::RideEdge => "edge",
            Self::GhostNote => "()",
            Self::Flam => "flam",
            Self::Drag => "drag",
            Self::BuzzRoll => "z",
            Self::BrushSweep => "sweep",
            Self::BrushTap => "tap",
            Self::MuteHand => "mute",
            Self::Accent => ">",
            Self::Marcato => "^",
            Self::Tenuto => "-",
            Self::Staccato => ".",
        }
    }

    pub fn is_above_staff_preferred(&self) -> bool {
        matches!(
            self,
            Self::OpenHiHat
                | Self::ClosedHiHat
                | Self::HalfOpenHiHat
                | Self::CymbalChoke
                | Self::RideBell
                | Self::RideBow
                | Self::RideEdge
                | Self::RimShot
                | Self::CrossStick
                | Self::BrushSweep
                | Self::BrushTap
                | Self::MuteHand
                | Self::Accent
                | Self::Marcato
        )
    }

    pub fn priority_rank(&self) -> u8 {
        match self {
            Self::GhostNote => 1,
            Self::Staccato | Self::Tenuto => 2,
            Self::Accent | Self::Marcato => 3,
            Self::OpenHiHat | Self::ClosedHiHat | Self::HalfOpenHiHat => 4,
            Self::CymbalChoke | Self::MuteHand => 5,
            Self::RimShot | Self::CrossStick | Self::RideBell | Self::RideBow | Self::RideEdge => 6,
            Self::Flam | Self::Drag | Self::BuzzRoll => 7,
            Self::BrushSweep | Self::BrushTap => 8,
            Self::PedalChick | Self::PedalSplash => 9,
            Self::NormalHit => 0,
        }
    }

    pub fn overrides_notehead(&self) -> Option<NoteheadShape> {
        match self {
            Self::GhostNote => Some(NoteheadShape::GhostParenthesized),
            Self::CymbalChoke | Self::MuteHand => Some(NoteheadShape::MutedBracketed),
            Self::RideBell => Some(NoteheadShape::DiamondFilled),
            Self::CrossStick => Some(NoteheadShape::SquareFilled),
            Self::OpenHiHat => Some(NoteheadShape::CircledCross),
            Self::ClosedHiHat => Some(NoteheadShape::Cross),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StickingMark {
    Right,
    Left,
    Kick,
    HiHatFoot,
    Both,
}

impl StickingMark {
    pub fn symbol(&self) -> &'static str {
        match self {
            Self::Right => "R",
            Self::Left => "L",
            Self::Kick => "K",
            Self::HiHatFoot => "H",
            Self::Both => "RL",
        }
    }

    pub fn parse(token: &str) -> KitResult<Self> {
        match token.trim() {
            "R" | "r" => Ok(Self::Right),
            "L" | "l" => Ok(Self::Left),
            "K" | "k" => Ok(Self::Kick),
            "H" | "h" => Ok(Self::HiHatFoot),
            "RL" | "LR" | "B" | "b" => Ok(Self::Both),
            other => Err(KitMapError::InvalidStickingPattern(other.to_string())),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StaffPosition {
    pub step: i8,
}

impl StaffPosition {
    pub fn new(step: i8) -> KitResult<Self> {
        if !(-6..=14).contains(&step) {
            return Err(KitMapError::InvalidStaffStep(step));
        }
        Ok(Self { step })
    }

    pub fn is_line(&self) -> bool {
        self.step.rem_euclid(2) == 0
    }

    pub fn is_space(&self) -> bool {
        !self.is_line()
    }

    pub fn line_number_from_bottom(&self) -> Option<i8> {
        if self.is_line() {
            Some(self.step / 2 + 1)
        } else {
            None
        }
    }

    pub fn space_number_from_bottom(&self) -> Option<i8> {
        if self.is_space() {
            Some(self.step.div_euclid(2) + 1)
        } else {
            None
        }
    }

    pub fn is_within_staff(&self) -> bool {
        (0..=8).contains(&self.step)
    }

    pub fn ledger_line_steps(&self) -> Vec<i8> {
        let mut lines = Vec::new();
        if self.step < 0 {
            let mut cursor = -2;
            while cursor >= self.step {
                lines.push(cursor);
                cursor -= 2;
            }
        } else if self.step > 8 {
            let mut cursor = 10;
            while cursor <= self.step {
                lines.push(cursor);
                cursor += 2;
            }
        }
        lines
    }

    pub fn display_step_zh(&self) -> String {
        if self.step < 0 {
            return format!("下加第{}线/间（位置 {}）", (-self.step + 1) / 2, self.step);
        }
        if self.step > 8 {
            return format!("上加第{}线/间（位置 {}）", (self.step - 7) / 2, self.step);
        }
        if let Some(line) = self.line_number_from_bottom() {
            format!("第{line}线")
        } else if let Some(space) = self.space_number_from_bottom() {
            format!("第{space}间")
        } else {
            format!("位置 {}", self.step)
        }
    }

    pub fn display_pitch_proxy(&self) -> &'static str {
        match self.step {
            -4 => "A3",
            -3 => "B3",
            -2 => "C4",
            -1 => "D4",
            0 => "E4",
            1 => "F4",
            2 => "G4",
            3 => "A4",
            4 => "B4",
            5 => "C5",
            6 => "D5",
            7 => "E5",
            8 => "F5",
            9 => "G5",
            10 => "A5",
            11 => "B5",
            12 => "C6",
            _ => "N/A",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteMappingEntry {
    pub midi_pitch: u8,
    pub instrument_id: String,
    pub instrument_name_zh: String,
    pub short_label: String,
    pub family: InstrumentFamily,
    pub staff_position: StaffPosition,
    pub notehead: NoteheadShape,
    pub enclosure: EnclosureStyle,
    pub voice: PercussionVoice,
    pub stem_direction: StemDirection,
    pub default_techniques: Vec<PlayingTechnique>,
    pub allow_beam: bool,
    pub ghost_capable: bool,
    pub accent_capable: bool,
    pub choke_target_pitch: Option<u8>,
    pub display_order: u16,
}

impl NoteMappingEntry {
    pub fn validate(&self) -> KitResult<()> {
        if self.midi_pitch > 127 {
            return Err(KitMapError::InvalidMidiPitch(self.midi_pitch));
        }
        let _ = StaffPosition::new(self.staff_position.step)?;
        if self.instrument_id.trim().is_empty() {
            return Err(KitMapError::UnknownInstrument(self.instrument_id.clone()));
        }
        Ok(())
    }

    pub fn effective_notehead(
        &self,
        is_open_duration: bool,
        techniques: &[PlayingTechnique],
    ) -> (NoteheadShape, EnclosureStyle) {
        let mut shape = self.notehead.with_open_duration(is_open_duration);
        let mut enclosure = self.enclosure;

        let mut sorted_techs: Vec<PlayingTechnique> = techniques.to_vec();
        sorted_techs.sort_by_key(|t| t.priority_rank());

        for tech in sorted_techs {
            if let Some(override_shape) = tech.overrides_notehead() {
                shape = override_shape.with_open_duration(is_open_duration);
            }
            match tech {
                PlayingTechnique::GhostNote => {
                    shape = shape.with_ghost_wrapper();
                    enclosure = EnclosureStyle::Parentheses;
                }
                PlayingTechnique::CymbalChoke | PlayingTechnique::MuteHand => {
                    enclosure = EnclosureStyle::SquareBrackets;
                }
                PlayingTechnique::OpenHiHat => {
                    enclosure = EnclosureStyle::Circle;
                }
                _ => {}
            }
        }

        (shape, enclosure)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VelocityPolicy {
    pub ghost_max_velocity: u8,
    pub accent_min_velocity: u8,
    pub marcato_min_velocity: u8,
    pub auto_annotate_ghost: bool,
    pub auto_annotate_accent: bool,
}

impl VelocityPolicy {
    pub fn new(
        ghost_max_velocity: u8,
        accent_min_velocity: u8,
        marcato_min_velocity: u8,
    ) -> KitResult<Self> {
        if ghost_max_velocity == 0 || ghost_max_velocity >= accent_min_velocity {
            return Err(KitMapError::InvalidGhostThreshold {
                ghost_max: ghost_max_velocity,
                accent_min: accent_min_velocity,
            });
        }
        if accent_min_velocity > 127 || marcato_min_velocity > 127 {
            return Err(KitMapError::InvalidVelocity(
                accent_min_velocity.max(marcato_min_velocity),
            ));
        }
        if marcato_min_velocity < accent_min_velocity {
            return Err(KitMapError::InvalidGhostThreshold {
                ghost_max: accent_min_velocity,
                accent_min: marcato_min_velocity,
            });
        }
        Ok(Self {
            ghost_max_velocity,
            accent_min_velocity,
            marcato_min_velocity,
            auto_annotate_ghost: true,
            auto_annotate_accent: true,
        })
    }

    pub fn standard() -> Self {
        Self {
            ghost_max_velocity: 42,
            accent_min_velocity: 108,
            marcato_min_velocity: 122,
            auto_annotate_ghost: true,
            auto_annotate_accent: true,
        }
    }

    pub fn classify_velocity(
        &self,
        velocity: u8,
        entry: &NoteMappingEntry,
    ) -> Vec<PlayingTechnique> {
        let mut derived = Vec::new();
        if self.auto_annotate_ghost && entry.ghost_capable && velocity <= self.ghost_max_velocity {
            derived.push(PlayingTechnique::GhostNote);
        }
        if self.auto_annotate_accent && entry.accent_capable {
            if velocity >= self.marcato_min_velocity {
                derived.push(PlayingTechnique::Marcato);
            } else if velocity >= self.accent_min_velocity {
                derived.push(PlayingTechnique::Accent);
            }
        }
        derived
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StaffMetrics {
    pub staff_space_px: f64,
    pub default_stem_length_spaces: f64,
    pub min_stem_length_spaces: f64,
    pub stem_thickness_spaces: f64,
    pub ledger_extension_spaces: f64,
    pub dot_gap_spaces: f64,
    pub annotation_step_spaces: f64,
    pub grace_note_scale: f64,
    pub min_simultaneous_head_shift_spaces: f64,
}

impl StaffMetrics {
    pub fn standard() -> Self {
        Self {
            staff_space_px: 10.0,
            default_stem_length_spaces: 3.5,
            min_stem_length_spaces: 2.5,
            stem_thickness_spaces: 0.12,
            ledger_extension_spaces: 0.35,
            dot_gap_spaces: 0.42,
            annotation_step_spaces: 0.95,
            grace_note_scale: 0.68,
            min_simultaneous_head_shift_spaces: 1.05,
        }
    }

    pub fn validate(&self) -> KitResult<()> {
        if !self.staff_space_px.is_finite() || self.staff_space_px <= 0.0 {
            return Err(KitMapError::InvalidStaffMetrics(
                "谱间像素高度必须为有限正数".to_string(),
            ));
        }
        if !self.default_stem_length_spaces.is_finite()
            || self.default_stem_length_spaces < self.min_stem_length_spaces
        {
            return Err(KitMapError::InvalidStaffMetrics(
                "默认符干长度不得小于最小符干长度".to_string(),
            ));
        }
        if !self.min_stem_length_spaces.is_finite() || self.min_stem_length_spaces <= 0.0 {
            return Err(KitMapError::InvalidStaffMetrics(
                "最小符干长度必须为有限正数".to_string(),
            ));
        }
        if !self.annotation_step_spaces.is_finite() || self.annotation_step_spaces <= 0.0 {
            return Err(KitMapError::InvalidStaffMetrics(
                "技法标注垂直间距必须为有限正数".to_string(),
            ));
        }
        if !self.grace_note_scale.is_finite()
            || self.grace_note_scale <= 0.2
            || self.grace_note_scale >= 1.0
        {
            return Err(KitMapError::InvalidStaffMetrics(
                "倚音缩放比例必须在 (0.2, 1.0) 范围内".to_string(),
            ));
        }
        Ok(())
    }

    pub fn step_to_y_px(&self, step: i8) -> f64 {
        let half_space = self.staff_space_px * 0.5;
        f64::from(8 - step) * half_space
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PercussionKitSpec {
    pub kit_id: String,
    pub kit_name_zh: String,
    pub standard: KitStandard,
    pub version: String,
    pub velocity_policy: VelocityPolicy,
    pub metrics: StaffMetrics,
    entries_by_pitch: BTreeMap<u8, NoteMappingEntry>,
    pitch_by_instrument_id: BTreeMap<String, u8>,
}

impl PercussionKitSpec {
    pub fn new(
        kit_id: impl Into<String>,
        kit_name_zh: impl Into<String>,
        standard: KitStandard,
    ) -> KitResult<Self> {
        let id = kit_id.into();
        let name = kit_name_zh.into();
        if id.trim().is_empty() {
            return Err(KitMapError::EmptyKitId);
        }
        if name.trim().is_empty() {
            return Err(KitMapError::EmptyKitName);
        }
        Ok(Self {
            kit_id: id,
            kit_name_zh: name,
            standard,
            version: "1.0.0".to_string(),
            velocity_policy: VelocityPolicy::standard(),
            metrics: StaffMetrics::standard(),
            entries_by_pitch: BTreeMap::new(),
            pitch_by_instrument_id: BTreeMap::new(),
        })
    }

    pub fn with_version(mut self, version: impl Into<String>) -> Self {
        self.version = version.into();
        self
    }

    pub fn with_velocity_policy(mut self, policy: VelocityPolicy) -> Self {
        self.velocity_policy = policy;
        self
    }

    pub fn with_metrics(mut self, metrics: StaffMetrics) -> KitResult<Self> {
        metrics.validate()?;
        self.metrics = metrics;
        Ok(self)
    }

    pub fn insert_entry(&mut self, entry: NoteMappingEntry) -> KitResult<()> {
        entry.validate()?;
        if self.entries_by_pitch.contains_key(&entry.midi_pitch) {
            return Err(KitMapError::DuplicatePitchMapping(entry.midi_pitch));
        }
        if let Some(existing_pitch) = self.pitch_by_instrument_id.get(&entry.instrument_id) {
            return Err(KitMapError::ConflictingMapping {
                pitch: entry.midi_pitch,
                reason: format!(
                    "乐器标识 {} 已被音高 {existing_pitch} 占用",
                    entry.instrument_id
                ),
            });
        }
        self.pitch_by_instrument_id
            .insert(entry.instrument_id.clone(), entry.midi_pitch);
        self.entries_by_pitch.insert(entry.midi_pitch, entry);
        Ok(())
    }

    pub fn replace_entry(
        &mut self,
        entry: NoteMappingEntry,
    ) -> KitResult<Option<NoteMappingEntry>> {
        entry.validate()?;
        if let Some(existing_pitch) = self.pitch_by_instrument_id.get(&entry.instrument_id)
            && *existing_pitch != entry.midi_pitch
        {
            return Err(KitMapError::ConflictingMapping {
                pitch: entry.midi_pitch,
                reason: format!(
                    "乐器标识 {} 已被其他音高 {existing_pitch} 占用",
                    entry.instrument_id
                ),
            });
        }
        let previous = self
            .entries_by_pitch
            .insert(entry.midi_pitch, entry.clone());
        if let Some(prev) = &previous {
            self.pitch_by_instrument_id.remove(&prev.instrument_id);
        }
        self.pitch_by_instrument_id
            .insert(entry.instrument_id, entry.midi_pitch);
        Ok(previous)
    }

    pub fn remove_pitch(&mut self, pitch: u8) -> Option<NoteMappingEntry> {
        let removed = self.entries_by_pitch.remove(&pitch);
        if let Some(entry) = &removed {
            self.pitch_by_instrument_id.remove(&entry.instrument_id);
        }
        removed
    }

    pub fn entry_for_pitch(&self, pitch: u8) -> KitResult<&NoteMappingEntry> {
        if pitch > 127 {
            return Err(KitMapError::InvalidMidiPitch(pitch));
        }
        self.entries_by_pitch
            .get(&pitch)
            .ok_or(KitMapError::UnknownPitch(pitch))
    }

    pub fn entry_for_instrument(&self, instrument_id: &str) -> KitResult<&NoteMappingEntry> {
        let pitch = self
            .pitch_by_instrument_id
            .get(instrument_id)
            .ok_or_else(|| KitMapError::UnknownInstrument(instrument_id.to_string()))?;
        self.entry_for_pitch(*pitch)
    }

    pub fn len(&self) -> usize {
        self.entries_by_pitch.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries_by_pitch.is_empty()
    }

    pub fn pitches(&self) -> Vec<u8> {
        self.entries_by_pitch.keys().copied().collect()
    }

    pub fn entries(&self) -> impl Iterator<Item = &NoteMappingEntry> {
        self.entries_by_pitch.values()
    }

    pub fn entries_by_voice(&self, voice: PercussionVoice) -> Vec<&NoteMappingEntry> {
        self.entries_by_pitch
            .values()
            .filter(|entry| entry.voice == voice)
            .collect()
    }

    pub fn entries_by_family(&self, family: InstrumentFamily) -> Vec<&NoteMappingEntry> {
        self.entries_by_pitch
            .values()
            .filter(|entry| entry.family == family)
            .collect()
    }

    pub fn entries_on_step(&self, step: i8) -> Vec<&NoteMappingEntry> {
        self.entries_by_pitch
            .values()
            .filter(|entry| entry.staff_position.step == step)
            .collect()
    }

    pub fn detect_visual_collisions(&self) -> Vec<MappingCollision> {
        let mut buckets: BTreeMap<(i8, PercussionVoice, NoteheadShape), Vec<u8>> = BTreeMap::new();
        for entry in self.entries_by_pitch.values() {
            buckets
                .entry((entry.staff_position.step, entry.voice, entry.notehead))
                .or_default()
                .push(entry.midi_pitch);
        }
        let mut collisions = Vec::new();
        for ((step, voice, notehead), pitches) in buckets {
            if pitches.len() > 1 {
                collisions.push(MappingCollision {
                    staff_step: step,
                    voice,
                    notehead,
                    pitches,
                });
            }
        }
        collisions
    }

    pub fn coverage_report(&self) -> KitCoverageReport {
        let mut family_counts: BTreeMap<InstrumentFamily, usize> = BTreeMap::new();
        let mut notehead_counts: BTreeMap<NoteheadShape, usize> = BTreeMap::new();
        let mut hand_count = 0usize;
        let mut foot_count = 0usize;
        let mut min_step: Option<i8> = None;
        let mut max_step: Option<i8> = None;
        let mut ledger_entry_count = 0usize;

        for entry in self.entries_by_pitch.values() {
            *family_counts.entry(entry.family).or_insert(0) += 1;
            *notehead_counts.entry(entry.notehead).or_insert(0) += 1;
            match entry.voice {
                PercussionVoice::Hand => hand_count += 1,
                PercussionVoice::Foot => foot_count += 1,
            }
            let step = entry.staff_position.step;
            min_step = Some(min_step.map_or(step, |cur| cur.min(step)));
            max_step = Some(max_step.map_or(step, |cur| cur.max(step)));
            if !entry.staff_position.is_within_staff() {
                ledger_entry_count += 1;
            }
        }

        KitCoverageReport {
            total_entries: self.entries_by_pitch.len(),
            hand_voice_entries: hand_count,
            foot_voice_entries: foot_count,
            ledger_line_entries: ledger_entry_count,
            min_staff_step: min_step,
            max_staff_step: max_step,
            family_counts,
            notehead_counts,
            visual_collision_count: self.detect_visual_collisions().len(),
        }
    }

    pub fn export_canonical_table(&self, label: &str) -> KitResult<String> {
        if label.trim().is_empty() {
            return Err(KitMapError::EmptyExportLabel);
        }
        let mut lines = Vec::new();
        lines.push(format!(
            "套鼓规范={label} | 标识={} | 名称={} | 标准={} | 版本={} | 条目数={}",
            self.kit_id,
            self.kit_name_zh,
            self.standard.display_zh(),
            self.version,
            self.entries_by_pitch.len()
        ));
        lines.push("MIDI | 乐器标识 | 名称 | 谱位 | 声部 | 符干 | 符头 | 包围 | 技法".to_string());
        for entry in self.entries_by_pitch.values() {
            let techs: Vec<&str> = entry
                .default_techniques
                .iter()
                .map(|t| t.symbol_mark())
                .filter(|s| !s.is_empty())
                .collect();
            let tech_text = if techs.is_empty() {
                "-".to_string()
            } else {
                techs.join(",")
            };
            lines.push(format!(
                "{:>3} | {} | {} | {} ({}) | {} | {} | {} | {} | {}",
                entry.midi_pitch,
                entry.instrument_id,
                entry.instrument_name_zh,
                entry.staff_position.display_step_zh(),
                entry.staff_position.display_pitch_proxy(),
                entry.voice.display_zh(),
                entry.stem_direction.display_zh(),
                entry.notehead.display_zh(),
                entry.enclosure.as_str(),
                tech_text
            ));
        }
        Ok(lines.join("\n"))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MappingCollision {
    pub staff_step: i8,
    pub voice: PercussionVoice,
    pub notehead: NoteheadShape,
    pub pitches: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KitCoverageReport {
    pub total_entries: usize,
    pub hand_voice_entries: usize,
    pub foot_voice_entries: usize,
    pub ledger_line_entries: usize,
    pub min_staff_step: Option<i8>,
    pub max_staff_step: Option<i8>,
    pub family_counts: BTreeMap<InstrumentFamily, usize>,
    pub notehead_counts: BTreeMap<NoteheadShape, usize>,
    pub visual_collision_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PercussionEvent {
    pub tick: u64,
    pub duration_ticks: u64,
    pub midi_pitch: u8,
    pub velocity: u8,
    pub explicit_techniques: Vec<PlayingTechnique>,
    pub sticking: Option<StickingMark>,
    pub is_grace_note: bool,
}

impl PercussionEvent {
    pub fn new(tick: u64, duration_ticks: u64, midi_pitch: u8, velocity: u8) -> KitResult<Self> {
        if duration_ticks == 0 {
            return Err(KitMapError::InvalidDuration(duration_ticks));
        }
        if midi_pitch > 127 {
            return Err(KitMapError::InvalidMidiPitch(midi_pitch));
        }
        if velocity == 0 || velocity > 127 {
            return Err(KitMapError::InvalidVelocity(velocity));
        }
        Ok(Self {
            tick,
            duration_ticks,
            midi_pitch,
            velocity,
            explicit_techniques: Vec::new(),
            sticking: None,
            is_grace_note: false,
        })
    }

    pub fn with_technique(mut self, technique: PlayingTechnique) -> Self {
        if !self.explicit_techniques.contains(&technique) {
            self.explicit_techniques.push(technique);
        }
        self
    }

    pub fn with_sticking(mut self, sticking: StickingMark) -> Self {
        self.sticking = Some(sticking);
        self
    }

    pub fn as_grace_note(mut self) -> Self {
        self.is_grace_note = true;
        self
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AnnotationPlacement {
    pub technique: PlayingTechnique,
    pub text: String,
    pub is_above: bool,
    pub y_offset_px: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RenderedNotehead {
    pub tick: u64,
    pub duration_ticks: u64,
    pub midi_pitch: u8,
    pub instrument_id: String,
    pub short_label: String,
    pub voice: PercussionVoice,
    pub stem_direction: StemDirection,
    pub staff_step: i8,
    pub y_px: f64,
    pub x_shift_spaces: f64,
    pub shape: NoteheadShape,
    pub enclosure: EnclosureStyle,
    pub smufl_glyph: &'static str,
    pub musicxml_notehead: &'static str,
    pub scale: f64,
    pub ledger_line_steps: Vec<i8>,
    pub techniques: Vec<PlayingTechnique>,
    pub annotations: Vec<AnnotationPlacement>,
    pub sticking: Option<StickingMark>,
    pub is_grace_note: bool,
    pub allow_beam: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VoiceChordLayout {
    pub tick: u64,
    pub voice: PercussionVoice,
    pub stem_direction: StemDirection,
    pub stem_anchor_step: i8,
    pub stem_tip_step: i8,
    pub stem_start_y_px: f64,
    pub stem_end_y_px: f64,
    pub stem_length_spaces: f64,
    pub beamable: bool,
    pub notes: Vec<RenderedNotehead>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeamGroup {
    pub voice: PercussionVoice,
    pub beat_index: u64,
    pub start_tick: u64,
    pub end_tick: u64,
    pub chord_ticks: Vec<u64>,
    pub slope_px: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MeasureTimeSignature {
    pub numerator: u8,
    pub denominator: u8,
    pub ticks_per_quarter: u32,
}

impl MeasureTimeSignature {
    pub fn new(numerator: u8, denominator: u8, ticks_per_quarter: u32) -> KitResult<Self> {
        let valid_denom = matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if numerator == 0 || !valid_denom {
            return Err(KitMapError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        if ticks_per_quarter == 0 {
            return Err(KitMapError::InvalidTicksPerQuarter(ticks_per_quarter));
        }
        Ok(Self {
            numerator,
            denominator,
            ticks_per_quarter,
        })
    }

    pub fn four_four(ticks_per_quarter: u32) -> KitResult<Self> {
        Self::new(4, 4, ticks_per_quarter)
    }

    pub fn beat_ticks(&self) -> u64 {
        let tpq = u64::from(self.ticks_per_quarter);
        match self.denominator {
            1 => tpq * 4,
            2 => tpq * 2,
            4 => tpq,
            8 => (tpq / 2).max(1),
            16 => (tpq / 4).max(1),
            32 => (tpq / 8).max(1),
            _ => tpq,
        }
    }

    pub fn measure_ticks(&self) -> u64 {
        self.beat_ticks() * u64::from(self.numerator)
    }

    pub fn is_open_notehead_duration(&self, duration_ticks: u64) -> bool {
        duration_ticks >= u64::from(self.ticks_per_quarter) * 2
    }

    pub fn is_beamable_duration(&self, duration_ticks: u64) -> bool {
        duration_ticks < u64::from(self.ticks_per_quarter)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EngravedMeasurePlan {
    pub bar_index: usize,
    pub time_signature: MeasureTimeSignature,
    pub chords: Vec<VoiceChordLayout>,
    pub beam_groups: Vec<BeamGroup>,
    pub total_events: usize,
    pub ghost_count: usize,
    pub accent_count: usize,
    pub choke_pairs: Vec<(u64, u8, u8)>,
    pub ledger_note_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationEntry {
    pub source_pitch: u8,
    pub target_pitch: Option<u8>,
    pub source_instrument: String,
    pub target_instrument: Option<String>,
    pub exact_match: bool,
    pub fallback_reason_zh: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KitMigrationPlan {
    pub source_kit_id: String,
    pub target_kit_id: String,
    pub exact_matches: usize,
    pub family_fallbacks: usize,
    pub unmapped_count: usize,
    pub entries: Vec<MigrationEntry>,
}

pub fn build_migration_plan(
    source: &PercussionKitSpec,
    target: &PercussionKitSpec,
) -> KitResult<KitMigrationPlan> {
    if source.is_empty() || target.is_empty() {
        return Err(KitMapError::IncompatibleMigration {
            source: source.kit_id.clone(),
            target: target.kit_id.clone(),
        });
    }

    let mut entries = Vec::new();
    let mut exact_matches = 0usize;
    let mut family_fallbacks = 0usize;
    let mut unmapped_count = 0usize;

    for src in source.entries() {
        if let Ok(tgt) = target.entry_for_instrument(&src.instrument_id) {
            exact_matches += 1;
            entries.push(MigrationEntry {
                source_pitch: src.midi_pitch,
                target_pitch: Some(tgt.midi_pitch),
                source_instrument: src.instrument_id.clone(),
                target_instrument: Some(tgt.instrument_id.clone()),
                exact_match: true,
                fallback_reason_zh: None,
            });
            continue;
        }
        let candidates = target.entries_by_family(src.family);
        if let Some(best) = candidates
            .iter()
            .min_by_key(|cand| (cand.staff_position.step - src.staff_position.step).abs())
        {
            family_fallbacks += 1;
            entries.push(MigrationEntry {
                source_pitch: src.midi_pitch,
                target_pitch: Some(best.midi_pitch),
                source_instrument: src.instrument_id.clone(),
                target_instrument: Some(best.instrument_id.clone()),
                exact_match: false,
                fallback_reason_zh: Some(format!(
                    "按同类乐器族 {} 就近映射到 {}",
                    src.family.display_zh(),
                    best.instrument_name_zh
                )),
            });
        } else {
            unmapped_count += 1;
            entries.push(MigrationEntry {
                source_pitch: src.midi_pitch,
                target_pitch: None,
                source_instrument: src.instrument_id.clone(),
                target_instrument: None,
                exact_match: false,
                fallback_reason_zh: Some("目标套鼓中无匹配乐器或同类乐器族".to_string()),
            });
        }
    }

    Ok(KitMigrationPlan {
        source_kit_id: source.kit_id.clone(),
        target_kit_id: target.kit_id.clone(),
        exact_matches,
        family_fallbacks,
        unmapped_count,
        entries,
    })
}

pub fn build_annotation_stack(
    notes: &[RenderedNotehead],
    metrics: &StaffMetrics,
    stem_direction: StemDirection,
) -> Vec<AnnotationPlacement> {
    let mut seen: BTreeSet<PlayingTechnique> = BTreeSet::new();
    for note in notes {
        for tech in &note.techniques {
            if !tech.symbol_mark().is_empty() && *tech != PlayingTechnique::GhostNote {
                seen.insert(*tech);
            }
        }
    }
    let mut ordered: Vec<PlayingTechnique> = seen.into_iter().collect();
    ordered.sort_by_key(|tech| tech.priority_rank());

    let mut placements = Vec::new();
    let mut above_tier = 0usize;
    let mut below_tier = 0usize;

    for tech in ordered {
        let is_above = tech.is_above_staff_preferred() || stem_direction == StemDirection::Up;
        let base_y = if is_above {
            let tier = above_tier;
            above_tier += 1;
            metrics.step_to_y_px(10)
                - f64::from(tier as u32) * metrics.annotation_step_spaces * metrics.staff_space_px
        } else {
            let tier = below_tier;
            below_tier += 1;
            metrics.step_to_y_px(-2)
                + f64::from(tier as u32) * metrics.annotation_step_spaces * metrics.staff_space_px
        };
        placements.push(AnnotationPlacement {
            technique: tech,
            text: tech.symbol_mark().to_string(),
            is_above,
            y_offset_px: base_y,
        });
    }
    placements
}

fn resolve_simultaneous_head_shifts(notes: &mut [RenderedNotehead], metrics: &StaffMetrics) {
    notes.sort_by_key(|n| (n.staff_step, n.midi_pitch));
    for idx in 1..notes.len() {
        let prev_step = notes[idx - 1].staff_step;
        let prev_shift = notes[idx - 1].x_shift_spaces;
        let cur_step = notes[idx].staff_step;
        if (cur_step - prev_step).abs() <= 1 && prev_shift == 0.0 {
            notes[idx].x_shift_spaces = metrics.min_simultaneous_head_shift_spaces;
        }
    }
}

fn compute_stem_geometry(
    notes: &[RenderedNotehead],
    direction: StemDirection,
    metrics: &StaffMetrics,
) -> (i8, i8, f64, f64, f64) {
    let min_step = match notes.iter().map(|n| n.staff_step).min() {
        Some(step) => step,
        None => 4,
    };
    let max_step = match notes.iter().map(|n| n.staff_step).max() {
        Some(step) => step,
        None => 4,
    };
    let (anchor_step, extreme_step) = match direction {
        StemDirection::Up => (min_step, max_step),
        StemDirection::Down => (max_step, min_step),
    };
    let span_spaces = f64::from((max_step - min_step).unsigned_abs()) * 0.5;
    let base_len = (metrics.default_stem_length_spaces + span_spaces * 0.5)
        .max(metrics.min_stem_length_spaces);
    let tip_step = match direction {
        StemDirection::Up => {
            let candidate = extreme_step + (base_len * 2.0).round() as i8;
            candidate.max(4 + 6)
        }
        StemDirection::Down => {
            let candidate = extreme_step - (base_len * 2.0).round() as i8;
            candidate.min(4 - 6)
        }
    };
    let start_y = metrics.step_to_y_px(anchor_step);
    let end_y = metrics.step_to_y_px(tip_step);
    let actual_len_spaces = (end_y - start_y).abs() / metrics.staff_space_px;
    (anchor_step, tip_step, start_y, end_y, actual_len_spaces)
}

fn build_beam_groups(
    chords: &[VoiceChordLayout],
    time_sig: &MeasureTimeSignature,
    subdivision_per_beat: u32,
) -> KitResult<Vec<BeamGroup>> {
    if subdivision_per_beat == 0 || subdivision_per_beat > 16 {
        return Err(KitMapError::InvalidBeamSubdivision(subdivision_per_beat));
    }
    let beat_ticks = time_sig.beat_ticks().max(1);
    let mut buckets: BTreeMap<(PercussionVoice, u64), Vec<&VoiceChordLayout>> = BTreeMap::new();
    for chord in chords {
        if !chord.beamable {
            continue;
        }
        let beat_index = chord.tick / beat_ticks;
        buckets
            .entry((chord.voice, beat_index))
            .or_default()
            .push(chord);
    }

    let mut groups = Vec::new();
    for ((voice, beat_index), group_chords) in buckets {
        if group_chords.len() < 2 {
            continue;
        }
        let first = group_chords[0];
        let last = group_chords[group_chords.len() - 1];
        let raw_slope = last.stem_end_y_px - first.stem_end_y_px;
        let clamped_slope = raw_slope.clamp(-12.0, 12.0);
        groups.push(BeamGroup {
            voice,
            beat_index,
            start_tick: first.tick,
            end_tick: last.tick,
            chord_ticks: group_chords.iter().map(|c| c.tick).collect(),
            slope_px: clamped_slope,
        });
    }
    Ok(groups)
}

pub fn plan_measure_layout(
    kit: &PercussionKitSpec,
    bar_index: usize,
    time_signature: &MeasureTimeSignature,
    events: &[PercussionEvent],
) -> KitResult<EngravedMeasurePlan> {
    if events.is_empty() {
        return Err(KitMapError::EmptySequence);
    }
    kit.metrics.validate()?;

    let mut previous_tick = 0u64;
    for (idx, event) in events.iter().enumerate() {
        if idx > 0 && event.tick < previous_tick {
            return Err(KitMapError::InvalidTickOrder {
                previous: previous_tick,
                current: event.tick,
            });
        }
        previous_tick = event.tick;
    }

    let mut grouped: BTreeMap<(u64, PercussionVoice), Vec<RenderedNotehead>> = BTreeMap::new();
    let mut ghost_count = 0usize;
    let mut accent_count = 0usize;
    let mut ledger_note_count = 0usize;
    let mut last_open_hat_by_choke: BTreeMap<u8, (u64, u8)> = BTreeMap::new();
    let mut choke_pairs = Vec::new();

    for event in events {
        let entry = kit.entry_for_pitch(event.midi_pitch)?;
        let is_open_duration = time_signature.is_open_notehead_duration(event.duration_ticks);

        let mut merged_techniques = entry.default_techniques.clone();
        for derived in kit.velocity_policy.classify_velocity(event.velocity, entry) {
            if !merged_techniques.contains(&derived) {
                merged_techniques.push(derived);
            }
        }
        for explicit in &event.explicit_techniques {
            if !merged_techniques.contains(explicit) {
                merged_techniques.push(*explicit);
            }
        }
        if merged_techniques.contains(&PlayingTechnique::GhostNote) {
            ghost_count += 1;
        }
        if merged_techniques.contains(&PlayingTechnique::Accent)
            || merged_techniques.contains(&PlayingTechnique::Marcato)
        {
            accent_count += 1;
        }

        if let Some(target_pitch) = entry.choke_target_pitch {
            last_open_hat_by_choke.insert(target_pitch, (event.tick, event.midi_pitch));
        } else if let Some((open_tick, open_pitch)) =
            last_open_hat_by_choke.remove(&event.midi_pitch)
            && event.tick > open_tick
        {
            choke_pairs.push((event.tick, open_pitch, event.midi_pitch));
        }

        let (shape, enclosure) = entry.effective_notehead(is_open_duration, &merged_techniques);
        let ledger_line_steps = entry.staff_position.ledger_line_steps();
        if !ledger_line_steps.is_empty() {
            ledger_note_count += 1;
        }
        let scale = if event.is_grace_note {
            kit.metrics.grace_note_scale
        } else {
            1.0
        };
        let rendered = RenderedNotehead {
            tick: event.tick,
            duration_ticks: event.duration_ticks,
            midi_pitch: event.midi_pitch,
            instrument_id: entry.instrument_id.clone(),
            short_label: entry.short_label.clone(),
            voice: entry.voice,
            stem_direction: entry.stem_direction,
            staff_step: entry.staff_position.step,
            y_px: kit.metrics.step_to_y_px(entry.staff_position.step),
            x_shift_spaces: 0.0,
            shape,
            enclosure,
            smufl_glyph: shape.smufl_glyph_name(),
            musicxml_notehead: shape.musicxml_value(),
            scale,
            ledger_line_steps,
            techniques: merged_techniques,
            annotations: Vec::new(),
            sticking: event.sticking,
            is_grace_note: event.is_grace_note,
            allow_beam: entry.allow_beam
                && !event.is_grace_note
                && time_signature.is_beamable_duration(event.duration_ticks),
        };
        grouped
            .entry((event.tick, entry.voice))
            .or_default()
            .push(rendered);
    }

    let mut chords = Vec::new();
    for ((tick, voice), mut notes) in grouped {
        resolve_simultaneous_head_shifts(&mut notes, &kit.metrics);
        let direction = voice.default_stem_direction();
        let stack = build_annotation_stack(&notes, &kit.metrics, direction);
        if let Some(target_note) = match direction {
            StemDirection::Up => notes.last_mut(),
            StemDirection::Down => notes.first_mut(),
        } {
            target_note.annotations = stack;
        }
        let (anchor_step, tip_step, start_y, end_y, actual_len) =
            compute_stem_geometry(&notes, direction, &kit.metrics);
        let beamable = notes.iter().any(|n| n.allow_beam);
        chords.push(VoiceChordLayout {
            tick,
            voice,
            stem_direction: direction,
            stem_anchor_step: anchor_step,
            stem_tip_step: tip_step,
            stem_start_y_px: start_y,
            stem_end_y_px: end_y,
            stem_length_spaces: actual_len,
            beamable,
            notes,
        });
    }

    let beam_groups = build_beam_groups(&chords, time_signature, 4)?;
    Ok(EngravedMeasurePlan {
        bar_index,
        time_signature: time_signature.clone(),
        chords,
        beam_groups,
        total_events: events.len(),
        ghost_count,
        accent_count,
        choke_pairs,
        ledger_note_count,
    })
}

fn make_entry(
    midi_pitch: u8,
    instrument_id: &str,
    instrument_name_zh: &str,
    short_label: &str,
    family: InstrumentFamily,
    step: i8,
    notehead: NoteheadShape,
    enclosure: EnclosureStyle,
    voice: PercussionVoice,
    default_techniques: Vec<PlayingTechnique>,
    allow_beam: bool,
    ghost_capable: bool,
    accent_capable: bool,
    choke_target_pitch: Option<u8>,
    display_order: u16,
) -> KitResult<NoteMappingEntry> {
    let entry = NoteMappingEntry {
        midi_pitch,
        instrument_id: instrument_id.to_string(),
        instrument_name_zh: instrument_name_zh.to_string(),
        short_label: short_label.to_string(),
        family,
        staff_position: StaffPosition::new(step)?,
        notehead,
        enclosure,
        voice,
        stem_direction: voice.default_stem_direction(),
        default_techniques,
        allow_beam,
        ghost_capable,
        accent_capable,
        choke_target_pitch,
        display_order,
    };
    entry.validate()?;
    Ok(entry)
}

pub fn build_gm_standard_kit() -> KitResult<PercussionKitSpec> {
    let mut kit = PercussionKitSpec::new(
        "gm-standard-5line",
        "GM 标准五线谱套鼓映射规范",
        KitStandard::GmLevel1,
    )?;

    let entries = vec![
        make_entry(
            35,
            "kick-acoustic",
            "原声底鼓",
            "BD2",
            InstrumentFamily::Kick,
            1,
            NoteheadShape::NormalFilled,
            EnclosureStyle::None,
            PercussionVoice::Foot,
            vec![],
            true,
            false,
            true,
            None,
            10,
        )?,
        make_entry(
            36,
            "kick-bass",
            "底鼓 1",
            "BD",
            InstrumentFamily::Kick,
            1,
            NoteheadShape::NormalFilled,
            EnclosureStyle::None,
            PercussionVoice::Foot,
            vec![],
            true,
            false,
            true,
            None,
            20,
        )?,
        make_entry(
            37,
            "snare-side-stick",
            "军鼓敲鼓边",
            "SS",
            InstrumentFamily::Snare,
            5,
            NoteheadShape::SquareFilled,
            EnclosureStyle::None,
            PercussionVoice::Hand,
            vec![PlayingTechnique::CrossStick],
            true,
            true,
            true,
            None,
            30,
        )?,
        make_entry(
            38,
            "snare-acoustic",
            "军鼓",
            "SD",
            InstrumentFamily::Snare,
            5,
            NoteheadShape::NormalFilled,
            EnclosureStyle::None,
            PercussionVoice::Hand,
            vec![],
            true,
            true,
            true,
            None,
            40,
        )?,
        make_entry(
            39,
            "hand-clap",
            "拍手",
            "CLP",
            InstrumentFamily::HandPercussion,
            5,
            NoteheadShape::Cross,
            EnclosureStyle::None,
            PercussionVoice::Hand,
            vec![],
            true,
            false,
            true,
            None,
            50,
        )?,
        make_entry(
            40,
            "snare-electric",
            "电子军鼓/边击",
            "SD2",
            InstrumentFamily::Snare,
            5,
            NoteheadShape::NormalFilled,
            EnclosureStyle::None,
            PercussionVoice::Hand,
            vec![PlayingTechnique::RimShot],
            true,
            true,
            true,
            None,
            60,
        )?,
        make_entry(
            41,
            "tom-low-floor",
            "低落地通鼓",
            "FT2",
            InstrumentFamily::Tom,
            2,
            NoteheadShape::NormalFilled,
            EnclosureStyle::None,
            PercussionVoice::Hand,
            vec![],
            true,
            true,
            true,
            None,
            70,
        )?,
        make_entry(
            42,
            "hihat-closed",
            "闭踩镲",
            "HHc",
            InstrumentFamily::HiHat,
            9,
            NoteheadShape::Cross,
            EnclosureStyle::None,
            PercussionVoice::Hand,
            vec![PlayingTechnique::ClosedHiHat],
            true,
            true,
            true,
            None,
            80,
        )?,
        make_entry(
            43,
            "tom-high-floor",
            "高落地通鼓",
            "FT1",
            InstrumentFamily::Tom,
            3,
            NoteheadShape::NormalFilled,
            EnclosureStyle::None,
            PercussionVoice::Hand,
            vec![],
            true,
            true,
            true,
            None,
            90,
        )?,
        make_entry(
            44,
            "hihat-pedal",
            "踏板踩镲",
            "HHp",
            InstrumentFamily::HiHat,
            -1,
            NoteheadShape::Cross,
            EnclosureStyle::None,
            PercussionVoice::Foot,
            vec![PlayingTechnique::PedalChick],
            true,
            false,
            true,
            None,
            100,
        )?,
        make_entry(
            45,
            "tom-low",
            "低通鼓",
            "T3",
            InstrumentFamily::Tom,
            4,
            NoteheadShape::NormalFilled,
            EnclosureStyle::None,
            PercussionVoice::Hand,
            vec![],
            true,
            true,
            true,
            None,
            110,
        )?,
        make_entry(
            46,
            "hihat-open",
            "开踩镲",
            "HHo",
            InstrumentFamily::HiHat,
            9,
            NoteheadShape::CircledCross,
            EnclosureStyle::Circle,
            PercussionVoice::Hand,
            vec![PlayingTechnique::OpenHiHat],
            true,
            false,
            true,
            Some(42),
            120,
        )?,
        make_entry(
            47,
            "tom-low-mid",
            "中低通鼓",
            "T2",
            InstrumentFamily::Tom,
            6,
            NoteheadShape::NormalFilled,
            EnclosureStyle::None,
            PercussionVoice::Hand,
            vec![],
            true,
            true,
            true,
            None,
            130,
        )?,
        make_entry(
            48,
            "tom-hi-mid",
            "中高通鼓",
            "T1",
            InstrumentFamily::Tom,
            7,
            NoteheadShape::NormalFilled,
            EnclosureStyle::None,
            PercussionVoice::Hand,
            vec![],
            true,
            true,
            true,
            None,
            140,
        )?,
        make_entry(
            49,
            "crash-1",
            "吊镲 1",
            "CR1",
            InstrumentFamily::CrashCymbal,
            10,
            NoteheadShape::LargeCross,
            EnclosureStyle::None,
            PercussionVoice::Hand,
            vec![],
            true,
            false,
            true,
            None,
            150,
        )?,
        make_entry(
            50,
            "tom-high",
            "高通鼓",
            "T0",
            InstrumentFamily::Tom,
            8,
            NoteheadShape::NormalFilled,
            EnclosureStyle::None,
            PercussionVoice::Hand,
            vec![],
            true,
            true,
            true,
            None,
            160,
        )?,
        make_entry(
            51,
            "ride-1",
            "叮叮镲 1",
            "RD1",
            InstrumentFamily::RideCymbal,
            8,
            NoteheadShape::Cross,
            EnclosureStyle::None,
            PercussionVoice::Hand,
            vec![PlayingTechnique::RideBow],
            true,
            true,
            true,
            None,
            170,
        )?,
        make_entry(
            52,
            "china-cymbal",
            "中国镲",
            "CHN",
            InstrumentFamily::EffectCymbal,
            11,
            NoteheadShape::LargeCross,
            EnclosureStyle::None,
            PercussionVoice::Hand,
            vec![],
            true,
            false,
            true,
            None,
            180,
        )?,
        make_entry(
            53,
            "ride-bell",
            "叮叮镲帽",
            "RDB",
            InstrumentFamily::RideCymbal,
            8,
            NoteheadShape::DiamondFilled,
            EnclosureStyle::None,
            PercussionVoice::Hand,
            vec![PlayingTechnique::RideBell],
            true,
            false,
            true,
            None,
            190,
        )?,
        make_entry(
            54,
            "tambourine",
            "铃鼓",
            "TMB",
            InstrumentFamily::Auxiliary,
            10,
            NoteheadShape::TriangleFilled,
            EnclosureStyle::None,
            PercussionVoice::Hand,
            vec![],
            true,
            false,
            true,
            None,
            200,
        )?,
        make_entry(
            55,
            "splash-cymbal",
            "水花镲",
            "SPL",
            InstrumentFamily::EffectCymbal,
            12,
            NoteheadShape::Cross,
            EnclosureStyle::None,
            PercussionVoice::Hand,
            vec![],
            true,
            false,
            true,
            None,
            210,
        )?,
        make_entry(
            56,
            "cowbell",
            "牛铃",
            "CB",
            InstrumentFamily::Auxiliary,
            7,
            NoteheadShape::TriangleFilled,
            EnclosureStyle::None,
            PercussionVoice::Hand,
            vec![],
            true,
            false,
            true,
            None,
            220,
        )?,
        make_entry(
            57,
            "crash-2",
            "吊镲 2",
            "CR2",
            InstrumentFamily::CrashCymbal,
            11,
            NoteheadShape::LargeCross,
            EnclosureStyle::None,
            PercussionVoice::Hand,
            vec![],
            true,
            false,
            true,
            None,
            230,
        )?,
        make_entry(
            59,
            "ride-2",
            "叮叮镲 2",
            "RD2",
            InstrumentFamily::RideCymbal,
            8,
            NoteheadShape::Cross,
            EnclosureStyle::None,
            PercussionVoice::Hand,
            vec![PlayingTechnique::RideEdge],
            true,
            false,
            true,
            None,
            240,
        )?,
        make_entry(
            60,
            "bongo-high",
            "高音邦戈鼓",
            "BGH",
            InstrumentFamily::HandPercussion,
            6,
            NoteheadShape::NormalFilled,
            EnclosureStyle::None,
            PercussionVoice::Hand,
            vec![],
            true,
            true,
            true,
            None,
            250,
        )?,
        make_entry(
            61,
            "bongo-low",
            "低音邦戈鼓",
            "BGL",
            InstrumentFamily::HandPercussion,
            4,
            NoteheadShape::NormalFilled,
            EnclosureStyle::None,
            PercussionVoice::Hand,
            vec![],
            true,
            true,
            true,
            None,
            260,
        )?,
        make_entry(
            62,
            "conga-mute-hi",
            "闷音高康加",
            "CGM",
            InstrumentFamily::HandPercussion,
            5,
            NoteheadShape::MutedBracketed,
            EnclosureStyle::SquareBrackets,
            PercussionVoice::Hand,
            vec![PlayingTechnique::MuteHand],
            true,
            false,
            true,
            None,
            270,
        )?,
        make_entry(
            63,
            "conga-open-hi",
            "开音高康加",
            "CGH",
            InstrumentFamily::HandPercussion,
            5,
            NoteheadShape::NormalFilled,
            EnclosureStyle::None,
            PercussionVoice::Hand,
            vec![],
            true,
            true,
            true,
            None,
            280,
        )?,
        make_entry(
            64,
            "conga-low",
            "低音康加",
            "CGL",
            InstrumentFamily::HandPercussion,
            3,
            NoteheadShape::NormalFilled,
            EnclosureStyle::None,
            PercussionVoice::Hand,
            vec![],
            true,
            true,
            true,
            None,
            290,
        )?,
        make_entry(
            75,
            "claves",
            "响棒",
            "CLV",
            InstrumentFamily::Auxiliary,
            9,
            NoteheadShape::SquareFilled,
            EnclosureStyle::None,
            PercussionVoice::Hand,
            vec![],
            true,
            false,
            true,
            None,
            300,
        )?,
        make_entry(
            80,
            "triangle-mute",
            "闷音三角铁",
            "TRM",
            InstrumentFamily::Auxiliary,
            12,
            NoteheadShape::Plus,
            EnclosureStyle::None,
            PercussionVoice::Hand,
            vec![PlayingTechnique::MuteHand],
            true,
            false,
            true,
            None,
            310,
        )?,
        make_entry(
            81,
            "triangle-open",
            "开音三角铁",
            "TRO",
            InstrumentFamily::Auxiliary,
            12,
            NoteheadShape::TriangleOpen,
            EnclosureStyle::None,
            PercussionVoice::Hand,
            vec![PlayingTechnique::OpenHiHat],
            true,
            false,
            true,
            Some(80),
            320,
        )?,
    ];

    for entry in entries {
        kit.insert_entry(entry)?;
    }
    Ok(kit)
}

pub fn build_jazz_acoustic_kit() -> KitResult<PercussionKitSpec> {
    let mut kit = PercussionKitSpec::new(
        "jazz-acoustic-5line",
        "原声爵士五线谱套鼓映射规范",
        KitStandard::JazzAcoustic,
    )?
    .with_velocity_policy(VelocityPolicy::new(50, 102, 118)?);

    let entries = vec![
        make_entry(
            36,
            "kick-feathered",
            "轻踩底鼓",
            "BD",
            InstrumentFamily::Kick,
            1,
            NoteheadShape::NormalFilled,
            EnclosureStyle::None,
            PercussionVoice::Foot,
            vec![],
            true,
            true,
            true,
            None,
            10,
        )?,
        make_entry(
            37,
            "snare-cross-stick",
            "爵士敲鼓边",
            "XS",
            InstrumentFamily::Snare,
            5,
            NoteheadShape::SquareFilled,
            EnclosureStyle::None,
            PercussionVoice::Hand,
            vec![PlayingTechnique::CrossStick],
            true,
            true,
            true,
            None,
            20,
        )?,
        make_entry(
            38,
            "snare-brush-tap",
            "鼓刷点奏军鼓",
            "SBT",
            InstrumentFamily::Snare,
            5,
            NoteheadShape::NormalFilled,
            EnclosureStyle::None,
            PercussionVoice::Hand,
            vec![PlayingTechnique::BrushTap],
            true,
            true,
            true,
            None,
            30,
        )?,
        make_entry(
            40,
            "snare-brush-sweep",
            "鼓刷扫奏军鼓",
            "SBS",
            InstrumentFamily::Snare,
            5,
            NoteheadShape::Slash,
            EnclosureStyle::None,
            PercussionVoice::Hand,
            vec![PlayingTechnique::BrushSweep],
            true,
            true,
            true,
            None,
            40,
        )?,
        make_entry(
            42,
            "hihat-closed",
            "闭踩镲",
            "HHc",
            InstrumentFamily::HiHat,
            9,
            NoteheadShape::Cross,
            EnclosureStyle::None,
            PercussionVoice::Hand,
            vec![PlayingTechnique::ClosedHiHat],
            true,
            true,
            true,
            None,
            50,
        )?,
        make_entry(
            43,
            "tom-floor",
            "爵士落地通鼓",
            "FT",
            InstrumentFamily::Tom,
            3,
            NoteheadShape::NormalFilled,
            EnclosureStyle::None,
            PercussionVoice::Hand,
            vec![],
            true,
            true,
            true,
            None,
            60,
        )?,
        make_entry(
            44,
            "hihat-pedal",
            "脚踩二四拍踩镲",
            "HHp",
            InstrumentFamily::HiHat,
            -1,
            NoteheadShape::Cross,
            EnclosureStyle::None,
            PercussionVoice::Foot,
            vec![PlayingTechnique::PedalChick],
            true,
            false,
            true,
            None,
            70,
        )?,
        make_entry(
            46,
            "hihat-open",
            "半开/开踩镲",
            "HHo",
            InstrumentFamily::HiHat,
            9,
            NoteheadShape::CircledCross,
            EnclosureStyle::Circle,
            PercussionVoice::Hand,
            vec![PlayingTechnique::HalfOpenHiHat],
            true,
            false,
            true,
            Some(42),
            80,
        )?,
        make_entry(
            48,
            "tom-rack",
            "爵士架通鼓",
            "RT",
            InstrumentFamily::Tom,
            7,
            NoteheadShape::NormalFilled,
            EnclosureStyle::None,
            PercussionVoice::Hand,
            vec![],
            true,
            true,
            true,
            None,
            90,
        )?,
        make_entry(
            51,
            "ride-swing",
            "摇摆叮叮镲",
            "RD",
            InstrumentFamily::RideCymbal,
            8,
            NoteheadShape::Cross,
            EnclosureStyle::None,
            PercussionVoice::Hand,
            vec![PlayingTechnique::RideBow],
            true,
            true,
            true,
            None,
            100,
        )?,
        make_entry(
            53,
            "ride-bell",
            "叮叮镲帽",
            "RDB",
            InstrumentFamily::RideCymbal,
            8,
            NoteheadShape::DiamondFilled,
            EnclosureStyle::None,
            PercussionVoice::Hand,
            vec![PlayingTechnique::RideBell],
            true,
            false,
            true,
            None,
            110,
        )?,
        make_entry(
            49,
            "crash-sizzle",
            "沙锤吊镲",
            "CR",
            InstrumentFamily::CrashCymbal,
            10,
            NoteheadShape::LargeCross,
            EnclosureStyle::None,
            PercussionVoice::Hand,
            vec![],
            true,
            false,
            true,
            None,
            120,
        )?,
    ];

    for entry in entries {
        kit.insert_entry(entry)?;
    }
    Ok(kit)
}

pub fn build_electronic_classic_kit() -> KitResult<PercussionKitSpec> {
    let mut kit = PercussionKitSpec::new(
        "electronic-classic-5line",
        "经典电子鼓机五线谱映射规范",
        KitStandard::ElectronicClassic,
    )?;

    let entries = vec![
        make_entry(
            36,
            "kick-808",
            "808 低频底鼓",
            "K808",
            InstrumentFamily::Kick,
            1,
            NoteheadShape::NormalFilled,
            EnclosureStyle::None,
            PercussionVoice::Foot,
            vec![],
            true,
            false,
            true,
            None,
            10,
        )?,
        make_entry(
            37,
            "rimshot-808",
            "808 边击",
            "RM",
            InstrumentFamily::Snare,
            5,
            NoteheadShape::SquareFilled,
            EnclosureStyle::None,
            PercussionVoice::Hand,
            vec![PlayingTechnique::RimShot],
            true,
            false,
            true,
            None,
            20,
        )?,
        make_entry(
            38,
            "snare-808",
            "808 军鼓",
            "SD",
            InstrumentFamily::Snare,
            5,
            NoteheadShape::NormalFilled,
            EnclosureStyle::None,
            PercussionVoice::Hand,
            vec![],
            true,
            true,
            true,
            None,
            30,
        )?,
        make_entry(
            39,
            "clap-808",
            "808 拍手",
            "CLP",
            InstrumentFamily::HandPercussion,
            6,
            NoteheadShape::DiamondFilled,
            EnclosureStyle::None,
            PercussionVoice::Hand,
            vec![],
            true,
            false,
            true,
            None,
            40,
        )?,
        make_entry(
            42,
            "hihat-closed-808",
            "808 闭踩镲",
            "CH",
            InstrumentFamily::HiHat,
            9,
            NoteheadShape::Cross,
            EnclosureStyle::None,
            PercussionVoice::Hand,
            vec![PlayingTechnique::ClosedHiHat],
            true,
            true,
            true,
            None,
            50,
        )?,
        make_entry(
            46,
            "hihat-open-808",
            "808 开踩镲",
            "OH",
            InstrumentFamily::HiHat,
            9,
            NoteheadShape::CircledCross,
            EnclosureStyle::Circle,
            PercussionVoice::Hand,
            vec![PlayingTechnique::OpenHiHat],
            true,
            false,
            true,
            Some(42),
            60,
        )?,
        make_entry(
            41,
            "tom-low-808",
            "808 低通鼓",
            "LT",
            InstrumentFamily::Tom,
            2,
            NoteheadShape::NormalFilled,
            EnclosureStyle::None,
            PercussionVoice::Hand,
            vec![],
            true,
            true,
            true,
            None,
            70,
        )?,
        make_entry(
            45,
            "tom-mid-808",
            "808 中通鼓",
            "MT",
            InstrumentFamily::Tom,
            4,
            NoteheadShape::NormalFilled,
            EnclosureStyle::None,
            PercussionVoice::Hand,
            vec![],
            true,
            true,
            true,
            None,
            80,
        )?,
        make_entry(
            48,
            "tom-hi-808",
            "808 高通鼓",
            "HT",
            InstrumentFamily::Tom,
            7,
            NoteheadShape::NormalFilled,
            EnclosureStyle::None,
            PercussionVoice::Hand,
            vec![],
            true,
            true,
            true,
            None,
            90,
        )?,
        make_entry(
            49,
            "crash-808",
            "808 吊镲",
            "CR",
            InstrumentFamily::CrashCymbal,
            10,
            NoteheadShape::LargeCross,
            EnclosureStyle::None,
            PercussionVoice::Hand,
            vec![],
            true,
            false,
            true,
            None,
            100,
        )?,
        make_entry(
            56,
            "cowbell-808",
            "808 牛铃",
            "CB",
            InstrumentFamily::Auxiliary,
            8,
            NoteheadShape::TriangleFilled,
            EnclosureStyle::None,
            PercussionVoice::Hand,
            vec![],
            true,
            false,
            true,
            None,
            110,
        )?,
        make_entry(
            75,
            "clave-808",
            "808 响棒",
            "CL",
            InstrumentFamily::Auxiliary,
            10,
            NoteheadShape::SquareFilled,
            EnclosureStyle::None,
            PercussionVoice::Hand,
            vec![],
            true,
            false,
            true,
            None,
            120,
        )?,
    ];

    for entry in entries {
        kit.insert_entry(entry)?;
    }
    Ok(kit)
}

pub fn build_preset_kit(standard: KitStandard) -> KitResult<PercussionKitSpec> {
    match standard {
        KitStandard::GmLevel1 | KitStandard::GmLevel2 | KitStandard::RockModern => {
            build_gm_standard_kit()
        }
        KitStandard::JazzAcoustic => build_jazz_acoustic_kit(),
        KitStandard::ElectronicClassic => build_electronic_classic_kit(),
        KitStandard::OrchestralPercussion => {
            let mut kit = PercussionKitSpec::new(
                "orchestral-5line",
                "交响打击乐五线谱映射规范",
                KitStandard::OrchestralPercussion,
            )?;
            let entries = vec![
                make_entry(
                    36,
                    "bass-drum-concert",
                    "音乐会大鼓",
                    "BD",
                    InstrumentFamily::Kick,
                    1,
                    NoteheadShape::NormalFilled,
                    EnclosureStyle::None,
                    PercussionVoice::Foot,
                    vec![],
                    true,
                    false,
                    true,
                    None,
                    10,
                )?,
                make_entry(
                    38,
                    "snare-concert",
                    "音乐会小军鼓",
                    "SD",
                    InstrumentFamily::Snare,
                    5,
                    NoteheadShape::NormalFilled,
                    EnclosureStyle::None,
                    PercussionVoice::Hand,
                    vec![PlayingTechnique::BuzzRoll],
                    true,
                    true,
                    true,
                    None,
                    20,
                )?,
                make_entry(
                    49,
                    "cymbals-crash",
                    "对镲",
                    "CYM",
                    InstrumentFamily::CrashCymbal,
                    10,
                    NoteheadShape::LargeCross,
                    EnclosureStyle::None,
                    PercussionVoice::Hand,
                    vec![],
                    true,
                    false,
                    true,
                    None,
                    30,
                )?,
                make_entry(
                    54,
                    "tambourine-concert",
                    "交响铃鼓",
                    "TMB",
                    InstrumentFamily::Auxiliary,
                    9,
                    NoteheadShape::TriangleFilled,
                    EnclosureStyle::None,
                    PercussionVoice::Hand,
                    vec![],
                    true,
                    false,
                    true,
                    None,
                    40,
                )?,
                make_entry(
                    81,
                    "triangle-concert",
                    "三角铁",
                    "TRI",
                    InstrumentFamily::Auxiliary,
                    12,
                    NoteheadShape::TriangleOpen,
                    EnclosureStyle::None,
                    PercussionVoice::Hand,
                    vec![],
                    true,
                    false,
                    true,
                    None,
                    50,
                )?,
            ];
            for entry in entries {
                kit.insert_entry(entry)?;
            }
            Ok(kit)
        }
        KitStandard::Custom => {
            PercussionKitSpec::new("custom-empty", "自定义空白套鼓", KitStandard::Custom)
        }
    }
}

pub fn build_preset_by_name(preset_name: &str) -> KitResult<PercussionKitSpec> {
    if preset_name.trim().is_empty() {
        return Err(KitMapError::EmptyPresetName);
    }
    let standard = KitStandard::parse_label(preset_name)?;
    build_preset_kit(standard)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KitCatalogSummary {
    pub kit_id: String,
    pub kit_name_zh: String,
    pub standard: KitStandard,
    pub entry_count: usize,
    pub distinct_noteheads: usize,
    pub has_foot_voice: bool,
}

pub fn list_builtin_kit_summaries() -> KitResult<Vec<KitCatalogSummary>> {
    let standards = [
        KitStandard::GmLevel1,
        KitStandard::JazzAcoustic,
        KitStandard::ElectronicClassic,
        KitStandard::OrchestralPercussion,
    ];
    let mut summaries = Vec::new();
    for standard in standards {
        let kit = build_preset_kit(standard)?;
        let report = kit.coverage_report();
        summaries.push(KitCatalogSummary {
            kit_id: kit.kit_id,
            kit_name_zh: kit.kit_name_zh,
            standard,
            entry_count: report.total_entries,
            distinct_noteheads: report.notehead_counts.len(),
            has_foot_voice: report.foot_voice_entries > 0,
        });
    }
    Ok(summaries)
}

pub fn validate_kit_spec(kit: &PercussionKitSpec) -> KitResult<Vec<String>> {
    kit.metrics.validate()?;
    let mut warnings = Vec::new();
    if kit.is_empty() {
        warnings.push("当前套鼓规范没有任何 MIDI 音高映射条目".to_string());
        return Ok(warnings);
    }
    for entry in kit.entries() {
        entry.validate()?;
        if let Some(choke_pitch) = entry.choke_target_pitch
            && kit.entry_for_pitch(choke_pitch).is_err()
        {
            warnings.push(format!(
                "音高 {} ({}) 指定的止音目标音高 {choke_pitch} 未在当前套鼓中定义",
                entry.midi_pitch, entry.instrument_name_zh
            ));
        }
        if entry.family == InstrumentFamily::Kick && entry.voice != PercussionVoice::Foot {
            warnings.push(format!(
                "底鼓类乐器 {} ({}) 未分配到脚部声部",
                entry.midi_pitch, entry.instrument_name_zh
            ));
        }
    }
    let collisions = kit.detect_visual_collisions();
    for collision in collisions {
        warnings.push(format!(
            "谱位 {}（{} / {}）存在 {} 个音高视觉重叠：{:?}",
            collision.staff_step,
            collision.voice.display_zh(),
            collision.notehead.display_zh(),
            collision.pitches.len(),
            collision.pitches
        ));
    }
    Ok(warnings)
}

pub fn format_measure_plan_report(plan: &EngravedMeasurePlan) -> String {
    let mut lines = Vec::new();
    lines.push(format!(
        "第 {} 小节 | 拍号 {}/{} | 事件 {} | 声部和弦 {} | 连梁 {} | 幽灵音 {} | 重音 {} | 加线音 {}",
        plan.bar_index + 1,
        plan.time_signature.numerator,
        plan.time_signature.denominator,
        plan.total_events,
        plan.chords.len(),
        plan.beam_groups.len(),
        plan.ghost_count,
        plan.accent_count,
        plan.ledger_note_count
    ));
    for chord in &plan.chords {
        let names: Vec<String> = chord
            .notes
            .iter()
            .map(|n| format!("{}:{}", n.short_label, n.shape.musicxml_value()))
            .collect();
        lines.push(format!(
            "  tick={} | {} | {} | 符干={:.2}间 | 音符=[{}]",
            chord.tick,
            chord.voice.display_zh(),
            chord.stem_direction.display_zh(),
            chord.stem_length_spaces,
            names.join(", ")
        ));
    }
    lines.join("\n")
}

#[derive(Debug, Clone, PartialEq)]
pub struct StickingSequencePlan {
    pub total_hits: usize,
    pub right_hits: usize,
    pub left_hits: usize,
    pub kick_hits: usize,
    pub hat_foot_hits: usize,
    pub tokens: Vec<String>,
}

pub fn build_sticking_plan(
    events: &[PercussionEvent],
    kit: &PercussionKitSpec,
) -> KitResult<StickingSequencePlan> {
    if events.is_empty() {
        return Err(KitMapError::EmptySequence);
    }
    let mut right_hits = 0usize;
    let mut left_hits = 0usize;
    let mut kick_hits = 0usize;
    let mut hat_foot_hits = 0usize;
    let mut tokens = Vec::new();
    let mut hand_toggle = false;

    for event in events {
        let entry = kit.entry_for_pitch(event.midi_pitch)?;
        let mark = if let Some(explicit) = event.sticking {
            explicit
        } else if entry.voice == PercussionVoice::Foot {
            if entry.family == InstrumentFamily::Kick {
                StickingMark::Kick
            } else {
                StickingMark::HiHatFoot
            }
        } else {
            hand_toggle = !hand_toggle;
            if hand_toggle {
                StickingMark::Right
            } else {
                StickingMark::Left
            }
        };
        match mark {
            StickingMark::Right => right_hits += 1,
            StickingMark::Left => left_hits += 1,
            StickingMark::Kick => kick_hits += 1,
            StickingMark::HiHatFoot => hat_foot_hits += 1,
            StickingMark::Both => {
                right_hits += 1;
                left_hits += 1;
            }
        }
        tokens.push(mark.symbol().to_string());
    }

    Ok(StickingSequencePlan {
        total_hits: events.len(),
        right_hits,
        left_hits,
        kick_hits,
        hat_foot_hits,
        tokens,
    })
}

pub fn parse_sticking_tokens(input: &str) -> KitResult<Vec<StickingMark>> {
    let mut marks = Vec::new();
    for raw in input.split_whitespace() {
        marks.push(StickingMark::parse(raw)?);
    }
    if marks.is_empty() {
        return Err(KitMapError::InvalidStickingPattern(
            "指法字符串为空".to_string(),
        ));
    }
    Ok(marks)
}

#[derive(Debug, Clone, PartialEq)]
pub struct CustomKitBuilder {
    spec: PercussionKitSpec,
    next_display_order: u16,
}

impl CustomKitBuilder {
    pub fn new(kit_id: impl Into<String>, kit_name_zh: impl Into<String>) -> KitResult<Self> {
        Ok(Self {
            spec: PercussionKitSpec::new(kit_id, kit_name_zh, KitStandard::Custom)?,
            next_display_order: 10,
        })
    }

    pub fn from_preset(
        standard: KitStandard,
        kit_id: impl Into<String>,
        kit_name_zh: impl Into<String>,
    ) -> KitResult<Self> {
        let base = build_preset_kit(standard)?;
        let mut spec = PercussionKitSpec::new(kit_id, kit_name_zh, KitStandard::Custom)?;
        spec.velocity_policy = base.velocity_policy.clone();
        spec.metrics = base.metrics.clone();
        let mut max_order = 0u16;
        for entry in base.entries() {
            max_order = max_order.max(entry.display_order);
            spec.insert_entry(entry.clone())?;
        }
        Ok(Self {
            spec,
            next_display_order: max_order.saturating_add(10),
        })
    }

    pub fn add_piece(
        mut self,
        midi_pitch: u8,
        instrument_id: impl Into<String>,
        instrument_name_zh: impl Into<String>,
        short_label: impl Into<String>,
        family: InstrumentFamily,
        staff_step: i8,
        notehead: NoteheadShape,
        voice: PercussionVoice,
    ) -> KitResult<Self> {
        let order = self.next_display_order;
        self.next_display_order = self.next_display_order.saturating_add(10);
        let enclosure = match notehead {
            NoteheadShape::CircledCross => EnclosureStyle::Circle,
            NoteheadShape::GhostParenthesized => EnclosureStyle::Parentheses,
            NoteheadShape::MutedBracketed => EnclosureStyle::SquareBrackets,
            _ => EnclosureStyle::None,
        };
        let entry = make_entry(
            midi_pitch,
            &instrument_id.into(),
            &instrument_name_zh.into(),
            &short_label.into(),
            family,
            staff_step,
            notehead,
            enclosure,
            voice,
            vec![],
            true,
            matches!(family, InstrumentFamily::Snare | InstrumentFamily::Tom),
            true,
            None,
            order,
        )?;
        self.spec.insert_entry(entry)?;
        Ok(self)
    }

    pub fn build(self) -> KitResult<PercussionKitSpec> {
        if self.spec.is_empty() {
            return Err(KitMapError::EmptyKitName);
        }
        let _ = validate_kit_spec(&self.spec)?;
        Ok(self.spec)
    }
}

#[cfg(test)]
mod tests;
