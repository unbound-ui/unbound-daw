use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MAX_MIDI_NOTE: u8 = 127;
const MAX_MIDI_VELOCITY: u8 = 127;
const MAX_MIDI_CHANNEL: u8 = 15;
const SEMITONES_PER_OCTAVE: u8 = 12;
const SCALE_MASK_FULL_BITS: u16 = 0x0FFF;
const MIN_ROW_HEIGHT_PX: u32 = 4;
const MAX_ROW_HEIGHT_PX: u32 = 64;
const MAX_OPACITY_PERMILLE: u16 = 1000;
const MIN_DOUBLE_CLICK_MS: u32 = 100;
const MAX_DOUBLE_CLICK_MS: u32 = 1000;
const DEFAULT_FALLBACK_OCTAVE_BASE: u8 = 60;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x00000100000001b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScaleFoldGhostError {
    InvalidPitchClass {
        semitone: u8,
    },
    InvalidMidiNote {
        midi_note: u8,
    },
    InvalidMidiVelocity {
        velocity: u8,
    },
    InvalidMidiChannel {
        channel: u8,
    },
    InvalidCustomScaleMask {
        mask: u16,
    },
    InvalidMidiRange {
        min_note: u8,
        max_note: u8,
    },
    InvalidRowHeight {
        height_px: u32,
    },
    InvalidOpacityPermille {
        value: u16,
    },
    InvalidOpacityBounds {
        min_permille: u16,
        max_permille: u16,
    },
    InvalidGhostTrackBudget {
        budget: usize,
    },
    InvalidCollisionConfig {
        detail: String,
    },
    InvalidDoubleClickInterval {
        interval_ms: u32,
    },
    InvalidNoteDuration {
        note_id: u64,
    },
    TrackNotFound {
        track_id: u64,
    },
    DuplicateTrackId {
        track_id: u64,
    },
    EmptyTrackName {
        track_id: u64,
    },
    ActiveTrackMissing {
        track_id: u64,
    },
    ActiveTrackCannotBeReadOnly {
        track_id: u64,
    },
    GhostTrackMustBeReadOnly {
        track_id: u64,
    },
    NoteTrackNotRegistered {
        note_id: u64,
        track_id: u64,
    },
    CannotRemoveActiveTrack {
        track_id: u64,
    },
}

impl fmt::Display for ScaleFoldGhostError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPitchClass { semitone } => {
                write!(f, "半音音级索引越界：收到 {}，有效范围为 0 至 11", semitone)
            }
            Self::InvalidMidiNote { midi_note } => {
                write!(
                    f,
                    "MIDI 音高编号越界：收到 {}，有效范围为 0 至 127",
                    midi_note
                )
            }
            Self::InvalidMidiVelocity { velocity } => {
                write!(f, "MIDI 力度值越界：收到 {}，有效范围为 1 至 127", velocity)
            }
            Self::InvalidMidiChannel { channel } => {
                write!(f, "MIDI 通道号越界：收到 {}，有效范围为 0 至 15", channel)
            }
            Self::InvalidCustomScaleMask { mask } => {
                write!(
                    f,
                    "自定义调式掩码无效：0x{:04X}（必须仅使用低 12 位且包含主音第 0 位）",
                    mask
                )
            }
            Self::InvalidMidiRange { min_note, max_note } => {
                write!(
                    f,
                    "钢琴卷帘音高范围无效：下限 {} 不能大于上限 {} 且须位于 0 至 127",
                    min_note, max_note
                )
            }
            Self::InvalidRowHeight { height_px } => {
                write!(
                    f,
                    "钢琴卷帘行高无效：{} 像素，有效范围为 {} 至 {} 像素",
                    height_px, MIN_ROW_HEIGHT_PX, MAX_ROW_HEIGHT_PX
                )
            }
            Self::InvalidOpacityPermille { value } => {
                write!(
                    f,
                    "透明度千分比越界：收到 {}，有效范围为 0 至 {}",
                    value, MAX_OPACITY_PERMILLE
                )
            }
            Self::InvalidOpacityBounds {
                min_permille,
                max_permille,
            } => {
                write!(
                    f,
                    "幽灵音符透明度上下界无效：下界 {} 大于上界 {}",
                    min_permille, max_permille
                )
            }
            Self::InvalidGhostTrackBudget { budget } => {
                write!(f, "可见幽灵轨道数量上限无效：收到 {}，必须至少为 1", budget)
            }
            Self::InvalidCollisionConfig { detail } => {
                write!(f, "幽灵音符碰撞避让配置无效：{}", detail)
            }
            Self::InvalidDoubleClickInterval { interval_ms } => {
                write!(
                    f,
                    "双击判定间隔配置无效：{} 毫秒，有效范围为 {} 至 {} 毫秒",
                    interval_ms, MIN_DOUBLE_CLICK_MS, MAX_DOUBLE_CLICK_MS
                )
            }
            Self::InvalidNoteDuration { note_id } => {
                write!(f, "音符 {} 的时值必须大于 0 刻度", note_id)
            }
            Self::TrackNotFound { track_id } => {
                write!(f, "未找到指定轨道：{}", track_id)
            }
            Self::DuplicateTrackId { track_id } => {
                write!(f, "轨道编号重复注册：{}", track_id)
            }
            Self::EmptyTrackName { track_id } => {
                write!(f, "轨道 {} 的名称不能为空", track_id)
            }
            Self::ActiveTrackMissing { track_id } => {
                write!(f, "当前焦点轨道 {} 尚未注册", track_id)
            }
            Self::ActiveTrackCannotBeReadOnly { track_id } => {
                write!(f, "当前焦点轨道 {} 必须可编辑，不能标记为只读", track_id)
            }
            Self::GhostTrackMustBeReadOnly { track_id } => {
                write!(f, "非焦点幽灵轨道 {} 必须保持只读状态", track_id)
            }
            Self::NoteTrackNotRegistered { note_id, track_id } => {
                write!(f, "音符 {} 所属轨道 {} 尚未注册", note_id, track_id)
            }
            Self::CannotRemoveActiveTrack { track_id } => {
                write!(f, "无法移除当前焦点轨道 {}，请先切换焦点轨道", track_id)
            }
        }
    }
}

impl std::error::Error for ScaleFoldGhostError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PitchClass {
    C = 0,
    CSharp = 1,
    D = 2,
    DSharp = 3,
    E = 4,
    F = 5,
    FSharp = 6,
    G = 7,
    GSharp = 8,
    A = 9,
    ASharp = 10,
    B = 11,
}

impl PitchClass {
    pub fn from_semitone(semitone: u8) -> Result<Self, ScaleFoldGhostError> {
        match semitone {
            0 => Ok(Self::C),
            1 => Ok(Self::CSharp),
            2 => Ok(Self::D),
            3 => Ok(Self::DSharp),
            4 => Ok(Self::E),
            5 => Ok(Self::F),
            6 => Ok(Self::FSharp),
            7 => Ok(Self::G),
            8 => Ok(Self::GSharp),
            9 => Ok(Self::A),
            10 => Ok(Self::ASharp),
            11 => Ok(Self::B),
            _ => Err(ScaleFoldGhostError::InvalidPitchClass { semitone }),
        }
    }

    pub fn from_midi(midi_note: u8) -> Result<Self, ScaleFoldGhostError> {
        if midi_note > MAX_MIDI_NOTE {
            return Err(ScaleFoldGhostError::InvalidMidiNote { midi_note });
        }
        Self::from_semitone(midi_note % SEMITONES_PER_OCTAVE)
    }

    pub fn semitone(self) -> u8 {
        self as u8
    }

    pub fn is_black_key(self) -> bool {
        matches!(
            self,
            Self::CSharp | Self::DSharp | Self::FSharp | Self::GSharp | Self::ASharp
        )
    }

