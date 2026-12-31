use std::collections::BTreeSet;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TrackColorRole {
    Vocal,
    Drum,
    Bass,
    Guitar,
    Keys,
    Synth,
    Strings,
    Brass,
    Woodwind,
    Percussion,
    FxReturn,
    GroupBus,
    Master,
    Audio,
    Midi,
    Folder,
    Marker,
}

impl TrackColorRole {
    pub fn all() -> [Self; 17] {
        [
            Self::Vocal,
            Self::Drum,
            Self::Bass,
            Self::Guitar,
            Self::Keys,
            Self::Synth,
            Self::Strings,
            Self::Brass,
            Self::Woodwind,
            Self::Percussion,
            Self::FxReturn,
            Self::GroupBus,
            Self::Master,
            Self::Audio,
            Self::Midi,
            Self::Folder,
            Self::Marker,
        ]
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Vocal => "人声",
            Self::Drum => "鼓组",
            Self::Bass => "贝斯",
            Self::Guitar => "吉他",
            Self::Keys => "键盘",
            Self::Synth => "合成器",
            Self::Strings => "弦乐",
            Self::Brass => "铜管",
            Self::Woodwind => "木管",
            Self::Percussion => "打击乐",
            Self::FxReturn => "效果返回",
            Self::GroupBus => "编组总线",
            Self::Master => "主总线",
            Self::Audio => "音频",
            Self::Midi => "MIDI",
            Self::Folder => "文件夹",
            Self::Marker => "标记",
        }
    }

    pub fn default_icon(self) -> TrackIconKind {
        match self {
            Self::Vocal => TrackIconKind::Microphone,
            Self::Drum => TrackIconKind::DrumKit,
            Self::Bass => TrackIconKind::BassGuitar,
            Self::Guitar => TrackIconKind::ElectricGuitar,
            Self::Keys => TrackIconKind::Piano,
            Self::Synth => TrackIconKind::Waveform,
            Self::Strings => TrackIconKind::Violin,
            Self::Brass => TrackIconKind::Trumpet,
            Self::Woodwind => TrackIconKind::Flute,
            Self::Percussion => TrackIconKind::Bongo,
            Self::FxReturn => TrackIconKind::Sparkles,
            Self::GroupBus => TrackIconKind::Layers,
            Self::Master => TrackIconKind::Sliders,
            Self::Audio => TrackIconKind::AudioClip,
            Self::Midi => TrackIconKind::MidiNotes,
            Self::Folder => TrackIconKind::Folder,
            Self::Marker => TrackIconKind::Flag,
        }
    }

    pub fn default_palette_index(self) -> usize {
        match self {
            Self::Vocal => 0,
            Self::Drum => 1,
            Self::Bass => 2,
            Self::Guitar => 3,
            Self::Keys => 4,
            Self::Synth => 5,
            Self::Strings => 6,
            Self::Brass => 7,
            Self::Woodwind => 8,
            Self::Percussion => 9,
            Self::FxReturn => 10,
            Self::GroupBus => 11,
            Self::Master => 12,
            Self::Audio => 13,
            Self::Midi => 14,
            Self::Folder => 15,
            Self::Marker => 6,
        }
    }

    pub fn from_category_hint(hint: &str) -> Self {
        let lower = hint.trim().to_ascii_lowercase();
        let raw = hint.trim();
        if raw.contains("人声")
            || raw.contains("唱")
            || lower.contains("vocal")
            || lower.contains("vox")
            || lower.contains("mic")
        {
            Self::Vocal
        } else if raw.contains("鼓组")
            || raw.contains("军鼓")
            || raw.contains("底鼓")
            || raw.contains("鼓")
            || lower.contains("drum")
            || lower.contains("kick")
            || lower.contains("snare")
        {
            Self::Drum
        } else if raw.contains("贝斯") || lower.contains("bass") {
            Self::Bass
        } else if raw.contains("吉他") || lower.contains("guitar") || lower.contains("gtr") {
            Self::Guitar
        } else if raw.contains("钢琴")
            || raw.contains("键盘")
            || raw.contains("电钢")
            || lower.contains("piano")
            || lower.contains("keys")
            || lower.contains("organ")
        {
            Self::Keys
        } else if raw.contains("合成")
            || raw.contains("铺底")
            || lower.contains("synth")
            || lower.contains("pad")
            || lower.contains("lead")
        {
            Self::Synth
        } else if raw.contains("弦乐")
            || raw.contains("提琴")
            || lower.contains("string")
            || lower.contains("violin")
            || lower.contains("cello")
        {
            Self::Strings
        } else if raw.contains("铜管")
            || raw.contains("小号")
            || lower.contains("brass")
            || lower.contains("trumpet")
            || lower.contains("horn")
        {
            Self::Brass
        } else if raw.contains("木管")
            || raw.contains("长笛")
            || lower.contains("woodwind")
            || lower.contains("flute")
            || lower.contains("sax")
        {
            Self::Woodwind
        } else if raw.contains("打击") || lower.contains("perc") {
            Self::Percussion
        } else if raw.contains("效果")
            || raw.contains("混响")
            || raw.contains("延迟")
            || lower.contains("fx")
            || lower.contains("reverb")
            || lower.contains("delay")
            || lower.contains("return")
        {
            Self::FxReturn
        } else if raw.contains("编组")
            || raw.contains("总线")
            || lower.contains("bus")
            || lower.contains("group")
        {
            Self::GroupBus
        } else if raw.contains("母带") || raw.contains("主总线") || lower.contains("master") {
            Self::Master
        } else if raw.contains("文件夹") || lower.contains("folder") {
            Self::Folder
        } else if raw.contains("标记") || lower.contains("marker") {
            Self::Marker
        } else if lower.contains("midi") || lower.contains("inst") {
            Self::Midi
        } else {
            Self::Audio
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TrackIconKind {
    Microphone,
    DrumKit,
    BassGuitar,
    ElectricGuitar,
    Piano,
    Waveform,
    Violin,
    Trumpet,
    Flute,
    Bongo,
    Sparkles,
    Layers,
    Sliders,
    AudioClip,
    MidiNotes,
    Folder,
    Flag,
    Metronome,
    Speaker,
}

impl TrackIconKind {
    pub fn all() -> [Self; 19] {
        [
            Self::Microphone,
            Self::DrumKit,
            Self::BassGuitar,
            Self::ElectricGuitar,
            Self::Piano,
            Self::Waveform,
            Self::Violin,
            Self::Trumpet,
            Self::Flute,
            Self::Bongo,
            Self::Sparkles,
            Self::Layers,
            Self::Sliders,
            Self::AudioClip,
            Self::MidiNotes,
            Self::Folder,
            Self::Flag,
            Self::Metronome,
            Self::Speaker,
        ]
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Microphone => "microphone",
            Self::DrumKit => "drum_kit",
            Self::BassGuitar => "bass_guitar",
            Self::ElectricGuitar => "electric_guitar",
            Self::Piano => "piano",
            Self::Waveform => "waveform",
            Self::Violin => "violin",
            Self::Trumpet => "trumpet",
            Self::Flute => "flute",
            Self::Bongo => "bongo",
            Self::Sparkles => "sparkles",
            Self::Layers => "layers",
            Self::Sliders => "sliders",
            Self::AudioClip => "audio_clip",
            Self::MidiNotes => "midi_notes",
            Self::Folder => "folder",
            Self::Flag => "flag",
            Self::Metronome => "metronome",
            Self::Speaker => "speaker",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Microphone => "麦克风",
            Self::DrumKit => "架子鼓",
            Self::BassGuitar => "贝斯吉他",
            Self::ElectricGuitar => "电吉他",
            Self::Piano => "钢琴",
            Self::Waveform => "波形",
            Self::Violin => "小提琴",
            Self::Trumpet => "小号",
            Self::Flute => "长笛",
            Self::Bongo => "邦戈鼓",
            Self::Sparkles => "效果",
            Self::Layers => "图层",
            Self::Sliders => "推子",
            Self::AudioClip => "音频片段",
            Self::MidiNotes => "MIDI 音符",
            Self::Folder => "文件夹",
            Self::Flag => "旗标",
            Self::Metronome => "节拍器",
            Self::Speaker => "扬声器",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RgbColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl RgbColor {
    pub fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    pub fn parse_hex(input: &str) -> Result<Self, TrackColorIconError> {
        let trimmed = input.trim();
        let hex = trimmed.strip_prefix('#').unwrap_or(trimmed);
        if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(TrackColorIconError::InvalidHexColor {
                raw: trimmed.to_owned(),
            });
        }
        let r = u8::from_str_radix(&hex[0..2], 16).map_err(|_| {
            TrackColorIconError::InvalidHexColor {
                raw: trimmed.to_owned(),
            }
        })?;
        let g = u8::from_str_radix(&hex[2..4], 16).map_err(|_| {
            TrackColorIconError::InvalidHexColor {
                raw: trimmed.to_owned(),
            }
        })?;
        let b = u8::from_str_radix(&hex[4..6], 16).map_err(|_| {
            TrackColorIconError::InvalidHexColor {
                raw: trimmed.to_owned(),
            }
        })?;
        Ok(Self { r, g, b })
    }

    pub fn luminance(self) -> f64 {
        fn channel_linear(v: u8) -> f64 {
            let s = f64::from(v) / 255.0;
            if s <= 0.03928 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * channel_linear(self.r)
            + 0.7152 * channel_linear(self.g)
            + 0.0722 * channel_linear(self.b)
    }

    pub fn contrast_ratio(self, other: Self) -> f64 {
        let l1 = self.luminance();
        let l2 = other.luminance();
        let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
        (hi + 0.05) / (lo + 0.05)
    }

    pub fn preferred_foreground(self) -> Self {
        let dark = Self::new(18, 18, 22);
        let light = Self::new(248, 249, 252);
        if self.contrast_ratio(dark) >= self.contrast_ratio(light) {
            dark
        } else {
            light
        }
    }

    pub fn is_legible_on(
        self,
        background: Self,
        min_ratio: f64,
    ) -> Result<bool, TrackColorIconError> {
        if !min_ratio.is_finite() || !(1.0..=21.0).contains(&min_ratio) {
            return Err(TrackColorIconError::InvalidContrastThreshold { value: min_ratio });
        }
        Ok(self.contrast_ratio(background) >= min_ratio)
    }

    pub fn blend(self, other: Self, factor: f64) -> Result<Self, TrackColorIconError> {
        if !factor.is_finite() || !(0.0..=1.0).contains(&factor) {
            return Err(TrackColorIconError::InvalidBlendFactor { value: factor });
        }
        let inv = 1.0 - factor;
        let mix = |a: u8, b: u8| -> u8 {
            (f64::from(a) * inv + f64::from(b) * factor)
                .round()
                .clamp(0.0, 255.0) as u8
        };
        Ok(Self {
            r: mix(self.r, other.r),
            g: mix(self.g, other.g),
            b: mix(self.b, other.b),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TrackPalettePreset {
    #[default]
    StudioDefault,
    WarmAnalog,
    HighContrast,
    PastelLight,
    NeonNight,
}

impl TrackPalettePreset {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::StudioDefault => "录音棚默认",
            Self::WarmAnalog => "暖色模拟",
            Self::HighContrast => "高对比度",
            Self::PastelLight => "柔和浅色",
            Self::NeonNight => "霓虹暗夜",
        }
    }

    pub fn swatch_count(self) -> usize {
        16
    }

    pub fn swatches(self) -> Vec<RgbColor> {
        match self {
            Self::StudioDefault => vec![
                RgbColor::new(224, 92, 118),
                RgbColor::new(235, 130, 62),
                RgbColor::new(72, 149, 239),
                RgbColor::new(222, 178, 66),
                RgbColor::new(102, 194, 165),
                RgbColor::new(155, 114, 207),
                RgbColor::new(212, 112, 162),
                RgbColor::new(209, 138, 86),
                RgbColor::new(92, 174, 142),
                RgbColor::new(230, 108, 84),
                RgbColor::new(79, 195, 219),
                RgbColor::new(124, 141, 181),
                RgbColor::new(200, 204, 214),
                RgbColor::new(82, 166, 214),
                RgbColor::new(136, 196, 98),
                RgbColor::new(146, 152, 164),
            ],
            Self::WarmAnalog => vec![
                RgbColor::new(194, 89, 75),
                RgbColor::new(209, 122, 58),
                RgbColor::new(98, 124, 140),
                RgbColor::new(196, 160, 72),
                RgbColor::new(122, 153, 120),
                RgbColor::new(148, 102, 128),
                RgbColor::new(178, 104, 102),
                RgbColor::new(186, 130, 76),
                RgbColor::new(104, 140, 118),
                RgbColor::new(204, 102, 68),
                RgbColor::new(102, 156, 168),
                RgbColor::new(138, 132, 124),
                RgbColor::new(212, 200, 180),
                RgbColor::new(112, 142, 158),
                RgbColor::new(146, 166, 96),
                RgbColor::new(152, 142, 130),
            ],
            Self::HighContrast => vec![
                RgbColor::new(255, 64, 112),
                RgbColor::new(255, 145, 0),
                RgbColor::new(0, 145, 255),
                RgbColor::new(255, 214, 0),
                RgbColor::new(0, 224, 150),
                RgbColor::new(179, 102, 255),
                RgbColor::new(255, 82, 196),
                RgbColor::new(255, 171, 64),
                RgbColor::new(0, 200, 130),
                RgbColor::new(255, 87, 34),
                RgbColor::new(0, 229, 255),
                RgbColor::new(144, 164, 212),
                RgbColor::new(255, 255, 255),
                RgbColor::new(64, 196, 255),
                RgbColor::new(118, 255, 3),
                RgbColor::new(176, 190, 197),
            ],
            Self::PastelLight => vec![
                RgbColor::new(238, 168, 184),
                RgbColor::new(244, 194, 152),
                RgbColor::new(162, 198, 240),
                RgbColor::new(242, 222, 152),
                RgbColor::new(166, 222, 202),
                RgbColor::new(202, 182, 232),
                RgbColor::new(230, 182, 208),
                RgbColor::new(228, 192, 162),
                RgbColor::new(172, 212, 194),
                RgbColor::new(238, 176, 162),
                RgbColor::new(168, 224, 236),
                RgbColor::new(192, 200, 218),
                RgbColor::new(226, 228, 234),
                RgbColor::new(174, 208, 232),
                RgbColor::new(194, 226, 172),
                RgbColor::new(204, 208, 214),
            ],
            Self::NeonNight => vec![
                RgbColor::new(255, 46, 136),
                RgbColor::new(255, 119, 0),
                RgbColor::new(0, 176, 255),
                RgbColor::new(255, 234, 0),
                RgbColor::new(0, 255, 170),
                RgbColor::new(187, 0, 255),
                RgbColor::new(255, 0, 212),
                RgbColor::new(255, 153, 51),
                RgbColor::new(29, 233, 182),
                RgbColor::new(255, 61, 0),
                RgbColor::new(0, 240, 255),
                RgbColor::new(124, 148, 255),
                RgbColor::new(230, 240, 255),
                RgbColor::new(41, 182, 246),
                RgbColor::new(162, 255, 0),
                RgbColor::new(140, 158, 184),
            ],
        }
    }

    pub fn color_at(self, index: usize) -> RgbColor {
        let list = self.swatches();
        list[index % list.len()]
    }

    pub fn color_for_role(self, role: TrackColorRole) -> RgbColor {
        self.color_at(role.default_palette_index())
    }

    pub fn next_auto_color(self, existing_count: usize) -> RgbColor {
        self.color_at(existing_count)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AutoColorStrategy {
    #[default]
    ByCategory,
    RoundRobin,
    InheritParent,
}

impl AutoColorStrategy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ByCategory => "按乐器分类",
            Self::RoundRobin => "色板轮询",
            Self::InheritParent => "继承父级轨道",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TrackNameStyle {
    #[default]
    SpaceNumber,
    ZeroPaddedTwo,
    ZeroPaddedThree,
    UnderscoreNumber,
}

impl TrackNameStyle {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::SpaceNumber => "空格数字",
            Self::ZeroPaddedTwo => "两位补零",
            Self::ZeroPaddedThree => "三位补零",
            Self::UnderscoreNumber => "下划线数字",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackNamingRule {
    pub max_name_chars: usize,
    pub style: TrackNameStyle,
    pub trim_whitespace: bool,
    pub allow_duplicate_explicit: bool,
}

impl Default for TrackNamingRule {
    fn default() -> Self {
        Self {
            max_name_chars: 48,
            style: TrackNameStyle::SpaceNumber,
            trim_whitespace: true,
            allow_duplicate_explicit: false,
        }
    }
}

impl TrackNamingRule {
    pub fn validate(&self) -> Result<(), TrackColorIconError> {
        if self.max_name_chars == 0 || self.max_name_chars > 128 {
            return Err(TrackColorIconError::InvalidMaxNameChars {
                value: self.max_name_chars,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackAppearanceSpec {
    pub name: String,
    pub role: TrackColorRole,
    pub icon: TrackIconKind,
    pub color: RgbColor,
    pub palette_preset: TrackPalettePreset,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TrackColorIconError {
    EmptyBaseName,
    NameTooLong { length: usize, max_chars: usize },
    InvalidMaxNameChars { value: usize },
    InvalidHexColor { raw: String },
    InvalidBlendFactor { value: f64 },
    InvalidContrastThreshold { value: f64 },
    DuplicateTrackName { name: String },
    SequenceExhausted { base_name: String },
    EmptyBatch,
    InvalidBatchSize { count: usize, max_count: usize },
}

impl fmt::Display for TrackColorIconError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyBaseName => write!(f, "基础轨道名称不能为空"),
            Self::NameTooLong { length, max_chars } => {
                write!(f, "轨道名称长度 {length} 超出上限 {max_chars} 个字符")
            }
            Self::InvalidMaxNameChars { value } => {
                write!(
                    f,
                    "轨道名称最大长度必须位于 1 至 128 个字符之间，当前值：{value}"
                )
            }
            Self::InvalidHexColor { raw } => {
                write!(f, "无效的十六进制颜色值：{raw}，应为 #RRGGBB 格式")
            }
            Self::InvalidBlendFactor { value } => {
                write!(
                    f,
                    "混色系数必须为有限数值且位于 0.0 至 1.0 之间，当前值：{value}"
                )
            }
            Self::InvalidContrastThreshold { value } => {
                write!(
                    f,
                    "对比度阈值必须为有限数值且位于 1.0 至 21.0 之间，当前值：{value}"
                )
            }
            Self::DuplicateTrackName { name } => write!(f, "轨道名称已存在：{name}"),
            Self::SequenceExhausted { base_name } => {
                write!(f, "轨道自动命名递增序号已耗尽，基础名称：{base_name}")
            }
            Self::EmptyBatch => write!(f, "批量分配轨道外观请求不能为空"),
            Self::InvalidBatchSize { count, max_count } => {
                write!(f, "批量分配数量 {count} 超出上限 {max_count}")
            }
        }
    }
}

impl std::error::Error for TrackColorIconError {}

pub fn split_name_and_suffix(name: &str) -> (String, Option<u32>) {
    let trimmed = name.trim();
    for sep in [' ', '_'] {
        if let Some((stem, tail)) = trimmed.rsplit_once(sep) {
            let stem_trimmed = stem.trim_end();
            if !stem_trimmed.is_empty()
                && !tail.is_empty()
                && tail.bytes().all(|b| b.is_ascii_digit())
                && let Ok(num) = tail.parse::<u32>()
                && num >= 1
            {
                return (stem_trimmed.to_owned(), Some(num));
            }
        }
    }
    (trimmed.to_owned(), None)
}

pub fn format_indexed_name(base: &str, index: u32, style: TrackNameStyle) -> String {
    match style {
        TrackNameStyle::SpaceNumber => format!("{base} {index}"),
        TrackNameStyle::ZeroPaddedTwo => format!("{base} {index:02}"),
        TrackNameStyle::ZeroPaddedThree => format!("{base} {index:03}"),
        TrackNameStyle::UnderscoreNumber => format!("{base}_{index}"),
    }
}

pub fn next_incremented_name(
    base_name: &str,
    existing_names: &[&str],
    rule: &TrackNamingRule,
) -> Result<String, TrackColorIconError> {
    rule.validate()?;
    let normalized = if rule.trim_whitespace {
        base_name.trim()
    } else {
        base_name
    };
    if normalized.trim().is_empty() {
        return Err(TrackColorIconError::EmptyBaseName);
    }

    let (stem, _) = split_name_and_suffix(normalized);
    if stem.is_empty() {
        return Err(TrackColorIconError::EmptyBaseName);
    }

    let used: BTreeSet<&str> = existing_names.iter().map(|n| n.trim()).collect();

    if !used.contains(normalized) {
        let len = normalized.chars().count();
        if len > rule.max_name_chars {
            return Err(TrackColorIconError::NameTooLong {
                length: len,
                max_chars: rule.max_name_chars,
            });
        }
        return Ok(normalized.to_owned());
    }

    if rule.allow_duplicate_explicit && existing_names.is_empty() {
        return Ok(normalized.to_owned());
    }

    let mut highest: u32 = 1;
    for existing in existing_names {
        let (ex_stem, ex_num) = split_name_and_suffix(existing);
        if ex_stem == stem {
            let candidate_num = ex_num.unwrap_or(1);
            if candidate_num > highest {
                highest = candidate_num;
            }
        }
    }

    let next_index =
        highest
            .checked_add(1)
            .ok_or_else(|| TrackColorIconError::SequenceExhausted {
                base_name: stem.clone(),
            })?;
    let candidate = format_indexed_name(&stem, next_index, rule.style);
    let len = candidate.chars().count();
    if len > rule.max_name_chars {
        return Err(TrackColorIconError::NameTooLong {
            length: len,
            max_chars: rule.max_name_chars,
        });
    }
    Ok(candidate)
}

pub fn resolve_track_color(
    role: TrackColorRole,
    preset: TrackPalettePreset,
    strategy: AutoColorStrategy,
    existing_count: usize,
    parent_color: Option<RgbColor>,
) -> RgbColor {
    match strategy {
        AutoColorStrategy::ByCategory => preset.color_for_role(role),
        AutoColorStrategy::RoundRobin => preset.next_auto_color(existing_count),
        AutoColorStrategy::InheritParent => {
            parent_color.unwrap_or_else(|| preset.color_for_role(role))
        }
    }
}

pub fn suggest_appearance(
    base_name: &str,
    existing_names: &[&str],
    preset: TrackPalettePreset,
    strategy: AutoColorStrategy,
    parent_color: Option<RgbColor>,
    rule: &TrackNamingRule,
) -> Result<TrackAppearanceSpec, TrackColorIconError> {
    let name = next_incremented_name(base_name, existing_names, rule)?;
    let role = TrackColorRole::from_category_hint(&name);
    let icon = role.default_icon();
    let color = resolve_track_color(role, preset, strategy, existing_names.len(), parent_color);
    Ok(TrackAppearanceSpec {
        name,
        role,
        icon,
        color,
        palette_preset: preset,
    })
}

pub fn batch_assign_appearances(
    roles: &[TrackColorRole],
    existing_names: &[&str],
    preset: TrackPalettePreset,
    strategy: AutoColorStrategy,
    parent_color: Option<RgbColor>,
    rule: &TrackNamingRule,
) -> Result<Vec<TrackAppearanceSpec>, TrackColorIconError> {
    rule.validate()?;
    if roles.is_empty() {
        return Err(TrackColorIconError::EmptyBatch);
    }
    if roles.len() > 256 {
        return Err(TrackColorIconError::InvalidBatchSize {
            count: roles.len(),
            max_count: 256,
        });
    }

    let mut owned_names: Vec<String> = existing_names.iter().map(|s| (*s).to_owned()).collect();
    let mut results = Vec::with_capacity(roles.len());
    for role in roles {
        let refs: Vec<&str> = owned_names.iter().map(String::as_str).collect();
        let name = next_incremented_name(role.label_zh(), &refs, rule)?;
        let color = resolve_track_color(*role, preset, strategy, refs.len(), parent_color);
        owned_names.push(name.clone());
        results.push(TrackAppearanceSpec {
            name,
            role: *role,
            icon: role.default_icon(),
            color,
            palette_preset: preset,
        });
    }
    Ok(results)
}

pub fn validate_appearance(
    spec: &TrackAppearanceSpec,
    existing_names: &[&str],
    rule: &TrackNamingRule,
) -> Result<(), TrackColorIconError> {
    rule.validate()?;
    let trimmed = spec.name.trim();
    if trimmed.is_empty() {
        return Err(TrackColorIconError::EmptyBaseName);
    }
    let len = trimmed.chars().count();
    if len > rule.max_name_chars {
        return Err(TrackColorIconError::NameTooLong {
            length: len,
            max_chars: rule.max_name_chars,
        });
    }
    if !rule.allow_duplicate_explicit && existing_names.iter().any(|n| n.trim() == trimmed) {
        return Err(TrackColorIconError::DuplicateTrackName {
            name: trimmed.to_owned(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
