use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

pub const PPQ: u64 = 960;
pub const SEMITONES_PER_OCTAVE: u8 = 12;
pub const MIDI_MIN_PITCH: u8 = 0;
pub const MIDI_MAX_PITCH: u8 = 127;
pub const MIDI_MAX_VELOCITY: u8 = 127;
pub const FULL_CHROMATIC_MASK: u16 = 0b0000_1111_1111_1111;
pub const MAX_SUPPORTED_SOURCE_PPQ: u32 = 9600;

const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChordScaleSnapError {
    UnsupportedPpq {
        actual: u64,
        expected: u64,
    },
    UnsupportedSourcePpq {
        actual: u32,
    },
    InvalidTickRange {
        segment_id: u64,
        start_tick: u64,
        end_tick: u64,
    },
    InvalidPitchClass {
        role: &'static str,
        value: u8,
    },
    EmptyPitchMask {
        role: &'static str,
    },
    EmptySegmentLabel {
        segment_id: u64,
    },
    DuplicateSegmentId {
        segment_id: u64,
    },
    OverlappingSegments {
        earlier_id: u64,
        earlier_end_tick: u64,
        later_id: u64,
        later_start_tick: u64,
    },
    PitchOutOfRange {
        pitch: u8,
    },
    VelocityOutOfRange {
        velocity: u8,
    },
    InvalidNoteDuration {
        note_id: u64,
        duration_ticks: u64,
    },
    DuplicateNoteId {
        note_id: u64,
    },
    MissingActiveSegment {
        note_id: u64,
        tick: u64,
    },
    NoLegalPitchFound {
        midi_note: u8,
        mode: FollowConstraintMode,
        direction: SnapDirection,
    },
    TickOverflow {
        raw_tick: i64,
        source_ppq: u32,
    },
    DigestMismatch {
        expected: u64,
        actual: u64,
    },
}

impl fmt::Display for ChordScaleSnapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedPpq { actual, expected } => {
                write!(
                    f,
                    "不支持的时间基准 PPQ={actual}，当前引擎仅接受 PPQ={expected}"
                )
            }
            Self::UnsupportedSourcePpq { actual } => {
                write!(
                    f,
                    "不支持的源时间基准 PPQ={actual}，有效范围为 1..={MAX_SUPPORTED_SOURCE_PPQ}"
                )
            }
            Self::InvalidTickRange {
                segment_id,
                start_tick,
                end_tick,
            } => write!(
                f,
                "和弦片段 {segment_id} 的时间范围无效：起始 {start_tick} 必须小于结束 {end_tick}"
            ),
            Self::InvalidPitchClass { role, value } => {
                write!(f, "{role}音级 {value} 超出有效范围 0..=11")
            }
            Self::EmptyPitchMask { role } => write!(f, "{role}音级掩码不能为空"),
            Self::EmptySegmentLabel { segment_id } => {
                write!(f, "和弦片段 {segment_id} 的显示名称不能为空")
            }
            Self::DuplicateSegmentId { segment_id } => {
                write!(f, "存在重复的和弦片段标识 {segment_id}")
            }
            Self::OverlappingSegments {
                earlier_id,
                earlier_end_tick,
                later_id,
                later_start_tick,
            } => write!(
                f,
                "和弦片段 {earlier_id}（结束 {earlier_end_tick}）与片段 {later_id}（起始 {later_start_tick}）存在重叠"
            ),
            Self::PitchOutOfRange { pitch } => {
                write!(f, "MIDI 音高 {pitch} 超出有效范围 0..=127")
            }
            Self::VelocityOutOfRange { velocity } => {
                write!(f, "MIDI 力度 {velocity} 超出有效范围 0..=127")
            }
            Self::InvalidNoteDuration {
                note_id,
                duration_ticks,
            } => write!(f, "音符 {note_id} 的时值 {duration_ticks} 必须大于 0"),
            Self::DuplicateNoteId { note_id } => write!(f, "输入音符存在重复标识 {note_id}"),
            Self::MissingActiveSegment { note_id, tick } => {
                write!(f, "音符 {note_id} 在 tick={tick} 处未匹配到有效和弦片段")
            }
            Self::NoLegalPitchFound {
                midi_note,
                mode,
                direction,
            } => write!(
                f,
                "无法为 MIDI 音高 {midi_note} 在模式 {mode:?} 与方向 {direction:?} 下找到合法目标音"
            ),
            Self::TickOverflow {
                raw_tick,
                source_ppq,
            } => write!(
                f,
                "从 PPQ={source_ppq} 换算 tick={raw_tick} 至 PPQ={PPQ} 时发生整数溢出"
            ),
            Self::DigestMismatch { expected, actual } => {
                write!(
                    f,
                    "确定性摘要校验失败：期望 {expected:016x}，实际 {actual:016x}"
                )
            }
        }
    }
}

impl Error for ChordScaleSnapError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum ScaleKind {
    Chromatic,
    #[default]
    Major,
    NaturalMinor,
    HarmonicMinor,
    MelodicMinor,
    Dorian,
    Phrygian,
    Lydian,
    Mixolydian,
    Locrian,
    PentatonicMajor,
    PentatonicMinor,
    Blues,
    WholeTone,
    ChineseGong,
    Custom(u16),
}

impl ScaleKind {
    pub const BUILTIN_ALL: [Self; 15] = [
        Self::Chromatic,
        Self::Major,
        Self::NaturalMinor,
        Self::HarmonicMinor,
        Self::MelodicMinor,
        Self::Dorian,
        Self::Phrygian,
        Self::Lydian,
        Self::Mixolydian,
        Self::Locrian,
        Self::PentatonicMajor,
        Self::PentatonicMinor,
        Self::Blues,
        Self::WholeTone,
        Self::ChineseGong,
    ];

    pub const fn sanitize_custom_mask(mask: u16) -> u16 {
        (mask & FULL_CHROMATIC_MASK) | 0x0001
    }

    pub const fn custom(mask: u16) -> Self {
        Self::Custom(Self::sanitize_custom_mask(mask))
    }