    pub fn label_sharp(self) -> &'static str {
        match self {
            Self::C => "C",
            Self::CSharp => "C#",
            Self::D => "D",
            Self::DSharp => "D#",
            Self::E => "E",
            Self::F => "F",
            Self::FSharp => "F#",
            Self::G => "G",
            Self::GSharp => "G#",
            Self::A => "A",
            Self::ASharp => "A#",
            Self::B => "B",
        }
    }

    pub fn label_flat(self) -> &'static str {
        match self {
            Self::C => "C",
            Self::CSharp => "Db",
            Self::D => "D",
            Self::DSharp => "Eb",
            Self::E => "E",
            Self::F => "F",
            Self::FSharp => "Gb",
            Self::G => "G",
            Self::GSharp => "Ab",
            Self::A => "A",
            Self::ASharp => "Bb",
            Self::B => "B",
        }
    }

    pub fn transpose(self, semitones: i16) -> Self {
        let base = i16::from(self.semitone());
        let shifted = (base + semitones).rem_euclid(i16::from(SEMITONES_PER_OCTAVE)) as u8;
        match shifted {
            0 => Self::C,
            1 => Self::CSharp,
            2 => Self::D,
            3 => Self::DSharp,
            4 => Self::E,
            5 => Self::F,
            6 => Self::FSharp,
            7 => Self::G,
            8 => Self::GSharp,
            9 => Self::A,
            10 => Self::ASharp,
            _ => Self::B,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ScaleMode {
    Chromatic,
    MajorIonian,
    NaturalMinorAeolian,
    HarmonicMinor,
    MelodicMinor,
    Dorian,
    Phrygian,
    Lydian,
    Mixolydian,
    Locrian,
    MajorPentatonic,
    MinorPentatonic,
    Blues,
    WholeTone,
    DiminishedHalfWhole,
    Custom(u16),
}

impl ScaleMode {
    pub fn interval_mask(self) -> Result<u16, ScaleFoldGhostError> {
        match self {
            Self::Chromatic => Ok(0x0FFF),
            Self::MajorIonian => Ok(0x0AB5),
            Self::NaturalMinorAeolian => Ok(0x05AD),
            Self::HarmonicMinor => Ok(0x09AD),
            Self::MelodicMinor => Ok(0x0AAD),
            Self::Dorian => Ok(0x06AD),
            Self::Phrygian => Ok(0x05AB),
            Self::Lydian => Ok(0x0AD5),
            Self::Mixolydian => Ok(0x06B5),
            Self::Locrian => Ok(0x056B),
            Self::MajorPentatonic => Ok(0x0295),
            Self::MinorPentatonic => Ok(0x04A9),
            Self::Blues => Ok(0x04E9),
            Self::WholeTone => Ok(0x0555),
            Self::DiminishedHalfWhole => Ok(0x06DB),
            Self::Custom(mask) => {
                if mask == 0 || (mask & !SCALE_MASK_FULL_BITS) != 0 || (mask & 1) == 0 {
                    return Err(ScaleFoldGhostError::InvalidCustomScaleMask { mask });
                }
                Ok(mask)
            }
        }
    }

    pub fn degree_count(self) -> Result<u8, ScaleFoldGhostError> {
        let mask = self.interval_mask()?;
        Ok(mask.count_ones() as u8)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Chromatic => "半音阶",
            Self::MajorIonian => "自然大调（伊奥尼亚）",
            Self::NaturalMinorAeolian => "自然小调（爱奥利亚）",
            Self::HarmonicMinor => "和声小调",
            Self::MelodicMinor => "旋律小调",
            Self::Dorian => "多利亚调式",
            Self::Phrygian => "弗里吉亚调式",
            Self::Lydian => "利底亚调式",
            Self::Mixolydian => "混合利底亚调式",
            Self::Locrian => "洛克里亚调式",
            Self::MajorPentatonic => "大调五声音阶",
            Self::MinorPentatonic => "小调五声音阶",
            Self::Blues => "布鲁斯音阶",
            Self::WholeTone => "全音阶",
            Self::DiminishedHalfWhole => "半全减音阶",
            Self::Custom(_) => "自定义调式",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScaleSnapBias {
    NearestPreferDown,
    NearestPreferUp,
    AlwaysDown,
    AlwaysUp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScaleDefinition {
    pub root: PitchClass,
    pub mode: ScaleMode,
}

impl Default for ScaleDefinition {
    fn default() -> Self {
        Self {
            root: PitchClass::C,
            mode: ScaleMode::MajorIonian,
        }
    }
}

impl ScaleDefinition {
    pub fn new(root: PitchClass, mode: ScaleMode) -> Result<Self, ScaleFoldGhostError> {
        let def = Self { root, mode };
        def.validate()?;
        Ok(def)
    }

    pub fn validate(&self) -> Result<(), ScaleFoldGhostError> {
        let _ = self.mode.interval_mask()?;
        Ok(())
    }

    pub fn interval_mask(&self) -> Result<u16, ScaleFoldGhostError> {
        self.mode.interval_mask()
    }

    pub fn absolute_pitch_class_mask(&self) -> Result<u16, ScaleFoldGhostError> {
        let rel = self.interval_mask()?;
        let shift = self.root.semitone();
        let mut abs = 0u16;
        for interval in 0..SEMITONES_PER_OCTAVE {
            if (rel & (1u16 << interval)) != 0 {
                let pc = (interval + shift) % SEMITONES_PER_OCTAVE;
                abs |= 1u16 << pc;
            }
        }
        Ok(abs)
    }

    pub fn contains_pitch_class(
        &self,
        pitch_class: PitchClass,
    ) -> Result<bool, ScaleFoldGhostError> {
        let abs = self.absolute_pitch_class_mask()?;
        Ok((abs & (1u16 << pitch_class.semitone())) != 0)
    }

    pub fn contains_midi_note(&self, midi_note: u8) -> Result<bool, ScaleFoldGhostError> {
        let pc = PitchClass::from_midi(midi_note)?;
        self.contains_pitch_class(pc)
    }

    pub fn interval_from_root(&self, midi_note: u8) -> Result<u8, ScaleFoldGhostError> {
        let pc = PitchClass::from_midi(midi_note)?;
        let diff = (i16::from(pc.semitone()) - i16::from(self.root.semitone()))
            .rem_euclid(i16::from(SEMITONES_PER_OCTAVE));
        Ok(diff as u8)
    }

    pub fn degree_of_midi_note(&self, midi_note: u8) -> Result<Option<u8>, ScaleFoldGhostError> {
        let interval = self.interval_from_root(midi_note)?;
        let rel = self.interval_mask()?;
        if (rel & (1u16 << interval)) == 0 {
            return Ok(None);
        }
        let lower_mask = rel & ((1u16 << interval) - 1);
        Ok(Some((lower_mask.count_ones() as u8) + 1))
    }

    pub fn snap_midi_note(
        &self,
        midi_note: u8,
        bias: ScaleSnapBias,
    ) -> Result<u8, ScaleFoldGhostError> {
        if midi_note > MAX_MIDI_NOTE {
            return Err(ScaleFoldGhostError::InvalidMidiNote { midi_note });
        }
        if self.contains_midi_note(midi_note)? {
            return Ok(midi_note);
        }
        let mut down_candidate: Option<u8> = None;
        for step in 1..=SEMITONES_PER_OCTAVE {
            if let Some(cand) = midi_note.checked_sub(step) {
                if self.contains_midi_note(cand)? {
                    down_candidate = Some(cand);
                    break;
                }
            }
        }
        let mut up_candidate: Option<u8> = None;
        for step in 1..=SEMITONES_PER_OCTAVE {
            let cand = midi_note.saturating_add(step);
            if cand <= MAX_MIDI_NOTE && self.contains_midi_note(cand)? {
                up_candidate = Some(cand);
                break;
            }
        }
        match bias {
            ScaleSnapBias::AlwaysDown => match down_candidate.or(up_candidate) {
                Some(n) => Ok(n),
                None => Ok(midi_note),
            },
            ScaleSnapBias::AlwaysUp => match up_candidate.or(down_candidate) {
                Some(n) => Ok(n),
                None => Ok(midi_note),
            },
            ScaleSnapBias::NearestPreferDown => match (down_candidate, up_candidate) {
                (Some(d), Some(u)) => {
                    let dist_d = midi_note - d;
                    let dist_u = u - midi_note;
                    if dist_d <= dist_u { Ok(d) } else { Ok(u) }
                }
                (Some(d), None) => Ok(d),
                (None, Some(u)) => Ok(u),
                (None, None) => Ok(midi_note),
            },
            ScaleSnapBias::NearestPreferUp => match (down_candidate, up_candidate) {
                (Some(d), Some(u)) => {
                    let dist_d = midi_note - d;
                    let dist_u = u - midi_note;
                    if dist_u <= dist_d { Ok(u) } else { Ok(d) }
                }
                (Some(d), None) => Ok(d),
                (None, Some(u)) => Ok(u),
                (None, None) => Ok(midi_note),
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HighlightColorToken {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub alpha_permille: u16,
}

impl HighlightColorToken {
    pub fn new(r: u8, g: u8, b: u8, alpha_permille: u16) -> Result<Self, ScaleFoldGhostError> {
        if alpha_permille > MAX_OPACITY_PERMILLE {
            return Err(ScaleFoldGhostError::InvalidOpacityPermille {
                value: alpha_permille,
            });
        }
        Ok(Self {
            r,
            g,
            b,
            alpha_permille,
        })
    }

    pub fn with_alpha(self, alpha_permille: u16) -> Result<Self, ScaleFoldGhostError> {
        Self::new(self.r, self.g, self.b, alpha_permille)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowHighlightRole {
    RootTone,
    ScaleFifth,
    InScaleTone,
    OutOfScaleWhiteKey,
    OutOfScaleBlackKey,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RowHighlightStyle {
    pub role: RowHighlightRole,
    pub in_scale: bool,
    pub scale_degree: Option<u8>,
    pub background: HighlightColorToken,
    pub show_degree_badge: bool,
    pub dimmed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScaleHighlightConfig {
    pub enabled: bool,
    pub highlight_root: bool,
    pub highlight_fifth: bool,
    pub dim_out_of_scale: bool,
    pub show_degree_badge: bool,
    pub out_of_scale_dim_permille: u16,
    pub root_color: HighlightColorToken,
    pub fifth_color: HighlightColorToken,
    pub in_scale_color: HighlightColorToken,
    pub out_white_color: HighlightColorToken,
    pub out_black_color: HighlightColorToken,
}

impl Default for ScaleHighlightConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            highlight_root: true,
            highlight_fifth: true,
            dim_out_of_scale: true,
            show_degree_badge: true,
            out_of_scale_dim_permille: 420,
            root_color: HighlightColorToken {
                r: 72,
                g: 132,
                b: 224,
                alpha_permille: 260,
            },
            fifth_color: HighlightColorToken {
                r: 86,
                g: 158,
                b: 196,
                alpha_permille: 180,
            },
            in_scale_color: HighlightColorToken {
                r: 58,
                g: 74,
                b: 96,
                alpha_permille: 140,
            },
            out_white_color: HighlightColorToken {
                r: 36,
                g: 39,
                b: 45,
                alpha_permille: 1000,
            },
            out_black_color: HighlightColorToken {
                r: 26,
                g: 28,
                b: 33,
                alpha_permille: 1000,
            },
        }
    }
}

impl ScaleHighlightConfig {
    pub fn validate(&self) -> Result<(), ScaleFoldGhostError> {
        let checks = [
            self.out_of_scale_dim_permille,
            self.root_color.alpha_permille,
            self.fifth_color.alpha_permille,
            self.in_scale_color.alpha_permille,
            self.out_white_color.alpha_permille,
            self.out_black_color.alpha_permille,
        ];
        for value in checks {
            if value > MAX_OPACITY_PERMILLE {
                return Err(ScaleFoldGhostError::InvalidOpacityPermille { value });
            }
        }
        Ok(())
    }

    pub fn classify_row(
        &self,
        scale: &ScaleDefinition,
        midi_note: u8,
    ) -> Result<RowHighlightStyle, ScaleFoldGhostError> {
        self.validate()?;
        scale.validate()?;
        let pc = PitchClass::from_midi(midi_note)?;
        if !self.enabled {
            let (role, background) = if pc.is_black_key() {
                (RowHighlightRole::OutOfScaleBlackKey, self.out_black_color)
            } else {
                (RowHighlightRole::OutOfScaleWhiteKey, self.out_white_color)
            };
            return Ok(RowHighlightStyle {
                role,
                in_scale: scale.contains_midi_note(midi_note)?,
                scale_degree: None,
                background,
                show_degree_badge: false,
                dimmed: false,
            });
        }
        let degree = scale.degree_of_midi_note(midi_note)?;
        let interval = scale.interval_from_root(midi_note)?;
        if let Some(deg) = degree {
            if self.highlight_root && interval == 0 {
                return Ok(RowHighlightStyle {
                    role: RowHighlightRole::RootTone,
                    in_scale: true,
                    scale_degree: Some(deg),
                    background: self.root_color,
                    show_degree_badge: self.show_degree_badge,
                    dimmed: false,
                });
            }
            if self.highlight_fifth && interval == 7 {
                return Ok(RowHighlightStyle {
                    role: RowHighlightRole::ScaleFifth,
                    in_scale: true,
                    scale_degree: Some(deg),
                    background: self.fifth_color,
                    show_degree_badge: self.show_degree_badge,
                    dimmed: false,
                });
            }
            return Ok(RowHighlightStyle {
                role: RowHighlightRole::InScaleTone,
                in_scale: true,
                scale_degree: Some(deg),
                background: self.in_scale_color,
                show_degree_badge: self.show_degree_badge,
                dimmed: false,
            });
        }
        let (role, base_bg) = if pc.is_black_key() {
            (RowHighlightRole::OutOfScaleBlackKey, self.out_black_color)
        } else {
            (RowHighlightRole::OutOfScaleWhiteKey, self.out_white_color)
        };
        let background = if self.dim_out_of_scale {
            HighlightColorToken {
                r: base_bg.r,
                g: base_bg.g,
                b: base_bg.b,
                alpha_permille: self.out_of_scale_dim_permille,
            }
        } else {
            base_bg
        };
        Ok(RowHighlightStyle {
            role,
            in_scale: false,
            scale_degree: None,
            background,
            show_degree_badge: false,
            dimmed: self.dim_out_of_scale,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoldMode {
    FullChromatic,
    ScaleOnly,
    UsedPitchesOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UsedPitchScope {
    ActiveTrackOnly,
    ActiveAndVisibleGhosts,
    ActiveAndSelectedGhosts,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FoldRowReason {
    Chromatic,
    InScale,
    UsedByActiveTrack,
    UsedByGhostTrack,
    OutOfScalePreserved,
    Pinned,
    EmptyFallback,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoldConfig {
    pub mode: FoldMode,
    pub min_midi_note: u8,
    pub max_midi_note: u8,
    pub include_out_of_scale_used_notes: bool,
    pub used_scope: UsedPitchScope,
    pub pinned_pitches: BTreeSet<u8>,
    pub row_height_px: u32,
    pub empty_fallback_to_center_octave: bool,
}

impl Default for FoldConfig {
    fn default() -> Self {
        Self {
            mode: FoldMode::FullChromatic,
            min_midi_note: 0,
            max_midi_note: MAX_MIDI_NOTE,
            include_out_of_scale_used_notes: true,
            used_scope: UsedPitchScope::ActiveAndVisibleGhosts,
            pinned_pitches: BTreeSet::new(),
            row_height_px: 18,
            empty_fallback_to_center_octave: true,
        }
    }
}

impl FoldConfig {
    pub fn validate(&self) -> Result<(), ScaleFoldGhostError> {
        if self.min_midi_note > MAX_MIDI_NOTE
            || self.max_midi_note > MAX_MIDI_NOTE
            || self.min_midi_note > self.max_midi_note
        {
            return Err(ScaleFoldGhostError::InvalidMidiRange {
                min_note: self.min_midi_note,
                max_note: self.max_midi_note,
            });
        }
        if self.row_height_px < MIN_ROW_HEIGHT_PX || self.row_height_px > MAX_ROW_HEIGHT_PX {
            return Err(ScaleFoldGhostError::InvalidRowHeight {
                height_px: self.row_height_px,
            });
        }
        for &note in &self.pinned_pitches {
            if note > MAX_MIDI_NOTE {
                return Err(ScaleFoldGhostError::InvalidMidiNote { midi_note: note });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoldRowEntry {
    pub visual_row: usize,
    pub midi_note: u8,
    pub y_top_px: u32,
    pub height_px: u32,
    pub reason: FoldRowReason,
    pub highlight: RowHighlightStyle,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoldRowMap {
    pub mode: FoldMode,
    pub row_height_px: u32,
    pub min_midi_note: u8,
    pub max_midi_note: u8,
    pub rows: Vec<FoldRowEntry>,
    pub note_to_row: BTreeMap<u8, usize>,
    pub row_to_note: Vec<u8>,
    pub hidden_notes: BTreeSet<u8>,
}

impl FoldRowMap {
    pub fn visual_row_for_note(&self, midi_note: u8) -> Option<usize> {
        self.note_to_row.get(&midi_note).copied()
    }

    pub fn note_for_visual_row(&self, visual_row: usize) -> Option<u8> {
        self.row_to_note.get(visual_row).copied()
    }

    pub fn total_height_px(&self) -> u32 {
        (self.rows.len() as u32).saturating_mul(self.row_height_px)
    }

    pub fn y_range_for_note(&self, midi_note: u8) -> Option<(u32, u32)> {
        let row = self.visual_row_for_note(midi_note)?;
        let entry = self.rows.get(row)?;
        Some((
            entry.y_top_px,
            entry.y_top_px.saturating_add(entry.height_px),
        ))
    }

    pub fn note_at_y_px(&self, y_px: u32) -> Option<u8> {
        if self.rows.is_empty() || self.row_height_px == 0 {
            return None;
        }
        let row = (y_px / self.row_height_px) as usize;
        self.note_for_visual_row(row)
    }

    pub fn step_visible_note(&self, current_note: u8, delta_rows: i32) -> Option<u8> {
        if self.rows.is_empty() {
            return None;
        }
        let start_row = if let Some(row) = self.visual_row_for_note(current_note) {
            row
        } else {
            let mut best_row = 0usize;
            let mut best_dist = u8::MAX;
            for (idx, &note) in self.row_to_note.iter().enumerate() {
                let dist = note.abs_diff(current_note);
                if dist < best_dist {
                    best_dist = dist;
                    best_row = idx;
                }
            }
            best_row
        };
        let max_idx = (self.rows.len() - 1) as i64;
        let target = (start_row as i64 + i64::from(delta_rows)).clamp(0, max_idx) as usize;
        self.note_for_visual_row(target)
    }

    pub fn compression_ratio_permille(&self) -> u16 {
        let full_span = usize::from(self.max_midi_note - self.min_midi_note) + 1;
        if full_span == 0 {
            return MAX_OPACITY_PERMILLE;
        }
        let scaled =
            (self.rows.len() as u64 * u64::from(MAX_OPACITY_PERMILLE)) / (full_span as u64);
        scaled.min(u64::from(MAX_OPACITY_PERMILLE)) as u16
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TrackRole {
    ActiveFocus,
    LinkedCompanion,
    SelectedReference,
    BackgroundTrack,
    MutedReference,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GhostTrackDescriptor {
    pub track_id: u64,
    pub name: String,
    pub role: TrackRole,
    pub base_color: HighlightColorToken,
    pub visible: bool,
    pub read_only: bool,
    pub priority: u16,
    pub opacity_override_permille: Option<u16>,
}

impl GhostTrackDescriptor {
    pub fn validate(&self) -> Result<(), ScaleFoldGhostError> {
        if self.name.trim().is_empty() {
            return Err(ScaleFoldGhostError::EmptyTrackName {
                track_id: self.track_id,
            });
        }
        if self.base_color.alpha_permille > MAX_OPACITY_PERMILLE {
            return Err(ScaleFoldGhostError::InvalidOpacityPermille {
                value: self.base_color.alpha_permille,
            });
        }
        if let Some(override_alpha) = self.opacity_override_permille {
            if override_alpha > MAX_OPACITY_PERMILLE {
                return Err(ScaleFoldGhostError::InvalidOpacityPermille {
                    value: override_alpha,
                });
            }
        }
        if self.role == TrackRole::ActiveFocus && self.read_only {
            return Err(ScaleFoldGhostError::ActiveTrackCannotBeReadOnly {
                track_id: self.track_id,
            });
        }
        if self.role != TrackRole::ActiveFocus && !self.read_only {
            return Err(ScaleFoldGhostError::GhostTrackMustBeReadOnly {
                track_id: self.track_id,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiNoteEvent {
    pub note_id: u64,
    pub track_id: u64,
    pub midi_note: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub velocity: u8,
    pub channel: u8,
}

impl MidiNoteEvent {
    pub fn validate(&self) -> Result<(), ScaleFoldGhostError> {
        if self.midi_note > MAX_MIDI_NOTE {
            return Err(ScaleFoldGhostError::InvalidMidiNote {
                midi_note: self.midi_note,
            });
        }
        if self.duration_ticks == 0 {
            return Err(ScaleFoldGhostError::InvalidNoteDuration {
                note_id: self.note_id,
            });
        }
        if self.velocity == 0 || self.velocity > MAX_MIDI_VELOCITY {
            return Err(ScaleFoldGhostError::InvalidMidiVelocity {
                velocity: self.velocity,
            });
        }
        if self.channel > MAX_MIDI_CHANNEL {
            return Err(ScaleFoldGhostError::InvalidMidiChannel {
                channel: self.channel,
            });
        }
        Ok(())
    }

    pub fn end_tick(&self) -> u64 {
        self.start_tick.saturating_add(self.duration_ticks)
    }

    pub fn overlaps_time(&self, other: &Self) -> bool {
        self.start_tick < other.end_tick() && other.start_tick < self.end_tick()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GhostOpacityPolicy {
    pub active_focus_permille: u16,
    pub linked_companion_permille: u16,
    pub selected_reference_permille: u16,
    pub background_track_permille: u16,
    pub muted_reference_permille: u16,
    pub depth_decay_per_layer_permille: u16,
    pub min_ghost_opacity_permille: u16,
    pub max_ghost_opacity_permille: u16,
    pub max_visible_ghost_tracks: usize,
}

impl Default for GhostOpacityPolicy {
    fn default() -> Self {
        Self {
            active_focus_permille: 1000,
            linked_companion_permille: 520,
            selected_reference_permille: 380,
            background_track_permille: 240,
            muted_reference_permille: 140,
            depth_decay_per_layer_permille: 45,
            min_ghost_opacity_permille: 90,
            max_ghost_opacity_permille: 700,
            max_visible_ghost_tracks: 16,
        }
    }
}

impl GhostOpacityPolicy {
    pub fn validate(&self) -> Result<(), ScaleFoldGhostError> {
        let values = [
            self.active_focus_permille,
            self.linked_companion_permille,
            self.selected_reference_permille,
            self.background_track_permille,
            self.muted_reference_permille,
            self.depth_decay_per_layer_permille,
            self.min_ghost_opacity_permille,
            self.max_ghost_opacity_permille,
        ];
        for value in values {
            if value > MAX_OPACITY_PERMILLE {
                return Err(ScaleFoldGhostError::InvalidOpacityPermille { value });
            }
        }
        if self.min_ghost_opacity_permille > self.max_ghost_opacity_permille {
            return Err(ScaleFoldGhostError::InvalidOpacityBounds {
                min_permille: self.min_ghost_opacity_permille,
                max_permille: self.max_ghost_opacity_permille,
            });
        }
        if self.max_visible_ghost_tracks == 0 {
            return Err(ScaleFoldGhostError::InvalidGhostTrackBudget {
                budget: self.max_visible_ghost_tracks,
            });
        }
        Ok(())
    }

    pub fn base_opacity_for_role(&self, role: TrackRole) -> u16 {
        match role {
            TrackRole::ActiveFocus => self.active_focus_permille,
            TrackRole::LinkedCompanion => self.linked_companion_permille,
            TrackRole::SelectedReference => self.selected_reference_permille,
            TrackRole::BackgroundTrack => self.background_track_permille,
            TrackRole::MutedReference => self.muted_reference_permille,
        }
    }

    pub fn resolve_ghost_opacity(&self, track: &GhostTrackDescriptor, overlap_layer: usize) -> u16 {
        let base = match track.opacity_override_permille {
            Some(val) => val,
            None => self.base_opacity_for_role(track.role),
        };
        let decay = (overlap_layer as u16).saturating_mul(self.depth_decay_per_layer_permille);
        let reduced = base.saturating_sub(decay);
        reduced.clamp(
            self.min_ghost_opacity_permille,
            self.max_ghost_opacity_permille,
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CollisionAvoidanceMode {
    None,
    VerticalSubLaneInset,
    PeekEdgeStrip,
    OutlineHaloOnly,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollisionAvoidanceConfig {
    pub mode: CollisionAvoidanceMode,
    pub min_visible_height_px: u32,
    pub inset_step_px: u32,
    pub max_stack_layers: usize,
    pub peek_strip_px: u32,
    pub active_note_always_on_top: bool,
}

impl Default for CollisionAvoidanceConfig {
    fn default() -> Self {
        Self {
            mode: CollisionAvoidanceMode::VerticalSubLaneInset,
            min_visible_height_px: 3,
            inset_step_px: 2,
            max_stack_layers: 4,
            peek_strip_px: 3,
            active_note_always_on_top: true,
        }
    }
}

impl CollisionAvoidanceConfig {
    pub fn validate(&self, row_height_px: u32) -> Result<(), ScaleFoldGhostError> {
        if self.min_visible_height_px == 0 || self.min_visible_height_px > row_height_px {
            return Err(ScaleFoldGhostError::InvalidCollisionConfig {
                detail: String::from("最小可见高度必须大于 0 且不超过行高"),
            });
        }
        if self.max_stack_layers == 0 {
            return Err(ScaleFoldGhostError::InvalidCollisionConfig {
                detail: String::from("最大重叠分层数必须至少为 1"),
            });
        }
        if self.peek_strip_px == 0 || self.peek_strip_px > row_height_px {
            return Err(ScaleFoldGhostError::InvalidCollisionConfig {
                detail: String::from("边缘露头提示条高度必须大于 0 且不超过行高"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderedNoteRect {
    pub note_id: u64,
    pub track_id: u64,
    pub midi_note: u8,
    pub visual_row: usize,
    pub start_tick: u64,
    pub end_tick: u64,
    pub y_top_px: u32,
    pub height_px: u32,
    pub z_index: u32,
    pub opacity_permille: u16,
    pub color: HighlightColorToken,
    pub is_ghost: bool,
    pub read_only: bool,
    pub outline_only: bool,
    pub overlap_layer: usize,
    pub occluded_by_active: bool,
    pub in_scale: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollisionSummary {
    pub active_note_count: usize,
    pub ghost_note_count: usize,
    pub occluded_ghost_count: usize,
    pub resolved_collision_count: usize,
    pub hidden_by_fold_count: usize,
    pub visible_ghost_track_ids: Vec<u64>,
    pub dropped_ghost_track_ids: Vec<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PianoRollRenderPlan {
    pub active_track_id: u64,
    pub scale: ScaleDefinition,
    pub fold_map: FoldRowMap,
    pub note_rects: Vec<RenderedNoteRect>,
    pub summary: CollisionSummary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DoubleClickJumpPolicy {
    Disabled,
    JumpToTopmostGhost,
    JumpIfUnoccludedOnly,
    JumpWithModifierOnly,
    CycleOverlappingGhosts,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ModifierKeys {
    pub alt: bool,
    pub ctrl: bool,
    pub shift: bool,
}

impl ModifierKeys {
    pub fn has_jump_modifier(self) -> bool {
        self.alt || self.ctrl
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoubleClickJumpConfig {
    pub policy: DoubleClickJumpPolicy,
    pub require_non_muted_track: bool,
    pub preserve_fold_mode: bool,
    pub preserve_scroll_anchor_note: bool,
    pub max_double_click_interval_ms: u32,
    pub hit_tolerance_ticks: u64,
    pub hit_tolerance_px: u32,
}

impl Default for DoubleClickJumpConfig {
    fn default() -> Self {
        Self {
            policy: DoubleClickJumpPolicy::JumpToTopmostGhost,
            require_non_muted_track: true,
            preserve_fold_mode: true,
            preserve_scroll_anchor_note: true,
            max_double_click_interval_ms: 350,
            hit_tolerance_ticks: 0,
            hit_tolerance_px: 1,
        }
    }
}

impl DoubleClickJumpConfig {
    pub fn validate(&self) -> Result<(), ScaleFoldGhostError> {
        if self.max_double_click_interval_ms < MIN_DOUBLE_CLICK_MS
            || self.max_double_click_interval_ms > MAX_DOUBLE_CLICK_MS
        {
            return Err(ScaleFoldGhostError::InvalidDoubleClickInterval {
                interval_ms: self.max_double_click_interval_ms,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DoubleClickQuery {
    pub tick: u64,
    pub y_px: u32,
    pub interval_ms: u32,
    pub modifiers: ModifierKeys,
    pub cycle_step: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JumpRejectReason {
    PolicyDisabled,
    IntervalTooLong,
    ModifierRequired,
    HitActiveTrackNote,
    NoGhostNoteHit,
    OccludedByActiveNote,
    TargetTrackMuted,
    AlreadyFocusTrack,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FocusJumpDecision {
    SwitchFocusTrack {
        from_track_id: u64,
        to_track_id: u64,
        hit_note_id: u64,
        anchor_midi_note: u8,
        candidate_track_ids: Vec<u64>,
        preserve_fold_mode: bool,
    },
    NoOp {
        reason: JumpRejectReason,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PianoRollScaleFoldGhostEngine {
    pub scale: ScaleDefinition,
    pub highlight_config: ScaleHighlightConfig,
    pub fold_config: FoldConfig,
    pub opacity_policy: GhostOpacityPolicy,
    pub collision_config: CollisionAvoidanceConfig,
    pub double_click_config: DoubleClickJumpConfig,
    pub active_track_id: u64,
    pub last_anchor_midi_note: Option<u8>,
    pub tracks: BTreeMap<u64, GhostTrackDescriptor>,
    pub notes: BTreeMap<u64, MidiNoteEvent>,
}

impl PianoRollScaleFoldGhostEngine {
    pub fn new(
        active_track: GhostTrackDescriptor,
        scale: ScaleDefinition,
    ) -> Result<Self, ScaleFoldGhostError> {
        scale.validate()?;
        if active_track.role != TrackRole::ActiveFocus {
            return Err(ScaleFoldGhostError::ActiveTrackMissing {
                track_id: active_track.track_id,
            });
        }
        active_track.validate()?;
        let active_track_id = active_track.track_id;
        let mut tracks = BTreeMap::new();
        tracks.insert(active_track_id, active_track);
        let engine = Self {
            scale,
            highlight_config: ScaleHighlightConfig::default(),
            fold_config: FoldConfig::default(),
            opacity_policy: GhostOpacityPolicy::default(),
            collision_config: CollisionAvoidanceConfig::default(),
            double_click_config: DoubleClickJumpConfig::default(),
            active_track_id,
            last_anchor_midi_note: None,
            tracks,
            notes: BTreeMap::new(),
        };
        engine.validate_all_configs()?;
        Ok(engine)
    }

    pub fn validate_all_configs(&self) -> Result<(), ScaleFoldGhostError> {
        self.scale.validate()?;
        self.highlight_config.validate()?;
        self.fold_config.validate()?;
        self.opacity_policy.validate()?;
        self.collision_config
            .validate(self.fold_config.row_height_px)?;
        self.double_click_config.validate()?;
        let active = self.tracks.get(&self.active_track_id).ok_or(
            ScaleFoldGhostError::ActiveTrackMissing {
                track_id: self.active_track_id,
            },
        )?;
        active.validate()?;
        Ok(())
    }

    pub fn register_ghost_track(
        &mut self,
        track: GhostTrackDescriptor,
    ) -> Result<(), ScaleFoldGhostError> {
        if self.tracks.contains_key(&track.track_id) {
            return Err(ScaleFoldGhostError::DuplicateTrackId {
                track_id: track.track_id,
            });
        }
        if track.role == TrackRole::ActiveFocus {
            return Err(ScaleFoldGhostError::GhostTrackMustBeReadOnly {
                track_id: track.track_id,
            });
        }
        track.validate()?;
        self.tracks.insert(track.track_id, track);
        Ok(())
    }

    pub fn remove_ghost_track(&mut self, track_id: u64) -> Result<(), ScaleFoldGhostError> {
        if track_id == self.active_track_id {
            return Err(ScaleFoldGhostError::CannotRemoveActiveTrack { track_id });
        }
        if self.tracks.remove(&track_id).is_none() {
            return Err(ScaleFoldGhostError::TrackNotFound { track_id });
        }
        let to_remove: Vec<u64> = self
            .notes
            .iter()
            .filter_map(|(&id, note)| {
                if note.track_id == track_id {
                    Some(id)
                } else {
                    None
                }
            })
            .collect();
        for id in to_remove {
            self.notes.remove(&id);
        }
        Ok(())
    }

    pub fn set_track_visible(
        &mut self,
        track_id: u64,
        visible: bool,
    ) -> Result<(), ScaleFoldGhostError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(ScaleFoldGhostError::TrackNotFound { track_id })?;
        track.visible = visible;
        Ok(())
    }

    pub fn set_active_track(&mut self, new_active_id: u64) -> Result<(), ScaleFoldGhostError> {
        if !self.tracks.contains_key(&new_active_id) {
            return Err(ScaleFoldGhostError::TrackNotFound {
                track_id: new_active_id,
            });
        }
        if new_active_id == self.active_track_id {
            return Ok(());
        }
        let old_active_id = self.active_track_id;
        if let Some(old_track) = self.tracks.get_mut(&old_active_id) {
            old_track.role = TrackRole::SelectedReference;
            old_track.read_only = true;
        }
        if let Some(new_track) = self.tracks.get_mut(&new_active_id) {
            new_track.role = TrackRole::ActiveFocus;
            new_track.read_only = false;
            new_track.visible = true;
        }
        self.active_track_id = new_active_id;
        Ok(())
    }

    pub fn upsert_note(&mut self, note: MidiNoteEvent) -> Result<(), ScaleFoldGhostError> {
        note.validate()?;
        if !self.tracks.contains_key(&note.track_id) {
            return Err(ScaleFoldGhostError::NoteTrackNotRegistered {
                note_id: note.note_id,
                track_id: note.track_id,
            });
        }
        self.notes.insert(note.note_id, note);
        Ok(())
    }

    pub fn remove_note(&mut self, note_id: u64) -> bool {
        self.notes.remove(&note_id).is_some()
    }

    pub fn set_scale(&mut self, scale: ScaleDefinition) -> Result<(), ScaleFoldGhostError> {
        scale.validate()?;
        self.scale = scale;
        Ok(())
    }

    pub fn set_highlight_config(
        &mut self,
        config: ScaleHighlightConfig,
    ) -> Result<(), ScaleFoldGhostError> {
        config.validate()?;
        self.highlight_config = config;
        Ok(())
    }

    pub fn set_fold_config(&mut self, config: FoldConfig) -> Result<(), ScaleFoldGhostError> {
        config.validate()?;
        self.collision_config.validate(config.row_height_px)?;
        self.fold_config = config;
        Ok(())
    }

    pub fn set_opacity_policy(
        &mut self,
        policy: GhostOpacityPolicy,
    ) -> Result<(), ScaleFoldGhostError> {
        policy.validate()?;
        self.opacity_policy = policy;
        Ok(())
    }

    pub fn set_collision_config(
        &mut self,
        config: CollisionAvoidanceConfig,
    ) -> Result<(), ScaleFoldGhostError> {
        config.validate(self.fold_config.row_height_px)?;
        self.collision_config = config;
        Ok(())
    }

    pub fn set_double_click_config(
        &mut self,
        config: DoubleClickJumpConfig,
    ) -> Result<(), ScaleFoldGhostError> {
        config.validate()?;
        self.double_click_config = config;
        Ok(())
    }

    fn partition_visible_ghost_tracks(&self) -> (Vec<u64>, Vec<u64>) {
        let mut candidates: Vec<(u8, u16, u64)> = self
            .tracks
            .values()
            .filter(|t| t.track_id != self.active_track_id && t.visible)
            .map(|t| (role_sort_rank(t.role), t.priority, t.track_id))
            .collect();
        candidates.sort();
        let budget = self.opacity_policy.max_visible_ghost_tracks;
        let mut visible_ids = Vec::new();
        let mut dropped_ids = Vec::new();
        for (idx, (_, _, track_id)) in candidates.into_iter().enumerate() {
            if idx < budget {
                visible_ids.push(track_id);
            } else {
                dropped_ids.push(track_id);
            }
        }
        (visible_ids, dropped_ids)
    }

    fn collect_used_pitches(
        &self,
        visible_ghost_ids: &BTreeSet<u64>,
    ) -> (BTreeSet<u8>, BTreeSet<u8>) {
        let mut active_pitches = BTreeSet::new();
        let mut ghost_pitches = BTreeSet::new();
        for note in self.notes.values() {
            if note.track_id == self.active_track_id {
                active_pitches.insert(note.midi_note);
            } else if visible_ghost_ids.contains(&note.track_id) {
                match self.fold_config.used_scope {
                    UsedPitchScope::ActiveTrackOnly => {}
                    UsedPitchScope::ActiveAndVisibleGhosts => {
                        ghost_pitches.insert(note.midi_note);
                    }
                    UsedPitchScope::ActiveAndSelectedGhosts => {
                        if let Some(track) = self.tracks.get(&note.track_id) {
                            if matches!(
                                track.role,
                                TrackRole::LinkedCompanion | TrackRole::SelectedReference
                            ) {
                                ghost_pitches.insert(note.midi_note);
                            }
                        }
                    }
                }
            }
        }
        (active_pitches, ghost_pitches)
    }

    pub fn build_fold_map(&self) -> Result<FoldRowMap, ScaleFoldGhostError> {
        self.validate_all_configs()?;
        let (visible_ghost_vec, _) = self.partition_visible_ghost_tracks();
        let visible_ghost_set: BTreeSet<u64> = visible_ghost_vec.into_iter().collect();
        let (active_used, ghost_used) = self.collect_used_pitches(&visible_ghost_set);

        let mut selected: BTreeMap<u8, FoldRowReason> = BTreeMap::new();
        for midi_note in self.fold_config.min_midi_note..=self.fold_config.max_midi_note {
            let in_scale = self.scale.contains_midi_note(midi_note)?;
            let is_pinned = self.fold_config.pinned_pitches.contains(&midi_note);
            let used_active = active_used.contains(&midi_note);
            let used_ghost = ghost_used.contains(&midi_note);

            match self.fold_config.mode {
                FoldMode::FullChromatic => {
                    let reason = if is_pinned {
                        FoldRowReason::Pinned
                    } else {
                        FoldRowReason::Chromatic
                    };
                    selected.insert(midi_note, reason);
                }
                FoldMode::ScaleOnly => {
                    if in_scale {
                        selected.insert(midi_note, FoldRowReason::InScale);
                    } else if is_pinned {
                        selected.insert(midi_note, FoldRowReason::Pinned);
                    } else if self.fold_config.include_out_of_scale_used_notes
                        && (used_active || used_ghost)
                    {
                        selected.insert(midi_note, FoldRowReason::OutOfScalePreserved);
                    }
                }
                FoldMode::UsedPitchesOnly => {
                    if used_active {
                        selected.insert(midi_note, FoldRowReason::UsedByActiveTrack);
                    } else if used_ghost {
                        selected.insert(midi_note, FoldRowReason::UsedByGhostTrack);
                    } else if is_pinned {
                        selected.insert(midi_note, FoldRowReason::Pinned);
                    }
                }
            }
        }

        if selected.is_empty() && self.fold_config.empty_fallback_to_center_octave {
            let base = DEFAULT_FALLBACK_OCTAVE_BASE.clamp(
                self.fold_config.min_midi_note,
                self.fold_config.max_midi_note,
            );
            let octave_start = (base / SEMITONES_PER_OCTAVE) * SEMITONES_PER_OCTAVE;
            let octave_end = octave_start
                .saturating_add(SEMITONES_PER_OCTAVE - 1)
                .min(self.fold_config.max_midi_note);
            for note in octave_start.max(self.fold_config.min_midi_note)..=octave_end {
                if self.scale.contains_midi_note(note)? {
                    selected.insert(note, FoldRowReason::EmptyFallback);
                }
            }
            if selected.is_empty() {
                selected.insert(base, FoldRowReason::EmptyFallback);
            }
        }

        let mut rows = Vec::with_capacity(selected.len());
        let mut note_to_row = BTreeMap::new();
        let mut row_to_note = Vec::with_capacity(selected.len());
        let mut hidden_notes = BTreeSet::new();

        for midi_note in self.fold_config.min_midi_note..=self.fold_config.max_midi_note {
            if !selected.contains_key(&midi_note) {
                hidden_notes.insert(midi_note);
            }
        }

        for (&midi_note, &reason) in selected.iter().rev() {
            let visual_row = rows.len();
            let y_top_px = (visual_row as u32).saturating_mul(self.fold_config.row_height_px);
            let highlight = self.highlight_config.classify_row(&self.scale, midi_note)?;
            rows.push(FoldRowEntry {
                visual_row,
                midi_note,
                y_top_px,
                height_px: self.fold_config.row_height_px,
                reason,
                highlight,
            });
            note_to_row.insert(midi_note, visual_row);
            row_to_note.push(midi_note);
        }

        Ok(FoldRowMap {
            mode: self.fold_config.mode,
            row_height_px: self.fold_config.row_height_px,
            min_midi_note: self.fold_config.min_midi_note,
            max_midi_note: self.fold_config.max_midi_note,
            rows,
            note_to_row,
            row_to_note,
            hidden_notes,
        })
    }

    pub fn build_render_plan(&self) -> Result<PianoRollRenderPlan, ScaleFoldGhostError> {
        self.validate_all_configs()?;
        let fold_map = self.build_fold_map()?;
        let (visible_ghost_track_ids, dropped_ghost_track_ids) =
            self.partition_visible_ghost_tracks();
        let ghost_rank_map: BTreeMap<u64, usize> = visible_ghost_track_ids
            .iter()
            .enumerate()
            .map(|(idx, &id)| (id, idx))
            .collect();

        let mut notes_by_pitch: BTreeMap<u8, Vec<MidiNoteEvent>> = BTreeMap::new();
        let mut hidden_by_fold_count = 0usize;
        for &note in self.notes.values() {
            let is_active = note.track_id == self.active_track_id;
            let is_visible_ghost = ghost_rank_map.contains_key(&note.track_id);
            if !is_active && !is_visible_ghost {
                continue;
            }
            if fold_map.visual_row_for_note(note.midi_note).is_none() {
                hidden_by_fold_count += 1;
                continue;
            }
            notes_by_pitch.entry(note.midi_note).or_default().push(note);
        }

        let mut note_rects = Vec::new();
        let mut active_note_count = 0usize;
        let mut ghost_note_count = 0usize;
        let mut occluded_ghost_count = 0usize;
        let mut resolved_collision_count = 0usize;

        for (midi_note, pitch_notes) in notes_by_pitch {
            let Some(visual_row) = fold_map.visual_row_for_note(midi_note) else {
                continue;
            };
            let row_entry = &fold_map.rows[visual_row];
            let in_scale = self.scale.contains_midi_note(midi_note)?;

            let mut active_notes: Vec<MidiNoteEvent> = Vec::new();
            let mut ghost_notes: Vec<MidiNoteEvent> = Vec::new();
            for note in pitch_notes {
                if note.track_id == self.active_track_id {
                    active_notes.push(note);
                } else {
                    ghost_notes.push(note);
                }
            }
            active_notes.sort_by_key(|n| (n.start_tick, n.note_id));
            ghost_notes.sort_by_key(|n| {
                let rank = match ghost_rank_map.get(&n.track_id) {
                    Some(&r) => r,
                    None => usize::MAX,
                };
                (rank, n.start_tick, n.note_id)
            });

            let mut active_rects_for_pitch = Vec::with_capacity(active_notes.len());
            for (idx, note) in active_notes.iter().enumerate() {
                let Some(track) = self.tracks.get(&note.track_id) else {
                    continue;
                };
                let opacity = self.opacity_policy.active_focus_permille;
                let color = track.base_color.with_alpha(opacity)?;
                let z_base = if self.collision_config.active_note_always_on_top {
                    10_000u32
                } else {
                    1_000u32
                };
                active_rects_for_pitch.push(RenderedNoteRect {
                    note_id: note.note_id,
                    track_id: note.track_id,
                    midi_note: note.midi_note,
                    visual_row,
                    start_tick: note.start_tick,
                    end_tick: note.end_tick(),
                    y_top_px: row_entry.y_top_px,
                    height_px: row_entry.height_px,
                    z_index: z_base.saturating_add(idx as u32),
                    opacity_permille: opacity,
                    color,
                    is_ghost: false,
                    read_only: false,
                    outline_only: false,
                    overlap_layer: 0,
                    occluded_by_active: false,
                    in_scale,
                });
                active_note_count += 1;
            }

            let mut placed_ghosts: Vec<(MidiNoteEvent, usize)> = Vec::new();
            let mut ghost_rects_for_pitch = Vec::with_capacity(ghost_notes.len());

            for note in ghost_notes {
                let Some(track) = self.tracks.get(&note.track_id) else {
                    continue;
                };
                let occluded_by_active = active_notes.iter().any(|a| a.overlaps_time(&note));
                let mut used_layers = BTreeSet::new();
                for (prev_note, prev_layer) in &placed_ghosts {
                    if prev_note.overlaps_time(&note) {
                        used_layers.insert(*prev_layer);
                    }
                }
                let mut overlap_layer = 0usize;
                while used_layers.contains(&overlap_layer) {
                    overlap_layer += 1;
                }
                let clamped_layer = overlap_layer.min(self.collision_config.max_stack_layers - 1);
                let has_collision = occluded_by_active || overlap_layer > 0;
                if occluded_by_active {
                    occluded_ghost_count += 1;
                }
                if has_collision {
                    resolved_collision_count += 1;
                }

                let effective_layer = if occluded_by_active {
                    clamped_layer.saturating_add(1)
                } else {
                    clamped_layer
                };
                let opacity = self
                    .opacity_policy
                    .resolve_ghost_opacity(track, effective_layer);
                let color = track.base_color.with_alpha(opacity)?;

                let (y_top_px, height_px, outline_only) = resolve_ghost_geometry(
                    row_entry.y_top_px,
                    row_entry.height_px,
                    clamped_layer,
                    occluded_by_active,
                    has_collision,
                    &self.collision_config,
                );

                let rank = match ghost_rank_map.get(&note.track_id) {
                    Some(&r) => r as u32,
                    None => 0,
                };
                let z_index = 5_000u32
                    .saturating_sub(rank.saturating_mul(16))
                    .saturating_sub(clamped_layer as u32);

                ghost_rects_for_pitch.push(RenderedNoteRect {
                    note_id: note.note_id,
                    track_id: note.track_id,
                    midi_note: note.midi_note,
                    visual_row,
                    start_tick: note.start_tick,
                    end_tick: note.end_tick(),
                    y_top_px,
                    height_px,
                    z_index,
                    opacity_permille: opacity,
                    color,
                    is_ghost: true,
                    read_only: true,
                    outline_only,
                    overlap_layer: clamped_layer,
                    occluded_by_active,
                    in_scale,
                });
                placed_ghosts.push((note, overlap_layer));
                ghost_note_count += 1;
            }

            note_rects.extend(ghost_rects_for_pitch);
            note_rects.extend(active_rects_for_pitch);
        }

        note_rects.sort_by_key(|r| (r.z_index, r.visual_row, r.start_tick, r.note_id));

        Ok(PianoRollRenderPlan {
            active_track_id: self.active_track_id,
            scale: self.scale,
            fold_map,
            note_rects,
            summary: CollisionSummary {
                active_note_count,
                ghost_note_count,
                occluded_ghost_count,
                resolved_collision_count,
                hidden_by_fold_count,
                visible_ghost_track_ids,
                dropped_ghost_track_ids,
            },
        })
    }

    pub fn evaluate_double_click(
        &self,
        query: &DoubleClickQuery,
    ) -> Result<FocusJumpDecision, ScaleFoldGhostError> {
        self.validate_all_configs()?;
        if self.double_click_config.policy == DoubleClickJumpPolicy::Disabled {
            return Ok(FocusJumpDecision::NoOp {
                reason: JumpRejectReason::PolicyDisabled,
            });
        }
        if query.interval_ms > self.double_click_config.max_double_click_interval_ms {
            return Ok(FocusJumpDecision::NoOp {
                reason: JumpRejectReason::IntervalTooLong,
            });
        }
        if self.double_click_config.policy == DoubleClickJumpPolicy::JumpWithModifierOnly
            && !query.modifiers.has_jump_modifier()
        {
            return Ok(FocusJumpDecision::NoOp {
                reason: JumpRejectReason::ModifierRequired,
            });
        }

        let plan = self.build_render_plan()?;
        let tol_t = self.double_click_config.hit_tolerance_ticks;
        let tol_y = self.double_click_config.hit_tolerance_px;

        let mut hit_active = false;
        let mut hit_ghosts: Vec<&RenderedNoteRect> = Vec::new();

        for rect in &plan.note_rects {
            let tick_min = rect.start_tick.saturating_sub(tol_t);
            let tick_max = rect.end_tick.saturating_add(tol_t);
            let y_min = rect.y_top_px.saturating_sub(tol_y);
            let y_max = rect
                .y_top_px
                .saturating_add(rect.height_px)
                .saturating_add(tol_y);
            let hit_x = query.tick >= tick_min && query.tick < tick_max;
            let hit_y = query.y_px >= y_min && query.y_px < y_max;
            if hit_x && hit_y {
                if rect.is_ghost {
                    hit_ghosts.push(rect);
                } else {
                    hit_active = true;
                }
            }
        }

        if hit_ghosts.is_empty() {
            if hit_active {
                return Ok(FocusJumpDecision::NoOp {
                    reason: JumpRejectReason::HitActiveTrackNote,
                });
            }
            return Ok(FocusJumpDecision::NoOp {
                reason: JumpRejectReason::NoGhostNoteHit,
            });
        }

        hit_ghosts.sort_by(|a, b| {
            b.z_index
                .cmp(&a.z_index)
                .then_with(|| a.track_id.cmp(&b.track_id))
                .then_with(|| a.note_id.cmp(&b.note_id))
        });

        if self.double_click_config.policy == DoubleClickJumpPolicy::JumpIfUnoccludedOnly {
            let any_unoccluded = hit_ghosts.iter().any(|g| !g.occluded_by_active);
            if hit_active || !any_unoccluded {
                return Ok(FocusJumpDecision::NoOp {
                    reason: JumpRejectReason::OccludedByActiveNote,
                });
            }
            hit_ghosts.retain(|g| !g.occluded_by_active);
        }

        let mut filtered: Vec<&RenderedNoteRect> = Vec::new();
        let mut saw_muted = false;
        for rect in hit_ghosts {
            if let Some(track) = self.tracks.get(&rect.track_id) {
                if self.double_click_config.require_non_muted_track
                    && track.role == TrackRole::MutedReference
                {
                    saw_muted = true;
                    continue;
                }
                filtered.push(rect);
            }
        }

        if filtered.is_empty() {
            if saw_muted {
                return Ok(FocusJumpDecision::NoOp {
                    reason: JumpRejectReason::TargetTrackMuted,
                });
            }
            return Ok(FocusJumpDecision::NoOp {
                reason: JumpRejectReason::NoGhostNoteHit,
            });
        }

        let mut unique_tracks = Vec::new();
        let mut seen = BTreeSet::new();
        for rect in &filtered {
            if seen.insert(rect.track_id) {
                unique_tracks.push(rect.track_id);
            }
        }

        let chosen = match self.double_click_config.policy {
            DoubleClickJumpPolicy::CycleOverlappingGhosts => {
                let target_track = unique_tracks[query.cycle_step % unique_tracks.len()];
                match filtered
                    .iter()
                    .copied()
                    .find(|r| r.track_id == target_track)
                {
                    Some(found) => found,
                    None => filtered[0],
                }
            }
            _ => filtered[0],
        };

        if chosen.track_id == self.active_track_id {
            return Ok(FocusJumpDecision::NoOp {
                reason: JumpRejectReason::AlreadyFocusTrack,
            });
        }

        Ok(FocusJumpDecision::SwitchFocusTrack {
            from_track_id: self.active_track_id,
            to_track_id: chosen.track_id,
            hit_note_id: chosen.note_id,
            anchor_midi_note: chosen.midi_note,
            candidate_track_ids: unique_tracks,
            preserve_fold_mode: self.double_click_config.preserve_fold_mode,
        })
    }

    pub fn handle_double_click_and_switch(
        &mut self,
        query: &DoubleClickQuery,
    ) -> Result<FocusJumpDecision, ScaleFoldGhostError> {
        let decision = self.evaluate_double_click(query)?;
        if let FocusJumpDecision::SwitchFocusTrack {
            to_track_id,
            anchor_midi_note,
            ..
        } = &decision
        {
            self.set_active_track(*to_track_id)?;
            if self.double_click_config.preserve_scroll_anchor_note {
                self.last_anchor_midi_note = Some(*anchor_midi_note);
            }
        }
        Ok(decision)
    }

    pub fn plan_fingerprint(&self, plan: &PianoRollRenderPlan) -> String {
        let mut hash = FNV_OFFSET_BASIS;
        fnv1a_mix_u64(&mut hash, plan.active_track_id);
        fnv1a_mix_u64(&mut hash, u64::from(plan.scale.root.semitone()));
        fnv1a_mix_u64(
            &mut hash,
            match plan.scale.interval_mask() {
                Ok(mask) => u64::from(mask),
                Err(_) => 0,
            },
        );
        fnv1a_mix_u64(&mut hash, plan.fold_map.rows.len() as u64);
        for row in &plan.fold_map.rows {
            fnv1a_mix_u64(&mut hash, u64::from(row.midi_note));
            fnv1a_mix_u64(&mut hash, u64::from(row.y_top_px));
        }
        for rect in &plan.note_rects {
            fnv1a_mix_u64(&mut hash, rect.note_id);
            fnv1a_mix_u64(&mut hash, rect.track_id);
            fnv1a_mix_u64(&mut hash, u64::from(rect.y_top_px));
            fnv1a_mix_u64(&mut hash, u64::from(rect.height_px));
            fnv1a_mix_u64(&mut hash, u64::from(rect.z_index));
            fnv1a_mix_u64(&mut hash, u64::from(rect.opacity_permille));
            fnv1a_mix_u64(&mut hash, u64::from(rect.outline_only));
        }
        format!("pr-sfg-v1:{:016x}", hash)
    }
}

fn role_sort_rank(role: TrackRole) -> u8 {
    match role {
        TrackRole::ActiveFocus => 0,
        TrackRole::LinkedCompanion => 1,
        TrackRole::SelectedReference => 2,
        TrackRole::BackgroundTrack => 3,
        TrackRole::MutedReference => 4,
    }
}

fn resolve_ghost_geometry(
    row_y_top: u32,
    row_height: u32,
    layer: usize,
    occluded_by_active: bool,
    has_collision: bool,
    config: &CollisionAvoidanceConfig,
) -> (u32, u32, bool) {
    if !has_collision {
        return (row_y_top, row_height, false);
    }
    match config.mode {
        CollisionAvoidanceMode::None => (row_y_top, row_height, false),
        CollisionAvoidanceMode::VerticalSubLaneInset => {
            let depth = (layer as u32).saturating_add(u32::from(occluded_by_active));
            let inset = depth.saturating_mul(config.inset_step_px);
            let max_inset = row_height.saturating_sub(config.min_visible_height_px);
            let applied = inset.min(max_inset);
            let y_top = row_y_top.saturating_add(applied);
            let height = row_height
                .saturating_sub(applied)
                .max(config.min_visible_height_px);
            (y_top, height, false)
        }
        CollisionAvoidanceMode::PeekEdgeStrip => {
            if occluded_by_active {
                let strip = config.peek_strip_px.min(row_height);
                let offset =
                    ((layer as u32).saturating_mul(strip)).min(row_height.saturating_sub(strip));
                (row_y_top.saturating_add(offset), strip, false)
            } else {
                let inset = (layer as u32)
                    .saturating_mul(config.inset_step_px)
                    .min(row_height.saturating_sub(config.min_visible_height_px));
                (
                    row_y_top.saturating_add(inset),
                    row_height
                        .saturating_sub(inset)
                        .max(config.min_visible_height_px),
                    false,
                )
            }
        }
        CollisionAvoidanceMode::OutlineHaloOnly => (row_y_top, row_height, true),
    }
}

fn fnv1a_mix_u64(hash: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

#[cfg(test)]
mod tests;
