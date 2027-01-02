use core::cmp::Ordering;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const DEFAULT_PPQ: u32 = 960;
const DEFAULT_SAMPLE_RATE: u32 = 48_000;
const DEFAULT_CROSSFADE_MS: f64 = 12.0;
const MIN_CROSSFADE_MS: f64 = 1.0;
const MAX_CROSSFADE_MS: f64 = 250.0;
const MAX_SECTIONS: usize = 512;
const MAX_CHAIN_ENTRIES: usize = 1024;
const MAX_EXPANSION_STEPS: usize = 4096;
const MAX_UNDO_DEPTH: usize = 256;
const MAX_REPEAT_COUNT: u32 = 128;
const MIDI_CC_SUSTAIN: u8 = 64;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SectionId(pub u64);
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ChainId(pub u64);
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ChainEntryId(pub u64);
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TrackId(pub u64);
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ClipId(pub u64);
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct NoteId(pub u64);
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct AutomationLaneId(pub u64);
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct AutomationPointId(pub u64);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArrangerSpecError {
    InvalidPpq(u32),
    InvalidSampleRate(u32),
    InvalidSectionRange(SectionId, u64, u64),
    SectionOutOfBounds(SectionId, u64, u64),
    SectionOverlap(SectionId, SectionId, u64),
    SectionNotFound(SectionId),
    SectionLocked(SectionId),
    DuplicateSectionId(SectionId),
    ChainNotFound(ChainId),
    DuplicateChainId(ChainId),
    ChainEntryNotFound(ChainEntryId),
    InvalidRepeatCount(ChainEntryId, u32),
    JumpTargetOutOfRange(ChainEntryId, usize, usize),
    JumpTargetSectionMissing(ChainEntryId, SectionId),
    ExpansionStepLimitExceeded(ChainId, usize),
    InvalidGridDivision(u64),
    SplitTickOutOfRange(SectionId, u64),
    MergeNotAdjacent(SectionId, SectionId),
    InvalidTimeSignature(u8, u8),
    InvalidTempoBpm,
    EmptyTimeMap,
    InvalidCrossfadeDuration,
    TickOverflow,
    EmptyChain(ChainId),
    NothingToUndo,
    NothingToRedo,
    IndexOutOfRange(usize, usize),
    NonDestructiveInvariantViolated,
    InvalidSplitSectionName,
}

impl fmt::Display for ArrangerSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq(v) => write!(f, "刻度数无效：{v}"),
            Self::InvalidSampleRate(v) => write!(f, "采样率无效：{v}"),
            Self::InvalidSectionRange(id, s, e) => write!(f, "乐段 {} 范围无效：{s}..{e}", id.0),
            Self::SectionOutOfBounds(id, e, t) => write!(f, "乐段 {} 结束 {e} 超总长 {t}", id.0),
            Self::SectionOverlap(l, r, o) => write!(f, "乐段 {} 与 {} 重叠 {o} 刻度", l.0, r.0),
            Self::SectionNotFound(id) => write!(f, "找不到乐段编号：{}", id.0),
            Self::SectionLocked(id) => write!(f, "乐段 {} 已锁定", id.0),
            Self::DuplicateSectionId(id) => write!(f, "乐段编号重复：{}", id.0),
            Self::ChainNotFound(id) => write!(f, "找不到编曲链：{}", id.0),
            Self::DuplicateChainId(id) => write!(f, "编曲链编号重复：{}", id.0),
            Self::ChainEntryNotFound(id) => write!(f, "找不到编曲链条目：{}", id.0),
            Self::InvalidRepeatCount(id, c) => write!(f, "条目 {} 循环次数 {c} 无效", id.0),
            Self::JumpTargetOutOfRange(id, i, n) => write!(f, "条目 {} 跳转 {i} 越界 {n}", id.0),
            Self::JumpTargetSectionMissing(id, s) => write!(f, "条目 {} 缺目标乐段 {}", id.0, s.0),
            Self::ExpansionStepLimitExceeded(id, l) => write!(f, "编曲链 {} 展开超限 {l}", id.0),
            Self::InvalidGridDivision(v) => write!(f, "网格步长无效：{v}"),
            Self::SplitTickOutOfRange(id, t) => write!(f, "乐段 {} 切分点 {t} 越界", id.0),
            Self::MergeNotAdjacent(l, r) => write!(f, "乐段 {} 与 {} 未相邻", l.0, r.0),
            Self::InvalidTimeSignature(n, d) => write!(f, "拍号无效：{n}/{d}"),
            Self::InvalidTempoBpm => write!(f, "速度须在 20 至 400 BPM"),
            Self::EmptyTimeMap => write!(f, "拍号或速度表为空"),
            Self::InvalidCrossfadeDuration => write!(f, "交叉淡化时长越界"),
            Self::TickOverflow => write!(f, "刻度计算溢出"),
            Self::EmptyChain(id) => write!(f, "编曲链 {} 为空", id.0),
            Self::NothingToUndo => write!(f, "撤销栈已空"),
            Self::NothingToRedo => write!(f, "重做栈已空"),
            Self::IndexOutOfRange(i, n) => write!(f, "下标 {i} 越界 {n}"),
            Self::NonDestructiveInvariantViolated => write!(f, "非破坏性摘要校验失败"),
            Self::InvalidSplitSectionName => write!(f, "切分名称为空白"),
        }
    }
}

impl core::error::Error for ArrangerSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SectionRole {
    Intro,
    Verse,
    PreChorus,
    Chorus,
    Bridge,
    Outro,
    Custom,
}

