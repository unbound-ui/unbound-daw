use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_BASE_SPLIT_PITCH: u8 = 60;
const DEFAULT_MIN_SPLIT_PITCH: u8 = 52;
const DEFAULT_MAX_SPLIT_PITCH: u8 = 68;
const DEFAULT_HYSTERESIS_SEMITONES: u8 = 3;
const DEFAULT_COMFORTABLE_SPAN: u8 = 12;
const DEFAULT_HARD_SPAN_LIMIT: u8 = 16;
const DEFAULT_PPQ: u64 = 960;
const DEFAULT_STAFF_SPACE_MM: f64 = 1.75;
const DEFAULT_STAFF_LINES: u8 = 5;
const DEFAULT_INTER_STAFF_GAP_SP: f64 = 6.5;
const DEFAULT_SLOPE_MIN: f64 = -0.25;
const DEFAULT_SLOPE_MAX: f64 = 0.25;
const DEFAULT_BEAM_THICKNESS_SP: f64 = 0.50;
const DEFAULT_SECONDARY_BEAM_GAP_SP: f64 = 0.75;
const DEFAULT_MIN_STEM_LENGTH_SP: f64 = 2.50;
const DEFAULT_MAX_STEM_LENGTH_SP: f64 = 7.50;
const DEFAULT_CROSS_STAFF_EXTENSION_SP: f64 = 1.25;
const DEFAULT_CENTERED_BEAM_MARGIN_SP: f64 = 0.75;
const DEFAULT_HOOK_LENGTH_SP: f64 = 1.25;
const DEFAULT_NOTEHEAD_HALF_HEIGHT_SP: f64 = 0.50;
const DEFAULT_STEM_OFFSET_SP: f64 = 0.55;
const EPSILON: f64 = 1e-6;
const MIDI_MIN_PITCH: u8 = 0;
const MIDI_MAX_PITCH: u8 = 127;
const TREBLE_TOP_LINE_DIATONIC_FROM_C4: i32 = 10;
const BASS_TOP_LINE_DIATONIC_FROM_C4: i32 = -2;
const DIATONIC_STEPS_PER_OCTAVE: i32 = 7;
const MAX_PIVOT_ITERATIONS: usize = 12;

#[derive(Debug, Clone, PartialEq)]
pub enum PianoSplitError {
    EmptyInput,
    InvalidPitchRange {
        note_id: u64,
        pitch: u8,
    },
    InvalidDuration {
        note_id: u64,
        duration_ticks: u64,
    },
    DuplicateNoteId {
        note_id: u64,
    },
    InvalidSplitBounds {
        min_pitch: u8,
        base_pitch: u8,
        max_pitch: u8,
    },
    InvalidSpanBounds {
        comfortable: u8,
        hard_limit: u8,
    },
    InvalidSlopeBounds {
        min_slope: f64,
        max_slope: f64,
    },
    InvalidStemBounds {
        min_len: f64,
        max_len: f64,
    },
    InvalidGeometry {
        reason: String,
    },
    InvalidParameter {
        name: String,
        reason: String,
    },
    ConflictingOverride {
        note_id: u64,
        reason: String,
    },
    MissingNoteReference {
        note_id: u64,
    },
    EmptyBeamGroup {
        group_id: u64,
    },
    NonFiniteValue {
        field: String,
    },
}

impl fmt::Display for PianoSplitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInput => write!(f, "钢琴音符输入序列为空，无法执行声部切分与跨谱表排梁"),
            Self::InvalidPitchRange { note_id, pitch } => {
                write!(
                    f,
                    "音符 {note_id} 的 MIDI 音高 {pitch} 超出合法范围 0..=127"
                )
            }
            Self::InvalidDuration {
                note_id,
                duration_ticks,
            } => write!(
                f,
                "音符 {note_id} 的时值 {duration_ticks} ticks 非法，必须大于 0"
            ),
            Self::DuplicateNoteId { note_id } => {
                write!(f, "检测到重复音符标识 {note_id}，请确保每个音符标识唯一")
            }
            Self::InvalidSplitBounds {
                min_pitch,
                base_pitch,
                max_pitch,
            } => write!(
                f,
                "切分点音高边界非法：下限 {min_pitch}、基准 {base_pitch}、上限 {max_pitch} 必须满足 下限 <= 基准 <= 上限 且在 0..=127 内"
            ),
            Self::InvalidSpanBounds {
                comfortable,
                hard_limit,
            } => write!(
                f,
                "手距跨度边界非法：舒适跨度 {comfortable} 与硬上限 {hard_limit} 必须满足 1 <= 舒适跨度 <= 硬上限"
            ),
            Self::InvalidSlopeBounds {
                min_slope,
                max_slope,
            } => write!(
                f,
                "符杠斜率钳位边界非法：最小值 {min_slope:.3} 与最大值 {max_slope:.3} 必须有限且满足 最小值 <= 0 <= 最大值"
            ),
            Self::InvalidStemBounds { min_len, max_len } => write!(
                f,
                "符干长度边界非法：最短 {min_len:.3} sp 与最长 {max_len:.3} sp 必须为正有限值且满足 最短 <= 最长"
            ),
            Self::InvalidGeometry { reason } => write!(f, "大谱表几何参数非法：{reason}"),
            Self::InvalidParameter { name, reason } => write!(f, "参数「{name}」非法：{reason}"),
            Self::ConflictingOverride { note_id, reason } => {
                write!(f, "音符 {note_id} 的强制归属覆盖存在冲突：{reason}")
            }
            Self::MissingNoteReference { note_id } => {
                write!(f, "引用的音符标识 {note_id} 不存在于当前乐谱集合中")
            }
            Self::EmptyBeamGroup { group_id } => {
                write!(f, "符杠分组 {group_id} 不包含任何音符")
            }
            Self::NonFiniteValue { field } => {
                write!(f, "数值字段「{field}」包含 NaN 或无穷大，已拒绝计算")
            }
        }
    }
}

impl Error for PianoSplitError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StaffSide {
    Treble,
    Bass,
}

impl StaffSide {
    pub fn code(self) -> u8 {
        match self {
            Self::Treble => 0,
            Self::Bass => 1,
        }
    }

