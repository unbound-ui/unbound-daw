use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;
const MIN_VOICE_COUNT: usize = 2;
const MAX_VOICE_COUNT: usize = 8;
const MAX_MIDI_NOTE: u8 = 127;
const MAX_BEAM_WIDTH: usize = 64;
const MIN_BEAM_WIDTH: usize = 1;
const BPS_SCALE: u32 = 10_000;

fn fnv1a_update_bytes(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn fnv1a_update_u64(hash: &mut u64, value: u64) {
    fnv1a_update_bytes(hash, &value.to_le_bytes());
}

fn fnv1a_update_i64(hash: &mut u64, value: i64) {
    fnv1a_update_bytes(hash, &value.to_le_bytes());
}

fn fnv1a_update_str(hash: &mut u64, text: &str) {
    fnv1a_update_u64(hash, text.len() as u64);
    fnv1a_update_bytes(hash, text.as_bytes());
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VoiceLeadingError {
    EmptyProgression,
    InvalidVoiceCount(usize),
    InvalidPitchClass(u8),
    InvalidMidiNote(u8),
    InvalidVoiceRange {
        voice_index: usize,
        min_midi: u8,
        max_midi: u8,
    },
    UnorderedVoiceRanges {
        lower_index: usize,
        upper_index: usize,
    },
    InvalidBeamWidth(usize),
    DuplicateChordId(String),
    NonMonotonicTimeline {
        prev_id: String,
        curr_id: String,
    },
    InvalidChordDuration {
        chord_id: String,
    },
    LockedVoicingCountMismatch {
        chord_id: String,
        expected: usize,
        actual: usize,
    },
    LockedVoicingOutOfRange {
        chord_id: String,
        voice_index: usize,
        midi: u8,
        min_midi: u8,
        max_midi: u8,
    },
    NoValidCandidate {
        chord_id: String,
    },
    SolverInternalState(String),
    SnapshotChecksumMismatch {
        expected: u64,
        actual: u64,
    },
    ProgressionLengthMismatch {
        left: usize,
        right: usize,
    },
}

impl VoiceLeadingError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::EmptyProgression => String::from("和弦进行列表为空，无法执行声部连接求解"),
            Self::InvalidVoiceCount(count) => {
                format!(
                    "声部数量无效：当前为 {count}，允许范围为 {MIN_VOICE_COUNT} 到 {MAX_VOICE_COUNT}"
                )
            }
            Self::InvalidPitchClass(pc) => {
                format!("音级编号无效：当前为 {pc}，允许范围为 0 到 11")
            }
            Self::InvalidMidiNote(midi) => {
                format!("MIDI 音高编号无效：当前为 {midi}，允许范围为 0 到 {MAX_MIDI_NOTE}")
            }
            Self::InvalidVoiceRange {
                voice_index,
                min_midi,
                max_midi,
            } => {
                format!(
                    "第 {voice_index} 声部音域无效：最低音 {min_midi} 高于最高音 {max_midi} 或超出 MIDI 范围"
                )
            }
            Self::UnorderedVoiceRanges {
                lower_index,
                upper_index,
            } => {
                format!("声部音域顺序倒置：声部 {lower_index} 的基准中心高于声部 {upper_index}")
            }
            Self::InvalidBeamWidth(width) => {
                format!(
                    "束搜索宽度无效：当前为 {width}，允许范围为 {MIN_BEAM_WIDTH} 到 {MAX_BEAM_WIDTH}"
                )
            }
            Self::DuplicateChordId(id) => format!("存在重复的和弦标识符：{id}"),
            Self::NonMonotonicTimeline { prev_id, curr_id } => {
                format!("和弦时间轴非单调递增：和弦 {curr_id} 早于前一个和弦 {prev_id}")
            }
            Self::InvalidChordDuration { chord_id } => {
                format!("和弦 {chord_id} 的时值必须大于 0 刻度")
            }
            Self::LockedVoicingCountMismatch {
                chord_id,
                expected,
                actual,
            } => {
                format!("和弦 {chord_id} 的锁定排列声部数不匹配：期望 {expected}，实际 {actual}")
            }
            Self::LockedVoicingOutOfRange {
                chord_id,
                voice_index,
                midi,
                min_midi,
                max_midi,
            } => {
                format!(
                    "和弦 {chord_id} 的第 {voice_index} 锁定声部音高 {midi} 超出音域 [{min_midi}, {max_midi}]"
                )
            }
            Self::NoValidCandidate { chord_id } => {
                format!("和弦 {chord_id} 在当前音域与约束下未找到可用排列候选")
            }
            Self::SolverInternalState(detail) => format!("求解器内部状态异常：{detail}"),
            Self::SnapshotChecksumMismatch { expected, actual } => {
                format!("求解快照校验和不匹配：期望 {expected:#018x}，实际 {actual:#018x}")
            }
            Self::ProgressionLengthMismatch { left, right } => {
                format!("对比的和弦进行长度不一致：左侧 {left}，右侧 {right}")
            }
        }
    }
}

impl fmt::Display for VoiceLeadingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for VoiceLeadingError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PitchClass(u8);

impl PitchClass {
    pub fn new(value: u8) -> Result<Self, VoiceLeadingError> {
        if value >= 12 {
            return Err(VoiceLeadingError::InvalidPitchClass(value));
        }
        Ok(Self(value))
    }

    pub fn from_midi(midi: u8) -> Self {
        Self(midi % 12)
    }

    pub fn value(self) -> u8 {
        self.0
    }

    pub fn transpose(self, semitones: i8) -> Self {
        let shifted = (i16::from(self.0) + i16::from(semitones)).rem_euclid(12);
        Self(shifted as u8)
    }

