use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const TIMEBASE_PPQ: u64 = 960;
const MAX_MIDI_PITCH: u8 = 127;
const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_MIDI_VELOCITY: u8 = 127;
const DEFAULT_MIN_NOTE_DURATION_TICKS: u64 = 15;
const DEFAULT_MIN_GAP_TICKS: u64 = 5;
const DEFAULT_CHORD_ONSET_WINDOW_TICKS: u64 = 30;
const MAX_CHORD_ONSET_WINDOW_TICKS: u64 = 480;
const DEFAULT_MICRO_OVERLAP_TICKS: u64 = 12;
const MAX_MICRO_OVERLAP_TICKS: u64 = 240;
const DEFAULT_MAX_LEGATO_GAP_TICKS: u64 = 3840;
const DEFAULT_MAX_GLIDE_SEMITONES: u8 = 12;
const DEFAULT_MAX_HISTORY: usize = 64;
const MAX_NOTES_PER_BATCH: usize = 65_536;

pub fn timebase_ppq() -> u64 {
    TIMEBASE_PPQ
}

pub fn default_min_note_duration_ticks() -> u64 {
    DEFAULT_MIN_NOTE_DURATION_TICKS
}

pub fn default_min_gap_ticks() -> u64 {
    DEFAULT_MIN_GAP_TICKS
}

pub fn default_chord_onset_window_ticks() -> u64 {
    DEFAULT_CHORD_ONSET_WINDOW_TICKS
}

pub fn default_micro_overlap_ticks() -> u64 {
    DEFAULT_MICRO_OVERLAP_TICKS
}

pub fn default_max_legato_gap_ticks() -> u64 {
    DEFAULT_MAX_LEGATO_GAP_TICKS
}

pub fn default_max_history() -> usize {
    DEFAULT_MAX_HISTORY
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LegatoTrimError {
    EmptyNoteBatch,
    TooManyNotes(usize, usize),
    DuplicateNoteId(u64),
    InvalidNotePitch(u64, u8),
    InvalidNoteChannel(u64, u8),
    InvalidNoteVelocity(u64, u8),
    ZeroDurationNote(u64),
    NoteTickOverflow(u64, u64, u64),
    InvalidMinDuration(u64),
    InvalidChordWindow(u64, u64),
    InvalidMicroOverlap(u64, u64),
    ConflictingGapAndMicroOverlap(u64, u64),
    InvalidClipEndTick(u64),
    InvalidTickWindow(u64, u64),
    InvalidPitchRange(u8, u8),
    InvalidChannelFilter(u8),
    DurationCollapseRejected(u64, u64, u64),
    SamePitchCollisionUnresolved(u64, u64, u8, u8),
    HistoryUndoUnavailable,
    HistoryRedoUnavailable,
}

impl fmt::Display for LegatoTrimError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyNoteBatch => write!(f, "音符批次为空，无法执行连奏与重叠裁切规划"),
            Self::TooManyNotes(c, l) => write!(f, "音符数量 {c} 超出单批上限 {l}"),
            Self::DuplicateNoteId(id) => write!(f, "检测到重复音符编号 {id}"),
            Self::InvalidNotePitch(id, p) => {
                write!(f, "音符 {id} 音高 {p} 超出 0..={MAX_MIDI_PITCH}")
            }
            Self::InvalidNoteChannel(id, c) => {
                write!(f, "音符 {id} 通道 {c} 超出 0..={MAX_MIDI_CHANNEL}")
            }
            Self::InvalidNoteVelocity(id, v) => {
                write!(f, "音符 {id} 力度 {v} 超出 1..={MAX_MIDI_VELOCITY}")
            }
            Self::ZeroDurationNote(id) => write!(f, "音符 {id} 时值为 0 tick，必须大于 0"),
            Self::NoteTickOverflow(id, s, d) => write!(f, "音符 {id} 起音 {s} 与时值 {d} 相加溢出"),
            Self::InvalidMinDuration(t) => write!(f, "最小合法音符时值 {t} tick 无效"),
            Self::InvalidChordWindow(t, l) => write!(f, "和弦齐奏窗口 {t} tick 超出上限 {l}"),
            Self::InvalidMicroOverlap(t, l) => write!(f, "微重叠滑音时值 {t} tick 超出上限 {l}"),
            Self::ConflictingGapAndMicroOverlap(g, m) => {
                write!(f, "最小间隙 {g} 与同音微重叠 {m} 冲突")
            }
            Self::InvalidClipEndTick(t) => write!(f, "片段结束边界 {t} tick 无效"),
            Self::InvalidTickWindow(s, e) => write!(f, "时间过滤范围无效：{s}..{e}"),
            Self::InvalidPitchRange(lo, hi) => write!(f, "音高过滤范围无效：{lo}..={hi}"),
            Self::InvalidChannelFilter(c) => write!(f, "通道过滤器包含非法通道 {c}"),
            Self::DurationCollapseRejected(id, got, min) => {
                write!(f, "音符 {id} 裁切后时值 {got} 低于最小阈值 {min}")
            }
            Self::SamePitchCollisionUnresolved(a, b, p, ch) => {
                write!(f, "通道 {ch} 音高 {p} 存在同音高重叠：{a} 与 {b}")
            }
            Self::HistoryUndoUnavailable => write!(f, "当前没有可撤销的操作记录"),
            Self::HistoryRedoUnavailable => write!(f, "当前没有可重做的操作记录"),
        }
    }
}