    pub fn label_cn(self) -> &'static str {
        match self {
            Self::Treble => "高音谱表",
            Self::Bass => "低音谱表",
        }
    }

    pub fn opposite(self) -> Self {
        match self {
            Self::Treble => Self::Bass,
            Self::Bass => Self::Treble,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HandAssignment {
    RightHand,
    LeftHand,
}

impl HandAssignment {
    pub fn code(self) -> u8 {
        match self {
            Self::RightHand => 0,
            Self::LeftHand => 1,
        }
    }

    pub fn label_cn(self) -> &'static str {
        match self {
            Self::RightHand => "右手",
            Self::LeftHand => "左手",
        }
    }

    pub fn default_staff(self) -> StaffSide {
        match self {
            Self::RightHand => StaffSide::Treble,
            Self::LeftHand => StaffSide::Bass,
        }
    }

    pub fn opposite(self) -> Self {
        match self {
            Self::RightHand => Self::LeftHand,
            Self::LeftHand => Self::RightHand,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StemDirection {
    Up,
    Down,
}

impl StemDirection {
    pub fn sign(self) -> f64 {
        match self {
            Self::Up => -1.0,
            Self::Down => 1.0,
        }
    }

    pub fn label_cn(self) -> &'static str {
        match self {
            Self::Up => "朝上",
            Self::Down => "朝下",
        }
    }

    pub fn opposite(self) -> Self {
        match self {
            Self::Up => Self::Down,
            Self::Down => Self::Up,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BeamLevel {
    Primary,
    Secondary,
    Tertiary,
    Quaternary,
}

impl BeamLevel {
    pub fn index(self) -> u8 {
        match self {
            Self::Primary => 1,
            Self::Secondary => 2,
            Self::Tertiary => 3,
            Self::Quaternary => 4,
        }
    }

    pub fn from_index(idx: u8) -> Option<Self> {
        match idx {
            1 => Some(Self::Primary),
            2 => Some(Self::Secondary),
            3 => Some(Self::Tertiary),
            4 => Some(Self::Quaternary),
            _ => None,
        }
    }

    pub fn label_cn(self) -> &'static str {
        match self {
            Self::Primary => "主符杠",
            Self::Secondary => "次符杠",
            Self::Tertiary => "三阶符杠",
            Self::Quaternary => "四阶符杠",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BeamAnchorSide {
    CenterBetweenStaves,
    AboveTreble,
    BelowBass,
    InsideTreble,
    InsideBass,
}

impl BeamAnchorSide {
    pub fn label_cn(self) -> &'static str {
        match self {
            Self::CenterBetweenStaves => "大谱表中央",
            Self::AboveTreble => "高音谱表上方",
            Self::BelowBass => "低音谱表下方",
            Self::InsideTreble => "高音谱表内部",
            Self::InsideBass => "低音谱表内部",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitRuleReason {
    DynamicPivot,
    HysteresisPreserved,
    SpanPenaltyAdjusted,
    UserForcedOverride,
    ChordCentroidBound,
    VoiceContinuity,
    TieChainInherited,
}

impl SplitRuleReason {
    pub fn label_cn(self) -> &'static str {
        match self {
            Self::DynamicPivot => "动态切分点判定",
            Self::HysteresisPreserved => "滞回带保持",
            Self::SpanPenaltyAdjusted => "手距跨度惩罚调整",
            Self::UserForcedOverride => "用户强制归属覆盖",
            Self::ChordCentroidBound => "和弦质心绑定",
            Self::VoiceContinuity => "声部连续性引导",
            Self::TieChainInherited => "延音线链继承",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverrideSource {
    None,
    UserHand,
    UserStaff,
    UserStem,
    ScoreAnnotation,
}

impl OverrideSource {
    pub fn label_cn(self) -> &'static str {
        match self {
            Self::None => "无覆盖",
            Self::UserHand => "手动指定手部",
            Self::UserStaff => "手动指定谱表",
            Self::UserStem => "手动指定符干",
            Self::ScoreAnnotation => "乐谱标记导入",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ValidationSeverity {
    Info,
    Warning,
    Error,
}

impl ValidationSeverity {
    pub fn label_cn(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
            Self::Error => "错误",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PianoNoteEvent {
    pub note_id: u64,
    pub onset_tick: u64,
    pub duration_ticks: u64,
    pub midi_pitch: u8,
    pub velocity: u8,
    pub voice_hint: Option<u8>,
    pub chord_group_id: Option<u64>,
    pub is_tied_continuation: bool,
    pub tied_from_note_id: Option<u64>,
    pub beam_group_id: Option<u64>,
    pub x_position_sp: Option<f64>,
    pub beam_level_count: u8,
}

impl PianoNoteEvent {
    pub fn new(note_id: u64, onset_tick: u64, duration_ticks: u64, midi_pitch: u8) -> Self {
        Self {
            note_id,
            onset_tick,
            duration_ticks,
            midi_pitch,
            velocity: 80,
            voice_hint: None,
            chord_group_id: None,
            is_tied_continuation: false,
            tied_from_note_id: None,
            beam_group_id: None,
            x_position_sp: None,
            beam_level_count: 1,
        }
    }

    pub fn with_velocity(mut self, velocity: u8) -> Self {
        self.velocity = velocity;
        self
    }

    pub fn with_voice_hint(mut self, voice_hint: u8) -> Self {
        self.voice_hint = Some(voice_hint);
        self
    }

    pub fn with_chord_group(mut self, chord_group_id: u64) -> Self {
        self.chord_group_id = Some(chord_group_id);
        self
    }

    pub fn with_tie_from(mut self, previous_note_id: u64) -> Self {
        self.is_tied_continuation = true;
        self.tied_from_note_id = Some(previous_note_id);
        self
    }

    pub fn with_beam_group(mut self, beam_group_id: u64, x_sp: f64, beam_levels: u8) -> Self {
        self.beam_group_id = Some(beam_group_id);
        self.x_position_sp = Some(x_sp);
        self.beam_level_count = beam_levels.clamp(1, 4);
        self
    }

    pub fn end_tick(&self) -> u64 {
        self.onset_tick.saturating_add(self.duration_ticks)
    }

    pub fn validate(&self) -> Result<(), PianoSplitError> {
        if self.midi_pitch > MIDI_MAX_PITCH {
            return Err(PianoSplitError::InvalidPitchRange {
                note_id: self.note_id,
                pitch: self.midi_pitch,
            });
        }
        if self.duration_ticks == 0 {
            return Err(PianoSplitError::InvalidDuration {
                note_id: self.note_id,
                duration_ticks: self.duration_ticks,
            });
        }
        if let Some(x) = self.x_position_sp
            && !x.is_finite()
        {
            return Err(PianoSplitError::NonFiniteValue {
                field: format!("note[{}].x_position_sp", self.note_id),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ForcedAssignmentOverride {
    pub note_id: u64,
    pub forced_hand: Option<HandAssignment>,
    pub forced_staff: Option<StaffSide>,
    pub forced_stem: Option<StemDirection>,
    pub forced_voice: Option<u8>,
    pub source: OverrideSource,
    pub lock_across_ties: bool,
}

impl ForcedAssignmentOverride {
    pub fn for_hand(note_id: u64, hand: HandAssignment) -> Self {
        Self {
            note_id,
            forced_hand: Some(hand),
            forced_staff: None,
            forced_stem: None,
            forced_voice: None,
            source: OverrideSource::UserHand,
            lock_across_ties: true,
        }
    }

    pub fn for_staff(note_id: u64, staff: StaffSide) -> Self {
        Self {
            note_id,
            forced_hand: None,
            forced_staff: Some(staff),
            forced_stem: None,
            forced_voice: None,
            source: OverrideSource::UserStaff,
            lock_across_ties: true,
        }
    }

    pub fn with_stem(mut self, stem: StemDirection) -> Self {
        self.forced_stem = Some(stem);
        self
    }

    pub fn with_voice(mut self, voice: u8) -> Self {
        self.forced_voice = Some(voice);
        self
    }

    pub fn with_staff(mut self, staff: StaffSide) -> Self {
        self.forced_staff = Some(staff);
        self
    }

    pub fn with_source(mut self, source: OverrideSource) -> Self {
        self.source = source;
        self
    }

    pub fn with_tie_lock(mut self, lock_across_ties: bool) -> Self {
        self.lock_across_ties = lock_across_ties;
        self
    }

    pub fn validate(&self) -> Result<(), PianoSplitError> {
        if let Some(voice) = self.forced_voice
            && voice > 7
        {
            return Err(PianoSplitError::ConflictingOverride {
                note_id: self.note_id,
                reason: format!("强制声部编号 {voice} 超出支持范围 0..=7"),
            });
        }
        if self.forced_hand.is_none()
            && self.forced_staff.is_none()
            && self.forced_stem.is_none()
            && self.forced_voice.is_none()
        {
            return Err(PianoSplitError::ConflictingOverride {
                note_id: self.note_id,
                reason: "至少需要指定手部、谱表、符干或声部中的一项覆盖条件".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ForcedOverrideTable {
    entries: BTreeMap<u64, ForcedAssignmentOverride>,
}

impl ForcedOverrideTable {
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }

    pub fn insert(
        &mut self,
        entry: ForcedAssignmentOverride,
    ) -> Result<Option<ForcedAssignmentOverride>, PianoSplitError> {
        entry.validate()?;
        Ok(self.entries.insert(entry.note_id, entry))
    }

    pub fn get(&self, note_id: u64) -> Option<&ForcedAssignmentOverride> {
        self.entries.get(&note_id)
    }

    pub fn remove(&mut self, note_id: u64) -> Option<ForcedAssignmentOverride> {
        self.entries.remove(&note_id)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    pub fn iter(&self) -> impl Iterator<Item = (&u64, &ForcedAssignmentOverride)> {
        self.entries.iter()
    }

    pub fn merge_from(&mut self, other: &ForcedOverrideTable) -> Result<usize, PianoSplitError> {
        let mut merged = 0usize;
        for entry in other.entries.values() {
            entry.validate()?;
            self.entries.insert(entry.note_id, *entry);
            merged += 1;
        }
        Ok(merged)
    }

    pub fn validate_against_notes(&self, notes: &[PianoNoteEvent]) -> Result<(), PianoSplitError> {
        let known_ids: BTreeSet<u64> = notes.iter().map(|n| n.note_id).collect();
        for (note_id, entry) in &self.entries {
            entry.validate()?;
            if !known_ids.contains(note_id) {
                return Err(PianoSplitError::MissingNoteReference { note_id: *note_id });
            }
        }
        Ok(())
    }

    pub fn expand_tie_chains(
        &self,
        notes: &[PianoNoteEvent],
    ) -> BTreeMap<u64, ForcedAssignmentOverride> {
        let mut expanded = self.entries.clone();
        let mut sorted_notes: Vec<&PianoNoteEvent> = notes.iter().collect();
        sorted_notes.sort_by_key(|n| (n.onset_tick, n.note_id));

        for note in sorted_notes {
            if expanded.contains_key(&note.note_id) {
                continue;
            }
            if note.is_tied_continuation
                && let Some(prev_id) = note.tied_from_note_id
                && let Some(prev_override) = expanded.get(&prev_id).copied()
                && prev_override.lock_across_ties
            {
                let mut propagated = prev_override;
                propagated.note_id = note.note_id;
                expanded.insert(note.note_id, propagated);
            }
        }

        expanded
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PianoGrandStaffGeometry {
    pub staff_space_mm: f64,
    pub treble_top_y_sp: f64,
    pub staff_lines: u8,
    pub inter_staff_gap_sp: f64,
}

impl Default for PianoGrandStaffGeometry {
    fn default() -> Self {
        Self {
            staff_space_mm: DEFAULT_STAFF_SPACE_MM,
            treble_top_y_sp: 0.0,
            staff_lines: DEFAULT_STAFF_LINES,
            inter_staff_gap_sp: DEFAULT_INTER_STAFF_GAP_SP,
        }
    }
}

impl PianoGrandStaffGeometry {
    pub fn new(staff_space_mm: f64, treble_top_y_sp: f64, inter_staff_gap_sp: f64) -> Self {
        Self {
            staff_space_mm,
            treble_top_y_sp,
            staff_lines: DEFAULT_STAFF_LINES,
            inter_staff_gap_sp,
        }
    }

    pub fn validate(&self) -> Result<(), PianoSplitError> {
        if !self.staff_space_mm.is_finite()
            || self.staff_space_mm < 0.8
            || self.staff_space_mm > 3.5
        {
            return Err(PianoSplitError::InvalidGeometry {
                reason: format!(
                    "五线谱线距 {:.2} mm 超出合法范围 0.80..=3.50 mm",
                    self.staff_space_mm
                ),
            });
        }
        if !self.treble_top_y_sp.is_finite() {
            return Err(PianoSplitError::NonFiniteValue {
                field: "geometry.treble_top_y_sp".to_string(),
            });
        }
        if self.staff_lines != 5 {
            return Err(PianoSplitError::InvalidGeometry {
                reason: format!("钢琴大谱表谱线数量必须为 5，当前为 {}", self.staff_lines),
            });
        }
        if !self.inter_staff_gap_sp.is_finite() || self.inter_staff_gap_sp < 3.5 {
            return Err(PianoSplitError::InvalidGeometry {
                reason: format!(
                    "高低音谱表间距 {:.2} sp 过小，必须不低于 3.50 sp",
                    self.inter_staff_gap_sp
                ),
            });
        }
        Ok(())
    }

    pub fn single_staff_height_sp(&self) -> f64 {
        f64::from(self.staff_lines.saturating_sub(1))
    }

    pub fn treble_bottom_y_sp(&self) -> f64 {
        self.treble_top_y_sp + self.single_staff_height_sp()
    }

    pub fn treble_middle_line_y_sp(&self) -> f64 {
        self.treble_top_y_sp + self.single_staff_height_sp() * 0.5
    }

    pub fn bass_top_y_sp(&self) -> f64 {
        self.treble_bottom_y_sp() + self.inter_staff_gap_sp
    }

    pub fn bass_bottom_y_sp(&self) -> f64 {
        self.bass_top_y_sp() + self.single_staff_height_sp()
    }

    pub fn bass_middle_line_y_sp(&self) -> f64 {
        self.bass_top_y_sp() + self.single_staff_height_sp() * 0.5
    }

    pub fn center_between_staves_y_sp(&self) -> f64 {
        (self.treble_bottom_y_sp() + self.bass_top_y_sp()) * 0.5
    }

    pub fn total_height_sp(&self) -> f64 {
        self.bass_bottom_y_sp() - self.treble_top_y_sp
    }

    pub fn sp_to_mm(&self, sp: f64) -> f64 {
        sp * self.staff_space_mm
    }

    pub fn note_y_sp_on_staff(&self, midi_pitch: u8, staff: StaffSide) -> f64 {
        let diatonic_from_c4 = midi_to_diatonic_from_c4(midi_pitch);
        match staff {
            StaffSide::Treble => {
                let steps_below_top = TREBLE_TOP_LINE_DIATONIC_FROM_C4 - diatonic_from_c4;
                self.treble_top_y_sp + (steps_below_top as f64) * 0.5
            }
            StaffSide::Bass => {
                let steps_below_top = BASS_TOP_LINE_DIATONIC_FROM_C4 - diatonic_from_c4;
                self.bass_top_y_sp() + (steps_below_top as f64) * 0.5
            }
        }
    }

    pub fn ledger_line_count(&self, midi_pitch: u8, staff: StaffSide) -> u8 {
        let y = self.note_y_sp_on_staff(midi_pitch, staff);
        let (top, bottom) = match staff {
            StaffSide::Treble => (self.treble_top_y_sp, self.treble_bottom_y_sp()),
            StaffSide::Bass => (self.bass_top_y_sp(), self.bass_bottom_y_sp()),
        };
        if y < top - 0.5 {
            ((top - y).floor() as i32).max(0) as u8
        } else if y > bottom + 0.5 {
            ((y - bottom).floor() as i32).max(0) as u8
        } else {
            0
        }
    }

    pub fn is_within_staff(&self, midi_pitch: u8, staff: StaffSide) -> bool {
        let y = self.note_y_sp_on_staff(midi_pitch, staff);
        let (top, bottom) = match staff {
            StaffSide::Treble => (self.treble_top_y_sp, self.treble_bottom_y_sp()),
            StaffSide::Bass => (self.bass_top_y_sp(), self.bass_bottom_y_sp()),
        };
        y >= top - EPSILON && y <= bottom + EPSILON
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PianoSplitConfig {
    pub base_split_pitch: u8,
    pub min_split_pitch: u8,
    pub max_split_pitch: u8,
    pub hysteresis_semitones: u8,
    pub max_comfortable_hand_span_semitones: u8,
    pub hard_hand_span_limit_semitones: u8,
    pub hand_span_penalty_weight: f64,
    pub leap_penalty_weight: f64,
    pub cross_staff_switch_penalty: f64,
    pub voice_crossing_penalty: f64,
    pub continuity_window_ticks: u64,
    pub pivot_smoothing_alpha: f64,
    pub slope_clamp_min: f64,
    pub slope_clamp_max: f64,
    pub beam_thickness_sp: f64,
    pub secondary_beam_gap_sp: f64,
    pub min_stem_length_sp: f64,
    pub max_stem_length_sp: f64,
    pub cross_staff_stem_extension_sp: f64,
    pub centered_beam_margin_sp: f64,
    pub hook_length_sp: f64,
    pub enforce_opposite_stems_cross_staff: bool,
    pub allow_dynamic_pivot: bool,
    pub allow_chord_splitting: bool,
    pub flatten_zigzag_beams: bool,
    pub ppq: u64,
}

impl Default for PianoSplitConfig {
    fn default() -> Self {
        Self {
            base_split_pitch: DEFAULT_BASE_SPLIT_PITCH,
            min_split_pitch: DEFAULT_MIN_SPLIT_PITCH,
            max_split_pitch: DEFAULT_MAX_SPLIT_PITCH,
            hysteresis_semitones: DEFAULT_HYSTERESIS_SEMITONES,
            max_comfortable_hand_span_semitones: DEFAULT_COMFORTABLE_SPAN,
            hard_hand_span_limit_semitones: DEFAULT_HARD_SPAN_LIMIT,
            hand_span_penalty_weight: 2.5,
            leap_penalty_weight: 0.35,
            cross_staff_switch_penalty: 1.75,
            voice_crossing_penalty: 8.0,
            continuity_window_ticks: DEFAULT_PPQ * 2,
            pivot_smoothing_alpha: 0.35,
            slope_clamp_min: DEFAULT_SLOPE_MIN,
            slope_clamp_max: DEFAULT_SLOPE_MAX,
            beam_thickness_sp: DEFAULT_BEAM_THICKNESS_SP,
            secondary_beam_gap_sp: DEFAULT_SECONDARY_BEAM_GAP_SP,
            min_stem_length_sp: DEFAULT_MIN_STEM_LENGTH_SP,
            max_stem_length_sp: DEFAULT_MAX_STEM_LENGTH_SP,
            cross_staff_stem_extension_sp: DEFAULT_CROSS_STAFF_EXTENSION_SP,
            centered_beam_margin_sp: DEFAULT_CENTERED_BEAM_MARGIN_SP,
            hook_length_sp: DEFAULT_HOOK_LENGTH_SP,
            enforce_opposite_stems_cross_staff: true,
            allow_dynamic_pivot: true,
            allow_chord_splitting: true,
            flatten_zigzag_beams: true,
            ppq: DEFAULT_PPQ,
        }
    }
}

impl PianoSplitConfig {
    pub fn validate(&self) -> Result<(), PianoSplitError> {
        if self.min_split_pitch > self.base_split_pitch
            || self.base_split_pitch > self.max_split_pitch
            || self.max_split_pitch > MIDI_MAX_PITCH
        {
            return Err(PianoSplitError::InvalidSplitBounds {
                min_pitch: self.min_split_pitch,
                base_pitch: self.base_split_pitch,
                max_pitch: self.max_split_pitch,
            });
        }
        if self.max_comfortable_hand_span_semitones == 0
            || self.max_comfortable_hand_span_semitones > self.hard_hand_span_limit_semitones
        {
            return Err(PianoSplitError::InvalidSpanBounds {
                comfortable: self.max_comfortable_hand_span_semitones,
                hard_limit: self.hard_hand_span_limit_semitones,
            });
        }
        if !self.slope_clamp_min.is_finite()
            || !self.slope_clamp_max.is_finite()
            || self.slope_clamp_min > 0.0
            || self.slope_clamp_max < 0.0
        {
            return Err(PianoSplitError::InvalidSlopeBounds {
                min_slope: self.slope_clamp_min,
                max_slope: self.slope_clamp_max,
            });
        }
        if !self.min_stem_length_sp.is_finite()
            || !self.max_stem_length_sp.is_finite()
            || self.min_stem_length_sp <= 0.0
            || self.min_stem_length_sp > self.max_stem_length_sp
        {
            return Err(PianoSplitError::InvalidStemBounds {
                min_len: self.min_stem_length_sp,
                max_len: self.max_stem_length_sp,
            });
        }
        if !self.pivot_smoothing_alpha.is_finite()
            || self.pivot_smoothing_alpha <= 0.0
            || self.pivot_smoothing_alpha > 1.0
        {
            return Err(PianoSplitError::InvalidParameter {
                name: "pivot_smoothing_alpha".to_string(),
                reason: "平滑系数必须位于 (0.0, 1.0] 区间内".to_string(),
            });
        }
        if !self.hand_span_penalty_weight.is_finite() || self.hand_span_penalty_weight < 0.0 {
            return Err(PianoSplitError::InvalidParameter {
                name: "hand_span_penalty_weight".to_string(),
                reason: "手距跨度惩罚权重必须为非负有限数".to_string(),
            });
        }
        if !self.beam_thickness_sp.is_finite() || self.beam_thickness_sp <= 0.0 {
            return Err(PianoSplitError::InvalidParameter {
                name: "beam_thickness_sp".to_string(),
                reason: "主符杠厚度必须为正有限数".to_string(),
            });
        }
        if !self.secondary_beam_gap_sp.is_finite() || self.secondary_beam_gap_sp <= 0.0 {
            return Err(PianoSplitError::InvalidParameter {
                name: "secondary_beam_gap_sp".to_string(),
                reason: "次符杠间距必须为正有限数".to_string(),
            });
        }
        if self.ppq == 0 {
            return Err(PianoSplitError::InvalidParameter {
                name: "ppq".to_string(),
                reason: "每四分音符 tick 数必须大于 0".to_string(),
            });
        }
        if !self.leap_penalty_weight.is_finite() || self.leap_penalty_weight < 0.0 {
            return Err(PianoSplitError::InvalidParameter {
                name: "leap_penalty_weight".to_string(),
                reason: "跳进惩罚权重必须为非负有限数".to_string(),
            });
        }
        if !self.cross_staff_switch_penalty.is_finite() || self.cross_staff_switch_penalty < 0.0 {
            return Err(PianoSplitError::InvalidParameter {
                name: "cross_staff_switch_penalty".to_string(),
                reason: "跨谱表切换惩罚必须为非负有限数".to_string(),
            });
        }
        if !self.voice_crossing_penalty.is_finite() || self.voice_crossing_penalty < 0.0 {
            return Err(PianoSplitError::InvalidParameter {
                name: "voice_crossing_penalty".to_string(),
                reason: "声部交叉惩罚必须为非负有限数".to_string(),
            });
        }
        if !self.hook_length_sp.is_finite() || self.hook_length_sp <= 0.0 {
            return Err(PianoSplitError::InvalidParameter {
                name: "hook_length_sp".to_string(),
                reason: "短符杠勾长必须为正有限数".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynamicPivotSample {
    pub onset_tick: u64,
    pub raw_pivot_pitch: f64,
    pub smoothed_pivot_pitch: f64,
    pub effective_pivot_pitch: u8,
    pub treble_centroid: f64,
    pub bass_centroid: f64,
    pub density_right: usize,
    pub density_left: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DynamicPivotCurve {
    pub samples: Vec<DynamicPivotSample>,
    pub global_mean_pivot: f64,
    pub min_pivot: u8,
    pub max_pivot: u8,
}

impl DynamicPivotCurve {
    pub fn constant(pitch: u8) -> Self {
        Self {
            samples: Vec::new(),
            global_mean_pivot: f64::from(pitch),
            min_pivot: pitch,
            max_pivot: pitch,
        }
    }

    pub fn pivot_at_tick(&self, tick: u64, fallback: u8) -> u8 {
        if self.samples.is_empty() {
            return fallback;
        }
        match self.samples.binary_search_by_key(&tick, |s| s.onset_tick) {
            Ok(idx) => self.samples[idx].effective_pivot_pitch,
            Err(0) => self.samples[0].effective_pivot_pitch,
            Err(idx) if idx >= self.samples.len() => {
                self.samples[self.samples.len() - 1].effective_pivot_pitch
            }
            Err(idx) => self.samples[idx - 1].effective_pivot_pitch,
        }
    }

    pub fn pivot_drift_semitones(&self) -> u8 {
        self.max_pivot.saturating_sub(self.min_pivot)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HandSpanMetrics {
    pub low_pitch: u8,
    pub high_pitch: u8,
    pub semitone_span: u8,
    pub diatonic_span: u8,
    pub exceeds_comfortable: bool,
    pub exceeds_hard_limit: bool,
    pub penalty_score: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AssignmentCostBreakdown {
    pub pivot_distance_cost: f64,
    pub hysteresis_bonus: f64,
    pub span_penalty: f64,
    pub leap_penalty: f64,
    pub voice_crossing_penalty: f64,
    pub switch_penalty: f64,
    pub total_cost: f64,
}

impl AssignmentCostBreakdown {
    pub fn zero() -> Self {
        Self {
            pivot_distance_cost: 0.0,
            hysteresis_bonus: 0.0,
            span_penalty: 0.0,
            leap_penalty: 0.0,
            voice_crossing_penalty: 0.0,
            switch_penalty: 0.0,
            total_cost: 0.0,
        }
    }

    pub fn compute_total(mut self) -> Self {
        self.total_cost = self.pivot_distance_cost - self.hysteresis_bonus
            + self.span_penalty
            + self.leap_penalty
            + self.voice_crossing_penalty
            + self.switch_penalty;
        self
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AssignedNote {
    pub note_id: u64,
    pub onset_tick: u64,
    pub duration_ticks: u64,
    pub midi_pitch: u8,
    pub hand: HandAssignment,
    pub staff: StaffSide,
    pub voice_index: u8,
    pub stem_direction: StemDirection,
    pub reason: SplitRuleReason,
    pub override_applied: bool,
    pub override_source: OverrideSource,
    pub y_sp: f64,
    pub cost: AssignmentCostBreakdown,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VoiceLaneSummary {
    pub hand: HandAssignment,
    pub staff: StaffSide,
    pub voice_index: u8,
    pub note_count: usize,
    pub min_pitch: u8,
    pub max_pitch: u8,
    pub max_simultaneous_span: u8,
    pub total_duration_ticks: u64,
    pub pitch_mean: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChordSplitDecision {
    pub chord_group_id: u64,
    pub onset_tick: u64,
    pub right_hand_notes: Vec<u64>,
    pub left_hand_notes: Vec<u64>,
    pub right_span: Option<HandSpanMetrics>,
    pub left_span: Option<HandSpanMetrics>,
    pub was_split_across_hands: bool,
    pub total_penalty: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitAuditIssue {
    pub severity: ValidationSeverity,
    pub code: String,
    pub note_id: Option<u64>,
    pub beam_group_id: Option<u64>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PianoVoiceSplitResult {
    pub assigned_notes: Vec<AssignedNote>,
    pub pivot_curve: DynamicPivotCurve,
    pub voice_summaries: BTreeMap<(u8, u8), VoiceLaneSummary>,
    pub chord_decisions: Vec<ChordSplitDecision>,
    pub override_hits: usize,
    pub cross_staff_note_count: usize,
    pub total_span_penalty: f64,
    pub audit_issues: Vec<SplitAuditIssue>,
}

impl PianoVoiceSplitResult {
    pub fn find_note(&self, note_id: u64) -> Option<&AssignedNote> {
        self.assigned_notes.iter().find(|n| n.note_id == note_id)
    }

    pub fn right_hand_count(&self) -> usize {
        self.assigned_notes
            .iter()
            .filter(|n| n.hand == HandAssignment::RightHand)
            .count()
    }

    pub fn left_hand_count(&self) -> usize {
        self.assigned_notes
            .iter()
            .filter(|n| n.hand == HandAssignment::LeftHand)
            .count()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeamNotePlacement {
    pub note_id: u64,
    pub x_sp: f64,
    pub y_sp: f64,
    pub staff: StaffSide,
    pub hand: HandAssignment,
    pub stem_direction: StemDirection,
    pub beam_levels: u8,
    pub stem_start_y_sp: f64,
    pub stem_end_y_sp: f64,
    pub stem_length_sp: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeamSegment {
    pub level: BeamLevel,
    pub x_start_sp: f64,
    pub y_start_sp: f64,
    pub x_end_sp: f64,
    pub y_end_sp: f64,
    pub thickness_sp: f64,
    pub slope: f64,
}

impl BeamSegment {
    pub fn length_sp(&self) -> f64 {
        let dx = self.x_end_sp - self.x_start_sp;
        let dy = self.y_end_sp - self.y_start_sp;
        (dx * dx + dy * dy).sqrt()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeamHook {
    pub level: BeamLevel,
    pub note_id: u64,
    pub x_start_sp: f64,
    pub x_end_sp: f64,
    pub y_start_sp: f64,
    pub y_end_sp: f64,
    pub thickness_sp: f64,
    pub points_right: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrossStaffBeamGroup {
    pub group_id: u64,
    pub is_cross_staff: bool,
    pub anchor_side: BeamAnchorSide,
    pub raw_slope: f64,
    pub clamped_slope: f64,
    pub slope_was_clamped: bool,
    pub flattened_for_contour: bool,
    pub intercept_y_sp: f64,
    pub beam_center_y_sp: f64,
    pub notes: Vec<BeamNotePlacement>,
    pub segments: Vec<BeamSegment>,
    pub hooks: Vec<BeamHook>,
    pub has_opposite_stems: bool,
    pub min_stem_length_sp: f64,
    pub max_stem_length_sp: f64,
    pub collision_warnings: Vec<String>,
}

impl CrossStaffBeamGroup {
    pub fn beam_y_at_x(&self, x_sp: f64) -> f64 {
        self.clamped_slope * x_sp + self.intercept_y_sp
    }

    pub fn stem_count_up(&self) -> usize {
        self.notes
            .iter()
            .filter(|n| n.stem_direction == StemDirection::Up)
            .count()
    }

    pub fn stem_count_down(&self) -> usize {
        self.notes
            .iter()
            .filter(|n| n.stem_direction == StemDirection::Down)
            .count()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PianoSplitReport {
    pub total_notes: usize,
    pub right_hand_notes: usize,
    pub left_hand_notes: usize,
    pub hand_balance_ratio: f64,
    pub cross_staff_notes: usize,
    pub cross_staff_beam_groups: usize,
    pub total_beam_groups: usize,
    pub override_hits: usize,
    pub override_coverage_ratio: f64,
    pub pivot_min: u8,
    pub pivot_max: u8,
    pub pivot_mean: f64,
    pub avg_abs_beam_slope: f64,
    pub hard_span_violations: usize,
    pub warning_count: usize,
    pub error_count: usize,
    pub summary_cn: String,
}

#[derive(Debug, Clone)]
pub struct PianoCrossStaffEngine {
    pub config: PianoSplitConfig,
    pub geometry: PianoGrandStaffGeometry,
    pub overrides: ForcedOverrideTable,
}

impl Default for PianoCrossStaffEngine {
    fn default() -> Self {
        Self {
            config: PianoSplitConfig::default(),
            geometry: PianoGrandStaffGeometry::default(),
            overrides: ForcedOverrideTable::new(),
        }
    }
}

impl PianoCrossStaffEngine {
    pub fn new(
        config: PianoSplitConfig,
        geometry: PianoGrandStaffGeometry,
    ) -> Result<Self, PianoSplitError> {
        config.validate()?;
        geometry.validate()?;
        Ok(Self {
            config,
            geometry,
            overrides: ForcedOverrideTable::new(),
        })
    }

    pub fn with_overrides(mut self, overrides: ForcedOverrideTable) -> Self {
        self.overrides = overrides;
        self
    }

    pub fn compute_dynamic_pivot_curve(
        &self,
        notes: &[PianoNoteEvent],
    ) -> Result<DynamicPivotCurve, PianoSplitError> {
        self.config.validate()?;
        if notes.is_empty() {
            return Err(PianoSplitError::EmptyInput);
        }
        validate_note_collection(notes)?;

        if !self.config.allow_dynamic_pivot {
            return Ok(DynamicPivotCurve::constant(self.config.base_split_pitch));
        }

        let mut onset_set: BTreeSet<u64> = BTreeSet::new();
        for note in notes {
            onset_set.insert(note.onset_tick);
        }

        let mut samples = Vec::with_capacity(onset_set.len());
        let mut smoothed = f64::from(self.config.base_split_pitch);
        let mut sum_effective = 0.0;
        let mut min_pivot = MIDI_MAX_PITCH;
        let mut max_pivot = MIDI_MIN_PITCH;

        for onset_tick in onset_set {
            let window_start = onset_tick.saturating_sub(self.config.continuity_window_ticks / 2);
            let window_end = onset_tick.saturating_add(self.config.continuity_window_ticks / 2);

            let mut window_pitches: Vec<f64> = Vec::new();
            for note in notes {
                if note.onset_tick >= window_start && note.onset_tick <= window_end {
                    window_pitches.push(f64::from(note.midi_pitch));
                }
            }

            if window_pitches.is_empty() {
                continue;
            }

            let (raw_pivot, treble_centroid, bass_centroid, density_right, density_left) =
                compute_two_cluster_pivot(&window_pitches, f64::from(self.config.base_split_pitch));

            let clamped_raw = raw_pivot.clamp(
                f64::from(self.config.min_split_pitch),
                f64::from(self.config.max_split_pitch),
            );

            smoothed = self.config.pivot_smoothing_alpha * clamped_raw
                + (1.0 - self.config.pivot_smoothing_alpha) * smoothed;

            let effective = smoothed.round().clamp(
                f64::from(self.config.min_split_pitch),
                f64::from(self.config.max_split_pitch),
            ) as u8;

            sum_effective += f64::from(effective);
            min_pivot = min_pivot.min(effective);
            max_pivot = max_pivot.max(effective);

            samples.push(DynamicPivotSample {
                onset_tick,
                raw_pivot_pitch: raw_pivot,
                smoothed_pivot_pitch: smoothed,
                effective_pivot_pitch: effective,
                treble_centroid,
                bass_centroid,
                density_right,
                density_left,
            });
        }

        let mean = if samples.is_empty() {
            f64::from(self.config.base_split_pitch)
        } else {
            sum_effective / (samples.len() as f64)
        };

        if samples.is_empty() {
            min_pivot = self.config.base_split_pitch;
            max_pivot = self.config.base_split_pitch;
        }

        Ok(DynamicPivotCurve {
            samples,
            global_mean_pivot: mean,
            min_pivot,
            max_pivot,
        })
    }

    pub fn evaluate_hand_span(&self, pitches: &[u8]) -> Option<HandSpanMetrics> {
        if pitches.is_empty() {
            return None;
        }
        let mut low = MIDI_MAX_PITCH;
        let mut high = MIDI_MIN_PITCH;
        for &pitch in pitches {
            low = low.min(pitch);
            high = high.max(pitch);
        }
        let semitone_span = high.saturating_sub(low);
        let diatonic_span =
            (midi_to_diatonic_from_c4(high) - midi_to_diatonic_from_c4(low)).abs() as u8;
        let exceeds_comfortable = semitone_span > self.config.max_comfortable_hand_span_semitones;
        let exceeds_hard_limit = semitone_span > self.config.hard_hand_span_limit_semitones;

        let penalty_score = if !exceeds_comfortable {
            0.0
        } else {
            let excess = f64::from(semitone_span - self.config.max_comfortable_hand_span_semitones);
            let base_penalty = excess * self.config.hand_span_penalty_weight;
            if exceeds_hard_limit {
                let hard_excess =
                    f64::from(semitone_span - self.config.hard_hand_span_limit_semitones);
                base_penalty
                    + hard_excess * hard_excess * self.config.hand_span_penalty_weight * 2.0
            } else {
                base_penalty
            }
        };

        Some(HandSpanMetrics {
            low_pitch: low,
            high_pitch: high,
            semitone_span,
            diatonic_span,
            exceeds_comfortable,
            exceeds_hard_limit,
            penalty_score,
        })
    }

    pub fn split_voices(
        &self,
        notes: &[PianoNoteEvent],
    ) -> Result<PianoVoiceSplitResult, PianoSplitError> {
        self.config.validate()?;
        self.geometry.validate()?;
        if notes.is_empty() {
            return Err(PianoSplitError::EmptyInput);
        }
        validate_note_collection(notes)?;

        let pivot_curve = self.compute_dynamic_pivot_curve(notes)?;
        let expanded_overrides = self.overrides.expand_tie_chains(notes);

        let mut onset_groups: BTreeMap<u64, Vec<&PianoNoteEvent>> = BTreeMap::new();
        for note in notes {
            onset_groups.entry(note.onset_tick).or_default().push(note);
        }

        let mut assigned_by_id: BTreeMap<u64, AssignedNote> = BTreeMap::new();
        let mut chord_decisions: Vec<ChordSplitDecision> = Vec::new();
        let mut audit_issues: Vec<SplitAuditIssue> = Vec::new();
        let mut last_right_pitch: Option<u8> = None;
        let mut last_left_pitch: Option<u8> = None;
        let mut last_right_tick: Option<u64> = None;
        let mut last_left_tick: Option<u64> = None;
        let mut last_hand_by_pitch: BTreeMap<u8, HandAssignment> = BTreeMap::new();
        let mut override_hits = 0usize;
        let mut cross_staff_note_count = 0usize;
        let mut total_span_penalty = 0.0;

        for (onset_tick, mut slice) in onset_groups {
            slice.sort_by_key(|n| (n.midi_pitch, n.note_id));
            let pivot = pivot_curve.pivot_at_tick(onset_tick, self.config.base_split_pitch);

            if slice.len() == 1 {
                let note = slice[0];
                let assigned = self.assign_single_note(
                    note,
                    pivot,
                    &expanded_overrides,
                    &assigned_by_id,
                    last_right_pitch,
                    last_left_pitch,
                    last_right_tick,
                    last_left_tick,
                    &last_hand_by_pitch,
                );
                if assigned.override_applied {
                    override_hits += 1;
                }
                if assigned.staff != assigned.hand.default_staff() {
                    cross_staff_note_count += 1;
                }
                match assigned.hand {
                    HandAssignment::RightHand => {
                        last_right_pitch = Some(assigned.midi_pitch);
                        last_right_tick = Some(assigned.onset_tick);
                    }
                    HandAssignment::LeftHand => {
                        last_left_pitch = Some(assigned.midi_pitch);
                        last_left_tick = Some(assigned.onset_tick);
                    }
                }
                last_hand_by_pitch.insert(assigned.midi_pitch, assigned.hand);
                assigned_by_id.insert(assigned.note_id, assigned);
                continue;
            }

            let chord_id = slice
                .iter()
                .find_map(|n| n.chord_group_id)
                .unwrap_or(onset_tick);
            let split_idx = self.find_optimal_chord_split_index(
                &slice,
                pivot,
                &expanded_overrides,
                last_right_pitch,
                last_left_pitch,
            );

            let mut rh_pitches = Vec::new();
            let mut lh_pitches = Vec::new();
            let mut rh_ids = Vec::new();
            let mut lh_ids = Vec::new();

            for (idx, note) in slice.iter().enumerate() {
                let candidate_hand = if idx >= split_idx {
                    HandAssignment::RightHand
                } else {
                    HandAssignment::LeftHand
                };
                let (hand, staff, voice_index, reason, override_applied, override_source) = self
                    .resolve_override_or_candidate(
                        note,
                        candidate_hand,
                        if slice.len() > 1 {
                            SplitRuleReason::ChordCentroidBound
                        } else {
                            SplitRuleReason::DynamicPivot
                        },
                        &expanded_overrides,
                        &assigned_by_id,
                    );

                if override_applied {
                    override_hits += 1;
                }
                if staff != hand.default_staff() {
                    cross_staff_note_count += 1;
                }

                let cost = self.compute_note_cost(
                    note.midi_pitch,
                    onset_tick,
                    hand,
                    pivot,
                    last_right_pitch,
                    last_left_pitch,
                    last_right_tick,
                    last_left_tick,
                    last_hand_by_pitch.get(&note.midi_pitch).copied(),
                );
                let y_sp = self.geometry.note_y_sp_on_staff(note.midi_pitch, staff);
                let stem_direction =
                    self.resolve_stem_direction(note, hand, staff, y_sp, &expanded_overrides);

                match hand {
                    HandAssignment::RightHand => {
                        rh_pitches.push(note.midi_pitch);
                        rh_ids.push(note.note_id);
                    }
                    HandAssignment::LeftHand => {
                        lh_pitches.push(note.midi_pitch);
                        lh_ids.push(note.note_id);
                    }
                }
                last_hand_by_pitch.insert(note.midi_pitch, hand);

                assigned_by_id.insert(
                    note.note_id,
                    AssignedNote {
                        note_id: note.note_id,
                        onset_tick: note.onset_tick,
                        duration_ticks: note.duration_ticks,
                        midi_pitch: note.midi_pitch,
                        hand,
                        staff,
                        voice_index,
                        stem_direction,
                        reason,
                        override_applied,
                        override_source,
                        y_sp,
                        cost,
                    },
                );
            }

            let right_span = self.evaluate_hand_span(&rh_pitches);
            let left_span = self.evaluate_hand_span(&lh_pitches);
            let rh_penalty = right_span.map(|s| s.penalty_score).unwrap_or(0.0);
            let lh_penalty = left_span.map(|s| s.penalty_score).unwrap_or(0.0);
            let chord_penalty = rh_penalty + lh_penalty;
            total_span_penalty += chord_penalty;

            if let Some(span) = right_span {
                if span.exceeds_hard_limit {
                    audit_issues.push(SplitAuditIssue {
                        severity: ValidationSeverity::Warning,
                        code: "RH_HARD_SPAN".to_string(),
                        note_id: rh_ids.first().copied(),
                        beam_group_id: None,
                        message: format!(
                            "时刻 {onset_tick} 右手和弦跨度达 {} 半音，超过硬上限 {} 半音",
                            span.semitone_span, self.config.hard_hand_span_limit_semitones
                        ),
                    });
                }
                last_right_pitch = Some(mean_pitch_rounded(&rh_pitches));
                last_right_tick = Some(onset_tick);
            }

            if let Some(span) = left_span {
                if span.exceeds_hard_limit {
                    audit_issues.push(SplitAuditIssue {
                        severity: ValidationSeverity::Warning,
                        code: "LH_HARD_SPAN".to_string(),
                        note_id: lh_ids.first().copied(),
                        beam_group_id: None,
                        message: format!(
                            "时刻 {onset_tick} 左手和弦跨度达 {} 半音，超过硬上限 {} 半音",
                            span.semitone_span, self.config.hard_hand_span_limit_semitones
                        ),
                    });
                }
                last_left_pitch = Some(mean_pitch_rounded(&lh_pitches));
                last_left_tick = Some(onset_tick);
            }

            let was_split = !rh_ids.is_empty() && !lh_ids.is_empty();
            chord_decisions.push(ChordSplitDecision {
                chord_group_id: chord_id,
                onset_tick,
                right_hand_notes: rh_ids,
                left_hand_notes: lh_ids,
                right_span,
                left_span,
                was_split_across_hands: was_split,
                total_penalty: chord_penalty,
            });
        }

        let mut assigned_notes: Vec<AssignedNote> = assigned_by_id.into_values().collect();
        assigned_notes.sort_by_key(|n| (n.onset_tick, n.midi_pitch, n.note_id));

        let voice_summaries = build_voice_summaries(&assigned_notes);

        Ok(PianoVoiceSplitResult {
            assigned_notes,
            pivot_curve,
            voice_summaries,
            chord_decisions,
            override_hits,
            cross_staff_note_count,
            total_span_penalty,
            audit_issues,
        })
    }

    pub fn build_cross_staff_beams(
        &self,
        notes: &[PianoNoteEvent],
        split_result: &PianoVoiceSplitResult,
    ) -> Result<Vec<CrossStaffBeamGroup>, PianoSplitError> {
        self.config.validate()?;
        self.geometry.validate()?;

        let mut grouped: BTreeMap<u64, Vec<&PianoNoteEvent>> = BTreeMap::new();
        for note in notes {
            if let Some(group_id) = note.beam_group_id {
                grouped.entry(group_id).or_default().push(note);
            }
        }

        let mut results = Vec::with_capacity(grouped.len());
        for (group_id, mut group_notes) in grouped {
            if group_notes.is_empty() {
                return Err(PianoSplitError::EmptyBeamGroup { group_id });
            }
            group_notes.sort_by(|a, b| {
                let xa = a
                    .x_position_sp
                    .unwrap_or(a.onset_tick as f64 / self.config.ppq as f64);
                let xb = b
                    .x_position_sp
                    .unwrap_or(b.onset_tick as f64 / self.config.ppq as f64);
                xa.total_cmp(&xb)
                    .then_with(|| a.onset_tick.cmp(&b.onset_tick))
                    .then_with(|| a.note_id.cmp(&b.note_id))
            });

            let beam_group =
                self.compute_single_beam_group(group_id, &group_notes, split_result)?;
            results.push(beam_group);
        }

        Ok(results)
    }

    pub fn analyze_full_score(
        &self,
        notes: &[PianoNoteEvent],
    ) -> Result<
        (
            PianoVoiceSplitResult,
            Vec<CrossStaffBeamGroup>,
            PianoSplitReport,
        ),
        PianoSplitError,
    > {
        let mut split_result = self.split_voices(notes)?;
        let beam_groups = self.build_cross_staff_beams(notes, &split_result)?;
        self.append_beam_audit_issues(&beam_groups, &mut split_result.audit_issues);
        let report = self.build_report(&split_result, &beam_groups);
        Ok((split_result, beam_groups, report))
    }

    pub fn build_report(
        &self,
        split_result: &PianoVoiceSplitResult,
        beam_groups: &[CrossStaffBeamGroup],
    ) -> PianoSplitReport {
        let total_notes = split_result.assigned_notes.len();
        let right_hand_notes = split_result.right_hand_count();
        let left_hand_notes = split_result.left_hand_count();
        let hand_balance_ratio = if total_notes == 0 {
            0.5
        } else {
            right_hand_notes as f64 / total_notes as f64
        };
        let cross_staff_beam_groups = beam_groups.iter().filter(|g| g.is_cross_staff).count();
        let avg_abs_beam_slope = if beam_groups.is_empty() {
            0.0
        } else {
            beam_groups
                .iter()
                .map(|g| g.clamped_slope.abs())
                .sum::<f64>()
                / beam_groups.len() as f64
        };
        let override_coverage_ratio = if total_notes == 0 {
            0.0
        } else {
            split_result.override_hits as f64 / total_notes as f64
        };
        let hard_span_violations = split_result
            .chord_decisions
            .iter()
            .filter(|c| {
                c.right_span.is_some_and(|s| s.exceeds_hard_limit)
                    || c.left_span.is_some_and(|s| s.exceeds_hard_limit)
            })
            .count();
        let warning_count = split_result
            .audit_issues
            .iter()
            .filter(|i| i.severity == ValidationSeverity::Warning)
            .count();
        let error_count = split_result
            .audit_issues
            .iter()
            .filter(|i| i.severity == ValidationSeverity::Error)
            .count();

        let summary_cn = format!(
            "共分析 {total_notes} 个音符（右手 {right_hand_notes}，左手 {left_hand_notes}），跨谱表音符 {} 个，跨谱表符杠组 {cross_staff_beam_groups}/{}，动态切分点区间 {}..={}（均值 {:.1}），强制覆盖命中 {} 次，硬跨度越限 {hard_span_violations} 处，警告 {warning_count} 条，错误 {error_count} 条。",
            split_result.cross_staff_note_count,
            beam_groups.len(),
            split_result.pivot_curve.min_pivot,
            split_result.pivot_curve.max_pivot,
            split_result.pivot_curve.global_mean_pivot,
            split_result.override_hits
        );

        PianoSplitReport {
            total_notes,
            right_hand_notes,
            left_hand_notes,
            hand_balance_ratio,
            cross_staff_notes: split_result.cross_staff_note_count,
            cross_staff_beam_groups,
            total_beam_groups: beam_groups.len(),
            override_hits: split_result.override_hits,
            override_coverage_ratio,
            pivot_min: split_result.pivot_curve.min_pivot,
            pivot_max: split_result.pivot_curve.max_pivot,
            pivot_mean: split_result.pivot_curve.global_mean_pivot,
            avg_abs_beam_slope,
            hard_span_violations,
            warning_count,
            error_count,
            summary_cn,
        }
    }

    fn assign_single_note(
        &self,
        note: &PianoNoteEvent,
        pivot: u8,
        expanded_overrides: &BTreeMap<u64, ForcedAssignmentOverride>,
        assigned_by_id: &BTreeMap<u64, AssignedNote>,
        last_right_pitch: Option<u8>,
        last_left_pitch: Option<u8>,
        last_right_tick: Option<u64>,
        last_left_tick: Option<u64>,
        last_hand_by_pitch: &BTreeMap<u8, HandAssignment>,
    ) -> AssignedNote {
        let prev_hand = last_hand_by_pitch.get(&note.midi_pitch).copied();
        let rh_cost = self.compute_note_cost(
            note.midi_pitch,
            note.onset_tick,
            HandAssignment::RightHand,
            pivot,
            last_right_pitch,
            last_left_pitch,
            last_right_tick,
            last_left_tick,
            prev_hand,
        );
        let lh_cost = self.compute_note_cost(
            note.midi_pitch,
            note.onset_tick,
            HandAssignment::LeftHand,
            pivot,
            last_right_pitch,
            last_left_pitch,
            last_right_tick,
            last_left_tick,
            prev_hand,
        );

        let distance_from_pivot = (i16::from(note.midi_pitch) - i16::from(pivot)).abs();
        let (candidate_hand, base_reason) = if let Some(prev) = prev_hand
            && distance_from_pivot <= i16::from(self.config.hysteresis_semitones)
        {
            (prev, SplitRuleReason::HysteresisPreserved)
        } else if rh_cost.total_cost <= lh_cost.total_cost {
            (HandAssignment::RightHand, SplitRuleReason::DynamicPivot)
        } else {
            (HandAssignment::LeftHand, SplitRuleReason::DynamicPivot)
        };

        let (hand, staff, voice_index, reason, override_applied, override_source) = self
            .resolve_override_or_candidate(
                note,
                candidate_hand,
                base_reason,
                expanded_overrides,
                assigned_by_id,
            );
        let chosen_cost = if hand == HandAssignment::RightHand {
            rh_cost
        } else {
            lh_cost
        };
        let y_sp = self.geometry.note_y_sp_on_staff(note.midi_pitch, staff);
        let stem_direction =
            self.resolve_stem_direction(note, hand, staff, y_sp, expanded_overrides);

        AssignedNote {
            note_id: note.note_id,
            onset_tick: note.onset_tick,
            duration_ticks: note.duration_ticks,
            midi_pitch: note.midi_pitch,
            hand,
            staff,
            voice_index,
            stem_direction,
            reason,
            override_applied,
            override_source,
            y_sp,
            cost: chosen_cost,
        }
    }

    fn resolve_override_or_candidate(
        &self,
        note: &PianoNoteEvent,
        candidate_hand: HandAssignment,
        base_reason: SplitRuleReason,
        expanded_overrides: &BTreeMap<u64, ForcedAssignmentOverride>,
        assigned_by_id: &BTreeMap<u64, AssignedNote>,
    ) -> (
        HandAssignment,
        StaffSide,
        u8,
        SplitRuleReason,
        bool,
        OverrideSource,
    ) {
        if let Some(ov) = expanded_overrides.get(&note.note_id) {
            let hand = ov
                .forced_hand
                .or_else(|| {
                    ov.forced_staff.map(|s| match s {
                        StaffSide::Treble => HandAssignment::RightHand,
                        StaffSide::Bass => HandAssignment::LeftHand,
                    })
                })
                .unwrap_or(candidate_hand);
            let staff = ov.forced_staff.unwrap_or_else(|| hand.default_staff());
            let voice = ov
                .forced_voice
                .or(note.voice_hint)
                .unwrap_or_else(|| default_voice_for_hand(hand));
            return (
                hand,
                staff,
                voice,
                SplitRuleReason::UserForcedOverride,
                true,
                ov.source,
            );
        }

        if note.is_tied_continuation
            && let Some(prev_id) = note.tied_from_note_id
            && let Some(prev_assigned) = assigned_by_id.get(&prev_id)
        {
            return (
                prev_assigned.hand,
                prev_assigned.staff,
                prev_assigned.voice_index,
                SplitRuleReason::TieChainInherited,
                false,
                OverrideSource::None,
            );
        }

        let voice = note
            .voice_hint
            .unwrap_or_else(|| default_voice_for_hand(candidate_hand));
        (
            candidate_hand,
            candidate_hand.default_staff(),
            voice,
            base_reason,
            false,
            OverrideSource::None,
        )
    }

    fn resolve_stem_direction(
        &self,
        note: &PianoNoteEvent,
        _hand: HandAssignment,
        staff: StaffSide,
        y_sp: f64,
        expanded_overrides: &BTreeMap<u64, ForcedAssignmentOverride>,
    ) -> StemDirection {
        if let Some(ov) = expanded_overrides.get(&note.note_id)
            && let Some(forced_stem) = ov.forced_stem
        {
            return forced_stem;
        }
        let middle_y = match staff {
            StaffSide::Treble => self.geometry.treble_middle_line_y_sp(),
            StaffSide::Bass => self.geometry.bass_middle_line_y_sp(),
        };
        if y_sp <= middle_y {
            StemDirection::Down
        } else {
            StemDirection::Up
        }
    }

    fn find_optimal_chord_split_index(
        &self,
        sorted_slice: &[&PianoNoteEvent],
        pivot: u8,
        expanded_overrides: &BTreeMap<u64, ForcedAssignmentOverride>,
        last_right_pitch: Option<u8>,
        last_left_pitch: Option<u8>,
    ) -> usize {
        if !self.config.allow_chord_splitting {
            return sorted_slice
                .iter()
                .position(|n| n.midi_pitch >= pivot)
                .unwrap_or(sorted_slice.len());
        }

        let len = sorted_slice.len();
        let mut best_idx = 0usize;
        let mut best_score = f64::INFINITY;

        for split_idx in 0..=len {
            let lh_pitches: Vec<u8> = sorted_slice[..split_idx]
                .iter()
                .map(|n| n.midi_pitch)
                .collect();
            let rh_pitches: Vec<u8> = sorted_slice[split_idx..]
                .iter()
                .map(|n| n.midi_pitch)
                .collect();

            let mut score = 0.0;
            if let Some(lh_span) = self.evaluate_hand_span(&lh_pitches) {
                score += lh_span.penalty_score;
            }
            if let Some(rh_span) = self.evaluate_hand_span(&rh_pitches) {
                score += rh_span.penalty_score;
            }

            for (idx, note) in sorted_slice.iter().enumerate() {
                let is_rh = idx >= split_idx;
                let dist = f64::from(note.midi_pitch) - f64::from(pivot);
                if is_rh && dist < 0.0 {
                    score += (-dist) * 0.75;
                } else if !is_rh && dist >= 0.0 {
                    score += (dist + 0.5) * 0.75;
                }

                if let Some(ov) = expanded_overrides.get(&note.note_id)
                    && let Some(forced_hand) = ov.forced_hand
                {
                    let matches = (is_rh && forced_hand == HandAssignment::RightHand)
                        || (!is_rh && forced_hand == HandAssignment::LeftHand);
                    if !matches {
                        score += 1000.0;
                    }
                }
            }

            if let Some(prev_rh) = last_right_pitch
                && !rh_pitches.is_empty()
            {
                let mean_rh = mean_pitch_rounded(&rh_pitches);
                score += f64::from((i16::from(mean_rh) - i16::from(prev_rh)).abs())
                    * self.config.leap_penalty_weight
                    * 0.5;
            }

            if let Some(prev_lh) = last_left_pitch
                && !lh_pitches.is_empty()
            {
                let mean_lh = mean_pitch_rounded(&lh_pitches);
                score += f64::from((i16::from(mean_lh) - i16::from(prev_lh)).abs())
                    * self.config.leap_penalty_weight
                    * 0.5;
            }

            if score < best_score - EPSILON {
                best_score = score;
                best_idx = split_idx;
            }
        }

        best_idx
    }

    #[allow(clippy::too_many_arguments)]
    fn compute_note_cost(
        &self,
        midi_pitch: u8,
        onset_tick: u64,
        candidate_hand: HandAssignment,
        pivot: u8,
        last_right_pitch: Option<u8>,
        last_left_pitch: Option<u8>,
        last_right_tick: Option<u64>,
        last_left_tick: Option<u64>,
        previous_same_pitch_hand: Option<HandAssignment>,
    ) -> AssignmentCostBreakdown {
        let diff = f64::from(midi_pitch) - f64::from(pivot);
        let pivot_distance_cost = match candidate_hand {
            HandAssignment::RightHand => {
                if diff >= 0.0 {
                    0.0
                } else {
                    (-diff) * 1.15
                }
            }
            HandAssignment::LeftHand => {
                if diff < 0.0 {
                    0.0
                } else {
                    (diff + 0.5) * 1.15
                }
            }
        };

        let hysteresis_bonus = if previous_same_pitch_hand == Some(candidate_hand)
            && diff.abs() <= f64::from(self.config.hysteresis_semitones)
        {
            f64::from(self.config.hysteresis_semitones) * 0.65
        } else {
            0.0
        };

        let (prev_pitch, prev_tick, other_pitch) = match candidate_hand {
            HandAssignment::RightHand => (last_right_pitch, last_right_tick, last_left_pitch),
            HandAssignment::LeftHand => (last_left_pitch, last_left_tick, last_right_pitch),
        };

        let leap_penalty = match (prev_pitch, prev_tick) {
            (Some(p), Some(t))
                if onset_tick.saturating_sub(t) <= self.config.continuity_window_ticks =>
            {
                f64::from((i16::from(midi_pitch) - i16::from(p)).abs())
                    * self.config.leap_penalty_weight
            }
            _ => 0.0,
        };

        let switch_penalty = match previous_same_pitch_hand {
            Some(prev_h) if prev_h != candidate_hand => self.config.cross_staff_switch_penalty,
            _ => 0.0,
        };

        let voice_crossing_penalty = match (candidate_hand, other_pitch) {
            (HandAssignment::RightHand, Some(lp)) if midi_pitch < lp => {
                self.config.voice_crossing_penalty
            }
            (HandAssignment::LeftHand, Some(rp)) if midi_pitch > rp => {
                self.config.voice_crossing_penalty
            }
            _ => 0.0,
        };

        AssignmentCostBreakdown {
            pivot_distance_cost,
            hysteresis_bonus,
            span_penalty: 0.0,
            leap_penalty,
            voice_crossing_penalty,
            switch_penalty,
            total_cost: 0.0,
        }
        .compute_total()
    }

    fn compute_single_beam_group(
        &self,
        group_id: u64,
        group_notes: &[&PianoNoteEvent],
        split_result: &PianoVoiceSplitResult,
    ) -> Result<CrossStaffBeamGroup, PianoSplitError> {
        let mut staffs_present: BTreeSet<StaffSide> = BTreeSet::new();
        let mut points: Vec<(f64, f64)> = Vec::with_capacity(group_notes.len());
        let mut resolved_notes: Vec<(
            f64,
            &PianoNoteEvent,
            StaffSide,
            HandAssignment,
            StemDirection,
        )> = Vec::with_capacity(group_notes.len());

        let base_tick = group_notes[0].onset_tick;
        for (idx, note) in group_notes.iter().enumerate() {
            let assigned = split_result.find_note(note.note_id).ok_or(
                PianoSplitError::MissingNoteReference {
                    note_id: note.note_id,
                },
            )?;
            let x_sp = note.x_position_sp.unwrap_or_else(|| {
                let beat_offset =
                    note.onset_tick.saturating_sub(base_tick) as f64 / self.config.ppq as f64;
                beat_offset * 3.0 + idx as f64 * 0.25
            });
            staffs_present.insert(assigned.staff);
            points.push((x_sp, assigned.y_sp));
            resolved_notes.push((
                x_sp,
                note,
                assigned.staff,
                assigned.hand,
                assigned.stem_direction,
            ));
        }

        let is_cross_staff = staffs_present.len() > 1;
        let mean_x = points.iter().map(|(x, _)| *x).sum::<f64>() / points.len() as f64;
        let ys: Vec<f64> = points.iter().map(|(_, y)| *y).collect();
        let raw_slope = fit_least_squares_slope(&points);
        let flattened_for_contour =
            self.config.flatten_zigzag_beams && is_zigzag_or_flat_contour(&ys);

        let (clamped_slope, slope_was_clamped) = if flattened_for_contour {
            (0.0, raw_slope.abs() > EPSILON)
        } else {
            let clamped = raw_slope.clamp(self.config.slope_clamp_min, self.config.slope_clamp_max);
            (clamped, (clamped - raw_slope).abs() > EPSILON)
        };

        let (anchor_side, base_beam_center_y) = if is_cross_staff {
            let center = self.geometry.center_between_staves_y_sp();
            let treble_ys: Vec<f64> = resolved_notes
                .iter()
                .filter(|(_, _, s, _, _)| *s == StaffSide::Treble)
                .map(|(_, _, _, _, _)| 0.0)
                .collect();
            let _ = treble_ys;
            let avg_y = ys.iter().sum::<f64>() / ys.len() as f64;
            let min_center =
                self.geometry.treble_bottom_y_sp() + self.config.centered_beam_margin_sp;
            let max_center = self.geometry.bass_top_y_sp() - self.config.centered_beam_margin_sp;
            let adjusted = if min_center <= max_center {
                (center * 0.7 + avg_y * 0.3).clamp(min_center, max_center)
            } else {
                center
            };
            (BeamAnchorSide::CenterBetweenStaves, adjusted)
        } else {
            let staff = resolved_notes[0].2;
            let middle_line = match staff {
                StaffSide::Treble => self.geometry.treble_middle_line_y_sp(),
                StaffSide::Bass => self.geometry.bass_middle_line_y_sp(),
            };
            let avg_y = ys.iter().sum::<f64>() / ys.len() as f64;
            let stem_len = self.config.min_stem_length_sp.max(3.0);
            if avg_y <= middle_line {
                let anchor = match staff {
                    StaffSide::Treble => BeamAnchorSide::InsideTreble,
                    StaffSide::Bass => BeamAnchorSide::BelowBass,
                };
                (anchor, avg_y + stem_len)
            } else {
                let anchor = match staff {
                    StaffSide::Treble => BeamAnchorSide::AboveTreble,
                    StaffSide::Bass => BeamAnchorSide::InsideBass,
                };
                (anchor, avg_y - stem_len)
            }
        };

        let mut intercept_y_sp = base_beam_center_y - clamped_slope * mean_x;

        if !is_cross_staff {
            for &(x, y) in &points {
                let beam_y = clamped_slope * x + intercept_y_sp;
                let dist = (beam_y - y).abs();
                if dist < self.config.min_stem_length_sp {
                    let shift = self.config.min_stem_length_sp - dist;
                    if beam_y >= y {
                        intercept_y_sp += shift;
                    } else {
                        intercept_y_sp -= shift;
                    }
                }
            }
        }

        let mut placements = Vec::with_capacity(resolved_notes.len());
        let mut min_stem = f64::INFINITY;
        let mut max_stem = 0.0_f64;
        let mut has_up = false;
        let mut has_down = false;
        let mut collision_warnings = Vec::new();

        for (idx, &(x_sp, note, staff, hand, default_stem)) in resolved_notes.iter().enumerate() {
            let y_sp = points[idx].1;
            let beam_y = clamped_slope * x_sp + intercept_y_sp;
            let stem_direction = if is_cross_staff && self.config.enforce_opposite_stems_cross_staff
            {
                if y_sp <= beam_y {
                    StemDirection::Down
                } else {
                    StemDirection::Up
                }
            } else if beam_y >= y_sp {
                StemDirection::Down
            } else if beam_y < y_sp {
                StemDirection::Up
            } else {
                default_stem
            };

            match stem_direction {
                StemDirection::Up => has_up = true,
                StemDirection::Down => has_down = true,
            }

            let stem_start_y_sp =
                y_sp + stem_direction.sign() * DEFAULT_NOTEHEAD_HALF_HEIGHT_SP * 0.4;
            let raw_stem_end = beam_y;
            let raw_len = (raw_stem_end - stem_start_y_sp).abs();
            let stem_length_sp = raw_len;

            if stem_length_sp + EPSILON < self.config.min_stem_length_sp {
                collision_warnings.push(format!(
                    "符杠组 {group_id} 音符 {} 符干过短（{stem_length_sp:.2} sp < {:.2} sp）",
                    note.note_id, self.config.min_stem_length_sp
                ));
            }
            let allowed_max = if is_cross_staff {
                self.config.max_stem_length_sp + self.config.cross_staff_stem_extension_sp
            } else {
                self.config.max_stem_length_sp
            };
            if stem_length_sp > allowed_max + EPSILON {
                collision_warnings.push(format!(
                    "符杠组 {group_id} 音符 {} 符干过长（{stem_length_sp:.2} sp > {allowed_max:.2} sp）",
                    note.note_id
                ));
            }

            min_stem = min_stem.min(stem_length_sp);
            max_stem = max_stem.max(stem_length_sp);

            placements.push(BeamNotePlacement {
                note_id: note.note_id,
                x_sp,
                y_sp,
                staff,
                hand,
                stem_direction,
                beam_levels: note.beam_level_count.clamp(1, 4),
                stem_start_y_sp,
                stem_end_y_sp: raw_stem_end,
                stem_length_sp,
            });
        }

        if placements.is_empty() {
            min_stem = 0.0;
        }

        let (segments, hooks) =
            self.build_beam_segments_and_hooks(&placements, clamped_slope, intercept_y_sp);

        let beam_center_y_sp = clamped_slope * mean_x + intercept_y_sp;
        let has_opposite_stems = has_up && has_down;

        Ok(CrossStaffBeamGroup {
            group_id,
            is_cross_staff,
            anchor_side,
            raw_slope,
            clamped_slope,
            slope_was_clamped,
            flattened_for_contour,
            intercept_y_sp,
            beam_center_y_sp,
            notes: placements,
            segments,
            hooks,
            has_opposite_stems,
            min_stem_length_sp: min_stem,
            max_stem_length_sp: max_stem,
            collision_warnings,
        })
    }

    fn build_beam_segments_and_hooks(
        &self,
        placements: &[BeamNotePlacement],
        slope: f64,
        intercept_y_sp: f64,
    ) -> (Vec<BeamSegment>, Vec<BeamHook>) {
        if placements.is_empty() {
            return (Vec::new(), Vec::new());
        }

        let max_level = placements
            .iter()
            .map(|p| p.beam_levels)
            .max()
            .unwrap_or(1)
            .clamp(1, 4);
        let mut segments = Vec::new();
        let mut hooks = Vec::new();

        for level_idx in 1..=max_level {
            let Some(level) = BeamLevel::from_index(level_idx) else {
                continue;
            };
            let level_offset = f64::from(level_idx - 1) * self.config.secondary_beam_gap_sp;
            let mut run_start: Option<usize> = None;

            for idx in 0..=placements.len() {
                let qualifies = idx < placements.len() && placements[idx].beam_levels >= level_idx;
                if qualifies {
                    if run_start.is_none() {
                        run_start = Some(idx);
                    }
                } else if let Some(start) = run_start {
                    let end = idx - 1;
                    if end > start {
                        let first = &placements[start];
                        let last = &placements[end];
                        let x_start = first.x_sp + stem_anchor_offset(first.stem_direction);
                        let x_end = last.x_sp + stem_anchor_offset(last.stem_direction);
                        let offset_sign = if first.stem_direction == StemDirection::Up {
                            1.0
                        } else {
                            -1.0
                        };
                        let dy = offset_sign * level_offset;
                        segments.push(BeamSegment {
                            level,
                            x_start_sp: x_start,
                            y_start_sp: slope * x_start + intercept_y_sp + dy,
                            x_end_sp: x_end,
                            y_end_sp: slope * x_end + intercept_y_sp + dy,
                            thickness_sp: self.config.beam_thickness_sp,
                            slope,
                        });
                    } else if level_idx > 1 {
                        let solo = &placements[start];
                        let points_right = if start == 0 {
                            true
                        } else if start + 1 >= placements.len() {
                            false
                        } else {
                            placements[start + 1].beam_levels >= placements[start - 1].beam_levels
                        };
                        let x_anchor = solo.x_sp + stem_anchor_offset(solo.stem_direction);
                        let x_tip = if points_right {
                            x_anchor + self.config.hook_length_sp
                        } else {
                            x_anchor - self.config.hook_length_sp
                        };
                        let offset_sign = if solo.stem_direction == StemDirection::Up {
                            1.0
                        } else {
                            -1.0
                        };
                        let dy = offset_sign * level_offset;
                        hooks.push(BeamHook {
                            level,
                            note_id: solo.note_id,
                            x_start_sp: x_anchor,
                            x_end_sp: x_tip,
                            y_start_sp: slope * x_anchor + intercept_y_sp + dy,
                            y_end_sp: slope * x_tip + intercept_y_sp + dy,
                            thickness_sp: self.config.beam_thickness_sp,
                            points_right,
                        });
                    }
                    run_start = None;
                }
            }
        }

        (segments, hooks)
    }

    fn append_beam_audit_issues(
        &self,
        beam_groups: &[CrossStaffBeamGroup],
        issues: &mut Vec<SplitAuditIssue>,
    ) {
        for group in beam_groups {
            if group.slope_was_clamped && !group.flattened_for_contour {
                issues.push(SplitAuditIssue {
                    severity: ValidationSeverity::Info,
                    code: "BEAM_SLOPE_CLAMPED".to_string(),
                    note_id: None,
                    beam_group_id: Some(group.group_id),
                    message: format!(
                        "符杠组 {} 原始斜率 {:.3} 已钳位至 {:.3}",
                        group.group_id, group.raw_slope, group.clamped_slope
                    ),
                });
            }
            for warning in &group.collision_warnings {
                issues.push(SplitAuditIssue {
                    severity: ValidationSeverity::Warning,
                    code: "BEAM_STEM_BOUND".to_string(),
                    note_id: None,
                    beam_group_id: Some(group.group_id),
                    message: warning.clone(),
                });
            }
        }
    }
}

pub fn midi_to_diatonic_from_c4(midi_pitch: u8) -> i32 {
    let pitch = i32::from(midi_pitch);
    let octave_offset = pitch.div_euclid(12) - 5;
    let pc = pitch.rem_euclid(12);
    let step_in_octave = match pc {
        0 | 1 => 0,
        2 | 3 => 1,
        4 => 2,
        5 | 6 => 3,
        7 | 8 => 4,
        9 | 10 => 5,
        _ => 6,
    };
    octave_offset * DIATONIC_STEPS_PER_OCTAVE + step_in_octave
}

pub fn midi_pitch_name_cn(midi_pitch: u8) -> String {
    let octave = (i32::from(midi_pitch) / 12) - 1;
    let names = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let pc = (midi_pitch % 12) as usize;
    format!("{}{}", names[pc], octave)
}

pub fn compute_two_cluster_pivot(
    pitches: &[f64],
    initial_pivot: f64,
) -> (f64, f64, f64, usize, usize) {
    if pitches.is_empty() {
        return (
            initial_pivot,
            initial_pivot + 6.0,
            initial_pivot - 6.0,
            0,
            0,
        );
    }
    let min_p = pitches.iter().copied().fold(f64::INFINITY, f64::min);
    let max_p = pitches.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if (max_p - min_p).abs() < EPSILON {
        return (
            min_p,
            min_p,
            min_p,
            pitches.iter().filter(|&&p| p >= initial_pivot).count(),
            pitches.iter().filter(|&&p| p < initial_pivot).count(),
        );
    }

    let mut upper_c = max_p.max(initial_pivot + 4.0);
    let mut lower_c = min_p.min(initial_pivot - 4.0);
    let mut upper_count = 0usize;
    let mut lower_count = 0usize;

    for _ in 0..MAX_PIVOT_ITERATIONS {
        let mut upper_sum = 0.0;
        let mut lower_sum = 0.0;
        upper_count = 0;
        lower_count = 0;

        for &p in pitches {
            if (p - upper_c).abs() <= (p - lower_c).abs() {
                upper_sum += p;
                upper_count += 1;
            } else {
                lower_sum += p;
                lower_count += 1;
            }
        }

        if upper_count == 0 || lower_count == 0 {
            let median = compute_median(pitches);
            return (
                median,
                median + 4.0,
                median - 4.0,
                pitches.iter().filter(|&&p| p >= median).count(),
                pitches.iter().filter(|&&p| p < median).count(),
            );
        }

        let next_upper = upper_sum / upper_count as f64;
        let next_lower = lower_sum / lower_count as f64;
        let converged =
            (next_upper - upper_c).abs() < EPSILON && (next_lower - lower_c).abs() < EPSILON;
        upper_c = next_upper;
        lower_c = next_lower;
        if converged {
            break;
        }
    }

    let raw_pivot = (upper_c + lower_c) * 0.5;
    (raw_pivot, upper_c, lower_c, upper_count, lower_count)
}

pub fn fit_least_squares_slope(points: &[(f64, f64)]) -> f64 {
    if points.len() < 2 {
        return 0.0;
    }
    let n = points.len() as f64;
    let mean_x = points.iter().map(|(x, _)| *x).sum::<f64>() / n;
    let mean_y = points.iter().map(|(_, y)| *y).sum::<f64>() / n;

    let mut num = 0.0;
    let mut den = 0.0;
    for &(x, y) in points {
        let dx = x - mean_x;
        let dy = y - mean_y;
        num += dx * dy;
        den += dx * dx;
    }

    if den.abs() < EPSILON { 0.0 } else { num / den }
}

pub fn is_zigzag_or_flat_contour(ys: &[f64]) -> bool {
    if ys.len() < 2 {
        return true;
    }
    let first = ys[0];
    if ys.iter().all(|&y| (y - first).abs() < EPSILON) {
        return true;
    }
    if ys.len() < 3 {
        return false;
    }
    let mut has_pos = false;
    let mut has_neg = false;
    let mut changes = 0usize;
    let mut last_sign = 0i8;

    for pair in ys.windows(2) {
        let dy = pair[1] - pair[0];
        let sign = if dy > 0.25 {
            1
        } else if dy < -0.25 {
            -1
        } else {
            0
        };
        if sign > 0 {
            has_pos = true;
        } else if sign < 0 {
            has_neg = true;
        }
        if sign != 0 && last_sign != 0 && sign != last_sign {
            changes += 1;
        }
        if sign != 0 {
            last_sign = sign;
        }
    }

    has_pos && has_neg && changes >= 2
}

fn validate_note_collection(notes: &[PianoNoteEvent]) -> Result<(), PianoSplitError> {
    let mut seen_ids: BTreeSet<u64> = BTreeSet::new();
    for note in notes {
        note.validate()?;
        if !seen_ids.insert(note.note_id) {
            return Err(PianoSplitError::DuplicateNoteId {
                note_id: note.note_id,
            });
        }
    }
    Ok(())
}

fn default_voice_for_hand(hand: HandAssignment) -> u8 {
    match hand {
        HandAssignment::RightHand => 0,
        HandAssignment::LeftHand => 1,
    }
}

fn stem_anchor_offset(direction: StemDirection) -> f64 {
    match direction {
        StemDirection::Up => DEFAULT_STEM_OFFSET_SP,
        StemDirection::Down => -DEFAULT_STEM_OFFSET_SP,
    }
}

fn mean_pitch_rounded(pitches: &[u8]) -> u8 {
    if pitches.is_empty() {
        return DEFAULT_BASE_SPLIT_PITCH;
    }
    let sum: f64 = pitches.iter().map(|&p| f64::from(p)).sum();
    (sum / pitches.len() as f64).round().clamp(0.0, 127.0) as u8
}

fn compute_median(values: &[f64]) -> f64 {
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let mid = sorted.len() / 2;
    if sorted.len().is_multiple_of(2) {
        (sorted[mid - 1] + sorted[mid]) * 0.5
    } else {
        sorted[mid]
    }
}

fn build_voice_summaries(notes: &[AssignedNote]) -> BTreeMap<(u8, u8), VoiceLaneSummary> {
    let mut buckets: BTreeMap<(u8, u8), Vec<&AssignedNote>> = BTreeMap::new();
    for note in notes {
        buckets
            .entry((note.staff.code(), note.voice_index))
            .or_default()
            .push(note);
    }

    let mut summaries = BTreeMap::new();
    for (key, group) in buckets {
        let first = group[0];
        let mut min_pitch = MIDI_MAX_PITCH;
        let mut max_pitch = MIDI_MIN_PITCH;
        let mut total_duration = 0u64;
        let mut sum_pitch = 0.0;
        let mut by_onset: BTreeMap<u64, (u8, u8)> = BTreeMap::new();

        for note in &group {
            min_pitch = min_pitch.min(note.midi_pitch);
            max_pitch = max_pitch.max(note.midi_pitch);
            total_duration = total_duration.saturating_add(note.duration_ticks);
            sum_pitch += f64::from(note.midi_pitch);
            by_onset
                .entry(note.onset_tick)
                .and_modify(|(lo, hi)| {
                    *lo = (*lo).min(note.midi_pitch);
                    *hi = (*hi).max(note.midi_pitch);
                })
                .or_insert((note.midi_pitch, note.midi_pitch));
        }

        let max_simultaneous_span = by_onset
            .values()
            .map(|(lo, hi)| hi.saturating_sub(*lo))
            .max()
            .unwrap_or(0);

        summaries.insert(
            key,
            VoiceLaneSummary {
                hand: first.hand,
                staff: first.staff,
                voice_index: first.voice_index,
                note_count: group.len(),
                min_pitch,
                max_pitch,
                max_simultaneous_span,
                total_duration_ticks: total_duration,
                pitch_mean: sum_pitch / group.len() as f64,
            },
        );
    }

    summaries
}

#[cfg(test)]
mod tests;
