use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[cfg(test)]
mod tests;

pub type DrumMapResult<T> = Result<T, DrumMapError>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DrumMapError {
    InvalidPitch { value: u8 },
    InvalidChannel { value: u8 },
    InvalidVelocity { value: u8 },
    InvalidVelocityScale { value: u16 },
    EmptyField { field: &'static str },
    DuplicatePitch { pitch: u8 },
    DuplicateLaneOrder { pitch: u8 },
    MissingSlotForLane { pitch: u8 },
    UnmappedPitch { pitch: u8 },
    InvalidNoteName { input: String },
    InvalidChokeGroup { value: u8 },
    InvalidArticulation { code: u8 },
    InvalidCodecHeader { line: String },
    InvalidCodecLine { line_no: usize, detail: String },
    ChecksumMismatch { expected: u64, actual: u64 },
    MissingChecksum,
    QuotaExceeded { item: &'static str, limit: usize },
    ConflictingRule { source: u8 },
    ProfileMismatch { expected: String, actual: String },
}

impl fmt::Display for DrumMapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPitch { value } => {
                write!(f, "无效的 MIDI 音高值：{}，有效范围为 0 到 127", value)
            }
            Self::InvalidChannel { value } => {
                write!(f, "无效的 MIDI 通道号：{}，有效范围为 0 到 15", value)
            }
            Self::InvalidVelocity { value } => {
                write!(f, "无效的 MIDI 力度值：{}，有效范围为 0 到 127", value)
            }
            Self::InvalidVelocityScale { value } => {
                write!(
                    f,
                    "无效的力度缩放百分比：{}%，有效范围为 10% 到 400%",
                    value
                )
            }
            Self::EmptyField { field } => write!(f, "必填字段不能为空：{}", field),
            Self::DuplicatePitch { pitch } => write!(f, "检测到重复的鼓组键位音高：{}", pitch),
            Self::DuplicateLaneOrder { pitch } => write!(f, "泳道排序中存在重复音高：{}", pitch),
            Self::MissingSlotForLane { pitch } => {
                write!(f, "泳道排序引用的音高槽位不存在：{}", pitch)
            }
            Self::UnmappedPitch { pitch } => write!(f, "严格模式下存在未映射的音高：{}", pitch),
            Self::InvalidNoteName { input } => write!(f, "无法解析的音符名称：{}", input),
            Self::InvalidChokeGroup { value } => {
                write!(f, "无效的止音组编号：{}，有效范围为 1 到 16", value)
            }
            Self::InvalidArticulation { code } => write!(f, "无法识别的奏法编码：{}", code),
            Self::InvalidCodecHeader { line } => write!(f, "鼓组映射文本头无效：{}", line),
            Self::InvalidCodecLine { line_no, detail } => {
                write!(f, "第 {} 行解析失败：{}", line_no, detail)
            }
            Self::ChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "校验和不匹配：期望 {:016x}，实际 {:016x}",
                    expected, actual
                )
            }
            Self::MissingChecksum => write!(f, "鼓组映射文本缺少校验和行"),
            Self::QuotaExceeded { item, limit } => {
                write!(f, "超出数量上限：{}（上限 {}）", item, limit)
            }
            Self::ConflictingRule { source } => {
                write!(f, "源音高 {} 存在冲突的重映射规则", source)
            }
            Self::ProfileMismatch { expected, actual } => {
                write!(f, "映射配置标识不匹配：期望 {}，实际 {}", expected, actual)
            }
        }
    }
}

impl std::error::Error for DrumMapError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MidiPitch(u8);

impl MidiPitch {
    pub fn new(value: u8) -> DrumMapResult<Self> {
        if value > 127 {
            return Err(DrumMapError::InvalidPitch { value });
        }
        Ok(Self(value))
    }

    pub fn value(self) -> u8 {
        self.0
    }

    pub fn pitch_class(self) -> u8 {
        self.0 % 12
    }

