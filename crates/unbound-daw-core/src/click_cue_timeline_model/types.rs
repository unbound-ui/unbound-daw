use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

pub const MIN_CLICK_BPM: f64 = 20.0;
pub const MAX_CLICK_BPM: f64 = 300.0;
pub const MAX_TIME_SIG_NUMERATOR: u8 = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClickSubdivision {
    Quarter,
    Eighth,
    Triplet,
    Sixteenth,
    Sextuplet,
    DottedEighth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccentLevel {
    Silent,
    Ghost,
    Normal,
    Primary,
    Downbeat,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClickSection {
    pub section_id: String,
    pub label_zh: String,
    pub start_bar: u32,
    pub bar_count: u32,
    pub bpm: f64,
    pub time_sig_num: u8,
    pub time_sig_den: u8,
    pub subdivision: ClickSubdivision,
    pub accent_pattern: Vec<AccentLevel>,
    pub drop_click_bars: Vec<u32>,
    pub count_in_bars: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CuePromptKind {
    SectionIntro,
    CountInOneTwoThreeFour,
    RepeatSection,
    TransitionWarning,
    BreakdownQuiet,
    EndingHold,
    CustomVoice,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CuePromptEvent {
    pub cue_id: String,
    pub bar: u32,
    pub beat: f64,
    pub pre_roll_beats: u8,
    pub kind: CuePromptKind,
    pub text_zh: String,
    pub voice_clip_id: Option<String>,
    pub duck_backing_db: f32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ClickCueTimeline {
    pub song_id: String,
    pub song_title_zh: String,
    pub sections: BTreeMap<u32, ClickSection>,
    pub cues: BTreeMap<String, CuePromptEvent>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClickTimelineError {
    InvalidBpm,
    InvalidTimeSignature,
    OverlappingSection { bar: u32 },
    EmptyAccentPattern,
    CueOutOfRange { cue_id: String },
}

impl fmt::Display for ClickTimelineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBpm => {
                write!(f, "节拍速度无效，BPM 必须位于 20.0 至 300.0 之间")
            }
            Self::InvalidTimeSignature => {
                write!(
                    f,
                    "拍号无效，分子需位于 1 至 32 之间且分母需为 1、2、4、8、16 或 32"
                )
            }
            Self::OverlappingSection { bar } => {
                write!(f, "节拍段落存在重叠，冲突起始小节：{bar}")
            }
            Self::EmptyAccentPattern => {
                write!(f, "重音模式不能为空")
            }
            Self::CueOutOfRange { cue_id } => {
                write!(f, "Cue 提示事件超出时间线范围：{cue_id}")
            }
        }
    }
}

impl Error for ClickTimelineError {}
