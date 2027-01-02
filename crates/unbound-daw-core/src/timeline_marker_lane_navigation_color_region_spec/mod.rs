use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_NAME_LEN: usize = 128;
const MAX_NOTE_LEN: usize = 512;
const MAX_TAG_LEN: usize = 48;
const MAX_TAGS_PER_REGION: usize = 16;
const MAX_SHORTCUT_SLOT: u8 = 99;
const MAX_HISTORY_CAPACITY: usize = 256;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x00000100000001b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpecError {
    InvalidInput(String),
    NotFound(String),
    Conflict(String),
    Locked(String),
    QuotaExceeded(String),
    CorruptedSnapshot(String),
}

impl fmt::Display for SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidInput(msg) => write!(f, "参数无效：{msg}"),
            Self::NotFound(msg) => write!(f, "未找到目标：{msg}"),
            Self::Conflict(msg) => write!(f, "存在冲突：{msg}"),
            Self::Locked(msg) => write!(f, "目标已锁定：{msg}"),
            Self::QuotaExceeded(msg) => write!(f, "超出配额上限：{msg}"),
            Self::CorruptedSnapshot(msg) => write!(f, "快照已损坏：{msg}"),
        }
    }
}

impl std::error::Error for SpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MarkerLaneId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MarkerId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RegionId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RegionColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub alpha: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegionColorPreset {
    OceanBlue,
    EmeraldGreen,
    AmberGold,
    CrimsonRed,
    VioletPurple,
    SlateGray,
    TealCyan,
    CoralOrange,
}

impl RegionColor {
    pub fn from_rgba_bytes(r: u8, g: u8, b: u8, alpha: u8) -> Self {
        Self { r, g, b, alpha }
    }

    pub fn from_preset(preset: RegionColorPreset) -> Self {
        match preset {
            RegionColorPreset::OceanBlue => Self::from_rgba_bytes(0x25, 0x63, 0xeb, 0xff),
            RegionColorPreset::EmeraldGreen => Self::from_rgba_bytes(0x10, 0xb9, 0x81, 0xff),
            RegionColorPreset::AmberGold => Self::from_rgba_bytes(0xf5, 0x9e, 0x0b, 0xff),
            RegionColorPreset::CrimsonRed => Self::from_rgba_bytes(0xef, 0x44, 0x44, 0xff),
            RegionColorPreset::VioletPurple => Self::from_rgba_bytes(0x8b, 0x5c, 0xf6, 0xff),
            RegionColorPreset::SlateGray => Self::from_rgba_bytes(0x64, 0x74, 0x8b, 0xff),
            RegionColorPreset::TealCyan => Self::from_rgba_bytes(0x06, 0xb6, 0xd4, 0xff),
            RegionColorPreset::CoralOrange => Self::from_rgba_bytes(0xf9, 0x73, 0x16, 0xff),
        }
    }

    pub fn from_hex(text: &str) -> Result<Self, SpecError> {
        let trimmed = text.trim();
        let hex = trimmed.strip_prefix('#').unwrap_or(trimmed);
        match hex.len() {
            6 => {
                let r = parse_hex_byte(&hex[0..2])?;
                let g = parse_hex_byte(&hex[2..4])?;
                let b = parse_hex_byte(&hex[4..6])?;
                Ok(Self {
                    r,
                    g,
                    b,
                    alpha: 0xff,
                })
            }
            8 => {
                let r = parse_hex_byte(&hex[0..2])?;
                let g = parse_hex_byte(&hex[2..4])?;
                let b = parse_hex_byte(&hex[4..6])?;
                let alpha = parse_hex_byte(&hex[6..8])?;
                Ok(Self { r, g, b, alpha })
            }
            _ => Err(SpecError::InvalidInput(
                "颜色十六进制字符串必须为 6 位或 8 位".to_string(),
            )),
        }
    }

    pub fn to_hex(self) -> String {
        format!(
            "#{:02X}{:02X}{:02X}{:02X}",
            self.r, self.g, self.b, self.alpha
        )
    }

    pub fn relative_luminance_milli(self) -> u32 {
        let r = u32::from(self.r);
        let g = u32::from(self.g);
        let b = u32::from(self.b);
        (2126 * r + 7152 * g + 722 * b) / 2550
    }

    pub fn prefers_dark_foreground(self) -> bool {
        self.relative_luminance_milli() >= 550
    }
}

