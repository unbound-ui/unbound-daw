use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_MIDI_PITCH: u8 = 127;
const PITCH_CLASS_COUNT: u8 = 12;
const FULL_CHROMATIC_MASK: u16 = 0x0FFF;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RgbaColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl RgbaColor {
    pub fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub fn with_alpha(self, a: u8) -> Self {
        Self { a, ..self }
    }

    pub fn blend_over(self, backdrop: Self) -> Self {
        let fg_a = u32::from(self.a);
        let bg_a = u32::from(backdrop.a);
        let inv_fg = 255 - fg_a;
        let out_a = fg_a + ((bg_a * inv_fg + 127) / 255);
        if out_a == 0 {
            return Self::new(0, 0, 0, 0);
        }
        let blend_channel = |fg: u8, bg: u8| -> u8 {
            let num = u32::from(fg) * fg_a * 255 + u32::from(bg) * bg_a * inv_fg;
            let den = out_a * 255;
            ((num + den / 2) / den).min(255) as u8
        };
        Self::new(
            blend_channel(self.r, backdrop.r),
            blend_channel(self.g, backdrop.g),
            blend_channel(self.b, backdrop.b),
            out_a.min(255) as u8,
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ScaleHighlightFoldError {
    InvalidPitchClass {
        value: u8,
    },
    InvalidMidiPitch {
        pitch: u8,
    },
    InvalidPitchRange {
        min_pitch: u8,
        max_pitch: u8,
    },
    EmptyScaleMask,
    InvalidScaleMask {
        mask: u16,
    },
    InvalidChordMask {
        chord_mask: u16,
        scale_mask: u16,
    },
    EmptyCustomPitchSet,
    InvalidRowHeight {
        height_px: f32,
    },
    InvalidViewportRange {
        top_px: f32,
        height_px: f32,
    },
    InvalidRegionTicks {
        start_tick: u64,
        end_tick: u64,
    },
    OverlappingScaleRegions {
        first_end_tick: u64,
        second_start_tick: u64,
    },
    PitchBlockedByScaleLock {
        pitch: u8,
    },
    EmptyPresetName,
    PresetNotFound {
        name: String,
    },
    DuplicateDrumPadPitch {
        pitch: u8,
    },
    EmptyDrumPadLabel {
        pitch: u8,
    },
    InvalidVelocityRange {
        min_velocity: u8,
        max_velocity: u8,
    },
    InvalidSelectedCount {
        selected_count: u32,
        note_count: u32,
    },
}

impl ScaleHighlightFoldError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidPitchClass { value } => {
                format!("无效的音级编号：{value}，合法范围为 0 到 11")
            }
            Self::InvalidMidiPitch { pitch } => {
                format!("无效的 MIDI 音高：{pitch}，合法范围为 0 到 127")
            }
            Self::InvalidPitchRange {
                min_pitch,
                max_pitch,
            } => {
                format!("无效的音高区间：最低音高 {min_pitch} 不能大于最高音高 {max_pitch}")
            }
            Self::EmptyScaleMask => "自定义音阶掩码不能为空，至少需要包含主音".to_string(),
            Self::InvalidScaleMask { mask } => {
                format!("无效的音阶掩码：0x{mask:04X}，必须位于 12 位范围内且包含主音位")
            }
            Self::InvalidChordMask {
                chord_mask,
                scale_mask,
            } => format!(
                "无效的和弦音掩码：0x{chord_mask:04X} 必须是音阶掩码 0x{scale_mask:04X} 的子集"
            ),
            Self::EmptyCustomPitchSet => "自定义音高折叠集合不能为空".to_string(),
            Self::InvalidRowHeight { height_px } => {
                format!("无效的行高：{height_px}，行高必须为大于 0 的有限数值")
            }
            Self::InvalidViewportRange { top_px, height_px } => {
                format!("无效的视口范围：起始偏移 {top_px} 或视口高度 {height_px} 不合法")
            }
            Self::InvalidRegionTicks {
                start_tick,
                end_tick,
            } => format!("无效的音阶区间刻范围：起始刻 {start_tick} 必须严格小于结束刻 {end_tick}"),
            Self::OverlappingScaleRegions {
                first_end_tick,
                second_start_tick,
            } => format!(
                "音阶区间存在重叠：前序区间结束于 {first_end_tick}，后续区间开始于 {second_start_tick}"
            ),
            Self::PitchBlockedByScaleLock { pitch } => {
                format!("音阶锁定已拦截调外音高：{pitch}")
            }
            Self::EmptyPresetName => "高亮主题预设名称不能为空".to_string(),
            Self::PresetNotFound { name } => format!("未找到指定的高亮主题预设：{name}"),
            Self::DuplicateDrumPadPitch { pitch } => {
                format!("鼓垫映射中存在重复的 MIDI 音高：{pitch}")
            }
            Self::EmptyDrumPadLabel { pitch } => {
                format!("鼓垫映射中音高 {pitch} 的名称不能为空")
            }
            Self::InvalidVelocityRange {
                min_velocity,
                max_velocity,
            } => {
                format!("无效的力度范围：最小力度 {min_velocity} 与最大力度 {max_velocity} 不合法")
            }
            Self::InvalidSelectedCount {
                selected_count,
                note_count,
            } => format!("无效的选中音符数：选中数 {selected_count} 不能大于总音符数 {note_count}"),
        }
    }
}

impl fmt::Display for ScaleHighlightFoldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for ScaleHighlightFoldError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PitchClass(u8);

impl PitchClass {
    pub fn new(value: u8) -> Result<Self, ScaleHighlightFoldError> {
        if value >= PITCH_CLASS_COUNT {
            return Err(ScaleHighlightFoldError::InvalidPitchClass { value });
        }
        Ok(Self(value))
    }

    pub fn from_midi(pitch: u8) -> Result<Self, ScaleHighlightFoldError> {
        validate_midi_pitch(pitch)?;
        Ok(Self(pitch % PITCH_CLASS_COUNT))
    }

    pub fn value(self) -> u8 {
        self.0
    }

    pub fn transpose_semitones(self, semitones: i32) -> Self {
        let shifted = (i32::from(self.0) + semitones).rem_euclid(i32::from(PITCH_CLASS_COUNT));
        Self(shifted as u8)
    }