    pub const fn bitmask(self) -> u16 {
        match self {
            Self::Chromatic => 0b1111_1111_1111,
            Self::Major => 0b1010_1011_0101,
            Self::NaturalMinor => 0b0101_1010_1101,
            Self::HarmonicMinor => 0b1001_1010_1101,
            Self::MelodicMinor => 0b1010_1010_1101,
            Self::Dorian => 0b0110_1010_1101,
            Self::Phrygian => 0b0101_1010_1011,
            Self::Lydian => 0b1010_1101_0101,
            Self::Mixolydian => 0b0110_1011_0101,
            Self::Locrian => 0b0101_0110_1011,
            Self::PentatonicMajor => 0b0010_1001_0101,
            Self::PentatonicMinor => 0b0100_1010_1001,
            Self::Blues => 0b0100_1110_1001,
            Self::WholeTone => 0b0101_0101_0101,
            Self::ChineseGong => 0b0010_1001_0101,
            Self::Custom(mask) => Self::sanitize_custom_mask(mask),
        }
    }

    pub const fn rotated_bitmask(self, root_pc: u8) -> u16 {
        rotate_mask(self.bitmask(), root_pc)
    }

    pub fn intervals(self) -> Vec<u8> {
        mask_to_pitch_classes(self.bitmask())
    }