fn parse_hex_byte(pair: &str) -> Result<u8, SpecError> {
    u8::from_str_radix(pair, 16)
        .map_err(|_| SpecError::InvalidInput(format!("无法解析十六进制颜色字节：{pair}")))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SampleClockConfig {
    pub sample_rate: u32,
    pub ppq: u32,
    pub bpm_milli: u32,
    pub numerator: u8,
    pub denominator: u8,
}

impl SampleClockConfig {
    pub fn new(
        sample_rate: u32,
        ppq: u32,
        bpm_milli: u32,
        numerator: u8,
        denominator: u8,
    ) -> Result<Self, SpecError> {
        if sample_rate == 0 || sample_rate > 768_000 {
            return Err(SpecError::InvalidInput(
                "采样率必须在 1 至 768000 之间".to_string(),
            ));
        }
        if ppq == 0 || ppq > 96_000 {
            return Err(SpecError::InvalidInput(
                "每四分音符 Tick 数必须在 1 至 96000 之间".to_string(),
            ));
        }
        if bpm_milli < 10_000 || bpm_milli > 999_000 {
            return Err(SpecError::InvalidInput(
                "速度（千分之一 BPM）必须在 10000 至 999000 之间".to_string(),
            ));
        }
        if numerator == 0 || numerator > 64 {
            return Err(SpecError::InvalidInput(
                "拍号分子必须在 1 至 64 之间".to_string(),
            ));
        }
        if !matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32) {
            return Err(SpecError::InvalidInput(
                "拍号分母必须为 1、2、4、8、16 或 32".to_string(),
            ));
        }
        Ok(Self {
            sample_rate,
            ppq,
            bpm_milli,
            numerator,
            denominator,
        })
    }

    pub fn ticks_per_beat(self) -> u64 {
        u64::from(self.ppq) * 4 / u64::from(self.denominator)
    }

    pub fn ticks_per_bar(self) -> u64 {
        self.ticks_per_beat() * u64::from(self.numerator)
    }

    pub fn frame_to_tick(self, frame: u64) -> u64 {
        let num = u128::from(frame) * u128::from(self.ppq) * u128::from(self.bpm_milli);
        let den = u128::from(self.sample_rate) * 60_000u128;
        let result = num / den;
        if result > u128::from(u64::MAX) {
            u64::MAX
        } else {
            result as u64
        }
    }

    pub fn tick_to_frame(self, tick: u64) -> u64 {
        let num = u128::from(tick) * u128::from(self.sample_rate) * 60_000u128;
        let den = u128::from(self.ppq) * u128::from(self.bpm_milli);
        let result = num / den;
        if result > u128::from(u64::MAX) {
            u64::MAX
        } else {
            result as u64
        }
    }

    pub fn frame_to_millis(self, frame: u64) -> u64 {
        let num = u128::from(frame) * 1000u128;
        let den = u128::from(self.sample_rate);
        (num / den) as u64
    }

    pub fn tick_to_bbt(self, tick: u64) -> BbtPosition {
        let tpb = self.ticks_per_beat().max(1);
        let ticks_per_bar = self.ticks_per_bar().max(1);
        let bar = (tick / ticks_per_bar) + 1;
        let rem_bar = tick % ticks_per_bar;
        let beat = ((rem_bar / tpb) + 1) as u8;
        let sub_tick = rem_bar % tpb;
        BbtPosition {
            bar,
            beat,
            tick: sub_tick,
        }
    }

    pub fn bbt_to_tick(self, pos: BbtPosition) -> Result<u64, SpecError> {
        if pos.bar == 0 {
            return Err(SpecError::InvalidInput("小节号必须从 1 开始".to_string()));
        }
        if pos.beat == 0 || pos.beat > self.numerator {
            return Err(SpecError::InvalidInput(format!(
                "拍号必须在 1 至 {} 之间",
                self.numerator
            )));
        }
        let tpb = self.ticks_per_beat();
        if pos.tick >= tpb {
            return Err(SpecError::InvalidInput(
                "拍内 Tick 必须小于每拍 Tick 数".to_string(),
            ));
        }
        let bars = (pos.bar - 1).saturating_mul(self.ticks_per_bar());
        let beats = u64::from(pos.beat - 1).saturating_mul(tpb);
        Ok(bars.saturating_add(beats).saturating_add(pos.tick))
    }

    pub fn snap_tick_to_division(self, tick: u64, division_per_bar: u32) -> Result<u64, SpecError> {
        if division_per_bar == 0 {
            return Err(SpecError::InvalidInput(
                "网格吸附细分值必须大于 0".to_string(),
            ));
        }
        let step = (self.ticks_per_bar() / u64::from(division_per_bar)).max(1);
        let lower = (tick / step) * step;
        let upper = lower.saturating_add(step);
        if tick.saturating_sub(lower) <= upper.saturating_sub(tick) {
            Ok(lower)
        } else {
            Ok(upper)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BbtPosition {
    pub bar: u64,
    pub beat: u8,
    pub tick: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MarkerKind {
    Locator,
    Cue,
    Chapter,
    Rehearsal,
    Punch,
    TempoHint,
    Custom,
}

impl MarkerKind {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::Locator => "locator",
            Self::Cue => "cue",
            Self::Chapter => "chapter",
            Self::Rehearsal => "rehearsal",
            Self::Punch => "punch",
            Self::TempoHint => "tempo_hint",
            Self::Custom => "custom",
        }
    }

    pub fn from_code(code: &str) -> Result<Self, SpecError> {
        match code {
            "locator" => Ok(Self::Locator),
            "cue" => Ok(Self::Cue),
            "chapter" => Ok(Self::Chapter),
            "rehearsal" => Ok(Self::Rehearsal),
            "punch" => Ok(Self::Punch),
            "tempo_hint" => Ok(Self::TempoHint),
            "custom" => Ok(Self::Custom),
            _ => Err(SpecError::InvalidInput(format!("未知标记类型：{code}"))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RegionKind {
    Verse,
    Chorus,
    Bridge,
    Intro,
    Outro,
    Solo,
    Loop,
    Selection,
    CueRange,
    Custom,
}

impl RegionKind {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::Verse => "verse",
            Self::Chorus => "chorus",
            Self::Bridge => "bridge",
            Self::Intro => "intro",
            Self::Outro => "outro",
            Self::Solo => "solo",
            Self::Loop => "loop",
            Self::Selection => "selection",
            Self::CueRange => "cue_range",
            Self::Custom => "custom",
        }
    }

    pub fn from_code(code: &str) -> Result<Self, SpecError> {
        match code {
            "verse" => Ok(Self::Verse),
            "chorus" => Ok(Self::Chorus),
            "bridge" => Ok(Self::Bridge),
            "intro" => Ok(Self::Intro),
            "outro" => Ok(Self::Outro),
            "solo" => Ok(Self::Solo),
            "loop" => Ok(Self::Loop),
            "selection" => Ok(Self::Selection),
            "cue_range" => Ok(Self::CueRange),
            "custom" => Ok(Self::Custom),
            _ => Err(SpecError::InvalidInput(format!("未知区域类型：{code}"))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkerLane {
    pub id: MarkerLaneId,
    pub name: String,
    pub order_index: u32,
    pub default_color: RegionColor,
    pub visible: bool,
    pub locked: bool,
    pub snap_enabled: bool,
    pub max_markers: usize,
    pub max_regions: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkerRecord {
    pub id: MarkerId,
    pub lane_id: MarkerLaneId,
    pub name: String,
    pub kind: MarkerKind,
    pub frame: u64,
    pub tick: u64,
    pub color: RegionColor,
    pub note: String,
    pub locked: bool,
    pub visible: bool,
    pub shortcut_slot: Option<u8>,
    pub sequence: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColorRegion {
    pub id: RegionId,
    pub lane_id: MarkerLaneId,
    pub name: String,
    pub kind: RegionKind,
    pub start_frame: u64,
    pub end_frame: u64,
    pub start_tick: u64,
    pub end_tick: u64,
    pub color: RegionColor,
    pub fill_opacity: u8,
    pub locked: bool,
    pub visible: bool,
    pub tags: BTreeSet<String>,
}

impl ColorRegion {
    pub fn duration_frames(&self) -> u64 {
        self.end_frame.saturating_sub(self.start_frame)
    }

    pub fn contains_frame(&self, frame: u64) -> bool {
        frame >= self.start_frame && frame < self.end_frame
    }

    pub fn overlaps(&self, other: &Self) -> bool {
        self.start_frame < other.end_frame && other.start_frame < self.end_frame
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlapPolicy {
    Allow,
    Reject,
    TrimExisting,
    PushRight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ModifierMask {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub meta: bool,
}

impl ModifierMask {
    pub fn none() -> Self {
        Self {
            ctrl: false,
            shift: false,
            alt: false,
            meta: false,
        }
    }

    pub fn to_bits(self) -> u8 {
        let mut bits = 0u8;
        if self.ctrl {
            bits |= 1;
        }
        if self.shift {
            bits |= 2;
        }
        if self.alt {
            bits |= 4;
        }
        if self.meta {
            bits |= 8;
        }
        bits
    }

    pub fn from_bits(bits: u8) -> Result<Self, SpecError> {
        if bits > 15 {
            return Err(SpecError::InvalidInput("修饰键位掩码超出范围".to_string()));
        }
        Ok(Self {
            ctrl: (bits & 1) != 0,
            shift: (bits & 2) != 0,
            alt: (bits & 4) != 0,
            meta: (bits & 8) != 0,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ShortcutKey {
    LeftBracket,
    RightBracket,
    Comma,
    Period,
    Home,
    End,
    PageUp,
    PageDown,
    Tab,
    Digit(u8),
    Letter(char),
}

impl ShortcutKey {
    pub fn normalize(self) -> Result<Self, SpecError> {
        match self {
            Self::Digit(d) if d <= 9 => Ok(Self::Digit(d)),
            Self::Digit(_) => Err(SpecError::InvalidInput(
                "数字快捷键必须在 0 至 9 之间".to_string(),
            )),
            Self::Letter(c) if c.is_ascii_alphabetic() => Ok(Self::Letter(c.to_ascii_uppercase())),
            Self::Letter(_) => Err(SpecError::InvalidInput(
                "字母快捷键必须为 ASCII 英文字母".to_string(),
            )),
            other => Ok(other),
        }
    }

    pub fn as_code(self) -> String {
        match self {
            Self::LeftBracket => "LBRACKET".to_string(),
            Self::RightBracket => "RBRACKET".to_string(),
            Self::Comma => "COMMA".to_string(),
            Self::Period => "PERIOD".to_string(),
            Self::Home => "HOME".to_string(),
            Self::End => "END".to_string(),
            Self::PageUp => "PGUP".to_string(),
            Self::PageDown => "PGDN".to_string(),
            Self::Tab => "TAB".to_string(),
            Self::Digit(d) => format!("D{d}"),
            Self::Letter(c) => format!("K{}", c.to_ascii_uppercase()),
        }
    }

    pub fn from_code(code: &str) -> Result<Self, SpecError> {
        match code {
            "LBRACKET" => Ok(Self::LeftBracket),
            "RBRACKET" => Ok(Self::RightBracket),
            "COMMA" => Ok(Self::Comma),
            "PERIOD" => Ok(Self::Period),
            "HOME" => Ok(Self::Home),
            "END" => Ok(Self::End),
            "PGUP" => Ok(Self::PageUp),
            "PGDN" => Ok(Self::PageDown),
            "TAB" => Ok(Self::Tab),
            _ if code.len() == 2 && code.starts_with('D') => {
                let d = code[1..2]
                    .parse::<u8>()
                    .map_err(|_| SpecError::InvalidInput(format!("无法解析数字键码：{code}")))?;
                Self::Digit(d).normalize()
            }
            _ if code.len() == 2 && code.starts_with('K') => {
                let ch = code[1..2]
                    .chars()
                    .next()
                    .ok_or_else(|| SpecError::InvalidInput(format!("无法解析字母键码：{code}")))?;
                Self::Letter(ch).normalize()
            }
            _ => Err(SpecError::InvalidInput(format!("未知键码：{code}"))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ShortcutChord {
    pub modifiers: ModifierMask,
    pub key: ShortcutKey,
}

impl ShortcutChord {
    pub fn new(modifiers: ModifierMask, key: ShortcutKey) -> Result<Self, SpecError> {
        Ok(Self {
            modifiers,
            key: key.normalize()?,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavigationAction {
    PreviousMarker,
    NextMarker,
    FirstMarker,
    LastMarker,
    PreviousRegion,
    NextRegion,
    JumpToSlot(u8),
    HistoryBack,
    HistoryForward,
}

impl NavigationAction {
    pub fn as_code(self) -> String {
        match self {
            Self::PreviousMarker => "prev_marker".to_string(),
            Self::NextMarker => "next_marker".to_string(),
            Self::FirstMarker => "first_marker".to_string(),
            Self::LastMarker => "last_marker".to_string(),
            Self::PreviousRegion => "prev_region".to_string(),
            Self::NextRegion => "next_region".to_string(),
            Self::JumpToSlot(slot) => format!("slot:{slot}"),
            Self::HistoryBack => "history_back".to_string(),
            Self::HistoryForward => "history_forward".to_string(),
        }
    }

    pub fn from_code(code: &str) -> Result<Self, SpecError> {
        match code {
            "prev_marker" => Ok(Self::PreviousMarker),
            "next_marker" => Ok(Self::NextMarker),
            "first_marker" => Ok(Self::FirstMarker),
            "last_marker" => Ok(Self::LastMarker),
            "prev_region" => Ok(Self::PreviousRegion),
            "next_region" => Ok(Self::NextRegion),
            "history_back" => Ok(Self::HistoryBack),
            "history_forward" => Ok(Self::HistoryForward),
            _ if code.starts_with("slot:") => {
                let slot_str = &code[5..];
                let slot = slot_str
                    .parse::<u8>()
                    .map_err(|_| SpecError::InvalidInput(format!("无法解析槽位编号：{code}")))?;
                validate_shortcut_slot(slot)?;
                Ok(Self::JumpToSlot(slot))
            }
            _ => Err(SpecError::InvalidInput(format!("未知导航动作：{code}"))),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ShortcutMap {
    bindings: BTreeMap<ShortcutChord, NavigationAction>,
}

impl ShortcutMap {
    pub fn new() -> Self {
        Self {
            bindings: BTreeMap::new(),
        }
    }

    pub fn with_default_bindings() -> Result<Self, SpecError> {
        let mut map = Self::new();
        let none = ModifierMask::none();
        let shift = ModifierMask {
            ctrl: false,
            shift: true,
            alt: false,
            meta: false,
        };
        let alt = ModifierMask {
            ctrl: false,
            shift: false,
            alt: true,
            meta: false,
        };
        map.bind(
            ShortcutChord::new(none, ShortcutKey::LeftBracket)?,
            NavigationAction::PreviousMarker,
        )?;
        map.bind(
            ShortcutChord::new(none, ShortcutKey::RightBracket)?,
            NavigationAction::NextMarker,
        )?;
        map.bind(
            ShortcutChord::new(none, ShortcutKey::Home)?,
            NavigationAction::FirstMarker,
        )?;
        map.bind(
            ShortcutChord::new(none, ShortcutKey::End)?,
            NavigationAction::LastMarker,
        )?;
        map.bind(
            ShortcutChord::new(shift, ShortcutKey::LeftBracket)?,
            NavigationAction::PreviousRegion,
        )?;
        map.bind(
            ShortcutChord::new(shift, ShortcutKey::RightBracket)?,
            NavigationAction::NextRegion,
        )?;
        map.bind(
            ShortcutChord::new(alt, ShortcutKey::Comma)?,
            NavigationAction::HistoryBack,
        )?;
        map.bind(
            ShortcutChord::new(alt, ShortcutKey::Period)?,
            NavigationAction::HistoryForward,
        )?;
        for slot in 1u8..=9u8 {
            map.bind(
                ShortcutChord::new(none, ShortcutKey::Digit(slot))?,
                NavigationAction::JumpToSlot(slot),
            )?;
        }
        Ok(map)
    }

    pub fn bind(
        &mut self,
        chord: ShortcutChord,
        action: NavigationAction,
    ) -> Result<(), SpecError> {
        if let NavigationAction::JumpToSlot(slot) = action {
            validate_shortcut_slot(slot)?;
        }
        if self.bindings.contains_key(&chord) {
            return Err(SpecError::Conflict(format!(
                "快捷键组合 {} 已被绑定",
                chord.key.as_code()
            )));
        }
        self.bindings.insert(chord, action);
        Ok(())
    }

    pub fn rebind(
        &mut self,
        chord: ShortcutChord,
        action: NavigationAction,
    ) -> Result<Option<NavigationAction>, SpecError> {
        if let NavigationAction::JumpToSlot(slot) = action {
            validate_shortcut_slot(slot)?;
        }
        Ok(self.bindings.insert(chord, action))
    }

    pub fn unbind(&mut self, chord: &ShortcutChord) -> Option<NavigationAction> {
        self.bindings.remove(chord)
    }

    pub fn resolve(&self, chord: &ShortcutChord) -> Option<NavigationAction> {
        self.bindings.get(chord).copied()
    }

    pub fn bindings(&self) -> &BTreeMap<ShortcutChord, NavigationAction> {
        &self.bindings
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NavigationFilter {
    pub lane_id: Option<MarkerLaneId>,
    pub marker_kinds: BTreeSet<MarkerKind>,
    pub region_kinds: BTreeSet<RegionKind>,
    pub only_visible: bool,
    pub skip_locked: bool,
    pub wrap_around: bool,
    pub deadzone_frames: u64,
}

impl NavigationFilter {
    pub fn permissive() -> Self {
        Self {
            lane_id: None,
            marker_kinds: BTreeSet::new(),
            region_kinds: BTreeSet::new(),
            only_visible: true,
            skip_locked: false,
            wrap_around: false,
            deadzone_frames: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JumpOutcome {
    pub target_frame: u64,
    pub target_tick: u64,
    pub marker_id: Option<MarkerId>,
    pub region_id: Option<RegionId>,
    pub label: String,
    pub wrapped: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NavigationHistory {
    back_stack: Vec<u64>,
    forward_stack: Vec<u64>,
    capacity: usize,
}

impl NavigationHistory {
    pub fn new(capacity: usize) -> Result<Self, SpecError> {
        if capacity == 0 || capacity > MAX_HISTORY_CAPACITY {
            return Err(SpecError::InvalidInput(
                "跳转历史容量必须在 1 至 256 之间".to_string(),
            ));
        }
        Ok(Self {
            back_stack: Vec::new(),
            forward_stack: Vec::new(),
            capacity,
        })
    }

    pub fn record(&mut self, from_frame: u64) {
        if self.back_stack.last().copied() == Some(from_frame) {
            return;
        }
        if self.back_stack.len() >= self.capacity {
            self.back_stack.remove(0);
        }
        self.back_stack.push(from_frame);
        self.forward_stack.clear();
    }

    pub fn go_back(&mut self, current_frame: u64) -> Option<u64> {
        let prev = self.back_stack.pop()?;
        if self.forward_stack.len() >= self.capacity {
            self.forward_stack.remove(0);
        }
        self.forward_stack.push(current_frame);
        Some(prev)
    }

    pub fn go_forward(&mut self, current_frame: u64) -> Option<u64> {
        let next = self.forward_stack.pop()?;
        if self.back_stack.len() >= self.capacity {
            self.back_stack.remove(0);
        }
        self.back_stack.push(current_frame);
        Some(next)
    }

    pub fn back_len(&self) -> usize {
        self.back_stack.len()
    }

    pub fn forward_len(&self) -> usize {
        self.forward_stack.len()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditIssue {
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineAuditReport {
    pub lane_count: usize,
    pub marker_count: usize,
    pub region_count: usize,
    pub issues: Vec<AuditIssue>,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkerLaneManager {
    clock: SampleClockConfig,
    lanes: BTreeMap<MarkerLaneId, MarkerLane>,
    markers: BTreeMap<MarkerId, MarkerRecord>,
    regions: BTreeMap<RegionId, ColorRegion>,
    shortcuts: ShortcutMap,
    history: NavigationHistory,
    next_lane_id: u64,
    next_marker_id: u64,
    next_region_id: u64,
    next_sequence: u64,
}

impl MarkerLaneManager {
    pub fn new(clock: SampleClockConfig) -> Result<Self, SpecError> {
        Ok(Self {
            clock,
            lanes: BTreeMap::new(),
            markers: BTreeMap::new(),
            regions: BTreeMap::new(),
            shortcuts: ShortcutMap::with_default_bindings()?,
            history: NavigationHistory::new(64)?,
            next_lane_id: 1,
            next_marker_id: 1,
            next_region_id: 1,
            next_sequence: 1,
        })
    }

    pub fn clock(&self) -> SampleClockConfig {
        self.clock
    }

    pub fn shortcuts(&self) -> &ShortcutMap {
        &self.shortcuts
    }

    pub fn shortcuts_mut(&mut self) -> &mut ShortcutMap {
        &mut self.shortcuts
    }

    pub fn lanes(&self) -> &BTreeMap<MarkerLaneId, MarkerLane> {
        &self.lanes
    }

    pub fn markers(&self) -> &BTreeMap<MarkerId, MarkerRecord> {
        &self.markers
    }

    pub fn regions(&self) -> &BTreeMap<RegionId, ColorRegion> {
        &self.regions
    }

    pub fn history(&self) -> &NavigationHistory {
        &self.history
    }

    pub fn create_lane(
        &mut self,
        name: &str,
        default_color: RegionColor,
        max_markers: usize,
        max_regions: usize,
    ) -> Result<MarkerLaneId, SpecError> {
        let clean_name = validate_name(name, "标记轨名称")?;
        if max_markers == 0 || max_regions == 0 {
            return Err(SpecError::InvalidInput(
                "轨道标记与区域配额上限必须大于 0".to_string(),
            ));
        }
        let id = MarkerLaneId(self.next_lane_id);
        self.next_lane_id = self.next_lane_id.saturating_add(1);
        let order_index = self.lanes.len() as u32;
        self.lanes.insert(
            id,
            MarkerLane {
                id,
                name: clean_name,
                order_index,
                default_color,
                visible: true,
                locked: false,
                snap_enabled: true,
                max_markers,
                max_regions,
            },
        );
        Ok(id)
    }

    pub fn set_lane_locked(
        &mut self,
        lane_id: MarkerLaneId,
        locked: bool,
    ) -> Result<(), SpecError> {
        let lane = self
            .lanes
            .get_mut(&lane_id)
            .ok_or_else(|| SpecError::NotFound("指定的标记轨不存在".to_string()))?;
        lane.locked = locked;
        Ok(())
    }

    pub fn set_lane_visible(
        &mut self,
        lane_id: MarkerLaneId,
        visible: bool,
    ) -> Result<(), SpecError> {
        let lane = self
            .lanes
            .get_mut(&lane_id)
            .ok_or_else(|| SpecError::NotFound("指定的标记轨不存在".to_string()))?;
        lane.visible = visible;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn add_marker(
        &mut self,
        lane_id: MarkerLaneId,
        name: &str,
        kind: MarkerKind,
        frame: u64,
        color: Option<RegionColor>,
        note: &str,
        shortcut_slot: Option<u8>,
    ) -> Result<MarkerId, SpecError> {
        let lane = self
            .lanes
            .get(&lane_id)
            .ok_or_else(|| SpecError::NotFound("指定的标记轨不存在".to_string()))?;
        if lane.locked {
            return Err(SpecError::Locked(
                "目标标记轨已锁定，无法新增标记".to_string(),
            ));
        }
        let lane_marker_count = self
            .markers
            .values()
            .filter(|m| m.lane_id == lane_id)
            .count();
        if lane_marker_count >= lane.max_markers {
            return Err(SpecError::QuotaExceeded(
                "已达到该标记轨的标记数量上限".to_string(),
            ));
        }
        let clean_name = validate_name(name, "标记名称")?;
        let clean_note = validate_note(note)?;
        if let Some(slot) = shortcut_slot {
            validate_shortcut_slot(slot)?;
            if self.markers.values().any(|m| m.shortcut_slot == Some(slot)) {
                return Err(SpecError::Conflict(format!("快捷键槽位 {slot} 已被占用")));
            }
        }
        let id = MarkerId(self.next_marker_id);
        self.next_marker_id = self.next_marker_id.saturating_add(1);
        let sequence = self.next_sequence;
        self.next_sequence = self.next_sequence.saturating_add(1);
        let tick = self.clock.frame_to_tick(frame);
        let record = MarkerRecord {
            id,
            lane_id,
            name: clean_name,
            kind,
            frame,
            tick,
            color: color.unwrap_or(lane.default_color),
            note: clean_note,
            locked: false,
            visible: true,
            shortcut_slot,
            sequence,
        };
        self.markers.insert(id, record);
        Ok(id)
    }

    pub fn move_marker(&mut self, marker_id: MarkerId, new_frame: u64) -> Result<(), SpecError> {
        let lane_id = self
            .markers
            .get(&marker_id)
            .ok_or_else(|| SpecError::NotFound("指定的标记不存在".to_string()))?
            .lane_id;
        self.ensure_lane_unlocked(lane_id)?;
        let marker = self
            .markers
            .get_mut(&marker_id)
            .ok_or_else(|| SpecError::NotFound("指定的标记不存在".to_string()))?;
        if marker.locked {
            return Err(SpecError::Locked("该标记已锁定，无法移动".to_string()));
        }
        marker.frame = new_frame;
        marker.tick = self.clock.frame_to_tick(new_frame);
        Ok(())
    }

    pub fn set_marker_locked(
        &mut self,
        marker_id: MarkerId,
        locked: bool,
    ) -> Result<(), SpecError> {
        let marker = self
            .markers
            .get_mut(&marker_id)
            .ok_or_else(|| SpecError::NotFound("指定的标记不存在".to_string()))?;
        marker.locked = locked;
        Ok(())
    }

    pub fn assign_marker_slot(
        &mut self,
        marker_id: MarkerId,
        slot: Option<u8>,
    ) -> Result<(), SpecError> {
        if !self.markers.contains_key(&marker_id) {
            return Err(SpecError::NotFound("指定的标记不存在".to_string()));
        }
        if let Some(s) = slot {
            validate_shortcut_slot(s)?;
            if self
                .markers
                .values()
                .any(|m| m.id != marker_id && m.shortcut_slot == Some(s))
            {
                return Err(SpecError::Conflict(format!("快捷键槽位 {s} 已被占用")));
            }
        }
        if let Some(marker) = self.markers.get_mut(&marker_id) {
            marker.shortcut_slot = slot;
        }
        Ok(())
    }

    pub fn remove_marker(&mut self, marker_id: MarkerId) -> Result<MarkerRecord, SpecError> {
        let lane_id = self
            .markers
            .get(&marker_id)
            .ok_or_else(|| SpecError::NotFound("指定的标记不存在".to_string()))?
            .lane_id;
        self.ensure_lane_unlocked(lane_id)?;
        let locked = self
            .markers
            .get(&marker_id)
            .map(|m| m.locked)
            .unwrap_or(false);
        if locked {
            return Err(SpecError::Locked("该标记已锁定，无法删除".to_string()));
        }
        self.markers
            .remove(&marker_id)
            .ok_or_else(|| SpecError::NotFound("指定的标记不存在".to_string()))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn add_region(
        &mut self,
        lane_id: MarkerLaneId,
        name: &str,
        kind: RegionKind,
        start_frame: u64,
        end_frame: u64,
        color: Option<RegionColor>,
        fill_opacity: u8,
        tags: &[&str],
        policy: OverlapPolicy,
    ) -> Result<RegionId, SpecError> {
        if start_frame >= end_frame {
            return Err(SpecError::InvalidInput(
                "区域起始位置必须小于结束位置".to_string(),
            ));
        }
        let lane = self
            .lanes
            .get(&lane_id)
            .ok_or_else(|| SpecError::NotFound("指定的标记轨不存在".to_string()))?;
        if lane.locked {
            return Err(SpecError::Locked(
                "目标标记轨已锁定，无法新增彩色区域".to_string(),
            ));
        }
        let lane_region_count = self
            .regions
            .values()
            .filter(|r| r.lane_id == lane_id)
            .count();
        if lane_region_count >= lane.max_regions {
            return Err(SpecError::QuotaExceeded(
                "已达到该标记轨的区域数量上限".to_string(),
            ));
        }
        let clean_name = validate_name(name, "区域名称")?;
        let clean_tags = validate_tags(tags)?;
        let default_color = lane.default_color;

        let mut adjusted_start = start_frame;
        let mut adjusted_end = end_frame;
        match policy {
            OverlapPolicy::Allow => {}
            OverlapPolicy::Reject => {
                let has_overlap = self.regions.values().any(|r| {
                    r.lane_id == lane_id && r.start_frame < end_frame && start_frame < r.end_frame
                });
                if has_overlap {
                    return Err(SpecError::Conflict(
                        "新增区域与同轨已有区域重叠".to_string(),
                    ));
                }
            }
            OverlapPolicy::TrimExisting => {
                self.trim_overlapping_regions(lane_id, start_frame, end_frame)?;
            }
            OverlapPolicy::PushRight => {
                let mut changed = true;
                while changed {
                    changed = false;
                    for r in self.regions.values() {
                        if r.lane_id == lane_id
                            && r.start_frame < adjusted_end
                            && adjusted_start < r.end_frame
                        {
                            let len = adjusted_end.saturating_sub(adjusted_start);
                            adjusted_start = r.end_frame;
                            adjusted_end = adjusted_start.saturating_add(len);
                            changed = true;
                        }
                    }
                }
            }
        }

        let id = RegionId(self.next_region_id);
        self.next_region_id = self.next_region_id.saturating_add(1);
        let region = ColorRegion {
            id,
            lane_id,
            name: clean_name,
            kind,
            start_frame: adjusted_start,
            end_frame: adjusted_end,
            start_tick: self.clock.frame_to_tick(adjusted_start),
            end_tick: self.clock.frame_to_tick(adjusted_end),
            color: color.unwrap_or(default_color),
            fill_opacity,
            locked: false,
            visible: true,
            tags: clean_tags,
        };
        self.regions.insert(id, region);
        Ok(id)
    }

    fn trim_overlapping_regions(
        &mut self,
        lane_id: MarkerLaneId,
        new_start: u64,
        new_end: u64,
    ) -> Result<(), SpecError> {
        let mut to_remove = Vec::new();
        let mut to_update: Vec<(RegionId, u64, u64)> = Vec::new();
        let mut to_spawn: Vec<ColorRegion> = Vec::new();

        for region in self.regions.values() {
            if region.lane_id != lane_id {
                continue;
            }
            if region.end_frame <= new_start || region.start_frame >= new_end {
                continue;
            }
            if region.locked {
                return Err(SpecError::Locked(
                    "被裁剪的同轨区域已锁定，无法自动裁剪".to_string(),
                ));
            }
            if region.start_frame >= new_start && region.end_frame <= new_end {
                to_remove.push(region.id);
            } else if region.start_frame < new_start && region.end_frame > new_end {
                to_update.push((region.id, region.start_frame, new_start));
                let mut right_piece = region.clone();
                right_piece.start_frame = new_end;
                right_piece.start_tick = self.clock.frame_to_tick(new_end);
                to_spawn.push(right_piece);
            } else if region.start_frame < new_start {
                to_update.push((region.id, region.start_frame, new_start));
            } else {
                to_update.push((region.id, new_end, region.end_frame));
            }
        }

        for id in to_remove {
            self.regions.remove(&id);
        }
        for (id, s, e) in to_update {
            if let Some(region) = self.regions.get_mut(&id) {
                region.start_frame = s;
                region.end_frame = e;
                region.start_tick = self.clock.frame_to_tick(s);
                region.end_tick = self.clock.frame_to_tick(e);
            }
        }
        for mut piece in to_spawn {
            let new_id = RegionId(self.next_region_id);
            self.next_region_id = self.next_region_id.saturating_add(1);
            piece.id = new_id;
            self.regions.insert(new_id, piece);
        }
        Ok(())
    }

    pub fn split_region(
        &mut self,
        region_id: RegionId,
        split_frame: u64,
    ) -> Result<(RegionId, RegionId), SpecError> {
        let existing = self
            .regions
            .get(&region_id)
            .cloned()
            .ok_or_else(|| SpecError::NotFound("指定的彩色区域不存在".to_string()))?;
        self.ensure_lane_unlocked(existing.lane_id)?;
        if existing.locked {
            return Err(SpecError::Locked("该彩色区域已锁定，无法分割".to_string()));
        }
        if split_frame <= existing.start_frame || split_frame >= existing.end_frame {
            return Err(SpecError::InvalidInput(
                "分割点必须严格位于区域内部".to_string(),
            ));
        }
        let split_tick = self.clock.frame_to_tick(split_frame);
        if let Some(left) = self.regions.get_mut(&region_id) {
            left.end_frame = split_frame;
            left.end_tick = split_tick;
        }
        let right_id = RegionId(self.next_region_id);
        self.next_region_id = self.next_region_id.saturating_add(1);
        let right = ColorRegion {
            id: right_id,
            start_frame: split_frame,
            start_tick: split_tick,
            ..existing
        };
        self.regions.insert(right_id, right);
        Ok((region_id, right_id))
    }

    pub fn merge_regions(
        &mut self,
        first_id: RegionId,
        second_id: RegionId,
        merged_name: &str,
    ) -> Result<RegionId, SpecError> {
        if first_id == second_id {
            return Err(SpecError::InvalidInput(
                "不能将同一区域与自身合并".to_string(),
            ));
        }
        let first = self
            .regions
            .get(&first_id)
            .cloned()
            .ok_or_else(|| SpecError::NotFound("首个彩色区域不存在".to_string()))?;
        let second = self
            .regions
            .get(&second_id)
            .cloned()
            .ok_or_else(|| SpecError::NotFound("第二个彩色区域不存在".to_string()))?;
        if first.lane_id != second.lane_id {
            return Err(SpecError::Conflict(
                "只能合并同一标记轨上的区域".to_string(),
            ));
        }
        self.ensure_lane_unlocked(first.lane_id)?;
        if first.locked || second.locked {
            return Err(SpecError::Locked("存在已锁定区域，无法合并".to_string()));
        }
        let clean_name = validate_name(merged_name, "合并后区域名称")?;
        let start_frame = first.start_frame.min(second.start_frame);
        let end_frame = first.end_frame.max(second.end_frame);
        let mut tags = first.tags;
        tags.extend(second.tags);
        while tags.len() > MAX_TAGS_PER_REGION {
            if let Some(last) = tags.iter().next_back().cloned() {
                tags.remove(&last);
            }
        }
        self.regions.remove(&second_id);
        if let Some(target) = self.regions.get_mut(&first_id) {
            target.name = clean_name;
            target.start_frame = start_frame;
            target.end_frame = end_frame;
            target.start_tick = self.clock.frame_to_tick(start_frame);
            target.end_tick = self.clock.frame_to_tick(end_frame);
            target.tags = tags;
        }
        Ok(first_id)
    }

    pub fn move_region(&mut self, region_id: RegionId, delta_frames: i64) -> Result<(), SpecError> {
        let lane_id = self
            .regions
            .get(&region_id)
            .ok_or_else(|| SpecError::NotFound("指定的彩色区域不存在".to_string()))?
            .lane_id;
        self.ensure_lane_unlocked(lane_id)?;
        let region = self
            .regions
            .get_mut(&region_id)
            .ok_or_else(|| SpecError::NotFound("指定的彩色区域不存在".to_string()))?;
        if region.locked {
            return Err(SpecError::Locked("该彩色区域已锁定，无法移动".to_string()));
        }
        let len = region.end_frame.saturating_sub(region.start_frame);
        let new_start = apply_signed_delta(region.start_frame, delta_frames)?;
        let new_end = new_start.saturating_add(len);
        region.start_frame = new_start;
        region.end_frame = new_end;
        region.start_tick = self.clock.frame_to_tick(new_start);
        region.end_tick = self.clock.frame_to_tick(new_end);
        Ok(())
    }

    pub fn set_region_locked(
        &mut self,
        region_id: RegionId,
        locked: bool,
    ) -> Result<(), SpecError> {
        let region = self
            .regions
            .get_mut(&region_id)
            .ok_or_else(|| SpecError::NotFound("指定的彩色区域不存在".to_string()))?;
        region.locked = locked;
        Ok(())
    }

    pub fn execute_shortcut(
        &mut self,
        chord: &ShortcutChord,
        current_frame: u64,
        filter: &NavigationFilter,
    ) -> Result<JumpOutcome, SpecError> {
        let action = self
            .shortcuts
            .resolve(chord)
            .ok_or_else(|| SpecError::NotFound("未绑定该快捷键组合".to_string()))?;
        self.execute_action(action, current_frame, filter)
    }

    pub fn execute_action(
        &mut self,
        action: NavigationAction,
        current_frame: u64,
        filter: &NavigationFilter,
    ) -> Result<JumpOutcome, SpecError> {
        let outcome = match action {
            NavigationAction::PreviousMarker => self.jump_previous_marker(current_frame, filter)?,
            NavigationAction::NextMarker => self.jump_next_marker(current_frame, filter)?,
            NavigationAction::FirstMarker => self.jump_first_marker(filter)?,
            NavigationAction::LastMarker => self.jump_last_marker(filter)?,
            NavigationAction::PreviousRegion => self.jump_previous_region(current_frame, filter)?,
            NavigationAction::NextRegion => self.jump_next_region(current_frame, filter)?,
            NavigationAction::JumpToSlot(slot) => self.jump_to_slot(slot)?,
            NavigationAction::HistoryBack => {
                let target = self
                    .history
                    .go_back(current_frame)
                    .ok_or_else(|| SpecError::NotFound("没有可后退的跳转历史".to_string()))?;
                return Ok(JumpOutcome {
                    target_frame: target,
                    target_tick: self.clock.frame_to_tick(target),
                    marker_id: None,
                    region_id: None,
                    label: "返回上一位置".to_string(),
                    wrapped: false,
                });
            }
            NavigationAction::HistoryForward => {
                let target = self
                    .history
                    .go_forward(current_frame)
                    .ok_or_else(|| SpecError::NotFound("没有可前进的跳转历史".to_string()))?;
                return Ok(JumpOutcome {
                    target_frame: target,
                    target_tick: self.clock.frame_to_tick(target),
                    marker_id: None,
                    region_id: None,
                    label: "前进至下一位置".to_string(),
                    wrapped: false,
                });
            }
        };
        if outcome.target_frame != current_frame {
            self.history.record(current_frame);
        }
        Ok(outcome)
    }

    pub fn jump_previous_marker(
        &self,
        current_frame: u64,
        filter: &NavigationFilter,
    ) -> Result<JumpOutcome, SpecError> {
        let candidates = self.filtered_markers_sorted(filter);
        if candidates.is_empty() {
            return Err(SpecError::NotFound("没有符合条件的标记".to_string()));
        }
        let threshold = current_frame.saturating_sub(filter.deadzone_frames);
        if let Some(target) = candidates.iter().rev().find(|m| m.frame < threshold) {
            return Ok(marker_to_outcome(target, false));
        }
        if filter.wrap_around
            && let Some(last) = candidates.last()
        {
            return Ok(marker_to_outcome(last, true));
        }
        Err(SpecError::NotFound(
            "当前位置之前没有更早的标记".to_string(),
        ))
    }

    pub fn jump_next_marker(
        &self,
        current_frame: u64,
        filter: &NavigationFilter,
    ) -> Result<JumpOutcome, SpecError> {
        let candidates = self.filtered_markers_sorted(filter);
        if candidates.is_empty() {
            return Err(SpecError::NotFound("没有符合条件的标记".to_string()));
        }
        let threshold = current_frame.saturating_add(filter.deadzone_frames);
        if let Some(target) = candidates.iter().find(|m| m.frame > threshold) {
            return Ok(marker_to_outcome(target, false));
        }
        if filter.wrap_around
            && let Some(first) = candidates.first()
        {
            return Ok(marker_to_outcome(first, true));
        }
        Err(SpecError::NotFound(
            "当前位置之后没有更晚的标记".to_string(),
        ))
    }

    pub fn jump_first_marker(&self, filter: &NavigationFilter) -> Result<JumpOutcome, SpecError> {
        let candidates = self.filtered_markers_sorted(filter);
        let first = candidates
            .first()
            .ok_or_else(|| SpecError::NotFound("没有符合条件的标记".to_string()))?;
        Ok(marker_to_outcome(first, false))
    }

    pub fn jump_last_marker(&self, filter: &NavigationFilter) -> Result<JumpOutcome, SpecError> {
        let candidates = self.filtered_markers_sorted(filter);
        let last = candidates
            .last()
            .ok_or_else(|| SpecError::NotFound("没有符合条件的标记".to_string()))?;
        Ok(marker_to_outcome(last, false))
    }

    pub fn jump_to_slot(&self, slot: u8) -> Result<JumpOutcome, SpecError> {
        validate_shortcut_slot(slot)?;
        let marker = self
            .markers
            .values()
            .find(|m| m.shortcut_slot == Some(slot))
            .ok_or_else(|| SpecError::NotFound(format!("未找到快捷键槽位 {slot} 对应的标记")))?;
        Ok(marker_to_outcome(marker, false))
    }

    pub fn jump_previous_region(
        &self,
        current_frame: u64,
        filter: &NavigationFilter,
    ) -> Result<JumpOutcome, SpecError> {
        let candidates = self.filtered_regions_sorted(filter);
        if candidates.is_empty() {
            return Err(SpecError::NotFound("没有符合条件的彩色区域".to_string()));
        }
        let threshold = current_frame.saturating_sub(filter.deadzone_frames);
        if let Some(target) = candidates.iter().rev().find(|r| r.start_frame < threshold) {
            return Ok(region_to_outcome(target, false));
        }
        if filter.wrap_around
            && let Some(last) = candidates.last()
        {
            return Ok(region_to_outcome(last, true));
        }
        Err(SpecError::NotFound(
            "当前位置之前没有更早的彩色区域".to_string(),
        ))
    }

    pub fn jump_next_region(
        &self,
        current_frame: u64,
        filter: &NavigationFilter,
    ) -> Result<JumpOutcome, SpecError> {
        let candidates = self.filtered_regions_sorted(filter);
        if candidates.is_empty() {
            return Err(SpecError::NotFound("没有符合条件的彩色区域".to_string()));
        }
        let threshold = current_frame.saturating_add(filter.deadzone_frames);
        if let Some(target) = candidates.iter().find(|r| r.start_frame > threshold) {
            return Ok(region_to_outcome(target, false));
        }
        if filter.wrap_around
            && let Some(first) = candidates.first()
        {
            return Ok(region_to_outcome(first, true));
        }
        Err(SpecError::NotFound(
            "当前位置之后没有更晚的彩色区域".to_string(),
        ))
    }

    pub fn regions_containing_frame(&self, frame: u64) -> Vec<&ColorRegion> {
        let mut matches: Vec<&ColorRegion> = self
            .regions
            .values()
            .filter(|r| r.contains_frame(frame))
            .collect();
        matches.sort_by_key(|r| (r.start_frame, r.end_frame, r.id));
        matches
    }

    pub fn search_by_keyword(&self, query: &str) -> Vec<JumpOutcome> {
        let q = query.trim().to_ascii_lowercase();
        if q.is_empty() {
            return Vec::new();
        }
        let mut results = Vec::new();
        for m in self.markers.values() {
            if m.name.to_ascii_lowercase().contains(&q) || m.note.to_ascii_lowercase().contains(&q)
            {
                results.push(marker_to_outcome(m, false));
            }
        }
        for r in self.regions.values() {
            let tag_hit = r.tags.iter().any(|t| t.to_ascii_lowercase().contains(&q));
            if r.name.to_ascii_lowercase().contains(&q) || tag_hit {
                results.push(region_to_outcome(r, false));
            }
        }
        results.sort_by_key(|item| item.target_frame);
        results
    }

    pub fn audit(&self) -> TimelineAuditReport {
        let mut issues = Vec::new();
        let mut seen_slots: BTreeMap<u8, MarkerId> = BTreeMap::new();
        for m in self.markers.values() {
            if !self.lanes.contains_key(&m.lane_id) {
                issues.push(AuditIssue {
                    code: "ORPHAN_MARKER".to_string(),
                    message: format!("标记 {} 关联的轨道不存在", m.id.0),
                });
            }
            if let Some(slot) = m.shortcut_slot {
                if let Some(prev) = seen_slots.insert(slot, m.id) {
                    issues.push(AuditIssue {
                        code: "DUPLICATE_SLOT".to_string(),
                        message: format!(
                            "快捷键槽位 {slot} 同时绑定在标记 {} 与 {}",
                            prev.0, m.id.0
                        ),
                    });
                }
            }
        }
        for r in self.regions.values() {
            if !self.lanes.contains_key(&r.lane_id) {
                issues.push(AuditIssue {
                    code: "ORPHAN_REGION".to_string(),
                    message: format!("彩色区域 {} 关联的轨道不存在", r.id.0),
                });
            }
            if r.start_frame >= r.end_frame {
                issues.push(AuditIssue {
                    code: "INVALID_REGION_SPAN".to_string(),
                    message: format!("彩色区域 {} 的起止帧顺序非法", r.id.0),
                });
            }
        }
        let fingerprint = self.compute_fingerprint();
        TimelineAuditReport {
            lane_count: self.lanes.len(),
            marker_count: self.markers.len(),
            region_count: self.regions.len(),
            issues,
            fingerprint,
        }
    }

    pub fn compute_fingerprint(&self) -> u64 {
        let mut h = FNV_OFFSET_BASIS;
        h = fnv_update_u64(h, u64::from(self.clock.sample_rate));
        h = fnv_update_u64(h, u64::from(self.clock.ppq));
        h = fnv_update_u64(h, u64::from(self.clock.bpm_milli));
        h = fnv_update_u64(h, u64::from(self.clock.numerator));
        h = fnv_update_u64(h, u64::from(self.clock.denominator));
        for lane in self.lanes.values() {
            h = fnv_update_u64(h, lane.id.0);
            h = fnv_update_bytes(h, lane.name.as_bytes());
            h = fnv_update_u64(h, u64::from(lane.order_index));
            h = fnv_update_bytes(
                h,
                &[
                    lane.default_color.r,
                    lane.default_color.g,
                    lane.default_color.b,
                    lane.default_color.alpha,
                    u8::from(lane.visible),
                    u8::from(lane.locked),
                    u8::from(lane.snap_enabled),
                ],
            );
        }
        for m in self.markers.values() {
            h = fnv_update_u64(h, m.id.0);
            h = fnv_update_u64(h, m.lane_id.0);
            h = fnv_update_bytes(h, m.name.as_bytes());
            h = fnv_update_bytes(h, m.kind.as_code().as_bytes());
            h = fnv_update_u64(h, m.frame);
            h = fnv_update_bytes(h, &[m.color.r, m.color.g, m.color.b, m.color.alpha]);
            h = fnv_update_u64(h, u64::from(m.shortcut_slot.unwrap_or(0)));
        }
        for r in self.regions.values() {
            h = fnv_update_u64(h, r.id.0);
            h = fnv_update_u64(h, r.lane_id.0);
            h = fnv_update_bytes(h, r.name.as_bytes());
            h = fnv_update_bytes(h, r.kind.as_code().as_bytes());
            h = fnv_update_u64(h, r.start_frame);
            h = fnv_update_u64(h, r.end_frame);
            h = fnv_update_bytes(
                h,
                &[
                    r.color.r,
                    r.color.g,
                    r.color.b,
                    r.color.alpha,
                    r.fill_opacity,
                ],
            );
            for tag in &r.tags {
                h = fnv_update_bytes(h, tag.as_bytes());
            }
        }
        h
    }

    pub fn export_snapshot(&self) -> String {
        let mut lines = Vec::new();
        lines.push("MARKER_LANE_SPEC_V1".to_string());
        lines.push(format!(
            "CLOCK\t{}\t{}\t{}\t{}\t{}",
            self.clock.sample_rate,
            self.clock.ppq,
            self.clock.bpm_milli,
            self.clock.numerator,
            self.clock.denominator
        ));
        for lane in self.lanes.values() {
            lines.push(format!(
                "LANE\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                lane.id.0,
                escape_field(&lane.name),
                lane.order_index,
                lane.default_color.to_hex(),
                u8::from(lane.visible),
                u8::from(lane.locked),
                u8::from(lane.snap_enabled),
                lane.max_markers,
                lane.max_regions
            ));
        }
        for m in self.markers.values() {
            let slot_str = m
                .shortcut_slot
                .map(|s| s.to_string())
                .unwrap_or_else(|| "0".to_string());
            lines.push(format!(
                "MARKER\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                m.id.0,
                m.lane_id.0,
                escape_field(&m.name),
                m.kind.as_code(),
                m.frame,
                m.tick,
                m.color.to_hex(),
                escape_field(&m.note),
                u8::from(m.locked),
                u8::from(m.visible),
                slot_str,
                m.sequence
            ));
        }
        for r in self.regions.values() {
            let tags_joined = r
                .tags
                .iter()
                .map(|t| escape_field(t))
                .collect::<Vec<String>>()
                .join(",");
            lines.push(format!(
                "REGION\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                r.id.0,
                r.lane_id.0,
                escape_field(&r.name),
                r.kind.as_code(),
                r.start_frame,
                r.end_frame,
                r.start_tick,
                r.end_tick,
                r.color.to_hex(),
                r.fill_opacity,
                u8::from(r.locked),
                u8::from(r.visible),
                tags_joined
            ));
        }
        for (chord, action) in self.shortcuts.bindings() {
            lines.push(format!(
                "KEY\t{}\t{}\t{}",
                chord.modifiers.to_bits(),
                chord.key.as_code(),
                action.as_code()
            ));
        }
        let body = lines.join("\n");
        let checksum = fnv_update_bytes(FNV_OFFSET_BASIS, body.as_bytes());
        format!("{body}\nCHECKSUM\t{checksum:016x}")
    }

    pub fn import_snapshot(text: &str) -> Result<Self, SpecError> {
        let mut raw_lines: Vec<&str> = text.lines().collect();
        if raw_lines.len() < 3 {
            return Err(SpecError::CorruptedSnapshot("快照内容行数不足".to_string()));
        }
        let checksum_line = raw_lines
            .pop()
            .ok_or_else(|| SpecError::CorruptedSnapshot("缺少校验和行".to_string()))?;
        let checksum_parts: Vec<&str> = checksum_line.split('\t').collect();
        if checksum_parts.len() != 2 || checksum_parts[0] != "CHECKSUM" {
            return Err(SpecError::CorruptedSnapshot("校验和行格式非法".to_string()));
        }
        let expected_hex = checksum_parts[1];
        let body = raw_lines.join("\n");
        let actual_sum = fnv_update_bytes(FNV_OFFSET_BASIS, body.as_bytes());
        if format!("{actual_sum:016x}") != expected_hex {
            return Err(SpecError::CorruptedSnapshot(
                "快照校验和不匹配，内容可能已被篡改".to_string(),
            ));
        }
        if raw_lines[0] != "MARKER_LANE_SPEC_V1" {
            return Err(SpecError::CorruptedSnapshot("快照版本头不支持".to_string()));
        }
        let clock_parts: Vec<&str> = raw_lines[1].split('\t').collect();
        if clock_parts.len() != 6 || clock_parts[0] != "CLOCK" {
            return Err(SpecError::CorruptedSnapshot(
                "时钟配置行格式非法".to_string(),
            ));
        }
        let clock = SampleClockConfig::new(
            parse_u32(clock_parts[1])?,
            parse_u32(clock_parts[2])?,
            parse_u32(clock_parts[3])?,
            parse_u8(clock_parts[4])?,
            parse_u8(clock_parts[5])?,
        )?;
        let mut manager = Self {
            clock,
            lanes: BTreeMap::new(),
            markers: BTreeMap::new(),
            regions: BTreeMap::new(),
            shortcuts: ShortcutMap::new(),
            history: NavigationHistory::new(64)?,
            next_lane_id: 1,
            next_marker_id: 1,
            next_region_id: 1,
            next_sequence: 1,
        };
        for line in &raw_lines[2..] {
            let parts: Vec<&str> = line.split('\t').collect();
            match parts.first().copied() {
                Some("LANE") if parts.len() == 10 => {
                    let id = MarkerLaneId(parse_u64(parts[1])?);
                    let name = unescape_field(parts[2])?;
                    let order_index = parse_u32(parts[3])?;
                    let default_color = RegionColor::from_hex(parts[4])?;
                    let visible = parse_bool(parts[5])?;
                    let locked = parse_bool(parts[6])?;
                    let snap_enabled = parse_bool(parts[7])?;
                    let max_markers = parse_usize(parts[8])?;
                    let max_regions = parse_usize(parts[9])?;
                    manager.next_lane_id = manager.next_lane_id.max(id.0.saturating_add(1));
                    manager.lanes.insert(
                        id,
                        MarkerLane {
                            id,
                            name,
                            order_index,
                            default_color,
                            visible,
                            locked,
                            snap_enabled,
                            max_markers,
                            max_regions,
                        },
                    );
                }
                Some("MARKER") if parts.len() == 13 => {
                    let id = MarkerId(parse_u64(parts[1])?);
                    let lane_id = MarkerLaneId(parse_u64(parts[2])?);
                    let name = unescape_field(parts[3])?;
                    let kind = MarkerKind::from_code(parts[4])?;
                    let frame = parse_u64(parts[5])?;
                    let tick = parse_u64(parts[6])?;
                    let color = RegionColor::from_hex(parts[7])?;
                    let note = unescape_field(parts[8])?;
                    let locked = parse_bool(parts[9])?;
                    let visible = parse_bool(parts[10])?;
                    let slot_raw = parse_u8(parts[11])?;
                    let shortcut_slot = if slot_raw == 0 {
                        None
                    } else {
                        validate_shortcut_slot(slot_raw)?;
                        Some(slot_raw)
                    };
                    let sequence = parse_u64(parts[12])?;
                    manager.next_marker_id = manager.next_marker_id.max(id.0.saturating_add(1));
                    manager.next_sequence = manager.next_sequence.max(sequence.saturating_add(1));
                    manager.markers.insert(
                        id,
                        MarkerRecord {
                            id,
                            lane_id,
                            name,
                            kind,
                            frame,
                            tick,
                            color,
                            note,
                            locked,
                            visible,
                            shortcut_slot,
                            sequence,
                        },
                    );
                }
                Some("REGION") if parts.len() == 14 => {
                    let id = RegionId(parse_u64(parts[1])?);
                    let lane_id = MarkerLaneId(parse_u64(parts[2])?);
                    let name = unescape_field(parts[3])?;
                    let kind = RegionKind::from_code(parts[4])?;
                    let start_frame = parse_u64(parts[5])?;
                    let end_frame = parse_u64(parts[6])?;
                    if start_frame >= end_frame {
                        return Err(SpecError::CorruptedSnapshot(
                            "快照中区域起止帧顺序非法".to_string(),
                        ));
                    }
                    let start_tick = parse_u64(parts[7])?;
                    let end_tick = parse_u64(parts[8])?;
                    let color = RegionColor::from_hex(parts[9])?;
                    let fill_opacity = parse_u8(parts[10])?;
                    let locked = parse_bool(parts[11])?;
                    let visible = parse_bool(parts[12])?;
                    let mut tags = BTreeSet::new();
                    if !parts[13].is_empty() {
                        for raw_tag in parts[13].split(',') {
                            tags.insert(unescape_field(raw_tag)?);
                        }
                    }
                    manager.next_region_id = manager.next_region_id.max(id.0.saturating_add(1));
                    manager.regions.insert(
                        id,
                        ColorRegion {
                            id,
                            lane_id,
                            name,
                            kind,
                            start_frame,
                            end_frame,
                            start_tick,
                            end_tick,
                            color,
                            fill_opacity,
                            locked,
                            visible,
                            tags,
                        },
                    );
                }
                Some("KEY") if parts.len() == 4 => {
                    let modifiers = ModifierMask::from_bits(parse_u8(parts[1])?)?;
                    let key = ShortcutKey::from_code(parts[2])?;
                    let action = NavigationAction::from_code(parts[3])?;
                    let chord = ShortcutChord::new(modifiers, key)?;
                    manager.shortcuts.bind(chord, action)?;
                }
                _ => {
                    return Err(SpecError::CorruptedSnapshot(format!(
                        "无法识别的快照记录行：{line}"
                    )));
                }
            }
        }
        Ok(manager)
    }

    fn ensure_lane_unlocked(&self, lane_id: MarkerLaneId) -> Result<(), SpecError> {
        let lane = self
            .lanes
            .get(&lane_id)
            .ok_or_else(|| SpecError::NotFound("指定的标记轨不存在".to_string()))?;
        if lane.locked {
            return Err(SpecError::Locked("目标标记轨已锁定，无法修改".to_string()));
        }
        Ok(())
    }

    fn filtered_markers_sorted(&self, filter: &NavigationFilter) -> Vec<&MarkerRecord> {
        let mut out: Vec<&MarkerRecord> = self
            .markers
            .values()
            .filter(|m| {
                if let Some(lid) = filter.lane_id
                    && m.lane_id != lid
                {
                    return false;
                }
                if !filter.marker_kinds.is_empty() && !filter.marker_kinds.contains(&m.kind) {
                    return false;
                }
                let lane_visible = self
                    .lanes
                    .get(&m.lane_id)
                    .map(|l| l.visible)
                    .unwrap_or(false);
                if filter.only_visible && (!m.visible || !lane_visible) {
                    return false;
                }
                if filter.skip_locked && m.locked {
                    return false;
                }
                true
            })
            .collect();
        out.sort_by_key(|m| (m.frame, m.sequence, m.id));
        out
    }

    fn filtered_regions_sorted(&self, filter: &NavigationFilter) -> Vec<&ColorRegion> {
        let mut out: Vec<&ColorRegion> = self
            .regions
            .values()
            .filter(|r| {
                if let Some(lid) = filter.lane_id
                    && r.lane_id != lid
                {
                    return false;
                }
                if !filter.region_kinds.is_empty() && !filter.region_kinds.contains(&r.kind) {
                    return false;
                }
                let lane_visible = self
                    .lanes
                    .get(&r.lane_id)
                    .map(|l| l.visible)
                    .unwrap_or(false);
                if filter.only_visible && (!r.visible || !lane_visible) {
                    return false;
                }
                if filter.skip_locked && r.locked {
                    return false;
                }
                true
            })
            .collect();
        out.sort_by_key(|r| (r.start_frame, r.end_frame, r.id));
        out
    }
}

fn marker_to_outcome(marker: &MarkerRecord, wrapped: bool) -> JumpOutcome {
    JumpOutcome {
        target_frame: marker.frame,
        target_tick: marker.tick,
        marker_id: Some(marker.id),
        region_id: None,
        label: marker.name.clone(),
        wrapped,
    }
}

fn region_to_outcome(region: &ColorRegion, wrapped: bool) -> JumpOutcome {
    JumpOutcome {
        target_frame: region.start_frame,
        target_tick: region.start_tick,
        marker_id: None,
        region_id: Some(region.id),
        label: region.name.clone(),
        wrapped,
    }
}

fn validate_name(raw: &str, field_label: &str) -> Result<String, SpecError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(SpecError::InvalidInput(format!("{field_label}不能为空")));
    }
    if trimmed.chars().count() > MAX_NAME_LEN {
        return Err(SpecError::InvalidInput(format!(
            "{field_label}长度不能超过 {MAX_NAME_LEN} 个字符"
        )));
    }
    Ok(trimmed.to_string())
}

fn validate_note(raw: &str) -> Result<String, SpecError> {
    let trimmed = raw.trim();
    if trimmed.chars().count() > MAX_NOTE_LEN {
        return Err(SpecError::InvalidInput(format!(
            "备注长度不能超过 {MAX_NOTE_LEN} 个字符"
        )));
    }
    Ok(trimmed.to_string())
}

fn validate_tags(tags: &[&str]) -> Result<BTreeSet<String>, SpecError> {
    let mut set = BTreeSet::new();
    for raw in tags {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.chars().count() > MAX_TAG_LEN {
            return Err(SpecError::InvalidInput(format!(
                "标签长度不能超过 {MAX_TAG_LEN} 个字符"
            )));
        }
        set.insert(trimmed.to_string());
    }
    if set.len() > MAX_TAGS_PER_REGION {
        return Err(SpecError::QuotaExceeded(format!(
            "单个区域最多允许 {MAX_TAGS_PER_REGION} 个标签"
        )));
    }
    Ok(set)
}

fn validate_shortcut_slot(slot: u8) -> Result<(), SpecError> {
    if slot == 0 || slot > MAX_SHORTCUT_SLOT {
        return Err(SpecError::InvalidInput(format!(
            "快捷键槽位必须在 1 至 {MAX_SHORTCUT_SLOT} 之间"
        )));
    }
    Ok(())
}

fn apply_signed_delta(base: u64, delta: i64) -> Result<u64, SpecError> {
    if delta >= 0 {
        base.checked_add(delta as u64)
            .ok_or_else(|| SpecError::InvalidInput("时间轴帧位置发生上溢".to_string()))
    } else {
        let abs = delta.unsigned_abs();
        base.checked_sub(abs)
            .ok_or_else(|| SpecError::InvalidInput("时间轴帧位置不能小于 0".to_string()))
    }
}

fn fnv_update_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn fnv_update_u64(hash: u64, value: u64) -> u64 {
    fnv_update_bytes(hash, &value.to_le_bytes())
}

fn escape_field(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            ',' => out.push_str("\\c"),
            other => out.push(other),
        }
    }
    out
}

fn unescape_field(value: &str) -> Result<String, SpecError> {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            let next = chars
                .next()
                .ok_or_else(|| SpecError::CorruptedSnapshot("快照转义序列不完整".to_string()))?;
            match next {
                '\\' => out.push('\\'),
                't' => out.push('\t'),
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                'c' => out.push(','),
                _ => {
                    return Err(SpecError::CorruptedSnapshot(format!(
                        "快照包含非法转义符：\\{next}"
                    )));
                }
            }
        } else {
            out.push(ch);
        }
    }
    Ok(out)
}

fn parse_u64(raw: &str) -> Result<u64, SpecError> {
    raw.parse::<u64>()
        .map_err(|_| SpecError::CorruptedSnapshot(format!("无法解析无符号 64 位整数：{raw}")))
}

fn parse_u32(raw: &str) -> Result<u32, SpecError> {
    raw.parse::<u32>()
        .map_err(|_| SpecError::CorruptedSnapshot(format!("无法解析无符号 32 位整数：{raw}")))
}

fn parse_u8(raw: &str) -> Result<u8, SpecError> {
    raw.parse::<u8>()
        .map_err(|_| SpecError::CorruptedSnapshot(format!("无法解析无符号 8 位整数：{raw}")))
}

fn parse_usize(raw: &str) -> Result<usize, SpecError> {
    raw.parse::<usize>()
        .map_err(|_| SpecError::CorruptedSnapshot(format!("无法解析大小整数：{raw}")))
}

fn parse_bool(raw: &str) -> Result<bool, SpecError> {
    match raw {
        "0" => Ok(false),
        "1" => Ok(true),
        _ => Err(SpecError::CorruptedSnapshot(format!(
            "无法解析布尔值：{raw}"
        ))),
    }
}

#[cfg(test)]
mod tests;
