use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIDI_NOTE_MAX: u8 = 127;
const MIDI_VELOCITY_MAX: u8 = 127;
const MIDI_CHANNEL_MAX: u8 = 15;
const DEFAULT_GM_DRUM_CHANNEL: u8 = 9;
const STAFF_STEP_MIN: i8 = -12;
const STAFF_STEP_MAX: i8 = 16;
const DEFAULT_STEM_LENGTH_SP: f32 = 3.5;
const MIN_STEM_LENGTH_SP: f32 = 2.0;
const MAX_STEM_LENGTH_SP: f32 = 8.0;
const DEFAULT_NOTEHEAD_WIDTH_SP: f32 = 1.18;
const DEFAULT_NOTEHEAD_HEIGHT_SP: f32 = 1.0;
const GHOST_PAREN_PAD_SP: f32 = 0.55;
const COLLISION_OFFSET_SP: f32 = 1.18;
const ARTICULATION_STACK_STEP_SP: f32 = 1.05;
const DEFAULT_GHOST_VELOCITY_CEILING: u8 = 42;
const DEFAULT_ACCENT_VELOCITY_FLOOR: u8 = 108;
const DEFAULT_MARCATO_VELOCITY_FLOOR: u8 = 122;
const DEFAULT_HH_CLOSED_CC4_MAX: u8 = 24;
const DEFAULT_HH_HALF_OPEN_CC4_MAX: u8 = 78;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PercussionMapError {
    InvalidMidiNote(u8),
    InvalidVelocity(u8),
    InvalidMidiChannel(u8),
    StaffStepOutOfRange {
        step: i8,
        min: i8,
        max: i8,
    },
    EmptyInstrumentId,
    EmptyInstrumentName,
    DuplicateInstrumentId(String),
    UnknownInstrumentId(String),
    UnmappedMidiNote(u8),
    DuplicateMidiNoteMapping {
        midi_note: u8,
        existing_id: String,
        new_id: String,
    },
    EmptyInstrumentMap,
    InvalidStemLength(String),
    InvalidVelocityBand {
        instrument_id: String,
        min_vel: u8,
        max_vel: u8,
    },
    OverlappingVelocityBand {
        instrument_id: String,
        vel: u8,
    },
    InvalidHiHatThresholds {
        closed_max: u8,
        half_open_max: u8,
    },
    InvalidVelocityScale(u16),
    InvalidChokeGroup(u8),
    InvalidDurationTicks,
    InvalidClefForMode {
        clef: String,
        mode: String,
    },
    InvalidFallbackInstrument(String),
}

impl PercussionMapError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidMidiNote(n) => format!("MIDI 音高超出合法范围（0..=127），当前值：{n}"),
            Self::InvalidVelocity(v) => format!("MIDI 力度超出合法范围（0..=127），当前值：{v}"),
            Self::InvalidMidiChannel(ch) => {
                format!("MIDI 通道超出合法范围（0..=15），当前值：{ch}")
            }
            Self::StaffStepOutOfRange { step, min, max } => {
                format!("谱位偏移超出允许范围（{min}..={max}），当前值：{step}")
            }
            Self::EmptyInstrumentId => String::from("打击乐器标识符不能为空"),
            Self::EmptyInstrumentName => String::from("打击乐器名称不能为空"),
            Self::DuplicateInstrumentId(id) => format!("检测到重复的打击乐器标识符：{id}"),
            Self::UnknownInstrumentId(id) => format!("未找到指定的打击乐器标识符：{id}"),
            Self::UnmappedMidiNote(n) => format!("MIDI 音高 {n} 未在当前打击乐映射表中登记"),
            Self::DuplicateMidiNoteMapping {
                midi_note,
                existing_id,
                new_id,
            } => format!(
                "MIDI 音高 {midi_note} 存在映射冲突：已绑定至 {existing_id}，无法重复绑定至 {new_id}"
            ),
            Self::EmptyInstrumentMap => String::from("打击乐映射表为空，无法执行排版或转换"),
            Self::InvalidStemLength(detail) => format!("符干长度参数非法：{detail}"),
            Self::InvalidVelocityBand {
                instrument_id,
                min_vel,
                max_vel,
            } => format!("乐器 {instrument_id} 的力度分层区间非法：{min_vel}..={max_vel}"),
            Self::OverlappingVelocityBand { instrument_id, vel } => {
                format!("乐器 {instrument_id} 的力度分层在力度值 {vel} 处发生重叠")
            }
            Self::InvalidHiHatThresholds {
                closed_max,
                half_open_max,
            } => format!(
                "踩镲 CC4 阈值非法：闭合上限（{closed_max}）必须小于半开上限（{half_open_max}）且不超过 126"
            ),
            Self::InvalidVelocityScale(scale) => {
                format!("力度缩放百分比非法（允许 10..=250），当前值：{scale}")
            }
            Self::InvalidChokeGroup(group) => {
                format!("制音组编号非法（允许 1..=32），当前值：{group}")
            }
            Self::InvalidDurationTicks => String::from("打击乐事件时值必须大于 0 ticks"),
            Self::InvalidClefForMode { clef, mode } => {
                format!("谱号类型 {clef} 与谱表模式 {mode} 不兼容")
            }
            Self::InvalidFallbackInstrument(id) => {
                format!("回退乐器标识符 {id} 未在映射表中注册")
            }
        }
    }
}

impl fmt::Display for PercussionMapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for PercussionMapError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PercussionClefKind {
    NeutralBlock,
    NeutralDoubleBar,
    NeutralSingleLine,
    NeutralFiveLine,
    TimpaniBass,
    PitchedTreblePerc,
}

