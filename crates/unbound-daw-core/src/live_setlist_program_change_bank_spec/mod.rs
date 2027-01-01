use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt::{Display, Formatter, Result as FmtResult};

#[cfg(test)]
mod tests;

const MIN_TEMPO_BPM_MILLI: u32 = 20_000;
const MAX_TEMPO_BPM_MILLI: u32 = 300_000;
const MAX_MIDI_DATA_VALUE: u8 = 127;
const MIN_MIDI_CHANNEL: u8 = 1;
const MAX_MIDI_CHANNEL: u8 = 16;
const CC_BANK_SELECT_MSB: u8 = 0;
const CC_BANK_SELECT_LSB: u8 = 32;
const CC_SUSTAIN_PEDAL: u8 = 64;
const CC_ALL_NOTES_OFF: u8 = 123;

pub fn min_tempo_bpm_milli() -> u32 {
    MIN_TEMPO_BPM_MILLI
}

pub fn max_tempo_bpm_milli() -> u32 {
    MAX_TEMPO_BPM_MILLI
}

pub fn cc_bank_select_msb() -> u8 {
    CC_BANK_SELECT_MSB
}

pub fn cc_bank_select_lsb() -> u8 {
    CC_BANK_SELECT_LSB
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SetlistProgramChangeError {
    EmptyIdentifier {
        field: &'static str,
    },
    DuplicateIdentifier {
        kind: &'static str,
        id: String,
    },
    InvalidMidiChannel {
        port_id: String,
        channel: u8,
    },
    InvalidBankMsb {
        port_id: String,
        value: u8,
    },
    InvalidBankLsb {
        port_id: String,
        value: u8,
    },
    InvalidProgramNumber {
        port_id: String,
        value: u8,
    },
    InvalidTempoBpmMilli {
        value: u32,
    },
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    InvalidSectionLength {
        section_id: String,
    },
    InvalidSectionStartBar {
        section_id: String,
    },
    InvalidTransportPosition {
        bar: u32,
        beat: u32,
        tick_in_beat: u32,
        ppq: u32,
    },
    EmptySetlist,
    EmptySongSections {
        song_id: String,
    },
    SongNotFound {
        song_id: String,
    },
    SectionNotFound {
        song_id: String,
        section_id: String,
    },
    CueNotFound {
        song_id: String,
        section_id: String,
        cue_id: String,
    },
    PortNotRegistered {
        port_id: String,
    },
    HardwareDebounceViolation {
        port_id: String,
        earliest_ms: u64,
        requested_ms: u64,
    },
    NotInInterlude,
    AlreadyAtBoundary {
        direction: &'static str,
    },
    NoPendingTransition,
}

impl Display for SetlistProgramChangeError {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        match self {
            Self::EmptyIdentifier { field } => {
                write!(f, "标识符字段「{field}」不能为空")
            }
            Self::DuplicateIdentifier { kind, id } => {
                write!(f, "检测到重复的{kind}标识「{id}」")
            }
            Self::InvalidMidiChannel { port_id, channel } => {
                write!(
                    f,
                    "端口「{port_id}」的 MIDI 通道 {channel} 非法，合法范围为 1 至 16"
                )
            }
            Self::InvalidBankMsb { port_id, value } => {
                write!(
                    f,
                    "端口「{port_id}」的 Bank Select MSB（CC0）数值 {value} 超出范围，合法范围为 0 至 127"
                )
            }
            Self::InvalidBankLsb { port_id, value } => {
                write!(
                    f,
                    "端口「{port_id}」的 Bank Select LSB（CC32）数值 {value} 超出范围，合法范围为 0 至 127"
                )
            }
            Self::InvalidProgramNumber { port_id, value } => {
                write!(
                    f,
                    "端口「{port_id}」的 Program Change 音色号 {value} 超出范围，合法范围为 0 至 127"
                )
            }
            Self::InvalidTempoBpmMilli { value } => {
                write!(
                    f,
                    "速度值 {value}（千分之一 BPM）超出允许范围，合法范围为 {MIN_TEMPO_BPM_MILLI} 至 {MAX_TEMPO_BPM_MILLI}"
                )
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(
                    f,
                    "拍号 {numerator}/{denominator} 非法，分子须为 1 至 32 且分母须为 1、2、4、8、16 或 32"
                )
            }
            Self::InvalidSectionLength { section_id } => {
                write!(f, "段落「{section_id}」的小节长度必须至少为 1")
            }
            Self::InvalidSectionStartBar { section_id } => {
                write!(f, "段落「{section_id}」的起始小节号必须至少为 1")
            }
            Self::InvalidTransportPosition {
                bar,
                beat,
                tick_in_beat,
                ppq,
            } => {
                write!(
                    f,
                    "走带位置非法（第 {bar} 小节第 {beat} 拍，拍内滴答 {tick_in_beat}，每拍精度 {ppq}）"
                )
            }
            Self::EmptySetlist => write!(f, "曲目单不能为空，至少需要包含一首曲目"),
            Self::EmptySongSections { song_id } => {
                write!(f, "曲目「{song_id}」至少需要包含一个段落")
            }
            Self::SongNotFound { song_id } => {
                write!(f, "未在曲目单中找到曲目「{song_id}」")
            }
            Self::SectionNotFound {
                song_id,
                section_id,
            } => {
                write!(f, "未在曲目「{song_id}」中找到段落「{section_id}」")
            }
            Self::CueNotFound {
                song_id,
                section_id,
                cue_id,
            } => {
                write!(
                    f,
                    "未在曲目「{song_id}」的段落「{section_id}」中找到切换点「{cue_id}」"
                )
            }
            Self::PortNotRegistered { port_id } => {
                write!(f, "外设 MIDI 端口「{port_id}」尚未注册")
            }
            Self::HardwareDebounceViolation {
                port_id,
                earliest_ms,
                requested_ms,
            } => {
                write!(
                    f,
                    "端口「{port_id}」触发硬件切换防抖保护，最早允许切换时刻为 {earliest_ms} 毫秒，当前请求为 {requested_ms} 毫秒"
                )
            }
            Self::NotInInterlude => {
                write!(f, "当前未处于临时插曲状态，无法执行返回主曲目单操作")
            }
            Self::AlreadyAtBoundary { direction } => {
                write!(f, "已到达曲目单{direction}边界，无法继续移动")
            }
            Self::NoPendingTransition => {
                write!(f, "当前不存在待执行的预加载切换任务")
            }
        }
    }
}