    pub fn interval_from(self, root: Self) -> u8 {
        (self.0 + PITCH_CLASS_COUNT - root.0) % PITCH_CLASS_COUNT
    }

    pub fn name_sharp(self) -> &'static str {
        match self.0 {
            0 => "C",
            1 => "C#",
            2 => "D",
            3 => "D#",
            4 => "E",
            5 => "F",
            6 => "F#",
            7 => "G",
            8 => "G#",
            9 => "A",
            10 => "A#",
            _ => "B",
        }
    }

    pub fn name_flat(self) -> &'static str {
        match self.0 {
            0 => "C",
            1 => "Db",
            2 => "D",
            3 => "Eb",
            4 => "E",
            5 => "F",
            6 => "Gb",
            7 => "G",
            8 => "Ab",
            9 => "A",
            10 => "Bb",
            _ => "B",
        }
    }

    pub fn name_with_preference(self, use_flats: bool) -> &'static str {
        if use_flats {
            self.name_flat()
        } else {
            self.name_sharp()
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AccidentalPreference {
    Sharp,
    Flat,
    AutoByKey,
}

pub fn validate_midi_pitch(pitch: u8) -> Result<(), ScaleHighlightFoldError> {
    if pitch > MAX_MIDI_PITCH {
        return Err(ScaleHighlightFoldError::InvalidMidiPitch { pitch });
    }
    Ok(())
}

pub fn is_black_key(pitch: u8) -> Result<bool, ScaleHighlightFoldError> {
    let pc = PitchClass::from_midi(pitch)?;
    Ok(matches!(pc.value(), 1 | 3 | 6 | 8 | 10))
}

pub fn should_use_flats_for_key(root: PitchClass, is_minor_like: bool) -> bool {
    if is_minor_like {
        matches!(root.value(), 0 | 2 | 3 | 5 | 7 | 8 | 10)
    } else {
        matches!(root.value(), 1 | 3 | 5 | 6 | 8 | 10)
    }
}

pub fn format_midi_note_name(
    pitch: u8,
    preference: AccidentalPreference,
    key_root: PitchClass,
    is_minor_like: bool,
) -> Result<String, ScaleHighlightFoldError> {
    let pc = PitchClass::from_midi(pitch)?;
    let octave = i32::from(pitch / PITCH_CLASS_COUNT) - 1;
    let use_flats = match preference {
        AccidentalPreference::Sharp => false,
        AccidentalPreference::Flat => true,
        AccidentalPreference::AutoByKey => should_use_flats_for_key(key_root, is_minor_like),
    };
    Ok(format!("{}{octave}", pc.name_with_preference(use_flats)))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ScaleTemplate {
    Major,
    NaturalMinor,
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
    DiminishedWholeHalf,
    Chromatic,
    Custom(u16),
}

impl ScaleTemplate {
    pub fn interval_mask(self) -> u16 {
        match self {
            Self::Major => 0b1010_1011_0101,
            Self::NaturalMinor => 0b0101_1010_1101,
            Self::HarmonicMinor => 0b1001_1010_1101,
            Self::MelodicMinor => 0b1010_1010_1101,
            Self::Dorian => 0b0110_1010_1101,
            Self::Phrygian => 0b0101_1010_1011,
            Self::Lydian => 0b1010_1101_0101,
            Self::Mixolydian => 0b0110_1011_0101,
            Self::Locrian => 0b0101_0110_1011,
            Self::MajorPentatonic => 0b0010_1001_0101,
            Self::MinorPentatonic => 0b0100_1010_1001,
            Self::Blues => 0b0100_1110_1001,
            Self::WholeTone => 0b0101_0101_0101,
            Self::DiminishedHalfWhole => 0b0110_1101_1011,
            Self::DiminishedWholeHalf => 0b1011_0110_1101,
            Self::Chromatic => FULL_CHROMATIC_MASK,
            Self::Custom(mask) => mask,
        }
    }

    pub fn default_chord_mask(self) -> u16 {
        let mask = self.interval_mask();
        let triad_candidate = match self {
            Self::NaturalMinor
            | Self::HarmonicMinor
            | Self::MelodicMinor
            | Self::Dorian
            | Self::Phrygian
            | Self::MinorPentatonic
            | Self::Blues => 0b0000_1000_1001,
            Self::Locrian | Self::DiminishedHalfWhole | Self::DiminishedWholeHalf => {
                0b0000_0100_1001
            }
            Self::WholeTone => 0b0001_0001_0001,
            Self::Major
            | Self::Lydian
            | Self::Mixolydian
            | Self::MajorPentatonic
            | Self::Chromatic => 0b0000_1001_0001,
            Self::Custom(_) => {
                let mut picked = 0b0000_0000_0001u16;
                if (mask & (1 << 4)) != 0 {
                    picked |= 1 << 4;
                } else if (mask & (1 << 3)) != 0 {
                    picked |= 1 << 3;
                }
                if (mask & (1 << 7)) != 0 {
                    picked |= 1 << 7;
                } else if (mask & (1 << 6)) != 0 {
                    picked |= 1 << 6;
                }
                picked
            }
        };
        triad_candidate & mask
    }

    pub fn is_minor_like(self) -> bool {
        matches!(
            self,
            Self::NaturalMinor
                | Self::HarmonicMinor
                | Self::MelodicMinor
                | Self::Dorian
                | Self::Phrygian
                | Self::Locrian
                | Self::MinorPentatonic
                | Self::Blues
        )
    }

    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Major => "自然大调",
            Self::NaturalMinor => "自然小调",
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
            Self::WholeTone => "全音音阶",
            Self::DiminishedHalfWhole => "半全减音阶",
            Self::DiminishedWholeHalf => "全半减音阶",
            Self::Chromatic => "半音阶",
            Self::Custom(_) => "自定义音阶",
        }
    }

    pub fn degree_count(self) -> usize {
        (self.interval_mask() & FULL_CHROMATIC_MASK).count_ones() as usize
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ScaleDegreeRole {
    Root,
    ChordTone,
    ScaleTone,
    TensionTone,
    OutOfScale,
}

impl ScaleDegreeRole {
    pub fn is_in_scale(self) -> bool {
        !matches!(self, Self::OutOfScale)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Root => "主音",
            Self::ChordTone => "和弦音",
            Self::ScaleTone => "调内音",
            Self::TensionTone => "延伸音",
            Self::OutOfScale => "调外音",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScaleDefinition {
    pub root: PitchClass,
    pub template: ScaleTemplate,
    pub chord_mask_override: Option<u16>,
    pub tension_mask: u16,
    pub accidental_preference: AccidentalPreference,
}

impl ScaleDefinition {
    pub fn new(root: PitchClass, template: ScaleTemplate) -> Result<Self, ScaleHighlightFoldError> {
        let def = Self {
            root,
            template,
            chord_mask_override: None,
            tension_mask: 0,
            accidental_preference: AccidentalPreference::AutoByKey,
        };
        def.validate()?;
        Ok(def)
    }

    pub fn with_chord_mask(mut self, chord_mask: u16) -> Result<Self, ScaleHighlightFoldError> {
        self.chord_mask_override = Some(chord_mask);
        self.validate()?;
        Ok(self)
    }

    pub fn with_tension_mask(mut self, tension_mask: u16) -> Result<Self, ScaleHighlightFoldError> {
        self.tension_mask = tension_mask;
        self.validate()?;
        Ok(self)
    }

    pub fn with_accidental_preference(mut self, preference: AccidentalPreference) -> Self {
        self.accidental_preference = preference;
        self
    }

    pub fn validate(&self) -> Result<(), ScaleHighlightFoldError> {
        let scale_mask = self.template.interval_mask();
        if scale_mask == 0 {
            return Err(ScaleHighlightFoldError::EmptyScaleMask);
        }
        if (scale_mask & !FULL_CHROMATIC_MASK) != 0 || (scale_mask & 1) == 0 {
            return Err(ScaleHighlightFoldError::InvalidScaleMask { mask: scale_mask });
        }
        if let Some(chord_mask) = self.chord_mask_override {
            if (chord_mask & !scale_mask) != 0 || (chord_mask & 1) == 0 {
                return Err(ScaleHighlightFoldError::InvalidChordMask {
                    chord_mask,
                    scale_mask,
                });
            }
        }
        if (self.tension_mask & !scale_mask) != 0 {
            return Err(ScaleHighlightFoldError::InvalidChordMask {
                chord_mask: self.tension_mask,
                scale_mask,
            });
        }
        Ok(())
    }

    pub fn effective_scale_mask(&self) -> u16 {
        self.template.interval_mask() & FULL_CHROMATIC_MASK
    }

    pub fn effective_chord_mask(&self) -> u16 {
        self.chord_mask_override
            .unwrap_or_else(|| self.template.default_chord_mask())
            & self.effective_scale_mask()
    }

    pub fn contains_pitch_class(&self, pc: PitchClass) -> bool {
        let interval = pc.interval_from(self.root);
        (self.effective_scale_mask() & (1u16 << interval)) != 0
    }

    pub fn contains_midi_pitch(&self, pitch: u8) -> Result<bool, ScaleHighlightFoldError> {
        let pc = PitchClass::from_midi(pitch)?;
        Ok(self.contains_pitch_class(pc))
    }

    pub fn classify_pitch_class(&self, pc: PitchClass) -> ScaleDegreeRole {
        let interval = pc.interval_from(self.root);
        let bit = 1u16 << interval;
        if interval == 0 {
            return ScaleDegreeRole::Root;
        }
        if (self.effective_scale_mask() & bit) == 0 {
            return ScaleDegreeRole::OutOfScale;
        }
        if (self.effective_chord_mask() & bit) != 0 {
            return ScaleDegreeRole::ChordTone;
        }
        if (self.tension_mask & bit) != 0 {
            return ScaleDegreeRole::TensionTone;
        }
        ScaleDegreeRole::ScaleTone
    }

    pub fn classify_midi_pitch(
        &self,
        pitch: u8,
    ) -> Result<ScaleDegreeRole, ScaleHighlightFoldError> {
        let pc = PitchClass::from_midi(pitch)?;
        Ok(self.classify_pitch_class(pc))
    }

    pub fn degree_index_of(&self, pc: PitchClass) -> Option<usize> {
        if !self.contains_pitch_class(pc) {
            return None;
        }
        let interval = pc.interval_from(self.root);
        let mask = self.effective_scale_mask();
        let lower_mask = mask & ((1u16 << interval).saturating_sub(1));
        Some(lower_mask.count_ones() as usize + 1)
    }

    pub fn scale_pitch_classes(&self) -> Vec<PitchClass> {
        let mask = self.effective_scale_mask();
        let mut result = Vec::new();
        for interval in 0..PITCH_CLASS_COUNT {
            if (mask & (1u16 << interval)) != 0 {
                result.push(self.root.transpose_semitones(i32::from(interval)));
            }
        }
        result
    }

    pub fn prefers_flats(&self) -> bool {
        match self.accidental_preference {
            AccidentalPreference::Sharp => false,
            AccidentalPreference::Flat => true,
            AccidentalPreference::AutoByKey => {
                should_use_flats_for_key(self.root, self.template.is_minor_like())
            }
        }
    }

    pub fn note_name_for_midi(&self, pitch: u8) -> Result<String, ScaleHighlightFoldError> {
        format_midi_note_name(
            pitch,
            self.accidental_preference,
            self.root,
            self.template.is_minor_like(),
        )
    }

    pub fn scale_title_zh(&self) -> String {
        format!(
            "{} {}",
            self.root.name_with_preference(self.prefers_flats()),
            self.template.display_name_zh()
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HighlightStyleMode {
    SubtleTint,
    HighContrast,
    OutOfScaleDim,
    RootAccentOnly,
}

#[derive(Debug, Clone, PartialEq)]
pub struct KeyRowVisualStyle {
    pub lane_background: RgbaColor,
    pub keyboard_key_tint: RgbaColor,
    pub lane_opacity: f32,
    pub guide_line_weight_px: f32,
    pub emphasize_octave_border: bool,
    pub show_out_of_scale_warning: bool,
    pub degree_badge: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScaleHighlightTheme {
    pub name: String,
    pub mode: HighlightStyleMode,
    pub root_lane_color: RgbaColor,
    pub chord_tone_lane_color: RgbaColor,
    pub scale_tone_lane_color: RgbaColor,
    pub tension_tone_lane_color: RgbaColor,
    pub out_of_scale_lane_color: RgbaColor,
    pub root_key_tint: RgbaColor,
    pub chord_key_tint: RgbaColor,
    pub scale_key_tint: RgbaColor,
    pub out_of_scale_key_tint: RgbaColor,
    pub octave_c_border_weight_px: f32,
    pub root_guide_weight_px: f32,
    pub default_guide_weight_px: f32,
    pub show_degree_badges: bool,
}

impl ScaleHighlightTheme {
    pub fn studio_dark() -> Self {
        Self {
            name: "studio-dark".to_string(),
            mode: HighlightStyleMode::SubtleTint,
            root_lane_color: RgbaColor::new(72, 138, 255, 58),
            chord_tone_lane_color: RgbaColor::new(92, 178, 255, 36),
            scale_tone_lane_color: RgbaColor::new(220, 232, 255, 20),
            tension_tone_lane_color: RgbaColor::new(242, 196, 92, 34),
            out_of_scale_lane_color: RgbaColor::new(18, 20, 26, 180),
            root_key_tint: RgbaColor::new(72, 138, 255, 190),
            chord_key_tint: RgbaColor::new(92, 178, 255, 130),
            scale_key_tint: RgbaColor::new(205, 222, 255, 76),
            out_of_scale_key_tint: RgbaColor::new(28, 30, 38, 160),
            octave_c_border_weight_px: 1.5,
            root_guide_weight_px: 1.75,
            default_guide_weight_px: 1.0,
            show_degree_badges: true,
        }
    }

    pub fn high_contrast() -> Self {
        Self {
            name: "high-contrast".to_string(),
            mode: HighlightStyleMode::HighContrast,
            root_lane_color: RgbaColor::new(255, 196, 0, 96),
            chord_tone_lane_color: RgbaColor::new(64, 214, 172, 68),
            scale_tone_lane_color: RgbaColor::new(235, 245, 255, 42),
            tension_tone_lane_color: RgbaColor::new(255, 128, 96, 60),
            out_of_scale_lane_color: RgbaColor::new(10, 12, 16, 220),
            root_key_tint: RgbaColor::new(255, 196, 0, 235),
            chord_key_tint: RgbaColor::new(64, 214, 172, 195),
            scale_key_tint: RgbaColor::new(225, 240, 255, 120),
            out_of_scale_key_tint: RgbaColor::new(16, 18, 24, 210),
            octave_c_border_weight_px: 2.0,
            root_guide_weight_px: 2.25,
            default_guide_weight_px: 1.0,
            show_degree_badges: true,
        }
    }

    pub fn out_of_scale_dim() -> Self {
        Self {
            name: "out-of-scale-dim".to_string(),
            mode: HighlightStyleMode::OutOfScaleDim,
            root_lane_color: RgbaColor::new(116, 168, 255, 44),
            chord_tone_lane_color: RgbaColor::new(150, 192, 255, 26),
            scale_tone_lane_color: RgbaColor::new(220, 228, 242, 14),
            tension_tone_lane_color: RgbaColor::new(232, 184, 96, 28),
            out_of_scale_lane_color: RgbaColor::new(8, 10, 14, 235),
            root_key_tint: RgbaColor::new(116, 168, 255, 165),
            chord_key_tint: RgbaColor::new(150, 192, 255, 110),
            scale_key_tint: RgbaColor::new(220, 228, 242, 60),
            out_of_scale_key_tint: RgbaColor::new(10, 12, 16, 230),
            octave_c_border_weight_px: 1.5,
            root_guide_weight_px: 1.5,
            default_guide_weight_px: 1.0,
            show_degree_badges: false,
        }
    }

    pub fn root_focus() -> Self {
        Self {
            name: "root-focus".to_string(),
            mode: HighlightStyleMode::RootAccentOnly,
            root_lane_color: RgbaColor::new(255, 112, 82, 84),
            chord_tone_lane_color: RgbaColor::new(220, 226, 236, 16),
            scale_tone_lane_color: RgbaColor::new(220, 226, 236, 12),
            tension_tone_lane_color: RgbaColor::new(220, 226, 236, 12),
            out_of_scale_lane_color: RgbaColor::new(26, 28, 34, 150),
            root_key_tint: RgbaColor::new(255, 112, 82, 220),
            chord_key_tint: RgbaColor::new(200, 208, 222, 48),
            scale_key_tint: RgbaColor::new(200, 208, 222, 36),
            out_of_scale_key_tint: RgbaColor::new(26, 28, 34, 120),
            octave_c_border_weight_px: 1.5,
            root_guide_weight_px: 2.0,
            default_guide_weight_px: 1.0,
            show_degree_badges: true,
        }
    }

    pub fn resolve_row_style(
        &self,
        pitch: u8,
        scale: &ScaleDefinition,
    ) -> Result<KeyRowVisualStyle, ScaleHighlightFoldError> {
        scale.validate()?;
        let pc = PitchClass::from_midi(pitch)?;
        let role = scale.classify_pitch_class(pc);
        let emphasize_octave_border = pc.value() == 0;

        let (lane_background, keyboard_key_tint, lane_opacity, guide_line_weight_px) =
            match (self.mode, role) {
                (_, ScaleDegreeRole::Root) => (
                    self.root_lane_color,
                    self.root_key_tint,
                    1.0,
                    self.root_guide_weight_px,
                ),
                (HighlightStyleMode::RootAccentOnly, ScaleDegreeRole::ChordTone)
                | (HighlightStyleMode::RootAccentOnly, ScaleDegreeRole::ScaleTone)
                | (HighlightStyleMode::RootAccentOnly, ScaleDegreeRole::TensionTone) => (
                    self.scale_tone_lane_color,
                    self.scale_key_tint,
                    0.85,
                    if emphasize_octave_border {
                        self.octave_c_border_weight_px
                    } else {
                        self.default_guide_weight_px
                    },
                ),
                (_, ScaleDegreeRole::ChordTone) => (
                    self.chord_tone_lane_color,
                    self.chord_key_tint,
                    0.95,
                    if emphasize_octave_border {
                        self.octave_c_border_weight_px
                    } else {
                        self.default_guide_weight_px
                    },
                ),
                (_, ScaleDegreeRole::TensionTone) => (
                    self.tension_tone_lane_color,
                    self.scale_key_tint,
                    0.92,
                    if emphasize_octave_border {
                        self.octave_c_border_weight_px
                    } else {
                        self.default_guide_weight_px
                    },
                ),
                (_, ScaleDegreeRole::ScaleTone) => (
                    self.scale_tone_lane_color,
                    self.scale_key_tint,
                    0.90,
                    if emphasize_octave_border {
                        self.octave_c_border_weight_px
                    } else {
                        self.default_guide_weight_px
                    },
                ),
                (HighlightStyleMode::OutOfScaleDim, ScaleDegreeRole::OutOfScale) => (
                    self.out_of_scale_lane_color,
                    self.out_of_scale_key_tint,
                    0.42,
                    self.default_guide_weight_px,
                ),
                (_, ScaleDegreeRole::OutOfScale) => (
                    self.out_of_scale_lane_color,
                    self.out_of_scale_key_tint,
                    0.62,
                    self.default_guide_weight_px,
                ),
            };

        let degree_badge = if !self.show_degree_badges {
            String::new()
        } else if let Some(deg) = scale.degree_index_of(pc) {
            match role {
                ScaleDegreeRole::Root => format!("{deg}·主"),
                ScaleDegreeRole::ChordTone => format!("{deg}·和"),
                ScaleDegreeRole::TensionTone => format!("{deg}·延"),
                ScaleDegreeRole::ScaleTone => format!("{deg}"),
                ScaleDegreeRole::OutOfScale => String::new(),
            }
        } else {
            "外".to_string()
        };

        Ok(KeyRowVisualStyle {
            lane_background,
            keyboard_key_tint,
            lane_opacity,
            guide_line_weight_px,
            emphasize_octave_border,
            show_out_of_scale_warning: matches!(role, ScaleDegreeRole::OutOfScale),
            degree_badge,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScaleHighlightPresetRegistry {
    presets: BTreeMap<String, ScaleHighlightTheme>,
}

impl ScaleHighlightPresetRegistry {
    pub fn with_defaults() -> Self {
        let mut presets = BTreeMap::new();
        for theme in [
            ScaleHighlightTheme::studio_dark(),
            ScaleHighlightTheme::high_contrast(),
            ScaleHighlightTheme::out_of_scale_dim(),
            ScaleHighlightTheme::root_focus(),
        ] {
            presets.insert(theme.name.clone(), theme);
        }
        Self { presets }
    }

    pub fn register(&mut self, theme: ScaleHighlightTheme) -> Result<(), ScaleHighlightFoldError> {
        if theme.name.trim().is_empty() {
            return Err(ScaleHighlightFoldError::EmptyPresetName);
        }
        self.presets.insert(theme.name.clone(), theme);
        Ok(())
    }

    pub fn get(&self, name: &str) -> Result<&ScaleHighlightTheme, ScaleHighlightFoldError> {
        self.presets
            .get(name)
            .ok_or_else(|| ScaleHighlightFoldError::PresetNotFound {
                name: name.to_string(),
            })
    }

    pub fn list_names(&self) -> Vec<String> {
        self.presets.keys().cloned().collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PitchFoldMode {
    Unfolded,
    FoldToScale,
    FoldToActiveNotes,
    FoldToScaleAndActiveNotes,
    FoldToCustomPitchSet,
    FoldToDrumMap,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveNoteSummary {
    pub pitch: u8,
    pub note_count: u32,
    pub selected_count: u32,
    pub min_velocity: u8,
    pub max_velocity: u8,
}

impl ActiveNoteSummary {
    pub fn validate(&self) -> Result<(), ScaleHighlightFoldError> {
        validate_midi_pitch(self.pitch)?;
        if self.selected_count > self.note_count {
            return Err(ScaleHighlightFoldError::InvalidSelectedCount {
                selected_count: self.selected_count,
                note_count: self.note_count,
            });
        }
        if self.min_velocity > self.max_velocity || self.max_velocity > MAX_MIDI_PITCH {
            return Err(ScaleHighlightFoldError::InvalidVelocityRange {
                min_velocity: self.min_velocity,
                max_velocity: self.max_velocity,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrumPadLabel {
    pub pitch: u8,
    pub label: String,
    pub group_name: String,
    pub accent_color: Option<RgbaColor>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PitchFoldConfig {
    pub mode: PitchFoldMode,
    pub min_pitch: u8,
    pub max_pitch: u8,
    pub row_height_px: f32,
    pub custom_pitches: BTreeSet<u8>,
    pub drum_pads: Vec<DrumPadLabel>,
    pub always_include_selected_notes: bool,
    pub preserve_root_rows_when_folded: bool,
}

impl PitchFoldConfig {
    pub fn unfolded_full_range(row_height_px: f32) -> Result<Self, ScaleHighlightFoldError> {
        let cfg = Self {
            mode: PitchFoldMode::Unfolded,
            min_pitch: 0,
            max_pitch: MAX_MIDI_PITCH,
            row_height_px,
            custom_pitches: BTreeSet::new(),
            drum_pads: Vec::new(),
            always_include_selected_notes: true,
            preserve_root_rows_when_folded: false,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), ScaleHighlightFoldError> {
        validate_midi_pitch(self.min_pitch)?;
        validate_midi_pitch(self.max_pitch)?;
        if self.min_pitch > self.max_pitch {
            return Err(ScaleHighlightFoldError::InvalidPitchRange {
                min_pitch: self.min_pitch,
                max_pitch: self.max_pitch,
            });
        }
        if !self.row_height_px.is_finite() || self.row_height_px <= 0.0 {
            return Err(ScaleHighlightFoldError::InvalidRowHeight {
                height_px: self.row_height_px,
            });
        }
        for &pitch in &self.custom_pitches {
            validate_midi_pitch(pitch)?;
        }
        if matches!(self.mode, PitchFoldMode::FoldToCustomPitchSet)
            && self.custom_pitches.is_empty()
        {
            return Err(ScaleHighlightFoldError::EmptyCustomPitchSet);
        }
        let mut seen_drum_pitches = BTreeSet::new();
        for pad in &self.drum_pads {
            validate_midi_pitch(pad.pitch)?;
            if pad.label.trim().is_empty() {
                return Err(ScaleHighlightFoldError::EmptyDrumPadLabel { pitch: pad.pitch });
            }
            if !seen_drum_pitches.insert(pad.pitch) {
                return Err(ScaleHighlightFoldError::DuplicateDrumPadPitch { pitch: pad.pitch });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FoldGapIndicator {
    pub after_row_index: usize,
    pub upper_pitch: u8,
    pub lower_pitch: u8,
    pub hidden_semitone_count: u8,
    pub y_boundary_px: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FoldedRow {
    pub row_index: usize,
    pub pitch: u8,
    pub note_label: String,
    pub custom_label: Option<String>,
    pub is_black_key: bool,
    pub degree_role: ScaleDegreeRole,
    pub visual_style: KeyRowVisualStyle,
    pub y_top_px: f32,
    pub height_px: f32,
    pub active_note_count: u32,
    pub selected_note_count: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FoldedPianoRollLayout {
    pub mode: PitchFoldMode,
    pub min_pitch: u8,
    pub max_pitch: u8,
    pub total_candidate_pitches: usize,
    pub visible_rows: Vec<FoldedRow>,
    pub hidden_pitch_count: usize,
    pub pitch_to_row: BTreeMap<u8, usize>,
    pub gap_indicators: Vec<FoldGapIndicator>,
    pub total_height_px: f32,
    pub fingerprint: String,
}

impl FoldedPianoRollLayout {
    pub fn row_for_pitch(&self, pitch: u8) -> Option<&FoldedRow> {
        let index = *self.pitch_to_row.get(&pitch)?;
        self.visible_rows.get(index)
    }

    pub fn pitch_at_y(&self, y_px: f32) -> Option<u8> {
        if !y_px.is_finite() || y_px < 0.0 || y_px >= self.total_height_px {
            return None;
        }
        for row in &self.visible_rows {
            if y_px >= row.y_top_px && y_px < row.y_top_px + row.height_px {
                return Some(row.pitch);
            }
        }
        None
    }

    pub fn visible_rows_in_viewport(
        &self,
        top_px: f32,
        viewport_height_px: f32,
    ) -> Result<Vec<&FoldedRow>, ScaleHighlightFoldError> {
        if !top_px.is_finite()
            || top_px < 0.0
            || !viewport_height_px.is_finite()
            || viewport_height_px <= 0.0
        {
            return Err(ScaleHighlightFoldError::InvalidViewportRange {
                top_px,
                height_px: viewport_height_px,
            });
        }
        let bottom_px = top_px + viewport_height_px;
        let mut rows = Vec::new();
        for row in &self.visible_rows {
            let row_bottom = row.y_top_px + row.height_px;
            if row_bottom > top_px && row.y_top_px < bottom_px {
                rows.push(row);
            }
        }
        Ok(rows)
    }

    pub fn adjacent_visible_pitch(&self, pitch: u8, delta_rows: i32) -> Option<u8> {
        let current_idx = *self.pitch_to_row.get(&pitch)? as i64;
        let target_idx = current_idx + i64::from(delta_rows);
        if target_idx < 0 || target_idx >= self.visible_rows.len() as i64 {
            return None;
        }
        self.visible_rows.get(target_idx as usize).map(|r| r.pitch)
    }
}

pub fn build_folded_layout(
    scale: &ScaleDefinition,
    theme: &ScaleHighlightTheme,
    config: &PitchFoldConfig,
    active_notes: &[ActiveNoteSummary],
) -> Result<FoldedPianoRollLayout, ScaleHighlightFoldError> {
    scale.validate()?;
    config.validate()?;

    let mut active_by_pitch: BTreeMap<u8, (u32, u32)> = BTreeMap::new();
    for summary in active_notes {
        summary.validate()?;
        let entry = active_by_pitch.entry(summary.pitch).or_insert((0, 0));
        entry.0 = entry.0.saturating_add(summary.note_count);
        entry.1 = entry.1.saturating_add(summary.selected_count);
    }

    let mut drum_by_pitch: BTreeMap<u8, &DrumPadLabel> = BTreeMap::new();
    for pad in &config.drum_pads {
        drum_by_pitch.insert(pad.pitch, pad);
    }

    let mut visible_pitches: BTreeSet<u8> = BTreeSet::new();
    for pitch in config.min_pitch..=config.max_pitch {
        let in_scale = scale.contains_midi_pitch(pitch)?;
        let active_counts = active_by_pitch.get(&pitch).copied().unwrap_or((0, 0));
        let has_active = active_counts.0 > 0;
        let has_selected = active_counts.1 > 0;
        let is_root = matches!(scale.classify_midi_pitch(pitch)?, ScaleDegreeRole::Root);

        let include_by_mode = match config.mode {
            PitchFoldMode::Unfolded => true,
            PitchFoldMode::FoldToScale => in_scale,
            PitchFoldMode::FoldToActiveNotes => has_active,
            PitchFoldMode::FoldToScaleAndActiveNotes => in_scale || has_active,
            PitchFoldMode::FoldToCustomPitchSet => config.custom_pitches.contains(&pitch),
            PitchFoldMode::FoldToDrumMap => drum_by_pitch.contains_key(&pitch),
        };

        let include = include_by_mode
            || (config.always_include_selected_notes && has_selected)
            || (config.preserve_root_rows_when_folded
                && !matches!(config.mode, PitchFoldMode::Unfolded)
                && is_root);

        if include {
            visible_pitches.insert(pitch);
        }
    }

    let ordered_pitches: Vec<u8> = visible_pitches.iter().copied().rev().collect();
    let mut visible_rows = Vec::with_capacity(ordered_pitches.len());
    let mut pitch_to_row = BTreeMap::new();
    let mut gap_indicators = Vec::new();

    for (row_index, pitch) in ordered_pitches.iter().copied().enumerate() {
        let note_label = scale.note_name_for_midi(pitch)?;
        let custom_label = drum_by_pitch.get(&pitch).map(|p| p.label.clone());
        let black = is_black_key(pitch)?;
        let degree_role = scale.classify_midi_pitch(pitch)?;
        let mut visual_style = theme.resolve_row_style(pitch, scale)?;
        if let Some(pad) = drum_by_pitch.get(&pitch) {
            if let Some(accent) = pad.accent_color {
                visual_style.keyboard_key_tint = accent;
            }
        }
        let y_top_px = (row_index as f32) * config.row_height_px;
        let (active_note_count, selected_note_count) =
            active_by_pitch.get(&pitch).copied().unwrap_or((0, 0));

        if row_index > 0 {
            let prev_pitch = ordered_pitches[row_index - 1];
            if prev_pitch > pitch + 1 {
                gap_indicators.push(FoldGapIndicator {
                    after_row_index: row_index - 1,
                    upper_pitch: prev_pitch,
                    lower_pitch: pitch,
                    hidden_semitone_count: prev_pitch - pitch - 1,
                    y_boundary_px: y_top_px,
                });
            }
        }

        pitch_to_row.insert(pitch, row_index);
        visible_rows.push(FoldedRow {
            row_index,
            pitch,
            note_label,
            custom_label,
            is_black_key: black,
            degree_role,
            visual_style,
            y_top_px,
            height_px: config.row_height_px,
            active_note_count,
            selected_note_count,
        });
    }

    let total_candidate_pitches = usize::from(config.max_pitch - config.min_pitch) + 1;
    let hidden_pitch_count = total_candidate_pitches.saturating_sub(visible_rows.len());
    let total_height_px = (visible_rows.len() as f32) * config.row_height_px;
    let fingerprint = compute_layout_fingerprint(scale, theme, config, &visible_rows);

    Ok(FoldedPianoRollLayout {
        mode: config.mode,
        min_pitch: config.min_pitch,
        max_pitch: config.max_pitch,
        total_candidate_pitches,
        visible_rows,
        hidden_pitch_count,
        pitch_to_row,
        gap_indicators,
        total_height_px,
        fingerprint,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ScaleSnapPolicy {
    Off,
    HighlightOnly,
    SnapNearest,
    SnapDown,
    SnapUp,
    BlockOutOfScale,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SnapOutcome {
    pub original_pitch: u8,
    pub snapped_pitch: u8,
    pub semitone_delta: i8,
    pub was_adjusted: bool,
    pub resulting_role: ScaleDegreeRole,
}

pub fn snap_pitch_to_scale(
    pitch: u8,
    scale: &ScaleDefinition,
    policy: ScaleSnapPolicy,
) -> Result<SnapOutcome, ScaleHighlightFoldError> {
    scale.validate()?;
    validate_midi_pitch(pitch)?;

    let original_role = scale.classify_midi_pitch(pitch)?;
    if matches!(
        policy,
        ScaleSnapPolicy::Off | ScaleSnapPolicy::HighlightOnly
    ) || original_role.is_in_scale()
    {
        return Ok(SnapOutcome {
            original_pitch: pitch,
            snapped_pitch: pitch,
            semitone_delta: 0,
            was_adjusted: false,
            resulting_role: original_role,
        });
    }

    if matches!(policy, ScaleSnapPolicy::BlockOutOfScale) {
        return Err(ScaleHighlightFoldError::PitchBlockedByScaleLock { pitch });
    }

    let down_candidate = find_nearest_in_scale_pitch(pitch, scale, -1);
    let up_candidate = find_nearest_in_scale_pitch(pitch, scale, 1);

    let chosen = match policy {
        ScaleSnapPolicy::SnapDown => down_candidate.or(up_candidate),
        ScaleSnapPolicy::SnapUp => up_candidate.or(down_candidate),
        ScaleSnapPolicy::SnapNearest => match (down_candidate, up_candidate) {
            (Some(d), Some(u)) => {
                let dist_down = pitch - d;
                let dist_up = u - pitch;
                if dist_down <= dist_up {
                    Some(d)
                } else {
                    Some(u)
                }
            }
            (Some(d), None) => Some(d),
            (None, Some(u)) => Some(u),
            (None, None) => None,
        },
        ScaleSnapPolicy::Off
        | ScaleSnapPolicy::HighlightOnly
        | ScaleSnapPolicy::BlockOutOfScale => Some(pitch),
    };

    let snapped_pitch = chosen.ok_or(ScaleHighlightFoldError::EmptyScaleMask)?;
    let semitone_delta = (i16::from(snapped_pitch) - i16::from(pitch)) as i8;
    let resulting_role = scale.classify_midi_pitch(snapped_pitch)?;

    Ok(SnapOutcome {
        original_pitch: pitch,
        snapped_pitch,
        semitone_delta,
        was_adjusted: snapped_pitch != pitch,
        resulting_role,
    })
}

fn find_nearest_in_scale_pitch(pitch: u8, scale: &ScaleDefinition, step: i16) -> Option<u8> {
    let mut candidate = i16::from(pitch) + step;
    while (0..=i16::from(MAX_MIDI_PITCH)).contains(&candidate) {
        let p = candidate as u8;
        if let Ok(true) = scale.contains_midi_pitch(p) {
            return Some(p);
        }
        candidate += step;
    }
    None
}

pub fn transpose_pitch_diatonic(
    pitch: u8,
    scale: &ScaleDefinition,
    degree_steps: i32,
) -> Result<u8, ScaleHighlightFoldError> {
    scale.validate()?;
    validate_midi_pitch(pitch)?;

    let mut scale_pitches = Vec::new();
    for p in 0..=MAX_MIDI_PITCH {
        if scale.contains_midi_pitch(p)? {
            scale_pitches.push(p);
        }
    }
    if scale_pitches.is_empty() {
        return Err(ScaleHighlightFoldError::EmptyScaleMask);
    }

    let snapped = snap_pitch_to_scale(pitch, scale, ScaleSnapPolicy::SnapNearest)?;
    let base_idx = scale_pitches
        .iter()
        .position(|&p| p == snapped.snapped_pitch)
        .ok_or(ScaleHighlightFoldError::EmptyScaleMask)?;
    let target_idx = (base_idx as i64 + i64::from(degree_steps))
        .clamp(0, (scale_pitches.len() - 1) as i64) as usize;
    Ok(scale_pitches[target_idx])
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScaleAuditReport {
    pub total_notes: usize,
    pub root_notes: usize,
    pub chord_tone_notes: usize,
    pub scale_tone_notes: usize,
    pub tension_tone_notes: usize,
    pub out_of_scale_notes: usize,
    pub in_scale_ratio_bps: u32,
    pub per_pitch_counts: BTreeMap<u8, usize>,
    pub out_of_scale_pitches: BTreeSet<u8>,
}

pub fn audit_pitches_against_scale(
    pitches: &[u8],
    scale: &ScaleDefinition,
) -> Result<ScaleAuditReport, ScaleHighlightFoldError> {
    scale.validate()?;
    let mut root_notes = 0usize;
    let mut chord_tone_notes = 0usize;
    let mut scale_tone_notes = 0usize;
    let mut tension_tone_notes = 0usize;
    let mut out_of_scale_notes = 0usize;
    let mut per_pitch_counts = BTreeMap::new();
    let mut out_of_scale_pitches = BTreeSet::new();

    for &pitch in pitches {
        let role = scale.classify_midi_pitch(pitch)?;
        *per_pitch_counts.entry(pitch).or_insert(0) += 1;
        match role {
            ScaleDegreeRole::Root => root_notes += 1,
            ScaleDegreeRole::ChordTone => chord_tone_notes += 1,
            ScaleDegreeRole::ScaleTone => scale_tone_notes += 1,
            ScaleDegreeRole::TensionTone => tension_tone_notes += 1,
            ScaleDegreeRole::OutOfScale => {
                out_of_scale_notes += 1;
                out_of_scale_pitches.insert(pitch);
            }
        }
    }

    let total_notes = pitches.len();
    let in_scale_notes = total_notes.saturating_sub(out_of_scale_notes);
    let in_scale_ratio_bps = if total_notes == 0 {
        10_000
    } else {
        ((in_scale_notes as u64 * 10_000) / total_notes as u64) as u32
    };

    Ok(ScaleAuditReport {
        total_notes,
        root_notes,
        chord_tone_notes,
        scale_tone_notes,
        tension_tone_notes,
        out_of_scale_notes,
        in_scale_ratio_bps,
        per_pitch_counts,
        out_of_scale_pitches,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScaleRegion {
    pub start_tick: u64,
    pub end_tick: u64,
    pub scale: ScaleDefinition,
    pub label: String,
}

impl ScaleRegion {
    pub fn validate(&self) -> Result<(), ScaleHighlightFoldError> {
        if self.start_tick >= self.end_tick {
            return Err(ScaleHighlightFoldError::InvalidRegionTicks {
                start_tick: self.start_tick,
                end_tick: self.end_tick,
            });
        }
        self.scale.validate()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScaleTimeline {
    pub default_scale: ScaleDefinition,
    pub regions: Vec<ScaleRegion>,
}

impl ScaleTimeline {
    pub fn new(default_scale: ScaleDefinition) -> Result<Self, ScaleHighlightFoldError> {
        default_scale.validate()?;
        Ok(Self {
            default_scale,
            regions: Vec::new(),
        })
    }

    pub fn add_region(&mut self, region: ScaleRegion) -> Result<(), ScaleHighlightFoldError> {
        region.validate()?;
        for existing in &self.regions {
            if region.start_tick < existing.end_tick && existing.start_tick < region.end_tick {
                let (first_end_tick, second_start_tick) =
                    if existing.start_tick <= region.start_tick {
                        (existing.end_tick, region.start_tick)
                    } else {
                        (region.end_tick, existing.start_tick)
                    };
                return Err(ScaleHighlightFoldError::OverlappingScaleRegions {
                    first_end_tick,
                    second_start_tick,
                });
            }
        }
        self.regions.push(region);
        self.regions.sort_by_key(|r| r.start_tick);
        Ok(())
    }

    pub fn scale_at_tick(&self, tick: u64) -> &ScaleDefinition {
        for region in &self.regions {
            if tick >= region.start_tick && tick < region.end_tick {
                return &region.scale;
            }
        }
        &self.default_scale
    }

    pub fn active_regions_in_window(
        &self,
        start_tick: u64,
        end_tick: u64,
    ) -> Result<Vec<&ScaleRegion>, ScaleHighlightFoldError> {
        if start_tick >= end_tick {
            return Err(ScaleHighlightFoldError::InvalidRegionTicks {
                start_tick,
                end_tick,
            });
        }
        let mut matched = Vec::new();
        for region in &self.regions {
            if region.start_tick < end_tick && start_tick < region.end_tick {
                matched.push(region);
            }
        }
        Ok(matched)
    }

    pub fn merged_pitch_classes_in_window(
        &self,
        start_tick: u64,
        end_tick: u64,
    ) -> Result<BTreeSet<u8>, ScaleHighlightFoldError> {
        let matched = self.active_regions_in_window(start_tick, end_tick)?;
        let mut pitch_classes = BTreeSet::new();
        if matched.is_empty() {
            for pc in self.default_scale.scale_pitch_classes() {
                pitch_classes.insert(pc.value());
            }
            return Ok(pitch_classes);
        }

        let mut covered_until = start_tick;
        let mut has_uncovered_gap = false;
        for region in &matched {
            if region.start_tick > covered_until {
                has_uncovered_gap = true;
            }
            if region.end_tick > covered_until {
                covered_until = region.end_tick;
            }
            for pc in region.scale.scale_pitch_classes() {
                pitch_classes.insert(pc.value());
            }
        }
        if covered_until < end_tick {
            has_uncovered_gap = true;
        }
        if has_uncovered_gap {
            for pc in self.default_scale.scale_pitch_classes() {
                pitch_classes.insert(pc.value());
            }
        }
        Ok(pitch_classes)
    }
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn compute_layout_fingerprint(
    scale: &ScaleDefinition,
    theme: &ScaleHighlightTheme,
    config: &PitchFoldConfig,
    rows: &[FoldedRow],
) -> String {
    let mut hash = FNV_OFFSET_BASIS;
    hash = fnv1a_update(hash, &[scale.root.value()]);
    hash = fnv1a_update(hash, &scale.effective_scale_mask().to_le_bytes());
    hash = fnv1a_update(hash, &scale.effective_chord_mask().to_le_bytes());
    hash = fnv1a_update(hash, theme.name.as_bytes());
    hash = fnv1a_update(hash, &[config.min_pitch, config.max_pitch]);
    hash = fnv1a_update(hash, &config.row_height_px.to_bits().to_le_bytes());
    hash = fnv1a_update(hash, &(rows.len() as u64).to_le_bytes());
    for row in rows {
        hash = fnv1a_update(hash, &[row.pitch, row.degree_role as u8]);
        hash = fnv1a_update(hash, row.note_label.as_bytes());
        if let Some(custom) = &row.custom_label {
            hash = fnv1a_update(hash, custom.as_bytes());
        }
        hash = fnv1a_update(hash, &row.active_note_count.to_le_bytes());
        hash = fnv1a_update(hash, &row.selected_note_count.to_le_bytes());
    }
    format!("piano-roll-scale-fold-v1:{hash:016x}")
}

#[cfg(test)]
mod tests;
