use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const PPM_SCALE: u128 = 1_000_000;
const BPS_SCALE: u64 = 10_000;
const MAX_MIDI_NOTE: u8 = 127;
const MIN_VELOCITY: u8 = 1;
const MAX_VELOCITY: u8 = 127;
const LCG_MULTIPLIER: u64 = 6_364_136_223_846_793_005;
const LCG_INCREMENT: u64 = 1_442_695_040_888_963_407;
const TIMING_SEED_SALT: u64 = 0x517C_C1B7_2722_0A95;
const VELOCITY_SEED_SALT: u64 = 0x9E37_79B9_7F4A_7C15;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StrummingHarpError {
    EmptyVoicing,
    InvalidMidiNote {
        string_index: u8,
        midi_note: u8,
    },
    InvalidVelocity {
        string_index: u8,
        velocity: u8,
    },
    ZeroDurationNote {
        string_index: u8,
    },
    InvalidStringBounds {
        min_strings: usize,
        max_strings: usize,
    },
    StringCountOutOfRange {
        actual: usize,
        min_strings: usize,
        max_strings: usize,
    },
    ZeroPolyphonyLimit,
    InvalidStepBounds {
        min_step_ticks: u64,
        max_step_ticks: u64,
    },
    SpreadExceedsClipDuration {
        total_spread_ticks: u64,
        clip_duration_ticks: u64,
    },
    ZeroClipDuration,
    InvalidBpsValue {
        value: u16,
    },
    InvalidDecayRate {
        decay_per_step_bps: u16,
    },
    InvalidOctave {
        octave: i8,
    },
    MappedMidiOutOfRange {
        midi_value: i16,
    },
    EnharmonicConflictForbidden {
        pitch_class: u8,
    },
    NoteOutsideHarpScale {
        midi_note: u8,
    },
    AllNotesSuppressed,
}

impl fmt::Display for StrummingHarpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyVoicing => write!(f, "和弦声部音符列表不能为空"),
            Self::InvalidMidiNote {
                string_index,
                midi_note,
            } => write!(
                f,
                "弦号 {} 的 MIDI 音高 {} 超出合法范围 0..=127",
                string_index, midi_note
            ),
            Self::InvalidVelocity {
                string_index,
                velocity,
            } => write!(
                f,
                "弦号 {} 的力度 {} 超出合法范围 1..=127",
                string_index, velocity
            ),
            Self::ZeroDurationNote { string_index } => {
                write!(f, "弦号 {} 的音符时值必须大于 0", string_index)
            }
            Self::InvalidStringBounds {
                min_strings,
                max_strings,
            } => write!(
                f,
                "弦数约束无效：最小弦数 {} 大于最大弦数 {}",
                min_strings, max_strings
            ),
            Self::StringCountOutOfRange {
                actual,
                min_strings,
                max_strings,
            } => write!(
                f,
                "有效弦数 {} 超出允许范围 {}..={}",
                actual, min_strings, max_strings
            ),
            Self::ZeroPolyphonyLimit => write!(f, "最大复音数约束必须大于 0"),
            Self::InvalidStepBounds {
                min_step_ticks,
                max_step_ticks,
            } => write!(
                f,
                "步长约束无效：最小步长 {} 大于最大步长 {}",
                min_step_ticks, max_step_ticks
            ),
            Self::SpreadExceedsClipDuration {
                total_spread_ticks,
                clip_duration_ticks,
            } => write!(
                f,
                "扫弦展开总时长 {} 超过片段总时值 {}",
                total_spread_ticks, clip_duration_ticks
            ),
            Self::ZeroClipDuration => write!(f, "片段总时值必须大于 0"),
            Self::InvalidBpsValue { value } => {
                write!(f, "力度曲线比例基点 {} 必须大于 0", value)
            }
            Self::InvalidDecayRate { decay_per_step_bps } => write!(
                f,
                "指数衰减系数 {} 超出合法范围 1..=10000",
                decay_per_step_bps
            ),
            Self::InvalidOctave { octave } => {
                write!(f, "八度值 {} 超出竖琴合法音域 -1..=9", octave)
            }
            Self::MappedMidiOutOfRange { midi_value } => {
                write!(f, "踏板映射后的 MIDI 音高 {} 超出 0..=127 范围", midi_value)
            }
            Self::EnharmonicConflictForbidden { pitch_class } => write!(
                f,
                "当前策略禁止同音异名冲突，音高类 {} 存在多个踏板音级映射",
                pitch_class
            ),
            Self::NoteOutsideHarpScale { midi_note } => write!(
                f,
                "音符 {} 不在当前竖琴踏板音阶内，且当前策略不允许吸附",
                midi_note
            ),
            Self::AllNotesSuppressed => write!(f, "所有输入音符均已被抑制，无法生成扫弦事件"),
        }
    }
}