impl PercussionClefKind {
    #[rustfmt::skip]
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::NeutralBlock => "中性实心打击乐谱号",
            Self::NeutralDoubleBar => "中性双竖线打击乐谱号",
            Self::NeutralSingleLine => "单线打击乐谱号",
            Self::NeutralFiveLine => "五线中性打击乐谱号",
            Self::TimpaniBass => "定音鼓低音谱号",
            Self::PitchedTreblePerc => "固定音高打击乐高音谱号",
        }
    }

    pub fn is_unpitched(self) -> bool {
        matches!(
            self,
            Self::NeutralBlock
                | Self::NeutralDoubleBar
                | Self::NeutralSingleLine
                | Self::NeutralFiveLine
        )
    }

    pub fn glyph_metrics(self) -> ClefGlyphMetrics {
        #[rustfmt::skip]
        let (w, h, anchor, pad) = match self {
            Self::NeutralBlock => (1.5, 2.0, 0, 0.75),
            Self::NeutralDoubleBar => (1.1, 2.0, 0, 0.7),
            Self::NeutralSingleLine => (1.0, 1.6, 0, 0.65),
            Self::NeutralFiveLine => (1.6, 2.0, 0, 0.8),
            Self::TimpaniBass => (2.55, 3.1, 2, 0.85),
            Self::PitchedTreblePerc => (2.7, 7.2, -2, 0.85),
        };
        ClefGlyphMetrics {
            width_sp: w,
            height_sp: h,
            anchor_step: StaffStep(anchor),
            right_padding_sp: pad,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClefGlyphMetrics {
    pub width_sp: f32,
    pub height_sp: f32,
    pub anchor_step: StaffStep,
    pub right_padding_sp: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StaffLayoutMode {
    FiveLineDrumKit,
    FiveLineOrchestral,
    SingleLine,
}

impl StaffLayoutMode {
    pub fn line_count(self) -> u8 {
        match self {
            Self::FiveLineDrumKit | Self::FiveLineOrchestral => 5,
            Self::SingleLine => 1,
        }
    }

    #[rustfmt::skip]
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FiveLineDrumKit => "五线爵士鼓组谱表",
            Self::FiveLineOrchestral => "五线交响打击乐谱表",
            Self::SingleLine => "单线打击乐谱表",
        }
    }

    pub fn top_staff_step(self) -> StaffStep {
        StaffStep((self.line_count() as i8) - 1)
    }

    pub fn bottom_staff_step(self) -> StaffStep {
        StaffStep(1 - (self.line_count() as i8))
    }

    pub fn line_step_positions(self) -> Vec<StaffStep> {
        let top = self.top_staff_step().raw();
        let bottom = self.bottom_staff_step().raw();
        let mut out = Vec::with_capacity(usize::from(self.line_count()));
        let mut cur = bottom;
        while cur <= top {
            out.push(StaffStep(cur));
            cur += 2;
        }
        out
    }

    pub fn supports_clef(self, clef: PercussionClefKind) -> bool {
        match self {
            Self::SingleLine => matches!(
                clef,
                PercussionClefKind::NeutralSingleLine
                    | PercussionClefKind::NeutralBlock
                    | PercussionClefKind::NeutralDoubleBar
            ),
            Self::FiveLineDrumKit => clef.is_unpitched(),
            Self::FiveLineOrchestral => true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StaffStep(i8);

impl StaffStep {
    pub fn new(step: i8) -> Result<Self, PercussionMapError> {
        if !(STAFF_STEP_MIN..=STAFF_STEP_MAX).contains(&step) {
            return Err(PercussionMapError::StaffStepOutOfRange {
                step,
                min: STAFF_STEP_MIN,
                max: STAFF_STEP_MAX,
            });
        }
        Ok(Self(step))
    }

    pub fn raw(self) -> i8 {
        self.0
    }

    pub fn to_staff_space(self) -> f32 {
        f32::from(self.0) * 0.5
    }

    pub fn is_line(self, mode: StaffLayoutMode) -> bool {
        let _ = mode;
        self.0.rem_euclid(2) == 0
    }

    pub fn ledger_lines_above(self, mode: StaffLayoutMode) -> u8 {
        let top = mode.top_staff_step().raw();
        if self.0 <= top + 1 {
            0
        } else {
            (i32::from(self.0 - top) / 2) as u8
        }
    }

    pub fn ledger_lines_below(self, mode: StaffLayoutMode) -> u8 {
        let bottom = mode.bottom_staff_step().raw();
        if self.0 >= bottom - 1 {
            0
        } else {
            (i32::from(bottom - self.0) / 2) as u8
        }
    }

    pub fn total_ledger_lines(self, mode: StaffLayoutMode) -> u8 {
        self.ledger_lines_above(mode) + self.ledger_lines_below(mode)
    }

    pub fn dot_offset_sp(self, mode: StaffLayoutMode) -> f32 {
        if self.is_line(mode) { 0.5 } else { 0.0 }
    }

    pub fn shift(self, delta: i8) -> Result<Self, PercussionMapError> {
        let next = self
            .0
            .checked_add(delta)
            .ok_or(PercussionMapError::StaffStepOutOfRange {
                step: self.0,
                min: STAFF_STEP_MIN,
                max: STAFF_STEP_MAX,
            })?;
        Self::new(next)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PercussionNoteheadGlyph {
    NormalOval,
    Cross,
    CircledCross,
    Diamond,
    HollowDiamond,
    Triangle,
    FilledTriangle,
    Slash,
    Square,
    CrossXPlus,
    InvertedTriangle,
    ParenthesizedGhost,
}

impl PercussionNoteheadGlyph {
    #[rustfmt::skip]
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::NormalOval => "普通椭圆符头",
            Self::Cross => "叉形符头",
            Self::CircledCross => "圈叉符头",
            Self::Diamond => "实心菱形符头",
            Self::HollowDiamond => "空心菱形符头",
            Self::Triangle => "空心三角符头",
            Self::FilledTriangle => "实心三角符头",
            Self::Slash => "斜线节奏符头",
            Self::Square => "方形木质符头",
            Self::CrossXPlus => "十字叉形符头",
            Self::InvertedTriangle => "倒三角符头",
            Self::ParenthesizedGhost => "括号幽灵音符头",
        }
    }

    pub fn geometry(self) -> NoteheadGeometry {
        #[rustfmt::skip]
        let (w, h, up_x, hollow, paren) = match self {
            Self::NormalOval => (
                DEFAULT_NOTEHEAD_WIDTH_SP,
                DEFAULT_NOTEHEAD_HEIGHT_SP,
                DEFAULT_NOTEHEAD_WIDTH_SP * 0.5,
                true,
                false,
            ),
            Self::Cross => (1.12, 1.0, 0.54, false, false),
            Self::CircledCross => (1.38, 1.24, 0.62, false, false),
            Self::Diamond | Self::HollowDiamond => (1.22, 1.1, 0.58, true, false),
            Self::Triangle => (1.24, 1.08, 0.56, true, false),
            Self::FilledTriangle | Self::InvertedTriangle => (1.24, 1.08, 0.56, false, false),
            Self::Slash => (1.36, 1.6, 0.58, true, false),
            Self::Square => (1.16, 0.96, 0.56, true, false),
            Self::CrossXPlus => (1.26, 1.16, 0.56, false, false),
            Self::ParenthesizedGhost => (
                DEFAULT_NOTEHEAD_WIDTH_SP + GHOST_PAREN_PAD_SP * 2.0,
                DEFAULT_NOTEHEAD_HEIGHT_SP,
                DEFAULT_NOTEHEAD_WIDTH_SP * 0.5,
                true,
                true,
            ),
        };
        NoteheadGeometry {
            width_sp: w,
            height_sp: h,
            stem_attach_up_x_sp: up_x,
            stem_attach_down_x_sp: -up_x,
            supports_hollow_duration: hollow,
            uses_parentheses: paren,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoteheadGeometry {
    pub width_sp: f32,
    pub height_sp: f32,
    pub stem_attach_up_x_sp: f32,
    pub stem_attach_down_x_sp: f32,
    pub supports_hollow_duration: bool,
    pub uses_parentheses: bool,
}

impl NoteheadGeometry {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NoteDurationClass {
    Whole,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
}

impl NoteDurationClass {
    pub fn from_ticks_ppq960(duration_ticks: u64) -> Self {
        if duration_ticks >= 3360 {
            Self::Whole
        } else if duration_ticks >= 1440 {
            Self::Half
        } else if duration_ticks >= 720 {
            Self::Quarter
        } else if duration_ticks >= 360 {
            Self::Eighth
        } else if duration_ticks >= 180 {
            Self::Sixteenth
        } else {
            Self::ThirtySecond
        }
    }

    pub fn flag_count(self) -> u8 {
        match self {
            Self::Whole | Self::Half | Self::Quarter => 0,
            Self::Eighth => 1,
            Self::Sixteenth => 2,
            Self::ThirtySecond => 3,
        }
    }

    pub fn has_stem(self) -> bool {
        !matches!(self, Self::Whole)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PercussionVoiceLane {
    UpperHands,
    LowerFeet,
    SingleCenter,
}

impl PercussionVoiceLane {
    pub fn default_stem_direction(self) -> StemDirection {
        match self {
            Self::LowerFeet => StemDirection::Down,
            Self::UpperHands | Self::SingleCenter => StemDirection::Up,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StemDirection {
    Up,
    Down,
}

impl StemDirection {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StemDirectionPolicy {
    DualVoiceKit,
    SingleLineUp,
    SingleLineDown,
    OrchestralByPitch,
    AutoFromStaffStep,
}

impl StemDirectionPolicy {
    pub fn resolve(
        self,
        voice: PercussionVoiceLane,
        step: StaffStep,
        override_dir: Option<StemDirection>,
    ) -> StemDirection {
        if let Some(dir) = override_dir {
            return dir;
        }
        match self {
            Self::DualVoiceKit => voice.default_stem_direction(),
            Self::SingleLineUp => StemDirection::Up,
            Self::SingleLineDown => StemDirection::Down,
            Self::OrchestralByPitch | Self::AutoFromStaffStep => {
                if step.raw() >= 0 {
                    StemDirection::Down
                } else {
                    StemDirection::Up
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StemPlacement {
    pub direction: StemDirection,
    pub voice: PercussionVoiceLane,
    pub length_sp: f32,
    pub attach_x_sp: f32,
    pub attach_y_sp: f32,
    pub tip_y_sp: f32,
    pub flag_count: u8,
    pub beam_group_eligible: bool,
    pub visible: bool,
}

impl StemPlacement {
    pub fn compute(
        step: StaffStep,
        notehead: PercussionNoteheadGlyph,
        voice: PercussionVoiceLane,
        direction: StemDirection,
        duration: NoteDurationClass,
        requested_length_sp: Option<f32>,
    ) -> Result<Self, PercussionMapError> {
        let base_length = requested_length_sp.unwrap_or(DEFAULT_STEM_LENGTH_SP);
        if !base_length.is_finite()
            || !(MIN_STEM_LENGTH_SP..=MAX_STEM_LENGTH_SP).contains(&base_length)
        {
            return Err(PercussionMapError::InvalidStemLength(format!(
                "必须在 {MIN_STEM_LENGTH_SP}..={MAX_STEM_LENGTH_SP} sp 之间，当前值：{base_length}"
            )));
        }
        let geom = notehead.geometry();
        let attach_y_sp = step.to_staff_space();
        let attach_x_sp = match direction {
            StemDirection::Up => geom.stem_attach_up_x_sp,
            StemDirection::Down => geom.stem_attach_down_x_sp,
        };
        let extra = if duration.flag_count() >= 3 { 0.5 } else { 0.0 };
        let length_sp = (base_length + extra).min(MAX_STEM_LENGTH_SP);
        Ok(Self {
            direction,
            voice,
            length_sp,
            attach_x_sp,
            attach_y_sp,
            tip_y_sp: attach_y_sp
                + if direction == StemDirection::Up {
                    1.0
                } else {
                    -1.0
                } * length_sp,
            flag_count: duration.flag_count(),
            beam_group_eligible: duration.flag_count() > 0,
            visible: duration.has_stem(),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PercussionArticulation {
    Normal,
    Accent,
    Marcato,
    GhostNote,
    Rimshot,
    CrossStick,
    OpenHiHat,
    ClosedHiHat,
    HalfOpenHiHat,
    PedalHiHat,
    BellHit,
    CrashChoke,
    BuzzRoll,
    OpenRoll,
    Flam,
    Drag,
    Muted,
    BrushSwirl,
    BrushTap,
}

impl PercussionArticulation {
    #[rustfmt::skip]
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Normal => "常规击打",
            Self::Accent => "重音",
            Self::Marcato => "强重音",
            Self::GhostNote => "幽灵音",
            Self::Rimshot => "边击（Rimshot）",
            Self::CrossStick => "交叉鼓边敲击（Cross-Stick）",
            Self::OpenHiHat => "开镲（Open Hi-Hat）",
            Self::ClosedHiHat => "闭镲（Closed Hi-Hat）",
            Self::HalfOpenHiHat => "半开镲",
            Self::PedalHiHat => "踩踏闭镲",
            Self::BellHit => "帽顶钟音（Bell）",
            Self::CrashChoke => "吊镲闷音止振（Choke）",
            Self::BuzzRoll => "密集滚奏（Buzz Roll）",
            Self::OpenRoll => "开放滚奏（Open Roll）",
            Self::Flam => "装饰音双敲（Flam）",
            Self::Drag => "拖音（Drag）",
            Self::Muted => "手掌闷音",
            Self::BrushSwirl => "鼓刷画圈",
            Self::BrushTap => "鼓刷轻点",
        }
    }

    pub fn notation_spec(self) -> ArticulationNotationSpec {
        use ArticulationSymbolPlacement as P;
        #[rustfmt::skip]
        let (sym, pl, y, vm, ds, gr, tr, hh) = match self {
            Self::Normal => ("", None, 0.0, 100, 100, false, 0, None),
            Self::Accent => (">", Some(P::AboveNotehead), 0.9, 120, 100, false, 0, None),
            Self::Marcato => ("^", Some(P::AboveStaff), 1.2, 135, 85, false, 0, None),
            Self::GhostNote => ("()", Some(P::AroundNotehead), 0.0, 40, 90, false, 0, None),
            Self::Rimshot => ("RS", Some(P::AboveStaff), 1.35, 125, 95, false, 0, None),
            Self::CrossStick => ("x", Some(P::AroundNotehead), 0.0, 85, 60, false, 0, None),
            Self::OpenHiHat => (
                "o",
                Some(P::AboveStaff),
                1.15,
                105,
                150,
                false,
                0,
                Some(127),
            ),
            Self::ClosedHiHat => ("+", Some(P::AboveStaff), 1.15, 95, 55, false, 0, Some(0)),
            Self::HalfOpenHiHat => ("ø", Some(P::AboveStaff), 1.15, 100, 100, false, 0, Some(52)),
            Self::PedalHiHat => ("ped", Some(P::BelowStaff), -1.1, 90, 45, false, 0, Some(0)),
            Self::BellHit => ("bell", Some(P::AboveStaff), 1.25, 112, 110, false, 0, None),
            Self::CrashChoke => ("choke", Some(P::AboveStaff), 1.35, 100, 30, false, 0, None),
            Self::BuzzRoll => ("z", Some(P::StemTremolo), 0.0, 80, 100, false, 3, None),
            Self::OpenRoll => ("tr3", Some(P::StemTremolo), 0.0, 90, 100, false, 3, None),
            Self::Flam => ("flam", Some(P::LeftGraceNote), 0.0, 108, 100, true, 0, None),
            Self::Drag => ("drag", Some(P::LeftGraceNote), 0.0, 96, 100, true, 0, None),
            Self::Muted => ("m", Some(P::AboveNotehead), 0.95, 82, 40, false, 0, None),
            Self::BrushSwirl => ("~", Some(P::AboveStaff), 1.1, 65, 160, false, 0, None),
            Self::BrushTap => (".", Some(P::AboveNotehead), 0.75, 70, 70, false, 0, None),
        };
        ArticulationNotationSpec {
            symbol_text: sym,
            placement: pl,
            vertical_offset_sp: y,
            velocity_multiplier_pct: vm,
            duration_scale_pct: ds,
            requires_grace_note: gr,
            tremolo_slashes: tr,
            hihat_cc4_hint: hh,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ArticulationSymbolPlacement {
    AboveStaff,
    BelowStaff,
    AboveNotehead,
    AroundNotehead,
    LeftGraceNote,
    StemTremolo,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArticulationNotationSpec {
    pub symbol_text: &'static str,
    pub placement: Option<ArticulationSymbolPlacement>,
    pub vertical_offset_sp: f32,
    pub velocity_multiplier_pct: u16,
    pub duration_scale_pct: u16,
    pub requires_grace_note: bool,
    pub tremolo_slashes: u8,
    pub hihat_cc4_hint: Option<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PercussionFamily {
    KickDrum,
    SnareDrum,
    Tom,
    HiHat,
    RideCymbal,
    CrashCymbal,
    SplashChinaCymbal,
    WoodMetal,
    OrchestralDrum,
    OrchestralCymbal,
    AuxiliaryEffect,
    Custom,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstrumentSpec {
    pub id: String,
    pub name_zh: String,
    pub short_label: String,
    pub family: PercussionFamily,
    pub midi_note: u8,
    pub alt_midi_notes: BTreeSet<u8>,
    pub staff_step: StaffStep,
    pub single_line_step: StaffStep,
    pub default_notehead: PercussionNoteheadGlyph,
    pub default_voice: PercussionVoiceLane,
    pub default_articulation: PercussionArticulation,
    pub default_stem_override: Option<StemDirection>,
    pub choke_group: Option<u8>,
    pub supports_ghost: bool,
    pub supports_roll: bool,
    pub supports_rimshot: bool,
    pub supports_hihat_pedal: bool,
    pub velocity_scale_pct: u16,
}

impl InstrumentSpec {
    pub fn validate(&self) -> Result<(), PercussionMapError> {
        if self.id.trim().is_empty() {
            return Err(PercussionMapError::EmptyInstrumentId);
        }
        if self.name_zh.trim().is_empty() {
            return Err(PercussionMapError::EmptyInstrumentName);
        }
        validate_midi_note(self.midi_note)?;
        for &alt in &self.alt_midi_notes {
            validate_midi_note(alt)?;
        }
        if let Some(group) = self.choke_group
            && !(1..=32).contains(&group)
        {
            return Err(PercussionMapError::InvalidChokeGroup(group));
        }
        if !(10..=250).contains(&self.velocity_scale_pct) {
            return Err(PercussionMapError::InvalidVelocityScale(
                self.velocity_scale_pct,
            ));
        }
        Ok(())
    }

    pub fn effective_staff_step(&self, mode: StaffLayoutMode) -> StaffStep {
        match mode {
            StaffLayoutMode::SingleLine => self.single_line_step,
            _ => self.staff_step,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArticulationOverrideRule {
    pub instrument_id: String,
    pub articulation: PercussionArticulation,
    pub notehead_override: Option<PercussionNoteheadGlyph>,
    pub staff_step_delta: i8,
    pub midi_note_override: Option<u8>,
    pub hihat_cc4_value: Option<u8>,
    pub min_velocity: u8,
    pub max_velocity: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VelocityLayerRule {
    pub min_vel: u8,
    pub max_vel: u8,
    pub articulation: PercussionArticulation,
    pub notehead_override: Option<PercussionNoteheadGlyph>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HiHatPedalThresholds {
    pub closed_max: u8,
    pub half_open_max: u8,
}

impl Default for HiHatPedalThresholds {
    fn default() -> Self {
        Self {
            closed_max: DEFAULT_HH_CLOSED_CC4_MAX,
            half_open_max: DEFAULT_HH_HALF_OPEN_CC4_MAX,
        }
    }
}

impl HiHatPedalThresholds {
    pub fn validate(self) -> Result<(), PercussionMapError> {
        if self.closed_max >= self.half_open_max || self.half_open_max >= MIDI_VELOCITY_MAX {
            return Err(PercussionMapError::InvalidHiHatThresholds {
                closed_max: self.closed_max,
                half_open_max: self.half_open_max,
            });
        }
        Ok(())
    }

    pub fn resolve_hihat_articulation(self, cc4: u8) -> PercussionArticulation {
        if cc4 <= self.closed_max {
            PercussionArticulation::ClosedHiHat
        } else if cc4 <= self.half_open_max {
            PercussionArticulation::HalfOpenHiHat
        } else {
            PercussionArticulation::OpenHiHat
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PercussionInstrumentMap {
    pub map_id: String,
    pub name_zh: String,
    pub clef_kind: PercussionClefKind,
    pub staff_mode: StaffLayoutMode,
    pub stem_policy: StemDirectionPolicy,
    pub instruments: BTreeMap<String, InstrumentSpec>,
    pub midi_to_instrument: BTreeMap<u8, String>,
    pub choke_groups: BTreeMap<u8, BTreeSet<String>>,
    pub articulation_overrides:
        BTreeMap<(String, PercussionArticulation), ArticulationOverrideRule>,
    pub velocity_layers: BTreeMap<String, Vec<VelocityLayerRule>>,
    pub hihat_thresholds: HiHatPedalThresholds,
    pub fallback_instrument_id: Option<String>,
}

impl PercussionInstrumentMap {
    pub fn empty(
        map_id: impl Into<String>,
        name_zh: impl Into<String>,
        clef_kind: PercussionClefKind,
        staff_mode: StaffLayoutMode,
        stem_policy: StemDirectionPolicy,
    ) -> Result<Self, PercussionMapError> {
        if !staff_mode.supports_clef(clef_kind) {
            return Err(PercussionMapError::InvalidClefForMode {
                clef: String::from(clef_kind.label_zh()),
                mode: String::from(staff_mode.label_zh()),
            });
        }
        Ok(Self {
            map_id: map_id.into(),
            name_zh: name_zh.into(),
            clef_kind,
            staff_mode,
            stem_policy,
            instruments: BTreeMap::new(),
            midi_to_instrument: BTreeMap::new(),
            choke_groups: BTreeMap::new(),
            articulation_overrides: BTreeMap::new(),
            velocity_layers: BTreeMap::new(),
            hihat_thresholds: HiHatPedalThresholds::default(),
            fallback_instrument_id: None,
        })
    }

    pub fn register_instrument(&mut self, spec: InstrumentSpec) -> Result<(), PercussionMapError> {
        spec.validate()?;
        if self.instruments.contains_key(&spec.id) {
            return Err(PercussionMapError::DuplicateInstrumentId(spec.id));
        }
        if let Some(existing) = self.midi_to_instrument.get(&spec.midi_note) {
            return Err(PercussionMapError::DuplicateMidiNoteMapping {
                midi_note: spec.midi_note,
                existing_id: existing.clone(),
                new_id: spec.id,
            });
        }
        for &alt in &spec.alt_midi_notes {
            if let Some(existing) = self.midi_to_instrument.get(&alt) {
                return Err(PercussionMapError::DuplicateMidiNoteMapping {
                    midi_note: alt,
                    existing_id: existing.clone(),
                    new_id: spec.id,
                });
            }
        }
        self.midi_to_instrument
            .insert(spec.midi_note, spec.id.clone());
        for &alt in &spec.alt_midi_notes {
            self.midi_to_instrument.insert(alt, spec.id.clone());
        }
        if let Some(group) = spec.choke_group {
            self.choke_groups
                .entry(group)
                .or_default()
                .insert(spec.id.clone());
        }
        self.instruments.insert(spec.id.clone(), spec);
        Ok(())
    }

    pub fn add_articulation_override(
        &mut self,
        rule: ArticulationOverrideRule,
    ) -> Result<(), PercussionMapError> {
        if !self.instruments.contains_key(&rule.instrument_id) {
            return Err(PercussionMapError::UnknownInstrumentId(rule.instrument_id));
        }
        if let Some(note) = rule.midi_note_override {
            validate_midi_note(note)?;
        }
        if let Some(cc) = rule.hihat_cc4_value {
            validate_midi_note(cc)?;
        }
        if rule.min_velocity > rule.max_velocity || rule.max_velocity > MIDI_VELOCITY_MAX {
            return Err(PercussionMapError::InvalidVelocityBand {
                instrument_id: rule.instrument_id,
                min_vel: rule.min_velocity,
                max_vel: rule.max_velocity,
            });
        }
        self.articulation_overrides
            .insert((rule.instrument_id.clone(), rule.articulation), rule);
        Ok(())
    }

    pub fn set_velocity_layers(
        &mut self,
        instrument_id: &str,
        mut layers: Vec<VelocityLayerRule>,
    ) -> Result<(), PercussionMapError> {
        if !self.instruments.contains_key(instrument_id) {
            return Err(PercussionMapError::UnknownInstrumentId(String::from(
                instrument_id,
            )));
        }
        for layer in &layers {
            if layer.min_vel > layer.max_vel || layer.max_vel > MIDI_VELOCITY_MAX {
                return Err(PercussionMapError::InvalidVelocityBand {
                    instrument_id: String::from(instrument_id),
                    min_vel: layer.min_vel,
                    max_vel: layer.max_vel,
                });
            }
        }
        layers.sort_by_key(|l| (l.min_vel, l.max_vel));
        for pair in layers.windows(2) {
            if pair[0].max_vel >= pair[1].min_vel {
                return Err(PercussionMapError::OverlappingVelocityBand {
                    instrument_id: String::from(instrument_id),
                    vel: pair[1].min_vel,
                });
            }
        }
        self.velocity_layers
            .insert(String::from(instrument_id), layers);
        Ok(())
    }

    pub fn set_fallback_instrument(
        &mut self,
        id: impl Into<String>,
    ) -> Result<(), PercussionMapError> {
        let id = id.into();
        if !self.instruments.contains_key(&id) {
            return Err(PercussionMapError::InvalidFallbackInstrument(id));
        }
        self.fallback_instrument_id = Some(id);
        Ok(())
    }

    pub fn lookup_by_midi(&self, midi_note: u8) -> Result<&InstrumentSpec, PercussionMapError> {
        validate_midi_note(midi_note)?;
        if let Some(id) = self.midi_to_instrument.get(&midi_note)
            && let Some(spec) = self.instruments.get(id)
        {
            return Ok(spec);
        }
        if let Some(fallback) = &self.fallback_instrument_id
            && let Some(spec) = self.instruments.get(fallback)
        {
            return Ok(spec);
        }
        Err(PercussionMapError::UnmappedMidiNote(midi_note))
    }

    pub fn lookup_by_id(&self, id: &str) -> Result<&InstrumentSpec, PercussionMapError> {
        self.instruments
            .get(id)
            .ok_or_else(|| PercussionMapError::UnknownInstrumentId(String::from(id)))
    }

    pub fn validate(&self) -> Result<MapValidationReport, PercussionMapError> {
        if self.instruments.is_empty() {
            return Err(PercussionMapError::EmptyInstrumentMap);
        }
        if !self.staff_mode.supports_clef(self.clef_kind) {
            return Err(PercussionMapError::InvalidClefForMode {
                clef: String::from(self.clef_kind.label_zh()),
                mode: String::from(self.staff_mode.label_zh()),
            });
        }
        self.hihat_thresholds.validate()?;
        if let Some(fb) = &self.fallback_instrument_id
            && !self.instruments.contains_key(fb)
        {
            return Err(PercussionMapError::InvalidFallbackInstrument(fb.clone()));
        }
        let (mut upper, mut lower, mut center) = (0usize, 0usize, 0usize);
        for spec in self.instruments.values() {
            spec.validate()?;
            match spec.default_voice {
                PercussionVoiceLane::UpperHands => upper += 1,
                PercussionVoiceLane::LowerFeet => lower += 1,
                PercussionVoiceLane::SingleCenter => center += 1,
            }
        }
        Ok(MapValidationReport {
            instrument_count: self.instruments.len(),
            midi_binding_count: self.midi_to_instrument.len(),
            choke_group_count: self.choke_groups.len(),
            articulation_override_count: self.articulation_overrides.len(),
            upper_voice_count: upper,
            lower_voice_count: lower,
            center_voice_count: center,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapValidationReport {
    pub instrument_count: usize,
    pub midi_binding_count: usize,
    pub choke_group_count: usize,
    pub articulation_override_count: usize,
    pub upper_voice_count: usize,
    pub lower_voice_count: usize,
    pub center_voice_count: usize,
}

type PresetRow = (
    &'static str,
    &'static str,
    &'static str,
    PercussionFamily,
    u8,
    Option<u8>,
    i8,
    PercussionNoteheadGlyph,
    PercussionVoiceLane,
    PercussionArticulation,
    Option<u8>,
    u8,
);

fn validate_midi_note(note: u8) -> Result<(), PercussionMapError> {
    if note > MIDI_NOTE_MAX {
        return Err(PercussionMapError::InvalidMidiNote(note));
    }
    Ok(())
}

fn load_preset_rows(
    map: &mut PercussionInstrumentMap,
    rows: &[PresetRow],
) -> Result<(), PercussionMapError> {
    for &(id, name_zh, short, family, midi, alt, step, nh, voice, art, choke, flags) in rows {
        let mut alt_midi_notes = BTreeSet::new();
        if let Some(a) = alt {
            alt_midi_notes.insert(a);
        }
        map.register_instrument(InstrumentSpec {
            id: String::from(id),
            name_zh: String::from(name_zh),
            short_label: String::from(short),
            family,
            midi_note: midi,
            alt_midi_notes,
            staff_step: StaffStep::new(step)?,
            single_line_step: StaffStep(0),
            default_notehead: nh,
            default_voice: voice,
            default_articulation: art,
            default_stem_override: None,
            choke_group: choke,
            supports_ghost: flags & 1 != 0,
            supports_roll: flags & 2 != 0,
            supports_rimshot: flags & 4 != 0,
            supports_hihat_pedal: flags & 8 != 0,
            velocity_scale_pct: 100,
        })?;
    }
    Ok(())
}

pub fn preset_gm_standard_drum_kit() -> Result<PercussionInstrumentMap, PercussionMapError> {
    use PercussionArticulation as A;
    use PercussionFamily as F;
    use PercussionNoteheadGlyph as N;
    use PercussionVoiceLane as V;
    let mut map = PercussionInstrumentMap::empty(
        "gm_standard_kit",
        "GM 标准爵士鼓映射表",
        PercussionClefKind::NeutralBlock,
        StaffLayoutMode::FiveLineDrumKit,
        StemDirectionPolicy::DualVoiceKit,
    )?;
    #[rustfmt::skip]
    let rows: &[PresetRow] = &[
        ("kick_acoustic", "原声底鼓", "BD", F::KickDrum, 36, Some(35), -3, N::NormalOval, V::LowerFeet, A::Normal, None, 0),
        ("snare_cross_stick", "军鼓鼓边敲击", "CS", F::SnareDrum, 37, None, 1, N::Cross, V::UpperHands, A::CrossStick, None, 1),
        ("snare_acoustic", "原声军鼓", "SD", F::SnareDrum, 38, Some(40), 1, N::NormalOval, V::UpperHands, A::Normal, None, 7),
        ("hand_clap", "拍手", "CP", F::AuxiliaryEffect, 39, None, 1, N::Triangle, V::UpperHands, A::Normal, None, 0),
        ("tom_low_floor", "低音落地通鼓", "FT2", F::Tom, 41, None, -2, N::NormalOval, V::UpperHands, A::Normal, None, 3),
        ("hihat_closed", "闭镲", "HHc", F::HiHat, 42, None, 5, N::Cross, V::UpperHands, A::ClosedHiHat, Some(1), 9),
        ("tom_high_floor", "高音落地通鼓", "FT1", F::Tom, 43, None, -1, N::NormalOval, V::UpperHands, A::Normal, None, 3),
        ("hihat_pedal", "踩踏闭镲", "HHp", F::HiHat, 44, None, -5, N::Cross, V::LowerFeet, A::PedalHiHat, Some(1), 8),
        ("tom_low", "低音通鼓", "LT", F::Tom, 45, None, 0, N::NormalOval, V::UpperHands, A::Normal, None, 3),
        ("hihat_open", "开镲", "HHo", F::HiHat, 46, None, 5, N::CircledCross, V::UpperHands, A::OpenHiHat, Some(1), 8),
        ("tom_low_mid", "中低音通鼓", "MT2", F::Tom, 47, None, 2, N::NormalOval, V::UpperHands, A::Normal, None, 3),
        ("tom_high_mid", "中高音通鼓", "MT1", F::Tom, 48, None, 3, N::NormalOval, V::UpperHands, A::Normal, None, 3),
        ("crash_1", "吊镲一", "CR1", F::CrashCymbal, 49, None, 6, N::Cross, V::UpperHands, A::Normal, Some(2), 2),
        ("tom_high", "高音通鼓", "HT", F::Tom, 50, None, 3, N::NormalOval, V::UpperHands, A::Normal, None, 3),
        ("ride_1", "叮叮镲一", "RD1", F::RideCymbal, 51, None, 4, N::Cross, V::UpperHands, A::Normal, None, 2),
        ("china_cymbal", "中国镲", "CH", F::SplashChinaCymbal, 52, None, 7, N::CrossXPlus, V::UpperHands, A::Normal, Some(3), 2),
        ("ride_bell", "叮叮镲钟音", "RDb", F::RideCymbal, 53, None, 4, N::Diamond, V::UpperHands, A::BellHit, None, 0),
        ("tambourine", "铃鼓", "Tmb", F::WoodMetal, 54, None, 2, N::Triangle, V::UpperHands, A::Normal, None, 2),
        ("splash_cymbal", "水镲", "SP", F::SplashChinaCymbal, 55, None, 6, N::CircledCross, V::UpperHands, A::Normal, Some(4), 0),
        ("cowbell", "牛铃", "CB", F::WoodMetal, 56, None, 4, N::FilledTriangle, V::UpperHands, A::Normal, None, 0),
        ("crash_2", "吊镲二", "CR2", F::CrashCymbal, 57, None, 7, N::Cross, V::UpperHands, A::Normal, Some(5), 2),
        ("ride_2", "叮叮镲二", "RD2", F::RideCymbal, 59, None, 5, N::Diamond, V::UpperHands, A::Normal, None, 2),
        ("claves", "响棒", "Clv", F::WoodMetal, 75, None, 3, N::Square, V::UpperHands, A::Normal, None, 0),
        ("woodblock_high", "高音木鱼", "WBh", F::WoodMetal, 76, None, 4, N::Square, V::UpperHands, A::Normal, None, 0),
        ("woodblock_low", "低音木鱼", "WBl", F::WoodMetal, 77, None, 2, N::Square, V::UpperHands, A::Normal, None, 0),
        ("triangle_mute", "三角铁（闷音）", "TRm", F::WoodMetal, 80, None, 6, N::Triangle, V::UpperHands, A::Muted, Some(6), 0),
        ("triangle_open", "三角铁（延音）", "TRo", F::WoodMetal, 81, None, 6, N::InvertedTriangle, V::UpperHands, A::OpenHiHat, Some(6), 2),
    ];
    load_preset_rows(&mut map, rows)?;
    map.add_articulation_override(ArticulationOverrideRule {
        instrument_id: String::from("snare_acoustic"),
        articulation: A::Rimshot,
        notehead_override: Some(N::Slash),
        staff_step_delta: 0,
        midi_note_override: Some(40),
        hihat_cc4_value: None,
        min_velocity: 95,
        max_velocity: MIDI_VELOCITY_MAX,
    })?;
    map.add_articulation_override(ArticulationOverrideRule {
        instrument_id: String::from("snare_acoustic"),
        articulation: A::GhostNote,
        notehead_override: Some(N::ParenthesizedGhost),
        staff_step_delta: 0,
        midi_note_override: None,
        hihat_cc4_value: None,
        min_velocity: 1,
        max_velocity: DEFAULT_GHOST_VELOCITY_CEILING,
    })?;
    #[rustfmt::skip]
    let snare_layers = vec![
            VelocityLayerRule { min_vel: 1, max_vel: DEFAULT_GHOST_VELOCITY_CEILING, articulation: A::GhostNote, notehead_override: Some(N::ParenthesizedGhost) },
            VelocityLayerRule { min_vel: DEFAULT_GHOST_VELOCITY_CEILING + 1, max_vel: DEFAULT_ACCENT_VELOCITY_FLOOR - 1, articulation: A::Normal, notehead_override: Some(N::NormalOval) },
            VelocityLayerRule { min_vel: DEFAULT_ACCENT_VELOCITY_FLOOR, max_vel: DEFAULT_MARCATO_VELOCITY_FLOOR - 1, articulation: A::Accent, notehead_override: Some(N::NormalOval) },
            VelocityLayerRule { min_vel: DEFAULT_MARCATO_VELOCITY_FLOOR, max_vel: MIDI_VELOCITY_MAX, articulation: A::Rimshot, notehead_override: Some(N::Slash) },
    ];
    map.set_velocity_layers("snare_acoustic", snare_layers)?;
    map.set_fallback_instrument("snare_acoustic")?;
    Ok(map)
}

pub fn preset_jazz_drum_kit() -> Result<PercussionInstrumentMap, PercussionMapError> {
    use PercussionArticulation as A;
    use PercussionFamily as F;
    use PercussionNoteheadGlyph as N;
    use PercussionVoiceLane as V;
    let mut map = PercussionInstrumentMap::empty(
        "jazz_swing_kit",
        "爵士摇摆鼓组映射表",
        PercussionClefKind::NeutralDoubleBar,
        StaffLayoutMode::FiveLineDrumKit,
        StemDirectionPolicy::DualVoiceKit,
    )?;
    #[rustfmt::skip]
    let rows: &[PresetRow] = &[
        ("jazz_kick", "爵士底鼓（轻扫）", "BD", F::KickDrum, 36, None, -3, N::NormalOval, V::LowerFeet, A::Normal, None, 1),
        ("jazz_cross_stick", "爵士鼓边敲击", "CS", F::SnareDrum, 37, None, 1, N::Cross, V::UpperHands, A::CrossStick, None, 1),
        ("jazz_snare_brush", "爵士军鼓（鼓刷）", "SDb", F::SnareDrum, 38, None, 1, N::NormalOval, V::UpperHands, A::BrushTap, None, 7),
        ("jazz_snare_swirl", "爵士军鼓画圈", "SDs", F::SnareDrum, 40, None, 1, N::HollowDiamond, V::UpperHands, A::BrushSwirl, None, 2),
        ("jazz_hihat_closed", "爵士闭镲", "HHc", F::HiHat, 42, None, 5, N::Cross, V::UpperHands, A::ClosedHiHat, Some(1), 9),
        ("jazz_floor_tom", "爵士落地通鼓", "FT", F::Tom, 43, None, -1, N::NormalOval, V::UpperHands, A::Normal, None, 3),
        ("jazz_hihat_pedal", "踩镲二四拍踩踏", "HHp", F::HiHat, 44, None, -5, N::Cross, V::LowerFeet, A::PedalHiHat, Some(1), 8),
        ("jazz_hihat_open", "爵士开镲", "HHo", F::HiHat, 46, None, 5, N::CircledCross, V::UpperHands, A::OpenHiHat, Some(1), 8),
        ("jazz_rack_tom", "爵士架通鼓", "RT", F::Tom, 48, None, 3, N::NormalOval, V::UpperHands, A::Normal, None, 3),
        ("jazz_sizzle_crash", "嘶嘶声吊镲", "SZ", F::CrashCymbal, 49, None, 6, N::CircledCross, V::UpperHands, A::Normal, Some(2), 2),
        ("jazz_ride_bow", "摇摆叮叮镲面", "RD", F::RideCymbal, 51, None, 4, N::Cross, V::UpperHands, A::Normal, None, 2),
        ("jazz_ride_bell", "摇摆叮叮镲钟", "RDb", F::RideCymbal, 53, None, 4, N::Diamond, V::UpperHands, A::BellHit, None, 0),
    ];
    load_preset_rows(&mut map, rows)?;
    map.set_fallback_instrument("jazz_snare_brush")?;
    Ok(map)
}

pub fn preset_orchestral_battery() -> Result<PercussionInstrumentMap, PercussionMapError> {
    use PercussionArticulation as A;
    use PercussionFamily as F;
    use PercussionNoteheadGlyph as N;
    use PercussionVoiceLane as V;
    let mut map = PercussionInstrumentMap::empty(
        "orchestral_battery",
        "交响乐队打击乐总谱映射表",
        PercussionClefKind::NeutralFiveLine,
        StaffLayoutMode::FiveLineOrchestral,
        StemDirectionPolicy::OrchestralByPitch,
    )?;
    #[rustfmt::skip]
    let rows: &[PresetRow] = &[
        ("concert_bass_drum", "音乐会大鼓", "CBD", F::OrchestralDrum, 36, None, -3, N::NormalOval, V::LowerFeet, A::Normal, None, 2),
        ("orchestral_snare", "交响小军鼓", "OSD", F::OrchestralDrum, 38, None, 1, N::NormalOval, V::UpperHands, A::Normal, None, 7),
        ("slapstick", "击木（鞭响器）", "Whip", F::AuxiliaryEffect, 39, None, 4, N::CrossXPlus, V::UpperHands, A::Accent, None, 0),
        ("field_drum", "野战军鼓", "FD", F::OrchestralDrum, 40, None, -1, N::NormalOval, V::UpperHands, A::Normal, None, 3),
        ("suspended_cymbal", "悬垂吊镲", "Susp", F::OrchestralCymbal, 49, None, 5, N::Diamond, V::UpperHands, A::OpenRoll, Some(1), 2),
        ("tam_tam", "大锣（Tam-Tam）", "TT", F::OrchestralCymbal, 52, None, -4, N::HollowDiamond, V::LowerFeet, A::Normal, None, 2),
        ("concert_tambourine", "交响铃鼓", "Tmb", F::WoodMetal, 54, None, 2, N::NormalOval, V::UpperHands, A::Normal, None, 2),
        ("crash_piatti", "交响碰镲", "Piatti", F::OrchestralCymbal, 57, None, 6, N::Cross, V::UpperHands, A::Normal, Some(1), 0),
        ("concert_woodblock", "交响木鱼", "WB", F::WoodMetal, 76, None, 3, N::Square, V::UpperHands, A::Normal, None, 0),
        ("concert_triangle", "音乐会三角铁", "Trg", F::WoodMetal, 81, None, 4, N::Triangle, V::UpperHands, A::Normal, Some(2), 2),
    ];
    load_preset_rows(&mut map, rows)?;
    map.set_fallback_instrument("orchestral_snare")?;
    Ok(map)
}

pub fn preset_single_line_instrument(
    instrument_id: impl Into<String>,
    name_zh: impl Into<String>,
    short_label: impl Into<String>,
    midi_note: u8,
    notehead: PercussionNoteheadGlyph,
    articulation: PercussionArticulation,
    stem_policy: StemDirectionPolicy,
) -> Result<PercussionInstrumentMap, PercussionMapError> {
    validate_midi_note(midi_note)?;
    let id = instrument_id.into();
    let name = name_zh.into();
    let short = short_label.into();
    let mut map = PercussionInstrumentMap::empty(
        format!("single_{id}"),
        format!("单线分谱：{name}"),
        PercussionClefKind::NeutralSingleLine,
        StaffLayoutMode::SingleLine,
        stem_policy,
    )?;
    map.register_instrument(InstrumentSpec {
        id: id.clone(),
        name_zh: name,
        short_label: short,
        family: PercussionFamily::Custom,
        midi_note,
        alt_midi_notes: BTreeSet::new(),
        staff_step: StaffStep(0),
        single_line_step: StaffStep(0),
        default_notehead: notehead,
        default_voice: PercussionVoiceLane::SingleCenter,
        default_articulation: articulation,
        default_stem_override: None,
        choke_group: None,
        supports_ghost: true,
        supports_roll: true,
        supports_rimshot: false,
        supports_hihat_pedal: false,
        velocity_scale_pct: 100,
    })?;
    map.set_fallback_instrument(id)?;
    Ok(map)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiPercussionEvent {
    pub tick: u64,
    pub duration_ticks: u64,
    pub midi_note: u8,
    pub velocity: u8,
    pub channel: u8,
    pub hihat_cc4: Option<u8>,
}

impl MidiPercussionEvent {
    pub fn new(tick: u64, duration_ticks: u64, midi_note: u8, velocity: u8) -> Self {
        Self {
            tick,
            duration_ticks,
            midi_note,
            velocity,
            channel: DEFAULT_GM_DRUM_CHANNEL,
            hihat_cc4: None,
        }
    }

    pub fn validate(&self) -> Result<(), PercussionMapError> {
        if self.duration_ticks == 0 {
            return Err(PercussionMapError::InvalidDurationTicks);
        }
        validate_midi_note(self.midi_note)?;
        if self.velocity > MIDI_VELOCITY_MAX {
            return Err(PercussionMapError::InvalidVelocity(self.velocity));
        }
        if self.channel > MIDI_CHANNEL_MAX {
            return Err(PercussionMapError::InvalidMidiChannel(self.channel));
        }
        if let Some(cc) = self.hihat_cc4 {
            validate_midi_note(cc)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NotatedPercussionEvent {
    pub tick: u64,
    pub duration_ticks: u64,
    pub duration_class: NoteDurationClass,
    pub instrument_id: String,
    pub display_name_zh: String,
    pub clef_kind: PercussionClefKind,
    pub staff_mode: StaffLayoutMode,
    pub staff_step: StaffStep,
    pub notehead: PercussionNoteheadGlyph,
    pub voice: PercussionVoiceLane,
    pub stem: StemPlacement,
    pub articulation: PercussionArticulation,
    pub symbol_placement: Option<ArticulationSymbolPlacement>,
    pub is_ghost: bool,
    pub is_choke_target: bool,
    pub ledger_lines: u8,
    pub dot_offset_sp: f32,
    pub source_midi_note: u8,
    pub source_velocity: u8,
    pub playback_channel: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoundtripReport {
    pub midi_note_matched: bool,
    pub tick_matched: bool,
    pub velocity_delta: i16,
    pub duration_delta: i64,
}

#[derive(Debug, Clone)]
pub struct PlaybackMappingEngine {
    pub map: PercussionInstrumentMap,
}

impl PlaybackMappingEngine {
    pub fn new(map: PercussionInstrumentMap) -> Result<Self, PercussionMapError> {
        map.validate()?;
        Ok(Self { map })
    }

    pub fn midi_to_notation(
        &self,
        event: &MidiPercussionEvent,
    ) -> Result<NotatedPercussionEvent, PercussionMapError> {
        event.validate()?;
        let spec = self.map.lookup_by_midi(event.midi_note)?;
        let mut articulation = spec.default_articulation;
        let mut notehead = spec.default_notehead;
        let mut staff_step = spec.effective_staff_step(self.map.staff_mode);
        if let Some(layers) = self.map.velocity_layers.get(&spec.id) {
            for layer in layers {
                if event.velocity >= layer.min_vel && event.velocity <= layer.max_vel {
                    articulation = layer.articulation;
                    if let Some(nh) = layer.notehead_override {
                        notehead = nh;
                    }
                    break;
                }
            }
        } else if spec.supports_ghost && event.velocity <= DEFAULT_GHOST_VELOCITY_CEILING {
            articulation = PercussionArticulation::GhostNote;
            notehead = PercussionNoteheadGlyph::ParenthesizedGhost;
        } else if event.velocity >= DEFAULT_MARCATO_VELOCITY_FLOOR {
            articulation = PercussionArticulation::Marcato;
        } else if event.velocity >= DEFAULT_ACCENT_VELOCITY_FLOOR
            && articulation == PercussionArticulation::Normal
        {
            articulation = PercussionArticulation::Accent;
        }
        if spec.supports_hihat_pedal
            && let Some(cc4) = event.hihat_cc4
        {
            articulation = self.map.hihat_thresholds.resolve_hihat_articulation(cc4);
            notehead = match articulation {
                PercussionArticulation::OpenHiHat => PercussionNoteheadGlyph::CircledCross,
                PercussionArticulation::HalfOpenHiHat => PercussionNoteheadGlyph::Diamond,
                _ => PercussionNoteheadGlyph::Cross,
            };
        }
        if let Some(rule) = self
            .map
            .articulation_overrides
            .get(&(spec.id.clone(), articulation))
            && event.velocity >= rule.min_velocity
            && event.velocity <= rule.max_velocity
        {
            if let Some(nh) = rule.notehead_override {
                notehead = nh;
            }
            if rule.staff_step_delta != 0 {
                staff_step = staff_step.shift(rule.staff_step_delta)?;
            }
        }
        let duration_class = NoteDurationClass::from_ticks_ppq960(event.duration_ticks);
        let direction = self.map.stem_policy.resolve(
            spec.default_voice,
            staff_step,
            spec.default_stem_override,
        );
        let stem = StemPlacement::compute(
            staff_step,
            notehead,
            spec.default_voice,
            direction,
            duration_class,
            None,
        )?;
        let art_spec = articulation.notation_spec();
        Ok(NotatedPercussionEvent {
            tick: event.tick,
            duration_ticks: event.duration_ticks,
            duration_class,
            instrument_id: spec.id.clone(),
            display_name_zh: spec.name_zh.clone(),
            clef_kind: self.map.clef_kind,
            staff_mode: self.map.staff_mode,
            staff_step,
            notehead,
            voice: spec.default_voice,
            stem,
            articulation,
            symbol_placement: art_spec.placement,
            is_ghost: articulation == PercussionArticulation::GhostNote,
            is_choke_target: spec.choke_group.is_some(),
            ledger_lines: staff_step.total_ledger_lines(self.map.staff_mode),
            dot_offset_sp: staff_step.dot_offset_sp(self.map.staff_mode),
            source_midi_note: event.midi_note,
            source_velocity: event.velocity,
            playback_channel: event.channel,
        })
    }

    pub fn notation_to_midi(
        &self,
        event: &NotatedPercussionEvent,
    ) -> Result<MidiPercussionEvent, PercussionMapError> {
        let spec = self.map.lookup_by_id(&event.instrument_id)?;
        let mut midi_note = spec.midi_note;
        let mut hihat_cc4 = event.articulation.notation_spec().hihat_cc4_hint;
        if let Some(rule) = self
            .map
            .articulation_overrides
            .get(&(spec.id.clone(), event.articulation))
        {
            if let Some(note_override) = rule.midi_note_override {
                midi_note = note_override;
            }
            if let Some(cc_override) = rule.hihat_cc4_value {
                hihat_cc4 = Some(cc_override);
            }
        }
        let art_spec = event.articulation.notation_spec();
        let combined_scale = (u32::from(spec.velocity_scale_pct)
            * u32::from(art_spec.velocity_multiplier_pct))
            / 100;
        let base_vel = if event.source_velocity > 0 {
            u32::from(event.source_velocity)
        } else {
            96
        };
        let velocity =
            ((base_vel * combined_scale) / 100).clamp(1, u32::from(MIDI_VELOCITY_MAX)) as u8;
        let scaled_duration =
            ((u128::from(event.duration_ticks) * u128::from(art_spec.duration_scale_pct)) / 100)
                .max(1) as u64;
        let result = MidiPercussionEvent {
            tick: event.tick,
            duration_ticks: scaled_duration,
            midi_note,
            velocity,
            channel: event.playback_channel.min(MIDI_CHANNEL_MAX),
            hihat_cc4,
        };
        result.validate()?;
        Ok(result)
    }

    pub fn convert_midi_sequence(
        &self,
        events: &[MidiPercussionEvent],
    ) -> Result<Vec<NotatedPercussionEvent>, PercussionMapError> {
        let mut sorted: Vec<MidiPercussionEvent> = events.to_vec();
        sorted.sort_by_key(|e| (e.tick, e.midi_note));
        let mut active_choke: BTreeMap<u8, usize> = BTreeMap::new();
        let mut output: Vec<NotatedPercussionEvent> = Vec::with_capacity(sorted.len());
        for ev in &sorted {
            let mut notated = self.midi_to_notation(ev)?;
            if let Ok(spec) = self.map.lookup_by_id(&notated.instrument_id)
                && let Some(group) = spec.choke_group
            {
                if let Some(&prev_idx) = active_choke.get(&group)
                    && let Some(prev) = output.get_mut(prev_idx)
                    && prev.tick + prev.duration_ticks > notated.tick
                {
                    let trimmed = notated.tick.saturating_sub(prev.tick).max(1);
                    prev.duration_ticks = trimmed;
                    prev.duration_class = NoteDurationClass::from_ticks_ppq960(trimmed);
                    prev.is_choke_target = true;
                }
                active_choke.insert(group, output.len());
            }
            if notated.articulation == PercussionArticulation::ClosedHiHat {
                notated.is_choke_target = true;
            }
            output.push(notated);
        }
        Ok(output)
    }

    pub fn roundtrip_verify_event(
        &self,
        event: &MidiPercussionEvent,
    ) -> Result<RoundtripReport, PercussionMapError> {
        let notated = self.midi_to_notation(event)?;
        let restored = self.notation_to_midi(&notated)?;
        Ok(RoundtripReport {
            midi_note_matched: restored.midi_note == event.midi_note,
            tick_matched: restored.tick == event.tick,
            velocity_delta: i16::from(restored.velocity) - i16::from(event.velocity),
            duration_delta: restored.duration_ticks as i64 - event.duration_ticks as i64,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NoteheadCollisionSlot {
    pub instrument_id: String,
    pub voice: PercussionVoiceLane,
    pub staff_step: StaffStep,
    pub notehead: PercussionNoteheadGlyph,
    pub x_offset_sp: f32,
    pub dot_y_offset_sp: f32,
    pub articulation_y_sp: Option<f32>,
    pub uses_parentheses: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ColumnLayoutResult {
    pub tick: u64,
    pub slots: Vec<NoteheadCollisionSlot>,
    pub left_clearance_sp: f32,
    pub right_clearance_sp: f32,
    pub min_column_width_sp: f32,
    pub upper_stem_tip_y_sp: Option<f32>,
    pub lower_stem_tip_y_sp: Option<f32>,
    pub max_ledger_lines: u8,
    pub overlap_count: usize,
}

pub fn resolve_simultaneous_column(
    tick: u64,
    events: &[NotatedPercussionEvent],
) -> ColumnLayoutResult {
    let mut ordered: Vec<&NotatedPercussionEvent> =
        events.iter().filter(|e| e.tick == tick).collect();
    ordered.sort_by_key(|e| (e.voice, e.staff_step.raw(), &e.instrument_id));
    let mut slots: Vec<NoteheadCollisionSlot> = Vec::with_capacity(ordered.len());
    let mut occupied_by_voice: BTreeMap<PercussionVoiceLane, Vec<i8>> = BTreeMap::new();
    let (mut min_x, mut max_x) = (0.0f32, 0.0f32);
    let (mut upper_tip, mut lower_tip): (Option<f32>, Option<f32>) = (None, None);
    let mut max_ledger_lines = 0u8;
    let (mut above_lvl, mut below_lvl) = (0usize, 0usize);

    for ev in ordered {
        let geom = ev.notehead.geometry();
        let raw_step = ev.staff_step.raw();
        let voice_steps = occupied_by_voice.entry(ev.voice).or_default();
        let collides_same = voice_steps.iter().any(|&s| (s - raw_step).abs() <= 1);
        let x_offset_sp = if collides_same {
            match ev.stem.direction {
                StemDirection::Up => COLLISION_OFFSET_SP,
                StemDirection::Down => -COLLISION_OFFSET_SP,
            }
        } else if ev.voice == PercussionVoiceLane::LowerFeet
            && slots.iter().any(|s| {
                s.voice == PercussionVoiceLane::UpperHands
                    && (s.staff_step.raw() - raw_step).abs() <= 1
            })
        {
            -COLLISION_OFFSET_SP * 0.5
        } else {
            0.0
        };
        voice_steps.push(raw_step);
        let half_w = geom.width_sp * 0.5;
        min_x = min_x.min(x_offset_sp - half_w);
        max_x = max_x.max(x_offset_sp + half_w);
        let articulation_y_sp = match ev.symbol_placement {
            Some(ArticulationSymbolPlacement::AboveStaff)
            | Some(ArticulationSymbolPlacement::AboveNotehead) => {
                let y = ev.staff_mode.top_staff_step().to_staff_space()
                    + 1.15
                    + (above_lvl as f32) * ARTICULATION_STACK_STEP_SP;
                above_lvl += 1;
                Some(y)
            }
            Some(ArticulationSymbolPlacement::BelowStaff) => {
                let y = ev.staff_mode.bottom_staff_step().to_staff_space()
                    - 1.15
                    - (below_lvl as f32) * ARTICULATION_STACK_STEP_SP;
                below_lvl += 1;
                Some(y)
            }
            _ => None,
        };
        if ev.stem.visible {
            match ev.voice {
                PercussionVoiceLane::LowerFeet => {
                    lower_tip =
                        Some(lower_tip.map_or(ev.stem.tip_y_sp, |c| c.min(ev.stem.tip_y_sp)));
                }
                _ => {
                    upper_tip =
                        Some(upper_tip.map_or(ev.stem.tip_y_sp, |c| c.max(ev.stem.tip_y_sp)));
                }
            }
        }
        max_ledger_lines = max_ledger_lines.max(ev.ledger_lines);
        slots.push(NoteheadCollisionSlot {
            instrument_id: ev.instrument_id.clone(),
            voice: ev.voice,
            staff_step: ev.staff_step,
            notehead: ev.notehead,
            x_offset_sp,
            dot_y_offset_sp: ev.dot_offset_sp,
            articulation_y_sp,
            uses_parentheses: geom.uses_parentheses,
        });
    }

    let mut overlap_count = 0usize;
    for i in 0..slots.len() {
        for j in (i + 1)..slots.len() {
            if slots[i].staff_step == slots[j].staff_step
                && (slots[i].x_offset_sp - slots[j].x_offset_sp).abs() < 0.45
            {
                overlap_count += 1;
            }
        }
    }
    let left_clearance_sp = (-min_x).max(0.5);
    let right_clearance_sp = max_x.max(0.5);
    ColumnLayoutResult {
        tick,
        slots,
        left_clearance_sp,
        right_clearance_sp,
        min_column_width_sp: left_clearance_sp + right_clearance_sp + 0.35,
        upper_stem_tip_y_sp: upper_tip,
        lower_stem_tip_y_sp: lower_tip,
        max_ledger_lines,
        overlap_count,
    }
}

pub fn layout_percussion_columns(events: &[NotatedPercussionEvent]) -> Vec<ColumnLayoutResult> {
    let ticks: BTreeSet<u64> = events.iter().map(|e| e.tick).collect();
    ticks
        .into_iter()
        .map(|tick| resolve_simultaneous_column(tick, events))
        .collect()
}

#[cfg(test)]
mod tests;