impl SectionRole {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Intro => "前奏",
            Self::Verse => "主歌",
            Self::PreChorus => "导歌",
            Self::Chorus => "副歌",
            Self::Bridge => "桥段",
            Self::Outro => "尾奏",
            Self::Custom => "自定义段落",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoundaryAlignMode {
    Bar,
    Beat,
    GridTicks(u64),
    FreeTick,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlapResolution {
    Reject,
    TrimOutgoing,
    ShiftFollowing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JumpRule {
    Next,
    JumpToIndex(usize),
    JumpToSection(SectionId),
    Stop,
    LoopToIndex { target_index: usize, max_loops: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CrossfadeCurveKind {
    #[default]
    EqualPower,
    Linear,
    SCurve,
}

impl CrossfadeCurveKind {
    pub fn gain_pair(self, progress: f64) -> (f64, f64) {
        let t = progress.clamp(0.0, 1.0);
        match self {
            Self::EqualPower => {
                let a = t * core::f64::consts::FRAC_PI_2;
                (a.cos(), a.sin())
            }
            Self::Linear => (1.0 - t, t),
            Self::SCurve => {
                let s = t * t * (3.0 - 2.0 * t);
                (1.0 - s, s)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AudioBoundaryMode {
    #[default]
    SplitWithOverlapFade,
    CarryTailIntoNext,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MidiBoundaryMode {
    #[default]
    SplitAndRetrigger,
    DropOverflow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AutomationCurveKind {
    #[default]
    Linear,
    Step,
    SmoothStep,
}

impl AutomationCurveKind {
    pub fn interpolate(self, start: f64, end: f64, progress: f64) -> f64 {
        let t = progress.clamp(0.0, 1.0);
        match self {
            Self::Linear => start + (end - start) * t,
            Self::Step => {
                if t < 1.0 {
                    start
                } else {
                    end
                }
            }
            Self::SmoothStep => start + (end - start) * (t * t * (3.0 - 2.0 * t)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiSeamActionKind {
    RetriggerSplit,
    TruncatedAtEnd,
    DroppedOverflow,
    SustainPedalReleased,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignatureEvent {
    pub tick: u64,
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignatureEvent {
    pub fn validate(self) -> Result<(), ArrangerSpecError> {
        if self.numerator == 0 || !matches!(self.denominator, 1 | 2 | 4 | 8 | 16 | 32) {
            return Err(ArrangerSpecError::InvalidTimeSignature(
                self.numerator,
                self.denominator,
            ));
        }
        Ok(())
    }
    pub fn ticks_per_beat(self, ppq: u32) -> Result<u64, ArrangerSpecError> {
        let num = u64::from(ppq)
            .checked_mul(4)
            .ok_or(ArrangerSpecError::TickOverflow)?;
        Ok((num / u64::from(self.denominator)).max(1))
    }
    pub fn ticks_per_bar(self, ppq: u32) -> Result<u64, ArrangerSpecError> {
        self.ticks_per_beat(ppq)?
            .checked_mul(u64::from(self.numerator))
            .ok_or(ArrangerSpecError::TickOverflow)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempoEvent {
    pub tick: u64,
    pub bpm: f64,
}

impl TempoEvent {
    pub fn validate(self) -> Result<(), ArrangerSpecError> {
        if !self.bpm.is_finite() || !(20.0..=400.0).contains(&self.bpm) {
            return Err(ArrangerSpecError::InvalidTempoBpm);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeterPosition {
    pub bar: u64,
    pub beat: u32,
    pub tick_in_beat: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimeMap {
    pub ppq: u32,
    pub sample_rate: u32,
    pub time_signatures: Vec<TimeSignatureEvent>,
    pub tempos: Vec<TempoEvent>,
}

impl TimeMap {
    pub fn new_uniform(
        ppq: u32,
        sample_rate: u32,
        num: u8,
        den: u8,
        bpm: f64,
    ) -> Result<Self, ArrangerSpecError> {
        let map = Self {
            ppq,
            sample_rate,
            time_signatures: vec![TimeSignatureEvent {
                tick: 0,
                numerator: num,
                denominator: den,
            }],
            tempos: vec![TempoEvent { tick: 0, bpm }],
        };
        map.validate()?;
        Ok(map)
    }
    pub fn validate(&self) -> Result<(), ArrangerSpecError> {
        if self.ppq == 0 {
            return Err(ArrangerSpecError::InvalidPpq(self.ppq));
        }
        if self.sample_rate == 0 {
            return Err(ArrangerSpecError::InvalidSampleRate(self.sample_rate));
        }
        if self.time_signatures.is_empty() || self.tempos.is_empty() {
            return Err(ArrangerSpecError::EmptyTimeMap);
        }
        for s in &self.time_signatures {
            s.validate()?;
        }
        for t in &self.tempos {
            t.validate()?;
        }
        Ok(())
    }
    pub fn normalized(&self) -> Result<Self, ArrangerSpecError> {
        self.validate()?;
        let sigs: BTreeMap<_, _> = self.time_signatures.iter().map(|s| (s.tick, *s)).collect();
        let tmps: BTreeMap<_, _> = self.tempos.iter().map(|t| (t.tick, *t)).collect();
        Ok(Self {
            ppq: self.ppq,
            sample_rate: self.sample_rate,
            time_signatures: sigs.into_values().collect(),
            tempos: tmps.into_values().collect(),
        })
    }
    pub fn active_signature_at(&self, tick: u64) -> Result<TimeSignatureEvent, ArrangerSpecError> {
        self.time_signatures
            .iter()
            .rev()
            .find(|s| s.tick <= tick)
            .or_else(|| self.time_signatures.first())
            .copied()
            .ok_or(ArrangerSpecError::EmptyTimeMap)
    }
    pub fn active_tempo_at(&self, tick: u64) -> Result<TempoEvent, ArrangerSpecError> {
        self.tempos
            .iter()
            .rev()
            .find(|t| t.tick <= tick)
            .or_else(|| self.tempos.first())
            .copied()
            .ok_or(ArrangerSpecError::EmptyTimeMap)
    }
    pub fn tick_to_meter_position(&self, tick: u64) -> Result<MeterPosition, ArrangerSpecError> {
        let norm = self.normalized()?;
        let (mut cur_tick, mut cur_bar) = (0u64, 1u64);
        for i in 0..norm.time_signatures.len() {
            let sig = norm.time_signatures[i];
            let seg_end = norm.time_signatures.get(i + 1).map_or(u64::MAX, |n| n.tick);
            let bar_t = sig.ticks_per_bar(norm.ppq)?;
            if tick < seg_end {
                let off = tick.saturating_sub(cur_tick);
                let beat_t = sig.ticks_per_beat(norm.ppq)?;
                let rem = off % bar_t;
                return Ok(MeterPosition {
                    bar: cur_bar + off / bar_t,
                    beat: (rem / beat_t) as u32 + 1,
                    tick_in_beat: rem % beat_t,
                });
            }
            cur_bar += seg_end.saturating_sub(cur_tick).div_ceil(bar_t);
            cur_tick = seg_end;
        }
        Ok(MeterPosition {
            bar: cur_bar,
            beat: 1,
            tick_in_beat: 0,
        })
    }
    pub fn tick_to_seconds(&self, tick: u64) -> Result<f64, ArrangerSpecError> {
        let norm = self.normalized()?;
        let (mut sec, mut cur) = (0.0, 0u64);
        for i in 0..norm.tempos.len() {
            let t = norm.tempos[i];
            let end = norm.tempos.get(i + 1).map_or(tick, |n| n.tick.min(tick));
            if end > cur {
                sec += ((end - cur) as f64 / f64::from(norm.ppq)) * (60.0 / t.bpm);
                cur = end;
            }
            if cur >= tick {
                break;
            }
        }
        Ok(sec)
    }
    pub fn tick_to_frames(&self, tick: u64) -> Result<u64, ArrangerSpecError> {
        let f = (self.tick_to_seconds(tick)? * f64::from(self.sample_rate)).round();
        if !f.is_finite() || f < 0.0 || f > u64::MAX as f64 {
            return Err(ArrangerSpecError::TickOverflow);
        }
        Ok(f as u64)
    }
    pub fn ms_to_frames(&self, ms: f64) -> Result<u64, ArrangerSpecError> {
        if !ms.is_finite() || ms < 0.0 {
            return Err(ArrangerSpecError::InvalidCrossfadeDuration);
        }
        Ok(((ms / 1000.0) * f64::from(self.sample_rate)).round() as u64)
    }
    pub fn ms_to_ticks_at(&self, tick: u64, ms: f64) -> Result<u64, ArrangerSpecError> {
        if !ms.is_finite() || ms < 0.0 {
            return Err(ArrangerSpecError::InvalidCrossfadeDuration);
        }
        let bpm = self.active_tempo_at(tick)?.bpm;
        Ok(((ms / 1000.0) * (bpm / 60.0) * f64::from(self.ppq)).round() as u64)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArrangerSection {
    pub id: SectionId,
    pub name: String,
    pub role: SectionRole,
    pub start_tick: u64,
    pub end_tick: u64,
    pub locked: bool,
    pub tail_budget_ticks: u64,
}

impl ArrangerSection {
    pub fn new(
        id: SectionId,
        name: String,
        role: SectionRole,
        start_tick: u64,
        end_tick: u64,
    ) -> Result<Self, ArrangerSpecError> {
        if start_tick >= end_tick {
            return Err(ArrangerSpecError::InvalidSectionRange(
                id, start_tick, end_tick,
            ));
        }
        Ok(Self {
            id,
            name,
            role,
            start_tick,
            end_tick,
            locked: false,
            tail_budget_ticks: 0,
        })
    }
    pub fn length_ticks(&self) -> u64 {
        self.end_tick.saturating_sub(self.start_tick)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChainEntry {
    pub entry_id: ChainEntryId,
    pub section_id: SectionId,
    pub repeat_count: u32,
    pub muted: bool,
    pub jump_rule: JumpRule,
}

impl ChainEntry {
    pub fn new(entry_id: ChainEntryId, section_id: SectionId, repeat_count: u32) -> Self {
        Self {
            entry_id,
            section_id,
            repeat_count,
            muted: false,
            jump_rule: JumpRule::Next,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArrangerChain {
    pub chain_id: ChainId,
    pub name: String,
    pub entries: Vec<ChainEntry>,
    pub max_expansion_steps: usize,
}

impl ArrangerChain {
    pub fn new(chain_id: ChainId, name: String, entries: Vec<ChainEntry>) -> Self {
        Self {
            chain_id,
            name,
            entries,
            max_expansion_steps: MAX_EXPANSION_STEPS,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SourceAudioClip {
    pub clip_id: ClipId,
    pub track_id: TrackId,
    pub start_tick: u64,
    pub end_tick: u64,
    pub muted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceMidiNote {
    pub track_id: TrackId,
    pub channel: u8,
    pub start_tick: u64,
    pub end_tick: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceMidiCcEvent {
    pub track_id: TrackId,
    pub channel: u8,
    pub controller: u8,
    pub value: u8,
    pub tick: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutomationPoint {
    pub point_id: AutomationPointId,
    pub tick: u64,
    pub value: f64,
    pub curve: AutomationCurveKind,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationLane {
    pub lane_id: AutomationLaneId,
    pub track_id: TrackId,
    pub min_value: f64,
    pub max_value: f64,
    pub default_value: f64,
    pub points: Vec<AutomationPoint>,
}

impl AutomationLane {
    pub fn value_at_tick(&self, tick: u64) -> f64 {
        if self.points.is_empty() {
            return self.default_value.clamp(self.min_value, self.max_value);
        }
        let mut sorted = self.points.clone();
        sorted.sort_by_key(|p| (p.tick, p.point_id));
        if tick <= sorted[0].tick {
            return sorted[0].value.clamp(self.min_value, self.max_value);
        }
        for pair in sorted.windows(2) {
            let (l, r) = (pair[0], pair[1]);
            if tick >= l.tick && tick <= r.tick {
                let span = r.tick.saturating_sub(l.tick);
                if span == 0 {
                    return r.value.clamp(self.min_value, self.max_value);
                }
                return l
                    .curve
                    .interpolate(
                        l.value,
                        r.value,
                        tick.saturating_sub(l.tick) as f64 / span as f64,
                    )
                    .clamp(self.min_value, self.max_value);
            }
        }
        sorted
            .last()
            .map_or(self.default_value, |p| p.value)
            .clamp(self.min_value, self.max_value)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SourceTimelineSnapshot {
    pub total_ticks: u64,
    pub time_map: TimeMap,
    pub sections: BTreeMap<SectionId, ArrangerSection>,
    pub chains: BTreeMap<ChainId, ArrangerChain>,
    pub audio_clips: Vec<SourceAudioClip>,
    pub midi_notes: Vec<SourceMidiNote>,
    pub midi_cc_events: Vec<SourceMidiCcEvent>,
    pub automation_lanes: Vec<AutomationLane>,
    pub muted_tracks: BTreeSet<TrackId>,
}

impl SourceTimelineSnapshot {
    pub fn empty() -> Result<Self, ArrangerSpecError> {
        Ok(Self {
            total_ticks: u64::from(DEFAULT_PPQ) * 64,
            time_map: TimeMap::new_uniform(DEFAULT_PPQ, DEFAULT_SAMPLE_RATE, 4, 4, 120.0)?,
            sections: BTreeMap::new(),
            chains: BTreeMap::new(),
            audio_clips: Vec::new(),
            midi_notes: Vec::new(),
            midi_cc_events: Vec::new(),
            automation_lanes: Vec::new(),
            muted_tracks: BTreeSet::new(),
        })
    }
    pub fn add_section(&mut self, s: ArrangerSection) -> Result<(), ArrangerSpecError> {
        if self.sections.contains_key(&s.id) {
            return Err(ArrangerSpecError::DuplicateSectionId(s.id));
        }
        if s.end_tick > self.total_ticks {
            return Err(ArrangerSpecError::SectionOutOfBounds(
                s.id,
                s.end_tick,
                self.total_ticks,
            ));
        }
        self.sections.insert(s.id, s);
        Ok(())
    }
    pub fn add_chain(&mut self, c: ArrangerChain) -> Result<(), ArrangerSpecError> {
        if self.chains.contains_key(&c.chain_id) {
            return Err(ArrangerSpecError::DuplicateChainId(c.chain_id));
        }
        self.chains.insert(c.chain_id, c);
        Ok(())
    }
    pub fn digest_fnv1a64(&self) -> u64 {
        let mut h = Fnv1a64(FNV1A_OFFSET_BASIS);
        h.u64(self.total_ticks);
        for s in self.sections.values() {
            h.u64(s.id.0);
            h.u64(s.start_tick);
            h.u64(s.end_tick);
        }
        for c in self.chains.values() {
            h.u64(c.chain_id.0);
            for e in &c.entries {
                h.u64(e.entry_id.0);
                h.u64(e.section_id.0);
                h.u32(e.repeat_count);
            }
        }
        for clip in &self.audio_clips {
            h.u64(clip.clip_id.0);
            h.u64(clip.start_tick);
            h.u64(clip.end_tick);
        }
        for n in &self.midi_notes {
            h.u64(n.start_tick);
            h.u64(n.end_tick);
        }
        h.0
    }
}

struct Fnv1a64(u64);
impl Fnv1a64 {
    fn bytes(&mut self, bs: &[u8]) {
        for b in bs {
            self.0 = (self.0 ^ u64::from(*b)).wrapping_mul(FNV1A_PRIME);
        }
    }
    fn u8(&mut self, v: u8) {
        self.bytes(&[v]);
    }
    fn u32(&mut self, v: u32) {
        self.bytes(&v.to_le_bytes());
    }
    fn u64(&mut self, v: u64) {
        self.bytes(&v.to_le_bytes());
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionOverlapReport {
    pub left_id: SectionId,
    pub right_id: SectionId,
    pub overlap_ticks: u64,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionGapReport {
    pub left_id: SectionId,
    pub right_id: SectionId,
    pub gap_ticks: u64,
}

pub fn align_tick_to_mode(
    time_map: &TimeMap,
    tick: u64,
    mode: BoundaryAlignMode,
) -> Result<u64, ArrangerSpecError> {
    let norm = time_map.normalized()?;
    let sig = norm.active_signature_at(tick)?;
    let step = match mode {
        BoundaryAlignMode::Bar => sig.ticks_per_bar(norm.ppq)?,
        BoundaryAlignMode::Beat => sig.ticks_per_beat(norm.ppq)?,
        BoundaryAlignMode::GridTicks(div) if div > 0 => div,
        BoundaryAlignMode::GridTicks(div) => {
            return Err(ArrangerSpecError::InvalidGridDivision(div));
        }
        BoundaryAlignMode::FreeTick => return Ok(tick),
    };
    let off = tick.saturating_sub(sig.tick);
    let rem = off % step;
    let rounded = if rem >= step / 2 {
        off.saturating_add(step - rem)
    } else {
        off.saturating_sub(rem)
    };
    sig.tick
        .checked_add(rounded)
        .ok_or(ArrangerSpecError::TickOverflow)
}

pub fn ordered_sections(sections: &BTreeMap<SectionId, ArrangerSection>) -> Vec<ArrangerSection> {
    let mut list: Vec<_> = sections.values().cloned().collect();
    list.sort_by_key(|s| (s.start_tick, s.end_tick, s.id));
    list
}

pub fn detect_section_overlaps(
    sections: &BTreeMap<SectionId, ArrangerSection>,
) -> Vec<SectionOverlapReport> {
    ordered_sections(sections)
        .windows(2)
        .filter_map(|p| {
            (p[0].end_tick > p[1].start_tick).then(|| SectionOverlapReport {
                left_id: p[0].id,
                right_id: p[1].id,
                overlap_ticks: p[0]
                    .end_tick
                    .min(p[1].end_tick)
                    .saturating_sub(p[1].start_tick),
            })
        })
        .collect()
}

pub fn detect_section_gaps(
    sections: &BTreeMap<SectionId, ArrangerSection>,
) -> Vec<SectionGapReport> {
    ordered_sections(sections)
        .windows(2)
        .filter_map(|p| {
            (p[1].start_tick > p[0].end_tick).then(|| SectionGapReport {
                left_id: p[0].id,
                right_id: p[1].id,
                gap_ticks: p[1].start_tick.saturating_sub(p[0].end_tick),
            })
        })
        .collect()
}

pub fn align_section_boundaries(
    sections: &mut BTreeMap<SectionId, ArrangerSection>,
    time_map: &TimeMap,
    mode: BoundaryAlignMode,
    overlap_policy: OverlapResolution,
) -> Result<usize, ArrangerSpecError> {
    let mut ordered = ordered_sections(sections);
    let mut adjusted = 0usize;
    for sec in &mut ordered {
        if sec.locked {
            continue;
        }
        let s = align_tick_to_mode(time_map, sec.start_tick, mode)?;
        let mut e = align_tick_to_mode(time_map, sec.end_tick, mode)?;
        if e <= s {
            e = s
                .checked_add(
                    time_map
                        .active_signature_at(s)?
                        .ticks_per_bar(time_map.ppq)?,
                )
                .ok_or(ArrangerSpecError::TickOverflow)?;
        }
        if s != sec.start_tick || e != sec.end_tick {
            sec.start_tick = s;
            sec.end_tick = e;
            adjusted += 1;
        }
    }
    for i in 1..ordered.len() {
        let (pe, cs) = (ordered[i - 1].end_tick, ordered[i].start_tick);
        if pe > cs {
            let ov = pe - cs;
            match overlap_policy {
                OverlapResolution::Reject => {
                    return Err(ArrangerSpecError::SectionOverlap(
                        ordered[i - 1].id,
                        ordered[i].id,
                        ov,
                    ));
                }
                OverlapResolution::TrimOutgoing => {
                    if ordered[i - 1].locked {
                        return Err(ArrangerSpecError::SectionLocked(ordered[i - 1].id));
                    }
                    ordered[i - 1].end_tick = cs;
                    adjusted += 1;
                }
                OverlapResolution::ShiftFollowing => {
                    for f in ordered.iter_mut().skip(i) {
                        if f.locked {
                            return Err(ArrangerSpecError::SectionLocked(f.id));
                        }
                        f.start_tick = f.start_tick.saturating_add(ov);
                        f.end_tick = f.end_tick.saturating_add(ov);
                        adjusted += 1;
                    }
                }
            }
        }
    }
    sections.clear();
    for sec in ordered {
        sections.insert(sec.id, sec);
    }
    Ok(adjusted)
}

pub fn split_section_at_tick(
    sections: &mut BTreeMap<SectionId, ArrangerSection>,
    section_id: SectionId,
    right_id: SectionId,
    right_name: String,
    split_tick: u64,
) -> Result<(ArrangerSection, ArrangerSection), ArrangerSpecError> {
    if right_name.trim().is_empty() {
        return Err(ArrangerSpecError::InvalidSplitSectionName);
    }
    if sections.contains_key(&right_id) || sections.len() >= MAX_SECTIONS {
        return Err(ArrangerSpecError::DuplicateSectionId(right_id));
    }
    let src = sections
        .get(&section_id)
        .cloned()
        .ok_or(ArrangerSpecError::SectionNotFound(section_id))?;
    if src.locked {
        return Err(ArrangerSpecError::SectionLocked(section_id));
    }
    if split_tick <= src.start_tick || split_tick >= src.end_tick {
        return Err(ArrangerSpecError::SplitTickOutOfRange(
            section_id, split_tick,
        ));
    }
    let mut left = src.clone();
    left.end_tick = split_tick;
    let right = ArrangerSection {
        id: right_id,
        name: right_name,
        role: src.role,
        start_tick: split_tick,
        end_tick: src.end_tick,
        locked: false,
        tail_budget_ticks: src.tail_budget_ticks,
    };
    sections.insert(left.id, left.clone());
    sections.insert(right.id, right.clone());
    Ok((left, right))
}

pub fn merge_adjacent_sections(
    sections: &mut BTreeMap<SectionId, ArrangerSection>,
    left_id: SectionId,
    right_id: SectionId,
) -> Result<ArrangerSection, ArrangerSpecError> {
    let mut left = sections
        .get(&left_id)
        .cloned()
        .ok_or(ArrangerSpecError::SectionNotFound(left_id))?;
    let right = sections
        .get(&right_id)
        .cloned()
        .ok_or(ArrangerSpecError::SectionNotFound(right_id))?;
    if left.locked {
        return Err(ArrangerSpecError::SectionLocked(left_id));
    }
    if right.locked {
        return Err(ArrangerSpecError::SectionLocked(right_id));
    }
    if left.end_tick != right.start_tick {
        return Err(ArrangerSpecError::MergeNotAdjacent(left_id, right_id));
    }
    left.end_tick = right.end_tick;
    left.tail_budget_ticks = right.tail_budget_ticks;
    sections.remove(&right_id);
    sections.insert(left.id, left.clone());
    Ok(left)
}

pub fn validate_chain(
    chain: &ArrangerChain,
    sections: &BTreeMap<SectionId, ArrangerSection>,
) -> Result<(), ArrangerSpecError> {
    if chain.entries.len() > MAX_CHAIN_ENTRIES {
        return Err(ArrangerSpecError::IndexOutOfRange(
            chain.entries.len(),
            MAX_CHAIN_ENTRIES,
        ));
    }
    for e in &chain.entries {
        if !sections.contains_key(&e.section_id) {
            return Err(ArrangerSpecError::SectionNotFound(e.section_id));
        }
        if e.repeat_count == 0 || e.repeat_count > MAX_REPEAT_COUNT {
            return Err(ArrangerSpecError::InvalidRepeatCount(
                e.entry_id,
                e.repeat_count,
            ));
        }
        match e.jump_rule {
            JumpRule::JumpToIndex(i)
            | JumpRule::LoopToIndex {
                target_index: i, ..
            } if i >= chain.entries.len() => {
                return Err(ArrangerSpecError::JumpTargetOutOfRange(
                    e.entry_id,
                    i,
                    chain.entries.len(),
                ));
            }
            JumpRule::JumpToSection(s) if !sections.contains_key(&s) => {
                return Err(ArrangerSpecError::JumpTargetSectionMissing(e.entry_id, s));
            }
            _ => {}
        }
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq)]
pub enum ArrangerEditCommand {
    MoveChainEntry {
        chain_id: ChainId,
        from_index: usize,
        to_index: usize,
    },
    SetEntryRepeat {
        chain_id: ChainId,
        entry_id: ChainEntryId,
        repeat_count: u32,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArrangerHistoryEntry {
    pub before_chains: BTreeMap<ChainId, ArrangerChain>,
    pub after_chains: BTreeMap<ChainId, ArrangerChain>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArrangerEditSession {
    pub working_chains: BTreeMap<ChainId, ArrangerChain>,
    undo_stack: Vec<ArrangerHistoryEntry>,
    redo_stack: Vec<ArrangerHistoryEntry>,
}

impl ArrangerEditSession {
    pub fn from_snapshot(snap: &SourceTimelineSnapshot) -> Self {
        Self {
            working_chains: snap.chains.clone(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }
    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }
    pub fn apply(
        &mut self,
        _sections: &BTreeMap<SectionId, ArrangerSection>,
        cmd: ArrangerEditCommand,
    ) -> Result<(), ArrangerSpecError> {
        let before_chains = self.working_chains.clone();
        match cmd {
            ArrangerEditCommand::MoveChainEntry {
                chain_id,
                from_index,
                to_index,
            } => {
                let c = self
                    .working_chains
                    .get_mut(&chain_id)
                    .ok_or(ArrangerSpecError::ChainNotFound(chain_id))?;
                let len = c.entries.len();
                if from_index >= len || to_index >= len {
                    return Err(ArrangerSpecError::IndexOutOfRange(
                        from_index.max(to_index),
                        len,
                    ));
                }
                let item = c.entries.remove(from_index);
                c.entries.insert(to_index, item);
            }
            ArrangerEditCommand::SetEntryRepeat {
                chain_id,
                entry_id,
                repeat_count,
            } => {
                if repeat_count == 0 || repeat_count > MAX_REPEAT_COUNT {
                    return Err(ArrangerSpecError::InvalidRepeatCount(
                        entry_id,
                        repeat_count,
                    ));
                }
                let c = self
                    .working_chains
                    .get_mut(&chain_id)
                    .ok_or(ArrangerSpecError::ChainNotFound(chain_id))?;
                let e = c
                    .entries
                    .iter_mut()
                    .find(|i| i.entry_id == entry_id)
                    .ok_or(ArrangerSpecError::ChainEntryNotFound(entry_id))?;
                e.repeat_count = repeat_count;
            }
        }
        if self.undo_stack.len() >= MAX_UNDO_DEPTH {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(ArrangerHistoryEntry {
            before_chains,
            after_chains: self.working_chains.clone(),
        });
        self.redo_stack.clear();
        Ok(())
    }
    pub fn undo(&mut self) -> Result<ArrangerHistoryEntry, ArrangerSpecError> {
        let e = self
            .undo_stack
            .pop()
            .ok_or(ArrangerSpecError::NothingToUndo)?;
        self.working_chains = e.before_chains.clone();
        self.redo_stack.push(e.clone());
        Ok(e)
    }
    pub fn redo(&mut self) -> Result<ArrangerHistoryEntry, ArrangerSpecError> {
        let e = self
            .redo_stack
            .pop()
            .ok_or(ArrangerSpecError::NothingToRedo)?;
        self.working_chains = e.after_chains.clone();
        self.undo_stack.push(e.clone());
        Ok(e)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExpandedPassStep {
    pub section_id: SectionId,
}
#[derive(Debug, Clone, PartialEq)]
pub struct ChainExpansionPlan {
    pub steps: Vec<ExpandedPassStep>,
    pub stopped_early: bool,
    pub skipped_muted_entries: usize,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChainDiffReport {
    pub added_entries: Vec<ChainEntryId>,
    pub removed_entries: Vec<ChainEntryId>,
    pub repeat_changed: Vec<(ChainEntryId, u32, u32)>,
    pub reordered: bool,
}

pub fn expand_chain(
    chain: &ArrangerChain,
    sections: &BTreeMap<SectionId, ArrangerSection>,
) -> Result<ChainExpansionPlan, ArrangerSpecError> {
    if chain.entries.is_empty() {
        return Err(ArrangerSpecError::EmptyChain(chain.chain_id));
    }
    validate_chain(chain, sections)?;
    let limit = chain.max_expansion_steps.min(MAX_EXPANSION_STEPS).max(1);
    let (mut steps, mut cursor, mut stopped_early, mut skipped_muted_entries) =
        (Vec::new(), 0usize, false, 0usize);
    let mut loops: BTreeMap<usize, u32> = BTreeMap::new();
    while cursor < chain.entries.len() {
        let e = &chain.entries[cursor];
        if e.muted {
            skipped_muted_entries += 1;
            cursor += 1;
            continue;
        }
        let mut jump = None;
        for pass_index in 0..e.repeat_count {
            if steps.len() >= limit {
                return Err(ArrangerSpecError::ExpansionStepLimitExceeded(
                    chain.chain_id,
                    limit,
                ));
            }
            steps.push(ExpandedPassStep {
                section_id: e.section_id,
            });
            if pass_index + 1 == e.repeat_count {
                match e.jump_rule {
                    JumpRule::Next => {}
                    JumpRule::Stop => {
                        stopped_early = true;
                        jump = Some(chain.entries.len());
                    }
                    JumpRule::JumpToIndex(t) => jump = Some(t),
                    JumpRule::JumpToSection(s) => {
                        jump =
                            Some(chain.entries.iter().position(|i| i.section_id == s).ok_or(
                                ArrangerSpecError::JumpTargetSectionMissing(e.entry_id, s),
                            )?)
                    }
                    JumpRule::LoopToIndex {
                        target_index,
                        max_loops,
                    } => {
                        let c = loops.entry(cursor).or_insert(0);
                        if *c < max_loops {
                            *c += 1;
                            jump = Some(target_index);
                        }
                    }
                }
            }
        }
        if stopped_early {
            break;
        }
        cursor = jump.unwrap_or(cursor + 1);
    }
    Ok(ChainExpansionPlan {
        steps,
        stopped_early,
        skipped_muted_entries,
    })
}

pub fn compare_chains(base: &ArrangerChain, cand: &ArrangerChain) -> ChainDiffReport {
    let bm: BTreeMap<_, _> = base
        .entries
        .iter()
        .map(|e| (e.entry_id, e.repeat_count))
        .collect();
    let cm: BTreeMap<_, _> = cand
        .entries
        .iter()
        .map(|e| (e.entry_id, e.repeat_count))
        .collect();
    let added_entries = cm
        .keys()
        .filter(|id| !bm.contains_key(id))
        .copied()
        .collect();
    let (mut removed_entries, mut repeat_changed) = (Vec::new(), Vec::new());
    for (id, br) in &bm {
        match cm.get(id) {
            None => removed_entries.push(*id),
            Some(cr) if cr != br => repeat_changed.push((*id, *br, *cr)),
            _ => {}
        }
    }
    let cb: Vec<_> = base
        .entries
        .iter()
        .filter(|e| cm.contains_key(&e.entry_id))
        .map(|e| e.entry_id)
        .collect();
    let cc: Vec<_> = cand
        .entries
        .iter()
        .filter(|e| bm.contains_key(&e.entry_id))
        .map(|e| e.entry_id)
        .collect();
    ChainDiffReport {
        added_entries,
        removed_entries,
        repeat_changed,
        reordered: cb != cc,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrossfadeWindow {
    pub duration_ticks: u64,
    pub duration_frames: u64,
    pub curve: CrossfadeCurveKind,
    pub clamped_by_neighbor: bool,
}
#[derive(Debug, Clone, PartialEq)]
pub struct FlattenedAudioClip {
    pub track_id: TrackId,
    pub section_id: SectionId,
    pub start_tick: u64,
    pub end_tick: u64,
    pub is_carried_tail: bool,
}
#[derive(Debug, Clone, PartialEq)]
pub struct AudioSeamRecord {
    pub crossfade: CrossfadeWindow,
}

pub fn plan_crossfade_window(
    time_map: &TimeMap,
    seam_tick: u64,
    left_len: u64,
    right_len: u64,
    req_ms: f64,
    curve: CrossfadeCurveKind,
) -> Result<CrossfadeWindow, ArrangerSpecError> {
    if !req_ms.is_finite() || !(MIN_CROSSFADE_MS..=MAX_CROSSFADE_MS).contains(&req_ms) {
        return Err(ArrangerSpecError::InvalidCrossfadeDuration);
    }
    let req_ticks = time_map.ms_to_ticks_at(seam_tick, req_ms)?;
    let dur_ticks = req_ticks.min((left_len / 2).min(right_len / 2));
    let eff_ms = if req_ticks == 0 {
        0.0
    } else {
        req_ms * (dur_ticks as f64 / req_ticks as f64)
    };
    Ok(CrossfadeWindow {
        duration_ticks: dur_ticks,
        duration_frames: time_map.ms_to_frames(eff_ms)?,
        curve,
        clamped_by_neighbor: dur_ticks < req_ticks,
    })
}

pub fn verify_equal_power_continuity(samples: usize) -> f64 {
    let steps = samples.max(2);
    (0..=steps)
        .map(|i| {
            let (o, n) = CrossfadeCurveKind::EqualPower.gain_pair(i as f64 / steps as f64);
            (o * o + n * n - 1.0).abs()
        })
        .fold(0.0f64, f64::max)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlattenedMidiNote {
    pub start_tick: u64,
    pub end_tick: u64,
    pub retriggered: bool,
    pub truncated: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlattenedMidiCcEvent {
    pub channel: u8,
    pub controller: u8,
    pub value: u8,
    pub tick: u64,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiSeamAction {
    pub action_kind: MidiSeamActionKind,
}
#[derive(Debug, Clone, PartialEq)]
pub struct FlattenedAutomationPoint {
    pub lane_id: AutomationLaneId,
    pub tick: u64,
    pub value: f64,
    pub is_boundary_anchor: bool,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlattenedMeterEvent {
    pub tick: u64,
    pub numerator: u8,
    pub denominator: u8,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlattenWarning {
    pub code: &'static str,
    pub message_zh: String,
}
#[derive(Debug, Clone, PartialEq)]
pub struct FlattenedSegmentMapping {
    pub section_id: SectionId,
    pub source_start_tick: u64,
    pub target_start_tick: u64,
    pub target_end_tick: u64,
    pub target_start_frame: u64,
    pub target_end_frame: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FlattenOptions {
    pub audio_mode: AudioBoundaryMode,
    pub midi_mode: MidiBoundaryMode,
    pub default_crossfade_ms: f64,
    pub crossfade_curve: CrossfadeCurveKind,
    pub include_muted_tracks: bool,
    pub automation_declick_threshold: f64,
    pub automation_ramp_ticks: u64,
}

impl Default for FlattenOptions {
    fn default() -> Self {
        Self {
            audio_mode: AudioBoundaryMode::SplitWithOverlapFade,
            midi_mode: MidiBoundaryMode::SplitAndRetrigger,
            default_crossfade_ms: DEFAULT_CROSSFADE_MS,
            crossfade_curve: CrossfadeCurveKind::EqualPower,
            include_muted_tracks: false,
            automation_declick_threshold: 0.15,
            automation_ramp_ticks: 24,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FlattenedTimelinePlan {
    pub source_chain_id: ChainId,
    pub source_digest_fnv1a64: u64,
    pub segment_mappings: Vec<FlattenedSegmentMapping>,
    pub audio_clips: Vec<FlattenedAudioClip>,
    pub audio_seams: Vec<AudioSeamRecord>,
    pub midi_notes: Vec<FlattenedMidiNote>,
    pub midi_cc_events: Vec<FlattenedMidiCcEvent>,
    pub midi_seam_actions: Vec<MidiSeamAction>,
    pub automation_points: Vec<FlattenedAutomationPoint>,
    pub meter_events: Vec<FlattenedMeterEvent>,
    pub warnings: Vec<FlattenWarning>,
    pub total_ticks: u64,
    pub total_frames: u64,
    pub plan_digest_fnv1a64: u64,
}

pub fn flatten_arranger_chain(
    snapshot: &SourceTimelineSnapshot,
    chain_id: ChainId,
    options: &FlattenOptions,
) -> Result<FlattenedTimelinePlan, ArrangerSpecError> {
    if !options.default_crossfade_ms.is_finite()
        || !(MIN_CROSSFADE_MS..=MAX_CROSSFADE_MS).contains(&options.default_crossfade_ms)
    {
        return Err(ArrangerSpecError::InvalidCrossfadeDuration);
    }
    let source_digest = snapshot.digest_fnv1a64();
    let chain = snapshot
        .chains
        .get(&chain_id)
        .ok_or(ArrangerSpecError::ChainNotFound(chain_id))?;
    let expansion = expand_chain(chain, &snapshot.sections)?;
    let time_map = snapshot.time_map.normalized()?;
    let (mut segs, mut clips, mut seams) = (Vec::new(), Vec::new(), Vec::new());
    let (mut notes, mut ccs, mut midi_actions) = (Vec::new(), Vec::new(), Vec::new());
    let (mut autos, mut meters, mut warnings) = (Vec::new(), Vec::new(), Vec::new());
    let mut cursor = 0u64;
    let mut prev_meter: Option<(u8, u8)> = None;
    let mut last_audio: BTreeMap<TrackId, usize> = BTreeMap::new();
    let mut last_auto: BTreeMap<AutomationLaneId, f64> = BTreeMap::new();
    let mut sustain_on: BTreeMap<(TrackId, u8), bool> = BTreeMap::new();

    for step in &expansion.steps {
        let sec = snapshot
            .sections
            .get(&step.section_id)
            .ok_or(ArrangerSpecError::SectionNotFound(step.section_id))?;
        let ts = cursor;
        let te = ts
            .checked_add(sec.length_ticks())
            .ok_or(ArrangerSpecError::TickOverflow)?;
        let meter = time_map.active_signature_at(sec.start_tick)?;
        if prev_meter != Some((meter.numerator, meter.denominator)) {
            if prev_meter.is_some() {
                warnings.push(FlattenWarning {
                    code: "ARR_METER_CHANGE",
                    message_zh: format!(
                        "乐段「{}」拍号变化 {}/{}",
                        sec.name, meter.numerator, meter.denominator
                    ),
                });
            }
            meters.push(FlattenedMeterEvent {
                tick: ts,
                numerator: meter.numerator,
                denominator: meter.denominator,
            });
            prev_meter = Some((meter.numerator, meter.denominator));
        }
        let mut first_clip: BTreeMap<TrackId, usize> = BTreeMap::new();
        for c in &snapshot.audio_clips {
            if c.muted
                || (!options.include_muted_tracks && snapshot.muted_tracks.contains(&c.track_id))
                || c.end_tick <= sec.start_tick
                || c.start_tick >= sec.end_tick
            {
                continue;
            }
            let os = c.start_tick.max(sec.start_tick);
            let mut oe = c.end_tick.min(sec.end_tick);
            let st = c.end_tick > sec.end_tick;
            let mut carried = false;
            if st && options.audio_mode == AudioBoundaryMode::CarryTailIntoNext {
                let extra = c
                    .end_tick
                    .saturating_sub(sec.end_tick)
                    .min(sec.tail_budget_ticks);
                if extra > 0 {
                    oe = oe.saturating_add(extra);
                    carried = true;
                }
            }
            first_clip.entry(c.track_id).or_insert(clips.len());
            clips.push(FlattenedAudioClip {
                track_id: c.track_id,
                section_id: sec.id,
                start_tick: ts + (os - sec.start_tick),
                end_tick: ts + (oe - sec.start_tick),
                is_carried_tail: carried,
            });
        }
        if options.audio_mode == AudioBoundaryMode::SplitWithOverlapFade {
            for (tid, ri) in &first_clip {
                if let Some(li) = last_audio.get(tid) {
                    let (lc, rc) = (&clips[*li], &clips[*ri]);
                    if lc.end_tick == ts && rc.start_tick == ts {
                        seams.push(AudioSeamRecord {
                            crossfade: plan_crossfade_window(
                                &time_map,
                                ts,
                                lc.end_tick - lc.start_tick,
                                rc.end_tick - rc.start_tick,
                                options.default_crossfade_ms,
                                options.crossfade_curve,
                            )?,
                        });
                    }
                }
            }
        }
        for (i, c) in clips.iter().enumerate() {
            if c.section_id == sec.id {
                last_audio.insert(c.track_id, i);
            }
        }

        let held: Vec<_> = sustain_on
            .iter()
            .filter_map(|(k, v)| (*v).then_some(*k))
            .collect();
        for (tid, ch) in held {
            ccs.push(FlattenedMidiCcEvent {
                channel: ch,
                controller: MIDI_CC_SUSTAIN,
                value: 0,
                tick: ts,
            });
            midi_actions.push(MidiSeamAction {
                action_kind: MidiSeamActionKind::SustainPedalReleased,
            });
            sustain_on.insert((tid, ch), false);
        }
        for cc in &snapshot.midi_cc_events {
            if cc.tick >= sec.start_tick && cc.tick < sec.end_tick {
                if cc.controller == MIDI_CC_SUSTAIN {
                    sustain_on.insert((cc.track_id, cc.channel), cc.value >= 64);
                }
                ccs.push(FlattenedMidiCcEvent {
                    channel: cc.channel,
                    controller: cc.controller,
                    value: cc.value,
                    tick: ts + (cc.tick - sec.start_tick),
                });
            }
        }
        for n in &snapshot.midi_notes {
            if n.end_tick <= sec.start_tick || n.start_tick >= sec.end_tick {
                continue;
            }
            let (ch, ct) = (n.start_tick < sec.start_tick, n.end_tick > sec.end_tick);
            if ch && options.midi_mode == MidiBoundaryMode::DropOverflow {
                midi_actions.push(MidiSeamAction {
                    action_kind: MidiSeamActionKind::DroppedOverflow,
                });
                continue;
            }
            let retriggered = ch && options.midi_mode == MidiBoundaryMode::SplitAndRetrigger;
            if retriggered {
                midi_actions.push(MidiSeamAction {
                    action_kind: MidiSeamActionKind::RetriggerSplit,
                });
            }
            if ct {
                midi_actions.push(MidiSeamAction {
                    action_kind: MidiSeamActionKind::TruncatedAtEnd,
                });
            }
            notes.push(FlattenedMidiNote {
                start_tick: ts + (n.start_tick.max(sec.start_tick) - sec.start_tick),
                end_tick: ts + (n.end_tick.min(sec.end_tick) - sec.start_tick),
                retriggered,
                truncated: ct,
            });
        }
        for lane in &snapshot.automation_lanes {
            let (sv, ev) = (
                lane.value_at_tick(sec.start_tick),
                lane.value_at_tick(sec.end_tick),
            );
            if let Some(pv) = last_auto.get(&lane.lane_id)
                && (sv - *pv).abs() >= options.automation_declick_threshold
                && options.automation_ramp_ticks > 0
            {
                autos.push(FlattenedAutomationPoint {
                    lane_id: lane.lane_id,
                    tick: ts,
                    value: *pv,
                    is_boundary_anchor: true,
                });
                autos.push(FlattenedAutomationPoint {
                    lane_id: lane.lane_id,
                    tick: ts.saturating_add(options.automation_ramp_ticks).min(te),
                    value: sv,
                    is_boundary_anchor: true,
                });
            } else {
                autos.push(FlattenedAutomationPoint {
                    lane_id: lane.lane_id,
                    tick: ts,
                    value: sv,
                    is_boundary_anchor: true,
                });
            }
            for pt in &lane.points {
                if pt.tick > sec.start_tick && pt.tick < sec.end_tick {
                    autos.push(FlattenedAutomationPoint {
                        lane_id: lane.lane_id,
                        tick: ts + (pt.tick - sec.start_tick),
                        value: pt.value.clamp(lane.min_value, lane.max_value),
                        is_boundary_anchor: false,
                    });
                }
            }
            autos.push(FlattenedAutomationPoint {
                lane_id: lane.lane_id,
                tick: te,
                value: ev,
                is_boundary_anchor: true,
            });
            last_auto.insert(lane.lane_id, ev);
        }
        segs.push(FlattenedSegmentMapping {
            section_id: sec.id,
            source_start_tick: sec.start_tick,
            target_start_tick: ts,
            target_end_tick: te,
            target_start_frame: time_map.tick_to_frames(ts)?,
            target_end_frame: time_map.tick_to_frames(te)?,
        });
        cursor = te;
    }
    let total_frames = time_map.tick_to_frames(cursor)?;
    if snapshot.digest_fnv1a64() != source_digest {
        return Err(ArrangerSpecError::NonDestructiveInvariantViolated);
    }
    let mut plan = FlattenedTimelinePlan {
        source_chain_id: chain_id,
        source_digest_fnv1a64: source_digest,
        segment_mappings: segs,
        audio_clips: clips,
        audio_seams: seams,
        midi_notes: notes,
        midi_cc_events: ccs,
        midi_seam_actions: midi_actions,
        automation_points: autos,
        meter_events: meters,
        warnings,
        total_ticks: cursor,
        total_frames,
        plan_digest_fnv1a64: 0,
    };
    plan.plan_digest_fnv1a64 = compute_plan_digest(&plan);
    Ok(plan)
}

pub fn compute_plan_digest(plan: &FlattenedTimelinePlan) -> u64 {
    let mut h = Fnv1a64(FNV1A_OFFSET_BASIS);
    h.u64(plan.source_chain_id.0);
    h.u64(plan.source_digest_fnv1a64);
    h.u64(plan.total_ticks);
    h.u64(plan.total_frames);
    for s in &plan.segment_mappings {
        h.u64(s.section_id.0);
        h.u64(s.target_start_tick);
        h.u64(s.target_end_tick);
    }
    for c in &plan.audio_clips {
        h.u64(c.start_tick);
        h.u64(c.end_tick);
    }
    for n in &plan.midi_notes {
        h.u64(n.start_tick);
        h.u64(n.end_tick);
    }
    for cc in &plan.midi_cc_events {
        h.u8(cc.controller);
        h.u8(cc.value);
        h.u64(cc.tick);
    }
    for a in &plan.automation_points {
        h.u64(a.lane_id.0);
        h.u64(a.tick);
        h.u64(a.value.to_bits());
    }
    h.0
}

pub fn verify_non_destructive_invariant(
    snapshot: &SourceTimelineSnapshot,
    plan: &FlattenedTimelinePlan,
) -> Result<(), ArrangerSpecError> {
    if snapshot.digest_fnv1a64() != plan.source_digest_fnv1a64 {
        return Err(ArrangerSpecError::NonDestructiveInvariantViolated);
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompiledSectionSpan {
    pub target_start_tick: u64,
    pub target_end_tick: u64,
    pub target_start_frame: u64,
    pub target_end_frame: u64,
    pub source_start_tick: u64,
    pub section_id: SectionId,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledArrangerSchedule {
    spans: Vec<CompiledSectionSpan>,
    total_ticks: u64,
    total_frames: u64,
}

impl CompiledArrangerSchedule {
    pub fn compile_from_plan(plan: &FlattenedTimelinePlan) -> Self {
        let mut spans: Vec<_> = plan
            .segment_mappings
            .iter()
            .map(|s| CompiledSectionSpan {
                target_start_tick: s.target_start_tick,
                target_end_tick: s.target_end_tick,
                target_start_frame: s.target_start_frame,
                target_end_frame: s.target_end_frame,
                source_start_tick: s.source_start_tick,
                section_id: s.section_id,
            })
            .collect();
        spans.sort_by_key(|s| s.target_start_tick);
        Self {
            spans,
            total_ticks: plan.total_ticks,
            total_frames: plan.total_frames,
        }
    }
    pub fn span_count(&self) -> usize {
        self.spans.len()
    }
    pub fn total_ticks(&self) -> u64 {
        self.total_ticks
    }
    pub fn total_frames(&self) -> u64 {
        self.total_frames
    }
    pub fn lookup_tick(&self, tick: u64) -> Option<CompiledSectionSpan> {
        let idx = self
            .spans
            .binary_search_by(|s| {
                if tick < s.target_start_tick {
                    Ordering::Greater
                } else if tick >= s.target_end_tick {
                    Ordering::Less
                } else {
                    Ordering::Equal
                }
            })
            .ok()?;
        self.spans.get(idx).copied()
    }
    pub fn lookup_frame(&self, frame: u64) -> Option<CompiledSectionSpan> {
        let idx = self
            .spans
            .binary_search_by(|s| {
                if frame < s.target_start_frame {
                    Ordering::Greater
                } else if frame >= s.target_end_frame {
                    Ordering::Less
                } else {
                    Ordering::Equal
                }
            })
            .ok()?;
        self.spans.get(idx).copied()
    }
    pub fn source_tick_for_target_tick(&self, tick: u64) -> Option<u64> {
        let span = self.lookup_tick(tick)?;
        span.source_start_tick
            .checked_add(tick.saturating_sub(span.target_start_tick))
    }
}

#[cfg(test)]
mod tests;