impl Error for LegatoTrimError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelGroupingMode {
    PerChannel,
    MergeAllChannels,
    PerVoiceLane,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LegatoMode {
    Disabled,
    Monophonic,
    PolyphonicChordAware,
    SamePitchOnly,
    PerVoiceLane,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SamePitchTrimPolicy {
    KeepEarlierShortenFirst,
    TrimLaterStart,
    KeepHigherVelocity,
    KeepLongerNote,
    RejectOnOverlap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MinDurationGuardPolicy {
    ClampToMinDuration,
    DropTooShort,
    PreserveOriginal,
    FailOnCollapse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MicroOverlapMode {
    Disabled,
    AllNonSamePitch,
    WithinSemitoneRange(u8),
    AscendingOnly(u8),
    DescendingOnly(u8),
}

impl MicroOverlapMode {
    pub fn permits_transition(self, from_pitch: u8, to_pitch: u8, forbid_same_pitch: bool) -> bool {
        if from_pitch == to_pitch && forbid_same_pitch {
            return false;
        }
        match self {
            Self::Disabled => false,
            Self::AllNonSamePitch => from_pitch != to_pitch,
            Self::WithinSemitoneRange(m) => {
                let d = from_pitch.abs_diff(to_pitch);
                d > 0 && d <= m
            }
            Self::AscendingOnly(m) => to_pitch > from_pitch && (to_pitch - from_pitch) <= m,
            Self::DescendingOnly(m) => from_pitch > to_pitch && (from_pitch - to_pitch) <= m,
        }
    }

    pub fn is_enabled(self) -> bool {
        !matches!(self, Self::Disabled)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChordClusterAnchor {
    EarliestOnset,
    LatestOnset,
    MedianOnset,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClipBoundaryPolicy {
    Unbounded,
    ClampToClipEnd(u64),
    ExtendLastNoteToClipEnd(u64),
}

impl ClipBoundaryPolicy {
    pub fn clip_end_tick(self) -> Option<u64> {
        match self {
            Self::Unbounded => None,
            Self::ClampToClipEnd(t) | Self::ExtendLastNoteToClipEnd(t) => Some(t),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LegatoTrimPreset {
    StrictMonophonicLead,
    PolyphonicPianoChordSafe,
    SynthPortamentoGlide,
    SamePitchCleanupOnly,
    StaccatoGapGuard,
    OrchestralStringsLegato,
}

impl LegatoTrimPreset {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::StrictMonophonicLead => "严格单声部主旋律连奏",
            Self::PolyphonicPianoChordSafe => "多声部钢琴和弦保护连奏",
            Self::SynthPortamentoGlide => "合成器微重叠滑音连奏",
            Self::SamePitchCleanupOnly => "仅清理同音高重叠防挂音",
            Self::StaccatoGapGuard => "断奏最小呼吸间隙保护",
            Self::OrchestralStringsLegato => "管弦乐弦乐声部连奏",
        }
    }

    pub fn summary_zh(self) -> &'static str {
        match self {
            Self::StrictMonophonicLead => "单声部顺序延展并裁切全部重叠，保障零挂音",
            Self::PolyphonicPianoChordSafe => "在和弦齐奏容差窗口内保护和弦内音互不截断",
            Self::SynthPortamentoGlide => "在八度内非同音高过渡施加可控微重叠触发滑音",
            Self::SamePitchCleanupOnly => "关闭连奏延展，仅裁切同音高重叠与强制最小间隔",
            Self::StaccatoGapGuard => "保留短促时值并强制 20 tick 最小间隙",
            Self::OrchestralStringsLegato => "按声部泳道独立连奏延展并触发轻微滑音",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteScopeFilter {
    pub only_selected: bool,
    pub channels: BTreeSet<u8>,
    pub min_pitch: u8,
    pub max_pitch: u8,
    pub tick_window: Option<(u64, u64)>,
}

impl Default for NoteScopeFilter {
    fn default() -> Self {
        Self {
            only_selected: false,
            channels: BTreeSet::new(),
            min_pitch: 0,
            max_pitch: MAX_MIDI_PITCH,
            tick_window: None,
        }
    }
}

impl NoteScopeFilter {
    pub fn selected_only() -> Self {
        Self {
            only_selected: true,
            ..Self::default()
        }
    }

    pub fn validate(&self) -> Result<(), LegatoTrimError> {
        if self.min_pitch > self.max_pitch || self.max_pitch > MAX_MIDI_PITCH {
            return Err(LegatoTrimError::InvalidPitchRange(
                self.min_pitch,
                self.max_pitch,
            ));
        }
        for &ch in &self.channels {
            if ch > MAX_MIDI_CHANNEL {
                return Err(LegatoTrimError::InvalidChannelFilter(ch));
            }
        }
        if let Some((s, e)) = self.tick_window
            && s >= e
        {
            return Err(LegatoTrimError::InvalidTickWindow(s, e));
        }
        Ok(())
    }

    pub fn matches(&self, note: &MidiNoteEvent) -> bool {
        if (self.only_selected && !note.selected)
            || (!self.channels.is_empty() && !self.channels.contains(&note.channel))
            || note.pitch < self.min_pitch
            || note.pitch > self.max_pitch
        {
            return false;
        }
        self.tick_window
            .is_none_or(|(s, e)| note.start_tick >= s && note.start_tick < e)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiNoteEvent {
    pub note_id: u64,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub pitch: u8,
    pub velocity: u8,
    pub channel: u8,
    pub voice_lane: u8,
    pub selected: bool,
}

impl MidiNoteEvent {
    pub fn new(
        note_id: u64,
        start_tick: u64,
        duration_ticks: u64,
        pitch: u8,
        velocity: u8,
        channel: u8,
    ) -> Self {
        Self {
            note_id,
            start_tick,
            duration_ticks,
            pitch,
            velocity,
            channel,
            voice_lane: 0,
            selected: true,
        }
    }

    pub fn with_voice_lane(mut self, voice_lane: u8) -> Self {
        self.voice_lane = voice_lane;
        self
    }

    pub fn with_selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn end_tick(&self) -> Result<u64, LegatoTrimError> {
        self.start_tick
            .checked_add(self.duration_ticks)
            .ok_or(LegatoTrimError::NoteTickOverflow(
                self.note_id,
                self.start_tick,
                self.duration_ticks,
            ))
    }

    pub fn end_tick_saturating(&self) -> u64 {
        self.start_tick.saturating_add(self.duration_ticks)
    }

    pub fn sort_key(&self) -> (u64, u8, u8, u8, u64) {
        (
            self.start_tick,
            self.channel,
            self.voice_lane,
            self.pitch,
            self.note_id,
        )
    }

    pub fn validate(&self) -> Result<(), LegatoTrimError> {
        if self.pitch > MAX_MIDI_PITCH {
            return Err(LegatoTrimError::InvalidNotePitch(self.note_id, self.pitch));
        }
        if self.channel > MAX_MIDI_CHANNEL {
            return Err(LegatoTrimError::InvalidNoteChannel(
                self.note_id,
                self.channel,
            ));
        }
        if self.velocity == 0 || self.velocity > MAX_MIDI_VELOCITY {
            return Err(LegatoTrimError::InvalidNoteVelocity(
                self.note_id,
                self.velocity,
            ));
        }
        if self.duration_ticks == 0 {
            return Err(LegatoTrimError::ZeroDurationNote(self.note_id));
        }
        let _ = self.end_tick()?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegatoOverlapConfig {
    pub legato_mode: LegatoMode,
    pub channel_grouping: ChannelGroupingMode,
    pub same_pitch_trim_policy: SamePitchTrimPolicy,
    pub min_duration_policy: MinDurationGuardPolicy,
    pub min_note_duration_ticks: u64,
    pub min_gap_ticks: u64,
    pub chord_onset_window_ticks: u64,
    pub chord_anchor: ChordClusterAnchor,
    pub max_legato_gap_ticks: Option<u64>,
    pub micro_overlap_mode: MicroOverlapMode,
    pub micro_overlap_ticks: u64,
    pub forbid_same_pitch_micro_overlap: bool,
    pub preserve_longer_sustained_tails: bool,
    pub clip_boundary: ClipBoundaryPolicy,
    pub scope: NoteScopeFilter,
}

impl Default for LegatoOverlapConfig {
    fn default() -> Self {
        Self::from_preset(LegatoTrimPreset::PolyphonicPianoChordSafe)
    }
}

impl LegatoOverlapConfig {
    pub fn from_preset(preset: LegatoTrimPreset) -> Self {
        let mut cfg = Self {
            legato_mode: LegatoMode::PolyphonicChordAware,
            channel_grouping: ChannelGroupingMode::PerChannel,
            same_pitch_trim_policy: SamePitchTrimPolicy::KeepEarlierShortenFirst,
            min_duration_policy: MinDurationGuardPolicy::ClampToMinDuration,
            min_note_duration_ticks: DEFAULT_MIN_NOTE_DURATION_TICKS,
            min_gap_ticks: DEFAULT_MIN_GAP_TICKS,
            chord_onset_window_ticks: DEFAULT_CHORD_ONSET_WINDOW_TICKS,
            chord_anchor: ChordClusterAnchor::EarliestOnset,
            max_legato_gap_ticks: Some(DEFAULT_MAX_LEGATO_GAP_TICKS),
            micro_overlap_mode: MicroOverlapMode::Disabled,
            micro_overlap_ticks: 0,
            forbid_same_pitch_micro_overlap: true,
            preserve_longer_sustained_tails: true,
            clip_boundary: ClipBoundaryPolicy::Unbounded,
            scope: NoteScopeFilter::default(),
        };
        match preset {
            LegatoTrimPreset::StrictMonophonicLead => {
                cfg.legato_mode = LegatoMode::Monophonic;
                cfg.chord_onset_window_ticks = 0;
                cfg.preserve_longer_sustained_tails = false;
            }
            LegatoTrimPreset::PolyphonicPianoChordSafe => {}
            LegatoTrimPreset::SynthPortamentoGlide => {
                cfg.legato_mode = LegatoMode::Monophonic;
                cfg.chord_onset_window_ticks = 0;
                cfg.max_legato_gap_ticks = Some(TIMEBASE_PPQ * 2);
                cfg.micro_overlap_mode =
                    MicroOverlapMode::WithinSemitoneRange(DEFAULT_MAX_GLIDE_SEMITONES);
                cfg.micro_overlap_ticks = DEFAULT_MICRO_OVERLAP_TICKS;
                cfg.preserve_longer_sustained_tails = false;
            }
            LegatoTrimPreset::SamePitchCleanupOnly => {
                cfg.legato_mode = LegatoMode::Disabled;
                cfg.max_legato_gap_ticks = None;
            }
            LegatoTrimPreset::StaccatoGapGuard => {
                cfg.legato_mode = LegatoMode::Disabled;
                cfg.min_note_duration_ticks = 20;
                cfg.min_gap_ticks = 20;
                cfg.chord_onset_window_ticks = 15;
                cfg.max_legato_gap_ticks = None;
            }
            LegatoTrimPreset::OrchestralStringsLegato => {
                cfg.legato_mode = LegatoMode::PerVoiceLane;
                cfg.channel_grouping = ChannelGroupingMode::PerVoiceLane;
                cfg.min_note_duration_ticks = 24;
                cfg.min_gap_ticks = 4;
                cfg.chord_onset_window_ticks = 24;
                cfg.chord_anchor = ChordClusterAnchor::MedianOnset;
                cfg.micro_overlap_mode = MicroOverlapMode::WithinSemitoneRange(7);
                cfg.micro_overlap_ticks = 10;
                cfg.preserve_longer_sustained_tails = false;
            }
        }
        cfg
    }

    pub fn validate(&self) -> Result<(), LegatoTrimError> {
        if self.min_note_duration_ticks == 0 {
            return Err(LegatoTrimError::InvalidMinDuration(0));
        }
        if self.chord_onset_window_ticks > MAX_CHORD_ONSET_WINDOW_TICKS {
            return Err(LegatoTrimError::InvalidChordWindow(
                self.chord_onset_window_ticks,
                MAX_CHORD_ONSET_WINDOW_TICKS,
            ));
        }
        if self.micro_overlap_ticks > MAX_MICRO_OVERLAP_TICKS {
            return Err(LegatoTrimError::InvalidMicroOverlap(
                self.micro_overlap_ticks,
                MAX_MICRO_OVERLAP_TICKS,
            ));
        }
        if !self.forbid_same_pitch_micro_overlap
            && self.micro_overlap_mode.is_enabled()
            && self.micro_overlap_ticks > 0
            && self.min_gap_ticks > 0
        {
            return Err(LegatoTrimError::ConflictingGapAndMicroOverlap(
                self.min_gap_ticks,
                self.micro_overlap_ticks,
            ));
        }
        if let Some(0) = self.clip_boundary.clip_end_tick() {
            return Err(LegatoTrimError::InvalidClipEndTick(0));
        }
        self.scope.validate()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordCluster {
    pub cluster_id: usize,
    pub group_key: u16,
    pub earliest_start_tick: u64,
    pub latest_start_tick: u64,
    pub anchor_tick: u64,
    pub note_ids: Vec<u64>,
    pub pitches: BTreeSet<u8>,
    pub span_ticks: u64,
}

impl ChordCluster {
    pub fn is_chord(&self) -> bool {
        self.pitches.len() >= 2
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NoteEditReason {
    Unchanged,
    LegatoExtended,
    LegatoExtendedWithMicroOverlap,
    MonophonicTailTrimmed,
    SamePitchOverlapTrimmed,
    SamePitchStartTrimmed,
    MinGapEnforced,
    ClipBoundaryClamped,
    ExtendedToClipEnd,
    MinDurationClamped,
    DroppedBelowMinDuration,
    PreservedDueToMinDurationGuard,
    SkippedOutOfScope,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteEditRecord {
    pub note_id: u64,
    pub original_start_tick: u64,
    pub original_duration_ticks: u64,
    pub new_start_tick: u64,
    pub new_duration_ticks: u64,
    pub dropped: bool,
    pub target_next_note_id: Option<u64>,
    pub micro_overlap_applied_ticks: u64,
    pub reasons: Vec<NoteEditReason>,
}

impl NoteEditRecord {
    pub fn was_modified(&self) -> bool {
        self.dropped
            || self.original_start_tick != self.new_start_tick
            || self.original_duration_ticks != self.new_duration_ticks
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LegatoOverlapSummary {
    pub total_input_notes: usize,
    pub in_scope_notes: usize,
    pub extended_notes: usize,
    pub trimmed_notes: usize,
    pub dropped_notes: usize,
    pub micro_overlap_glides_triggered: usize,
    pub same_pitch_overlaps_resolved: usize,
    pub chord_clusters_detected: usize,
    pub multi_note_chords_detected: usize,
    pub min_duration_guards_triggered: usize,
    pub clip_boundary_clamps: usize,
    pub total_ticks_extended: u64,
    pub total_ticks_trimmed: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostTrimInvariantReport {
    pub passed: bool,
    pub remaining_same_pitch_overlaps: usize,
    pub same_pitch_gap_violations: usize,
    pub sub_min_duration_notes: usize,
    pub clip_boundary_violations: usize,
    pub violations_zh: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegatoOverlapPlan {
    pub config: LegatoOverlapConfig,
    pub original_notes: Vec<MidiNoteEvent>,
    pub resulting_notes: Vec<MidiNoteEvent>,
    pub edits: BTreeMap<u64, NoteEditRecord>,
    pub clusters: Vec<ChordCluster>,
    pub summary: LegatoOverlapSummary,
    pub invariants: PostTrimInvariantReport,
}

impl LegatoOverlapPlan {
    pub fn format_summary_zh(&self) -> String {
        let status = if self.invariants.passed {
            "通过"
        } else {
            "存在告警"
        };
        format!(
            "连奏与重叠裁切规划完成（不变量校验：{status}）：输入 {}（作用域 {}），延展 {}，裁切 {}，丢弃 {}，滑音 {}，同音高消解 {}，和弦簇 {}（多音 {}）",
            self.summary.total_input_notes,
            self.summary.in_scope_notes,
            self.summary.extended_notes,
            self.summary.trimmed_notes,
            self.summary.dropped_notes,
            self.summary.micro_overlap_glides_triggered,
            self.summary.same_pitch_overlaps_resolved,
            self.summary.chord_clusters_detected,
            self.summary.multi_note_chords_detected
        )
    }
}

fn compute_group_key(note: &MidiNoteEvent, grouping: ChannelGroupingMode) -> u16 {
    match grouping {
        ChannelGroupingMode::MergeAllChannels => 0,
        ChannelGroupingMode::PerChannel => u16::from(note.channel),
        ChannelGroupingMode::PerVoiceLane => {
            (u16::from(note.channel) << 8) | u16::from(note.voice_lane)
        }
    }
}

fn compute_cluster_anchor(starts: &[u64], anchor: ChordClusterAnchor) -> u64 {
    if starts.is_empty() {
        return 0;
    }
    match anchor {
        ChordClusterAnchor::EarliestOnset => starts[0],
        ChordClusterAnchor::LatestOnset => starts[starts.len() - 1],
        ChordClusterAnchor::MedianOnset => {
            let mid = starts.len() / 2;
            if starts.len().is_multiple_of(2) {
                starts[mid - 1] + (starts[mid] - starts[mid - 1]) / 2
            } else {
                starts[mid]
            }
        }
    }
}

pub fn validate_note_stream(notes: &[MidiNoteEvent]) -> Result<(), LegatoTrimError> {
    if notes.is_empty() {
        return Err(LegatoTrimError::EmptyNoteBatch);
    }
    if notes.len() > MAX_NOTES_PER_BATCH {
        return Err(LegatoTrimError::TooManyNotes(
            notes.len(),
            MAX_NOTES_PER_BATCH,
        ));
    }
    let mut seen_ids = BTreeSet::new();
    for note in notes {
        note.validate()?;
        if !seen_ids.insert(note.note_id) {
            return Err(LegatoTrimError::DuplicateNoteId(note.note_id));
        }
    }
    Ok(())
}

pub fn detect_chord_clusters(
    notes: &[MidiNoteEvent],
    grouping: ChannelGroupingMode,
    window_ticks: u64,
    anchor: ChordClusterAnchor,
) -> Result<Vec<ChordCluster>, LegatoTrimError> {
    validate_note_stream(notes)?;
    if window_ticks > MAX_CHORD_ONSET_WINDOW_TICKS {
        return Err(LegatoTrimError::InvalidChordWindow(
            window_ticks,
            MAX_CHORD_ONSET_WINDOW_TICKS,
        ));
    }
    let mut groups: BTreeMap<u16, Vec<&MidiNoteEvent>> = BTreeMap::new();
    for note in notes {
        groups
            .entry(compute_group_key(note, grouping))
            .or_default()
            .push(note);
    }
    let mut clusters = Vec::new();
    for (group_key, mut g_notes) in groups {
        g_notes.sort_by_key(|n| n.sort_key());
        let mut idx = 0;
        while idx < g_notes.len() {
            let earliest = g_notes[idx].start_tick;
            let mut latest = earliest;
            let mut starts = vec![earliest];
            let mut note_ids = vec![g_notes[idx].note_id];
            let mut pitches = BTreeSet::from([g_notes[idx].pitch]);
            let mut scan = idx + 1;
            while scan < g_notes.len()
                && g_notes[scan].start_tick.saturating_sub(earliest) <= window_ticks
            {
                let c = g_notes[scan];
                latest = c.start_tick;
                starts.push(c.start_tick);
                note_ids.push(c.note_id);
                pitches.insert(c.pitch);
                scan += 1;
            }
            clusters.push(ChordCluster {
                cluster_id: clusters.len(),
                group_key,
                earliest_start_tick: earliest,
                latest_start_tick: latest,
                anchor_tick: compute_cluster_anchor(&starts, anchor),
                note_ids,
                pitches,
                span_ticks: latest.saturating_sub(earliest),
            });
            idx = scan;
        }
    }
    Ok(clusters)
}

#[derive(Debug, Clone)]
struct WorkingNote {
    original: MidiNoteEvent,
    current: MidiNoteEvent,
    in_scope: bool,
    dropped: bool,
    target_next_note_id: Option<u64>,
    micro_overlap_applied_ticks: u64,
    reasons: Vec<NoteEditReason>,
}

impl WorkingNote {
    fn push_reason(&mut self, reason: NoteEditReason) {
        if !self.reasons.contains(&reason) {
            self.reasons.push(reason);
        }
    }
}

struct PassCtx<'a> {
    cfg: &'a LegatoOverlapConfig,
    guards: usize,
    same_pitch: usize,
    clip_clamps: usize,
}

impl<'a> PassCtx<'a> {
    fn new(cfg: &'a LegatoOverlapConfig) -> Self {
        Self {
            cfg,
            guards: 0,
            same_pitch: 0,
            clip_clamps: 0,
        }
    }

    fn apply_duration(
        &mut self,
        w: &mut WorkingNote,
        new_start: Option<u64>,
        proposed: u64,
    ) -> Result<(), LegatoTrimError> {
        let min_d = self.cfg.min_note_duration_ticks;
        if proposed >= min_d {
            if let Some(s) = new_start {
                w.current.start_tick = s;
            }
            w.current.duration_ticks = proposed;
            return Ok(());
        }
        self.guards += 1;
        match self.cfg.min_duration_policy {
            MinDurationGuardPolicy::ClampToMinDuration => {
                if let Some(s) = new_start {
                    w.current.start_tick = s;
                }
                w.current.duration_ticks = min_d;
                w.push_reason(NoteEditReason::MinDurationClamped);
                Ok(())
            }
            MinDurationGuardPolicy::DropTooShort => {
                w.current.duration_ticks = 0;
                w.dropped = true;
                w.push_reason(NoteEditReason::DroppedBelowMinDuration);
                Ok(())
            }
            MinDurationGuardPolicy::PreserveOriginal => {
                w.current.start_tick = w.original.start_tick;
                w.current.duration_ticks = w.original.duration_ticks;
                w.push_reason(NoteEditReason::PreservedDueToMinDurationGuard);
                Ok(())
            }
            MinDurationGuardPolicy::FailOnCollapse => Err(
                LegatoTrimError::DurationCollapseRejected(w.current.note_id, proposed, min_d),
            ),
        }
    }
}

fn select_nearest_pitch(pitches: &BTreeSet<u8>, ref_pitch: u8) -> u8 {
    pitches
        .iter()
        .copied()
        .min_by_key(|&p| (p.abs_diff(ref_pitch), p))
        .map_or(ref_pitch, |p| p)
}

fn resolve_legato_target(
    work: &[WorkingNote],
    g_idx: &[usize],
    pos: usize,
    note_cl: &BTreeMap<u64, usize>,
    cl_map: &BTreeMap<usize, &ChordCluster>,
    g_cls: &[usize],
    mode: LegatoMode,
) -> Option<(u64, u64, u8)> {
    let curr = &work[g_idx[pos]].current;
    let mut tail = g_idx.iter().skip(pos + 1).map(|&i| &work[i].current);
    match mode {
        LegatoMode::Disabled => None,
        LegatoMode::Monophonic => tail
            .find(|c| c.start_tick > curr.start_tick)
            .map(|c| (c.start_tick, c.note_id, c.pitch)),
        LegatoMode::SamePitchOnly => tail
            .find(|c| c.pitch == curr.pitch && c.start_tick > curr.start_tick)
            .map(|c| (c.start_tick, c.note_id, c.pitch)),
        LegatoMode::PerVoiceLane => tail
            .find(|c| c.voice_lane == curr.voice_lane && c.start_tick > curr.start_tick)
            .map(|c| (c.start_tick, c.note_id, c.pitch)),
        LegatoMode::PolyphonicChordAware => {
            let cid = *note_cl.get(&curr.note_id)?;
            let cpos = g_cls.iter().position(|&id| id == cid)?;
            let next_cl = cl_map.get(g_cls.get(cpos + 1)?)?;
            if next_cl.anchor_tick <= curr.start_tick {
                return None;
            }
            Some((
                next_cl.anchor_tick,
                *next_cl.note_ids.first()?,
                select_nearest_pitch(&next_cl.pitches, curr.pitch),
            ))
        }
    }
}

fn apply_legato_pass(
    work: &mut [WorkingNote],
    groups: &BTreeMap<u16, Vec<usize>>,
    clusters: &[ChordCluster],
    ctx: &mut PassCtx<'_>,
) -> Result<(), LegatoTrimError> {
    if ctx.cfg.legato_mode == LegatoMode::Disabled {
        return Ok(());
    }
    let mut note_cl = BTreeMap::new();
    let mut cl_map = BTreeMap::new();
    let mut g_clusters: BTreeMap<u16, Vec<usize>> = BTreeMap::new();
    for cl in clusters {
        cl_map.insert(cl.cluster_id, cl);
        g_clusters
            .entry(cl.group_key)
            .or_default()
            .push(cl.cluster_id);
        for &nid in &cl.note_ids {
            note_cl.insert(nid, cl.cluster_id);
        }
    }
    for (g_key, g_idx) in groups {
        let g_cls = g_clusters.get(g_key).map_or(&[][..], Vec::as_slice);
        for pos in 0..g_idx.len() {
            let idx = g_idx[pos];
            if !work[idx].in_scope || work[idx].dropped {
                continue;
            }
            let Some((t_tick, t_id, t_pitch)) = resolve_legato_target(
                work,
                g_idx,
                pos,
                &note_cl,
                &cl_map,
                g_cls,
                ctx.cfg.legato_mode,
            ) else {
                continue;
            };
            let curr_start = work[idx].current.start_tick;
            let curr_end = work[idx].current.end_tick_saturating();
            let use_micro = ctx.cfg.micro_overlap_ticks > 0
                && ctx.cfg.micro_overlap_mode.permits_transition(
                    work[idx].current.pitch,
                    t_pitch,
                    ctx.cfg.forbid_same_pitch_micro_overlap,
                );
            let desired_end = if use_micro {
                t_tick.saturating_add(ctx.cfg.micro_overlap_ticks)
            } else {
                t_tick.saturating_sub(ctx.cfg.min_gap_ticks)
            };

            if curr_end < desired_end {
                let gap = t_tick.saturating_sub(curr_end);
                if ctx.cfg.max_legato_gap_ticks.is_some_and(|m| gap > m) {
                    continue;
                }
                let new_dur = desired_end.saturating_sub(curr_start);
                if new_dur > work[idx].current.duration_ticks {
                    work[idx].current.duration_ticks = new_dur;
                    work[idx].target_next_note_id = Some(t_id);
                    if use_micro {
                        work[idx].micro_overlap_applied_ticks = ctx.cfg.micro_overlap_ticks;
                        work[idx].push_reason(NoteEditReason::LegatoExtendedWithMicroOverlap);
                    } else {
                        work[idx].push_reason(NoteEditReason::LegatoExtended);
                    }
                }
            } else if curr_end > desired_end && !ctx.cfg.preserve_longer_sustained_tails {
                ctx.apply_duration(&mut work[idx], None, desired_end.saturating_sub(curr_start))?;
                if !work[idx].dropped {
                    work[idx].target_next_note_id = Some(t_id);
                    if use_micro {
                        work[idx].micro_overlap_applied_ticks = ctx.cfg.micro_overlap_ticks;
                        work[idx].push_reason(NoteEditReason::LegatoExtendedWithMicroOverlap);
                    } else {
                        work[idx].push_reason(NoteEditReason::MonophonicTailTrimmed);
                    }
                }
            }
        }
    }
    Ok(())
}

fn apply_same_pitch_trim_pass(
    work: &mut [WorkingNote],
    ctx: &mut PassCtx<'_>,
) -> Result<(), LegatoTrimError> {
    let mut lanes: BTreeMap<(u16, u8), Vec<usize>> = BTreeMap::new();
    for (idx, w) in work.iter().enumerate() {
        if !w.dropped {
            lanes
                .entry((
                    compute_group_key(&w.current, ctx.cfg.channel_grouping),
                    w.current.pitch,
                ))
                .or_default()
                .push(idx);
        }
    }
    for (_, mut indices) in lanes {
        indices.sort_by_key(|&i| work[i].current.sort_key());
        let mut i = 0;
        while i + 1 < indices.len() {
            let p_idx = indices[i];
            if work[p_idx].dropped {
                i += 1;
                continue;
            }
            let mut j = i + 1;
            while j < indices.len() && work[indices[j]].dropped {
                j += 1;
            }
            if j >= indices.len() {
                break;
            }
            let n_idx = indices[j];
            if !work[p_idx].in_scope && !work[n_idx].in_scope {
                i = j;
                continue;
            }
            let p_end = work[p_idx].current.end_tick_saturating();
            let n_start = work[n_idx].current.start_tick;
            let limit = n_start.saturating_sub(ctx.cfg.min_gap_ticks);
            let is_ov = p_end > n_start;
            if p_end <= limit {
                i = j;
                continue;
            }
            let prefer_prev = match ctx.cfg.same_pitch_trim_policy {
                SamePitchTrimPolicy::KeepEarlierShortenFirst => true,
                SamePitchTrimPolicy::TrimLaterStart => false,
                SamePitchTrimPolicy::KeepHigherVelocity => {
                    work[p_idx].current.velocity < work[n_idx].current.velocity
                }
                SamePitchTrimPolicy::KeepLongerNote => {
                    work[p_idx].current.duration_ticks < work[n_idx].current.duration_ticks
                }
                SamePitchTrimPolicy::RejectOnOverlap => {
                    return Err(LegatoTrimError::SamePitchCollisionUnresolved(
                        work[p_idx].current.note_id,
                        work[n_idx].current.note_id,
                        work[p_idx].current.pitch,
                        work[p_idx].current.channel,
                    ));
                }
            };
            if (prefer_prev && work[p_idx].in_scope) || (!prefer_prev && !work[n_idx].in_scope) {
                let proposed = limit.saturating_sub(work[p_idx].current.start_tick);
                ctx.apply_duration(&mut work[p_idx], None, proposed)?;
                if !work[p_idx].dropped {
                    work[p_idx].push_reason(if is_ov {
                        NoteEditReason::SamePitchOverlapTrimmed
                    } else {
                        NoteEditReason::MinGapEnforced
                    });
                }
            } else {
                let floor = p_end.saturating_add(ctx.cfg.min_gap_ticks);
                let proposed = work[n_idx]
                    .current
                    .end_tick_saturating()
                    .saturating_sub(floor);
                ctx.apply_duration(&mut work[n_idx], Some(floor), proposed)?;
                if !work[n_idx].dropped {
                    work[n_idx].push_reason(NoteEditReason::SamePitchStartTrimmed);
                }
            }
            if is_ov {
                ctx.same_pitch += 1;
            }
            i = j;
        }
    }
    Ok(())
}

fn apply_clip_boundary_pass(
    work: &mut [WorkingNote],
    groups: &BTreeMap<u16, Vec<usize>>,
    ctx: &mut PassCtx<'_>,
) -> Result<(), LegatoTrimError> {
    let Some(clip_end) = ctx.cfg.clip_boundary.clip_end_tick() else {
        return Ok(());
    };
    if matches!(
        ctx.cfg.clip_boundary,
        ClipBoundaryPolicy::ExtendLastNoteToClipEnd(_)
    ) && ctx.cfg.legato_mode != LegatoMode::Disabled
    {
        for g_idx in groups.values() {
            let Some(last_start) = g_idx
                .iter()
                .filter(|&&i| !work[i].dropped && work[i].in_scope)
                .map(|&i| work[i].current.start_tick)
                .max()
            else {
                continue;
            };
            for &idx in g_idx {
                let w = &mut work[idx];
                if !w.dropped
                    && w.in_scope
                    && w.current.start_tick < clip_end
                    && last_start.saturating_sub(w.current.start_tick)
                        <= ctx.cfg.chord_onset_window_ticks
                {
                    let end = w.current.end_tick_saturating();
                    if end < clip_end
                        && ctx
                            .cfg
                            .max_legato_gap_ticks
                            .is_none_or(|m| clip_end - end <= m)
                    {
                        w.current.duration_ticks = clip_end - w.current.start_tick;
                        w.push_reason(NoteEditReason::ExtendedToClipEnd);
                    }
                }
            }
        }
    }
    for w in work.iter_mut() {
        if !w.dropped && w.in_scope && w.current.end_tick_saturating() > clip_end {
            let proposed = clip_end.saturating_sub(w.current.start_tick);
            ctx.apply_duration(w, None, proposed)?;
            if !w.dropped {
                w.push_reason(NoteEditReason::ClipBoundaryClamped);
            }
            ctx.clip_clamps += 1;
        }
    }
    Ok(())
}

pub fn verify_post_trim_invariants(
    notes: &[MidiNoteEvent],
    config: &LegatoOverlapConfig,
) -> PostTrimInvariantReport {
    let mut violations_zh = Vec::new();
    let (mut same_ov, mut gap_v, mut sub_min, mut clip_v) = (0, 0, 0, 0);
    let clip_end = config.clip_boundary.clip_end_tick();
    let mut lanes: BTreeMap<(u16, u8), Vec<&MidiNoteEvent>> = BTreeMap::new();

    for n in notes {
        lanes
            .entry((compute_group_key(n, config.channel_grouping), n.pitch))
            .or_default()
            .push(n);
        if !config.scope.matches(n) {
            continue;
        }
        if n.duration_ticks < config.min_note_duration_ticks {
            sub_min += 1;
            violations_zh.push(format!(
                "音符 {} 时值 {} 低于最小阈值 {}",
                n.note_id, n.duration_ticks, config.min_note_duration_ticks
            ));
        }
        if let Some(lim) = clip_end
            && n.end_tick_saturating() > lim
        {
            clip_v += 1;
            violations_zh.push(format!(
                "音符 {} 结束 {} 超出边界 {}",
                n.note_id,
                n.end_tick_saturating(),
                lim
            ));
        }
    }
    for (_, mut lane) in lanes {
        lane.sort_by_key(|n| n.sort_key());
        for pair in lane.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            if !config.scope.matches(a) && !config.scope.matches(b) {
                continue;
            }
            let a_end = a.end_tick_saturating();
            if a_end > b.start_tick {
                same_ov += 1;
                violations_zh.push(format!(
                    "通道 {} 音高 {} 存在同音高重叠：{} 与 {}",
                    a.channel, a.pitch, a.note_id, b.note_id
                ));
            } else if config.min_gap_ticks > 0 && b.start_tick - a_end < config.min_gap_ticks {
                gap_v += 1;
                violations_zh.push(format!(
                    "通道 {} 音高 {} 音符 {} 与 {} 间隙不足",
                    a.channel, a.pitch, a.note_id, b.note_id
                ));
            }
        }
    }
    PostTrimInvariantReport {
        passed: same_ov == 0 && gap_v == 0 && sub_min == 0 && clip_v == 0,
        remaining_same_pitch_overlaps: same_ov,
        same_pitch_gap_violations: gap_v,
        sub_min_duration_notes: sub_min,
        clip_boundary_violations: clip_v,
        violations_zh,
    }
}

pub fn plan_legato_and_overlap_trim(
    notes: &[MidiNoteEvent],
    config: &LegatoOverlapConfig,
) -> Result<LegatoOverlapPlan, LegatoTrimError> {
    config.validate()?;
    validate_note_stream(notes)?;
    let mut original_sorted = notes.to_vec();
    original_sorted.sort_by_key(MidiNoteEvent::sort_key);
    let clusters = detect_chord_clusters(
        &original_sorted,
        config.channel_grouping,
        config.chord_onset_window_ticks,
        config.chord_anchor,
    )?;

    let mut work: Vec<WorkingNote> = original_sorted
        .iter()
        .map(|n| {
            let in_scope = config.scope.matches(n);
            WorkingNote {
                original: n.clone(),
                current: n.clone(),
                in_scope,
                dropped: false,
                target_next_note_id: None,
                micro_overlap_applied_ticks: 0,
                reasons: if in_scope {
                    Vec::new()
                } else {
                    vec![NoteEditReason::SkippedOutOfScope]
                },
            }
        })
        .collect();

    let mut groups: BTreeMap<u16, Vec<usize>> = BTreeMap::new();
    for (idx, w) in work.iter().enumerate() {
        groups
            .entry(compute_group_key(&w.current, config.channel_grouping))
            .or_default()
            .push(idx);
    }

    let mut ctx = PassCtx::new(config);
    apply_legato_pass(&mut work, &groups, &clusters, &mut ctx)?;
    apply_same_pitch_trim_pass(&mut work, &mut ctx)?;
    apply_clip_boundary_pass(&mut work, &groups, &mut ctx)?;

    let mut resulting_notes = Vec::with_capacity(work.len());
    let mut edits = BTreeMap::new();
    let mut summary = LegatoOverlapSummary {
        total_input_notes: work.len(),
        chord_clusters_detected: clusters.len(),
        multi_note_chords_detected: clusters.iter().filter(|c| c.is_chord()).count(),
        same_pitch_overlaps_resolved: ctx.same_pitch,
        min_duration_guards_triggered: ctx.guards,
        clip_boundary_clamps: ctx.clip_clamps,
        ..LegatoOverlapSummary::default()
    };

    for mut w in work {
        if w.in_scope {
            summary.in_scope_notes += 1;
        }
        if w.reasons.is_empty() {
            w.reasons.push(NoteEditReason::Unchanged);
        }
        if w.dropped {
            summary.dropped_notes += 1;
            summary.total_ticks_trimmed = summary
                .total_ticks_trimmed
                .saturating_add(w.original.duration_ticks);
        } else {
            if w.current.duration_ticks > w.original.duration_ticks {
                summary.extended_notes += 1;
                summary.total_ticks_extended = summary
                    .total_ticks_extended
                    .saturating_add(w.current.duration_ticks - w.original.duration_ticks);
            } else if w.current.duration_ticks < w.original.duration_ticks {
                summary.trimmed_notes += 1;
                summary.total_ticks_trimmed = summary
                    .total_ticks_trimmed
                    .saturating_add(w.original.duration_ticks - w.current.duration_ticks);
            }
            if w.micro_overlap_applied_ticks > 0 {
                summary.micro_overlap_glides_triggered += 1;
            }
            resulting_notes.push(w.current.clone());
        }
        edits.insert(
            w.original.note_id,
            NoteEditRecord {
                note_id: w.original.note_id,
                original_start_tick: w.original.start_tick,
                original_duration_ticks: w.original.duration_ticks,
                new_start_tick: w.current.start_tick,
                new_duration_ticks: w.current.duration_ticks,
                dropped: w.dropped,
                target_next_note_id: w.target_next_note_id,
                micro_overlap_applied_ticks: w.micro_overlap_applied_ticks,
                reasons: w.reasons,
            },
        );
    }

    resulting_notes.sort_by_key(MidiNoteEvent::sort_key);
    let invariants = verify_post_trim_invariants(&resulting_notes, config);

    Ok(LegatoOverlapPlan {
        config: config.clone(),
        original_notes: original_sorted,
        resulting_notes,
        edits,
        clusters,
        summary,
        invariants,
    })
}

pub fn apply_legato_overlap_plan(plan: &LegatoOverlapPlan) -> Vec<MidiNoteEvent> {
    plan.resulting_notes.clone()
}

#[derive(Debug, Clone)]
pub struct LegatoOverlapSession {
    notes: Vec<MidiNoteEvent>,
    config: LegatoOverlapConfig,
    undo_stack: Vec<(Vec<MidiNoteEvent>, LegatoOverlapConfig, u64)>,
    redo_stack: Vec<(Vec<MidiNoteEvent>, LegatoOverlapConfig, u64)>,
    max_history: usize,
    revision: u64,
}

impl LegatoOverlapSession {
    pub fn new(
        mut notes: Vec<MidiNoteEvent>,
        config: LegatoOverlapConfig,
    ) -> Result<Self, LegatoTrimError> {
        config.validate()?;
        validate_note_stream(&notes)?;
        notes.sort_by_key(MidiNoteEvent::sort_key);
        Ok(Self {
            notes,
            config,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_history: DEFAULT_MAX_HISTORY,
            revision: 0,
        })
    }

    pub fn notes(&self) -> &[MidiNoteEvent] {
        &self.notes
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn preview_plan(&self) -> Result<LegatoOverlapPlan, LegatoTrimError> {
        plan_legato_and_overlap_trim(&self.notes, &self.config)
    }

    pub fn commit_plan(&mut self) -> Result<LegatoOverlapPlan, LegatoTrimError> {
        let plan = plan_legato_and_overlap_trim(&self.notes, &self.config)?;
        if self.undo_stack.len() >= self.max_history {
            self.undo_stack.remove(0);
        }
        self.undo_stack
            .push((self.notes.clone(), self.config.clone(), self.revision));
        self.notes = apply_legato_overlap_plan(&plan);
        self.revision += 1;
        self.redo_stack.clear();
        Ok(plan)
    }

    pub fn undo(&mut self) -> Result<u64, LegatoTrimError> {
        let Some((notes, cfg, rev)) = self.undo_stack.pop() else {
            return Err(LegatoTrimError::HistoryUndoUnavailable);
        };
        self.redo_stack
            .push((self.notes.clone(), self.config.clone(), self.revision));
        self.notes = notes;
        self.config = cfg;
        self.revision = rev;
        Ok(self.revision)
    }

    pub fn redo(&mut self) -> Result<u64, LegatoTrimError> {
        let Some((notes, cfg, rev)) = self.redo_stack.pop() else {
            return Err(LegatoTrimError::HistoryRedoUnavailable);
        };
        self.undo_stack
            .push((self.notes.clone(), self.config.clone(), self.revision));
        self.notes = notes;
        self.config = cfg;
        self.revision = rev;
        Ok(self.revision)
    }
}

pub fn quick_force_legato_monophonic(
    notes: &[MidiNoteEvent],
    min_gap_ticks: u64,
    max_gap_ticks: Option<u64>,
) -> Result<LegatoOverlapPlan, LegatoTrimError> {
    let mut cfg = LegatoOverlapConfig::from_preset(LegatoTrimPreset::StrictMonophonicLead);
    cfg.min_gap_ticks = min_gap_ticks;
    cfg.max_legato_gap_ticks = max_gap_ticks;
    plan_legato_and_overlap_trim(notes, &cfg)
}

pub fn quick_polyphonic_chord_legato(
    notes: &[MidiNoteEvent],
    chord_window_ticks: u64,
    min_gap_ticks: u64,
) -> Result<LegatoOverlapPlan, LegatoTrimError> {
    let mut cfg = LegatoOverlapConfig::from_preset(LegatoTrimPreset::PolyphonicPianoChordSafe);
    cfg.chord_onset_window_ticks = chord_window_ticks;
    cfg.min_gap_ticks = min_gap_ticks;
    plan_legato_and_overlap_trim(notes, &cfg)
}

pub fn quick_same_pitch_overlap_cleanup(
    notes: &[MidiNoteEvent],
    min_gap_ticks: u64,
    policy: SamePitchTrimPolicy,
) -> Result<LegatoOverlapPlan, LegatoTrimError> {
    let mut cfg = LegatoOverlapConfig::from_preset(LegatoTrimPreset::SamePitchCleanupOnly);
    cfg.min_gap_ticks = min_gap_ticks;
    cfg.same_pitch_trim_policy = policy;
    plan_legato_and_overlap_trim(notes, &cfg)
}

pub fn quick_portamento_micro_overlap_legato(
    notes: &[MidiNoteEvent],
    micro_overlap_ticks: u64,
    max_semitones: u8,
) -> Result<LegatoOverlapPlan, LegatoTrimError> {
    let mut cfg = LegatoOverlapConfig::from_preset(LegatoTrimPreset::SynthPortamentoGlide);
    cfg.micro_overlap_ticks = micro_overlap_ticks;
    cfg.micro_overlap_mode = MicroOverlapMode::WithinSemitoneRange(max_semitones);
    plan_legato_and_overlap_trim(notes, &cfg)
}

#[cfg(test)]
mod tests;