impl Error for SetlistProgramChangeError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum KeyRoot {
    C,
    CSharp,
    D,
    DSharp,
    E,
    F,
    FSharp,
    G,
    GSharp,
    A,
    ASharp,
    B,
}

impl KeyRoot {
    pub fn symbol(self) -> &'static str {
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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum KeyMode {
    Major,
    Minor,
    Dorian,
    Mixolydian,
}

impl KeyMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Major => "大调",
            Self::Minor => "小调",
            Self::Dorian => "多利亚调式",
            Self::Mixolydian => "混合利底亚调式",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MusicalKey {
    pub root: KeyRoot,
    pub mode: KeyMode,
}

impl MusicalKey {
    pub fn new(root: KeyRoot, mode: KeyMode) -> Self {
        Self { root, mode }
    }

    pub fn display_label(self) -> String {
        format!("{}{}", self.root.symbol(), self.mode.label_zh())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignature {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, SetlistProgramChangeError> {
        let valid_num = (1..=32).contains(&numerator);
        let valid_den = matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if !valid_num || !valid_den {
            return Err(SetlistProgramChangeError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn beats_per_bar(self) -> u32 {
        u32::from(self.numerator)
    }

    pub fn beat_duration_ms(self, tempo_bpm_milli: u32) -> Result<u64, SetlistProgramChangeError> {
        validate_tempo_bpm_milli(tempo_bpm_milli)?;
        let quarter_ms_scaled = 60_000_000u128;
        let scaled = quarter_ms_scaled * 4u128;
        let divisor = u128::from(tempo_bpm_milli) * u128::from(self.denominator);
        let beat_ms = (scaled + (divisor / 2)) / divisor;
        Ok(beat_ms as u64)
    }

    pub fn bar_duration_ms(self, tempo_bpm_milli: u32) -> Result<u64, SetlistProgramChangeError> {
        let beat_ms = self.beat_duration_ms(tempo_bpm_milli)?;
        Ok(beat_ms.saturating_mul(u64::from(self.numerator)))
    }
}

pub fn validate_tempo_bpm_milli(tempo_bpm_milli: u32) -> Result<(), SetlistProgramChangeError> {
    if !(MIN_TEMPO_BPM_MILLI..=MAX_TEMPO_BPM_MILLI).contains(&tempo_bpm_milli) {
        return Err(SetlistProgramChangeError::InvalidTempoBpmMilli {
            value: tempo_bpm_milli,
        });
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuantizeBoundary {
    Immediate,
    NextBeat,
    NextBar,
    EndOfSection,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DebouncePolicy {
    Defer,
    Reject,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpilloverPolicy {
    pub enabled: bool,
    pub timeout_ms: u32,
    pub send_sustain_off: bool,
    pub send_all_notes_off: bool,
}

impl Default for SpilloverPolicy {
    fn default() -> Self {
        Self {
            enabled: true,
            timeout_ms: 1500,
            send_sustain_off: true,
            send_all_notes_off: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PatchTarget {
    pub port_id: String,
    pub channel: u8,
    pub bank_msb: Option<u8>,
    pub bank_lsb: Option<u8>,
    pub program: u8,
    pub force_resend: bool,
}

impl PatchTarget {
    pub fn validate(&self) -> Result<(), SetlistProgramChangeError> {
        if self.port_id.trim().is_empty() {
            return Err(SetlistProgramChangeError::EmptyIdentifier { field: "port_id" });
        }
        if !(MIN_MIDI_CHANNEL..=MAX_MIDI_CHANNEL).contains(&self.channel) {
            return Err(SetlistProgramChangeError::InvalidMidiChannel {
                port_id: self.port_id.clone(),
                channel: self.channel,
            });
        }
        if let Some(msb) = self.bank_msb {
            if msb > MAX_MIDI_DATA_VALUE {
                return Err(SetlistProgramChangeError::InvalidBankMsb {
                    port_id: self.port_id.clone(),
                    value: msb,
                });
            }
        }
        if let Some(lsb) = self.bank_lsb {
            if lsb > MAX_MIDI_DATA_VALUE {
                return Err(SetlistProgramChangeError::InvalidBankLsb {
                    port_id: self.port_id.clone(),
                    value: lsb,
                });
            }
        }
        if self.program > MAX_MIDI_DATA_VALUE {
            return Err(SetlistProgramChangeError::InvalidProgramNumber {
                port_id: self.port_id.clone(),
                value: self.program,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CueSpec {
    pub id: String,
    pub label: String,
    pub bar_offset_in_section: u32,
    pub beat_offset: u32,
    pub boundary: QuantizeBoundary,
    pub pre_arm_lead_ms: u32,
    pub spillover: SpilloverPolicy,
    pub patches: Vec<PatchTarget>,
}

impl CueSpec {
    pub fn validate(&self) -> Result<(), SetlistProgramChangeError> {
        if self.id.trim().is_empty() {
            return Err(SetlistProgramChangeError::EmptyIdentifier { field: "cue.id" });
        }
        for target in &self.patches {
            target.validate()?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SectionSpec {
    pub id: String,
    pub name: String,
    pub start_bar: u32,
    pub length_bars: u32,
    pub tempo_override_bpm_milli: Option<u32>,
    pub time_signature_override: Option<TimeSignature>,
    pub key_override: Option<MusicalKey>,
    pub cues: Vec<CueSpec>,
}

impl SectionSpec {
    pub fn end_bar_exclusive(&self) -> u32 {
        self.start_bar.saturating_add(self.length_bars)
    }

    pub fn validate(&self) -> Result<(), SetlistProgramChangeError> {
        if self.id.trim().is_empty() {
            return Err(SetlistProgramChangeError::EmptyIdentifier {
                field: "section.id",
            });
        }
        if self.start_bar == 0 {
            return Err(SetlistProgramChangeError::InvalidSectionStartBar {
                section_id: self.id.clone(),
            });
        }
        if self.length_bars == 0 {
            return Err(SetlistProgramChangeError::InvalidSectionLength {
                section_id: self.id.clone(),
            });
        }
        if let Some(tempo) = self.tempo_override_bpm_milli {
            validate_tempo_bpm_milli(tempo)?;
        }
        if let Some(sig) = self.time_signature_override {
            TimeSignature::new(sig.numerator, sig.denominator)?;
        }
        let mut seen_cues = BTreeSet::new();
        for cue in &self.cues {
            cue.validate()?;
            if !seen_cues.insert(cue.id.clone()) {
                return Err(SetlistProgramChangeError::DuplicateIdentifier {
                    kind: "切换点",
                    id: cue.id.clone(),
                });
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SongSpec {
    pub id: String,
    pub title: String,
    pub key: MusicalKey,
    pub tempo_bpm_milli: u32,
    pub time_signature: TimeSignature,
    pub sections: Vec<SectionSpec>,
}

impl SongSpec {
    pub fn validate(&self) -> Result<(), SetlistProgramChangeError> {
        if self.id.trim().is_empty() {
            return Err(SetlistProgramChangeError::EmptyIdentifier { field: "song.id" });
        }
        validate_tempo_bpm_milli(self.tempo_bpm_milli)?;
        TimeSignature::new(
            self.time_signature.numerator,
            self.time_signature.denominator,
        )?;
        if self.sections.is_empty() {
            return Err(SetlistProgramChangeError::EmptySongSections {
                song_id: self.id.clone(),
            });
        }
        let mut seen_sections = BTreeSet::new();
        for section in &self.sections {
            section.validate()?;
            if !seen_sections.insert(section.id.clone()) {
                return Err(SetlistProgramChangeError::DuplicateIdentifier {
                    kind: "段落",
                    id: section.id.clone(),
                });
            }
        }
        Ok(())
    }

    pub fn effective_tempo_bpm_milli(&self, section_index: usize) -> u32 {
        match self
            .sections
            .get(section_index)
            .and_then(|s| s.tempo_override_bpm_milli)
        {
            Some(v) => v,
            None => self.tempo_bpm_milli,
        }
    }

    pub fn effective_time_signature(&self, section_index: usize) -> TimeSignature {
        match self
            .sections
            .get(section_index)
            .and_then(|s| s.time_signature_override)
        {
            Some(v) => v,
            None => self.time_signature,
        }
    }

    pub fn effective_key(&self, section_index: usize) -> MusicalKey {
        match self
            .sections
            .get(section_index)
            .and_then(|s| s.key_override)
        {
            Some(v) => v,
            None => self.key,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetlistSpec {
    pub id: String,
    pub title: String,
    pub songs: Vec<SongSpec>,
}

impl SetlistSpec {
    pub fn validate(&self) -> Result<(), SetlistProgramChangeError> {
        if self.id.trim().is_empty() {
            return Err(SetlistProgramChangeError::EmptyIdentifier {
                field: "setlist.id",
            });
        }
        if self.songs.is_empty() {
            return Err(SetlistProgramChangeError::EmptySetlist);
        }
        let mut seen_songs = BTreeSet::new();
        for song in &self.songs {
            song.validate()?;
            if !seen_songs.insert(song.id.clone()) {
                return Err(SetlistProgramChangeError::DuplicateIdentifier {
                    kind: "曲目",
                    id: song.id.clone(),
                });
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SetlistPosition {
    pub song_index: usize,
    pub section_index: usize,
    pub cue_index: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavigationMode {
    MainSetlist,
    AdHocInterlude,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SetlistNavigator {
    setlist: SetlistSpec,
    current: SetlistPosition,
    mode: NavigationMode,
    history: Vec<SetlistPosition>,
    interlude_song: Option<SongSpec>,
    interlude_return_position: Option<SetlistPosition>,
    interlude_section_index: usize,
    interlude_cue_index: Option<usize>,
}

impl SetlistNavigator {
    pub fn new(setlist: SetlistSpec) -> Result<Self, SetlistProgramChangeError> {
        setlist.validate()?;
        let initial_cue = if setlist.songs[0].sections[0].cues.is_empty() {
            None
        } else {
            Some(0)
        };
        Ok(Self {
            setlist,
            current: SetlistPosition {
                song_index: 0,
                section_index: 0,
                cue_index: initial_cue,
            },
            mode: NavigationMode::MainSetlist,
            history: Vec::new(),
            interlude_song: None,
            interlude_return_position: None,
            interlude_section_index: 0,
            interlude_cue_index: None,
        })
    }

    pub fn setlist(&self) -> &SetlistSpec {
        &self.setlist
    }

    pub fn mode(&self) -> NavigationMode {
        self.mode
    }

    pub fn current_position(&self) -> SetlistPosition {
        self.current
    }

    pub fn history(&self) -> &[SetlistPosition] {
        &self.history
    }

    pub fn current_song(&self) -> &SongSpec {
        if self.mode == NavigationMode::AdHocInterlude {
            if let Some(song) = &self.interlude_song {
                return song;
            }
        }
        &self.setlist.songs[self.current.song_index]
    }

    pub fn current_section(&self) -> &SectionSpec {
        if self.mode == NavigationMode::AdHocInterlude {
            if let Some(song) = &self.interlude_song {
                return &song.sections[self.interlude_section_index];
            }
        }
        &self.setlist.songs[self.current.song_index].sections[self.current.section_index]
    }

    pub fn current_cue(&self) -> Option<&CueSpec> {
        let section = self.current_section();
        let cue_idx = if self.mode == NavigationMode::AdHocInterlude {
            self.interlude_cue_index
        } else {
            self.current.cue_index
        };
        cue_idx.and_then(|idx| section.cues.get(idx))
    }

    pub fn step_next(&mut self) -> Result<SetlistPosition, SetlistProgramChangeError> {
        if self.mode == NavigationMode::AdHocInterlude {
            return self.step_next_in_interlude();
        }
        let next_pos = self.compute_next_main_position()?;
        self.history.push(self.current);
        self.current = next_pos;
        Ok(self.current)
    }

    fn step_next_in_interlude(&mut self) -> Result<SetlistPosition, SetlistProgramChangeError> {
        let Some(song) = &self.interlude_song else {
            return Err(SetlistProgramChangeError::NotInInterlude);
        };
        let section = &song.sections[self.interlude_section_index];
        if let Some(cue_idx) = self.interlude_cue_index {
            if cue_idx + 1 < section.cues.len() {
                self.interlude_cue_index = Some(cue_idx + 1);
                return Ok(SetlistPosition {
                    song_index: 0,
                    section_index: self.interlude_section_index,
                    cue_index: self.interlude_cue_index,
                });
            }
        }
        if self.interlude_section_index + 1 < song.sections.len() {
            self.interlude_section_index += 1;
            let next_sec = &song.sections[self.interlude_section_index];
            self.interlude_cue_index = if next_sec.cues.is_empty() {
                None
            } else {
                Some(0)
            };
            return Ok(SetlistPosition {
                song_index: 0,
                section_index: self.interlude_section_index,
                cue_index: self.interlude_cue_index,
            });
        }
        Err(SetlistProgramChangeError::AlreadyAtBoundary {
            direction: "末尾"
        })
    }

    fn compute_next_main_position(&self) -> Result<SetlistPosition, SetlistProgramChangeError> {
        let song = &self.setlist.songs[self.current.song_index];
        let section = &song.sections[self.current.section_index];
        if let Some(cue_idx) = self.current.cue_index {
            if cue_idx + 1 < section.cues.len() {
                return Ok(SetlistPosition {
                    song_index: self.current.song_index,
                    section_index: self.current.section_index,
                    cue_index: Some(cue_idx + 1),
                });
            }
        }
        if self.current.section_index + 1 < song.sections.len() {
            let next_sec_idx = self.current.section_index + 1;
            let next_cue = if song.sections[next_sec_idx].cues.is_empty() {
                None
            } else {
                Some(0)
            };
            return Ok(SetlistPosition {
                song_index: self.current.song_index,
                section_index: next_sec_idx,
                cue_index: next_cue,
            });
        }
        if self.current.song_index + 1 < self.setlist.songs.len() {
            let next_song_idx = self.current.song_index + 1;
            let next_cue = if self.setlist.songs[next_song_idx].sections[0]
                .cues
                .is_empty()
            {
                None
            } else {
                Some(0)
            };
            return Ok(SetlistPosition {
                song_index: next_song_idx,
                section_index: 0,
                cue_index: next_cue,
            });
        }
        Err(SetlistProgramChangeError::AlreadyAtBoundary {
            direction: "末尾"
        })
    }

    pub fn step_previous(&mut self) -> Result<SetlistPosition, SetlistProgramChangeError> {
        if self.mode == NavigationMode::AdHocInterlude {
            return self.return_from_interlude();
        }
        if let Some(prev) = self.history.pop() {
            self.current = prev;
            return Ok(self.current);
        }
        if let Some(cue_idx) = self.current.cue_index {
            if cue_idx > 0 {
                self.current.cue_index = Some(cue_idx - 1);
                return Ok(self.current);
            }
        }
        if self.current.section_index > 0 {
            self.current.section_index -= 1;
            let sec =
                &self.setlist.songs[self.current.song_index].sections[self.current.section_index];
            self.current.cue_index = if sec.cues.is_empty() {
                None
            } else {
                Some(sec.cues.len() - 1)
            };
            return Ok(self.current);
        }
        if self.current.song_index > 0 {
            self.current.song_index -= 1;
            let song = &self.setlist.songs[self.current.song_index];
            self.current.section_index = song.sections.len() - 1;
            let sec = &song.sections[self.current.section_index];
            self.current.cue_index = if sec.cues.is_empty() {
                None
            } else {
                Some(sec.cues.len() - 1)
            };
            return Ok(self.current);
        }
        Err(SetlistProgramChangeError::AlreadyAtBoundary {
            direction: "起始"
        })
    }

    pub fn jump_to_song(
        &mut self,
        song_id: &str,
    ) -> Result<SetlistPosition, SetlistProgramChangeError> {
        let Some(song_index) = self.setlist.songs.iter().position(|s| s.id == song_id) else {
            return Err(SetlistProgramChangeError::SongNotFound {
                song_id: song_id.to_string(),
            });
        };
        let cue_index = if self.setlist.songs[song_index].sections[0].cues.is_empty() {
            None
        } else {
            Some(0)
        };
        self.leave_interlude_silently();
        self.history.push(self.current);
        self.current = SetlistPosition {
            song_index,
            section_index: 0,
            cue_index,
        };
        Ok(self.current)
    }

    pub fn jump_to_section(
        &mut self,
        song_id: &str,
        section_id: &str,
    ) -> Result<SetlistPosition, SetlistProgramChangeError> {
        let Some(song_index) = self.setlist.songs.iter().position(|s| s.id == song_id) else {
            return Err(SetlistProgramChangeError::SongNotFound {
                song_id: song_id.to_string(),
            });
        };
        let Some(section_index) = self.setlist.songs[song_index]
            .sections
            .iter()
            .position(|sec| sec.id == section_id)
        else {
            return Err(SetlistProgramChangeError::SectionNotFound {
                song_id: song_id.to_string(),
                section_id: section_id.to_string(),
            });
        };
        let cue_index = if self.setlist.songs[song_index].sections[section_index]
            .cues
            .is_empty()
        {
            None
        } else {
            Some(0)
        };
        self.leave_interlude_silently();
        self.history.push(self.current);
        self.current = SetlistPosition {
            song_index,
            section_index,
            cue_index,
        };
        Ok(self.current)
    }

    pub fn jump_to_cue(
        &mut self,
        song_id: &str,
        section_id: &str,
        cue_id: &str,
    ) -> Result<SetlistPosition, SetlistProgramChangeError> {
        let Some(song_index) = self.setlist.songs.iter().position(|s| s.id == song_id) else {
            return Err(SetlistProgramChangeError::SongNotFound {
                song_id: song_id.to_string(),
            });
        };
        let Some(section_index) = self.setlist.songs[song_index]
            .sections
            .iter()
            .position(|sec| sec.id == section_id)
        else {
            return Err(SetlistProgramChangeError::SectionNotFound {
                song_id: song_id.to_string(),
                section_id: section_id.to_string(),
            });
        };
        let Some(cue_index) = self.setlist.songs[song_index].sections[section_index]
            .cues
            .iter()
            .position(|cue| cue.id == cue_id)
        else {
            return Err(SetlistProgramChangeError::CueNotFound {
                song_id: song_id.to_string(),
                section_id: section_id.to_string(),
                cue_id: cue_id.to_string(),
            });
        };
        self.leave_interlude_silently();
        self.history.push(self.current);
        self.current = SetlistPosition {
            song_index,
            section_index,
            cue_index: Some(cue_index),
        };
        Ok(self.current)
    }

    pub fn start_interlude(
        &mut self,
        interlude_song: SongSpec,
    ) -> Result<(), SetlistProgramChangeError> {
        interlude_song.validate()?;
        if self.mode == NavigationMode::MainSetlist {
            self.interlude_return_position = Some(self.current);
        }
        let first_cue = if interlude_song.sections[0].cues.is_empty() {
            None
        } else {
            Some(0)
        };
        self.interlude_song = Some(interlude_song);
        self.interlude_section_index = 0;
        self.interlude_cue_index = first_cue;
        self.mode = NavigationMode::AdHocInterlude;
        Ok(())
    }

    pub fn return_from_interlude(&mut self) -> Result<SetlistPosition, SetlistProgramChangeError> {
        if self.mode != NavigationMode::AdHocInterlude {
            return Err(SetlistProgramChangeError::NotInInterlude);
        }
        let restored = match self.interlude_return_position {
            Some(pos) => pos,
            None => self.current,
        };
        self.leave_interlude_silently();
        self.current = restored;
        Ok(self.current)
    }

    fn leave_interlude_silently(&mut self) {
        self.mode = NavigationMode::MainSetlist;
        self.interlude_song = None;
        self.interlude_return_position = None;
        self.interlude_section_index = 0;
        self.interlude_cue_index = None;
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HardwarePortProfile {
    pub port_id: String,
    pub device_name: String,
    pub min_switch_interval_ms: u32,
    pub cc_to_pc_gap_ms: u32,
    pub send_cc0_msb: bool,
    pub send_cc32_lsb: bool,
    pub deduplicate_identical_patch: bool,
    pub debounce_policy: DebouncePolicy,
}

impl HardwarePortProfile {
    pub fn validate(&self) -> Result<(), SetlistProgramChangeError> {
        if self.port_id.trim().is_empty() {
            return Err(SetlistProgramChangeError::EmptyIdentifier { field: "port_id" });
        }
        if self.device_name.trim().is_empty() {
            return Err(SetlistProgramChangeError::EmptyIdentifier {
                field: "device_name",
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MidiWireMessage {
    ControlChange {
        channel: u8,
        controller: u8,
        value: u8,
    },
    ProgramChange {
        channel: u8,
        program: u8,
    },
}

impl MidiWireMessage {
    pub fn to_raw_bytes(self) -> Vec<u8> {
        match self {
            Self::ControlChange {
                channel,
                controller,
                value,
            } => {
                let status = 0xB0u8 | (channel.saturating_sub(1) & 0x0F);
                vec![status, controller & 0x7F, value & 0x7F]
            }
            Self::ProgramChange { channel, program } => {
                let status = 0xC0u8 | (channel.saturating_sub(1) & 0x0F);
                vec![status, program & 0x7F]
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MidiEventReason {
    BankSelectMsb,
    BankSelectLsb,
    ProgramChange,
    SpilloverSustainOff,
    SpilloverAllNotesOff,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScheduledMidiEvent {
    pub port_id: String,
    pub timestamp_ms: u64,
    pub sequence_order: u32,
    pub message: MidiWireMessage,
    pub reason: MidiEventReason,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActivePatchState {
    pub bank_msb: Option<u8>,
    pub bank_lsb: Option<u8>,
    pub program: u8,
    pub last_applied_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PatchDispatchOutcome {
    pub events: Vec<ScheduledMidiEvent>,
    pub applied_targets: usize,
    pub deduplicated_targets: usize,
    pub deferred_ports: BTreeSet<String>,
    pub effective_commit_ms: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MidiBankProgramRouter {
    ports: BTreeMap<String, HardwarePortProfile>,
    active_patches: BTreeMap<(String, u8), ActivePatchState>,
    last_port_switch_ms: BTreeMap<String, u64>,
}

impl MidiBankProgramRouter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_port(
        &mut self,
        profile: HardwarePortProfile,
    ) -> Result<(), SetlistProgramChangeError> {
        profile.validate()?;
        if self.ports.contains_key(&profile.port_id) {
            return Err(SetlistProgramChangeError::DuplicateIdentifier {
                kind: "外设端口",
                id: profile.port_id,
            });
        }
        self.ports.insert(profile.port_id.clone(), profile);
        Ok(())
    }

    pub fn port_profile(&self, port_id: &str) -> Option<&HardwarePortProfile> {
        self.ports.get(port_id)
    }

    pub fn active_patch(&self, port_id: &str, channel: u8) -> Option<ActivePatchState> {
        self.active_patches
            .get(&(port_id.to_string(), channel))
            .copied()
    }

    pub fn reset_port_cache(&mut self, port_id: &str) {
        self.active_patches.retain(|(p, _), _| p != port_id);
        self.last_port_switch_ms.remove(port_id);
    }

    pub fn plan_and_commit_patches(
        &mut self,
        targets: &[PatchTarget],
        requested_ms: u64,
    ) -> Result<PatchDispatchOutcome, SetlistProgramChangeError> {
        let mut grouped: BTreeMap<(String, u8), &PatchTarget> = BTreeMap::new();
        for target in targets {
            target.validate()?;
            if !self.ports.contains_key(&target.port_id) {
                return Err(SetlistProgramChangeError::PortNotRegistered {
                    port_id: target.port_id.clone(),
                });
            }
            grouped.insert((target.port_id.clone(), target.channel), target);
        }

        let mut events = Vec::new();
        let mut applied_targets = 0usize;
        let mut deduplicated_targets = 0usize;
        let mut deferred_ports = BTreeSet::new();
        let mut effective_commit_ms = requested_ms;
        let mut pending_patch_updates: BTreeMap<(String, u8), ActivePatchState> = BTreeMap::new();
        let mut pending_port_timestamps: BTreeMap<String, u64> = BTreeMap::new();

        for ((port_id, channel), target) in grouped {
            let Some(profile) = self.ports.get(&port_id) else {
                return Err(SetlistProgramChangeError::PortNotRegistered { port_id });
            };

            let effective_msb = if profile.send_cc0_msb {
                target.bank_msb
            } else {
                None
            };
            let effective_lsb = if profile.send_cc32_lsb {
                target.bank_lsb
            } else {
                None
            };

            if profile.deduplicate_identical_patch && !target.force_resend {
                if let Some(current_state) = self.active_patches.get(&(port_id.clone(), channel)) {
                    if current_state.bank_msb == effective_msb
                        && current_state.bank_lsb == effective_lsb
                        && current_state.program == target.program
                    {
                        deduplicated_targets += 1;
                        continue;
                    }
                }
            }

            let base_last_ms = pending_port_timestamps
                .get(&port_id)
                .copied()
                .or_else(|| self.last_port_switch_ms.get(&port_id).copied());

            let dispatch_ms = if let Some(prev_ms) = base_last_ms {
                let earliest_ms = prev_ms.saturating_add(u64::from(profile.min_switch_interval_ms));
                if requested_ms < earliest_ms {
                    match profile.debounce_policy {
                        DebouncePolicy::Reject => {
                            return Err(SetlistProgramChangeError::HardwareDebounceViolation {
                                port_id,
                                earliest_ms,
                                requested_ms,
                            });
                        }
                        DebouncePolicy::Defer => {
                            deferred_ports.insert(port_id.clone());
                            earliest_ms
                        }
                    }
                } else {
                    requested_ms
                }
            } else {
                requested_ms
            };

            let mut seq = 0u32;
            let mut cursor_ms = dispatch_ms;
            let gap = u64::from(profile.cc_to_pc_gap_ms);

            if let Some(msb) = effective_msb {
                events.push(ScheduledMidiEvent {
                    port_id: port_id.clone(),
                    timestamp_ms: cursor_ms,
                    sequence_order: seq,
                    message: MidiWireMessage::ControlChange {
                        channel,
                        controller: CC_BANK_SELECT_MSB,
                        value: msb,
                    },
                    reason: MidiEventReason::BankSelectMsb,
                });
                seq += 1;
                cursor_ms = cursor_ms.saturating_add(gap);
            }

            if let Some(lsb) = effective_lsb {
                events.push(ScheduledMidiEvent {
                    port_id: port_id.clone(),
                    timestamp_ms: cursor_ms,
                    sequence_order: seq,
                    message: MidiWireMessage::ControlChange {
                        channel,
                        controller: CC_BANK_SELECT_LSB,
                        value: lsb,
                    },
                    reason: MidiEventReason::BankSelectLsb,
                });
                seq += 1;
                cursor_ms = cursor_ms.saturating_add(gap);
            }

            events.push(ScheduledMidiEvent {
                port_id: port_id.clone(),
                timestamp_ms: cursor_ms,
                sequence_order: seq,
                message: MidiWireMessage::ProgramChange {
                    channel,
                    program: target.program,
                },
                reason: MidiEventReason::ProgramChange,
            });

            if cursor_ms > effective_commit_ms {
                effective_commit_ms = cursor_ms;
            }
            applied_targets += 1;

            pending_patch_updates.insert(
                (port_id.clone(), channel),
                ActivePatchState {
                    bank_msb: effective_msb,
                    bank_lsb: effective_lsb,
                    program: target.program,
                    last_applied_ms: cursor_ms,
                },
            );
            pending_port_timestamps.insert(port_id, cursor_ms);
        }

        for (key, state) in pending_patch_updates {
            self.active_patches.insert(key, state);
        }
        for (port_id, ts) in pending_port_timestamps {
            self.last_port_switch_ms.insert(port_id, ts);
        }

        events.sort_by(|a, b| {
            a.timestamp_ms
                .cmp(&b.timestamp_ms)
                .then_with(|| a.port_id.cmp(&b.port_id))
                .then_with(|| a.sequence_order.cmp(&b.sequence_order))
        });

        Ok(PatchDispatchOutcome {
            events,
            applied_targets,
            deduplicated_targets,
            deferred_ports,
            effective_commit_ms,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TransportClockPosition {
    pub bar: u32,
    pub beat: u32,
    pub tick_in_beat: u32,
    pub ppq: u32,
    pub now_ms: u64,
}

impl TransportClockPosition {
    pub fn validate(self, sig: TimeSignature) -> Result<(), SetlistProgramChangeError> {
        let beats_per_bar = sig.beats_per_bar();
        if self.bar == 0
            || self.beat == 0
            || self.beat > beats_per_bar
            || self.ppq == 0
            || self.tick_in_beat >= self.ppq
        {
            return Err(SetlistProgramChangeError::InvalidTransportPosition {
                bar: self.bar,
                beat: self.beat,
                tick_in_beat: self.tick_in_beat,
                ppq: self.ppq,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoundaryResolution {
    pub boundary: QuantizeBoundary,
    pub target_bar: u32,
    pub target_beat: u32,
    pub boundary_ms: u64,
    pub pre_arm_dispatch_ms: u64,
    pub pre_arm_clamped: bool,
}

pub fn resolve_quantize_boundary(
    clock: TransportClockPosition,
    section: &SectionSpec,
    tempo_bpm_milli: u32,
    time_signature: TimeSignature,
    boundary: QuantizeBoundary,
    pre_arm_lead_ms: u32,
) -> Result<BoundaryResolution, SetlistProgramChangeError> {
    validate_tempo_bpm_milli(tempo_bpm_milli)?;
    TimeSignature::new(time_signature.numerator, time_signature.denominator)?;
    clock.validate(time_signature)?;

    let beat_ms = time_signature.beat_duration_ms(tempo_bpm_milli)?;
    let beats_per_bar = time_signature.beats_per_bar();
    let elapsed_in_beat_ms =
        (u128::from(beat_ms) * u128::from(clock.tick_in_beat) / u128::from(clock.ppq)) as u64;
    let remaining_in_beat_ms = beat_ms.saturating_sub(elapsed_in_beat_ms);

    let (target_bar, target_beat, delta_ms) = match boundary {
        QuantizeBoundary::Immediate => (clock.bar, clock.beat, 0u64),
        QuantizeBoundary::NextBeat => {
            let (next_bar, next_beat) = if clock.beat < beats_per_bar {
                (clock.bar, clock.beat + 1)
            } else {
                (clock.bar.saturating_add(1), 1)
            };
            (next_bar, next_beat, remaining_in_beat_ms)
        }
        QuantizeBoundary::NextBar => {
            let remaining_whole_beats = u64::from(beats_per_bar.saturating_sub(clock.beat));
            let delta =
                remaining_in_beat_ms.saturating_add(remaining_whole_beats.saturating_mul(beat_ms));
            (clock.bar.saturating_add(1), 1, delta)
        }
        QuantizeBoundary::EndOfSection => {
            let section_end = section.end_bar_exclusive();
            if clock.bar >= section_end {
                (clock.bar, clock.beat, 0u64)
            } else {
                let remaining_whole_beats_in_bar =
                    u64::from(beats_per_bar.saturating_sub(clock.beat));
                let full_bars_after_current = u64::from(section_end.saturating_sub(clock.bar + 1));
                let total_whole_beats = remaining_whole_beats_in_bar.saturating_add(
                    full_bars_after_current.saturating_mul(u64::from(beats_per_bar)),
                );
                let delta =
                    remaining_in_beat_ms.saturating_add(total_whole_beats.saturating_mul(beat_ms));
                (section_end, 1, delta)
            }
        }
    };

    let boundary_ms = clock.now_ms.saturating_add(delta_ms);
    let raw_pre_arm = boundary_ms.saturating_sub(u64::from(pre_arm_lead_ms));
    let (pre_arm_dispatch_ms, pre_arm_clamped) = if raw_pre_arm < clock.now_ms {
        (clock.now_ms, true)
    } else {
        (raw_pre_arm, false)
    };

    Ok(BoundaryResolution {
        boundary,
        target_bar,
        target_beat,
        boundary_ms,
        pre_arm_dispatch_ms,
        pre_arm_clamped,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpilloverSlot {
    pub port_id: String,
    pub channel: u8,
    pub previous_bank_msb: Option<u8>,
    pub previous_bank_lsb: Option<u8>,
    pub previous_program: u8,
    pub started_ms: u64,
    pub deadline_ms: u64,
    pub sustain_held: bool,
    pub send_sustain_off: bool,
    pub send_all_notes_off: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpilloverReclaimReport {
    pub reclaimed_count: usize,
    pub remaining_active: usize,
    pub cleanup_events: Vec<ScheduledMidiEvent>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SpilloverGuard {
    slots: BTreeMap<(String, u8), SpilloverSlot>,
}

impl SpilloverGuard {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn active_slots(&self) -> &BTreeMap<(String, u8), SpilloverSlot> {
        &self.slots
    }

    pub fn register_spillover(
        &mut self,
        port_id: String,
        channel: u8,
        previous: ActivePatchState,
        started_ms: u64,
        policy: SpilloverPolicy,
        sustain_held: bool,
    ) {
        if !policy.enabled || policy.timeout_ms == 0 {
            return;
        }
        let deadline_ms = started_ms.saturating_add(u64::from(policy.timeout_ms));
        self.slots.insert(
            (port_id.clone(), channel),
            SpilloverSlot {
                port_id,
                channel,
                previous_bank_msb: previous.bank_msb,
                previous_bank_lsb: previous.bank_lsb,
                previous_program: previous.program,
                started_ms,
                deadline_ms,
                sustain_held,
                send_sustain_off: policy.send_sustain_off,
                send_all_notes_off: policy.send_all_notes_off,
            },
        );
    }

    pub fn reclaim_expired(&mut self, now_ms: u64) -> SpilloverReclaimReport {
        let expired_keys: Vec<(String, u8)> = self
            .slots
            .iter()
            .filter(|(_, slot)| now_ms >= slot.deadline_ms)
            .map(|(k, _)| k.clone())
            .collect();
        self.reclaim_keys(&expired_keys, now_ms)
    }

    pub fn force_reclaim_all(&mut self, now_ms: u64) -> SpilloverReclaimReport {
        let all_keys: Vec<(String, u8)> = self.slots.keys().cloned().collect();
        self.reclaim_keys(&all_keys, now_ms)
    }

    fn reclaim_keys(&mut self, keys: &[(String, u8)], now_ms: u64) -> SpilloverReclaimReport {
        let mut cleanup_events = Vec::new();
        let mut reclaimed_count = 0usize;
        for key in keys {
            if let Some(slot) = self.slots.remove(key) {
                reclaimed_count += 1;
                let mut seq = 1000u32;
                if slot.send_sustain_off && slot.sustain_held {
                    cleanup_events.push(ScheduledMidiEvent {
                        port_id: slot.port_id.clone(),
                        timestamp_ms: now_ms,
                        sequence_order: seq,
                        message: MidiWireMessage::ControlChange {
                            channel: slot.channel,
                            controller: CC_SUSTAIN_PEDAL,
                            value: 0,
                        },
                        reason: MidiEventReason::SpilloverSustainOff,
                    });
                    seq += 1;
                }
                if slot.send_all_notes_off {
                    cleanup_events.push(ScheduledMidiEvent {
                        port_id: slot.port_id,
                        timestamp_ms: now_ms,
                        sequence_order: seq,
                        message: MidiWireMessage::ControlChange {
                            channel: slot.channel,
                            controller: CC_ALL_NOTES_OFF,
                            value: 0,
                        },
                        reason: MidiEventReason::SpilloverAllNotesOff,
                    });
                }
            }
        }
        cleanup_events.sort_by(|a, b| {
            a.timestamp_ms
                .cmp(&b.timestamp_ms)
                .then_with(|| a.port_id.cmp(&b.port_id))
                .then_with(|| a.sequence_order.cmp(&b.sequence_order))
        });
        SpilloverReclaimReport {
            reclaimed_count,
            remaining_active: self.slots.len(),
            cleanup_events,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingTransition {
    pub transition_id: u64,
    pub target_song_id: String,
    pub target_section_id: String,
    pub target_cue_id: String,
    pub resolution: BoundaryResolution,
    pub deduplicated_targets: usize,
    pub deferred_ports: BTreeSet<String>,
    pub spillover_policy: SpilloverPolicy,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveSetlistEngine {
    navigator: SetlistNavigator,
    router: MidiBankProgramRouter,
    spillover: SpilloverGuard,
    pending_transition: Option<PendingTransition>,
    next_transition_id: u64,
    scheduled_queue: Vec<(u64, ScheduledMidiEvent)>,
}

impl LiveSetlistEngine {
    pub fn new(
        setlist: SetlistSpec,
        ports: Vec<HardwarePortProfile>,
    ) -> Result<Self, SetlistProgramChangeError> {
        let navigator = SetlistNavigator::new(setlist)?;
        let mut router = MidiBankProgramRouter::new();
        for port in ports {
            router.register_port(port)?;
        }
        Ok(Self {
            navigator,
            router,
            spillover: SpilloverGuard::new(),
            pending_transition: None,
            next_transition_id: 1,
            scheduled_queue: Vec::new(),
        })
    }

    pub fn navigator(&self) -> &SetlistNavigator {
        &self.navigator
    }

    pub fn navigator_mut(&mut self) -> &mut SetlistNavigator {
        &mut self.navigator
    }

    pub fn router(&self) -> &MidiBankProgramRouter {
        &self.router
    }

    pub fn spillover(&self) -> &SpilloverGuard {
        &self.spillover
    }

    pub fn pending_transition(&self) -> Option<&PendingTransition> {
        self.pending_transition.as_ref()
    }

    pub fn arm_cue_transition(
        &mut self,
        song_id: &str,
        section_id: &str,
        cue_id: &str,
        clock: TransportClockPosition,
        sustain_held_channels: &BTreeSet<(String, u8)>,
    ) -> Result<PendingTransition, SetlistProgramChangeError> {
        let current_song = self.navigator.current_song().clone();
        let current_section_idx = if self.navigator.mode() == NavigationMode::AdHocInterlude {
            0
        } else {
            self.navigator.current_position().section_index
        };
        let current_section = self.navigator.current_section().clone();
        let tempo = current_song.effective_tempo_bpm_milli(current_section_idx);
        let sig = current_song.effective_time_signature(current_section_idx);

        let target_cue = self.find_cue(song_id, section_id, cue_id)?.clone();
        let resolution = resolve_quantize_boundary(
            clock,
            &current_section,
            tempo,
            sig,
            target_cue.boundary,
            target_cue.pre_arm_lead_ms,
        )?;

        let mut previous_states: BTreeMap<(String, u8), ActivePatchState> = BTreeMap::new();
        for patch in &target_cue.patches {
            if let Some(prev) = self.router.active_patch(&patch.port_id, patch.channel) {
                previous_states.insert((patch.port_id.clone(), patch.channel), prev);
            }
        }

        let outcome = self
            .router
            .plan_and_commit_patches(&target_cue.patches, resolution.pre_arm_dispatch_ms)?;

        if target_cue.spillover.enabled && target_cue.spillover.timeout_ms > 0 {
            for ((port_id, channel), prev_state) in previous_states {
                let held = sustain_held_channels.contains(&(port_id.clone(), channel));
                self.spillover.register_spillover(
                    port_id,
                    channel,
                    prev_state,
                    resolution.boundary_ms,
                    target_cue.spillover,
                    held,
                );
            }
        }

        let transition_id = self.next_transition_id;
        self.next_transition_id = self.next_transition_id.saturating_add(1);

        for ev in outcome.events {
            self.scheduled_queue.push((transition_id, ev));
        }

        let pending = PendingTransition {
            transition_id,
            target_song_id: song_id.to_string(),
            target_section_id: section_id.to_string(),
            target_cue_id: cue_id.to_string(),
            resolution,
            deduplicated_targets: outcome.deduplicated_targets,
            deferred_ports: outcome.deferred_ports,
            spillover_policy: target_cue.spillover,
        };
        self.pending_transition = Some(pending.clone());
        Ok(pending)
    }

    pub fn cancel_pending_transition(&mut self) -> Result<u64, SetlistProgramChangeError> {
        let Some(pending) = self.pending_transition.take() else {
            return Err(SetlistProgramChangeError::NoPendingTransition);
        };
        self.scheduled_queue
            .retain(|(tid, _)| *tid != pending.transition_id);
        Ok(pending.transition_id)
    }

    pub fn poll_events(&mut self, now_ms: u64) -> Vec<ScheduledMidiEvent> {
        let mut due = Vec::new();
        let mut remaining = Vec::new();
        for (tid, ev) in self.scheduled_queue.drain(..) {
            if ev.timestamp_ms <= now_ms {
                due.push(ev);
            } else {
                remaining.push((tid, ev));
            }
        }
        self.scheduled_queue = remaining;

        if let Some(pending) = &self.pending_transition {
            if now_ms >= pending.resolution.boundary_ms {
                let song_id = pending.target_song_id.clone();
                let section_id = pending.target_section_id.clone();
                let cue_id = pending.target_cue_id.clone();
                let _ = self.navigator.jump_to_cue(&song_id, &section_id, &cue_id);
                self.pending_transition = None;
            }
        }

        let reclaim = self.spillover.reclaim_expired(now_ms);
        due.extend(reclaim.cleanup_events);

        due.sort_by(|a, b| {
            a.timestamp_ms
                .cmp(&b.timestamp_ms)
                .then_with(|| a.port_id.cmp(&b.port_id))
                .then_with(|| a.sequence_order.cmp(&b.sequence_order))
        });
        due
    }

    fn find_cue(
        &self,
        song_id: &str,
        section_id: &str,
        cue_id: &str,
    ) -> Result<&CueSpec, SetlistProgramChangeError> {
        let Some(song) = self
            .navigator
            .setlist()
            .songs
            .iter()
            .find(|s| s.id == song_id)
        else {
            return Err(SetlistProgramChangeError::SongNotFound {
                song_id: song_id.to_string(),
            });
        };
        let Some(section) = song.sections.iter().find(|sec| sec.id == section_id) else {
            return Err(SetlistProgramChangeError::SectionNotFound {
                song_id: song_id.to_string(),
                section_id: section_id.to_string(),
            });
        };
        let Some(cue) = section.cues.iter().find(|c| c.id == cue_id) else {
            return Err(SetlistProgramChangeError::CueNotFound {
                song_id: song_id.to_string(),
                section_id: section_id.to_string(),
                cue_id: cue_id.to_string(),
            });
        };
        Ok(cue)
    }
}