    pub fn name_zh(self) -> &'static str {
        match self.0 {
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChordQuality {
    Power5,
    Major,
    Minor,
    Diminished,
    Augmented,
    Sus2,
    Sus4,
    Add9,
    Dominant7,
    Major7,
    Minor7,
    HalfDiminished7,
    Diminished7,
    MinorMajor7,
    Dominant9,
    Major9,
    Minor9,
}

impl ChordQuality {
    pub fn intervals(self) -> &'static [u8] {
        match self {
            Self::Power5 => &[0, 7],
            Self::Major => &[0, 4, 7],
            Self::Minor => &[0, 3, 7],
            Self::Diminished => &[0, 3, 6],
            Self::Augmented => &[0, 4, 8],
            Self::Sus2 => &[0, 2, 7],
            Self::Sus4 => &[0, 5, 7],
            Self::Add9 => &[0, 2, 4, 7],
            Self::Dominant7 => &[0, 4, 7, 10],
            Self::Major7 => &[0, 4, 7, 11],
            Self::Minor7 => &[0, 3, 7, 10],
            Self::HalfDiminished7 => &[0, 3, 6, 10],
            Self::Diminished7 => &[0, 3, 6, 9],
            Self::MinorMajor7 => &[0, 3, 7, 11],
            Self::Dominant9 => &[0, 2, 4, 7, 10],
            Self::Major9 => &[0, 2, 4, 7, 11],
            Self::Minor9 => &[0, 2, 3, 7, 10],
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Power5 => "5",
            Self::Major => "",
            Self::Minor => "m",
            Self::Diminished => "dim",
            Self::Augmented => "aug",
            Self::Sus2 => "sus2",
            Self::Sus4 => "sus4",
            Self::Add9 => "add9",
            Self::Dominant7 => "7",
            Self::Major7 => "maj7",
            Self::Minor7 => "m7",
            Self::HalfDiminished7 => "m7b5",
            Self::Diminished7 => "dim7",
            Self::MinorMajor7 => "mMaj7",
            Self::Dominant9 => "9",
            Self::Major9 => "maj9",
            Self::Minor9 => "m9",
        }
    }

    pub fn third_interval(self) -> Option<u8> {
        match self {
            Self::Major
            | Self::Augmented
            | Self::Add9
            | Self::Dominant7
            | Self::Major7
            | Self::Dominant9
            | Self::Major9 => Some(4),
            Self::Minor
            | Self::Diminished
            | Self::Minor7
            | Self::HalfDiminished7
            | Self::Diminished7
            | Self::MinorMajor7
            | Self::Minor9 => Some(3),
            Self::Power5 | Self::Sus2 | Self::Sus4 => None,
        }
    }

    pub fn seventh_interval(self) -> Option<u8> {
        match self {
            Self::Dominant7
            | Self::Minor7
            | Self::HalfDiminished7
            | Self::Dominant9
            | Self::Minor9 => Some(10),
            Self::Major7 | Self::MinorMajor7 | Self::Major9 => Some(11),
            Self::Diminished7 => Some(9),
            _ => None,
        }
    }

    pub fn fifth_is_omittable(self) -> bool {
        matches!(
            self,
            Self::Dominant7
                | Self::Major7
                | Self::Minor7
                | Self::MinorMajor7
                | Self::Dominant9
                | Self::Major9
                | Self::Minor9
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordSymbol {
    pub chord_id: String,
    pub bar_index: u32,
    pub beat_offset_ticks: u64,
    pub duration_ticks: u64,
    pub root: PitchClass,
    pub quality: ChordQuality,
    pub bass_override: Option<PitchClass>,
    pub locked_voicing: Option<Vec<u8>>,
    pub weight_bps: u32,
}

impl ChordSymbol {
    pub fn new(
        chord_id: impl Into<String>,
        bar_index: u32,
        beat_offset_ticks: u64,
        duration_ticks: u64,
        root: PitchClass,
        quality: ChordQuality,
    ) -> Self {
        Self {
            chord_id: chord_id.into(),
            bar_index,
            beat_offset_ticks,
            duration_ticks,
            root,
            quality,
            bass_override: None,
            locked_voicing: None,
            weight_bps: BPS_SCALE,
        }
    }

    pub fn with_bass(mut self, bass: PitchClass) -> Self {
        self.bass_override = Some(bass);
        self
    }

    pub fn with_locked_voicing(mut self, voicing: Vec<u8>) -> Self {
        self.locked_voicing = Some(voicing);
        self
    }

    pub fn timeline_key(&self) -> (u32, u64) {
        (self.bar_index, self.beat_offset_ticks)
    }

    pub fn bass_pitch_class(&self) -> PitchClass {
        self.bass_override.unwrap_or(self.root)
    }

    pub fn pitch_classes(&self) -> BTreeSet<PitchClass> {
        let mut set = BTreeSet::new();
        for interval in self.quality.intervals() {
            set.insert(self.root.transpose(*interval as i8));
        }
        if let Some(bass) = self.bass_override {
            set.insert(bass);
        }
        set
    }

    pub fn guide_tones(&self) -> BTreeSet<PitchClass> {
        let mut set = BTreeSet::new();
        if let Some(third) = self.quality.third_interval() {
            set.insert(self.root.transpose(third as i8));
        }
        if let Some(seventh) = self.quality.seventh_interval() {
            set.insert(self.root.transpose(seventh as i8));
        }
        set
    }

    pub fn omittable_fifth(&self) -> Option<PitchClass> {
        if self.quality.fifth_is_omittable() {
            Some(self.root.transpose(7))
        } else {
            None
        }
    }

    pub fn display_name(&self) -> String {
        match self.bass_override {
            Some(bass) if bass != self.root => {
                format!(
                    "{}{}/{}",
                    self.root.name_zh(),
                    self.quality.code(),
                    bass.name_zh()
                )
            }
            _ => format!("{}{}", self.root.name_zh(), self.quality.code()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceRange {
    pub label: String,
    pub min_midi: u8,
    pub max_midi: u8,
    pub is_bass: bool,
}

impl VoiceRange {
    pub fn new(label: impl Into<String>, min_midi: u8, max_midi: u8, is_bass: bool) -> Self {
        Self {
            label: label.into(),
            min_midi,
            max_midi,
            is_bass,
        }
    }

    pub fn center_midi(&self) -> u8 {
        ((u16::from(self.min_midi) + u16::from(self.max_midi)) / 2) as u8
    }

    pub fn contains(&self, midi: u8) -> bool {
        midi >= self.min_midi && midi <= self.max_midi
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceRegisterProfile {
    pub profile_name: String,
    pub voices: Vec<VoiceRange>,
}

impl VoiceRegisterProfile {
    pub fn satb() -> Self {
        Self {
            profile_name: String::from("古典四部合唱 SATB"),
            voices: vec![
                VoiceRange::new("低音 B", 40, 64, true),
                VoiceRange::new("次中音 T", 48, 69, false),
                VoiceRange::new("女低音 A", 55, 74, false),
                VoiceRange::new("女高音 S", 60, 81, false),
            ],
        }
    }

    pub fn piano_keys_4() -> Self {
        Self {
            profile_name: String::from("键盘四声部伴奏"),
            voices: vec![
                VoiceRange::new("左手低音", 36, 55, true),
                VoiceRange::new("右手内声部 1", 52, 72, false),
                VoiceRange::new("右手内声部 2", 55, 76, false),
                VoiceRange::new("右手高音", 60, 84, false),
            ],
        }
    }

    pub fn jazz_quartet() -> Self {
        Self {
            profile_name: String::from("爵士四声部平滑"),
            voices: vec![
                VoiceRange::new("贝斯声部", 38, 57, true),
                VoiceRange::new("引导音 1", 53, 72, false),
                VoiceRange::new("引导音 2", 57, 76, false),
                VoiceRange::new("张力高音", 62, 81, false),
            ],
        }
    }

    pub fn pad_5() -> Self {
        Self {
            profile_name: String::from("宽广合成器铺底五声部"),
            voices: vec![
                VoiceRange::new("超低音", 36, 52, true),
                VoiceRange::new("低中音", 48, 64, false),
                VoiceRange::new("中音", 55, 71, false),
                VoiceRange::new("中高音", 60, 77, false),
                VoiceRange::new("高音", 67, 86, false),
            ],
        }
    }

    pub fn validate(&self) -> Result<(), VoiceLeadingError> {
        let count = self.voices.len();
        if !(MIN_VOICE_COUNT..=MAX_VOICE_COUNT).contains(&count) {
            return Err(VoiceLeadingError::InvalidVoiceCount(count));
        }
        for (idx, voice) in self.voices.iter().enumerate() {
            if voice.min_midi > MAX_MIDI_NOTE
                || voice.max_midi > MAX_MIDI_NOTE
                || voice.min_midi > voice.max_midi
            {
                return Err(VoiceLeadingError::InvalidVoiceRange {
                    voice_index: idx,
                    min_midi: voice.min_midi,
                    max_midi: voice.max_midi,
                });
            }
            if idx > 0 && self.voices[idx - 1].center_midi() > voice.center_midi() {
                return Err(VoiceLeadingError::UnorderedVoiceRanges {
                    lower_index: idx - 1,
                    upper_index: idx,
                });
            }
        }
        Ok(())
    }

    pub fn voice_count(&self) -> usize {
        self.voices.len()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VoiceLeadingStyle {
    ClassicalSatb,
    JazzSmooth,
    PopOpen,
    CinematicWide,
    MinimalMotion,
}

impl VoiceLeadingStyle {
    pub fn name_zh(self) -> &'static str {
        match self {
            Self::ClassicalSatb => "古典四部规范",
            Self::JazzSmooth => "爵士平滑引导音",
            Self::PopOpen => "流行开放排列",
            Self::CinematicWide => "影视宽广声部",
            Self::MinimalMotion => "最小移动距离",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConstraintWeights {
    pub semitone_motion_cost: i64,
    pub bass_motion_cost: i64,
    pub max_single_leap_semitones: u8,
    pub leap_penalty: i64,
    pub common_tone_bonus: i64,
    pub stepwise_motion_bonus: i64,
    pub parallel_fifth_penalty: i64,
    pub parallel_octave_penalty: i64,
    pub voice_crossing_penalty: i64,
    pub voice_overlap_penalty: i64,
    pub outer_voice_contrary_bonus: i64,
    pub guide_tone_resolution_bonus: i64,
    pub spacing_max_upper_gap: u8,
    pub spacing_violation_penalty: i64,
    pub missing_tone_penalty: i64,
    pub missing_guide_tone_penalty: i64,
    pub register_center_bias: i64,
}

impl ConstraintWeights {
    pub fn for_style(style: VoiceLeadingStyle) -> Self {
        match style {
            VoiceLeadingStyle::ClassicalSatb => Self {
                semitone_motion_cost: 12,
                bass_motion_cost: 6,
                max_single_leap_semitones: 5,
                leap_penalty: 35,
                common_tone_bonus: 28,
                stepwise_motion_bonus: 18,
                parallel_fifth_penalty: 420,
                parallel_octave_penalty: 480,
                voice_crossing_penalty: 360,
                voice_overlap_penalty: 180,
                outer_voice_contrary_bonus: 30,
                guide_tone_resolution_bonus: 42,
                spacing_max_upper_gap: 12,
                spacing_violation_penalty: 110,
                missing_tone_penalty: 140,
                missing_guide_tone_penalty: 240,
                register_center_bias: 3,
            },
            VoiceLeadingStyle::JazzSmooth => Self {
                semitone_motion_cost: 16,
                bass_motion_cost: 5,
                max_single_leap_semitones: 4,
                leap_penalty: 40,
                common_tone_bonus: 36,
                stepwise_motion_bonus: 24,
                parallel_fifth_penalty: 120,
                parallel_octave_penalty: 220,
                voice_crossing_penalty: 260,
                voice_overlap_penalty: 90,
                outer_voice_contrary_bonus: 22,
                guide_tone_resolution_bonus: 65,
                spacing_max_upper_gap: 10,
                spacing_violation_penalty: 80,
                missing_tone_penalty: 90,
                missing_guide_tone_penalty: 280,
                register_center_bias: 4,
            },
            VoiceLeadingStyle::PopOpen => Self {
                semitone_motion_cost: 14,
                bass_motion_cost: 4,
                max_single_leap_semitones: 7,
                leap_penalty: 22,
                common_tone_bonus: 30,
                stepwise_motion_bonus: 16,
                parallel_fifth_penalty: 80,
                parallel_octave_penalty: 150,
                voice_crossing_penalty: 220,
                voice_overlap_penalty: 70,
                outer_voice_contrary_bonus: 16,
                guide_tone_resolution_bonus: 24,
                spacing_max_upper_gap: 16,
                spacing_violation_penalty: 50,
                missing_tone_penalty: 110,
                missing_guide_tone_penalty: 190,
                register_center_bias: 2,
            },
            VoiceLeadingStyle::CinematicWide => Self {
                semitone_motion_cost: 10,
                bass_motion_cost: 4,
                max_single_leap_semitones: 9,
                leap_penalty: 18,
                common_tone_bonus: 32,
                stepwise_motion_bonus: 14,
                parallel_fifth_penalty: 160,
                parallel_octave_penalty: 190,
                voice_crossing_penalty: 300,
                voice_overlap_penalty: 120,
                outer_voice_contrary_bonus: 38,
                guide_tone_resolution_bonus: 30,
                spacing_max_upper_gap: 19,
                spacing_violation_penalty: 40,
                missing_tone_penalty: 100,
                missing_guide_tone_penalty: 210,
                register_center_bias: 2,
            },
            VoiceLeadingStyle::MinimalMotion => Self {
                semitone_motion_cost: 28,
                bass_motion_cost: 18,
                max_single_leap_semitones: 3,
                leap_penalty: 55,
                common_tone_bonus: 45,
                stepwise_motion_bonus: 26,
                parallel_fifth_penalty: 60,
                parallel_octave_penalty: 90,
                voice_crossing_penalty: 200,
                voice_overlap_penalty: 60,
                outer_voice_contrary_bonus: 10,
                guide_tone_resolution_bonus: 20,
                spacing_max_upper_gap: 14,
                spacing_violation_penalty: 45,
                missing_tone_penalty: 120,
                missing_guide_tone_penalty: 180,
                register_center_bias: 1,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SolverConfig {
    pub style: VoiceLeadingStyle,
    pub weights: ConstraintWeights,
    pub allow_inversions: bool,
    pub allow_voice_crossing: bool,
    pub allow_omitted_fifth: bool,
    pub beam_width: usize,
}

impl SolverConfig {
    pub fn from_style(style: VoiceLeadingStyle) -> Self {
        Self {
            style,
            weights: ConstraintWeights::for_style(style),
            allow_inversions: false,
            allow_voice_crossing: false,
            allow_omitted_fifth: true,
            beam_width: 24,
        }
    }

    pub fn validate(&self) -> Result<(), VoiceLeadingError> {
        if !(MIN_BEAM_WIDTH..=MAX_BEAM_WIDTH).contains(&self.beam_width) {
            return Err(VoiceLeadingError::InvalidBeamWidth(self.beam_width));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VoiceMotionType {
    CommonTone,
    Stepwise,
    Skip,
    Leap,
}

impl VoiceMotionType {
    pub fn classify(delta_abs: u8, leap_threshold: u8) -> Self {
        if delta_abs == 0 {
            Self::CommonTone
        } else if delta_abs <= 2 {
            Self::Stepwise
        } else if delta_abs <= leap_threshold {
            Self::Skip
        } else {
            Self::Leap
        }
    }

    pub fn name_zh(self) -> &'static str {
        match self {
            Self::CommonTone => "共同音保持",
            Self::Stepwise => "级进",
            Self::Skip => "小跳",
            Self::Leap => "大跳",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransitionCostBreakdown {
    pub motion_cost: i64,
    pub leap_cost: i64,
    pub common_tone_bonus: i64,
    pub stepwise_bonus: i64,
    pub parallel_fifth_cost: i64,
    pub parallel_octave_cost: i64,
    pub crossing_cost: i64,
    pub overlap_cost: i64,
    pub contrary_bonus: i64,
    pub guide_tone_bonus: i64,
    pub spacing_cost: i64,
    pub total_cost: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransitionReport {
    pub from_chord_id: String,
    pub to_chord_id: String,
    pub voice_deltas: Vec<i8>,
    pub motion_types: Vec<VoiceMotionType>,
    pub common_tones_kept: usize,
    pub parallel_fifths: Vec<(usize, usize)>,
    pub parallel_octaves: Vec<(usize, usize)>,
    pub voice_crossings: Vec<(usize, usize)>,
    pub voice_overlaps: Vec<(usize, usize)>,
    pub outer_contrary_motion: bool,
    pub guide_tone_resolutions: usize,
    pub total_semitone_motion: u32,
    pub breakdown: TransitionCostBreakdown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SolvedChordVoicing {
    pub chord_id: String,
    pub chord_name: String,
    pub bar_index: u32,
    pub beat_offset_ticks: u64,
    pub duration_ticks: u64,
    pub midi_notes: Vec<u8>,
    pub static_cost: i64,
    pub missing_tones: Vec<PitchClass>,
    pub is_locked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgressionSummary {
    pub chord_count: usize,
    pub voice_count: usize,
    pub total_semitone_motion: u32,
    pub avg_motion_per_transition_bps: u32,
    pub max_single_voice_leap: u8,
    pub common_tone_retention_bps: u32,
    pub parallel_fifth_count: usize,
    pub parallel_octave_count: usize,
    pub voice_crossing_count: usize,
    pub voice_overlap_count: usize,
    pub guide_tone_resolution_count: usize,
    pub total_cost: i64,
    pub smoothness_score_bps: u32,
    pub checksum: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SolvedProgression {
    pub style: VoiceLeadingStyle,
    pub profile_name: String,
    pub voicings: Vec<SolvedChordVoicing>,
    pub transitions: Vec<TransitionReport>,
    pub summary: ProgressionSummary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ViolationKind {
    ParallelFifth,
    ParallelOctave,
    VoiceCrossing,
    VoiceOverlap,
    OutOfRange,
    ExcessiveSpacing,
    MissingGuideTone,
    LargeLeap,
}

impl ViolationKind {
    pub fn severity_zh(self) -> &'static str {
        match self {
            Self::ParallelFifth | Self::ParallelOctave | Self::VoiceCrossing | Self::OutOfRange => {
                "高"
            }
            Self::VoiceOverlap | Self::ExcessiveSpacing | Self::MissingGuideTone => "中",
            Self::LargeLeap => "低",
        }
    }

    pub fn name_zh(self) -> &'static str {
        match self {
            Self::ParallelFifth => "平行五度",
            Self::ParallelOctave => "平行八度/同度",
            Self::VoiceCrossing => "声部交叉",
            Self::VoiceOverlap => "声部超越重叠",
            Self::OutOfRange => "超出声部音域",
            Self::ExcessiveSpacing => "相邻声部间距过大",
            Self::MissingGuideTone => "缺少核心引导音",
            Self::LargeLeap => "单声部大跳",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceLeadingViolation {
    pub kind: ViolationKind,
    pub chord_id: String,
    pub voice_pair: Option<(usize, usize)>,
    pub message_zh: String,
    pub hint_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgressionDiff {
    pub left_style: VoiceLeadingStyle,
    pub right_style: VoiceLeadingStyle,
    pub cost_delta: i64,
    pub motion_delta: i64,
    pub parallel_fifth_delta: i64,
    pub parallel_octave_delta: i64,
    pub smoothness_bps_delta: i64,
    pub changed_chord_ids: Vec<String>,
    pub per_chord_changed_voices: BTreeMap<String, Vec<usize>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SolverSnapshot {
    pub style: VoiceLeadingStyle,
    pub profile_name: String,
    pub chord_voicings: BTreeMap<String, Vec<u8>>,
    pub total_cost: i64,
    pub total_semitone_motion: u32,
    pub checksum: u64,
}

impl SolverSnapshot {
    pub fn from_solved(solved: &SolvedProgression) -> Self {
        let mut chord_voicings = BTreeMap::new();
        for voicing in &solved.voicings {
            chord_voicings.insert(voicing.chord_id.clone(), voicing.midi_notes.clone());
        }
        let mut snap = Self {
            style: solved.style,
            profile_name: solved.profile_name.clone(),
            chord_voicings,
            total_cost: solved.summary.total_cost,
            total_semitone_motion: solved.summary.total_semitone_motion,
            checksum: 0,
        };
        snap.checksum = snap.compute_checksum();
        snap
    }

    pub fn compute_checksum(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        fnv1a_update_str(&mut hash, self.style.name_zh());
        fnv1a_update_str(&mut hash, &self.profile_name);
        fnv1a_update_i64(&mut hash, self.total_cost);
        fnv1a_update_u64(&mut hash, u64::from(self.total_semitone_motion));
        fnv1a_update_u64(&mut hash, self.chord_voicings.len() as u64);
        for (id, notes) in &self.chord_voicings {
            fnv1a_update_str(&mut hash, id);
            fnv1a_update_u64(&mut hash, notes.len() as u64);
            fnv1a_update_bytes(&mut hash, notes);
        }
        hash
    }

    pub fn verify(&self) -> Result<(), VoiceLeadingError> {
        let actual = self.compute_checksum();
        if actual != self.checksum {
            return Err(VoiceLeadingError::SnapshotChecksumMismatch {
                expected: self.checksum,
                actual,
            });
        }
        Ok(())
    }
}

fn evaluate_static_voicing(
    notes: &[u8],
    chord: &ChordSymbol,
    profile: &VoiceRegisterProfile,
    config: &SolverConfig,
) -> (i64, Vec<PitchClass>) {
    let required = chord.pitch_classes();
    let guides = chord.guide_tones();
    let omittable_fifth = if config.allow_omitted_fifth {
        chord.omittable_fifth()
    } else {
        None
    };

    let mut present = BTreeSet::new();
    let mut center_penalty = 0i64;
    for (idx, midi) in notes.iter().enumerate() {
        present.insert(PitchClass::from_midi(*midi));
        let center = i64::from(profile.voices[idx].center_midi());
        center_penalty += (i64::from(*midi) - center).abs() * config.weights.register_center_bias;
    }

    let mut missing = Vec::new();
    let mut missing_cost = 0i64;
    for pc in &required {
        if !present.contains(pc) {
            if omittable_fifth == Some(*pc) {
                continue;
            }
            missing.push(*pc);
            if guides.contains(pc) {
                missing_cost += config.weights.missing_guide_tone_penalty;
            } else {
                missing_cost += config.weights.missing_tone_penalty;
            }
        }
    }

    let mut spacing_cost = 0i64;
    let mut crossing_cost = 0i64;
    for idx in 1..notes.len() {
        if notes[idx - 1] > notes[idx] {
            crossing_cost += config.weights.voice_crossing_penalty;
        } else if idx >= 2 {
            let gap = notes[idx] - notes[idx - 1];
            if gap > config.weights.spacing_max_upper_gap {
                spacing_cost += config.weights.spacing_violation_penalty
                    * i64::from(gap - config.weights.spacing_max_upper_gap);
            }
        }
    }

    let mut bass_penalty = 0i64;
    if let Some(first) = notes.first() {
        let bass_pc = PitchClass::from_midi(*first);
        if bass_pc != chord.bass_pitch_class() && !config.allow_inversions {
            bass_penalty += config.weights.missing_tone_penalty * 2;
        }
    }

    (
        center_penalty + missing_cost + spacing_cost + crossing_cost + bass_penalty,
        missing,
    )
}

fn collect_pitches_in_range(range: &VoiceRange, allowed_pcs: &BTreeSet<PitchClass>) -> Vec<u8> {
    let mut out = Vec::new();
    for midi in range.min_midi..=range.max_midi {
        if allowed_pcs.contains(&PitchClass::from_midi(midi)) {
            out.push(midi);
        }
    }
    out
}

fn pick_closest_to_center(mut pitches: Vec<u8>, center: u8, limit: usize) -> Vec<u8> {
    pitches.sort_by_key(|m| ((i16::from(*m) - i16::from(center)).abs(), *m));
    pitches.truncate(limit);
    pitches.sort();
    pitches
}

fn expand_voicing_candidates(
    voice_idx: usize,
    per_voice_options: &[Vec<u8>],
    current: &mut Vec<u8>,
    config: &SolverConfig,
    chord: &ChordSymbol,
    profile: &VoiceRegisterProfile,
    scored: &mut BTreeMap<(i64, Vec<u8>), Vec<PitchClass>>,
    max_collected: usize,
) {
    if scored.len() >= max_collected && voice_idx == 0 {
        return;
    }
    if voice_idx == per_voice_options.len() {
        let (cost, missing) = evaluate_static_voicing(current, chord, profile, config);
        let key = (cost, current.clone());
        scored.entry(key).or_insert(missing);
        if scored.len() > max_collected {
            if let Some(last_key) = scored.keys().next_back().cloned() {
                scored.remove(&last_key);
            }
        }
        return;
    }

    let prev = current.last().copied();
    for midi in &per_voice_options[voice_idx] {
        if !config.allow_voice_crossing {
            if let Some(lower) = prev {
                if *midi < lower {
                    continue;
                }
            }
        }
        current.push(*midi);
        expand_voicing_candidates(
            voice_idx + 1,
            per_voice_options,
            current,
            config,
            chord,
            profile,
            scored,
            max_collected,
        );
        current.pop();
    }
}

pub fn generate_voicing_candidates(
    chord: &ChordSymbol,
    profile: &VoiceRegisterProfile,
    config: &SolverConfig,
) -> Result<Vec<(Vec<u8>, i64, Vec<PitchClass>)>, VoiceLeadingError> {
    profile.validate()?;
    config.validate()?;
    if chord.duration_ticks == 0 {
        return Err(VoiceLeadingError::InvalidChordDuration {
            chord_id: chord.chord_id.clone(),
        });
    }

    if let Some(locked) = &chord.locked_voicing {
        if locked.len() != profile.voice_count() {
            return Err(VoiceLeadingError::LockedVoicingCountMismatch {
                chord_id: chord.chord_id.clone(),
                expected: profile.voice_count(),
                actual: locked.len(),
            });
        }
        for (idx, midi) in locked.iter().enumerate() {
            let range = &profile.voices[idx];
            if !range.contains(*midi) {
                return Err(VoiceLeadingError::LockedVoicingOutOfRange {
                    chord_id: chord.chord_id.clone(),
                    voice_index: idx,
                    midi: *midi,
                    min_midi: range.min_midi,
                    max_midi: range.max_midi,
                });
            }
        }
        let (cost, missing) = evaluate_static_voicing(locked, chord, profile, config);
        return Ok(vec![(locked.clone(), cost, missing)]);
    }

    let chord_pcs = chord.pitch_classes();
    let bass_pc = chord.bass_pitch_class();
    let mut bass_only = BTreeSet::new();
    bass_only.insert(bass_pc);

    let per_voice_limit = if profile.voice_count() <= 4 { 4 } else { 3 };
    let mut per_voice_options = Vec::with_capacity(profile.voice_count());
    for (idx, range) in profile.voices.iter().enumerate() {
        let mut opts = if idx == 0 && !config.allow_inversions {
            collect_pitches_in_range(range, &bass_only)
        } else {
            collect_pitches_in_range(range, &chord_pcs)
        };
        if opts.is_empty() {
            opts = collect_pitches_in_range(range, &chord_pcs);
        }
        if opts.is_empty() {
            return Err(VoiceLeadingError::NoValidCandidate {
                chord_id: chord.chord_id.clone(),
            });
        }
        per_voice_options.push(pick_closest_to_center(
            opts,
            range.center_midi(),
            per_voice_limit,
        ));
    }

    let max_collected = config.beam_width.saturating_mul(2).max(16);
    let mut scored = BTreeMap::new();
    let mut current = Vec::with_capacity(profile.voice_count());
    expand_voicing_candidates(
        0,
        &per_voice_options,
        &mut current,
        config,
        chord,
        profile,
        &mut scored,
        max_collected,
    );

    if scored.is_empty() {
        return Err(VoiceLeadingError::NoValidCandidate {
            chord_id: chord.chord_id.clone(),
        });
    }

    let mut result = Vec::new();
    for ((cost, notes), missing) in scored.into_iter().take(config.beam_width) {
        result.push((notes, cost, missing));
    }
    Ok(result)
}

fn is_perfect_fifth(low: u8, high: u8) -> bool {
    let diff = high.saturating_sub(low);
    diff > 0 && diff % 12 == 7
}

fn is_perfect_octave_or_unison(low: u8, high: u8) -> bool {
    high >= low && (high - low) % 12 == 0
}

fn is_guide_tone_resolution(
    prev_midi: u8,
    curr_midi: u8,
    prev_chord: &ChordSymbol,
    curr_chord: &ChordSymbol,
) -> bool {
    let prev_pc = PitchClass::from_midi(prev_midi);
    let curr_pc = PitchClass::from_midi(curr_midi);
    let prev_guides = prev_chord.guide_tones();
    if !prev_guides.contains(&prev_pc) {
        return false;
    }
    let delta = i16::from(curr_midi) - i16::from(prev_midi);
    if delta == -1 || delta == -2 || delta == 1 {
        return curr_chord.guide_tones().contains(&curr_pc) || delta == -1 || delta == 1;
    }
    false
}

pub fn evaluate_transition(
    prev: &[u8],
    curr: &[u8],
    prev_chord: &ChordSymbol,
    curr_chord: &ChordSymbol,
    config: &SolverConfig,
) -> TransitionReport {
    let n = prev.len().min(curr.len());
    let mut voice_deltas = Vec::with_capacity(n);
    let mut motion_types = Vec::with_capacity(n);
    let mut total_semitone_motion = 0u32;
    let mut motion_cost = 0i64;
    let mut leap_cost = 0i64;
    let mut common_tone_bonus = 0i64;
    let mut stepwise_bonus = 0i64;
    let mut common_tones_kept = 0usize;
    let mut guide_tone_resolutions = 0usize;

    for i in 0..n {
        let delta = i16::from(curr[i]) - i16::from(prev[i]);
        let abs_delta = delta.unsigned_abs() as u8;
        voice_deltas.push(delta.clamp(-127, 127) as i8);
        total_semitone_motion += u32::from(abs_delta);

        let mtype = VoiceMotionType::classify(abs_delta, config.weights.max_single_leap_semitones);
        motion_types.push(mtype);

        let weight = if i == 0 {
            config.weights.bass_motion_cost
        } else {
            config.weights.semitone_motion_cost
        };
        motion_cost += i64::from(abs_delta) * weight;

        match mtype {
            VoiceMotionType::CommonTone => {
                common_tones_kept += 1;
                common_tone_bonus += config.weights.common_tone_bonus;
            }
            VoiceMotionType::Stepwise => {
                stepwise_bonus += config.weights.stepwise_motion_bonus;
            }
            VoiceMotionType::Leap => {
                let excess = i64::from(abs_delta - config.weights.max_single_leap_semitones);
                leap_cost += config.weights.leap_penalty + excess * 10;
            }
            VoiceMotionType::Skip => {}
        }

        if is_guide_tone_resolution(prev[i], curr[i], prev_chord, curr_chord) {
            guide_tone_resolutions += 1;
        }
    }

    let mut parallel_fifths = Vec::new();
    let mut parallel_octaves = Vec::new();
    let mut voice_crossings = Vec::new();
    let mut voice_overlaps = Vec::new();

    for i in 0..n {
        for j in (i + 1)..n {
            if curr[i] > curr[j] {
                voice_crossings.push((i, j));
            }
            if curr[i] > prev[j] || curr[j] < prev[i] {
                voice_overlaps.push((i, j));
            }
            let d_i = voice_deltas[i];
            let d_j = voice_deltas[j];
            if d_i != 0 && d_j != 0 && prev[i] <= prev[j] && curr[i] <= curr[j] {
                if is_perfect_fifth(prev[i], prev[j])
                    && is_perfect_fifth(curr[i], curr[j])
                    && (d_i > 0) == (d_j > 0)
                {
                    parallel_fifths.push((i, j));
                }
                if is_perfect_octave_or_unison(prev[i], prev[j])
                    && is_perfect_octave_or_unison(curr[i], curr[j])
                    && (d_i > 0) == (d_j > 0)
                {
                    parallel_octaves.push((i, j));
                }
            }
        }
    }

    let outer_contrary_motion = if n >= 2 {
        let bass_d = voice_deltas[0];
        let sop_d = voice_deltas[n - 1];
        (bass_d > 0 && sop_d < 0) || (bass_d < 0 && sop_d > 0)
    } else {
        false
    };

    let parallel_fifth_cost = parallel_fifths.len() as i64 * config.weights.parallel_fifth_penalty;
    let parallel_octave_cost =
        parallel_octaves.len() as i64 * config.weights.parallel_octave_penalty;
    let crossing_cost = voice_crossings.len() as i64 * config.weights.voice_crossing_penalty;
    let overlap_cost = voice_overlaps.len() as i64 * config.weights.voice_overlap_penalty;
    let contrary_bonus = if outer_contrary_motion {
        config.weights.outer_voice_contrary_bonus
    } else {
        0
    };
    let guide_tone_bonus =
        guide_tone_resolutions as i64 * config.weights.guide_tone_resolution_bonus;

    let total_cost = motion_cost
        + leap_cost
        + parallel_fifth_cost
        + parallel_octave_cost
        + crossing_cost
        + overlap_cost
        - common_tone_bonus
        - stepwise_bonus
        - contrary_bonus
        - guide_tone_bonus;

    TransitionReport {
        from_chord_id: prev_chord.chord_id.clone(),
        to_chord_id: curr_chord.chord_id.clone(),
        voice_deltas,
        motion_types,
        common_tones_kept,
        parallel_fifths,
        parallel_octaves,
        voice_crossings,
        voice_overlaps,
        outer_contrary_motion,
        guide_tone_resolutions,
        total_semitone_motion,
        breakdown: TransitionCostBreakdown {
            motion_cost,
            leap_cost,
            common_tone_bonus,
            stepwise_bonus,
            parallel_fifth_cost,
            parallel_octave_cost,
            crossing_cost,
            overlap_cost,
            contrary_bonus,
            guide_tone_bonus,
            spacing_cost: 0,
            total_cost,
        },
    }
}

fn validate_progression(chords: &[ChordSymbol]) -> Result<(), VoiceLeadingError> {
    if chords.is_empty() {
        return Err(VoiceLeadingError::EmptyProgression);
    }
    let mut seen_ids = BTreeSet::new();
    for (idx, chord) in chords.iter().enumerate() {
        if !seen_ids.insert(chord.chord_id.as_str()) {
            return Err(VoiceLeadingError::DuplicateChordId(chord.chord_id.clone()));
        }
        if chord.duration_ticks == 0 {
            return Err(VoiceLeadingError::InvalidChordDuration {
                chord_id: chord.chord_id.clone(),
            });
        }
        if idx > 0 && chord.timeline_key() < chords[idx - 1].timeline_key() {
            return Err(VoiceLeadingError::NonMonotonicTimeline {
                prev_id: chords[idx - 1].chord_id.clone(),
                curr_id: chord.chord_id.clone(),
            });
        }
    }
    Ok(())
}

pub fn solve_pair(
    prev_voicing: &[u8],
    prev_chord: &ChordSymbol,
    next_chord: &ChordSymbol,
    profile: &VoiceRegisterProfile,
    config: &SolverConfig,
) -> Result<(SolvedChordVoicing, TransitionReport), VoiceLeadingError> {
    let candidates = generate_voicing_candidates(next_chord, profile, config)?;
    let mut best: Option<(i64, usize, TransitionReport)> = None;
    for (idx, (notes, static_cost, _)) in candidates.iter().enumerate() {
        let report = evaluate_transition(prev_voicing, notes, prev_chord, next_chord, config);
        let combined = *static_cost + report.breakdown.total_cost;
        if best
            .as_ref()
            .is_none_or(|(b_cost, _, _)| combined < *b_cost)
        {
            best = Some((combined, idx, report));
        }
    }
    let Some((_, best_idx, report)) = best else {
        return Err(VoiceLeadingError::NoValidCandidate {
            chord_id: next_chord.chord_id.clone(),
        });
    };
    let (midi_notes, static_cost, missing_tones) = candidates[best_idx].clone();
    Ok((
        SolvedChordVoicing {
            chord_id: next_chord.chord_id.clone(),
            chord_name: next_chord.display_name(),
            bar_index: next_chord.bar_index,
            beat_offset_ticks: next_chord.beat_offset_ticks,
            duration_ticks: next_chord.duration_ticks,
            midi_notes,
            static_cost,
            missing_tones,
            is_locked: next_chord.locked_voicing.is_some(),
        },
        report,
    ))
}

fn compute_progression_checksum(
    style: VoiceLeadingStyle,
    profile_name: &str,
    voicings: &[SolvedChordVoicing],
    total_cost: i64,
) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    fnv1a_update_str(&mut hash, style.name_zh());
    fnv1a_update_str(&mut hash, profile_name);
    fnv1a_update_i64(&mut hash, total_cost);
    fnv1a_update_u64(&mut hash, voicings.len() as u64);
    for v in voicings {
        fnv1a_update_str(&mut hash, &v.chord_id);
        fnv1a_update_u64(&mut hash, u64::from(v.bar_index));
        fnv1a_update_u64(&mut hash, v.beat_offset_ticks);
        fnv1a_update_bytes(&mut hash, &v.midi_notes);
    }
    hash
}

pub fn solve_progression(
    chords: &[ChordSymbol],
    profile: &VoiceRegisterProfile,
    config: &SolverConfig,
) -> Result<SolvedProgression, VoiceLeadingError> {
    profile.validate()?;
    config.validate()?;
    validate_progression(chords)?;

    let mut all_candidates = Vec::with_capacity(chords.len());
    for chord in chords {
        all_candidates.push(generate_voicing_candidates(chord, profile, config)?);
    }

    let first_len = all_candidates[0].len();
    let mut dp_cost: Vec<Vec<i64>> = Vec::with_capacity(chords.len());
    let mut dp_back: Vec<Vec<usize>> = Vec::with_capacity(chords.len());

    let mut first_costs = Vec::with_capacity(first_len);
    for (_, static_cost, _) in &all_candidates[0] {
        first_costs.push(*static_cost);
    }
    dp_cost.push(first_costs);
    dp_back.push(vec![0; first_len]);

    for t in 1..chords.len() {
        let prev_layer = &all_candidates[t - 1];
        let curr_layer = &all_candidates[t];
        let mut curr_costs = Vec::with_capacity(curr_layer.len());
        let mut curr_backs = Vec::with_capacity(curr_layer.len());
        for (curr_notes, curr_static, _) in curr_layer {
            let mut best_cost: Option<i64> = None;
            let mut best_prev = 0usize;
            for (p_idx, (prev_notes, _, _)) in prev_layer.iter().enumerate() {
                let transition =
                    evaluate_transition(prev_notes, curr_notes, &chords[t - 1], &chords[t], config);
                let candidate_cost =
                    dp_cost[t - 1][p_idx] + *curr_static + transition.breakdown.total_cost;
                if best_cost.is_none_or(|b| candidate_cost < b) {
                    best_cost = Some(candidate_cost);
                    best_prev = p_idx;
                }
            }
            let Some(chosen_cost) = best_cost else {
                return Err(VoiceLeadingError::SolverInternalState(format!(
                    "和弦层 {t} 缺少有效前驱状态"
                )));
            };
            curr_costs.push(chosen_cost);
            curr_backs.push(best_prev);
        }
        dp_cost.push(curr_costs);
        dp_back.push(curr_backs);
    }

    let last_t = chords.len() - 1;
    let mut best_last_idx = 0usize;
    let mut best_last_cost = dp_cost[last_t][0];
    for (idx, cost) in dp_cost[last_t].iter().enumerate().skip(1) {
        if *cost < best_last_cost {
            best_last_cost = *cost;
            best_last_idx = idx;
        }
    }

    let mut path = vec![0usize; chords.len()];
    path[last_t] = best_last_idx;
    for t in (1..chords.len()).rev() {
        path[t - 1] = dp_back[t][path[t]];
    }

    let mut voicings = Vec::with_capacity(chords.len());
    for (t, chord) in chords.iter().enumerate() {
        let (midi_notes, static_cost, missing_tones) = all_candidates[t][path[t]].clone();
        voicings.push(SolvedChordVoicing {
            chord_id: chord.chord_id.clone(),
            chord_name: chord.display_name(),
            bar_index: chord.bar_index,
            beat_offset_ticks: chord.beat_offset_ticks,
            duration_ticks: chord.duration_ticks,
            midi_notes,
            static_cost,
            missing_tones,
            is_locked: chord.locked_voicing.is_some(),
        });
    }

    let mut transitions = Vec::with_capacity(chords.len().saturating_sub(1));
    let mut total_semitone_motion = 0u32;
    let mut max_single_voice_leap = 0u8;
    let mut common_tones_total = 0usize;
    let mut parallel_fifth_count = 0usize;
    let mut parallel_octave_count = 0usize;
    let mut voice_crossing_count = 0usize;
    let mut voice_overlap_count = 0usize;
    let mut guide_tone_resolution_count = 0usize;

    for t in 1..chords.len() {
        let report = evaluate_transition(
            &voicings[t - 1].midi_notes,
            &voicings[t].midi_notes,
            &chords[t - 1],
            &chords[t],
            config,
        );
        total_semitone_motion += report.total_semitone_motion;
        for d in &report.voice_deltas {
            max_single_voice_leap = max_single_voice_leap.max(d.unsigned_abs());
        }
        common_tones_total += report.common_tones_kept;
        parallel_fifth_count += report.parallel_fifths.len();
        parallel_octave_count += report.parallel_octaves.len();
        voice_crossing_count += report.voice_crossings.len();
        voice_overlap_count += report.voice_overlaps.len();
        guide_tone_resolution_count += report.guide_tone_resolutions;
        transitions.push(report);
    }

    let trans_count = transitions.len() as u32;
    let voice_count = profile.voice_count();
    let avg_motion_per_transition_bps = if trans_count > 0 {
        (total_semitone_motion.saturating_mul(100)) / trans_count
    } else {
        0
    };
    let common_tone_retention_bps = if trans_count > 0 && voice_count > 0 {
        let denom = trans_count.saturating_mul(voice_count as u32);
        (common_tones_total as u32).saturating_mul(BPS_SCALE) / denom
    } else {
        BPS_SCALE
    };

    let penalty_deduction = (parallel_fifth_count as u32)
        .saturating_mul(900)
        .saturating_add((parallel_octave_count as u32).saturating_mul(1000))
        .saturating_add((voice_crossing_count as u32).saturating_mul(800))
        .saturating_add((voice_overlap_count as u32).saturating_mul(300))
        .saturating_add(avg_motion_per_transition_bps.saturating_mul(2));
    let smoothness_score_bps = BPS_SCALE.saturating_sub(penalty_deduction.min(BPS_SCALE));

    let checksum = compute_progression_checksum(
        config.style,
        &profile.profile_name,
        &voicings,
        best_last_cost,
    );

    Ok(SolvedProgression {
        style: config.style,
        profile_name: profile.profile_name.clone(),
        voicings,
        transitions,
        summary: ProgressionSummary {
            chord_count: chords.len(),
            voice_count,
            total_semitone_motion,
            avg_motion_per_transition_bps,
            max_single_voice_leap,
            common_tone_retention_bps,
            parallel_fifth_count,
            parallel_octave_count,
            voice_crossing_count,
            voice_overlap_count,
            guide_tone_resolution_count,
            total_cost: best_last_cost,
            smoothness_score_bps,
            checksum,
        },
    })
}

pub fn audit_solved_progression(
    solved: &SolvedProgression,
    profile: &VoiceRegisterProfile,
    config: &SolverConfig,
) -> Vec<VoiceLeadingViolation> {
    let mut violations = Vec::new();
    for voicing in &solved.voicings {
        for (idx, midi) in voicing.midi_notes.iter().enumerate() {
            if let Some(range) = profile.voices.get(idx) {
                if !range.contains(*midi) {
                    violations.push(VoiceLeadingViolation {
                        kind: ViolationKind::OutOfRange,
                        chord_id: voicing.chord_id.clone(),
                        voice_pair: None,
                        message_zh: format!(
                            "和弦 {} 的第 {} 声部音高 {} 超出音域 [{}, {}]",
                            voicing.chord_id, idx, midi, range.min_midi, range.max_midi
                        ),
                        hint_zh: String::from("调整目标声部音域或启用八度折返"),
                    });
                }
            }
        }
        if !voicing.missing_tones.is_empty() {
            violations.push(VoiceLeadingViolation {
                kind: ViolationKind::MissingGuideTone,
                chord_id: voicing.chord_id.clone(),
                voice_pair: None,
                message_zh: format!(
                    "和弦 {} 缺少 {} 个目标和弦音",
                    voicing.chord_id,
                    voicing.missing_tones.len()
                ),
                hint_zh: String::from("增加声部数量或允许省略五音以保留三音与七音"),
            });
        }
        for idx in 2..voicing.midi_notes.len() {
            if voicing.midi_notes[idx] >= voicing.midi_notes[idx - 1] {
                let gap = voicing.midi_notes[idx] - voicing.midi_notes[idx - 1];
                if gap > config.weights.spacing_max_upper_gap {
                    violations.push(VoiceLeadingViolation {
                        kind: ViolationKind::ExcessiveSpacing,
                        chord_id: voicing.chord_id.clone(),
                        voice_pair: Some((idx - 1, idx)),
                        message_zh: format!(
                            "和弦 {} 的声部 {} 与 {} 间距为 {} 半音，超过上限 {}",
                            voicing.chord_id,
                            idx - 1,
                            idx,
                            gap,
                            config.weights.spacing_max_upper_gap
                        ),
                        hint_zh: String::from("改用开放/密集平衡排列以收窄上声部间距"),
                    });
                }
            }
        }
    }

    for tr in &solved.transitions {
        for pair in &tr.parallel_fifths {
            violations.push(VoiceLeadingViolation {
                kind: ViolationKind::ParallelFifth,
                chord_id: tr.to_chord_id.clone(),
                voice_pair: Some(*pair),
                message_zh: format!(
                    "{} -> {} 在声部 {:?} 间出现平行五度",
                    tr.from_chord_id, tr.to_chord_id, pair
                ),
                hint_zh: String::from("提高平行五度惩罚权重或改用反向进行"),
            });
        }
        for pair in &tr.parallel_octaves {
            violations.push(VoiceLeadingViolation {
                kind: ViolationKind::ParallelOctave,
                chord_id: tr.to_chord_id.clone(),
                voice_pair: Some(*pair),
                message_zh: format!(
                    "{} -> {} 在声部 {:?} 间出现平行八度或同度",
                    tr.from_chord_id, tr.to_chord_id, pair
                ),
                hint_zh: String::from("提高平行八度惩罚权重或保持共同音"),
            });
        }
        for pair in &tr.voice_crossings {
            violations.push(VoiceLeadingViolation {
                kind: ViolationKind::VoiceCrossing,
                chord_id: tr.to_chord_id.clone(),
                voice_pair: Some(*pair),
                message_zh: format!(
                    "{} -> {} 在声部 {:?} 间出现声部交叉",
                    tr.from_chord_id, tr.to_chord_id, pair
                ),
                hint_zh: String::from("关闭 allow_voice_crossing 以强制保持声部高低顺序"),
            });
        }
        for pair in &tr.voice_overlaps {
            violations.push(VoiceLeadingViolation {
                kind: ViolationKind::VoiceOverlap,
                chord_id: tr.to_chord_id.clone(),
                voice_pair: Some(*pair),
                message_zh: format!(
                    "{} -> {} 在声部 {:?} 间出现声部超越重叠",
                    tr.from_chord_id, tr.to_chord_id, pair
                ),
                hint_zh: String::from("减小声部跃进幅度并优先采用级进连接"),
            });
        }
        for (idx, delta) in tr.voice_deltas.iter().enumerate() {
            if delta.unsigned_abs() > config.weights.max_single_leap_semitones {
                violations.push(VoiceLeadingViolation {
                    kind: ViolationKind::LargeLeap,
                    chord_id: tr.to_chord_id.clone(),
                    voice_pair: Some((idx, idx)),
                    message_zh: format!(
                        "{} -> {} 的第 {} 声部跳跃 {} 半音，超过阈值 {}",
                        tr.from_chord_id,
                        tr.to_chord_id,
                        idx,
                        delta.unsigned_abs(),
                        config.weights.max_single_leap_semitones
                    ),
                    hint_zh: String::from("增大 leap_penalty 或使用束搜索扩展候选排列"),
                });
            }
        }
    }

    violations
}

pub fn diff_solved_progressions(
    left: &SolvedProgression,
    right: &SolvedProgression,
) -> Result<ProgressionDiff, VoiceLeadingError> {
    if left.voicings.len() != right.voicings.len() {
        return Err(VoiceLeadingError::ProgressionLengthMismatch {
            left: left.voicings.len(),
            right: right.voicings.len(),
        });
    }
    let mut changed_chord_ids = Vec::new();
    let mut per_chord_changed_voices = BTreeMap::new();
    for (lv, rv) in left.voicings.iter().zip(right.voicings.iter()) {
        let mut diff_voices = Vec::new();
        for (idx, (lm, rm)) in lv.midi_notes.iter().zip(rv.midi_notes.iter()).enumerate() {
            if lm != rm {
                diff_voices.push(idx);
            }
        }
        if !diff_voices.is_empty() {
            changed_chord_ids.push(lv.chord_id.clone());
            per_chord_changed_voices.insert(lv.chord_id.clone(), diff_voices);
        }
    }

    Ok(ProgressionDiff {
        left_style: left.style,
        right_style: right.style,
        cost_delta: right.summary.total_cost - left.summary.total_cost,
        motion_delta: i64::from(right.summary.total_semitone_motion)
            - i64::from(left.summary.total_semitone_motion),
        parallel_fifth_delta: right.summary.parallel_fifth_count as i64
            - left.summary.parallel_fifth_count as i64,
        parallel_octave_delta: right.summary.parallel_octave_count as i64
            - left.summary.parallel_octave_count as i64,
        smoothness_bps_delta: i64::from(right.summary.smoothness_score_bps)
            - i64::from(left.summary.smoothness_score_bps),
        changed_chord_ids,
        per_chord_changed_voices,
    })
}

pub fn render_summary_zh(solved: &SolvedProgression) -> String {
    let s = &solved.summary;
    format!(
        "风格：{}｜音域方案：{}｜和弦数：{}｜声部数：{}｜总半音移动：{}｜最大单声部跳进：{}｜共同音保留率：{} bps｜平行五度：{}｜平行八度：{}｜平滑度评分：{} bps｜总代价：{}｜校验和：{:#018x}",
        solved.style.name_zh(),
        solved.profile_name,
        s.chord_count,
        s.voice_count,
        s.total_semitone_motion,
        s.max_single_voice_leap,
        s.common_tone_retention_bps,
        s.parallel_fifth_count,
        s.parallel_octave_count,
        s.smoothness_score_bps,
        s.total_cost,
        s.checksum,
    )
}

#[cfg(test)]
mod tests;