    pub fn octave(self, convention: OctaveConvention) -> i8 {
        let raw_oct = (self.0 / 12) as i8;
        match convention {
            OctaveConvention::RolandC4 | OctaveConvention::ScientificC4 => raw_oct - 1,
            OctaveConvention::YamahaC3 => raw_oct - 2,
            OctaveConvention::FlStudioC5 => raw_oct,
            OctaveConvention::MidiNumberOnly => raw_oct - 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OctaveConvention {
    RolandC4,
    YamahaC3,
    ScientificC4,
    FlStudioC5,
    MidiNumberOnly,
}

impl OctaveConvention {
    pub fn code(self) -> &'static str {
        match self {
            Self::RolandC4 => "roland_c4",
            Self::YamahaC3 => "yamaha_c3",
            Self::ScientificC4 => "scientific_c4",
            Self::FlStudioC5 => "fl_c5",
            Self::MidiNumberOnly => "midi_num",
        }
    }

    pub fn from_code(code: &str) -> DrumMapResult<Self> {
        match code {
            "roland_c4" => Ok(Self::RolandC4),
            "yamaha_c3" => Ok(Self::YamahaC3),
            "scientific_c4" => Ok(Self::ScientificC4),
            "fl_c5" => Ok(Self::FlStudioC5),
            "midi_num" => Ok(Self::MidiNumberOnly),
            _ => Err(DrumMapError::InvalidNoteName {
                input: code.to_string(),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccidentalStyle {
    Sharp,
    Flat,
    Both,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayNameLanguage {
    SimplifiedChinese,
    English,
    Bilingual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteLabelFormat {
    NameOnly,
    PitchOnly,
    PitchAndName,
    MidiPitchAndName,
    ShortCodeAndName,
}

pub fn format_midi_pitch_name(
    pitch: MidiPitch,
    convention: OctaveConvention,
    accidental: AccidentalStyle,
) -> String {
    if convention == OctaveConvention::MidiNumberOnly {
        return format!("{}", pitch.value());
    }
    let sharp_names = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let flat_names = [
        "C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B",
    ];
    let cls = usize::from(pitch.pitch_class());
    let oct = pitch.octave(convention);
    match accidental {
        AccidentalStyle::Sharp => format!("{}{}", sharp_names[cls], oct),
        AccidentalStyle::Flat => format!("{}{}", flat_names[cls], oct),
        AccidentalStyle::Both => {
            if sharp_names[cls] == flat_names[cls] {
                format!("{}{}", sharp_names[cls], oct)
            } else {
                format!("{}{}/{}{}", sharp_names[cls], oct, flat_names[cls], oct)
            }
        }
    }
}

pub fn parse_midi_pitch_name(
    input: &str,
    convention: OctaveConvention,
) -> DrumMapResult<MidiPitch> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(DrumMapError::InvalidNoteName {
            input: input.to_string(),
        });
    }
    if let Ok(num) = trimmed.parse::<u8>() {
        return MidiPitch::new(num);
    }
    let mut chars = trimmed.chars();
    let letter = match chars.next() {
        Some(c) => c.to_ascii_uppercase(),
        None => {
            return Err(DrumMapError::InvalidNoteName {
                input: input.to_string(),
            });
        }
    };
    let base: i32 = match letter {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => {
            return Err(DrumMapError::InvalidNoteName {
                input: input.to_string(),
            });
        }
    };
    let rest = chars.as_str();
    let (acc_offset, oct_str) = if let Some(s) = rest.strip_prefix('#') {
        (1, s)
    } else if let Some(s) = rest.strip_prefix('b') {
        (-1, s)
    } else if let Some(s) = rest.strip_prefix('B') {
        (-1, s)
    } else {
        (0, rest)
    };
    let oct_val = oct_str
        .parse::<i32>()
        .map_err(|_| DrumMapError::InvalidNoteName {
            input: input.to_string(),
        })?;
    let midi_oct_shift = match convention {
        OctaveConvention::RolandC4 | OctaveConvention::ScientificC4 => 1,
        OctaveConvention::YamahaC3 => 2,
        OctaveConvention::FlStudioC5 => 0,
        OctaveConvention::MidiNumberOnly => 1,
    };
    let midi_num = (oct_val + midi_oct_shift) * 12 + base + acc_offset;
    if !(0..=127).contains(&midi_num) {
        return Err(DrumMapError::InvalidNoteName {
            input: input.to_string(),
        });
    }
    MidiPitch::new(midi_num as u8)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DrumFamily {
    Kick,
    Snare,
    HiHat,
    TomHigh,
    TomMid,
    TomLow,
    Crash,
    Ride,
    China,
    Splash,
    Clap,
    RimAndStick,
    CowbellAndBell,
    Percussion,
    Effect,
    Other,
}

impl DrumFamily {
    pub fn code(self) -> &'static str {
        match self {
            Self::Kick => "kick",
            Self::Snare => "snare",
            Self::HiHat => "hihat",
            Self::TomHigh => "tom_high",
            Self::TomMid => "tom_mid",
            Self::TomLow => "tom_low",
            Self::Crash => "crash",
            Self::Ride => "ride",
            Self::China => "china",
            Self::Splash => "splash",
            Self::Clap => "clap",
            Self::RimAndStick => "rim_stick",
            Self::CowbellAndBell => "cowbell_bell",
            Self::Percussion => "percussion",
            Self::Effect => "effect",
            Self::Other => "other",
        }
    }

    pub fn from_code(code: &str) -> DrumMapResult<Self> {
        match code {
            "kick" => Ok(Self::Kick),
            "snare" => Ok(Self::Snare),
            "hihat" => Ok(Self::HiHat),
            "tom_high" => Ok(Self::TomHigh),
            "tom_mid" => Ok(Self::TomMid),
            "tom_low" => Ok(Self::TomLow),
            "crash" => Ok(Self::Crash),
            "ride" => Ok(Self::Ride),
            "china" => Ok(Self::China),
            "splash" => Ok(Self::Splash),
            "clap" => Ok(Self::Clap),
            "rim_stick" => Ok(Self::RimAndStick),
            "cowbell_bell" => Ok(Self::CowbellAndBell),
            "percussion" => Ok(Self::Percussion),
            "effect" => Ok(Self::Effect),
            "other" => Ok(Self::Other),
            _ => Err(DrumMapError::InvalidCodecLine {
                line_no: 0,
                detail: format!("未知的鼓组分类编码：{}", code),
            }),
        }
    }

    pub fn display_zh(self) -> &'static str {
        match self {
            Self::Kick => "底鼓",
            Self::Snare => "军鼓",
            Self::HiHat => "踩镲",
            Self::TomHigh => "高音通鼓",
            Self::TomMid => "中音通鼓",
            Self::TomLow => "低音通鼓",
            Self::Crash => "碎音镲",
            Self::Ride => "叮叮镲",
            Self::China => "中国镲",
            Self::Splash => "水花镲",
            Self::Clap => "拍手",
            Self::RimAndStick => "鼓边/敲棒",
            Self::CowbellAndBell => "牛铃/铃铛",
            Self::Percussion => "打击乐",
            Self::Effect => "音效",
            Self::Other => "其他",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Articulation {
    MainHit,
    AltHit,
    Rimshot,
    SideStick,
    GhostNote,
    Open,
    Closed,
    HalfOpen,
    Pedal,
    Splash,
    Bow,
    Bell,
    Edge,
    Choke,
    Flam,
    Mute,
    Roll,
    Custom(u8),
}

impl Articulation {
    pub fn code(self) -> u8 {
        match self {
            Self::MainHit => 0,
            Self::AltHit => 1,
            Self::Rimshot => 2,
            Self::SideStick => 3,
            Self::GhostNote => 4,
            Self::Open => 5,
            Self::Closed => 6,
            Self::HalfOpen => 7,
            Self::Pedal => 8,
            Self::Splash => 9,
            Self::Bow => 10,
            Self::Bell => 11,
            Self::Edge => 12,
            Self::Choke => 13,
            Self::Flam => 14,
            Self::Mute => 15,
            Self::Roll => 16,
            Self::Custom(v) => v,
        }
    }

    pub fn from_code(code: u8) -> DrumMapResult<Self> {
        match code {
            0 => Ok(Self::MainHit),
            1 => Ok(Self::AltHit),
            2 => Ok(Self::Rimshot),
            3 => Ok(Self::SideStick),
            4 => Ok(Self::GhostNote),
            5 => Ok(Self::Open),
            6 => Ok(Self::Closed),
            7 => Ok(Self::HalfOpen),
            8 => Ok(Self::Pedal),
            9 => Ok(Self::Splash),
            10 => Ok(Self::Bow),
            11 => Ok(Self::Bell),
            12 => Ok(Self::Edge),
            13 => Ok(Self::Choke),
            14 => Ok(Self::Flam),
            15 => Ok(Self::Mute),
            16 => Ok(Self::Roll),
            17..=127 => Ok(Self::Custom(code)),
            _ => Err(DrumMapError::InvalidArticulation { code }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChokeGroup {
    None,
    Group(u8),
}

impl ChokeGroup {
    pub fn new(group: u8) -> DrumMapResult<Self> {
        if group == 0 {
            return Ok(Self::None);
        }
        if group > 16 {
            return Err(DrumMapError::InvalidChokeGroup { value: group });
        }
        Ok(Self::Group(group))
    }

    pub fn raw(self) -> u8 {
        match self {
            Self::None => 0,
            Self::Group(g) => g,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrumSlotSpec {
    pub pitch: MidiPitch,
    pub short_code: String,
    pub display_zh: String,
    pub display_en: String,
    pub family: DrumFamily,
    pub articulation: Articulation,
    pub choke_group: ChokeGroup,
    pub default_channel: u8,
    pub gm_equivalent: Option<MidiPitch>,
    pub velocity_bias: i8,
    pub velocity_scale_pct: u16,
    pub hidden_in_compact: bool,
    pub lane_color_hex: u32,
}

impl DrumSlotSpec {
    pub fn validate(&self) -> DrumMapResult<()> {
        if self.short_code.trim().is_empty() {
            return Err(DrumMapError::EmptyField {
                field: "short_code",
            });
        }
        if self.display_zh.trim().is_empty() {
            return Err(DrumMapError::EmptyField {
                field: "display_zh",
            });
        }
        if self.display_en.trim().is_empty() {
            return Err(DrumMapError::EmptyField {
                field: "display_en",
            });
        }
        if self.default_channel > 15 {
            return Err(DrumMapError::InvalidChannel {
                value: self.default_channel,
            });
        }
        if !(10..=400).contains(&self.velocity_scale_pct) {
            return Err(DrumMapError::InvalidVelocityScale {
                value: self.velocity_scale_pct,
            });
        }
        if let ChokeGroup::Group(g) = self.choke_group
            && (g == 0 || g > 16)
        {
            return Err(DrumMapError::InvalidChokeGroup { value: g });
        }
        Ok(())
    }

    pub fn format_label(
        &self,
        language: DisplayNameLanguage,
        format: NoteLabelFormat,
        octave: OctaveConvention,
        accidental: AccidentalStyle,
    ) -> String {
        let name = match language {
            DisplayNameLanguage::SimplifiedChinese => self.display_zh.clone(),
            DisplayNameLanguage::English => self.display_en.clone(),
            DisplayNameLanguage::Bilingual => format!("{} ({})", self.display_zh, self.display_en),
        };
        let pitch_str = format_midi_pitch_name(self.pitch, octave, accidental);
        match format {
            NoteLabelFormat::NameOnly => name,
            NoteLabelFormat::PitchOnly => pitch_str,
            NoteLabelFormat::PitchAndName => format!("{} · {}", pitch_str, name),
            NoteLabelFormat::MidiPitchAndName => {
                format!("[{}] {} {}", self.pitch.value(), pitch_str, name)
            }
            NoteLabelFormat::ShortCodeAndName => format!("{} - {}", self.short_code, name),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrumMapProfile {
    pub id: String,
    pub name: String,
    pub vendor: String,
    pub schema_version: u16,
    pub octave_convention: OctaveConvention,
    pub default_channel: u8,
    pub slots: BTreeMap<u8, DrumSlotSpec>,
    pub lane_order: Vec<u8>,
}

impl DrumMapProfile {
    pub fn validate(&self) -> DrumMapResult<()> {
        if self.id.trim().is_empty() {
            return Err(DrumMapError::EmptyField { field: "id" });
        }
        if self.name.trim().is_empty() {
            return Err(DrumMapError::EmptyField { field: "name" });
        }
        if self.vendor.trim().is_empty() {
            return Err(DrumMapError::EmptyField { field: "vendor" });
        }
        if self.default_channel > 15 {
            return Err(DrumMapError::InvalidChannel {
                value: self.default_channel,
            });
        }
        if self.slots.len() > 128 {
            return Err(DrumMapError::QuotaExceeded {
                item: "鼓组槽位",
                limit: 128,
            });
        }
        for (&k, slot) in &self.slots {
            if k != slot.pitch.value() {
                return Err(DrumMapError::InvalidPitch { value: k });
            }
            slot.validate()?;
        }
        let mut seen = BTreeSet::new();
        for &p in &self.lane_order {
            if !seen.insert(p) {
                return Err(DrumMapError::DuplicateLaneOrder { pitch: p });
            }
            if !self.slots.contains_key(&p) {
                return Err(DrumMapError::MissingSlotForLane { pitch: p });
            }
        }
        Ok(())
    }

    pub fn insert_slot(&mut self, slot: DrumSlotSpec) -> DrumMapResult<()> {
        slot.validate()?;
        let key = slot.pitch.value();
        if self.slots.contains_key(&key) {
            return Err(DrumMapError::DuplicatePitch { pitch: key });
        }
        self.slots.insert(key, slot);
        self.lane_order.push(key);
        Ok(())
    }

    pub fn resolve_display_label(
        &self,
        pitch: MidiPitch,
        language: DisplayNameLanguage,
        format: NoteLabelFormat,
        accidental: AccidentalStyle,
    ) -> String {
        if let Some(slot) = self.slots.get(&pitch.value()) {
            slot.format_label(language, format, self.octave_convention, accidental)
        } else {
            let pitch_str = format_midi_pitch_name(pitch, self.octave_convention, accidental);
            match format {
                NoteLabelFormat::PitchOnly => pitch_str,
                NoteLabelFormat::NameOnly => match language {
                    DisplayNameLanguage::SimplifiedChinese => format!("未定义 {}", pitch.value()),
                    DisplayNameLanguage::English => format!("Unmapped {}", pitch.value()),
                    DisplayNameLanguage::Bilingual => {
                        format!("未定义 (Unmapped) {}", pitch.value())
                    }
                },
                NoteLabelFormat::PitchAndName => match language {
                    DisplayNameLanguage::SimplifiedChinese => format!("{} · 未定义", pitch_str),
                    DisplayNameLanguage::English => format!("{} · Unmapped", pitch_str),
                    DisplayNameLanguage::Bilingual => {
                        format!("{} · 未定义 (Unmapped)", pitch_str)
                    }
                },
                NoteLabelFormat::MidiPitchAndName => {
                    format!("[{}] {}", pitch.value(), pitch_str)
                }
                NoteLabelFormat::ShortCodeAndName => format!("UNK - {}", pitch_str),
            }
        }
    }

    pub fn slots_by_family(&self, family: DrumFamily) -> Vec<&DrumSlotSpec> {
        self.slots.values().filter(|s| s.family == family).collect()
    }

    pub fn ordered_slots(&self) -> Vec<&DrumSlotSpec> {
        let mut out = Vec::with_capacity(self.slots.len());
        let mut added = BTreeSet::new();
        for &p in &self.lane_order {
            if let Some(slot) = self.slots.get(&p) {
                out.push(slot);
                added.insert(p);
            }
        }
        for (&p, slot) in &self.slots {
            if !added.contains(&p) {
                out.push(slot);
            }
        }
        out
    }

    pub fn compact_visible_slots(&self) -> Vec<&DrumSlotSpec> {
        self.ordered_slots()
            .into_iter()
            .filter(|s| !s.hidden_in_compact)
            .collect()
    }
}

fn slot_entry(
    pitch: u8,
    short_code: &str,
    display_zh: &str,
    display_en: &str,
    family: DrumFamily,
    articulation: Articulation,
    choke: u8,
    gm_eq: Option<u8>,
    hidden: bool,
    color: u32,
) -> DrumMapResult<DrumSlotSpec> {
    Ok(DrumSlotSpec {
        pitch: MidiPitch::new(pitch)?,
        short_code: short_code.to_string(),
        display_zh: display_zh.to_string(),
        display_en: display_en.to_string(),
        family,
        articulation,
        choke_group: ChokeGroup::new(choke)?,
        default_channel: 9,
        gm_equivalent: match gm_eq {
            Some(v) => Some(MidiPitch::new(v)?),
            None => None,
        },
        velocity_bias: 0,
        velocity_scale_pct: 100,
        hidden_in_compact: hidden,
        lane_color_hex: color,
    })
}

pub fn build_gm_standard_map() -> DrumMapResult<DrumMapProfile> {
    let mut profile = DrumMapProfile {
        id: "gm_standard_v1".to_string(),
        name: "通用 MIDI 鼓组标准".to_string(),
        vendor: "MIDI Association".to_string(),
        schema_version: 1,
        octave_convention: OctaveConvention::RolandC4,
        default_channel: 9,
        slots: BTreeMap::new(),
        lane_order: Vec::new(),
    };
    let entries = [
        (
            35,
            "BD0",
            "原声底鼓",
            "Acoustic Bass Drum",
            DrumFamily::Kick,
            Articulation::AltHit,
            0,
            Some(35),
            false,
            0xD9480F,
        ),
        (
            36,
            "BD1",
            "主底鼓",
            "Bass Drum 1",
            DrumFamily::Kick,
            Articulation::MainHit,
            0,
            Some(36),
            false,
            0xE8590C,
        ),
        (
            37,
            "SS",
            "军鼓敲边",
            "Side Stick",
            DrumFamily::RimAndStick,
            Articulation::SideStick,
            0,
            Some(37),
            false,
            0xF59F00,
        ),
        (
            38,
            "SD1",
            "原声军鼓",
            "Acoustic Snare",
            DrumFamily::Snare,
            Articulation::MainHit,
            0,
            Some(38),
            false,
            0xFCC419,
        ),
        (
            39,
            "CP",
            "拍手",
            "Hand Clap",
            DrumFamily::Clap,
            Articulation::MainHit,
            0,
            Some(39),
            false,
            0xFFD43B,
        ),
        (
            40,
            "SD2",
            "电子军鼓",
            "Electric Snare",
            DrumFamily::Snare,
            Articulation::AltHit,
            0,
            Some(40),
            false,
            0xFAB005,
        ),
        (
            41,
            "LT2",
            "低通鼓2",
            "Low Floor Tom",
            DrumFamily::TomLow,
            Articulation::AltHit,
            0,
            Some(41),
            false,
            0x2B8A3E,
        ),
        (
            42,
            "HHC",
            "闭音踩镲",
            "Closed Hi-Hat",
            DrumFamily::HiHat,
            Articulation::Closed,
            1,
            Some(42),
            false,
            0x1098AD,
        ),
        (
            43,
            "LT1",
            "低通鼓1",
            "High Floor Tom",
            DrumFamily::TomLow,
            Articulation::MainHit,
            0,
            Some(43),
            false,
            0x37B24D,
        ),
        (
            44,
            "HHP",
            "踏板踩镲",
            "Pedal Hi-Hat",
            DrumFamily::HiHat,
            Articulation::Pedal,
            1,
            Some(44),
            false,
            0x0C8599,
        ),
        (
            45,
            "MT2",
            "中低通鼓",
            "Low Tom",
            DrumFamily::TomMid,
            Articulation::AltHit,
            0,
            Some(45),
            false,
            0x40C057,
        ),
        (
            46,
            "HHO",
            "开音踩镲",
            "Open Hi-Hat",
            DrumFamily::HiHat,
            Articulation::Open,
            1,
            Some(46),
            false,
            0x15AABF,
        ),
        (
            47,
            "MT1",
            "中通鼓",
            "Low-Mid Tom",
            DrumFamily::TomMid,
            Articulation::MainHit,
            0,
            Some(47),
            false,
            0x51CF66,
        ),
        (
            48,
            "HT2",
            "高通鼓2",
            "Hi-Mid Tom",
            DrumFamily::TomHigh,
            Articulation::AltHit,
            0,
            Some(48),
            false,
            0x69DB7C,
        ),
        (
            49,
            "CR1",
            "碎音镲1",
            "Crash Cymbal 1",
            DrumFamily::Crash,
            Articulation::MainHit,
            0,
            Some(49),
            false,
            0x7048E8,
        ),
        (
            50,
            "HT1",
            "高通鼓1",
            "High Tom",
            DrumFamily::TomHigh,
            Articulation::MainHit,
            0,
            Some(50),
            false,
            0x8CE99A,
        ),
        (
            51,
            "RD1",
            "叮叮镲1",
            "Ride Cymbal 1",
            DrumFamily::Ride,
            Articulation::Bow,
            0,
            Some(51),
            false,
            0x4263EB,
        ),
        (
            52,
            "CH",
            "中国镲",
            "Chinese Cymbal",
            DrumFamily::China,
            Articulation::MainHit,
            0,
            Some(52),
            false,
            0x5F3DC4,
        ),
        (
            53,
            "RDB",
            "叮叮镲钟",
            "Ride Bell",
            DrumFamily::Ride,
            Articulation::Bell,
            0,
            Some(53),
            false,
            0x364FC7,
        ),
        (
            54,
            "TMB",
            "铃鼓",
            "Tambourine",
            DrumFamily::Percussion,
            Articulation::MainHit,
            0,
            Some(54),
            true,
            0x868E96,
        ),
        (
            55,
            "SPL",
            "水花镲",
            "Splash Cymbal",
            DrumFamily::Splash,
            Articulation::MainHit,
            0,
            Some(55),
            false,
            0x845EF7,
        ),
        (
            56,
            "CB",
            "牛铃",
            "Cowbell",
            DrumFamily::CowbellAndBell,
            Articulation::MainHit,
            0,
            Some(56),
            true,
            0xAE3EC9,
        ),
        (
            57,
            "CR2",
            "碎音镲2",
            "Crash Cymbal 2",
            DrumFamily::Crash,
            Articulation::AltHit,
            0,
            Some(57),
            false,
            0x7950F2,
        ),
        (
            59,
            "RD2",
            "叮叮镲2",
            "Ride Cymbal 2",
            DrumFamily::Ride,
            Articulation::Edge,
            0,
            Some(59),
            true,
            0x4C6EF5,
        ),
    ];
    for (p, code, zh, en, fam, art, choke, gm, hidden, color) in entries {
        profile.insert_slot(slot_entry(
            p, code, zh, en, fam, art, choke, gm, hidden, color,
        )?)?;
    }
    profile.validate()?;
    Ok(profile)
}

pub fn build_ezdrummer_like_map() -> DrumMapResult<DrumMapProfile> {
    let mut profile = DrumMapProfile {
        id: "ez_modern_v1".to_string(),
        name: "EZ 现代鼓组映射".to_string(),
        vendor: "ThirdPartyEZ".to_string(),
        schema_version: 1,
        octave_convention: OctaveConvention::YamahaC3,
        default_channel: 0,
        slots: BTreeMap::new(),
        lane_order: Vec::new(),
    };
    let entries = [
        (
            36,
            "BD",
            "底鼓主击",
            "Kick Hit",
            DrumFamily::Kick,
            Articulation::MainHit,
            0,
            Some(36),
            false,
            0xE8590C,
        ),
        (
            38,
            "SD",
            "军鼓中心",
            "Snare Center",
            DrumFamily::Snare,
            Articulation::MainHit,
            0,
            Some(38),
            false,
            0xFCC419,
        ),
        (
            40,
            "SDR",
            "军鼓压边",
            "Snare Rimshot",
            DrumFamily::Snare,
            Articulation::Rimshot,
            0,
            Some(38),
            false,
            0xFAB005,
        ),
        (
            37,
            "SS",
            "军鼓敲边",
            "Snare SideStick",
            DrumFamily::RimAndStick,
            Articulation::SideStick,
            0,
            Some(37),
            false,
            0xF59F00,
        ),
        (
            42,
            "HHC",
            "踩镲闭音",
            "Hi-Hat Closed",
            DrumFamily::HiHat,
            Articulation::Closed,
            1,
            Some(42),
            false,
            0x1098AD,
        ),
        (
            44,
            "HHP",
            "踩镲脚踏",
            "Hi-Hat Pedal",
            DrumFamily::HiHat,
            Articulation::Pedal,
            1,
            Some(44),
            false,
            0x0C8599,
        ),
        (
            46,
            "HHO",
            "踩镲全开",
            "Hi-Hat Open",
            DrumFamily::HiHat,
            Articulation::Open,
            1,
            Some(46),
            false,
            0x15AABF,
        ),
        (
            24,
            "HHH",
            "踩镲半开",
            "Hi-Hat Half Open",
            DrumFamily::HiHat,
            Articulation::HalfOpen,
            1,
            Some(46),
            false,
            0x22B8CF,
        ),
        (
            48,
            "T1",
            "通鼓1",
            "Rack Tom 1",
            DrumFamily::TomHigh,
            Articulation::MainHit,
            0,
            Some(50),
            false,
            0x69DB7C,
        ),
        (
            45,
            "T2",
            "通鼓2",
            "Rack Tom 2",
            DrumFamily::TomMid,
            Articulation::MainHit,
            0,
            Some(47),
            false,
            0x40C057,
        ),
        (
            43,
            "FT",
            "落地通鼓",
            "Floor Tom",
            DrumFamily::TomLow,
            Articulation::MainHit,
            0,
            Some(43),
            false,
            0x2B8A3E,
        ),
        (
            49,
            "CR1",
            "碎音镲左",
            "Crash Left",
            DrumFamily::Crash,
            Articulation::MainHit,
            0,
            Some(49),
            false,
            0x7048E8,
        ),
        (
            54,
            "CR1K",
            "碎音镲左抓停",
            "Crash Left Choke",
            DrumFamily::Crash,
            Articulation::Choke,
            2,
            Some(49),
            true,
            0x6741D9,
        ),
        (
            57,
            "CR2",
            "碎音镲右",
            "Crash Right",
            DrumFamily::Crash,
            Articulation::AltHit,
            0,
            Some(57),
            false,
            0x7950F2,
        ),
        (
            51,
            "RDB",
            "叮叮镲面",
            "Ride Bow",
            DrumFamily::Ride,
            Articulation::Bow,
            0,
            Some(51),
            false,
            0x4263EB,
        ),
        (
            53,
            "RDL",
            "叮叮镲帽",
            "Ride Bell",
            DrumFamily::Ride,
            Articulation::Bell,
            0,
            Some(53),
            false,
            0x364FC7,
        ),
        (
            52,
            "CH",
            "中国镲",
            "China Hit",
            DrumFamily::China,
            Articulation::MainHit,
            0,
            Some(52),
            false,
            0x5F3DC4,
        ),
        (
            55,
            "SPL",
            "水花镲",
            "Splash Hit",
            DrumFamily::Splash,
            Articulation::MainHit,
            0,
            Some(55),
            false,
            0x845EF7,
        ),
    ];
    for (p, code, zh, en, fam, art, choke, gm, hidden, color) in entries {
        profile.insert_slot(slot_entry(
            p, code, zh, en, fam, art, choke, gm, hidden, color,
        )?)?;
    }
    profile.validate()?;
    Ok(profile)
}

pub fn build_ssd_like_map() -> DrumMapResult<DrumMapProfile> {
    let mut profile = DrumMapProfile {
        id: "ssd_studio_v1".to_string(),
        name: "SSD 棚录鼓组映射".to_string(),
        vendor: "ThirdPartySSD".to_string(),
        schema_version: 1,
        octave_convention: OctaveConvention::YamahaC3,
        default_channel: 0,
        slots: BTreeMap::new(),
        lane_order: Vec::new(),
    };
    let entries = [
        (
            36,
            "KCK",
            "底鼓",
            "Kick",
            DrumFamily::Kick,
            Articulation::MainHit,
            0,
            Some(36),
            false,
            0xE8590C,
        ),
        (
            38,
            "SNR",
            "军鼓主击",
            "Snare Hit",
            DrumFamily::Snare,
            Articulation::MainHit,
            0,
            Some(38),
            false,
            0xFCC419,
        ),
        (
            40,
            "SRS",
            "军鼓压边",
            "Snare Rimshot",
            DrumFamily::Snare,
            Articulation::Rimshot,
            0,
            Some(38),
            false,
            0xFAB005,
        ),
        (
            37,
            "SS",
            "军鼓敲边",
            "Snare Sidestick",
            DrumFamily::RimAndStick,
            Articulation::SideStick,
            0,
            Some(37),
            false,
            0xF59F00,
        ),
        (
            42,
            "HHC",
            "闭音踩镲",
            "HH Closed",
            DrumFamily::HiHat,
            Articulation::Closed,
            1,
            Some(42),
            false,
            0x1098AD,
        ),
        (
            44,
            "HHP",
            "脚踏踩镲",
            "HH Pedal",
            DrumFamily::HiHat,
            Articulation::Pedal,
            1,
            Some(44),
            false,
            0x0C8599,
        ),
        (
            46,
            "HHO",
            "开音踩镲",
            "HH Open",
            DrumFamily::HiHat,
            Articulation::Open,
            1,
            Some(46),
            false,
            0x15AABF,
        ),
        (
            48,
            "TM1",
            "高通鼓",
            "Tom 1",
            DrumFamily::TomHigh,
            Articulation::MainHit,
            0,
            Some(50),
            false,
            0x69DB7C,
        ),
        (
            45,
            "TM2",
            "中通鼓",
            "Tom 2",
            DrumFamily::TomMid,
            Articulation::MainHit,
            0,
            Some(47),
            false,
            0x40C057,
        ),
        (
            43,
            "TM3",
            "低通鼓",
            "Tom 3",
            DrumFamily::TomLow,
            Articulation::MainHit,
            0,
            Some(43),
            false,
            0x2B8A3E,
        ),
        (
            49,
            "CRL",
            "左碎音镲",
            "Crash Left",
            DrumFamily::Crash,
            Articulation::MainHit,
            0,
            Some(49),
            false,
            0x7048E8,
        ),
        (
            57,
            "CRR",
            "右碎音镲",
            "Crash Right",
            DrumFamily::Crash,
            Articulation::AltHit,
            0,
            Some(57),
            false,
            0x7950F2,
        ),
        (
            51,
            "RDB",
            "叮叮镲面",
            "Ride Bow",
            DrumFamily::Ride,
            Articulation::Bow,
            0,
            Some(51),
            false,
            0x4263EB,
        ),
        (
            53,
            "RBL",
            "叮叮镲帽",
            "Ride Bell",
            DrumFamily::Ride,
            Articulation::Bell,
            0,
            Some(53),
            false,
            0x364FC7,
        ),
        (
            52,
            "CHN",
            "中国镲",
            "China",
            DrumFamily::China,
            Articulation::MainHit,
            0,
            Some(52),
            false,
            0x5F3DC4,
        ),
        (
            55,
            "SPL",
            "水花镲",
            "Splash",
            DrumFamily::Splash,
            Articulation::MainHit,
            0,
            Some(55),
            false,
            0x845EF7,
        ),
        (
            39,
            "CLP",
            "拍手",
            "Clap",
            DrumFamily::Clap,
            Articulation::MainHit,
            0,
            Some(39),
            false,
            0xFFD43B,
        ),
    ];
    for (p, code, zh, en, fam, art, choke, gm, hidden, color) in entries {
        profile.insert_slot(slot_entry(
            p, code, zh, en, fam, art, choke, gm, hidden, color,
        )?)?;
    }
    profile.validate()?;
    Ok(profile)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnmappedPolicy {
    PassThrough,
    Drop,
    FallbackToPitch(u8),
    FallbackToFamilyDefault,
    ErrorStrict,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DuplicateTargetPolicy {
    KeepFirst,
    PreferMainHit,
    AllowManyToOne,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemapRule {
    pub source_pitch: MidiPitch,
    pub target_pitch: MidiPitch,
    pub velocity_offset: i8,
    pub velocity_scale_pct: u16,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrumRemapTable {
    pub source_map_id: String,
    pub target_map_id: String,
    pub rules: BTreeMap<u8, RemapRule>,
    pub unmapped_policy: UnmappedPolicy,
    pub duplicate_policy: DuplicateTargetPolicy,
}

fn find_best_target_slot<'a>(
    source: &DrumSlotSpec,
    target: &'a DrumMapProfile,
) -> Option<(&'a DrumSlotSpec, &'static str)> {
    if let Some(exact) = target.slots.get(&source.pitch.value())
        && exact.family == source.family
        && exact.articulation == source.articulation
    {
        return Some((exact, "同键位同分类同奏法精确匹配"));
    }
    if let Some(gm_pitch) = source.gm_equivalent {
        if let Some(cand) = target
            .slots
            .values()
            .find(|t| t.gm_equivalent == Some(gm_pitch) && t.articulation == source.articulation)
        {
            return Some((cand, "GM 标准等价键位与奏法匹配"));
        }
        if let Some(cand) = target
            .slots
            .values()
            .find(|t| t.gm_equivalent == Some(gm_pitch) && t.family == source.family)
        {
            return Some((cand, "GM 标准等价键位匹配"));
        }
    }
    if let Some(cand) = target
        .slots
        .values()
        .find(|t| t.family == source.family && t.articulation == source.articulation)
    {
        return Some((cand, "鼓组分类与奏法语义匹配"));
    }
    if let Some(cand) = target
        .slots
        .values()
        .find(|t| t.family == source.family && t.articulation == Articulation::MainHit)
    {
        return Some((cand, "同分类回退至主击奏法"));
    }
    if let Some(cand) = target.slots.values().find(|t| t.family == source.family) {
        return Some((cand, "同分类回退至首个可用键位"));
    }
    None
}

pub fn compile_remap_table(
    source: &DrumMapProfile,
    target: &DrumMapProfile,
    unmapped_policy: UnmappedPolicy,
    duplicate_policy: DuplicateTargetPolicy,
) -> DrumMapResult<DrumRemapTable> {
    source.validate()?;
    target.validate()?;
    if let UnmappedPolicy::FallbackToPitch(fb) = unmapped_policy {
        let _ = MidiPitch::new(fb)?;
    }

    let mut rules = BTreeMap::new();
    let mut target_owners: BTreeMap<u8, (u8, Articulation)> = BTreeMap::new();

    for (&src_key, src_slot) in &source.slots {
        match find_best_target_slot(src_slot, target) {
            Some((dst_slot, reason)) => {
                let dst_key = dst_slot.pitch.value();
                let should_insert = match duplicate_policy {
                    DuplicateTargetPolicy::AllowManyToOne => true,
                    DuplicateTargetPolicy::KeepFirst => !target_owners.contains_key(&dst_key),
                    DuplicateTargetPolicy::PreferMainHit => match target_owners.get(&dst_key) {
                        None => true,
                        Some(&(prev_src, prev_art)) => {
                            if src_slot.articulation == Articulation::MainHit
                                && prev_art != Articulation::MainHit
                            {
                                rules.remove(&prev_src);
                                true
                            } else {
                                false
                            }
                        }
                    },
                };
                if should_insert {
                    let vel_offset = dst_slot
                        .velocity_bias
                        .saturating_sub(src_slot.velocity_bias);
                    let scale = if src_slot.velocity_scale_pct == 0 {
                        100
                    } else {
                        ((u32::from(dst_slot.velocity_scale_pct) * 100)
                            / u32::from(src_slot.velocity_scale_pct))
                        .clamp(10, 400) as u16
                    };
                    rules.insert(
                        src_key,
                        RemapRule {
                            source_pitch: src_slot.pitch,
                            target_pitch: dst_slot.pitch,
                            velocity_offset: vel_offset,
                            velocity_scale_pct: scale,
                            reason: reason.to_string(),
                        },
                    );
                    target_owners.insert(dst_key, (src_key, src_slot.articulation));
                }
            }
            None => match unmapped_policy {
                UnmappedPolicy::ErrorStrict => {
                    return Err(DrumMapError::UnmappedPitch { pitch: src_key });
                }
                UnmappedPolicy::FallbackToPitch(fb) => {
                    rules.insert(
                        src_key,
                        RemapRule {
                            source_pitch: src_slot.pitch,
                            target_pitch: MidiPitch::new(fb)?,
                            velocity_offset: 0,
                            velocity_scale_pct: 100,
                            reason: "回退至指定默认键位".to_string(),
                        },
                    );
                }
                UnmappedPolicy::FallbackToFamilyDefault => {
                    if let Some(first) = target.slots.values().next() {
                        rules.insert(
                            src_key,
                            RemapRule {
                                source_pitch: src_slot.pitch,
                                target_pitch: first.pitch,
                                velocity_offset: 0,
                                velocity_scale_pct: 100,
                                reason: "回退至目标首槽位".to_string(),
                            },
                        );
                    }
                }
                UnmappedPolicy::PassThrough | UnmappedPolicy::Drop => {}
            },
        }
    }

    Ok(DrumRemapTable {
        source_map_id: source.id.clone(),
        target_map_id: target.id.clone(),
        rules,
        unmapped_policy,
        duplicate_policy,
    })
}

pub fn apply_velocity_transform(velocity: u8, offset: i8, scale_pct: u16) -> DrumMapResult<u8> {
    if velocity > 127 {
        return Err(DrumMapError::InvalidVelocity { value: velocity });
    }
    if !(10..=400).contains(&scale_pct) {
        return Err(DrumMapError::InvalidVelocityScale { value: scale_pct });
    }
    if velocity == 0 {
        return Ok(0);
    }
    let scaled = (u32::from(velocity) * u32::from(scale_pct)) / 100;
    let biased = (scaled as i32) + i32::from(offset);
    Ok(biased.clamp(1, 127) as u8)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemapOutcome {
    Mapped,
    PassedThrough,
    FallbackMapped,
    Dropped,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrumMidiEvent {
    pub tick: u64,
    pub channel: u8,
    pub pitch: u8,
    pub velocity: u8,
    pub duration_ticks: u64,
}

impl DrumMidiEvent {
    pub fn validate(&self) -> DrumMapResult<()> {
        if self.channel > 15 {
            return Err(DrumMapError::InvalidChannel {
                value: self.channel,
            });
        }
        if self.pitch > 127 {
            return Err(DrumMapError::InvalidPitch { value: self.pitch });
        }
        if self.velocity > 127 {
            return Err(DrumMapError::InvalidVelocity {
                value: self.velocity,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemapReport {
    pub events: Vec<DrumMidiEvent>,
    pub mapped_count: usize,
    pub passed_through_count: usize,
    pub fallback_count: usize,
    pub dropped_count: usize,
    pub unmapped_pitches: BTreeSet<u8>,
    pub collision_targets: BTreeMap<u8, Vec<u8>>,
}

pub fn remap_single_pitch(
    table: &DrumRemapTable,
    pitch: MidiPitch,
    velocity: u8,
) -> DrumMapResult<Option<(MidiPitch, u8, RemapOutcome)>> {
    if velocity > 127 {
        return Err(DrumMapError::InvalidVelocity { value: velocity });
    }
    if let Some(rule) = table.rules.get(&pitch.value()) {
        let new_vel =
            apply_velocity_transform(velocity, rule.velocity_offset, rule.velocity_scale_pct)?;
        let outcome = if rule.reason.contains("回退") {
            RemapOutcome::FallbackMapped
        } else {
            RemapOutcome::Mapped
        };
        return Ok(Some((rule.target_pitch, new_vel, outcome)));
    }
    match table.unmapped_policy {
        UnmappedPolicy::PassThrough => Ok(Some((pitch, velocity, RemapOutcome::PassedThrough))),
        UnmappedPolicy::Drop => Ok(None),
        UnmappedPolicy::FallbackToPitch(fb) => Ok(Some((
            MidiPitch::new(fb)?,
            velocity,
            RemapOutcome::FallbackMapped,
        ))),
        UnmappedPolicy::FallbackToFamilyDefault => {
            Ok(Some((pitch, velocity, RemapOutcome::PassedThrough)))
        }
        UnmappedPolicy::ErrorStrict => Err(DrumMapError::UnmappedPitch {
            pitch: pitch.value(),
        }),
    }
}

pub fn remap_events(
    table: &DrumRemapTable,
    events: &[DrumMidiEvent],
    target_channel: Option<u8>,
) -> DrumMapResult<RemapReport> {
    if let Some(ch) = target_channel
        && ch > 15
    {
        return Err(DrumMapError::InvalidChannel { value: ch });
    }
    let mut target_sources: BTreeMap<u8, BTreeSet<u8>> = BTreeMap::new();
    for rule in table.rules.values() {
        target_sources
            .entry(rule.target_pitch.value())
            .or_default()
            .insert(rule.source_pitch.value());
    }
    let mut collision_targets = BTreeMap::new();
    for (dst, srcs) in target_sources {
        if srcs.len() > 1 {
            collision_targets.insert(dst, srcs.into_iter().collect());
        }
    }

    let mut out = Vec::with_capacity(events.len());
    let mut mapped_count = 0usize;
    let mut passed_through_count = 0usize;
    let mut fallback_count = 0usize;
    let mut dropped_count = 0usize;
    let mut unmapped_pitches = BTreeSet::new();

    for ev in events {
        ev.validate()?;
        let pitch = MidiPitch::new(ev.pitch)?;
        match remap_single_pitch(table, pitch, ev.velocity)? {
            Some((new_pitch, new_vel, outcome)) => {
                match outcome {
                    RemapOutcome::Mapped => mapped_count += 1,
                    RemapOutcome::PassedThrough => {
                        passed_through_count += 1;
                        unmapped_pitches.insert(ev.pitch);
                    }
                    RemapOutcome::FallbackMapped => {
                        fallback_count += 1;
                        if !table.rules.contains_key(&ev.pitch) {
                            unmapped_pitches.insert(ev.pitch);
                        }
                    }
                    RemapOutcome::Dropped => dropped_count += 1,
                }
                out.push(DrumMidiEvent {
                    tick: ev.tick,
                    channel: match target_channel {
                        Some(ch) => ch,
                        None => ev.channel,
                    },
                    pitch: new_pitch.value(),
                    velocity: new_vel,
                    duration_ticks: ev.duration_ticks,
                });
            }
            None => {
                dropped_count += 1;
                unmapped_pitches.insert(ev.pitch);
            }
        }
    }

    Ok(RemapReport {
        events: out,
        mapped_count,
        passed_through_count,
        fallback_count,
        dropped_count,
        unmapped_pitches,
        collision_targets,
    })
}

pub fn apply_choke_groups(
    profile: &DrumMapProfile,
    events: &[DrumMidiEvent],
) -> DrumMapResult<Vec<DrumMidiEvent>> {
    profile.validate()?;
    let mut sorted = events.to_vec();
    for ev in &sorted {
        ev.validate()?;
    }
    sorted.sort_by_key(|e| (e.tick, e.pitch));
    let mut active_by_group: BTreeMap<u8, usize> = BTreeMap::new();
    for idx in 0..sorted.len() {
        let pitch = sorted[idx].pitch;
        let tick = sorted[idx].tick;
        let group = match profile.slots.get(&pitch) {
            Some(s) => s.choke_group,
            None => ChokeGroup::None,
        };
        if let ChokeGroup::Group(g) = group {
            if let Some(&prev_idx) = active_by_group.get(&g) {
                let prev_start = sorted[prev_idx].tick;
                let prev_end = prev_start.saturating_add(sorted[prev_idx].duration_ticks);
                if tick > prev_start && prev_end > tick {
                    sorted[prev_idx].duration_ticks = tick.saturating_sub(prev_start);
                }
            }
            active_by_group.insert(g, idx);
        }
    }
    Ok(sorted)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoundTripMetrics {
    pub total_slots: usize,
    pub exact_pitch_matches: usize,
    pub lossy_matches: usize,
    pub unmapped_slots: usize,
    pub fidelity_bps: u16,
}

pub fn evaluate_round_trip(
    source: &DrumMapProfile,
    forward: &DrumRemapTable,
    backward: &DrumRemapTable,
) -> DrumMapResult<RoundTripMetrics> {
    if forward.source_map_id != source.id {
        return Err(DrumMapError::ProfileMismatch {
            expected: source.id.clone(),
            actual: forward.source_map_id.clone(),
        });
    }
    if backward.target_map_id != source.id {
        return Err(DrumMapError::ProfileMismatch {
            expected: source.id.clone(),
            actual: backward.target_map_id.clone(),
        });
    }
    let total_slots = source.slots.len();
    let mut exact = 0usize;
    let mut lossy = 0usize;
    let mut unmapped = 0usize;

    for (&p, _) in &source.slots {
        let pitch = MidiPitch::new(p)?;
        match remap_single_pitch(forward, pitch, 100)? {
            None => unmapped += 1,
            Some((mid_pitch, _, _)) => match remap_single_pitch(backward, mid_pitch, 100)? {
                None => unmapped += 1,
                Some((end_pitch, _, _)) => {
                    if end_pitch.value() == p {
                        exact += 1;
                    } else {
                        lossy += 1;
                    }
                }
            },
        }
    }
    let fidelity_bps = if total_slots == 0 {
        10_000
    } else {
        ((exact * 10_000 + lossy * 5_000) / total_slots) as u16
    };
    Ok(RoundTripMetrics {
        total_slots,
        exact_pitch_matches: exact,
        lossy_matches: lossy,
        unmapped_slots: unmapped,
        fidelity_bps,
    })
}

pub fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

fn sanitize_field(text: &str) -> String {
    text.replace(['|', '\n', '\r'], " ")
}

pub fn encode_profile_text(profile: &DrumMapProfile) -> DrumMapResult<String> {
    profile.validate()?;
    let mut body = String::new();
    body.push_str("DRUM_MAP_V1\n");
    body.push_str(&format!(
        "META|{}|{}|{}|{}|{}|{}\n",
        sanitize_field(&profile.id),
        sanitize_field(&profile.name),
        sanitize_field(&profile.vendor),
        profile.schema_version,
        profile.octave_convention.code(),
        profile.default_channel
    ));
    let mut lane_tokens = Vec::with_capacity(profile.lane_order.len());
    for &p in &profile.lane_order {
        lane_tokens.push(p.to_string());
    }
    body.push_str(&format!("LANES|{}\n", lane_tokens.join(",")));
    for slot in profile.slots.values() {
        let gm_str = match slot.gm_equivalent {
            Some(p) => p.value().to_string(),
            None => "-".to_string(),
        };
        body.push_str(&format!(
            "SLOT|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{:06x}\n",
            slot.pitch.value(),
            sanitize_field(&slot.short_code),
            sanitize_field(&slot.display_zh),
            sanitize_field(&slot.display_en),
            slot.family.code(),
            slot.articulation.code(),
            slot.choke_group.raw(),
            slot.default_channel,
            gm_str,
            slot.velocity_bias,
            slot.velocity_scale_pct,
            u8::from(slot.hidden_in_compact),
            slot.lane_color_hex
        ));
    }
    let checksum = fnv1a64(body.as_bytes());
    body.push_str(&format!("CHECKSUM={:016x}\n", checksum));
    Ok(body)
}

pub fn decode_profile_text(text: &str) -> DrumMapResult<DrumMapProfile> {
    let lines: Vec<&str> = text.lines().collect();
    if lines.is_empty() || lines[0] != "DRUM_MAP_V1" {
        return Err(DrumMapError::InvalidCodecHeader {
            line: match lines.first() {
                Some(&s) => s,
                None => "",
            }
            .to_string(),
        });
    }
    let mut checksum_line: Option<u64> = None;
    let mut body = String::new();
    let mut profile: Option<DrumMapProfile> = None;
    let mut lane_order: Vec<u8> = Vec::new();
    let mut slots: BTreeMap<u8, DrumSlotSpec> = BTreeMap::new();

    for (idx, &line) in lines.iter().enumerate() {
        let line_no = idx + 1;
        if let Some(hex) = line.strip_prefix("CHECKSUM=") {
            let parsed =
                u64::from_str_radix(hex, 16).map_err(|_| DrumMapError::InvalidCodecLine {
                    line_no,
                    detail: "校验和不是合法的十六进制数".to_string(),
                })?;
            checksum_line = Some(parsed);
            break;
        }
        body.push_str(line);
        body.push('\n');
        if idx == 0 || line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split('|').collect();
        match parts[0] {
            "META" => {
                if parts.len() != 7 {
                    return Err(DrumMapError::InvalidCodecLine {
                        line_no,
                        detail: "META 字段数量不正确".to_string(),
                    });
                }
                let schema_version =
                    parts[4]
                        .parse::<u16>()
                        .map_err(|_| DrumMapError::InvalidCodecLine {
                            line_no,
                            detail: "架构版本号解析失败".to_string(),
                        })?;
                let default_channel =
                    parts[6]
                        .parse::<u8>()
                        .map_err(|_| DrumMapError::InvalidCodecLine {
                            line_no,
                            detail: "默认通道解析失败".to_string(),
                        })?;
                profile = Some(DrumMapProfile {
                    id: parts[1].to_string(),
                    name: parts[2].to_string(),
                    vendor: parts[3].to_string(),
                    schema_version,
                    octave_convention: OctaveConvention::from_code(parts[5])?,
                    default_channel,
                    slots: BTreeMap::new(),
                    lane_order: Vec::new(),
                });
            }
            "LANES" => {
                if parts.len() != 2 {
                    return Err(DrumMapError::InvalidCodecLine {
                        line_no,
                        detail: "LANES 字段数量不正确".to_string(),
                    });
                }
                if !parts[1].is_empty() {
                    for tok in parts[1].split(',') {
                        let p = tok
                            .parse::<u8>()
                            .map_err(|_| DrumMapError::InvalidCodecLine {
                                line_no,
                                detail: format!("泳道音高解析失败：{}", tok),
                            })?;
                        lane_order.push(p);
                    }
                }
            }
            "SLOT" => {
                if parts.len() != 14 {
                    return Err(DrumMapError::InvalidCodecLine {
                        line_no,
                        detail: "SLOT 字段数量不正确".to_string(),
                    });
                }
                let pitch = parts[1]
                    .parse::<u8>()
                    .map_err(|_| DrumMapError::InvalidCodecLine {
                        line_no,
                        detail: "槽位音高解析失败".to_string(),
                    })?;
                let art_code =
                    parts[6]
                        .parse::<u8>()
                        .map_err(|_| DrumMapError::InvalidCodecLine {
                            line_no,
                            detail: "奏法编码解析失败".to_string(),
                        })?;
                let choke_raw =
                    parts[7]
                        .parse::<u8>()
                        .map_err(|_| DrumMapError::InvalidCodecLine {
                            line_no,
                            detail: "止音组解析失败".to_string(),
                        })?;
                let channel =
                    parts[8]
                        .parse::<u8>()
                        .map_err(|_| DrumMapError::InvalidCodecLine {
                            line_no,
                            detail: "通道解析失败".to_string(),
                        })?;
                let gm_eq = if parts[9] == "-" {
                    None
                } else {
                    let g = parts[9]
                        .parse::<u8>()
                        .map_err(|_| DrumMapError::InvalidCodecLine {
                            line_no,
                            detail: "GM 等价键位解析失败".to_string(),
                        })?;
                    Some(MidiPitch::new(g)?)
                };
                let vel_bias =
                    parts[10]
                        .parse::<i8>()
                        .map_err(|_| DrumMapError::InvalidCodecLine {
                            line_no,
                            detail: "力度偏移解析失败".to_string(),
                        })?;
                let vel_scale =
                    parts[11]
                        .parse::<u16>()
                        .map_err(|_| DrumMapError::InvalidCodecLine {
                            line_no,
                            detail: "力度缩放解析失败".to_string(),
                        })?;
                let hidden = parts[12] != "0";
                let color = u32::from_str_radix(parts[13], 16).map_err(|_| {
                    DrumMapError::InvalidCodecLine {
                        line_no,
                        detail: "颜色值解析失败".to_string(),
                    }
                })?;
                if slots.contains_key(&pitch) {
                    return Err(DrumMapError::DuplicatePitch { pitch });
                }
                slots.insert(
                    pitch,
                    DrumSlotSpec {
                        pitch: MidiPitch::new(pitch)?,
                        short_code: parts[2].to_string(),
                        display_zh: parts[3].to_string(),
                        display_en: parts[4].to_string(),
                        family: DrumFamily::from_code(parts[5])?,
                        articulation: Articulation::from_code(art_code)?,
                        choke_group: ChokeGroup::new(choke_raw)?,
                        default_channel: channel,
                        gm_equivalent: gm_eq,
                        velocity_bias: vel_bias,
                        velocity_scale_pct: vel_scale,
                        hidden_in_compact: hidden,
                        lane_color_hex: color,
                    },
                );
            }
            other => {
                return Err(DrumMapError::InvalidCodecLine {
                    line_no,
                    detail: format!("未知记录类型：{}", other),
                });
            }
        }
    }

    let expected = checksum_line.ok_or(DrumMapError::MissingChecksum)?;
    let actual = fnv1a64(body.as_bytes());
    if expected != actual {
        return Err(DrumMapError::ChecksumMismatch { expected, actual });
    }
    let mut prof = profile.ok_or(DrumMapError::InvalidCodecLine {
        line_no: 2,
        detail: "缺少 META 记录".to_string(),
    })?;
    prof.slots = slots;
    prof.lane_order = lane_order;
    prof.validate()?;
    Ok(prof)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileDiff {
    pub added_pitches: Vec<u8>,
    pub removed_pitches: Vec<u8>,
    pub modified_pitches: Vec<u8>,
}

pub fn diff_profiles(left: &DrumMapProfile, right: &DrumMapProfile) -> ProfileDiff {
    let mut added_pitches = Vec::new();
    let mut removed_pitches = Vec::new();
    let mut modified_pitches = Vec::new();
    for (&p, lslot) in &left.slots {
        match right.slots.get(&p) {
            None => removed_pitches.push(p),
            Some(rslot) => {
                if lslot != rslot {
                    modified_pitches.push(p);
                }
            }
        }
    }
    for &p in right.slots.keys() {
        if !left.slots.contains_key(&p) {
            added_pitches.push(p);
        }
    }
    ProfileDiff {
        added_pitches,
        removed_pitches,
        modified_pitches,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileAuditReport {
    pub slot_count: usize,
    pub gm_linked_count: usize,
    pub unlinked_pitches: Vec<u8>,
    pub choke_group_counts: BTreeMap<u8, usize>,
    pub family_counts: BTreeMap<DrumFamily, usize>,
    pub fingerprint: u64,
}

pub fn audit_profile(profile: &DrumMapProfile) -> DrumMapResult<ProfileAuditReport> {
    profile.validate()?;
    let mut gm_linked_count = 0usize;
    let mut unlinked_pitches = Vec::new();
    let mut choke_group_counts: BTreeMap<u8, usize> = BTreeMap::new();
    let mut family_counts: BTreeMap<DrumFamily, usize> = BTreeMap::new();
    for (&p, slot) in &profile.slots {
        if slot.gm_equivalent.is_some() {
            gm_linked_count += 1;
        } else {
            unlinked_pitches.push(p);
        }
        if let ChokeGroup::Group(g) = slot.choke_group {
            *choke_group_counts.entry(g).or_insert(0) += 1;
        }
        *family_counts.entry(slot.family).or_insert(0) += 1;
    }
    let encoded = encode_profile_text(profile)?;
    Ok(ProfileAuditReport {
        slot_count: profile.slots.len(),
        gm_linked_count,
        unlinked_pitches,
        choke_group_counts,
        family_counts,
        fingerprint: fnv1a64(encoded.as_bytes()),
    })
}