    pub fn pitch_classes(self, root_pc: u8) -> BTreeSet<u8> {
        let rotated = self.rotated_bitmask(root_pc);
        let mut out = BTreeSet::new();
        for pc in 0..SEMITONES_PER_OCTAVE {
            if (rotated & (1_u16 << pc)) != 0 {
                out.insert(pc);
            }
        }
        out
    }

    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::Chromatic => "半音音阶",
            Self::Major => "自然大调",
            Self::NaturalMinor => "自然小调",
            Self::HarmonicMinor => "和声小调",
            Self::MelodicMinor => "旋律小调",
            Self::Dorian => "多利亚调式",
            Self::Phrygian => "弗里几亚调式",
            Self::Lydian => "利底亚调式",
            Self::Mixolydian => "混合利底亚调式",
            Self::Locrian => "洛克里亚调式",
            Self::PentatonicMajor => "大调五声音阶",
            Self::PentatonicMinor => "小调五声音阶",
            Self::Blues => "布鲁斯音阶",
            Self::WholeTone => "全音音阶",
            Self::ChineseGong => "中国宫调式",
            Self::Custom(_) => "自定义音阶",
        }
    }

    pub const fn digest_code(self) -> u32 {
        match self {
            Self::Chromatic => 1,
            Self::Major => 2,
            Self::NaturalMinor => 3,
            Self::HarmonicMinor => 4,
            Self::MelodicMinor => 5,
            Self::Dorian => 6,
            Self::Phrygian => 7,
            Self::Lydian => 8,
            Self::Mixolydian => 9,
            Self::Locrian => 10,
            Self::PentatonicMajor => 11,
            Self::PentatonicMinor => 12,
            Self::Blues => 13,
            Self::WholeTone => 14,
            Self::ChineseGong => 15,
            Self::Custom(mask) => 0x0001_0000 | (Self::sanitize_custom_mask(mask) as u32),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum ChordQuality {
    #[default]
    Major,
    Minor,
    Diminished,
    Augmented,
    Major7,
    Dominant7,
    Minor7,
    HalfDiminished7,
    Diminished7,
    Sus2,
    Sus4,
    Custom(u16),
}

impl ChordQuality {
    pub const fn bitmask(self) -> u16 {
        match self {
            Self::Major => 0b0000_1001_0001,
            Self::Minor => 0b0000_1000_1001,
            Self::Diminished => 0b0000_0100_1001,
            Self::Augmented => 0b0001_0001_0001,
            Self::Major7 => 0b1000_1001_0001,
            Self::Dominant7 => 0b0100_1001_0001,
            Self::Minor7 => 0b0100_1000_1001,
            Self::HalfDiminished7 => 0b0100_0100_1001,
            Self::Diminished7 => 0b0010_0100_1001,
            Self::Sus2 => 0b0000_1000_0101,
            Self::Sus4 => 0b0000_1010_0001,
            Self::Custom(mask) => (mask & FULL_CHROMATIC_MASK) | 0x0001,
        }
    }

    pub const fn rotated_bitmask(self, root_pc: u8) -> u16 {
        rotate_mask(self.bitmask(), root_pc)
    }

    pub const fn display_suffix(self) -> &'static str {
        match self {
            Self::Major => "",
            Self::Minor => "m",
            Self::Diminished => "dim",
            Self::Augmented => "aug",
            Self::Major7 => "maj7",
            Self::Dominant7 => "7",
            Self::Minor7 => "m7",
            Self::HalfDiminished7 => "m7b5",
            Self::Diminished7 => "dim7",
            Self::Sus2 => "sus2",
            Self::Sus4 => "sus4",
            Self::Custom(_) => "custom",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FollowConstraintMode {
    Off,
    HighlightOnly,
    #[default]
    SnapToScale,
    ChordToneFollow,
}

impl FollowConstraintMode {
    const fn digest_byte(self) -> u8 {
        match self {
            Self::Off => 0,
            Self::HighlightOnly => 1,
            Self::SnapToScale => 2,
            Self::ChordToneFollow => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SnapDirection {
    #[default]
    Nearest,
    Up,
    Down,
}

impl SnapDirection {
    const fn digest_byte(self) -> u8 {
        match self {
            Self::Nearest => 0,
            Self::Up => 1,
            Self::Down => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TieBreakPolicy {
    #[default]
    PreferLower,
    PreferHigher,
    PreferRootOrBass,
    PreferChordTone,
}

impl TieBreakPolicy {
    const fn digest_byte(self) -> u8 {
        match self {
            Self::PreferLower => 0,
            Self::PreferHigher => 1,
            Self::PreferRootOrBass => 2,
            Self::PreferChordTone => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CrossBarPolicy {
    #[default]
    AnchorToNoteOn,
    WarnOutOfScale,
    SplitAtBoundary,
}

impl CrossBarPolicy {
    const fn digest_byte(self) -> u8 {
        match self {
            Self::AnchorToNoteOn => 0,
            Self::WarnOutOfScale => 1,
            Self::SplitAtBoundary => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SegmentOverlapPolicy {
    #[default]
    Reject,
    KeepEarlier,
    KeepLater,
    TrimEarlier,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordTrackSegment {
    pub segment_id: u64,
    pub start_tick: u64,
    pub end_tick: u64,
    pub root_pc: u8,
    pub bass_pc: u8,
    pub chord_mask: u16,
    pub scale_kind: ScaleKind,
    pub scale_mask: u16,
    pub label: String,
}

impl ChordTrackSegment {
    pub fn from_quality(
        segment_id: u64,
        start_tick: u64,
        end_tick: u64,
        root_pc: u8,
        bass_pc: u8,
        quality: ChordQuality,
        scale_kind: ScaleKind,
    ) -> Result<Self, ChordScaleSnapError> {
        if root_pc >= SEMITONES_PER_OCTAVE {
            return Err(ChordScaleSnapError::InvalidPitchClass {
                role: "根音",
                value: root_pc,
            });
        }
        if bass_pc >= SEMITONES_PER_OCTAVE {
            return Err(ChordScaleSnapError::InvalidPitchClass {
                role: "低音",
                value: bass_pc,
            });
        }
        let chord_mask = quality.rotated_bitmask(root_pc);
        let scale_mask = scale_kind.rotated_bitmask(root_pc);
        let label = format_chord_label(root_pc, bass_pc, quality);
        Self::new(
            segment_id, start_tick, end_tick, root_pc, bass_pc, chord_mask, scale_kind, scale_mask,
            label,
        )
    }

    pub fn new(
        segment_id: u64,
        start_tick: u64,
        end_tick: u64,
        root_pc: u8,
        bass_pc: u8,
        chord_mask: u16,
        scale_kind: ScaleKind,
        scale_mask: u16,
        label: String,
    ) -> Result<Self, ChordScaleSnapError> {
        if start_tick >= end_tick {
            return Err(ChordScaleSnapError::InvalidTickRange {
                segment_id,
                start_tick,
                end_tick,
            });
        }
        if root_pc >= SEMITONES_PER_OCTAVE {
            return Err(ChordScaleSnapError::InvalidPitchClass {
                role: "根音",
                value: root_pc,
            });
        }
        if bass_pc >= SEMITONES_PER_OCTAVE {
            return Err(ChordScaleSnapError::InvalidPitchClass {
                role: "低音",
                value: bass_pc,
            });
        }
        let clean_chord_mask = chord_mask & FULL_CHROMATIC_MASK;
        if clean_chord_mask == 0 {
            return Err(ChordScaleSnapError::EmptyPitchMask { role: "和弦" });
        }
        let clean_scale_mask = scale_mask & FULL_CHROMATIC_MASK;
        if clean_scale_mask == 0 {
            return Err(ChordScaleSnapError::EmptyPitchMask { role: "音阶" });
        }
        if label.trim().is_empty() {
            return Err(ChordScaleSnapError::EmptySegmentLabel { segment_id });
        }
        Ok(Self {
            segment_id,
            start_tick,
            end_tick,
            root_pc,
            bass_pc,
            chord_mask: clean_chord_mask,
            scale_kind,
            scale_mask: clean_scale_mask,
            label,
        })
    }

    pub fn validate(&self) -> Result<(), ChordScaleSnapError> {
        if self.start_tick >= self.end_tick {
            return Err(ChordScaleSnapError::InvalidTickRange {
                segment_id: self.segment_id,
                start_tick: self.start_tick,
                end_tick: self.end_tick,
            });
        }
        if self.root_pc >= SEMITONES_PER_OCTAVE {
            return Err(ChordScaleSnapError::InvalidPitchClass {
                role: "根音",
                value: self.root_pc,
            });
        }
        if self.bass_pc >= SEMITONES_PER_OCTAVE {
            return Err(ChordScaleSnapError::InvalidPitchClass {
                role: "低音",
                value: self.bass_pc,
            });
        }
        if (self.chord_mask & FULL_CHROMATIC_MASK) == 0 {
            return Err(ChordScaleSnapError::EmptyPitchMask { role: "和弦" });
        }
        if (self.scale_mask & FULL_CHROMATIC_MASK) == 0 {
            return Err(ChordScaleSnapError::EmptyPitchMask { role: "音阶" });
        }
        if self.label.trim().is_empty() {
            return Err(ChordScaleSnapError::EmptySegmentLabel {
                segment_id: self.segment_id,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordTrackSnapshot {
    pub ppq: u64,
    pub segments: Vec<ChordTrackSegment>,
}

impl ChordTrackSnapshot {
    pub fn build(
        ppq: u64,
        segments: Vec<ChordTrackSegment>,
        overlap_policy: SegmentOverlapPolicy,
    ) -> Result<Self, ChordScaleSnapError> {
        if ppq != PPQ {
            return Err(ChordScaleSnapError::UnsupportedPpq {
                actual: ppq,
                expected: PPQ,
            });
        }
        let mut seen_ids = BTreeSet::new();
        let mut validated = Vec::with_capacity(segments.len());
        for seg in segments {
            seg.validate()?;
            if !seen_ids.insert(seg.segment_id) {
                return Err(ChordScaleSnapError::DuplicateSegmentId {
                    segment_id: seg.segment_id,
                });
            }
            validated.push(seg);
        }
        validated.sort_by_key(|seg| (seg.start_tick, seg.end_tick, seg.segment_id));

        let mut resolved: Vec<ChordTrackSegment> = Vec::with_capacity(validated.len());
        for seg in validated {
            if let Some(prev) = resolved.last_mut() {
                if prev.end_tick > seg.start_tick {
                    match overlap_policy {
                        SegmentOverlapPolicy::Reject => {
                            return Err(ChordScaleSnapError::OverlappingSegments {
                                earlier_id: prev.segment_id,
                                earlier_end_tick: prev.end_tick,
                                later_id: seg.segment_id,
                                later_start_tick: seg.start_tick,
                            });
                        }
                        SegmentOverlapPolicy::KeepEarlier => {
                            if seg.end_tick <= prev.end_tick {
                                continue;
                            }
                            let mut trimmed = seg;
                            trimmed.start_tick = prev.end_tick;
                            if trimmed.start_tick < trimmed.end_tick {
                                resolved.push(trimmed);
                            }
                        }
                        SegmentOverlapPolicy::KeepLater => {
                            if prev.start_tick >= seg.start_tick {
                                *prev = seg;
                            } else {
                                prev.end_tick = seg.start_tick;
                                resolved.push(seg);
                            }
                        }
                        SegmentOverlapPolicy::TrimEarlier => {
                            if seg.start_tick <= prev.start_tick {
                                *prev = seg;
                            } else {
                                prev.end_tick = seg.start_tick;
                                resolved.push(seg);
                            }
                        }
                    }
                    continue;
                }
            }
            resolved.push(seg);
        }

        Ok(Self {
            ppq,
            segments: resolved,
        })
    }

    pub fn lookup_active_segment(&self, tick: u64) -> Option<&ChordTrackSegment> {
        lookup_active_segment(&self.segments, tick)
    }

    pub fn total_ticks(&self) -> u64 {
        self.segments.last().map(|seg| seg.end_tick).unwrap_or(0)
    }

    pub fn digest_fnv1a64(&self) -> u64 {
        let mut h = FNV1A_OFFSET_BASIS;
        h = hash_u64(h, self.ppq);
        h = hash_u64(h, self.segments.len() as u64);
        for seg in &self.segments {
            h = hash_u64(h, seg.segment_id);
            h = hash_u64(h, seg.start_tick);
            h = hash_u64(h, seg.end_tick);
            h = hash_u8(h, seg.root_pc);
            h = hash_u8(h, seg.bass_pc);
            h = hash_u16(h, seg.chord_mask);
            h = hash_u32(h, seg.scale_kind.digest_code());
            h = hash_u16(h, seg.scale_mask);
            h = hash_bytes(h, seg.label.as_bytes());
        }
        h
    }

    pub fn digest_hex(&self) -> String {
        format!("{:016x}", self.digest_fnv1a64())
    }

    pub fn verify_digest(&self, expected_digest: u64) -> Result<(), ChordScaleSnapError> {
        let actual = self.digest_fnv1a64();
        if actual != expected_digest {
            return Err(ChordScaleSnapError::DigestMismatch {
                expected: expected_digest,
                actual,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PitchSnapDecision {
    pub original_pitch: u8,
    pub snapped_pitch: u8,
    pub semitone_delta: i8,
    pub allowed_before: bool,
    pub segment_id: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InputMidiNote {
    pub note_id: u64,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub pitch: u8,
    pub velocity: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlannedMidiNote {
    pub note_id: u64,
    pub original_start_tick: u64,
    pub original_duration_ticks: u64,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub original_pitch: u8,
    pub snapped_pitch: u8,
    pub semitone_delta: i8,
    pub velocity: u8,
    pub segment_id: Option<u64>,
    pub changed: bool,
    pub conflict_resolved: bool,
    pub cross_bar_warning: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SnapConflictKind {
    PitchCollisionInChord,
    MissingActiveSegment,
    CrossBarScaleMismatch,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapConflictRecord {
    pub kind: SnapConflictKind,
    pub note_id: u64,
    pub other_note_id: Option<u64>,
    pub tick: u64,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapPlanRequest {
    pub mode: FollowConstraintMode,
    pub direction: SnapDirection,
    pub tie_break: TieBreakPolicy,
    pub cross_bar_policy: CrossBarPolicy,
    pub resolve_pitch_collisions: bool,
    pub keep_out_of_segment_notes: bool,
}

impl Default for SnapPlanRequest {
    fn default() -> Self {
        Self {
            mode: FollowConstraintMode::SnapToScale,
            direction: SnapDirection::Nearest,
            tie_break: TieBreakPolicy::PreferRootOrBass,
            cross_bar_policy: CrossBarPolicy::AnchorToNoteOn,
            resolve_pitch_collisions: true,
            keep_out_of_segment_notes: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapPlanSummary {
    pub ppq: u64,
    pub total_notes: usize,
    pub changed_notes: usize,
    pub collision_resolutions: usize,
    pub cross_bar_warnings: usize,
    pub max_abs_semitone_delta: u8,
    pub active_segment_ids: BTreeSet<u64>,
    pub digest_fnv1a64: u64,
    pub digest_hex: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapPlanResult {
    pub notes: Vec<PlannedMidiNote>,
    pub conflicts: Vec<SnapConflictRecord>,
    pub summary: SnapPlanSummary,
}

pub fn normalize_legacy_tick(raw_tick: i64, source_ppq: u32) -> Result<i64, ChordScaleSnapError> {
    if source_ppq == 0 || source_ppq > MAX_SUPPORTED_SOURCE_PPQ {
        return Err(ChordScaleSnapError::UnsupportedSourcePpq { actual: source_ppq });
    }
    let numerator = i128::from(raw_tick) * i128::from(PPQ);
    let denom = i128::from(source_ppq);
    let rounded = if numerator >= 0 {
        (numerator + denom / 2) / denom
    } else {
        (numerator - denom / 2) / denom
    };
    i64::try_from(rounded).map_err(|_| ChordScaleSnapError::TickOverflow {
        raw_tick,
        source_ppq,
    })
}

pub fn lookup_active_segment(
    segments: &[ChordTrackSegment],
    tick: u64,
) -> Option<&ChordTrackSegment> {
    let idx = segments.partition_point(|seg| seg.end_tick <= tick);
    segments
        .get(idx)
        .filter(|seg| seg.start_tick <= tick && tick < seg.end_tick)
}

pub fn pitch_class_allowed(
    segment: &ChordTrackSegment,
    midi_note: u8,
    mode: FollowConstraintMode,
) -> bool {
    let pc = midi_note % SEMITONES_PER_OCTAVE;
    let bit = 1_u16 << pc;
    match mode {
        FollowConstraintMode::Off | FollowConstraintMode::HighlightOnly => true,
        FollowConstraintMode::SnapToScale => (segment.scale_mask & bit) != 0,
        FollowConstraintMode::ChordToneFollow => (segment.chord_mask & bit) != 0,
    }
}

pub fn snap_pitch_in_segment(
    segment: &ChordTrackSegment,
    midi_note: u8,
    mode: FollowConstraintMode,
    direction: SnapDirection,
    tie_break: TieBreakPolicy,
) -> Result<PitchSnapDecision, ChordScaleSnapError> {
    if midi_note > MIDI_MAX_PITCH {
        return Err(ChordScaleSnapError::PitchOutOfRange { pitch: midi_note });
    }
    let allowed_before = pitch_class_allowed(segment, midi_note, mode);
    if allowed_before {
        return Ok(PitchSnapDecision {
            original_pitch: midi_note,
            snapped_pitch: midi_note,
            semitone_delta: 0,
            allowed_before: true,
            segment_id: segment.segment_id,
        });
    }

    let mut best_pitch: Option<u8> = None;
    let mut best_distance: u8 = u8::MAX;
    for candidate in MIDI_MIN_PITCH..=MIDI_MAX_PITCH {
        if !pitch_class_allowed(segment, candidate, mode) {
            continue;
        }
        match direction {
            SnapDirection::Up if candidate < midi_note => continue,
            SnapDirection::Down if candidate > midi_note => continue,
            _ => {}
        }
        let distance = candidate.abs_diff(midi_note);
        let replace = match best_pitch {
            None => true,
            Some(current_best) => {
                if distance < best_distance {
                    true
                } else if distance == best_distance {
                    should_prefer_tie(segment, candidate, current_best, tie_break)
                } else {
                    false
                }
            }
        };
        if replace {
            best_pitch = Some(candidate);
            best_distance = distance;
        }
    }

    let snapped_pitch = best_pitch.ok_or(ChordScaleSnapError::NoLegalPitchFound {
        midi_note,
        mode,
        direction,
    })?;
    let semitone_delta = i8::try_from(i16::from(snapped_pitch) - i16::from(midi_note))
        .unwrap_or_else(|_| {
            if snapped_pitch >= midi_note {
                i8::MAX
            } else {
                i8::MIN
            }
        });

    Ok(PitchSnapDecision {
        original_pitch: midi_note,
        snapped_pitch,
        semitone_delta,
        allowed_before: false,
        segment_id: segment.segment_id,
    })
}

pub fn resolve_voice_leading_pitch(
    segment: &ChordTrackSegment,
    target_midi_note: u8,
    previous_midi_note: u8,
    mode: FollowConstraintMode,
) -> Result<u8, ChordScaleSnapError> {
    if target_midi_note > MIDI_MAX_PITCH {
        return Err(ChordScaleSnapError::PitchOutOfRange {
            pitch: target_midi_note,
        });
    }
    if previous_midi_note > MIDI_MAX_PITCH {
        return Err(ChordScaleSnapError::PitchOutOfRange {
            pitch: previous_midi_note,
        });
    }
    if matches!(
        mode,
        FollowConstraintMode::Off | FollowConstraintMode::HighlightOnly
    ) {
        return Ok(target_midi_note);
    }

    let mut best: Option<(u8, u8, u8)> = None;
    for candidate in MIDI_MIN_PITCH..=MIDI_MAX_PITCH {
        if !pitch_class_allowed(segment, candidate, mode) {
            continue;
        }
        let target_dist = candidate.abs_diff(target_midi_note);
        let prev_dist = candidate.abs_diff(previous_midi_note);
        let replace = match best {
            None => true,
            Some((best_pitch, best_prev_dist, best_target_dist)) => {
                if prev_dist < best_prev_dist {
                    true
                } else if prev_dist == best_prev_dist {
                    if target_dist < best_target_dist {
                        true
                    } else if target_dist == best_target_dist {
                        candidate < best_pitch
                    } else {
                        false
                    }
                } else {
                    false
                }
            }
        };
        if replace {
            best = Some((candidate, prev_dist, target_dist));
        }
    }

    best.map(|(p, _, _)| p)
        .ok_or(ChordScaleSnapError::NoLegalPitchFound {
            midi_note: target_midi_note,
            mode,
            direction: SnapDirection::Nearest,
        })
}

pub fn plan_chord_track_scale_snap(
    snapshot: &ChordTrackSnapshot,
    notes: &[InputMidiNote],
    request: &SnapPlanRequest,
) -> Result<SnapPlanResult, ChordScaleSnapError> {
    if snapshot.ppq != PPQ {
        return Err(ChordScaleSnapError::UnsupportedPpq {
            actual: snapshot.ppq,
            expected: PPQ,
        });
    }

    let mut seen_note_ids = BTreeSet::new();
    let mut ordered_notes: Vec<InputMidiNote> = Vec::with_capacity(notes.len());
    for note in notes {
        if note.pitch > MIDI_MAX_PITCH {
            return Err(ChordScaleSnapError::PitchOutOfRange { pitch: note.pitch });
        }
        if note.velocity > MIDI_MAX_VELOCITY {
            return Err(ChordScaleSnapError::VelocityOutOfRange {
                velocity: note.velocity,
            });
        }
        if note.duration_ticks == 0 {
            return Err(ChordScaleSnapError::InvalidNoteDuration {
                note_id: note.note_id,
                duration_ticks: note.duration_ticks,
            });
        }
        if !seen_note_ids.insert(note.note_id) {
            return Err(ChordScaleSnapError::DuplicateNoteId {
                note_id: note.note_id,
            });
        }
        ordered_notes.push(*note);
    }
    ordered_notes.sort_by_key(|n| (n.start_tick, n.note_id));

    let mut planned: Vec<PlannedMidiNote> = Vec::with_capacity(ordered_notes.len());
    let mut conflicts: Vec<SnapConflictRecord> = Vec::new();
    let mut active_segment_ids = BTreeSet::new();

    for note in ordered_notes {
        let note_end_tick = note.start_tick.saturating_add(note.duration_ticks);
        if matches!(request.cross_bar_policy, CrossBarPolicy::SplitAtBoundary) {
            let slices = split_note_by_segments(note, &snapshot.segments);
            for (slice_start, slice_dur, seg_opt) in slices {
                match seg_opt {
                    None => {
                        if !request.keep_out_of_segment_notes {
                            return Err(ChordScaleSnapError::MissingActiveSegment {
                                note_id: note.note_id,
                                tick: slice_start,
                            });
                        }
                        conflicts.push(SnapConflictRecord {
                            kind: SnapConflictKind::MissingActiveSegment,
                            note_id: note.note_id,
                            other_note_id: None,
                            tick: slice_start,
                            detail: format!(
                                "音符 {} 在 tick={} 无对应和弦片段",
                                note.note_id, slice_start
                            ),
                        });
                        planned.push(PlannedMidiNote {
                            note_id: note.note_id,
                            original_start_tick: note.start_tick,
                            original_duration_ticks: note.duration_ticks,
                            start_tick: slice_start,
                            duration_ticks: slice_dur,
                            original_pitch: note.pitch,
                            snapped_pitch: note.pitch,
                            semitone_delta: 0,
                            velocity: note.velocity,
                            segment_id: None,
                            changed: false,
                            conflict_resolved: false,
                            cross_bar_warning: false,
                        });
                    }
                    Some(seg) => {
                        active_segment_ids.insert(seg.segment_id);
                        let decision = snap_pitch_in_segment(
                            seg,
                            note.pitch,
                            request.mode,
                            request.direction,
                            request.tie_break,
                        )?;
                        let is_split_slice =
                            slice_start != note.start_tick || slice_dur != note.duration_ticks;
                        planned.push(PlannedMidiNote {
                            note_id: note.note_id,
                            original_start_tick: note.start_tick,
                            original_duration_ticks: note.duration_ticks,
                            start_tick: slice_start,
                            duration_ticks: slice_dur,
                            original_pitch: note.pitch,
                            snapped_pitch: decision.snapped_pitch,
                            semitone_delta: decision.semitone_delta,
                            velocity: note.velocity,
                            segment_id: Some(seg.segment_id),
                            changed: decision.snapped_pitch != note.pitch || is_split_slice,
                            conflict_resolved: false,
                            cross_bar_warning: false,
                        });
                    }
                }
            }
            continue;
        }

        let Some(seg) = snapshot.lookup_active_segment(note.start_tick) else {
            if !request.keep_out_of_segment_notes {
                return Err(ChordScaleSnapError::MissingActiveSegment {
                    note_id: note.note_id,
                    tick: note.start_tick,
                });
            }
            conflicts.push(SnapConflictRecord {
                kind: SnapConflictKind::MissingActiveSegment,
                note_id: note.note_id,
                other_note_id: None,
                tick: note.start_tick,
                detail: format!(
                    "音符 {} 在 tick={} 无对应和弦片段",
                    note.note_id, note.start_tick
                ),
            });
            planned.push(PlannedMidiNote {
                note_id: note.note_id,
                original_start_tick: note.start_tick,
                original_duration_ticks: note.duration_ticks,
                start_tick: note.start_tick,
                duration_ticks: note.duration_ticks,
                original_pitch: note.pitch,
                snapped_pitch: note.pitch,
                semitone_delta: 0,
                velocity: note.velocity,
                segment_id: None,
                changed: false,
                conflict_resolved: false,
                cross_bar_warning: false,
            });
            continue;
        };

        active_segment_ids.insert(seg.segment_id);
        let decision = snap_pitch_in_segment(
            seg,
            note.pitch,
            request.mode,
            request.direction,
            request.tie_break,
        )?;
        let mut cross_bar_warning = false;
        if matches!(request.cross_bar_policy, CrossBarPolicy::WarnOutOfScale)
            && note_end_tick > seg.end_tick
        {
            if let Some(end_seg) = snapshot.lookup_active_segment(note_end_tick.saturating_sub(1)) {
                if end_seg.segment_id != seg.segment_id
                    && !pitch_class_allowed(end_seg, decision.snapped_pitch, request.mode)
                {
                    cross_bar_warning = true;
                    conflicts.push(SnapConflictRecord {
                        kind: SnapConflictKind::CrossBarScaleMismatch,
                        note_id: note.note_id,
                        other_note_id: None,
                        tick: end_seg.start_tick,
                        detail: format!(
                            "音符 {} 跨片段延续进入 {} 后音高 {} 不在约束音集中",
                            note.note_id, end_seg.label, decision.snapped_pitch
                        ),
                    });
                }
            }
        }

        planned.push(PlannedMidiNote {
            note_id: note.note_id,
            original_start_tick: note.start_tick,
            original_duration_ticks: note.duration_ticks,
            start_tick: note.start_tick,
            duration_ticks: note.duration_ticks,
            original_pitch: note.pitch,
            snapped_pitch: decision.snapped_pitch,
            semitone_delta: decision.semitone_delta,
            velocity: note.velocity,
            segment_id: Some(seg.segment_id),
            changed: decision.snapped_pitch != note.pitch,
            conflict_resolved: false,
            cross_bar_warning,
        });
    }

    let mut collision_resolutions = 0_usize;
    if request.resolve_pitch_collisions {
        let mut occupied_by_tick: BTreeMap<u64, BTreeMap<u8, u64>> = BTreeMap::new();
        for note in &mut planned {
            let tick_map = occupied_by_tick.entry(note.start_tick).or_default();
            if let Some(&existing_note_id) = tick_map.get(&note.snapped_pitch) {
                if let Some(seg) = note
                    .segment_id
                    .and_then(|_| snapshot.lookup_active_segment(note.start_tick))
                {
                    let occupied_pitches: BTreeSet<u8> = tick_map.keys().copied().collect();
                    if let Some(alt_pitch) = find_alternate_unoccupied_pitch(
                        seg,
                        note.snapped_pitch,
                        request.mode,
                        request.direction,
                        request.tie_break,
                        &occupied_pitches,
                    ) {
                        let old_pitch = note.snapped_pitch;
                        note.snapped_pitch = alt_pitch;
                        note.semitone_delta =
                            i8::try_from(i16::from(alt_pitch) - i16::from(note.original_pitch))
                                .unwrap_or_else(|_| {
                                    if alt_pitch >= note.original_pitch {
                                        i8::MAX
                                    } else {
                                        i8::MIN
                                    }
                                });
                        note.changed = note.snapped_pitch != note.original_pitch;
                        note.conflict_resolved = true;
                        collision_resolutions = collision_resolutions.saturating_add(1);
                        conflicts.push(SnapConflictRecord {
                            kind: SnapConflictKind::PitchCollisionInChord,
                            note_id: note.note_id,
                            other_note_id: Some(existing_note_id),
                            tick: note.start_tick,
                            detail: format!(
                                "音符 {} 与音符 {} 在 tick={} 碰撞于音高 {}，已消解至 {}",
                                note.note_id,
                                existing_note_id,
                                note.start_tick,
                                old_pitch,
                                alt_pitch
                            ),
                        });
                    }
                }
            }
            tick_map.insert(note.snapped_pitch, note.note_id);
        }
    }

    let mut changed_notes = 0_usize;
    let mut cross_bar_warnings = 0_usize;
    let mut max_abs_semitone_delta = 0_u8;
    for note in &planned {
        if note.changed {
            changed_notes = changed_notes.saturating_add(1);
        }
        if note.cross_bar_warning {
            cross_bar_warnings = cross_bar_warnings.saturating_add(1);
        }
        let abs_delta = note.snapped_pitch.abs_diff(note.original_pitch);
        if abs_delta > max_abs_semitone_delta {
            max_abs_semitone_delta = abs_delta;
        }
    }

    let digest_fnv1a64 = compute_plan_digest(snapshot, request, &planned, &conflicts);
    let digest_hex = format!("{digest_fnv1a64:016x}");

    Ok(SnapPlanResult {
        summary: SnapPlanSummary {
            ppq: PPQ,
            total_notes: planned.len(),
            changed_notes,
            collision_resolutions,
            cross_bar_warnings,
            max_abs_semitone_delta,
            active_segment_ids,
            digest_fnv1a64,
            digest_hex,
        },
        notes: planned,
        conflicts,
    })
}

pub fn verify_plan_digest(
    plan: &SnapPlanResult,
    expected_digest: u64,
) -> Result<(), ChordScaleSnapError> {
    if plan.summary.digest_fnv1a64 != expected_digest {
        return Err(ChordScaleSnapError::DigestMismatch {
            expected: expected_digest,
            actual: plan.summary.digest_fnv1a64,
        });
    }
    Ok(())
}

const fn rotate_mask(mask: u16, root_pc: u8) -> u16 {
    let shift = (root_pc % SEMITONES_PER_OCTAVE) as u32;
    let clean = mask & FULL_CHROMATIC_MASK;
    ((clean << shift) | (clean >> (12_u32 - shift))) & FULL_CHROMATIC_MASK
}

fn mask_to_pitch_classes(mask: u16) -> Vec<u8> {
    let clean = mask & FULL_CHROMATIC_MASK;
    let mut out = Vec::with_capacity(SEMITONES_PER_OCTAVE as usize);
    for pc in 0..SEMITONES_PER_OCTAVE {
        if (clean & (1_u16 << pc)) != 0 {
            out.push(pc);
        }
    }
    out
}

fn pitch_class_name(pc: u8) -> &'static str {
    match pc % SEMITONES_PER_OCTAVE {
        0 => "C",
        1 => "C#",
        2 => "D",
        3 => "Eb",
        4 => "E",
        5 => "F",
        6 => "F#",
        7 => "G",
        8 => "Ab",
        9 => "A",
        10 => "Bb",
        _ => "B",
    }
}

fn format_chord_label(root_pc: u8, bass_pc: u8, quality: ChordQuality) -> String {
    let root = pitch_class_name(root_pc);
    let suffix = quality.display_suffix();
    if bass_pc % SEMITONES_PER_OCTAVE == root_pc % SEMITONES_PER_OCTAVE {
        format!("{root}{suffix}")
    } else {
        let bass = pitch_class_name(bass_pc);
        format!("{root}{suffix}/{bass}")
    }
}

fn should_prefer_tie(
    segment: &ChordTrackSegment,
    candidate: u8,
    current_best: u8,
    tie_break: TieBreakPolicy,
) -> bool {
    match tie_break {
        TieBreakPolicy::PreferLower => candidate < current_best,
        TieBreakPolicy::PreferHigher => candidate > current_best,
        TieBreakPolicy::PreferRootOrBass => {
            let cand_pc = candidate % SEMITONES_PER_OCTAVE;
            let best_pc = current_best % SEMITONES_PER_OCTAVE;
            let cand_anchor = cand_pc == segment.root_pc || cand_pc == segment.bass_pc;
            let best_anchor = best_pc == segment.root_pc || best_pc == segment.bass_pc;
            if cand_anchor != best_anchor {
                cand_anchor
            } else {
                candidate < current_best
            }
        }
        TieBreakPolicy::PreferChordTone => {
            let cand_in_chord =
                (segment.chord_mask & (1_u16 << (candidate % SEMITONES_PER_OCTAVE))) != 0;
            let best_in_chord =
                (segment.chord_mask & (1_u16 << (current_best % SEMITONES_PER_OCTAVE))) != 0;
            if cand_in_chord != best_in_chord {
                cand_in_chord
            } else {
                candidate < current_best
            }
        }
    }
}

fn find_alternate_unoccupied_pitch(
    segment: &ChordTrackSegment,
    base_pitch: u8,
    mode: FollowConstraintMode,
    direction: SnapDirection,
    tie_break: TieBreakPolicy,
    occupied: &BTreeSet<u8>,
) -> Option<u8> {
    let mut best_pitch: Option<u8> = None;
    let mut best_distance: u8 = u8::MAX;
    for candidate in MIDI_MIN_PITCH..=MIDI_MAX_PITCH {
        if occupied.contains(&candidate) || !pitch_class_allowed(segment, candidate, mode) {
            continue;
        }
        match direction {
            SnapDirection::Up if candidate < base_pitch => continue,
            SnapDirection::Down if candidate > base_pitch => continue,
            _ => {}
        }
        let distance = candidate.abs_diff(base_pitch);
        let replace = match best_pitch {
            None => true,
            Some(current_best) => {
                if distance < best_distance {
                    true
                } else if distance == best_distance {
                    should_prefer_tie(segment, candidate, current_best, tie_break)
                } else {
                    false
                }
            }
        };
        if replace {
            best_pitch = Some(candidate);
            best_distance = distance;
        }
    }
    if best_pitch.is_some() {
        return best_pitch;
    }
    for candidate in MIDI_MIN_PITCH..=MIDI_MAX_PITCH {
        if occupied.contains(&candidate) || !pitch_class_allowed(segment, candidate, mode) {
            continue;
        }
        let distance = candidate.abs_diff(base_pitch);
        let replace = match best_pitch {
            None => true,
            Some(current_best) => {
                if distance < best_distance {
                    true
                } else if distance == best_distance {
                    should_prefer_tie(segment, candidate, current_best, tie_break)
                } else {
                    false
                }
            }
        };
        if replace {
            best_pitch = Some(candidate);
            best_distance = distance;
        }
    }
    best_pitch
}

fn split_note_by_segments<'a>(
    note: InputMidiNote,
    segments: &'a [ChordTrackSegment],
) -> Vec<(u64, u64, Option<&'a ChordTrackSegment>)> {
    let mut cursor = note.start_tick;
    let end = note.start_tick.saturating_add(note.duration_ticks);
    let mut out = Vec::new();
    while cursor < end {
        if let Some(seg) = lookup_active_segment(segments, cursor) {
            let slice_end = end.min(seg.end_tick);
            if slice_end > cursor {
                out.push((cursor, slice_end - cursor, Some(seg)));
                cursor = slice_end;
                continue;
            }
        }
        let next_start = segments
            .iter()
            .find(|seg| seg.start_tick > cursor)
            .map(|seg| seg.start_tick)
            .unwrap_or(end);
        let gap_end = end.min(next_start);
        if gap_end > cursor {
            out.push((cursor, gap_end - cursor, None));
            cursor = gap_end;
        } else {
            break;
        }
    }
    out
}

fn compute_plan_digest(
    snapshot: &ChordTrackSnapshot,
    request: &SnapPlanRequest,
    planned: &[PlannedMidiNote],
    conflicts: &[SnapConflictRecord],
) -> u64 {
    let mut h = FNV1A_OFFSET_BASIS;
    h = hash_u64(h, PPQ);
    h = hash_u64(h, snapshot.digest_fnv1a64());
    h = hash_u8(h, request.mode.digest_byte());
    h = hash_u8(h, request.direction.digest_byte());
    h = hash_u8(h, request.tie_break.digest_byte());
    h = hash_u8(h, request.cross_bar_policy.digest_byte());
    h = hash_u8(h, u8::from(request.resolve_pitch_collisions));
    h = hash_u8(h, u8::from(request.keep_out_of_segment_notes));
    h = hash_u64(h, planned.len() as u64);
    for n in planned {
        h = hash_u64(h, n.note_id);
        h = hash_u64(h, n.start_tick);
        h = hash_u64(h, n.duration_ticks);
        h = hash_u8(h, n.original_pitch);
        h = hash_u8(h, n.snapped_pitch);
        h = hash_u8(h, n.velocity);
        h = hash_u64(h, n.segment_id.unwrap_or(u64::MAX));
        h = hash_u8(h, u8::from(n.changed));
        h = hash_u8(h, u8::from(n.conflict_resolved));
        h = hash_u8(h, u8::from(n.cross_bar_warning));
    }
    h = hash_u64(h, conflicts.len() as u64);
    for c in conflicts {
        h = hash_u8(
            h,
            match c.kind {
                SnapConflictKind::PitchCollisionInChord => 1,
                SnapConflictKind::MissingActiveSegment => 2,
                SnapConflictKind::CrossBarScaleMismatch => 3,
            },
        );
        h = hash_u64(h, c.note_id);
        h = hash_u64(h, c.other_note_id.unwrap_or(u64::MAX));
        h = hash_u64(h, c.tick);
    }
    h
}

fn hash_u8(mut h: u64, value: u8) -> u64 {
    h ^= u64::from(value);
    h.wrapping_mul(FNV1A_PRIME)
}

fn hash_u16(mut h: u64, value: u16) -> u64 {
    for b in value.to_le_bytes() {
        h = hash_u8(h, b);
    }
    h
}

fn hash_u32(mut h: u64, value: u32) -> u64 {
    for b in value.to_le_bytes() {
        h = hash_u8(h, b);
    }
    h
}

fn hash_u64(mut h: u64, value: u64) -> u64 {
    for b in value.to_le_bytes() {
        h = hash_u8(h, b);
    }
    h
}

fn hash_bytes(mut h: u64, bytes: &[u8]) -> u64 {
    h = hash_u64(h, bytes.len() as u64);
    for &b in bytes {
        h = hash_u8(h, b);
    }
    h
}

#[cfg(test)]
mod tests;