impl Error for StrummingHarpError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiatonicLetter {
    C,
    D,
    E,
    F,
    G,
    A,
    B,
}

impl DiatonicLetter {
    pub fn all() -> [Self; 7] {
        [
            Self::C,
            Self::D,
            Self::E,
            Self::F,
            Self::G,
            Self::A,
            Self::B,
        ]
    }

    pub fn natural_pitch_class(self) -> u8 {
        match self {
            Self::C => 0,
            Self::D => 2,
            Self::E => 4,
            Self::F => 5,
            Self::G => 7,
            Self::A => 9,
            Self::B => 11,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HarpPedalPosition {
    Flat,
    Natural,
    Sharp,
}

impl HarpPedalPosition {
    pub fn semitone_offset(self) -> i8 {
        match self {
            Self::Flat => -1,
            Self::Natural => 0,
            Self::Sharp => 1,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnharmonicConflict {
    pub pitch_class: u8,
    pub letters: Vec<DiatonicLetter>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HarpSnapMode {
    StrictPedalOnly,
    NearestPedalTone,
    UpwardPedalTone,
    DownwardPedalTone,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HarpPedalBoard {
    pedals: BTreeMap<DiatonicLetter, HarpPedalPosition>,
}

impl HarpPedalBoard {
    pub fn all_natural() -> Self {
        let mut pedals = BTreeMap::new();
        for letter in DiatonicLetter::all() {
            pedals.insert(letter, HarpPedalPosition::Natural);
        }
        Self { pedals }
    }

    pub fn from_map(entries: BTreeMap<DiatonicLetter, HarpPedalPosition>) -> Self {
        let mut board = Self::all_natural();
        for (letter, pos) in entries {
            board.pedals.insert(letter, pos);
        }
        board
    }

    pub fn set_pedal(&mut self, letter: DiatonicLetter, position: HarpPedalPosition) {
        self.pedals.insert(letter, position);
    }

    pub fn pedal_position(&self, letter: DiatonicLetter) -> HarpPedalPosition {
        match self.pedals.get(&letter) {
            Some(&pos) => pos,
            None => HarpPedalPosition::Natural,
        }
    }

    pub fn pitch_class_for_letter(&self, letter: DiatonicLetter) -> u8 {
        let base = i16::from(letter.natural_pitch_class());
        let shift = i16::from(self.pedal_position(letter).semitone_offset());
        (base + shift).rem_euclid(12) as u8
    }

    pub fn active_pitch_classes(&self) -> BTreeSet<u8> {
        let mut set = BTreeSet::new();
        for letter in DiatonicLetter::all() {
            set.insert(self.pitch_class_for_letter(letter));
        }
        set
    }

    pub fn detect_enharmonic_conflicts(&self) -> Vec<EnharmonicConflict> {
        let mut grouped: BTreeMap<u8, Vec<DiatonicLetter>> = BTreeMap::new();
        for letter in DiatonicLetter::all() {
            let pc = self.pitch_class_for_letter(letter);
            grouped.entry(pc).or_default().push(letter);
        }
        let mut conflicts = Vec::new();
        for (pitch_class, letters) in grouped {
            if letters.len() > 1 {
                conflicts.push(EnharmonicConflict {
                    pitch_class,
                    letters,
                });
            }
        }
        conflicts
    }

    pub fn map_diatonic_string(
        &self,
        letter: DiatonicLetter,
        octave: i8,
    ) -> Result<u8, StrummingHarpError> {
        if !(-1..=9).contains(&octave) {
            return Err(StrummingHarpError::InvalidOctave { octave });
        }
        let base = (i16::from(octave) + 1) * 12 + i16::from(letter.natural_pitch_class());
        let mapped = base + i16::from(self.pedal_position(letter).semitone_offset());
        if !(0..=i16::from(MAX_MIDI_NOTE)).contains(&mapped) {
            return Err(StrummingHarpError::MappedMidiOutOfRange { midi_value: mapped });
        }
        Ok(mapped as u8)
    }

    pub fn snap_midi_note(
        &self,
        midi_note: u8,
        snap_mode: HarpSnapMode,
    ) -> Result<u8, StrummingHarpError> {
        if midi_note > MAX_MIDI_NOTE {
            return Err(StrummingHarpError::InvalidMidiNote {
                string_index: 0,
                midi_note,
            });
        }
        let scale = self.active_pitch_classes();
        if scale.contains(&(midi_note % 12)) {
            return Ok(midi_note);
        }
        match snap_mode {
            HarpSnapMode::StrictPedalOnly => {
                Err(StrummingHarpError::NoteOutsideHarpScale { midi_note })
            }
            HarpSnapMode::UpwardPedalTone => {
                for candidate in (u16::from(midi_note) + 1)..=u16::from(MAX_MIDI_NOTE) {
                    let note = candidate as u8;
                    if scale.contains(&(note % 12)) {
                        return Ok(note);
                    }
                }
                for candidate in (0..u16::from(midi_note)).rev() {
                    let note = candidate as u8;
                    if scale.contains(&(note % 12)) {
                        return Ok(note);
                    }
                }
                Err(StrummingHarpError::NoteOutsideHarpScale { midi_note })
            }
            HarpSnapMode::DownwardPedalTone => {
                for candidate in (0..u16::from(midi_note)).rev() {
                    let note = candidate as u8;
                    if scale.contains(&(note % 12)) {
                        return Ok(note);
                    }
                }
                for candidate in (u16::from(midi_note) + 1)..=u16::from(MAX_MIDI_NOTE) {
                    let note = candidate as u8;
                    if scale.contains(&(note % 12)) {
                        return Ok(note);
                    }
                }
                Err(StrummingHarpError::NoteOutsideHarpScale { midi_note })
            }
            HarpSnapMode::NearestPedalTone => {
                for dist in 1_u8..=12_u8 {
                    let down = midi_note.checked_sub(dist);
                    let up = midi_note.checked_add(dist).filter(|&v| v <= MAX_MIDI_NOTE);
                    if let Some(d) = down
                        && scale.contains(&(d % 12))
                    {
                        return Ok(d);
                    }
                    if let Some(u) = up
                        && scale.contains(&(u % 12))
                    {
                        return Ok(u);
                    }
                }
                Err(StrummingHarpError::NoteOutsideHarpScale { midi_note })
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HarpVoicingPolicy {
    pub enabled: bool,
    pub pedal_board: HarpPedalBoard,
    pub snap_mode: HarpSnapMode,
    pub allow_enharmonic_unison: bool,
    pub suppress_enharmonic_duplicate_pitch: bool,
}

impl HarpVoicingPolicy {
    pub fn disabled() -> Self {
        Self {
            enabled: false,
            pedal_board: HarpPedalBoard::all_natural(),
            snap_mode: HarpSnapMode::NearestPedalTone,
            allow_enharmonic_unison: true,
            suppress_enharmonic_duplicate_pitch: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrumDirectionMode {
    Down,
    Up,
    Alternate { strum_index: u32, start_down: bool },
    CenterOut,
    DeterministicShuffle { seed: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolvedStrumDirection {
    Down,
    Up,
    CenterOut,
    DeterministicShuffle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoicingSortPolicy {
    AscendingPitch,
    DescendingPitch,
    PreserveStringOrder,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoicingConstraints {
    pub min_strings: usize,
    pub max_strings: usize,
    pub max_polyphony: usize,
    pub sort_policy: VoicingSortPolicy,
    pub suppress_duplicate_string: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VoicingStringNote {
    pub string_index: u8,
    pub midi_note: u8,
    pub base_velocity: u8,
    pub duration_ticks: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimingDistributionCurve {
    Linear,
    Accelerating,
    Decelerating,
    SCurve,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimingSpec {
    pub total_spread_ticks: u64,
    pub min_step_ticks: u64,
    pub max_step_ticks: u64,
    pub clip_duration_ticks: u64,
    pub distribution: TimingDistributionCurve,
    pub truncate_note_to_clip: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VelocityRampCurve {
    Flat,
    Crescendo {
        start_bps: u16,
        end_bps: u16,
    },
    Decrescendo {
        start_bps: u16,
        end_bps: u16,
    },
    ArchPeak {
        edge_bps: u16,
        peak_bps: u16,
    },
    ExponentialDecay {
        decay_per_step_bps: u16,
        floor_bps: u16,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HumanizeSpec {
    pub seed: u64,
    pub timing_jitter_ticks: u64,
    pub velocity_jitter: u8,
    pub preserve_first_note_anchor: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StrumHarpVoicingRequest {
    pub notes: Vec<VoicingStringNote>,
    pub direction: StrumDirectionMode,
    pub constraints: VoicingConstraints,
    pub timing: TimingSpec,
    pub velocity_ramp: VelocityRampCurve,
    pub harp_policy: HarpVoicingPolicy,
    pub humanize: HumanizeSpec,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeterministicLcg {
    state: u64,
}

impl DeterministicLcg {
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self
            .state
            .wrapping_mul(LCG_MULTIPLIER)
            .wrapping_add(LCG_INCREMENT);
        self.state
    }

    pub fn next_bounded(&mut self, bound: u64) -> u64 {
        if bound <= 1 {
            return 0;
        }
        (self.next_u64() >> 16) % bound
    }

    pub fn next_signed_offset(&mut self, max_abs: u64) -> i64 {
        if max_abs == 0 {
            return 0;
        }
        let span = max_abs.saturating_mul(2).saturating_add(1);
        let sampled = self.next_bounded(span);
        let shifted = i128::from(sampled) - i128::from(max_abs);
        shifted.clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SuppressionReason {
    DuplicateString,
    EnharmonicDuplicatePitch,
    PolyphonyLimitExceeded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SuppressedNoteRecord {
    pub string_index: u8,
    pub midi_note: u8,
    pub reason: SuppressionReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StrummedNoteEvent {
    pub order_index: usize,
    pub string_index: u8,
    pub source_midi_note: u8,
    pub midi_note: u8,
    pub offset_ticks: u64,
    pub duration_ticks: u64,
    pub velocity: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StrumAuditSummary {
    pub input_note_count: usize,
    pub emitted_note_count: usize,
    pub suppressed_note_count: usize,
    pub suppressed_duplicate_string_count: usize,
    pub suppressed_enharmonic_pitch_count: usize,
    pub suppressed_polyphony_cap_count: usize,
    pub enharmonic_conflicts: Vec<EnharmonicConflict>,
    pub total_spread_actual_ticks: u64,
    pub min_gap_ticks: Option<u64>,
    pub max_gap_ticks: Option<u64>,
    pub min_velocity: Option<u8>,
    pub max_velocity: Option<u8>,
    pub effective_direction: ResolvedStrumDirection,
    pub suppressed_records: Vec<SuppressedNoteRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StrumVoicingResult {
    pub events: Vec<StrummedNoteEvent>,
    pub audit: StrumAuditSummary,
}

#[derive(Debug, Clone, Copy)]
struct PreparedNote {
    string_index: u8,
    source_midi_note: u8,
    mapped_midi_note: u8,
    base_velocity: u8,
    duration_ticks: u64,
}

pub fn evaluate_timing_curve_ppm(curve: TimingDistributionCurve, progress_ppm: u128) -> u128 {
    let p = progress_ppm.min(PPM_SCALE);
    match curve {
        TimingDistributionCurve::Linear => p,
        TimingDistributionCurve::Accelerating => {
            let sq = (p * p) / PPM_SCALE;
            (2 * p).saturating_sub(sq).min(PPM_SCALE)
        }
        TimingDistributionCurve::Decelerating => (p * p) / PPM_SCALE,
        TimingDistributionCurve::SCurve => {
            let p2 = p * p;
            let p3 = p2 * p;
            let term1 = 3 * p2 * PPM_SCALE;
            let term2 = 2 * p3;
            (term1.saturating_sub(term2) / (PPM_SCALE * PPM_SCALE)).min(PPM_SCALE)
        }
    }
}

fn validate_request(request: &StrumHarpVoicingRequest) -> Result<(), StrummingHarpError> {
    if request.notes.is_empty() {
        return Err(StrummingHarpError::EmptyVoicing);
    }
    if request.constraints.min_strings > request.constraints.max_strings {
        return Err(StrummingHarpError::InvalidStringBounds {
            min_strings: request.constraints.min_strings,
            max_strings: request.constraints.max_strings,
        });
    }
    if request.constraints.max_polyphony == 0 {
        return Err(StrummingHarpError::ZeroPolyphonyLimit);
    }
    if request.timing.clip_duration_ticks == 0 {
        return Err(StrummingHarpError::ZeroClipDuration);
    }
    if request.timing.total_spread_ticks > request.timing.clip_duration_ticks {
        return Err(StrummingHarpError::SpreadExceedsClipDuration {
            total_spread_ticks: request.timing.total_spread_ticks,
            clip_duration_ticks: request.timing.clip_duration_ticks,
        });
    }
    if request.timing.max_step_ticks > 0
        && request.timing.min_step_ticks > request.timing.max_step_ticks
    {
        return Err(StrummingHarpError::InvalidStepBounds {
            min_step_ticks: request.timing.min_step_ticks,
            max_step_ticks: request.timing.max_step_ticks,
        });
    }
    match request.velocity_ramp {
        VelocityRampCurve::Flat => {}
        VelocityRampCurve::Crescendo { start_bps, end_bps }
        | VelocityRampCurve::Decrescendo { start_bps, end_bps } => {
            if start_bps == 0 {
                return Err(StrummingHarpError::InvalidBpsValue { value: start_bps });
            }
            if end_bps == 0 {
                return Err(StrummingHarpError::InvalidBpsValue { value: end_bps });
            }
        }
        VelocityRampCurve::ArchPeak { edge_bps, peak_bps } => {
            if edge_bps == 0 {
                return Err(StrummingHarpError::InvalidBpsValue { value: edge_bps });
            }
            if peak_bps == 0 {
                return Err(StrummingHarpError::InvalidBpsValue { value: peak_bps });
            }
        }
        VelocityRampCurve::ExponentialDecay {
            decay_per_step_bps,
            floor_bps,
        } => {
            if decay_per_step_bps == 0 || u64::from(decay_per_step_bps) > BPS_SCALE {
                return Err(StrummingHarpError::InvalidDecayRate { decay_per_step_bps });
            }
            if floor_bps == 0 {
                return Err(StrummingHarpError::InvalidBpsValue { value: floor_bps });
            }
        }
    }
    for note in &request.notes {
        if note.midi_note > MAX_MIDI_NOTE {
            return Err(StrummingHarpError::InvalidMidiNote {
                string_index: note.string_index,
                midi_note: note.midi_note,
            });
        }
        if !(MIN_VELOCITY..=MAX_VELOCITY).contains(&note.base_velocity) {
            return Err(StrummingHarpError::InvalidVelocity {
                string_index: note.string_index,
                velocity: note.base_velocity,
            });
        }
        if note.duration_ticks == 0 {
            return Err(StrummingHarpError::ZeroDurationNote {
                string_index: note.string_index,
            });
        }
    }
    Ok(())
}

fn sort_voicing(notes: &mut [PreparedNote], policy: VoicingSortPolicy) {
    match policy {
        VoicingSortPolicy::AscendingPitch => {
            notes.sort_by_key(|n| (n.mapped_midi_note, n.string_index));
        }
        VoicingSortPolicy::DescendingPitch => {
            notes.sort_by(|a, b| {
                b.mapped_midi_note
                    .cmp(&a.mapped_midi_note)
                    .then_with(|| a.string_index.cmp(&b.string_index))
            });
        }
        VoicingSortPolicy::PreserveStringOrder => {
            notes.sort_by_key(|n| (n.string_index, n.mapped_midi_note));
        }
    }
}

fn apply_direction_order(
    notes: Vec<PreparedNote>,
    direction: StrumDirectionMode,
) -> (Vec<PreparedNote>, ResolvedStrumDirection) {
    let resolved = match direction {
        StrumDirectionMode::Down => ResolvedStrumDirection::Down,
        StrumDirectionMode::Up => ResolvedStrumDirection::Up,
        StrumDirectionMode::Alternate {
            strum_index,
            start_down,
        } => {
            let is_even = strum_index % 2 == 0;
            let go_down = if start_down { is_even } else { !is_even };
            if go_down {
                ResolvedStrumDirection::Down
            } else {
                ResolvedStrumDirection::Up
            }
        }
        StrumDirectionMode::CenterOut => ResolvedStrumDirection::CenterOut,
        StrumDirectionMode::DeterministicShuffle { .. } => {
            ResolvedStrumDirection::DeterministicShuffle
        }
    };
    let mut ordered = notes;
    match direction {
        StrumDirectionMode::Down => {}
        StrumDirectionMode::Up => {
            ordered.reverse();
        }
        StrumDirectionMode::Alternate { .. } => {
            if resolved == ResolvedStrumDirection::Up {
                ordered.reverse();
            }
        }
        StrumDirectionMode::CenterOut => {
            let len = ordered.len();
            if len > 1 {
                let mut result = Vec::with_capacity(len);
                let center = len / 2;
                result.push(ordered[center]);
                let mut offset = 1_usize;
                while result.len() < len {
                    if let Some(left_idx) = center.checked_sub(offset) {
                        result.push(ordered[left_idx]);
                    }
                    let right_idx = center + offset;
                    if right_idx < len {
                        result.push(ordered[right_idx]);
                    }
                    offset += 1;
                }
                ordered = result;
            }
        }
        StrumDirectionMode::DeterministicShuffle { seed } => {
            let len = ordered.len();
            let mut lcg = DeterministicLcg::new(seed);
            for idx in (1..len).rev() {
                let swap_idx = lcg.next_bounded((idx + 1) as u64) as usize;
                ordered.swap(idx, swap_idx);
            }
        }
    }
    (ordered, resolved)
}

fn compute_velocity_multiplier_bps(curve: VelocityRampCurve, idx: usize, len: usize) -> u64 {
    let denom = len.saturating_sub(1).max(1) as u64;
    let step = idx as u64;
    match curve {
        VelocityRampCurve::Flat => BPS_SCALE,
        VelocityRampCurve::Crescendo { start_bps, end_bps }
        | VelocityRampCurve::Decrescendo { start_bps, end_bps } => {
            if len <= 1 {
                return u64::from(start_bps);
            }
            let start = i128::from(start_bps);
            let end = i128::from(end_bps);
            let interp = start + ((end - start) * i128::from(step)) / i128::from(denom);
            interp.max(1) as u64
        }
        VelocityRampCurve::ArchPeak { edge_bps, peak_bps } => {
            if len <= 1 {
                return u64::from(peak_bps);
            }
            let twice_step = step * 2;
            let dist_from_edge = if twice_step <= denom {
                twice_step
            } else {
                (denom * 2).saturating_sub(twice_step)
            };
            let edge = i128::from(edge_bps);
            let peak = i128::from(peak_bps);
            let interp = edge + ((peak - edge) * i128::from(dist_from_edge)) / i128::from(denom);
            interp.max(1) as u64
        }
        VelocityRampCurve::ExponentialDecay {
            decay_per_step_bps,
            floor_bps,
        } => {
            let mut factor = BPS_SCALE;
            for _ in 0..idx {
                factor = (factor * u64::from(decay_per_step_bps)) / BPS_SCALE;
            }
            factor.max(u64::from(floor_bps))
        }
    }
}

fn compute_monotonic_offsets(len: usize, timing: &TimingSpec, humanize: &HumanizeSpec) -> Vec<u64> {
    if len == 0 {
        return Vec::new();
    }
    if len == 1 {
        return vec![0];
    }
    let spread_limit = timing.total_spread_ticks.min(timing.clip_duration_ticks);
    let mut base_offsets = Vec::with_capacity(len);
    for idx in 0..len {
        let progress_ppm = ((idx as u128) * PPM_SCALE) / ((len - 1) as u128);
        let curved_ppm = evaluate_timing_curve_ppm(timing.distribution, progress_ppm);
        let raw_tick = ((curved_ppm * u128::from(spread_limit)) / PPM_SCALE) as u64;
        if idx == 0 {
            base_offsets.push(0);
        } else {
            let prev = base_offsets[idx - 1];
            let mut gap = raw_tick.saturating_sub(prev);
            if timing.min_step_ticks > 0 && gap < timing.min_step_ticks {
                gap = timing.min_step_ticks;
            }
            if timing.max_step_ticks > 0 && gap > timing.max_step_ticks {
                gap = timing.max_step_ticks;
            }
            base_offsets.push(prev.saturating_add(gap).min(spread_limit));
        }
    }
    let mut lcg = DeterministicLcg::new(humanize.seed ^ TIMING_SEED_SALT);
    let mut final_offsets = Vec::with_capacity(len);
    for (idx, &base) in base_offsets.iter().enumerate() {
        if idx == 0 && humanize.preserve_first_note_anchor {
            final_offsets.push(0);
            continue;
        }
        let jitter = lcg.next_signed_offset(humanize.timing_jitter_ticks);
        let shifted = if jitter >= 0 {
            base.saturating_add(jitter as u64)
        } else {
            base.saturating_sub(jitter.unsigned_abs())
        };
        let floor = if idx == 0 { 0 } else { final_offsets[idx - 1] };
        final_offsets.push(shifted.clamp(floor, spread_limit));
    }
    final_offsets
}

pub fn generate_strum_harp_voicing(
    request: &StrumHarpVoicingRequest,
) -> Result<StrumVoicingResult, StrummingHarpError> {
    validate_request(request)?;

    let enharmonic_conflicts = if request.harp_policy.enabled {
        let conflicts = request
            .harp_policy
            .pedal_board
            .detect_enharmonic_conflicts();
        if !request.harp_policy.allow_enharmonic_unison
            && let Some(first) = conflicts.first()
        {
            return Err(StrummingHarpError::EnharmonicConflictForbidden {
                pitch_class: first.pitch_class,
            });
        }
        conflicts
    } else {
        Vec::new()
    };

    let mut seen_strings = BTreeSet::new();
    let mut seen_mapped_pitches = BTreeSet::new();
    let mut prepared = Vec::with_capacity(request.notes.len());
    let mut suppressed_records = Vec::new();
    let mut suppressed_duplicate_string_count = 0_usize;
    let mut suppressed_enharmonic_pitch_count = 0_usize;
    let mut suppressed_polyphony_cap_count = 0_usize;

    for note in &request.notes {
        if request.constraints.suppress_duplicate_string && !seen_strings.insert(note.string_index)
        {
            suppressed_duplicate_string_count += 1;
            suppressed_records.push(SuppressedNoteRecord {
                string_index: note.string_index,
                midi_note: note.midi_note,
                reason: SuppressionReason::DuplicateString,
            });
            continue;
        }
        let mapped_midi = if request.harp_policy.enabled {
            request
                .harp_policy
                .pedal_board
                .snap_midi_note(note.midi_note, request.harp_policy.snap_mode)?
        } else {
            note.midi_note
        };
        if request.harp_policy.enabled
            && request.harp_policy.suppress_enharmonic_duplicate_pitch
            && !seen_mapped_pitches.insert(mapped_midi)
        {
            suppressed_enharmonic_pitch_count += 1;
            suppressed_records.push(SuppressedNoteRecord {
                string_index: note.string_index,
                midi_note: mapped_midi,
                reason: SuppressionReason::EnharmonicDuplicatePitch,
            });
            continue;
        }
        prepared.push(PreparedNote {
            string_index: note.string_index,
            source_midi_note: note.midi_note,
            mapped_midi_note: mapped_midi,
            base_velocity: note.base_velocity,
            duration_ticks: note.duration_ticks,
        });
    }

    if prepared.is_empty() {
        return Err(StrummingHarpError::AllNotesSuppressed);
    }

    if prepared.len() < request.constraints.min_strings
        || prepared.len() > request.constraints.max_strings
    {
        return Err(StrummingHarpError::StringCountOutOfRange {
            actual: prepared.len(),
            min_strings: request.constraints.min_strings,
            max_strings: request.constraints.max_strings,
        });
    }

    sort_voicing(&mut prepared, request.constraints.sort_policy);

    if prepared.len() > request.constraints.max_polyphony {
        let overflow = prepared.split_off(request.constraints.max_polyphony);
        for dropped in overflow {
            suppressed_polyphony_cap_count += 1;
            suppressed_records.push(SuppressedNoteRecord {
                string_index: dropped.string_index,
                midi_note: dropped.mapped_midi_note,
                reason: SuppressionReason::PolyphonyLimitExceeded,
            });
        }
    }

    let (ordered, effective_direction) = apply_direction_order(prepared, request.direction);
    let offsets = compute_monotonic_offsets(ordered.len(), &request.timing, &request.humanize);

    let mut vel_lcg = DeterministicLcg::new(request.humanize.seed ^ VELOCITY_SEED_SALT);
    let mut events = Vec::with_capacity(ordered.len());
    let mut min_velocity: Option<u8> = None;
    let mut max_velocity: Option<u8> = None;

    for (idx, note) in ordered.iter().enumerate() {
        let offset_ticks = offsets[idx];
        let duration_ticks = if request.timing.truncate_note_to_clip {
            let remaining = request
                .timing
                .clip_duration_ticks
                .saturating_sub(offset_ticks)
                .max(1);
            note.duration_ticks.min(remaining)
        } else {
            note.duration_ticks
        };
        let mult_bps = compute_velocity_multiplier_bps(request.velocity_ramp, idx, ordered.len());
        let scaled_vel = (u64::from(note.base_velocity) * mult_bps + (BPS_SCALE / 2)) / BPS_SCALE;
        let jitter = vel_lcg.next_signed_offset(u64::from(request.humanize.velocity_jitter));
        let final_vel = (i128::from(scaled_vel) + i128::from(jitter))
            .clamp(i128::from(MIN_VELOCITY), i128::from(MAX_VELOCITY))
            as u8;

        min_velocity = Some(match min_velocity {
            Some(cur) => cur.min(final_vel),
            None => final_vel,
        });
        max_velocity = Some(match max_velocity {
            Some(cur) => cur.max(final_vel),
            None => final_vel,
        });

        events.push(StrummedNoteEvent {
            order_index: idx,
            string_index: note.string_index,
            source_midi_note: note.source_midi_note,
            midi_note: note.mapped_midi_note,
            offset_ticks,
            duration_ticks,
            velocity: final_vel,
        });
    }

    let total_spread_actual_ticks = match (events.first(), events.last()) {
        (Some(first), Some(last)) => last.offset_ticks.saturating_sub(first.offset_ticks),
        _ => 0,
    };

    let mut min_gap_ticks: Option<u64> = None;
    let mut max_gap_ticks: Option<u64> = None;
    for pair in events.windows(2) {
        let gap = pair[1].offset_ticks.saturating_sub(pair[0].offset_ticks);
        min_gap_ticks = Some(match min_gap_ticks {
            Some(cur) => cur.min(gap),
            None => gap,
        });
        max_gap_ticks = Some(match max_gap_ticks {
            Some(cur) => cur.max(gap),
            None => gap,
        });
    }

    let suppressed_note_count = suppressed_records.len();
    let audit = StrumAuditSummary {
        input_note_count: request.notes.len(),
        emitted_note_count: events.len(),
        suppressed_note_count,
        suppressed_duplicate_string_count,
        suppressed_enharmonic_pitch_count,
        suppressed_polyphony_cap_count,
        enharmonic_conflicts,
        total_spread_actual_ticks,
        min_gap_ticks,
        max_gap_ticks,
        min_velocity,
        max_velocity,
        effective_direction,
        suppressed_records,
    };

    Ok(StrumVoicingResult { events, audit })
}

#[cfg(test)]
mod tests;
